use super::*;
use crate::facets::{FIELDS, PAGE};

impl Ui<'_> {
    pub(super) fn parameters(&mut self) {
        let r = Dialog::draw(self.c, self.l.window, 640., 454.);
        let x = r.x + 26.;
        self.c
            .icon(rect(x, r.y + 20., 23., 35.), Icon::Search, 19., JADE);
        self.c.text(
            rect(x + 33., r.y + 20., 280., 35.),
            "拍摄参数筛选",
            19.,
            true,
            INK,
            Left,
        );
        self.show(
            rect(r.r() - 55., r.y + 20., 32., 32.),
            Action::Cancel,
            IconButton::new(Icon::Close, 16.),
        );
        let Some(panel) = &self.m.parameters else {
            self.c.text(
                r.centered(520., 46.),
                &format!(
                    "正在本机读取拍摄信息    {} / {}",
                    self.m
                        .index_progress
                        .load(std::sync::atomic::Ordering::Relaxed),
                    self.m.catalog.photos.len()
                ),
                16.,
                true,
                INK,
                Center,
            );
            self.c.text(
                r.centered(530., 33.).shift(0., 37.),
                "可先按 Esc 继续选片，稍后按 D 查看。",
                13.,
                false,
                MUTED,
                Center,
            );
            self.show(
                rect(r.r() - 160., r.b() - 61., 132., 35.),
                Action::Cancel,
                Button::secondary("后台读取"),
            );
            return;
        };
        let scope = if self.m.review.folder().is_some() {
            "当前文件夹"
        } else {
            "全部文件夹"
        };
        self.c.text(
            rect(x, r.y + 56., r.w - 52., 29.),
            &format!("{scope}    ·    同项可多选，不同项同时满足。保留已有的标记与星级筛选。"),
            12.5,
            false,
            MUTED,
            Left,
        );
        let y = r.y + 99.;
        for (i, field) in FIELDS.iter().enumerate() {
            let cell = rect(x, y + i as f32 * 34., 158., 32.);
            let active = panel.field == i;
            let n = panel.query.choices(i).len();
            self.show(
                cell,
                Action::Field(i),
                ButtonFace::new(if active { TINT } else { 0 }, HOVER, 6.),
            );
            self.c.text(
                rect(x + 7., cell.y, 19., cell.h),
                &(i + 1).to_string(),
                11.,
                true,
                if active { JADE } else { MUTED },
                Center,
            );
            self.c.text(
                rect(x + 33., cell.y, 87., cell.h),
                field,
                13.,
                active,
                if active { JADE } else { TEXT },
                Left,
            );
            if n > 0 {
                self.c.text(
                    rect(cell.r() - 38., cell.y, 26., cell.h),
                    &count(n),
                    12.,
                    true,
                    JADE,
                    Right,
                );
            }
        }
        self.separator(x + 171., y, 271.);
        let ox = x + 185.;
        let w = r.r() - 26. - ox;
        for (slot, i) in panel.page().enumerate() {
            let (label, n) = &panel.options[i];
            let on = panel.query.choices(panel.field).contains(label);
            let cell = rect(ox, y + slot as f32 * 34., w, 32.);
            self.show(
                cell,
                Action::Value(i),
                ButtonFace::new(
                    if on {
                        TINT
                    } else if i == panel.cursor {
                        RAISED
                    } else {
                        0
                    },
                    HOVER,
                    6.,
                ),
            );
            let check = rect(ox + 9., cell.y + 8., 16., 16.);
            if on {
                self.c.rounded(check, 4., JADE);
                self.c.icon(check, Icon::Check, 12., DARK);
            } else {
                self.c
                    .outline(check, 4., if i == panel.cursor { JADE } else { DIM }, 1.);
            }
            self.c.text(
                rect(ox + 36., cell.y, w - 123., cell.h),
                if label.is_empty() { "无记录" } else { label },
                13.,
                on,
                if on { JADE } else { INK },
                Left,
            );
            self.c.text(
                rect(cell.r() - 82., cell.y, 69., cell.h),
                &count(*n),
                12.,
                false,
                MUTED,
                Right,
            );
        }
        let pages = panel.options.len().div_ceil(PAGE);
        self.c.text(
            rect(ox + 6., y + 240., w - 120., 31.),
            "↑ ↓ 移动     空格选择     ← → 切换项目",
            12.,
            false,
            MUTED,
            Left,
        );
        if pages > 1 {
            let page = panel.cursor / PAGE;
            self.c.text(
                rect(ox + w - 97., y + 240., 66., 31.),
                &format!("{} / {pages}", page + 1),
                11.,
                true,
                MUTED,
                Center,
            );
            for (show, x, icon, step) in [
                (page > 0, ox + w - 128., Icon::Prev, -1),
                (page + 1 < pages, ox + w - 30., Icon::Next, 1),
            ] {
                if show {
                    self.show(
                        rect(x, y + 240., 30., 30.),
                        Action::Page(step * PAGE as isize),
                        IconButton::new(icon, 15.),
                    );
                }
            }
        }
        let b = r.b() - 60.;
        self.c.fill(rect(x, b - 14., r.w - 52., 1.), LINE);
        self.show(
            rect(x, b, 92., 36.),
            Action::ResetQuery,
            Button::quiet("清空参数"),
        );
        self.c.text(
            rect(x + 110., b, 244., 36.),
            &format!(
                "符合 {} / {} 张",
                count(panel.matches),
                count(self.m.review.bounds().len())
            ),
            13.,
            true,
            INK,
            Left,
        );
        self.show(
            rect(r.r() - 255., b, 90., 36.),
            Action::Cancel,
            Button::secondary("取消"),
        );
        let confirm = rect(r.r() - 155., b, 129., 36.);
        if panel.matches > 0 {
            self.show(confirm, Action::Confirm, Button::positive("应用    Enter"));
        } else {
            self.c.rounded(confirm, 6., RAISED);
            self.c.text(confirm, "无匹配照片", 13., true, MUTED, Center);
        }
    }
}
