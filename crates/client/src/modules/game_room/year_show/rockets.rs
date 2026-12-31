use std::hash::{Hash, Hasher};

use ahash::{AHashMap, AHasher};
use assets::furni::{EmissionShape, Emitter, ParticleKind};
use render::{Blend, ComposeKind, Quad, TexRect};
use room::animation::Dice;
use room::furni::Emission;

use super::brush::{Depth, Mark, next_random, part_of};
use super::stage::Frame as Sight;
use crate::engine::compose::{Compositions, ImageKey};
use crate::host::{Frame, State};

const SHEET: &str = "picnic_blasters";
const CELL: u16 = 36;
const STAR: u16 = 6;
const STAR_FROM: u16 = 15;
const SPARK: u16 = 12;
const CANVAS: u16 = 320;
const MIDDLE: f64 = 160.0;
const BLACK: u32 = 0;
const GRAVITY: f64 = 20.0;
const SKY: f64 = f32::MAX as f64 * 0.99;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rocket {
    Green,
    Red,
    Gold,
    Pink,
    Rings,
    Ice,
    Teal,
    Violet,
    Orange,
}

impl Rocket {
    pub const IN_TURNS: [Self; 8] = [Self::Gold, Self::Pink, Self::Green, Self::Rings, Self::Red, Self::Teal, Self::Violet, Self::Orange];

    pub fn turn(number: usize) -> Self {
        Self::IN_TURNS[number % Self::IN_TURNS.len()]
    }

    pub fn frames(self) -> &'static [u16] {
        match self {
            Self::Green | Self::Red | Self::Teal | Self::Orange => &[0, 1],
            Self::Gold => &[1],
            Self::Pink | Self::Violet => &[0, 2, 4, 6, 10, 12, 14],
            Self::Rings | Self::Ice => &[0, 1, 2, 3, 4, 5],
        }
    }

    pub fn shine_in_the_sky(self) -> f64 {
        match self {
            Self::Rings => 0.85,
            Self::Ice | Self::Pink | Self::Violet => 1.16,
            Self::Green | Self::Red | Self::Gold | Self::Teal | Self::Orange => 1.45,
        }
    }

    fn row(self) -> u16 {
        self as u16 * CELL
    }

    fn recipe(self) -> Option<Recipe> {
        let sparks = Recipe {
            seed: 1,
            count: 300,
            each: 30,
            pulse: 1,
            fuse: 20,
            force: 280.0,
            friction: 0.15,
            energy: 170.0,
            life: 20.0,
            fades: 0.5,
            frames: 2,
            shape: EmissionShape::Sphere,
        };
        Some(match self {
            Self::Green | Self::Teal => sparks,
            Self::Red | Self::Orange => {
                Recipe { seed: 2, each: 40, fuse: 15, force: 300.0, energy: 150.0, life: 150.0, fades: 1.0, ..sparks }
            }
            Self::Gold => Recipe {
                seed: 3,
                count: 150,
                fuse: 5,
                force: 570.0,
                friction: 0.25,
                energy: 290.0,
                life: 100.0,
                fades: 1.0,
                shape: EmissionShape::Plane,
                ..sparks
            },
            Self::Pink | Self::Violet => Recipe {
                seed: 4,
                each: 20,
                pulse: 4,
                fuse: 15,
                force: 370.0,
                friction: 0.13,
                energy: 120.0,
                fades: 1.0,
                frames: 22,
                ..sparks
            },
            Self::Rings => Recipe {
                seed: 6,
                count: 280,
                each: 70,
                pulse: 15,
                fuse: 22,
                force: 380.0,
                energy: 160.0,
                life: 40.0,
                fades: 0.35,
                frames: 24,
                ..sparks
            },
            Self::Ice => return None,
        })
    }
}

#[derive(Debug, Clone, Copy)]
struct Recipe {
    seed: u32,
    count: usize,
    each: usize,
    pulse: i32,
    fuse: i32,
    force: f64,
    friction: f64,
    energy: f64,
    life: f64,
    fades: f32,
    frames: u16,
    shape: EmissionShape,
}

impl Recipe {
    fn emitter(&self) -> Emitter {
        Emitter {
            id: 0,
            sprite: None,
            max_particles: self.count,
            particles_per_frame: self.each,
            burst_pulse: self.pulse,
            fuse_time: self.fuse,
            force: self.force,
            direction: -1.0,
            gravity: GRAVITY,
            air_friction: self.friction,
            energy: self.energy,
            shape: self.shape,
            particles: vec![ParticleKind { life_time: self.life, fades: false, frames: Vec::new() }],
        }
    }

    fn spark(&self) -> (u16, u16) {
        if self.frames == 2 { ((CELL - SPARK) / 2, SPARK) } else { (0, CELL) }
    }
}

struct Luck(u32);

impl Dice for Luck {
    fn unit(&mut self) -> f64 {
        self.0 = next_random(self.0);
        part_of(self.0)
    }
}

struct Burst {
    rocket: Rocket,
    recipe: Recipe,
    emitter: Emitter,
    emission: Emission,
    luck: Luck,
    tick: Option<u32>,
    origin: f64,
    is_shown: bool,
}

impl Burst {
    fn new(rocket: Rocket) -> Option<Self> {
        let recipe = rocket.recipe()?;
        let emitter = recipe.emitter();
        let mut luck = Luck(301 + recipe.seed * 173);
        luck.unit();
        let mut emission = Emission::new(&emitter);
        for _ in 0..recipe.fuse {
            emission.step(&emitter, &mut luck);
        }
        Some(Self { rocket, recipe, emitter, emission, luck, tick: None, origin: 0.0, is_shown: true })
    }

    fn follows(&self, rocket: Rocket, tick: u32) -> bool {
        self.rocket == rocket && self.tick.is_none_or(|known| known <= tick)
    }

    fn step(&mut self) {
        self.emission.step(&self.emitter, &mut self.luck);
        if self.tick.is_none() {
            self.origin = (self.emission.at().y + 0.5).floor();
        }
        self.tick = Some(self.tick.map_or(0, |tick| tick + 1));
    }

    fn places(&self) -> impl ExactSizeIterator<Item = (f64, f64, u16)> {
        self.emission.particles().map(|(at, age)| {
            let (x, y) = ((MIDDLE + at.x - at.z).floor(), (MIDDLE + at.y - self.origin + (at.x + at.z) / 2.0).floor());
            (x, y, age.rem_euclid(i32::from(self.recipe.frames)) as u16)
        })
    }

    fn advance(&mut self, to: u32, (sheet, white): (TexRect, TexRect), quads: &mut Vec<Quad>) {
        let (margin, side) = self.recipe.spark();
        let half = f64::from(side / 2);
        while self.tick.is_none_or(|tick| tick < to) {
            self.step();
            if self.recipe.fades >= 1.0 && self.tick != Some(to) {
                continue;
            }
            quads.push(black(white).opacity(self.recipe.fades));
            quads.extend(self.places().filter_map(|(x, y, frame)| {
                let tex = sheet.sub(frame * CELL + margin, self.rocket.row() + margin, side, side)?;
                Some(Quad::sprite(tex, (x - half) as f32, (y - half) as f32, false))
            }));
        }
    }
}

fn black(white: TexRect) -> Quad {
    Quad::sprite(white, 0.0, 0.0, false).scaled(f32::from(CANVAS), f32::from(CANVAS)).tint(BLACK, 255)
}

fn image_key(key: i32, rocket: Rocket) -> ImageKey {
    let mut hasher = AHasher::default();
    ("year show", key, rocket).hash(&mut hasher);
    ImageKey(hasher.finish())
}

#[derive(Default)]
pub struct Rockets {
    bursts: AHashMap<i32, Burst>,
    quads: Vec<Quad>,
}

impl Rockets {
    fn picture(
        &mut self,
        compositions: &mut Compositions,
        textures: (TexRect, TexRect),
        (key, rocket, tick): (i32, Rocket, u32),
    ) -> Option<TexRect> {
        if self.bursts.get(&key).is_none_or(|burst| !burst.follows(rocket, tick)) {
            self.bursts.insert(key, Burst::new(rocket)?);
        }
        let burst = self.bursts.get_mut(&key)?;
        burst.is_shown = true;
        let (image, version) = (image_key(key, rocket), u64::from(tick));
        if burst.tick == Some(tick)
            && let Some(known) = compositions.shown(image, version)
        {
            return Some(known);
        }
        let before = compositions.latest(image).filter(|_| burst.tick.is_some());
        self.quads.clear();
        self.quads.push(before.map_or_else(|| black(textures.1), |before| Quad::sprite(before, 0.0, 0.0, false)));
        burst.advance(tick, textures, &mut self.quads);
        let side = u32::from(CANVAS);
        Some(compositions.request_version(image, version, (side, side), ComposeKind::Image, &self.quads))
    }

    pub fn draw(&mut self, state: &mut State, marks: &[Mark], sight: &Sight, (sky, front): (f64, f64), frame: &mut Frame) {
        let Some(boot) = state.boot.clone() else { return };
        let Some(sheet) = state.assets.image(SHEET, || boot.content.ui.url(SHEET)) else { return };
        let textures = (sheet, state.screen.white);
        self.bursts.values_mut().for_each(|burst| burst.is_shown = false);
        for mark in marks {
            match *mark {
                Mark::Burst { key, at, rocket, tick, alpha } => {
                    let Some(picture) = self.picture(&mut state.compositions, textures, (key, rocket, tick)) else { continue };
                    let quad = sight.behind(&state.screen, picture, sight.dot(at, CANVAS / 2), CANVAS);
                    frame.painter.push_undyed(SKY, quad.opacity((alpha * sky) as f32).blend(Blend::Add));
                }
                Mark::Star { at, rocket, frame: number, alpha, depth } => {
                    let Some(tex) = sheet.sub(number * CELL + STAR_FROM, rocket.row() + STAR_FROM, STAR, STAR) else { continue };
                    let dot = sight.dot(at, STAR / 2);
                    match depth {
                        Depth::Sky => {
                            let quad = sight.behind(&state.screen, tex, dot, STAR);
                            frame.painter.push_undyed(SKY, quad.opacity((alpha * sky) as f32).blend(Blend::Add));
                        }
                        Depth::Front => {
                            let side = (f64::from(STAR) * sight.pixel) as f32;
                            let quad = Quad::sprite(tex, dot.0 as f32, dot.1 as f32, false).scaled(side, side);
                            frame.overlay.push(quad.opacity((alpha * front) as f32).blend(Blend::Add));
                        }
                    }
                }
                Mark::Glow { .. } | Mark::Light { .. } | Mark::Paint { .. } => {}
            }
        }
        self.bursts.retain(|_, burst| burst.is_shown);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Moment = (Rocket, u32, usize, f64, f64, u32);

    const OF_THE_REFERENCE: [Moment; 20] = [
        (Rocket::Green, 0, 60, 9677.0, 9581.0, 0),
        (Rocket::Green, 6, 240, 38691.0, 39276.0, 90),
        (Rocket::Green, 20, 191, 29550.0, 35767.0, 75),
        (Rocket::Green, 47, 0, 0.0, 0.0, 0),
        (Rocket::Red, 0, 80, 12514.0, 12751.0, 0),
        (Rocket::Red, 6, 320, 50157.0, 52002.0, 120),
        (Rocket::Red, 20, 299, 46485.0, 53756.0, 115),
        (Rocket::Red, 47, 241, 37205.0, 51419.0, 148),
        (Rocket::Gold, 0, 60, 9808.0, 10303.0, 0),
        (Rocket::Gold, 6, 150, 23928.0, 24212.0, 60),
        (Rocket::Gold, 20, 132, 20787.0, 22867.0, 53),
        (Rocket::Gold, 47, 90, 13192.0, 17480.0, 54),
        (Rocket::Pink, 0, 40, 6289.0, 6414.0, 40),
        (Rocket::Pink, 6, 60, 9173.0, 9143.0, 320),
        (Rocket::Pink, 20, 114, 17768.0, 18618.0, 920),
        (Rocket::Pink, 47, 99, 16121.0, 19239.0, 859),
        (Rocket::Rings, 0, 70, 11442.0, 11169.0, 140),
        (Rocket::Rings, 6, 70, 11895.0, 11486.0, 560),
        (Rocket::Rings, 20, 114, 19416.0, 19939.0, 1914),
        (Rocket::Rings, 47, 125, 20478.0, 26514.0, 935),
    ];

    #[test]
    fn every_rocket_opens_as_in_the_reference() {
        for (rocket, tick, count, across, down, frames) in OF_THE_REFERENCE {
            let mut burst = Burst::new(rocket).expect("a rocket that opens");
            (0..=tick).for_each(|_| burst.step());
            let sum = burst.places().fold((0.0, 0.0, 0), |sum, (x, y, frame)| (sum.0 + x, sum.1 + y, sum.2 + u32::from(frame)));
            assert_eq!((burst.places().len(), sum), (count, (across, down, frames)), "{rocket:?} at {tick}");
        }
    }

    #[test]
    fn a_trail_is_kept_only_by_the_rockets_that_fade() {
        let textures = (TexRect { page: 1, x: 0, y: 0, w: 864, h: 324 }, TexRect { page: 0, x: 0, y: 0, w: 1, h: 1 });
        let layers = |rocket: Rocket| {
            let (mut burst, mut quads) = (Burst::new(rocket).expect("a rocket that opens"), Vec::new());
            burst.advance(4, textures, &mut quads);
            quads.iter().filter(|quad| quad.tex == textures.1).count()
        };
        assert_eq!((layers(Rocket::Green), layers(Rocket::Red)), (5, 1));
        assert!(Burst::new(Rocket::Ice).is_none());
    }

    #[test]
    fn a_burst_goes_on_and_begins_again_when_the_time_goes_back() {
        let mut burst = Burst::new(Rocket::Gold).expect("a rocket that opens");
        assert!(burst.follows(Rocket::Gold, 0));
        (0..=5).for_each(|_| burst.step());
        assert!(burst.follows(Rocket::Gold, 5) && !burst.follows(Rocket::Gold, 4) && !burst.follows(Rocket::Red, 6));
    }
}
