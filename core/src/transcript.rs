//! The words of a dictation so far, from TinyASR's events.

use tinyasr::{Event, Word};

/// The text so far: words that are final, and words that may still change.
#[derive(Default)]
pub struct Transcript {
    pub done: Vec<Word>,
    pub open: Vec<Word>,
}

impl Transcript {
    pub fn apply(&mut self, events: Vec<Event>) -> bool {
        let mut changed = false;
        for e in events {
            match e {
                Event::Commit(w) => {
                    self.done.extend(w);
                    self.open.clear();
                    changed = true;
                }
                Event::Replace(w) => {
                    self.done = w;
                    changed = true;
                }
                Event::Partial { mut open, tail } => {
                    open.extend(tail);
                    self.open = open;
                    changed = true;
                }
                Event::Eou { .. } => {}
            }
        }
        changed
    }

    pub fn final_text(&self) -> String {
        join(&self.done)
    }
}

pub fn join(words: &[Word]) -> String {
    let mut s = String::new();
    for w in words {
        if !s.is_empty() && !w.join {
            s.push(' ');
        }
        s.push_str(&w.text);
    }
    s.trim().to_string()
}
