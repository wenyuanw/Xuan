//! WIC instances stay on the thread that owns their COM apartment. Only owned
//! pixel buffers cross threads. Orientation is applied by D2D, without a copy.
mod libraw;
mod screen;
use crate::{
    catalog::{Asset, Kind, Photo},
    metadata::{Index, Info},
};
#[cfg(feature = "disk-bench")]
pub use screen::disk_counts;
pub(crate) use screen::{ReadPolicy, Screen};
use std::{
    fs::File,
    path::Path,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};
use windows::{
    Win32::{Foundation::GENERIC_READ, Graphics::Imaging::*, System::Com::*},
    core::{HSTRING, Interface},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Level {
    Strip,
    Grid,
    GridFine,
    Fast,
    Fit,
    Full,
    Sensor,
    SystemRaw,
}

impl Level {
    pub fn is_raw(self) -> bool {
        matches!(self, Self::Sensor | Self::SystemRaw)
    }

    fn target(self) -> u32 {
        match self {
            Self::Strip => 200,
            Self::Grid => 400,
            Self::GridFine => 768,
            Self::Fast => 1540,
            Self::Fit => 3000,
            Self::Full | Self::Sensor | Self::SystemRaw => u32::MAX,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Source {
    Embedded,
    Sensor,
    LibRaw,
    Native,
    Companion,
    Thumbnail,
}

#[derive(Debug)]
pub struct Frame {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub info: Info,
    pub source: Source,
    pub preview_size: (u32, u32),
}

impl Frame {
    pub fn oriented(&self) -> (u32, u32) {
        if (5..=8).contains(&self.info.orientation) {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        }
    }
    pub fn size(&self) -> usize {
        self.pixels.len()
    }
}

pub struct Apartment(std::marker::PhantomData<std::rc::Rc<()>>);

impl Apartment {
    pub fn new(model: COINIT) -> windows::core::Result<Self> {
        unsafe {
            CoInitializeEx(None, model | COINIT_DISABLE_OLE1DDE).ok()?;
        }
        Ok(Self(std::marker::PhantomData))
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

pub struct Decoder {
    factory: IWICImagingFactory,
    head: Vec<u8>,
    body: Vec<u8>,
    _com: Apartment,
}

type Result<T> = std::result::Result<T, String>;

impl Decoder {
    pub fn new() -> windows::core::Result<Self> {
        let com = Apartment::new(COINIT_MULTITHREADED)?;
        let factory =
            unsafe { CoCreateInstance(&CLSID_WICImagingFactory2, None, CLSCTX_INPROC_SERVER)? };
        Ok(Self {
            factory,
            head: Vec::new(),
            body: Vec::new(),
            _com: com,
        })
    }

    pub fn decode(&mut self, photo: &Photo, jpg: bool, level: Level) -> Result<Frame> {
        if level.is_raw() {
            return self.load(&photo.primary, level);
        }
        let asset = photo.source(jpg);
        let result = self.load(asset, level);
        if !jpg && let Some(other) = &photo.jpeg {
            if asset.path == other.path {
                return result.map(|mut f| {
                    f.source = Source::Companion;
                    f
                });
            }
            if result.is_err() {
                return self.load(other, level).map(|mut f| {
                    f.source = Source::Companion;
                    f
                });
            }
        }
        result
    }

    pub fn load(&mut self, asset: &Asset, level: Level) -> Result<Frame> {
        self.load_until(asset, level, &AtomicBool::new(false))
    }

    pub(crate) fn measurement(
        &mut self,
        p: &Photo,
        level: Level,
        cancel: &AtomicBool,
    ) -> Result<Frame> {
        self.read(&p.primary, level, cancel, false).or_else(|e| {
            if let Some(jpeg) = &p.jpeg {
                self.read(jpeg, level, cancel, false)
            } else {
                Err(e)
            }
        })
    }
    pub(crate) fn load_until(
        &mut self,
        asset: &Asset,
        level: Level,
        cancel: &AtomicBool,
    ) -> Result<Frame> {
        self.read(asset, level, cancel, true)
    }
    fn read(
        &mut self,
        asset: &Asset,
        level: Level,
        cancel: &AtomicBool,
        rescue: bool,
    ) -> Result<Frame> {
        if cancel.load(Ordering::Relaxed) {
            return Err("已取消".into());
        }
        if asset.len == 0 {
            return Err("文件为空（0 字节）".to_owned());
        }
        let grid = matches!(level, Level::Grid | Level::GridFine);
        let mut open = File::options();
        open.read(true);
        if grid && asset.kind == Kind::Arw {
            // We read only the embedded preview of each file. Avoid speculative
            // read-ahead into sensor data without bypassing the system cache.
            use std::os::windows::fs::OpenOptionsExt;
            use windows::Win32::Storage::FileSystem::FILE_FLAG_RANDOM_ACCESS;
            open.custom_flags(FILE_FLAG_RANDOM_ACCESS.0);
        }
        let mut file = open.open(&asset.path).map_err(|e| e.to_string())?;
        let mut index = Index::read_preview(&mut file, asset, &mut self.head, grid)
            .map_err(|e| e.to_string())?;
        let raw = asset.kind.raw();
        if level.is_raw() {
            if !raw || self.head.starts_with(b"\xff\xd8") {
                return Err("此文件不是 RAW 照片".into());
            }
            if level == Level::Sensor && asset.kind == Kind::Arw && index.info.camera == "ILCE-6700"
            {
                // Optional low-resolution luminance reference only. A missing
                // preview cannot prevent decoding the actual Bayer samples.
                let reference = index
                    .pick(false)
                    .filter(|p| !p.thumbnail && p.len <= 4 * 1024 * 1024)
                    .and_then(|p| p.bytes(&mut file, &self.head, &mut self.body).ok())
                    .and_then(|bytes| {
                        Self::embedded(&self.factory, bytes, Level::Grid, index.info.clone()).ok()
                    });
                if let Some(frame) = crate::sony::decode(
                    &mut file,
                    &self.head,
                    asset.len,
                    index.info.clone(),
                    reference.as_ref(),
                    cancel,
                ) {
                    return Ok(frame);
                }
            }
            // An interrupted native decode must not trigger a slow WIC retry.
            if cancel.load(Ordering::Relaxed) {
                return Err("已取消".into());
            }
            if level == Level::Sensor
                && let Some(frame) = libraw::decode(asset, index.info.clone(), level, cancel)
            {
                return Ok(frame);
            }
            if cancel.load(Ordering::Relaxed) {
                return Err("已取消".into());
            }
            // The WIC RAW codec has already applied its own output transform.
            // Do not apply the camera's embedded JPEG profile to it again.
            index.info.adobe_rgb = false;
            let expected = index.info.width.max(index.info.height);
            let frame = self.decode_path(&asset.path, level, index.info)?;
            if frame.width.max(frame.height) < (expected / 2).max(480) {
                return Err("系统解码器只返回了缩略图".into());
            }
            return Ok(frame);
        }
        if raw || (asset.kind == Kind::Jpeg && level <= Level::Fast) {
            let large = level >= Level::Fit;
            if let Some(preview) = index.pick(large)
                && (!preview.thumbnail || level == Level::Strip)
                && let Ok(bytes) = preview.bytes(&mut file, &self.head, &mut self.body)
                && bytes.starts_with(b"\xff\xd8")
                && let Ok(frame) = Self::embedded(&self.factory, bytes, level, index.info.clone())
            {
                return Ok(frame);
            }
        }
        if raw && !rescue {
            return Err("无可供分析的内嵌预览".into());
        }
        if raw {
            // A third-party RAW decoder can already have converted to sRGB.
            index.info.adobe_rgb = false;
        }
        let frame = self.decode_path(&asset.path, level, index.info.clone());
        if raw
            && (frame.is_err()
                || (level >= Level::Fast
                    && frame.as_ref().is_ok_and(|f| f.width.max(f.height) < 640)))
            && let Some(decoded) = libraw::decode(asset, index.info, level, cancel)
        {
            return Ok(decoded);
        }
        frame.map_err(|e| {
            if raw {
                format!("找不到可用的 RAW 预览 · {e}")
            } else {
                format!("无法解码图像 · {e}")
            }
        })
    }

    pub(crate) fn cached_thumbnail(&self, data: &[u8], info: Info) -> Option<Frame> {
        if !data.starts_with(b"\xff\xd8") {
            return None;
        }
        let size = Index::parse(data, data.len() as u64).info;
        if size.width == 0 || size.height == 0 || size.width.max(size.height) > 850 {
            return None;
        }
        let mut f = Self::embedded(&self.factory, data, Level::GridFine, info).ok()?;
        f.source = Source::Thumbnail;
        Some(f)
    }

    fn embedded(
        factory: &IWICImagingFactory,
        bytes: &[u8],
        level: Level,
        info: Info,
    ) -> Result<Frame> {
        // IWICStream borrows the buffer. The decoder, frame and stream are all
        // released here before this slice (or the worker's scratch space) is reused.
        unsafe {
            let stream = factory.CreateStream().map_err(err)?;
            stream.InitializeFromMemory(bytes).map_err(err)?;
            let decoder = factory
                .CreateDecoderFromStream(&stream, std::ptr::null(), WICDecodeMetadataCacheOnDemand)
                .map_err(err)?;
            let frame = decoder.GetFrame(0).map_err(err)?;
            Self::pixels(factory, &frame, level, info, Source::Embedded)
        }
    }

    fn decode_path(&self, path: &Path, level: Level, info: Info) -> Result<Frame> {
        unsafe {
            let decoder = self
                .factory
                .CreateDecoderFromFilename(
                    &HSTRING::from(path.as_os_str()),
                    None,
                    GENERIC_READ,
                    WICDecodeMetadataCacheOnDemand,
                )
                .map_err(err)?;
            let frame = decoder.GetFrame(0).map_err(err)?;
            Self::pixels(&self.factory, &frame, level, info, Source::Native)
        }
    }

    fn pixels(
        factory: &IWICImagingFactory,
        frame: &IWICBitmapFrameDecode,
        level: Level,
        mut info: Info,
        source: Source,
    ) -> Result<Frame> {
        let (mut w, mut h) = (0, 0);
        unsafe { frame.GetSize(&mut w, &mut h).map_err(err)? };
        if w == 0 || h == 0 || w > 65536 || h > 65536 || w as u64 * h as u64 > 250_000_000 {
            return Err("图像尺寸无效或过大".to_owned());
        }
        if source == Source::Native
            || info.width == 0
            || info.height == 0
            || info.width > 65536
            || info.height > 65536
        {
            info.width = w;
            info.height = h;
        }
        let mut target = level.target().min(w.max(h));
        // Bound one bitmap to a size supported by the usual Direct2D feature level.
        target = target.min(16_384);
        if level >= Level::Full && w as u64 * h as u64 > 85_000_000 {
            target = target.min(8192);
        }
        let scale = target as f64 / w.max(h) as f64;
        let desired = (
            ((w as f64 * scale).ceil() as u32).max(1),
            ((h as f64 * scale).ceil() as u32).max(1),
        );
        let (dw, dh, mut pixels) = unsafe {
            let mut size = desired;
            // WIC exposes lossless access to the JPEG decoder's native 1/2,
            // 1/4 and 1/8 IDCT outputs. Avoid resizing a full 26 MP bitmap.
            if let Ok(t) = frame.cast::<IWICBitmapSourceTransform>()
                && t.GetClosestSize(&mut size.0, &mut size.1).is_ok()
                && size.0 > 0
                && size.1 > 0
                && size.0 <= w
                && size.1 <= h
                && size.0.max(size.1)
                    <= if level < Level::Fast {
                        // Keep the thumbnail cache predictable even when a camera
                        // only offers a much larger native 1/8 scale.
                        target + target / 10
                    } else {
                        target.saturating_mul(2).min(16384)
                    }
                && size.0 as u64 * size.1 as u64 <= 85_000_000
            {
                let mut fmt = GUID_WICPixelFormat32bppPBGRA;
                let mut direct = None;
                if t.GetClosestPixelFormat(&mut fmt).is_ok()
                    && (fmt == GUID_WICPixelFormat32bppPBGRA
                        || fmt == GUID_WICPixelFormat32bppBGRA
                        || fmt == GUID_WICPixelFormat32bppBGR)
                {
                    let mut buf = vec![0; size.0 as usize * size.1 as usize * 4];
                    if t.CopyPixels(
                        std::ptr::null(),
                        size.0,
                        size.1,
                        &fmt,
                        WICBitmapTransformRotate0,
                        size.0 * 4,
                        &mut buf,
                    )
                    .is_ok()
                    {
                        direct = Some((size.0, size.1, buf));
                    }
                }
                if let Some(d) = direct {
                    d
                } else {
                    Self::converted(factory, frame, (w, h), size)?
                }
            } else {
                Self::converted(factory, frame, (w, h), desired)?
            }
        };
        if info.adobe_rgb {
            to_srgb(&mut pixels);
        }
        Ok(Frame {
            pixels,
            width: dw,
            height: dh,
            info,
            source,
            preview_size: (w, h),
        })
    }

    fn converted(
        factory: &IWICImagingFactory,
        frame: &IWICBitmapFrameDecode,
        original: (u32, u32),
        size: (u32, u32),
    ) -> Result<(u32, u32, Vec<u8>)> {
        let (w, h) = size;
        unsafe {
            let source: IWICBitmapSource = if size == original {
                frame.cast().map_err(err)?
            } else {
                let scaler = factory.CreateBitmapScaler().map_err(err)?;
                scaler
                    .Initialize(frame, w, h, WICBitmapInterpolationModeLinear)
                    .map_err(err)?;
                scaler.cast().map_err(err)?
            };
            let output =
                WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &source).map_err(err)?;
            let mut buf = vec![0; w as usize * h as usize * 4];
            output
                .CopyPixels(std::ptr::null(), w * 4, &mut buf)
                .map_err(err)?;
            Ok((w, h, buf))
        }
    }
}

fn err(e: windows::core::Error) -> String {
    e.to_string()
}

// Both colour spaces have a D65 white point. Each Adobe RGB -> sRGB output
// depends on at most two channels, so the full 8-bit transform fits in 129 KiB.
struct Tables {
    red: Vec<u8>,
    green: [u8; 256],
    blue: Vec<u8>,
}

fn to_srgb(bgra: &mut [u8]) {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    let t = TABLES.get_or_init(|| {
        fn encode(x: f64) -> u8 {
            let y = if x < 0.0031308 {
                12.92 * x
            } else {
                1.055 * x.powf(1.0 / 2.4) - 0.055
            };
            (y * 255.).round() as u8
        }
        let linear: [f64; 256] = std::array::from_fn(|i| (i as f64 / 255.).powf(563. / 256.));
        let green = linear.map(encode);
        let mut red = Vec::with_capacity(65536);
        let mut blue = Vec::with_capacity(65536);
        for g in linear {
            for c in linear {
                red.push(encode(1.398355 * c - 0.398355 * g));
                blue.push(encode(1.042929 * c - 0.042929 * g));
            }
        }
        Tables { red, green, blue }
    });
    for pixel in bgra.as_chunks_mut::<4>().0 {
        let g = pixel[1] as usize;
        pixel[0] = t.blue[g * 256 + pixel[0] as usize];
        pixel[1] = t.green[g];
        pixel[2] = t.red[g * 256 + pixel[2] as usize];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn d65_neutral_axis_is_preserved() {
        let mut ramp: Vec<_> = (0u8..=255).flat_map(|c| [c, c, c, 255]).collect();
        to_srgb(&mut ramp);
        for p in ramp.as_chunks::<4>().0 {
            assert_eq!(p[0], p[1]);
            assert_eq!(p[1], p[2]);
        }
        assert_eq!(ramp[0], 0);
        assert_eq!(ramp[1020], 255);
    }
}
