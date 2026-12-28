//! The 22 official Indian languages: AI4Bharat's 600M multilingual
//! IndicConformer (MIT), int8, from
//! huggingface.co/yashwork-byte/indic-conformer-600m-int8-onnx: one model,
//! about 680 MB, for all of them.
//!
//! Whisper barely knows most Indian languages (95% of Malayalam characters
//! wrong on Google's FLEURS recordings). This model gets 7% wrong for
//! Malayalam, 4.5% for Kannada, 4.3% for Hindi, 13.5% for Tamil and 6.7%
//! for Nepali, about a quarter of a second a clip on the CPU.
//!
//! Its CTC head scores the letters of every language at once; each language
//! reads only its own 257 (`language_masks.json`). So the big encoder runs
//! once however many of your languages are tried, and each language's
//! decoding is nearly free. Features are NeMo's log-mels, computed below as
//! the model's own preprocessor does.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{anyhow, Context as _, Result};
use once_cell::sync::{Lazy, OnceCell};
use ort::session::{RunOptions, Session, SessionInputs, SessionOutputs};
use ort::value::Tensor;

/// The languages, by ISO 639 codes.
pub const LANGUAGES: [&str; 22] = [
    "as", "bn", "brx", "doi", "gu", "hi", "kn", "kok", "ks", "mai", "ml", "mni", "mr", "ne", "or", "pa", "sa",
    "sat", "sd", "ta", "te", "ur",
];
/// A pinned revision, so the files can't change under us.
const REPO: &str =
    "https://huggingface.co/yashwork-byte/indic-conformer-600m-int8-onnx/resolve/9c590ef62f537c30de47df62e525539938549f13/assets";
/// What to download, with sizes in bytes (for one progress bar); the big
/// encoder last.
pub const FILES: [(&str, u64); 4] = [
    ("vocab.json", 96_743),
    ("language_masks.json", 862_011),
    ("ctc_decoder.onnx", 23_095_918),
    ("encoder.onnx", 652_623_111),
];

pub fn is_indic(code: &str) -> bool {
    LANGUAGES.contains(&code)
}

/// (url, file name) of each file to download.
pub fn files() -> Vec<(String, String)> {
    FILES.iter().map(|(f, _)| (format!("{REPO}/{f}"), f.to_string())).collect()
}

pub static INDIC: Lazy<Indic> = Lazy::new(Indic::default);

#[derive(Default)]
pub struct Indic {
    dir: OnceCell<PathBuf>,
    model: Mutex<Option<Model>>,
    /// Mirrors `model.is_some()`, readable without waiting: a dictation
    /// holds the model's lock while it runs, and the main thread (which
    /// also hears the talk key) must never wait for one.
    loaded: std::sync::atomic::AtomicBool,
}

impl Indic {
    /// Where the model lives.
    pub fn setup(&self, dir: PathBuf) {
        let _ = self.dir.set(dir);
    }

    pub fn installed(&self) -> bool {
        self.dir.get().is_some_and(|dir| FILES.iter().all(|(f, _)| dir.join(f).exists()))
    }

    pub fn is_loaded(&self) -> bool {
        self.loaded.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Loads the model if it isn't yet (a couple of seconds).
    pub fn prepare(&self) -> Result<()> {
        let mut model = self.model.lock().unwrap();
        if model.is_none() {
            let dir = self.dir.get().ok_or_else(|| anyhow!("No folder for the Indian languages model"))?;
            let started = std::time::Instant::now();
            *model = Some(Model::load(dir)?);
            self.loaded.store(true, std::sync::atomic::Ordering::SeqCst);
            crate::log!("Indian languages model ready in {} ms", started.elapsed().as_millis());
        }
        Ok(())
    }

    pub fn unload(&self) {
        self.model.lock().unwrap().take();
        self.loaded.store(false, std::sync::atomic::Ordering::SeqCst);
    }

    /// Writes `audio` (16 kHz mono) down in each of `codes`, with how sure
    /// each is. The encoder runs once for all of them. `cancel` ends it
    /// early, with an error.
    pub fn recognize_all(&self, codes: &[String], audio: &[f32], cancel: Option<&RunOptions>) -> Result<Vec<(String, Recognized)>> {
        self.prepare()?;
        let mut model = self.model.lock().unwrap();
        let model = model.as_mut().ok_or_else(|| anyhow!("The Indian languages model isn't loaded"))?;
        let encoded = model.encode(audio, cancel)?;
        codes.iter().map(|code| Ok((code.clone(), model.decode(&encoded, code)?))).collect()
    }
}

/// What the model heard, and how sure it is.
pub struct Recognized {
    pub text: String,
    /// The mean log-probability of the letters it wrote (0 is certain).
    /// Hearing its own language it scores near 0 (median -0.07 on FLEURS);
    /// another language, or English, scores far lower (-0.3 to -0.7, or
    /// writes nothing). So when you speak several, the surest one is it.
    pub confidence: f32,
}

/// ONNX Runtime, shared with parakeet.rs: one per process.
pub static ENVIRONMENT: Lazy<ort::Result<ort::environment::Environment>> =
    Lazy::new(|| ort::init().with_name("utter").build());

/// Loads an ONNX model. `threads`: up to 4 for the big encoders, 1 for the
/// small parts run many times. The threads sleep once a run is done instead
/// of spinning: spinning threads of one model starved the next model (or the
/// next part of the same one) of CPU, making a piece 5 to 10 times slower.
pub fn session(path: &Path, threads: usize) -> Result<Session> {
    let env = ENVIRONMENT.as_ref().map_err(|e| anyhow!("Couldn't start ONNX Runtime: {e}"))?;
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(threads);
    Session::builder(env)
        .map_err(|e| anyhow!("{e}"))?
        .with_intra_threads(threads)
        .map_err(|e| anyhow!("{e}"))?
        .with_intra_op_spinning(false)
        .map_err(|e| anyhow!("{e}"))?
        .with_inter_op_spinning(false)
        .map_err(|e| anyhow!("{e}"))?
        .commit_from_file(path)
        .map_err(|e| anyhow!("Couldn't load {}: {e}", path.display()))
}

/// Runs a model; `cancel`, terminated from another thread, stops it midway.
pub fn run<'r, const N: usize>(
    session: &'r mut Session,
    inputs: impl Into<SessionInputs<'r, 'r, N>>,
    cancel: Option<&'r RunOptions>,
) -> ort::Result<SessionOutputs<'r>> {
    match cancel {
        Some(options) => session.run_with_options(inputs, options),
        None => session.run(inputs),
    }
}

struct Model {
    encoder: Session,
    decoder: Session,
    /// Each language's 257 tokens (the last is its blank).
    vocab: HashMap<String, Vec<String>>,
    /// Which of the CTC head's 5633 outputs are each language's tokens.
    masks: HashMap<String, Vec<usize>>,
}

/// The CTC head's scores for every token of every language, per frame.
struct Encoded {
    scores: Vec<f32>,
    classes: usize,
}

impl Model {
    fn load(dir: &Path) -> Result<Self> {
        let vocab: HashMap<String, Vec<String>> = serde_json::from_slice(&std::fs::read(dir.join("vocab.json"))?)
            .context("The Indian languages model's vocabulary is damaged")?;
        let masks: HashMap<String, Vec<bool>> = serde_json::from_slice(&std::fs::read(dir.join("language_masks.json"))?)
            .context("The Indian languages model's language list is damaged")?;
        let masks = masks
            .into_iter()
            .map(|(code, mask)| (code, mask.iter().enumerate().filter(|(_, on)| **on).map(|(i, _)| i).collect()))
            .collect();
        Ok(Self {
            encoder: session(&dir.join("encoder.onnx"), 4)?,
            decoder: session(&dir.join("ctc_decoder.onnx"), 2)?,
            vocab,
            masks,
        })
    }

    fn encode(&mut self, audio: &[f32], cancel: Option<&RunOptions>) -> Result<Encoded> {
        let (mel, frames) = features(audio);
        let input = Tensor::from_array(([1usize, MELS, frames], mel)).map_err(|e| anyhow!("{e}"))?;
        let length = Tensor::from_array(([1usize], vec![frames as i64])).map_err(|e| anyhow!("{e}"))?;
        let encoded = run(&mut self.encoder, ort::inputs!["audio_signal" => input, "length" => length], cancel)
            .map_err(|e| anyhow!("Transcription failed: {e}"))?;
        let (shape, values) = encoded["outputs"].try_extract_tensor::<f32>().map_err(|e| anyhow!("{e}"))?;
        let shape: Vec<usize> = shape.iter().map(|d| *d as usize).collect();
        let encoder_output = Tensor::from_array((shape, values.to_vec())).map_err(|e| anyhow!("{e}"))?;
        let decoded = self
            .decoder
            .run(ort::inputs!["encoder_output" => encoder_output])
            .map_err(|e| anyhow!("Transcription failed: {e}"))?;
        let (shape, scores) = decoded[0].try_extract_tensor::<f32>().map_err(|e| anyhow!("{e}"))?;
        let classes = *shape.last().ok_or_else(|| anyhow!("Unexpected model output"))? as usize;
        Ok(Encoded { scores: scores.to_vec(), classes })
    }

    fn decode(&self, encoded: &Encoded, code: &str) -> Result<Recognized> {
        let (Some(mask), Some(vocab)) = (self.masks.get(code), self.vocab.get(code)) else {
            return Err(anyhow!("The Indian languages model doesn't know {code}"));
        };
        let mut own = Vec::with_capacity(encoded.scores.len() / encoded.classes * mask.len());
        for frame in encoded.scores.chunks_exact(encoded.classes) {
            own.extend(mask.iter().map(|&i| frame[i]));
        }
        let (text, confidence) = ctc_decode(&own, mask.len(), vocab, mask.len() - 1);
        Ok(Recognized { text, confidence })
    }
}

/// Greedy CTC: the likeliest token per frame, repeats merged, blanks
/// dropped. Tokens are SentencePiece pieces: "▁" starts a word. Also
/// returns the mean log-probability of the frames that wrote a token.
fn ctc_decode(logits: &[f32], classes: usize, vocab: &[String], blank: usize) -> (String, f32) {
    let mut text = String::new();
    let mut previous = usize::MAX;
    let (mut sure, mut written) = (0.0f32, 0usize);
    for frame in logits.chunks_exact(classes) {
        let (best, top) = frame
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map_or((blank, 0.0), |(i, v)| (i, *v));
        if best != blank {
            // log softmax of the winner: top - log(sum(exp(x)))
            let sum: f32 = frame.iter().map(|x| (x - top).exp()).sum();
            sure -= sum.ln();
            written += 1;
        }
        if best != previous && best != blank {
            if let Some(piece) = vocab.get(best) {
                text.push_str(piece);
            }
        }
        previous = best;
    }
    let text = text.replace('\u{2581}', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    (text, if written == 0 { -9.0 } else { sure / written as f32 })
}

// MARK: - features

const RATE: f32 = 16_000.0;
const N_FFT: usize = 512;
const HOP: usize = 160;
const WINDOW: usize = 400;
const MELS: usize = 80;
const BINS: usize = N_FFT / 2 + 1;

/// NeMo's log-mel features for `audio`: pre-emphasis, a centered 512-point
/// STFT with a 400-sample Hann window every 10 ms, 80 Slaney mel bands,
/// log, then each band normalized to zero mean and unit variance.
/// Returns them band-major ([80][frames]) and the number of frames.
fn features(audio: &[f32]) -> (Vec<f32>, usize) {
    let emphasized: Vec<f32> = std::iter::once(audio.first().copied().unwrap_or(0.0))
        .chain(audio.windows(2).map(|w| w[1] - 0.97 * w[0]))
        .collect();
    // Centered frames: N_FFT / 2 samples on both sides.
    let pad = N_FFT / 2;
    let n = emphasized.len();
    let mut padded = vec![0.0f32; n + 2 * pad];
    padded[pad..pad + n].copy_from_slice(&emphasized);
    // Reflected edges, as the model's own preprocessor does.
    if n > pad {
        for i in 0..pad {
            padded[pad - 1 - i] = emphasized[i + 1];
            padded[pad + n + i] = emphasized[n - 2 - i];
        }
    }
    let frames = 1 + n / HOP;

    // A symmetric Hann window, centered in the FFT frame.
    let offset = (N_FFT - WINDOW) / 2;
    let span = (WINDOW - 1) as f32;
    let window: Vec<f32> = (0..WINDOW)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / span).cos())
        .collect();
    let filters = mel_filters();

    let mut planner = realfft::RealFftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(N_FFT);
    let mut input = fft.make_input_vec();
    let mut spectrum = fft.make_output_vec();
    let mut power = vec![0.0f32; BINS];
    let mut mel = vec![0.0f32; MELS * frames];
    for t in 0..frames {
        let start = t * HOP;
        input.iter_mut().for_each(|x| *x = 0.0);
        for (i, w) in window.iter().enumerate() {
            input[offset + i] = padded.get(start + offset + i).copied().unwrap_or(0.0) * w;
        }
        let _ = fft.process(&mut input, &mut spectrum);
        for (p, c) in power.iter_mut().zip(&spectrum) {
            *p = c.norm_sqr();
        }
        for (m, row) in filters.iter().enumerate() {
            let energy: f32 = row.iter().zip(&power).map(|(w, p)| w * p).sum();
            mel[m * frames + t] = (energy + 2f32.powi(-24)).ln();
        }
    }
    // Per band: zero mean, unit variance (sample standard deviation).
    for band in mel.chunks_exact_mut(frames) {
        let n = band.len() as f32;
        let mean = band.iter().sum::<f32>() / n;
        let var = band.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / (n - 1.0).max(1.0);
        let std = var.sqrt() + 1e-5;
        band.iter_mut().for_each(|x| *x = (*x - mean) / std);
    }
    (mel, frames)
}

/// librosa's Slaney-style mel filterbank (`librosa.filters.mel` with
/// htk=False, norm="slaney") for 16 kHz, 512-point FFT, 80 bands, 0-8 kHz.
fn mel_filters() -> Vec<Vec<f32>> {
    let hz_to_mel = |hz: f64| {
        let (f_sp, min_log_hz, min_log_mel, logstep) = (200.0 / 3.0, 1000.0, 15.0, (6.4f64).ln() / 27.0);
        if hz >= min_log_hz { min_log_mel + (hz / min_log_hz).ln() / logstep } else { hz / f_sp }
    };
    let mel_to_hz = |mel: f64| {
        let (f_sp, min_log_hz, min_log_mel, logstep) = (200.0 / 3.0, 1000.0, 15.0, (6.4f64).ln() / 27.0);
        if mel >= min_log_mel { min_log_hz * (logstep * (mel - min_log_mel)).exp() } else { f_sp * mel }
    };
    let (lo, hi) = (hz_to_mel(0.0), hz_to_mel(RATE as f64 / 2.0));
    let points: Vec<f64> = (0..MELS + 2).map(|i| mel_to_hz(lo + (hi - lo) * i as f64 / (MELS + 1) as f64)).collect();
    let freqs: Vec<f64> = (0..BINS).map(|i| i as f64 * RATE as f64 / N_FFT as f64).collect();
    (0..MELS)
        .map(|m| {
            let (left, center, right) = (points[m], points[m + 1], points[m + 2]);
            let norm = 2.0 / (right - left);
            freqs
                .iter()
                .map(|&f| {
                    let rising = (f - left) / (center - left);
                    let falling = (right - f) / (right - center);
                    (rising.min(falling).max(0.0) * norm) as f32
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_every_ten_ms() {
        let audio: Vec<f32> = (0..16_000).map(|i| (i as f32 * 0.05).sin() * 0.1).collect();
        let (mel, frames) = features(&audio);
        assert_eq!(frames, 101);
        assert_eq!(mel.len(), MELS * frames);
        assert!(mel.iter().all(|x| x.is_finite()));
    }

    #[test]
    fn mel_filters_match_librosa() {
        // librosa.filters.mel(sr=16000, n_fft=512, n_mels=80, fmin=0, fmax=8000)
        let f = mel_filters();
        assert_eq!((f.len(), f[0].len()), (80, 257));
        let close = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert!(close(f[0][1], 0.022_534_56) && close(f[0][2], 0.008_637_71), "{:?}", &f[0][..4]);
        assert!(close(f[79][250], 0.002_103_56) && close(f[79][256], 0.0));
        assert!(close(f[40].iter().cloned().fold(0.0, f32::max), 0.014_444_176));
    }

    #[test]
    fn ctc_merges_repeats_and_drops_blanks() {
        let vocab: Vec<String> = ["\u{2581}na", "m", "\u{2581}a"].iter().map(|s| s.to_string()).collect();
        // classes: 0 1 2, blank = 3
        let frame = |best: usize| (0..4).map(|i| if i == best { 1.0 } else { 0.0 }).collect::<Vec<f32>>();
        let logits: Vec<f32> = [0, 0, 3, 1, 1, 3, 2].iter().flat_map(|&b| frame(b)).collect();
        let (text, confidence) = ctc_decode(&logits, 4, &vocab, 3);
        assert_eq!(text, "nam a");
        assert!(confidence < 0.0 && confidence > -1.0, "{confidence}");
    }
}
