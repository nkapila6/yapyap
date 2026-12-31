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

/// A soft two-note chime as a WAV file: rising for `start`, falling for `stop`, one low note for `cancel`. Made
/// here, so every system sounds the same and nothing is shipped.
fn chime(kind: &str) -> Vec<u8> {
    const RATE: u32 = 22_050;
    let notes: &[(f32, f32)] = match kind {
        // (Hz, seconds): a fifth up, a fifth down, or one note.
        "start" => &[(659.3, 0.07), (987.8, 0.11)],
        "stop" => &[(987.8, 0.07), (659.3, 0.11)],
        _ => &[(440.0, 0.12)],
    };
    let mut pcm: Vec<i16> = Vec::new();
    for &(f, secs) in notes {
        let n = (RATE as f32 * secs) as usize;
        for i in 0..n {
            let t = i as f32 / RATE as f32;
            // A quick attack and a smooth decay, with a quiet octave on top for a bell-like tone.
            let env = (t / 0.006).min(1.0) * (1.0 - i as f32 / n as f32).powf(1.6);
            let v = (std::f32::consts::TAU * f * t).sin() * 0.8 + (std::f32::consts::TAU * 2.0 * f * t).sin() * 0.2;
            pcm.push((v * env * 0.22 * i16::MAX as f32) as i16);
        }
    }
    let data = (pcm.len() * 2) as u32;
    let mut w = Vec::with_capacity(44 + data as usize);
    w.extend(b"RIFF");
    w.extend((36 + data).to_le_bytes());
    w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes());
    w.extend(1u16.to_le_bytes()); // PCM
    w.extend(1u16.to_le_bytes()); // mono
    w.extend(RATE.to_le_bytes());
    w.extend((RATE * 2).to_le_bytes());
    w.extend(2u16.to_le_bytes());
    w.extend(16u16.to_le_bytes());
    w.extend(b"data");
    w.extend(data.to_le_bytes());
    for s in pcm {
        w.extend(s.to_le_bytes());
    }
    w
}

static PLAYING: std::sync::Mutex<Vec<std::thread::JoinHandle<()>>> = std::sync::Mutex::new(Vec::new());

/// A short sound: `start` when the microphone is listening, `stop` when it has stopped, `cancel`. Never waits;
/// call [`sounds_done`] before the program ends so the last one is not cut off. `sounds = false` turns them off.
pub fn sound(kind: &str) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| crate::config::Config::load().map(|c| c.sounds).unwrap_or(true)) {
        return;
    }
    let wav = chime(kind);
    let name = format!("{kind}.wav");
    let h = std::thread::spawn(move || play(&wav, &name));
    if let Ok(mut v) = PLAYING.lock() {
        v.push(h);
    }
}

/// Waits for sounds still playing (a chime is under a quarter of a second).
pub fn sounds_done() {
    if let Ok(mut v) = PLAYING.lock() {
        for h in v.drain(..) {
            let _ = h.join();
        }
    }
}

#[cfg(windows)]
fn play(wav: &[u8], _name: &str) {
    #[link(name = "winmm")]
    unsafe extern "system" {
        fn PlaySoundA(sound: *const u8, module: isize, flags: u32) -> i32;
    }
    // SND_MEMORY (4) | SND_NODEFAULT (2), and synchronous, on this thread.
    unsafe {
        PlaySoundA(wav.as_ptr(), 0, 4 | 2);
    }
}

#[cfg(not(windows))]
fn play(wav: &[u8], name: &str) {
    let dir = crate::config::state_dir().join("run");
    let _ = std::fs::create_dir_all(&dir);
    // One file per process, so two sounds at once do not overwrite each other.
    let path = dir.join(format!("{}-{name}", std::process::id()));
    if std::fs::write(&path, wav).is_err() {
        return;
    }
    let players: &[&str] = if cfg!(target_os = "macos") { &["afplay"] } else { &["paplay", "pw-play", "aplay"] };
    for p in players {
        let mut c = Command::new(p);
        if *p == "aplay" {
            c.arg("-q");
        }
        if c.arg(&path).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok() {
            break;
        }
    }
    let _ = std::fs::remove_file(&path);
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
