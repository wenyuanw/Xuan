use super::*;

impl Ui<'_> {
    pub(super) fn card(&self, w: f32, h: f32) -> Rect {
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
                op.label,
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
            Modal::Assist => self.assist_panel(),
            Modal::Parameters => self.parameters(),
            Modal::Sidecars | Modal::ReadStars | Modal::SaveStars => self.sidecar_dialog(),
            Modal::Help => self.help(),
            Modal::Delete { scope, target } | Modal::Export { scope, target } => {
                self.confirm(target, scope)
            }
            Modal::Appearance => self.appearance(),
            Modal::Settings => self.settings(),
            Modal::PaceMenu => self.pace_menu(),
            Modal::Sources => self.sources(),
            Modal::PhotoMenu => self.photo_menu(),
            Modal::ClearCache => self.confirm_clear_cache(),
            Modal::Organize => self.organize(),
            Modal::Sort => self.sorting(),
            Modal::Arrange => self.arrange(),
            Modal::Context => self.context(),
            Modal::Folders(start) => self.folders(start),
        }
    }

    fn sidecar_dialog(&mut self) {
        let r = self.card(502., 318.);
        let body = |y, h| rect(r.x + 28., r.y + y, r.w - 56., h);
        let title = match self.m.modal {
            Modal::ReadStars => "导入 XMP 评分与标记",
            Modal::SaveStars => "写入 XMP 旁车文件",
            _ => "XMP 评分与标记",
        };
        self.c.text(body(22., 32.), title, 19., true, INK, Left);
        let close = rect(r.x + 28., r.b() - 62., 84., 35.);
        self.button(close, Action::Cancel, "取消", RAISED, TEXT);
        let Some(plan) = &self.m.sidecars else {
            self.c.text(
                body(96., 55.),
                "正在检查同名 .xmp 文件…",
                14.,
                false,
                TEXT,
                Left,
            );
            return;
        };
        let n = plan.changes.len();
        let w = plan.writes();
        let scope = match self.m.xmp_scope {
            XmpScope::Current if self.m.comparing() => "右侧当前照片",
            XmpScope::Current => "当前照片",
            XmpScope::Selection => "网格所选",
            XmpScope::List => "当前列表",
        };
        let source = format!(
            "{}  ·  {} 张照片     {} 份跳过或受保护",
            scope,
            count(plan.examined),
            count(plan.skipped)
        );
        self.c
            .text(body(60., 27.), &source, 13., false, MUTED, Left);
        let confirm = matches!(self.m.modal, Modal::ReadStars | Modal::SaveStars);
        let lines = match self.m.modal {
            Modal::ReadStars => [
                format!("将替换本机 {} 张照片的评分或标记。", count(n)),
                format!(
                    "包含 {} 张新增待删照片，导入不会删除任何照片。",
                    count(plan.rejects)
                ),
                "读取刚才检查的记录，可按 Ctrl + Z 整批撤销。".into(),
            ],
            Modal::SaveStars => [
                format!(
                    "在原照片旁新建 {} 份、更新 {} 份 .xmp。",
                    count(w - plan.updates),
                    count(plan.updates)
                ),
                "现有旁车会备份为 .bak，保留其他编辑信息。".into(),
                "待删导出为 −1，其他软件可读取。照片原件保持不变。".into(),
            ],
            _ => [
                format!(
                    "可导入 {} 张，含 {} 张新增待删。",
                    count(n),
                    count(plan.rejects)
                ),
                format!(
                    "可写入 {} 份，含 {} 份更新。只导出已评分或已标记项。",
                    count(w),
                    count(plan.updates)
                ),
                "同名 RAW 与 JPG 共用一份。跳过同名冲突或无效文件。".into(),
            ],
        };
        for (i, s) in lines.iter().enumerate() {
            self.c.text(
                body(107. + i as f32 * 37., 30.),
                s,
                13.5,
                i == 0,
                if i == 0 { INK } else { TEXT },
                Left,
            );
        }
        self.c.fill(body(231., 1.), LINE);
        if confirm {
            let label = if self.m.modal == Modal::ReadStars {
                "确认导入"
            } else {
                "确认写入"
            };
            self.button(
                rect(r.r() - 146., close.y, 118., 35.),
                Action::Confirm,
                label,
                JADE,
                DARK,
            );
        } else {
            for (nth, label, action, enabled) in [
                (0, "导入…", Action::ReadStars, n > 0),
                (1, "写入…", Action::SaveStars, w > 0),
            ] {
                let b = rect(r.r() - 258. + nth as f32 * 119., close.y, 111., 35.);
                if enabled {
                    self.button(b, action, label, TINT, JADE)
                } else {
                    self.c.text(b, label, 13., false, DIM, Center);
                }
            }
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
                ("进入 / 退出对照", "C"),
                ("固定 / 交换 / 同步", "V   W   Y"),
                ("照片信息", "I"),
                ("切换 RAW / JPG", "J"),
                ("适应 / 100%", "Z  或双击"),
                ("放大 / 缩小", "滚轮   +   -"),
                ("RAW / 系统解码", "R   /   Shift + R"),
                ("外观 / 胶片条", "L   T"),
                ("全屏看图或对照", "F   /   Esc"),
            ],
            [
                ("切换保留", "P  或空格"),
                ("待删 / 取消待删", "X"),
                ("清除标记", "U"),
                ("撤销标记或评分", "Ctrl + Z"),
                ("标记后自动前进", "A"),
                ("删除当前或所选", "Delete"),
                ("清理范围内待删", "Ctrl + Delete"),
                ("导出保留或所选", "Ctrl + E"),
                ("打开文件夹", "Ctrl + O"),
                ("追加文件夹", "Ctrl + Shift + O"),
                ("评分 / 清除评分", "1–5   Shift + 0"),
                ("网格全选 / 取消", "Ctrl + A / D"),
            ],
        ];
        self.c.fill(rect(r.cx(), r.y + 72., 1., 330.), LINE);
        for (column, items) in rows.iter().enumerate() {
            let x = if column == 0 { r.x + 27. } else { r.cx() + 25. };
            for (i, (label, key)) in items.iter().enumerate() {
                let y = r.y + 63. + i as f32 * 29.;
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
            "O 筛选与排序    D 拍摄参数    B 辅助选片    M 同步 XMP    Ctrl + 1 全部",
            12.5,
            false,
            MUTED,
            Left,
        );
    }

    pub(super) fn sample(&mut self, id: usize, tile: Rect) {
        self.c.rounded(tile, 5., DARK);
        let thumb = self
            .m
            .loader
            .thumbnail(self.m.key(id, Level::Strip))
            .or_else(|| self.m.image().filter(|(k, _)| k.id == id))
            .or_else(|| self.m.reference_image().filter(|(k, _)| k.id == id));
        if let Some((k, f)) = thumb {
            self.c.image(k, f, tile, 5., 1.);
        } else {
            self.c.icon(tile, Icon::Image, 19., DIM);
        }
        self.c
            .outline(tile.inset(0.5, 0.5), 4.5, alpha(INK, 24), 1.);
        if self.m.review.marks[id] == Mark::Pick {
            self.badge(rect(tile.x + 4., tile.y + 4., 15., 15.), Mark::Pick);
        }
    }
    fn confirm(&mut self, target: Target, scope: Scope) {
        let deleting = matches!(self.m.modal, Modal::Delete { .. });
        let plan = self.m.file_plan();
        let ids = &plan.ids;
        let batch = plan.selected > 1 || target == Target::Rejects;
        let includes_pin = deleting && self.m.reference().is_some_and(|pin| ids.contains(&pin.id));
        let [total, raw, jpg] = plan.available;
        let choices = (raw > 0 && raw < total) || (jpg > 0 && jpg < total) || scope != Scope::All;
        let files = plan.files;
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
        let r = self.card(486., if choices { 339. } else { 286. });
        let x = r.x + 28.;
        let width = r.w - 56.;
        let headline = match (deleting, target) {
            (true, Target::Rejects) => "清理待删照片？".to_owned(),
            (true, Target::Selection) => "将所选照片移入回收站？".to_owned(),
            (true, Target::Current) if self.m.comparing() => "将右侧照片移入回收站？".to_owned(),
            (true, _) => "将照片移入回收站？".to_owned(),
            (_, Target::Picks) => "导出保留照片".to_owned(),
            (_, Target::Current) if self.m.comparing() => "复制右侧当前照片".to_owned(),
            (_, Target::Current) => "复制这张照片".to_owned(),
            _ => "复制所选照片".to_owned(),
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
        if ids.is_empty() {
            self.c.rounded(rect(x, y, width, 56.), 6., DARK);
            self.c.text(
                rect(x, y, width, 56.),
                "当前范围没有匹配的照片",
                13.,
                false,
                MUTED,
                Center,
            );
        } else if !batch {
            self.sample(ids[0], rect(x, y, 80., 56.));
            let names = files
                .iter()
                .map(|f| f.name())
                .collect::<Vec<_>>()
                .join("  +  ");
            let parent = files[0]
                .path
                .parent()
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy())
                .unwrap_or_default();
            let hint = match scope {
                Scope::Raw => "保留同名 JPG",
                Scope::Jpeg => "保留同名 RAW",
                Scope::All if files.len() > 1 => "包含同名 RAW 和 JPG",
                Scope::All if deleting => "来源",
                _ => "复制原文件",
            };
            self.c.text(
                rect(x + 95., y + 2., width - 95., 25.),
                &names,
                13.5,
                true,
                INK,
                Left,
            );
            self.c.text(
                rect(x + 95., y + 29., width - 95., 22.),
                &if choices {
                    format!("{hint}   ·   {parent}")
                } else {
                    parent.into_owned()
                },
                12.,
                false,
                MUTED,
                Left,
            );
        } else {
            for (i, &id) in ids.iter().take(4).enumerate() {
                self.sample(id, rect(x + 79. * i as f32, y, 72., 56.));
            }
            let offset = 79. * ids.len().min(4) as f32;
            let n = rect(x + offset, y, width - offset, 56.);
            let a = if ids.len() == plan.selected {
                format!("共 {} 张", count(ids.len()))
            } else {
                format!("{} / {} 张", count(ids.len()), count(plan.selected))
            };
            self.c.text(n, &a, 13., true, TEXT, Center);
        }
        y += 72.;
        if choices {
            let row = rect(x, y, width, 37.);
            self.c.rounded(row, 8., 0x101115);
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
                let n = plan.available[i];
                if n > 0 {
                    self.button_bg(
                        t,
                        Action::Choose(target),
                        if selected { 0x3b3c43 } else { 0 },
                        RAISED,
                        6.,
                    );
                    if selected {
                        self.c.outline(t, 6., alpha(INK, 16), 1.);
                    }
                }
                self.c.text(
                    t,
                    &format!("{label}   {}", count(n)),
                    12.5,
                    selected,
                    if n == 0 {
                        alpha(DIM, 142)
                    } else if selected {
                        INK
                    } else {
                        MUTED
                    },
                    Center,
                );
            }
            y += 55.;
        }
        let summary = if count_files == 0 {
            "没有符合条件的文件".to_owned()
        } else {
            format!(
                "{} 张照片   ·   {} 个文件   ·   {}   ·   {} 个文件夹",
                count(ids.len()),
                count(count_files),
                bytes(sum),
                count(sources)
            )
        };
        self.c
            .text(rect(x, y, width, 25.), &summary, 14., true, INK, Left);
        let warning = deleting && (includes_pin || starred > 0);
        let desc = if includes_pin {
            "本次清理包含左侧参照图。可从 Windows 回收站还原。".to_owned()
        } else if deleting && starred > 0 {
            format!(
                "包含 {} 张保留照片。可从 Windows 回收站还原。",
                count(starred)
            )
        } else if deleting && count_files > 0 {
            match scope {
                Scope::All if batch && count_files > ids.len() => {
                    "包含同名 RAW 和 JPG。可从 Windows 回收站还原。"
                }
                Scope::Raw => "只移入 RAW 文件，JPG 保留在原处。",
                Scope::Jpeg => "只移入 JPG 文件，RAW 保留在原处。",
                Scope::All => "确认后移入 Windows 回收站。",
            }
            .to_owned()
        } else if deleting {
            "请更换文件范围。".to_owned()
        } else if sources > 1 {
            "按来源分子文件夹复制，遇到同名文件会跳过。".to_owned()
        } else {
            "复制原文件，遇到同名文件会跳过。".to_owned()
        };
        self.c.text(
            rect(x, y + 26., width, 23.),
            &desc,
            12.5,
            false,
            if warning { DANGER } else { MUTED },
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
