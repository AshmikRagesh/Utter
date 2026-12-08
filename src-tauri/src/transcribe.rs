//! Local speech-to-text with whisper.cpp (runs on the Mac's GPU via Metal).

use std::path::Path;
use std::sync::Mutex;

use anyhow::{anyhow, Result};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

/// A short example in the style we want nudges Whisper towards proper
/// punctuation and capitals.
const STYLE_PROMPT: &str = "Hello. Here's what I think, and why it matters.";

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

    /// `audio` must be 16 kHz mono. `language` is a code like "en", or "auto".
    /// `previous` is what came just before this audio in the same dictation
    /// (when a long dictation is transcribed piece by piece), so Whisper
    /// carries on the sentence and its style.
    pub fn transcribe(&self, audio: &[f32], language: &str, vocabulary: &str, previous: &str) -> Result<String> {
        let guard = self.ctx.lock().unwrap();
        let ctx = guard.as_ref().ok_or_else(|| anyhow!("The speech model isn't loaded yet"))?;
        let mut state = ctx
            .create_state()
            .map_err(|e| anyhow!("Couldn't start transcription: {e:?}"))?;

        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(Some(language));
        params.set_translate(false);
        params.set_no_context(true);
        params.set_no_timestamps(true);
        params.set_suppress_blank(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
        params.set_n_threads(threads as _);
        // Whisper always encodes a 30 s window (1500 frames). For a short
        // dictation, only encode as much as was actually said, plus a margin.
        // This is the biggest speed win for push-to-talk clips.
        let seconds = audio.len() as f32 / 16_000.0;
        if seconds < 28.0 {
            let frames = ((seconds * 50.0).ceil() as i32 + 128).max(768).min(1500);
            params.set_audio_ctx(frames);
        }
        let mut prompt = if vocabulary.trim().is_empty() {
            STYLE_PROMPT.to_string()
        } else {
            format!("{STYLE_PROMPT} Words: {vocabulary}.")
        };
        if !previous.is_empty() {
            // Whisper reads at most 224 prompt tokens; the last few sentences are plenty.
            let tail: String = previous.chars().rev().take(300).collect::<Vec<_>>().into_iter().rev().collect();
            prompt.push(' ');
            prompt.push_str(tail.trim());
        }
        params.set_initial_prompt(&prompt);

        state
            .full(params, audio)
            .map_err(|e| anyhow!("Transcription failed: {e:?}"))?;

        let mut text = String::new();
        for segment in state.as_iter() {
            text.push_str(&segment.to_str_lossy().map_err(|e| anyhow!("{e:?}"))?);
        }
        Ok(text.trim().to_string())
    }
}
