use super::*;

impl Ui<'_> {
    fn grid_toolbar(&mut self, left: f32) {
        let r = rect(left, BAR, self.l.window.w - left, 44.);
        self.c.fill(r, PANEL);
        self.c.fill(
            rect(r.x, r.b() - 1. / self.m.dpi, r.w, 1. / self.m.dpi),
            LINE,
        );
        self.size_control();
        let rev = &self.m.review;
        let scale = self.m.grid_scale_rect();
        let sort = rect(scale.x - 166., r.y + 6., 115., 32.);
        self.separator(scale.x - 42., r.cy() - 9., 18.);
        let order = self.m.prefs.order;
        self.show(
            sort,
            Action::Sort,
            ButtonFace::new(
                if self.m.modal == Modal::Sort {
                    RAISED
                } else {
                    0
                },
                HOVER,
                6.,
            ),
        );
        self.c
            .icon(rect(sort.x, sort.y, 31., sort.h), Icon::Sort, 16., TEXT);
        self.c.text(
            rect(sort.x + 31., sort.y, 66., sort.h),
            order.by.label(),
            12.5,
            false,
            TEXT,
            Left,
        );
        self.c.icon(
            rect(sort.r() - 22., sort.y, 18., sort.h),
            if order.descending {
                Icon::Down
            } else {
                Icon::Up
            },
            12.,
            MUTED,
        );
        let all = rect(sort.x - 85., sort.y, 79., sort.h);
        let checked = rev.len() == rev.selection.len() && !rev.is_empty();
        if !rev.is_empty() {
            self.show(
                all,
                if checked {
                    Action::Deselect
                } else {
                    Action::SelectAll
                },
                ButtonFace::plain(6.),
            );
        }
        self.c.text(
            all,
            if checked { "取消全选" } else { "全选" },
            12.5,
            false,
            if rev.is_empty() { DIM } else { TEXT },
            Center,
        );
        let mut x = r.x + 21.;
        if left == 0. && rev.folder().is_some() {
            self.show(
                rect(x - 8., sort.y, 32., sort.h),
                Action::Folder(None),
                IconButton::new(Icon::Prev, 16.),
            );
            x += 32.;
        }
        let total = format!("{} 张照片", count(rev.len()));
        let width = estimated(&total, 12.5) + 8.;
        self.c.text(
            rect(x, sort.y, width, sort.h),
            &total,
            12.5,
            true,
            INK,
            Left,
        );
        if self.m.active_filters() != 0 {
            x += width + 13.;
            let title = if rev.view() == crate::analysis::View::All {
                "清除筛选"
            } else {
                rev.view().title()
            };
            let chip = rect(
                x,
                sort.y + 3.,
                (estimated(title, 12.) + 42.).min(all.x - x - 5.),
                26.,
            );
            self.show(
                chip,
                Action::ResetFilters,
                ButtonFace::new(ACCENT_BG, HOVER, 6.),
            );
            self.c.text(
                rect(chip.x + 10., chip.y, chip.w - 31., chip.h),
                title,
                12.,
                true,
                ACCENT,
                Left,
            );
            self.c.icon(
                rect(chip.r() - 23., chip.y, 18., chip.h),
                Icon::Close,
                12.,
                ACCENT,
            );
        }
    }

    fn size_control(&mut self) {
        let r = self.m.grid_scale_rect();
        let y = r.cy() - 15.;
        let small = rect(r.x - 33., y, 29., 30.);
        let large = rect(r.r() + 4., y, 29., 30.);
        self.show(small, Action::GridSmaller, IconButton::new(Icon::Grid, 13.));
        self.show(large, Action::GridLarger, IconButton::new(Icon::Grid, 18.));
        if r.w > 0. {
            let pos = r.x + (self.m.prefs.grid_width - 136.) * r.w / 244.;
            self.hit(r.inset(-3., 0.), Action::ScaleGrid);
            self.c
                .rounded(rect(r.x, r.cy() - 1.25, r.w, 2.5), 1.25, LINE);
            self.c
                .rounded(rect(r.x, r.cy() - 1.25, pos - r.x, 2.5), 1.25, JADE);
            self.c.circle(
                pt(pos, r.cy()),
                if self.hot(Action::ScaleGrid) {
                    6.5
                } else {
                    5.5
                },
                JADE,
            );
        }
    }

    fn scope_row(
        &mut self,
        row: Rect,
        action: Action,
        title: &str,
        ico: Icon,
        cnt: usize,
        on: bool,
    ) {
        self.show(
            row,
            action,
            ButtonFace::new(if on { TINT } else { 0 }, if on { TINT } else { HOVER }, 6.),
        );
        let ink = if on { JADE } else { TEXT };
        let sym = match action {
            Action::Filter(Filter::Picks) => ACCENT,
            Action::Filter(Filter::Rejects) => DANGER,
            _ => ink,
        };
        self.c
            .icon(rect(row.x + 12., row.y, 18., row.h), ico, 16.5, sym);
        let num = count(cnt);
        let n = (num.len() as f32 * 7.5).max(14.);
        self.c.text(
            rect(row.x + 39., row.y, row.w - n - 57., row.h),
            title,
            13.,
            on,
            ink,
            Left,
        );
        self.c.text(
            rect(row.r() - n - 13., row.y, n + 2., row.h),
            &num,
            11.5,
            on,
            if on { ink } else { MUTED },
            Right,
        );
    }

    pub(super) fn sidebar(&mut self) {
        let side = self.m.sidebar_width();
        self.grid_toolbar(side);
        let review = &self.m.review;
        let filters = [
            (Filter::All, "全部", Icon::Image, review.total()),
            (Filter::Picks, "保留", Icon::Flag, review.picks),
            (Filter::Rejects, "待删", Icon::Reject, review.rejects),
            (
                Filter::Unmarked,
                "未处理",
                Icon::Question,
                review.unmarked(),
            ),
        ];
        let h = self.l.window.h;
        if side == 0. {
            return;
        }
        let left = rect(0., BAR, side, h - BAR);
        self.c.fill(left, PANEL);
        self.separator(left.r() - 1., left.y, left.h);
        self.c.text(
            rect(24., BAR + 15., side - 55., 27.),
            "文件夹",
            12.,
            true,
            MUTED,
            Left,
        );
        self.show(
            rect(side - 46., BAR + 13., 32., 29.),
            Action::Add,
            IconButton::new(Icon::Plus, 15.),
        );
        let mut row = rect(12., BAR + 49., side - 24., 37.);
        self.scope_row(
            row,
            Action::Folder(None),
            "所有文件夹",
            Icon::Folder,
            self.m.catalog.photos.len(),
            review.folder().is_none(),
        );
        let folders = &self.m.catalog.folders;
        let slots = self.m.folder_slots();
        let first = self
            .m
            .folder_offset
            .min(folders.len().saturating_sub(slots));
        for (i, f) in folders.iter().enumerate().skip(first).take(slots) {
            row.y += 40.;
            self.scope_row(
                row,
                Action::Folder(Some(i)),
                &f.label(),
                Icon::Folder,
                f.range.len(),
                review.folder() == Some(i),
            );
        }
        if slots < folders.len() {
            let track = slots as f32 * 40.;
            let bar = (track * slots as f32 / folders.len() as f32).max(16.);
            let y = BAR + 89. + (track - bar) * first as f32 / (folders.len() - slots) as f32;
            self.c.rounded(rect(side - 7., y, 3., bar), 1.5, DIM);
        }
        self.c
            .fill(rect(19., row.b() + 15., side - 38., 1. / self.m.dpi), LINE);
        self.c.text(
            rect(24., row.b() + 25., side - 42., 30.),
            "选片",
            12.,
            true,
            MUTED,
            Left,
        );
        let total = review.total();
        let done = review.processed();
        let label = format!("{} / {}", count(done), count(total));
        self.c.text(
            rect(61., row.b() + 25., side - 85., 30.),
            &label,
            11.,
            false,
            MUTED,
            Right,
        );
        let bar = rect(24., row.b() + 57., side - 48., 2.5);
        self.c.rounded(bar, 1.25, LINE);
        if done > 0 && total > 0 {
            self.c.rounded(
                rect(bar.x, bar.y, bar.w * done as f32 / total as f32, bar.h),
                1.25,
                JADE,
            );
        }
        row.y = row.b() + 69.;
        for (f, name, ico, n) in filters {
            self.scope_row(row, Action::Filter(f), name, ico, n, f == review.filter);
            row.y += 40.;
        }
    }

    fn selection_bar(&mut self, view: Rect) {
        let review = &self.m.review;
        let selected = &review.selection;
        let n = selected.len();
        if n == 0 {
            return;
        }
        // Keep batch actions on the selection itself. The sheet heading owns
        // select-all, and the top bar always applies to the entire visible list.
        let pair = n == 2;
        let width = if pair { 640. } else { 604. };
        let r = rect(view.cx() - width * 0.5, view.b() - 71., width, 54.);
        for (offset, opacity) in [(9., 9), (5., 14), (2., 18)] {
            self.c.rounded(
                r.shift(0., offset).inset(-offset * 0.5, -offset * 0.5),
                13. + offset * 0.5,
                alpha(SHADOW_RGB, opacity),
            );
        }
        self.hit(r, Action::None);
        self.c.rounded(r, 13., FLOATING);
        self.c.outline(r, 13., BORDER, 1.);
        let y = r.cy() - 17.;
        self.c.text(
            rect(r.x + 12., r.y, 94., r.h),
            &format!("已选 {} 张", count(n)),
            13.,
            true,
            JADE,
            Center,
        );
        self.separator(r.x + 113., r.cy() - 10., 20.);
        self.stars(rect(r.x + 126., y, 100., 34.));
        self.separator(r.x + 380., r.cy() - 10., 20.);
        if pair {
            self.show(
                rect(r.x + 389., y, 32., 34.),
                Action::Compare,
                IconButton::new(Icon::Compare, 17.),
            );
        }
        let pick = selected
            .ids
            .iter()
            .all(|&id| review.marks[id] == Mark::Pick);
        let reject = selected
            .ids
            .iter()
            .all(|&id| review.marks[id] == Mark::Reject);
        for (x, a, icon, label, active, tint, bg) in [
            (
                r.x + 236.,
                Action::Mark(Mark::Pick),
                if pick { Icon::Flagged } else { Icon::Flag },
                "保留",
                pick,
                ACCENT,
                ACCENT_BG,
            ),
            (
                r.x + 304.,
                Action::Mark(Mark::Reject),
                Icon::Reject,
                "待删",
                reject,
                DANGER,
                DANGER_BG,
            ),
            (
                r.r() - 215.,
                Action::Export(Target::Selection),
                Icon::Copy,
                "复制",
                false,
                INK,
                HOVER,
            ),
            (
                r.r() - 147.,
                Action::Delete(Target::Selection),
                Icon::Trash,
                "删除",
                false,
                DANGER,
                DANGER_BG,
            ),
        ] {
            let b = rect(x, y, 66., 34.);
            self.show(b, a, ButtonFace::new(if active { bg } else { 0 }, bg, 6.));
            let fg = if active || self.hot(a) || matches!(a, Action::Delete(_)) {
                tint
            } else {
                TEXT
            };
            self.c.icon(rect(x + 6., y, 19., 34.), icon, 16.5, fg);
            self.c
                .text(rect(x + 30., y, 32., 34.), label, 12.5, active, fg, Left);
        }
        self.show(
            rect(r.r() - 78., y, 32., 34.),
            Action::PhotoMenu,
            IconButton::new(Icon::More, 18.).selected(self.m.modal == Modal::PhotoMenu),
        );
        self.show(
            rect(r.r() - 42., y, 32., 34.),
            Action::Deselect,
            IconButton::new(Icon::Close, 15.),
        );
    }

    pub(super) fn grid(&mut self) {
        let grid = self.m.grid_layout();
        let view = grid.view;
        self.hit(view, Action::GridBackground);
        self.c.clip(view);
        let level = self.m.grid_level();
        let ids = &self.m.review.visible;
        for pos in grid.range(ids.len()) {
            let id = ids[pos];
            let r = grid.item(pos);
            let card = grid.card(pos);
            let action = Action::Tile(pos);
            let selected = self.m.review.selection.ids.contains(&id);
            let mark = self.m.review.marks[id];
            let focus = pos == self.m.review.pos;
            let hot = self.hot(action)
                || self.hot(Action::TileCheck(pos))
                || self.hot(Action::TilePick(pos));
            self.hit(card.intersection(view), action);
            self.c.rounded(card.shift(0., 1.5), 6., alpha(0x101917, 15));
            self.c
                .rounded(card, 6., if selected { TINT } else { SURFACE });
            self.c.outline(
                card,
                6.,
                if selected {
                    JADE
                } else if hot || focus {
                    DIM
                } else {
                    LINE
                },
                if selected { 1.8 } else { 1. / self.m.dpi },
            );
            let k = self.m.key(id, level);
            if let Some((key, f)) = self.m.loader.thumbnail(k) {
                let (iw, ih) = f.oriented();
                self.c.image(
                    key,
                    f,
                    r.fit(iw as f32, ih as f32),
                    3.,
                    if mark == Mark::Reject && !selected && !hot {
                        0.54
                    } else {
                        1.
                    },
                );
            } else {
                self.c.rounded(r, 3., RAISED);
                if self.m.loader.failed(k).is_some() {
                    self.c.icon(r, Icon::Image, 24., DIM)
                } else {
                    self.c.rounded(r.centered(26., 2.), 1., LINE);
                }
            }
            let rating = self.m.review.ratings[id];
            if rating > 0 && r.w >= 72. && r.h >= 50. {
                let badge = Stack(r.inset(6., 6.)).bottom_left(33., 18.);
                self.c.rounded(badge, 4., 0xc61b1a18);
                self.c.icon(
                    rect(badge.x + 3., badge.y, 13., 18.),
                    Icon::Starred,
                    12.,
                    0xffcf7d,
                );
                self.c.text(
                    rect(badge.x + 16., badge.y, 14., 18.),
                    &rating.to_string(),
                    11.,
                    true,
                    0xffedd4,
                    Center,
                );
            }
            let small = r.w < 76. || r.h < 72.;
            let wh = if small { 17. } else { 21. };
            let margin = if small { 4. } else { 8. };
            let overlay = Stack(r.inset(margin, margin));
            let check = overlay.top_left(wh, wh);
            self.hit(
                check.inset(-4., -4.).intersection(view),
                Action::TileCheck(pos),
            );
            self.c
                .rounded(check, 5., if selected { JADE } else { 0x4d0c1011 });
            self.c.outline(
                check.inset(0.5, 0.5),
                4.5,
                if selected { JADE } else { 0xeafefefe },
                1.,
            );
            if selected {
                self.c.icon(check, Icon::Check, wh * 0.72, DARK)
            }
            let badge = if small {
                overlay.bottom_right(wh, wh)
            } else {
                Stack(r.inset(7., 7.)).top_right(24., 24.)
            };
            // Keep the corner target stable between the first mouse move,
            // the hover repaint and mouse-up, even when removing a star.
            if mark != Mark::Reject {
                self.hit(
                    badge.inset(-3., -3.).intersection(view),
                    Action::TilePick(pos),
                );
            }
            if hot || mark != Mark::None || self.m.pressed == Action::TilePick(pos) {
                if mark != Mark::Reject {
                    self.c.rounded(badge, 5., 0xcc151617);
                    self.c.icon(
                        badge,
                        if mark == Mark::Pick {
                            Icon::Flagged
                        } else {
                            Icon::Flag
                        },
                        wh * 0.72,
                        if mark == Mark::Pick || self.hot(Action::TilePick(pos)) {
                            0xffcb72
                        } else {
                            0xfefefe
                        },
                    );
                } else {
                    self.badge(badge, mark);
                }
            }
            self.insight_tag(id, r, view);
            let photo = &self.m.catalog.photos[id];
            let show_tag = r.w >= 159.;
            let label = rect(r.x + 1., r.b(), r.w - if show_tag { 77. } else { 1. }, 33.);
            self.c.text(
                label,
                photo.stem(),
                if r.w < 108. { 11. } else { 12. },
                true,
                if selected { JADE } else { INK },
                Left,
            );
            if show_tag {
                let tag = if photo.jpeg.is_some() {
                    "RAW + JPG".to_owned()
                } else {
                    photo.primary.ext()
                };
                self.c.text(
                    rect(r.r() - 75., r.b(), 73., 33.),
                    &tag,
                    10.5,
                    true,
                    MUTED,
                    Right,
                );
            }
        }
        if let Some(r) = self.m.marquee {
            self.c.fill(r, alpha(JADE, 32));
            self.c.outline(r, 2., alpha(JADE, 220), 1.2);
        }
        if grid.max > 0. {
            self.hit(
                rect(view.r() - 17., view.y, 17., view.h),
                Action::GridScroll,
            );
            let hot = self.hot(Action::GridScroll) || self.m.pressed == Action::GridScroll;
            let bar = self.m.scroll_rect();
            self.c.rounded(
                if hot { bar.inset(-1., 0.) } else { bar },
                3.,
                if hot { JADE } else { alpha(MUTED, 140) },
            );
        }
        self.c.unclip();
        self.selection_bar(view);
    }
}
