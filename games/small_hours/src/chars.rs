//! People, built from boxy sculpted parts and posed with a few joint angles.
//! Faces stay in shadow on purpose.

use std::collections::HashMap;

use anyhow::Result;
use dust_engine::glam::{Mat4, Vec3};
use dust_engine::glow;
use dust_engine::mesh::GpuMesh;

use crate::cast::{Gear, Hair, Look};
use crate::geo::{hex, mat, shade, Geo};
use crate::gfx::Gfx;

pub struct Kit {
    head: GpuMesh,
    hair: Option<GpuMesh>,
    torso: GpuMesh,
    arm_up: GpuMesh,
    arm_low: GpuMesh,
    leg_up: GpuMesh,
    leg_low: GpuMesh,
    gear: Option<GpuMesh>,
    look: Look,
}

const HIP: f32 = 0.92;
const TORSO: f32 = 0.56;
const THIGH: f32 = 0.44;
const SHIN: f32 = 0.44;
const UARM: f32 = 0.3;
const LARM: f32 = 0.28;

fn limb(len: f32, r0: f32, r1: f32, col: [f32; 3]) -> Geo {
    // Points down -Y from the joint.
    let mut g = Geo::new();
    g.style(col, mat::CLOTH, 0.0);
    g.at(Mat4::from_translation(Vec3::new(0.0, -len, 0.0)), |g| {
        g.frustum(Vec3::ZERO, r1, r0, len, 7);
    });
    g.sphere(Vec3::ZERO, r0 * 1.02);
    g
}

impl Kit {
    pub fn new(gl: &glow::Context, look: &Look) -> Result<Self> {
        let l = look;
        let w = l.girth;
        let skin = l.skin;
        // Head: an egg with a nose and brow, nothing more.
        let mut h = Geo::new();
        h.style(skin, mat::PLAIN, 0.0);
        h.ellipsoid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.105, 0.125, 0.11), 10, 7);
        h.bbox(Vec3::new(-0.015, -0.03, -0.12), Vec3::new(0.015, 0.02, -0.095));
        if l.hair != Hair::Helmet {
            h.style(hex(0x0b0907), mat::PLAIN, 0.0);
            h.bbox(Vec3::new(-0.065, 0.015, -0.108), Vec3::new(-0.035, 0.035, -0.1));
            h.bbox(Vec3::new(0.035, 0.015, -0.108), Vec3::new(0.065, 0.035, -0.1));
        }
        h.style(shade(skin, 0.85), mat::PLAIN, 0.0).bbox(Vec3::new(-0.04, -0.17, -0.04), Vec3::new(0.04, -0.1, 0.04));
        // Hair / headwear.
        let hc = l.hair_col;
        let mut hair = Geo::new();
        hair.style(hc, mat::CLOTH, 0.0);
        let mut have = true;
        match l.hair {
            Hair::Bald => have = false,
            Hair::Short => {
                hair.ellipsoid(Vec3::new(0.0, 0.03, 0.01), Vec3::new(0.112, 0.115, 0.115), 10, 6);
            }
            Hair::Long => {
                hair.ellipsoid(Vec3::new(0.0, 0.03, 0.02), Vec3::new(0.115, 0.115, 0.12), 10, 6);
                hair.bbox(Vec3::new(-0.11, -0.2, 0.03), Vec3::new(0.11, 0.0, 0.12));
            }
            Hair::Cap => {
                hair.ellipsoid(Vec3::new(0.0, 0.04, 0.0), Vec3::new(0.113, 0.1, 0.115), 10, 5);
                hair.bbox(Vec3::new(-0.09, 0.0, -0.2), Vec3::new(0.09, 0.025, -0.08));
            }
            Hair::Hat => {
                hair.cylinder(Vec3::new(0.0, 0.07, 0.0), 0.2, 0.025, 12);
                hair.cylinder(Vec3::new(0.0, 0.095, 0.0), 0.11, 0.1, 12);
            }
            Hair::Bun => {
                hair.ellipsoid(Vec3::new(0.0, 0.03, 0.01), Vec3::new(0.112, 0.11, 0.115), 10, 6);
                hair.sphere(Vec3::new(0.0, 0.14, 0.09), 0.065);
            }
            Hair::Slick => {
                hair.ellipsoid(Vec3::new(0.0, 0.04, 0.015), Vec3::new(0.108, 0.1, 0.11), 10, 5);
            }
            Hair::Helmet => {
                hair.style(hex(0x4b4a40), mat::CHROME, 0.0);
                hair.ellipsoid(Vec3::new(0.0, 0.04, 0.0), Vec3::new(0.125, 0.115, 0.125), 10, 6);
                hair.bbox(Vec3::new(-0.14, 0.0, -0.13), Vec3::new(0.14, 0.03, 0.13));
            }
        }
        // Gear.
        let mut gear = Geo::new();
        let mut have_gear = true;
        let shoulder = HIP + TORSO;
        match l.gear {
            Gear::None => have_gear = false,
            Gear::Glasses => {
                // Rides on the head mesh: handled as part of the head frame (y up from the head centre).
                gear.style(l.gear_col, mat::CHROME, 0.0);
                gear.bbox(Vec3::new(-0.085, 0.01, -0.125), Vec3::new(-0.015, 0.045, -0.115));
                gear.bbox(Vec3::new(0.015, 0.01, -0.125), Vec3::new(0.085, 0.045, -0.115));
                gear.bbox(Vec3::new(-0.015, 0.03, -0.125), Vec3::new(0.015, 0.038, -0.115));
            }
            Gear::Tie => {
                gear.style(l.gear_col, mat::CLOTH, 0.0);
                gear.bbox(Vec3::new(-0.025, -0.3, -0.115), Vec3::new(0.025, -0.1, -0.1));
            }
            Gear::Badge => {
                gear.style(l.gear_col, mat::CHROME, 0.2);
                gear.bbox(Vec3::new(0.08, -0.2, -0.12), Vec3::new(0.14, -0.14, -0.11));
            }
            Gear::Apron => {
                gear.style(l.gear_col, mat::CLOTH, 0.0);
                gear.bbox(Vec3::new(-0.2 * w, -0.5, -0.125), Vec3::new(0.2 * w, -0.05, -0.115));
            }
            Gear::Scarf => {
                gear.style(l.gear_col, mat::CLOTH, 0.0);
                gear.bbox(Vec3::new(-0.11, -0.04, -0.11), Vec3::new(0.11, 0.02, 0.1));
            }
            Gear::Lamp => {
                gear.style(hex(0xdfe8e8), mat::PLAIN, 3.0);
                gear.sphere(Vec3::new(0.0, 0.08, -0.14), 0.04);
            }
        }
        let _ = shoulder;
        let mut torso = Geo::new();
        torso.style(l.top, mat::CLOTH, 0.0);
        // Hips to shoulders, tapering. Local origin at the hips.
        torso.frustum(Vec3::new(0.0, 0.0, 0.0), 0.2 * w, 0.24 * w, TORSO, 10);
        torso.ellipsoid(Vec3::new(0.0, TORSO, 0.0), Vec3::new(0.25 * w, 0.07, 0.15 * w), 10, 4);
        torso.style(l.bottom, mat::CLOTH, 0.0);
        torso.ellipsoid(Vec3::new(0.0, 0.02, 0.0), Vec3::new(0.2 * w, 0.1, 0.14 * w), 10, 4);
        let sleeve = l.top;
        let arm_up = limb(UARM, 0.055 * w.sqrt(), 0.045, sleeve);
        let mut arm_low = limb(LARM, 0.045, 0.036, if l.gear == Gear::Apron { l.skin } else { shade(sleeve, 0.95) });
        arm_low.style(skin, mat::PLAIN, 0.0).sphere(Vec3::new(0.0, -LARM - 0.02, 0.0), 0.045);
        let leg_up = limb(THIGH, 0.085 * w.sqrt(), 0.065, l.bottom);
        let mut leg_low = limb(SHIN, 0.062, 0.05, l.bottom);
        leg_low.style(hex(0x1c1816), mat::VINYL, 0.0).bbox(Vec3::new(-0.055, -SHIN - 0.05, -0.17), Vec3::new(0.055, -SHIN + 0.02, 0.06));
        let up = |g: Geo| GpuMesh::upload(gl, &g.finish());
        Ok(Self {
            head: up(h)?,
            hair: if have { Some(up(hair)?) } else { None },
            torso: up(torso)?,
            arm_up: up(arm_up)?,
            arm_low: up(arm_low)?,
            leg_up: up(leg_up)?,
            leg_low: up(leg_low)?,
            gear: if have_gear { Some(up(gear)?) } else { None },
            look: look.clone(),
        })
    }
}

/// Joint angles in radians. Positive pitch swings a limb forward (toward -Z).
#[derive(Clone, Copy, Debug, Default)]
pub struct Pose {
    /// Hips height above the root.
    pub hip: f32,
    pub lean: f32,
    pub head_yaw: f32,
    pub head_pitch: f32,
    pub arm_l: (f32, f32, f32),
    pub arm_r: (f32, f32, f32),
    pub leg_l: (f32, f32),
    pub leg_r: (f32, f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Stand,
    Walk,
    Sit,
    Eat,
    Talk,
    Impatient,
    Cook,
    Reach,
}

impl Pose {
    pub fn of(act: Act, t: f32, h: f32) -> Pose {
        let mut p = Pose { hip: HIP * h, ..Default::default() };
        let breathe = (t * 1.6).sin() * 0.012;
        match act {
            Act::Stand => {
                p.arm_l = (0.04 + breathe, 0.08, 0.15);
                p.arm_r = (0.04 - breathe, -0.08, 0.15);
                p.head_yaw = (t * 0.4).sin() * 0.25;
            }
            Act::Walk => {
                let s = (t * 6.5).sin();
                p.leg_l = (s * 0.65, (s.max(0.0)) * 0.7);
                p.leg_r = (-s * 0.65, ((-s).max(0.0)) * 0.7);
                p.arm_l = (-s * 0.5, 0.06, 0.25);
                p.arm_r = (s * 0.5, -0.06, 0.25);
                p.hip += ((t * 13.0).cos().abs() - 0.5) * 0.03;
                p.lean = 0.06;
            }
            Act::Sit => {
                p.hip = 0.0;
                p.leg_l = (1.5, 1.5);
                p.leg_r = (1.5, 1.5);
                p.arm_l = (0.5, 0.1, 1.2);
                p.arm_r = (0.5, -0.1, 1.2);
                p.head_yaw = (t * 0.3).sin() * 0.2;
                p.lean = 0.04 + breathe;
            }
            Act::Eat => {
                let c = (t * 1.3).sin();
                let up = (c * 0.5 + 0.5).powi(2);
                p.hip = 0.0;
                p.leg_l = (1.5, 1.5);
                p.leg_r = (1.5, 1.5);
                p.arm_l = (0.5, 0.1, 1.2);
                p.arm_r = (0.5 + 0.9 * up, -0.1, 1.3 + 0.8 * up);
                p.head_pitch = -0.12 * up + 0.1;
                p.lean = 0.12;
            }
            Act::Talk => {
                p.hip = 0.0;
                p.leg_l = (1.5, 1.5);
                p.leg_r = (1.5, 1.5);
                p.arm_l = (0.5, 0.1, 1.2);
                p.arm_r = (0.7 + 0.5 * (t * 2.3).sin(), -0.25, 1.3 + 0.4 * (t * 1.7).sin());
                p.head_yaw = (t * 0.7).sin() * 0.2;
                p.lean = 0.1;
            }
            Act::Impatient => {
                p.hip = 0.0;
                p.leg_l = (1.5 + (t * 6.0).sin() * 0.12, 1.5);
                p.leg_r = (1.5, 1.5);
                p.arm_l = (0.5, 0.1, 1.2);
                p.arm_r = (0.9 + 0.2 * (t * 7.0).sin(), -0.1, 1.6);
                p.head_yaw = (t * 1.6).sin() * 0.5;
            }
            Act::Cook => {
                p.arm_l = (0.7, 0.1, 1.2);
                p.arm_r = (0.9 + 0.25 * (t * 3.0).sin(), -0.1, 1.2);
                p.lean = 0.15;
                p.head_pitch = 0.25;
            }
            Act::Reach => {
                p.arm_r = (1.4, -0.1, 0.4);
                p.arm_l = (0.04, 0.08, 0.15);
                p.lean = 0.2;
            }
        }
        p
    }
}

#[derive(Default)]
pub struct Cache {
    kits: HashMap<String, Kit>,
}

fn key(l: &Look) -> String {
    format!("{:?}{:?}{:?}{:?}{:?}{:?}{:?}{:?}{}{}", l.skin, l.hair_col, l.hair, l.top, l.bottom, l.gear, l.gear_col, l.height, l.girth, l.height)
}

impl Cache {
    pub fn get(&mut self, gl: &glow::Context, l: &Look) -> &Kit {
        let k = key(l);
        self.kits.entry(k).or_insert_with(|| Kit::new(gl, l).expect("character kit"))
    }
}

/// Draws one person. `root` is the feet position and facing.
pub fn draw(g: &Gfx, gl: &glow::Context, kit: &Kit, root: Mat4, pose: &Pose, tint: [f32; 4], emissive: f32) {
    let h = kit.look.height;
    let w = kit.look.girth;
    let sc = |m: Mat4| m;
    let hip_world = root * Mat4::from_translation(Vec3::new(0.0, pose.hip, 0.0));
    // Legs hang from the hips; when seated the whole body sits at `root` height already.
    let torso_m = hip_world * Mat4::from_rotation_x(-pose.lean) * Mat4::from_scale(Vec3::new(1.0, h, 1.0));
    g.draw(gl, &kit.torso, &torso_m, tint, emissive);
    let shoulder_y = TORSO * h;
    let lean_m = hip_world * Mat4::from_rotation_x(-pose.lean);
    // Head.
    let head_m = lean_m * Mat4::from_translation(Vec3::new(0.0, shoulder_y + 0.27 * h, 0.0)) * Mat4::from_rotation_y(pose.head_yaw) * Mat4::from_rotation_x(pose.head_pitch);
    g.draw(gl, &kit.head, &head_m, tint, emissive);
    if let Some(m) = &kit.hair {
        g.draw(gl, m, &head_m, tint, emissive);
    }
    if let Some(m) = &kit.gear {
        let m2 = match kit.look.gear {
            Gear::Tie | Gear::Badge | Gear::Apron | Gear::Scarf => lean_m * Mat4::from_translation(Vec3::new(0.0, shoulder_y + 0.27 * h, 0.0)),
            _ => head_m,
        };
        g.draw(gl, m, &m2, tint, if kit.look.gear == Gear::Lamp { 3.0 } else { emissive });
    }
    // Arms.
    for (side, (a, s, e)) in [(-1.0f32, pose.arm_l), (1.0, pose.arm_r)] {
        let shoulder = lean_m * Mat4::from_translation(Vec3::new(side * 0.26 * w * 0.9, shoulder_y - 0.02, 0.0)) * Mat4::from_rotation_z(side * s) * Mat4::from_rotation_x(a);
        g.draw(gl, &kit.arm_up, &sc(shoulder * Mat4::from_scale(Vec3::new(1.0, h, 1.0))), tint, emissive);
        let elbow = shoulder * Mat4::from_translation(Vec3::new(0.0, -UARM * h, 0.0)) * Mat4::from_rotation_x(e);
        g.draw(gl, &kit.arm_low, &sc(elbow * Mat4::from_scale(Vec3::new(1.0, h, 1.0))), tint, emissive);
    }
    // Legs.
    for (side, (a, k)) in [(-1.0f32, pose.leg_l), (1.0, pose.leg_r)] {
        let hip = hip_world * Mat4::from_translation(Vec3::new(side * 0.1 * w, 0.0, 0.0)) * Mat4::from_rotation_x(a);
        g.draw(gl, &kit.leg_up, &(hip * Mat4::from_scale(Vec3::new(1.0, h, 1.0))), tint, emissive);
        let knee = hip * Mat4::from_translation(Vec3::new(0.0, -THIGH * h, 0.0)) * Mat4::from_rotation_x(-k);
        g.draw(gl, &kit.leg_low, &(knee * Mat4::from_scale(Vec3::new(1.0, h, 1.0))), tint, emissive);
    }
}

/// How tall the head sits above the feet when standing (for labels and aiming).
pub fn head_height(h: f32) -> f32 {
    (HIP + TORSO + 0.27) * h
}
