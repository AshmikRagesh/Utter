//! Updates from GitHub releases. Utter checks at launch and every 6 hours;
//! when there's a newer version, the window shows "Update" and installing it
//! is one click (download, replace, restart). Each release is signed with
//! the updater key (kept outside the repo), so only real releases install.

use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

/// The newer version found, if any.
static AVAILABLE: Mutex<Option<String>> = Mutex::new(None);

pub fn available() -> Option<String> {
    AVAILABLE.lock().unwrap().clone()
}

/// Checks now, then every 6 hours, quietly.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        // Let the speech models load first.
        tokio::time::sleep(Duration::from_secs(20)).await;
        loop {
            let _ = check(&app).await;
            tokio::time::sleep(Duration::from_secs(6 * 60 * 60)).await;
        }
    });
}

/// Whether there's a newer version; tells the window if so.
async fn check(app: &AppHandle) -> Result<Option<String>, String> {
    let updater = app.updater().map_err(|e| {
        crate::log!("update: no updater ({e})");
        e.to_string()
    })?;
    match updater.check().await {
        Ok(Some(update)) => {
            crate::log!("update: {} available", update.version);
            *AVAILABLE.lock().unwrap() = Some(crate::version_name(&update.version));
            let _ = app.emit("update-available", crate::version_name(&update.version));
            Ok(Some(update.version))
        }
        Ok(None) => {
            crate::log!("update: up to date");
            Ok(None)
        }
        Err(e) => {
            crate::log!("update: check failed ({e})");
            Err(e.to_string())
        }
    }
}

/// "Check for Updates…" in the menu bar menu: says what it found.
pub fn check_from_menu(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let message = match check(&app).await {
            Ok(Some(version)) => format!("Utter {version} is available. Click Update in the sidebar."),
            Ok(None) => format!("Utter is up to date ({}).", crate::version_name(&app.package_info().version.to_string())),
            Err(_) => "Couldn't check for updates. Check your internet connection.".to_string(),
        };
        let _ = app.emit("app-info", message);
    });
}

/// Downloads the update, replaces Utter and restarts it.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let update = updater
        .check()
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Utter is already up to date.".to_string())?;
    crate::log!("update: installing {}", update.version);
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| format!("The update didn't install: {e}"))?;
    crate::log!("update: installed, restarting");
    app.restart();
}
