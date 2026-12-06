//! Procedural sound: wind, fire, a low drone and the echo layer are
//! synthesized at start-up into seamless loops and mixed with the engine's
//! track bank. With no audio device the game simply runs silent.

use dust_engine::audio::{AudioContext, LoopBuffer};

use crate::sim::{Event, Sim, WalkerMode};
use crate::Screen;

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

/// One-pole lowpass run twice over the buffer so the loop point is seamless.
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
    lowpass_loop(&mut b, 0.05);
    let w = std::f32::consts::TAU / secs;
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            // Whole numbers of cycles per loop keep the swell seamless.
            let swell = 0.55 + 0.45 * (w * 2.0 * t).sin() * (w * 3.0 * t + 1.0).sin().abs();
            a[i] * 2.4 + b[i] * 0.9 * swell
        })
        .collect();
    normalize(&mut out, 0.5);
    out
}

pub fn synth_fire(secs: f32) -> Vec<f32> {
    let n = len(secs);
    let mut rng = Rng(0xC0FFEE11);
    let mut rumble: Vec<f32> = (0..n).map(|_| rng.next()).collect();
    lowpass_loop(&mut rumble, 0.02);
    let mut out: Vec<f32> = rumble.iter().map(|v| v * 1.2).collect();
    // Crackles: short decaying noise bursts at random moments.
    let pops = (secs * 7.0) as usize;
    for _ in 0..pops {
        let at = ((rng.next() * 0.5 + 0.5) * n as f32) as usize;
        let amp = 0.3 + 0.7 * (rng.next() * 0.5 + 0.5);
        let dur = len(0.01 + 0.03 * (rng.next() * 0.5 + 0.5));
        for k in 0..dur {
            let env = (1.0 - k as f32 / dur as f32).powi(3);
            let i = (at + k) % n;
            out[i] += rng.next() * amp * env;
        }
    }
    normalize(&mut out, 0.6);
    out
}

/// A slow minor chord with a flat sixth: whole cycles per loop, so it loops cleanly.
pub fn synth_drone(secs: f32) -> Vec<f32> {
    let n = len(secs);
    let base = 55.0f32;
    // Frequencies snapped to whole cycles over the loop.
    let snap = |f: f32| (f * secs).round() / secs;
    let notes = [(snap(base), 0.5), (snap(base * 1.5), 0.3), (snap(base * 1.2), 0.22), (snap(base * 2.0), 0.18), (snap(base * 3.2), 0.07)];
    let mut out = vec![0.0; n];
    for (i, o) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        let breathe = 0.75 + 0.25 * (std::f32::consts::TAU * t / secs * 2.0).sin();
        for (j, (f, a)) in notes.iter().enumerate() {
            let det = 1.0 + (j as f32 - 2.0) * 0.0;
            *o += (std::f32::consts::TAU * f * det * t + j as f32).sin() * a * breathe;
        }
    }
    normalize(&mut out, 0.45);
    out
}

/// The echo layer: a shimmer of high partials over a slow pulse.
pub fn synth_echo(secs: f32) -> Vec<f32> {
    let n = len(secs);
    let snap = |f: f32| (f * secs).round() / secs;
    let tones = [snap(440.0), snap(659.3), snap(880.0), snap(1318.5)];
    let beat = snap(1.0) .max(1.0 / secs);
    let mut out = vec![0.0; n];
    for (i, o) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        let mut v = 0.0;
        for (j, f) in tones.iter().enumerate() {
            let trem = 0.5 + 0.5 * (std::f32::consts::TAU * (j as f32 + 1.0) / secs * 2.0 * t + j as f32 * 1.7).sin();
            v += (std::f32::consts::TAU * f * t).sin() * trem * (0.4 / (j as f32 + 1.0));
        }
        let pulse = (std::f32::consts::TAU * beat * 4.0 * t).sin().max(0.0).powi(8);
        *o = v * 0.6 + (std::f32::consts::TAU * 48.0f32.max(1.0 / secs) * t).sin() * pulse * 0.5;
    }
    normalize(&mut out, 0.4);
    out
}

/// A footstep: a short low thump (soft ground) or a bright ring (steel).
pub fn synth_step(metal: bool, variant: u32) -> Vec<f32> {
    let n = len(if metal { 0.22 } else { 0.11 });
    let mut rng = Rng(0xA5A5_0001 ^ variant.wrapping_mul(2654435761));
    let mut noise: Vec<f32> = (0..n).map(|_| rng.next()).collect();
    let mut y = 0.0;
    let k = if metal { 0.5 } else { 0.07 + 0.02 * (variant % 3) as f32 };
    for s in noise.iter_mut() {
        y += (*s - y) * k;
        *s = y;
    }
    let ring = 1100.0 + 140.0 * (variant % 4) as f32;
    let mut out: Vec<f32> = noise
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let t = i as f32 / RATE as f32;
            let env = (-t * if metal { 22.0 } else { 38.0 }).exp();
            let body = if metal { (std::f32::consts::TAU * ring * t).sin() * 0.5 } else { (std::f32::consts::TAU * 70.0 * t).sin() * 0.6 };
            (v * 1.8 + body) * env
        })
        .collect();
    normalize(&mut out, if metal { 0.35 } else { 0.4 });
    out
}

/// A rising chime for the lantern path.
pub fn synth_chime() -> Vec<f32> {
    let n = len(1.6);
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let env = (-t * 2.6).exp() * (t * 60.0).min(1.0);
            let mut v = 0.0;
            for (j, f) in [440.0f32, 660.0, 880.0, 1320.0].iter().enumerate() {
                let on = ((t - j as f32 * 0.18) * 30.0).clamp(0.0, 1.0);
                v += (std::f32::consts::TAU * f * t).sin() * on * (0.5 / (j as f32 + 1.0));
            }
            v * env
        })
        .collect();
    normalize(&mut out, 0.4);
    out
}

/// A soft glassy tick for menu/choice movement (`deep` = the confirm tone).
pub fn synth_blip(deep: bool) -> Vec<f32> {
    let n = len(0.35);
    let f0 = if deep { 330.0f32 } else { 660.0 };
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let env = (-t * 16.0).exp() * (t * 400.0).min(1.0);
            ((std::f32::consts::TAU * f0 * t).sin() + 0.35 * (std::f32::consts::TAU * f0 * 2.0 * t).sin()) * env
        })
        .collect();
    normalize(&mut out, 0.22);
    out
}

/// A low swell as an echo begins.
pub fn synth_swell() -> Vec<f32> {
    let n = len(3.0);
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let env = (t / 1.2).min(1.0) * (-(t - 1.2).max(0.0) * 1.1).exp();
            ((std::f32::consts::TAU * 55.0 * t).sin() + 0.5 * (std::f32::consts::TAU * 82.5 * t).sin() + 0.2 * (std::f32::consts::TAU * 330.0 * t).sin()) * env
        })
        .collect();
    normalize(&mut out, 0.5);
    out
}

/// A far-off bell: inharmonic partials, long decay, dulled by distance.
pub fn synth_bell() -> Vec<f32> {
    let n = len(6.0);
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let mut v = 0.0;
            for (j, (f, a, d)) in [(196.0f32, 1.0f32, 0.7f32), (392.0 * 1.19, 0.5, 1.0), (392.0 * 2.0, 0.35, 1.4), (392.0 * 2.76, 0.2, 2.0), (392.0 * 4.1, 0.1, 3.0)].iter().enumerate() {
                v += (std::f32::consts::TAU * f * t).sin() * a * (-t * d).exp() * (1.0 + 0.002 * j as f32);
            }
            v * (t * 80.0).min(1.0)
        })
        .collect();
    let mut y = 0.0;
    for s in out.iter_mut() {
        y += (*s - y) * 0.22;
        *s = y;
    }
    normalize(&mut out, 0.2);
    out
}

/// Slow iron groaning under its own weight.
pub fn synth_creak() -> Vec<f32> {
    let n = len(2.6);
    let mut r = Rng(0x51ED);
    let mut ph = 0.0f32;
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let f = 90.0 + 55.0 * (t * 1.3).sin() + 30.0 * (t * 4.1).sin() + 12.0 * r.next();
            ph += std::f32::consts::TAU * f / RATE as f32;
            let env = (t * 3.0).min(1.0) * (-(t - 0.6).max(0.0) * 1.4).exp();
            (ph.sin() * 0.6 + (ph * 2.0).sin() * 0.25 + r.next() * 0.1) * env
        })
        .collect();
    normalize(&mut out, 0.17);
    out
}

/// A distant single voice, one held note that breaks off.
pub fn synth_voice() -> Vec<f32> {
    let n = len(3.2);
    let mut ph = 0.0f32;
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let f = 233.0 * (1.0 + 0.012 * (t * 5.2).sin()) * (1.0 - 0.05 * (t / 3.2));
            ph += std::f32::consts::TAU * f / RATE as f32;
            let mut v = 0.0;
            for h in 1..8 {
                let form = (-((f * h as f32 - 700.0) / 350.0).powi(2)).exp() + 0.6 * (-((f * h as f32 - 1200.0) / 400.0).powi(2)).exp();
                v += (ph * h as f32).sin() * form / h as f32;
            }
            let env = (t * 2.2).min(1.0) * if t > 2.1 { (-(t - 2.1) * 9.0).exp() } else { 1.0 };
            v * env
        })
        .collect();
    let mut y = 0.0;
    for s in out.iter_mut() {
        y += (*s - y) * 0.3;
        *s = y;
    }
    normalize(&mut out, 0.13);
    out
}

/// A slow lap of water against wood.
pub fn synth_lap() -> Vec<f32> {
    let n = len(3.0);
    let mut r = Rng(0x9A7);
    let mut y = 0.0;
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            y += (r.next() - y) * 0.06;
            let env = (-((t - 1.0) / 0.5).powi(2)).exp() + 0.5 * (-((t - 2.1) / 0.45).powi(2)).exp();
            y * env
        })
        .collect();
    normalize(&mut out, 0.22);
    out
}

/// Two slow low thuds, a pulse felt more than heard.
pub fn synth_heartbeat() -> Vec<f32> {
    let n = len(1.6);
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let thud = |t0: f32, f: f32| {
                let x = t - t0;
                if x < 0.0 { 0.0 } else { (std::f32::consts::TAU * f * x).sin() * (-x * 14.0).exp() * (x * 300.0).min(1.0) }
            };
            thud(0.0, 55.0) + 0.7 * thud(0.32, 48.0)
        })
        .collect();
    normalize(&mut out, 0.45);
    out
}


/// Three knocks on wood.
pub fn synth_knock() -> Vec<f32> {
    let n = len(1.1);
    let mut r = Rng(0x4B0C);
    let mut out = vec![0.0f32; n];
    for k in 0..3 {
        let at = len(0.05 + k as f32 * 0.3);
        for i in 0..len(0.2) {
            let t = i as f32 / RATE as f32;
            let env = (-t * 28.0).exp();
            if at + i < n {
                out[at + i] += ((std::f32::consts::TAU * (150.0 - 18.0 * k as f32) * t).sin() * 0.8 + r.next() * 0.25) * env;
            }
        }
    }
    normalize(&mut out, 0.5);
    out
}

/// Ice talking under a boot: a dry crack and a falling whine.
pub fn synth_crack() -> Vec<f32> {
    let n = len(0.9);
    let mut r = Rng(0xC4AC);
    let mut ph = 0.0f32;
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let f = 1800.0 * (-t * 3.0).exp() + 120.0;
            ph += std::f32::consts::TAU * f / RATE as f32;
            let click = r.next() * (-t * 60.0).exp();
            (ph.sin() * 0.35 * (-t * 4.0).exp() + click) * (t * 800.0).min(1.0)
        })
        .collect();
    normalize(&mut out, 0.4);
    out
}

/// Paper catching: a soft flare of noise.
pub fn synth_burn() -> Vec<f32> {
    let n = len(1.2);
    let mut r = Rng(0xB0A1);
    let mut y = 0.0;
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            y += (r.next() - y) * 0.2;
            y * (t * 20.0).min(1.0) * (-t * 2.8).exp()
        })
        .collect();
    normalize(&mut out, 0.35);
    out
}

pub struct Audio {
    engine: Option<AudioContext>,
    steps: Vec<Vec<f32>>,
    chime: Vec<f32>,
    swell: Vec<f32>,
    blip: Vec<f32>,
    choice: Vec<f32>,
    knock: Vec<f32>,
    crack: Vec<f32>,
    burn: Vec<f32>,
    count: usize,
    ambient: Vec<Vec<f32>>,
    next_ambient: f32,
    heart: Vec<f32>,
}

impl Audio {
    fn silent() -> Self {
        Self { engine: None, steps: Vec::new(), chime: Vec::new(), swell: Vec::new(), blip: Vec::new(), choice: Vec::new(), knock: Vec::new(), crack: Vec::new(), burn: Vec::new(), count: 0, ambient: Vec::new(), next_ambient: 1e9, heart: Vec::new() }
    }

    pub fn new() -> Self {
        if std::env::var_os("UNDELIVERED_SHOTS").is_some() || std::env::var_os("UNDELIVERED_MUTE").is_some() {
            return Self::silent();
        }
        let engine = match AudioContext::new() {
            Ok(mut e) => {
                e.add_track("wind", LoopBuffer::mono(synth_wind(12.0), RATE)).set_gain(0.0);
                e.add_track("fire", LoopBuffer::mono(synth_fire(6.0), RATE)).set_gain(0.0);
                e.add_track("drone", LoopBuffer::mono(synth_drone(12.0), RATE)).set_gain(0.0);
                e.add_track("echo", LoopBuffer::mono(synth_echo(12.0), RATE)).set_gain(0.0);
                Some(e)
            }
            Err(err) => {
                log::info!("no audio device ({err}); running silent");
                None
            }
        };
        if engine.is_none() {
            return Self::silent();
        }
        Self {
            engine,
            steps: (0..6).map(|v| synth_step(false, v)).collect(),
            chime: synth_chime(),
            swell: synth_swell(),
            blip: synth_blip(false),
            choice: synth_blip(true),
            knock: synth_knock(),
            crack: synth_crack(),
            burn: synth_burn(),
            count: 0,
            ambient: vec![synth_bell(), synth_creak(), synth_voice(), synth_lap()],
            next_ambient: 14.0,
            heart: synth_heartbeat(),
        }
    }

    pub fn set_volume(&mut self, v: f32) {
        if let Some(e) = self.engine.as_mut() {
            e.set_music_volume(v);
            e.set_sfx_volume(v);
        }
    }

    pub fn on_event(&mut self, e: Event) {
        let Some(eng) = self.engine.as_ref() else { return };
        self.count += 1;
        match e {
            Event::Footstep => {
                if let Some(s) = self.steps.get(self.count % self.steps.len().max(1)) {
                    eng.play_samples(s, RATE);
                }
            }
            Event::Pickup | Event::Blip | Event::NoteRead | Event::Rule | Event::LanternOn | Event::Flask => eng.play_samples(&self.blip, RATE),
            Event::Choice | Event::SceneStart | Event::GuideDone => eng.play_samples(&self.choice, RATE),
            Event::Fire | Event::Burned => eng.play_samples(&self.burn, RATE),
            Event::Knock => eng.play_samples(&self.knock, RATE),
            Event::Delivered | Event::Dusk | Event::Autosave => eng.play_samples(&self.chime, RATE),
            Event::IceCrack | Event::Plunge => eng.play_samples(&self.crack, RATE),
            Event::WalkerSeen => eng.play_samples(&self.heart, RATE),
            Event::Flare => {
                eng.play_samples(&self.chime, RATE);
                eng.play_samples(&self.swell, RATE);
            }
            Event::Taken | Event::Collapse | Event::StormStart | Event::EndingStart | Event::Travel(_) => eng.play_samples(&self.swell, RATE),
            _ => {}
        }
    }

    pub fn update(&mut self, _dt: f32, screen: Screen, sim: &Sim) {
        let Some(e) = self.engine.as_mut() else { return };
        e.update();
        let paused = !matches!(screen, Screen::Playing | Screen::Title);
        let warm = (sim.warm_source(sim.player.pos) > 0.0) as u8 as f32;
        let near_fire = sim.fires.iter().map(|f| f.pos.distance(sim.player.pos)).chain(sim.world.stations.iter().map(|s| s.hearth.distance(sim.player.pos))).fold(99.0f32, f32::min);
        let fire = ((1.0 - (near_fire - 3.0) / 22.0).clamp(0.0, 1.0)).max(warm * 0.6);
        let duck = if paused { 0.45 } else { 1.0 };
        let hush = sim.walkers.iter().filter(|w| !w.friend() && w.mode != WalkerMode::Stunned).map(|w| 1.0 - (w.pos.distance(sim.player.pos) / 40.0).clamp(0.0, 1.0)).fold(0.0f32, f32::max);
        e.fade_track("wind", (0.35 + 0.5 * sim.storm + 0.1 * sim.night) * duck * (1.0 - 0.5 * fire), 0.6);
        e.fade_track("fire", 0.7 * fire * duck, 0.4);
        e.fade_track("drone", (0.2 + 0.25 * sim.night + 0.2 * sim.pressure()) * duck, 1.2);
        e.fade_track("echo", 0.5 * hush * duck, 0.8);
        if !paused && sim.time > self.next_ambient && !self.ambient.is_empty() && sim.dialogue.is_none() {
            let h = ((sim.time * 12.9898).sin() * 43758.5453).fract().abs();
            let pick = (h * 4.0) as usize % 4;
            e.play_samples(&self.ambient[pick], RATE);
            self.next_ambient = sim.time + 22.0 + h * 38.0;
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
    fn effects_are_valid() {
        for v in 0..6 {
            clean(&synth_step(false, v));
        }
        clean(&synth_knock());
        clean(&synth_crack());
        clean(&synth_burn());
        clean(&synth_chime());
        clean(&synth_swell());
        clean(&synth_blip(false));
        clean(&synth_blip(true));
        clean(&synth_heartbeat());
        for b in [synth_bell(), synth_creak(), synth_voice(), synth_lap()] {
            clean(&b);
        }
        // Variants differ, so steps do not machine-gun.
        assert_ne!(synth_step(false, 0), synth_step(false, 1));
    }

    #[test]
    fn loops_are_valid_and_seamless() {
        for (v, secs) in [(synth_wind(4.0), 4.0), (synth_fire(2.0), 2.0), (synth_drone(4.0), 4.0), (synth_echo(4.0), 4.0)] {
            assert_eq!(v.len(), len(secs));
            clean(&v);
            // The jump across the loop point is no bigger than a normal step.
            let jump = (v[0] - v[v.len() - 1]).abs();
            assert!(jump < 0.35, "click at loop point: {jump}");
        }
    }
}
