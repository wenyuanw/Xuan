use super::*;
use std::sync::{Arc, mpsc::TryRecvError};
use xuan::{
    duplicates::{self, Report},
    model::duplicates::{Command as C, Overlay, Pane},
    task::Task,
};

pub(super) type Job = Task<std::io::Result<Output>>;
pub(super) enum Output {
    Scanned(Report),
    Verified(Vec<(usize, usize)>, bool),
}

impl App {
    fn run_duplicates(&mut self, scan: bool) {
        let album = Arc::clone(&self.m.catalog);
        let d = &mut self.m.duplicates;
        let batch = d.pane == Pane::Bulk;
        let mut ids = Vec::new();
        let mut plan = Vec::new();
        if scan {
            ids = d.candidates(&album, &self.m.review).collect();
        } else {
            plan = d.plan(batch);
        }
        d.total = ids.len() + plan.len();
        if d.total == 0 || self.duplicates.is_some() {
            return;
        }
        d.progress = Default::default();
        d.paused = false;
        let counter = d.progress.clone();
        let job = Task::spawn("exact-copies", move |gate| {
            if scan {
                duplicates::scan(&album, &ids, gate, &counter).map(Output::Scanned)
            } else {
                duplicates::verify(&album, &plan, gate, &counter)?;
                Ok(Output::Verified(plan, batch))
            }
        });
        match job {
            Ok(job) => {
                d.overlay = if scan {
                    Overlay::Scanning
                } else {
                    Overlay::Verifying
                };
                self.duplicates = Some(job);
                self.timer(DUPLICATES, 80);
            }
            Err(_) => {
                d.overlay = Overlay::Error;
                d.error = "无法启动检测任务，请重试。";
            }
        }
    }

    pub(super) fn poll_duplicates(&mut self) {
        let Some(job) = &self.duplicates else { return };
        if self.m.modal != Modal::Duplicates {
            self.duplicates = None;
            return;
        }
        // The worker might have sent the scan result just before a pause.
        if self.m.duplicates.paused {
            return;
        }
        let outcome = match job.poll() {
            Err(TryRecvError::Empty) => {
                self.timer(DUPLICATES, 110);
                self.invalidate();
                return;
            }
            other => other,
        };
        self.duplicates = None;
        let d = &mut self.m.duplicates;
        let mut edited = false;
        match outcome {
            Ok(Ok(Output::Scanned(report))) => d.install(&self.m.catalog, &self.m.review, report),
            Ok(Ok(Output::Verified(plan, batch))) if d.commit(&mut self.m.review, &plan, batch) => {
                d.overlay = Overlay::None;
                edited = true;
            }
            _ => {
                d.overlay = Overlay::Error;
                d.error = "文件已变化或无法读取。本次未标记，请返回相册按 F5 刷新。";
            }
        }
        self.m.pressed = Action::None;
        self.m.hover = Action::None;
        self.m.tip_visible = false;
        self.m.menu_focus = None;
        self.hits.clear();
        if edited {
            self.mark_dirty()
        }
        self.m.request(false);
        self.invalidate();
    }

    fn duplicate_back(&mut self) {
        self.duplicates = None;
        self.cancel_timer(DUPLICATES);
        let d = &mut self.m.duplicates;
        if d.overlay != Overlay::None && d.ready {
            d.cancel_overlay();
        } else if d.overlay == Overlay::Error {
            d.overlay = Overlay::Setup;
        } else if d.pane == Pane::Marked {
            d.pane = Pane::Single;
        } else {
            self.m.modal = Modal::None;
            self.m.changed();
            self.changed();
        }
    }

    pub(super) fn duplicate_action(&mut self, action: Action) -> Effect {
        let cmd = match action {
            Action::Minimize => return Effect::Minimize,
            Action::Maximize => return Effect::Maximize,
            Action::Quit => return self.close(),
            Action::Cancel => C::Back,
            Action::Duplicates(c) => c,
            _ => return Effect::None,
        };
        let slots = self.m.duplicate_slots();
        let d = &mut self.m.duplicates;
        let overlay = d.overlay;
        let pane = d.pane;
        let page = |at: usize, n: usize, slots: usize, by: isize| {
            let last = n.saturating_sub(1) / slots;
            (at / slots).saturating_add_signed(by).min(last) * slots
        };
        match (overlay, cmd) {
            (_, C::Back) => self.duplicate_back(),
            (Overlay::Setup, C::ToggleFolder(i)) => {
                if let Some(value) = d.folders.get_mut(i) {
                    *value = !*value
                }
            }
            (Overlay::Setup, C::Start) => self.run_duplicates(true),
            (Overlay::Scanning, C::Pause) => {
                if let Some(job) = &self.duplicates {
                    d.paused = !d.paused;
                    job.pause(d.paused);
                    if !d.paused {
                        self.timer(DUPLICATES, 80);
                    }
                }
            }
            (Overlay::Confirm, C::Apply) => self.run_duplicates(false),
            (Overlay::Priority, C::Prefer(folder)) => {
                d.prefer(&self.m.catalog, folder);
                d.overlay = Overlay::None;
            }
            (Overlay::Preview, C::Zoom) => d.zoomed = !d.zoomed,
            (Overlay::Setup | Overlay::Priority | Overlay::Confirm, C::Page(by)) => {
                d.dialog_page = page(d.dialog_page, d.folders.len(), 5, by);
            }
            (Overlay::None, C::Setup | C::Help | C::Priority | C::Confirm | C::Preview) => {
                d.dialog_page = 0;
                d.zoomed = false;
                d.overlay = match cmd {
                    C::Setup => Overlay::Setup,
                    C::Help => Overlay::Help,
                    C::Priority => Overlay::Priority,
                    C::Confirm if !d.plan(true).is_empty() => Overlay::Confirm,
                    C::Preview if d.group().is_some() => Overlay::Preview,
                    _ => Overlay::None,
                };
            }
            (Overlay::None, C::Theme) => self.set_theme(if self.m.light {
                Theme::Dark
            } else {
                Theme::Light
            }),
            (Overlay::None, C::Bulk) => {
                d.pane = Pane::Bulk;
                d.page = d.current
            }
            (Overlay::None, C::Single) => d.pane = Pane::Single,
            (Overlay::None, C::Group(i)) => d.goto(i),
            (Overlay::None, C::Marked) if d.marked().next().is_some() => {
                d.pane = Pane::Marked;
                d.page = 0
            }
            (Overlay::None, C::Step(by)) if pane == Pane::Single => {
                d.goto(d.current.saturating_add_signed(by));
            }
            (Overlay::None, C::Members(by)) => {
                if let Some(g) = d.group() {
                    d.members = page(d.members, g.ids.len(), 3, by)
                }
            }
            (Overlay::None, C::Page(by)) => {
                let count = if pane == Pane::Marked {
                    d.marked().count()
                } else {
                    d.groups.len()
                };
                d.page = page(d.page, count, slots, by);
            }
            (Overlay::None, C::Keep(id)) if pane == Pane::Single => {
                if let Some(g) = d.groups.get_mut(d.current) {
                    g.choose(id)
                }
            }
            (Overlay::None, C::Skip) => d.skip(&self.m.review),
            (Overlay::None, C::Continue) => d.advance(),
            (Overlay::None, C::Apply) if pane == Pane::Single => self.run_duplicates(false),
            (Overlay::None, C::Undo | C::Reopen) => {
                if cmd == C::Undo {
                    d.undo(&mut self.m.review)
                } else {
                    d.reopen(&mut self.m.review)
                }
                self.mark_dirty();
            }
            (Overlay::None, C::Select(i)) if pane == Pane::Bulk => {
                if let Some(g) = d.groups.get_mut(i)
                    && g.pending()
                    && g.extras() > 0
                {
                    g.selected = !g.selected
                }
            }
            (Overlay::None, C::SelectAll) if pane == Pane::Bulk => {
                let on = d
                    .groups
                    .iter()
                    .any(|g| g.pending() && g.extras() > 0 && !g.selected);
                for g in &mut d.groups {
                    g.selected = on && g.pending() && g.extras() > 0
                }
            }
            _ => return Effect::None,
        }
        self.hits.clear();
        self.m.hover = Action::None;
        self.m.tip_visible = false;
        self.m.menu_focus = None;
        if self.m.modal == Modal::Duplicates {
            self.m.request(false)
        }
        self.invalidate();
        Effect::None
    }

    pub(super) fn duplicate_key(&mut self, key: VIRTUAL_KEY, ctrl: bool) -> Effect {
        let d = &self.m.duplicates;
        let action = match (d.overlay, key) {
            (_, VK_ESCAPE) => C::Back,
            (Overlay::Setup, VK_RETURN) => C::Start,
            (Overlay::Scanning, VK_SPACE) => C::Pause,
            (Overlay::Preview, VK_Z) => C::Back,
            (Overlay::None, VK_Z) if ctrl => C::Undo,
            (Overlay::None, VK_Z) if d.pane == Pane::Single => C::Preview,
            (Overlay::None, VK_L) => C::Theme,
            (Overlay::None, VK_A) if ctrl => C::SelectAll,
            (Overlay::None, VK_LEFT | VK_RIGHT) if d.pane == Pane::Single => {
                C::Step(if key == VK_LEFT { -1 } else { 1 })
            }
            (_, VK_PRIOR | VK_NEXT) => C::Page(if key == VK_PRIOR { -1 } else { 1 }),
            _ => return Effect::None,
        };
        self.duplicate_action(Action::Duplicates(action))
    }
    pub(super) fn duplicate_wheel(&mut self, p: Point, delta: f32) {
        let d = &self.m.duplicates;
        let step = if delta > 0. { -1 } else { 1 };
        let cmd = if d.overlay == Overlay::None && d.pane == Pane::Single {
            if p.x > self.m.size.x - self.m.duplicate_sidebar()
                && p.y < self.m.size.y - 148.
                && d.group().is_some_and(|g| g.ids.len() > 3)
            {
                C::Members(step)
            } else {
                C::Step(step)
            }
        } else {
            C::Page(step)
        };
        self.duplicate_action(Action::Duplicates(cmd));
    }
}
