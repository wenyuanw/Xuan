use super::*;

impl Ui<'_> {
    pub(super) fn viewer(&mut self) {
        let area = self.l.stage;
        self.hit(area, Action::Canvas);
        self.c.clip(area);
        let key = self.m.active_key().unwrap();
        let mut margin = 100.;
        let mut loading = false;
        if let Some((k, f)) = self.m.image() {
            let dest = self.m.zoom.dest(self.m.fitted());
            margin = dest.x - area.x;
            let ok = self.c.image(k, f, dest, 0., 1.);
            loading = k.level < Level::Fast;
            if !ok {
                self.c.text(
                    area,
                    "无法创建显示纹理，请尝试缩小窗口",
                    14.,
                    false,
                    TEXT,
                    Center,
                );
            } else if self.m.raw.is_none() && self.m.zoom.active() && k.level != Level::Full {
                let msg = if self.m.loader.failed(key.at(Level::Full)).is_some() {
                    "全尺寸图像不可用"
                } else {
                    "加载全尺寸…"
                };
                let r = rect(area.r() - 147., area.b() - 44., 128., 27.);
                self.c.rounded(r, 6., 0xc21b1b20);
                self.c.text(r, msg, 12., false, TEXT, Center);
            }
        } else if let Some(e) = self.m.loader.failed(key) {
            let x = area.cx();
            let y = area.cy();
            self.c
                .icon(rect(x - 28., y - 72., 56., 48.), Icon::Image, 46., DIM);
            self.c.text(
                rect(x - 260., y - 11., 520., 28.),
                "无法显示这张照片",
                18.,
                true,
                INK,
                Center,
            );
            self.c.text(
                rect(x - 310., y + 25., 620., 25.),
                e,
                13.,
                false,
                MUTED,
                Center,
            );
        } else {
            loading = true;
            self.c.icon(area, Icon::Image, 39., 0x46484f);
        }
        if loading && !self.m.full {
            self.c
                .fill(rect(area.x, area.b() - 2., area.w * 0.24, 2.), ACCENT);
        }
        if let Some(level) = self.m.raw {
            let source = self.m.loader.get(key.at(level)).map(|f| f.source);
            let done = source.is_some();
            let r = rect(area.r() - 171., area.b() - 46., 151., 30.);
            self.button_bg(r, Action::Raw, 0xe51a1b20, HOVER, 7.);
            self.c.text(
                r,
                match source {
                    Some(Source::Sensor) => "14 位 RAW  ·  R 返回",
                    Some(_) => "系统 RAW  ·  R 返回",
                    None => "正在解码 RAW…",
                },
                12.,
                true,
                if done { ACCENT } else { TEXT },
                Center,
            );
        }
        if !self.m.zoom.active() && (!self.m.full || self.m.full_controls) {
            for (left, act, ico, enabled) in [
                (true, Action::Prev, Icon::Prev, self.m.review.pos > 0),
                (
                    false,
                    Action::Next,
                    Icon::Next,
                    self.m.review.pos + 1 < self.m.review.len(),
                ),
            ] {
                if !enabled {
                    continue;
                }
                let x = if left { area.x + 21. } else { area.r() - 61. };
                let r = rect(x, area.cy() - 20., 40., 40.);
                let near = if left {
                    self.m.pointer.x < area.x + 82.
                } else {
                    self.m.pointer.x > area.r() - 82.
                };
                if margin < 75. && !near {
                    continue;
                }
                self.hit(r, act);
                let hot = self.hot(act) && r.contains(self.m.pointer);
                self.c
                    .circle(r.center(), 20., if hot { 0xd33c3d44 } else { 0x801e2024 });
                self.c.icon(r, ico, 20., if hot { INK } else { MUTED });
            }
        }
        if self.m.rapid() && (!self.m.full || !self.m.full_controls || self.m.scanning) {
            self.rapid_indicator(area);
        }
        if self.m.full {
            if self.m.full_controls {
                let exit = rect(area.r() - 61., 20., 40., 40.);
                self.button_bg(exit, Action::ToggleFull, 0xcd24252c, HOVER, 10.);
                self.c.icon(exit, Icon::ExitFullscreen, 21., INK);
                let c = rect(20., area.b() - 61., 236., 40.);
                self.c.rounded(c, 9., 0xcd16171a);
                self.c.text(
                    c.inset(14., 0.),
                    &format!(
                        "{}   /   {}       {}",
                        count(self.m.review.pos + 1),
                        count(self.m.review.len()),
                        self.m.current().unwrap().stem()
                    ),
                    13.,
                    true,
                    INK,
                    Left,
                );
            }
            self.badge(
                rect(area.cx() - 13., area.b() - 53., 26., 26.),
                self.m.review.current_mark(),
            );
        }
        self.c.unclip();
    }

    pub(super) fn rapid_indicator(&mut self, area: Rect) {
        let playing = self.m.scanning;
        let w = if playing { 210. } else { 134. };
        let panel = rect(area.cx() - w * 0.5, area.b() - 53., w, 36.);
        self.c.rounded(panel, 18., 0xec17181c);
        self.c.outline(panel, 18., alpha(INK, 30), 1.);
        self.c.circle(pt(panel.x + 16., panel.cy()), 3., ACCENT);
        let count_label = format!(
            "{}  /  {}",
            count(self.m.review.pos + 1),
            count(self.m.review.len())
        );
        self.c.text(
            rect(panel.x + 24., panel.y, 98., 36.),
            &count_label,
            12.,
            true,
            INK,
            Center,
        );
        if playing {
            let rate = rect(panel.x + 124., panel.y + 5., 52., 26.);
            self.button_bg(rate, Action::Speed, RAISED, HOVER, 13.);
            self.c.text(
                rate,
                &format!("{} 张/秒", self.m.prefs.pace.rate()),
                11.,
                true,
                TEXT,
                Center,
            );
            let stop = rect(panel.r() - 31., rate.y, 26., 26.);
            self.button_bg(stop, Action::Scan, RAISED, HOVER, 13.);
            self.c.icon(stop, Icon::Pause, 14., INK);
        }
    }

    pub(super) fn footer(&mut self) {
        let r = self.l.foot;
        let (w, cy) = (r.w, r.cy());
        let compact = w < 1120.;
        self.c.fill(r, PANEL);
        self.c.fill(rect(r.x, r.y, r.w, 1. / self.m.dpi), 0x2b2c30);
        let photo = self.m.current().unwrap();
        let stem = photo.stem();
        let width = if compact {
            w * 0.5 - 179.
        } else {
            w * 0.5 - 224.
        };
        let sw = estimated(stem, 15.).clamp(62., (width - 125.).max(62.));
        let name = rect(RAIL, cy - 24., sw, 25.);
        self.hit(name, Action::Reveal);
        self.c.text(
            name,
            stem,
            15.,
            true,
            if self.hot(Action::Reveal) {
                ACCENT
            } else {
                INK
            },
            Left,
        );
        let pair = photo.jpeg.is_some();
        let tag_w = if pair { 87. } else { 46. };
        let tag = rect(name.r() + 7., cy - 21., tag_w, 20.);
        if self.m.catalog.folders.len() > 1
            && let Some(i) = self
                .m
                .review
                .id()
                .and_then(|id| self.m.catalog.folder_index(id))
        {
            let label = rect(tag.r() + 9., tag.y, width + RAIL - tag.r() - 12., 20.);
            if label.w > 24. {
                self.hit(label, Action::Folders);
                self.c.text(
                    label,
                    &format!("{} · {}", i + 1, self.m.catalog.folders[i].label()),
                    11.5,
                    false,
                    if self.hot(Action::Folders) {
                        ACCENT
                    } else {
                        MUTED
                    },
                    Left,
                );
            }
        }
        self.c.rounded(tag, 5., 0x101115);
        for jpg in [false, true] {
            if jpg && !pair {
                continue;
            }
            let active = !pair || self.m.jpg == jpg;
            let part = if !pair {
                tag
            } else if jpg {
                rect(tag.x + 45., tag.y, 42., 20.)
            } else {
                rect(tag.x, tag.y, 45., 20.)
            };
            if pair {
                self.hit(part, Action::Source(jpg));
            }
            if active || pair && self.hot(Action::Source(jpg)) {
                self.c
                    .rounded(part, 4.5, if active { 0x393b42 } else { RAISED });
            }
            let label = if jpg {
                "JPG".into()
            } else {
                photo.primary.ext()
            };
            self.c.text(
                part,
                &label,
                10.5,
                true,
                if active { INK } else { MUTED },
                Center,
            );
        }
        let exposure = if let Some((_, f)) = self.m.image() {
            f.info.exposure()
        } else {
            String::new()
        };
        let subtitle = if exposure.is_empty() {
            bytes(photo.source(self.m.jpg).len)
        } else {
            exposure
        };
        self.c.text(
            rect(RAIL, cy + 2., width, 23.),
            &subtitle,
            12.5,
            false,
            MUTED,
            Left,
        );

        let b = if compact { 72. } else { 104. };
        let group = 2. * b + 3. * 36. + 4. * 8.;
        let left = (r.cx() - group * 0.5).round();
        for (x, act, icon, enabled) in [
            (left, Action::Prev, Icon::Prev, self.m.review.pos > 0),
            (
                left + group - 36.,
                Action::Next,
                Icon::Next,
                self.m.review.pos + 1 < self.m.review.len(),
            ),
        ] {
            let box_ = rect(x, cy - 18., 36., 36.);
            if enabled {
                self.tool(box_, act, icon, 18., false);
            } else {
                self.c.icon(box_, icon, 18., 0x51525a);
            }
        }
        let current = self.m.review.current_mark();
        for (i, (mark, label, shortcut, ico, tint, bg)) in [
            (
                Mark::Pick,
                "星标",
                "P",
                if current == Mark::Pick {
                    Icon::Starred
                } else {
                    Icon::Star
                },
                ACCENT,
                0x433427,
            ),
            (Mark::Reject, "待删", "X", Icon::Reject, DANGER, 0x432c30),
        ]
        .into_iter()
        .enumerate()
        {
            let active = current == mark;
            let a = Action::Mark(mark);
            let cell = rect(left + 44. + (b + 8.) * i as f32, cy - 18., b, 36.);
            self.button_bg(
                cell,
                a,
                if active { bg } else { RAISED },
                if active { bg } else { HOVER },
                8.,
            );
            if active {
                self.c.outline(cell, 8., alpha(tint, 110), 1.);
            }
            let color = if active { tint } else { INK };
            let icon_box = rect(cell.x + if compact { 9. } else { 13. }, cell.y, 19., 36.);
            self.c.icon(
                icon_box,
                ico,
                18.,
                if active || self.hot(a) { tint } else { TEXT },
            );
            self.c.text(
                rect(icon_box.r() + 7., cell.y, 33., 36.),
                label,
                13.,
                true,
                color,
                Left,
            );
            if !compact {
                let k = rect(cell.r() - 29., cy - 9., 18., 18.);
                self.c.rounded(k, 4., 0x20ffffff);
                self.c.text(
                    k,
                    shortcut,
                    10.5,
                    true,
                    if active { tint } else { MUTED },
                    Center,
                );
            }
        }
        let del = rect(left + group - 80., cy - 18., 36., 36.);
        self.button_bg(del, Action::Delete(Target::Current), 0, 0x472d32, 7.);
        self.c.icon(
            del,
            Icon::Trash,
            18.,
            if self.hot(Action::Delete(Target::Current)) {
                DANGER
            } else {
                MUTED
            },
        );

        let mut right = r.r() - 19.;
        self.tool(
            rect(right - 34., cy - 17., 34., 34.),
            Action::ToggleStrip,
            Icon::Strip,
            19.,
            self.m.prefs.filmstrip,
        );
        right -= 38.;
        if w >= 1030. {
            self.tool(
                rect(right - 34., cy - 17., 34., 34.),
                Action::ToggleAdvance,
                Icon::Bolt,
                18.,
                self.m.prefs.auto_advance,
            );
            right -= 38.;
        }
        right -= 10.;
        self.separator(right, cy - 9., 18.);
        right -= 9.;
        if w > 940. {
            self.tool(
                rect(right - 30., cy - 15., 30., 30.),
                Action::ZoomIn,
                Icon::Plus,
                17.,
                false,
            );
            right -= 31.;
        }
        let zoom_button = rect(right - 57., cy - 15., 57., 30.);
        self.button_bg(zoom_button, Action::ToggleZoom, 0, HOVER, 6.);
        self.c.text(
            zoom_button,
            &self.m.zoom_label(),
            12.5,
            true,
            if self.m.zoom.active() { ACCENT } else { TEXT },
            Center,
        );
        right -= 58.;
        if w > 940. {
            self.tool(
                rect(right - 30., cy - 15., 30., 30.),
                Action::ZoomOut,
                Icon::Minus,
                17.,
                false,
            );
            right -= 33.;
        }
        let index = format!(
            "{}   /   {}",
            count(self.m.review.pos + 1),
            count(self.m.review.len())
        );
        self.c.text(
            rect(left + group + 5., cy - 15., right - left - group - 17., 30.),
            &index,
            13.,
            true,
            MUTED,
            Right,
        );
    }

    pub(super) fn info(&mut self) {
        let pane = self.l.info;
        self.c.fill(pane, 0x17181c);
        self.c.fill(rect(pane.x, pane.y, 1., pane.h), LINE);
        self.c.clip(pane);
        let x = pane.x + 21.;
        let width = pane.w - 42.;
        let compact = pane.h < 555.;
        let row = if compact { 26. } else { 32. };
        let photo = self.m.current().unwrap();
        self.c.text(
            rect(x, pane.y + 11., width - 32., 32.),
            "照片信息",
            15.5,
            true,
            INK,
            Left,
        );
        self.tool(
            rect(pane.r() - 46., pane.y + 12., 30., 30.),
            Action::ToggleInfo,
            Icon::Close,
            15.,
            false,
        );
        let mut y = pane.y + if compact { 50. } else { 59. };
        if let Some((current, f)) = self.m.image() {
            let meta = &f.info;
            self.c.icon(rect(x, y, 21., 25.), Icon::Camera, 19., ACCENT);
            let camera = if meta.camera.starts_with("ILCE-") {
                format!("Sony {}", meta.camera)
            } else if meta.camera.is_empty() {
                "相机信息未知".into()
            } else {
                meta.camera.clone()
            };
            self.c.text(
                rect(x + 29., y, width - 29., 25.),
                &camera,
                14.5,
                true,
                INK,
                Left,
            );
            y += 26.;
            let lens = meta.lens.split('|').next().unwrap_or("").trim();
            self.c.text(
                rect(x, y, width, 23.),
                if lens.is_empty() {
                    "未记录镜头信息"
                } else {
                    lens
                },
                12.5,
                false,
                MUTED,
                Left,
            );
            y += if compact { 30. } else { 40. };
            let dim = meta.oriented();
            let dims = format!("{} × {}", dim.0, dim.1);
            let date = meta.date.replacen(':', ".", 2);
            let vals = [
                ("拍摄时间", date.as_str()),
                ("焦距", &meta.focal),
                ("光圈", &meta.aperture),
                ("快门", &meta.shutter),
                ("感光度", &meta.iso),
                ("尺寸", &dims),
                (
                    "色彩空间",
                    if meta.adobe_rgb {
                        "Adobe RGB"
                    } else {
                        "sRGB / 默认"
                    },
                ),
                (
                    "图像来源",
                    match f.source {
                        Source::Companion => "同名 JPEG",
                        Source::Embedded => "内嵌 JPEG 预览",
                        Source::Sensor => "14 位 RAW · Xuan",
                        Source::Native if current.level.is_raw() => "系统 RAW 解码",
                        Source::Native => "Windows 解码",
                    },
                ),
            ];
            for (k, val) in vals {
                if pane.h < 448. && matches!(k, "色彩空间" | "图像来源") {
                    continue;
                }
                self.c
                    .text(rect(x, y, 70., row), k, 12.5, false, MUTED, Left);
                self.c.text(
                    rect(x + 66., y, width - 66., row),
                    if val.is_empty() { "—" } else { val },
                    12.5,
                    true,
                    TEXT,
                    Right,
                );
                y += row;
            }
        }
        y += 10.;
        self.c.fill(rect(x, y, width, 1.), LINE);
        y += if compact { 8. } else { 16. };
        for (idx, asset) in photo.files().enumerate() {
            let a = Action::Source(idx > 0);
            let r = rect(x - 6., y, width + 12., row + 3.);
            let active = self.m.jpg == (idx > 0) || photo.jpeg.is_none();
            if photo.jpeg.is_some() {
                self.button_bg(r, a, 0, RAISED, 6.);
            }
            self.c.text(
                rect(x, y, width - 65., row + 3.),
                asset.name(),
                12.,
                true,
                if active { ACCENT } else { TEXT },
                Left,
            );
            self.c.text(
                rect(pane.r() - 91., y, 70., row + 3.),
                &bytes(asset.len),
                12.,
                false,
                MUTED,
                Right,
            );
            y += row + 4.;
        }
        if photo.primary.kind == crate::catalog::Kind::Arw && y + 46. <= pane.b() {
            let row = rect(x, y + 6., width, 34.);
            self.button_bg(
                row,
                Action::Raw,
                if self.m.raw.is_some() {
                    0x403126
                } else {
                    RAISED
                },
                HOVER,
                6.,
            );
            let label = if self.m.raw.is_some() {
                "返回相机预览    R"
            } else {
                "解码传感器 RAW    R"
            };
            self.c.text(
                row,
                label,
                12.5,
                true,
                if self.m.raw.is_some() { ACCENT } else { TEXT },
                Center,
            );
            y += 42.;
        }
        let r = rect(x, (y + 9.).min(pane.b() - 44.), width, 34.);
        if r.y >= y - 2. {
            self.button_bg(r, Action::Reveal, RAISED, HOVER, 6.);
            self.c
                .icon(rect(r.cx() - 76., r.y, 19., r.h), Icon::Folder, 16., TEXT);
            self.c.text(
                rect(r.cx() - 50., r.y, 133., r.h),
                "在资源管理器中显示",
                12.5,
                true,
                TEXT,
                Left,
            );
        }
        self.c.unclip();
    }
}
