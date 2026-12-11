//! Procedural sound. The organ itself (what your circuit plays) is rendered
//! straight from the output ranks, one tick at a time, so what you hear is
//! exactly what you wired. Everything else is a small synth: relay clicks, a
//! cathedral drone per stop, choir chords.
//! With no device the game runs silent.

use dust_engine::audio::{AudioContext, LoopBuffer};

use crate::spec::{Goal, Spec, Trace};

pub const RATE: u32 = 22_050;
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

fn fade(buf: &mut [f32], secs: f32) {
    let k = n(secs).min(buf.len() / 2).max(1);
    let len = buf.len();
    for i in 0..k {
        let g = i as f32 / k as f32;
        buf[i] *= g;
        buf[len - 1 - i] *= g;
    }
}

/// One table period played as a looped organ voice at `hz` for `secs`.
pub fn render_table(vals: &[u8], max_value: u8, hz: f32, secs: f32) -> Vec<f32> {
    let total = n(secs);
    if vals.is_empty() {
        return vec![0.0; total];
    }
    let mean = vals.iter().map(|v| *v as f32).sum::<f32>() / vals.len() as f32;
    let scale = 2.0 / (max_value.max(1) as f32);
    let ticks_per_sample = hz * vals.len() as f32 / RATE as f32;
    let mut y = 0.0f32;
    let mut out: Vec<f32> = (0..total)
        .map(|i| {
            let t = ((i as f32 * ticks_per_sample) as usize) % vals.len();
            let x = (vals[t] as f32 - mean) * scale * 0.38;
            y += (x - y) * 0.45;
            y
        })
        .collect();
    fade(&mut out, 0.02);
    out
}

/// What the player's organ sounds like: each scored segment's last period, in
/// order, a little under a second apiece.
pub fn listen_buffer(spec: &Spec, tr: &Trace) -> Vec<f32> {
    let mut out = Vec::new();
    let scored: Vec<_> = spec.segs.iter().zip(tr.segs.iter()).filter(|(s, _)| s.goal != Goal::Free).collect();
    let each = if scored.len() <= 1 { 2.4 } else if scored.len() <= 3 { 1.0 } else { 0.7 };
    for (seg, r) in scored {
        let p = match seg.goal {
            Goal::Table(ti) => spec.targets[ti].len(),
            Goal::Voice => r.rot.max(1),
            Goal::Free => continue,
        };
        let end = r.start + r.len;
        if end < p {
            continue;
        }
        let window: Vec<u8> = tr.out[end - p..end].to_vec();
        out.extend(render_table(&window, spec.max_value(), spec.hz, each));
        out.extend(std::iter::repeat(0.0).take(n(0.08)));
    }
    out
}

/// What the commission wants to hear.
pub fn target_buffer(spec: &Spec) -> Vec<f32> {
    let mut out = Vec::new();
    let tables: Vec<&Vec<u8>> = spec.segs.iter().filter_map(|s| if let Goal::Table(i) = s.goal { Some(&spec.targets[i]) } else { None }).collect();
    let mut seen: Vec<&Vec<u8>> = Vec::new();
    for t in tables {
        if !seen.contains(&t) {
            seen.push(t);
        }
    }
    let each = if seen.len() <= 1 { 2.4 } else if seen.len() <= 3 { 1.0 } else { 0.7 };
    for t in seen {
        out.extend(render_table(t, spec.max_value(), spec.hz, each));
        out.extend(std::iter::repeat(0.0).take(n(0.08)));
    }
    out
}

fn env(i: usize, len: usize, attack: f32, pow: f32) -> f32 {
    let t = i as f32 / len.max(1) as f32;
    (t / attack.max(1e-4)).min(1.0) * (1.0 - t).max(0.0).powf(pow)
}

pub fn synth_click(pitch: f32, secs: f32, vol: f32) -> Vec<f32> {
    let len = n(secs);
    let mut r = Rng(0xC11C ^ (pitch as u32));
    (0..len).map(|i| (r.next() * 0.6 + (i as f32 / RATE as f32 * pitch * TAU).sin() * 0.7) * env(i, len, 0.01, 4.0) * vol).collect()
}

pub fn synth_chatter(count: usize) -> Vec<f32> {
    let gap = n(0.035);
    let mut out = vec![0.0; gap * count + n(0.05)];
    for k in 0..count {
        let c = synth_click(900.0 + (k % 3) as f32 * 220.0, 0.03, 0.4);
        for (i, s) in c.iter().enumerate() {
            out[k * gap + i] += s;
        }
    }
    out
}

pub fn synth_buzz() -> Vec<f32> {
    let len = n(0.28);
    (0..len)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let sq = if (t * 110.0).fract() < 0.5 { 1.0 } else { -1.0 };
            let sq2 = if (t * 117.0).fract() < 0.5 { 1.0 } else { -1.0 };
            (sq + sq2) * 0.16 * env(i, len, 0.02, 1.2)
        })
        .collect()
}

/// A sung vowel: harmonics under a soft attack with a little vibrato.
pub fn synth_ooh(freq: f32, secs: f32, vol: f32, seed: u32) -> Vec<f32> {
    let len = n(secs);
    let mut ph = (seed as f32 * 0.37).fract();
    let vib_rate = 5.0 + (seed % 5) as f32 * 0.3;
    (0..len)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let f = freq * (1.0 + 0.006 * (t * vib_rate * TAU + seed as f32).sin());
            ph += f / RATE as f32;
            let w = (ph * TAU).sin() + 0.5 * (2.0 * ph * TAU).sin() + 0.22 * (3.0 * ph * TAU).sin() + 0.1 * (4.0 * ph * TAU).sin();
            w * vol * 0.35 * (t / 0.35).min(1.0) * (1.0 - i as f32 / len as f32).powf(0.7).min(1.0)
        })
        .collect()
}

pub fn mix(into: &mut Vec<f32>, add: &[f32]) {
    if add.len() > into.len() {
        into.resize(add.len(), 0.0);
    }
    for (i, s) in add.iter().enumerate() {
        into[i] += s;
    }
}

/// A chord of `voices` singers over a low root (more voices as the choir wakes).
pub fn synth_chorus(voices: usize, secs: f32) -> Vec<f32> {
    let notes = [220.0, 277.2, 329.6, 440.0, 554.4, 164.8, 659.3, 110.0, 369.99, 493.9, 247.0, 415.3, 880.0];
    let mut out = Vec::new();
    for v in 0..voices.min(13) {
        mix(&mut out, &synth_ooh(notes[v], secs, 0.9 / (voices.max(1) as f32).sqrt(), v as u32 + 1));
    }
    let m = out.iter().fold(0.0f32, |a, b| a.max(b.abs())).max(1e-6);
    if m > 0.8 {
        out.iter_mut().for_each(|s| *s *= 0.8 / m);
    }
    out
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

/// A seamless drone: drawbars on a root and its fifth, a breath of air.
pub fn synth_drone(root: f32, secs: f32, third: f32) -> Vec<f32> {
    let len = n(secs);
    let snap = |f: f32| (f * secs).round() / secs;
    let freqs = [snap(root), snap(root * 1.5), snap(root * 2.0), snap(root * 2.0 * third), snap(root * 3.0), snap(root * 0.5)];
    let amps = [0.5, 0.3, 0.25, 0.14, 0.1, 0.4];
    let mut r = Rng(0xD20E);
    let mut air: Vec<f32> = (0..len).map(|_| r.next()).collect();
    lowpass_loop(&mut air, 0.04);
    let w = TAU / secs;
    let mut out: Vec<f32> = (0..len)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let trem = 0.82 + 0.18 * (w * 2.0 * t).sin();
            let tones: f32 = freqs.iter().zip(amps.iter()).map(|(f, a)| (t * f * TAU).sin() * a).sum();
            tones * trem * 0.16 + air[i] * 0.5
        })
        .collect();
    let m = out.iter().fold(0.0f32, |a, b| a.max(b.abs())).max(1e-6);
    out.iter_mut().for_each(|s| *s *= 0.4 / m);
    out
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Move,
    Place,
    Erase,
    Rotate,
    Pick,
    Error,
    Confirm,
    Back,
    RunStart,
    Pass,
    Fail,
    StopDone(usize),
    Page,
    Line,
    Choose,
}

pub struct Audio {
    engine: Option<AudioContext>,
    click: Vec<f32>,
    soft: Vec<f32>,
    low: Vec<f32>,
    tick: Vec<f32>,
    chatter: Vec<f32>,
    buzz: Vec<f32>,
    fail: Vec<f32>,
    pass: Vec<f32>,
    pub volume: f32,
    pub music: f32,
    stop: usize,
    duck: bool,
}

const ROOTS: [f32; 5] = [55.0, 49.0, 61.74, 46.25, 41.2];

impl Audio {
    pub fn new(mute: bool) -> Self {
        let mut a = Self { engine: None, click: vec![], soft: vec![], low: vec![], tick: vec![], chatter: vec![], buzz: vec![], fail: vec![], pass: vec![], volume: 0.8, music: 0.6, stop: 0, duck: false };
        if mute {
            return a;
        }
        match AudioContext::new() {
            Ok(mut e) => {
                for (k, root) in ROOTS.iter().enumerate() {
                    let third = if k % 2 == 0 { 1.2 } else { 1.25 };
                    e.add_track(&format!("drone{k}"), LoopBuffer::mono(synth_drone(*root, 8.0, third), RATE)).set_gain(0.0);
                }
                a.engine = Some(e);
                a.click = synth_click(1500.0, 0.035, 0.5);
                a.soft = synth_click(700.0, 0.03, 0.35);
                a.low = synth_click(300.0, 0.05, 0.5);
                a.tick = synth_click(2200.0, 0.015, 0.3);
                a.chatter = synth_chatter(9);
                a.buzz = synth_buzz();
                let mut f = Vec::new();
                mix(&mut f, &synth_ooh(196.0, 1.4, 0.8, 3));
                mix(&mut f, &synth_ooh(277.2, 1.4, 0.7, 4));
                a.fail = f;
                a.pass = synth_chorus(3, 2.4);
            }
            Err(err) => log::info!("no audio device ({err}); running silent"),
        }
        a
    }

    pub fn set_levels(&mut self, volume: f32, music: f32) {
        self.volume = volume;
        self.music = music;
        if let Some(e) = self.engine.as_mut() {
            e.set_music_volume(music * volume);
            e.set_sfx_volume(volume);
        }
    }

    pub fn play(&self, buf: &[f32]) {
        if let Some(e) = self.engine.as_ref() {
            e.play_samples(buf, RATE);
        }
    }

    pub fn on_event(&mut self, ev: Event) {
        let Some(e) = self.engine.as_ref() else { return };
        match ev {
            Event::Move => e.play_samples(&self.tick, RATE),
            Event::Place | Event::Pick | Event::Choose => e.play_samples(&self.click, RATE),
            Event::Erase => e.play_samples(&self.low, RATE),
            Event::Rotate => e.play_samples(&self.soft, RATE),
            Event::Error => e.play_samples(&self.buzz, RATE),
            Event::Confirm | Event::Page => e.play_samples(&self.click, RATE),
            Event::Back => e.play_samples(&self.soft, RATE),
            Event::Line => e.play_samples(&self.tick, RATE),
            Event::RunStart => e.play_samples(&self.chatter, RATE),
            Event::Pass => e.play_samples(&self.pass, RATE),
            Event::Fail => e.play_samples(&self.fail, RATE),
            Event::StopDone(k) => e.play_samples(&synth_chorus(3 * (k + 1) + 1, 3.6), RATE),
        }
    }

    /// Which stop's drone to hold, and whether the game is paused.
    pub fn update(&mut self, stop: usize, quiet: bool) {
        let Some(e) = self.engine.as_mut() else { return };
        e.update();
        self.stop = stop.min(4);
        self.duck = quiet;
        for k in 0..5 {
            let g = if k == self.stop { if quiet { 0.35 } else { 0.9 } } else { 0.0 };
            e.fade_track(&format!("drone{k}"), g, 2.5);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn organ_voice_is_valid() {
        let saw: Vec<u8> = (0..16).collect();
        let buf = render_table(&saw, 15, 130.0, 0.5);
        assert!(buf.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        assert!(buf.iter().any(|s| s.abs() > 0.1));
        let silent = render_table(&[0; 16], 15, 130.0, 0.2);
        assert!(silent.iter().all(|s| s.abs() < 1e-6));
    }

    #[test]
    fn effects_are_valid() {
        for v in [synth_click(1000.0, 0.03, 0.5), synth_chatter(6), synth_buzz(), synth_chorus(13, 1.0), synth_drone(55.0, 2.0, 1.2), synth_ooh(220.0, 0.5, 1.0, 2)] {
            assert!(v.iter().all(|s| s.is_finite() && s.abs() <= 1.0), "sample out of range");
            assert!(v.iter().any(|s| s.abs() > 0.02));
        }
    }
}
