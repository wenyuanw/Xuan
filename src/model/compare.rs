//! A pinned reference retains its own source. Mark, export and delete continue
//! to operate on the original review cursor, always the right-hand candidate.
use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pin {
    pub id: usize,
    pub jpg: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Comparison {
    pin: Option<Pin>,
    pub enabled: bool,
    pub linked: bool,
    pub split: f32,
    pub zoom: Zoom,
}
impl Default for Comparison {
    fn default() -> Self {
        Self {
            pin: None,
            enabled: false,
            linked: true,
            split: 0.5,
            zoom: Zoom::fit(),
        }
    }
}

impl Model {
    pub fn comparing(&self) -> bool {
        self.pair.enabled && !self.grid && self.pair.pin.is_some()
    }
    pub fn reference(&self) -> Option<Pin> {
        self.pair.pin.filter(|_| self.comparing())
    }
    // Album indices are transient. Resolve the same source again on refresh
    // or partial recycle so a shifted index never pins a different exposure.
    pub(super) fn rebound_pair(&self, next: &Catalog) -> Option<Comparison> {
        let pin = self.reference()?;
        let old = self.catalog.photos[pin.id].source(pin.jpg);
        let id = next.locate(&old.path)?;
        let photo = &next.photos[id];
        let jpg = photo.jpeg.as_ref().is_some_and(|j| j.path == old.path);
        let source = photo.source(jpg);
        if old.path != source.path || old.len != source.len || old.modified != source.modified {
            return None;
        }
        Some(Comparison {
            pin: Some(Pin { id, jpg }),
            ..self.pair
        })
    }
    pub fn reference_key(&self) -> Option<Key> {
        let pin = self.reference()?;
        Some(Key {
            epoch: self.loader.epoch(),
            id: pin.id,
            jpg: pin.jpg,
            level: Level::Fast,
        })
    }
    pub fn reference_image(&self) -> Option<(Key, &Frame)> {
        let key = self.reference_key()?;
        let zoomed = if self.pair.linked {
            self.zoom.active()
        } else {
            self.pair.zoom.active()
        };
        self.preview(key, true, zoomed)
    }
    pub(super) fn reference_pos(&self) -> Option<usize> {
        self.review.position(self.reference()?.id)
    }
    fn pin(&self, id: usize) -> Pin {
        Pin {
            id,
            jpg: self.jpg && self.catalog.photos[id].jpeg.is_some(),
        }
    }
    fn apply_pair(&mut self, reference: Pin, candidate: usize) {
        self.review.selection.clear();
        self.review.goto(candidate);
        self.grid = false;
        self.pair.enabled = true;
        self.pair.pin = Some(reference);
        self.paging = Paging::default();
        self.changed();
    }
    pub(super) fn pin_and_show(&mut self, id: usize, candidate: usize) -> bool {
        let Some(pos) = self.review.position(candidate) else {
            return false;
        };
        self.apply_pair(self.pin(id), pos);
        true
    }
    pub fn begin_compare(&mut self) -> bool {
        if self.comparing() {
            return true;
        }
        if self.review.len() < 2 {
            return false;
        }
        let id = self.review.id().unwrap();
        let selection = &self.review.selection.ids;
        if self.grid && selection.len() == 2 {
            let first = *selection.first().unwrap();
            let last = *selection.last().unwrap();
            let (a, b) = if id == first {
                (last, first)
            } else {
                (first, last)
            };
            if let Some(pos) = self.review.position(b) {
                self.apply_pair(self.pin(a), pos);
                return true;
            }
        }
        let pos = self.review.pos;
        let pin = self
            .pair
            .pin
            .filter(|p| p.id != id && self.review.position(p.id).is_some())
            .unwrap_or_else(|| {
                let other = if pos + 1 < self.review.len() {
                    pos + 1
                } else {
                    pos - 1
                };
                self.pin(self.review.visible[other])
            });
        self.apply_pair(pin, pos);
        true
    }
    pub fn end_compare(&mut self) {
        self.pair.enabled = false;
        self.pair.zoom = Zoom::fit();
        self.paging = Paging::default();
        self.changed();
    }
    pub fn pin_current(&mut self) {
        if !self.comparing() {
            return;
        }
        let current = self.pin(self.review.id().unwrap());
        let pos = self.review.pos;
        let candidate = if pos + 1 < self.review.len() {
            pos + 1
        } else {
            pos.saturating_sub(1)
        };
        self.apply_pair(current, candidate);
    }
    pub fn swap_pair(&mut self) {
        if let (Some(pos), Some(pin), Some(id)) =
            (self.reference_pos(), self.reference(), self.review.id())
        {
            let current = self.pin(id);
            self.jpg = pin.jpg;
            self.apply_pair(current, pos);
        }
    }
    // Do not implicitly choose a different reference when the user changes
    // a folder or filter. Either retain the exact pin or leave comparison.
    pub(super) fn reconcile_pair(&mut self) {
        if !self.comparing() {
            return;
        }
        if self.review.len() < 2 || self.reference_pos().is_none() {
            self.pair.enabled = false;
        } else if self.reference_pos() == Some(self.review.pos) {
            let pos = self.review.pos;
            self.review.goto(if pos + 1 < self.review.len() {
                pos + 1
            } else {
                pos - 1
            });
        }
    }
    pub fn destination(&self, pos: usize) -> Option<usize> {
        let last = self.review.len().checked_sub(1)?;
        let mut next = pos.min(last);
        if self.reference_pos() == Some(next) {
            // Home/End must reach the first/last unpinned exposure even
            // if the reference happens to sit at that edge.
            next = if next == 0 || (next > self.review.pos && next < last) {
                next.checked_add(1).filter(|i| *i <= last)?
            } else {
                next.checked_sub(1)?
            };
        }
        (next != self.review.pos).then_some(next)
    }
    pub fn can_step(&self, by: isize) -> bool {
        self.destination(self.review.pos.saturating_add_signed(by))
            .is_some()
    }
    pub fn reference_fit(&self) -> Rect {
        let (w, h) = self
            .reference_image()
            .map_or((3, 2), |(_, f)| f.info.oriented());
        self.layout().reference.fit(w as f32, h as f32)
    }
    pub fn pane(&self, left: bool) -> (Rect, Rect) {
        if left {
            (self.layout().reference, self.reference_fit())
        } else {
            (self.layout().stage, self.fitted())
        }
    }
    pub fn pane_native(&self, left: bool) -> f32 {
        if left {
            self.reference_image().map_or(1., |(_, f)| {
                f.info.oriented().0 as f32 / (self.reference_fit().w * self.dpi).max(1.)
            })
        } else {
            self.one_to_one()
        }
    }

    fn linked_view(&self, src: Zoom, left: bool) -> Zoom {
        if !src.active() {
            return Zoom::fit();
        }
        let (target, fit) = self.pane(!left);
        let origin = self.pane(left).1;
        let ratio = (src.ratio * self.pane_native(!left) / self.pane_native(left).max(0.001))
            .clamp(0.001, 256.);
        let mut zoom = Zoom {
            ratio,
            pan: pt(
                src.pan.x * fit.w * ratio / (origin.w * src.ratio).max(1.),
                src.pan.y * fit.h * ratio / (origin.h * src.ratio).max(1.),
            ),
        };
        zoom.clamp(target, fit);
        zoom
    }
    pub fn pane_zoom(&self, left: bool) -> Zoom {
        if !left {
            return self.zoom;
        }
        if self.pair.linked {
            self.linked_view(self.zoom, false)
        } else {
            self.pair.zoom
        }
    }
    pub fn set_pane_zoom(&mut self, left: bool, z: Zoom) {
        if !left {
            self.zoom = z
        } else if self.pair.linked {
            self.zoom = self.linked_view(z, true)
        } else {
            self.pair.zoom = z
        }
    }
    pub fn zoom_pane(&mut self, left: bool, to: f32, point: Point) {
        if !left {
            return self.zoom_at(to, point);
        }
        if self.reference_image().is_none() {
            return;
        }
        let native = self.pane_native(left);
        let (stage, fit) = self.pane(left);
        let mut zoom = self.pane_zoom(left);
        zoom.zoom_at(
            stage,
            fit,
            to.clamp(native.min(1.), (native * 4.).clamp(4., 256.)),
            point,
        );
        self.set_pane_zoom(left, zoom);
        self.request(true);
    }
    pub fn pan_to(&mut self, left: bool, offset: Point) {
        let (stage, fit) = self.pane(left);
        let mut zoom = self.pane_zoom(left);
        zoom.pan = offset;
        zoom.clamp(stage, fit);
        self.set_pane_zoom(left, zoom);
    }
    pub fn fit_both(&mut self) {
        self.assist.pending_eye = None;
        self.zoom = Zoom::fit();
        self.pair.zoom = Zoom::fit();
    }
    pub fn toggle_link(&mut self) {
        if !self.comparing() {
            return;
        }
        self.pair.zoom = self.pane_zoom(true);
        self.pair.linked = !self.pair.linked;
        self.request(true);
    }
    pub fn split_at(&mut self, x: f32) {
        if !self.comparing() {
            return;
        }
        let layout = self.layout();
        let old = self.fitted();
        let old_ref = self.reference_fit();
        let width = layout.stage.w + layout.reference.w;
        self.pair.split =
            ((x - layout.reference.x - layout.divider.w * 0.5) / width.max(1.)).clamp(0.30, 0.70);
        let next = self.layout();
        self.zoom
            .reframe(old, self.dpi, next.stage, self.fitted(), self.dpi);
        self.pair.zoom.reframe(
            old_ref,
            self.dpi,
            next.reference,
            self.reference_fit(),
            self.dpi,
        );
    }
}
