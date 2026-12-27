use super::*;
use crate::analysis::{Report, View};
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Default)]
pub struct Assistance {
    pub progress: Option<Arc<AtomicUsize>>,
    pub paused: bool,
    pub basic_only: bool,
    pub report: Option<Report>,
}
impl Assistance {
    pub fn done(&self) -> usize {
        self.progress
            .as_ref()
            .map_or(0, |p| p.load(Ordering::Relaxed))
    }
}
impl Model {
    pub fn focus_eyes(&mut self) -> bool {
        let Some(id) = self.review.id() else {
            return false;
        };
        let Some((x, y)) = self
            .assist
            .report
            .as_ref()
            .and_then(|r| r.quality(id))
            .and_then(|q| q.portrait.center)
        else {
            return false;
        };
        if self.grid {
            self.set_grid(false);
        }
        if self.zoom.active() {
            self.fit_both();
            self.request(true);
            return true;
        }
        if self.image().is_none() {
            return false;
        }
        let fit = self.fitted();
        self.zoom_at(self.one_to_one().max(2.), self.layout().stage.center());
        let s = self.zoom.ratio;
        self.pan_to(false, pt((0.5 - x) * fit.w * s, (0.5 - y) * fit.h * s));
        true
    }
    pub fn cover(&self, id: usize) -> Option<View> {
        let view = self.review.view();
        if !view.grouped() {
            return None;
        }
        self.assist
            .report
            .as_ref()?
            .group_of(id, view == View::Similar)
    }

    pub fn view_assistance(&mut self, view: View) {
        if let Some(report) = &self.assist.report {
            let bounds = self.review.bounds();
            let old = self.review.view();
            let focus = report
                .group(view)
                .or_else(|| report.group(old))
                .and_then(|g| report.best(g, &bounds));
            let mask = report.select(view, bounds);
            self.review.set_view(view, mask, focus);
            if self.pair.enabled {
                self.pair.enabled = false;
            }
            self.grid_offset = 0.;
            self.set_grid(true);
            self.changed();
        }
    }

    /// Keep the strongest in-scope preview pinned on the left and let
    /// arrow keys cycle the remaining group members on the right.
    pub fn compare_group(&mut self) -> bool {
        let Some(id) = self.review.id() else {
            return false;
        };
        if let Some(v) = self.cover(id) {
            self.view_assistance(v);
        }
        let Some(r) = &self.assist.report else {
            return false;
        };
        let Some(group) = r.group(self.review.view()) else {
            return false;
        };
        let mut choices: Vec<_> = group
            .ids
            .iter()
            .copied()
            .filter(|&i| self.review.position(i).is_some())
            .collect();
        if choices.len() < 2 {
            return false;
        }
        choices.sort_by_key(|&i| std::cmp::Reverse(r.quality(i).map_or(i32::MIN, |q| q.score())));
        let pin = choices[0];
        let candidate = if id != pin && choices.contains(&id) {
            id
        } else {
            choices[1]
        };
        self.pin_and_show(pin, candidate)
    }
}
