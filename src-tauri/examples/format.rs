//! Formats each line of stdin with smart formatting, for trying models:
//! `UTTER_LLAMA_SERVER=… cargo run --release --example format -- model.gguf < lines.txt`
//! (`apple` instead of a model file uses Apple's on-device model).

fn main() {
    let model = std::path::PathBuf::from(std::env::args().nth(1).expect("model file or apple"));
    let formatter = &utter_lib::formatter::FORMATTER;
    for line in std::io::stdin().lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()) {
        let started = std::time::Instant::now();
        let out = formatter.rewrite_within(&model, &utter_lib::cleanup::clean(&line), "", std::time::Duration::from_secs(20));
        println!("IN:  {line}\nOUT: {}\n({} ms)\n", out.replace('\n', " / "), started.elapsed().as_millis());
    }
    formatter.stop();
}
