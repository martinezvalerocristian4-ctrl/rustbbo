use assets::gamedata::Gamedata;
use plugins::api::MarketHost;
use plugins::events::EventKind;
use plugins::market::{MarketSearch, SaleState};
use proto::messages::{GetMarketplaceItemStats, GetMarketplaceOwnOffers};

use super::Desk;
use super::things::{kind_named, poster_kind};
use crate::modules::client_plugins::records::about;
use crate::modules::client_plugins::records::market::{about_prices, category, request};

fn prices_of(gamedata: &Gamedata, furni: &str) -> Option<GetMarketplaceItemStats> {
    if let Some((kind, number)) = poster_kind(gamedata, &furni.to_lowercase()) {
        return Some(GetMarketplaceItemStats {
            category: GetMarketplaceItemStats::WALL,
            type_id: kind.id,
            extra: Some(number.to_string()),
        });
    }
    let (kind, is_wall) = kind_named(gamedata, furni, |_| true)?;
    let category = if is_wall { GetMarketplaceItemStats::WALL } else { GetMarketplaceItemStats::FLOOR };
    Some(GetMarketplaceItemStats { category, type_id: kind.id, extra: None })
}

impl MarketHost for Desk<'_, '_> {
    fn ask(&mut self, search: &MarketSearch) {
        self.await_answer(EventKind::MarketFound, about(search));
        self.ctx.post(&request(search));
    }

    fn ask_prices(&mut self, furni: &str) {
        let Some(asked) = self.ctx.state.boot.as_ref().and_then(|boot| prices_of(&boot.gamedata, furni)) else { return };
        self.await_answer(EventKind::MarketPrices, about_prices(&asked));
        self.ctx.post(&asked);
    }

    fn ask_sales(&mut self, state: SaleState) {
        self.await_answer(EventKind::MarketSales, category(state));
        self.ctx.post(&GetMarketplaceOwnOffers(category(state)));
    }
}

#[cfg(test)]
mod tests {
    use assets::gamedata::{Furnidata, Variables};

    use super::*;

    #[test]
    fn a_poster_is_asked_for_by_its_number_and_the_rest_by_their_kind() {
        let furnidata = Furnidata::parse(
            br#"{"roomitemtypes":{"furnitype":[{"id":30,"classname":"chair_norja","revision":1}]},
                 "wallitemtypes":{"furnitype":[{"id":4001,"classname":"poster","revision":1},{"id":4002,"classname":"window_basic","revision":1}]}}"#,
        );
        let gamedata = Gamedata {
            variables: Variables::default(),
            texts: Variables::default(),
            furnidata: furnidata.expect("a list of furni"),
            resources: Default::default(),
            pets: Default::default(),
        };
        let asked =
            |category, type_id, extra: Option<&str>| Some(GetMarketplaceItemStats { category, type_id, extra: extra.map(str::to_owned) });
        assert_eq!(prices_of(&gamedata, "poster5"), asked(2, 4001, Some("5")));
        assert_eq!(prices_of(&gamedata, "Poster2003"), asked(2, 4001, Some("2003")));
        assert_eq!(prices_of(&gamedata, "window_basic"), asked(2, 4002, None));
        assert_eq!(prices_of(&gamedata, "chair_norja"), asked(1, 30, None));
        assert_eq!(prices_of(&gamedata, "throne"), None);
    }
}
