use super::{Canvas, Component, Rect, State};
use crate::{geometry::rect, icons::Icon, paint::Align::Center, style::*};

/// The common background for buttons and compound controls such as tabs.
#[derive(Clone, Copy)]
pub struct ButtonFace {
    base: u32,
    hover: u32,
    radius: f32,
}

impl ButtonFace {
    pub const fn new(base: u32, hover: u32, radius: f32) -> Self {
        Self {
            base,
            hover,
            radius,
        }
    }

    pub const fn plain() -> Self {
        Self::new(0, HOVER, CONTROL_RADIUS)
    }

    pub const fn raised() -> Self {
        Self::new(RAISED, HOVER, CONTROL_RADIUS)
    }

    pub fn overlay() -> Self {
        Self::new(alpha(FLOATING, 238), HOVER, CONTROL_RADIUS)
    }

    /// Orange for an open tool or preference, jade for selected content.
    pub const fn toggle(on: bool) -> Self {
        Self::new(if on { ACCENT_BG } else { 0 }, HOVER, CONTROL_RADIUS)
    }

    pub const fn selection(on: bool) -> Self {
        Self::new(if on { TINT } else { 0 }, HOVER, CONTROL_RADIUS)
    }

    pub const fn mark(on: bool, tint: u32) -> Self {
        Self::new(if on { tint } else { 0 }, HOVER, CONTROL_RADIUS)
    }

    fn fill(self, state: State) -> u32 {
        match state {
            State::Disabled => 0,
            // Selection must survive hover/press, including when an open
            // menu shares its trigger's action. Feedback is drawn on top.
            _ if matches!(self.base, ACCENT_BG | TINT | DANGER_BG) => self.base,
            // Filled actions use inverse text, so a neutral press background
            // would make their labels disappear in both palettes.
            State::Pressed => match self.base {
                ACCENT => ACCENT_PRESSED,
                DANGER => DANGER_PRESSED,
                _ => PRESSED,
            },
            State::Hovered => self.hover,
            State::Idle => self.base,
        }
    }
}

impl Component for ButtonFace {
    fn draw(self, c: &mut Canvas, r: Rect, state: State) {
        let color = self.fill(state);
        if color != 0 {
            c.rounded(r, self.radius, color);
        }
        let tint = match self.base {
            ACCENT_BG => ACCENT,
            TINT => JADE,
            DANGER_BG => DANGER,
            _ => return,
        };
        let opacity = match state {
            State::Hovered => 17,
            State::Pressed => 31,
            _ => return,
        };
        c.rounded(r, self.radius, alpha(tint, opacity));
    }
}

pub struct Button<'a> {
    label: &'a str,
    face: ButtonFace,
    ink: u32,
    icon: Option<Icon>,
}

impl<'a> Button<'a> {
    fn new(label: &'a str, base: u32, ink: u32) -> Self {
        let over = match base {
            ACCENT => ACCENT_HOVER,
            DANGER => DANGER_HOVER,
            _ => HOVER,
        };
        Self {
            label,
            face: ButtonFace::new(base, over, CONTROL_RADIUS),
            ink,
            icon: None,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn primary(label: &'a str) -> Self {
        Self::new(label, ACCENT, DARK)
    }
    pub fn secondary(label: &'a str) -> Self {
        Self::new(label, RAISED, TEXT)
    }
    pub fn danger(label: &'a str) -> Self {
        Self::new(label, DANGER, DARK)
    }
    pub fn quiet(label: &'a str) -> Self {
        Self::new(label, 0, MUTED)
    }

    fn label_color(&self, state: State) -> u32 {
        match state {
            State::Disabled => DIM,
            State::Hovered | State::Pressed if self.ink == MUTED => INK,
            _ => self.ink,
        }
    }
}

impl Component for Button<'_> {
    fn draw(self, c: &mut Canvas, r: Rect, state: State) {
        if state == State::Disabled && self.face.base != 0 {
            c.rounded(r, CONTROL_RADIUS, alpha(MUTED, 24));
        } else {
            self.face.draw(c, r, state);
        }
        if self.face.base == RAISED && state != State::Disabled {
            c.outline(r.inset(0.5, 0.5), CONTROL_RADIUS, alpha(INK, 20), 1.);
        }
        let ink = self.label_color(state);
        let mut label = r;
        if let Some(icon) = self.icon {
            let width = super::estimated(self.label, LABEL_SIZE) + 26.;
            c.icon(rect(r.cx() - width * 0.5, r.y, 18., r.h), icon, 18., ink);
            label.x += 26.;
            label.w -= 26.;
        }
        c.text(label, self.label, LABEL_SIZE, true, ink, Center);
    }
}

pub struct IconButton {
    icon: Icon,
    size: f32,
    selected: bool,
}

impl IconButton {
    pub fn new(icon: Icon, size: f32) -> Self {
        Self {
            icon,
            size,
            selected: false,
        }
    }
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}

impl Component for IconButton {
    fn draw(self, c: &mut Canvas, r: Rect, state: State) {
        ButtonFace::toggle(self.selected).draw(c, r, state);
        let color = match state {
            State::Disabled => DIM,
            _ if self.selected => ACCENT,
            State::Hovered => INK,
            _ => TEXT,
        };
        c.icon(r, self.icon, self.size, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_and_pressed_states_override_the_normal_fill() {
        let face = Button::primary("完成").face;
        assert_eq!(face.fill(State::Idle), ACCENT);
        assert_eq!(face.fill(State::Hovered), ACCENT_HOVER);
        assert_eq!(face.fill(State::Pressed), ACCENT_PRESSED);
        assert_eq!(face.fill(State::Disabled), 0);
        let danger = Button::danger("删除").face;
        assert_eq!(danger.fill(State::Hovered), DANGER_HOVER);
        assert_eq!(ButtonFace::plain().fill(State::Idle), 0);
        assert_eq!(ButtonFace::plain().fill(State::Pressed), PRESSED);
    }

    #[test]
    fn selected_controls_keep_their_identity_during_pointer_feedback() {
        for state in [State::Idle, State::Hovered, State::Pressed] {
            assert_eq!(ButtonFace::toggle(true).fill(state), ACCENT_BG);
            assert_eq!(ButtonFace::selection(true).fill(state), TINT);
            assert_eq!(ButtonFace::mark(true, DANGER_BG).fill(state), DANGER_BG);
        }
        assert_eq!(ButtonFace::selection(false).fill(State::Hovered), HOVER);
        assert_eq!(ButtonFace::selection(true).fill(State::Disabled), 0);
    }

    fn luminance(rgb: u32) -> f64 {
        let linear = |shift: u32| {
            let v = ((rgb >> shift) & 255) as f64 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0)
    }

    #[test]
    fn enabled_button_text_keeps_contrast_in_both_palettes() {
        for palette in [Palette::Dark, Palette::Light] {
            for button in [
                Button::primary("open"),
                Button::secondary("cancel"),
                Button::danger("remove"),
                Button::quiet("later"),
            ] {
                for state in [State::Idle, State::Hovered, State::Pressed] {
                    let bg = button.face.fill(state);
                    let bg = if bg == 0 { FLOATING } else { bg };
                    let fg = luminance(palette.resolve(button.label_color(state)));
                    let bg = luminance(palette.resolve(bg));
                    let contrast = (bg.max(fg) + 0.05) / (bg.min(fg) + 0.05);
                    assert!(
                        contrast >= 4.5,
                        "{palette:?} {} {state:?} {contrast:.2}",
                        button.label
                    );
                }
            }
        }
    }
}
