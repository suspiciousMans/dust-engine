//! Procedural sound: wind, fire, knocks and bells are all synthesised, so the
//! game ships with no audio files. The synth is pure and tested.

use dust_engine::audio::AudioContext;

use crate::sim::Event;

pub const RATE: u32 = 22_050;

fn noise(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed as f32 / u32::MAX as f32) * 2.0 - 1.0
}

fn env(i: usize, n: usize, attack: f32, pow: f32) -> f32 {
    let t = i as f32 / n.max(1) as f32;
    (t / attack.max(1e-4)).min(1.0) * (1.0 - t).max(0.0).powf(pow)
}

fn tone(freq: f32, secs: f32, vol: f32, decay: f32) -> Vec<f32> {
    let n = (secs * RATE as f32) as usize;
    (0..n).map(|i| (i as f32 / RATE as f32 * freq * std::f32::consts::TAU).sin() * vol * env(i, n, 0.01, decay)).collect()
}

fn thump(secs: f32, vol: f32, lowpass: f32, seed: u32) -> Vec<f32> {
    let n = (secs * RATE as f32) as usize;
    let mut s = seed;
    let mut y = 0.0;
    (0..n)
        .map(|i| {
            y += (noise(&mut s) - y) * lowpass;
            y * vol * env(i, n, 0.004, 3.0)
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

pub fn render(e: Event) -> Vec<f32> {
    let r = RATE as f32;
    let mut v = Vec::new();
    match e {
        Event::Footstep => v = thump(0.09, 1.6, 0.12, 7),
        Event::DoorOpen => {
            let n = (0.5 * r) as usize;
            v = (0..n).map(|i| (i as f32 / r * (130.0 + 90.0 * (i as f32 / n as f32)) * 6.28).sin() * 0.18 * env(i, n, 0.2, 1.5)).collect();
        }
        Event::DoorShut => v = thump(0.22, 2.2, 0.06, 11),
        Event::Knock => {
            for k in 0..3 {
                mix(&mut v, &thump(0.12, 3.0, 0.1, 3 + k), (k as f32 * 0.3 * r) as usize);
            }
        }
        Event::Chime | Event::Bell => {
            mix(&mut v, &tone(880.0, 1.2, 0.3, 2.5), 0);
            mix(&mut v, &tone(1320.0, 0.9, 0.12, 3.0), 0);
        }
        Event::LogIn => v = thump(0.18, 2.5, 0.08, 17),
        Event::Pickup => v = tone(520.0, 0.07, 0.2, 2.0),
        Event::Serve => {
            mix(&mut v, &tone(440.0, 0.1, 0.2, 2.0), 0);
            mix(&mut v, &tone(660.0, 0.14, 0.2, 2.0), (0.08 * r) as usize);
        }
        Event::Blip => v = tone(900.0, 0.025, 0.1, 1.0),
        Event::Simmer => {
            let mut s = 5;
            v = (0..(0.7 * r) as usize).map(|i| noise(&mut s) * 0.1 * env(i, (0.7 * r) as usize, 0.1, 1.0)).collect();
        }
        Event::Ready => {
            mix(&mut v, &tone(1175.0, 0.5, 0.25, 2.5), 0);
        }
        Event::Thud => v = thump(0.2, 3.0, 0.05, 23),
        Event::Page => v = thump(0.1, 0.6, 0.4, 29),
        Event::GuestSpeaks(_) => v = tone(190.0, 0.12, 0.15, 1.5),
        Event::Gust => {
            let mut s = 99;
            let n = (1.6 * r) as usize;
            let mut y = 0.0;
            v = (0..n)
                .map(|i| {
                    y += (noise(&mut s) - y) * 0.03;
                    y * 6.0 * env(i, n, 0.3, 1.0)
                })
                .collect();
        }
        Event::Fuse => v = thump(0.3, 3.5, 0.2, 31),
        Event::ClockStop => {
            mix(&mut v, &tone(110.0, 1.5, 0.35, 1.2), 0);
            mix(&mut v, &tone(116.0, 1.5, 0.25, 1.2), 0);
        }
        Event::ClockWind => {
            for k in 0..8 {
                mix(&mut v, &thump(0.05, 1.5, 0.3, 40 + k), (k as f32 * 0.09 * r) as usize);
            }
        }
        Event::Dawn => {
            for (k, f) in [440.0f32, 554.0, 659.0].iter().enumerate() {
                mix(&mut v, &tone(*f, 1.6, 0.18, 2.0), (k as f32 * 0.3 * r) as usize);
            }
        }
        Event::Whisper => {
            let mut s = 77;
            v = (0..(1.0 * r) as usize).map(|i| noise(&mut s) * 0.06 * env(i, r as usize, 0.4, 1.0)).collect();
        }
    }
    v
}

/// Wind, two seconds, seamless.
pub fn wind() -> Vec<f32> {
    let n = (4.0 * r()) as usize;
    let mut s = 12345u32;
    let mut y = 0.0;
    let mut v: Vec<f32> = (0..n)
        .map(|i| {
            y += (noise(&mut s) - y) * 0.02;
            let t = i as f32 / r();
            y * 5.0 * (0.65 + 0.35 * (t * 0.9).sin())
        })
        .collect();
    fade_loop(&mut v);
    v
}

/// Fire crackle, three seconds, seamless.
pub fn fire() -> Vec<f32> {
    let n = (3.0 * r()) as usize;
    let mut s = 4242u32;
    let mut v = vec![0.0f32; n];
    for i in 0..n {
        if (noise(&mut s) * 0.5 + 0.5) < 0.0016 {
            let len = 200.min(n - i);
            for j in 0..len {
                v[i + j] += noise(&mut s) * 0.35 * (1.0 - j as f32 / len as f32);
            }
        }
        v[i] += noise(&mut s) * 0.015;
    }
    fade_loop(&mut v);
    v
}

fn r() -> f32 {
    RATE as f32
}

fn fade_loop(v: &mut Vec<f32>) {
    let n = v.len();
    let fade = (n / 8).min(n / 2);
    for i in 0..fade {
        let t = i as f32 / fade as f32;
        let tail = v[n - fade + i];
        v[i] = v[i] * t + tail * (1.0 - t);
    }
    v.truncate(n - fade);
}

pub struct AudioOut {
    ctx: Option<AudioContext>,
    bank: Vec<(Event, Vec<f32>)>,
    started: bool,
    pub master: f32,
}

const ALL: [Event; 20] = [
    Event::Footstep,
    Event::DoorOpen,
    Event::DoorShut,
    Event::Knock,
    Event::Chime,
    Event::LogIn,
    Event::Pickup,
    Event::Serve,
    Event::Blip,
    Event::Bell,
    Event::Simmer,
    Event::Ready,
    Event::Thud,
    Event::Page,
    Event::Gust,
    Event::Fuse,
    Event::ClockStop,
    Event::ClockWind,
    Event::Dawn,
    Event::Whisper,
];

impl AudioOut {
    pub fn new(enabled: bool) -> Self {
        let ctx = if enabled { AudioContext::new().ok() } else { None };
        let bank = if ctx.is_some() { ALL.iter().map(|e| (*e, render(*e))).collect() } else { Vec::new() };
        Self { ctx, bank, started: false, master: 0.8 }
    }

    pub fn start_ambience(&mut self) {
        if self.started {
            return;
        }
        if let Some(a) = &mut self.ctx {
            a.play_loop("wind", wind(), RATE, 0.0).set_gain(0.0);
            a.play_loop("fire", fire(), RATE, 0.0).set_gain(0.0);
            self.started = true;
        }
    }

    /// storm 0..1; warm 0..1 how much fire is near; inside: muffles the wind.
    pub fn set_mix(&mut self, storm: f32, warm: f32, inside: bool) {
        if let Some(a) = &mut self.ctx {
            if self.started {
                a.set_track_gain("wind", (0.12 + 0.3 * storm) * if inside { 0.45 } else { 1.0 } * self.master);
                a.set_track_gain("fire", 0.28 * warm * self.master);
            }
        }
    }

    pub fn play(&mut self, e: Event) {
        let key = if let Event::GuestSpeaks(_) = e { Event::Blip } else { e };
        if let Some(a) = &self.ctx {
            if let Some((_, buf)) = self.bank.iter().find(|(s, _)| *s == key) {
                let scaled: Vec<f32> = buf.iter().map(|x| x * self.master).collect();
                a.play_samples(&scaled, RATE);
            } else if let Event::GuestSpeaks(g) = e {
                a.play_samples(&render(Event::GuestSpeaks(g)), RATE);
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
    fn every_sound_renders() {
        for e in ALL {
            let v = render(e);
            assert!(!v.is_empty(), "{e:?}");
            assert!(v.iter().all(|s| s.is_finite() && s.abs() <= 1.5), "{e:?}");
        }
        assert!(wind().len() > 1000 && fire().len() > 1000);
    }
    #[test]
    fn silent_out_never_panics() {
        let mut a = AudioOut::new(false);
        a.start_ambience();
        a.set_mix(0.5, 0.5, true);
        a.play(Event::Knock);
        a.update();
    }
}
