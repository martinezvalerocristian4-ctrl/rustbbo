mod approach;
mod brush;
mod clock;
mod crowd;
mod duck;
mod heart_sign;
mod lights;
mod monument;
mod notice;
mod portraits;
mod rockets;
mod shapes;
mod show;
mod sky;
mod stage;
mod stops;
mod tables;
#[cfg(test)]
mod tests;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{GetSecondsUntil, SecondsUntil, UnitKind};
use proto::wire::Reader;

use self::approach::{Approach, Close};
use self::brush::Mark;
use self::clock::HotelClock;
use self::crowd::Place;
use self::heart_sign::HeartSign;
use self::lights::Lights;
use self::portraits::Portraits;
use self::rockets::Rockets;
use self::show::{Scene, Show};
use self::stage::{Found, Frame as Sight, holds_a_heart};
use self::stops::{ANNOUNCED, LASTS, Stop, named, next, room_of, running};
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::modules::client_demo::picnic::SHOW;
use crate::modules::client_login::hotel::environment;
use crate::modules::game_avatar::{Unit, own_unit};
use crate::session::spectator::Show as Seen;

const SIGNS_UNTIL: f64 = 4_500.0;
const SIGNS_LEAVE: f64 = 7_150.0;
const SIGNS_RETURN: f64 = 33_200.0;
const HOTEL: &str = "com";

struct Running {
    stop: Stop,
    show: Show,
    seed: u32,
    places: Vec<Place>,
    portraits: Portraits,
    rockets: Rockets,
    sign: Option<HeartSign>,
    has_offered: bool,
    seconds: f64,
    signs: Vec<(i32, f64)>,
    approach: Approach,
    close: Close,
}

#[derive(Default)]
pub struct YearShow {
    clock: HotelClock,
    rehearsal: Option<(Stop, f64)>,
    running: Option<Running>,
    announced: Option<i64>,
    was_away: bool,
    ms: f64,
    found: Found,
    marks: Vec<Mark>,
}

impl ModuleDef<Client> for YearShow {
    const MANIFEST: Manifest = Manifest::new("game_room_year_show")
        .views(views::VIEWS)
        .describe("The show of the end of the year in the picnic room of each hotel")
        .deps(&["game_room"])
        .autoload(47)
        .layer(23)
        .packets(&["SecondsUntil"]);
}

fn users(state: &State) -> impl Iterator<Item = &Unit> {
    state.units.map.values().filter(|unit| unit.info.kind == UnitKind::User)
}

impl Running {
    fn new(stop: Stop, room: i32) -> Self {
        let seed = (room ^ ((stop.start + 20_000) / 1000) as i32).cast_unsigned();
        Self {
            stop,
            show: Show::new(&stop),
            seed,
            places: Vec::new(),
            portraits: Portraits::default(),
            rockets: Rockets::default(),
            sign: None,
            has_offered: false,
            seconds: 0.0,
            signs: Vec::new(),
            approach: Approach::Waiting,
            close: Close::LittleByLittle,
        }
    }

    fn gather(&mut self, state: &mut State) {
        if self.places.is_empty() && (state.spectator.is_watching() || own_unit(state).is_some()) {
            self.places = crowd::places(users(state).map(|unit| unit.info.web_id), self.seed);
            self.portraits = Portraits::of(&self.places);
        }
        self.portraits.advance(state, &mut self.places, self.seconds);
    }

    fn offer_a_sign(&mut self, ctx: &mut Ctx, ms: f64) {
        if ms >= SIGNS_UNTIL || ctx.state.spectator.is_watching() {
            self.sign = None;
        } else if !self.has_offered {
            self.has_offered = true;
            self.sign = HeartSign::open(ctx);
        }
    }

    fn signs_shown(&self) -> &[(i32, f64)] {
        if (SIGNS_LEAVE..SIGNS_RETURN).contains(&(self.seconds * 1000.0)) { &[] } else { &self.signs }
    }

    fn notice_signs(&mut self, state: &State, ms: f64) {
        self.signs.retain(|(index, _)| state.units.get(*index).is_some());
        if ms >= SIGNS_UNTIL {
            return;
        }
        for unit in users(state) {
            let index = unit.info.index;
            if holds_a_heart(state, index) && !self.signs.iter().any(|(known, _)| *known == index) {
                self.signs.push((index, ms / 1000.0));
            }
        }
    }
}

impl YearShow {
    fn hotel(state: &State) -> &str {
        environment(state.net.hotel.as_deref().unwrap_or(HOTEL))
    }

    fn ask_the_time(&mut self, ctx: &mut Ctx) {
        if std::mem::replace(&mut self.was_away, !ctx.state.screen.focused) && ctx.state.screen.focused {
            self.clock.resume();
        }
        self.rehearse(ctx);
        if self.rehearsal.is_none()
            && ctx.state.me.is_some()
            && room_of(Self::hotel(ctx.state)).is_some()
            && let Some(time) = self.clock.question(ctx.time() * 1000.0)
        {
            ctx.post(&GetSecondsUntil(time));
        }
    }

    fn announce(&mut self, ctx: &mut Ctx) {
        let now = ctx.time() * 1000.0;
        let hotel = Self::hotel(ctx.state);
        let Some(room) = room_of(hotel).filter(|_| ctx.state.me.is_some()) else { return };
        let coming = match self.rehearsal {
            Some((stop, since)) => Some((stop, since)),
            None => self.clock.time(now).and_then(|time| next(time, hotel).map(|stop| (stop, now + (stop.start - time) as f64))),
        };
        let Some((stop, begins)) = coming.filter(|(_, begins)| *begins > now && begins - now <= ANNOUNCED as f64) else { return };
        if self.announced.replace(stop.start) != Some(stop.start) {
            let notice = notice::notice(&mut ctx.state.assets, &stop, room, begins as i64);
            ctx.emit(Event::Notify(notice));
        }
    }

    fn stop_now(&mut self, ctx: &mut Ctx) -> Option<(Stop, f64)> {
        let now = ctx.time() * 1000.0;
        let room = ctx.state.room.as_ref()?.room_id;
        if let Some((stop, since)) = self.rehearsal {
            return Some((stop, now - since)).filter(|(_, ms)| (0.0..LASTS as f64).contains(ms));
        }
        let hotel = Self::hotel(ctx.state);
        if room_of(hotel) != Some(room) {
            return None;
        }
        let time = self.clock.time(now)?;
        running(time, hotel).map(|stop| (stop, (time - stop.start) as f64))
    }

    fn rehearse(&mut self, ctx: &Ctx) {
        let state = &ctx.state;
        let Some(boot) = state.boot.as_ref().filter(|_| state.settings.demo && self.rehearsal.is_none()) else { return };
        let Some(wanted) = boot.gamedata.variables.get(SHOW) else { return };
        let (city, from) = wanted.rsplit_once('@').unwrap_or((&wanted, "0"));
        let from: f64 = from.parse().unwrap_or(0.0);
        self.rehearsal = named(city).map(|stop| (stop, (ctx.time() - from) * 1000.0));
    }

    fn finish(&mut self, state: &mut State) {
        state.spectator.show(Seen::Off);
        if self.running.take().is_some_and(|running| running.approach == Approach::Near) {
            state.leave_approach();
        }
    }
}

impl Module<Client> for YearShow {
    fn packet(&mut self, ctx: &mut Ctx, _: &str, r: &mut Reader) {
        if let Ok(answer) = SecondsUntil::parse(r) {
            self.clock.answer(&answer, ctx.time() * 1000.0);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        if let Event::Authenticated { .. } = event {
            self.clock = HotelClock::default();
        }
        if event.ends_room() {
            return self.finish(ctx.state);
        }
        if let Some(running) = &mut self.running
            && running.sign.as_mut().is_some_and(|sign| sign.raise(ctx, event))
        {
            running.sign = None;
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _: f32) {
        self.ask_the_time(ctx);
        self.announce(ctx);
        if ctx.state.room.as_ref().is_none_or(|room| !room.is_ready()) {
            return;
        }
        let now = self.stop_now(ctx);
        if self.running.as_ref().map(|running| running.stop) != now.map(|(stop, _)| stop) {
            self.finish(ctx.state);
        }
        let Some((stop, ms)) = now else { return };
        self.ms = ms;
        let room = ctx.state.room.as_ref().map_or(0, |room| room.room_id);
        let running = self.running.get_or_insert_with(|| Running::new(stop, room));
        running.seconds = ms / 1000.0;
        ctx.state.spectator.show(Seen::On);
        running.gather(ctx.state);
        running.notice_signs(ctx.state, ms);
        running.offer_a_sign(ctx, ms);
        if ctx.state.spectator.is_watching() {
            running.close = Close::AtOnce;
        }
        let sight = Sight::of(ctx.state.screen.size());
        running.approach.advance(ctx.state, &sight, ms, running.close);
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let Some(running) = &mut self.running else { return };
        let state = &mut *ctx.state;
        let sight = Sight::of(state.screen.size());
        sight.night(state, self.ms, &mut frame.painter);
        sight.shade(state.screen.white, self.ms, &mut frame.overlay);
        self.found.look(state, &sight, running.signs_shown());
        let boards = self.found.billboards();
        let scene = Scene {
            blankets: &self.found.blankets,
            lamps: &self.found.lamps,
            boards: &boards,
            places: &running.places,
            width: sight.width(),
        };
        running.show.draw(self.ms / 1000.0, &scene, &mut self.marks);
        let total = LASTS as f64;
        let shown = brush::ease(self.ms, 0.0, 950.0) * (1.0 - brush::ease(self.ms, total - 420.0, total));
        running.rockets.draw(state, &self.marks, &sight, (Sight::sky_shown(self.ms), shown), frame);
        if let Some(lights) = Lights::of(&mut state.assets, state.screen.white) {
            lights.draw(&self.marks, (sight.left, sight.top), sight.unit, shown, &mut frame.overlay);
        }
        if let Some(sign) = &mut running.sign {
            sign.draw(ctx, frame);
        }
    }
}
