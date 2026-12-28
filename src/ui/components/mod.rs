//! Internal, immediate-mode UI components. Controls are composed each frame
//! in logical pixels and painted in order on the existing native canvas.
mod animation;
mod button;
mod controls;
mod layout;
mod menu;
mod overlay;
#[cfg(test)]
mod preview;
mod tabs;

use crate::{geometry::Rect, paint::Canvas};
pub use animation::Animation;
pub(super) use button::{Button, ButtonFace, IconButton};
pub(super) use controls::{Card, CheckBox, ProgressBar, Slider, Switch};
pub(super) use layout::{Column, Row, Stack};
pub(super) use menu::{MenuItem, Popover};
pub(super) use overlay::{Dialog, Toast, Tooltip, estimated};
pub(super) use tabs::{Tab, TabContent};

/// The view binds an action and supplies input state. Components only draw,
/// so they cannot change the active photo, write files or run application jobs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum State {
    Idle,
    Hovered,
    Pressed,
    Disabled,
}

pub(super) trait Component {
    /// Most controls have identical visual and pointer bounds.
    fn hit_rect(&self, bounds: Rect) -> Rect {
        bounds
    }
    fn draw(self, canvas: &mut Canvas, bounds: Rect, state: State);
}
