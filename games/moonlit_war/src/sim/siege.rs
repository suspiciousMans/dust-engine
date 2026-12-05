//! The Long Night: when you try to sleep at the camp fire from the second night on, the
//! dark comes for the fire. Shades walk in from every side, the party has to hold the
//! fire until dawn with the specials, and anyone a shade touches goes down until a friend
//! stands beside them.

use super::coop::dist2;
use super::*;

/// One of the things walking in out of the dark.
#[derive(Clone, Copy, Debug)]
pub struct Shade {
    pub pos: Vec3,
    pub yaw: f32,
}

#[derive(Clone, Debug)]
pub struct Siege {
    /// Seconds the fire has been held.
    pub t: f32,
    pub dur: f32,
    /// How many shades come in all.
    pub total: u32,
    pub spawned: u32,
    pub spawn_t: f32,
    pub banished: u32,
    pub downs: u32,
    pub shades: Vec<Shade>,
}

/// Where each night's shades walk from, and how close counts as "at the fire".
pub const HOLD_RADIUS: f32 = 14.0;
const TOUCH: f32 = 1.7;
const SPAWN_RADIUS: f32 = 54.0;

impl Sim {
    pub fn is_down(&self, slot: usize) -> bool {
        self.downed.get(slot).map_or(false, |d| d.is_some())
    }

    pub fn siege_active(&self) -> bool {
        self.siege.is_some()
    }

    /// Fire-hold progress 0..1, how many were banished, and who is down (slot, revive progress).
    pub fn siege_view(&self) -> Option<(f32, u32, Vec<(usize, f32)>)> {
        let s = self.siege.as_ref()?;
        let down = (0..self.roster.len()).filter_map(|i| self.downed[i].map(|p| (i, p))).collect();
        Some(((s.t / s.dur).clamp(0.0, 1.0), s.banished, down))
    }

    /// Screenshot tour: a siege caught mid-fight, someone down.
    pub fn begin_siege_for_shot(&mut self) {
        self.begin_siege();
        let fire = self.fire_pos();
        if let Some(s) = self.siege.as_mut() {
            s.t = 14.0;
            s.banished = 3;
            for k in 0..6 {
                let a = k as f32 * 1.05 + 0.3;
                let r = 12.0 + k as f32 * 3.5;
                s.shades.push(Shade { pos: Vec3::new(fire.x + a.cos() * r, fire.y, fire.z + a.sin() * r), yaw: a });
            }
        }
        self.downed[1] = Some(0.1);
    }

    pub(super) fn begin_siege(&mut self) {
        let n = self.night.min(6);
        let total = (5 + 2 * n).min(15);
        self.siege = Some(Siege { t: 0.0, dur: 40.0 + 4.0 * n as f32, total, spawned: 0, spawn_t: 3.0, banished: 0, downs: 0, shades: Vec::new() });
        self.downed = [None; 4];
        self.events.push(Event::SiegeStart);
        self.say("", crate::notes::SIEGE_START[(n as usize).min(crate::notes::SIEGE_START.len() - 1)], 6.0);
        self.flare_tip = true;
    }

    /// The shades the party's flare or beacon reached are gone; they come back no more.
    pub(super) fn banish_shades(&mut self, at: Vec3, radius: f32) {
        let Some(s) = self.siege.as_mut() else { return };
        let before = s.shades.len();
        s.shades.retain(|sh| dist2(sh.pos, at) >= radius);
        let gone = (before - s.shades.len()) as u32;
        if gone > 0 {
            s.banished += gone;
            self.events.push(Event::Banished);
        }
    }

    fn scampering(&self, slot: usize) -> bool {
        self.roster[slot] == Kind::Wren && self.body(slot).map_or(false, |b| b.skill.active > 0.0)
    }

    pub(super) fn update_siege(&mut self, dt: f32) {
        let Some(mut s) = self.siege.take() else { return };
        let fire = self.fire_pos();
        let n = self.roster.len().min(4);
        // The fire only burns while somebody who can still stand is beside it.
        let holding = (0..n).any(|i| !self.is_down(i) && dist2(self.pos_of(i), fire) < HOLD_RADIUS);
        s.t = (s.t + if holding { dt } else { -0.5 * dt }).max(0.0);
        // New shades arrive from around the ring.
        s.spawn_t -= dt;
        if s.spawned < s.total && s.spawn_t <= 0.0 {
            let a = s.spawned as f32 * 2.399 + self.night as f32 * 0.7;
            let x = fire.x + a.cos() * SPAWN_RADIUS;
            let z = fire.z + a.sin() * SPAWN_RADIUS;
            let y = self.world.map.height_at(x, z);
            s.shades.push(Shade { pos: Vec3::new(x, y, z), yaw: 0.0 });
            s.spawned += 1;
            s.spawn_t = (s.dur * 0.75 / s.total as f32).max(1.0);
        }
        // They walk straight at the nearest one still standing, or at the fire.
        let speed = 3.2 + 0.3 * self.night.min(6) as f32;
        let mut touched: Vec<usize> = Vec::new();
        let mut spent: Vec<usize> = Vec::new();
        for (k, sh) in s.shades.iter_mut().enumerate() {
            let mut goal = fire;
            let mut best = f32::MAX;
            for i in 0..n {
                if self.downed[i].is_some() {
                    continue;
                }
                let d = dist2(self.pos_of(i), sh.pos);
                if d < best {
                    best = d;
                    goal = self.pos_of(i);
                }
            }
            let to = Vec2::new(goal.x - sh.pos.x, goal.z - sh.pos.z);
            let d = to.length();
            if d > 0.01 {
                sh.yaw = (-to.x).atan2(-to.y);
            }
            let held = self.brace_covers(sh.pos);
            if !held && d > 0.8 {
                let v = to / d * speed * dt;
                sh.pos.x += v.x;
                sh.pos.z += v.y;
                sh.pos.y = self.world.map.height_at(sh.pos.x, sh.pos.z);
            }
            for i in 0..n {
                if self.downed[i].is_none() && dist2(self.pos_of(i), sh.pos) < TOUCH && !self.sheltered(self.pos_of(i)) && !self.scampering(i) {
                    touched.push(i);
                    spent.push(k);
                    break;
                }
            }
        }
        for &k in spent.iter().rev() {
            s.shades.remove(k);
        }
        for i in touched {
            if self.downed[i].is_none() {
                self.downed[i] = Some(0.0);
                s.downs += 1;
                self.events.push(Event::Downed);
            }
        }
        // Friends pull each other up: anyone standing (or any companion) within reach.
        for i in 0..n {
            let Some(p) = self.downed[i] else { continue };
            let at = self.pos_of(i);
            let human = (0..n).any(|j| j != i && self.downed[j].is_none() && dist2(self.pos_of(j), at) < 3.5);
            let ai = self.party.iter().any(|c| c.human.is_none() && dist2(c.pos, at) < 3.5);
            let rate = if human { 1.0 / 1.6 } else if ai { 1.0 / 3.2 } else { 1.0 / 8.0 };
            let np = p + rate * dt;
            if np >= 1.0 {
                self.downed[i] = None;
                self.events.push(Event::Revived);
            } else {
                self.downed[i] = Some(np);
            }
        }
        let all_down = n > 1 && (0..n).all(|i| self.downed[i].is_some());
        let solo_worn = n == 1 && s.downs >= 4;
        if all_down || solo_worn {
            self.downed = [None; 4];
            self.siege_fails += 1;
            self.events.push(Event::SiegeLost);
            let line = if self.siege_fails >= 2 { "The dark loses interest, this once. Sleep, while it does." } else { "The fire gutters and lives. The dark steps back to gather itself. Try again." };
            self.say("", line, 6.0);
            return;
        }
        if s.t >= s.dur {
            self.downed = [None; 4];
            let night = self.night.min(31);
            self.sieges_won |= 1 << night;
            *self.flags.entry("sieges_held".to_string()).or_insert(0) += 1;
            self.events.push(Event::SiegeWon);
            let line = crate::notes::SIEGE_WON[(self.night as usize).min(crate::notes::SIEGE_WON.len() - 1)];
            self.say("", line, 7.0);
            self.rest = Some(0.0);
            return;
        }
        self.siege = Some(s);
    }
}
