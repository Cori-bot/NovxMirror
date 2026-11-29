//! Safe Rust wrapper over the `uxplay-core` AirPlay engine's flat C ABI.

use std::ffi::{c_void, CString};

use airplay_lib_sys::{AirplayCore, Api, LogCb};
use anyhow::{anyhow, bail, Result};

/// Captured raw RGBA8888 frame returned by [`AirPlay::grab_frame_rgba`].
pub struct CapturedFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Owns the loaded engine + its handle. `stop()` + `destroy()` run on `Drop`.
pub struct AirPlay {
    api: Api,
    handle: *mut AirplayCore,
}

// SAFETY: `AirPlay` is the exclusive owner of its opaque C handle. The C engine
// runs its worker internally and synchronizes lifecycle/recording/capture calls
// via internal mutexes. `AirPlay` is `Send` (can move across threads) and not `Sync`.
unsafe impl Send for AirPlay {}

impl AirPlay {
    /// Load `uxplay-core` from `lib_path` and create an engine instance.
    pub fn load(lib_path: &str) -> Result<AirPlay> {
        // SAFETY: `Api::load` resolves our known C ABI exports; handle null-check below.
        unsafe {
            let api = Api::load(lib_path).map_err(|e| anyhow!("loading {lib_path}: {e}"))?;
            let handle = (api.create)();
            if handle.is_null() {
                bail!("airplay_core_create() returned null");
            }
            Ok(AirPlay { api, handle })
        }
    }

    /// Set the renderer host window (`HWND` on Windows, `NSView*` on macOS).
    ///
    /// # Safety
    /// `hwnd` must be null or a valid native window/view handle that outlives
    /// the active engine session (until `stop()` completes).
    pub unsafe fn set_window(&mut self, hwnd: *mut c_void) -> Result<()> {
        let rc = (self.api.set_window)(self.handle, hwnd);
        if rc != 0 {
            bail!("airplay_core_set_window failed ({rc})");
        }
        Ok(())
    }

    /// Name shown in the iPhone/iPad/Mac AirPlay picker.
    pub fn set_device_name(&mut self, name: &str) -> Result<()> {
        let c = CString::new(name)?;
        let rc = unsafe { (self.api.set_device_name)(self.handle, c.as_ptr()) };
        if rc != 0 {
            bail!("airplay_core_set_device_name failed ({rc})");
        }
        Ok(())
    }

    /// Extra UxPlay-style argv tail (quote-aware split in `airplay_core.cpp`).
    pub fn set_options(&mut self, options: &str) -> Result<()> {
        let c = CString::new(options)?;
        let rc = unsafe { (self.api.set_options)(self.handle, c.as_ptr()) };
        if rc != 0 {
            bail!("airplay_core_set_options failed ({rc})");
        }
        Ok(())
    }

    /// Register a log callback that receives every UxPlay log line.
    ///
    /// # Safety
    /// `user` must be null or remain valid for concurrent reads until `stop()` / `Drop` completes.
    pub unsafe fn set_log_callback(&mut self, cb: LogCb, user: *mut c_void) {
        (self.api.set_log_callback)(self.handle, cb, user);
    }

    /// Start the engine on its worker thread; returns immediately.
    pub fn start(&mut self) -> Result<()> {
        let rc = unsafe { (self.api.start)(self.handle) };
        if rc != 0 {
            bail!("airplay_core_start failed ({rc})");
        }
        Ok(())
    }

    /// Stop the engine and join its worker thread. Idempotent.
    pub fn stop(&mut self) {
        unsafe { (self.api.stop)(self.handle) };
    }

    /// Adjust live A/V audio offset in milliseconds (-1000..=1000) without restart.
    pub fn set_audio_offset_ms(&self, offset_ms: i32) -> Result<()> {
        let Some(f) = self.api.set_audio_offset_ms else {
            bail!("uxplay-core binary does not export airplay_core_set_audio_offset_ms");
        };
        let clamped = offset_ms.clamp(-1000, 1000);
        let rc = unsafe { f(self.handle, clamped) };
        if rc != 0 {
            bail!("airplay_core_set_audio_offset_ms failed ({rc})");
        }
        Ok(())
    }

    /// Start native mid-session MP4 recording (zero video re-encode + AAC-LC audio).
    pub fn start_recording(&self, mp4_path: &str) -> Result<()> {
        let Some(f) = self.api.start_recording else {
            bail!("uxplay-core binary does not export airplay_core_start_recording");
        };
        let c = CString::new(mp4_path)?;
        let rc = unsafe { f(self.handle, c.as_ptr()) };
        if rc != 0 {
            bail!("airplay_core_start_recording failed ({rc})");
        }
        Ok(())
    }

    /// Stop native MP4 recording and finalize the MP4 container cleanly.
    pub fn stop_recording(&self) -> Result<()> {
        let Some(f) = self.api.stop_recording else {
            bail!("uxplay-core binary does not export airplay_core_stop_recording");
        };
        let rc = unsafe { f(self.handle) };
        if rc != 0 {
            bail!("airplay_core_stop_recording failed ({rc})");
        }
        Ok(())
    }

    /// Returns whether native recording is currently active.
    pub fn is_recording(&self) -> bool {
        let Some(f) = self.api.is_recording else {
            return false;
        };
        unsafe { f(self.handle) != 0 }
    }

    /// Grab the latest decoded video frame as RGBA8888 for native PNG screenshots.
    pub fn grab_frame_rgba(&self) -> Result<CapturedFrame> {
        let (Some(grab), Some(free_buf)) = (self.api.grab_frame_rgba, self.api.free_buffer) else {
            bail!("uxplay-core binary does not export frame capture symbols");
        };
        let mut ptr: *mut u8 = std::ptr::null_mut();
        let mut w: std::os::raw::c_int = 0;
        let mut h: std::os::raw::c_int = 0;
        let rc = unsafe { grab(self.handle, &mut ptr, &mut w, &mut h) };
        if rc != 0 || ptr.is_null() || w <= 0 || h <= 0 {
            if !ptr.is_null() {
                unsafe { free_buf(ptr as *mut c_void) };
            }
            bail!("no video frame available for capture (code {rc})");
        }
        let byte_len = (w as usize)
            .checked_mul(h as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| anyhow!("captured frame dimensions overflowed: {w}x{h}"))?;
        let rgba = unsafe {
            let slice = std::slice::from_raw_parts(ptr, byte_len);
            let copied = slice.to_vec();
            free_buf(ptr as *mut c_void);
            copied
        };
        Ok(CapturedFrame {
            width: w as u32,
            height: h as u32,
            rgba,
        })
    }
}

impl Drop for AirPlay {
    fn drop(&mut self) {
        unsafe { (self.api.destroy)(self.handle) };
    }
}
