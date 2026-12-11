//! Axial hex coordinates, flat-top, screen y down. Direction 0 points right-down and
//! the directions run clockwise on screen, so `+1` is a clockwise turn.

use std::ops::{Add, Mul, Sub};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug, Default, Serialize, Deserialize)]
pub struct Hex {
    pub q: i32,
    pub r: i32,
}

pub const fn h(q: i32, r: i32) -> Hex {
    Hex { q, r }
}

pub const DIRS: [Hex; 6] = [h(1, 0), h(0, 1), h(-1, 1), h(-1, 0), h(0, -1), h(1, -1)];

impl Add for Hex {
    type Output = Hex;
    fn add(self, o: Hex) -> Hex {
        h(self.q + o.q, self.r + o.r)
    }
}
impl Sub for Hex {
    type Output = Hex;
    fn sub(self, o: Hex) -> Hex {
        h(self.q - o.q, self.r - o.r)
    }
}
impl Mul<i32> for Hex {
    type Output = Hex;
    fn mul(self, k: i32) -> Hex {
        h(self.q * k, self.r * k)
    }
}

impl Hex {
    pub fn dist(self, o: Hex) -> i32 {
        let d = self - o;
        (d.q.abs() + d.r.abs() + (d.q + d.r).abs()) / 2
    }

    /// Distance from the origin.
    pub fn ring(self) -> i32 {
        self.dist(h(0, 0))
    }

    pub fn neighbors(self) -> [Hex; 6] {
        DIRS.map(|d| self + d)
    }

    pub fn adjacent(self, o: Hex) -> bool {
        self.dist(o) == 1
    }

    /// One 60 degree clockwise turn about the origin.
    pub fn rot_cw(self) -> Hex {
        h(-self.r, self.q + self.r)
    }

    pub fn rot_ccw(self) -> Hex {
        h(self.q + self.r, -self.q)
    }

    /// `steps` clockwise turns (negative: counter-clockwise) about `pivot`.
    pub fn rot_about(self, pivot: Hex, steps: i32) -> Hex {
        let mut d = self - pivot;
        for _ in 0..steps.rem_euclid(6) {
            d = d.rot_cw();
        }
        pivot + d
    }

    /// Centre in pixels for a hex of circumradius `size` (unit y is straight down).
    pub fn to_pixel(self, size: f32) -> (f32, f32) {
        (size * 1.5 * self.q as f32, size * 3f32.sqrt() * (self.r as f32 + self.q as f32 / 2.0))
    }

    pub fn from_pixel(x: f32, y: f32, size: f32) -> Hex {
        let q = x / (size * 1.5);
        let r = y / (size * 3f32.sqrt()) - q / 2.0;
        round_axial(q, r)
    }
}

fn round_axial(q: f32, r: f32) -> Hex {
    let s = -q - r;
    let (mut rq, mut rr, rs) = (q.round(), r.round(), s.round());
    let (dq, dr, ds) = ((rq - q).abs(), (rr - r).abs(), (rs - s).abs());
    if dq > dr && dq > ds {
        rq = -rr - rs;
    } else if dr > ds {
        rr = -rq - rs;
    }
    h(rq as i32, rr as i32)
}

/// Hexes a point passes through while turning `steps` * 60 degrees about `pivot`
/// (excluding the start, including the end): used to find things in the way of a swing.
pub fn arc(from: Hex, pivot: Hex, steps: i32) -> Vec<Hex> {
    let (px, py) = pivot.to_pixel(1.0);
    let (fx, fy) = from.to_pixel(1.0);
    let (dx, dy) = (fx - px, fy - py);
    let total = steps as f32 * std::f32::consts::FRAC_PI_3;
    let n = 12;
    let mut out: Vec<Hex> = Vec::new();
    for i in 1..=n {
        let a = total * i as f32 / n as f32;
        let (s, c) = a.sin_cos();
        let (x, y) = (px + dx * c - dy * s, py + dx * s + dy * c);
        let hx = Hex::from_pixel(x, y, 1.0);
        if out.last() != Some(&hx) && hx != from {
            out.push(hx);
        }
    }
    out
}

/// Every hex on the board of the given radius.
pub fn board(radius: i32) -> Vec<Hex> {
    let mut v = Vec::new();
    for q in -radius..=radius {
        for r in -radius..=radius {
            let x = h(q, r);
            if x.ring() <= radius {
                v.push(x);
            }
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotation_is_clockwise_and_cyclic() {
        assert_eq!(DIRS[0].rot_cw(), DIRS[1]);
        assert_eq!(DIRS[5].rot_cw(), DIRS[0]);
        assert_eq!(h(2, -1).rot_ccw().rot_cw(), h(2, -1));
        let p = h(3, 1);
        let mut x = p;
        for _ in 0..6 {
            x = x.rot_about(h(1, 1), 1);
        }
        assert_eq!(x, p);
        assert_eq!(h(2, 0).rot_about(h(0, 0), -1), h(2, -2));
    }

    #[test]
    fn pixel_roundtrip() {
        for x in board(4) {
            let (px, py) = x.to_pixel(7.0);
            assert_eq!(Hex::from_pixel(px, py, 7.0), x);
        }
    }

    #[test]
    fn distances() {
        assert_eq!(h(0, 0).dist(h(2, -1)), 2);
        assert_eq!(h(1, 1).dist(h(-1, -1)), 4);
        assert_eq!(board(3).len(), 37);
    }

    #[test]
    fn arcs_pass_through_the_ring() {
        let a = arc(h(2, 0), h(0, 0), 1);
        assert_eq!(*a.last().unwrap(), h(0, 2));
        assert!(a.iter().all(|x| x.ring() >= 2 || x.ring() == 2), "{a:?}");
        assert!(a.len() >= 2);
    }
}
