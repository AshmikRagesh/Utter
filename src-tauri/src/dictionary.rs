//! Your Dictionary words, put right by rule. The speech models can't be told
//! about them, so a name comes out as whatever English it sounds like
//! ("Attor", "Clot Code", "Ashmik Raghij"). Here every word or two of what
//! was heard is compared, by sound, with your words. Ordinary English words
//! are left alone unless the rest of a longer name is there ("cloud code" →
//! "Claude code", but never "cloud" → "Claude").

use std::collections::HashSet;
use std::sync::LazyLock;

/// macOS's own English word list.
static ENGLISH: LazyLock<HashSet<String>> = LazyLock::new(|| {
    std::fs::read_to_string("/usr/share/dict/words").unwrap_or_default().lines().map(str::to_lowercase).collect()
});

/// How alike a word must sound to be taken for yours (1 is the same).
const ONE_WORD: f32 = 0.82;
const EACH_WORD: f32 = 0.74;
const WHOLE_NAME: f32 = 0.8;
/// An English word written with a capital mid-sentence was heard as a name
/// ("Kethrah", "Versal"): yours if it sounds the same, or nearly and is long.
const HEARD_AS_NAME: f32 = 0.9;
const LONG: usize = 6;
/// Words run together or split up ("air bnb") must match nearly exactly.
const RESPLIT: f32 = 0.95;
/// Shorter words sound like too much else: only their capitals are fixed.
const SHORTEST: usize = 4;

/// Reads the word list ahead of the first dictation.
pub fn prepare() {
    LazyLock::force(&ENGLISH);
}

/// An English word, or a plain ending on one (the list has no "trips").
fn english(word: &str) -> bool {
    let word = word.to_lowercase();
    let has = |w: &str| ENGLISH.contains(w);
    has(&word)
        || ["s", "es", "ed", "d", "ing", "er", "r", "ly"].iter().any(|end| {
            word.strip_suffix(end).is_some_and(|stem| {
                let mut twice = stem.chars().rev();
                let doubled = twice.next().is_some_and(|a| twice.next() == Some(a));
                stem.len() >= 2 && (has(stem) || has(&format!("{stem}e")) || doubled && has(&stem[..stem.len() - 1]))
            })
        })
        || word.strip_suffix("ies").is_some_and(|stem| has(&format!("{stem}y")))
}

/// Roughly how a word sounds: one letter per sound, no doubles.
fn sound(word: &str) -> Vec<char> {
    let letters: Vec<char> = word.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect();
    let mut out: Vec<char> = Vec::new();
    let mut i = 0;
    while i < letters.len() {
        let next = letters.get(i + 1).copied().unwrap_or(' ');
        let (c, used) = match (letters[i], next) {
            ('p', 'h') => ('f', 2),
            ('s', 'h') => ('$', 2),
            ('c', 'h') => ('c', 2),
            ('c', 'k') => ('k', 2),
            ('g' | 't' | 'd' | 'k' | 'b', 'h') => (letters[i], 2),
            ('c', 'e' | 'i' | 'y') => ('s', 1),
            ('c' | 'q', _) => ('k', 1),
            ('z', _) => ('s', 1),
            ('w', _) => ('v', 1),
            ('y', _) => ('i', 1),
            (c, _) => (c, 1),
        };
        if out.last() != Some(&c) {
            out.push(c);
        }
        i += used;
    }
    // The silent e of "Claude".
    if out.len() > 3 && out.last() == Some(&'e') {
        out.pop();
    }
    out
}

fn vowel(c: char) -> bool {
    matches!(c, 'a' | 'e' | 'i' | 'o' | 'u')
}

fn swap(a: char, b: char) -> f32 {
    const CLOSE: [(char, char); 8] =
        [('t', 'd'), ('s', '$'), ('$', 'j'), ('g', 'j'), ('k', 'g'), ('b', 'p'), ('f', 'v'), ('m', 'n')];
    if a == b {
        0.0
    } else if vowel(a) && vowel(b) {
        0.35
    } else if CLOSE.contains(&(a, b)) || CLOSE.contains(&(b, a)) {
        0.5
    } else {
        1.0
    }
}

/// 1 for the same sound, down to 0.
fn alike(a: &[char], b: &[char]) -> f32 {
    let longest = a.len().max(b.len());
    if longest == 0 {
        return 0.0;
    }
    // A vowel more or less hardly matters in a long word; in a short one
    // it's another word ("Kate", "Kota").
    let gap = |c: char| if (vowel(c) || c == 'h') && longest > 4 { 0.4 } else { 1.0 };
    let mut row: Vec<f32> = std::iter::once(0.0)
        .chain(b.iter().scan(0.0, |sum, c| {
            *sum += gap(*c);
            Some(*sum)
        }))
        .collect();
    for &x in a {
        let mut diagonal = row[0];
        row[0] += gap(x);
        for (j, &y) in b.iter().enumerate() {
            let best = (diagonal + swap(x, y)).min(row[j] + gap(y)).min(row[j + 1] + gap(x));
            diagonal = row[j + 1];
            row[j + 1] = best;
        }
    }
    1.0 - row[b.len()] / longest as f32
}

struct Term {
    text: String,
    words: Vec<String>,
    sounds: Vec<Vec<char>>,
    /// All its words run together.
    whole: Vec<char>,
}

fn terms(vocabulary: &str) -> Vec<Term> {
    let mut terms: Vec<Term> = vocabulary
        .split([',', '\n'])
        .map(str::trim)
        .filter(|t| t.chars().any(char::is_alphanumeric))
        .map(|t| {
            let words: Vec<String> = t.split_whitespace().map(str::to_string).collect();
            Term { text: t.to_string(), sounds: words.iter().map(|w| sound(w)).collect(), whole: sound(&words.concat()), words }
        })
        .collect();
    // Longer names first, so "Claude code" is tried before "Claude".
    terms.sort_by_key(|t| std::cmp::Reverse(t.words.len()));
    terms
}

/// A word of the text, apart from the punctuation and 's around it.
struct Token<'a> {
    lead: &'a str,
    core: &'a str,
    tail: &'a str,
}

fn token(word: &str) -> Token<'_> {
    let start = word.find(char::is_alphanumeric).unwrap_or(word.len());
    let end = word.char_indices().rev().find(|(_, c)| c.is_alphanumeric()).map_or(start, |(i, c)| i + c.len_utf8());
    let core = &word[start..end];
    let owned = ["'s", "’s"].iter().find_map(|s| core.strip_suffix(s)).map_or(core.len(), str::len);
    Token { lead: &word[..start], core: &core[..owned], tail: &word[start + owned..] }
}

/// Part of an address, a number or another script: not ours to touch.
fn plain(core: &str) -> bool {
    !core.is_empty() && core.chars().all(|c| c.is_ascii_alphabetic() || matches!(c, '\'' | '-'))
}

fn matches(tokens: &[Token], term: &Term, mid_sentence: bool) -> bool {
    // A name doesn't run across a comma or a full stop.
    if tokens[..tokens.len() - 1].iter().any(|t| !t.tail.is_empty()) || tokens[1..].iter().any(|t| !t.lead.is_empty()) {
        return false;
    }
    let cores: Vec<&str> = tokens.iter().map(|t| t.core).collect();
    if cores.len() == term.words.len() && cores.iter().zip(&term.words).all(|(a, b)| a.eq_ignore_ascii_case(b)) {
        return true;
    }
    if !cores.iter().all(|c| plain(c)) || term.whole.len() < SHORTEST {
        return false;
    }
    if cores.len() != term.words.len() {
        let whole = sound(&cores.concat());
        return whole.len() >= SHORTEST && alike(&whole, &term.whole) >= RESPLIT && !cores.iter().all(|c| english(c));
    }
    let each: Vec<f32> = cores.iter().zip(&term.sounds).map(|(c, s)| alike(&sound(c), s)).collect();
    if let [score] = each[..] {
        let as_name = mid_sentence && cores[0].starts_with(|c: char| c.is_uppercase());
        let near = score > 0.99 || score >= HEARD_AS_NAME && term.whole.len() >= LONG;
        return if english(cores[0]) { as_name && near } else { score >= ONE_WORD };
    }
    // At least one word as it should be, or none of them English.
    let anchored = cores.iter().zip(&term.words).any(|(c, w)| c.eq_ignore_ascii_case(w)) || cores.iter().any(|c| !english(c));
    anchored && each.iter().all(|s| *s >= EACH_WORD) && each.iter().sum::<f32>() / each.len() as f32 >= WHOLE_NAME
}

/// `text` with your `vocabulary` (separated by commas) spelled your way.
pub fn fix(text: &str, vocabulary: &str) -> String {
    let terms = terms(vocabulary);
    if terms.is_empty() {
        return text.to_string();
    }
    text.split('\n').map(|line| fix_line(line, &terms)).collect::<Vec<_>>().join("\n")
}

fn fix_line(line: &str, terms: &[Term]) -> String {
    let tokens: Vec<Token> = line.split(' ').map(token).collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    'words: while i < tokens.len() {
        for term in terms {
            let n = term.words.len();
            for take in [n, n + 1, n.saturating_sub(1)] {
                if take == 0 || i + take > tokens.len() {
                    continue;
                }
                let window = &tokens[i..i + take];
                let mid_sentence = i > 0 && !tokens[i - 1].tail.contains(['.', '?', '!', ':']) && !tokens[i - 1].core.is_empty();
                if matches(window, term, mid_sentence) {
                    out.push(format!("{}{}{}", window[0].lead, term.text, window[take - 1].tail));
                    i += take;
                    continue 'words;
                }
            }
        }
        // One part of a name on its own keeps the name's capitals ("ashmik").
        let t = &tokens[i];
        let part = terms.iter().filter(|term| term.words.len() > 1).flat_map(|term| &term.words);
        let part = part.into_iter().find(|w| w.eq_ignore_ascii_case(t.core) && !english(w));
        out.push(format!("{}{}{}", t.lead, part.map_or(t.core, String::as_str), t.tail));
        i += 1;
    }
    out.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: &str = "Utter, Ashmik Ragesh, Vercel, Claude code, Figma, Kethra, Airbnb";

    #[test]
    fn puts_misheard_words_right() {
        for (heard, want) in [
            ("I see inaccuracies with Attor.", "I see inaccuracies with Utter."),
            ("I have added utter, it's here.", "I have added Utter, it's here."),
            ("I made it in Clot Code, on Versel.", "I made it in Claude code, on Vercel."),
            ("Open cloud code's settings", "Open Claude code's settings"),
            ("My name is Ashmik Raghij.", "My name is Ashmik Ragesh."),
            ("My name is Hashimik Ragish.", "My name is Ashmik Ragesh."),
            ("Tell ashmik that Ketra is ready", "Tell Ashmik that Kethra is ready"),
            ("Stay with Air BnB", "Stay with Airbnb"),
            ("I put Kethrah on Versal.", "I put Kethra on Vercel."),
        ] {
            assert_eq!(fix(heard, WORDS), want);
        }
    }

    #[test]
    fn leaves_everything_else_alone() {
        for text in [
            "The other matter is after the water, under the outer butter.",
            "The cloud is a clean code problem, and the source code too.",
            "We flew to Qatar on Google Cloud.",
            "Kate and her cats met Peter at Uber.",
            "Write to ashmikragesh@example.com or see figma.com today.",
            "Kya haal hai, ഞാൻ നാളെ വരാം.",
            "One.\n\n- Two\n- Three",
        ] {
            assert_eq!(fix(text, WORDS), text);
        }
        assert_eq!(fix("Anything at all.", ""), "Anything at all.");
    }
}
