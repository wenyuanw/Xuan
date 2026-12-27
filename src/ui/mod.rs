use crate::{
    decode::{Level, Source},
    geometry::*,
    icons::Icon,
    model::{Action, Hit, Modal, Model, Scope, Target, XmpScope, bytes, count},
    paint::{Align::*, *},
    review::{Filter, Mark},
    store::Theme,
};

mod assist;
mod chrome;
mod compare;
mod dialog;
mod facets;
mod gallery;
mod menus;
mod settings;
mod sheet;
mod toolbar;
mod viewer;

pub fn draw(c: &mut Canvas, m: &Model) -> windows::core::Result<Vec<Hit>> {
    c.prepare_view(
        if m.grid { None } else { m.image() },
        m.reference_image(),
        m.grid,
    );
    c.begin(if m.full { 0x000000 } else { STAGE }, m.light && !m.full);
    let mut u = Ui {
        c,
        m,
        l: m.layout(),
        hits: Vec::with_capacity(96),
    };
    u.render();
    u.c.end()?;
    Ok(u.hits)
}

pub fn hit_at(hits: &[Hit], p: Point) -> Action {
    hits.iter()
        .rev()
        .find(|hit| hit.rect.contains(p))
        .map_or(Action::None, |hit| hit.action)
}

struct Ui<'a> {
    c: &'a mut Canvas,
    m: &'a Model,
    l: Layout,
    hits: Vec<Hit>,
}

impl Ui<'_> {
    fn render(&mut self) {
        if !self.m.full {
            self.header();
        }
        if self.m.grid && !self.m.full && !self.m.catalog.photos.is_empty() {
            self.sidebar();
        }
        if self.m.loading && self.m.catalog.photos.is_empty() {
            self.empty(Icon::Folder, "正在打开文件夹", "", None);
        } else if self.m.catalog.photos.is_empty() {
            if self.m.catalog.folders.is_empty() {
                self.welcome();
            } else {
                self.empty(
                    Icon::Folder,
                    "文件夹里没有照片",
                    "支持 Sony、佳能、尼康等相机 RAW 和 JPEG",
                    Some(("打开其他文件夹", Action::Open)),
                );
            }
        } else if self.m.review.total() == 0 && self.m.review.folder().is_some() {
            self.empty(
                Icon::Folder,
                "此文件夹没有照片",
                "切换到所有文件夹查看其余照片",
                Some(("所有文件夹", Action::Folder(None))),
            );
        } else if self.m.review.is_empty() {
            let (icon, title, note) = match self.m.review.filter {
                _ if self.m.review.min_rating > 0 => (
                    Icon::Star,
                    "当前条件下没有照片",
                    "按 O 降低最低星级，或返回全部照片",
                ),
                Filter::Picks => (Icon::Flag, "还没有保留照片", "浏览时按 P 或空格标为保留"),
                Filter::Rejects => (
                    Icon::Reject,
                    "没有待删照片",
                    "浏览时按 X 标记，确认后才会移入回收站",
                ),
                Filter::Unmarked => (
                    Icon::Check,
                    "这组照片已全部标记",
                    "可以回看保留照片，或检查待删列表",
                ),
                Filter::All => (Icon::Search, "没有符合条件的照片", "试试其他筛选条件"),
            };
            self.empty(
                icon,
                title,
                note,
                Some((
                    "返回全部照片",
                    if self.m.review.view() != crate::analysis::View::All {
                        Action::View(crate::analysis::View::All)
                    } else {
                        Action::Filter(Filter::All)
                    },
                )),
            );
        } else if self.m.grid {
            self.grid();
        } else {
            if self.m.comparing() {
                self.comparison();
            }
            self.viewer();
            if self.m.comparing() && !self.m.full {
                self.c
                    .outline(self.l.stage.inset(0.5, 0.5), 0., alpha(JADE, 141), 1.);
            }
            if !self.m.full {
                if self.m.info {
                    self.info();
                }
                self.footer();
                if self.l.strip.h > 0. {
                    self.filmstrip();
                }
            }
        }
        if !self.m.full
            && !self.m.grid
            && !self.m.review.is_empty()
            && matches!(self.m.review.filter, Filter::Picks | Filter::Rejects)
        {
            self.batch_button();
        }
        if self.m.recent.open && !self.m.grid && !self.m.review.is_empty() {
            self.recent_strip();
        }
        if self.m.busy.is_some() || self.m.modal != Modal::None {
            if self.m.modal.popover() && self.m.busy.is_none() {
                // Allow direct switching between header popovers in one click.
                self.hits.retain(|h| {
                    matches!(
                        h.action,
                        Action::Sources | Action::PaceMenu | Action::PhotoMenu
                    ) || self.l.header.contains(h.rect.center())
                        && matches!(
                            h.action,
                            Action::Appearance
                                | Action::Settings
                                | Action::More
                                | Action::Arrange
                                | Action::Assist
                                | Action::Folders
                                | Action::Minimize
                                | Action::Maximize
                                | Action::Quit
                        )
                });
                self.hit(self.l.window, Action::Cancel);
                self.hits.rotate_right(1);
            } else {
                self.hits.clear();
            }
            self.dialog();
        } else {
            if let Some((message, _)) = &self.m.toast {
                self.toast(message);
            } else if self.m.loading && !self.m.catalog.photos.is_empty() {
                self.toast("正在打开文件夹…");
            }
            if self.m.tip_visible {
                self.tip();
            }
        }
    }

    fn hit(&mut self, r: Rect, a: Action) {
        if r.w > 0. && r.h > 0. {
            self.hits.push(Hit { rect: r, action: a });
        }
    }
    fn hot(&self, a: Action) -> bool {
        a != Action::None && self.m.hover == a && self.m.pressed == Action::None
    }
    fn button_bg(&mut self, r: Rect, a: Action, base: u32, over: u32, radius: f32) {
        self.hit(r, a);
        let bg = if self.m.pressed == a {
            0x41434b
        } else if self.hot(a) {
            over
        } else {
            base
        };
        if bg != 0 {
            self.c.rounded(r, radius, bg);
        }
    }
    fn tool(&mut self, r: Rect, a: Action, icon: Icon, size: f32, selected: bool) {
        self.button_bg(r, a, if selected { 0x393026 } else { 0 }, HOVER, 7.);
        self.c.icon(
            r,
            icon,
            size,
            if selected {
                ACCENT
            } else if self.hot(a) {
                INK
            } else {
                TEXT
            },
        );
    }
    fn button(&mut self, r: Rect, a: Action, label: &str, base: u32, fg: u32) {
        self.button_bg(
            r,
            a,
            base,
            if base == ACCENT {
                0xffcf96
            } else if base == DANGER {
                0xff9a93
            } else {
                HOVER
            },
            7.,
        );
        self.c.text(r, label, 13., true, fg, Center);
    }
    fn separator(&self, x: f32, y: f32, h: f32) {
        self.c.fill(rect(x.round(), y, h.min(1.), h), LINE);
    }

    fn batch_button(&mut self) {
        let select = self.m.review.filter == Filter::Picks;
        let action = if select {
            Action::Export(Target::Picks)
        } else {
            Action::Delete(Target::Rejects)
        };
        let r = rect(self.l.stage.x + 20., self.l.stage.y + 17., 113., 33.);
        self.button_bg(r, action, 0xed292a30, HOVER, 7.);
        self.c.outline(r, 7., 0x35ffffff, 1.);
        let c = if select { ACCENT } else { DANGER };
        self.c.icon(
            rect(r.x + 10., r.y, 20., r.h),
            if select { Icon::Export } else { Icon::Trash },
            17.,
            c,
        );
        self.c.text(
            rect(r.x + 37., r.y, 76., r.h),
            if select {
                "导出保留"
            } else {
                "清理待删"
            },
            13.,
            true,
            c,
            Left,
        );
    }

    fn welcome(&mut self) {
        let s = self.l.stage;
        let center = s.cy() - 14.;
        let x = s.cx();
        self.c.brand(pt(x, center - 105.), 64.);
        self.c.text(
            rect(x - 150., center - 62., 300., 52.),
            "Xuan",
            35.,
            true,
            INK,
            Center,
        );
        self.c.text(
            rect(x - 275., center + 2., 550., 28.),
            "拖入照片或多个文件夹，开始选片",
            14.,
            false,
            MUTED,
            Center,
        );
        let open = rect(x - 83., center + 56., 166., 42.);
        self.button_bg(open, Action::Open, INK, TEXT, 9.);
        self.c.icon(
            rect(open.x + 20., open.y, 22., open.h),
            Icon::Folder,
            18.,
            DARK,
        );
        self.c.text(
            rect(open.x + 52., open.y, 102., open.h),
            "打开文件夹",
            14.,
            true,
            DARK,
            Left,
        );
        self.c.text(
            rect(x - 100., center + 108., 200., 23.),
            "Ctrl + O",
            12.,
            false,
            MUTED,
            Center,
        );
    }

    fn empty(&mut self, icon: Icon, title: &str, note: &str, action: Option<(&str, Action)>) {
        let x = self.l.window.cx() + self.m.sidebar_width() * 0.5;
        let y = self.l.window.cy();
        self.c
            .rounded(rect(x - 32., y - 96., 64., 64.), 17., 0x292620);
        self.c
            .icon(rect(x - 32., y - 96., 64., 64.), icon, 32., ACCENT);
        self.c.text(
            rect(x - 260., y - 16., 520., 34.),
            title,
            20.,
            true,
            INK,
            Center,
        );
        self.c.text(
            rect(x - 300., y + 23., 600., 24.),
            note,
            13.5,
            false,
            MUTED,
            Center,
        );
        if let Some((label, a)) = action {
            self.button(rect(x - 73., y + 73., 146., 38.), a, label, ACCENT, DARK);
        }
    }
    fn toast(&mut self, message: &str) {
        let w = estimated(message, 13.).clamp(80., self.l.window.w - 110.) + 40.;
        let stage = self.l.stage;
        let r = rect(stage.cx() - w * 0.5, stage.b() - 66., w, 38.);
        self.c.rounded(r, 9., 0xf226272b);
        self.c.outline(r, 9., 0x30ffffff, 1.);
        self.c
            .text(r.inset(10., 0.), message, 13., false, INK, Center);
    }
    fn tip(&mut self) {
        let a = self.m.hover;
        let text = a.tip(self.m);
        if text.is_empty() {
            return;
        }
        // Header / canvas arrows and both scan buttons may share an action.
        let Some(hit) = self
            .hits
            .iter()
            .rev()
            .find(|h| h.action == a && h.rect.contains(self.m.pointer))
        else {
            return;
        };
        let r = hit.rect;
        let width = estimated(text, 12.) + 28.;
        let x = (r.cx() - width * 0.5).clamp(8., (self.l.window.w - width - 8.).max(8.));
        let y = if r.y < 80. { r.b() + 10. } else { r.y - 40. };
        let tip = rect(x, y, width, 30.);
        self.c.rounded(tip, 6., 0xfa34353b);
        self.c.outline(tip, 6., 0x30ffffff, 1.);
        self.c.text(tip, text, 12., false, INK, Center);
    }
}

fn estimated(text: &str, size: f32) -> f32 {
    text.chars()
        .map(|c| if c.is_ascii() { size * 0.59 } else { size })
        .sum()
}
