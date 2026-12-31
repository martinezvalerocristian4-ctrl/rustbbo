use std::f64::consts::{PI, TAU};

use super::brush::{AMBER, Brush, CREAM, GREEN, Mark, PALE, Particle, between, clamp, ease, particles};
use super::crowd::Place;
use super::duck::Duck;
use super::monument::Monument;
use super::shapes::{Heart, Point, heart, number, title};
use super::sky::Sky;
use super::stops::{LASTS, Stop};

const SECONDS: f64 = LASTS as f64 / 1000.0;
const MIDDLE: (f64, f64) = (240.0, 64.0);
const YEAR: u32 = 2027;
const LEAST_PARTICLES: usize = 1880;
const CRIKEY: [u32; 4] = [0xFF_F9C4, 0xBA_FF71, GREEN, 0x14_D997];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub x: f64,
    pub y: f64,
    pub foot: f64,
    pub sign: Option<f64>,
    pub is_mine: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Billboard<'b> {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
    pub name: &'b str,
}

pub struct Scene<'s> {
    pub blankets: &'s [Spot],
    pub lamps: &'s [Spot],
    pub boards: &'s [Billboard<'s>],
    pub places: &'s [Place],
    pub width: f64,
}

type Corner = (f64, f64);
type Pane = (f64, f64, f64, f64, u8);

const BOARDS: [(&str, &[Corner], &[Pane]); 3] = [
    ("picnic_c.png", &[(366.0, 93.0), (512.0, 166.0)], &[(405.0, 175.0, 44.0, 30.0, 0)]),
    (
        "picnic_b.png",
        &[(0.0, 166.0), (47.0, 190.0), (365.0, 31.0), (512.0, 104.0)],
        &[(82.0, 339.0, -41.0, 70.0, 1), (273.0, 141.0, -44.0, 26.0, 2), (416.0, 117.0, 44.0, 30.0, 3)],
    ),
    (
        "picnic_a.png",
        &[(0.0, 104.0), (239.0, 224.0), (302.0, 192.0), (444.0, 263.0)],
        &[
            (2.0, 166.0, 74.0, 29.0, 4),
            (130.0, 231.0, 43.0, 26.0, 6),
            (131.0, 336.0, 41.0, 72.0, 5),
            (246.0, 230.0, -16.0, 22.0, 7),
            (274.0, 216.0, -16.0, 22.0, 8),
            (274.0, 253.0, -16.0, 22.0, 6),
            (246.0, 304.0, -16.0, 22.0, 9),
        ],
    ),
];

pub struct Show {
    heart: Heart,
    numbers: Vec<Vec<Point>>,
    year: Vec<Point>,
    monument: Monument,
    duck: Duck,
    last_duck: Vec<Point>,
    particles: Vec<Particle>,
}

fn signed(spot: &Spot) -> f64 {
    spot.sign.unwrap_or(0.0)
}

impl Show {
    pub fn new(stop: &Stop) -> Self {
        let heart = heart();
        let numbers: Vec<Vec<Point>> = (0..=10).map(number).collect();
        let mut year = number(YEAR);
        if stop.is_australia {
            year.iter_mut().for_each(|point| (point.x, point.y) = (point.x * 0.88, point.y * 0.88 + 11.0));
            year.extend(title("CRIKEY!", 20.0, 1.67, CRIKEY));
        }
        let mut monument = Monument::new(stop);
        let mut duck = Duck::new(&heart);
        let last_duck = duck.at(13.02).to_vec();
        let longest =
            numbers.iter().map(Vec::len).chain([heart.points.len(), year.len(), LEAST_PARTICLES, last_duck.len(), monument.at(0.0).len()]);
        let particles = particles(longest.max().unwrap_or_default());
        Self { heart, numbers, year, monument, duck, last_duck, particles }
    }

    pub fn draw(&mut self, seconds: f64, scene: &Scene, marks: &mut Vec<Mark>) {
        marks.clear();
        if !(0.0..=SECONDS).contains(&seconds) {
            return;
        }
        let brush = &mut Brush::new(marks, seconds, scene.width);
        for board in scene.boards {
            houses(brush, seconds, board);
        }
        if seconds >= 30.0 {
            let Scene { boards, blankets, places, .. } = *scene;
            Sky { particles: &self.particles, places, boards, blankets }.finale(brush, seconds);
        }
        self.lamps(brush, seconds, scene);
        if seconds < 6.1 {
            self.signs(brush, seconds, scene.blankets);
        }
        if seconds >= 30.0 {
            let faster = seconds + 1.6 * ease(seconds, 31.35, 32.5);
            if faster < 34.0 {
                self.new_year(brush, faster);
            }
        } else if seconds >= 1.5 {
            self.drones(brush, seconds, scene.blankets);
            self.comets(brush, seconds);
        }
        ducks(brush, seconds, scene.blankets);
    }

    fn lamps(&self, brush: &mut Brush, seconds: f64, scene: &Scene) {
        for (index, fly) in self.particles.iter().take(75).enumerate() {
            let x = 240.0 + 221.0 * fly.cos * fly.size + 4.0 * (seconds + fly.angle).sin();
            let wave = (seconds * 1.7 + fly.angle).sin();
            let color = if index % 3 == 0 { 0x62_F9ED } else { 0xFF_DA56 };
            brush.light((x, 166.0 + fly.radius * 136.0 + 7.0 * wave), color, 0.76 + 0.51 * fly.drift, 0.43 + 0.39 * wave);
        }
        for (index, lamp) in scene.lamps.iter().enumerate() {
            brush.halo((lamp.x, lamp.foot), 20.0, AMBER, 0.24);
            let beat = if (27.0..30.0).contains(&seconds) { 1.0 - ease(seconds % 1.0, 0.0, 0.6) } else { 0.0 };
            let at = (lamp.x, lamp.y);
            brush.halo(at, 25.0 + beat * 14.0, 0xFE_9629, 0.44 + 0.16 * (seconds * 4.0).sin() + beat * 0.33);
            brush.sparkle(at, 4.0 + beat * 3.0, 1.0);
            let Some(blanket) = scene.blankets.first().filter(|_| seconds <= 3.12 && index < 2) else { continue };
            let is_second = index == 1;
            for step in 0..88 {
                let late = f64::from(step);
                let part = (seconds - 0.23 * index as f64 - late * 0.007) / 2.19;
                if !(0.0..=1.0).contains(&part) {
                    continue;
                }
                let far = ease(part, 0.0, 1.0);
                let (bend, dust) = ((far * PI).sin(), &self.particles[10 + index * 240 + step as usize]);
                let x = between(at.0, blanket.x, far) + bend * if is_second { 36.0 } else { -36.0 } + late * 0.062 * dust.cos;
                let y = between(at.1, blanket.y, far) - bend * if is_second { 139.0 } else { 98.0 } + late * 0.06 * dust.sin;
                let color = if step < 12 {
                    CREAM
                } else if is_second {
                    AMBER
                } else {
                    0x7B_FFF6
                };
                brush.light((x, y), color, 1.73 - dust.delay * 0.74, (1.0 - late / 88.0) * clamp((1.0 - part) * 7.0));
                if step == 0 {
                    brush.sparkle((x, y), 6.0, 1.0);
                }
            }
        }
    }

    fn signs(&self, brush: &mut Brush, seconds: f64, blankets: &[Spot]) {
        for (index, spot) in blankets.iter().enumerate() {
            let Some(sign) = spot.sign else { continue };
            let since = seconds - sign;
            if !(0.0..=1.6).contains(&since) {
                continue;
            }
            let goal = self.heart.points[index * 317 % self.heart.points.len()];
            for step in 0..18 {
                let late = f64::from(step);
                let part = (since - late * 0.013) / 1.35;
                if !(0.0..1.0).contains(&part) {
                    continue;
                }
                let bend = (part * PI).sin();
                let x = between(spot.x, 240.0 + goal.x, ease(part, 0.0, 1.0)) + bend * if index % 2 != 0 { 26.0 } else { -26.0 };
                let y = between(spot.y, 63.0 + goal.y, part) - bend * 22.0;
                let shown = (1.0 - late / 18.0) * (1.0 - ease(part, 0.8, 1.0));
                brush.light((x, y), if step < 2 { CREAM } else { goal.color }, 1.7 - late * 0.05, shown);
                if step == 0 {
                    brush.sparkle((x, y), 4.0, shown);
                }
            }
        }
    }

    fn drones(&mut self, brush: &mut Brush, seconds: f64, blankets: &[Spot]) {
        if seconds < 7.15 {
            self.rise(brush, seconds, blankets);
        } else if seconds < 13.02 {
            brush.halo((240.0, 56.0), 70.0, 0xFF_AA21, 0.12 * ease(seconds, 7.54, 8.12));
            hold(brush, &self.particles, seconds, self.duck.at(seconds), 1.0, false);
            let flash = ease(seconds, 7.48, 7.75) * (1.0 - ease(seconds, 7.75, 8.06));
            if flash > 0.0 {
                brush.sparkle((240.0, 60.0), 10.0 * flash, 0.92 * flash);
            }
        } else if seconds < 20.0 {
            let place = self.monument.at(clamp((seconds - 14.4) / 4.4));
            if seconds < 14.4 {
                shift(brush, &self.particles, (&self.last_duck, place), ease(seconds, 13.02, 14.4), 71.0, true);
            } else if seconds < 18.8 {
                hold(brush, &self.particles, seconds, place, 1.0, true);
            } else {
                shift(brush, &self.particles, (place, &self.numbers[10]), ease(seconds, 18.8, 20.0), 54.0, false);
            }
        } else {
            self.countdown(brush, seconds);
        }
    }

    fn rise(&self, brush: &mut Brush, seconds: f64, blankets: &[Spot]) {
        let beat = ((seconds - 5.7) * TAU).cos().max(0.0).powi(6);
        let grown = 1.0 + 0.088 * beat;
        if seconds > 4.7 {
            let shown = ease(seconds, 4.7, 5.5) * (1.0 - ease(seconds, 6.84, 7.15));
            brush.halo(MIDDLE, 106.0, 0xFF_234D, (0.12 + beat * 0.23) * shown);
            for spot in blankets.iter().filter(|spot| spot.sign.is_none()) {
                brush.halo((spot.x, spot.y), 28.0, 0xFF_4975, 0.32 * beat * shown);
            }
        }
        for (index, drone) in self.particles.iter().enumerate() {
            let starts = 1.5 + 3.1 * drone.delay;
            if seconds < starts {
                continue;
            }
            let known = blankets.iter().rposition(|spot| signed(spot) <= starts).map_or(0, |last| last + 1);
            let from = (known > 0).then(|| blankets[index % known]);
            let shown = if from.is_some() { ease(seconds, starts, starts + 0.14) } else { ease(seconds, 4.0, 5.8) };
            if shown == 0.0 {
                continue;
            }
            let part = if from.is_some() { ease(seconds, starts, 5.0 + 0.84 * drone.drift) } else { 1.0 };
            let is_spare = index >= self.heart.points.len();
            if is_spare && part == 1.0 {
                continue;
            }
            let goal = self.heart.points[index % self.heart.points.len()];
            let (bend, start) = ((part * PI).sin(), from.map_or(MIDDLE, |spot| (spot.x, spot.y)));
            let sway = (drone.angle + part * 5.0).sin() * (4.0 + bend * 52.0) * (1.0 - part);
            let at = (
                between(start.0, 240.0 + goal.x * grown, part) + sway,
                between(start.1, 63.0 + goal.y * grown, part) - bend * drone.radius * 47.0,
            );
            let shown = shown * if is_spare { 1.0 - part } else { 1.0 };
            let shine = 0.7 + 0.29 * (seconds * 4.0 + drone.angle).sin().powi(2);
            brush.light(at, if part < 0.46 { drone.color } else { goal.color }, 0.83 + drone.size * 0.36, shown * shine);
            if index % 109 == 0 && part < 1.0 {
                brush.sparkle(at, 4.0, shown);
            }
        }
    }

    fn countdown(&self, brush: &mut Brush, seconds: f64) {
        let left = (30.0 - seconds.floor()) as usize;
        let part = seconds % 1.0;
        if left > 1 && part > 0.69 {
            let change = ease(part, 0.69, 1.0);
            shift(brush, &self.particles, (&self.numbers[left], &self.numbers[left - 1]), change, 16.0, false);
        } else if left == 1 && part > 0.76 {
            let size = 1.0 - ease(part, 0.76, 0.98);
            for point in &self.numbers[1] {
                brush.light((240.0 + point.x * size, 64.0 + point.y * size), point.color, size, 0.8 * size);
            }
            brush.sparkle(MIDDLE, 15.0 * (1.0 - size), 1.0 - size);
        } else {
            hold(brush, &self.particles, seconds, &self.numbers[left], 1.0 + 0.07 * (1.0 - ease(part, 0.0, 0.37)), true);
        }
        let shown = 1.0 - ease(seconds, 29.3, 29.84);
        let hand = (30.0 - seconds) / 10.0;
        let on_the_ring = |part: f64| {
            let angle = part * TAU - PI / 2.0;
            (240.0 + angle.cos() * 54.0, 64.0 + angle.sin() * 54.0)
        };
        brush.sparkle(on_the_ring(hand), 4.5, shown);
        for mark in 0..180 {
            let far = f64::from(mark) / 180.0;
            let is_left = far < hand;
            let color = match (is_left, left <= 3) {
                (true, true) => AMBER,
                (true, false) => 0x85_EEFF,
                (false, _) => 0x7F_8FFF,
            };
            brush.light(on_the_ring(far), color, if mark % 18 == 0 { 1.55 } else { 0.96 }, shown * if is_left { 0.9 } else { 0.28 });
        }
    }

    fn new_year(&self, brush: &mut Brush, seconds: f64) {
        let fit = brush.fit;
        if seconds < 30.65 {
            for (point, drone) in self.year.iter().zip(&self.particles) {
                let part = 1.0 - (1.0 - clamp((seconds - 30.0 - 0.08 * drone.delay) / 0.57)).powi(3);
                let bend = (part * PI).sin() * drone.radius;
                let x = 240.0 + point.x * part * fit + drone.cos * bend * 84.0;
                let y = 64.0 + point.y * part * fit + drone.sin * bend * 56.0;
                brush.light((x, y), point.color, fit, clamp(part * 4.0));
            }
        } else if seconds >= 32.95 {
            for (point, drone) in self.year.iter().zip(&self.particles) {
                let part = ease(seconds, 32.95 + drone.delay * 0.45, 34.0);
                let at = (240.0 + point.x * fit + drone.cos * part * 18.0, 64.0 + point.y * fit + part * part * 73.0);
                brush.light(at, point.color, fit, 0.85 * (1.0 - part));
            }
        } else {
            hold(brush, &self.particles, seconds, &self.year, fit, true);
        }
        for paper in self.particles.iter().take(150) {
            let since = seconds - 30.0 - paper.delay * 2.7;
            if since < 0.0 {
                continue;
            }
            let y = -7.0 + 36.0 * since + 9.0 * (since * 3.0 + paper.angle).sin();
            let x = paper.radius * 480.0 + 15.0 * (since * 2.0 + paper.angle).cos();
            let shown = brush.out_of_the_title((x, y)) * (1.0 - ease(seconds, 37.0, 39.0));
            brush.light((x, y), paper.color, 0.95, shown);
        }
    }

    fn comets(&self, brush: &mut Brush, seconds: f64) {
        let shown = ease(seconds, 3.3, 5.9) * (1.0 - ease(seconds, 7.15, 7.77));
        if shown < 0.01 {
            return;
        }
        for comet in 0..2_u32 {
            for step in 0..148_u32 {
                let late = f64::from(step);
                let turn = seconds * 1.6 + PI * f64::from(comet) - late * 0.018;
                let dust = &self.particles[(step + 140 * comet) as usize];
                let x = 240.0 + (78.0 + (turn * 0.5).sin() * 7.0) * turn.cos() + dust.size * late * 0.031;
                let y = 65.0 + turn.sin() * 26.0 - turn.cos() * 15.0 + dust.delay * late * 0.025;
                if turn.sin() < 0.0 && (x - 240.0).abs() < 47.0 {
                    continue;
                }
                let color = if step < 8 {
                    CREAM
                } else if comet == 1 {
                    0x84_F6FF
                } else {
                    0xFF_9B48
                };
                let alpha = (1.0 - late / 150.0) * shown * 0.83;
                brush.light((x, y), color, if step < 6 { 1.65 } else { 0.89 }, alpha);
                if step == 0 {
                    brush.sparkle((x, y), 4.0, alpha);
                }
            }
        }
    }
}

fn hold(brush: &mut Brush, particles: &[Particle], seconds: f64, points: &[Point], size: f64, shines: bool) {
    for (index, point) in points.iter().enumerate() {
        let angle = particles[index % particles.len()].angle;
        let at = (MIDDLE.0 + point.x * size, MIDDLE.1 + point.y * size);
        brush.light(at, point.color, 1.02 * size, point.opacity * (0.81 + 0.19 * (angle + 4.0 * seconds).sin()));
        if shines && index % 53 == 1 && point.opacity == 1.0 {
            let shine = (angle + seconds * 3.0).sin();
            if shine > 0.86 {
                brush.sparkle(at, 3.0, 0.83 * (shine - 0.86) / 0.14);
            }
        }
    }
}

fn shift(brush: &mut Brush, particles: &[Particle], (from, to): (&[Point], &[Point]), part: f64, spread: f64, is_duck: bool) {
    for index in 0..from.len().max(to.len()) {
        let drone = &particles[index];
        let far = ease(part, drone.drift * 0.19, drone.drift * 0.19 + 0.81);
        let (start, end) = (from[index % from.len()], to[index % to.len()]);
        let bend = 4.0 * far * (1.0 - far);
        let opacity = between(if index < from.len() { start.opacity } else { 0.0 }, if index < to.len() { end.opacity } else { 0.0 }, far);
        let x = 240.0 + between(start.x, end.x, far) + bend * spread * drone.cos * drone.radius;
        let is_water = is_duck && start.y > 18.0;
        let lift = if is_water { 17.0 + drone.size * (6.0 + (64.0 + end.y) * 0.39) } else { -spread * drone.sin * drone.size * 0.51 };
        let y = between(64.0 + start.y, 64.0 + end.y, far) - bend * lift;
        if is_water && index % 23 == 0 && bend > 0.5 {
            brush.sparkle((x, y), 3.0, (bend - 0.5) * 1.4 * opacity);
        }
        brush.light((x, y), if far < drone.delay { start.color } else { end.color }, 1.05, 0.94 * opacity * (1.0 - bend * 0.28));
    }
}

fn ducks(brush: &mut Brush, seconds: f64, blankets: &[Spot]) {
    let shown = ease(seconds, SECONDS - 1.55, SECONDS - 0.44);
    if shown <= 0.0 || blankets.is_empty() {
        return;
    }
    let first = blankets.iter().position(|spot| spot.sign.is_some()).unwrap_or(0);
    let last = (first + 24).min(blankets.len()) - 1;
    let mine = blankets.iter().position(|spot| spot.is_mine).filter(|&mine| mine > last);
    for index in first..=last {
        let spot = blankets[mine.filter(|_| index == last).unwrap_or(index)];
        brush.duck((spot.x + 8.0, spot.foot - (seconds * 6.0).sin() * 0.8), shown);
    }
}

fn houses(brush: &mut Brush, seconds: f64, board: &Billboard) {
    let Some((_, roof, panes)) = BOARDS.iter().find(|(name, ..)| *name == board.name) else { return };
    let after = ease(seconds, 29.8, 30.2);
    let left = 1.0 - ease(seconds, SECONDS - 2.1, SECONDS - 0.35);
    let scale = board.scale;
    let place = |x: f64, y: f64| (board.x + x * scale, board.y + y * scale);
    for &(x, y, wide, high, order) in *panes {
        let late = f64::from(order) * 0.23;
        let shown = left * ease(seconds, 0.6 + late, 1.1 + late);
        if shown == 0.0 {
            continue;
        }
        let (slant, half) = (wide.signum() / 2.0, wide.abs());
        let alpha = shown * (0.72 + after * 0.13);
        let mut pane = |left: f64, top: f64, width: f64, height: f64, color: u32, alpha: f64| {
            let at = place(x + left, y + left * slant + top);
            brush.paint(at, (width * scale, height * scale), width * slant * scale, color, alpha);
        };
        pane(0.0, 0.0, half, high, if order % 3 == 0 { 0xFF_D06B } else { 0xFF_AE55 }, alpha);
        pane(0.0, high * 0.42, half, high * 0.58, 0xFF_F1AA, alpha);
        if half > 30.0 {
            pane((half / 2.0).floor(), 0.0, 2.0, high, 0xAC_5612, alpha * 0.6);
            pane(0.0, 5.0, half, 2.0, 0xAC_5612, alpha * 0.6);
        }
        brush.halo(place(x + half / 2.0, y + wide / 4.0 + high / 2.0), half * 1.4 * scale, AMBER, 0.32 * shown);
    }
    for (index, corners) in (1..).zip(roof.windows(2)) {
        let (from, to) = (corners[0], corners[1]);
        let count = ((to.0 - from.0) / 17.0 + 0.5).floor() as i32;
        for bulb in 0..count {
            let far = f64::from(bulb) / f64::from(count);
            let number = index * 7 + bulb;
            let blink = 0.68 + 0.2 * (seconds * 3.0 - f64::from(number) * 0.5).cos() + 0.12 * after;
            let color = if number % 4 == 1 { 0x82_EEFF } else { PALE };
            let at = place(between(from.0, to.0, far), between(from.1, to.1, far));
            brush.light(at, color, 3.9 * scale, left * ease(seconds, 1.6, 3.2) * blink);
        }
    }
}
