//! Numbers about your dictation, as in the Android app's Stats tab: words, dictations, a streak, the last weeks,
//! languages and the hours you talk. Only counts are kept, never the words, in a small text file in the state folder.
//! `stats = false` in the config stops the counting.

use crate::theme::{self, FAINT, INK};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Typing runs about 40 words a minute, speaking about 150.
const TYPE_WPM: f64 = 40.0;
const SPEAK_WPM: f64 = 150.0;
const KEEP_DAYS: usize = 120;

#[derive(Default, Debug, PartialEq)]
pub struct Stats {
    pub words: u64,
    pub dictations: u64,
    pub longest: u64,
    /// Words per day, by day number (days since 1970, local time).
    pub days: BTreeMap<i64, u64>,
    pub langs: BTreeMap<String, u64>,
    pub hours: [u64; 24],
}

fn path() -> PathBuf {
    crate::config::state_dir().join("stats.txt")
}

/// The local day number and hour now. The offset from UTC comes from the system (`date +%z`), read once; on Windows
/// from the environment's time zone through PowerShell would be slow, so UTC is used there unless TZ_OFFSET is set.
fn now_local() -> (i64, usize) {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let local = secs + offset();
    (local.div_euclid(86_400), (local.rem_euclid(86_400) / 3600) as usize)
}

fn offset() -> i64 {
    static OFF: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *OFF.get_or_init(|| {
        if let Some(m) = std::env::var("TZ_OFFSET_MINUTES").ok().and_then(|v| v.parse::<i64>().ok()) {
            return m * 60;
        }
        let text = if cfg!(windows) {
            std::process::Command::new("tzutil").arg("/g").output().ok();
            // tzutil names the zone but not its offset; ask .NET through PowerShell only when needed.
            std::process::Command::new("powershell")
                .args(["-NoProfile", "-Command", "[int][TimeZoneInfo]::Local.GetUtcOffset([DateTime]::Now).TotalMinutes"])
                .output()
                .ok()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .and_then(|m| m.parse::<i64>().ok())
                .map(|m| format!("{}{:02}{:02}", if m < 0 { '-' } else { '+' }, m.abs() / 60, m.abs() % 60))
        } else {
            std::process::Command::new("date").arg("+%z").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        };
        text.and_then(|z| parse_offset(&z)).unwrap_or(0)
    })
}

/// "+0530" or "-0800" to seconds.
fn parse_offset(z: &str) -> Option<i64> {
    let (sign, rest) = match z.as_bytes().first()? {
        b'+' => (1, &z[1..]),
        b'-' => (-1, &z[1..]),
        _ => return None,
    };
    if rest.len() != 4 {
        return None;
    }
    let h: i64 = rest[..2].parse().ok()?;
    let m: i64 = rest[2..].parse().ok()?;
    Some(sign * (h * 3600 + m * 60))
}

impl Stats {
    pub fn load() -> Stats {
        std::fs::read_to_string(path()).map(|s| Stats::parse(&s)).unwrap_or_default()
    }

    fn parse(src: &str) -> Stats {
        let mut s = Stats::default();
        let pairs = |v: &str| -> Vec<(String, u64)> {
            v.split(',').filter_map(|p| p.rsplit_once(':')).filter_map(|(k, n)| Some((k.to_string(), n.parse().ok()?))).collect()
        };
        for line in src.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match k.trim() {
                "words" => s.words = v.trim().parse().unwrap_or(0),
                "dictations" => s.dictations = v.trim().parse().unwrap_or(0),
                "longest" => s.longest = v.trim().parse().unwrap_or(0),
                "days" => s.days = pairs(v.trim()).into_iter().filter_map(|(d, n)| Some((d.parse().ok()?, n))).collect(),
                "langs" => s.langs = pairs(v.trim()).into_iter().collect(),
                "hours" => {
                    for (i, n) in v.trim().split(',').take(24).enumerate() {
                        s.hours[i] = n.parse().unwrap_or(0);
                    }
                }
                _ => {}
            }
        }
        s
    }

    fn render(&self) -> String {
        let join = |it: Vec<String>| it.join(",");
        format!(
            "# yapyap stats: counts only, never the words\nwords = {}\ndictations = {}\nlongest = {}\ndays = {}\nlangs = {}\nhours = {}\n",
            self.words,
            self.dictations,
            self.longest,
            join(self.days.iter().map(|(d, n)| format!("{d}:{n}")).collect()),
            join(self.langs.iter().map(|(l, n)| format!("{l}:{n}")).collect()),
            join(self.hours.iter().map(u64::to_string).collect()),
        )
    }

    fn add(&mut self, text: &str, lang: &str, day: i64, hour: usize) {
        let n = text.split_whitespace().count() as u64;
        if n == 0 {
            return;
        }
        self.words += n;
        self.dictations += 1;
        self.longest = self.longest.max(n);
        *self.days.entry(day).or_default() += n;
        while self.days.len() > KEEP_DAYS {
            let first = *self.days.keys().next().unwrap();
            self.days.remove(&first);
        }
        if !lang.is_empty() {
            *self.langs.entry(lang.to_string()).or_default() += n;
        }
        self.hours[hour.min(23)] += n;
    }

    /// Days in a row with any dictation, up to today (or yesterday, if today has none yet).
    pub fn streak(&self, today: i64) -> u32 {
        let mut d = if self.days.contains_key(&today) { today } else { today - 1 };
        let mut n = 0;
        while self.days.contains_key(&d) {
            n += 1;
            d -= 1;
        }
        n
    }

    pub fn minutes_saved(&self) -> u64 {
        (self.words as f64 * (1.0 / TYPE_WPM - 1.0 / SPEAK_WPM)).round() as u64
    }
}

/// Counts one dictation. Never fails loudly: stats are a nicety.
pub fn count(cfg: &crate::config::Config, text: &str, lang: &str) {
    if !cfg.stats || text.trim().is_empty() {
        return;
    }
    let (day, hour) = now_local();
    let mut s = Stats::load();
    s.add(text, lang, day, hour);
    let p = path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(p, s.render());
}

fn milestone(words: u64) -> String {
    match words {
        0..60 => "a text message".into(),
        60..280 => "an email".into(),
        280..1500 => format!("{} emails", words / 280),
        1500..7500 => format!("a {}-page essay", words / 300),
        7500..20000 => "a short story".into(),
        20000..60000 => "a novella".into(),
        _ if words < 120_000 => "a whole novel".into(),
        _ => format!("{} novels", words / 60_000),
    }
}

fn group(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `yapyap stats`: the numbers, a streak, two weeks of bars and the hours, in the accent colour.
pub fn print() {
    let s = Stats::load();
    let (a, ink, faint, reset, bold) = (theme::ansi(), theme::fg(INK), theme::fg(FAINT), "\x1b[0m", "\x1b[1m");
    if s.dictations == 0 {
        println!("\n  {bold}No numbers yet{reset}\n  {faint}Dictate something and your words, streak and languages show up here.{reset}\n");
        return;
    }
    let (today, _) = now_local();
    let streak = s.streak(today);
    println!();
    println!("  {a}{bold}{} {} in a row{reset}", streak, if streak == 1 { "day" } else { "days" });
    // This week as dots, today last.
    let week: String = (0..7)
        .map(|i| if s.days.contains_key(&(today - 6 + i)) { format!("{a}●{reset}") } else { format!("{faint}○{reset}") })
        .collect::<Vec<_>>()
        .join(" ");
    println!("  {week}\n");
    let tile = |n: String, what: &str| format!("{ink}{bold}{n:>8}{reset} {faint}{what:<16}{reset}");
    println!("  {}{}", tile(group(s.words), "words spoken"), tile(format!("{} min", s.minutes_saved()), "saved vs typing"));
    println!("  {}{}\n", tile(group(s.dictations), "dictations"), tile(group(s.longest), "words, longest"));

    // The last 14 days, as bars six rows tall.
    let days: Vec<u64> = (0..14).map(|i| *s.days.get(&(today - 13 + i)).unwrap_or(&0)).collect();
    let max = (*days.iter().max().unwrap_or(&1)).max(1);
    println!("  {bold}Last 14 days{reset}  {faint}{} words a day on average{reset}", group(days.iter().sum::<u64>() / 14));
    const EIGHTHS: [char; 9] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let rows = 5;
    for r in (0..rows).rev() {
        let line: String = days
            .iter()
            .enumerate()
            .map(|(i, &n)| {
                let h = n as f64 / max as f64 * rows as f64 * 8.0;
                let fill = (h - r as f64 * 8.0).clamp(0.0, 8.0) as usize;
                let color = if i == 13 { a.clone() } else { theme::fg(theme::darker(theme::accent(), 0.45)) };
                format!("{color}{}{}{reset} ", EIGHTHS[fill], EIGHTHS[fill])
            })
            .collect();
        println!("  {line}");
    }
    println!("  {faint}{}today{reset}\n", " ".repeat(13 * 3 - 2));

    if s.langs.len() > 1 {
        println!("  {bold}Languages{reset}");
        let mut langs: Vec<_> = s.langs.iter().collect();
        langs.sort_by(|x, y| y.1.cmp(x.1));
        let top = *langs[0].1;
        for (l, n) in langs.iter().take(5) {
            let name = yapyap_core::langs::name(l).unwrap_or(l);
            let w = (**n as f64 / top as f64 * 24.0).round().max(1.0) as usize;
            let pct = **n * 100 / s.words.max(1);
            println!("  {ink}{name:<12}{reset} {a}{}{reset}{faint}{}{reset} {faint}{pct}%{reset}", "━".repeat(w), "━".repeat(24 - w));
        }
        println!();
    }

    let peak = (0..24).max_by_key(|&h| s.hours[h]).unwrap_or(0);
    let hours: Vec<f32> = s.hours.iter().map(|&n| n as f32 / s.hours[peak].max(1) as f32).collect();
    let spark: String = hours.iter().map(|&v| EIGHTHS[((v * 8.0).round() as usize).min(8)]).collect();
    let ampm = |h: usize| match h {
        0 => "12 am".to_string(),
        12 => "12 pm".to_string(),
        h if h < 12 => format!("{h} am"),
        h => format!("{} pm", h - 12),
    };
    println!("  {bold}When you talk{reset}  {faint}most around {}{reset}", ampm(peak));
    println!("  {a}{spark}{reset}");
    println!("  {faint}0     6     12    18   {reset}\n");
    println!("  {faint}So far you've said about{reset} {bold}{}{reset}\n", milestone(s.words));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_round_trip() {
        let mut s = Stats::default();
        s.add("one two three", "en", 100, 9);
        s.add("चार पाँच", "hi", 101, 21);
        let back = Stats::parse(&s.render());
        assert_eq!(back, s);
        assert_eq!(back.words, 5);
        assert_eq!(back.longest, 3);
        assert_eq!(back.streak(101), 2);
        assert_eq!(back.streak(103), 0);
    }

    #[test]
    fn offsets() {
        assert_eq!(parse_offset("+0530"), Some(19800));
        assert_eq!(parse_offset("-0800"), Some(-28800));
        assert_eq!(parse_offset("Z"), None);
    }
}
