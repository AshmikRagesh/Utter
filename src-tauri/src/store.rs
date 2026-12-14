//! Keeps dictation history and settings between launches, as JSON files in
//! ~/Library/Application Support/app.utter.desktop/. Nothing leaves the Mac.

use std::path::PathBuf;

use serde::{de::DeserializeOwned, Serialize};
use tauri::{AppHandle, Manager};

pub const HISTORY: &str = "history.json";
pub const SETTINGS: &str = "settings.json";
/// Lifetime stats: one small record per dictation, kept when history is cleared.
pub const TALLY: &str = "tally.json";

fn path(app: &AppHandle, name: &str) -> Option<PathBuf> {
    let dir = app.path().app_data_dir().ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join(name))
}

pub fn load<T: DeserializeOwned>(app: &AppHandle, name: &str) -> Option<T> {
    let bytes = std::fs::read(path(app, name)?).ok()?;
    match serde_json::from_slice(&bytes) {
        Ok(value) => Some(value),
        Err(e) => {
            crate::log!("couldn't read {name}: {e}");
            None
        }
    }
}

/// Writes to a temporary file first, so a crash never leaves half a file.
pub fn save<T: Serialize>(app: &AppHandle, name: &str, value: &T) {
    let Some(path) = path(app, name) else { return };
    let tmp = path.with_extension("tmp");
    let written = serde_json::to_vec(value)
        .map_err(|e| e.to_string())
        .and_then(|bytes| std::fs::write(&tmp, bytes).map_err(|e| e.to_string()))
        .and_then(|_| std::fs::rename(&tmp, &path).map_err(|e| e.to_string()));
    if let Err(e) = written {
        crate::log!("couldn't save {name}: {e}");
    }
}
