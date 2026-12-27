//! Wheel animation only. Photo navigation and playback have their own timing.
use super::*;
use std::time::Duration;

impl App {
    pub(super) fn stop_scroll(&mut self) {
        if self.scroll.take().is_some() {
            self.cancel_timer(SCROLL);
        }
    }

    pub(super) fn scroll_by(&mut self, current: f32, delta: f32, limit: f32) {
        let previous = self.scroll.map_or(current, ui::Animation::target);
        let to = (previous + delta).clamp(0., limit);
        if !self.animations || (current - to).abs() < 1. {
            self.stop_scroll();
            self.scroll_to(to);
            return;
        }
        // Keep the immediate response of a wheel detent. Animate only the
        // remaining distance, never wait for a timer before the first paint.
        let first = current + (to - current) * 0.38;
        let animation = ui::Animation::new(first, to, Instant::now(), Duration::from_millis(96));
        if self.scroll.replace(animation).is_none() {
            self.timer(SCROLL, 13);
        }
        self.scroll_to(first);
    }

    fn scroll_to(&mut self, offset: f32) {
        if self.m.grid {
            self.m.grid_offset = offset;
        } else {
            self.m.strip_offset = offset;
        }
        self.m.request(self.m.refined);
        self.invalidate();
    }

    pub(super) fn scroll_tick(&mut self) {
        let Some(animation) = self.scroll else {
            return;
        };
        let (value, done) = animation.sample(Instant::now());
        if done {
            self.stop_scroll();
        }
        self.scroll_to(value);
    }
}
