//! Pointer stacking and keyboard traversal share the regions from the last
//! submitted frame. No second list of menu commands is allocated.
use crate::{
    geometry::{Point, Rect},
    model::{Action, Hit},
};

pub fn hit_at(hits: &[Hit], p: Point) -> Action {
    hits.iter()
        .rev()
        .find(|hit| hit.rect.contains(p))
        .map_or(Action::None, |hit| hit.action)
}

#[derive(Default)]
pub struct HitMap {
    pub(super) regions: Vec<Hit>,
    menu_start: Option<usize>,
}

impl HitMap {
    pub fn clear(&mut self) {
        self.regions.clear();
        self.menu_start = None;
    }

    pub fn regions(&self) -> &[Hit] {
        &self.regions
    }

    pub(super) fn push(&mut self, rect: Rect, action: Action) {
        if rect.w > 0. && rect.h > 0. {
            self.regions.push(Hit { rect, action });
        }
    }

    pub(super) fn begin_focus(&mut self) {
        self.menu_start = Some(self.regions.len());
    }

    /// Block background input even if a menu loses its source photo before paint.
    pub(super) fn dismiss_outside(&mut self, window: Rect, keep: impl Fn(&Hit) -> bool) {
        self.regions.retain(keep);
        self.regions.insert(
            0,
            Hit {
                rect: window,
                action: Action::Cancel,
            },
        );
    }

    /// Keep only uncovered triggers above the dismiss region. The blank part of
    /// the menu consumes clicks without participating in keyboard navigation.
    pub(super) fn popover(&mut self, panel: Rect) {
        self.regions.retain(|h| {
            let overlap = h.rect.intersection(panel);
            h.action == Action::Cancel || overlap.w <= 0. || overlap.h <= 0.
        });
        self.push(panel, Action::None);
        self.menu_start = Some(self.regions.len());
    }

    pub fn menu(&self, focus: Option<Hit>) -> Menu<'_> {
        let items = self.menu_start.map_or(&[][..], |i| &self.regions[i..]);
        let current = focus.and_then(|target| items.iter().position(|&h| h == target));
        Menu { items, current }
    }
}

pub struct Menu<'a> {
    items: &'a [Hit],
    current: Option<usize>,
}

impl Menu<'_> {
    /// Revalidate both the command and its location. An asynchronous progress
    /// update can replace the item under the old focus rectangle.
    pub fn focused(&self) -> Option<Hit> {
        self.current.map(|i| self.items[i])
    }

    pub fn step(&self, backwards: bool) -> Option<Hit> {
        let len = self.items.len();
        if len == 0 {
            return None;
        }
        let i = if backwards {
            (self.current.unwrap_or(0) + len - 1) % len
        } else {
            self.current.map_or(0, |i| (i + 1) % len)
        };
        Some(self.items[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{pt, rect};

    #[test]
    fn overlay_and_focus_share_the_draw_order() {
        let mut map = HitMap::default();
        let window = rect(0., 0., 400., 300.);
        map.push(window, Action::Canvas);
        map.push(rect(5., 10., 25., 25.), Action::Folders);
        map.push(rect(100., 10., 25., 25.), Action::Settings);
        map.dismiss_outside(window, |h| h.action != Action::Canvas);
        assert_eq!(hit_at(map.regions(), pt(101., 60.)), Action::Cancel);
        assert!(map.menu(None).step(false).is_none());
        map.popover(rect(80., 5., 200., 190.));
        map.push(rect(90., 20., 150., 30.), Action::Open);
        map.push(rect(90., 54., 150., 30.), Action::Add);
        assert_eq!(hit_at(map.regions(), pt(12., 15.)), Action::Folders);
        assert_eq!(hit_at(map.regions(), pt(105., 12.)), Action::None);
        assert_eq!(hit_at(map.regions(), pt(101., 23.)), Action::Open);
        assert_eq!(hit_at(map.regions(), pt(9., 156.)), Action::Cancel);
        let menu = map.menu(None);
        let first = menu.step(false).unwrap();
        let last = menu.step(true).unwrap();
        assert_eq!(first.action, Action::Open);
        assert_eq!(last.action, Action::Add);
        assert!(map.menu(Some(last)).step(false) == Some(first));
        assert!(map.menu(Some(first)).step(true) == Some(last));
        let capacity = map.regions.capacity();
        map.clear();
        assert!(map.menu(Some(first)).step(false).is_none());
        assert_eq!(map.regions.capacity(), capacity);
        map.dismiss_outside(window, |_| false);
        map.popover(window);
        map.push(first.rect, Action::Quit);
        assert!(map.menu(Some(first)).focused().is_none());
    }
}
