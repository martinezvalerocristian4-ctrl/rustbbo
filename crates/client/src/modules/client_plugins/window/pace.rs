use platform::clock::{Duration, Instant};

const LEAST_WAIT: Duration = Duration::from_millis(100);
const SHARE: u32 = 8;

#[derive(Debug, Default)]
pub struct Pace {
    is_waiting: bool,
    next: Option<Instant>,
}

impl Pace {
    pub fn ask(&mut self) {
        self.is_waiting = true;
    }

    pub fn is_time(&mut self, now: Instant, is_held: bool) -> bool {
        let is_due = !is_held || self.next.is_none_or(|next| now >= next);
        is_due && std::mem::take(&mut self.is_waiting)
    }

    pub fn took(&mut self, now: Instant, took: Duration) {
        self.next = Some(now + (took * SHARE).max(LEAST_WAIT));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_stretch_never_takes_more_than_its_share() {
        let (start, cost) = (Instant::now(), Duration::from_millis(40));
        let mut pace = Pace::default();
        let times = (0..2_000).filter(|&millis| {
            let now = start + Duration::from_millis(millis);
            pace.ask();
            let is_time = pace.is_time(now, true);
            if is_time {
                pace.took(now, cost);
            }
            is_time
        });
        let spent = cost * times.count() as u32;
        assert!(spent > Duration::ZERO && spent < Duration::from_millis(300), "{spent:?}");
    }

    #[test]
    fn letting_go_finishes_it_at_once_and_only_once() {
        let now = Instant::now();
        let mut pace = Pace::default();
        assert!(!pace.is_time(now, false));
        pace.took(now, Duration::from_millis(40));
        pace.ask();
        assert!(!pace.is_time(now, true) && pace.is_time(now, false) && !pace.is_time(now, false));
    }
}
