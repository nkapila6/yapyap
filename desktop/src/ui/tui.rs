//! The terminal popup: a pulsing dot, a moving level meter and the words as you say them, drawn with plain ANSI.
//! Runs in any terminal window (opened by a window-manager key) and in a tuios popup.
//!
//! Keys: Enter finishes, Esc or Ctrl-C cancels. On macOS and Linux the terminal is put in a raw-ish mode with the
//! system's `stty`, so keys arrive one at a time and are not echoed; on Windows Enter still works (line input).

use crate::recorder::{Next, Show};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::time::Instant;

const KEY_NONE: u8 = 0;
const KEY_FINISH: u8 = 1;
const KEY_CANCEL: u8 = 2;

const DIM: &str = "\x1b[2m";
const RESET: &str = "\x1b[0m";
/// Samples in the waveform: two per braille character.
const WAVE: usize = 48;

struct RawMode {
    saved: Option<String>,
}

impl RawMode {
    fn on() -> RawMode {
        if cfg!(windows) {
            return RawMode { saved: None };
        }
        let saved = std::process::Command::new("stty")
            .arg("-g")
            .stdin(std::process::Stdio::inherit())
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
        if saved.is_some() {
            let _ = std::process::Command::new("stty")
                .args(["-echo", "-icanon", "-isig", "min", "1"])
                .stdin(std::process::Stdio::inherit())
                .status();
        }
        RawMode { saved }
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        if let Some(s) = &self.saved {
            let _ = std::process::Command::new("stty").arg(s).stdin(std::process::Stdio::inherit()).status();
        }
        print!("\x1b[?25h{RESET}");
        let _ = std::io::stdout().flush();
    }
}

fn width() -> usize {
    if let Some(c) = std::env::var("COLUMNS").ok().and_then(|c| c.parse().ok()) {
        return c;
    }
    if !cfg!(windows) {
        if let Ok(o) = std::process::Command::new("stty").arg("size").stdin(std::process::Stdio::inherit()).output() {
            if let Some(c) = String::from_utf8_lossy(&o.stdout).split_whitespace().nth(1).and_then(|c| c.parse().ok()) {
                return c;
            }
        }
    }
    60
}

/// Breaks text into lines of at most `w` characters, at spaces.
fn wrap(text: &str, w: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split(' ') {
        let cur = lines.last_mut().unwrap();
        let n = cur.chars().count();
        if n > 0 && n + 1 + word.chars().count() > w {
            lines.push(word.to_string());
        } else {
            if n > 0 {
                cur.push(' ');
            }
            cur.push_str(word);
        }
    }
    lines
}

pub struct Popup {
    key: Arc<AtomicU8>,
    levels: Vec<f32>,
    peak: f32,
    t0: Instant,
    last_draw: Instant,
    w: usize,
    label: String,
    _raw: RawMode,
}

impl Popup {
    pub fn new(label: String) -> Popup {
        let raw = RawMode::on();
        let key = Arc::new(AtomicU8::new(KEY_NONE));
        let k = key.clone();
        std::thread::spawn(move || {
            let mut stdin = std::io::stdin();
            let mut b = [0u8; 1];
            while stdin.read(&mut b).map(|n| n == 1).unwrap_or(false) {
                match b[0] {
                    b'\n' | b'\r' => k.store(KEY_FINISH, Ordering::SeqCst),
                    0x1b | 0x03 | b'q' => k.store(KEY_CANCEL, Ordering::SeqCst),
                    _ => {}
                }
            }
        });
        print!("\x1b[?25l\x1b[2J");
        let w = width().clamp(30, 100);
        Popup { key, levels: vec![0.0; WAVE], peak: 0.0, t0: Instant::now(), last_draw: Instant::now(), w, label, _raw: raw }
    }

    pub fn next(&mut self) -> Next {
        match self.key.load(Ordering::SeqCst) {
            KEY_FINISH => Next::Finish,
            KEY_CANCEL => Next::Cancel,
            _ => Next::Go,
        }
    }

    pub fn show(&mut self, s: Show) {
        // About 20 frames a second is smooth enough and costs nothing.
        if self.last_draw.elapsed().as_millis() < 50 && !matches!(s, Show::Finishing) {
            if let Show::Live { level, .. } = s {
                self.peak = self.peak.max(level);
            }
            return;
        }
        self.last_draw = Instant::now();
        let t = self.t0.elapsed().as_secs_f32();
        let accent = crate::theme::ansi();
        // The dot breathes instead of blinking: a smooth swing between the accent and a darker shade of it.
        let breath = 0.5 - 0.5 * (t * 3.2).cos();
        let pulse = crate::theme::fg(crate::theme::darker(crate::theme::accent(), 0.55 * (1.0 - breath)));
        let pulse = pulse.as_str();
        let accent = accent.as_str();
        let w = self.w.saturating_sub(4);
        let mut out = String::from("\x1b[H");
        let mut line = |s: String| {
            out.push_str("  ");
            out.push_str(&s);
            out.push_str("\x1b[K\r\n");
        };
        line(String::new());
        match s {
            Show::Download(what, pct) => {
                let n = w.saturating_sub(24).min(40);
                let filled = n * pct as usize / 100;
                line(format!("{accent}⇣{RESET} fetching {what} (once)"));
                line(String::new());
                line(format!("{accent}{}{RESET}{DIM}{}{RESET} {pct:>3}%", "█".repeat(filled), "░".repeat(n - filled)));
            }
            Show::Loading => {
                let spin = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'][(t * 12.0) as usize % 10];
                line(format!("{pulse}●{RESET} listening  {DIM}{spin} loading model, keep talking{RESET}"));
            }
            Show::Live { secs, level, lang, done, open } => {
                if !lang.is_empty() {
                    self.label = crate::langs::name(lang).unwrap_or(lang).to_string();
                }
                // Two samples a frame, so the wave scrolls smoothly; the newest a little eased toward the last.
                let now = crate::theme::spread(level.max(self.peak));
                let last = *self.levels.last().unwrap_or(&0.0);
                for v in [(last + now) / 2.0, now] {
                    self.levels.remove(0);
                    self.levels.push(v);
                }
                self.peak = 0.0;
                let clock = format!("{}:{:02}", secs as u32 / 60, secs as u32 % 60);
                line(format!("{pulse}●{RESET} listening  {DIM}{clock}{RESET}"));
                line(String::new());
                for row in crate::theme::wave(&self.levels, 2) {
                    line(format!("{accent}{row}{RESET}"));
                }
                line(String::new());
                let text = match (done.is_empty(), open.is_empty()) {
                    (true, true) if lang.is_empty() => format!("{DIM}say something… (working out the language){RESET}"),
                    (true, true) => format!("{DIM}say something…{RESET}"),
                    _ => {
                        // Final words plain, words that may still change dim; keep the last three lines.
                        let all = format!("{done}{}{open}", if done.is_empty() || open.is_empty() { "" } else { " " });
                        let lines = wrap(&all, w);
                        let keep = lines.len().saturating_sub(3);
                        let shown = lines[keep..].join("\r\n  ");
                        let dim_from = shown.chars().count().saturating_sub(open.chars().count());
                        let (a, b): (String, String) = (shown.chars().take(dim_from).collect(), shown.chars().skip(dim_from).collect());
                        format!("{a}{DIM}{b}{RESET}▏")
                    }
                };
                for l in text.split("\r\n") {
                    line(l.trim_start().to_string());
                }
            }
            Show::Finishing => line(format!("{accent}●{RESET} finishing…")),
        }
        line(String::new());
        line(format!("{DIM}enter: done   esc: cancel   {}{RESET}", self.label));
        out.push_str("\x1b[J");
        print!("{out}");
        let _ = std::io::stdout().flush();
    }
}

impl Drop for Popup {
    fn drop(&mut self) {
        print!("\x1b[2J\x1b[H");
        let _ = std::io::stdout().flush();
    }
}
