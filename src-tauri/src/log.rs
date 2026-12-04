//! A small diagnostic log at ~/Library/Logs/Utter/utter.log (also visible in
//! Console.app). It records what happened and how long it took, never what
//! you said.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

static FILE: Mutex<Option<File>> = Mutex::new(None);
const MAX_BYTES: u64 = 1_000_000;

pub fn path() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    home.join("Library/Logs/Utter/utter.log")
}

fn open() -> Option<File> {
    let path = path();
    fs::create_dir_all(path.parent()?).ok()?;
    let too_big = fs::metadata(&path).map(|m| m.len() > MAX_BYTES).unwrap_or(false);
    OpenOptions::new()
        .create(true)
        .append(!too_big)
        .write(true)
        .truncate(too_big)
        .open(path)
        .ok()
}

pub fn write(message: &str) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = now.as_secs() % 86_400;
    let line = format!(
        "{:02}:{:02}:{:02}.{:03}Z {}\n",
        secs / 3600,
        secs / 60 % 60,
        secs % 60,
        now.subsec_millis(),
        message
    );
    let mut file = FILE.lock().unwrap_or_else(|e| e.into_inner());
    if file.is_none() {
        *file = open();
    }
    if let Some(f) = file.as_mut() {
        let _ = f.write_all(line.as_bytes());
    }
}

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => { $crate::log::write(&format!($($arg)*)) };
}
