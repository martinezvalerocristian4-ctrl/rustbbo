use assets::gamedata::Furnidata;
use room::heightmap::FloorMap;

use super::room::{DemoRoom, Furni, Sink};
use super::special::{BLUE, Stuff, TONER};

const MODEL: &str = "xxxxxxxxxxxxx\rxxxx000000000\rxxxx000000000\rxxxx000000000\rxxxx000000000\rxxx0000000000\rxxxx000000000\rxxxx000000000\rxxxx000000000\rxxxx000000000\rxxxxxxxxxxxxx\r";
const ME: (i32, i32) = (8, 6);
const TONER_AT: (i32, i32) = (4, 1);
const FLOOR: &[(&str, i32, i32, i32, &str)] = &[
    ("rare_dragonlamp*1", 5, 1, 4, "1"),
    ("carpet_standard*1", 6, 2, 2, "0"),
    ("sofa_silo", 7, 1, 4, "0"),
    ("table_silo_med", 7, 3, 0, "0"),
    ("sofachair_silo", 5, 3, 2, "0"),
    ("plant_yukka", 10, 1, 0, "0"),
    ("plant_big_cactus", 4, 8, 0, "0"),
];
const WALL: &[(&str, &str, &str)] =
    &[("window_skyscraper", ":w=3,2 l=6,58 l", "0"), ("hc_wall_lamp", ":w=7,0 l=14,52 r", "1"), ("wallmirror", ":w=10,0 l=8,46 r", "0")];

impl DemoRoom {
    pub fn posed(mut self, furnidata: &Furnidata) -> Self {
        let floor =
            FLOOR.iter().filter_map(|&(class, x, y, dir, state)| Some(Furni::of(furnidata.find_floor(class)?, x, y, 0.0, dir, state)));
        let toner = furnidata
            .find_floor(TONER)
            .map(|kind| Furni { stuff: Stuff::Ints(&BLUE), ..Furni::of(kind, TONER_AT.0, TONER_AT.1, 0.0, 2, "1") });
        self.furni = floor.chain(toner).collect();
        let wall = WALL.iter().filter_map(|&(class, at, state)| Some((furnidata.find_wall(class)?.id, at.to_owned(), state.to_owned())));
        self.wall = wall.collect();
        self.map = FloorMap::parse(MODEL, false, -1);
        self.model = MODEL.into();
        self.start = ME;
        (self.quiet, self.is_posed) = (true, true);
        self
    }
}

pub fn visit(room: &DemoRoom, out: &mut impl Sink) -> Result<(), String> {
    room.hang(out)?;
    out.send("Users", |w| {
        w.int(4);
        room.write_me(w);
        room.write_bot(w);
        room.write_alma(w);
        room.write_ruth(w);
    })?;
    super::pets::enter_first(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_stands_on_the_floor_and_nobody_inside_of_a_furni() {
        let classes: Vec<String> =
            FLOOR.iter().enumerate().map(|(id, (class, ..))| format!(r#"{{"id":{id},"classname":"{class}","xdim":2,"ydim":2}}"#)).collect();
        let list = format!(r#"{{"roomitemtypes":{{"furnitype":[{}]}},"wallitemtypes":{{"furnitype":[]}}}}"#, classes.join(","));
        let room = DemoRoom::new(&Furnidata::parse(list.as_bytes()).expect("a list of furni"));
        let room = room.posed(&Furnidata::parse(list.as_bytes()).expect("a list of furni"));
        assert_eq!(room.furni.len(), FLOOR.len());
        for at in [ME, super::super::room::DOOR, (9, 8), (11, 4), (12, 4), (6, 7)] {
            assert_eq!(room.map.get(at.0, at.1), 0, "{at:?}");
            assert!(!room.furni.iter().any(|furni| furni.covers(at.0, at.1)), "{at:?}");
        }
    }
}
