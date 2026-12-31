use std::f64::consts::PI;

use super::brush::{Brush, Particle, Strength, between, ease};
use super::crowd::{Face, Place};
use super::rockets::Rocket;
use super::show::{Billboard, Spot};

const RISES: f64 = 0.79;
const LASTS: f64 = 2.0;
const FEW: usize = 10;
const AT_THE_END: [(f64, Rocket); 5] =
    [(-2.0, Rocket::Teal), (-1.0, Rocket::Violet), (0.0, Rocket::Gold), (1.0, Rocket::Orange), (2.0, Rocket::Green)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Behind {
    Title,
    Nothing,
}

struct Launch {
    from: (f64, f64),
    to: (f64, f64),
    rocket: Rocket,
    behind: Behind,
}

fn roof(boards: &[Billboard], side: f64, width: f64) -> (f64, f64) {
    let (name, x, y) = if side < 0.0 {
        ("picnic_c.png", 366.0, 93.0)
    } else if side > 0.0 {
        ("picnic_a.png", 444.0, 263.0)
    } else {
        ("picnic_b.png", 365.0, 31.0)
    };
    if let Some(board) = boards.iter().find(|board| board.name == name) {
        let at = (board.x + x * board.scale, board.y + y * board.scale);
        if (at.0 - 240.0).abs() < width / 2.0 && at.1 > 115.0 && at.1 < 294.0 {
            return at;
        }
    }
    (240.0 + 105.0 * side, if side == 0.0 { 123.0 } else { 145.0 })
}

fn sign(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value.signum() }
}

fn launch(brush: &mut Brush, seconds: f64, launch: &Launch) {
    let Launch { from, to, rocket, behind } = *launch;
    for spark in 0..31 {
        let late = f64::from(spark);
        let part = 1.0 + seconds / RISES - late * 0.014;
        if part <= 0.0 {
            break;
        }
        let x = between(from.0, to.0, part) + sign(to.0 - 240.0) * 17.0 * (PI * part).sin();
        let y = between(from.1, to.1, 1.0 - (1.0 - part).max(0.0).powf(1.62));
        let clear = if behind == Behind::Title { brush.out_of_the_title((x, y)) } else { 1.0 };
        brush.star((x, y), rocket, clear * (1.0 - late / 31.0));
    }
}

pub struct Sky<'s> {
    pub particles: &'s [Particle],
    pub places: &'s [Place],
    pub boards: &'s [Billboard<'s>],
    pub blankets: &'s [Spot],
}

impl Sky<'_> {
    pub fn finale(&self, brush: &mut Brush, seconds: f64) {
        let after = seconds - 30.0;
        let reach = (brush.width * 0.5).min(244.0);
        for side in [-1.0, 1.0] {
            self.sides(brush, after, side, reach);
        }
        for place in self.places {
            let then = seconds - place.at;
            if then < -0.5 {
                break;
            }
            if then < place.interval + 0.45 {
                self.place(brush, place, then);
            }
        }
        for (key, (lane, rocket)) in (28..).zip(AT_THE_END) {
            let far = lane.abs();
            let then = after - 27.55 - far * 0.13;
            if then < -0.6 {
                continue;
            }
            let at = (240.0 + lane * reach * 0.366, 33.0 + far * 15.0);
            if then < 0.0 {
                let from = roof(self.boards, sign(lane), brush.width);
                launch(brush, then * RISES / 0.6, &Launch { from, to: at, rocket, behind: Behind::Nothing });
            } else {
                brush.burst(key, then, at, rocket, Strength::Whole);
            }
        }
        if after >= 27.6 {
            self.rain(brush, after, reach);
        }
    }

    fn sides(&self, brush: &mut Brush, after: f64, side: f64, reach: f64) {
        let is_left = side < 0.0;
        let key = if is_left { -1 } else { 1 };
        let x = 240.0 + side * reach * 0.76;
        let from = roof(self.boards, side, brush.width);
        if after < 3.0 {
            let (first, second) = if is_left { (Rocket::Green, Rocket::Violet) } else { (Rocket::Gold, Rocket::Orange) };
            brush.burst(key, after, (x, 47.0), first, Strength::Whole);
            let to = (x, 88.0);
            if after < 0.6 {
                launch(brush, (after / 0.6 - 1.0) * RISES, &Launch { from, to, rocket: second, behind: Behind::Title });
            } else {
                brush.burst(2 * key, after - 0.6, to, second, Strength::Whole);
            }
        }
        if self.places.len() >= FEW {
            return;
        }
        for (number, shot) in (0..FEW).zip(FEW as i32..) {
            let then = after - 2.5 - number as f64 * 2.5 - if is_left { 0.0 } else { 0.7 };
            if then < -0.5 {
                break;
            }
            if then >= LASTS {
                continue;
            }
            let at = (x, (44 + number * 17 % 46) as f64);
            let rocket = Rocket::turn(if is_left { number } else { number + 4 });
            if then < 0.0 {
                launch(brush, then * RISES / 0.5, &Launch { from, to: at, rocket, behind: Behind::Nothing });
            } else {
                brush.burst(shot * key, then, at, rocket, Strength::Whole);
            }
        }
    }

    fn rain(&self, brush: &mut Brush, after: f64, reach: f64) {
        for (index, particle) in self.particles.iter().take(520).enumerate() {
            let part = ease(after, 27.6 + particle.delay * 0.66, 29.24 + particle.size * 0.64);
            if part <= 0.0 || part >= 1.0 {
                continue;
            }
            let blanket = self.blankets.get(index % self.blankets.len().max(1));
            let (x, y) = blanket.map_or((240.0, 214.0), |blanket| (blanket.x, blanket.foot));
            let x = between(240.0 + reach * particle.cos * particle.radius, x, part);
            let y = between(44.0 + 31.0 * particle.sin, y, part * part);
            let rocket = match index {
                _ if index % 6 == 0 => Rocket::turn(index),
                _ if index % 4 != 0 => Rocket::Gold,
                _ => Rocket::Ice,
            };
            brush.star((x, y), rocket, (PI * part).sin());
        }
    }

    fn place(&self, brush: &mut Brush, place: &Place, then: f64) {
        let columns = place.columns as f64;
        let room = (brush.width * 0.91).min(430.0).min(columns * 109.0) / columns;
        let lane = place.lane as f64 + 0.5 - columns / 2.0;
        let (far, turn) = (lane.abs(), if place.wave % 2 == 1 { 1.0 } else { -1.0 });
        let y = if place.columns == 1 { 60.0 } else { 56.0 + 8.0 * far + turn * (12.0 - 11.0 * far) };
        let (at, rocket) = ((240.0 + lane * room, y), place.rocket);
        if then < 0.0 {
            let from = roof(self.boards, sign(lane), brush.width);
            return launch(brush, then * RISES / 0.5, &Launch { from, to: at, rocket, behind: Behind::Nothing });
        }
        let first = 43 + (place.wave * 97 + place.lane * 151) % 1200;
        let Some(face) = &place.face else {
            return brush.burst(first as i32, then * 2.4 / place.interval, at, rocket, Strength::Whole);
        };
        let speed = (place.interval / 1.25).min(1.0);
        brush.burst(first as i32, then * 2.25 / speed, at, rocket, Strength::BehindAFace);
        self.face(brush, (place, face), (then, speed), (at, room, first));
    }

    fn face(
        &self,
        brush: &mut Brush,
        (place, face): (&Place, &Face),
        (then, speed): (f64, f64),
        ((x, y), room, first): ((f64, f64), f64, usize),
    ) {
        let high = (1.5 * face.height).min(62.0).min(room * 0.77 * face.height / face.width);
        for (index, star) in face.stars.iter().enumerate() {
            let particle = &self.particles[(first + index) % self.particles.len()];
            let since = then / speed - particle.delay * 0.025;
            if since <= 0.0 {
                continue;
            }
            let gone = ((then - place.interval) / speed + 0.46 - 0.24 * particle.delay).max(0.0);
            if gone >= 0.62 {
                continue;
            }
            let open = 1.0 - (-since * 15.0).exp();
            let right = star.x * high * open + particle.cos * 25.0 * gone;
            let down = star.y * high * open + particle.sin * 12.0 * gone + gone * gone * (65.0 + 96.0 * particle.size);
            let shown = star.brightness.powf(0.84) * (1.0 - gone * 2.0).max(0.0) * (since * 8.0).min(1.0);
            let rocket = match if gone > 0.09 { place.rocket } else { star.rocket } {
                Rocket::Gold if star.brightness > 0.82 && particle.drift > 0.8 => Rocket::Ice,
                Rocket::Orange if particle.drift > 0.75 => Rocket::Red,
                rocket => rocket,
            };
            brush.star_in_the_sky((x + right, y + down), rocket, particle.radius, shown);
        }
    }
}
