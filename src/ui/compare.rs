use super::*;

impl Ui<'_> {
    pub(super) fn comparison(&mut self) {
        let area = self.l.reference;
        let gap = self.l.divider;
        self.hit(area, Action::Reference);
        self.hit(gap, Action::Divider);
        if !self.m.full {
            self.c.fill(area, PAPER);
            self.c.fill(self.l.stage, PAPER);
            self.pane_title(true);
            self.pane_title(false);
        }
        self.c.clip(area);
        if let Some((k, f)) = self.m.reference_image() {
            let zoom = self.m.pane_zoom(true);
            let ready = self
                .c
                .image(k, f, zoom.dest(self.m.reference_fit()), 0., 1.);
            if !ready {
                self.c
                    .text(area, "无法显示参照图", 14., false, TEXT, Center);
            } else if zoom.active() && k.level != Level::Full {
                let msg = if self.m.loader.failed(k.at(Level::Full)).is_some() {
                    "全尺寸图像不可用"
                } else {
                    "加载全尺寸…"
                };
                let r = rect(area.r() - 147., area.b() - 44., 128., 27.);
                self.c.rounded(r, 6., 0xc21b1b20);
                self.c.text(r, msg, 12., false, TEXT, Center);
            }
        } else if self
            .m
            .reference_key()
            .and_then(|k| self.m.loader.failed(k))
            .is_some()
        {
            self.c
                .text(area, "无法显示参照图", 14., false, MUTED, Center);
        } else {
            self.c.icon(area, Icon::Image, 39., DIM);
        }
        self.c.unclip();
        let active = self.hot(Action::Divider) || self.m.pressed == Action::Divider;
        if active || !self.m.full || self.m.full_controls {
            self.c.rounded(
                gap.centered(if active { 4. } else { 3. }, if active { 46. } else { 31. }),
                2.,
                if active { JADE } else { alpha(MUTED, 128) },
            );
        }
    }

    fn pane_title(&mut self, left: bool) {
        let pin = self.m.reference().unwrap();
        let area = if left { self.l.reference } else { self.l.stage };
        let cy = (area.y + self.l.header.b()) * 0.5;
        let compact = area.w < 345.;
        let label = rect(area.x, cy - 11.5, if compact { 39. } else { 59. }, 23.);
        let fg = if left { TEXT } else { JADE };
        self.c.rounded(label, 4., if left { RAISED } else { TINT });
        if !compact {
            self.c.icon(
                rect(label.x + 6., label.y, 15., 23.),
                if left { Icon::Pin } else { Icon::Image },
                14.,
                fg,
            );
        }
        let text = if compact {
            label
        } else {
            rect(label.x + 21., label.y, 35., 23.)
        };
        self.c.text(
            text,
            if left { "参照" } else { "当前" },
            11.5,
            true,
            fg,
            Center,
        );
        let file = if left {
            &self.m.catalog.photos[pin.id]
        } else {
            self.m.current().unwrap()
        };
        let mut end = area.r();
        if left {
            let swap = rect(
                end - if compact { 31. } else { 64. },
                cy - 15.,
                if compact { 31. } else { 64. },
                30.,
            );
            self.button_bg(swap, Action::Swap, 0, HOVER, 6.);
            self.c
                .icon(rect(swap.x, swap.y, 31., 30.), Icon::Swap, 16., TEXT);
            if !compact {
                self.c.text(
                    rect(swap.x + 29., swap.y, 32., 30.),
                    "交换",
                    12.,
                    false,
                    TEXT,
                    Left,
                );
            }
            end = swap.x;
        } else {
            let index = if compact {
                format!("{}", self.m.review.pos + 1)
            } else {
                format!(
                    "{}   /   {}",
                    count(self.m.review.pos + 1),
                    count(self.m.review.len())
                )
            };
            let tw = estimated(&index, 12.) + 8.;
            let arrows = area.w >= 380.;
            let step = if arrows { 28. } else { 0. };
            let pos = rect(end - tw - step, cy - 15., tw, 30.);
            self.c.text(pos, &index, 12., true, MUTED, Center);
            if arrows {
                for (x, action, icon, dir) in [
                    (pos.x - step, Action::Prev, Icon::Prev, -1),
                    (pos.r(), Action::Next, Icon::Next, 1),
                ] {
                    let r = rect(x, pos.y, step, 30.);
                    if self.m.can_step(dir) {
                        self.button_bg(r, action, 0, HOVER, 6.);
                        self.c.icon(r, icon, 14., TEXT);
                    } else {
                        self.c.icon(r, icon, 14., alpha(DIM, 110));
                    }
                }
            }
            end = pos.x - step;
        }
        let x = label.r() + if compact { 7. } else { 11. };
        let name = file.source(if left { pin.jpg } else { self.m.jpg }).name();
        let id = if left {
            pin.id
        } else {
            self.m.review.id().unwrap()
        };
        if self.m.review.view().inside_group() && end - x > 139. {
            let btn = rect(end - 80., cy - 13., 74., 26.);
            let act = Action::ChooseMember(left);
            self.button_bg(btn, act, TINT, HOVER, 5.);
            self.c.text(
                btn,
                if left { "选定左图" } else { "选定右图" },
                12.,
                true,
                JADE,
                Center,
            );
            end -= 84.;
        }
        if end - x > 175.
            && let Some(report) = &self.m.assist.report
            && let Some(q) = report.quality(id)
        {
            let detail = q.sharpness.map_or_else(|| "—".into(), |s| s.to_string());
            let best = report.preferred(id);
            let label = if best {
                format!("推荐 · {detail}")
            } else {
                format!("清晰 {detail}")
            };
            let badge = rect(end - 83., cy - 11., 75., 22.);
            self.c.rounded(badge, 5., if best { TINT } else { RAISED });
            self.c.text(
                badge,
                &label,
                11.,
                true,
                if best { JADE } else { MUTED },
                Center,
            );
            end -= 88.;
        }
        let toggle = !left && file.jpeg.is_some() && end - x > 197.;
        let width = if toggle {
            (estimated(name, 12.5) + 6.).clamp(83., end - x - 101.)
        } else {
            (end - x - 6.).max(10.)
        };
        let file_rect = rect(x, cy - 15., width, 30.);
        if !left {
            self.hit(file_rect, Action::Reveal);
        }
        self.c.text(
            file_rect,
            name,
            12.5,
            true,
            if !left && self.hot(Action::Reveal) {
                JADE
            } else {
                INK
            },
            Left,
        );
        if toggle {
            self.source_switch(file_rect.r() + 8., cy);
        }
    }

    pub(super) fn compare_footer(&mut self) {
        let r = self.l.foot;
        self.c.fill(r, STAGE);
        let actions = self.review_buttons(r);
        let pin = rect(16., r.cy() - 16., 108., 32.);
        self.button_bg(pin, Action::Pin, JADE, JADE, 7.);
        if self.hot(Action::Pin) {
            self.c.rounded(pin, 7., alpha(DARK, 28));
        }
        let color = if self.m.pressed == Action::Pin {
            INK
        } else {
            DARK
        };
        self.c
            .icon(rect(pin.x + 10., pin.y, 18., pin.h), Icon::Pin, 17., color);
        self.c.text(
            rect(pin.x + 35., pin.y, 68., pin.h),
            "设为参照",
            13.,
            true,
            color,
            Left,
        );
        let link = rect(pin.r() + 9., pin.y, 104., pin.h);
        let linked = self.m.pair.linked;
        self.button_bg(link, Action::Link, 0, HOVER, 7.);
        let fg = if linked { JADE } else { MUTED };
        self.c.icon(
            rect(link.x + 10., link.y, 18., link.h),
            if linked { Icon::Link } else { Icon::Unlink },
            17.,
            fg,
        );
        self.c.text(
            rect(link.x + 34., link.y, 66., link.h),
            if linked {
                "同步缩放"
            } else {
                "独立缩放"
            },
            13.,
            linked,
            fg,
            Left,
        );
        self.details(r, actions.r(), None);
    }
}
