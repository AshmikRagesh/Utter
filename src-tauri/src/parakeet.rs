//! English with NVIDIA's Parakeet TDT 0.6B v2 (CC-BY-4.0), the model
//! Nativity and Handy use for English. On Google's FLEURS English recordings
//! it gets 4.8% of words wrong against Whisper large-v3-turbo's 5.5%, and
//! takes about a quarter of a second a clip on the CPU (Whisper keeps the GPU).
//!
//! The ONNX export is istupakov/parakeet-tdt-0.6b-v2-onnx (int8 encoder,
//! about 660 MB in all). It comes with its own feature extractor
//! (`nemo128.onnx`), so audio goes in as is. Decoding is greedy TDT: at each
//! step the joint network names a token and how many frames to skip.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{anyhow, Context as _, Result};
use once_cell::sync::{Lazy, OnceCell};
use ort::session::{RunOptions, Session};

use crate::indic::{run, session};
use ort::value::Tensor;

const REPO: &str =
    "https://huggingface.co/istupakov/parakeet-tdt-0.6b-v2-onnx/resolve/0bbb45a3365852604aef28b538a8f066f4ccaa85";
/// What to download, with sizes in bytes (for one progress bar).
pub const FILES: [(&str, u64); 4] = [
    ("vocab.txt", 9_384),
    ("nemo128.onnx", 139_764),
    ("decoder_joint-model.int8.onnx", 8_998_286),
    ("encoder-model.int8.onnx", 652_184_014),
];
/// At most this many tokens per frame before moving on.
const MAX_PER_FRAME: usize = 10;
/// The prediction network's state: 2 layers of 640.
const STATE: usize = 2 * 640;
/// Below this, Parakeet has all but given up on a piece.
const FAILED: f32 = -0.6;

pub static PARAKEET: Lazy<Parakeet> = Lazy::new(Parakeet::default);

#[derive(Default)]
pub struct Parakeet {
    dir: OnceCell<PathBuf>,
    model: Mutex<Option<Model>>,
    /// Mirrors `model.is_some()`, readable without waiting: a dictation
    /// holds the model's lock while it runs, and the main thread (which
    /// also hears the talk key) must never wait for one.
    loaded: std::sync::atomic::AtomicBool,
}

/// What to download: (url, file name in the Parakeet folder). The big
/// encoder comes last (its progress is the one shown).
pub fn files() -> Vec<(String, String)> {
    FILES.iter().map(|(f, _)| (format!("{REPO}/{f}"), f.to_string())).collect()
}

/// What Parakeet heard, and how sure it is: the mean log-probability of
/// the tokens it wrote. English scores near 0 (median -0.03 on FLEURS);
/// Indian speech -0.15 to -0.65, or nothing written.
pub struct Heard {
    pub text: String,
    pub confidence: f32,
}

impl Parakeet {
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
            let dir = self.dir.get().ok_or_else(|| anyhow!("No folder for Parakeet"))?;
            let started = std::time::Instant::now();
            *model = Some(Model::load(dir)?);
            self.loaded.store(true, std::sync::atomic::Ordering::SeqCst);
            crate::log!("Parakeet ready in {} ms", started.elapsed().as_millis());
        }
        Ok(())
    }

    pub fn unload(&self) {
        self.model.lock().unwrap().take();
        self.loaded.store(false, std::sync::atomic::Ordering::SeqCst);
    }

    /// `audio` is 16 kHz mono English. `previous` is what came just before
    /// it in the same dictation: Parakeet carries on from there, so a
    /// sentence that goes on after a pause doesn't restart with a capital.
    /// `cancel` ends it early, with an error.
    pub fn transcribe(&self, audio: &[f32], previous: &str, cancel: Option<&RunOptions>) -> Result<Heard> {
        self.prepare()?;
        let mut model = self.model.lock().unwrap();
        model.as_mut().ok_or_else(|| anyhow!("Parakeet isn't loaded"))?.transcribe(audio, previous, cancel)
    }
}


struct Model {
    features: Session,
    encoder: Session,
    decoder: Session,
    vocab: Vec<String>,
}


impl Model {
    fn load(dir: &Path) -> Result<Self> {
        // "▁the 42" per line, in id order; the last is the blank.
        let vocab = std::fs::read_to_string(dir.join("vocab.txt"))
            .context("Parakeet's vocabulary is missing")?
            .lines()
            .map(|l| l.rsplit_once(' ').map_or(l, |(piece, _)| piece).to_string())
            .collect();
        Ok(Self {
            features: session(&dir.join("nemo128.onnx"), 2)?,
            encoder: session(&dir.join("encoder-model.int8.onnx"), 4)?,
            // Run once per token: one thread has no hand-over to pay for.
            decoder: session(&dir.join("decoder_joint-model.int8.onnx"), 1)?,
            vocab,
        })
    }

    /// The last few words of `text` as Parakeet's tokens (longest pieces
    /// first, as SentencePiece mostly would).
    fn tokens_of(&self, text: &str) -> Vec<usize> {
        let words: Vec<&str> = text.split_whitespace().collect();
        let tail = words[words.len().saturating_sub(8)..].iter().map(|w| format!("\u{2581}{w}")).collect::<String>();
        let chars: Vec<char> = tail.chars().collect();
        let mut out = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            let found = (i + 1..=chars.len().min(i + 16)).rev().find_map(|j| {
                let piece: String = chars[i..j].iter().collect();
                self.vocab.iter().position(|v| *v == piece).map(|id| (id, j))
            });
            match found {
                Some((id, j)) => {
                    out.push(id);
                    i = j;
                }
                None => i += 1, // a letter Parakeet doesn't have
            }
        }
        out
    }

    fn transcribe(&mut self, audio: &[f32], previous: &str, cancel: Option<&RunOptions>) -> Result<Heard> {
        let primer = self.tokens_of(previous);
        let err = |e: ort::Error| anyhow!("Transcription failed: {e}");
        let wave = Tensor::from_array(([1usize, audio.len()], audio.to_vec())).map_err(err)?;
        let wave_len = Tensor::from_array(([1usize], vec![audio.len() as i64])).map_err(err)?;
        let features = self.features.run(ort::inputs!["waveforms" => wave, "waveforms_lens" => wave_len]).map_err(err)?;
        let (shape, mel) = features["features"].try_extract_tensor::<f32>().map_err(err)?;
        let mel = Tensor::from_array((shape.iter().map(|d| *d as usize).collect::<Vec<_>>(), mel.to_vec())).map_err(err)?;
        let (_, frames) = features["features_lens"].try_extract_tensor::<i64>().map_err(err)?;
        let length = Tensor::from_array(([1usize], vec![frames[0]])).map_err(err)?;
        let encoded = run(&mut self.encoder, ort::inputs!["audio_signal" => mel, "length" => length], cancel).map_err(err)?;
        let (shape, out) = encoded["outputs"].try_extract_tensor::<f32>().map_err(err)?;
        let (_, lengths) = encoded["encoded_lengths"].try_extract_tensor::<i64>().map_err(err)?;
        // [1, 1024, T]: one column per encoder frame.
        let (dim, total) = (shape[1] as usize, shape[2] as usize);
        let steps = (lengths[0] as usize).min(total);
        let sound = Sound { out, dim, total, steps };

        // Fed the words before, Parakeet often writes a piece down as
        // nothing (two pieces in three, in one log); heard on its own, it's
        // fine. The encoder is nearly all of the work and doesn't depend on
        // those words, so only the quick decoding is done again.
        let failed = |h: &Heard| h.confidence < FAILED;
        let heard = decode(&mut self.decoder, &self.vocab, &sound, &primer)?;
        if failed(&heard) && !primer.is_empty() {
            let fresh = decode(&mut self.decoder, &self.vocab, &sound, &[])?;
            if fresh.confidence > heard.confidence {
                return Ok(fresh);
            }
        }
        Ok(heard)
    }
}

/// What the encoder made of a piece of audio: [1, dim, total], of which the
/// first `steps` frames count.
struct Sound<'a> {
    out: &'a [f32],
    dim: usize,
    total: usize,
    steps: usize,
}

/// Greedy TDT decoding, carrying on from the tokens in `primer`.
fn decode(decoder: &mut Session, vocab: &[String], sound: &Sound, primer: &[usize]) -> Result<Heard> {
    let err = |e: ort::Error| anyhow!("Transcription failed: {e}");
    let Sound { out, dim, total, steps } = *sound;
    let column = |t: usize| (0..dim).map(|d| out[d * total + t]).collect::<Vec<f32>>();
    let blank = vocab.len() - 1;
    let (mut state1, mut state2) = (vec![0f32; STATE], vec![0f32; STATE]);
    let (mut tokens, mut last, mut t, mut emitted) = (Vec::new(), blank, 0usize, 0usize);
    let mut sure = 0f32;
    // Feed the words before this audio through the prediction network,
    // as if Parakeet had just written them.
    for &token in primer {
        if steps == 0 {
            break;
        }
        let frame = Tensor::from_array(([1usize, dim, 1], column(0))).map_err(err)?;
        let target = Tensor::from_array(([1usize, 1], vec![last as i32])).map_err(err)?;
        let target_len = Tensor::from_array(([1usize], vec![1i32])).map_err(err)?;
        let s1 = Tensor::from_array(([2usize, 1, 640], state1.clone())).map_err(err)?;
        let s2 = Tensor::from_array(([2usize, 1, 640], state2.clone())).map_err(err)?;
        let step = decoder
            .run(ort::inputs![
                "encoder_outputs" => frame,
                "targets" => target,
                "target_length" => target_len,
                "input_states_1" => s1,
                "input_states_2" => s2
            ])
            .map_err(err)?;
        state1 = step["output_states_1"].try_extract_tensor::<f32>().map_err(err)?.1.to_vec();
        state2 = step["output_states_2"].try_extract_tensor::<f32>().map_err(err)?.1.to_vec();
        last = token;
    }
    while t < steps {
        let frame = Tensor::from_array(([1usize, dim, 1], column(t))).map_err(err)?;
        let target = Tensor::from_array(([1usize, 1], vec![last as i32])).map_err(err)?;
        let target_len = Tensor::from_array(([1usize], vec![1i32])).map_err(err)?;
        let s1 = Tensor::from_array(([2usize, 1, 640], state1.clone())).map_err(err)?;
        let s2 = Tensor::from_array(([2usize, 1, 640], state2.clone())).map_err(err)?;
        let step = decoder
            .run(ort::inputs![
                "encoder_outputs" => frame,
                "targets" => target,
                "target_length" => target_len,
                "input_states_1" => s1,
                "input_states_2" => s2
            ])
            .map_err(err)?;
        let (_, logits) = step["outputs"].try_extract_tensor::<f32>().map_err(err)?;
        let argmax = |xs: &[f32]| xs.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |(i, _)| i);
        let token = argmax(&logits[..=blank]);
        if token != blank {
            // log softmax of the winner over the tokens
            let top = logits[token];
            let sum: f32 = logits[..=blank].iter().map(|x| (x - top).exp()).sum();
            sure -= sum.ln();
        }
        let skip = argmax(&logits[blank + 1..]);
        if token != blank {
            state1 = step["output_states_1"].try_extract_tensor::<f32>().map_err(err)?.1.to_vec();
            state2 = step["output_states_2"].try_extract_tensor::<f32>().map_err(err)?.1.to_vec();
            tokens.push(token);
            last = token;
            emitted += 1;
        }
        if skip > 0 {
            t += skip;
            emitted = 0;
        } else if token == blank || emitted == MAX_PER_FRAME {
            t += 1;
            emitted = 0;
        }
    }
    let text: String = tokens.iter().filter_map(|&i| vocab.get(i)).map(String::as_str).collect();
    let text = text.replace('\u{2581}', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    let confidence = if tokens.is_empty() { -9.0 } else { sure / tokens.len() as f32 };
    Ok(Heard { text, confidence })
}
