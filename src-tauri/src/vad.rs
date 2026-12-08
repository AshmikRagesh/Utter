//! Voice activity detection with Silero VAD (whisper.cpp's port, 885 KB,
//! shipped in the app). Runs before Whisper on every dictation:
//!
//! - No speech at all (you pressed the key and said nothing, or there was only
//!   background noise, typing or music): nothing is transcribed, so Whisper
//!   can't invent "Thank you." or a line of its prompt out of the noise.
//! - Speech: the silence before and after it is cut off, which leaves Whisper
//!   less audio to read (faster) and less noise to misread.

use std::path::Path;
use std::sync::Mutex;

use anyhow::{anyhow, Result};
use whisper_rs::{WhisperVadContext, WhisperVadContextParams, WhisperVadParams};

pub const MODEL_FILE: &str = "ggml-silero-v6.2.0.bin";

const SAMPLE_RATE: f32 = 16_000.0;
/// Less speech than this in total counts as none: a cough, a click, a breath.
const MIN_SPEECH_SECONDS: f32 = 0.3;
/// Audio kept around the speech, so first and last syllables aren't clipped.
const MARGIN_SECONDS: f32 = 0.3;

#[derive(Default)]
pub struct Vad {
    ctx: Mutex<Option<WhisperVadContext>>,
}

impl Vad {
    pub fn load(&self, path: &Path) -> Result<()> {
        let mut params = WhisperVadContextParams::new();
        params.set_n_threads(4);
        params.set_use_gpu(false); // tiny model: the CPU is faster than a trip to the GPU
        let path = path.to_str().ok_or_else(|| anyhow!("odd model path"))?;
        let ctx = WhisperVadContext::new(path, params).map_err(|e| anyhow!("couldn't load the voice detector: {e:?}"))?;
        *self.ctx.lock().unwrap() = Some(ctx);
        Ok(())
    }

    pub fn is_loaded(&self) -> bool {
        self.ctx.lock().unwrap().is_some()
    }

    /// Where the speech is in 16 kHz `audio`, as a sample range with a margin
    /// around it; None if nobody spoke.
    pub fn speech(&self, audio: &[f32]) -> Result<Option<std::ops::Range<usize>>> {
        Ok(speech_range(&self.spans(audio)?, audio.len()))
    }

    /// The stretches of speech in 16 kHz `audio`, as (start, end) in seconds.
    pub fn spans(&self, audio: &[f32]) -> Result<Vec<(f32, f32)>> {
        let mut guard = self.ctx.lock().unwrap();
        let ctx = guard.as_mut().ok_or_else(|| anyhow!("the voice detector isn't loaded"))?;
        let segments = ctx
            .segments_from_samples(WhisperVadParams::new(), audio)
            .map_err(|e| anyhow!("voice detection failed: {e:?}"))?;
        // whisper.cpp reports segment times in centiseconds.
        Ok(segments.map(|s| (s.start / 100.0, s.end / 100.0)).collect())
    }
}

/// The part of the audio to transcribe, from speech spans in seconds.
fn speech_range(spans: &[(f32, f32)], samples: usize) -> Option<std::ops::Range<usize>> {
    let total: f32 = spans.iter().map(|(start, end)| end - start).sum();
    if total < MIN_SPEECH_SECONDS {
        return None;
    }
    let first = spans.iter().map(|s| s.0).fold(f32::MAX, f32::min);
    let last = spans.iter().map(|s| s.1).fold(0.0, f32::max);
    let start = (((first - MARGIN_SECONDS).max(0.0)) * SAMPLE_RATE) as usize;
    let end = ((((last + MARGIN_SECONDS) * SAMPLE_RATE) as usize).min(samples)).max(start);
    Some(start..end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_speech_or_too_little_is_none() {
        assert_eq!(speech_range(&[], 16_000), None);
        assert_eq!(speech_range(&[(1.0, 1.1), (2.0, 2.1)], 48_000), None);
    }

    #[test]
    fn keeps_a_margin_around_the_speech() {
        // Speech from 1.0 s to 2.5 s of a 4 s clip.
        assert_eq!(speech_range(&[(1.0, 1.5), (2.0, 2.5)], 64_000), Some(11_200..44_800));
        // The margin stops at the ends of the clip.
        assert_eq!(speech_range(&[(0.1, 0.9)], 16_000), Some(0..16_000));
    }
}
