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
            self.tool(
                rect(start, cy - 16., 32., 32.),
                Action::Catalog,
                Icon::Sidebar,
                18.,
                self.m.sidebar_width() > 0.,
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
        self.c.rounded(tabs, 9., 0x101115);
        for (i, (action, icon, title, on)) in modes.into_iter().enumerate() {
            let cell = rect(tabs.x + 3. + i as f32 * tw, cy - 15., tw, 30.);
            if on {
                self.hit(cell, action);
                self.c.rounded(
                    cell,
                    6.,
                    if action == Action::Compare {
                        TINT
                    } else {
                        0x34353b
                    },
                );
                self.c.outline(cell, 6., alpha(INK, 12), 1.);
            } else {
                self.button_bg(cell, action, 0, RAISED, 6.);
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
        let scoped = view != crate::analysis::View::All;
        let mut name = if scoped {
            format!("{}  ·  {}", view.title(), count(self.m.review.len()))
        } else {
            self.m.active_folder_name()
        };
        if self.m.review.min_rating > 0 {
            name = format!("{}★+  ·  {name}", self.m.review.min_rating);
        }
        let active = !self.m.catalog.folders.is_empty();
        let end = tabs.x - if self.m.grid { 98. } else { 22. };
        if self.m.grid && !self.m.review.is_empty() {
            let all = rect(tabs.x - 83., cy - 16., 68., 32.);
            self.button_bg(all, Action::SelectAll, 0, HOVER, 6.);
            self.c
                .icon(rect(all.x + 5., all.y, 18., 32.), Icon::Select, 16., TEXT);
            self.c.text(
                rect(all.x + 29., all.y, 34., 32.),
                "全选",
                12.5,
                false,
                TEXT,
                Left,
            );
            self.size_control();
        }
        let fw = (estimated(&name, 14.) + 54.).clamp(102., (end - start - 40.).max(102.));
        let folder = rect(start, cy - 17., fw, 34.);
        self.button_bg(
            folder,
            if scoped {
                Action::BackView
            } else if active {
                Action::Folders
            } else {
                Action::Open
            },
            0,
            RAISED,
            7.,
        );
        self.c.icon(
            rect(folder.x + 5., folder.y, 18., 34.),
            if scoped { Icon::Prev } else { Icon::Folder },
            17.,
            MUTED,
        );
        self.c.text(
            rect(folder.x + 31., folder.y, folder.w - 53., 34.),
            &name,
            13.,
            true,
            INK,
            Left,
        );
        self.c.icon(
            rect(folder.r() - 20., folder.y, 16., 34.),
            if scoped { Icon::Close } else { Icon::Down },
            13.,
            MUTED,
        );
        if view.inside_group() && !self.m.comparing() && !self.m.review.is_empty() {
            let available = end - folder.r() - 7.;
            let act = Action::ChooseMember(false);
            if available >= 104. {
                self.button(
                    rect(folder.r() + 3., cy - 15., 104., 30.),
                    act,
                    "选定这张   K",
                    TINT,
                    JADE,
                );
            } else {
                self.tool(
                    rect(folder.r() + 3., cy - 16., 32., 32.),
                    act,
                    Icon::Check,
                    17.,
                    false,
                );
            }
        } else if active {
            self.tool(
                rect(folder.r() + 3., cy - 16., 32., 32.),
                Action::Add,
                Icon::AddFolder,
                17.,
                false,
            );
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
            self.button_bg(b, a, 0, if i == 2 { 0xc42b36 } else { HOVER }, 0.);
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
        let mut x = sx - 19. - step;
        for (a, ico, on) in [
            (Action::ToggleFull, Icon::Fullscreen, false),
            (
                Action::More,
                Icon::More,
                self.m.modal == Modal::More
                    || view == crate::analysis::View::Exif
                    || self.m.review.filter != Filter::All
                    || self.m.review.min_rating > 0,
            ),
            (
                Action::Appearance,
                theme_icon(if self.m.light {
                    Theme::Light
                } else {
                    Theme::Dark
                }),
                self.m.modal == Modal::Appearance,
            ),
            (
                Action::Assist,
                Icon::Spark,
                self.m.modal == Modal::Assist
                    || self.m.assist.progress.is_some()
                    || scoped && view != crate::analysis::View::Exif,
            ),
            (Action::ToggleInfo, Icon::Info, self.m.info),
            (Action::ToggleZoom, Icon::Search, self.m.zoom.active()),
        ] {
            if (self.m.grid && matches!(a, Action::ToggleZoom | Action::ToggleInfo))
                || (w < 900. && a == Action::Assist)
                || (w < 1000. && a == Action::ToggleZoom)
                || (w < 890. && a == Action::ToggleInfo)
            {
                continue;
            }
            self.tool(rect(x, cy - 16., 32., 32.), a, ico, 18., on);
            x -= step;
        }
        if self.m.grid && end - folder.r() > 134. {
            let text = format!("{} 张照片", count(self.m.review.len()));
            self.c.text(
                rect(folder.r() + 48., cy - 16., end - folder.r() - 51., 32.),
                &text,
                12.,
                false,
                MUTED,
                Left,
            );
        }
        if !self.m.grid && !self.m.review.is_empty() {
            let playing = self.m.scanning;
            let is_zoomed = self.m.zoom.active();
            if is_zoomed && x - tabs.r() > 155. {
                let fit = rect(x - 25., cy - 15., 57., 30.);
                self.button_bg(fit, Action::Fit, 0, HOVER, 6.);
                self.c
                    .text(fit, &self.m.zoom_label(), 12., true, ORANGE, Center);
                x -= 64.;
            }
            let label = x - tabs.r() > 55.;
            let scan = rect(
                if label { x - 33. } else { x },
                cy - 16.,
                if label { 65. } else { 32. },
                32.,
            );
            self.button_bg(
                scan,
                Action::Scan,
                if playing { 0x393026 } else { 0 },
                HOVER,
                7.,
            );
            let ink = if playing { ORANGE } else { TEXT };
            self.c.icon(
                if label {
                    rect(scan.x + 8., scan.y, 17., 32.)
                } else {
                    scan
                },
                if playing { Icon::Pause } else { Icon::Fast },
                17.,
                ink,
            );
            if label {
                self.c.text(
                    rect(scan.x + 30., scan.y, 34., 32.),
                    if playing { "暂停" } else { "连翻" },
                    12.5,
                    playing,
                    ink,
                    Left,
                );
            }
        }
    }
}
