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
    /// The language is beyond doubt (only one to choose from, or a clear
    /// winner), so the rest of the dictation can skip checking it.
    pub sure: bool,
}

#[derive(Default)]
pub struct Engine {
    ctx: Mutex<Option<WhisperContext>>,
    /// Kept for telling languages apart, set to look at 15 s of audio
    /// instead of Whisper's full 30 s window: about twice as quick.
    detector: Mutex<Option<WhisperState>>,
}

/// How much audio the language check looks at, in encoder frames (20 ms).
const DETECT_FRAMES: i32 = 768;

impl Engine {
    /// Free the model (and its GPU memory) before the app exits. Leaving it to
    /// process teardown makes the Metal backend abort.
    pub fn unload(&self) {
        self.detector.lock().unwrap().take();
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
        self.detector.lock().unwrap().take();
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

        let packs: Vec<&String> = languages.iter().filter(|c| crate::indic::PACKS.installed(c)).collect();
        let mut sure = true;
        let (language, state) = match languages {
            [one] => (one.clone(), None),
            _ => {
                let (heard, prob, probs) = {
                    let mut detector = self.detector.lock().unwrap();
                    if detector.is_none() {
                        *detector = Some(new_detector(ctx, threads)?);
                    }
                    whisper_guess(detector.as_mut().unwrap(), audio, threads)?
                };
                let state: Option<WhisperState> = None;
                if !packs.is_empty() {
                    // Packs decide between your Indian languages; Whisper only
                    // claims what it's sure of (English, or another non-pack
                    // language of yours).
                    let whisper_only = languages.iter().any(|c| *c == heard) && !packs.contains(&&heard);
                    if whisper_only && prob >= SURE {
                        crate::log!("language: {heard} (Whisper, {:.0}% sure)", prob * 100.0);
                        (heard, state)
                    } else {
                        match choose_pack(audio, &packs, languages, &heard, prob)? {
                            Some(heard) => return Ok(heard),
                            None => {
                                sure = prob >= SURE;
                                ("en".to_string(), state)
                            }
                        }
                    }
                } else {
                    let chosen = pick(&heard, languages, |c| whisper_rs::get_lang_id(c).map_or(0.0, |id| probs[id as usize]));
                    crate::log!("language: {chosen} (Whisper's guess {heard}, {:.0}%)", prob * 100.0);
                    sure = prob >= SURE && chosen == heard;
                    (chosen, state)
                }
            }
        };
        if crate::indic::PACKS.installed(&language) {
            drop(state);
            drop(guard);
            let heard = crate::indic::PACKS.recognize(&language, audio)?;
            return Ok(Heard { text: heard.text, language, sure });
        }
        if language == "en" && crate::parakeet::active() {
            drop(state);
            drop(guard);
            let text = crate::parakeet::PARAKEET.transcribe(audio, previous)?;
            return Ok(Heard { text, language, sure });
        }
        let mut state = match state {
            Some(state) => state,
            None => new_state()?,
        };
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        // A language Whisper doesn't know (Bodo, Maithili...) whose pack
        // isn't downloaded: Whisper writes whatever it hears.
        params.set_language(whisper_rs::get_lang_id(&language).map(|_| language.as_str()));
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
        Ok(Heard { text: text.trim().to_string(), language, sure })
    }
}

/// A state for language checks. Whisper only takes its window size from a
/// transcription, and keeps it: so this one transcribes a second of silence
/// with the smaller window first.
fn new_detector(ctx: &WhisperContext, threads: usize) -> Result<WhisperState> {
    let mut state = ctx.create_state().map_err(|e| anyhow!("Couldn't start transcription: {e:?}"))?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some("en"));
    params.set_audio_ctx(DETECT_FRAMES);
    params.set_no_timestamps(true);
    params.set_single_segment(true);
    params.set_max_tokens(1);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_special(false);
    params.set_print_timestamps(false);
    params.set_n_threads(threads as _);
    state.full(params, &vec![0.0; 16_000]).map_err(|e| anyhow!("Couldn't start transcription: {e:?}"))?;
    Ok(state)
}

/// Whisper's guess at the language of `audio`, how sure it is, and its
/// probability for every language.
fn whisper_guess(state: &mut WhisperState, audio: &[f32], threads: usize) -> Result<(String, f32, Vec<f32>)> {
    state
        .pcm_to_mel(audio, threads)
        .map_err(|e| anyhow!("Couldn't read the audio: {e:?}"))?;
    let (best, probs) = state
        .lang_detect(0, threads)
        .map_err(|e| anyhow!("Couldn't tell the language: {e:?}"))?;
    let heard = whisper_rs::get_lang_str(best).unwrap_or("en").to_string();
    Ok((heard, probs[best as usize], probs))
}

/// Whisper is this sure of English (or another language without a pack)
/// before it overrules your packs. It scores real English 97-100%.
const SURE: f32 = 0.8;
/// A pack this sure is hearing its own language (FLEURS: median -0.05,
/// 90% above -0.09). English heard by a pack scores about -0.16.
const PACK_SURE: f32 = -0.15;

/// Runs every pack you have on `audio` and keeps the surest: Whisper mixes
/// up Indian languages (it heard Malayalam as Tamil, Korean, Tagalog and
/// Hindi), but each pack is only sure of its own. On 48 FLEURS clips in
/// Malayalam, Hindi, Kannada and Tamil this picked the right one 47 times.
/// If none is sure and Whisper leaned English, it's English after all: None.
fn choose_pack(audio: &[f32], packs: &[&String], languages: &[String], heard: &str, prob: f32) -> Result<Option<Heard>> {
    let mut best: Option<(String, crate::indic::Recognized)> = None;
    let mut scores = Vec::new();
    let codes: Vec<String> = packs.iter().map(|c| c.to_string()).collect();
    for (code, recognized) in crate::indic::PACKS.recognize_all(&codes, audio)? {
        scores.push(format!("{code} {:.2}", recognized.confidence));
        if best.as_ref().is_none_or(|(_, b)| recognized.confidence > b.confidence) {
            best = Some((code, recognized));
        }
    }
    let (code, recognized) = best.ok_or_else(|| anyhow!("No language pack"))?;
    let english = heard == "en" && prob >= 0.5 && languages.iter().any(|c| c == "en") && recognized.confidence < PACK_SURE;
    crate::log!(
        "language: {} (packs: {}; Whisper's guess {heard}, {:.0}%)",
        if english { "en" } else { &code },
        scores.join(", "),
        prob * 100.0
    );
    let sure = recognized.confidence >= PACK_SURE;
    Ok((!english).then_some(Heard { text: recognized.text, language: code, sure }))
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
