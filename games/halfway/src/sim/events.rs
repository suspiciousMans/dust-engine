//! The story clock: what happens when, the day report, the endings and the
//! day-one guide.

use super::guests::GState;
use super::*;
use crate::furnish::SpotKind;

fn crossing(prev: f32, now: f32, h: f32) -> bool {
    prev < h && now >= h
}

impl Sim {
    fn once(&mut self, key: &str) -> bool {
        if self.fired.iter().any(|k| k == key) {
            return false;
        }
        self.fired.push(key.to_string());
        true
    }

    pub(super) fn tick_events(&mut self, prev: f32, now: f32, dt: f32) {
        let day = self.day;
        // Hettie's lamp has to stay lit.
        if self.lamp_dark >= 2.5 && !self.flag("cold_night") {
            self.set_flag("cold_night");
            self.finish_game();
            return;
        }
        if crossing(prev, now, 17.0) && day >= 2 {
            self.emit(Event::Gust);
        }
        if crossing(prev, now, 20.0) && day >= 2 {
            self.say("Supper time. Guests look to the common room.");
        }
        if crossing(prev, now, 21.5) {
            self.say(if day == 8 { "The longest night begins to turn." } else { "The house is settling for the night." });
        }
        // Gusts down the chimney take a little heat from the ground floor stoves.
        for h in [18.5f32, 23.5, 26.5] {
            if crossing(prev, now, h) && self.storm > 0.4 {
                self.emit(Event::Gust);
                for r in [RoomId::Foyer, RoomId::Common, RoomId::Kitchen, RoomId::Parlor] {
                    let rs = self.room_mut(r);
                    rs.fuel = (rs.fuel - 30.0 * (0.5 + 0.8 * 0.5)).max(0.0);
                }
            }
        }
        // The patrol on day two.
        if day == 2 && crossing(prev, now, 22.5) && self.once("patrol") {
            self.patrol_t = 60.0;
            self.emit(Event::Knock);
            self.say("Lanterns on the slope. Boots, and voices. Keep the house dark.");
        }
        if self.patrol_t > 0.0 {
            self.patrol_t -= dt;
            if self.patrol_t <= 0.0 {
                self.patrol_t = 0.0;
                let lit = [RoomId::Foyer, RoomId::Common, RoomId::Kitchen, RoomId::Parlor].iter().filter(|r| self.room(**r).lamp_on && !self.room(**r).curtains).count();
                if lit == 0 && self.flag("case_hidden") {
                    self.set_flag("lise_hidden");
                    self.say("The lanterns pass the house by. Lise lets out a breath.");
                } else if lit == 0 {
                    self.say("They pass by, but the case was in plain sight. Lise is shaken.");
                    self.set_flag("lise_hidden");
                    self.guest_mut(GuestId::Lise).spirit -= 0.3;
                } else {
                    self.set_flag("lise_found");
                    self.say("A lantern stops at the window. Then moves on, slowly.");
                    self.guest_mut(GuestId::Lise).spirit = (self.guest(GuestId::Lise).spirit - 0.5).max(0.0);
                    self.set_flag("lise_hidden");
                }
            }
        }
        // Ray's song and the record.
        if day >= 3 && crossing(prev, now, 21.0) && self.guest(GuestId::Ray).state == GState::Staying && self.flag("ray_asked") && !self.flag("ray_song") && self.once("raysong") {
            self.trigger("event_ray_song", Some(GuestId::Ray));
        }
        // Hetty at dawn.
        if day == 4 && crossing(prev, now, 29.8) && self.flag("hetty_asked") && self.once("hettidawn") {
            self.trigger("event_hetty_dawn", Some(GuestId::Hetty));
        }
        // Marta's radio.
        if day >= 4 && crossing(prev, now, 21.0) && self.guest(GuestId::Marta).state == GState::Staying && self.flag("marta_asked") && self.once("radio") {
            self.trigger("event_marta_radio", Some(GuestId::Marta));
        }
        // Clocks stop.
        if (day == 4 || day == 6) && crossing(prev, now, 24.6) && self.once("clockstop") {
            self.clock_frozen = true;
            self.emit(Event::ClockStop);
            self.say("Every clock in the house stops at the same instant. The great clock, upstairs.");
        }
        // The fuses and the turn of the century.
        if day == 5 && crossing(prev, now, 23.2) && self.once("breaker") {
            self.tripped = true;
            self.emit(Event::Fuse);
            self.say("The lights go. The fuse box is on the upper landing.");
        }
        if day == 5 && crossing(prev, now, 24.0) && self.guest(GuestId::Jun).state == GState::Staying && self.flag("jun_asked") && self.once("midnight") {
            self.trigger("event_midnight", Some(GuestId::Jun));
        }
        // Jun's call and Priya's readings.
        if self.flag("phone_ready") && !self.flag("jun_called") && self.guest(GuestId::Jun).here() && self.once("phone") {
            self.trigger("event_call", Some(GuestId::Jun));
        }
        if self.guest(GuestId::Priya).state == GState::Staying && self.flag("priya_asked") && self.ask_done(GuestId::Priya, 1) && self.ask_done(GuestId::Priya, 2) && !self.flag("priya_data") && self.once("priyadata") {
            self.trigger("event_priya_data", Some(GuestId::Priya));
        }
        if self.guest(GuestId::Odo).state == GState::Staying && self.ask_done(GuestId::Odo, 1) && self.flag("odo_asked") && !self.flag("odo_comforted") && self.once("odo") {
            self.trigger("event_odo", Some(GuestId::Odo));
        }
        // The finale.
        if day == 8 && crossing(prev, now, 30.2) && self.once("finale") {
            self.flags.set("saved_count", GuestId::ALL.iter().filter(|g| self.guest(**g).outcome == Some(true)).count() as i32);
            if !(self.flag("lost_tobias") || self.flag("lost_lise") || self.flag("lost_ray") || self.flag("lost_hetty") || self.flag("lost_marta") || self.flag("lost_jun") || self.flag("lost_priya") || self.flag("lost_odo")) {
                self.set_flag("all_saved");
            }
            if !self.trigger("finale_full", None) {
                self.trigger("finale", None);
            }
        }
        self.tick_guide();
        // Tutorial pacing: the first night is forgiving.
        if self.guide_on && self.day == 1 {
            for g in &mut self.guests {
                if g.state == GState::Staying {
                    g.chill = (g.chill - dt * 0.01).max(0.0);
                }
            }
        }
    }

    /// Whatever scene just finished.
    pub(super) fn on_scene_end(&mut self, scene: usize, who: Option<GuestId>) {
        let id = self.story.scenes[scene].id.clone();
        if let Some(rest) = id.strip_prefix("arrive_") {
            if let Some(g) = GuestId::ALL.iter().find(|g| g.key() == rest) {
                self.register = Some(*g);
            }
        }
        if id.starts_with("letter_") && self.pending_sleep {
            self.pending_sleep = false;
            self.sleeping = true;
            self.wake_at = DAY_END;
        }
        if id.starts_with("finale") {
            self.finish_game();
        }
        let _ = who;
    }

    pub(super) fn finish_game(&mut self) {
        let e = self.story.pick_ending(&self.flags);
        self.ending = e;
        self.dialogue = None;
        self.sleeping = false;
        self.phase = Phase::Ending;
        self.phase_t = 0.0;
    }

    /// The night is over: who left, who did not.
    pub(super) fn end_day(&mut self) {
        let day = self.day;
        self.sleeping = false;
        self.emit(Event::Dawn);
        self.reports.clear();
        for g in GuestId::ALL {
            let st = self.guest(g).state;
            if !(st == GState::Staying || st == GState::Waiting || st == GState::Knocking) {
                continue;
            }
            let def = g.def();
            let asks = self.asks_done_count(g);
            let mood = self.guest(g).mood();
            let leaving = def.last_night == day;
            let mut saved = None;
            if leaving {
                let ok = asks >= 3 || (asks >= 2 && mood > 0.6);
                saved = Some(ok);
                let room = self.guest(g).room;
                let gs = self.guest_mut(g);
                gs.state = GState::Gone;
                gs.outcome = Some(ok);
                if let Some(r) = room {
                    self.room_mut(r).tenant = None;
                }
                if ok {
                    self.set_flag(&format!("saved_{}", g.key()));
                    if let Some(k) = def.keepsake {
                        self.drawer.push(k);
                    }
                } else {
                    self.set_flag(&format!("lost_{}", g.key()));
                    self.flags.add("lost_count", 1);
                }
            }
            self.reports.push(Report { who: g, mood, saved, gone: leaving });
        }
        // Whoever never made it to the door (or the register) is gone by dawn.
        for g in GuestId::ALL {
            let st = self.guest(g).state;
            if st == GState::Knocking || st == GState::Waiting {
                self.guest_mut(g).state = GState::Gone;
                self.guest_mut(g).outcome = Some(false);
                self.set_flag(&format!("lost_{}", g.key()));
                self.flags.add("lost_count", 1);
            }
        }
        if day >= LAST_DAY {
            self.finish_game();
            return;
        }
        self.phase = Phase::DayEnd;
        self.phase_t = 0.0;
        // Fires burn down overnight while the keeper sleeps; the report shows it.
        self.outcome_note = format!("Logs on the pile: {}.  Lamp oil: {} hours.", self.stock.wood, self.lamp.ceil() as i32);
    }

    /// Start the next day (from the report card).
    pub fn next_day(&mut self) {
        let d = self.day + 1;
        self.begin_day(d);
        // Whatever the house itself provides.
        if d == 3 && !self.drawer.contains(&Item::Thread) {
            self.drawer.push(Item::Thread);
        }
        if d == 4 {
            self.drawer.push(Item::Dressing);
            self.drawer.push(Item::Battery);
        }
        if d >= 2 {
            self.trigger("dawn", None);
        }
    }

    // --------------------------------------------------------------- guide

    /// Day-one markers: one step at a time, each watching what the keeper does.
    pub(super) fn tick_guide(&mut self) {
        if !self.guide_on || self.day != 1 {
            return;
        }
        let room = self.guest(GuestId::Tobias).room.unwrap_or(RoomId::R1);
        loop {
            let done = match self.guide_step {
                0 => self.player.hand.map_or(false, |h| h.item == Item::Log) || self.room(RoomId::Foyer).fuel > 0.0,
                1 => self.room(RoomId::Foyer).fuel > 0.0,
                2 => self.player.hand.map_or(false, |h| h.item == Item::OilCan) || self.lamp_lit(),
                3 => self.lamp_lit(),
                4 => self.guest(GuestId::Tobias).state == GState::Waiting || self.guest(GuestId::Tobias).state == GState::Staying,
                5 => self.guest(GuestId::Tobias).state == GState::Staying,
                6 => self.room(room).bed_made,
                7 => self.ask_done(GuestId::Tobias, 0),
                _ => false,
            };
            if done && self.guide_step < 8 {
                self.guide_step += 1;
            } else {
                break;
            }
        }
        if self.guide_step >= 8 {
            self.guide_on = false;
        }
    }

    /// The guide's current line and where to point at.
    pub fn guide_hint(&self) -> Option<(&'static str, Option<Vec3>)> {
        if !self.guide_on || self.day != 1 || self.phase != Phase::Play {
            return None;
        }
        let spot = |k: SpotKind| self.spot_of(k);
        let room = self.guest(GuestId::Tobias).room.unwrap_or(RoomId::R1);
        Some(match self.guide_step {
            0 => ("The stove is cold. Take logs from the wood pile (E).", spot(SpotKind::WoodPile)),
            1 => ("Feed the foyer stove with a log.", spot(SpotKind::Stove(RoomId::Foyer))),
            2 => ("Hettie's one rule: keep the lamp lit. Take lamp oil.", spot(SpotKind::OilBarrel)),
            3 => ("Fill the lamp in the window.", spot(SpotKind::HettieLamp)),
            4 => ("Someone is coming. Open the front door when they knock.", spot(SpotKind::Door(FRONT_DOOR))),
            5 => ("Welcome your guest. Look at them and press E.", self.guests[0].here().then_some(self.guest(GuestId::Tobias).pos + Vec3::new(0.0, 1.0, 0.0))),
            6 => ("Make his bed: take clean linen, then the bed.", if self.player.hand.map_or(false, |h| h.item == Item::Linen) { spot(SpotKind::Bed(room)) } else { spot(SpotKind::LinenShelf) }),
            _ => ("Start the soup in the kitchen, then bring it to him.", spot(SpotKind::Pot)),
        })
    }
}
