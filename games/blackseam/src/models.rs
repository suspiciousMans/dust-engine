//! Every model in the game, built procedurally with the engine's modelling
//! kit and baked with vertex colour. Colours above 1.5 glow (windows, flames,
//! lumen): the shader treats them as self-lit.

use std::f32::consts::{PI, TAU};

use dust_engine::glam::{Mat4, Vec2, Vec3};
use dust_engine::mesh::modeling::*;
use dust_engine::mesh::{MeshData, Vertex};

use crate::defs::Kind;
use crate::map::{hash2, LandmarkKind};

type C = [f32; 3];

pub const WOOD: C = [0.36, 0.25, 0.16];
pub const DARK_WOOD: C = [0.22, 0.16, 0.11];
pub const STONE: C = [0.46, 0.46, 0.50];
pub const DARK_STONE: C = [0.30, 0.31, 0.35];
pub const PLASTER: C = [0.60, 0.54, 0.44];
pub const SLATE: C = [0.24, 0.26, 0.33];
pub const TILE_RED: C = [0.42, 0.22, 0.17];
pub const IRON: C = [0.30, 0.33, 0.38];
pub const BRASS: C = [0.78, 0.58, 0.26];
pub const WINDOW: C = [2.4, 1.7, 0.8];
pub const FLAME: C = [2.6, 1.7, 0.7];
pub const LUMEN: C = [1.3, 2.3, 2.7];
pub const EYE: C = [1.6, 2.2, 2.6];

fn t(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_translation(Vec3::new(x, y, z))
}
fn ry(a: f32) -> Mat4 {
    Mat4::from_rotation_y(a)
}

/// A rounded box centred at `p`.
fn bx(b: &mut Builder, p: [f32; 3], s: [f32; 3], col: C) {
    b.at(t(p[0], p[1], p[2]), |b| {
        b.color(col).rounded_box(Vec3::from(s), 0.16, 8);
    });
}

/// A box sitting on y = base.
fn slab(b: &mut Builder, x: f32, base: f32, z: f32, w: f32, h: f32, d: f32, col: C) {
    bx(b, [x, base + h * 0.5, z], [w, h, d], col);
}

/// A post / chimney / drum: radius r0 at the foot, r1 at the top.
fn cyl(b: &mut Builder, x: f32, base: f32, z: f32, r0: f32, r1: f32, h: f32, col: C, segs: usize) {
    b.at(t(x, base, z), |b| {
        b.color(col).lathe(&[(r0, 0.0), (r1, h)], segs, |_, _| 1.0);
    });
}

fn cone(b: &mut Builder, x: f32, base: f32, z: f32, r: f32, h: f32, col: C, segs: usize) {
    b.at(t(x, base, z), |b| {
        b.color(col).lathe(&[(r, 0.0), (r * 0.5, h * 0.55), (0.0, h)], segs, |_, _| 1.0);
    });
}

/// Gable roof, ridge along z, eaves at `base`. Faceted.
fn gable(b: &mut Builder, x: f32, base: f32, z: f32, w: f32, d: f32, h: f32, col: C) {
    b.at(t(x, base, z), |b| {
        b.flat(true).color(col);
        let outline = [Vec2::new(0.0, -1.0), Vec2::new(0.0, 1.0), Vec2::new(1.0, 0.0)];
        b.sweep(&[Vec3::new(0.0, 0.0, -d * 0.5), Vec3::new(0.0, 0.0, d * 0.5)], &outline, move |_| Vec2::new(h, w * 0.5), 2);
        b.flat(false);
    });
}

/// Four-sided pyramid roof.
fn hip(b: &mut Builder, x: f32, base: f32, z: f32, r: f32, h: f32, col: C) {
    b.at(t(x, base, z) * ry(PI * 0.25), |b| {
        b.flat(true).color(col).lathe(&[(r * 1.414, 0.0), (0.0, h)], 4, |_, _| 1.0);
        b.flat(false);
    });
}

fn windows(b: &mut Builder, w: f32, d: f32, y: f32, n: usize) {
    // Lit panes on the front (+z) and back faces.
    for i in 0..n {
        let x = (i as f32 + 0.5) / n as f32 * w * 0.8 - w * 0.4;
        bx(b, [x, y, d * 0.5 + 0.01], [0.28, 0.32, 0.06], WINDOW);
        bx(b, [x, y, -d * 0.5 - 0.01], [0.28, 0.32, 0.06], WINDOW);
    }
}

fn door(b: &mut Builder, x: f32, z: f32, rot: f32) {
    b.at(t(x, 0.0, z) * ry(rot), |b| {
        b.color(DARK_WOOD).rounded_box(Vec3::new(0.34, 0.62, 0.08), 0.2, 6);
    });
}

fn flame_at(b: &mut Builder, x: f32, y: f32, z: f32, s: f32) {
    b.at(t(x, y, z), |b| {
        b.color(FLAME).lathe(&[(0.0, -0.1 * s), (0.11 * s, 0.05 * s), (0.08 * s, 0.22 * s), (0.0, 0.42 * s)], 8, |_, _| 1.0);
    });
}

fn house(b: &mut Builder, w: f32, d: f32, wall_h: f32, roof_h: f32, wall: C, roof: C, n_win: usize) {
    slab(b, 0.0, 0.0, 0.0, w, wall_h, d, wall);
    gable(b, 0.0, wall_h - 0.02, 0.0, w + 0.3, d + 0.3, roof_h, roof);
    windows(b, w, d, wall_h * 0.55, n_win);
    door(b, 0.0, d * 0.5 + 0.02, 0.0);
    // Chimney.
    slab(b, w * 0.28, wall_h + roof_h * 0.35, -d * 0.15, 0.32, roof_h * 0.9, 0.32, DARK_STONE);
}

fn lattice_mast(b: &mut Builder, h: f32, r: f32, col: C) {
    for k in 0..4 {
        let a = k as f32 * PI * 0.5 + PI * 0.25;
        b.at(t(a.cos() * r, 0.0, a.sin() * r), |b| {
            b.color(col).tube(&[Vec3::ZERO, Vec3::new(-a.cos() * r * 0.8, h, -a.sin() * r * 0.8)], |_| 0.05, 5);
        });
    }
    let mut y = 0.5;
    while y < h - 0.3 {
        let rr = r * (1.0 - y / h * 0.8);
        b.at(t(0.0, y, 0.0), |b| {
            b.color(col).tube(&[Vec3::new(-rr, 0.0, 0.0), Vec3::new(rr, 0.0, 0.0)], |_| 0.03, 4);
            b.color(col).tube(&[Vec3::new(0.0, 0.0, -rr), Vec3::new(0.0, 0.0, rr)], |_| 0.03, 4);
        });
        y += 0.7;
    }
}

/// The finished building for `kind`, footprint centred on the origin, y = 0 is the ground.
pub fn building(kind: Kind) -> MeshData {
    let mut b = Builder::new();
    let (w, d) = {
        let df = crate::defs::def(kind);
        (df.w as f32 * 2.0, df.h as f32 * 2.0)
    };
    match kind {
        Kind::Hearth => {
            // The old stove-hall: long stone shed, big chimney, a lamp that never goes out.
            slab(&mut b, 0.0, 0.0, 0.0, w * 0.86, 1.7, d * 0.7, STONE);
            gable(&mut b, 0.0, 1.68, 0.0, w * 0.95, d * 0.78, 1.5, SLATE);
            windows(&mut b, w * 0.86, d * 0.7, 1.0, 4);
            door(&mut b, 0.0, d * 0.35 + 0.02, 0.0);
            slab(&mut b, -w * 0.28, 1.5, 0.0, 0.8, 2.8, 0.8, DARK_STONE);
            slab(&mut b, -w * 0.28, 4.2, 0.0, 0.95, 0.18, 0.95, STONE);
            flame_at(&mut b, -w * 0.28, 4.4, 0.0, 1.6);
            // The standing lamp-post out front.
            cyl(&mut b, w * 0.42, 0.0, d * 0.45, 0.1, 0.07, 2.4, IRON, 8);
            slab(&mut b, w * 0.42, 2.4, d * 0.45, 0.4, 0.45, 0.4, [0.5, 0.4, 0.25]);
            flame_at(&mut b, w * 0.42, 2.45, d * 0.45, 1.4);
        }
        Kind::Lamp => {
            cyl(&mut b, 0.0, 0.0, 0.0, 0.1, 0.06, 1.7, DARK_WOOD, 6);
            slab(&mut b, 0.0, 1.62, 0.0, 0.34, 0.1, 0.34, IRON);
            for (dx, dz) in [(-0.14, -0.14), (0.14, -0.14), (-0.14, 0.14), (0.14, 0.14)] {
                slab(&mut b, dx, 1.72, dz, 0.035, 0.42, 0.035, IRON);
            }
            slab(&mut b, 0.0, 2.12, 0.0, 0.38, 0.06, 0.38, IRON);
            flame_at(&mut b, 0.0, 1.74, 0.0, 1.0);
        }
        Kind::Lantern => {
            cyl(&mut b, 0.0, 0.0, 0.0, 0.16, 0.1, 0.35, DARK_STONE, 8);
            cyl(&mut b, 0.0, 0.3, 0.0, 0.07, 0.05, 2.5, IRON, 8);
            slab(&mut b, 0.0, 2.75, 0.0, 0.5, 0.08, 0.5, IRON);
            b.at(t(0.0, 3.2, 0.0), |b| {
                b.color(LUMEN).rounded_box(Vec3::new(0.34, 0.62, 0.34), 0.5, 10);
            });
            for (dx, dz) in [(-0.2, -0.2), (0.2, -0.2), (-0.2, 0.2), (0.2, 0.2)] {
                slab(&mut b, dx, 2.8, dz, 0.04, 0.8, 0.04, IRON);
            }
            hip(&mut b, 0.0, 3.55, 0.0, 0.34, 0.34, IRON);
        }
        Kind::Beacon => {
            slab(&mut b, 0.0, 0.0, 0.0, 3.2, 0.5, 3.2, DARK_STONE);
            cyl(&mut b, 0.0, 0.5, 0.0, 1.15, 0.7, 5.0, STONE, 12);
            slab(&mut b, 0.0, 5.4, 0.0, 1.9, 0.24, 1.9, IRON);
            b.at(t(0.0, 6.4, 0.0), |b| {
                b.color(LUMEN).rounded_box(Vec3::new(1.1, 1.7, 1.1), 0.5, 12);
            });
            for (dx, dz) in [(-0.62, -0.62), (0.62, -0.62), (-0.62, 0.62), (0.62, 0.62)] {
                slab(&mut b, dx, 5.6, dz, 0.09, 1.95, 0.09, IRON);
            }
            hip(&mut b, 0.0, 7.5, 0.0, 0.95, 0.9, SLATE);
        }
        Kind::Cabin => house(&mut b, w * 0.82, d * 0.78, 1.3, 1.2, [0.44, 0.31, 0.2], TILE_RED, 2),
        Kind::Tenement => {
            slab(&mut b, 0.0, 0.0, 0.0, w * 0.86, 2.9, d * 0.8, PLASTER);
            gable(&mut b, 0.0, 2.88, 0.0, w * 0.95, d * 0.88, 1.6, SLATE);
            windows(&mut b, w * 0.86, d * 0.8, 0.9, 3);
            windows(&mut b, w * 0.86, d * 0.8, 2.0, 3);
            door(&mut b, 0.0, d * 0.4 + 0.02, 0.0);
            slab(&mut b, w * 0.3, 3.2, d * 0.1, 0.4, 1.6, 0.4, DARK_STONE);
            slab(&mut b, -w * 0.3, 3.2, -d * 0.1, 0.4, 1.4, 0.4, DARK_STONE);
        }
        Kind::Woodcutter => {
            slab(&mut b, -0.6, 0.0, -0.5, 1.8, 1.1, 1.5, WOOD);
            gable(&mut b, -0.6, 1.08, -0.5, 2.1, 1.7, 0.8, DARK_WOOD);
            // Log pile and saw-horse.
            for i in 0..3 {
                for j in 0..2 - i / 2 {
                    b.at(t(0.9 + j as f32 * 0.22 + i as f32 * 0.11, 0.14 + i as f32 * 0.2, 0.8) * Mat4::from_rotation_x(PI * 0.5), |b| {
                        b.color([0.42, 0.28, 0.16]).lathe(&[(0.12, -0.7), (0.12, 0.7)], 8, |_, _| 1.0);
                    });
                }
            }
            slab(&mut b, 1.0, 0.0, -0.9, 0.9, 0.55, 0.12, DARK_WOOD);
            windows(&mut b, 1.8, 1.5, 0.6, 1);
        }
        Kind::Quarry => {
            slab(&mut b, -0.9, 0.0, -0.7, 1.4, 1.0, 1.2, DARK_WOOD);
            gable(&mut b, -0.9, 0.98, -0.7, 1.6, 1.4, 0.6, SLATE);
            // A crane and cut blocks.
            cyl(&mut b, 1.1, 0.0, -1.0, 0.1, 0.08, 2.4, DARK_WOOD, 6);
            b.at(t(1.1, 2.3, -1.0), |b| {
                b.color(DARK_WOOD).tube(&[Vec3::ZERO, Vec3::new(-1.1, 0.3, 0.9)], |_| 0.06, 5);
            });
            slab(&mut b, 0.4, 0.0, 1.0, 0.8, 0.5, 0.6, STONE);
            slab(&mut b, 1.3, 0.0, 0.7, 0.6, 0.4, 0.7, [0.52, 0.52, 0.56]);
            slab(&mut b, 0.8, 0.5, 1.0, 0.5, 0.35, 0.4, [0.5, 0.5, 0.54]);
        }
        Kind::IronMine => {
            // Headframe over a shaft.
            slab(&mut b, 0.0, 0.0, 0.7, 2.6, 1.0, 1.6, DARK_STONE);
            for s in [-1.0f32, 1.0] {
                b.at(t(s * 0.5, 0.0, -0.5), |b| {
                    b.color(DARK_WOOD).tube(&[Vec3::new(s * 0.3, 0.0, 0.0), Vec3::new(-s * 0.1, 3.2, 0.0)], |_| 0.09, 5);
                });
            }
            slab(&mut b, 0.0, 3.1, -0.5, 1.0, 0.14, 0.3, IRON);
            cyl(&mut b, 0.0, 3.15, -0.5, 0.0, 0.0, 0.0, IRON, 4);
            b.at(t(0.0, 3.55, -0.5) * Mat4::from_rotation_z(PI * 0.5), |b| {
                b.color(IRON).lathe(&[(0.34, -0.08), (0.34, 0.08)], 12, |_, _| 1.0);
            });
            slab(&mut b, 0.0, 0.0, -0.5, 0.7, 0.2, 0.7, [0.05, 0.03, 0.03]);
            windows(&mut b, 2.6, 1.6, 0.6, 2);
        }
        Kind::Smelter => {
            slab(&mut b, 0.0, 0.0, 0.2, 2.8, 1.4, 2.2, DARK_STONE);
            cyl(&mut b, -0.7, 1.2, -0.2, 0.55, 0.38, 2.6, STONE, 10);
            cyl(&mut b, 0.6, 1.2, -0.2, 0.4, 0.3, 1.8, STONE, 10);
            b.at(t(-0.7, 3.78, -0.2), |b| {
                b.color([0.9, 0.35, 0.1]).lathe(&[(0.34, 0.0), (0.3, 0.06)], 10, |_, _| 1.0);
            });
            bx(&mut b, [0.0, 0.5, 1.32], [0.9, 0.7, 0.1], [2.8, 1.2, 0.4]);
            slab(&mut b, 1.0, 0.0, 1.4, 0.8, 0.4, 0.5, [0.55, 0.38, 0.3]);
        }
        Kind::LumenShaft => {
            slab(&mut b, 0.0, 0.0, 0.0, 3.2, 0.3, 3.2, DARK_STONE);
            for (dx, dz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                b.at(t(dx, 0.3, dz), |b| {
                    b.color(IRON).tube(&[Vec3::ZERO, Vec3::new(-dx * 0.7, 3.8, -dz * 0.7)], |_| 0.08, 5);
                });
            }
            b.at(t(0.0, 3.4, 0.0), |b| {
                b.color(LUMEN).rounded_box(Vec3::new(0.7, 0.9, 0.7), 0.5, 10);
            });
            for k in 0..5 {
                let a = k as f32 * TAU / 5.0;
                b.at(t(a.cos() * 0.55, 0.3, a.sin() * 0.55) * Mat4::from_rotation_z(a.cos() * 0.25) * Mat4::from_rotation_x(a.sin() * 0.25), |b| {
                    b.color(LUMEN).lathe(&[(0.0, 0.0), (0.12, 0.2), (0.1, 0.7 + 0.1 * k as f32), (0.0, 0.95 + 0.1 * k as f32)], 5, |_, _| 1.0);
                });
            }
        }
        Kind::Cellar => {
            b.at(t(0.0, 0.0, 0.0), |b| {
                b.color([0.28, 0.25, 0.2]).blob(Vec3::new(w * 0.42, 1.0, d * 0.4), 14, 8, Some((0.06, 3)));
            });
            door(&mut b, 0.0, d * 0.34, 0.0);
            for (x, z, s) in [(-1.2f32, 0.9f32, 1.0f32), (1.4, 0.8, 0.8), (0.3, 1.1, 0.6), (-0.4, 1.3, 0.7)] {
                cyl(&mut b, x, 0.0, z, 0.03, 0.04, 0.3 * s, [0.8, 0.78, 0.7], 5);
                b.at(t(x, 0.3 * s, z), |b| {
                    b.color([0.7, 0.75, 0.9]).lathe(&[(0.0, 0.0), (0.2 * s, 0.05), (0.14 * s, 0.14), (0.0, 0.18)], 8, |_, _| 1.0);
                });
            }
        }
        Kind::Chandlery => {
            house(&mut b, 2.2, 2.0, 1.2, 0.9, [0.5, 0.42, 0.3], SLATE, 1);
            for (x, z) in [(1.4f32, 0.8f32), (1.4, -0.4)] {
                cyl(&mut b, x, 0.0, z, 0.38, 0.34, 0.7, [0.3, 0.26, 0.2], 10);
                b.at(t(x, 0.7, z), |b| {
                    b.color([0.9, 0.8, 0.5]).lathe(&[(0.0, 0.0), (0.33, 0.0)], 10, |_, _| 1.0);
                });
            }
            for i in 0..4 {
                cyl(&mut b, -1.3 + i as f32 * 0.3, 0.0, 1.5, 0.04, 0.03, 0.5, [0.9, 0.85, 0.6], 5);
            }
        }
        Kind::Foundry => {
            slab(&mut b, 0.0, 0.0, 0.3, 4.8, 2.4, 3.6, DARK_STONE);
            gable(&mut b, 0.0, 2.38, 0.3, 5.1, 3.8, 1.4, [0.2, 0.2, 0.24]);
            cyl(&mut b, -1.6, 2.0, -1.0, 0.5, 0.36, 3.4, STONE, 10);
            cyl(&mut b, -0.5, 2.0, -1.0, 0.4, 0.3, 2.8, STONE, 10);
            bx(&mut b, [0.5, 0.9, 2.14], [2.4, 1.1, 0.12], [2.6, 1.3, 0.5]);
            slab(&mut b, 2.9, 0.0, 1.2, 0.9, 0.6, 1.2, IRON);
            b.at(t(-2.9, 0.4, 1.4), |b| {
                b.color(IRON).blob(Vec3::new(0.55, 0.4, 0.4), 8, 6, None);
            });
        }
        Kind::Storehouse => {
            house(&mut b, 2.8, 2.6, 1.8, 1.4, [0.40, 0.30, 0.20], DARK_WOOD, 0);
            slab(&mut b, -0.9, 0.0, 1.6, 0.6, 0.6, 0.6, WOOD);
            slab(&mut b, 1.0, 0.0, 1.6, 0.5, 0.5, 0.5, WOOD);
            cyl(&mut b, 1.5, 0.0, 1.5, 0.26, 0.26, 0.6, [0.35, 0.22, 0.12], 8);
        }
        Kind::Lamplighter => {
            house(&mut b, 2.6, 2.2, 1.4, 1.1, [0.48, 0.4, 0.28], SLATE, 2);
            // A hanging rack of lamps and a ladder.
            cyl(&mut b, 1.6, 0.0, 1.0, 0.05, 0.05, 2.4, IRON, 6);
            slab(&mut b, 1.3, 2.3, 1.0, 0.7, 0.05, 0.05, IRON);
            for k in 0..3 {
                let k = k as f32;
                slab(&mut b, 1.1 + k * 0.25, 1.9, 1.0, 0.12, 0.2, 0.12, BRASS);
                flame_at(&mut b, 1.1 + k * 0.25, 1.9, 1.0, 0.5);
            }
        }
        Kind::Tavern => {
            house(&mut b, 2.9, 2.5, 1.5, 1.3, [0.46, 0.33, 0.22], TILE_RED, 3);
            // The sign.
            cyl(&mut b, -1.5, 0.0, 1.4, 0.05, 0.05, 2.0, IRON, 6);
            slab(&mut b, -1.5, 1.4, 1.4, 0.8, 0.4, 0.06, [0.25, 0.14, 0.08]);
            bx(&mut b, [-1.5, 1.6, 1.44], [0.4, 0.2, 0.04], WINDOW);
            cyl(&mut b, 1.3, 1.4, -0.4, 0.2, 0.15, 0.7, DARK_STONE, 6);
        }
        Kind::Chapel => {
            slab(&mut b, 0.0, 0.0, 0.0, 2.8, 2.0, 4.6, STONE);
            gable(&mut b, 0.0, 1.98, 0.0, 3.1, 4.8, 1.7, SLATE);
            // Bell gable.
            slab(&mut b, 0.0, 3.4, -2.0, 0.9, 1.1, 0.4, STONE);
            b.at(t(0.0, 4.2, -2.0), |b| {
                b.color(BRASS).lathe(&[(0.0, 0.0), (0.18, 0.1), (0.3, -0.3), (0.34, -0.4)], 10, |_, _| 1.0);
            });
            hip(&mut b, 0.0, 4.5, -2.0, 0.55, 0.7, SLATE);
            for z in [-1.2f32, 0.2, 1.4] {
                bx(&mut b, [1.41, 1.1, z], [0.06, 0.8, 0.34], [2.2, 1.6, 1.1]);
                bx(&mut b, [-1.41, 1.1, z], [0.06, 0.8, 0.34], [2.2, 1.6, 1.1]);
            }
            door(&mut b, 0.0, 2.32, 0.0);
            for x in [-0.4f32, 0.0, 0.4] {
                cyl(&mut b, x, 0.0, 3.0, 0.05, 0.05, 0.4, [0.9, 0.85, 0.7], 5);
                flame_at(&mut b, x, 0.4, 3.0, 0.4);
            }
        }
        Kind::WatchPost => {
            for (dx, dz) in [(-0.35f32, -0.35f32), (0.35, -0.35), (-0.35, 0.35), (0.35, 0.35)] {
                b.at(t(dx, 0.0, dz), |b| {
                    b.color(WOOD).tube(&[Vec3::ZERO, Vec3::new(-dx * 0.3, 2.6, -dz * 0.3)], |_| 0.06, 5);
                });
            }
            slab(&mut b, 0.0, 2.55, 0.0, 1.15, 0.1, 1.15, DARK_WOOD);
            slab(&mut b, 0.0, 2.65, 0.55, 1.0, 0.4, 0.05, WOOD);
            slab(&mut b, 0.0, 2.65, -0.55, 1.0, 0.4, 0.05, WOOD);
            hip(&mut b, 0.0, 3.5, 0.0, 0.75, 0.55, SLATE);
            slab(&mut b, 0.0, 3.0, 0.0, 0.05, 0.5, 0.05, WOOD);
            flame_at(&mut b, 0.4, 2.7, 0.2, 0.6);
        }
        Kind::Searchlight => {
            cyl(&mut b, 0.0, 0.0, 0.0, 0.3, 0.16, 1.8, IRON, 8);
            b.at(t(0.0, 2.1, 0.0) * Mat4::from_rotation_x(-0.5), |b| {
                b.color(IRON).lathe(&[(0.0, -0.4), (0.4, -0.3), (0.42, 0.4)], 12, |_, _| 1.0);
                b.at(t(0.0, 0.4, 0.0), |b| {
                    b.color(LUMEN).lathe(&[(0.0, 0.0), (0.34, 0.0)], 12, |_, _| 1.0);
                });
            });
        }
        Kind::BellTower => {
            slab(&mut b, 0.0, 0.0, 0.0, 2.2, 0.5, 2.2, DARK_STONE);
            for (dx, dz) in [(-0.8f32, -0.8f32), (0.8, -0.8), (-0.8, 0.8), (0.8, 0.8)] {
                slab(&mut b, dx, 0.5, dz, 0.3, 4.2, 0.3, STONE);
            }
            slab(&mut b, 0.0, 4.7, 0.0, 2.0, 0.2, 2.0, STONE);
            b.at(t(0.0, 4.55, 0.0), |b| {
                b.color(BRASS).lathe(&[(0.0, 0.0), (0.22, 0.14), (0.5, -0.7), (0.58, -0.9)], 12, |_, _| 1.0);
            });
            hip(&mut b, 0.0, 4.9, 0.0, 1.2, 1.3, SLATE);
        }
        Kind::RadioMast => {
            slab(&mut b, 0.0, 0.0, 0.0, 0.9, 0.3, 0.9, DARK_STONE);
            lattice_mast(&mut b, 6.2, 0.5, IRON);
            b.at(t(0.0, 6.3, 0.0), |b| {
                b.color(FLAME).lathe(&[(0.0, 0.0), (0.12, 0.1), (0.0, 0.24)], 6, |_, _| 1.0);
            });
        }
        Kind::NamesWall => {
            slab(&mut b, 0.0, 0.0, 0.0, w * 0.95, 2.0, 0.5, STONE);
            slab(&mut b, 0.0, 2.0, 0.0, w * 1.0, 0.18, 0.62, DARK_STONE);
            for i in 0..12 {
                let x = -w * 0.4 + (i % 6) as f32 * w * 0.16;
                let y = 0.6 + (i / 6) as f32 * 0.7;
                bx(&mut b, [x, y, 0.27], [0.28, 0.12, 0.04], [1.7, 1.25, 0.55]);
            }
        }
        Kind::CageLift => {
            slab(&mut b, 0.0, 0.0, 0.0, 5.6, 0.3, 5.6, DARK_STONE);
            for (dx, dz) in [(-2.0f32, -1.6f32), (2.0, -1.6)] {
                b.at(t(dx, 0.3, dz), |b| {
                    b.color(IRON).tube(&[Vec3::ZERO, Vec3::new(-dx * 0.25, 6.0, 0.0)], |_| 0.14, 6);
                });
            }
            slab(&mut b, 0.0, 6.1, -1.6, 2.4, 0.3, 0.5, IRON);
            b.at(t(0.0, 6.4, -1.6) * Mat4::from_rotation_z(PI * 0.5), |b| {
                b.color(IRON).lathe(&[(0.8, -0.15), (0.8, 0.15)], 16, |_, _| 1.0);
            });
            slab(&mut b, 0.0, 1.4, 0.0, 1.8, 0.1, 1.8, DARK_WOOD);
            for (dx, dz) in [(-0.85f32, -0.85f32), (0.85, -0.85), (-0.85, 0.85), (0.85, 0.85)] {
                slab(&mut b, dx, 1.4, dz, 0.07, 1.9, 0.07, IRON);
            }
            slab(&mut b, 0.0, 3.3, 0.0, 1.9, 0.1, 1.9, IRON);
            for (dx, dz) in [(0.0f32, -0.85f32)] {
                slab(&mut b, dx, 3.3, dz, 0.04, 0.0, 0.04, IRON);
            }
            slab(&mut b, 0.0, 0.3, 1.8, 0.8, 0.3, 0.8, [0.3, 0.2, 0.1]);
            bx(&mut b, [0.0, 2.2, 0.0], [0.7, 1.4, 0.7], [0.6, 0.45, 0.3]);
        }
    }
    b.finish()
}

/// Scaffolding for a footprint of `w` x `d` world units.
pub fn scaffold(w: f32, d: f32) -> MeshData {
    let mut b = Builder::new();
    let h = 1.7;
    for (x, z) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        slab(&mut b, x * w * 0.46, 0.0, z * d * 0.46, 0.09, h, 0.09, WOOD);
    }
    for y in [0.55f32, 1.1, 1.65] {
        slab(&mut b, 0.0, y, d * 0.46, w * 0.92, 0.05, 0.06, DARK_WOOD);
        slab(&mut b, 0.0, y, -d * 0.46, w * 0.92, 0.05, 0.06, DARK_WOOD);
        slab(&mut b, w * 0.46, y, 0.0, 0.06, 0.05, d * 0.92, DARK_WOOD);
        slab(&mut b, -w * 0.46, y, 0.0, 0.06, 0.05, d * 0.92, DARK_WOOD);
    }
    slab(&mut b, 0.0, 0.0, 0.0, w * 0.5, 0.18, d * 0.5, [0.3, 0.26, 0.2]);
    b.finish()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Model {
    Tree0,
    Tree1,
    Tree2,
    Stump,
    Rock0,
    Rock1,
    Rock2,
    Ruin0,
    Ruin1,
    Ruin2,
    OreRock0,
    OreRock1,
    Crystal0,
    Crystal1,
    Spire0,
    Spire1,
    Pawn,
    PawnHead,
    PawnLamp,
    Walker,
    Crawler,
    Shrieker,
    Hulk,
    Eyes,
    EyesBig,
    Flame,
    Ring,
    Cube,
    Arrow,
    Fissure,
    ThroatRim,
    Tag,
    Beam,
}

pub const MODELS: [Model; 33] = [
    Model::Tree0,
    Model::Tree1,
    Model::Tree2,
    Model::Stump,
    Model::Rock0,
    Model::Rock1,
    Model::Rock2,
    Model::Ruin0,
    Model::Ruin1,
    Model::Ruin2,
    Model::OreRock0,
    Model::OreRock1,
    Model::Crystal0,
    Model::Crystal1,
    Model::Spire0,
    Model::Spire1,
    Model::Pawn,
    Model::PawnHead,
    Model::PawnLamp,
    Model::Walker,
    Model::Crawler,
    Model::Shrieker,
    Model::Hulk,
    Model::Eyes,
    Model::EyesBig,
    Model::Flame,
    Model::Ring,
    Model::Cube,
    Model::Arrow,
    Model::Fissure,
    Model::ThroatRim,
    Model::Tag,
    Model::Beam,
];

impl Model {
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn mesh(self) -> MeshData {
        match self {
            Model::Tree0 => tree(11, 1.0),
            Model::Tree1 => tree(23, 0.85),
            Model::Tree2 => tree(37, 1.15),
            Model::Stump => stump(),
            Model::Rock0 => rock(5, 1.0),
            Model::Rock1 => rock(17, 0.7),
            Model::Rock2 => rock(29, 1.3),
            Model::Ruin0 => ruin(1),
            Model::Ruin1 => ruin(2),
            Model::Ruin2 => ruin(3),
            Model::OreRock0 => ore_rock(7),
            Model::OreRock1 => ore_rock(19),
            Model::Crystal0 => crystals(3),
            Model::Crystal1 => crystals(9),
            Model::Spire0 => spire(2, 1.0),
            Model::Spire1 => spire(8, 1.5),
            Model::Pawn => pawn(),
            Model::PawnHead => pawn_head(),
            Model::PawnLamp => pawn_lamp(),
            Model::Walker => walker(),
            Model::Crawler => crawler(),
            Model::Shrieker => shrieker(),
            Model::Hulk => hulk(),
            Model::Eyes => eyes(0.07, 0.17, 1.55),
            Model::EyesBig => eyes(0.1, 0.3, 2.9),
            Model::Flame => {
                let mut b = Builder::new();
                flame_at(&mut b, 0.0, 0.0, 0.0, 1.0);
                b.finish()
            }
            Model::Ring => ring(),
            Model::Cube => {
                let mut b = Builder::new();
                slab(&mut b, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, [1.0, 1.0, 1.0]);
                b.finish()
            }
            Model::Arrow => {
                let mut b = Builder::new();
                b.color([1.0, 1.0, 1.0]).lathe(&[(0.0, 0.0), (0.4, 0.6), (0.14, 0.6), (0.14, 1.4), (0.0, 1.4)], 4, |_, _| 1.0);
                b.finish()
            }
            Model::Fissure => fissure(),
            Model::ThroatRim => throat_rim(),
            Model::Tag => {
                let mut b = Builder::new();
                b.color(BRASS).lathe(&[(0.0, 0.0), (0.14, 0.0), (0.14, 0.03), (0.0, 0.03)], 8, |_, _| 1.0);
                b.finish()
            }
            Model::Beam => {
                let mut b = Builder::new();
                b.color([1.0, 1.0, 1.0]).lathe(&[(0.0, 0.0), (0.12, 0.0), (0.5, 1.0), (0.0, 1.0)], 8, |_, _| 1.0);
                b.finish()
            }
        }
    }
}

fn tree(seed: u32, s: f32) -> MeshData {
    let mut b = Builder::new();
    let trunk = [0.27, 0.19, 0.12];
    cyl(&mut b, 0.0, 0.0, 0.0, 0.2 * s, 0.1 * s, 1.5 * s, trunk, 7);
    // Tiers of dark needles, each tier a jagged skirt.
    let tiers = 4;
    for i in 0..tiers {
        let f = i as f32 / tiers as f32;
        let r = (1.0 - f * 0.75) * 0.95 * s;
        let y = (0.7 + f * 2.3) * s;
        let col = [0.07 + 0.03 * f, 0.19 + 0.05 * f, 0.13 + 0.03 * f];
        b.at(t(0.0, y, 0.0) * ry(i as f32 * 0.9 + seed as f32), |b| {
            b.flat(true).color(col).lathe(&[(r, 0.0), (r * 0.55, 0.45 * s), (0.0, 1.05 * s)], 7, move |a, _| 0.85 + 0.3 * vnoise(Vec3::new(a * 1.7, 0.0, seed as f32), seed));
            b.flat(false);
        });
    }
    b.finish()
}

fn stump() -> MeshData {
    let mut b = Builder::new();
    cyl(&mut b, 0.0, 0.0, 0.0, 0.22, 0.17, 0.32, [0.30, 0.21, 0.13], 7);
    b.finish()
}

fn rock(seed: u32, s: f32) -> MeshData {
    let mut b = Builder::new();
    b.at(t(0.0, 0.2 * s, 0.0), |b| {
        b.flat(true).paint(move |p| {
            let k = 0.85 + 0.25 * vnoise(p * 3.0, seed);
            [0.40 * k, 0.40 * k, 0.45 * k]
        }).blob(Vec3::new(0.7 * s, 0.5 * s, 0.6 * s), 7, 5, Some((0.28, seed)));
        b.flat(false);
    });
    b.finish()
}

fn ore_rock(seed: u32) -> MeshData {
    let mut b = Builder::new();
    b.at(t(0.0, 0.25, 0.0), |b| {
        b.flat(true).paint(move |p| {
            let vein = (vnoise(p * 4.0, seed) > 0.62) as i32 as f32;
            [0.30 + 0.28 * vein, 0.28 + 0.12 * vein, 0.30 + 0.05 * vein]
        }).blob(Vec3::new(0.75, 0.6, 0.7), 8, 6, Some((0.3, seed)));
        b.flat(false);
    });
    b.finish()
}

fn crystals(seed: u32) -> MeshData {
    let mut b = Builder::new();
    for k in 0..6 {
        let a = hash2(k, seed as i32, 3) * TAU;
        let r = 0.1 + hash2(k, seed as i32, 4) * 0.6;
        let h = 0.5 + hash2(k, seed as i32, 5) * 1.1;
        let lean = (hash2(k, seed as i32, 6) - 0.5) * 0.7;
        b.at(t(a.cos() * r, 0.0, a.sin() * r) * Mat4::from_rotation_z(lean) * Mat4::from_rotation_x(lean * 0.6), |b| {
            b.flat(true).color(LUMEN).lathe(&[(0.0, 0.0), (0.16, 0.1), (0.13, h * 0.7), (0.0, h)], 5, |_, _| 1.0);
            b.flat(false);
        });
    }
    b.finish()
}

fn spire(seed: u32, s: f32) -> MeshData {
    let mut b = Builder::new();
    b.flat(true).paint(move |p| {
        let k = 0.8 + 0.3 * vnoise(p * 2.0, seed);
        [0.26 * k, 0.27 * k, 0.32 * k]
    }).lathe(&[(1.0 * s, 0.0), (0.7 * s, 2.2 * s), (0.3 * s, 4.0 * s), (0.0, 5.0 * s)], 6, move |a, v| 0.8 + 0.4 * vnoise(Vec3::new(a * 1.3, v * 3.0, 0.0), seed));
    b.finish()
}

fn ruin(seed: u32) -> MeshData {
    let mut b = Builder::new();
    let col = [0.34, 0.31, 0.29];
    // Three broken wall stubs and rubble.
    for k in 0..3 {
        let a = hash2(k, seed as i32, 11) * PI;
        let len = 0.9 + hash2(k, seed as i32, 12) * 0.9;
        let h = 0.4 + hash2(k, seed as i32, 13) * 1.0;
        let (x, z) = ((hash2(k, seed as i32, 14) - 0.5) * 1.1, (hash2(k, seed as i32, 15) - 0.5) * 1.1);
        b.at(t(x, 0.0, z) * ry(a), |b| {
            b.flat(true).color(col).rounded_box(Vec3::new(len, h * 2.0, 0.28), 0.25, 5);
            b.flat(false);
        });
    }
    for k in 0..4 {
        let (x, z) = ((hash2(k, seed as i32, 21) - 0.5) * 1.8, (hash2(k, seed as i32, 22) - 0.5) * 1.8);
        b.at(t(x, 0.06, z), |b| {
            b.flat(true).color([0.30, 0.28, 0.27]).blob(Vec3::new(0.2, 0.12, 0.18), 5, 4, Some((0.3, k as u32)));
            b.flat(false);
        });
    }
    b.finish()
}

fn pawn() -> MeshData {
    let mut b = Builder::new();
    b.color([1.0, 1.0, 1.0]).lathe(&[(0.0, 0.0), (0.2, 0.02), (0.15, 0.5), (0.1, 0.7), (0.0, 0.72)], 8, |_, _| 1.0);
    b.at(t(0.0, 0.42, 0.0) * Mat4::from_rotation_z(0.0), |b| {
        b.color([0.7, 0.7, 0.7]).lathe(&[(0.16, 0.0), (0.17, 0.05)], 8, |_, _| 1.0);
    });
    b.finish()
}

fn pawn_head() -> MeshData {
    let mut b = Builder::new();
    b.at(t(0.0, 0.8, 0.0), |b| {
        b.color([0.78, 0.62, 0.5]).blob(Vec3::new(0.1, 0.11, 0.1), 8, 6, None);
    });
    b.at(t(0.0, 0.88, 0.0), |b| {
        b.color([0.16, 0.14, 0.15]).lathe(&[(0.14, 0.0), (0.1, 0.07), (0.0, 0.1)], 8, |_, _| 1.0);
    });
    b.finish()
}

fn pawn_lamp() -> MeshData {
    let mut b = Builder::new();
    b.at(t(0.24, 0.5, 0.0), |b| {
        b.color(BRASS).lathe(&[(0.0, 0.0), (0.05, 0.02), (0.05, 0.12), (0.0, 0.14)], 6, |_, _| 1.0);
        flame_at(b, 0.0, 0.05, 0.0, 0.3);
    });
    b.finish()
}

fn walker() -> MeshData {
    // Tall, thin, hooded; arms too long; no face.
    let mut b = Builder::new();
    let ink = [0.035, 0.03, 0.05];
    b.at(t(0.0, 0.0, 0.0), |b| {
        b.color(ink).lathe(&[(0.0, 0.0), (0.38, 0.0), (0.27, 0.8), (0.2, 1.4), (0.14, 1.9), (0.0, 1.98)], 9, |a, v| 1.0 + 0.12 * (a * 3.0 + v * 6.0).sin() * (1.0 - v));
    });
    for s in [-1.0f32, 1.0] {
        b.at(t(s * 0.24, 1.6, 0.0), |b| {
            b.color(ink).tube(&[Vec3::ZERO, Vec3::new(s * 0.14, -0.7, 0.2), Vec3::new(s * 0.1, -1.3, 0.28)], |u| 0.07 * (1.0 - u * 0.5), 5);
        });
    }
    b.finish()
}

fn crawler() -> MeshData {
    let mut b = Builder::new();
    let ink = [0.04, 0.03, 0.05];
    b.at(t(0.0, 0.28, 0.0), |b| {
        b.color(ink).blob(Vec3::new(0.34, 0.2, 0.5), 8, 6, Some((0.1, 4)));
    });
    for k in 0..6 {
        let a = (k as f32 / 6.0) * TAU;
        b.at(t(a.cos() * 0.25, 0.3, a.sin() * 0.35), |b| {
            b.color(ink).tube(&[Vec3::ZERO, Vec3::new(a.cos() * 0.45, 0.2, a.sin() * 0.45), Vec3::new(a.cos() * 0.75, -0.28, a.sin() * 0.75)], |_| 0.04, 4);
        });
    }
    b.finish()
}

fn shrieker() -> MeshData {
    let mut b = Builder::new();
    let ink = [0.05, 0.03, 0.07];
    b.at(t(0.0, 1.0, 0.0), |b| {
        b.color(ink).blob(Vec3::new(0.55, 0.75, 0.5), 10, 8, Some((0.12, 6)));
    });
    // A torn cloth skirt that sways.
    b.at(t(0.0, 0.0, 0.0), |b| {
        b.color(ink).cloth(10, 6, |u, v| {
            let a = u * TAU;
            let r = 0.4 + 0.35 * v + 0.12 * (a * 5.0).sin() * v;
            Vec3::new(a.cos() * r, 0.8 * (1.0 - v) + 0.05, a.sin() * r)
        });
    });
    b.at(t(0.0, 1.1, 0.45), |b| {
        b.color([0.0, 0.0, 0.0]).blob(Vec3::new(0.16, 0.26, 0.08), 8, 6, None);
    });
    b.finish()
}

fn hulk() -> MeshData {
    let mut b = Builder::new();
    let ink = [0.04, 0.035, 0.05];
    b.at(t(0.0, 1.3, 0.0), |b| {
        b.color(ink).blob(Vec3::new(1.0, 1.2, 0.8), 10, 8, Some((0.16, 2)));
    });
    b.at(t(0.0, 2.5, 0.1), |b| {
        b.color(ink).blob(Vec3::new(0.45, 0.4, 0.4), 8, 6, Some((0.1, 5)));
    });
    for s in [-1.0f32, 1.0] {
        b.at(t(s * 0.95, 2.0, 0.0), |b| {
            b.color(ink).tube(&[Vec3::ZERO, Vec3::new(s * 0.3, -1.0, 0.3), Vec3::new(s * 0.2, -1.9, 0.6)], |u| 0.22 * (1.0 - u * 0.4), 6);
        });
        b.at(t(s * 0.45, 0.0, 0.0), |b| {
            b.color(ink).lathe(&[(0.3, 0.0), (0.22, 0.7)], 6, |_, _| 1.0);
        });
    }
    b.finish()
}

fn eyes(r: f32, gap: f32, glow: f32) -> MeshData {
    let mut b = Builder::new();
    for s in [-1.0f32, 1.0] {
        b.at(t(s * gap, 0.0, 0.0), |b| {
            b.color([EYE[0] * glow / 1.55, EYE[1] * glow / 1.55, EYE[2] * glow / 1.55]).blob(Vec3::new(r, r * 1.6, r * 0.7), 6, 5, None);
        });
    }
    b.finish()
}

fn ring() -> MeshData {
    // A flat annulus of radius 1 (outer) in the xz plane, thin.
    let mut b = Builder::new();
    b.color([1.0, 1.0, 1.0]).lathe(&[(0.985, 0.0), (1.0, 0.0), (1.0, 0.02), (0.985, 0.02)], 48, |_, _| 1.0);
    b.finish()
}

fn fissure() -> MeshData {
    let mut b = Builder::new();
    // A black maw with a lip of broken stone and a pale seep of light.
    b.at(t(0.0, 0.03, 0.0), |b| {
        b.color([0.0, 0.0, 0.0]).lathe(&[(0.0, 0.0), (0.9, 0.0)], 12, |a, _| 1.0 + 0.3 * (a * 3.0).sin());
    });
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU;
        b.at(t(a.cos() * 1.0, 0.0, a.sin() * 1.0) * ry(-a), |b| {
            b.flat(true).color([0.2, 0.2, 0.25]).rounded_box(Vec3::new(0.5, 0.5 + 0.3 * (k % 3) as f32, 0.28), 0.3, 5);
            b.flat(false);
        });
    }
    b.at(t(0.0, 0.06, 0.0), |b| {
        b.color([0.5, 0.9, 1.2]).lathe(&[(0.0, 0.0), (0.25, 0.0)], 8, |_, _| 1.0);
    });
    b.finish()
}

fn throat_rim() -> MeshData {
    // The mouth of the great shaft: a ring wall (r ~ 5.4), iron rails, a cold light in the depths.
    let mut b = Builder::new();
    let r = 5.4;
    for k in 0..28 {
        let a = k as f32 / 28.0 * TAU;
        let h = 0.5 + 0.4 * hash2(k, 2, 77);
        b.at(t(a.cos() * r, 0.0, a.sin() * r) * ry(-a), |b| {
            b.flat(true).color([0.24, 0.24, 0.28]).rounded_box(Vec3::new(0.9, h * 2.0, 0.7), 0.25, 5);
            b.flat(false);
        });
    }
    b.at(t(0.0, -2.4, 0.0), |b| {
        b.color([0.8, 1.6, 2.0]).lathe(&[(0.0, 0.0), (3.2, 0.0)], 20, |_, _| 1.0);
    });
    b.finish()
}

/// One landmark: sized to sit on a 3x3-tile pad.
pub fn landmark(kind: LandmarkKind) -> MeshData {
    let mut b = Builder::new();
    match kind {
        LandmarkKind::CompanyOffice => {
            slab(&mut b, 0.0, 0.0, 0.0, 3.6, 2.2, 2.6, [0.38, 0.35, 0.34]);
            gable(&mut b, 0.0, 2.18, 0.0, 3.9, 2.9, 1.2, SLATE);
            windows(&mut b, 3.6, 2.6, 1.2, 3);
            slab(&mut b, 1.9, 0.0, 1.3, 0.3, 1.8, 0.3, DARK_STONE);
            slab(&mut b, -0.4, 0.4, 1.4, 1.2, 0.8, 0.1, [0.15, 0.1, 0.05]);
            bx(&mut b, [0.0, 1.9, 1.35], [1.8, 0.3, 0.06], BRASS);
        }
        LandmarkKind::PellowHouse => {
            house(&mut b, 2.6, 2.2, 1.4, 1.1, [0.30, 0.34, 0.45], [0.2, 0.18, 0.2], 1);
            slab(&mut b, -0.7, 0.0, 1.5, 0.3, 0.2, 0.2, [0.15, 0.1, 0.08]);
            slab(&mut b, -0.4, 0.0, 1.5, 0.3, 0.2, 0.2, [0.15, 0.1, 0.08]);
        }
        LandmarkKind::ChapelRuin => {
            slab(&mut b, -1.1, 0.0, 0.0, 0.4, 2.0, 3.4, STONE);
            slab(&mut b, 1.1, 0.0, 0.0, 0.4, 1.2, 3.4, STONE);
            slab(&mut b, 0.0, 0.0, -1.7, 2.4, 2.6, 0.4, STONE);
            for z in [-0.6f32, 0.4, 1.2] {
                slab(&mut b, 0.0, 0.0, z, 1.4, 0.4, 0.3, DARK_WOOD);
            }
            cyl(&mut b, 0.0, 0.0, 1.9, 0.05, 0.05, 0.4, [0.9, 0.85, 0.7], 5);
            flame_at(&mut b, 0.0, 0.4, 1.9, 0.4);
        }
        LandmarkKind::OldMast => {
            lattice_mast(&mut b, 4.2, 0.55, [0.35, 0.33, 0.3]);
            slab(&mut b, 0.0, 0.0, 0.0, 1.1, 0.35, 1.1, DARK_STONE);
            b.at(t(0.5, 4.0, 0.0) * Mat4::from_rotation_z(-1.1), |b| {
                b.color([0.35, 0.33, 0.3]).tube(&[Vec3::ZERO, Vec3::new(0.0, 1.8, 0.0)], |_| 0.05, 4);
            });
        }
        LandmarkKind::CageHead => {
            for s in [-1.0f32, 1.0] {
                b.at(t(s * 1.4, 0.0, 0.0), |b| {
                    b.color(IRON).tube(&[Vec3::new(s * 0.2, 0.0, 0.0), Vec3::new(-s * 0.3, 5.0, 0.0)], |_| 0.14, 6);
                });
            }
            b.at(t(0.0, 5.0, 0.0) * Mat4::from_rotation_z(PI * 0.5), |b| {
                b.color(IRON).lathe(&[(0.9, -0.12), (0.9, 0.12)], 16, |_, _| 1.0);
            });
            slab(&mut b, 0.0, 0.0, 0.0, 3.0, 0.3, 2.2, DARK_STONE);
        }
        LandmarkKind::RailTunnel => {
            slab(&mut b, -1.6, 0.0, 0.0, 1.2, 3.6, 2.6, STONE);
            slab(&mut b, 1.6, 0.0, 0.0, 1.2, 3.6, 2.6, STONE);
            slab(&mut b, 0.0, 3.0, 0.0, 4.4, 1.0, 2.6, STONE);
            slab(&mut b, 0.0, 0.0, 0.0, 2.0, 2.9, 0.4, [0.0, 0.0, 0.0]);
            for i in 0..3 {
                slab(&mut b, 0.0, 0.02, 1.2 + i as f32 * 0.8, 1.6, 0.06, 0.12, DARK_WOOD);
            }
        }
        LandmarkKind::SchoolBell => {
            house(&mut b, 3.0, 2.2, 1.3, 1.0, [0.5, 0.44, 0.34], SLATE, 3);
            cyl(&mut b, 1.9, 0.0, 1.2, 0.07, 0.07, 2.6, WOOD, 6);
            b.at(t(1.9, 2.4, 1.2), |b| {
                b.color(BRASS).lathe(&[(0.0, 0.0), (0.12, 0.08), (0.24, -0.3), (0.27, -0.36)], 8, |_, _| 1.0);
            });
        }
        LandmarkKind::Gallows => {
            for s in [-1.0f32, 1.0] {
                b.at(t(s * 1.2, 0.0, 0.0), |b| {
                    b.color(IRON).tube(&[Vec3::new(s * 0.4, 0.0, 0.0), Vec3::new(-s * 0.1, 4.8, 0.0)], |_| 0.12, 5);
                });
            }
            slab(&mut b, 0.0, 4.7, 0.0, 2.2, 0.16, 0.3, IRON);
            b.at(t(0.0, 4.2, 0.0), |b| {
                b.color(IRON).tube(&[Vec3::ZERO, Vec3::new(0.0, -3.8, 0.0)], |_| 0.02, 4);
            });
        }
        LandmarkKind::Shrine => {
            slab(&mut b, 0.0, 0.0, 0.0, 1.8, 0.7, 0.8, STONE);
            for i in 0..5 {
                let x = -0.7 + i as f32 * 0.35;
                cyl(&mut b, x, 0.7, 0.0, 0.08, 0.07, 0.16, [0.6, 0.6, 0.62], 6);
                flame_at(&mut b, x, 0.86, 0.0, 0.3);
            }
            cyl(&mut b, 0.0, 0.7, -0.2, 0.06, 0.06, 1.1, WOOD, 5);
        }
        LandmarkKind::Cemetery => {
            for i in 0..6 {
                let x = -2.0 + (i % 3) as f32 * 1.5;
                let z = -1.0 + (i / 3) as f32 * 2.0;
                slab(&mut b, x, 0.0, z, 0.5, 0.8 + 0.2 * (i % 2) as f32, 0.14, STONE);
                bx(&mut b, [x, 0.7, z + 0.1], [0.12, 0.1, 0.04], BRASS);
            }
        }
    }
    b.finish()
}

/// Bake `m` into `out`, transformed.
pub fn bake(out: &mut MeshData, m: &MeshData, xf: &Mat4) {
    let base = out.vertices.len() as u32;
    let nm = dust_engine::glam::Mat3::from_mat4(*xf).inverse().transpose();
    for v in &m.vertices {
        let p = xf.transform_point3(Vec3::from(v.position));
        let n = (nm * Vec3::from(v.normal)).normalize_or_zero();
        out.vertices.push(Vertex { position: p.to_array(), normal: n.to_array(), uv: v.uv, color: v.color });
    }
    out.indices.extend(m.indices.iter().map(|i| i + base));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defs::ALL_KINDS;

    fn ok(m: &MeshData, name: &str) {
        assert!(!m.vertices.is_empty() && !m.indices.is_empty(), "{name} is empty");
        assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()), "{name} index out of range");
        for v in &m.vertices {
            assert!(v.position.iter().all(|c| c.is_finite()) && v.normal.iter().all(|c| c.is_finite()), "{name} has NaN");
        }
    }

    #[test]
    fn every_building_builds() {
        for k in ALL_KINDS {
            let m = building(k);
            ok(&m, &format!("{k:?}"));
            assert!(m.indices.len() / 3 < 20_000, "{k:?} is too heavy");
        }
    }

    #[test]
    fn every_model_and_landmark_builds() {
        for m in MODELS {
            assert_eq!(MODELS[m.index()], m);
            ok(&m.mesh(), &format!("{m:?}"));
        }
        for l in [LandmarkKind::CompanyOffice, LandmarkKind::PellowHouse, LandmarkKind::ChapelRuin, LandmarkKind::OldMast, LandmarkKind::CageHead, LandmarkKind::RailTunnel, LandmarkKind::SchoolBell, LandmarkKind::Gallows, LandmarkKind::Shrine, LandmarkKind::Cemetery] {
            ok(&landmark(l), &format!("{l:?}"));
        }
        ok(&scaffold(4.0, 4.0), "scaffold");
    }

    #[test]
    fn bake_offsets_indices() {
        let mut out = MeshData { vertices: vec![], indices: vec![] };
        let m = Model::Rock0.mesh();
        bake(&mut out, &m, &Mat4::IDENTITY);
        bake(&mut out, &m, &Mat4::from_translation(Vec3::X * 5.0));
        assert_eq!(out.vertices.len(), m.vertices.len() * 2);
        assert!(out.indices.iter().all(|&i| (i as usize) < out.vertices.len()));
    }
}
