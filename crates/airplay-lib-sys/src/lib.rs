//! Raw FFI bindings to `uxplay-core` (`uxplay-core.dll` / `uxplay-core.dylib` / `uxplay-core.so`).
//! Dynamically loaded at runtime so MSVC-built Rust can host the MinGW/Clang engine library
//! with zero cross-compiler ABI friction.

use std::ffi::c_void;
use std::os::raw::{c_char, c_int};

/// Opaque engine handle (`airplay_core_t *`).
pub type AirplayCore = c_void;

pub type LogCb = extern "C" fn(level: c_int, msg: *const c_char, user: *mut c_void);

type FnCreate = unsafe extern "C" fn() -> *mut AirplayCore;
type FnSetWindow = unsafe extern "C" fn(*mut AirplayCore, *mut c_void) -> c_int;
type FnSetStr = unsafe extern "C" fn(*mut AirplayCore, *const c_char) -> c_int;
type FnSetLogCb = unsafe extern "C" fn(*mut AirplayCore, LogCb, *mut c_void);
type FnStart = unsafe extern "C" fn(*mut AirplayCore) -> c_int;
type FnVoid = unsafe extern "C" fn(*mut AirplayCore);

// NOVX v3 extensions (resolved optionally for backwards compatibility)
type FnSetAudioOffsetMs = unsafe extern "C" fn(*mut AirplayCore, i32) -> c_int;
type FnStartRecording = unsafe extern "C" fn(*mut AirplayCore, *const c_char) -> c_int;
type FnStopRecording = unsafe extern "C" fn(*mut AirplayCore) -> c_int;
type FnIsRecording = unsafe extern "C" fn(*mut AirplayCore) -> c_int;
type FnGrabFrameRgba = unsafe extern "C" fn(
    *mut AirplayCore,
    *mut *mut u8,
    *mut c_int,
    *mut c_int,
) -> c_int;
type FnFreeBuffer = unsafe extern "C" fn(*mut c_void);

/// All resolved entry points + the owning `Library` (keeps the shared library mapped).
pub struct Api {
    _lib: libloading::Library,
    pub create: FnCreate,
    pub set_window: FnSetWindow,
    pub set_device_name: FnSetStr,
    pub set_options: FnSetStr,
    pub set_log_callback: FnSetLogCb,
    pub start: FnStart,
    pub stop: FnVoid,
    pub destroy: FnVoid,
    // Optional NOVX v3 extensions
    pub set_audio_offset_ms: Option<FnSetAudioOffsetMs>,
    pub start_recording: Option<FnStartRecording>,
    pub stop_recording: Option<FnStopRecording>,
    pub is_recording: Option<FnIsRecording>,
    pub grab_frame_rgba: Option<FnGrabFrameRgba>,
    pub free_buffer: Option<FnFreeBuffer>,
}

impl Api {
    /// Load `uxplay-core` from `path` and resolve exports.
    ///
    /// # Safety
    /// Loads a native shared library from disk and trusts its C ABI signatures.
    pub unsafe fn load(path: &str) -> Result<Api, libloading::Error> {
        let lib = libloading::Library::new(path)?;
        let create = *lib.get::<FnCreate>(b"airplay_core_create\0")?;
        let set_window = *lib.get::<FnSetWindow>(b"airplay_core_set_window\0")?;
        let set_device_name = *lib.get::<FnSetStr>(b"airplay_core_set_device_name\0")?;
        let set_options = *lib.get::<FnSetStr>(b"airplay_core_set_options\0")?;
        let set_log_callback = *lib.get::<FnSetLogCb>(b"airplay_core_set_log_callback\0")?;
        let start = *lib.get::<FnStart>(b"airplay_core_start\0")?;
        let stop = *lib.get::<FnVoid>(b"airplay_core_stop\0")?;
        let destroy = *lib.get::<FnVoid>(b"airplay_core_destroy\0")?;

        let set_audio_offset_ms = lib
            .get::<FnSetAudioOffsetMs>(b"airplay_core_set_audio_offset_ms\0")
            .ok()
            .map(|s| *s);
        let start_recording = lib
            .get::<FnStartRecording>(b"airplay_core_start_recording\0")
            .ok()
            .map(|s| *s);
        let stop_recording = lib
            .get::<FnStopRecording>(b"airplay_core_stop_recording\0")
            .ok()
            .map(|s| *s);
        let is_recording = lib
            .get::<FnIsRecording>(b"airplay_core_is_recording\0")
            .ok()
            .map(|s| *s);
        let grab_frame_rgba = lib
            .get::<FnGrabFrameRgba>(b"airplay_core_grab_frame_rgba\0")
            .ok()
            .map(|s| *s);
        let free_buffer = lib
            .get::<FnFreeBuffer>(b"airplay_core_free_buffer\0")
            .ok()
            .map(|s| *s);

        Ok(Api {
            _lib: lib,
            create,
            set_window,
            set_device_name,
            set_options,
            set_log_callback,
            start,
            stop,
            destroy,
            set_audio_offset_ms,
            start_recording,
            stop_recording,
            is_recording,
            grab_frame_rgba,
            free_buffer,
        })
    }
}
