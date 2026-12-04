#![allow(dead_code)]
//! Puts text where the cursor is: copy it to the clipboard, press ⌘V, then
//! put back whatever text was on the clipboard before.

use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use enigo::{Direction, Enigo, Key, Keyboard, Settings};

/// Step 1, on any thread: put the text on the clipboard.
/// Returns the clipboard's previous text so it can be restored.
pub fn stage(text: &str) -> Result<Option<String>> {
    let mut cb = arboard::Clipboard::new()?;
    let previous = cb.get_text().ok();
    cb.set_text(text.to_string())?;
    wait_for_modifier_release();
    Ok(previous)
}

/// Step 2, on the main thread: press ⌘V.
pub fn press_paste() -> Result<()> {
    let mut enigo = Enigo::new(&Settings::default()).map_err(|e| anyhow!("{e:?}"))?;
    #[cfg(target_os = "macos")]
    let (modifier, v) = (Key::Meta, Key::Other(9)); // 9 = the V key on every Mac layout
    #[cfg(not(target_os = "macos"))]
    let (modifier, v) = (Key::Control, Key::Unicode('v'));
    enigo.key(modifier, Direction::Press).map_err(|e| anyhow!("{e:?}"))?;
    enigo.key(v, Direction::Click).map_err(|e| anyhow!("{e:?}"))?;
    enigo.key(modifier, Direction::Release).map_err(|e| anyhow!("{e:?}"))?;
    Ok(())
}

/// Types the hotkey's own letter, for a quick tap of B. Main thread only.
pub fn tap_hotkey_letter() -> Result<()> {
    let mut enigo = Enigo::new(&Settings::default()).map_err(|e| anyhow!("{e:?}"))?;
    #[cfg(target_os = "macos")]
    let b = Key::Other(11); // 11 = the B key
    #[cfg(not(target_os = "macos"))]
    let b = Key::Unicode('b');
    enigo.key(b, Direction::Click).map_err(|e| anyhow!("{e:?}"))?;
    Ok(())
}

/// Step 3: restore the old clipboard once the target app has pasted.
pub fn restore_later(previous: Option<String>) {
    if let Some(prev) = previous {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(500));
            if let Ok(mut cb) = arboard::Clipboard::new() {
                let _ = cb.set_text(prev);
            }
        });
    }
}

/// If the user is still holding ⌥ from the hotkey, ⌘V would arrive as ⌘⌥V,
/// which means something different in many apps. Wait (briefly) for release.
fn wait_for_modifier_release() {
    let deadline = Instant::now() + Duration::from_millis(1500);
    while modifiers_held() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(15));
    }
    std::thread::sleep(Duration::from_millis(20));
}

#[cfg(target_os = "macos")]
fn modifiers_held() -> bool {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceFlagsState(state_id: i32) -> u64;
    }
    // 0 = combined session state; bits for Shift, Control, Option, Command.
    let flags = unsafe { CGEventSourceFlagsState(0) };
    flags & (0x20000 | 0x40000 | 0x80000 | 0x100000) != 0
}

#[cfg(not(target_os = "macos"))]
fn modifiers_held() -> bool {
    false
}
