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
        pub fn notch_error(kind: i32, detail: *const c_char);
        pub fn notch_accessibility_granted() -> bool;
        pub fn notch_microphone_status() -> i32;
        pub fn notch_request_microphone();
        pub fn notch_set_hotkey(name: *const c_char);
        pub fn notch_fn_usage() -> i32;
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

/// Which key starts dictation; `name` is a `Hotkey` id like "fn".
pub fn set_hotkey(name: &str) {
    let c = c_string(name);
    #[cfg(target_os = "macos")]
    unsafe {
        ffi::notch_set_hotkey(c.as_ptr())
    }
    let _ = c;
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
