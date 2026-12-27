use super::*;

impl Ui<'_> {
    pub(super) fn begin_menu(&mut self) {
        // Leave the other triggers available for direct switching.
        self.hits.dismiss_outside(self.l.window, |h| {
            matches!(
                h.action,
                Action::Sources | Action::PaceMenu | Action::PhotoMenu
            ) || self.l.header.contains(h.rect.center())
                && matches!(
                    h.action,
                    Action::Appearance
                        | Action::Settings
                        | Action::Organize
                        | Action::Arrange
                        | Action::Assist
                        | Action::Folders
                        | Action::Minimize
                        | Action::Maximize
                        | Action::Quit
                )
        });
    }

    pub(super) fn popover(&mut self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let r = Popover::place(self.l.window, rect(x, y, w, h));
        self.hits.popover(r);
        Popover::draw(self.c, r);
        r
    }

    pub(super) fn folders(&mut self, start: usize) {
        let dirs = &self.m.catalog.folders;
        let n = dirs.len();
        let page = n.min(5);
        let x = if self.l.window.w < 910. { 55. } else { 67. };
        let r = self.popover(x, BAR - 3., 406., 209. + page as f32 * 49.);
        let head = rect(r.x + 17., r.y + 9., r.w - 34., 30.);
        self.c.text(head, "文件夹", 14., true, INK, Left);
        let range = if n > page {
            format!(
                "{}–{} / {}   ·   滚轮翻页",
                start + 1,
                (start + page).min(n),
                n
            )
        } else {
            format!("{} 个", n)
        };
        self.c.text(head, &range, 12., false, MUTED, Right);
        let all = rect(r.x + 8., r.y + 44., r.w - 16., 36.);
        let global = self.m.review.folder().is_none();
        if global {
            self.c.rounded(all, 6., TINT);
        }
        self.show(
            all,
            Action::Folder(None),
            MenuItem::new(
                Icon::Grid,
                "全部文件夹",
                &format!("{} 张", count(self.m.catalog.photos.len())),
                if global { JADE } else { TEXT },
            ),
        );
        let mut rows = Column::new(rect(all.x, r.y + 85., all.w, r.h - 201.), 2.);
        for (i, dir) in dirs.iter().enumerate().skip(start).take(page) {
            let row = rows.take(47.);
            let selected = self.m.review.folder() == Some(i);
            let main = rect(row.x, row.y, row.w - 81., row.h);
            self.show(
                main,
                Action::Folder(Some(i)),
                ButtonFace::new(if selected { TINT } else { 0 }, HOVER, 7.),
            );
            self.c.icon(
                rect(main.x + 8., main.y, 24., main.h),
                if selected { Icon::Check } else { Icon::Folder },
                17.,
                if selected { JADE } else { MUTED },
            );
            self.c.text(
                rect(main.x + 41., main.y + 2., main.w - 119., 23.),
                &dir.label(),
                13.,
                true,
                if selected { JADE } else { INK },
                Left,
            );
            self.c.text(
                rect(main.r() - 81., main.y + 2., 72., 23.),
                &format!("{} 张", count(dir.range.len())),
                12.,
                false,
                MUTED,
                Right,
            );
            let path = dir.path.to_string_lossy();
            let label = if estimated(&path, 11.5) > main.w - 53. {
                let mut tail = String::new();
                for c in path.chars().rev() {
                    if estimated(&tail, 11.5) > main.w - 102. {
                        break;
                    }
                    tail.insert(0, c);
                }
                format!("{}…{tail}", path.chars().take(3).collect::<String>())
            } else {
                path.into_owned()
            };
            self.c.text(
                rect(main.x + 41., main.y + 23., main.w - 49., 21.),
                &label,
                11.5,
                false,
                MUTED,
                Left,
            );
            self.show(
                rect(main.r() + 4., row.cy() - 15., 30., 30.),
                Action::Jump(i),
                IconButton::new(Icon::Next, 15.),
            );
            if n > 1 {
                let a = Action::RemoveFolder(i);
                let b = rect(row.r() - 44., row.cy() - 15., 44., 30.);
                self.show(b, a, ButtonFace::plain(6.));
                self.c.text(
                    b,
                    "移出",
                    12.,
                    false,
                    if self.hot(a) { DANGER } else { MUTED },
                    Center,
                );
            }
        }
        self.c
            .fill(rect(r.x + 16., r.b() - 116., r.w - 32., 1.), LINE);
        let row = rect(all.x, r.b() - 110., all.w, 36.);
        self.show(
            row,
            Action::Open,
            MenuItem::new(Icon::Folder, "打开文件夹…", "Ctrl + O", TEXT),
        );
        self.show(
            row.shift(0., 37.),
            Action::Add,
            MenuItem::new(Icon::AddFolder, "添加文件夹…", "Ctrl + Shift + O", TEXT),
        );
        self.c.text(
            rect(r.x + 17., r.b() - 35., r.w - 34., 24.),
            "单击只看此目录，箭头定位到首张。移出不会删除照片。",
            12.,
            false,
            MUTED,
            Left,
        );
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
            self.show(
                row,
                Action::Reveal,
                MenuItem::new(Icon::Folder, "定位到文件", "Ctrl + R", TEXT),
            );
            row.y += 37.;
        }
        self.show(
            row,
            Action::Sidecars(XmpScope::Selection),
            MenuItem::new(
                Icon::Refresh,
                "同步 XMP…",
                &format!("{} 张", count(n)),
                TEXT,
            ),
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
            self.show(
                row,
                if enabled { a } else { Action::None },
                MenuItem::new(icon, label, key, TEXT),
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
        self.show(
            rect(r.r() - 98., r.y + 37., 88., 31.),
            Action::Rate(0),
            Button::quiet("清除评分"),
        );
        let mut row = rect(r.x + 7., r.y + 76., r.w - 14., 33.);
        if single {
            self.show(
                row,
                Action::OpenPhoto,
                MenuItem::new(Icon::Viewer, "打开照片", "Enter", TEXT),
            );
            row.y += 34.;
        } else if paired {
            self.show(
                row,
                Action::Compare,
                MenuItem::new(Icon::Compare, "对照所选", "C", TEXT),
            );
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
            self.show(row, a, MenuItem::new(icon, label, key, TEXT));
            row.y += 34.;
        }
        if single {
            self.show(
                row,
                Action::ToggleInfo,
                MenuItem::new(Icon::Info, "照片信息", "I", TEXT),
            );
            row.y += 34.;
            self.show(
                row,
                Action::Reveal,
                MenuItem::new(Icon::Folder, "定位到文件", "Ctrl + R", TEXT),
            );
            row.y += 34.;
        }
        self.show(
            row,
            Action::Export(target),
            MenuItem::new(Icon::Copy, "复制所选…", "Ctrl + E", TEXT),
        );
        self.show(
            row.shift(0., 34.),
            Action::Sidecars(self.m.default_xmp_scope()),
            MenuItem::new(Icon::Refresh, "同步 XMP…", "M", TEXT),
        );
        self.c
            .fill(rect(r.x + 15., row.y + 72., r.w - 30., 1.), LINE);
        self.show(
            row.shift(0., 77.),
            Action::Delete(target),
            MenuItem::new(Icon::Trash, "移入回收站…", "Delete", DANGER),
        );
    }
}
