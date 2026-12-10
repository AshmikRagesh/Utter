//! Speech to text, on the Mac's CPU: English by NVIDIA's Parakeet
//! (parakeet.rs), the 22 Indian languages by AI4Bharat's IndicConformer
//! (indic.rs).
//!
//! You say which languages you speak (English by default). With one, it's
//! written in that. With several, each model writes the piece down and the
//! surest wins: a model hearing its own language is far surer than one
//! hearing another. On FLEURS pieces of 6 s in English, Malayalam, Hindi,
//! Nepali and Tamil, this picked the right language 224 times in 225, and
//! never took English for an Indian language or the other way round.

use anyhow::{anyhow, Result};

use crate::indic::{self, INDIC};
use crate::parakeet::PARAKEET;

/// What was heard, and in which language.
pub struct Heard {
    pub text: String,
    /// The language code it was written down in, like "ml".
    pub language: String,
    /// The language is beyond doubt (only one to choose from, or a clear
    /// winner), so the rest of the dictation can skip checking it.
    pub sure: bool,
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

/// A winner this far ahead of the next language is beyond doubt.
const CLEAR_LEAD: f32 = 0.1;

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
    /// fix names they get wrong.
    pub fn transcribe(&self, audio: &[f32], languages: &[String], _vocabulary: &str, previous: &str) -> Result<Heard> {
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
        heard.sort_by(|a, b| b.2.total_cmp(&a.2));
        let mut ranked = heard.into_iter();
        let (language, text, best) = ranked.next().ok_or_else(|| anyhow!("No language to write in"))?;
        let runner_up = ranked.next();
        if let Some((_, _, second)) = &runner_up {
            crate::log!("language: {language} ({best:.2}, next {second:.2})");
        }
        let sure = runner_up.is_none_or(|(_, _, second)| best - second >= CLEAR_LEAD);
        Ok(Heard { text, language, sure })
    }
}
