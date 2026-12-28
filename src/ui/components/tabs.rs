use super::{ButtonFace, Canvas, Component, Rect, Row, State, estimated};
use crate::{geometry::rect, icons::Icon, paint::Align::*, style::*};

pub enum TabContent<'a> {
    Icon(Icon, &'a str, Option<f32>),
    Text(String),
    Count(&'a str, String),
}

pub struct Tab<'a> {
    pub target: Rect,
    pub selected: bool,
    pub tinted: bool,
    pub content: TabContent<'a>,
}

impl Tab<'_> {
    /// The visible faces have a gap, their click targets share an edge.
    pub fn row(
        c: &Canvas,
        bounds: Rect,
        n: usize,
        dpi: f32,
    ) -> impl Iterator<Item = (Rect, Rect)> + use<> {
        c.rounded(bounds, CONTROL_RADIUS + 3., WELL);
        let inner = bounds.inset(3., 3.);
        let mut targets = Row::new(inner, 0.);
        let mut faces = Row::new(inner, CONTROL_GAP);
        let width = (inner.w - CONTROL_GAP * (n as f32 - 1.)) / n as f32;
        (0..n).map(move |_| {
            let face = faces.take(width);
            // Snap both edges so fractional cell widths don't change the gap.
            let mut visible = face.snap(dpi);
            visible.w = (face.r() * dpi).round() / dpi - visible.x;
            (visible, targets.take(inner.w / n as f32))
        })
    }
}

impl Component for Tab<'_> {
    fn hit_rect(&self, _bounds: Rect) -> Rect {
        self.target
    }

    fn draw(self, c: &mut Canvas, r: Rect, state: State) {
        let selected = self.selected && state != State::Disabled;
        let fg = if state == State::Disabled {
            alpha(DIM, 142)
        } else if selected {
            c.rounded(
                r,
                CONTROL_RADIUS,
                if self.tinted { TINT } else { ACTIVE_TAB },
            );
            c.outline(r.inset(0.5, 0.5), CONTROL_RADIUS, alpha(INK, 16), 1.);
            if self.tinted { JADE } else { INK }
        } else {
            ButtonFace::new(0, alpha(INK, 14), CONTROL_RADIUS).draw(c, r, state);
            if state == State::Idle { MUTED } else { TEXT }
        };
        let accent = if selected && !self.tinted { ACCENT } else { fg };
        match self.content {
            TabContent::Icon(icon, label, size) => {
                let icon_box = if let Some(size) = size {
                    let content = r.centered(24. + estimated(label, size), r.h);
                    let x = content.x + 24.;
                    c.text(
                        rect(x, r.y, r.r() - x, r.h),
                        label,
                        size,
                        selected,
                        fg,
                        Left,
                    );
                    rect(content.x, r.y, 16., r.h)
                } else {
                    r
                };
                c.icon(icon_box, icon, 16., accent);
            }
            TabContent::Text(text) => c.text(r, &text, 12.5, selected, fg, Center),
            TabContent::Count(label, count) => {
                let top = rect(r.x, r.cy() - 22., r.w, 24.);
                let size = (r.w / estimated(&count, 1.)).clamp(10., 14.);
                c.text(top, &count, size, true, accent, Center);
                c.text(top.shift(0., 21.), label, 12., selected, fg, Center);
            }
        }
    }
}
