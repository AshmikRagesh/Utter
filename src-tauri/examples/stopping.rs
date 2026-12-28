//! How quickly a preview and a rewrite end once you stop talking:
//!   cargo run --release --example stopping -- <models folder> <audio.wav>
//! Needs UTTER_LLAMA_SERVER (src-tauri/binaries/llama-server-*).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn main() {
    let mut args = std::env::args().skip(1);
    let models = std::path::PathBuf::from(args.next().expect("models folder"));
    let (mono, rate) = utter_lib::audio::read_wav(std::path::Path::new(&args.next().expect("a wav"))).expect("read wav");
    utter_lib::parakeet::PARAKEET.setup(models.join("parakeet"));
    let english = vec!["en".to_string()];
    let engine = utter_lib::transcribe::Engine::default();
    engine.load(&english).expect("load");
    let pcm = utter_lib::audio::resample_to_16k(&mono, rate);
    let run = |cancel: Option<&ort::session::RunOptions>| engine.transcribe_unless(&pcm, &english, "", "", &Default::default(), cancel);
    let _ = run(None);
    let t = Instant::now();
    let whole = run(None).unwrap().text;
    println!("whole preview: {} ms", t.elapsed().as_millis());
    let options = Arc::new(ort::session::RunOptions::new().unwrap());
    let other = options.clone();
    let stopper = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        let at = Instant::now();
        other.terminate().unwrap();
        at
    });
    let ended = run(Some(&options)).is_err();
    println!("stopped preview: abandoned {ended}, {} ms after stopping", stopper.join().unwrap().elapsed().as_millis());
    assert_eq!(run(None).unwrap().text, whole, "the model still works afterwards");

    let formatter = &utter_lib::formatter::FORMATTER;
    let model = models.join(utter_lib::formatter::MODEL_FILE);
    let said = "So um I was thinking we should, like, move the launch to Friday, no, Monday. ".repeat(6);
    for (what, after) in [("while the server loads", 100u64), ("while it writes", 300)] {
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let stopper = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(after));
            flag.store(true, Ordering::SeqCst);
            Instant::now()
        });
        let out = formatter.rewrite_unless(&model, &said, "", &cancel);
        println!("rewrite stopped {what}: abandoned {}, {} ms after stopping", out.is_none(), stopper.join().unwrap().elapsed().as_millis());
        std::thread::sleep(Duration::from_secs(6));
    }
    let t = Instant::now();
    let out = formatter.rewrite_within(&model, "Call me at 4, no actually 5, after the gym.", "", Duration::from_secs(20));
    println!("rewrite: {} ms: {out}", t.elapsed().as_millis());
    formatter.stop();
}
