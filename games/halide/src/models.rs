//! Every sculpted model in the game, built procedurally with the engine's modelling
//! kit and baked with vertex colours. Origin is at the feet; creatures face +Z.

use dust_engine::glam::{Mat4, Quat, Vec2, Vec3};
use dust_engine::mesh::modeling::{lerp3, mul3, vnoise, Builder};
use dust_engine::mesh::MeshData;

macro_rules! models {
    ($($name:ident),* $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
        #[repr(u8)]
        pub enum Model { $($name),* }
        impl Model {
            pub const ALL: &'static [Model] = &[$(Model::$name),*];
            pub fn index(self) -> usize { self as usize }
        }
    };
}

models! {
    // Forest
    Spruce, Birch, Snag, Alder, Apple, Burnt, Pine, Oak,
    Fern, Reed, Rock, Boulder, Log, Stump, Mushrooms, WallSeg, Pad, Grass,
    // Places
    LampPost, LampGlass, Cairn, Hut, HutGlow, Shed, ShedGlow, RadioSet, Mast, Kiln, Well, Trap, Bench,
    // Things you can pick up
    Recorder, Canister, BulbBox, Note,
    // Creatures
    Hare, HareRun, MossbackBody, MossbackHead, HeronBow, HeronUp, HeronFly, Frog, Stilts, Fawn, Owl, OwlFly,
    Lynx, Wolf, Whale, Stag, StagGlow, ElderCrown,
    // People
    Watcher, Orrin, Dov, Jonah,
}

type C = [f32; 3];

fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn put(b: &mut Builder, p: Vec3, f: impl FnOnce(&mut Builder)) {
    b.at(Mat4::from_translation(p), f);
}

fn put_rot(b: &mut Builder, p: Vec3, q: Quat, f: impl FnOnce(&mut Builder)) {
    b.at(Mat4::from_rotation_translation(q, p), f);
}

fn blob(b: &mut Builder, p: Vec3, r: Vec3, col: C, noise: f32, seed: u32) {
    b.color(col);
    put(b, p, |b| {
        b.blob(r, 10, 7, if noise > 0.0 { Some((noise, seed)) } else { None });
    });
}

fn limb(b: &mut Builder, a: Vec3, c: Vec3, r0: f32, r1: f32, col: C) {
    let mid = (a + c) * 0.5;
    b.color(col);
    b.tube(&[a, mid, c], move |t| r0 + (r1 - r0) * t, 6);
}

/// A branching dead twig system: used by snags, burnt trees and antlers.
fn branches(b: &mut Builder, from: Vec3, dir: Vec3, len: f32, r: f32, depth: u32, seed: u32, col: C) {
    let tip = from + dir * len;
    let bend = Vec3::new(vnoise(from * 3.1, seed) - 0.5, 0.15, vnoise(from * 2.3 + Vec3::splat(9.0), seed + 7) - 0.5) * len * 0.35;
    b.color(col);
    b.tube(&[from, (from + tip) * 0.5 + bend, tip + bend * 0.6], move |t| r * (1.0 - 0.8 * t), 5);
    if depth == 0 {
        return;
    }
    let tip = tip + bend * 0.6;
    for k in 0..2u32 {
        let a = (k as f32 * 2.0 - 1.0) * 0.7 + (vnoise(tip, seed + k) - 0.5) * 0.8;
        let q = Quat::from_axis_angle(Vec3::Y, a * 1.8) * Quat::from_axis_angle(Vec3::X, a * 0.6);
        let d = (q * dir + Vec3::Y * 0.25).normalize();
        branches(b, tip, d, len * 0.62, r * 0.55, depth - 1, seed + 3 + k, col);
    }
}

fn trunk(b: &mut Builder, h: f32, r0: f32, r1: f32, lean: f32, col: C) {
    b.color(col);
    b.tube(&[v3(0.0, -0.2, 0.0), v3(lean * 0.4, h * 0.5, 0.0), v3(lean, h, lean * 0.3)], move |t| r0 + (r1 - r0) * t, 7);
}

fn build(m: Model) -> MeshData {
    let mut b = Builder::new();
    match m {
        Model::Spruce => {
            trunk(&mut b, 9.0, 0.24, 0.06, 0.0, [0.22, 0.17, 0.13]);
            for k in 0..6 {
                let t = k as f32 / 6.0;
                let y0 = 1.8 + t * 5.8;
                let r = 2.3 * (1.0 - t * 0.85);
                let shade = 0.8 + 0.4 * t;
                b.color(mul3([0.12, 0.22, 0.17], shade));
                put(&mut b, v3(0.0, y0, 0.0), |b| {
                    b.lathe(&[(0.0, 2.1), (r, 0.0)], 9, move |a, _| 1.0 + 0.16 * (a * 5.0 + k as f32).sin());
                });
            }
        }
        Model::Birch => {
            b.paint(|p| if vnoise(Vec3::new(p.x * 8.0, p.y * 4.0, p.z * 8.0), 4) > 0.72 { [0.12, 0.12, 0.12] } else { [0.78, 0.78, 0.72] });
            b.tube(&[v3(0.0, -0.2, 0.0), v3(0.15, 3.0, 0.05), v3(-0.1, 6.5, 0.1)], |t| 0.2 - 0.12 * t, 7);
            for (i, (x, y, z, r)) in [(0.0, 6.6, 0.1, 1.5), (0.8, 5.4, 0.2, 1.1), (-0.8, 5.0, -0.2, 1.0), (0.1, 7.6, 0.0, 1.0)].into_iter().enumerate() {
                blob(&mut b, v3(x, y, z), v3(r, r * 0.8, r), [0.52, 0.60, 0.40], 0.2, 10 + i as u32);
            }
        }
        Model::Snag => {
            trunk(&mut b, 6.0, 0.32, 0.1, 0.2, [0.19, 0.16, 0.14]);
            for k in 0..4 {
                let a = k as f32 * 1.9;
                let d = v3(a.cos(), 0.9, a.sin()).normalize();
                branches(&mut b, v3(0.1, 2.6 + k as f32 * 0.9, 0.05), d, 1.6 - k as f32 * 0.15, 0.09, 2, 20 + k, [0.2, 0.17, 0.15]);
            }
        }
        Model::Alder => {
            trunk(&mut b, 5.0, 0.2, 0.1, 0.1, [0.2, 0.17, 0.13]);
            for (i, (x, y, z, r)) in [(0.0, 5.0, 0.0, 1.7), (1.0, 4.0, 0.3, 1.2), (-1.0, 3.9, -0.3, 1.2), (0.2, 6.0, 0.2, 1.1)].into_iter().enumerate() {
                blob(&mut b, v3(x, y, z), v3(r, r * 0.7, r), [0.2, 0.3, 0.2], 0.25, 30 + i as u32);
            }
        }
        Model::Apple => {
            b.color([0.24, 0.19, 0.15]);
            b.tube(&[v3(0.0, -0.2, 0.0), v3(0.3, 0.9, -0.1), v3(-0.2, 1.8, 0.2), v3(0.1, 2.5, 0.0)], |t| 0.3 - 0.14 * t, 7);
            for (i, (x, y, z, r)) in [(0.0, 3.1, 0.0, 1.9), (1.5, 2.7, 0.4, 1.3), (-1.5, 2.6, -0.4, 1.4), (0.3, 2.9, 1.5, 1.2), (-0.2, 2.8, -1.5, 1.2)].into_iter().enumerate() {
                blob(&mut b, v3(x, y, z), v3(r, r * 0.55, r), [0.3, 0.38, 0.22], 0.3, 40 + i as u32);
            }
            for i in 0..7 {
                let a = i as f32 * 0.9;
                blob(&mut b, v3(a.cos() * 1.4, 2.25 + (i % 3) as f32 * 0.1, a.sin() * 1.4), Vec3::splat(0.13), [0.78, 0.5, 0.25], 0.0, 0);
            }
        }
        Model::Burnt => {
            trunk(&mut b, 7.0, 0.3, 0.07, -0.2, [0.08, 0.075, 0.075]);
            for k in 0..5 {
                let a = k as f32 * 2.3;
                let d = v3(a.cos(), 0.35, a.sin()).normalize();
                branches(&mut b, v3(-0.05, 2.2 + k as f32 * 0.9, 0.0), d, 0.9, 0.06, 1, 60 + k, [0.09, 0.08, 0.08]);
            }
        }
        Model::Pine => {
            trunk(&mut b, 12.0, 0.3, 0.12, 0.3, [0.34, 0.2, 0.14]);
            for (i, (x, y, z, r)) in [(0.3, 11.5, 0.1, 2.4), (1.6, 10.0, 0.6, 1.8), (-1.4, 9.6, -0.4, 1.8)].into_iter().enumerate() {
                blob(&mut b, v3(x, y, z), v3(r, r * 0.38, r), [0.14, 0.24, 0.18], 0.2, 70 + i as u32);
            }
        }
        Model::Oak => {
            b.color([0.2, 0.17, 0.14]);
            b.paint(|p| lerp3([0.2, 0.17, 0.14], [0.17, 0.24, 0.18], (vnoise(p * 2.0, 3) - 0.4).clamp(0.0, 1.0)));
            b.tube(&[v3(0.0, -0.5, 0.0), v3(0.2, 5.0, 0.0), v3(-0.3, 10.0, 0.2)], |t| 1.1 - 0.55 * t, 10);
            for k in 0..6 {
                let a = k as f32 * 1.05;
                let d = v3(a.cos(), 0.7, a.sin()).normalize();
                branches(&mut b, v3(0.0, 8.0 + (k % 3) as f32, 0.0), d, 5.0, 0.38, 2, 90 + k, [0.19, 0.16, 0.13]);
            }
            for i in 0..7 {
                let a = i as f32 * 0.9;
                blob(&mut b, v3(a.cos() * 4.5, 12.0 + (i % 3) as f32, a.sin() * 4.5), v3(3.4, 1.7, 3.4), [0.2, 0.28, 0.22], 0.3, 100 + i as u32);
            }
            blob(&mut b, v3(0.0, 14.0, 0.0), v3(4.5, 2.0, 4.5), [0.22, 0.3, 0.24], 0.3, 120);
        }
        Model::Fern => {
            for k in 0..7 {
                let a = k as f32 / 7.0 * std::f32::consts::TAU;
                let d = v3(a.cos(), 0.0, a.sin());
                b.color([0.24, 0.36, 0.22]);
                b.tube(&[Vec3::ZERO, d * 0.35 + v3(0.0, 0.5, 0.0), d * 0.8 + v3(0.0, 0.35, 0.0)], |t| 0.045 * (1.0 - t * 0.9), 4);
            }
        }
        Model::Grass => {
            for k in 0..9 {
                let a = k as f32 * 0.7;
                let r = 0.1 + 0.15 * vnoise(v3(k as f32, 0.0, 1.0), 3);
                let d = v3(a.cos(), 0.0, a.sin());
                b.color([0.5, 0.56, 0.38]);
                b.tube(&[d * r, d * (r + 0.1) + v3(0.0, 0.5, 0.0), d * (r + 0.28) + v3(0.0, 0.85, 0.0)], |t| 0.025 * (1.0 - t * 0.9), 3);
            }
        }
        Model::Reed => {
            for k in 0..6 {
                let a = k as f32 * 1.1;
                let lean = v3(a.cos() * 0.12, 0.0, a.sin() * 0.12);
                b.color([0.46, 0.42, 0.26]);
                b.tube(&[lean * 0.5, v3(0.0, 0.9, 0.0) + lean, v3(0.0, 1.8, 0.0) + lean * 2.0], |t| 0.022 * (1.0 - t * 0.6), 4);
            }
        }
        Model::Rock => {
            blob(&mut b, v3(0.0, 0.2, 0.0), v3(0.5, 0.32, 0.4), [0.34, 0.35, 0.34], 0.3, 5);
        }
        Model::Boulder => {
            b.paint(|p| if p.y > 0.7 { [0.2, 0.32, 0.2] } else { [0.32, 0.33, 0.33] });
            put(&mut b, v3(0.0, 0.9, 0.0), |b| {
                b.blob(v3(1.8, 1.3, 2.3), 12, 8, Some((0.3, 8)));
            });
        }
        Model::Log => {
            b.color([0.24, 0.2, 0.16]);
            b.tube(&[v3(-1.6, 0.3, 0.0), v3(0.0, 0.3, 0.05), v3(1.6, 0.34, 0.0)], |t| 0.32 - 0.05 * t, 8);
            blob(&mut b, v3(0.0, 0.58, 0.0), v3(1.2, 0.1, 0.22), [0.2, 0.32, 0.2], 0.2, 2);
        }
        Model::Stump => {
            b.color([0.24, 0.19, 0.15]);
            b.lathe(&[(0.5, 0.0), (0.38, 0.3), (0.34, 0.7), (0.0, 0.72)], 8, |a, _| 1.0 + 0.1 * (a * 3.0).sin());
        }
        Model::Mushrooms => {
            for (i, (x, z, h, r)) in [(0.0, 0.0, 0.3, 0.2), (0.3, 0.1, 0.2, 0.14), (-0.2, 0.25, 0.16, 0.1)].into_iter().enumerate() {
                let _ = i;
                b.color([0.8, 0.78, 0.7]);
                put(&mut b, v3(x, 0.0, z), |b| {
                    b.lathe(&[(0.04, 0.0), (0.035, h * 0.8), (0.0, h * 0.8)], 6, |_, _| 1.0);
                });
                b.color([0.72, 0.66, 0.56]);
                put(&mut b, v3(x, h * 0.75, z), |b| {
                    b.lathe(&[(r, 0.0), (r * 0.8, h * 0.4), (0.0, h * 0.55)], 8, |_, _| 1.0);
                });
            }
        }
        Model::WallSeg => {
            b.paint(|p| if p.y > 0.55 { [0.22, 0.32, 0.22] } else { lerp3([0.38, 0.38, 0.36], [0.3, 0.3, 0.3], vnoise(p * 4.0, 1)) });
            put(&mut b, v3(0.0, 0.4, 0.0), |b| {
                b.rounded_box(v3(2.4, 0.8, 0.55), 0.35, 6);
            });
        }
        Model::Pad => {
            b.color([0.22, 0.34, 0.2]);
            b.lathe(&[(0.0, 0.0), (0.55, 0.0), (0.58, 0.03), (0.0, 0.03)], 12, |_, _| 1.0);
        }
        Model::LampPost => {
            b.color([0.2, 0.17, 0.14]);
            b.tube(&[v3(0.0, -0.1, 0.0), v3(0.02, 1.3, 0.0), v3(0.0, 2.4, 0.0)], |t| 0.07 - 0.03 * t, 6);
            b.color([0.16, 0.14, 0.12]);
            put(&mut b, v3(0.0, 2.5, 0.0), |b| {
                b.rounded_box(v3(0.34, 0.08, 0.34), 0.3, 4);
            });
            put(&mut b, v3(0.0, 2.95, 0.0), |b| {
                b.lathe(&[(0.2, 0.0), (0.0, 0.18)], 4, |_, _| 1.0);
            });
        }
        Model::LampGlass => {
            b.color([1.0, 0.82, 0.5]);
            put(&mut b, v3(0.0, 2.72, 0.0), |b| {
                b.rounded_box(v3(0.26, 0.36, 0.26), 0.6, 6);
            });
        }
        Model::Cairn => {
            for (i, (y, r)) in [(0.15, 0.42), (0.42, 0.32), (0.64, 0.24), (0.8, 0.16)].into_iter().enumerate() {
                blob(&mut b, v3(0.02 * i as f32, y, 0.0), v3(r, r * 0.6, r), [0.36, 0.36, 0.35], 0.2, 80 + i as u32);
            }
        }
        Model::Hut => {
            let wood = |p: Vec3| lerp3([0.25, 0.2, 0.15], [0.19, 0.15, 0.12], vnoise(v3(p.x * 6.0, p.y * 1.5, p.z * 6.0), 2));
            b.paint(wood);
            put(&mut b, v3(0.0, 1.5, 0.0), |b| {
                b.rounded_box(v3(7.0, 3.0, 5.0), 0.12, 4);
            });
            // Roof: two slabs.
            b.color([0.16, 0.14, 0.13]);
            for s in [-1.0f32, 1.0] {
                put_rot(&mut b, v3(0.0, 3.6, s * 1.45), Quat::from_rotation_x(s * -0.55), |b| {
                    b.rounded_box(v3(7.8, 0.22, 3.4), 0.25, 4);
                });
            }
            // Chimney, porch posts and a step.
            b.color([0.3, 0.29, 0.28]);
            put(&mut b, v3(2.4, 4.2, -0.6), |b| {
                b.rounded_box(v3(0.8, 2.4, 0.8), 0.25, 4);
            });
            b.color([0.2, 0.16, 0.12]);
            for x in [-3.2f32, 3.2] {
                put(&mut b, v3(x, 1.2, 3.4), |b| {
                    b.rounded_box(v3(0.2, 2.4, 0.2), 0.3, 4);
                });
            }
            put(&mut b, v3(0.0, 2.55, 3.2), |b| {
                b.rounded_box(v3(7.0, 0.16, 1.8), 0.3, 4);
            });
            put(&mut b, v3(0.0, 0.18, 3.2), |b| {
                b.rounded_box(v3(7.0, 0.36, 1.8), 0.25, 4);
            });
            b.color([0.12, 0.09, 0.07]);
            put(&mut b, v3(0.0, 1.0, 2.52), |b| {
                b.rounded_box(v3(1.1, 2.0, 0.1), 0.2, 4);
            });
        }
        Model::HutGlow => {
            b.color([1.0, 0.78, 0.45]);
            for x in [-2.1f32, 2.1] {
                put(&mut b, v3(x, 1.7, 2.53), |b| {
                    b.rounded_box(v3(0.9, 0.8, 0.08), 0.3, 4);
                });
            }
        }
        Model::Shed => {
            b.paint(|p| lerp3([0.22, 0.17, 0.14], [0.16, 0.13, 0.11], vnoise(v3(p.x * 6.0, p.y, p.z * 6.0), 5)));
            put(&mut b, v3(0.0, 1.2, 0.0), |b| {
                b.rounded_box(v3(3.2, 2.4, 3.0), 0.12, 4);
            });
            b.color([0.13, 0.12, 0.12]);
            put_rot(&mut b, v3(0.0, 2.65, 0.0), Quat::from_rotation_x(0.12), |b| {
                b.rounded_box(v3(3.7, 0.2, 3.5), 0.25, 4);
            });
            b.color([0.1, 0.08, 0.07]);
            put(&mut b, v3(-0.7, 0.95, 1.52), |b| {
                b.rounded_box(v3(0.9, 1.9, 0.08), 0.2, 4);
            });
        }
        Model::ShedGlow => {
            b.color([1.0, 0.2, 0.12]);
            put(&mut b, v3(0.8, 1.5, 1.52), |b| {
                b.rounded_box(v3(0.7, 0.55, 0.06), 0.4, 4);
            });
        }
        Model::RadioSet => {
            b.color([0.2, 0.24, 0.2]);
            put(&mut b, v3(0.0, 0.85, 0.0), |b| {
                b.rounded_box(v3(1.2, 0.08, 0.7), 0.2, 4);
            });
            for (x, z) in [(-0.5, -0.28), (0.5, -0.28), (-0.5, 0.28), (0.5, 0.28)] {
                put(&mut b, v3(x, 0.42, z), |b| {
                    b.rounded_box(v3(0.07, 0.85, 0.07), 0.3, 4);
                });
            }
            b.color([0.3, 0.34, 0.28]);
            put(&mut b, v3(0.0, 1.1, 0.0), |b| {
                b.rounded_box(v3(0.7, 0.42, 0.4), 0.2, 5);
            });
            b.color([0.7, 0.62, 0.4]);
            put(&mut b, v3(0.12, 1.12, 0.21), |b| {
                b.lathe(&[(0.1, 0.0), (0.1, 0.02)], 10, |_, _| 1.0);
            });
            b.color([0.15, 0.15, 0.15]);
            b.tube(&[v3(-0.25, 1.3, 0.0), v3(-0.3, 1.9, 0.0), v3(-0.35, 2.6, 0.0)], |t| 0.012 + 0.006 * (1.0 - t), 4);
        }
        Model::Mast => {
            b.color([0.3, 0.3, 0.3]);
            for (x, z) in [(-0.4, -0.4), (0.4, -0.4), (0.0, 0.5)] {
                b.tube(&[v3(x, 0.0, z), v3(x * 0.4, 7.0, z * 0.4), v3(0.0, 15.0, 0.0)], |t| 0.07 * (1.0 - t * 0.5), 4);
            }
            blob(&mut b, v3(0.0, 15.2, 0.0), Vec3::splat(0.14), [0.9, 0.2, 0.15], 0.0, 0);
        }
        Model::Kiln => {
            b.paint(|p| lerp3([0.22, 0.2, 0.2], [0.1, 0.09, 0.09], (p.y / 3.0).clamp(0.0, 1.0)));
            b.lathe(&[(2.7, 0.0), (2.5, 1.2), (1.9, 2.4), (0.9, 3.1), (0.0, 3.3)], 12, |a, _| 1.0 + 0.05 * (a * 4.0).sin());
            b.color([0.02, 0.02, 0.02]);
            put(&mut b, v3(0.0, 0.8, 2.25), |b| {
                b.blob(v3(0.85, 0.8, 0.5), 10, 6, None);
            });
            b.color([0.17, 0.15, 0.15]);
            b.tube(&[v3(0.0, 3.0, -0.3), v3(0.0, 4.0, -0.3), v3(0.1, 5.0, -0.3)], |t| 0.34 - 0.08 * t, 8);
        }
        Model::Well => {
            b.paint(|p| lerp3([0.38, 0.38, 0.35], [0.3, 0.32, 0.3], vnoise(p * 5.0, 6)));
            b.lathe(&[(0.0, 0.0), (1.0, 0.0), (0.95, 0.9), (0.7, 0.92), (0.0, 0.6)], 12, |a, _| 1.0 + 0.04 * (a * 7.0).sin());
            b.color([0.22, 0.17, 0.13]);
            for x in [-0.95f32, 0.95] {
                put(&mut b, v3(x, 1.4, 0.0), |b| {
                    b.rounded_box(v3(0.12, 1.9, 0.12), 0.3, 4);
                });
            }
            put(&mut b, v3(0.0, 2.4, 0.0), |b| {
                b.rounded_box(v3(2.3, 0.12, 0.2), 0.3, 4);
            });
        }
        Model::Trap => {
            b.color([0.22, 0.2, 0.18]);
            b.lathe(&[(0.9, 0.0), (0.9, 0.04), (0.78, 0.04), (0.78, 0.0)], 14, |_, _| 1.0);
            for k in 0..6 {
                let a = k as f32 / 6.0 * std::f32::consts::TAU;
                b.color([0.3, 0.28, 0.26]);
                b.tube(&[v3(a.cos() * 0.85, 0.0, a.sin() * 0.85), v3(a.cos() * 0.8, 0.5, a.sin() * 0.8), v3(a.cos() * 0.72, 0.95, a.sin() * 0.72)], |t| 0.03 * (1.0 - t * 0.6), 4);
            }
            blob(&mut b, v3(0.0, 0.1, 0.0), Vec3::splat(0.11), [0.9, 0.78, 0.4], 0.0, 0);
        }
        Model::Bench => {
            b.color([0.28, 0.22, 0.17]);
            put(&mut b, v3(0.0, 0.45, 0.0), |b| {
                b.rounded_box(v3(1.6, 0.08, 0.45), 0.25, 4);
            });
            for x in [-0.65f32, 0.65] {
                put(&mut b, v3(x, 0.22, 0.0), |b| {
                    b.rounded_box(v3(0.08, 0.44, 0.4), 0.25, 4);
                });
            }
        }
        Model::Recorder => {
            b.color([0.36, 0.38, 0.28]);
            put(&mut b, v3(0.0, 0.07, 0.0), |b| {
                b.rounded_box(v3(0.32, 0.14, 0.22), 0.25, 5);
            });
            b.color([0.1, 0.1, 0.1]);
            for x in [-0.07f32, 0.07] {
                put(&mut b, v3(x, 0.15, 0.0), |b| {
                    b.lathe(&[(0.045, 0.0), (0.045, 0.02), (0.0, 0.02)], 8, |_, _| 1.0);
                });
            }
        }
        Model::Canister => {
            b.color([0.9, 0.62, 0.2]);
            b.lathe(&[(0.0, 0.0), (0.075, 0.0), (0.075, 0.14), (0.05, 0.16), (0.0, 0.16)], 8, |_, _| 1.0);
        }
        Model::BulbBox => {
            b.color([0.5, 0.4, 0.28]);
            put(&mut b, v3(0.0, 0.07, 0.0), |b| {
                b.rounded_box(v3(0.26, 0.14, 0.18), 0.25, 4);
            });
            blob(&mut b, v3(0.0, 0.17, 0.0), Vec3::splat(0.06), [0.95, 0.9, 0.7], 0.0, 0);
        }
        Model::Note => {
            b.color([0.88, 0.84, 0.72]);
            put_rot(&mut b, v3(0.0, 0.03, 0.0), Quat::from_rotation_y(0.4), |b| {
                b.rounded_box(v3(0.26, 0.03, 0.34), 0.3, 4);
            });
        }
        // ---- creatures ------------------------------------------------------------------
        Model::Hare => {
            let fur = [0.66, 0.68, 0.66];
            blob(&mut b, v3(0.0, 0.24, -0.04), v3(0.16, 0.24, 0.22), fur, 0.06, 1);
            blob(&mut b, v3(0.0, 0.1, -0.1), v3(0.19, 0.12, 0.2), mul3(fur, 0.92), 0.04, 2);
            blob(&mut b, v3(0.0, 0.46, 0.1), v3(0.075, 0.08, 0.11), fur, 0.03, 3);
            for s in [-1.0f32, 1.0] {
                limb(&mut b, v3(s * 0.035, 0.52, 0.08), v3(s * 0.05, 0.84, 0.02), 0.03, 0.018, mul3(fur, 0.95));
            }
            blob(&mut b, v3(0.0, 0.2, -0.25), Vec3::splat(0.06), [0.9, 0.9, 0.88], 0.0, 0);
            blob(&mut b, v3(0.0, 0.5, 0.18), Vec3::splat(0.022), [0.05, 0.05, 0.05], 0.0, 0);
        }
        Model::HareRun => {
            let fur = [0.66, 0.68, 0.66];
            blob(&mut b, v3(0.0, 0.26, 0.0), v3(0.13, 0.14, 0.3), fur, 0.05, 1);
            blob(&mut b, v3(0.0, 0.3, 0.3), v3(0.07, 0.07, 0.11), fur, 0.03, 3);
            for s in [-1.0f32, 1.0] {
                limb(&mut b, v3(s * 0.03, 0.34, 0.3), v3(s * 0.05, 0.4, 0.05), 0.025, 0.015, fur);
                limb(&mut b, v3(s * 0.08, 0.2, -0.16), v3(s * 0.08, 0.04, -0.4), 0.05, 0.022, mul3(fur, 0.9));
                limb(&mut b, v3(s * 0.05, 0.16, 0.2), v3(s * 0.05, 0.02, 0.4), 0.03, 0.016, mul3(fur, 0.9));
            }
            blob(&mut b, v3(0.0, 0.3, -0.32), Vec3::splat(0.05), [0.9, 0.9, 0.88], 0.0, 0);
        }
        Model::MossbackBody => {
            b.paint(|p| lerp3([0.24, 0.36, 0.22], [0.3, 0.3, 0.28], (vnoise(p * 2.0, 8) * 1.4 - 0.2).clamp(0.0, 1.0) * (1.0 - (p.y / 2.0).clamp(0.0, 1.0) * 0.6)));
            put(&mut b, v3(0.0, 1.25, 0.0), |b| {
                b.blob(v3(1.35, 1.05, 1.9), 12, 8, Some((0.18, 21)));
            });
            for (x, z) in [(-0.9, 1.1), (0.9, 1.1), (-0.9, -1.1), (0.9, -1.1)] {
                blob(&mut b, v3(x, 0.4, z), v3(0.4, 0.45, 0.45), [0.28, 0.32, 0.26], 0.1, 5);
            }
        }
        Model::MossbackHead => {
            // Pivot at the neck: the head hangs forward of the origin.
            b.paint(|p| lerp3([0.3, 0.34, 0.26], [0.22, 0.32, 0.2], vnoise(p * 3.0, 3)));
            put(&mut b, v3(0.0, 0.0, 0.7), |b| {
                b.blob(v3(0.55, 0.5, 0.75), 10, 7, Some((0.1, 4)));
            });
            blob(&mut b, v3(-0.3, 0.2, 1.2), Vec3::splat(0.08), [0.9, 0.8, 0.4], 0.0, 0);
            blob(&mut b, v3(0.3, 0.2, 1.2), Vec3::splat(0.08), [0.9, 0.8, 0.4], 0.0, 0);
            blob(&mut b, v3(0.0, -0.15, 1.38), v3(0.28, 0.2, 0.2), [0.14, 0.12, 0.1], 0.0, 0);
        }
        Model::HeronBow => {
            let grey = [0.6, 0.64, 0.66];
            for s in [-1.0f32, 1.0] {
                limb(&mut b, v3(s * 0.05, 0.95, 0.0), v3(s * 0.06, 0.0, 0.0), 0.022, 0.012, [0.3, 0.28, 0.24]);
            }
            blob(&mut b, v3(0.0, 1.1, -0.05), v3(0.17, 0.2, 0.34), grey, 0.04, 6);
            b.color(grey);
            b.tube(&[v3(0.0, 1.2, 0.25), v3(0.0, 1.45, 0.3), v3(0.0, 1.3, 0.4), v3(0.0, 1.0, 0.42)], |t| 0.045 - 0.025 * t, 6);
            blob(&mut b, v3(0.0, 0.93, 0.45), v3(0.05, 0.06, 0.1), grey, 0.0, 0);
            limb(&mut b, v3(0.0, 0.9, 0.52), v3(0.0, 0.72, 0.7), 0.02, 0.004, [0.9, 0.7, 0.3]);
            blob(&mut b, v3(0.0, 1.1, -0.35), v3(0.05, 0.05, 0.2), [0.3, 0.32, 0.34], 0.0, 0);
        }
        Model::HeronUp => {
            let grey = [0.6, 0.64, 0.66];
            for s in [-1.0f32, 1.0] {
                limb(&mut b, v3(s * 0.05, 0.95, 0.0), v3(s * 0.06, 0.0, 0.0), 0.022, 0.012, [0.3, 0.28, 0.24]);
            }
            blob(&mut b, v3(0.0, 1.1, -0.05), v3(0.17, 0.2, 0.34), grey, 0.04, 6);
            b.color(grey);
            b.tube(&[v3(0.0, 1.2, 0.25), v3(0.0, 1.5, 0.32), v3(0.0, 1.8, 0.28), v3(0.0, 2.0, 0.34)], |t| 0.045 - 0.025 * t, 6);
            blob(&mut b, v3(0.0, 2.04, 0.38), v3(0.05, 0.06, 0.1), grey, 0.0, 0);
            limb(&mut b, v3(0.0, 2.04, 0.46), v3(0.0, 2.0, 0.72), 0.02, 0.004, [0.9, 0.7, 0.3]);
            blob(&mut b, v3(0.0, 1.1, -0.35), v3(0.05, 0.05, 0.2), [0.3, 0.32, 0.34], 0.0, 0);
        }
        Model::HeronFly => {
            let grey = [0.62, 0.66, 0.68];
            blob(&mut b, v3(0.0, 1.0, 0.0), v3(0.16, 0.16, 0.38), grey, 0.04, 6);
            b.color(grey);
            b.tube(&[v3(0.0, 1.0, 0.3), v3(0.0, 1.12, 0.5), v3(0.0, 1.1, 0.65)], |t| 0.04 - 0.02 * t, 6);
            limb(&mut b, v3(0.0, 1.1, 0.65), v3(0.0, 1.08, 0.9), 0.018, 0.004, [0.9, 0.7, 0.3]);
            for s in [-1.0f32, 1.0] {
                b.color(mul3(grey, 0.9));
                b.cloth(4, 4, move |u, v| v3(s * (0.1 + u * 1.5), 1.0 + (u * 2.4).sin() * 0.28 - v * 0.04, -0.32 + v * 0.7 - u * 0.2));
                limb(&mut b, v3(s * 0.05, 0.95, -0.3), v3(s * 0.06, 0.8, -1.0), 0.015, 0.008, [0.3, 0.28, 0.24]);
            }
        }
        Model::Frog => {
            blob(&mut b, v3(0.0, 0.07, 0.0), v3(0.1, 0.07, 0.12), [0.26, 0.4, 0.3], 0.05, 3);
            for s in [-1.0f32, 1.0] {
                blob(&mut b, v3(s * 0.05, 0.14, 0.07), Vec3::splat(0.032), [0.9, 0.8, 0.4], 0.0, 0);
                blob(&mut b, v3(s * 0.09, 0.03, -0.08), v3(0.04, 0.03, 0.07), [0.22, 0.34, 0.26], 0.0, 0);
            }
        }
        Model::Stilts => {
            let tallow = [0.82, 0.78, 0.66];
            for s in [-1.0f32, 1.0] {
                limb(&mut b, v3(s * 0.14, 0.0, 0.0), v3(s * 0.1, 1.2, 0.05), 0.035, 0.03, [0.3, 0.28, 0.26]);
                limb(&mut b, v3(s * 0.1, 1.2, 0.05), v3(s * 0.12, 2.15, 0.0), 0.03, 0.04, [0.3, 0.28, 0.26]);
            }
            b.color([0.34, 0.32, 0.3]);
            put(&mut b, v3(0.0, 2.0, 0.0), |b| {
                b.lathe(&[(0.18, 0.0), (0.34, 0.2), (0.28, 0.6), (0.2, 0.9), (0.12, 1.0)], 9, |a, _| 1.0 + 0.1 * (a * 3.0).sin());
            });
            for s in [-1.0f32, 1.0] {
                limb(&mut b, v3(s * 0.2, 2.8, 0.0), v3(s * 0.45, 2.1, 0.25), 0.03, 0.015, tallow);
                limb(&mut b, v3(s * 0.45, 2.1, 0.25), v3(s * 0.5, 1.3, 0.35), 0.015, 0.012, tallow);
            }
            b.color(tallow);
            put(&mut b, v3(0.0, 2.95, 0.0), |b| {
                b.lathe(&[(0.0, 0.0), (0.12, 0.0), (0.11, 0.35), (0.14, 0.45), (0.0, 0.43)], 8, |a, _| 1.0 + 0.1 * (a * 5.0).sin());
            });
        }
        Model::Fawn => {
            let fur = [0.62, 0.5, 0.36];
            blob(&mut b, v3(0.0, 0.62, 0.0), v3(0.2, 0.22, 0.4), fur, 0.04, 9);
            for (x, z) in [(-0.1, 0.25), (0.1, 0.25), (-0.1, -0.25), (0.1, -0.25)] {
                limb(&mut b, v3(x, 0.55, z), v3(x * 1.1, 0.0, z), 0.04, 0.018, [0.4, 0.3, 0.22]);
            }
            b.color(fur);
            b.tube(&[v3(0.0, 0.7, 0.3), v3(0.0, 0.95, 0.42), v3(0.0, 1.05, 0.52)], |t| 0.07 - 0.03 * t, 6);
            blob(&mut b, v3(0.0, 1.07, 0.6), v3(0.07, 0.07, 0.12), fur, 0.0, 0);
            for s in [-1.0f32, 1.0] {
                limb(&mut b, v3(s * 0.05, 1.12, 0.52), v3(s * 0.13, 1.24, 0.5), 0.02, 0.008, fur);
            }
            for k in 0..8 {
                let a = k as f32;
                blob(&mut b, v3(((a * 2.3).sin()) * 0.17, 0.72 + (a * 1.7).cos() * 0.1, (a * 0.9).sin() * 0.28), Vec3::splat(0.03), [0.9, 0.86, 0.78], 0.0, 0);
            }
        }
        Model::Owl => {
            let f = [0.8, 0.86, 0.88];
            blob(&mut b, v3(0.0, 0.3, 0.0), v3(0.17, 0.3, 0.17), f, 0.05, 11);
            blob(&mut b, v3(0.0, 0.6, 0.04), v3(0.15, 0.14, 0.14), f, 0.03, 12);
            for s in [-1.0f32, 1.0] {
                blob(&mut b, v3(s * 0.065, 0.62, 0.15), Vec3::splat(0.055), [1.0, 0.9, 0.5], 0.0, 0);
                blob(&mut b, v3(s * 0.065, 0.62, 0.19), Vec3::splat(0.027), [0.05, 0.05, 0.05], 0.0, 0);
                blob(&mut b, v3(s * 0.19, 0.3, -0.04), v3(0.04, 0.24, 0.12), mul3(f, 0.85), 0.04, 13);
                limb(&mut b, v3(s * 0.1, 0.72, 0.02), v3(s * 0.12, 0.8, 0.0), 0.03, 0.008, f);
            }
            blob(&mut b, v3(0.0, 0.57, 0.2), v3(0.015, 0.03, 0.04), [0.8, 0.6, 0.3], 0.0, 0);
            blob(&mut b, v3(0.0, 0.2, -0.17), v3(0.07, 0.3, 0.03), mul3(f, 0.8), 0.0, 0);
        }
        Model::OwlFly => {
            let f = [0.8, 0.86, 0.88];
            blob(&mut b, v3(0.0, 0.3, 0.0), v3(0.14, 0.14, 0.26), f, 0.05, 11);
            blob(&mut b, v3(0.0, 0.34, 0.26), Vec3::splat(0.12), f, 0.03, 12);
            for s in [-1.0f32, 1.0] {
                b.color(mul3(f, 0.92));
                b.cloth(4, 4, move |u, v| v3(s * (0.1 + u * 0.95), 0.34 + (u * 2.0).sin() * 0.2, -0.25 + v * 0.55 - u * 0.15));
            }
        }
        Model::Lynx => {
            let fur = [0.4, 0.4, 0.4];
            blob(&mut b, v3(0.0, 0.38, 0.0), v3(0.22, 0.24, 0.5), fur, 0.05, 14);
            for (x, z) in [(-0.14, 0.3), (0.14, 0.3), (-0.14, -0.3), (0.14, -0.3)] {
                limb(&mut b, v3(x, 0.38, z), v3(x * 1.05, 0.0, z + 0.04), 0.07, 0.04, mul3(fur, 0.85));
            }
            blob(&mut b, v3(0.0, 0.5, 0.56), v3(0.13, 0.12, 0.14), fur, 0.03, 15);
            for s in [-1.0f32, 1.0] {
                limb(&mut b, v3(s * 0.07, 0.6, 0.55), v3(s * 0.1, 0.78, 0.52), 0.04, 0.005, fur);
                blob(&mut b, v3(s * 0.06, 0.53, 0.68), Vec3::splat(0.02), [0.05, 0.05, 0.05], 0.0, 0);
            }
            b.color(mul3(fur, 0.8));
            b.tube(&[v3(0.0, 0.45, -0.45), v3(0.0, 0.4, -0.7), v3(0.0, 0.5, -0.88)], |t| 0.05 - 0.02 * t, 5);
        }
        Model::Wolf => {
            let fur = [0.74, 0.76, 0.78];
            blob(&mut b, v3(0.0, 0.8, 0.0), v3(0.22, 0.28, 0.6), fur, 0.05, 16);
            blob(&mut b, v3(0.0, 0.9, 0.62), v3(0.15, 0.16, 0.2), fur, 0.03, 17);
            blob(&mut b, v3(0.0, 0.84, 0.86), v3(0.07, 0.07, 0.14), mul3(fur, 0.9), 0.0, 0);
            for (x, z) in [(-0.14, 0.38), (0.14, 0.38), (-0.14, -0.38), (0.14, -0.38)] {
                limb(&mut b, v3(x, 0.8, z), v3(x * 1.1, 0.0, z), 0.07, 0.03, mul3(fur, 0.88));
            }
            for s in [-1.0f32, 1.0] {
                limb(&mut b, v3(s * 0.08, 1.02, 0.58), v3(s * 0.1, 1.2, 0.54), 0.04, 0.005, fur);
            }
            b.color(mul3(fur, 0.9));
            b.tube(&[v3(0.0, 0.85, -0.5), v3(0.0, 0.6, -0.8), v3(0.0, 0.3, -0.9)], |t| 0.07 - 0.04 * t, 5);
        }
        Model::Whale => {
            // Lies along +Z, long and smooth, with a pale belly.
            b.paint(|p| lerp3([0.46, 0.5, 0.56], [0.78, 0.8, 0.82], (-p.y / 2.5).clamp(0.0, 1.0)));
            let outline: Vec<Vec2> = (0..14).map(|i| { let a = i as f32 / 14.0 * std::f32::consts::TAU; Vec2::new(a.cos(), a.sin()) }).collect();
            b.sweep(&[v3(0.0, 0.0, -14.0), v3(0.0, 0.2, -4.0), v3(0.0, 0.3, 6.0), v3(0.0, -0.3, 13.0)], &outline, |t| {
                let r = if t < 0.06 { 0.2 + t * 8.0 } else if t > 0.75 { 2.4 * (1.0 - (t - 0.75) / 0.25).max(0.04) } else { 2.4 + 0.5 * (1.0 - ((t - 0.4) * 3.0).abs().min(1.0)) };
                Vec2::new(r * 1.1, r * 0.9)
            }, 18);
            b.color([0.5, 0.54, 0.6]);
            b.cloth(5, 4, |u, v| v3((u - 0.5) * 8.0, 0.4 + (u - 0.5).abs() * 1.0, -15.5 + v * 3.2 - (u - 0.5).abs() * 2.5));
            for s in [-1.0f32, 1.0] {
                b.cloth(4, 4, move |u, v| v3(s * (2.0 + u * 3.0), -1.0 - u * 1.6, 3.0 - v * 2.6 - u * 1.4));
            }
            blob(&mut b, v3(1.8, 0.4, 10.0), Vec3::splat(0.2), [0.1, 0.1, 0.12], 0.0, 0);
        }
        Model::Stag => {
            let fur = [0.58, 0.58, 0.54];
            blob(&mut b, v3(0.0, 1.55, 0.0), v3(0.38, 0.45, 0.85), fur, 0.05, 18);
            for (x, z) in [(-0.2, 0.55), (0.2, 0.55), (-0.2, -0.55), (0.2, -0.55)] {
                limb(&mut b, v3(x, 1.4, z), v3(x * 1.05, 0.0, z), 0.09, 0.035, [0.4, 0.4, 0.37]);
            }
            b.color(fur);
            b.tube(&[v3(0.0, 1.7, 0.6), v3(0.0, 2.1, 0.85), v3(0.0, 2.45, 1.0)], |t| 0.17 - 0.07 * t, 7);
            blob(&mut b, v3(0.0, 2.55, 1.15), v3(0.13, 0.15, 0.27), fur, 0.03, 19);
            blob(&mut b, v3(0.0, 2.5, 1.4), v3(0.06, 0.06, 0.08), [0.14, 0.13, 0.12], 0.0, 0);
            for s in [-1.0f32, 1.0] {
                blob(&mut b, v3(s * 0.1, 2.6, 1.22), Vec3::splat(0.03), [0.95, 0.92, 0.7], 0.0, 0);
                let root = v3(s * 0.1, 2.68, 1.05);
                branches(&mut b, root, v3(s * 0.5, 0.9, -0.2).normalize(), 0.9, 0.035, 3, 110 + (s > 0.0) as u32, [0.34, 0.3, 0.24]);
                branches(&mut b, root + v3(0.0, 0.1, -0.05), v3(s * 0.7, 0.5, -0.5).normalize(), 0.7, 0.03, 2, 140 + (s > 0.0) as u32, [0.34, 0.3, 0.24]);
            }
        }
        Model::StagGlow => {
            b.color([0.88, 0.92, 0.9]);
            put(&mut b, v3(0.0, 1.55, 0.0), |b| {
                b.blob(v3(0.42, 0.34, 0.5), 10, 6, None);
            });
        }
        Model::ElderCrown => {
            // The antlers of the Elder: a canopy of branches over the stag.
            for s in [-1.0f32, 1.0] {
                for k in 0..3 {
                    let root = v3(s * 0.15, 2.7, 1.05);
                    let d = v3(s * (0.6 + 0.3 * k as f32), 1.0, -0.2 - 0.2 * k as f32).normalize();
                    branches(&mut b, root, d, 1.6, 0.06, 4, 200 + k + (s > 0.0) as u32 * 5, [0.32, 0.3, 0.24]);
                }
            }
            for k in 0..5 {
                blob(&mut b, v3((k as f32 - 2.0) * 0.9, 5.4 + (k % 2) as f32 * 0.4, 0.2), v3(0.5, 0.25, 0.5), [0.78, 0.86, 0.8], 0.2, 300 + k);
            }
        }
        Model::Watcher | Model::Jonah | Model::Orrin | Model::Dov => figure(&mut b, m),
    }
    b.finish()
}

fn figure(b: &mut Builder, m: Model) {
    let (coat, hat, pack, h, skin): (C, bool, bool, f32, C) = match m {
        Model::Watcher => ([0.07, 0.07, 0.09], false, false, 1.38, [0.55, 0.55, 0.58]),
        Model::Jonah => ([0.25, 0.3, 0.22], false, true, 1.0, [0.78, 0.62, 0.5]),
        Model::Orrin => ([0.3, 0.26, 0.2], true, false, 0.98, [0.7, 0.58, 0.48]),
        _ => ([0.22, 0.18, 0.14], true, true, 1.05, [0.74, 0.58, 0.46]),
    };
    let s = h;
    for sx in [-1.0f32, 1.0] {
        limb(b, v3(sx * 0.12, 0.95 * s, 0.0), v3(sx * 0.12, 0.0, 0.0), 0.075, 0.055, mul3(coat, 0.8));
    }
    b.color(coat);
    put(b, v3(0.0, 0.8 * s, 0.0), |b| {
        b.lathe(&[(0.2, 0.0), (0.27, 0.25 * s), (0.22, 0.6 * s), (0.17, 0.82 * s), (0.08, 0.92 * s)], 9, |a, _| 1.0 + 0.05 * (a * 3.0).sin());
    });
    for sx in [-1.0f32, 1.0] {
        limb(b, v3(sx * 0.22, 1.55 * s, 0.0), v3(sx * 0.3, 1.0 * s, 0.1), 0.055, 0.04, coat);
        blob(b, v3(sx * 0.3, 0.97 * s, 0.12), Vec3::splat(0.045), skin, 0.0, 0);
    }
    blob(b, v3(0.0, 1.7 * s, 0.0), v3(0.1, 0.12 * if m == Model::Watcher { 1.4 } else { 1.0 }, 0.11), skin, 0.02, 3);
    if hat {
        b.color(mul3(coat, 0.7));
        put(b, v3(0.0, 1.78 * s, 0.0), |b| {
            b.lathe(&[(0.22, 0.0), (0.2, 0.02), (0.11, 0.04), (0.1, 0.17), (0.0, 0.18)], 10, |_, _| 1.0);
        });
    }
    if pack {
        blob(b, v3(0.0, 1.25 * s, -0.22), v3(0.2, 0.28, 0.14), mul3(coat, 1.3), 0.05, 4);
    }
    if m == Model::Orrin {
        blob(b, v3(0.0, 1.62 * s, 0.1), v3(0.07, 0.09, 0.05), [0.75, 0.75, 0.72], 0.0, 0);
    }
}

pub fn mesh(m: Model) -> MeshData {
    build(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_builds_and_is_finite() {
        for &m in Model::ALL {
            let d = mesh(m);
            assert!(!d.vertices.is_empty(), "{m:?} is empty");
            assert!(d.indices.len() % 3 == 0);
            assert!(d.indices.iter().all(|&i| (i as usize) < d.vertices.len()), "{m:?} has a bad index");
            assert!(d.vertices.iter().all(|v| v.position.iter().all(|x| x.is_finite())), "{m:?} has NaN");
        }
    }

    #[test]
    fn index_matches_all() {
        for (i, &m) in Model::ALL.iter().enumerate() {
            assert_eq!(m.index(), i);
        }
    }
}
