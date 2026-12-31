//! Speech to text: loads TinyASR and turns 16 kHz audio into words, live.
//!
//! With one language there is one pack and nothing to decide. With several, tinylid hears which of them is spoken
//! (once, at the start of a recording) and the pack that has that language does the rest.

use crate::config::Config;
use crate::langs;
use crate::models;
use tinyasr::{Event, Models, Session, Word};

const VAD: &str = "silero_vad.onnx";
const LID: &str = "tinylid.bin";

/// The files `cfg` needs: the voice detector, tinylid when there is more than one language, and the packs.
pub fn files(cfg: &Config) -> Result<Vec<String>, String> {
    let mut v = vec![VAD.to_string()];
    if cfg.languages.len() > 1 {
        v.push(LID.to_string());
    }
    v.extend(langs::packs_for(&cfg.languages)?.iter().map(|p| format!("{p}.tzf")));
    Ok(v)
}

/// Downloads whatever of [`files`] is missing. `progress` gets a label and a percentage.
pub fn fetch(cfg: &Config, progress: &mut dyn FnMut(&str, u32)) -> Result<(), String> {
    for f in files(cfg)? {
        let label = match f.as_str() {
            VAD => "voice detector",
            LID => "language detector",
            pack => pack.strip_suffix(".tzf").unwrap_or(pack),
        };
        models::ensure(&f, &cfg.models_url, &mut |p| progress(label, p))?;
    }
    Ok(())
}

/// The packs for the chosen languages, loaded, and tinylid when it is needed.
pub struct Loaded {
    langs: Vec<String>,
    packs: Vec<(&'static str, Models)>,
    lid: Option<tinyasr::lid::Model>,
}

/// Loads what [`fetch`] downloaded (fetching anything still missing).
pub fn load(cfg: &Config) -> Result<Loaded, String> {
    fetch(cfg, &mut |_, _| {})?;
    let dir = models::dir();
    let vad = dir.join(VAD);
    let mut packs = Vec::new();
    for p in langs::packs_for(&cfg.languages)? {
        let asr = dir.join(format!("{p}.tzf"));
        let mut m = Models::load_file(&asr, &vad).map_err(|e| format!("{}: {e}", asr.display()))?;
        m.set_threads(cfg.threads());
        packs.push((p, m));
    }
    let lid = if cfg.languages.len() > 1 {
        let read = |p: std::path::PathBuf| std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()));
        let mut l = tinyasr::lid::Model::from_bytes(&read(dir.join(LID))?).map_err(|e| format!("{LID}: {e}"))?;
        l.set_vad(&read(vad)?).map_err(|e| format!("{LID}: {e}"))?;
        Some(l)
    } else {
        None
    };
    Ok(Loaded { langs: cfg.languages.clone(), packs, lid })
}

impl Loaded {
    /// The language when only one was chosen.
    pub fn single(&self) -> Option<&str> {
        match self.langs.as_slice() {
            [one] => Some(one),
            _ => None,
        }
    }

    /// Which chosen language `audio` (mono 16 kHz) is in, and how sure (0..1). None: no speech heard yet.
    pub fn detect(&self, audio: &[f32]) -> Option<(String, f32)> {
        if let Some(one) = self.single() {
            return Some((one.to_string(), 1.0));
        }
        let cands: Vec<&str> = self.langs.iter().map(String::as_str).collect();
        self.lid.as_ref()?.detect(audio, &cands)
    }

    /// A recognition session for `lang`, from the pack that has it.
    pub fn session(&self, lang: &str, cfg: &Config) -> Result<Session<'_>, String> {
        let base = lang.split('-').next().unwrap_or(lang);
        let (_, m) = self
            .packs
            .iter()
            .find(|(p, _)| langs::pack_langs(p).any(|c| c == lang || c == base))
            .ok_or_else(|| format!("no downloaded pack has {lang:?}"))?;
        let opt = tinyasr::Options { beam: cfg.beam.max(1), ..Default::default() };
        let mut s = Session::new(m, lang, opt)?;
        if !cfg.hotwords.is_empty() {
            let h: Vec<&str> = cfg.hotwords.iter().map(String::as_str).collect();
            s.set_context_phrases(&h, 0.0);
        }
        Ok(s)
    }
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

/// Transcribes a WAV file (any rate, any channels). Returns the language and the words.
pub fn transcribe_wav(m: &Loaded, cfg: &Config, path: &str) -> Result<(String, String), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let (mono, rate) = crate::util::read_wav(&bytes).map_err(|e| format!("{path}: {e}"))?;
    let pcm = crate::audio::Resampler::new(rate).push(&mono);
    let (lang, _) = m.detect(&pcm).ok_or_else(|| format!("{path}: no speech heard"))?;
    let mut s = m.session(&lang, cfg)?;
    let mut t = Transcript::default();
    for chunk in pcm.chunks(16_000) {
        t.apply(s.push(chunk));
    }
    t.apply(s.finish());
    Ok((lang, t.final_text()))
}
