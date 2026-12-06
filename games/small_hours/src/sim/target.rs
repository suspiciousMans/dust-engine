//! What the player is looking at: picks the best thing within reach and says what pressing the button does.

use dust_engine::glam::Vec3;

use super::{CState, Focus, Sim};
use crate::layout::SpotKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Spot(SpotKind, usize),
    Customer(u32),
    Clear(usize),
    Benny,
}

/// What a prompt asks of the button.
pub struct Prompt {
    pub text: String,
    pub hold: bool,
    pub ok: bool,
}

impl Prompt {
    pub fn tap(text: impl Into<String>, ok: bool) -> Option<Prompt> {
        Some(Prompt { text: text.into(), hold: false, ok })
    }
    pub fn hold(text: impl Into<String>, ok: bool) -> Option<Prompt> {
        Some(Prompt { text: text.into(), hold: true, ok })
    }
}

impl Sim {
    /// The point a target is centred on, for aiming and for the prompt's on-screen anchor.
    pub fn target_point(&self, t: Target) -> Vec3 {
        match t {
            Target::Spot(k, s) => self.spot_def(k, s).map(|d| d.pos).unwrap_or(Vec3::ZERO),
            Target::Customer(id) => self.customer(id).map(|c| Vec3::new(c.pos.x, c.pos.y + if c.seated() { 1.05 } else { 1.4 }, c.pos.z)).unwrap_or(Vec3::ZERO),
            Target::Clear(seat) => self.seats[seat].plate + Vec3::new(0.0, 0.1, 0.0),
            Target::Benny => self.benny_pos + Vec3::new(0.0, 1.3, 0.0),
        }
    }

    pub fn prompt_for(&self, t: Target) -> Option<Prompt> {
        match t {
            Target::Spot(k, s) => self.spot_prompt(k, s),
            Target::Customer(id) => self.customer_prompt(id),
            Target::Clear(seat) => self.clear_prompt(seat),
            Target::Benny => self.benny_prompt(),
        }
    }

    fn candidates(&self) -> Vec<(Target, Vec3, f32, f32)> {
        // (target, point, radius, reach)
        let mut v = Vec::new();
        for d in &self.spots {
            v.push((Target::Spot(d.kind, d.slot), d.pos, d.radius, 2.4));
        }
        for c in &self.customers {
            if matches!(c.state, CState::Leaving) || c.fade < 0.5 {
                continue;
            }
            let reach = if c.seated() { self.seats[c.seat].reach } else { 2.4 };
            v.push((Target::Customer(c.id), self.target_point(Target::Customer(c.id)), 0.55, reach));
        }
        for (i, s) in self.seat_state.iter().enumerate() {
            if s.left.is_some() {
                v.push((Target::Clear(i), self.target_point(Target::Clear(i)), 0.5, self.seats[i].reach));
            }
        }
        v.push((Target::Benny, self.target_point(Target::Benny), 0.6, 2.8));
        v
    }

    /// Chooses what the crosshair is on. A forgiving cone, so a controller aims fine.
    pub fn compute_focus(&self) -> Option<Focus> {
        let eye = self.player.eye();
        let fwd = self.player.forward();
        let mut best: Option<(f32, Target, Prompt, Vec3)> = None;
        for (t, p, r, reach) in self.candidates() {
            let v = p - eye;
            let d = v.length();
            if d > reach || d < 0.01 {
                continue;
            }
            let along = v.dot(fwd);
            if along <= 0.05 {
                continue;
            }
            let lateral = (v - fwd * along).length();
            let cone = r + 0.14 * d;
            if lateral > cone {
                continue;
            }
            let Some(prompt) = self.prompt_for(t) else { continue };
            let score = lateral / cone + d * 0.04 - if prompt.ok { 0.05 } else { 0.0 };
            if best.as_ref().map_or(true, |b| score < b.0) {
                best = Some((score, t, prompt, p));
            }
        }
        best.map(|(_, t, p, at)| Focus { target: t, text: p.text, hold: p.hold, ok: p.ok, at })
    }
}
