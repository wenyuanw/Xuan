use super::{ButtonFace, Canvas, Component, Rect, State};
use crate::{
    geometry::rect,
    icons::Icon,
    paint::Align::{Left, Right},
    style::*,
};

/// Menu labels and trailing shortcuts share one highlight and one hit box.
pub struct MenuItem<'a> {
    icon: Option<Icon>,
    label: &'a str,
    key: &'a str,
    tint: u32,
    selected: bool,
}

impl<'a> MenuItem<'a> {
    pub fn new(icon: Icon, label: &'a str, key: &'a str, tint: u32) -> Self {
        Self {
            icon: Some(icon),
            label,
            key,
            tint,
            selected: false,
        }
    }

    pub fn choice(label: &'a str, selected: bool, note: &'a str) -> Self {
        Self {
            icon: None,
            label,
            key: note,
            tint: TEXT,
            selected,
        }
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Share the whole-row highlight with the switch. Reserve its trailing
    /// control before laying out text so long labels cannot run under it.
    pub(super) fn draw_row(self, c: &mut Canvas, r: Rect, state: State, trailing: f32) {
        let selected = self.selected && state != State::Disabled;
        let content = self.tint == JADE;
        let face = if content {
            ButtonFace::selection(selected)
        } else {
            ButtonFace::toggle(selected)
        };
        face.draw(c, r, state);
        let r = Rect {
            w: (r.w - trailing).max(0.),
            ..r
        };
        let ink = match state {
            State::Disabled => DIM,
            _ if selected && !content => ACCENT,
            State::Pressed if self.tint == DANGER => DANGER_HOVER,
            _ => self.tint,
        };
        let start = if let Some(icon) = self.icon {
            c.icon(rect(r.x + 8., r.y, 24., r.h), icon, 17., ink);
            41.
        } else {
            12.
        };
        let mut r = r;
        if selected {
            c.icon(rect(r.r() - 34., r.y, 26., r.h), Icon::Check, 16., ink);
            r.w -= 28.;
        }
        let key_width = (r.w - start - 12.).clamp(0., 86.);
        let reserve = if self.key.is_empty() {
            7.
        } else {
            key_width + 12.
        };
        c.text(
            rect(r.x + start, r.y, (r.w - start - reserve).max(0.), r.h),
            self.label,
            LABEL_SIZE,
            selected,
            ink,
            Left,
        );
        if !self.key.is_empty() && key_width > 0. {
            c.text(
                rect(r.r() - reserve, r.y, key_width, r.h),
                self.key,
                12.,
                false,
                if state == State::Disabled {
                    DIM
                } else if matches!(state, State::Hovered | State::Pressed) {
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
    pub fn heading(c: &mut Canvas, panel: Rect, title: &str, note: &str) {
        let line = rect(panel.x + 17., panel.y + 8., panel.w - 34., 32.);
        let reserve = if note.is_empty() {
            0.
        } else {
            super::estimated(note, 12.) + 10.
        };
        c.text(
            Rect {
                w: (line.w - reserve).max(60.),
                ..line
            },
            title,
            MENU_TITLE_SIZE,
            true,
            INK,
            Left,
        );
        if !note.is_empty() {
            c.text(line, note, 12., false, MUTED, Right);
        }
    }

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
        for (offset, opacity) in [(8., 9), (5., 14), (2., 20)] {
            let grow = offset * 0.6;
            c.rounded(
                r.shift(0., offset).inset(-grow, -grow),
                POPOVER_RADIUS + grow,
                alpha(SHADOW_RGB, opacity),
            );
        }
        c.rounded(r, POPOVER_RADIUS, FLOATING);
        c.outline(r, POPOVER_RADIUS, BORDER, 1.);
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
