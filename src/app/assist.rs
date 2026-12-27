use super::*;
use std::sync::{Arc, atomic::AtomicUsize, mpsc::TryRecvError};
use xuan::analysis::{self, View};
pub(super) type Sweep =
    xuan::task::Task<Result<(analysis::Report, Vec<xuan::metadata::Info>), String>>;

impl App {
    pub(super) fn sweep(&mut self) {
        if self.study.is_some() || self.m.catalog.photos.is_empty() {
            return;
        }
        let album = Arc::clone(&self.m.catalog);
        let done = Arc::new(AtomicUsize::new(0));
        let progress = done.clone();
        let eyes = !self.m.assist.basic_only;
        match xuan::task::Task::spawn("local-inspection", move |gate| {
            analysis::inspect(&album, gate, &progress, eyes)
        }) {
            Ok(t) => {
                self.study = Some(t);
                self.m.assist.progress = Some(done);
                self.m.assist.paused = false;
                self.timer(STUDY, 190);
            }
            Err(_) => {
                self.m.modal = Modal::None;
                self.notify("无法启动本机分析");
            }
        }
        self.invalidate();
    }
    pub(super) fn stop_study(&mut self) {
        self.study = None;
        self.m.assist.progress = None;
        self.m.assist.paused = false;
        self.cancel_timer(STUDY);
        self.invalidate();
    }
    pub(super) fn pause_study(&mut self) {
        if let Some(job) = &self.study {
            let pause = !self.m.assist.paused;
            job.pause(pause);
            self.m.assist.paused = pause;
            self.invalidate();
        }
    }
    pub(super) fn poll_study(&mut self) {
        let Some(job) = &self.study else { return };
        if self.m.scanning
            || self.m.rapid() && !self.m.grid
            || self.m.loading
            || self.m.busy.is_some()
            || !matches!(self.m.modal, Modal::None | Modal::Assist)
            || self.m.pressed != Action::None
            || self.m.marquee.is_some()
        {
            job.defer();
            self.timer(STUDY, 190);
            return;
        }
        match job.poll() {
            Ok(Ok((report, info))) => {
                self.stop_study();
                self.m.review.clear_groups();
                self.m.shots = info;
                self.indexer = None;
                if self.m.prefs.order.by == xuan::order::Sort::Taken {
                    self.m.apply_order();
                }
                let n = report.analysed();
                self.m.assist.report = Some(report);
                if self.m.modal == Modal::Assist {
                    self.m.assist.summarize(self.m.review.bounds());
                } else {
                    self.notify(format!("已分析 {n} 张照片 · B 查看结果"))
                }
                self.invalidate();
            }
            Err(TryRecvError::Empty) => {
                if self.m.modal == Modal::Assist {
                    self.invalidate()
                }
                self.timer(STUDY, 190);
            }
            _ => {
                self.stop_study();
                self.m.modal = Modal::None;
                self.notify("分析未完成，请重试");
            }
        }
    }

    pub(super) fn clear_study(&mut self) {
        if self.study.is_none() && self.m.assist.report.take().is_some() {
            let scoped = !matches!(self.m.review.view(), View::All | View::Exif);
            self.m.review.clear_groups();
            self.m.hover = Action::None;
            if scoped {
                self.m.changed();
                self.changed();
            }
            self.invalidate();
        }
    }

    pub(super) fn choose_member(&mut self, left: bool) {
        if !self.m.review.view().inside_group() {
            return;
        }
        let choice = if left {
            self.m.reference().map(|p| p.id)
        } else {
            self.m.review.id()
        };
        let Some(id) = choice else { return };
        let Some(n) = self.m.review.keep_member(id) else {
            self.notify("请清除筛选或多选，再从完整组内选择一张");
            return;
        };
        self.mark_dirty();
        let label = if left { "左图" } else { "当前图" };
        self.notify(format!(
            "已保留{label} · 另外 {n} 张新标为待删 · Ctrl + Z 撤销"
        ));
    }

    pub(super) fn apply_view(&mut self, view: View) {
        self.m.modal = Modal::None;
        self.m.hover = Action::None;
        if view != View::All
            && self
                .m
                .assist
                .report
                .as_ref()
                .is_some_and(|r| !r.select(view, self.m.review.bounds()).iter().any(|v| *v))
        {
            self.m.modal = Modal::Assist;
            self.invalidate();
            return;
        }
        if view == View::All && self.m.review.view() == View::Exif {
            self.m.review.set_view(View::All, vec![], None);
            self.m.changed();
        } else {
            self.m.view_assistance(view);
        }
        self.changed();
    }
    pub(super) fn assist_key(&mut self, key: VIRTUAL_KEY) -> Effect {
        if self.study.is_some() {
            match key {
                VK_SPACE => self.pause_study(),
                VK_RETURN | VK_B => self.m.modal = Modal::None,
                _ => {}
            }
        } else if self.m.assist.report.is_none() {
            match key {
                VK_RETURN => self.sweep(),
                VK_E => self.m.assist.basic_only = !self.m.assist.basic_only,
                VK_B => self.m.modal = Modal::None,
                _ => {}
            }
        } else {
            match key {
                VK_1 => self.apply_view(View::Bursts),
                VK_2 => self.apply_view(View::Similar),
                VK_3 => self.apply_view(View::Best),
                VK_4 => self.apply_view(View::Soft),
                VK_5 => self.apply_view(View::Dark),
                VK_6 => self.apply_view(View::Bright),
                VK_7 => self.apply_view(View::Copies),
                VK_8 => self.apply_view(View::Eyes),
                VK_0 => self.apply_view(View::All),
                VK_R => self.clear_study(),
                VK_B | VK_RETURN => self.m.modal = Modal::None,
                _ => {}
            }
        }
        self.invalidate();
        Effect::None
    }
}
