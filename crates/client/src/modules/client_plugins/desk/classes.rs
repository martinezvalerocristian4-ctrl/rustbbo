use ahash::AHashMap;
use assets::gamedata::{FurniType, Furnidata, Variables};
use plugins::room::{FurniClass, FurniDetails, FurniKind};

use super::things::{POSTER, class_of};
use crate::imaging::purchasable_clothing::{FIGURE_PURCHASABLE_SET, set_ids};

fn special_type(kind: FurniKind) -> Option<i32> {
    Some(match kind {
        FurniKind::Clothing => FIGURE_PURCHASABLE_SET,
        FurniKind::Trophy => 11,
        FurniKind::Wallpaper => 2,
        FurniKind::FloorPattern => 3,
        FurniKind::Landscape => 4,
        FurniKind::StickyNote => 5,
        FurniKind::SoundSet => 7,
        FurniKind::Song => 8,
        FurniKind::Present => 9,
        FurniKind::RecyclerBox => 10,
        FurniKind::Credits => 12,
        FurniKind::PetDye => 13,
        FurniKind::PetHair => 14,
        FurniKind::PetHairDye => 15,
        FurniKind::PetSaddle => 16,
        FurniKind::Group => 17,
        FurniKind::Game => 18,
        FurniKind::PlantSeed => 19,
        FurniKind::PlantRevival => 20,
        FurniKind::PlantRebreed => 21,
        FurniKind::PlantFertilizer => 22,
        FurniKind::FurniChest => 24,
        FurniKind::CoinChest => 25,
        _ => return None,
    })
}

pub fn classes_of(furnidata: &Furnidata, kind: FurniKind) -> Vec<FurniClass> {
    let Some(wanted) = special_type(kind) else { return Vec::new() };
    let mut found: Vec<_> = furnidata.types().filter(|(furni, _)| furni.special_type == wanted).collect();
    found.sort_unstable_by_key(|&(furni, on_wall)| (on_wall, furni.id));
    found.into_iter().map(|(furni, on_wall)| class_of(furni, on_wall)).collect()
}

fn details_of(furni: &FurniType) -> FurniDetails {
    let gives_clothes = furni.special_type == FIGURE_PURCHASABLE_SET;
    FurniDetails {
        description: furni.description.to_string(),
        line: furni.furniline.to_string(),
        category: furni.category.to_string(),
        garments: if gives_clothes { set_ids(&furni.custom_params).collect() } else { Vec::new() },
    }
}

fn poster_details((furnidata, texts): (&Furnidata, &Variables), code: &str) -> Option<FurniDetails> {
    let number: i32 = code.strip_prefix(POSTER)?.parse().ok()?;
    let description = texts.get(&format!("poster_{number}_desc")).unwrap_or_default();
    Some(FurniDetails { description, ..details_of(furnidata.find_wall(POSTER)?) })
}

pub fn details(furnidata: &Furnidata, texts: &Variables, codes: &[String]) -> Vec<Option<FurniDetails>> {
    let mut known: AHashMap<&str, Option<&FurniType>> = codes.iter().map(|code| (code.as_str(), None)).collect();
    for (furni, _) in furnidata.types() {
        if let Some(place) = known.get_mut(&*furni.classname) {
            place.get_or_insert(furni);
        }
    }
    let of = |code: &String| known.get(code.as_str()).copied().flatten().map(details_of).or_else(|| poster_details((furnidata, texts), code));
    codes.iter().map(of).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hotel() -> Furnidata {
        Furnidata::parse(
            br#"{"roomitemtypes":{"furnitype":[
                {"id":1,"classname":"chair","name":"Chair","description":"To sit","category":"chair","specialtype":1,"customparams":"30"},
                {"id":4,"classname":"clothing_cap","name":"Cap","furniline":"summer","specialtype":23,"customparams":"3001, 3002"},
                {"id":2,"classname":"clothing_coat","name":"Coat","specialtype":23,"customparams":"4001"},
                {"id":3,"classname":"cup","name":"Cup","category":"trophy","specialtype":11}]},
                "wallitemtypes":{"furnitype":[
                {"id":1,"classname":"poster","name":"Poster","category":"wall_decoration","specialtype":6},
                {"id":2,"classname":"chair","name":"A chair on a wall","description":"Not to sit","specialtype":1},
                {"id":5,"classname":"wallpaper","name":"Wallpaper","specialtype":2}]}}"#,
        )
        .unwrap()
    }

    #[test]
    fn every_kind_has_its_own_number() {
        let numbers: std::collections::BTreeSet<_> = FurniKind::ALL.iter().map(|&kind| special_type(kind).unwrap()).collect();
        assert_eq!(numbers.len(), FurniKind::ALL.len());
    }

    fn told(codes: &[&str]) -> Vec<Option<FurniDetails>> {
        let (texts, codes) = (Variables::parse("poster_7_name=Sea\nposter_7_desc=With waves"), codes.iter().map(ToString::to_string).collect::<Vec<_>>());
        details(&hotel(), &texts, &codes)
    }

    #[test]
    fn the_classes_of_a_kind_are_told_from_the_first_to_the_last() {
        let codes = |kind| classes_of(&hotel(), kind).into_iter().map(|class| (class.code, class.on_wall)).collect::<Vec<_>>();
        assert_eq!(codes(FurniKind::Clothing), [("clothing_coat".to_owned(), false), ("clothing_cap".to_owned(), false)]);
        assert_eq!(codes(FurniKind::Trophy), [("cup".to_owned(), false)]);
        assert_eq!(codes(FurniKind::Wallpaper), [("wallpaper".to_owned(), true)]);
        assert_eq!(codes(FurniKind::Present), []);
    }

    #[test]
    fn the_details_come_in_the_order_they_were_asked_for() {
        let cap = FurniDetails { line: "summer".to_owned(), garments: vec![3001, 3002], ..FurniDetails::default() };
        let cup = FurniDetails { category: "trophy".to_owned(), ..FurniDetails::default() };
        assert_eq!(told(&["clothing_cap", "nothing", "cup", "clothing_cap"]), [Some(cap.clone()), None, Some(cup), Some(cap)]);
    }

    #[test]
    fn only_what_gives_clothes_has_garments_and_the_floor_goes_before_the_wall() {
        let chair = FurniDetails { description: "To sit".to_owned(), category: "chair".to_owned(), ..FurniDetails::default() };
        assert_eq!(told(&["chair"]), [Some(chair)]);
    }

    #[test]
    fn a_poster_has_the_description_of_its_number() {
        let sea = FurniDetails { description: "With waves".to_owned(), category: "wall_decoration".to_owned(), ..FurniDetails::default() };
        assert_eq!(told(&["poster7", "posters"]), [Some(sea), None]);
    }
}
