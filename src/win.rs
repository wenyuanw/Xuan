//! The window procedure borrows application state only for local updates.
//! Modal Shell UI, placement changes and capture are handled after that borrow
//! ends, since each can enter a nested Win32 message loop.
use crate::app::{App, Effect};
use std::{
    cell::RefCell,
    ffi::OsString,
    fs::File,
    io::Write,
    mem::size_of,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    time::Duration,
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{
            Com::*,
            LibraryLoader::GetModuleHandleW,
            Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
            Threading::INFINITE,
        },
        UI::{
            Controls::WM_MOUSELEAVE,
            HiDpi::*,
            Input::{
                Ime::{HIMC, ImmAssociateContext},
                KeyboardAndMouse::*,
            },
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
    core::{Error, HSTRING, PCWSTR, Result, w},
};
use xuan::{
    decode::Apartment,
    geometry::{Point, pt},
    loader::Key,
    model::Action,
    store::Theme,
};

pub const WM_READY: u32 = WM_APP + 1;
pub const WM_IO: u32 = WM_APP + 2;
pub const WM_DEVICE_READY: u32 = WM_APP + 3;

thread_local! {
    static APP:RefCell<Option<App>>=const {RefCell::new(None)};
    static PLACEMENT:RefCell<Option<(isize,WINDOWPLACEMENT)>>=const {RefCell::new(None)};
}

fn with<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

pub fn wake(window: usize, msg: u32) {
    unsafe {
        let _ = PostMessageW(Some(HWND(window as *mut _)), msg, WPARAM(0), LPARAM(0));
    }
}
pub fn title(hwnd: HWND, folder: &str) {
    unsafe {
        let _ = SetWindowTextW(hwnd, &HSTRING::from(format!("{folder}  ·  Xuan")));
    }
}
pub fn message(hwnd: Option<HWND>, text: &str) {
    unsafe {
        MessageBoxW(
            hwnd,
            &HSTRING::from(text),
            w!("Xuan"),
            MB_OK | MB_ICONWARNING,
        );
    }
}

pub fn animations_enabled() -> bool {
    let mut enabled = 1_i32;
    // This SPI query returns a Win32 BOOL in the caller-owned buffer.
    let result = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(std::ptr::from_mut(&mut enabled).cast()),
            Default::default(),
        )
    };
    result.is_err() || enabled != 0
}

pub fn system_light() -> bool {
    let mut value = 1u32;
    let mut len = 4u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut value as *mut u32).cast()),
            Some(&mut len),
        )
    };
    result.is_err() || value != 0
}

pub fn update_theme(hwnd: HWND, theme: Theme) -> bool {
    let light = match theme {
        Theme::System => system_light(),
        Theme::Light => true,
        Theme::Dark => false,
    };
    let dark = u32::from(!light);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const u32).cast(),
            4,
        );
    }
    light
}

pub fn uptime() -> Duration {
    static EPOCH: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    EPOCH.get_or_init(std::time::Instant::now).elapsed()
}
pub fn run() -> Result<()> {
    uptime();
    let _com = Apartment::new(COINIT_APARTMENTTHREADED)?;
    unsafe {
        let module: HINSTANCE = GetModuleHandleW(None)?.into();
        let cls = w!("Xuan.NativePhotoBrowser");
        let icon = |metric| -> Result<HICON> {
            let size = GetSystemMetrics(metric);
            let h = LoadImageW(
                Some(module),
                PCWSTR(1usize as _),
                IMAGE_ICON,
                size,
                size,
                LR_SHARED,
            )?;
            Ok(HICON(h.0))
        };
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS | CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: module,
            hIcon: icon(SM_CXICON)?,
            hIconSm: icon(SM_CXSMICON)?,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: cls,
            ..Default::default()
        };
        if RegisterClassExW(&wc) == 0 {
            return Err(Error::from_thread());
        }
        let dpi = GetDpiForSystem().max(96) as f32 / 96.;
        let area = monitor(None).rcWork;
        let aw = area.right - area.left;
        let ah = area.bottom - area.top;
        let ww = ((1460. * dpi) as i32).min((aw as f32 * 0.91) as i32);
        let wh = ((920. * dpi) as i32).min((ah as f32 * 0.91) as i32);
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            cls,
            w!("Xuan"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            area.left + (aw - ww) / 2,
            area.top + (ah - wh) / 2,
            ww,
            wh,
            None,
            None,
            Some(module),
            None,
        )?;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&DWMWCP_ROUND as *const DWM_WINDOW_CORNER_PREFERENCE).cast(),
            4,
        );
        // This window has no text fields. Keep letter shortcuts usable with
        // a Chinese input method, without touching the file picker's IME.
        let _ = ImmAssociateContext(hwnd, HIMC::default());
        DragAcceptFiles(hwnd, true);
        let path = std::env::args_os().skip(1).map(PathBuf::from).collect();
        let app = App::new(hwnd, path);
        let maximized = app.m.prefs.maximized;
        APP.with(|cell| *cell.borrow_mut() = Some(app));
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED | SWP_NOACTIVATE,
        );
        let _ = ShowWindow(
            hwnd,
            if maximized {
                SW_MAXIMIZE
            } else {
                SW_SHOWNORMAL
            },
        );
        update_size(hwnd);
        let _ = UpdateWindow(hwnd);
        let mut msg = MSG::default();
        loop {
            if let Some(timer) = with(|app| app.motion_timer()).flatten() {
                // Do not keep an App borrow across a Win32 wait or message
                // dispatch. The UI thread alone owns and closes the handle.
                match MsgWaitForMultipleObjectsEx(
                    Some(&[timer]),
                    INFINITE,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                ) {
                    WAIT_OBJECT_0 => {
                        with(App::motion_tick);
                        continue;
                    }
                    WAIT_FAILED => {
                        with(App::fallback_timer);
                        continue;
                    }
                    _ => {}
                }
                // A sent (nonqueued) message can start or stop playback
                // without leaving anything in the queue for GetMessage.
                if !PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    continue;
                }
                if msg.message == WM_QUIT {
                    break;
                }
            } else {
                match GetMessageW(&mut msg, None, 0, 0).0 {
                    0 => break,
                    -1 => return Err(Error::from_thread()),
                    _ => {}
                }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        APP.with(|cell| {
            cell.borrow_mut().take();
        });
        Ok(())
    }
}

fn monitor(hwnd: Option<HWND>) -> MONITORINFO {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let m = if let Some(h) = hwnd {
            MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST)
        } else {
            MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY)
        };
        let _ = GetMonitorInfoW(m, &mut info);
    }
    info
}
fn update_size(hwnd: HWND) {
    unsafe {
        let mut rect = RECT::default();
        if GetClientRect(hwnd, &mut rect).is_ok() && !IsIconic(hwnd).as_bool() {
            let scale = (GetDpiForWindow(hwnd) as f32 / 96.).max(1.);
            let maximized = IsZoomed(hwnd).as_bool();
            with(|app| {
                app.resize(
                    rect.right.max(0) as u32,
                    rect.bottom.max(0) as u32,
                    scale,
                    maximized,
                )
            });
        }
    }
}
fn point(l: LPARAM) -> POINT {
    POINT {
        x: l.0 as i16 as i32,
        y: (l.0 >> 16) as i16 as i32,
    }
}
fn client(hwnd: HWND, l: LPARAM, screen: bool) -> Point {
    let mut p = point(l);
    unsafe {
        if screen {
            let _ = ScreenToClient(hwnd, &mut p);
        }
        let dpi = (GetDpiForWindow(hwnd) as f32 / 96.).max(1.);
        pt(p.x as f32 / dpi, p.y as f32 / dpi)
    }
}
fn nonclient(hwnd: HWND, p: Point) -> u32 {
    with(|app| {
        if app.m.full
            || app.m.busy.is_some()
            || !matches!(
                app.m.modal,
                xuan::model::Modal::None | xuan::model::Modal::Duplicates
            )
        {
            return HTCLIENT;
        }
        if !unsafe { IsZoomed(hwnd) }.as_bool() {
            let left = p.x < 6.;
            let top = p.y < 5.;
            let right = p.x > app.m.size.x - 6.;
            let bottom = p.y > app.m.size.y - 6.;
            let edge = match (left, top, right, bottom) {
                (true, true, _, _) => HTTOPLEFT,
                (_, true, true, _) => HTTOPRIGHT,
                (true, _, _, true) => HTBOTTOMLEFT,
                (_, _, true, true) => HTBOTTOMRIGHT,
                (true, _, _, _) => HTLEFT,
                (_, true, _, _) => HTTOP,
                (_, _, true, _) => HTRIGHT,
                (_, _, _, true) => HTBOTTOM,
                _ => 0,
            };
            if edge != 0 {
                return edge;
            }
        }
        if app.hit(p) == Action::Header {
            HTCAPTION
        } else {
            HTCLIENT
        }
    })
    .unwrap_or(HTCLIENT)
}

fn fullscreen(hwnd: HWND, enter: bool) {
    unsafe {
        if enter {
            let mut placement = WINDOWPLACEMENT {
                length: size_of::<WINDOWPLACEMENT>() as u32,
                ..Default::default()
            };
            if GetWindowPlacement(hwnd, &mut placement).is_err() {
                return;
            }
            let style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            PLACEMENT.with(|old| *old.borrow_mut() = Some((style, placement)));
            let bounds = monitor(Some(hwnd)).rcMonitor;
            SetWindowLongPtrW(
                hwnd,
                GWL_STYLE,
                (WS_POPUP | WS_CLIPCHILDREN | WS_VISIBLE).0 as isize,
            );
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOP),
                bounds.left,
                bounds.top,
                bounds.right - bounds.left,
                bounds.bottom - bounds.top,
                SWP_FRAMECHANGED | SWP_SHOWWINDOW,
            );
        } else if let Some((style, placement)) = PLACEMENT.with(|old| old.borrow_mut().take()) {
            SetWindowLongPtrW(hwnd, GWL_STYLE, style);
            let _ = SetWindowPlacement(hwnd, &placement);
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOMOVE | SWP_NOSIZE,
            );
        }
        update_size(hwnd);
        with(|a| a.invalidate());
    }
}

fn folder(hwnd: HWND, path: Option<&Path>, append: bool) -> Result<Vec<PathBuf>> {
    unsafe {
        let dlg: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        dlg.SetOptions(
            dlg.GetOptions()?
                | FOS_PICKFOLDERS
                | FOS_FORCEFILESYSTEM
                | FOS_PATHMUSTEXIST
                | FOS_NOCHANGEDIR
                | FOS_DONTADDTORECENT
                | if path.is_some() {
                    FOS_ALLOWMULTISELECT
                } else {
                    FILEOPENDIALOGOPTIONS(0)
                },
        )?;
        if let Some(path) = path {
            dlg.SetTitle(if append {
                w!("添加照片文件夹（可多选）")
            } else {
                w!("打开照片文件夹（可多选）")
            })?;
            dlg.SetOkButtonLabel(if append { w!("添加") } else { w!("打开") })?;
            if !path.as_os_str().is_empty()
                && let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(
                    &HSTRING::from(path.as_os_str()),
                    None,
                )
            {
                if let Some(parent) = path.parent()
                    && let Ok(root) = SHCreateItemFromParsingName::<_, _, IShellItem>(
                        &HSTRING::from(parent.as_os_str()),
                        None,
                    )
                {
                    let _ = dlg.SetFolder(&root);
                } else {
                    let _ = dlg.SetFolder(&item);
                }
            }
        } else {
            dlg.SetTitle(w!("选择照片的复制位置"))?;
            dlg.SetOkButtonLabel(w!("复制到此文件夹"))?;
        }
        if let Err(e) = dlg.Show(Some(hwnd)) {
            if e.code() == ERROR_CANCELLED.to_hresult() {
                return Ok(vec![]);
            }
            return Err(e);
        }
        let items = dlg.GetResults()?;
        let mut paths = vec![];
        for i in 0..items.GetCount()? {
            let p = items.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
            paths.push(PathBuf::from(OsString::from_wide(p.as_wide())));
            CoTaskMemFree(Some(p.0.cast()));
        }
        Ok(paths)
    }
}

fn reveal(path: &Path) -> Result<()> {
    unsafe {
        let mut pidl = std::ptr::null_mut();
        SHParseDisplayName(&HSTRING::from(path.as_os_str()), None, &mut pidl, 0, None)?;
        let result = SHOpenFolderAndSelectItems(pidl, None, 0);
        CoTaskMemFree(Some(pidl.cast()));
        result
    }
}

fn perform(hwnd: HWND, effect: Effect) {
    unsafe {
        match effect {
            Effect::None => {}
            Effect::Open(start, append) => match folder(hwnd, Some(&start), append) {
                Ok(paths) => {
                    with(|app| app.open(paths, append));
                }
                Err(e) => message(Some(hwnd), &e.to_string()),
            },
            Effect::Export => match folder(hwnd, None, false) {
                Ok(paths) => {
                    if let Some(path) = paths.into_iter().next() {
                        with(|app| app.export_to(path));
                    }
                }
                Err(e) => message(Some(hwnd), &e.to_string()),
            },
            Effect::Reveal(path) => {
                if let Err(e) = reveal(&path) {
                    message(Some(hwnd), &e.to_string());
                }
            }
            Effect::Quit => {
                let _ = DestroyWindow(hwnd);
            }
            Effect::Full(enter) => fullscreen(hwnd, enter),
            Effect::Minimize => {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
            }
            Effect::Maximize => {
                let _ = ShowWindow(
                    hwnd,
                    if IsZoomed(hwnd).as_bool() {
                        SW_RESTORE
                    } else {
                        SW_MAXIMIZE
                    },
                );
            }
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let zero = LRESULT(0);
    unsafe {
        match msg {
            WM_NCCALCSIZE => {
                if w.0 != 0
                    && l.0 != 0
                    && IsZoomed(hwnd).as_bool()
                    && GetWindowLongPtrW(hwnd, GWL_STYLE) & WS_CAPTION.0 as isize != 0
                {
                    let params = &mut *(l.0 as *mut NCCALCSIZE_PARAMS);
                    params.rgrc[0] = monitor(Some(hwnd)).rcWork;
                }
                return zero;
            }
            WM_NCHITTEST => return LRESULT(nonclient(hwnd, client(hwnd, l, true)) as isize),
            WM_NCACTIVATE => return DefWindowProcW(hwnd, msg, w, LPARAM(-1)),
            WM_ERASEBKGND => return LRESULT(1),
            WM_GETMINMAXINFO => {
                let dpi = (GetDpiForWindow(hwnd) as f32 / 96.).max(1.);
                if l.0 != 0 {
                    let info = &mut *(l.0 as *mut MINMAXINFO);
                    info.ptMinTrackSize = POINT {
                        x: (820. * dpi) as i32,
                        y: (530. * dpi) as i32,
                    };
                }
            }
            WM_DPICHANGED => {
                if l.0 != 0 {
                    let r = *(l.0 as *const RECT);
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        r.left,
                        r.top,
                        r.right - r.left,
                        r.bottom - r.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
                update_size(hwnd);
            }
            WM_SETTINGCHANGE | WM_THEMECHANGED => {
                with(App::settings_changed);
                return DefWindowProcW(hwnd, msg, w, l);
            }
            WM_KILLFOCUS => {
                with(App::deactivate);
                return DefWindowProcW(hwnd, msg, w, l);
            }
            WM_SIZE => {
                if w.0 as u32 != SIZE_MINIMIZED {
                    update_size(hwnd);
                } else {
                    with(App::deactivate);
                }
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(hwnd, &mut ps);
                let result = with(App::paint);
                let _ = EndPaint(hwnd, &ps);
                if let Some(Err(e)) = result {
                    message(Some(hwnd), &format!("Direct2D 绘制失败\n{e}"));
                    let _ = DestroyWindow(hwnd);
                }
            }
            WM_KEYUP if w.0 as u16 == VK_BACK.0 => {
                with(|app| app.rewind(false));
            }
            WM_KEYDOWN => perform(
                hwnd,
                with(|app| app.key(w.0 as u16, l.0 & (1 << 30) != 0)).unwrap_or_default(),
            ),
            WM_SYSKEYDOWN if w.0 as u16 == VK_RETURN.0 => perform(
                hwnd,
                with(|app| app.key(VK_F11.0, false)).unwrap_or_default(),
            ),
            WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => {
                if with(|a| a.inspect(client(hwnd, l, false))).unwrap_or(false) {
                    let _ = SetCapture(hwnd);
                }
            }
            WM_RBUTTONUP => {
                with(App::end_inspect);
                if GetCapture() == hwnd {
                    let _ = ReleaseCapture();
                }
            }
            WM_LBUTTONDOWN => {
                let _ = SetCapture(hwnd);
                with(|app| app.mouse_down(client(hwnd, l, false), w.0 & 8 != 0, w.0 & 4 != 0));
            }
            WM_LBUTTONUP => {
                let effect = with(|app| app.mouse_up(client(hwnd, l, false))).unwrap_or_default();
                let _ = ReleaseCapture();
                perform(hwnd, effect);
            }
            WM_LBUTTONDBLCLK => {
                let _ = SetCapture(hwnd);
                perform(
                    hwnd,
                    with(|app| app.double_click(client(hwnd, l, false))).unwrap_or_default(),
                );
            }
            WM_CAPTURECHANGED | WM_CANCELMODE => {
                with(|app| {
                    app.end_inspect();
                    app.stop_drag_motion();
                    app.cancel_marquee();
                    if app.m.pressed != Action::None {
                        app.m.pressed = Action::None;
                        app.invalidate();
                    }
                });
            }
            WM_MOUSEMOVE => {
                let mut track = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    ..Default::default()
                };
                let _ = TrackMouseEvent(&mut track);
                with(|app| app.mouse_move(client(hwnd, l, false)));
            }
            WM_MOUSELEAVE => {
                with(App::mouse_leave);
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                with(|app| {
                    app.wheel(
                        client(hwnd, l, true),
                        (w.0 >> 16) as i16 as f32 / 120.,
                        msg == WM_MOUSEHWHEEL,
                    )
                });
            }
            WM_XBUTTONDOWN => {
                with(|app| app.mouse_button((w.0 >> 16) == 1));
                return LRESULT(1);
            }
            WM_SETCURSOR if (l.0 as u16 as u32) == HTCLIENT => {
                let cursor = with(|a| {
                    if a.m.hover == Action::Divider {
                        IDC_SIZEWE
                    } else if a.m.hover.pointer() {
                        IDC_HAND
                    } else if matches!(a.m.hover, Action::Canvas | Action::Reference)
                        && a.m.pane_zoom(a.m.hover == Action::Reference).active()
                    {
                        IDC_SIZEALL
                    } else {
                        IDC_ARROW
                    }
                })
                .unwrap_or(IDC_ARROW);
                if let Ok(c) = LoadCursorW(None, cursor) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            WM_DROPFILES => {
                let drop = HDROP(w.0 as *mut _);
                let n = DragQueryFileW(drop, u32::MAX, None);
                let mut paths = Vec::new();
                for i in 0..n {
                    let len = DragQueryFileW(drop, i, None);
                    if len > 0 {
                        let mut data = vec![0u16; len as usize + 1];
                        let actual = DragQueryFileW(drop, i, Some(&mut data));
                        if actual > 0 {
                            paths
                                .push(PathBuf::from(OsString::from_wide(&data[..actual as usize])));
                        }
                    }
                }
                DragFinish(drop);
                let append = GetKeyState(VK_CONTROL.0 as i32) < 0;
                with(|app| app.open(paths, append));
            }
            WM_TIMER => {
                with(|app| app.on_timer(w.0));
            }
            WM_READY => {
                with(App::ready);
            }
            WM_DEVICE_READY => {
                with(App::device_ready);
            }
            WM_IO => perform(hwnd, with(App::on_io).unwrap_or_default()),
            WM_CLOSE => perform(hwnd, with(App::close).unwrap_or(Effect::Quit)),
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(hwnd, msg, w, l),
        }
    }
    zero
}

// Opt-in measurements for UI tests. No filenames or pixel data are logged.
// File writes may be blocked by the filesystem for hundreds of ms. Keep
// the two optional profiling streams independent and off the UI thread.
struct Trace {
    tx: Option<std::sync::mpsc::Sender<String>>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Trace {
    fn new(mut file: File) -> Option<Self> {
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let thread = std::thread::Builder::new()
            .name("profile-log".to_owned())
            .spawn(move || {
                for mut line in rx {
                    line.push('\n');
                    if file.write_all(line.as_bytes()).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            tx: Some(tx),
            thread: Some(thread),
        })
    }
    fn write(&self, line: String) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(line);
        }
    }
}
impl Drop for Trace {
    fn drop(&mut self) {
        self.tx.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
pub struct Diagnostics(Trace, Option<Trace>, String);
impl Diagnostics {
    pub fn new() -> Option<Self> {
        std::env::var_os("XUAN_PROFILE")?;
        let path =
            std::env::temp_dir().join(format!("xuan-presentation-{}.csv", std::process::id()));
        let mut file = File::create_new(path).ok()?;
        writeln!(
            file,
            "id,level,paint_ms,elapsed_ms,cpu_bytes,texture_bytes,source,submitted_qpc"
        )
        .ok()?;
        let path = std::env::temp_dir().join(format!("xuan-actions-{}.log", std::process::id()));
        Some(Self(
            Trace::new(file)?,
            File::create_new(path).ok().and_then(Trace::new),
            String::new(),
        ))
    }
    pub fn state(&mut self, m: &xuan::model::Model, scrolling: bool) {
        let targets = if m.grid && !m.grid_pending() && m.review.len() >= 2 {
            let grid = m.grid_layout();
            let a = grid.item(0).center();
            let b = grid.item(1).center();
            format!("{:.0},{:.0},{:.0},{:.0}", a.x, a.y, b.x, b.y)
        } else {
            String::new()
        };
        let mut row = format!(
            "state folders={} count={} grid={} selected={} stars={} rejects={} pos={} theme={:?} light={} loading={} busy={} modal={:?} scan={} speed={} compare={} pin={:?} link={} split={:.0} zoom={:.2} left={:.2} filter={:?} todo={} order={:?} desc={} indexed={} rewind={} recent={} item={:?} grid_hits={} grid_ready={} rating={} min_rating={} xmp={:?} inspecting={} paused={} measured={:?} view={:?} swept={} advance={} cache={} usage={:?} jpg={} raw={:?} full={} scope={:?} examined={} width={:.0} grid_y={:.0} strip_x={:.0} scrolling={scrolling} tiles={targets}",
            m.catalog.folders.len(),
            m.review.len(),
            m.grid,
            m.review.selection.len(),
            m.review.picks,
            m.review.rejects,
            m.review.pos,
            m.prefs.theme,
            m.light,
            m.loading,
            m.busy.is_some(),
            m.modal,
            m.scanning,
            m.prefs.pace.rate(),
            m.comparing(),
            m.reference().map(|p| p.id),
            m.pair.linked,
            m.pair.split * 100.,
            m.zoom.ratio,
            if m.comparing() {
                m.pane_zoom(true).ratio
            } else {
                1.
            },
            m.review.filter,
            m.review.unmarked(),
            m.prefs.order.by,
            m.prefs.order.descending,
            m.shots.len(),
            m.rewinding,
            if m.recent.open { m.recent.ids.len() } else { 0 },
            m.review.id(),
            m.loader.thumbnails().map_or(0, |c| c.hits()),
            m.visible_grid_loaded(),
            m.review.rating(),
            m.review.min_rating,
            m.sidecars.as_ref().map(|p| (p.changes.len(), p.writes())),
            m.assist.progress.is_some(),
            m.assist.paused,
            m.assist.report.as_ref().map(|r| r.photos.len()),
            m.review.view(),
            m.assist.done(),
            m.prefs.auto_advance,
            m.prefs.cache_grid,
            m.cache_bytes,
            m.jpg,
            m.raw,
            m.full,
            m.xmp_scope,
            m.sidecars.as_ref().map_or(0, |s| s.examined),
            m.prefs.grid_width,
            m.grid_offset,
            m.strip_offset
        );
        if m.modal == xuan::model::Modal::Duplicates {
            let d = &m.duplicates;
            row.push_str(&format!(
                " duplicates={:?}/{:?} groups={} checked={}",
                d.pane,
                d.overlay,
                d.groups.len(),
                d.groups.iter().filter(|g| g.selected).count()
            ));
        }
        if row != self.2 {
            if let Some(file) = self.1.as_mut() {
                file.write(row.clone());
                #[cfg(feature = "disk-bench")]
                {
                    let (reads, misses, forced) = xuan::decode::disk_counts();
                    file.write(format!(
                        "unbuffered={reads} fallback={misses} forced={forced} stall={}",
                        xuan::loader::STALL_TEST.load(std::sync::atomic::Ordering::Relaxed)
                    ));
                }
            }
            self.2 = row;
        }
    }
    pub fn input(&mut self, kind: &str, p: Point, hit: Action, down: Action) {
        if let Some(file) = self.1.as_mut() {
            file.write(format!("{kind} ({}, {}) {hit:?} {down:?}", p.x, p.y));
        }
    }
    pub fn phases(
        &mut self,
        image: Option<Key>,
        init: Duration,
        frame: Duration,
        state_log: Duration,
        t: &xuan::paint::DrawTimes,
    ) {
        if let Some(file) = self.1.as_mut() {
            let level = image.map(|k| k.level);
            let id = image.map(|k| k.id).unwrap_or_default();
            let ms = |v: Duration| v.as_secs_f64() * 1000.;
            file.write(format!(
                "stage {id} {level:?} at={:.2} init={:.2} total={:.2} texture={:.2} present={:.2} bytes={} images={:.2} text={:.2} state_log={:.2}",
                ms(uptime()),
                ms(init),
                ms(frame),
                ms(t.transfer),
                ms(t.present),
                t.uploaded,
                ms(t.images),
                ms(t.text),
                ms(state_log)
            ));
        }
    }
    pub fn present(
        &mut self,
        key: Key,
        source: xuan::decode::Source,
        paint: Duration,
        elapsed: Duration,
        cpu: usize,
        tex: usize,
    ) {
        // Stopwatch.GetTimestamp in the external test driver uses this
        // same Windows counter. A delayed CSV write remains observable
        // without being mistaken for a delayed Direct2D submission.
        let mut qpc = 0_i64;
        let _ = unsafe { windows::Win32::System::Performance::QueryPerformanceCounter(&mut qpc) };
        self.0.write(format!(
            "{},{:?},{:.2},{:.2},{},{},{source:?},{qpc}",
            key.id,
            key.level,
            paint.as_secs_f64() * 1000.,
            elapsed.as_secs_f64() * 1000.,
            cpu,
            tex
        ));
    }
}
