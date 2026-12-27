use super::*;

impl Ui<'_> {
    fn popover(&mut self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let area = self.l.window;
        let r = rect(
            x.clamp(10., (area.w - w - 10.).max(10.)),
            y.clamp(9., (area.h - h - 9.).max(9.)),
            w,
            h,
        );
        self.hit(area, Action::Cancel);
        self.hit(r, Action::None);
        for (offset, opacity) in [(8., 9), (5., 14), (2., 20)] {
            self.c.rounded(
                r.shift(0., offset).inset(-offset * 0.6, -offset * 0.6),
                12. + offset * 0.6,
                alpha(0x0d1219, opacity),
            );
        }
        self.c.rounded(r, 12., 0x202126);
        self.c.outline(r, 12., 0x44454a, 1.);
        r
    }

    fn menu_row(&mut self, r: Rect, action: Action, icon: Icon, label: &str, key: &str, tint: u32) {
        self.button_bg(r, action, 0, HOVER, 6.);
        self.c.icon(rect(r.x + 8., r.y, 24., r.h), icon, 17., tint);
        self.c.text(
            rect(r.x + 41., r.y, r.w - 48., r.h),
            label,
            13.,
            false,
            tint,
            Left,
        );
        if !key.is_empty() {
            self.c.text(
                rect(r.r() - 98., r.y, 86., r.h),
                key,
                12.,
                false,
                MUTED,
                Right,
            );
        }
    }

    pub(super) fn more(&mut self) {
        let r = self.popover(self.m.menu_pos.x - 206., BAR - 4., 254., 445.);
        let mut row = rect(r.x + 7., r.y + 7., r.w - 14., 27.);
        for (filter, ico, text, n) in [
            (Filter::All, Icon::Image, "全部照片", self.m.review.total()),
            (Filter::Picks, Icon::Flag, "保留", self.m.review.picks),
            (Filter::Rejects, Icon::Reject, "待删", self.m.review.rejects),
            (
                Filter::Unmarked,
                Icon::Question,
                "未标记",
                self.m.review.unmarked(),
            ),
        ] {
            let selected = self.m.review.filter == filter;
            if selected {
                self.c.rounded(row, 6., RAISED)
            }
            self.menu_row(
                row,
                Action::Filter(filter),
                ico,
                text,
                &count(n),
                if selected { INK } else { TEXT },
            );
            row.y += 28.;
        }
        self.c
            .fill(rect(row.x + 7., row.y + 5., row.w - 14., 1.), LINE);
        row.y += 11.;
        let pace = format!("{} 张/秒", self.m.prefs.pace.rate());
        let auto = if self.m.prefs.auto_advance {
            "已开启"
        } else {
            "已关闭"
        };
        for (a, icon, label, key) in [
            (
                Action::Arrange,
                Icon::Down,
                "排序与星级",
                self.m.prefs.order.by.label(),
            ),
            (Action::Speed, Icon::Fast, "连翻速度", pace.as_str()),
            (Action::ToggleAdvance, Icon::Bolt, "标记后前进", auto),
            (Action::ToggleInfo, Icon::Info, "照片信息", "I"),
            (Action::Raw, Icon::Camera, "原生 RAW", "R"),
            (
                Action::Export(self.m.export_target()),
                Icon::Export,
                "导出照片",
                "Ctrl + E",
            ),
            (
                Action::Delete(Target::Rejects),
                Icon::Trash,
                "清理待删",
                "Ctrl + Del",
            ),
            (Action::Reveal, Icon::Folder, "定位到文件", "Ctrl + R"),
            (Action::Assist, Icon::Spark, "辅助选片", "B"),
            (Action::Sidecars, Icon::Copy, "同步 XMP", "M"),
            (Action::Help, Icon::Keys, "快捷键", "F1"),
        ] {
            self.menu_row(row, a, icon, label, key, TEXT);
            row.y += 28.;
        }
    }

    pub(super) fn arrange(&mut self) {
        use crate::order::{Order, Sort};
        let r = self.popover(self.m.menu_pos.x - 194., BAR - 4., 242., 418.);
        let order = self.m.prefs.order;
        let mut row = rect(r.x + 7., r.y + 7., r.w - 14., 34.);
        for by in [
            Sort::Folders,
            Sort::Name,
            Sort::Taken,
            Sort::Modified,
            Sort::Size,
            Sort::Rating,
        ] {
            let active = order.by == by;
            if active {
                self.c.rounded(row, 6., TINT);
            }
            self.menu_row(
                row,
                Action::SetOrder(Order {
                    by,
                    descending: if by == Sort::Rating && !active {
                        true
                    } else {
                        order.descending
                    },
                }),
                if active { Icon::Check } else { Icon::Image },
                by.label(),
                if by == Sort::Taken { "EXIF" } else { "" },
                if active { JADE } else { TEXT },
            );
            row.y += 36.;
        }
        self.c
            .fill(rect(row.x + 7., row.y + 5., row.w - 14., 1.), LINE);
        row.y += 12.;
        for (descending, label) in [(false, "升序"), (true, "降序")] {
            let r = rect(
                row.x + f32::from(u8::from(descending)) * 116.,
                row.y,
                112.,
                34.,
            );
            let on = descending == order.descending;
            self.button(
                r,
                Action::SetOrder(Order {
                    descending,
                    ..order
                }),
                label,
                if on { TINT } else { RAISED },
                if on { JADE } else { INK },
            );
        }
        self.c
            .fill(rect(row.x + 7., row.y + 46., row.w - 14., 1.), LINE);
        self.c.text(
            rect(row.x + 10., row.y + 53., 212., 25.),
            "最低星级",
            12.,
            true,
            MUTED,
            Left,
        );
        for n in 0..=5u8 {
            let b = rect(row.x + f32::from(n) * 38., row.y + 83., 35., 30.);
            let active = self.m.review.min_rating == n;
            self.button(
                b,
                Action::MinRating(n),
                ["不限", "1", "2", "3", "4", "5"][n as usize],
                if active { TINT } else { RAISED },
                if active { JADE } else { TEXT },
            );
        }
        let n = self.m.review.total();
        self.c.text(
            rect(r.x + 10., r.b() - 58., r.w - 20., 48.),
            &format!(
                "已标记 {} / {} 张",
                count(self.m.review.processed()),
                count(n)
            ),
            12.,
            false,
            MUTED,
            Center,
        );
    }

    pub(super) fn appearance(&mut self) {
        let r = self.popover(self.m.menu_pos.x - 110., BAR - 4., 220., 255.);
        self.c.text(
            rect(r.x + 18., r.y + 6., 147., 31.),
            "外观",
            12.,
            true,
            MUTED,
            Left,
        );
        self.c.text(
            rect(r.r() - 65., r.y + 6., 45., 31.),
            "L",
            12.,
            false,
            MUTED,
            Right,
        );
        for (i, theme) in [Theme::Light, Theme::Dark, Theme::System]
            .into_iter()
            .enumerate()
        {
            let row = rect(r.x + 7., r.y + 38. + i as f32 * 40., r.w - 14., 38.);
            let active = self.m.prefs.theme == theme;
            let a = Action::SetTheme(theme);
            if active {
                self.c.rounded(row, 6., 0x393026);
            }
            self.menu_row(
                row,
                a,
                theme_icon(theme),
                theme.label(),
                "",
                if active { ACCENT } else { INK },
            );
            if active {
                self.c.icon(
                    rect(row.r() - 34., row.y, 24., row.h),
                    Icon::Check,
                    16.,
                    ACCENT,
                );
            }
        }
        self.c
            .fill(rect(r.x + 15., r.y + 163., r.w - 30., 1.), LINE);
        let row = rect(r.x + 7., r.y + 170., r.w - 14., 38.);
        self.menu_row(
            row,
            Action::ToggleCache,
            Icon::Grid,
            "本机网格缓存",
            if self.m.prefs.cache_grid {
                "开"
            } else {
                "关"
            },
            TEXT,
        );
        self.menu_row(
            row.shift(0., 39.),
            Action::ClearCache,
            Icon::Refresh,
            "清理缩略图缓存",
            "",
            TEXT,
        );
    }

    pub(super) fn folders(&mut self, start: usize) {
        let count_dirs = self.m.catalog.folders.len();
        let page = count_dirs.min(5);
        let r = self.popover(
            if self.l.window.w < 910. { 22. } else { 115. },
            BAR - 4.,
            505.,
            156. + page as f32 * 55.,
        );
        let row = rect(r.x + 9., r.y + 9., r.w - 18., 38.);
        self.menu_row(
            row,
            Action::Open,
            Icon::Folder,
            "打开文件夹…",
            "Ctrl + O",
            INK,
        );
        self.menu_row(
            row.shift(0., 40.),
            Action::Add,
            Icon::AddFolder,
            "添加文件夹…",
            "Ctrl + Shift + O",
            INK,
        );
        self.c.fill(rect(r.x + 15., r.y + 95., r.w - 30., 1.), LINE);
        let current = self
            .m
            .review
            .id()
            .and_then(|id| self.m.catalog.folder_index(id));
        for (slot, (i, folder)) in self
            .m
            .catalog
            .folders
            .iter()
            .enumerate()
            .skip(start)
            .take(page)
            .enumerate()
        {
            let row = rect(r.x + 9., r.y + 103. + slot as f32 * 55., r.w - 18., 52.);
            let jump = rect(row.x, row.y, row.w - 55., row.h);
            let selected = current == Some(i);
            self.button_bg(
                jump,
                Action::Jump(i),
                if selected { RAISED } else { 0 },
                HOVER,
                7.,
            );
            self.c.icon(
                rect(row.x + 8., row.y, 24., row.h),
                if selected { Icon::Check } else { Icon::Folder },
                17.,
                if selected { ACCENT } else { MUTED },
            );
            self.c.text(
                rect(row.x + 41., row.y + 3., 292., 23.),
                &folder.label(),
                13.,
                true,
                INK,
                Left,
            );
            self.c.text(
                rect(row.x + 335., row.y + 3., 88., 23.),
                &format!("{} 张", count(folder.range.len())),
                12.,
                false,
                MUTED,
                Right,
            );
            let path = folder.path.to_string_lossy();
            let label = if path.chars().count() > 56 {
                let tail: String = path.chars().skip(path.chars().count() - 49).collect();
                format!("{}…{}", path.chars().take(4).collect::<String>(), tail)
            } else {
                path.into_owned()
            };
            self.c.text(
                rect(row.x + 41., row.y + 25., 382., 21.),
                &label,
                11.5,
                false,
                MUTED,
                Left,
            );
            if count_dirs > 1 {
                let a = Action::RemoveFolder(i);
                let remove = rect(row.r() - 50., row.cy() - 15., 48., 30.);
                self.button_bg(remove, a, 0, HOVER, 6.);
                self.c.text(
                    remove,
                    "移出",
                    12.,
                    false,
                    if self.hot(a) { INK } else { MUTED },
                    Center,
                );
            }
        }
        let note = if count_dirs > 1 {
            "单击文件夹定位照片。移出仅影响当前列表。"
        } else {
            "可以一次选择多个文件夹，也可以拖入窗口。"
        };
        self.c.text(
            rect(r.x + 18., r.b() - 47., 325., 38.),
            note,
            12.,
            false,
            MUTED,
            Left,
        );
        if count_dirs > page {
            self.c.text(
                rect(r.r() - 171., r.b() - 47., 150., 38.),
                &format!(
                    "{}–{} / {}   滚轮翻页",
                    start + 1,
                    (start + page).min(count_dirs),
                    count_dirs
                ),
                11.5,
                false,
                MUTED,
                Right,
            );
        }
    }

    pub(super) fn context(&mut self) {
        let p = self.m.menu_pos;
        let target = self.m.focus_target();
        let r = self.popover(p.x, p.y, 240., 332.);
        self.stars(rect(r.x + 13., r.y + 37., 126., 31.), false);
        self.button(
            rect(r.x + 150., r.y + 37., 76., 31.),
            Action::Rate(0),
            "清除评分",
            0,
            MUTED,
        );
        let n = self.m.review.selection.len();
        let label = if n > 1 {
            format!("已选中 {} 张照片", count(n))
        } else {
            self.m
                .current()
                .map(|p| p.primary.name().to_string())
                .unwrap_or_default()
        };
        self.c.text(
            rect(r.x + 17., r.y + 6., r.w - 34., 30.),
            &label,
            12.,
            true,
            MUTED,
            Left,
        );
        let all_picked = self
            .m
            .review
            .selection
            .ids
            .iter()
            .all(|&i| self.m.review.marks[i] == Mark::Pick);
        let all_rejected = self
            .m
            .review
            .selection
            .ids
            .iter()
            .all(|&i| self.m.review.marks[i] == Mark::Reject);
        for (i, (a, icon, label, key, tint)) in [
            (Action::OpenPhoto, Icon::Viewer, "打开照片", "Enter", INK),
            (
                Action::Mark(Mark::Pick),
                Icon::Flag,
                if all_picked {
                    "取消保留"
                } else {
                    "标为保留"
                },
                "P",
                INK,
            ),
            (
                Action::Mark(Mark::Reject),
                Icon::Reject,
                if all_rejected {
                    "取消待删"
                } else {
                    "标为待删"
                },
                "X",
                INK,
            ),
            (Action::Mark(Mark::None), Icon::Undo, "清除标记", "U", INK),
            (
                Action::Export(target),
                Icon::Copy,
                "复制所选…",
                "Ctrl + E",
                INK,
            ),
            (
                Action::Reveal,
                Icon::Folder,
                "定位当前文件",
                "Ctrl + R",
                INK,
            ),
            (
                Action::Delete(target),
                Icon::Trash,
                "移入回收站…",
                "Delete",
                DANGER,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = r.y + 76. + i as f32 * 34. + if i == 6 { 9. } else { 0. };
            if i == 6 {
                self.c.fill(rect(r.x + 15., y - 5., r.w - 30., 1.), LINE);
            }
            self.menu_row(rect(r.x + 7., y, r.w - 14., 33.), a, icon, label, key, tint);
        }
    }
}
