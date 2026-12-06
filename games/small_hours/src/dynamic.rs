//! Everything the sim moves: people, plates, food on the line, the held tray, signs.

use std::collections::HashMap;

use dust_engine::glam::{Mat4, Vec3};
use dust_engine::glow;
use dust_engine::mesh::GpuMesh;

use crate::cast;
use crate::chars::{self, Act, Cache, Pose};
use crate::geo::{hex, mat, Geo};
use crate::gfx::Gfx;
use crate::items::{Item, Quality};
use crate::layout::*;
use crate::props;
use crate::sim::{CState, Sim, Who};

pub struct Dynamic {
    chars: Cache,
    items: HashMap<Item, GpuMesh>,
    dirty: GpuMesh,
    bills: GpuMesh,
    keep: GpuMesh,
    open_sign: GpuMesh,
    pole_sign: GpuMesh,
}

fn tint_for(q: Quality) -> [f32; 4] {
    match q {
        Quality::Perfect => [1.0, 1.0, 1.0, 1.0],
        Quality::Fine => [0.85, 0.8, 0.7, 1.0],
        Quality::Burnt => [0.22, 0.18, 0.16, 1.0],
    }
}

impl Dynamic {
    pub fn new(gl: &glow::Context) -> anyhow::Result<Self> {
        let mut items = HashMap::new();
        for it in Item::ALL {
            items.insert(it, GpuMesh::upload(gl, &props::item_geo(it).finish())?);
        }
        let mut open = Geo::new();
        open.style(hex(0xff4d6a), mat::PLAIN, 1.0);
        props::centered_text(&mut open, "OPEN", 0.045, 0.02);
        let mut pole = Geo::new();
        pole.style(hex(0xff4d6a), mat::PLAIN, 1.0);
        props::centered_text(&mut pole, "DOTS", 0.5, 0.2);
        Ok(Self {
            chars: Cache::default(),
            items,
            dirty: GpuMesh::upload(gl, &props::dirty_geo().finish())?,
            bills: GpuMesh::upload(gl, &props::bills_geo().finish())?,
            keep: GpuMesh::upload(gl, &props::keepsake_geo().finish())?,
            open_sign: GpuMesh::upload(gl, &open.finish())?,
            pole_sign: GpuMesh::upload(gl, &pole.finish())?,
        })
    }

    fn look(who: Who) -> cast::Look {
        match who {
            Who::Regular(i) => (cast::REGULARS[i].look)(),
            Who::Stranger(k) => cast::stranger_look(k),
            Who::Miner(k) => cast::miner_look(k),
        }
    }

    /// Opaque things first.
    pub fn draw(&mut self, gl: &glow::Context, g: &Gfx, sim: &Sim, t: f32) {
        let white = [1.0, 1.0, 1.0, 1.0];
        let flick = if sim.flicker_t > 0.0 { ((t * 40.0).sin() > 0.0) as i32 as f32 } else { 1.0 };
        let on = if sim.blackout { 0.0 } else { flick };
        g.draw(gl, &self.open_sign, &Mat4::from_translation(Vec3::new(-4.3, 2.0, Z_FRONT - 0.2)), white, 1.6 * on + 0.15);
        g.draw(gl, &self.pole_sign, &(Mat4::from_translation(Vec3::new(-14.0, 5.0, 13.0)) * Mat4::from_rotation_y(std::f32::consts::PI)), white, 1.4 * on + 0.1);
        for d in &sim.spots {
            let cook = match d.kind {
                SpotKind::Grill => sim.st.grill.get(d.slot).copied().flatten(),
                SpotKind::Fryer => sim.st.fryer.get(d.slot).copied().flatten(),
                SpotKind::Toaster => sim.st.toaster.get(d.slot).copied().flatten(),
                SpotKind::Oven => sim.st.oven,
                _ => None,
            };
            if let Some(c) = cook {
                let col = match sim.cook_quality(c.item, c.t) {
                    None => [1.0, 0.7, 0.7, 1.0],
                    Some(q) => tint_for(q),
                };
                g.draw(gl, &self.items[&c.item], &Mat4::from_translation(d.pos), col, 0.0);
            }
        }
        for (i, st) in sim.seat_state.iter().enumerate() {
            let p = sim.seats[i].plate;
            if let Some(l) = st.left {
                if l.plates > 0 || l.cups > 0 {
                    g.draw(gl, &self.dirty, &Mat4::from_translation(p), white, 0.0);
                }
                if l.cash > 0 {
                    g.draw(gl, &self.bills, &Mat4::from_translation(p + Vec3::new(0.18, 0.0, 0.0)), white, 0.0);
                }
                if l.keepsake {
                    g.draw(gl, &self.keep, &Mat4::from_translation(p + Vec3::new(-0.18, 0.0, 0.0)), white, 0.8);
                }
            }
        }
        for c in &sim.customers {
            if let CState::Eating(_) = c.state {
                for (k, h) in c.got.iter().enumerate() {
                    let p = sim.seats[c.seat].plate + Vec3::new((k as f32 - 0.5) * 0.2, 0.0, 0.0);
                    g.draw(gl, &self.items[&h.item], &Mat4::from_translation(p), tint_for(h.q), 0.0);
                }
            }
        }
        let benny = cast::benny_look();
        let kit = self.chars.get(gl, &benny);
        let act = if sim.benny_talk { Act::Talk } else { Act::Cook };
        let pose = Pose::of(act, t, benny.height);
        chars::draw(g, gl, kit, Mat4::from_translation(sim.benny_pos) * Mat4::from_rotation_y(sim.benny_yaw), &pose, [0.88, 0.95, 1.0, 1.0], 0.0);
        for c in &sim.customers {
            if matches!(c.who, Who::Miner(_)) {
                continue;
            }
            self.person(gl, g, c, t, 1.0);
        }
    }

    fn person(&mut self, gl: &glow::Context, g: &Gfx, c: &crate::sim::Customer, t: f32, alpha: f32) {
        let look = Self::look(c.who);
        let moving = matches!(c.state, CState::Walking | CState::Leaving);
        let act = match c.state {
            _ if moving => Act::Walk,
            CState::Eating(_) => Act::Eat,
            _ if c.wants_talk => Act::Talk,
            CState::Seated | CState::Waiting if c.patience < c.patience_max * 0.3 => Act::Impatient,
            _ => Act::Sit,
        };
        let pose = Pose::of(act, t + c.anim, look.height);
        let kit = self.chars.get(gl, &look);
        let root = Mat4::from_translation(c.pos) * Mat4::from_rotation_y(c.yaw);
        let ghost = matches!(c.who, Who::Miner(_));
        let tint = if ghost { [0.6, 0.95, 1.0, alpha] } else { [1.0, 1.0, 1.0, alpha] };
        chars::draw(g, gl, kit, root, &pose, tint, if ghost { 0.35 } else { 0.0 });
    }

    /// The quiet ones, drawn translucent after the opaque pass.
    pub fn draw_ghosts(&mut self, gl: &glow::Context, g: &Gfx, sim: &Sim, t: f32) {
        for c in &sim.customers {
            if matches!(c.who, Who::Miner(_)) && c.fade > 0.01 {
                self.person(gl, g, c, t, 0.78 * c.fade);
            }
        }
    }

    /// Held plates and cups at the lower edge of the view.
    pub fn draw_held(&mut self, gl: &glow::Context, g: &Gfx, sim: &Sim, eye: Vec3, fwd: Vec3) {
        let right = fwd.cross(Vec3::Y).normalize_or_zero();
        let up = right.cross(fwd).normalize_or_zero();
        for (i, h) in sim.hands.iter().enumerate() {
            let k = i as f32 - (sim.hands.len() as f32 - 1.0) * 0.5;
            let p = eye + fwd * 0.55 + right * (0.2 + k * 0.17) - up * 0.24;
            let m = Mat4::from_translation(p) * Mat4::from_scale(Vec3::splat(1.8));
            g.draw(gl, &self.items[&h.item], &m, tint_for(h.q), 0.0);
        }
    }
}
