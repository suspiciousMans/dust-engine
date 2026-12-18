//! The whole game with no window: the level, the player, Harrow the cook,
//! the nightly guest, skin, notes and endings. The tests drive this.

use dust_engine::glam::{Vec2, Vec3};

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

#[derive(Clone, Copy, Debug)]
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

fn solids() -> Vec<Aabb> {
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Victim {
    Hanging,
    Lowering,
    Boiled,
    Freed,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    /// Night title card (seconds shown).
    Card(f32),
    Play,
    /// Night five: you are on the hook. Presses so far.
    Chained(u32),
    Reading(usize),
    /// Caught: seconds until the night restarts.
    Dead(f32),
    Ending(usize),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CookMode {
    Patrol,
    Investigate,
    Chase,
    Search,
    Watch,
    Rest,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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
}

#[derive(Clone)]
pub struct Cook {
    pub pos: Vec2,
    pub yaw: f32,
    pub mode: CookMode,
    pub target: Vec2,
    pub wp: usize,
    pub timer: f32,
    pub found_t: f32,
    pub stride: f32,
}

#[derive(Default, Clone, Copy)]
pub struct SimInput {
    pub mv: (f32, f32),
    pub look: (f32, f32),
    pub run: bool,
    pub crouch: bool,
    pub act: bool,
    pub free: bool,
}

#[derive(Clone)]
pub struct Sim {
    pub phase: Phase,
    pub night: usize,
    pub time: f32,
    pub night_t: f32,
    pub pos: Vec2,
    pub eye: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub bob: f32,
    pub stamina: f32,
    pub skin: f32,
    pub hidden: Option<usize>,
    pub has_key: bool,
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
    pub heat: f32,
    pub dread: f32,
    pub pain: f32,
    pub say: Option<(String, f32)>,
    pub events: Vec<Event>,
    pub noise: f32,
    pub self_lower: f32,
    pub flash: f32,
    pub ending_key: Option<&'static str>,
    solids: Vec<Aabb>,
    step_acc: f32,
}

impl Sim {
    pub fn new() -> Self {
        let cook = Cook { pos: Vec2::new(-3.0, -9.0), yaw: 0.0, mode: CookMode::Patrol, target: PATROL[0], wp: 0, timer: 0.0, found_t: 0.0, stride: 0.0 };
        Self {
            phase: Phase::Card(0.0),
            night: 0,
            time: 0.0,
            night_t: 0.0,
            pos: START,
            eye: 1.62,
            yaw: 0.0,
            pitch: -0.05,
            bob: 0.0,
            stamina: 1.0,
            skin: 0.0,
            hidden: None,
            has_key: false,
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
            heat: 0.0,
            dread: 0.15,
            pain: 0.0,
            say: None,
            events: Vec::new(),
            noise: 0.0,
            self_lower: 0.0,
            flash: 0.0,
            ending_key: None,
            solids: solids(),
            step_acc: 0.0,
        }
    }

    pub fn new_game(&mut self) {
        let en = self.cook_enabled;
        *self = Self::new();
        self.cook_enabled = en;
        self.start_night(0);
    }

    pub fn notes_found(&self) -> usize {
        self.notes.iter().filter(|n| **n).count()
    }

    pub fn start_night(&mut self, n: usize) {
        self.night = n.min(4);
        self.phase = Phase::Card(0.0);
        self.reset_night();
        self.events.push(Event::NightStart);
    }

    /// Puts the level back to the start of the current night.
    pub fn reset_night(&mut self) {
        self.pos = START;
        self.yaw = 0.0;
        self.pitch = -0.05;
        self.hidden = None;
        self.has_key = false;
        self.key_taken = false;
        self.key_locker = (self.night * 3 + 1) % lockers().len();
        self.victim = Victim::Hanging;
        self.lowered = 0.0;
        self.pressure = 0.0;
        self.dawn = None;
        self.night_t = 0.0;
        self.alert = 0.0;
        self.self_lower = 0.0;
        self.note_here = self.notes;
        self.cook = Cook { pos: Vec2::new(-3.0, -9.0), yaw: 1.0, mode: CookMode::Patrol, target: PATROL[6], wp: 6, timer: 0.0, found_t: 0.0, stride: 0.0 };
        self.skin *= 0.5;
        self.stamina = 1.0;
        self.say = None;
    }

    fn say_line(&mut self, s: &str, secs: f32) {
        self.say = Some((s.to_string(), secs));
    }

    pub fn speed_scale(&self) -> f32 {
        1.0 + 0.08 * self.night as f32
    }

    /// Seconds until Harrow does it himself.
    pub fn boil_time(&self) -> f32 {
        150.0 - 12.0 * self.night as f32
    }

    pub fn eye_pos(&self) -> Vec3 {
        match self.phase {
            Phase::Chained(_) => Vec3::new(CAULDRON.x, 3.0 - self.self_lower * 1.7, CAULDRON.y),
            _ => Vec3::new(self.pos.x, if self.hidden.is_some() { 1.4 } else { self.eye + self.bob.sin() * 0.025 }, self.pos.y),
        }
    }

    pub fn step(&mut self, inp: &SimInput, dt: f32) {
        self.time += dt;
        self.events.clear();
        if let Some((_, t)) = self.say.as_mut() {
            *t -= dt;
        }
        if self.say.as_ref().map_or(false, |s| s.1 <= 0.0) {
            self.say = None;
        }
        match self.phase {
            Phase::Card(t) => {
                self.phase = Phase::Card(t + dt);
                if self.night == 4 && t == 0.0 {
                    // handled when the card ends
                }
                if inp.act && t > 0.8 {
                    self.begin_play();
                }
            }
            Phase::Reading(_) => {
                if inp.act {
                    self.phase = Phase::Play;
                }
            }
            Phase::Dead(t) => {
                self.pain = 1.0;
                if t >= 4.0 {
                    self.deaths += 1;
                    self.reset_night();
                    self.phase = Phase::Card(0.0);
                } else {
                    self.phase = Phase::Dead(t + dt);
                }
            }
            Phase::Ending(_) => {}
            Phase::Chained(n) => self.step_chained(inp, dt, n),
            Phase::Play => self.step_play(inp, dt),
        }
        self.flash = (self.flash - dt).max(0.0);
        self.pain = (self.pain - dt * 1.6).max(0.0);
    }

    fn begin_play(&mut self) {
        self.phase = if self.night == 4 { Phase::Chained(0) } else { Phase::Play };
        if self.night == 4 {
            self.say_line("The chain bites. Pull. Pull. [E] to struggle.", 6.0);
        } else {
            let n = &NIGHTS[self.night];
            self.say_line(&format!("{}. {}", n.victim, n.tag), 7.0);
        }
    }

    fn step_chained(&mut self, inp: &SimInput, dt: f32, presses: u32) {
        self.heat = 0.6 + self.self_lower * 0.4;
        self.dread = 0.8;
        self.self_lower += dt * 0.035;
        self.skin = (self.skin + dt * 0.03 * (1.0 + self.self_lower * 3.0)).min(0.9);
        let mut p = presses;
        if inp.act {
            p += 1;
            self.self_lower = (self.self_lower - 0.09).max(0.0);
            self.events.push(Event::Click);
        }
        self.look(inp);
        if p >= 10 {
            self.pos = Vec2::new(3.2, 1.8);
            self.yaw = 0.9;
            self.pitch = -0.1;
            self.phase = Phase::Play;
            self.victim = Victim::Freed;
            self.lowered = 0.0;
            self.cook.pos = Vec2::new(-3.0, 3.0);
            self.cook.mode = CookMode::Chase;
            self.alert = 30.0;
            self.say_line("The chain gives. Everything that happened here was practice. Choose: the apron, the wheel, or the door.", 9.0);
        } else if self.self_lower >= 1.0 {
            self.die();
        } else {
            self.phase = Phase::Chained(p);
        }
    }

    fn look(&mut self, inp: &SimInput) {
        self.yaw -= inp.look.0;
        self.pitch = (self.pitch - inp.look.1).clamp(-1.4, 1.4);
    }

    pub fn die(&mut self) {
        self.phase = Phase::Dead(0.0);
        self.events.push(Event::Caught);
        self.events.push(Event::Scream);
    }

    pub fn prompt(&self) -> Option<String> {
        if self.phase != Phase::Play {
            return None;
        }
        if let Some(_) = self.hidden {
            return Some("[E] climb out".into());
        }
        let p = self.pos;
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
        for (i, l) in lockers().iter().enumerate() {
            if p.distance(*l) < 1.5 {
                return Some(if self.key_locker == i && !self.key_taken && self.night < 4 { "[E] open the locker".into() } else { "[E] hide".into() });
            }
        }
        if self.night < 4 && self.victim == Victim::Hanging && p.distance(CAULDRON) < CAULDRON_R + 1.6 {
            return Some(if self.has_key { "[E] lower the guest    [F] unlock the shackles".into() } else { "[E] lower the guest    [F] shackles (key needed)".into() });
        }
        None
    }

    fn step_play(&mut self, inp: &SimInput, dt: f32) {
        self.night_t += dt;
        self.look(inp);
        // Movement.
        if self.hidden.is_none() {
            let fwd = Vec2::new(-self.yaw.sin(), -self.yaw.cos());
            let right = Vec2::new(-fwd.y, fwd.x);
            let wish = fwd * inp.mv.1 + right * inp.mv.0;
            let w = wish.length().min(1.0);
            let running = inp.run && self.stamina > 0.05 && !inp.crouch && w > 0.1;
            self.eye += ((if inp.crouch { 1.05 } else { 1.62 }) - self.eye) * (dt * 8.0).min(1.0);
            let speed = if inp.crouch { 1.1 } else if running { 3.6 } else { 2.2 };
            if running {
                self.stamina = (self.stamina - dt * 0.25).max(0.0);
            } else {
                self.stamina = (self.stamina + dt * 0.18).min(1.0);
            }
            let np = self.pos + wish.normalize_or_zero() * w * speed * dt;
            self.pos = resolve(np, PLAYER_R, &self.solids);
            self.noise = if w < 0.1 { 0.0 } else if inp.crouch { 1.2 } else if running { 9.0 } else { 3.6 };
            if w > 0.1 {
                self.bob += dt * if running { 10.0 } else { 7.0 };
                self.step_acc += dt * speed;
                if self.step_acc > 1.5 {
                    self.step_acc = 0.0;
                    self.events.push(Event::Step);
                }
            }
        } else {
            self.noise = 0.0;
        }
        // Hazards: steam jets and the cauldron's breath.
        let mut hot = 0.0f32;
        for (i, j) in jets().iter().enumerate() {
            if jet_on(i, self.time) && self.pos.distance(*j) < 1.4 {
                hot += 0.4;
                self.pain = self.pain.max(0.35);
            }
        }
        if self.victim == Victim::Lowering {
            let d = self.pos.distance(CAULDRON);
            if d < 3.0 {
                hot += 0.012;
            }
        }
        let near = (1.0 - (self.pos.distance(CAULDRON) - CAULDRON_R) / 5.0).clamp(0.0, 1.0);
        let jet_near = jets().iter().map(|j| 1.0 - (self.pos.distance(*j) / 4.0).clamp(0.0, 1.0)).fold(0.0, f32::max);
        self.heat = (near * 0.7 + jet_near * 0.6).min(1.0);
        self.dread = (0.15 + near * 0.3 + self.skin * 0.4 + if self.cook.mode == CookMode::Chase { 0.35 } else { 0.0 } + self.lowered * 0.3).min(1.0);
        if room_at(self.pos) == 1 {
            self.skin = (self.skin - dt * 0.015).max(0.0);
        }
        self.skin += hot * dt;
        if self.skin >= 1.0 {
            self.skin = 1.0;
            self.die();
            return;
        }
        // Interaction.
        if inp.act {
            self.interact();
        }
        if inp.free {
            self.try_free();
        }
        // The guest.
        self.update_victim(dt);
        // Harrow.
        if self.cook_enabled {
            self.update_cook(dt);
        }
        // Night end.
        if let Some(t) = self.dawn.as_mut() {
            *t -= dt;
            if *t <= 0.0 && self.night < 4 {
                let n = self.night + 1;
                self.start_night(n);
            }
        }
    }

    fn interact(&mut self) {
        if let Some(i) = self.hidden {
            self.hidden = None;
            self.pos = lockers()[i] + Vec2::new(0.0, if lockers()[i].y > 0.0 { -1.1 } else { 1.1 });
            if lockers()[i].x < -12.0 {
                self.pos = lockers()[i] + Vec2::new(1.1, 0.0);
            }
            self.events.push(Event::Locker);
            return;
        }
        let p = self.pos;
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
        for (i, s) in note_spots().iter().enumerate() {
            if !self.note_here[i] && p.distance(*s) < 1.4 {
                self.note_here[i] = true;
                self.notes[i] = true;
                self.phase = Phase::Reading(i);
                self.events.push(Event::Note);
                return;
            }
        }
        for (i, l) in lockers().iter().enumerate() {
            if p.distance(*l) < 1.5 {
                if self.key_locker == i && !self.key_taken && self.night < 4 {
                    self.key_taken = true;
                    self.has_key = true;
                    self.events.push(Event::Pickup);
                    self.say_line("A shackle key, wet and warm. It is the right size.", 4.0);
                } else {
                    self.hidden = Some(i);
                    self.pos = *l;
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

    fn try_free(&mut self) {
        if self.night < 4 && self.victim == Victim::Hanging && self.pos.distance(CAULDRON) < CAULDRON_R + 1.6 {
            if self.has_key {
                self.victim = Victim::Freed;
                self.mercy += 1;
                self.has_key = false;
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
                    if self.idle as usize + self.obey as usize + self.mercy as usize > 0 && !l.is_empty() {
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
        self.ending_key = Some(crate::story::ENDINGS[ending].key);
        self.events.push(Event::Ending);
    }

    fn update_cook(&mut self, dt: f32) {
        let scale = self.speed_scale();
        let player_pos = self.pos;
        let hidden = self.hidden.is_some();
        let dist = self.cook.pos.distance(player_pos);
        let fwd = Vec2::new(-self.cook.yaw.sin(), -self.cook.yaw.cos());
        let to = (player_pos - self.cook.pos).normalize_or_zero();
        let in_view = fwd.dot(to) > 0.1 || dist < 2.2;
        let sees = !hidden && dist < 10.5 && in_view && los(self.cook.pos, player_pos, &self.solids);
        if self.alert > 0.0 {
            self.alert -= dt;
        }
        let was = self.cook.mode;
        if sees && !matches!(self.cook.mode, CookMode::Watch) {
            self.cook.mode = CookMode::Chase;
            self.cook.target = player_pos;
            self.cook.timer = 0.0;
            if was != CookMode::Chase {
                self.events.push(Event::Spotted);
            }
        } else if self.noise > dist && dist < 12.0 && matches!(self.cook.mode, CookMode::Patrol | CookMode::Search | CookMode::Rest) {
            self.cook.mode = CookMode::Investigate;
            self.cook.target = player_pos;
        }
        if self.alert > 0.0 && matches!(self.cook.mode, CookMode::Patrol | CookMode::Search | CookMode::Investigate | CookMode::Rest) {
            self.cook.mode = CookMode::Chase;
        }
        let c = &mut self.cook;
        let (speed, goal) = match c.mode {
            CookMode::Patrol => (1.3 * scale, PATROL[c.wp]),
            CookMode::Investigate => (1.8 * scale, c.target),
            CookMode::Chase => {
                if self.alert > 0.0 || sees {
                    c.target = player_pos;
                }
                (3.0 * scale, c.target)
            }
            CookMode::Search => (0.0, c.pos),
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
                CookMode::Investigate => {
                    c.mode = CookMode::Search;
                    c.timer = 0.0;
                }
                CookMode::Chase => {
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
            if let Some(h) = self.hidden {
                if c.pos.distance(lockers()[h]) < 2.6 {
                    c.found_t += dt;
                    if c.found_t > 3.0 {
                        self.cook.mode = CookMode::Chase;
                        self.hidden = None;
                        self.die();
                        return;
                    }
                }
            }
            if c.timer > 6.0 {
                c.mode = CookMode::Patrol;
                // Resume at the nearest waypoint.
                c.wp = (0..PATROL.len()).min_by(|a, b| PATROL[*a].distance(c.pos).total_cmp(&PATROL[*b].distance(c.pos))).unwrap_or(0);
            }
        }
        if c.mode == CookMode::Chase && ((!hidden && dist < 0.95) || (hidden && self.alert > 0.0 && dist < 1.5)) {
            self.die();
        }
    }

    pub fn note(&self, i: usize) -> (&'static str, &'static str) {
        NOTES[i]
    }
}
