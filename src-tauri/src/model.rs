//! Downloads the models once, on first launch, with no choices: Parakeet
//! for English and IndicConformer for the 22 Indian languages (1.3 GB),
//! IndicXlit for writing them in English letters (46 MB), and
//! the smart formatting model (1.1 GB) where Apple Intelligence can't do
//! it, behind one progress bar. After that the app is fully offline.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use futures_util::StreamExt;
use tauri::{AppHandle, Emitter, Manager};
use tokio::io::AsyncWriteExt;

fn models_dir(app: &AppHandle) -> PathBuf {
    app.path().app_data_dir().expect("no app data folder").join("models")
}

/// Where Parakeet (parakeet.rs) lives.
pub fn parakeet_dir(app: &AppHandle) -> PathBuf {
    models_dir(app).join("parakeet")
}

/// Where the Indian languages model (indic.rs) lives.
pub fn indic_dir(app: &AppHandle) -> PathBuf {
    models_dir(app).join("indic-22")
}

/// Where the English letters model (xlit.rs) lives.
pub fn xlit_dir(app: &AppHandle) -> PathBuf {
    models_dir(app).join("xlit")
}

/// Both speech models are on this Mac.
pub fn installed() -> bool {
    crate::parakeet::PARAKEET.installed() && crate::indic::INDIC.installed()
}

#[derive(Clone, serde::Serialize)]
pub struct Progress {
    pub downloaded: u64,
    pub total: u64,
}

/// Smart formatting needs its own model: no Apple Intelligence here, and
/// this build has llama-server to run it.
fn format_model_wanted() -> bool {
    !crate::formatter::apple_available() && crate::formatter::available()
}

/// Everything Utter downloads is here.
pub fn all_installed(app: &AppHandle) -> bool {
    installed() && crate::xlit::XLIT.installed() && (!format_model_wanted() || format_model(app).is_some())
}

/// Deletes models earlier versions of Utter used and this one doesn't
/// (Whisper, the per-language packs, the bigger formatting model): about
/// 4 GB back.
pub fn remove_old(app: &AppHandle) {
    let dir = models_dir(app);
    let Ok(entries) = std::fs::read_dir(&dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let old = (name.starts_with("ggml-") && name.ends_with(".bin"))
            || name == "indic"
            || name == "Qwen3-4B-Instruct-2507-Q4_K_M.gguf";
        if old {
            let path = entry.path();
            let removed = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
            if removed.is_ok() {
                crate::log!("removed {name}, which this version doesn't use");
            }
        }
    }
}

/// The smart formatting model, if it's downloaded.
pub fn format_model(app: &AppHandle) -> Option<PathBuf> {
    let path = models_dir(app).join(crate::formatter::MODEL_FILE);
    path.exists().then_some(path)
}

/// Downloads whatever of the speech models is missing, reporting overall
/// progress as `download-progress`.
pub async fn download(app: &AppHandle) -> Result<()> {
    let mut wanted: Vec<(String, PathBuf, u64)> = Vec::new();
    let parakeet = crate::parakeet::files().into_iter().zip(crate::parakeet::FILES.iter().map(|(_, size)| *size));
    for ((url, file), size) in parakeet {
        wanted.push((url, parakeet_dir(app).join(file), size));
    }
    let indic = crate::indic::files().into_iter().zip(crate::indic::FILES.iter().map(|(_, size)| *size));
    for ((url, file), size) in indic {
        wanted.push((url, indic_dir(app).join(file), size));
    }
    let xlit = crate::xlit::files().into_iter().zip(crate::xlit::FILES.iter().map(|(_, size)| *size));
    for ((url, file), size) in xlit {
        wanted.push((url, xlit_dir(app).join(file), size));
    }
    if format_model_wanted() {
        let file = models_dir(app).join(crate::formatter::MODEL_FILE);
        wanted.push((crate::formatter::MODEL_URL.into(), file, crate::formatter::MODEL_BYTES));
    }
    let total: u64 = wanted.iter().map(|(_, _, size)| size).sum();
    let mut done: u64 = wanted.iter().filter(|(_, dest, _)| dest.exists()).map(|(_, _, size)| size).sum();
    check_space(&models_dir(app), total - done)?;
    for (url, dest, size) in wanted {
        if dest.exists() {
            continue;
        }
        let before = done;
        download_file(app, &url, &dest, |p: Progress| {
            let _ = app.emit("download-progress", Progress { downloaded: before + p.downloaded, total });
        })
        .await?;
        done += size;
        // The speech models come first: you can talk as soon as they're
        // here, while English letters and smart formatting finish.
        if installed() {
            crate::load_model_in_background(app);
        }
    }
    let _ = app.emit("download-progress", Progress { downloaded: total, total });
    Ok(())
}

/// Stops before a download that can't fit, with room to spare for the
/// partial file and the Mac itself.
fn check_space(dir: &std::path::Path, needed: u64) -> Result<()> {
    if needed == 0 {
        return Ok(());
    }
    let _ = std::fs::create_dir_all(dir);
    let free = std::process::Command::new("df")
        .args(["-k"])
        .arg(dir)
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .and_then(|text| text.lines().nth(1).and_then(|line| line.split_whitespace().nth(3)?.parse::<u64>().ok()))
        .map(|kb| kb * 1024);
    let spare = 500 * 1024 * 1024;
    match free {
        Some(free) if free < needed + spare => Err(anyhow!(
            "Utter needs {:.1} GB free to download its models, and this Mac has {:.1} GB. Free up some space, then try again.",
            (needed + spare) as f64 / 1e9,
            free as f64 / 1e9
        )),
        _ => Ok(()),
    }
}

/// Files being downloaded now: the setup screen and the launch check
/// mustn't write the same file at once.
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

/// Tries a few times, carrying on from where a broken download stopped:
/// a dropped Wi-Fi mustn't mean starting 700 MB over.
async fn download_once(url: &str, dest: &std::path::Path, emit: impl Fn(Progress)) -> Result<PathBuf> {
    let mut last = anyhow!("The download didn't start.");
    for attempt in 0..4 {
        if attempt > 0 {
            let wait = [0, 2, 5, 10][attempt];
            crate::log!("download: retrying in {wait} s ({last:#})");
            tokio::time::sleep(Duration::from_secs(wait)).await;
        }
        match download_part(url, dest, &emit).await {
            Ok(path) => return Ok(path),
            Err(e) => last = e,
        }
    }
    Err(anyhow!("The download kept failing ({last:#}). Check your internet connection and try again."))
}

async fn download_part(url: &str, dest: &std::path::Path, emit: &impl Fn(Progress)) -> Result<PathBuf> {
    let dir = dest.parent().ok_or_else(|| anyhow!("Nowhere to save the download"))?;
    tokio::fs::create_dir_all(dir).await?;
    let file_name = dest.file_name().unwrap_or_default().to_string_lossy();
    let partial = dir.join(format!("{file_name}.part"));
    let dest = dest.to_path_buf();

    let have = tokio::fs::metadata(&partial).await.map(|m| m.len()).unwrap_or(0);
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(30))
        .build()?;
    let mut request = client.get(url);
    if have > 0 {
        request = request.header(reqwest::header::RANGE, format!("bytes={have}-"));
    }
    let response = request.send().await?;
    if response.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
        // The partial file doesn't match what's there now: start over.
        let _ = tokio::fs::remove_file(&partial).await;
        return Err(anyhow!("the partial download didn't match"));
    }
    let response = response.error_for_status()?;
    let resumed = have > 0 && response.status() == reqwest::StatusCode::PARTIAL_CONTENT;
    let total = response.content_length().unwrap_or(0) + if resumed { have } else { 0 };
    let mut file = if resumed {
        tokio::fs::OpenOptions::new().append(true).open(&partial).await?
    } else {
        tokio::fs::File::create(&partial).await?
    };
    let mut stream = response.bytes_stream();
    let mut downloaded = if resumed { have } else { 0 };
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
        return Err(anyhow!("the connection dropped at {downloaded} of {total} bytes"));
    }
    tokio::fs::rename(&partial, &dest).await?;
    emit(Progress { downloaded, total });
    Ok(dest)
}
