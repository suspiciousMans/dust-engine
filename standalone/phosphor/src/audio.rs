//! Procedural sound: everything the station hums, ticks and says is
//! synthesised here, so the game ships with no audio files. The synth is
//! pure (samples in, samples out) and tested; `AudioOut` plays it.

use dust_engine::audio::AudioContext;

pub const RATE: u32 = 22_050;

/// What the game asks the speaker to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Key,
    Select,
    Confirm,
    Deny,
    /// The beacon's low beat, once per sweep: the clock the player stops noticing.
    Beat,
    Pulse,
    Blip,
    Home,
    Lost,
    Static,
    Heartbeat,
    Warn,
    Lean,
    Boot,
    /// The survey dish ticking, quiet and loud.
    Tick,
    TickHot,
    /// The cat, content.
    Purr,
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

fn tone(freq: f32, secs: f32, vol: f32, decay: f32) -> Vec<f32> {
    let n = (secs * RATE as f32) as usize;
    (0..n)
        .map(|i| {
            (i as f32 / RATE as f32 * freq * std::f32::consts::TAU).sin()
                * vol
                * env(i, n, 0.02, decay)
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

/// Makes a buffer loop without a click by cross-fading its tail into its head.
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

/// Two seconds of mains hum, seamless.
pub fn hum() -> Vec<f32> {
    let n = 2 * RATE as usize;
    let mut s = 0x1234_5678u32;
    let mut lp = 0.0;
    let raw: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let tau = std::f32::consts::TAU;
            lp += (noise(&mut s) - lp) * 0.03;
            ((t * 50.0 * tau).sin() * 0.5
                + (t * 100.0 * tau).sin() * 0.28
                + (t * 150.0 * tau).sin() * 0.1
                + lp * 0.25)
                * 0.55
        })
        .collect();
    make_loop(raw, 400)
}

/// Air handling: filtered noise, three seconds, seamless.
pub fn vent() -> Vec<f32> {
    let n = 3 * RATE as usize;
    let mut s = 0x9E37_79B9u32;
    let (mut a, mut b) = (0.0, 0.0);
    let raw: Vec<f32> = (0..n)
        .map(|i| {
            a += (noise(&mut s) - a) * 0.12;
            b += (a - b) * 0.12;
            let swell = 0.75 + 0.25 * (i as f32 / RATE as f32 * 0.7).sin();
            b * 2.2 * swell
        })
        .collect();
    make_loop(raw, 1500)
}

pub fn render(sfx: Sfx) -> Vec<f32> {
    let mut s = 0xC0FF_EE11u32 ^ sfx as u32;
    match sfx {
        Sfx::Key => {
            let n = (0.028 * RATE as f32) as usize;
            let mut lp = 0.0;
            (0..n)
                .map(|i| {
                    lp += (noise(&mut s) - lp) * 0.55;
                    lp * 0.5 * env(i, n, 0.01, 3.0)
                })
                .collect()
        }
        Sfx::Select => tone(1320.0, 0.035, 0.22, 1.5),
        Sfx::Confirm => {
            let mut v = tone(880.0, 0.06, 0.25, 1.5);
            mix(
                &mut v,
                &tone(1320.0, 0.09, 0.25, 1.5),
                (0.05 * RATE as f32) as usize,
            );
            v
        }
        Sfx::Deny => tone(140.0, 0.16, 0.4, 1.0),
        Sfx::Beat => {
            let n = (0.7 * RATE as f32) as usize;
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    let f = 70.0 - 28.0 * (t / 0.7).min(1.0);
                    (t * f * std::f32::consts::TAU).sin() * 0.7 * env(i, n, 0.015, 2.2)
                })
                .collect()
        }
        Sfx::Pulse => {
            let mut v = render(Sfx::Beat);
            mix(&mut v, &tone(440.0, 0.25, 0.12, 2.0), 0);
            v
        }
        Sfx::Blip => {
            let mut v = tone(1040.0, 0.05, 0.2, 1.0);
            mix(
                &mut v,
                &tone(780.0, 0.07, 0.2, 1.0),
                (0.06 * RATE as f32) as usize,
            );
            v
        }
        Sfx::Home => {
            let mut v = Vec::new();
            for (k, f) in [523.25f32, 659.25, 783.99].iter().enumerate() {
                mix(
                    &mut v,
                    &tone(*f, 0.35, 0.22, 1.6),
                    k * (0.09 * RATE as f32) as usize,
                );
            }
            v
        }
        Sfx::Lost => {
            let n = (0.9 * RATE as f32) as usize;
            let mut lp = 0.0;
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    lp += (noise(&mut s) - lp) * 0.2;
                    let saw = ((t * (180.0 - 110.0 * t) * 2.0) % 2.0) - 1.0;
                    (saw * 0.3 + lp * 0.5) * env(i, n, 0.01, 1.4)
                })
                .collect()
        }
        Sfx::Static => {
            let n = (0.5 * RATE as f32) as usize;
            let mut lp = 0.0;
            (0..n)
                .map(|i| {
                    lp += (noise(&mut s) - lp) * 0.7;
                    lp * 0.45 * env(i, n, 0.05, 1.2)
                })
                .collect()
        }
        Sfx::Heartbeat => {
            // The envelope (two thumps) comes from the Oxidized script.
            let n = (0.7 * RATE as f32) as usize;
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    let env = crate::ox::heartbeat(t / 0.7);
                    (t * 52.0 * std::f32::consts::TAU).sin() * 0.8 * env.min(1.0)
                })
                .collect()
        }
        Sfx::Tick => tone(2400.0, 0.012, 0.18, 4.0),
        Sfx::TickHot => {
            let mut v = tone(3100.0, 0.016, 0.3, 3.0);
            mix(&mut v, &tone(1550.0, 0.02, 0.2, 3.0), 0);
            v
        }
        Sfx::Purr => {
            let n = (1.3 * RATE as f32) as usize;
            let (mut a, mut b) = (0.0, 0.0);
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    a += (noise(&mut s) - a) * 0.05;
                    b += (a - b) * 0.05;
                    // Two breaths of a ~24 Hz rumble.
                    let breath = (t / 1.3 * std::f32::consts::TAU).sin().abs();
                    let am = 0.5 + 0.5 * (t * 24.0 * std::f32::consts::TAU).sin();
                    b * 3.2 * am * breath * env(i, n, 0.1, 0.8)
                })
                .collect()
        }
        Sfx::Warn => {
            let mut v = tone(330.0, 0.12, 0.3, 0.6);
            mix(
                &mut v,
                &tone(330.0, 0.12, 0.3, 0.6),
                (0.2 * RATE as f32) as usize,
            );
            v
        }
        Sfx::Lean => {
            let n = (0.35 * RATE as f32) as usize;
            let mut lp = 0.0;
            (0..n)
                .map(|i| {
                    let t = i as f32 / n as f32;
                    lp += (noise(&mut s) - lp) * (0.05 + 0.3 * t);
                    lp * 0.8 * (t * std::f32::consts::PI).sin()
                })
                .collect()
        }
        Sfx::Boot => {
            let mut v = Vec::new();
            for (k, f) in [220.0f32, 330.0, 440.0].iter().enumerate() {
                mix(
                    &mut v,
                    &tone(*f, 0.12, 0.18, 1.0),
                    k * (0.1 * RATE as f32) as usize,
                );
            }
            v
        }
    }
}

/// Plays the synthesised sounds. Silent (and harmless) when there is no audio device.
pub struct AudioOut {
    ctx: Option<AudioContext>,
    bank: Vec<(Sfx, Vec<f32>)>,
    started: bool,
    master: f32,
}

const ALL: [Sfx; 16] = [
    Sfx::Key,
    Sfx::Select,
    Sfx::Confirm,
    Sfx::Deny,
    Sfx::Beat,
    Sfx::Pulse,
    Sfx::Blip,
    Sfx::Home,
    Sfx::Lost,
    Sfx::Static,
    Sfx::Heartbeat,
    Sfx::Warn,
    Sfx::Lean,
    Sfx::Boot,
    Sfx::Tick,
    Sfx::TickHot,
];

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
        let bank = if ctx.is_some() {
            ALL.iter().map(|s| (*s, render(*s))).collect()
        } else {
            Vec::new()
        };
        Self {
            ctx,
            bank,
            started: false,
            master: 0.8,
        }
    }

    pub fn start_ambience(&mut self) {
        if self.started {
            return;
        }
        if let Some(a) = &mut self.ctx {
            a.play_loop("hum", hum(), RATE, 0.0).set_gain(0.0);
            a.play_loop("vent", vent(), RATE, 0.0).set_gain(0.0);
            a.fade_track("hum", 0.22 * self.master, 3.0);
            a.fade_track("vent", 0.10 * self.master, 3.0);
            self.started = true;
        }
    }

    /// 0 calm .. 1 dread: the hum drops out and the air thins as tension climbs.
    pub fn set_tension(&mut self, t: f32) {
        if let Some(a) = &mut self.ctx {
            if self.started {
                a.set_track_gain("hum", (0.22 - 0.16 * t.clamp(0.0, 1.0)) * self.master);
                a.set_track_gain("vent", (0.10 + 0.08 * t.clamp(0.0, 1.0)) * self.master);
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
            assert!(
                v.iter().all(|s| s.is_finite() && s.abs() <= 1.2),
                "{sfx:?} out of range"
            );
            assert!(v.iter().any(|s| s.abs() > 0.02), "{sfx:?} is silent");
        }
    }

    #[test]
    fn loops_are_seamless() {
        for v in [hum(), vent()] {
            let (first, last) = (v[0], *v.last().unwrap());
            assert!((first - last).abs() < 0.08, "loop seam {first} vs {last}");
        }
    }

    #[test]
    fn silent_output_never_panics() {
        let mut a = AudioOut::new(false);
        a.start_ambience();
        a.set_tension(0.5);
        a.play(Sfx::Home);
        a.update();
    }
}
