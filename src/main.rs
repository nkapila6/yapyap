//! yapyap: on-device dictation. Press a key, talk, and the words land where you were typing.

mod audio;
mod config;
mod engine;
mod models;
mod output;
mod recorder;
mod toggle;
mod tui;
mod tuios;
mod util;

use config::Config;

const HELP: &str = "\
yapyap: on-device dictation with Telegram's TinyASR. Nothing leaves your machine.

USAGE
  yapyap popup [--print] [--paste]   Terminal popup: live words, Enter to finish, Esc to cancel.
                                    In tuios the words are typed into the pane you came from;
                                    elsewhere they are copied (--print: to stdout, --paste: and pasted).
  yapyap popup --gui                 The same in a native window (builds with --features gui).
  yapyap toggle                      No window: the first run records, the next one stops and pastes.
                                    In tuios the dock shows the live words.
  yapyap stop | cancel               Finish or drop a running toggle recording.
  yapyap paste                       Press the paste shortcut in the focused app.
  yapyap transcribe FILE.wav         Print the words in a WAV file.
  yapyap fetch [PACK]                Download a language pack now (default: the configured one).
  yapyap models                      List the language packs.
  yapyap devices                     List microphones.
  yapyap config                      Show the config file and the settings in use.

CONFIG
  A flat TOML file; `yapyap config` prints its path. Every key is optional:
    model = \"en-es-it-pt\"     language = \"en\"     hotwords = [\"tuios\", \"Claude\"]
    device = \"\"               max_seconds = 300    submit = false   target = \"start\"
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |f: &str| args.iter().any(|a| a == f);
    let cmd = args.iter().find(|a| !a.starts_with("--")).map(String::as_str).unwrap_or("help");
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
            "popup" if flag("--gui") => Err("this yapyap was built without the native window; build it with --features gui".into()),
            "popup" => popup(&Config::load()?, flag("--print"), flag("--paste")),
            "toggle" => toggle::toggle(&Config::load()?),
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
                let file = args.iter().filter(|a| !a.starts_with("--")).nth(1).ok_or("give a WAV file")?;
                let cfg = Config::load()?;
                let m = engine::load(&cfg, &mut |what, p| eprint!("\rfetching {what}: {p}%   "))?;
                println!("{}", engine::transcribe_wav(&m, &cfg, file)?);
                Ok(())
            }
            "fetch" => {
                let mut cfg = Config::load()?;
                if let Some(p) = args.iter().filter(|a| !a.starts_with("--")).nth(1) {
                    cfg.model = p.clone();
                }
                for name in ["silero_vad.onnx".to_string(), format!("{}.tzf", cfg.model)] {
                    let path = models::ensure(&name, &cfg.models_url, &mut |p| eprint!("\r{name}: {p}%   "))?;
                    eprintln!("\r{name}: {}", path.display());
                }
                Ok(())
            }
            "models" => {
                let dir = models::dir();
                for (p, size) in models::packs() {
                    let have = if dir.join(format!("{p}.tzf")).is_file() { "  (downloaded)" } else { "" };
                    println!("{p:<22} {:>3} MB{have}", size / 1_000_000);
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
        }
        std::process::exit(1);
    }
}

fn popup(cfg: &Config, print: bool, paste: bool) -> Result<(), String> {
    let label = format!("{} · {}", cfg.language, cfg.model);
    let text = {
        let ui = std::cell::RefCell::new(tui::Popup::new(label));
        recorder::record(cfg, &mut || ui.borrow_mut().next(), &mut |s| ui.borrow_mut().show(s))?
        // the popup drops here and gives the terminal back
    };
    let Some(text) = text.filter(|t| !t.is_empty()) else {
        return Ok(());
    };
    if print {
        println!("{text}");
        return Ok(());
    }
    output::deliver(&text, cfg.submit, paste).map(|_| ())
}
