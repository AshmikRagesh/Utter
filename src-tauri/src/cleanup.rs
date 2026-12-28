//! Rule-based tidy-up of Whisper's output: drops "um"/"uh", sound tags like
//! [BLANK_AUDIO], and fixes capitals at the start of sentences.

const FILLERS: &[&str] = &["um", "umm", "uh", "uhh", "uhm", "erm", "er", "hmm", "mm", "mhm", "ah"];

const SOUND_TAGS: &[&str] = &[
    "music", "silence", "inaudible", "laughs", "laughter", "applause", "noise", "coughs",
    "sighs", "background noise", "blank_audio",
];

/// Things Whisper sometimes invents when it hears nothing at all.
const SILENCE_HALLUCINATIONS: &[&str] = &[
    "thank you.", "thanks for watching!", "thank you for watching.", "you", "bye.", ".",
    // Lines of transcribe.rs's style prompt, which Whisper repeats when it hears only noise.
    "hello.", "here's what i think.", "here's what i think, and why it matters.", "and why it matters.",
];

pub fn clean(raw: &str) -> String {
    let text = strip_tags(raw);
    if SILENCE_HALLUCINATIONS.contains(&text.trim().to_lowercase().as_str()) {
        return String::new();
    }
    let text = drop_fillers(&text);
    let text = collapse_repeats(&text);
    capitalize_sentences(&correct(&mend(&text)))
}

/// `clean` for a piece of a longer dictation that comes after `before`:
/// if that stopped mid-sentence, the piece carries on in lowercase instead
/// of starting a new sentence ("…channels, styles in the West").
pub fn clean_piece(raw: &str, before: &str) -> String {
    let text = clean(raw);
    let mid_sentence = before.trim_end().chars().last().is_some_and(|c| !matches!(c, '.' | '?' | '!' | ':' | '\n'));
    let mut chars = text.chars();
    match chars.next() {
        // "I" and words in capitals (NASA) keep theirs; the model's own
        // capital on a name it can't tell from a word stays too, if it wrote
        // one mid-sentence (raw starts lowercase then).
        Some(first) if mid_sentence && raw.trim_start().starts_with(|c: char| c.is_lowercase()) => {
            first.to_lowercase().chain(chars).collect()
        }
        _ => text,
    }
}

/// Words no sentence ends with: a full stop after one is only a pause for
/// thought, which the speech model takes for the end ("give me the. Right one").
const UNFINISHED: &[&str] = &["the", "a", "an", "and", "or", "because", "my", "our", "your", "their", "if", "every"];
/// Small words that are only ever said twice by accident ("the the", "it it").
const STUTTERED: &[&str] = &[
    "the", "a", "an", "and", "of", "to", "in", "i", "it", "it's", "we", "you", "they", "is", "are", "was", "but", "my",
    "for", "with", "this", "at", "or", "if", "as",
];
/// Words that carry on a sentence, so they lose the capital a pause gave them.
/// Others keep it: they may be names.
const CARRY_ON: &[&str] = &[
    "the", "a", "an", "and", "or", "but", "so", "because", "if", "when", "where", "which", "that", "this", "these",
    "those", "then", "it", "it's", "we", "you", "they", "he", "she", "is", "are", "was", "were", "to", "of", "in",
    "on", "at", "for", "from", "with", "by", "as", "after", "before", "how", "what", "who", "my", "our", "your",
    "their", "right", "also", "not", "just", "other", "same", "all", "some", "more", "most", "users", "user", "do",
    "does", "have", "has", "can", "could", "would", "should", "will", "there", "whatever", "whenever",
];

/// What can take another's place: a number for a number, a day for a day.
#[derive(PartialEq)]
enum Swap {
    Number,
    Day,
    Month,
}

fn swappable(word: &str) -> Option<Swap> {
    const NUMBERS: &[&str] = &[
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "fifteen",
        "twenty", "thirty", "forty", "fifty",
    ];
    const DAYS: &[&str] =
        &["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "today", "tomorrow", "tonight"];
    const MONTHS: &[&str] = &[
        "january", "february", "march", "april", "june", "july", "august", "september", "october", "november", "december",
    ];
    let word = word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    let digits = word.trim_end_matches("am").trim_end_matches("pm").trim_end_matches('%');
    if NUMBERS.contains(&word.as_str())
        || digits.starts_with(|c: char| c.is_ascii_digit()) && digits.chars().all(|c| c.is_ascii_digit() || matches!(c, ':' | '.' | ','))
    {
        Some(Swap::Number)
    } else if DAYS.contains(&word.as_str()) {
        Some(Swap::Day)
    } else if MONTHS.contains(&word.as_str()) {
        Some(Swap::Month)
    } else {
        None
    }
}

/// How many words from `words[0]` on say "that was wrong" ("no", "sorry",
/// "no, actually", "I mean").
fn correcting(words: &[&str]) -> usize {
    let bare = |i: usize| words.get(i).map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()).unwrap_or_default();
    let mut n = match (bare(0).as_str(), bare(1).as_str()) {
        ("i", "mean" | "meant") | ("make", "that" | "it") => 2,
        ("no" | "sorry" | "wait", _) => 1,
        _ => return 0,
    };
    loop {
        match (bare(n).as_str(), bare(n + 1).as_str()) {
            ("i", "mean" | "meant") | ("make", "that" | "it") => n += 2,
            ("no" | "sorry" | "wait" | "actually", _) => n += 1,
            _ => return n,
        }
    }
}

/// "at 4, no, actually 5" → "at 5". Only a number for a number, or a day for
/// a day: there it's plain what replaces what. The rest is for the model.
pub fn correct(input: &str) -> String {
    let words: Vec<&str> = input.split(' ').collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let word = words[i];
        i += 1;
        if let Some(kind) = swappable(word).filter(|_| !word.ends_with(['.', '?', '!', ':'])) {
            let not = out.iter().rev().take(2).any(|w| w.eq_ignore_ascii_case("not") || w.to_lowercase().ends_with("n't"));
            let cue = correcting(&words[i..]);
            // "at 4, no, at 5": the "at" is said again.
            let mut to = i + cue;
            if out.last().is_some_and(|before| words.get(to).is_some_and(|w| w.eq_ignore_ascii_case(before))) {
                to += 1;
            }
            let ended = cue > 0 && words[i..to].iter().any(|w| w.ends_with(['.', '?', '!']));
            if cue > 0 && !not && !ended && words.get(to).is_some_and(|w| swappable(w) == Some(kind)) {
                i = to; // read again from the new one, which may be corrected too
                continue;
            }
        }
        out.push(word.to_string());
    }
    out.join(" ")
}

/// Undoes what pauses and stumbles leave behind: full stops in the middle
/// of a sentence, and small words said twice.
pub fn mend(input: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut carry_on = false;
    for word in input.split(' ') {
        let mut word = word.to_string();
        if carry_on {
            let bare = word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
            if CARRY_ON.contains(&bare.as_str()) {
                word = word.to_lowercase();
            }
            carry_on = false;
        }
        if let Some(prev) = out.last_mut() {
            if STUTTERED.contains(&prev.to_lowercase().as_str())
                && word.trim_end_matches([',', '.', '?', '!']).eq_ignore_ascii_case(prev)
            {
                if word.len() > prev.len() {
                    prev.push_str(&word[prev.len()..]);
                }
                continue;
            }
        }
        if let Some(stem) = word.strip_suffix('.') {
            let terms_of = stem == "of" && out.last().is_some_and(|w| w.eq_ignore_ascii_case("terms"));
            if UNFINISHED.contains(&stem) || terms_of {
                word.pop();
                carry_on = true;
            }
        }
        out.push(word);
    }
    // Nothing came after it: that's how the dictation ended, so leave it.
    if carry_on {
        if let Some(last) = out.last_mut() {
            last.push('.');
        }
    }
    out.join(" ")
}

/// Whisper occasionally loops on short clips ("Send it. Send it. Send it.").
/// Drop a sentence that exactly repeats the one before it.
fn collapse_repeats(input: &str) -> String {
    let mut sentences: Vec<&str> = Vec::new();
    let mut start = 0;
    for (i, c) in input.char_indices() {
        if ends_sentence(input, i, c) {
            sentences.push(input[start..=i].trim());
            start = i + c.len_utf8();
        }
    }
    let tail = input[start..].trim();
    if !tail.is_empty() {
        sentences.push(tail);
    }
    let mut out: Vec<&str> = Vec::new();
    for s in sentences {
        if s.is_empty() {
            continue;
        }
        if out.last().is_some_and(|prev| prev.eq_ignore_ascii_case(s)) {
            continue;
        }
        out.push(s);
    }
    out.join(" ")
}

/// A full stop, question mark or exclamation mark followed by a space or the
/// end: not the dot in "3.30", "v2.0" or "google.com".
fn ends_sentence(input: &str, i: usize, c: char) -> bool {
    matches!(c, '.' | '?' | '!') && input[i + c.len_utf8()..].chars().next().is_none_or(char::is_whitespace)
}

fn strip_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find(['[', '(', '*']) {
        let open = rest[start..].chars().next().unwrap();
        let close = match open {
            '[' => ']',
            '(' => ')',
            _ => '*',
        };
        let after = &rest[start + 1..];
        match after.find(close) {
            Some(end) => {
                let inner = after[..end].trim().to_lowercase();
                // Always drop [TAGS]; only drop (tags)/*tags* that are known sounds,
                // so real dictated parentheses survive.
                if open == '[' || SOUND_TAGS.contains(&inner.as_str()) {
                    out.push_str(&rest[..start]);
                    rest = &after[end + 1..];
                } else {
                    out.push_str(&rest[..start + 1]);
                    rest = after;
                }
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

fn drop_fillers(input: &str) -> String {
    let mut kept: Vec<String> = Vec::new();
    for word in input.split_whitespace() {
        let bare: String = word
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase();
        if FILLERS.contains(&bare.as_str()) {
            // "um." ends a sentence: move the full stop to the previous word.
            let end = word.chars().last().unwrap_or(' ');
            if end == ',' {
                // "should, uh, ship" -> "should ship": the commas were only
                // there because of the pause.
                if let Some(prev) = kept.last_mut() {
                    if prev.ends_with(',') {
                        prev.pop();
                    }
                }
            } else if matches!(end, '.' | '?' | '!') {
                if let Some(prev) = kept.last_mut() {
                    let prev_end = prev.chars().last().unwrap_or(' ');
                    if prev_end == ',' {
                        prev.pop();
                    }
                    if !matches!(prev.chars().last(), Some('.' | '?' | '!')) {
                        prev.push(end);
                    }
                }
            }
            continue;
        }
        kept.push(word.to_string());
    }
    kept.join(" ")
}

fn capitalize_sentences(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut at_start = true;
    for (i, c) in input.char_indices() {
        if at_start && c.is_alphabetic() {
            out.extend(c.to_uppercase());
            at_start = false;
            continue;
        }
        if ends_sentence(input, i, c) {
            at_start = true;
        } else if !c.is_whitespace() && !matches!(c, '"' | '\'' | '(' ) {
            at_start = false;
        }
        out.push(c);
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn removes_fillers_and_fixes_capitals() {
        assert_eq!(clean("Um, so I think we should, uh, ship it."), "So I think we should ship it.");
        assert_eq!(clean("Let's go, um."), "Let's go.");
    }

    #[test]
    fn strips_sound_tags_but_keeps_real_parentheses() {
        assert_eq!(clean("[BLANK_AUDIO] Hello there (music)"), "Hello there");
        assert_eq!(clean("Call me (after lunch) please."), "Call me (after lunch) please.");
    }

    #[test]
    fn collapses_repeated_sentences() {
        assert_eq!(clean("Send it to Sam. Send it to Sam. Send it to Sam."), "Send it to Sam.");
        assert_eq!(clean("Yes. No. Yes."), "Yes. No. Yes.");
    }

    #[test]
    fn keeps_the_corrected_number_or_day() {
        assert_eq!(clean("Send it at 4, no 5."), "Send it at 5.");
        assert_eq!(clean("Meet at 4, no, sorry, at 5pm on Monday, I mean Tuesday."), "Meet at 5pm on Tuesday.");
        assert_eq!(clean("It takes two, no three, no wait, four days."), "It takes four days.");
        for same in ["Is it Monday? No, Tuesday.", "It's not Monday, sorry, Tuesday.", "I have 4, no more.", "Call Sam, sorry, call Priya."] {
            assert_eq!(clean(same), same);
        }
    }

    #[test]
    fn mends_pauses_and_stutters() {
        assert_eq!(clean("Better in terms of. After it is fixed, the. Right one shows."), "Better in terms of after it is fixed, the right one shows.");
        assert_eq!(clean("Part of the. India team"), "Part of the India team");
        assert_eq!(clean("The the problem is it it, doesn't work."), "The problem is it, doesn't work.");
        assert_eq!(clean("I know that that is really, really good. So do I."), "I know that that is really, really good. So do I.");
    }

    #[test]
    fn leaves_dots_inside_numbers_and_addresses() {
        assert_eq!(clean("See you at 3.30pm."), "See you at 3.30pm.");
        assert_eq!(clean("go to google.com and download v2.0 please"), "Go to google.com and download v2.0 please");
    }

    #[test]
    fn treats_silence_hallucinations_as_empty() {
        assert_eq!(clean(" Thank you. "), "");
        assert_eq!(clean("[BLANK_AUDIO]"), "");
    }
}

/// One of your dictionary's corrections: when Utter writes `from`, it writes
/// `to` instead.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Replacement {
    pub from: String,
    pub to: String,
}

/// Applies your corrections: whole words or phrases only, ignoring case
/// (so "jason" fixes "Jason" but not "jasonville"). Works in any script.
pub fn replace(text: &str, replacements: &[Replacement]) -> String {
    let mut out = text.to_string();
    for r in replacements {
        let from = r.from.trim();
        if from.is_empty() {
            continue;
        }
        out = replace_one(&out, from, r.to.trim());
        if r.to.trim().is_empty() {
            // A word taken out: no double space or space before a comma left behind.
            out = out.split_whitespace().collect::<Vec<_>>().join(" ");
            for p in [" ,", " .", " ?", " !"] {
                out = out.replace(p, &p[1..]);
            }
        }
    }
    out
}

fn replace_one(text: &str, from: &str, to: &str) -> String {
    let lower: Vec<char> = text.chars().flat_map(char::to_lowercase).collect();
    let chars: Vec<char> = text.chars().collect();
    let want: Vec<char> = from.chars().flat_map(char::to_lowercase).collect();
    // Lowercasing can change the length of a few letters (İ); then match as is.
    let (hay, original) = if lower.len() == chars.len() { (lower, &chars) } else { (chars.clone(), &chars) };
    let word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric() || is_mark(*c));
    let mut out = String::new();
    let mut i = 0;
    while i < hay.len() {
        let fits = hay[i..].starts_with(&want)
            && !word(if i == 0 { None } else { hay.get(i - 1) })
            && !word(hay.get(i + want.len()));
        if fits && !want.is_empty() {
            out.push_str(to);
            i += want.len();
        } else {
            out.push(original[i]);
            i += 1;
        }
    }
    out
}

/// Vowel signs and other combining marks (Malayalam, Hindi...) are part of
/// a word.
fn is_mark(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036F | 0x0900..=0x0DFF | 0x1CD0..=0x1CFF | 0x200C | 0x200D)
}

#[cfg(test)]
mod replace_tests {
    use super::*;

    fn r(from: &str, to: &str) -> Replacement {
        Replacement { from: from.into(), to: to.into() }
    }

    #[test]
    fn replaces_whole_words_ignoring_case() {
        let rules = [r("kubernetis", "Kubernetes"), r("jason", "Jaison")];
        assert_eq!(replace("Deploy to Kubernetis, then ask Jason.", &rules), "Deploy to Kubernetes, then ask Jaison.");
        assert_eq!(replace("jasonville", &rules), "jasonville");
        assert_eq!(replace("So basically, it works basically.", &[r("basically", "")]), "So, it works.");
    }

    #[test]
    fn a_piece_carries_on_a_sentence() {
        assert_eq!(clean_piece("styles in the West.", "However, due to the channels,"), "styles in the West.");
        assert_eq!(clean_piece("styles in the West.", "That was it."), "Styles in the West.");
        assert_eq!(clean_piece("Sintra is lovely", "we went to"), "Sintra is lovely");
        assert_eq!(clean_piece("um, styles", "the channels,"), "styles");
    }

    #[test]
    fn replaces_phrases_and_other_scripts() {
        assert_eq!(replace("ping me on what's app", &[r("what's app", "WhatsApp")]), "ping me on WhatsApp");
        assert_eq!(replace("ഞാൻ ഉട്ടർ ഉപയോഗിക്കുന്നു", &[r("ഉട്ടർ", "Utter")]), "ഞാൻ Utter ഉപയോഗിക്കുന്നു");
        // Not inside a longer Malayalam word.
        assert_eq!(replace("ഉട്ടറിൽ", &[r("ഉട്ടർ", "Utter")]), "ഉട്ടറിൽ");
    }
}
