//! Rooms: temperature, stoves, lamps, beds, curtains; plus the kitchen
//! stations and the window lamp.

use super::*;
use crate::furnish::SpotKind;

#[derive(Clone, Debug)]
pub struct RoomState {
    pub id: RoomId,
    pub temp: f32,
    /// Seconds of burn left in the stove (0 = cold).
    pub fuel: f32,
    pub lamp_on: bool,
    pub curtains: bool,
    pub bed_made: bool,
    pub era: Era,
    pub tenant: Option<GuestId>,
}

impl RoomState {
    pub fn new(id: RoomId) -> Self {
        Self { id, temp: 6.0, fuel: 0.0, lamp_on: !matches!(id, RoomId::Yard | RoomId::Landing | RoomId::Woodshed | RoomId::Larder | RoomId::ClockRoom | RoomId::Linen), curtains: false, bed_made: false, era: Era::Plain, tenant: None }
    }
    pub fn burning(&self) -> bool {
        self.fuel > 0.0
    }
}

pub fn has_stove(r: RoomId) -> bool {
    STOVES.contains(&r)
}

/// Tuned so a fed stove holds its room near 20 C on a mild night.
const STOVE_K: f32 = 1.0;

fn stove_power(r: RoomId) -> f32 {
    loss(r) * 36.0 * 1.1 * 0.85 * stove_share(r)
}

fn stove_share(r: RoomId) -> f32 {
    match r {
        RoomId::Common => 2.1,
        RoomId::Kitchen => 1.8,
        RoomId::Foyer => 1.8,
        RoomId::Parlor => 1.3,
        _ => 1.3,
    }
}

#[allow(dead_code)]
fn old_power(r: RoomId) -> f32 {
    match r {
        RoomId::Common => 0.16,
        RoomId::Kitchen => 0.14,
        RoomId::Foyer => 0.10,
        RoomId::Parlor => 0.10,
        RoomId::Keeper => 0.11,
        _ => 0.12,
    }
}

/// Heat lost to the outside per second per degree of difference.
fn loss(r: RoomId) -> f32 {
    let i = r.info();
    let area = (i.x1 - i.x0) * (i.z1 - i.z0);
    let base = if i.snug { 0.0035 } else { 0.008 };
    base * (area / 24.0).sqrt() * if r.info().level == 1 { 1.1 } else { 1.0 }
}

impl Sim {
    pub fn outside_temp(&self) -> f32 {
        -8.0 - 11.0 * self.storm
    }

    pub(super) fn tick_heat(&mut self, dt: f32) {
        let tout = self.outside_temp();
        let storm = self.storm;
        let n = self.rooms.len();
        let mut delta = vec![0.0f32; n];
        for i in 0..n {
            let id = self.rooms[i].id;
            if id == RoomId::Yard {
                self.rooms[i].temp = tout;
                continue;
            }
            // Fire.
            if has_stove(id) && self.rooms[i].fuel > 0.0 {
                self.rooms[i].fuel = (self.rooms[i].fuel - dt).max(0.0);
                delta[i] += stove_power(id) * STOVE_K;
                self.stats.logs_burned = self.stats.logs_burned; // counted when added
            }
            // Loss to the weather, worse in a storm; curtains help a little.
            let k = loss(id) * (1.0 + storm * 0.3) * if self.rooms[i].curtains { 0.85 } else { 1.0 };
            delta[i] -= k * (self.rooms[i].temp - tout);
        }
        // Doorways trade heat.
        for (di, o) in OPENINGS.iter().enumerate() {
            if o.kind == OpenKind::Window {
                continue;
            }
            let (a, b) = (o.a.idx(), o.b.idx());
            if o.a == RoomId::Yard || o.b == RoomId::Yard {
                let inner = if o.a == RoomId::Yard { b } else { a };
                let open = self.door_openness(di);
                delta[inner] -= 0.02 * open * (self.rooms[inner].temp - tout);
                continue;
            }
            let open = if o.leaf { self.door_openness(di) } else { 1.0 };
            let k = if o.kind == OpenKind::Arch { 0.018 } else { 0.012 * open + 0.0012 };
            let diff = self.rooms[b].temp - self.rooms[a].temp;
            delta[a] += k * diff;
            delta[b] -= k * diff;
        }
        // The stairwell: warm air rises into the hall.
        let (st, la) = (RoomId::Stairs.idx(), RoomId::Landing.idx());
        let d = self.rooms[st].temp - self.rooms[la].temp;
        delta[la] += 0.02 * d;
        delta[st] -= 0.01 * d;
        for i in 0..n {
            if self.rooms[i].id != RoomId::Yard {
                self.rooms[i].temp += delta[i] * dt;
            }
        }
        // The landing shares the hall.
        let hall = self.rooms[RoomId::Corridor.idx()].temp;
        let l = &mut self.rooms[la].temp;
        *l += (hall - *l) * (dt * 0.2).min(1.0);
    }

    pub fn door_openness(&self, i: usize) -> f32 {
        let d = &self.doors[i];
        if d.want || d.auto > 0.0 {
            d.open
        } else {
            d.open.min(0.2)
        }
    }

    pub(super) fn tick_stations(&mut self, dt: f32) {
        let hot = self.room(RoomId::Kitchen).burning();
        for (which, time_scale) in [(0, 1.0f32), (1, 0.8), (2, 1.6)] {
            let st = match which {
                0 => &mut self.pot,
                1 => &mut self.oven,
                _ => &mut self.kettle,
            };
            if let StState::Cooking(t) = *st {
                if hot {
                    let t = t - dt * time_scale;
                    if t <= 0.0 {
                        *st = StState::Ready(match which {
                            0 => 3,
                            1 => 2,
                            _ => 3,
                        });
                        self.events.push(Event::Ready);
                    } else {
                        *st = StState::Cooking(t);
                    }
                }
            }
        }
    }

    pub(super) fn tick_lamp(&mut self, dt: f32) {
        let dh = dt * HOURS_PER_SEC;
        if self.lamp > 0.0 {
            self.lamp = (self.lamp - dh).max(0.0);
            self.lamp_dark = 0.0;
        } else if self.clock >= 17.0 {
            // The lamp is out: the dark counts against the house.
            self.lamp_dark += dh;
        }
    }

    pub fn lamp_lit(&self) -> bool {
        self.lamp > 0.0
    }

    /// Everything the player can currently act on. (Used by the guide's markers.)
    pub fn spot_of(&self, kind: SpotKind) -> Option<Vec3> {
        self.furn.spots.iter().find(|s| s.kind == kind).map(|s| s.pos)
    }
}
