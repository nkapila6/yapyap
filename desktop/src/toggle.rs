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

/// macOS: a hotkey runs yapyap as `~/Applications/yapyap.app` (made by the install script), so the microphone and
/// typing permissions are yapyap's own instead of the window manager's. True when it handed over to the app.
fn relaunch_as_app() -> bool {
    use std::io::IsTerminal;
    if !cfg!(target_os = "macos") || tuios::inside() || std::io::stderr().is_terminal() || std::env::var_os("YAPYAP_NO_APP").is_some()
        || std::env::var_os("HERDR_BIN_PATH").is_some()
    {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else { return false };
    if exe.to_string_lossy().contains(".app/Contents/MacOS/") {
        return false; // already the app
    }
    let Some(home) = std::env::var_os("HOME") else { return false };
    let app = PathBuf::from(home).join("Applications").join("yapyap.app");
    if !app.is_dir() {
        return false;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::Command::new("open")
        .args(["-n", "-g", "-a"])
        .arg(&app)
        .arg("--args")
        .args(&args)
        .status()
        .is_ok_and(|s| s.success())
}

pub fn toggle(cfg: &Config) -> Result<(), String> {
    if relaunch_as_app() {
        return Ok(());
    }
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
    let herdr_target = crate::herdr::target();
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
    // A floating card with the live words (also in tuios, beside the dock cell), where the system has one.
    let mut overlay = if to_term { None } else { crate::overlay::Overlay::open() };
    let mut sounded = false;
    let mut heard_lang = String::new();
    let mut levels = vec![0.0f32; 16];
    let mut shown = Instant::now() - Duration::from_secs(1);
    let mut show = |s: Show| {
        // A sound once the microphone is on and when it stops, so a key with no window still says what it does.
        if !sounded && matches!(s, Show::Loading | Show::Live { .. }) {
            sounded = true;
            output::sound("start");
            // No floating window (Wayland): say so on screen another way, without waiting for it.
            if !tuios::inside() && !to_term && overlay.is_none() {
                std::thread::spawn(|| output::desktop_notify("listening: press the key again to stop"));
            }
        }
        if matches!(s, Show::Finishing) {
            output::sound("stop");
        }
        if let Show::Live { lang, .. } = &s {
            if !lang.is_empty() && heard_lang != *lang {
                heard_lang = lang.to_string();
            }
        }
        if let Some(o) = overlay.as_mut() {
            o.pump();
            if shown.elapsed() >= Duration::from_millis(100) || matches!(s, Show::Finishing) {
                shown = Instant::now();
                let (status, words) = match &s {
                    Show::Download(what, p) => (format!("⇣ fetching {what} (once)  {p}%"), String::new()),
                    Show::Loading => ("● listening   loading the model, keep talking".to_string(), String::new()),
                    Show::Live { secs, lang, done, open, level } => {
                        let name = crate::langs::name(lang).unwrap_or(lang);
                        levels.remove(0);
                        levels.push(crate::theme::spread(*level));
                        let wave = crate::theme::wave(&levels, 1).concat();
                        let head = format!("{wave}  {}:{:02}   {name}", *secs as u32 / 60, *secs as u32 % 60);
                        let words = format!("{done} {open}").trim().to_string();
                        (head, if words.is_empty() { "say something…".into() } else { words })
                    }
                    Show::Finishing => ("● finishing…".to_string(), String::new()),
                };
                o.set(&status, &words);
            }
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
    let result = recorder::record(cfg, &mut next, &mut show);
    drop(show);
    drop(overlay); // gone before the words are typed
    let Some(text) = result? else {
        output::sound("cancel");
        output::sounds_done();
        return Ok(());
    };
    let edited = yapyap_core::commands::apply(&text, &crate::config::own_words(cfg));
    let text = edited.text;
    crate::stats::count(cfg, &text, &heard_lang);
    if to_term {
        eprintln!();
    }
    if text.is_empty() {
        tuios::notify("heard nothing", "warning");
        if !tuios::inside() {
            output::desktop_notify("heard nothing: is the microphone allowed for this app?");
            output::log("heard nothing (if you spoke: the microphone may not be allowed for the app that ran yapyap)");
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
    if let Some(pane) = herdr_target {
        crate::herdr::send_text(&pane, &text)?;
        crate::herdr::notify(&format!("typed {} words", text.split_whitespace().count()));
        return Ok(());
    }
    // A window-manager key: focus never moved, so type right where you were.
    let typed = output::type_or_copy(&text);
    output::sounds_done();
    typed
}
