//! Scoring: the archived keepers' ledger (a fixed, deterministic crowd of past results) and the
//! histograms the player's run is placed in.

use crate::sim::{run, Outcome, Puzzle, Stats};

/// Fills `ledger` from the reference solution: where the best and the typical keeper land.
pub fn seed_ledger(p: &mut Puzzle) {
    let Ok(prog) = crate::plan::reference(p) else { return };
    let r = run(p, &prog);
    let Outcome::Solved(s) = r.outcome else { return };
    let arms: u32 = prog.tracks.iter().map(|t| crate::sim::arm_price(t.reach)).sum();
    let f = |x: u32, k: f32| ((x as f32 * k).round() as u32).max(1);
    let c_best = f(s.cycles, 0.25).max(3);
    let a_best = f(s.area, 0.6).max(3);
    p.ledger = [(c_best, f(s.cycles, 0.65).max(c_best + 4)), ((arms + 6).min(s.cost), f(s.cost, 0.55).max(arms + 10)), (a_best, f(s.area, 0.9).max(a_best + 3))];
}

pub const BINS: usize = 12;

/// One metric's crowd: `BINS` bins from `lo` to `hi` and how many keepers fall in each.
#[derive(Clone, Debug, PartialEq)]
pub struct Histogram {
    pub lo: u32,
    pub hi: u32,
    pub bins: [u32; BINS],
    pub total: u32,
}

fn rng(seed: &mut u64) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    (*seed >> 11) as f32 / (1u64 << 53) as f32
}

fn hash(s: &str, k: u64) -> u64 {
    let mut x: u64 = 0xcbf29ce484222325 ^ k.wrapping_mul(0x9e3779b97f4a7c15);
    for b in s.bytes() {
        x ^= b as u64;
        x = x.wrapping_mul(0x100000001b3);
    }
    x | 1
}

/// `metric`: 0 cycles, 1 cost, 2 area.
pub fn histogram(p: &Puzzle, metric: usize) -> Histogram {
    let (best, typ) = p.ledger[metric.min(2)];
    let (best, typ) = (best as f32, (typ.max(best + 1)) as f32);
    let mut seed = hash(&p.id, metric as u64 + 1);
    let n = 240;
    let mut vals = Vec::with_capacity(n);
    for _ in 0..n {
        // A lopsided crowd: nobody beats the best, most sit near the typical, a few drag.
        let u = (rng(&mut seed) + rng(&mut seed) + rng(&mut seed)) / 3.0;
        let tail = rng(&mut seed).powf(3.0) * 1.2;
        let v = best + (typ - best) * (0.35 + u * 1.2) + (typ - best) * tail * 1.4;
        vals.push(v);
    }
    let lo = best.floor() as u32;
    let hi = (typ + (typ - best) * 2.2).ceil() as u32 + 1;
    let mut bins = [0u32; BINS];
    for v in vals {
        let i = (((v - lo as f32) / (hi - lo).max(1) as f32) * BINS as f32) as usize;
        bins[i.min(BINS - 1)] += 1;
    }
    Histogram { lo, hi, bins, total: n as u32 }
}

impl Histogram {
    /// Which bin a score falls in, clamped.
    pub fn bin_of(&self, v: u32) -> usize {
        if v <= self.lo {
            return 0;
        }
        (((v - self.lo) as f32 / (self.hi - self.lo).max(1) as f32) * BINS as f32).min(BINS as f32 - 1.0) as usize
    }

    /// Share of the keepers (0..=100) whose score is worse than `v`: higher is better.
    pub fn percent_beaten(&self, v: u32) -> u32 {
        let b = self.bin_of(v);
        let worse: u32 = self.bins[b + 1..].iter().sum::<u32>() + if v < self.lo { self.bins[b] } else { self.bins[b] / 2 };
        (worse * 100 / self.total.max(1)).min(100)
    }
}

pub fn metric_value(s: &Stats, metric: usize) -> u32 {
    match metric {
        0 => s.cycles,
        1 => s.cost,
        _ => s.area,
    }
}

pub const METRICS: [&str; 3] = ["CYCLES", "COST", "AREA"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crowd_is_stable_and_lopsided() {
        let p = crate::puzzles::find("fetch").unwrap();
        let a = histogram(&p, 0);
        let b = histogram(&p, 0);
        assert_eq!(a, b);
        assert_eq!(a.bins.iter().sum::<u32>(), a.total);
        assert!(a.percent_beaten(a.lo) >= 95, "{}", a.percent_beaten(a.lo));
        assert!(a.percent_beaten(a.hi + 50) <= 5);
    }
}
