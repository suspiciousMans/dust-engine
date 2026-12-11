//! "Made with Dust Engine" startup splash.
//!
//! Resolution independent: draws into any [`PixelCanvas`] (designed at 320x180).
//! A cloud of dust motes drifts in and settles into the Dust mark (a ring around a
//! "D"), the wordmark is revealed by a light sweep, then everything fades out.
//! Any key or button skips it. Total length is [`Splash::DURATION`] seconds.
//!
//! ```ignore
//! let mut splash = Splash::new();
//! // each frame:
//! splash.update(dt, any_input_pressed);
//! if splash.done() { /* go to the title screen */ }
//! splash.draw(&mut canvas);
//! ```

use crate::pixel::{BlendMode, Color, PixelCanvas};

const BG: Color = [9, 8, 14, 255];
const DUST: Color = [214, 178, 112, 255];
const DUST_HI: Color = [250, 232, 186, 255];
const DUST_LO: Color = [120, 92, 62, 255];
const COOL: Color = [96, 150, 170, 255];

const T_START: f32 = 0.15;
const T_SETTLED: f32 = 1.45;
const T_WORD: f32 = 1.25;
const T_HOLD_END: f32 = 2.45;

pub struct Splash {
    t: f32,
    skipped: bool,
    motes: Vec<Mote>,
    ambient: Vec<(f32, f32, f32, f32)>,
}

struct Mote {
    sx: f32,
    sy: f32,
    tx: i32,
    ty: i32,
    delay: f32,
    swirl: f32,
}

fn hash(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E37_79B1) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x & 0xFFFF) as f32 / 65535.0
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let f = |i: usize| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t) as u8;
    [f(0), f(1), f(2), 255]
}

/// Pixels of the mark in a 44x44 box: a ring with a bold "D" inside.
fn mark_pixels() -> Vec<(i32, i32)> {
    let mut s = PixelCanvas::new(44, 44);
    s.clear([0, 0, 0, 255]);
    s.circle(22, 22, 21, [255; 4]);
    s.circle(22, 22, 20, [255; 4]);
    // "D" at 3x: 15 x 21
    s.text_scaled(22 - 7, 22 - 10, "D", [255; 4], 3);
    let mut v = Vec::new();
    for y in 0..44 {
        for x in 0..44 {
            if s.get(x, y).map_or(false, |c| c[0] > 128) {
                v.push((x, y));
            }
        }
    }
    v
}

impl Splash {
    /// Seconds from start to fully faded out.
    pub const DURATION: f32 = 2.95;

    pub fn new() -> Self {
        let pts = mark_pixels();
        let motes = pts
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| {
                let i = i as u32 * 7;
                let a = hash(i) * std::f32::consts::TAU;
                let r = 90.0 + hash(i + 1) * 150.0;
                Mote {
                    sx: 160.0 + a.cos() * r * 1.4,
                    sy: 90.0 + a.sin() * r * 0.8,
                    tx: x - 22,
                    ty: y - 22,
                    delay: hash(i + 2) * 0.55,
                    swirl: (hash(i + 3) - 0.5) * 2.0,
                }
            })
            .collect();
        let ambient = (0..90u32)
            .map(|i| (hash(i * 5 + 100) * 320.0, hash(i * 5 + 101) * 180.0, 0.3 + hash(i * 5 + 102) * 0.7, hash(i * 5 + 103)))
            .collect();
        Self { t: 0.0, skipped: false, motes, ambient }
    }

    pub fn update(&mut self, dt: f32, skip: bool) {
        self.t += dt;
        if skip && self.t > 0.1 {
            self.skipped = true;
        }
    }

    pub fn done(&self) -> bool {
        self.skipped || self.t >= Self::DURATION
    }

    pub fn time(&self) -> f32 {
        self.t
    }

    /// Jump to a time (previews and tests).
    pub fn seek(&mut self, t: f32) {
        self.t = t;
    }

    pub fn draw(&self, c: &mut PixelCanvas) {
        let (w, h) = (c.width(), c.height());
        c.blend = BlendMode::Replace;
        c.clear(BG);
        // Letterbox-safe: lay out around the canvas centre in 320x180 units.
        let (cx, cy) = (w / 2, h / 2 - 10);
        let t = self.t;
        let fade = 1.0 - smooth((t - T_HOLD_END) / (Self::DURATION - T_HOLD_END));
        let dim = |col: Color, a: f32| mix(BG, col, a * fade);

        c.blend = BlendMode::Replace;
        // ambient drifting dust
        for &(x, y, depth, ph) in &self.ambient {
            let px = (x + t * (6.0 + 10.0 * depth) + ph * 40.0).rem_euclid(w as f32);
            let py = (y - t * 3.0 * depth + (t * 1.3 + ph * 6.0).sin() * 3.0).rem_euclid(h as f32);
            let a = (0.12 + 0.28 * depth) * smooth(t / 0.5);
            c.set(px as i32, py as i32, dim(DUST_LO, a * 2.0));
        }

        // soft glow behind the mark once it settles
        let settle = smooth((t - 1.0) / 0.6);
        if settle > 0.0 {
            for r in (6..34).rev().step_by(3) {
                let a = settle * (1.0 - r as f32 / 34.0) * 0.07;
                c.blend = BlendMode::Additive;
                c.fill_circle(cx, cy, r, [(DUST[0] as f32 * a * fade) as u8, (DUST[1] as f32 * a * fade) as u8, (DUST[2] as f32 * a * fade) as u8, 255]);
            }
            c.blend = BlendMode::Replace;
        }

        // motes -> mark
        for m in &self.motes {
            let p = smooth((t - T_START - m.delay) / (T_SETTLED - T_START - 0.55));
            if t < T_START {
                continue;
            }
            // curved path: swirl offset that vanishes on arrival
            let ang = (1.0 - p) * m.swirl * 1.6;
            let (dx, dy) = (m.sx - (cx as f32), m.sy - (cy as f32));
            let (s, co) = ang.sin_cos();
            let (rx, ry) = (dx * co - dy * s, dx * s + dy * co);
            let x = cx as f32 + m.tx as f32 + (rx - m.tx as f32) * (1.0 - p);
            let y = cy as f32 + m.ty as f32 + (ry - m.ty as f32) * (1.0 - p);
            // hot while travelling, warm once home; a shimmer wave passes over the mark
            let wave = ((t - T_SETTLED) * 40.0 - (m.tx + m.ty) as f32).abs();
            let flash = if t > T_SETTLED { (1.0 - wave / 14.0).max(0.0) } else { 0.0 };
            let travel = (1.0 - p).powf(0.7);
            let col = mix(mix(DUST, DUST_HI, travel * 0.8), DUST_HI, flash);
            let a = (0.25 + 0.75 * p.max(0.15)) * fade;
            c.set(x.round() as i32, y.round() as i32, mix(BG, col, a));
            if travel > 0.35 {
                // short trail toward where it came from
                let tx = x + (rx - m.tx as f32) * 0.03;
                let ty = y + (ry - m.ty as f32) * 0.03;
                c.set(tx.round() as i32, ty.round() as i32, mix(BG, DUST_LO, a * 0.8));
            }
        }

        // wordmark: DUST ENGINE with a sweeping highlight
        let wp = smooth((t - T_WORD) / 0.55);
        if wp > 0.0 {
            let wy = cy + 32;
            let word = "D U S T";
            let ww = PixelCanvas::text_width_scaled(word, 2);
            let wx = cx - ww / 2;
            let sweep = wx as f32 - 20.0 + (t - T_WORD) * 220.0;
            // text pixels, each lit by distance to the sweep
            let mut tmp = PixelCanvas::new(ww as u32 + 2, 16);
            tmp.clear([0, 0, 0, 255]);
            tmp.text_scaled(0, 0, word, [255; 4], 2);
            for y in 0..16 {
                for x in 0..ww + 2 {
                    if tmp.get(x, y).map_or(false, |p| p[0] > 128) {
                        let d = ((wx + x) as f32 - sweep).abs();
                        let hi = (1.0 - d / 18.0).max(0.0);
                        let reveal = if (wx + x) as f32 <= sweep + 6.0 { 1.0 } else { 0.0 };
                        let col = mix(DUST, DUST_HI, hi);
                        c.set(wx + x, wy + y, dim(col, wp * reveal));
                    }
                }
            }
            // thin rule + subtitle
            let rw = (ww as f32 * smooth((t - T_WORD - 0.1) / 0.5)) as i32;
            c.hline(cx - rw / 2, cx + rw / 2, wy + 20, dim(DUST_LO, wp));
            let sub = "E N G I N E";
            let sa = smooth((t - T_WORD - 0.35) / 0.4);
            c.text_centered(cx, wy + 25, sub, dim(COOL, sa));
        }

        // "MADE WITH" above
        let ma = smooth((t - T_WORD - 0.2) / 0.5);
        if ma > 0.0 {
            c.text_centered(cx, cy - 46 - 4, "M A D E   W I T H", dim(DUST_LO, ma * 1.4));
        }
        c.blend = BlendMode::Replace;
    }
}

impl Default for Splash {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plays_then_finishes() {
        let mut s = Splash::new();
        let mut c = PixelCanvas::new(320, 180);
        let mut n = 0;
        while !s.done() {
            s.update(1.0 / 60.0, false);
            s.draw(&mut c);
            n += 1;
            assert!(n < 600);
        }
        assert!(s.time() >= Splash::DURATION);
    }

    #[test]
    fn skip_works_and_any_size_draws() {
        let mut s = Splash::new();
        s.update(0.5, true);
        assert!(s.done());
        let mut c = PixelCanvas::new(640, 360);
        s.seek(2.0);
        s.draw(&mut c);
        let mut c2 = PixelCanvas::new(100, 60);
        s.draw(&mut c2);
    }
}

/// Engine-level startup phase: `App::run` plays this before the game gets its first
/// frame, so every Dust game shows the splash with no per-game code. Skipped when
/// the process has any `--flag` (screenshot / smoke-test / dev runs) or when the
/// `DUST_NO_SPLASH` env var is set.
pub struct Intro {
    splash: Splash,
    canvas: PixelCanvas,
    crt: Option<crate::pixel::CrtPass>,
    done: bool,
}

impl Intro {
    pub fn new() -> Self {
        let off = std::env::var_os("DUST_NO_SPLASH").is_some() || std::env::args().skip(1).any(|a| a.starts_with("--"));
        Self { splash: Splash::new(), canvas: PixelCanvas::new(320, 180), crt: None, done: off }
    }

    pub fn active(&self) -> bool {
        !self.done
    }

    /// True for events that should skip the splash (and not reach the game while it plays).
    pub fn is_skip_event(e: &sdl2::event::Event) -> bool {
        use sdl2::event::Event::*;
        matches!(e, KeyDown { .. } | MouseButtonDown { .. } | ControllerButtonDown { .. } | JoyButtonDown { .. } | FingerDown { .. })
    }

    pub fn skip(&mut self) {
        self.splash.update(0.0, true);
    }

    /// Advance and draw one frame. Returns false once finished (game takes over).
    pub fn frame(&mut self, ctx: &mut crate::app::Context, dt: f32) -> bool {
        if self.done {
            return false;
        }
        self.splash.update(dt.min(0.1), false);
        if self.splash.done() {
            self.done = true;
            self.crt = None;
            return false;
        }
        self.splash.draw(&mut self.canvas);
        let (w, h) = ctx.drawable_size();
        let gl = ctx.gl();
        if self.crt.is_none() {
            self.crt = crate::pixel::CrtPass::new(gl, 320, 180).ok();
        }
        if let Some(crt) = &mut self.crt {
            let p = crate::pixel::CrtParams {
                time: self.splash.time(),
                scanline: 0.25,
                curvature: 0.0,
                bloom: 0.5,
                vignette: 0.35,
                noise: 0.02,
                flicker: 0.0,
                mask: 0.0,
                persistence: 0.0,
                ..Default::default()
            };
            crt.update(gl, &self.canvas, dt, p.persistence);
            crt.present(gl, w, h, &p);
        } else {
            self.done = true;
            return false;
        }
        true
    }
}

impl Default for Intro {
    fn default() -> Self {
        Self::new()
    }
}
