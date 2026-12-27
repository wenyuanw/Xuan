//! Immediate layout in logical pixels. Rows and columns consume a bounded
//! rectangle; a stack places independent overlays in the same rectangle.
use crate::geometry::{Rect, rect};

/// Place left to right, preserving the vertical bounds.
pub struct Row {
    remaining: Rect,
    gap: f32,
}

impl Row {
    pub fn new(bounds: Rect, gap: f32) -> Self {
        Self {
            remaining: bounds,
            gap: gap.max(0.),
        }
    }

    pub fn take(&mut self, width: f32) -> Rect {
        let r = &mut self.remaining;
        let width = width.max(0.).min(r.w.max(0.));
        let cell = rect(r.x, r.y, width, r.h.max(0.));
        let step = (width + self.gap).min(r.w.max(0.));
        r.x += step;
        r.w -= step;
        cell
    }
}

/// Place top to bottom, preserving the horizontal bounds.
pub struct Column {
    remaining: Rect,
    gap: f32,
}

impl Column {
    pub fn new(bounds: Rect, gap: f32) -> Self {
        Self {
            remaining: bounds,
            gap: gap.max(0.),
        }
    }

    pub fn take(&mut self, height: f32) -> Rect {
        let r = &mut self.remaining;
        let height = height.max(0.).min(r.h.max(0.));
        let cell = rect(r.x, r.y, r.w.max(0.), height);
        let step = (height + self.gap).min(r.h.max(0.));
        r.y += step;
        r.h -= step;
        cell
    }
}

/// Layers use the same inset bounds. Paint order also determines hit priority.
#[derive(Clone, Copy)]
pub struct Stack(pub Rect);

impl Stack {
    pub fn top_left(self, width: f32, height: f32) -> Rect {
        let r = self.0;
        rect(
            r.x,
            r.y,
            width.max(0.).min(r.w.max(0.)),
            height.max(0.).min(r.h.max(0.)),
        )
    }

    pub fn top_right(self, width: f32, height: f32) -> Rect {
        let cell = self.top_left(width, height);
        cell.shift((self.0.w - cell.w).max(0.), 0.)
    }

    pub fn bottom_left(self, width: f32, height: f32) -> Rect {
        let cell = self.top_left(width, height);
        cell.shift(0., (self.0.h - cell.h).max(0.))
    }

    pub fn bottom_right(self, width: f32, height: f32) -> Rect {
        let cell = self.top_right(width, height);
        cell.shift(0., (self.0.h - cell.h).max(0.))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_layout_cannot_overflow_or_overlap() {
        let bounds = rect(10., 8., 41.5, 21.5);
        let mut row = Row::new(bounds, 2.5);
        assert_eq!(row.take(14.), rect(10., 8., 14., 21.5));
        assert_eq!(row.take(60.), rect(26.5, 8., 25., 21.5));
        assert_eq!(row.take(8.).w, 0.);
        let mut column = Column::new(bounds, 1.5);
        assert_eq!(column.take(10.).b(), 18.);
        assert_eq!(column.take(12.), rect(10., 19.5, 41.5, 10.));
        assert_eq!(column.take(2.).h, 0.);
    }

    #[test]
    fn corners_share_bounds_and_clip_to_small_photos() {
        let bounds = rect(5., 9., 20., 14.);
        let stack = Stack(bounds);
        assert_eq!(stack.top_left(12., 7.), rect(5., 9., 12., 7.));
        assert_eq!(stack.top_right(8., 6.), rect(17., 9., 8., 6.));
        assert_eq!(stack.bottom_left(40., 8.), rect(5., 15., 20., 8.));
        assert_eq!(stack.bottom_right(100., 100.), bounds);
    }
}
