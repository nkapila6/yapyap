//! Where the words go: a tuios pane, the clipboard, a paste into the focused app, or stdout.
//! All through tools the OS already has, so no crate is needed.

use std::io::Write;
use std::process::{Command, Stdio};

/// A tuios pane to type into, if yapyap runs from tuios (a plugin action, a plugin pane or a command key).
pub struct TuiosTarget {
    pub session: Option<String>,
    pub pane: String,
}

pub fn tuios_target() -> Option<TuiosTarget> {
    let get = |k: &str| std::env::var(k).ok().filter(|s| !s.is_empty());
    let pane = get("TUIOS_PLUGIN_PANE").or_else(|| get("TUIOS_ACTIVE_PANE_ID"))?;
    let session = get("TUIOS_PLUGIN_SESSION").or_else(|| get("TUIOS_SESSION"));
    Some(TuiosTarget { session, pane })
}

fn pipe_to(cmd: &str, args: &[&str], text: &str) -> Result<(), String> {
    let mut child = Command::new(cmd)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{cmd}: {e}"))?;
    child.stdin.take().ok_or("no stdin")?.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    let st = child.wait().map_err(|e| e.to_string())?;
    if st.success() { Ok(()) } else { Err(format!("{cmd} failed")) }
}

pub fn copy(text: &str) -> Result<(), String> {
    if cfg!(target_os = "macos") {
        pipe_to("pbcopy", &[], text)
    } else if cfg!(windows) {
        // clip.exe garbles non-ASCII; PowerShell reads stdin as UTF-8 with this setting.
        pipe_to(
            "powershell",
            &["-NoProfile", "-Command", "[Console]::InputEncoding=[Text.Encoding]::UTF8; Set-Clipboard -Value ([Console]::In.ReadToEnd())"],
            text,
        )
    } else if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        pipe_to("wl-copy", &[], text)
    } else {
        pipe_to("xclip", &["-selection", "clipboard"], text).or_else(|_| pipe_to("xsel", &["--clipboard", "--input"], text))
    }
    .map_err(|e| format!("could not copy: {e}"))
}

/// Presses the paste shortcut in the focused app.
pub fn paste() -> Result<(), String> {
    let ok = |c: &mut Command| c.status().map(|s| s.success()).unwrap_or(false);
    let done = if cfg!(target_os = "macos") {
        ok(Command::new("osascript").args(["-e", "tell application \"System Events\" to keystroke \"v\" using command down"]))
    } else if cfg!(windows) {
        ok(Command::new("powershell").args([
            "-NoProfile",
            "-Command",
            "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.SendKeys]::SendWait('^v')",
        ]))
    } else if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        ok(Command::new("wtype").args(["-M", "ctrl", "v", "-m", "ctrl"]))
    } else {
        ok(Command::new("xdotool").args(["key", "--clearmodifiers", "ctrl+v"]))
    };
    if done {
        Ok(())
    } else if cfg!(target_os = "macos") {
        Err("could not paste: allow your terminal (or the app that runs yapyap) in System Settings > Privacy & Security > Accessibility".into())
    } else {
        Err("could not paste: install wtype (Wayland) or xdotool (X11)".into())
    }
}

/// Types the words into the focused app; if that fails, leaves them on the clipboard and says so.
pub fn type_or_copy(text: &str) -> Result<(), String> {
    crate::keys::type_text(text).or_else(|e| match copy(text) {
        Ok(()) => Err(format!("{e} (the words are on the clipboard)")),
        Err(_) => Err(e),
    })
}

fn last_path() -> std::path::PathBuf {
    crate::config::state_dir().join("last.txt")
}

/// Keeps the last words for `yapyap type`.
pub fn save_last(text: &str) {
    let p = last_path();
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, text);
}

/// The last words, if they are from the last two minutes (so an old dictation is never typed by surprise).
pub fn take_last() -> Option<String> {
    let p = last_path();
    let age = std::fs::metadata(&p).ok()?.modified().ok()?.elapsed().ok()?;
    let text = std::fs::read_to_string(&p).ok()?;
    let _ = std::fs::remove_file(&p);
    (age.as_secs() < 120 && !text.is_empty()).then_some(text)
}

/// A short sound: `start` when the microphone is listening, `stop` when it has stopped. macOS only, and never waits.
pub fn sound(kind: &str) {
    if cfg!(target_os = "macos") {
        let file = if kind == "start" { "Tink" } else { "Pop" };
        let _ = Command::new("afplay")
            .arg(format!("/System/Library/Sounds/{file}.aiff"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

/// A desktop notification, for when nothing else would show a message (a window-manager key has no terminal).
pub fn desktop_notify(text: &str) {
    let quiet = |c: &mut Command| {
        let _ = c.stdout(Stdio::null()).stderr(Stdio::null()).status();
    };
    if cfg!(target_os = "macos") {
        let esc = text.replace('\\', "\\\\").replace('"', "\\\"");
        quiet(Command::new("osascript").args(["-e", &format!("display notification \"{esc}\" with title \"yapyap\"")]));
    } else if !cfg!(windows) {
        quiet(Command::new("notify-send").args(["yapyap", text]));
    }
}

/// Appends a line to `yapyap.log` in the state folder, for errors that had no terminal to go to.
pub fn log(text: &str) {
    let p = crate::config::state_dir().join("yapyap.log");
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "{secs} {}", text.replace('\n', " "));
    }
}

/// The app in front now (macOS: its process id), to bring back after a popup window.
pub fn front_app() -> Option<String> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    let out = Command::new("osascript")
        .args(["-e", "tell application \"System Events\" to get unix id of first process whose frontmost is true"])
        .output()
        .ok()?;
    let pid = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (out.status.success() && pid.chars().all(|c| c.is_ascii_digit()) && !pid.is_empty()).then_some(pid)
}

/// Brings the app from [`front_app`] to the front again, with the window and field it had.
pub fn activate(pid: &str) {
    let script = format!("tell application \"System Events\" to set frontmost of first process whose unix id is {pid} to true");
    let _ = Command::new("osascript").args(["-e", &script]).stdout(Stdio::null()).stderr(Stdio::null()).status();
}
