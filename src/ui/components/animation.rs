//! A small, caller-driven numeric transition. No timer, thread, easing
//! callback or retained widget tree. A delayed frame samples the current
//! position directly, so elapsed time is independent of message frequency.
use std::time::{Duration, Instant};

#[derive(Clone, Copy)]
pub struct Animation {
    from: f32,
    to: f32,
    start: Instant,
    duration: Duration,
}

impl Animation {
    pub fn new(from: f32, to: f32, start: Instant, duration: Duration) -> Self {
        Self {
            from,
            to,
            start,
            duration,
        }
    }

    pub fn target(self) -> f32 {
        self.to
    }

    /// Cubic ease-out and a completion flag. End exactly on the requested
    /// value, even for zero duration or an interrupted message pump.
    pub fn sample(self, now: Instant) -> (f32, bool) {
        let elapsed = now.saturating_duration_since(self.start);
        if elapsed >= self.duration || self.from == self.to {
            return (self.to, true);
        }
        let t = elapsed.as_secs_f32() / self.duration.as_secs_f32();
        let remaining = 1. - t;
        let ease = 1. - remaining * remaining * remaining;
        (self.from + (self.to - self.from) * ease, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skipped_ticks_do_not_extend_an_animation() {
        let now = Instant::now();
        let duration = Duration::from_millis(100);
        let a = Animation::new(10., 90., now, duration);
        assert_eq!(a.sample(now), (10., false));
        assert_eq!(a.sample(now + duration / 2), (80., false));
        assert_eq!(a.sample(now + duration), (90., true));
        assert_eq!(a.sample(now + duration * 5), (90., true));
        assert_eq!(
            Animation::new(30., 18., now, Duration::ZERO).sample(now),
            (18., true)
        );
    }

    #[test]
    fn a_reversal_is_continuous_and_never_overshoots() {
        let now = Instant::now();
        let span = Duration::from_millis(120);
        let a = Animation::new(0., 200., now, span);
        let turn = now + span / 3;
        let (mid, _) = a.sample(turn);
        let b = Animation::new(mid, 12., turn, span);
        assert_eq!(b.sample(turn).0, mid);
        let mut last = mid;
        for i in 1..=12 {
            let (v, done) = b.sample(turn + span * i / 12);
            assert!(v >= 12. && v <= last);
            assert_eq!(done, i == 12);
            last = v;
        }
    }
}
