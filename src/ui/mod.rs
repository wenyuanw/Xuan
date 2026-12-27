use crate::{
    decode::{Level, Source},
    geometry::*,
    icons::Icon,
    model::{Action, Hit, Modal, Model, Scope, Target, bytes, count},
    paint::{Align::*, *},
    review::{Filter, Mark},
    store::Theme,
};

mod dialog;
mod gallery;
mod menus;
mod viewer;

pub fn draw(c: &mut Canvas, m: &Model) -> windows::core::Result<Vec<Hit>> {
    c.prepare_view(if m.grid { None } else { m.image() }, m.grid);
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
        if self.m.loading && self.m.catalog.photos.is_empty() {
            self.empty(Icon::Folder, "正在打开文件夹", "", None);
        } else if self.m.catalog.photos.is_empty() {
            if self.m.catalog.folders.is_empty() {
                self.empty(
                    Icon::Image,
                    "打开相机照片",
                    "可一次拖入多个文件夹，也可以直接打开照片",
                    Some(("打开文件夹", Action::Open)),
                );
            } else {
                self.empty(
                    Icon::Folder,
                    "文件夹里没有照片",
                    "支持 Sony ARW、DNG、JPEG 等格式",
                    Some(("打开其他文件夹", Action::Open)),
                );
            }
        } else if self.m.review.is_empty() {
            let (title, note) = if self.m.review.filter == Filter::Picks {
                ("还没有星标照片", "浏览时按 P 或空格添加星标")
            } else {
                ("没有待删照片", "浏览时按 X 标记，确认后才会移入回收站")
            };
            self.empty(
                if self.m.review.filter == Filter::Picks {
                    Icon::Star
                } else {
                    Icon::Reject
                },
                title,
                note,
                Some(("返回全部照片", Action::Filter(Filter::All))),
            );
        } else if self.m.grid {
            self.grid();
        } else {
            self.viewer();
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
            && self.m.review.filter != Filter::All
        {
            self.batch_button();
        }
        if self.m.busy.is_some() || self.m.modal != Modal::None {
            self.hits.clear();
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

    fn header(&mut self) {
        let r = self.l.header;
        let w = r.w;
        let cy = r.cy();
        let compact = w < 1090.;
        self.c.fill(r, PANEL);
        self.c.fill(
            rect(0., r.b() - 1. / self.m.dpi, r.w, 1. / self.m.dpi),
            LINE,
        );
        self.hit(r, Action::Header);
        let edge = if compact { 18. } else { 24. };
        self.c.brand(pt(edge + 12., cy), 27.);
        self.c.text(
            rect(edge + 33., cy - 17., 63., 32.),
            "Xuan",
            20.,
            true,
            INK,
            Left,
        );
        let folder_x = if w < 910. { edge + 36. } else { edge + 110. };
        if w < 910. {
            self.c.fill(rect(folder_x - 6., 0., 75., r.h - 1.), PANEL);
        } else {
            self.separator(edge + 97., cy - 9., 18.);
        }

        let tabs = if compact { 260. } else { 320. };
        let tx = ((w - tabs) * 0.5).round();
        let name = self.m.catalog.folder_name();
        let active_folder = !self.m.catalog.folders.is_empty();
        let fw = (name
            .chars()
            .map(|ch| if ch.is_ascii() { 8.5 } else { 14. })
            .sum::<f32>()
            + 66.)
            .min(tx - if active_folder { 50. } else { 14. } - folder_x);
        let folder = rect(folder_x, cy - 17., fw, 34.);
        self.button_bg(
            folder,
            if active_folder {
                Action::Folders
            } else {
                Action::Open
            },
            0,
            RAISED,
            7.,
        );
        if active_folder {
            self.tool(
                rect(folder.r() + 4., cy - 16., 32., 32.),
                Action::Add,
                Icon::AddFolder,
                18.,
                false,
            );
        }
        self.c.icon(
            rect(folder.x + 6., folder.y, 21., 34.),
            Icon::Folder,
            18.,
            MUTED,
        );
        self.c.text(
            rect(folder.x + 33., folder.y, folder.w - 54., 34.),
            &name,
            13.5,
            true,
            INK,
            Left,
        );
        self.c.icon(
            rect(folder.r() - 21., folder.y, 18., 34.),
            Icon::Down,
            14.,
            MUTED,
        );

        let tab = rect(tx, cy - 18., tabs, 36.);
        self.c.rounded(tab, 9., 0x101115);
        let gap = 3.;
        let tw = (tabs - 2. * gap) / 3.;
        let counts = [
            self.m.catalog.photos.len(),
            self.m.review.picks,
            self.m.review.rejects,
        ];
        for (i, (which, label, icon, tint)) in [
            (Filter::All, "全部", None, INK),
            (Filter::Picks, "星标", Some(Icon::Star), ACCENT),
            (Filter::Rejects, "待删", Some(Icon::Reject), DANGER),
        ]
        .into_iter()
        .enumerate()
        {
            let active = self.m.review.filter == which;
            let a = Action::Filter(which);
            let cell = rect(
                tab.x + gap + tw * i as f32,
                tab.y + gap,
                tw,
                tab.h - gap * 2.,
            );
            self.button_bg(cell, a, if active { 0x34353b } else { 0 }, RAISED, 6.5);
            let num = count(counts[i]);
            let nw = 7. * num.len() as f32 + 3.;
            let show_icon = icon.is_some() && (!compact || num.len() <= 2);
            let iw = if show_icon { 20. } else { 0. };
            let start = (cell.cx() - (iw + 34. + nw) * 0.5).round();
            let fg = if active || self.hot(a) { INK } else { MUTED };
            if show_icon {
                self.c.icon(
                    rect(start, cell.y, 16., cell.h),
                    if active && i == 1 {
                        Icon::Starred
                    } else {
                        icon.unwrap()
                    },
                    15.,
                    if active || counts[i] > 0 { tint } else { MUTED },
                );
            }
            self.c.text(
                rect(start + iw, cell.y, 30., cell.h),
                label,
                12.5,
                active,
                fg,
                Left,
            );
            self.c.text(
                rect(start + iw + 34., cell.y, nw + 4., cell.h),
                &num,
                12.5,
                active,
                if active {
                    if i == 0 { TEXT } else { tint }
                } else {
                    MUTED
                },
                Left,
            );
        }

        let sys = if compact { 39. } else { 45. };
        let sx = w - sys * 3.;
        for (i, (action, icon)) in [
            (Action::Minimize, Icon::Minimize),
            (
                Action::Maximize,
                if self.m.prefs.maximized {
                    Icon::Restore
                } else {
                    Icon::Maximize
                },
            ),
            (Action::Quit, Icon::Close),
        ]
        .into_iter()
        .enumerate()
        {
            let b = rect(sx + i as f32 * sys, 0., sys, r.h - 1.);
            self.button_bg(b, action, 0, if i == 2 { 0xc42b36 } else { HOVER }, 0.);
            self.c.icon(
                b,
                icon,
                16.,
                if i == 2 && self.hot(action) {
                    0xfefefe
                } else if self.hot(action) {
                    INK
                } else {
                    TEXT
                },
            );
        }
        self.separator(sx - 9., cy - 10., 20.);
        let step = if compact { 34. } else { 39. };
        let mut x = sx - 19. - step;
        for (a, ico, active) in [
            (Action::ToggleFull, Icon::Fullscreen, false),
            (Action::Help, Icon::Question, false),
            (
                Action::Appearance,
                if self.m.light { Icon::Sun } else { Icon::Moon },
                self.m.modal == Modal::Appearance,
            ),
            (Action::ToggleInfo, Icon::Info, self.m.info && !self.m.grid),
            (
                Action::ToggleGrid,
                if self.m.grid {
                    Icon::Viewer
                } else {
                    Icon::Grid
                },
                self.m.grid,
            ),
        ] {
            if (w < 920. && a == Action::Help) || (w < 819. && a == Action::ToggleInfo) {
                continue;
            }
            self.tool(rect(x, cy - 16., 32., 32.), a, ico, 19., active);
            x -= step;
        }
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
                "导出星标"
            } else {
                "清理待删"
            },
            13.,
            true,
            c,
            Left,
        );
    }

    fn empty(&mut self, icon: Icon, title: &str, note: &str, action: Option<(&str, Action)>) {
        let x = self.l.window.cx();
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
        let Some(hit) = self.hits.iter().find(|h| h.action == a) else {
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

fn theme_icon(theme: Theme) -> Icon {
    match theme {
        Theme::Light => Icon::Sun,
        Theme::Dark => Icon::Moon,
        Theme::System => Icon::System,
    }
}
