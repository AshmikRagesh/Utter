//! "English letters": Indian languages written the way people text them
//! (Manglish, Hinglish), so ഞാൻ നാളെ വരാം comes out as "njan nale varam".
//! Only the spelling changes, never the language.
//!
//! The model is AI4Bharat's IndicXlit (MIT), Indian scripts to English
//! letters, for 20 languages: a 6 + 6 layer transformer, one word at a
//! time, about a millisecond a word. It ships as CTranslate2's model.bin
//! (a CTranslate2 conversion of the original weights,
//! huggingface.co/Singla0009/all-indic-transliteration, 46 MB), read here
//! directly and run with Apple's Accelerate, so nothing else is needed.
//!
//! IndicXlit spells formally ("kyaa", "naheen", "njaan") and sometimes
//! reaches for an English word that looks alike (कल "cull", മോനേ "money").
//! So everyday words come from a small table first, and the rest get the
//! casual spellings people actually type (`casual`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{anyhow, Context as _, Result};
use once_cell::sync::{Lazy, OnceCell};

/// A pinned revision, so the files can't change under us.
const REPO: &str = "https://huggingface.co/Singla0009/all-indic-transliteration/resolve/23279e441f195f6a45296fcee84ac89b541254ff/indicxlit_indic_en_ct2_fp32";
/// What to download, with sizes in bytes.
pub const FILES: [(&str, u64); 3] =
    [("source_vocabulary.json", 10_520), ("target_vocabulary.json", 590), ("model.bin", 46_241_103)];

/// (url, file name) of each file to download.
pub fn files() -> Vec<(String, String)> {
    FILES.iter().map(|(f, _)| (format!("{REPO}/{f}"), f.to_string())).collect()
}

pub static XLIT: Lazy<Xlit> = Lazy::new(Xlit::default);

#[derive(Default)]
pub struct Xlit {
    dir: OnceCell<PathBuf>,
    model: Mutex<Option<Model>>,
    /// Words already written, per language: a dictation repeats itself,
    /// and the live preview asks for the same words again and again.
    cache: Mutex<HashMap<(String, String), String>>,
}

impl Xlit {
    pub fn setup(&self, dir: PathBuf) {
        let _ = self.dir.set(dir);
    }

    pub fn installed(&self) -> bool {
        self.dir.get().is_some_and(|dir| FILES.iter().all(|(f, _)| dir.join(f).exists()))
    }

    pub fn unload(&self) {
        self.model.lock().unwrap().take();
    }

    /// `text` with every Indian-script word written in English letters.
    /// `language` is the dictation's language, which says how to read a
    /// script several languages share (Devanagari: Hindi, Marathi, Nepali).
    /// Anything else (English, digits, punctuation) is left as it is. If
    /// the model can't load, the text comes back unchanged.
    pub fn romanize(&self, text: &str, language: &str) -> String {
        if !text.chars().any(is_indic) {
            return text.to_string();
        }
        let mut out = String::with_capacity(text.len());
        let mut word = String::new();
        let flush = |word: &mut String, out: &mut String| {
            if !word.is_empty() {
                out.push_str(&self.word(word, language));
                word.clear();
            }
        };
        for c in text.chars() {
            if is_indic(c) {
                word.push(c);
            } else {
                flush(&mut word, &mut out);
                out.push(match c {
                    '\u{0964}' | '\u{0965}' | '\u{06D4}' => '.', // । ॥ ۔
                    '\u{060C}' => ',',                           // ،
                    '\u{061F}' => '?',                           // ؟
                    c => c,
                });
            }
        }
        flush(&mut word, &mut out);
        capitalize_sentences(&out)
    }

    fn word(&self, word: &str, language: &str) -> String {
        let Some(tag) = tag_for(word, language) else { return word.to_string() };
        let key = (tag.to_string(), word.to_string());
        if let Some(hit) = self.cache.lock().unwrap().get(&key) {
            return hit.clone();
        }
        let written = match everyday(tag, word) {
            Some(w) => w.to_string(),
            None => match self.model_words(tag, word) {
                Ok(guesses) if !guesses.is_empty() => finish(tag, word, &choose(&guesses)),
                Ok(_) => word.to_string(),
                Err(e) => {
                    crate::log!("English letters: {e:#}");
                    return word.to_string();
                }
            },
        };
        self.cache.lock().unwrap().insert(key, written.clone());
        written
    }

    /// IndicXlit's own spelling of `word`, with no table or casual rules
    /// (for checks against CTranslate2).
    pub fn raw(&self, tag: &str, word: &str) -> Result<String> {
        Ok(self.model_words(tag, word)?.into_iter().next().map(|(w, _)| w).unwrap_or_default())
    }

    /// IndicXlit's guesses for `word`, best first, with their scores.
    fn model_words(&self, tag: &str, word: &str) -> Result<Vec<(String, f32)>> {
        let mut model = self.model.lock().unwrap();
        if model.is_none() {
            let dir = self.dir.get().ok_or_else(|| anyhow!("No folder for the English letters model"))?;
            let started = std::time::Instant::now();
            *model = Some(Model::load(dir)?);
            crate::log!("English letters model ready in {} ms", started.elapsed().as_millis());
        }
        Ok(model.as_ref().unwrap().transliterate(tag, word))
    }
}

/// Letters of the scripts Utter's Indian languages are written in, with
/// their vowel signs and marks (the Arabic block covers Urdu, Sindhi and
/// Kashmiri; Meetei Mayek and Ol Chiki too, though IndicXlit can't read Ol
/// Chiki, so Santali stays as it is).
fn is_indic(c: char) -> bool {
    let c = c as u32;
    let mark = matches!(c, 0x0964 | 0x0965); // dandas are punctuation
    !mark && ((0x0900..=0x0DFF).contains(&c) || (0x0600..=0x06FF).contains(&c) || (0xABC0..=0xABFF).contains(&c) || c == 0x200C || c == 0x200D)
        && !(0x0966..=0x096F).contains(&c) // Devanagari digits
        && !(0x0660..=0x0669).contains(&c)
}

/// Which language tag to read `word` with: its script decides, and the
/// dictation's language picks among languages sharing a script.
fn tag_for(word: &str, language: &str) -> Option<&'static str> {
    let first = word.chars().find(|c| !matches!(*c as u32, 0x200C | 0x200D))? as u32;
    let script: &[&'static str] = match first {
        0x0900..=0x097F => &["hi", "mr", "ne", "mai", "sa", "gom", "brx", "doi"],
        0x0980..=0x09FF => &["bn", "as", "mni"],
        0x0A00..=0x0A7F => &["pa"],
        0x0A80..=0x0AFF => &["gu"],
        0x0B00..=0x0B7F => &["or"],
        0x0B80..=0x0BFF => &["ta"],
        0x0C00..=0x0C7F => &["te"],
        0x0C80..=0x0CFF => &["kn"],
        0x0D00..=0x0D7F => &["ml"],
        0x0600..=0x06FF => &["ur", "sd", "ks"],
        0xABC0..=0xABFF => &["mni"],
        _ => return None,
    };
    let language = match language {
        "kok" => "gom",
        "doi" => "hi", // IndicXlit has no Dogri; it's written like Hindi
        l => l,
    };
    let tag = script.iter().find(|t| **t == language).unwrap_or(&script[0]);
    // IndicXlit's own tag list (no Dogri: that's read as Hindi).
    Some(if *tag == "doi" { "hi" } else { tag })
}

// MARK: - casual spelling

/// The commonest words, spelled the way people text them. IndicXlit gets
/// these formal or wrong, and they're most of a chat message.
fn everyday(tag: &str, word: &str) -> Option<&'static str> {
    static HI: &[(&str, &str)] = &[
        ("मैं", "main"), ("में", "mein"), ("है", "hai"), ("हैं", "hain"), ("हूँ", "hoon"), ("हूं", "hoon"), ("हो", "ho"),
        ("था", "tha"), ("थी", "thi"), ("थे", "the"), ("कल", "kal"), ("आज", "aaj"), ("अभी", "abhi"), ("भी", "bhi"),
        ("क्या", "kya"), ("क्यों", "kyun"), ("कैसे", "kaise"), ("कैसा", "kaisa"), ("कहाँ", "kahan"), ("कहां", "kahan"),
        ("कब", "kab"), ("कौन", "kaun"), ("नहीं", "nahi"), ("ना", "na"), ("हाँ", "haan"), ("हां", "haan"), ("जी", "ji"),
        ("तुम", "tum"), ("तू", "tu"), ("आप", "aap"), ("हम", "hum"), ("वो", "vo"), ("वह", "vah"), ("ये", "ye"), ("यह", "yeh"),
        ("मुझे", "mujhe"), ("तुमने", "tumne"), ("मैंने", "maine"), ("उसने", "usne"), ("बाद", "baad"), ("थोड़ा", "thoda"), ("तुम्हें", "tumhe"), ("मेरा", "mera"), ("मेरी", "meri"), ("मेरे", "mere"), ("तेरा", "tera"),
        ("तुम्हारा", "tumhara"), ("उसका", "uska"), ("और", "aur"), ("तो", "to"), ("कर", "kar"), ("करो", "karo"),
        ("करना", "karna"), ("रहा", "raha"), ("रही", "rahi"), ("रहे", "rahe"), ("गया", "gaya"), ("गई", "gayi"),
        ("से", "se"), ("को", "ko"), ("का", "ka"), ("की", "ki"), ("के", "ke"), ("पर", "par"), ("लेकिन", "lekin"),
        ("बहुत", "bahut"), ("अच्छा", "accha"), ("ठीक", "theek"), ("चलो", "chalo"), ("भाई", "bhai"), ("यार", "yaar"),
        ("बस", "bas"), ("सब", "sab"), ("कुछ", "kuch"), ("एक", "ek"), ("दो", "do"), ("लिया", "liya"), ("दिया", "diya"),
        ("खाना", "khana"), ("पानी", "paani"), ("घर", "ghar"), ("काम", "kaam"), ("बात", "baat"), ("जल्दी", "jaldi"),
        ("आऊँगा", "aaunga"), ("आऊंगा", "aaunga"), ("जाऊँगा", "jaunga"), ("जाऊंगा", "jaunga"), ("बजे", "baje"),
        ("पांच", "paanch"), ("पाँच", "paanch"), ("मिलते", "milte"), ("धन्यवाद", "dhanyavaad"), ("शुक्रिया", "shukriya"),
        ("फ़ोन", "phone"), ("फोन", "phone"), ("ओके", "ok"),
    ];
    static ML: &[(&str, &str)] = &[
        ("ഞാൻ", "njan"), ("നീ", "nee"), ("നിങ്ങൾ", "ningal"), ("നമ്മൾ", "nammal"), ("ഞങ്ങൾ", "njangal"),
        ("അവൻ", "avan"), ("അവൾ", "aval"), ("അവർ", "avar"), ("ഇല്ല", "illa"), ("ഉണ്ട്", "undu"), ("ആണ്", "aanu"),
        ("അല്ല", "alla"), ("എന്ത്", "enthu"), ("എന്താ", "entha"), ("എന്താണ്", "enthanu"), ("എവിടെ", "evide"),
        ("എപ്പോൾ", "eppol"), ("എപ്പോ", "eppo"), ("ഇപ്പോൾ", "ippol"), ("ഇപ്പോ", "ippo"), ("ശരി", "sheri"),
        ("വേണം", "venam"), ("വേണ്ട", "venda"), ("പോകാം", "pokam"), ("പോടാ", "poda"), ("വാ", "va"), ("വരാം", "varam"),
        ("വരും", "varum"), ("നാളെ", "nale"), ("ഇന്ന്", "innu"), ("ഇന്നലെ", "innale"), ("ചേട്ടാ", "chetta"),
        ("ചേട്ടൻ", "chettan"), ("ചേച്ചി", "chechi"), ("മോനേ", "mone"), ("മോളേ", "mole"), ("അമ്മ", "amma"),
        ("അച്ഛൻ", "achan"), ("ഡാ", "da"), ("ഡീ", "di"), ("എന്നാൽ", "ennal"), ("പക്ഷേ", "pakshe"), ("കുറച്ച്", "kurachu"),
        ("ഒരു", "oru"), ("എനിക്ക്", "enikku"), ("നിനക്ക്", "ninakku"), ("എന്റെ", "ente"), ("നിന്റെ", "ninte"),
        ("വിശേഷം", "visesham"), ("സുഖമാണോ", "sukhamano"), ("കഴിച്ചോ", "kazhicho"), ("ഓക്കേ", "okay"),
        ("ഫോൺ", "phone"), ("താങ്ക്സ്", "thanks"), ("മണിക്ക്", "manikku"), ("അഞ്ച്", "anju"),
    ];
    let table = match tag {
        "hi" | "mai" | "ne" | "doi" => HI,
        "ml" => ML,
        _ => return None,
    };
    table.iter().find(|(w, _)| *w == word).map(|(_, r)| *r)
}

/// How far behind IndicXlit's best guess a real English word may be and
/// still win: an English word said in Malayalam or Hindi ("meeting",
/// "late") is often its second guess, behind a spelling of how it sounds
/// ("meating", "lait").
const ENGLISH_MARGIN: f32 = 0.35;

/// The guess to write: the best, unless a real English word is close
/// behind it; and the singular when the best is the same word with an "s"
/// (ऑफिस is "office", not "offices").
fn choose(guesses: &[(String, f32)]) -> String {
    let (best, top) = &guesses[0];
    let english = |w: &str| w.len() >= 4 && ENGLISH.contains(w);
    if let Some(stem) = best.strip_suffix('s') {
        if guesses.iter().any(|(g, s)| g == stem && top - s <= ENGLISH_MARGIN) {
            return stem.to_string();
        }
    }
    if !english(best) {
        if let Some((g, _)) = guesses.iter().skip(1).find(|(g, s)| english(g) && top - s <= ENGLISH_MARGIN) {
            return g.clone();
        }
    }
    best.clone()
}

/// Casual spelling, and a Malayalam word ending in ് (a half-said "u")
/// ends in "u" as people write it: നമുക്ക് "namukku", not "namukk".
fn finish(tag: &str, source: &str, written: &str) -> String {
    let written = loanword(written);
    let mut out = if ENGLISH.contains(written) || english_stem(written) { written.to_string() } else { casual(tag, written) };
    let ends_consonant = out.chars().last().is_some_and(|c| !"aeiou".contains(c));
    if tag == "ml" && source.ends_with('\u{0D4D}') && ends_consonant && !ENGLISH.contains(out.as_str()) {
        out.push('u');
    }
    out
}

/// Everyday English words IndicXlit spells by sound and never offers in
/// English, whatever the language: ലേറ്റ് "lettu", कॉल "coll".
fn loanword(written: &str) -> &str {
    match written {
        "lait" | "lett" | "lettu" | "laite" => "late",
        "coll" | "kol" => "call",
        "buzz" | "buss" => "bus",
        "klaass" | "klaas" | "claass" => "class",
        w => w,
    }
}

/// An English word with an Indian ending: സ്കൂളിൽ "schoolil" (school + il)
/// keeps its English spelling.
fn english_stem(written: &str) -> bool {
    (5..written.len()).rev().any(|n| written.is_char_boundary(n) && ENGLISH.contains(&written[..n]) && written.len() - n <= 3)
}

/// English words (macOS's word list), lowercase, read once: IndicXlit's
/// English spellings ("message", "school") are kept as they are.
static ENGLISH: Lazy<HashSet<String>> = Lazy::new(|| {
    std::fs::read_to_string("/usr/share/dict/words")
        .map(|s| s.lines().map(|w| w.to_lowercase()).collect())
        .unwrap_or_default()
});

/// IndicXlit's formal spelling made casual, as people type it: long
/// vowels written once (naale → nale, kyaa → kya, abhee → abhi), but
/// kept at the start of a word (aap, aaj) and in real English words.
fn casual(tag: &str, written: &str) -> String {
    if written.len() < 3 || ENGLISH.contains(written) {
        return written.to_string();
    }
    let dravidian = matches!(tag, "ml" | "ta" | "te" | "kn");
    let mut out = String::with_capacity(written.len());
    let chars: Vec<char> = written.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let doubled = chars.get(i + 1) == Some(&c);
        let at_end = i + 2 == chars.len();
        if doubled && i > 0 {
            match c {
                'a' => {
                    out.push('a');
                    i += 2;
                    continue;
                }
                'e' if at_end && !dravidian => {
                    out.push('i');
                    i += 2;
                    continue;
                }
                'o' if dravidian => {
                    out.push('o');
                    i += 2;
                    continue;
                }
                'o' => {
                    out.push('u');
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        out.push(c);
        i += 1;
    }
    // "baad" (बाद, later) mustn't turn into "bad".
    if out.len() >= 4 && ENGLISH.contains(out.as_str()) { written.to_string() } else { out }
}

/// A capital at the start of the text and of each sentence, as the rest of
/// Utter writes.
fn capitalize_sentences(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut start = true;
    for c in text.chars() {
        if start && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            start = false;
            continue;
        }
        if matches!(c, '.' | '?' | '!' | '\n') {
            start = true;
        } else if !c.is_whitespace() && !matches!(c, '"' | '\'' | '(' | '“') {
            start = false;
        }
        out.push(c);
    }
    out
}

// MARK: - the model

const D: usize = 256;
const HEADS: usize = 4;
const FFN: usize = 1024;
const LAYERS: usize = 6;
const BEAM: usize = 4;
/// CTranslate2's layer norm epsilon for fairseq models.
const EPS: f32 = 1e-5;

struct Linear {
    w: Vec<f32>, // [out, in]
    b: Option<Vec<f32>>,
    out: usize,
    inp: usize,
}

struct Norm {
    gamma: Vec<f32>,
    beta: Vec<f32>,
}

struct EncoderLayer {
    norm1: Norm,
    qkv: Linear,
    out: Linear,
    norm2: Norm,
    ffn1: Linear,
    ffn2: Linear,
}

struct DecoderLayer {
    norm1: Norm,
    qkv: Linear,
    self_out: Linear,
    norm2: Norm,
    q: Linear,
    kv: Linear,
    cross_out: Linear,
    norm3: Norm,
    ffn1: Linear,
    ffn2: Linear,
}

struct Model {
    src_vocab: HashMap<String, usize>,
    tgt_vocab: Vec<String>,
    /// Target tokens that may be written (letters and the end).
    allowed: Vec<bool>,
    enc_embed: Vec<f32>,
    dec_embed: Vec<f32>,
    positions: Vec<f32>,
    enc_embed_norm: Norm,
    dec_embed_norm: Norm,
    encoder: Vec<EncoderLayer>,
    enc_norm: Norm,
    decoder: Vec<DecoderLayer>,
    dec_norm: Norm,
    projection: Linear,
    eos: usize,
    unk: usize,
}

/// CTranslate2's model.bin: a header, then named tensors (version 6).
/// Only the float32 tensors are kept; the settings it also stores are
/// this model's, written into the constants above.
fn read_ct2(path: &Path) -> Result<HashMap<String, (Vec<usize>, Vec<u8>)>> {
    let bytes = std::fs::read(path).with_context(|| format!("Couldn't read {}", path.display()))?;
    let mut r = Reader { bytes: &bytes, at: 0 };
    let version = r.u32()?;
    if version < 5 {
        return Err(anyhow!("Unexpected English letters model (version {version})"));
    }
    let _spec = r.string()?;
    let _revision = r.u32()?;
    let count = r.u32()?;
    let mut tensors = HashMap::new();
    for _ in 0..count {
        let name = r.string()?;
        let rank = r.take(1)?[0] as usize;
        let mut dims = Vec::with_capacity(rank);
        for _ in 0..rank {
            dims.push(r.u32()? as usize);
        }
        let dtype = r.take(1)?[0];
        let size = r.u32()? as usize;
        let data = r.take(size)?.to_vec();
        if dtype == 0 {
            tensors.insert(name, (dims, data));
        }
    }
    Ok(tensors)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let slice = self.bytes.get(self.at..self.at + n).ok_or_else(|| anyhow!("The English letters model is damaged"))?;
        self.at += n;
        Ok(slice)
    }
    fn u32(&mut self) -> Result<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    /// A length (u16, with the closing NUL), then the bytes.
    fn string(&mut self) -> Result<String> {
        let b = self.take(2)?;
        let n = u16::from_le_bytes([b[0], b[1]]) as usize;
        let s = self.take(n)?;
        Ok(String::from_utf8_lossy(&s[..n.saturating_sub(1)]).into_owned())
    }
}

impl Model {
    fn load(dir: &Path) -> Result<Self> {
        let mut t = read_ct2(&dir.join("model.bin"))?;
        fn get(t: &mut HashMap<String, (Vec<usize>, Vec<u8>)>, name: &str) -> Result<Vec<f32>> {
            let (_, data) = t.remove(name).ok_or_else(|| anyhow!("The English letters model has no {name}"))?;
            Ok(data.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect())
        }
        fn linear(t: &mut HashMap<String, (Vec<usize>, Vec<u8>)>, name: &str, out: usize, inp: usize, bias: bool) -> Result<Linear> {
            let w = get(t, &format!("{name}/weight"))?;
            let b = if bias { Some(get(t, &format!("{name}/bias"))?) } else { None };
            if w.len() != out * inp {
                return Err(anyhow!("{name} has an unexpected size"));
            }
            Ok(Linear { w, b, out, inp })
        }
        fn norm(t: &mut HashMap<String, (Vec<usize>, Vec<u8>)>, name: &str) -> Result<Norm> {
            Ok(Norm { gamma: get(t, &format!("{name}/gamma"))?, beta: get(t, &format!("{name}/beta"))? })
        }
        let t = &mut t;
        let mut encoder = Vec::new();
        for i in 0..LAYERS {
            let p = format!("encoder/layer_{i}");
            encoder.push(EncoderLayer {
                norm1: norm(t, &format!("{p}/self_attention/layer_norm"))?,
                qkv: linear(t, &format!("{p}/self_attention/linear_0"), 3 * D, D, true)?,
                out: linear(t, &format!("{p}/self_attention/linear_1"), D, D, true)?,
                norm2: norm(t, &format!("{p}/ffn/layer_norm"))?,
                ffn1: linear(t, &format!("{p}/ffn/linear_0"), FFN, D, true)?,
                ffn2: linear(t, &format!("{p}/ffn/linear_1"), D, FFN, true)?,
            });
        }
        let mut decoder = Vec::new();
        for i in 0..LAYERS {
            let p = format!("decoder/layer_{i}");
            decoder.push(DecoderLayer {
                norm1: norm(t, &format!("{p}/self_attention/layer_norm"))?,
                qkv: linear(t, &format!("{p}/self_attention/linear_0"), 3 * D, D, true)?,
                self_out: linear(t, &format!("{p}/self_attention/linear_1"), D, D, true)?,
                norm2: norm(t, &format!("{p}/attention/layer_norm"))?,
                q: linear(t, &format!("{p}/attention/linear_0"), D, D, true)?,
                kv: linear(t, &format!("{p}/attention/linear_1"), 2 * D, D, true)?,
                cross_out: linear(t, &format!("{p}/attention/linear_2"), D, D, true)?,
                norm3: norm(t, &format!("{p}/ffn/layer_norm"))?,
                ffn1: linear(t, &format!("{p}/ffn/linear_0"), FFN, D, true)?,
                ffn2: linear(t, &format!("{p}/ffn/linear_1"), D, FFN, true)?,
            });
        }

        let src: Vec<String> = serde_json::from_slice(&std::fs::read(dir.join("source_vocabulary.json"))?)
            .context("The English letters model's alphabet is damaged")?;
        let tgt: Vec<String> = serde_json::from_slice(&std::fs::read(dir.join("target_vocabulary.json"))?)
            .context("The English letters model's alphabet is damaged")?;
        let projection = linear(t, "decoder/projection", tgt.len(), D, false)?;
        let enc_embed_norm = norm(t, "encoder/layernorm_embedding")?;
        let dec_embed_norm = norm(t, "decoder/layernorm_embedding")?;
        let enc_norm = norm(t, "encoder/layer_norm")?;
        let dec_norm = norm(t, "decoder/layer_norm")?;
        let enc_embed = get(t, "encoder/embeddings_0/weight")?;
        let dec_embed = get(t, "decoder/embeddings/weight")?;
        let positions = get(t, "encoder/position_encodings/encodings").or_else(|_| get(t, "decoder/position_encodings/encodings"))?;
        let eos = tgt.iter().position(|t| t == "</s>").unwrap_or(2);
        let unk = src.iter().position(|t| t == "<unk>").unwrap_or(3);
        let allowed = tgt.iter().enumerate().map(|(i, t)| i == eos || (t.chars().count() == 1 && t.chars().all(|c| c.is_ascii_lowercase()))).collect();
        Ok(Self {
            src_vocab: src.into_iter().enumerate().map(|(i, t)| (t, i)).collect(),
            tgt_vocab: tgt,
            allowed,
            enc_embed,
            dec_embed,
            positions,
            enc_embed_norm,
            dec_embed_norm,
            encoder,
            enc_norm,
            decoder,
            dec_norm,
            projection,
            eos,
            unk,
        })
    }

    /// One word, by beam search (4 beams, scores divided by length, as
    /// CTranslate2 does).
    fn transliterate(&self, tag: &str, word: &str) -> Vec<(String, f32)> {
        let mut source = vec![*self.src_vocab.get(&format!("__{tag}__")).unwrap_or(&self.unk)];
        source.extend(word.chars().map(|c| *self.src_vocab.get(&c.to_string()).unwrap_or(&self.unk)));
        source.push(*self.src_vocab.get("</s>").unwrap_or(&2));
        let positions = self.positions.len() / D;
        if source.len() > positions / 2 {
            return Vec::new();
        }
        let memory = self.encode(&source);
        let n = source.len();
        // Each decoder layer's keys and values of the encoded word.
        let cross: Vec<(Vec<f32>, Vec<f32>)> = self
            .decoder
            .iter()
            .map(|layer| {
                let kv = layer.kv.apply(&memory, n);
                split2(&kv, n)
            })
            .collect();

        struct Beam {
            tokens: Vec<usize>,
            score: f32,
            cache: Vec<(Vec<f32>, Vec<f32>)>, // per layer: keys, values so far
        }
        let mut beams = vec![Beam { tokens: vec![self.eos], score: 0.0, cache: vec![(Vec::new(), Vec::new()); LAYERS] }];
        let mut finished: Vec<(Vec<usize>, f32)> = Vec::new();
        let max_steps = 2 * n + 10;
        for step in 0..max_steps.min(positions - 1) {
            let rows = beams.len();
            // The newest token of each beam, embedded.
            let mut x = vec![0.0f32; rows * D];
            for (r, beam) in beams.iter().enumerate() {
                let token = *beam.tokens.last().unwrap();
                for j in 0..D {
                    x[r * D + j] = self.dec_embed[token * D + j] * 16.0 + self.positions[step * D + j];
                }
            }
            layer_norm(&mut x, &self.dec_embed_norm);
            for (l, layer) in self.decoder.iter().enumerate() {
                let mut h = x.clone();
                layer_norm(&mut h, &layer.norm1);
                let qkv = layer.qkv.apply(&h, rows);
                let mut att = vec![0.0f32; rows * D];
                for (r, beam) in beams.iter_mut().enumerate() {
                    let row = &qkv[r * 3 * D..(r + 1) * 3 * D];
                    beam.cache[l].0.extend_from_slice(&row[D..2 * D]);
                    beam.cache[l].1.extend_from_slice(&row[2 * D..]);
                    let len = beam.cache[l].0.len() / D;
                    attend(&row[..D], &beam.cache[l].0, &beam.cache[l].1, len, &mut att[r * D..(r + 1) * D]);
                }
                add(&mut x, &layer.self_out.apply(&att, rows));

                let mut h = x.clone();
                layer_norm(&mut h, &layer.norm2);
                let q = layer.q.apply(&h, rows);
                let mut att = vec![0.0f32; rows * D];
                for r in 0..rows {
                    attend(&q[r * D..(r + 1) * D], &cross[l].0, &cross[l].1, n, &mut att[r * D..(r + 1) * D]);
                }
                add(&mut x, &layer.cross_out.apply(&att, rows));

                let mut h = x.clone();
                layer_norm(&mut h, &layer.norm3);
                let mut f = layer.ffn1.apply(&h, rows);
                f.iter_mut().for_each(|v| *v = gelu(*v));
                add(&mut x, &layer.ffn2.apply(&f, rows));
            }
            layer_norm(&mut x, &self.dec_norm);
            let logits = self.projection.apply(&x, rows);
            let classes = self.tgt_vocab.len();

            let mut candidates: Vec<(usize, usize, f32)> = Vec::new(); // beam, token, total score
            for r in 0..rows {
                let row = &logits[r * classes..(r + 1) * classes];
                let max = row.iter().cloned().fold(f32::MIN, f32::max);
                let sum: f32 = row.iter().map(|v| (v - max).exp()).sum();
                let lse = max + sum.ln();
                let mut scored: Vec<(usize, f32)> =
                    row.iter().enumerate().filter(|(i, _)| self.allowed[*i]).map(|(i, v)| (i, v - lse)).collect();
                scored.sort_by(|a, b| b.1.total_cmp(&a.1));
                for (token, logp) in scored.into_iter().take(BEAM) {
                    candidates.push((r, token, beams[r].score + logp));
                }
            }
            candidates.sort_by(|a, b| b.2.total_cmp(&a.2));
            let mut next = Vec::new();
            for (r, token, score) in candidates {
                if next.len() + finished.len() >= BEAM {
                    break;
                }
                if token == self.eos {
                    let tokens = beams[r].tokens[1..].to_vec();
                    let length = (tokens.len() + 1) as f32;
                    finished.push((tokens, score / length));
                } else {
                    let mut tokens = beams[r].tokens.clone();
                    tokens.push(token);
                    next.push(Beam { tokens, score, cache: beams[r].cache.clone() });
                }
            }
            if finished.len() >= BEAM || next.is_empty() {
                break;
            }
            beams = next;
        }
        if finished.is_empty() {
            finished.extend(beams.into_iter().map(|b| {
                let length = b.tokens.len() as f32;
                (b.tokens[1..].to_vec(), b.score / length)
            }));
        }
        finished.sort_by(|a, b| b.1.total_cmp(&a.1));
        finished.into_iter().map(|(tokens, score)| (tokens.iter().map(|&t| self.tgt_vocab[t].as_str()).collect(), score)).collect()
    }

    fn encode(&self, source: &[usize]) -> Vec<f32> {
        let n = source.len();
        let mut x = vec![0.0f32; n * D];
        for (t, &token) in source.iter().enumerate() {
            for j in 0..D {
                x[t * D + j] = self.enc_embed[token * D + j] * 16.0 + self.positions[t * D + j];
            }
        }
        layer_norm(&mut x, &self.enc_embed_norm);
        for layer in &self.encoder {
            let mut h = x.clone();
            layer_norm(&mut h, &layer.norm1);
            let qkv = layer.qkv.apply(&h, n);
            let (mut q, mut k, mut v) = (vec![0.0f32; n * D], vec![0.0f32; n * D], vec![0.0f32; n * D]);
            for t in 0..n {
                q[t * D..(t + 1) * D].copy_from_slice(&qkv[t * 3 * D..t * 3 * D + D]);
                k[t * D..(t + 1) * D].copy_from_slice(&qkv[t * 3 * D + D..t * 3 * D + 2 * D]);
                v[t * D..(t + 1) * D].copy_from_slice(&qkv[t * 3 * D + 2 * D..(t + 1) * 3 * D]);
            }
            let mut att = vec![0.0f32; n * D];
            for t in 0..n {
                attend(&q[t * D..(t + 1) * D], &k, &v, n, &mut att[t * D..(t + 1) * D]);
            }
            add(&mut x, &layer.out.apply(&att, n));
            let mut h = x.clone();
            layer_norm(&mut h, &layer.norm2);
            let mut f = layer.ffn1.apply(&h, n);
            f.iter_mut().for_each(|v| *v = gelu(*v));
            add(&mut x, &layer.ffn2.apply(&f, n));
        }
        layer_norm(&mut x, &self.enc_norm);
        x
    }
}

fn split2(kv: &[f32], n: usize) -> (Vec<f32>, Vec<f32>) {
    let (mut k, mut v) = (Vec::with_capacity(n * D), Vec::with_capacity(n * D));
    for t in 0..n {
        k.extend_from_slice(&kv[t * 2 * D..t * 2 * D + D]);
        v.extend_from_slice(&kv[t * 2 * D + D..(t + 1) * 2 * D]);
    }
    (k, v)
}

/// Multi-head attention of one query over `len` keys and values.
fn attend(q: &[f32], keys: &[f32], values: &[f32], len: usize, out: &mut [f32]) {
    let dh = D / HEADS;
    let scale = 1.0 / (dh as f32).sqrt();
    let mut weights = vec![0.0f32; len];
    for h in 0..HEADS {
        let qh = &q[h * dh..(h + 1) * dh];
        let mut max = f32::MIN;
        for (t, w) in weights.iter_mut().enumerate() {
            let kh = &keys[t * D + h * dh..t * D + (h + 1) * dh];
            *w = qh.iter().zip(kh).map(|(a, b)| a * b).sum::<f32>() * scale;
            max = max.max(*w);
        }
        let mut sum = 0.0;
        for w in weights.iter_mut() {
            *w = (*w - max).exp();
            sum += *w;
        }
        let o = &mut out[h * dh..(h + 1) * dh];
        o.iter_mut().for_each(|x| *x = 0.0);
        for (t, w) in weights.iter().enumerate() {
            let vh = &values[t * D + h * dh..t * D + (h + 1) * dh];
            for (x, v) in o.iter_mut().zip(vh) {
                *x += w / sum * v;
            }
        }
    }
}

fn layer_norm(x: &mut [f32], norm: &Norm) {
    for row in x.chunks_exact_mut(D) {
        let mean = row.iter().sum::<f32>() / D as f32;
        let var = row.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / D as f32;
        let inv = 1.0 / (var + EPS).sqrt();
        for ((v, g), b) in row.iter_mut().zip(&norm.gamma).zip(&norm.beta) {
            *v = (*v - mean) * inv * g + b;
        }
    }
}

fn add(x: &mut [f32], y: &[f32]) {
    x.iter_mut().zip(y).for_each(|(a, b)| *a += b);
}

unsafe extern "C" {
    fn erff(x: f32) -> f32;
}

fn gelu(x: f32) -> f32 {
    0.5 * x * (1.0 + unsafe { erff(x / std::f32::consts::SQRT_2) })
}

#[link(name = "Accelerate", kind = "framework")]
unsafe extern "C" {
    fn cblas_sgemm(
        order: i32,
        trans_a: i32,
        trans_b: i32,
        m: i32,
        n: i32,
        k: i32,
        alpha: f32,
        a: *const f32,
        lda: i32,
        b: *const f32,
        ldb: i32,
        beta: f32,
        c: *mut f32,
        ldc: i32,
    );
}

impl Linear {
    /// `x` is `rows` × in; returns `rows` × out: x · Wᵀ + b.
    fn apply(&self, x: &[f32], rows: usize) -> Vec<f32> {
                let mut y = vec![0.0f32; rows * self.out];
        if let Some(b) = &self.b {
            for row in y.chunks_exact_mut(self.out) {
                row.copy_from_slice(b);
            }
        }
        const ROW_MAJOR: i32 = 101;
        const NO_TRANS: i32 = 111;
        const TRANS: i32 = 112;
        unsafe {
            cblas_sgemm(
                ROW_MAJOR,
                NO_TRANS,
                TRANS,
                rows as i32,
                self.out as i32,
                self.inp as i32,
                1.0,
                x.as_ptr(),
                self.inp as i32,
                self.w.as_ptr(),
                self.inp as i32,
                if self.b.is_some() { 1.0 } else { 0.0 },
                y.as_mut_ptr(),
                self.out as i32,
            );
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn casual_spelling() {
        assert_eq!(casual("ml", "naale"), "nale");
        assert_eq!(casual("ml", "pookaam"), "pokam");
        assert_eq!(casual("hi", "abhee"), "abhi");
        assert_eq!(casual("hi", "aaoonga"), "aaunga");
        // English words stay English.
        assert_eq!(casual("ml", "school"), "school");
        assert_eq!(casual("hi", "coffee"), "coffee");
    }

    #[test]
    fn picks_the_language_of_a_shared_script() {
        assert_eq!(tag_for("मी", "mr"), Some("mr"));
        assert_eq!(tag_for("मैं", "en"), Some("hi"));
        assert_eq!(tag_for("डोगरी", "doi"), Some("hi"));
        assert_eq!(tag_for("ഞാൻ", "ml"), Some("ml"));
        assert_eq!(tag_for("hello", "ml"), None);
    }

    #[test]
    fn everyday_words_and_sentences() {
        let x = Xlit::default(); // no model: only the table is used
        assert_eq!(x.romanize("ഞാൻ നാളെ വരാം.", "ml"), "Njan nale varam.");
        assert_eq!(x.romanize("meeting ഇന്ന് 5 മണിക്ക് ആണ്", "ml"), "Meeting innu 5 manikku aanu");
        assert_eq!(x.romanize("क्या तुम आ रहे हो? हाँ।", "hi"), "Kya tum आ rahe ho? Haan.");
        assert_eq!(x.romanize("Hello there", "ml"), "Hello there");
    }
}
