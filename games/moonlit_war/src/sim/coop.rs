//! Couch co-op: up to four players, each steering one of the party. Slot 0 steers the leader's
//! body (`Sim::player`), the others steer companions. Everything here is windowless and tested.

use dust_engine::follow::{heading_of, PartyTrail};
use dust_engine::glam::{Quat, Vec2, Vec3};

use super::*;

/// How far apart players can wander before the dream pulls them up short.
pub const LEASH: f32 = 36.0;

/// One player's input for a frame (slot 0 uses the top-level `SimInput` fields).
#[derive(Clone, Copy, Default, Debug)]
pub struct PadInput {
    pub mv: Vec2,
    pub run: bool,
    pub interact: bool,
    pub ability: bool,
    pub special: bool,
    pub swap: bool,
    /// Conversation: move this player's choice up or down, and lock it in.
    pub nav: i32,
    pub confirm: bool,
}

impl SimInput {
    pub fn slot(&self, s: usize) -> PadInput {
        if s == 0 {
            PadInput { mv: self.mv, run: self.run, interact: self.interact, ability: self.ability, special: self.special, swap: self.swap, nav: self.nav, confirm: self.confirm }
        } else {
            self.others.get(s - 1).copied().unwrap_or_default()
        }
    }
}

/// Everything that makes a character move, whichever struct it lives in.
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub pos: Vec3,
    pub vy: f32,
    pub yaw: f32,
    pub stride: f32,
    pub moving: bool,
    pub skill: Skill,
}

impl Kind {
    pub const PLAYABLE: [Kind; 4] = [Kind::Walker, Kind::Wizard, Kind::Brannoc, Kind::Wren];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Walker => "The Walker",
            Kind::Wizard => "The Lantern Wizard",
            Kind::Brannoc => "Brannoc",
            Kind::Wren => "Wren",
            Kind::Hollow => "The Hollow",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Kind::Walker => "WALKER",
            Kind::Wizard => "WIZARD",
            Kind::Brannoc => "BRANNOC",
            Kind::Wren => "WREN",
            Kind::Hollow => "HOLLOW",
        }
    }

    /// One line on what they are for.
    pub fn role(self) -> &'static str {
        match self {
            Kind::Walker => "The heir. Hears the Hollow and follows it across the lake.",
            Kind::Wizard => "Keeps the lantern. Lights the paths, and the Crown field's four lights.",
            Kind::Brannoc => "Raises the shield wall over the broken spear shaft.",
            Kind::Wren => "Throws the line across the fallen bolt. Quick and small.",
            Kind::Hollow => "",
        }
    }

    /// The special move on the shoulder button.
    pub fn special_name(self) -> &'static str {
        match self {
            Kind::Walker => "Flare",
            Kind::Wizard => "Beacon",
            Kind::Brannoc => "Brace",
            Kind::Wren => "Scamper",
            Kind::Hollow => "",
        }
    }

    pub fn special_text(self) -> &'static str {
        match self {
            Kind::Walker => "Flare the lantern: watchers recoil and freeze.",
            Kind::Wizard => "Beacon: a wide, strong flare that holds them longer.",
            Kind::Brannoc => "Brace: raise the shield; watchers stall and no one near is taken.",
            Kind::Wren => "Scamper: a burst of speed to outrun anything.",
            Kind::Hollow => "",
        }
    }

    pub fn cooldown(self) -> f32 {
        match self {
            Kind::Walker => 10.0,
            Kind::Wizard => 16.0,
            Kind::Brannoc => 7.0,
            Kind::Wren => 5.0,
            Kind::Hollow => 1.0,
        }
    }

    pub fn speed(self) -> f32 {
        match self {
            Kind::Wren => 1.12,
            Kind::Brannoc => 0.92,
            _ => 1.0,
        }
    }

    /// The colour the character's marker and card use.
    pub fn color(self) -> [f32; 3] {
        match self {
            Kind::Walker => [0.45, 0.85, 0.8],
            Kind::Wizard => [0.7, 0.55, 1.0],
            Kind::Brannoc => [0.95, 0.55, 0.4],
            Kind::Wren => [0.95, 0.8, 0.45],
            Kind::Hollow => [0.6, 0.8, 1.0],
        }
    }
}

/// Which character a span's story companion index stands for (the Hollow's lake crossing is the Walker's).
pub fn ability_owner(who: usize) -> Kind {
    match who {
        0 => Kind::Wizard,
        1 => Kind::Brannoc,
        2 => Kind::Wren,
        _ => Kind::Walker,
    }
}

pub(super) fn dist2(a: Vec3, b: Vec3) -> f32 {
    Vec2::new(a.x - b.x, a.z - b.z).length()
}

impl Sim {
    pub fn players(&self) -> usize {
        self.roster.len()
    }

    pub fn co_op(&self) -> bool {
        self.roster.len() > 1
    }

    fn comp_idx(&self, slot: usize) -> Option<usize> {
        if slot == 0 {
            None
        } else {
            self.party.iter().position(|c| c.human == Some(slot))
        }
    }

    pub fn body(&self, slot: usize) -> Option<Body> {
        if slot == 0 {
            let p = &self.player;
            return Some(Body { pos: p.pos, vy: p.vy, yaw: p.yaw, stride: p.stride, moving: p.moving, skill: p.skill });
        }
        let c = &self.party[self.comp_idx(slot)?];
        Some(Body { pos: c.pos, vy: c.vy, yaw: c.yaw, stride: c.stride, moving: c.moving, skill: c.skill })
    }

    pub fn set_body(&mut self, slot: usize, b: Body) {
        if slot == 0 {
            let p = &mut self.player;
            (p.pos, p.vy, p.yaw, p.stride, p.moving, p.skill) = (b.pos, b.vy, b.yaw, b.stride, b.moving, b.skill);
        } else if let Some(j) = self.comp_idx(slot) {
            let c = &mut self.party[j];
            (c.pos, c.vy, c.yaw, c.stride, c.moving, c.skill) = (b.pos, b.vy, b.yaw, b.stride, b.moving, b.skill);
        }
    }

    pub fn pos_of(&self, slot: usize) -> Vec3 {
        self.body(slot).map_or(self.player.pos, |b| b.pos)
    }

    /// Where every human-steered character stands.
    pub fn human_positions(&self) -> Vec<Vec3> {
        (0..self.roster.len()).map(|s| self.pos_of(s)).collect()
    }

    /// The point the shared camera looks at.
    pub fn focus(&self) -> Vec3 {
        let v = self.human_positions();
        v.iter().copied().sum::<Vec3>() / v.len().max(1) as f32
    }

    /// How far the players are strung out (the camera pulls back with it).
    pub fn spread(&self) -> f32 {
        let c = self.focus();
        self.human_positions().into_iter().map(|p| dist2(p, c)).fold(0.0, f32::max)
    }

    /// The kind of character slot `s` steers.
    pub fn kind_of(&self, slot: usize) -> Kind {
        self.roster.get(slot).copied().unwrap_or(Kind::Walker)
    }

    fn leash_blocked(&self, slot: usize, cur: Vec3, cand: Vec3) -> bool {
        (0..self.roster.len()).filter(|&s| s != slot).any(|s| {
            let q = self.pos_of(s);
            let dn = dist2(cand, q);
            dn > LEASH && dn > dist2(cur, q)
        })
    }

    /// One frame of walking for one body (collision, slopes, gravity). Returns the body and the
    /// distance walked.
    fn walk(&self, slot: usize, kind: Kind, mut b: Body, pi: &PadInput, dt: f32) -> (Body, f32) {
        let f = Vec3::new(-self.cam_yaw.sin(), 0.0, -self.cam_yaw.cos());
        let r = Vec3::new(self.cam_yaw.cos(), 0.0, -self.cam_yaw.sin());
        let mv = r * pi.mv.x + f * pi.mv.y;
        b.moving = mv.length_squared() > 1e-4;
        let lit = self.unlocked;
        let mut walked = 0.0;
        if b.moving {
            let dir = mv.normalize();
            let mut speed = if pi.run { PLAYER_SPEED * 1.7 } else { PLAYER_SPEED } * kind.speed();
            if b.skill.active > 0.0 {
                match kind {
                    Kind::Wren => speed *= 2.2,
                    Kind::Brannoc => speed *= 0.45,
                    _ => {}
                }
            }
            let step = dir * speed * dt * mv.length().min(1.0);
            let p = b.pos;
            for cand in [p + step, p + Vec3::new(step.x, 0.0, 0.0), p + Vec3::new(0.0, 0.0, step.z)] {
                if !self.world.blocked_with(cand.x, cand.z, p.y, lit) && !too_steep(&self.world, p, cand) && !self.gate_shut_at(cand.x, cand.z) && !self.leash_blocked(slot, p, cand) {
                    walked = Vec2::new(cand.x - p.x, cand.z - p.z).length();
                    b.pos.x = cand.x;
                    b.pos.z = cand.z;
                    break;
                }
            }
            if let Some(h) = heading_of(dir) {
                let mut d = h - b.yaw;
                while d > std::f32::consts::PI {
                    d -= std::f32::consts::TAU;
                }
                while d < -std::f32::consts::PI {
                    d += std::f32::consts::TAU;
                }
                b.yaw += d * (dt * 10.0).min(1.0);
            }
            b.stride += speed_stride(pi.run) * dt * (speed / PLAYER_SPEED).max(0.6);
        }
        let ground = self.world.support_with(b.pos.x, b.pos.z, b.pos.y, lit);
        if b.pos.y > ground + 0.02 {
            b.vy -= 24.0 * dt;
            b.pos.y = (b.pos.y + b.vy * dt).max(ground);
        } else {
            b.vy = 0.0;
            b.pos.y = ground;
        }
        (b, walked)
    }

    /// Every player's character walks.
    pub(super) fn update_bodies(&mut self, input: &SimInput, dt: f32) {
        for slot in 0..self.roster.len() {
            let Some(b) = self.body(slot) else { continue };
            let kind = self.roster[slot];
            let (nb, walked) = self.walk(slot, kind, b, &input.slot(slot), dt);
            if slot == 0 {
                self.walked += walked;
                if nb.moving && (b.stride * 0.5 / std::f32::consts::PI).floor() != (nb.stride * 0.5 / std::f32::consts::PI).floor() {
                    let on_platform = nb.pos.y - self.world.map.height_at(nb.pos.x, nb.pos.z) > 0.3;
                    self.events.push(Event::Footstep { metal: on_platform });
                }
            }
            self.set_body(slot, nb);
        }
        let p = self.player.pos;
        self.trail.record(p);
    }

    fn cast_flare(&mut self, at: Vec3, radius: f32, push: f32, stun: f32) {
        for i in 0..self.world.staring.len() {
            let (pos, home) = (self.world.staring[i].pos, self.world.staring[i].home);
            let away = Vec2::new(pos.x - at.x, pos.z - at.z);
            let d = away.length();
            if d < radius {
                let dir = if d > 0.01 { away / d } else { Vec2::X };
                let mut np = pos + Vec3::new(dir.x, 0.0, dir.y) * push;
                // Never push one past the point it would take to walk home.
                if Vec2::new(np.x - home.x, np.z - home.z).length() > 60.0 {
                    np = home;
                }
                np.y = self.world.map.height_at(np.x, np.z);
                self.world.staring[i].pos = np;
                self.world.staring[i].stun = stun;
            }
        }
        self.banish_shades(at, radius);
        self.flare_t = 1.0;
        self.flare_at = at;
        self.flare_r = radius * 1.6;
        self.idle_for = 0.0;
        self.events.push(Event::Flare);
    }

    /// Special moves: flare (Walker), beacon (Wizard), brace (Brannoc), scamper (Wren).
    pub(super) fn update_skills(&mut self, dt: f32, input: &SimInput) {
        self.flare_t = (self.flare_t - dt * 1.1).max(0.0);
        let can = self.phase == Phase::Play && self.dialogue.is_none() && self.echo.is_none() && self.rest.is_none();
        for slot in 0..self.roster.len() {
            let Some(mut b) = self.body(slot) else { continue };
            let kind = self.roster[slot];
            b.skill.cd = (b.skill.cd - dt).max(0.0);
            let was = b.skill.active;
            b.skill.active = (b.skill.active - dt).max(0.0);
            if kind == Kind::Brannoc && was > 0.0 && b.skill.active <= 0.0 {
                b.skill.cd = kind.cooldown();
            }
            if input.slot(slot).special && can {
                match kind {
                    Kind::Walker | Kind::Wizard if b.skill.cd <= 0.0 => {
                        let (radius, push, stun) = if kind == Kind::Wizard { (52.0, 26.0, 14.0) } else { (34.0, 18.0, 9.0) };
                        b.skill.cd = kind.cooldown();
                        self.cast_flare(b.pos + Vec3::new(0.0, 0.0, 0.0), radius, push, stun);
                    }
                    Kind::Brannoc => {
                        if was > 0.0 {
                            b.skill.active = 0.0;
                            b.skill.cd = kind.cooldown() * 0.5;
                        } else if b.skill.cd <= 0.0 {
                            b.skill.active = 5.0;
                            self.events.push(Event::Brace);
                        }
                    }
                    Kind::Wren if b.skill.cd <= 0.0 => {
                        b.skill.active = 1.4;
                        b.skill.cd = kind.cooldown() + 1.4;
                        self.events.push(Event::Scamper);
                    }
                    _ => {}
                }
            }
            if kind == Kind::Brannoc && b.skill.active > 0.0 {
                for s in &mut self.world.staring {
                    if dist2(s.pos, b.pos) < 16.0 {
                        s.stun = s.stun.max(0.5);
                    }
                }
            }
            self.set_body(slot, b);
        }
        for s in &mut self.world.staring {
            s.stun = (s.stun - dt).max(0.0);
        }
    }

    /// A braced Brannoc stands within 16 of `p`.
    pub fn brace_covers(&self, p: Vec3) -> bool {
        self.braced().any(|b| dist2(b, p) < 16.0)
    }

    /// Standing right behind a raised shield.
    pub fn sheltered(&self, p: Vec3) -> bool {
        self.braced().any(|b| dist2(b, p) < 8.0)
    }

    /// Position and facing of every raised shield, for drawing.
    pub fn shields(&self) -> Vec<(Vec3, f32)> {
        (0..self.roster.len()).filter(|&s| self.roster[s] == Kind::Brannoc).filter_map(|s| self.body(s)).filter(|b| b.skill.active > 0.0).map(|b| (b.pos, b.yaw)).collect()
    }

    fn braced(&self) -> impl Iterator<Item = Vec3> + '_ {
        (0..self.roster.len()).filter(|&s| self.roster[s] == Kind::Brannoc).filter_map(|s| self.body(s)).filter(|b| b.skill.active > 0.0).map(|b| b.pos)
    }

    /// (kind, how ready the special is 0..1, whether it is running) for the HUD.
    pub fn skill_view(&self, slot: usize) -> Option<(Kind, f32, bool)> {
        let b = self.body(slot)?;
        let kind = self.roster[slot];
        let ready = if b.skill.active > 0.0 { 1.0 } else { (1.0 - b.skill.cd / kind.cooldown().max(0.1)).clamp(0.0, 1.0) };
        Some((kind, ready, b.skill.active > 0.0))
    }

    pub fn can_lend(&self, slot: usize, span: usize) -> bool {
        if self.roster.len() < 2 {
            return true;
        }
        let owner = ability_owner(self.world.spans[span].who);
        !self.roster.contains(&owner) || self.roster[slot] == owner
    }

    fn reset_trail(&mut self) {
        let p = self.player.pos;
        let back = Quat::from_rotation_y(self.player.yaw) * Vec3::Z;
        let pts: Vec<Vec3> = (1..=24).map(|i| p + back * (i as f32 * 0.5)).rev().collect();
        let mut t = PartyTrail::new(pts[0], 0.4, 60.0);
        for q in pts.iter().skip(1) {
            t.record(*q);
        }
        t.record(p);
        self.trail = t;
    }

    pub(super) fn update_swaps(&mut self, input: &SimInput) {
        if self.phase != Phase::Play || self.dialogue.is_some() || self.echo.is_some() || self.rest.is_some() {
            return;
        }
        let n = self.roster.len();
        if let Some(slot) = (0..n).find(|&s| input.slot(s).swap) {
            if n >= 2 {
                self.swap_players(slot, (slot + 1) % n);
            } else {
                self.swap_solo();
            }
            self.events.push(Event::Swapped);
        }
    }

    /// Trade which character two players steer.
    pub fn swap_players(&mut self, a: usize, b: usize) {
        let (a, b) = (a.min(b), a.max(b));
        if a == b || b >= self.roster.len() {
            return;
        }
        if a == 0 {
            let Some(j) = self.comp_idx(b) else { return };
            self.swap_lead_with(j);
            self.roster.swap(0, b);
            self.party[j].kind = self.roster[b];
        } else {
            let (Some(ia), Some(ib)) = (self.comp_idx(a), self.comp_idx(b)) else { return };
            self.party[ia].human = Some(b);
            self.party[ib].human = Some(a);
            self.roster.swap(a, b);
        }
    }

    /// The leader's body trades places with companion `j` (content, not just the label).
    fn swap_lead_with(&mut self, j: usize) {
        let lead = self.body(0).unwrap();
        let c = &self.party[j];
        let cb = Body { pos: c.pos, vy: c.vy, yaw: c.yaw, stride: c.stride, moving: c.moving, skill: c.skill };
        let human = c.human;
        self.set_body(0, cb);
        let c = &mut self.party[j];
        (c.pos, c.vy, c.yaw, c.stride, c.moving, c.skill) = (lead.pos, lead.vy, lead.yaw, lead.stride, lead.moving, lead.skill);
        c.human = human;
        self.reset_trail();
        self.last_safe = self.player.pos;
    }

    /// Playing alone: take over the next companion.
    fn swap_solo(&mut self) {
        let order = Kind::PLAYABLE;
        let cur = order.iter().position(|&k| k == self.roster[0]).unwrap_or(0);
        for step in 1..order.len() {
            let want = order[(cur + step) % order.len()];
            if let Some(j) = self.party.iter().position(|c| c.kind == want && c.human.is_none()) {
                self.swap_lead_with(j);
                let old = self.roster[0];
                self.roster[0] = want;
                self.party[j].kind = old;
                return;
            }
        }
    }

    /// The dream deals the party again: everyone takes the next character along.
    pub fn shuffle_roles(&mut self) {
        for s in 1..self.roster.len() {
            self.swap_players(0, s);
        }
        self.events.push(Event::Shuffled);
    }

    /// Set who plays whom and start over.
    pub fn configure(&mut self, roster: &[Kind]) {
        let mut r: Vec<Kind> = Vec::new();
        for &k in roster {
            if k != Kind::Hollow && !r.contains(&k) && r.len() < 4 {
                r.push(k);
            }
        }
        if r.is_empty() {
            r.push(Kind::Walker);
        }
        self.roster = r;
        self.restart();
    }

    /// A new player picks up the first character nobody is playing. Returns their slot.
    pub fn join(&mut self) -> Option<usize> {
        if self.roster.len() >= 4 {
            return None;
        }
        for kind in [Kind::Wizard, Kind::Brannoc, Kind::Wren, Kind::Walker] {
            if self.roster.contains(&kind) {
                continue;
            }
            if let Some(j) = self.party.iter().position(|c| c.kind == kind && c.human.is_none()) {
                let slot = self.roster.len();
                self.roster.push(kind);
                self.party[j].human = Some(slot);
                self.events.push(Event::Joined);
                return Some(slot);
            }
        }
        None
    }

    /// A player leaves; their character goes back to following.
    pub fn release(&mut self, slot: usize) {
        if self.roster.len() < 2 || slot >= self.roster.len() {
            return;
        }
        let mut slot = slot;
        if slot == 0 {
            self.swap_players(0, 1);
            slot = 1;
        }
        if let Some(j) = self.comp_idx(slot) {
            self.party[j].human = None;
        }
        self.roster.remove(slot);
        for c in &mut self.party {
            if let Some(h) = c.human {
                if h > slot {
                    c.human = Some(h - 1);
                }
            }
        }
    }
}
