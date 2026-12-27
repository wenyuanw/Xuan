use super::{Canvas, Component, Rect, State};
use crate::{icons::Icon, paint::Align::Center, style::*};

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

    pub const fn plain(radius: f32) -> Self {
        Self::new(0, HOVER, radius)
    }

    fn fill(self, state: State) -> u32 {
        match state {
            State::Disabled => 0,
            // Filled actions use inverse text, so a neutral press background
            // would make their labels disappear in both palettes.
            State::Pressed => match self.base {
                ACCENT => ACCENT_PRESSED,
                JADE => JADE_PRESSED,
                DANGER => DANGER_PRESSED,
                INK => MUTED,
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
    }
}

pub struct Button<'a> {
    label: &'a str,
    face: ButtonFace,
    ink: u32,
}

impl<'a> Button<'a> {
    pub fn new(label: &'a str, base: u32, ink: u32) -> Self {
        let over = match base {
            ACCENT => ACCENT_HOVER,
            JADE => JADE_HOVER,
            DANGER => DANGER_HOVER,
            _ => HOVER,
        };
        Self {
            label,
            face: ButtonFace::new(base, over, 7.),
            ink,
        }
    }

    pub fn primary(label: &'a str) -> Self {
        Self::new(label, ACCENT, DARK)
    }
    pub fn secondary(label: &'a str) -> Self {
        Self::new(label, RAISED, TEXT)
    }
    pub fn positive(label: &'a str) -> Self {
        Self::new(label, JADE, DARK)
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
        self.face.draw(c, r, state);
        c.text(r, self.label, 13., true, self.label_color(state), Center);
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
        ButtonFace::new(if self.selected { ACCENT_BG } else { 0 }, HOVER, 7.).draw(c, r, state);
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
        let danger = Button::new("删除", DANGER, DARK).face;
        assert_eq!(danger.fill(State::Hovered), DANGER_HOVER);
        assert_eq!(ButtonFace::plain(6.).fill(State::Idle), 0);
        assert_eq!(ButtonFace::plain(6.).fill(State::Pressed), PRESSED);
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
                Button::positive("keep"),
                Button::new("remove", DANGER, DARK),
                Button::new("apply", TINT, JADE),
                Button::quiet("later"),
                Button {
                    label: "welcome",
                    face: ButtonFace::new(INK, TEXT, 9.),
                    ink: DARK,
                },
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
