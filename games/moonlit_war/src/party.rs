//! The four companions: look, animation and follow behaviour.

use dust_engine::follow::{follow_step, heading_of, FollowTuning, PartyTrail};
use dust_engine::glam::{Quat, Vec3};

use crate::world::{part, figure_parts, Part, Shape, World};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Wizard,
    Brannoc,
    Wren,
    Hollow,
}

pub struct Companion {
    pub kind: Kind,
    pub pos: Vec3,
    pub yaw: f32,
    pub moving: bool,
    pub slot_gap: f32,
    /// Sideways offset from the walked path, so the party fans out instead of
    /// queueing in a line between the camera and the player.
    pub lateral: f32,
}

impl Companion {
    pub fn new(kind: Kind, pos: Vec3, slot_gap: f32, lateral: f32) -> Self {
        Self { kind, pos, yaw: 0.0, moving: false, slot_gap, lateral }
    }

    pub fn update(&mut self, world: &World, trail: &PartyTrail, dt: f32, tune: &FollowTuning, formation: Option<Vec3>) {
        let at = trail.point_behind(self.slot_gap);
        let ahead = trail.point_behind((self.slot_gap - 0.8).max(0.0));
        let tangent = Vec3::new(ahead.x - at.x, 0.0, ahead.z - at.z);
        let side = if tangent.length_squared() > 1e-6 { Vec3::new(tangent.z, 0.0, -tangent.x).normalize() } else { Vec3::X };
        let slot = formation.unwrap_or(at + side * self.lateral);
        let next = follow_step(self.pos, slot, dt, tune);
        let delta = next - self.pos;
        self.moving = delta.length_squared() > 1e-7;
        if let Some(h) = heading_of(delta) {
            // Turn smoothly toward the heading (shortest way round).
            let mut d = h - self.yaw;
            while d > std::f32::consts::PI {
                d -= std::f32::consts::TAU;
            }
            while d < -std::f32::consts::PI {
                d += std::f32::consts::TAU;
            }
            self.yaw += d * (dt * 8.0).min(1.0);
        }
        self.pos = Vec3::new(next.x, 0.0, next.z);
        self.pos.y = world.support(self.pos.x, self.pos.z, self.pos.y + 0.5);
    }

    /// Local-space parts for this frame (`t` = seconds, drives idle/walk bob).
    pub fn parts(&self, t: f32) -> Vec<Part> {
        let walk = if self.moving { (t * 9.0 + self.slot_gap).sin() * 0.06 } else { (t * 1.4 + self.slot_gap).sin() * 0.015 };
        let id = Quat::IDENTITY;
        let mut p = match self.kind {
            Kind::Wizard => {
                // Tall, hooded, face never shown. A staff with the lantern.
                let mut v = vec![
                    part(Shape::Cone, Vec3::new(0.0, 1.35, 0.0), id, Vec3::new(1.15, 2.7, 1.15), [0.08, 0.08, 0.2], 0.0),
                    part(Shape::Sphere, Vec3::new(0.0, 2.85, 0.0), id, Vec3::new(0.62, 0.78, 0.62), [0.03, 0.03, 0.06], 0.0),
                    part(Shape::Cone, Vec3::new(0.0, 3.25, 0.05), Quat::from_rotation_x(-0.25), Vec3::new(0.7, 0.9, 0.7), [0.08, 0.08, 0.2], 0.0),
                    part(Shape::Cylinder, Vec3::new(0.75, 1.5, 0.1), id, Vec3::new(0.09, 3.0, 0.09), [0.2, 0.14, 0.1], 0.0),
                    part(Shape::Sphere, Vec3::new(0.75, 3.1, 0.1), id, Vec3::splat(0.34), [1.0, 0.72, 0.38], 3.2),
                ];
                let _ = &mut v;
                v
            }
            Kind::Brannoc => vec![
                part(Shape::Cube, Vec3::new(0.0, 0.9, 0.0), id, Vec3::new(1.15, 1.4, 0.8), [0.33, 0.24, 0.18], 0.0),
                part(Shape::Cube, Vec3::new(0.0, 0.25, 0.0), id, Vec3::new(0.9, 0.5, 0.7), [0.28, 0.22, 0.2], 0.0),
                part(Shape::Cube, Vec3::new(0.0, 1.85, 0.0), id, Vec3::new(0.85, 0.7, 0.85), [0.4, 0.38, 0.4], 0.0),
                part(Shape::Cube, Vec3::new(0.0, 1.78, -0.45), id, Vec3::new(0.62, 0.1, 0.05), [0.0, 0.0, 0.0], 0.0),
                part(Shape::Sphere, Vec3::new(0.8, 1.5, 0.0), id, Vec3::new(0.7, 0.6, 0.6), [0.36, 0.3, 0.28], 0.0),
                part(Shape::Sphere, Vec3::new(-0.8, 1.5, 0.0), id, Vec3::new(0.7, 0.6, 0.6), [0.36, 0.3, 0.28], 0.0),
            ],
            Kind::Wren => {
                let mut v = figure_parts([0.34, 0.2, 0.16], 1.35, true);
                v.push(part(Shape::Cube, Vec3::new(0.35, 0.6, 0.25), id, Vec3::new(0.45, 0.4, 0.2), [0.36, 0.28, 0.2], 0.0));
                // The rat on her shoulder.
                v.push(part(Shape::Sphere, Vec3::new(-0.3, 1.1, 0.0), id, Vec3::new(0.2, 0.14, 0.3), [0.3, 0.27, 0.28], 0.0));
                v
            }
            Kind::Hollow => {
                let flap = (t * 5.0).sin() * 0.5;
                let wing = |s: f32| {
                    part(
                        Shape::Sphere,
                        Vec3::new(s * 0.95, 1.9 + flap * 0.1, 0.0),
                        Quat::from_rotation_z(s * (0.35 + flap)),
                        Vec3::new(1.7, 0.04, 1.3),
                        [0.40, 0.38, 0.52],
                        0.22,
                    )
                };
                vec![
                    part(Shape::Sphere, Vec3::new(0.0, 1.7, 0.0), id, Vec3::new(0.5, 0.95, 0.5), [0.36, 0.34, 0.46], 0.25),
                    part(Shape::Sphere, Vec3::new(0.0, 2.3, 0.0), id, Vec3::new(0.46, 0.5, 0.46), [0.5, 0.48, 0.62], 0.3),
                    part(Shape::Sphere, Vec3::new(-0.11, 2.34, -0.2), id, Vec3::splat(0.17), [0.02, 0.02, 0.05], 0.0),
                    part(Shape::Sphere, Vec3::new(0.11, 2.34, -0.2), id, Vec3::splat(0.17), [0.02, 0.02, 0.05], 0.0),
                    wing(1.0),
                    wing(-1.0),
                ]
            }
        };
        // Shared bob.
        let lift = walk + if self.kind == Kind::Hollow { 0.5 + (t * 1.1).sin() * 0.25 } else { 0.0 };
        for part in &mut p {
            part.local = dust_engine::glam::Mat4::from_translation(Vec3::new(0.0, lift, 0.0)) * part.local;
        }
        p
    }

    /// World position of this companion's carried light, if any.
    pub fn light(&self) -> Option<Vec3> {
        (self.kind == Kind::Wizard).then(|| self.pos + Quat::from_rotation_y(self.yaw) * Vec3::new(0.75, 3.1, 0.1))
    }
}
