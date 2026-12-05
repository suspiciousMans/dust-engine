//! The four companions: look, animation and follow behaviour.

use dust_engine::follow::{follow_step, heading_of, FollowTuning, PartyTrail};
use dust_engine::glam::{Quat, Vec3};

use crate::world::{Part, World};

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

    /// Local-space parts for this frame (`t` = seconds, drives idle/walk swing).
    pub fn parts(&self, t: f32) -> Vec<Part> {
        let stride = t * 9.0 + self.slot_gap;
        match self.kind {
            Kind::Wizard => crate::cast::wizard(t, self.moving, self.slot_gap),
            Kind::Brannoc => crate::cast::brannoc(stride, self.moving, t),
            Kind::Wren => crate::cast::wren(stride, self.moving, t),
            Kind::Hollow => {
                let mut p = crate::cast::hollow(t);
                let lift = 0.5 + (t * 1.1).sin() * 0.25;
                for part in &mut p {
                    part.local = dust_engine::glam::Mat4::from_translation(Vec3::new(0.0, lift, 0.0)) * part.local;
                }
                p
            }
        }
    }

    /// World position of this companion's carried light, if any.
    pub fn light(&self) -> Option<Vec3> {
        (self.kind == Kind::Wizard).then(|| self.pos + Quat::from_rotation_y(self.yaw) * crate::cast::WIZARD_LANTERN)
    }
}
