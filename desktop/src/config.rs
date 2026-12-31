//! Settings and folders.
//!
//! The config is a flat TOML file of `key = value` lines (strings, numbers, true/false, lists of strings), read by
//! the small parser below rather than a TOML crate. The command line and the tuios plugin share the config and the
//! models, in the usual per-user places.

use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Config {
    /// The languages you speak, as codes (`yapyap languages` lists them). With more than one, each recording finds
    /// out which of them it is in. Only the packs these need are downloaded.
    pub languages: Vec<String>,
    /// tuios: `false` types the words and leaves them for you to send; `true` sends them to the agent.
    pub submit: bool,
    /// tuios: which pane gets the words, `start` (focused when you began) or `stop` (focused when you stopped).
    pub target: String,
    /// Recording stops by itself after this long. tuios stops an action after 10 minutes.
    pub max_seconds: u32,
    /// Part of the name of the microphone to use. Empty: the system default.
    pub device: String,
    /// Words the recogniser should prefer, such as project and tool names.
    pub hotwords: Vec<String>,
    /// Threads for recognition. 0: up to 4, from the machine's cores.
    pub threads: usize,
    /// Beam width for the full-context pass. 1 is fastest.
    pub beam: usize,
    /// Where the model files come from. Change it to use a mirror.
    pub models_url: String,
    /// The accent colour, as in the Android app: coral, violet, teal, blue, amber or graphite.
    pub color: String,
    /// How the orb in the floating card moves, as in the Android app: aura, bars, rings, orbit or calm.
    pub orb: String,
    /// A short sound when listening starts, when it stops, and when it is cancelled.
    pub sounds: bool,
    /// The key `yapyap listen` waits for, such as `ctrl+alt+y` or `cmd+shift+y`.
    pub hotkey: String,
    /// Count words, days and languages for `yapyap stats` (numbers only, never the words).
    pub stats: bool,
    /// Your own spellings, `"heard=typed"`, such as `"yap yap=yapyap"`. The typed side is also a hotword.
    pub words: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            languages: vec!["en".into()],
            submit: false,
            target: "start".into(),
            max_seconds: 300,
            device: String::new(),
            hotwords: Vec::new(),
            threads: 0,
            beam: tinyasr::DEFAULT_BEAM,
            models_url: "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models".into(),
            color: "coral".into(),
            orb: "aura".into(),
            sounds: true,
            hotkey: if cfg!(target_os = "macos") { "cmd+shift+space" } else { "ctrl+alt+y" }.into(),
            stats: true,
            words: Vec::new(),
        }
    }
}

impl Config {
    pub fn path() -> PathBuf {
        config_dir().join("config.toml")
    }

    pub fn load() -> Result<Config, String> {
        let path = Self::path();
        match std::fs::read_to_string(&path) {
            Ok(s) => Self::parse(&s).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn parse(src: &str) -> Result<Config, String> {
        let mut c = Config::default();
        for (n, raw) in src.lines().enumerate() {
            let line = strip_comment(raw).trim();
            if line.is_empty() {
                continue;
            }
            let at = |e: String| format!("line {}: {e}", n + 1);
            let (k, v) = line.split_once('=').ok_or_else(|| at("expected key = value".into()))?;
            let (k, v) = (k.trim(), v.trim());
            match k {
                "languages" => c.languages = list(v).map_err(at)?,
                // the one-language spelling of 0.0.1 and earlier
                "language" => c.languages = vec![string(v).map_err(at)?],
                "submit" => c.submit = boolean(v).map_err(at)?,
                "target" => {
                    c.target = string(v).map_err(at)?;
                    if c.target != "start" && c.target != "stop" {
                        return Err(at("target is \"start\" or \"stop\"".into()));
                    }
                }
                "max_seconds" => c.max_seconds = number(v).map_err(at)?,
                "device" => c.device = string(v).map_err(at)?,
                "hotwords" => c.hotwords = list(v).map_err(at)?,
                "threads" => c.threads = number(v).map_err(at)?,
                "beam" => c.beam = number(v).map_err(at)?,
                "models_url" => c.models_url = string(v).map_err(at)?,
                "color" | "colour" => {
                    c.color = string(v).map_err(at)?.to_lowercase();
                    if !crate::theme::COLORS.iter().any(|(n, _)| *n == c.color) {
                        let names: Vec<&str> = crate::theme::COLORS.iter().map(|(n, _)| *n).collect();
                        return Err(at(format!("color is one of {}", names.join(", "))));
                    }
                }
                "orb" => {
                    c.orb = string(v).map_err(at)?.to_lowercase();
                    if !crate::ui::orb::STYLES.contains(&c.orb.as_str()) {
                        return Err(at(format!("orb is one of {}", crate::ui::orb::STYLES.join(", "))));
                    }
                }
                "sounds" => c.sounds = boolean(v).map_err(at)?,
                "hotkey" => {
                    c.hotkey = string(v).map_err(at)?.to_lowercase();
                    crate::hotkey::parse(&c.hotkey).map_err(at)?;
                }
                "stats" => c.stats = boolean(v).map_err(at)?,
                "words" => {
                    c.words = list(v).map_err(at)?;
                    if let Some(w) = c.words.iter().find(|w| !w.contains('=')) {
                        return Err(at(format!("words: {w:?} needs the form \"heard=typed\"")));
                    }
                }
                _ => return Err(at(format!("unknown setting {k:?}"))),
            }
        }
        Ok(c)
    }

    /// Saves one setting in the config file, keeping every other line as it is, after checking it reads back.
    pub fn save_key(key: &str, value: &str) -> Result<PathBuf, String> {
        let path = Self::path();
        let old = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let new = with_key(&old, key, value, &[]);
        Self::parse(&new)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(&path, new).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(path)
    }

    /// Saves `languages` in the config file, keeping every other line as it is.
    pub fn save_languages(langs: &[String]) -> Result<PathBuf, String> {
        let path = Self::path();
        let old = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let value = format!("[{}]", langs.iter().map(|l| format!("{l:?}")).collect::<Vec<_>>().join(", "));
        let new = with_key(&old, "languages", &value, &["language"]);
        Self::parse(&new).map_err(|e| format!("{}: {e}", path.display()))?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(&path, new).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(path)
    }

    pub fn threads(&self) -> usize {
        if self.threads > 0 {
            return self.threads;
        }
        std::thread::available_parallelism().map_or(1, |n| n.get().min(4))
    }
}

/// `src` with `key = value` as its last line, without any earlier line for `key` or for the keys in `drop`.
fn with_key(src: &str, key: &str, value: &str, drop: &[&str]) -> String {
    let mut out = String::new();
    for line in src.lines() {
        let k = strip_comment(line).split_once('=').map(|(k, _)| k.trim());
        if k.is_some_and(|k| k == key || drop.contains(&k)) {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.push_str(&format!("{key} = {value}\n"));
    out
}

/// Drops a `#` comment that is not inside a string.
fn strip_comment(line: &str) -> &str {
    let mut quoted = false;
    for (i, ch) in line.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            '#' if !quoted => return &line[..i],
            _ => {}
        }
    }
    line
}

fn string(v: &str) -> Result<String, String> {
    let inner = v
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or_else(|| format!("{v} should be a \"string\""))?;
    let mut out = String::new();
    let mut esc = false;
    for ch in inner.chars() {
        match (esc, ch) {
            (true, 'n') => out.push('\n'),
            (true, 't') => out.push('\t'),
            (true, c) => out.push(c),
            (false, '\\') => {
                esc = true;
                continue;
            }
            (false, c) => out.push(c),
        }
        esc = false;
    }
    Ok(out)
}

fn boolean(v: &str) -> Result<bool, String> {
    match v {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err(format!("{v} should be true or false")),
    }
}

fn number<T: std::str::FromStr>(v: &str) -> Result<T, String> {
    v.replace('_', "").parse().map_err(|_| format!("{v} should be a whole number"))
}

fn list(v: &str) -> Result<Vec<String>, String> {
    let inner = v
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .ok_or_else(|| format!("{v} should be a list like [\"a\", \"b\"]"))?;
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for ch in inner.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                cur.push(ch);
            }
            ',' if !quoted => {
                if !cur.trim().is_empty() {
                    out.push(string(cur.trim())?);
                }
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    if !cur.trim().is_empty() {
        out.push(string(cur.trim())?);
    }
    Ok(out)
}

fn home() -> PathBuf {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from).unwrap_or_else(|| ".".into())
}

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub fn config_dir() -> PathBuf {
    env_dir("YAPYAP_CONFIG_DIR")
        .or_else(|| env_dir("XDG_CONFIG_HOME").map(|d| d.join("yapyap")))
        .or_else(|| env_dir("APPDATA").map(|d| d.join("yapyap")))
        .unwrap_or_else(|| home().join(".config").join("yapyap"))
}

/// Models and run-time files. Shared by the standalone tool and the tuios plugin, so the model is fetched once.
pub fn state_dir() -> PathBuf {
    env_dir("YAPYAP_STATE_DIR")
        .or_else(|| env_dir("XDG_STATE_HOME").map(|d| d.join("yapyap")))
        .or_else(|| env_dir("LOCALAPPDATA").map(|d| d.join("yapyap")))
        .unwrap_or_else(|| home().join(".local").join("state").join("yapyap"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_kind() {
        let c = Config::parse(
            r#"
            # a comment
            languages = ["hi", "en"]   # trailing comment
            submit = true
            target = "stop"
            max_seconds = 1_200
            hotwords = ["tuios", "Claude Code", "a#b"]
            "#,
        )
        .unwrap();
        assert_eq!(c.languages, ["hi", "en"]);
        assert_eq!(Config::parse("language = \"ru\"").unwrap().languages, ["ru"]);
        assert!(c.submit);
        assert_eq!(c.target, "stop");
        assert_eq!(c.max_seconds, 1200);
        assert_eq!(c.hotwords, ["tuios", "Claude Code", "a#b"]);
    }

    #[test]
    fn rejects_unknown_and_bad() {
        assert!(Config::parse("modle = \"x\"").unwrap_err().contains("unknown"));
        assert!(Config::parse("submit = yes").is_err());
        assert!(Config::parse("target = \"middle\"").is_err());
    }

    #[test]
    fn sets_one_key_and_keeps_the_rest() {
        let src = "# mine\nlanguage = \"ru\"\nsubmit = true\n";
        let out = with_key(src, "languages", "[\"hi\", \"en\"]", &["language"]);
        assert_eq!(out, "# mine\nsubmit = true\nlanguages = [\"hi\", \"en\"]\n");
        let c = Config::parse(&out).unwrap();
        assert_eq!(c.languages, ["hi", "en"]);
        assert!(c.submit);
    }
}

/// The `words` setting as (heard, typed) pairs.
pub fn own_words(cfg: &Config) -> Vec<(String, String)> {
    cfg.words.iter().filter_map(|w| w.split_once('=')).map(|(a, b)| (a.trim().to_string(), b.trim().to_string())).collect()
}
