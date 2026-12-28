//! How each language model scores a dictation piece by piece, as live
//! dictation cuts it (at pauses):
//!   cargo run --release --example languages -- <models folder> <audio.wav>...
//!
//! For every piece it prints English with and without the words before it
//! fed in first, and the Indian languages' scores, then what Utter picks.
//! Needs UTTER_VAD_MODEL (src-tauri/resources/ggml-silero-*.bin).

use std::path::Path;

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
    let wavs: Vec<String> = args.collect();
    utter_lib::parakeet::PARAKEET.setup(models.join("parakeet"));
    utter_lib::indic::INDIC.setup(models.join("indic-22"));
    let languages = utter_lib::transcribe::with_automatic(&[]);
    let engine = utter_lib::transcribe::Engine::default();
    engine.load(&languages).expect("load models");
    let vad = utter_lib::vad::Vad::default();
    vad.load(Path::new(&std::env::var_os("UTTER_VAD_MODEL").expect("UTTER_VAD_MODEL"))).expect("load voice detector");

    for wav in &wavs {
        let (mono, rate) = read_wav(wav);
        let pcm = utter_lib::audio::resample_to_16k(&mono, rate);
        // Pieces as live dictation commits them: at a pause, once there's
        // a couple of seconds or more.
        let spans = vad.spans(&pcm).expect("vad");
        let mut pieces: Vec<(f32, f32)> = Vec::new();
        for (start, end) in spans {
            match pieces.last_mut() {
                Some(last) if last.1 - last.0 < 2.0 => last.1 = end,
                _ => pieces.push((start, end)),
            }
        }
        println!("\n== {wav}");
        let mut so_far = utter_lib::transcribe::Leaning::default();
        let mut text = String::new();
        for (start, end) in pieces {
            let a = ((start - 0.25).max(0.0) * 16e3) as usize;
            let b = (((end + 0.25) * 16e3) as usize).min(pcm.len());
            let piece = utter_lib::audio::pad_for_whisper(pcm[a..b].to_vec());
            let plain = utter_lib::parakeet::PARAKEET.transcribe(&piece, "", None).unwrap();
            let heard = engine.transcribe(&piece, &languages, "", &text, &so_far).unwrap();
            println!("{start:5.1}-{end:5.1}s  {}  [{}]", heard.language, heard.scores);
            println!("          picked: {}", heard.text);
            println!("          en, nothing before: {:.2} {}", plain.confidence, plain.text);
            so_far.heard(&heard.language, end - start);
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(&heard.text);
        }
        let clean = utter_lib::cleanup::clean(&text);
        println!("all: {}", utter_lib::lists::find(&clean).map_or(clean, |l| l.render()));
    }
}
