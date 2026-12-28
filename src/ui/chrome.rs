use super::*;

impl Ui<'_> {
    pub(super) fn window_controls(&mut self, r: Rect) -> f32 {
        let w = r.w;
        let compact = w < 1090.;
        let cy = r.cy();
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
                ButtonFace::new(0, if i == 2 { WINDOW_CLOSE } else { HOVER }, 0.),
            );
            self.c.icon(
                b,
                ico,
                16.,
                if i == 2 && self.hot(a) {
                    PHOTO_INK
                } else if self.hot(a) {
                    INK
                } else {
                    TEXT
                },
            );
        }
        self.separator(sx - 9., cy - 10., 20.);
        sx
    }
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
        let tw = if compact { 42. } else { 78. };
        let tabs = r.centered(tw * modes.len() as f32 + 6., 36.);
        self.tabs(
            tabs,
            modes.map(|(action, icon, label, on)| {
                (
                    action,
                    on,
                    TabContent::Icon(icon, label, (!compact).then_some(12.5)),
                )
            }),
        );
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
        let folders_open = matches!(self.m.modal, Modal::Folders(_));
        let folder_ink = if folders_open { ACCENT } else { MUTED };
        let folder = rect(start, cy - 16., fw, 32.);
        self.show(
            folder,
            if active {
                Action::Folders
            } else {
                Action::Open
            },
            ButtonFace::toggle(folders_open),
        );
        self.c.icon(
            rect(folder.x + 5., folder.y, 18., folder.h),
            Icon::Folder,
            17.,
            folder_ink,
        );
        self.c.text(
            rect(folder.x + 31., folder.y, folder.w - 54., folder.h),
            &name,
            13.,
            true,
            if folders_open { ACCENT } else { INK },
            Left,
        );
        self.c.icon(
            rect(folder.r() - 20., folder.y, 16., folder.h),
            Icon::Down,
            13.,
            folder_ink,
        );
        let filter = rect(folder.r() + 7., cy - 16., filter_width, 32.);
        let on = count > 0
            || matches!(
                self.m.modal,
                Modal::Arrange | Modal::Sort | Modal::Parameters
            );
        let fg = if on { ACCENT } else { TEXT };
        self.show(filter, Action::Arrange, ButtonFace::toggle(on));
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
        let sx = self.window_controls(r);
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
        self.show(organize, Action::Organize, ButtonFace::toggle(on));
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
        self.show(btn, Action::Assist, ButtonFace::toggle(on));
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
