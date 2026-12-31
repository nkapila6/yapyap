//! yapyap: on-device dictation. Press a key, talk, and the words land where you were typing.

mod audio;
mod config;
mod engine;
mod hotkey;
mod integrations;
mod keys;
mod models;
mod output;
mod recorder;
mod setup;
mod stats;
mod theme;
mod toggle;
mod ui;
mod util;

// Shorter paths for the modules in folders, and the languages from the shared core.
use integrations::{herdr, tuios};
use ui::{overlay, tui};
use yapyap_core::langs;

use config::Config;

const INSTALL_URL: &str = "https://raw.githubusercontent.com/nkapila6/yapyap/main/install.sh";

const HELP: &str = "\
yapyap: on-device dictation with Telegram's TinyASR. Nothing leaves your machine.

USAGE
  yapyap popup [--copy] [--paste]    Terminal popup: live words, Enter to finish, Esc to cancel.
                                    In tuios the words are typed into the pane you came from;
                                    elsewhere they are printed and kept for `yapyap type`
                                    (--copy: also copied, --paste: copied and pasted).
  yapyap popup --window              macOS, for a window-manager key: the popup in a floating Ghostty
                                    window (--terminal=NAME for another); Enter goes back to the app
                                    you were in and types the words there (they are also copied).
  yapyap type [TEXT]                 Type TEXT, or the popup's last words, into the focused app.
  yapyap listen [--hold]             Stay in the background and dictate with one key from any app
                                    (ctrl+alt+y; cmd+shift+space on macOS): press to start, again
                                    to stop. --hold: push-to-talk, hold the key while you talk.
  yapyap toggle                      No window: the first run records, the next one stops and types
                                    the words where you were.
                                    In tuios the dock shows the live words.
  yapyap stop | cancel               Finish or drop a running toggle recording.
  yapyap paste                       Press the paste shortcut in the focused app.
  yapyap stats                       Your words, streak, last two weeks and languages.
  yapyap color [NAME]                The accent: coral, violet, teal, blue, amber or graphite.
  yapyap orb [STYLE]                 How the orb in the card moves: aura, bars, rings, orbit or calm.
  yapyap hotkey [KEYS]               The key for `listen`, such as ctrl+alt+y or f9.
  yapyap sounds on|off               The chimes when listening starts and stops.
  yapyap words [add HEARD=TYPED | remove HEARD]
                                    Your own spellings: \"yap yap=yapyap\" types yapyap.
  yapyap transcribe FILE.wav         Print the words in a WAV file.
  yapyap languages                   List the languages; * marks yours.
  yapyap languages hi en             Speak these (any number), and download what they need.
  yapyap fetch [CODE...]             Download the models for your languages (or these) now.
  yapyap update                      Install the latest release over this one.
  yapyap setup                       Ask for the microphone and typing permissions (once, after installing).
  yapyap devices                     List microphones.
  yapyap config                      Show the config file and the settings in use.

  --lang CODE                        For popup, toggle and transcribe: this language only, this once.

CONFIG
  A flat TOML file; `yapyap config` prints its path. Every key is optional:
    languages = [\"hi\", \"en\"]   hotwords = [\"tuios\", \"Claude\"]   device = \"\"
    max_seconds = 300   submit = false   target = \"start\"
    color = \"coral\"   orb = \"aura\"   sounds = true   hotkey = \"ctrl+alt+y\"   stats = true
    words = [\"yap yap=yapyap\"]
  With more than one language, each recording works out which one you speak.

SAY
  \"new line\", \"new paragraph\", \"full stop\" or \"period\", \"comma\", \"question mark\",
  \"exclamation mark\", \"colon\", \"semicolon\", and \"scratch that\" to drop the last sentence.
";

fn main() {
    let mut pos: Vec<String> = Vec::new();
    let mut flags: Vec<String> = Vec::new();
    let mut lang: Option<String> = None;
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        if a == "--lang" {
            lang = it.next();
        } else if let Some(v) = a.strip_prefix("--lang=") {
            lang = Some(v.to_string());
        } else if a.starts_with("--") {
            flags.push(a);
        } else {
            pos.push(a);
        }
    }
    let flag = |f: &str| flags.iter().any(|a| a == f);
    let cmd = pos.first().map(String::as_str).unwrap_or("help");
    let cfg = || -> Result<Config, String> {
        let mut c = Config::load()?;
        if let Some(l) = &lang {
            c.languages = vec![l.clone()];
        }
        Ok(c)
    };
    let result = (|| -> Result<(), String> {
        match cmd {
            "help" | "-h" => {
                print!("{HELP}");
                Ok(())
            }
            "version" | "-V" => {
                println!("yapyap {} (tinyasr {})", env!("CARGO_PKG_VERSION"), tinyasr::version());
                Ok(())
            }
            "popup" if flag("--gui") => Err("there is no native window yet; run `yapyap popup` in a terminal".into()),
            "popup" if flag("--window") => {
                let term = flags.iter().find_map(|f| f.strip_prefix("--terminal=")).unwrap_or("Ghostty").to_string();
                popup_window(&cfg()?, &term, lang.as_deref())
            }
            "popup" => popup(&cfg()?, flag("--copy"), flag("--paste"), flag("--child")),
            "type" => {
                let text = if pos.len() > 1 { pos[1..].join(" ") } else { output::take_last().ok_or("no recent words to type")? };
                // Give the window that was closed a moment to hand the focus back.
                std::thread::sleep(std::time::Duration::from_millis(150));
                keys::type_text(&text)
            }
            "toggle" => toggle::toggle(&cfg()?),
            "listen" => hotkey::listen(&cfg()?, flag("--hold")),
            "stats" => {
                stats::print();
                Ok(())
            }
            "color" | "colour" if pos.len() > 1 => {
                let path = Config::save_key("color", &format!("{:?}", pos[1].to_lowercase()))?;
                let (r, g, b) = theme::named(&pos[1]);
                eprintln!("\x1b[38;2;{r};{g};{b}m●\x1b[0m {} (saved in {})", pos[1].to_lowercase(), path.display());
                Ok(())
            }
            "color" | "colour" => {
                let now = Config::load()?.color;
                for (n, (r, g, b)) in theme::COLORS {
                    println!("\x1b[38;2;{r};{g};{b}m●\x1b[0m {n}{}", if n == now { "  (yours)" } else { "" });
                }
                println!("\nPick one with `yapyap color teal`.");
                Ok(())
            }
            "orb" if pos.len() > 1 => {
                let style = pos[1].to_lowercase();
                if !ui::orb::STYLES.contains(&style.as_str()) {
                    return Err(format!("the orb styles are {}", ui::orb::STYLES.join(", ")));
                }
                let path = Config::save_key("orb", &format!("{style:?}"))?;
                eprintln!("orb: {style} (saved in {}); `yapyap overlay-test` shows it", path.display());
                Ok(())
            }
            "orb" => {
                let now = Config::load()?.orb;
                for s in ui::orb::STYLES {
                    println!("{s}{}", if s == now { "  (yours)" } else { "" });
                }
                println!("\nPick one with `yapyap orb rings`; `yapyap overlay-test` shows it.");
                Ok(())
            }
            "hotkey" if pos.len() > 1 => {
                let keys = pos[1..].join("+").to_lowercase();
                let path = Config::save_key("hotkey", &format!("{keys:?}"))?;
                eprintln!("hotkey: {keys} (saved in {}); restart `yapyap listen` to use it", path.display());
                Ok(())
            }
            "hotkey" => {
                println!("{}", Config::load()?.hotkey);
                Ok(())
            }
            "sounds" => {
                let on = match pos.get(1).map(String::as_str) {
                    Some("on") => true,
                    Some("off") => false,
                    _ => return Err("say `yapyap sounds on` or `yapyap sounds off`".into()),
                };
                let path = Config::save_key("sounds", if on { "true" } else { "false" })?;
                eprintln!("sounds {} (saved in {})", if on { "on" } else { "off" }, path.display());
                if on {
                    output::sound("start");
                    output::sounds_done();
                }
                Ok(())
            }
            "words" => {
                let mut words = Config::load()?.words;
                let heard_of = |w: &str| w.split('=').next().unwrap_or("").trim().to_lowercase();
                let rest = pos.get(2..).map(|r| r.join(" ")).unwrap_or_default();
                match pos.get(1).map(String::as_str) {
                    Some("add") if rest.contains('=') => {
                        let heard = heard_of(&rest);
                        words.retain(|x| heard_of(x) != heard);
                        words.push(rest.trim().to_string());
                    }
                    Some("remove") if !rest.is_empty() => {
                        let heard = heard_of(&rest);
                        words.retain(|x| heard_of(x) != heard);
                    }
                    None => {
                        if words.is_empty() {
                            println!("No words of your own yet. Add one: yapyap words add \"yap yap=yapyap\"");
                        }
                        for w in &words {
                            let (a, b) = w.split_once('=').unwrap_or((w, w));
                            println!("{:<20} → {}", a.trim(), b.trim());
                        }
                        return Ok(());
                    }
                    _ => return Err("use `yapyap words add HEARD=TYPED` or `yapyap words remove HEARD`".into()),
                }
                let list = format!("[{}]", words.iter().map(|w| format!("{w:?}")).collect::<Vec<_>>().join(", "));
                let path = Config::save_key("words", &list)?;
                eprintln!("{} words of your own (saved in {})", words.len(), path.display());
                Ok(())
            }

            "stop" | "cancel" => {
                if !toggle::running() {
                    return Err("nothing is recording".into());
                }
                toggle::request(if cmd == "stop" { "finish" } else { "cancel" })
            }
            "cell" => {
                toggle::idle_cell();
                Ok(())
            }
            "paste" => output::paste(),
            "transcribe" => {
                let file = pos.get(1).ok_or("give a WAV file")?;
                let cfg = cfg()?;
                engine::fetch(&cfg, &mut progress)?;
                let m = engine::load(&cfg)?;
                if flag("--live") {
                    return replay(&m, &cfg, file);
                }
                let (l, text) = engine::transcribe_wav(&m, &cfg, file)?;
                if cfg.languages.len() > 1 {
                    eprintln!("({})", langs::name(&l).unwrap_or(&l));
                }
                println!("{text}");
                Ok(())
            }
            "languages" | "language" | "langs" if pos.len() > 1 => {
                let chosen: Vec<String> = pos[1..].iter().flat_map(|a| a.split(',')).filter(|s| !s.is_empty()).map(str::to_lowercase).collect();
                langs::packs_for(&chosen)?; // check the codes before saving
                let path = Config::save_languages(&chosen)?;
                let names: Vec<&str> = chosen.iter().map(|c| langs::name(c).unwrap_or(c)).collect();
                eprintln!("languages: {} (saved in {})", names.join(", "), path.display());
                let mut c = Config::load()?;
                c.languages = chosen;
                engine::fetch(&c, &mut progress)?;
                eprintln!("ready");
                Ok(())
            }
            "languages" | "language" | "langs" if flag("--current") => {
                println!("{}", Config::load()?.languages.join(" "));
                Ok(())
            }
            "languages" | "language" | "langs" => {
                let mine = Config::load().map(|c| c.languages).unwrap_or_default();
                let cells: Vec<String> = langs::NAMES
                    .iter()
                    .map(|(c, n)| format!("{} {c:<4}{n}", if mine.iter().any(|m| m == c) { '*' } else { ' ' }))
                    .collect();
                let rows = cells.len().div_ceil(3);
                for r in 0..rows {
                    let line: Vec<String> = (0..3).filter_map(|col| cells.get(col * rows + r)).map(|s| format!("{s:<22}")).collect();
                    println!("{}", line.join("").trim_end());
                }
                println!("\nChoose with `yapyap languages hi en` (any number). Models download once, 30-40 MB a pack.");
                Ok(())
            }
            "fetch" => {
                let mut c = cfg()?;
                if pos.len() > 1 {
                    c.languages = pos[1..].iter().map(|s| s.to_lowercase()).collect();
                }
                engine::fetch(&c, &mut progress)?;
                for f in engine::files(&c)? {
                    eprintln!("{}", models::dir().join(f).display());
                }
                Ok(())
            }
            "update" => update(),
            "can-type" => std::process::exit(if keys::ready(false).is_ok() { 0 } else { 1 }),
            "herdr-popup" => herdr::open_popup(),
            "setup" => setup::run(&cfg()?, flag("--in-app")),
            "overlay-test" => {
                let mut o = overlay::Overlay::open().ok_or("no floating window on this system")?;
                let words = "Hey, this is the yapyap overlay. It floats above your windows and never takes the keyboard, so the words go into the field you were typing in. As you keep talking the card grows taller, line by line, up to six lines, and after that the oldest words scroll away at the top so the newest ones always stay in view.";
                let t0 = std::time::Instant::now();
                while t0.elapsed().as_secs() < 10 {
                    let n = (t0.elapsed().as_millis() / 120) as usize;
                    let shown: Vec<&str> = words.split(' ').take(n).collect();
                    let secs = t0.elapsed().as_secs_f32();
                    let (phase, head) = if secs < 1.5 {
                        (ui::orb::Phase::Loading, "loading the model, keep talking".to_string())
                    } else if secs > 8.5 {
                        (ui::orb::Phase::Finishing, "finishing…".to_string())
                    } else {
                        (ui::orb::Phase::Listening, format!("listening   0:{:02}   English", secs as u32))
                    };
                    // A made-up voice: bursts of talk with short pauses.
                    let talk = if (secs * 0.9).sin() > -0.35 { 1.0 } else { 0.0 };
                    let level = talk * (0.25 + 0.15 * (secs * 5.3).sin() * (secs * 1.7).sin()).max(0.0);
                    o.set(phase, &head, &shown.join(" "), level);
                    o.pump();
                    std::thread::sleep(std::time::Duration::from_millis(16));
                }
                Ok(())
            }
            "devices" => {
                for d in audio::list()? {
                    println!("{d}");
                }
                Ok(())
            }
            "config" => {
                let cfg = Config::load()?;
                println!("# {}\n# models: {}\n{cfg:#?}", Config::path().display(), models::dir().display());
                Ok(())
            }
            other => Err(format!("unknown command {other:?}; `yapyap help` lists them")),
        }
    })();
    if let Err(e) = result {
        eprintln!("yapyap: {e}");
        if tuios::inside() {
            tuios::notify(&e, "error");
        } else if !std::io::IsTerminal::is_terminal(&std::io::stderr()) {
            output::desktop_notify(&e);
            output::log(&e);
        }
        std::process::exit(1);
    }
}

/// Download progress on one line of stderr.
fn progress(what: &str, pct: u32) {
    eprint!("\r{what}: {pct}%   ");
    if pct >= 100 {
        eprintln!();
    }
}

fn popup(cfg: &Config, copy: bool, paste: bool, child: bool) -> Result<(), String> {
    // Run by `popup --window`: say when it is over, however it ends.
    struct Done(bool);
    impl Drop for Done {
        fn drop(&mut self) {
            if self.0 {
                let _ = std::fs::write(window_done(), "");
            }
        }
    }
    let _done = Done(child);
    let names: Vec<&str> = cfg.languages.iter().map(|c| langs::name(c).unwrap_or(c)).collect();
    let mut heard_lang = String::new();
    let text = {
        let ui = std::cell::RefCell::new(tui::Popup::new(names.join(" / ")));
        recorder::record(cfg, &mut || ui.borrow_mut().next(), &mut |s| {
            if let recorder::Show::Live { lang, .. } = &s {
                if !lang.is_empty() && heard_lang != *lang {
                    heard_lang = lang.to_string();
                }
            }
            ui.borrow_mut().show(s)
        })?
        // the popup drops here and gives the terminal back
    };
    let Some(text) = text.filter(|t| !t.is_empty()) else {
        return Ok(());
    };
    let text = yapyap_core::commands::apply(&text, &config::own_words(cfg)).text;
    if text.is_empty() {
        return Ok(());
    }
    stats::count(cfg, &text, &heard_lang);
    if let Some(t) = output::tuios_target() {
        return tuios::send_text(t.session.as_deref(), Some(&t.pane), &text, cfg.submit);
    }
    if let Some(pane) = herdr::target() {
        return herdr::send_text(&pane, &text);
    }
    output::save_last(&text);
    if child {
        return Ok(()); // `popup --window` types it
    }
    println!("{text}");
    if copy || paste {
        output::copy(&text)?;
    }
    if paste {
        output::paste()?;
    }
    Ok(())
}

fn window_done() -> std::path::PathBuf {
    config::state_dir().join("run").join("popup-done")
}

/// The popup in its own floating terminal window, for a window-manager key: remembers the app you were in, opens
/// the popup, and when you press Enter brings that app back and types the words into its field (and copies them).
fn popup_window(cfg: &Config, terminal: &str, lang: Option<&str>) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return Err("--window is for macOS; elsewhere bind a key to open your terminal with `yapyap popup`".into());
    }
    let front = output::front_app();
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let done = window_done();
    std::fs::create_dir_all(done.parent().unwrap()).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&done);
    let _ = output::take_last(); // an older dictation must not be typed
    let mut inner = vec![exe.display().to_string(), "popup".into(), "--child".into()];
    if let Some(l) = lang {
        inner.extend(["--lang".into(), l.into()]);
    }
    let mut args: Vec<String> = vec!["-na".into(), terminal.into(), "--args".into()];
    if terminal.eq_ignore_ascii_case("ghostty") {
        args.extend(["--title=yapyap".into(), "--quit-after-last-window-closed=true".into()]);
    }
    args.push("-e".into());
    args.extend(inner);
    let st = std::process::Command::new("open").args(&args).status().map_err(|e| format!("open: {e}"))?;
    if !st.success() {
        return Err(format!("could not open {terminal}"));
    }
    // Wait for the popup to finish (it leaves `popup-done`), then a little longer than it may record.
    let give_up = std::time::Instant::now() + std::time::Duration::from_secs(cfg.max_seconds as u64 + 120);
    while !done.exists() {
        if std::time::Instant::now() > give_up {
            return Err("the popup did not finish".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let _ = std::fs::remove_file(&done);
    let Some(text) = output::take_last() else {
        return Ok(()); // cancelled, or nothing heard
    };
    output::copy(&text)?;
    if let Some(pid) = front {
        output::activate(&pid);
    }
    std::thread::sleep(std::time::Duration::from_millis(250));
    keys::type_text(&text).map_err(|e| format!("{e} (the words are on the clipboard)"))
}

/// Runs the install script again into the folder this binary is in, keeping the chosen languages.
fn update() -> Result<(), String> {
    if cfg!(windows) {
        return Err("on Windows, download the latest zip from https://github.com/nkapila6/yapyap/releases/latest".into());
    }
    let exe = std::env::current_exe().map_err(|e| format!("where is this yapyap? {e}"))?;
    let dir = exe.parent().ok_or("where is this yapyap?")?;
    let status = std::process::Command::new("sh")
        .arg("-c")
        .arg(format!("curl -fsSL {INSTALL_URL} | sh"))
        .env("YAPYAP_INSTALL_DIR", dir)
        .env("YAPYAP_LANGUAGES", "keep")
        .status()
        .map_err(|e| format!("could not run sh: {e}"))?;
    if status.success() { Ok(()) } else { Err("the update failed (see above)".into()) }
}

/// Feeds a WAV file through the live path in 40 ms pieces, as the microphone does, and prints the words each time they
/// change: what the popup would show, and when.
fn replay(m: &engine::Loaded, cfg: &Config, path: &str) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let (mono, rate) = util::read_wav(&bytes).map_err(|e| format!("{path}: {e}"))?;
    let pcm = audio::Resampler::new(rate).push(&mono);
    let mut live = recorder::Live::new(m, cfg)?;
    let mut last = String::new();
    for (i, chunk) in pcm.chunks(640).enumerate() {
        live.push(chunk, false)?;
        let now = format!("[{}] {} | {}", live.lang, engine::join(&live.t.done), engine::join(&live.t.open));
        if now != last {
            println!("{:5.2}s {now}", (i + 1) as f32 * 0.04);
            last = now;
        }
    }
    live.push(&[], true)?;
    println!("final [{}] {}", live.lang.clone(), live.finish());
    Ok(())
}
