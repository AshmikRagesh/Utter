//! Headless check of the speech pipeline (no mic, no hotkey):
//!   cargo run --release --example transcribe -- <models folder> <audio.wav>... [languages]
//!
//! The models folder holds parakeet/ and indic-22/, as the app downloads them
//! (~/Library/Application Support/app.utter.desktop/models).
//!
//! With UTTER_VAD_MODEL (src-tauri/resources/ggml-silero-*.bin) set, voice
//! detection runs first, as in the app.
//! With UTTER_FORMAT_MODEL (the .gguf) and UTTER_LLAMA_SERVER (the binary from
//! scripts/build-llama-server.sh) set, it also runs smart formatting.

use std::path::Path;
use std::time::Instant;

fn read_wav(wav: &str) -> (Vec<f32>, u32) {
    let mut reader = hound::WavReader::open(wav).expect("open wav");
    let spec = reader.spec();
    let channels = spec.channels as usize;
    let interleaved: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader.samples::<f32>().map(|s| s.unwrap()).collect(),
        hound::SampleFormat::Int => {
            let scale = (1u64 << (spec.bits_per_sample - 1)) as f32;
            reader.samples::<i32>().map(|s| s.unwrap() as f32 / scale).collect()
        }
    };
    let mono = interleaved.chunks(channels).map(|f| f.iter().sum::<f32>() / f.len() as f32).collect();
    (mono, spec.sample_rate)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let models = std::path::PathBuf::from(args.next().expect("models folder"));
    let (wavs, rest): (Vec<String>, Vec<String>) = args.partition(|a| a.ends_with(".wav"));
    // Comma-separated codes, like "en,ml"; none for English.
    let languages: Vec<String> = rest.into_iter().next().unwrap_or_default().split(',').filter(|c| !c.is_empty() && *c != "auto").map(String::from).collect();
    let format_model = std::env::var_os("UTTER_FORMAT_MODEL").map(std::path::PathBuf::from);
    // Dictionary words, as in Settings: UTTER_WORDS="Utter, Figma".
    let vocabulary = std::env::var("UTTER_WORDS").unwrap_or_default();
    let formatter = &utter_lib::formatter::FORMATTER;

    utter_lib::parakeet::PARAKEET.setup(models.join("parakeet"));
    utter_lib::indic::INDIC.setup(models.join("indic-22"));
    let engine = utter_lib::transcribe::Engine::default();
    let t = Instant::now();
    engine.load(&languages).expect("load models");
    println!("load:    {} ms", t.elapsed().as_millis());
    if let Some(m) = &format_model {
        formatter.prepare(m.clone(), vocabulary.clone());
    }
    let vad = utter_lib::vad::Vad::default();
    if let Some(path) = std::env::var_os("UTTER_VAD_MODEL") {
        vad.load(Path::new(&path)).expect("load voice detector");
    }

    for wav in &wavs {
        let (mono, rate) = read_wav(wav);
        let mut pcm = utter_lib::audio::resample_to_16k(&mono, rate);
        if vad.is_loaded() {
            let t = Instant::now();
            let speech = vad.speech(&pcm).expect("vad");
            println!("\n{wav}: vad {} ms: {:?} of {} samples", t.elapsed().as_millis(), speech, pcm.len());
            match speech {
                Some(range) => pcm = pcm[range].to_vec(),
                None => continue,
            }
        }
        let pcm = utter_lib::audio::pad_for_whisper(pcm);
        let t = Instant::now();
        let heard = engine.transcribe(&pcm, &languages, &vocabulary, "", &utter_lib::transcribe::Leaning::default()).expect("transcribe");
        let raw = heard.text;
        println!("\n{wav}: {:.1}s audio, {} in {} ms", mono.len() as f32 / rate as f32, heard.language, t.elapsed().as_millis());
        println!("raw:     {raw}");
        let clean = utter_lib::cleanup::clean(&raw);
        println!("clean:   {clean}");
        if let Some(m) = &format_model {
            let t = Instant::now();
            let formatted = formatter.format(m, &clean, &vocabulary);
            println!("format:  {} ms\n{formatted}", t.elapsed().as_millis());
        }
    }
    formatter.stop();
}
