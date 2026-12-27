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
        self.button_bg(
            sort,
            Action::Sort,
            if self.m.modal == Modal::Sort {
                RAISED
            } else {
                0
            },
            HOVER,
            6.,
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
            self.button_bg(
                all,
                if checked {
                    Action::Deselect
                } else {
                    Action::SelectAll
                },
                0,
                HOVER,
                6.,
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
            self.tool(
                rect(x - 8., sort.y, 32., sort.h),
                Action::Folder(None),
                Icon::Prev,
                16.,
                false,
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
            self.button_bg(chip, Action::ResetFilters, 0x393026, HOVER, 6.);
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
        self.tool(small, Action::GridSmaller, Icon::Grid, 13., false);
        self.tool(large, Action::GridLarger, Icon::Grid, 18., false);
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
        self.button_bg(
            row,
            action,
            if on { TINT } else { 0 },
            if on { TINT } else { HOVER },
            6.,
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
        self.tool(
            rect(side - 46., BAR + 13., 32., 29.),
            Action::Add,
            Icon::Plus,
            15.,
            false,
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
        let selection = &self.m.review.selection;
        if selection.is_empty() {
            return;
        }
        let n = selection.len();
        let previews = view.w > 900.;
        let show_stars = view.w >= 620.;
        let w = if previews {
            684.
        } else if show_stars {
            584.
        } else {
            480.
        };
        let r = rect(view.cx() - w * 0.5, view.b() - 69., w, 53.);
        for (offset, opacity) in [(10., 8), (6., 12), (3., 17)] {
            self.c.rounded(
                r.shift(0., offset * 0.52).inset(-offset, -offset * 0.60),
                12. + offset,
                alpha(0x0f2119, opacity),
            );
        }
        self.hit(r, Action::None);
        self.c
            .rounded(r, 13., if self.m.light { 0x203e33 } else { 0x243932 });
        self.c.outline(r, 13., 0x456bb9a3, 1.);
        let y = r.y + 9.;
        self.c.text(
            rect(r.x + 18., r.y, 105., r.h),
            &format!("已选 {} 张", count(n)),
            13.,
            true,
            0xfafcfb,
            Left,
        );
        if previews {
            for (num, &id) in selection.ids.iter().take(4).enumerate() {
                let tile = rect(r.x + 112. + num as f32 * 17., r.cy() - 13., 29., 26.);
                self.c.rounded(tile.inset(-1., -1.), 5., 0x223f35);
                if let Some((key, f)) = self.m.loader.thumbnail(self.m.key(id, Level::Strip)) {
                    self.c.image(key, f, tile, 4., 1.);
                } else {
                    self.c.rounded(tile, 4., 0x36534a)
                }
            }
        }
        let line = r.r() - 371.;
        if show_stars {
            self.stars(rect(line - 101., y, 100., 35.), true);
        }
        self.c
            .fill(rect(line + 6., r.cy() - 10., 1., 20.), 0x32f3faf6);
        let all = n == self.m.review.len();
        let star = selection
            .ids
            .iter()
            .all(|&id| self.m.review.marks[id] == Mark::Pick);
        let reject = selection
            .ids
            .iter()
            .all(|&id| self.m.review.marks[id] == Mark::Reject);
        let mut x = line + 14.;
        for (a, ico, label, fg, bg) in [
            (Action::SelectAll, Icon::Select, "全选", 0xe3f4ed, all),
            (
                Action::Mark(Mark::Pick),
                if star { Icon::Flagged } else { Icon::Flag },
                "保留",
                0xffdb9e,
                star,
            ),
            (
                Action::Mark(Mark::Reject),
                Icon::Reject,
                "待删",
                0xf5f8f6,
                reject,
            ),
            (
                Action::Export(Target::Selection),
                Icon::Copy,
                "复制",
                0xf5f8f6,
                false,
            ),
            (
                Action::Delete(Target::Selection),
                Icon::Trash,
                "删除",
                0xffb9b0,
                false,
            ),
        ] {
            let b = rect(x, y, 61., 35.);
            self.hit(b, a);
            if self.hot(a) || bg || self.m.pressed == a {
                self.c.rounded(
                    b,
                    6.,
                    if self.m.pressed == a {
                        0x557364
                    } else {
                        0x3b594c
                    },
                );
            }
            self.c.icon(rect(x + 6., y, 17., b.h), ico, 15.5, fg);
            self.c
                .text(rect(x + 27., y, 32., b.h), label, 12., true, fg, Left);
            x += 62.;
        }
        let clear = rect(r.r() - 39., y + 1., 32., 32.);
        self.hit(clear, Action::Deselect);
        if self.hot(Action::Deselect) {
            self.c.rounded(clear, 6., 0x3b594c)
        }
        self.c.icon(clear, Icon::Close, 15., 0xd9ebe4);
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
                let badge = rect(r.x + 6., r.b() - 24., 33., 18.);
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
            let check = rect(r.x + margin, r.y + margin, wh, wh);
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
                rect(r.r() - wh - margin, r.b() - wh - margin, wh, wh)
            } else {
                rect(r.r() - 31., r.y + 7., 24., 24.)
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
