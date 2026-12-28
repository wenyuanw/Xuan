use super::*;
use crate::model::duplicates::{Command as C, Decision, Group, Overlay, Pane, Totals, page_range};
use std::sync::atomic::Ordering;

const FOOT: f32 = 42.;
fn cmd(c: C) -> Action {
    Action::Duplicates(c)
}
fn enabled(c: C, on: bool) -> Action {
    if on { cmd(c) } else { Action::None }
}

fn compact_path(path: &str, width: f32) -> String {
    if estimated(path, 12.) <= width {
        return path.to_owned();
    }
    let mut tail = String::new();
    let mut left = width - 50.;
    for ch in path.chars().rev() {
        left -= if ch.is_ascii() { 7.4 } else { 12. };
        if left < 0. {
            break;
        }
        tail.insert(0, ch);
    }
    format!("{}…{tail}", path.chars().take(3).collect::<String>())
}

impl Ui<'_> {
    pub(super) fn duplicate_panel(&mut self) {
        let d = &self.m.duplicates;
        let win = self.l.window;
        if d.ready {
            self.hits.popover(win);
            self.duplicate_header();
            if d.groups.is_empty() {
                self.copy_message(
                    "未发现重复照片",
                    "所选范围内没有可确认的完全相同照片。",
                    "调整检测范围",
                    C::Setup,
                );
            } else {
                match d.pane {
                    Pane::Single => self.single_group(),
                    Pane::Bulk | Pane::Marked => self.duplicate_list(),
                    Pane::Complete => {
                        let n = d
                            .groups
                            .iter()
                            .filter(|g| g.status == Decision::Skipped)
                            .count();
                        let t = d.totals(|g| g.status == Decision::Applied);
                        self.copy_message(
                            &format!("{} 组已复核", d.groups.len()),
                            &format!(
                                "已跳过 {n} 组，标记待删 {} 份 · {} 个文件 · {}",
                                t.copies,
                                t.files,
                                bytes(t.size)
                            ),
                            if t.copies > 0 {
                                "查看本次待删"
                            } else {
                                "返回复核"
                            },
                            if t.copies > 0 { C::Marked } else { C::Single },
                        );
                    }
                }
            }
            let footer = rect(0., win.h - FOOT, win.w, FOOT);
            self.c.fill(footer, SURFACE);
            self.c.fill(rect(0., footer.y, win.w, 1.), LINE);
            let note = if d.skipped == 0 {
                "仅更新标记，原文件留在原处".to_owned()
            } else {
                format!("跳过 {} 份无法读取、已变化或重复引用的照片", d.skipped)
            };
            self.c
                .text(footer.inset(17., 0.), &note, 12., false, MUTED, Left);
            let t = d.totals(|g| g.status == Decision::Applied);
            if d.can_undo() {
                self.show(
                    rect(win.w - 356., footer.y + 5., 115., 32.),
                    cmd(C::Undo),
                    Button::quiet("撤销   Ctrl + Z"),
                );
            }
            let label = if t.copies == 0 {
                "本次待删 0 份".into()
            } else {
                format!("本次待删 {} 份 · {}  ›", count(t.copies), bytes(t.size))
            };
            let b = rect(win.w - 233., footer.y + 5., 222., 32.);
            self.show(
                b,
                enabled(C::Marked, t.copies > 0 && d.pane != Pane::Marked),
                ButtonFace::plain(),
            );
            self.c.text(
                b.inset(8., 0.),
                &label,
                12.5,
                true,
                if t.copies == 0 { MUTED } else { INK },
                Right,
            );
        }
        if d.overlay != Overlay::None {
            self.hits.clear();
            self.hits.popover(win);
            self.copy_overlay();
        }
        if self.m.tip_visible {
            self.copy_tooltip();
        }
    }

    fn copy_tooltip(&mut self) {
        let catalog = &self.m.catalog;
        let path = match self.m.hover {
            Action::Duplicates(C::Keep(id)) => &catalog.photos[id].primary.path,
            Action::Duplicates(C::ToggleFolder(i) | C::Prefer(Some(i))) => &catalog.folders[i].path,
            _ => return self.tip(),
        };
        let Some(hit) = self
            .hits
            .regions()
            .iter()
            .find(|h| h.action == self.m.hover && h.rect.contains(self.m.pointer))
        else {
            return;
        };
        let label = path.to_string_lossy();
        let win = self.l.window;
        if estimated(&label, 12.) < win.w - 82. {
            Tooltip::draw(self.c, win, hit.rect, &label);
            return;
        }
        // Keep differing parent directories visible even when the two paths
        // share the same leaf name and the same elided portion in the card.
        let mut rows = vec![String::new()];
        let mut width = 0.;
        for ch in label.chars() {
            let size = if ch.is_ascii() { 8. } else { 13. };
            if width + size > win.w - 100. {
                rows.push(String::new());
                width = 0.;
            }
            rows.last_mut().unwrap().push(ch);
            width += size;
        }
        let h = rows.len() as f32 * 21. + 16.;
        let y = if hit.rect.y > h + 12. {
            hit.rect.y - h - 6.
        } else {
            hit.rect.b() + 6.
        };
        let panel = rect(26., y.min(win.h - h - 4.).max(4.), win.w - 52., h);
        Tooltip::panel(self.c, panel);
        for (i, line) in rows.iter().enumerate() {
            self.c.text(
                rect(
                    panel.x + 13.,
                    panel.y + 8. + i as f32 * 21.,
                    panel.w - 26.,
                    21.,
                ),
                line,
                12.,
                false,
                INK,
                Left,
            );
        }
    }

    fn copy_message(&mut self, title: &str, detail: &str, label: &str, action: C) {
        let w = self.l.window;
        let y = w.cy() - 40.;
        self.c
            .icon(rect(0., y - 43., w.w, 36.), Icon::Check, 28., JADE);
        self.c
            .text(rect(0., y, w.w, 38.), title, 21., true, INK, Center);
        self.c.text(
            rect(0., y + 44., w.w, 28.),
            detail,
            14.,
            false,
            TEXT,
            Center,
        );
        self.show(
            rect(w.cx() - 77., y + 95., 154., 37.),
            cmd(action),
            Button::primary(label),
        );
    }

    fn duplicate_header(&mut self) {
        let r = self.l.header;
        self.c.fill(r, PANEL);
        self.c.fill(rect(0., r.b() - 1., r.w, 1.), LINE);
        self.hit(r, Action::Header);
        self.hits.begin_focus();
        self.c.brand(pt(29., r.cy()), 25.);
        self.separator(55., r.cy() - 9., 18.);
        let back = rect(66., r.cy() - 16., 73., 32.);
        self.show(back, cmd(C::Back), ButtonFace::plain());
        self.c
            .icon(rect(back.x, back.y, 26., 32.), Icon::Prev, 15., MUTED);
        let marked = self.m.duplicates.pane == Pane::Marked;
        self.c.text(
            rect(92., back.y, 47., 32.),
            if marked { "复核" } else { "相册" },
            13.,
            false,
            TEXT,
            Left,
        );
        self.c.text(
            rect(149., 0., 134., r.h),
            if marked {
                "本次待删"
            } else {
                "重复照片"
            },
            16.,
            true,
            INK,
            Left,
        );
        let bulk = self.m.duplicates.pane == Pane::Bulk;
        self.tabs(
            r.centered(220., 36.),
            [
                (
                    cmd(C::Single),
                    !bulk,
                    TabContent::Icon(Icon::Viewer, "逐组复核", Some(13.)),
                ),
                (
                    cmd(C::Bulk),
                    bulk,
                    TabContent::Icon(Icon::Select, "批量处理", Some(13.)),
                ),
            ],
        );
        let sx = self.window_controls(r);
        let end = sx - 18.;
        self.show(
            rect(end - 32., r.cy() - 16., 32., 32.),
            cmd(C::Help),
            IconButton::new(Icon::Info, 17.),
        );
        self.show(
            rect(end - 68., r.cy() - 16., 32., 32.),
            cmd(C::Theme),
            IconButton::new(Icon::Contrast, 17.),
        );
        let b = rect(end - 162., r.cy() - 16., 90., 32.);
        self.show(b, cmd(C::Setup), ButtonFace::plain());
        self.c
            .icon(rect(b.x, b.y, 28., b.h), Icon::Refresh, 15., TEXT);
        self.c.text(
            rect(b.x + 28., b.y, 62., b.h),
            "重新检测",
            13.,
            false,
            TEXT,
            Left,
        );
    }

    fn copy_image(&mut self, id: usize, r: Rect, large: bool) {
        let key = self.m.key(id, Level::Fast);
        let image = if large {
            self.m.loader.best(key)
        } else {
            self.m.loader.thumbnail(key)
        };
        self.c.rounded(r, 5., WELL);
        if let Some((k, f)) = image {
            if large {
                let (w, h) = f.oriented();
                let mut dst = r.fit(w as f32, h as f32);
                if self.m.duplicates.overlay == Overlay::Preview && self.m.duplicates.zoomed {
                    let p = self.m.pointer;
                    let x = ((p.x - dst.x) / dst.w).clamp(0., 1.);
                    let y = ((p.y - dst.y) / dst.h).clamp(0., 1.);
                    dst = rect(dst.x - dst.w * x, dst.y - dst.h * y, dst.w * 2., dst.h * 2.);
                }
                self.c.clip(r);
                self.c.image(k, f, dst, 0., 1.);
                self.c.unclip();
            } else {
                self.c.image(k, f, r, 5., 1.);
            }
        } else if large {
            self.c.text(
                r,
                if self.m.loader.failed(key).is_some() {
                    "无法显示预览"
                } else {
                    "正在加载预览…"
                },
                13.,
                false,
                MUTED,
                Center,
            );
        } else {
            self.c.icon(r, Icon::Image, 18., DIM)
        }
    }

    fn copy_pager(&mut self, area: Rect, at: usize, len: usize, step: fn(isize) -> C) {
        let edge = area.h.min(30.);
        self.show(
            rect(area.x, area.y, edge, area.h),
            enabled(step(-1), at > 0),
            IconButton::new(Icon::Prev, 15.),
        );
        self.c.text(
            area.inset(edge, 0.),
            &format!("{} / {}", at + 1, len),
            12.,
            false,
            TEXT,
            Center,
        );
        self.show(
            rect(area.r() - edge, area.y, edge, area.h),
            enabled(step(1), at + 1 < len),
            IconButton::new(Icon::Next, 15.),
        );
    }

    fn single_group(&mut self) {
        let d = &self.m.duplicates;
        let Some(g) = d.group() else { return };
        let win = self.l.window;
        let rail = (win.h * 0.19).clamp(100., 142.);
        let split = win.w - self.m.duplicate_sidebar();
        let bottom = win.h - FOOT - rail;
        let main = rect(14., BAR + 14., split - 28., bottom - BAR - 55.);
        self.copy_image(g.keep, main, true);
        self.hit(main, cmd(C::Preview));
        let meta = rect(14., main.b(), main.w, 41.);
        let p = &self.m.catalog.photos[g.keep];
        let mut values = Vec::new();
        if let Some((_, frame)) = self.m.loader.best(self.m.key(g.keep, Level::Fast)) {
            if !frame.info.camera.is_empty() {
                values.push(frame.info.camera.clone())
            }
            let (w, h) = frame.info.oriented();
            if w > 0 && h > 0 {
                values.push(format!("{w} × {h}"))
            }
        }
        values.push(if g.paired {
            "RAW + JPG".into()
        } else {
            p.primary.ext()
        });
        values.push(bytes(g.size));
        self.c
            .icon(rect(meta.x, meta.y, 18., meta.h), Icon::Camera, 16., MUTED);
        self.c.text(
            rect(meta.x + 26., meta.y, meta.w - 66., meta.h),
            &values.join("   ·   "),
            12.,
            false,
            MUTED,
            Left,
        );
        self.show(
            rect(meta.r() - 32., meta.cy() - 16., 32., 32.),
            cmd(C::Preview),
            IconButton::new(Icon::PhotoFull, 17.),
        );
        self.copy_choices(rect(split, BAR, win.w - split, bottom - BAR), g);
        let bar = rect(0., bottom, win.w, rail);
        self.c.fill(bar, PANEL);
        self.c.fill(rect(0., bottom, win.w, 1.), LINE);
        let t = d.totals(|_| true);
        self.c.text(
            rect(16., bottom + 3., win.w - 190., 34.),
            &format!(
                "{} 组重复照片    ·    {} 份可标记副本    ·    共 {}",
                count(d.groups.len()),
                count(t.copies),
                bytes(t.size)
            ),
            13.,
            true,
            TEXT,
            Left,
        );
        self.copy_pager(
            rect(win.w - 159., bottom + 4., 150., 30.),
            d.current,
            d.groups.len(),
            C::Step,
        );
        let slice = self.m.duplicate_strip();
        let stride = ((win.w - 24.) / slice.len() as f32).min(146.);
        for (i, index) in slice.enumerate() {
            let item = &d.groups[index];
            let r = rect(
                16. + i as f32 * stride,
                bottom + 41.,
                stride - 9.,
                rail - 54.,
            );
            self.copy_image(item.keep, r, false);
            let action = cmd(C::Group(index));
            self.hit(r, action);
            if index == d.current || self.hot(action) {
                self.c.outline(
                    r.inset(-2., -2.),
                    7.,
                    if index == d.current { ORANGE } else { MUTED },
                    2.,
                );
            }
            let badge = rect(r.r() - 43., r.b() - 23., 39., 19.);
            self.c.rounded(badge, PHOTO_BADGE_RADIUS, PHOTO_BADGE);
            self.c.icon(
                rect(badge.x + 2., badge.y, 15., 19.),
                Icon::Copy,
                12.,
                PHOTO_INK,
            );
            self.c.text(
                rect(badge.x + 16., badge.y, 22., 19.),
                &item.ids.len().to_string(),
                11.,
                true,
                PHOTO_INK,
                Center,
            );
            if !item.pending() {
                let check = rect(r.x + 4., r.y + 4., 21., 21.);
                self.c.rounded(
                    check,
                    4.,
                    if item.status == Decision::Applied {
                        JADE
                    } else {
                        RAISED
                    },
                );
                self.c.icon(
                    check,
                    if item.status == Decision::Applied {
                        Icon::Check
                    } else {
                        Icon::Next
                    },
                    14.,
                    if item.status == Decision::Applied {
                        DARK
                    } else {
                        TEXT
                    },
                );
            }
        }
    }

    fn copy_choices(&mut self, panel: Rect, g: &Group) {
        let d = &self.m.duplicates;
        self.c.fill(panel, PANEL);
        self.separator(panel.x, panel.y, panel.h);
        let compact = panel.h < 382.;
        let r = panel.inset(
            if compact { 13. } else { 19. },
            if compact { 10. } else { 18. },
        );
        let title = match g.status {
            Decision::Skipped => "已跳过本组".into(),
            Decision::Applied => format!("已标记 {} 份待删", g.extras()),
            _ if !g.protected.is_empty() => "已保护原有选择".into(),
            _ => "保留哪一份？".into(),
        };
        self.c
            .text(rect(r.x, r.y, r.w, 27.), &title, 18., true, INK, Left);
        if g.ids.len() > 3 {
            self.copy_pager(
                rect(r.r() - 119., r.y, 119., 27.),
                d.members / 3,
                g.ids.len().div_ceil(3),
                C::Members,
            );
        }
        let note = if g.paired {
            "RAW 和 JPG 均相同"
        } else {
            "文件内容完全相同"
        };
        let size = bytes(g.extras() as u64 * g.size);
        let sum = match g.status {
            Decision::Skipped => "全部保留".into(),
            Decision::Applied => format!("已标记 {size}"),
            Decision::Pending => format!("可节省 {size}"),
        };
        self.c
            .icon(rect(r.x, r.y + 29., 17., 22.), Icon::Check, 15., JADE);
        self.c.text(
            rect(r.x + 21., r.y + 29., r.w - 21., 22.),
            &format!("{note}  ·  {sum}"),
            12.,
            false,
            JADE,
            Left,
        );
        let y = r.b() - 35.;
        let tip = if !g.protected.is_empty() {
            "已评分或标为保留的照片不会被标为待删"
        } else if g.paired {
            "每份包含 RAW 和 JPG，将一起标记"
        } else {
            ""
        };
        let top = r.y + 57.;
        let end = y - if tip.is_empty() { 10. } else { 30. };
        let range = page_range(d.members, g.ids.len(), 3);
        let h = ((end - top + 7.) / range.len() as f32).min(85.);
        let base = (top + end - h * range.len() as f32 + 7.) / 2.;
        for (i, index) in range.enumerate() {
            let id = g.ids[index];
            let p = &self.m.catalog.photos[id];
            let protected = g.protected.binary_search(&id).is_ok();
            let kept = (id == g.keep || protected) && g.status != Decision::Skipped;
            let rejected = g.status == Decision::Applied && !kept;
            let item = rect(r.x, base + i as f32 * h, r.w, h - 7.);
            let a = enabled(C::Keep(id), g.pending() && g.protected.is_empty());
            if a != Action::None {
                self.hit(item, a)
            }
            Card::Photo.draw(self.c, item, kept, self.hot(a));
            let dot = pt(item.x + 20., item.cy());
            if rejected {
                self.c.icon(
                    item.centered(17., 17.).shift(dot.x - item.cx(), 0.),
                    Icon::Reject,
                    16.,
                    DANGER,
                );
            } else if g.status != Decision::Skipped {
                self.c.ring(dot, 7., if kept { JADE } else { DIM }, 1.3);
                if kept {
                    self.c.circle(dot, 4., JADE)
                }
            }
            let color = if rejected { DANGER } else { JADE };
            let flag = if kept {
                "保留"
            } else if rejected {
                "待删"
            } else {
                ""
            };
            let rating = self.m.review.ratings[id];
            let suffix = if rating > 0 {
                format!("★ {rating}  {flag}")
            } else {
                flag.to_owned()
            };
            let reserved = if rating > 0 {
                81.
            } else if kept || rejected {
                50.
            } else {
                11.
            };
            let label = if p.jpeg.is_some() {
                format!("{} · RAW + JPG", p.stem())
            } else {
                p.primary.name().to_owned()
            };
            self.c.text(
                rect(item.x + 37., item.cy() - 21., item.w - 37. - reserved, 22.),
                &label,
                13.5,
                true,
                INK,
                Left,
            );
            self.c.text(
                rect(item.r() - reserved, item.cy() - 21., reserved - 9., 22.),
                &suffix,
                12.,
                true,
                color,
                Right,
            );
            let path = self.m.catalog.folders[self.m.catalog.folder_index(id).unwrap()]
                .path
                .to_string_lossy();
            self.c.icon(
                rect(item.x + 37., item.cy() + 2., 15., 20.),
                Icon::Folder,
                13.,
                MUTED,
            );
            self.c.text(
                rect(item.x + 57., item.cy() + 2., item.w - 66., 20.),
                &compact_path(&path, item.w - 66.),
                12.,
                false,
                TEXT,
                Left,
            );
        }
        self.c
            .text(rect(r.x, y - 28., r.w, 22.), tip, 11.8, false, MUTED, Left);
        let left = rect(r.x, y, 96., 35.);
        let right = rect(left.r() + 9., y, r.w - 105., 35.);
        if g.pending() {
            self.show(left, cmd(C::Skip), Button::secondary("跳过本组"));
            let label = if g.extras() == 0 {
                "全部已保护".into()
            } else {
                format!("将其余 {} 份标为待删", g.extras())
            };
            self.show(
                right,
                enabled(C::Apply, g.extras() > 0),
                Button::primary(&label),
            );
        } else {
            self.show(left, cmd(C::Reopen), Button::secondary("重新选择"));
            self.show(right, cmd(C::Continue), Button::primary("继续复核"));
        }
    }
    fn copy_check(&mut self, r: Rect, on: bool, a: Action) {
        self.show(r, a, ButtonFace::plain());
        let check = if a == Action::None {
            CheckBox::Disabled
        } else if self.hot(a) {
            CheckBox::Focused
        } else {
            CheckBox::Normal
        };
        check.draw(self.c, r.centered(17., 17.), on);
    }

    fn duplicate_list(&mut self) {
        let d = &self.m.duplicates;
        let win = self.l.window;
        let marked = d.pane == Pane::Marked;
        let slots = self.m.duplicate_slots();
        let approved = d.totals(|g| g.status == Decision::Applied);
        let n = if marked {
            approved.copies
        } else {
            d.groups.len()
        };
        let slice = page_range(d.page, n, slots);
        let top = rect(17., BAR + 9., win.w - 34., 37.);
        let eligible = |g: &&Group| g.pending() && g.extras() > 0;
        let selectable = d.groups.iter().filter(eligible).count();
        let selected = d.groups.iter().filter(|g| g.selected).count();
        if marked {
            self.c.text(
                top,
                &format!(
                    "本次已标记 {} 份 · {} 个文件 · {}",
                    n,
                    approved.files,
                    bytes(approved.size)
                ),
                14.,
                true,
                INK,
                Left,
            );
            self.c
                .text(top, "单击照片可返回对应组", 12., false, MUTED, Right);
        } else {
            self.c.text(
                top,
                &format!("{selectable} 组可处理   ·   已评分或已标保留的照片受保护"),
                13.,
                true,
                INK,
                Left,
            );
            let priority = d.priority.map_or("逐组选择".to_owned(), |f| {
                self.m.catalog.folders[f].label()
            });
            let b = rect(top.r() - 242., top.y, 242., 34.);
            self.show(b, cmd(C::Priority), ButtonFace::raised());
            self.c.outline(b, CONTROL_RADIUS, BORDER, 1.);
            self.c.text(
                rect(b.x + 10., b.y, b.w - 43., b.h),
                &format!("优先保留  ·  {priority}"),
                12.5,
                false,
                TEXT,
                Left,
            );
            self.c
                .icon(rect(b.r() - 30., b.y, 24., b.h), Icon::Down, 13., MUTED);
        }
        let start = BAR + 56.;
        self.c
            .fill(rect(0., start, win.w, win.h - start - FOOT), PANEL);
        let middle = (win.w * 0.4).min(526.);
        let check = rect(9., start + 2., 36., 32.);
        if !marked {
            self.copy_check(
                check,
                selectable > 0 && selectable == selected,
                enabled(C::SelectAll, selectable > 0),
            );
        }
        self.c.text(
            rect(54., start, 210., 36.),
            if marked { "待删照片" } else { "重复组" },
            12.,
            false,
            MUTED,
            Left,
        );
        self.c.text(
            rect(middle, start, 280., 36.),
            if marked {
                "所在文件夹"
            } else {
                "保留位置 · 点击行可更改"
            },
            12.,
            false,
            MUTED,
            Left,
        );
        self.c.text(
            rect(win.w - 190., start, 130., 36.),
            if marked {
                "文件大小"
            } else {
                "可标记副本"
            },
            12.,
            false,
            MUTED,
            Right,
        );
        let rows: Vec<_> = if marked {
            d.marked().skip(slice.start).take(slots).collect()
        } else {
            slice.clone().map(|i| (i, d.groups[i].keep)).collect()
        };
        for (j, (index, id)) in rows.into_iter().enumerate() {
            let g = &d.groups[index];
            let row = rect(0., start + 36. + 59. * j as f32, win.w, 59.);
            let action = cmd(C::Group(index));
            let hit = rect(49., row.y, win.w - 49., 59.);
            if !marked && g.selected {
                self.c.fill(row, TINT)
            } else if self.hot(action) {
                self.c.fill(row, HOVER)
            }
            self.c.fill(rect(0., row.y, win.w, 1.), LINE);
            self.hit(hit, action);
            if !marked {
                self.copy_check(
                    rect(9., row.cy() - 18., 36., 36.),
                    g.selected,
                    enabled(C::Select(index), g.pending() && g.extras() > 0),
                );
            } else {
                self.c
                    .icon(rect(10., row.y, 32., row.h), Icon::Reject, 16., DANGER);
            }
            self.copy_image(id, rect(54., row.y + 8., 68., 43.), false);
            let p = &self.m.catalog.photos[id];
            let name = if g.paired {
                format!("{} · RAW + JPG", p.stem())
            } else {
                p.primary.name().to_owned()
            };
            let label = rect(134., row.y + 7., middle - 147., 23.);
            self.c.text(label, &name, 13., true, INK, Left);
            let status = match g.status {
                Decision::Pending => format!("{} 份 · 每份 {}", g.ids.len(), bytes(g.size)),
                Decision::Applied => "已标记待删".into(),
                Decision::Skipped => "本组已跳过".into(),
            };
            self.c
                .text(label.shift(0., 22.), &status, 12., false, MUTED, Left);
            let path = &self.m.catalog.folders[self.m.catalog.folder_index(id).unwrap()].path;
            let place = rect(middle, row.y, win.w - middle - 188., row.h);
            let folder = if !marked && g.status == Decision::Skipped {
                "全部保留".into()
            } else if !marked && g.protected.len() > 1 {
                format!("已保护 {} 份", g.protected.len())
            } else {
                compact_path(&path.to_string_lossy(), place.w - 30.)
            };
            self.c.icon(
                rect(place.x, place.y, 18., place.h),
                if !marked && !g.protected.is_empty() {
                    Icon::Flagged
                } else {
                    Icon::Folder
                },
                15.,
                if marked { MUTED } else { JADE },
            );
            self.c.text(
                rect(place.x + 25., place.y, place.w - 25., place.h),
                &folder,
                12.5,
                false,
                TEXT,
                Left,
            );
            let amount = if marked {
                bytes(g.size)
            } else if g.status == Decision::Skipped {
                "—".into()
            } else {
                format!("{} 份 · {}", g.extras(), bytes(g.size * g.extras() as u64))
            };
            self.c.text(
                rect(win.w - 180., row.y, 120., row.h),
                &amount,
                12.,
                false,
                TEXT,
                Right,
            );
            self.c
                .icon(rect(win.w - 43., row.y, 35., row.h), Icon::Next, 14., MUTED);
        }
        let bottom = rect(0., win.h - FOOT - 58., win.w, 58.);
        self.c.fill(bottom, SURFACE);
        self.c.fill(rect(0., bottom.y, win.w, 1.), LINE);
        let pages = n.div_ceil(slots);
        if pages > 1 {
            self.copy_pager(
                bottom.centered(160., 32.),
                slice.start / slots,
                pages,
                C::Page,
            );
        }
        if !marked {
            let t = d.totals(|g| g.selected);
            self.c.text(
                bottom.inset(19., 0.),
                &format!(
                    "已选 {selected} 组  ·  {} 份  ·  {}",
                    t.copies,
                    bytes(t.size)
                ),
                13.,
                true,
                INK,
                Left,
            );
            self.show(
                rect(win.w - 179., bottom.y + 11., 161., 36.),
                enabled(C::Confirm, selected > 0),
                Button::primary("核对待删标记"),
            );
        } else {
            self.show(
                rect(win.w - 159., bottom.y + 11., 141., 36.),
                cmd(C::Single),
                Button::secondary("返回复核"),
            );
        }
    }

    fn copy_overlay(&mut self) {
        let d = &self.m.duplicates;
        let window = self.l.window;
        match d.overlay {
            Overlay::None => (),
            Overlay::Scanning | Overlay::Verifying => {
                let r = Dialog::draw(self.c, window, 445., 211.);
                let body = Dialog::heading(r);
                let done = d.progress.load(Ordering::Relaxed);
                let scan = d.overlay == Overlay::Scanning;
                let title = if d.paused {
                    "已暂停"
                } else if scan {
                    "正在检测重复照片"
                } else {
                    "正在重新核对原文件"
                };
                self.c.text(body, title, DIALOG_TITLE_SIZE, true, INK, Left);
                self.c.text(
                    body,
                    &format!("{} / {} 份", count(done), count(d.total)),
                    12.,
                    false,
                    MUTED,
                    Right,
                );
                ProgressBar::task(done, d.total)
                    .draw(self.c, rect(body.x, body.y + 52., body.w, 5.));
                self.c.text(
                    rect(body.x, body.y + 70., body.w, 28.),
                    if scan {
                        "仅在本机比较，取消后保留上次结果。"
                    } else {
                        "全部核对通过后才会标记，取消不会修改选片记录。"
                    },
                    12.5,
                    false,
                    TEXT,
                    Left,
                );
                let last = Dialog::action(r, if scan { 96. } else { 112. });
                self.show(
                    if scan {
                        Dialog::before(last, 112.)
                    } else {
                        last
                    },
                    cmd(C::Back),
                    Button::secondary(if scan { "取消检测" } else { "取消标记" }),
                );
                if scan {
                    self.show(
                        last,
                        cmd(C::Pause),
                        Button::primary(if d.paused { "继续" } else { "暂停" }),
                    );
                }
            }
            Overlay::Setup | Overlay::Confirm | Overlay::Priority => self.copy_folders(),
            Overlay::Preview => {
                if let Some(g) = d.group() {
                    self.c.fill(window, STAGE);
                    let area = window.inset(14., 53.);
                    self.copy_image(g.keep, area, true);
                    self.hit(area, cmd(C::Zoom));
                    self.c.text(
                        rect(16., 0., window.w - 100., 52.),
                        self.m.catalog.photos[g.keep].primary.name(),
                        14.,
                        true,
                        INK,
                        Left,
                    );
                    self.show(
                        rect(window.w - 53., 10., 34., 32.),
                        cmd(C::Back),
                        IconButton::new(Icon::Close, 16.),
                    );
                    self.c.text(
                        rect(0., window.b() - 48., window.w, 40.),
                        if d.zoomed {
                            "移动指针查看细节  ·  单击还原  ·  Esc 退出"
                        } else {
                            "单击放大  ·  Esc 返回复核"
                        },
                        13.,
                        false,
                        MUTED,
                        Center,
                    );
                }
            }
            Overlay::Help | Overlay::Error => {
                let help = d.overlay == Overlay::Help;
                let r = Dialog::draw(self.c, window, 488., if help { 303. } else { 188. });
                let body = Dialog::heading(r);
                self.c.text(
                    body,
                    if help {
                        "重复照片检测"
                    } else {
                        "未完成操作"
                    },
                    DIALOG_TITLE_SIZE,
                    true,
                    INK,
                    Left,
                );
                let lines: &[&str] = if help {
                    &[
                        "按原文件逐字节比较，文件名可以不同。仅预览相同不算重复。",
                        "RAW + JPG 须两种文件都相同。标记以整份为单位。",
                        "已有评分或保留标记的照片受到保护，跳过可保留整组。",
                        "其余副本只标待删。原片和 XMP 均不改动。",
                        "← / → 换组    Z 放大预览    Ctrl + Z 撤销    Esc 返回",
                    ]
                } else {
                    &[d.error]
                };
                for (i, line) in lines.iter().enumerate() {
                    self.c.text(
                        body.shift(0., 46. + i as f32 * 32.),
                        line,
                        13.,
                        false,
                        TEXT,
                        Left,
                    );
                }
                self.show(
                    Dialog::action(r, 98.),
                    cmd(C::Back),
                    Button::secondary("关闭"),
                );
            }
        }
    }

    fn copy_folders(&mut self) {
        let d = &self.m.duplicates;
        let dirs = &self.m.catalog.folders;
        let confirm = d.overlay == Overlay::Confirm;
        let setup = d.overlay == Overlay::Setup;
        let rows = dirs.len().min(5);
        let r = Dialog::draw(self.c, self.l.window, 550., 238. + rows as f32 * 44.);
        let body = Dialog::heading(r);
        let t = d.totals(|g| g.selected);
        let title = if setup {
            "检测重复照片"
        } else if confirm {
            "确认标记待删？"
        } else {
            "优先保留文件夹"
        };
        self.c.text(body, title, DIALOG_TITLE_SIZE, true, INK, Left);
        if dirs.len() > 5 {
            self.copy_pager(
                rect(body.r() - 144., body.y, 144., body.h),
                d.dialog_page / 5,
                dirs.len().div_ceil(5),
                C::Page,
            );
        }
        let mut impact: Vec<_> = dirs.iter().map(|_| Totals::default()).collect();
        let note = if setup {
            "选择检测范围 · 各目录仅当前层，不受筛选和网格选区限制".into()
        } else if confirm {
            for g in d.groups.iter().filter(|g| g.selected) {
                for id in g.targets() {
                    impact[self.m.catalog.folder_index(id).unwrap()].add(g, 1);
                }
            }
            format!(
                "共 {} 份副本 · {} 个文件 · {}，涉及以下目录",
                t.copies,
                t.files,
                bytes(t.size)
            )
        } else {
            "优先保留已评分、已标保留的照片，其次按指定目录选择。".into()
        };
        self.c
            .text(body.shift(0., 37.), &note, 13., false, TEXT, Left);
        let start = r.y + 93.;
        let slice = page_range(d.dialog_page, dirs.len(), 5);
        for (j, index) in slice.enumerate() {
            let f = &dirs[index];
            let row = rect(body.x, start + j as f32 * 44., body.w, 44. - CONTROL_GAP);
            let on = if setup {
                d.folders[index]
            } else if confirm {
                impact[index].copies > 0
            } else {
                d.priority == Some(index)
            };
            if !confirm {
                let a = if setup {
                    C::ToggleFolder(index)
                } else {
                    C::Prefer(Some(index))
                };
                self.show(
                    row,
                    enabled(a, setup || d.folders[index]),
                    ButtonFace::selection(on),
                );
            }
            let fg = if on {
                if confirm { INK } else { JADE }
            } else {
                MUTED
            };
            let leading = rect(row.x + 6., row.y, 27., row.h);
            if setup {
                CheckBox::Normal.draw(self.c, leading.centered(17., 17.), on);
            } else {
                self.c.icon(
                    leading,
                    if on && !confirm {
                        Icon::Check
                    } else {
                        Icon::Folder
                    },
                    16.,
                    fg,
                );
            }
            let details = if confirm {
                let folder = &impact[index];
                if folder.copies > 0 {
                    format!("{} 份 · {}", folder.copies, bytes(folder.size))
                } else {
                    "不涉及".into()
                }
            } else {
                format!("{} 张", count(f.range.len()))
            };
            let text = rect(
                row.x + 39.,
                row.y,
                row.w - if confirm { 185. } else { 132. },
                row.h,
            );
            self.c.text(
                text,
                &compact_path(&f.path.to_string_lossy(), text.w),
                12.,
                on,
                fg,
                Left,
            );
            self.c
                .text(row.inset(10., 0.), &details, 12., false, fg, Right);
        }
        let info = rect(body.x, r.b() - 137., body.w, 26.);
        let lines = if setup {
            [
                "只认原文件内容完全相同。RAW + JPG 必须两种文件都一致。",
                "已标待删的照片不参加检测。分析在本机运行，不自动标记。",
            ]
        } else if confirm {
            [
                "按目录核对后，将重新比较原文件。配对的 RAW 和 JPG 一起标记。",
                "只修改待删标记，不移动或删除文件。可用 Ctrl + Z 整批撤销。",
            ]
        } else {
            [
                "指定目录中没有副本时，保留组内第一份。",
                "更改优先目录将重置未处理组的手动选择，已处理组不变。",
            ]
        };
        for (i, line) in lines.iter().enumerate() {
            self.c.text(
                info.shift(0., i as f32 * 25.),
                line,
                12.5,
                false,
                MUTED,
                Left,
            );
        }
        let button = Dialog::action(r, 174.);
        self.show(
            Dialog::before(button, 94.),
            cmd(C::Back),
            Button::secondary(if confirm { "返回修改" } else { "取消" }),
        );
        if setup {
            let n = d.candidates(&self.m.catalog, &self.m.review).count();
            self.show(
                button,
                enabled(C::Start, n > 0),
                Button::primary(&format!("开始检测 · {} 张", count(n))),
            );
        } else if confirm {
            self.show(
                button,
                enabled(C::Apply, t.copies > 0),
                Button::primary("确认标记"),
            );
        } else {
            self.show(
                button,
                cmd(C::Prefer(None)),
                Button::secondary("恢复默认顺序"),
            );
        }
    }
}
