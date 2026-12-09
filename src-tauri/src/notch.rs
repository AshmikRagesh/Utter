//! Rust side of the native notch widget (notchkit/, Swift).
//!
//! Swift owns the keyboard (hold / double-tap the talk key), the island UI, focus
//! detection, pasting and all the wording the user sees. It calls `on_start`
//! when the mic should open and `on_stop(transcribe)` when it should close.
//! We send back mic levels, the finished transcript, or a problem code.

use std::ffi::{c_char, CStr, CString};

/// Problems Swift knows how to explain. Keep in sync with `Problem` in Bridge.swift.
#[derive(Clone, Copy)]
#[repr(i32)]
pub enum Problem {
    ModelLoading = 1,
    ModelMissing = 2,
    Microphone = 3,
    Transcription = 4,
}

#[derive(Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MicAccess {
    NotAsked,
    Denied,
    Allowed,
}

#[cfg(target_os = "macos")]
mod ffi {
    use std::ffi::c_char;
    unsafe extern "C" {
        pub fn notch_setup(
            start: extern "C" fn(),
            stop: extern "C" fn(bool),
            log: extern "C" fn(*const c_char),
            hold_ms: i32,
        ) -> bool;
        pub fn notch_level(value: f32);
        pub fn notch_result(text: *const c_char);
        pub fn notch_live(text: *const c_char);
        pub fn notch_test_talk(seconds: f64);
        pub fn notch_error(kind: i32, detail: *const c_char);
        pub fn notch_accessibility_granted() -> bool;
        pub fn notch_microphone_status() -> i32;
        pub fn notch_request_microphone();
        pub fn notch_set_shortcuts(json: *const c_char);
        pub fn notch_record_shortcut(done: extern "C" fn(*const c_char));
        pub fn notch_stop_recording();
        pub fn notch_fn_usage() -> i32;
        pub fn notch_set_ducking(on: bool);
    }
}

/// Swift writes its log lines through this, so there's one log file.
extern "C" fn swift_log(text: *const c_char) {
    if text.is_null() {
        return;
    }
    let line = unsafe { CStr::from_ptr(text) }.to_string_lossy();
    crate::log::write(&format!("[ui] {line}"));
}

/// Must be called on the main thread.
#[cfg(target_os = "macos")]
pub fn setup(on_start: extern "C" fn(), on_stop: extern "C" fn(bool), hold_ms: i32) -> bool {
    unsafe { ffi::notch_setup(on_start, on_stop, swift_log, hold_ms) }
}

pub fn level(value: f32) {
    #[cfg(target_os = "macos")]
    unsafe {
        ffi::notch_level(value)
    }
}

fn c_string(text: &str) -> CString {
    CString::new(text.replace('\0', "")).unwrap_or_default()
}

/// The finished text. Empty means nothing was heard.
pub fn result(text: &str) {
    let c = c_string(text);
    #[cfg(target_os = "macos")]
    unsafe {
        ffi::notch_result(c.as_ptr())
    }
    let _ = c;
}

/// The words so far, while you're still talking (shown in the island):
/// those written down for good, then the preview that may still change.
pub fn live(sure: &str, unsure: &str) {
    let c = c_string(&format!("{sure}\u{1F}{unsure}"));
    #[cfg(target_os = "macos")]
    unsafe {
        ffi::notch_live(c.as_ptr())
    }
    let _ = c;
}

/// Test mode: acts as if the talk key were double-tapped (hands-free), and
/// tapped again after `seconds`.
pub fn test_talk(seconds: f64) {
    #[cfg(target_os = "macos")]
    unsafe {
        ffi::notch_test_talk(seconds)
    }
}

pub fn problem(kind: Problem, detail: &str) {
    crate::log!("problem {} {detail}", kind as i32);
    let c = c_string(detail);
    #[cfg(target_os = "macos")]
    unsafe {
        ffi::notch_error(kind as i32, c.as_ptr())
    }
    let _ = c;
}

pub fn accessibility_granted() -> bool {
    #[cfg(target_os = "macos")]
    unsafe {
        return ffi::notch_accessibility_granted();
    }
    #[allow(unreachable_code)]
    true
}

pub fn microphone() -> MicAccess {
    #[cfg(target_os = "macos")]
    {
        return match unsafe { ffi::notch_microphone_status() } {
            0 => MicAccess::NotAsked,
            3 => MicAccess::Allowed,
            _ => MicAccess::Denied,
        };
    }
    #[allow(unreachable_code)]
    MicAccess::Allowed
}

/// Shows the system "allow microphone" prompt if it hasn't been answered.
pub fn request_microphone() {
    #[cfg(target_os = "macos")]
    unsafe {
        ffi::notch_request_microphone()
    }
}

/// The shortcuts as JSON (see `Shortcuts` in lib.rs).
/// Lower other sound while you talk.
pub fn set_ducking(on: bool) {
    #[cfg(target_os = "macos")]
    unsafe {
        ffi::notch_set_ducking(on)
    }
    let _ = on;
}

pub fn set_shortcuts(json: &str) {
    let c = c_string(json);
    #[cfg(target_os = "macos")]
    unsafe {
        ffi::notch_set_shortcuts(c.as_ptr())
    }
    let _ = c;
}

/// Where the shortcut being recorded goes. Only one recording at a time.
static RECORDING: std::sync::Mutex<Option<std::sync::mpsc::Sender<Option<String>>>> = std::sync::Mutex::new(None);

extern "C" fn recorded(json: *const c_char) {
    let value = (!json.is_null()).then(|| unsafe { CStr::from_ptr(json) }.to_string_lossy().into_owned());
    if let Some(tx) = RECORDING.lock().unwrap().take() {
        let _ = tx.send(value);
    }
}

/// Blocks until the user presses a shortcut (its JSON) or recording stops (None).
pub fn record_shortcut() -> Option<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    // A recording already waiting gets nothing; this one replaces it.
    if let Some(old) = RECORDING.lock().unwrap().replace(tx) {
        let _ = old.send(None);
    }
    #[cfg(target_os = "macos")]
    unsafe {
        ffi::notch_record_shortcut(recorded)
    }
    #[cfg(not(target_os = "macos"))]
    recorded(std::ptr::null());
    rx.recv().ok().flatten()
}

pub fn stop_recording() {
    #[cfg(target_os = "macos")]
    unsafe {
        ffi::notch_stop_recording()
    }
}

/// What macOS itself does when fn (🌐) is pressed alone: 0 nothing,
/// 1 change input source, 2 emoji & symbols, 3 start dictation, -1 the default.
pub fn fn_usage() -> i32 {
    #[cfg(target_os = "macos")]
    unsafe {
        return ffi::notch_fn_usage();
    }
    #[allow(unreachable_code)]
    0
}
