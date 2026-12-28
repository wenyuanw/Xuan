use super::*;
use xuan::facets::{FIELDS, PAGE, Panel};

impl App {
    pub(super) fn start_index(&mut self) {
        if self.indexer.is_some() {
            return;
        }
        let album = self.m.catalog.clone();
        let store = self.store.clone();
        self.m.index_progress = Default::default();
        let progress = self.m.index_progress.clone();
        match xuan::task::Task::spawn("photo-metadata", move |gate| {
            store.index(&album, |count| {
                progress.store(count, std::sync::atomic::Ordering::Relaxed);
                gate.ready()
            })
        }) {
            Ok(task) => {
                self.indexer = Some(task);
                self.timer(INDEX, 15);
                if self.m.modal != Modal::Parameters {
                    self.notify("正在后台读取拍摄时间…");
                }
            }
            Err(_) => {
                if self.m.modal == Modal::Parameters {
                    self.m.modal = Modal::None;
                }
                self.notify("无法启动拍摄信息读取");
            }
        }
    }

    pub(super) fn open_parameters(&mut self) -> Effect {
        if self.m.catalog.photos.is_empty() {
            self.notify("请先打开照片文件夹");
            return Effect::None;
        }
        let effect = if self.m.full {
            self.toggle_full()
        } else {
            Effect::None
        };
        self.m.modal = Modal::Parameters;
        self.m.parameters = None;
        if self.m.shots.len() != self.m.catalog.photos.len() {
            self.start_index()
        } else {
            self.load_parameters()
        }
        self.invalidate();
        effect
    }

    pub(super) fn load_parameters(&mut self) {
        let mut panel = Panel::default();
        if let Some(query) = self.m.review.criteria() {
            panel.query = query.clone();
            panel.field = (0..FIELDS.len())
                .find(|&f| !query.choices(f).is_empty())
                .unwrap_or(0);
        }
        panel.refresh_for(&self.m.catalog, &self.m.shots, &self.m.review);
        self.m.parameters = Some(panel);
        self.invalidate();
    }

    pub(super) fn edit_parameters(&mut self, a: Action) -> Effect {
        if a == Action::Cancel {
            self.m.modal = Modal::None;
            self.m.parameters = None;
            self.m.hover = Action::None;
            self.invalidate();
            return Effect::None;
        }
        let Some(panel) = &mut self.m.parameters else {
            return Effect::None;
        };
        match a {
            Action::Confirm if panel.matches > 0 => {
                let (query, mask) = self.m.parameters.take().unwrap().finish();
                self.m.modal = Modal::None;
                self.m.hover = Action::None;
                self.m.review.set_criteria(query, mask);
                self.m.changed();
                self.changed();
                return Effect::None;
            }
            Action::Field(i) if i < FIELDS.len() => {
                panel.field = i;
                panel.cursor = 0;
            }
            Action::Value(i) => panel.toggle(i),
            Action::ResetQuery => {
                panel.query = Default::default();
                panel.cursor = 0;
            }
            Action::Page(by) => {
                panel.step(by);
                self.m.hover = Action::None;
                self.invalidate();
                return Effect::None;
            }
            _ => return Effect::None,
        }
        panel.refresh_for(&self.m.catalog, &self.m.shots, &self.m.review);
        self.invalidate();
        Effect::None
    }

    pub(super) fn parameter_key(&mut self, key: VIRTUAL_KEY) -> Effect {
        if key == VK_D {
            return self.edit_parameters(Action::Cancel);
        }
        let Some(panel) = self.m.parameters.as_ref() else {
            return Effect::None;
        };
        let a = match key {
            VK_LEFT => Action::Field((panel.field + FIELDS.len() - 1) % FIELDS.len()),
            VK_RIGHT | VK_TAB => Action::Field((panel.field + 1) % FIELDS.len()),
            VK_UP => Action::Page(-1),
            VK_DOWN => Action::Page(1),
            VK_PRIOR => Action::Page(-(PAGE as isize)),
            VK_NEXT => Action::Page(PAGE as isize),
            VK_SPACE => Action::Value(panel.cursor),
            VK_DELETE => Action::ResetQuery,
            VK_RETURN => Action::Confirm,
            _ if (VK_1.0..=VK_8.0).contains(&key.0) => Action::Field(usize::from(key.0 - VK_1.0)),
            _ => return Effect::None,
        };
        self.edit_parameters(a)
    }
}
