//! The guests: arriving at the door, finding somewhere warm, needing things,
//! and leaving at dawn.

use super::*;
use crate::furnish::{bed_pos, room_chair, FIRE_SEATS, SUPPER_SEATS};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GState {
    /// Not here yet (or between visits).
    Away,
    /// On the step, knocking.
    Knocking,
    /// Let in and waiting to be signed into the register.
    Waiting,
    Staying,
    Gone,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Posture {
    Stand,
    Sit,
    Lie,
}

#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub room: RoomId,
    pub pos: Vec3,
    pub yaw: f32,
    pub posture: Posture,
}

#[derive(Clone, Debug)]
pub struct Guest {
    pub id: GuestId,
    pub state: GState,
    pub pos: Vec3,
    pub yaw: f32,
    pub posture: Posture,
    pub route: Vec<Vec3>,
    pub place: Option<Place>,
    pub goal_t: f32,
    pub warm: f32,
    pub full: f32,
    pub rest: f32,
    pub spirit: f32,
    pub chill: f32,
    pub trust: i32,
    pub greeted: bool,
    pub arriving_at: Option<f32>,
    pub today_arrival: Option<f32>,
    pub room: Option<RoomId>,
    pub warm_t: f32,
    pub sleep_t: f32,
    pub bark_t: f32,
    pub knock_t: f32,
    pub phase: f32,
    pub swing: f32,
    pub gesture: f32,
    pub talked: u32,
    pub credited: u8,
    pub outcome: Option<bool>,
}

impl Guest {
    pub fn new(id: GuestId) -> Self {
        Self {
            id,
            state: GState::Away,
            pos: Vec3::new(0.0, 0.0, 12.0),
            yaw: 0.0,
            posture: Posture::Stand,
            route: Vec::new(),
            place: None,
            goal_t: 0.0,
            warm: 0.5,
            full: 0.5,
            rest: 0.6,
            spirit: 0.4,
            chill: 0.0,
            trust: 0,
            greeted: false,
            arriving_at: None,
            today_arrival: None,
            room: None,
            warm_t: 0.0,
            sleep_t: 0.0,
            bark_t: 6.0,
            knock_t: 0.0,
            phase: 0.0,
            swing: 0.0,
            gesture: 0.0,
            talked: 0,
            credited: 0,
            outcome: None,
        }
    }
    /// In or at the house (visible, targetable).
    pub fn here(&self) -> bool {
        matches!(self.state, GState::Knocking | GState::Waiting | GState::Staying)
    }
    pub fn outside(&self) -> bool {
        room_at(self.pos) == RoomId::Yard
    }
    pub fn scale(&self) -> f32 {
        self.id.def().look.scale
    }
    pub fn mood(&self) -> f32 {
        (self.warm + self.full + self.rest + self.spirit) * 0.25
    }
    /// The need that bothers them most, if any is bad.
    pub fn worst(&self) -> Option<&'static str> {
        let v = [(self.warm, "cold"), (self.full, "hungry"), (self.rest, "tired")];
        v.iter().filter(|(x, _)| *x < 0.3).min_by(|a, b| a.0.partial_cmp(&b.0).unwrap()).map(|x| x.1)
    }
}

const DOOR_SPOT: Vec3 = Vec3::new(0.0, 0.0, 7.2);

impl Sim {
    /// Light up a knock on the front door.
    pub(super) fn start_knocking(&mut self, g: GuestId) {
        let gs = self.guest_mut(g);
        gs.state = GState::Knocking;
        gs.pos = DOOR_SPOT + Vec3::new((g.idx() as f32 % 2.0 - 0.5) * 0.9, 0.0, 0.2 * (g.idx() % 3) as f32);
        gs.yaw = 0.0;
        gs.knock_t = 0.5;
        gs.greeted = false;
        gs.route.clear();
        gs.place = None;
        gs.posture = Posture::Stand;
        gs.chill = 0.0;
    }

    /// The door opens: they come inside and wait by the desk.
    pub(super) fn let_in(&mut self, g: GuestId) {
        if self.guest(g).state != GState::Knocking {
            return;
        }
        let k = self.guests.iter().filter(|x| x.state == GState::Waiting).count() as f32;
        let to = Vec3::new(-0.8 + 1.0 * k, 0.0, 3.4);
        let from = self.guest(g).pos;
        let mut route = self.graph.route(from, RoomId::Foyer);
        route.push(to);
        let clock = self.clock;
        let gs = self.guest_mut(g);
        gs.state = GState::Waiting;
        gs.route = route;
        gs.today_arrival = Some(clock);
        self.emit(Event::Chime);
    }

    /// The player speaks to a new arrival: their scene, then the register.
    pub(super) fn start_arrival(&mut self, g: GuestId) {
        self.guest_mut(g).greeted = true;
        self.guest_mut(g).state = GState::Waiting;
        let when = format!("arrive_{}", g.key());
        if !self.trigger(&when, Some(g)) {
            self.register = Some(g);
        }
    }

    /// Sign a guest into a room (from the register screen).
    pub fn assign_room(&mut self, g: GuestId, r: RoomId) -> bool {
        if !r.is_guest_room() || self.room(r).tenant.is_some() {
            return false;
        }
        self.room_mut(r).tenant = Some(g);
        self.room_mut(r).era = g.def().era;
        {
            let gs = self.guest_mut(g);
            gs.room = Some(r);
            gs.state = GState::Staying;
            gs.place = None;
            gs.goal_t = 0.0;
        }
        self.register = None;
        self.set_flag(&format!("signed_{}", g.key()));
        self.emit(Event::Bell);
        self.say(format!("{} takes {}.", g.name(), r.name()));
        true
    }

    pub fn free_rooms(&self) -> Vec<RoomId> {
        RoomId::GUEST_ROOMS.into_iter().filter(|r| self.room(*r).tenant.is_none()).collect()
    }

    pub(super) fn talk_to(&mut self, g: GuestId) {
        self.stats.chats += 1;
        self.guest_mut(g).talked += 1;
        self.guest_mut(g).gesture = 1.0;
        self.emit(Event::GuestSpeaks(g));
        let when = format!("talk_{}", g.key());
        if self.trigger(&when, Some(g)) {
            return;
        }
        let line = self.idle_line(g);
        self.barks.push(Bark { who: g, text: line, t: 4.5 });
    }

    fn idle_line(&self, g: GuestId) -> String {
        let gs = self.guest(g);
        if let Some(w) = gs.worst() {
            return match w {
                "cold" => "It is cold in here. Colder than the road, almost.",
                "hungry" => "I would not say no to something hot.",
                _ => "I could sleep standing, if I let myself.",
            }
            .to_string();
        }
        let n = (gs.talked as usize + g.idx()) % 3;
        let quirks: [[&str; 3]; 8] = [
            ["The mail still has to go through. It always goes through.", "That lamp. Who keeps a lamp like that burning?", "I counted the stairs. Fifteen. Same as always."],
            ["Keep your voice low. Houses carry sound.", "I have not slept under a roof in nine days.", "Do you hear that? No. Never mind."],
            ["You got a record player? Course you do.", "Everyone is so quiet here, man.", "This place feels like a song I forgot the words to."],
            ["Ray talks too much. I like the quiet.", "Is it true nobody ever leaves the pass in winter?", "I want to see the morning from the window."],
            ["Radio check. Radio check. Nothing.", "In my day we did not stop for storms.", "I should file a report. Where do I file a report?"],
            ["There was a number I was supposed to remember.", "All your clocks disagree. Did you know?", "I used to trust machines."],
            ["The ice here is older than my country.", "The numbers say we are too late, but I like it here.", "Someone has been in this house a very long time."],
            ["Are you the keeper? The keeper is a person?", "It is quiet. Quiet is rare.", "I like your mountain. Is it always this big?"],
        ];
        quirks[g.idx()][n].to_string()
    }

    /// Hand something to a guest.
    pub(super) fn give_to(&mut self, g: GuestId, item: Item) {
        if self.guest(g).state != GState::Staying && self.guest(g).state != GState::Waiting {
            self.say("They are not ready for that yet.");
            return;
        }
        let def = g.def();
        let mut matched = None;
        for (i, a) in def.asks.iter().enumerate() {
            if self.ask_done(g, i) {
                continue;
            }
            match a.kind {
                AskKind::Eat(it) | AskKind::Give(it) if it == item => {
                    matched = Some(i);
                    break;
                }
                _ => {}
            }
        }
        if item.is_dish() {
            let fav = item == def.fav;
            let gs = self.guest_mut(g);
            gs.full = (gs.full + if fav { 0.6 } else { 0.4 }).min(1.0);
            gs.spirit = (gs.spirit + if fav { 0.1 } else { 0.03 }).min(1.0);
            if item == Item::Tea {
                gs.warm = (gs.warm + 0.2).min(1.0);
            }
            self.stats.meals += 1;
            self.emit(Event::Serve);
            let text = if fav { "Oh. That is exactly right. Thank you." } else { "Thank you. That helps." };
            self.barks.push(Bark { who: g, text: text.to_string(), t: 4.0 });
            self.consume_hand_pub();
            if let Some(i) = matched {
                self.complete_ask(g, i);
            }
            return;
        }
        // Keepsakes and tools.
        if let Some(i) = matched {
            self.consume_hand_pub();
            self.complete_ask(g, i);
            self.emit(Event::Serve);
            let text = match item {
                Item::Thread => "Silk. Good silk. Ray will weep.",
                Item::Dressing => "That will do nicely. Thank you.",
                Item::Battery => "Four hours of power. That is four more than I had.",
                Item::Cable => "A cable that fits. From a year I did not expect.",
                Item::RouteBook => "This is the book. The baseline. Where did you find it?",
                Item::Tape => "That is the tune. That is my mother's tune.",
                _ => "Thank you.",
            };
            self.barks.push(Bark { who: g, text: text.into(), t: 4.5 });
            if item == Item::Tape {
                self.set_flag("tape_given");
            }
        } else {
            self.barks.push(Bark { who: g, text: "Kind of you, but that is not what I need.".into(), t: 3.5 });
        }
    }

    pub(super) fn consume_hand_pub(&mut self) {
        if let Some(h) = self.player.hand.as_mut() {
            if h.n > 1 {
                h.n -= 1;
                return;
            }
        }
        self.player.hand = None;
    }

    // ------------------------------------------------------------- tick

    pub(super) fn tick_guests(&mut self, dt: f32) {
        // Arrivals.
        for g in GuestId::ALL {
            let due = self.guest(g).arriving_at.map_or(false, |h| self.clock >= h);
            if due && self.guest(g).state == GState::Away {
                self.guest_mut(g).arriving_at = None;
                self.start_knocking(g);
            }
        }
        // Flag-driven asks.
        for g in GuestId::ALL {
            if !self.guest(g).here() {
                continue;
            }
            let def = g.def();
            for (i, a) in def.asks.iter().enumerate() {
                if let AskKind::Flag(f) = a.kind {
                    if self.flag(f) && !self.ask_done(g, i) {
                        self.complete_ask(g, i);
                    }
                }
            }
        }
        let clock = self.clock;
        let night = self.is_night();
        for gi in 0..self.guests.len() {
            let id = self.guests[gi].id;
            match self.guests[gi].state {
                GState::Away | GState::Gone => {}
                GState::Knocking => {
                    let gs = &mut self.guests[gi];
                    gs.knock_t -= dt;
                    gs.chill += dt * 0.0025;
                    if gs.knock_t <= 0.0 {
                        gs.knock_t = 5.5;
                        self.events.push(Event::Knock);
                    }
                    if self.doors[FRONT_DOOR].want {
                        self.let_in(id);
                    }
                }
                GState::Waiting => {
                    self.walk_guest(gi, dt);
                    let gs = &mut self.guests[gi];
                    gs.bark_t -= dt;
                    if gs.bark_t <= 0.0 && gs.route.is_empty() {
                        gs.bark_t = 18.0;
                        let text = if gs.greeted { "Which room is mine?" } else { "Excuse me, keeper?" };
                        self.barks.push(Bark { who: id, text: text.into(), t: 3.5 });
                    }
                }
                GState::Staying => {
                    self.pick_place(gi, dt, clock, night);
                    self.walk_guest(gi, dt);
                    self.live_needs(gi, dt);
                }
            }
            let gs = &mut self.guests[gi];
            gs.gesture = (gs.gesture - dt * 0.7).max(0.0);
        }
    }

    fn pick_place(&mut self, gi: usize, dt: f32, clock: f32, night: bool) {
        let id = self.guests[gi].id;
        let def = id.def();
        let Some(room) = self.guests[gi].room else { return };
        self.guests[gi].goal_t -= dt;
        let cur = self.guests[gi].place;
        let here = room_at(self.guests[gi].pos);
        let here_t = self.rooms[here.idx()].temp;
        let bedtime = 22.2 + 0.25 * (gi % 4) as f32;
        let supper = clock >= 20.0 && clock < 21.7;
        let want_bed = clock >= bedtime;
        let desired: Place;
        if want_bed {
            let made = self.room(room).bed_made;
            let bp = bed_pos(room);
            desired = if made {
                Place { room, pos: bp + Vec3::new(0.0, 0.55, 0.0), yaw: 0.0, posture: Posture::Lie }
            } else {
                let c = room_chair(room);
                Place { room, pos: c.pos, yaw: c.yaw, posture: Posture::Sit }
            };
        } else if supper && self.rooms[RoomId::Common.idx()].temp > 7.0 {
            let k = id.idx() % SUPPER_SEATS.len();
            let s = SUPPER_SEATS[k];
            desired = Place { room: RoomId::Common, pos: s.pos, yaw: s.yaw, posture: Posture::Sit };
        } else {
            // Wherever it is warm enough, favouring the fire.
            let temp = |r: RoomId| self.rooms[r.idx()].temp;
            let cands = [RoomId::Common, room, RoomId::Parlor, RoomId::Kitchen, RoomId::Foyer];
            let mut pick = cands[0];
            let mut best = f32::MIN;
            for (k, r) in cands.iter().enumerate() {
                let score = temp(*r).min(def.comfy + 1.0) * 1.0 - k as f32 * 0.6 + if *r == here { 1.2 } else { 0.0 };
                if score > best {
                    best = score;
                    pick = *r;
                }
            }
            if pick == RoomId::Common {
                let s = FIRE_SEATS[id.idx() % FIRE_SEATS.len()];
                desired = Place { room: pick, pos: s.pos, yaw: s.yaw, posture: Posture::Sit };
            } else if pick == room {
                let c = room_chair(room);
                desired = Place { room: pick, pos: c.pos, yaw: c.yaw, posture: Posture::Sit };
            } else {
                let a = anchor_pos(pick) + Vec3::new((id.idx() as f32 - 3.5) * 0.35, 0.0, 0.3);
                desired = Place { room: pick, pos: a, yaw: 0.0, posture: Posture::Stand };
            }
        }
        let _ = (night, here_t);
        let change = match cur {
            None => true,
            Some(c) => {
                let phase_change = (c.posture == Posture::Lie) != (desired.posture == Posture::Lie) || (c.posture == Posture::Sit && desired.room == RoomId::Common && desired.pos != c.pos && supper);
                phase_change || (c.room != desired.room && self.guests[gi].goal_t <= 0.0)
            }
        };
        if change {
            let gs = &mut self.guests[gi];
            gs.goal_t = 25.0;
            gs.place = Some(desired);
            let from = gs.pos;
            let mut route = self.graph.route(from, desired.room);
            route.push(desired.pos);
            self.guests[gi].route = route;
            if self.guests[gi].posture != Posture::Stand {
                self.guests[gi].posture = Posture::Stand;
            }
        }
    }

    fn walk_guest(&mut self, gi: usize, dt: f32) {
        let gs = &mut self.guests[gi];
        if let Some(next) = gs.route.first().copied() {
            let mut d = next - gs.pos;
            let vert = d.y;
            d.y = 0.0;
            let dist = d.length();
            let step = 1.75 * dt;
            if dist <= step.max(0.06) {
                gs.pos.x = next.x;
                gs.pos.z = next.z;
                gs.pos.y = next.y;
                gs.route.remove(0);
            } else {
                let dir = d / dist;
                gs.pos.x += dir.x * step;
                gs.pos.z += dir.z * step;
                let ratio = step / dist;
                gs.pos.y += vert * ratio;
                gs.yaw = dir.x.atan2(-dir.z);
            }
            // Stairs: follow the ramp when climbing.
            if on_stairs(gs.pos.x, gs.pos.z) {
                gs.pos.y = stair_y(gs.pos.z).min(UPPER);
            }
            gs.phase += dt * 7.0;
            gs.swing += (1.0 - gs.swing) * (dt * 6.0).min(1.0);
            gs.posture = Posture::Stand;
        } else {
            gs.swing += (0.0 - gs.swing) * (dt * 6.0).min(1.0);
            if let Some(p) = gs.place {
                if gs.state == GState::Staying {
                    gs.posture = p.posture;
                    gs.pos = p.pos;
                    gs.yaw = p.yaw;
                }
            }
        }
    }

    fn live_needs(&mut self, gi: usize, dt: f32) {
        let id = self.guests[gi].id;
        let comfy = id.def().comfy;
        let r = room_at(self.guests[gi].pos);
        let t = self.rooms[r.idx()].temp;
        let lying = self.guests[gi].posture == Posture::Lie;
        let made = self.guests[gi].room.map_or(false, |rm| self.room(rm).bed_made);
        let g = &mut self.guests[gi];
        if t >= comfy {
            g.warm = (g.warm + dt * 0.02).min(1.0);
            g.warm_t += dt;
        } else {
            g.warm = (g.warm - dt * 0.006 * ((comfy - t) / 5.0).clamp(0.2, 3.0)).max(0.0);
            g.warm_t = (g.warm_t - dt * 0.5).max(0.0);
        }
        if t < 3.0 {
            g.chill += dt * 0.004 * (3.0 - t).min(8.0) / 4.0;
        } else if t > 7.0 {
            g.chill = (g.chill - dt * 0.004).max(0.0);
        }
        g.full = (g.full - dt * 0.0015).max(0.0);
        if lying && made {
            g.rest = (g.rest + dt * 0.012).min(1.0);
            g.sleep_t += dt;
        } else {
            g.rest = (g.rest - dt * 0.0009).max(0.0);
            g.sleep_t = 0.0;
        }
        let warm_ok = g.warm_t > 40.0;
        let sleep_ok = g.sleep_t > 20.0;
        g.bark_t -= dt;
        let mut bark: Option<String> = None;
        if g.bark_t <= 0.0 {
            g.bark_t = 45.0 + 4.0 * gi as f32;
            if let Some(w) = g.worst() {
                bark = Some(
                    match w {
                        "cold" => "Brr. Is there a stove I can stand near?",
                        "hungry" => "My stomach is making speeches.",
                        _ => "I think I need to lie down.",
                    }
                    .into(),
                );
            } else if g.spirit > 0.8 {
                bark = Some("It is a good house, this.".into());
            }
        }
        if let Some(b) = bark {
            self.barks.push(Bark { who: id, text: b, t: 4.0 });
        }
        for (i, a) in id.def().asks.iter().enumerate() {
            if self.ask_done(id, i) {
                continue;
            }
            match a.kind {
                AskKind::Warm if warm_ok => self.complete_ask(id, i),
                AskKind::Bed if sleep_ok => self.complete_ask(id, i),
                _ => {}
            }
        }
        // Frozen out?
        if self.guests[gi].chill >= 1.0 {
            self.lose_guest(id, "froze");
        }
    }

    /// A guest is lost to the cold (or the storm).
    pub(super) fn lose_guest(&mut self, g: GuestId, how: &str) {
        let name = g.name().to_string();
        let tenant_room = self.guest(g).room;
        let gs = self.guest_mut(g);
        gs.state = GState::Gone;
        gs.outcome = Some(false);
        if let Some(r) = tenant_room {
            self.room_mut(r).tenant = None;
        }
        self.set_flag(&format!("lost_{}", g.key()));
        self.flags.add("lost_count", 1);
        let msg = if how == "froze" { format!("{name} is gone from the house. The window was open.") } else { format!("{name} walked out into the storm.") };
        self.say(msg);
        self.emit(Event::Gust);
    }

    // ------------------------------------------------------------- doors

    pub(super) fn animate_doors(&mut self, dt: f32) {
        // Guests pushing through a door hold it open.
        let mut near = vec![false; OPENINGS.len()];
        for g in &self.guests {
            if !g.here() || (g.route.is_empty() && g.state != GState::Knocking) {
                continue;
            }
            if g.state == GState::Knocking {
                continue;
            }
            for (i, o) in OPENINGS.iter().enumerate() {
                if !o.leaf {
                    continue;
                }
                let c = o.center();
                if (c.y - g.pos.y).abs() < 2.0 && ((c.x - g.pos.x).powi(2) + (c.z - g.pos.z).powi(2)).sqrt() < 1.5 {
                    near[i] = true;
                }
            }
        }
        for (i, o) in OPENINGS.iter().enumerate() {
            if !o.leaf {
                continue;
            }
            let d = &mut self.doors[i];
            if near[i] {
                d.auto = 1.4;
            } else {
                d.auto = (d.auto - dt).max(0.0);
            }
            let target = if d.want || d.auto > 0.0 { 1.0 } else { 0.0 };
            d.open += (target - d.open).clamp(-dt * 2.2, dt * 2.2);
        }
        let mut shut = Vec::new();
        for (i, o) in OPENINGS.iter().enumerate() {
            if o.leaf && self.doors[i].open < 0.2 && !self.doors[i].want && self.doors[i].auto <= 0.0 {
                shut.push(i);
            }
        }
        self.col.shut = shut;
    }
}
