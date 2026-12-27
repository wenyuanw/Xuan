#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

pub const fn pt(x: f32, y: f32) -> Point {
    Point { x, y }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}

impl Rect {
    pub fn r(self) -> f32 {
        self.x + self.w
    }
    pub fn b(self) -> f32 {
        self.y + self.h
    }
    pub fn cx(self) -> f32 {
        self.x + self.w * 0.5
    }
    pub fn cy(self) -> f32 {
        self.y + self.h * 0.5
    }
    pub fn center(self) -> Point {
        pt(self.cx(), self.cy())
    }
    pub fn inset(self, x: f32, y: f32) -> Self {
        rect(self.x + x, self.y + y, self.w - 2. * x, self.h - 2. * y)
    }
    pub fn shift(self, x: f32, y: f32) -> Self {
        rect(self.x + x, self.y + y, self.w, self.h)
    }
    pub fn centered(self, w: f32, h: f32) -> Self {
        rect(self.cx() - w * 0.5, self.cy() - h * 0.5, w, h)
    }
    pub fn contains(self, p: Point) -> bool {
        p.x >= self.x && p.x < self.r() && p.y >= self.y && p.y < self.b()
    }
    pub fn intersection(self, other: Rect) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        rect(
            x,
            y,
            (self.r().min(other.r()) - x).max(0.),
            (self.b().min(other.b()) - y).max(0.),
        )
    }
    pub fn fit(self, w: f32, h: f32) -> Self {
        let scale = (self.w / w.max(1.)).min(self.h / h.max(1.));
        self.centered(w * scale, h * scale)
    }
    pub fn cover(self, w: f32, h: f32) -> Self {
        let scale = (self.w / w.max(1.)).max(self.h / h.max(1.));
        self.centered(w * scale, h * scale)
    }
    pub fn snap(self, dpi: f32) -> Self {
        let snap = |v: f32| (v * dpi).round() / dpi;
        rect(snap(self.x), snap(self.y), snap(self.w), snap(self.h))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Zoom {
    // Relative to fit. The pan is a logical-pixel offset from the stage centre.
    pub ratio: f32,
    pub pan: Point,
}

impl Default for Zoom {
    fn default() -> Self {
        Self::fit()
    }
}

impl Zoom {
    pub fn fit() -> Self {
        Self {
            ratio: 1.,
            pan: Point::default(),
        }
    }
    pub fn active(self) -> bool {
        (self.ratio - 1.).abs() > 0.0001
    }
    pub fn dest(self, fitted: Rect) -> Rect {
        let s = self.ratio;
        fitted
            .centered(fitted.w * s, fitted.h * s)
            .shift(self.pan.x, self.pan.y)
    }
    pub fn clamp(&mut self, stage: Rect, fit: Rect) {
        let ex = ((fit.w * self.ratio - stage.w) * 0.5).max(0.);
        let ey = ((fit.h * self.ratio - stage.h) * 0.5).max(0.);
        self.pan.x = self.pan.x.clamp(-ex, ex);
        self.pan.y = self.pan.y.clamp(-ey, ey);
    }
    pub fn zoom_at(&mut self, stage: Rect, fit: Rect, to: f32, p: Point) {
        if to <= 0. || (to - 1.).abs() <= 0.0001 {
            *self = Self::fit();
            return;
        }
        let factor = to / self.ratio;
        self.pan.x = (p.x - stage.cx()) * (1. - factor) + self.pan.x * factor;
        self.pan.y = (p.y - stage.cy()) * (1. - factor) + self.pan.y * factor;
        self.ratio = to;
        self.clamp(stage, fit);
    }

    pub fn reframe(&mut self, old: Rect, before: f32, stage: Rect, fit: Rect, after: f32) {
        if !self.active() || fit.w <= 0. || old.w <= 0. {
            return;
        }
        self.ratio *= old.w * before / (fit.w * after);
        self.pan.x *= before / after;
        self.pan.y *= before / after;
        self.clamp(stage, fit);
    }
}

pub const BAR: f32 = 58.;
pub const FOOT: f32 = 50.;
pub const STRIP: f32 = 92.;
pub const STRIDE: f32 = 105.;
pub const RAIL: f32 = 24.;

#[derive(Clone, Copy, Debug)]
pub struct Layout {
    pub window: Rect,
    pub header: Rect,
    pub stage: Rect,
    pub info: Rect,
    pub foot: Rect,
    pub strip: Rect,
    pub fullscreen: bool,
}

impl Layout {
    pub fn new(w: f32, h: f32, grid: bool, info: bool, strip: bool, full: bool) -> Self {
        let top = if full { 0. } else { BAR };
        let bottom = if full || grid || !strip { 0. } else { STRIP };
        let foot = if full || grid { 0. } else { FOOT };
        let side = if info && !grid && !full {
            286f32.min(w * 0.32)
        } else {
            0.
        };
        let content_h = (h - top - bottom - foot).max(1.);
        Self {
            window: rect(0., 0., w, h),
            header: rect(0., 0., w, top),
            stage: rect(0., top, w - side, content_h),
            info: rect(w - side, top, side, content_h),
            foot: rect(0., h - bottom - foot, w, foot),
            strip: rect(0., h - bottom, w, bottom),
            fullscreen: full,
        }
    }

    pub fn fitted(self, size: (u32, u32)) -> Rect {
        let margin = if self.fullscreen {
            0.
        } else {
            if self.window.h >= 760. { 16. } else { 10. }
        };
        self.stage
            .inset(margin, margin)
            .fit(size.0 as f32, size.1 as f32)
    }

    pub fn strip_max(self, count: usize) -> f32 {
        (STRIDE * count as f32 - 9. + 2. * RAIL - self.window.w).max(0.)
    }

    pub fn strip_centered(self, pos: usize, len: usize) -> f32 {
        (pos as f32 * STRIDE + RAIL + 48. - self.window.w * 0.5).clamp(0., self.strip_max(len))
    }

    pub fn strip_item(self, pos: usize, offset: f32) -> Rect {
        rect(
            RAIL + pos as f32 * STRIDE - offset,
            self.strip.y + 9.,
            96.,
            64.,
        )
    }

    pub fn strip_range(self, offset: f32, len: usize) -> std::ops::Range<usize> {
        let first = ((offset - RAIL) / STRIDE).floor().max(0.) as usize;
        let count = (self.window.w / STRIDE).ceil() as usize + 2;
        first.min(len)..(first + count).min(len)
    }

    pub fn grid(self, width: f32, scroll: f32, count: usize) -> Grid {
        let view = rect(
            0.,
            self.header.b() + 54.,
            self.window.w,
            (self.window.h - self.header.b() - 54.).max(1.),
        );
        let space = view.w - 2. * RAIL;
        let gap = 16.;
        let cols = (((space + gap) / (width + gap)).round() as usize).clamp(2, 20);
        let cell = (space + gap) / cols as f32;
        let h = ((cell - gap) / 1.5).round();
        let stride = h + 43.;
        let rows = count.div_ceil(cols);
        let max = (rows as f32 * stride + 10. - view.h).max(0.);
        Grid {
            view,
            cols,
            cell,
            h,
            stride,
            max,
            scroll: scroll.clamp(0., max),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub view: Rect,
    pub cols: usize,
    pub cell: f32,
    pub h: f32,
    pub stride: f32,
    pub max: f32,
    pub scroll: f32,
}

impl Grid {
    pub fn range(self, len: usize) -> std::ops::Range<usize> {
        let first = (self.scroll / self.stride).floor() as usize * self.cols;
        let rows = (self.view.h / self.stride).ceil() as usize + 1;
        first.min(len)..(first + rows * self.cols).min(len)
    }
    pub fn item(self, pos: usize) -> Rect {
        rect(
            RAIL + (pos % self.cols) as f32 * self.cell,
            self.view.y + 6. + (pos / self.cols) as f32 * self.stride - self.scroll,
            self.cell - 16.,
            self.h,
        )
    }
    pub fn reveal(self, pos: usize) -> f32 {
        let y = (pos / self.cols) as f32 * self.stride;
        if y < self.scroll {
            y
        } else if y + self.stride + 6. > self.scroll + self.view.h {
            (y + self.stride + 6. - self.view.h).clamp(0., self.max)
        } else {
            self.scroll
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zoom_preserves_pointer_and_returns_to_fit() {
        let stage = rect(0., 0., 800., 600.);
        let fitted = stage.fit(6000., 4000.);
        let mut zoom = Zoom::fit();
        let p = pt(500., 300.);
        zoom.zoom_at(stage, fitted, 3., p);
        let after = zoom.dest(fitted);
        assert!(((p.x - fitted.x) / fitted.w - (p.x - after.x) / after.w).abs() < 1e-5);
        zoom.zoom_at(stage, fitted, 1., p);
        assert!(!zoom.active());
        assert_eq!(zoom.dest(fitted), fitted);
    }
    #[test]
    fn pixel_zoom_does_not_change_with_dpi_or_panel_resize() {
        let old = rect(0., 0., 1200., 700.);
        let before = old.fit(6192., 4128.);
        let mut z = Zoom::fit();
        z.zoom_at(old, before, 6192. / (before.w * 2.), pt(605., 355.));
        let next = rect(0., 0., 1080., 660.);
        let after = next.fit(6192., 4128.);
        z.reframe(before, 2., next, after, 1.25);
        assert!((z.dest(after).w * 1.25 - 6192.).abs() < 0.01);
        let mut small = Zoom::fit();
        small.zoom_at(next, after, 0.5, next.center());
        assert!(small.active());
        assert_eq!(small.dest(after).w, after.w * 0.5);
    }
    #[test]
    fn filmstrip_and_grid_keep_last_item_in_view() {
        for n in [1, 3, 19, 100, 2138] {
            let l = Layout::new(1270., 800., false, false, true, false);
            let offset = l.strip_centered(n - 1, n);
            assert!(l.strip_range(offset, n).contains(&(n - 1)));
            let grid = l.grid(216., 0., n);
            let end = l.grid(216., grid.reveal(n - 1), n);
            assert!(end.range(n).contains(&(n - 1)));
            assert!(end.item(n - 1).b() <= end.view.b());
        }
    }
}
