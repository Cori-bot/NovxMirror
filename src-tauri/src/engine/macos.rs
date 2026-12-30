//! macOS native mirror window + in-process `uxplay-core.dylib` driver.
//!
//! Creates a pure native `NSWindow` (zero WebView!) via Tauri v2's `WindowBuilder`,
//! extracts its `NSView*` using `raw-window-handle`, and passes it to `uxplay-core`'s
//! custom `AVSampleBufferDisplayLayer` sink (`renderers/avsample_sink.m`).
//! All AppKit window mutations are marshaled cleanly onto Tauri's main thread, and
//! engine worker teardown ALWAYS runs off the main thread so Cocoa never deadlocks.

use std::ffi::{c_void, CStr};
use std::os::raw::{c_char, c_int};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use airplay_lib::{AirPlay, CapturedFrame};
use anyhow::{anyhow, Result};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, Window, WindowBuilder};

use super::{build_uxplay_options, parse_wxh, EngineLifecycleEvent};
use crate::config::AppConfig;

const MIRROR_LABEL: &str = "mirror";
const MARK_CONNECTED: &str = "Begin streaming";
const MARK_TEARDOWN: &str = "Open connections: 0";

static CONNECTED: AtomicBool = AtomicBool::new(false);
static ASPECT_WH: AtomicU64 = AtomicU64::new(0);

type LogCbFn = Arc<dyn Fn(i32, String) + Send + Sync>;
type EventCbFn = Arc<dyn Fn(EngineLifecycleEvent) + Send + Sync>;

struct LogForwardCtx {
    app: AppHandle,
    fullscreen_on_connect: bool,
    on_line: LogCbFn,
    on_event: EventCbFn,
}

extern "C" fn engine_log_cb(level: c_int, msg: *const c_char, user: *mut c_void) {
    let _ = std::panic::catch_unwind(|| {
        if msg.is_null() || user.is_null() {
            return;
        }
        let text = unsafe { CStr::from_ptr(msg) }.to_string_lossy().into_owned();
        let ctx = unsafe { &*(user as *const LogForwardCtx) };
        (ctx.on_line)(level, text.clone());

        if text.contains(MARK_TEARDOWN) {
            if CONNECTED.swap(false, Ordering::SeqCst) {
                hide_mirror_on_main(&ctx.app);
                (ctx.on_event)(EngineLifecycleEvent::Disconnected);
            }
            return;
        }

        if let Some(rest) = text
            .split("video stream wxh = ")
            .nth(1)
            .or_else(|| text.split("video_renderer_size:").nth(1))
        {
            if let Some((w, h)) = parse_wxh(rest) {
                let packed = ((w as u64) << 32) | (h as u64);
                let prev = ASPECT_WH.swap(packed, Ordering::SeqCst);
                if prev != 0 && prev != packed && CONNECTED.load(Ordering::SeqCst) {
                    fit_mirror_on_main(&ctx.app);
                }
            }
        }

        if text.contains(MARK_CONNECTED) && !CONNECTED.swap(true, Ordering::SeqCst) {
            show_mirror_on_main(&ctx.app, ctx.fullscreen_on_connect);
            (ctx.on_event)(EngineLifecycleEvent::Connected);
        }
    });
}

fn ensure_mirror_window(app: &AppHandle, cfg: &AppConfig) -> Result<(Window, usize)> {
    let (tx, rx) = mpsc::channel();
    let app_clone = app.clone();
    let title = cfg.name.clone();
    let borderless = cfg.borderless;
    let topmost = cfg.always_on_top;

    app.run_on_main_thread(move || {
        let res = (|| -> Result<(Window, usize)> {
            let win = if let Some(existing) = app_clone.get_window(MIRROR_LABEL) {
                let _ = existing.set_title(&title);
                let _ = existing.set_decorations(!borderless);
                let _ = existing.set_always_on_top(topmost);
                existing
            } else {
                WindowBuilder::new(&app_clone, MIRROR_LABEL)
                    .title(&title)
                    .inner_size(1280.0, 720.0)
                    .visible(false)
                    .decorations(!borderless)
                    .always_on_top(topmost)
                    .build()?
            };

            let nsview = match win.window_handle()?.as_raw() {
                RawWindowHandle::AppKit(h) => h.ns_view.as_ptr() as usize,
                other => anyhow::bail!("expected AppKit NSView handle, got {other:?}"),
            };
            Ok((win, nsview))
        })();
        let _ = tx.send(res);
    })?;

    rx.recv_timeout(Duration::from_secs(5))
        .map_err(|_| anyhow!("Timeout création fenêtre miroir macOS"))?
}

fn fit_window_aspect(win: &Window) {
    let packed = ASPECT_WH.load(Ordering::SeqCst);
    if packed == 0 {
        return;
    }
    if win.is_fullscreen().unwrap_or(false) {
        return;
    }
    let (vw, vh) = ((packed >> 32) as f64, (packed & 0xffff_ffff) as f64);
    if vw <= 0.0 || vh <= 0.0 {
        return;
    }
    let Ok(Some(mon)) = win.current_monitor() else {
        return;
    };
    let msize = mon.size();
    let mpos = mon.position();
    let maxw = msize.width as f64 * 0.85;
    let maxh = msize.height as f64 * 0.85;
    let mut pw = maxw;
    let mut ph = pw * vh / vw;
    if ph > maxh {
        ph = maxh;
        pw = ph * vw / vh;
    }
    let x = mpos.x + ((msize.width as f64 - pw) / 2.0) as i32;
    let y = mpos.y + ((msize.height as f64 - ph) / 2.0) as i32;
    let _ = win.set_size(PhysicalSize::new(pw as u32, ph as u32));
    let _ = win.set_position(PhysicalPosition::new(x, y));
}

fn show_mirror_on_main(app: &AppHandle, fullscreen: bool) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = a.get_window(MIRROR_LABEL) {
            fit_window_aspect(&w);
            let _ = w.show();
            if fullscreen {
                let _ = w.set_fullscreen(true);
            }
            let _ = w.set_focus();
        }
    });
}

fn hide_mirror_on_main(app: &AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = a.get_window(MIRROR_LABEL) {
            let _ = w.set_fullscreen(false);
            let _ = w.hide();
        }
    });
}

fn fit_mirror_on_main(app: &AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = a.get_window(MIRROR_LABEL) {
            fit_window_aspect(&w);
        }
    });
}

struct ActiveSession {
    airplay: AirPlay,
    _log_ctx: Box<LogForwardCtx>,
}

pub struct Engine {
    app: AppHandle,
    session: Arc<Mutex<Option<ActiveSession>>>,
}

impl Engine {
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            session: Arc::new(Mutex::new(None)),
        }
    }

    pub fn start(
        &self,
        cfg: &AppConfig,
        lib_path: &Path,
        on_line: LogCbFn,
        on_event: EventCbFn,
    ) -> Result<()> {
        if self.session.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
            return Ok(());
        }
        let (_win, nsview) = ensure_mirror_window(&self.app, cfg)?;
        let lib = lib_path.to_string_lossy().into_owned();
        let mut ap = AirPlay::load(&lib)?;

        let log_ctx = Box::new(LogForwardCtx {
            app: self.app.clone(),
            fullscreen_on_connect: cfg.fullscreen_on_connect,
            on_line,
            on_event: on_event.clone(),
        });
        unsafe {
            ap.set_log_callback(engine_log_cb, &*log_ctx as *const LogForwardCtx as *mut c_void);
            ap.set_window(nsview as *mut c_void)?;
        }
        ap.set_device_name(&cfg.name)?;
        ap.set_options(&build_uxplay_options(cfg))?;
        let _ = ap.set_audio_offset_ms(cfg.audio_offset_ms);

        CONNECTED.store(false, Ordering::SeqCst);
        ASPECT_WH.store(0, Ordering::SeqCst);
        ap.start()?;

        *self.session.lock().unwrap_or_else(|e| e.into_inner()) = Some(ActiveSession {
            airplay: ap,
            _log_ctx: log_ctx,
        });
        (on_event)(EngineLifecycleEvent::Ready);
        Ok(())
    }

    pub fn finish_stop(&self) {}

    pub fn stop(&self) {
        hide_mirror_on_main(&self.app);
        CONNECTED.store(false, Ordering::SeqCst);
        let taken = self.session.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(mut s) = taken {
            // Join C engine worker OFF the macOS main thread to never deadlock AppKit.
            std::thread::spawn(move || {
                s.airplay.stop();
                drop(s);
            });
        }
    }

    pub fn stop_blocking(&self) {
        hide_mirror_on_main(&self.app);
        CONNECTED.store(false, Ordering::SeqCst);
        let taken = self.session.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(mut s) = taken {
            let done = Arc::new(AtomicBool::new(false));
            let flag = done.clone();
            std::thread::spawn(move || {
                s.airplay.stop();
                drop(s);
                flag.store(true, Ordering::SeqCst);
            });
            let deadline = std::time::Instant::now() + Duration::from_secs(3);
            while !done.load(Ordering::SeqCst) && std::time::Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(15));
            }
        }
    }

    pub fn set_audio_offset_ms(&self, offset_ms: i32) -> Result<()> {
        let guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let s = guard
            .as_ref()
            .ok_or_else(|| anyhow!("Le moteur n'est pas démarré"))?;
        s.airplay.set_audio_offset_ms(offset_ms)
    }

    pub fn start_recording(&self, path: &str) -> Result<()> {
        let guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let s = guard
            .as_ref()
            .ok_or_else(|| anyhow!("Le moteur n'est pas démarré"))?;
        s.airplay.start_recording(path)
    }

    pub fn stop_recording(&self) -> Result<()> {
        let guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let s = guard
            .as_ref()
            .ok_or_else(|| anyhow!("Le moteur n'est pas démarré"))?;
        s.airplay.stop_recording()
    }

    pub fn grab_frame_rgba(&self) -> Result<CapturedFrame> {
        let guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
        let s = guard
            .as_ref()
            .ok_or_else(|| anyhow!("Le moteur n'est pas démarré"))?;
        s.airplay.grab_frame_rgba()
    }

    pub fn toggle_fullscreen(&self) {
        let a = self.app.clone();
        let _ = self.app.run_on_main_thread(move || {
            if let Some(w) = a.get_window(MIRROR_LABEL) {
                let fs = w.is_fullscreen().unwrap_or(false);
                let _ = w.set_fullscreen(!fs);
            }
        });
    }

    pub fn reset_window_fit(&self) {
        let a = self.app.clone();
        let _ = self.app.run_on_main_thread(move || {
            if let Some(w) = a.get_window(MIRROR_LABEL) {
                let _ = w.set_fullscreen(false);
                fit_window_aspect(&w);
            }
        });
    }

    pub fn set_topmost(&self, on: bool) {
        let a = self.app.clone();
        let _ = self.app.run_on_main_thread(move || {
            if let Some(w) = a.get_window(MIRROR_LABEL) {
                let _ = w.set_always_on_top(on);
            }
        });
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop_blocking();
    }
}
