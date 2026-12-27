use super::{ButtonFace, Canvas, Component, Rect, State};
use crate::{
    geometry::rect,
    icons::Icon,
    paint::Align::{Left, Right},
    style::*,
};

/// Menu labels and trailing shortcuts share one highlight and one hit box.
pub struct MenuItem<'a> {
    icon: Icon,
    label: &'a str,
    key: &'a str,
    tint: u32,
}

impl<'a> MenuItem<'a> {
    pub fn new(icon: Icon, label: &'a str, key: &'a str, tint: u32) -> Self {
        Self {
            icon,
            label,
            key,
            tint,
        }
    }

    /// Share the whole-row highlight with the switch. Reserve its trailing
    /// control before laying out text so long labels cannot run under it.
    pub(super) fn draw_row(self, c: &mut Canvas, r: Rect, state: State, trailing: f32) {
        ButtonFace::plain(6.).draw(c, r, state);
        let r = Rect {
            w: (r.w - trailing).max(0.),
            ..r
        };
        let ink = match state {
            State::Disabled => DIM,
            State::Pressed if self.tint == DANGER => DANGER_HOVER,
            _ => self.tint,
        };
        c.icon(rect(r.x + 8., r.y, 24., r.h), self.icon, 17., ink);
        let key_width = (r.w - 41. - 12.).clamp(0., 86.);
        let reserve = if self.key.is_empty() {
            7.
        } else {
            key_width + 12.
        };
        c.text(
            rect(r.x + 41., r.y, (r.w - 41. - reserve).max(0.), r.h),
            self.label,
            13.,
            false,
            ink,
            Left,
        );
        if !self.key.is_empty() && key_width > 0. {
            c.text(
                rect(r.r() - reserve, r.y, key_width, r.h),
                self.key,
                12.,
                false,
                if matches!(state, State::Hovered | State::Pressed) {
                    TEXT
                } else {
                    MUTED
                },
                Right,
            );
        }
    }
}

impl Component for MenuItem<'_> {
    fn draw(self, c: &mut Canvas, r: Rect, state: State) {
        self.draw_row(c, r, state, 0.);
    }
}

/// The caller chooses an anchor, then uses the final rectangle for both
/// child layout and input clipping. The selection bar uses the same surface.
pub struct Popover;

impl Popover {
    pub fn place(area: Rect, desired: Rect) -> Rect {
        let x = area.x + 10.;
        let y = area.y + 9.;
        rect(
            desired.x.clamp(x, (area.r() - desired.w - 10.).max(x)),
            desired.y.clamp(y, (area.b() - desired.h - 9.).max(y)),
            desired.w,
            desired.h,
        )
    }

    pub fn draw(c: &Canvas, r: Rect) {
        Self::panel(c, r, 12., 0.6, [(8., 9), (5., 14), (2., 20)]);
    }

    pub fn selection_bar(c: &Canvas, r: Rect) {
        Self::panel(c, r, 13., 0.5, [(9., 9), (5., 14), (2., 18)]);
    }

    fn panel(c: &Canvas, r: Rect, radius: f32, spread: f32, layers: [(f32, u8); 3]) {
        for (offset, opacity) in layers {
            let grow = offset * spread;
            c.rounded(
                r.shift(0., offset).inset(-grow, -grow),
                radius + grow,
                alpha(SHADOW_RGB, opacity),
            );
        }
        c.rounded(r, radius, FLOATING);
        c.outline(r, radius, BORDER, 1.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popover_fits_an_offset_viewport_at_both_edges() {
        let area = rect(45., 20., 820., 530.);
        assert_eq!(
            Popover::place(area, rect(-20., 5., 344., 449.)),
            rect(55., 29., 344., 449.)
        );
        assert_eq!(
            Popover::place(area, rect(835., 472., 344., 449.)),
            rect(511., 92., 344., 449.)
        );
    }
}
