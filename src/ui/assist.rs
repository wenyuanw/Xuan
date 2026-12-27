use super::*;
use crate::analysis::View;
impl Ui<'_> {
    pub(super) fn assist_panel(&mut self) {
        let a = &self.m.assist;
        let progress = a.progress.is_some();
        let ready = a.report.is_some() && !progress;
        let height = if progress {
            224.
        } else if ready {
            449.
        } else {
            322.
        };
        let anchor = self
            .hits
            .iter()
            .find(|h| h.action == Action::Assist)
            .map_or(self.l.window.w - 337., |h| h.rect.cx());
        let r = self.popover(anchor - 172., BAR - 3., 344., height);
        let line = |y| rect(r.x + 18., r.y + y, r.w - 36., 24.);
        self.c
            .icon(rect(r.x + 15., r.y + 7., 23., 32.), Icon::Spark, 18., JADE);
        self.c.text(
            rect(r.x + 45., r.y + 7., 120., 32.),
            "辅助选片",
            14.,
            true,
            INK,
            Left,
        );
        self.tool(
            rect(r.r() - 41., r.y + 7., 32., 32.),
            Action::Cancel,
            Icon::Close,
            15.,
            false,
        );
        let n = self.m.catalog.photos.len();
        if progress {
            let done = a.done();
            self.c.text(
                line(52.),
                if a.paused {
                    "分析已暂停"
                } else {
                    "正在本机分析"
                },
                13.,
                true,
                INK,
                Left,
            );
            self.c.text(
                line(52.),
                &format!("{} / {} 张", count(done), count(n)),
                12.,
                false,
                MUTED,
                Right,
            );
            let track = rect(r.x + 18., r.y + 89., r.w - 36., 5.);
            self.c.rounded(track, 2.5, HOVER);
            if done > 0 {
                let w = track.w * done.min(n) as f32 / n.max(1) as f32;
                self.c
                    .rounded(rect(track.x, track.y, w.max(4.), track.h), 2.5, JADE);
            }
            self.c.text(
                line(107.),
                "可关闭面板继续选片，翻片时分析会自动让行。",
                12.5,
                false,
                MUTED,
                Left,
            );
            self.c.text(
                line(131.),
                "按 B 查看进度，空格暂停或继续。",
                12.5,
                false,
                MUTED,
                Left,
            );
            let b = rect(r.x + 16., r.b() - 54., 74., 36.);
            self.button(b, Action::StopStudy, "停止", RAISED, TEXT);
            self.button(
                b.shift(84., 0.),
                Action::PauseStudy,
                if a.paused { "继续" } else { "暂停" },
                RAISED,
                TEXT,
            );
            self.button(
                rect(r.r() - 148., b.y, 132., 36.),
                Action::Cancel,
                "后台分析",
                JADE,
                DARK,
            );
        } else if let Some(report) = &a.report {
            let clear = rect(r.r() - 146., r.y + 8., 98., 30.);
            self.button_bg(clear, Action::ClearStudy, 0, HOVER, 6.);
            self.c
                .text(clear, "清除结果   R", 12., false, MUTED, Center);
            let n = self.m.review.bounds().len();
            self.c.text(
                line(44.),
                &format!(
                    "已分析 {} / {} 张   ·   跳过 {} 张   ·   {:.1} 秒",
                    count(a.measured),
                    count(n),
                    count(n.saturating_sub(a.measured)),
                    report.elapsed.as_secs_f32()
                ),
                12.,
                false,
                MUTED,
                Left,
            );
            for (i, view) in crate::model::Assistance::VIEWS.into_iter().enumerate() {
                let b = rect(r.x + 8., r.y + 77. + i as f32 * 35., r.w - 16., 33.);
                let value = a.counts[i];
                let active = self.m.review.view() == view;
                let fg = if value == 0 {
                    DIM
                } else if active {
                    JADE
                } else {
                    TEXT
                };
                if value > 0 {
                    self.button_bg(
                        b,
                        Action::View(view),
                        if active { TINT } else { 0 },
                        HOVER,
                        6.,
                    );
                }
                let key = rect(b.x + 10., b.cy() - 10., 20., 20.);
                self.c.rounded(key, 4., alpha(MUTED, 27));
                self.c
                    .text(key, &(i + 1).to_string(), 11.5, true, fg, Center);
                self.c.text(
                    rect(b.x + 40., b.y, 150., b.h),
                    view.title(),
                    13.,
                    active,
                    fg,
                    Left,
                );
                let desc = if view == View::Eyes && !report.eyes_available {
                    if a.basic_only {
                        "未开启".into()
                    } else {
                        "不可用".into()
                    }
                } else {
                    format!(
                        "{} {}",
                        count(value),
                        if view.grouped() { "组" } else { "张" }
                    )
                };
                self.c.text(b.inset(13., 0.), &desc, 12., false, fg, Right);
            }
            let note = if report.eyes_available {
                format!("{} 张已评估眼部   ·   E 放大复核", count(a.assessed))
            } else {
                "仅供参考，不会自动标记或删除照片。".into()
            };
            self.c.text(line(360.), &note, 12., false, MUTED, Left);
            self.c
                .fill(rect(r.x + 16., r.b() - 57., r.w - 32., 1.), LINE);
            self.menu_row(
                rect(r.x + 8., r.b() - 48., r.w - 16., 38.),
                Action::View(View::All),
                Icon::Grid,
                "查看全部照片",
                "0",
                TEXT,
            );
        } else {
            let rev = &self.m.review;
            let start = rev.pos.saturating_sub(1).min(rev.len().saturating_sub(3));
            let preview: Vec<_> = rev.visible.iter().skip(start).take(3).copied().collect();
            for (i, id) in preview.iter().copied().enumerate() {
                let tile = rect(
                    r.cx() - preview.len() as f32 * 52. + 2. + 104. * i as f32,
                    r.y + 47.,
                    100.,
                    68.,
                );
                self.sample(id, tile);
            }
            if preview.is_empty() {
                self.c.icon(
                    rect(r.x + 18., r.y + 47., r.w - 36., 68.),
                    Icon::Image,
                    28.,
                    DIM,
                );
            }
            self.c.text(
                line(126.),
                &format!(
                    "{} 个文件夹  ·  {} 张照片  ·  仅在本机分析",
                    self.m.catalog.folders.len(),
                    count(n)
                ),
                12.5,
                true,
                INK,
                Left,
            );
            self.c.text(
                line(153.),
                "整理连拍与相似照片，检查清晰度、曝光。",
                12.5,
                false,
                TEXT,
                Left,
            );
            self.c.text(
                line(175.),
                "结果仅供参考，不会自动标记或删除照片。",
                12.5,
                false,
                MUTED,
                Left,
            );
            self.c
                .fill(rect(r.x + 16., r.y + 209., r.w - 32., 1.), LINE);
            self.settings_switch(
                rect(r.x + 8., r.y + 216., r.w - 16., 37.),
                Action::StudyEyes,
                Icon::Search,
                "检测疑似闭眼    E",
                !a.basic_only,
            );
            self.button(
                rect(r.x + 17., r.b() - 54., r.w - 34., 37.),
                Action::Study,
                "开始分析    Enter",
                JADE,
                DARK,
            );
        }
    }

    pub(super) fn insight_tag(&mut self, id: usize, r: Rect, view: Rect) {
        let Some(report) = &self.m.assist.report else {
            return;
        };
        if r.w < 72. || r.h < 54. {
            return;
        }
        let cover = self.m.cover(id);
        let (label, ink) = if let Some(g) = cover.and_then(|v| report.group(v)) {
            let n = g
                .ids
                .iter()
                .filter(|i| self.m.review.bounds().contains(i))
                .count();
            (format!("{} 张", count(n)), 0xedfff9)
        } else if report.quality(id).is_some_and(|q| q.portrait.closed) {
            ("疑似闭眼".into(), 0xffc482)
        } else if report.preferred(id) {
            ("推荐".into(), 0x9ff2ce)
        } else if let Some(q) = report.quality(id) {
            if q.soft() {
                ("偏软".into(), 0xffc482)
            } else if q.dark() {
                ("偏暗".into(), 0xffc482)
            } else if q.bright() {
                ("偏亮".into(), 0xffc482)
            } else if report.group(self.m.review.view()).is_some()
                && let Some(s) = q.sharpness
            {
                (format!("清晰 {s}"), 0xf6f6f6)
            } else {
                return;
            }
        } else {
            return;
        };
        let wide = estimated(&label, 11.) + if cover.is_some() { 36. } else { 17. };
        // Never cover a tile's pick/selection hit areas, or its rating.
        let small = r.w < 76. || r.h < 72.;
        let reserved = if small {
            32.
        } else if self.m.review.ratings[id] > 0 {
            48.
        } else {
            12.
        };
        if wide + reserved > r.w || small && cover.is_none() {
            return;
        }
        let b = rect(
            r.r() - wide - 6.,
            if small { r.y + 5. } else { r.b() - 28. },
            wide,
            22.,
        );
        self.c.rounded(
            b,
            5.,
            if cover.is_some() {
                0xe11d4f40
            } else {
                0xd0181a1c
            },
        );
        let mut text = b;
        if let Some(v) = cover {
            self.hit(b.intersection(view), Action::View(v));
            self.c
                .icon(rect(b.x + 4., b.y, 17., b.h), Icon::Copy, 14., ink);
            text.x += 16.;
            text.w -= 16.;
        }
        self.c.text(text, &label, 11., true, ink, Center);
    }
}
