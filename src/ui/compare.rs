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
            let linked = self.m.pair.linked;
            let link = rect(end - 31., cy - 15., 31., 30.);
            self.show(
                link,
                Action::Link,
                ButtonFace::new(if linked { TINT } else { 0 }, HOVER, 6.),
            );
            self.c.icon(
                link,
                if linked { Icon::Link } else { Icon::Unlink },
                17.,
                if linked { JADE } else { TEXT },
            );
            self.show(
                link.shift(-35., 0.),
                Action::Swap,
                IconButton::new(Icon::Swap, 17.),
            );
            end -= 68.;
        } else {
            let width = if compact { 31. } else { 92. };
            let btn = rect(end - width, cy - 14., width, 28.);
            self.show(btn, Action::Pin, ButtonFace::new(TINT, HOVER, 6.));
            self.c
                .icon(rect(btn.x, btn.y, 31., 28.), Icon::Pin, 16., JADE);
            if !compact {
                self.c.text(
                    rect(btn.x + 31., btn.y, 59., 28.),
                    "设为参照",
                    12.5,
                    true,
                    JADE,
                    Left,
                );
            }
            end = btn.x;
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
            self.show(btn, act, ButtonFace::new(TINT, HOVER, 5.));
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
        let file_rect = rect(x, cy - 15., (end - x - 6.).max(10.), 30.);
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
    }
}
