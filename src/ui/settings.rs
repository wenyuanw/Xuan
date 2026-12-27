use super::*;
use crate::thumbnails::LIMIT;

impl Ui<'_> {
    pub(super) fn appearance(&mut self) {
        let r = self.popover(self.m.menu_pos.x - 163., BAR - 3., 326., 159.);
        let head = rect(r.x + 18., r.y + 7., r.w - 36., 32.);
        self.c.text(head, "外观", 14., true, INK, Left);
        self.c.text(head, "L", 12., false, MUTED, Right);
        let mut cards = Row::new(rect(r.x + 13., r.y + 46., r.w - 26., 99.), 6.);
        for theme in [Theme::Light, Theme::Dark, Theme::System] {
            let card = cards.take(96.);
            let selected = self.m.prefs.theme == theme;
            let a = Action::SetTheme(theme);
            self.show(
                card,
                a,
                ButtonFace::new(if selected { ACCENT_BG } else { 0 }, RAISED, 8.),
            );
            self.c.outline(
                card,
                8.,
                if selected { ACCENT } else { LINE },
                if selected { 1.5 } else { 1. },
            );
            let preview = rect(card.x + 6., card.y + 6., card.w - 12., 59.);
            self.theme_sample(preview, theme == Theme::Light);
            if theme == Theme::System {
                self.c
                    .clip(rect(preview.x, preview.y, preview.w * 0.5, preview.h));
                self.theme_sample(preview, true);
                self.c.unclip();
            }
            let caption = rect(card.x, card.y + 65., card.w, 33.);
            if selected {
                let x = card.cx() - estimated(theme.label(), 12.5) * 0.5 - 17.;
                self.c
                    .icon(rect(x, caption.y, 16., caption.h), Icon::Check, 14., ACCENT);
            }
            self.c.text(
                caption.shift(if selected { 8. } else { 0. }, 0.),
                theme.label(),
                12.5,
                selected,
                if selected { ACCENT } else { TEXT },
                Center,
            );
        }
    }

    // Fixed swatches so all themes are comparable even with an empty album.
    fn theme_sample(&self, r: Rect, light: bool) {
        let (bg, bar, dot) = if light {
            (0xf7f6f2, 0xe2e1dd, 0xa6a69e)
        } else {
            (0x131418, 0x303135, 0x797a80)
        };
        self.c.rounded(r, 5., bar);
        self.c.fill(rect(r.x, r.y + 9., r.w, 38.), bg);
        for i in 0..3 {
            self.c
                .circle(pt(r.x + 6. + 4. * i as f32, r.y + 4.5), 1., dot);
        }
        let x = r.cx() - 25.;
        let y = r.y + 12.;
        self.c.fill(rect(x, y, 50., 32.), 0xe4ac80);
        self.c.circle(pt(x + 34., y + 8.), 4., 0xffe1a8);
        self.c.polygon(
            &[
                (x, y + 22.),
                (x + 17., y + 7.),
                (x + 32., y + 21.),
                (x + 44., y + 13.),
                (x + 50., y + 17.),
                (x + 50., y + 32.),
                (x, y + 32.),
            ],
            0x995944,
        );
        self.c.polygon(
            &[
                (x, y + 25.),
                (x + 14., y + 17.),
                (x + 24., y + 23.),
                (x + 38., y + 18.),
                (x + 50., y + 20.),
                (x + 50., y + 32.),
                (x, y + 32.),
            ],
            0x443940,
        );
        for i in 0..5 {
            let chip = rect(r.cx() - 29. + 12. * i as f32, r.b() - 9., 10., 6.);
            self.c
                .rounded(chip, 1., if i == 2 { 0xd28b65 } else { dot });
        }
    }

    pub(super) fn settings_switch(
        &mut self,
        r: Rect,
        a: Action,
        icon: Icon,
        label: &str,
        on: bool,
    ) {
        self.show(r, a, MenuItem::new(icon, label, "", TEXT));
        let track = rect(r.r() - 44., r.cy() - 9., 34., 18.);
        self.c
            .rounded(track, 9., if on { ACCENT } else { SWITCH_OFF });
        self.c.circle(
            pt(track.x + if on { 25. } else { 9. }, track.cy()),
            6.5,
            if on { DARK } else { 0xf5f5f6 },
        );
    }

    pub(super) fn settings(&mut self) {
        let r = self.popover(self.m.menu_pos.x - 302., BAR - 3., 328., 339.);
        let section = |dy| rect(r.x + 18., r.y + dy, r.w - 36., 24.);
        let row = |dy| rect(r.x + 8., r.y + dy, r.w - 16., 36.);
        self.c.text(section(12.), "设置", 14., true, INK, Left);
        self.show(
            rect(r.r() - 41., r.y + 8., 32., 32.),
            Action::Cancel,
            IconButton::new(Icon::Close, 15.),
        );
        self.c.text(section(44.), "选片", 12., true, MUTED, Left);
        self.settings_switch(
            row(69.),
            Action::ToggleAdvance,
            Icon::Bolt,
            "标记后自动前进",
            self.m.prefs.auto_advance,
        );
        self.c.text(
            rect(r.r() - 108., r.y + 69., 41., 36.),
            "A",
            12.,
            false,
            MUTED,
            Right,
        );
        self.c
            .fill(rect(r.x + 18., r.y + 112., r.w - 36., 1.), LINE);
        self.c.text(section(119.), "存储", 12., true, MUTED, Left);
        let cache = self.m.prefs.cache_grid;
        self.settings_switch(
            row(145.),
            Action::ToggleCache,
            Icon::Grid,
            "缓存网格缩略图",
            cache,
        );
        let card = rect(r.x + 16., r.y + 187., r.w - 32., 90.);
        self.c.rounded(card, 8., RAISED);
        let line = rect(card.x + 13., card.y + 7., card.w - 26., 26.);
        self.c.text(line, "本机缓存", 12.5, true, TEXT, Left);
        let usage = match self.m.cache_bytes {
            Some(n) => format!("{} / {} MB", bytes(n), LIMIT / 1_048_576),
            None if self.m.cache_pending => "正在计算…".into(),
            None => "暂时无法读取".into(),
        };
        self.c.text(line, &usage, 12., false, MUTED, Right);
        let track = rect(line.x, card.y + 39., line.w, 4.);
        self.c.rounded(track, 2., BORDER);
        let n = self.m.cache_bytes.unwrap_or_default();
        if n > 0 {
            let width = (n.min(LIMIT) as f32 * track.w / LIMIT as f32).max(3.);
            self.c
                .rounded(rect(track.x, track.y, width, track.h), 2., ACCENT);
        }
        let note = line.shift(0., 48.);
        self.c.text(
            note,
            if cache {
                "再次打开网格时复用"
            } else {
                "已暂停写入"
            },
            12.,
            false,
            MUTED,
            Left,
        );
        let link = rect(line.r() - 86., note.y - 2., 91., 30.);
        if n > 0 {
            self.show(link, Action::ClearCache, ButtonFace::plain(5.));
        }
        self.c.text(
            link,
            "清理缓存…",
            12.5,
            false,
            if n > 0 { ACCENT } else { DIM },
            Center,
        );
        self.c
            .fill(rect(r.x + 18., r.y + 287., r.w - 36., 1.), LINE);
        self.show(
            row(294.),
            Action::Help,
            MenuItem::new(Icon::Keys, "快捷键", "F1", TEXT),
        );
    }

    pub(super) fn confirm_clear_cache(&mut self) {
        let r = Dialog::draw(self.c, self.l.window, 438., 208.);
        let line = rect(r.x + 26., r.y + 21., r.w - 52., 32.);
        self.c
            .text(line, "清理本机缩略图缓存？", 18., true, INK, Left);
        let size = bytes(self.m.cache_bytes.unwrap_or_default());
        self.c.text(
            line.shift(0., 42.),
            &format!("预计释放 {size}。原片、评分和选片记录都会保留。"),
            13.,
            false,
            TEXT,
            Left,
        );
        self.c.text(
            line.shift(0., 68.),
            "再次浏览网格时，会按需重新生成缩略图。",
            13.,
            false,
            MUTED,
            Left,
        );
        self.show(
            rect(r.r() - 223., r.b() - 59., 84., 35.),
            Action::Cancel,
            Button::secondary("取消"),
        );
        self.show(
            rect(r.r() - 128., r.b() - 59., 102., 35.),
            Action::Confirm,
            Button::primary("清理缓存"),
        );
    }
}
