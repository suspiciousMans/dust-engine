//! The light field: how bright every half-tile is, summed from every flame.
//! Everything in the game that cares about "lit" asks this.

use dust_engine::glam::Vec2;

use crate::map::{H, W};

pub const SUB: usize = 2;
pub const LW: usize = W * SUB;
pub const LH: usize = H * SUB;

#[derive(Clone, Copy, Debug)]
pub struct Source {
    /// Tile coordinates (centre of the flame).
    pub pos: Vec2,
    pub radius: f32,
    pub strength: f32,
    /// 0 = amber tallow, 1 = white-blue lumen.
    pub tint: f32,
}

#[derive(Clone, Debug)]
pub struct LightField {
    pub v: Vec<f32>,
    pub tint: Vec<f32>,
}

impl Default for LightField {
    fn default() -> Self {
        Self { v: vec![0.0; LW * LH], tint: vec![0.0; LW * LH] }
    }
}

/// 1 at the flame, 0 at `r`, smooth between with a hot core.
pub fn falloff(d: f32, r: f32) -> f32 {
    if d >= r {
        return 0.0;
    }
    let t = 1.0 - d / r;
    let s = t * t * (3.0 - 2.0 * t);
    s.powf(0.85)
}

impl LightField {
    /// Rebuild from scratch. `blots` are patches of unlight (shriekers).
    pub fn compute(&mut self, sources: &[Source], blots: &[(Vec2, f32, f32)]) {
        self.v.iter_mut().for_each(|x| *x = 0.0);
        self.tint.iter_mut().for_each(|x| *x = 0.0);
        let mut weight = vec![0.0f32; LW * LH];
        for s in sources {
            let r = s.radius;
            if r <= 0.01 || s.strength <= 0.001 {
                continue;
            }
            let (x0, x1) = (((s.pos.x - r) * SUB as f32).floor().max(0.0) as usize, (((s.pos.x + r) * SUB as f32).ceil() as usize).min(LW - 1));
            let (z0, z1) = (((s.pos.y - r) * SUB as f32).floor().max(0.0) as usize, (((s.pos.y + r) * SUB as f32).ceil() as usize).min(LH - 1));
            for j in z0..=z1 {
                for i in x0..=x1 {
                    let p = Vec2::new((i as f32 + 0.5) / SUB as f32, (j as f32 + 0.5) / SUB as f32);
                    let c = falloff(p.distance(s.pos), r) * s.strength;
                    if c > 0.0 {
                        let k = j * LW + i;
                        self.v[k] += c;
                        self.tint[k] += c * s.tint;
                        weight[k] += c;
                    }
                }
            }
        }
        for k in 0..LW * LH {
            if weight[k] > 0.0 {
                self.tint[k] /= weight[k];
            }
        }
        for &(pos, r, amount) in blots {
            let (x0, x1) = (((pos.x - r) * SUB as f32).floor().max(0.0) as usize, (((pos.x + r) * SUB as f32).ceil() as usize).min(LW - 1));
            let (z0, z1) = (((pos.y - r) * SUB as f32).floor().max(0.0) as usize, (((pos.y + r) * SUB as f32).ceil() as usize).min(LH - 1));
            for j in z0..=z1 {
                for i in x0..=x1 {
                    let p = Vec2::new((i as f32 + 0.5) / SUB as f32, (j as f32 + 0.5) / SUB as f32);
                    self.v[j * LW + i] -= falloff(p.distance(pos), r) * amount;
                }
            }
        }
        for x in self.v.iter_mut() {
            *x = x.clamp(0.0, 1.0);
        }
    }

    fn at(&self, i: i32, j: i32) -> f32 {
        let (i, j) = (i.clamp(0, LW as i32 - 1) as usize, j.clamp(0, LH as i32 - 1) as usize);
        self.v[j * LW + i]
    }

    /// Bilinear sample at tile coordinates (float).
    pub fn sample(&self, tx: f32, tz: f32) -> f32 {
        let (fx, fz) = (tx * SUB as f32 - 0.5, tz * SUB as f32 - 0.5);
        let (ix, iz) = (fx.floor(), fz.floor());
        let (u, v) = (fx - ix, fz - iz);
        let (ix, iz) = (ix as i32, iz as i32);
        let a = self.at(ix, iz);
        let b = self.at(ix + 1, iz);
        let c = self.at(ix, iz + 1);
        let d = self.at(ix + 1, iz + 1);
        (a + (b - a) * u) + ((c + (d - c) * u) - (a + (b - a) * u)) * v
    }

    /// Brightness of a whole tile.
    pub fn tile(&self, tx: i32, tz: i32) -> f32 {
        self.sample(tx as f32 + 0.5, tz as f32 + 0.5)
    }

    pub fn tint_at(&self, tx: f32, tz: f32) -> f32 {
        let (i, j) = ((tx * SUB as f32) as i32, (tz * SUB as f32) as i32);
        let (i, j) = (i.clamp(0, LW as i32 - 1) as usize, j.clamp(0, LH as i32 - 1) as usize);
        self.tint[j * LW + i]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falloff_shape() {
        assert!(falloff(0.0, 5.0) > 0.99);
        assert_eq!(falloff(5.0, 5.0), 0.0);
        assert!(falloff(2.0, 5.0) > falloff(3.0, 5.0));
    }

    #[test]
    fn sources_add_and_blots_subtract() {
        let mut f = LightField::default();
        let s = Source { pos: Vec2::new(10.0, 10.0), radius: 5.0, strength: 0.6, tint: 0.0 };
        f.compute(&[s], &[]);
        let one = f.sample(10.0, 10.0);
        f.compute(&[s, s], &[]);
        assert!(f.sample(10.0, 10.0) > one);
        assert!(f.sample(30.0, 30.0) == 0.0);
        f.compute(&[s], &[(Vec2::new(10.0, 10.0), 3.0, 1.0)]);
        assert!(f.sample(10.0, 10.0) < one * 0.2);
    }

    #[test]
    fn tint_is_a_weighted_average() {
        let mut f = LightField::default();
        let a = Source { pos: Vec2::new(10.0, 10.0), radius: 5.0, strength: 1.0, tint: 1.0 };
        f.compute(&[a], &[]);
        assert!(f.tint_at(10.0, 10.0) > 0.9);
    }
}
