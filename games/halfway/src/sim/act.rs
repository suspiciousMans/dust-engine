//! What the keeper can look at and do with it.

use super::*;
use crate::furnish::SpotKind;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Spot(usize),
    Guest(GuestId),
}

#[derive(Clone, Debug)]
pub struct Prompt {
    pub text: String,
    pub ok: bool,
    /// Needs holding rather than a press.
    pub hold: bool,
}

impl Sim {
    /// Is the straight line between two points clear of walls (doors that are open do not count)?
    pub fn sees(&self, a: Vec3, b: Vec3) -> bool {
        let lv = level_of((a.y + b.y) * 0.5 - 0.3);
        let d = b - a;
        let n = (d.length() / 0.2).ceil().max(1.0) as usize;
        for i in 1..n {
            let p = a + d * (i as f32 / n as f32);
            if p.y < 0.0 {
                continue;
            }
            for blk in self.col.fixed.iter().filter(|k| k.level == lv) {
                if blk.contains(p.x, p.z) {
                    return false;
                }
            }
            for &s in &self.col.shut {
                let w = door_blocker(s);
                if w.level == lv && p.x >= w.x0 && p.x <= w.x1 && p.z >= w.z0 && p.z <= w.z1 {
                    return false;
                }
            }
        }
        true
    }

    pub(super) fn update_target(&mut self) {
        let eye = self.eye();
        let fwd = Vec3::new(self.player.yaw.sin() * self.player.pitch.cos(), self.player.pitch.sin(), -self.player.yaw.cos() * self.player.pitch.cos());
        let mut best: Option<(f32, Target)> = None;
        for (i, s) in self.furn.spots.iter().enumerate() {
            if !self.spot_active(s.kind) {
                continue;
            }
            let d = s.pos - eye;
            let dist = d.length();
            if dist > s.radius.min(REACH + 0.6) || dist < 0.05 {
                continue;
            }
            if (s.pos.y - self.player.pos.y).abs() > 3.0 {
                continue;
            }
            let dot = d.normalize().dot(fwd);
            let need = if dist < 1.0 { 0.45 } else { 0.8 };
            if dot < need {
                continue;
            }
            if !self.sees(eye, s.pos) {
                continue;
            }
            let score = dot * 14.0 - dist * 0.35;
            if best.map_or(true, |(b, _)| score > b) {
                best = Some((score, Target::Spot(i)));
            }
        }
        for g in &self.guests {
            if !g.here() || g.outside() {
                continue;
            }
            let c = g.pos + Vec3::new(0.0, 1.0 * g.scale(), 0.0);
            let d = c - eye;
            let dist = d.length();
            if dist > REACH + 0.3 {
                continue;
            }
            let dot = d.normalize().dot(fwd);
            if dot < 0.78 || !self.sees(eye, c) {
                continue;
            }
            let score = dot * 2.0 - dist * 0.3 + 0.4;
            if best.map_or(true, |(b, _)| score > b) {
                best = Some((score, Target::Guest(g.id)));
            }
        }
        self.target = best.map(|(_, t)| t);
    }

    fn spot_active(&self, k: SpotKind) -> bool {
        match k {
            SpotKind::PhoneLine => self.day >= 5,
            SpotKind::Hiding => self.day == 2 || self.flag("case_hidden"),
            SpotKind::Stash(_) => true,
            SpotKind::GreatWheel => true,
            _ => true,
        }
    }

    pub fn target_prompt(&self) -> Option<Prompt> {
        let t = self.target?;
        let held = self.player.hand;
        let p = |text: &str, ok: bool| Some(Prompt { text: text.to_string(), ok, hold: false });
        match t {
            Target::Guest(g) => {
                let gs = self.guest(g);
                let name = g.name();
                if let Some(h) = held {
                    if h.item.is_dish() || h.item.is_keepsake() {
                        return p(&format!("Give {} the {}", short(name), h.item.name()), true);
                    }
                }
                if gs.state == guests::GState::Waiting {
                    return p(&format!("Welcome {}", short(name)), true);
                }
                p(&format!("Talk to {}", short(name)), true)
            }
            Target::Spot(i) => {
                let s = &self.furn.spots[i];
                match s.kind {
                    SpotKind::Door(d) => {
                        let open = self.doors[d].want;
                        if d == FRONT_DOOR && self.knocking().is_some() && !open {
                            return p("Open the door", true);
                        }
                        p(if open { "Close the door" } else { "Open the door" }, true)
                    }
                    SpotKind::Stove(r) => {
                        let rs = self.room(r);
                        if matches!(held, Some(Held { item: Item::Log, .. })) {
                            if rs.fuel >= FUEL_CAP - 1.0 {
                                p("The stove is full", false)
                            } else {
                                p("Add a log", true)
                            }
                        } else if rs.fuel > 0.0 {
                            p(&format!("Burning: {} min left", (rs.fuel / (LOG_BURN / 6.0 * 2.5 * 0.0 + 60.0)).ceil() as i32), false)
                        } else {
                            p("Cold. Needs a log", false)
                        }
                    }
                    SpotKind::WoodPile => {
                        let can = self.stock.wood > 0 && (held.is_none() || matches!(held, Some(Held { item: Item::Log, n }) if n < 3));
                        p(&format!("Take logs ({} in the pile)", self.stock.wood), can)
                    }
                    SpotKind::ChopBlock => Some(Prompt { text: format!("Hold to chop ({} rounds left)", self.stock.rounds), ok: self.stock.rounds > 0, hold: true }),
                    SpotKind::LinenShelf => p(&format!("Take clean linen ({} sets)", self.stock.linen), held.is_none() && self.stock.linen > 0),
                    SpotKind::Bed(r) => {
                        let rs = self.room(r);
                        if rs.bed_made {
                            p("The bed is made", false)
                        } else if matches!(held, Some(Held { item: Item::Linen, .. })) {
                            p("Make the bed", true)
                        } else {
                            p("Bare mattress. Needs linen", false)
                        }
                    }
                    SpotKind::KeeperBed => p(if self.clock >= 21.5 { "Sleep until morning" } else { "Not yet. There are guests" }, self.clock >= 21.5),
                    SpotKind::Pot => station_prompt(self.pot, "soup", self.stock.food > 0, held.is_none()),
                    SpotKind::Oven => station_prompt(self.oven, "bread", self.stock.food > 0, held.is_none()),
                    SpotKind::Kettle => station_prompt(self.kettle, "tea", true, held.is_none()),
                    SpotKind::FoodCrate => p(&format!("Provisions: {}", self.stock.food), false),
                    SpotKind::OilBarrel => p(&format!("Take lamp oil ({} cans)", self.stock.oil), held.is_none() && self.stock.oil > 0),
                    SpotKind::HettieLamp => {
                        if matches!(held, Some(Held { item: Item::OilCan, .. })) {
                            p("Fill the lamp", true)
                        } else {
                            p(&format!("Hettie's lamp: {} hours of oil", self.lamp.ceil() as i32), false)
                        }
                    }
                    SpotKind::Clock => p(&format!("It is {}", self.hour_text()), false),
                    SpotKind::Register => p(if self.register.is_some() { "Open the register" } else { "Read the register" }, true),
                    SpotKind::Drawer => p(if self.drawer.is_empty() { "The drawer is empty" } else { "Take what they left" }, !self.drawer.is_empty() && held.is_none()),
                    SpotKind::Switch(r) => p(if self.room(r).lamp_on { "Turn the light off" } else { "Turn the light on" }, true),
                    SpotKind::Curtain(r) => p(if self.room(r).curtains { "Open the curtains" } else { "Draw the curtains" }, true),
                    SpotKind::Record => p(if self.music { "Stop the record" } else { "Play a record" }, true),
                    SpotKind::Phone => p("Pick up the telephone", true),
                    SpotKind::PhoneLine => p(if self.flag("line_fixed") { "The line is connected" } else { "Reconnect the telephone line" }, !self.flag("line_fixed")),
                    SpotKind::Breaker => p(if self.tripped { "Reset the fuses" } else { "The fuses are fine" }, self.tripped),
                    SpotKind::GreatWheel => Some(Prompt { text: if self.clock_frozen { "Hold to wind the great clock".into() } else { "The great clock runs true".into() }, ok: self.clock_frozen, hold: true }),
                    SpotKind::Hiding => p("Hide the doctor's case behind the sacks", self.guest(GuestId::Lise).here() && !self.flag("case_hidden")),
                    SpotKind::Radio => p("Listen to the radio", true),
                    SpotKind::Piano => p("Play a few bars", true),
                    SpotKind::Stash(_) => p("Read Hettie's letters", true),
                }
            }
        }
    }

    /// Whoever is knocking at the front door.
    pub fn knocking(&self) -> Option<GuestId> {
        self.guests.iter().find(|g| g.state == guests::GState::Knocking).map(|g| g.id)
    }

    pub(super) fn interact(&mut self, input: &SimInput, dt: f32) {
        // Hold actions.
        let hold_target = matches!(self.target, Some(Target::Spot(i)) if matches!(self.furn.spots[i].kind, SpotKind::ChopBlock | SpotKind::GreatWheel));
        if input.hold && hold_target {
            self.hold_t += dt;
            if let Some(Target::Spot(i)) = self.target {
                match self.furn.spots[i].kind {
                    SpotKind::ChopBlock if self.stock.rounds > 0 && self.hold_t > 1.1 => {
                        self.hold_t = 0.0;
                        self.stock.rounds -= 1;
                        self.stock.wood += 2;
                        self.emit(Event::Thud);
                        self.say("Chopped: +2 logs on the pile");
                    }
                    SpotKind::GreatWheel if self.clock_frozen && self.hold_t > 2.4 => {
                        self.hold_t = 0.0;
                        self.wind_clock();
                    }
                    _ => {}
                }
            }
        } else {
            self.hold_t = 0.0;
        }
        if input.put_back {
            self.put_back();
        }
        if !input.interact {
            return;
        }
        match self.target {
            Some(Target::Guest(g)) => self.press_guest(g),
            Some(Target::Spot(i)) => self.press_spot(i),
            None => {}
        }
    }

    fn put_back(&mut self) {
        let Some(h) = self.player.hand else { return };
        match h.item {
            Item::Log => self.stock.wood += h.n as i32,
            Item::Linen => self.stock.linen += 1,
            Item::OilCan => self.stock.oil += 1,
            i if i.is_keepsake() => self.drawer.push(i),
            _ => {}
        }
        self.player.hand = None;
        self.emit(Event::Pickup);
    }

    fn take(&mut self, item: Item, n: u8) {
        self.player.hand = Some(Held { item, n });
        self.emit(Event::Pickup);
    }

    fn consume_hand(&mut self) {
        if let Some(h) = self.player.hand.as_mut() {
            if h.n > 1 {
                h.n -= 1;
                return;
            }
        }
        self.player.hand = None;
    }

    pub(super) fn press_spot(&mut self, i: usize) {
        let s = self.furn.spots[i];
        let held = self.player.hand;
        match s.kind {
            SpotKind::Door(d) => {
                let want = !self.doors[d].want;
                self.doors[d].want = want;
                self.emit(if want { Event::DoorOpen } else { Event::DoorShut });
                if d == FRONT_DOOR && want {
                    if let Some(g) = self.knocking() {
                        self.let_in(g);
                    }
                    // Whoever else stands on the step comes in behind them.
                    let rest: Vec<GuestId> = self.guests.iter().filter(|g| g.state == guests::GState::Knocking).map(|g| g.id).collect();
                    for g in rest {
                        self.let_in(g);
                    }
                }
            }
            SpotKind::Stove(r) => {
                if matches!(held, Some(Held { item: Item::Log, .. })) {
                    if self.room(r).fuel >= FUEL_CAP - 1.0 {
                        self.say("The stove is full.");
                    } else {
                        self.room_mut(r).fuel += LOG_BURN;
                        self.consume_hand();
                        self.emit(Event::LogIn);
                        self.stats.logs_burned += 1;
                        self.first_day_logs += 1;
                    }
                } else if self.room(r).fuel <= 0.0 {
                    self.say("It is cold. A log would help.");
                }
            }
            SpotKind::WoodPile => {
                let have = if let Some(Held { item: Item::Log, n }) = held { n } else { 0 };
                if (held.is_none() || have > 0) && self.stock.wood > 0 && have < 3 {
                    let take = (3 - have as i32).min(self.stock.wood);
                    self.stock.wood -= take;
                    self.take(Item::Log, have + take as u8);
                } else if self.stock.wood == 0 {
                    self.say("The pile is bare. Chop some rounds.");
                }
            }
            SpotKind::ChopBlock | SpotKind::GreatWheel => {}
            SpotKind::LinenShelf => {
                if held.is_none() && self.stock.linen > 0 {
                    self.stock.linen -= 1;
                    self.take(Item::Linen, 1);
                } else if self.stock.linen == 0 {
                    self.say("No clean linen left.");
                }
            }
            SpotKind::Bed(r) => {
                if matches!(held, Some(Held { item: Item::Linen, .. })) && !self.room(r).bed_made {
                    self.room_mut(r).bed_made = true;
                    self.consume_hand();
                    self.stats.beds_made += 1;
                    self.emit(Event::Pickup);
                    self.say("The bed is made.");
                }
            }
            SpotKind::KeeperBed => {
                if self.clock < 21.5 {
                    self.say("There are still guests to see to.");
                } else {
                    self.begin_sleep();
                }
            }
            SpotKind::Pot => self.press_station(0),
            SpotKind::Oven => self.press_station(1),
            SpotKind::Kettle => self.press_station(2),
            SpotKind::FoodCrate => {}
            SpotKind::OilBarrel => {
                if held.is_none() && self.stock.oil > 0 {
                    self.stock.oil -= 1;
                    self.take(Item::OilCan, 1);
                }
            }
            SpotKind::HettieLamp => {
                if matches!(held, Some(Held { item: Item::OilCan, .. })) {
                    self.lamp = LAMP_HOURS;
                    self.consume_hand();
                    self.emit(Event::LogIn);
                    self.say("The lamp burns steady.");
                    self.set_flag("lamp_filled");
                } else {
                    self.say("Keep Hettie's lamp lit. That is the one rule.");
                }
            }
            SpotKind::Clock => {}
            SpotKind::Register => {
                if let Some(g) = self.register {
                    let _ = g;
                } else {
                    self.notebook_open = true;
                    self.set_flag("read_register");
                }
            }
            SpotKind::Drawer => {
                if held.is_none() && !self.drawer.is_empty() {
                    let it = self.drawer.remove(0);
                    self.take(it, 1);
                    self.say(format!("You take the {}.", it.name()));
                }
            }
            SpotKind::Switch(r) => {
                let v = !self.room(r).lamp_on;
                self.room_mut(r).lamp_on = v;
                self.emit(Event::Thud);
            }
            SpotKind::Curtain(r) => {
                let v = !self.room(r).curtains;
                self.room_mut(r).curtains = v;
                self.emit(Event::Pickup);
            }
            SpotKind::Record => {
                self.music = !self.music;
                if self.music {
                    self.set_flag("record_played");
                    for gs in self.guests.iter_mut().filter(|g| g.here()) {
                        gs.spirit = (gs.spirit + 0.08).min(1.0);
                    }
                    self.say("A record crackles into life.");
                }
            }
            SpotKind::Phone => {
                if self.flag("line_fixed") && self.guest(GuestId::Jun).here() && !self.flag("jun_called") {
                    self.set_flag("phone_ready");
                    self.say("The line hums. Jun will want this.");
                } else if self.flag("line_fixed") {
                    self.say("A dial tone, from a year that has not happened yet.");
                } else {
                    self.say("The line is dead.");
                }
            }
            SpotKind::PhoneLine => {
                if !self.flag("line_fixed") {
                    self.set_flag("line_fixed");
                    self.emit(Event::Fuse);
                    self.say("You reseat the cable. Somewhere, a line wakes up.");
                }
            }
            SpotKind::Breaker => {
                if self.tripped {
                    self.tripped = false;
                    self.emit(Event::Fuse);
                    self.say("The fuses clunk home. Lights.");
                    self.set_flag("breaker_reset");
                }
            }
            SpotKind::Hiding => {
                if self.guest(GuestId::Lise).here() && !self.flag("case_hidden") {
                    self.set_flag("case_hidden");
                    self.say("You tuck the doctor's case behind the flour sacks.");
                    self.emit(Event::Pickup);
                }
            }
            SpotKind::Radio => {
                let line = match self.day {
                    1 | 2 => "Static. Then, very faintly, a dance band.",
                    3 | 4 => "Static. A voice reading a weather report for a pass that is closed.",
                    5 => "A man counting down from a number you cannot catch.",
                    _ => "Static, and under it, a kettle whistling.",
                };
                self.say(line);
            }
            SpotKind::Piano => {
                self.say("You play a few bars. The house listens.");
                for gs in self.guests.iter_mut().filter(|g| g.here()) {
                    gs.spirit = (gs.spirit + 0.03).min(1.0);
                }
            }
            SpotKind::Stash(_) => {
                self.notebook_open = true;
                self.set_flag("read_register");
            }
        }
    }

    fn press_station(&mut self, which: u8) {
        let held_none = self.player.hand.is_none();
        let (st, dish, cost, secs) = match which {
            0 => (self.pot, Item::Soup, 1, 24.0),
            1 => (self.oven, Item::Bread, 1, 30.0),
            _ => (self.kettle, Item::Tea, 0, 12.0),
        };
        let new = match st {
            StState::Idle => {
                if self.stock.food < cost {
                    self.say("The larder is nearly empty.");
                    return;
                }
                if !self.room(RoomId::Kitchen).burning() {
                    self.say("The range is cold. Light it first.");
                }
                self.stock.food -= cost;
                self.emit(Event::Simmer);
                StState::Cooking(secs)
            }
            StState::Cooking(_) => {
                self.say(if self.room(RoomId::Kitchen).burning() { "Still cooking." } else { "The range has gone cold." });
                return;
            }
            StState::Ready(n) => {
                if !held_none {
                    self.say("Your hands are full.");
                    return;
                }
                self.take(dish, 1);
                if n <= 1 {
                    StState::Idle
                } else {
                    StState::Ready(n - 1)
                }
            }
        };
        match which {
            0 => self.pot = new,
            1 => self.oven = new,
            _ => self.kettle = new,
        }
    }

    pub(super) fn press_guest(&mut self, g: GuestId) {
        let held = self.player.hand;
        if let Some(h) = held {
            if h.item.is_dish() || h.item.is_keepsake() {
                self.give_to(g, h.item);
                return;
            }
        }
        if self.guest(g).state == guests::GState::Waiting && self.guest(g).greeted == false {
            self.start_arrival(g);
            return;
        }
        self.talk_to(g);
    }

    fn begin_sleep(&mut self) {
        let day = self.day;
        let when = format!("letter_{day}");
        if self.trigger(&when, None) {
            self.pending_sleep = true;
        } else {
            self.sleeping = true;
            self.wake_at = DAY_END;
        }
    }

    pub(super) fn wind_clock(&mut self) {
        self.clock_frozen = false;
        self.emit(Event::ClockWind);
        self.set_flag("clock_wound");
    }
}

fn short(name: &str) -> &str {
    name.split_whitespace().next().unwrap_or(name).trim_end_matches('.')
}

fn station_prompt(st: StState, what: &str, can_start: bool, hands_free: bool) -> Option<Prompt> {
    let (text, ok) = match st {
        StState::Idle => (format!("Start the {what}"), can_start),
        StState::Cooking(t) => (format!("The {what} is cooking ({}s)", t.ceil() as i32), false),
        StState::Ready(n) => (format!("Take {what} ({n} ready)"), hands_free),
    };
    Some(Prompt { text, ok, hold: false })
}
