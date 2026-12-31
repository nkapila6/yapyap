//! Windowless mode: one key starts recording, the same key stops it and puts the words where you were.
//! Used by the tuios plugin action (with the live dock cell) and by window-manager keys.
//!
//! The first run records and holds a lock file it rewrites every second; a second run sees a fresh lock and leaves a
//! stop file, which the first run picks up. Only the standard library is involved, on every OS.

use crate::config::{self, Config};
use crate::output;
use crate::recorder::{self, Next, Show};
use crate::tuios;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

fn run_dir() -> PathBuf {
    config::state_dir().join("run")
}

fn lock_path() -> PathBuf {
    run_dir().join("recording")
}

fn stop_path() -> PathBuf {
    run_dir().join("stop")
}

/// A recording runs if its lock was rewritten in the last few seconds (a crashed one stops counting).
pub fn running() -> bool {
    std::fs::metadata(lock_path())
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < Duration::from_secs(5))
}

/// Ask the running recording to stop. `how` is `finish` or `cancel`; the focused pane goes along for `target = "stop"`.
pub fn request(how: &str) -> Result<(), String> {
    let pane = output::tuios_target().map(|t| format!("{}\n{}", t.session.unwrap_or_default(), t.pane)).unwrap_or_default();
    std::fs::write(stop_path(), format!("{how}\n{pane}")).map_err(|e| e.to_string())
}

pub fn idle_cell() {
    tuios::cell("\x1b[38;2;216;90;48m●\x1b[0m say");
}

pub fn toggle(cfg: &Config) -> Result<(), String> {
    if running() {
        return request("finish");
    }
    std::fs::create_dir_all(run_dir()).map_err(|e| format!("{}: {e}", run_dir().display()))?;
    let _ = std::fs::remove_file(stop_path());
    std::fs::write(lock_path(), std::process::id().to_string()).map_err(|e| e.to_string())?;
    let result = record(cfg);
    let _ = std::fs::remove_file(lock_path());
    let _ = std::fs::remove_file(stop_path());
    idle_cell();
    result
}

fn record(cfg: &Config) -> Result<(), String> {
    let start_target = output::tuios_target();
    let mut stop_target = None;
    let mut beat = Instant::now();
    let mut drawn = Instant::now() - Duration::from_secs(1);
    let mut next = || {
        if beat.elapsed() >= Duration::from_secs(1) {
            beat = Instant::now();
            let _ = std::fs::write(lock_path(), std::process::id().to_string());
        }
        match std::fs::read_to_string(stop_path()) {
            Ok(s) => {
                let mut l = s.lines();
                let how = l.next().unwrap_or("finish").to_string();
                let session = l.next().filter(|x| !x.is_empty()).map(String::from);
                stop_target = l.next().filter(|x| !x.is_empty()).map(|p| (session, p.to_string()));
                if how == "cancel" { Next::Cancel } else { Next::Finish }
            }
            Err(_) => Next::Go,
        }
    };
    use std::io::IsTerminal;
    let to_term = !tuios::inside() && std::io::stderr().is_terminal();
    let mut sounded = false;
    let mut show = |s: Show| {
        // A sound once the microphone is on and when it stops, so a key with no window still says what it does.
        if !sounded && matches!(s, Show::Loading | Show::Live { .. }) {
            sounded = true;
            output::sound("start");
            // A window-manager key has no window: say so on screen too, without waiting for it.
            if !tuios::inside() && !to_term {
                std::thread::spawn(|| output::desktop_notify("listening: press the key again to stop"));
            }
        }
        if matches!(s, Show::Finishing) {
            output::sound("stop");
        }
        // The daemon takes 8 UI updates a second; 3 is plenty for a dock cell.
        if drawn.elapsed() < Duration::from_millis(330) && !matches!(s, Show::Finishing) {
            return;
        }
        drawn = Instant::now();
        let red = "\x1b[38;2;226;75;74m●\x1b[0m";
        let text = match s {
            Show::Download(what, p) => format!("⇣ {what} {p}%"),
            Show::Loading => format!("{red} …"),
            Show::Live { secs, done, open, .. } => {
                let all = format!("{done} {open}");
                let tail: String = all.trim().chars().rev().take(16).collect::<Vec<_>>().into_iter().rev().collect();
                format!("{red} {}:{:02} {tail}", secs as u32 / 60, secs as u32 % 60)
            }
            Show::Finishing => "● finishing".into(),
        };
        tuios::cell(&text);
        if to_term {
            let plain = text.replace(red, "●");
            let w: String = plain.chars().take(70).collect();
            eprint!("\r\x1b[K{w}");
        }
    };
    // Run in a terminal: Enter stops it too (and the words are typed into that terminal).
    if to_term && std::io::stdin().is_terminal() {
        eprintln!("recording: press Enter, or run `yapyap toggle` again, to stop");
        std::thread::spawn(|| {
            let mut line = String::new();
            if std::io::stdin().read_line(&mut line).is_ok() {
                let _ = std::fs::write(stop_path(), "finish\n");
            }
        });
    }
    let Some(text) = recorder::record(cfg, &mut next, &mut show)? else {
        return Ok(());
    };
    if to_term {
        eprintln!();
    }
    if text.is_empty() {
        tuios::notify("heard nothing", "warning");
        if !tuios::inside() {
            output::desktop_notify("heard nothing: is the microphone allowed for this app?");
        }
        return Ok(());
    }
    if let Some(t) = start_target {
        let (session, pane) = match (cfg.target.as_str(), stop_target) {
            ("stop", Some((s, p))) => (s, p),
            _ => (t.session, t.pane),
        };
        tuios::send_text(session.as_deref(), Some(&pane), &text, cfg.submit)?;
        tuios::notify(&format!("typed {} words", text.split_whitespace().count()), "info");
        return Ok(());
    }
    // A window-manager key: focus never moved, so type right where you were.
    output::type_or_copy(&text)
}
