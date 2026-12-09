//! Indian languages: AI4Bharat's IndicConformer, one model per language.
//!
//! Whisper barely knows Malayalam, Kannada or Tamil: on Google's FLEURS
//! recordings it gets 95% of Malayalam characters wrong, even when told the
//! language. IndicConformer (120M parameters, trained on Indian speech) gets
//! 7% wrong, 4% for Kannada and 13% for Tamil, and is quick on the CPU.
//!
//! A "language pack" is one such model (about 470 MB, downloaded when you add
//! the language). When a piece of a dictation is in a language with a pack,
//! it's written down here instead of by Whisper; Whisper still tells which
//! language you're speaking.
//!
//! The models are CTC-only ONNX exports of the NeMo checkpoints
//! (huggingface.co/sulabhkatiyar/indicconformer-120m-onnx, CC-BY-4.0, from
//! AI4Bharat's MIT-licensed models). They take NeMo's log-mel features,
//! computed below the way NeMo (and librosa) does.
//!
//! Ten more languages (Bodo, Dogri, Konkani, Kashmiri, Maithili, Manipuri,
//! Nepali, Sanskrit, Santali, Sindhi) have no model of their own: they share
//! AI4Bharat's 600M multilingual IndicConformer, which covers all 22 official
//! Indian languages. One download (about 680 MB, int8, from
//! huggingface.co/yashwork-byte/indic-conformer-600m-int8-onnx, MIT) serves
//! all ten: its CTC head scores every language's letters at once, and each
//! language reads only its own 257 (`language_masks.json`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Context as _, Result};
use once_cell::sync::{Lazy, OnceCell};
use ort::session::Session;
use ort::value::Tensor;

/// Languages with a model of their own, by ISO codes (Whisper's, where it
/// knows the language).
pub const LANGUAGES: [&str; 12] = ["as", "bn", "gu", "hi", "kn", "ml", "mr", "or", "pa", "ta", "te", "ur"];
/// Languages served by the shared multilingual model.
pub const SHARED_LANGUAGES: [&str; 10] = ["brx", "doi", "kok", "ks", "mai", "mni", "ne", "sa", "sat", "sd"];
const REPO: &str = "https://huggingface.co/sulabhkatiyar/indicconformer-120m-onnx/resolve/main";
/// A pinned revision, so the files can't change under us.
const SHARED_REPO: &str =
    "https://huggingface.co/yashwork-byte/indic-conformer-600m-int8-onnx/resolve/9c590ef62f537c30de47df62e525539938549f13/assets";
/// The shared model's folder in the packs folder (and its key when loaded).
const SHARED: &str = "multi";

pub fn has_pack(code: &str) -> bool {
    LANGUAGES.contains(&code) || is_shared(code)
}

fn is_shared(code: &str) -> bool {
    SHARED_LANGUAGES.contains(&code)
}

/// What to download for `code`'s pack: (url, path inside the packs folder).
/// The model file comes last (its progress is the one shown).
pub fn pack_files(code: &str) -> Vec<(String, String)> {
    if is_shared(code) {
        return ["vocab.json", "language_masks.json", "ctc_decoder.onnx", "encoder.onnx"]
            .iter()
            .map(|f| (format!("{SHARED_REPO}/{f}"), format!("{SHARED}/{f}")))
            .collect();
    }
    vec![
        (format!("{REPO}/{code}/vocab.json"), format!("{code}/vocab.json")),
        (format!("{REPO}/{code}/model.onnx"), format!("{code}/model.onnx")),
    ]
}

pub static PACKS: Lazy<Packs> = Lazy::new(Packs::default);

#[derive(Default)]
pub struct Packs {
    dir: OnceCell<PathBuf>,
    loaded: Mutex<HashMap<String, Arc<Mutex<Model>>>>,
}

impl Packs {
    /// Where packs live: `<models>/indic/<code>/`.
    pub fn setup(&self, dir: PathBuf) {
        let _ = self.dir.set(dir);
    }

    pub fn dir(&self) -> Option<&Path> {
        self.dir.get().map(PathBuf::as_path)
    }

    pub fn installed(&self, code: &str) -> bool {
        has_pack(code)
            && self.dir().is_some_and(|dir| {
                pack_files(code).iter().all(|(_, file)| dir.join(file).exists())
            })
    }

    pub fn all_installed(&self) -> Vec<String> {
        LANGUAGES.iter().chain(&SHARED_LANGUAGES).filter(|c| self.installed(c)).map(|c| c.to_string()).collect()
    }

    /// Loads `code`'s model if it isn't yet (about a second), so the first
    /// dictation in it doesn't wait.
    pub fn prepare(&self, code: &str) -> Result<()> {
        self.model(code).map(|_| ())
    }

    /// Frees the models none of `keep` (language codes) needs.
    pub fn keep_only(&self, keep: &[String]) {
        let keys: Vec<&str> = keep.iter().map(|c| if is_shared(c) { SHARED } else { c.as_str() }).collect();
        self.loaded.lock().unwrap().retain(|k, _| keys.contains(&k.as_str()));
    }

    fn model(&self, code: &str) -> Result<Arc<Mutex<Model>>> {
        let key = if is_shared(code) { SHARED } else { code };
        if let Some(model) = self.loaded.lock().unwrap().get(key) {
            return Ok(model.clone());
        }
        let dir = self.dir().ok_or_else(|| anyhow!("No folder for language packs"))?.join(key);
        let started = std::time::Instant::now();
        let model = if is_shared(code) { Model::load_shared(&dir)? } else { Model::load(&dir)? };
        let model = Arc::new(Mutex::new(model));
        crate::log!("{key} language pack ready in {} ms", started.elapsed().as_millis());
        self.loaded.lock().unwrap().insert(key.to_string(), model.clone());
        Ok(model)
    }

    /// `audio` is 16 kHz mono.
    pub fn recognize(&self, code: &str, audio: &[f32]) -> Result<Recognized> {
        Ok(self.recognize_all(&[code.to_string()], audio)?.remove(0).1)
    }

    /// Every one of `codes` on the same audio. Languages sharing the
    /// multilingual model run its (big) encoder once between them.
    pub fn recognize_all(&self, codes: &[String], audio: &[f32]) -> Result<Vec<(String, Recognized)>> {
        let mut out = Vec::new();
        let mut shared: Option<Encoded> = None;
        for code in codes {
            let model = self.model(code)?;
            let mut model = model.lock().unwrap();
            let recognized = match &mut *model {
                Model::Single { session, vocab } => recognize_single(session, vocab, audio)?,
                Model::Shared(m) => {
                    if shared.is_none() {
                        shared = Some(m.encode(audio)?);
                    }
                    m.decode(shared.as_ref().unwrap(), code)?
                }
            };
            out.push((code.clone(), recognized));
        }
        Ok(out)
    }
}

/// What a pack heard, and how sure it is.
pub struct Recognized {
    pub text: String,
    /// The mean log-probability of the letters it wrote (0 is certain).
    /// A pack hearing its own language scores near 0 (median -0.05 on
    /// FLEURS); another language, or English, scores far lower (-0.2 to
    /// -0.6). So when you speak several, the surest pack is the language.
    pub confidence: f32,
}

static ENVIRONMENT: Lazy<ort::Result<ort::environment::Environment>> =
    Lazy::new(|| ort::init().with_name("utter").build());

enum Model {
    /// One language's 120M model: features in, letters out.
    Single { session: Session, vocab: Vec<String> },
    /// The 600M multilingual model.
    Shared(SharedModel),
}

fn session(path: &Path, threads: usize) -> Result<Session> {
    let env = ENVIRONMENT.as_ref().map_err(|e| anyhow!("Couldn't start ONNX Runtime: {e}"))?;
    Session::builder(env)
        .map_err(|e| anyhow!("{e}"))?
        .with_intra_threads(threads)
        .map_err(|e| anyhow!("{e}"))?
        .commit_from_file(path)
        .map_err(|e| anyhow!("Couldn't load the language pack: {e}"))
}

fn threads() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(4)
}

impl Model {
    fn load(dir: &Path) -> Result<Self> {
        let vocab: Vec<String> = serde_json::from_slice(&std::fs::read(dir.join("vocab.json"))?)
            .context("The language pack's vocabulary is damaged")?;
        Ok(Self::Single { session: session(&dir.join("model.onnx"), threads())?, vocab })
    }

    fn load_shared(dir: &Path) -> Result<Self> {
        let vocab: HashMap<String, Vec<String>> = serde_json::from_slice(&std::fs::read(dir.join("vocab.json"))?)
            .context("The language pack's vocabulary is damaged")?;
        let masks: HashMap<String, Vec<bool>> = serde_json::from_slice(&std::fs::read(dir.join("language_masks.json"))?)
            .context("The language pack's language list is damaged")?;
        let masks = masks
            .into_iter()
            .map(|(code, mask)| (code, mask.iter().enumerate().filter(|(_, on)| **on).map(|(i, _)| i).collect()))
            .collect();
        Ok(Self::Shared(SharedModel {
            encoder: session(&dir.join("encoder.onnx"), threads())?,
            decoder: session(&dir.join("ctc_decoder.onnx"), threads())?,
            vocab,
            masks,
        }))
    }
}

fn recognize_single(session: &mut Session, vocab: &[String], audio: &[f32]) -> Result<Recognized> {
    let (mel, frames) = features(audio, Style::Single);
    let input = Tensor::from_array(([1usize, MELS, frames], mel)).map_err(|e| anyhow!("{e}"))?;
    let length = Tensor::from_array(([1usize], vec![frames as i64])).map_err(|e| anyhow!("{e}"))?;
    let outputs = session
        .run(ort::inputs!["audio_signal" => input, "length" => length])
        .map_err(|e| anyhow!("Transcription failed: {e}"))?;
    let (shape, logits) = outputs[0].try_extract_tensor::<f32>().map_err(|e| anyhow!("{e}"))?;
    let classes = *shape.last().ok_or_else(|| anyhow!("Unexpected model output"))? as usize;
    let (text, confidence) = ctc_decode(logits, classes, vocab, vocab.len());
    Ok(Recognized { text, confidence })
}

struct SharedModel {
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

impl SharedModel {
    fn encode(&mut self, audio: &[f32]) -> Result<Encoded> {
        let (mel, frames) = features(audio, Style::Shared);
        let input = Tensor::from_array(([1usize, MELS, frames], mel)).map_err(|e| anyhow!("{e}"))?;
        let length = Tensor::from_array(([1usize], vec![frames as i64])).map_err(|e| anyhow!("{e}"))?;
        let encoded = self
            .encoder
            .run(ort::inputs!["audio_signal" => input, "length" => length])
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
            return Err(anyhow!("The multilingual pack doesn't know {code}"));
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
#[derive(Clone, Copy, PartialEq)]
enum Style {
    /// The 120M exports: zero padding, periodic Hann window.
    Single,
    /// The 600M model's own preprocessor: reflected edges, symmetric Hann.
    Shared,
}

fn features(audio: &[f32], style: Style) -> (Vec<f32>, usize) {
    let emphasized: Vec<f32> = std::iter::once(audio.first().copied().unwrap_or(0.0))
        .chain(audio.windows(2).map(|w| w[1] - 0.97 * w[0]))
        .collect();
    // Centered frames: N_FFT / 2 samples on both sides.
    let pad = N_FFT / 2;
    let n = emphasized.len();
    let mut padded = vec![0.0f32; n + 2 * pad];
    padded[pad..pad + n].copy_from_slice(&emphasized);
    if style == Style::Shared && n > pad {
        for i in 0..pad {
            padded[pad - 1 - i] = emphasized[i + 1];
            padded[pad + n + i] = emphasized[n - 2 - i];
        }
    }
    let frames = 1 + n / HOP;

    // A Hann window, centered in the FFT frame.
    let offset = (N_FFT - WINDOW) / 2;
    let span = if style == Style::Shared { WINDOW - 1 } else { WINDOW } as f32;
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
        for style in [Style::Single, Style::Shared] {
            let audio: Vec<f32> = (0..16_000).map(|i| (i as f32 * 0.05).sin() * 0.1).collect();
            let (mel, frames) = features(&audio, style);
            assert_eq!(frames, 101);
            assert_eq!(mel.len(), MELS * frames);
            assert!(mel.iter().all(|x| x.is_finite()));
        }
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
