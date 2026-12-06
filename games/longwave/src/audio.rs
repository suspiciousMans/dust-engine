//! Procedural sound: wind that follows height and gusts, rain, the mast's
//! hum, steel clanks, thunder, radio blips. No audio files; with no device
//! the game runs silent.

use dust_engine::audio::{AudioContext, LoopBuffer};

use crate::sim::{Event, Sim};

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

fn len(secs: f32) -> usize {
    (secs * RATE as f32) as usize
}

fn lowpass_loop(buf: &mut [f32], k: f32) {
    let mut y = 0.0;
    for _ in 0..2 {
        for s in buf.iter_mut() {
            y += (*s - y) * k;
            *s = y;
        }
    }
}

fn normalize(buf: &mut [f32], peak: f32) {
    let m = buf.iter().fold(0.0f32, |a, b| a.max(b.abs())).max(1e-6);
    for s in buf.iter_mut() {
        *s *= peak / m;
    }
}

pub fn synth_wind(secs: f32) -> Vec<f32> {
    let n = len(secs);
    let mut rng = Rng(0x9E3779B9);
    let mut a: Vec<f32> = (0..n).map(|_| rng.next()).collect();
    let mut b = a.clone();
    lowpass_loop(&mut a, 0.012);
    lowpass_loop(&mut b, 0.06);
    let w = std::f32::consts::TAU / secs;
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let swell = 0.5 + 0.5 * (w * 2.0 * t).sin() * (w * 3.0 * t + 1.0).sin().abs();
            a[i] * 2.4 + b[i] * 1.1 * swell
        })
        .collect();
    normalize(&mut out, 0.5);
    out
}

pub fn synth_rain(secs: f32) -> Vec<f32> {
    let n = len(secs);
    let mut rng = Rng(0xC0FFEE11);
    let mut a: Vec<f32> = (0..n).map(|_| rng.next()).collect();
    lowpass_loop(&mut a, 0.55);
    normalize(&mut a, 0.35);
    a
}

/// The mast's own hum: two close low tones beating.
pub fn synth_hum(secs: f32) -> Vec<f32> {
    let n = len(secs);
    let w = std::f32::consts::TAU / secs;
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let f1 = (secs * 55.0).round() / secs;
            let f2 = (secs * 55.5).round() / secs;
            (t * f1 * std::f32::consts::TAU).sin() * 0.6 + (t * f2 * std::f32::consts::TAU).sin() * 0.4 + (w * 3.0 * t).sin() * 0.1
        })
        .collect();
    normalize(&mut out, 0.3);
    out
}

fn env(i: usize, n: usize, attack: f32, pow: f32) -> f32 {
    let t = i as f32 / n.max(1) as f32;
    (t / attack.max(1e-4)).min(1.0) * (1.0 - t).max(0.0).powf(pow)
}

pub fn synth_tone(freq: f32, secs: f32, vol: f32) -> Vec<f32> {
    let n = len(secs);
    (0..n).map(|i| (i as f32 / RATE as f32 * freq * std::f32::consts::TAU).sin() * vol * env(i, n, 0.02, 2.0)).collect()
}

/// Steel hit by a hand or boot; `hard` is a bigger body.
pub fn synth_clank(hard: bool, variant: u32) -> Vec<f32> {
    let n = len(if hard { 0.35 } else { 0.16 });
    let mut rng = Rng(0xABCD ^ variant.wrapping_mul(7919));
    let f = (if hard { 180.0 } else { 420.0 }) * (1.0 + variant as f32 * 0.11);
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let e = env(i, n, 0.005, 3.0);
            ((t * f * std::f32::consts::TAU).sin() * 0.5 + (t * f * 2.76 * std::f32::consts::TAU).sin() * 0.3 + rng.next() * 0.15) * e * 0.8
        })
        .collect()
}

pub fn synth_thunder(secs: f32) -> Vec<f32> {
    let n = len(secs);
    let mut rng = Rng(0x7777);
    let mut a: Vec<f32> = (0..n).map(|_| rng.next()).collect();
    lowpass_loop(&mut a, 0.02);
    for (i, s) in a.iter_mut().enumerate() {
        let t = i as f32 / n as f32;
        *s *= (t * 40.0).min(1.0) * (1.0 - t).powf(1.6);
    }
    normalize(&mut a, 0.9);
    a
}

pub fn synth_whine(secs: f32) -> Vec<f32> {
    let n = len(secs);
    (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let f = 1200.0 + t * 900.0;
            (t * f * std::f32::consts::TAU).sin() * 0.25 * (i as f32 / n as f32).min(1.0)
        })
        .collect()
}

pub fn synth_blip(deep: bool) -> Vec<f32> {
    synth_tone(if deep { 330.0 } else { 880.0 }, 0.06, 0.4)
}

pub fn synth_squelch() -> Vec<f32> {
    let n = len(0.12);
    let mut rng = Rng(0x4242);
    (0..n).map(|i| rng.next() * 0.25 * env(i, n, 0.02, 1.5)).collect()
}

pub struct Audio {
    engine: Option<AudioContext>,
    clank: Vec<Vec<f32>>,
    thud: Vec<f32>,
    thunder: Vec<f32>,
    whine: Vec<f32>,
    blip: Vec<f32>,
    deep: Vec<f32>,
    squelch: Vec<f32>,
    count: usize,
    pub volume: f32,
}

impl Audio {
    pub fn new(mute: bool) -> Self {
        let mut a = Self { engine: None, clank: vec![], thud: vec![], thunder: vec![], whine: vec![], blip: vec![], deep: vec![], squelch: vec![], count: 0, volume: 0.8 };
        if mute {
            return a;
        }
        match AudioContext::new() {
            Ok(mut e) => {
                e.add_track("wind", LoopBuffer::mono(synth_wind(12.0), RATE)).set_gain(0.0);
                e.add_track("rain", LoopBuffer::mono(synth_rain(6.0), RATE)).set_gain(0.0);
                e.add_track("hum", LoopBuffer::mono(synth_hum(4.0), RATE)).set_gain(0.0);
                a.engine = Some(e);
                a.clank = (0..4).map(|v| synth_clank(false, v)).collect();
                a.thud = synth_clank(true, 1);
                a.thunder = synth_thunder(3.5);
                a.whine = synth_whine(2.5);
                a.blip = synth_blip(false);
                a.deep = synth_blip(true);
                a.squelch = synth_squelch();
            }
            Err(err) => log::info!("no audio device ({err}); running silent"),
        }
        a
    }

    pub fn set_volume(&mut self, v: f32) {
        self.volume = v;
        if let Some(e) = self.engine.as_mut() {
            e.set_music_volume(v);
            e.set_sfx_volume(v);
        }
    }

    pub fn on_event(&mut self, e: &Event) {
        let Some(eng) = self.engine.as_ref() else { return };
        self.count += 1;
        let c = self.count;
        match e {
            Event::Grab(_) => eng.play_samples(&self.clank[c % self.clank.len()], RATE),
            Event::Step(_) => eng.play_samples(&self.clank[c % self.clank.len()], RATE - 4000),
            Event::Clip | Event::Unclip => eng.play_samples(&self.clank[1], RATE + 6000),
            Event::Snap | Event::Land { .. } | Event::Jolt | Event::Shock => eng.play_samples(&self.thud, RATE),
            Event::Thunder(_) | Event::Strike { .. } => eng.play_samples(&self.thunder, RATE),
            Event::StrikeWarn => eng.play_samples(&self.whine, RATE),
            Event::Blip | Event::TaskTick => eng.play_samples(&self.blip, RATE),
            Event::Choice | Event::SceneStart | Event::TapeGot(_) | Event::LogRead(_) => eng.play_samples(&self.deep, RATE),
            Event::RadioLine(_) => eng.play_samples(&self.squelch, RATE),
            Event::TaskTone(k) => eng.play_samples(&synth_tone([262.0, 330.0, 392.0, 523.0][(*k as usize) % 4], 0.35, 0.5), RATE),
            Event::TaskDone(_) | Event::Landing(_) | Event::EndingStart => eng.play_samples(&synth_tone(220.0, 1.2, 0.5), RATE),
            _ => {}
        }
    }

    pub fn update(&mut self, sim: Option<&Sim>, paused: bool) {
        let Some(e) = self.engine.as_mut() else { return };
        e.update();
        let duck = if paused { 0.4 } else { 1.0 };
        let (wind, rain, hum) = match sim {
            Some(s) => {
                let w = s.weather();
                let sheltered = if s.in_shelter() { 0.3 } else { 1.0 };
                ((0.25 + 0.5 * w.wind + 0.3 * w.gust) * (1.0 - 0.8 * w.eye) * sheltered, w.rain * (1.0 - w.eye) * sheltered * 0.7, 0.2 + 0.5 * (s.charge * 1.0).min(1.0) + 0.3 * w.eye)
            }
            None => (0.3, 0.15, 0.1),
        };
        e.fade_track("wind", wind.clamp(0.0, 1.0) * duck, 0.4);
        e.fade_track("rain", rain.clamp(0.0, 1.0) * duck, 0.5);
        e.fade_track("hum", hum.clamp(0.0, 1.0) * duck * 0.5, 0.8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_are_valid() {
        let all = [synth_wind(2.0), synth_rain(2.0), synth_hum(2.0), synth_clank(true, 1), synth_clank(false, 2), synth_thunder(1.0), synth_whine(1.0), synth_blip(true), synth_squelch()];
        for v in all {
            assert!(v.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
            assert!(v.iter().any(|s| s.abs() > 0.02));
        }
    }
}
