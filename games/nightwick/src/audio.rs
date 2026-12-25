//! Procedural sound: wind over rooftops, a music-box tune per street, the
//! small glass chime of a lamp catching. Everything is synthesised here so
//! the game ships with no audio files. The synth is pure and tested.

use dust_engine::audio::AudioContext;

pub const RATE: u32 = 22_050;
const TAU: f32 = std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Step,
    Jump,
    Land,
    Bounce,
    WallJump,
    Glide,
    Light,
    Spark,
    Dissolve,
    Hurt,
    Gutter,
    Evening,
    Oil,
    Lever,
    Door,
    Gate,
    Note,
    Blip,
    Select,
    Confirm,
    Deny,
    Snuff,
    BossWin,
    Chase,
    Dawn,
    Taper,
}

const ALL: [Sfx; 26] = [
    Sfx::Step,
    Sfx::Jump,
    Sfx::Land,
    Sfx::Bounce,
    Sfx::WallJump,
    Sfx::Glide,
    Sfx::Light,
    Sfx::Spark,
    Sfx::Dissolve,
    Sfx::Hurt,
    Sfx::Gutter,
    Sfx::Evening,
    Sfx::Oil,
    Sfx::Lever,
    Sfx::Door,
    Sfx::Gate,
    Sfx::Note,
    Sfx::Blip,
    Sfx::Select,
    Sfx::Confirm,
    Sfx::Deny,
    Sfx::Snuff,
    Sfx::BossWin,
    Sfx::Chase,
    Sfx::Dawn,
    Sfx::Taper,
];

fn noise(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed as f32 / u32::MAX as f32) * 2.0 - 1.0
}

fn env(i: usize, n: usize, attack: f32, release_pow: f32) -> f32 {
    let t = i as f32 / n.max(1) as f32;
    let a = (t / attack.max(1e-4)).min(1.0);
    a * (1.0 - t).max(0.0).powf(release_pow)
}

fn tone(freq: f32, secs: f32, vol: f32, decay: f32) -> Vec<f32> {
    let n = (secs * RATE as f32) as usize;
    (0..n).map(|i| (i as f32 / RATE as f32 * freq * TAU).sin() * vol * env(i, n, 0.02, decay)).collect()
}

/// A glassy music-box note: sine plus quick-dying partials.
fn bell(freq: f32, secs: f32, vol: f32) -> Vec<f32> {
    let n = (secs * RATE as f32) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let a = (-t * 3.2).exp();
            ((t * freq * TAU).sin() * 0.6 + (t * freq * 2.0 * TAU).sin() * 0.22 * (-t * 6.0).exp() + (t * freq * 3.01 * TAU).sin() * 0.12 * (-t * 9.0).exp()) * vol * a * (1.0 - (-(t * 400.0)).exp())
        })
        .collect()
}

fn mix(into: &mut Vec<f32>, from: &[f32], at: usize) {
    if into.len() < at + from.len() {
        into.resize(at + from.len(), 0.0);
    }
    for (i, s) in from.iter().enumerate() {
        into[at + i] += s;
    }
}

fn make_loop(mut v: Vec<f32>, fade: usize) -> Vec<f32> {
    let n = v.len();
    let fade = fade.min(n / 2);
    for i in 0..fade {
        let t = i as f32 / fade as f32;
        let tail = v[n - fade + i];
        v[i] = v[i] * t + tail * (1.0 - t);
    }
    v.truncate(n - fade);
    v
}

/// Night wind over roofs: low-passed noise with gusts, seamless.
pub fn wind() -> Vec<f32> {
    let n = 6 * RATE as usize;
    let mut s = 0x9E37_79B9u32;
    let (mut a, mut b) = (0.0, 0.0);
    let raw: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            a += (noise(&mut s) - a) * 0.05;
            b += (a - b) * 0.07;
            let gust = 0.55 + 0.3 * (t * 0.9).sin() + 0.15 * (t * 2.3).sin();
            b * 3.2 * gust
        })
        .collect();
    make_loop(raw, 3000)
}

/// The sound of a lit street: a warm drone that swells as the lamps do. Seamless.
pub fn lamp_hum() -> Vec<f32> {
    let n = 2 * RATE as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            ((t * 110.0 * TAU).sin() * 0.5 + (t * 165.0 * TAU).sin() * 0.25 + (t * 220.0 * TAU).sin() * 0.15) * 0.35
        })
        .collect()
}

struct Tune {
    root: f32,
    /// (semitone offset, minor?)
    chords: [(i32, bool); 4],
    bpm: f32,
    density: f32,
    seed: u32,
}

fn tune(level: usize) -> Tune {
    match level {
        0 => Tune { root: 110.0, chords: [(0, true), (8, false), (3, false), (10, false)], bpm: 78.0, density: 0.55, seed: 11 },
        1 => Tune { root: 123.47, chords: [(0, true), (5, true), (3, false), (7, true)], bpm: 84.0, density: 0.6, seed: 23 },
        2 => Tune { root: 98.0, chords: [(0, true), (1, false), (0, true), (10, false)], bpm: 72.0, density: 0.45, seed: 37 },
        3 => Tune { root: 110.0, chords: [(0, true), (7, true), (8, false), (5, false)], bpm: 66.0, density: 0.5, seed: 41 },
        4 => Tune { root: 130.81, chords: [(0, true), (3, false), (8, false), (7, false)], bpm: 92.0, density: 0.75, seed: 53 },
        5 => Tune { root: 116.54, chords: [(0, true), (8, false), (10, false), (5, true)], bpm: 60.0, density: 0.4, seed: 67 },
        _ => Tune { root: 98.0, chords: [(0, true), (8, false), (3, false), (10, false)], bpm: 70.0, density: 0.6, seed: 79 },
    }
}

fn hz(root: f32, semis: i32) -> f32 {
    root * 2f32.powf(semis as f32 / 12.0)
}

/// A slow pad: sine triads, the chord changing each bar. 8 bars, seamless.
pub fn pad(level: usize) -> Vec<f32> {
    let t = tune(level);
    let beat = 60.0 / t.bpm;
    let bar = beat * 4.0;
    let total = (bar * 8.0 * RATE as f32) as usize;
    let mut out = vec![0.0f32; total];
    for b in 0..8 {
        let (off, minor) = t.chords[b % 4];
        let notes = [off, off + if minor { 3 } else { 4 }, off + 7];
        let start = (b as f32 * bar * RATE as f32) as usize;
        let len = (bar * RATE as f32) as usize;
        for (k, st) in notes.iter().enumerate() {
            let f = hz(t.root, *st);
            for i in 0..len {
                let tt = i as f32 / RATE as f32;
                let swell = (i as f32 / len as f32 * std::f32::consts::PI).sin().powf(0.6);
                let wob = 1.0 + 0.01 * (tt * 4.5 + k as f32).sin();
                let v = ((tt * f * wob * TAU).sin() + (tt * f * 1.003 * 2.0 * TAU).sin() * 0.25) * 0.045 * swell;
                if start + i < total {
                    out[start + i] += v;
                }
            }
        }
        // A low root under it.
        let f = hz(t.root / 2.0, off);
        for i in 0..len {
            let tt = i as f32 / RATE as f32;
            let swell = (i as f32 / len as f32 * std::f32::consts::PI).sin();
            if start + i < total {
                out[start + i] += (tt * f * TAU).sin() * 0.06 * swell;
            }
        }
    }
    out
}

/// The music-box tune: sparse notes of the chord and its scale, with an echo. Seamless.
pub fn music_box(level: usize) -> Vec<f32> {
    let t = tune(level);
    let beat = 60.0 / t.bpm;
    let bar = beat * 4.0;
    let total = (bar * 8.0 * RATE as f32) as usize;
    let mut out = vec![0.0f32; total + RATE as usize * 4];
    let mut s = t.seed.wrapping_mul(2654435761);
    let mut last = 0usize;
    for b in 0..8 {
        let (off, minor) = t.chords[b % 4];
        let scale: [i32; 7] = if minor { [0, 2, 3, 5, 7, 8, 10] } else { [0, 2, 4, 5, 7, 9, 11] };
        for step in 0..8 {
            let r = (noise(&mut s) * 0.5 + 0.5).abs();
            let strong = step % 4 == 0;
            if r < t.density || strong && r < t.density + 0.3 {
                let deg = if strong { [0usize, 2, 4][(r * 7.0) as usize % 3] } else { ((r * 17.0) as usize) % 7 };
                let (deg, wander) = (deg, ((noise(&mut s) * 2.0) as i32));
                let idx = (deg as i32 + wander).rem_euclid(7) as usize;
                let semis = off + scale[idx] + 12 + if step % 3 == 2 { 12 } else { 0 };
                let at = ((b as f32 * 4.0 + step as f32 * 0.5) * beat * RATE as f32) as usize;
                let n = bell(hz(t.root, semis), 2.0, 0.14);
                mix(&mut out, &n, at);
                last = at;
            }
        }
    }
    let _ = last;
    // Wrap the ringing tail onto the start, then echo.
    for i in total..out.len() {
        let j = i - total;
        out[j] += out[i];
    }
    out.truncate(total);
    let d = (beat * 0.75 * RATE as f32) as usize;
    let dry = out.clone();
    for i in 0..total {
        out[i] += dry[(i + total - d) % total] * 0.38 + dry[(i + total - 2 * d) % total] * 0.18;
    }
    out
}

pub fn render(sfx: Sfx) -> Vec<f32> {
    let mut s = 0xC0FF_EE11u32 ^ sfx as u32;
    match sfx {
        Sfx::Step => {
            let n = (0.06 * RATE as f32) as usize;
            let mut lp = 0.0;
            (0..n)
                .map(|i| {
                    lp += (noise(&mut s) - lp) * 0.18;
                    lp * 0.9 * env(i, n, 0.02, 2.4)
                })
                .collect()
        }
        Sfx::Jump => {
            let n = (0.16 * RATE as f32) as usize;
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    (t * (220.0 + 520.0 * t / 0.16) * TAU).sin() * 0.12 * env(i, n, 0.05, 1.2)
                })
                .collect()
        }
        Sfx::Land => {
            let n = (0.09 * RATE as f32) as usize;
            let mut lp = 0.0;
            (0..n)
                .map(|i| {
                    lp += (noise(&mut s) - lp) * 0.1;
                    lp * 1.6 * env(i, n, 0.02, 2.0)
                })
                .collect()
        }
        Sfx::Bounce => {
            let n = (0.3 * RATE as f32) as usize;
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    (t * (160.0 + 700.0 * (t / 0.3).powf(0.6)) * TAU).sin() * 0.2 * env(i, n, 0.03, 1.0)
                })
                .collect()
        }
        Sfx::WallJump => {
            let mut v = tone(300.0, 0.05, 0.18, 1.0);
            mix(&mut v, &tone(540.0, 0.1, 0.16, 1.0), 800);
            v
        }
        Sfx::Glide => {
            let n = (0.5 * RATE as f32) as usize;
            let mut lp = 0.0;
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    lp += (noise(&mut s) - lp) * 0.25;
                    lp * 0.35 * (0.5 + 0.5 * (t * 38.0 * TAU).sin().abs()) * env(i, n, 0.2, 1.4)
                })
                .collect()
        }
        Sfx::Light => {
            // A match, then a bell: the lamp catches.
            let mut v = Vec::new();
            let n = (0.12 * RATE as f32) as usize;
            let mut lp = 0.0;
            let tick: Vec<f32> = (0..n)
                .map(|i| {
                    lp += (noise(&mut s) - lp) * 0.5;
                    lp * 0.45 * env(i, n, 0.01, 2.0)
                })
                .collect();
            mix(&mut v, &tick, 0);
            mix(&mut v, &bell(523.25, 1.4, 0.3), 1500);
            mix(&mut v, &bell(783.99, 1.4, 0.22), 3200);
            mix(&mut v, &bell(1046.5, 1.6, 0.16), 5200);
            v
        }
        Sfx::Spark => {
            let n = (0.2 * RATE as f32) as usize;
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    (t * (1200.0 - 600.0 * t / 0.2) * TAU).sin() * 0.14 * env(i, n, 0.02, 1.8) + noise(&mut s) * 0.04 * env(i, n, 0.01, 3.0)
                })
                .collect()
        }
        Sfx::Dissolve => {
            let n = (0.5 * RATE as f32) as usize;
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    ((t * (400.0 - 250.0 * t / 0.5) * TAU).sin() * 0.14 + noise(&mut s) * 0.05) * env(i, n, 0.02, 1.3)
                })
                .collect()
        }
        Sfx::Hurt => {
            let n = (0.3 * RATE as f32) as usize;
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    ((t * (190.0 - 120.0 * t / 0.3) * TAU).sin() * 0.3 + noise(&mut s) * 0.2) * env(i, n, 0.01, 1.4)
                })
                .collect()
        }
        Sfx::Gutter => {
            let n = (0.9 * RATE as f32) as usize;
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    (t * (260.0 * (1.0 - t / 1.3)).max(30.0) * TAU).sin() * 0.3 * env(i, n, 0.05, 1.0)
                })
                .collect()
        }
        Sfx::Evening => {
            let mut v = bell(880.0, 1.4, 0.24);
            mix(&mut v, &bell(1318.5, 1.4, 0.2), 1800);
            mix(&mut v, &bell(1760.0, 1.8, 0.16), 3600);
            v
        }
        Sfx::Oil => {
            let mut v = tone(330.0, 0.08, 0.2, 1.0);
            mix(&mut v, &tone(494.0, 0.14, 0.2, 1.0), 1000);
            v
        }
        Sfx::Lever => {
            let n = (0.12 * RATE as f32) as usize;
            let mut lp = 0.0;
            (0..n)
                .map(|i| {
                    lp += (noise(&mut s) - lp) * 0.3;
                    (lp * 0.5 + (i as f32 / RATE as f32 * 120.0 * TAU).sin() * 0.3) * env(i, n, 0.02, 2.0)
                })
                .collect()
        }
        Sfx::Door => {
            let n = (0.6 * RATE as f32) as usize;
            let mut lp = 0.0;
            (0..n)
                .map(|i| {
                    lp += (noise(&mut s) - lp) * 0.06;
                    let t = i as f32 / RATE as f32;
                    (lp * 2.0 + (t * 55.0 * TAU).sin() * 0.25) * env(i, n, 0.05, 1.0)
                })
                .collect()
        }
        Sfx::Gate => {
            let mut v = Vec::new();
            for (k, f) in [392.0, 523.25, 659.25, 784.0].iter().enumerate() {
                mix(&mut v, &bell(*f, 1.6, 0.22), k * 2200);
            }
            v
        }
        Sfx::Note => tone(1400.0, 0.04, 0.12, 1.0),
        Sfx::Blip => tone(900.0, 0.018, 0.1, 1.0),
        Sfx::Select => tone(1100.0, 0.035, 0.14, 1.5),
        Sfx::Confirm => {
            let mut v = tone(740.0, 0.06, 0.2, 1.5);
            mix(&mut v, &tone(1110.0, 0.09, 0.2, 1.5), 1100);
            v
        }
        Sfx::Deny => tone(140.0, 0.14, 0.3, 1.0),
        Sfx::Snuff => {
            let n = (0.4 * RATE as f32) as usize;
            let mut lp = 0.0;
            (0..n)
                .map(|i| {
                    lp += (noise(&mut s) - lp) * 0.12;
                    lp * 1.2 * env(i, n, 0.02, 1.4)
                })
                .collect()
        }
        Sfx::BossWin => {
            let mut v = Vec::new();
            for (k, f) in [261.63, 329.63, 392.0, 523.25, 659.25, 783.99].iter().enumerate() {
                mix(&mut v, &bell(*f, 2.0, 0.22), k * 2600);
            }
            v
        }
        Sfx::Chase => {
            let n = (1.2 * RATE as f32) as usize;
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    ((t * 55.0 * TAU).sin() * 0.4 + (t * 58.0 * TAU).sin() * 0.3 + noise(&mut s) * 0.08) * env(i, n, 0.25, 0.8)
                })
                .collect()
        }
        Sfx::Dawn => {
            let mut v = Vec::new();
            for (k, f) in [261.63, 392.0, 523.25, 659.25, 783.99, 1046.5].iter().enumerate() {
                mix(&mut v, &bell(*f, 3.0, 0.2), k * 4400);
            }
            v
        }
        Sfx::Taper => {
            let n = (0.25 * RATE as f32) as usize;
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    (t * (900.0 + 200.0 * (t * 30.0).sin()) * TAU).sin() * 0.08 * env(i, n, 0.1, 1.2)
                })
                .collect()
        }
    }
}

pub struct AudioOut {
    ctx: Option<AudioContext>,
    bank: Vec<(Sfx, Vec<f32>)>,
    started: bool,
    master: f32,
    level: Option<usize>,
}

impl AudioOut {
    pub fn new(enabled: bool) -> Self {
        let ctx = if enabled {
            match AudioContext::new() {
                Ok(c) => Some(c),
                Err(e) => {
                    log::warn!("no audio device: {e}");
                    None
                }
            }
        } else {
            None
        };
        let bank = if ctx.is_some() { ALL.iter().map(|s| (*s, render(*s))).collect() } else { Vec::new() };
        Self { ctx, bank, started: false, master: 0.8, level: None }
    }

    pub fn start_ambience(&mut self) {
        if self.started {
            return;
        }
        if let Some(a) = &mut self.ctx {
            a.play_loop("wind", wind(), RATE, 0.0).set_gain(0.0);
            a.play_loop("hum", lamp_hum(), RATE, 0.0).set_gain(0.0);
            a.fade_track("wind", 0.16 * self.master, 3.0);
            self.started = true;
        }
    }

    /// Switch the music to a street's tune (None = the title theme).
    pub fn set_level(&mut self, level: Option<usize>) {
        if self.level == level || !self.started {
            return;
        }
        if let Some(a) = &mut self.ctx {
            if let Some(old) = self.level {
                a.fade_track(&format!("pad{old}"), 0.0, 1.5);
                a.fade_track(&format!("box{old}"), 0.0, 1.5);
            }
            let l = level.unwrap_or(0);
            a.play_loop(&format!("pad{l}"), pad(l), RATE, 0.0).set_gain(0.0);
            a.play_loop(&format!("box{l}"), music_box(l), RATE, 0.0).set_gain(0.0);
            a.fade_track(&format!("pad{l}"), 0.5 * self.master, 2.0);
            a.fade_track(&format!("box{l}"), 0.55 * self.master, 2.0);
            self.level = level.or(Some(0));
        }
    }

    /// `lit` 0..1 of the city; `tension` 0..1 (Hush near, chase).
    pub fn set_mix(&mut self, lit: f32, tension: f32, music_on: bool) {
        if let Some(a) = &mut self.ctx {
            if !self.started {
                return;
            }
            a.set_track_gain("wind", (0.15 + 0.12 * tension - 0.06 * lit) * self.master);
            a.set_track_gain("hum", 0.05 * lit.clamp(0.0, 1.0) * self.master);
            if let Some(l) = self.level {
                let m = if music_on { 1.0 } else { 0.0 };
                a.set_track_gain(&format!("pad{l}"), (0.4 + 0.2 * tension) * m * self.master);
                a.set_track_gain(&format!("box{l}"), (0.35 + 0.35 * lit) * (1.0 - 0.5 * tension) * m * self.master);
            }
        }
    }

    pub fn play(&mut self, sfx: Sfx) {
        if let Some(a) = &self.ctx {
            if let Some((_, buf)) = self.bank.iter().find(|(s, _)| *s == sfx) {
                a.play_samples(buf, RATE);
            }
        }
    }

    pub fn update(&mut self) {
        if let Some(a) = &mut self.ctx {
            a.update();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_renders_nonempty_and_in_range() {
        for sfx in ALL {
            let v = render(sfx);
            assert!(!v.is_empty(), "{sfx:?}");
            assert!(v.iter().all(|s| s.is_finite() && s.abs() <= 1.3), "{sfx:?} out of range");
            assert!(v.iter().any(|s| s.abs() > 0.02), "{sfx:?} is silent");
        }
    }

    #[test]
    fn tunes_render_in_range_for_every_street() {
        for l in 0..7 {
            for v in [pad(l), music_box(l)] {
                assert!(v.len() > RATE as usize * 8);
                assert!(v.iter().all(|s| s.is_finite() && s.abs() <= 1.5), "street {l}");
                assert!(v.iter().any(|s| s.abs() > 0.01));
            }
        }
    }

    #[test]
    fn loops_are_seamless() {
        for v in [wind(), lamp_hum()] {
            let (first, last) = (v[0], *v.last().unwrap());
            assert!((first - last).abs() < 0.25, "loop seam {first} vs {last}");
        }
    }

    #[test]
    fn silent_output_never_panics() {
        let mut a = AudioOut::new(false);
        a.start_ambience();
        a.set_level(Some(2));
        a.set_mix(0.5, 0.3, true);
        a.play(Sfx::Light);
        a.update();
    }
}
