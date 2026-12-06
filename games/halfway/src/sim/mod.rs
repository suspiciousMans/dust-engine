//! The inn with no window attached: time, heat, food, guests, the house rules
//! and the story hooks. Everything the tests drive lives here.

mod act;
#[cfg(test)]
mod bot;
mod events;
mod guests;
mod heat;
mod save;

use std::collections::HashMap;

use dust_engine::dialogue::{DialogueEvent, Flags, Runner, Story, VoterInput};
use dust_engine::glam::{Vec2, Vec3};

use crate::content::*;
use crate::era::Era;
use crate::furnish::{self, Furnished, Spot};
use crate::world::*;

pub use act::Target;
pub use guests::{GState, Guest, Place, Posture};
pub use heat::RoomState;
pub use save::SaveData;

pub const LOG_BURN: f32 = 150.0;
pub const FUEL_CAP: f32 = LOG_BURN * 4.0;
pub const REACH: f32 = 2.5;
pub const WALK: f32 = 2.6;
pub const RUN: f32 = 4.4;
pub const LAMP_HOURS: f32 = 16.0;

/// Rooms with a stove, hearth or range.
pub const STOVES: [RoomId; 9] = [RoomId::Foyer, RoomId::Common, RoomId::Kitchen, RoomId::Parlor, RoomId::R1, RoomId::R2, RoomId::R3, RoomId::R4, RoomId::Keeper];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    /// The first shot of the game: a card, then the walk to the door.
    Intro,
    Play,
    /// A day is over: the report card.
    DayEnd,
    Ending,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct SimInput {
    /// x = strafe right, y = forward.
    pub mv: Vec2,
    /// Radians of yaw/pitch to add.
    pub look: Vec2,
    pub run: bool,
    pub interact: bool,
    pub hold: bool,
    pub put_back: bool,
    pub confirm: bool,
    pub nav: i32,
    pub skip_guide: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Footstep,
    DoorOpen,
    DoorShut,
    Knock,
    Chime,
    LogIn,
    Pickup,
    Serve,
    Blip,
    Bell,
    Simmer,
    Ready,
    Thud,
    Page,
    GuestSpeaks(GuestId),
    Gust,
    Fuse,
    ClockStop,
    ClockWind,
    Dawn,
    Whisper,
}

#[derive(Clone, Copy, Debug)]
pub struct Held {
    pub item: Item,
    pub n: u8,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub bob: f32,
    pub stride: f32,
    pub hand: Option<Held>,
    pub moving: f32,
    pub cold: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StState {
    Idle,
    Cooking(f32),
    Ready(u8),
}

#[derive(Clone, Copy, Debug)]
pub struct Stock {
    pub wood: i32,
    pub rounds: i32,
    pub food: i32,
    pub linen: i32,
    pub oil: i32,
}

#[derive(Clone, Debug)]
pub struct Dlg {
    pub runner: Runner,
    pub scene: usize,
    pub who: Option<GuestId>,
}

#[derive(Clone, Debug, Default)]
pub struct DoorState {
    /// Visual openness 0..1.
    pub open: f32,
    /// The player left it open (or shut).
    pub want: bool,
    /// Held open for a guest passing through.
    pub auto: f32,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
    pub t: f32,
}

#[derive(Clone, Debug)]
pub struct Bark {
    pub who: GuestId,
    pub text: String,
    pub t: f32,
}

/// What the day report says about one guest.
#[derive(Clone, Debug)]
pub struct Report {
    pub who: GuestId,
    pub mood: f32,
    pub saved: Option<bool>,
    pub gone: bool,
}

pub struct Sim {
    pub story: Story,
    pub furn: Furnished,
    pub col: Collision,
    pub graph: Graph,
    pub spot_ix: HashMap<usize, usize>,

    pub phase: Phase,
    pub day: u32,
    pub clock: f32,
    pub time: f32,
    pub player: Player,
    pub rooms: Vec<RoomState>,
    pub doors: Vec<DoorState>,
    pub stock: Stock,
    pub pot: StState,
    pub oven: StState,
    pub kettle: StState,
    pub guests: Vec<Guest>,
    pub flags: Flags,
    pub seen: Vec<String>,
    pub dialogue: Option<Dlg>,
    pub drawer: Vec<Item>,
    pub lamp: f32,
    pub lamp_dark: f32,
    pub storm: f32,
    pub tripped: bool,
    pub clock_frozen: bool,
    pub sleeping: bool,
    pub wake_at: f32,
    pub events: Vec<Event>,
    pub toast: Option<Toast>,
    pub barks: Vec<Bark>,
    pub target: Option<Target>,
    pub hold_t: f32,
    pub register: Option<GuestId>,
    pub reports: Vec<Report>,
    pub guide_on: bool,
    pub guide_step: usize,
    pub phase_t: f32,
    pub ending: Option<usize>,
    pub music: bool,
    pub first_day_logs: u32,
    pub fired: Vec<String>,
    pub notebook_open: bool,
    pub wound_t: f32,
    pub patrol_t: f32,
    pub outcome_note: String,
    /// Real seconds since this day began (for pacing hints).
    pub day_t: f32,
    pub stats: Stats,
    pub pending_sleep: bool,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Stats {
    pub logs_burned: u32,
    pub meals: u32,
    pub steps: f32,
    pub chats: u32,
    pub beds_made: u32,
}

pub fn story_from_ron(src: &str) -> Story {
    match Story::from_ron(src) {
        Ok(s) => s,
        Err(e) => {
            log::error!("story.ron: {e}");
            Story::default()
        }
    }
}

impl Sim {
    pub fn new(story: Story) -> Self {
        let furn = furnish::furnish();
        let mut col = Collision::new();
        col.furniture = furn.blocks.clone();
        let mut spot_ix = HashMap::new();
        for (i, s) in furn.spots.iter().enumerate() {
            if let furnish::SpotKind::Door(d) = s.kind {
                spot_ix.insert(d, i);
            }
        }
        let mut sim = Self {
            story,
            furn,
            col,
            graph: Graph::new(),
            spot_ix,
            phase: Phase::Intro,
            day: 1,
            clock: DAY_START,
            time: 0.0,
            player: Player { pos: Vec3::new(0.0, 0.0, 9.0), yaw: std::f32::consts::PI, pitch: 0.0, bob: 0.0, stride: 0.0, hand: None, moving: 0.0, cold: 0.0 },
            rooms: Vec::new(),
            doors: vec![DoorState::default(); OPENINGS.len()],
            stock: Stock { wood: 18, rounds: 6, food: 10, linen: 4, oil: 6 },
            pot: StState::Idle,
            oven: StState::Idle,
            kettle: StState::Idle,
            guests: GuestId::ALL.iter().map(|g| Guest::new(*g)).collect(),
            flags: Flags::default(),
            seen: Vec::new(),
            dialogue: None,
            drawer: Vec::new(),
            lamp: 0.0,
            lamp_dark: 0.0,
            storm: DAYS[0].storm,
            tripped: false,
            clock_frozen: false,
            sleeping: false,
            wake_at: 0.0,
            events: Vec::new(),
            toast: None,
            barks: Vec::new(),
            target: None,
            hold_t: 0.0,
            register: None,
            reports: Vec::new(),
            guide_on: true,
            guide_step: 0,
            phase_t: 0.0,
            ending: None,
            music: false,
            first_day_logs: 0,
            fired: Vec::new(),
            notebook_open: false,
            wound_t: 0.0,
            patrol_t: 0.0,
            outcome_note: String::new(),
            day_t: 0.0,
            stats: Stats::default(),
            pending_sleep: false,
        };
        sim.rooms = RoomId::ALL.iter().map(|r| RoomState::new(*r)).collect();
        sim.begin_day(1);
        sim
    }

    // ------------------------------------------------------------ helpers

    pub fn room(&self, r: RoomId) -> &RoomState {
        &self.rooms[r.idx()]
    }
    pub fn room_mut(&mut self, r: RoomId) -> &mut RoomState {
        &mut self.rooms[r.idx()]
    }
    pub fn guest(&self, g: GuestId) -> &Guest {
        &self.guests[g.idx()]
    }
    pub fn guest_mut(&mut self, g: GuestId) -> &mut Guest {
        &mut self.guests[g.idx()]
    }
    pub fn eye(&self) -> Vec3 {
        let bob = (self.player.stride).sin() * 0.035 * self.player.moving;
        self.player.pos + Vec3::new(0.0, EYE + bob, 0.0)
    }
    pub fn player_room(&self) -> RoomId {
        room_at(self.player.pos)
    }
    pub fn say(&mut self, text: impl Into<String>) {
        self.toast = Some(Toast { text: text.into(), t: 3.6 });
    }
    pub fn emit(&mut self, e: Event) {
        self.events.push(e);
    }
    pub fn day_def(&self) -> &'static DayDef {
        &DAYS[(self.day as usize - 1).min(7)]
    }
    pub fn hand_item(&self) -> Option<Item> {
        self.player.hand.map(|h| h.item)
    }
    pub fn flag(&self, k: &str) -> bool {
        self.flags.get(k) > 0
    }
    pub fn set_flag(&mut self, k: &str) {
        if self.flags.get(k) == 0 {
            self.flags.set(k, 1);
        }
    }
    pub fn ask_flag(g: GuestId, i: usize) -> String {
        format!("ask:{}:{}", g.key(), i)
    }
    pub fn ask_done(&self, g: GuestId, i: usize) -> bool {
        self.flag(&Self::ask_flag(g, i))
    }
    pub fn complete_ask(&mut self, g: GuestId, i: usize) {
        let k = Self::ask_flag(g, i);
        if !self.flag(&k) {
            self.flags.set(&k, 1);
            let who = self.guest_mut(g);
            who.spirit = (who.spirit + 0.2).min(1.0);
            who.trust += 1;
            self.emit(Event::Bell);
        }
    }
    pub fn asks_done_count(&self, g: GuestId) -> usize {
        (0..g.def().asks.len()).filter(|&i| self.ask_done(g, i)).count()
    }
    pub fn lights_on_count(&self) -> usize {
        self.rooms.iter().filter(|r| r.lamp_on).count()
    }
    pub fn hour_text(&self) -> String {
        clock_text(self.clock)
    }
    pub fn is_night(&self) -> bool {
        self.clock >= 22.0 && self.clock < 29.5
    }

    // ---------------------------------------------------------------- day

    pub fn begin_day(&mut self, day: u32) {
        self.day = day;
        self.clock = DAY_START;
        self.day_t = 0.0;
        self.storm = DAYS[(day as usize - 1).min(7)].storm;
        let d = DAYS[(day as usize - 1).min(7)];
        self.stock.wood += d.wood_in as i32;
        self.stock.food += d.food_in as i32;
        self.stock.oil += d.oil_in as i32;
        self.stock.rounds = 6;
        self.stock.linen = (self.stock.linen).max(3);
        self.fired.clear();
        self.tripped = false;
        self.clock_frozen = false;
        self.sleeping = false;
        self.pot = StState::Idle;
        self.oven = StState::Idle;
        self.kettle = StState::Idle;
        // Rooms: empty rooms go back to being the inn.
        for r in RoomId::GUEST_ROOMS {
            let rs = self.room_mut(r);
            if rs.tenant.is_none() {
                rs.era = Era::Plain;
            }
        }
        self.reports.clear();
        self.toast = None;
        self.barks.clear();
        // Guests due today arrive later in the day; those staying are already here.
        for g in GuestId::ALL {
            let def = g.def();
            let gs = self.guest_mut(g);
            gs.today_arrival = None;
            if def.arrive_day == day {
                gs.arriving_at = Some(def.arrive_hour);
            }
        }
        let note = d.dusk;
        self.say(note);
        self.phase = Phase::Play;
        self.phase_t = 0.0;
    }

    /// Everything the player and the world do in one frame.
    pub fn step(&mut self, input: &SimInput, dt: f32) {
        let dt = dt.min(0.1);
        self.time += dt;
        self.phase_t += dt;
        if let Some(t) = self.toast.as_mut() {
            t.t -= dt;
            if t.t <= 0.0 {
                self.toast = None;
            }
        }
        for b in &mut self.barks {
            b.t -= dt;
        }
        self.barks.retain(|b| b.t > 0.0);
        match self.phase {
            Phase::Intro => {
                if input.confirm || input.interact || self.phase_t > 6.0 {
                    self.phase = Phase::Play;
                    self.phase_t = 0.0;
                }
                return;
            }
            Phase::DayEnd | Phase::Ending => return,
            Phase::Play => {}
        }

        // Conversation takes over everything.
        if self.dialogue.is_some() {
            self.step_dialogue(input, dt);
            self.animate_doors(dt);
            return;
        }
        if self.register.is_some() {
            self.animate_doors(dt);
            return;
        }

        if self.sleeping {
            // Fast-forward: the house runs on while the keeper sleeps.
            for _ in 0..24 {
                self.tick(dt);
                if !self.sleeping || self.dialogue.is_some() || self.phase != Phase::Play {
                    break;
                }
            }
            self.animate_doors(dt);
            return;
        }

        self.move_player(input, dt);
        self.tick(dt);
        self.update_target();
        self.interact(input, dt);
        self.animate_doors(dt);
        if input.skip_guide {
            self.guide_on = false;
        }
    }

    /// World time: clock, heat, stations, guests, scripted events.
    fn tick(&mut self, dt: f32) {
        let prev = self.clock;
        if !self.clock_frozen {
            self.clock += dt * HOURS_PER_SEC;
        }
        self.day_t += dt;
        self.tick_heat(dt);
        self.tick_stations(dt);
        self.tick_lamp(dt);
        self.tick_guests(dt);
        self.tick_events(prev, self.clock, dt);
        if self.sleeping && self.clock >= self.wake_at {
            self.sleeping = false;
            self.emit(Event::Dawn);
        }
        if self.clock >= DAY_END && self.phase == Phase::Play && self.dialogue.is_none() {
            self.end_day();
        }
    }

    fn move_player(&mut self, input: &SimInput, dt: f32) {
        let p = &mut self.player;
        p.yaw += input.look.x;
        p.pitch = (p.pitch + input.look.y).clamp(-1.35, 1.35);
        let speed = if input.run { RUN } else { WALK };
        let fwd = Vec3::new(p.yaw.sin(), 0.0, -p.yaw.cos());
        let right = Vec3::new(p.yaw.cos(), 0.0, p.yaw.sin());
        let wish = fwd * input.mv.y + right * input.mv.x;
        let wish = if wish.length() > 1.0 { wish.normalize() } else { wish };
        let step = wish * speed * dt * if p.hand.map_or(false, |h| h.n >= 3) { 0.9 } else { 1.0 };
        let from = Vec2::new(p.pos.x, p.pos.z);
        let lv = level_of(p.pos.y);
        let to = self.col.slide(from, from + Vec2::new(step.x, step.z), lv, RADIUS);
        let moved = (to - from).length();
        p.pos.x = to.x;
        p.pos.z = to.y;
        let fy = floor_y(p.pos.x, p.pos.z, p.pos.y);
        // Glide vertically so stairs feel like stairs.
        p.pos.y += (fy - p.pos.y).clamp(-9.0 * dt, 9.0 * dt);
        let sp = moved / dt.max(1e-4);
        p.moving += (sp.min(1.0) - p.moving) * (dt * 8.0).min(1.0);
        let before = p.stride;
        p.stride += moved * 2.7;
        p.bob = p.stride;
        self.stats.steps += moved;
        if (before / std::f32::consts::PI).floor() != (p.stride / std::f32::consts::PI).floor() && moved > 0.0 {
            self.events.push(Event::Footstep);
        }
        // Standing outdoors is cold work.
        let outside = room_at(p.pos) == RoomId::Yard;
        p.cold = (p.cold + if outside { dt * 0.03 * (0.5 + self.storm) } else { -dt * 0.15 }).clamp(0.0, 1.0);
    }

    pub fn current_scene_view(&self) -> Option<dust_engine::dialogue::View> {
        self.dialogue.as_ref().map(|d| d.runner.view(&self.story, 1))
    }

    /// Starts a scene by index.
    pub fn start_scene(&mut self, scene: usize, who: Option<GuestId>) {
        if scene >= self.story.scenes.len() {
            return;
        }
        let id = self.story.scenes[scene].id.clone();
        if !self.seen.contains(&id) {
            self.seen.push(id);
        }
        self.dialogue = Some(Dlg { runner: Runner::start(scene), scene, who });
        self.emit(Event::Page);
    }

    /// Finds and plays the first unseen scene with this trigger. Returns whether one played.
    pub fn trigger(&mut self, when: &str, who: Option<GuestId>) -> bool {
        let day = self.day;
        let seen = self.seen.clone();
        let idx = self.story.find_scene(when, &self.flags, &seen, |sc| scene_day_ok(&sc.id, day));
        if let Some(i) = idx {
            self.start_scene(i, who);
            true
        } else {
            false
        }
    }

    fn step_dialogue(&mut self, input: &SimInput, dt: f32) {
        let Some(mut d) = self.dialogue.take() else { return };
        let vi = [VoterInput { confirm: input.confirm || input.interact, nav: input.nav }];
        let (done, evs) = d.runner.update(dt, &self.story, &mut self.flags, &vi);
        for e in evs {
            match e {
                DialogueEvent::Blip => self.emit(Event::Blip),
                DialogueEvent::Choice { scene, choice } => {
                    let _ = (scene, choice);
                    self.emit(Event::Bell);
                }
                _ => {}
            }
        }
        if done {
            let scene = d.scene;
            let who = d.who;
            self.on_scene_end(scene, who);
        } else {
            self.dialogue = Some(d);
        }
    }
}

/// Scenes named `dN_...` only fire on day N; `any_` ones fire whenever.
pub fn scene_day_ok(id: &str, day: u32) -> bool {
    let b = id.as_bytes();
    if b.len() >= 2 && b[0] == b'd' && b[1].is_ascii_digit() {
        return (b[1] - b'0') as u32 == day;
    }
    true
}

pub fn spot_label(s: &Spot) -> &'static str {
    use furnish::SpotKind::*;
    match s.kind {
        Door(_) => "door",
        Stove(_) => "stove",
        WoodPile => "wood pile",
        ChopBlock => "chopping block",
        LinenShelf => "linen shelf",
        Bed(_) => "bed",
        Pot => "soup pot",
        Oven => "bread oven",
        Kettle => "kettle",
        FoodCrate => "food crates",
        OilBarrel => "oil barrel",
        HettieLamp => "Hettie's lamp",
        Clock => "grandfather clock",
        Register => "register",
        Drawer => "desk drawer",
        Switch(_) => "light",
        Curtain(_) => "curtains",
        Record => "gramophone",
        Phone => "telephone",
        PhoneLine => "phone junction",
        Breaker => "fuse box",
        KeeperBed => "your bed",
        GreatWheel => "great clock",
        Hiding => "flour sacks",
        Radio => "radio",
        Piano => "piano",
        Stash(_) => "writing desk",
    }
}
