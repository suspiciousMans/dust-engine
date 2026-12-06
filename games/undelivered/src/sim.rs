//! The whole game with no window attached: the carrier, the cold, the lantern,
//! the Hush, the weather, the letters and the conversations. `scene` draws it,
//! `main` feeds it input, the tests play it.

use dust_engine::dialogue::{DialogueEvent, Flags, Runner, Stage, View, VoterInput};
use dust_engine::glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::legs::{Bldg, PickKind, LEG_COUNT};
use crate::story::{Story, CARRIER_LETTERS, LETTERS, RULES};
use crate::world::{World, Rng};

pub const PLAYER_R: f32 = 0.45;
pub const WALK: f32 = 3.7;
pub const RUN: f32 = 6.0;
pub const LANTERN_R: f32 = 11.0;
pub const FIRE_R: f32 = 7.5;
pub const FIRE_LIFE: f32 = 170.0;
pub const FLARE_R: f32 = 21.0;
pub const INTRO_LEN: f32 = 5.0;
pub const REST_LEN: f32 = 6.0;
pub const ENDING_LEN: f32 = 14.0;
/// Seconds of real time per game hour (1 game minute per second).
pub const SECS_PER_HOUR: f32 = 60.0;
pub const NOTE_COUNT: usize = 10;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Intro,
    Play,
    Resting,
    Ending,
    Finished,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    Footstep,
    Pickup,
    Fire,
    Flask,
    LanternOn,
    LanternOff,
    Flare,
    Knock,
    Delivered,
    Burned,
    Rule,
    NoteRead,
    Collapse,
    Taken,
    Plunge,
    IceCrack,
    StormStart,
    StormEnd,
    WalkerSeen,
    Dusk,
    SceneStart,
    SceneEnd,
    Blip,
    Choice,
    Rest,
    Travel(usize),
    Autosave,
    EndingStart,
    GuideDone,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(from = "u8", into = "u8")]
pub enum Hold {
    /// Carrier letter not found yet.
    Absent,
    Held,
    /// Lying in the snow somewhere (dropped).
    Dropped,
    Delivered,
    Burned,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub hold: Hold,
    pub read: bool,
}

// Saves go through a generic value tree, which has no unit enums: store these as numbers.
impl From<Hold> for u8 {
    fn from(h: Hold) -> u8 {
        h as u8
    }
}
impl From<u8> for Hold {
    fn from(n: u8) -> Hold {
        match n {
            1 => Hold::Held,
            2 => Hold::Dropped,
            3 => Hold::Delivered,
            4 => Hold::Burned,
            _ => Hold::Absent,
        }
    }
}
impl From<Guide> for u8 {
    fn from(g: Guide) -> u8 {
        g as u8
    }
}
impl From<u8> for Guide {
    fn from(n: u8) -> Guide {
        use Guide::*;
        [Look, Walk, Post, Lantern, Kindling, Fire, Satchel, Door, Hush, Done].get(n as usize).copied().unwrap_or(Done)
    }
}

/// 8 village letters, 2 carrier letters, then Bag Zero.
pub const ENTRIES: usize = LETTERS.len() + CARRIER_LETTERS.len() + 1;
pub const BAG: usize = ENTRIES - 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Door(usize),
    Hearth(usize),
    Rule(usize),
    Cairn(usize),
    Note(usize),
    Drop(usize),
}

pub struct Fire {
    pub pos: Vec3,
    pub left: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WalkerMode {
    Waiting,
    Seen,
    Stalking,
    Fleeing,
    Stunned,
}

pub struct Walker {
    pub pos: Vec3,
    pub home: Vec3,
    pub yaw: f32,
    pub number: u8,
    pub mode: WalkerMode,
    pub stun: f32,
    pub stride: f32,
    pub cool: f32,
    pub visible: f32,
}

impl Walker {
    pub fn friend(&self) -> bool {
        self.number == 0
    }
}

pub struct Player {
    pub pos: Vec3,
    pub yaw: f32,
    pub moving: bool,
    pub running: bool,
    pub stride: f32,
    pub speed: f32,
}

pub struct Drop {
    pub pos: Vec3,
    pub entry: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(from = "u8", into = "u8")]
pub enum Guide {
    Look,
    Walk,
    Post,
    Lantern,
    Kindling,
    Fire,
    Satchel,
    Door,
    Hush,
    Done,
}

impl Guide {
    pub fn next(self) -> Guide {
        use Guide::*;
        match self {
            Look => Walk,
            Walk => Post,
            Post => Lantern,
            Lantern => Kindling,
            Kindling => Fire,
            Fire => Satchel,
            Satchel => Door,
            Door => Hush,
            Hush => Done,
            Done => Done,
        }
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct SimInput {
    /// x right, y forward.
    pub mv: Vec2,
    pub look: Vec2,
    pub run: bool,
    pub interact: bool,
    pub lantern: bool,
    pub flare: bool,
    pub fire: bool,
    pub flask: bool,
    pub hunker: bool,
    pub confirm: bool,
    pub nav: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Save {
    pub leg: usize,
    pub hour: f32,
    pub warmth: f32,
    pub oil: f32,
    pub kindling: u32,
    pub flasks: u32,
    pub lantern_on: bool,
    pub entries: Vec<Entry>,
    pub notes: Vec<bool>,
    pub picked: Vec<bool>,
    pub rules_read: Vec<bool>,
    pub flags: Flags,
    pub scenes_seen: Vec<String>,
    pub collapses: u32,
    pub delivered: u32,
    pub burned: u32,
    pub pos: [f32; 3],
    pub max_t: f32,
    pub played: f32,
    pub guide: Guide,
    pub tutorial: bool,
    pub last_hearth: [f32; 3],
    pub office_stage: u32,
}

fn night_of(hour: f32) -> f32 {
    let d = hour.rem_euclid(24.0);
    if d >= 18.5 || d < 6.5 {
        1.0
    } else if d >= 16.0 {
        (d - 16.0) / 2.5
    } else if d < 8.5 {
        (8.5 - d) / 2.0
    } else {
        0.0
    }
}

pub fn clock_text(hour: f32) -> String {
    let h = hour.rem_euclid(24.0);
    format!("{:02}:{:02}", h as u32, ((h - h.floor()) * 60.0) as u32)
}

pub struct Sim {
    pub story: Story,
    pub world: World,
    pub leg: usize,
    pub player: Player,
    pub warmth: f32,
    pub hunkering: bool,
    /// Gentler cold (settings).
    pub gentle: bool,
    pub oil: f32,
    pub lantern_on: bool,
    pub kindling: u32,
    pub flasks: u32,
    pub flare_t: f32,
    pub flare_cd: f32,
    pub fires: Vec<Fire>,
    pub hour: f32,
    pub storm: f32,
    pub storm_left: f32,
    pub storm_peak: f32,
    pub storms_done: Vec<bool>,
    pub entries: [Entry; ENTRIES],
    pub notes: [bool; NOTE_COUNT],
    pub picked: Vec<bool>,
    pub rules_read: Vec<bool>,
    pub drops: Vec<Drop>,
    pub walkers: Vec<Walker>,
    pub flags: Flags,
    pub scenes_seen: Vec<String>,
    pub dialogue: Option<Runner>,
    pub queued: Option<(String, f32)>,
    pub phase: Phase,
    pub phase_t: f32,
    pub rest: Option<f32>,
    pub ending: Option<usize>,
    pub events: Vec<Event>,
    pub target: Option<Target>,
    pub subtitle: Option<(String, String, f32)>,
    pub cam_yaw: f32,
    pub cam_pitch: f32,
    pub cam_dist: f32,
    pub time: f32,
    pub played: f32,
    pub collapses: u32,
    pub delivered: u32,
    pub burned: u32,
    pub taken_count: u32,
    pub max_t: f32,
    pub guide: Guide,
    pub tutorial: bool,
    guide_t: f32,
    guide_walked: f32,
    guide_look: f32,
    pub last_hearth: Vec3,
    pub office_stage: u32,
    crack: Vec<f32>,
    last_dry: Vec3,
    pub flash: f32,
    pub cold_flash: f32,
    pending_delivery: Option<usize>,
    pending_office: Option<u8>,
    pending_collapse_scene: bool,
    pub satchel_seen: bool,
    pub night: f32,
    pub was_night: bool,
    pub rng: Rng,
    pub banner: Option<(String, String, f32)>,
    pub prev_t: f32,
}

impl Sim {
    pub fn new(story: Story) -> Sim {
        let world = World::build(0);
        let start = world.start;
        let mut s = Sim {
            story,
            leg: 0,
            player: Player { pos: start, yaw: std::f32::consts::PI, moving: false, running: false, stride: 0.0, speed: 0.0 },
            warmth: 1.0,
            hunkering: false,
            gentle: false,
            oil: 0.85,
            lantern_on: false,
            kindling: 0,
            flasks: 1,
            flare_t: 0.0,
            flare_cd: 0.0,
            fires: Vec::new(),
            hour: 9.0,
            storm: 0.0,
            storm_left: 0.0,
            storm_peak: 0.0,
            storms_done: Vec::new(),
            entries: [Entry { hold: Hold::Absent, read: false }; ENTRIES],
            notes: [false; NOTE_COUNT],
            picked: Vec::new(),
            rules_read: Vec::new(),
            drops: Vec::new(),
            walkers: Vec::new(),
            flags: Flags::default(),
            scenes_seen: Vec::new(),
            dialogue: None,
            queued: None,
            phase: Phase::Intro,
            phase_t: 0.0,
            rest: None,
            ending: None,
            events: Vec::new(),
            target: None,
            subtitle: None,
            cam_yaw: 0.0,
            cam_pitch: 0.32,
            cam_dist: 6.2,
            time: 0.0,
            played: 0.0,
            collapses: 0,
            delivered: 0,
            burned: 0,
            taken_count: 0,
            max_t: 0.0,
            guide: Guide::Look,
            tutorial: true,
            guide_t: 0.0,
            guide_walked: 0.0,
            guide_look: 0.0,
            last_hearth: start,
            office_stage: 0,
            crack: Vec::new(),
            last_dry: start,
            flash: 0.0,
            cold_flash: 0.0,
            pending_delivery: None,
            pending_office: None,
            pending_collapse_scene: false,
            satchel_seen: false,
            night: 0.0,
            was_night: false,
            rng: Rng(0xC0FFEE),
            banner: None,
            prev_t: 0.0,
            world,
        };
        s.new_game();
        s
    }

    /// Back to the very beginning: leg one, a full satchel.
    pub fn new_game(&mut self) {
        self.flags = Flags::default();
        self.scenes_seen.clear();
        self.dialogue = None;
        self.queued = None;
        self.entries = [Entry { hold: Hold::Absent, read: false }; ENTRIES];
        for i in 0..LETTERS.len() {
            self.entries[i].hold = Hold::Held;
        }
        self.entries[BAG].hold = Hold::Held;
        self.notes = [false; NOTE_COUNT];
        self.collapses = 0;
        self.delivered = 0;
        self.burned = 0;
        self.taken_count = 0;
        self.warmth = 1.0;
        self.oil = 0.85;
        self.kindling = 0;
        self.flasks = 1;
        self.lantern_on = false;
        self.guide = Guide::Look;
        self.guide_t = 0.0;
        self.guide_walked = 0.0;
        self.guide_look = 0.0;
        self.office_stage = 0;
        self.ending = None;
        self.phase = Phase::Intro;
        self.phase_t = 0.0;
        self.rest = None;
        self.played = 0.0;
        self.satchel_seen = false;
        self.drops.clear();
        self.load_leg(0, true);
        self.queue_scene("prologue", 2.0);
    }

    /// Builds leg `leg` and puts the carrier at its start.
    pub fn load_leg(&mut self, leg: usize, fresh: bool) {
        self.leg = leg.min(LEG_COUNT - 1);
        self.world = World::build(self.leg);
        let w = &self.world;
        self.picked = vec![false; w.pickups.len()];
        self.rules_read = vec![false; w.rules.len()];
        self.crack = vec![0.0; w.ice.len()];
        self.storms_done = vec![false; w.def.storms.len()];
        self.storm = 0.0;
        self.storm_left = 0.0;
        self.fires.clear();
        self.drops.clear();
        self.max_t = 0.0;
        self.player.pos = w.start;
        self.player.moving = false;
        self.last_dry = w.start;
        self.last_hearth = w.stations.first().map(|s| s.hearth).unwrap_or(w.start);
        if fresh {
            self.hour = w.def.start_hour;
        }
        // Face up the trail.
        let (p, d) = w.trail_at(0.02);
        let _ = p;
        self.player.yaw = d.x.atan2(d.y);
        self.cam_yaw = self.player.yaw + std::f32::consts::PI;
        self.cam_pitch = 0.3;
        self.spawn_walkers();
        self.night = night_of(self.hour);
        self.was_night = self.night > 0.5;
        self.target = None;
        self.prev_t = 0.0;
    }

    fn spawn_walkers(&mut self) {
        self.walkers.clear();
        let leg = self.leg;
        let hush: Vec<_> = self.world.hush.clone();
        for h in &hush {
            // The shadow only walks with you once you know the Wood.
            if h.number == 0 && leg < 2 {
                continue;
            }
            let yw = self.rng_f() * 6.0;
            self.walkers.push(Walker { pos: h.pos, home: h.pos, yaw: yw, number: h.number, mode: WalkerMode::Waiting, stun: 0.0, stride: 0.0, cool: 0.0, visible: 0.0 });
        }
    }

    fn rng_f(&mut self) -> f32 {
        self.rng.f()
    }

    pub fn flag(&self, name: &str) -> i32 {
        self.flags.get(name)
    }

    // ---- conversations ----

    pub fn scene_seen(&self, id: &str) -> bool {
        self.scenes_seen.iter().any(|s| s == id)
    }

    pub fn find_scene(&self, when: &str) -> Option<usize> {
        self.story.dlg.find_scene(when, &self.flags, &self.scenes_seen, |_| true)
    }

    pub fn queue_scene(&mut self, when: &str, delay: f32) {
        self.queued = Some((when.to_string(), delay));
    }

    /// Starts a scene now. False if another is playing or none is left.
    pub fn start_scene(&mut self, when: &str) -> bool {
        if self.dialogue.is_some() {
            return false;
        }
        let Some(idx) = self.find_scene(when) else { return false };
        let id = self.story.dlg.scenes[idx].id.clone();
        self.scenes_seen.push(id);
        self.dialogue = Some(Runner::start(idx));
        self.events.push(Event::SceneStart);
        true
    }

    pub fn dialogue_view(&self) -> Option<View> {
        self.dialogue.as_ref().map(|d| d.view(&self.story.dlg, 1))
    }

    fn update_dialogue(&mut self, dt: f32, input: &SimInput) {
        if self.dialogue.is_none() {
            if let Some((when, delay)) = self.queued.clone() {
                if self.phase == Phase::Play && self.rest.is_none() {
                    if delay <= dt {
                        self.queued = None;
                        self.start_scene(&when);
                    } else {
                        self.queued = Some((when, delay - dt));
                    }
                }
            }
        }
        let Some(mut d) = self.dialogue.take() else { return };
        let inputs = [VoterInput { confirm: input.confirm || (input.interact && d.stage() != Stage::Choose), nav: input.nav }];
        let (finished, events) = d.update(dt, &self.story.dlg, &mut self.flags, &inputs);
        for e in events {
            match e {
                DialogueEvent::Blip => self.events.push(Event::Blip),
                DialogueEvent::Choice { .. } => self.events.push(Event::Choice),
                _ => {}
            }
        }
        if finished {
            let sc = self.story.dlg.scenes[d.scene()].clone();
            self.events.push(Event::SceneEnd);
            self.after_scene(&sc.id, &sc.when);
        } else {
            self.dialogue = Some(d);
        }
    }

    fn after_scene(&mut self, id: &str, when: &str) {
        // Deliveries finish with the scene.
        if let Some(n) = when.strip_prefix("deliver_").and_then(|s| s.parse::<usize>().ok()) {
            if self.pending_delivery == Some(n) {
                self.pending_delivery = None;
                self.entries[n].hold = Hold::Delivered;
                self.delivered += 1;
                self.flags.add("delivered", 1);
                self.events.push(Event::Delivered);
                if self.guide == Guide::Door {
                    self.advance_guide();
                }
            }
        }
        if when == "hearth_open_bag" || id == "hearth_3" {
            // The only way to read Bag Zero is to have broken its wax.
            if self.flags.get("open_bag") > 0 {
                self.entries[BAG].read = true;
            }
        }
        match when {
            "counter" => {
                self.office_stage = 1;
                self.office_chain();
            }
            "office_tobiah" => {
                self.entries[LETTERS.len()].hold = Hold::Delivered;
                self.flags.set("c1_done", 1);
                self.office_chain();
            }
            "office_anselm" => {
                self.entries[LETTERS.len() + 1].hold = Hold::Delivered;
                self.flags.set("c2_done", 1);
                self.office_chain();
            }
            "final" => {
                self.finish_game();
            }
            w if w.starts_with("hearth_") => {
                self.rest = Some(0.0);
                self.events.push(Event::Rest);
            }
            _ => {}
        }
    }

    /// After the counter: the next scene the Office has for the carrier.
    fn office_chain(&mut self) {
        if self.flags.get("has_c1") > 0 && self.flags.get("c1_done") == 0 {
            self.queue_scene("office_tobiah", 0.4);
        } else if self.flags.get("has_c2") > 0 && self.flags.get("c2_done") == 0 {
            self.queue_scene("office_anselm", 0.4);
        } else {
            self.office_stage = 2;
        }
    }

    /// Whether the true ending is within reach (the clerk's open question).
    pub fn forwardable(&self) -> bool {
        self.delivered >= 7 && self.burned <= 1 && self.flags.get("c1_done") > 0 && self.flags.get("c2_done") > 0 && self.flags.get("open_bag") > 0
    }

    fn finish_game(&mut self) {
        self.ending = self.story.dlg.pick_ending(&self.flags);
        self.phase = Phase::Ending;
        self.phase_t = 0.0;
        self.events.push(Event::EndingStart);
    }

    // ---- satchel ----

    pub fn entry_title(&self, i: usize) -> (String, String) {
        if i < LETTERS.len() {
            (format!("To {}", LETTERS[i].to), format!("{} · from {}", LETTERS[i].place, LETTERS[i].from))
        } else if i < BAG {
            let c = &CARRIER_LETTERS[i - LETTERS.len()];
            (c.title.to_string(), c.from.to_string())
        } else if self.flags.get("open_bag") > 0 {
            ("Bag Zero".into(), "Odile Venn, to the Wood of Kettle".into())
        } else {
            ("Bag Zero".into(), "Black wax. Hand to hand, to the Warden.".into())
        }
    }

    pub fn entry_text(&self, i: usize) -> String {
        if i < LETTERS.len() {
            LETTERS[i].text.to_string()
        } else if i < BAG {
            CARRIER_LETTERS[i - LETTERS.len()].text.to_string()
        } else if self.flags.get("open_bag") > 0 {
            crate::story::BAG_ZERO.to_string()
        } else {
            "The wax is black and thick and warm. It has Odile's thumb in it. You are not to open it.".to_string()
        }
    }

    pub fn held(&self) -> Vec<usize> {
        (0..ENTRIES).filter(|&i| self.entries[i].hold == Hold::Held).collect()
    }

    pub fn mark_read(&mut self, i: usize) {
        if self.entries[i].hold == Hold::Held {
            self.entries[i].read = true;
        }
    }

    pub fn near_warmth(&self, pos: Vec3) -> bool {
        self.warm_source(pos) > 0.0
    }

    /// Burn a held letter: warmth now, a debt for later.
    pub fn burn(&mut self, i: usize) -> bool {
        if self.entries[i].hold != Hold::Held || self.warm_source(self.player.pos) <= 0.0 {
            return false;
        }
        self.entries[i].hold = Hold::Burned;
        self.warmth = (self.warmth + 0.45).min(1.0);
        self.burned += 1;
        self.flags.add("burned", 1);
        self.events.push(Event::Burned);
        true
    }

    pub fn use_flask(&mut self) -> bool {
        if self.flasks == 0 || self.warmth >= 0.97 {
            return false;
        }
        self.flasks -= 1;
        self.warmth = (self.warmth + 0.4).min(1.0);
        self.events.push(Event::Flask);
        true
    }

    // ---- reading the world ----

    /// 0 = nothing, otherwise how strongly a heat source warms this spot (per second).
    pub fn warm_source(&self, pos: Vec3) -> f32 {
        let mut best = 0.0f32;
        for s in &self.world.stations {
            if s.hearth.distance(pos) < s.radius {
                best = best.max(0.075);
            }
        }
        for f in &self.fires {
            if f.pos.distance(pos) < FIRE_R {
                best = best.max(0.055 * (f.left / 20.0).min(1.0));
            }
        }
        best
    }

    /// Whether this point is held back from the Hush by light or fire.
    pub fn lit(&self, pos: Vec3) -> bool {
        if self.lantern_on && self.oil > 0.0 && pos.distance(self.player.pos) < LANTERN_R {
            return true;
        }
        if self.flare_t > 0.0 && pos.distance(self.player.pos) < FLARE_R {
            return true;
        }
        self.fires.iter().any(|f| f.pos.distance(pos) < FIRE_R + 3.0) || self.world.stations.iter().any(|s| s.hearth.distance(pos) < s.radius + 3.0)
    }

    pub fn cam_eye(&self) -> Vec3 {
        let t = self.cam_target();
        let dir = Vec3::new(self.cam_yaw.sin() * self.cam_pitch.cos(), self.cam_pitch.sin(), self.cam_yaw.cos() * self.cam_pitch.cos());
        t + dir * self.cam_dist
    }

    pub fn cam_target(&self) -> Vec3 {
        self.player.pos + Vec3::new(0.0, 1.55, 0.0)
    }

    fn forward(&self) -> Vec2 {
        Vec2::new(-self.cam_yaw.sin(), -self.cam_yaw.cos())
    }

    pub fn is_night(&self) -> bool {
        self.night > 0.5
    }

    pub fn darkness(&self) -> f32 {
        (self.night + self.storm * 0.55).min(1.0)
    }

    /// How much the Wood presses: night, storm, the leg, quieted by every letter delivered.
    pub fn pressure(&self) -> f32 {
        let leg_base = self.world.def.hush_active;
        (leg_base + self.night * 0.5 + self.storm * 0.3 - self.delivered as f32 * 0.025).clamp(0.0, 1.0)
    }

    pub fn unfinished_here(&self) -> usize {
        self.world.doors.iter().filter(|d| d.letter < LETTERS.len() && self.entries[d.letter].hold != Hold::Delivered).count()
    }

    pub fn leg_name(&self) -> &'static str {
        self.world.def.name
    }

    pub fn objective(&self) -> String {
        if self.phase == Phase::Ending {
            return String::new();
        }
        if self.leg == LEG_COUNT - 1 {
            return if self.office_stage < 2 { "Climb to the Dead Letter Office".into() } else { "Say what the Post should do".into() };
        }
        for d in &self.world.doors {
            if d.letter < LETTERS.len() && self.entries[d.letter].hold == Hold::Held {
                return format!("Deliver to {} at {}", LETTERS[d.letter].to, d.name);
            }
        }
        match self.world.village() {
            Some(v) => format!("Rest at the {} hearth", v.name),
            None => "Walk".into(),
        }
    }

    // ---- stepping ----

    fn advance_guide(&mut self) {
        self.guide = self.guide.next();
        self.guide_t = 0.0;
        if self.guide == Guide::Done {
            self.events.push(Event::GuideDone);
        }
    }

    pub fn guide_text(&self) -> Option<&'static str> {
        if !self.tutorial || self.leg != 0 || self.phase != Phase::Play || self.dialogue.is_some() {
            return None;
        }
        Some(match self.guide {
            Guide::Look => "Look around with the mouse or right stick",
            Guide::Walk => "Walk with WASD or the left stick. Hold Shift or RT to run (running burns warmth)",
            Guide::Post => "Follow the red-ribbon posts. Read Anselm's rule post with E or A",
            Guide::Lantern => "Light your lantern with L or X. It burns oil, and light keeps the Hush off",
            Guide::Kindling => "Pick up kindling from the snow (walk over it)",
            Guide::Fire => "Build a fire with G or LB. Fires warm you and hold the Hush back",
            Guide::Satchel => "Open your satchel with Tab or Y. Read your letters",
            Guide::Door => "Deliver letters at doors and mailboxes with E or A",
            Guide::Hush => "If something pale follows you: look at it, keep light between you, raise the lantern with F or RB",
            Guide::Done => return None,
        })
    }

    pub fn skip_guide(&mut self) {
        self.tutorial = false;
        self.guide = Guide::Done;
    }

    pub fn note_satchel_open(&mut self) {
        self.satchel_seen = true;
        if self.guide == Guide::Satchel {
            self.advance_guide();
        }
    }

    pub fn step(&mut self, input: &SimInput, dt: f32) {
        self.time += dt;
        self.phase_t += dt;
        self.flash = (self.flash - dt * 1.4).max(0.0);
        self.cold_flash = (self.cold_flash - dt * 0.5).max(0.0);
        if let Some((_, _, left)) = self.subtitle.as_mut() {
            *left -= dt;
            if *left <= 0.0 {
                self.subtitle = None;
            }
        }
        match self.phase {
            Phase::Intro => {
                self.look(input);
                if self.phase_t >= INTRO_LEN {
                    self.phase = Phase::Play;
                    self.phase_t = 0.0;
                }
                self.world_step(dt * 0.0);
                self.update_dialogue(dt, input);
            }
            Phase::Play => {
                self.played += dt;
                self.hour += dt / SECS_PER_HOUR;
                self.look(input);
                self.update_dialogue(dt, input);
                if let Some(r) = self.rest {
                    self.rest = Some(r + dt);
                    if r + dt >= REST_LEN {
                        self.rest = None;
                        self.next_leg();
                    }
                    return;
                }
                if self.dialogue.is_some() {
                    self.player.moving = false;
                    self.world_step(dt * 0.35);
                    return;
                }
                self.control(input, dt);
                self.world_step(dt);
                self.interact(input);
            }
            Phase::Resting => {}
            Phase::Ending => {
                if self.phase_t >= ENDING_LEN {
                    self.phase = Phase::Finished;
                }
            }
            Phase::Finished => {}
        }
        if self.rest.is_some() && self.phase != Phase::Play {
            self.rest = None;
        }
    }

    fn look(&mut self, input: &SimInput) {
        self.cam_yaw -= input.look.x;
        self.cam_pitch = (self.cam_pitch - input.look.y).clamp(-0.12, 1.05);
        self.guide_look += input.look.length();
        if self.guide == Guide::Look && self.tutorial && self.guide_look > 1.1 && self.phase == Phase::Play {
            self.advance_guide();
        }
    }

    fn control(&mut self, input: &SimInput, dt: f32) {
        let hunker = input.hunker;
        let mv = if input.mv.length() > 1.0 { input.mv.normalize() } else { input.mv };
        let f = self.forward();
        let right = Vec2::new(-f.y, f.x);
        let want = f * mv.y + right * mv.x;
        let running = input.run && want.length() > 0.2 && !hunker && self.warmth > 0.02;
        let (px, pz) = (self.player.pos.x, self.player.pos.z);
        let depth = self.world.snow_depth(px, pz);
        let speed = if hunker { 0.0 } else { (if running { RUN } else { WALK }) * (1.0 - 0.34 * depth) * (1.0 - 0.18 * self.storm) };
        self.player.running = running;
        self.player.speed = speed;
        let moving = want.length() > 0.1 && !hunker;
        if moving {
            let dir = want.normalize();
            let target_yaw = dir.x.atan2(dir.y);
            let mut dy = target_yaw - self.player.yaw;
            while dy > std::f32::consts::PI {
                dy -= std::f32::consts::TAU;
            }
            while dy < -std::f32::consts::PI {
                dy += std::f32::consts::TAU;
            }
            self.player.yaw += dy * (1.0 - (-14.0 * dt).exp());
            let old = Vec2::new(px, pz);
            let amount = want.length().min(1.0) * speed * dt;
            let mut np = old + dir * amount;
            np = self.world.resolve(np, PLAYER_R);
            // Too steep: slide along instead.
            let dh = self.world.ground(np.x, np.y) - self.world.ground(old.x, old.y);
            let run = old.distance(np).max(1e-3);
            if dh / run > 1.15 {
                np = self.world.resolve(old + dir * amount * 0.25, PLAYER_R);
            }
            let moved = old.distance(np);
            self.player.pos = Vec3::new(np.x, self.world.ground(np.x, np.y), np.y);
            self.player.stride += moved * if running { 1.25 } else { 1.7 };
            self.guide_walked += moved;
            if self.player.stride > std::f32::consts::PI {
                self.player.stride -= std::f32::consts::PI;
                self.events.push(Event::Footstep);
            }
        } else {
            self.player.pos.y = self.world.ground(px, pz);
        }
        self.player.moving = moving;
        if self.guide == Guide::Walk && self.guide_walked > 10.0 {
            self.advance_guide();
        }

        // Lantern, flare, fire, flask.
        if input.lantern {
            if self.lantern_on {
                self.lantern_on = false;
                self.events.push(Event::LanternOff);
            } else if self.oil > 0.0 {
                self.lantern_on = true;
                self.events.push(Event::LanternOn);
                if self.guide == Guide::Lantern {
                    self.advance_guide();
                }
            }
        }
        if input.flare && self.flare_cd <= 0.0 && self.oil >= 0.05 {
            self.oil -= 0.05;
            self.flare_t = 1.4;
            self.flare_cd = 5.0;
            self.lantern_on = true;
            self.events.push(Event::Flare);
            let p = self.player.pos;
            for w in self.walkers.iter_mut() {
                if w.friend() {
                    continue;
                }
                let d = w.pos.distance(p);
                if d < FLARE_R {
                    w.stun = 9.0;
                    w.mode = WalkerMode::Stunned;
                    let away = Vec2::new(w.pos.x - p.x, w.pos.z - p.z).normalize_or_zero();
                    let np = self.world.resolve(Vec2::new(w.pos.x, w.pos.z) + away * 6.0, 0.5);
                    w.pos = Vec3::new(np.x, self.world.ground(np.x, np.y), np.y);
                }
            }
            if self.guide == Guide::Hush {
                self.advance_guide();
            }
        }
        if input.fire && self.kindling > 0 && self.storm < 0.55 && !self.fires.iter().any(|f| f.pos.distance(self.player.pos) < 4.0) && !self.world.stations.iter().any(|s| s.hearth.distance(self.player.pos) < 5.0) {
            self.kindling -= 1;
            let fwd = Vec2::new(self.player.yaw.sin(), self.player.yaw.cos()) * 1.4;
            let p = self.world.at(self.player.pos.x + fwd.x, self.player.pos.z + fwd.y);
            self.fires.push(Fire { pos: p, left: FIRE_LIFE });
            self.events.push(Event::Fire);
            if self.guide == Guide::Fire {
                self.advance_guide();
            }
        }
        if input.flask {
            self.use_flask();
        }
        if hunker {
            // The Wood tires: a storm you crouch through is shorter.
            if self.storm > 0.1 {
                self.storm_left -= dt * 1.0;
            }
        }
        self.hunkering = hunker;
    }

    pub fn hunkering_state(&self) -> bool {
        self.hunkering
    }

    fn world_step(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        // Clock-driven day and night.
        self.night = night_of(self.hour);
        let nowdark = self.night > 0.5;
        if nowdark && !self.was_night {
            self.events.push(Event::Dusk);
        }
        self.was_night = nowdark;

        // Storms.
        let storms = self.world.def.storms;
        for (i, s) in storms.iter().enumerate() {
            if !self.storms_done[i] && self.hour >= s.at && self.hour < s.at + 4.0 && self.storm_left <= 0.0 {
                self.storms_done[i] = true;
                self.storm_left = s.secs;
                self.storm_peak = s.power;
                self.events.push(Event::StormStart);
            }
        }
        let target = if self.storm_left > 0.0 { self.storm_peak } else { 0.0 };
        let was = self.storm;
        self.storm += (target - self.storm) * (1.0 - (-0.7 * dt).exp());
        if self.storm_left > 0.0 {
            self.storm_left -= dt;
            if self.storm_left <= 0.0 && was > 0.2 {
                self.events.push(Event::StormEnd);
            }
        }
        if self.storm < 0.01 {
            self.storm = 0.0;
        }

        // Fires burn down.
        for f in self.fires.iter_mut() {
            f.left -= dt;
        }
        self.fires.retain(|f| f.left > 0.0);
        self.flare_t = (self.flare_t - dt).max(0.0);
        self.flare_cd = (self.flare_cd - dt).max(0.0);

        // Lantern oil.
        if self.lantern_on {
            self.oil -= dt * 0.0021 * (1.0 + self.storm);
            if self.oil <= 0.0 {
                self.oil = 0.0;
                self.lantern_on = false;
                self.events.push(Event::LanternOff);
            }
        }

        // Warmth.
        let p = self.player.pos;
        let src = self.warm_source(p);
        let tutorial_leg = self.leg == 0;
        let mut drain = 0.0024 * (1.0 + 0.8 * self.night) * (1.0 + 1.7 * self.storm);
        if self.player.running {
            drain *= 1.3;
        }
        if self.hunkering {
            drain *= 0.6;
        }
        if self.lantern_on && self.oil > 0.0 {
            drain *= 0.92;
        }
        if tutorial_leg {
            drain *= 0.55;
        }
        if self.gentle {
            drain *= 0.7;
        }
        let net = src - drain;
        self.warmth = (self.warmth + net * dt).clamp(0.0, 1.0);
        if src > 0.0 {
            // Remember where it was warm: the Wood sets you down there.
            if let Some((i, _)) = self.world.nearest_station(p) {
                self.last_hearth = self.world.stations[i].hearth;
            }
        }
        if tutorial_leg && self.warmth < 0.1 {
            self.warmth = 0.1;
        }
        if self.warmth <= 0.0 {
            self.collapse();
        }
        if self.guide == Guide::Hush {
            self.guide_t += dt;
        }

        self.player_places(dt);
        self.walkers_step(dt);
        self.ice_step(dt);
        self.autosave_check();
    }

    fn autosave_check(&mut self) {}

    fn player_places(&mut self, _dt: f32) {
        let p = self.player.pos;
        let t = self.world.trail_t(Vec2::new(p.x, p.z));
        if self.world.trail_dist(p.x, p.z) < 6.0 && t > self.max_t {
            self.max_t = t;
        }
        // Resource pickups come to the hand.
        for i in 0..self.world.pickups.len() {
            if self.picked[i] {
                continue;
            }
            let pk = self.world.pickups[i];
            if pk.pos.distance(p) > 1.5 {
                continue;
            }
            match pk.kind {
                PickKind::Kindling => {
                    if self.kindling < 5 {
                        self.kindling += 1 + (i % 2) as u32;
                        self.kindling = self.kindling.min(5);
                        self.picked[i] = true;
                        self.events.push(Event::Pickup);
                        if self.guide == Guide::Kindling {
                            self.advance_guide();
                        }
                    }
                }
                PickKind::Oil => {
                    if self.oil < 0.98 {
                        self.oil = (self.oil + 0.4).min(1.0);
                        self.picked[i] = true;
                        self.events.push(Event::Pickup);
                    }
                }
                PickKind::Flask => {
                    if self.flasks < 3 {
                        self.flasks += 1;
                        self.picked[i] = true;
                        self.events.push(Event::Pickup);
                    }
                }
                PickKind::CarrierLetter(n) => {
                    let e = LETTERS.len() + n;
                    self.entries[e].hold = Hold::Held;
                    self.picked[i] = true;
                    self.flags.set(if n == 0 { "has_c1" } else { "has_c2" }, 1);
                    self.events.push(Event::Pickup);
                    if n == 0 {
                        self.queue_scene("cairn_nine", 0.6);
                    }
                }
                PickKind::Note(_) => {}
            }
        }
        // Dropped letters.
        let mut got = Vec::new();
        for (k, d) in self.drops.iter().enumerate() {
            if d.pos.distance(p) < 1.6 {
                got.push(k);
            }
        }
        for k in got.into_iter().rev() {
            let d = self.drops.remove(k);
            self.entries[d.entry].hold = Hold::Held;
            self.events.push(Event::Pickup);
        }
    }

    fn collapse(&mut self) {
        self.collapses += 1;
        self.events.push(Event::Collapse);
        self.cold_flash = 1.0;
        // The Wood keeps a letter, and sets you down at the last hearth.
        self.lose_letter();
        let h = self.last_hearth;
        let tail = Vec2::new(h.x, h.z) + Vec2::new(2.4, 1.0);
        let np = self.world.resolve(tail, PLAYER_R);
        self.player.pos = Vec3::new(np.x, self.world.ground(np.x, np.y), np.y);
        self.warmth = 0.5;
        self.fires.push(Fire { pos: self.player.pos + Vec3::new(1.5, 0.0, 0.0), left: 60.0 });
        for w in self.walkers.iter_mut() {
            w.mode = WalkerMode::Waiting;
            w.pos = w.home;
        }
        if self.collapses >= 3 && self.leg > 0 {
            self.flags.set("frozen", 1);
            self.dialogue = None;
            self.finish_game();
        } else if self.collapses == 1 {
            self.queue_scene("collapse_first", 1.5);
        }
    }

    /// The Wood takes a letter from the satchel (not Bag Zero) and leaves it in the snow.
    fn lose_letter(&mut self) {
        let held: Vec<usize> = self.held().into_iter().filter(|&i| i != BAG).collect();
        if held.is_empty() || self.leg == 0 {
            return;
        }
        let pick = held[(self.rng.next_u32() as usize) % held.len()];
        self.entries[pick].hold = Hold::Dropped;
        let p = self.player.pos;
        let ang = self.rng.f() * 6.28;
        let at = self.world.resolve(Vec2::new(p.x + ang.cos() * 4.0, p.z + ang.sin() * 4.0), 0.5);
        self.drops.push(Drop { pos: Vec3::new(at.x, self.world.ground(at.x, at.y), at.y), entry: pick });
    }

    fn walkers_step(&mut self, dt: f32) {
        let p = self.player.pos;
        let eye = self.cam_eye();
        let cam_fwd = (self.cam_target() - eye).normalize_or_zero();
        let pressure = self.pressure();
        let tutorial = self.leg == 0;
        let friend_pos: Option<Vec3> = self.walkers.iter().find(|w| w.friend()).map(|w| w.pos);
        let mut taken = false;
        let mut seen_event = false;
        let mut first_seen: Option<u8> = None;
        for i in 0..self.walkers.len() {
            let mut w_pos = self.walkers[i].pos;
            let number = self.walkers[i].number;
            let to_p = Vec2::new(p.x - w_pos.x, p.z - w_pos.z);
            let d = to_p.length();
            // Seen: inside the camera's cone and not too far.
            let to_w = (w_pos + Vec3::new(0.0, 1.4, 0.0) - eye).normalize_or_zero();
            let seen = to_w.dot(cam_fwd) > 0.62 && d < 75.0;
            if seen && self.walkers[i].visible < 1.0 {
                if !self.walkers[i].friend() || d < 40.0 {
                    seen_event = true;
                }
            }
            if seen && d < 38.0 && first_seen.is_none() {
                first_seen = Some(number);
            }
            let wk = &mut self.walkers[i];
            wk.visible = if seen { (wk.visible + dt * 1.5).min(1.0) } else { (wk.visible - dt * 0.5).max(0.0) };
            wk.cool = (wk.cool - dt).max(0.0);
            if wk.stun > 0.0 {
                wk.stun -= dt;
                wk.mode = WalkerMode::Stunned;
                if wk.stun <= 0.0 {
                    wk.mode = WalkerMode::Waiting;
                }
                continue;
            }
            if wk.friend() {
                // Anselm keeps to the edge of the light: eleven paces, never closer.
                let behind = Vec2::new(p.x - self.player.yaw.sin() * 0.0, p.z).normalize_or_zero();
                let _ = behind;
                let want_d = 11.5;
                let dir = if d > 0.1 { -to_p / d } else { Vec2::new(0.0, 1.0) };
                let goal = Vec2::new(p.x, p.z) + dir * want_d;
                let cur = Vec2::new(wk.pos.x, wk.pos.z);
                let step = (goal - cur).clamp_length_max(if seen { 0.0 } else { 3.4 } * dt);
                let np = cur + step;
                w_pos = Vec3::new(np.x, self.world.ground(np.x, np.y), np.y);
                wk.pos = w_pos;
                wk.mode = if seen { WalkerMode::Seen } else { WalkerMode::Waiting };
                wk.yaw = (-to_p.x).atan2(-to_p.y) + std::f32::consts::PI;
                if step.length() > 0.0 {
                    wk.stride += step.length() * 1.0;
                }
                continue;
            }
            let lit = {
                let lantern = self.lantern_on && self.oil > 0.0 && w_pos.distance(p) < LANTERN_R;
                let flare = self.flare_t > 0.0 && w_pos.distance(p) < FLARE_R;
                let fire = self.fires.iter().any(|f| f.pos.distance(w_pos) < FIRE_R + 3.0);
                let station = self.world.stations.iter().any(|s| s.hearth.distance(w_pos) < s.radius + 6.0);
                let friend_near = friend_pos.map_or(false, |fp| fp.distance(w_pos) < 14.0);
                lantern || flare || fire || station || friend_near
            };
            let reach = 62.0 * (0.5 + 0.5 * pressure);
            let wk = &mut self.walkers[i];
            let speed_full = if tutorial { 0.9 } else { 0.55 + 3.9 * pressure };
            let mut mv = Vec2::ZERO;
            if seen && d > 2.0 {
                wk.mode = WalkerMode::Seen;
            } else if lit {
                wk.mode = WalkerMode::Fleeing;
                mv = -to_p.normalize_or_zero() * 2.2;
            } else if d < reach {
                wk.mode = WalkerMode::Stalking;
                mv = to_p.normalize_or_zero() * speed_full;
            } else {
                wk.mode = WalkerMode::Waiting;
                // Drift back toward where it stood.
                let h = Vec2::new(wk.home.x - wk.pos.x, wk.home.z - wk.pos.z);
                mv = h.clamp_length_max(0.8);
            }
            if mv.length() > 0.01 {
                let cur = Vec2::new(wk.pos.x, wk.pos.z);
                let np = self.world.resolve(cur + mv * dt, 0.5);
                wk.pos = Vec3::new(np.x, self.world.ground(np.x, np.y), np.y);
                wk.stride += mv.length() * dt * 0.8;
                wk.yaw = to_p.x.atan2(to_p.y);
            } else if d > 0.1 {
                wk.yaw = to_p.x.atan2(to_p.y);
            }
            // A touch.
            let d2 = Vec2::new(p.x - wk.pos.x, p.z - wk.pos.z).length();
            if d2 < 1.6 && wk.cool <= 0.0 && wk.mode == WalkerMode::Stalking {
                taken = true;
                wk.cool = 25.0;
                wk.pos = wk.home;
                wk.mode = WalkerMode::Waiting;
            }
        }
        if seen_event {
            self.events.push(Event::WalkerSeen);
        }
        if self.guide == Guide::Hush && self.guide_t > 14.0 && first_seen.is_some() {
            self.advance_guide();
        }
        // Scenes for first sightings.
        if let Some(n) = first_seen {
            if self.dialogue.is_none() && self.queued.is_none() {
                if self.leg == 0 && !self.scene_seen("walker_first") {
                    self.queue_scene("walker_first", 0.5);
                } else if n == 9 && self.leg == 1 && !self.scene_seen("cap_nine") {
                    self.queue_scene("cap_nine", 0.5);
                } else if n == 0 && !self.scene_seen("shadow_first") && self.leg >= 2 {
                    self.queue_scene("shadow_first", 0.5);
                }
            }
        }
        if taken {
            self.taken_count += 1;
            self.events.push(Event::Taken);
            self.flash = 1.0;
            self.cold_flash = 0.8;
            self.warmth = (self.warmth - if tutorial { 0.08 } else { 0.22 }).max(0.02);
            if !tutorial {
                self.lose_letter();
            }
        }
    }

    fn ice_step(&mut self, dt: f32) {
        let p = self.player.pos;
        if !self.world.in_river(p.x, p.z) {
            self.last_dry = p;
        }
        for i in 0..self.crack.len() {
            let z = self.world.ice[i];
            if z.c.distance(Vec2::new(p.x, p.z)) < z.r {
                let rate = if self.player.running { 1.1 } else if self.player.moving { 0.14 } else { 0.05 };
                let before = self.crack[i];
                self.crack[i] += rate * dt;
                if before < 0.5 && self.crack[i] >= 0.5 {
                    self.events.push(Event::IceCrack);
                }
                if self.crack[i] >= 1.0 {
                    self.crack[i] = 0.0;
                    self.events.push(Event::Plunge);
                    self.warmth = (self.warmth - 0.4).max(0.0);
                    self.cold_flash = 1.0;
                    let d = self.last_dry;
                    self.player.pos = Vec3::new(d.x, self.world.ground(d.x, d.z), d.z);
                }
            } else {
                self.crack[i] = (self.crack[i] - dt * 0.2).max(0.0);
            }
        }
    }

    pub fn crack_of(&self, i: usize) -> f32 {
        self.crack.get(i).copied().unwrap_or(0.0)
    }

    // ---- interaction ----

    fn interact(&mut self, input: &SimInput) {
        let p = self.player.pos;
        let mut best: Option<(f32, Target)> = None;
        let mut consider = |d: f32, max: f32, t: Target, best: &mut Option<(f32, Target)>| {
            if d < max && best.map_or(true, |(bd, _)| d < bd) {
                *best = Some((d, t));
            }
        };
        for (i, d) in self.world.doors.iter().enumerate() {
            consider(d.stand.distance(p), 2.6, Target::Door(i), &mut best);
        }
        let village_idx = self.world.stations.iter().position(|s| s.village);
        if let Some(v) = village_idx {
            let s = &self.world.stations[v];
            if self.leg < LEG_COUNT - 1 {
                consider(s.hearth.distance(p), 3.6, Target::Hearth(v), &mut best);
            }
        }
        for (i, r) in self.world.rules.iter().enumerate() {
            consider(r.pos.distance(p), 2.9, Target::Rule(i), &mut best);
        }
        for (i, c) in self.world.cairns.iter().enumerate() {
            consider(c.pos.distance(p), 2.9, Target::Cairn(i), &mut best);
        }
        for (i, k) in self.world.pickups.iter().enumerate() {
            if !self.picked[i] {
                if let PickKind::Note(_) = k.kind {
                    consider(k.pos.distance(p), 2.2, Target::Note(i), &mut best);
                }
            }
        }
        self.target = best.map(|(_, t)| t);
        if !input.interact {
            return;
        }
        match self.target {
            Some(Target::Door(i)) => self.knock(i),
            Some(Target::Hearth(_)) => {
                let when = format!("hearth_{}", self.leg);
                if !self.start_scene(&when) {
                    self.rest = Some(0.0);
                    self.events.push(Event::Rest);
                }
            }
            Some(Target::Rule(i)) => {
                let no = self.world.rules[i].no;
                self.rules_read[i] = true;
                let (a, b) = RULES[no.min(RULES.len() - 1)];
                self.subtitle = Some((a.to_string(), b.to_string(), 5.0));
                self.events.push(Event::Rule);
                if self.guide == Guide::Post && no == 0 {
                    self.advance_guide();
                }
            }
            Some(Target::Cairn(i)) => {
                let no = self.world.cairns[i].no;
                let line = match no {
                    9 => "No. 9. Red thread on the top stone. Walked well.".to_string(),
                    _ => format!("No. {no}. A carrier's cairn. Walked well."),
                };
                self.subtitle = Some(("CAIRN".into(), line, 5.0));
                self.events.push(Event::Rule);
            }
            Some(Target::Note(i)) => {
                if let PickKind::Note(n) = self.world.pickups[i].kind {
                    self.picked[i] = true;
                    self.notes[n.min(NOTE_COUNT - 1)] = true;
                    let nd = &crate::story::NOTES[n.min(NOTE_COUNT - 1)];
                    self.subtitle = Some((nd.title.to_uppercase(), nd.text.to_string(), 8.0));
                    self.events.push(Event::NoteRead);
                }
            }
            _ => {}
        }
    }

    fn knock(&mut self, i: usize) {
        let d = self.world.doors[i].clone();
        self.events.push(Event::Knock);
        if d.letter == usize::MAX {
            // The Dead Letter Office counter.
            if self.office_stage == 0 {
                self.start_scene("counter");
            } else if self.office_stage >= 1 {
                // Anything still carried gets put on the counter first, then the clerk asks.
                if self.flags.get("has_c1") > 0 && self.flags.get("c1_done") == 0 {
                    self.start_scene("office_tobiah");
                } else if self.flags.get("has_c2") > 0 && self.flags.get("c2_done") == 0 {
                    self.start_scene("office_anselm");
                } else {
                    self.office_stage = 2;
                    if self.forwardable() {
                        self.flags.set("ok_forward", 1);
                    }
                    self.start_scene("final");
                }
            }
            return;
        }
        match self.entries[d.letter].hold {
            Hold::Held => {
                self.pending_delivery = Some(d.letter);
                if !self.start_scene(&format!("deliver_{}", d.letter)) {
                    self.pending_delivery = None;
                }
            }
            Hold::Burned => {
                self.subtitle = Some(("NOBODY ANSWERS".into(), "The letter for this door is ash.".into(), 4.0));
            }
            Hold::Dropped => {
                self.subtitle = Some(("NOBODY ANSWERS".into(), "Your letter for this door is lying in the snow somewhere.".into(), 4.0));
            }
            Hold::Delivered => {
                self.subtitle = Some((d.name.to_uppercase(), "A lamp burns in the window. Nobody comes.".into(), 3.0));
            }
            Hold::Absent => {}
        }
    }

    // ---- legs ----

    fn next_leg(&mut self) {
        let next = self.leg + 1;
        if next >= LEG_COUNT {
            return;
        }
        self.load_leg(next, true);
        self.warmth = 0.9;
        self.oil = self.oil.max(0.75);
        if self.kindling < 2 {
            self.kindling = 2;
        }
        self.events.push(Event::Travel(next));
        self.events.push(Event::Autosave);
        self.queue_scene(&format!("leg_{next}"), 1.5);
    }

    // ---- saves ----

    pub fn to_save(&self) -> Save {
        Save {
            leg: self.leg,
            hour: self.hour,
            warmth: self.warmth,
            oil: self.oil,
            kindling: self.kindling,
            flasks: self.flasks,
            lantern_on: self.lantern_on,
            entries: self.entries.to_vec(),
            notes: self.notes.to_vec(),
            picked: self.picked.clone(),
            rules_read: self.rules_read.clone(),
            flags: self.flags.clone(),
            scenes_seen: self.scenes_seen.clone(),
            collapses: self.collapses,
            delivered: self.delivered,
            burned: self.burned,
            pos: self.player.pos.to_array(),
            max_t: self.max_t,
            played: self.played,
            guide: self.guide,
            tutorial: self.tutorial,
            last_hearth: self.last_hearth.to_array(),
            office_stage: self.office_stage,
        }
    }

    pub fn apply_save(&mut self, s: &Save) {
        self.load_leg(s.leg, false);
        self.hour = s.hour;
        self.warmth = s.warmth;
        self.oil = s.oil;
        self.kindling = s.kindling;
        self.flasks = s.flasks;
        self.lantern_on = s.lantern_on;
        for (i, e) in s.entries.iter().enumerate().take(ENTRIES) {
            self.entries[i] = *e;
        }
        for (i, n) in s.notes.iter().enumerate().take(NOTE_COUNT) {
            self.notes[i] = *n;
        }
        if s.picked.len() == self.picked.len() {
            self.picked = s.picked.clone();
        }
        if s.rules_read.len() == self.rules_read.len() {
            self.rules_read = s.rules_read.clone();
        }
        self.flags = s.flags.clone();
        self.scenes_seen = s.scenes_seen.clone();
        self.collapses = s.collapses;
        self.delivered = s.delivered;
        self.burned = s.burned;
        self.player.pos = Vec3::from(s.pos);
        self.max_t = s.max_t;
        self.played = s.played;
        self.guide = s.guide;
        self.tutorial = s.tutorial;
        self.last_hearth = Vec3::from(s.last_hearth);
        self.office_stage = s.office_stage;
        self.phase = Phase::Play;
        self.phase_t = 0.0;
        self.dialogue = None;
        self.queued = None;
        self.rest = None;
        self.ending = None;
        self.drops.clear();
        // Letters lying in the snow come back where they would have been.
        let p = self.player.pos;
        for i in 0..ENTRIES {
            if self.entries[i].hold == Hold::Dropped {
                let at = self.world.resolve(Vec2::new(p.x + 3.0 + i as f32 * 0.4, p.z + 2.0), 0.5);
                self.drops.push(Drop { pos: Vec3::new(at.x, self.world.ground(at.x, at.y), at.y), entry: i });
            }
        }
        self.player.pos.y = self.world.ground(p.x, p.z);
    }

    pub fn label(&self) -> String {
        format!("{} · {} · {} delivered", self.world.def.subtitle, self.world.def.name, self.delivered)
    }

    pub fn total_letters_left(&self) -> usize {
        (0..LETTERS.len()).filter(|&i| self.entries[i].hold == Hold::Held).count()
    }

    pub fn has_bldg(&self, k: Bldg) -> bool {
        self.world.doors.iter().any(|d| d.kind == k)
    }
}
