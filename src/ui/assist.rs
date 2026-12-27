use super::*;
use crate::analysis::View;
impl Ui<'_> {
    pub(super) fn assist_panel(&mut self) {
        let a = &self.m.assist;
        let ready = a.report.is_some() && a.progress.is_none();
        let r = self.card(584., if ready { 454. } else { 330. });
        let x = r.x + 30.;
        let w = r.w - 60.;
        self.c
            .icon(rect(x, r.y + 21., 24., 36.), Icon::Spark, 22., JADE);
        self.c.text(
            rect(x + 35., r.y + 21., w - 78., 36.),
            "辅助选片",
            19.,
            true,
            INK,
            Left,
        );
        self.tool(
            rect(r.r() - 55., r.y + 20., 32., 32.),
            Action::Cancel,
            Icon::Close,
            16.,
            false,
        );
        let n = self.m.catalog.photos.len();
        let cap = rect(x, r.y + 64., w, 24.);
        let bottom = r.b() - 62.;
        if a.progress.is_some() {
            let done = a.done();
            self.c.text(
                cap,
                if a.paused {
                    "分析已暂停"
                } else {
                    "正在本机分析，翻片时自动让行"
                },
                13.,
                false,
                TEXT,
                Left,
            );
            self.c.text(
                rect(x, r.y + 108., w, 41.),
                &format!("{}   /   {} 张", count(done), count(n)),
                22.,
                true,
                INK,
                Left,
            );
            let track = rect(x, r.y + 163., w, 5.);
            self.c.rounded(track, 2.5, HOVER);
            if done > 0 {
                self.c.rounded(
                    rect(track.x, track.y, w * done as f32 / n.max(1) as f32, track.h),
                    2.5,
                    JADE,
                )
            }
            self.c.text(
                rect(x, r.y + 181., w, 30.),
                "可关掉面板继续选片。按 B 回来看进度，空格暂停或继续。",
                13.,
                false,
                MUTED,
                Left,
            );
            self.button(
                rect(x, bottom, 94., 36.),
                Action::StopStudy,
                "停止",
                RAISED,
                TEXT,
            );
            self.button(
                rect(r.r() - 264., bottom, 90., 36.),
                Action::PauseStudy,
                if a.paused { "继续" } else { "暂停" },
                RAISED,
                TEXT,
            );
            self.button(
                rect(r.r() - 164., bottom, 134., 36.),
                Action::Cancel,
                "后台分析",
                JADE,
                DARK,
            );
        } else if let Some(report) = &a.report {
            self.button(
                rect(r.r() - 175., r.y + 21., 106., 31.),
                Action::ClearStudy,
                "清除分析   R",
                0,
                MUTED,
            );
            let scope = if self.m.review.folder().is_some() {
                "仅当前文件夹"
            } else {
                "全部文件夹"
            };
            let bounds = self.m.review.bounds();
            let n = bounds.len();
            let measured = bounds
                .clone()
                .filter(|&id| report.quality(id).is_some())
                .count();
            let subtitle = format!(
                "{}    ·    已分析 {} / {} 张    ·    跳过 {} 张    ·    {:.1} 秒",
                scope,
                count(measured),
                count(n),
                count(n - measured),
                report.elapsed.as_secs_f32()
            );
            self.c.text(cap, &subtitle, 13., false, MUTED, Left);
            for (i, (view, label)) in [
                (View::Bursts, "连拍分组"),
                (View::Similar, "相似照片"),
                (View::Best, "组内推荐"),
                (View::Soft, "疑似模糊"),
                (View::Dark, "暗部偏多"),
                (View::Bright, "高光偏多"),
                (View::Copies, "相同预览"),
                (View::Eyes, "疑似闭眼"),
            ]
            .into_iter()
            .enumerate()
            {
                let value = report
                    .select(view, bounds.clone())
                    .iter()
                    .filter(|&&v| v)
                    .count();
                let b = rect(
                    x + (i % 2) as f32 * 268.,
                    r.y + 108. + (i / 2) as f32 * 59.,
                    256.,
                    49.,
                );
                let act = Action::View(view);
                let active = self.m.review.view() == view;
                if value > 0 {
                    self.button_bg(b, act, if active { TINT } else { RAISED }, HOVER, 8.);
                } else {
                    self.c.rounded(b, 8., SURFACE);
                }
                let fg = if value == 0 {
                    DIM
                } else if active || self.hot(act) {
                    JADE
                } else {
                    INK
                };
                let num = rect(b.x + 12., b.y + 13., 22., 23.);
                self.c.rounded(num, 5., alpha(MUTED, 27));
                self.c
                    .text(num, &(i + 1).to_string(), 11.5, true, fg, Center);
                self.c.text(
                    rect(num.r() + 11., b.y, 114., b.h),
                    label,
                    13.,
                    true,
                    fg,
                    Left,
                );
                let no_eyes = view == View::Eyes && !report.eyes_available;
                let suffix = if view.grouped() { "组" } else { "张" };
                self.c.text(
                    rect(b.r() - 104., b.y, 88., b.h),
                    &if no_eyes {
                        if a.basic_only {
                            "未开启".into()
                        } else {
                            "不可用".into()
                        }
                    } else {
                        format!("{} {suffix}", count(value))
                    },
                    12.,
                    false,
                    fg,
                    Right,
                );
            }
            self.c.text(
                rect(x, r.y + 345., w, 30.),
                "双击展开，C 对照。K 保留当前图，将组内其余未标记照片设为待删。",
                13.,
                false,
                TEXT,
                Left,
            );
            let note = if report.eyes_available {
                let assessed = bounds
                    .clone()
                    .filter(|&i| report.quality(i).is_some_and(|q| q.portrait.assessed > 0))
                    .count();
                format!("{} 张已评估眼部 · E 放大复核", count(assessed))
            } else {
                "分析仅供参考，未更改选片记录。".into()
            };
            self.c
                .text(rect(x, bottom, 277., 35.), &note, 12., false, MUTED, Left);
            self.button(
                rect(r.r() - 262., bottom, 108., 35.),
                Action::View(View::All),
                "回到全部   0",
                0,
                TEXT,
            );
            self.button(
                rect(r.r() - 145., bottom, 115., 35.),
                Action::Cancel,
                "完成",
                RAISED,
                TEXT,
            );
        } else {
            self.c.text(
                cap,
                &format!(
                    "{} 个文件夹   ·   {} 张照片   ·   只在本机运行",
                    self.m.catalog.folders.len(),
                    count(n)
                ),
                13.,
                false,
                MUTED,
                Left,
            );
            for (i, (ico, label)) in [
                (Icon::Grid, "按拍摄时间整理连拍，跨文件夹查找相似画面"),
                (Icon::Compare, "依据清晰度和曝光给出组内推荐，支持逐张对照"),
                (Icon::Flag, "仅本次浏览有效，不会自动标记、移动或删除照片"),
            ]
            .into_iter()
            .enumerate()
            {
                let row = rect(x, r.y + 106. + i as f32 * 38., w, 34.);
                self.c.icon(rect(x, row.y, 23., row.h), ico, 17., JADE);
                self.c.text(
                    rect(x + 35., row.y, w - 35., row.h),
                    label,
                    13.5,
                    false,
                    TEXT,
                    Left,
                );
            }
            self.c.fill(rect(x, r.y + 241., w, 1.), LINE);
            let box_ = rect(x, bottom, 288., 36.);
            self.button_bg(box_, Action::StudyEyes, 0, HOVER, 6.);
            let tick = rect(x + 4., bottom + 9., 18., 18.);
            if a.basic_only {
                self.c.outline(tick, 4., MUTED, 1.);
            } else {
                self.c.rounded(tick, 4., JADE);
                self.c.icon(tick, Icon::Check, 14., DARK);
            }
            self.c.text(
                rect(x + 32., bottom, 248., 36.),
                "本机检测疑似闭眼    E",
                13.,
                false,
                TEXT,
                Left,
            );
            self.button(
                rect(r.r() - 188., bottom, 158., 36.),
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
