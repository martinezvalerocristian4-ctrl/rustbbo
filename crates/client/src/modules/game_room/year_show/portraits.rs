use std::collections::VecDeque;

use assets::image::Rgba;
use avatar::compose::{Composer, Gesture, Pose};

use super::crowd::{Face, Place, Star};
use super::rockets::Rocket;
use crate::host::State;
use crate::imaging::portrait::Faces;

const RETRY: f64 = 0.5;
const SOLID: u8 = 128;
const DARK: f64 = 0.035;
const AHEAD: i64 = 3;

struct Sitter {
    user: i32,
    next: f64,
}

#[derive(Default)]
pub struct Portraits {
    composer: Composer,
    waiting: VecDeque<Sitter>,
}

fn rocket_of(red: f64, green: f64, blue: f64, light: f64) -> Rocket {
    if blue > red + 28.0 && blue > green + 10.0 {
        if light > 0.5 { Rocket::Teal } else { Rocket::Violet }
    } else if blue > red + 10.0 && green > red + 30.0 {
        Rocket::Teal
    } else if green > blue + 20.0 && green > red + 13.0 {
        Rocket::Green
    } else if red > green + 45.0 && blue > green + 16.0 {
        Rocket::Pink
    } else if green > red && green > blue + 50.0 {
        if light > 0.6 { Rocket::Rings } else { Rocket::Green }
    } else if blue > green + 25.0 && red > green + 25.0 {
        if red > blue { Rocket::Red } else { Rocket::Violet }
    } else if red > green * 3.0 {
        Rocket::Red
    } else if red - blue < 17.0 {
        Rocket::Ice
    } else if (0.24..0.4).contains(&light) {
        Rocket::Orange
    } else if light > 0.4 {
        Rocket::Gold
    } else {
        Rocket::Red
    }
}

fn face(image: &Rgba, outline: Rocket) -> Option<Face> {
    let (wide, high) = (image.width as usize, image.height as usize);
    let pixel = |x: usize, y: usize| -> [u8; 4] {
        let at = (y * wide + x) * 4;
        image.pixels.get(at..at + 4).and_then(|pixel| pixel.try_into().ok()).unwrap_or_default()
    };
    let filled = |x: usize, y: usize| pixel(x, y)[3] > 0;
    let columns = (0..wide).filter(|&x| (0..high).any(|y| filled(x, y)));
    let rows = (0..high).filter(|&y| (0..wide).any(|x| filled(x, y)));
    let ends = |mut line: Box<dyn Iterator<Item = usize> + '_>| {
        let first = line.next()?;
        Some((first, line.last().unwrap_or(first)))
    };
    let ((left, right), (top, bottom)) = (ends(Box::new(columns))?, ends(Box::new(rows))?);
    let (width, height) = ((right - left + 1) as f64, (bottom - top + 1) as f64);
    let mut stars = Vec::new();
    for y in top..=bottom {
        for x in left..=right {
            let [red, green, blue, alpha] = pixel(x, y);
            if alpha < SOLID {
                continue;
            }
            let is_edge = x == left
                || x == right
                || y == top
                || y == bottom
                || !(filled(x - 1, y) && filled(x + 1, y) && filled(x, y - 1) && filled(x, y + 1));
            let [red, green, blue] = [red, green, blue].map(|part| (f64::from(part) * 255.0 / f64::from(alpha)).round().min(255.0));
            let light = (red * 0.3 + green * 0.6 + blue * 0.1) / 255.0;
            let is_dark = light < DARK;
            if is_dark && !is_edge {
                continue;
            }
            stars.push(Star {
                x: ((x - left) as f64 - (width - 1.0) / 2.0) / height,
                y: ((y - top) as f64 - (height - 1.0) / 2.0) / height,
                rocket: if is_dark { outline } else { rocket_of(red, green, blue, light) },
                brightness: if is_dark { 0.72 } else { 0.31 + 0.69 * light },
            });
        }
    }
    (!stars.is_empty()).then_some(Face { width, height, stars })
}

impl Portraits {
    pub fn of(places: &[Place]) -> Self {
        Self { composer: Composer::default(), waiting: places.iter().map(|place| Sitter { user: place.user, next: 0.0 }).collect() }
    }

    pub fn advance(&mut self, state: &mut State, places: &mut [Place], seconds: f64) {
        for place in places.iter_mut().filter(|place| place.face.is_some()) {
            if !is_seen(state, place.user) {
                place.face = None;
            }
        }
        if let Some((user, image)) = state.darkroom.take()
            && let Some(place) = places.iter_mut().find(|place| place.user == user)
        {
            place.face = image.and_then(|image| face(&image, place.rocket));
        }
        while state.darkroom.is_free() && self.waiting.front().is_some_and(|sitter| sitter.next <= seconds) {
            let Some(sitter) = self.waiting.pop_front() else { return };
            let Some(place) = places.iter().find(|place| place.user == sitter.user) else { continue };
            if seconds < place.at && is_seen(state, sitter.user) && !self.sit(state, place) {
                self.waiting.push_back(Sitter { next: seconds + RETRY, ..sitter });
                return;
            }
        }
    }

    fn sit(&mut self, state: &mut State, place: &Place) -> bool {
        let Some(boot) = state.boot.clone() else { return false };
        let Some(unit) = state.units.index_of_user(place.user).and_then(|index| state.units.get(index)) else { return false };
        let side = (2 * place.lane as i64 + 1 - place.columns as i64).signum();
        let dir = (AHEAD + side) as u8;
        let pose = Pose { body: dir, head: dir, gesture: Some(Gesture::Smile), ..Pose::default() };
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        let mut quads = Vec::new();
        let size = faces.posed_head(&mut self.composer, &unit.figure, pose, &mut quads);
        if let Some(size) = size {
            state.darkroom.ask(place.user, size, quads);
        }
        size.is_some()
    }
}

fn is_seen(state: &State, user: i32) -> bool {
    state.units.index_of_user(user).and_then(|index| state.units.get(index)).is_some_and(|unit| !unit.blocked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_head_becomes_stars_without_its_inner_shadows() {
        let mut pixels = vec![0; 5 * 5 * 4];
        for (x, y) in (1..4).flat_map(|y| (1..4).map(move |x| (x, y))) {
            let color = if (x, y) == (2, 1) { [200, 20, 20, 255] } else { [0, 0, 0, 255] };
            pixels[(y * 5 + x) * 4..][..4].copy_from_slice(&color);
        }
        let face = face(&Rgba { width: 5, height: 5, pixels }, Rocket::Teal).expect("a face");
        assert_eq!((face.width, face.height, face.stars.len()), (3.0, 3.0, 8));
        assert_eq!((face.stars[0].rocket, face.stars[0].brightness, face.stars[1].rocket), (Rocket::Teal, 0.72, Rocket::Red));
        assert_eq!((face.stars[0].x, face.stars[7].y), (-1.0 / 3.0, 1.0 / 3.0));
    }

    #[test]
    fn an_empty_picture_has_no_face() {
        assert_eq!(face(&Rgba { width: 2, height: 2, pixels: vec![0; 16] }, Rocket::Teal), None);
    }
}
