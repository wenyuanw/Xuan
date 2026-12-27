use super::*;

impl Ui<'_> {
    // Keep the centre independent of the path length and the system buttons.
    pub(super) fn header(&mut self) {
        let r = self.l.header;
        let w = r.w;
        let cy = r.cy();
        let compact = w < 1090.;
        self.c.fill(r, PANEL);
        self.c
            .fill(rect(0., r.b() - 1. / self.m.dpi, w, 1. / self.m.dpi), LINE);
        self.hit(r, Action::Header);
        let edge = if compact { 16. } else { 21. };
        self.c.brand(pt(edge + 12., cy), 26.);
        self.separator(edge + 40., cy - 9., 18.);
        let mut start = edge + 51.;
        if self.m.grid && w >= 935. {
            self.show(
                rect(start, cy - 16., 32., 32.),
                Action::Catalog,
                IconButton::new(Icon::Sidebar, 18.).selected(self.m.sidebar_width() > 0.),
            );
            start += 39.;
        }
        let modes = [
            (
                Action::OpenPhoto,
                Icon::Viewer,
                "单张",
                !self.m.grid && !self.m.comparing(),
            ),
            (Action::Compare, Icon::Compare, "对照", self.m.comparing()),
            (Action::ShowGrid, Icon::Grid, "网格", self.m.grid),
        ];
        let labels = !compact;
        let tw = if labels { 78. } else { 42. };
        let tabs = r.centered(tw * modes.len() as f32 + 6., 36.);
        self.c.rounded(tabs, 9., WELL);
        let mut row = Row::new(tabs.inset(3., 3.), 0.);
        for (action, icon, title, on) in modes {
            let cell = row.take(tw);
            if on {
                self.hit(cell, action);
                self.c.rounded(
                    cell,
                    6.,
                    if action == Action::Compare {
                        TINT
                    } else {
                        ACTIVE_TAB
                    },
                );
                self.c.outline(cell, 6., alpha(INK, 12), 1.);
            } else {
                self.show(cell, action, ButtonFace::new(0, RAISED, 6.));
            }
            let fg = if on && action == Action::Compare {
                JADE
            } else if on || self.hot(action) {
                INK
            } else {
                MUTED
            };
            let ico = if labels {
                rect(cell.x + 12., cell.y, 19., cell.h)
            } else {
                cell
            };
            self.c.icon(ico, icon, 16., fg);
            if labels {
                self.c.text(
                    rect(cell.x + 37., cell.y, 34., cell.h),
                    title,
                    12.5,
                    on,
                    fg,
                    Left,
                );
            }
        }
        let view = self.m.review.view();
        let in_group = view.inside_group();
        let choose = in_group && !self.m.comparing() && !self.m.review.is_empty();
        let count = self.m.active_filters();
        let active = !self.m.catalog.folders.is_empty();
        let name = self.m.active_folder_name();
        let filter_width = if count > 0 { 102. } else { 76. };
        let extra = if choose { 36. } else { 0. } + if in_group { 36. } else { 0. };
        let available = tabs.x - start - filter_width - extra - 16.;
        let fw = (estimated(&name, 13.) + 54.).clamp(72., available.max(72.));
        let folder = rect(start, cy - 17., fw, 34.);
        self.show(
            folder,
            if active {
                Action::Folders
            } else {
                Action::Open
            },
            ButtonFace::new(
                if matches!(self.m.modal, Modal::Folders(_)) {
                    RAISED
                } else {
                    0
                },
                RAISED,
                7.,
            ),
        );
        self.c.icon(
            rect(folder.x + 5., folder.y, 18., 34.),
            Icon::Folder,
            17.,
            MUTED,
        );
        self.c.text(
            rect(folder.x + 31., folder.y, folder.w - 54., 34.),
            &name,
            13.,
            true,
            INK,
            Left,
        );
        self.c.icon(
            rect(folder.r() - 20., folder.y, 16., 34.),
            Icon::Down,
            13.,
            MUTED,
        );
        let filter = rect(folder.r() + 7., cy - 16., filter_width, 32.);
        let on = count > 0
            || matches!(
                self.m.modal,
                Modal::Arrange | Modal::Sort | Modal::Parameters
            );
        let fg = if on { ACCENT } else { TEXT };
        self.show(
            filter,
            Action::Arrange,
            ButtonFace::new(if on { ACCENT_BG } else { 0 }, HOVER, 7.),
        );
        self.c.icon(
            rect(filter.x + 7., filter.y, 21., 32.),
            Icon::Sliders,
            17.,
            fg,
        );
        self.c.text(
            rect(filter.x + 35., filter.y, 34., 32.),
            "筛选",
            12.5,
            on,
            fg,
            Left,
        );
        if count > 0 {
            let badge = rect(filter.r() - 29., cy - 9., 20., 18.);
            self.c.rounded(badge, 7., ACCENT);
            self.c
                .text(badge, &count.to_string(), 11., true, DARK, Center);
        }
        if in_group {
            let btn = rect(filter.r() + 3., cy - 16., 32., 32.);
            self.show(btn, Action::BackView, IconButton::new(Icon::Prev, 17.));
            if choose {
                self.show(
                    btn.shift(36., 0.),
                    Action::ChooseMember(false),
                    IconButton::new(Icon::Check, 17.).selected(true),
                );
            }
        }
        let sys = if compact { 39. } else { 45. };
        let sx = w - sys * 3.;
        for (i, (a, ico)) in [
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
            self.show(
                b,
                a,
                ButtonFace::new(0, if i == 2 { 0xc42b36 } else { HOVER }, 0.),
            );
            self.c.icon(
                b,
                ico,
                16.,
                if i == 2 && self.hot(a) {
                    0xfefefe
                } else if self.hot(a) {
                    INK
                } else {
                    TEXT
                },
            );
        }
        self.separator(sx - 9., cy - 10., 20.);
        let step = if compact { 34. } else { 39. };
        let settings = rect(sx - 19. - step, cy - 16., 32., 32.);
        self.show(
            settings,
            Action::Settings,
            IconButton::new(Icon::Settings, 18.).selected(self.m.modal == Modal::Settings),
        );
        let contrast = settings.shift(-step, 0.);
        self.show(
            contrast,
            Action::Appearance,
            IconButton::new(Icon::Contrast, 18.).selected(self.m.modal == Modal::Appearance),
        );
        self.separator(contrast.x - 10., cy - 10., 20.);
        let end = contrast.x - 21.;
        let room = end - tabs.r();
        let organize_label = room >= 145.;
        let organize = rect(
            end - if organize_label { 86. } else { 32. },
            cy - 16.,
            if organize_label { 86. } else { 32. },
            32.,
        );
        let on = self.m.modal == Modal::Organize;
        let fg = if on { ACCENT } else { TEXT };
        self.show(
            organize,
            Action::Organize,
            ButtonFace::new(if on { ACCENT_BG } else { 0 }, HOVER, 7.),
        );
        self.c.icon(
            rect(organize.x, organize.y, 32., 32.),
            Icon::Organize,
            17.5,
            fg,
        );
        if organize_label {
            self.c.text(
                rect(organize.x + 33., organize.y, 33., 32.),
                "整理",
                12.5,
                false,
                fg,
                Left,
            );
            self.c.icon(
                rect(organize.r() - 22., organize.y, 15., 32.),
                Icon::Down,
                12.,
                MUTED,
            );
        }
        let on = self.m.modal == Modal::Assist
            || self.m.assist.progress.is_some()
            || !matches!(
                view,
                crate::analysis::View::All | crate::analysis::View::Exif
            );
        let width = if organize.x - tabs.r() >= 114. {
            99.
        } else {
            32.
        };
        let btn = rect(organize.x - width - 5., cy - 16., width, 32.);
        let fg = if on { ACCENT } else { TEXT };
        self.show(
            btn,
            Action::Assist,
            ButtonFace::new(if on { ACCENT_BG } else { 0 }, HOVER, 7.),
        );
        self.c
            .icon(rect(btn.x, btn.y, 32., 32.), Icon::Spark, 18., fg);
        if width > 32. {
            self.c.text(
                rect(btn.x + 33., btn.y, 62., 32.),
                "辅助选片",
                12.5,
                false,
                fg,
                Left,
            );
        }
    }
}
