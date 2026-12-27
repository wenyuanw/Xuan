use super::*;

impl Ui<'_> {
    pub(super) fn badge(&mut self, r: Rect, mark: Mark) {
        match mark {
            Mark::Pick => {
                self.c.rounded(r, 4.5, ACCENT);
                self.c.icon(r, Icon::Starred, r.w * 0.66, 0x3a2712);
            }
            Mark::Reject => {
                self.c.rounded(r, 4.5, 0xe0a33f43);
                self.c.icon(r, Icon::Close, r.w * 0.7, 0xfefefe);
            }
            Mark::None => {}
        }
    }

    fn miniature(&mut self, pos: usize, r: Rect, grid: bool) {
        let id = self.m.review.visible[pos];
        let key = self.m.key(
            id,
            if grid {
                self.m.grid_level()
            } else {
                Level::Strip
            },
        );
        let focused = pos == self.m.review.pos;
        let selected = if grid {
            self.m.review.selection.ids.contains(&id)
        } else {
            focused
        };
        let mark = self.m.review.marks[id];
        let action = if grid {
            Action::Tile(pos)
        } else {
            Action::Thumb(pos)
        };
        let hot =
            self.hot(action) || self.hot(Action::TilePick(pos)) || self.hot(Action::TileCheck(pos));
        let radius = if grid { 7. } else { 5. };
        let opacity = if mark == Mark::Reject && !selected && !hot {
            0.48
        } else if selected || hot || grid {
            1.
        } else {
            0.79
        };
        self.c.rounded(r, radius, 0x24252a);
        if let Some((k, f)) = self.m.loader.thumbnail(key) {
            let (iw, ih) = f.oriented();
            let dest = if ih > iw || grid {
                r.fit(iw as f32, ih as f32)
            } else {
                r
            };
            self.c.image(k, f, dest, radius, opacity);
        } else if self.m.loader.failed(key).is_some() {
            self.c
                .icon(r, Icon::Image, if grid { 28. } else { 19. }, DIM);
        } else {
            self.c
                .rounded(r.centered(if grid { 38. } else { 20. }, 2.), 1., 0x383940);
        }
        self.c.outline(r.inset(0.5, 0.5), radius, 0x14ffffff, 1.);
        if selected {
            self.c.outline(
                r.inset(-2.5, -2.5),
                radius + 2.5,
                if grid { JADE } else { ORANGE },
                2.,
            );
        } else if hot || (grid && focused && self.m.review.selection.is_empty()) {
            self.c
                .outline(r.inset(-2., -2.), radius + 2., 0xace4e5e8, 1.5);
        }
        if grid && hot && mark != Mark::Pick {
            let fav = rect(r.x + 8., r.y + 8., 27., 27.);
            self.c.rounded(fav, 6., 0xdb121317);
            self.c.icon(
                fav,
                Icon::Star,
                17.,
                if self.hot(Action::TilePick(pos)) {
                    ACCENT
                } else {
                    INK
                },
            );
            if mark == Mark::Reject {
                self.badge(rect(r.x + 8., r.b() - 30., 22., 22.), mark);
            }
        } else {
            self.badge(
                if grid {
                    rect(r.x + 8., r.y + 8., 25., 25.)
                } else {
                    rect(r.x + 5., r.y + 5., 17., 17.)
                },
                mark,
            );
        }
        if grid && (selected || hot || !self.m.review.selection.is_empty()) {
            let check = rect(r.r() - 31., r.y + 9., 22., 22.);
            self.c
                .rounded(check, 6., if selected { ACCENT } else { 0x920d1219 });
            self.c.outline(
                check.inset(0.5, 0.5),
                5.5,
                if selected || self.hot(Action::TileCheck(pos)) {
                    ACCENT
                } else {
                    0xdafefefe
                },
                1.4,
            );
            if selected {
                self.c.icon(check, Icon::Check, 16., DARK);
            }
        }
    }

    pub(super) fn filmstrip(&mut self) {
        let r = self.l.strip;
        self.c.fill(r, PANEL);
        self.c.fill(rect(r.x, r.y, r.w, 1. / self.m.dpi), LINE);
        self.c.clip(r);
        let n = self.m.review.len();
        for pos in self.l.strip_range(self.m.strip_offset, n) {
            let cell = self.l.strip_item(pos, self.m.strip_offset);
            if cell.x > r.r() || cell.r() < 0. {
                continue;
            }
            self.hit(cell.inset(-3., -4.), Action::Thumb(pos));
            self.miniature(pos, cell, false);
        }
        if self.l.strip_max(n) > 0. {
            let handle = self.m.scrub_rect();
            self.c
                .rounded(rect(RAIL, handle.y, r.w - RAIL * 2., 3.), 1.5, 0x292a2e);
            self.hit(
                rect(RAIL - 3., handle.y - 5., r.w - RAIL * 2. + 6., 14.),
                Action::Scrub,
            );
            let hot = self.hot(Action::Scrub) || self.m.pressed == Action::Scrub;
            self.c.rounded(
                if hot { handle.inset(0., -1.) } else { handle },
                2.5,
                if hot { ACCENT } else { 0x686a71 },
            );
        }
        self.c.unclip();
    }

    pub(super) fn grid(&mut self) {
        let grid = self.m.grid_layout();
        let view = grid.view;
        let y = self.l.header.b() + 10.;
        let selection = &self.m.review.selection;
        let n = selection.len();
        if n > 0 {
            self.c.text(
                rect(RAIL, y, 144., 33.),
                &format!("选中 {} 张", count(n)),
                15.,
                true,
                INK,
                Left,
            );
            let offset = 64. + count(n).len() as f32 * 9.;
            self.tool(
                rect(RAIL + offset, y + 1., 30., 30.),
                Action::Deselect,
                Icon::Close,
                15.,
                false,
            );
            self.button(
                rect(RAIL + offset + 36., y + 1., 51., 30.),
                Action::SelectAll,
                "全选",
                0,
                MUTED,
            );
            let all_star = selection
                .ids
                .iter()
                .all(|&i| self.m.review.marks[i] == Mark::Pick);
            let all_reject = selection
                .ids
                .iter()
                .all(|&i| self.m.review.marks[i] == Mark::Reject);
            let w = if view.w < 935. { 75. } else { 88. };
            let left = ((view.w - 4. * (w + 7.) + 7.) * 0.5).max(229.);
            for (i, (a, icon, text, fg, bg)) in [
                (
                    Action::Mark(Mark::Pick),
                    if all_star { Icon::Starred } else { Icon::Star },
                    "星标",
                    if all_star { ACCENT } else { INK },
                    if all_star { 0x433427 } else { RAISED },
                ),
                (
                    Action::Mark(Mark::Reject),
                    Icon::Reject,
                    "待删",
                    if all_reject { DANGER } else { INK },
                    if all_reject { 0x432c30 } else { RAISED },
                ),
                (
                    Action::Export(Target::Selection),
                    Icon::Copy,
                    "复制",
                    INK,
                    RAISED,
                ),
                (
                    Action::Delete(Target::Selection),
                    Icon::Trash,
                    "删除",
                    DANGER,
                    0x432c30,
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let cell = rect(left + (w + 7.) * i as f32, y, w, 32.);
                self.button_bg(cell, a, bg, if i == 3 { 0x472d32 } else { HOVER }, 7.);
                self.c
                    .icon(rect(cell.cx() - 26., y, 20., 32.), icon, 16., fg);
                self.c
                    .text(rect(cell.cx() + 1., y, 32., 32.), text, 13., true, fg, Left);
            }
        } else {
            let title = match self.m.review.filter {
                Filter::All => "全部照片",
                Filter::Picks => "星标照片",
                Filter::Rejects => "待删照片",
            };
            self.c
                .text(rect(RAIL, y, 78., 34.), title, 15.5, true, INK, Left);
            let total = count(self.m.review.len());
            self.c.text(
                rect(RAIL + 77., y, 112., 34.),
                &format!("{total} 张"),
                13.,
                false,
                MUTED,
                Left,
            );
            self.button(
                rect(RAIL + 111. + total.len() as f32 * 8., y + 1., 51., 30.),
                Action::SelectAll,
                "全选",
                0,
                TEXT,
            );
            if view.w > 955. {
                self.c.text(
                    rect(view.cx() - 180., y, 360., 32.),
                    "拖动框选     Ctrl 多选     Shift 连选",
                    12.,
                    false,
                    MUTED,
                    Center,
                );
            }
        }
        let right = view.r() - RAIL;
        self.tool(
            rect(right - 32., y, 32., 32.),
            Action::GridLarger,
            Icon::Plus,
            18.,
            false,
        );
        self.tool(
            rect(right - 102., y, 32., 32.),
            Action::GridSmaller,
            Icon::Minus,
            18.,
            false,
        );
        self.c
            .icon(rect(right - 67., y, 32., 32.), Icon::Grid, 17., MUTED);
        if n == 0 && self.m.review.filter != Filter::All {
            let pick = self.m.review.filter == Filter::Picks;
            let button = rect(right - 242., y, 120., 32.);
            let color = if pick { ACCENT } else { DANGER };
            self.button_bg(
                button,
                if pick {
                    Action::Export(Target::Picks)
                } else {
                    Action::Delete(Target::Rejects)
                },
                RAISED,
                HOVER,
                7.,
            );
            self.c.icon(
                rect(button.x + 17., y, 19., 32.),
                if pick { Icon::Export } else { Icon::Trash },
                17.,
                color,
            );
            self.c.text(
                rect(button.x + 44., y, 75., 32.),
                if pick { "导出星标" } else { "清理待删" },
                13.,
                true,
                color,
                Left,
            );
        }
        self.hit(view, Action::GridBackground);
        self.c.clip(view);
        for pos in grid.range(self.m.review.len()) {
            let r = grid.item(pos);
            if r.b() + 30. < view.y || r.y > view.b() {
                continue;
            }
            let full = rect(r.x - 3., r.y - 3., r.w + 6., r.h + 32.).intersection(view);
            self.hit(full, Action::Tile(pos));
            self.hit(
                rect(r.x + 4., r.y + 4., 35., 35.).intersection(view),
                Action::TilePick(pos),
            );
            self.hit(
                rect(r.r() - 39., r.y + 2., 37., 37.).intersection(view),
                Action::TileCheck(pos),
            );
            self.miniature(pos, r, true);
            let photo = &self.m.catalog.photos[self.m.review.visible[pos]];
            let multi = self.m.catalog.folders.len() > 1;
            let source = self
                .m
                .catalog
                .folder_index(self.m.review.visible[pos])
                .unwrap_or(0);
            let tag = if multi {
                format!(
                    "{} · {}",
                    source + 1,
                    self.m.catalog.folders[source].label()
                )
            } else if photo.jpeg.is_some() {
                format!("{} + JPG", photo.primary.ext())
            } else {
                photo.primary.ext()
            };
            let selected = selection.ids.contains(&self.m.review.visible[pos]);
            let hot = selected || self.m.review.pos == pos || self.hot(Action::Tile(pos));
            let y = r.b() + 5.;
            let show = r.w > 156.;
            let label_w = if multi { (r.w * 0.48).min(130.) } else { 72. };
            let name = rect(
                r.x + 1.,
                y,
                if show { r.w - label_w - 4. } else { r.w - 2. },
                25.,
            );
            let label = if multi && !show {
                format!("{}  ·  {}", source + 1, photo.stem())
            } else {
                photo.stem().to_string()
            };
            self.c.text(
                name,
                &label,
                12.5,
                true,
                if selected {
                    ACCENT
                } else if hot {
                    INK
                } else {
                    TEXT
                },
                Left,
            );
            if show {
                self.c.text(
                    rect(r.r() - label_w, y, label_w - 1., 25.),
                    &tag,
                    10.5,
                    true,
                    DIM,
                    Right,
                );
            }
        }
        if let Some(r) = self.m.marquee {
            self.c.fill(r, alpha(ACCENT, 32));
            self.c.outline(r, 2., alpha(ACCENT, 220), 1.2);
        }
        if grid.max > 0. {
            self.hit(
                rect(view.r() - 17., view.y, 17., view.h),
                Action::GridScroll,
            );
            let hot = self.m.pressed == Action::GridScroll || self.hot(Action::GridScroll);
            let handle = self.m.scroll_rect();
            self.c.rounded(
                if hot { handle.inset(-1.5, 0.) } else { handle },
                3.5,
                if hot { ACCENT } else { 0x6b6d73 },
            );
        }
        self.c.unclip();
    }
}
