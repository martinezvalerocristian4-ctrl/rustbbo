use assets::image::Rgba;
use render::{Blend, DrawList, Quad, TexRect};

use super::brush::{CREAM, Glow, Mark};
use crate::engine::assets::{AssetStore, Decoded};

const SIDE: u32 = 48;
const HALO_SIDE: u32 = 256;
const PICTURES: [&str; 3] = ["year_show_drone", "year_show_halo", "year_show_core"];
type Stops = &'static [(f64, f64)];
const DRONE: Stops = &[(0.0, 0.733), (0.22, 0.27), (0.55, 0.098), (1.0, 0.0)];
const HALO: Stops = &[(0.0, 1.0), (1.0, 0.0)];
const SPOT: Stops = &[(0.0, 1.0), (1.0, 0.0)];

#[derive(Clone, Copy)]
pub struct Lights {
    drone: TexRect,
    halo: TexRect,
    core: TexRect,
    white: TexRect,
}

fn strength(stops: Stops, far: f64) -> f64 {
    let pairs = stops.windows(2).find(|pair| far <= pair[1].0);
    pairs.map_or(0.0, |pair| pair[0].1 + (pair[1].1 - pair[0].1) * (far - pair[0].0) / (pair[1].0 - pair[0].0))
}

fn disc(stops: Stops, side: u32) -> Rgba {
    let half = f64::from(side) / 2.0;
    let mut pixels = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let far = (f64::from(x) + 0.5 - half).hypot(f64::from(y) + 0.5 - half) / half;
            pixels.extend([(strength(stops, far) * 255.0).round() as u8; 4]);
        }
    }
    Rgba { width: side, height: side, pixels }
}

fn beyond(color: u32) -> u32 {
    let part = |shift: u32| ((CREAM >> shift) & 255).saturating_sub((color >> shift) & 255) << shift;
    part(16) | part(8) | part(0)
}

impl Lights {
    pub fn of(assets: &mut AssetStore, white: TexRect) -> Option<Self> {
        let mut found = [TexRect::default(); 3];
        let side = |name: &str| if name == PICTURES[1] { HALO_SIDE } else { SIDE };
        for ((name, stops), found) in PICTURES.into_iter().zip([DRONE, HALO, SPOT]).zip(&mut found) {
            if !assets.contains(name) {
                assets.adopt(name, Decoded::Image(disc(stops, side(name))));
            }
            *found = assets.peek_image(name)?;
        }
        let [drone, halo, core] = found;
        Some(Self { drone, halo, core, white })
    }

    pub fn draw(&self, marks: &[Mark], (left, top): (f64, f64), unit: f64, shown: f64, out: &mut DrawList) {
        let place = |(x, y): (f64, f64)| ((left + x * unit) as f32, (top + y * unit) as f32);
        let mut add = |tex: TexRect, at: (f64, f64), radius: f64, color: u32, alpha: f64| {
            let (x, y) = place((at.0 - radius, at.1 - radius));
            let side = (radius * 2.0 * unit) as f32;
            out.push(Quad::sprite(tex, x, y, false).scaled(side, side).tint(color, 255).opacity((alpha * shown) as f32).blend(Blend::Add));
        };
        let mut flat = Vec::new();
        for mark in marks {
            match *mark {
                Mark::Glow { glow: Glow::Halo, at, radius, color, alpha } => add(self.halo, at, radius, color, alpha),
                Mark::Glow { glow: Glow::Drone, at, radius, color, alpha } => {
                    add(self.drone, at, radius, color, alpha);
                    add(self.core, at, radius / 4.0, color, alpha);
                    add(self.core, at, radius / 8.0, beyond(color), alpha);
                }
                Mark::Light { at, size, color, alpha } => flat.push((at, size, 0.0, color, alpha, Blend::Add)),
                Mark::Paint { at, size, slant, color, alpha } => flat.push((at, size, slant, color, alpha, Blend::Normal)),
                Mark::Burst { .. } | Mark::Star { .. } => {}
            }
        }
        for (at, size, slant, color, alpha, blend) in flat {
            let (x, y) = place(at);
            let quad = Quad {
                axis_x: [(size.0 * unit) as f32, (slant * unit) as f32],
                axis_y: [0.0, (size.1 * unit) as f32],
                ..Quad::sprite(self.white, x, y, false)
            };
            out.push(quad.tint(color, 255).opacity((alpha * shown) as f32).blend(blend));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_light_fades_from_its_middle_to_nothing() {
        for stops in [DRONE, HALO, SPOT] {
            let line: Vec<f64> = (0..=10).map(|step| strength(stops, f64::from(step) / 10.0)).collect();
            assert!(line.windows(2).all(|pair| pair[0] >= pair[1]) && line[0] > 0.7 && line[10] == 0.0, "{line:?}");
        }
        assert_eq!((beyond(CREAM), beyond(0xFF_0000)), (0, 0x00_F8E6));
    }
}
