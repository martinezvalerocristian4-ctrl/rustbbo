use assets::image::Rgba;
use render::{DrawList, Quad, TexRect};

use super::brush::{between, ease, next_random};
use super::show::{Billboard, Spot};
use super::stops::LASTS;
use crate::engine::assets::{AssetStore, Decoded};
use crate::host::{Screen, State};
use crate::scene::painter::Painter;

const WIDE: f64 = 330.0;
const HIGH: f64 = 294.0;
const LARGEST_PICTURE: (f64, f64) = (1280.0, 800.0);
const LAMP: &str = "room_info15_lamp1";
const BLANKET: &str = "room_pcnc15_blanket";
const BOARD: &str = "ads_background";
pub const HEART_SIGN: u32 = 11;
const OVER_THE_HEAD: f64 = 100.0;
const LAMP_LIGHT: f64 = 0.22;
const BOARD_WIDTH: f64 = 512.0;
const STARS: u32 = 1650;
const SEED: u32 = 2027;
const STRIPS: i32 = 98;
const WHITE: u32 = 0xFF_FFFF;
const DUSK_SIDE: u32 = 256;
const DUSK_PICTURE: &str = "year_show_dusk";
const NIGHT: [(f64, u32); 5] = [(0.0, 0x07_1433), (0.24, 0x19_3776), (0.48, 0x53_488F), (0.71, 0x1B_376A), (1.0, 0x09_1938)];
const SHADE: [(f64, u32, f64); 5] =
    [(0.0, 0x06_0E39, 0.125), (0.4, 0x0B_1646, 0.329), (0.56, 0x09_0F3D, 0.722), (0.77, 0x09_0E37, 0.4), (1.0, 0x07_112B, 0.439)];
const DUSK: [(f64, u32, f64); 3] = [(0.0, 0xFF_A293, 1.0), (0.48, 0xDC_7099, 0.467), (1.0, 0x97_4BB0, 0.0)];
const DUSK_MIDDLE: (f64, f64, f64) = (240.0, 156.0, 169.0);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub unit: f64,
    pub left: f64,
    pub top: f64,
    pub pixel: f64,
    size: (f64, f64),
}

fn dusk(assets: &mut AssetStore) -> Option<TexRect> {
    if !assets.contains(DUSK_PICTURE) {
        let half = f64::from(DUSK_SIDE) / 2.0;
        let mut pixels = Vec::with_capacity((DUSK_SIDE * DUSK_SIDE * 4) as usize);
        for (y, x) in (0..DUSK_SIDE).flat_map(|y| (0..DUSK_SIDE).map(move |x| (y, x))) {
            let far = (f64::from(x) + 0.5 - half).hypot(f64::from(y) + 0.5 - half) / half;
            let (color, alpha) = color_at(&DUSK, far);
            pixels.extend([16, 8, 0].map(|shift| (f64::from((color >> shift) & 255) * alpha).round() as u8));
            pixels.push((alpha * 255.0).round() as u8);
        }
        assets.adopt(DUSK_PICTURE, Decoded::Image(Rgba { width: DUSK_SIDE, height: DUSK_SIDE, pixels }));
    }
    assets.peek_image(DUSK_PICTURE)
}

fn mixed(from: u32, to: u32, part: f64) -> u32 {
    [16, 8, 0].into_iter().fold(0, |mixed, shift| {
        let [from, to] = [from, to].map(|color| f64::from((color >> shift) & 255));
        mixed | ((between(from, to, part).round() as u32) << shift)
    })
}

fn color_at(stops: &[(f64, u32, f64)], at: f64) -> (u32, f64) {
    let Some(pair) = stops.windows(2).find(|pair| at <= pair[1].0) else { return (stops[stops.len() - 1].1, stops[stops.len() - 1].2) };
    let part = (at - pair[0].0) / (pair[1].0 - pair[0].0);
    (mixed(pair[0].1, pair[1].1, part), between(pair[0].2, pair[1].2, part))
}

fn pixel((width, height): (f64, f64)) -> f64 {
    (width / LARGEST_PICTURE.0).max(height / LARGEST_PICTURE.1).round().max(1.0)
}

fn behind(screen: &Screen, tex: TexRect, (x, y): (f64, f64), (wide, high): (f64, f64)) -> Quad {
    let (left, top) = screen.unzoom(x as f32, y as f32);
    let factor = f64::from(screen.room_factor());
    Quad::sprite(tex, left, top, false).scaled((wide / factor) as f32, (high / factor) as f32)
}

impl Frame {
    pub fn of((width, height): (i32, i32)) -> Self {
        let size = (f64::from(width), f64::from(height));
        let unit = (size.0 / WIDE).min(size.1 / HIGH);
        Self { unit, left: size.0 / 2.0 - 240.0 * unit, top: (size.1 - HIGH * unit) / 2.0, pixel: pixel(size), size }
    }

    pub fn dot(&self, (x, y): (f64, f64), half: u16) -> (f64, f64) {
        let snapped = |value: f64| ((value / self.pixel + 0.5).floor() - f64::from(half)) * self.pixel;
        (snapped(self.left + x * self.unit), snapped(self.top + y * self.unit))
    }

    pub fn behind(&self, screen: &Screen, tex: TexRect, dot: (f64, f64), side: u16) -> Quad {
        let side = f64::from(side) * self.pixel;
        behind(screen, tex, dot, (side, side))
    }

    pub fn width(&self) -> f64 {
        self.size.0 / self.unit
    }

    fn inside(&self, (x, y): (f64, f64)) -> (f64, f64) {
        ((x - self.left) / self.unit, (y - self.top) / self.unit)
    }

    pub fn shade(&self, white: TexRect, ms: f64, out: &mut DrawList) {
        let total = LASTS as f64;
        let shown = (1.0 - ease(ms, total - 2_000.0, total)) * (1.0 - 0.37 * ease(ms, 29_900.0, 30_300.0));
        let shown = shown * ease(ms, 0.0, 950.0) * (1.0 - ease(ms, total - 420.0, total));
        let high = self.size.1 / f64::from(STRIPS);
        for strip in 0..STRIPS {
            let (color, alpha) = color_at(&SHADE, (f64::from(strip) + 0.5) / f64::from(STRIPS));
            let [from, to] = [strip, strip + 1].map(|edge| (f64::from(edge) * high).round() as f32);
            let quad = Quad::sprite(white, 0.0, from, false).scaled(self.size.0 as f32, to - from);
            out.push(quad.tint(color, 255).opacity((alpha * shown) as f32));
        }
    }

    pub fn sky_shown(ms: f64) -> f64 {
        let total = LASTS as f64;
        ease(ms, 0.0, 950.0) * (1.0 - ease(ms, total - 2_000.0, total))
    }

    pub fn night(&self, state: &mut State, ms: f64, painter: &mut Painter) {
        let shown = Self::sky_shown(ms);
        if shown <= 0.0 {
            return;
        }
        let white = state.screen.white;
        let dusk = dusk(&mut state.assets);
        let screen = &state.screen;
        let mut order = f64::from(f32::MAX);
        let mut place = |tex: TexRect, (x, y): (f64, f64), (wide, high): (f64, f64), color: u32, alpha: f64| {
            let at = (self.left + x * self.unit, self.top + y * self.unit);
            order -= f64::from(f32::MAX) * 1e-6;
            let quad = behind(screen, tex, at, (wide * self.unit, high * self.unit));
            painter.push_undyed(order, quad.tint(color, 255).opacity((alpha * shown) as f32));
        };
        let (left, top) = self.inside((0.0, 0.0));
        let wide = self.width();
        let sky: Vec<(f64, u32, f64)> = NIGHT.iter().map(|&(at, color)| (at, color, 1.0)).collect();
        let bottom = self.size.1 / self.unit + top;
        let high = (bottom - top) / f64::from(STRIPS);
        for strip in 0..STRIPS {
            let y = top + f64::from(strip) * high;
            place(white, (left, y), (wide, high), color_at(&sky, ((y + high / 2.0) / HIGH).clamp(0.0, 1.0)).0, 1.0);
        }
        let (x, y, radius) = DUSK_MIDDLE;
        if let Some(dusk) = dusk {
            place(dusk, (x - radius, y - radius), (radius * 2.0, radius * 2.0), WHITE, 1.0);
        }
        let mut seed = SEED;
        let mut random = |most: u32| {
            seed = next_random(seed);
            ((u64::from(seed) * u64::from(most)) >> 32) as u32
        };
        for star in 0..STARS {
            let at = (f64::from(random(1024)) - 272.0, f64::from(random(520)) - 200.0);
            let side = if star % 6 == 0 { 1.0 } else { 0.6 };
            let (color, alpha) = if random(3) != 0 { (0xC1_E6FF, 0.6) } else { (0xFF_F8E4, 0.93) };
            place(white, at, (side, side), color, alpha);
            if star % 31 == 0 {
                place(white, (at.0 - 1.0, at.1), (3.0, 0.6), color, alpha);
                place(white, (at.0, at.1 - 1.0), (0.6, 3.0), color, alpha);
            }
        }
    }
}

#[derive(Default)]
pub struct Found {
    pub lamps: Vec<Spot>,
    pub blankets: Vec<Spot>,
    pub boards: Vec<(f64, f64, f64, String)>,
}

impl Found {
    pub fn look(&mut self, state: &State, frame: &Frame, signs: &[(i32, f64)]) {
        self.lamps.clear();
        self.blankets.clear();
        self.boards.clear();
        let (Some(boot), Some(room)) = (state.boot.as_ref(), state.room.as_ref()) else { return };
        let factor = f64::from(state.screen.room_factor());
        let kind = |type_id| boot.gamedata.furnidata.floor(type_id).map(|kind| &*kind.classname);
        let seen = state.furni.floor.iter().filter_map(|(id, furni)| Some((id, kind(furni.object.type_id)?, furni)));
        let mut seen: Vec<_> = seen.filter(|(_, class, _)| [LAMP, BLANKET, BOARD].contains(class)).collect();
        seen.sort_unstable_by_key(|(id, ..)| **id);
        for (_, class, furni) in seen {
            let Some((x, y, _)) = room.screen(furni.motion.position()) else { continue };
            let layers = furni.visual.layers();
            if class == BOARD {
                let url = furni.visual.branding().and_then(|branding| branding.url());
                let name = url.and_then(|url| url.rsplit('/').next()).unwrap_or_default();
                for layer in layers.iter().filter(|layer| layer.external && layer.frame.w > 0) {
                    let at = frame.inside(state.screen.on_screen((x + f64::from(layer.x), y + f64::from(layer.y))));
                    let scale = factor * f64::from(layer.frame.w) / (BOARD_WIDTH * frame.unit);
                    self.boards.push((at.0, at.1, scale, name.to_owned()));
                }
                continue;
            }
            let ends =
                layers.iter().map(|layer| (layer.x, layer.y, layer.x + i32::from(layer.frame.w), layer.y + i32::from(layer.frame.h)));
            let around = ends.reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)));
            let is_lamp = class == LAMP;
            let (right, down) = around.map_or((0.0, 0.0), |(left, top, right, bottom)| {
                let high = f64::from(bottom - top);
                (f64::from(left + right) / 2.0, f64::from(top) + high * if is_lamp { LAMP_LIGHT } else { 0.5 })
            });
            let at = frame.inside(state.screen.on_screen((x + right, y + down)));
            let foot = if is_lamp { frame.inside(state.screen.on_screen((x, y))).1 } else { at.1 };
            let spot = Spot { x: at.0, y: at.1, foot, sign: None, is_mine: false };
            if is_lamp { self.lamps.push(spot) } else { self.blankets.push(spot) }
        }
        let mine = state.me.as_ref().map(|me| me.id);
        for &(index, since) in signs {
            let Some(unit) = state.units.get(index) else { continue };
            let Some((x, y, _)) = room.screen(unit.motion.position()) else { continue };
            let foot = state.screen.on_screen((x, y));
            let head = (foot.0, foot.1 - OVER_THE_HEAD * factor.abs());
            let (at, foot) = (frame.inside(head), frame.inside(foot).1);
            self.blankets.push(Spot { x: at.0, y: at.1, foot, sign: Some(since), is_mine: mine == Some(unit.info.web_id) });
        }
    }

    pub fn billboards(&self) -> Vec<Billboard<'_>> {
        self.boards.iter().map(|(x, y, scale, name)| Billboard { x: *x, y: *y, scale: *scale, name }).collect()
    }
}

pub fn holds_a_heart(state: &State, index: i32) -> bool {
    state.units.get(index).is_some_and(|unit| unit.actions.sign() == Some(HEART_SIGN))
}
