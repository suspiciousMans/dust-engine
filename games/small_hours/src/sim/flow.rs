//! The night's spine: starting and ending nights, the clock, scheduled events,
//! conversations, the tutorial, saving and the shop.

use std::collections::VecDeque;

use dust_engine::dialogue::{DialogueEvent, Runner, VoterInput};
use dust_engine::glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::plan::{Kind, Plan};
use super::target::{Prompt, Target};
use super::{Active, CState, Ev, Input, Phase, Sim, Stations, Upgrades, Who, NIGHTS, NIGHT_MINUTES, RUN, WALK};
use crate::layout;
use crate::sim::{RegularState, Stats};

/// Water at the start of each night before the story moves it.
pub const WATER_BASE: [f32; NIGHTS] = [6.0, 14.0, 24.0, 36.0, 50.0, 66.0, 80.0];

// -------------------------------------------------------------- tutorial

pub const GUIDE: &[(&str, &str)] = &[
    ("walked", "Benny: Welcome to Dot's. Have a look around. {move}"),
    ("took_order", "Benny: That's Gus. Look at him and {use} to take his order."),
    ("poured", "Benny: Gus drinks his coffee black. Hold {use} at the coffee pot."),
    ("took_food", "Benny: Pie's in the case on the counter. {use} to cut a slice."),
    ("served", "Benny: Now look at Gus and {use} to hand it over."),
    ("took_order2", "Benny: Margo's here. Burger. Take her order."),
    ("put_on", "Benny: Burger goes on the grill, left side. {use} to put one on."),
    ("took_food2", "Benny: Wait for the ding and take it while it's golden. Too long and it burns."),
    ("served2", "Benny: Serve Margo."),
    ("cleared", "Benny: When they're done they leave money and dishes. Look at the place and {use} to clear it."),
    ("washed", "Benny: Dishes go in the sink. Hold {use} to wash. Clean plates run out."),
    ("done", "Benny: That's the job. Keep the sign lit, hon. I'll shout if anything goes wrong."),
];

#[derive(Clone, Debug, Default)]
pub struct Guide {
    pub on: bool,
    pub step: usize,
    pub t: f32,
    /// Seconds the step has waited, for reminders.
    pub idle: f32,
}

impl Guide {
    pub fn active(&self) -> bool {
        self.on
    }
    pub fn text(&self) -> Option<&'static str> {
        self.on.then(|| GUIDE.get(self.step).map(|g| g.1)).flatten()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaveData {
    pub night: usize,
    pub money: i32,
    pub regs: Vec<RegularState>,
    pub flags: std::collections::BTreeMap<String, i32>,
    pub seen: Vec<String>,
    pub ups: Upgrades,
    pub ledger: Vec<String>,
    pub keepsakes: u32,
    pub guide_done: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub night: usize,
    pub stats: Stats,
    pub money: i32,
    pub water: f32,
    pub calm: f32,
    pub secrets_total: u32,
    pub ending: Option<usize>,
}

pub struct ShopItem {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    pub cost: i32,
    pub owned: bool,
}

impl Sim {
    pub fn base_water(&self) -> f32 {
        WATER_BASE[self.night.min(NIGHTS - 1)] + self.flags.get("water") as f32
    }

    pub fn begin_night(&mut self, n: usize) {
        self.night = n.min(NIGHTS - 1);
        self.phase = Phase::Intro;
        self.phase_t = 0.0;
        self.clock = 0.0;
        self.st = Stations::new(self.max_plates(), self.max_cups());
        let size = self.pot_size();
        for p in self.st.pots.iter_mut() {
            p.cups = size;
        }
        self.customers.clear();
        self.tickets.clear();
        for s in self.seat_state.iter_mut() {
            *s = Default::default();
        }
        self.hands.clear();
        self.captions.clear();
        self.dialogue = None;
        self.focus = None;
        self.hold_t = 0.0;
        self.hold_key = None;
        self.plan = Plan::for_night(self.night);
        self.calm = 75.0;
        self.stats = Stats::default();
        self.power = 1.0;
        self.blackout = false;
        self.storm = 0.0;
        self.pump_rate = 0.0;
        self.phone_ringing = None;
        self.radio_lines.clear();
        self.flicker_t = 0.0;
        self.sign_on = false;
        self.report = None;
        self.player.pos = layout::START;
        self.player.yaw = -std::f32::consts::FRAC_PI_2;
        self.player.pitch = 0.0;
        self.player.walked = 0.0;
        self.water = (self.base_water()).clamp(0.0, 100.0);
        self.guide = Guide { on: n == 0 && self.flags.get("guide_done") == 0, step: 0, t: 0.0, idle: 0.0 };
        self.sync_flags();
    }

    pub fn begin_play(&mut self) {
        self.phase = Phase::Play;
        self.phase_t = 0.0;
        self.sign_on = true;
        self.push_event(Ev::NightStart);
        self.push_event(Ev::Clack);
    }

    // ---------------------------------------------------------- tutorial

    pub fn guide_note(&mut self, note: &str) {
        if !self.guide.on {
            return;
        }
        let Some(&(want, _)) = GUIDE.get(self.guide.step) else { return };
        let key = match (want, note) {
            ("took_order2", "took_order") | ("served2", "served") | ("took_food2", "took_food") => true,
            (w, n) => w == n,
        };
        if !key {
            return;
        }
        self.guide.step += 1;
        self.guide.idle = 0.0;
        self.guide.t = 0.0;
        self.push_event(Ev::Blip);
        match GUIDE.get(self.guide.step).map(|g| g.0) {
            Some("took_order") => {
                self.mark_arrival(Who::Regular(crate::cast::GUS));
                self.spawn_customer(Who::Regular(crate::cast::GUS));
            }
            Some("took_order2") => {
                self.mark_arrival(Who::Regular(crate::cast::MARGO));
                self.spawn_customer(Who::Regular(crate::cast::MARGO));
            }
            Some("done") => {
                self.guide.on = false;
                self.flags.set("guide_done", 1);
                self.add_caption("Benny", GUIDE[GUIDE.len() - 1].1.trim_start_matches("Benny: "), 7.0);
            }
            _ => {}
        }
    }

    fn mark_arrival(&mut self, who: Who) {
        for a in self.plan.arrivals.iter_mut() {
            if a.who == who && !a.fired {
                a.fired = true;
                break;
            }
        }
    }

    pub fn skip_guide(&mut self) {
        if self.guide.on {
            self.guide.on = false;
            self.flags.set("guide_done", 1);
            self.add_caption("Benny", "You know what you're doing. Good. Sign's lit.", 4.0);
        }
    }

    // ---------------------------------------------------------- dialogue

    pub fn start_scene_by_id(&mut self, when_or_id: &str, cust: Option<u32>, benny: bool) -> bool {
        // An event id ("event:benny_reveal") names a trigger; take the first unseen scene on it.
        self.sync_flags();
        let flags = self.flags.clone();
        let seen = self.seen.clone();
        let idx = self.story.dlg.find_scene(when_or_id, &flags, &seen, |_| true).or_else(|| self.story.scene_index(when_or_id));
        let Some(idx) = idx else { return false };
        let focus = cust.and_then(|id| self.customer(id)).map(|c| Vec3::new(c.pos.x, 1.2, c.pos.z));
        self.dialogue = Some(Active { runner: Runner::start(idx), scene: idx, cust, focus, benny });
        self.push_event(Ev::SceneStart);
        true
    }

    pub fn begin_sit(&mut self, cust: u32) {
        let Some(c) = self.customer(cust) else { return };
        let Some(r) = c.is_regular() else { return };
        let when = format!("sit:{}", crate::cast::REGULARS[r].id);
        self.start_scene_by_id(&when, Some(cust), false);
    }

    fn update_dialogue(&mut self, input: &Input, dt: f32) {
        let Some(mut act) = self.dialogue.take() else { return };
        let v = [VoterInput { confirm: input.confirm || input.interact_pressed, nav: input.nav }];
        let (done, evs) = act.runner.update(dt, &self.story.dlg, &mut self.flags, &v);
        for e in evs {
            match e {
                DialogueEvent::Blip | DialogueEvent::Choice { .. } => self.push_event(Ev::Blip),
                _ => {}
            }
        }
        if done {
            self.finish_scene(act.scene, act.cust);
            self.push_event(Ev::SceneEnd);
        } else {
            self.dialogue = Some(act);
        }
    }

    fn finish_scene(&mut self, scene: usize, cust: Option<u32>) {
        let sc = self.story.dlg.scenes[scene].clone();
        self.seen.push(sc.id.clone());
        if let Some(rest) = sc.when.strip_prefix("sit:") {
            if let Some(r) = crate::cast::by_id(rest) {
                self.regs[r].secrets += 1;
                self.regs[r].sat_nights.push(self.night);
                self.stats.secrets += 1;
                self.ledger.push(sc.id.clone());
            }
            if let Some(id) = cust {
                if let Some(c) = self.customers.iter_mut().find(|c| c.id == id) {
                    c.talked = true;
                    c.wants_talk = false;
                }
            }
        }
        if sc.id.starts_with("benny_") {
            self.benny_talks += 1;
        }
        self.water = (self.base_water() + self.flags.get("water_live") as f32).clamp(0.0, 100.0).max(self.water.min(self.base_water()));
        self.water = self.base_water().clamp(0.0, 100.0);
        // The office key and the like are set by the scenes' own flags; nothing more to do here.
        self.sync_flags();
        if sc.when == "final" || sc.id.starts_with("final_") {
            self.flags.set("final_done", 1);
        }
    }

    pub fn benny_prompt(&self) -> Option<Prompt> {
        Prompt::tap("Talk to Benny", true)
    }

    fn talk_to_benny(&mut self) {
        self.sync_flags();
        if !self.start_scene_by_id("benny", None, true) {
            let lines = [
                "Fry it slow, serve it hot, never ask where the plates come from.",
                "Dot used to say the grill remembers everybody who ever leaned on it.",
                "Eleven cups on the back shelf. Don't wash those. Don't ask.",
                "You're doing fine. Better than fine. Don't let it go to your head.",
                "Tell Mavis the pie's from the good tin.",
            ];
            let i = (self.time as usize + self.benny_talks as usize) % lines.len();
            self.add_caption("Benny", lines[i], 5.0);
            self.push_event(Ev::Blip);
        }
    }

    // ---------------------------------------------------------- events

    fn fire_events(&mut self) {
        let now = self.clock;
        for i in 0..self.plan.events.len() {
            if self.plan.events[i].fired || self.plan.events[i].at > now {
                continue;
            }
            let kind = self.plan.events[i].kind.clone();
            let ok = match kind {
                Kind::Scene(id) => {
                    if self.dialogue.is_some() || self.guide.on {
                        false
                    } else {
                        let t = format!("event:{}", id);
                        self.start_scene_by_id(&t, None, false);
                        true
                    }
                }
                Kind::Radio(id) => {
                    self.queue_radio(id);
                    true
                }
                Kind::Phone(id) => {
                    self.phone_ringing = Some(id.to_string());
                    self.phone_t = 55.0;
                    true
                }
                Kind::Flicker(d) => {
                    self.flicker_t = d;
                    true
                }
                Kind::Blackout => {
                    self.blackout = true;
                    self.power = 0.0;
                    self.push_event(Ev::Blackout);
                    self.add_caption("", "Everything goes dark. Somewhere in the corridor, a breaker has dropped.", 6.0);
                    true
                }
                Kind::Storm(s) => {
                    self.storm = s;
                    true
                }
                Kind::Thunder => {
                    self.push_event(Ev::Thunder);
                    self.flash_t = 0.5;
                    true
                }
                Kind::Pump(r) => {
                    self.pump_rate = r;
                    self.add_caption("Benny", "Hear that thump in the pipes? Bleed the pump in the back room before she surges.", 7.0);
                    true
                }
                Kind::Benny(t) => {
                    self.add_caption("Benny", t, 6.0);
                    true
                }
            };
            if ok {
                self.plan.events[i].fired = true;
            }
        }
    }

    fn queue_radio(&mut self, id: &str) {
        let when = format!("radio:{}", id);
        let idx = self.story.scene_index(&when).or_else(|| self.story.dlg.find_scene(&when, &self.flags, &[], |_| true));
        if let Some(i) = idx {
            let lines = self.story.dlg.scenes[i].lines.clone();
            self.radio_lines = lines.into_iter().collect::<VecDeque<_>>();
            self.radio_t = 0.0;
        }
    }

    fn fire_arrivals(&mut self) {
        if self.guide.on {
            return;
        }
        let now = self.clock;
        for i in 0..self.plan.arrivals.len() {
            let a = self.plan.arrivals[i];
            if a.fired || a.at > now {
                continue;
            }
            if self.spawn_customer(a.who) {
                self.plan.arrivals[i].fired = true;
            } else if now - a.at > 40.0 {
                // Nowhere to sit: they drive on.
                self.plan.arrivals[i].fired = true;
                self.calm = (self.calm - 2.0).max(0.0);
            }
        }
    }

    // ---------------------------------------------------------- the step

    fn move_player(&mut self, input: &Input, dt: f32) {
        let mult = self.speed_mult();
        let p = &mut self.player;
        p.yaw -= input.look.x;
        p.pitch = (p.pitch - input.look.y).clamp(-1.35, 1.35);
        if self.dialogue.is_some() {
            p.speed = 0.0;
            return;
        }
        let fwd = Vec2::new(-p.yaw.sin(), -p.yaw.cos());
        let right = Vec2::new(p.yaw.cos(), -p.yaw.sin());
        let wish = fwd * input.mv.y + right * input.mv.x;
        let speed = if input.run { RUN } else { WALK } * mult;
        let vel = wish.clamp_length_max(1.0) * speed;
        let old = Vec2::new(p.pos.x, p.pos.z);
        let mut np = old + vel * dt;
        let boxes = layout::colliders(self.flags.get("office_key") > 0 || self.night >= 4, true, true);
        np = layout::resolve(np, layout::RADIUS, &boxes);
        let b = layout::walkable_bounds();
        np = b.clamp(np);
        let moved = (np - old).length();
        p.pos = Vec3::new(np.x, 0.0, np.y);
        p.speed = moved / dt.max(1e-4);
        p.bob += moved * 1.9;
        p.walked += moved;
        if moved > 0.0 && ((p.bob * 2.0).sin() * (p.bob * 2.0 + 0.1).sin() < 0.0) && p.speed > 1.0 && self.step_t <= 0.0 {
            self.step_t = 0.38;
            self.events.push(Ev::Step);
        }
        self.step_t -= dt;
    }

    fn hold_target(&mut self, f: &Option<super::Focus>) -> Option<Target> {
        f.as_ref().filter(|f| f.ok && f.hold).map(|f| f.target)
    }

    fn interact(&mut self, input: &Input, dt: f32) {
        let focus = self.compute_focus();
        // Hold actions fill while the button is down on the same target.
        let ht = self.hold_target(&focus);
        match ht {
            Some(t) if input.interact_held && self.hold_key == Some(t) => {
                let need = match t {
                    Target::Spot(k, _) => self.hold_need(k),
                    _ => 0.6,
                };
                self.hold_t += dt;
                if self.hold_t >= need {
                    self.hold_t = 0.0;
                    if let Target::Spot(k, s) = t {
                        self.perform_spot(k, s);
                        if !matches!(k, layout::SpotKind::Sink) {
                            // One at a time: release and press again.
                            self.hold_key = None;
                            self.hold_lock = true;
                        }
                    }
                }
            }
            Some(t) if input.interact_held && !self.hold_lock => {
                self.hold_key = Some(t);
                self.hold_t = 0.0;
            }
            _ => {
                self.hold_key = None;
                self.hold_t = 0.0;
            }
        }
        if !input.interact_held {
            self.hold_lock = false;
        }
        if let Some(f) = &focus {
            if f.ok && !f.hold && input.interact_pressed {
                match f.target {
                    Target::Spot(k, s) => self.perform_spot(k, s),
                    Target::Customer(id) => self.perform_customer(id),
                    Target::Clear(seat) => self.perform_clear(seat),
                    Target::Benny => self.talk_to_benny(),
                }
            }
        }
        if input.drop {
            self.toss_last();
        }
        self.focus = focus;
    }

    fn tick_captions(&mut self, dt: f32) {
        for c in self.captions.iter_mut() {
            c.ttl -= dt;
        }
        self.captions.retain(|c| c.ttl > 0.0);
        // The radio feeds one line at a time.
        if !self.radio_lines.is_empty() {
            self.radio_t -= dt;
            if self.radio_t <= 0.0 {
                if let Some((who, text)) = self.radio_lines.pop_front() {
                    let who = if who.is_empty() { "RADIO".to_string() } else { who };
                    self.add_caption(&who, &text, 5.0);
                    self.push_event(Ev::Blip);
                    self.radio_t = (text.chars().count() as f32 / 14.0).clamp(3.2, 6.0);
                }
            }
        }
        if let Some(_) = &self.phone_ringing {
            self.phone_t -= dt;
            if self.phone_t <= 0.0 {
                self.phone_ringing = None;
                self.calm = (self.calm - 2.0).max(0.0);
            }
        }
    }

    pub fn step(&mut self, input: &Input, dt: f32) {
        self.time += dt;
        self.hint_t += dt;
        if self.flicker_t > 0.0 {
            self.flicker_t -= dt;
        }
        if self.flash_t > 0.0 {
            self.flash_t -= dt;
        }
        // A conversation freezes the world.
        if self.dialogue.is_some() {
            self.update_dialogue(input, dt);
            self.move_player(&Input { mv: Vec2::ZERO, ..*input }, dt);
            return;
        }
        match self.phase {
            Phase::Intro => {
                self.phase_t += dt;
                self.move_player(input, dt);
                self.interact(input, dt);
                self.tick_captions(dt);
                self.sync_door(dt);
            }
            Phase::Play => {
                self.phase_t += dt;
                self.move_player(input, dt);
                if input.skip {
                    self.skip_guide();
                }
                self.tick_play(input, dt);
            }
            Phase::Closing => {
                self.phase_t += dt;
                self.move_player(input, dt);
                self.interact(input, dt);
                self.tick_captions(dt);
                self.tick_crowd(dt);
                self.sync_door(dt);
                if self.phase_t > 7.0 {
                    self.end_night();
                }
            }
            Phase::Report => {}
        }
    }

    fn sync_door(&mut self, _dt: f32) {}

    fn tick_play(&mut self, input: &Input, dt: f32) {
        // Time: held still during the tutorial.
        if !self.guide.on {
            self.clock += dt * NIGHT_MINUTES / self.secs_per_night;
        } else {
            self.guide.t += dt;
            self.guide.idle += dt;
            self.tutorial_tick();
        }
        self.fire_arrivals();
        self.fire_events();
        self.tick_kitchen(dt);
        self.tick_crowd(dt);
        self.tick_captions(dt);
        self.interact(input, dt);
        self.quiet_t = if self.customers.iter().any(|c| matches!(c.state, CState::Seated | CState::Waiting)) { 0.0 } else { self.quiet_t + dt };
        // Calm settles back toward steady while nothing goes wrong.
        if self.calm < 60.0 {
            self.calm += dt * 0.12;
        }
        if let Some(j) = self.jukebox.as_mut() {
            j.1 += dt;
        }
        self.water = (self.base_water() + (self.night_t() * 3.0)).clamp(0.0, 100.0);
        if self.calm <= 0.0 && !self.guide.on {
            self.walkout();
        }
        if self.wants_check_t <= 0.0 {
            self.wants_check_t = 1.0;
            for i in 0..self.customers.len() {
                self.check_wants_talk(i);
            }
        }
        self.wants_check_t -= dt;
        if self.clock >= NIGHT_MINUTES {
            self.start_closing();
        }
    }

    fn tutorial_tick(&mut self) {
        // The first step completes by walking about.
        if self.guide.step == 0 && self.player.walked > 4.0 {
            self.guide_note("walked");
        }
        // Reminders if the player stalls.
        if self.guide.idle > 25.0 {
            self.guide.idle = 0.0;
            if let Some(t) = self.guide.text() {
                self.add_caption("Benny", t.trim_start_matches("Benny: "), 5.0);
            }
        }
    }

    fn walkout(&mut self) {
        self.calm = 35.0;
        self.water += 4.0;
        self.flags.add("water", 2);
        for i in 0..self.customers.len() {
            if matches!(self.customers[i].state, CState::Seated | CState::Waiting | CState::Eating(_)) {
                self.customers[i].state = CState::Seated;
                self.customers[i].patience = 0.0;
                self.anger(i);
            }
        }
        self.banner("The room empties. Chairs scrape. Somebody leaves the door open.");
    }

    fn start_closing(&mut self) {
        self.phase = Phase::Closing;
        self.phase_t = 0.0;
        self.push_event(Ev::Dawn);
        self.tickets.clear();
        for i in 0..self.customers.len() {
            match self.customers[i].state {
                CState::Seated | CState::Waiting => {
                    self.depart(i, true);
                }
                CState::Eating(_) => {
                    self.finish_eating(i);
                }
                _ => {}
            }
        }
        self.blackout = false;
        self.power = 1.0;
        self.pump_rate = 0.0;
    }

    fn end_night(&mut self) {
        self.phase = Phase::Report;
        let total: u32 = self.regs.iter().map(|r| r.secrets as u32).sum();
        let ending = if self.night >= NIGHTS - 1 {
            self.sync_flags();
            self.story.dlg.pick_ending(&self.flags)
        } else {
            None
        };
        self.ending = ending;
        self.report = Some(Report { night: self.night, stats: self.stats.clone(), money: self.money, water: self.water, calm: self.calm, secrets_total: total, ending });
    }

    /// From the report to the next night's card. Returns false after the last night.
    pub fn advance(&mut self) -> bool {
        if self.night + 1 >= NIGHTS {
            return false;
        }
        self.begin_night(self.night + 1);
        true
    }

    // ---------------------------------------------------------- shop

    pub fn shop(&self) -> Vec<ShopItem> {
        let u = &self.ups;
        vec![
            ShopItem { id: "heat_lamps", name: "Heat lamps over the pass", desc: "Cooked food stays good half again as long.", cost: 40, owned: u.heat_lamps },
            ShopItem { id: "percolator", name: "A bigger percolator", desc: "Pots hold eight cups and brew faster.", cost: 35, owned: u.percolator },
            ShopItem { id: "dish_rack", name: "A second dish rack", desc: "Six more plates and six more cups.", cost: 30, owned: u.dish_rack },
            ShopItem { id: "rubber_mats", name: "Rubber mats", desc: "You walk a little faster.", cost: 25, owned: u.rubber_mats },
            ShopItem { id: "neon", name: "Fix the neon", desc: "The sign hums again. Tips run ten percent higher.", cost: 45, owned: u.neon },
            ShopItem { id: "bell", name: "A real service bell", desc: "The ding when food is ready carries across the room.", cost: 20, owned: u.bell },
            ShopItem { id: "record", name: "Another record for the jukebox", desc: "Three more songs to find. Regulars have favourites.", cost: 30, owned: u.records >= 3 },
            ShopItem { id: "lien", name: "Pay toward Pell's lien", desc: "$150 of the $450 owed on the building.", cost: 150, owned: u.lien_paid >= 450 },
        ]
    }

    pub fn buy(&mut self, id: &str) -> bool {
        let Some(item) = self.shop().into_iter().find(|i| i.id == id) else { return false };
        if item.owned || self.money < item.cost {
            return false;
        }
        self.money -= item.cost;
        match id {
            "heat_lamps" => self.ups.heat_lamps = true,
            "percolator" => self.ups.percolator = true,
            "dish_rack" => self.ups.dish_rack = true,
            "rubber_mats" => self.ups.rubber_mats = true,
            "neon" => self.ups.neon = true,
            "bell" => self.ups.bell = true,
            "record" => self.ups.records = (self.ups.records + 1).min(3),
            "lien" => self.ups.lien_paid += 150,
            _ => {}
        }
        self.sync_flags();
        true
    }

    // ---------------------------------------------------------- saving

    pub fn snapshot(&self) -> SaveData {
        SaveData {
            night: self.night,
            money: self.money,
            regs: self.regs.clone(),
            flags: self.flags.0.clone(),
            seen: self.seen.clone(),
            ups: self.ups.clone(),
            ledger: self.ledger.clone(),
            keepsakes: self.keepsakes,
            guide_done: self.flags.get("guide_done") > 0,
        }
    }

    /// Restores a snapshot taken at the start of a night (saves are written at night's end and on pause).
    pub fn restore(&mut self, d: &SaveData) {
        self.money = d.money;
        self.regs = d.regs.clone();
        if self.regs.len() < crate::cast::COUNT {
            self.regs.resize(crate::cast::COUNT, RegularState::default());
        }
        self.flags = dust_engine::dialogue::Flags(d.flags.clone());
        self.seen = d.seen.clone();
        self.ups = d.ups.clone();
        self.ledger = d.ledger.clone();
        self.keepsakes = d.keepsakes;
        if d.guide_done {
            self.flags.set("guide_done", 1);
        }
        self.begin_night(d.night);
    }

    pub fn ledger_entries(&self) -> Vec<&crate::story::LedgerEntry> {
        self.ledger.iter().filter_map(|id| self.story.ledger_for(id)).collect()
    }

    pub fn label(&self) -> String {
        format!("Night {} · ${} · {} secrets", self.night + 1, self.money, self.regs.iter().map(|r| r.secrets as u32).sum::<u32>())
    }
}
