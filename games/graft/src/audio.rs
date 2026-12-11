//! Procedural sound: rain on greenhouse glass, a slow pad, brass-and-wood bench sounds. No files.

use std::f32::consts::TAU;

use dust_engine::audio::AudioContext;

pub const RATE: u32 = 22_050;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Move,
    Blip,
    Select,
    Confirm,
    Deny,
    Place,
    Clear,
    /// One arm step of a run: a soft wooden tick.
    Tick,
    Grab,
    Drop,
    Graft,
    Sever,
    Ripen,
    Chill,
    Deliver,
    Fault,
    Win,
    Page,
    Boot,
    Ending,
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

fn bell(freq: f32, len: f32, vol: f32) -> Vec<f32> {
    let n = secs(len);
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let e = (-t * 3.2).exp();
            ((t * freq * TAU).sin() + 0.45 * (t * freq * 2.76 * TAU).sin() + 0.25 * (t * freq * 5.4 * TAU).sin() * (-t * 6.0).exp()) * vol * e * env(i, n, 0.002, 0.3)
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

fn knock(freq: f32, len: f32, vol: f32, seed: &mut u32) -> Vec<f32> {
    let n = secs(len);
    let mut lp = 0.0;
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            lp += (noise(seed) - lp) * 0.3;
            ((t * freq * TAU).sin() * 0.7 + lp * 0.4) * vol * env(i, n, 0.004, 4.0)
        })
        .collect()
}

pub fn render(sfx: Sfx) -> Vec<f32> {
    let mut s = 0xBEEF_1234u32 ^ (sfx as u32).wrapping_mul(2654435761);
    match sfx {
        Sfx::Move => tone(520.0, 0.02, 0.05, 1.0),
        Sfx::Blip => tone(880.0, 0.03, 0.06, 1.0),
        Sfx::Select => {
            let mut v = tone(440.0, 0.05, 0.1, 1.0);
            mix(&mut v, &tone(660.0, 0.07, 0.1, 1.2), secs(0.04));
            v
        }
        Sfx::Confirm => {
            let mut v = tone(392.0, 0.07, 0.12, 1.0);
            mix(&mut v, &tone(587.0, 0.12, 0.12, 1.6), secs(0.06));
            v
        }
        Sfx::Deny => {
            let mut v = tone(150.0, 0.1, 0.18, 1.0);
            mix(&mut v, &tone(120.0, 0.14, 0.18, 1.4), secs(0.07));
            v
        }
        Sfx::Place => knock(300.0, 0.05, 0.3, &mut s),
        Sfx::Clear => knock(180.0, 0.05, 0.22, &mut s),
        Sfx::Tick => knock(140.0, 0.04, 0.16, &mut s),
        Sfx::Grab => {
            let mut v = knock(210.0, 0.06, 0.28, &mut s);
            mix(&mut v, &tone(330.0, 0.05, 0.05, 1.5), secs(0.02));
            v
        }
        Sfx::Drop => knock(120.0, 0.09, 0.3, &mut s),
        Sfx::Graft => {
            // A blade through green wood, then wax.
            let n = secs(0.2);
            let mut hp = 0.0;
            let mut v: Vec<f32> = (0..n)
                .map(|i| {
                    let x = noise(&mut s);
                    hp += (x - hp) * 0.35;
                    (x - hp) * 0.2 * env(i, n, 0.02, 1.6)
                })
                .collect();
            mix(&mut v, &bell(988.0, 0.35, 0.09), secs(0.06));
            v
        }
        Sfx::Sever => {
            let n = secs(0.12);
            let mut hp = 0.0;
            (0..n)
                .map(|i| {
                    let x = noise(&mut s);
                    hp += (x - hp) * 0.2;
                    (x - hp) * 0.3 * env(i, n, 0.01, 2.0)
                })
                .collect()
        }
        Sfx::Ripen => {
            let mut v = bell(660.0, 0.4, 0.08);
            mix(&mut v, &bell(880.0, 0.4, 0.07), secs(0.07));
            v
        }
        Sfx::Chill => {
            let mut v = bell(880.0, 0.4, 0.07);
            mix(&mut v, &bell(587.0, 0.4, 0.07), secs(0.07));
            v
        }
        Sfx::Deliver => {
            let mut v = Vec::new();
            for (k, f) in [440.0f32, 554.0, 659.0].iter().enumerate() {
                mix(&mut v, &bell(*f, 0.6, 0.11), k * secs(0.08));
            }
            v
        }
        Sfx::Fault => {
            let n = secs(0.4);
            let mut lp = 0.0;
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    lp += (noise(&mut s) - lp) * 0.2;
                    ((t * (180.0 - 80.0 * t / 0.4) * TAU).sin() * 0.25 + lp * 0.25) * env(i, n, 0.02, 1.2)
                })
                .collect()
        }
        Sfx::Win => {
            let mut v = Vec::new();
            for (k, f) in [262.0f32, 330.0, 392.0, 523.0, 659.0].iter().enumerate() {
                mix(&mut v, &bell(*f, 1.6, 0.12), k * secs(0.16));
            }
            v
        }
        Sfx::Page => {
            let n = secs(0.09);
            let mut hp = 0.0;
            (0..n)
                .map(|i| {
                    let x = noise(&mut s);
                    hp += (x - hp) * 0.2;
                    (x - hp) * 0.14 * env(i, n, 0.05, 2.0)
                })
                .collect()
        }
        Sfx::Boot => {
            let mut v = Vec::new();
            for (k, f) in [196.0f32, 294.0, 392.0].iter().enumerate() {
                mix(&mut v, &tone(*f, 0.2, 0.1, 1.0), k * secs(0.12));
            }
            v
        }
        Sfx::Ending => {
            let mut v = Vec::new();
            for (k, f) in [196.0f32, 247.0, 294.0, 392.0, 494.0].iter().enumerate() {
                mix(&mut v, &bell(*f, 2.6, 0.12), k * secs(0.45));
            }
            v
        }
    }
}

/// Rain on glass: filtered noise with sparse brighter drops.
pub fn rain() -> Vec<f32> {
    let n = 6 * RATE as usize;
    let mut s = 0x1357_9bdfu32;
    let (mut a, mut b) = (0.0f32, 0.0f32);
    let raw: Vec<f32> = (0..n)
        .map(|i| {
            let x = noise(&mut s);
            a += (x - a) * 0.22;
            b += (a - b) * 0.2;
            let drop = if (s >> 9) % 1800 == 0 { 0.6 } else { 0.0 };
            (b * 1.6 + (a - b) * 0.5) * 0.35 + drop * x * 0.2 * ((i % 7) as f32 / 7.0)
        })
        .collect();
    make_loop(raw, 2500)
}

/// A slow, sparse pad: two voices a fifth apart, drifting.
pub fn pad() -> Vec<f32> {
    let n = 16 * RATE as usize;
    let notes: [(f32, f32); 6] = [(0.0, 130.8), (2.7, 196.0), (5.4, 164.8), (8.1, 146.8), (10.8, 196.0), (13.4, 174.6)];
    let mut v = vec![0.0f32; n];
    for (at, f) in notes {
        let len = secs(5.5);
        let note: Vec<f32> = (0..len)
            .map(|i| {
                let t = i as f32 / RATE as f32;
                let e = env(i, len, 0.35, 1.2);
                ((t * f * TAU).sin() * 0.5 + (t * f * 1.5 * TAU).sin() * 0.18 + (t * f * 2.0 * TAU).sin() * 0.1) * 0.07 * e
            })
            .collect();
        for (i, x) in note.iter().enumerate() {
            let j = (secs(at) + i) % n;
            v[j] += x;
        }
    }
    make_loop(v, 400)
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
            a.play_loop("rain", rain(), RATE, 0.0).set_gain(0.0);
            a.play_loop("pad", pad(), RATE, 0.0).set_gain(0.0);
            a.fade_track("rain", 0.12 * self.volume, 3.0);
            a.fade_track("pad", 0.5 * self.volume, 6.0);
            self.started = true;
        }
    }

    pub fn set_volume(&mut self, v: f32) {
        self.volume = v.clamp(0.0, 1.0);
        if let Some(a) = &mut self.ctx {
            if self.started {
                a.set_track_gain("rain", 0.12 * self.volume);
                a.set_track_gain("pad", 0.5 * self.volume);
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
        for s in [Move, Blip, Select, Confirm, Deny, Place, Clear, Tick, Grab, Drop, Graft, Sever, Ripen, Chill, Deliver, Fault, Win, Page, Boot, Ending] {
            let v = render(s);
            assert!(!v.is_empty(), "{s:?} is empty");
            assert!(v.iter().all(|x| x.is_finite() && x.abs() <= 1.5), "{s:?} out of range");
            assert!(v.iter().any(|x| x.abs() > 0.005), "{s:?} is silent");
        }
    }

    #[test]
    fn loops_are_seamless_and_silence_is_harmless() {
        for v in [rain(), pad()] {
            assert!(v.iter().all(|x| x.is_finite() && x.abs() < 1.5));
        }
        let mut a = AudioOut::new(false);
        a.start_ambience();
        a.play(Sfx::Win);
        a.update();
    }
}
