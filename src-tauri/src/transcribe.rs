//! Speech to text, on the Mac's CPU: English by NVIDIA's Parakeet
//! (parakeet.rs), the 22 Indian languages by AI4Bharat's IndicConformer
//! (indic.rs).
//!
//! Utter listens for English and nine Indian languages on its own
//! (`AUTOMATIC`); others you add. With one, it's written in that. With several, each model writes the piece down and the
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
use ort::session::RunOptions;

use crate::indic::{self, INDIC};
use crate::parakeet::PARAKEET;

/// What was heard, and in which language.
pub struct Heard {
    pub text: String,
    /// The language code it was written down in, like "ml".
    pub language: String,
    /// Each language's score, like "en -0.08, hi -0.31" (for the log).
    pub scores: String,
}

/// Every language Utter writes: English and the 22 Indian ones.
pub fn supported(code: &str) -> bool {
    code == "en" || indic::is_indic(code)
}

/// The languages Utter listens for with no setup: English and the Indian
/// languages that sound clearly unlike each other. On FLEURS recordings in
/// English, Hindi, Malayalam, Kannada, Tamil and Odia, all ten on at once
/// picked the right language 137 times in 140.
///
/// The rest sound too much like one of these to be on for everyone: spoken
/// Hindi came out in Urdu letters with Urdu on, Nepali as Gujarati or
/// Hindi with Nepali off. Whoever speaks one adds it (`with_automatic`), and
/// then it's told apart (Nepali added: 15 of 15 right).
pub const AUTOMATIC: [&str; 10] = ["en", "hi", "bn", "ta", "te", "kn", "ml", "gu", "pa", "or"];

/// The languages to listen for: the automatic ones and those you added.
pub fn with_automatic(added: &[String]) -> Vec<String> {
    let mut languages: Vec<String> = AUTOMATIC.iter().map(|c| c.to_string()).collect();
    for code in added {
        if supported(code) && !languages.contains(code) {
            languages.push(code.clone());
        }
    }
    languages
}

/// Of `codes`, the ones you'd add on top of the automatic languages.
pub fn added(codes: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for code in codes {
        if supported(code) && !AUTOMATIC.contains(&code.as_str()) && !out.contains(code) {
            out.push(code.clone());
        }
    }
    out
}

/// Which models `languages` need: (English, Indian).
fn needs(languages: &[String]) -> (bool, bool) {
    let indian = languages.iter().any(|c| indic::is_indic(c));
    let english = languages.iter().any(|c| c == "en") || !indian;
    (english, indian)
}

/// How much surer an Indian language must be than English to win, by
/// length of audio. The Indian languages model happily writes English
/// speech out in Hindi or Malayalam letters ("द डिजाइन लुक्स गुड"), and on a
/// second or two of English it can sound surer than Parakeet (Indian
/// English heard as Hindi by 0.11, as Malayalam by 0.02). On longer speech
/// that doesn't happen, and real Hindi, Malayalam and Kannada lead English
/// by 0.10 or more on FLEURS (6 to 15 s), so the edge shrinks with length:
/// a flat 0.15 wrote 5 of 25 Hindi recordings in English.
fn english_edge(seconds: f32) -> f32 {
    let (short, long) = (2.0, 5.0);
    let t = ((seconds - short) / (long - short)).clamp(0.0, 1.0);
    0.15 - 0.10 * t
}
/// The language heard so far in this dictation gets this much of a head
/// start, so a dictation doesn't flip on a word or two.
const KEEP_EDGE: f32 = 0.05;
/// Your usual language (most of your dictations) gets this much of a head
/// start on a dictation's first piece, when the guess matters most.
const USUAL_EDGE: f32 = 0.05;

/// After this much speech in one language, the dictation is in it, and only
/// a clear switch takes it elsewhere (`pick`). Your log showed why: in long
/// English dictations, a piece now and then came out in Malayalam, Kannada
/// or Gujarati letters, each time because Parakeet wrote that piece down
/// badly (nothing at all, or at -1.2 to -1.7 against its usual -0.1) and the
/// Indian languages model's so-so guess (-0.23 to -0.41) won by default.
pub const SETTLE_SECONDS: f32 = 3.0;
/// What a switch away from the dictation's language needs: a piece this
/// long (a sentence, not a word or two), that the other language is this
/// sure of (spoken Hindi, Kannada or Malayalam scores -0.02 to -0.10; the
/// stray guesses above, -0.23 and worse, and in later logs a few at -0.11), leading by this much (English
/// back after a Hindi sentence led by 0.20).
const SWITCH_SECONDS: f32 = 2.5;
const SWITCH_SURE: f32 = -0.10;
const SWITCH_LEAD: f32 = 0.15;
/// Back to English takes a smaller lead, if Parakeet is this sure: it scores
/// real Indian speech -0.15 at best, while the Indian languages model writes
/// English out in Hindi letters at -0.10 to -0.14. With the lead above, whole
/// English sentences after a Hindi one stayed in Hindi letters.
const ENGLISH_SURE: f32 = -0.05;
const ENGLISH_LEAD: f32 = 0.05;

/// What a dictation leans to as it goes.
#[derive(Default, Clone, Debug)]
pub struct Leaning {
    /// The language of the pieces so far.
    pub language: Option<String>,
    /// Seconds of speech heard in `language`, in a row.
    pub seconds: f32,
    /// The language most of your dictations are in, if one clearly is.
    pub usual: Option<String>,
}

impl Leaning {
    pub fn with_usual(usual: Option<String>) -> Self {
        Self { usual, ..Self::default() }
    }

    /// The language the dictation is in for good, once it's had enough speech.
    pub fn settled(&self) -> Option<&str> {
        self.language.as_deref().filter(|_| self.seconds >= SETTLE_SECONDS)
    }

    /// A piece of `seconds` was written down in `language`.
    pub fn heard(&mut self, language: &str, seconds: f32) {
        if self.language.as_deref() == Some(language) {
            self.seconds += seconds;
        } else {
            self.language = Some(language.to_string());
            self.seconds = seconds;
        }
    }
}

/// Of the languages of past dictations (newest last), the one at least four
/// in five of the last 50 were in, if any (and there were 10 or more).
pub fn usual_language<'a>(past: impl DoubleEndedIterator<Item = &'a str>) -> Option<String> {
    let recent: Vec<&str> = past.rev().take(50).collect();
    if recent.len() < 10 {
        return None;
    }
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for code in &recent {
        match counts.iter_mut().find(|(c, _)| c == code) {
            Some((_, n)) => *n += 1,
            None => counts.push((code, 1)),
        }
    }
    let (code, n) = counts.into_iter().max_by_key(|(_, n)| *n)?;
    (n * 5 >= recent.len() * 4).then(|| code.to_string())
}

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
    /// sentence. The models can't be told your
    /// `vocabulary`, so English is matched against it afterwards (dictionary.rs). `leaning` is what the dictation has been
    /// in so far.
    pub fn transcribe(
        &self,
        audio: &[f32],
        languages: &[String],
        vocabulary: &str,
        previous: &str,
        leaning: &Leaning,
    ) -> Result<Heard> {
        self.transcribe_unless(audio, languages, vocabulary, previous, leaning, None)
    }

    /// Like `transcribe`, but terminating `cancel` from another thread ends
    /// it early, with an error: for previews, which nobody needs once you stop.
    pub fn transcribe_unless(
        &self,
        audio: &[f32],
        languages: &[String],
        vocabulary: &str,
        previous: &str,
        leaning: &Leaning,
        cancel: Option<&RunOptions>,
    ) -> Result<Heard> {
        let mut languages: Vec<String> = languages.iter().filter(|c| supported(c)).cloned().collect();
        if languages.is_empty() {
            languages.push("en".into());
        }
        let indian: Vec<String> = languages.iter().filter(|c| indic::is_indic(c)).cloned().collect();
        let english = languages.iter().any(|c| c == "en");
        let several = languages.len() > 1;
        let seconds = audio.len() as f32 / 16_000.0;

        // The model for the language you've been speaking goes first. When
        // it's so sure that nothing the other could say would change the
        // pick, the other isn't run: most pieces then take one model, not two.
        let indian_first = leaning.language.as_deref().is_some_and(indic::is_indic) && !indian.is_empty();
        let mut heard: Vec<(String, String, f32)> = Vec::new();
        if indian_first {
            heard = hear_indian(&indian, audio, cancel)?;
        }
        if english && !(indian_first && decided(&heard, &["en".into()], leaning, seconds)) {
            // Parakeet carries on from the words before, but only English
            // ones: words in Indian letters reach it as junk (a run of word
            // breaks), and English after a Hindi sentence scored -0.12 with
            // them against -0.00 without, and stayed in Hindi.
            let previous = if previous.chars().any(indian_letter) { "" } else { previous };
            let h = PARAKEET.transcribe(audio, previous, cancel)?;
            heard.insert(0, ("en".into(), h.text, h.confidence));
        }
        if !indian.is_empty() && !indian_first && !(english && decided(&heard, &indian, leaning, seconds)) {
            heard.extend(hear_indian(&indian, audio, cancel)?);
        }
        let scores = heard.iter().map(|(c, _, s)| format!("{c} {s:.2}")).collect::<Vec<_>>().join(", ");
        let (language, text) = pick(heard, leaning, seconds).ok_or_else(|| anyhow!("No language to write in"))?;
        if several {
            crate::log!("language: {language} ({scores})");
        }
        let text = if language == "en" { crate::dictionary::fix(&text, vocabulary) } else { text };
        Ok(Heard { text, language, scores })
    }
}

fn hear_indian(codes: &[String], audio: &[f32], cancel: Option<&RunOptions>) -> Result<Vec<(String, String, f32)>> {
    Ok(INDIC.recognize_all(codes, audio, cancel)?.into_iter().map(|(code, r)| (code, r.text, r.confidence)).collect())
}

/// Is the pick already certain from `heard`, whatever the languages in
/// `unheard` would score? A score is a mean log-probability, so 0 is the best
/// there is: if one already heard still wins against that, it wins.
fn decided(heard: &[(String, String, f32)], unheard: &[String], leaning: &Leaning, seconds: f32) -> bool {
    let best = |codes: &[String]| codes.iter().map(|c| (c.clone(), String::new(), 0.0)).collect::<Vec<_>>();
    // English first, as in the real thing (it matters for ties).
    let all = if unheard.iter().any(|c| c == "en") {
        [best(unheard), heard.to_vec()].concat()
    } else {
        [heard.to_vec(), best(unheard)].concat()
    };
    pick(all, leaning, seconds).is_some_and(|(code, _)| !unheard.contains(&code))
}

/// A letter of an Indian script (or Urdu's).
fn indian_letter(c: char) -> bool {
    matches!(c as u32, 0x0600..=0x06FF | 0x0900..=0x0DFF | 0xABC0..=0xABFF)
}

/// The likeliest of what each language heard, as (code, text, confidence),
/// after the head starts: English's over the Indian languages, the
/// dictation's language over the rest (or, on its first piece, your usual
/// one). Once the dictation has settled on a language, it stays in it
/// unless another is clearly spoken (`SWITCH_*`).
fn pick(heard: Vec<(String, String, f32)>, leaning: &Leaning, seconds: f32) -> Option<(String, String)> {
    let english = heard.iter().any(|(c, _, _)| c == "en");
    let edge = english_edge(seconds);
    let favored = leaning.language.as_deref().map(|l| (l, KEEP_EDGE)).or(leaning.usual.as_deref().map(|l| (l, USUAL_EDGE)));
    let adjusted = |code: &str, score: f32| {
        let mut score = score;
        if english && code != "en" {
            score -= edge;
        }
        if let Some((favored, by)) = favored {
            if favored == code {
                score += by;
            }
        }
        score
    };
    let best = heard.iter().max_by(|a, b| adjusted(&a.0, a.2).total_cmp(&adjusted(&b.0, b.2)))?;
    if let Some(settled) = leaning.settled() {
        if best.0 != settled {
            if let Some(stay) = heard.iter().find(|(c, _, _)| c == settled) {
                let (sure, lead) = if best.0 == "en" && best.2 >= ENGLISH_SURE { (ENGLISH_SURE, ENGLISH_LEAD) } else { (SWITCH_SURE, SWITCH_LEAD) };
                let clear = seconds >= SWITCH_SECONDS && best.2 >= sure && best.2 - stay.2 >= lead;
                if !clear {
                    return Some((stay.0.clone(), stay.1.clone()));
                }
            }
        }
    }
    Some((best.0.clone(), best.1.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(scores: &[(&str, f32)]) -> Vec<(String, String, f32)> {
        scores.iter().map(|(c, s)| (c.to_string(), String::new(), *s)).collect()
    }
    fn leaning(language: Option<&str>, seconds: f32) -> Leaning {
        Leaning { language: language.map(String::from), seconds, usual: None }
    }
    fn picked(scores: &[(&str, f32)], so_far: Option<&str>) -> String {
        pick(heard(scores), &leaning(so_far, 0.0), 1.5).unwrap().0
    }
    /// In a dictation that's had 10 s of `settled`, a piece of `seconds`.
    fn picked_settled(scores: &[(&str, f32)], settled: &str, seconds: f32) -> String {
        pick(heard(scores), &leaning(Some(settled), 10.0), seconds).unwrap().0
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
    fn long_speech_needs_less_of_a_lead() {
        assert!((english_edge(1.0) - 0.15).abs() < 1e-6);
        assert!((english_edge(8.0) - 0.05).abs() < 1e-6);
        // Hindi leading English by 0.10 on a long recording is Hindi.
        assert_eq!(pick(heard(&[("hi", -0.06), ("en", -0.16)]), &Leaning::default(), 8.0).unwrap().0, "hi");
    }

    #[test]
    fn leans_to_the_language_so_far_before_it_settles() {
        assert_eq!(picked(&[("hi", -0.20), ("ml", -0.17)], Some("hi")), "hi");
        assert_eq!(picked(&[("ml", -0.06), ("en", -0.40)], Some("en")), "ml");
    }

    #[test]
    fn a_settled_dictation_ignores_stray_guesses() {
        // From the log: pieces of long English dictations that Parakeet
        // wrote down badly, and came out in Indian letters.
        assert_eq!(picked_settled(&[("en", -9.0), ("hi", -0.34), ("ml", -0.23), ("pa", -0.25)], "en", 2.7), "en");
        assert_eq!(picked_settled(&[("en", -1.69), ("kn", -0.24), ("te", -0.33)], "en", 3.4), "en");
        assert_eq!(picked_settled(&[("en", -1.20), ("gu", -0.41), ("hi", -0.43)], "en", 3.6), "en");
        assert_eq!(picked_settled(&[("en", -1.24), ("gu", -0.30), ("hi", -0.27)], "en", 3.0), "en");
        assert_eq!(picked_settled(&[("en", -1.42), ("bn", -0.11), ("hi", -0.13)], "en", 4.0), "en");
        // A word or two is never enough, however sure.
        assert_eq!(picked_settled(&[("en", -0.90), ("hi", -0.04)], "en", 1.8), "en");
    }

    #[test]
    fn a_settled_dictation_still_switches_for_a_sentence() {
        // A sentence of Hindi in an English dictation, scored like the
        // log's real Hindi.
        assert_eq!(picked_settled(&[("en", -1.41), ("hi", -0.09), ("gu", -0.15)], "en", 4.0), "hi");
        assert_eq!(picked_settled(&[("en", -0.92), ("hi", -0.07)], "en", 3.0), "hi");
        // And back to English after Malayalam, or after Hindi (as heard on
        // "So we will push the launch to Friday" after a Hindi sentence).
        assert_eq!(picked_settled(&[("en", -0.05), ("ml", -0.60)], "ml", 3.0), "en");
        assert_eq!(picked_settled(&[("en", -0.00), ("hi", -0.20), ("te", -0.20)], "hi", 2.8), "en");
        // Measured on English sentences after three Hindi ones.
        assert_eq!(picked_settled(&[("en", -0.04), ("hi", -0.13), ("bn", -0.08)], "hi", 3.6), "en");
        assert_eq!(picked_settled(&[("en", -0.00), ("hi", -0.14), ("kn", -0.11)], "hi", 4.9), "en");
        assert_eq!(picked_settled(&[("en", -0.00), ("hi", -0.10), ("pa", -0.16)], "hi", 3.9), "en");
        // Real Hindi stays Hindi.
        assert_eq!(picked_settled(&[("en", -0.30), ("hi", -0.09), ("gu", -0.15)], "hi", 3.6), "hi");
        assert_eq!(picked_settled(&[("en", -0.15), ("hi", -0.10)], "hi", 3.6), "hi");
    }

    #[test]
    fn a_model_is_skipped_only_when_it_could_not_change_the_pick() {
        let indian: Vec<String> = AUTOMATIC[1..].iter().map(|c| c.to_string()).collect();
        let english = vec!["en".to_string()];
        let mut skipped = 0;
        let leanings = [
            Leaning::default(),
            Leaning::with_usual(Some("en".into())),
            Leaning::with_usual(Some("hi".into())),
            leaning(Some("en"), 1.0),
            leaning(Some("hi"), 1.0),
            leaning(Some("en"), 10.0),
            leaning(Some("hi"), 10.0),
        ];
        let steps: Vec<f32> = (0..=40).map(|i| i as f32 * -0.01).chain([-0.6, -1.2, -9.0]).collect();
        for l in &leanings {
            for seconds in [1.1, 2.4, 2.6, 4.0, 8.0] {
                for &a in &steps {
                    let en = heard(&[("en", a)]);
                    let hi = heard(&[("hi", a), ("ml", a - 0.1)]);
                    for &b in &steps {
                        if decided(&en, &indian, l, seconds) {
                            skipped += 1;
                            let all = heard(&[("en", a), ("hi", b), ("ml", b - 0.05)]);
                            assert_eq!(pick(all, l, seconds).unwrap().0, "en", "{l:?} {seconds} {a} {b}");
                        }
                        if decided(&hi, &english, l, seconds) {
                            skipped += 1;
                            let all = heard(&[("en", b), ("hi", a), ("ml", a - 0.1)]);
                            assert_eq!(pick(all, l, seconds).unwrap().0, "hi", "{l:?} {seconds} {a} {b}");
                        }
                    }
                }
            }
        }
        assert!(skipped > 0);
        // Usual English skips the other model; doubtful English doesn't.
        assert!(decided(&heard(&[("en", -0.05)]), &indian, &leaning(Some("en"), 10.0), 4.0));
        assert!(!decided(&heard(&[("en", -0.40)]), &indian, &leaning(Some("en"), 10.0), 4.0));
    }

    #[test]
    fn settles_after_a_few_seconds_in_one_language() {
        let mut l = Leaning::default();
        l.heard("en", 2.0);
        assert_eq!(l.settled(), None);
        l.heard("en", 1.5);
        assert_eq!(l.settled(), Some("en"));
        // A switch starts the count again.
        l.heard("hi", 2.0);
        assert_eq!(l.settled(), None);
    }

    #[test]
    fn the_first_piece_leans_to_your_usual_language() {
        let usual = Leaning::with_usual(Some("en".into()));
        // Close on 1.5 s: English, the usual, wins...
        assert_eq!(pick(heard(&[("hi", -0.06), ("en", -0.24)]), &usual, 1.5).unwrap().0, "en");
        assert_eq!(pick(heard(&[("hi", -0.06), ("en", -0.24)]), &Leaning::default(), 1.5).unwrap().0, "hi");
        // ...but clear Hindi is still Hindi.
        assert_eq!(pick(heard(&[("hi", -0.05), ("en", -0.48)]), &usual, 1.5).unwrap().0, "hi");
    }

    #[test]
    fn usual_language_needs_most_dictations_in_it() {
        let mostly: Vec<&str> = std::iter::repeat("en").take(45).chain(std::iter::repeat("ml").take(5)).collect();
        assert_eq!(usual_language(mostly.iter().copied()), Some("en".into()));
        let mixed: Vec<&str> = std::iter::repeat("en").take(30).chain(std::iter::repeat("ml").take(20)).collect();
        assert_eq!(usual_language(mixed.iter().copied()), None);
        assert_eq!(usual_language(["en"; 5].iter().copied()), None);
    }
}
