//! Microphone capture. The mic is only open while recording, so the macOS
//! orange "mic in use" dot disappears as soon as you let go of the hotkey.

use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

/// the speech model expects 16 kHz mono audio.
pub const WHISPER_RATE: u32 = 16_000;

pub struct Captured {
    /// Mono samples at the microphone's own sample rate.
    pub samples: Vec<f32>,
    pub sample_rate: u32,
    /// Loudest absolute sample seen, used to skip silent recordings.
    pub peak: f32,
}

impl Captured {
    pub fn seconds(&self) -> f32 {
        self.samples.len() as f32 / self.sample_rate.max(1) as f32
    }
}

/// A recording in progress. Call `stop` to close the mic and get the audio.
pub struct Recording {
    stop_tx: mpsc::Sender<()>,
    handle: JoinHandle<Captured>,
    /// What's been recorded so far, readable while recording (for live text).
    buffer: Arc<Mutex<Vec<f32>>>,
    sample_rate: u32,
}

impl Recording {
    /// Opens the microphone `mic` names (see `pick_device`) and starts
    /// recording. `on_level` is called about 60 times a second with a 0..1
    /// loudness value.
    pub fn start(mic: &str, on_level: impl Fn(f32) + Send + 'static) -> Result<Self> {
        let mic = mic.to_string();
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, String>>();
        let buffer = Arc::new(Mutex::new(Vec::<f32>::with_capacity(48_000 * 30)));
        let shared = buffer.clone();

        // cpal streams can't move between threads on macOS, so one thread owns
        // the stream for the whole recording.
        let handle = std::thread::spawn(move || {
            let opened = open_stream(&mic, buffer.clone(), on_level);
            let (stream, sample_rate) = match opened {
                Ok(v) => v,
                Err(e) => {
                    let _ = ready_tx.send(Err(e.to_string()));
                    return Captured { samples: vec![], sample_rate: WHISPER_RATE, peak: 0.0 };
                }
            };
            let _ = ready_tx.send(Ok(sample_rate));
            let _ = stop_rx.recv();
            drop(stream);
            finish_capture(&buffer, sample_rate)
        });

        match ready_rx.recv_timeout(Duration::from_secs(5)) {
            Ok(Ok(sample_rate)) => Ok(Self { stop_tx, handle, buffer: shared, sample_rate }),
            Ok(Err(e)) => Err(anyhow!(e)),
            Err(_) => Err(anyhow!("The microphone didn't start in time")),
        }
    }

    /// For testing the whole app without talking: plays a WAV file into the
    /// recording at its real speed, as if it came from the mic, then silence.
    pub fn from_file(path: &std::path::Path, on_level: impl Fn(f32) + Send + 'static) -> Result<Self> {
        let (samples, sample_rate) = read_wav(path)?;
        crate::log!("mic: test audio, {:.1}s at {sample_rate} Hz", samples.len() as f32 / sample_rate as f32);
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let buffer = Arc::new(Mutex::new(Vec::<f32>::with_capacity(samples.len())));
        let shared = buffer.clone();
        let handle = std::thread::spawn(move || {
            let chunk = (sample_rate / 100) as usize; // 10 ms
            let started = Instant::now();
            let mut pos = 0;
            loop {
                if stop_rx.try_recv().is_ok() {
                    break;
                }
                let due = (started.elapsed().as_secs_f64() * sample_rate as f64) as usize;
                while pos + chunk <= due {
                    let piece: Vec<f32> = (pos..pos + chunk).map(|i| samples.get(i).copied().unwrap_or(0.0)).collect();
                    let rms = (piece.iter().map(|s| s * s).sum::<f32>() / chunk as f32).sqrt();
                    buffer.lock().unwrap().extend_from_slice(&piece);
                    on_level((rms * 6.0).sqrt().min(1.0));
                    pos += chunk;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            finish_capture(&buffer, sample_rate)
        });
        Ok(Self { stop_tx, handle, buffer: shared, sample_rate })
    }

    /// A way to read the audio while it's still being recorded.
    pub fn tap(&self) -> Tap {
        Tap { buffer: self.buffer.clone(), sample_rate: self.sample_rate }
    }

    pub fn stop(self) -> Captured {
        let _ = self.stop_tx.send(());
        self.handle.join().unwrap_or(Captured {
            samples: vec![],
            sample_rate: WHISPER_RATE,
            peak: 0.0,
        })
    }
}

/// Reads a recording in progress (see `live.rs`).
#[derive(Clone)]
pub struct Tap {
    buffer: Arc<Mutex<Vec<f32>>>,
    pub sample_rate: u32,
}

impl Tap {
    /// The audio recorded from sample `from` on, at the mic's own rate.
    pub fn samples_from(&self, from: usize) -> Vec<f32> {
        let buffer = self.buffer.lock().unwrap();
        buffer.get(from..).map(<[f32]>::to_vec).unwrap_or_default()
    }
}

fn finish_capture(buffer: &Mutex<Vec<f32>>, sample_rate: u32) -> Captured {
    let samples = std::mem::take(&mut *buffer.lock().unwrap());
    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    Captured { samples, sample_rate, peak }
}

/// Mono samples and the sample rate of a WAV file.
pub fn read_wav(path: &std::path::Path) -> Result<(Vec<f32>, u32)> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    let channels = spec.channels.max(1) as usize;
    let interleaved: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader.samples::<f32>().collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let scale = (1u64 << (spec.bits_per_sample - 1)) as f32;
            reader.samples::<i32>().map(|s| s.map(|s| s as f32 / scale)).collect::<Result<_, _>>()?
        }
    };
    let mono = interleaved.chunks(channels).map(|f| f.iter().sum::<f32>() / f.len() as f32).collect();
    Ok((mono, spec.sample_rate))
}

/// Record from the Mac's own microphone: Bluetooth headphones switch to
/// low-quality call sound while their mic is in use, and music in them
/// drops out. The default.
pub const BUILT_IN: &str = "built-in";
/// Record from whatever macOS has as its input.
pub const SYSTEM: &str = "system";

fn device_name(device: &cpal::Device) -> String {
    device.description().map(|d| d.name().to_string()).unwrap_or_default()
}

/// The Mac's own microphone, by name ("MacBook Air Microphone").
fn is_built_in(name: &str) -> bool {
    ["MacBook", "iMac", "Built-in"].iter().any(|n| name.contains(n))
}

/// The names of the microphones connected now.
pub fn microphones() -> Vec<String> {
    let Ok(devices) = cpal::default_host().input_devices() else { return Vec::new() };
    let mut names: Vec<String> = devices.map(|d| device_name(&d)).filter(|n| !n.is_empty()).collect();
    names.dedup();
    names
}

/// `mic` is `BUILT_IN`, `SYSTEM` or a microphone's name. One that isn't
/// connected falls back to the built-in mic, then to the system's.
fn pick_device(mic: &str) -> Option<cpal::Device> {
    let host = cpal::default_host();
    let find = |want: &dyn Fn(&str) -> bool| host.input_devices().ok()?.find(|d| want(&device_name(d)));
    let chosen = match mic {
        SYSTEM => None,
        BUILT_IN => find(&is_built_in),
        name => find(&|n| n == name).or_else(|| find(&is_built_in)),
    };
    chosen.or_else(|| host.default_input_device())
}

fn open_stream(
    mic: &str,
    buffer: Arc<Mutex<Vec<f32>>>,
    on_level: impl Fn(f32) + Send + 'static,
) -> Result<(cpal::Stream, u32)> {
    let device = pick_device(mic).ok_or_else(|| anyhow!("No microphone found"))?;
    let config = device.default_input_config()?;
    let sample_rate = config.sample_rate();
    let channels = config.channels() as usize;
    let name = device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "unknown".into());
    crate::log!(
        "mic: {name}, {sample_rate} Hz, {channels} ch, {:?}",
        config.sample_format()
    );

    let stream = match config.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, config.into(), channels, buffer, on_level)?,
        SampleFormat::I16 => build::<i16>(&device, config.into(), channels, buffer, on_level)?,
        SampleFormat::I32 => build::<i32>(&device, config.into(), channels, buffer, on_level)?,
        SampleFormat::U16 => build::<u16>(&device, config.into(), channels, buffer, on_level)?,
        other => return Err(anyhow!("Unsupported microphone format {other:?}")),
    };
    stream.play()?;
    Ok((stream, sample_rate))
}

fn build<T>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    channels: usize,
    buffer: Arc<Mutex<Vec<f32>>>,
    on_level: impl Fn(f32) + Send + 'static,
) -> Result<cpal::Stream>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = channels.max(1);
    let mut last_emit = Instant::now();
    let mut sum_sq = 0.0f32;
    let mut count = 0usize;

    let stream = device.build_input_stream(
        config,
        move |data: &[T], _: &_| {
            let mut buf = buffer.lock().unwrap();
            for frame in data.chunks(channels) {
                let mono = frame.iter().map(|s| s.to_sample::<f32>()).sum::<f32>() / frame.len() as f32;
                buf.push(mono);
                sum_sq += mono * mono;
                count += 1;
            }
            drop(buf);
            if last_emit.elapsed() >= Duration::from_millis(16) && count > 0 {
                let rms = (sum_sq / count as f32).sqrt();
                // Speech RMS sits roughly between 0.01 and 0.3; stretch it to 0..1.
                on_level((rms * 6.0).sqrt().min(1.0));
                sum_sq = 0.0;
                count = 0;
                last_emit = Instant::now();
            }
        },
        |err| crate::log!("microphone error: {err}"),
        None,
    )?;
    Ok(stream)
}

/// Converts mono audio to 16 kHz with linear interpolation.
pub fn resample_to_16k(samples: &[f32], from_rate: u32) -> Vec<f32> {
    if from_rate == WHISPER_RATE || samples.is_empty() {
        return samples.to_vec();
    }
    let ratio = from_rate as f64 / WHISPER_RATE as f64;
    let out_len = (samples.len() as f64 / ratio).floor() as usize;
    (0..out_len)
        .map(|i| {
            let pos = i as f64 * ratio;
            let idx = pos.floor() as usize;
            let frac = (pos - idx as f64) as f32;
            let a = samples[idx];
            let b = *samples.get(idx + 1).unwrap_or(&a);
            a + (b - a) * frac
        })
        .collect()
}

/// the speech model needs at least one second of audio; pad short clips with silence.
pub fn pad_for_whisper(mut samples: Vec<f32>) -> Vec<f32> {
    let min = (WHISPER_RATE as f32 * 1.1) as usize;
    if samples.len() < min {
        samples.resize(min, 0.0);
    }
    samples
}
