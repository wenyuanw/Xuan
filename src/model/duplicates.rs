//! Session-only decisions for exact copies. All IDs index the immutable album,
//! never a sorted or filtered position in the normal viewer.
use super::*;
use crate::duplicates::Report;
use std::{ops::Range, sync::atomic::AtomicUsize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Open,
    Setup,
    ToggleFolder(usize),
    Start,
    Pause,
    Back,
    Single,
    Bulk,
    Help,
    Theme,
    Preview,
    Zoom,
    Group(usize),
    Step(isize),
    Page(isize),
    Members(isize),
    Keep(usize),
    Skip,
    Apply,
    Reopen,
    Continue,
    Undo,
    Select(usize),
    SelectAll,
    Priority,
    Prefer(Option<usize>),
    Confirm,
    Marked,
}

#[derive(Default, Debug, Copy, Clone, PartialEq, Eq)]
pub enum Pane {
    #[default]
    Single,
    Bulk,
    Complete,
    Marked,
}

#[derive(Default, Debug, Copy, Clone, PartialEq, Eq)]
pub enum Overlay {
    #[default]
    None,
    Setup,
    Scanning,
    Verifying,
    Confirm,
    Priority,
    Help,
    Preview,
    Error,
}

#[derive(Default, Debug, Copy, Clone, PartialEq, Eq)]
pub enum Decision {
    #[default]
    Pending,
    Skipped,
    Applied,
}

pub struct Group {
    pub ids: Vec<usize>,
    pub keep: usize,
    pub protected: Vec<usize>,
    pub selected: bool,
    pub status: Decision,
    pub size: u64,
    pub paired: bool,
}

impl Group {
    pub fn extras(&self) -> usize {
        self.ids.len() - self.protected.len().max(1)
    }
    pub fn pending(&self) -> bool {
        self.status == Decision::Pending
    }
    pub fn targets(&self) -> impl Iterator<Item = usize> + '_ {
        self.ids
            .iter()
            .copied()
            .filter(|&id| id != self.keep && self.protected.binary_search(&id).is_err())
    }
    pub fn choose(&mut self, id: usize) {
        if self.pending() && self.protected.is_empty() && self.ids.contains(&id) {
            self.keep = id;
        }
    }
}

struct Change {
    // Each action operates on pending groups, or reopens exactly one group.
    groups: Vec<usize>,
    previous: Decision,
    edited: bool,
    current: usize,
    pane: Pane,
}

#[derive(Default)]
pub struct Totals {
    pub copies: usize,
    pub files: usize,
    pub size: u64,
}
impl Totals {
    pub fn add(&mut self, g: &Group, count: usize) {
        self.copies += count;
        self.files += count * (1 + usize::from(g.paired));
        self.size += g.size * count as u64;
    }
}

#[derive(Default)]
pub struct Duplicates {
    pub ready: bool,
    pub pane: Pane,
    pub overlay: Overlay,
    pub folders: Vec<bool>,
    scanned_folders: Vec<bool>,
    pub priority: Option<usize>,
    pub current: usize,
    pub groups: Vec<Group>,
    pub skipped: usize,
    pub page: usize,
    pub members: usize,
    pub dialog_page: usize,
    pub progress: Arc<AtomicUsize>,
    pub total: usize,
    pub paused: bool,
    pub zoomed: bool,
    pub error: &'static str,
    generation: u64,
    history: Vec<Change>,
}

pub fn page_range(index: usize, len: usize, slots: usize) -> Range<usize> {
    let first = index.min(len.saturating_sub(1)) / slots * slots;
    first..(first + slots).min(len)
}

impl Duplicates {
    pub fn enter(&mut self, album: &Catalog, review: &Review) {
        if !self.ready || self.generation != review.edit_generation {
            *self = Self {
                folders: vec![true; album.folders.len()],
                overlay: Overlay::Setup,
                ..Default::default()
            };
        } else {
            self.overlay = Overlay::None;
        }
    }

    pub fn candidates(&self, album: &Catalog, review: &Review) -> impl Iterator<Item = usize> {
        album
            .folders
            .iter()
            .zip(&self.folders)
            .filter(|(_, on)| **on)
            .flat_map(|(f, _)| f.range.clone())
            .filter(|&i| review.marks[i] != Mark::Reject)
    }

    pub fn cancel_overlay(&mut self) {
        if matches!(
            self.overlay,
            Overlay::Setup | Overlay::Scanning | Overlay::Error
        ) {
            self.folders.clone_from(&self.scanned_folders);
        }
        self.overlay = Overlay::None;
        self.paused = false;
        self.zoomed = false;
    }

    pub fn install(&mut self, album: &Catalog, review: &Review, report: Report) {
        let groups = report
            .groups
            .into_iter()
            .map(|mut ids| {
                ids.sort_unstable();
                let protected: Vec<_> = ids
                    .iter()
                    .copied()
                    .filter(|&id| review.marks[id] == Mark::Pick || review.ratings[id] > 0)
                    .collect();
                let keep = protected.first().copied().unwrap_or(ids[0]);
                let photo = &album.photos[keep];
                Group {
                    ids,
                    keep,
                    protected,
                    status: Decision::Pending,
                    selected: false,
                    size: photo.files().map(|f| f.len).sum(),
                    paired: photo.jpeg.is_some(),
                }
            })
            .collect();
        *self = Self {
            ready: true,
            groups,
            skipped: report.skipped,
            generation: review.edit_generation,
            scanned_folders: self.folders.clone(),
            folders: std::mem::take(&mut self.folders),
            ..Default::default()
        };
    }

    pub fn group(&self) -> Option<&Group> {
        self.groups.get(self.current)
    }
    pub fn totals(&self, filter: impl Fn(&Group) -> bool) -> Totals {
        let mut totals = Totals::default();
        for g in self.groups.iter().filter(|g| filter(g)) {
            totals.add(g, g.extras());
        }
        totals
    }
    pub fn marked(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.groups
            .iter()
            .enumerate()
            .filter(|(_, g)| g.status == Decision::Applied)
            .flat_map(|(index, g)| g.targets().map(move |id| (index, id)))
    }
    pub fn goto(&mut self, i: usize) {
        if self.groups.get(i).is_some() {
            self.current = i;
            self.members = 0;
            self.pane = Pane::Single;
        }
    }
    pub fn advance(&mut self) {
        let n = self.groups.len();
        if let Some(i) = (1..=n)
            .map(|step| (self.current + step) % n)
            .find(|&i| self.groups[i].pending())
        {
            if self.pane != Pane::Bulk {
                self.goto(i)
            }
        } else {
            self.pane = Pane::Complete;
        }
    }
    pub fn prefer(&mut self, album: &Catalog, folder: Option<usize>) {
        self.priority = folder;
        for g in &mut self.groups {
            let id = folder
                .and_then(|f| {
                    g.ids
                        .iter()
                        .copied()
                        .find(|&id| album.folder_index(id) == Some(f))
                })
                .unwrap_or(g.ids[0]);
            g.choose(id);
        }
    }
    pub fn plan(&self, batch: bool) -> Vec<(usize, usize)> {
        self.groups
            .iter()
            .enumerate()
            .filter(|(i, g)| {
                g.pending()
                    && if batch {
                        g.selected
                    } else {
                        *i == self.current
                    }
            })
            .flat_map(|(_, g)| g.targets().map(|id| (g.keep, id)))
            .collect()
    }
    pub fn can_undo(&self) -> bool {
        !self.history.is_empty()
    }
    fn record(&mut self, groups: Vec<usize>, edited: bool, review: &Review, next: Decision) {
        self.generation = review.edit_generation;
        let previous = self.groups[groups[0]].status;
        for &i in &groups {
            self.groups[i].status = next;
            self.groups[i].selected = false;
        }
        self.history.push(Change {
            groups,
            previous,
            edited,
            current: self.current,
            pane: self.pane,
        });
    }
    pub fn commit(
        &mut self,
        review: &mut Review,
        verified: &[(usize, usize)],
        batch: bool,
    ) -> bool {
        if self.generation != review.edit_generation
            || verified.is_empty()
            || verified != self.plan(batch)
        {
            return false;
        }
        let indices: Vec<_> = self
            .groups
            .iter()
            .enumerate()
            .filter(|(i, g)| {
                g.pending()
                    && g.extras() > 0
                    && if batch {
                        g.selected
                    } else {
                        *i == self.current
                    }
            })
            .map(|(i, _)| i)
            .collect();
        let ids = verified.iter().map(|&(_, id)| id).collect::<Vec<_>>();
        if !review.edit_copies(&ids, true) {
            return false;
        }
        self.record(indices, true, review, Decision::Applied);
        self.advance();
        true
    }
    pub fn skip(&mut self, review: &Review) {
        if self.group().is_some_and(Group::pending) {
            self.record(vec![self.current], false, review, Decision::Skipped);
            self.advance();
        }
    }
    pub fn reopen(&mut self, review: &mut Review) {
        let Some(g) = self.group() else { return };
        if g.pending() || review.edit_generation != self.generation {
            return;
        }
        let edited = g.status == Decision::Applied;
        if edited && !review.edit_copies(&g.targets().collect::<Vec<_>>(), false) {
            return;
        }
        self.record(vec![self.current], edited, review, Decision::Pending);
    }
    pub fn undo(&mut self, review: &mut Review) {
        if self.generation != review.edit_generation {
            return;
        }
        let Some(change) = self.history.pop() else {
            return;
        };
        if change.edited && !review.undo() {
            return;
        }
        self.generation = review.edit_generation;
        self.goto(change.current);
        self.pane = change.pane;
        for i in change.groups {
            self.groups[i].status = change.previous
        }
    }
}

impl Model {
    pub fn duplicate_sidebar(&self) -> f32 {
        (self.size.x * 0.38).clamp(332., 480.)
    }
    pub fn duplicate_slots(&self) -> usize {
        ((self.size.y - 250.) / 59.).floor().max(1.) as usize
    }
    pub fn duplicate_strip(&self) -> Range<usize> {
        let n = self.duplicates.groups.len();
        let slots = (((self.size.x - 24.) / 110.).floor() as usize)
            .max(1)
            .min(n);
        let start = self
            .duplicates
            .current
            .saturating_sub(slots / 2)
            .min(n - slots);
        start..start + slots
    }
    pub(super) fn request_duplicates(&mut self) {
        let d = &self.duplicates;
        let mut plan = Vec::new();
        let mut add = |id, level| {
            let key = self.key(id, level);
            plan.push(Work {
                key,
                photo: Arc::clone(&self.catalog.photos[id]),
                screen: None,
            });
            key
        };
        let mut current = None;
        match d.pane {
            Pane::Single | Pane::Complete => {
                if let Some(g) = d.group() {
                    current = Some(add(g.keep, Level::Fast));
                    if d.overlay == Overlay::Preview {
                        add(g.keep, Level::Fit);
                    }
                }
                for i in self.duplicate_strip() {
                    add(d.groups[i].keep, Level::Strip);
                }
            }
            Pane::Bulk => {
                for i in page_range(d.page, d.groups.len(), self.duplicate_slots()) {
                    add(d.groups[i].keep, Level::Strip);
                }
            }
            Pane::Marked => {
                let slots = self.duplicate_slots();
                for (_, id) in d.marked().skip(d.page / slots * slots).take(slots) {
                    add(id, Level::Strip);
                }
            }
        }
        self.loader.pin_reference(None);
        self.loader.pin_next(None);
        self.loader.set_view(current, false, None);
        self.loader.request(plan, Vec::new(), Vec::new(), false);
    }
}
