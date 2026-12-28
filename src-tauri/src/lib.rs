pub mod audio;
pub mod cleanup;
pub mod dictionary;
pub mod lists;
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
pub mod update;
pub mod xlit;

use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

/// How long the talk key must be held before it counts as "talk" rather
/// than a tap, a typed "b" or a shortcut.
const HOLD_MS: i32 = 250;
/// Below this loudness we assume nobody spoke (and skip transcribing, which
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

/// What the stats on Home count, per dictation. Kept for good: clearing or
/// trimming history doesn't change your totals or streaks.
#[derive(Clone, Serialize, Deserialize)]
struct Tally {
    at_ms: u64,
    words: u32,
    audio_seconds: f32,
    /// The language it was written down in (none in older tallies), so a
    /// dictation can lean to the one you usually speak.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    language: Option<String>,
}

impl Tally {
    fn of(entry: &Entry) -> Self {
        Self { at_ms: entry.at_ms, words: word_count(&entry.text), audio_seconds: entry.audio_seconds, language: None }
    }
}

/// The language most of your recent dictations are in, if one clearly is.
fn usual_language(state: &AppState) -> Option<String> {
    let tally = state.tally.lock().unwrap();
    transcribe::usual_language(tally.iter().filter_map(|t| t.language.as_deref()))
}

/// Words as Home counts them (`wordCount` in model.ts): sound labels from
/// early versions ("*whistling*", "[music]") aren't words.
fn word_count(text: &str) -> u32 {
    text.split_whitespace()
        .filter(|w| {
            let starred = w.len() > 2 && w.starts_with('*') && w.ends_with('*');
            let bracketed = w.len() > 2 && w.starts_with('[') && w.ends_with(']');
            !starred && !bracketed
        })
        .count() as u32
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
    /// Languages you added on top of the automatic ones
    /// (`transcribe::AUTOMATIC`), as codes ("ur", "mr").
    added_languages: Option<Vec<String>>,
    /// Before Automatic: the languages you picked. Only the ones Automatic
    /// doesn't cover are kept, as added languages.
    #[serde(skip_serializing)]
    languages: Option<Vec<String>>,
    /// Before languages: one language, or "auto".
    #[serde(skip_serializing)]
    language: Option<String>,
    vocabulary: String,
    shortcuts: Option<Shortcuts>,
    /// No longer read: smart formatting is always on. Kept so older
    /// settings files still load.
    #[allow(dead_code)]
    formatting: bool,
    /// Your dictionary's corrections: "what Utter writes" → "what you want".
    replacements: Vec<cleanup::Replacement>,
    /// Which microphone to record from (audio::pick_device).
    microphone: String,
    /// Lower other sound while you talk.
    duck: bool,
    /// Write Indian languages in English letters (Manglish, Hinglish).
    english_letters: bool,
    #[serde(skip_serializing)]
    hotkey: Option<LegacyHotkey>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            added_languages: None,
            languages: None,
            language: None,
            vocabulary: String::new(),
            shortcuts: None,
            formatting: true,
            replacements: Vec::new(),
            microphone: audio::BUILT_IN.into(),
            duck: true,
            english_letters: false,
            hotkey: None,
        }
    }
}

impl Settings {
    /// The languages you added to the automatic ones.
    fn added_languages(&self) -> Vec<String> {
        if let Some(added) = &self.added_languages {
            return transcribe::added(added);
        }
        // From before Automatic: what you picked that it doesn't cover.
        let chosen = match (&self.languages, self.language.as_deref()) {
            (Some(languages), _) => languages.clone(),
            (None, Some(code)) => vec![code.to_string()],
            (None, None) => Vec::new(),
        };
        transcribe::added(&chosen)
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
    history: Mutex<Vec<Entry>>,
    tally: Mutex<Vec<Tally>>,
    /// The languages listened for: the automatic ones and `added_languages`.
    languages: Mutex<Vec<String>>,
    added_languages: Mutex<Vec<String>>,
    vocabulary: Mutex<String>,
    shortcuts: Mutex<Shortcuts>,
    replacements: Mutex<Vec<cleanup::Replacement>>,
    microphone: Mutex<String>,
    duck: Mutex<bool>,
    english_letters: std::sync::atomic::AtomicBool,
    model_loading: Mutex<bool>,
    user_name: String,
}

#[derive(Serialize)]
struct Status {
    phase: Phase,
    /// This version of Utter, for Settings.
    version: String,
    /// A newer version that can be installed.
    update: Option<String>,
    model_downloaded: bool,
    model_ready: bool,
    model_loading: bool,
    history: Vec<Entry>,
    tally: Vec<Tally>,
    languages: Vec<String>,
    added_languages: Vec<String>,
    vocabulary: String,
    accessibility: bool,
    microphone: notch::MicAccess,
    user_name: String,
    shortcuts: Shortcuts,
    /// What macOS does on its own when fn is pressed (see `notch::fn_usage`).
    fn_usage: i32,
    replacements: Vec<cleanup::Replacement>,
    /// The chosen microphone (audio::BUILT_IN, audio::SYSTEM or a name),
    /// and those connected now.
    mic_choice: String,
    microphones: Vec<String>,
    duck: bool,
    english_letters: bool,
}

impl AppState {
    /// Indian languages are written in English letters (and that model is
    /// downloaded).
    fn english_letters(&self) -> bool {
        self.english_letters.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// `text` as it should be typed: in English letters if you chose that.
/// `language` is the dictation's.
pub(crate) fn in_your_letters(text: &str, language: Option<&str>) -> String {
    let state = state();
    if !state.english_letters() || !xlit::XLIT.installed() {
        return text.to_string();
    }
    xlit::XLIT.romanize(text, language.unwrap_or(""))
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

/// What does smart formatting (always on): Apple's model when Apple
/// Intelligence is on, else Utter's own once it's downloaded.
fn formatting_model(app: &AppHandle) -> Option<std::path::PathBuf> {
    if formatter::apple_available() {
        return Some(std::path::PathBuf::from(formatter::APPLE));
    }
    if formatter::available() { model::format_model(app) } else { None }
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
        let languages = state.languages.lock().unwrap().clone();
        if !state.engine.is_loaded(&languages) {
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

    wake_models();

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
                        usual: usual_language(&state),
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

/// After this long without a dictation, macOS may have moved the speech
/// models out of memory.
const ASLEEP_AFTER: std::time::Duration = std::time::Duration::from_secs(60);

/// Runs each speech model on a second of silence as you start talking, if
/// they haven't been used for a while. On a Mac short of memory, macOS swaps
/// them out between dictations, and reading them back (up to 20 s) used to
/// begin only once there was something to transcribe.
fn wake_models() {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let before = LAST.lock().unwrap().replace(Instant::now());
    if before.is_some_and(|at| at.elapsed() < ASLEEP_AFTER) {
        return;
    }
    std::thread::spawn(|| {
        let state = state();
        let silence = audio::pad_for_whisper(Vec::new());
        let languages = state.languages.lock().unwrap().clone();
        // English first: it's needed first, for most.
        let (english, indian): (Vec<String>, Vec<String>) = languages.into_iter().partition(|c| c == "en");
        for group in [english, indian].into_iter().filter(|g| !g.is_empty()) {
            // You've stopped already: stay out of the way.
            if matches!(*state.rec.lock().unwrap(), Rec::None) {
                return;
            }
            let started = Instant::now();
            let _ = state.engine.transcribe(&silence, &group[..1], "", "", &transcribe::Leaning::default());
            log!("woke the {} model in {} ms", if group[0] == "en" { "English" } else { "Indian languages" }, started.elapsed().as_millis());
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
            let captured = recording.stop();
            // The live thread stops after the piece it's on; what it wrote down
            // for good doesn't need transcribing again. Waiting for it happens
            // off the main thread, which must stay free to hear the talk key.
            std::thread::spawn(move || {
                let progress = session.map(live::Session::finish).unwrap_or_default();
                finish(captured, progress, transcribe, stopped);
            });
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
        // let the speech model make something up. Otherwise drop the silence around the speech.
        let mut speech = true;
        if state.vad.is_loaded() {
            match state.vad.speech(&pcm) {
                Ok(Some(range)) => pcm = pcm[range].to_vec(),
                Ok(None) => speech = false,
                Err(e) => log!("{e:#}"),
            }
        }
        let rest_seconds = pcm.len() as f32 / 16e3;
        // A short last bit is too little to tell languages apart: it's in
        // the language you were heard speaking. A longer one is checked
        // (a tenth of a second), leaning to that language.
        if let Some(language) = &progress.language {
            if rest_seconds < live::FIRST_GUESS_SECONDS {
                languages = vec![language.clone()];
            }
        }
        let mut raw = progress.text.clone();
        let mut last = String::new();
        let mut language = progress.language.clone();
        let mut leaning = progress.leaning.clone();
        if leaning.language.is_none() {
            leaning.usual = usual_language(&state);
        }
        if speech {
            match state.engine.transcribe(&audio::pad_for_whisper(pcm), &languages, &vocabulary, &progress.text, &leaning) {
                Ok(heard) => {
                    last = heard.text;
                    language.get_or_insert(heard.language);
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
        // The whole again: a name may have been split between two pieces.
        let mut text = cleanup::replace(&dictionary::fix(&cleanup::clean(&raw), &vocabulary), &replacements);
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
        // Again after formatting, which may have rewritten a corrected word,
        // and after English letters, so your corrections can fix those too.
        let text = cleanup::replace(&dictionary::fix(&text, &vocabulary), &replacements);
        let text = cleanup::replace(&in_your_letters(&text, language.as_deref()), &replacements);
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
            let mut tally = state.tally.lock().unwrap();
            tally.push(Tally { language: language.clone(), ..Tally::of(&entry) });
            store::save(app(), store::TALLY, &*tally);
            drop(tally);
            let _ = app().emit("transcript", entry);
        }
        set_phase(Phase::Idle);
    });
}

// ---------- model ----------

pub(crate) fn load_model_in_background(app: &AppHandle) {
    if !model::installed() {
        return;
    }
    let state = app.state::<AppState>();
    {
        let mut loading = state.model_loading.lock().unwrap();
        let languages = state.languages.lock().unwrap().clone();
        if *loading || state.engine.is_loaded(&languages) {
            return;
        }
        *loading = true;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let started = Instant::now();
        log!("loading the speech models");
        let languages = state.languages.lock().unwrap().clone();
        let result = state.engine.load(&languages);
        *state.model_loading.lock().unwrap() = false;
        match result {
            Ok(()) => {
                log!("model ready in {} ms", started.elapsed().as_millis());
                // The first run of each model sets itself up; do it now on
                // silence, so the first real dictation is quick.
                let warm = Instant::now();
                let languages = state.languages.lock().unwrap().clone();
                let _ = state.engine.transcribe(&audio::pad_for_whisper(Vec::new()), &languages, "", "", &transcribe::Leaning::default());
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

/// How a version is shown to people: "1.0", "1.4", "2.0". Releases are
/// semver underneath (1.4.0), as the updater needs; the ".0" is dropped.
/// A rare emergency fix keeps its third number: "1.4.1".
pub fn version_name(semver: &str) -> String {
    semver.strip_suffix(".0").filter(|v| v.contains('.')).unwrap_or(semver).to_string()
}

/// Async, so it runs off the main thread: the main thread also hears the
/// talk key, and reading the mics or a busy lock here must never hold it up.
#[tauri::command]
async fn get_status(app: AppHandle) -> Status {
    let state = app.state::<AppState>();
    let recording = !matches!(*state.rec.lock().unwrap(), Rec::None);
    // Read once: locking it twice in one statement would deadlock.
    let languages = state.languages.lock().unwrap().clone();
    Status {
        version: version_name(&app.package_info().version.to_string()),
        update: update::available(),
        phase: if recording { Phase::Recording } else { Phase::Idle },
        model_downloaded: model::all_installed(&app),
        model_ready: state.engine.is_loaded(&languages),
        model_loading: *state.model_loading.lock().unwrap(),
        history: state.history.lock().unwrap().clone(),
        tally: state.tally.lock().unwrap().clone(),
        languages,
        added_languages: state.added_languages.lock().unwrap().clone(),
        vocabulary: state.vocabulary.lock().unwrap().clone(),
        accessibility: notch::accessibility_granted(),
        microphone: notch::microphone(),
        user_name: state.user_name.clone(),
        shortcuts: state.shortcuts.lock().unwrap().clone(),
        fn_usage: notch::fn_usage(),
        replacements: state.replacements.lock().unwrap().clone(),
        mic_choice: state.microphone.lock().unwrap().clone(),
        microphones: audio::microphones(),
        duck: *state.duck.lock().unwrap(),
        english_letters: state.english_letters(),
    }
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
fn set_english_letters(app: AppHandle, state: State<AppState>, on: bool) {
    log!("english letters: {on}");
    state.english_letters.store(on, std::sync::atomic::Ordering::SeqCst);
    if !on {
        xlit::XLIT.unload();
    }
    save_settings(&app, &state);
}

#[tauri::command]
fn set_duck(app: AppHandle, state: State<AppState>, on: bool) {
    *state.duck.lock().unwrap() = on;
    notch::set_ducking(on);
    save_settings(&app, &state);
}

#[tauri::command]
async fn download_model(app: AppHandle) -> Result<(), String> {
    model::download(&app).await.map_err(|e| e.to_string())?;
    load_model_in_background(&app);
    Ok(())
}

/// At launch: fetch whatever is missing (an update may need a new model),
/// with no questions. The setup screen shows the progress.
fn download_missing(app: &AppHandle) {
    model::remove_old(app);
    if model::all_installed(app) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        log!("downloading the models");
        match model::download(&app).await {
            Ok(()) => {
                log!("models downloaded");
                load_model_in_background(&app);
            }
            Err(e) => {
                log!("download failed: {e:#}");
                let _ = app.emit("download-failed", e.to_string());
            }
        }
    });
}

#[tauri::command]
/// `languages`: the ones you added to the automatic languages.
fn set_languages(app: AppHandle, state: State<AppState>, languages: Vec<String>) {
    let added = transcribe::added(&languages);
    log!("added languages: {}", added.join(", "));
    let languages = transcribe::with_automatic(&added);
    *state.added_languages.lock().unwrap() = added;
    *state.languages.lock().unwrap() = languages.clone();
    save_settings(&app, &state);
    // Load what the new languages need, and free what they don't.
    if model::installed() {
        std::thread::spawn(move || {
            if let Err(e) = app.state::<AppState>().engine.load(&languages) {
                log!("{e:#}");
            }
        });
    }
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
        added_languages: Some(state.added_languages.lock().unwrap().clone()),
        languages: None,
        language: None,
        vocabulary: state.vocabulary.lock().unwrap().clone(),
        shortcuts: Some(state.shortcuts.lock().unwrap().clone()),
        formatting: true,
        replacements: state.replacements.lock().unwrap().clone(),
        microphone: state.microphone.lock().unwrap().clone(),
        duck: *state.duck.lock().unwrap(),
        english_letters: state.english_letters(),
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

/// Puts what's needed to look into a problem on the clipboard: this Mac,
/// Utter's settings that matter, and the last of its log (timings and
/// steps, never what you said). Returns how many lines of log it copied.
#[tauri::command]
fn copy_diagnostics(app: AppHandle, state: State<AppState>) -> Result<usize, String> {
    let (report, lines) = diagnostics(&app, &state);
    let mut clipboard = arboard::Clipboard::new().map_err(|e| e.to_string())?;
    clipboard.set_text(report).map_err(|e| e.to_string())?;
    log!("[ui] copied diagnostics");
    Ok(lines)
}

/// What `copy_diagnostics` copies, and how many log lines are in it.
fn diagnostics(app: &AppHandle, state: &AppState) -> (String, usize) {
    let run = |cmd: &str, args: &[&str]| {
        std::process::Command::new(cmd)
            .args(args)
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .unwrap_or_default()
    };
    let memory_gb = run("sysctl", &["-n", "hw.memsize"]).parse::<f64>().unwrap_or(0.0) / 1e9;
    let log = std::fs::read_to_string(log::path()).unwrap_or_default();
    let lines: Vec<&str> = log.lines().collect();
    let tail = &lines[lines.len().saturating_sub(400)..];
    let report = format!(
        "Utter {}\nmacOS {} ({})\n{}, {:.0} GB memory\nModels downloaded: {}, speech ready: {}\nLanguages: {}\nEnglish letters: {}\nMicrophone: {}\nSmart formatting: {}\n\n--- log (last {} lines) ---\n{}\n",
        version_name(&app.package_info().version.to_string()),
        run("sw_vers", &["-productVersion"]),
        run("uname", &["-m"]),
        run("sysctl", &["-n", "machdep.cpu.brand_string"]),
        memory_gb,
        model::all_installed(&app),
        state.engine.is_loaded(&state.languages.lock().unwrap().clone()),
        state.languages.lock().unwrap().join(", "),
        state.english_letters(),
        state.microphone.lock().unwrap(),
        if formatter::apple_available() { "Apple Intelligence" } else if model::format_model(&app).is_some() { "Qwen3 1.7B" } else { "not downloaded" },
        tail.len(),
        tail.join("\n"),
    );
    (report, tail.len())
}

/// Where feedback goes: a new GitHub issue, filled in from the feedback form.
const FEEDBACK_URL: &str = "https://github.com/AshmikRagesh/Utter/issues/new";

/// Opens a new GitHub issue in the browser with the form filled in. With
/// `diagnostics`, they go on the clipboard to paste in (too long for a link).
#[tauri::command]
fn send_feedback(
    app: AppHandle,
    state: State<AppState>,
    kind: String,
    title: String,
    details: String,
    diagnostics: bool,
) -> Result<(), String> {
    let label = match kind.as_str() {
        "bug" => "Bug",
        "feature" => "Feature request",
        _ => "Improvement",
    };
    let macos = std::process::Command::new("sw_vers")
        .arg("-productVersion")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    let mut body = format!(
        "**{label}**\n\n{}\n\n---\nUtter {} · macOS {macos}\n",
        details.trim(),
        version_name(&app.package_info().version.to_string())
    );
    if diagnostics {
        let (report, _) = self::diagnostics(&app, &state);
        let mut clipboard = arboard::Clipboard::new().map_err(|e| e.to_string())?;
        clipboard.set_text(report).map_err(|e| e.to_string())?;
        body.push_str("\n<details><summary>Diagnostics</summary>\n\n```\n(Paste here: they're on your clipboard.)\n```\n</details>\n");
    }
    let title = format!("[{label}] {}", title.trim());
    let url = reqwest::Url::parse_with_params(FEEDBACK_URL, &[("title", title.as_str()), ("body", body.as_str())])
        .map_err(|e| e.to_string())?;
    log!("[ui] feedback: {kind}, diagnostics {diagnostics}");
    open_url(url.as_str());
    Ok(())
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
    let feedback = MenuItem::with_id(app, "feedback", "Send Feedback…", true, None::<&str>)?;
    let updates = MenuItem::with_id(app, "updates", "Check for Updates…", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Utter", true, Some("CmdOrCtrl+Q"))?;
    let menu = Menu::with_items(app, &[&open, &feedback, &updates, &separator, &quit])?;
    let mut tray = TrayIconBuilder::with_id("utter")
        .tooltip(tray_tooltip(shortcuts))
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main_window(app),
            "feedback" => {
                show_main_window(app);
                let _ = app.emit("open-feedback", ());
            }
            "updates" => {
                show_main_window(app);
                update::check_from_menu(app);
            }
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
        .plugin(tauri_plugin_updater::Builder::new().build())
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
            history: Mutex::new(Vec::new()),
            tally: Mutex::new(Vec::new()),
            languages: Mutex::new(transcribe::with_automatic(&[])),
            added_languages: Mutex::new(Vec::new()),
            vocabulary: Mutex::new(String::new()),
            shortcuts: Mutex::new(Shortcuts::default()),
            replacements: Mutex::new(Vec::new()),
            microphone: Mutex::new(audio::BUILT_IN.into()),
            duck: Mutex::new(true),
            english_letters: std::sync::atomic::AtomicBool::new(false),
            model_loading: Mutex::new(false),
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
                let tally = match store::load::<Vec<Tally>>(app.handle(), store::TALLY) {
                    Some(tally) => tally,
                    None => {
                        // First launch with lifetime stats: start them from
                        // the history there is.
                        let mut tally: Vec<Tally> = state.history.lock().unwrap().iter().map(Tally::of).collect();
                        tally.sort_by_key(|t| t.at_ms);
                        store::save(app.handle(), store::TALLY, &tally);
                        log!("lifetime stats started from {} dictations", tally.len());
                        tally
                    }
                };
                *state.tally.lock().unwrap() = tally;
                if let Some(settings) = store::load::<Settings>(app.handle(), store::SETTINGS) {
                    *state.shortcuts.lock().unwrap() = settings.shortcuts();
                    let added = settings.added_languages();
                    *state.languages.lock().unwrap() = transcribe::with_automatic(&added);
                    *state.added_languages.lock().unwrap() = added;
                    *state.vocabulary.lock().unwrap() = settings.vocabulary;
                    *state.replacements.lock().unwrap() = settings.replacements;
                    *state.microphone.lock().unwrap() = settings.microphone;
                    *state.duck.lock().unwrap() = settings.duck;
                    state.english_letters.store(settings.english_letters, std::sync::atomic::Ordering::SeqCst);
                }
                notch::set_ducking(*state.duck.lock().unwrap());
            }
            if let Ok(dir) = app.path().app_data_dir() {
                formatter::FORMATTER.setup(&dir);
                std::thread::spawn(dictionary::prepare);
            }
            indic::INDIC.setup(model::indic_dir(app.handle()));
            parakeet::PARAKEET.setup(model::parakeet_dir(app.handle()));
            xlit::XLIT.setup(model::xlit_dir(app.handle()));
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
            download_missing(app.handle());
            run_test_dictations();
            build_tray(app, &shortcuts)?;
            update::start(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_status,
            download_model,
            set_replacements,
            set_microphone,
            set_duck,
            set_english_letters,
            set_languages,
            set_vocabulary,
            set_shortcuts,
            record_shortcut,
            stop_recording,
            delete_entry,
            clear_history,
            open_accessibility_settings,
            open_keyboard_settings,
            copy_diagnostics,
            send_feedback,
            update::install_update,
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

#[cfg(test)]
mod stats_tests {
    #[test]
    fn counts_words_like_home_does() {
        assert_eq!(super::word_count("Hello there, how are you?"), 5);
        assert_eq!(super::word_count("*whistling*"), 0);
        assert_eq!(super::word_count("ok [music] fine"), 2);
        assert_eq!(super::word_count("ഞാൻ നാളെ വരാം"), 3);
        assert_eq!(super::word_count("  "), 0);
    }
}

#[cfg(test)]
mod version_tests {
    #[test]
    fn names() {
        assert_eq!(super::version_name("1.0.0"), "1.0");
        assert_eq!(super::version_name("1.4.0"), "1.4");
        assert_eq!(super::version_name("2.0.0"), "2.0");
        assert_eq!(super::version_name("1.4.1"), "1.4.1");
    }
}
