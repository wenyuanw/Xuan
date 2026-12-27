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
                    Some(Source::LibRaw) => "LibRaw  ·  R 返回",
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
                (true, Action::Prev, Icon::Prev, self.m.can_step(-1)),
                (false, Action::Next, Icon::Next, self.m.can_step(1)),
            ] {
                if !enabled {
                    continue;
                }
                let x = if left { area.x + 21. } else { area.r() - 61. };
                let r = rect(x, area.cy() - 20., 40., 40.);
                let near = area.contains(self.m.pointer)
                    && if left {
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
        if !self.m.full && !self.m.rapid() && self.m.review.current_mark() != Mark::None {
            let r = rect(area.r() - 48., area.y + 15., 26., 26.);
            self.badge(r, self.m.review.current_mark());
        }
        if self.m.full {
            if self.m.full_controls {
                let exit = rect(area.r() - 61., 20., 40., 40.);
                self.button_bg(exit, Action::ToggleFull, 0xcd24252c, HOVER, 10.);
                self.c.icon(exit, Icon::ExitFullscreen, 21., INK);
                let c = rect(
                    area.x + 16.,
                    area.b() - 61.,
                    236_f32.min((area.w * 0.5 - 40.).max(50.)),
                    40.,
                );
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
            if !self.m.rapid() {
                self.badge(
                    rect(area.cx() - 13., area.b() - 53., 26., 26.),
                    self.m.review.current_mark(),
                );
            }
        }
        if !self.m.full
            && !self.m.rapid()
            && self.m.raw.is_none()
            && let Some(id) = self.m.review.id()
            && let Some(q) = self.m.assist.report.as_ref().and_then(|r| r.quality(id))
            && q.portrait.center.is_some()
            && (q.portrait.closed
                || self.m.info
                || self.m.review.view() == crate::analysis::View::Eyes)
        {
            let b = rect(area.x + 16., area.b() - 44., 123., 28.);
            self.button_bg(b, Action::EyeZoom, 0xd8171919, 0xee2d3735, 6.);
            let (label, color) = if self.m.zoom.active() {
                ("适应画面  ·  E", 0xf4f4f4)
            } else if q.portrait.closed {
                ("疑似闭眼  ·  E", 0xffc482)
            } else {
                ("查看眼部  ·  E", 0xecfff9)
            };
            self.c.text(b, label, 12., true, color, Center);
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
            let label = if self.m.recent.waiting {
                "读取中".to_string()
            } else if self.m.rewinding {
                "回看".to_string()
            } else {
                format!("{} 张/秒", self.m.prefs.pace.rate())
            };
            self.c.text(rate, &label, 11., true, TEXT, Center);
            let stop = rect(panel.r() - 31., rate.y, 26., 26.);
            self.button_bg(stop, Action::Scan, RAISED, HOVER, 13.);
            self.c.icon(stop, Icon::Pause, 14., INK);
        }
    }

    pub(super) fn footer(&mut self) {
        let r = self.l.foot;
        let (w, cy) = (r.w, r.cy());
        self.c.fill(r, STAGE);
        let buttons = self.review_buttons(r);
        let photo = self.m.current().unwrap();
        let pair = photo.jpeg.is_some();
        let show_index = w >= 955.;
        let name_right = buttons.x - 20.;
        let left = if w >= 1020. { 22. } else { 14. };
        let tag_w = if pair { 83. } else { 0. };
        let index = format!(
            "{}   /   {}",
            count(self.m.review.pos + 1),
            count(self.m.review.len())
        );
        let counter = if show_index {
            estimated(&index, 13.) + 23.
        } else {
            0.
        };
        let label = photo.source(self.m.jpg).name();
        let name_w = (estimated(label, 13.) + 6.)
            .clamp(70., (name_right - left - tag_w - counter - 12.).max(70.));
        let name = rect(left, cy - 16., name_w, 32.);
        self.hit(name, Action::Reveal);
        self.c.text(
            name,
            label,
            13.,
            true,
            if self.hot(Action::Reveal) {
                ORANGE
            } else {
                INK
            },
            Left,
        );
        let mut x = name.r() + 7.;
        if pair {
            self.source_switch(x, cy);
            x += tag_w + 9.;
        }
        if show_index {
            self.separator(x + 4., cy - 7., 14.);
            self.c.text(
                rect(x + 20., name.y, name_right - x - 20., 32.),
                &index,
                12.,
                true,
                MUTED,
                Left,
            );
        }
        self.details(r, buttons.r(), if show_index { None } else { Some(&index) });
    }

    pub(super) fn source_switch(&mut self, x: f32, cy: f32) {
        let tag = rect(x, cy - 10., 83., 20.);
        self.c.outline(tag, 4.5, LINE, 1.);
        for jpg in [false, true] {
            let active = self.m.jpg == jpg;
            let part = rect(
                x + if jpg { 44. } else { 0. },
                tag.y,
                if jpg { 39. } else { 44. },
                tag.h,
            );
            self.button_bg(
                part,
                Action::Source(jpg),
                if active { RAISED } else { 0 },
                HOVER,
                4.,
            );
            self.c.text(
                part,
                if jpg { "JPG" } else { "RAW" },
                10.5,
                active,
                if active { INK } else { MUTED },
                Center,
            );
        }
    }
    pub(super) fn stars(&mut self, r: Rect, dark: bool) {
        let rev = &self.m.review;
        let rating = if self.m.grid && !rev.selection.is_empty() {
            let first = rev.ratings[*rev.selection.ids.first().unwrap()];
            if rev.selection.ids.iter().all(|&i| rev.ratings[i] == first) {
                first
            } else {
                0
            }
        } else {
            rev.rating()
        };
        let preview = if let Action::Rate(n) = self.m.hover {
            if n > 0 { n } else { rating }
        } else {
            rating
        };
        let w = r.w / 5.;
        for n in 1..=5u8 {
            let b = rect(r.x + (n - 1) as f32 * w, r.y, w, r.h);
            let choice = if n == rating { 0 } else { n };
            let act = Action::Rate(choice);
            self.hit(b, act);
            let color = if preview >= n || self.hot(act) {
                if dark { 0xffdb9e } else { ACCENT }
            } else if dark {
                0x9fb8b0
            } else {
                DIM
            };
            self.c.icon(
                b,
                if n <= preview {
                    Icon::Starred
                } else {
                    Icon::Star
                },
                15.5,
                color,
            );
        }
    }

    pub(super) fn review_buttons(&mut self, r: Rect) -> Rect {
        let compact = r.w < 1060.;
        let bw = if compact { 70. } else { 96. };
        let group = r.centered(bw * 2. + 55. + 112., 34.);
        self.stars(rect(group.x, group.y, 100., group.h), false);
        for (i, (mark, label, key, icon, fg, bg)) in [
            (Mark::Pick, "保留", "P", Icon::Flag, ACCENT, 0x393026),
            (Mark::Reject, "待删", "X", Icon::Reject, DANGER, 0x432c30),
        ]
        .into_iter()
        .enumerate()
        {
            let active = self.m.review.current_mark() == mark;
            let a = Action::Mark(mark);
            let cell = rect(group.x + 112. + (bw + 4.) * i as f32, group.y, bw, group.h);
            self.button_bg(
                cell,
                a,
                if active { bg } else { 0 },
                if active { bg } else { HOVER },
                6.,
            );
            let color = if active || self.hot(a) { fg } else { TEXT };
            self.c.icon(
                rect(cell.x + 10., cell.y, 17., cell.h),
                if active && mark == Mark::Pick {
                    Icon::Flagged
                } else {
                    icon
                },
                17.,
                color,
            );
            self.c.text(
                rect(cell.x + 33., cell.y, 31., cell.h),
                label,
                13.,
                active,
                color,
                Left,
            );
            if !compact {
                let k = rect(cell.r() - 28., r.cy() - 9., 18., 18.);
                self.c.rounded(k, 4., alpha(INK, 19));
                self.c.text(
                    k,
                    key,
                    10.5,
                    true,
                    if active { color } else { MUTED },
                    Center,
                );
            }
        }
        let del = rect(group.r() - 34., group.y, 34., group.h);
        self.separator(del.x - 8., r.cy() - 8., 16.);
        let action = Action::Delete(Target::Current);
        self.button_bg(del, action, 0, 0x472d32, 6.);
        self.c.icon(
            del,
            Icon::Trash,
            17.,
            if self.hot(action) { DANGER } else { TEXT },
        );
        group
    }

    pub(super) fn details(&mut self, r: Rect, after: f32, index: Option<&str>) {
        let strip = rect(r.r() - 50., r.cy() - 17., 34., 34.);
        self.button_bg(strip, Action::ToggleStrip, 0, HOVER, 6.);
        self.c.icon(
            strip,
            Icon::Strip,
            18.,
            if self.m.prefs.filmstrip { TEXT } else { DIM },
        );
        let mut right = strip.x - 9.;
        if self.m.prefs.auto_advance {
            self.tool(
                rect(right - 34., strip.y, 34., 34.),
                Action::ToggleAdvance,
                Icon::Bolt,
                17.,
                true,
            );
            right -= 44.;
        }
        let desc = if let Some(count) = index {
            count.to_owned()
        } else {
            let exp = self
                .m
                .image()
                .map(|(_, f)| f.info.exposure())
                .unwrap_or_default();
            if exp.is_empty() {
                bytes(self.m.current().unwrap().source(self.m.jpg).len)
            } else {
                exp
            }
        };
        self.c.text(
            rect(after + 14., strip.y, right - after - 14., strip.h),
            &desc,
            12.,
            false,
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
                        Source::Thumbnail => "本机缩略图",
                        Source::Embedded => "内嵌 JPEG 预览",
                        Source::Sensor => "14 位 RAW · Xuan",
                        Source::LibRaw => "RAW · LibRaw",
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
        if photo.primary.kind.raw() && y + 46. <= pane.b() {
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
        if y + 107. <= pane.b()
            && let Some(id) = self.m.review.id()
            && let Some(q) = self.m.assist.report.as_ref().and_then(|r| r.quality(id))
        {
            self.c.text(
                rect(x, y + 6., width, 20.),
                &format!(
                    "清晰度   {}      预览直方图",
                    q.sharpness.map_or_else(|| "—".into(), |s| s.to_string())
                ),
                12.,
                true,
                TEXT,
                Left,
            );
            let w = width / 64.;
            for (i, &height) in q.histogram.iter().enumerate() {
                let h = f32::from(height) * 0.175;
                self.c.fill(
                    rect(x + i as f32 * w, y + 77. - h, w.max(1.), h),
                    if i == 0 || i == 63 { ORANGE } else { MUTED },
                );
            }
            self.c.text(
                rect(x, y + 82., width, 19.),
                &format!(
                    "暗部 {:.1}%       高光 {:.1}%",
                    f32::from(q.shadows) / 10.,
                    f32::from(q.highlights) / 10.
                ),
                11.5,
                false,
                MUTED,
                Left,
            );
            y += 104.;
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
