//! The line: grill, fryer, toaster, pots, taps, dishes. What each spot offers
//! (`spot_prompt`), what it does (`perform_spot`) and how the food ages (`tick_kitchen`).

use super::target::Prompt;
use super::{Cooking, Ev, Sim};
use crate::items::{Held, Item, Quality, HANDS};
use crate::layout::{self, SpotKind};

/// Which thing each grill slot cooks.
pub const GRILL_ITEMS: [Item; layout::GRILL_SLOTS] = [Item::Burger, Item::Burger, Item::Eggs, Item::Pancakes];

impl Sim {
    pub fn pot_size(&self) -> u8 {
        if self.ups.percolator { 8 } else { 6 }
    }

    fn can_carry(&self, item: Item) -> bool {
        if self.hands.len() >= HANDS {
            return false;
        }
        if item.is_drink() { self.st.clean_cups > 0 } else { self.st.clean_plates > 0 }
    }

    fn carry_why(&self, item: Item) -> &'static str {
        if self.hands.len() >= HANDS {
            "Hands full"
        } else if item.is_drink() {
            "No clean cups"
        } else {
            "No clean plates"
        }
    }

    fn pick_up(&mut self, item: Item, q: Quality) {
        if item.is_drink() {
            self.st.clean_cups -= 1;
        } else {
            self.st.clean_plates -= 1;
        }
        self.hands.push(Held { item, q });
        if q == Quality::Burnt {
            self.stats.burnt += 1;
            self.push_event(Ev::Burnt);
        } else {
            self.push_event(Ev::Take);
        }
    }

    /// Tosses the last thing in hand into the sink.
    pub fn toss_last(&mut self) {
        if let Some(h) = self.hands.pop() {
            if h.item.is_drink() {
                self.st.dirty_cups = self.st.dirty_cups.saturating_add(1);
            } else {
                self.st.dirty_plates = self.st.dirty_plates.saturating_add(1);
            }
            self.push_event(Ev::Put);
        }
    }

    fn slot_item(&self, kind: SpotKind, slot: usize) -> Option<Item> {
        match kind {
            SpotKind::Grill => GRILL_ITEMS.get(slot).copied(),
            SpotKind::Fryer => Some(Item::Fries),
            SpotKind::Toaster => Some(Item::Toast),
            SpotKind::Oven => Some(Item::Meatloaf),
            _ => None,
        }
    }

    fn cooking_at(&self, kind: SpotKind, slot: usize) -> Option<Cooking> {
        match kind {
            SpotKind::Grill => self.st.grill.get(slot).copied().flatten(),
            SpotKind::Fryer => self.st.fryer.get(slot).copied().flatten(),
            SpotKind::Toaster => self.st.toaster.get(slot).copied().flatten(),
            SpotKind::Oven => self.st.oven,
            _ => None,
        }
    }

    fn set_cooking(&mut self, kind: SpotKind, slot: usize, c: Option<Cooking>) {
        match kind {
            SpotKind::Grill => self.st.grill[slot] = c,
            SpotKind::Fryer => self.st.fryer[slot] = c,
            SpotKind::Toaster => self.st.toaster[slot] = c,
            SpotKind::Oven => self.st.oven = c,
            _ => {}
        }
    }

    pub fn on_menu(&self, item: Item) -> bool {
        item.from_night() <= self.night
    }

    /// How long a hold takes, for hold-type prompts.
    pub fn hold_need(&self, kind: SpotKind) -> f32 {
        match kind {
            SpotKind::Coffee => 1.1,
            SpotKind::Kettle => 1.4,
            SpotKind::Fountain => 0.9,
            SpotKind::Sink => 1.3,
            SpotKind::FuseBox => 2.5,
            SpotKind::Pump => 3.0,
            SpotKind::CoolerDoor => 1.5,
            _ => 0.6,
        }
    }

    pub fn spot_prompt(&self, kind: SpotKind, slot: usize) -> Option<Prompt> {
        use SpotKind::*;
        match kind {
            Grill | Fryer | Toaster | Oven => {
                let item = self.slot_item(kind, slot)?;
                if !self.on_menu(item) {
                    return None;
                }
                match self.cooking_at(kind, slot) {
                    None => Prompt::tap(format!("Put on {}", item.name().to_lowercase()), true),
                    Some(c) => match self.cook_quality(c.item, c.t) {
                        None => Prompt::tap(format!("{} cooking...", c.item.name()), false),
                        Some(q) => {
                            let ok = self.can_carry(c.item);
                            let txt = if ok {
                                match q {
                                    Quality::Burnt => format!("Take the burnt {}", c.item.name().to_lowercase()),
                                    _ => format!("Take the {}", c.item.name().to_lowercase()),
                                }
                            } else {
                                self.carry_why(c.item).to_string()
                            };
                            Prompt::tap(txt, ok)
                        }
                    },
                }
            }
            Coffee => {
                let p = self.st.pots.get(slot)?;
                if p.brewing > 0.0 {
                    Prompt::tap("Brewing...", false)
                } else if p.cups == 0 {
                    Prompt::tap("Brew a fresh pot", true)
                } else if !self.can_carry(Item::Coffee) {
                    Prompt::tap(self.carry_why(Item::Coffee), false)
                } else {
                    Prompt::hold(format!("Pour coffee ({} left)", p.cups), true)
                }
            }
            Kettle => {
                if !self.on_menu(Item::Tea) {
                    return None;
                }
                if !self.can_carry(Item::Tea) { Prompt::tap(self.carry_why(Item::Tea), false) } else { Prompt::hold("Pour tea", true) }
            }
            Fountain => {
                if !self.can_carry(Item::Soda) { Prompt::tap(self.carry_why(Item::Soda), false) } else { Prompt::hold("Pour a cherry soda", true) }
            }
            Mixer => match self.st.mixer {
                None => Prompt::tap("Start a milkshake", true),
                Some(t) if t < SHAKE_TIME => Prompt::tap("Blending...", false),
                Some(_) => {
                    if self.can_carry(Item::Shake) { Prompt::tap("Take the milkshake", true) } else { Prompt::tap(self.carry_why(Item::Shake), false) }
                }
            },
            Soup => {
                if !self.on_menu(Item::Soup) {
                    return None;
                }
                if self.st.soup == 0 {
                    Prompt::tap("The soup pot is empty", false)
                } else if !self.can_carry(Item::Soup) {
                    Prompt::tap(self.carry_why(Item::Soup), false)
                } else {
                    Prompt::tap(format!("Ladle soup ({} left)", self.st.soup), true)
                }
            }
            Pie => {
                if self.st.pie == 0 {
                    Prompt::tap("No pie. Fetch more from the cooler", false)
                } else if !self.can_carry(Item::Pie) {
                    Prompt::tap(self.carry_why(Item::Pie), false)
                } else {
                    Prompt::tap(format!("Cut a slice of pie ({} left)", self.st.pie), true)
                }
            }
            CoolerDoor => {
                if self.st.pie <= 5 || self.st.soup <= 2 {
                    Prompt::hold("Fetch pie and soup from the cooler", true)
                } else {
                    None
                }
            }
            Sink => {
                let d = self.st.dirty_plates as u32 + self.st.dirty_cups as u32;
                if d > 0 { Prompt::hold(format!("Wash dishes ({} dirty)", d), true) } else { None }
            }
            Jukebox => {
                let now = self.jukebox.map(|(s, _)| crate::music::TITLES[s]).unwrap_or("silent");
                Prompt::tap(format!("Jukebox: {} (next record)", now), true)
            }
            Radio => Prompt::tap("Tune the radio", true),
            Phone => self.phone_ringing.as_ref().map(|_| Prompt { text: "Answer the phone".into(), hold: false, ok: true }),
            Sign => (self.phase == super::Phase::Intro && self.phase_t > 0.2).then(|| Prompt { text: "Flip the sign to OPEN".into(), hold: false, ok: true }),
            FuseBox => self.blackout.then(|| Prompt { text: "Reset the breakers".into(), hold: true, ok: true }),
            Pump => (self.st.pressure > 25.0).then(|| Prompt { text: format!("Bleed the pump ({}%)", self.st.pressure as i32), hold: true, ok: true }),
            Ledger => (self.office_open()).then(|| Prompt { text: "Read Dot's ledger".into(), hold: false, ok: true }),
            Safe => (self.office_open() && self.flags.get("safe_code") > 0 && self.flags.get("safe_open") == 0).then(|| Prompt { text: "Open the safe".into(), hold: false, ok: true }),
            Photo => self.office_open().then(|| Prompt { text: "Look at the photograph".into(), hold: false, ok: true }),
            Hatch => (self.night >= 2).then(|| Prompt { text: "Look down the hatch".into(), hold: false, ok: true }),
            Desk | Register | Plates | Fridge | FrontDoor | BackDoor | Window => None,
        }
    }

    pub fn office_open(&self) -> bool {
        self.flags.get("office_key") > 0
    }

    pub fn perform_spot(&mut self, kind: SpotKind, slot: usize) {
        use SpotKind::*;
        match kind {
            Grill | Fryer | Toaster | Oven => {
                let Some(item) = self.slot_item(kind, slot) else { return };
                match self.cooking_at(kind, slot) {
                    None => {
                        self.set_cooking(kind, slot, Some(Cooking { item, t: 0.0 }));
                        self.push_event(Ev::Put);
                        self.guide_note("put_on");
                    }
                    Some(c) => {
                        if let Some(q) = self.cook_quality(c.item, c.t) {
                            if self.can_carry(c.item) {
                                self.set_cooking(kind, slot, None);
                                self.pick_up(c.item, q);
                                self.guide_note("took_food");
                            }
                        }
                    }
                }
            }
            Coffee => {
                let size = self.pot_size();
                let brew = if self.ups.percolator { 16.0 } else { 22.0 };
                let p = &mut self.st.pots[slot];
                if p.brewing > 0.0 {
                    return;
                }
                if p.cups == 0 {
                    p.brewing = brew;
                    p.cups = 0;
                    let _ = size;
                    self.push_event(Ev::Put);
                } else if self.can_carry(Item::Coffee) {
                    self.st.pots[slot].cups -= 1;
                    self.pick_up(Item::Coffee, Quality::Perfect);
                    self.push_event(Ev::Pour);
                    self.guide_note("poured");
                }
            }
            Kettle => {
                if self.can_carry(Item::Tea) {
                    self.pick_up(Item::Tea, Quality::Perfect);
                    self.push_event(Ev::Pour);
                    self.guide_note("poured");
                }
            }
            Fountain => {
                if self.can_carry(Item::Soda) {
                    self.pick_up(Item::Soda, Quality::Perfect);
                    self.push_event(Ev::Pour);
                    self.guide_note("poured");
                }
            }
            Mixer => match self.st.mixer {
                None => {
                    self.st.mixer = Some(0.0);
                    self.push_event(Ev::Put);
                }
                Some(t) if t >= SHAKE_TIME => {
                    if self.can_carry(Item::Shake) {
                        let q = if t < SHAKE_TIME + 14.0 { Quality::Perfect } else { Quality::Fine };
                        self.st.mixer = None;
                        self.pick_up(Item::Shake, q);
                        self.guide_note("took_food");
                    }
                }
                _ => {}
            },
            Soup => {
                if self.st.soup > 0 && self.can_carry(Item::Soup) {
                    self.st.soup -= 1;
                    self.pick_up(Item::Soup, Quality::Perfect);
                    self.guide_note("took_food");
                }
            }
            Pie => {
                if self.st.pie > 0 && self.can_carry(Item::Pie) {
                    self.st.pie -= 1;
                    self.pick_up(Item::Pie, Quality::Perfect);
                    self.guide_note("took_food");
                }
            }
            CoolerDoor => {
                self.st.pie = (self.st.pie + 6).min(12);
                self.st.soup = (self.st.soup + 5).min(10);
                self.push_event(Ev::Take);
                self.add_caption("", "Pie tins and a pot of soup, cold as the lake. You carry them back.", 4.0);
            }
            Sink => {
                if self.st.dirty_plates > 0 && self.st.clean_plates < self.max_plates() {
                    self.st.dirty_plates -= 1;
                    self.st.clean_plates += 1;
                } else if self.st.dirty_cups > 0 && self.st.clean_cups < self.max_cups() {
                    self.st.dirty_cups -= 1;
                    self.st.clean_cups += 1;
                } else if self.st.dirty_plates > 0 {
                    self.st.dirty_plates -= 1; // the rack is full: the surplus is put away
                } else if self.st.dirty_cups > 0 {
                    self.st.dirty_cups -= 1;
                }
                self.push_event(Ev::Wash);
                self.guide_note("washed");
            }
            Jukebox => {
                let n = crate::music::TITLES.len().min(1 + self.ups.records as usize + 2);
                let next = match self.jukebox {
                    None => Some(0),
                    Some((s, _)) if s + 1 < n => Some(s + 1),
                    _ => None,
                };
                self.jukebox = next.map(|s| (s, 0.0));
                self.push_event(Ev::Clack);
                if let Some(s) = next {
                    self.flags.set("jukebox_song", s as i32 + 1);
                    self.guide_note("jukebox");
                }
            }
            Radio => {
                let lines = crate::music::RADIO_CHATTER;
                let i = (self.time as usize + self.night) % lines.len();
                self.add_caption("RADIO", lines[i], 6.0);
                self.push_event(Ev::Blip);
            }
            Phone => {
                if let Some(id) = self.phone_ringing.take() {
                    self.start_scene_by_id(&format!("phone:{}", id), None, false);
                }
            }
            Sign => {
                if self.phase == super::Phase::Intro {
                    self.begin_play();
                }
            }
            FuseBox => {
                self.blackout = false;
                self.power = 1.0;
                self.push_event(Ev::LightsBack);
                self.guide_note("fuse");
            }
            Pump => {
                self.st.pressure = 0.0;
                self.push_event(Ev::Clack);
                self.guide_note("pump");
            }
            Ledger => {
                self.flags.set("open_ledger", 1);
            }
            Safe => {
                self.start_scene_by_id("event:safe", None, false);
            }
            Photo => {
                let lines = [
                    "Dot at twenty, on the counter, laughing at whoever held the camera. The booth behind her has eleven coffee cups on it.",
                    "Ruth Mercer, 1974, in front of the diner at dawn. Her sleeves are wet to the elbow.",
                    "Dot and Margo on the quarry fence, in coats too big for them. Someone has written TOGETHER on the back.",
                ];
                let i = (self.night + self.flags.get("photo_n") as usize) % lines.len();
                self.flags.add("photo_n", 1);
                self.add_caption("", lines[i], 7.0);
            }
            Hatch => {
                let lines = [
                    "Black water, one rung below the hatch. It is not moving. You are sure it is listening.",
                    "Three knocks from below. A pause. Three knocks.",
                    "The water is so still you can see the bulb in it. There is a second bulb under that one.",
                ];
                let i = (self.time as usize / 7) % lines.len();
                self.add_caption("", lines[i], 6.0);
            }
            _ => {}
        }
    }

    /// Ages everything on the line by `dt`.
    pub fn tick_kitchen(&mut self, dt: f32) {
        let mut dings = 0;
        let mut burns = 0;
        let lamps = self.ups.heat_lamps;
        let ready_burn = |item: Item, t: f32, dt: f32| -> (bool, bool) {
            let Some((ready, good, fine)) = item.cook() else { return (false, false) };
            let k = if lamps { 1.5 } else { 1.0 };
            let was = t;
            let now = t + dt;
            ((was < ready && now >= ready), (was < ready + (good + fine) * k && now >= ready + (good + fine) * k))
        };
        let mut upd = |c: &mut Option<Cooking>| {
            if let Some(c) = c {
                let (d, b) = ready_burn(c.item, c.t, dt);
                c.t += dt;
                if d {
                    dings += 1;
                }
                if b {
                    burns += 1;
                }
            }
        };
        for c in self.st.grill.iter_mut() {
            upd(c);
        }
        for c in self.st.fryer.iter_mut() {
            upd(c);
        }
        for c in self.st.toaster.iter_mut() {
            upd(c);
        }
        upd(&mut self.st.oven);
        for _ in 0..dings {
            self.push_event(Ev::Ding);
            if self.ups.bell {
                self.push_event(Ev::Ding);
            }
        }
        for _ in 0..burns {
            self.push_event(Ev::Burnt);
        }
        if let Some(t) = self.st.mixer.as_mut() {
            let was = *t;
            *t += dt;
            if was < SHAKE_TIME && *t >= SHAKE_TIME {
                self.events.push(Ev::Ding);
            }
        }
        let size = self.pot_size();
        for p in self.st.pots.iter_mut() {
            if p.brewing > 0.0 {
                p.brewing -= dt;
                if p.brewing <= 0.0 {
                    p.brewing = 0.0;
                    p.cups = size;
                    self.events.push(Ev::Ding);
                }
            }
        }
        // The pump.
        if self.pump_rate > 0.0 {
            let before = self.st.pressure;
            self.st.pressure = (self.st.pressure + self.pump_rate * dt).min(100.0);
            if before < 100.0 && self.st.pressure >= 100.0 {
                self.pump_surge();
            }
        }
    }

    fn pump_surge(&mut self) {
        self.water += 3.0;
        self.calm = (self.calm - 6.0).max(0.0);
        self.st.pressure = 55.0;
        self.push_event(Ev::Surge);
        self.banner("The pump coughs and the floor shakes. Water seeps under the back door.");
    }
}

pub const SHAKE_TIME: f32 = 6.0;
