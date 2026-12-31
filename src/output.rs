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

/// Puts the words where they belong. In tuios: typed into the target pane. Elsewhere: copied, and pasted if asked.
pub fn deliver(text: &str, submit: bool, also_paste: bool) -> Result<String, String> {
    if let Some(t) = tuios_target() {
        crate::tuios::send_text(t.session.as_deref(), Some(&t.pane), text, submit)?;
        return Ok("typed into the pane".into());
    }
    copy(text)?;
    if also_paste {
        paste()?;
        return Ok("pasted".into());
    }
    Ok("copied".into())
}
