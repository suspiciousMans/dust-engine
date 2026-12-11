//! The Ledger: the recorded solutions of every organist who tuned this organ
//! before you. A fixed, seeded crowd per commission and metric, centred a bit
//! above the Choir Master's par, so your bars always have company.

pub const CROWD: usize = 160;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) as f32) / ((1u64 << 53) as f32)
    }
    fn gauss(&mut self) -> f32 {
        let (a, b) = (self.next().max(1e-6), self.next());
        (-2.0 * a.ln()).sqrt() * (std::f32::consts::TAU * b).cos()
    }
}

/// The crowd's values for `metric` (0 cycles, 1 cost, 2 area) on `level`.
pub fn crowd(level: usize, metric: usize, par: u32) -> Vec<u32> {
    let mut r = Rng(0x9E3779B97F4A7C15 ^ ((level as u64 + 1) * 0x1000193) ^ ((metric as u64 + 1) << 40));
    for _ in 0..4 {
        r.next();
    }
    let par = par as f32;
    (0..CROWD)
        .map(|_| {
            let g = r.gauss();
            let x = par * (0.45 * g + 0.25).exp() + r.gauss().abs() * (0.5 + 0.12 * par.sqrt());
            x.round().max(0.0) as u32
        })
        .collect()
}

#[derive(Clone, Debug)]
pub struct Histogram {
    pub bins: Vec<u32>,
    pub lo: u32,
    pub step: u32,
    pub you_bin: usize,
    /// Share of the crowd you beat or tie (0..100).
    pub better_than: u32,
}

pub fn build(crowd: &[u32], you: u32, max_bins: usize) -> Histogram {
    let lo = crowd.iter().copied().min().unwrap_or(0).min(you);
    let hi = crowd.iter().copied().max().unwrap_or(0).max(you);
    let span = hi - lo + 1;
    let step = ((span as usize + max_bins - 1) / max_bins).max(1) as u32;
    let n = ((span + step - 1) / step) as usize;
    let mut bins = vec![0u32; n.max(1)];
    for v in crowd {
        bins[((v - lo) / step) as usize] += 1;
    }
    let beaten = crowd.iter().filter(|v| **v >= you).count();
    Histogram { bins, lo, step, you_bin: ((you - lo) / step) as usize, better_than: (beaten * 100 / crowd.len().max(1)) as u32 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crowd_is_stable_and_has_company_both_sides() {
        let a = crowd(3, 1, 20);
        assert_eq!(a, crowd(3, 1, 20));
        assert!(a.iter().any(|v| *v < 20) && a.iter().any(|v| *v > 20));
        let h = build(&a, 20, 16);
        assert_eq!(h.bins.iter().sum::<u32>() as usize, CROWD);
        assert!(h.better_than > 30 && h.better_than < 100);
    }

    #[test]
    fn zero_par_does_not_panic() {
        let a = crowd(0, 1, 0);
        let h = build(&a, 0, 12);
        assert!(h.better_than >= 90);
    }
}
