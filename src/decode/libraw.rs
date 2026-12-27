//! Optional C API bridge to the exact x64 LibRaw build staged by
//! tools/prepare-libraw.ps1. Only an explicit sensor request or a RAW with
//! no usable preview reaches this path. No module search in photo folders.
use super::{Asset, Frame, Info, Level, Source};
use std::{
    ffi::c_void,
    fs::OpenOptions,
    io::Read,
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};
use windows::{
    Win32::{
        Foundation::FreeLibrary,
        Security::Cryptography::{BCRYPT_SHA256_ALGORITHM, CryptHashCertificate2},
        System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
    },
    core::{HSTRING, PCSTR},
};

const DLL_HASH: [u8; 32] = [
    0x2c, 0x4d, 0xf3, 0x6d, 0x90, 0x11, 0x26, 0x7f, 0xd3, 0xff, 0xd5, 0xc2, 0x3e, 0x80, 0xd6, 0x9d,
    0x5f, 0x42, 0xc3, 0xd5, 0x03, 0xf0, 0x3a, 0xc0, 0x24, 0x48, 0xf5, 0xc8, 0xa7, 0xfe, 0x0f, 0xa2,
];

type Handle = *mut c_void;
type Progress = unsafe extern "C" fn(*mut c_void, i32, i32, i32) -> i32;
#[repr(C)]
struct Bitmap {
    kind: i32,
    height: u16,
    width: u16,
    colors: u16,
    bits: u16,
    size: u32,
    // libraw_processed_image_t::data[] follows this 16 byte header
}
const _: () = assert!(std::mem::size_of::<Bitmap>() == 16);

macro_rules! bindings{
    ($($name:ident : $ty:ty),+ $(,)?)=>{
        struct Api{$($name:$ty),+}
        impl Api{
            fn open()->Option<Self>{
                let path=std::env::current_exe().ok()?.parent()?.join("Xuan.LibRaw.dll");
                // Hold a read-only share until LoadLibrary completes. Validate
                // the bytes before trusting the ABI and restrict dependencies.
                let mut f=OpenOptions::new().read(true).share_mode(1).open(&path).ok()?;
                if f.metadata().ok()?.len()!=1_154_048{return None}
                let mut bytes=Vec::new();
                f.read_to_end(&mut bytes).ok()?;
                let mut hash=[0;32];
                let mut len=32;
                unsafe {CryptHashCertificate2(BCRYPT_SHA256_ALGORITHM,0,None,Some(&bytes),Some(hash.as_mut_ptr()),&mut len).ok()?;}
                if hash!=DLL_HASH||len!=32{return None}
                let module=unsafe{LoadLibraryExW(&HSTRING::from(path.as_os_str()),None,LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?};
                // A successful module stays loaded for the lifetime of the process.
                // Types below match the pinned x64 C headers exactly.
                let api=(||Some(Self{
                    $($name:unsafe{std::mem::transmute::<unsafe extern "system" fn()->isize,$ty>(
                        GetProcAddress(module,PCSTR(concat!("libraw_",stringify!($name),"\0").as_ptr()))?
                    )}),+
                }))();
                if api.is_none(){unsafe{let _=FreeLibrary(module);}}
                api
            }
        }
    }
}
bindings! {
    init:unsafe extern "C" fn(u32)->Handle,
    close:unsafe extern "C" fn(Handle),
    open_wfile:unsafe extern "C" fn(Handle,*const u16)->i32,
    set_progress_handler:unsafe extern "C" fn(Handle,Progress,*mut c_void),
    get_raw_height:unsafe extern "C" fn(Handle)->i32,
    get_raw_width:unsafe extern "C" fn(Handle)->i32,
    get_cam_mul:unsafe extern "C" fn(Handle,i32)->f32,
    set_user_mul:unsafe extern "C" fn(Handle,i32,f32),
    set_output_bps:unsafe extern "C" fn(Handle,i32),
    set_output_color:unsafe extern "C" fn(Handle,i32),
    set_demosaic:unsafe extern "C" fn(Handle,i32),
    unpack:unsafe extern "C" fn(Handle)->i32,
    dcraw_process:unsafe extern "C" fn(Handle)->i32,
    dcraw_make_mem_image:unsafe extern "C" fn(Handle,*mut i32)->*mut Bitmap,
    dcraw_clear_mem:unsafe extern "C" fn(*mut Bitmap),
}

unsafe extern "C" fn interrupted(flag: *mut c_void, _stage: i32, _i: i32, _n: i32) -> i32 {
    // The flag outlives every synchronous callback, including cleanup.
    i32::from(unsafe { &*flag.cast::<AtomicBool>() }.load(Ordering::Relaxed))
}
struct Session<'a>(&'a Api, Handle);
impl Drop for Session<'_> {
    fn drop(&mut self) {
        unsafe { (self.0.close)(self.1) }
    }
}
struct Output<'a>(&'a Api, *mut Bitmap);
impl Drop for Output<'_> {
    fn drop(&mut self) {
        unsafe { (self.0.dcraw_clear_mem)(self.1) }
    }
}
pub(super) fn decode(
    asset: &Asset,
    mut info: Info,
    level: Level,
    cancel: &AtomicBool,
) -> Option<Frame> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    static BUDGET: Mutex<()> = Mutex::new(());
    if cancel.load(Ordering::Relaxed) || asset.len > 1024 * 1024 * 1024 {
        return None;
    }
    let api = API.get_or_init(Api::open).as_ref()?;
    // At most one sensor pipeline at a time, even if a directory contains
    // many DNGs without a usable preview. Normal preview jobs do not wait.
    let _permit = BUDGET.lock().ok()?;
    if cancel.load(Ordering::Relaxed) {
        return None;
    }
    let path: Vec<_> = asset.path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: callbacks have no shared mutable state, all pointers come from
    // the verified library and remain under their own C allocator's RAII guard.
    unsafe {
        let ctx = (api.init)(2);
        if ctx.is_null() {
            return None;
        }
        let _session = Session(api, ctx);
        (api.set_progress_handler)(
            ctx,
            interrupted,
            std::ptr::from_ref(cancel).cast_mut().cast(),
        );
        if (api.open_wfile)(ctx, path.as_ptr()) != 0 {
            return None;
        }
        let width = (api.get_raw_width)(ctx);
        let height = (api.get_raw_height)(ctx);
        if width < 1 || height < 1 || i64::from(width) * i64::from(height) > 105_000_000 {
            return None;
        }
        (api.set_output_bps)(ctx, 8);
        (api.set_output_color)(ctx, 1);
        (api.set_demosaic)(ctx, if level == Level::Sensor { 3 } else { 0 });
        if cancel.load(Ordering::Relaxed) || (api.unpack)(ctx) != 0 {
            return None;
        }
        let mut gains = [0.; 4];
        for (i, g) in gains.iter_mut().enumerate() {
            *g = (api.get_cam_mul)(ctx, i as i32);
        }
        if gains[..3].iter().all(|&g| g.is_finite() && g > 0.) {
            if !gains[3].is_finite() || gains[3] <= 0. {
                gains[3] = gains[1]
            }
            for (i, g) in gains.into_iter().enumerate() {
                (api.set_user_mul)(ctx, i as i32, g);
            }
        }
        if cancel.load(Ordering::Relaxed)
            || (api.dcraw_process)(ctx) != 0
            || cancel.load(Ordering::Relaxed)
        {
            return None;
        }
        let mut err = 0;
        let data = (api.dcraw_make_mem_image)(ctx, &mut err);
        if data.is_null() {
            return None;
        }
        let _buffer = Output(api, data);
        let b = &*data;
        let (w, h, n) = (b.width as usize, b.height as usize, b.colors as usize);
        if err != 0
            || b.kind != 2
            || b.bits != 8
            || !matches!(n, 1 | 3)
            || w == 0
            || h == 0
            || w * h > 105_000_000
            || w * h * n != b.size as usize
        {
            return None;
        }
        let src = std::slice::from_raw_parts(data.add(1).cast::<u8>(), b.size as usize);
        let longest = w.max(h);
        let limit = (level.target() as usize).min(16384);
        let step = if level == Level::Fast {
            (longest / limit).max(1)
        } else {
            longest.div_ceil(limit)
        };
        let (dw, dh) = (w.div_ceil(step), h.div_ceil(step));
        let mut pixels = vec![255; dw * dh * 4];
        for (row, out) in pixels.chunks_exact_mut(dw * 4).enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let input = &src[row * step * w * n..];
            for (i, px) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let k = i * step * n;
                px[0] = input[k + n - 1];
                px[1] = input[k + n / 2];
                px[2] = input[k];
            }
        }
        // dcraw_make_mem_image already applied camera orientation.
        info.width = w as u32;
        info.height = h as u32;
        info.orientation = 1;
        info.adobe_rgb = false;
        Some(Frame {
            pixels,
            width: dw as u32,
            height: dh as u32,
            preview_size: (info.width, info.height),
            info,
            source: Source::LibRaw,
        })
    }
}
