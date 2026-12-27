use super::*;

impl Ui<'_> {
    pub(super) fn badge(&mut self, r: Rect, mark: Mark) {
        match mark {
            Mark::Pick => {
                self.c.rounded(r, 4.5, ACCENT);
                self.c.icon(r, Icon::Starred, r.w * 0.66, 0x3a2712);
            }
            Mark::Reject => {
                self.c.rounded(r, 4.5, 0xe0a33f43);
                self.c.icon(r, Icon::Close, r.w * 0.7, 0xfefefe);
            }
            Mark::None => {}
        }
    }

    fn miniature(&mut self, pos: usize, r: Rect) {
        let id = self.m.review.visible[pos];
        let pin = self.m.reference().is_some_and(|pin| pin.id == id);
        let key = self.m.key(id, Level::Strip);
        let current = pos == self.m.review.pos;
        let hot = self.hot(Action::Thumb(pos));
        let mark = self.m.review.marks[id];
        let opacity = if current || pin || hot {
            1.
        } else if mark == Mark::Reject {
            0.46
        } else {
            0.79
        };
        self.c.rounded(r, 4., 0x24252a);
        if let Some((key, f)) = self.m.loader.thumbnail(key) {
            let (iw, ih) = f.oriented();
            let dest = if ih > iw {
                r.fit(iw as f32, ih as f32)
            } else {
                r.cover(iw as f32, ih as f32)
            };
            self.c.clip(r);
            self.c.image(key, f, dest, 4., opacity);
            self.c.unclip();
        } else if self.m.loader.failed(key).is_some() {
            self.c.icon(r, Icon::Image, 19., DIM);
        } else {
            self.c.rounded(r.centered(20., 2.), 1., 0x383940);
        }
        self.c.outline(r.inset(0.5, 0.5), 4., 0x14ffffff, 1.);
        if current || pin || hot {
            self.c.outline(
                r.inset(-2.5, -2.5),
                6.5,
                if current && self.m.comparing() {
                    JADE
                } else if current {
                    ORANGE
                } else if pin {
                    TEXT
                } else {
                    MUTED
                },
                if current { 2. } else { 1. },
            );
        }
        if pin {
            let badge = rect(r.r() - 22., r.y + 5., 17., 17.);
            self.c.rounded(badge, 4., TINT);
            self.c.icon(badge, Icon::Pin, 13., JADE);
        }
        self.badge(rect(r.x + 5., r.y + 5., 17., 17.), mark);
    }

    pub(super) fn filmstrip(&mut self) {
        let r = self.l.strip;
        self.c.fill(r, PANEL);
        self.c.fill(rect(r.x, r.y, r.w, 1. / self.m.dpi), LINE);
        self.c.clip(r);
        let n = self.m.review.len();
        for pos in self.l.strip_range(self.m.strip_offset, n) {
            let cell = self.l.strip_item(pos, self.m.strip_offset);
            if cell.x > r.r() || cell.r() < 0. {
                continue;
            }
            self.hit(cell.inset(-3., -4.), Action::Thumb(pos));
            self.miniature(pos, cell);
        }
        if self.l.strip_max(n) > 0. {
            let handle = self.m.scrub_rect();
            self.c
                .rounded(rect(RAIL, handle.y, r.w - RAIL * 2., 3.), 1.5, 0x292a2e);
            self.hit(
                rect(RAIL - 3., handle.y - 5., r.w - RAIL * 2. + 6., 14.),
                Action::Scrub,
            );
            let hot = self.hot(Action::Scrub) || self.m.pressed == Action::Scrub;
            self.c.rounded(
                if hot { handle.inset(0., -1.) } else { handle },
                2.5,
                if hot { ACCENT } else { 0x686a71 },
            );
        }
        self.c.unclip();
    }
}
