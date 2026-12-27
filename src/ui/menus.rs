use super::*;

impl Ui<'_> {
    pub(super) fn popover(&mut self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let area = self.l.window;
        let r = rect(
            x.clamp(10., (area.w - w - 10.).max(10.)),
            y.clamp(9., (area.h - h - 9.).max(9.)),
            w,
            h,
        );
        // A context menu near the top edge can cover a header button.
        self.hits.retain(|h| {
            let overlap = h.rect.intersection(r);
            h.action == Action::Cancel || overlap.w <= 0. || overlap.h <= 0.
        });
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

    pub(super) fn menu_row(
        &mut self,
        r: Rect,
        action: Action,
        icon: Icon,
        label: &str,
        key: &str,
        tint: u32,
    ) {
        if action != Action::None {
            self.button_bg(r, action, 0, HOVER, 6.);
        }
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

    pub(super) fn selection_menu(&mut self) {
        let rev = &self.m.review;
        let ids = &rev.selection.ids;
        let n = ids.len();
        let height = if n == 1 { 213. } else { 176. };
        let r = self.popover(
            self.m.menu_pos.x - 226.,
            self.l.window.b() - 76. - height,
            260.,
            height,
        );
        self.c.text(
            rect(r.x + 17., r.y + 8., r.w - 34., 30.),
            &format!("已选 {} 张照片", count(n)),
            13.5,
            true,
            INK,
            Left,
        );
        let mut row = rect(r.x + 8., r.y + 43., r.w - 16., 36.);
        if n == 1 {
            self.menu_row(
                row,
                Action::Reveal,
                Icon::Folder,
                "定位到文件",
                "Ctrl + R",
                TEXT,
            );
            row.y += 37.;
        }
        self.menu_row(
            row,
            Action::Sidecars(XmpScope::Selection),
            Icon::Refresh,
            "同步 XMP…",
            &format!("{} 张", count(n)),
            TEXT,
        );
        self.c
            .fill(rect(r.x + 16., row.b() + 7., r.w - 32., 1.), LINE);
        row.y += 51.;
        for (enabled, a, icon, label, key) in [
            (
                ids.iter().any(|&id| rev.marks[id] != Mark::None),
                Action::Mark(Mark::None),
                Icon::Undo,
                "清除标记",
                "U",
            ),
            (
                ids.iter().any(|&id| rev.ratings[id] != 0),
                Action::Rate(0),
                Icon::Star,
                "清除评分",
                "Shift + 0",
            ),
        ] {
            self.menu_row(
                row,
                if enabled { a } else { Action::None },
                icon,
                label,
                key,
                if enabled { TEXT } else { DIM },
            );
            row.y += 37.;
        }
    }

    pub(super) fn context(&mut self) {
        let p = self.m.menu_pos;
        let rev = &self.m.review;
        let ids = &rev.selection.ids;
        let n = ids.len();
        let target = self.m.focus_target();
        let single = n <= 1;
        let paired = n == 2;
        let height = if single {
            404.
        } else if paired {
            336.
        } else {
            302.
        };
        let r = self.popover(p.x, p.y, 264., height);
        let label = if single {
            self.m
                .current()
                .map(|photo| photo.source(self.m.jpg).name().to_owned())
                .unwrap_or_default()
        } else {
            format!("已选 {} 张照片", count(n))
        };
        self.c.text(
            rect(r.x + 17., r.y + 6., r.w - 34., 30.),
            &label,
            13.,
            true,
            INK,
            Left,
        );
        self.stars(rect(r.x + 13., r.y + 37., 126., 31.));
        self.button(
            rect(r.r() - 98., r.y + 37., 88., 31.),
            Action::Rate(0),
            "清除评分",
            0,
            MUTED,
        );
        let mut row = rect(r.x + 7., r.y + 76., r.w - 14., 33.);
        if single {
            self.menu_row(
                row,
                Action::OpenPhoto,
                Icon::Viewer,
                "打开照片",
                "Enter",
                TEXT,
            );
            row.y += 34.;
        } else if paired {
            self.menu_row(row, Action::Compare, Icon::Compare, "对照所选", "C", TEXT);
            row.y += 34.;
        }
        let pick = ids.iter().all(|&id| rev.marks[id] == Mark::Pick);
        let reject = ids.iter().all(|&id| rev.marks[id] == Mark::Reject);
        for (a, icon, label, key) in [
            (
                Action::Mark(Mark::Pick),
                Icon::Flag,
                if pick { "取消保留" } else { "保留" },
                "P",
            ),
            (
                Action::Mark(Mark::Reject),
                Icon::Reject,
                if reject { "取消待删" } else { "待删" },
                "X",
            ),
            (Action::Mark(Mark::None), Icon::Undo, "清除标记", "U"),
        ] {
            self.menu_row(row, a, icon, label, key, TEXT);
            row.y += 34.;
        }
        if single {
            self.menu_row(row, Action::ToggleInfo, Icon::Info, "照片信息", "I", TEXT);
            row.y += 34.;
            self.menu_row(
                row,
                Action::Reveal,
                Icon::Folder,
                "定位到文件",
                "Ctrl + R",
                TEXT,
            );
            row.y += 34.;
        }
        self.menu_row(
            row,
            Action::Export(target),
            Icon::Copy,
            "复制所选…",
            "Ctrl + E",
            TEXT,
        );
        self.menu_row(
            row.shift(0., 34.),
            Action::Sidecars(self.m.default_xmp_scope()),
            Icon::Refresh,
            "同步 XMP…",
            "M",
            TEXT,
        );
        self.c
            .fill(rect(r.x + 15., row.y + 72., r.w - 30., 1.), LINE);
        self.menu_row(
            row.shift(0., 77.),
            Action::Delete(target),
            Icon::Trash,
            "移入回收站…",
            "Delete",
            DANGER,
        );
    }
}
