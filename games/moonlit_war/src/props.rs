//! Small, lived-in things: the leftovers of people who were here. Beds,
//! pots, tables, boats, offerings. Built with the same kit as the rest.
//!
//! References: expedition camp clutter, tavern still-lifes, and the tiny
//! human objects dropped around the colossi in Shadow of the Colossus.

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

fn wood(p: Vec3, seed: u32) -> [f32; 3] {
    lerp3([0.27, 0.19, 0.14], [0.15, 0.1, 0.08], vnoise(v3(p.x * 3.0, p.y * 8.0, p.z * 3.0), seed))
}

pub fn barrel() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| wood(p, 3));
    b.lathe(&[(0.0, 0.0), (0.36, 0.0), (0.45, 0.3), (0.48, 0.5), (0.45, 0.72), (0.37, 1.0), (0.0, 1.0)], 14, |a, _| 1.0 + 0.01 * (a * 14.0).sin());
    b.color([0.14, 0.14, 0.18]);
    for (y, r) in [(0.17f32, 0.42f32), (0.42, 0.485), (0.6, 0.485), (0.84, 0.42)] {
        b.at(t(0.0, y, 0.0), |b| { b.lathe(&[(r - 0.01, -0.03), (r + 0.02, -0.02), (r + 0.02, 0.02), (r - 0.01, 0.03)], 14, |_, _| 1.0); });
    }
    b.finish()
}

pub fn crate_box() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| wood(p, 5));
    b.at(t(0.0, 0.4, 0.0), |b| { b.rounded_box(v3(0.82, 0.8, 0.82), 0.16, 5); });
    b.color([0.1, 0.07, 0.06]);
    for (x, z) in [(-0.39f32, -0.39f32), (0.39, -0.39), (-0.39, 0.39), (0.39, 0.39)] {
        b.at(t(x, 0.4, z), |b| { b.rounded_box(v3(0.09, 0.84, 0.09), 0.2, 3); });
    }
    b.finish()
}

pub fn sack() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.36, 0.3, 0.22], [0.22, 0.18, 0.14], vnoise(p * 5.0, 4)));
    b.at(t(0.0, 0.32, 0.0), |b| { b.blob(v3(0.4, 0.34, 0.36), 10, 8, Some((0.12, 6))); });
    b.at(t(0.0, 0.66, 0.0), |b| { b.lathe(&[(0.0, 0.0), (0.1, 0.0), (0.13, 0.12), (0.2, 0.2), (0.12, 0.22), (0.0, 0.2)], 8, |_, _| 1.0); });
    b.color([0.15, 0.1, 0.08]);
    b.at(t(0.0, 0.67, 0.0), |b| { b.lathe(&[(0.1, -0.02), (0.13, -0.01), (0.13, 0.02), (0.1, 0.03)], 8, |_, _| 1.0); });
    b.finish()
}

/// A rolled bedroll with a blanket thrown back, lying along X.
pub fn bedroll() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.2, 0.14, 0.12], [0.34, 0.26, 0.2], vnoise(p * 4.0, 7)));
    b.cloth(8, 6, |u, v| v3(-1.0 + u * 2.0, 0.03 + 0.07 * (u * 9.0).sin() * v + 0.0, -0.45 + v * 0.9 - 0.05 * u * u));
    b.paint(|p| lerp3([0.3, 0.12, 0.13], [0.18, 0.08, 0.1], vnoise(p * 3.0, 2)));
    b.cloth(8, 6, |u, v| v3(-0.9 + u * 1.5, 0.12 + 0.08 * (v * 5.0).sin() * u, -0.4 + v * 0.8));
    b.paint(|p| lerp3([0.38, 0.33, 0.27], [0.26, 0.22, 0.18], vnoise(p * 6.0, 9)));
    b.at(t(-0.78, 0.17, 0.0), |b| { b.blob(v3(0.28, 0.14, 0.32), 8, 6, Some((0.08, 3))); });
    b.paint(|p| lerp3([0.24, 0.17, 0.13], [0.14, 0.1, 0.09], vnoise(p * 6.0, 1)));
    b.at(t(0.85, 0.18, 0.0) * rot(Vec3::Z, PI / 2.0), |b| { b.lathe(&[(0.0, -0.4), (0.17, -0.4), (0.19, 0.0), (0.17, 0.4), (0.0, 0.4)], 10, |_, _| 1.0); });
    b.finish()
}

/// A tripod with a hanging iron pot over a bed of ash.
pub fn cook_pot() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| wood(p, 8));
    for i in 0..3 {
        let a = i as f32 / 3.0 * TAU;
        b.tube(&[v3(a.cos() * 0.8, 0.0, a.sin() * 0.8), v3(a.cos() * 0.3, 1.0, a.sin() * 0.3), v3(a.cos() * 0.05, 1.7, a.sin() * 0.05)], |_| 0.045, 5);
    }
    b.color([0.1, 0.1, 0.13]);
    b.tube(&[v3(0.0, 1.65, 0.0), v3(0.0, 1.0, 0.0)], |_| 0.012, 4);
    b.at(t(0.0, 0.62, 0.0), |b| { b.lathe(&[(0.0, 0.0), (0.2, 0.0), (0.3, 0.12), (0.32, 0.3), (0.28, 0.4), (0.0, 0.4)], 12, |_, _| 1.0); });
    b.color([0.05, 0.04, 0.04]);
    b.at(t(0.0, 0.06, 0.0), |b| { b.blob(v3(0.55, 0.08, 0.55), 10, 4, Some((0.2, 3))); });
    b.color([0.7, 0.28, 0.1]);
    b.at(t(0.1, 0.1, 0.05), |b| { b.blob(v3(0.1, 0.05, 0.1), 6, 4, None); });
    b.finish()
}

/// A hand cart tipped on one broken wheel, ~3.2 long.
pub fn cart() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| wood(p, 11));
    b.at(t(0.0, 0.8, 0.0) * rot(Vec3::Z, 0.12), |b| {
        b.at(t(0.0, 0.0, 0.0), |b| { b.rounded_box(v3(2.2, 0.14, 1.4), 0.2, 4); });
        for sz in [-1.0f32, 1.0] {
            b.at(t(0.0, 0.32, sz * 0.7), |b| { b.rounded_box(v3(2.2, 0.55, 0.1), 0.2, 4); });
        }
        b.at(t(-1.1, 0.32, 0.0), |b| { b.rounded_box(v3(0.1, 0.55, 1.4), 0.2, 4); });
    });
    // Shafts.
    b.tube(&[v3(1.0, 0.85, -0.5), v3(2.2, 0.55, -0.55), v3(3.1, 0.2, -0.6)], |_| 0.06, 6);
    b.tube(&[v3(1.0, 0.85, 0.5), v3(2.2, 0.5, 0.55), v3(3.0, 0.1, 0.8)], |_| 0.06, 6);
    // Wheels: ring + spokes, one broken.
    for (sz, broken) in [(-0.85f32, false), (0.85, true)] {
        b.at(t(-0.1, 0.62, sz), |b| {
            let n = if broken { 5 } else { 8 };
            for i in 0..n {
                let a = i as f32 / 8.0 * TAU;
                b.tube(&[v3(0.0, 0.0, 0.0), v3(a.cos() * 0.6, a.sin() * 0.6, 0.0)], |_| 0.035, 5);
            }
            let segs = if broken { 24 } else { 36 };
            let pts: Vec<Vec3> = (0..=segs).map(|i| { let a = i as f32 / 36.0 * TAU + 0.3; v3(a.cos() * 0.62, a.sin() * 0.62, 0.0) }).collect();
            b.tube(&pts, |_| 0.05, 5);
            b.color([0.12, 0.1, 0.1]);
            b.at(Mat4::IDENTITY, |b| { b.blob(v3(0.1, 0.1, 0.09), 6, 4, None); });
        });
    }
    // Spilled sacks.
    b.paint(|p| lerp3([0.34, 0.28, 0.2], [0.2, 0.16, 0.12], vnoise(p * 5.0, 4)));
    b.at(t(0.2, 1.05, 0.1), |b| { b.blob(v3(0.4, 0.28, 0.35), 8, 6, Some((0.1, 2))); });
    b.finish()
}

/// A little table, ~1.6 x 1, with plates, cups and a candle stub.
pub fn table() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| wood(p, 13));
    b.at(t(0.0, 0.78, 0.0), |b| { b.rounded_box(v3(1.8, 0.1, 1.0), 0.2, 4); });
    for (x, z) in [(-0.78f32, -0.4f32), (0.78, -0.4), (-0.78, 0.4), (0.78, 0.4)] {
        b.tube(&[v3(x, 0.0, z), v3(x, 0.4, z), v3(x, 0.75, z)], |_| 0.045, 6);
    }
    // Plates, cups, a loaf, a jug, a candle stub.
    b.color([0.5, 0.48, 0.44]);
    for (x, z) in [(-0.55f32, -0.2f32), (-0.1, 0.25), (0.45, -0.2)] {
        b.at(t(x, 0.84, z), |b| { b.lathe(&[(0.0, 0.0), (0.12, 0.0), (0.2, 0.03), (0.0, 0.015)], 10, |_, _| 1.0); });
    }
    b.color([0.3, 0.28, 0.26]);
    for (x, z) in [(-0.3f32, 0.3f32), (0.7, 0.2)] {
        b.at(t(x, 0.83, z), |b| { b.lathe(&[(0.0, 0.0), (0.06, 0.0), (0.07, 0.1), (0.0, 0.1)], 8, |_, _| 1.0); });
    }
    b.color([0.45, 0.3, 0.16]);
    b.at(t(0.2, 0.9, -0.1), |b| { b.blob(v3(0.16, 0.07, 0.1), 8, 5, None); });
    b.color([0.7, 0.66, 0.55]);
    b.at(t(0.0, 0.83, -0.05), |b| { b.lathe(&[(0.0, 0.0), (0.03, 0.0), (0.03, 0.14), (0.0, 0.14)], 6, |_, _| 1.0); });
    b.finish()
}

pub fn chair() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| wood(p, 17));
    b.at(t(0.0, 0.45, 0.0), |b| { b.rounded_box(v3(0.5, 0.07, 0.48), 0.2, 4); });
    for (x, z) in [(-0.21f32, -0.2f32), (0.21, -0.2), (-0.21, 0.2), (0.21, 0.2)] {
        b.tube(&[v3(x, 0.0, z), v3(x, 0.45, z)], |_| 0.03, 5);
    }
    for x in [-0.21f32, 0.21] {
        b.tube(&[v3(x, 0.45, 0.2), v3(x, 0.85, 0.22), v3(x, 1.05, 0.24)], |_| 0.03, 5);
    }
    b.at(t(0.0, 0.82, 0.22), |b| { b.rounded_box(v3(0.5, 0.2, 0.05), 0.2, 3); });
    b.finish()
}

/// A shallow rowboat, ~3.4 long, bow toward +X.
pub fn rowboat() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3(lerp3([0.2, 0.15, 0.13], [0.1, 0.1, 0.12], vnoise(v3(p.x * 2.0, p.y * 5.0, p.z * 2.0), 9)), [0.3, 0.2, 0.14], (p.y / 0.5).clamp(0.0, 1.0) * 0.4));
    let hull: Vec<Vec2> = [(0.55, 1.0), (0.2, 0.92), (0.0, 0.5), (0.05, 0.0), (0.0, -0.5), (0.2, -0.92), (0.55, -1.0), (0.45, -0.8), (0.12, -0.74), (0.12, 0.74), (0.45, 0.8)].iter().map(|&(x, y)| Vec2::new(x, y)).collect();
    b.sweep(&[v3(-1.7, 0.15, 0.0), v3(0.0, 0.05, 0.0), v3(1.8, 0.25, 0.0)], &hull, |u| { let k = 1.0 - (2.0 * u - 1.0).powi(4); Vec2::new(0.9, 0.62 * k.max(0.08)) }, 14);
    b.paint(|p| wood(p, 19));
    for x in [-0.7f32, 0.5] {
        b.at(t(x, 0.52, 0.0), |b| { b.rounded_box(v3(0.2, 0.06, 1.12), 0.2, 3); });
    }
    b.tube(&[v3(-0.3, 0.55, 0.15), v3(-0.6, 0.9, 0.9), v3(-0.7, 1.2, 1.7)], |_| 0.035, 5);
    b.tube(&[v3(-0.3, 0.55, -0.15), v3(-0.5, 0.9, -0.9), v3(-0.6, 1.1, -1.6)], |_| 0.035, 5);
    b.finish()
}

/// A bowl of offerings with melted candles around it.
pub fn offering() -> MeshData {
    let mut b = Builder::new();
    b.color([0.28, 0.2, 0.16]);
    b.lathe(&[(0.0, 0.0), (0.12, 0.0), (0.3, 0.1), (0.34, 0.16), (0.3, 0.14), (0.0, 0.07)], 12, |_, _| 1.0);
    b.color([0.5, 0.44, 0.3]);
    for i in 0..5 {
        let a = i as f32 * 1.3;
        b.at(t(a.cos() * 0.12, 0.1, a.sin() * 0.12), |b| { b.blob(v3(0.05, 0.04, 0.05), 5, 4, None); });
    }
    b.color([0.72, 0.68, 0.58]);
    for i in 0..4 {
        let a = i as f32 / 4.0 * TAU + 0.4;
        let h = 0.1 + (i % 3) as f32 * 0.07;
        b.at(t(a.cos() * 0.5, 0.0, a.sin() * 0.5), |b| { b.lathe(&[(0.0, 0.0), (0.04, 0.0), (0.035, h), (0.0, h)], 6, |_, _| 1.0); });
    }
    b.finish()
}

/// A child's rag doll sitting up, ~0.5 tall.
pub fn doll() -> MeshData {
    let mut b = Builder::new();
    b.color([0.5, 0.2, 0.2]);
    b.at(t(0.0, 0.0, 0.0), |b| { b.lathe(&[(0.0, 0.0), (0.12, 0.0), (0.1, 0.18), (0.06, 0.3), (0.0, 0.3)], 8, |_, _| 1.0); });
    b.color([0.62, 0.55, 0.48]);
    b.at(t(0.0, 0.4, 0.0), |b| { b.blob(v3(0.09, 0.1, 0.09), 8, 6, None); });
    b.color([0.12, 0.08, 0.06]);
    b.at(t(0.0, 0.44, 0.02), |b| { b.blob(v3(0.095, 0.07, 0.09), 8, 5, None); });
    b.color([0.45, 0.18, 0.18]);
    for sx in [-1.0f32, 1.0] {
        b.tube(&[v3(sx * 0.08, 0.26, 0.0), v3(sx * 0.17, 0.2, -0.04), v3(sx * 0.2, 0.12, -0.08)], |_| 0.035, 5);
    }
    b.finish()
}

/// A pair of boots standing side by side, left behind.
pub fn boots() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.2, 0.14, 0.1], [0.1, 0.08, 0.07], vnoise(p * 6.0, 5)));
    for (i, sx) in [-1.0f32, 1.0].iter().enumerate() {
        b.at(t(sx * 0.13, 0.0, 0.0) * rot(Vec3::Y, if i == 0 { 0.1 } else { -0.2 }), |b| {
            b.at(t(0.0, 0.07, -0.08), |b| { b.blob(v3(0.075, 0.07, 0.19), 8, 6, None); });
            b.tube(&[v3(0.0, 0.1, 0.05), v3(0.0, 0.25, 0.07), v3(0.0, 0.42, 0.06)], |u| 0.075 + 0.015 * u, 8);
        });
    }
    b.finish()
}

/// A clothesline between two posts, 5 long, with a few drying cloths.
pub fn cloth_line() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| wood(p, 23));
    for x in [-2.5f32, 2.5] {
        b.tube(&[v3(x, 0.0, 0.0), v3(x * 1.01, 1.2, 0.0), v3(x, 2.2, 0.0)], |_| 0.05, 6);
    }
    b.color([0.45, 0.4, 0.33]);
    b.tube(&[v3(-2.5, 2.1, 0.0), v3(-1.2, 1.97, 0.0), v3(0.0, 1.93, 0.0), v3(1.3, 1.97, 0.0), v3(2.5, 2.1, 0.0)], |_| 0.012, 4);
    for (i, (x, w, h)) in [(-1.6f32, 0.7f32, 0.9f32), (-0.4, 0.5, 0.6), (0.9, 0.8, 1.1)].iter().enumerate() {
        let (x, w, h) = (*x, *w, *h);
        b.paint(move |p| lerp3([0.5, 0.46, 0.4], [0.28, 0.3, 0.38], ((p.x * 3.0 + i as f32).sin() * 0.5 + 0.5)));
        b.cloth(5, 5, move |u, v| v3(x + (u - 0.5) * w, 1.95 - v * h * (1.0 - 0.1 * (u * 7.0).sin().abs() * v), 0.06 * (u * 4.0 + v * 2.0).sin()));
    }
    b.finish()
}

/// A chalk-tally wall slab: a standing stone with scratched day marks.
pub fn tally_stone() -> MeshData {
    let mut b = Builder::new();
    b.flat(true);
    b.paint(|p| lerp3([0.3, 0.31, 0.38], [0.2, 0.2, 0.26], vnoise(p * 3.0, 3)));
    b.at(t(0.0, 0.9, 0.0), |b| { b.rounded_box(v3(1.1, 1.8, 0.3), 0.2, 5); });
    b.color([0.85, 0.85, 0.8]);
    for g in 0..4 {
        for i in 0..4 {
            b.at(t(-0.38 + g as f32 * 0.25 + i as f32 * 0.04, 1.2 - 0.0, -0.155), |b| { b.rounded_box(v3(0.012, 0.22, 0.01), 0.3, 3); });
        }
        b.at(t(-0.34 + g as f32 * 0.25, 1.2, -0.157) * rot(Vec3::Z, 1.1), |b| { b.rounded_box(v3(0.012, 0.3, 0.01), 0.3, 3); });
    }
    b.finish()
}

/// A child's wooden sword stuck upright in the earth.
pub fn toy_sword() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.45, 0.33, 0.2], [0.3, 0.2, 0.13], vnoise(p * 8.0, 3)));
    b.at(t(0.0, 0.5, 0.0), |b| { b.rounded_box(v3(0.07, 1.0, 0.025), 0.3, 3); });
    b.at(t(0.0, 0.0, 0.0), |b| { b.rounded_box(v3(0.2, 0.04, 0.04), 0.3, 3); });
    b.color([0.5, 0.15, 0.17]);
    b.at(t(0.0, -0.08, 0.0), |b| { b.rounded_box(v3(0.04, 0.2, 0.04), 0.3, 3); });
    b.finish()
}
