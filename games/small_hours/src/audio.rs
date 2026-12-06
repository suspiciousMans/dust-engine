//! Procedural sound: fluorescent hum, rain, the lake, the grill, a jukebox, and the small noises of work.
//! With no audio device (or `--mute`) the game runs silent.

use dust_engine::audio::{AudioContext, LoopBuffer};

use crate::sim::{Ev, Sim};
use crate::Screen;

const RATE: u32 = 22_050;
const TAU: f32 = std::f32::consts::TAU;

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

fn n(secs: f32) -> usize {
    (secs * RATE as f32) as usize
}

fn lp(buf: &mut [f32], k: f32) {
    let mut y = 0.0;
    for _ in 0..2 {
        for s in buf.iter_mut() {
            y += (*s - y) * k;
            *s = y;
        }
    }
}

fn norm(b: &mut [f32], peak: f32) {
    let m = b.iter().fold(0.0f32, |a, v| a.max(v.abs())).max(1e-6);
    for s in b.iter_mut() {
        *s *= peak / m;
    }
}

fn noise(secs: f32, seed: u32, k: f32) -> Vec<f32> {
    let mut r = Rng(seed);
    let mut v: Vec<f32> = (0..n(secs)).map(|_| r.next()).collect();
    lp(&mut v, k);
    v
}

fn hum() -> Vec<f32> {
    let secs = 4.0;
    let mut v = noise(secs, 11, 0.02);
    for (i, s) in v.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        *s = *s * 2.0 + (TAU * 100.0 * t).sin() * 0.5 + (TAU * 200.0 * t).sin() * 0.25 + (TAU * 300.0 * t).sin() * 0.08;
    }
    norm(&mut v, 0.25);
    v
}

fn rain() -> Vec<f32> {
    let mut a = noise(6.0, 21, 0.35);
    let b = noise(6.0, 22, 0.05);
    for (x, y) in a.iter_mut().zip(b) {
        *x += y * 0.6;
    }
    norm(&mut a, 0.5);
    a
}

fn lake() -> Vec<f32> {
    let mut v = noise(8.0, 31, 0.006);
    norm(&mut v, 0.6);
    v
}

fn sizzle() -> Vec<f32> {
    let mut r = Rng(41);
    let mut v: Vec<f32> = (0..n(3.0)).map(|_| r.next() * if r.next() > 0.6 { 1.0 } else { 0.25 }).collect();
    let mut y = 0.0;
    for s in v.iter_mut() {
        y += (*s - y) * 0.5;
        *s -= y * 0.9;
    }
    norm(&mut v, 0.3);
    v
}

fn tone(freqs: &[f32], secs: f32, decay: f32, vol: f32) -> Vec<f32> {
    let mut v: Vec<f32> = (0..n(secs))
        .map(|i| {
            let t = i as f32 / RATE as f32;
            freqs.iter().map(|f| (TAU * f * t).sin()).sum::<f32>() * (-t * decay).exp() * (t * 400.0).min(1.0)
        })
        .collect();
    norm(&mut v, vol);
    v
}

fn burst(secs: f32, seed: u32, k: f32, decay: f32, vol: f32) -> Vec<f32> {
    let mut v = noise(secs, seed, k);
    for (i, s) in v.iter_mut().enumerate() {
        *s *= (-(i as f32 / RATE as f32) * decay).exp();
    }
    norm(&mut v, vol);
    v
}

fn thunder() -> Vec<f32> {
    let mut v = noise(4.0, 51, 0.02);
    for (i, s) in v.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        *s *= (t * 20.0).min(1.0) * (-t * 0.9).exp();
    }
    norm(&mut v, 0.7);
    v
}

fn ring() -> Vec<f32> {
    let mut v: Vec<f32> = (0..n(1.2))
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let g = if (t * 18.0) as i32 % 2 == 0 { 1.0 } else { 0.0 };
            ((TAU * 1400.0 * t).sin() + (TAU * 1750.0 * t).sin()) * g * if t < 0.9 { 1.0 } else { 0.0 }
        })
        .collect();
    norm(&mut v, 0.3);
    v
}

/// A slow, slightly out of tune song in a jukebox's voice.
fn song(variant: usize) -> Vec<f32> {
    let scales: [[f32; 6]; 3] = [[220.0, 261.6, 293.7, 329.6, 392.0, 440.0], [196.0, 233.1, 261.6, 311.1, 349.2, 392.0], [174.6, 207.7, 233.1, 277.2, 311.1, 349.2]];
    let sc = scales[variant % 3];
    let seq = [0, 2, 3, 2, 4, 3, 2, 0, 1, 2, 3, 5, 4, 3, 2, 1];
    let beat = 0.5;
    let total = seq.len() as f32 * beat;
    let mut out = vec![0.0f32; n(total)];
    for (k, &d) in seq.iter().enumerate() {
        let f = sc[d];
        let st = n(k as f32 * beat);
        for j in 0..n(beat * 1.6) {
            let t = j as f32 / RATE as f32;
            let s = ((TAU * f * t).sin() + 0.4 * (TAU * f * 2.0 * t).sin() * (1.0 + 0.01 * (t * 6.0).sin())) * (-t * 3.0).exp() * (t * 200.0).min(1.0);
            if st + j < out.len() {
                out[st + j] += s * 0.4;
            }
        }
    }
    // Old record: lowpass and crackle.
    lp(&mut out, 0.3);
    let mut r = Rng(77 + variant as u32);
    for s in out.iter_mut() {
        if r.next() > 0.998 {
            *s += r.next() * 0.2;
        }
    }
    norm(&mut out, 0.25);
    out
}

pub struct Audio {
    eng: Option<AudioContext>,
    steps: Vec<Vec<f32>>,
    chime: Vec<f32>,
    pour: Vec<f32>,
    clack: Vec<f32>,
    cash: Vec<f32>,
    ding: Vec<f32>,
    burnt: Vec<f32>,
    blip: Vec<f32>,
    thunder: Vec<f32>,
    ring: Vec<f32>,
    thunk: Vec<f32>,
    ghost: Vec<f32>,
    swell: Vec<f32>,
    ring_t: f32,
    playing_song: Option<usize>,
}

impl Audio {
    pub fn new(mute: bool) -> Self {
        let mut a = Self { eng: None, steps: vec![], chime: vec![], pour: vec![], clack: vec![], cash: vec![], ding: vec![], burnt: vec![], blip: vec![], thunder: vec![], ring: vec![], thunk: vec![], ghost: vec![], swell: vec![], ring_t: 0.0, playing_song: None };
        if mute || std::env::var_os("SMALL_HOURS_MUTE").is_some() {
            return a;
        }
        match AudioContext::new() {
            Ok(mut e) => {
                e.add_track("hum", LoopBuffer::mono(hum(), RATE)).set_gain(0.0);
                e.add_track("rain", LoopBuffer::mono(rain(), RATE)).set_gain(0.0);
                e.add_track("lake", LoopBuffer::mono(lake(), RATE)).set_gain(0.0);
                e.add_track("sizzle", LoopBuffer::mono(sizzle(), RATE)).set_gain(0.0);
                for k in 0..3 {
                    e.add_track(&format!("song{k}"), LoopBuffer::mono(song(k), RATE)).set_gain(0.0);
                }
                a.eng = Some(e);
            }
            Err(err) => {
                log::info!("no audio device ({err}); running silent");
                return a;
            }
        }
        a.steps = (0..4).map(|k| burst(0.12, 100 + k, 0.08 + 0.02 * k as f32, 30.0, 0.35)).collect();
        a.chime = tone(&[880.0, 1318.0], 1.0, 4.0, 0.35);
        a.pour = burst(0.9, 5, 0.3, 2.5, 0.3);
        a.clack = burst(0.08, 6, 0.5, 60.0, 0.4);
        a.cash = tone(&[1568.0, 2093.0], 0.35, 9.0, 0.3);
        a.ding = tone(&[1760.0], 0.9, 3.5, 0.4);
        a.burnt = tone(&[98.0, 103.0], 0.6, 3.0, 0.4);
        a.blip = tone(&[520.0], 0.05, 40.0, 0.2);
        a.thunder = thunder();
        a.ring = ring();
        a.thunk = tone(&[55.0], 0.8, 5.0, 0.7);
        a.ghost = tone(&[233.0, 349.0], 2.5, 1.2, 0.3);
        a.swell = tone(&[110.0, 165.0, 220.0], 2.0, 1.5, 0.3);
        a
    }

    pub fn event(&mut self, e: &Ev, k: usize) {
        let Some(en) = self.eng.as_ref() else { return };
        let play = |b: &[f32]| en.play_samples(b, RATE);
        match e {
            Ev::Step => {
                if let Some(s) = self.steps.get(k % 4) {
                    play(s)
                }
            }
            Ev::DoorChime => play(&self.chime),
            Ev::Pour | Ev::Wash => play(&self.pour),
            Ev::Take | Ev::Put | Ev::Clack => play(&self.clack),
            Ev::Serve | Ev::Order => play(&self.clack),
            Ev::Cash => play(&self.cash),
            Ev::Ding => play(&self.ding),
            Ev::Burnt | Ev::Angry | Ev::Fail => play(&self.burnt),
            Ev::Blip | Ev::SceneStart | Ev::SceneEnd => play(&self.blip),
            Ev::Thunder => play(&self.thunder),
            Ev::Blackout | Ev::Surge => {
                play(&self.thunk);
                play(&self.swell)
            }
            Ev::LightsBack => play(&self.chime),
            Ev::Ghost => play(&self.ghost),
            Ev::NightStart | Ev::Dawn => play(&self.swell),
            Ev::Phone => play(&self.ring),
            Ev::Banner(_) => {}
        }
    }

    pub fn update(&mut self, dt: f32, screen: Screen, sim: &Sim) {
        let Some(e) = self.eng.as_mut() else { return };
        e.update();
        let on = matches!(screen, Screen::Playing | Screen::Paused | Screen::Card | Screen::Title);
        let duck = if screen == Screen::Playing { 1.0 } else { 0.4 };
        let power = if on { (sim.power).max(0.0) } else { 0.0 };
        e.fade_track("hum", 0.35 * power * duck, 0.5);
        e.fade_track("rain", if on { 0.6 * sim.storm * duck } else { 0.0 }, 1.0);
        e.fade_track("lake", if on { (0.15 + sim.water / 100.0 * 0.6) * duck } else { 0.0 }, 1.0);
        let cooking = sim.st.grill.iter().flatten().count() + sim.st.fryer.iter().flatten().count();
        e.fade_track("sizzle", if on && screen == Screen::Playing { (cooking as f32 * 0.2).min(0.6) } else { 0.0 }, 0.3);
        let want = sim.jukebox.map(|(s, _)| s % 3);
        for k in 0..3 {
            e.fade_track(&format!("song{k}"), if want == Some(k) && on { 0.55 * duck } else { 0.0 }, 0.8);
        }
        self.playing_song = want;
        // The phone keeps ringing until answered.
        if sim.phone_ringing.is_some() && screen == Screen::Playing {
            self.ring_t -= dt;
            if self.ring_t <= 0.0 {
                self.ring_t = 2.2;
                e.play_samples(&self.ring, RATE);
            }
        }
    }

    pub fn set_volume(&mut self, v: f32) {
        if let Some(e) = self.eng.as_mut() {
            e.set_music_volume(v);
            e.set_sfx_volume(v);
        }
    }
}
