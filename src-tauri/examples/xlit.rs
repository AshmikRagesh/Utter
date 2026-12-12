//! Headless check of "English letters" (xlit.rs):
//!   cargo run --release --example xlit -- <folder with model.bin> <language> <text>...
//! Prints IndicXlit's own spelling of each word, then the sentence as Utter
//! writes it (everyday words and casual spelling).

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().expect("model folder"));
    let language = args.next().expect("language");
    let text: Vec<String> = args.collect();
    let x = &utter_lib::xlit::XLIT;
    x.setup(dir);
    if std::env::var_os("UTTER_XLIT_RAW").is_some() {
        let tag = if language == "kok" { "gom".to_string() } else { language.clone() };
        let words: Vec<String> = text.iter().flat_map(|l| l.split_whitespace().map(String::from).collect::<Vec<_>>()).collect();
        let t = std::time::Instant::now();
        let out: Vec<String> = words.iter().map(|w| x.raw(&tag, w).unwrap_or_else(|e| format!("<{e}>"))).collect();
        println!("{} ms: {}", t.elapsed().as_millis(), out.join(" "));
        return;
    }
    for line in text {
        let t = std::time::Instant::now();
        let out = x.romanize(&line, &language);
        println!("{} ms\n  {line}\n  {out}", t.elapsed().as_millis());
    }
    // UTTER_XLIT_RAW=1: IndicXlit's own spelling, word by word.
    if std::env::var_os("UTTER_XLIT_RAW").is_some() {
        return;
    }
}
