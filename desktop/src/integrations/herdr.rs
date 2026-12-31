//! Talking to herdr through its command line (`$HERDR_BIN_PATH`), for the herdr plugin in `herdr/`.
//!
//! herdr runs plugin commands with the pane they were started from in `HERDR_PANE_ID`. A popup pane gets no pane of
//! its own, so the plugin's `popup` action saves the pane in the plugin's state folder before it opens the popup.

use std::path::PathBuf;
use std::process::{Command, Stdio};

/// The herdr that owns this session, when yapyap runs under it.
fn bin() -> Option<String> {
    std::env::var("HERDR_BIN_PATH").ok().filter(|s| !s.is_empty())
}

fn run(args: &[&str]) -> Result<(), String> {
    let bin = bin().ok_or("not running under herdr")?;
    let out = Command::new(&bin).args(args).stdin(Stdio::null()).output().map_err(|e| format!("{bin}: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("herdr {}: {}", args[..2.min(args.len())].join(" "), String::from_utf8_lossy(&out.stderr).trim()))
    }
}

fn saved_target() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HERDR_PLUGIN_STATE_DIR")?).join("target-pane"))
}

/// The pane the words go to: the one the action ran in, or the one saved before a popup opened.
pub fn target() -> Option<String> {
    bin()?;
    if let Some(p) = std::env::var("HERDR_PANE_ID").ok().filter(|s| !s.is_empty()) {
        return Some(p);
    }
    let p = std::fs::read_to_string(saved_target()?).ok()?;
    Some(p.trim().to_string()).filter(|s| !s.is_empty())
}

/// Puts `text` in the pane's input, without pressing Enter, so you can read it first.
pub fn send_text(pane: &str, text: &str) -> Result<(), String> {
    run(&["pane", "send-text", pane, text])
}

/// A herdr toast (shown when `[ui.toast] delivery` is on in herdr's config).
pub fn notify(body: &str) {
    let _ = run(&["notification", "show", "yapyap", "--body", body]);
}

/// The plugin's `popup` action: remember this pane, then open the plugin's popup pane, which runs `yapyap popup`.
pub fn open_popup() -> Result<(), String> {
    let pane = std::env::var("HERDR_PANE_ID").map_err(|_| "herdr gave no pane to type into")?;
    let path = saved_target().ok_or("herdr gave no plugin state folder")?;
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(&path, &pane).map_err(|e| format!("{}: {e}", path.display()))?;
    let plugin = std::env::var("HERDR_PLUGIN_ID").unwrap_or_else(|_| "nkapila6.yapyap".into());
    run(&["plugin", "pane", "open", "--plugin", &plugin, "--entrypoint", "popup", "--placement", "popup"])
}
