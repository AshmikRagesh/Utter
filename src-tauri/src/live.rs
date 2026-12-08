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
//! When you stop, only the audio since the last pause is left to transcribe,
//! usually a few seconds however long you talked. Each piece is transcribed
//! with the text before it as context, so sentences and style carry on.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::audio::{self, Tap};

const RATE: f32 = audio::WHISPER_RATE as f32;
/// How often to look at new audio.
const TICK: Duration = Duration::from_millis(500);
/// Silence after speech that counts as a pause worth committing at.
const PAUSE_SECONDS: f32 = 0.6;
/// Don't commit tiny pieces: Whisper does better with whole phrases.
const MIN_COMMIT_SECONDS: f32 = 2.0;
/// Commit at the best gap available once this much is pending, pause or not.
const MAX_PENDING_SECONDS: f32 = 20.0;
/// Audio kept before the first word and after the last of a piece.
const MARGIN_SECONDS: f32 = 0.25;

/// What has been written down for good so far.
#[derive(Default, Clone)]
pub struct Progress {
    /// Raw Whisper text of the committed pieces, in order.
    pub text: String,
    /// Where the committed audio ends, in samples at the mic's own rate.
    pub committed: usize,
    /// The committed text, formatted as it comes (when smart formatting is on).
    pub rolling: crate::formatter::Rolling,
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
    pub language: String,
    pub vocabulary: String,
    /// The smart formatting model, if it's on.
    pub format_model: Option<std::path::PathBuf>,
}

/// The transcribing thread of one recording.
pub struct Session {
    stop: Arc<AtomicBool>,
    handle: JoinHandle<Progress>,
}

impl Session {
    /// `show` gets the text so far (committed and preview) whenever it changes.
    pub fn start(tap: Tap, context: Context, show: impl Fn(&str) + Send + 'static) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let handle = std::thread::spawn(move || run(tap, context, flag, show));
        Self { stop, handle }
    }

    /// Stops after the piece in progress (at most one Whisper run) and returns
    /// what was committed.
    pub fn finish(self) -> Progress {
        self.stop.store(true, Ordering::SeqCst);
        self.handle.join().unwrap_or_default()
    }
}

fn run(tap: Tap, context: Context, stop: Arc<AtomicBool>, show: impl Fn(&str)) -> Progress {
    let state = crate::state();
    let mut progress = Progress::default();
    let mut shown = String::new();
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
        match plan(&spans, pending) {
            Step::Wait => continue,
            Step::Skip(seconds) => {
                // Only silence or noise so far: no need to read it again.
                progress.committed += (seconds * tap.sample_rate as f32) as usize;
            }
            Step::Commit { from, to } => {
                let piece = &pcm[(from * RATE) as usize..((to * RATE) as usize).min(pcm.len())];
                match state.engine.transcribe(&audio::pad_for_whisper(piece.to_vec()), &context.language, &context.vocabulary, &progress.text) {
                    Ok(text) => {
                        crate::log!("live: committed {:.1}s in {} ms", to - from, started.elapsed().as_millis());
                        progress.push(&text);
                        progress.committed += (to * tap.sample_rate as f32) as usize;
                        shown = progress.text.clone();
                        show(&crate::cleanup::clean(&shown));
                        let clean = crate::cleanup::clean(&text);
                        match &context.format_model {
                            // You've stopped: the final pass formats this with the rest.
                            Some(_) if stop.load(Ordering::SeqCst) => progress.rolling.push(&clean),
                            Some(model) => progress.rolling.add(model, &clean, &context.vocabulary),
                            None => {}
                        }
                    }
                    Err(e) => crate::log!("live: {e:#}"),
                }
            }
            Step::Preview { from } => {
                let piece = &pcm[(from * RATE) as usize..];
                if let Ok(text) = state.engine.transcribe(&audio::pad_for_whisper(piece.to_vec()), &context.language, &context.vocabulary, &progress.text) {
                    let mut preview = progress.clone();
                    preview.push(&text);
                    if preview.text != shown && !stop.load(Ordering::SeqCst) {
                        shown = preview.text;
                        show(&crate::cleanup::clean(&shown));
                    }
                }
            }
        }
    }
    progress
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
    if pending >= MAX_PENDING_SECONDS && spans.len() > 1 {
        // Talking without a real pause: cut at the longest gap there is.
        let i = (0..spans.len() - 1).max_by(|&a, &b| gap_after(a).total_cmp(&gap_after(b))).unwrap();
        let cut = spans[i].1 + gap_after(i) / 2.0;
        return Step::Commit { from, to: cut };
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
    fn cuts_long_unbroken_speech_at_the_biggest_gap() {
        let spans = [(0.0, 8.0), (8.4, 15.0), (15.2, 21.0)];
        assert_eq!(plan(&spans, 21.0), Step::Commit { from: 0.0, to: 8.2 });
    }
}
