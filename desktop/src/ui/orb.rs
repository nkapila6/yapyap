//! The voice orb from the Android app, drawn the same way on the desktop: a disc in your colour that breathes while
//! idle, moves with your voice while listening (in one of five styles), and traces a ring while the model loads.
//!
//! It draws into a plain pixel buffer, so every system shows exactly the same picture: each window only copies the
//! pixels to the screen. Shapes are worked out per pixel from their distance to the edge, which gives smooth edges
//! without a graphics library.

#![cfg_attr(not(any(target_os = "macos", windows, target_os = "linux")), allow(dead_code))]

use std::f32::consts::TAU;

/// What the orb is doing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Loading,
    Listening,
    Finishing,
}

/// How the orb moves while it listens, as on the phone.
pub const STYLES: [&str; 5] = ["aura", "bars", "rings", "orbit", "calm"];

/// Premultiplied pixels, 0xAARRGGBB, rows top to bottom: what Windows, macOS and X11 all take as they are.
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

type Rgb = (u8, u8, u8);

impl Canvas {
    pub fn new(w: usize, h: usize) -> Canvas {
        Canvas { w, h, px: vec![0; w * h] }
    }

    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn fill(&mut self, c: u32) {
        self.px.fill(c);
    }

    /// Lays `color` at `a` (0 to 1) over the pixel.
    fn blend(&mut self, x: usize, y: usize, (r, g, b): Rgb, a: f32) {
        if a <= 0.002 {
            return;
        }
        let a = a.min(1.0);
        let d = &mut self.px[y * self.w + x];
        let k = 1.0 - a;
        let ch = |s: u32, sh: u32, src: u8| -> u32 {
            let dst = ((s >> sh) & 0xFF) as f32;
            ((src as f32 * a + dst * k).round() as u32).min(255) << sh
        };
        let da = ((*d >> 24) & 0xFF) as f32;
        let na = ((255.0 * a + da * k).round() as u32).min(255);
        *d = na << 24 | ch(*d, 16, r) | ch(*d, 8, g) | ch(*d, 0, b);
    }

    /// Runs `cover(x, y)` (how much of the pixel the shape covers, 0 to 1) over a box and blends `color` by it.
    fn shade(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, color: Rgb, alpha: f32, cover: impl Fn(f32, f32) -> f32) {
        if alpha <= 0.002 {
            return;
        }
        let (xa, ya) = (x0.floor().max(0.0) as usize, y0.floor().max(0.0) as usize);
        let (xb, yb) = ((x1.ceil().max(0.0) as usize).min(self.w), (y1.ceil().max(0.0) as usize).min(self.h));
        for y in ya..yb {
            for x in xa..xb {
                let c = cover(x as f32 + 0.5, y as f32 + 0.5);
                if c > 0.0 {
                    self.blend(x, y, color, c.min(1.0) * alpha);
                }
            }
        }
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, color: Rgb, alpha: f32) {
        self.shade(cx - r - 1.0, cy - r - 1.0, cx + r + 1.0, cy + r + 1.0, color, alpha, |x, y| {
            (r - ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() + 0.5).clamp(0.0, 1.0)
        });
    }

    /// A shape whose edge is `radius(angle)` from the centre, filled, or stroked `width` wide when width > 0.
    fn radial(&mut self, cx: f32, cy: f32, max: f32, width: f32, color: Rgb, alpha: f32, radius: impl Fn(f32) -> f32) {
        let m = max + width + 1.0;
        self.shade(cx - m, cy - m, cx + m, cy + m, color, alpha, |x, y| {
            let (dx, dy) = (x - cx, y - cy);
            let d = (dx * dx + dy * dy).sqrt();
            let r = radius(dy.atan2(dx));
            if width > 0.0 { width / 2.0 - (d - r).abs() + 0.5 } else { r - d + 0.5 }.clamp(0.0, 1.0)
        });
    }

    /// A line with round ends.
    pub fn line(&mut self, (x0, y0): (f32, f32), (x1, y1): (f32, f32), width: f32, color: Rgb, alpha: f32) {
        let hw = width / 2.0;
        let (ex, ey) = (x1 - x0, y1 - y0);
        let len2 = (ex * ex + ey * ey).max(1e-6);
        self.shade(x0.min(x1) - hw - 1.0, y0.min(y1) - hw - 1.0, x0.max(x1) + hw + 1.0, y0.max(y1) + hw + 1.0, color,
            alpha, |x, y| {
                let t = (((x - x0) * ex + (y - y0) * ey) / len2).clamp(0.0, 1.0);
                let d = ((x - x0 - ex * t).powi(2) + (y - y0 - ey * t).powi(2)).sqrt();
                (hw - d + 0.5).clamp(0.0, 1.0)
            });
    }

    /// Part of a circle's outline, from `start` for `sweep` radians, with round ends.
    fn arc(&mut self, cx: f32, cy: f32, r: f32, start: f32, sweep: f32, width: f32, color: Rgb, alpha: f32) {
        let hw = width / 2.0;
        let ends = [(cx + r * start.cos(), cy + r * start.sin()), (cx + r * (start + sweep).cos(), cy + r * (start + sweep).sin())];
        let m = r + hw + 1.0;
        self.shade(cx - m, cy - m, cx + m, cy + m, color, alpha, |x, y| {
            let (dx, dy) = (x - cx, y - cy);
            let a = (dy.atan2(dx) - start).rem_euclid(TAU);
            let d = if a <= sweep {
                ((dx * dx + dy * dy).sqrt() - r).abs()
            } else {
                ends.iter().map(|(ex, ey)| ((x - ex).powi(2) + (y - ey).powi(2)).sqrt()).fold(f32::MAX, f32::min)
            };
            (hw - d + 0.5).clamp(0.0, 1.0)
        });
    }

    /// A rectangle with round corners (the card).
    #[cfg_attr(not(any(windows, test)), allow(dead_code))]
    pub fn rounded(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, radius: f32, color: Rgb, alpha: f32) {
        self.shade(x0, y0, x1, y1, color, alpha, |x, y| {
            let qx = (x0 + radius - x).max(x - (x1 - radius)).max(0.0);
            let qy = (y0 + radius - y).max(y - (y1 - radius)).max(0.0);
            let outside = (qx * qx + qy * qy).sqrt() - radius;
            let inside = (x - x0).min(x1 - x).min(y - y0).min(y1 - y);
            (if qx > 0.0 && qy > 0.0 { -outside } else { inside } + 0.5).clamp(0.0, 1.0)
        });
    }
}

fn mix((r, g, b): Rgb, (r2, g2, b2): Rgb, k: f32) -> Rgb {
    let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * k).round() as u8;
    (m(r, r2), m(g, g2), m(b, b2))
}

const WHITE: Rgb = (255, 255, 255);

/// The orb's state from frame to frame: the voice eased in with a spring, and states blended over a moment.
pub struct Orb {
    pub style: usize,
    base: Rgb,
    dark: Rgb,
    light: Rgb,
    phase: Phase,
    heard: f32,
    shown: f32,
    speed: f32,
    listen: f32,
    spin: f32,
    t: f32,
}

impl Orb {
    pub fn new(color: Rgb, style: &str) -> Orb {
        Orb {
            style: STYLES.iter().position(|s| s.eq_ignore_ascii_case(style)).unwrap_or(0),
            base: color,
            dark: mix(color, (0, 0, 0), 0.2),
            light: mix(color, WHITE, 0.25),
            phase: Phase::Loading,
            heard: 0.0,
            shown: 0.0,
            speed: 0.0,
            listen: 0.0,
            spin: 0.0,
            t: 0.0,
        }
    }

    pub fn set_phase(&mut self, p: Phase) {
        if p != Phase::Listening {
            self.heard = 0.0;
        }
        self.phase = p;
    }

    /// The microphone level as yapyap measures it (the RMS times 8, at most 1).
    pub fn level(&mut self, level: f32) {
        let rms = (level / 8.0).max(0.0);
        self.heard = self.heard.max(((rms.sqrt() - 0.06) * 3.0).clamp(0.0, 1.0));
    }

    /// Moves time on by `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        let frames = dt / 0.016; // the spring was tuned at 60 frames a second
        self.t += dt;
        self.speed += (self.heard - self.shown) * 0.2 * frames.min(2.0);
        self.speed *= 0.7f32.powf(frames);
        self.shown = (self.shown + self.speed * frames.min(2.0)).clamp(0.0, 1.15);
        self.heard *= 0.94f32.powf(frames);
        let target = if self.phase == Phase::Listening { 1.0 } else { 0.0 };
        self.listen += (target - self.listen) * (dt * 9.0).min(1.0);
        self.spin += dt * (0.5 + self.listen * (0.6 + 1.8 * self.shown));
    }

    /// Draws the orb with a disc of radius `core`, centred at (cx, cy); it reaches out to about 1.6 times that.
    pub fn draw(&self, c: &mut Canvas, cx: f32, cy: f32, core: f32) {
        let t = self.t;
        let scale = match self.phase {
            Phase::Finishing => 0.94 + 0.03 * (t * TAU * 1.6).sin(),
            _ => 1.0,
        };
        let r = core * scale * (1.0 + 0.06 * self.shown * self.listen);
        let idle = (1.0 - self.listen) * if self.phase == Phase::Loading { 0.0 } else { 1.0 };
        match self.style {
            1 => self.bars(c, cx, cy, r, core),
            2 => self.rings(c, cx, cy, r, core, idle),
            3 => self.orbit(c, cx, cy, r, core, idle),
            4 => self.calm(c, cx, cy, r),
            _ => self.aura(c, cx, cy, r, idle),
        }
        let disc = if self.phase == Phase::Finishing { self.dark } else { mix(self.base, self.dark, self.listen) };
        c.circle(cx, cy, r, disc, 1.0);
        if self.phase == Phase::Loading {
            // A bright arc running round the disc while the model loads.
            c.arc(cx, cy, r * 1.18, (t * 300.0).to_radians() % TAU, 100f32.to_radians(), core / 9.0, self.base, 1.0);
        }
        // The sound bars from the logo, in white.
        let s = r * 1.1 / 24.0;
        for (x, y0, y1) in [(4.4, 10.6, 13.4), (8.2, 8.2, 15.8), (12.0, 5.8, 18.2), (15.8, 9.0, 15.0), (19.6, 10.6, 13.4)] {
            let px = cx + (x - 12.0) * s;
            c.line((px, cy + (y0 - 12.0) * s), (px, cy + (y1 - 12.0) * s), 2.3 * s, WHITE, 1.0);
        }
    }

    /// Two ripples moving out, and two thin layers of glow that breathe with the voice and turn slowly.
    fn aura(&self, c: &mut Canvas, cx: f32, cy: f32, r: f32, idle: f32) {
        let (t, l) = (self.t, self.listen);
        if l > 0.01 {
            let v = self.shown.min(1.0);
            for i in 0..2 {
                let k = (t / 1.6 + i as f32 * 0.5) % 1.0;
                c.circle(cx, cy, r * (1.04 + k * (0.28 + 0.2 * v)), self.base, l * (1.0 - k).powi(2) * (60.0 + 90.0 * v) / 255.0);
            }
            for layer in [1.0f32, 0.0] {
                let dir = if layer == 0.0 { 1.0 } else { -1.0 };
                let ph = t * if layer == 0.0 { 1.3 } else { 1.7 } * dir;
                let grow = 1.06 + layer * 0.06 + v * (0.1 + layer * 0.07);
                let amp = 0.012 + v * 0.035;
                let color = if layer == 0.0 { self.light } else { self.base };
                let alpha = l * if layer == 0.0 { 130.0 } else { 70.0 } / 255.0;
                c.radial(cx, cy, r * (grow + amp), 0.0, color, alpha, |a| {
                    r * (grow + amp * (0.6 * (3.0 * a + ph).sin() + 0.4 * (5.0 * a - ph * 1.4).sin()))
                });
            }
        }
        self.halo(c, cx, cy, r, idle);
    }

    /// Sound bars all round the disc: a slow ripple while idle, jumping with the voice.
    fn bars(&self, c: &mut Canvas, cx: f32, cy: f32, r: f32, core: f32) {
        let (t, l, s) = (self.t, self.listen, self.shown);
        let n = 44;
        let from = r * 1.16;
        for i in 0..n {
            let fi = i as f32;
            let a = TAU * fi / n as f32 + t * 0.12;
            let noise = 0.5 + 0.5 * (t * 7.3 + fi * 1.71).sin() * (t * 3.1 + fi * 0.63).sin();
            let rest = 0.07 + 0.05 * (0.5 + 0.5 * (a * 3.0 - t * 2.2).sin());
            let len = core * (rest * (1.0 - l) + l * (0.05 + s * (0.08 + 0.26 * noise)));
            let (ca, sa) = (a.cos(), a.sin());
            c.line((cx + from * ca, cy + from * sa), (cx + (from + len) * ca, cy + (from + len) * sa),
                (core * 0.075).max(1.5), self.base, (120.0 + 120.0 * l) / 255.0);
        }
    }

    /// Three thin rings that wave like a sound wave bent into a circle.
    fn rings(&self, c: &mut Canvas, cx: f32, cy: f32, r: f32, core: f32, idle: f32) {
        let (t, l, s) = (self.t, self.listen, self.shown);
        for k in 0..3 {
            let fk = k as f32;
            let m = 4.0 + fk * 2.0;
            let dir = if k % 2 == 0 { 1.0 } else { -1.0 };
            let breathe = 0.02 * (t * 1.8 + fk).sin();
            let amp = core * (0.012 + l * s * (0.11 - fk * 0.025));
            let base = r * (1.12 + fk * 0.1 + breathe * idle + l * s * 0.05 * fk);
            c.radial(cx, cy, base + amp, (core * 0.05).max(1.2), self.base, (190.0 - fk * 55.0) * (0.45 + 0.55 * l) / 255.0,
                |a| base + amp * ((m * a + dir * t * (2.2 + fk)).sin() * 0.7 + ((m + 3.0) * a - dir * t * 3.7).sin() * 0.3));
        }
    }

    /// Small dots circling the disc; talking throws them wider and spins them faster.
    fn orbit(&self, c: &mut Canvas, cx: f32, cy: f32, r: f32, core: f32, idle: f32) {
        let (t, l, s) = (self.t, self.listen, self.shown);
        for i in 0..16 {
            let fi = i as f32;
            let lane = ((i * 37) % 10) as f32 / 10.0;
            let speed = 0.6 + 0.5 * ((i * 7) % 4) as f32 / 3.0;
            let a = self.spin * speed * if i % 2 == 0 { 1.0 } else { 0.8 } + fi * 2.399;
            let rr = r * (1.2 + 0.12 * lane + l * s * (0.08 + 0.14 * (0.5 + 0.5 * (t * 3.0 + fi).sin())));
            let size = core * (0.035 + 0.035 * ((i * 13) % 5) as f32 / 4.0) * (1.0 + l * s * 0.8);
            c.circle(cx + rr * a.cos(), cy + rr * a.sin(), size, self.base, (110.0 + 120.0 * l - 50.0 * lane) / 255.0);
        }
        self.halo(c, cx, cy, r, idle * 0.6);
    }

    /// Just a glow that swells with the voice: the quiet choice.
    fn calm(&self, c: &mut Canvas, cx: f32, cy: f32, r: f32) {
        let v = self.listen * self.shown.min(1.0);
        c.circle(cx, cy, r * (1.3 + 0.45 * v), self.light, (30.0 + 40.0 * self.listen) / 255.0);
        c.circle(cx, cy, r * (1.14 + 0.22 * v), self.base, (40.0 + 50.0 * self.listen) / 255.0);
    }

    /// The faint ring that breathes with the disc while idle.
    fn halo(&self, c: &mut Canvas, cx: f32, cy: f32, r: f32, idle: f32) {
        if idle > 0.01 {
            let breathe = 1.0 + 0.035 * (self.t * TAU / 3.6).sin();
            c.circle(cx, cy, r * 1.16 * breathe, self.base, 38.0 / 255.0 * idle);
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_style_draws_inside_its_box_and_lights_the_centre() {
        for style in STYLES {
            let mut orb = Orb::new((226, 75, 74), style);
            orb.set_phase(Phase::Listening);
            for _ in 0..30 {
                orb.level(0.6);
                orb.step(0.016);
            }
            let mut c = Canvas::new(80, 80);
            orb.draw(&mut c, 40.0, 40.0, 24.0);
            assert_eq!(c.px[0], 0, "{style} reached the corner");
            assert_eq!(c.px[40 * 80 + 30] >> 24, 255, "{style} left the disc see-through");
        }
    }

    #[test]
    fn the_card_has_round_corners() {
        let mut c = Canvas::new(40, 40);
        c.rounded(0.0, 0.0, 40.0, 40.0, 12.0, (24, 24, 29), 1.0);
        assert_eq!(c.px[0] >> 24, 0);
        assert_eq!(c.px[20 * 40 + 20] >> 24, 255);
        assert_eq!(c.px[20 * 40] >> 24, 255);
    }
}

#[cfg(test)]
mod sheet {
    use super::*;

    /// `ORB_SHEET=file cargo test sheet -- --ignored` writes every style, idle-ish, loud and loading, as raw RGBA.
    #[test]
    #[ignore]
    fn sheet() {
        let Some(path) = std::env::var_os("ORB_SHEET") else { return };
        let (cell, n) = (160usize, STYLES.len());
        let mut out = Canvas::new(cell * 4, cell * n);
        out.fill(0xFF18_181D);
        for (row, style) in STYLES.iter().enumerate() {
            for col in 0..4 {
                let mut orb = Orb::new((226, 75, 74), style);
                orb.set_phase(if col == 3 { Phase::Loading } else { Phase::Listening });
                for i in 0..90 {
                    orb.level([0.0, 0.15, 0.6, 0.0][col] * (1.0 + 0.3 * (i as f32 * 0.7).sin()));
                    orb.step(0.016);
                }
                let mut c = Canvas::new(cell, cell);
                orb.draw(&mut c, 80.0, 80.0, 40.0);
                for y in 0..cell {
                    for x in 0..cell {
                        let p = c.px[y * cell + x];
                        let a = (p >> 24) as f32 / 255.0;
                        let col_rgb = (((p >> 16) & 255) as u8, ((p >> 8) & 255) as u8, (p & 255) as u8);
                        // un-premultiply for blend
                        if a > 0.0 {
                            let u = |v: u8| ((v as f32 / a).min(255.0)) as u8;
                            out.blend(col * cell + x, row * cell + y, (u(col_rgb.0), u(col_rgb.1), u(col_rgb.2)), a);
                        }
                    }
                }
            }
        }
        let bytes: Vec<u8> = out.px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]).collect();
        std::fs::write(path, bytes).unwrap();
    }
}
