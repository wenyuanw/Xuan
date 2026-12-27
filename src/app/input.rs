use super::*;

pub(super) fn down(key: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(key.0 as i32) < 0 }
}

impl App {
    pub fn key(&mut self, code: u16, repeat: bool) -> Effect {
        let key = VIRTUAL_KEY(code);
        let ctrl = down(VK_CONTROL);
        let shift = down(VK_SHIFT);
        if self.m.marquee.is_some() {
            if key == VK_ESCAPE {
                self.cancel_marquee();
                self.m.pressed = Action::None;
            }
            return Effect::None;
        }
        if self.m.busy.is_some() {
            if key == VK_ESCAPE {
                return self.activate(Action::StopOperation, false);
            }
            return Effect::None;
        }
        if self.m.modal != Modal::None {
            if self.m.modal.popover() && !ctrl {
                let items = ui::menu_items(&self.hits);
                let focus = self
                    .m
                    .menu_focus
                    .and_then(|current| items.iter().position(|&h| h == current));
                if matches!(key, VK_UP | VK_DOWN | VK_TAB)
                    || (focus.is_some() && matches!(key, VK_LEFT | VK_RIGHT))
                {
                    if !items.is_empty() {
                        let previous = matches!(key, VK_UP | VK_LEFT) || key == VK_TAB && shift;
                        let next = if previous {
                            (focus.unwrap_or(0) + items.len() - 1) % items.len()
                        } else {
                            focus.map_or(0, |n| (n + 1) % items.len())
                        };
                        self.m.menu_focus = Some(items[next]);
                        self.m.hover = Action::None;
                        self.invalidate();
                    }
                    return Effect::None;
                }
                if matches!(key, VK_RETURN | VK_SPACE) && self.m.menu_focus.is_some() {
                    // A progress update may have replaced a button. Do not
                    // apply the keystroke to its replacement or to a photo.
                    if !repeat && let Some(i) = focus {
                        return self.activate(items[i].action, false);
                    }
                    return Effect::None;
                }
            }
            if repeat {
                return Effect::None;
            }
            self.m.menu_focus = None;
            if key == VK_ESCAPE
                || (self.m.modal == Modal::Help && matches!(key, VK_F1 | VK_OEM_2 | VK_RETURN))
            {
                return self.activate(Action::Cancel, false);
            }
            if self.m.modal == Modal::Parameters {
                return self.parameter_key(key);
            }
            if self.m.modal == Modal::Assist {
                return self.assist_key(key);
            }
            if self.m.modal.popover() {
                let toggle = self.m.modal == Modal::Arrange && key == VK_O && !ctrl;
                self.m.modal = Modal::None;
                self.m.hover = Action::None;
                self.invalidate();
                if key == VK_RETURN || toggle {
                    return Effect::None;
                }
                return self.key(code, false);
            }
            if key == VK_RETURN {
                return self.activate(Action::Confirm, false);
            }
            return Effect::None;
        }
        if self.m.loading {
            return Effect::None;
        }
        if repeat
            && !matches!(
                key,
                VK_LEFT
                    | VK_RIGHT
                    | VK_UP
                    | VK_DOWN
                    | VK_NEXT
                    | VK_PRIOR
                    | VK_OEM_PLUS
                    | VK_OEM_MINUS
                    | VK_ADD
                    | VK_SUBTRACT
            )
        {
            return Effect::None;
        }
        if !ctrl && key == VK_S {
            return self.activate(if shift { Action::Speed } else { Action::Scan }, false);
        }
        if key == VK_BACK && self.m.scanning && !ctrl {
            self.rewind(true);
            return Effect::None;
        }
        if key == VK_ESCAPE && self.m.recent.open {
            self.m.recent.open = false;
            self.invalidate();
            return Effect::None;
        }
        if key == VK_ESCAPE && self.m.scanning {
            self.pause_scan();
            return Effect::None;
        }
        self.stop_motion();
        if self.m.grid && !ctrl && matches!(key, VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT) {
            let dir = if matches!(key, VK_UP | VK_PRIOR) {
                -1
            } else {
                1
            };
            let pos = self.m.grid_layout().vertical(
                self.m.review.pos,
                dir,
                matches!(key, VK_PRIOR | VK_NEXT),
            );
            self.grid_move(pos, shift);
            return Effect::None;
        }
        let action = if ctrl {
            match key {
                VK_O if shift => Action::Add,
                VK_O => Action::Open,
                VK_A if self.m.grid => Action::SelectAll,
                VK_D if self.m.grid => Action::Deselect,
                VK_E => Action::Export(self.m.export_target()),
                VK_R => Action::Reveal,
                VK_DELETE => Action::Delete(Target::Rejects),
                VK_Z => {
                    if self.m.review.undo() {
                        self.m.decisions_changed();
                        self.changed();
                        self.notify("已撤销上次标记或评分");
                    } else {
                        self.notify("没有可以撤销的标记或评分");
                    }
                    return Effect::None;
                }
                VK_1 if self.m.review.view() != xuan::analysis::View::All => {
                    Action::View(xuan::analysis::View::All)
                }
                VK_1 => Action::Filter(Filter::All),
                VK_2 => Action::Filter(Filter::Picks),
                VK_3 => Action::Filter(Filter::Rejects),
                VK_4 => Action::Filter(Filter::Unmarked),
                _ => return Effect::None,
            }
        } else {
            match key {
                VK_LEFT => Action::Prev,
                VK_RIGHT => Action::Next,
                VK_UP | VK_DOWN => {
                    self.go(if key == VK_UP { -1 } else { 1 });
                    return Effect::None;
                }
                VK_PRIOR | VK_NEXT => {
                    self.go(if key == VK_PRIOR { -10 } else { 10 });
                    return Effect::None;
                }
                VK_HOME | VK_END => {
                    let dest = if key == VK_HOME { 0 } else { usize::MAX };
                    if self.m.grid {
                        self.grid_move(dest, shift);
                    } else {
                        self.set_pos(dest);
                    }
                    return Effect::None;
                }
                VK_F5 => {
                    self.refresh();
                    return Effect::None;
                }
                VK_F1 | VK_OEM_2 => Action::Help,
                VK_F | VK_F11 => Action::ToggleFull,
                VK_ESCAPE if self.m.full => Action::ToggleFull,
                VK_ESCAPE
                    if self.m.zoom.active()
                        || (self.m.comparing()
                            && !self.m.pair.linked
                            && self.m.pair.zoom.active()) =>
                {
                    Action::Fit
                }
                VK_ESCAPE if self.m.comparing() => Action::OpenPhoto,
                VK_ESCAPE if self.m.grid && !self.m.review.selection.is_empty() => Action::Deselect,
                VK_ESCAPE if self.m.grid && self.m.review.view() != xuan::analysis::View::All => {
                    Action::BackView
                }
                VK_BACK if self.m.review.view() != xuan::analysis::View::All => Action::BackView,
                VK_ESCAPE if self.m.grid => Action::ToggleGrid,
                VK_ESCAPE if self.m.info => Action::ToggleInfo,
                VK_ESCAPE
                    if self.m.review.filter != Filter::All || self.m.review.min_rating > 0 =>
                {
                    Action::Filter(Filter::All)
                }
                VK_RETURN if self.m.grid => self
                    .m
                    .review
                    .id()
                    .and_then(|id| self.m.cover(id))
                    .map_or(Action::ToggleGrid, Action::View),
                VK_RETURN => Action::ToggleFull,
                VK_L => {
                    let theme = if self.m.light {
                        Theme::Dark
                    } else {
                        Theme::Light
                    };
                    self.set_theme(theme);
                    self.notify(format!("外观 · {}", theme.label()));
                    return Effect::None;
                }
                VK_O => Action::Arrange,
                VK_D => Action::Parameters,
                VK_M => Action::Sidecars(self.m.default_xmp_scope()),
                VK_B => Action::Assist,
                VK_E => Action::EyeZoom,
                VK_K if self.m.review.view().inside_group() => {
                    Action::ChooseMember(shift && self.m.comparing())
                }
                VK_G => Action::ToggleGrid,
                VK_C if self.m.comparing() => Action::OpenPhoto,
                VK_C => Action::Compare,
                VK_V if self.m.comparing() => Action::Pin,
                VK_W if self.m.comparing() => Action::Swap,
                VK_Y if self.m.comparing() => Action::Link,
                VK_T => Action::ToggleStrip,
                VK_I => Action::ToggleInfo,
                VK_A => Action::ToggleAdvance,
                VK_J => Action::Source(!self.m.jpg),
                VK_R => Action::Raw,
                VK_P | VK_SPACE => Action::Mark(Mark::Pick),
                VK_X => Action::Mark(Mark::Reject),
                VK_U => Action::Mark(Mark::None),
                VK_DELETE => Action::Delete(self.m.focus_target()),
                VK_0 | VK_NUMPAD0 if shift => Action::Rate(0),
                VK_0 | VK_NUMPAD0 => Action::Fit,
                VK_1 | VK_NUMPAD1 => Action::Rate(1),
                VK_2 | VK_NUMPAD2 => Action::Rate(2),
                VK_3 | VK_NUMPAD3 => Action::Rate(3),
                VK_4 | VK_NUMPAD4 => Action::Rate(4),
                VK_5 | VK_NUMPAD5 => Action::Rate(5),
                VK_Z => Action::ToggleZoom,
                VK_OEM_PLUS | VK_ADD => {
                    if self.m.grid {
                        Action::GridLarger
                    } else {
                        Action::ZoomIn
                    }
                }
                VK_OEM_MINUS | VK_SUBTRACT => {
                    if self.m.grid {
                        Action::GridSmaller
                    } else {
                        Action::ZoomOut
                    }
                }
                _ => return Effect::None,
            }
        };
        self.activate(action, shift)
    }

    pub fn hit(&self, p: Point) -> Action {
        ui::hit_at(&self.hits, p)
    }

    fn update_hover(&mut self, pos: Point) {
        let hit = self.hit(pos);
        let old = self.m.pointer;
        self.m.pointer = pos;
        if old != pos && self.m.menu_focus.take().is_some() {
            self.invalidate();
        }
        if self.m.full && (old != pos || !self.m.full_controls) {
            if !self.m.full_controls {
                self.m.full_controls = true;
                self.invalidate();
            }
            self.timer(FULL_HIDE, 1500);
        }
        if hit != self.m.hover {
            self.m.hover = hit;
            self.m.tip_visible = false;
            self.cancel_timer(HINT);
            if !hit.tip(&self.m).is_empty() {
                self.timer(HINT, 620);
            }
            self.invalidate();
        } else if hit == Action::Canvas && !self.m.zoom.active() {
            let area = self.m.layout().stage;
            let left = area.x + 82.;
            let right = area.r() - 82.;
            if (pos.x < left) != (old.x < left) || (pos.x > right) != (old.x > right) {
                self.invalidate();
            }
        }
    }

    pub fn mouse_move(&mut self, p: Point) {
        self.update_hover(p);
        if self.inspecting {
            let left = self.inspect_left;
            let stage = self.m.pane(left).0;
            let factor = 1. - self.m.pane_zoom(left).ratio;
            self.m.pan_to(
                left,
                pt((p.x - stage.cx()) * factor, (p.y - stage.cy()) * factor),
            );
            self.invalidate();
            return;
        }
        match self.m.pressed {
            Action::GridBackground | Action::Tile(_)
                if self.m.grid && self.m.modal == Modal::None && !self.m.loading =>
            {
                if self.m.marquee.is_some()
                    || (p.x - self.drag_origin.x)
                        .abs()
                        .max((p.y - self.drag_origin.y).abs())
                        > 5.
                {
                    if self.drag_base.is_none() {
                        self.drag_base = Some(self.m.review.selection.clone());
                        self.timer(MARQUEE, 16);
                    }
                    self.update_marquee(p);
                }
            }
            Action::Divider if self.m.comparing() => {
                self.m.split_at(p.x);
                self.timer(REFINE, 110);
                self.invalidate();
            }
            Action::Canvas | Action::Reference => {
                let left = self.m.pressed == Action::Reference;
                if (!left || self.m.comparing()) && self.m.pane_zoom(left).active() {
                    self.m.pan_to(
                        left,
                        pt(
                            self.drag_pan.x + p.x - self.drag_origin.x,
                            self.drag_pan.y + p.y - self.drag_origin.y,
                        ),
                    );
                    self.invalidate();
                }
            }
            Action::Thumb(_) if !self.m.grid && self.m.modal == Modal::None => {
                self.scrub_strip(p, (p.x - self.drag_origin.x).abs() > 4.)
            }
            Action::Scrub => {
                let l = self.m.layout();
                let handle = self.m.scrub_rect();
                let track = (l.strip.w - 2. * xuan::geometry::RAIL - handle.w).max(1.);
                let fraction = (p.x - xuan::geometry::RAIL - self.grab) / track;
                self.m.strip_offset = fraction.clamp(0., 1.) * l.strip_max(self.m.review.len());
                self.m.request(self.m.refined);
                self.invalidate();
            }
            Action::ScaleGrid if self.m.grid => {
                let r = self.m.grid_scale_rect();
                let to = 136. + 244. * ((p.x - r.x) / r.w.max(1.)).clamp(0., 1.);
                if (self.m.prefs.grid_width - to).abs() >= 0.5 {
                    self.m.resize_grid(to - self.m.prefs.grid_width);
                    self.mark_dirty();
                    self.invalidate();
                }
            }
            Action::GridScroll => {
                let grid = self.m.grid_layout();
                let track = (grid.view.h - self.m.scroll_rect().h).max(1.);
                self.m.grid_offset =
                    ((p.y - grid.view.y - self.grab) / track).clamp(0., 1.) * grid.max;
                self.m.request(false);
                self.invalidate();
            }
            _ => {}
        }
    }

    pub(super) fn select_tile(&mut self, pos: usize, ctrl: bool, shift: bool) {
        let before = self.m.review.pos;
        self.m.review.select_at(pos, ctrl, shift);
        if before != self.m.review.pos {
            self.mark_dirty();
        }
        self.invalidate();
    }

    pub(super) fn grid_move(&mut self, pos: usize, extend: bool) {
        if self.m.review.is_empty() {
            return;
        }
        let pos = pos.min(self.m.review.len() - 1);
        self.select_tile(pos, false, extend);
        self.m.reveal();
        self.m.request(false);
        self.scroll_target = None;
    }

    // The anchor is kept in content coordinates, including during edge scrolling.
    fn update_marquee(&mut self, p: Point) {
        let grid = self.m.grid_layout();
        let start = pt(
            self.drag_origin.x,
            self.drag_origin.y + self.drag_scroll - grid.scroll,
        );
        let end = pt(
            p.x.clamp(grid.view.x, grid.view.r()),
            p.y.clamp(grid.view.y, grid.view.b()),
        );
        let area = xuan::geometry::rect(
            start.x.min(end.x),
            start.y.min(end.y),
            (start.x - end.x).abs().max(1.),
            (start.y - end.y).abs().max(1.),
        );
        self.m.marquee = Some(area.intersection(grid.view));
        let positions = grid.between(area.y, area.b());
        let review = &mut self.m.review;
        review.selection.clear();
        if self.drag_additive
            && let Some(base) = &self.drag_base
        {
            review.selection.ids.extend(base.ids.iter().copied());
        }
        let mut focus = None;
        for pos in positions {
            let hit = grid.card(pos).intersection(area);
            if hit.w > 0. && hit.h > 0. {
                review.selection.ids.insert(review.visible[pos]);
                if focus.is_none() || end.y >= start.y {
                    focus = Some(pos);
                }
            }
        }
        if let Some(pos) = focus {
            review.pos = pos;
        }
        self.invalidate();
    }

    pub(super) fn marquee_tick(&mut self) {
        if self.m.marquee.is_none() {
            self.cancel_timer(MARQUEE);
            return;
        }
        let p = self.m.pointer;
        let grid = self.m.grid_layout();
        let dy = if p.y < grid.view.y + 25. {
            p.y - grid.view.y - 25.
        } else if p.y > grid.view.b() - 25. {
            p.y - grid.view.b() + 25.
        } else {
            0.
        };
        let scroll = (grid.scroll + (dy * 0.35).clamp(-28., 28.)).clamp(0., grid.max);
        if (scroll - grid.scroll).abs() > 0.1 {
            self.m.grid_offset = scroll;
            self.update_marquee(p);
            self.m.request(false);
        }
    }
    pub fn cancel_marquee(&mut self) {
        if let Some(prior) = self.drag_base.take() {
            self.m.review.selection = prior;
            self.m.marquee = None;
            self.cancel_timer(MARQUEE);
            self.invalidate();
        }
    }
    pub fn inspect(&mut self, p: Point) -> bool {
        self.stop_motion();
        if self.m.grid && !self.m.loading && self.m.busy.is_none() && self.m.pressed == Action::None
        {
            if self.m.modal != Modal::None {
                if self.m.modal == Modal::Context {
                    self.m.modal = Modal::None;
                    self.invalidate();
                }
                return false;
            }
            if let Action::Tile(pos) | Action::TileCheck(pos) | Action::TilePick(pos) = self.hit(p)
                && let Some(&id) = self.m.review.visible.get(pos)
            {
                if !self.m.review.selection.ids.contains(&id) {
                    self.select_tile(pos, false, false);
                } else {
                    self.m.review.goto(pos);
                    self.mark_dirty();
                }
                self.m.menu_pos = p;
                self.m.modal = Modal::Context;
                self.m.hover = Action::None;
                self.m.tip_visible = false;
                self.scroll_target = None;
                self.invalidate();
            }
            return false;
        }
        let left = match self.hit(p) {
            Action::Reference if self.m.comparing() => true,
            Action::Canvas if !self.m.grid => false,
            _ => return false,
        };
        if self.m.loading
            || self.m.busy.is_some()
            || self.m.modal != Modal::None
            || self.m.pressed != Action::None
            || self.m.pane_zoom(left).active()
            || (if left {
                self.m.reference_image()
            } else {
                self.m.image()
            })
            .is_none()
            || !self.m.pane(left).1.contains(p)
        {
            return false;
        }
        let ratio = self.m.pane_native(left);
        self.inspect_left = left;
        self.inspecting = true;
        self.m
            .zoom_pane(left, if ratio <= 1.01 { 2. } else { ratio }, p);
        self.invalidate();
        true
    }

    pub fn end_inspect(&mut self) -> bool {
        if !std::mem::take(&mut self.inspecting) {
            return false;
        }
        self.m
            .set_pane_zoom(self.inspect_left, xuan::geometry::Zoom::fit());
        self.m.request(true);
        self.invalidate();
        true
    }

    pub fn mouse_leave(&mut self) {
        self.m.pointer = pt(-100., -100.);
        self.m.hover = Action::None;
        self.m.tip_visible = false;
        self.cancel_timer(HINT);
        self.invalidate();
    }

    pub fn mouse_down(&mut self, p: Point, ctrl: bool, shift: bool) {
        self.end_inspect();
        self.cancel_marquee();
        self.drag_scroll = self.m.grid_offset;
        self.drag_additive = ctrl;
        self.drag_shift = shift;
        self.scroll_target = None;
        self.drag_origin = p;
        self.m.tip_visible = false;
        self.m.pointer = p;
        self.m.menu_focus = None;
        self.m.pressed = self.hit(p);
        if matches!(
            self.m.pressed,
            Action::Tile(_) | Action::TilePick(_) | Action::TileCheck(_)
        ) {
            self.grid_click = Some(Instant::now());
        }
        self.drag_pan = self.m.pane_zoom(self.m.pressed == Action::Reference).pan;
        if self.m.scanning && self.m.pressed == Action::Scan {
            self.m.modal = Modal::None;
            self.pause_scan();
            self.m.pressed = Action::None;
            return;
        }
        if !matches!(
            self.m.pressed,
            Action::Speed | Action::PaceMenu | Action::SetPace(_)
        ) && self.m.modal != Modal::PaceMenu
        {
            self.stop_motion();
        }
        if let Some(diag) = &mut self.diagnostics {
            diag.input("down", p, self.m.pressed, self.m.pressed);
        }
        match self.m.pressed {
            Action::ScaleGrid => self.mouse_move(p),
            Action::Prev => self.hold_arrow(-1),
            Action::Next => self.hold_arrow(1),
            Action::Thumb(_) => self.scrub_strip(p, false),
            Action::Scrub => {
                let r = self.m.scrub_rect();
                self.grab = if p.x >= r.x && p.x < r.r() {
                    p.x - r.x
                } else {
                    r.w * 0.5
                };
                self.mouse_move(p);
            }
            Action::GridScroll => {
                let r = self.m.scroll_rect();
                self.grab = if p.y >= r.y && p.y < r.b() {
                    p.y - r.y
                } else {
                    r.h * 0.5
                };
                self.mouse_move(p);
            }
            _ => {}
        }
        self.invalidate();
    }

    pub fn mouse_up(&mut self, p: Point) -> Effect {
        let pressed = std::mem::take(&mut self.m.pressed);
        if self.release_motion() || matches!(pressed, Action::Thumb(_)) {
            self.invalidate();
            return Effect::None;
        }
        if self.m.marquee.is_some() {
            self.update_marquee(p);
            self.drag_base = None;
            self.m.marquee = None;
            self.cancel_timer(MARQUEE);
            self.mark_dirty();
            self.invalidate();
            return Effect::None;
        }
        let hit = self.hit(p);
        if let Some(diag) = &mut self.diagnostics {
            diag.input("up", p, hit, pressed);
        }
        self.invalidate();
        if pressed == hit && pressed != Action::None {
            self.activate(pressed, down(VK_SHIFT))
        } else {
            Effect::None
        }
    }

    pub fn double_click(&mut self, p: Point) -> Effect {
        self.stop_motion();
        if self.m.modal != Modal::None || self.m.busy.is_some() || self.m.loading {
            return Effect::None;
        }
        let a = self.hit(p);
        match a {
            Action::Tile(i) => {
                self.set_pos(i);
                if let Some(v) = self.m.review.id().and_then(|id| self.m.cover(id)) {
                    self.apply_view(v);
                    return Effect::None;
                }
                self.m.set_grid(false);
                self.changed();
            }
            Action::Canvas | Action::Reference => {
                let left = a == Action::Reference;
                if !left || self.m.comparing() {
                    let to = if self.m.pane_zoom(left).active() {
                        1.
                    } else {
                        self.m.pane_native(left)
                    };
                    self.m.zoom_pane(left, to, p);
                    self.invalidate();
                }
            }
            Action::Divider if self.m.comparing() => {
                let l = self.m.layout();
                self.m.split_at((l.reference.x + l.stage.r()) * 0.5);
                self.m.request(true);
                self.invalidate();
            }
            Action::Thumb(pos) => self.set_pos(pos),
            Action::Next
            | Action::Prev
            | Action::ZoomIn
            | Action::ZoomOut
            | Action::GridLarger
            | Action::GridSmaller => {
                self.mouse_down(p, false, false);
            }
            _ => {}
        }
        Effect::None
    }

    pub fn mouse_button(&mut self, previous: bool) {
        self.stop_motion();
        if self.m.modal == Modal::None && self.m.busy.is_none() && !self.m.loading {
            self.go(if previous { -1 } else { 1 });
        }
    }

    pub fn wheel(&mut self, p: Point, delta: f32, horizontal: bool) {
        if let Some(job) = &self.study {
            job.defer()
        }
        self.m.recent.open = false;
        self.stop_motion();
        if self.m.modal == Modal::Parameters {
            self.edit_parameters(Action::Page(if delta > 0. { -1 } else { 1 }));
            return;
        }
        if let Modal::Folders(start) = self.m.modal {
            self.m.menu_focus = None;
            let next = start.saturating_add_signed(if delta > 0. { -1 } else { 1 });
            self.m.modal = Modal::Folders(next.min(self.m.catalog.folders.len().saturating_sub(5)));
            self.m.hover = Action::None;
            self.invalidate();
            return;
        }
        if self.m.marquee.is_some()
            || self.m.busy.is_some()
            || self.m.modal != Modal::None
            || self.m.loading
        {
            return;
        }
        self.m.tip_visible = false;
        let layout = self.m.layout();
        let delta = if horizontal { -delta } else { delta };
        if self.m.grid {
            if self.m.sidebar_width() > 0. && p.x < self.m.sidebar_width() && !down(VK_CONTROL) {
                let max = self
                    .m
                    .catalog
                    .folders
                    .len()
                    .saturating_sub(self.m.folder_slots());
                self.m.folder_offset = self
                    .m
                    .folder_offset
                    .saturating_add_signed(if delta > 0. { -1 } else { 1 })
                    .min(max);
                self.invalidate();
                return;
            }
            if down(VK_CONTROL) {
                self.m.resize_grid(26. * delta);
                self.scroll_target = None;
                self.mark_dirty();
            } else {
                let grid = self.m.grid_layout();
                let end = self.scroll_target.unwrap_or(grid.scroll);
                self.scroll_target = Some((end - delta * grid.stride * 0.86).clamp(0., grid.max));
                self.scroll_tick();
                if self.scroll_target.is_some() {
                    self.timer(SCROLL, 13);
                }
            }
        } else if layout.strip.contains(p) {
            let end = self.scroll_target.unwrap_or(self.m.strip_offset);
            self.scroll_target =
                Some((end - 210. * delta).clamp(0., layout.strip_max(self.m.review.len())));
            self.scroll_tick();
            if self.scroll_target.is_some() {
                self.timer(SCROLL, 13);
            }
        } else if horizontal || down(VK_SHIFT) {
            self.wheel += delta;
            let step = self.wheel.trunc();
            self.wheel -= step;
            if step != 0. {
                self.go(-step as isize);
            }
        } else if layout.stage.contains(p) || layout.reference.contains(p) {
            let left = self.m.comparing() && layout.reference.contains(p);
            self.m
                .zoom_pane(left, self.m.pane_zoom(left).ratio * 1.23f32.powf(delta), p);
        }
        self.invalidate();
    }

    pub(super) fn scroll_tick(&mut self) {
        let Some(to) = self.scroll_target else {
            self.cancel_timer(SCROLL);
            return;
        };
        let (current, limit) = if self.m.grid {
            let grid = self.m.grid_layout();
            (grid.scroll, grid.max)
        } else {
            (
                self.m.strip_offset,
                self.m.layout().strip_max(self.m.review.len()),
            )
        };
        let to = to.clamp(0., limit);
        let next = if (to - current).abs() < 1. {
            self.scroll_target = None;
            self.cancel_timer(SCROLL);
            to
        } else {
            current + (to - current) * 0.38
        };
        if self.m.grid {
            self.m.grid_offset = next;
        } else {
            self.m.strip_offset = next;
        }
        self.m.request(self.m.refined);
        self.invalidate();
    }
}
