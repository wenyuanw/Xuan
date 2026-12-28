//! Selection and navigation are independent of rendering and IO. A position
//! indexes the filtered list; photo IDs always index the immutable catalog.
use crate::analysis::View;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, ops::Range, sync::Arc};

#[derive(Clone, Debug, Default)]
struct Scope {
    view: View,
    // Keep the analysis result and EXIF mask independent. Neither includes
    // live decisions, so changing a rating never leaves a stale intersection.
    mask: Option<Arc<[bool]>>,
    parameters: Option<Arc<[bool]>>,
    query: Option<Arc<crate::facets::Query>>,
    count: usize,
}
impl Scope {
    fn includes(&self, id: usize) -> bool {
        self.mask.as_ref().is_none_or(|m| m[id]) && self.parameters.as_ref().is_none_or(|m| m[id])
    }

    fn drop_analysis(&mut self) {
        self.mask = None;
        self.view = if self.query.is_some() {
            View::Exif
        } else {
            View::All
        };
    }
}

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
    fn accepts_rating(self, mark: Mark, stars: u8, min: u8) -> bool {
        self.accepts(mark) && stars >= min && (self != Self::Unmarked || stars == 0)
    }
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
    values: Vec<(usize, Mark, u8)>,
    scope: Scope,
    min_rating: u8,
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
    pub ratings: Vec<u8>,
    pub min_rating: u8,
    rated_only: usize,
    pub filter: Filter,
    scope: Scope,
    pub visible: Vec<usize>,
    order: Vec<usize>,
    rank: Vec<usize>,
    pub pos: usize,
    pub picks: usize,
    pub rejects: usize,
    empty_anchor: usize,
    folder: Option<(usize, Range<usize>)>,
    pub(crate) revision: u64,
    pub(crate) edit_generation: u64,
    history: Vec<Edit>,
    pub selection: Selection,
}

impl Review {
    pub fn new(marks: Vec<Mark>, start: usize) -> Self {
        Self {
            ratings: vec![0; marks.len()],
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

    pub fn restore_ratings(&mut self, ratings: Vec<u8>) {
        assert_eq!(ratings.len(), self.marks.len());
        self.ratings = ratings;
        self.restrict(self.folder.clone());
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
    pub fn bounds(&self) -> Range<usize> {
        self.folder
            .as_ref()
            .map_or(0..self.marks.len(), |(_, bounds)| bounds.clone())
    }
    pub fn total(&self) -> usize {
        if self.scope.view == View::All {
            self.bounds().len()
        } else {
            self.scope.count
        }
    }
    pub fn processed(&self) -> usize {
        self.picks + self.rejects + self.rated_only
    }
    pub fn unmarked(&self) -> usize {
        self.total().saturating_sub(self.processed())
    }
    fn restrict(&mut self, folder: Option<(usize, Range<usize>)>) {
        self.folder = folder;
        self.rated_only = 0;
        self.picks = 0;
        self.rejects = 0;
        self.scope.count = 0;
        for i in self.bounds() {
            if !self.scope.includes(i) {
                continue;
            }
            self.scope.count += 1;
            match self.marks[i] {
                Mark::None => self.rated_only += usize::from(self.ratings[i] > 0),
                Mark::Pick => self.picks += 1,
                Mark::Reject => self.rejects += 1,
            }
        }
    }
    pub fn view(&self) -> View {
        self.scope.view
    }
    /// Retain a cheap immutable mask inside each undo record. Only visible
    /// group covers are ever selected, never the hidden frames underneath.
    pub fn set_view(&mut self, view: View, mask: Vec<bool>, focus: Option<usize>) {
        let anchor = focus.or_else(|| self.anchor()).unwrap_or(0);
        self.scope = if view == View::All {
            Scope::default()
        } else {
            assert_eq!(mask.len(), self.marks.len());
            Scope {
                view,
                mask: Some(mask.into()),
                ..Scope::default()
            }
        };
        self.filter = Filter::All;
        self.min_rating = 0;
        self.restrict(self.folder.clone());
        self.rebuild(anchor);
    }
    pub fn clear_result(&mut self) {
        let anchor = self.anchor().unwrap_or(0);
        self.scope.drop_analysis();
        self.restrict(self.folder.clone());
        self.rebuild(anchor);
    }
    pub fn clear_groups(&mut self) {
        if self.scope.mask.is_some() {
            self.clear_result();
        }
        for e in &mut self.history {
            e.scope.drop_analysis();
        }
    }
    pub fn criteria(&self) -> Option<&crate::facets::Query> {
        self.scope.query.as_deref()
    }
    pub fn set_criteria(&mut self, query: crate::facets::Query, mask: Vec<bool>) {
        let anchor = self.anchor().unwrap_or(0);
        if query.is_empty() {
            self.scope.parameters = None;
            self.scope.query = None;
        } else {
            assert_eq!(mask.len(), self.marks.len());
            self.scope.parameters = Some(mask.into());
            self.scope.query = Some(Arc::new(query));
        }
        if self.scope.mask.is_none() {
            self.scope.view = if self.scope.query.is_some() {
                View::Exif
            } else {
                View::All
            };
        }
        self.restrict(self.folder.clone());
        self.rebuild(anchor);
    }
    pub(crate) fn parameter_candidate(&self, id: usize) -> bool {
        self.scope.mask.as_ref().is_none_or(|m| m[id])
            && self
                .filter
                .accepts_rating(self.marks[id], self.ratings[id], self.min_rating)
    }
    pub fn set_folder(&mut self, folder: Option<(usize, Range<usize>)>) {
        let old = self.anchor().unwrap_or(0);
        let folder =
            folder.filter(|(_, range)| range.start <= range.end && range.end <= self.marks.len());
        self.min_rating = 0;
        self.scope = Scope::default();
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
        self.visible.extend(self.order.iter().copied().filter(|id| {
            bounds.contains(id)
                && self.scope.includes(*id)
                && self
                    .filter
                    .accepts_rating(self.marks[*id], self.ratings[*id], self.min_rating)
        }));
        let at = self.rank.get(anchor).copied().unwrap_or_default();
        self.goto(self.visible.partition_point(|&id| self.rank[id] < at));
    }

    pub fn set_filter(&mut self, filter: Filter) {
        let anchor = self.anchor().unwrap_or(0);
        self.filter = filter;
        self.rebuild(anchor);
    }

    fn apply(&mut self, id: usize, mark: Mark, stars: u8) {
        // Explicit cross-folder edits and their undo can touch photos outside
        // the active view. Its counters only describe that view.
        if !self.bounds().contains(&id) || !self.scope.includes(id) {
            self.marks[id] = mark;
            self.ratings[id] = stars;
            return;
        }
        self.rated_only -= usize::from(self.marks[id] == Mark::None && self.ratings[id] > 0);
        self.ratings[id] = stars;
        self.rated_only += usize::from(mark == Mark::None && stars > 0);
        self.picks -= usize::from(self.marks[id] == Mark::Pick);
        self.rejects -= usize::from(self.marks[id] == Mark::Reject);
        self.marks[id] = mark;
        self.picks += usize::from(mark == Mark::Pick);
        self.rejects += usize::from(mark == Mark::Reject);
    }

    /// Apply one explicit action to a set of catalog IDs. A batch is always
    /// undone together, including both decisions and star ratings from XMP.
    pub fn edit(&mut self, changes: impl IntoIterator<Item = (usize, Mark, u8)>) -> usize {
        self.edit_ids(changes, false)
    }

    /// Only the duplicate review has an explicit folder scope of its own.
    pub(crate) fn edit_copies(&mut self, ids: &[usize], reject: bool) -> bool {
        let (before, after) = if reject {
            (Mark::None, Mark::Reject)
        } else {
            (Mark::Reject, Mark::None)
        };
        if ids.is_empty()
            || ids
                .iter()
                .any(|&id| self.marks.get(id) != Some(&before) || self.ratings[id] != 0)
        {
            return false;
        }
        self.edit_ids(ids.iter().map(|&id| (id, after, 0)), true) > 0
    }

    fn edit_ids(
        &mut self,
        changes: impl IntoIterator<Item = (usize, Mark, u8)>,
        across: bool,
    ) -> usize {
        let focus = self.anchor().unwrap_or_default();
        let mut values = Vec::new();
        let bounds = self.bounds();
        for (id, mark, stars) in changes {
            if !across && (!bounds.contains(&id) || !self.scope.includes(id))
                || stars > 5
                || (self.marks[id], self.ratings[id]) == (mark, stars)
            {
                continue;
            }
            values.push((id, self.marks[id], self.ratings[id]));
            self.apply(id, mark, stars);
        }
        let count = values.len();
        if count > 0 {
            self.edit_generation = self.edit_generation.wrapping_add(1);
            self.history.push(Edit {
                values,
                filter: self.filter,
                min_rating: self.min_rating,
                scope: self.scope.clone(),
                folder: self.folder.clone(),
                focus,
            });
            if self.filter != Filter::All || self.min_rating > 0 {
                self.rebuild(focus);
            }
        }
        count
    }

    /// K is an explicit decision, never part of running the analysis.
    /// Only consider the expanded group. Protect prior picks and ratings on
    /// other frames and make the entire decision one undoable edit.
    pub fn keep_member(&mut self, chosen: usize) -> Option<usize> {
        if !self.view().inside_group()
            || self.filter != Filter::All
            || self.min_rating != 0
            || self.scope.query.is_some()
            || self.visible.len() < 2
            || !self.visible.contains(&chosen)
            || self.selection.len() > 1
            || (!self.selection.is_empty() && !self.selection.ids.contains(&chosen))
        {
            return None;
        }
        let mut changes = vec![(chosen, Mark::Pick, self.ratings[chosen])];
        for &id in &self.visible {
            if id != chosen && self.marks[id] == Mark::None && self.ratings[id] == 0 {
                changes.push((id, Mark::Reject, 0));
            }
        }
        let rejected = changes.len() - 1;
        if self.edit(changes) != 0 {
            self.selection.clear();
        }
        Some(rejected)
    }

    pub fn rate(&mut self, stars: u8, batch: bool) -> bool {
        let changes: Vec<_> = if batch && !self.selection.is_empty() {
            self.selection
                .ids
                .iter()
                .map(|&i| (i, self.marks[i], stars))
                .collect()
        } else if let Some(i) = self.id() {
            vec![(i, self.marks[i], stars)]
        } else {
            vec![]
        };
        self.edit(changes) > 0
    }

    pub fn rating(&self) -> u8 {
        self.id().map_or(0, |i| self.ratings[i])
    }
    pub fn set_min_rating(&mut self, stars: u8) {
        if self.filter == Filter::Unmarked && stars > 0 {
            self.filter = Filter::All;
        }
        self.min_rating = stars.min(5);
        self.set_filter(self.filter);
    }

    pub fn toggle(&mut self, mark: Mark, advance: bool) -> bool {
        let Some(id) = self.id() else {
            return false;
        };
        let new_mark = if mark == self.marks[id] {
            Mark::None
        } else {
            mark
        };
        if self.edit([(id, new_mark, self.ratings[id])]) == 0 {
            return false;
        }
        if advance && self.id() == Some(id) {
            self.step(1);
        }
        true
    }

    pub fn mark_selection(&mut self, mark: Mark) -> bool {
        let next = if self.selection.ids.iter().all(|&id| self.marks[id] == mark) {
            Mark::None
        } else {
            mark
        };
        let changes: Vec<_> = self
            .selection
            .ids
            .iter()
            .map(|&i| (i, next, self.ratings[i]))
            .collect();
        self.edit(changes) > 0
    }

    pub fn undo(&mut self) -> bool {
        let Some(edit) = self.history.pop() else {
            return false;
        };
        self.edit_generation = self.edit_generation.wrapping_add(1);
        self.scope = edit.scope;
        self.restrict(edit.folder);
        for (id, old, stars) in edit.values.into_iter().rev() {
            self.apply(id, old, stars);
        }
        self.min_rating = edit.min_rating;
        self.filter = edit.filter;
        self.rebuild(edit.focus);
        true
    }

    pub fn ids_marked(&self, mark: Mark) -> impl Iterator<Item = usize> + '_ {
        self.visible
            .iter()
            .copied()
            .filter(move |&id| self.marks[id] == mark)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choosing_one_member_is_explicit_scoped_protected_and_reversible() {
        let mut r = Review::new(
            vec![
                Mark::None,
                Mark::Reject,
                Mark::None,
                Mark::Pick,
                Mark::None,
                Mark::None,
                Mark::None,
            ],
            1,
        );
        r.restore_ratings(vec![0, 5, 0, 0, 4, 0, 0]);
        let before = r.marks.clone();
        assert_eq!(r.keep_member(1), None);
        r.set_folder(Some((0, 0..6)));
        r.set_view(
            View::Burst(0),
            vec![false, true, true, true, true, true, true],
            Some(1),
        );
        r.select_all();
        assert_eq!(r.keep_member(1), None);
        r.selection.clear();
        assert_eq!(r.keep_member(0), None);
        r.set_min_rating(4);
        assert_eq!(r.keep_member(1), None);
        r.set_min_rating(0);
        assert_eq!(r.keep_member(1), Some(2));
        assert_eq!(
            r.marks,
            [
                Mark::None,
                Mark::Pick,
                Mark::Reject,
                Mark::Pick,
                Mark::None,
                Mark::Reject,
                Mark::None
            ]
        );
        assert_eq!(r.ratings, [0, 5, 0, 0, 4, 0, 0]);
        assert_eq!((r.picks, r.rejects, r.unmarked()), (2, 2, 0));
        r.clear_groups();
        assert!(r.undo());
        assert_eq!(r.view(), View::All);
        assert_eq!(r.marks, before);
        assert!(!r.undo());
    }

    #[test]
    fn group_scope_does_not_act_on_hidden_members_even_on_undo() {
        let mut r = Review::new(vec![Mark::Reject; 5], 2);
        r.set_view(View::Bursts, vec![false, true, false, true, false], Some(3));
        assert_eq!(r.id(), Some(3));
        assert_eq!(r.total(), 2);
        assert_eq!(r.rejects, 2);
        assert_eq!(r.ids_marked(Mark::Reject).collect::<Vec<_>>(), [1, 3]);
        r.select_all();
        r.rate(5, true);
        assert_eq!(r.ratings, [0, 5, 0, 5, 0]);
        assert_eq!(r.edit([(2, Mark::None, 4)]), 0);
        r.set_folder(Some((1, 3..5)));
        r.undo();
        assert_eq!(r.view(), View::Bursts);
        assert_eq!(r.visible, [1, 3]);
        r.clear_groups();
        assert_eq!(r.total(), 5);
        assert_eq!(r.ratings, [0; 5]);
    }
    #[test]
    fn batch_stars_and_decisions_are_independent_reversible_and_filterable() {
        let mut r = Review::new(vec![Mark::Pick, Mark::None, Mark::Reject, Mark::None], 0);
        r.select_at(0, false, false);
        r.select_at(1, true, false);
        assert!(r.rate(4, true));
        assert_eq!(r.ratings, [4, 4, 0, 0]);
        assert_eq!(r.processed(), 3);
        r.set_min_rating(4);
        assert_eq!(r.visible, [0, 1]);
        r.set_filter(Filter::Picks);
        assert_eq!(r.visible, [0]);
        r.rate(2, false);
        assert!(r.is_empty());
        assert_eq!(r.marks[0], Mark::Pick);
        assert!(r.undo());
        assert_eq!(r.visible, [0]);
        assert!(r.undo());
        assert_eq!(r.ratings, [0; 4]);
        assert_eq!(r.unmarked(), 2);
        assert_eq!(r.min_rating, 0);
        assert!(!r.rate(6, false));
        r.edit([(0, Mark::Reject, 3), (1, Mark::None, 4), (1, Mark::Pick, 5)]);
        assert_eq!(r.ratings, [3, 5, 0, 0]);
        assert!(r.undo());
        assert_eq!(r.ratings, [0; 4]);
        assert_eq!(r.marks, [Mark::Pick, Mark::None, Mark::Reject, Mark::None]);
    }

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
