//! Saves are taken at the start of a day, when the house is calm.

use serde::{Deserialize, Serialize};

use super::guests::{GState, Posture};
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct GuestSave {
    pub state: u8,
    pub room: Option<RoomId>,
    pub warm: f32,
    pub full: f32,
    pub rest: f32,
    pub spirit: f32,
    pub chill: f32,
    pub trust: i32,
    pub greeted: bool,
    pub outcome: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct SaveData {
    pub day: u32,
    pub wood: i32,
    pub food: i32,
    pub linen: i32,
    pub oil: i32,
    pub lamp: f32,
    pub lamp_dark: f32,
    pub flags: Vec<(String, i32)>,
    pub seen: Vec<String>,
    pub drawer: Vec<Item>,
    pub guests: Vec<GuestSave>,
    pub fuel: Vec<f32>,
    pub temps: Vec<f32>,
    pub guide_on: bool,
    pub guide_step: usize,
    pub logs_burned: u32,
}

impl SaveData {
    pub fn summary(&self) -> String {
        let g = self.guests.iter().filter(|g| g.state == 3).count();
        format!("Day {}  {} guest{}", self.day, g, if g == 1 { "" } else { "s" })
    }
}

fn st_u8(s: GState) -> u8 {
    match s {
        GState::Away => 0,
        GState::Knocking => 1,
        GState::Waiting => 2,
        GState::Staying => 3,
        GState::Gone => 4,
    }
}

impl Sim {
    pub fn snapshot(&self) -> SaveData {
        SaveData {
            day: self.day,
            wood: self.stock.wood,
            food: self.stock.food,
            linen: self.stock.linen,
            oil: self.stock.oil,
            lamp: self.lamp,
            lamp_dark: self.lamp_dark,
            flags: self.flags.0.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            seen: self.seen.clone(),
            drawer: self.drawer.clone(),
            guests: self
                .guests
                .iter()
                .map(|g| GuestSave { state: st_u8(g.state), room: g.room, warm: g.warm, full: g.full, rest: g.rest, spirit: g.spirit, chill: g.chill, trust: g.trust, greeted: g.greeted, outcome: g.outcome })
                .collect(),
            fuel: self.rooms.iter().map(|r| r.fuel).collect(),
            temps: self.rooms.iter().map(|r| r.temp).collect(),
            guide_on: self.guide_on,
            guide_step: self.guide_step,
            logs_burned: self.stats.logs_burned,
        }
    }

    pub fn restore(story: Story, s: &SaveData) -> Self {
        let mut sim = Sim::new(story);
        sim.flags = Flags::default();
        for (k, v) in &s.flags {
            sim.flags.set(k, *v);
        }
        sim.seen = s.seen.clone();
        sim.drawer = s.drawer.clone();
        sim.begin_day(s.day.max(1));
        sim.stock.wood = s.wood;
        sim.stock.food = s.food;
        sim.stock.linen = s.linen;
        sim.stock.oil = s.oil;
        sim.lamp = s.lamp;
        sim.lamp_dark = s.lamp_dark;
        sim.guide_on = s.guide_on;
        sim.guide_step = s.guide_step;
        sim.stats.logs_burned = s.logs_burned;
        for (i, r) in sim.rooms.iter_mut().enumerate() {
            if let Some(f) = s.fuel.get(i) {
                r.fuel = *f;
            }
            if let Some(t) = s.temps.get(i) {
                r.temp = *t;
            }
        }
        for (i, gs) in s.guests.iter().enumerate().take(sim.guests.len()) {
            let id = sim.guests[i].id;
            let (state, room) = (gs.state, gs.room);
            {
                let g = &mut sim.guests[i];
                g.warm = gs.warm;
                g.full = gs.full;
                g.rest = gs.rest;
                g.spirit = gs.spirit;
                g.chill = gs.chill;
                g.trust = gs.trust;
                g.greeted = gs.greeted;
                g.outcome = gs.outcome;
                g.state = match state {
                    3 => GState::Staying,
                    4 => GState::Gone,
                    _ => GState::Away,
                };
                g.room = room;
            }
            if state == 3 {
                if let Some(r) = room {
                    sim.room_mut(r).tenant = Some(id);
                    sim.room_mut(r).era = id.def().era;
                    let c = crate::furnish::room_chair(r);
                    let g = &mut sim.guests[i];
                    g.pos = c.pos;
                    g.yaw = c.yaw;
                    g.posture = Posture::Sit;
                    g.arriving_at = None;
                }
            } else if state == 4 {
                sim.guests[i].arriving_at = None;
            }
        }
        sim.phase = Phase::Play;
        sim
    }
}
