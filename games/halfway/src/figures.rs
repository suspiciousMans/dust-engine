//! People: chunky low-poly figures assembled from parts so they can walk,
//! sit, sleep and gesture. A `Look` describes the clothes of one person.

use dust_engine::glam::{Mat4, Vec3};

use crate::geom::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hat {
    None,
    FlatCap,
    Beret,
    Headband,
    RangerHat,
    Beanie,
    Hood,
    Bow,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Acc {
    None,
    Satchel,
    Backpack,
    Guitar,
    MedBag,
    Headphones,
    Glasses,
    Lanyard,
}

#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub coat: [f32; 3],
    pub trim: [f32; 3],
    pub pants: [f32; 3],
    pub skin: [f32; 3],
    pub hair: [f32; 3],
    pub hat: Hat,
    pub hat_col: [f32; 3],
    pub acc: Acc,
    pub acc_col: [f32; 3],
    /// Coat hangs to the knee.
    pub long: bool,
    pub scarf: Option<[f32; 3]>,
    /// Overall size: 1.0 is an adult, a child is ~0.68.
    pub scale: f32,
    pub long_hair: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            coat: [0.4, 0.3, 0.25],
            trim: [0.3, 0.2, 0.15],
            pants: [0.2, 0.2, 0.25],
            skin: [0.86, 0.68, 0.56],
            hair: [0.2, 0.14, 0.1],
            hat: Hat::None,
            hat_col: [0.3, 0.3, 0.3],
            acc: Acc::None,
            acc_col: [0.4, 0.3, 0.2],
            long: false,
            scarf: None,
            scale: 1.0,
            long_hair: false,
        }
    }
}

/// One articulated piece: mesh in its own space, hung from `pivot` on the body.
pub struct Part {
    pub geo: Geo,
    pub pivot: Vec3,
    pub kind: PartKind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PartKind {
    Torso,
    Head,
    ArmL,
    ArmR,
    LegL,
    LegR,
    Extra,
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn build(l: &Look) -> Vec<Part> {
    let mut parts = Vec::new();
    let s = l.scale;
    // Torso: shoulders at 1.42, hips at 0.9. Coat covers it, longer if `long`.
    let mut t = Geo::new();
    let hem = if l.long { 0.46 } else { 0.78 };
    t.cuboid(v(-0.21, hem, -0.13), v(0.21, 1.46, 0.13), l.coat);
    t.cuboid(v(-0.215, hem, -0.135), v(0.215, hem + 0.05, 0.135), l.trim);
    t.cuboid(v(-0.04, hem, 0.13), v(0.04, 1.44, 0.135), l.trim); // placket
    if let Some(sc) = l.scarf {
        t.cuboid(v(-0.17, 1.36, -0.15), v(0.17, 1.5, 0.15), sc);
        t.cuboid(v(0.05, 1.0, 0.13), v(0.13, 1.4, 0.16), sc);
    }
    match l.acc {
        Acc::Satchel => {
            t.cuboid(v(-0.2, 0.8, 0.12), v(0.1, 1.05, 0.2), l.acc_col);
            t.cuboid(v(-0.215, 1.0, -0.14), v(0.2, 1.44, 0.14), [l.acc_col[0] * 0.7, l.acc_col[1] * 0.7, l.acc_col[2] * 0.7]);
        }
        Acc::Backpack => {
            t.cuboid(v(-0.19, 0.85, -0.3), v(0.19, 1.45, -0.13), l.acc_col);
        }
        Acc::MedBag => {
            t.cuboid(v(0.15, 0.7, 0.0), v(0.3, 0.95, 0.2), l.acc_col);
            t.cuboid(v(0.26, 0.9, 0.07), v(0.28, 1.0, 0.13), l.acc_col);
        }
        Acc::Lanyard => {
            t.cuboid(v(-0.03, 1.0, 0.14), v(0.05, 1.1, 0.16), [0.9, 0.9, 0.2]);
        }
        Acc::Guitar => {
            // Slung on the back.
            t.cuboid(v(-0.04, 0.75, -0.2), v(0.04, 1.4, -0.13), [0.55, 0.32, 0.15]);
            t.ball(v(0.0, 0.85, -0.2), v(0.17, 0.22, 0.05), [0.62, 0.35, 0.15], 10, 6);
        }
        _ => {}
    }
    t.jitter(0, 0.06);
    parts.push(Part { geo: t, pivot: v(0.0, 0.0, 0.0), kind: PartKind::Torso });

    // Head.
    let mut h = Geo::new();
    h.ball(v(0.0, 1.62, 0.0), v(0.115, 0.135, 0.12), l.skin, 10, 8);
    // Face: two dark eyes and a nose.
    h.cuboid(v(-0.06, 1.64, 0.105), v(-0.035, 1.665, 0.125), [0.08, 0.06, 0.06]);
    h.cuboid(v(0.035, 1.64, 0.105), v(0.06, 1.665, 0.125), [0.08, 0.06, 0.06]);
    h.cuboid(v(-0.012, 1.6, 0.115), v(0.012, 1.63, 0.14), [l.skin[0] * 0.92, l.skin[1] * 0.9, l.skin[2] * 0.9]);
    // Hair.
    h.ball(v(0.0, 1.68, -0.02), v(0.125, 0.11, 0.125), l.hair, 10, 6);
    if l.long_hair {
        h.cuboid(v(-0.12, 1.3, -0.14), v(0.12, 1.66, -0.05), l.hair);
    }
    match l.hat {
        Hat::FlatCap => {
            h.cyl(v(0.0, 1.73, 0.0), 0.14, 0.05, l.hat_col, 12);
            h.cuboid(v(-0.1, 1.72, 0.1), v(0.1, 1.74, 0.22), l.hat_col);
        }
        Hat::Beret => {
            h.ball(v(0.01, 1.76, 0.0), v(0.15, 0.05, 0.15), l.hat_col, 10, 5);
        }
        Hat::Headband => {
            h.cyl(v(0.0, 1.68, 0.0), 0.128, 0.035, l.hat_col, 12);
        }
        Hat::RangerHat => {
            h.cyl(v(0.0, 1.72, 0.0), 0.2, 0.025, l.hat_col, 14);
            h.cyl(v(0.0, 1.74, 0.0), 0.12, 0.1, l.hat_col, 12);
        }
        Hat::Beanie => {
            h.ball(v(0.0, 1.7, 0.0), v(0.135, 0.12, 0.135), l.hat_col, 10, 6);
            h.ball(v(0.0, 1.83, 0.0), v(0.03, 0.03, 0.03), [0.9, 0.9, 0.9], 6, 4);
        }
        Hat::Hood => {
            h.ball(v(0.0, 1.66, -0.04), v(0.16, 0.17, 0.15), l.hat_col, 10, 7);
        }
        Hat::Bow => {
            h.cuboid(v(-0.07, 1.78, -0.05), v(-0.01, 1.84, 0.0), l.hat_col);
            h.cuboid(v(0.01, 1.78, -0.05), v(0.07, 1.84, 0.0), l.hat_col);
        }
        Hat::None => {}
    }
    if l.acc == Acc::Glasses {
        h.cuboid(v(-0.075, 1.635, 0.12), v(-0.02, 1.675, 0.13), [0.1, 0.1, 0.12]);
        h.cuboid(v(0.02, 1.635, 0.12), v(0.075, 1.675, 0.13), [0.1, 0.1, 0.12]);
    }
    if l.acc == Acc::Headphones {
        h.cuboid(v(-0.14, 1.6, -0.04), v(-0.1, 1.68, 0.04), [0.1, 0.1, 0.1]);
        h.cuboid(v(0.1, 1.6, -0.04), v(0.14, 1.68, 0.04), [0.1, 0.1, 0.1]);
        h.cuboid(v(-0.14, 1.74, -0.015), v(0.14, 1.76, 0.015), [0.1, 0.1, 0.1]);
    }
    parts.push(Part { geo: h, pivot: v(0.0, 1.5, 0.0), kind: PartKind::Head });
    // Re-centre the head mesh on its pivot.
    {
        let last = parts.last_mut().unwrap();
        last.geo.transform_from(0, Mat4::from_translation(v(0.0, -1.5, 0.0)));
    }

    // Arms: hang down from the shoulder pivot.
    for (side, kind) in [(-1.0f32, PartKind::ArmL), (1.0, PartKind::ArmR)] {
        let mut a = Geo::new();
        let x = side * 0.27;
        a.cuboid(v(x - 0.055, -0.46, -0.055), v(x + 0.055, 0.0, 0.055), l.coat);
        a.cuboid(v(x - 0.05, -0.62, -0.05), v(x + 0.05, -0.44, 0.05), l.skin);
        parts.push(Part { geo: a, pivot: v(0.0, 1.4, 0.0), kind });
    }
    // Legs.
    for (side, kind) in [(-1.0f32, PartKind::LegL), (1.0, PartKind::LegR)] {
        let mut g = Geo::new();
        let x = side * 0.1;
        g.cuboid(v(x - 0.075, -0.82, -0.08), v(x + 0.075, 0.0, 0.08), l.pants);
        g.cuboid(v(x - 0.08, -0.88, -0.08), v(x + 0.08, -0.78, 0.16), [0.12, 0.09, 0.07]);
        parts.push(Part { geo: g, pivot: v(0.0, 0.9, 0.0), kind });
    }
    let _ = s;
    parts
}

/// A pose for one frame: swing amount and extras.
#[derive(Clone, Copy, Default)]
pub struct Pose {
    /// Walk phase in radians (0 when still).
    pub phase: f32,
    /// 0..1 how hard the limbs swing.
    pub swing: f32,
    /// Seated (legs forward, body lowered).
    pub seated: bool,
    /// Lying down (asleep).
    pub lying: bool,
    /// Raised arm wave / gesture 0..1.
    pub gesture: f32,
    /// Head turn toward the player (radians, small).
    pub look: f32,
}

/// The transform of one part for a pose, relative to the figure's root.
pub fn part_xf(kind: PartKind, p: &Pose, pivot: Vec3) -> Mat4 {
    let sw = p.phase.sin() * p.swing * 0.7;
    let around = |ang_x: f32, ang_z: f32| Mat4::from_translation(pivot) * Mat4::from_rotation_z(ang_z) * Mat4::from_rotation_x(ang_x) * Mat4::from_translation(-pivot);
    match kind {
        PartKind::Torso => Mat4::IDENTITY,
        PartKind::Head => Mat4::from_translation(pivot) * Mat4::from_rotation_y(p.look) * Mat4::from_translation(-pivot),
        PartKind::ArmL => {
            if p.gesture > 0.0 {
                around(-0.3 * p.gesture, 0.0)
            } else if p.seated {
                around(-0.9, 0.0)
            } else {
                around(sw, 0.0)
            }
        }
        PartKind::ArmR => {
            if p.gesture > 0.0 {
                around(-1.9 * p.gesture + (p.phase * 0.0), 0.35 * p.gesture)
            } else if p.seated {
                around(-0.9, 0.0)
            } else {
                around(-sw, 0.0)
            }
        }
        PartKind::LegL => {
            if p.seated {
                around(-1.45, 0.0)
            } else {
                around(-sw, 0.0)
            }
        }
        PartKind::LegR => {
            if p.seated {
                around(-1.45, 0.0)
            } else {
                around(sw, 0.0)
            }
        }
        PartKind::Extra => Mat4::IDENTITY,
    }
}
