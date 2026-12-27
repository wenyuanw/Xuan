//! Selection and navigation are independent of rendering and IO. A position
//! indexes the filtered list; photo IDs always index the immutable catalog.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, ops::Range};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mark {
    #[default]
    None,
    Pick,
    Reject,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Picks,
    Rejects,
    Unmarked,
}

impl Filter {
    pub fn accepts(self, mark: Mark) -> bool {
        self == Self::All
            || matches!(
                (self, mark),
                (Self::Picks, Mark::Pick)
                    | (Self::Rejects, Mark::Reject)
                    | (Self::Unmarked, Mark::None)
            )
    }
}

#[derive(Debug)]
struct Edit {
    values: Vec<(usize, Mark)>,
    filter: Filter,
    focus: usize,
    folder: Option<(usize, Range<usize>)>,
}

/// Selection is temporary and never serialized. IDs refer to the catalog
/// even when only some photos are visible. The range anchor is a view index.
#[derive(Debug, Default, Clone)]
pub struct Selection {
    pub ids: BTreeSet<usize>,
    anchor: Option<usize>,
}

impl Selection {
    pub fn clear(&mut self) {
        self.ids.clear();
        self.anchor = None;
    }
    pub fn len(&self) -> usize {
        self.ids.len()
    }
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }
}

#[derive(Debug, Default)]
pub struct Review {
    pub marks: Vec<Mark>,
    pub filter: Filter,
    pub visible: Vec<usize>,
    order: Vec<usize>,
    rank: Vec<usize>,
    pub pos: usize,
    pub picks: usize,
    pub rejects: usize,
    empty_anchor: usize,
    folder: Option<(usize, Range<usize>)>,
    pub(crate) revision: u64,
    history: Vec<Edit>,
    pub selection: Selection,
}

impl Review {
    pub fn new(marks: Vec<Mark>, start: usize) -> Self {
        Self {
            picks: marks.iter().filter(|&&m| m == Mark::Pick).count(),
            rejects: marks.iter().filter(|&&m| m == Mark::Reject).count(),
            visible: (0..marks.len()).collect(),
            order: (0..marks.len()).collect(),
            rank: (0..marks.len()).collect(),
            pos: start.min(marks.len().saturating_sub(1)),
            marks,
            ..Self::default()
        }
    }

    pub fn id(&self) -> Option<usize> {
        self.visible.get(self.pos).copied()
    }
    /// Remember where to return when a filter has no results.
    pub fn anchor(&self) -> Option<usize> {
        self.id()
            .or_else(|| (!self.marks.is_empty()).then_some(self.empty_anchor))
    }
    pub fn current_mark(&self) -> Mark {
        self.id().map_or(Mark::None, |id| self.marks[id])
    }
    pub fn len(&self) -> usize {
        self.visible.len()
    }
    pub fn is_empty(&self) -> bool {
        self.visible.is_empty()
    }
    pub fn select_at(&mut self, pos: usize, additive: bool, extend: bool) {
        let Some(&id) = self.visible.get(pos) else {
            return;
        };
        let s = &mut self.selection;
        if extend {
            let first = *s.anchor.get_or_insert(self.pos);
            if !additive {
                s.ids.clear();
            }
            s.ids.extend(&self.visible[first.min(pos)..=first.max(pos)]);
        } else {
            s.anchor = Some(pos);
            if !additive {
                s.ids.clear();
            }
            if !s.ids.insert(id) {
                s.ids.remove(&id);
            }
        }
        self.pos = pos;
    }

    pub fn select_all(&mut self) {
        self.selection.ids = self.visible.iter().copied().collect();
        self.selection.anchor = Some(self.pos);
    }

    pub fn step(&mut self, by: isize) -> bool {
        self.goto(self.pos.saturating_add_signed(by))
    }

    pub fn goto(&mut self, pos: usize) -> bool {
        let new_pos = pos.min(self.visible.len().saturating_sub(1));
        if self.pos == new_pos {
            return false;
        }
        self.pos = new_pos;
        true
    }

    pub fn folder(&self) -> Option<usize> {
        self.folder.as_ref().map(|(id, _)| *id)
    }
    fn bounds(&self) -> Range<usize> {
        self.folder
            .as_ref()
            .map_or(0..self.marks.len(), |(_, bounds)| bounds.clone())
    }
    pub fn total(&self) -> usize {
        self.bounds().len()
    }
    pub fn processed(&self) -> usize {
        self.picks + self.rejects
    }
    pub fn unmarked(&self) -> usize {
        self.total().saturating_sub(self.processed())
    }
    fn restrict(&mut self, folder: Option<(usize, Range<usize>)>) {
        self.folder = folder;
        let marks = &self.marks[self.bounds()];
        self.picks = marks.iter().filter(|&&m| m == Mark::Pick).count();
        self.rejects = marks.iter().filter(|&&m| m == Mark::Reject).count();
    }
    pub fn set_folder(&mut self, folder: Option<(usize, Range<usize>)>) {
        let old = self.anchor().unwrap_or(0);
        let folder =
            folder.filter(|(_, range)| range.start <= range.end && range.end <= self.marks.len());
        self.restrict(folder);
        self.filter = Filter::All;
        let anchor = if self.bounds().contains(&old) {
            old
        } else {
            self.order
                .iter()
                .copied()
                .find(|id| self.bounds().contains(id))
                .unwrap_or(0)
        };
        self.rebuild(anchor);
    }

    pub fn position(&self, id: usize) -> Option<usize> {
        self.visible
            .binary_search_by_key(self.rank.get(id)?, |&i| self.rank[i])
            .ok()
    }
    pub fn set_order(&mut self, order: Vec<usize>) {
        assert_eq!(order.len(), self.marks.len());
        let anchor = self.anchor().unwrap_or(0);
        for (i, &id) in order.iter().enumerate() {
            self.rank[id] = i;
        }
        self.order = order;
        let selection = std::mem::take(&mut self.selection);
        self.rebuild(anchor);
        self.selection = selection;
        self.selection.anchor = None;
    }
    fn rebuild(&mut self, anchor: usize) {
        self.revision = self.revision.wrapping_add(1);
        self.selection.clear();
        self.empty_anchor = anchor;
        self.visible.clear();
        let bounds = self.bounds();
        self.visible.extend(
            self.order
                .iter()
                .copied()
                .filter(|id| bounds.contains(id) && self.filter.accepts(self.marks[*id])),
        );
        let at = self.rank.get(anchor).copied().unwrap_or_default();
        self.goto(self.visible.partition_point(|&id| self.rank[id] < at));
    }

    pub fn set_filter(&mut self, filter: Filter) {
        let anchor = self.anchor().unwrap_or(0);
        self.filter = filter;
        self.rebuild(anchor);
    }

    fn apply(&mut self, id: usize, mark: Mark) {
        self.picks -= usize::from(self.marks[id] == Mark::Pick);
        self.rejects -= usize::from(self.marks[id] == Mark::Reject);
        self.marks[id] = mark;
        self.picks += usize::from(mark == Mark::Pick);
        self.rejects += usize::from(mark == Mark::Reject);
    }

    pub fn toggle(&mut self, mark: Mark, advance: bool) -> bool {
        let Some(id) = self.id() else {
            return false;
        };
        let old = self.marks[id];
        let new_mark = if mark == old { Mark::None } else { mark };
        if new_mark == old {
            return false;
        }
        self.history.push(Edit {
            values: vec![(id, old)],
            filter: self.filter,
            folder: self.folder.clone(),
            focus: id,
        });
        self.apply(id, new_mark);
        if self.filter != Filter::All {
            self.rebuild(id);
        } else if advance {
            self.step(1);
        }
        true
    }

    pub fn mark_selection(&mut self, mark: Mark) -> bool {
        let Some(focus) = self.id() else {
            return false;
        };
        let next = if self.selection.ids.iter().all(|&id| self.marks[id] == mark) {
            Mark::None
        } else {
            mark
        };
        let values: Vec<_> = self
            .selection
            .ids
            .iter()
            .copied()
            .filter(|&id| self.marks[id] != next)
            .map(|id| (id, self.marks[id]))
            .collect();
        if values.is_empty() {
            return false;
        }
        for &(id, _) in &values {
            self.apply(id, next);
        }
        self.history.push(Edit {
            values,
            filter: self.filter,
            folder: self.folder.clone(),
            focus,
        });
        if self.filter != Filter::All {
            self.rebuild(focus);
        }
        true
    }

    pub fn undo(&mut self) -> bool {
        let Some(edit) = self.history.pop() else {
            return false;
        };
        if self.folder != edit.folder {
            self.restrict(edit.folder)
        }
        for (id, old) in edit.values {
            self.apply(id, old);
        }
        self.filter = edit.filter;
        self.rebuild(edit.focus);
        true
    }

    pub fn ids_marked(&self, mark: Mark) -> impl Iterator<Item = usize> + '_ {
        self.bounds().filter(move |&id| self.marks[id] == mark)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_never_changes_file_ids_folder_scopes_or_undo_targets() {
        let mut r = Review::new(vec![Mark::None; 6], 3);
        r.select_at(3, false, false);
        r.set_order(vec![4, 0, 3, 5, 2, 1]);
        assert_eq!(r.position(3), Some(2));
        assert_eq!(r.selection.ids.iter().copied().collect::<Vec<_>>(), [3]);
        r.set_folder(Some((1, 3..6)));
        assert_eq!(r.visible, [4, 3, 5]);
        r.set_filter(Filter::Unmarked);
        r.toggle(Mark::Pick, true);
        assert_eq!(r.id(), Some(5));
        r.undo();
        assert_eq!(r.id(), Some(3));
        r.set_folder(Some((0, 0..3)));
        assert_eq!(r.visible, [0, 2, 1]);
        assert_eq!(r.id(), Some(0));
    }

    #[test]
    fn unmarked_advances_in_scope_and_undo_restores_progress() {
        let mut r = Review::new(
            vec![Mark::None, Mark::Pick, Mark::None, Mark::None, Mark::Reject],
            2,
        );
        r.set_folder(Some((1, 1..4)));
        r.set_filter(Filter::Unmarked);
        assert_eq!(r.visible, [2, 3]);
        assert_eq!(r.processed(), 1);
        assert!(r.toggle(Mark::Reject, true));
        assert_eq!(r.id(), Some(3));
        r.select_all();
        assert!(r.mark_selection(Mark::Pick));
        assert!(r.is_empty());
        assert_eq!((r.unmarked(), r.processed()), (0, 3));
        assert!(r.undo());
        assert_eq!(r.visible, [3]);
        assert_eq!(r.unmarked(), 1);
        r.set_folder(None);
        assert_eq!(r.unmarked(), 2);
    }

    #[test]
    fn folder_filter_limits_batches_and_undo_restores_the_previous_scope() {
        let mut r = Review::new(vec![Mark::Reject, Mark::Pick, Mark::Reject, Mark::None], 1);
        r.select_all();
        r.set_folder(Some((1, 2..4)));
        assert!(r.selection.is_empty());
        assert_eq!(r.visible, vec![2, 3]);
        assert_eq!((r.id(), r.picks, r.rejects), (Some(2), 0, 1));
        assert_eq!(r.ids_marked(Mark::Reject).collect::<Vec<_>>(), [2]);
        r.select_all();
        assert!(r.mark_selection(Mark::Pick));
        r.set_filter(Filter::Rejects);
        assert!(r.is_empty());
        r.set_folder(None);
        assert_eq!((r.picks, r.rejects), (3, 1));
        assert!(r.undo());
        assert_eq!(
            (r.folder(), r.id(), r.picks, r.rejects),
            (Some(1), Some(2), 0, 1)
        );
        assert_eq!(r.marks[0], Mark::Reject);
        r.set_folder(Some((2, 4..4)));
        assert!(r.is_empty());
        assert_eq!(r.total(), 0);
    }
    #[test]
    fn range_toggle_and_grouped_undo() {
        let mut r = Review::new(vec![Mark::None; 9], 0);
        r.select_at(2, false, false);
        r.select_at(6, false, true);
        r.select_at(4, true, false);
        r.select_at(8, true, false);
        assert_eq!(r.selection.ids, BTreeSet::from([2, 3, 5, 6, 8]));
        assert!(r.mark_selection(Mark::Pick));
        assert_eq!(r.picks, 5);
        assert!(r.mark_selection(Mark::Reject));
        assert_eq!((r.picks, r.rejects), (0, 5));
        assert!(r.undo());
        assert_eq!((r.picks, r.rejects), (5, 0));
        assert_eq!(r.id(), Some(8));
        assert!(r.selection.is_empty());
        assert!(r.undo());
        assert_eq!((r.picks, r.rejects), (0, 0));
    }
    #[test]
    fn selecting_a_filtered_grid_never_changes_hidden_photos() {
        let mut r = Review::new(
            vec![
                Mark::Pick,
                Mark::Reject,
                Mark::None,
                Mark::Pick,
                Mark::None,
                Mark::Reject,
            ],
            0,
        );
        r.select_all();
        r.set_filter(Filter::Picks);
        assert!(r.selection.is_empty());
        r.select_all();
        assert_eq!(r.selection.ids, BTreeSet::from([0, 3]));
        assert!(r.mark_selection(Mark::None));
        assert!(r.is_empty() && r.selection.is_empty());
        assert_eq!(r.rejects, 2);
        assert!(r.undo());
        assert_eq!(r.visible, [0, 3]);
        assert_eq!(r.filter, Filter::Picks);
        r.select_at(1, false, true);
        assert!(r.mark_selection(Mark::Pick));
        assert_eq!(r.picks, 0);
    }
    #[test]
    fn empty_filter_does_not_lose_location() {
        let mut r = Review::new(vec![Mark::None; 40], 32);
        r.set_filter(Filter::Picks);
        assert_eq!(r.id(), None);
        assert_eq!(r.anchor(), Some(32));
        r.set_filter(Filter::All);
        assert_eq!(r.id(), Some(32));
    }

    #[test]
    fn stays_on_next_matching_frame_when_removing_a_pick() {
        let mut s = Review::new(vec![Mark::Pick, Mark::None, Mark::Pick, Mark::Pick], 2);
        s.set_filter(Filter::Picks);
        assert_eq!(s.id(), Some(2));
        assert!(s.toggle(Mark::Reject, true));
        assert_eq!(s.id(), Some(3));
        assert_eq!((s.picks, s.rejects), (2, 1));
        assert!(s.undo());
        assert_eq!(s.id(), Some(2));
        assert_eq!((s.picks, s.rejects), (3, 0));
    }

    #[test]
    fn empty_filter_and_cross_filter_undo() {
        let mut s = Review::new(vec![Mark::None; 4], 3);
        s.toggle(Mark::Reject, true);
        assert_eq!(s.pos, 3);
        s.set_filter(Filter::Rejects);
        s.toggle(Mark::Reject, false);
        assert!(s.is_empty());
        assert!(!s.step(1));
        assert!(!s.toggle(Mark::Pick, false));
        s.set_filter(Filter::Picks);
        assert!(s.undo());
        assert_eq!(s.filter, Filter::Rejects);
        assert_eq!(s.id(), Some(3));
        assert!(s.undo());
        assert_eq!(s.filter, Filter::All);
        assert_eq!(s.current_mark(), Mark::None);
        assert!(!s.undo());
    }
}
