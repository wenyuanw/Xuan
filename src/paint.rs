//! Direct2D and DirectWrite resource ownership. Nothing here opens a photo.
//! Layouts and textures are reused across hover, pan and navigation repaints.
use crate::{
    decode::{Frame, Level},
    geometry::{Point, Rect},
    loader::Key,
};
use std::{
    collections::{HashMap, VecDeque},
    rc::Rc,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::HWND,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Imaging::{
                GUID_WICPixelFormat32bppPBGRA, IWICBitmap, IWICImagingFactory, WICBitmapCacheOnLoad,
            },
        },
    },
    core::{Interface, Result, w},
};
use windows_numerics::{Matrix3x2, Vector2};

pub const INK: u32 = 0xf1f2f4;
pub const TEXT: u32 = 0xc9cbd0;
pub const MUTED: u32 = 0x999ba4;
pub const DIM: u32 = 0x73767f;
pub const ACCENT: u32 = 0xffbe70;
pub const DANGER: u32 = 0xff8179;
pub const STAGE: u32 = 0x0d0e10;
pub const PANEL: u32 = 0x151619;
pub const SURFACE: u32 = 0x1b1d20;
pub const ORANGE: u32 = 0xff914e;
pub const JADE: u32 = 0x87e0c4;
pub const TINT: u32 = 0x20362f;
pub const PAPER: u32 = 0x121417;
pub const RAISED: u32 = 0x27282e;
pub const HOVER: u32 = 0x32343a;
pub const LINE: u32 = 0x303136;
pub const DARK: u32 = 0x121316;

pub fn alpha(rgb: u32, a: u8) -> u32 {
    (rgb & 0xffffff) | ((a as u32).max(1) << 24)
}
// Paired UI colors only. Photo textures never flow through this function.
// Resolve the opacity separately so the same role can render a translucent
// overlay or a solid button without sharing its opacity with the bitmap.
fn palette(c: u32, light: bool) -> u32 {
    if !light {
        return c;
    }
    if c == 0x9e050608 {
        return 0x611c212b;
    }
    if c == 0x38000000 {
        return 0x100f1925;
    }
    let rgb = match c & 0xffffff {
        STAGE => 0xf4f3ee,
        SURFACE => 0xfffefa,
        PAPER => 0xf4f3ee,
        ORANGE => 0xb8490b,
        JADE => 0x1e6148,
        TINT => 0xe1ede5,
        PANEL => 0xfdfcf8,
        INK => 0x1a1e24,
        TEXT => 0x3f4550,
        MUTED => 0x606773,
        DIM => 0x707781,
        DARK => 0xffffff,
        ACCENT => 0xaf520a,
        DANGER => 0xb72c39,
        RAISED => 0xecebe6,
        HOVER => 0xe4e4df,
        LINE | 0x2b2c30 | 0x292a2e => 0xdedfd9,
        0x17181c | 0x202126 | 0x26272b | 0x292a30 | 0x1a1b20 | 0x1b1b20 => 0xffffff,
        0x101115 | 0x24252a | 0x33343a | 0x393a42 | 0x35363c => 0xeae9e3,
        0x3b3c43 | 0x34353b | 0x393b42 => 0xffffff,
        0x44454a | 0x383940 | 0x41434b => 0xcdd2da,
        0x393026 | 0x403126 | 0x433427 | 0x292620 => 0xffebd6,
        0x432c30 | 0x472d32 => 0xffe4e7,
        0x51525a | 0x46484f => 0xb0b6be,
        0x686a71 | 0x6b6d73 => 0xa5abb6,
        0x1e2024 | 0x121317 | 0x16171a => 0xffffff,
        0x3c3d44 | 0x24252c | 0xe4e5e8 => 0xc4cad2,
        0xffffff => 0x293242,
        0x3a2712 => 0xfff9eb,
        0xffcf96 => 0x944205,
        0xff9a93 => 0x992532,
        other => other,
    };
    c & 0xff000000 | rgb
}

fn color(c: u32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((c >> 16) & 255) as f32 / 255.,
        g: ((c >> 8) & 255) as f32 / 255.,
        b: (c & 255) as f32 / 255.,
        a: if c > 0xffffff {
            (c >> 24) as f32 / 255.
        } else {
            1.
        },
    }
}
fn v(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn raw(r: Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x,
        top: r.y,
        right: r.r(),
        bottom: r.b(),
    }
}
fn round(r: Rect, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: raw(r),
        radiusX: radius,
        radiusY: radius,
    }
}

#[derive(Clone, Copy, Hash, PartialEq, Eq, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub struct Font {
    size: u16,
    bold: bool,
    align: Align,
    chinese: bool,
}

#[derive(Clone, Hash, PartialEq, Eq)]
struct TextKey {
    text: String,
    font: Font,
    w: u32,
    h: u32,
}
// Filenames and counters can create several new DirectWrite objects per
// frame. A second-chance queue discards one cold layout per insertion,
// retaining the small set of frequently drawn controls. Dropping hundreds
// of COM objects on the same frame creates a visible pause during paging.
const LAYOUT_LIMIT: usize = 768;
struct TextCache<T> {
    entries: HashMap<Rc<TextKey>, (T, bool)>,
    order: VecDeque<Rc<TextKey>>,
}
impl<T> TextCache<T> {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
        }
    }
    fn get(&mut self, key: &TextKey) -> Option<&T> {
        let (value, used) = self.entries.get_mut(key)?;
        *used = true;
        Some(value)
    }
    fn insert(&mut self, key: TextKey, value: T) {
        if let Some(slot) = self.entries.get_mut(&key) {
            *slot = (value, true);
            return;
        }
        while self.order.len() >= LAYOUT_LIMIT {
            let old = self.order.pop_front().unwrap();
            let (_, used) = self.entries.get_mut(&old).unwrap();
            if std::mem::take(used) {
                self.order.push_back(old);
            } else {
                self.entries.remove(&old);
            }
        }
        let key = Rc::new(key);
        self.order.push_back(key.clone());
        self.entries.insert(key, (value, false));
    }
}
struct Texture {
    bmp: ID2D1Bitmap,
    stamp: u64,
    bytes: usize,
}

#[derive(Default)]
pub struct DrawTimes {
    pub uploaded: usize,
    pub transfer: Duration,
    pub present: Duration,
    pub text: Duration,
    pub images: Duration,
}

pub struct Canvas {
    factory: ID2D1Factory,
    target: ID2D1RenderTarget,
    hwnd: Option<ID2D1HwndRenderTarget>,
    brand: ID2D1Bitmap,
    brush: ID2D1SolidColorBrush,
    stroke: ID2D1StrokeStyle,
    writer: IDWriteFactory,
    fonts: HashMap<Font, IDWriteTextFormat>,
    layouts: TextCache<IDWriteTextLayout>,
    textures: HashMap<Key, Texture>,
    bytes: usize,
    budget: usize,
    clock: u64,
    pub dpi: f32,
    light: bool,
    pub times: Option<DrawTimes>,
}

/// A fresh render target that has never been used for drawing. Only the
/// multithreaded factory may enter this type. The UI owns it after handoff.
pub struct HardwareTarget {
    factory: ID2D1Factory,
    surface: ID2D1HwndRenderTarget,
}

// SAFETY: Direct2D permits a MULTI_THREADED factory and all resources it
// creates to be accessed from any thread. Fields are private, creation is
// restricted to prepare(), and ownership moves exactly once via a channel.
// No paint context, single-threaded resource or borrowed pointer crosses it.
unsafe impl Send for HardwareTarget {}

impl HardwareTarget {
    pub fn prepare(hwnd: HWND, w: u32, h: u32, scale: f32) -> Result<Self> {
        let factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_MULTI_THREADED, None)? };
        let surface = window_surface(
            &factory,
            hwnd,
            w,
            h,
            scale,
            D2D1_RENDER_TARGET_TYPE_HARDWARE,
        )?;
        Ok(Self { factory, surface })
    }

    pub fn attach(self, w: u32, h: u32, scale: f32) -> Result<Canvas> {
        let size = unsafe { self.surface.GetPixelSize() };
        if size.width != w || size.height != h {
            unsafe {
                self.surface.Resize(&D2D_SIZE_U {
                    width: w.max(1),
                    height: h.max(1),
                })?;
            }
        }
        unsafe {
            self.surface.SetDpi(96. * scale, 96. * scale);
        }
        Canvas::new(
            self.factory,
            self.surface.cast()?,
            Some(self.surface),
            scale,
        )
    }
}

fn window_surface(
    factory: &ID2D1Factory,
    hwnd: HWND,
    w: u32,
    h: u32,
    scale: f32,
    kind: D2D1_RENDER_TARGET_TYPE,
) -> Result<ID2D1HwndRenderTarget> {
    let props = D2D1_RENDER_TARGET_PROPERTIES {
        r#type: kind,
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_IGNORE,
        },
        dpiX: 96. * scale,
        dpiY: 96. * scale,
        ..Default::default()
    };
    unsafe {
        factory.CreateHwndRenderTarget(
            &props,
            &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd,
                pixelSize: D2D_SIZE_U {
                    width: w.max(1),
                    height: h.max(1),
                },
                // DWM composites the window. Waiting for the next refresh here
                // can block the message loop for a full refresh interval.
                presentOptions: D2D1_PRESENT_OPTIONS_IMMEDIATELY,
            },
        )
    }
}

impl Canvas {
    pub fn software(hwnd: HWND, w: u32, h: u32, scale: f32) -> Result<Self> {
        let factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let surface = window_surface(
            &factory,
            hwnd,
            w,
            h,
            scale,
            D2D1_RENDER_TARGET_TYPE_SOFTWARE,
        )?;
        Self::new(factory, surface.cast()?, Some(surface), scale)
    }

    /// For off-screen rendering tests using the same drawing and layout code.
    pub fn offscreen(
        wic: &IWICImagingFactory,
        w: u32,
        h: u32,
        scale: f32,
    ) -> Result<(Self, IWICBitmap)> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let bmp =
                wic.CreateBitmap(w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                dpiX: 96. * scale,
                dpiY: 96. * scale,
                ..Default::default()
            };
            let target = factory.CreateWicBitmapRenderTarget(&bmp, &props)?;
            Ok((Self::new(factory, target, None, scale)?, bmp))
        }
    }

    fn new(
        factory: ID2D1Factory,
        target: ID2D1RenderTarget,
        hwnd: Option<ID2D1HwndRenderTarget>,
        dpi: f32,
    ) -> Result<Self> {
        unsafe {
            let writer = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let brush = target.CreateSolidColorBrush(&color(INK), None)?;
            let stroke = factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    dashCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 2.,
                    ..Default::default()
                },
                None,
            )?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brand: &[u8; 96 * 96 * 4] = include_bytes!(concat!(env!("OUT_DIR"), "/brand.bgra"));
            let brand = target.CreateBitmap(
                D2D_SIZE_U {
                    width: 96,
                    height: 96,
                },
                Some(brand.as_ptr().cast()),
                96 * 4,
                &D2D1_BITMAP_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.,
                    dpiY: 96.,
                },
            )?;
            Ok(Self {
                brand,
                factory,
                target,
                hwnd,
                brush,
                stroke,
                writer,
                dpi,
                light: false,
                times: std::env::var_os("XUAN_PHASES").map(|_| DrawTimes::default()),
                fonts: HashMap::new(),
                layouts: TextCache::new(),
                textures: HashMap::new(),
                bytes: 0,
                budget: 80 * 1024 * 1024,
                clock: 0,
            })
        }
    }

    pub fn brand(&self, center: Point, size: f32) {
        let bounds =
            crate::geometry::rect(center.x - size * 0.5, center.y - size * 0.5, size, size)
                .snap(self.dpi);
        unsafe {
            self.target.DrawBitmap(
                &self.brand,
                Some(&raw(bounds)),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
    }

    pub fn resize(&mut self, w: u32, h: u32, dpi: f32) -> Result<()> {
        self.dpi = dpi;
        unsafe {
            self.target.SetDpi(96. * dpi, 96. * dpi);
            if let Some(hb) = &self.hwnd {
                hb.Resize(&D2D_SIZE_U {
                    width: w.max(1),
                    height: h.max(1),
                })?;
            }
        }
        Ok(())
    }
    pub fn begin(&mut self, c: u32, light: bool) {
        self.light = light;
        if let Some(times) = &mut self.times {
            *times = DrawTimes::default();
        }
        self.clock += 1;
        unsafe {
            self.target.BeginDraw();
            self.target.Clear(Some(&color(palette(c, self.light))));
        }
    }
    pub fn end(&mut self) -> Result<()> {
        let start = self.times.as_ref().map(|_| Instant::now());
        let result = unsafe { self.target.EndDraw(None, None) };
        if let (Some(times), Some(start)) = (&mut self.times, start) {
            times.present = start.elapsed();
        }
        result
    }
    pub fn textures_clear(&mut self) {
        self.textures.clear();
        self.bytes = 0;
    }
    pub fn prepare_view(
        &mut self,
        image: Option<(Key, &Frame)>,
        reference: Option<(Key, &Frame)>,
        grid: bool,
    ) {
        // Large surfaces are disposable. Never keep a previous 100% bitmap
        // alongside a different RAW conversion just because it was recent.
        let current = image.map(|(k, _)| k);
        let pinned = reference.map(|(k, _)| k);
        self.textures.retain(|k, t| {
            let keep = if grid {
                k.is_thumb()
            } else {
                k.level < Level::Fit || Some(*k) == current || Some(*k) == pinned
            };
            if !keep {
                self.bytes -= t.bytes;
            }
            keep
        });
        let large = image.map_or(0, |(_, f)| f.size());
        self.budget = if grid {
            80 * 1024 * 1024
        } else {
            (large + 20 * 1024 * 1024).max(64 * 1024 * 1024)
                + reference.map_or(0, |(_, f)| f.size())
        };
    }

    pub fn preload(&mut self, key: Key, frame: &Frame) {
        if key.level == Level::Fast
            && frame.size() <= 12 * 1024 * 1024
            && !self.textures.contains_key(&key)
        {
            self.texture(key, frame);
        }
    }

    pub fn texture_bytes(&self) -> usize {
        self.bytes
    }

    fn pen(&self, c: u32) -> &ID2D1SolidColorBrush {
        unsafe {
            self.brush.SetColor(&color(palette(c, self.light)));
        }
        &self.brush
    }
    pub fn clip(&self, r: Rect) {
        unsafe {
            self.target
                .PushAxisAlignedClip(&raw(r), D2D1_ANTIALIAS_MODE_ALIASED);
        }
    }
    pub fn unclip(&self) {
        unsafe {
            self.target.PopAxisAlignedClip();
        }
    }
    pub fn fill(&self, r: Rect, c: u32) {
        unsafe {
            self.target.FillRectangle(&raw(r), self.pen(c));
        }
    }
    pub fn rounded(&self, r: Rect, radius: f32, c: u32) {
        unsafe {
            self.target
                .FillRoundedRectangle(&round(r, radius), self.pen(c));
        }
    }
    pub fn outline(&self, r: Rect, radius: f32, c: u32, width: f32) {
        unsafe {
            self.target
                .DrawRoundedRectangle(&round(r, radius), self.pen(c), width, &self.stroke);
        }
    }
    pub fn circle(&self, p: Point, r: f32, c: u32) {
        unsafe {
            self.target.FillEllipse(
                &D2D1_ELLIPSE {
                    point: v(p.x, p.y),
                    radiusX: r,
                    radiusY: r,
                },
                self.pen(c),
            );
        }
    }
    pub fn ring(&self, p: Point, r: f32, c: u32, width: f32) {
        unsafe {
            self.target.DrawEllipse(
                &D2D1_ELLIPSE {
                    point: v(p.x, p.y),
                    radiusX: r,
                    radiusY: r,
                },
                self.pen(c),
                width,
                &self.stroke,
            );
        }
    }
    pub fn line(&self, a: Point, b: Point, c: u32, width: f32) {
        unsafe {
            self.target
                .DrawLine(v(a.x, a.y), v(b.x, b.y), self.pen(c), width, &self.stroke);
        }
    }
    pub fn polygon(&self, points: &[(f32, f32)], c: u32) {
        if points.len() < 3 {
            return;
        }
        unsafe {
            let Ok(geo) = self.factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = geo.Open() else {
                return;
            };
            sink.BeginFigure(v(points[0].0, points[0].1), D2D1_FIGURE_BEGIN_FILLED);
            for &(x, y) in &points[1..] {
                sink.AddLine(v(x, y));
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            if sink.Close().is_ok() {
                self.target.FillGeometry(&geo, self.pen(c), None);
            }
        }
    }

    fn format(&mut self, font: Font) -> Result<IDWriteTextFormat> {
        if let Some(f) = self.fonts.get(&font) {
            return Ok(f.clone());
        }
        unsafe {
            let family = if font.chinese {
                w!("Microsoft YaHei UI")
            } else if font.size >= 260 {
                w!("Segoe UI Variable Display")
            } else {
                w!("Segoe UI")
            };
            let weight = if font.bold {
                DWRITE_FONT_WEIGHT_SEMI_BOLD
            } else {
                DWRITE_FONT_WEIGHT_NORMAL
            };
            let f = self.writer.CreateTextFormat(
                family,
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                font.size as f32 / 10.,
                w!("zh-CN"),
            )?;
            f.SetTextAlignment(match font.align {
                Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            let ellipsis = self.writer.CreateEllipsisTrimmingSign(&f)?;
            f.SetTrimming(
                &DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                },
                &ellipsis,
            )?;
            self.fonts.insert(font, f.clone());
            Ok(f)
        }
    }

    pub fn text(&mut self, r: Rect, s: &str, size: f32, bold: bool, c: u32, align: Align) {
        if s.is_empty() || r.w < 2. || r.h < 2. {
            return;
        }
        let clock = self.times.as_ref().map(|_| Instant::now());
        let font = Font {
            size: (size * 10.) as u16,
            bold,
            align,
            chinese: s.chars().any(|v| matches!(v, '\u{3400}'..='\u{9fff}')),
        };
        let key = TextKey {
            text: s.to_owned(),
            font,
            w: r.w.to_bits(),
            h: r.h.to_bits(),
        };
        let layout = if let Some(l) = self.layouts.get(&key) {
            l.clone()
        } else {
            let Ok(f) = self.format(font) else {
                return;
            };
            let data: Vec<u16> = s.encode_utf16().collect();
            let Ok(l) = (unsafe { self.writer.CreateTextLayout(&data, &f, r.w, r.h) }) else {
                return;
            };
            self.layouts.insert(key, l.clone());
            l
        };
        unsafe {
            self.target.DrawTextLayout(
                v(r.x, r.y),
                &layout,
                self.pen(c),
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
            );
        }
        if let (Some(times), Some(clock)) = (&mut self.times, clock) {
            times.text += clock.elapsed();
        }
    }

    fn texture(&mut self, key: Key, f: &Frame) -> Option<ID2D1Bitmap> {
        if f.width == 0
            || f.height == 0
            || f.width > u32::MAX / 4
            || (f.width as usize * 4).checked_mul(f.height as usize)? != f.pixels.len()
        {
            return None;
        }
        if let Some(t) = self.textures.get_mut(&key) {
            t.stamp = self.clock;
            return Some(t.bmp.clone());
        }
        let start = self.times.as_ref().map(|_| Instant::now());
        let bytes = f.size();
        let mut reusable = None;
        while self.bytes + bytes > self.budget {
            let Some(old) = self
                .textures
                .iter()
                .min_by_key(|(_, t)| t.stamp)
                .map(|(k, _)| *k)
            else {
                break;
            };
            let removed = self.textures.remove(&old).unwrap();
            self.bytes -= removed.bytes;
            if removed.stamp < self.clock
                && removed.bytes == bytes
                && key.level == Level::Fast
                && old.level == Level::Fast
            {
                let dims = unsafe { removed.bmp.GetPixelSize() };
                if (dims.width, dims.height) == (f.width, f.height) {
                    reusable = Some(removed.bmp);
                }
            }
        }
        let props = D2D1_BITMAP_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: 96.,
            dpiY: 96.,
        };
        let bmp = unsafe {
            if let Some(bitmap) = reusable
                && bitmap
                    .CopyFromMemory(None, f.pixels.as_ptr().cast(), f.width * 4)
                    .is_ok()
            {
                bitmap
            } else {
                self.target
                    .CreateBitmap(
                        D2D_SIZE_U {
                            width: f.width,
                            height: f.height,
                        },
                        Some(f.pixels.as_ptr().cast()),
                        f.width * 4,
                        &props,
                    )
                    .ok()?
            }
        };
        self.bytes += bytes;
        if let (Some(times), Some(start)) = (&mut self.times, start) {
            times.transfer += start.elapsed();
            times.uploaded += bytes;
        }
        self.textures.insert(
            key,
            Texture {
                bmp: bmp.clone(),
                stamp: self.clock,
                bytes,
            },
        );
        Some(bmp)
    }

    pub fn image(&mut self, key: Key, f: &Frame, bounds: Rect, radius: f32, opacity: f32) -> bool {
        let Some(bmp) = self.texture(key, f) else {
            return false;
        };
        let clock = self.times.as_ref().map(|_| Instant::now());
        let (w, h) = f.oriented();
        let dst = if radius > 0. {
            bounds.cover(w as f32, h as f32)
        } else {
            bounds.snap(self.dpi)
        };
        let matrix = orientation(f.info.orientation, f.width as f32, f.height as f32)
            * Matrix3x2::scale(dst.w / w as f32, dst.h / h as f32)
            * Matrix3x2::translation(dst.x, dst.y);
        unsafe {
            if radius > 0. {
                let props = D2D1_BRUSH_PROPERTIES {
                    opacity,
                    transform: matrix,
                };
                let Ok(brush) = self.target.CreateBitmapBrush(&bmp, None, Some(&props)) else {
                    return false;
                };
                self.target
                    .FillRoundedRectangle(&round(bounds, radius), &brush);
            } else {
                self.target.SetTransform(&matrix);
                // Four bilinear taps reduce aliasing when viewing a large
                // sensor image at a small fraction of its native size.
                if dst.w * self.dpi < w as f32 * 0.72
                    && let Ok(ctx) = self.target.cast::<ID2D1DeviceContext>()
                {
                    ctx.DrawBitmap(
                        &bmp,
                        None,
                        opacity,
                        D2D1_INTERPOLATION_MODE_MULTI_SAMPLE_LINEAR,
                        None,
                        None,
                    );
                } else {
                    self.target.DrawBitmap(
                        &bmp,
                        None,
                        opacity,
                        D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                        None,
                    );
                }
                self.target.SetTransform(&Matrix3x2::identity());
            }
        }
        if let (Some(times), Some(clock)) = (&mut self.times, clock) {
            times.images += clock.elapsed();
        }
        true
    }
}

fn orientation(code: u16, w: f32, h: f32) -> Matrix3x2 {
    let [a, b, c, d, x, y] = match code {
        2 => [-1., 0., 0., 1., w, 0.],
        3 => [-1., 0., 0., -1., w, h],
        4 => [1., 0., 0., -1., 0., h],
        5 => [0., 1., 1., 0., 0., 0.],
        6 => [0., 1., -1., 0., h, 0.],
        7 => [0., -1., -1., 0., h, w],
        8 => [0., -1., 1., 0., 0., w],
        _ => [1., 0., 0., 1., 0., 0.],
    };
    Matrix3x2 {
        M11: a,
        M12: b,
        M21: c,
        M22: d,
        M31: x,
        M32: y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paging_keeps_reused_labels_and_evicts_old_counters_individually() {
        let mut cache = TextCache::new();
        let key = |text: String| TextKey {
            text,
            font: Font {
                size: 120,
                bold: false,
                align: Align::Left,
                chinese: false,
            },
            w: 80,
            h: 24,
        };
        let label = key("Toolbar".to_owned());
        cache.insert(label.clone(), 0);
        for i in 1..=LAYOUT_LIMIT * 4 {
            assert_eq!(cache.get(&label), Some(&0));
            cache.insert(key(i.to_string()), i);
            assert_eq!(cache.entries.len(), (i + 1).min(LAYOUT_LIMIT));
        }
        assert!(cache.get(&key("1".to_owned())).is_none());
        assert!(cache.get(&label).is_some());
        assert_eq!(cache.order.len(), LAYOUT_LIMIT);
    }

    #[test]
    fn exif_orientation_fits_positive_bounds() {
        for o in 1..=8 {
            let m = orientation(o, 600., 400.);
            let size = if o <= 4 { (600., 400.) } else { (400., 600.) };
            let mut points = vec![];
            for (x, y) in [(0., 0.), (600., 0.), (0., 400.), (600., 400.)] {
                points.push((m.M11 * x + m.M21 * y + m.M31, m.M12 * x + m.M22 * y + m.M32));
            }
            for corner in [(0., 0.), (size.0, 0.), (0., size.1), size] {
                assert!(points.contains(&corner));
            }
        }
    }
}
