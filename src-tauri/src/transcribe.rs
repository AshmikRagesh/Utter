//! Local speech-to-text with whisper.cpp (runs on the Mac's GPU via Metal).

use std::path::Path;
use std::sync::Mutex;

use anyhow::{anyhow, Result};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState};

/// A short example in the style we want nudges Whisper towards proper
/// punctuation and capitals. English only: an English prompt in front of
/// Malayalam or Hindi speech pulls Whisper towards translating it.
const STYLE_PROMPT: &str = "Hello. Here's what I think, and why it matters.";

/// What Whisper heard, and in which language.
pub struct Heard {
    pub text: String,
    /// The language code it was written down in, like "ml".
    pub language: String,
}

#[derive(Default)]
pub struct Engine {
    ctx: Mutex<Option<WhisperContext>>,
}

impl Engine {
    /// Free the model (and its GPU memory) before the app exits. Leaving it to
    /// process teardown makes the Metal backend abort.
    pub fn unload(&self) {
        self.ctx.lock().unwrap().take();
    }

    pub fn is_loaded(&self) -> bool {
        self.ctx.lock().unwrap().is_some()
    }

    pub fn load(&self, model_path: &Path) -> Result<()> {
        let mut ctx_params = WhisperContextParameters::default();
        ctx_params.use_gpu(true);
        let ctx = WhisperContext::new_with_params(model_path, ctx_params)
            .map_err(|e| anyhow!("Couldn't load the speech model: {e:?}"))?;
        *self.ctx.lock().unwrap() = Some(ctx);
        Ok(())
    }

    /// `audio` must be 16 kHz mono. `languages` are the codes the speaker
    /// uses, like ["en", "ml"]: with one, it's written in that; with several,
    /// Whisper picks the likeliest of them for this audio; with none, any
    /// language. A language with a downloaded pack (indic.rs) is written down
    /// by that instead of Whisper.
    /// `previous` is what came just before this audio in the same dictation
    /// (when a long dictation is transcribed piece by piece), so Whisper
    /// carries on the sentence and its style.
    pub fn transcribe(&self, audio: &[f32], languages: &[String], vocabulary: &str, previous: &str) -> Result<Heard> {
        let guard = self.ctx.lock().unwrap();
        let ctx = guard.as_ref().ok_or_else(|| anyhow!("The speech model isn't loaded yet"))?;
        let new_state = || ctx.create_state().map_err(|e| anyhow!("Couldn't start transcription: {e:?}"));
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);

        let (language, state) = match languages {
            [one] => (one.clone(), None),
            _ => {
                let mut state = new_state()?;
                (detect(&mut state, audio, languages, threads)?, Some(state))
            }
        };
        if crate::indic::PACKS.installed(&language) {
            drop(state);
            drop(guard);
            let text = crate::indic::PACKS.transcribe(&language, audio)?;
            return Ok(Heard { text, language });
        }
        let mut state = match state {
            Some(state) => state,
            None => new_state()?,
        };
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(Some(&language));
        params.set_translate(false);
        params.set_no_context(true);
        params.set_no_timestamps(true);
        params.set_suppress_blank(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        params.set_n_threads(threads as _);
        // Whisper always encodes a 30 s window (1500 frames). For a short
        // dictation, only encode as much as was actually said, plus a margin.
        // This is the biggest speed win for push-to-talk clips.
        let seconds = audio.len() as f32 / 16_000.0;
        if seconds < 28.0 {
            let frames = ((seconds * 50.0).ceil() as i32 + 128).max(768).min(1500);
            params.set_audio_ctx(frames);
        }
        let english = language == "en";
        let mut prompt = match (english, vocabulary.trim().is_empty()) {
            (true, true) => STYLE_PROMPT.to_string(),
            (true, false) => format!("{STYLE_PROMPT} Words: {vocabulary}."),
            (false, true) => String::new(),
            (false, false) => format!("{vocabulary}."),
        };
        if !previous.is_empty() {
            // Whisper reads at most 224 prompt tokens; the last few sentences are plenty.
            let tail: String = previous.chars().rev().take(300).collect::<Vec<_>>().into_iter().rev().collect();
            if !prompt.is_empty() {
                prompt.push(' ');
            }
            prompt.push_str(tail.trim());
        }
        if !prompt.is_empty() {
            params.set_initial_prompt(&prompt);
        }

        state
            .full(params, audio)
            .map_err(|e| anyhow!("Transcription failed: {e:?}"))?;

        let mut text = String::new();
        for segment in state.as_iter() {
            text.push_str(&segment.to_str_lossy().map_err(|e| anyhow!("{e:?}"))?);
        }
        Ok(Heard { text: text.trim().to_string(), language })
    }
}

/// The language of `audio`: the likeliest of `allowed` (any, if it's empty).
///
/// Whisper tells English apart reliably but mixes up Indian languages (it
/// hears Kannada or Malayalam as Hindi). So when its best guess isn't one of
/// yours, the speech is still clearly not English: take your likeliest
/// language other than English.
fn detect(state: &mut WhisperState, audio: &[f32], allowed: &[String], threads: usize) -> Result<String> {
    state
        .pcm_to_mel(audio, threads)
        .map_err(|e| anyhow!("Couldn't read the audio: {e:?}"))?;
    let (best, probs) = state
        .lang_detect(0, threads)
        .map_err(|e| anyhow!("Couldn't tell the language: {e:?}"))?;
    let code = |id: i32| whisper_rs::get_lang_str(id).unwrap_or("en").to_string();
    let heard = code(best);
    let chosen = pick(&heard, allowed, |c| whisper_rs::get_lang_id(c).map_or(0.0, |id| probs[id as usize]));
    crate::log!("language: {chosen} (Whisper's guess {heard}, {:.0}%)", probs[best as usize] * 100.0);
    Ok(chosen)
}

/// Which of `allowed` to write in, given Whisper's best guess `heard` and
/// the probability it gives each language.
fn pick(heard: &str, allowed: &[String], prob: impl Fn(&str) -> f32) -> String {
    if allowed.is_empty() || allowed.iter().any(|c| c == heard) {
        return heard.to_string();
    }
    let likeliest = |candidates: &mut dyn Iterator<Item = &String>| {
        candidates.max_by(|a, b| prob(a).total_cmp(&prob(b))).cloned()
    };
    likeliest(&mut allowed.iter().filter(|c| *c != "en"))
        .or_else(|| likeliest(&mut allowed.iter()))
        .unwrap_or_else(|| heard.to_string())
}

#[cfg(test)]
mod tests {
    use super::pick;

    fn langs(codes: &[&str]) -> Vec<String> {
        codes.iter().map(|c| c.to_string()).collect()
    }

    #[test]
    fn keeps_a_guess_that_is_one_of_yours() {
        assert_eq!(pick("en", &langs(&["en", "ml"]), |_| 0.0), "en");
        assert_eq!(pick("hi", &langs(&["en", "hi"]), |_| 0.0), "hi");
        assert_eq!(pick("kn", &[], |_| 0.0), "kn");
    }

    #[test]
    fn a_guess_outside_yours_is_not_english() {
        // Malayalam heard as Hindi: English scores higher than Malayalam, but
        // it would have been the guess if it were English.
        let prob = |c: &str| match c { "en" => 0.2, "ml" => 0.05, _ => 0.0 };
        assert_eq!(pick("hi", &langs(&["en", "ml"]), prob), "ml");
        let prob = |c: &str| match c { "ta" => 0.1, "ml" => 0.3, _ => 0.0 };
        assert_eq!(pick("hi", &langs(&["en", "ta", "ml"]), prob), "ml");
        assert_eq!(pick("fr", &langs(&["en"]), |_| 0.0), "en");
    }
}
