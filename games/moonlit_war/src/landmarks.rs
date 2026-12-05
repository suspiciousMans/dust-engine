//! Landmark and set-piece models: the Riverblade, the spear keep, the bolt
//! and its market, the lake's piers and shield, and Ossan with his Crown.
//!
//! References: the worn, over-scaled weapon-ruins of Shadow of the Colossus
//! and Dark Souls (rust, moss, hammered iron bands), medieval market stalls
//! with scalloped awnings, and weathered timber piers. Everything is built
//! in world units around the model origin its caller places.

use dust_engine::glam::{Mat4, Vec2, Vec3};
use dust_engine::mesh::MeshData;

use crate::modeling::*;

const TAU: f32 = std::f32::consts::TAU;
const PI: f32 = std::f32::consts::PI;

fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn t(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_translation(v3(x, y, z))
}

struct Lcg(u32);
impl Lcg {
    fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(2654435761).wrapping_add(12345))
    }
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

fn ring(n: usize) -> Vec<Vec2> {
    (0..n).map(|i| { let a = i as f32 / n as f32 * TAU; Vec2::new(a.cos(), a.sin()) }).collect()
}

/// Weathered steel: slightly bluish, with rust blooms and edge highlights.
fn steel(base: [f32; 3], p: Vec3, seed: u32, scale: f32) -> [f32; 3] {
    let n = vnoise(p * scale, seed);
    let rust = ((vnoise(p * scale * 0.4, seed + 7) - 0.62) * 4.0).clamp(0.0, 1.0);
    let c = mul3(base, 0.8 + 0.4 * n);
    lerp3(c, [0.33, 0.19, 0.13], rust * 0.7)
}

// ------------------------------------------------------------------ the Riverblade

/// The blade's long flat, x 41..140: lens section with bevelled edges and a
/// shallow fuller. Top at y = 5 so it matches the walkable surface.
pub fn sword_blade() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| {
        let edge = ((p.z.abs() - 4.5) / 3.5).clamp(0.0, 1.0);
        let c = steel([0.26, 0.30, 0.40], p, 3, 0.22);
        let c = lerp3(c, [0.5, 0.55, 0.68], edge * 0.55 * (p.y / 5.0).clamp(0.0, 1.0));
        if p.y > 4.75 && p.z.abs() < 1.6 { mul3(c, 0.68) } else { c }
    });
    let outline: Vec<Vec2> = [
        (0.95, 0.0), (1.0, 0.12), (1.0, 0.6), (0.84, 0.88), (0.6, 1.0), (0.3, 0.97), (0.0, 0.8), (0.0, -0.8), (0.3, -0.97),
        (0.6, -1.0), (0.84, -0.88), (1.0, -0.6), (1.0, -0.12),
    ].iter().map(|&(x, y)| Vec2::new(x, y)).collect();
    b.sweep(&[v3(41.0, 0.0, 0.0), v3(90.0, 0.0, 0.0), v3(140.0, 0.0, 0.0)], &outline, |u| Vec2::new(5.0, 8.0 - 1.75 * u), 14);
    // Maker's runes sunk along the fuller: a row of dark chips.
    b.color([0.1, 0.12, 0.17]);
    for i in 0..9 {
        let x = 50.0 + i as f32 * 9.0;
        b.at(t(x, 5.0, 0.0), |b| { b.rounded_box(v3(3.2, 0.3, 0.7), 0.3, 4); });
    }
    b.finish()
}

/// The snapped shard, x 140..182, top at y = 9 and tapering to a point.
pub fn sword_shard() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| {
        let edge = ((p.z.abs() - 2.0) / 2.5).clamp(0.0, 1.0);
        let c = steel([0.28, 0.32, 0.44], p, 9, 0.3);
        lerp3(c, [0.55, 0.6, 0.72], edge * 0.5)
    });
    let outline: Vec<Vec2> = [
        (1.0, 0.0), (1.0, 0.5), (0.8, 0.9), (0.5, 1.0), (0.15, 0.9), (0.0, 0.6), (0.0, -0.6), (0.15, -0.9), (0.5, -1.0), (0.8, -0.9),
        (1.0, -0.5),
    ].iter().map(|&(x, y)| Vec2::new(x, y)).collect();
    let n = 10;
    let top = |u: f32| if u < 0.64 { 9.0 } else { 9.0 * (1.0 - ((u - 0.64) / 0.36).powf(1.4)).max(0.0) + 0.05 };
    let path: Vec<Vec3> = (0..=n).map(|i| { let u = i as f32 / n as f32; v3(140.0 + 42.0 * u, (9.0 - top(u)) * 0.5 + 0.0 * u, 0.0) }).collect();
    b.sweep(&path, &outline, move |u| Vec2::new(top(u), (4.0 * (1.0 - u * u * 0.85)).max(0.05)), 18);
    b.finish()
}

/// Pommel and wrapped grip lying along +X from the origin.
pub fn sword_hilt() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| steel([0.2, 0.22, 0.3], p, 5, 0.4));
    // A wheel pommel: a thick disc with a raised boss and a notched rim.
    b.at(t(-1.0, 5.0, 0.0) * rot(Vec3::Z, -PI / 2.0), |b| {
        b.lathe(&[(0.0, -2.4), (4.6, -2.3), (6.1, -1.4), (6.4, 0.0), (6.1, 1.4), (4.6, 2.3), (3.0, 2.6), (2.2, 3.4), (0.0, 3.8)], 20, |a, v| 1.0 + 0.035 * (a * 12.0).sin() * (1.0 - (v - 0.5).abs() * 2.0));
    });
    b.color([0.13, 0.14, 0.2]);
    b.at(t(-1.0, 5.0, 0.0) * rot(Vec3::Z, -PI / 2.0), |b| {
        b.lathe(&[(2.6, -2.6), (3.4, -2.4), (3.4, -2.0), (2.6, -1.8)], 14, |_, _| 1.0);
    });
    // Leather-wrapped grip.
    b.paint(|p| {
        let wrap = ((p.x * 1.6 + p.z * 0.8).sin() * 0.5 + 0.5).powf(1.5);
        lerp3([0.12, 0.075, 0.07], [0.22, 0.14, 0.11], wrap)
    });
    b.at(t(5.0, 4.0, 0.0) * rot(Vec3::Z, -PI / 2.0), |b| {
        b.lathe(&[(0.0, 0.0), (2.9, 0.0), (3.2, 4.0), (3.0, 14.0), (3.3, 24.0), (3.1, 30.0), (0.0, 30.0)], 12, |a, v| 1.0 + 0.04 * (a * 3.0 + v * 60.0).sin());
    });
    // Iron ferrules at both ends of the grip.
    b.color([0.14, 0.15, 0.2]);
    for x in [5.5f32, 34.0] {
        b.at(t(x, 4.0, 0.0) * rot(Vec3::Z, -PI / 2.0), |b| {
            b.lathe(&[(2.9, -0.7), (3.7, -0.5), (3.7, 0.5), (2.9, 0.7)], 12, |_, _| 1.0);
        });
    }
    b.finish()
}

/// The crossguard at x ~ 38: a thick bar with upswept, knobbed quillons.
pub fn sword_guard() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| steel([0.24, 0.27, 0.37], p, 11, 0.3));
    let path = [v3(38.0, 9.6, -35.0), v3(38.0, 6.6, -27.0), v3(38.0, 5.5, -10.0), v3(38.0, 5.5, 10.0), v3(38.0, 6.6, 27.0), v3(38.0, 9.6, 35.0)];
    let bar: Vec<Vec2> = [(1.0, 0.0), (0.85, 0.7), (0.0, 1.0), (-0.85, 0.7), (-1.0, 0.0), (-0.85, -0.7), (0.0, -1.0), (0.85, -0.7)].iter().map(|&(x, y)| Vec2::new(x, y)).collect();
    b.sweep(&path, &bar, |u| {
        let e = (2.0 * (u - 0.5)).abs();
        Vec2::new(5.5 - 3.3 * e.powf(2.2), 2.6 - 1.2 * e)
    }, 26);
    for sz in [-1.0f32, 1.0] {
        b.at(t(38.0, 10.4, sz * 35.5), |b| {
            b.blob(v3(2.6, 3.4, 2.6), 10, 7, Some((0.08, 4)));
        });
    }
    // Central collar where the grip meets the guard.
    b.color([0.18, 0.2, 0.28]);
    b.at(t(37.0, 5.5, 0.0) * rot(Vec3::Z, -PI / 2.0), |b| {
        b.lathe(&[(3.0, 0.0), (4.4, 0.4), (4.6, 1.0), (3.8, 2.0), (3.0, 2.4)], 12, |_, _| 1.0);
    });
    b.finish()
}

// ------------------------------------------------------------------ the spear

/// A broken spear shaft lying along -Z (origin at its start, axis y = 0, radius 3),
/// with iron bindings every 12 units and splintered ends where it snapped.
pub fn spear_shaft(len: f32, splint_start: bool, splint_end: bool) -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| {
        let grain = vnoise(v3(p.x * 2.0, p.y * 0.15, p.z * 2.0), 21);
        let c = lerp3([0.2, 0.135, 0.105], [0.11, 0.075, 0.065], grain);
        let moss = ((p.y - 1.0) / 2.0).clamp(0.0, 1.0) * ((vnoise(p * 0.3, 3) - 0.55) * 4.0).clamp(0.0, 1.0);
        lerp3(c, [0.1, 0.17, 0.14], moss * 0.6)
    });
    b.at(rot(Vec3::X, -PI / 2.0), |b| {
        b.lathe(&[(0.0, 0.0), (2.85, 0.0), (3.0, 3.0), (3.05, len * 0.5), (3.0, len - 3.0), (2.8, len), (0.0, len)], 14, |a, v| 1.0 + 0.04 * (a * 4.0 + v * len * 0.3).sin());
        b.color([0.2, 0.22, 0.3]);
        let mut y = 5.0;
        while y < len - 2.0 {
            b.at(t(0.0, y, 0.0), |b| {
                b.lathe(&[(2.95, -0.55), (3.45, -0.4), (3.5, 0.0), (3.45, 0.4), (2.95, 0.55)], 14, |_, _| 1.0);
            });
            y += 12.0;
        }
        // Splinters.
        b.paint(|_| [0.3, 0.22, 0.16]);
        for (on, y0, dir) in [(splint_start, 0.0f32, -1.0f32), (splint_end, len, 1.0)] {
            if !on {
                continue;
            }
            for k in 0..5 {
                let x = (k as f32 - 2.0) * 1.15;
                let z = ((k * 3) % 5) as f32 * 0.5 - 1.0;
                let l = 2.5 + (k % 3) as f32 * 1.7;
                b.tube(&[v3(x, y0, z), v3(x * 1.1, y0 + dir * l * 0.5, z), v3(x * 1.3, y0 + dir * l, z)], |u| 0.55 * (1.0 - u * 0.95), 5);
            }
        }
    });
    b.finish()
}

/// The great spearhead, lying tip to -Z (origin at the middle of the blade).
pub fn spear_head() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| {
        let edge = (p.x.abs() / 6.4).clamp(0.0, 1.0);
        lerp3(steel([0.27, 0.3, 0.4], p, 17, 0.2), [0.55, 0.6, 0.72], edge * edge * 0.6)
    });
    b.at(rot(Vec3::X, -PI / 2.0) * t(0.0, -13.0, 0.0), |b| {
        // Leaf blade: a flattened lathe with a raised midrib.
        b.at(Mat4::from_scale(v3(1.0, 1.0, 0.24)), |b| {
            b.lathe(&[(0.0, 0.0), (4.2, 0.6), (6.3, 6.0), (6.5, 12.0), (5.0, 22.0), (2.6, 30.0), (0.8, 35.0), (0.0, 36.5)], 18, |_, _| 1.0);
        });
        b.at(Mat4::from_scale(v3(1.0, 1.0, 0.7)), |b| {
            b.lathe(&[(0.0, 2.0), (1.2, 3.0), (1.3, 14.0), (0.9, 26.0), (0.0, 34.5)], 10, |_, _| 1.0);
        });
        // Socket.
        b.color([0.2, 0.22, 0.3]);
        b.lathe(&[(0.0, -14.0), (2.3, -14.0), (2.2, -8.0), (2.9, -2.0), (3.4, 0.5), (0.0, 0.8)], 12, |_, _| 1.0);
        b.lathe(&[(2.0, -12.5), (3.1, -12.2), (3.1, -11.2), (2.0, -10.9)], 12, |_, _| 1.0);
    });
    b.finish()
}

/// A broken wall of dressed stone, 10 wide, 3 thick, 8 tall (scale Y to vary).
pub fn keep_wall() -> MeshData {
    let mut b = Builder::new();
    b.flat(true);
    let mut r = Lcg::new(77);
    b.paint(|p| {
        let n = vnoise(p * 1.7, 5);
        let moss = (1.0 - (p.y / 2.2).clamp(0.0, 1.0)) * ((vnoise(p * 0.8, 9) - 0.35) * 2.5).clamp(0.0, 1.0);
        lerp3(mul3([0.2, 0.2, 0.26], 0.75 + 0.5 * n), [0.1, 0.17, 0.14], moss * 0.7)
    });
    for row in 0..8 {
        let y = row as f32 + 0.5;
        let h = 0.94;
        let mut x: f32 = -5.0;
        let off = if row % 2 == 0 { 0.0 } else { 1.1 };
        x -= off;
        while x < 5.0 {
            let w = r.range(1.7, 3.2);
            let (x0, x1) = (x.max(-5.0), (x + w).min(5.0));
            x += w;
            if x1 - x0 < 0.5 {
                continue;
            }
            // Rubble at the top: higher courses lose more stones.
            if row >= 4 && r.next() < (row as f32 - 3.0) * 0.17 {
                continue;
            }
            b.at(t((x0 + x1) * 0.5, y, r.range(-0.05, 0.05)), |b| {
                b.rounded_box(v3(x1 - x0 - 0.06, h, 3.0 - r.range(0.0, 0.25)), 0.22, 4);
            });
        }
    }
    b.finish()
}

/// An iron brazier on three legs, about 1.3 tall; the flame is a separate model.
pub fn brazier() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| steel([0.1, 0.1, 0.13], p, 4, 0.8));
    b.lathe(&[(0.0, 0.7), (0.3, 0.72), (0.55, 0.95), (0.62, 1.15), (0.58, 1.2), (0.45, 1.05), (0.0, 0.92)], 12, |_, _| 1.0);
    for i in 0..3 {
        let a = i as f32 / 3.0 * TAU + 0.4;
        b.tube(&[v3(a.cos() * 0.5, 0.85, a.sin() * 0.5), v3(a.cos() * 0.62, 0.35, a.sin() * 0.62), v3(a.cos() * 0.7, 0.0, a.sin() * 0.7)], |u| 0.07 - 0.02 * u, 5);
    }
    b.color([0.9, 0.35, 0.1]);
    b.at(t(0.0, 1.0, 0.0), |b| { b.blob(v3(0.45, 0.14, 0.45), 8, 4, Some((0.2, 3))); });
    b.finish()
}

/// A snapped spear stuck in the ground, ~9 tall, the head still on.
pub fn broken_spear() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.2, 0.14, 0.11], [0.1, 0.075, 0.07], vnoise(v3(p.x * 3.0, p.y * 0.4, p.z * 3.0), 2)));
    b.tube(&[v3(0.0, 0.0, 0.0), v3(0.02, 3.5, 0.0), v3(0.0, 7.2, 0.02)], |_| 0.19, 6);
    b.color([0.2, 0.22, 0.3]);
    b.at(t(0.0, 7.0, 0.0), |b| { b.lathe(&[(0.2, -0.2), (0.34, 0.0), (0.3, 1.2), (0.0, 1.3)], 8, |_, _| 1.0); });
    b.paint(|p| steel([0.3, 0.33, 0.43], p, 8, 0.8));
    b.at(t(0.0, 8.1, 0.0) * Mat4::from_scale(v3(1.0, 1.0, 0.25)), |b| {
        b.lathe(&[(0.0, 0.0), (0.7, 0.3), (0.9, 1.0), (0.5, 2.1), (0.0, 3.0)], 10, |_, _| 1.0);
    });
    // Tattered pennant tied below the head.
    b.paint(|p| lerp3([0.38, 0.1, 0.14], [0.2, 0.06, 0.1], (p.x / 1.2).clamp(0.0, 1.0)));
    b.cloth(4, 4, |u, v| v3(0.2 + u * (1.2 - 0.5 * v), 6.9 - v * 1.3 - u * 0.2 * (u * 5.0).sin(), (u * 3.0).sin() * 0.12));
    b.finish()
}

// ------------------------------------------------------------------ the bolt and its market

/// Half of the great bolt, lying along +X from x = 7 (axis at y = 0, radius 4.8).
/// `head`: the buried barbed head at the far end; otherwise fletching.
/// The jagged break faces -X. Mirror by yawing 180 degrees.
pub fn bolt_half(head: bool) -> MeshData {
    let r = 4.8f32;
    let l = 255.0f32;
    let mut b = Builder::new();
    b.paint(move |p| {
        let under = (-p.y / r).clamp(0.0, 1.0);
        let c = steel([0.33, 0.36, 0.47], p, 31, 0.15);
        let c = lerp3(c, [0.12, 0.13, 0.18], under * 0.35);
        let wear = ((vnoise(v3(p.x * 0.05, p.y, p.z), 4) - 0.7) * 5.0).clamp(0.0, 1.0);
        lerp3(c, [0.4, 0.2, 0.12], wear * 0.5)
    });
    // Shaft profile with a raised band every 14 units.
    let mut prof: Vec<(f32, f32)> = vec![(0.0, 0.0), (r - 0.4, 0.0), (r, 0.5)];
    let mut y = 6.0;
    while y < l - 40.0 {
        prof.extend_from_slice(&[(r, y - 0.9), (r + 0.55, y - 0.5), (r + 0.55, y + 0.5), (r, y + 0.9)]);
        y += 14.0;
    }
    if head {
        prof.extend_from_slice(&[(r, l - 38.0), (r + 2.2, l - 35.0), (r + 1.4, l - 30.0), (r * 0.8, l - 14.0), (r * 0.35, l - 4.0), (0.0, l)]);
    } else {
        prof.extend_from_slice(&[(r, l - 10.0), (r - 0.6, l - 4.0), (r - 1.0, l)]);
        prof.push((0.0, l));
    }
    b.at(t(7.0, 0.0, 0.0) * rot(Vec3::Z, -PI / 2.0), |b| {
        b.lathe(&prof, 18, |a, v| 1.0 + 0.012 * (a * 5.0 + v * 70.0).sin());
    });
    if head {
        // Barbs.
        b.paint(|p| steel([0.3, 0.33, 0.43], p, 33, 0.3));
        for k in 0..3 {
            let a = k as f32 / 3.0 * TAU;
            b.at(rot(Vec3::X, a), |b| {
                b.cloth(4, 4, move |u, v| v3(7.0 + l - 36.0 + u * 22.0 * (1.0 - 0.2 * v), r + 1.0 + v * (4.5 - 4.0 * u) * 1.0, 0.0));
            });
        }
    } else {
        // Fletching: three swept vanes of dark red leather.
        b.paint(move |p| lerp3([0.45, 0.14, 0.17], [0.22, 0.08, 0.12], ((p.x - 7.0 - (l - 34.0)) / 24.0).clamp(0.0, 1.0)));
        for k in 0..3 {
            let a = k as f32 / 3.0 * TAU + 0.5;
            b.at(rot(Vec3::X, a), |b| {
                b.cloth(6, 4, move |u, v| {
                    let x = 7.0 + l - 34.0 + u * 26.0;
                    let rad = r - 0.2 + v * (7.0 * (0.25 + 0.75 * u)) * (1.0 - 0.15 * (u * 6.0).sin().abs());
                    v3(x, rad, 0.4 * v * (1.0 - u))
                });
            });
        }
    }
    // The jagged break, facing -X.
    b.paint(|p| lerp3([0.45, 0.22, 0.14], [0.2, 0.16, 0.15], vnoise(p * 2.0, 6)));
    for k in 0..7 {
        let a = k as f32 / 7.0 * TAU + 0.3;
        let rad = r * 0.72;
        let l2 = 1.6 + (k * 5 % 4) as f32 * 0.9;
        b.tube(&[v3(7.3, a.cos() * rad, a.sin() * rad), v3(7.3 - l2 * 0.5, a.cos() * rad * 0.9, a.sin() * rad * 0.9), v3(7.3 - l2, a.cos() * rad * 0.7, a.sin() * rad * 0.7)], |u| 0.65 * (1.0 - u * 0.95), 5);
    }
    b.finish()
}

/// A market stall, 5 x 3.4 footprint, ~5.6 tall with a scalloped awning.
pub fn market_stall(warm: bool) -> MeshData {
    let mut b = Builder::new();
    let (c0, c1) = if warm { ([0.5, 0.15, 0.17], [0.55, 0.45, 0.35]) } else { ([0.14, 0.17, 0.3], [0.38, 0.4, 0.45]) };
    let wood = |p: Vec3| lerp3([0.26, 0.18, 0.13], [0.15, 0.1, 0.08], vnoise(v3(p.x * 2.0, p.y * 6.0, p.z * 2.0), 41));
    b.paint(move |p| wood(p));
    // Counter with plank fronts.
    b.at(t(0.0, 0.55, 0.0), |b| { b.rounded_box(v3(5.0, 1.1, 3.4), 0.18, 4); });
    b.color([0.1, 0.07, 0.06]);
    b.at(t(0.0, 1.12, 0.0), |b| { b.rounded_box(v3(5.15, 0.14, 3.55), 0.2, 4); });
    // Posts with crossbars.
    b.paint(move |p| wood(p));
    for (dx, dz) in [(-2.3f32, -1.5f32), (2.3, -1.5), (-2.3, 1.5), (2.3, 1.5)] {
        b.tube(&[v3(dx, 1.0, dz), v3(dx * 1.01, 2.6, dz), v3(dx * 1.02, 4.0, dz)], |_| 0.13, 6);
    }
    b.tube(&[v3(-2.35, 3.85, -1.5), v3(2.35, 3.85, -1.5)], |_| 0.09, 5);
    b.tube(&[v3(-2.35, 3.85, 1.5), v3(2.35, 3.85, 1.5)], |_| 0.09, 5);
    // Awning: four hipped panels meeting at a peak, striped, scalloped at the eaves.
    b.paint(move |p| if ((p.x + 4.0) * 0.9).floor() as i32 % 2 == 0 { c0 } else { c1 });
    let peak = v3(0.0, 5.7, 0.0);
    let eave = |i: usize| -> Vec3 { let (x, z) = [(-3.5f32, -2.7f32), (3.5, -2.7), (3.5, 2.7), (-3.5, 2.7)][i % 4]; v3(x, 3.95, z) };
    for i in 0..4 {
        let (a, c) = (eave(i), eave(i + 1));
        b.cloth(8, 4, move |u, v| {
            let e = a.lerp(c, u);
            let scallop = 0.3 * ((u * 4.0 * PI).sin().abs() - 1.0) * (1.0 - v);
            let sag = 0.14 * (u * PI).sin() * (1.0 - v);
            e.lerp(peak, v * 0.97) + v3(0.0, scallop - sag, 0.0)
        });
    }
    b.color([0.1, 0.08, 0.07]);
    b.at(t(0.0, 5.7, 0.0), |b| { b.blob(v3(0.14, 0.2, 0.14), 6, 4, None); });
    // Goods: sacks, a crate and jars.
    b.paint(|p| lerp3([0.35, 0.3, 0.22], [0.2, 0.17, 0.13], vnoise(p * 4.0, 5)));
    for (x, z) in [(-1.6f32, 0.2f32), (-0.7, -0.4)] {
        b.at(t(x, 1.38, z), |b| { b.blob(v3(0.42, 0.34, 0.38), 8, 6, Some((0.1, 3))); });
    }
    b.paint(move |p| wood(p));
    b.at(t(1.2, 1.4, 0.2), |b| { b.rounded_box(v3(0.8, 0.55, 0.8), 0.2, 4); });
    b.color([0.25, 0.3, 0.32]);
    for (x, z) in [(0.3f32, -0.6f32), (0.55, 0.5), (1.9, -0.55)] {
        b.at(t(x, 1.3, z), |b| { b.lathe(&[(0.0, 0.0), (0.2, 0.0), (0.22, 0.2), (0.12, 0.38), (0.1, 0.5), (0.0, 0.5)], 8, |_, _| 1.0); });
    }
    b.finish()
}

/// A stone well with a little roof, 2.5 outer radius, 1.8 high.
pub fn well() -> MeshData {
    let mut b = Builder::new();
    b.flat(true);
    b.paint(|p| {
        let n = vnoise(p * 2.0, 17);
        let moss = (1.0 - (p.y / 1.4).clamp(0.0, 1.0)) * ((vnoise(p, 3) - 0.4) * 2.0).clamp(0.0, 1.0);
        lerp3(mul3([0.22, 0.22, 0.27], 0.75 + 0.5 * n), [0.1, 0.17, 0.14], moss * 0.6)
    });
    let n = 16;
    for i in 0..n {
        let a = (i as f32 + 0.5) / n as f32 * TAU;
        b.at(Mat4::from_rotation_y(-a) * t(2.2, 0.0, 0.0), |b| {
            for row in 0..2 {
                b.at(t(0.0, 0.4 + row as f32 * 0.72, 0.0), |b| { b.rounded_box(v3(0.7, 0.7, 1.0), 0.22, 4); });
            }
        });
    }
    // Dark water far below.
    b.color([0.02, 0.03, 0.06]);
    b.at(t(0.0, 0.9, 0.0), |b| { b.lathe(&[(0.0, 0.0), (1.8, 0.0)], 14, |_, _| 1.0); });
    // Posts, beam, roof, crank and bucket.
    b.paint(|p| lerp3([0.24, 0.16, 0.12], [0.14, 0.1, 0.08], vnoise(p * 5.0, 2)));
    for sx in [-1.0f32, 1.0] {
        b.tube(&[v3(sx * 2.0, 1.4, 0.0), v3(sx * 2.0, 3.0, 0.0), v3(sx * 1.95, 4.2, 0.0)], |_| 0.16, 6);
    }
    b.tube(&[v3(-2.3, 3.4, 0.0), v3(2.3, 3.4, 0.0)], |_| 0.11, 6);
    b.color([0.2, 0.14, 0.12]);
    b.at(t(0.0, 4.2, 0.0), |b| {
        b.cloth(3, 3, |u, v| v3((u - 0.5) * 5.6, (1.0 - (2.0 * v - 1.0).abs()) * 0.01 + 0.4 * (1.0 - (2.0 * u - 1.0).abs()), (v - 0.5) * 3.0));
    });
    b.color([0.12, 0.09, 0.08]);
    b.tube(&[v3(0.0, 3.4, 0.0), v3(0.0, 2.4, 0.0)], |_| 0.02, 4);
    b.at(t(0.0, 2.1, 0.0), |b| { b.lathe(&[(0.0, 0.0), (0.2, 0.0), (0.26, 0.3), (0.0, 0.3)], 8, |_, _| 1.0); });
    b.finish()
}

// ------------------------------------------------------------------ the lake

/// A timber pier segment 6 wide running along Z (centred; top at y = 0),
/// with piles reaching 12 down into the water.
pub fn pier(len: f32) -> MeshData {
    let mut b = Builder::new();
    let mut r = Lcg::new((len * 7.0) as u32);
    b.paint(|p| lerp3([0.25, 0.2, 0.19], [0.1, 0.1, 0.12], vnoise(v3(p.x * 4.0, p.y, p.z * 1.4), 8)));
    // Planks across.
    let n = (len / 0.62) as usize;
    for i in 0..n {
        let z = -len * 0.5 + (i as f32 + 0.5) * len / n as f32;
        let tone = r.range(0.7, 1.15);
        b.paint(move |p| mul3(lerp3([0.27, 0.22, 0.2], [0.14, 0.13, 0.15], vnoise(v3(p.x * 2.0, p.y, p.z * 5.0), 8)), tone));
        b.at(t(r.range(-0.05, 0.05), -0.12, z), |b| { b.rounded_box(v3(6.05, 0.26, len / n as f32 - 0.07), 0.2, 3); });
    }
    // Stringers and rails.
    b.color([0.12, 0.1, 0.1]);
    for x in [-2.6f32, 0.0, 2.6] {
        b.at(t(x, -0.55, 0.0), |b| { b.rounded_box(v3(0.35, 0.4, len), 0.2, 3); });
    }
    b.paint(|p| lerp3([0.2, 0.15, 0.13], [0.09, 0.08, 0.09], vnoise(p * 3.0, 5)));
    for sx in [-1.0f32, 1.0] {
        b.at(t(sx * 3.0, 0.12, 0.0), |b| { b.rounded_box(v3(0.45, 0.3, len + 0.2), 0.2, 3); });
    }
    // Piles.
    let mut z = -len * 0.5 + 2.0;
    while z < len * 0.5 {
        for sx in [-3.0f32, 3.0] {
            b.paint(|p| {
                let wet = ((p.y + 4.0) / 4.0).clamp(0.0, 1.0);
                lerp3([0.06, 0.07, 0.08], mul3([0.16, 0.12, 0.1], 0.8 + 0.4 * vnoise(p * 4.0, 2)), wet)
            });
            b.tube(&[v3(sx, -12.0, z), v3(sx, -6.0, z), v3(sx, 0.18, z)], |_| 0.36, 8);
            b.color([0.2, 0.2, 0.24]);
            b.at(t(sx, -0.2, z), |b| { b.lathe(&[(0.34, -0.1), (0.46, 0.0), (0.46, 0.14), (0.34, 0.26)], 8, |_, _| 1.0); });
        }
        z += 7.0;
    }
    b.finish()
}

/// The great shield's boss: a disc, 18 radius, top at y = 0, with raised rings.
pub fn shield_boss() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| {
        let r = (p.x * p.x + p.z * p.z).sqrt();
        let c = steel([0.3, 0.34, 0.44], p, 61, 0.25);
        let ring = ((r - 17.0).abs() < 0.6) as u8 as f32;
        lerp3(c, [0.55, 0.6, 0.72], ring * 0.6)
    });
    b.lathe(&[(0.0, -1.2), (17.2, -1.2), (18.0, -1.0), (18.2, -0.2), (17.8, 0.02), (16.5, 0.04), (0.0, 0.04)], 40, |_, _| 1.0);
    // Raised bands, low enough to walk across.
    b.color([0.22, 0.25, 0.34]);
    for (r0, w) in [(15.0f32, 0.5f32), (11.5, 0.4), (7.5, 0.5)] {
        b.lathe(&[(r0 - w, 0.0), (r0 - w * 0.5, 0.1), (r0 + w * 0.5, 0.1), (r0 + w, 0.0)], 40, |_, _| 1.0);
    }
    // Hammered rivets around the rim.
    b.color([0.45, 0.5, 0.62]);
    for i in 0..24 {
        let a = i as f32 / 24.0 * TAU;
        b.at(t(a.cos() * 16.2, 0.04, a.sin() * 16.2), |b| { b.blob(v3(0.4, 0.14, 0.4), 6, 4, None); });
    }
    b.finish()
}

/// Glowing inlay for the shield: two rings and eight spokes, flat on the boss.
pub fn shield_inlay() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| { let r = (p.x * p.x + p.z * p.z).sqrt(); lerp3([0.45, 0.6, 0.95], [0.8, 0.9, 1.0], (1.0 - r / 14.0).clamp(0.0, 1.0)) });
    for (r0, w) in [(13.0f32, 0.28f32), (9.2, 0.22), (5.0, 0.2)] {
        b.lathe(&[(r0 - w, 0.0), (r0 - w * 0.5, 0.05), (r0 + w * 0.5, 0.05), (r0 + w, 0.0)], 48, |_, _| 1.0);
    }
    for i in 0..8 {
        let a = i as f32 / 8.0 * TAU;
        b.at(rot(Vec3::Y, -a), |b| {
            b.at(t(9.0, 0.05, 0.0), |b| { b.rounded_box(v3(8.0, 0.1, 0.35), 0.2, 3); });
        });
    }
    b.at(t(0.0, 0.05, 0.0), |b| { b.lathe(&[(0.0, 0.0), (1.5, 0.0), (1.0, 0.12), (0.0, 0.18)], 12, |_, _| 1.0); });
    b.finish()
}

/// A standing plate of the shield's broken rim: 7.5 along Z, 2 thick, 6.5 tall.
pub fn shield_rim() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| {
        let rust = ((vnoise(p * 0.5, 4) - 0.55) * 3.0).clamp(0.0, 1.0);
        let c = steel([0.31, 0.35, 0.45], p, 71, 0.35);
        let streak = ((vnoise(v3(p.x * 2.0, p.y * 0.25, p.z * 2.0), 6) - 0.6) * 3.0).clamp(0.0, 1.0) * (1.0 - p.y / 6.5);
        lerp3(lerp3(c, [0.4, 0.22, 0.14], rust * 0.4), [0.16, 0.12, 0.1], streak * 0.5)
    });
    b.at(t(0.0, 3.1, 0.0), |b| { b.rounded_box(v3(2.0, 6.4, 7.4), 0.2, 6); });
    b.at(t(0.0, 6.2, 0.0), |b| { b.rounded_box(v3(2.5, 0.7, 7.8), 0.3, 5); });
    b.color([0.5, 0.55, 0.68]);
    for k in 0..4 {
        let z = (k as f32 - 1.5) * 1.8;
        for y in [1.0f32, 5.0] {
            b.at(t(-1.05, y, z), |b| { b.blob(v3(0.25, 0.25, 0.25), 6, 4, None); });
        }
    }
    b.finish()
}

// ------------------------------------------------------------------ Ossan

fn moss_stone(p: Vec3, seed: u32, top: f32) -> [f32; 3] {
    let n = vnoise(p * 0.12, seed);
    let base = lerp3([0.32, 0.34, 0.45], [0.46, 0.49, 0.64], n);
    let moss = ((p.y / top - 0.55) * 3.0).clamp(0.0, 1.0) * ((vnoise(p * 0.2, seed + 1) - 0.35) * 2.5).clamp(0.0, 1.0);
    let crack = ((vnoise(p * 0.6, seed + 2) - 0.72) * 6.0).clamp(0.0, 1.0);
    lerp3(lerp3(base, [0.12, 0.2, 0.2], moss * 0.65), [0.1, 0.1, 0.15], crack * 0.5)
}

/// Ossan's leg: a thigh laid along the ground and the folded knee behind it.
/// World-placed: thigh centred on z = -150, knee on z = -186 (at x = `x`).
pub fn ossan_leg(x: f32) -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| moss_stone(p, 81, 30.0));
    b.at(t(x, 8.5, -150.0), |b| { b.blob(v3(9.5, 9.5, 24.0), 14, 10, Some((0.07, 5))); });
    // Knee guard and greave plates banded over the stone.
    b.paint(|p| steel([0.3, 0.33, 0.44], p, 83, 0.1));
    b.at(t(x, 14.0, -186.0), |b| { b.blob(v3(10.5, 15.0, 12.0), 14, 10, Some((0.06, 9))); });
    b.at(t(x, 11.0, -134.0), |b| { b.rounded_box(v3(20.0, 7.0, 8.0), 0.35, 8); });
    b.at(t(x, 15.0, -170.0), |b| { b.rounded_box(v3(19.0, 10.0, 6.0), 0.35, 8); });
    b.finish()
}

/// Ossan's torso, shoulders and belt, centred on x = 0 (world placed).
pub fn ossan_torso() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| moss_stone(p, 91, 90.0));
    // Broad chest over a narrower waist, built from rounded slabs so the outline is armour, not a snowman.
    b.at(t(0.0, 58.0, -200.0), |b| { b.rounded_box(v3(62.0, 44.0, 32.0), 0.34, 12); });
    b.at(t(0.0, 30.0, -200.0), |b| { b.rounded_box(v3(46.0, 34.0, 28.0), 0.34, 12); });
    // Sloped shoulder plates swept out and down.
    for sx in [-1.0f32, 1.0] {
        b.at(t(sx * 33.0, 74.0, -200.0) * rot(Vec3::Z, -sx * 0.32), |b| { b.rounded_box(v3(30.0, 11.0, 26.0), 0.3, 10); });
        b.at(t(sx * 40.0, 66.0, -200.0) * rot(Vec3::Z, -sx * 0.6), |b| { b.rounded_box(v3(18.0, 10.0, 22.0), 0.3, 8); });
    }
    // Neck.
    b.at(t(0.0, 82.0, -194.0), |b| { b.rounded_box(v3(18.0, 10.0, 16.0), 0.4, 8); });
    // Belt, hanging plates and chest bands in worked steel.
    b.paint(|p| steel([0.27, 0.3, 0.4], p, 93, 0.12));
    b.at(t(0.0, 16.0, -200.0), |b| { b.rounded_box(v3(50.0, 6.0, 31.0), 0.3, 12); });
    for i in 0..5 {
        let x = (i as f32 - 2.0) * 9.0;
        b.at(t(x, 8.0, -214.5), |b| { b.rounded_box(v3(7.0, 14.0, 3.0), 0.3, 6); });
    }
    for k in 0..3 {
        b.at(t(0.0, 46.0 + k as f32 * 11.0, -184.0), |b| { b.rounded_box(v3(44.0 - k as f32 * 5.0, 3.6, 5.0), 0.3, 8); });
    }
    // A hanging cloak of moss and vines down his back.
    b.paint(|p| lerp3([0.1, 0.18, 0.15], [0.2, 0.3, 0.22], vnoise(p, 6)));
    b.cloth(10, 8, |u, v| v3((u - 0.5) * 56.0, 78.0 - v * 70.0, -216.0 - 4.0 * (v * 3.0).sin() * 0.5 - 2.0 * (u * 9.0).sin()));
    b.finish()
}

/// Ossan's bowed head: a heavy cowl, a shadowed face, a hooked nose, a beard of vines.
pub fn ossan_head() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| moss_stone(p, 101, 118.0));
    // The cowl: a lathe slumped forward over the bowed head.
    b.at(t(0.0, 100.0, -194.0) * rot(Vec3::X, 0.2), |b| {
        b.lathe(&[(0.0, -15.0), (10.0, -14.0), (15.0, -7.0), (15.5, 1.0), (12.5, 9.0), (7.0, 14.0), (0.0, 15.5)], 20, |a, v| 1.0 + 0.05 * (a * 3.0).sin() * v);
    });
    // The face, in shadow under the cowl.
    b.paint(|p| mul3(moss_stone(p, 103, 100.0), 0.55));
    b.at(t(0.0, 95.0, -180.0), |b| { b.blob(v3(10.0, 11.0, 6.0), 14, 10, Some((0.05, 8))); });
    b.at(t(0.0, 98.0, -176.5), |b| { b.rounded_box(v3(20.0, 3.5, 5.0), 0.4, 8); });
    b.at(t(0.0, 93.0, -175.5) * rot(Vec3::X, 0.35), |b| { b.blob(v3(2.4, 5.5, 3.0), 8, 6, None); });
    // Hanging vines like a beard.
    b.paint(|p| lerp3([0.1, 0.18, 0.15], [0.2, 0.3, 0.2], vnoise(p, 2)));
    let mut r = Lcg::new(5);
    for _ in 0..20 {
        let a = r.range(PI * 0.15, PI * 0.85);
        let (x, z) = (-a.cos() * 11.0, -190.0 + 6.0 - a.sin() * 11.0);
        let l = r.range(8.0, 20.0);
        b.tube(&[v3(x, 88.0, z), v3(x * 1.05, 88.0 - l * 0.5, z - 1.5), v3(x * 1.1, 88.0 - l, z - 0.6)], |u| 0.55 * (1.0 - u * 0.8), 5);
    }
    b.finish()
}

/// One arm laid along the field, from the shoulder (z = -174) to the wrist
/// (z = -118), centred on x = 0 (place at the arm's x).
pub fn ossan_arm() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| moss_stone(p, 111, 12.0));
    b.sweep(&[v3(0.0, 5.0, -176.0), v3(0.0, 5.0, -150.0), v3(0.0, 4.2, -118.0)], &ring(12), |u| Vec2::new(5.6 - 1.2 * u, 3.0 - 0.3 * u), 18);
    b.paint(|p| steel([0.3, 0.33, 0.44], p, 113, 0.1));
    for z in [-168.0f32, -150.0, -128.0] {
        b.at(t(0.0, 4.9, z), |b| { b.rounded_box(v3(6.4, 11.0, 3.0), 0.4, 8); });
    }
    b.finish()
}

/// The open palm and fingers, world-placed around z = -100.
pub fn ossan_hand() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| moss_stone(p, 121, 6.0));
    b.at(t(0.0, 1.4, -109.0), |b| { b.rounded_box(v3(15.0, 2.8, 20.0), 0.35, 10); });
    for k in 0..5 {
        let a = (k as f32 - 2.0) * 0.24;
        let (x, z) = (a * 20.0, -98.0);
        let dir = Vec3::new(-a.sin(), 0.0, -a.cos());
        let side = Vec3::new(a.cos(), 0.0, -a.sin());
        let base = v3(x, 1.2, z + 7.0);
        let p0 = base;
        let p1 = base + dir * 6.5 + Vec3::Y * 0.2;
        let p2 = base + dir * 12.5 - Vec3::Y * 0.1 + side * 0.4 * a.signum();
        b.tube(&[p0, p1, p2], |u| 1.35 - 0.5 * u, 8);
        b.at(Mat4::from_translation(p2), |b| { b.blob(v3(0.9, 0.8, 1.0), 6, 5, None); });
    }
    // Thumb.
    b.tube(&[v3(-6.5, 1.2, -104.0), v3(-9.5, 1.4, -100.0), v3(-11.5, 1.2, -96.0)], |u| 1.6 - 0.5 * u, 8);
    b.finish()
}

/// The shoulder landing where the road ends: 16 x 6 x 22, top at y = 6 (SHOULDER_Y).
pub fn ossan_shoulder() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| moss_stone(p, 131, 6.0));
    b.at(t(0.0, 3.0, 0.0), |b| { b.rounded_box(v3(16.6, 6.2, 22.4), 0.14, 10); });
    b.color([0.5, 0.55, 0.68]);
    b.finish()
}

/// The Crown: a band and nine inward-curving iron tines, origin at the band's centre.
pub fn crown() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| steel([0.34, 0.36, 0.48], p, 141, 0.4));
    b.lathe(&[(11.6, -1.6), (12.4, -1.3), (12.4, 1.3), (11.6, 1.6), (10.8, 1.3), (10.8, -1.3)], 28, |_, _| 1.0);
    for i in 0..9 {
        let a = i as f32 / 9.0 * TAU;
        let (c, s) = (a.cos(), a.sin());
        let h = 11.0 + (i % 3) as f32 * 2.0;
        b.tube(&[v3(c * 11.6, 1.0, s * 11.6), v3(c * 12.4, h * 0.45, s * 12.4), v3(c * 10.4, h, s * 10.4)], |u| 1.7 * (1.0 - u * 0.97), 6);
    }
    // Studs of ember on the band.
    b.color([0.9, 0.6, 0.3]);
    for i in 0..18 {
        let a = i as f32 / 18.0 * TAU + 0.1;
        b.at(t(a.cos() * 12.4, 0.0, a.sin() * 12.4), |b| { b.blob(v3(0.5, 0.5, 0.5), 6, 4, None); });
    }
    b.finish()
}

/// A fallen banner on a leaning pole, ~7 tall: tattered crimson cloth.
pub fn banner() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.2, 0.14, 0.11], [0.1, 0.07, 0.07], vnoise(v3(p.x * 4.0, p.y * 0.5, p.z * 4.0), 3)));
    b.tube(&[v3(0.0, 0.0, 0.0), v3(0.02, 3.5, 0.0), v3(0.0, 7.0, 0.0)], |_| 0.14, 6);
    b.color([0.25, 0.22, 0.2]);
    b.at(t(0.0, 7.05, 0.0), |b| { b.blob(v3(0.26, 0.3, 0.26), 8, 6, None); });
    b.paint(|p| {
        let tear = vnoise(p * 2.0, 4);
        lerp3([0.42, 0.1, 0.14], [0.2, 0.06, 0.1], (tear * 1.4 + (6.5 - p.y) * 0.05).clamp(0.0, 1.0))
    });
    b.cloth(8, 8, |u, v| {
        let w = 1.9 * (1.0 - 0.18 * v);
        let ragged = 0.35 * v * ((u * 7.0).sin().abs() - 0.5);
        v3(0.1 + u * w, 6.7 - v * (1.6 + ragged), 0.35 * (u * 5.0 + v * 2.0).sin() * u)
    });
    b.finish()
}

/// The standing gate: two tall carved piers and a pointed lintel.
pub fn gate_arch() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| moss_stone(p, 151, 16.0));
    for sx in [-1.0f32, 1.0] {
        // Plinth, shaft, capital.
        b.at(t(sx * 5.0, 0.0, 0.0), |b| {
            b.at(t(0.0, 0.8, 0.0), |b| { b.rounded_box(v3(3.6, 1.6, 3.6), 0.2, 6); });
            b.at(t(0.0, 6.4, 0.0), |b| { b.rounded_box(v3(2.4, 9.6, 2.4), 0.2, 8); });
            b.at(t(0.0, 11.4, 0.0), |b| { b.rounded_box(v3(3.2, 1.2, 3.2), 0.25, 6); });
        });
    }
    // Pointed lintel stones forming an arch.
    b.paint(|p| moss_stone(p, 153, 16.0));
    b.sweep(&[v3(-5.0, 12.0, 0.0), v3(-3.0, 13.6, 0.0), v3(0.0, 14.6, 0.0), v3(3.0, 13.6, 0.0), v3(5.0, 12.0, 0.0)], &[Vec2::new(1.0, 1.0), Vec2::new(1.0, -1.0), Vec2::new(-1.0, -1.0), Vec2::new(-1.0, 1.0)], |_| Vec2::new(1.0, 1.4), 16);
    // Keystone.
    b.color([0.5, 0.58, 0.72]);
    b.at(t(0.0, 14.1, -1.5), |b| { b.rounded_box(v3(1.6, 2.0, 0.5), 0.25, 5); });
    b.finish()
}

/// A stone stair block: used by the stair flights (unit-sized, scale to fit).
pub fn stair_block() -> MeshData {
    let mut b = Builder::new();
    b.flat(true);
    b.paint(|p| lerp3([0.2, 0.19, 0.2], [0.34, 0.31, 0.3], vnoise(p * 3.0, 2)));
    b.at(t(0.0, 0.5, 0.0), |b| { b.rounded_box(v3(1.0, 1.0, 1.0), 0.14, 5); });
    b.finish()
}

/// A bolted iron rail beam, unit length along X (scale X to fit), 0.9 tall, 0.6 thick, base at y = 0.
pub fn girder() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| steel([0.2, 0.22, 0.3], p, 5, 0.6));
    b.at(t(0.5, 0.45, 0.0), |b| { b.rounded_box(v3(1.0, 0.9, 0.6), 0.14, 4); });
    b.finish()
}

// ------------------------------------------------------------------ vaults

/// A small sealed stone house, 9 x 9 and 5 tall, open on +Z through a 3-wide doorway. Origin: floor centre.
pub fn vault_house() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| moss_stone(p, 211, 7.0));
    b.at(t(0.0, 2.6, -4.5), |b| { b.rounded_box(v3(9.4, 5.2, 1.0), 0.2, 3); });
    for sx in [-1.0f32, 1.0] {
        b.at(t(sx * 4.5, 2.6, 0.0), |b| { b.rounded_box(v3(1.0, 5.2, 9.4), 0.2, 3); });
        b.at(t(sx * 3.1, 2.6, 4.5), |b| { b.rounded_box(v3(3.2, 5.2, 1.0), 0.2, 3); });
    }
    b.at(t(0.0, 5.0, 4.5), |b| { b.rounded_box(v3(3.4, 1.3, 1.1), 0.2, 3); });
    // Roof: a deep slab and a smaller one stacked on it.
    b.at(t(0.0, 5.65, 0.0), |b| { b.rounded_box(v3(10.8, 0.7, 10.8), 0.25, 3); });
    b.at(t(0.0, 6.3, 0.0), |b| { b.rounded_box(v3(7.0, 0.6, 7.0), 0.25, 3); });
    b.at(t(0.0, 6.8, 0.0), |b| { b.rounded_box(v3(3.6, 0.5, 3.6), 0.2, 3); });
    // Doorway columns.
    b.paint(|p| moss_stone(p, 215, 5.0));
    for sx in [-1.0f32, 1.0] {
        b.at(t(sx * 1.85, 0.0, 5.2), |b| { b.lathe(&[(0.0, 0.0), (0.42, 0.0), (0.34, 0.5), (0.3, 4.2), (0.4, 4.7), (0.0, 4.8)], 10, |_, _| 1.0); });
    }
    // A pale rune band above the door and a floor slab inside.
    b.color([0.45, 0.62, 0.95]);
    b.at(t(0.0, 5.0, 5.08), |b| { b.rounded_box(v3(2.6, 0.12, 0.06), 0.3, 3); });
    for k in 0..5 {
        b.at(t(-1.0 + k as f32 * 0.5, 4.6, 5.08), |b| { b.rounded_box(v3(0.1, 0.35, 0.06), 0.3, 3); });
    }
    b.color([0.1, 0.11, 0.16]);
    b.at(t(0.0, 0.1, 0.0), |b| { b.rounded_box(v3(8.4, 0.2, 8.4), 0.1, 3); });
    b.finish()
}

/// The sealing slab: 3.2 wide, 5 tall, 0.9 thick, bottom at y = 0, carved with two open hands.
pub fn seal_door() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.2, 0.22, 0.3], [0.32, 0.35, 0.47], vnoise(p * 3.0, 41)));
    b.at(t(0.0, 2.5, 0.0), |b| { b.rounded_box(v3(3.2, 5.0, 0.9), 0.18, 3); });
    b.color([0.45, 0.62, 0.95]);
    for sx in [-0.8f32, 0.8] {
        b.at(t(sx, 2.7, 0.0) * rot(Vec3::X, PI / 2.0), |b| {
            b.lathe(&[(0.52, 0.44), (0.62, 0.44), (0.62, 0.5), (0.52, 0.5)], 14, |_, _| 1.0);
            b.lathe(&[(0.0, 0.44), (0.18, 0.44), (0.18, 0.5), (0.0, 0.5)], 10, |_, _| 1.0);
        });
    }
    b.at(t(0.0, 4.2, 0.0), |b| { b.rounded_box(v3(1.8, 0.1, 1.0), 0.3, 3); });
    b.finish()
}

/// A round stone pressure plate, radius 1.7, top at y = 0.3, with a pale ring inlaid.
pub fn rune_plate() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.2, 0.22, 0.3], [0.3, 0.33, 0.45], vnoise(p * 4.0, 51)));
    b.lathe(&[(0.0, 0.0), (1.75, 0.0), (1.75, 0.2), (1.55, 0.28), (0.0, 0.3)], 18, |_, _| 1.0);
    b.color([0.55, 0.75, 1.0]);
    b.lathe(&[(1.0, 0.295), (1.2, 0.295), (1.2, 0.33), (1.0, 0.33)], 18, |_, _| 1.0);
    b.lathe(&[(0.0, 0.305), (0.32, 0.305), (0.32, 0.34), (0.0, 0.34)], 10, |_, _| 1.0);
    b.finish()
}
