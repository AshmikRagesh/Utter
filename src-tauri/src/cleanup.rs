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
    capitalize_sentences(&text)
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
