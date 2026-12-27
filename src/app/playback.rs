//! Input pacing runs on the window thread. Decoding stays on the normal
//! priority queue, so a key, a thumbnail and the clock all use the same path.
use super::*;
use std::time::Duration;
use windows::{
    Win32::{Foundation::HANDLE, System::Threading::*},
    core::Owned,
};

// One auto-reset timer per playback session. The window thread waits on it
// alongside input, with no extra worker and no change to system resolution.
pub(super) struct Clock(Owned<HANDLE>);

impl Clock {
    pub(super) fn new() -> Option<Self> {
        unsafe {
            let handle = CreateWaitableTimerExW(
                None,
                None,
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                (TIMER_MODIFY_STATE | SYNCHRONIZATION_SYNCHRONIZE).0,
            )
            .ok()?;
            Some(Self(Owned::new(handle)))
        }
    }

    fn arm(&self, remaining: Duration) -> bool {
        // A negative relative timeout counts 100 ns units. Never pass zero
        // (an absolute timestamp), even if the deadline has just elapsed.
        let delay = -(remaining.as_nanos().div_ceil(100).max(1) as i64);
        unsafe { SetWaitableTimer(*self.0, &delay, 0, None, None, false).is_ok() }
    }
}

pub(super) enum Motion {
    Auto(Instant),
    Hold {
        direction: isize,
        repeated: bool,
        due: Instant,
    },
    Edge,
}

fn period(hz: u32) -> Duration {
    Duration::from_secs_f64(1.0 / f64::from(hz))
}

// Accumulate normal timer jitter, but never emit a burst of catch-up frames.
fn next_deadline(due: Instant, now: Instant, step: Duration) -> Instant {
    let next = due + step;
    if next <= now + step / 2 {
        now + step
    } else {
        next
    }
}

impl App {
    pub(super) fn stop_motion(&mut self) {
        if let Some(motion) = self.motion.take() {
            self.clock = None;
            self.cancel_timer(MOTION);
            self.m.scanning = false;
            self.m.loader.pin_next(None);
            self.m.recent.waiting = false;
            self.m.rewinding = false;
            if matches!(motion, Motion::Hold { repeated: true, .. }) {
                self.m.pressed = Action::None;
            }
            self.timer(REFINE, 55);
            self.invalidate();
        }
    }
    pub fn stop_drag_motion(&mut self) {
        if !self.m.scanning {
            self.stop_motion();
        }
    }
    pub fn deactivate(&mut self) {
        self.stop_scroll();
        self.stop_motion();
        self.end_inspect();
    }
    pub fn motion_timer(&self) -> Option<HANDLE> {
        self.clock.as_ref().map(|clock| *clock.0)
    }
    pub fn fallback_timer(&mut self) {
        self.clock = None;
        if let Some(Motion::Auto(due) | Motion::Hold { due, .. }) = self.motion {
            self.arm_motion(due);
        }
    }
    fn arm_motion(&mut self, due: Instant) {
        let remaining = due.saturating_duration_since(Instant::now());
        if self
            .clock
            .as_ref()
            .is_some_and(|clock| clock.arm(remaining))
        {
            return;
        }
        self.clock = None;
        self.timer(MOTION, (remaining.as_millis() as u32).max(1));
    }
    fn arm_scan(&mut self, due: Instant) {
        self.motion = Some(Motion::Auto(due));
        self.arm_motion(due);
    }
    pub(super) fn pause_scan(&mut self) {
        self.stop_motion();
        if self.m.recent.ids.len() >= 2 {
            self.m.recent.open = true;
            self.m.request(true);
            self.timer(RECENT, 5500);
            self.invalidate();
        }
    }
    pub fn rewind(&mut self, pressed: bool) {
        if !self.m.scanning || self.m.rewinding == pressed {
            return;
        }
        self.m.rewinding = pressed;
        self.m.recent.waiting = false;
        if pressed && self.m.step(-1) {
            self.changed();
        } else {
            self.m.direction = if pressed { -1 } else { 1 };
            self.m.request(false);
        }
        let step = if pressed {
            period(4)
        } else {
            period(self.m.prefs.pace.rate())
        };
        self.arm_scan(Instant::now() + step);
        self.invalidate();
    }
    pub(super) fn toggle_scan(&mut self) {
        if self.m.scanning {
            self.pause_scan();
            return;
        }
        self.stop_motion();
        self.m.recent = Default::default();
        if self.m.review.len() < 2 + usize::from(self.m.comparing()) {
            self.notify("当前列表没有其他照片");
            return;
        }
        if self.m.grid {
            self.m.set_grid(false);
            self.changed();
        }
        if !self.m.can_step(1) {
            let first_is_pinned = self
                .m
                .reference()
                .is_some_and(|p| self.m.review.visible.first() == Some(&p.id));
            self.set_pos(usize::from(first_is_pinned));
        }
        self.clock = Clock::new();
        self.m.scanning = true;
        self.defer_background();
        self.m.direction = 1;
        self.m.raw = None;
        self.m.fit_both();
        self.m.request(false);
        self.arm_scan(Instant::now() + period(self.m.prefs.pace.rate()));
        self.invalidate();
    }
    pub(super) fn set_speed(&mut self, pace: xuan::store::Pace) {
        self.m.prefs.pace = pace;
        let fps = self.m.prefs.pace.rate();
        if self.m.scanning {
            self.arm_scan(Instant::now() + period(fps));
        } else {
            self.notify(format!("连翻速度 · 每秒 {fps} 张"));
        }
        self.mark_dirty();
        self.invalidate();
    }
    pub(super) fn hold_arrow(&mut self, direction: isize) {
        self.clock = Clock::new();
        let due = Instant::now() + Duration::from_millis(235);
        self.motion = Some(Motion::Hold {
            direction,
            repeated: false,
            due,
        });
        self.arm_motion(due);
    }
    pub(super) fn release_motion(&mut self) -> bool {
        let repeated = matches!(self.motion, Some(Motion::Hold { repeated: true, .. }));
        self.stop_drag_motion();
        repeated
    }
    pub(super) fn scrub_strip(&mut self, p: Point, edge: bool) {
        let l = self.m.layout();
        let n = self.m.review.len();
        if n == 0 || l.strip.h <= 0. || self.m.grid {
            return;
        }
        let w = l.strip.w;
        let pos = ((p.x.clamp(0., w) + self.m.strip_offset - xuan::geometry::RAIL + 4.)
            / xuan::geometry::STRIDE)
            .floor()
            .max(0.) as usize;
        if self.m.scrub_to(pos.min(n - 1)) {
            self.changed();
        }
        let at_edge = p.x < 34. || p.x > w - 34.;
        if edge && at_edge && !matches!(self.motion, Some(Motion::Edge)) {
            self.motion = Some(Motion::Edge);
            self.timer(MOTION, 70);
        } else if !at_edge {
            self.stop_drag_motion();
        }
    }
    pub fn motion_tick(&mut self) {
        if self.m.loading
            || !matches!(self.m.modal, Modal::None | Modal::PaceMenu)
            || self.m.busy.is_some()
            || self.m.grid
        {
            self.stop_motion();
            return;
        }
        match self.motion {
            None => {}
            Some(Motion::Auto(due)) => {
                let step = period(if self.m.rewinding {
                    4
                } else {
                    self.m.prefs.pace.rate()
                });
                let now = Instant::now();
                if now + Duration::from_millis(2) < due {
                    self.arm_scan(due);
                    return;
                }
                // Do not jump over a late frame or flash a blank stage.
                // A short retry yields the message loop to input and decoder
                // completion. Resuming starts a fresh period, never a burst.
                if !self.m.playback_ready(now, step) {
                    let slow = self.navigation_at.elapsed() > step + Duration::from_millis(150);
                    if slow && !self.m.recent.waiting {
                        self.m.recent.waiting = true;
                        self.m.request(false);
                        self.invalidate();
                    }
                    self.arm_scan(now + Duration::from_millis(if slow { 16 } else { 6 }));
                    return;
                }
                self.m.recent.waiting = false;
                if self.m.step(if self.m.rewinding { -1 } else { 1 }) {
                    self.changed();
                    self.arm_scan(next_deadline(due, now, step));
                } else if self.m.rewinding {
                    self.arm_scan(now + step);
                } else {
                    self.pause_scan();
                }
            }
            Some(Motion::Hold { direction, due, .. }) => {
                if !matches!(self.m.pressed, Action::Prev | Action::Next) {
                    self.stop_motion();
                    return;
                }
                let now = Instant::now();
                if now + Duration::from_millis(2) < due {
                    self.arm_motion(due);
                    return;
                }
                let due = next_deadline(due, now, Duration::from_millis(68));
                self.motion = Some(Motion::Hold {
                    direction,
                    repeated: true,
                    due,
                });
                if self.m.step(direction) {
                    self.changed();
                    self.arm_motion(due);
                } else {
                    self.stop_motion();
                }
            }
            Some(Motion::Edge) => {
                let p = self.m.pointer;
                let l = self.m.layout();
                let max = l.strip_max(self.m.review.len());
                let dir = if p.x < 34. {
                    -1.
                } else if p.x > l.strip.w - 34. {
                    1.
                } else {
                    0.
                };
                let to = (self.m.strip_offset + dir * xuan::geometry::STRIDE).clamp(0., max);
                if !matches!(self.m.pressed, Action::Thumb(_)) || to == self.m.strip_offset {
                    self.stop_motion();
                    return;
                }
                self.m.strip_offset = to;
                self.scrub_strip(p, false);
                self.timer(MOTION, 68);
                self.invalidate();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jitter_is_compensated_but_stalls_never_batch_inputs() {
        let t = Instant::now();
        let dt = period(12);
        assert_eq!(next_deadline(t, t + Duration::from_millis(9), dt), t + dt);
        let late = t + dt * 6;
        assert_eq!(next_deadline(t, late, dt), late + dt);
    }
}
