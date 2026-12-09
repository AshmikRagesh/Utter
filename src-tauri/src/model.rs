//! Downloads the Whisper model once, on first launch. After that the app is
//! fully offline.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use futures_util::StreamExt;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncWriteExt;

/// Whisper large-v3-turbo, 5-bit quantised: 574 MB. Far more accurate than
/// "small" and still fast on Apple Silicon.
pub const MODEL_FILE: &str = "ggml-large-v3-turbo-q5_0.bin";
pub const MODEL_URL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo-q5_0.bin";
/// Older, smaller model still used if it's the only one on disk.
const FALLBACK_FILE: &str = "ggml-small-q5_1.bin";

fn models_dir(app: &AppHandle) -> PathBuf {
    app.path().app_data_dir().expect("no app data folder").join("models")
}

pub fn model_path(app: &AppHandle) -> PathBuf {
    models_dir(app).join(MODEL_FILE)
}

/// The best model that's already downloaded, if any.
pub fn installed_model(app: &AppHandle) -> Option<PathBuf> {
    [MODEL_FILE, FALLBACK_FILE]
        .iter()
        .map(|f| models_dir(app).join(f))
        .find(|p| p.exists())
}

pub fn label(path: &std::path::Path) -> &'static str {
    if path.ends_with(MODEL_FILE) { "Whisper large-v3-turbo" } else { "Whisper small" }
}

#[derive(Clone, serde::Serialize)]
pub struct Progress {
    pub downloaded: u64,
    pub total: u64,
}

/// The smart formatting model, if it's downloaded.
pub fn format_model(app: &AppHandle) -> Option<PathBuf> {
    let path = models_dir(app).join(crate::formatter::MODEL_FILE);
    path.exists().then_some(path)
}

/// Downloads the Whisper model, reporting progress as `download-progress`.
pub async fn download(app: &AppHandle) -> Result<PathBuf> {
    download_file(app, MODEL_URL, &models_dir(app).join(MODEL_FILE), |p| {
        let _ = app.emit("download-progress", p);
    })
    .await
}

/// Downloads the smart formatting model, reporting progress as `format-download-progress`.
pub async fn download_format_model(app: &AppHandle) -> Result<PathBuf> {
    download_file(app, crate::formatter::MODEL_URL, &models_dir(app).join(crate::formatter::MODEL_FILE), |p| {
        let _ = app.emit("format-download-progress", p);
    })
    .await
}

/// Where Parakeet (parakeet.rs) lives.
pub fn parakeet_dir(app: &AppHandle) -> PathBuf {
    models_dir(app).join("parakeet")
}

/// Downloads Parakeet, reporting progress as `parakeet-download-progress`.
pub async fn download_parakeet(app: &AppHandle) -> Result<()> {
    let dir = parakeet_dir(app);
    for (url, file) in crate::parakeet::files() {
        let dest = dir.join(&file);
        if dest.exists() {
            continue;
        }
        download_file(app, &url, &dest, |p: Progress| {
            if file.starts_with("encoder") {
                let _ = app.emit("parakeet-download-progress", p);
            }
        })
        .await?;
    }
    Ok(())
}

/// Where language packs (indic.rs) live.
pub fn packs_dir(app: &AppHandle) -> PathBuf {
    models_dir(app).join("indic")
}

#[derive(Clone, serde::Serialize)]
struct PackProgress {
    language: String,
    downloaded: u64,
    total: u64,
}

/// Downloads `code`'s language pack, reporting progress as `pack-download-progress`.
pub async fn download_pack(app: &AppHandle, code: &str) -> Result<()> {
    let dir = packs_dir(app);
    for (url, file) in crate::indic::pack_files(code) {
        let dest = dir.join(&file);
        if dest.exists() {
            continue;
        }
        download_file(app, &url, &dest, |p: Progress| {
            // The vocabulary is tiny: only the model's progress is shown.
            if file.ends_with(".onnx") {
                let _ = app.emit("pack-download-progress", PackProgress { language: code.into(), downloaded: p.downloaded, total: p.total });
            }
        })
        .await?;
    }
    Ok(())
}

/// Files being downloaded now: two languages sharing a pack mustn't write
/// the same file at once.
static DOWNLOADING: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

async fn download_file(_app: &AppHandle, url: &str, dest: &std::path::Path, emit: impl Fn(Progress)) -> Result<PathBuf> {
    {
        let mut busy = DOWNLOADING.lock().unwrap();
        if busy.iter().any(|p| p == dest) {
            return Err(anyhow!("This is already downloading."));
        }
        busy.push(dest.to_path_buf());
    }
    let result = download_once(url, dest, emit).await;
    DOWNLOADING.lock().unwrap().retain(|p| p != dest);
    result
}

async fn download_once(url: &str, dest: &std::path::Path, emit: impl Fn(Progress)) -> Result<PathBuf> {
    let dir = dest.parent().ok_or_else(|| anyhow!("Nowhere to save the download"))?;
    tokio::fs::create_dir_all(dir).await?;
    let file_name = dest.file_name().unwrap_or_default().to_string_lossy();
    let partial = dir.join(format!("{file_name}.part"));
    let dest = dest.to_path_buf();

    let response = reqwest::get(url).await?.error_for_status()?;
    let total = response.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&partial).await?;
    let mut stream = response.bytes_stream();
    let mut downloaded = 0u64;
    let mut last_emit = Instant::now();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        file.write_all(&chunk).await?;
        downloaded += chunk.len() as u64;
        if last_emit.elapsed() > Duration::from_millis(100) {
            emit(Progress { downloaded, total });
            last_emit = Instant::now();
        }
    }
    file.flush().await?;
    drop(file);

    if total > 0 && downloaded != total {
        let _ = tokio::fs::remove_file(&partial).await;
        return Err(anyhow!("The download was interrupted. Please try again."));
    }
    tokio::fs::rename(&partial, &dest).await?;
    emit(Progress { downloaded, total });
    Ok(dest)
}
