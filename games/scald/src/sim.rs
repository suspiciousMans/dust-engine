//! The whole game with no window: the level, the player, Harrow the cook,
//! the nightly guest, skin, notes and endings. The tests drive this.

use dust_engine::glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::story::{NIGHTS, NOTES};

pub const CAULDRON: Vec2 = Vec2::new(0.0, -1.0);
pub const CAULDRON_R: f32 = 1.55;
pub const PLAYER_R: f32 = 0.35;
pub const START: Vec2 = Vec2::new(0.0, 4.4);
pub const WINCH_SPOT: Vec2 = Vec2::new(2.6, -0.2);
pub const OFFICE_DESK: Vec2 = Vec2::new(0.0, -9.6);
pub const VENT: Vec2 = Vec2::new(12.3, 0.0);
pub const APRON: Vec2 = Vec2::new(0.0, -11.3);
pub const EXIT: Vec2 = Vec2::new(0.0, 5.3);

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Aabb {
    pub min: Vec2,
    pub max: Vec2,
}

impl Aabb {
    pub fn centre(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }
    pub fn size(&self) -> Vec2 {
        self.max - self.min
    }
}

fn wall(x0: f32, z0: f32, x1: f32, z1: f32) -> Aabb {
    let t = 0.2;
    Aabb { min: Vec2::new(x0.min(x1) - t, z0.min(z1) - t), max: Vec2::new(x0.max(x1) + t, z0.max(z1) + t) }
}

/// Every wall slab. Doors are 2m gaps at the middle of the kitchen's walls.
pub fn walls() -> Vec<Aabb> {
    vec![
        wall(-6.0, -6.0, -1.0, -6.0),
        wall(1.0, -6.0, 6.0, -6.0),
        wall(-6.0, 6.0, -1.0, 6.0),
        wall(1.0, 6.0, 6.0, 6.0),
        wall(-6.0, -6.0, -6.0, -1.0),
        wall(-6.0, 1.0, -6.0, 6.0),
        wall(6.0, -6.0, 6.0, -1.0),
        wall(6.0, 1.0, 6.0, 6.0),
        // Cold room (west).
        wall(-13.0, -5.0, -6.0, -5.0),
        wall(-13.0, 5.0, -6.0, 5.0),
        wall(-13.0, -5.0, -13.0, 5.0),
        // Boiler room (east).
        wall(6.0, -5.0, 13.0, -5.0),
        wall(6.0, 5.0, 13.0, 5.0),
        wall(13.0, -5.0, 13.0, 5.0),
        // Office (north).
        wall(-5.0, -12.0, 5.0, -12.0),
        wall(-5.0, -12.0, -5.0, -6.0),
        wall(5.0, -12.0, 5.0, -6.0),
    ]
}

/// Solid furniture the player and cook cannot walk through.
pub fn lockers() -> Vec<Vec2> {
    vec![Vec2::new(-5.2, 3.6), Vec2::new(5.2, 3.6), Vec2::new(-12.4, -3.0), Vec2::new(-12.4, 0.0), Vec2::new(-12.4, 3.0), Vec2::new(-9.0, -4.4)]
}

pub fn note_spots() -> [Vec2; 6] {
    [Vec2::new(0.0, -10.6), Vec2::new(-4.2, -9.0), Vec2::new(-9.0, 4.2), Vec2::new(12.0, -4.0), Vec2::new(9.5, 4.2), Vec2::new(4.0, -8.0)]
}

pub fn jets() -> [Vec2; 3] {
    [Vec2::new(8.5, -2.0), Vec2::new(8.5, 2.0), Vec2::new(11.0, 0.0)]
}

pub fn jet_on(i: usize, t: f32) -> bool {
    ((t + i as f32 * 2.1) % 6.0) < 2.6
}

/// 0 kitchen, 1 cold room, 2 boiler, 3 office.
pub fn room_at(p: Vec2) -> usize {
    if p.y < -6.0 && p.x.abs() <= 6.0 {
        3
    } else if p.x < -6.0 {
        1
    } else if p.x > 6.0 {
        2
    } else {
        0
    }
}

pub const ROOM_NAMES: [&str; 4] = ["THE KITCHEN", "THE COLD ROOM", "THE BOILER HALL", "THE OFFICE"];

const PATROL: [Vec2; 13] = [
    Vec2::new(3.0, 3.0),
    Vec2::new(5.0, 0.0),
    Vec2::new(9.0, 0.0),
    Vec2::new(5.0, 0.0),
    Vec2::new(3.0, -4.0),
    Vec2::new(0.0, -5.0),
    Vec2::new(0.0, -9.0),
    Vec2::new(0.0, -5.0),
    Vec2::new(-3.0, -4.0),
    Vec2::new(-5.0, 0.0),
    Vec2::new(-9.0, 0.0),
    Vec2::new(-5.0, 0.0),
    Vec2::new(-3.0, 3.0),
];

pub fn solids() -> Vec<Aabb> {
    let mut v = walls();
    for l in lockers() {
        v.push(Aabb { min: l - Vec2::splat(0.45), max: l + Vec2::splat(0.45) });
    }
    v
}

/// Pushes a circle out of walls, lockers and the cauldron.
pub fn resolve(p: Vec2, r: f32, solids: &[Aabb]) -> Vec2 {
    let mut p = p;
    for _ in 0..2 {
        for a in solids {
            let c = p.clamp(a.min, a.max);
            let d = p - c;
            let l = d.length();
            if l < r {
                if l > 1e-4 {
                    p += d / l * (r - l);
                } else {
                    let to = p - a.centre();
                    p += if to.x.abs() > to.y.abs() { Vec2::new(to.x.signum(), 0.0) } else { Vec2::new(0.0, to.y.signum()) } * r;
                }
            }
        }
        let d = p - CAULDRON;
        if d.length() < CAULDRON_R + r {
            p = CAULDRON + d.normalize_or_zero() * (CAULDRON_R + r);
        }
    }
    p
}

/// Whether the straight line a->b is free of walls.
pub fn los(a: Vec2, b: Vec2, solids: &[Aabb]) -> bool {
    let d = b - a;
    for s in solids {
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        let mut hit = true;
        for ax in 0..2 {
            let (o, dd, lo, hi) = if ax == 0 { (a.x, d.x, s.min.x, s.max.x) } else { (a.y, d.y, s.min.y, s.max.y) };
            if dd.abs() < 1e-6 {
                if o < lo || o > hi {
                    hit = false;
                    break;
                }
            } else {
                let (mut u, mut v) = ((lo - o) / dd, (hi - o) / dd);
                if u > v {
                    std::mem::swap(&mut u, &mut v);
                }
                t0 = t0.max(u);
                t1 = t1.min(v);
                if t0 > t1 {
                    hit = false;
                    break;
                }
            }
        }
        if hit {
            return false;
        }
    }
    true
}

pub const SOAP_SPOTS: [Vec2; 5] = [Vec2::new(4.0, 3.8), Vec2::new(-4.0, -4.2), Vec2::new(10.0, 3.5), Vec2::new(-10.5, -3.5), Vec2::new(2.5, -9.0)];
pub const MAX_PLAYERS: usize = 4;
pub const HATS: usize = 5;
pub const COLORS: [[f32; 3]; 4] = [[0.95, 0.3, 0.25], [0.25, 0.8, 0.95], [0.95, 0.85, 0.2], [0.45, 0.95, 0.35]];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Victim {
    Hanging,
    Lowering,
    Boiled,
    Freed,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Phase {
    /// Waiting for friends to join (multiplayer only).
    Lobby,
    /// Night title card (seconds shown).
    Card(f32),
    Play,
    /// Someone is reading this note. Per-player reading lives on the player.
    Dead(f32),
    Ending(usize),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum CookMode {
    Patrol,
    Investigate,
    Chase,
    Search,
    Watch,
    Rest,
    Slipped,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Event {
    Step,
    Pickup,
    Note,
    Locker,
    Winch,
    Scream,
    Free,
    Caught,
    NightStart,
    Ending,
    Spotted,
    Click,
    Quack,
    Slip,
    Shove,
    Soap,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Cook {
    pub pos: Vec2,
    pub yaw: f32,
    pub mode: CookMode,
    pub target: Vec2,
    pub wp: usize,
    pub timer: f32,
    pub found_t: f32,
    pub stride: f32,
    pub tilt: f32,
}

#[derive(Default, Clone, Copy, Serialize, Deserialize, Debug)]
pub struct SimInput {
    pub mv: (f32, f32),
    pub look: (f32, f32),
    /// Remote players send their absolute look instead of deltas.
    pub abs_look: Option<(f32, f32)>,
    pub run: bool,
    pub crouch: bool,
    pub act: bool,
    pub free: bool,
    pub quack: bool,
    pub shove: bool,
    pub drop: bool,
    pub hat: u8,
    pub color: u8,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Player {
    pub name: String,
    pub connected: bool,
    pub alive: bool,
    pub pos: Vec2,
    pub eye: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub bob: f32,
    pub stamina: f32,
    pub skin: f32,
    pub hidden: Option<usize>,
    pub has_key: bool,
    pub noise: f32,
    pub chained: bool,
    pub presses: u32,
    pub self_lower: f32,
    pub heat: f32,
    pub dread: f32,
    pub pain: f32,
    pub reading: Option<usize>,
    pub soaps: u32,
    pub quack_cd: f32,
    pub stun: f32,
    pub vel: Vec2,
    pub hat: u8,
    pub color: u8,
    pub stride: f32,
    pub step_acc: f32,
}

impl Player {
    pub fn new(name: &str, idx: usize) -> Self {
        Self {
            name: name.to_string(),
            connected: true,
            alive: true,
            pos: START + Vec2::new(idx as f32 * 0.9 - 1.0, 0.0),
            eye: 1.62,
            yaw: 0.0,
            pitch: -0.05,
            bob: 0.0,
            stamina: 1.0,
            skin: 0.0,
            hidden: None,
            has_key: false,
            noise: 0.0,
            chained: false,
            presses: 0,
            self_lower: 0.0,
            heat: 0.0,
            dread: 0.15,
            pain: 0.0,
            reading: None,
            soaps: 0,
            quack_cd: 0.0,
            stun: 0.0,
            vel: Vec2::ZERO,
            hat: idx as u8 % HATS as u8,
            color: idx as u8 % 4,
            stride: 0.0,
            step_acc: 0.0,
        }
    }

    pub fn eye_pos(&self) -> Vec3 {
        if !self.alive {
            return Vec3::new(self.pos.x, 1.7 + (self.bob * 0.5).sin() * 0.08, self.pos.y);
        }
        if self.chained {
            return Vec3::new(CAULDRON.x, 3.0 - self.self_lower * 1.7, CAULDRON.y);
        }
        Vec3::new(self.pos.x, if self.hidden.is_some() { 1.4 } else { self.eye + self.bob.sin() * 0.025 }, self.pos.y)
    }
}

fn default_solids() -> Vec<Aabb> {
    solids()
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Sim {
    pub phase: Phase,
    pub night: usize,
    pub time: f32,
    pub night_t: f32,
    pub players: Vec<Player>,
    pub key_locker: usize,
    pub key_taken: bool,
    pub victim: Victim,
    pub lowered: f32,
    pub pressure: f32,
    pub dawn: Option<f32>,
    pub cook: Cook,
    pub cook_enabled: bool,
    pub alert: f32,
    pub notes: [bool; 6],
    pub note_here: [bool; 6],
    pub obey: u32,
    pub mercy: u32,
    pub idle: u32,
    pub deaths: u32,
    pub say: Option<(String, f32)>,
    pub events: Vec<Event>,
    pub soap: Vec<(Vec2, bool)>,
    pub ending_key: Option<String>,
    #[serde(skip, default = "default_solids")]
    solids: Vec<Aabb>,
}

fn quip(n: usize) -> &'static str {
    const Q: [&str; 6] = ["Harrow is not mad. Harrow is disappointed, and also mad.", "Somewhere a kettle whistles in disapproval.", "That one was definitely not in the job description.", "The soup is going to taste like regret.", "Please keep all limbs inside the kitchen.", "Skin is just a suggestion anyway."];
    Q[n % Q.len()]
}

impl Sim {
    pub fn new() -> Self {
        let cook = Cook { pos: Vec2::new(-3.0, -9.0), yaw: 0.0, mode: CookMode::Patrol, target: PATROL[0], wp: 0, timer: 0.0, found_t: 0.0, stride: 0.0, tilt: 0.0 };
        Self {
            phase: Phase::Card(0.0),
            night: 0,
            time: 0.0,
            night_t: 0.0,
            players: vec![Player::new("YOU", 0)],
            key_locker: 2,
            key_taken: false,
            victim: Victim::Hanging,
            lowered: 0.0,
            pressure: 0.0,
            dawn: None,
            cook,
            cook_enabled: true,
            alert: 0.0,
            notes: [false; 6],
            note_here: [false; 6],
            obey: 0,
            mercy: 0,
            idle: 0,
            deaths: 0,
            say: None,
            events: Vec::new(),
            soap: Vec::new(),
            ending_key: None,
            solids: solids(),
        }
    }

    /// A lobby for friends: nobody has started the night yet.
    pub fn lobby(host_name: &str) -> Self {
        let mut s = Self::new();
        s.players = vec![Player::new(host_name, 0)];
        s.phase = Phase::Lobby;
        s
    }

    pub fn add_player(&mut self, name: &str) -> usize {
        let idx = self.players.len();
        let mut p = Player::new(name, idx);
        if self.phase != Phase::Lobby {
            p.alive = true;
        }
        self.players.push(p);
        idx
    }

    pub fn new_game(&mut self) {
        let en = self.cook_enabled;
        let mut old = std::mem::take(&mut self.players);
        *self = Self::new();
        self.cook_enabled = en;
        for p in old.iter_mut() {
            *p = Player { name: p.name.clone(), connected: p.connected, hat: p.hat, color: p.color, ..Player::new("", 0) };
        }
        if !old.is_empty() {
            self.players = old;
        }
        self.start_night(0);
    }

    pub fn me(&self) -> &Player {
        &self.players[0]
    }

    pub fn notes_found(&self) -> usize {
        self.notes.iter().filter(|n| **n).count()
    }

    pub fn alive_count(&self) -> usize {
        self.players.iter().filter(|p| p.connected && p.alive).count()
    }

    pub fn start_night(&mut self, n: usize) {
        self.night = n.min(4);
        self.phase = Phase::Card(0.0);
        self.reset_night();
        self.events.push(Event::NightStart);
    }

    /// Puts the level back to the start of the current night; everyone is back, even the ducks.
    pub fn reset_night(&mut self) {
        let n = self.night;
        for (i, p) in self.players.iter_mut().enumerate() {
            p.pos = START + Vec2::new((i % 4) as f32 * 0.9 - 1.3, (i / 4) as f32 * 0.9);
            p.yaw = 0.0;
            p.pitch = -0.05;
            p.hidden = None;
            p.has_key = false;
            p.alive = p.connected;
            p.skin *= 0.5;
            p.stamina = 1.0;
            p.chained = false;
            p.presses = 0;
            p.self_lower = 0.0;
            p.reading = None;
            p.stun = 0.0;
            p.vel = Vec2::ZERO;
            p.soaps = 0;
        }
        self.key_taken = false;
        self.key_locker = (n * 3 + 1) % lockers().len();
        self.victim = Victim::Hanging;
        self.lowered = 0.0;
        self.pressure = 0.0;
        self.dawn = None;
        self.night_t = 0.0;
        self.alert = 0.0;
        self.note_here = self.notes;
        self.soap = SOAP_SPOTS.iter().map(|p| (*p, true)).collect();
        self.cook = Cook { pos: Vec2::new(-3.0, -9.0), yaw: 1.0, mode: CookMode::Patrol, target: PATROL[6], wp: 6, timer: 0.0, found_t: 0.0, stride: 0.0, tilt: 0.0 };
        self.say = None;
    }

    fn say_line(&mut self, s: &str, secs: f32) {
        self.say = Some((s.to_string(), secs));
    }

    pub fn speed_scale(&self) -> f32 {
        1.0 + 0.08 * self.night as f32
    }

    /// Seconds until Harrow does it himself. More friends, a little more time.
    pub fn boil_time(&self) -> f32 {
        150.0 - 12.0 * self.night as f32 + 10.0 * (self.players.len().saturating_sub(1)) as f32
    }

    pub fn anyone_reading(&self) -> bool {
        self.players.iter().any(|p| p.reading.is_some())
    }

    /// Single-player convenience: steps with player 0's input only.
    pub fn step(&mut self, inp: &SimInput, dt: f32) {
        let mut v = vec![SimInput::default(); self.players.len()];
        v[0] = *inp;
        self.step_all(&v, dt);
    }

    pub fn step_all(&mut self, inputs: &[SimInput], dt: f32) {
        self.time += dt;
        self.events.clear();
        if let Some((_, t)) = self.say.as_mut() {
            *t -= dt;
        }
        if self.say.as_ref().map_or(false, |s| s.1 <= 0.0) {
            self.say = None;
        }
        let def = SimInput::default();
        match self.phase {
            Phase::Lobby => {
                for (i, p) in self.players.iter_mut().enumerate() {
                    let inp = inputs.get(i).unwrap_or(&def);
                    p.hat = inp.hat % HATS as u8;
                    p.color = inp.color % 4;
                    if let Some((y, pi)) = inp.abs_look {
                        p.yaw = y;
                        p.pitch = pi;
                    }
                }
            }
            Phase::Card(t) => {
                self.phase = Phase::Card(t + dt);
                if t > 0.8 && inputs.iter().any(|i| i.act) {
                    self.begin_play();
                }
            }
            Phase::Dead(t) => {
                for p in self.players.iter_mut() {
                    p.pain = 1.0;
                }
                if t >= 4.0 {
                    self.deaths += 1;
                    let n = self.night;
                    self.reset_night();
                    self.night = n;
                    self.phase = Phase::Card(0.0);
                } else {
                    self.phase = Phase::Dead(t + dt);
                }
            }
            Phase::Ending(_) => {}
            Phase::Play => self.step_play(inputs, dt),
        }
        for p in self.players.iter_mut() {
            p.pain = (p.pain - dt * 1.6).max(0.0);
        }
    }

    fn begin_play(&mut self) {
        self.phase = Phase::Play;
        if self.night == 4 {
            for p in self.players.iter_mut() {
                p.chained = true;
            }
            self.say_line("The chain bites. Pull. Pull. [E] to struggle. All of you. At once. Frantically.", 7.0);
        } else {
            let n = &NIGHTS[self.night];
            self.say_line(&format!("{}. {}", n.victim, n.tag), 7.0);
        }
    }

    pub fn die_player(&mut self, i: usize) {
        if !self.players[i].alive {
            return;
        }
        self.players[i].alive = false;
        self.players[i].hidden = None;
        self.players[i].chained = false;
        self.players[i].has_key = false;
        self.events.push(Event::Caught);
        self.events.push(Event::Scream);
        if self.players.len() > 1 {
            let q = quip((self.time * 7.0) as usize + i);
            let name = self.players[i].name.clone();
            if self.alive_count() > 0 {
                self.say_line(&format!("{name} has been promoted to rubber duck. {q}"), 6.0);
                // Harrow stops to admire his work.
                self.cook.mode = CookMode::Search;
                self.cook.timer = 3.0;
            }
        }
        if self.alive_count() == 0 {
            self.phase = Phase::Dead(0.0);
        }
    }

    /// Solo helper used by tests and the title: kill player 0.
    pub fn die(&mut self) {
        self.die_player(0);
    }

    pub fn prompt(&self, v: usize) -> Option<String> {
        let me = &self.players[v];
        if self.phase != Phase::Play || me.reading.is_some() || !me.alive {
            return None;
        }
        if me.chained {
            return Some(format!("[E] STRUGGLE  {}/10", me.presses));
        }
        if let Some(_) = me.hidden {
            return Some("[E] climb out".into());
        }
        let p = me.pos;
        if self.night == 4 {
            if p.distance(APRON) < 1.6 {
                return Some(if self.obey >= 3 { "[E] put on the apron".into() } else { "[E] the apron does not fit you".into() });
            }
            if p.distance(VENT) < 1.6 {
                return Some(if self.mercy >= 2 && self.notes_found() >= 5 { "[E] turn the wheel".into() } else { "[E] the wheel will not turn for one person".into() });
            }
            if p.distance(EXIT) < 1.6 {
                return Some("[E] leave".into());
            }
        }
        for (i, s) in note_spots().iter().enumerate() {
            if !self.note_here[i] && p.distance(*s) < 1.4 {
                return Some("[E] read".into());
            }
        }
        for (i, (sp, on)) in self.soap.iter().enumerate() {
            let _ = i;
            if *on && p.distance(*sp) < 1.0 {
                return Some("[E] pick up soap".into());
            }
        }
        for (i, l) in lockers().iter().enumerate() {
            if p.distance(*l) < 1.5 {
                if self.players.iter().any(|o| o.hidden == Some(i)) {
                    return Some("[E] somebody is already in there".into());
                }
                return Some(if self.key_locker == i && !self.key_taken && self.night < 4 { "[E] open the locker".into() } else { "[E] hide".into() });
            }
        }
        if self.night < 4 && self.victim == Victim::Hanging && p.distance(CAULDRON) < CAULDRON_R + 1.6 {
            return Some(if me.has_key { "[E] lower the guest    [F] unlock the shackles".into() } else { "[E] lower the guest    [F] shackles (key needed)".into() });
        }
        if me.soaps > 0 {
            return Some(format!("[R] drop soap ({})   [G] shove   [Q] quack", me.soaps));
        }
        None
    }

    fn step_play(&mut self, inputs: &[SimInput], dt: f32) {
        self.night_t += dt;
        let def = SimInput::default();
        let n = self.players.len();
        for i in 0..n {
            let inp = *inputs.get(i).unwrap_or(&def);
            if !self.players[i].connected {
                continue;
            }
            self.step_player(i, &inp, dt);
        }
        if !matches!(self.phase, Phase::Play) {
            return;
        }
        // Shared state.
        self.update_victim(dt);
        let all_chained = self.players.iter().filter(|p| p.alive && p.connected).all(|p| p.chained);
        if self.cook_enabled && !(self.night == 4 && all_chained) {
            self.update_cook(dt);
        }
        // Soap on the floor trips anyone, Harrow included.
        for k in 0..self.soap.len() {
            let (sp, on) = self.soap[k];
            if on {
                continue;
            }
            if self.cook.mode != CookMode::Slipped && self.cook.pos.distance(sp) < 0.7 {
                self.soap[k].1 = true;
                self.soap[k].0 = Vec2::new(99.0, 99.0);
                self.cook.mode = CookMode::Slipped;
                self.cook.timer = 4.5;
                self.events.push(Event::Slip);
                self.say_line("Harrow slips on the soap. He is furious about it. The kitchen is silent. Somebody giggles.", 6.0);
                continue;
            }
            for i in 0..n {
                let p = &mut self.players[i];
                if p.alive && p.connected && p.stun <= 0.0 && p.pos.distance(sp) < 0.55 && !p.chained {
                    p.stun = 1.6;
                    p.vel = Vec2::new(self.time.sin(), self.time.cos()).normalize_or_zero() * 4.5;
                    self.soap[k].1 = true;
                    self.soap[k].0 = Vec2::new(99.0, 99.0);
                    self.events.push(Event::Slip);
                    break;
                }
            }
        }
        // Night end.
        if let Some(t) = self.dawn.as_mut() {
            *t -= dt;
            if *t <= 0.0 && self.night < 4 {
                let nn = self.night + 1;
                self.start_night(nn);
            }
        }
    }

    fn step_player(&mut self, i: usize, inp: &SimInput, dt: f32) {
        {
            let p = &mut self.players[i];
            p.hat = inp.hat % HATS as u8;
            p.color = inp.color % 4;
            p.quack_cd = (p.quack_cd - dt).max(0.0);
            if let Some((y, pi)) = inp.abs_look {
                p.yaw = y;
                p.pitch = pi.clamp(-1.4, 1.4);
            } else if p.reading.is_none() {
                p.yaw -= inp.look.0;
                p.pitch = (p.pitch - inp.look.1).clamp(-1.4, 1.4);
            }
        }
        // Ghost ducks fly through walls and quack.
        if !self.players[i].alive {
            let p = &mut self.players[i];
            let fwd = Vec2::new(-p.yaw.sin(), -p.yaw.cos());
            let right = Vec2::new(-fwd.y, fwd.x);
            let wish = fwd * inp.mv.1 + right * inp.mv.0;
            p.pos += wish * 3.2 * dt;
            p.pos = p.pos.clamp(Vec2::new(-13.5, -12.5), Vec2::new(13.5, 6.0));
            p.bob += dt * 3.0;
            p.noise = 0.0;
            if inp.quack && p.quack_cd <= 0.0 {
                p.quack_cd = 1.5;
                let at = p.pos;
                self.events.push(Event::Quack);
                self.lure(at, 14.0);
            }
            return;
        }
        if let Some(r) = self.players[i].reading {
            let _ = r;
            if inp.act {
                self.players[i].reading = None;
            }
            return;
        }
        if self.players[i].chained {
            self.step_chained(i, inp, dt);
            return;
        }
        // Movement.
        let solids = std::mem::take(&mut self.solids);
        {
            let p = &mut self.players[i];
            p.stun = (p.stun - dt).max(0.0);
            p.vel *= (1.0 - dt * 5.0).max(0.0);
            if p.hidden.is_none() {
                let fwd = Vec2::new(-p.yaw.sin(), -p.yaw.cos());
                let right = Vec2::new(-fwd.y, fwd.x);
                let wish = if p.stun > 0.0 { Vec2::ZERO } else { fwd * inp.mv.1 + right * inp.mv.0 };
                let w = wish.length().min(1.0);
                let running = inp.run && p.stamina > 0.05 && !inp.crouch && w > 0.1;
                p.eye += ((if inp.crouch { 1.05 } else if p.stun > 0.0 { 0.7 } else { 1.62 }) - p.eye) * (dt * 8.0).min(1.0);
                let speed = if inp.crouch { 1.1 } else if running { 3.6 } else { 2.2 };
                p.stamina = if running { (p.stamina - dt * 0.25).max(0.0) } else { (p.stamina + dt * 0.18).min(1.0) };
                let np = p.pos + wish.normalize_or_zero() * w * speed * dt + p.vel * dt;
                p.pos = resolve(np, PLAYER_R, &solids);
                p.noise = if w < 0.1 { 0.0 } else if inp.crouch { 1.2 } else if running { 9.0 } else { 3.6 };
                if w > 0.1 {
                    p.bob += dt * if running { 10.0 } else { 7.0 };
                    p.stride += speed * dt;
                    p.step_acc += dt * speed;
                    if p.step_acc > 1.5 {
                        p.step_acc = 0.0;
                        self.events.push(Event::Step);
                    }
                }
            } else {
                p.noise = 0.0;
            }
        }
        self.solids = solids;
        // Hazards.
        let me = self.players[i].pos;
        let mut hot = 0.0f32;
        let mut pain = 0.0f32;
        for (k, j) in jets().iter().enumerate() {
            if jet_on(k, self.time) && me.distance(*j) < 1.4 {
                hot += 0.4;
                pain = 0.35;
            }
        }
        if self.victim == Victim::Lowering && me.distance(CAULDRON) < 3.0 {
            hot += 0.012;
        }
        let near = (1.0 - (me.distance(CAULDRON) - CAULDRON_R) / 5.0).clamp(0.0, 1.0);
        let jet_near = jets().iter().map(|j| 1.0 - (me.distance(*j) / 4.0).clamp(0.0, 1.0)).fold(0.0, f32::max);
        let chase = self.cook.mode == CookMode::Chase;
        let lowered = self.lowered;
        {
            let p = &mut self.players[i];
            p.pain = p.pain.max(pain);
            p.heat = (near * 0.7 + jet_near * 0.6).min(1.0);
            p.dread = (0.15 + near * 0.3 + p.skin * 0.4 + if chase { 0.35 } else { 0.0 } + lowered * 0.3).min(1.0);
            if room_at(me) == 1 {
                p.skin = (p.skin - dt * 0.015).max(0.0);
            }
            p.skin += hot * dt;
        }
        if self.players[i].skin >= 1.0 {
            self.players[i].skin = 1.0;
            self.die_player(i);
            return;
        }
        // Actions.
        if inp.act {
            self.interact(i);
        }
        if inp.free {
            self.try_free(i);
        }
        if inp.quack && self.players[i].quack_cd <= 0.0 {
            self.players[i].quack_cd = 1.5;
            self.events.push(Event::Quack);
            self.lure(me, 12.0);
        }
        if inp.shove {
            self.shove(i);
        }
        if inp.drop && self.players[i].soaps > 0 && self.players[i].hidden.is_none() {
            self.players[i].soaps -= 1;
            let fwd = Vec2::new(-self.players[i].yaw.sin(), -self.players[i].yaw.cos());
            self.soap.push((me + fwd * 1.1, false));
            self.events.push(Event::Soap);
        }
    }

    /// A quack carries; Harrow goes to see who is quacking.
    fn lure(&mut self, at: Vec2, radius: f32) {
        if matches!(self.cook.mode, CookMode::Patrol | CookMode::Search | CookMode::Rest | CookMode::Investigate) && self.cook.pos.distance(at) < radius {
            self.cook.mode = CookMode::Investigate;
            self.cook.target = at;
        }
    }

    fn shove(&mut self, i: usize) {
        let from = self.players[i].pos;
        let fwd = Vec2::new(-self.players[i].yaw.sin(), -self.players[i].yaw.cos());
        let mut best: Option<(usize, f32)> = None;
        for (k, o) in self.players.iter().enumerate() {
            if k == i || !o.alive || !o.connected || o.hidden.is_some() {
                continue;
            }
            let d = o.pos.distance(from);
            let dir = (o.pos - from).normalize_or_zero();
            if d < 1.7 && fwd.dot(dir) > 0.3 && best.map_or(true, |b| d < b.1) {
                best = Some((k, d));
            }
        }
        if let Some((k, _)) = best {
            let dir = (self.players[k].pos - from).normalize_or_zero();
            self.players[k].vel = dir * 7.5;
            self.players[k].stun = 0.7;
            self.events.push(Event::Shove);
        }
    }

    fn step_chained(&mut self, i: usize, inp: &SimInput, dt: f32) {
        let st;
        {
            let p = &mut self.players[i];
            p.heat = 0.6 + p.self_lower * 0.4;
            p.dread = 0.8;
            p.self_lower += dt * 0.035;
            p.skin = (p.skin + dt * 0.03 * (1.0 + p.self_lower * 3.0)).min(0.9);
            if inp.act {
                p.presses += 1;
                p.self_lower = (p.self_lower - 0.09).max(0.0);
            }
            st = (p.presses, p.self_lower);
        }
        if inp.act {
            self.events.push(Event::Click);
        }
        if st.0 >= 10 {
            let p = &mut self.players[i];
            p.chained = false;
            p.pos = Vec2::new(3.2, 1.8) + Vec2::new(i as f32 * 0.7, 0.0);
            p.yaw = 0.9;
            p.pitch = -0.1;
            self.victim = Victim::Freed;
            self.lowered = 0.0;
            if self.alert <= 0.0 {
                self.cook.pos = Vec2::new(-3.0, 3.0);
                self.cook.mode = CookMode::Chase;
                self.alert = 30.0;
                self.say_line("The chain gives. Everything that happened here was practice. Choose: the apron, the wheel, or the door.", 9.0);
            }
        } else if st.1 >= 1.0 {
            self.die_player(i);
        }
    }

    fn interact(&mut self, i: usize) {
        if let Some(h) = self.players[i].hidden {
            self.players[i].hidden = None;
            let l = lockers()[h];
            self.players[i].pos = if l.x < -12.0 { l + Vec2::new(1.1, 0.0) } else if l.y > 0.0 { l + Vec2::new(0.0, -1.1) } else { l + Vec2::new(0.0, 1.1) };
            self.events.push(Event::Locker);
            return;
        }
        let p = self.players[i].pos;
        if self.night == 4 {
            if p.distance(APRON) < 1.6 && self.obey >= 3 {
                self.finish(0);
                return;
            }
            if p.distance(VENT) < 1.6 && self.mercy >= 2 && self.notes_found() >= 5 {
                self.finish(1);
                return;
            }
            if p.distance(EXIT) < 1.6 {
                self.finish(2);
                return;
            }
            if p.distance(APRON) < 1.6 {
                self.say_line("It hangs on a hook, too big, then not. It wants someone who has been obedient.", 5.0);
            } else if p.distance(VENT) < 1.6 {
                self.say_line("You need the thirteen to turn it, and the whole truth to know why.", 5.0);
            }
        }
        for (k, s) in note_spots().iter().enumerate() {
            if !self.note_here[k] && p.distance(*s) < 1.4 {
                self.note_here[k] = true;
                self.notes[k] = true;
                self.players[i].reading = Some(k);
                self.events.push(Event::Note);
                return;
            }
        }
        for k in 0..self.soap.len() {
            let (sp, on) = self.soap[k];
            if on && p.distance(sp) < 1.0 {
                self.soap[k].1 = false;
                self.soap[k].0 = Vec2::new(99.0, 99.0);
                self.players[i].soaps += 1;
                self.events.push(Event::Pickup);
                self.say_line("A bar of soap. Press R to drop it somewhere unfortunate.", 4.0);
                return;
            }
        }
        for (k, l) in lockers().iter().enumerate() {
            if p.distance(*l) < 1.5 {
                if self.players.iter().any(|o| o.hidden == Some(k)) {
                    return;
                }
                if self.key_locker == k && !self.key_taken && self.night < 4 {
                    self.key_taken = true;
                    self.players[i].has_key = true;
                    self.events.push(Event::Pickup);
                    self.say_line("A shackle key, wet and warm. It is the right size.", 4.0);
                } else {
                    self.players[i].hidden = Some(k);
                    self.players[i].pos = *l;
                    self.events.push(Event::Locker);
                }
                return;
            }
        }
        if self.night < 4 && self.victim == Victim::Hanging && p.distance(CAULDRON) < CAULDRON_R + 1.6 {
            self.victim = Victim::Lowering;
            self.obey += 1;
            self.events.push(Event::Winch);
            self.cook.mode = CookMode::Watch;
            self.cook.target = WINCH_SPOT;
            self.say_line("The crank is easy to turn. That is the horror of it.", 5.0);
        }
    }

    fn try_free(&mut self, i: usize) {
        if self.night < 4 && self.victim == Victim::Hanging && self.players[i].pos.distance(CAULDRON) < CAULDRON_R + 1.6 {
            if self.players[i].has_key {
                self.victim = Victim::Freed;
                self.mercy += 1;
                self.players[i].has_key = false;
                self.alert = 25.0;
                self.dawn = Some(28.0);
                self.events.push(Event::Free);
                let l = NIGHTS[self.night].mercy;
                self.say_line(l, 8.0);
                self.cook.mode = CookMode::Chase;
            } else {
                self.say_line("The shackles are locked. The key is in one of the lockers.", 4.0);
            }
        }
    }

    fn update_victim(&mut self, dt: f32) {
        match self.victim {
            Victim::Hanging => {
                self.pressure = self.night_t / self.boil_time();
                if self.pressure >= 1.0 && self.night < 4 {
                    self.victim = Victim::Lowering;
                    self.idle += 1;
                    self.cook.mode = CookMode::Watch;
                    self.cook.target = WINCH_SPOT;
                    self.cook.pos = WINCH_SPOT + Vec2::new(0.5, 0.5);
                    self.events.push(Event::Winch);
                    self.say_line(NIGHTS[self.night].idle, 7.0);
                }
            }
            Victim::Lowering => {
                self.lowered = (self.lowered + dt / 16.0).min(1.0);
                if self.lowered > 0.3 && (self.time * 2.0) % 3.0 < dt * 2.0 {
                    self.events.push(Event::Scream);
                }
                if self.lowered >= 1.0 {
                    self.victim = Victim::Boiled;
                    self.dawn = Some(26.0);
                    let l = NIGHTS[self.night].obey;
                    if !l.is_empty() {
                        self.say_line(l, 8.0);
                    }
                }
            }
            Victim::Boiled => {
                if self.cook.mode == CookMode::Watch && self.dawn.map_or(false, |d| d < 16.0) {
                    self.cook.mode = CookMode::Rest;
                    self.cook.target = OFFICE_DESK;
                }
            }
            Victim::Freed => {}
        }
    }

    pub fn finish(&mut self, ending: usize) {
        self.phase = Phase::Ending(ending);
        self.ending_key = Some(crate::story::ENDINGS[ending].key.to_string());
        self.events.push(Event::Ending);
    }

    fn update_cook(&mut self, dt: f32) {
        let scale = self.speed_scale();
        // Slipped: flat on his back.
        if self.cook.mode == CookMode::Slipped {
            self.cook.timer -= dt;
            self.cook.tilt = (self.cook.tilt + dt * 6.0).min(1.57);
            if self.cook.timer <= 0.0 {
                self.cook.mode = CookMode::Search;
                self.cook.timer = 3.0;
            }
            return;
        }
        self.cook.tilt = (self.cook.tilt - dt * 4.0).max(0.0);
        // Pick the nearest visible, living, unchained player; note the loudest noise.
        let cpos = self.cook.pos;
        let fwd = Vec2::new(-self.cook.yaw.sin(), -self.cook.yaw.cos());
        let mut seen: Option<(usize, f32)> = None;
        let mut noisy: Option<(Vec2, f32)> = None;
        for (i, p) in self.players.iter().enumerate() {
            if !p.alive || !p.connected || p.chained {
                continue;
            }
            let dist = cpos.distance(p.pos);
            let to = (p.pos - cpos).normalize_or_zero();
            let in_view = fwd.dot(to) > 0.1 || dist < 2.2;
            if p.hidden.is_none() && dist < 10.5 && in_view && los(cpos, p.pos, &self.solids) && seen.map_or(true, |s| dist < s.1) {
                seen = Some((i, dist));
            }
            if p.noise > dist && dist < 12.0 && noisy.map_or(true, |n| dist < n.1) {
                noisy = Some((p.pos, dist));
            }
        }
        if self.alert > 0.0 {
            self.alert -= dt;
        }
        let was = self.cook.mode;
        if let (Some((i, _)), false) = (seen, self.cook.mode == CookMode::Watch) {
            self.cook.mode = CookMode::Chase;
            self.cook.target = self.players[i].pos;
            self.cook.timer = 0.0;
            if was != CookMode::Chase {
                self.events.push(Event::Spotted);
            }
        } else if let Some((at, _)) = noisy {
            if matches!(self.cook.mode, CookMode::Patrol | CookMode::Search | CookMode::Rest) {
                self.cook.mode = CookMode::Investigate;
                self.cook.target = at;
            }
        }
        if self.alert > 0.0 && matches!(self.cook.mode, CookMode::Patrol | CookMode::Search | CookMode::Investigate | CookMode::Rest) {
            self.cook.mode = CookMode::Chase;
        }
        // While alerted he knows where the nearest living player is.
        let nearest = self.players.iter().filter(|p| p.alive && p.connected && !p.chained).min_by(|a, b| a.pos.distance(cpos).total_cmp(&b.pos.distance(cpos))).map(|p| p.pos);
        let c = &mut self.cook;
        let (speed, goal) = match c.mode {
            CookMode::Patrol => (1.3 * scale, PATROL[c.wp]),
            CookMode::Investigate => (1.8 * scale, c.target),
            CookMode::Chase => {
                if let Some((i, _)) = seen {
                    c.target = self.players[i].pos;
                } else if self.alert > 0.0 {
                    if let Some(n) = nearest {
                        c.target = n;
                    }
                }
                (3.0 * scale, c.target)
            }
            CookMode::Search | CookMode::Slipped => (0.0, c.pos),
            CookMode::Watch => (1.5, WINCH_SPOT),
            CookMode::Rest => (1.4, OFFICE_DESK),
        };
        let d = goal - c.pos;
        let l = d.length();
        if l > 0.15 && speed > 0.0 {
            let dir = d / l;
            let np = resolve(c.pos + dir * speed * dt, 0.5, &self.solids);
            c.stride += speed * dt;
            c.yaw = (-dir.x).atan2(-dir.y);
            c.pos = np;
        } else {
            match c.mode {
                CookMode::Patrol => c.wp = (c.wp + 1) % PATROL.len(),
                CookMode::Investigate | CookMode::Chase => {
                    c.mode = CookMode::Search;
                    c.timer = 0.0;
                    c.found_t = 0.0;
                }
                _ => {}
            }
        }
        if c.mode == CookMode::Search {
            c.timer += dt;
            c.yaw += dt * 1.1;
            let cp = c.pos;
            let mut found = None;
            for (i, p) in self.players.iter().enumerate() {
                if let Some(h) = p.hidden {
                    if p.alive && cp.distance(lockers()[h]) < 2.6 {
                        found = Some(i);
                    }
                }
            }
            if let Some(i) = found {
                self.cook.found_t += dt;
                if self.cook.found_t > 3.0 {
                    self.cook.mode = CookMode::Chase;
                    self.players[i].hidden = None;
                    self.die_player(i);
                    return;
                }
            }
            if self.cook.timer > 6.0 {
                self.cook.mode = CookMode::Patrol;
                let cp = self.cook.pos;
                self.cook.wp = (0..PATROL.len()).min_by(|a, b| PATROL[*a].distance(cp).total_cmp(&PATROL[*b].distance(cp))).unwrap_or(0);
            }
        }
        // Catching.
        if self.cook.mode == CookMode::Chase {
            let cp = self.cook.pos;
            let alert = self.alert > 0.0;
            let mut victim = None;
            for (i, p) in self.players.iter().enumerate() {
                if !p.alive || !p.connected || p.chained {
                    continue;
                }
                let d = cp.distance(p.pos);
                let hidden = p.hidden.is_some();
                if (!hidden && d < 0.95) || (hidden && alert && d < 1.5) {
                    victim = Some(i);
                    break;
                }
            }
            if let Some(i) = victim {
                self.die_player(i);
            }
        }
    }

    pub fn note(&self, i: usize) -> (&'static str, &'static str) {
        NOTES[i]
    }
}
