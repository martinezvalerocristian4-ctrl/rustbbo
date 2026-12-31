use framework::Mark;

use crate::host::{Ctx, Event};

const MESSAGES: Limit = Limit { each_second: 10.0, most: 30.0 };
const ORDERS: Limit = Limit { each_second: 100.0, most: 300.0 };
const INTERRUPTIONS: Limit = Limit { each_second: 0.1, most: 3.0 };

const OPEN_WINDOWS: [&str; 15] = [
    "BanInfo",
    "BotError",
    "Broadcast",
    "BuildersClubPlacementWarning",
    "InfoHotelClosed",
    "InfoHotelClosing",
    "LoginFailedHotelClosed",
    "MOTDNotification",
    "MaintenanceStatus",
    "Moderator",
    "ModeratorCaution",
    "NotificationDialog",
    "PetPlacingError",
    "PetRespectFailed",
    "UserBanned",
];

const LONGEST_MESSAGE: usize = 32 << 10;

struct Limit {
    each_second: f64,
    most: f64,
}

struct Bucket {
    limit: Limit,
    left: f64,
    filled: f64,
    is_dry: bool,
}

impl Bucket {
    fn new(limit: Limit) -> Self {
        Self { left: limit.most, limit, filled: 0.0, is_dry: false }
    }

    fn take(&mut self, now: f64, count: usize) -> bool {
        self.left = (self.left + (now - self.filled).max(0.0) * self.limit.each_second).min(self.limit.most);
        self.filled = now;
        let is_enough = self.left >= count as f64;
        if is_enough {
            self.left -= count as f64;
        }
        is_enough
    }

    fn warns(&mut self, is_enough: bool) -> bool {
        let was_dry = std::mem::replace(&mut self.is_dry, !is_enough);
        !is_enough && !was_dry
    }
}

pub struct Allowance {
    messages: Bucket,
    orders: Bucket,
    interruptions: Bucket,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Charge {
    Allowed,
    Dropped,
}

impl Default for Allowance {
    fn default() -> Self {
        Self { messages: Bucket::new(MESSAGES), orders: Bucket::new(ORDERS), interruptions: Bucket::new(INTERRUPTIONS) }
    }
}

fn stays_in_the_client(event: &Event) -> bool {
    matches!(
        event,
        Event::ClearChat(_)
            | Event::DismissNotification(_)
            | Event::DrawFloor(_)
            | Event::LocalChat(_)
            | Event::MirrorRoom
            | Event::MoveCamera(_)
            | Event::Music(_)
            | Event::Notify(_)
            | Event::RoomEffect(_)
            | Event::Selected(_)
            | Event::Sound(_)
            | Event::ToggleChatHistory
            | Event::ToggleSettings
            | Event::Zoom { .. }
    )
}

fn interrupts(event: &Event) -> bool {
    matches!(event, Event::Alert(_) | Event::ConfirmPurchase { .. })
}

impl Allowance {
    pub fn welcome(&mut self) {
        self.interruptions.left = self.interruptions.limit.most;
    }

    pub fn may_interrupt(&mut self, now: f64) -> bool {
        self.interruptions.take(now, 1)
    }

    pub fn charge(&mut self, ctx: &mut Ctx, since: Mark, id: &str) -> Charge {
        let events = ctx.bus.events_since(since);
        let local_events = events.iter().filter(|event| stays_in_the_client(event)).count();
        let simulated = ctx.bus.simulations_since(since);
        let shown = simulated.iter().filter(|simulation| OPEN_WINDOWS.contains(&simulation.name)).count();
        let local = simulated.len() - shown + local_events;
        let interrupting_events = events.iter().filter(|event| interrupts(event)).count();
        let interruptions = shown + interrupting_events;
        let messages = ctx.bus.messages_since(since) + events.len() - local_events - interrupting_events;
        if messages + local + interruptions == 0 {
            return Charge::Allowed;
        }
        if ctx.bus.bytes_since(since) > LONGEST_MESSAGE {
            log::warn!("plugin {id} sends too long a message to the hotel: it is dropped");
            ctx.bus.rewind(since);
            return Charge::Dropped;
        }
        let now = ctx.time();
        for (bucket, count, what) in [
            (&mut self.messages, messages, "sends too much to the hotel"),
            (&mut self.orders, local, "asks too much of the client"),
            (&mut self.interruptions, interruptions, "opens too many windows"),
        ] {
            if count == 0 {
                continue;
            }
            let is_enough = bucket.take(now, count);
            if bucket.warns(is_enough) {
                log::warn!("plugin {id} {what}: the rest is dropped until it calms down");
            }
            if !is_enough {
                ctx.bus.rewind(since);
                return Charge::Dropped;
            }
        }
        Charge::Allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_packet_simulations_use_the_client_order_allowance() {
        let mut engine = crate::engine::Engine::new(Default::default(), |_| {});
        let mut bus = framework::Bus::<crate::host::Client>::default();
        let mark = bus.mark();
        let mut ctx = Ctx { state: &mut engine.state, bus: &mut bus, module: "test" };
        let mut allowance = Allowance::default();

        ctx.simulate("WiredClickSettings", &[1, 0], crate::additions::Speaker { name: "Lamp".into(), words: String::new(), icon: None });

        assert_eq!(allowance.charge(&mut ctx, mark, "test"), Charge::Allowed);
        assert_eq!(allowance.orders.left, ORDERS.most - 1.0);
    }

    #[test]
    fn the_notices_of_the_hotel_that_a_plugin_sends_count_as_windows() {
        let mut engine = crate::engine::Engine::new(Default::default(), |_| {});
        let mut allowance = Allowance::default();
        let mut send = || {
            let mut bus = framework::Bus::<crate::host::Client>::default();
            let mark = bus.mark();
            let mut ctx = Ctx { state: &mut engine.state, bus: &mut bus, module: "test" };
            ctx.simulate("ModeratorCaution", &[0, 0], crate::additions::Speaker { name: "Lamp".into(), words: String::new(), icon: None });
            allowance.charge(&mut ctx, mark, "test")
        };
        assert_eq!([(); 4].map(|()| send()), [Charge::Allowed, Charge::Allowed, Charge::Allowed, Charge::Dropped]);
    }

    #[test]
    fn a_person_never_reaches_the_limit_and_a_flood_stops() {
        let mut bucket = Bucket::new(MESSAGES);
        assert!((0..100).all(|step| bucket.take(f64::from(step) * 0.12, 1)));
        let flood = (0..1_000).filter(|_| bucket.take(12.0, 1)).count();
        assert!(flood <= 30, "{flood}");
        assert!(!bucket.take(12.0, 1) && bucket.take(12.5, 1));
    }

    #[test]
    fn it_only_warns_when_it_begins() {
        let mut bucket = Bucket::new(MESSAGES);
        assert_eq!([true, false, false, true, false].map(|is_enough| bucket.warns(is_enough)), [false, true, false, false, true]);
    }
}
