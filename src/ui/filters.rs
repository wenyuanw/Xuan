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
        Popover::heading(self.c, r, "筛选与排序", "");
        let reset = rect(r.r() - 70., r.y + 9., 58., 30.);
        if self.m.active_filters() != 0 || order != Order::default() {
            self.show(reset, Action::ResetFilters, ButtonFace::plain());
            self.c.text(reset, "重置", 12.5, true, ACCENT, Center);
        } else {
            self.c.text(reset, "重置", 12.5, false, DIM, Center);
        }
        if result {
            let tag = rect(left, r.y + 45., width, 31.);
            self.show(tag, Action::ClearResult, ButtonFace::selection(true));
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
        let states = [
            (Filter::All, "全部", review.total()),
            (Filter::Picks, "保留", review.picks),
            (Filter::Rejects, "待删", review.rejects),
            (Filter::Unmarked, "未处理", review.unmarked()),
        ];
        self.tabs(
            rect(left, y, width, 58.),
            states.map(|(flag, label, n)| {
                (
                    Action::Filter(flag),
                    review.filter == flag,
                    TabContent::Count(label, count(n)),
                )
            }),
        );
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
            self.show(b, Action::MinRating(i), ButtonFace::plain());
            let on = i <= preview;
            self.c.icon(
                b,
                if on { Icon::Starred } else { Icon::Star },
                17.,
                if on { ACCENT } else { DIM },
            );
        }
        let any = rect(row.r() - 52., row.y + 2., 52., 29.);
        self.show(any, Action::MinRating(0), ButtonFace::toggle(min == 0));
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
            self.show(b, action, MenuItem::new(icon, title, "", TEXT));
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
        self.show(
            rect(r.r() - 93., r.b() - 49., 77., 34.),
            Action::Cancel,
            Button::primary("完成"),
        );
    }

    pub(super) fn sorting(&mut self) {
        let r = self.filter_panel(353.);
        let order = self.m.prefs.order;
        let head = rect(r.x + 8., r.y + 8., 92., 34.);
        self.show(head, Action::Arrange, ButtonFace::plain());
        self.c
            .icon(rect(head.x, head.y, 28., 34.), Icon::Prev, 15., TEXT);
        self.c.text(
            rect(head.x + 32., head.y, 55., 34.),
            "排序",
            MENU_TITLE_SIZE,
            true,
            INK,
            Left,
        );
        self.show(
            rect(r.r() - 42., head.y, 32., 32.),
            Action::Cancel,
            IconButton::new(Icon::Close, 16.),
        );
        let mut options = Column::new(rect(r.x + 9., r.y + 49., r.w - 18., r.h - 116.), 2.);
        for by in [
            Sort::Folders,
            Sort::Name,
            Sort::Taken,
            Sort::Modified,
            Sort::Size,
            Sort::Rating,
        ] {
            let active = by == order.by;
            let b = options.take(36.);
            let next = Order {
                by,
                descending: order.descending || by == Sort::Rating && !active,
            };
            let loading =
                by == Sort::Taken && active && self.m.shots.len() != self.m.catalog.photos.len();
            self.show(
                b,
                Action::SetOrder(next),
                MenuItem::choice(by.label(), active, if loading { "正在读取…" } else { "" }),
            );
        }
        self.c
            .fill(rect(r.x + 16., r.b() - 67., r.w - 32., 1.), LINE);
        let group = rect(r.x + 15., r.b() - 53., r.w - 30., 38.);
        self.tabs(
            group,
            [(false, Icon::Up, "升序"), (true, Icon::Down, "降序")].map(
                |(descending, icon, label)| {
                    (
                        Action::SetOrder(Order {
                            descending,
                            ..order
                        }),
                        descending == order.descending,
                        TabContent::Icon(icon, label, Some(12.5)),
                    )
                },
            ),
        );
    }

    pub(super) fn organize(&mut self) {
        let rev = &self.m.review;
        let selected = self.m.grid && !rev.selection.is_empty();
        let r = self.popover(
            self.m.menu_pos.x - 196.,
            BAR - 3.,
            302.,
            if selected { 295. } else { 271. },
        );
        Popover::heading(
            self.c,
            r,
            "整理选片结果",
            &format!("当前列表 · {} 张", count(rev.len())),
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
            self.show(
                b,
                if n == 0 { Action::None } else { action },
                MenuItem::new(ico, label, &format!("{} 张", count(n)), fg),
            );
        }
        self.c
            .fill(rect(r.x + 16., r.y + 183., r.w - 32., 1.), LINE);
        self.show(
            rect(r.x + 8., r.y + 189., r.w - 16., 38.),
            if self.m.catalog.photos.is_empty() {
                Action::None
            } else {
                Action::Duplicates(crate::model::duplicates::Command::Open)
            },
            MenuItem::new(Icon::Copy, "检测重复照片…", "选择文件夹", TEXT),
        );
        let note = rect(r.x + 18., r.y + 230., r.w - 36., 26.);
        if selected {
            self.c.text(
                note,
                "检测单独选择范围。仅操作所选照片时，",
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
                "检测可跨文件夹，其余操作按当前列表处理。",
                12.,
                false,
                MUTED,
                Left,
            );
        }
    }
}
