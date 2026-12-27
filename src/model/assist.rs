use super::*;
use crate::analysis::{Report, View};
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Default)]
pub struct Assistance {
    pub progress: Option<Arc<AtomicUsize>>,
    pub paused: bool,
    pub basic_only: bool,
    pub report: Option<Report>,
    pub counts: [usize; 8],
    pub measured: usize,
    pub assessed: usize,
    pub(super) pending_eye: Option<Key>,
}
impl Assistance {
    pub const VIEWS: [View; 8] = [
        View::Bursts,
        View::Similar,
        View::Best,
        View::Soft,
        View::Dark,
        View::Bright,
        View::Copies,
        View::Eyes,
    ];

    /// Summarize once when opening the menu or receiving a new report.
    /// Hovering a row never rebuilds the eight result masks.
    pub fn summarize(&mut self, bounds: std::ops::Range<usize>) {
        let Some(report) = &self.report else { return };
        self.counts = Self::VIEWS.map(|view| {
            report
                .select(view, bounds.clone())
                .into_iter()
                .filter(|v| *v)
                .count()
        });
        self.measured = bounds
            .clone()
            .filter(|&i| report.quality(i).is_some())
            .count();
        self.assessed = bounds
            .into_iter()
            .filter(|&i| report.quality(i).is_some_and(|q| q.portrait.assessed > 0))
            .count();
    }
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
        if self.assist.pending_eye.take().is_some() || self.zoom.active() {
            self.fit_both();
            self.request(true);
            return true;
        }
        if self.image().is_none() {
            self.assist.pending_eye = self
                .active_key()
                .filter(|k| self.loader.failed(*k).is_none());
            self.request(true);
            return self.assist.pending_eye.is_some();
        }
        let fit = self.fitted();
        self.zoom_at(self.one_to_one().max(2.), self.layout().stage.center());
        let s = self.zoom.ratio;
        self.pan_to(false, pt((0.5 - x) * fit.w * s, (0.5 - y) * fit.h * s));
        true
    }
    /// A grid cell can be opened before its image has arrived. Bind zoom
    /// to this exact epoch/file/source and drop it on any navigation.
    pub fn finish_eye_zoom(&mut self) {
        if let Some(key) = self.assist.pending_eye {
            if self.active_key() != Some(key) || self.grid || self.loader.failed(key).is_some() {
                self.assist.pending_eye = None;
            } else if self.image().is_some() {
                self.assist.pending_eye = None;
                if !self.zoom.active() {
                    self.focus_eyes();
                }
            }
        }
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
            // A hand-picked frame takes precedence on the cover. The
            // original recommendation is still available for comparison.
            let mut focus = report
                .group(view)
                .or_else(|| report.group(old))
                .and_then(|g| report.best(g, &bounds));
            let mut mask = report.select(view, bounds.clone());
            if view.grouped() {
                let groups = if view == View::Bursts {
                    &report.bursts
                } else {
                    &report.similar
                };
                for group in groups {
                    let Some(auto) = report.best(group, &bounds).filter(|id| mask[*id]) else {
                        continue;
                    };
                    if let Some(chosen) = group
                        .ids
                        .iter()
                        .copied()
                        .filter(|id| bounds.contains(id) && self.review.marks[*id] == Mark::Pick)
                        .max_by_key(|&id| {
                            (self.review.ratings[id], id == auto, std::cmp::Reverse(id))
                        })
                    {
                        mask[auto] = false;
                        mask[chosen] = true;
                        if focus == Some(auto) {
                            focus = Some(chosen);
                        }
                    }
                }
            }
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
