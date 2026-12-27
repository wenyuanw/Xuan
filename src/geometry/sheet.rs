//! The contact sheet remembers only aspect ratios, never additional bitmaps.
//! Geometry is rebuilt when the viewport, filter or measured dimensions change.
//! Scrolling and hit testing reuse it and visit only intersecting rows.
use super::{Rect, rect};
use std::{cell::RefCell, ops::Range, rc::Rc};

const GAP: f32 = 15.;
const GUTTER: f32 = 22.;
const PAD: f32 = 8.;
const CAPTION: f32 = 33.;
const TOP: f32 = 20.;
const BOTTOM: f32 = 82.;
const FRAME: f32 = PAD + CAPTION;

#[derive(Clone, Debug)]
struct Row {
    top: f32,
    height: f32,
    cells: Range<usize>,
}
impl Row {
    fn bottom(&self) -> f32 {
        self.top + self.height + FRAME
    }
}

#[derive(Debug, Default)]
struct Rows {
    list: Vec<Row>,
    images: Vec<Rect>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct LayoutKey {
    view: Rect,
    width: f32,
    count: usize,
    revision: u64,
}

#[derive(Default)]
pub struct ContactSheet {
    ratios: Vec<f32>,
    pending: bool,
    cache: RefCell<Option<(LayoutKey, Grid)>>,
}

impl ContactSheet {
    pub fn measure(&mut self, id: usize, (w, h): (u32, u32)) -> bool {
        if w == 0 || h == 0 {
            return false;
        }
        if id >= self.ratios.len() {
            self.ratios.resize(id + 1, 1.5)
        }
        let ratio = (w as f32 / h as f32).clamp(0.18, 5.0);
        if (ratio - self.ratios[id]).abs() < 0.012 {
            return false;
        }
        self.ratios[id] = ratio;
        self.pending = true;
        true
    }
    pub fn pending(&self) -> bool {
        self.pending
    }
    pub fn settle(&mut self) -> bool {
        if !std::mem::take(&mut self.pending) {
            return false;
        }
        *self.cache.get_mut() = None;
        true
    }
    pub fn layout(
        &self,
        view: Rect,
        width: f32,
        scroll: f32,
        ids: &[usize],
        revision: u64,
    ) -> Grid {
        let key = LayoutKey {
            view,
            width,
            count: ids.len(),
            revision,
        };
        let mut cache = self.cache.borrow_mut();
        if cache.as_ref().is_none_or(|(prev, _)| *prev != key) {
            let grid = Grid::build(view, width, ids, &self.ratios);
            *cache = Some((key, grid));
        }
        let mut grid = cache.as_ref().unwrap().1.clone();
        grid.scroll = scroll.clamp(0., grid.max);
        grid
    }
}

#[derive(Clone, Debug)]
pub struct Grid {
    pub view: Rect,
    pub cols: usize,
    pub cell: f32,
    pub stride: f32,
    pub scroll: f32,
    pub max: f32,
    rows: Rc<Rows>,
}

impl Grid {
    fn build(view: Rect, width: f32, ids: &[usize], ratios: &[f32]) -> Self {
        let available = (view.w - 2. * GUTTER).max(36.);
        let target = (width / 1.5).clamp(88., 252.);
        let aspect = |id: usize| ratios.get(id).copied().unwrap_or(1.5);
        let mut rows = Rows {
            images: Vec::with_capacity(ids.len()),
            ..Rows::default()
        };
        let mut first = 0;
        let mut y = TOP;
        let mut max_cols = 1;
        while first < ids.len() {
            let mut sum = 0.;
            let mut end = first;
            let mut height = 0_f32;
            for &id in &ids[first..] {
                let n = (end - first) as f32;
                let ratio = aspect(id);
                let candidate = (available - n * GAP - 2. * PAD * (n + 1.)) / (sum + ratio);
                // Pick whichever row boundary stays closest to the desired height.
                if n > 0.
                    && candidate < target
                    && (candidate - target).abs() > (height - target).abs()
                {
                    break;
                }
                sum += ratio;
                end += 1;
                height = candidate;
                if height <= target {
                    break;
                }
            }
            if end == ids.len() {
                height = height.min(target * 1.15)
            }
            let mut x = GUTTER + PAD;
            for &id in &ids[first..end] {
                let w = aspect(id) * height;
                rows.images.push(rect(x, y + PAD, w, height));
                x += w + 2. * PAD + GAP;
            }
            rows.list.push(Row {
                top: y,
                height,
                cells: first..end,
            });
            max_cols = max_cols.max(end - first);
            first = end;
            y += height + FRAME + GAP;
        }
        let stride = if rows.list.is_empty() {
            target + FRAME + GAP
        } else {
            (y - TOP) / rows.list.len() as f32
        };
        let max = (y - GAP + BOTTOM - view.h).max(0.);
        Self {
            view,
            cols: max_cols,
            cell: width + GAP,
            stride,
            max,
            scroll: 0.,
            rows: Rc::new(rows),
        }
    }

    fn row(&self, pos: usize) -> usize {
        self.rows.list.partition_point(|row| row.cells.end <= pos)
    }
    pub fn range(&self, len: usize) -> Range<usize> {
        let visible = self.between(self.view.y, self.view.b());
        visible.start.min(len)..visible.end.min(len)
    }
    pub fn between(&self, top: f32, bottom: f32) -> Range<usize> {
        let start = top - self.view.y + self.scroll;
        let end = bottom - self.view.y + self.scroll;
        let rows = &self.rows.list;
        let first = rows.partition_point(|r| r.bottom() < start);
        let last = rows.partition_point(|r| r.top <= end);
        let at = |i| {
            rows.get(i)
                .map_or(self.rows.images.len(), |r: &Row| r.cells.start)
        };
        at(first)..at(last)
    }
    pub fn item(&self, pos: usize) -> Rect {
        self.rows
            .images
            .get(pos)
            .copied()
            .unwrap_or_default()
            .shift(self.view.x, self.view.y - self.scroll)
    }
    pub fn card(&self, pos: usize) -> Rect {
        let r = self.item(pos);
        rect(r.x - PAD, r.y - PAD, r.w + 2. * PAD, r.h + FRAME)
    }
    pub fn reveal(&self, pos: usize) -> f32 {
        let Some(row) = self.rows.list.get(self.row(pos)) else {
            return 0.;
        };
        let top = (row.top - 12.).max(0.);
        let bottom = (row.bottom() + BOTTOM - self.view.h).min(top);
        self.scroll.clamp(bottom, top).clamp(0., self.max)
    }
    pub fn restore(&self, pos: usize, offset: f32) -> f32 {
        (self.item(pos).y - self.view.y + self.scroll - offset).clamp(0., self.max)
    }
    pub fn vertical(&self, pos: usize, direction: isize, page: bool) -> usize {
        let rows = &self.rows.list;
        let from = self.row(pos);
        let Some(row) = rows.get(from) else {
            return pos;
        };
        let adjacent = from.saturating_add_signed(direction).min(rows.len() - 1);
        let target = if !page {
            adjacent
        } else {
            let y = row.top + direction as f32 * (self.view.h - 70.).max(1.);
            let by_page = rows.partition_point(|r| r.bottom() < y).min(rows.len() - 1);
            if direction > 0 {
                adjacent.max(by_page)
            } else {
                adjacent.min(by_page)
            }
        };
        let center = self.item(pos).cx();
        rows[target]
            .cells
            .clone()
            .min_by(|&a, &b| {
                let dist = |n| (self.item(n).cx() - center).abs();
                dist(a).total_cmp(&dist(b))
            })
            .unwrap_or(pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_respect_orientation_and_stay_in_bounds() {
        let mut sheet = ContactSheet::default();
        let dims = [(6000, 4000), (4000, 6000), (4000, 4000), (3500, 2000)];
        let ids = (0..2138).collect::<Vec<_>>();
        for &i in &ids {
            sheet.measure(i, dims[i % 4]);
        }
        sheet.settle();
        for w in [617., 824., 1234., 3640.] {
            let view = rect(204., 58., w, 580.);
            let g = sheet.layout(view, 225., 0., &ids, 0);
            for &id in &ids {
                let (tw, th) = dims[id % 4];
                let tile = g.item(id);
                assert!((tile.w / tile.h - tw as f32 / th as f32).abs() < 0.001);
                assert!(tile.w > 1. && tile.x >= view.x && tile.r() <= view.r() - 16.);
            }
            let end = sheet.layout(view, 225., g.reveal(ids.len() - 1), &ids, 0);
            assert!(end.range(ids.len()).contains(&(ids.len() - 1)));
            assert!(end.card(ids.len() - 1).b() < view.b());
            assert!(Rc::ptr_eq(&g.rows, &end.rows));
        }
    }

    #[test]
    fn reflow_and_anchoring_are_explicit_and_navigation_uses_actual_rows() {
        let mut sheet = ContactSheet::default();
        let view = rect(0., 58., 1050., 700.);
        let ids = (0..200).collect::<Vec<_>>();
        let g = sheet.layout(view, 226., 1800., &ids, 0);
        let anchor = g.range(200).start;
        let offset = g.item(anchor).y - view.y;
        sheet.measure(anchor, (4000, 6000));
        assert_eq!(
            sheet.layout(view, 226., 1800., &ids, 0).item(anchor),
            g.item(anchor)
        );
        sheet.settle();
        let g = sheet.layout(view, 226., 1800., &ids, 0);
        let g = sheet.layout(view, 226., g.restore(anchor, offset), &ids, 0);
        assert!((g.item(anchor).y - view.y - offset).abs() < 0.01);
        assert!(g.item(anchor).h > g.item(anchor).w);
        let lower = g.vertical(anchor, 1, false);
        assert!(g.item(lower).y > g.item(anchor).y);
        assert!(g.item(g.vertical(lower, -1, false)).y == g.item(anchor).y);
        assert!(g.vertical(anchor, 1, true) > lower);
    }
}
