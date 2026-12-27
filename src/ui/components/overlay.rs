//! Non-interactive surfaces. Actions belong to the controls drawn inside
//! them; hints and notifications never add a hit region.
use super::Canvas;
use crate::{
    geometry::{Rect, rect},
    paint::Align::Center,
    style::*,
};

pub struct Dialog;

impl Dialog {
    pub fn draw(c: &Canvas, window: Rect, width: f32, height: f32) -> Rect {
        let r = window.centered(width, height);
        c.fill(window, SCRIM);
        c.rounded(r.shift(0., 10.).inset(-3., -4.), 18., SHADOW);
        c.rounded(r, 14., FLOATING);
        c.outline(r, 14., BORDER, 1.);
        r
    }
}

/// Fast approximate text width for positioning. DirectWrite still handles
/// glyph shaping, truncation and clipping inside the chosen rectangle.
pub fn estimated(text: &str, size: f32) -> f32 {
    text.chars()
        .map(|c| if c.is_ascii() { size * 0.59 } else { size })
        .sum()
}

pub struct Tooltip;

impl Tooltip {
    fn bounds(area: Rect, anchor: Rect, text: &str) -> Rect {
        let margin = 8.;
        let w = (estimated(text, 12.) + 28.).min((area.w - 2. * margin).max(0.));
        let x = (anchor.cx() - w * 0.5).clamp(
            area.x + margin,
            (area.r() - w - margin).max(area.x + margin),
        );
        let y = if anchor.y < area.y + 80. {
            anchor.b() + 10.
        } else {
            anchor.y - 40.
        };
        let y = y.clamp(
            area.y + margin,
            (area.b() - 30. - margin).max(area.y + margin),
        );
        rect(x, y, w, 30.)
    }

    pub fn draw(c: &mut Canvas, area: Rect, anchor: Rect, text: &str) {
        let tip = Self::bounds(area, anchor, text);
        c.rounded(tip, 6., alpha(ACTIVE_TAB, 250));
        c.outline(tip, 6., HAIRLINE, 1.);
        c.text(tip, text, 12., false, INK, Center);
    }
}

pub struct Toast;

impl Toast {
    fn bounds(window: Rect, stage: Rect, text: &str) -> Rect {
        // A long notification can extend beyond the active comparison pane.
        let w = (estimated(text, 13.).max(80.) + 40.).min((window.w - 70.).max(0.));
        let x = (stage.cx() - w * 0.5)
            .clamp(window.x + 12., (window.r() - w - 12.).max(window.x + 12.));
        rect(x, stage.b() - 66., w, 38.)
    }

    pub fn draw(c: &mut Canvas, window: Rect, stage: Rect, text: &str) {
        let r = Self::bounds(window, stage, text);
        c.rounded(r, 9., 0xf226272b);
        c.outline(r, 9., HAIRLINE, 1.);
        c.text(r.inset(10., 0.), text, 13., false, INK, Center);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_toast_in_narrow_candidate_pane_stays_visible() {
        let window = rect(0., 0., 820., 530.);
        let pane = rect(510., 60., 290., 400.);
        let r = Toast::bounds(window, pane, &"字".repeat(120));
        assert_eq!(r.intersection(window), r);
        assert_eq!(Toast::bounds(window, pane, "已保留").cx(), pane.cx());
    }

    #[test]
    fn tooltip_avoids_anchors_and_stays_inside_window() {
        let area = rect(0., 0., 820., 530.);
        let header = rect(0., 0., 40., 40.);
        let footer = rect(788., 487., 32., 32.);
        let below = Tooltip::bounds(area, header, "切换外观");
        let above = Tooltip::bounds(area, footer, "全屏对照");
        assert!(below.x >= 8. && below.y > header.b());
        assert!(above.r() <= 812. && above.b() < footer.y);
        let long = Tooltip::bounds(area, footer, &"一".repeat(120));
        assert_eq!(long.intersection(area), long);
    }
}
