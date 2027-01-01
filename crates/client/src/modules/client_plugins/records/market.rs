use std::collections::VecDeque;
use std::time::Duration;

use platform::clock::Instant;
use plugins::events::{Event, MarketFound, MarketPrices, MarketSales};
use plugins::market::{MarketDay, MarketOffer, MarketOrder, MarketSearch, Sale, SaleState};
use plugins::room::FurniClass;
use proto::messages::{
    GetMarketplaceItemStats, GetMarketplaceOffers, MarketplaceItemStats, MarketplaceOffers, MarketplaceOwnOffers, OfferItem, OfferSource,
};
use proto::wire::{Reader, WireResult};

use super::about;
use crate::host::State;
use crate::modules::client_plugins::answers::PATIENCE;
use crate::modules::client_plugins::desk::things::{class_with_type, poster_code};

const FOUND: &str = "MarketPlaceOffers";
const SALES: &str = "MarketPlaceOwnOffers";
const MOST: usize = 32;
const MINUTE: u64 = 60;
const ANY_PRICE: i32 = -1;

fn sort(order: MarketOrder) -> i32 {
    match order {
        MarketOrder::Expensive => 1,
        MarketOrder::MostSold => 3,
        MarketOrder::LeastSold => 4,
        MarketOrder::MostOffers => 5,
        MarketOrder::FewestOffers => 6,
        _ => 2,
    }
}

pub fn category(state: SaleState) -> i32 {
    match state {
        SaleState::Sold => 2,
        SaleState::Expired => 3,
        _ => 1,
    }
}

fn state_of(category: i32) -> SaleState {
    SaleState::ALL.iter().copied().find(|&state| self::category(state) == category).unwrap_or(SaleState::Waiting)
}

pub fn request(search: &MarketSearch) -> GetMarketplaceOffers {
    GetMarketplaceOffers {
        min_price: search.least.unwrap_or(ANY_PRICE),
        max_price: search.most.unwrap_or(ANY_PRICE),
        query: search.name.clone(),
        sort: sort(search.order),
        combine_uniques: true,
        source: OfferSource::All,
    }
}

pub fn about_prices(asked: &GetMarketplaceItemStats) -> i32 {
    about(&(asked.category, asked.type_id, &asked.extra))
}

fn search_of(request: GetMarketplaceOffers) -> MarketSearch {
    let price = |price: i32| Some(price).filter(|price| *price > ANY_PRICE);
    let order = MarketOrder::ALL.iter().copied().find(|&order| sort(order) == request.sort).unwrap_or(MarketOrder::Cheap);
    MarketSearch { name: request.query, least: price(request.min_price), most: price(request.max_price), order }
}

fn poster_of(extra: &str) -> String {
    extra.parse().map(poster_code).unwrap_or_default()
}

fn sold(state: &State, type_id: i32, item: &OfferItem) -> FurniClass {
    class_with_type(state, type_id, is_wall(item), &poster_of(item.extra()))
}

fn is_wall(item: &OfferItem) -> bool {
    matches!(item, OfferItem::Wall { .. })
}

struct PosterAsked {
    prices: GetMarketplaceItemStats,
    at: Instant,
}

#[derive(Default)]
pub struct Market {
    searches: VecDeque<MarketSearch>,
    posters: VecDeque<PosterAsked>,
    sales: VecDeque<i32>,
}

pub fn is_in_line(name: &str) -> bool {
    matches!(name, FOUND | SALES)
}

fn queue<T>(line: &mut VecDeque<T>, asked: T) {
    if line.len() >= MOST {
        line.pop_front();
    }
    line.push_back(asked);
}

impl Market {
    pub fn sent(&mut self, name: &str, r: &mut Reader) -> WireResult<()> {
        match name {
            "GetMarketplaceOffers" => queue(&mut self.searches, search_of(GetMarketplaceOffers::parse(r)?)),
            "GetMarketplaceItemStats" => {
                let prices = GetMarketplaceItemStats::parse(r)?;
                if prices.extra.is_some() {
                    queue(&mut self.posters, PosterAsked { prices, at: Instant::now() });
                }
            }
            "GetMarketplaceOwnOffers" => queue(&mut self.sales, r.int()?),
            _ => {}
        }
        Ok(())
    }

    fn asked_for(&mut self, category: i32, type_id: i32) -> GetMarketplaceItemStats {
        self.posters.retain(|asked| asked.at.elapsed().as_secs_f64() < PATIENCE);
        let first = self.posters.iter().position(|asked| (asked.prices.category, asked.prices.type_id) == (category, type_id));
        let asked = first.and_then(|first| self.posters.remove(first));
        asked.map_or(GetMarketplaceItemStats { category, type_id, extra: None }, |asked| asked.prices)
    }

    pub fn answer(&mut self, state: &State, name: &str, r: &mut Reader) -> WireResult<Option<(i32, Event)>> {
        Ok(match name {
            FOUND => {
                let Some(search) = self.searches.pop_front() else { return Ok(None) };
                let found = MarketplaceOffers::parse(r)?.offers.into_iter().filter(|offer| !offer.item.is_nft()).map(|offer| {
                    let FurniClass { name, code: class, on_wall: is_wall, .. } = sold(state, offer.furni_id, &offer.item);
                    let (price, average, count) = (offer.price, offer.average_price, offer.offer_count);
                    MarketOffer { id: offer.offer_id, name, class, is_wall, price, average, count }
                });
                Some((about(&search), MarketFound { offers: found.collect(), search }.into()))
            }
            "MarketplaceItemStats" => {
                let stats = MarketplaceItemStats::parse(r)?;
                let Some((category, type_id)) = stats.furni else { return Ok(None) };
                let asked = self.asked_for(category, type_id);
                let poster = asked.extra.as_deref().map(poster_of).unwrap_or_default();
                let is_wall = category == GetMarketplaceItemStats::WALL;
                let FurniClass { name, code: class, .. } = class_with_type(state, type_id, is_wall, &poster);
                let days = stats.history.iter().map(|&(day, average, sold)| MarketDay { ago: day.saturating_abs(), average, sold });
                let (average, lowest, offers) = (stats.average_price, stats.lowest_current_price, stats.offer_count);
                Some((about_prices(&asked), MarketPrices { name, class, average, lowest, offers, days: days.collect() }.into()))
            }
            SALES => {
                let Some(category) = self.sales.pop_front() else { return Ok(None) };
                let mine = MarketplaceOwnOffers::parse(r)?;
                let offers = mine.offers.iter().map(|offer| {
                    let FurniClass { name, code: class, .. } = sold(state, offer.furni_id, &offer.item);
                    let time_left = Duration::from_secs(u64::try_from(offer.time_left_minutes).unwrap_or_default() * MINUTE);
                    Sale { id: offer.offer_id, name, class, price: offer.price, state: state_of(offer.status), time_left }
                });
                let sales = MarketSales { state: state_of(category), credits: mine.credits_waiting, offers: offers.collect() };
                Some((category, sales.into()))
            }
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use proto::messages::Outgoing;

    use super::*;
    use crate::engine::Engine;
    use crate::host::Settings;
    use crate::modules::client_plugins::translate::body_of;

    #[test]
    fn each_answer_is_for_the_search_that_was_sent_before() {
        let state = Engine::new(Settings::default(), |_| {}).state;
        let mut market = Market::default();
        assert_eq!((request(&MarketSearch::named("")).min_price, request(&MarketSearch::named("")).max_price), (-1, -1));
        let throne = MarketSearch { most: Some(500), ..MarketSearch::named("throne") };
        let chair = MarketSearch { order: MarketOrder::MostSold, ..MarketSearch::named("chair") };
        for search in [&throne, &chair] {
            let body = body_of(|w| request(search).write(w));
            market.sent("GetMarketplaceOffers", &mut Reader::new(&body)).expect("a message");
        }
        let empty = body_of(|w| MarketplaceOffers { offers: Vec::new(), total: 0 }.write(w));
        let mut next = || market.answer(&state, "MarketPlaceOffers", &mut Reader::new(&empty)).expect("a message");
        for search in [throne, chair] {
            assert_eq!(next(), Some((about(&search), MarketFound { search, offers: Vec::new() }.into())));
        }
        assert_eq!(next(), None);
    }

    #[test]
    fn the_prices_of_each_poster_are_of_the_one_that_was_asked_for() {
        const POSTERS: i32 = 4001;
        let state = Engine::new(Settings::default(), |_| {}).state;
        let mut market = Market::default();
        let asked = |type_id, extra: Option<&str>| GetMarketplaceItemStats { category: 2, type_id, extra: extra.map(str::to_owned) };
        let all = [asked(POSTERS, Some("5")), asked(4002, None), asked(POSTERS, Some("2003"))];
        for prices in &all {
            let body = body_of(|w| prices.write(w));
            market.sent("GetMarketplaceItemStats", &mut Reader::new(&body)).expect("a message");
        }
        let mut answer = |type_id| {
            let body = body_of(|w| MarketplaceItemStats { furni: Some((2, type_id)), ..MarketplaceItemStats::default() }.write(w));
            let found = market.answer(&state, "MarketplaceItemStats", &mut Reader::new(&body)).expect("a message");
            let (about, Event::MarketPrices(prices)) = found.expect("the prices") else { panic!("another event") };
            (about, prices.class)
        };
        assert_eq!(answer(POSTERS), (about_prices(&all[0]), "poster5".into()));
        assert_eq!(answer(4002), (about_prices(&all[1]), String::new()));
        assert_eq!(answer(POSTERS), (about_prices(&all[2]), "poster2003".into()));
        assert_eq!(answer(POSTERS), (about_prices(&asked(POSTERS, None)), String::new()), "nobody asked for this one");
    }

    #[test]
    fn every_state_and_order_has_its_number() {
        assert!(SaleState::ALL.iter().all(|&state| state_of(category(state)) == state));
        assert!(
            MarketOrder::ALL.iter().all(|&order| search_of(request(&MarketSearch { order, ..MarketSearch::named("") })).order == order)
        );
    }
}
