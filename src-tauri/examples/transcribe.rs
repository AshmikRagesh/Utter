//! Headless check of the speech pipeline (no mic, no hotkey):
//!   cargo run --release --example transcribe -- <model.bin> <audio.wav> [language]

use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let model = args.next().expect("model path");
    let wav = args.next().expect("wav path");
    let language = args.next().unwrap_or_else(|| "auto".into());

    let mut reader = hound::WavReader::open(&wav).expect("open wav");
    let spec = reader.spec();
    let channels = spec.channels as usize;
    let interleaved: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader.samples::<f32>().map(|s| s.unwrap()).collect(),
        hound::SampleFormat::Int => {
            let scale = (1u64 << (spec.bits_per_sample - 1)) as f32;
            reader.samples::<i32>().map(|s| s.unwrap() as f32 / scale).collect()
        }
    };
    let mono: Vec<f32> = interleaved
        .chunks(channels)
        .map(|f| f.iter().sum::<f32>() / f.len() as f32)
        .collect();

    let engine = utter_lib::transcribe::Engine::default();
    let t = Instant::now();
    engine.load(std::path::Path::new(&model)).expect("load model");
    let load_ms = t.elapsed().as_millis();

    let pcm = utter_lib::audio::pad_for_whisper(utter_lib::audio::resample_to_16k(&mono, spec.sample_rate));
    let t = Instant::now();
    let raw = engine.transcribe(&pcm, &language, "").expect("transcribe");
    let took = t.elapsed().as_millis();

    println!("audio:   {:.1}s at {} Hz", mono.len() as f32 / spec.sample_rate as f32, spec.sample_rate);
    println!("load:    {load_ms} ms");
    println!("whisper: {took} ms");
    println!("raw:     {raw}");
    println!("clean:   {}", utter_lib::cleanup::clean(&raw));
}
