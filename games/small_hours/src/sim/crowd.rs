//! The people: arrivals, seating, ordering, waiting, eating, paying, leaving.

use std::collections::VecDeque;

use dust_engine::glam::Vec3;

use super::target::Prompt;
use super::{CState, Customer, Ev, Leftover, Mood, Sim, Ticket, Who};
use crate::cast;
use crate::items::{Held, Item, Quality};
use crate::layout::{self, SeatKind, STOOLS};

/// Where each regular sits.
pub fn reserved_seat(who: Who) -> Option<usize> {
    match who {
        Who::Regular(i) => Some(match i {
            cast::GUS => STOOLS - 1,
            cast::TOBE => 1,
            cast::BRANDT => 4,
            cast::MARGO => STOOLS + 2,
            cast::MAVIS => STOOLS,
            _ => STOOLS + 7, // Pell, booth 4B
        }),
        _ => None,
    }
}

const MINER_SEATS: [usize; 11] = [STOOLS + 1, STOOLS + 8, STOOLS + 9, STOOLS + 6, STOOLS + 4, STOOLS + 5, STOOLS + 3, STOOLS - 2, STOOLS - 3, STOOLS - 4, STOOLS - 5];

fn all_reserved() -> Vec<usize> {
    let mut v: Vec<usize> = (0..cast::COUNT).filter_map(|i| reserved_seat(Who::Regular(i))).collect();
    v.extend(MINER_SEATS);
    v
}

impl Sim {
    fn pick_seat(&mut self, who: Who) -> Option<usize> {
        match who {
            Who::Regular(_) => {
                let s = reserved_seat(who)?;
                self.seat_free(s).then_some(s)
            }
            Who::Miner(k) => {
                let s = MINER_SEATS[k % 11];
                self.seat_free(s).then_some(s)
            }
            Who::Stranger(_) => {
                let reserved = all_reserved();
                let free: Vec<usize> = (0..self.seats.len()).filter(|s| self.seat_free(*s) && !reserved.contains(s)).collect();
                if free.is_empty() {
                    None
                } else {
                    Some(self.pick(&free))
                }
            }
        }
    }

    fn make_order(&mut self, who: Who) -> Vec<Item> {
        match who {
            Who::Regular(i) => {
                let r = &cast::REGULARS[i];
                let k = self.night.min(r.orders.len() - 1);
                let base = r.orders[k];
                base.iter().copied().filter(|it| self.on_menu(*it)).collect()
            }
            Who::Miner(_) => vec![Item::Coffee],
            Who::Stranger(_) => {
                let menu = self.menu();
                let n = if self.rand() < 0.35 { 1 } else if self.rand() < 0.7 { 2 } else { 3 };
                let mut out: Vec<Item> = Vec::new();
                // Every order has a main or a drink; no duplicates.
                for _ in 0..n {
                    let it = self.pick(&menu);
                    if it == Item::Meatloaf && self.night < 4 {
                        continue;
                    }
                    if !out.contains(&it) {
                        out.push(it);
                    }
                }
                if out.is_empty() {
                    out.push(Item::Coffee);
                }
                out
            }
        }
    }

    /// Someone walks in. Returns false if there was no room.
    pub fn spawn_customer(&mut self, who: Who) -> bool {
        let Some(seat) = self.pick_seat(who) else { return false };
        let s = self.seats[seat].clone();
        let order = self.make_order(who);
        if order.is_empty() {
            return false;
        }
        let id = self.next_id;
        self.next_id += 1;
        let mut path: VecDeque<Vec3> = VecDeque::new();
        path.push_back(layout::DOOR_IN);
        path.push_back(Vec3::new(layout::DOOR_IN.x, 0.0, layout::AISLE_Z));
        path.push_back(s.aisle);
        if let Some(v) = s.via {
            path.push_back(v);
        }
        path.push_back(Vec3::new(s.pos.x, 0.0, s.pos.z));
        let tut = self.tutorial_active();
        let pmax = (44.0 - self.night as f32 * 1.8).max(26.0) * if tut { 3.0 } else { 1.0 };
        let c = Customer {
            id,
            who,
            seat,
            pos: layout::DOOR_OUT,
            yaw: std::f32::consts::PI,
            path,
            state: CState::Walking,
            patience: pmax,
            patience_max: pmax,
            order,
            got: Vec::new(),
            mood: Mood::Content,
            wants_talk: false,
            talked: false,
            anim: 0.0,
            fade: if matches!(who, Who::Miner(_)) { 0.0 } else { 1.0 },
            angry_exit: false,
            paid: 0,
        };
        self.seat_state[seat].taken_by = Some(id);
        self.customers.push(c);
        self.push_event(Ev::DoorChime);
        if matches!(who, Who::Miner(_)) {
            self.push_event(Ev::Ghost);
        }
        true
    }

    pub fn customer_prompt(&self, id: u32) -> Option<Prompt> {
        let c = self.customer(id)?;
        match c.state {
            CState::Seated => Prompt::tap(format!("Take {}'s order", self.display_name(c)), true),
            CState::Waiting | CState::Eating(_) => {
                let owed: Vec<Item> = c.order.iter().copied().filter(|it| !c.got.iter().any(|g| g.item == *it)).collect();
                let carrying = self.hands.iter().any(|h| owed.contains(&h.item));
                if carrying {
                    Prompt::tap(format!("Serve {}", self.display_name(c)), true)
                } else if c.wants_talk && matches!(c.state, CState::Eating(_)) {
                    Prompt::tap(format!("Sit with {}", self.display_name(c)), true)
                } else if matches!(c.state, CState::Waiting) {
                    let names: Vec<&str> = owed.iter().map(|i| i.name()).collect();
                    Prompt::tap(format!("{} wants: {}", self.display_name(c), names.join(", ")), false)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn display_name(&self, c: &Customer) -> String {
        match c.who {
            Who::Regular(i) => cast::REGULARS[i].nick.to_string(),
            Who::Stranger(_) => "them".to_string(),
            Who::Miner(_) => "the quiet one".to_string(),
        }
    }

    pub fn clear_prompt(&self, seat: usize) -> Option<Prompt> {
        let l = self.seat_state[seat].left?;
        if l.keepsake {
            Prompt::tap("Clear the table (something old is left)", true)
        } else if l.cash > 0 {
            Prompt::tap(format!("Clear the table and take ${}", l.cash), true)
        } else {
            Prompt::tap("Clear the table", true)
        }
    }

    pub fn perform_customer(&mut self, id: u32) {
        let Some(idx) = self.customers.iter().position(|c| c.id == id) else { return };
        let state = self.customers[idx].state;
        match state {
            CState::Seated => {
                let c = &mut self.customers[idx];
                c.state = CState::Waiting;
                c.patience_max = (52.0 + 12.0 * c.order.len() as f32 - self.night as f32 * 2.0) * if self.guide.active() { 3.0 } else { 1.0 };
                if matches!(c.who, Who::Miner(_)) {
                    c.patience_max *= 3.0;
                }
                c.patience = c.patience_max;
                let t = Ticket { cust: id, seat: c.seat, items: c.order.clone(), done: vec![false; c.order.len()], age: 0.0 };
                self.tickets.push(t);
                self.push_event(Ev::Order);
                self.guide_note("took_order");
            }
            CState::Waiting | CState::Eating(_) => {
                if !self.serve(idx) && self.customers[idx].wants_talk {
                    self.begin_sit(id);
                }
            }
            _ => {}
        }
    }

    /// Hands over whatever the guest is still owed. Returns true if anything changed hands.
    fn serve(&mut self, idx: usize) -> bool {
        let mut gave = false;
        let id = self.customers[idx].id;
        let mut i = 0;
        while i < self.hands.len() {
            let h = self.hands[i];
            let owed = self.customers[idx].order.iter().filter(|it| **it == h.item).count() > self.customers[idx].got.iter().filter(|g| g.item == h.item).count();
            if owed {
                self.hands.remove(i);
                self.customers[idx].got.push(h);
                if let Some(t) = self.tickets.iter_mut().find(|t| t.cust == id) {
                    if let Some(k) = t.items.iter().enumerate().position(|(k, it)| *it == h.item && !t.done[k]) {
                        t.done[k] = true;
                    }
                }
                gave = true;
            } else {
                i += 1;
            }
        }
        if !gave {
            return false;
        }
        self.push_event(Ev::Serve);
        self.guide_note("served");
        let c = &mut self.customers[idx];
        if c.got.len() >= c.order.len() {
            // Fed. Judge the whole order.
            let avg = c.got.iter().map(|g| g.q.score()).sum::<f32>() / c.got.len() as f32;
            let left = (c.patience / c.patience_max).clamp(0.0, 1.0);
            c.mood = if avg > 0.9 && left > 0.4 { Mood::Happy } else if avg < 0.5 || left < 0.2 { Mood::Cross } else { Mood::Content };
            let eat = match c.who {
                Who::Regular(_) => 22.0,
                Who::Miner(_) => 30.0,
                Who::Stranger(_) => 13.0,
            };
            c.state = CState::Eating(eat);
            let (mood, who) = (c.mood, c.who);
            self.tickets.retain(|t| t.cust != id);
            if let Who::Regular(r) = who {
                let pts = match mood {
                    Mood::Happy => 1.0,
                    Mood::Content => 0.55,
                    Mood::Cross => 0.0,
                };
                self.regs[r].points += pts;
            }
            match mood {
                Mood::Happy => {
                    self.calm = (self.calm + 3.0).min(100.0);
                    self.stats.perfect += 1;
                }
                Mood::Cross => self.calm = (self.calm - 2.0).max(0.0),
                Mood::Content => self.calm = (self.calm + 1.0).min(100.0),
            }
            self.stats.served += 1;
            self.check_wants_talk(idx);
        }
        true
    }

    /// A regular who has been fed and has a scene waiting wants to talk.
    pub fn check_wants_talk(&mut self, idx: usize) {
        let c = &self.customers[idx];
        if c.talked || !matches!(c.state, CState::Eating(_)) {
            return;
        }
        let Some(r) = c.is_regular() else { return };
        self.sync_flags();
        let when = format!("sit:{}", cast::REGULARS[r].id);
        let flags = self.flags.clone();
        let seen = self.seen.clone();
        let avail = self.story.dlg.find_scene(&when, &flags, &seen, |_| true).is_some();
        // A cross guest does not open up tonight.
        let ready = avail && self.customers[idx].mood != Mood::Cross && !self.regs[r].sat_nights.contains(&self.night);
        self.customers[idx].wants_talk = ready;
    }

    pub fn perform_clear(&mut self, seat: usize) {
        if let Some(l) = self.seat_state[seat].left.take() {
            self.st.dirty_plates = self.st.dirty_plates.saturating_add(l.plates);
            self.st.dirty_cups = self.st.dirty_cups.saturating_add(l.cups);
            self.money += l.cash;
            self.stats.sales += l.cash;
            if l.keepsake {
                self.keepsakes += 1;
                self.stats.keepsakes += 1;
                self.add_caption("", "An old brass button, still wet. You put it in your pocket without deciding to.", 5.0);
            }
            self.push_event(if l.cash > 0 { Ev::Cash } else { Ev::Put });
            self.guide_note("cleared");
        }
    }

    pub(super) fn finish_eating(&mut self, idx: usize) {
        let c = self.customers[idx].clone();
        let sum: i32 = c.got.iter().map(|g| g.item.price()).sum();
        let q = if c.got.is_empty() { 0.0 } else { c.got.iter().map(|g| g.q.score()).sum::<f32>() / c.got.len() as f32 };
        let left = (c.patience / c.patience_max).clamp(0.0, 1.0);
        let tip_rate = (0.08 + 0.18 * q + 0.1 * left) * if self.ups.neon { 1.1 } else { 1.0 } * if self.calm < 25.0 { 0.5 } else { 1.0 };
        let tip = if matches!(c.who, Who::Miner(_)) { 0 } else { ((sum as f32 * tip_rate).round() as i32).max(if q > 0.5 { 1 } else { 0 }) };
        let cash = if matches!(c.who, Who::Miner(_)) { 0 } else { sum + tip };
        let plates = c.got.iter().filter(|g| !g.item.is_drink()).count() as u8;
        let cups = c.got.iter().filter(|g| g.item.is_drink()).count() as u8;
        let keepsake = matches!(c.who, Who::Miner(_)) && self.rand() < 0.5;
        self.seat_state[c.seat].left = Some(Leftover { plates, cups, cash, keepsake });
        self.stats.tips += tip;
        self.depart(idx, false);
    }

    /// Sends a guest to the door; `angry` means they storm out and pay nothing for what is missing.
    pub fn depart(&mut self, idx: usize, angry: bool) {
        let seat = self.customers[idx].seat;
        let s = self.seats[seat].clone();
        let c = &mut self.customers[idx];
        c.state = CState::Leaving;
        c.angry_exit = angry;
        c.wants_talk = false;
        c.path.clear();
        let from = Vec3::new(c.pos.x, 0.0, c.pos.z);
        c.pos = from;
        if let Some(v) = s.via {
            c.path.push_back(v);
        }
        c.path.push_back(s.aisle);
        c.path.push_back(Vec3::new(layout::DOOR_IN.x, 0.0, layout::AISLE_Z));
        c.path.push_back(layout::DOOR_IN);
        c.path.push_back(layout::DOOR_OUT);
        self.seat_state[seat].taken_by = None;
    }

    pub(super) fn anger(&mut self, idx: usize) {
        let c = self.customers[idx].clone();
        // Pay for whatever they did get.
        let sum: i32 = c.got.iter().map(|g| g.item.price()).sum();
        if sum > 0 {
            let plates = c.got.iter().filter(|g| !g.item.is_drink()).count() as u8;
            let cups = c.got.iter().filter(|g| g.item.is_drink()).count() as u8;
            self.seat_state[c.seat].left = Some(Leftover { plates, cups, cash: sum, keepsake: false });
        }
        self.tickets.retain(|t| t.cust != c.id);
        self.stats.angry += 1;
        if matches!(c.who, Who::Miner(_)) {
            // They never complain. The room just gets colder.
            self.water += 1.5;
            self.calm = (self.calm - 2.0).max(0.0);
        } else {
            self.calm = (self.calm - 9.0).max(0.0);
            self.water += 0.6;
            self.push_event(Ev::Angry);
        }
        if let Who::Regular(r) = c.who {
            self.regs[r].points = (self.regs[r].points - 1.0).max(0.0);
        }
        self.depart(idx, true);
    }

    /// Walks, waits, eats, leaves.
    pub fn tick_crowd(&mut self, dt: f32) {
        let tut = self.tutorial_active();
        let calm_k = if self.calm > 65.0 { 0.9 } else if self.calm < 30.0 { 1.2 } else { 1.0 };
        let night_k = 1.0 + self.night as f32 * 0.04;
        let mut angry = Vec::new();
        let mut done = Vec::new();
        let mut gone = Vec::new();
        for (idx, c) in self.customers.iter_mut().enumerate() {
            c.anim += dt;
            if matches!(c.who, Who::Miner(_)) {
                let target = if matches!(c.state, CState::Leaving) && c.path.len() <= 2 { 0.0 } else { 1.0 };
                c.fade += (target - c.fade) * (dt * 1.4).min(1.0);
            }
            match c.state {
                CState::Walking | CState::Leaving => {
                    let speed = 1.35;
                    if let Some(next) = c.path.front().copied() {
                        let d = next - c.pos;
                        let flat = Vec3::new(d.x, 0.0, d.z);
                        let len = flat.length();
                        let step = speed * dt;
                        if len <= step.max(0.02) {
                            c.pos = Vec3::new(next.x, 0.0, next.z);
                            c.path.pop_front();
                        } else {
                            c.pos += flat / len * step;
                            c.yaw = (-flat.x).atan2(-flat.z);
                        }
                    } else if c.state == CState::Walking {
                        c.state = CState::Seated;
                        c.yaw = self.seats[c.seat].yaw;
                        c.pos = Vec3::new(self.seats[c.seat].pos.x, 0.0, self.seats[c.seat].pos.z);
                    } else {
                        gone.push(idx);
                    }
                }
                CState::Seated | CState::Waiting => {
                    if !tut {
                        let rate = night_k * calm_k * if matches!(c.who, Who::Miner(_)) { 0.25 } else { 1.0 };
                        c.patience -= dt * rate;
                        if c.patience <= 0.0 {
                            angry.push(idx);
                        }
                    }
                }
                CState::Eating(left) => {
                    // A guest with something to say lingers.
                    let rate = if c.wants_talk { 0.25 } else { 1.0 };
                    let nl = left - dt * rate;
                    c.state = CState::Eating(nl);
                    if nl <= 0.0 {
                        done.push(idx);
                    }
                }
            }
        }
        for idx in angry {
            self.anger(idx);
        }
        for idx in done {
            self.finish_eating(idx);
        }
        // Remove those who have left (reverse order so indices hold).
        gone.sort_unstable();
        for idx in gone.into_iter().rev() {
            self.customers.remove(idx);
        }
        for t in self.tickets.iter_mut() {
            t.age += dt;
        }
        self.door_open = self.door_target(dt);
        let _ = SeatKind::Stool;
        let _ = (Held { item: Item::Coffee, q: Quality::Perfect },);
    }

    fn door_target(&self, dt: f32) -> f32 {
        let near = self.customers.iter().any(|c| (c.pos - layout::DOOR_IN).length() < 2.2 && c.fade > 0.2) || (self.player.pos - layout::DOOR_IN).length() < 1.8;
        let target = if near { 1.0 } else { 0.0 };
        self.door_open + (target - self.door_open) * (dt * 6.0).min(1.0)
    }
}
