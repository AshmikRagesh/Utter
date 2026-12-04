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

pub async fn download(app: &AppHandle) -> Result<PathBuf> {
    let dest = model_path(app);
    let dir = dest.parent().unwrap().to_path_buf();
    tokio::fs::create_dir_all(&dir).await?;
    let partial = dir.join(format!("{MODEL_FILE}.part"));

    let response = reqwest::get(MODEL_URL).await?.error_for_status()?;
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
            let _ = app.emit("download-progress", Progress { downloaded, total });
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
    let _ = app.emit("download-progress", Progress { downloaded, total });
    Ok(dest)
}
