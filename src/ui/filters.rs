use super::*;
use crate::order::{Order, Sort};

impl Ui<'_> {
    fn filter_panel(&mut self, height: f32) -> Rect {
        let p = self.m.menu_pos;
        let y = if self.m.grid && p.y > BAR {
            BAR + 41.
        } else {
            BAR - 3.
        };
        self.popover(p.x - 163., y, 326., height)
    }

    pub(super) fn arrange(&mut self) {
        use crate::analysis::View;
        let review = &self.m.review;
        let result = !matches!(review.view(), View::All | View::Exif);
        let order = self.m.prefs.order;
        let extra = if result { 38. } else { 0. };
        let r = self.filter_panel(320. + extra);
        let left = r.x + 16.;
        let width = r.w - 32.;
        self.c.text(
            rect(left, r.y + 8., 180., 32.),
            "筛选与排序",
            14.,
            true,
            INK,
            Left,
        );
        let reset = rect(r.r() - 70., r.y + 9., 58., 30.);
        if self.m.active_filters() != 0 || order != Order::default() {
            self.button_bg(reset, Action::ResetFilters, 0, HOVER, 6.);
            self.c.text(reset, "重置", 12.5, true, ACCENT, Center);
        } else {
            self.c.text(reset, "重置", 12.5, false, DIM, Center);
        }
        if result {
            let tag = rect(left, r.y + 45., width, 31.);
            self.button_bg(tag, Action::ClearResult, TINT, HOVER, 6.);
            self.c
                .icon(rect(tag.x + 6., tag.y, 21., tag.h), Icon::Spark, 16., JADE);
            self.c.text(
                rect(tag.x + 34., tag.y, tag.w - 70., tag.h),
                review.view().title(),
                12.5,
                true,
                JADE,
                Left,
            );
            self.c.icon(
                rect(tag.r() - 28., tag.y, 20., tag.h),
                Icon::Close,
                13.,
                JADE,
            );
        }
        let y = r.y + 49. + extra;
        for (i, (flag, title, n)) in [
            (Filter::All, "全部", review.total()),
            (Filter::Picks, "保留", review.picks),
            (Filter::Rejects, "待删", review.rejects),
            (Filter::Unmarked, "未处理", review.unmarked()),
        ]
        .into_iter()
        .enumerate()
        {
            let b = rect(left + i as f32 * 75., y, 69., 58.);
            let active = review.filter == flag;
            let fg = if active { ACCENT } else { INK };
            self.button_bg(
                b,
                Action::Filter(flag),
                if active { ACCENT_BG } else { RAISED },
                HOVER,
                8.,
            );
            if active {
                self.c.outline(b, 8., alpha(ACCENT, 136), 1.);
            }
            self.c.text(
                rect(b.x, b.y + 5., b.w, 24.),
                &count(n),
                14.,
                true,
                fg,
                Center,
            );
            self.c.text(
                rect(b.x, b.y + 28., b.w, 24.),
                title,
                12.,
                false,
                if active { ACCENT } else { MUTED },
                Center,
            );
        }
        let row = rect(left, y + 69., width, 33.);
        self.c.text(row, "最低星级", 12.5, true, TEXT, Left);
        let min = review.min_rating;
        let preview = if let Action::MinRating(n) = self.m.hover {
            n
        } else {
            min
        };
        for i in 1..=5u8 {
            let b = rect(row.x + 94. + (i - 1) as f32 * 28., row.y, 28., row.h);
            self.button_bg(b, Action::MinRating(i), 0, HOVER, 5.);
            let on = i <= preview;
            self.c.icon(
                b,
                if on { Icon::Starred } else { Icon::Star },
                17.,
                if on { ACCENT } else { DIM },
            );
        }
        let any = rect(row.r() - 52., row.y + 2., 52., 29.);
        self.button_bg(
            any,
            Action::MinRating(0),
            if min == 0 { ACCENT_BG } else { 0 },
            HOVER,
            6.,
        );
        self.c.text(
            any,
            "不限",
            12.,
            min == 0,
            if min == 0 { ACCENT } else { TEXT },
            Center,
        );
        self.c.fill(rect(left, y + 113., width, 1.), LINE);
        let params = review
            .criteria()
            .map_or_else(|| "不限".into(), |q| format!("{} 项", q.active_fields()));
        let sorting = format!(
            "{} · {}",
            order.by.label(),
            if order.descending { "降序" } else { "升序" }
        );
        for (i, (action, icon, title, desc)) in [
            (Action::Parameters, Icon::Camera, "拍摄参数", params),
            (Action::Sort, Icon::Sort, "排序", sorting),
        ]
        .into_iter()
        .enumerate()
        {
            let b = rect(r.x + 8., y + 120. + i as f32 * 39., r.w - 16., 38.);
            self.menu_row(b, action, icon, title, "", TEXT);
            self.c.text(
                rect(b.x + 120., b.y, b.w - 156., b.h),
                &desc,
                12.,
                false,
                MUTED,
                Right,
            );
            self.c
                .icon(rect(b.r() - 31., b.y, 21., b.h), Icon::Next, 13., MUTED);
        }
        self.c.fill(rect(left, r.b() - 64., width, 1.), LINE);
        self.c.text(
            rect(left, r.b() - 52., 209., 37.),
            &format!(
                "符合条件 {} / {} 张",
                count(review.len()),
                count(review.bounds().len())
            ),
            12.5,
            false,
            MUTED,
            Left,
        );
        self.button(
            rect(r.r() - 93., r.b() - 49., 77., 34.),
            Action::Cancel,
            "完成",
            ACCENT,
            DARK,
        );
    }

    pub(super) fn sorting(&mut self) {
        let r = self.filter_panel(353.);
        let order = self.m.prefs.order;
        let head = rect(r.x + 8., r.y + 8., 92., 34.);
        self.button_bg(head, Action::Arrange, 0, HOVER, 6.);
        self.c
            .icon(rect(head.x, head.y, 28., 34.), Icon::Prev, 15., TEXT);
        self.c.text(
            rect(head.x + 32., head.y, 55., 34.),
            "排序",
            14.,
            true,
            INK,
            Left,
        );
        self.tool(
            rect(r.r() - 42., head.y, 32., 32.),
            Action::Cancel,
            Icon::Close,
            15.,
            false,
        );
        for (i, by) in [
            Sort::Folders,
            Sort::Name,
            Sort::Taken,
            Sort::Modified,
            Sort::Size,
            Sort::Rating,
        ]
        .into_iter()
        .enumerate()
        {
            let active = by == order.by;
            let b = rect(r.x + 9., r.y + 49. + i as f32 * 38., r.w - 18., 36.);
            let next = Order {
                by,
                descending: order.descending || by == Sort::Rating && !active,
            };
            self.button_bg(
                b,
                Action::SetOrder(next),
                if active { ACCENT_BG } else { 0 },
                HOVER,
                7.,
            );
            self.c.text(
                b.inset(13., 0.),
                by.label(),
                13.,
                active,
                if active { ACCENT } else { TEXT },
                Left,
            );
            if active {
                self.c
                    .icon(rect(b.r() - 37., b.y, 28., b.h), Icon::Check, 16., ACCENT);
            }
            if by == Sort::Taken && active && self.m.shots.len() != self.m.catalog.photos.len() {
                self.c.text(
                    rect(b.x + 113., b.y, 144., b.h),
                    "正在读取…",
                    12.,
                    false,
                    MUTED,
                    Right,
                );
            }
        }
        self.c
            .fill(rect(r.x + 16., r.b() - 67., r.w - 32., 1.), LINE);
        let group = rect(r.x + 15., r.b() - 53., r.w - 30., 38.);
        self.c.rounded(group, 8., WELL);
        for (descending, label) in [(false, "升序"), (true, "降序")] {
            let on = descending == order.descending;
            let cell = rect(
                group.x + 3. + if descending { 145. } else { 0. },
                group.y + 3.,
                145.,
                32.,
            );
            self.button_bg(
                cell,
                Action::SetOrder(Order {
                    descending,
                    ..order
                }),
                if on { ACTIVE_TAB } else { 0 },
                HOVER,
                6.,
            );
            self.c
                .text(cell, label, 12.5, on, if on { INK } else { MUTED }, Center);
        }
    }

    pub(super) fn organize(&mut self) {
        let rev = &self.m.review;
        let selected = self.m.grid && !rev.selection.is_empty();
        let r = self.popover(
            self.m.menu_pos.x - 196.,
            BAR - 3.,
            302.,
            if selected { 250. } else { 226. },
        );
        let header = rect(r.x + 17., r.y + 9., r.w - 34., 32.);
        self.c.text(header, "整理选片结果", 14., true, INK, Left);
        self.c.text(
            header,
            &format!("当前列表 · {} 张", count(rev.len())),
            12.,
            false,
            MUTED,
            Right,
        );
        let picks = rev.ids_marked(Mark::Pick).count();
        let rejects = rev.ids_marked(Mark::Reject).count();
        self.c
            .fill(rect(r.x + 16., r.y + 132., r.w - 32., 1.), LINE);
        for (dy, action, ico, label, n, fg) in [
            (
                47.,
                Action::Export(Target::Picks),
                Icon::Export,
                "导出保留照片…",
                picks,
                TEXT,
            ),
            (
                86.,
                Action::Sidecars(XmpScope::List),
                Icon::Refresh,
                "同步 XMP…",
                rev.len(),
                TEXT,
            ),
            (
                140.,
                Action::Delete(Target::Rejects),
                Icon::Trash,
                "清理待删照片…",
                rejects,
                DANGER,
            ),
        ] {
            let b = rect(r.x + 8., r.y + dy, r.w - 16., 38.);
            self.menu_row(
                b,
                if n == 0 { Action::None } else { action },
                ico,
                label,
                &format!("{} 张", count(n)),
                if n == 0 { DIM } else { fg },
            );
        }
        let note = rect(r.x + 18., r.y + 185., r.w - 36., 26.);
        if selected {
            self.c.text(
                note,
                "按当前列表处理。仅操作所选照片时，",
                12.,
                false,
                MUTED,
                Left,
            );
            self.c.text(
                note.shift(0., 21.),
                "请使用网格底部的选区栏。",
                12.,
                false,
                MUTED,
                Left,
            );
        } else {
            self.c.text(
                note,
                "仅处理当前列表，执行前可核对范围。",
                12.,
                false,
                MUTED,
                Left,
            );
        }
    }
}
