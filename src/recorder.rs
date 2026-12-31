//! One recording, from the first sample to the final text. Every front end (terminal popup, headless toggle, GUI)
//! drives this and only decides how to show progress and when to stop.

use crate::audio::{self, Resampler};
use crate::config::Config;
use crate::engine::{self, Transcript};
use crate::models;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

pub enum Show<'a> {
    /// Fetching a model file the first time: its name and percent.
    Download(&'a str, u32),
    /// The microphone is on and the model is still loading.
    Loading,
    /// Listening: seconds so far, loudness 0..1, words that are final, words that may change.
    Live { secs: f32, level: f32, done: &'a str, open: &'a str },
    /// Stopped; working out the last words.
    Finishing,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Go,
    Finish,
    Cancel,
}

/// Records until `next` says to stop. `Ok(None)` when cancelled.
pub fn record(cfg: &Config, next: &mut dyn FnMut() -> Next, show: &mut dyn FnMut(Show)) -> Result<Option<String>, String> {
    // Fetch first (it can take a while once), so no audio waits behind a download.
    models::ensure("silero_vad.onnx", &cfg.models_url, &mut |p| show(Show::Download("voice detector", p)))?;
    let pack = format!("{}.tzf", cfg.model);
    models::ensure(&pack, &cfg.models_url, &mut |p| show(Show::Download(&cfg.model, p)))?;

    // The microphone starts before the model loads, so the first words are not lost.
    let mic = audio::open(&cfg.device)?;
    let mut rs = Resampler::new(mic.rate);
    let started = Instant::now();
    let mut pending: Vec<f32> = Vec::new();

    let load_cfg = cfg.clone();
    let loader = std::thread::spawn(move || engine::load(&load_cfg, &mut |_, _| {}));
    while !loader.is_finished() {
        match next() {
            Next::Cancel => return Ok(None),
            Next::Finish | Next::Go => {}
        }
        match mic.rx.recv_timeout(Duration::from_millis(40)) {
            Ok(block) => pending.extend(rs.push(&block)),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err("the microphone stopped".into()),
        }
        show(Show::Loading);
    }
    let m = loader.join().map_err(|_| "loading the model failed")??;
    let mut s = engine::session(&m, cfg)?;
    let mut t = Transcript::default();
    t.apply(s.push(&pending));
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
            let pcm = rs.push(block);
            t.apply(s.push(&pcm));
        }
        if got.is_empty() {
            level *= 0.8;
        }
        let (done, open) = (engine::join(&t.done), engine::join(&t.open));
        show(Show::Live { secs: started.elapsed().as_secs_f32(), level, done: &done, open: &open });
    }
    if stop == Next::Cancel {
        return Ok(None);
    }
    show(Show::Finishing);
    // Whatever the device still holds, then the last words.
    drop(mic);
    t.apply(s.finish());
    Ok(Some(t.final_text()))
}
