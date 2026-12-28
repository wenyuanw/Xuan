use crate::{
    catalog::{Asset, Catalog, Kind, Photo},
    decode::{Frame, Level},
    files::Progress,
    geometry::*,
    loader::{Key, Loader, Work},
    review::{Filter, Mark, Review},
    store::{Pace, Preferences, Snapshot, Theme},
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

mod assist;
pub use assist::Assistance;
mod compare;
pub mod duplicates;
pub use compare::{Comparison, Pin};

const FIT_LIMIT_PX: f32 = 3150.;

#[derive(Default)]
struct Paging {
    last: Option<Instant>,
    steps: u8,
    lead: Option<Lead>,
}

// Distance from the furthest photo reached in a sustained run. Keep the
// read window anchored while comparing nearby shots and returning to it.
#[derive(Default)]
struct Lead {
    depth: u8,
    backwards: bool,
}

impl Paging {
    fn record(&mut self, now: Instant, adjacent: bool, same_direction: bool) {
        let quick = adjacent
            && self
                .last
                .is_some_and(|at| now.saturating_duration_since(at) < Duration::from_millis(80));
        self.steps = if quick && same_direction {
            self.steps.saturating_add(1)
        } else {
            u8::from(adjacent)
        };
        self.last = Some(now);
        if !quick {
            self.lead = None;
        } else if let Some(lead) = &mut self.lead {
            if !same_direction {
                lead.backwards = !lead.backwards;
            }
            if lead.backwards {
                lead.depth += 1;
                if lead.depth >= 6 {
                    // A longer reversal is a new run in the other direction.
                    *lead = Lead::default();
                }
            } else {
                lead.depth = lead.depth.saturating_sub(1);
            }
        } else if self.sustained() {
            self.lead = Some(Lead::default());
        }
    }
    fn sustained(&self) -> bool {
        self.steps >= 3
    }
    // (Retained history, new lookahead) relative to the latest key.
    fn read_window(&self) -> (isize, isize) {
        let Some(lead) = &self.lead else {
            return (0, 28);
        };
        let shift = isize::from(lead.depth);
        let ahead = 64 + shift;
        let history = 14 - shift;
        if lead.backwards {
            (ahead, history)
        } else {
            (history, ahead)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scope {
    #[default]
    All,
    Raw,
    Jpeg,
}

// The confirmation and the actual operation must agree even when a scope
// excludes some selected photos. Borrow paths while drawing the dialog.
#[derive(Default)]
pub struct FilePlan<'a> {
    pub selected: usize,
    pub available: [usize; 3],
    pub ids: Vec<usize>,
    pub files: Vec<&'a Asset>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Current,
    Selection,
    Picks,
    Rejects,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum XmpScope {
    Current,
    Selection,
    #[default]
    List,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Modal {
    #[default]
    None,
    Help,
    Assist,
    Parameters,
    Sidecars,
    ReadStars,
    SaveStars,
    Folders(usize),
    Appearance,
    Settings,
    ClearCache,
    Sources,
    PhotoMenu,
    PaceMenu,
    Arrange,
    Sort,
    Organize,
    Duplicates,
    Context,
    Delete {
        target: Target,
        scope: Scope,
    },
    Export {
        target: Target,
        scope: Scope,
    },
}

impl Modal {
    pub fn popover(self) -> bool {
        matches!(
            self,
            Self::Appearance
                | Self::Assist
                | Self::Settings
                | Self::Sources
                | Self::PhotoMenu
                | Self::PaceMenu
                | Self::Organize
                | Self::Arrange
                | Self::Sort
                | Self::Folders(_)
                | Self::Context
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Action {
    #[default]
    None,
    Canvas,
    Reference,
    Divider,
    Compare,
    Pin,
    Swap,
    Link,
    Header,
    Open,
    Add,
    Folders,
    Jump(usize),
    Folder(Option<usize>),
    Catalog,
    ScaleGrid,
    RemoveFolder(usize),
    Appearance,
    Settings,
    SetTheme(Theme),
    ToggleCache,
    ClearCache,
    Arrange,
    Sort,
    ResetFilters,
    ClearResult,
    SetOrder(crate::order::Order),
    GridBackground,
    SelectAll,
    Deselect,
    OpenPhoto,
    ShowGrid,
    Organize,
    Duplicates(duplicates::Command),
    ToggleGrid,
    ToggleInfo,
    ToggleStrip,
    ToggleFull,
    Help,
    Assist,
    Parameters,
    Field(usize),
    Value(usize),
    Page(isize),
    ResetQuery,
    Study,
    PauseStudy,
    StudyEyes,
    ClearStudy,
    ChooseMember(bool),
    EyeZoom,
    StopStudy,
    View(crate::analysis::View),
    BackView,
    Sidecars(XmpScope),
    ReadStars,
    SaveStars,
    Reveal,
    Minimize,
    Maximize,
    Quit,
    Filter(Filter),
    Mark(Mark),
    Rate(u8),
    MinRating(u8),
    Next,
    Prev,
    Sources,
    PhotoMenu,
    Source(bool),
    Raw,
    ToggleAdvance,
    Scan,
    Recall(usize),
    DismissRecent,
    Speed,
    PaceMenu,
    SetPace(Pace),
    Delete(Target),
    Export(Target),
    ZoomIn,
    ZoomOut,
    ToggleZoom,
    Fit,
    GridLarger,
    GridSmaller,
    Thumb(usize),
    Tile(usize),
    TilePick(usize),
    TileCheck(usize),
    Scrub,
    GridScroll,
    Choose(Scope),
    Cancel,
    Confirm,
    StopOperation,
}

impl Action {
    pub fn tip(self, m: &Model) -> &'static str {
        use Action::*;
        match self {
            Compare => "两张并排对照  ·  C",
            Pin => "固定当前照片为参照  ·  V",
            Swap => "交换左右照片  ·  W",
            Link if m.pair.linked => "取消同步缩放和平移  ·  Y",
            Link => "同步缩放和平移  ·  Y",
            Divider => "拖动分隔线，双击恢复等宽",
            Open => "打开文件夹  ·  Ctrl + O",
            Add => "添加文件夹  ·  Ctrl + Shift + O",
            Folders => "管理文件夹  ·  打开或添加多个目录",
            Jump(_) => "在全部文件夹中定位首张照片",
            RemoveFolder(_) => "从列表移出，保留磁盘上的照片",
            Catalog => "显示或隐藏侧栏",
            ScaleGrid => "拖动调整缩略图大小  ·  Ctrl + 滚轮",
            Appearance => "外观  ·  L 切换深浅色",
            Settings => "设置  ·  选片、存储与快捷键",
            TileCheck(_) => "多选  ·  Ctrl 单选 / Shift 连选",
            TilePick(_) => "保留这张照片或取消保留",
            SelectAll => "全选当前列表  ·  Ctrl + A",
            Deselect => "取消选择  ·  Esc",
            OpenPhoto => "单张看图  ·  Enter",
            ShowGrid => "网格选片  ·  G",
            Organize => "整理  ·  检测重复照片、导出、同步和清理",
            Duplicates(c) => {
                use duplicates::Command as C;
                match c {
                    C::Help => "检测规则与快捷键",
                    C::Theme => "切换深浅色  ·  L",
                    C::Preview => "放大预览  ·  Z",
                    C::SelectAll => "全选所有页中可处理的组  ·  Ctrl + A",
                    C::Keep(_) | C::ToggleFolder(_) | C::Prefer(Some(_)) => "查看路径",
                    _ => "",
                }
            }
            Arrange => "筛选与排序  ·  O",
            Sort => "排序",
            ResetFilters => "清除筛选并恢复文件夹顺序",
            ClearResult => "移除辅助选片条件",
            Parameters => "按相机、镜头及拍摄参数筛选  ·  D",
            ToggleGrid if m.grid => "返回单张  ·  G",
            ToggleGrid => "网格视图  ·  G",
            ToggleInfo => "照片信息  ·  I",
            ToggleStrip => "显示或隐藏胶片条  ·  T",
            ToggleFull if m.full => "退出全屏  ·  Esc",
            ToggleFull if m.comparing() => "全屏对照  ·  F",
            ToggleFull => "全屏看图  ·  F",
            Assist => "辅助选片  ·  B",
            EyeZoom => "查看眼部或恢复适应窗口  ·  E",
            StudyEyes => "本机判断疑似闭眼  ·  E",
            ClearStudy => "清除本次分析，保留所有标记和评分  ·  R",
            ChooseMember(true) => "保留左图，本组其余未标记照片设为待删  ·  Shift + K",
            ChooseMember(false) => "保留当前图，本组其余未标记照片设为待删  ·  K",
            View(crate::analysis::View::Burst(_) | crate::analysis::View::Match(_)) => {
                "展开本组  ·  Enter    对照推荐  ·  C"
            }
            BackView => "返回上一级  ·  Backspace",
            Sidecars(_) => "同步 XMP 旁车文件  ·  M",
            PhotoMenu if m.grid => "所选照片操作",
            PhotoMenu if m.comparing() => "右侧当前照片的操作",
            PhotoMenu => "当前照片操作",
            Sources => "图像来源  ·  J / R",
            Help => "快捷键  ·  ?",
            Reveal => "在资源管理器中显示  ·  Ctrl + R",
            Mark(crate::review::Mark::Pick) => "保留或取消保留  ·  P / 空格",
            Rate(0) => "清除评分  ·  Shift + 0",
            Rate(_) => "评分  ·  1 到 5    再点已选星级可清除",
            MinRating(0) => "不限星级",
            MinRating(_) => "只看这个星级及以上的照片",
            Mark(crate::review::Mark::Reject) => "标为待删或取消  ·  X",
            Delete(Target::Rejects) => "清理当前列表的待删照片  ·  Ctrl + Delete",
            Delete(_) => "移入回收站  ·  Delete",
            Export(Target::Selection) => "复制当前选择  ·  Ctrl + E",
            Export(Target::Current) => "复制当前照片到其他文件夹",
            Export(_) => "复制保留的照片到其他文件夹  ·  Ctrl + E",
            Next => "下一张  ·  →",
            Prev => "上一张  ·  ←",
            Scan if m.scanning => "暂停连翻  ·  S",
            Scan => "自动连翻  ·  S",
            Speed | PaceMenu => "选择连翻速度  ·  Shift + S",
            ToggleAdvance if m.prefs.auto_advance => "关闭标记后自动前进  ·  A",
            ToggleAdvance => "标记后自动前进  ·  A",
            ZoomIn => "放大  ·  +",
            ZoomOut => "缩小  ·  -",
            ToggleZoom => "适应窗口 / 100%  ·  Z",
            Fit => "适应窗口  ·  0",
            Source(true) => "查看同名 JPEG  ·  J",
            Source(false) => "查看 RAW 预览  ·  J",
            Raw if m.raw.is_some() => "返回相机预览  ·  R",
            Raw => "解码 RAW  ·  R     系统解码  ·  Shift + R",
            GridLarger => "放大缩略图",
            GridSmaller => "缩小缩略图",
            _ => "",
        }
    }
    pub fn pointer(self) -> bool {
        !matches!(
            self,
            Self::None | Self::Header | Self::Canvas | Self::Reference | Self::GridBackground
        )
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Hit {
    pub rect: Rect,
    pub action: Action,
}

#[derive(Clone)]
pub struct Operation {
    pub label: &'static str,
    pub total: usize,
    pub progress: Progress,
}

#[derive(Default)]
pub struct Recent {
    pub ids: Vec<usize>,
    pub open: bool,
    pub waiting: bool,
    last_draw: Option<Instant>,
}
impl Recent {
    /// Called after Direct2D submitted a preview. An extra repaint, a higher
    /// resolution or a dropped frame must never evict a different photo.
    pub fn submitted(&mut self, id: usize) {
        if self.ids.last() == Some(&id) {
            return;
        }
        self.ids.retain(|&n| n != id);
        if self.ids.len() == 6 {
            self.ids.remove(0);
        }
        self.ids.push(id);
        self.last_draw = Some(Instant::now());
    }
}

#[derive(Default)]
struct GridMotion {
    last: Option<(u64, usize)>,
    backwards: bool,
}

impl GridMotion {
    fn update(&mut self, revision: u64, first: usize, span: usize) -> bool {
        match self.last.replace((revision, first)) {
            Some((rev, prev)) if rev == revision && prev.abs_diff(first) <= span => {
                if first != prev {
                    self.backwards = first < prev;
                }
            }
            _ => self.backwards = false,
        }
        self.backwards
    }
}

pub struct Model {
    pub prefs: Preferences,
    pub catalog: Arc<Catalog>,
    pub review: Review,
    pub assist: Assistance,
    pub duplicates: duplicates::Duplicates,
    pub shots: Vec<crate::metadata::Info>,
    pub index_progress: Arc<std::sync::atomic::AtomicUsize>,
    pub parameters: Option<crate::facets::Panel>,
    pub loader: Loader,
    pub size: Point,
    pub dpi: f32,
    pub grid: bool,
    pub light: bool,
    pub menu_pos: Point,
    pub menu_focus: Option<Hit>,
    pub cache_bytes: Option<u64>,
    pub cache_pending: bool,
    pub marquee: Option<Rect>,
    pub info: bool,
    pub full: bool,
    pub jpg: bool,
    pub raw: Option<Level>,
    pub zoom: Zoom,
    pub pair: Comparison,
    pub strip_offset: f32,
    pub grid_offset: f32,
    pub folder_offset: usize,
    sheet: ContactSheet,
    grid_motion: GridMotion,
    pub modal: Modal,
    pub sidecars: Option<crate::xmp::Plan>,
    pub xmp_scope: XmpScope,
    pub busy: Option<Operation>,
    pub loading: bool,
    pub toast: Option<(String, Instant)>,
    pub hover: Action,
    pub pressed: Action,
    pub pointer: Point,
    pub tip_visible: bool,
    pub full_controls: bool,
    pub direction: isize,
    pub refined: bool,
    pub scanning: bool,
    pub rewinding: bool,
    pub recent: Recent,
    pub warming_display: bool,
    paging: Paging,
}

impl Model {
    pub fn new(mut prefs: Preferences, wakeup: impl Fn() + Send + Sync + 'static) -> Self {
        prefs.grid_width = if prefs.grid_width.is_finite() {
            GRID_WIDTH.clamp(prefs.grid_width)
        } else {
            DEFAULT_GRID_WIDTH
        };
        let light = prefs.theme == Theme::Light;
        Self {
            prefs,
            catalog: Arc::new(Catalog::default()),
            review: Review::default(),
            shots: Vec::new(),
            index_progress: Default::default(),
            parameters: None,
            assist: Assistance::default(),
            duplicates: Default::default(),
            loader: Loader::new(wakeup),
            size: pt(1280., 800.),
            dpi: 1.,
            grid: false,
            light,
            menu_pos: Point::default(),
            menu_focus: None,
            cache_bytes: None,
            cache_pending: false,
            marquee: None,
            info: false,
            full: false,
            jpg: false,
            raw: None,
            zoom: Zoom::fit(),
            pair: Comparison::default(),
            strip_offset: 0.,
            grid_offset: 0.,
            folder_offset: 0,
            sheet: ContactSheet::default(),
            grid_motion: GridMotion::default(),
            modal: Modal::None,
            sidecars: None,
            xmp_scope: XmpScope::List,
            busy: None,
            loading: false,
            toast: None,
            hover: Action::None,
            pressed: Action::None,
            pointer: pt(-100., -100.),
            tip_visible: false,
            full_controls: true,
            direction: 1,
            refined: false,
            scanning: false,
            rewinding: false,
            recent: Recent::default(),
            warming_display: false,
            paging: Paging::default(),
        }
    }
    pub fn install(&mut self, catalog: Arc<Catalog>, review: Review, prefer_jpg: bool) {
        self.replace(catalog, review, prefer_jpg, false);
    }
    pub fn replace(
        &mut self,
        catalog: Arc<Catalog>,
        review: Review,
        prefer_jpg: bool,
        refresh: bool,
    ) {
        self.loader.reset();
        self.pair = if refresh {
            self.rebound_pair(&catalog).unwrap_or_default()
        } else {
            Comparison::default()
        };
        self.sheet = ContactSheet::default();
        self.grid_motion = GridMotion::default();
        self.folder_offset = 0;
        self.paging = Paging::default();
        self.prefs.folders = catalog.paths();
        self.prefs.last_folder = self.prefs.folders.first().cloned().unwrap_or_default();
        self.marquee = None;
        self.catalog = catalog;
        self.review = review;
        self.shots.clear();
        self.parameters = None;
        self.assist = Assistance::default();
        self.duplicates = Default::default();
        self.recent = Recent::default();
        self.loading = false;
        self.jpg = prefer_jpg;
        self.modal = Modal::None;
        self.sidecars = None;
        self.grid_offset = 0.;
        self.strip_offset = 0.;
        self.changed();
    }
    pub fn snapshot(&self) -> Snapshot {
        let mut prefs = self.prefs.clone();
        prefs.grid_view = self.grid;
        prefs.last_photo = self
            .review
            .anchor()
            .and_then(|i| self.catalog.photos.get(i))
            .map(|p| p.primary.path.clone())
            .unwrap_or_default();
        Snapshot {
            catalog: self.catalog.clone(),
            marks: self.review.marks.clone(),
            ratings: self.review.ratings.clone(),
            current: self.review.anchor(),
            prefs,
        }
    }
    pub fn notify(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now() + Duration::from_millis(2350)));
    }
    pub fn layout(&self) -> Layout {
        let layout = Layout::new(
            self.size.x,
            self.size.y,
            self.grid,
            self.info,
            self.prefs.filmstrip,
            self.full,
        );
        if self.comparing() {
            layout.panes(self.pair.split)
        } else {
            layout
        }
    }
    pub fn sidebar_width(&self) -> f32 {
        if !self.grid || !self.prefs.sidebar || self.size.x < 935. {
            0.
        } else if self.size.x < 1090. {
            176.
        } else {
            209.
        }
    }
    pub fn folder_slots(&self) -> usize {
        (((self.size.y - BAR - 351.) / 40.).floor().max(1.) as usize)
            .min(self.catalog.folders.len())
    }
    pub fn active_filters(&self) -> usize {
        use crate::analysis::View;
        usize::from(self.review.min_rating > 0)
            + usize::from(self.review.filter != Filter::All)
            + usize::from(!matches!(self.review.view(), View::All | View::Exif))
            + self
                .review
                .criteria()
                .map_or(0, crate::facets::Query::active_fields)
    }
    pub fn active_folder_name(&self) -> String {
        self.review
            .folder()
            .and_then(|i| self.catalog.folders.get(i))
            .map_or_else(|| self.catalog.folder_name(), |f| f.label())
    }
    pub fn grid_scale_rect(&self) -> Rect {
        let w = if self.size.x >= 1090. { 98. } else { 72. };
        rect(self.size.x - w - 50., BAR + 7., w, 30.)
    }
    pub fn grid_layout(&self) -> Grid {
        let side = self.sidebar_width();
        let top = BAR + 44.;
        let view = rect(
            side,
            top,
            (self.size.x - side).max(1.),
            (self.size.y - top).max(1.),
        );
        self.sheet.layout(
            view,
            self.prefs.grid_width,
            self.grid_offset,
            &self.review.visible,
            self.review.revision,
        )
    }
    // Dimensions are sampled from work we already requested. Do not open
    // thousands of files on the UI thread to lay out the first screen.
    pub fn learn_dimensions(&mut self, keys: &[Key]) -> bool {
        let mut changed = false;
        for &key in keys {
            if let Some(frame) = self.loader.get(key) {
                changed |= self.sheet.measure(key.id, frame.oriented());
            }
        }
        changed
    }
    pub fn grid_pending(&self) -> bool {
        self.sheet.pending()
    }
    pub fn visible_grid_loaded(&self) -> bool {
        if !self.grid || self.review.is_empty() {
            return false;
        }
        let level = self.grid_level();
        self.grid_layout().range(self.review.len()).all(|i| {
            let key = self.key(self.review.visible[i], level);
            self.loader.cached(key)
                || self
                    .loader
                    .thumbnail(key)
                    .is_some_and(|(k, _)| k.level >= level)
        })
    }
    pub fn settle_grid(&mut self) -> bool {
        if !self.grid {
            return false;
        }
        let old = self.grid_layout();
        if !self.sheet.settle() {
            return false;
        }
        self.anchor_grid(&old);
        self.request(false);
        true
    }
    fn anchor_grid(&mut self, old: &Grid) {
        let visible = old.range(self.review.len());
        if visible.is_empty() {
            self.grid_offset = 0.;
            return;
        }
        let first = visible.start;
        let anchor = if visible.contains(&self.review.pos) {
            self.review.pos
        } else {
            first
        };
        let offset = old.item(anchor).y - old.view.y;
        let new = self.grid_layout();
        self.grid_offset = if old.scroll < 1. && new.range(self.review.len()).contains(&anchor) {
            0.
        } else {
            new.restore(anchor, offset)
        };
    }
    pub fn toggle_sidebar(&mut self) {
        let old = self.grid_layout();
        self.prefs.sidebar = !self.prefs.sidebar;
        self.anchor_grid(&old);
        self.request(false);
    }
    pub fn current(&self) -> Option<&Photo> {
        self.catalog.photos.get(self.review.id()?).map(Arc::as_ref)
    }
    pub fn key(&self, id: usize, level: Level) -> Key {
        Key {
            epoch: self.loader.epoch(),
            id,
            jpg: level >= Level::Fast && self.jpg && self.catalog.photos[id].jpeg.is_some(),
            level,
        }
    }
    pub fn active_key(&self) -> Option<Key> {
        Some(self.key(self.review.id()?, Level::Fast))
    }
    pub fn image(&self) -> Option<(Key, &Frame)> {
        let key = self.active_key()?;
        if let Some(level) = self.raw
            && let Some(f) = self.loader.get(key.at(level))
        {
            return Some((key.at(level), f));
        }
        self.preview(key, false, self.zoom.active())
    }
    // Once inspection ends, draw both panes from the smallest cached
    // source that still covers the physical destination.
    fn preview(&self, key: Key, left: bool, zoomed: bool) -> Option<(Key, &Frame)> {
        let fitted = |frame: &Frame| {
            let size = frame.info.oriented();
            if left {
                self.layout().reference.fit(size.0 as f32, size.1 as f32)
            } else {
                self.layout().fitted(size)
            }
        };
        if !zoomed {
            if let Some(f) = self.loader.get(key) {
                let dest = fitted(f);
                // Fit is already being decoded. Avoid uploading its large
                // texture twice during the first software-to-GPU transition.
                if self.warming_display
                    || dest.w.max(dest.h) * self.dpi <= f.width.max(f.height) as f32 * 1.02
                {
                    return Some((key, f));
                }
            }
            if let Some(f) = self.loader.get(key.at(Level::Fit)) {
                // On a 4K screen a previously cached window-sized frame can
                // be smaller than the fullscreen image we just decoded.
                let dest = fitted(f);
                if dest.w.max(dest.h) * self.dpi <= FIT_LIMIT_PX {
                    return Some((key.at(Level::Fit), f));
                }
            }
        }
        self.loader
            .best(key)
            .filter(|(k, _)| k.level >= Level::Fast || self.loader.failed(key).is_none())
    }
    pub fn native(&self) -> (u32, u32) {
        self.image().map_or((3, 2), |(_, f)| f.info.oriented())
    }
    pub fn fitted(&self) -> Rect {
        self.layout().fitted(self.native())
    }
    pub fn one_to_one(&self) -> f32 {
        let (w, _) = self.native();
        (w as f32 / (self.fitted().w * self.dpi).max(1.)).max(0.0001)
    }
    pub fn zoom_at(&mut self, to: f32, p: Point) {
        if self.grid || self.image().is_none() {
            return;
        }
        let native = self.one_to_one();
        let max = (native * 4.).clamp(4., 256.);
        self.zoom.zoom_at(
            self.layout().stage,
            self.fitted(),
            to.clamp(native.min(1.), max),
            p,
        );
        self.request(true);
    }
    pub fn zoom_toggle(&mut self, p: Point) {
        let ratio = if self.zoom.active() {
            1.
        } else {
            self.one_to_one()
        };
        self.zoom_at(ratio, p);
    }
    pub fn zoom_label(&self) -> String {
        if !self.zoom.active() {
            return "适应".to_owned();
        }
        format!("{:.0}%", self.zoom.ratio / self.one_to_one() * 100.)
    }
    pub fn changed(&mut self) {
        self.raw = None;
        self.reconcile_pair();
        self.fit_both();
        self.reveal();
        self.request(false);
    }
    pub fn reveal(&mut self) {
        if self.grid {
            self.grid_offset = self.grid_layout().reveal(self.review.pos);
        }
        self.strip_offset = self
            .layout()
            .strip_centered(self.review.pos, self.review.len());
    }
    pub fn playback_target(&self) -> Option<usize> {
        let by = if self.rewinding { -1 } else { 1 };
        self.destination(self.review.pos.saturating_add_signed(by))
    }
    /// Only timed playback waits for a preview. A rejected decode is a
    /// terminal result, so an unreadable photo never stalls the album.
    pub fn playback_ready(&self, now: Instant, period: Duration) -> bool {
        let Some(current) = self.active_key() else {
            return true;
        };
        if self.loader.failed(current).is_none()
            && (self.recent.ids.last() != Some(&current.id)
                || self
                    .recent
                    .last_draw
                    .is_none_or(|t| now.saturating_duration_since(t) < period / 2))
        {
            return false;
        }
        self.playback_target().is_none_or(|i| {
            self.loader
                .cached(self.key(self.review.visible[i], Level::Fast))
        })
    }
    pub fn rapid(&self) -> bool {
        self.scanning || (!self.refined && self.paging.lead.is_some())
    }
    pub fn goto(&mut self, pos: usize) -> bool {
        self.navigate(pos, false)
    }
    pub fn scrub_to(&mut self, pos: usize) -> bool {
        self.navigate(pos, true)
    }
    fn navigate(&mut self, pos: usize, fixed_strip: bool) -> bool {
        let old = self.review.pos;
        if fixed_strip && self.reference_pos() == Some(pos) {
            return false;
        }
        let Some(pos) = self.destination(pos) else {
            return false;
        };
        let direction = if pos < old { -1 } else { 1 };
        if !self.review.goto(pos) {
            return false;
        }
        self.paging.record(
            Instant::now(),
            old.abs_diff(self.review.pos) == 1,
            direction == self.direction && !self.grid,
        );
        self.direction = direction;
        self.assist.pending_eye = None;
        // During scrubbing, the thumbnails must not recenter under the pointer.
        self.raw = None;
        if !self.comparing() {
            self.zoom = Zoom::fit()
        }
        if !fixed_strip {
            self.reveal();
        }
        self.request(false);
        true
    }
    pub fn step(&mut self, n: isize) -> bool {
        self.goto(self.review.pos.saturating_add_signed(n))
    }
    pub fn apply_order(&mut self) {
        let ids = self
            .prefs
            .order
            .ids(&self.catalog, &self.shots, &self.review.ratings);
        self.review.set_order(ids);
        self.paging = Paging::default();
        self.changed();
    }
    pub fn filter(&mut self, which: Filter) {
        if matches!(which, Filter::All | Filter::Unmarked) {
            self.review.min_rating = 0;
        }
        self.review.set_filter(which);
        self.changed();
    }
    pub fn decisions_changed(&mut self) {
        if self.prefs.order.by == crate::order::Sort::Rating {
            self.apply_order()
        } else {
            self.changed()
        }
    }
    pub fn mark(&mut self, mark: Mark, advance: bool) -> bool {
        let previous = self.review.id();
        if !self.review.toggle(mark, advance) {
            return false;
        }
        self.reconcile_pair();
        if previous != self.review.id() {
            self.paging
                .record(Instant::now(), advance, self.direction == 1 && !self.grid);
            self.direction = 1;
            self.changed();
        } else if self.review.filter != Filter::All {
            self.reveal();
            self.request(false);
        }
        true
    }
    pub fn set_grid(&mut self, value: bool) {
        self.paging = Paging::default();
        self.raw = None;
        self.review.selection.clear();
        self.marquee = None;
        self.grid = value;
        self.pair.enabled = false;
        if value {
            self.sheet.settle();
        }
        self.fit_both();
        self.reveal();
        self.request(false);
    }
    pub fn resize(&mut self, w: f32, h: f32, dpi: f32) {
        let old = self.fitted();
        let old_ref = self.comparing().then(|| self.reference_fit());
        let before = self.dpi;
        self.dpi = dpi;
        self.size = pt(w.max(1.), h.max(1.));
        self.reveal();
        self.zoom
            .reframe(old, before, self.layout().stage, self.fitted(), dpi);
        if let Some(old_ref) = old_ref {
            self.pair.zoom.reframe(
                old_ref,
                before,
                self.layout().reference,
                self.reference_fit(),
                dpi,
            );
        }
        self.request(self.refined);
    }
    pub fn resize_grid(&mut self, change: f32) {
        let old = self.grid_layout();
        self.prefs.grid_width = GRID_WIDTH.clamp(self.prefs.grid_width + change);
        self.anchor_grid(&old);
        self.request(false);
    }
    pub fn scrub_rect(&self) -> Rect {
        let s = self.layout().strip;
        let w = (s.w - 2. * RAIL).max(1.);
        let length = (self.review.len() as f32 * STRIDE).max(1.);
        let thumb = (w * w / length).clamp(44f32.min(w), w);
        let x = Scale::new(0., self.layout().strip_max(self.review.len())).position(
            self.strip_offset,
            RAIL,
            w - thumb,
        );
        rect(x, s.b() - 14., thumb, 3.)
    }
    pub fn scroll_rect(&self) -> Rect {
        let grid = self.grid_layout();
        let view = grid.view;
        let h = (view.h * view.h / (view.h + grid.max)).clamp(32f32.min(view.h), view.h);
        rect(
            view.r() - 10.,
            Scale::new(0., grid.max).position(grid.scroll, view.y, view.h - h),
            4.,
            h,
        )
    }

    // Budget the visible area before scheduling adjacent rows. Large tiles on
    // a high-DPI monitor can use a finer source without starving other rows.
    pub fn grid_level(&self) -> Level {
        let grid = self.grid_layout();
        let demand = grid.range(self.review.len()).len();
        if (grid.cell - 16.) * self.dpi > 530. && demand <= 25 {
            Level::GridFine
        } else if demand > 90 {
            Level::Strip
        } else {
            Level::Grid
        }
    }
    fn request_grid(&mut self) {
        let grid = self.grid_layout();
        let n = self.review.len();
        let visible = grid.range(n);
        let level = self.grid_level();
        let capacity: usize = match level {
            Level::GridFine => 25,
            Level::Grid => 90,
            _ => 355,
        };
        let spare = capacity.saturating_sub(visible.len());
        let backwards = self
            .grid_motion
            .update(self.review.revision, visible.start, visible.len());
        let work = |pos: usize| {
            let id = self.review.visible[pos];
            let key = self.key(id, level);
            if self
                .loader
                .thumbnail(key)
                .is_some_and(|(k, _)| k.level >= level && k.is_thumb())
            {
                return None;
            }
            Some(Work {
                key,
                photo: self.catalog.photos[id].clone(),
                screen: None,
            })
        };
        // Keep source neighbours together, even in rating/time-sorted views.
        // A large jump starts a new window. The first extra row can cover
        // cells exposed when the provisional aspect ratios are corrected.
        let mut viewport: Vec<_> = visible.clone().filter_map(work).collect();
        viewport.sort_unstable_by_key(|w| w.key.id);
        let (front, back) = if backwards {
            (visible.start, n - visible.end)
        } else {
            (n - visible.end, visible.start)
        };
        let lead = front.min(3 * grid.cols).min(spare);
        let trail = back.min(grid.cols).min(spare - lead);
        let at = |forward: bool, distance: usize| {
            if forward == backwards {
                visible.start - 1 - distance
            } else {
                visible.end + distance
            }
        };
        let extend = |queue: &mut Vec<Work>, forward, distances: std::ops::Range<usize>| {
            let start = queue.len();
            queue.extend(distances.filter_map(|d| work(at(forward, d))));
            queue[start..].sort_unstable_by_key(|w| w.key.id);
        };
        let immediate = lead.min(grid.cols);
        extend(&mut viewport, true, 0..immediate);
        let mut nearby = Vec::new();
        extend(&mut nearby, true, immediate..lead);
        extend(&mut nearby, false, 0..trail);
        // Speculation beyond RAM goes only to the opt-in disk cache. Cap
        // distance even on very large screens or after a scrollbar jump.
        let mut idle = Vec::new();
        if self.prefs.cache_grid && self.loader.thumbnails().is_some() {
            let limit = front.min(lead + (2 * visible.len()).min(96));
            extend(&mut idle, true, lead..limit);
        }
        self.loader.request_grid(viewport, nearby, idle);
    }

    // Highest priority first. Work is based on visible/adjacent indices only.
    pub fn request(&mut self, refine: bool) {
        if self.modal == Modal::Duplicates && self.duplicates.ready {
            self.request_duplicates();
            return;
        }
        self.refined = refine;
        if refine {
            self.paging.steps = 0;
            self.paging.lead = None;
        }
        let moving = !refine
            && !self.grid
            && self.raw.is_none()
            && (!self.zoom.active() || self.comparing());
        let rapid = moving && (self.scanning || self.paging.lead.is_some());
        let catching_up = rapid
            && !self.scanning
            && self.active_key().is_some_and(|key| {
                !key.jpg && !self.loader.cached(key) && !self.loader.screen_ready(key)
            });
        let reference = self.reference_key();
        let ref_pos = self.reference_pos();
        self.loader.pin_reference(reference);
        let next = if self.scanning {
            self.playback_target()
        } else {
            None
        };
        self.loader
            .pin_next(next.map(|i| self.key(self.review.visible[i], Level::Fast)));
        self.loader.set_view(self.active_key(), self.grid, self.raw);
        if self.grid {
            self.request_grid();
            return;
        }
        self.grid_motion = GridMotion::default();
        let mut plan = Vec::new();
        let layout = self.layout();
        let n = self.review.len();
        let pos = self.review.pos;
        let mut add = |idx: usize, level: Level| {
            if let Some(&id) = self.review.visible.get(idx) {
                let mut key = self.key(id, level);
                if let Some(r) = reference
                    && id == r.id
                    && level >= Level::Fast
                {
                    key = r.at(level);
                }
                if (level == Level::Strip && self.loader.get(key.at(Level::Grid)).is_some())
                    || (level < Level::GridFine
                        && self.loader.get(key.at(Level::GridFine)).is_some())
                {
                    return;
                }
                plan.push(Work {
                    key,
                    photo: Arc::clone(&self.catalog.photos[id]),
                    screen: None,
                });
            }
        };
        if !self.review.is_empty() {
            // If the spindle fell behind, first restore a small lead. The
            // latest demand remains in the queue even when input stops here.
            if catching_up {
                for d in [4, 5] {
                    if let Some(i) = pos.checked_add_signed(d * self.direction) {
                        add(i, Level::Fast);
                    }
                }
            }
            add(pos, Level::Fast);
            if let Some(i) = next {
                add(i, Level::Fast);
            }
            if let Some(i) = ref_pos {
                add(i, Level::Fast);
                if refine {
                    let fit = self.reference_fit();
                    let side = fit.w.max(fit.h) * self.dpi;
                    if self.pane_zoom(true).active() || side > FIT_LIMIT_PX {
                        add(i, Level::Full);
                    } else if side > 1540. || reference.is_some_and(|k| k.jpg) {
                        add(i, Level::Fit);
                    }
                }
            }
            let fitted = self.fitted();
            let maxside = fitted.w.max(fitted.h) * self.dpi;
            if let Some(level) = self.raw {
                add(pos, level);
            } else if refine || (self.zoom.active() && !self.comparing()) {
                let level = if self.zoom.active() || maxside > FIT_LIMIT_PX {
                    Level::Full
                } else {
                    Level::Fit
                };
                if self.zoom.active() || maxside > 1540. || self.jpg {
                    add(pos, level);
                }
            }
            let nearby: &[isize] = if rapid {
                &[1, 2, 3, 4, 5, 6]
            } else {
                &[1, -1, 2]
            };
            for &d in nearby {
                if let Some(i) = pos.checked_add_signed(d * self.direction) {
                    add(i, Level::Fast);
                }
            }
            if self.recent.open {
                for &id in &self.recent.ids {
                    if let Some(i) = self.review.position(id) {
                        add(i, Level::Strip)
                    }
                }
            }
            if layout.strip.h > 0. {
                let mut range = layout.strip_range(self.strip_offset, n);
                // Existing thumbnails remain displayable. Do not send the
                // head backwards for a missing one during a sustained run.
                if rapid {
                    if self.direction > 0 {
                        range.start = range.start.max(pos).min(range.end);
                    } else {
                        range.end = range.end.min(pos + 1).max(range.start);
                    }
                }
                let mut cells: Vec<_> = range.clone().collect();
                cells.sort_by_key(|i| i.abs_diff(pos));
                for i in cells {
                    add(i, Level::Strip);
                }
                if !rapid || self.direction > 0 {
                    for i in range.end..(range.end + 4).min(n) {
                        add(i, Level::Strip);
                    }
                }
                if !rapid || self.direction < 0 {
                    for i in range.start.saturating_sub(4)..range.start {
                        add(i, Level::Strip);
                    }
                }
            }
            // Keep only close neighbours on open. The first directional step
            // widens the queue, while the next two images are already ready.
            let ahead: &[isize] = if rapid {
                &[]
            } else if self.paging.last.is_some() {
                &[3, -2, 4, -3, 5, 6]
            } else {
                &[-2]
            };
            for &d in ahead {
                if let Some(i) = pos.checked_add_signed(d * self.direction) {
                    add(i, Level::Fast);
                }
            }
        }
        let mut keep = Vec::new();
        let mut ahead = Vec::new();
        let read_ahead = self.paging.last.is_some() && moving;
        #[cfg(feature = "disk-bench")]
        let read_ahead = read_ahead && std::env::var("XUAN_NO_AHEAD").as_deref() != Ok("1");
        if read_ahead {
            // Keep any existing slots, including reads still in flight.
            // History never starts a read of its own.
            let (history, distance) = self.paging.read_window();
            for offset in 1..=history {
                let Some(&id) = pos
                    .checked_add_signed(-self.direction * offset)
                    .and_then(|i| self.review.visible.get(i))
                else {
                    break;
                };
                keep.push(self.key(id, Level::Fast));
            }
            for offset in 1..=distance {
                let Some(&id) = pos
                    .checked_add_signed(self.direction * offset)
                    .and_then(|i| self.review.visible.get(i))
                else {
                    break;
                };
                let key = self.key(id, Level::Fast);
                let photo = &self.catalog.photos[id];
                if !key.jpg && photo.primary.kind == Kind::Arw && !self.loader.cached(key) {
                    ahead.push((key, photo.clone()));
                }
            }
        }
        self.loader.request(plan, keep, ahead, rapid);
    }

    pub fn focus_target(&self) -> Target {
        if self.grid && !self.review.selection.is_empty() {
            Target::Selection
        } else {
            Target::Current
        }
    }

    pub fn default_xmp_scope(&self) -> XmpScope {
        if self.focus_target() == Target::Selection {
            XmpScope::Selection
        } else {
            XmpScope::List
        }
    }
    pub fn xmp_ids(&self, scope: XmpScope) -> Vec<usize> {
        match scope {
            XmpScope::List => self.review.visible.clone(),
            XmpScope::Selection => self.target_ids(Target::Selection),
            XmpScope::Current => self.target_ids(Target::Current),
        }
    }

    pub fn export_target(&self) -> Target {
        if self.focus_target() == Target::Selection {
            Target::Selection
        } else {
            Target::Picks
        }
    }

    pub fn target_ids(&self, target: Target) -> Vec<usize> {
        match target {
            Target::Current => self.review.id().into_iter().collect(),
            Target::Selection => self.review.selection.ids.iter().copied().collect(),
            Target::Rejects => self.review.ids_marked(Mark::Reject).collect(),
            Target::Picks => self.review.ids_marked(Mark::Pick).collect(),
        }
    }

    pub fn file_plan(&self) -> FilePlan<'_> {
        let (target, scope) = match self.modal {
            Modal::Delete { target, scope } | Modal::Export { target, scope } => (target, scope),
            _ => return FilePlan::default(),
        };
        let mut ids = self.target_ids(target);
        let selected = ids.len();
        let mut files = Vec::with_capacity(selected);
        let mut available = [0usize; 3];
        ids.retain(|&id| {
            let before = files.len();
            for file in self.catalog.photos[id].files() {
                let raw = file.kind.raw();
                let jpg = file.kind == Kind::Jpeg;
                available[0] += 1;
                available[1] += usize::from(raw);
                available[2] += usize::from(jpg);
                if scope == Scope::All
                    || (scope == Scope::Raw && raw)
                    || (scope == Scope::Jpeg && jpg)
                {
                    files.push(file);
                }
            }
            files.len() > before
        });
        FilePlan {
            selected,
            available,
            ids,
            files,
        }
    }
    pub fn modal_files(&self) -> Vec<Asset> {
        self.file_plan().files.into_iter().cloned().collect()
    }
}

pub fn count(n: usize) -> String {
    if n < 1000 {
        n.to_string()
    } else {
        format!("{},{:03}", count(n / 1000), n % 1000)
    }
}

pub fn bytes(n: u64) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1024 * 1024 {
        format!("{:.0} KB", n as f64 / 1024.)
    } else if n < 1024 * 1024 * 1024 {
        format!("{:.1} MB", n as f64 / 1_048_576.)
    } else {
        format!("{:.2} GB", n as f64 / 1_073_741_824.)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_direction_survives_reflow_and_resets_on_filter_change() {
        let mut motion = GridMotion::default();
        assert!(!motion.update(1, 120, 20));
        assert!(motion.update(1, 113, 20));
        assert!(motion.update(1, 113, 20));
        assert!(!motion.update(1, 15, 20)); // jump, no direction history
        assert!(motion.update(1, 10, 20));
        assert!(!motion.update(2, 0, 20));
    }

    fn asset(name: &str) -> Asset {
        let path = std::path::PathBuf::from(name);
        Asset {
            kind: Kind::of(&path).unwrap(),
            path,
            len: 16,
            modified: 0,
        }
    }

    #[test]
    fn deeper_prefetch_requires_recent_single_steps_in_the_same_direction() {
        let mut moving = Paging::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        moving.record(start, true, true);
        moving.record(at(30), true, true);
        assert!(!moving.sustained());
        moving.record(at(60), true, true);
        assert!(moving.sustained());
        moving.record(at(90), true, false);
        assert!(!moving.sustained());
        moving.record(at(120), true, true);
        moving.record(at(150), true, true);
        assert!(moving.sustained());
        moving.record(at(300), true, true);
        assert!(!moving.sustained());
        moving.record(at(330), true, true);
        moving.record(at(360), false, true);
        assert!(!moving.sustained());
    }

    #[test]
    fn brief_reversals_keep_the_original_lead_but_a_real_turn_switches_it() {
        let mut paging = Paging::default();
        let start = Instant::now();
        let at = |step: u64| start + Duration::from_millis(step * 16);
        for step in 0..12 {
            paging.record(at(step), true, true);
        }
        let lead = paging.read_window();
        assert_eq!(lead, (14, 64));
        for step in 12..16 {
            paging.record(at(step), true, step != 12);
            let back = (step - 11) as isize;
            assert_eq!(paging.read_window(), (lead.1 + back, lead.0 - back));
        }
        paging.record(at(16), true, false);
        assert_eq!(paging.read_window(), (lead.0 - 3, lead.1 + 3));
        paging.record(at(17), true, false);
        assert_eq!(paging.read_window(), (lead.1 + 4, lead.0 - 4));
        for step in 18..=21 {
            paging.record(at(step), true, step != 18);
        }
        assert_eq!(paging.read_window(), lead);
        for step in 22..=26 {
            paging.record(at(step), true, step != 22);
            let back = (step - 21) as isize;
            assert_eq!(paging.read_window(), (lead.1 + back, lead.0 - back));
        }
        paging.record(at(27), true, true);
        assert_eq!(paging.read_window(), lead);
        paging.record(at(28), true, false);
        paging.record(at(33), true, true);
        assert_eq!(paging.read_window(), (0, 28));
        paging.record(at(34), true, true);
        paging.record(at(35), true, true);
        paging.record(at(36), true, false);
        paging.record(at(37), false, false);
        assert_eq!(paging.read_window(), (0, 28));
    }

    #[test]
    fn large_high_dpi_tiles_get_better_previews_and_dense_grids_stay_bounded() {
        let mut m = Model::new(Preferences::default(), || {});
        m.review = Review::new(vec![Mark::None; 2100], 0);
        m.grid = true;
        m.prefs.grid_width = 360.;
        m.dpi = 2.;
        m.size = pt(1460., 920.);
        assert_eq!(m.grid_level(), Level::GridFine);
        m.size = pt(1920., 1080.);
        assert_eq!(m.grid_level(), Level::GridFine);
        m.dpi = 1.;
        m.size = pt(3840., 2160.);
        m.prefs.grid_width = 136.;
        assert_eq!(m.grid_level(), Level::Strip);
    }
    fn comparison_model(n: usize) -> Model {
        let mut m = Model::new(Preferences::default(), || {});
        m.catalog = Arc::new(Catalog {
            photos: (0..n)
                .map(|i| {
                    Arc::new(Photo {
                        primary: asset(&format!("sample-{i}.ARW")),
                        jpeg: Some(asset(&format!("sample-{i}.JPG"))),
                    })
                })
                .collect(),
            ..Catalog::default()
        });
        m.review = Review::new(vec![Mark::None; n], 0);
        m
    }

    #[test]
    fn rewind_is_bounded_to_unique_presentations_not_keypresses() {
        let mut r = Recent::default();
        for n in [0, 0, 1, 2, 3, 4, 7, 8, 8, 7] {
            r.submitted(n);
        }
        assert_eq!(r.ids, [1, 2, 3, 4, 8, 7]);
    }

    #[test]
    fn playback_waits_for_a_submitted_preview_and_uses_the_unpinned_neighbour() {
        let mut m = comparison_model(4);
        m.begin_compare();
        m.scanning = true;
        assert_eq!(m.playback_target(), Some(2));
        let dt = Duration::from_millis(83);
        assert!(!m.playback_ready(Instant::now(), dt));
        m.rewinding = true;
        assert_eq!(m.playback_target(), None);
        m.recent.submitted(0);
        let start = m.recent.last_draw.unwrap();
        assert!(!m.playback_ready(start, dt));
        assert!(m.playback_ready(start + dt, dt));
        m.rewinding = false;
        assert!(!m.playback_ready(start + dt, dt));
    }

    #[test]
    fn comparison_navigation_reaches_unpinned_edges() {
        let mut m = comparison_model(5);
        m.begin_compare();
        m.pin_current(); // pin 0, candidate 1
        assert!(m.goto(usize::MAX));
        assert_eq!(m.review.id(), Some(4));
        assert!(m.goto(0));
        assert_eq!(m.review.id(), Some(1));
        assert!(!m.step(-1));
        m.goto(4);
        m.pin_current(); // pin 4, candidate 3
        assert!(m.goto(0));
        assert!(m.goto(usize::MAX));
        assert_eq!(m.review.id(), Some(3));
        assert!(!m.step(1));
    }
    #[test]
    fn reloading_rebinds_only_the_same_reference_file() {
        let mut m = comparison_model(5);
        m.jpg = true;
        m.begin_compare();
        m.split_at(370.);
        let split = m.pair.split;
        let next = Catalog {
            folders: vec![crate::catalog::Folder {
                path: Default::default(),
                range: 0..4,
            }],
            photos: m.catalog.photos[1..].to_vec(),
            skipped: 0,
        };
        m.replace(
            Arc::new(next),
            Review::new(vec![Mark::None; 4], 0),
            false,
            true,
        );
        assert_eq!(m.reference(), Some(Pin { id: 0, jpg: true }));
        assert_eq!(m.review.id(), Some(1));
        assert_eq!(m.pair.split, split);
        let next = Catalog {
            folders: vec![crate::catalog::Folder {
                path: Default::default(),
                range: 0..3,
            }],
            photos: m.catalog.photos[1..].to_vec(),
            skipped: 0,
        };
        m.replace(
            Arc::new(next),
            Review::new(vec![Mark::None; 3], 0),
            false,
            true,
        );
        assert!(!m.comparing());
        assert!(m.reference().is_none());
    }
    #[test]
    fn compare_keeps_sources_separate_and_batches_target_only_the_candidate() {
        let mut m = comparison_model(6);
        m.grid = true;
        m.review.select_at(4, false, false);
        m.review.select_at(2, true, false);
        assert!(m.begin_compare());
        assert!(m.review.selection.is_empty());
        assert_eq!(m.reference().unwrap().id, 4);
        assert_eq!(m.target_ids(m.focus_target()), vec![2]);
        assert_eq!(m.xmp_ids(XmpScope::Current), vec![2]);
        assert_eq!(m.xmp_ids(XmpScope::List), m.review.visible);
        m.jpg = true;
        m.changed();
        assert!(!m.reference_key().unwrap().jpg);
        assert!(m.active_key().unwrap().jpg);
        m.swap_pair();
        assert_eq!(m.reference(), Some(Pin { id: 2, jpg: true }));
        assert!(!m.jpg);
        assert_eq!(m.review.id(), Some(4));
        m.pin_current();
        assert_eq!((m.reference().unwrap().id, m.review.id()), (4, Some(5)));
        m.mark(Mark::Pick, false);
        m.filter(Filter::Picks);
        assert!(!m.comparing());
        assert_eq!(m.review.id(), Some(5));
    }

    #[test]
    fn compare_skips_pin_in_both_directions_and_with_auto_advance() {
        assert!(!comparison_model(1).begin_compare());
        let mut m = comparison_model(5);
        assert!(m.begin_compare());
        assert_eq!(m.reference().unwrap().id, 1);
        assert!(!m.scrub_to(1));
        assert!(m.step(1));
        assert_eq!(m.review.id(), Some(2));
        assert!(m.step(-1));
        assert_eq!(m.review.id(), Some(0));
        assert!(m.mark(Mark::Pick, true));
        assert_eq!(m.review.id(), Some(2));
        assert_eq!(m.review.marks[1], Mark::None);
        m.split_at(0.);
        let l = m.layout();
        assert!(l.reference.w >= 210. && l.reference.r() < l.stage.x);
        m.end_compare();
        assert_eq!(m.layout().reference.w, 0.);
        assert!(m.reference_key().is_none());
        assert!(m.begin_compare());
        assert_eq!(m.reference().unwrap().id, 1);
        m.install(Arc::new(Catalog::default()), Review::default(), false);
        assert!(!m.comparing());
    }

    #[test]
    fn confirmed_files_match_scope_and_review_marks() {
        // The confirmation UI and the file worker share this same file list.
        // Build a catalog in memory, without opening a directory or a file.
        let mut m = Model::new(Preferences::default(), || {});
        m.catalog = Arc::new(Catalog {
            photos: [
                ("keep.ARW", Some("keep.JPG")),
                ("pair.ARW", Some("pair.JPG")),
                ("other.dng", None),
                ("solo.jpeg", None),
                ("untouched.ARW", None),
            ]
            .into_iter()
            .map(|(raw, jpg)| {
                Arc::new(Photo {
                    primary: asset(raw),
                    jpeg: jpg.map(asset),
                })
            })
            .collect(),
            ..Default::default()
        });
        m.review = Review::new(
            vec![
                Mark::Pick,
                Mark::Reject,
                Mark::Reject,
                Mark::Reject,
                Mark::None,
            ],
            0,
        );
        let mut selection = |modal| {
            m.modal = modal;
            m.modal_files()
                .into_iter()
                .map(|a| a.name().to_owned())
                .collect::<Vec<_>>()
        };
        let batch = |scope| Modal::Delete {
            target: Target::Rejects,
            scope,
        };
        assert_eq!(
            selection(batch(Scope::All)),
            ["pair.ARW", "pair.JPG", "other.dng", "solo.jpeg"]
        );
        assert_eq!(selection(batch(Scope::Raw)), ["pair.ARW", "other.dng"]);
        assert_eq!(selection(batch(Scope::Jpeg)), ["pair.JPG", "solo.jpeg"]);
        assert_eq!(
            selection(Modal::Delete {
                target: Target::Current,
                scope: Scope::Jpeg
            }),
            ["keep.JPG"]
        );
        assert_eq!(
            selection(Modal::Export {
                target: Target::Picks,
                scope: Scope::Raw
            }),
            ["keep.ARW"]
        );
        assert!(selection(Modal::None).is_empty());
        m.modal = batch(Scope::Jpeg);
        let plan = m.file_plan();
        assert_eq!(plan.selected, 3);
        assert_eq!(plan.available, [4, 2, 2]);
        assert_eq!(plan.ids, [1, 3]);
        assert_eq!(plan.files.len(), 2);
        m.modal = batch(Scope::Raw);
        assert_eq!(m.file_plan().ids, [1, 2]);
    }
}
