//! What the rules alone (mending pauses, Dictionary words, lists) change in
//! past dictations, to look for wrong changes:
//!   cargo run --release --example tidy -- history.json "Utter, Figma"

fn main() {
    let mut args = std::env::args().skip(1);
    let file = std::fs::read_to_string(args.next().expect("history.json")).expect("read history");
    let words = args.next().unwrap_or_default();
    let history: Vec<serde_json::Value> = serde_json::from_str(&file).expect("json");
    for text in history.iter().filter_map(|e| e["text"].as_str()) {
        let mended = utter_lib::cleanup::mend(text);
        let fixed = utter_lib::dictionary::fix(&mended, &words);
        let corrected = utter_lib::cleanup::correct(&fixed);
        for (name, a, b) in [("mend", text, &mended), ("word", mended.as_str(), &fixed), ("correct", fixed.as_str(), &corrected)] {
            let (a, b): (Vec<&str>, Vec<&str>) = (a.split(' ').collect(), b.split(' ').collect());
            let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
            if a != b {
                let near = |w: &[&str]| w[same.saturating_sub(3)..(same + 4).min(w.len())].join(" ");
                println!("{name}: {} => {}", near(&a), near(&b));
            }
        }
        if let Some(list) = utter_lib::lists::find(&fixed) {
            println!("LIST from: {text}\n{}\n", list.render());
        }
    }
}
