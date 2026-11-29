//! Windows native mirror host window + in-process `uxplay-core.dll` driver.
//!
//! Runs a dedicated Win32 message-pump thread that exclusively owns both the
//! native `HWND` and the `AirPlay` handle:
//! - Direct3D 11 (`d3d11videosink`) renders directly into our `HWND`.
//! - `WM_SIZING` locks the client area to the exact iPhone stream aspect (0% CPU polling).
//! - Double-click, `F`, `Alt+Enter`, `Esc` control true borderless fullscreen.
//! - Live commands (audio offset, native MP4 REC, PNG frame grab, topmost) execute
//!   via `PostMessageW(WM_APP_CMD)` without cross-thread FFI contention.

use std::ffi::{c_void, CStr};
use std::os::raw::{c_char, c_int};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;

use airplay_lib::{AirPlay, CapturedFrame};
use anyhow::{anyhow, Result};
use tauri::AppHandle;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, GetStockObject, MonitorFromWindow, BLACK_BRUSH, HBRUSH, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetDoubleClickTime, GetKeyState, ReleaseCapture, SetFocus, VK_MENU,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, BringWindowToTop, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyWindow, DispatchMessageW, GetClientRect, GetForegroundWindow, GetMessageW,
    GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible, KillTimer,
    LoadCursorW, LoadIconW, PeekMessageW, PM_REMOVE, PostMessageW, RegisterClassW, SendMessageW,
    SetCursor,
    SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage,
    CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, GWLP_USERDATA, GWL_EXSTYLE, GWL_STYLE, HICON, HTBOTTOM, HTBOTTOMLEFT,
    HTBOTTOMRIGHT, HTCAPTION, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, HWND_NOTOPMOST,
    HWND_TOP, HWND_TOPMOST, ICON_BIG, ICON_SMALL, IDC_ARROW, IDC_SIZENESW, IDC_SIZENS,
    IDC_SIZENWSE, IDC_SIZEWE, MSG, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER,
    SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_CLOSE,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_NCCALCSIZE, WM_NCLBUTTONDOWN, WM_SETICON,
    WM_SIZING, WM_SYSKEYDOWN, WM_TIMER, WMSZ_BOTTOM, WMSZ_BOTTOMLEFT, WMSZ_BOTTOMRIGHT, WMSZ_LEFT,
    WMSZ_RIGHT, WMSZ_TOP, WMSZ_TOPLEFT, WMSZ_TOPRIGHT, WNDCLASSW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

use super::{build_uxplay_options, parse_wxh, EngineLifecycleEvent};
use crate::config::AppConfig;
use crate::monitors;

const HOST_CLASS: PCWSTR = w!("NovxMirrorHostWindowV3");
const HOST_TITLE: PCWSTR = w!("NOVX Mirror");

const WM_APP_CONNECTED: u32 = WM_APP + 1;
const WM_APP_DISCONNECTED: u32 = WM_APP + 2;
const WM_APP_RESIZE: u32 = WM_APP + 3;
const WM_APP_CMD: u32 = WM_APP + 4;
const WM_APP_ENGINE_STOPPED: u32 = WM_APP + 5;

const HIDE_TIMER_ID: usize = 1;
const RESIZE_BORDER: i32 = 8;

const VK_ENTER: u32 = 0x0D;
const VK_ESC: u32 = 0x1B;
const VK_F: u32 = 0x46;

const MARK_CONNECTED: &str = "Begin streaming";
const MARK_TEARDOWN: &str = "Open connections: 0";

static CB_HWND: AtomicIsize = AtomicIsize::new(0);
static CONNECTED: AtomicBool = AtomicBool::new(false);
static ASPECT_WH: AtomicU64 = AtomicU64::new(0);

type LogCbFn = Arc<dyn Fn(i32, String) + Send + Sync>;
type EventCbFn = Arc<dyn Fn(EngineLifecycleEvent) + Send + Sync>;

struct LogForwardCtx {
    on_line: LogCbFn,
}

enum HostCmd {
    SetAudioOffset(i32),
    StartRecording(String, mpsc::Sender<Result<()>>),
    StopRecording(mpsc::Sender<Result<()>>),
    GrabFrame(mpsc::Sender<Result<CapturedFrame>>),
    ToggleFullscreen,
    ResetFit,
    SetTopmost(bool),
}

struct WinState {
    is_fullscreen: bool,
    want_fullscreen: bool,
    borderless: bool,
    saved_style: isize,
    saved_rect: RECT,
    last_lbtn_down_ms: u32,
    on_event: EventCbFn,
}

extern "C" fn engine_log_cb(level: c_int, msg: *const c_char, user: *mut c_void) {
    let _ = std::panic::catch_unwind(|| {
        if msg.is_null() {
            return;
        }
        let text = unsafe { CStr::from_ptr(msg) }.to_string_lossy().into_owned();
        if !user.is_null() {
            let ctx = unsafe { &*(user as *const LogForwardCtx) };
            (ctx.on_line)(level, text.clone());
        }

        let h = CB_HWND.load(Ordering::SeqCst);
        if h == 0 {
            return;
        }
        let hwnd = HWND(h as *mut c_void);

        if text.contains(MARK_TEARDOWN) {
            if CONNECTED.swap(false, Ordering::SeqCst) {
                unsafe {
                    let _ = PostMessageW(Some(hwnd), WM_APP_DISCONNECTED, WPARAM(0), LPARAM(0));
                }
            }
            return;
        }

        if let Some(rest) = text
            .split("video stream wxh = ")
            .nth(1)
            .or_else(|| text.split("video_renderer_size:").nth(1))
        {
            if let Some((w, h_px)) = parse_wxh(rest) {
                let packed = ((w as u64) << 32) | (h_px as u64);
                if ASPECT_WH.swap(packed, Ordering::SeqCst) != packed {
                    unsafe {
                        let _ = PostMessageW(Some(hwnd), WM_APP_RESIZE, WPARAM(0), LPARAM(0));
                    }
                }
            }
        }

        if text.contains(MARK_CONNECTED) && !CONNECTED.swap(true, Ordering::SeqCst) {
            unsafe {
                let _ = PostMessageW(Some(hwnd), WM_APP_CONNECTED, WPARAM(0), LPARAM(0));
            }
        }
    });
}

fn non_client_delta(hwnd: HWND, borderless: bool) -> (i32, i32) {
    if borderless {
        return (0, 0);
    }
    unsafe {
        let style = WINDOW_STYLE(GetWindowLongPtrW(hwnd, GWL_STYLE) as u32);
        let ex_style = WINDOW_EX_STYLE(GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32);
        let mut r = RECT {
            left: 0,
            top: 0,
            right: 1000,
            bottom: 1000,
        };
        if AdjustWindowRectEx(&mut r, style, false, ex_style).is_ok() {
            ((r.right - r.left) - 1000, (r.bottom - r.top) - 1000)
        } else {
            (0, 0)
        }
    }
}

fn toggle_fullscreen(hwnd: HWND, st: &mut WinState) {
    unsafe {
        if !st.is_fullscreen {
            st.saved_style = GetWindowLongPtrW(hwnd, GWL_STYLE);
            let mut wr = RECT::default();
            let _ = GetWindowRect(hwnd, &mut wr);
            st.saved_rect = wr;

            let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(mon, &mut mi).as_bool() {
                return;
            }
            let fs_style =
                (st.saved_style & !(WS_OVERLAPPEDWINDOW.0 as isize)) | (WS_VISIBLE.0 as isize);
            SetWindowLongPtrW(hwnd, GWL_STYLE, fs_style);
            let r = mi.rcMonitor;
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOP),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_FRAMECHANGED | SWP_NOOWNERZORDER,
            );
            st.is_fullscreen = true;
            (st.on_event)(EngineLifecycleEvent::FullscreenChanged(true));
        } else {
            SetWindowLongPtrW(hwnd, GWL_STYLE, st.saved_style);
            let r = st.saved_rect;
            let _ = SetWindowPos(
                hwnd,
                None,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_FRAMECHANGED | SWP_NOOWNERZORDER | SWP_NOZORDER,
            );
            st.is_fullscreen = false;
            fit_window_to_aspect(hwnd, st);
            (st.on_event)(EngineLifecycleEvent::FullscreenChanged(false));
        }
    }
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN => unsafe {
            let st = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WinState;
            if !st.is_null() {
                let now = GetTickCount();
                let dbl = now.wrapping_sub((*st).last_lbtn_down_ms) <= GetDoubleClickTime();
                (*st).last_lbtn_down_ms = now;
                if dbl {
                    toggle_fullscreen(hwnd, &mut *st);
                } else if !(*st).is_fullscreen {
                    let x = (lparam.0 & 0xffff) as i16 as i32;
                    let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                    let mut cr = RECT::default();
                    let _ = GetClientRect(hwnd, &mut cr);
                    let ht = hit_edge(x, y, cr.right, cr.bottom);
                    let _ = ReleaseCapture();
                    let _ = SendMessageW(
                        hwnd,
                        WM_NCLBUTTONDOWN,
                        Some(WPARAM(ht as usize)),
                        Some(LPARAM(0)),
                    );
                }
            }
            LRESULT(0)
        },
        WM_MOUSEMOVE => unsafe {
            let st = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WinState;
            if !st.is_null() && (*st).borderless && !(*st).is_fullscreen {
                let x = (lparam.0 & 0xffff) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as i32;
                let mut cr = RECT::default();
                let _ = GetClientRect(hwnd, &mut cr);
                let idc = match hit_edge(x, y, cr.right, cr.bottom) {
                    HTLEFT | HTRIGHT => IDC_SIZEWE,
                    HTTOP | HTBOTTOM => IDC_SIZENS,
                    HTTOPLEFT | HTBOTTOMRIGHT => IDC_SIZENWSE,
                    HTTOPRIGHT | HTBOTTOMLEFT => IDC_SIZENESW,
                    _ => IDC_ARROW,
                };
                if let Ok(cur) = LoadCursorW(None, idc) {
                    let _ = SetCursor(Some(cur));
                }
            }
            LRESULT(0)
        },
        WM_SIZING => unsafe {
            let idc = match wparam.0 as u32 {
                WMSZ_LEFT | WMSZ_RIGHT => IDC_SIZEWE,
                WMSZ_TOP | WMSZ_BOTTOM => IDC_SIZENS,
                WMSZ_TOPLEFT | WMSZ_BOTTOMRIGHT => IDC_SIZENWSE,
                WMSZ_TOPRIGHT | WMSZ_BOTTOMLEFT => IDC_SIZENESW,
                _ => IDC_ARROW,
            };
            if let Ok(cur) = LoadCursorW(None, idc) {
                let _ = SetCursor(Some(cur));
            }
            let st = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WinState;
            let borderless = !st.is_null() && (*st).borderless;
            let packed = ASPECT_WH.load(Ordering::SeqCst);
            let r = lparam.0 as *mut RECT;
            if packed != 0 && !r.is_null() {
                let vw = (packed >> 32) as i32;
                let vh = (packed & 0xffff_ffff) as i32;
                if vw > 0 && vh > 0 {
                    let (nc_w, nc_h) = non_client_delta(hwnd, borderless);
                    let cw = ((*r).right - (*r).left - nc_w).max(160);
                    let ch = ((*r).bottom - (*r).top - nc_h).max(160);
                    let edge = wparam.0 as u32;
                    if edge == WMSZ_TOP || edge == WMSZ_BOTTOM {
                        let new_cw = (ch as i64 * vw as i64 / vh as i64) as i32;
                        (*r).right = (*r).left + new_cw + nc_w;
                    } else {
                        let new_ch = (cw as i64 * vh as i64 / vw as i64) as i32;
                        (*r).bottom = (*r).top + new_ch + nc_h;
                    }
                }
            }
            LRESULT(1)
        },
        WM_NCCALCSIZE if wparam.0 != 0 => unsafe {
            let st = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WinState;
            if !st.is_null() && (*st).borderless {
                LRESULT(0)
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        },
        // Do not quit the host loop here. d3d11videosink SendMessage's this HWND
        // during engine teardown, so the loop must keep pumping until stop returns.
        WM_CLOSE => LRESULT(0),
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

unsafe fn force_foreground(hwnd: HWND) {
    let fg = GetForegroundWindow();
    let fg_thread = GetWindowThreadProcessId(fg, None);
    let our_thread = GetCurrentThreadId();
    let attached = fg_thread != 0 && fg_thread != our_thread;
    if attached {
        let _ = AttachThreadInput(our_thread, fg_thread, true);
    }
    let _ = BringWindowToTop(hwnd);
    let _ = SetForegroundWindow(hwnd);
    let _ = SetFocus(Some(hwnd));
    if attached {
        let _ = AttachThreadInput(our_thread, fg_thread, false);
    }
}

fn hit_edge(x: i32, y: i32, w: i32, h: i32) -> u32 {
    let b = RESIZE_BORDER;
    let (l, r, t, bot) = (x < b, x >= w - b, y < b, y >= h - b);
    if t && l {
        HTTOPLEFT
    } else if t && r {
        HTTOPRIGHT
    } else if bot && l {
        HTBOTTOMLEFT
    } else if bot && r {
        HTBOTTOMRIGHT
    } else if l {
        HTLEFT
    } else if r {
        HTRIGHT
    } else if t {
        HTTOP
    } else if bot {
        HTBOTTOM
    } else {
        HTCAPTION
    }
}

unsafe fn fit_window_to_aspect(hwnd: HWND, st: &WinState) {
    if st.is_fullscreen {
        return;
    }
    let packed = ASPECT_WH.load(Ordering::SeqCst);
    if packed == 0 {
        return;
    }
    let vw = (packed >> 32) as i32;
    let vh = (packed & 0xffff_ffff) as i32;
    if vw <= 0 || vh <= 0 {
        return;
    }
    let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let mut mi = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !GetMonitorInfoW(mon, &mut mi).as_bool() {
        return;
    }
    let (nc_w, nc_h) = non_client_delta(hwnd, st.borderless);
    let aw = mi.rcWork.right - mi.rcWork.left;
    let ah = mi.rcWork.bottom - mi.rcWork.top;
    let max_cw = ((aw as f64 * 0.85) as i32 - nc_w).max(240);
    let max_ch = ((ah as f64 * 0.85) as i32 - nc_h).max(240);

    let mut cw = max_cw;
    let mut ch = (cw as i64 * vh as i64 / vw as i64) as i32;
    if ch > max_ch {
        ch = max_ch;
        cw = (ch as i64 * vw as i64 / vh as i64) as i32;
    }
    let w = cw + nc_w;
    let h = ch + nc_h;
    let x = mi.rcWork.left + (aw - w) / 2;
    let y = mi.rcWork.top + (ah - h) / 2;
    let _ = SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
}

fn set_topmost_hwnd(hwnd: HWND, on: bool) {
    let after = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            Some(after),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

fn apply_embedded_novx_icon(hwnd: HWND) -> Option<HICON> {
    use windows::Win32::UI::WindowsAndMessaging::CreateIconFromResourceEx;
    const ICON_PNG: &[u8] = include_bytes!("../../icons/128x128.png");
    unsafe {
        let hicon = CreateIconFromResourceEx(ICON_PNG, true, 0x00030000, 64, 64, Default::default())
            .ok()?;
        let _ = SendMessageW(
            hwnd,
            WM_SETICON,
            Some(WPARAM(ICON_BIG as usize)),
            Some(LPARAM(hicon.0 as isize)),
        );
        let _ = SendMessageW(
            hwnd,
            WM_SETICON,
            Some(WPARAM(ICON_SMALL as usize)),
            Some(LPARAM(hicon.0 as isize)),
        );
        Some(hicon)
    }
}

#[allow(clippy::too_many_arguments)]
fn run_host_window(
    cfg: AppConfig,
    lib_path: String,
    hwnd_out: Arc<AtomicIsize>,
    running: Arc<AtomicBool>,
    stop_req: Arc<AtomicBool>,
    cmd_rx: mpsc::Receiver<HostCmd>,
    on_line: LogCbFn,
    on_event: EventCbFn,
) {
    unsafe {
        let hinstance = match GetModuleHandleW(None) {
            Ok(h) => h,
            Err(e) => {
                (on_event)(EngineLifecycleEvent::Error(format!("GetModuleHandleW: {e}")));
                running.store(false, Ordering::SeqCst);
                return;
            }
        };

        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wndproc),
            hInstance: hinstance.into(),
            lpszClassName: HOST_CLASS,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: LoadIconW(Some(hinstance.into()), PCWSTR(std::ptr::without_provenance(32512)))
                .or_else(|_| {
                    LoadIconW(
                        Some(hinstance.into()),
                        PCWSTR(std::ptr::without_provenance(1)),
                    )
                })
                .unwrap_or_default(),
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = match CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            HOST_CLASS,
            HOST_TITLE,
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1280,
            720,
            None,
            None,
            Some(hinstance.into()),
            None,
        ) {
            Ok(h) => h,
            Err(e) => {
                (on_event)(EngineLifecycleEvent::Error(format!("CreateWindowExW: {e}")));
                running.store(false, Ordering::SeqCst);
                return;
            }
        };

        let custom_icon = apply_embedded_novx_icon(hwnd);
        hwnd_out.store(hwnd.0 as isize, Ordering::SeqCst);
        CB_HWND.store(hwnd.0 as isize, Ordering::SeqCst);

        if stop_req.load(Ordering::SeqCst) {
            CB_HWND.store(0, Ordering::SeqCst);
            hwnd_out.store(0, Ordering::SeqCst);
            let _ = DestroyWindow(hwnd);
            if let Some(ic) = custom_icon {
                let _ = DestroyIcon(ic);
            }
            running.store(false, Ordering::SeqCst);
            return;
        }

        CONNECTED.store(false, Ordering::SeqCst);
        ASPECT_WH.store(0, Ordering::SeqCst);
        if cfg.always_on_top {
            set_topmost_hwnd(hwnd, true);
        }

        if let Some(mon) = monitors::resolve_native(cfg.preferred_monitor) {
            let (ww, wh) = (1280, 720);
            let x = mon.rect.left + (mon.width() - ww).max(0) / 2;
            let y = mon.rect.top + (mon.height() - wh).max(0) / 2;
            let _ = SetWindowPos(hwnd, None, x, y, ww, wh, SWP_NOZORDER | SWP_NOACTIVATE);
        }

        let state = Box::into_raw(Box::new(WinState {
            is_fullscreen: false,
            want_fullscreen: cfg.fullscreen_on_connect,
            borderless: cfg.borderless,
            saved_style: 0,
            saved_rect: RECT::default(),
            last_lbtn_down_ms: 0,
            on_event: on_event.clone(),
        }));
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize);

        if cfg.borderless {
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }

        let _ = SetTimer(Some(hwnd), HIDE_TIMER_ID, 300, None);

        let log_ctx = Box::new(LogForwardCtx { on_line });
        let mut ap = match AirPlay::load(&lib_path) {
            Ok(a) => a,
            Err(e) => {
                (on_event)(EngineLifecycleEvent::Error(format!("Chargement moteur: {e}")));
                CB_HWND.store(0, Ordering::SeqCst);
                hwnd_out.store(0, Ordering::SeqCst);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(state));
                let _ = DestroyWindow(hwnd);
                if let Some(ic) = custom_icon {
                    let _ = DestroyIcon(ic);
                }
                running.store(false, Ordering::SeqCst);
                return;
            }
        };

        ap.set_log_callback(engine_log_cb, &*log_ctx as *const LogForwardCtx as *mut c_void);

        let setup_res = (|| -> Result<()> {
            ap.set_device_name(&cfg.name)?;
            ap.set_window(hwnd.0)?;
            ap.set_options(&build_uxplay_options(&cfg))?;
            let _ = ap.set_audio_offset_ms(cfg.audio_offset_ms);
            ap.start()
        })();

        if let Err(e) = setup_res {
            (on_event)(EngineLifecycleEvent::Error(format!("Démarrage moteur: {e}")));
        } else {
            (on_event)(EngineLifecycleEvent::Ready);
        }

        let ap_slot = Arc::new(Mutex::new(Some(ap)));
        let mut stopper: Option<JoinHandle<()>> = None;
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_CLOSE {
                if stopper.is_none() {
                    let slot = Arc::clone(&ap_slot);
                    let hwnd_raw = hwnd.0 as isize;
                    stopper = std::thread::Builder::new()
                        .name("novx-engine-stop".into())
                        .spawn(move || {
                            let taken = slot.lock().unwrap_or_else(|e| e.into_inner()).take();
                            if let Some(mut engine) = taken {
                                engine.stop();
                            }
                            let _ = PostMessageW(
                                Some(HWND(hwnd_raw as *mut c_void)),
                                WM_APP_ENGINE_STOPPED,
                                WPARAM(0),
                                LPARAM(0),
                            );
                        })
                        .ok();
                }
                continue;
            }
            if msg.message == WM_APP_ENGINE_STOPPED {
                break;
            }
            if msg.message == WM_SYSKEYDOWN && (msg.wParam.0 as u32) == VK_ENTER {
                toggle_fullscreen(hwnd, &mut *state);
                continue;
            }
            if msg.message == WM_KEYDOWN {
                let vk = msg.wParam.0 as u32;
                let alt_down = GetKeyState(VK_MENU.0 as i32) < 0;
                if vk == VK_F
                    || (vk == VK_ESC && (*state).is_fullscreen)
                    || (vk == VK_ENTER && alt_down)
                {
                    toggle_fullscreen(hwnd, &mut *state);
                    continue;
                }
            }
            if msg.message == WM_APP_CONNECTED {
                let _ = ShowWindow(hwnd, SW_SHOW);
                fit_window_to_aspect(hwnd, &*state);
                if (*state).want_fullscreen && !(*state).is_fullscreen {
                    toggle_fullscreen(hwnd, &mut *state);
                }
                force_foreground(hwnd);
                (on_event)(EngineLifecycleEvent::Connected);
                continue;
            }
            if msg.message == WM_APP_DISCONNECTED {
                let _ = ShowWindow(hwnd, SW_HIDE);
                (on_event)(EngineLifecycleEvent::Disconnected);
                continue;
            }
            if msg.message == WM_APP_RESIZE {
                fit_window_to_aspect(hwnd, &*state);
                continue;
            }
            if msg.message == WM_APP_CMD {
                while let Ok(cmd) = cmd_rx.try_recv() {
                    match cmd {
                        HostCmd::SetAudioOffset(ms) => {
                            if let Some(engine) = ap_slot.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                                let _ = engine.set_audio_offset_ms(ms);
                            }
                        }
                        HostCmd::StartRecording(path, tx) => {
                            let res = ap_slot
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .as_ref()
                                .map(|engine| engine.start_recording(&path))
                                .unwrap_or_else(|| Err(anyhow!("Le moteur est arrêté")));
                            let _ = tx.send(res);
                        }
                        HostCmd::StopRecording(tx) => {
                            let res = ap_slot
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .as_ref()
                                .map(|engine| engine.stop_recording())
                                .unwrap_or_else(|| Err(anyhow!("Le moteur est arrêté")));
                            let _ = tx.send(res);
                        }
                        HostCmd::GrabFrame(tx) => {
                            let res = ap_slot
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .as_ref()
                                .map(|engine| engine.grab_frame_rgba())
                                .unwrap_or_else(|| Err(anyhow!("Le moteur est arrêté")));
                            let _ = tx.send(res);
                        }
                        HostCmd::ToggleFullscreen => {
                            toggle_fullscreen(hwnd, &mut *state);
                        }
                        HostCmd::ResetFit => {
                            if (*state).is_fullscreen {
                                toggle_fullscreen(hwnd, &mut *state);
                            }
                            fit_window_to_aspect(hwnd, &*state);
                        }
                        HostCmd::SetTopmost(on) => {
                            set_topmost_hwnd(hwnd, on);
                        }
                    }
                }
                continue;
            }
            if msg.message == WM_TIMER && msg.wParam.0 == HIDE_TIMER_ID {
                if !CONNECTED.load(Ordering::SeqCst) && IsWindowVisible(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_HIDE);
                }
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        // If the loop died before the side thread posted ENGINE_STOPPED, keep
        // pumping sent messages (d3d11 → this HWND) until that stop returns.
        if let Some(t) = stopper {
            while !t.is_finished() {
                let mut extra = MSG::default();
                if PeekMessageW(&mut extra, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&extra);
                    DispatchMessageW(&extra);
                } else {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
            }
            let _ = t.join();
        }
        if let Some(mut engine) = ap_slot.lock().unwrap_or_else(|e| e.into_inner()).take() {
            engine.stop();
        }

        // Strict teardown order: engine is stopped BEFORE the HWND is destroyed.
        CB_HWND.store(0, Ordering::SeqCst);
        CONNECTED.store(false, Ordering::SeqCst);
        let _ = KillTimer(Some(hwnd), HIDE_TIMER_ID);
        let st = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WinState;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        if !st.is_null() {
            drop(Box::from_raw(st));
        }
        drop(log_ctx);
        let _ = DestroyWindow(hwnd);
        if let Some(ic) = custom_icon {
            let _ = DestroyIcon(ic);
        }
        running.store(false, Ordering::SeqCst);
        hwnd_out.store(0, Ordering::SeqCst);
        (on_event)(EngineLifecycleEvent::Stopped);
    }
}

pub struct Engine {
    hwnd: Arc<AtomicIsize>,
    running: Arc<AtomicBool>,
    stop_req: Arc<AtomicBool>,
    cmd_tx: Mutex<Option<mpsc::Sender<HostCmd>>>,
    thread: Mutex<Option<JoinHandle<()>>>,
    /// Serializes start/stop so a signalled host is reaped before the next spawn.
    life: Mutex<()>,
}

impl Engine {
    pub fn new(_app: AppHandle) -> Self {
        Self {
            hwnd: Arc::new(AtomicIsize::new(0)),
            running: Arc::new(AtomicBool::new(false)),
            stop_req: Arc::new(AtomicBool::new(false)),
            cmd_tx: Mutex::new(None),
            thread: Mutex::new(None),
            life: Mutex::new(()),
        }
    }

    fn life_lock(&self) -> MutexGuard<'_, ()> {
        self.life.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Join a host that `stop()` has already signalled. Does not block when
    /// the receiver is still running. Must not be called on the UI thread:
    /// teardown emits status while this waits.
    pub fn finish_stop(&self) {
        let _life = self.life_lock();
        if self.stop_req.load(Ordering::SeqCst) {
            self.join_host_thread();
        }
    }

    pub fn start(
        &self,
        cfg: &AppConfig,
        lib_path: &Path,
        on_line: LogCbFn,
        on_event: EventCbFn,
    ) -> Result<()> {
        let _life = self.life_lock();
        if self.stop_req.load(Ordering::SeqCst) {
            self.join_host_thread();
        }
        if self.running.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        self.join_host_thread();
        self.stop_req.store(false, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        *self.cmd_tx.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);

        let cfg = cfg.clone();
        let lib = lib_path.to_string_lossy().into_owned();
        let hwnd = self.hwnd.clone();
        let running = self.running.clone();
        let stop_req = self.stop_req.clone();

        match std::thread::Builder::new()
            .name("novx-win32-mirror".into())
            .spawn(move || {
                run_host_window(cfg, lib, hwnd, running, stop_req, rx, on_line, on_event);
            }) {
            Ok(handle) => {
                *self.thread.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle);
                Ok(())
            }
            Err(e) => {
                self.running.store(false, Ordering::SeqCst);
                *self.cmd_tx.lock().unwrap_or_else(|e| e.into_inner()) = None;
                Err(e.into())
            }
        }
    }

    fn send_cmd(&self, cmd: HostCmd) -> Result<()> {
        let tx = self
            .cmd_tx
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| anyhow!("Le moteur n'est pas démarré"))?;
        tx.send(cmd).map_err(|_| anyhow!("Thread miroir arrêté"))?;
        let h = self.hwnd.load(Ordering::SeqCst);
        if h != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(h as *mut c_void)), WM_APP_CMD, WPARAM(0), LPARAM(0));
            }
        }
        Ok(())
    }

    fn signal_stop(&self) {
        self.stop_req.store(true, Ordering::SeqCst);
        *self.cmd_tx.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let h = self.hwnd.load(Ordering::SeqCst);
        if h != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(h as *mut c_void)), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }

    fn join_host_thread(&self) {
        let handle = self.thread.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(t) = handle {
            let _ = t.join();
        }
    }

    /// Ask the host thread to leave its message loop. Does not join: the caller
    /// may be the UI thread, and the host emits tray updates while it exits.
    pub fn stop(&self) {
        let _life = self.life_lock();
        self.signal_stop();
    }

    /// Signal and join. Only call off the UI thread (`request_shutdown`, restart).
    pub fn stop_blocking(&self) {
        let _life = self.life_lock();
        self.signal_stop();
        self.join_host_thread();
    }

    pub fn set_audio_offset_ms(&self, offset_ms: i32) -> Result<()> {
        self.send_cmd(HostCmd::SetAudioOffset(offset_ms))
    }

    pub fn start_recording(&self, path: &str) -> Result<()> {
        let (tx, rx) = mpsc::channel();
        self.send_cmd(HostCmd::StartRecording(path.to_string(), tx))?;
        rx.recv_timeout(std::time::Duration::from_secs(5))
            .map_err(|_| anyhow!("Timeout démarrage enregistrement"))?
    }

    pub fn stop_recording(&self) -> Result<()> {
        let (tx, rx) = mpsc::channel();
        self.send_cmd(HostCmd::StopRecording(tx))?;
        rx.recv_timeout(std::time::Duration::from_secs(8))
            .map_err(|_| anyhow!("Timeout finalisation MP4"))?
    }

    pub fn grab_frame_rgba(&self) -> Result<CapturedFrame> {
        let (tx, rx) = mpsc::channel();
        self.send_cmd(HostCmd::GrabFrame(tx))?;
        rx.recv_timeout(std::time::Duration::from_secs(3))
            .map_err(|_| anyhow!("Timeout capture d'écran"))?
    }

    pub fn toggle_fullscreen(&self) {
        let _ = self.send_cmd(HostCmd::ToggleFullscreen);
    }

    pub fn reset_window_fit(&self) {
        let _ = self.send_cmd(HostCmd::ResetFit);
    }

    pub fn set_topmost(&self, on: bool) {
        let _ = self.send_cmd(HostCmd::SetTopmost(on));
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        // Last resort after the event loop has returned. `stop()` only signals;
        // joining here cannot re-enter a live UI pump.
        self.stop_blocking();
    }
}
