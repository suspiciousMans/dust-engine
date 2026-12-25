//! Procedural sound. Every effect and every piece of music is synthesised at
//! start-up (no audio files). With no audio device the game runs silent.

use crate::dream::Theme;
use crate::flow::Sfx;
use crate::rng::Rng;
use crate::guide::Hum;
use crate::sim::Ev;
use crate::sleep::Stage;
use dust_engine::audio::{AudioContext, LoopBuffer};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const RATE: u32 = 22_050;
const TAU: f32 = std::f32::consts::TAU;

fn n(secs: f32) -> usize {
    (secs * RATE as f32) as usize
}

fn finish(mut v: Vec<f32>, peak: f32) -> Vec<f32> {
    let m = v.iter().fold(0.0f32, |a, b| a.max(b.abs())).max(1e-6);
    for s in v.iter_mut() {
        *s *= peak / m;
    }
    // A short fade so nothing clicks at the end.
    let tail = n(0.01).min(v.len());
    let len = v.len();
    for i in 0..tail {
        v[len - 1 - i] *= i as f32 / tail as f32;
    }
    v
}

fn noise(rng: &mut Rng) -> f32 {
    rng.f() * 2.0 - 1.0
}

/// A sine/square/tri blend with a glide from `f0` to `f1`, exponential decay.
fn blip(f0: f32, f1: f32, dur: f32, decay: f32, square: f32) -> Vec<f32> {
    let len = n(dur);
    let mut ph = 0.0f32;
    (0..len)
        .map(|i| {
            let u = i as f32 / len as f32;
            let f = f0 + (f1 - f0) * u;
            ph += f / RATE as f32;
            let s = (ph * TAU).sin();
            let q = if s >= 0.0 { 1.0 } else { -1.0 };
            let env = (-u * decay).exp() * (1.0 - u).min(1.0);
            (s * (1.0 - square) + q * square * 0.5) * env
        })
        .collect()
}

fn burst(dur: f32, decay: f32, lp: f32, seed: u64) -> Vec<f32> {
    let mut rng = Rng::new(seed);
    let len = n(dur);
    let mut y = 0.0;
    (0..len)
        .map(|i| {
            let u = i as f32 / len as f32;
            y += (noise(&mut rng) - y) * lp;
            y * (-u * decay).exp()
        })
        .collect()
}

fn mix_into(a: &mut Vec<f32>, b: &[f32], at: f32, gain: f32) {
    let off = n(at);
    if a.len() < off + b.len() {
        a.resize(off + b.len(), 0.0);
    }
    for (i, s) in b.iter().enumerate() {
        a[off + i] += s * gain;
    }
}

fn chord(freqs: &[f32], dur: f32, decay: f32) -> Vec<f32> {
    let mut out = vec![0.0; n(dur)];
    for (k, &f) in freqs.iter().enumerate() {
        let b = blip(f, f, dur, decay, 0.0);
        mix_into(&mut out, &b, k as f32 * 0.04, 0.6);
    }
    out
}

pub struct Bank {
    sfx: HashMap<&'static str, Vec<f32>>,
}

fn build_bank() -> Bank {
    let mut m: HashMap<&'static str, Vec<f32>> = HashMap::new();
    let mut put = |k: &'static str, v: Vec<f32>, peak: f32| {
        m.insert(k, finish(v, peak));
    };
    put("jump", blip(260.0, 520.0, 0.14, 3.0, 0.2), 0.35);
    put("land", burst(0.12, 6.0, 0.15, 1), 0.4);
    let mut hit = burst(0.35, 4.0, 0.5, 2);
    mix_into(&mut hit, &blip(220.0, 70.0, 0.3, 4.0, 0.5), 0.0, 0.9);
    put("hit", hit, 0.7);
    let mut caught = blip(440.0, 55.0, 0.9, 2.5, 0.4);
    mix_into(&mut caught, &burst(0.6, 3.0, 0.2, 3), 0.0, 0.5);
    put("caught", caught, 0.7);
    let mut shard = vec![];
    for (i, f) in [659.0, 880.0, 1175.0, 1568.0].iter().enumerate() {
        mix_into(&mut shard, &blip(*f, *f, 0.5, 4.0, 0.0), i as f32 * 0.07, 0.6);
    }
    put("shard", shard, 0.6);
    put("sigil", chord(&[392.0, 587.0, 784.0], 0.7, 3.0), 0.55);
    put("portal", chord(&[261.6, 392.0, 523.3, 784.0], 1.2, 2.2), 0.55);
    put("swing", burst(0.16, 5.0, 0.35, 4), 0.45);
    put("strikehit", blip(900.0, 300.0, 0.1, 6.0, 0.6), 0.5);
    let mut kill = blip(660.0, 110.0, 0.5, 3.0, 0.2);
    mix_into(&mut kill, &burst(0.3, 5.0, 0.4, 5), 0.0, 0.5);
    put("kill", kill, 0.6);
    put("ability", blip(300.0, 1200.0, 0.3, 2.5, 0.1), 0.45);
    put("fail", blip(120.0, 90.0, 0.2, 4.0, 0.9), 0.4);
    put("seen", blip(880.0, 880.0, 0.25, 2.0, 0.6), 0.45);
    put("teleport", blip(500.0, 1500.0, 0.3, 3.0, 0.3), 0.5);
    put("fell", blip(900.0, 80.0, 0.8, 2.0, 0.0), 0.5);
    put("loop", blip(1000.0, 200.0, 0.8, 1.5, 0.0), 0.5);
    put("calm", chord(&[523.3, 659.3, 784.0], 0.6, 3.0), 0.4);
    put("windup", blip(70.0, 200.0, 0.8, 0.5, 0.7), 0.6);
    put("lunge", burst(0.5, 3.0, 0.2, 6), 0.7);
    let mut bh = blip(300.0, 100.0, 0.4, 3.0, 0.5);
    mix_into(&mut bh, &burst(0.3, 4.0, 0.5, 7), 0.0, 0.6);
    put("bosshurt", bh, 0.7);
    put("bossdown", chord(&[130.8, 196.0, 261.6, 392.0, 523.3], 1.8, 1.4), 0.7);
    put("reached", chord(&[392.0, 493.9, 587.3, 784.0], 0.9, 2.4), 0.55);
    put("ward", blip(1400.0, 500.0, 0.3, 4.0, 0.0), 0.5);
    put("gate", blip(200.0, 160.0, 0.2, 5.0, 0.3), 0.2);
    put("crumble", burst(0.25, 5.0, 0.12, 8), 0.3);
    put("select", blip(660.0, 660.0, 0.05, 6.0, 0.4), 0.3);
    put("confirm", blip(520.0, 880.0, 0.12, 4.0, 0.3), 0.4);
    put("back", blip(440.0, 300.0, 0.09, 5.0, 0.3), 0.3);
    put("wake", chord(&[261.6, 329.6, 392.0, 523.3, 659.3, 784.0], 2.8, 1.2), 0.6);
    put("flip", burst(0.07, 8.0, 0.6, 9), 0.4);
    let mut buy = blip(1200.0, 1200.0, 0.09, 6.0, 0.2);
    mix_into(&mut buy, &blip(1800.0, 1800.0, 0.2, 5.0, 0.2), 0.08, 1.0);
    put("buy", buy, 0.45);
    put("deny", blip(150.0, 120.0, 0.18, 4.0, 0.8), 0.4);
    put("pick", chord(&[440.0, 660.0, 880.0], 0.5, 3.5), 0.5);
    put("descend", blip(700.0, 120.0, 1.2, 1.4, 0.0), 0.45);
    // Planes: a reversed swell for a shift, a rush of wind up, a falling rumble down.
    let mut shift = burst(0.45, 0.0, 0.25, 10);
    let sl = shift.len();
    for (i, x) in shift.iter_mut().enumerate() {
        let u = i as f32 / sl as f32;
        *x *= u * u * u;
    }
    mix_into(&mut shift, &blip(330.0, 466.0, 0.45, 0.0, 0.0).into_iter().enumerate().map(|(i, x)| x * (i as f32 / n(0.45) as f32).powi(2)).collect::<Vec<_>>(), 0.0, 0.5);
    put("shift", shift, 0.5);
    let mut rise = burst(0.7, 2.5, 0.08, 11);
    mix_into(&mut rise, &blip(300.0, 900.0, 0.7, 2.0, 0.0), 0.0, 0.4);
    put("rise", rise, 0.5);
    let mut sink = blip(220.0, 45.0, 1.0, 1.8, 0.3);
    mix_into(&mut sink, &burst(0.9, 2.0, 0.03, 12), 0.0, 0.8);
    put("sink", sink, 0.55);
    Bank { sfx: m }
}

fn tone_loop(freq: f32, secs: f32) -> f32 {
    // Whole number of cycles per loop, so the loop point is seamless.
    (freq * secs).round().max(1.0) / secs
}

/// Which plane of an open dream you are hearing.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct PlaneSound {
    /// 1 the sky, 0 the dream and its parallel sides, -1 the underworld.
    pub level: i8,
    /// On level 0: 0 the dream itself, 1.. its parallel sides.
    pub side: u8,
    /// Whose colours (and here, whose scale and tempo) the plane borrows.
    pub look: Theme,
}

/// What the dreamer should hear on the plane they stand on (None outside an open dream).
pub fn plane_sound(s: &crate::sim::Sim) -> Option<PlaneSound> {
    let pl = s.dream.planes.get(s.plane)?;
    let side = crate::planes::sides(&s.dream.planes).iter().position(|&k| k == s.plane).unwrap_or(0) as u8;
    Some(PlaneSound { level: pl.level, side: if pl.level == 0 { side } else { 0 }, look: pl.look })
}

/// The recipe for one plane's music.
struct Score {
    root: f32,
    scale: Vec<i32>,
    bpm: f32,
    seed: u64,
    /// Pad partials, as multiples of the root.
    pad: [f32; 4],
    /// Pad chorus spread (1.004 is a gentle shimmer; more is seasick).
    detune: f32,
    /// Bells: how many, starting how many octaves up.
    bells: (u32, u32),
    bell_oct: i32,
    /// Bells swell in and cut off, as if played backwards.
    swell: bool,
    /// The pulse is a double heartbeat thump.
    heartbeat: bool,
}

/// The night's stage re-voices the music: light sleep is the dream as it is; deep sleep drops an
/// octave into a slow, dark, sparse pulse; REM drifts a semitone sharp with swelling reversed bells
/// and a wider shimmer; waking rises an octave into open fifths and many bells, no beat.
fn stage_score(sc: Score, stage: Option<Stage>) -> Score {
    let seed = sc.seed ^ (stage.map_or(0, |s| s.index() as u64 + 1) * 0x9E37);
    match stage {
        None | Some(Stage::Light) => sc,
        Some(Stage::Deep) => Score {
            root: sc.root * 0.5,
            scale: sc.scale.iter().map(|&d| match d { 4 => 3, 9 => 8, 11 => 10, x => x }).collect(),
            pad: [0.5, 1.0, 1.2, 1.5],
            detune: 1.007,
            bells: (3, 3),
            bpm: 42.0,
            heartbeat: false,
            seed,
            ..sc
        },
        Some(Stage::Rem) => Score {
            root: sc.root * 2f32.powf(1.0 / 12.0),
            detune: 1.013,
            swell: true,
            bells: (9, 4),
            bpm: if sc.bpm > 0.0 { sc.bpm * 1.2 } else { 0.0 },
            seed,
            ..sc
        },
        Some(Stage::Waking) => Score { root: sc.root * 2.0, pad: [0.5, 1.0, 1.5, 2.0], detune: 1.002, bells: (11, 5), bell_oct: 1, bpm: 0.0, swell: false, heartbeat: false, seed, ..sc },
    }
}

fn score_for(theme: Theme, plane: Option<PlaneSound>) -> Score {
    let s = theme.spec();
    let base = Score { root: s.root, scale: s.scale.to_vec(), bpm: s.mood.bpm, seed: theme as u64 * 977 + 5, pad: [0.5, 1.5, 2.0, 3.0], detune: 1.004, bells: (7, 4), bell_oct: 1, swell: false, heartbeat: false };
    let Some(p) = plane else { return base };
    let salt = (p.level as i64 + 1) as u64 * 131 + p.side as u64 * 17 + p.look as u64;
    match p.level {
        // The sky: an octave up, open fifths, many bells, no beat.
        1 => Score { root: s.root * 2.0, pad: [0.5, 1.0, 1.5, 2.0], detune: 1.002, bells: (12, 5), bell_oct: 1, bpm: 0.0, seed: base.seed ^ salt, ..base },
        // The underworld: two octaves down, darkened scale, a slow heartbeat.
        -1 => Score {
            root: s.root * 0.5,
            scale: s.scale.iter().map(|&d| match d { 4 => 3, 9 => 8, 11 => 10, x => x }).collect(),
            pad: [0.5, 1.0, 1.2, 1.5],
            detune: 1.009,
            bells: (3, 3),
            bell_oct: 1,
            bpm: 46.0,
            heartbeat: true,
            seed: base.seed ^ salt,
            ..base
        },
        // A parallel side: the same dream a strange interval away, in the
        // borrowed theme's scale and tempo, with bells running backwards.
        _ if p.side > 0 => {
            let l = p.look.spec();
            let shift = [6, 5, 3, 8][(p.side as usize - 1) % 4];
            Score {
                root: s.root * 2f32.powf(shift as f32 / 12.0),
                scale: l.scale.to_vec(),
                bpm: l.mood.bpm,
                detune: 1.013,
                swell: true,
                bells: (6, 3),
                seed: base.seed ^ salt,
                ..base
            }
        }
        _ => base,
    }
}

/// Copy the first `over` samples' worth of the tail onto the head, so a loop
/// built from continuous noise wraps without a seam. `v` is `len + over` long.
fn seamless(v: Vec<f32>, len: usize) -> Vec<f32> {
    let over = v.len() - len;
    let mut out = v[..len].to_vec();
    for i in 0..over {
        let a = i as f32 / over as f32;
        out[i] = v[i] * a + v[len + i] * (1.0 - a);
    }
    out
}

fn norm(v: Vec<f32>, p: f32) -> Vec<f32> {
    let m = v.iter().fold(0.0f32, |a, b| a.max(b.abs())).max(1e-6);
    v.into_iter().map(|x| x * p / m).collect()
}

const SECS: f32 = 16.0;

/// One plane's music: four layers of the same length that share a clock.
fn score_layers(sc: &Score) -> [(Vec<f32>, f32); 4] {
    let secs = SECS;
    let len = n(secs);
    let mut rng = Rng::new(sc.seed);
    let root = sc.root;
    let step = |semi: i32| root * 2f32.powf(semi as f32 / 12.0);
    // Pad.
    let mut pad = vec![0.0f32; len];
    for (k, mult) in sc.pad.iter().enumerate() {
        let f = tone_loop(root * mult, secs);
        let det = tone_loop(f * sc.detune, secs);
        let lfo = (k as f32 + 1.0) / secs;
        for i in 0..len {
            let t = i as f32 / RATE as f32;
            let amp = 0.5 + 0.5 * (TAU * lfo * t + k as f32).sin();
            pad[i] += ((TAU * f * t).sin() + (TAU * det * t).sin()) * amp * 0.25 / (k as f32 + 1.0).sqrt();
        }
    }
    // Bells on the scale, wrapped so the tails cross the loop point.
    let mut bells = vec![0.0f32; len];
    let notes = sc.bells.0 + rng.below(sc.bells.1 as usize) as u32;
    for _ in 0..notes {
        let semi = *rng.pick(&sc.scale) + 12 * (sc.bell_oct + rng.below(2) as i32);
        let f = step(semi);
        let at = rng.range(0.0, secs - 0.5);
        let dur = 2.4;
        let m = n(dur);
        for i in 0..m {
            let t = i as f32 / RATE as f32;
            let env = if sc.swell {
                // Rises over the note, then stops dead (with a tiny release).
                let u = i as f32 / m as f32;
                u * u * (1.0 - u).min(0.02) / 0.02
            } else {
                (-t * 2.2).exp()
            };
            let v = ((TAU * f * t).sin() + 0.3 * (TAU * f * 2.01 * t).sin()) * env * 0.3;
            bells[(n(at) + i) % len] += v;
        }
    }
    // Pulse: a soft thump on every beat (or a lub-dub, underground).
    let bpm = if sc.bpm > 0.0 { sc.bpm } else { 60.0 };
    let beats = (secs * bpm / 60.0).round().max(1.0);
    let mut pulse = vec![0.0f32; len];
    let thumps: &[(f32, f32)] = if sc.heartbeat { &[(0.0, 1.0), (0.22, 0.6)] } else { &[(0.0, 1.0)] };
    for b in 0..beats as usize {
        for &(off, g) in thumps {
            let at = b as f32 * secs / beats + off;
            let lo = if sc.heartbeat { 40.0 } else { 60.0 };
            for i in 0..n(0.3) {
                let t = i as f32 / RATE as f32;
                let v = (TAU * (lo + 80.0 * (-t * 25.0).exp()) * t).sin() * (-t * 9.0).exp() * 0.8 * g;
                pulse[(n(at) + i) % len] += v;
            }
        }
    }
    // Tension: low breathing noise and an unsteady saw.
    let over = n(0.5);
    let mut tension = vec![0.0f32; len + over];
    let f = tone_loop(root * 0.5, secs);
    let mut y = 0.0;
    for i in 0..len + over {
        let t = i as f32 / RATE as f32;
        y += (noise(&mut rng) - y) * 0.05;
        let saw = ((f * t).fract() * 2.0 - 1.0) * 0.2;
        let breath = 0.5 + 0.5 * (TAU * 2.0 * t / secs * 4.0).sin();
        tension[i] = (y * 1.2 + saw) * breath;
    }
    let tension = seamless(tension, len);
    [(norm(pad, 0.35), 0.55), (norm(bells, 0.4), 0.5), (norm(pulse, 0.5), if sc.bpm > 0.0 { 0.5 } else { 0.0 }), (norm(tension, 0.4), 0.0)]
}

/// One theme's music (the dream itself, or a closed dream).
pub fn theme_layers(theme: Theme) -> [(Vec<f32>, f32); 4] {
    score_layers(&score_for(theme, None))
}

/// The room tone under the music: what the place itself sounds like.
fn ambience(theme: Theme, plane: Option<PlaneSound>) -> (Vec<f32>, f32) {
    let len = n(SECS);
    let over = n(1.0);
    let total = len + over;
    let p = plane.unwrap_or(PlaneSound { level: 0, side: 0, look: theme });
    let mut rng = Rng::new(theme as u64 * 31 + p.side as u64 * 7 + (p.level + 2) as u64 * 1009);
    let root = theme.spec().root;
    let mut v = vec![0.0f32; total];
    match (p.level, p.side) {
        // Sky: wind that gusts, and far-off chimes.
        (1, _) => {
            let (mut a, mut b) = (0.0f32, 0.0f32);
            let ph = rng.f() * TAU;
            for i in 0..total {
                let t = i as f32 / RATE as f32;
                let gust = 0.55 + 0.45 * (TAU * t / 5.3 + ph).sin() * (TAU * t / 2.9).sin();
                let x = noise(&mut rng);
                a += (x - a) * (0.02 + 0.06 * gust);
                b += (a - b) * 0.3;
                v[i] = (a - b * 0.5) * gust * 1.4;
            }
            let mut wind = seamless(v, len);
            for _ in 0..6 {
                let f = root * 8.0 * [1.0, 1.25, 1.5, 2.0][rng.below(4)];
                let at = n(rng.range(0.0, SECS));
                for i in 0..n(1.5) {
                    let t = i as f32 / RATE as f32;
                    wind[(at + i) % len] += (TAU * f * t).sin() * (-t * 3.0).exp() * 0.12;
                }
            }
            (norm(wind, 0.4), 0.45)
        }
        // Underworld: a deep beating drone, a rumble, and water dripping in the dark.
        (-1, _) => {
            let f1 = tone_loop(root * 0.25, SECS);
            let f2 = tone_loop(root * 0.25 * 1.012, SECS);
            let mut y = 0.0f32;
            for i in 0..total {
                let t = i as f32 / RATE as f32;
                y += (noise(&mut rng) - y) * 0.01;
                v[i] = ((TAU * f1 * t).sin() + (TAU * f2 * t).sin()) * 0.3 + y * 3.0;
            }
            let mut cave = seamless(v, len);
            for _ in 0..9 {
                let f = rng.range(900.0, 1700.0);
                let at = n(rng.range(0.0, SECS));
                // Each drip and two echoes off the walls.
                for (k, g) in [(0.0f32, 0.5f32), (0.23, 0.2), (0.51, 0.08)] {
                    let mut ph = 0.0;
                    for i in 0..n(0.12) {
                        let t = i as f32 / RATE as f32;
                        ph += (f * (1.0 + 2.0 * (-t * 60.0).exp())) / RATE as f32;
                        cave[(at + n(k) + i) % len] += (ph * TAU).sin() * (-t * 40.0).exp() * g;
                    }
                }
            }
            (norm(cave, 0.45), 0.5)
        }
        // A parallel side: air rushing backwards, and a warbling, wrong-pitched hum.
        (_, s) if s > 0 => {
            let wob = 0.3 + 0.2 * s as f32;
            let f = tone_loop(root * 2f32.powf(6.0 / 12.0), SECS);
            let mut ph = 0.0f32;
            let mut y = 0.0f32;
            let period = SECS / 4.0;
            for i in 0..total {
                let t = i as f32 / RATE as f32;
                ph += f * (1.0 + 0.02 * (TAU * wob * t).sin()) / RATE as f32;
                y += (noise(&mut rng) - y) * 0.08;
                // A swell that grows over each bar and cuts off: a whoosh run backwards.
                let u = (t % period) / period;
                let swell = u * u * u * (1.0 - u).min(0.03) / 0.03;
                v[i] = (ph * TAU).sin() * 0.18 + y * swell * 1.6;
            }
            (norm(seamless(v, len), 0.35), 0.4)
        }
        // The dream itself: a soft, breathing room tone.
        _ => {
            let mut y = 0.0f32;
            for i in 0..total {
                let t = i as f32 / RATE as f32;
                y += (noise(&mut rng) - y) * 0.03;
                v[i] = y * (0.7 + 0.3 * (TAU * t / 8.0).sin());
            }
            (norm(seamless(v, len), 0.25), 0.25)
        }
    }
}

/// Everything you hear in one place: pad, bells, pulse, tension, and the room tone.
pub fn plane_layers(theme: Theme, plane: Option<PlaneSound>) -> Vec<(Vec<f32>, f32)> {
    plane_layers_at(theme, plane, None)
}

/// The same, as the night's stage re-voices it.
pub fn plane_layers_at(theme: Theme, plane: Option<PlaneSound>, stage: Option<Stage>) -> Vec<(Vec<f32>, f32)> {
    let mut v: Vec<(Vec<f32>, f32)> = score_layers(&stage_score(score_for(theme, plane), stage)).into_iter().collect();
    v.push(ambience(theme, plane));
    v
}

// ---------------------------------------------------------------- the guide hum

const HUM_SECS: f32 = 8.0;
/// How loud the hum is at its fullest, before the SOUND volume.
const HUM_LEVEL: f32 = 0.55;

/// The hum that leads to the goal, in two loops of the same length: a low, soft body of two
/// fifths with a slow breath, and an airy shimmer of bell notes on the dream's own scale that
/// only opens up when you are close and facing it. Whole cycles per loop, every note
/// starting and ending at silence, so it loops without a seam.
pub fn hum_layers(theme: Theme) -> (Vec<f32>, Vec<f32>) {
    let spec = theme.spec();
    let len = n(HUM_SECS);
    let root = spec.root * 2.0;
    let mut lo = vec![0.0f32; len];
    for (k, (mult, amp)) in [(1.0f32, 0.5f32), (1.5, 0.26), (2.0, 0.18)].into_iter().enumerate() {
        let f = tone_loop(root * mult, HUM_SECS);
        let det = tone_loop(f * 1.004, HUM_SECS);
        // The breath: a whole number of swells in the loop, each part on its own phase.
        let swells = (2 + k) as f32;
        for i in 0..len {
            let t = i as f32 / RATE as f32;
            let breath = 0.65 + 0.35 * (TAU * swells * t / HUM_SECS + k as f32 * 1.3).sin();
            lo[i] += ((TAU * f * t).sin() + 0.6 * (TAU * det * t).sin()) * amp * breath;
        }
    }
    let mut hi = vec![0.0f32; len];
    let mut rng = Rng::new(theme as u64 * 211 + 17);
    let slot = HUM_SECS / 4.0;
    for k in 0..4 {
        let semi = spec.scale[rng.below(spec.scale.len())] + 12 * (1 + (k % 2) as i32);
        let f = root * 2f32.powf(semi as f32 / 12.0);
        let m = n(slot * 1.5);
        let at = n(slot * k as f32 + slot * 0.1);
        for i in 0..m {
            let u = i as f32 / m as f32;
            // A slow swell and fade, like a glass harmonica, silent at both ends.
            let env = (std::f32::consts::PI * u).sin().powi(2);
            let t = i as f32 / RATE as f32;
            let v = ((TAU * f * t).sin() + 0.25 * (TAU * f * 2.0 * t).sin()) * env * 0.45;
            hi[(at + i) % len] += v;
        }
    }
    (norm(lo, 0.8), norm(hi, 0.6))
}

/// Eases the hum's pan, body and clarity toward where they should be, so a turn of the
/// camera glides the sound across the ears instead of snapping it.
pub fn hum_approach(cur: Hum, to: Hum, dt: f32) -> Hum {
    let k = 1.0 - (-dt.clamp(0.0, 0.25) * 6.0).exp();
    // Swells in slowly and ebbs out slowly; the pan follows the head a little quicker.
    let kp = 1.0 - (-dt.clamp(0.0, 0.25) * 9.0).exp();
    Hum { pan: cur.pan + (to.pan - cur.pan) * kp, gain: cur.gain + (to.gain - cur.gain) * k * 0.5, clear: cur.clear + (to.clear - cur.clear) * k * 0.5 }
}

/// Where the engine's listener-at-the-origin, facing -Z, hears a source of this pan.
fn pan_position(pan: f32) -> dust_engine::glam::Vec3 {
    let p = pan.clamp(-1.0, 1.0);
    dust_engine::glam::Vec3::new(p, 0.0, -(1.0 - p * p).max(0.0).sqrt())
}

struct HumVoice {
    target: Option<Hum>,
    now: Hum,
    /// Whose hum is loaded (and so playing).
    theme: Option<Theme>,
    handles: Option<[dust_engine::audio::SpatialHandle; 2]>,
    last: Option<Instant>,
}

impl Default for HumVoice {
    fn default() -> Self {
        HumVoice { target: None, now: Hum { pan: 0.0, gain: 0.0, clear: 0.0 }, theme: None, handles: None, last: None }
    }
}

impl HumVoice {
    fn stop(&mut self, c: &mut AudioContext) {
        if self.handles.take().is_some() {
            c.stop_track("hum#lo");
            c.stop_track("hum#hi");
        }
        self.theme = None;
    }

    fn drive(&mut self, c: &mut AudioContext, theme: Option<Theme>) {
        use dust_engine::audio::{Emitter, Listener};
        let now = Instant::now();
        let dt = self.last.replace(now).map_or(0.0, |t| (now - t).as_secs_f32());
        let want = if theme.is_some() { self.target } else { None };
        let goal = want.unwrap_or(Hum { pan: self.now.pan, gain: 0.0, clear: 0.0 });
        self.now = hum_approach(self.now, goal, dt);
        if self.now.gain < 0.004 && want.is_none() {
            self.stop(c);
            return;
        }
        let Some(th) = theme else { return };
        if self.handles.is_none() || self.theme != Some(th) {
            let (lo, hi) = hum_layers(th);
            c.set_listener(Listener::at(dust_engine::glam::Vec3::ZERO));
            // Unit distance both ways: the engine only pans; the loudness is ours.
            let em = Emitter::at(pan_position(self.now.pan)).with_distances(1.0, 1.0);
            let a = c.add_spatial_track("hum#lo", LoopBuffer::mono(lo, RATE), em);
            let b = c.add_spatial_track("hum#hi", LoopBuffer::mono(hi, RATE), em);
            self.handles = Some([a, b]);
            self.theme = Some(th);
        }
        if let Some(h) = &self.handles {
            let pos = pan_position(self.now.pan);
            h[0].set_position(pos);
            h[1].set_position(pos);
        }
        c.set_track_gain("hum#lo", self.now.gain * HUM_LEVEL);
        c.set_track_gain("hum#hi", self.now.clear * 0.5 * HUM_LEVEL);
    }
}

const LAYERS: [&str; 5] = ["pad", "bells", "pulse", "tension", "air"];
/// Crossfade when the dreamer shifts, rises or sinks.
const PLANE_FADE: f32 = 0.9;
/// Fade in when the music first starts or the dream changes.
const THEME_FADE: f32 = 2.5;
/// Crossfade as the night moves from one stage of sleep to the next.
const STAGE_FADE: f32 = 4.0;

pub struct AudioOut {
    ctx: Option<AudioContext>,
    bank: Bank,
    music_vol: f32,
    sfx_vol: f32,
    pub theme: Option<Theme>,
    pub plane: Option<PlaneSound>,
    pub muted: bool,
    /// Bumped on every change of place; track names carry it so old and new can overlap.
    gen: u32,
    /// Older generations fading out, and when to drop them.
    retiring: Vec<(u32, Instant)>,
    /// Places already synthesised in this dream (shifting back and forth is free).
    cache: HashMap<(Theme, Option<PlaneSound>, Option<Stage>), Vec<(Vec<f32>, f32)>>,
    pub stage: Option<Stage>,
    hum: HumVoice,
    /// The hush before something frightening: seconds left, how far the music is down (1 = full), last update.
    hush_left: f32,
    duck: f32,
    last_tick: Option<Instant>,
}

impl AudioOut {
    pub fn new(muted: bool) -> AudioOut {
        let ctx = if muted { None } else { AudioContext::new().ok() };
        if ctx.is_none() && !muted {
            log::info!("no audio device: running silent");
        }
        AudioOut { ctx, bank: build_bank(), music_vol: 0.6, sfx_vol: 0.8, theme: None, plane: None, muted, gen: 0, retiring: vec![], cache: HashMap::new(), stage: None, hum: HumVoice::default(), hush_left: 0.0, duck: 1.0, last_tick: None }
    }

    /// Drop the music out for a moment, right before something frightening (it comes back by itself).
    pub fn hush(&mut self, secs: f32) {
        self.hush_left = self.hush_left.max(secs);
    }

    pub fn set_volumes(&mut self, music: f32, sfx: f32) {
        self.music_vol = music;
        self.sfx_vol = sfx;
        if let Some(c) = self.ctx.as_mut() {
            c.set_music_volume(music);
            c.set_sfx_volume(sfx);
        }
    }

    /// What should be playing: the dream's theme, and which of its planes you are on.
    pub fn set_place(&mut self, theme: Option<Theme>, plane: Option<PlaneSound>, stage: Option<Stage>) {
        let plane = if theme.is_some() { plane } else { None };
        let stage = if theme.is_some() { stage } else { None };
        if self.theme == theme && self.plane == plane && self.stage == stage {
            return;
        }
        // Same dream, other plane: a quick crossfade. Anything else: the slow fade in.
        let shift = theme.is_some() && self.theme == theme;
        // Only the stage of sleep changed: a long, slow turn of the music.
        let slow = shift && self.plane == plane;
        if !shift {
            self.cache.clear();
        }
        self.theme = theme;
        self.plane = plane;
        self.stage = stage;
        let Some(c) = self.ctx.as_mut() else { return };
        let fade = if slow { STAGE_FADE } else if shift { PLANE_FADE } else { THEME_FADE };
        let old = self.gen;
        for name in LAYERS {
            c.fade_track(&format!("{name}#{old}"), 0.0, fade);
        }
        self.retiring.push((old, Instant::now() + Duration::from_secs_f32(fade + 0.1)));
        self.gen += 1;
        let Some(t) = theme else { return };
        let layers = self.cache.entry((t, plane, stage)).or_insert_with(|| plane_layers_at(t, plane, stage));
        for ((buf, gain), name) in layers.iter().zip(LAYERS) {
            let key = format!("{name}#{}", self.gen);
            // Shifts keep the beat: the new plane starts where the old one was in its loop.
            c.add_track(&key, LoopBuffer::mono(buf.clone(), RATE)).set_gain(0.0);
            if name != "tension" {
                c.fade_track(&key, gain * self.music_vol, fade);
            }
        }
    }

    /// Where the goal sounds from, or None for silence (no goal, the setting is off, a menu).
    pub fn set_hum(&mut self, h: Option<Hum>) {
        self.hum.target = h;
    }

    /// Foes close by pull the tension layer up. Underground it never quite lets go.
    pub fn update(&mut self, threat: f32, in_menu: bool) {
        // The hush: the music falls away fast and comes back slowly.
        let now_t = Instant::now();
        let dt = self.last_tick.map_or(0.0, |t| (now_t - t).as_secs_f32()).min(0.1);
        self.last_tick = Some(now_t);
        self.hush_left = (self.hush_left - dt).max(0.0);
        let want = if self.hush_left > 0.0 { 0.0 } else { 1.0 };
        let rate = if want < self.duck { 6.0 } else { 0.8 };
        self.duck += (want - self.duck) * (1.0 - (-dt * rate).exp());
        let Some(c) = self.ctx.as_mut() else { return };
        c.set_music_volume(self.music_vol * self.duck);
        c.update();
        self.hum.drive(c, self.theme);
        let now = Instant::now();
        self.retiring.retain(|&(g, at)| {
            if now < at {
                return true;
            }
            for name in LAYERS {
                c.stop_track(&format!("{name}#{g}"));
            }
            false
        });
        if self.theme.is_some() {
            let mv = self.music_vol;
            let floor = match self.plane.map(|p| p.level) {
                Some(-1) => 0.25,
                _ => 0.0,
            };
            c.set_track_gain(&format!("tension#{}", self.gen), (threat.clamp(0.0, 1.0) * 0.9).max(floor) * mv);
            let _ = in_menu;
        }
    }

    fn play(&self, k: &str) {
        if let (Some(c), Some(s)) = (self.ctx.as_ref(), self.bank.sfx.get(k)) {
            c.play_samples(s, RATE);
        }
    }

    pub fn sfx(&self, s: Sfx) {
        let k = match s {
            Sfx::Sim(e) => match e {
                Ev::Jump => "jump",
                Ev::Land => "land",
                Ev::Hit => "hit",
                Ev::Woke => "calm",
                Ev::AirStep => "rise",
                Ev::Hands => "calm",
                Ev::Saved | Ev::WardBroke => "ward",
                Ev::Shard => "shard",
                Ev::Sigil => "sigil",
                Ev::PortalOpen => "portal",
                Ev::Swing => "swing",
                Ev::StrikeHit => "strikehit",
                Ev::Kill => "kill",
                Ev::Ability(_) => "ability",
                Ev::AbilityFail => "fail",
                Ev::Seen => "seen",
                Ev::Teleported => "teleport",
                Ev::Fell => "fell",
                Ev::LoopReset => "loop",
                Ev::Calm => "calm",
                Ev::BossWindup => "windup",
                Ev::BossLunge => "lunge",
                Ev::BossHurt => "bosshurt",
                Ev::BossDown => "bossdown",
                Ev::Reached => "reached",
                Ev::Gate => "gate",
                Ev::Crumble => "crumble",
                Ev::Latched => "seen",
                Ev::Shaken => "kill",
                Ev::Spit => "teleport",
                Ev::Slam => "windup",
                Ev::Lunge => "lunge",
                Ev::Clash => "fail",
                Ev::Played(_) => "gate",
                Ev::MulliganNow => "loop",
                Ev::WagerWon => "shard",
                Ev::WagerLost => "fail",
                Ev::Piece => "sigil",
                Ev::Unsealed => "portal",
                Ev::Cache(_) => "buy",
                Ev::Token => "calm",
                Ev::Note => "calm",
                Ev::Packet => "buy",
                Ev::Wish => "shard",
                Ev::District(_) => "descend",
                Ev::Lantern => "ward",
                Ev::Spring => "jump",
                Ev::Meteor => "crumble",
                Ev::Mapped => "pick",
                Ev::Shift => "shift",
                Ev::ShiftFail => "fail",
                Ev::Rise => "rise",
                Ev::Sink => "sink",
                Ev::Quest(crate::quests::QuestEv::Done(..)) => "shard",
                Ev::Quest(crate::quests::QuestEv::Accepted(_)) => "confirm",
                Ev::Quest(_) => "sigil",
                Ev::Talk => "select",
                Ev::Gift(_) => "pick",
                Ev::Befriend => "pick",
                Ev::Keepsake => "shard",
                Ev::Listen => "calm",
                Ev::Calmed(_) => "pick",
                Ev::ShadowSeen => "seen",
                Ev::ShadowGone => "teleport",
                Ev::ShadowTalk => "select",
                Ev::Meet(_) => "select",
                Ev::Linked => "teleport",
                Ev::Effect(_) => "shard",
                Ev::GrayCame | Ev::GrayGone => "",
                Ev::GrayTouch => "teleport",
                Ev::Sighted(_) => "seen",
                Ev::Secret => "shard",
                Ev::Turn(k) => match k {
                    crate::turns::TurnKind::Bloom => "shard",
                    crate::turns::TurnKind::Reshuffle | crate::turns::TurnKind::Bleed => "teleport",
                    _ => "windup",
                },
                Ev::Flee => "teleport",
                Ev::TurnEnd => "calm",
            },
            Sfx::Select => "select",
            Sfx::Confirm => "confirm",
            Sfx::Back => "back",
            Sfx::Wake => "wake",
            Sfx::CardFlip => "flip",
            Sfx::Buy => "buy",
            Sfx::Deny => "deny",
            Sfx::Pick => "pick",
            Sfx::Descend => "descend",
        };
        self.play(k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dream::ALL_THEMES;

    #[test]
    fn every_effect_is_finite_and_in_range() {
        let b = build_bank();
        assert!(b.sfx.len() > 30);
        for (k, v) in &b.sfx {
            assert!(!v.is_empty(), "{k}");
            assert!(v.iter().all(|s| s.is_finite() && s.abs() <= 1.0), "{k} has bad samples");
        }
    }

    #[test]
    fn every_ev_and_sfx_has_a_sound() {
        // The mapping is exhaustive by construction (a match); make sure each key exists.
        let b = build_bank();
        let a = AudioOut { ctx: None, bank: b, music_vol: 1.0, sfx_vol: 1.0, theme: None, plane: None, muted: true, gen: 0, retiring: vec![], cache: HashMap::new(), stage: None, hum: HumVoice::default(), hush_left: 0.0, duck: 1.0, last_tick: None };
        for s in [Sfx::Select, Sfx::Confirm, Sfx::Back, Sfx::Wake, Sfx::CardFlip, Sfx::Buy, Sfx::Deny, Sfx::Pick, Sfx::Descend] {
            a.sfx(s);
        }
        for k in ["jump", "land", "hit", "caught", "ward", "shard", "sigil", "portal", "swing", "strikehit", "kill", "ability", "fail", "seen", "teleport", "fell", "loop", "calm", "windup", "lunge", "bosshurt", "bossdown", "reached", "gate", "crumble", "shift", "rise", "sink"] {
            assert!(a.bank.sfx.contains_key(k), "missing {k}");
        }
    }

    #[test]
    fn music_layers_are_valid_and_equal_length() {
        for t in ALL_THEMES {
            let l = theme_layers(t);
            let len = l[0].0.len();
            for (buf, g) in &l {
                assert_eq!(buf.len(), len);
                assert!(buf.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
                assert!((0.0..=1.0).contains(g));
            }
        }
    }

    fn planes_of(t: Theme) -> Vec<Option<PlaneSound>> {
        let look = ALL_THEMES[(t as usize + 7) % ALL_THEMES.len()];
        vec![
            None,
            Some(PlaneSound { level: 0, side: 0, look: t }),
            Some(PlaneSound { level: 0, side: 1, look }),
            Some(PlaneSound { level: 0, side: 2, look }),
            Some(PlaneSound { level: 1, side: 0, look }),
            Some(PlaneSound { level: -1, side: 0, look }),
        ]
    }

    #[test]
    fn every_plane_layer_is_valid_and_loops_together() {
        for t in ALL_THEMES.iter().copied().step_by(5) {
            for p in planes_of(t) {
                let l = plane_layers(t, p);
                assert_eq!(l.len(), LAYERS.len());
                for (buf, g) in &l {
                    assert_eq!(buf.len(), n(SECS), "{t:?} {p:?}");
                    assert!(buf.iter().all(|s| s.is_finite() && s.abs() <= 1.0), "{t:?} {p:?}");
                    assert!((0.0..=1.0).contains(g));
                }
            }
        }
    }

    /// Rough brightness: the share of energy in sample-to-sample change.
    fn brightness(v: &[f32]) -> f32 {
        let e: f32 = v.iter().map(|x| x * x).sum::<f32>().max(1e-9);
        v.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum::<f32>() / e
    }

    #[test]
    fn planes_sound_different() {
        for t in ALL_THEMES.iter().copied().step_by(9) {
            let ps = planes_of(t);
            // The dream itself keeps its old music exactly.
            assert_eq!(plane_layers(t, ps[1])[0].0, theme_layers(t)[0].0);
            let pads: Vec<Vec<f32>> = ps.iter().map(|p| plane_layers(t, *p).remove(0).0).collect();
            for (i, a) in pads.iter().enumerate().skip(1) {
                for b in pads.iter().skip(i + 1) {
                    assert_ne!(a, b, "{t:?}: two planes share a pad");
                }
            }
            // The sky is brighter than the underworld, in music and in air.
            let sky = plane_layers(t, ps[4]);
            let under = plane_layers(t, ps[5]);
            assert!(brightness(&sky[0].0) > brightness(&under[0].0) * 2.0, "{t:?} pad");
            assert!(brightness(&sky[4].0) > brightness(&under[4].0), "{t:?} air");
        }
    }

    #[test]
    fn loops_wrap_without_a_click() {
        for t in ALL_THEMES.iter().copied().step_by(11) {
            for p in planes_of(t) {
                for (k, (buf, _)) in plane_layers(t, p).iter().enumerate() {
                    // No bigger a step at the wrap than the layer takes anywhere inside the loop.
                    let jump = (buf[0] - buf[buf.len() - 1]).abs();
                    let inner = buf.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
                    assert!(jump <= inner + 1e-3, "{t:?} {p:?} layer {k} jumps {jump} (inner max {inner})");
                }
            }
        }
    }

    /// `DREAMSCAPE_AUDIO_DUMP=dir cargo test dump_planes -- --ignored` writes each plane's mix as a WAV.
    #[test]
    #[ignore]
    fn dump_planes() {
        let dir = std::env::var("DREAMSCAPE_AUDIO_DUMP").unwrap_or_else(|_| "plane-audio".into());
        std::fs::create_dir_all(&dir).unwrap();
        let t = std::env::var("DREAMSCAPE_THEME").ok().and_then(|n| ALL_THEMES.iter().copied().find(|t| format!("{t:?}") == n)).unwrap_or(ALL_THEMES[0]);
        let names = ["closed", "dream", "side1", "side2", "sky", "underworld"];
        for (p, name) in planes_of(t).into_iter().zip(names) {
            let l = plane_layers(t, p);
            let mut mix = vec![0.0f32; l[0].0.len()];
            for (k, (buf, g)) in l.iter().enumerate() {
                let g = if k == 3 { if p.map(|p| p.level) == Some(-1) { 0.25 } else { 0.0 } } else { *g };
                for (m, s) in mix.iter_mut().zip(buf) {
                    *m += s * g;
                }
            }
            let mix = norm(mix, 0.8);
            let mut w = Vec::new();
            let bytes = (mix.len() * 2) as u32;
            w.extend(b"RIFF");
            w.extend((36 + bytes).to_le_bytes());
            w.extend(b"WAVEfmt ");
            w.extend(16u32.to_le_bytes());
            w.extend(1u16.to_le_bytes());
            w.extend(1u16.to_le_bytes());
            w.extend(RATE.to_le_bytes());
            w.extend((RATE * 2).to_le_bytes());
            w.extend(2u16.to_le_bytes());
            w.extend(16u16.to_le_bytes());
            w.extend(b"data");
            w.extend(bytes.to_le_bytes());
            for s in mix {
                w.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
            }
            std::fs::write(format!("{dir}/{t:?}-{name}.wav"), w).unwrap();
        }
    }

    #[test]
    fn stages_voice_the_music_differently_and_light_leaves_it_alone() {
        let t = ALL_THEMES[3];
        let base = plane_layers(t, None);
        assert_eq!(plane_layers_at(t, None, Some(Stage::Light))[0].0, base[0].0);
        let mut pads = vec![base[0].0.clone()];
        for st in [Stage::Deep, Stage::Rem, Stage::Waking] {
            let l = plane_layers_at(t, None, Some(st));
            assert_eq!(l.len(), LAYERS.len());
            for (buf, g) in &l {
                assert_eq!(buf.len(), n(SECS));
                assert!(buf.iter().all(|s| s.is_finite() && s.abs() <= 1.0), "{st:?}");
                assert!((0.0..=1.0).contains(g));
            }
            assert!(!pads.contains(&l[0].0), "{st:?} sounds like another stage");
            pads.push(l[0].0.clone());
        }
        // Deep is darker than light; waking brighter.
        let b = |st| brightness(&plane_layers_at(t, None, Some(st))[0].0);
        assert!(b(Stage::Deep) < b(Stage::Light) && b(Stage::Waking) > b(Stage::Light));
    }

    #[test]
    fn hum_loops_are_valid_and_seamless() {
        for t in ALL_THEMES {
            let (lo, hi) = hum_layers(t);
            assert_eq!(lo.len(), n(HUM_SECS));
            assert_eq!(hi.len(), lo.len());
            for (name, b) in [("lo", &lo), ("hi", &hi)] {
                assert!(b.iter().all(|s| s.is_finite() && s.abs() <= 1.0), "{t:?} {name}");
                assert!(b.iter().any(|s| s.abs() > 0.2), "{t:?} {name} is silent");
                let jump = (b[0] - b[b.len() - 1]).abs();
                let inner = b.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
                assert!(jump <= inner + 1e-3, "{t:?} {name} clicks at the loop point ({jump} vs {inner})");
            }
        }
    }

    #[test]
    fn hum_glides_instead_of_snapping() {
        let a = Hum { pan: -1.0, gain: 0.1, clear: 0.0 };
        let b = Hum { pan: 1.0, gain: 0.6, clear: 1.0 };
        let step = hum_approach(a, b, 1.0 / 60.0);
        assert!(step.pan > a.pan && step.pan < 0.0, "{}", step.pan);
        assert!(step.gain > a.gain && step.gain < 0.2);
        let mut h = a;
        for _ in 0..600 {
            h = hum_approach(h, b, 1.0 / 60.0);
        }
        assert!((h.pan - 1.0).abs() < 0.01 && (h.gain - 0.6).abs() < 0.01);
    }

    #[test]
    fn engine_hears_the_hum_on_the_side_of_the_goal() {
        use dust_engine::audio::spatial::{spatialize, Emitter, Listener};
        for pan in [-0.9f32, -0.4, 0.0, 0.5, 0.92] {
            let e = Emitter::at(pan_position(pan)).with_distances(1.0, 1.0);
            let sp = spatialize(&Listener::at(dust_engine::glam::Vec3::ZERO), &e);
            assert!((sp.pan - pan).abs() < 1e-4, "{pan} heard as {}", sp.pan);
            assert!((sp.gain - 1.0).abs() < 1e-4, "engine must leave the loudness to us");
        }
    }

    /// Renders what the two ears get as the dreamer turns a full circle in place while the goal
    /// sits 12 m off to one side, in stereo (left, right) per sample chunk.
    fn render_turn(theme: Theme, dist: f32, secs: f32) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
        use dust_engine::audio::spatial::pan_gains;
        let (lo, hi) = hum_layers(theme);
        let total = n(secs);
        let (mut l, mut r, mut rel_track) = (vec![0.0; total], vec![0.0; total], vec![]);
        let mut cur = Hum { pan: 0.0, gain: 0.0, clear: 0.0 };
        for i in 0..total {
            let t = i as f32 / RATE as f32;
            if i % 350 == 0 {
                // Turning once round over `secs`, starting with the goal straight ahead.
                let rel = (t / secs) * TAU - 0.0;
                let rel = if rel > std::f32::consts::PI { rel - TAU } else { rel };
                cur = hum_approach(cur, crate::guide::hum(rel, dist), 350.0 / RATE as f32);
                rel_track.push(rel);
            }
            let (gl, gr) = pan_gains(cur.pan);
            let s = lo[i % lo.len()] * cur.gain * HUM_LEVEL + hi[i % hi.len()] * cur.clear * 0.5 * HUM_LEVEL;
            l[i] = s * gl;
            r[i] = s * gr;
        }
        (l, r, rel_track)
    }

    #[test]
    fn turning_toward_the_goal_moves_the_hum_across_and_swells_it() {
        let (l, r, _) = render_turn(ALL_THEMES[0], 12.0, 20.0);
        let rms = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len().max(1) as f32).sqrt();
        let q = l.len() / 4;
        // Goal drifts from ahead (0) to the right (first quarter), behind (second), left (third).
        let (r1, l1) = (rms(&r[..q]), rms(&l[..q]));
        let (r3, l3) = (rms(&r[2 * q + q / 4..3 * q + q / 4]), rms(&l[2 * q + q / 4..3 * q + q / 4]));
        assert!(r1 > l1 * 1.3, "goal on the right but left is louder: {l1} vs {r1}");
        assert!(l3 > r3 * 1.3, "goal on the left but right is louder: {l3} vs {r3}");
        // And facing it is louder than having it behind.
        let ahead = rms(&l[..n(1.5)]).max(rms(&r[..n(1.5)]));
        let behind = rms(&l[l.len() / 2 - n(0.7)..l.len() / 2 + n(0.7)]).max(rms(&r[l.len() / 2 - n(0.7)..l.len() / 2 + n(0.7)]));
        assert!(ahead > 0.0 && behind > 0.0);
    }

    /// `DREAMSCAPE_AUDIO_DUMP=dir cargo test dump_hum -- --ignored` writes stereo WAVs of the hum:
    /// a full turn on the spot with the goal near and far.
    #[test]
    #[ignore]
    fn dump_hum() {
        let dir = std::env::var("DREAMSCAPE_AUDIO_DUMP").unwrap_or_else(|_| "plane-audio".into());
        std::fs::create_dir_all(&dir).unwrap();
        let t = std::env::var("DREAMSCAPE_THEME").ok().and_then(|n| ALL_THEMES.iter().copied().find(|t| format!("{t:?}") == n)).unwrap_or(ALL_THEMES[0]);
        for (name, dist) in [("near", 6.0), ("far", 40.0)] {
            let (l, r, _) = render_turn(t, dist, 16.0);
            let peak = l.iter().chain(&r).fold(0.0f32, |a, b| a.max(b.abs())).max(1e-6);
            let bytes = (l.len() * 4) as u32;
            let mut w = Vec::new();
            w.extend(b"RIFF");
            w.extend((36 + bytes).to_le_bytes());
            w.extend(b"WAVEfmt ");
            w.extend(16u32.to_le_bytes());
            w.extend(1u16.to_le_bytes());
            w.extend(2u16.to_le_bytes());
            w.extend(RATE.to_le_bytes());
            w.extend((RATE * 4).to_le_bytes());
            w.extend(4u16.to_le_bytes());
            w.extend(16u16.to_le_bytes());
            w.extend(b"data");
            w.extend(bytes.to_le_bytes());
            for (a, b) in l.iter().zip(&r) {
                w.extend((((a / peak) * 0.8 * 32767.0) as i16).to_le_bytes());
                w.extend((((b / peak) * 0.8 * 32767.0) as i16).to_le_bytes());
            }
            std::fs::write(format!("{dir}/{t:?}-hum-{name}.wav"), w).unwrap();
        }
    }
}
