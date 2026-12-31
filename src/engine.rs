//! Speech to text: loads TinyASR and turns 16 kHz audio into words, live.

use crate::config::Config;
use crate::models;
use tinyasr::{Event, Models, Session, Word};

/// Loads the configured pack, fetching it the first time. `progress` gets download percentages.
pub fn load(cfg: &Config, progress: &mut dyn FnMut(&str, u32)) -> Result<Models, String> {
    let asr_name = format!("{}.tzf", cfg.model);
    let vad = models::ensure("silero_vad.onnx", &cfg.models_url, &mut |p| progress("silero_vad", p))?;
    let asr = models::ensure(&asr_name, &cfg.models_url, &mut |p| progress(&cfg.model, p))?;
    let mut m = Models::load_file(&asr, &vad).map_err(|e| format!("{}: {e}", asr.display()))?;
    m.set_threads(cfg.threads());
    Ok(m)
}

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

pub fn session<'m>(m: &'m Models, cfg: &Config) -> Result<Session<'m>, String> {
    let opt = tinyasr::Options { beam: cfg.beam.max(1), ..Default::default() };
    let mut s = Session::new(m, &cfg.language, opt)?;
    if !cfg.hotwords.is_empty() {
        let h: Vec<&str> = cfg.hotwords.iter().map(String::as_str).collect();
        s.set_context_phrases(&h, 0.0);
    }
    Ok(s)
}

/// Transcribes a WAV file (any rate, any channels).
pub fn transcribe_wav(m: &Models, cfg: &Config, path: &str) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let (mono, rate) = crate::util::read_wav(&bytes).map_err(|e| format!("{path}: {e}"))?;
    let pcm = crate::audio::Resampler::new(rate).push(&mono);
    let mut s = session(m, cfg)?;
    let mut t = Transcript::default();
    for chunk in pcm.chunks(16_000) {
        t.apply(s.push(chunk));
    }
    t.apply(s.finish());
    Ok(t.final_text())
}
