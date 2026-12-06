//! Procedural sound: wind, drips, shutters, hoots. No audio files ship with the game.

use dust_engine::audio::AudioContext;

use crate::sim::Event;

pub const RATE: u32 = 22_050;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sfx {
    Step,
    Board,
    Shutter,
    Flash,
    Whistle,
    Hoot,
    Pickup,
    Tape,
    Blip,
    Select,
    Confirm,
    Deny,
    Star1,
    Star2,
    Star3,
    Develop,
    Sleep,
    Gasp,
    Watcher,
    Zone,
    Ending,
    Touch,
}

const ALL: [Sfx; 22] = [
    Sfx::Step,
    Sfx::Board,
    Sfx::Shutter,
    Sfx::Flash,
    Sfx::Whistle,
    Sfx::Hoot,
    Sfx::Pickup,
    Sfx::Tape,
    Sfx::Blip,
    Sfx::Select,
    Sfx::Confirm,
    Sfx::Deny,
    Sfx::Star1,
    Sfx::Star2,
    Sfx::Star3,
    Sfx::Develop,
    Sfx::Sleep,
    Sfx::Gasp,
    Sfx::Watcher,
    Sfx::Zone,
    Sfx::Ending,
    Sfx::Touch,
];

fn noise(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed as f32 / u32::MAX as f32) * 2.0 - 1.0
}

fn env(i: usize, n: usize, attack: f32, release_pow: f32) -> f32 {
    let t = i as f32 / n.max(1) as f32;
    (t / attack.max(1e-4)).min(1.0) * (1.0 - t).max(0.0).powf(release_pow)
}

fn tone(freq: f32, secs: f32, vol: f32, decay: f32) -> Vec<f32> {
    let n = (secs * RATE as f32) as usize;
    (0..n).map(|i| (i as f32 / RATE as f32 * freq * std::f32::consts::TAU).sin() * vol * env(i, n, 0.02, decay)).collect()
}

fn burst(secs: f32, vol: f32, decay: f32, lp: f32, seed: u32) -> Vec<f32> {
    let n = (secs * RATE as f32) as usize;
    let mut s = seed;
    let mut f = 0.0;
    (0..n)
        .map(|i| {
            f += (noise(&mut s) - f) * lp;
            f * vol * env(i, n, 0.004, decay)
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

fn arp(notes: &[f32], gap: f32, len: f32, vol: f32) -> Vec<f32> {
    let mut out = Vec::new();
    for (i, f) in notes.iter().enumerate() {
        mix(&mut out, &tone(*f, len, vol, 2.0), (i as f32 * gap * RATE as f32) as usize);
    }
    out
}

pub fn render(s: Sfx) -> Vec<f32> {
    match s {
        Sfx::Step => burst(0.09, 0.5, 2.0, 0.18, 11),
        Sfx::Board => {
            let mut v = burst(0.1, 0.5, 2.0, 0.3, 7);
            mix(&mut v, &tone(110.0, 0.1, 0.25, 3.0), 0);
            v
        }
        Sfx::Shutter => {
            let mut v = burst(0.012, 0.9, 1.0, 0.9, 5);
            mix(&mut v, &burst(0.02, 0.8, 1.0, 0.8, 9), (0.07 * RATE as f32) as usize);
            mix(&mut v, &tone(180.0, 0.05, 0.2, 2.0), 0);
            v
        }
        Sfx::Flash => {
            let mut v = burst(0.5, 0.7, 2.5, 0.7, 3);
            mix(&mut v, &tone(2200.0, 0.3, 0.12, 3.0), 0);
            v
        }
        Sfx::Whistle => {
            let n = (0.7 * RATE as f32) as usize;
            (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    let f = 1500.0 + 300.0 * (t * 9.0).sin() + 500.0 * (t / 0.7);
                    (t * f * std::f32::consts::TAU).sin() * 0.22 * env(i, n, 0.08, 1.2)
                })
                .collect()
        }
        Sfx::Hoot => {
            let mut v = tone(330.0, 0.35, 0.3, 1.5);
            mix(&mut v, &tone(300.0, 0.5, 0.3, 1.5), (0.45 * RATE as f32) as usize);
            v
        }
        Sfx::Pickup => arp(&[520.0, 780.0], 0.07, 0.15, 0.25),
        Sfx::Tape => {
            let mut v = burst(0.4, 0.3, 1.0, 0.5, 21);
            mix(&mut v, &tone(90.0, 0.4, 0.2, 1.0), 0);
            v
        }
        Sfx::Blip => tone(640.0, 0.025, 0.09, 1.0),
        Sfx::Select => tone(420.0, 0.05, 0.15, 1.5),
        Sfx::Confirm => arp(&[420.0, 630.0], 0.06, 0.1, 0.2),
        Sfx::Deny => tone(120.0, 0.18, 0.3, 1.2),
        Sfx::Star1 => arp(&[440.0, 554.0], 0.1, 0.25, 0.25),
        Sfx::Star2 => arp(&[440.0, 554.0, 659.0], 0.1, 0.3, 0.25),
        Sfx::Star3 => arp(&[440.0, 554.0, 659.0, 880.0, 1109.0], 0.11, 0.5, 0.25),
        Sfx::Develop => {
            let mut v = burst(0.8, 0.25, 0.7, 0.05, 31);
            mix(&mut v, &tone(220.0, 0.6, 0.08, 1.0), 0);
            v
        }
        Sfx::Sleep => arp(&[330.0, 262.0, 196.0], 0.45, 1.2, 0.22),
        Sfx::Gasp => burst(0.5, 0.5, 1.4, 0.12, 41),
        Sfx::Watcher => {
            let mut v = tone(55.0, 1.6, 0.4, 0.8);
            mix(&mut v, &tone(58.0, 1.6, 0.3, 0.8), 0);
            v
        }
        Sfx::Zone => arp(&[262.0, 392.0, 330.0], 0.25, 1.0, 0.18),
        Sfx::Ending => arp(&[262.0, 330.0, 392.0, 523.0], 0.5, 2.0, 0.2),
        Sfx::Touch => tone(900.0, 0.08, 0.12, 2.0),
    }
}

/// Wind: low-passed noise, slowly swelling, seamless.
pub fn wind() -> Vec<f32> {
    let n = 4 * RATE as usize;
    let mut s = 0x1357_9BDFu32;
    let (mut a, mut b) = (0.0, 0.0);
    let raw: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            a += (noise(&mut s) - a) * 0.02;
            b += (a - b) * 0.2;
            b * (0.55 + 0.45 * (t * std::f32::consts::TAU / 4.0).sin()) * 3.0
        })
        .collect();
    loopify(raw, 600)
}

/// Crickets and distant drips for the night ambience.
pub fn crickets() -> Vec<f32> {
    let n = 3 * RATE as usize;
    let mut v = vec![0.0; n];
    for k in 0..9 {
        let at = (k as f32 * 0.33 * RATE as f32) as usize;
        let t = tone(3400.0 + (k % 3) as f32 * 120.0, 0.05, 0.05, 1.0);
        for rep in 0..3 {
            mix(&mut v, &t, at + rep * 1100);
        }
    }
    v.truncate(n);
    loopify(v, 300)
}

fn loopify(mut v: Vec<f32>, fade: usize) -> Vec<f32> {
    let n = v.len();
    let fade = fade.min(n / 2);
    let head: Vec<f32> = v[..fade].to_vec();
    for i in 0..fade {
        let k = i as f32 / fade as f32;
        let j = n - fade + i;
        v[j] = v[j] * (1.0 - k) + head[i] * k;
    }
    v.truncate(n - fade);
    v
}

pub fn sfx_for(e: &Event) -> Option<Sfx> {
    Some(match e {
        Event::Footstep(boards) => {
            if *boards {
                Sfx::Board
            } else {
                Sfx::Step
            }
        }
        Event::Shutter => Sfx::Shutter,
        Event::Flash => Sfx::Flash,
        Event::Whistle => Sfx::Whistle,
        Event::Touched(_) => Sfx::Touch,
        Event::Hoot(_) => Sfx::Hoot,
        Event::PlateTaken(_) => return None,
        Event::Filed(s) => match s {
            0 => Sfx::Deny,
            1 => Sfx::Star1,
            2 => Sfx::Star2,
            _ => Sfx::Star3,
        },
        Event::Pickup => Sfx::Pickup,
        Event::TapeStart => Sfx::Tape,
        Event::SceneStart => Sfx::Select,
        Event::Blip => Sfx::Blip,
        Event::Choice => Sfx::Confirm,
        Event::Sleep => Sfx::Sleep,
        Event::NewDay(_) => return None,
        Event::WatcherSeen => Sfx::Watcher,
        Event::ZoneEntered(_) => Sfx::Zone,
        Event::Gasp => Sfx::Gasp,
        Event::Ending(_) => Sfx::Ending,
        Event::Toast(_) => return None,
        Event::Develop(_) => Sfx::Develop,
    })
}

pub struct AudioOut {
    ctx: Option<AudioContext>,
    bank: Vec<(Sfx, Vec<f32>)>,
    started: bool,
    pub master: f32,
}

impl AudioOut {
    pub fn new(enabled: bool, master: f32) -> Self {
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
        Self { ctx, bank, started: false, master }
    }

    pub fn start_ambience(&mut self) {
        if self.started {
            return;
        }
        if let Some(a) = &mut self.ctx {
            a.play_loop("wind", wind(), RATE, 0.0).set_gain(0.0);
            a.play_loop("crickets", crickets(), RATE, 0.0).set_gain(0.0);
            self.started = true;
        }
    }

    /// `fog` 0..1 thickens the wind; `night` 0..1 brings the crickets up.
    pub fn set_mood(&mut self, fog: f32, night: f32, hush: f32) {
        let m = self.master;
        if let Some(a) = &mut self.ctx {
            if self.started {
                a.set_track_gain("wind", (0.10 + 0.22 * fog) * m * hush);
                a.set_track_gain("crickets", 0.10 * night * m * hush);
            }
        }
    }

    pub fn play(&mut self, sfx: Sfx) {
        let m = self.master;
        if let Some(a) = &self.ctx {
            if let Some((_, buf)) = self.bank.iter().find(|(s, _)| *s == sfx) {
                let scaled: Vec<f32> = buf.iter().map(|x| x * m).collect();
                a.play_samples(&scaled, RATE);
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
        for s in ALL {
            let v = render(s);
            assert!(!v.is_empty(), "{s:?}");
            assert!(v.iter().all(|x| x.is_finite() && x.abs() <= 1.5), "{s:?} out of range");
            assert!(v.iter().any(|x| x.abs() > 0.01), "{s:?} silent");
        }
    }

    #[test]
    fn loops_are_nonempty() {
        assert!(wind().len() > 1000 && crickets().len() > 1000);
    }

    #[test]
    fn silent_output_never_panics() {
        let mut a = AudioOut::new(false, 0.8);
        a.start_ambience();
        a.set_mood(0.5, 0.5, 1.0);
        for s in ALL {
            a.play(s);
        }
        a.update();
    }
}
