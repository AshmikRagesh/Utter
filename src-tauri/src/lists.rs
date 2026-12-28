//! Spoken lists, found by rule: "1. … 2. …", "number one … number two …",
//! "point one …", "bullet point …", "first, … second, …". Smart formatting's
//! model is small and has under a second, so whether you get a list can't be
//! left to it: the rules decide the lines, the model only tidies the words.

/// How an item was announced.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// "number one", "point 2", "step three"
    Named,
    /// "one," or "1."
    Bare,
    /// "first", "secondly", "finally"
    Ordinal,
    /// "bullet point", "next point"
    Bullet,
}

struct Marker {
    kind: Kind,
    /// 1 for the first; 0 where it isn't said (bullets, "finally").
    number: usize,
    /// Words it takes up: `from..to`.
    from: usize,
    to: usize,
    /// Punctuation after it ("1.", "First,").
    marked: bool,
    /// It starts a sentence.
    starts: bool,
}

#[derive(Debug, PartialEq, Clone)]
pub struct List {
    pub intro: String,
    pub items: Vec<String>,
    /// What was said after the last item.
    pub after: String,
    pub numbered: bool,
}

const CARDINALS: [&str; 12] =
    ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
const ORDINALS: [&str; 10] =
    ["first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth"];
const NAMES: [&str; 6] = ["number", "point", "pointer", "bullet", "step", "item"];
/// Before a marker, these make it part of the sentence ("in step one", "a bullet point").
const PART_OF_SENTENCE: [&str; 21] = [
    "a", "an", "the", "this", "that", "each", "every", "in", "at", "to", "of", "from", "on", "for", "with", "my",
    "your", "is", "by", "as", "per",
];
/// An ordinal's item longer than this is a paragraph, not a list item.
const ORDINAL_ITEM_WORDS: usize = 40;
/// While you talk, a list is taken to be still going this many words after
/// its last marker.
const STILL_GOING_WORDS: usize = 80;

fn bare(word: &str) -> String {
    word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

fn ends_with(word: &str, marks: &[char]) -> bool {
    word.ends_with(marks)
}

fn cardinal(word: &str) -> Option<usize> {
    let word = bare(word);
    let n = CARDINALS.iter().position(|c| *c == word).map(|i| i + 1).or_else(|| word.parse().ok())?;
    (1..=30).contains(&n).then_some(n)
}

fn ordinal(word: &str) -> Option<usize> {
    let word = bare(word);
    if matches!(word.as_str(), "finally" | "lastly") {
        return Some(0);
    }
    ORDINALS.iter().position(|o| *o == word || word.strip_suffix("ly") == Some(o)).map(|i| i + 1)
}

fn markers(words: &[&str]) -> Vec<Marker> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < words.len() {
        // "and third, …": the "and" belongs to the marker.
        let joined = i > 0 && matches!(bare(words[i - 1]).as_str(), "and" | "then");
        let from = if joined { i - 1 } else { i };
        let before = from.checked_sub(1).map(|b| words[b]);
        let starts = before.is_none_or(|w| ends_with(w, &['.', '?', '!', ':']));
        let clause = starts || before.is_some_and(|w| ends_with(w, &[',', ';']));
        let free = starts || clause || !PART_OF_SENTENCE.contains(&bare(before.unwrap_or("")).as_str());
        let word = bare(words[i]);
        let marker = |kind, number, to: usize| Marker {
            kind,
            number,
            from,
            to,
            marked: ends_with(words[to - 1], &['.', ',', ':', ';', ')', '-']),
            starts,
        };
        let next = words.get(i + 1).map(|w| bare(w)).unwrap_or_default();
        let glued = !ends_with(words[i], &['.', ',', ':', ';', '?', '!']);
        let found = if free && glued && word == "bullet" && matches!(next.as_str(), "point" | "points") {
            // "bullet point one" or just "bullet point".
            match words.get(i + 2).and_then(|w| cardinal(w)).filter(|_| !ends_with(words[i + 1], &['.', ','])) {
                Some(n) => Some(marker(Kind::Named, n, i + 3)),
                None if next == "point" => Some(marker(Kind::Bullet, 0, i + 2)),
                None => None,
            }
        } else if free && glued && NAMES.contains(&word.as_str()) && words.get(i + 1).is_some_and(|w| cardinal(w).is_some()) {
            Some(marker(Kind::Named, cardinal(words[i + 1]).unwrap_or(0), i + 2))
        } else if clause && glued && matches!(word.as_str(), "next" | "new") && matches!(next.as_str(), "point" | "bullet" | "pointer") {
            let long = next == "bullet" && words.get(i + 2).is_some_and(|w| bare(w) == "point");
            Some(marker(Kind::Bullet, 0, if long { i + 3 } else { i + 2 }))
        } else if let Some(n) = cardinal(words[i]) {
            let m = marker(Kind::Bare, n, i + 1);
            // "one coffee, two teas" counts things; "1. … 2. …" counts points.
            (m.marked || m.starts).then_some(m)
        } else if clause {
            ordinal(words[i]).map(|n| {
                let of_all = next == "of" && words.get(i + 2).is_some_and(|w| bare(w) == "all");
                marker(Kind::Ordinal, n, if of_all { i + 3 } else { i + 1 })
            })
        } else {
            None
        };
        match found {
            Some(m) => {
                i = m.to;
                out.push(m);
            }
            None => i += 1,
        }
    }
    out
}

/// The longest run 1, 2, 3… (or of bullets) of one kind.
fn run(all: &[Marker], kind: Kind) -> Vec<&Marker> {
    let mut best: Vec<&Marker> = Vec::new();
    let mut now: Vec<&Marker> = Vec::new();
    for m in all.iter().filter(|m| m.kind == kind) {
        let fits = match kind {
            Kind::Bullet => true,
            _ if m.number == 0 => now.len() >= 2,
            _ => m.number == now.len() + 1,
        };
        if fits {
            now.push(m);
        } else if m.number == 1 {
            if now.len() > best.len() {
                best = std::mem::take(&mut now);
            }
            now = vec![m];
        }
    }
    if now.len() > best.len() { now } else { best }
}

fn sentences(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    for (i, c) in text.char_indices() {
        let end = i + c.len_utf8();
        if matches!(c, '.' | '?' | '!') && text[end..].chars().next().is_none_or(char::is_whitespace) {
            out.push(text[start..end].trim());
            start = end;
        }
    }
    if !text[start..].trim().is_empty() {
        out.push(text[start..].trim());
    }
    out
}

fn item(text: &str) -> String {
    let text = text.trim().trim_start_matches([',', '.', ':', ';', '-', ' ']).trim_end_matches([',', ';', ':', ' ']);
    // One sentence is a line of a list, which takes no full stop.
    let text = if sentences(text).len() <= 1 { text.trim_end_matches('.') } else { text };
    capital(text)
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// The list spoken in `text`, if there is one.
pub fn find(text: &str) -> Option<List> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let all = markers(&words);
    [Kind::Named, Kind::Bullet, Kind::Bare, Kind::Ordinal].into_iter().find_map(|kind| {
        let run = run(&all, kind);
        let marked = run.iter().filter(|m| m.marked).count();
        let enough = match kind {
            Kind::Named | Kind::Bullet => run.len() >= 2,
            Kind::Bare => run.len() >= 2 && marked == run.len() || run.len() >= 3 && marked >= 1,
            Kind::Ordinal => run.len() >= 2 && marked >= 1,
        };
        if !enough {
            return None;
        }
        let mut items: Vec<String> = Vec::new();
        let mut after = String::new();
        for (i, m) in run.iter().enumerate() {
            let end = run.get(i + 1).map_or(words.len(), |next| next.from);
            let said = words[m.to..end].join(" ");
            if i + 1 < run.len() {
                items.push(item(&said));
                continue;
            }
            // Nobody says where the last item ends: it's as many sentences
            // as the longest of the others, and the rest comes after the list.
            let most = items.iter().map(|i| sentences(i).len()).max().unwrap_or(1).max(1);
            let all = sentences(&said);
            let split = most.min(all.len());
            items.push(item(&all[..split].join(" ")));
            after = all[split..].join(" ");
        }
        if items.iter().any(|i| !i.chars().any(char::is_alphanumeric)) {
            return None; // "1, 2, 3, go": counting
        }
        // "First, … Second, …" also opens the parts of a longer talk, which
        // read better as paragraphs.
        let talk = items.iter().any(|i| i.split_whitespace().count() > ORDINAL_ITEM_WORDS || sentences(i).len() > 1);
        if kind == Kind::Ordinal && (talk || run.len() == 2 && !after.is_empty()) {
            return None;
        }
        let mut intro = words[..run[0].from].join(" ");
        if !intro.is_empty() && !ends_with(&intro, &['?', '!', ':']) {
            intro.truncate(intro.trim_end_matches(['.', ',', ';', '-', ' ']).len());
            intro.push(':');
        }
        Some(List { intro, items, after, numbered: matches!(kind, Kind::Named | Kind::Bare) })
    })
}

/// A list has been started in `text` and may not be finished.
pub fn going(text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().collect();
    let all = markers(&words);
    let begun = all.iter().any(|m| m.kind == Kind::Bullet || m.number == 1 && (m.kind == Kind::Named || m.marked));
    begun && all.last().is_some_and(|m| words.len() - m.to < STILL_GOING_WORDS)
}

/// Is there a list, one item a line, in `text`?
pub fn is_line_item(line: &str) -> bool {
    line.starts_with("- ") || line.split_once(". ").is_some_and(|(n, _)| n.parse::<u32>().is_ok())
}

impl List {
    pub fn render(&self) -> String {
        let mut out = self.intro.clone();
        for (i, item) in self.items.iter().enumerate() {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&if self.numbered { format!("{}. {item}", i + 1) } else { format!("- {item}") });
        }
        if !self.after.is_empty() {
            out.push_str("\n\n");
            out.push_str(&self.after);
        }
        out
    }

    /// This list with the model's wording of the items, if it kept them all;
    /// otherwise as spoken.
    pub fn worded(&self, rewritten: &str) -> String {
        let lines: Vec<&str> = rewritten.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        let at: Vec<usize> = (0..lines.len()).filter(|&i| is_line_item(lines[i])).collect();
        let together = at.windows(2).all(|w| w[1] == w[0] + 1);
        if at.len() != self.items.len() || !together {
            return self.render();
        }
        let strip = |l: &str| l.strip_prefix("- ").or_else(|| l.split_once(". ").map(|(_, rest)| rest)).unwrap_or(l).to_string();
        List {
            intro: lines[..at[0]].join(" "),
            items: at.iter().map(|&i| item(&strip(lines[i]))).collect(),
            after: lines[at[at.len() - 1] + 1..].join("\n\n"),
            numbered: self.numbered,
        }
        .render()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> String {
        find(text).map_or_else(|| "no list".into(), |l| l.render())
    }

    #[test]
    fn numbers_said_out_loud() {
        let want = "Here are the issues I found:\n1. The button is broken\n2. The text is too small\n3. The colors are wrong";
        assert_eq!(lines("Here are the issues I found 1. The button is broken. 2. The text is too small. 3. The colors are wrong."), want);
        assert_eq!(lines("Here are the issues I found. One, the button is broken. Two, the text is too small. And three, the colors are wrong."), want);
        assert_eq!(
            lines("Number 1 The login page is slow number 2 the search does not work number 3 the images are blurry."),
            "1. The login page is slow\n2. The search does not work\n3. The images are blurry"
        );
        assert_eq!(
            lines("Write this in pointers. Point 1. Fix the header. Point 2. Change the footer."),
            "Write this in pointers:\n1. Fix the header\n2. Change the footer"
        );
    }

    #[test]
    fn bullets_and_ordinals() {
        assert_eq!(
            lines("We need the following: bullet point, new logo, bullet point, better copy, next point, faster website."),
            "We need the following:\n- New logo\n- Better copy\n- Faster website"
        );
        assert_eq!(
            lines("First, we should talk to the users. Second, we should make a prototype. Finally, we should test it."),
            "- We should talk to the users\n- We should make a prototype\n- We should test it"
        );
    }

    #[test]
    fn what_comes_after_the_last_item() {
        assert_eq!(
            lines("One, call Sam. Two, book the room. Let me know when it's done."),
            "1. Call Sam\n2. Book the room\n\nLet me know when it's done."
        );
    }

    #[test]
    fn numbers_that_are_not_a_list() {
        for text in [
            "I need one coffee, two sandwiches and three bottles of water for the meeting.",
            "I'll just speak right now right. 1, 2, 3 all these pointers and I.",
            "It moved from one, sorry, two to three.",
            "The first one is Helix, the second is TCS and the third is search.",
            "Add a bullet point here and a bullet point there.",
            "In step one we plan and in step two we build.",
            "It was 1.2 before, now it's 2.4.",
            "Give me a second. First impressions matter.",
            "First, let's see what's free. Maybe that's a pointer for the video. Second, the island should stand out. It's the main thing.",
            "At this point one thing is clear. Second, it works.",
        ] {
            assert_eq!(lines(text), "no list", "{text}");
        }
    }

    #[test]
    fn knows_a_list_is_still_going() {
        assert!(going("We need three things. Number 1 the logo. Number 2 the"));
        assert!(!going("We need one thing and that is a logo."));
        assert!(!going(&format!("1. Logo. 2. Copy. {}", "and so on ".repeat(40))));
    }

    #[test]
    fn takes_the_models_wording_only_if_it_kept_every_item() {
        let list = find("1. Um call Sam at 4, no 5. 2. Book the room.").unwrap();
        assert_eq!(list.worded("- Call Sam at 5\n- Book the room"), "1. Call Sam at 5\n2. Book the room");
        assert_eq!(list.worded("Call Sam at 5 and book the room."), "1. Um call Sam at 4, no 5\n2. Book the room");
    }
}
