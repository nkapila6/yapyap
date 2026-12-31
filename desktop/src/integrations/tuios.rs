//! Talking to tuios through its command line (`$TUIOS_BIN`), as the plugin docs ask.
//!
//! Outside a plugin process (no `TUIOS_PLUGIN_ID`), the dock cell is skipped and notices go to stderr.

use std::process::{Command, Stdio};

/// The dock cell this plugin names in `tuios-plugin.toml`.
pub const CELL: &str = "mic";

pub fn inside() -> bool {
    std::env::var_os("TUIOS_PLUGIN_ID").is_some()
}

fn bin() -> String {
    std::env::var("TUIOS_BIN").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "tuios".into())
}

fn run(args: &[&str]) -> Result<(), String> {
    let out = Command::new(bin())
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{}: {e}", bin()))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(format!("tuios {}: {}", args.first().unwrap_or(&""), err.trim()))
    }
}

/// Set the dock cell (plugin processes only). A click on it runs the `toggle` action.
pub fn cell(text: &str) {
    if inside() {
        let _ = run(&["plugin-cell", "set", CELL, text, "--action", "toggle"]);
    }
}

pub fn notify(text: &str, level: &str) {
    if !inside() {
        eprintln!("\r\x1b[2K[{level}] {text}");
        return;
    }
    let _ = run(&["plugin-notify", text, "--level", level]);
}

/// Type `text` into the pane. `submit`: hand it to the agent as a prompt; otherwise it waits in the input for you.
pub fn send_text(session: Option<&str>, pane: Option<&str>, text: &str, submit: bool) -> Result<(), String> {
    let mut args: Vec<&str> = vec!["send-text"];
    if let Some(s) = session {
        args.extend(["-s", s]);
    }
    if let Some(p) = pane {
        args.extend(["-w", p]);
    }
    if submit {
        args.push("--submit");
    }
    // After `--`, text that starts with a dash is not read as a flag.
    args.push("--");
    args.push(text);
    run(&args)
}
