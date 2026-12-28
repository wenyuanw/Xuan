use super::{Canvas, Component, MenuItem, Rect, State};
use crate::{
    geometry::{Scale, pt, rect},
    icons::Icon,
    style::*,
};

/// The same selection mark on list rows and photographs. Only the unselected
/// outline needs a high-contrast backing on top of an image.
pub enum CheckBox {
    Normal,
    Focused,
    Disabled,
    Photo,
}

impl CheckBox {
    pub fn draw(self, c: &Canvas, r: Rect, checked: bool) {
        let radius = r.w * 0.24;
        if checked {
            c.rounded(r, radius, JADE);
            c.icon(r, Icon::Check, r.w * 0.74, DARK);
        } else {
            let edge = match self {
                Self::Normal => MUTED,
                Self::Focused => JADE,
                Self::Disabled => BORDER,
                Self::Photo => {
                    c.rounded(r, radius, alpha(PHOTO_BADGE, 84));
                    alpha(PHOTO_INK, 234)
                }
            };
            c.outline(r.inset(0.5, 0.5), radius, edge, 1.2);
        }
    }
}

/// A preference applies to the application, a photo selection to the album.
pub enum Card {
    Preference,
    Photo,
}

impl Card {
    pub fn draw(self, c: &Canvas, r: Rect, selected: bool, hot: bool) {
        let (fill, edge) = match self {
            Self::Preference => (ACCENT_BG, ACCENT),
            Self::Photo => (TINT, JADE),
        };
        c.rounded(
            r,
            CARD_RADIUS,
            if selected {
                fill
            } else if hot {
                RAISED
            } else {
                SURFACE
            },
        );
        c.outline(
            r,
            CARD_RADIUS,
            if selected {
                edge
            } else if hot {
                MUTED
            } else {
                LINE
            },
            if selected { 1.5 } else { 1. },
        );
    }
}

pub struct Switch<'a> {
    row: MenuItem<'a>,
    on: bool,
}

impl<'a> Switch<'a> {
    pub fn new(icon: Icon, label: &'a str, key: &'a str, on: bool) -> Self {
        Self {
            row: MenuItem::new(icon, label, key, TEXT),
            on,
        }
    }
}

impl Component for Switch<'_> {
    fn draw(self, c: &mut Canvas, r: Rect, state: State) {
        self.row.draw_row(c, r, state, 47.);
        let track = rect(r.r() - 44., r.cy() - 9., 34., 18.);
        let on = self.on;
        let track_color = match state {
            State::Disabled => LINE,
            _ if on => ACCENT,
            _ => SWITCH_OFF,
        };
        c.rounded(track, 9., track_color);
        c.circle(
            pt(track.x + if on { 25. } else { 9. }, track.cy()),
            6.5,
            match state {
                State::Disabled => DIM,
                _ if on => DARK,
                _ => PHOTO_INK,
            },
        );
    }
}

pub struct Slider {
    pub scale: Scale,
    pub value: f32,
}

impl Component for Slider {
    fn hit_rect(&self, r: Rect) -> Rect {
        r.inset(-3., 0.)
    }

    fn draw(self, c: &mut Canvas, r: Rect, state: State) {
        let x = self.scale.position(self.value, r.x, r.w);
        let bar = rect(r.x, r.cy() - 1.25, r.w, 2.5);
        let color = if state == State::Disabled {
            DIM
        } else {
            ACCENT
        };
        c.rounded(bar, 1.25, LINE);
        if x > r.x {
            c.rounded(rect(bar.x, bar.y, x - r.x, bar.h), 1.25, color);
        }
        let active = matches!(state, State::Hovered | State::Pressed);
        c.circle(pt(x, r.cy()), if active { 6.5 } else { 5.5 }, color);
    }
}

/// A bounded, non-interactive meter. Small nonzero amounts can be rendered
/// with a minimum width for long-running jobs and storage counters.
pub struct ProgressBar {
    ratio: f32,
    track: u32,
    fill: u32,
    minimum: f32,
}

impl ProgressBar {
    pub fn task(done: usize, total: usize) -> Self {
        Self::new(done as u64, total as u64, LINE, JADE).min_width(4.)
    }

    pub fn new(done: u64, total: u64, track: u32, fill: u32) -> Self {
        Self {
            ratio: done.min(total) as f32 / total.max(1) as f32,
            track,
            fill,
            minimum: 0.,
        }
    }

    pub fn min_width(mut self, minimum: f32) -> Self {
        self.minimum = minimum;
        self
    }

    fn width(&self, length: f32) -> f32 {
        if self.ratio <= 0. {
            0.
        } else {
            (length * self.ratio).max(self.minimum).min(length)
        }
    }

    pub fn draw(self, c: &Canvas, r: Rect) {
        let radius = r.h * 0.5;
        c.rounded(r, radius, self.track);
        let w = self.width(r.w);
        if w > 0. {
            c.rounded(rect(r.x, r.y, w, r.h), radius, self.fill);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loading_track_never_overflows() {
        let bar = |n, total| ProgressBar::new(n, total, LINE, ACCENT).min_width(4.);
        assert_eq!(bar(0, 0).width(100.), 0.);
        assert_eq!(bar(1, 100).width(100.), 4.);
        assert_eq!(bar(12, 10).width(100.), 100.);
        assert_eq!(bar(5, 10).width(2.), 2.);
    }
    #[test]
    fn pointer_can_reach_both_slider_endpoints() {
        let r = rect(540., 65., 98., 30.);
        let slider = Slider {
            value: 250.,
            scale: crate::geometry::GRID_WIDTH,
        };
        let bounds = slider.hit_rect(r);
        assert!(bounds.contains(pt(r.x, r.cy())));
        assert!(bounds.contains(pt(r.r(), r.cy())));
        assert!(!bounds.contains(pt(r.r() + 4., r.cy())));
    }
}
