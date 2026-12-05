//! The cast, posed: assembles each character's sculpted models into a
//! `Vec<Part>` for the current frame (walk swing, idle breathing, wing flap).

use dust_engine::glam::{Mat4, Quat, Vec3};

use crate::models::Model;
use crate::world::{part, Part, Shape};

const WHITE: [f32; 3] = [1.0, 1.0, 1.0];

fn mp(m: Model, pos: Vec3, rot: Quat) -> Part {
    part(Shape::Model(m), pos, rot, Vec3::ONE, WHITE, 0.0)
}

fn glow(m: Model, pos: Vec3, rot: Quat, scale: Vec3, emissive: f32) -> Part {
    part(Shape::Model(m), pos, rot, scale, WHITE, emissive)
}

/// Swing about X for a limb hanging along -Y from `at`.
fn swing(m: Model, at: Vec3, angle: f32) -> Part {
    mp(m, at, Quat::from_rotation_x(angle))
}

/// Points a limb's -Y axis along `dir`.
fn aim(m: Model, at: Vec3, dir: Vec3) -> Part {
    mp(m, at, Quat::from_rotation_arc(-Vec3::Y, dir.normalize()))
}

fn gait(stride: f32, moving: bool, t: f32, amp: f32) -> (f32, f32) {
    if moving {
        let s = stride.sin();
        (s * amp, -s * amp)
    } else {
        let b = (t * 1.3).sin() * 0.02;
        (b, -b)
    }
}

/// The Walker, standing 1.85 tall, facing -Z.
pub fn walker(stride: f32, moving: bool, t: f32) -> Vec<Part> {
    let (a, b) = gait(stride, moving, t, 0.55);
    let sway = if moving { 0.0 } else { (t * 1.1).sin() * 0.02 };
    vec![
        mp(Model::WalkerBody, Vec3::ZERO, Quat::from_rotation_x(sway)),
        mp(Model::WalkerHead, Vec3::ZERO, Quat::IDENTITY),
        glow(Model::Eyes, Vec3::new(0.0, 1.73, -0.235), Quat::IDENTITY, Vec3::ONE, 2.4),
        swing(Model::WalkerArm, Vec3::new(-0.35, 1.42, 0.0), b * 0.9),
        swing(Model::WalkerArm, Vec3::new(0.35, 1.42, 0.0), a * 0.9),
        swing(Model::WalkerLeg, Vec3::new(-0.11, 0.8, 0.0), a),
        swing(Model::WalkerLeg, Vec3::new(0.11, 0.8, 0.0), b),
    ]
}

/// Lantern position relative to the Wizard's feet (for the light it carries).
pub const WIZARD_LANTERN: Vec3 = Vec3::new(1.25, 3.04, 0.1);

pub fn wizard(t: f32, moving: bool, phase: f32) -> Vec<Part> {
    let s = if moving { (t * 7.0 + phase).sin() * 0.05 } else { 0.0 };
    let sway = (t * 1.1 + phase).sin() * 0.03;
    let staff_foot = Vec3::new(0.75, 0.0, 0.1);
    let swing_l = (t * 1.5 + phase).sin() * 0.04;
    vec![
        mp(Model::WizardRobe, Vec3::ZERO, Quat::from_rotation_z(s)),
        mp(Model::WizardHood, Vec3::ZERO, Quat::from_rotation_z(s)),
        mp(Model::WizardArm, Vec3::new(-0.58, 2.12, 0.0), Quat::from_rotation_x(swing_l) * Quat::from_rotation_z(-0.08)),
        aim(Model::WizardArm, Vec3::new(0.58, 2.12, 0.0), Vec3::new(0.2, -0.75, -0.1)),
        mp(Model::WizardStaff, staff_foot, Quat::from_rotation_z(-sway * 0.5)),
        mp(Model::Lantern, staff_foot + Vec3::new(0.5, 3.36, 0.0), Quat::from_rotation_z(sway)),
        glow(Model::Flame, staff_foot + Vec3::new(0.5, 2.92, 0.0), Quat::IDENTITY, Vec3::new(0.2, 0.22, 0.2) * (1.0 + 0.12 * (t * 13.0 + phase).sin()), 3.2),
    ]
}

pub fn brannoc(stride: f32, moving: bool, t: f32) -> Vec<Part> {
    let (a, b) = gait(stride, moving, t, 0.5);
    let breathe = (t * 1.2).sin() * 0.008;
    vec![
        mp(Model::BrannocTorso, Vec3::new(0.0, breathe, 0.0), Quat::IDENTITY),
        mp(Model::BrannocHelm, Vec3::new(0.0, breathe * 1.5, 0.0), Quat::IDENTITY),
        swing(Model::BrannocLeg, Vec3::new(-0.2, 0.98, 0.0), a),
        swing(Model::BrannocLeg, Vec3::new(0.2, 0.98, 0.0), b),
        // Sword arm swings; the shield arm is held across the body.
        swing(Model::BrannocArm, Vec3::new(0.64, 1.7, 0.0), b * 0.7),
        aim(Model::BrannocArm, Vec3::new(-0.64, 1.7, 0.0), Vec3::new(0.1, -0.5, -0.8)),
        mp(Model::BrannocShield, Vec3::new(-0.72, 1.3, -0.3), Quat::from_rotation_y(0.35) * Quat::from_rotation_z(0.08)),
        mp(Model::BrannocSword, Vec3::new(0.46, 1.1, 0.12), Quat::from_rotation_z(0.12) * Quat::from_rotation_x(-0.1 + a * 0.15)),
    ]
}

pub fn wren(stride: f32, moving: bool, t: f32) -> Vec<Part> {
    let (a, b) = gait(stride * 1.3, moving, t, 0.6);
    let rat_bob = if moving { (stride * 2.0).sin() * 0.01 } else { (t * 3.0).sin() * 0.006 };
    vec![
        mp(Model::WrenBody, Vec3::ZERO, Quat::IDENTITY),
        mp(Model::WrenHead, Vec3::ZERO, Quat::IDENTITY),
        glow(Model::Eyes, Vec3::new(0.0, 1.18, -0.115), Quat::IDENTITY, Vec3::splat(0.5), 2.2),
        swing(Model::WrenArm, Vec3::new(-0.23, 0.97, 0.0), b * 0.8),
        swing(Model::WrenArm, Vec3::new(0.23, 0.97, 0.0), a * 0.8),
        swing(Model::WrenLeg, Vec3::new(-0.08, 0.4, 0.0), a),
        swing(Model::WrenLeg, Vec3::new(0.08, 0.4, 0.0), b),
        mp(Model::Rat, Vec3::new(-0.2, 1.08 + rat_bob, 0.04), Quat::from_rotation_y(0.3)),
    ]
}

pub fn hollow(t: f32) -> Vec<Part> {
    let flap = (t * 5.0).sin() * 0.5;
    let rise = Quat::from_rotation_z(0.25 + flap * 0.55);
    let mut p = vec![mp(Model::HollowBody, Vec3::ZERO, Quat::from_rotation_x((t * 1.3).sin() * 0.03))];
    p.push(glow(Model::HollowWing, Vec3::new(0.14, 1.95, 0.14), rise, Vec3::ONE, 0.3));
    p.push(glow(Model::HollowWing, Vec3::new(-0.14, 1.95, 0.14), Quat::from_rotation_y(std::f32::consts::PI) * rise, Vec3::ONE, 0.3));
    p[0].emissive = 0.25;
    p
}

/// A pale soldier ghost scaled to `height` (about 1.95 at scale 1).
pub fn ghost(height: f32) -> Vec<Part> {
    let k = height / 2.0;
    vec![
        part(Shape::Model(Model::Soldier), Vec3::ZERO, Quat::IDENTITY, Vec3::splat(k), [0.55, 0.75, 1.0], 0.0),
        part(Shape::Model(Model::Eyes), Vec3::new(0.0, 1.88 * k, -0.2 * k), Quat::IDENTITY, Vec3::splat(k * 0.9), WHITE, 2.4),
    ]
}

/// A tall watcher, `height` ~ 3.2; `eyes` lights the two pale points.
pub fn watcher(height: f32, eyes: bool) -> Vec<Part> {
    let k = height / 3.2;
    let mut v = vec![part(Shape::Model(Model::Watcher), Vec3::ZERO, Quat::IDENTITY, Vec3::splat(k), WHITE, 0.0)];
    if eyes {
        v.push(part(Shape::Model(Model::Eyes), Vec3::new(0.0, 3.14 * k, -0.14 * k), Quat::IDENTITY, Vec3::splat(k * 1.1), WHITE, 3.0));
    }
    v
}

pub fn identity() -> Mat4 {
    Mat4::IDENTITY
}
