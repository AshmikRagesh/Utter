//! Transcribes while you talk, so a long dictation doesn't end with a long wait
//! and the island can show your words as they come.
//!
//! While recording, a thread looks at the audio that hasn't been written down
//! yet every half second:
//!
//! - When you pause (Silero hears 0.6 s of silence after speech), everything up
//!   to the pause is transcribed for good ("committed") and won't be read again.
//! - Otherwise the unfinished part is transcribed as a preview for the island,
//!   and replaced on the next pass.
//!
//! - Talking fast without a pause for 12 s: it's cut at the quietest moment
//!   and committed anyway, so pieces stay short (the speech model keeps up, and slips
//!   at a cut stay rare).
//!
//! When you stop, only the audio since the last pause is left to transcribe,
//! usually a few seconds however long you talked. Each piece is transcribed
//! with the text before it as context, so sentences and style carry on.
//!
//! With smart formatting on, a second thread formats what's been committed
//! while you keep talking (`formatter::Rolling`), so transcribing never waits
//! for it; when you stop, a format still running is abandoned.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use ort::session::RunOptions;

use crate::audio::{self, Tap};

const RATE: f32 = audio::WHISPER_RATE as f32;
/// How often to look at new audio.
const TICK: Duration = Duration::from_millis(250);
/// Silence after speech that counts as a pause worth committing at.
const PAUSE_SECONDS: f32 = 0.5;
/// Don't commit tiny pieces: the speech model does better with whole phrases.
const MIN_COMMIT_SECONDS: f32 = 2.0;
/// Commit at the quietest moment once this much is pending, pause or not.
const MAX_PENDING_SECONDS: f32 = 12.0;
/// Where a forced cut may go: not in the first few seconds of the piece, nor
/// right at the end (a word may be in progress).
const CUT_EARLIEST_SECONDS: f32 = 5.0;
const CUT_LATEST_FROM_END: f32 = 0.6;
/// The island's preview is a nice-to-have: at most this often, so it never
/// keeps the GPU from what matters.
const PREVIEW_EVERY: Duration = Duration::from_millis(500);
/// On a busy Mac previews get slow; resting this many times as long as the
/// last one took leaves room for the pieces that count.
const PREVIEW_REST: u32 = 2;
/// Audio needed before the first language check: on less, the speech model guesses
/// wildly (a second of English heard as Malayalam).
pub const FIRST_GUESS_SECONDS: f32 = 1.5;
/// Audio kept before the first word and after the last of a piece.
const MARGIN_SECONDS: f32 = 0.25;

/// What has been written down for good so far.
#[derive(Default, Clone)]
pub struct Progress {
    /// Raw the speech model text of the committed pieces, in order.
    pub text: String,
    /// Where the committed audio ends, in samples at the mic's own rate.
    pub committed: usize,
    /// The committed text, formatted as it comes (when smart formatting is on).
    pub rolling: crate::formatter::Rolling,
    /// The language you were last heard speaking. Every committed piece is
    /// checked again (leaning to this one), so a wrong first guess never
    /// sticks for the whole dictation; previews after a committed piece
    /// just use it, so they're quick and don't flip.
    pub language: Option<String>,
    /// `language` came from a committed piece, not a preview.
    pub language_settled: bool,
    /// The committed pieces' languages, so a dictation stays in one
    /// (transcribe::Leaning).
    pub leaning: crate::transcribe::Leaning,
}

impl Progress {
    fn push(&mut self, piece: &str) {
        let piece = piece.trim();
        if piece.is_empty() {
            return;
        }
        if !self.text.is_empty() {
            self.text.push(' ');
        }
        self.text.push_str(piece);
    }
}

/// Settings a dictation is transcribed with.
#[derive(Clone)]
pub struct Context {
    /// The languages the speaker uses (none: any).
    pub languages: Vec<String>,
    pub vocabulary: String,
    /// The language most of your dictations are in, if one clearly is.
    pub usual: Option<String>,
    /// The smart formatting model, if it's on.
    pub format_model: Option<std::path::PathBuf>,
}

/// The transcribing thread of one recording.
pub struct Session {
    stop: Arc<AtomicBool>,
    /// Terminated when you stop, which ends a preview midway.
    previews: Option<Arc<RunOptions>>,
    handle: JoinHandle<Progress>,
}

impl Session {
    /// `show` gets the text so far whenever it changes: what's written down
    /// for good, and the preview after it (which may still change).
    pub fn start(tap: Tap, context: Context, show: impl Fn(&str, &str) + Send + 'static) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let previews = RunOptions::new().ok().map(Arc::new);
        let cancel = previews.clone();
        let handle = std::thread::spawn(move || run(tap, context, flag, cancel, show));
        Self { stop, previews, handle }
    }

    /// Stops, after the piece being committed if there is one (a preview is
    /// abandoned: the last words are transcribed anyway), and returns what
    /// was committed.
    pub fn finish(self) -> Progress {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(previews) = &self.previews {
            let _ = previews.terminate();
        }
        self.handle.join().unwrap_or_default()
    }
}

fn run(tap: Tap, context: Context, stop: Arc<AtomicBool>, cancel: Option<Arc<RunOptions>>, show: impl Fn(&str, &str)) -> Progress {
    let state = crate::state();
    let mut progress = Progress { leaning: crate::transcribe::Leaning::with_usual(context.usual.clone()), ..Progress::default() };
    let rolling = Arc::new(Mutex::new(crate::formatter::Rolling::default()));
    let formatting = context.format_model.clone().map(|model| {
        let (rolling, stop, vocabulary) = (rolling.clone(), stop.clone(), context.vocabulary.clone());
        std::thread::spawn(move || format_while_talking(&model, &vocabulary, &rolling, &stop))
    });
    let mut shown = String::new();
    let mut last_preview = Instant::now() - PREVIEW_EVERY;
    let mut preview_rest = PREVIEW_EVERY;
    let mut next = Instant::now() + TICK;
    loop {
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
        next = Instant::now() + TICK;
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let pcm = audio::resample_to_16k(&tap.samples_from(progress.committed), tap.sample_rate);
        let pending = pcm.len() as f32 / RATE;
        if pending < 1.0 || !state.vad.is_loaded() {
            continue;
        }
        let spans = match state.vad.spans(&pcm) {
            Ok(spans) => spans,
            Err(e) => {
                crate::log!("{e:#}");
                continue;
            }
        };
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let started = Instant::now();
        let step = match plan(&spans, pending) {
            Step::Cut { from } => {
                let to = quietest(&pcm, from + CUT_EARLIEST_SECONDS, pending - CUT_LATEST_FROM_END);
                crate::log!("live: no pause for {:.0}s, cutting at the quietest moment", pending - from);
                Step::Commit { from, to }
            }
            step => step,
        };
        match step {
            Step::Wait | Step::Cut { .. } => continue,
            Step::Skip(seconds) => {
                // Only silence or noise so far: no need to read it again.
                progress.committed += (seconds * tap.sample_rate as f32) as usize;
            }
            Step::Commit { from, to } => {
                let piece = &pcm[(from * RATE) as usize..((to * RATE) as usize).min(pcm.len())];
                // Each piece is checked in all your languages (a tenth of a
                // second); once you've spoken a few seconds in one, it takes
                // a clear sentence in another to switch.
                let heard = state.engine.transcribe(
                    &audio::pad_for_whisper(piece.to_vec()),
                    &context.languages,
                    &context.vocabulary,
                    &progress.text,
                    &progress.leaning,
                );
                match heard {
                    Ok(heard) => {
                        let text = heard.text;
                        progress.leaning.heard(&heard.language, to - from);
                        progress.language = Some(heard.language);
                        progress.language_settled = true;
                        crate::log!("live: committed {:.1}s in {} ms", to - from, started.elapsed().as_millis());
                        let before = progress.text.clone();
                        progress.push(&text);
                        progress.committed += (to * tap.sample_rate as f32) as usize;
                        shown = progress.text.clone();
                        show(&crate::in_your_letters(&crate::cleanup::clean(&shown), progress.language.as_deref()), "");
                        rolling.lock().unwrap().push(&crate::cleanup::clean_piece(&text, &before));
                    }
                    Err(e) => crate::log!("live: {e:#}"),
                }
            }
            Step::Preview { from } => {
                if last_preview.elapsed() < preview_rest {
                    continue;
                }
                let piece = &pcm[(from * RATE) as usize..];
                let languages = match &progress.language {
                    Some(language) if progress.language_settled => vec![language.clone()],
                    _ => context.languages.clone(),
                };
                if languages.len() != 1 && (piece.len() as f32 / RATE) < FIRST_GUESS_SECONDS {
                    continue;
                }
                let heard = state.engine.transcribe_unless(
                    &audio::pad_for_whisper(piece.to_vec()),
                    &languages,
                    &context.vocabulary,
                    &progress.text,
                    &progress.leaning,
                    cancel.as_deref(),
                );
                if let Ok(heard) = heard {
                    // A guess for the previews; the next committed piece
                    // checks it again.
                    progress.language = Some(heard.language);
                    let mut preview = progress.clone();
                    preview.push(&heard.text);
                    if preview.text != shown && !stop.load(Ordering::SeqCst) {
                        shown = preview.text;
                        let (sure, unsure) = split_preview(&progress.text, &shown);
                        // In English letters, the whole is converted at once so the
                        // preview isn't capitalized as if it began a sentence.
                        let language = progress.language.as_deref();
                        let sure_letters = crate::in_your_letters(&sure, language);
                        let all = crate::in_your_letters(format!("{sure} {unsure}").trim(), language);
                        let unsure_letters = all.strip_prefix(sure_letters.as_str()).map(str::trim).unwrap_or(&all).to_string();
                        show(&sure_letters, &unsure_letters);
                    }
                }
                last_preview = Instant::now();
                preview_rest = PREVIEW_EVERY.max(started.elapsed() * PREVIEW_REST);
            }
        }
    }
    // `stop` is set: a format in progress is abandoned right away.
    if let Some(handle) = formatting {
        let _ = handle.join();
    }
    progress.rolling = rolling.lock().unwrap().clone();
    progress
}

/// The cleaned-up text so far, split into what's committed and the preview
/// after it. Cleanup works on the whole, so if it changed the committed part
/// (it rarely does), it's all shown as committed.
fn split_preview(committed: &str, all: &str) -> (String, String) {
    let (sure, all) = (crate::cleanup::clean(committed), crate::cleanup::clean(all));
    match all.strip_prefix(sure.as_str()) {
        Some(rest) if !sure.is_empty() => (sure, rest.trim().to_string()),
        _ if sure.is_empty() => (String::new(), all),
        _ => (all, String::new()),
    }
}

/// Formats what's been written down while you keep talking, a paragraph or
/// so at a time, until you stop.
fn format_while_talking(model: &std::path::Path, vocabulary: &str, rolling: &Mutex<crate::formatter::Rolling>, stop: &AtomicBool) {
    let mut tried = String::new();
    while !stop.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(200));
        let Some(text) = rolling.lock().unwrap().due() else { continue };
        if text == tried {
            continue; // nothing new since the last try
        }
        tried = text.clone();
        if let Some(formatted) = crate::formatter::FORMATTER.rewrite_unless(model, &text, vocabulary, stop) {
            rolling.lock().unwrap().settle(&text, &formatted);
        }
    }
}

/// The quietest tenth of a second between `lo` and `hi` seconds of 16 kHz
/// `pcm`: where a cut is least likely to land inside a word.
fn quietest(pcm: &[f32], lo: f32, hi: f32) -> f32 {
    let window = (0.1 * RATE) as usize;
    let step = window / 2;
    let (lo, hi) = ((lo.max(0.0) * RATE) as usize, ((hi * RATE) as usize).min(pcm.len()));
    let mut best = (f32::MAX, hi as f32 / RATE);
    let mut at = lo;
    while at + window <= hi {
        let energy: f32 = pcm[at..at + window].iter().map(|s| s * s).sum();
        if energy < best.0 {
            best = (energy, (at + window / 2) as f32 / RATE);
        }
        at += step;
    }
    best.1
}

#[derive(Debug, PartialEq)]
enum Step {
    /// Nothing new worth reading yet.
    Wait,
    /// The first `n` seconds hold no speech.
    Skip(f32),
    /// Transcribe `from..to` seconds for good.
    Commit { from: f32, to: f32 },
    /// Transcribe from `from` seconds to the end, as a preview.
    Preview { from: f32 },
    /// Too long without a pause: cut at the quietest moment after `from`.
    Cut { from: f32 },
}

/// What to do with `pending` seconds of not-yet-committed audio, given where
/// Silero heard speech in it.
fn plan(spans: &[(f32, f32)], pending: f32) -> Step {
    let Some(first) = spans.first() else {
        // Silence: let go of all but the last second (a word may be starting).
        return if pending > 3.0 { Step::Skip(pending - 1.0) } else { Step::Wait };
    };
    let from = (first.0 - MARGIN_SECONDS).max(0.0);
    // The last speech that's followed by a pause, with enough before it.
    let gap_after = |i: usize| spans.get(i + 1).map_or(pending, |next| next.0) - spans[i].1;
    let pause = (0..spans.len())
        .rev()
        .find(|&i| gap_after(i) >= PAUSE_SECONDS && spans[i].1 - first.0 >= MIN_COMMIT_SECONDS);
    if let Some(i) = pause {
        return Step::Commit { from, to: (spans[i].1 + MARGIN_SECONDS).min(pending) };
    }
    if pending - from >= MAX_PENDING_SECONDS {
        // Talking without a real pause.
        return Step::Cut { from };
    }
    Step::Preview { from }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_or_skips_silence() {
        assert_eq!(plan(&[], 2.0), Step::Wait);
        assert_eq!(plan(&[], 5.0), Step::Skip(4.0));
    }

    #[test]
    fn previews_while_you_keep_talking() {
        assert_eq!(plan(&[(1.0, 4.0)], 4.2), Step::Preview { from: 0.75 });
        // A pause, but after too little speech to commit.
        assert_eq!(plan(&[(1.0, 2.0)], 3.0), Step::Preview { from: 0.75 });
    }

    #[test]
    fn commits_up_to_the_last_pause() {
        // "Sentence one." pause "Sentence two." pause "Three"
        let spans = [(0.5, 3.0), (3.8, 6.0), (7.0, 7.5)];
        assert_eq!(plan(&spans, 7.6), Step::Commit { from: 0.25, to: 6.25 });
    }

    #[test]
    fn cuts_long_unbroken_speech() {
        // Fast talk: one long stretch of speech, no gaps at all.
        assert_eq!(plan(&[(0.5, 13.0)], 13.0), Step::Cut { from: 0.25 });
        assert_eq!(plan(&[(0.0, 5.0), (5.1, 12.4)], 12.4), Step::Cut { from: 0.0 });
    }

    #[test]
    fn splits_what_is_sure_from_the_preview() {
        assert_eq!(split_preview("", "hello there"), (String::new(), "Hello there".to_string()));
        let (sure, unsure) = split_preview("I was thinking", "I was thinking we could go");
        assert_eq!((sure.as_str(), unsure.as_str()), ("I was thinking", "we could go"));
    }

    #[test]
    fn cuts_where_it_is_quietest() {
        let mut pcm = vec![0.5f32; 16_000 * 10];
        for s in &mut pcm[16_000 * 7..16_000 * 7 + 3_200] {
            *s = 0.01;
        }
        let at = quietest(&pcm, 5.0, 9.4);
        assert!((7.0..7.2).contains(&at), "{at}");
    }
}
