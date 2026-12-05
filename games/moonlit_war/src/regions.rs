//! The regions of the dream. Each one is a stretch of valley with its own
//! giant weapon to cross, three echoes to hear, one companion's ability that
//! bridges a gap, and a gate on to the next. `terrain` and `build` are the
//! only two things a new region has to provide.

use dust_engine::glam::{Quat, Vec2, Vec3};
use dust_engine::lod::Landmark;
use dust_engine::terrain::fbm;

use crate::world::{part, rot_z, smooth, Aabb, EchoSite, FarLandmark, Obstacle, Part, Prop, Shape, Span, World, CAMP, SWORD};

/// Regions that exist so far (the story plans five).
pub const REGION_COUNT: usize = 5;

pub struct RegionInfo {
    pub name: &'static str,
    pub subtitle: &'static str,
    /// Fog colour on night 0.
    pub fog: [f32; 3],
}

pub const INFO: [RegionInfo; 5] = [
    RegionInfo { name: "The Riverblade", subtitle: "A sword laid across a dry river", fog: [0.032, 0.048, 0.092] },
    RegionInfo { name: "Spearhold", subtitle: "A spear that pins the mountain", fog: [0.050, 0.040, 0.075] },
    RegionInfo { name: "The Bolt Market", subtitle: "Where the dead trade what they remember", fog: [0.055, 0.045, 0.050] },
    RegionInfo { name: "The Shield Lake", subtitle: "A second moon in a ring of steel", fog: [0.030, 0.055, 0.075] },
    RegionInfo { name: "The Crown Field", subtitle: "Where the moon sets", fog: [0.045, 0.035, 0.060] },
];

pub fn terrain(region: usize, x: f32, z: f32) -> f32 {
    match region {
        1 => terrain_spearhold(x, z),
        2 => terrain_market(x, z),
        3 => terrain_lake(x, z),
        4 => terrain_crown(x, z),
        _ => crate::world::terrain_height_r0(x, z),
    }
}

/// True where scatter must not place trees and rocks.
pub fn keep_clear(region: usize, x: f32, z: f32) -> bool {
    match region {
        1 => (-92.0..-28.0).contains(&z) || ((x - SPX).abs() < 14.0 && z < -20.0) || Vec2::new(x - SPX, z - KEEP_Z).length() < 46.0,
        2 => (x.abs() < 60.0 && z < -6.0) || (z + BOLT_Z).abs() < 14.0,
        3 => z < -30.0 && z > -195.0,
        4 => x.abs() < 70.0 && z < -60.0 && z > -210.0,
        _ => false,
    }
}

pub fn build(w: &mut World) {
    match w.region {
        1 => build_spearhold(w),
        2 => build_market(w),
        3 => build_lake(w),
        4 => build_crown(w),
        _ => build_riverblade(w),
    }
    build_far(w);
}

// ---------------------------------------------------------------- region 0

fn build_riverblade(w: &mut World) {
    w.build_sword();
    w.echoes = vec![
        EchoSite { pos: SWORD + Vec3::new(104.0, 0.0, -19.0), radius: 11.0 },
        EchoSite { pos: SWORD + Vec3::new(60.0, 5.0, 0.0), radius: 9.0 },
        EchoSite { pos: SWORD + Vec3::new(160.0, 9.0, 0.0), radius: 8.0 },
    ];
    // Five ghost slabs climbing from the blade (y 5) to the shard (y 9), 0.8 apart.
    let slabs = (0..5)
        .map(|k| {
            let x0 = SWORD.x + 128.0 + k as f32 * 2.4;
            Aabb { min: Vec3::new(x0, 0.0, SWORD.z - 3.0), max: Vec3::new(x0 + 2.4, 5.8 + k as f32 * 0.8, SWORD.z + 3.0) }
        })
        .collect();
    w.spans = vec![Span { bit: 1, ledge: SWORD + Vec3::new(128.0, 5.0, 0.0), radius: 14.0, slabs, who: 0, color: [1.0, 0.72, 0.4], verb: "Light the path" }];
    let gx = SWORD.x + 215.0;
    w.gate = Vec3::new(gx, w.map.height_at(gx, SWORD.z), SWORD.z);
    w.landmark_line = vec![(Vec2::new(SWORD.x - 32.0, SWORD.z), Vec2::new(SWORD.x + 168.0, SWORD.z))];
    w.fall_y = -60.0;
}

// ---------------------------------------------------------------- region 1

/// X of the spear's shaft; it runs north (towards -Z) across the ravine.
pub const SPX: f32 = 30.0;
const RAVINE_Z: f32 = -60.0;
const KEEP_Z: f32 = -135.0;
const SHAFT_TOP: f32 = 3.0;

fn terrain_spearhold(x: f32, z: f32) -> f32 {
    let n = fbm(x * 0.013, z * 0.013, 4, 17);
    let mut hills = (n - 0.4) * 38.0;
    let camp_d = Vec2::new(x, z).distance(Vec2::new(CAMP.x, CAMP.z));
    let flat_camp = smooth(16.0, 50.0, camp_d);
    // The approach, the shaft and the keep road are level so the walk reads cleanly.
    let axis = (1.0 - smooth(14.0, 44.0, (x - SPX).abs())) * smooth(0.0, -30.0, z);
    let keep_flat = smooth(30.0, 60.0, Vec2::new(x - SPX, z - KEEP_Z).length());
    hills *= flat_camp.min(1.0 - axis).min(keep_flat);
    let edge = smooth(150.0, 245.0, x.abs().max(z.abs()));
    let mount = edge * (50.0 + 90.0 * fbm(x * 0.02, z * 0.02, 3, 21)) * (1.0 - axis);
    // The ravine the spear lies across.
    let ravine = -(22.0 + 200.0 * edge) * (1.0 - smooth(14.0, 26.0, (z - RAVINE_Z).abs()));
    // The keep stands on a low rise.
    let rise = 3.0 * (-(Vec2::new(x - SPX, z - KEEP_Z).length() / 36.0).powi(2)).exp();
    hills + mount + ravine + rise
}

fn build_spearhold(w: &mut World) {
    let id = Quat::IDENTITY;
    let wood = [0.17, 0.12, 0.10];
    let iron = [0.20, 0.22, 0.29];
    let mut parts: Vec<Part> = Vec::new();
    let quarter = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    // Shaft sections along -Z; each is walkable at SHAFT_TOP.
    let sections = [(-34.0f32, -58.0f32), (-74.0, -150.0)];
    for (z0, z1) in sections {
        let len = (z0 - z1).abs();
        let zc = (z0 + z1) * 0.5;
        parts.push(part(Shape::Cylinder, Vec3::new(SPX, SHAFT_TOP - 3.0, zc), quarter, Vec3::new(6.0, len, 6.0), wood, 0.0));
        w.platforms.push(Aabb { min: Vec3::new(SPX - 3.0, 0.0, z1), max: Vec3::new(SPX + 3.0, SHAFT_TOP, z0) });
        // Iron bindings every twelve units.
        let mut z = z0 - 5.0;
        while z > z1 + 2.0 {
            parts.push(part(Shape::Cylinder, Vec3::new(SPX, SHAFT_TOP - 3.0, z), quarter, Vec3::new(6.5, 1.1, 6.5), iron, 0.0));
            z -= 12.0;
        }
        // Splintered ends where the shaft broke.
        for zz in [z0, z1] {
            if (zz + 58.0).abs() < 0.1 || (zz + 74.0).abs() < 0.1 {
                let dir = if zz > -66.0 { -1.0 } else { 1.0 };
                for k in 0..4 {
                    let dx = (k as f32 - 1.5) * 1.4;
                    parts.push(part(Shape::Cone, Vec3::new(SPX + dx, SHAFT_TOP - 3.0 + (k % 2) as f32, zz + dir * 1.2), Quat::from_rotation_x(-dir * std::f32::consts::FRAC_PI_2), Vec3::new(1.0, 3.0 + k as f32 * 0.6, 1.0), wood, 0.0));
                }
            }
        }
    }
    // Steps from the south rim up onto the shaft: four risers of 0.75.
    for k in 1..=4 {
        let depth = 2.0 * (5 - k) as f32;
        let top = 0.75 * k as f32;
        w.platforms.push(Aabb { min: Vec3::new(SPX - 3.0, 0.0, -34.0), max: Vec3::new(SPX + 3.0, top, -34.0 + depth) });
        parts.push(part(Shape::Cube, Vec3::new(SPX, top * 0.5, -34.0 + depth * 0.5), id, Vec3::new(6.0, top, depth), [0.22, 0.2, 0.2], 0.0));
    }
    // The spearhead: a leaf of iron lying along the keep, tip to the north.
    let head_z = -176.0;
    parts.push(part(Shape::Cone, Vec3::new(SPX, SHAFT_TOP - 1.0, head_z), Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2), Vec3::new(13.0, 46.0, 3.0), [0.26, 0.29, 0.38], 0.0));
    parts.push(part(Shape::Cube, Vec3::new(SPX, SHAFT_TOP - 1.4, head_z + 18.0), id, Vec3::new(8.0, 2.0, 14.0), iron, 0.0));
    w.props.push(Prop { pos: Vec3::ZERO, parts, cull: 99999.0 });
    // The keep: broken wall ring with braziers.
    let mut keep = Vec::new();
    let stone = [0.16, 0.16, 0.2];
    for i in 0..14 {
        let a = i as f32 / 14.0 * std::f32::consts::TAU;
        if (a - std::f32::consts::FRAC_PI_2).abs() < 0.45 || (a - 4.71).abs() < 0.45 {
            continue; // gaps where the shaft passes
        }
        let (x, z) = (SPX + a.cos() * 40.0, KEEP_Z + a.sin() * 40.0);
        let y = w.map.height_at(x, z);
        let h = 6.0 + (i % 4) as f32 * 2.2;
        keep.push(part(Shape::Cube, Vec3::new(x, y + h * 0.5, z), Quat::from_rotation_y(-a), Vec3::new(10.0, h, 3.0), stone, 0.0));
        w.obstacles.push(Obstacle { x, z, r: 4.5 });
        if i % 3 == 0 {
            keep.push(part(Shape::Cylinder, Vec3::new(x, y + h + 0.6, z), id, Vec3::new(1.4, 1.2, 1.4), [0.1, 0.1, 0.12], 0.0));
            keep.push(part(Shape::Sphere, Vec3::new(x, y + h + 1.6, z), id, Vec3::splat(0.9), [1.0, 0.6, 0.25], 2.4));
        }
    }
    w.props.push(Prop { pos: Vec3::ZERO, parts: keep, cull: 520.0 });
    // Broken spears stuck in the ground along both rims.
    let mut sticks = Vec::new();
    for i in 0..22 {
        let f = i as f32;
        let side = if i % 2 == 0 { -34.0 } else { -88.0 };
        let x = SPX - 70.0 + (f * 13.7) % 140.0;
        if (x - SPX).abs() < 10.0 {
            continue;
        }
        let z = side + ((f * 7.3).sin()) * 6.0 * if side < -50.0 { -1.0 } else { 1.0 };
        let y = w.map.height_at(x, z).max(-1.0);
        let tilt = 0.25 + (f * 1.9).sin() * 0.2;
        sticks.push(part(Shape::Cylinder, Vec3::new(x, y + 3.0, z), rot_z(tilt.to_degrees()), Vec3::new(0.35, 8.0, 0.35), wood, 0.0));
        sticks.push(part(Shape::Cone, Vec3::new(x - tilt * 4.0, y + 7.2, z), rot_z(tilt.to_degrees()), Vec3::new(0.9, 2.0, 0.9), iron, 0.0));
    }
    w.props.push(Prop { pos: Vec3::ZERO, parts: sticks, cull: 300.0 });

    w.echoes = vec![
        EchoSite { pos: Vec3::new(SPX, w.map.height_at(SPX, -20.0), -20.0), radius: 10.0 },
        EchoSite { pos: Vec3::new(SPX, SHAFT_TOP, -46.0), radius: 8.0 },
        EchoSite { pos: Vec3::new(SPX, SHAFT_TOP.max(w.map.height_at(SPX, -140.0)), -140.0), radius: 10.0 },
    ];
    // Four slabs close the gap in the shaft; they are Brannoc's shield wall.
    let slabs = (0..4).map(|k| Aabb { min: Vec3::new(SPX - 3.0, 0.0, -58.0 - 4.0 * (k as f32 + 1.0)), max: Vec3::new(SPX + 3.0, SHAFT_TOP, -58.0 - 4.0 * k as f32) }).collect();
    w.spans = vec![Span { bit: 1 << 2, ledge: Vec3::new(SPX, SHAFT_TOP, -52.0), radius: 12.0, slabs, who: 1, color: [0.6, 0.72, 0.95], verb: "Raise the shield wall" }];
    w.gate = Vec3::new(SPX, w.map.height_at(SPX, -222.0), -222.0);
    w.landmark_line = vec![(Vec2::new(SPX, -26.0), Vec2::new(SPX, -190.0))];
    w.fall_y = -8.0;
}

// ---------------------------------------------------------------- region 2

/// Z of the fallen bolt; it lies across the whole valley along X.
pub const BOLT_Z: f32 = 100.0;
const BOLT_TOP: f32 = 9.0;
/// Half-width of the break in the bolt, where the crater is.
const BREAK: f32 = 7.0;
const STAIR_X: f32 = 46.0;

fn bolt_zc() -> f32 {
    -BOLT_Z
}

fn terrain_market(x: f32, z: f32) -> f32 {
    let n = fbm(x * 0.013, z * 0.013, 4, 31);
    let mut hills = (n - 0.4) * 34.0;
    let camp_d = Vec2::new(x, z).distance(Vec2::new(CAMP.x, CAMP.z));
    let flat_camp = smooth(16.0, 50.0, camp_d);
    // The market street runs north down the middle, level.
    let street = (1.0 - smooth(52.0, 84.0, x.abs())) * smooth(0.0, -24.0, z);
    // Level ground either side of the bolt so the stairs stand on flat earth.
    let bolt_flat = 1.0 - smooth(18.0, 40.0, (z - bolt_zc()).abs());
    hills *= flat_camp.min(1.0 - street).min(1.0 - bolt_flat);
    let edge = smooth(150.0, 245.0, x.abs().max(z.abs()));
    let mount = edge * (50.0 + 90.0 * fbm(x * 0.02, z * 0.02, 3, 41)) * (1.0 - street * 0.9);
    // The crater where the bolt struck and broke.
    let crater = -(30.0) * (1.0 - smooth(BREAK + 1.0, BREAK + 7.0, Vec2::new(x * 1.0, (z - bolt_zc()) * 0.45).length()));
    hills + mount + crater
}

fn build_market(w: &mut World) {
    let id = Quat::IDENTITY;
    let iron = [0.33, 0.36, 0.47];
    let wood = [0.26, 0.18, 0.14];
    let cloth = [0.38, 0.15, 0.17];
    let zc = bolt_zc();
    let mut parts: Vec<Part> = Vec::new();
    let r = 4.8;
    // The bolt: two halves of one great shaft with the break between them.
    for (x0, x1) in [(-262.0f32, -BREAK), (BREAK, 262.0)] {
        let len = x1 - x0;
        parts.push(part(Shape::Cylinder, Vec3::new((x0 + x1) * 0.5, BOLT_TOP - r, zc), rot_z(90.0), Vec3::new(r * 2.0, len, r * 2.0), iron, 0.0));
        w.platforms.push(Aabb { min: Vec3::new(x0, -30.0, zc - r * 0.9), max: Vec3::new(x1, BOLT_TOP, zc + r * 0.9) });
        // Iron rings along the shaft.
        let mut x = x0 + 6.0;
        while x < x1 - 3.0 {
            parts.push(part(Shape::Cylinder, Vec3::new(x, BOLT_TOP - r, zc), rot_z(90.0), Vec3::new(r * 2.0 + 0.7, 1.0, r * 2.0 + 0.7), [0.2, 0.22, 0.3], 0.0));
            x += 14.0;
        }
    }
    // Where the bolt runs into the mountains it is a wall to everyone, however high they climb.
    for (x0, x1) in [(-262.0f32, -110.0f32), (110.0, 262.0)] {
        w.platforms.push(Aabb { min: Vec3::new(x0, -30.0, zc - r * 0.9), max: Vec3::new(x1, 400.0, zc + r * 0.9) });
    }
    // Low iron rails along both edges keep walkers on the bolt (a gap at each stair).
    let rail = |w: &mut World, parts: &mut Vec<Part>, x0: f32, x1: f32, z: f32| {
        w.platforms.push(Aabb { min: Vec3::new(x0, BOLT_TOP, z - 0.5), max: Vec3::new(x1, BOLT_TOP + 2.0, z + 0.5) });
        parts.push(part(Shape::Cube, Vec3::new((x0 + x1) * 0.5, BOLT_TOP + 0.55, z), id, Vec3::new(x1 - x0, 0.9, 0.6), [0.22, 0.24, 0.32], 0.0));
        let mut x = x0 + 1.0;
        while x < x1 {
            parts.push(part(Shape::Cylinder, Vec3::new(x, BOLT_TOP + 0.5, z), id, Vec3::new(0.3, 1.0, 0.3), [0.22, 0.24, 0.32], 0.0));
            x += 7.0;
        }
    };
    let edge = r * 0.9 - 0.5;
    rail(w, &mut parts, -262.0, -STAIR_X - 4.0, zc + edge);
    rail(w, &mut parts, -STAIR_X + 4.0, -BREAK, zc + edge);
    rail(w, &mut parts, -262.0, -BREAK, zc - edge);
    rail(w, &mut parts, BREAK, 262.0, zc + edge);
    rail(w, &mut parts, BREAK, STAIR_X - 4.0, zc - edge);
    rail(w, &mut parts, STAIR_X + 4.0, 262.0, zc - edge);
    // Jagged ends of the break.
    for (xx, dir) in [(-BREAK, 1.0f32), (BREAK, -1.0)] {
        for k in 0..5 {
            let dz = (k as f32 - 2.0) * 1.7;
            parts.push(part(Shape::Cone, Vec3::new(xx + dir * 0.6, BOLT_TOP - r + (k % 2) as f32 * 0.9, zc + dz), rot_z(-dir * 90.0), Vec3::new(1.1, 2.2 + k as f32 * 0.4, 1.1), iron, 0.0));
        }
    }
    // Two flights of stairs (ten risers of 0.9) up the south face and down the north face.
    for k in 1..=10 {
        let top = 0.9 * k as f32;
        let depth = 2.0 * (11 - k) as f32;
        // South flight: the highest step touches the bolt.
        let zs = zc + r * 0.9;
        w.platforms.push(Aabb { min: Vec3::new(-STAIR_X - 4.0, -30.0, zs), max: Vec3::new(-STAIR_X + 4.0, top.min(BOLT_TOP), zs + depth) });
        parts.push(part(Shape::Cube, Vec3::new(-STAIR_X, top * 0.5 - 0.2, zs + depth * 0.5), id, Vec3::new(8.0, top + 0.4, depth), [0.23, 0.21, 0.2], 0.0));
        let zn = zc - r * 0.9;
        w.platforms.push(Aabb { min: Vec3::new(STAIR_X - 4.0, -30.0, zn - depth), max: Vec3::new(STAIR_X + 4.0, top.min(BOLT_TOP), zn) });
        parts.push(part(Shape::Cube, Vec3::new(STAIR_X, top * 0.5 - 0.2, zn - depth * 0.5), id, Vec3::new(8.0, top + 0.4, depth), [0.23, 0.21, 0.2], 0.0));
    }
    // The head of the bolt, buried in the east mountains, and its feathered end in the west.
    parts.push(part(Shape::Cone, Vec3::new(236.0, BOLT_TOP - r, zc), rot_z(-90.0), Vec3::new(r * 2.6, 36.0, r * 2.6), [0.26, 0.28, 0.36], 0.0));
    for k in 0..3 {
        let a = k as f32 * std::f32::consts::TAU / 3.0;
        parts.push(part(Shape::Cube, Vec3::new(-232.0, BOLT_TOP - r + a.sin() * 5.5, zc + a.cos() * 5.5), Quat::from_rotation_x(a), Vec3::new(22.0, 0.5, 8.0), [0.3, 0.12, 0.14], 0.0));
    }
    // The ember that never went out, deep in the crater.
    parts.push(part(Shape::Cylinder, Vec3::new(0.0, -14.0, zc), id, Vec3::new(17.0, 0.4, 8.0), [1.0, 0.5, 0.2], 2.4));
    w.props.push(Prop { pos: Vec3::ZERO, parts, cull: 99999.0 });

    // The market: two rows of stalls along the street, canopies and strung lanterns.
    let mut stalls = Vec::new();
    let mut glow = Vec::new();
    let mut n = 0;
    for side in [-1.0f32, 1.0] {
        for (z0, z1) in [(-6.0f32, zc + 28.0), (zc - 28.0, -222.0)] {
            let mut z = z0 - 8.0;
            while z > z1 {
                let jit = ((z * 0.37).sin() * 2.0, (z * 0.71).cos() * 1.2);
                let x = side * (20.0 + jit.0.abs() + (n % 3) as f32 * 4.0);
                let y = w.map.height_at(x, z);
                let h = 3.2 + (n % 4) as f32 * 0.5;
                stalls.push(part(Shape::Cube, Vec3::new(x, y + 0.6, z), Quat::from_rotation_y(jit.1 * 0.2), Vec3::new(5.0, 1.2, 3.4), wood, 0.0));
                for (dx, dz) in [(-2.3f32, -1.5f32), (2.3, -1.5), (-2.3, 1.5), (2.3, 1.5)] {
                    stalls.push(part(Shape::Cylinder, Vec3::new(x + dx, y + h * 0.5, z + dz), id, Vec3::new(0.25, h, 0.25), wood, 0.0));
                }
                stalls.push(part(Shape::Cone, Vec3::new(x, y + h + 0.9, z), Quat::from_rotation_y(0.78), Vec3::new(7.4, 2.0, 7.4), if n % 2 == 0 { cloth } else { [0.12, 0.14, 0.2] }, 0.0));
                w.obstacles.push(Obstacle { x, z, r: 3.2 });
                if n % 2 == 0 {
                    glow.push(part(Shape::Sphere, Vec3::new(x, y + h - 0.2, z + 1.9), id, Vec3::splat(0.55), [1.0, 0.62, 0.28], 2.6));
                }
                n += 1;
                z -= 15.0 + (n % 3) as f32 * 2.0;
            }
        }
    }
    w.props.push(Prop { pos: Vec3::ZERO, parts: stalls, cull: 340.0 });
    w.props.push(Prop { pos: Vec3::ZERO, parts: glow, cull: 520.0 });
    // The well in the plaza, and a ring of lamp posts.
    let mut plaza = vec![part(Shape::Cylinder, Vec3::new(0.0, 0.9, -50.0), id, Vec3::new(5.0, 1.8, 5.0), [0.2, 0.2, 0.24], 0.0), part(Shape::Cylinder, Vec3::new(0.0, 0.95, -50.0), id, Vec3::new(3.6, 1.9, 3.6), [0.02, 0.03, 0.05], 0.0)];
    w.obstacles.push(Obstacle { x: 0.0, z: -50.0, r: 3.0 });
    for i in 0..6 {
        let a = i as f32 / 6.0 * std::f32::consts::TAU;
        let (x, z) = (a.cos() * 15.0, -50.0 + a.sin() * 15.0);
        plaza.push(part(Shape::Cylinder, Vec3::new(x, 2.2, z), id, Vec3::new(0.22, 4.4, 0.22), [0.1, 0.1, 0.12], 0.0));
        plaza.push(part(Shape::Sphere, Vec3::new(x, 4.7, z), id, Vec3::splat(0.7), [1.0, 0.66, 0.3], 2.8));
    }
    w.props.push(Prop { pos: Vec3::ZERO, parts: plaza, cull: 520.0 });

    w.echoes = vec![
        EchoSite { pos: Vec3::new(0.0, w.map.height_at(0.0, -34.0), -34.0), radius: 10.0 },
        EchoSite { pos: Vec3::new(-24.0, BOLT_TOP, zc), radius: 8.0 },
        EchoSite { pos: Vec3::new(0.0, w.map.height_at(0.0, -170.0), -170.0), radius: 10.0 },
    ];
    // Wren's line: four planks of rope-light close the break.
    let step = BREAK * 2.0 / 4.0;
    let slabs = (0..4).map(|k| Aabb { min: Vec3::new(-BREAK + step * k as f32, -30.0, zc - r * 0.9), max: Vec3::new(-BREAK + step * (k as f32 + 1.0), BOLT_TOP, zc + r * 0.9) }).collect();
    w.spans = vec![Span { bit: 1 << 4, ledge: Vec3::new(-BREAK - 2.0, BOLT_TOP, zc), radius: 12.0, slabs, who: 2, color: [1.0, 0.84, 0.5], verb: "Throw the line" }];
    w.gate = Vec3::new(0.0, w.map.height_at(0.0, -226.0), -226.0);
    w.landmark_line = vec![(Vec2::new(-250.0, zc), Vec2::new(250.0, zc))];
    w.fall_y = -8.0;
}

// ---------------------------------------------------------------- region 3

/// Z of the middle of the lake; it fills the valley from wall to wall.
const LAKE_Z: f32 = -95.0;
const LAKE_R: f32 = 62.0;
const WATER_Y: f32 = -3.0;
const DECK: f32 = 0.8;
/// Centre of the shield boss (the island in the middle of the lake).
const BOSS_Z: f32 = -112.0;

fn terrain_lake(x: f32, z: f32) -> f32 {
    let n = fbm(x * 0.013, z * 0.013, 4, 53);
    let mut hills = (n - 0.4) * 30.0;
    let camp_d = Vec2::new(x, z).distance(Vec2::new(CAMP.x, CAMP.z));
    hills *= smooth(16.0, 50.0, camp_d);
    // Level approach to the pier and the far shore.
    let lane = (1.0 - smooth(20.0, 60.0, x.abs())) * (1.0 - smooth(0.0, 40.0, (z - LAKE_Z).abs() - LAKE_R));
    hills *= 1.0 - lane * 0.8;
    let edge = smooth(150.0, 245.0, x.abs().max(z.abs()));
    let mount = edge * (50.0 + 90.0 * fbm(x * 0.02, z * 0.02, 3, 61));
    let lake = -(20.0 + 200.0 * edge) * (1.0 - smooth(LAKE_R - 16.0, LAKE_R, (z - LAKE_Z).abs()));
    hills + mount + lake
}

fn stone_path(k: usize) -> Vec3 {
    // Nine steps that wander across the water between the two piers.
    let z = -62.4 - 2.95 * k as f32;
    let x = 5.5 * (k as f32 * 0.9).sin();
    Vec3::new(x, DECK, z)
}

fn build_lake(w: &mut World) {
    let id = Quat::IDENTITY;
    let steel = [0.30, 0.34, 0.44];
    let dark = [0.16, 0.18, 0.24];
    let mut parts: Vec<Part> = Vec::new();
    // The water: a dark plate with a few cold glints.
    parts.push(part(Shape::Cube, Vec3::new(0.0, WATER_Y - 0.3, LAKE_Z), id, Vec3::new(520.0, 0.6, LAKE_R * 2.0 + 6.0), [0.05, 0.1, 0.18], 0.6));
    for i in 0..60 {
        let f = i as f32;
        let (x, z) = (-110.0 + (f * 37.1) % 220.0, LAKE_Z - LAKE_R + 8.0 + (f * 23.7) % (LAKE_R * 2.0 - 16.0));
        parts.push(part(Shape::Cube, Vec3::new(x, WATER_Y + 0.05, z), id, Vec3::new(1.8 + (i % 3) as f32, 0.05, 0.25), [0.6, 0.75, 1.0], 1.6));
    }
    // Pier, stepping stones' landings, the shield boss, and the far pier.
    let mut deck = |w: &mut World, parts: &mut Vec<Part>, x0: f32, x1: f32, z0: f32, z1: f32| {
        w.platforms.push(Aabb { min: Vec3::new(x0, -30.0, z1.min(z0)), max: Vec3::new(x1, DECK, z0.max(z1)) });
        let (cx, cz) = ((x0 + x1) * 0.5, (z0 + z1) * 0.5);
        parts.push(part(Shape::Cube, Vec3::new(cx, DECK - 0.5, cz), id, Vec3::new(x1 - x0, 1.0, (z0 - z1).abs()), [0.22, 0.24, 0.3], 0.0));
        // Piles into the water.
        let mut z = z1.min(z0) + 2.0;
        while z < z1.max(z0) {
            for sx in [x0, x1] {
                parts.push(part(Shape::Cylinder, Vec3::new(sx, DECK - 6.0, z), id, Vec3::new(0.7, 12.0, 0.7), [0.12, 0.1, 0.1], 0.0));
            }
            z += 7.0;
        }
    };
    deck(w, &mut parts, -3.0, 3.0, -30.0, -60.0);
    deck(w, &mut parts, -3.0, 3.0, -88.0, -100.0);
    deck(w, &mut parts, -3.0, 3.0, -124.0, -162.0);
    // The boss: a pale disc, walkable across its middle, ringed with the shield's rim.
    let r = 18.0;
    w.platforms.push(Aabb { min: Vec3::new(-12.0, -30.0, BOSS_Z - 12.0), max: Vec3::new(12.0, DECK, BOSS_Z + 12.0) });
    parts.push(part(Shape::Cylinder, Vec3::new(0.0, DECK - 0.6, BOSS_Z), id, Vec3::new(r * 2.0, 1.2, r * 2.0), steel, 0.0));
    parts.push(part(Shape::Cylinder, Vec3::new(0.0, DECK + 0.02, BOSS_Z), id, Vec3::new(r * 1.5, 0.08, r * 1.5), [0.55, 0.68, 0.95], 0.45));
    parts.push(part(Shape::Cylinder, Vec3::new(0.0, DECK + 0.03, BOSS_Z), id, Vec3::new(r * 0.9, 0.1, r * 0.9), [0.7, 0.8, 1.0], 0.75));
    // The rim of the great shield, broken at the two piers.
    for i in 0..28 {
        let a = i as f32 / 28.0 * std::f32::consts::TAU;
        if a.sin().abs() > 0.82 {
            continue; // the piers pass here (north and south)
        }
        let (x, z) = (a.cos() * 30.0, BOSS_Z + a.sin() * 30.0);
        let h = 5.0 + (i % 3) as f32 * 1.5;
        parts.push(part(Shape::Cube, Vec3::new(x, WATER_Y + h * 0.5 - 0.5, z), Quat::from_rotation_y(-a), Vec3::new(2.0, h, 7.5), steel, 0.0));
        w.obstacles.push(Obstacle { x, z, r: 3.5 });
    }
    // Sunken spear-and-shield wreckage on the shores.
    for i in 0..16 {
        let f = i as f32;
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let (x, z) = (side * (14.0 + (f * 13.3) % 60.0), LAKE_Z + (f * 29.7) % (LAKE_R * 1.8) - LAKE_R * 0.9);
        parts.push(part(Shape::Cylinder, Vec3::new(x, WATER_Y + 1.2, z), rot_z((f * 31.0) % 50.0 - 25.0), Vec3::new(0.4, 6.0, 0.4), dark, 0.0));
    }
    w.props.push(Prop { pos: Vec3::ZERO, parts, cull: 99999.0 });
    // Lanterns along the pier.
    let mut lamps = Vec::new();
    for z in [-38.0f32, -54.0, -92.0, -98.0, -132.0, -152.0] {
        for sx in [-3.2f32, 3.2] {
            lamps.push(part(Shape::Cylinder, Vec3::new(sx, DECK + 1.2, z), id, Vec3::new(0.14, 2.4, 0.14), [0.1, 0.1, 0.14], 0.0));
            lamps.push(part(Shape::Sphere, Vec3::new(sx, DECK + 2.6, z), id, Vec3::splat(0.4), [0.7, 0.85, 1.0], 2.6));
        }
    }
    w.props.push(Prop { pos: Vec3::ZERO, parts: lamps, cull: 520.0 });

    w.echoes = vec![
        EchoSite { pos: Vec3::new(0.0, DECK, -46.0), radius: 9.0 },
        EchoSite { pos: Vec3::new(0.0, DECK, BOSS_Z), radius: 9.0 },
        EchoSite { pos: Vec3::new(0.0, w.map.height_at(0.0, -170.0).max(DECK), -170.0), radius: 10.0 },
    ];
    // The Hollow's stepping stones: nine, wandering, each overlapping the next.
    let slabs = (0..9)
        .map(|k| {
            let c = stone_path(k);
            Aabb { min: Vec3::new(c.x - 2.6, -30.0, c.z - 2.4), max: Vec3::new(c.x + 2.6, DECK, c.z + 2.4) }
        })
        .collect();
    w.spans = vec![Span { bit: 1 << 6, ledge: Vec3::new(0.0, DECK, -55.0), radius: 12.0, slabs, who: 3, color: [0.62, 0.78, 1.0], verb: "Follow the Hollow" }];
    w.gate = Vec3::new(0.0, w.map.height_at(0.0, -190.0), -190.0);
    w.landmark_line = vec![(Vec2::new(0.0, -30.0), Vec2::new(0.0, -170.0))];
    w.fall_y = -6.0;
}

// ---------------------------------------------------------------- region 4

const PALM_Z: f32 = -100.0;
const SHOULDER_Y: f32 = 12.6;

fn terrain_crown(x: f32, z: f32) -> f32 {
    let n = fbm(x * 0.012, z * 0.012, 4, 71);
    let mut hills = (n - 0.4) * 26.0;
    let camp_d = Vec2::new(x, z).distance(Vec2::new(CAMP.x, CAMP.z));
    hills *= smooth(16.0, 50.0, camp_d);
    // The field around the giant is level.
    hills *= smooth(30.0, 90.0, Vec2::new(x, (z + 140.0) * 0.8).length());
    let edge = smooth(205.0, 250.0, x.abs().max(z.abs()));
    hills + edge * (50.0 + 90.0 * fbm(x * 0.02, z * 0.02, 3, 81))
}

fn build_crown(w: &mut World) {
    let id = Quat::IDENTITY;
    let stone = [0.3, 0.32, 0.43];
    let dark = [0.2, 0.22, 0.31];
    let mut parts: Vec<Part> = Vec::new();
    // Ossan, kneeling: knees, thighs, torso, one arm laid down to the field, and the bowed head.
    for sx in [-1.0f32, 1.0] {
        parts.push(part(Shape::Cube, Vec3::new(sx * 26.0, 9.0, -150.0), id, Vec3::new(18.0, 18.0, 46.0), stone, 0.0));
        parts.push(part(Shape::Cube, Vec3::new(sx * 26.0, 14.0, -186.0), id, Vec3::new(20.0, 28.0, 22.0), dark, 0.0));
        w.obstacles.push(Obstacle { x: sx * 26.0, z: -150.0, r: 14.0 });
        w.obstacles.push(Obstacle { x: sx * 26.0, z: -168.0, r: 14.0 });
        w.obstacles.push(Obstacle { x: sx * 26.0, z: -186.0, r: 14.0 });
    }
    parts.push(part(Shape::Cube, Vec3::new(0.0, 46.0, -200.0), id, Vec3::new(64.0, 68.0, 34.0), stone, 0.0));
    parts.push(part(Shape::Sphere, Vec3::new(0.0, 96.0, -190.0), id, Vec3::new(30.0, 32.0, 30.0), dark, 0.0));
    // The arm lies out across the field: the upper arm from the shoulder, then the forearm and the open palm.
    for sx in [-1.0f32, 1.0] {
        parts.push(part(Shape::Cube, Vec3::new(sx * 9.5, 5.0, -146.0), id, Vec3::new(5.0, 10.0, 56.0), stone, 0.0));
        w.obstacles.push(Obstacle { x: sx * 9.5, z: -125.0, r: 3.0 });
        w.obstacles.push(Obstacle { x: sx * 9.5, z: -146.0, r: 3.0 });
        w.obstacles.push(Obstacle { x: sx * 9.5, z: -167.0, r: 3.0 });
    }
    parts.push(part(Shape::Cube, Vec3::new(0.0, 1.4, PALM_Z - 9.0), id, Vec3::new(15.0, 2.8, 20.0), [0.22, 0.23, 0.31], 0.0));
    for k in 0..5 {
        let a = (k as f32 - 2.0) * 0.24;
        parts.push(part(Shape::Cube, Vec3::new(a * 20.0, 1.2, PALM_Z + 2.0), Quat::from_rotation_y(a), Vec3::new(2.4, 2.4, 11.0), [0.22, 0.23, 0.31], 0.0));
    }
    w.platforms.push(Aabb { min: Vec3::new(-7.0, -30.0, PALM_Z - 18.0), max: Vec3::new(7.0, 3.0, PALM_Z) });
    for k in 1..=4 {
        let top = 0.75 * k as f32;
        let depth = 2.0 * (5 - k) as f32;
        w.platforms.push(Aabb { min: Vec3::new(-7.0, -30.0, PALM_Z), max: Vec3::new(7.0, top, PALM_Z + depth) });
        parts.push(part(Shape::Cube, Vec3::new(0.0, top * 0.5, PALM_Z + depth * 0.5), id, Vec3::new(14.0, top, depth), [0.24, 0.25, 0.33], 0.0));
    }
    // The shoulder, where the road ends.
    w.platforms.push(Aabb { min: Vec3::new(-8.0, -30.0, -192.0), max: Vec3::new(8.0, SHOULDER_Y, -170.0) });
    parts.push(part(Shape::Cube, Vec3::new(0.0, SHOULDER_Y - 3.0, -181.0), id, Vec3::new(16.0, 6.0, 22.0), [0.24, 0.25, 0.33], 0.0));
    // The Crown, on the bowed head: a ring of iron tines around one stubborn ember.
    for i in 0..9 {
        let a = i as f32 / 9.0 * std::f32::consts::TAU;
        parts.push(part(Shape::Cone, Vec3::new(a.cos() * 11.0, 116.0, -190.0 + a.sin() * 11.0), Quat::from_rotation_z(-a.cos() * 0.25) * Quat::from_rotation_x(a.sin() * 0.25), Vec3::new(2.6, 12.0, 2.6), [0.5, 0.52, 0.66], 0.3));
    }
    parts.push(part(Shape::Cylinder, Vec3::new(0.0, 111.0, -190.0), id, Vec3::new(24.0, 3.0, 24.0), [0.3, 0.32, 0.42], 0.0));
    parts.push(part(Shape::Sphere, Vec3::new(0.0, 117.0, -190.0), id, Vec3::splat(4.2), [1.0, 0.62, 0.28], 3.0));
    // The moon is Ossan's open eye: a pale lamp hung low over the shoulder.
    parts.push(part(Shape::Sphere, Vec3::new(0.0, 97.0, -174.0), id, Vec3::new(5.0, 5.0, 2.0), [0.85, 0.92, 1.0], 2.2));
    // A field of broken banners and cairns.
    for i in 0..30 {
        let f = i as f32;
        let (x, z) = (-120.0 + (f * 47.3) % 240.0, -20.0 - (f * 31.7) % 90.0);
        if x.abs() < 14.0 {
            continue;
        }
        let y = w.map.height_at(x, z);
        parts.push(part(Shape::Cylinder, Vec3::new(x, y + 3.0, z), rot_z(((f * 17.0) % 30.0) - 15.0), Vec3::new(0.3, 7.0, 0.3), [0.2, 0.15, 0.12], 0.0));
        parts.push(part(Shape::Cube, Vec3::new(x + 0.9, y + 5.4, z), id, Vec3::new(1.8, 1.4, 0.08), [0.3, 0.1, 0.14], 0.0));
    }
    w.props.push(Prop { pos: Vec3::ZERO, parts, cull: 99999.0 });

    w.echoes = vec![
        EchoSite { pos: Vec3::new(0.0, w.map.height_at(0.0, -50.0), -50.0), radius: 10.0 },
        EchoSite { pos: Vec3::new(0.0, 3.0, PALM_Z - 10.0), radius: 8.0 },
        EchoSite { pos: Vec3::new(0.0, SHOULDER_Y, -181.0), radius: 9.0 },
    ];
    // Twelve steps of the four companions' light, climbing the arm to the shoulder.
    let slabs = (0..12)
        .map(|k| {
            let z0 = PALM_Z - 18.0 - 4.4 * k as f32;
            Aabb { min: Vec3::new(-4.0, -30.0, z0 - 4.4), max: Vec3::new(4.0, 3.0 + 0.8 * (k as f32 + 1.0), z0) }
        })
        .collect();
    w.spans = vec![Span { bit: 1 << 8, ledge: Vec3::new(0.0, 3.0, PALM_Z - 12.0), radius: 12.0, slabs, who: 0, color: [1.0, 0.82, 0.55], verb: "Light the four lights" }];
    // No gate here: the last door is the Crown itself.
    w.gate = Vec3::new(0.0, SHOULDER_Y, -181.0);
    w.landmark_line = vec![(Vec2::new(0.0, -30.0), Vec2::new(0.0, -190.0))];
    w.fall_y = -60.0;
}

// ---------------------------------------------------------------- far silhouettes

fn build_far(w: &mut World) {
    let id = Quat::IDENTITY;
    let stone = [0.05, 0.06, 0.09];
    let steel = [0.07, 0.08, 0.11];
    let me = w.region;
    if me != 0 {
        let blade = vec![
            part(Shape::Cube, Vec3::new(0.0, 40.0, 0.0), id, Vec3::new(1100.0, 80.0, 120.0), steel, 0.0),
            part(Shape::Cube, Vec3::new(-600.0, 60.0, 0.0), id, Vec3::new(60.0, 160.0, 520.0), steel, 0.0),
        ];
        w.far.push(FarLandmark { landmark: Landmark::new(Vec3::new(-1300.0, 0.0, 1300.0), 1.0), parts: blade, name: "The Riverblade" });
    }
    if me != 1 {
        let mut spear = vec![
            part(Shape::Cone, Vec3::new(0.0, 280.0, 0.0), id, Vec3::new(900.0, 560.0, 700.0), stone, 0.0),
            part(Shape::Cylinder, Vec3::new(40.0, 520.0, 0.0), rot_z(-12.0), Vec3::new(34.0, 1100.0, 34.0), steel, 0.0),
            part(Shape::Cone, Vec3::new(160.0, 1120.0, 0.0), rot_z(-12.0), Vec3::new(70.0, 150.0, 70.0), steel, 0.0),
            part(Shape::Cube, Vec3::new(-35.0, 90.0, 0.0), rot_z(-12.0), Vec3::new(110.0, 14.0, 14.0), steel, 0.0),
        ];
        spear.push(part(Shape::Sphere, Vec3::new(-20.0, 130.0, -20.0), id, Vec3::splat(10.0), [1.0, 0.7, 0.35], 2.6));
        w.far.push(FarLandmark { landmark: Landmark::new(Vec3::new(1050.0, 0.0, -1500.0), 1.0), parts: spear, name: "Spearhold" });
    }
    if me != 2 {
        let mut bolt = vec![
            part(Shape::Cylinder, Vec3::new(0.0, 70.0, 0.0), Quat::from_rotation_y(0.4) * rot_z(90.0), Vec3::new(38.0, 900.0, 38.0), steel, 0.0),
            part(Shape::Cone, Vec3::new(-520.0 * 0.92, 70.0, 520.0 * 0.38 * -1.0), Quat::from_rotation_y(0.4) * rot_z(90.0), Vec3::new(90.0, 160.0, 90.0), steel, 0.0),
        ];
        for i in 0..14 {
            let t = -380.0 + i as f32 * 54.0;
            let (dx, dz) = (0.4f32.cos() * t, -(0.4f32.sin()) * t);
            bolt.push(part(Shape::Cube, Vec3::new(dx, 112.0 + (i % 3) as f32 * 9.0, dz), id, Vec3::new(9.0, 8.0, 9.0), [1.0, 0.72, 0.38], 2.8));
        }
        w.far.push(FarLandmark { landmark: Landmark::new(Vec3::new(-1500.0, 0.0, -950.0), 1.0), parts: bolt, name: "The Bolt Market" });
    }
    if me != 3 {
        let shield = vec![
            part(Shape::Cylinder, Vec3::new(0.0, 25.0, 0.0), id, Vec3::new(900.0, 60.0, 900.0), steel, 0.0),
            part(Shape::Cylinder, Vec3::new(0.0, 56.0, 0.0), id, Vec3::new(740.0, 3.0, 740.0), [0.55, 0.65, 0.85], 1.4),
        ];
        w.far.push(FarLandmark { landmark: Landmark::new(Vec3::new(1000.0, 0.0, 1100.0), 1.0), parts: shield, name: "The Shield Lake" });
    }
    if me != 4 {
        let helm = vec![
            part(Shape::Sphere, Vec3::new(0.0, 130.0, 0.0), id, Vec3::new(560.0, 520.0, 560.0), stone, 0.0),
            part(Shape::Cone, Vec3::new(-250.0, 440.0, 0.0), rot_z(18.0), Vec3::new(70.0, 400.0, 70.0), steel, 0.0),
            part(Shape::Cone, Vec3::new(250.0, 360.0, 0.0), rot_z(-26.0), Vec3::new(60.0, 260.0, 60.0), steel, 0.0),
        ];
        w.far.push(FarLandmark { landmark: Landmark::new(Vec3::new(-700.0, -60.0, -2000.0), 1.0), parts: helm, name: "The Crown Field" });
    }
}
