//! Procedural sound: bubbling boil, a low drone, steam hiss; footsteps,
//! heartbeat, screams and clicks as one-shots. No device = silent.

use dust_engine::audio::{AudioContext, LoopBuffer};

use crate::sim::{CookMode, Event, Sim, Victim};

pub const RATE: u32 = 22_050;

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

fn lowpass(buf: &mut [f32], k: f32) {
    let mut y = 0.0;
    for _ in 0..2 {
        for s in buf.iter_mut() {
            y += (*s - y) * k;
            *s = y;
        }
    }
}

fn norm(buf: &mut [f32], peak: f32) {
    let m = buf.iter().fold(0.0f32, |a, b| a.max(b.abs())).max(1e-6);
    buf.iter_mut().for_each(|s| *s *= peak / m);
}

pub fn synth_boil(secs: f32) -> Vec<f32> {
    let len = n(secs);
    let mut r = Rng(0xB011);
    let mut out: Vec<f32> = (0..len).map(|_| r.next()).collect();
    lowpass(&mut out, 0.03);
    for _ in 0..(secs * 14.0) as usize {
        let at = ((r.next() * 0.5 + 0.5) * len as f32) as usize;
        let f = 120.0 + 200.0 * (r.next() * 0.5 + 0.5);
        let dur = n(0.06);
        for k in 0..dur {
            let env = (1.0 - k as f32 / dur as f32).powi(2);
            let ph = k as f32 / RATE as f32;
            out[(at + k) % len] += (ph * f * std::f32::consts::TAU * (1.0 + ph * 8.0)).sin() * 0.4 * env;
        }
    }
    norm(&mut out, 0.6);
    out
}

pub fn synth_drone(secs: f32) -> Vec<f32> {
    let len = n(secs);
    let w = std::f32::consts::TAU / secs;
    let mut out: Vec<f32> = (0..len)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let a = (t * 41.0 * w * secs / 41.0 * 0.0 + t * std::f32::consts::TAU * 41.0).sin();
            let b = (t * std::f32::consts::TAU * 43.0 + (w * t * 3.0).sin()).sin();
            let c = (t * std::f32::consts::TAU * 62.0).sin() * 0.3 * (w * 2.0 * t).sin().abs();
            a * 0.5 + b * 0.4 + c
        })
        .collect();
    norm(&mut out, 0.5);
    out
}

pub fn synth_hiss(secs: f32) -> Vec<f32> {
    let len = n(secs);
    let mut r = Rng(0x5173);
    let mut out: Vec<f32> = (0..len).map(|_| r.next()).collect();
    let mut lo = out.clone();
    lowpass(&mut lo, 0.25);
    for (o, l) in out.iter_mut().zip(lo) {
        *o = l;
    }
    norm(&mut out, 0.5);
    out
}

pub fn synth_step(v: u32) -> Vec<f32> {
    let mut r = Rng(0x57E9 + v * 977);
    let len = n(0.14);
    let mut out: Vec<f32> = (0..len).map(|i| r.next() * (1.0 - i as f32 / len as f32).powi(3)).collect();
    lowpass(&mut out, 0.12 + 0.02 * v as f32);
    norm(&mut out, 0.5);
    out
}

pub fn synth_heart() -> Vec<f32> {
    let len = n(0.9);
    let mut out = vec![0.0f32; len];
    for (at, amp) in [(0.0f32, 1.0f32), (0.28, 0.7)] {
        let s = n(at);
        for k in 0..n(0.18) {
            let t = k as f32 / RATE as f32;
            out[s + k] += (t * std::f32::consts::TAU * 55.0).sin() * (1.0 - t / 0.18).powi(2) * amp;
        }
    }
    norm(&mut out, 0.8);
    out
}

pub fn synth_scream(v: u32) -> Vec<f32> {
    let secs = 0.9;
    let len = n(secs);
    let mut r = Rng(0x5C4 + v);
    let mut ph = 0.0f32;
    let mut out: Vec<f32> = (0..len)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let f = 520.0 + 380.0 * (t * 6.0).sin() + 300.0 * t + v as f32 * 40.0;
            ph += f / RATE as f32;
            let saw = (ph.fract() * 2.0 - 1.0) * 0.6;
            let env = (t * 30.0).min(1.0) * (1.0 - t / secs).max(0.0);
            (saw + r.next() * 0.35) * env
        })
        .collect();
    lowpass(&mut out, 0.35);
    norm(&mut out, 0.7);
    out
}

pub fn synth_click() -> Vec<f32> {
    let len = n(0.08);
    let mut out: Vec<f32> = (0..len).map(|i| (i as f32 * 0.6).sin() * (1.0 - i as f32 / len as f32).powi(3)).collect();
    norm(&mut out, 0.5);
    out
}

pub fn synth_sting() -> Vec<f32> {
    let secs = 1.6;
    let len = n(secs);
    let mut out: Vec<f32> = (0..len)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let env = (1.0 - t / secs).powi(2);
            ((t * std::f32::consts::TAU * 98.0).sin() + (t * std::f32::consts::TAU * 104.0).sin() + 0.4 * (t * std::f32::consts::TAU * 311.0).sin()) * env
        })
        .collect();
    norm(&mut out, 0.7);
    out
}

pub fn synth_quack() -> Vec<f32> {
    let secs = 0.35;
    let len = n(secs);
    let mut ph = 0.0f32;
    let mut out: Vec<f32> = (0..len)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let f = 620.0 - 260.0 * (t / secs) + 40.0 * (t * 60.0).sin();
            ph += f / RATE as f32;
            let sq = if ph.fract() < 0.5 { 1.0 } else { -1.0 };
            let env = (t * 80.0).min(1.0) * (1.0 - t / secs).max(0.0);
            sq * 0.5 * env
        })
        .collect();
    lowpass(&mut out, 0.5);
    norm(&mut out, 0.7);
    out
}

pub fn synth_slip() -> Vec<f32> {
    let secs = 0.7;
    let len = n(secs);
    let mut ph = 0.0f32;
    let mut out: Vec<f32> = (0..len)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let f = 200.0 + 900.0 * (t / secs).powf(0.7) * (1.0 - (t / secs));
            ph += f / RATE as f32;
            (ph * std::f32::consts::TAU).sin() * (1.0 - t / secs).max(0.0)
        })
        .collect();
    norm(&mut out, 0.6);
    out
}

pub struct Audio {
    engine: Option<AudioContext>,
    steps: Vec<Vec<f32>>,
    heart: Vec<f32>,
    screams: Vec<Vec<f32>>,
    click: Vec<f32>,
    sting: Vec<f32>,
    quack: Vec<f32>,
    slip: Vec<f32>,
    count: usize,
    beat: f32,
}

impl Audio {
    pub fn new() -> Self {
        let silent = Self { engine: None, steps: vec![], heart: vec![], screams: vec![], click: vec![], sting: vec![], quack: vec![], slip: vec![], count: 0, beat: 0.0 };
        if std::env::var_os("SCALD_SHOTS").is_some() || std::env::var_os("SCALD_MUTE").is_some() {
            return silent;
        }
        let mut e = match AudioContext::new() {
            Ok(e) => e,
            Err(err) => {
                log::info!("no audio device ({err}); running silent");
                return silent;
            }
        };
        e.add_track("boil", LoopBuffer::mono(synth_boil(8.0), RATE)).set_gain(0.0);
        e.add_track("drone", LoopBuffer::mono(synth_drone(8.0), RATE)).set_gain(0.0);
        e.add_track("hiss", LoopBuffer::mono(synth_hiss(4.0), RATE)).set_gain(0.0);
        Self { engine: Some(e), steps: (0..4).map(synth_step).collect(), heart: synth_heart(), screams: (0..3).map(synth_scream).collect(), click: synth_click(), sting: synth_sting(), quack: synth_quack(), slip: synth_slip(), count: 0, beat: 0.0 }
    }

    pub fn set_volume(&mut self, v: f32) {
        if let Some(e) = self.engine.as_mut() {
            e.set_music_volume(v);
            e.set_sfx_volume(v);
        }
    }

    pub fn on_event(&mut self, ev: Event) {
        let Some(e) = self.engine.as_ref() else { return };
        self.count += 1;
        match ev {
            Event::Step => e.play_samples(&self.steps[self.count % self.steps.len()], RATE),
            Event::Scream | Event::Caught => e.play_samples(&self.screams[self.count % self.screams.len()], RATE),
            Event::Click | Event::Pickup | Event::Locker | Event::Note | Event::Soap => e.play_samples(&self.click, RATE),
            Event::Quack => e.play_samples(&self.quack, RATE),
            Event::Slip | Event::Shove => e.play_samples(&self.slip, RATE),
            Event::Spotted | Event::NightStart | Event::Ending | Event::Winch | Event::Free => e.play_samples(&self.sting, RATE),
        }
    }

    pub fn update(&mut self, dt: f32, sim: &Sim, viewer: usize, playing: bool) {
        let me = &sim.players[viewer];
        let Some(e) = self.engine.as_mut() else { return };
        e.update();
        let duck = if playing { 1.0 } else { 0.5 };
        let near = (1.0 - (me.pos.distance(crate::sim::CAULDRON) - 1.5) / 9.0).clamp(0.0, 1.0);
        e.fade_track("boil", (0.15 + 0.55 * near + 0.3 * sim.lowered) * duck, 0.5);
        e.fade_track("drone", (0.2 + 0.4 * me.dread) * duck, 1.0);
        let jet = crate::sim::jets().iter().enumerate().filter(|(i, _)| crate::sim::jet_on(*i, sim.time)).map(|(_, j)| 1.0 - (me.pos.distance(*j) / 9.0).clamp(0.0, 1.0)).fold(0.0f32, f32::max);
        e.fade_track("hiss", 0.6 * jet * duck, 0.2);
        // Heartbeat speeds up when hunted or hurt.
        let hunted = sim.cook.mode == CookMode::Chase || me.chained || sim.victim == Victim::Lowering && sim.lowered > 0.5;
        let rate = 0.7 + 1.6 * (me.skin * 0.6 + if hunted { 0.7 } else { 0.0 });
        if playing && (hunted || me.skin > 0.35) {
            self.beat -= dt;
            if self.beat <= 0.0 {
                self.beat = 1.0 / rate;
                e.play_samples(&self.heart, RATE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean(v: &[f32]) {
        assert!(v.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        assert!(v.iter().any(|s| s.abs() > 0.05), "silent buffer");
    }

    #[test]
    fn sounds_are_valid() {
        for v in 0..3 {
            clean(&synth_scream(v));
        }
        for v in 0..4 {
            clean(&synth_step(v));
        }
        clean(&synth_heart());
        clean(&synth_click());
        clean(&synth_sting());
        clean(&synth_quack());
        clean(&synth_slip());
        for b in [synth_boil(2.0), synth_drone(2.0), synth_hiss(2.0)] {
            clean(&b);
        }
    }
}
