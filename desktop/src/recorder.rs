//! One recording, from the first sample to the final text. Every front end (terminal popup, headless toggle)
//! drives this and only decides how to show progress and when to stop.

use crate::audio::{self, Resampler};
use crate::config::Config;
use crate::engine::{self, Transcript};
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

pub enum Show<'a> {
    /// Fetching a model file the first time: its name and percent.
    Download(&'a str, u32),
    /// The microphone is on and the model is still loading.
    Loading,
    /// Listening: seconds so far, loudness 0..1, the language ("" while it is still being heard), words that are
    /// final, words that may change.
    Live { secs: f32, level: f32, lang: &'a str, done: &'a str, open: &'a str },
    /// Stopped; working out the last words.
    Finishing,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Go,
    Finish,
    Cancel,
}

const RATE: usize = 16_000;
/// Audio heard before the language is decided; then the answer is taken however sure it is.
const DECIDE_BY: usize = 5 * RATE;
/// Sure enough to decide at once.
const SURE: f32 = 0.8;
/// Or: the same answer this many times in a row (every half second), each at least `LIKELY`.
const STREAK: u32 = 3;
const LIKELY: f32 = 0.5;

/// Words from audio as it arrives. With several languages it starts in the first one, so words show at once, and
/// keeps the audio until tinylid has heard which language it is; if that is another one, it starts over in it.
pub struct Live<'m> {
    m: &'m engine::Loaded,
    cfg: &'m Config,
    s: tinyasr::Session<'m>,
    pub lang: String,
    decided: bool,
    heard: Vec<f32>,
    tried_at: usize,
    streak: (String, u32),
    pub t: Transcript,
}

impl<'m> Live<'m> {
    pub fn new(m: &'m engine::Loaded, cfg: &'m Config) -> Result<Self, String> {
        let lang = m.single().map_or_else(|| cfg.languages[0].clone(), str::to_string);
        let s = m.session(&lang, cfg)?;
        Ok(Live { m, cfg, s, decided: m.single().is_some(), lang, heard: Vec::new(), tried_at: 0, streak: (String::new(), 0), t: Transcript::default() })
    }

    /// Takes 16 kHz audio. `ending`: no more will come, so decide the language now.
    pub fn push(&mut self, pcm: &[f32], ending: bool) -> Result<(), String> {
        self.t.apply(self.s.push(pcm));
        if self.decided {
            return Ok(());
        }
        self.heard.extend_from_slice(pcm);
        let n = self.heard.len();
        // Ask tinylid every half second of new audio, once there is a second of it.
        if !(ending || (n >= RATE && n - self.tried_at >= RATE / 2)) {
            return Ok(());
        }
        self.tried_at = n;
        let Some((l, p)) = self.m.detect(&self.heard) else {
            return Ok(());
        };
        if p >= LIKELY && self.streak.0 == l {
            self.streak.1 += 1;
        } else {
            self.streak = (l.clone(), u32::from(p >= LIKELY));
        }
        if !(p >= SURE || self.streak.1 >= STREAK || n >= DECIDE_BY || ending) {
            return Ok(());
        }
        self.decided = true;
        if l != self.lang {
            let mut s = self.m.session(&l, self.cfg)?;
            let mut t = Transcript::default();
            t.apply(s.push(&self.heard));
            self.s = s;
            self.t = t;
            self.lang = l;
        }
        self.heard = Vec::new();
        Ok(())
    }

    pub fn finish(mut self) -> String {
        self.t.apply(self.s.finish());
        self.t.final_text()
    }
}

/// Records until `next` says to stop. `Ok(None)` when cancelled.
pub fn record(cfg: &Config, next: &mut dyn FnMut() -> Next, show: &mut dyn FnMut(Show)) -> Result<Option<String>, String> {
    // Fetch first (it can take a while once), so no audio waits behind a download.
    engine::fetch(cfg, &mut |what, p| show(Show::Download(what, p)))?;

    // The microphone starts before the model loads, so the first words are not lost.
    let mic = audio::open(&cfg.device)?;
    let mut rs = Resampler::new(mic.rate);
    let started = Instant::now();
    let mut pending: Vec<f32> = Vec::new();

    let load_cfg = cfg.clone();
    let loader = std::thread::spawn(move || engine::load(&load_cfg));
    while !loader.is_finished() {
        if next() == Next::Cancel {
            return Ok(None);
        }
        match mic.rx.recv_timeout(Duration::from_millis(40)) {
            Ok(block) => pending.extend(rs.push(&block)),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err("the microphone stopped".into()),
        }
        show(Show::Loading);
    }
    let m = loader.join().map_err(|_| "loading the model failed")??;

    let mut live = Live::new(&m, cfg)?;
    live.push(&pending, false)?;
    drop(pending);

    let max = Duration::from_secs(cfg.max_seconds.max(1) as u64);
    let mut level = 0.0f32;
    let mut stop = Next::Go;
    while stop == Next::Go {
        stop = next();
        if started.elapsed() >= max {
            stop = Next::Finish;
        }
        let mut got = Vec::new();
        match mic.rx.recv_timeout(Duration::from_millis(40)) {
            Ok(block) => got.push(block),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err("the microphone stopped".into()),
        }
        got.extend(mic.rx.try_iter());
        for block in &got {
            level = level * 0.6 + audio::level(block) * 0.4;
            live.push(&rs.push(block), false)?;
        }
        if got.is_empty() {
            level *= 0.8;
        }

        let (done, open) = (engine::join(&live.t.done), engine::join(&live.t.open));
        show(Show::Live { secs: started.elapsed().as_secs_f32(), level, lang: &live.lang, done: &done, open: &open });
    }
    if stop == Next::Cancel {
        return Ok(None);
    }
    show(Show::Finishing);
    // Whatever the device still holds, then the last words.
    drop(mic);
    live.push(&[], true)?;
    Ok(Some(live.finish()))
}
