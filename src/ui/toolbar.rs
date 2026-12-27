//! The same controls address the active photo in single and comparison views.
use super::*;
use crate::store::Pace;

impl Ui<'_> {
    pub(super) fn footer(&mut self) {
        let r = self.l.foot;
        self.c.fill(r, STAGE);
        let compact = r.w < 1060.;
        let bw = if compact { 68. } else { 95. };
        let group = r.centered(116. + bw * 2., 34.);
        self.identity(group.x - 11.);
        self.stars(rect(group.x, group.y, 100., group.h));
        for (i, (mark, title, key, icon, ink, bg)) in [
            (Mark::Pick, "保留", "P", Icon::Flag, ACCENT, ACCENT_BG),
            (Mark::Reject, "待删", "X", Icon::Reject, DANGER, DANGER_BG),
        ]
        .into_iter()
        .enumerate()
        {
            let cell = rect(group.x + 112. + i as f32 * (bw + 4.), group.y, bw, group.h);
            let on = self.m.review.current_mark() == mark;
            let a = Action::Mark(mark);
            self.show(cell, a, ButtonFace::new(if on { bg } else { 0 }, bg, 7.));
            let fg = if on || self.hot(a) { ink } else { TEXT };
            self.c.icon(
                rect(cell.x + 9., cell.y, 17., cell.h),
                if on && mark == Mark::Pick {
                    Icon::Flagged
                } else {
                    icon
                },
                17.,
                fg,
            );
            self.c.text(
                rect(cell.x + 32., cell.y, 31., cell.h),
                title,
                13.,
                on,
                fg,
                Left,
            );
            if !compact {
                let badge = rect(cell.r() - 27., cell.cy() - 9., 18., 18.);
                self.c.rounded(badge, 4., alpha(INK, 19));
                self.c
                    .text(badge, key, 10.5, true, if on { fg } else { MUTED }, Center);
            }
        }
        self.viewer_tools(group.r() + 7.);
    }

    fn identity(&mut self, end: f32) {
        let r = self.l.foot;
        let left = if r.w >= 1060. { 14. } else { 7. };
        let file = self.m.current().unwrap().source(self.m.jpg);
        let index = format!(
            "{}  /  {}",
            count(self.m.review.pos + 1),
            count(self.m.review.len())
        );
        let iw = estimated(&index, 12.) + 15.;
        let aw = if r.w >= 1090. { 67. } else { 33. };
        let name_w =
            (estimated(file.name(), 13.) + 48.).clamp(73., (end - left - aw - iw - 10.).max(73.));
        let name = rect(left, r.cy() - 16., name_w, 32.);
        let on = self.m.modal == Modal::Sources;
        self.show(
            name,
            Action::Sources,
            ButtonFace::new(if on { RAISED } else { 0 }, HOVER, 6.),
        );
        self.c.text(
            rect(name.x + 8., name.y, name.w - 33., 32.),
            file.name(),
            13.,
            true,
            if on { ACCENT } else { INK },
            Left,
        );
        self.c.icon(
            rect(name.r() - 23., name.y, 18., 32.),
            Icon::Down,
            13.,
            MUTED,
        );
        let actions = rect(name.r() + 3., name.y, aw, 32.);
        self.show(
            actions,
            Action::PhotoMenu,
            ButtonFace::new(
                if self.m.modal == Modal::PhotoMenu {
                    RAISED
                } else {
                    0
                },
                HOVER,
                6.,
            ),
        );
        self.c
            .icon(rect(actions.x, actions.y, 33., 32.), Icon::More, 18., TEXT);
        if aw > 33. {
            self.c.text(
                rect(actions.x + 32., actions.y, 32., 32.),
                "操作",
                12.5,
                false,
                TEXT,
                Left,
            );
        }
        self.separator(actions.r() + 5., r.cy() - 7., 14.);
        self.c.text(
            rect(actions.r() + 17., name.y, end - actions.r() - 17., 32.),
            &index,
            12.,
            false,
            MUTED,
            Left,
        );
    }

    fn viewer_tools(&mut self, start: f32) {
        let r = self.l.foot;
        let w = r.r() - start;
        let narrow = w < 329.;
        let step = if narrow { 33. } else { 37. };
        let caption = w >= 395.;
        let y = r.cy() - 16.;
        let fw = if caption { 96. } else { 32. };
        let full = rect(r.r() - fw - if narrow { 10. } else { 16. }, y, fw, 32.);
        self.show(full, Action::ToggleFull, ButtonFace::plain(7.));
        self.c
            .icon(rect(full.x, y, 32., 32.), Icon::PhotoFull, 19., TEXT);
        if caption {
            self.c.text(
                rect(full.x + 32., y, 61., 32.),
                if self.m.comparing() {
                    "全屏对照"
                } else {
                    "全屏看图"
                },
                12.5,
                false,
                TEXT,
                Left,
            );
        }
        let zoomed = self.m.zoom.active();
        let mut x = full.x;
        for (action, icon, on) in [
            (
                if zoomed {
                    Action::Fit
                } else {
                    Action::ToggleZoom
                },
                if zoomed { Icon::Fit } else { Icon::Search },
                zoomed,
            ),
            (Action::ToggleStrip, Icon::Strip, self.m.prefs.filmstrip),
            (Action::ToggleInfo, Icon::Info, self.m.info),
        ] {
            x -= step;
            let label = action == Action::Fit && w >= 468.;
            if label {
                x -= 47.;
            }
            let item = rect(x, y, if label { 79. } else { 32. }, 32.);
            self.show(
                item,
                action,
                ButtonFace::new(
                    if on && action != Action::ToggleStrip {
                        ACCENT_BG
                    } else {
                        0
                    },
                    HOVER,
                    7.,
                ),
            );
            let fg = if on && action != Action::ToggleStrip {
                ACCENT
            } else if action == Action::ToggleStrip && !on {
                DIM
            } else {
                TEXT
            };
            self.c.icon(rect(item.x, y, 32., 32.), icon, 18., fg);
            if label {
                self.c.text(
                    rect(item.x + 29., y, 47., 32.),
                    &self.m.zoom_label(),
                    12.,
                    true,
                    fg,
                    Left,
                );
            }
        }
        self.separator(x - 6., r.cy() - 9., 18.);
        let end = x - 19.;
        let show_play = end - start >= 144.;
        let rate = rect(
            end - if narrow { 72. } else { 79. },
            y,
            if narrow { 72. } else { 79. },
            32.,
        );
        let play_width = if show_play { 65. } else { 33. };
        let play = rect(rate.x - play_width, y, play_width, 32.);
        let running = self.m.scanning;
        let both = rect(play.x, y, play_width + rate.w, 32.);
        self.c
            .rounded(both, 8., if running { ACCENT_BG } else { RAISED });
        let fg = if running { ACCENT } else { TEXT };
        if self.m.review.len() > 1 + usize::from(self.m.comparing()) {
            self.show(play, Action::Scan, ButtonFace::plain(7.));
        }
        self.c.icon(
            rect(play.x, y, 32., 32.),
            if running { Icon::Pause } else { Icon::Play },
            15.,
            fg,
        );
        if show_play {
            self.c.text(
                rect(play.x + 29., y, 32., 32.),
                if running { "暂停" } else { "连翻" },
                12.5,
                running,
                fg,
                Left,
            );
        }
        self.show(
            rate,
            Action::PaceMenu,
            ButtonFace::new(
                if self.m.modal == Modal::PaceMenu {
                    HOVER
                } else {
                    0
                },
                HOVER,
                7.,
            ),
        );
        self.separator(rate.x, y + 8., 16.);
        self.c.text(
            rect(rate.x + 3., y, rate.w - 22., 32.),
            &format!("{} 张/秒", self.m.prefs.pace.rate()),
            12.,
            true,
            fg,
            Center,
        );
        self.c
            .icon(rect(rate.r() - 21., y, 15., 32.), Icon::Up, 13., fg);
    }

    fn photo_popover(&mut self, w: f32, h: f32, title: &str, key: &str) -> Rect {
        let x = self.m.menu_pos.x - w * 0.5;
        let r = self.popover(x, self.l.foot.y - h + 2., w, h);
        let head = rect(r.x + 17., r.y + 7., r.w - 34., 31.);
        self.c.text(
            rect(
                head.x,
                head.y,
                (head.w - estimated(key, 12.) - 10.).max(60.),
                head.h,
            ),
            title,
            13.5,
            true,
            INK,
            Left,
        );
        self.c.text(head, key, 12., false, MUTED, Right);
        r
    }
    pub(super) fn pace_menu(&mut self) {
        let r = self.photo_popover(236., 239., "连翻速度", "Shift + S");
        let mut options = Column::new(rect(r.x + 8., r.y + 44., r.w - 16., r.h - 44.), 2.);
        for pace in [Pace::Slow, Pace::Normal, Pace::Fast] {
            let row = options.take(34.);
            let on = pace == self.m.prefs.pace;
            self.show(
                row,
                Action::SetPace(pace),
                ButtonFace::new(if on { ACCENT_BG } else { 0 }, HOVER, 6.),
            );
            self.c.text(
                row.inset(12., 0.),
                &format!("{} 张/秒", pace.rate()),
                13.,
                on,
                if on { ACCENT } else { TEXT },
                Left,
            );
            if on {
                self.c.icon(
                    rect(row.r() - 34., row.y, 26., row.h),
                    Icon::Check,
                    16.,
                    ACCENT,
                );
            }
        }
        self.c
            .fill(rect(r.x + 16., r.y + 158., r.w - 32., 1.), LINE);
        let running = self.m.scanning;
        self.show(
            rect(r.x + 8., r.y + 165., r.w - 16., 34.),
            Action::Scan,
            MenuItem::new(
                if running { Icon::Pause } else { Icon::Play },
                if running {
                    "暂停连翻"
                } else {
                    "开始连翻"
                },
                "S",
                TEXT,
            ),
        );
        self.c.text(
            rect(r.x + 17., r.b() - 37., r.w - 34., 27.),
            "连翻时按住 Backspace 可倒放",
            12.,
            false,
            MUTED,
            Left,
        );
    }

    pub(super) fn sources(&mut self) {
        let Some(photo) = self.m.current() else {
            return;
        };
        let raw = photo.primary.kind.raw();
        let pair = photo.jpeg.is_some();
        let jpg = pair && self.m.jpg;
        let sensor = self.m.raw.is_some();
        let r = self.photo_popover(
            248.,
            if raw { 201. } else { 128. },
            "图像来源",
            if pair { "J" } else { "" },
        );
        let row = rect(r.x + 8., r.y + 43., r.w - 16., 34.);
        for (i, (title, action, icon, on, available, key)) in [
            (
                if raw { "机内预览" } else { "原始图像" },
                Action::Source(false),
                Icon::Image,
                !jpg && !sensor,
                true,
                "",
            ),
            ("同名 JPG", Action::Source(true), Icon::Image, jpg, pair, ""),
            (
                if self.m.raw == Some(Level::SystemRaw) {
                    "系统 RAW"
                } else {
                    "传感器 RAW"
                },
                Action::Raw,
                Icon::Camera,
                sensor,
                raw,
                "R",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            if !raw && i > 0 {
                break;
            }
            let b = row.shift(0., i as f32 * 36.);
            if on {
                self.c.rounded(b, 6., ACCENT_BG);
            }
            if !available {
                self.c.icon(rect(b.x + 8., b.y, 24., b.h), icon, 17., DIM);
                self.c.text(
                    rect(b.x + 41., b.y, 100., b.h),
                    title,
                    13.,
                    false,
                    DIM,
                    Left,
                );
                self.c
                    .text(b.inset(12., 0.), "未找到", 12., false, DIM, Right);
            } else {
                self.show(
                    b,
                    if on { Action::Cancel } else { action },
                    MenuItem::new(
                        icon,
                        title,
                        if on { "" } else { key },
                        if on { ACCENT } else { TEXT },
                    ),
                );
                if on {
                    self.c
                        .icon(rect(b.r() - 34., b.y, 26., b.h), Icon::Check, 16., ACCENT);
                }
            }
        }
        self.c
            .fill(rect(r.x + 16., r.b() - 42., r.w - 32., 1.), LINE);
        let desc = if raw {
            "Shift + R  使用系统解码"
        } else {
            "当前照片没有其他图像来源"
        };
        self.c.text(
            rect(r.x + 17., r.b() - 38., r.w - 34., 30.),
            desc,
            12.,
            false,
            MUTED,
            Left,
        );
    }

    pub(super) fn photo_menu(&mut self) {
        if self.m.grid {
            self.selection_menu();
            return;
        }
        let Some(photo) = self.m.current() else {
            return;
        };
        let r = self.photo_popover(
            300.,
            214.,
            photo.source(self.m.jpg).name(),
            if self.m.comparing() {
                "右侧当前照片"
            } else {
                "当前照片"
            },
        );
        let row = rect(r.x + 8., r.y + 44., r.w - 16., 36.);
        self.show(
            row,
            Action::Reveal,
            MenuItem::new(Icon::Folder, "定位到文件", "Ctrl + R", TEXT),
        );
        self.show(
            row.shift(0., 37.),
            Action::Export(Target::Current),
            MenuItem::new(Icon::Copy, "复制这张照片…", "", TEXT),
        );
        self.show(
            row.shift(0., 74.),
            Action::Sidecars(XmpScope::Current),
            MenuItem::new(Icon::Refresh, "同步 XMP…", "1 张", TEXT),
        );
        self.c
            .fill(rect(r.x + 16., r.y + 161., r.w - 32., 1.), LINE);
        self.show(
            row.shift(0., 125.),
            Action::Delete(Target::Current),
            MenuItem::new(Icon::Trash, "移入回收站…", "Delete", DANGER),
        );
    }
}
