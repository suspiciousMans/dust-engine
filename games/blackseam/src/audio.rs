//! Procedural sound: wind in the headframes, a low drone that thickens with the
//! Dim, and little struck-metal and wood sounds for building. No audio files.

use std::f32::consts::TAU;

use dust_engine::audio::AudioContext;

pub const RATE: u32 = 22_050;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Move,
    Select,
    Confirm,
    Deny,
    Place,
    Done,
    Demolish,
    Light,
    Out,
    Dim,
    Dawn,
    Hush,
    Flare,
    Toll,
    Tag,
    Goal,
    Newcomers,
    Found,
    Page,
    Offer,
    Lost,
    Win,
    Boot,
    Blip,
}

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

fn secs(s: f32) -> usize {
    (s * RATE as f32) as usize
}

fn tone(freq: f32, len: f32, vol: f32, decay: f32) -> Vec<f32> {
    let n = secs(len);
    (0..n).map(|i| (i as f32 / RATE as f32 * freq * TAU).sin() * vol * env(i, n, 0.02, decay)).collect()
}

/// A struck bell: partials at inharmonic ratios.
fn bell(freq: f32, len: f32, vol: f32) -> Vec<f32> {
    let n = secs(len);
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let e = (-t * 2.6).exp();
            ((t * freq * TAU).sin() + 0.5 * (t * freq * 2.76 * TAU).sin() + 0.3 * (t * freq * 5.4 * TAU).sin() * (-t * 6.0).exp()) * vol * e * env(i, n, 0.002, 0.3)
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

fn thud(freq: f32, len: f32, vol: f32, seed: &mut u32) -> Vec<f32> {
    let n = secs(len);
    let mut lp = 0.0;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            lp += (noise(seed) - lp) * 0.25;
            ((t * freq * TAU).sin() * 0.7 + lp * 0.5) * vol * env(i, n, 0.005, 3.0)
        })
        .collect()
}

pub fn render(sfx: Sfx) -> Vec<f32> {
    let mut s = 0xBEEF_1234u32 ^ (sfx as u32).wrapping_mul(2654435761);
    match sfx {
        Sfx::Move => tone(520.0, 0.02, 0.05, 1.0),
        Sfx::Blip => tone(880.0, 0.03, 0.06, 1.0),
        Sfx::Select => {
            let mut v = tone(440.0, 0.05, 0.12, 1.0);
            mix(&mut v, &tone(660.0, 0.07, 0.12, 1.2), secs(0.04));
            v
        }
        Sfx::Confirm => {
            let mut v = tone(392.0, 0.07, 0.14, 1.0);
            mix(&mut v, &tone(587.0, 0.12, 0.14, 1.6), secs(0.06));
            v
        }
        Sfx::Deny => {
            let mut v = tone(150.0, 0.12, 0.2, 1.0);
            mix(&mut v, &tone(120.0, 0.16, 0.2, 1.4), secs(0.08));
            v
        }
        Sfx::Place => {
            let mut v = thud(110.0, 0.14, 0.5, &mut s);
            mix(&mut v, &thud(150.0, 0.1, 0.35, &mut s), secs(0.09));
            v
        }
        Sfx::Done => {
            let mut v = Vec::new();
            for (k, f) in [330.0f32, 440.0, 554.0].iter().enumerate() {
                mix(&mut v, &bell(*f, 0.5, 0.12), k * secs(0.1));
            }
            v
        }
        Sfx::Demolish => {
            let n = secs(0.5);
            let mut lp = 0.0;
            (0..n)
                .map(|i| {
                    lp += (noise(&mut s) - lp) * 0.12;
                    lp * 1.2 * env(i, n, 0.01, 1.8) * (1.0 + ((i / 1500) % 2) as f32)
                })
                .collect()
        }
        Sfx::Light => {
            // A match: a short hiss, then a soft warm swell.
            let n = secs(0.5);
            let mut hp = 0.0;
            let mut v: Vec<f32> = (0..n)
                .map(|i| {
                    let x = noise(&mut s);
                    hp += (x - hp) * 0.3;
                    (x - hp) * 0.2 * env(i, n, 0.01, 2.0)
                })
                .collect();
            mix(&mut v, &tone(330.0, 0.3, 0.07, 2.0), secs(0.1));
            v
        }
        Sfx::Out => {
            let n = secs(0.35);
            (0..n).map(|i| (noise(&mut s) * 0.1 + (i as f32 / RATE as f32 * (300.0 - 400.0 * i as f32 / n as f32) * TAU).sin() * 0.1) * env(i, n, 0.01, 1.0)).collect()
        }
        Sfx::Dim => {
            // Low swell: the dark arriving.
            let n = secs(2.4);
            let mut ph = 0.0f32;
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    ph += (55.0 - 12.0 * t) / RATE as f32 * TAU;
                    (ph.sin() * 0.45 + (ph * 1.5).sin() * 0.2) * env(i, n, 0.4, 0.8)
                })
                .collect()
        }
        Sfx::Dawn => {
            let mut v = Vec::new();
            for (k, f) in [262.0f32, 330.0, 392.0, 523.0].iter().enumerate() {
                mix(&mut v, &bell(*f, 1.2, 0.13), k * secs(0.22));
            }
            v
        }
        Sfx::Hush => {
            let n = secs(0.9);
            let mut lp = 0.0;
            let mut ph = 0.0f32;
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    lp += (noise(&mut s) - lp) * 0.04;
                    ph += (90.0 + 40.0 * (t * 9.0).sin()) / RATE as f32 * TAU;
                    (lp * 1.2 + ph.sin() * 0.18) * env(i, n, 0.15, 1.0)
                })
                .collect()
        }
        Sfx::Flare => {
            let n = secs(0.22);
            let mut hp = 0.0;
            (0..n)
                .map(|i| {
                    let x = noise(&mut s);
                    hp += (x - hp) * 0.15;
                    (x - hp) * 0.2 * env(i, n, 0.01, 1.5)
                })
                .collect()
        }
        Sfx::Toll => bell(196.0, 2.2, 0.3),
        Sfx::Tag => {
            let mut v = bell(1318.0, 0.5, 0.14);
            mix(&mut v, &bell(1760.0, 0.7, 0.12), secs(0.09));
            v
        }
        Sfx::Goal => {
            let mut v = tone(523.0, 0.1, 0.12, 1.0);
            mix(&mut v, &tone(659.0, 0.1, 0.12, 1.0), secs(0.09));
            mix(&mut v, &tone(784.0, 0.2, 0.12, 1.4), secs(0.18));
            v
        }
        Sfx::Newcomers => {
            let mut v = Vec::new();
            for (k, f) in [294.0f32, 370.0, 440.0].iter().enumerate() {
                mix(&mut v, &tone(*f, 0.2, 0.1, 1.2), k * secs(0.14));
            }
            v
        }
        Sfx::Found => {
            let mut v = tone(698.0, 0.08, 0.09, 1.0);
            mix(&mut v, &tone(932.0, 0.25, 0.09, 1.6), secs(0.07));
            v
        }
        Sfx::Page => {
            let n = secs(0.09);
            let mut hp = 0.0;
            (0..n)
                .map(|i| {
                    let x = noise(&mut s);
                    hp += (x - hp) * 0.2;
                    (x - hp) * 0.15 * env(i, n, 0.05, 2.0)
                })
                .collect()
        }
        Sfx::Offer => {
            let mut v = bell(220.0, 1.6, 0.2);
            mix(&mut v, &bell(110.0, 2.0, 0.18), secs(0.2));
            v
        }
        Sfx::Lost => {
            let n = secs(2.4);
            let mut lp = 0.0;
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    lp += (noise(&mut s) - lp) * 0.05;
                    ((t * (160.0 - 90.0 * t / 2.4) * TAU).sin() * 0.3 + lp * 0.5) * env(i, n, 0.05, 1.3)
                })
                .collect()
        }
        Sfx::Win => {
            let mut v = Vec::new();
            for (k, f) in [196.0f32, 247.0, 294.0, 392.0, 494.0, 587.0].iter().enumerate() {
                mix(&mut v, &bell(*f, 2.0, 0.12), k * secs(0.3));
            }
            v
        }
        Sfx::Boot => {
            let mut v = Vec::new();
            for (k, f) in [196.0f32, 294.0, 392.0].iter().enumerate() {
                mix(&mut v, &tone(*f, 0.2, 0.12, 1.0), k * secs(0.12));
            }
            v
        }
    }
}

/// Wind through the headframes, a long swell.
pub fn wind() -> Vec<f32> {
    let n = 5 * RATE as usize;
    let mut s = 0x7777_1234u32;
    let (mut a, mut b) = (0.0f32, 0.0f32);
    let raw: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            a += (noise(&mut s) - a) * 0.03;
            b += (a - b) * 0.03;
            let swell = 0.55 + 0.45 * (t / 5.0 * TAU).sin();
            b * 7.0 * swell
        })
        .collect();
    make_loop(raw, 2500)
}

/// The Dim's drone: two detuned low notes.
pub fn drone() -> Vec<f32> {
    let n = 4 * RATE as usize;
    let raw: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            ((t * 55.0 * TAU).sin() * 0.3 + (t * 55.8 * TAU).sin() * 0.3 + (t * 82.5 * TAU).sin() * 0.12) * (0.7 + 0.3 * (t / 4.0 * TAU).sin())
        })
        .collect();
    make_loop(raw, 1000)
}

pub struct AudioOut {
    ctx: Option<AudioContext>,
    started: bool,
    volume: f32,
}

impl AudioOut {
    pub fn new(enabled: bool) -> Self {
        let ctx = if enabled { AudioContext::new().map_err(|e| log::warn!("no audio device: {e}")).ok() } else { None };
        Self { ctx, started: false, volume: 0.8 }
    }

    pub fn start_ambience(&mut self) {
        if self.started {
            return;
        }
        if let Some(a) = &mut self.ctx {
            a.play_loop("wind", wind(), RATE, 0.0).set_gain(0.0);
            a.play_loop("drone", drone(), RATE, 0.0).set_gain(0.0);
            a.fade_track("wind", 0.25 * self.volume, 3.0);
            a.fade_track("drone", 0.0, 0.1);
            self.started = true;
        }
    }

    pub fn set_volume(&mut self, v: f32) {
        self.volume = v.clamp(0.0, 1.0);
    }

    /// 0 at dusk, 1 at the height of the Dim.
    pub fn set_tension(&mut self, t: f32) {
        if let Some(a) = &mut self.ctx {
            if self.started {
                let t = t.clamp(0.0, 1.0);
                a.set_track_gain("wind", (0.22 + 0.18 * t) * self.volume);
                a.set_track_gain("drone", 0.28 * t * self.volume);
            }
        }
    }

    pub fn play(&mut self, sfx: Sfx) {
        let Some(a) = &self.ctx else { return };
        let buf: Vec<f32> = render(sfx).into_iter().map(|x| x * self.volume).collect();
        a.play_samples(&buf, RATE);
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
    fn every_sound_renders_and_stays_in_range() {
        use Sfx::*;
        for s in [Move, Select, Confirm, Deny, Place, Done, Demolish, Light, Out, Dim, Dawn, Hush, Flare, Toll, Tag, Goal, Newcomers, Found, Page, Offer, Lost, Win, Boot, Blip] {
            let v = render(s);
            assert!(!v.is_empty(), "{s:?} is empty");
            assert!(v.iter().all(|x| x.is_finite() && x.abs() <= 1.5), "{s:?} out of range");
            assert!(v.iter().any(|x| x.abs() > 0.005), "{s:?} is silent");
        }
    }

    #[test]
    fn loops_are_seamless_and_silence_is_harmless() {
        for v in [wind(), drone()] {
            assert!((v[0] - v[v.len() - 1]).abs() < 0.2);
        }
        let mut a = AudioOut::new(false);
        a.start_ambience();
        a.play(Sfx::Toll);
        a.update();
    }
}
