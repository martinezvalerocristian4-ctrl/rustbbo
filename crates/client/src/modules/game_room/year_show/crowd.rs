use super::brush::{next_random, part_of};
use super::rockets::Rocket;

const FROM: f64 = 32.5;
const LASTS: f64 = 25.0;
const LONGEST_WAVE: f64 = 3.6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Star {
    pub x: f64,
    pub y: f64,
    pub rocket: Rocket,
    pub brightness: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    pub width: f64,
    pub height: f64,
    pub stars: Vec<Star>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub user: i32,
    pub wave: usize,
    pub lane: usize,
    pub columns: usize,
    pub interval: f64,
    pub at: f64,
    pub rocket: Rocket,
    pub face: Option<Face>,
}

pub fn places(users: impl IntoIterator<Item = i32>, seed: u32) -> Vec<Place> {
    let mut users: Vec<i32> = users.into_iter().filter(|&user| user > 0).collect();
    users.sort_unstable();
    users.dedup();
    let mut seed = seed;
    for last in (1..users.len()).rev() {
        seed = next_random(seed);
        users.swap(last, (part_of(seed) * (last + 1) as f64) as usize);
    }
    let columns = match users.len() {
        0..=12 => 1,
        13..=24 => 2,
        25..=36 => 3,
        37..=60 => 4,
        _ => 5,
    };
    let waves = users.len().div_ceil(columns);
    let every = LASTS / waves.max(1) as f64;
    let first_of = |wave: usize| (wave as f64 * users.len() as f64 / waves as f64 + 0.5).floor() as usize;
    let mut places = Vec::with_capacity(users.len());
    for wave in 0..waves {
        let (first, next) = (first_of(wave), first_of(wave + 1));
        let columns = next - first;
        for lane in 0..columns {
            let turn = if wave % 2 == 1 { columns - 1 - lane } else { lane };
            places.push(Place {
                user: users[first + lane],
                wave,
                lane,
                columns,
                interval: every.min(LONGEST_WAVE),
                at: FROM + wave as f64 * every + turn as f64 * (every / 10.0).min(0.043),
                rocket: Rocket::turn(lane + wave * 3),
                face: None,
            });
        }
    }
    places
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_has_one_place_and_the_rows_grow_with_them() {
        let of = |count: i32| places((1..=count).chain([count, 0]), 9);
        assert!(of(0).is_empty());
        for (count, columns) in [(1, 1), (12, 1), (20, 2), (70, 5)] {
            let places = of(count);
            let mut users: Vec<i32> = places.iter().map(|place| place.user).collect();
            users.sort_unstable();
            assert_eq!(users, (1..=count).collect::<Vec<_>>());
            assert!(places.iter().all(|place| place.columns <= columns && place.lane < place.columns));
            assert!(places.iter().all(|place| (FROM..FROM + LASTS).contains(&place.at)));
        }
    }
}
