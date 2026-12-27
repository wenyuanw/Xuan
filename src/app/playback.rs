//! Input pacing runs on the window thread. Decoding stays on the normal
//! priority queue, so a key, a thumbnail and the clock all use the same path.
use super::*;
use std::time::Duration;

pub(super) enum Motion {
    Auto(Instant),
    Hold { direction: isize, repeated: bool },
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
            self.cancel_timer(MOTION);
            self.m.scanning = false;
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
        self.stop_motion();
        self.end_inspect();
    }
    fn arm_scan(&mut self, due: Instant) {
        let ms = due.saturating_duration_since(Instant::now()).as_millis() as u32;
        self.motion = Some(Motion::Auto(due));
        self.timer(MOTION, ms.max(1));
    }
    pub(super) fn toggle_scan(&mut self) {
        let playing = self.m.scanning;
        self.stop_motion();
        if playing {
            return;
        }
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
        self.m.scanning = true;
        self.m.raw = None;
        self.m.fit_both();
        self.m.request(false);
        self.arm_scan(Instant::now() + period(self.m.prefs.pace.rate()));
        self.invalidate();
    }
    pub(super) fn cycle_speed(&mut self) {
        self.m.prefs.pace = self.m.prefs.pace.next();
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
        self.motion = Some(Motion::Hold {
            direction,
            repeated: false,
        });
        self.timer(MOTION, 235);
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
    pub(super) fn motion_tick(&mut self) {
        if self.m.loading || self.m.modal != Modal::None || self.m.busy.is_some() || self.m.grid {
            self.stop_motion();
            return;
        }
        match self.motion {
            None => {}
            Some(Motion::Auto(due)) => {
                let step = period(self.m.prefs.pace.rate());
                let now = Instant::now();
                if now + Duration::from_millis(2) < due {
                    self.arm_scan(due);
                    return;
                }
                if self.m.step(1) {
                    self.changed();
                    self.arm_scan(next_deadline(due, now, step));
                } else {
                    self.stop_motion();
                }
            }
            Some(Motion::Hold { direction, .. }) => {
                if !matches!(self.m.pressed, Action::Prev | Action::Next) {
                    self.stop_motion();
                    return;
                }
                self.motion = Some(Motion::Hold {
                    direction,
                    repeated: true,
                });
                if self.m.step(direction) {
                    self.changed();
                    self.timer(MOTION, 68);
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
