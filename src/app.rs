use crate::{
    io_worker::{Event, Job, Open, Worker},
    win,
};
use std::{path::PathBuf, time::Instant};
use windows::Win32::{
    Foundation::HWND,
    Graphics::Gdi::InvalidateRect,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
use xuan::{
    decode::{Apartment, Level},
    files::Progress,
    geometry::{GRID_WIDTH, Point, Scale, pt},
    loader::Key,
    model::{Action, Modal, Model, Operation, Scope, Target, XmpScope},
    paint::{Canvas, HardwareTarget},
    review::{Filter, Mark},
    store::{Store, Theme},
    ui,
};

mod assist;
mod duplicates;
mod facets;
mod input;
mod playback;
mod scroll;

const REFINE: usize = 1;
const SAVE: usize = 2;
const HINT: usize = 3;
const NOTICE: usize = 4;
const FULL_HIDE: usize = 5;
const PROGRESS: usize = 6;
const SCROLL: usize = 7;
const MARQUEE: usize = 8;
const INITIAL_PAINT: usize = 9;
const DISPLAY_TIMEOUT: usize = 10;
const MOTION: usize = 11;
const REFLOW: usize = 12;
const INDEX: usize = 13;
const RECENT: usize = 14;
const SIDECARS: usize = 15;
const STUDY: usize = 16;
const DUPLICATES: usize = 17;

#[derive(Default)]
pub enum Effect {
    #[default]
    None,
    Open(PathBuf, bool),
    Export,
    Reveal(PathBuf),
    Quit,
    Minimize,
    Maximize,
    Full(bool),
}

pub struct App {
    pub hwnd: HWND,
    pub m: Model,
    hits: ui::HitMap,
    canvas: Option<Canvas>,
    gpu_pending: Option<std::sync::mpsc::Receiver<Option<HardwareTarget>>>,
    gpu_failures: u8,
    pixel_size: (u32, u32),
    worker: Worker,
    store: Store,
    indexer: Option<xuan::task::Task<Vec<xuan::metadata::Info>>>,
    xmp: Option<xuan::task::Task<xuan::xmp::Plan>>,
    study: Option<assist::Sweep>,
    duplicates: Option<duplicates::Job>,
    dirty: bool,
    save_enabled: bool,
    closing: bool,
    grid_click: Option<Instant>,
    drag_origin: Point,
    drag_base: Option<xuan::review::Selection>,
    drag_scroll: f32,
    drag_additive: bool,
    drag_shift: bool,
    drag_pan: Point,
    inspecting: bool,
    inspect_left: bool,
    grab: f32,
    scroll: Option<ui::Animation>,
    animations: bool,
    wheel: f32,
    motion: Option<playback::Motion>,
    clock: Option<playback::Clock>,
    navigation_at: Instant,
    presented: Option<Key>,
    next_upload: Option<Key>,
    diagnostics: Option<win::Diagnostics>,
}

impl App {
    pub fn new(hwnd: HWND, mut paths: Vec<PathBuf>) -> Self {
        let store = Store::local();
        let prefs = store.preferences();
        let grid = paths.first().is_some_and(|p| p.as_os_str() == "--grid");
        if grid {
            paths.remove(0);
        }
        let resume = paths.is_empty();
        if resume {
            paths = prefs.folders.clone();
            if paths.is_empty() && !prefs.last_folder.as_os_str().is_empty() {
                paths.push(prefs.last_folder.clone());
            }
        }
        let focus =
            (resume && !prefs.last_photo.as_os_str().is_empty()).then(|| prefs.last_photo.clone());
        let window = hwnd.0 as usize;
        let mut m = Model::new(prefs, move || win::wake(window, win::WM_READY));
        m.grid = grid || (resume && m.prefs.grid_view);
        m.light = win::update_theme(hwnd, m.prefs.theme);
        m.loader
            .set_thumbnails(store.thumbnails(m.prefs.cache_grid));
        let worker = Worker::new(store.clone(), hwnd);
        let mut app = Self {
            hwnd,
            m,
            hits: ui::HitMap::default(),
            canvas: None,
            gpu_pending: None,
            gpu_failures: 0,
            pixel_size: (0, 0),
            worker,
            store,
            indexer: None,
            xmp: None,
            study: None,
            duplicates: None,
            dirty: false,
            save_enabled: true,
            closing: false,
            grid_click: None,
            drag_origin: Point::default(),
            drag_base: None,
            drag_scroll: 0.,
            drag_additive: false,
            drag_shift: false,
            drag_pan: Point::default(),
            inspecting: false,
            inspect_left: false,
            grab: 0.,
            scroll: None,
            animations: win::animations_enabled(),
            wheel: 0.,
            motion: None,
            clock: None,
            navigation_at: Instant::now(),
            presented: None,
            next_upload: None,
            diagnostics: win::Diagnostics::new(),
        };
        if !paths.is_empty() {
            app.read(Open {
                paths,
                focus,
                after: None,
                within: None,
            });
        }
        app
    }

    pub fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }
    fn timer(&self, id: usize, ms: u32) {
        unsafe {
            SetTimer(Some(self.hwnd), id, ms, None);
        }
    }
    fn cancel_timer(&self, id: usize) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), id);
        }
    }
    fn defer_background(&self) {
        if let Some(job) = &self.study {
            job.defer()
        }
        if let Some(job) = &self.indexer {
            job.defer()
        }
    }
    fn changed(&mut self) {
        self.defer_background();
        self.m.recent.open = false;
        self.inspecting = false;
        self.navigation_at = Instant::now();
        self.presented = None;
        self.next_upload = None;
        self.stop_scroll();
        self.m.tip_visible = false;
        self.timer(REFINE, 100);
        self.mark_dirty();
        self.invalidate();
    }
    fn notify(&mut self, s: impl Into<String>) {
        self.m.notify(s);
        self.timer(NOTICE, 2400);
        self.invalidate();
    }
    fn mark_dirty(&mut self) {
        if self.save_enabled && !self.m.loading {
            self.dirty = true;
            self.timer(SAVE, 430);
        }
    }
    fn flush(&mut self) {
        self.cancel_timer(SAVE);
        if self.dirty && self.save_enabled {
            self.worker.send(Job::Save(self.m.snapshot()));
            self.dirty = false;
        }
    }
    pub fn open(&mut self, mut paths: Vec<PathBuf>, append: bool) {
        if paths.is_empty()
            || self.m.busy.is_some()
            || self.m.loading
            || matches!(
                self.m.modal,
                Modal::Delete { .. }
                    | Modal::Duplicates
                    | Modal::Export { .. }
                    | Modal::Sidecars
                    | Modal::ReadStars
                    | Modal::SaveStars
            )
        {
            return;
        }
        if append && !self.m.catalog.folders.is_empty() {
            let mut old = self.m.catalog.paths();
            old.append(&mut paths);
            self.reload_paths(old);
        } else {
            self.read(Open {
                paths,
                focus: None,
                after: None,
                within: None,
            });
        }
    }
    fn read(&mut self, request: Open) {
        self.stop_scroll();
        self.stop_motion();
        self.flush();
        self.m.loading = true;
        self.m.modal = Modal::None;
        self.m.pressed = Action::None;
        self.m.hover = Action::None;
        self.m.tip_visible = false;
        self.worker.send(Job::Read(request));
        self.invalidate();
    }
    fn reload_paths(&mut self, paths: Vec<PathBuf>) {
        if self.m.loading || paths.is_empty() {
            return;
        }
        let focus = self.m.current().map(|p| p.primary.path.clone());
        let after = Some((self.m.review.filter, self.m.review.pos, self.m.jpg));
        self.read(Open {
            paths,
            focus,
            after,
            within: self
                .m
                .review
                .folder()
                .and_then(|i| self.m.catalog.folders.get(i))
                .map(|f| f.path.clone()),
        });
    }
    fn refresh(&mut self) {
        self.reload_paths(self.m.catalog.paths());
    }
    pub fn set_theme(&mut self, theme: Theme) {
        self.m.prefs.theme = theme;
        self.m.light = win::update_theme(self.hwnd, theme);
        self.mark_dirty();
        self.invalidate();
    }
    pub fn settings_changed(&mut self) {
        self.animations = win::animations_enabled();
        if !self.animations {
            self.stop_scroll();
        }
        if self.m.prefs.theme == Theme::System && self.m.light != win::system_light() {
            self.m.light = win::update_theme(self.hwnd, Theme::System);
            self.invalidate();
        }
    }
    pub fn on_io(&mut self) -> Effect {
        while let Some(ev) = self.worker.event() {
            match ev {
                Event::Album(result) => {
                    self.m.loading = false;
                    match result {
                        Ok(album) => {
                            self.stop_study();
                            self.duplicates = None;
                            self.cancel_timer(DUPLICATES);
                            self.grid_click = None;
                            self.indexer = None;
                            self.save_enabled = album.save_enabled;
                            if album.direct_photo {
                                self.m.grid = false;
                            }
                            self.m
                                .replace(album.catalog, album.review, album.jpg, album.refresh);
                            if let Some(canvas) = &mut self.canvas {
                                canvas.textures_clear();
                            }
                            self.hits.clear();
                            if self.m.prefs.order != Default::default() {
                                self.set_order(self.m.prefs.order);
                            }
                            self.changed();
                            win::title(self.hwnd, &self.m.catalog.folder_name());
                            if let Some(s) = album.warning {
                                self.notify(s);
                            }
                        }
                        Err(e) => self.notify(e),
                    }
                }
                Event::SaveFailed(e) => {
                    self.dirty = true;
                    self.notify(e);
                }
                Event::Recycled(s) => {
                    self.m.busy = None;
                    self.cancel_timer(PROGRESS);
                    self.refresh();
                    self.notify(s);
                }
                Event::CacheUsage(size) => {
                    self.m.cache_bytes = size;
                    self.m.cache_pending = false;
                    if self.m.modal == Modal::Settings {
                        self.invalidate();
                    }
                }
                Event::Cleared(s) => {
                    self.m.cache_bytes = None;
                    self.notify(s);
                }
                Event::Exported(s) => {
                    self.m.busy = None;
                    self.cancel_timer(PROGRESS);
                    self.notify(s);
                }
            }
        }
        if self.closing && self.m.busy.is_none() {
            Effect::Quit
        } else {
            Effect::None
        }
    }

    // Recheck after a decoder notification if the next bitmap was not
    // ready at EndDraw. Do not block a queued input or a visible repaint.
    fn preload_when_idle(&mut self) {
        let Some(k) = self.next_upload else { return };
        if self.m.grid || self.m.refined || self.m.raw.is_some() {
            self.next_upload = None;
            return;
        }
        if unsafe { GetQueueStatus(QS_INPUT | QS_POSTMESSAGE | QS_PAINT) } >> 16 == 0
            && let Some(frame) = self.m.loader.get(k)
            && let Some(canvas) = self.canvas.as_mut()
        {
            canvas.preload(k, frame);
            self.next_upload = None;
        }
    }

    // Do not move a tile between a click and the second click or while
    // its selection, drag, context menu or scroll is still in progress.
    fn grid_in_use(&self) -> bool {
        self.m.pressed != Action::None
            || self.grid_click.is_some_and(|t| {
                t.elapsed().as_millis() < u128::from(unsafe { GetDoubleClickTime() })
            })
            || self.m.marquee.is_some()
            || self.scroll.is_some()
            || self.m.modal != Modal::None
    }
    pub fn ready(&mut self) {
        let keys = self.m.loader.receive();
        if self.m.modal == Modal::Duplicates && self.m.duplicates.ready {
            if !keys.is_empty() {
                self.invalidate();
            }
            return;
        }
        if keys.is_empty() {
            self.preload_when_idle();
            return;
        }
        self.m.finish_eye_zoom();
        let measured = self.m.learn_dimensions(&keys);
        if self.m.grid && self.m.grid_pending() {
            if !self.grid_in_use() && self.m.visible_grid_loaded() {
                self.cancel_timer(REFLOW);
                if self.m.settle_grid() {
                    self.invalidate();
                }
            } else if measured {
                self.timer(REFLOW, 60);
            }
        }
        let l = self.m.layout();
        let visible = if self.m.grid {
            self.m.grid_layout().range(self.m.review.len())
        } else if l.strip.h > 0. {
            l.strip_range(self.m.strip_offset, self.m.review.len())
        } else {
            0..0
        };
        let current = self.m.review.id();
        if let Some(level) = self.m.raw
            && let Some(k) = self.m.active_key()
            && self.m.loader.failed(k.at(level)).is_some()
        {
            self.m.raw = None;
            self.m.request(true);
            self.notify("RAW 解码不可用，已返回相机预览");
        }
        let reference = self.m.reference().map(|p| p.id);
        let ids = &self.m.review.visible[visible];
        if keys.iter().any(|k| {
            Some(k.id) == current || Some(k.id) == reference || k.is_thumb() && ids.contains(&k.id)
        }) {
            self.invalidate();
        } else {
            self.preload_when_idle();
        }
    }

    pub fn resize(&mut self, w: u32, h: u32, dpi: f32, maximized: bool) {
        if w == 0 || h == 0 {
            return;
        }
        if !self.m.full && maximized != self.m.prefs.maximized {
            self.m.prefs.maximized = maximized;
            self.mark_dirty();
        }
        if (w, h) == self.pixel_size && (self.m.dpi - dpi).abs() < 0.001 {
            return;
        }
        self.stop_scroll();
        self.pixel_size = (w, h);
        self.m.resize(w as f32 / dpi, h as f32 / dpi, dpi);
        if let Some(c) = &mut self.canvas
            && c.resize(w, h, dpi).is_err()
        {
            self.canvas = None;
        }
        self.timer(REFINE, 130);
        self.invalidate();
    }

    fn prepare_device(&mut self) {
        if self.gpu_pending.is_some() || self.gpu_failures >= 2 {
            return;
        }
        let window = self.hwnd.0 as usize;
        let (w, h) = self.pixel_size;
        let dpi = self.m.dpi;
        let (tx, rx) = std::sync::mpsc::channel();
        // Device creation may synchronously send window messages. Never join
        // this thread or block the window procedure waiting for it.
        if std::thread::Builder::new()
            .name("display".into())
            .spawn(move || {
                let apartment = Apartment::new(windows::Win32::System::Com::COINIT_MULTITHREADED);
                let target = apartment
                    .as_ref()
                    .ok()
                    .and_then(|_| HardwareTarget::prepare(HWND(window as *mut _), w, h, dpi).ok());
                if tx.send(target).is_ok() {
                    win::wake(window, win::WM_DEVICE_READY);
                }
            })
            .is_ok()
        {
            self.gpu_pending = Some(rx);
            self.m.warming_display = true;
            self.timer(DISPLAY_TIMEOUT, 750);
        }
    }

    pub fn device_ready(&mut self) {
        let Some(rx) = self.gpu_pending.as_ref() else {
            return;
        };
        let prepared = match rx.try_recv() {
            Ok(result) => result,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => None,
        };
        self.gpu_pending = None;
        self.cancel_timer(DISPLAY_TIMEOUT);
        self.m.warming_display = false;
        let (w, h) = self.pixel_size;
        if let Some(canvas) = prepared.and_then(|t| t.attach(w, h, self.m.dpi).ok()) {
            self.canvas = Some(canvas);
        } else {
            self.gpu_failures += 1;
        }
        self.invalidate();
    }

    pub fn paint(&mut self) -> windows::core::Result<()> {
        let (w, h) = self.pixel_size;
        if w == 0 || h == 0 {
            return Ok(());
        }
        // On a local album, allow the index event to reach the UI before
        // painting the empty/loading state. Network folders still get feedback.
        if self.canvas.is_none() && self.m.loading && win::uptime().as_millis() < 50 {
            self.timer(INITIAL_PAINT, 50);
            return Ok(());
        }
        if self.canvas.is_none() {
            self.cancel_timer(INITIAL_PAINT);
        }
        let started = Instant::now();
        // A timeout or a failed GPU startup must leave a full-quality software
        // surface. Pixel inspection and explicit RAW requests also bypass it.
        let inspecting = self.m.zoom.active()
            || self.m.raw.is_some()
            || (self.m.comparing() && self.m.pane_zoom(true).active());
        if (!self.m.warming_display || inspecting)
            && let Some(c) = self.canvas.as_mut()
            && c.dpi < self.m.dpi
            && c.resize(w, h, self.m.dpi).is_err()
        {
            self.canvas = None;
        }
        for retry in [false, true] {
            if self.canvas.is_none() {
                self.prepare_device();
                // During the short driver startup on a high-DPI screen, use
                // one physical backing pixel per logical pixel. Input and
                // layout stay in DIPs; never downgrade the fallback renderer.
                let half = self.m.warming_display
                    && !inspecting
                    && self.m.dpi >= 2.0
                    && w as u64 * h as u64 > 4_000_000;
                self.canvas = Some(if half {
                    Canvas::software(self.hwnd, w.div_ceil(2), h.div_ceil(2), self.m.dpi * 0.5)?
                } else {
                    Canvas::software(self.hwnd, w, h, self.m.dpi)?
                });
                // Decode completions may have arrived during Direct2D startup.
                self.ready();
            }
            let canvas = self.canvas.as_mut().unwrap();
            let initialized = started.elapsed();
            match ui::draw_into(canvas, &self.m, &mut self.hits) {
                Ok(()) => {
                    if self.m.scanning
                        && let Some((key, _)) = self.m.image()
                        && key.level >= Level::Fast
                    {
                        self.m.recent.submitted(key.id);
                    }
                    if let Some(diag) = self.diagnostics.as_mut() {
                        let drawn = started.elapsed();
                        let elapsed = self.navigation_at.elapsed();
                        let image = self.m.image();
                        diag.state(&self.m, self.scroll.is_some());
                        if let Some(t) = canvas.times.as_ref() {
                            diag.phases(
                                image.map(|(k, _)| k),
                                initialized,
                                drawn,
                                started.elapsed().saturating_sub(drawn),
                                t,
                            );
                        }
                        if let Some((key, frame)) = image
                            && key.level >= Level::Fast
                            && !self.m.grid
                            && self.presented != Some(key)
                        {
                            self.presented = Some(key);
                            diag.present(
                                key,
                                frame.source,
                                drawn,
                                elapsed,
                                self.m.loader.memory_bytes(),
                                canvas.texture_bytes(),
                            );
                        }
                    }
                    // Do one upload only after submitting the foreground image.
                    // If the next key has already arrived, it takes precedence.
                    if !self.m.grid
                        && self.m.raw.is_none()
                        && !self.m.refined
                        && self.gpu_pending.is_none()
                        && self.gpu_failures == 0
                        && started.elapsed().as_millis() < 9
                        && let Some(pos) = self
                            .m
                            .review
                            .pos
                            .checked_add_signed(self.m.direction)
                            .and_then(|i| self.m.destination(i))
                        && let Some(&id) = self.m.review.visible.get(pos)
                    {
                        self.next_upload = Some(self.m.key(id, Level::Fast));
                        self.preload_when_idle();
                    }
                    return Ok(());
                }
                Err(e) => {
                    self.canvas = None;
                    self.gpu_failures = self.gpu_failures.saturating_add(1);
                    if retry {
                        return Err(e);
                    }
                }
            }
        }
        Ok(())
    }

    fn go(&mut self, by: isize) {
        if self.m.grid {
            self.grid_move(
                self.m.review.pos.saturating_add_signed(by),
                input::down(VK_SHIFT),
            );
        } else if self.m.step(by) {
            self.changed();
        }
    }
    fn set_pos(&mut self, pos: usize) {
        if self.m.goto(pos) {
            self.changed();
        }
    }
    fn set_order(&mut self, order: xuan::order::Order) {
        self.m.prefs.order = order;
        if order.by == xuan::order::Sort::Taken && self.m.shots.len() != self.m.catalog.photos.len()
        {
            self.start_index();
            return;
        }
        self.indexer = None;
        self.m.apply_order();
        self.changed();
    }
    fn poll_index(&mut self) {
        let Some(task) = &self.indexer else { return };
        if self.m.pressed != Action::None
            || !matches!(
                self.m.modal,
                Modal::None | Modal::Parameters | Modal::Sort | Modal::Arrange
            )
            || self.m.busy.is_some()
            || self.motion.is_some()
            || self.m.loading
            || self.scroll.is_some()
            || (self.m.modal != Modal::Parameters && self.navigation_at.elapsed().as_millis() < 200)
        {
            self.timer(INDEX, 130);
            return;
        }
        match task.poll() {
            Ok(info) => {
                self.indexer = None;
                self.m.shots = info;
                if self.m.prefs.order.by == xuan::order::Sort::Taken {
                    self.m.apply_order();
                    self.changed();
                    self.notify("已按拍摄时间排序 · 无时间的照片排在最后");
                }
                if self.m.modal == Modal::Parameters {
                    self.load_parameters();
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                if self.m.modal == Modal::Parameters {
                    self.invalidate();
                }
                self.timer(
                    INDEX,
                    if task.elapsed().as_millis() < 90 {
                        15
                    } else {
                        150
                    },
                );
            }
            Err(_) => {
                self.indexer = None;
                if self.m.modal == Modal::Parameters {
                    self.m.modal = Modal::None;
                }
                self.notify("拍摄信息读取失败");
            }
        }
    }
    fn mark(&mut self, mark: Mark, advance: bool) {
        if self.m.grid && !self.m.review.selection.is_empty() {
            let selected = self.m.review.selection.len();
            if self.m.review.mark_selection(mark) {
                if self.m.review.filter != Filter::All {
                    self.m.changed();
                    self.changed();
                } else {
                    self.mark_dirty();
                    if selected == 1 && advance {
                        self.grid_move(self.m.review.pos.saturating_add(1), false);
                    }
                }
                self.invalidate();
            }
            return;
        }
        let before = self.m.review.id();
        if self.m.mark(mark, advance) {
            if before != self.m.review.id() {
                self.changed();
            } else {
                self.mark_dirty();
            }
            self.invalidate();
        }
    }
    fn toggle_full(&mut self) -> Effect {
        if !self.m.full && (self.m.grid || self.m.review.is_empty()) {
            return Effect::None;
        }
        self.m.full = !self.m.full;
        self.m.full_controls = true;
        self.m.fit_both();
        self.m.reveal();
        self.m.request(false);
        self.changed();
        self.timer(FULL_HIDE, 1600);
        Effect::Full(self.m.full)
    }

    fn inspect_sidecars(&mut self, scope: XmpScope) {
        let ids = self.m.xmp_ids(scope);
        if ids.is_empty() {
            self.notify("当前没有可同步的照片");
            return;
        }
        let snapshot = self.m.snapshot();
        match xuan::task::Task::spawn("xmp-read", move |gate| {
            xuan::xmp::Plan::inspect(snapshot, ids, gate)
        }) {
            Ok(t) => {
                self.xmp = Some(t);
                self.m.sidecars = None;
                self.m.xmp_scope = scope;
                self.m.modal = Modal::Sidecars;
                self.timer(SIDECARS, 80);
            }
            Err(_) => self.notify("无法启动 XMP 读取任务"),
        }
    }
    fn poll_sidecars(&mut self) {
        use std::sync::mpsc::TryRecvError;
        let Some(job) = &self.xmp else { return };
        match job.poll() {
            Ok(plan) => {
                self.xmp = None;
                if self.m.modal == Modal::Sidecars {
                    self.m.sidecars = Some(plan);
                    self.invalidate()
                }
            }
            Err(TryRecvError::Empty) => self.timer(SIDECARS, 80),
            Err(_) => {
                self.xmp = None;
                self.m.modal = Modal::None;
                self.notify("无法读取 XMP 旁车文件");
            }
        }
    }
    fn apply_sidecars(&mut self, write: bool) {
        let Some(plan) = self.m.sidecars.take() else {
            return;
        };
        self.m.modal = Modal::None;
        self.m.hover = Action::None;
        if write && plan.writes() > 0 {
            self.flush();
            let progress = Progress::default();
            self.m.busy = Some(Operation {
                label: "正在写入 XMP",
                total: plan.writes(),
                progress: progress.clone(),
            });
            self.worker.send(Job::Sidecars(plan, progress));
            self.timer(PROGRESS, 85);
        } else if !write {
            let n = self.m.review.edit(plan.changes);
            self.m.decisions_changed();
            self.changed();
            self.notify(format!("已导入 {n} 张照片的记录 · Ctrl + Z 撤销"));
        }
        self.invalidate();
    }

    fn start_operation(&mut self, dest: Option<PathBuf>) {
        let files = self.m.modal_files();
        if files.is_empty() {
            return;
        }
        let progress = Progress::default();
        self.flush();
        self.m.busy = Some(Operation {
            label: if dest.is_none() {
                "正在移入回收站"
            } else {
                "正在复制照片"
            },
            total: files.len(),
            progress: progress.clone(),
        });
        if let Some(folder) = dest {
            self.worker.send(Job::Export(files, folder, progress));
        } else {
            self.worker.send(Job::Recycle(files, progress));
        }
        self.m.modal = Modal::None;
        self.m.hover = Action::None;
        self.timer(PROGRESS, 85);
        self.invalidate();
    }

    pub fn export_to(&mut self, path: PathBuf) {
        if matches!(self.m.modal, Modal::Export { .. }) {
            self.start_operation(Some(path));
        }
    }

    pub fn close(&mut self) -> Effect {
        if let Some(op) = &self.m.busy {
            op.progress.cancel();
            self.closing = true;
            return Effect::None;
        }
        self.flush();
        Effect::Quit
    }

    fn activate(&mut self, a: Action, shift: bool) -> Effect {
        self.stop_scroll();
        self.m.menu_focus = None;
        if self.m.recent.open {
            self.m.recent.open = false;
            self.invalidate();
            if let Action::Recall(id) = a {
                if let Some(pos) = self.m.review.position(id) {
                    self.set_pos(pos);
                }
                return Effect::None;
            }
        }
        if !(matches!(
            a,
            Action::Scan | Action::Speed | Action::PaceMenu | Action::SetPace(_)
        ) || self.m.modal == Modal::PaceMenu && a == Action::Cancel)
        {
            self.stop_motion();
        }
        let center = self.m.layout().stage.center();
        self.m.tip_visible = false;
        self.cancel_timer(HINT);
        if let Some(op) = &self.m.busy {
            if a == Action::StopOperation {
                op.progress.cancel();
            }
            return Effect::None;
        }
        if self.m.modal.popover() {
            let previous = self.m.modal;
            let keep_open = matches!(
                (previous, a),
                (Modal::Settings, Action::ToggleAdvance | Action::ToggleCache)
                    | (
                        Modal::Arrange,
                        Action::Filter(_)
                            | Action::MinRating(_)
                            | Action::ResetFilters
                            | Action::ClearResult
                            | Action::Sort
                    )
                    | (Modal::Sort, Action::SetOrder(_))
                    | (
                        Modal::Assist,
                        Action::StudyEyes
                            | Action::Study
                            | Action::PauseStudy
                            | Action::StopStudy
                            | Action::ClearStudy
                    )
            );
            if !keep_open {
                self.m.modal = Modal::None;
            }
            self.m.hover = Action::None;
            self.invalidate();
            if matches!(
                (previous, a),
                (_, Action::Cancel)
                    | (Modal::Settings, Action::Settings)
                    | (Modal::PaceMenu, Action::PaceMenu)
                    | (Modal::PhotoMenu, Action::PhotoMenu)
                    | (Modal::Sources, Action::Sources)
                    | (Modal::Appearance, Action::Appearance)
                    | (Modal::Organize, Action::Organize)
                    | (Modal::Assist, Action::Assist)
                    | (Modal::Arrange, Action::Arrange)
                    | (Modal::Sort, Action::Sort)
                    | (Modal::Folders(_), Action::Folders)
            ) {
                return Effect::None;
            }
        } else if self.m.modal == Modal::Duplicates {
            return self.duplicate_action(a);
        } else if self.m.modal == Modal::Parameters {
            return self.edit_parameters(a);
        } else if self.m.modal != Modal::None {
            match a {
                Action::Cancel => {
                    self.xmp = None;
                    self.m.sidecars = None;
                    self.m.modal = Modal::None;
                }
                Action::ReadStars
                    if self.m.modal == Modal::Sidecars
                        && self
                            .m
                            .sidecars
                            .as_ref()
                            .is_some_and(|p| !p.changes.is_empty()) =>
                {
                    self.m.modal = Modal::ReadStars
                }
                Action::SaveStars
                    if self.m.modal == Modal::Sidecars
                        && self.m.sidecars.as_ref().is_some_and(|p| p.writes() > 0) =>
                {
                    self.m.modal = Modal::SaveStars
                }
                Action::Confirm => match self.m.modal {
                    Modal::ClearCache => {
                        self.m.modal = Modal::None;
                        if let Some(cache) = self.m.loader.thumbnails() {
                            self.worker.send(Job::ClearCache(cache.clone()));
                        }
                    }
                    Modal::ReadStars => self.apply_sidecars(false),
                    Modal::SaveStars => self.apply_sidecars(true),
                    Modal::Delete { .. } => self.start_operation(None),
                    Modal::Export { .. } if !self.m.modal_files().is_empty() => {
                        return Effect::Export;
                    }
                    _ => {}
                },
                Action::Choose(choice) => match &mut self.m.modal {
                    Modal::Delete { scope, .. } | Modal::Export { scope, .. } => *scope = choice,
                    _ => {}
                },
                _ => {}
            }
            self.invalidate();
            return Effect::None;
        }
        if self.m.loading && !matches!(a, Action::Quit | Action::Minimize | Action::Maximize) {
            return Effect::None;
        }
        match a {
            Action::Duplicates(xuan::model::duplicates::Command::Open) => {
                if !self.m.catalog.photos.is_empty() {
                    self.m.duplicates.enter(&self.m.catalog, &self.m.review);
                    self.m.modal = Modal::Duplicates;
                    self.m.request(false);
                    self.hits.clear();
                }
            }
            Action::Quit => return self.close(),
            Action::Minimize => return Effect::Minimize,
            Action::Maximize => return Effect::Maximize,
            Action::Open | Action::Add => {
                let start = self
                    .m
                    .current()
                    .and_then(|p| p.primary.path.parent())
                    .map(|p| p.to_owned())
                    .or_else(|| self.m.prefs.folders.first().cloned())
                    .unwrap_or_default();
                return Effect::Open(start, a == Action::Add);
            }
            Action::Folders => {
                let first = self
                    .m
                    .review
                    .id()
                    .and_then(|id| self.m.catalog.folder_index(id))
                    .unwrap_or(0);
                self.m.modal =
                    Modal::Folders(first.min(self.m.catalog.folders.len().saturating_sub(5)));
            }
            Action::RemoveFolder(i) => {
                let mut paths = self.m.catalog.paths();
                if paths.len() > 1 && i < paths.len() {
                    paths.remove(i);
                    self.reload_paths(paths);
                }
            }
            Action::Folder(folder) => {
                let scope = folder
                    .and_then(|i| self.m.catalog.folders.get(i).map(|f| (i, f.range.clone())));
                if folder.is_none() || scope.is_some() {
                    self.m.review.set_folder(scope);
                    self.m.grid_offset = 0.;
                    self.m.changed();
                    self.changed();
                }
            }
            Action::Catalog => {
                self.m.toggle_sidebar();
                self.mark_dirty();
            }
            Action::Jump(i) => {
                if let Some(folder) = self.m.catalog.folders.get(i) {
                    if folder.range.is_empty() {
                        self.notify("此文件夹没有可显示的照片");
                    } else {
                        let dest = folder.range.start;
                        self.m.review.set_folder(None);
                        if let Some(pos) = self.m.review.position(dest) {
                            self.m.review.goto(pos);
                        }
                        self.m.changed();
                        self.changed();
                    }
                }
            }
            Action::MinRating(n) => {
                self.m.review.set_min_rating(n);
                self.m.changed();
                self.changed();
                if n > 0 && self.m.modal != Modal::Arrange {
                    self.notify(format!("{} 星及以上 · {} 张", n, self.m.review.len()));
                }
            }
            Action::Rate(n) => {
                let batch = self.m.grid && !self.m.review.selection.is_empty();
                let advance = (self.m.prefs.auto_advance || shift) && !batch && n > 0;
                let before = self.m.review.id();
                let filtered = self.m.review.filter != Filter::All || self.m.review.min_rating > 0;
                if self.m.review.rate(n, batch) {
                    if self.m.prefs.order.by == xuan::order::Sort::Rating {
                        self.m.apply_order();
                        self.changed();
                    } else if filtered {
                        self.m.changed();
                        self.changed();
                    } else {
                        self.mark_dirty();
                    }
                    if advance
                        && self.m.review.id() == before
                        && self.m.prefs.order.by != xuan::order::Sort::Rating
                    {
                        self.go(1);
                    }
                    self.invalidate();
                }
            }
            Action::SetOrder(o) => self.set_order(o),
            Action::Sort => {
                if self.m.modal != Modal::Arrange {
                    self.m.menu_pos = self
                        .hits
                        .regions()
                        .iter()
                        .find(|h| h.action == a)
                        .map_or(self.m.pointer, |h| h.rect.center());
                }
                self.m.modal = Modal::Sort;
            }
            Action::ClearResult => {
                self.m.review.clear_result();
                self.m.changed();
                self.changed();
            }
            Action::ResetFilters => {
                self.m
                    .review
                    .set_view(xuan::analysis::View::All, vec![], None);
                self.set_order(Default::default());
            }
            Action::Appearance
            | Action::Settings
            | Action::Organize
            | Action::Arrange
            | Action::PaceMenu
            | Action::Sources
            | Action::PhotoMenu => {
                self.m.menu_pos = self
                    .hits
                    .regions()
                    .iter()
                    .find(|h| h.action == a)
                    .map_or(self.m.pointer, |h| h.rect.center());
                self.m.modal = match a {
                    Action::Settings => {
                        if !self.m.cache_pending
                            && let Some(cache) = self.m.loader.thumbnails()
                        {
                            self.m.cache_bytes = None;
                            self.m.cache_pending = true;
                            self.worker.send(Job::CacheUsage(cache.clone()));
                        }
                        Modal::Settings
                    }
                    Action::Arrange => Modal::Arrange,
                    Action::Organize => Modal::Organize,
                    Action::PaceMenu => Modal::PaceMenu,
                    Action::Sources => Modal::Sources,
                    Action::PhotoMenu => Modal::PhotoMenu,
                    _ => Modal::Appearance,
                };
            }
            Action::SetTheme(theme) => self.set_theme(theme),
            Action::ToggleCache => {
                let on = !self.m.prefs.cache_grid;
                self.m.prefs.cache_grid = on;
                if let Some(cache) = self.m.loader.thumbnails() {
                    cache.enable(on);
                }
                self.mark_dirty();
            }
            Action::ClearCache => self.m.modal = Modal::ClearCache,
            Action::OpenPhoto | Action::ShowGrid => {
                let grid = a == Action::ShowGrid;
                if self.m.grid != grid {
                    self.m.set_grid(grid);
                    self.changed();
                } else if !grid && self.m.comparing() {
                    self.m.end_compare();
                    self.changed();
                }
            }
            Action::Compare if !self.m.comparing() => {
                if (self.m.review.selection.len() != 2 && self.m.compare_group())
                    || self.m.begin_compare()
                {
                    self.changed();
                } else {
                    self.notify("当前列表至少需要两张照片才能对照");
                }
            }
            Action::Pin | Action::Swap if self.m.comparing() => {
                if a == Action::Pin {
                    self.m.pin_current()
                } else {
                    self.m.swap_pair()
                }
                self.changed();
            }
            Action::Link if self.m.comparing() => {
                self.m.toggle_link();
                self.notify(if self.m.pair.linked {
                    "已同步两边的缩放与平移"
                } else {
                    "可分别缩放和平移"
                });
            }
            Action::Deselect | Action::GridBackground => self.m.review.selection.clear(),
            Action::SelectAll => {
                if self.m.grid {
                    self.m.review.select_all();
                }
            }
            Action::Reveal => {
                let selection = &self.m.review.selection;
                let photo = if self.m.grid && selection.len() == 1 {
                    selection
                        .ids
                        .first()
                        .and_then(|&id| self.m.catalog.photos.get(id))
                        .map(AsRef::as_ref)
                } else {
                    self.m.current()
                };
                if let Some(p) = photo {
                    return Effect::Reveal(p.source(self.m.jpg).path.clone());
                }
            }
            Action::ToggleFull => return self.toggle_full(),
            Action::ToggleGrid => {
                if self.m.full {
                    return self.toggle_full();
                }
                self.m.set_grid(!self.m.grid);
                self.changed();
            }
            Action::ToggleInfo => {
                let old = self.m.fitted();
                let reference =
                    (self.m.comparing() && !self.m.pair.linked).then(|| self.m.reference_fit());
                if self.m.grid {
                    self.m.set_grid(false);
                    self.m.info = true;
                } else {
                    self.m.info = !self.m.info;
                }
                self.m.zoom.reframe(
                    old,
                    self.m.dpi,
                    self.m.layout().stage,
                    self.m.fitted(),
                    self.m.dpi,
                );
                if let Some(previous) = reference {
                    self.m.pair.zoom.reframe(
                        previous,
                        self.m.dpi,
                        self.m.layout().reference,
                        self.m.reference_fit(),
                        self.m.dpi,
                    );
                }
                self.m.request(true);
            }
            Action::ToggleStrip => {
                let old = self.m.fitted();
                let reference =
                    (self.m.comparing() && !self.m.pair.linked).then(|| self.m.reference_fit());
                self.m.prefs.filmstrip = !self.m.prefs.filmstrip;
                self.m.zoom.reframe(
                    old,
                    self.m.dpi,
                    self.m.layout().stage,
                    self.m.fitted(),
                    self.m.dpi,
                );
                if let Some(previous) = reference {
                    self.m.pair.zoom.reframe(
                        previous,
                        self.m.dpi,
                        self.m.layout().reference,
                        self.m.reference_fit(),
                        self.m.dpi,
                    );
                }
                self.m.reveal();
                self.m.request(true);
                self.mark_dirty();
            }
            Action::ToggleAdvance => {
                self.m.prefs.auto_advance = !self.m.prefs.auto_advance;
                if self.m.modal != Modal::Settings {
                    self.notify(if self.m.prefs.auto_advance {
                        "标记后自动前进 · 已开启"
                    } else {
                        "标记后自动前进 · 已关闭"
                    });
                }
                self.mark_dirty();
            }
            Action::Parameters => return self.open_parameters(),
            Action::ChooseMember(left) => self.choose_member(left),
            Action::EyeZoom => {
                if self.m.focus_eyes() {
                    self.changed()
                } else {
                    self.notify("未定位到可查看的双眼 · B 辅助选片")
                }
            }
            Action::StudyEyes if self.m.modal == Modal::Assist && self.study.is_none() => {
                self.m.assist.basic_only = !self.m.assist.basic_only;
            }
            Action::Study if self.m.modal == Modal::Assist => self.sweep(),
            Action::PauseStudy if self.m.modal == Modal::Assist => self.pause_study(),
            Action::StopStudy if self.m.modal == Modal::Assist => self.stop_study(),
            Action::ClearStudy if self.m.modal == Modal::Assist => self.clear_study(),
            Action::Assist => {
                if self.m.catalog.photos.is_empty() {
                    self.notify("请先打开照片文件夹");
                } else {
                    let effect = if self.m.full {
                        self.toggle_full()
                    } else {
                        Effect::None
                    };
                    self.m.assist.summarize(self.m.review.bounds());
                    self.m.modal = Modal::Assist;
                    self.invalidate();
                    return effect;
                }
            }
            Action::View(v) => self.apply_view(v),
            Action::BackView => self.apply_view(self.m.review.view().parent()),
            Action::Sidecars(scope) => self.inspect_sidecars(scope),
            Action::Help => self.m.modal = Modal::Help,
            Action::Scan => self.toggle_scan(),
            Action::Speed => self.set_speed(self.m.prefs.pace.next()),
            Action::SetPace(pace) => self.set_speed(pace),
            Action::Next => self.go(1),
            Action::Prev => self.go(-1),
            Action::Thumb(pos) => self.set_pos(pos),
            Action::Tile(pos) | Action::TileCheck(pos) => {
                self.select_tile(
                    pos,
                    matches!(a, Action::TileCheck(_))
                        || self.drag_additive
                        || input::down(VK_CONTROL),
                    shift || self.drag_shift,
                );
            }
            Action::TilePick(pos) if self.m.grid && pos < self.m.review.len() => {
                // A corner star edits just that tile. Keep the temporary
                // batch intact unless filtering removes items from the grid.
                self.m.review.goto(pos);
                self.m.mark(Mark::Pick, false);
                if self.m.review.filter == Filter::All {
                    self.mark_dirty();
                } else {
                    self.changed();
                }
            }
            Action::Filter(f) => {
                if self.m.modal == Modal::Arrange && f == Filter::All {
                    self.m.review.set_filter(f);
                    self.m.changed();
                } else {
                    self.m.filter(f);
                }
                self.changed();
            }
            Action::Mark(mark) => self.mark(mark, shift || self.m.prefs.auto_advance),
            Action::ZoomIn => self.m.zoom_at(self.m.zoom.ratio * 1.25, center),
            Action::ZoomOut => self.m.zoom_at(self.m.zoom.ratio / 1.25, center),
            Action::ToggleZoom => self.m.zoom_toggle(center),
            Action::Fit => {
                self.m.fit_both();
                self.m.request(true);
            }
            Action::GridLarger | Action::GridSmaller => {
                self.m
                    .resize_grid(if a == Action::GridLarger { 32. } else { -32. });
                self.mark_dirty();
            }
            Action::Raw => {
                if self.m.current().is_some_and(|p| p.primary.kind.raw()) {
                    if self.m.grid {
                        self.m.set_grid(false);
                    }
                    self.m.jpg = false;
                    self.navigation_at = Instant::now();
                    self.presented = None;
                    self.m.raw = match (shift, self.m.raw) {
                        (true, Some(Level::SystemRaw)) | (false, Some(_)) => None,
                        (true, _) => Some(Level::SystemRaw),
                        (false, None) => Some(Level::Sensor),
                    };
                    self.m.fit_both();
                    self.m.request(true);
                } else {
                    self.notify("请先选择一张 RAW 照片");
                }
            }
            Action::Source(jpg) => {
                if self
                    .m
                    .current()
                    .is_some_and(|p| p.jpeg.is_some() || !jpg && self.m.raw.is_some())
                {
                    if self.m.grid {
                        self.m.set_grid(false);
                    }
                    self.m.jpg = jpg;
                    self.m.changed();
                    self.changed();
                } else {
                    self.notify("这张照片只有一个文件");
                }
            }
            Action::Delete(target) => {
                if target == Target::Rejects
                    && self.m.review.ids_marked(Mark::Reject).next().is_none()
                {
                    self.notify("当前列表没有待删照片");
                } else if self.m.grid && target == Target::Current {
                    self.notify("先在网格里选择要删除的照片");
                } else if !self.m.target_ids(target).is_empty() {
                    self.m.modal = Modal::Delete {
                        target,
                        scope: Scope::All,
                    };
                }
            }
            Action::Export(target) => {
                if !self.m.target_ids(target).is_empty() {
                    self.m.modal = Modal::Export {
                        target,
                        scope: Scope::All,
                    };
                } else {
                    self.notify("请在网格中选择照片，或按 P 标为保留");
                }
            }
            _ => return Effect::None,
        }
        self.invalidate();
        Effect::None
    }

    pub fn on_timer(&mut self, id: usize) {
        if !matches!(id, PROGRESS | SCROLL | MARQUEE) {
            self.cancel_timer(id);
        }
        match id {
            MOTION if self.clock.is_none() => self.motion_tick(),
            INDEX => self.poll_index(),
            SIDECARS => self.poll_sidecars(),
            STUDY => self.poll_study(),
            DUPLICATES => self.poll_duplicates(),
            RECENT if self.m.recent.open => {
                if matches!(self.m.hover, Action::Recall(_) | Action::DismissRecent)
                    || self.m.pressed != Action::None
                {
                    self.timer(RECENT, 1250);
                } else {
                    self.m.recent.open = false;
                    self.invalidate();
                }
            }
            REFLOW => {
                if self.m.grid {
                    if self.grid_in_use() {
                        self.timer(REFLOW, 90);
                    } else if self.m.settle_grid() {
                        self.invalidate();
                    }
                }
            }
            INITIAL_PAINT => self.invalidate(),
            DISPLAY_TIMEOUT => {
                self.m.warming_display = false;
                self.invalidate();
            }
            REFINE => {
                if !self.m.grid && !self.m.loading && self.motion.is_none() {
                    let redraw = self.m.rapid();
                    self.m.request(true);
                    if redraw {
                        self.invalidate();
                    }
                }
            }
            SAVE => self.flush(),
            NOTICE => {
                self.m.toast = None;
                self.invalidate();
            }
            HINT => {
                if !self.m.hover.tip(&self.m).is_empty() && self.m.pressed == Action::None {
                    self.m.tip_visible = true;
                    self.invalidate();
                }
            }
            FULL_HIDE => {
                if self.m.full && self.m.pressed == Action::None && !self.m.hover.pointer() {
                    self.m.full_controls = false;
                    self.invalidate();
                }
            }
            PROGRESS => self.invalidate(),
            SCROLL => self.scroll_tick(),
            MARQUEE => self.marquee_tick(),
            _ => {}
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.flush();
    }
}
