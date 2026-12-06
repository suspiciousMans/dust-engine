//! The whole game with no window attached: the player, the kitchen, the
//! crowd, the night's clock and events, the conversations. `scene` and `ui`
//! only draw what is in here; the tests drive it directly.

pub mod crowd;
pub mod flow;
pub mod kitchen;
pub mod plan;
pub mod target;

use std::collections::VecDeque;

use dust_engine::dialogue::{Flags, Runner};
use dust_engine::glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::items::{Held, Item, Quality, HANDS};
use crate::layout::{self, Seat, SpotDef, SpotKind};
use crate::story::Story;

pub const NIGHTS: usize = 7;
/// Game minutes in a night (22:00 to 06:00).
pub const NIGHT_MINUTES: f32 = 480.0;
/// Real seconds a night lasts at the default pace.
pub const NIGHT_SECS: f32 = 400.0;
pub const WALK: f32 = 3.0;
pub const RUN: f32 = 4.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// The night card is up; the clock has not started.
    Intro,
    Play,
    /// The sun is up; customers drift out.
    Closing,
    /// The night is over: the report is showing.
    Report,
}

/// What the player is doing this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// x = right, y = forward.
    pub mv: Vec2,
    /// Radians this frame: x = yaw, y = pitch.
    pub look: Vec2,
    pub run: bool,
    pub interact_pressed: bool,
    pub interact_held: bool,
    /// Throw away the last thing in hand.
    pub drop: bool,
    /// Menu-ish: advance dialogue.
    pub confirm: bool,
    pub nav: i32,
    /// Skip the tutorial.
    pub skip: bool,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub bob: f32,
    pub speed: f32,
    pub walked: f32,
}

impl Player {
    pub fn eye(&self) -> Vec3 {
        let b = (self.bob * 2.0).sin() * 0.018 * (self.speed / WALK).min(1.5);
        Vec3::new(self.pos.x, layout::EYE + b, self.pos.z)
    }
    pub fn forward(&self) -> Vec3 {
        Vec3::new(-self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), -self.yaw.cos() * self.pitch.cos())
    }
    pub fn flat_forward(&self) -> Vec3 {
        Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos())
    }
}

/// A thing on the line: raw until it is ready, then good, then overdone, then burnt.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Cooking {
    pub item: Item,
    pub t: f32,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Pot {
    pub cups: u8,
    pub brewing: f32,
}

#[derive(Clone, Debug)]
pub struct Stations {
    pub grill: [Option<Cooking>; layout::GRILL_SLOTS],
    pub fryer: [Option<Cooking>; layout::FRYER_SLOTS],
    pub toaster: [Option<Cooking>; layout::TOASTER_SLOTS],
    pub oven: Option<Cooking>,
    /// Milkshake: Some(seconds blended).
    pub mixer: Option<f32>,
    pub pots: [Pot; layout::POT_SLOTS],
    pub soup: u8,
    pub pie: u8,
    /// Dishes.
    pub clean_plates: u8,
    pub clean_cups: u8,
    pub dirty_plates: u8,
    pub dirty_cups: u8,
    /// 0..100; at 100 the pump surges.
    pub pressure: f32,
}

impl Stations {
    pub fn new(plates: u8, cups: u8) -> Self {
        Self {
            grill: [None; layout::GRILL_SLOTS],
            fryer: [None; layout::FRYER_SLOTS],
            toaster: [None; layout::TOASTER_SLOTS],
            oven: None,
            mixer: None,
            pots: [Pot { cups: 6, brewing: 0.0 }; layout::POT_SLOTS],
            soup: 10,
            pie: 8,
            clean_plates: plates,
            clean_cups: cups,
            dirty_plates: 0,
            dirty_cups: 0,
            pressure: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Who {
    Regular(usize),
    Stranger(usize),
    /// One of the quiet ones.
    Miner(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CState {
    /// Walking in to the seat.
    Walking,
    /// Sat down, waiting for someone to take the order.
    Seated,
    /// Order taken; waiting for food.
    Waiting,
    /// Eating; seconds left.
    Eating(f32),
    /// Heading for the door.
    Leaving,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Content,
    Happy,
    Cross,
}

#[derive(Clone, Debug)]
pub struct Customer {
    pub id: u32,
    pub who: Who,
    pub seat: usize,
    pub pos: Vec3,
    pub yaw: f32,
    pub path: VecDeque<Vec3>,
    pub state: CState,
    pub patience: f32,
    pub patience_max: f32,
    pub order: Vec<Item>,
    pub got: Vec<Held>,
    pub mood: Mood,
    /// This one wants to tell you something.
    pub wants_talk: bool,
    pub talked: bool,
    pub anim: f32,
    /// 0..1 fade for the quiet ones arriving and leaving.
    pub fade: f32,
    pub angry_exit: bool,
    pub paid: i32,
}

impl Customer {
    pub fn seated(&self) -> bool {
        matches!(self.state, CState::Seated | CState::Waiting | CState::Eating(_))
    }
    pub fn is_regular(&self) -> Option<usize> {
        match self.who {
            Who::Regular(i) => Some(i),
            _ => None,
        }
    }
    pub fn name(&self) -> String {
        match self.who {
            Who::Regular(i) => crate::cast::REGULARS[i].nick.to_string(),
            Who::Stranger(_) => "Customer".to_string(),
            Who::Miner(_) => "A quiet one".to_string(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Ticket {
    pub cust: u32,
    pub seat: usize,
    pub items: Vec<Item>,
    pub done: Vec<bool>,
    pub age: f32,
}

/// What a guest left behind.
#[derive(Clone, Copy, Debug, Default)]
pub struct Leftover {
    pub plates: u8,
    pub cups: u8,
    pub cash: i32,
    /// Old things from the quiet ones: a pebble, a button, a coin.
    pub keepsake: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SeatState {
    pub taken_by: Option<u32>,
    pub left: Option<Leftover>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RegularState {
    pub points: f32,
    pub secrets: u8,
    pub sat_nights: Vec<usize>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Upgrades {
    pub heat_lamps: bool,
    pub percolator: bool,
    pub dish_rack: bool,
    pub rubber_mats: bool,
    pub neon: bool,
    pub bell: bool,
    pub records: u8,
    pub lien_paid: i32,
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub served: u32,
    pub perfect: u32,
    pub burnt: u32,
    pub angry: u32,
    pub sales: i32,
    pub tips: i32,
    pub secrets: u32,
    pub keepsakes: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ev {
    DoorChime,
    Step,
    Pour,
    Take,
    Put,
    Serve,
    Order,
    Cash,
    Ding,
    Burnt,
    Angry,
    Wash,
    Blip,
    Phone,
    Thunder,
    Blackout,
    LightsBack,
    Surge,
    Clack,
    Fail,
    Banner(String),
    SceneStart,
    SceneEnd,
    NightStart,
    Dawn,
    Ghost,
}

/// Something printed at the foot of the screen that does not stop play: the radio, Benny's coaching.
#[derive(Clone, Debug)]
pub struct Caption {
    pub who: String,
    pub text: String,
    pub ttl: f32,
}

#[derive(Clone, Debug)]
pub struct Active {
    pub runner: Runner,
    pub scene: usize,
    pub cust: Option<u32>,
    /// A place the camera leans toward during the scene.
    pub focus: Option<Vec3>,
    pub benny: bool,
}

/// What the player is pointing at and what pressing the button would do.
#[derive(Clone, Debug, PartialEq)]
pub struct Focus {
    pub target: target::Target,
    pub text: String,
    pub hold: bool,
    pub ok: bool,
    pub at: Vec3,
}

pub struct Sim {
    pub story: Story,
    pub seats: Vec<Seat>,
    pub spots: Vec<SpotDef>,
    pub night: usize,
    pub phase: Phase,
    pub phase_t: f32,
    pub time: f32,
    /// Game minutes since 22:00.
    pub clock: f32,
    pub secs_per_night: f32,
    pub player: Player,
    pub hands: Vec<Held>,
    pub st: Stations,
    pub customers: Vec<Customer>,
    pub tickets: Vec<Ticket>,
    pub seat_state: Vec<SeatState>,
    pub money: i32,
    pub calm: f32,
    pub water: f32,
    pub regs: Vec<RegularState>,
    pub flags: Flags,
    pub seen: Vec<String>,
    pub ups: Upgrades,
    pub stats: Stats,
    pub dialogue: Option<Active>,
    pub captions: Vec<Caption>,
    pub events: Vec<Ev>,
    pub focus: Option<Focus>,
    pub hold_t: f32,
    pub hold_key: Option<target::Target>,
    pub plan: plan::Plan,
    pub next_id: u32,
    pub rng: u32,
    pub guide: flow::Guide,
    pub ledger: Vec<String>,
    pub power: f32,
    pub blackout: bool,
    pub storm: f32,
    pub radio_on: bool,
    pub phone_ringing: Option<String>,
    pub ending: Option<usize>,
    pub jukebox: Option<(usize, f32)>,
    pub door_open: f32,
    pub benny_pos: Vec3,
    pub benny_yaw: f32,
    pub benny_talk: bool,
    pub shake_pos: f32,
    pub hint_t: f32,
    pub day: u32,
    /// Seconds since the last customer needed anything (for idle lines).
    pub quiet_t: f32,
    pub bell_t: f32,
    pub clear_t: f32,
    pub shop_done: bool,
    pub night_banner: Option<String>,
    pub pending_scene: Option<(String, Option<u32>)>,
    pub keepsakes: u32,
    pub pump_rate: f32,
    pub radio_lines: VecDeque<(String, String)>,
    pub radio_t: f32,
    pub phone_t: f32,
    pub flicker_t: f32,
    pub flash_t: f32,
    pub sign_on: bool,
    pub report: Option<flow::Report>,
    pub benny_talks: u32,
    pub step_t: f32,
    pub hold_lock: bool,
    pub wants_check_t: f32,
}

impl Sim {
    pub fn new(story: Story) -> Self {
        let seats = layout::seats();
        let n = seats.len();
        let mut s = Self {
            story,
            seats,
            spots: layout::spots(),
            night: 0,
            phase: Phase::Intro,
            phase_t: 0.0,
            time: 0.0,
            clock: 0.0,
            secs_per_night: NIGHT_SECS,
            player: Player { pos: layout::START, yaw: 0.0, pitch: 0.0, bob: 0.0, speed: 0.0, walked: 0.0 },
            hands: Vec::new(),
            st: Stations::new(12, 14),
            customers: Vec::new(),
            tickets: Vec::new(),
            seat_state: vec![SeatState::default(); n],
            money: 0,
            calm: 75.0,
            water: 0.0,
            regs: vec![RegularState::default(); crate::cast::COUNT],
            flags: Flags::default(),
            seen: Vec::new(),
            ups: Upgrades::default(),
            stats: Stats::default(),
            dialogue: None,
            captions: Vec::new(),
            events: Vec::new(),
            focus: None,
            hold_t: 0.0,
            hold_key: None,
            plan: plan::Plan::default(),
            next_id: 1,
            rng: 0x2545F491,
            guide: flow::Guide::default(),
            ledger: Vec::new(),
            power: 1.0,
            blackout: false,
            storm: 0.0,
            radio_on: false,
            phone_ringing: None,
            ending: None,
            jukebox: None,
            door_open: 0.0,
            benny_pos: Vec3::new(-5.8, 0.0, -2.9),
            benny_yaw: 0.0,
            benny_talk: false,
            shake_pos: 0.0,
            hint_t: 0.0,
            day: 0,
            quiet_t: 0.0,
            bell_t: 0.0,
            clear_t: 0.0,
            shop_done: false,
            night_banner: None,
            pending_scene: None,
            keepsakes: 0,
            pump_rate: 0.0,
            radio_lines: VecDeque::new(),
            radio_t: 0.0,
            phone_t: 0.0,
            flicker_t: 0.0,
            flash_t: 0.0,
            sign_on: false,
            report: None,
            benny_talks: 0,
            step_t: 0.0,
            hold_lock: false,
            wants_check_t: 0.0,
        };
        s.begin_night(0);
        s
    }

    pub fn rand(&mut self) -> f32 {
        // xorshift32
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x >> 8) as f32 / 16_777_216.0
    }

    pub fn rand_range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.rand()
    }

    pub fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        let i = ((self.rand() * items.len() as f32) as usize).min(items.len() - 1);
        items[i]
    }

    pub fn push_event(&mut self, e: Ev) {
        self.events.push(e);
    }

    pub fn take_events(&mut self) -> Vec<Ev> {
        std::mem::take(&mut self.events)
    }

    /// The clock as "HH:MM" (22:00 .. 06:00).
    pub fn clock_text(&self) -> String {
        let m = (self.clock as i32).clamp(0, 480) + 22 * 60;
        let m = m % (24 * 60);
        format!("{:02}:{:02}", m / 60, m % 60)
    }

    pub fn night_t(&self) -> f32 {
        (self.clock / NIGHT_MINUTES).clamp(0.0, 1.0)
    }

    pub fn max_plates(&self) -> u8 {
        if self.ups.dish_rack { 18 } else { 12 }
    }

    pub fn max_cups(&self) -> u8 {
        if self.ups.dish_rack { 20 } else { 14 }
    }

    pub fn speed_mult(&self) -> f32 {
        if self.ups.rubber_mats { 1.12 } else { 1.0 }
    }

    pub fn menu(&self) -> Vec<Item> {
        Item::ALL.iter().copied().filter(|i| i.from_night() <= self.night).collect()
    }

    pub fn seat_free(&self, i: usize) -> bool {
        self.seat_state[i].taken_by.is_none() && self.seat_state[i].left.is_none()
    }

    pub fn customer(&self, id: u32) -> Option<&Customer> {
        self.customers.iter().find(|c| c.id == id)
    }

    pub fn customer_at(&self, idx: usize) -> Option<&Customer> {
        self.customers.get(idx)
    }

    pub fn tickets_open(&self) -> usize {
        self.tickets.len()
    }

    /// Everything the dialogue conditions can see, kept current.
    pub fn sync_flags(&mut self) {
        self.flags.set("night", self.night as i32 + 1);
        for (i, r) in crate::cast::REGULARS.iter().enumerate() {
            let pts = self.regs[i].points.floor() as i32;
            let bond = self.flags.get(&format!("bond_{}", r.id));
            self.flags.set(&format!("aff_{}", r.id), pts + bond);
            self.flags.set(&format!("heard_{}", r.id), self.regs[i].secrets as i32);
        }
        let total: i32 = self.regs.iter().map(|r| r.secrets as i32).sum();
        self.flags.set("secrets", total);
        self.flags.set("lien", self.ups.lien_paid);
        self.flags.set("money", self.money);
        self.flags.set("water_now", self.water as i32);
        self.flags.set("keepsakes", self.keepsakes as i32);
    }

    pub fn label_of_seat(&self, seat: usize) -> String {
        let s = &self.seats[seat];
        match s.kind {
            layout::SeatKind::Stool => format!("Counter {}", seat + 1),
            layout::SeatKind::Booth => {
                let b = (seat - layout::STOOLS) / 2 + 1;
                let side = if (seat - layout::STOOLS) % 2 == 0 { "A" } else { "B" };
                format!("Booth {}{}", b, side)
            }
        }
    }

    pub fn hands_full(&self) -> bool {
        self.hands.len() >= HANDS
    }

    pub fn add_caption(&mut self, who: &str, text: &str, ttl: f32) {
        self.captions.push(Caption { who: who.to_string(), text: text.to_string(), ttl });
        if self.captions.len() > 3 {
            self.captions.remove(0);
        }
    }

    pub fn banner(&mut self, text: &str) {
        self.push_event(Ev::Banner(text.to_string()));
    }

    /// Sits the quality tiers apart for a cooked thing at time `t`.
    pub fn cook_quality(&self, item: Item, t: f32) -> Option<Quality> {
        let (ready, good, fine) = item.cook()?;
        let k = if self.ups.heat_lamps { 1.5 } else { 1.0 };
        if t < ready {
            None
        } else if t < ready + good * k {
            Some(Quality::Perfect)
        } else if t < ready + (good + fine) * k {
            Some(Quality::Fine)
        } else {
            Some(Quality::Burnt)
        }
    }

    pub fn flat(v: Vec3) -> Vec2 {
        Vec2::new(v.x, v.z)
    }

    pub fn door_pos() -> Vec3 {
        layout::DOOR_IN
    }

    pub fn spot_def(&self, kind: SpotKind, slot: usize) -> Option<&SpotDef> {
        self.spots.iter().find(|s| s.kind == kind && s.slot == slot)
    }

    pub fn tutorial_active(&self) -> bool {
        self.guide.active()
    }
}
