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
/// Speech heard before the language is decided; then the answer is taken however sure it is.
const DECIDE_BY: usize = 5 * RATE;
/// Sure enough to decide early.
const SURE: f32 = 0.8;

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

    // Until the language is known the audio waits in `pending`; then it all goes to the session.
    let mut lang = m.single().map(str::to_string).unwrap_or_default();
    let mut s = if lang.is_empty() { None } else { Some(m.session(&lang, cfg)?) };
    let mut t = Transcript::default();
    if let Some(s) = s.as_mut() {
        t.apply(s.push(&pending));
        pending = Vec::new();
    }
    let mut tried_at = 0usize;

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
            let pcm = rs.push(block);
            match s.as_mut() {
                Some(s) => {
                    t.apply(s.push(&pcm));
                }
                None => pending.extend(pcm),
            }
        }
        if got.is_empty() {
            level *= 0.8;
        }

        // Several languages: ask tinylid every half second of new audio, once there is a second of it.
        let ending = stop == Next::Finish;
        if s.is_none() && (ending || (pending.len() >= RATE && pending.len() - tried_at >= RATE / 2)) {
            tried_at = pending.len();
            if let Some((l, p)) = m.detect(&pending)
                && (p >= SURE || pending.len() >= DECIDE_BY || ending)
            {
                let mut new = m.session(&l, cfg)?;
                t.apply(new.push(&pending));
                pending = Vec::new();
                s = Some(new);
                lang = l;
            }
        }

        let (done, open) = (engine::join(&t.done), engine::join(&t.open));
        show(Show::Live { secs: started.elapsed().as_secs_f32(), level, lang: &lang, done: &done, open: &open });
    }
    if stop == Next::Cancel {
        return Ok(None);
    }
    show(Show::Finishing);
    // Whatever the device still holds, then the last words.
    drop(mic);
    let Some(mut s) = s else {
        return Ok(Some(String::new())); // no speech heard
    };
    t.apply(s.finish());
    Ok(Some(t.final_text()))
}
