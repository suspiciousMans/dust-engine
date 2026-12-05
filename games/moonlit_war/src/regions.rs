//! The regions of the dream. Each one is a stretch of valley with its own
//! giant weapon to cross, three echoes to hear, one companion's ability that
//! bridges a gap, and a gate on to the next. `terrain` and `build` are the
//! only two things a new region has to provide.

use dust_engine::glam::{Quat, Vec2, Vec3};
use dust_engine::lod::Landmark;
use dust_engine::terrain::fbm;

use crate::world::{part, rot_z, smooth, Aabb, EchoSite, FarLandmark, Obstacle, Part, Prop, Shape, Span, World, CAMP, SWORD};

/// Regions that exist so far (the story plans five).
pub const REGION_COUNT: usize = 2;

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
        _ => crate::world::terrain_height_r0(x, z),
    }
}

/// True where scatter must not place trees and rocks.
pub fn keep_clear(region: usize, x: f32, z: f32) -> bool {
    match region {
        1 => (-92.0..-28.0).contains(&z) || ((x - SPX).abs() < 14.0 && z < -20.0) || Vec2::new(x - SPX, z - KEEP_Z).length() < 46.0,
        _ => false,
    }
}

pub fn build(w: &mut World) {
    match w.region {
        1 => build_spearhold(w),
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
