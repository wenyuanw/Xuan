//! Color roles shared by the native UI and renderer. Colors are RGB when
//! opaque, or ARGB with a nonzero alpha for an overlay. A zero fill on a
//! button means no background. Bitmaps never go through the UI palette.
pub const INK: u32 = 0xf1f2f4;
pub const TEXT: u32 = 0xc9cbd0;
pub const MUTED: u32 = 0x999ba4;
pub const DIM: u32 = 0x73767f;
pub const ACCENT: u32 = 0xffbe70;
pub const DANGER: u32 = 0xff8179;
pub const STAGE: u32 = 0x0d0e10;
pub const PANEL: u32 = 0x151619;
pub const SURFACE: u32 = 0x1b1d20;
pub const ORANGE: u32 = 0xff914e;
pub const JADE: u32 = 0x87e0c4;
pub const TINT: u32 = 0x20362f;
pub const PAPER: u32 = 0x121417;
pub const RAISED: u32 = 0x27282e;
pub const HOVER: u32 = 0x32343a;
pub const LINE: u32 = 0x303136;
pub const DARK: u32 = 0x121316;

pub const ACCENT_BG: u32 = 0x393026;
pub const DANGER_BG: u32 = 0x432c30;
pub const PRESSED: u32 = 0x41434b;
pub const FLOATING: u32 = 0x202126;
pub const BORDER: u32 = 0x44454a;
pub const WELL: u32 = 0x101115;
pub const ACTIVE_TAB: u32 = 0x34353b;
pub const ACCENT_HOVER: u32 = 0xffcf96;
pub const ACCENT_PRESSED: u32 = 0xffac4c;
pub const DANGER_HOVER: u32 = 0xff9a93;
pub const DANGER_PRESSED: u32 = 0xf07069;
pub const SWITCH_OFF: u32 = 0x51525a;
pub const SCRIM: u32 = 0x9e050608;
pub const SHADOW: u32 = 0x38000000;
pub const SHADOW_RGB: u32 = 0x0d1219;
pub const HAIRLINE: u32 = 0x30ffffff;
// Image badges stay readable on arbitrary photos, independent of the UI palette.
pub const PHOTO_BADGE: u32 = 0xd0181a1c;
pub const PHOTO_GROUP: u32 = 0xe11d4f40;
pub const PHOTO_INK: u32 = 0xfefefe;
pub const PHOTO_AMBER: u32 = 0xffc482;
pub const PHOTO_JADE: u32 = 0x9ff2ce;
pub const PHOTO_BADGE_RADIUS: f32 = 4.;
pub const WINDOW_CLOSE: u32 = 0xc42b36;

// Dimensions in logical pixels, shared across both palettes and all views.
pub const CONTROL_RADIUS: f32 = 6.;
pub const CARD_RADIUS: f32 = 8.;
pub const POPOVER_RADIUS: f32 = 12.;
pub const DIALOG_RADIUS: f32 = 14.;
pub const CONTROL_GAP: f32 = 4.;
pub const LABEL_SIZE: f32 = 13.;
pub const MENU_TITLE_SIZE: f32 = 14.;
pub const DIALOG_TITLE_SIZE: f32 = 18.;
pub const ACTION_HEIGHT: f32 = 36.;
pub const ACTION_GAP: f32 = 10.;
pub const DIALOG_INSET: f32 = 24.;

pub fn alpha(rgb: u32, a: u8) -> u32 {
    (rgb & 0xffffff) | ((a as u32).max(1) << 24)
}

/// A resolved appearance, independent of the persisted system preference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Palette {
    Dark,
    Light,
}

impl Palette {
    pub fn for_view(light: bool, fullscreen: bool) -> Self {
        if light && !fullscreen {
            Self::Light
        } else {
            Self::Dark
        }
    }

    // Preserve opacity unless a translucent surface needs a separate light treatment.
    #[inline]
    pub fn resolve(self, c: u32) -> u32 {
        if self == Self::Dark {
            return c;
        }
        if c == SCRIM {
            return 0x611c212b;
        }
        if c == SHADOW {
            return 0x100f1925;
        }
        let rgb = match c & 0xffffff {
            STAGE => 0xf4f3ee,
            SURFACE => 0xfffefa,
            PAPER => 0xf4f3ee,
            ORANGE => 0xb8490b,
            JADE => 0x1e6148,
            TINT => 0xe1ede5,
            PANEL => 0xfdfcf8,
            INK => 0x1a1e24,
            TEXT => 0x3f4550,
            MUTED => 0x606773,
            DIM => 0x707781,
            DARK => 0xffffff,
            ACCENT => 0xaf520a,
            DANGER => 0xb72c39,
            RAISED => 0xecebe6,
            HOVER => 0xe4e4df,
            LINE => 0xdedfd9,
            FLOATING | ACTIVE_TAB => 0xffffff,
            WELL => 0xeae9e3,
            BORDER | PRESSED => 0xcdd2da,
            ACCENT_BG => 0xffebd6,
            DANGER_BG => 0xffe4e7,
            SWITCH_OFF => 0xb0b6be,
            0xffffff => 0x293242,
            ACCENT_HOVER => 0x944205,
            ACCENT_PRESSED => 0x813806,
            DANGER_HOVER => 0x992532,
            DANGER_PRESSED => 0x85202d,
            other => other,
        };
        c & 0xff000000 | rgb
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn immersive_view_is_always_dark() {
        assert_eq!(Palette::for_view(true, false), Palette::Light);
        for light in [true, false] {
            assert_eq!(Palette::for_view(light, true), Palette::Dark);
            assert_eq!(Palette::for_view(light, true).resolve(STAGE), STAGE);
        }
    }

    #[test]
    fn overlays_keep_alpha_and_distinct_ink_in_both_palettes() {
        for palette in [Palette::Light, Palette::Dark] {
            assert_ne!(palette.resolve(INK), palette.resolve(PANEL));
            assert_ne!(palette.resolve(ACCENT), palette.resolve(ACCENT_BG));
            assert_ne!(palette.resolve(DANGER), palette.resolve(DANGER_BG));
            assert_eq!(
                palette.resolve(alpha(INK, 120)),
                alpha(palette.resolve(INK), 120)
            );
        }
        assert_eq!(Palette::Light.resolve(SCRIM), 0x611c212b);
        assert_eq!(Palette::Light.resolve(SHADOW), 0x100f1925);
    }
}
