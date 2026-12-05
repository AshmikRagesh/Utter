pub mod audio;
pub mod cleanup;
pub mod log;
pub mod model;
pub mod notch;
pub mod paste;
pub mod store;
pub mod transcribe;

use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

/// How long the talk key must be held before it counts as "talk" rather
/// than a tap, a typed "b" or a shortcut.
const HOLD_MS: i32 = 250;
/// Below this loudness we assume nobody spoke (and skip Whisper, which
/// otherwise tends to invent "Thank you." from silence).
const SILENCE_PEAK: f32 = 0.015;
/// Shortest recording worth transcribing.
const MIN_SECONDS: f32 = 0.3;

static APP: OnceLock<AppHandle> = OnceLock::new();

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Phase {
    Idle,
    Recording,
    Transcribing,
}

/// Most dictations kept on disk.
const MAX_HISTORY: usize = 10_000;

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    text: String,
    at_ms: u64,
    audio_seconds: f32,
    took_ms: u64,
}

/// The mic opens on a background thread, so a stop can arrive while it's
/// still starting; `Starting` remembers that.
enum Rec {
    None,
    Starting { stop: Option<bool> },
    Running(audio::Recording),
}

/// The key that starts dictation. Ids match `Hotkey` in KeyTap.swift.
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Hotkey {
    #[default]
    Fn,
    RightOption,
    RightCommand,
    B,
}

impl Hotkey {
    fn id(self) -> &'static str {
        match self {
            Hotkey::Fn => "fn",
            Hotkey::RightOption => "right_option",
            Hotkey::RightCommand => "right_command",
            Hotkey::B => "b",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Hotkey::Fn => "fn",
            Hotkey::RightOption => "right ⌥",
            Hotkey::RightCommand => "right ⌘",
            Hotkey::B => "B",
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    language: String,
    vocabulary: String,
    hotkey: Hotkey,
}

impl Default for Settings {
    fn default() -> Self {
        Self { language: "en".into(), vocabulary: String::new(), hotkey: Hotkey::Fn }
    }
}

struct AppState {
    rec: Mutex<Rec>,
    engine: transcribe::Engine,
    history: Mutex<Vec<Entry>>,
    language: Mutex<String>,
    vocabulary: Mutex<String>,
    hotkey: Mutex<Hotkey>,
    model_loading: Mutex<bool>,
    model_name: Mutex<String>,
    user_name: String,
}

#[derive(Serialize)]
struct Status {
    phase: Phase,
    model_downloaded: bool,
    model_ready: bool,
    model_loading: bool,
    model_name: String,
    history: Vec<Entry>,
    language: String,
    vocabulary: String,
    accessibility: bool,
    microphone: notch::MicAccess,
    user_name: String,
    hotkey: Hotkey,
    /// What macOS does on its own when fn is pressed (see `notch::fn_usage`).
    fn_usage: i32,
}

fn app() -> &'static AppHandle {
    APP.get().expect("app not ready")
}

fn set_phase(phase: Phase) {
    let _ = app().emit("phase", phase);
}

fn report_error(message: impl Into<String>) {
    let _ = app().emit("app-error", message.into());
}

// ---------- called by the Swift notch widget ----------

extern "C" fn on_start() {
    log!("start");
    let state = app().state::<AppState>();
    {
        let mut rec = state.rec.lock().unwrap();
        if !matches!(*rec, Rec::None) {
            log!("start ignored: already recording");
            return;
        }
        if !state.engine.is_loaded() {
            drop(rec);
            if *state.model_loading.lock().unwrap() {
                notch::problem(notch::Problem::ModelLoading, "");
            } else {
                notch::problem(notch::Problem::ModelMissing, "");
            }
            return;
        }
        *rec = Rec::Starting { stop: None };
    }

    std::thread::spawn(|| {
        let state = app().state::<AppState>();
        let started = audio::Recording::start(notch::level);
        let mut rec = state.rec.lock().unwrap();
        match started {
            Ok(recording) => match std::mem::replace(&mut *rec, Rec::None) {
                Rec::Starting { stop: Some(transcribe) } => {
                    drop(rec);
                    finish(recording.stop(), transcribe);
                }
                _ => {
                    *rec = Rec::Running(recording);
                    drop(rec);
                    set_phase(Phase::Recording);
                }
            },
            Err(e) => {
                *rec = Rec::None;
                drop(rec);
                notch::problem(notch::Problem::Microphone, &e.to_string());
            }
        }
    });
}

extern "C" fn on_stop(transcribe: bool) {
    log!("stop (transcribe: {transcribe})");
    let state = app().state::<AppState>();
    let mut rec = state.rec.lock().unwrap();
    match std::mem::replace(&mut *rec, Rec::None) {
        Rec::Running(recording) => {
            drop(rec);
            finish(recording.stop(), transcribe);
        }
        Rec::Starting { .. } => *rec = Rec::Starting { stop: Some(transcribe) },
        Rec::None => {
            drop(rec);
            if transcribe {
                notch::result("");
            }
        }
    }
}

fn finish(captured: audio::Captured, transcribe: bool) {
    log!(
        "captured {:.2}s at {} Hz, peak {:.4}",
        captured.seconds(),
        captured.sample_rate,
        captured.peak
    );
    if !transcribe {
        set_phase(Phase::Idle);
        return;
    }
    if captured.seconds() < MIN_SECONDS || captured.peak < SILENCE_PEAK {
        log!(
            "skipped: {}",
            if captured.peak == 0.0 { "the mic delivered pure silence (access blocked?)" } else { "too short or too quiet" }
        );
        set_phase(Phase::Idle);
        notch::result("");
        return;
    }
    set_phase(Phase::Transcribing);
    std::thread::spawn(move || {
        let state = app().state::<AppState>();
        let started = Instant::now();
        let audio_seconds = captured.seconds();
        let pcm = audio::pad_for_whisper(audio::resample_to_16k(&captured.samples, captured.sample_rate));
        let language = state.language.lock().unwrap().clone();
        let vocabulary = state.vocabulary.lock().unwrap().clone();

        match state.engine.transcribe(&pcm, &language, &vocabulary) {
            Ok(raw) => {
                let text = cleanup::clean(&raw);
                log!(
                    "transcribed {:.2}s in {} ms: {} chars raw, {} after cleanup",
                    audio_seconds,
                    started.elapsed().as_millis(),
                    raw.chars().count(),
                    text.chars().count()
                );
                notch::result(&text);
                if !text.is_empty() {
                    let entry = Entry {
                        text,
                        at_ms: SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64,
                        audio_seconds,
                        took_ms: started.elapsed().as_millis() as u64,
                    };
                    let mut history = state.history.lock().unwrap();
                    history.insert(0, entry.clone());
                    history.truncate(MAX_HISTORY);
                    store::save(app(), store::HISTORY, &*history);
                    drop(history);
                    let _ = app().emit("transcript", entry);
                }
            }
            Err(e) => notch::problem(notch::Problem::Transcription, &e.to_string()),
        }
        set_phase(Phase::Idle);
    });
}

// ---------- model ----------

fn load_model_in_background(app: &AppHandle) {
    let Some(path) = model::installed_model(app) else {
        return;
    };
    let state = app.state::<AppState>();
    {
        let mut loading = state.model_loading.lock().unwrap();
        if *loading || state.engine.is_loaded() {
            return;
        }
        *loading = true;
    }
    *state.model_name.lock().unwrap() = model::label(&path).to_string();
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let started = Instant::now();
        log!("loading model {}", path.display());
        let result = state.engine.load(&path);
        *state.model_loading.lock().unwrap() = false;
        match result {
            Ok(()) => {
                log!("model ready in {} ms", started.elapsed().as_millis());
                // The first run on the GPU compiles its shaders (~1 s). Do it
                // now on silence, so the first real dictation is fast.
                let warm = Instant::now();
                let _ = state.engine.transcribe(&audio::pad_for_whisper(Vec::new()), "en", "");
                log!("warmed up in {} ms", warm.elapsed().as_millis());
                let _ = app.emit("model-ready", true);
            }
            Err(e) => {
                log!("model failed to load: {e}");
                report_error(e.to_string());
            }
        }
    });
}

// ---------- commands for the settings window ----------

#[tauri::command]
fn get_status(app: AppHandle, state: State<AppState>) -> Status {
    let recording = !matches!(*state.rec.lock().unwrap(), Rec::None);
    Status {
        phase: if recording { Phase::Recording } else { Phase::Idle },
        model_downloaded: model::installed_model(&app).is_some(),
        model_ready: state.engine.is_loaded(),
        model_loading: *state.model_loading.lock().unwrap(),
        model_name: state.model_name.lock().unwrap().clone(),
        history: state.history.lock().unwrap().clone(),
        language: state.language.lock().unwrap().clone(),
        vocabulary: state.vocabulary.lock().unwrap().clone(),
        accessibility: notch::accessibility_granted(),
        microphone: notch::microphone(),
        user_name: state.user_name.clone(),
        hotkey: *state.hotkey.lock().unwrap(),
        fn_usage: notch::fn_usage(),
    }
}

#[tauri::command]
async fn download_model(app: AppHandle) -> Result<(), String> {
    model::download(&app).await.map_err(|e| e.to_string())?;
    load_model_in_background(&app);
    Ok(())
}

#[tauri::command]
fn set_language(app: AppHandle, state: State<AppState>, language: String) {
    *state.language.lock().unwrap() = language;
    save_settings(&app, &state);
}

#[tauri::command]
fn set_vocabulary(app: AppHandle, state: State<AppState>, vocabulary: String) {
    *state.vocabulary.lock().unwrap() = vocabulary;
    save_settings(&app, &state);
}

#[tauri::command]
fn set_hotkey(app: AppHandle, state: State<AppState>, hotkey: Hotkey) {
    *state.hotkey.lock().unwrap() = hotkey;
    use_hotkey(&app, hotkey);
    save_settings(&app, &state);
}

/// Tells the key listener and the menu bar icon which key to use.
fn use_hotkey(app: &AppHandle, hotkey: Hotkey) {
    notch::set_hotkey(hotkey.id());
    if let Some(tray) = app.tray_by_id("utter") {
        let _ = tray.set_tooltip(Some(tray_tooltip(hotkey)));
    }
}

fn tray_tooltip(hotkey: Hotkey) -> String {
    format!("Utter: hold {} to talk", hotkey.label())
}

fn save_settings(app: &AppHandle, state: &AppState) {
    let settings = Settings {
        language: state.language.lock().unwrap().clone(),
        vocabulary: state.vocabulary.lock().unwrap().clone(),
        hotkey: *state.hotkey.lock().unwrap(),
    };
    store::save(app, store::SETTINGS, &settings);
}

#[tauri::command]
fn delete_entry(app: AppHandle, state: State<AppState>, at_ms: u64) {
    let mut history = state.history.lock().unwrap();
    history.retain(|e| e.at_ms != at_ms);
    store::save(&app, store::HISTORY, &*history);
}

#[tauri::command]
fn clear_history(app: AppHandle, state: State<AppState>) {
    let mut history = state.history.lock().unwrap();
    history.clear();
    store::save(&app, store::HISTORY, &*history);
}

/// The user's first name from macOS, for the greeting. Empty if unknown.
fn first_name() -> String {
    std::process::Command::new("id")
        .arg("-F")
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .and_then(|name| name.split_whitespace().next().map(str::to_string))
        .unwrap_or_default()
}

fn open_settings_pane(pane: &str) {
    open_url(&format!("x-apple.systempreferences:com.apple.preference.security?{pane}"));
}

fn open_url(url: &str) {
    let _ = std::process::Command::new("open").arg(url).spawn();
}

/// Where "Press 🌐 key to" lives, so fn can be left to Utter.
#[tauri::command]
fn open_keyboard_settings() {
    open_url("x-apple.systempreferences:com.apple.Keyboard-Settings.extension");
}

#[tauri::command]
fn open_accessibility_settings() {
    open_settings_pane("Privacy_Accessibility");
}

#[tauri::command]
fn allow_microphone() {
    // Ask first; once answered, macOS only lets the user change it in Settings.
    match notch::microphone() {
        notch::MicAccess::NotAsked => notch::request_microphone(),
        _ => open_settings_pane("Privacy_Microphone"),
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Menu bar icon: the way back to Utter once its window is closed.
fn build_tray(app: &tauri::App, hotkey: Hotkey) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::TrayIconBuilder;

    let open = MenuItem::with_id(app, "open", "Open Utter", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Utter", true, Some("CmdOrCtrl+Q"))?;
    let menu = Menu::with_items(app, &[&open, &separator, &quit])?;
    let mut tray = TrayIconBuilder::with_id("utter")
        .tooltip(tray_tooltip(hotkey))
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main_window(app),
            "quit" => app.exit(0),
            _ => {}
        });
    // The mark alone, black on clear: macOS tints it to match the menu bar.
    match tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png")) {
        Ok(icon) => tray = tray.icon_templated(icon),
        Err(_) => {
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
        }
    }
    tray.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        // Closing the window hides it; Utter keeps listening for the talk key.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .manage(AppState {
            rec: Mutex::new(Rec::None),
            engine: transcribe::Engine::default(),
            history: Mutex::new(Vec::new()),
            language: Mutex::new("en".into()),
            vocabulary: Mutex::new(String::new()),
            hotkey: Mutex::new(Hotkey::Fn),
            model_loading: Mutex::new(false),
            model_name: Mutex::new(String::new()),
            user_name: first_name(),
        })
        .setup(|app| {
            let _ = APP.set(app.handle().clone());
            log!("Utter {} starting", app.package_info().version);
            {
                let state = app.state::<AppState>();
                if let Some(history) = store::load::<Vec<Entry>>(app.handle(), store::HISTORY) {
                    log!("loaded {} dictations", history.len());
                    *state.history.lock().unwrap() = history;
                }
                if let Some(settings) = store::load::<Settings>(app.handle(), store::SETTINGS) {
                    *state.language.lock().unwrap() = settings.language;
                    *state.vocabulary.lock().unwrap() = settings.vocabulary;
                    *state.hotkey.lock().unwrap() = settings.hotkey;
                }
            }
            let hotkey = *app.state::<AppState>().hotkey.lock().unwrap();
            #[cfg(target_os = "macos")]
            notch::setup(on_start, on_stop, HOLD_MS);
            notch::set_hotkey(hotkey.id());
            load_model_in_background(app.handle());
            build_tray(app, hotkey)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_status,
            download_model,
            set_language,
            set_vocabulary,
            set_hotkey,
            delete_entry,
            clear_history,
            open_accessibility_settings,
            open_keyboard_settings,
            allow_microphone
        ])
        .build(tauri::generate_context!())
        .expect("error while starting Utter");

    app.run(|app, event| match event {
        // Clicking Utter in the Dock or Finder brings the window back.
        tauri::RunEvent::Reopen { .. } => show_main_window(app),
        tauri::RunEvent::Exit => {
            log!("quitting");
            app.state::<AppState>().engine.unload()
        }
        _ => {}
    });
}
