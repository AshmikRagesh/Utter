//! Speech to text, on the Mac's CPU: English by NVIDIA's Parakeet
//! (parakeet.rs), the 22 Indian languages by AI4Bharat's IndicConformer
//! (indic.rs).
//!
//! You say which languages you speak (English by default). With one, it's
//! written in that. With several, each model writes the piece down and the
//! surest wins: a model hearing its own language is far surer than one
//! hearing another. On FLEURS pieces of 6 s in English, Malayalam, Hindi,
//! Nepali and Tamil, this picked the right language 224 times in 225. On
//! short bits of Indian English from a laptop mic, though, the Indian
//! languages model can sound surer (it writes the English out in Hindi or
//! Malayalam letters), so an Indian language has to beat English clearly.
//!
//! Why not all 22 at once, without asking: Hindi and Urdu are one spoken
//! language in two scripts, as are several Devanagari languages, so spoken
//! Hindi came out in Urdu letters and English as Sindhi. Your list says
//! which script to write in.

use anyhow::{anyhow, Result};

use crate::indic::{self, INDIC};
use crate::parakeet::PARAKEET;

/// What was heard, and in which language.
pub struct Heard {
    pub text: String,
    /// The language code it was written down in, like "ml".
    pub language: String,
}

/// Every language Utter writes: English and the 22 Indian ones.
pub fn supported(code: &str) -> bool {
    code == "en" || indic::is_indic(code)
}

/// Which models `languages` need: (English, Indian).
fn needs(languages: &[String]) -> (bool, bool) {
    let indian = languages.iter().any(|c| indic::is_indic(c));
    let english = languages.iter().any(|c| c == "en") || !indian;
    (english, indian)
}

/// How much surer an Indian language must be than English to win. The
/// Indian languages model happily writes English speech out in Hindi or
/// Malayalam letters ("द डिजाइन लुक्स गुड"), and on a second or two of
/// English it can sound surer than Parakeet: Indian English heard as Hindi
/// by 0.11, as Malayalam by 0.02. Speech that really is Hindi or Malayalam
/// leads English by 0.25 or more.
const ENGLISH_EDGE: f32 = 0.15;
/// The language heard so far in this dictation gets this much of a head
/// start, so a dictation doesn't flip on a word or two, while switching
/// for real (a sentence in English, the next in Malayalam) still wins.
const KEEP_EDGE: f32 = 0.05;

#[derive(Default)]
pub struct Engine;

impl Engine {
    pub fn unload(&self) {
        PARAKEET.unload();
        INDIC.unload();
    }

    /// The models `languages` need are loaded.
    pub fn is_loaded(&self, languages: &[String]) -> bool {
        let (english, indian) = needs(languages);
        (!english || PARAKEET.is_loaded()) && (!indian || INDIC.is_loaded())
    }

    /// Loads the models `languages` need, and lets go of the other (about
    /// 1 GB each): someone who only speaks English never loads the Indian
    /// languages model.
    pub fn load(&self, languages: &[String]) -> Result<()> {
        let (english, indian) = needs(languages);
        if english { PARAKEET.prepare()? } else { PARAKEET.unload() }
        if indian { INDIC.prepare()? } else { INDIC.unload() }
        Ok(())
    }

    /// `audio` must be 16 kHz mono. `languages` are the codes you speak,
    /// like ["en", "ml"] (none: English). `previous` is what came just
    /// before this audio in the same dictation, so English carries on the
    /// sentence. `_vocabulary` isn't read by these models: your Corrections
    /// fix names they get wrong. `heard_so_far` is the language this
    /// dictation has been in, if any.
    pub fn transcribe(
        &self,
        audio: &[f32],
        languages: &[String],
        _vocabulary: &str,
        previous: &str,
        heard_so_far: Option<&str>,
    ) -> Result<Heard> {
        let mut languages: Vec<String> = languages.iter().filter(|c| supported(c)).cloned().collect();
        if languages.is_empty() {
            languages.push("en".into());
        }
        let indian: Vec<String> = languages.iter().filter(|c| indic::is_indic(c)).cloned().collect();
        let english = languages.iter().any(|c| c == "en");

        let mut heard: Vec<(String, String, f32)> = Vec::new();
        if english {
            let h = PARAKEET.transcribe(audio, previous)?;
            heard.push(("en".into(), h.text, h.confidence));
        }
        if !indian.is_empty() {
            for (code, r) in INDIC.recognize_all(&indian, audio)? {
                heard.push((code, r.text, r.confidence));
            }
        }
        let scores: Vec<String> = heard.iter().map(|(c, _, s)| format!("{c} {s:.2}")).collect();
        let several = heard.len() > 1;
        let (language, text) = pick(heard, heard_so_far).ok_or_else(|| anyhow!("No language to write in"))?;
        if several {
            crate::log!("language: {language} ({})", scores.join(", "));
        }
        Ok(Heard { text, language })
    }
}

/// The likeliest of what each language heard, as (code, text, confidence),
/// after the head starts: English's over the Indian languages, and the
/// language heard so far's over the rest.
fn pick(heard: Vec<(String, String, f32)>, heard_so_far: Option<&str>) -> Option<(String, String)> {
    let english = heard.iter().any(|(c, _, _)| c == "en");
    heard
        .into_iter()
        .map(|(code, text, mut score)| {
            if english && code != "en" {
                score -= ENGLISH_EDGE;
            }
            if heard_so_far == Some(code.as_str()) {
                score += KEEP_EDGE;
            }
            (code, text, score)
        })
        .max_by(|a, b| a.2.total_cmp(&b.2))
        .map(|(code, text, _)| (code, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(scores: &[(&str, f32)]) -> Vec<(String, String, f32)> {
        scores.iter().map(|(c, s)| (c.to_string(), String::new(), *s)).collect()
    }
    fn picked(scores: &[(&str, f32)], so_far: Option<&str>) -> String {
        pick(heard(scores), so_far).unwrap().0
    }

    #[test]
    fn english_written_in_indian_letters_stays_english() {
        // Seen on 1.5 s of Indian English, and in the log of a real one.
        assert_eq!(picked(&[("hi", -0.15), ("en", -0.26), ("ml", -0.41)], None), "en");
        assert_eq!(picked(&[("ml", -0.07), ("en", -0.09)], None), "en");
    }

    #[test]
    fn indian_languages_still_win_when_spoken() {
        assert_eq!(picked(&[("hi", -0.05), ("en", -0.48), ("ml", -0.68)], None), "hi");
        assert_eq!(picked(&[("hi", -0.18), ("ml", -0.43), ("en", -0.45)], None), "hi");
        // Without English, nothing is held back.
        assert_eq!(picked(&[("ml", -0.30), ("hi", -0.32)], None), "ml");
    }

    #[test]
    fn leans_to_the_language_so_far_but_can_switch() {
        assert_eq!(picked(&[("hi", -0.20), ("ml", -0.17)], Some("hi")), "hi");
        assert_eq!(picked(&[("ml", -0.06), ("en", -0.40)], Some("en")), "ml");
    }
}
