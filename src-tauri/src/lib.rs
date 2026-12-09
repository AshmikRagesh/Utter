pub mod audio;
pub mod cleanup;
pub mod formatter;
pub mod indic;
pub mod live;
pub mod log;
pub mod model;
pub mod notch;
pub mod parakeet;
pub mod paste;
pub mod store;
pub mod transcribe;
pub mod vad;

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
/// After this long unused, macOS lets the GPU and Whisper's memory go cold and
/// the next transcription takes 2–3 s instead of 0.7 s, so the talk key warms
/// Whisper up while you speak.
const WARM_FOR: std::time::Duration = std::time::Duration::from_secs(3 * 60);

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
    /// Recording, with the thread that transcribes as you talk.
    Running(audio::Recording, Option<live::Session>),
}

/// A shortcut, as KeyTap.swift reads and records it: a keycode, generic
/// modifier flags (0 for a modifier key on its own) and how it's written.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Shortcut {
    code: i64,
    mods: u64,
    label: String,
}

impl Shortcut {
    fn new(code: i64, label: &str) -> Self {
        Self { code, mods: 0, label: label.into() }
    }
}

/// What each action is bound to.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Shortcuts {
    /// Hold to talk.
    talk: Shortcut,
    /// Start or finish hands-free; None means double-tap the talk key.
    hands_free: Option<Shortcut>,
    /// Stop without pasting while the island is up.
    cancel: Shortcut,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self { talk: Shortcut::new(63, "fn"), hands_free: None, cancel: Shortcut::new(53, "Esc") }
    }
}

/// The talk key as settings.json stored it before shortcuts could be recorded.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum LegacyHotkey {
    Fn,
    RightOption,
    RightCommand,
    B,
}

impl LegacyHotkey {
    fn shortcut(self) -> Shortcut {
        match self {
            LegacyHotkey::Fn => Shortcut::new(63, "fn"),
            LegacyHotkey::RightOption => Shortcut::new(61, "right ⌥"),
            LegacyHotkey::RightCommand => Shortcut::new(54, "right ⌘"),
            LegacyHotkey::B => Shortcut::new(11, "B"),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    /// The languages you speak, as Whisper codes ("en", "ml", "hi"). Empty:
    /// any language, detected each time.
    languages: Option<Vec<String>>,
    /// Before languages: one language, or "auto".
    #[serde(skip_serializing)]
    language: Option<String>,
    vocabulary: String,
    shortcuts: Option<Shortcuts>,
    /// Smart formatting (formatter.rs), used once its model is downloaded.
    formatting: bool,
    /// Your dictionary's corrections: "what Utter writes" → "what you want".
    replacements: Vec<cleanup::Replacement>,
    /// Which microphone to record from (audio::pick_device).
    microphone: String,
    /// Lower other sound while you talk.
    duck: bool,
    /// Write English with Parakeet (parakeet.rs) once it's downloaded.
    parakeet: bool,
    #[serde(skip_serializing)]
    hotkey: Option<LegacyHotkey>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            languages: None,
            language: None,
            vocabulary: String::new(),
            shortcuts: None,
            formatting: true,
            replacements: Vec::new(),
            microphone: audio::BUILT_IN.into(),
            duck: true,
            parakeet: true,
            hotkey: None,
        }
    }
}

impl Settings {
    fn languages(&self) -> Vec<String> {
        if let Some(languages) = &self.languages {
            return languages.clone();
        }
        // One language used to be the only choice, and English the default,
        // so English or "auto" meant "not chosen": detect any language now.
        match self.language.as_deref() {
            None | Some("auto" | "en") => Vec::new(),
            Some(code) => vec![code.to_string()],
        }
    }

    fn shortcuts(&self) -> Shortcuts {
        if let Some(s) = &self.shortcuts {
            return s.clone();
        }
        let mut s = Shortcuts::default();
        if let Some(old) = self.hotkey {
            s.talk = old.shortcut();
        }
        s
    }
}

struct AppState {
    rec: Mutex<Rec>,
    engine: transcribe::Engine,
    vad: vad::Vad,
    /// When Whisper last ran (a dictation or a warm-up).
    whisper_used: Mutex<Instant>,
    history: Mutex<Vec<Entry>>,
    languages: Mutex<Vec<String>>,
    vocabulary: Mutex<String>,
    shortcuts: Mutex<Shortcuts>,
    formatting: Mutex<bool>,
    replacements: Mutex<Vec<cleanup::Replacement>>,
    microphone: Mutex<String>,
    duck: Mutex<bool>,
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
    languages: Vec<String>,
    /// Languages whose pack (indic.rs) is downloaded.
    packs: Vec<String>,
    vocabulary: String,
    accessibility: bool,
    microphone: notch::MicAccess,
    user_name: String,
    shortcuts: Shortcuts,
    /// What macOS does on its own when fn is pressed (see `notch::fn_usage`).
    fn_usage: i32,
    /// This build has llama-server inside, so smart formatting can work.
    format_available: bool,
    format_downloaded: bool,
    formatting: bool,
    parakeet_downloaded: bool,
    parakeet: bool,
    replacements: Vec<cleanup::Replacement>,
    /// The chosen microphone (audio::BUILT_IN, audio::SYSTEM or a name),
    /// and those connected now.
    mic_choice: String,
    microphones: Vec<String>,
    duck: bool,
}

fn app() -> &'static AppHandle {
    APP.get().expect("app not ready")
}

fn state() -> &'static AppState {
    app().state::<AppState>().inner()
}

/// Test mode (`defaults write app.utter.desktop utter.testaudio /path/a.wav,/path/b.wav`,
/// then launch Utter): the mic plays these files instead, one per dictation,
/// so the whole app can be checked without talking. See the README.
fn test_files() -> &'static [std::path::PathBuf] {
    static FILES: OnceLock<Vec<std::path::PathBuf>> = OnceLock::new();
    FILES.get_or_init(|| {
        let out = std::process::Command::new("defaults").args(["read", "app.utter.desktop", "utter.testaudio"]).output();
        let list = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        list.trim().split(',').map(str::trim).filter(|f| !f.is_empty()).map(std::path::PathBuf::from).collect()
    })
}

static TEST_OVER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static TEST_INDEX: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// The test file for this dictation, in test mode.
fn test_audio() -> Option<std::path::PathBuf> {
    // After the test files have played, back to the mic: a test must never
    // leave Utter deaf to you.
    if TEST_OVER.load(std::sync::atomic::Ordering::SeqCst) {
        return None;
    }
    let files = test_files();
    files.get(TEST_INDEX.load(std::sync::atomic::Ordering::SeqCst) % files.len().max(1)).cloned()
}

/// Plays each test file as one hands-free dictation, a few seconds apart.
fn run_test_dictations() {
    if test_files().is_empty() {
        return;
    }
    std::thread::spawn(|| {
        for (i, file) in test_files().iter().enumerate() {
            TEST_INDEX.store(i, std::sync::atomic::Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_secs(4));
            let seconds = audio::read_wav(file).map(|(s, rate)| s.len() as f64 / rate as f64).unwrap_or(3.0);
            log!("test: dictating {}", file.display());
            notch::test_talk(seconds + 0.6);
            // Its length, then time for the text to arrive and the island to close.
            std::thread::sleep(std::time::Duration::from_secs_f64(seconds + 12.0));
        }
        TEST_OVER.store(true, std::sync::atomic::Ordering::SeqCst);
        log!("test: done, listening to the mic again");
    });
}

fn set_phase(phase: Phase) {
    let _ = app().emit("phase", phase);
}

fn report_error(message: impl Into<String>) {
    let _ = app().emit("app-error", message.into());
}

/// The formatting model, when smart formatting is on and can run.
fn formatting_model(app: &AppHandle) -> Option<std::path::PathBuf> {
    let on = *app.state::<AppState>().formatting.lock().unwrap();
    if on && formatter::available() { model::format_model(app) } else { None }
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
    // Load the formatting model while you talk, so it's ready when you stop.
    if let Some(model) = formatting_model(app()) {
        formatter::FORMATTER.prepare(model, state.vocabulary.lock().unwrap().clone());
    }
    let cold = {
        let mut used = state.whisper_used.lock().unwrap();
        let cold = used.elapsed() > WARM_FOR;
        *used = Instant::now();
        cold
    };
    if cold {
        std::thread::spawn(|| {
            let started = Instant::now();
            let _ = app().state::<AppState>().engine.transcribe(&audio::pad_for_whisper(Vec::new()), &["en".to_string()], "", "");
            log!("warmed Whisper up in {} ms", started.elapsed().as_millis());
        });
    }

    std::thread::spawn(|| {
        let state = app().state::<AppState>();
        let started = match test_audio() {
            Some(file) => audio::Recording::from_file(&file, notch::level),
            None => audio::Recording::start(&state.microphone.lock().unwrap().clone(), notch::level),
        };
        let mut rec = state.rec.lock().unwrap();
        match started {
            Ok(recording) => match std::mem::replace(&mut *rec, Rec::None) {
                Rec::Starting { stop: Some(transcribe) } => {
                    drop(rec);
                    finish(recording.stop(), live::Progress::default(), transcribe, Instant::now());
                }
                _ => {
                    let context = live::Context {
                        languages: state.languages.lock().unwrap().clone(),
                        vocabulary: state.vocabulary.lock().unwrap().clone(),
                        format_model: formatting_model(app()),
                    };
                    let session = live::Session::start(recording.tap(), context, notch::live);
                    *rec = Rec::Running(recording, Some(session));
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
    let stopped = Instant::now();
    log!("stop (transcribe: {transcribe})");
    let state = app().state::<AppState>();
    let mut rec = state.rec.lock().unwrap();
    match std::mem::replace(&mut *rec, Rec::None) {
        Rec::Running(recording, session) => {
            drop(rec);
            // The live thread stops after the piece it's on; what it wrote down
            // for good doesn't need transcribing again.
            let progress = session.map(live::Session::finish).unwrap_or_default();
            finish(recording.stop(), progress, transcribe, stopped);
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

/// `stopped` is when you let go of the key, for the log's timing.
fn finish(captured: audio::Captured, progress: live::Progress, transcribe: bool, stopped: Instant) {
    log!(
        "captured {:.2}s at {} Hz, peak {:.4}, {:.2}s already written down",
        captured.seconds(),
        captured.sample_rate,
        captured.peak,
        progress.committed as f32 / captured.sample_rate.max(1) as f32
    );
    if !transcribe {
        set_phase(Phase::Idle);
        return;
    }
    let state = state();
    // Without the voice detector, fall back to a loudness check.
    let too_quiet = !state.vad.is_loaded() && captured.peak < SILENCE_PEAK;
    if progress.text.is_empty() && (captured.seconds() < MIN_SECONDS || too_quiet || captured.peak == 0.0) {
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
        let started = Instant::now();
        let audio_seconds = captured.seconds();
        let mut languages = state.languages.lock().unwrap().clone();
        let vocabulary = state.vocabulary.lock().unwrap().clone();
        // Only the audio after the last committed piece is left.
        let rest = captured.samples.get(progress.committed..).unwrap_or_default();
        let mut pcm = audio::resample_to_16k(rest, captured.sample_rate);
        // Nobody spoke (noise, typing, a breath): transcribe nothing rather than
        // let Whisper make something up. Otherwise drop the silence around the speech.
        let mut speech = true;
        if state.vad.is_loaded() {
            match state.vad.speech(&pcm) {
                Ok(Some(range)) => pcm = pcm[range].to_vec(),
                Ok(None) => speech = false,
                Err(e) => log!("{e:#}"),
            }
        }
        let rest_seconds = pcm.len() as f32 / 16e3;
        // The language you were heard speaking while you talked: checking it
        // again here would add a second to every dictation.
        if let Some(language) = &progress.language {
            languages = vec![language.clone()];
        }
        let mut raw = progress.text.clone();
        let mut last = String::new();
        if speech {
            *state.whisper_used.lock().unwrap() = Instant::now();
            match state.engine.transcribe(&audio::pad_for_whisper(pcm), &languages, &vocabulary, &progress.text) {
                Ok(heard) => {
                    last = heard.text;
                    if !raw.is_empty() && !last.is_empty() {
                        raw.push(' ');
                    }
                    raw.push_str(&last);
                }
                Err(e) => {
                    notch::problem(notch::Problem::Transcription, &e.to_string());
                    set_phase(Phase::Idle);
                    return;
                }
            }
        }
        if raw.is_empty() {
            log!("skipped: no speech detected");
            set_phase(Phase::Idle);
            notch::result("");
            return;
        }
        let replacements = state.replacements.lock().unwrap().clone();
        let mut text = cleanup::replace(&cleanup::clean(&raw), &replacements);
        log!(
            "transcribed the last {:.2}s of {:.2}s in {} ms: {} chars raw, {} after cleanup",
            rest_seconds,
            audio_seconds,
            started.elapsed().as_millis(),
            raw.chars().count(),
            text.chars().count()
        );
        if let Some(model) = formatting_model(app()).filter(|_| !text.is_empty()) {
            text = if progress.text.is_empty() {
                formatter::FORMATTER.format(&model, &text, &vocabulary)
            } else {
                // Most of a long dictation was formatted while you talked.
                progress.rolling.finish(&model, &cleanup::clean_piece(&last, &progress.text), &vocabulary)
            };
        }
        // Again after formatting, which may have rewritten a corrected word.
        let text = cleanup::replace(&text, &replacements);
        log!("ready {} ms after you stopped", stopped.elapsed().as_millis());
        // Test mode: the text goes into a file next to the audio (a.wav →
        // a.wav.txt) instead of into your apps and history.
        if let Some(file) = test_audio() {
            let out = format!("{}.txt", file.display());
            let _ = std::fs::write(&out, &text);
            log!("test: wrote {out}");
            notch::result("");
            return;
        }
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
                let _ = state.engine.transcribe(&audio::pad_for_whisper(Vec::new()), &["en".to_string()], "", "");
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
        languages: state.languages.lock().unwrap().clone(),
        packs: indic::PACKS.all_installed(),
        vocabulary: state.vocabulary.lock().unwrap().clone(),
        accessibility: notch::accessibility_granted(),
        microphone: notch::microphone(),
        user_name: state.user_name.clone(),
        shortcuts: state.shortcuts.lock().unwrap().clone(),
        fn_usage: notch::fn_usage(),
        format_available: formatter::available(),
        format_downloaded: model::format_model(&app).is_some(),
        parakeet_downloaded: parakeet::PARAKEET.installed(),
        parakeet: parakeet::ENABLED.load(std::sync::atomic::Ordering::Relaxed),
        formatting: *state.formatting.lock().unwrap(),
        replacements: state.replacements.lock().unwrap().clone(),
        mic_choice: state.microphone.lock().unwrap().clone(),
        microphones: audio::microphones(),
        duck: *state.duck.lock().unwrap(),
    }
}

#[tauri::command]
async fn download_format_model(app: AppHandle) -> Result<(), String> {
    model::download_format_model(&app).await.map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
fn set_replacements(app: AppHandle, state: State<AppState>, replacements: Vec<cleanup::Replacement>) {
    *state.replacements.lock().unwrap() = replacements.into_iter().filter(|r| !r.from.trim().is_empty()).collect();
    save_settings(&app, &state);
}

#[tauri::command]
fn set_microphone(app: AppHandle, state: State<AppState>, microphone: String) {
    log!("microphone: {microphone}");
    *state.microphone.lock().unwrap() = microphone;
    save_settings(&app, &state);
}

#[tauri::command]
fn set_duck(app: AppHandle, state: State<AppState>, on: bool) {
    *state.duck.lock().unwrap() = on;
    notch::set_ducking(on);
    save_settings(&app, &state);
}

#[tauri::command]
fn set_formatting(app: AppHandle, state: State<AppState>, on: bool) {
    *state.formatting.lock().unwrap() = on;
    if !on {
        formatter::FORMATTER.stop();
    }
    save_settings(&app, &state);
}

#[tauri::command]
async fn download_model(app: AppHandle) -> Result<(), String> {
    model::download(&app).await.map_err(|e| e.to_string())?;
    load_model_in_background(&app);
    Ok(())
}

#[tauri::command]
fn set_languages(app: AppHandle, state: State<AppState>, languages: Vec<String>) {
    prepare_packs(&languages);
    prepare_parakeet(&languages);
    *state.languages.lock().unwrap() = languages;
    save_settings(&app, &state);
}

#[tauri::command]
async fn download_parakeet(app: AppHandle) -> Result<(), String> {
    model::download_parakeet(&app).await.map_err(|e| e.to_string())?;
    log!("Parakeet downloaded");
    prepare_parakeet(&app.state::<AppState>().languages.lock().unwrap());
    Ok(())
}

#[tauri::command]
fn set_parakeet(app: AppHandle, state: State<AppState>, on: bool) {
    parakeet::ENABLED.store(on, std::sync::atomic::Ordering::Relaxed);
    prepare_parakeet(&state.languages.lock().unwrap());
    save_settings(&app, &state);
}

/// Loads Parakeet in the background if it will write your English, and
/// lets go of it if not.
fn prepare_parakeet(languages: &[String]) {
    let english = languages.is_empty() || languages.iter().any(|l| l == "en");
    if !(english && parakeet::active()) {
        parakeet::PARAKEET.unload();
        return;
    }
    std::thread::spawn(|| {
        if let Err(e) = parakeet::PARAKEET.prepare() {
            log!("Parakeet: {e:#}");
        }
    });
}

#[tauri::command]
async fn download_pack(app: AppHandle, language: String) -> Result<(), String> {
    if !indic::has_pack(&language) {
        return Err(format!("There's no language pack for {language}"));
    }
    model::download_pack(&app, &language).await.map_err(|e| e.to_string())?;
    log!("{language} language pack downloaded");
    let languages = app.state::<AppState>().languages.lock().unwrap().clone();
    prepare_packs(&languages);
    Ok(())
}

/// Loads the packs of the languages you speak in the background, so the
/// first dictation in one doesn't wait, and lets go of the others.
fn prepare_packs(languages: &[String]) {
    indic::PACKS.keep_only(languages);
    let wanted: Vec<String> = languages.iter().filter(|c| indic::PACKS.installed(c)).cloned().collect();
    std::thread::spawn(move || {
        for code in wanted {
            if let Err(e) = indic::PACKS.prepare(&code) {
                log!("{code} language pack: {e:#}");
            }
        }
    });
}

#[tauri::command]
fn set_vocabulary(app: AppHandle, state: State<AppState>, vocabulary: String) {
    *state.vocabulary.lock().unwrap() = vocabulary;
    save_settings(&app, &state);
}

#[tauri::command]
fn set_shortcuts(app: AppHandle, state: State<AppState>, shortcuts: Shortcuts) {
    use_shortcuts(&app, &shortcuts);
    *state.shortcuts.lock().unwrap() = shortcuts;
    save_settings(&app, &state);
}

/// Waits for the user to press a new shortcut. None if they stopped.
#[tauri::command]
async fn record_shortcut() -> Option<serde_json::Value> {
    let json = tauri::async_runtime::spawn_blocking(notch::record_shortcut).await.ok().flatten()?;
    serde_json::from_str(&json).ok()
}

#[tauri::command]
fn stop_recording() {
    notch::stop_recording();
}

/// Tells the key listener and the menu bar icon which keys to use.
fn use_shortcuts(app: &AppHandle, shortcuts: &Shortcuts) {
    notch::set_shortcuts(&serde_json::to_string(shortcuts).unwrap_or_default());
    if let Some(tray) = app.tray_by_id("utter") {
        let _ = tray.set_tooltip(Some(tray_tooltip(shortcuts)));
    }
}

fn tray_tooltip(shortcuts: &Shortcuts) -> String {
    format!("Utter: hold {} to talk", shortcuts.talk.label)
}

fn save_settings(app: &AppHandle, state: &AppState) {
    let settings = Settings {
        languages: Some(state.languages.lock().unwrap().clone()),
        language: None,
        vocabulary: state.vocabulary.lock().unwrap().clone(),
        shortcuts: Some(state.shortcuts.lock().unwrap().clone()),
        formatting: *state.formatting.lock().unwrap(),
        replacements: state.replacements.lock().unwrap().clone(),
        microphone: state.microphone.lock().unwrap().clone(),
        duck: *state.duck.lock().unwrap(),
        parakeet: parakeet::ENABLED.load(std::sync::atomic::Ordering::Relaxed),
        hotkey: None,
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
fn build_tray(app: &tauri::App, shortcuts: &Shortcuts) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    use tauri::tray::TrayIconBuilder;

    let open = MenuItem::with_id(app, "open", "Open Utter", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Utter", true, Some("CmdOrCtrl+Q"))?;
    let menu = Menu::with_items(app, &[&open, &separator, &quit])?;
    let mut tray = TrayIconBuilder::with_id("utter")
        .tooltip(tray_tooltip(shortcuts))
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
            vad: vad::Vad::default(),
            whisper_used: Mutex::new(Instant::now()),
            history: Mutex::new(Vec::new()),
            languages: Mutex::new(Vec::new()),
            vocabulary: Mutex::new(String::new()),
            shortcuts: Mutex::new(Shortcuts::default()),
            formatting: Mutex::new(true),
            replacements: Mutex::new(Vec::new()),
            microphone: Mutex::new(audio::BUILT_IN.into()),
            duck: Mutex::new(true),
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
                    *state.shortcuts.lock().unwrap() = settings.shortcuts();
                    *state.languages.lock().unwrap() = settings.languages();
                    *state.vocabulary.lock().unwrap() = settings.vocabulary;
                    *state.formatting.lock().unwrap() = settings.formatting;
                    *state.replacements.lock().unwrap() = settings.replacements;
                    *state.microphone.lock().unwrap() = settings.microphone;
                    *state.duck.lock().unwrap() = settings.duck;
                    parakeet::ENABLED.store(settings.parakeet, std::sync::atomic::Ordering::Relaxed);
                }
                notch::set_ducking(*state.duck.lock().unwrap());
            }
            if let Ok(dir) = app.path().app_data_dir() {
                formatter::FORMATTER.setup(&dir);
            }
            indic::PACKS.setup(model::packs_dir(app.handle()));
            prepare_packs(&app.state::<AppState>().languages.lock().unwrap());
            parakeet::PARAKEET.setup(model::parakeet_dir(app.handle()));
            prepare_parakeet(&app.state::<AppState>().languages.lock().unwrap());
            match app.path().resolve(vad::MODEL_FILE, tauri::path::BaseDirectory::Resource) {
                Ok(path) => match app.state::<AppState>().vad.load(&path) {
                    Ok(()) => log!("voice detection ready"),
                    Err(e) => log!("{e:#}"),
                },
                Err(e) => log!("no voice detection model: {e}"),
            }
            let shortcuts = app.state::<AppState>().shortcuts.lock().unwrap().clone();
            #[cfg(target_os = "macos")]
            notch::setup(on_start, on_stop, HOLD_MS);
            notch::set_shortcuts(&serde_json::to_string(&shortcuts).unwrap_or_default());
            load_model_in_background(app.handle());
            run_test_dictations();
            build_tray(app, &shortcuts)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_status,
            download_model,
            download_format_model,
            set_formatting,
            set_replacements,
            set_microphone,
            set_duck,
            set_languages,
            download_pack,
            download_parakeet,
            set_parakeet,
            set_vocabulary,
            set_shortcuts,
            record_shortcut,
            stop_recording,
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
            formatter::FORMATTER.stop();
            app.state::<AppState>().engine.unload()
        }
        _ => {}
    });
}
