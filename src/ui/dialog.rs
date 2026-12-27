use super::*;

impl Ui<'_> {
    fn card(&self, w: f32, h: f32) -> Rect {
        let r = self.l.window.centered(w, h);
        self.c.fill(self.l.window, 0x9e050608);
        self.c
            .rounded(r.shift(0., 10.).inset(-3., -4.), 18., 0x38000000);
        self.c.rounded(r, 14., 0x202126);
        self.c.outline(r, 14., 0x44454a, 1.);
        r
    }

    pub(super) fn dialog(&mut self) {
        if let Some(op) = &self.m.busy {
            let r = self.card(406., 184.);
            let done = op.progress.current();
            self.c.text(
                rect(r.x + 26., r.y + 19., 340., 30.),
                if op.deleting {
                    "正在移入回收站"
                } else {
                    "正在复制照片"
                },
                17.,
                true,
                INK,
                Left,
            );
            let track = rect(r.x + 26., r.y + 73., r.w - 52., 4.);
            self.c.rounded(track, 2., HOVER);
            let pct = done as f32 / op.total.max(1) as f32;
            if pct > 0. {
                self.c.rounded(
                    rect(track.x, track.y, track.w * pct.min(1.), 4.),
                    2.,
                    ACCENT,
                );
            }
            self.c.text(
                rect(track.x, track.y + 9., track.w, 25.),
                &format!("{} / {} 个文件", count(done), count(op.total)),
                13.,
                false,
                MUTED,
                Left,
            );
            let label = if op.progress.cancelled() {
                "正在停止…"
            } else {
                "停止"
            };
            self.button(
                rect(r.r() - 114., r.b() - 54., 88., 32.),
                Action::StopOperation,
                label,
                0x393a42,
                INK,
            );
            return;
        }
        match self.m.modal {
            Modal::None => (),
            Modal::Help => self.help(),
            Modal::Delete { scope, target } | Modal::Export { scope, target } => {
                self.confirm(target, scope)
            }
            Modal::Appearance => self.appearance(),
            Modal::More => self.more(),
            Modal::Context => self.context(),
            Modal::Folders(start) => self.folders(start),
        }
    }

    fn help(&mut self) {
        let r = self.card(644., 478.);
        self.c.icon(
            rect(r.x + 23., r.y + 19., 26., 31.),
            Icon::Keys,
            23.,
            ACCENT,
        );
        self.c.text(
            rect(r.x + 59., r.y + 19., 300., 31.),
            "快捷键",
            18.,
            true,
            INK,
            Left,
        );
        self.tool(
            rect(r.r() - 53., r.y + 18., 32., 32.),
            Action::Cancel,
            Icon::Close,
            16.,
            false,
        );
        let rows = [
            [
                ("上一张 / 下一张", "←   →"),
                ("连翻 / 换速", "S   /   Shift + S"),
                ("切换网格 / 单张", "G"),
                ("照片信息", "I"),
                ("切换 RAW / JPG", "J"),
                ("适应 / 100%", "Z  或双击"),
                ("放大 / 缩小", "滚轮   +   -"),
                ("RAW / 系统解码", "R   /   Shift + R"),
                ("外观 / 胶片条", "L   T"),
                ("全屏 / 退出", "F   Esc"),
            ],
            [
                ("切换星标", "P  或空格"),
                ("待删 / 取消待删", "X"),
                ("清除标记", "U"),
                ("撤销上次标记", "Ctrl + Z"),
                ("标记后自动前进", "A"),
                ("删除当前照片", "Delete"),
                ("清理所有待删", "Ctrl + Delete"),
                ("导出星标或所选", "Ctrl + E"),
                ("打开文件夹", "Ctrl + O"),
                ("在文件夹中显示", "Ctrl + R"),
            ],
        ];
        self.c.fill(rect(r.cx(), r.y + 72., 1., 330.), LINE);
        for (column, items) in rows.iter().enumerate() {
            let x = if column == 0 { r.x + 27. } else { r.cx() + 25. };
            for (i, (label, key)) in items.iter().enumerate() {
                let y = r.y + 67. + i as f32 * 34.;
                self.c
                    .text(rect(x, y, 149., 28.), label, 13., false, TEXT, Left);
                let width = (estimated(key, 12.) + 18.).max(29.);
                let k = rect(x + 269. - width, y + 2., width, 24.);
                self.c.rounded(k, 5., 0x33343a);
                self.c.text(k, key, 12., true, INK, Center);
            }
        }
        self.c
            .fill(rect(r.x + 26., r.b() - 59., r.w - 52., 1.), LINE);
        self.c.text(
            rect(r.x + 26., r.b() - 47., r.w - 52., 28.),
            "网格可框选、Ctrl 多选、Shift 连选。按 Ctrl + A 全选，Ctrl + Shift + O 添加文件夹。",
            12.5,
            false,
            MUTED,
            Left,
        );
    }

    fn confirm(&mut self, target: Target, scope: Scope) {
        let deleting = matches!(self.m.modal, Modal::Delete { .. });
        let ids = self.m.target_ids(target);
        let batch = ids.len() > 1 || target == Target::Rejects;
        let photo = ids.first().map(|&i| self.m.catalog.photos[i].as_ref());
        let choices = !deleting || batch || photo.is_some_and(|p| p.jpeg.is_some());
        let files = self.m.modal_files();
        let count_files = files.len();
        let sum = files.iter().map(|f| f.len).sum::<u64>();
        let sources = files
            .iter()
            .filter_map(|file| file.path.parent())
            .collect::<std::collections::HashSet<_>>()
            .len();
        let starred = ids
            .iter()
            .filter(|&&i| self.m.review.marks[i] == Mark::Pick)
            .count();
        let r = self.card(464., if choices { 297. } else { 242. });
        let x = r.x + 28.;
        let width = r.w - 56.;
        let headline = match (deleting, target) {
            (true, Target::Rejects) => format!("清理待删照片（{} 张）", count(ids.len())),
            (true, _) if batch => format!("将选中的 {} 张照片移入回收站？", count(ids.len())),
            (true, _) => "移入回收站？".into(),
            (_, Target::Picks) => format!("导出 {} 张星标照片", count(ids.len())),
            _ => format!("复制选中的 {} 张照片", count(ids.len())),
        };
        let tint = if deleting { DANGER } else { ACCENT };
        self.c.icon(
            rect(x, r.y + 25., 26., 30.),
            if deleting { Icon::Trash } else { Icon::Export },
            23.,
            tint,
        );
        self.c.text(
            rect(x + 37., r.y + 23., width - 39., 33.),
            &headline,
            19.,
            true,
            INK,
            Left,
        );
        let mut y = r.y + 68.;
        let note = if deleting && batch {
            match scope {
                Scope::All => "将处理这些照片的全部文件，包括同名 RAW 和 JPG。",
                Scope::Raw => "只将 ARW 和 DNG 移入回收站，保留 JPG。",
                Scope::Jpeg => "只将 JPG 和 JPEG 移入回收站，保留 RAW。",
            }
            .to_owned()
        } else if deleting {
            let names = files
                .iter()
                .map(|f| f.name())
                .collect::<Vec<_>>()
                .join("   +   ");
            if self.m.catalog.folders.len() > 1 {
                let src = files
                    .first()
                    .and_then(|f| f.path.parent())
                    .and_then(|d| d.file_name())
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                format!("{src}   /   {names}")
            } else {
                names
            }
        } else if sources > 1 {
            "按来源分子文件夹复制，遇到同名文件会跳过。".to_owned()
        } else {
            "复制原文件到所选文件夹，遇到同名文件会跳过。".to_owned()
        };
        self.c
            .text(rect(x, y, width, 26.), &note, 13.5, false, TEXT, Left);
        y += 40.;
        if choices {
            let row = rect(x, y, width, 37.);
            self.c.rounded(row, 8., DARK);
            let tw = (width - 6.) / 3.;
            for (i, (target, label)) in [
                (
                    Scope::All,
                    if deleting && !batch {
                        "整组"
                    } else {
                        "全部文件"
                    },
                ),
                (Scope::Raw, "仅 RAW"),
                (Scope::Jpeg, "仅 JPG"),
            ]
            .into_iter()
            .enumerate()
            {
                let selected = scope == target;
                let t = rect(row.x + 3. + tw * i as f32, row.y + 3., tw, 31.);
                self.button_bg(
                    t,
                    Action::Choose(target),
                    if selected { 0x3b3c43 } else { 0 },
                    RAISED,
                    6.,
                );
                self.c.text(
                    t,
                    label,
                    13.,
                    selected,
                    if selected { INK } else { MUTED },
                    Center,
                );
            }
            y += 55.;
        }
        let summary = if count_files == 0 {
            "没有符合条件的文件".to_owned()
        } else {
            format!(
                "{} 个文件   ·   {}   ·   {} 个文件夹",
                count(count_files),
                bytes(sum),
                count(sources)
            )
        };
        self.c
            .text(rect(x, y, width, 25.), &summary, 14., true, INK, Left);
        let desc = if deleting && starred > 0 {
            format!(
                "选择范围内有 {} 张星标照片。请确认文件范围。",
                count(starred)
            )
        } else if deleting {
            "可从 Windows 回收站还原。".to_owned()
        } else {
            "原片和选片标记均保持不变。".to_owned()
        };
        self.c.text(
            rect(x, y + 26., width, 23.),
            &desc,
            12.5,
            false,
            if deleting && starred > 0 {
                DANGER
            } else {
                MUTED
            },
            Left,
        );
        let confirm = rect(r.r() - 158., r.b() - 62., 130., 36.);
        self.button(
            rect(confirm.x - 100., confirm.y, 90., 36.),
            Action::Cancel,
            "取消",
            0x35363c,
            INK,
        );
        let label = if deleting {
            "移入回收站"
        } else {
            "选择文件夹…"
        };
        if count_files > 0 {
            self.button(confirm, Action::Confirm, label, tint, DARK);
        } else {
            self.c.text(confirm, label, 13., true, DIM, Center);
        }
    }
}
