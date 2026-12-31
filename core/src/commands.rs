//! Things you can say that are not words to type: "new line", "full stop", "scratch that", and your own spellings.
//! The Android app has the same rules in Java (`Commands.java`); keep the two in step.
//!
//! Only English commands for now. A command word the recogniser already punctuated ("period.") still counts, and
//! the punctuation it put on the word before is replaced, so "hello comma world" gives "hello, world".

/// The text after the commands, and whether it ended with "scratch that" and nothing before it in this dictation,
/// which means: take back the dictation before this one.
#[derive(Debug, PartialEq)]
pub struct Edited {
    pub text: String,
    pub undo_previous: bool,
}

enum Piece {
    Word(String),
    Mark(&'static str),
    Break(&'static str),
}

const PHRASES: &[(&[&str], Cmd)] = &[
    (&["new", "paragraph"], Cmd::Break("\n\n")),
    (&["new", "line"], Cmd::Break("\n")),
    (&["next", "line"], Cmd::Break("\n")),
    (&["full", "stop"], Cmd::Mark(".")),
    (&["question", "mark"], Cmd::Mark("?")),
    (&["exclamation", "mark"], Cmd::Mark("!")),
    (&["exclamation", "point"], Cmd::Mark("!")),
    (&["scratch", "that"], Cmd::Scratch),
    (&["delete", "that"], Cmd::Scratch),
    (&["period"], Cmd::Mark(".")),
    (&["comma"], Cmd::Mark(",")),
    (&["colon"], Cmd::Mark(":")),
    (&["semicolon"], Cmd::Mark(";")),
];

#[derive(Clone, Copy)]
enum Cmd {
    Mark(&'static str),
    Break(&'static str),
    Scratch,
}

fn bare(w: &str) -> String {
    w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

fn ends_sentence(p: &Piece) -> bool {
    match p {
        Piece::Break(_) => true,
        Piece::Mark(m) => matches!(*m, "." | "?" | "!"),
        Piece::Word(w) => w.ends_with(['.', '?', '!']),
    }
}

/// `words`: your own spellings, as (what is heard, what to type), matched whole-word and ignoring case, such as
/// ("yap yap", "yapyap").
pub fn apply(text: &str, words: &[(String, String)]) -> Edited {
    let mut text = text.to_string();
    for (from, to) in words {
        text = replace_words(&text, from, to);
    }
    let toks: Vec<&str> = text.split_whitespace().collect();
    let mut out: Vec<Piece> = Vec::new();
    let mut undo_previous = false;
    let mut i = 0;
    'next: while i < toks.len() {
        for (phrase, cmd) in PHRASES {
            let n = phrase.len();
            if i + n <= toks.len() && (0..n).all(|k| bare(toks[i + k]) == phrase[k]) {
                match *cmd {
                    Cmd::Mark(m) => out.push(Piece::Mark(m)),
                    Cmd::Break(b) => out.push(Piece::Break(b)),
                    Cmd::Scratch => {
                        if out.is_empty() {
                            undo_previous = true;
                        }
                        // Take back the last sentence, the one just finished included.
                        let mut first = true;
                        while let Some(p) = out.last() {
                            if ends_sentence(p) && !first {
                                break;
                            }
                            first = false;
                            out.pop();
                        }
                    }
                }
                i += n;
                continue 'next;
            }
        }
        out.push(Piece::Word(toks[i].to_string()));
        i += 1;
    }
    Edited { text: render(&out), undo_previous }
}

fn render(pieces: &[Piece]) -> String {
    let mut s = String::new();
    let mut cap = false;
    for p in pieces {
        match p {
            Piece::Word(w) => {
                if !s.is_empty() && !s.ends_with('\n') {
                    s.push(' ');
                }
                if cap {
                    let mut c = w.chars();
                    if let Some(f) = c.next() {
                        s.extend(f.to_uppercase());
                        s.push_str(c.as_str());
                    }
                } else {
                    s.push_str(w);
                }
                cap = false;
            }
            Piece::Mark(m) => {
                // The recogniser's own punctuation on the word before gives way to the one you said.
                while s.ends_with(['.', ',', '?', '!', ':', ';']) {
                    s.pop();
                }
                s.push_str(m);
                cap = matches!(*m, "." | "?" | "!");
            }
            Piece::Break(b) => {
                while s.ends_with(' ') {
                    s.pop();
                }
                s.push_str(b);
                cap = true;
            }
        }
    }
    s
}

/// `text` with each whole-word, any-case `from` replaced by `to`.
fn replace_words(text: &str, from: &str, to: &str) -> String {
    let from_l = from.to_lowercase();
    if from_l.trim().is_empty() {
        return text.to_string();
    }
    let lower = text.to_lowercase();
    // Lowercasing can change byte lengths outside ASCII; then only replace exact-case matches.
    let (hay, needle) = if lower.len() == text.len() { (lower, from_l) } else { (text.to_string(), from.to_string()) };
    let mut out = String::new();
    let mut at = 0;
    while let Some(off) = hay[at..].find(&needle) {
        let start = at + off;
        let end = start + needle.len();
        let before_ok = text[..start].chars().last().is_none_or(|c| !c.is_alphanumeric());
        let after_ok = text[end..].chars().next().is_none_or(|c| !c.is_alphanumeric());
        out.push_str(&text[at..start]);
        if before_ok && after_ok {
            out.push_str(to);
        } else {
            out.push_str(&text[start..end]);
        }
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> String {
        apply(s, &[]).text
    }

    #[test]
    fn punctuation() {
        assert_eq!(t("hello comma world period"), "hello, world.");
        assert_eq!(t("Hello, comma. world. Period."), "Hello, world.");
        assert_eq!(t("are you there question mark yes"), "are you there? Yes");
    }

    #[test]
    fn lines() {
        assert_eq!(t("dear sam new line thanks"), "dear sam\nThanks");
        assert_eq!(t("one. New paragraph. two"), "one.\n\nTwo");
    }

    #[test]
    fn scratch() {
        assert_eq!(t("I'll be late. Actually no scratch that"), "I'll be late.");
        let e = apply("scratch that", &[]);
        assert!(e.undo_previous);
        assert_eq!(e.text, "");
        assert!(!apply("hi scratch that", &[]).undo_previous);
    }

    #[test]
    fn own_words() {
        let w = vec![("yap yap".to_string(), "yapyap".to_string()), ("tui os".to_string(), "TUIOS".to_string())];
        assert_eq!(apply("I use Yap Yap in tui os daily", &w).text, "I use yapyap in TUIOS daily");
        assert_eq!(apply("yappy", &w).text, "yappy");
    }

    #[test]
    fn plain_text_is_unchanged() {
        assert_eq!(t("A normal sentence, nothing to do."), "A normal sentence, nothing to do.");
    }
}
