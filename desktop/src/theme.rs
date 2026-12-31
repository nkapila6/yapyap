//! The look, shared with the Android app: one accent colour picked from the same six, on the same near-black, and a
//! waveform drawn with braille dots so it moves smoothly in any terminal and in the floating card.

use std::sync::OnceLock;

/// The colours to pick from, by name, as in the Android app.
pub const COLORS: [(&str, (u8, u8, u8)); 6] = [
    ("coral", (0xE2, 0x4B, 0x4A)),
    ("violet", (0x7C, 0x5C, 0xFF)),
    ("teal", (0x13, 0xA8, 0x9E)),
    ("blue", (0x3B, 0x82, 0xF6)),
    ("amber", (0xF5, 0x9E, 0x0B)),
    ("graphite", (0x6B, 0x72, 0x80)),
];

/// The background of the floating card: the app's near-black.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const BG: (u8, u8, u8) = (0x18, 0x18, 0x1D);
/// Words, and the quieter grey for hints.
pub const INK: (u8, u8, u8) = (0xF2, 0xF2, 0xF5);
pub const FAINT: (u8, u8, u8) = (0x7D, 0x7D, 0x87);

/// The colour for a name in the config; coral for anything else.
pub fn named(name: &str) -> (u8, u8, u8) {
    COLORS.iter().find(|(n, _)| n.eq_ignore_ascii_case(name.trim())).map_or(COLORS[0].1, |c| c.1)
}

/// The picked accent, read from the config once per run.
pub fn accent() -> (u8, u8, u8) {
    static A: OnceLock<(u8, u8, u8)> = OnceLock::new();
    *A.get_or_init(|| crate::config::Config::load().map(|c| named(&c.color)).unwrap_or(COLORS[0].1))
}

/// How the orb moves, read from the config once per run.
#[cfg_attr(not(any(target_os = "macos", windows, target_os = "linux")), allow(dead_code))]
pub fn orb_style() -> String {
    static S: OnceLock<String> = OnceLock::new();
    S.get_or_init(|| crate::config::Config::load().map(|c| c.orb).unwrap_or_else(|_| "aura".into())).clone()
}

/// The accent mixed `k` (0 to 1) toward black: for dim states, such as the off beat of the pulsing dot.
pub fn darker(c: (u8, u8, u8), k: f32) -> (u8, u8, u8) {
    let f = |v: u8| (v as f32 * (1.0 - k)) as u8;
    (f(c.0), f(c.1), f(c.2))
}

/// True colour in a terminal.
pub fn fg((r, g, b): (u8, u8, u8)) -> String {
    format!("\x1b[38;2;{r};{g};{b}m")
}

pub fn ansi() -> String {
    fg(accent())
}

/// A waveform of `levels` (each 0 to 1, oldest first) in `rows` lines of braille, mirrored around the middle so it
/// reads as a sound wave. Each character holds two samples side by side and four dots up and down; silence is a thin
/// line through the middle, so the wave never disappears.
pub fn wave(levels: &[f32], rows: usize) -> Vec<String> {
    let rows = rows.max(1);
    let h = rows * 4;
    let mid = h / 2;
    let cols = levels.len().div_ceil(2);
    let mut cells = vec![vec![0u8; cols]; rows];
    // Dot bits in a braille cell, by (column, row): the left column top to bottom, then the right.
    const BIT: [[u8; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];
    for (i, &l) in levels.iter().enumerate() {
        let half = ((l.clamp(0.0, 1.0) * mid as f32).round() as usize).clamp(1, mid);
        for y in mid - half..mid + half {
            cells[y / 4][i / 2] |= BIT[i % 2][y % 4];
        }
    }
    cells.into_iter().map(|r| r.into_iter().map(|b| char::from_u32(0x2800 + b as u32).unwrap_or(' ')).collect()).collect()
}

/// A loudness from the microphone (its RMS-like level) spread out to 0..1, the way the Android orb does: speech
/// sits low on the raw scale, the square root opens it up, and the room's hum stays near zero.
pub fn spread(level: f32) -> f32 {
    ((level.max(0.0).sqrt() - 0.05) * 1.8).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_a_line_through_the_middle() {
        let w = wave(&[0.0; 4], 1);
        assert_eq!(w, vec!["⠶⠶".to_string()]);
    }

    #[test]
    fn loud_fills_the_cell() {
        let w = wave(&[1.0, 1.0], 1);
        assert_eq!(w, vec!["⣿".to_string()]);
        let two = wave(&[1.0, 1.0], 2);
        assert_eq!(two, vec!["⣿".to_string(), "⣿".to_string()]);
    }

    #[test]
    fn names_fall_back_to_coral() {
        assert_eq!(named("Teal"), (0x13, 0xA8, 0x9E));
        assert_eq!(named("pink"), COLORS[0].1);
    }
}
