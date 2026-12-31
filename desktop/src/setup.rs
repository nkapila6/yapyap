//! `yapyap setup`: asks for what yapyap needs, once, so the first hotkey press just works.
//!
//! - macOS: the microphone and Accessibility (to type), asked as yapyap.app, the app that hotkeys run.
//! - Windows: the microphone privacy switch for desktop apps. Typing needs nothing.
//! - Linux: the microphone, and wtype (Wayland) or xdotool (X11) to type.
//!
//! Apple and Microsoft allow no program to grant these itself: setup shows the system's own prompt or opens the right
//! settings page, then waits until you allow it.

use crate::config::{Config, state_dir};
use crate::{audio, keys};
use std::time::{Duration, Instant};

/// Where the app writes what it found, for the `yapyap setup` that started it (the app has no terminal).
fn report_path() -> std::path::PathBuf {
    state_dir().join("setup.txt")
}

pub fn run(cfg: &Config, in_app: bool) -> Result<(), String> {
    if !in_app && let Some(app) = mac_app() {
        // Run the checks as yapyap.app, so the permissions are given to it, and show its progress as it goes.
        let _ = std::fs::remove_file(report_path());
        println!("asking as {} — answer the macOS prompts…", app.display());
        let mut child = std::process::Command::new("open")
            .args(["-W", "-n", "-a"])
            .arg(&app)
            .args(["--args", "setup", "--in-app"])
            .spawn()
            .map_err(|e| format!("could not run {}: {e}", app.display()))?;
        let mut shown = 0;
        let mut show = || {
            let report = std::fs::read_to_string(report_path()).unwrap_or_default();
            if report.len() > shown {
                print!("{}", &report[shown..]);
                use std::io::Write;
                let _ = std::io::stdout().flush();
                shown = report.len();
            }
            report
        };
        let ok = loop {
            if let Ok(Some(s)) = child.try_wait() {
                break s.success();
            }
            show();
            std::thread::sleep(Duration::from_millis(300));
        };
        let report = show();
        if !ok || report.is_empty() {
            return Err(format!("could not run {}", app.display()));
        }
        return if report.contains("✗") { Err("not everything is allowed yet; run `yapyap setup` again".into()) } else { Ok(()) };
    }
    note(in_app, &microphone(cfg, in_app));
    note(in_app, &typing(in_app));
    if in_app {
        crate::output::desktop_notify("yapyap setup is done");
    }
    Ok(())
}

/// yapyap.app on macOS, when it exists and this is not already it.
fn mac_app() -> Option<std::path::PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    if exe.to_string_lossy().contains(".app/Contents/MacOS/") {
        return None;
    }
    let app = std::path::PathBuf::from(std::env::var_os("HOME")?).join("Applications/yapyap.app");
    app.is_dir().then_some(app)
}

/// Opens the microphone for a moment (which makes macOS ask) and checks that it hears something.
fn microphone(cfg: &Config, in_app: bool) -> String {
    let mic = match audio::open(&cfg.device) {
        Ok(m) => m,
        Err(e) => return format!("✗ microphone: {e}"),
    };
    note(in_app, "… microphone: allow it if the system asks, then say something");
    let (mut peak, mut got, t0) = (0f32, 0usize, Instant::now());
    // Long enough for the macOS prompt to be answered: until sound arrives, at most 60 s.
    while t0.elapsed() < Duration::from_secs(60) {
        if let Ok(block) = mic.rx.recv_timeout(Duration::from_millis(200)) {
            got += block.len();
            peak = peak.max(block.iter().fold(0f32, |m, x| m.max(x.abs())));
        }
        if peak > 0.0 && got as u32 >= mic.rate {
            break;
        }
    }
    if peak > 0.0 {
        return "✓ microphone".into();
    }
    // Silence and nothing else: the system blocks it without an error.
    open_settings("microphone");
    let how = if cfg!(target_os = "macos") {
        "allow yapyap in System Settings > Privacy & Security > Microphone (opened for you)"
    } else if cfg!(windows) {
        "turn on \"Let desktop apps access your microphone\" in Settings > Privacy & security > Microphone (opened for you)"
    } else {
        "check that the microphone is not muted (pavucontrol, or your desktop's sound settings)"
    };
    format!("✗ microphone: only silence came in; {how}")
}

/// Typing into other apps: asks macOS for Accessibility and waits until it is allowed.
fn typing(in_app: bool) -> String {
    if keys::ready(false).is_ok() {
        return "✓ typing into other apps".into();
    }
    if cfg!(target_os = "macos") {
        let _ = keys::ready(true); // macOS's own prompt, with a button to the right settings page
        open_settings("accessibility");
        note(in_app, "… typing: switch on yapyap in the Accessibility page that just opened (waiting up to 3 minutes)");
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(180) {
            std::thread::sleep(Duration::from_millis(500));
            if allowed_now() {
                return "✓ typing into other apps".into();
            }
        }
        return "✗ typing: switch on yapyap in System Settings > Privacy & Security > Accessibility \
                (if it is already on, remove it with − and add ~/Applications/yapyap.app again)"
            .into();
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let tool = keys::tool();
        return format!("✗ typing: install {tool} (for example `sudo apt install {tool}` or `sudo dnf install {tool}`); \
                        until then the words go to the clipboard");
    }
    #[allow(unreachable_code)]
    "✗ typing".into()
}

/// The system settings page for a permission.
fn open_settings(what: &str) {
    let target = match (what, cfg!(target_os = "macos"), cfg!(windows)) {
        ("microphone", true, _) => "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone",
        ("accessibility", true, _) => "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility",
        ("microphone", _, true) => "ms-settings:privacy-microphone",
        _ => return,
    };
    let _ = if cfg!(windows) {
        std::process::Command::new("cmd").args(["/c", "start", "", target]).status()
    } else {
        std::process::Command::new("open").arg(target).status()
    };
}

/// A line for whoever watches: the terminal, or (in the app) the report the terminal's `yapyap setup` shows.
fn note(in_app: bool, s: &str) {
    if in_app {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(report_path()) {
            let _ = writeln!(f, "{s}");
        }
    } else {
        println!("{s}");
    }
}

/// Whether typing is allowed, asked of a new process: macOS can keep telling a running one "no" after you allow it.
fn allowed_now() -> bool {
    if keys::ready(false).is_ok() {
        return true;
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| std::process::Command::new(exe).arg("can-type").status().ok())
        .is_some_and(|s| s.success())
}
