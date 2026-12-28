//! How long each piece of a dictation takes, as live dictation cuts it, with
//! all the automatic languages on, and what came out (to compare versions):
//!   cargo run --release --example speed -- <models folder> <audio.wav>...
//! Needs UTTER_VAD_MODEL (src-tauri/resources/ggml-silero-*.bin).

use std::path::Path;
use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let models = std::path::PathBuf::from(args.next().expect("models folder"));
    utter_lib::parakeet::PARAKEET.setup(models.join("parakeet"));
    utter_lib::indic::INDIC.setup(models.join("indic-22"));
    let languages = utter_lib::transcribe::with_automatic(&[]);
    let engine = utter_lib::transcribe::Engine::default();
    engine.load(&languages).expect("load models");
    let vad = utter_lib::vad::Vad::default();
    vad.load(Path::new(&std::env::var_os("UTTER_VAD_MODEL").expect("UTTER_VAD_MODEL"))).expect("load voice detector");
    let silence = utter_lib::audio::pad_for_whisper(Vec::new());
    let _ = engine.transcribe(&silence, &languages, "", "", &Default::default());

    for wav in args {
        let (mono, rate) = utter_lib::audio::read_wav(Path::new(&wav)).expect("read wav");
        let pcm = utter_lib::audio::resample_to_16k(&mono, rate);
        let mut pieces: Vec<(f32, f32)> = Vec::new();
        for (start, end) in vad.spans(&pcm).expect("vad") {
            match pieces.last_mut() {
                Some(last) if last.1 - last.0 < 2.0 => last.1 = end,
                _ => pieces.push((start, end)),
            }
        }
        // Three times over, keeping each piece's quickest run.
        let mut best = vec![u128::MAX; pieces.len()];
        let mut lines = Vec::new();
        for _ in 0..3 {
            let mut leaning = utter_lib::transcribe::Leaning::with_usual(Some("en".into()));
            let mut text = String::new();
            lines.clear();
            for (i, (start, end)) in pieces.iter().enumerate() {
                let a = ((start - 0.25).max(0.0) * 16e3) as usize;
                let b = (((end + 0.25) * 16e3) as usize).min(pcm.len());
                let piece = utter_lib::audio::pad_for_whisper(pcm[a..b].to_vec());
                let t = Instant::now();
                let heard = engine.transcribe(&piece, &languages, "", &text, &leaning).unwrap();
                best[i] = best[i].min(t.elapsed().as_millis());
                leaning.heard(&heard.language, end - start);
                text = format!("{text} {}", heard.text).trim().to_string();
                lines.push(format!("{} {}", heard.language, heard.text));
            }
        }
        let name = Path::new(&wav).file_name().unwrap().to_string_lossy().into_owned();
        for (i, line) in lines.iter().enumerate() {
            eprintln!("{name} {:.1}s {} ms", pieces[i].1 - pieces[i].0, best[i]);
            println!("{name} {line}");
        }
    }
}
