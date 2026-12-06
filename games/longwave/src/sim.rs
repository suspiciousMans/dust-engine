//! The whole game with no window attached: a body that hangs from two hands,
//! weather that wants it off the steel, a lanyard, static, falls, landings,
//! repairs, the radio and the ending. Tests and the bot drive this directly.

use std::collections::VecDeque;
use std::sync::{Arc, OnceLock};

use dust_engine::dialogue::{Flags, Runner, Stage, VoterInput};
use dust_engine::glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::story::Story;
use crate::tasks::{Ctx, Task};
use crate::world::*;

pub const STAND_H: f32 = 1.42;
pub const EYE_UP: f32 = 0.28;
pub const MAX_STRENGTH: f32 = 100.0;

pub fn shared_world() -> Arc<World> {
    static W: OnceLock<Arc<World>> = OnceLock::new();
    W.get_or_init(|| Arc::new(World::build())).clone()
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    /// Walk: x right, y forward.
    pub mv: Vec2,
    /// Look deltas this frame, radians (x right, y up).
    pub look: Vec2,
    /// Left stick as a steady push (tasks use it like a mouse).
    pub stick: Vec2,
    pub l: bool,
    pub r: bool,
    pub l_held: bool,
    pub r_held: bool,
    pub brace: bool,
    pub use_: bool,
    pub use_held: bool,
    pub clip: bool,
    pub release: bool,
    pub mantle: bool,
    pub sprint: bool,
    pub lamp: bool,
    pub radio: bool,
    pub confirm: bool,
    pub nav: i32,
    /// up, down, left, right edges.
    pub dirs: [bool; 4],
    pub back: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum HandState {
    Free,
    Reach { from: Vec3, hold: usize, t: f32 },
    Grip(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct Hand {
    pub state: HandState,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Stand,
    Climb,
    Hang,
    Fall,
    Mantle,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Play,
    Ending,
    Finished,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Grab(Kind),
    Reach,
    Snap,
    Clip,
    Unclip,
    Step(bool),
    GustWarn,
    GustPeak,
    Thunder(f32),
    StrikeWarn,
    Strike { safe: bool },
    Jolt,
    Land { hard: bool },
    Black,
    Wake,
    TaskStart(u8),
    TaskDone(u8),
    TaskTick,
    TaskTone(u8),
    Shock,
    TapeGot(u8),
    LogRead(u8),
    Landing(usize),
    Blip,
    Choice,
    SceneStart,
    RadioLine(String),
    Mantle,
    Rest,
    Lamp(bool),
    EndingStart,
    Hint(String),
    Weak,
}

#[derive(Clone, Copy, Debug)]
pub struct Weather {
    pub gust: f32,
    pub wind: f32,
    pub rain: f32,
    pub storm: f32,
    pub eye: f32,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 0..1 how hard the storm is at height `y`.
pub fn storm_at(y: f32) -> f32 {
    0.25 + 0.75 * smooth(0.0, 250.0, y)
}
/// 0..1 how far inside the calm eye.
pub fn eye_at(y: f32) -> f32 {
    smooth(262.0, 292.0, y)
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Save {
    pub landing: usize,
    pub tasks_done: usize,
    pub tapes: u16,
    pub logs: u16,
    pub falls: u32,
    pub sparks: u32,
    pub flags: Flags,
    pub scenes_seen: Vec<String>,
    pub max_y: f32,
    pub clock: f32,
    pub tut_done: bool,
    pub ending: Option<usize>,
    pub endings_seen: Vec<String>,
    pub broken: Vec<usize>,
    pub play_time: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Guide {
    pub step: usize,
    pub t: f32,
    pub look: f32,
    pub walked: f32,
    pub skipped: bool,
}

pub struct Sim {
    pub world: Arc<World>,
    pub story: Arc<Story>,
    pub time: f32,
    pub play_time: f32,
    pub phase: Phase,
    pub phase_t: f32,
    // body
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub mode: Mode,
    pub hands: [Hand; 2],
    pub on_deck: Option<usize>,
    pub fall_start: f32,
    pub mantle_t: f32,
    pub mantle_to: Vec3,
    pub mantle_from: Vec3,
    pub walk_t: f32,
    pub sway: Vec3,
    // resources
    pub strength: f32,
    pub chill: f32,
    pub hurt: f32,
    pub charge: f32,
    pub strike_t: f32,
    pub strike_cool: f32,
    pub stun: f32,
    pub clip: Option<usize>,
    pub unclip_cd: f32,
    pub bracing: bool,
    pub brace_t: f32,
    pub hang_t: f32,
    pub broken: Vec<bool>,
    pub loose_t: [f32; 2],
    pub weak_t: f32,
    pub lamp_on: bool,
    pub black: f32,
    // weather
    pub gust: f32,
    gust_in: f32,
    gust_t: f32,
    gust_peaked: bool,
    pub flash: f32,
    thunder_in: Vec<f32>,
    next_flash: f32,
    // progress
    pub landing: usize,
    pub tasks_done: usize,
    pub tapes: u16,
    pub logs: u16,
    pub falls: u32,
    pub sparks: u32,
    pub flags: Flags,
    pub scenes_seen: Vec<String>,
    pub max_y: f32,
    pub clock: f32,
    pub endings_seen: Vec<String>,
    pub ending: Option<usize>,
    // interaction
    pub task: Option<Task>,
    pub dlg: Option<Runner>,
    pub queue: VecDeque<String>,
    dlg_auto: f32,
    dlg_last: String,
    pub last_scene: Option<usize>,
    pub hint_line: Option<(String, f32)>,
    pub guide: Guide,
    pub tut_done: bool,
    pub events: Vec<Event>,
    pub stood_ticks: f32,
    pub taut: bool,
    pub step_acc: f32,
    pub thanks: f32,
    pub idle_t: f32,
}

fn hash1(n: u32) -> f32 {
    let mut x = n.wrapping_mul(0x9E3779B1);
    x ^= x >> 15;
    x = x.wrapping_mul(0x85EBCA6B);
    x ^= x >> 13;
    (x & 0xFFFF) as f32 / 65535.0
}

impl Sim {
    pub fn new(story: Arc<Story>) -> Self {
        let world = shared_world();
        let n = world.holds.len();
        let start = world.start;
        let mut s = Sim {
            world,
            story,
            time: 0.0,
            play_time: 0.0,
            phase: Phase::Play,
            phase_t: 0.0,
            pos: start + Vec3::Y * STAND_H,
            vel: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            mode: Mode::Stand,
            hands: [Hand { state: HandState::Free }; 2],
            on_deck: None,
            fall_start: 0.0,
            mantle_t: 0.0,
            mantle_to: Vec3::ZERO,
            mantle_from: Vec3::ZERO,
            walk_t: 0.0,
            sway: Vec3::ZERO,
            strength: MAX_STRENGTH,
            chill: 0.0,
            hurt: 0.0,
            charge: 0.0,
            strike_t: 0.0,
            strike_cool: 20.0,
            stun: 0.0,
            clip: None,
            unclip_cd: 0.0,
            bracing: false,
            brace_t: 0.0,
            hang_t: 0.0,
            broken: vec![false; n],
            loose_t: [0.0; 2],
            weak_t: 0.0,
            lamp_on: true,
            black: 0.0,
            gust: 0.0,
            gust_in: 14.0,
            gust_t: -1.0,
            gust_peaked: false,
            flash: 0.0,
            thunder_in: Vec::new(),
            next_flash: 6.0,
            landing: 0,
            tasks_done: 0,
            tapes: 0,
            logs: 0,
            falls: 0,
            sparks: 0,
            flags: Flags::default(),
            scenes_seen: Vec::new(),
            max_y: 0.0,
            clock: 21.0 * 60.0 + 50.0,
            endings_seen: Vec::new(),
            ending: None,
            task: None,
            dlg: None,
            queue: VecDeque::new(),
            dlg_auto: 0.0,
            dlg_last: String::new(),
            last_scene: None,
            hint_line: None,
            guide: Guide::default(),
            tut_done: false,
            events: Vec::new(),
            stood_ticks: 0.0,
            taut: false,
            step_acc: 0.0,
            thanks: 0.0,
            idle_t: 0.0,
        };
        s.yaw = std::f32::consts::FRAC_PI_2; // facing +z, out of the hut door
        s
    }

    /// Start (or restart) a night from the hut.
    pub fn begin(&mut self) {
        self.trigger("start");
    }

    // ----- small queries -------------------------------------------------

    pub fn eye(&self) -> Vec3 {
        self.pos + Vec3::Y * EYE_UP + self.sway
    }

    pub fn forward(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(cy * cp, sp, sy * cp)
    }

    pub fn right(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        Vec3::new(-sy, 0.0, cy)
    }

    pub fn shoulder(&self) -> Vec3 {
        self.pos + Vec3::Y * 0.12
    }

    pub fn cap(&self) -> f32 {
        MAX_STRENGTH * (1.0 - 0.4 * self.chill) * (1.0 - 0.3 * self.hurt)
    }

    pub fn hands_n(&self) -> usize {
        self.hands.iter().filter(|h| matches!(h.state, HandState::Grip(_))).count()
    }

    pub fn weather(&self) -> Weather {
        let y = self.pos.y;
        let eye = eye_at(y);
        let storm = storm_at(y);
        Weather { gust: self.gust, wind: storm * (1.0 - 0.93 * eye), rain: storm * (1.0 - eye), storm, eye }
    }

    pub fn story_time(&self) -> (u32, u32) {
        let m = self.clock as u32 % (24 * 60);
        (m / 60, m % 60)
    }

    pub fn flag(&self, n: &str) -> i32 {
        self.flags.get(n)
    }

    pub fn hold_active(&self, i: usize) -> bool {
        !self.broken[i] && self.world.holds[i].pos.y <= World::gate_y(self.tasks_done)
    }

    pub fn hold_pos(&self, i: usize) -> Vec3 {
        let w = self.weather();
        hold_pos(&self.world.holds[i], self.time, w.wind)
    }

    pub fn clip_pos(&self) -> Option<Vec3> {
        self.clip.map(|i| self.world.holds[i].pos)
    }

    pub fn is_safe_place(&self) -> bool {
        // Decks and shelters: nothing to fear.
        self.mode == Mode::Stand
    }

    pub fn tapes_count(&self) -> u32 {
        self.tapes.count_ones()
    }

    pub fn has_tape(&self, n: u8) -> bool {
        self.tapes & (1 << n) != 0
    }

    pub fn in_shelter(&self) -> bool {
        self.mode == Mode::Stand && self.world.in_shelter(self.pos)
    }

    fn event(&mut self, e: Event) {
        self.events.push(e);
    }

    // ----- reach ---------------------------------------------------------

    /// The hold the cursor is on, if any is in reach.
    pub fn aim_hold(&self) -> Option<usize> {
        let s = self.shoulder();
        let f = self.forward();
        let mut best: Option<(f32, usize)> = None;
        for i in self.world.holds_near(s, REACH) {
            if !self.hold_active(i) {
                continue;
            }
            // Not the hold the other hand has, nor one a hand is already heading for.
            if self.hands.iter().any(|h| match h.state {
                HandState::Grip(g) => g == i,
                HandState::Reach { hold, .. } => hold == i,
                _ => false,
            }) {
                continue;
            }
            let p = self.hold_pos(i);
            let d = p - s;
            let dist = d.length();
            if !(0.15..=REACH).contains(&dist) {
                continue;
            }
            let cosa = d.dot(f) / dist.max(1e-3);
            if cosa < 0.93 {
                continue;
            }
            if !self.lanyard_allows(p) {
                continue;
            }
            let score = (1.0 - cosa) * 40.0 + dist * 0.02;
            if best.map_or(true, |b| score < b.0) {
                best = Some((score, i));
            }
        }
        best.map(|b| b.1)
    }

    fn lanyard_allows(&self, p: Vec3) -> bool {
        match self.clip_pos() {
            Some(a) => p.y <= a.y + LANYARD + 0.4 && p.distance(a) <= LANYARD + 1.6,
            None => true,
        }
    }

    /// A hold is in reach but the lanyard is too short for it.
    pub fn aim_blocked_by_lanyard(&self) -> bool {
        let Some(a) = self.clip_pos() else { return false };
        let s = self.shoulder();
        let f = self.forward();
        for i in self.world.holds_near(s, REACH) {
            if !self.hold_active(i) {
                continue;
            }
            let p = self.hold_pos(i);
            let d = p - s;
            let dist = d.length();
            if dist > 0.15 && dist <= REACH && d.dot(f) / dist > 0.93 && !(p.y <= a.y + LANYARD + 0.4 && p.distance(a) <= LANYARD + 1.6) {
                return true;
            }
        }
        false
    }

    pub fn hand_pos(&self, h: usize) -> Vec3 {
        match self.hands[h].state {
            HandState::Grip(i) => self.hold_pos(i),
            HandState::Reach { from, hold, t } => from.lerp(self.hold_pos(hold), (t / REACH_T).clamp(0.0, 1.0)),
            HandState::Free => {
                let side = if h == 0 { -1.0 } else { 1.0 };
                let e = self.eye();
                let mut f = self.forward();
                f.y = f.y.clamp(-0.4, 0.4);
                e + self.right() * (0.3 * side) + f.normalize_or_zero() * 0.5 - Vec3::Y * 0.38
            }
        }
    }

    fn start_reach(&mut self, h: usize) {
        if self.stun > 0.0 || self.black > 0.0 {
            return;
        }
        if matches!(self.hands[h].state, HandState::Reach { .. }) {
            return;
        }
        if let Some(i) = self.aim_hold() {
            let from = self.hand_pos(h);
            self.hands[h].state = HandState::Reach { from, hold: i, t: 0.0 };
            self.strength = (self.strength - 0.5).max(0.0);
            self.event(Event::Reach);
        } else if matches!(self.hands[h].state, HandState::Grip(_)) {
            // Let go, but never into thin air.
            let other = 1 - h;
            if matches!(self.hands[other].state, HandState::Grip(_)) || self.clip.is_some() {
                self.hands[h].state = HandState::Free;
            }
        }
    }

    // ----- dialogue / radio ----------------------------------------------

    pub fn seen(&self, id: &str) -> bool {
        self.scenes_seen.iter().any(|s| s == id)
    }

    /// Ask for the radio scene `when`; it plays now or as soon as it can.
    pub fn trigger(&mut self, when: &str) {
        if self.story.dlg.find_scene(when, &self.flags, &self.scenes_seen, |_| true).is_some() {
            self.queue.push_back(when.to_string());
        }
    }

    fn start_queued(&mut self) {
        if self.dlg.is_some() {
            return;
        }
        let n = self.queue.len();
        for _ in 0..n {
            let Some(when) = self.queue.pop_front() else { return };
            let Some(idx) = self.story.dlg.find_scene(&when, &self.flags, &self.scenes_seen, |_| true) else { continue };
            let has_choices = !self.story.dlg.scenes[idx].choices.is_empty();
            if has_choices && !(self.mode == Mode::Stand && self.task.is_none()) {
                self.queue.push_back(when);
                continue;
            }
            let id = self.story.dlg.scenes[idx].id.clone();
            self.scenes_seen.push(id);
            self.dlg = Some(Runner::start(idx));
            self.dlg_auto = 0.0;
            self.dlg_last.clear();
            self.last_scene = Some(idx);
            self.event(Event::SceneStart);
            return;
        }
    }

    fn update_dialogue(&mut self, dt: f32, inp: &Input) {
        self.start_queued();
        let Some(mut d) = self.dlg.take() else { return };
        let story = self.story.clone();
        let view = d.view(&story.dlg, 1);
        if view.text != self.dlg_last && view.visible == 0 || view.text != self.dlg_last {
            self.dlg_last = view.text.clone();
            self.events.push(Event::RadioLine(view.speaker.clone()));
        }
        let mut confirm = inp.confirm;
        let nav = inp.nav;
        if view.choices.is_empty() {
            if view.line_done {
                self.dlg_auto += dt;
                if self.dlg_auto > 1.5 + view.text.chars().count() as f32 * 0.022 {
                    confirm = true;
                }
            } else {
                self.dlg_auto = 0.0;
            }
        } else {
            self.dlg_auto = 0.0;
        }
        if confirm {
            self.dlg_auto = 0.0;
        }
        let (finished, evs) = d.update(dt, &story.dlg, &mut self.flags, &[VoterInput { confirm, nav }]);
        for e in evs {
            match e {
                dust_engine::dialogue::DialogueEvent::Blip => self.events.push(Event::Blip),
                dust_engine::dialogue::DialogueEvent::Choice { .. } => self.events.push(Event::Choice),
                _ => {}
            }
        }
        if finished {
            let scene = d.scene();
            self.finish_scene(scene);
        } else {
            self.dlg = Some(d);
        }
    }

    fn finish_scene(&mut self, scene: usize) {
        self.dlg = None;
        let when = self.story.dlg.scenes[scene].when.clone();
        if when == "final" || when == "turnback" || self.flag("turn_back") > 0 {
            self.begin_ending();
        }
        if when == "ending_loop" {
            self.phase = Phase::Finished;
        }
    }

    pub fn begin_ending(&mut self) {
        let idx = self.story.dlg.pick_ending(&self.flags);
        self.ending = idx;
        if let Some(i) = idx {
            let id = self.story.dlg.endings[i].id.clone();
            if !self.endings_seen.contains(&id) {
                self.endings_seen.push(id);
            }
        }
        self.phase = Phase::Ending;
        self.phase_t = 0.0;
        self.task = None;
        self.event(Event::EndingStart);
    }

    pub fn say(&mut self, text: &str) {
        self.hint_line = Some((text.to_string(), 6.5));
        self.events.push(Event::Hint(text.to_string()));
    }

    /// Orla's answer when you call Control: what to do next, from where you are.
    pub fn radio_hint(&mut self) -> String {
        let text = if self.strength < 30.0 && self.mode != Mode::Stand {
            "Your grip is going. Two hands on, hold brace, and breathe. It comes back."
        } else if self.charge > 0.75 {
            "Static's building. Clip to a ring and take your hands off the steel when it sings."
        } else if self.mode == Mode::Stand && self.tasks_done == self.landing {
            match self.landing {
                0 => "Breaker panel, back wall of the hut. Hold it down. Then go and find the ladder.",
                1 => "The lamp housing on the deck. Hold your hand steady and let the wind do its worst.",
                2 => "Turnbuckle on the stay. Left hand, right hand, left. Wait out the gusts.",
                3 => "Fuse panel. Read the log on the board before you put your hand in there.",
                4 => "Coax splice. Listen to the tones, then play them back.",
                5 => "The coil. Find the note in your ear and hold it.",
                6 => "Spark gap. Hit it on the peak, three in a row.",
                _ => "Go to the console. You know what it is.",
            }
        } else if self.mode == Mode::Stand {
            "Ladder's on the south face. Clip to a ring as you go, every ring."
        } else if self.clip.is_none() {
            "You're not clipped. There's a yellow ring every six metres. Use them."
        } else {
            "Keep going. One hold at a time. I'm here."
        };
        self.say(text);
        text.to_string()
    }

    // ----- step ------------------------------------------------------------

    pub fn step(&mut self, inp: &Input, dt: f32) {
        let dt = dt.min(0.1);
        self.time += dt;
        if self.phase == Phase::Ending {
            self.phase_t += dt;
            self.update_dialogue(dt, inp);
            self.update_weather(dt);
            return;
        }
        if self.phase == Phase::Finished {
            return;
        }
        self.play_time += dt;
        self.update_weather(dt);
        self.update_dialogue(dt, inp);
        if let Some((_, t)) = self.hint_line.as_mut() {
            *t -= dt;
            if *t <= 0.0 {
                self.hint_line = None;
            }
        }
        if self.black > 0.0 {
            self.black -= dt;
            if self.black <= 0.0 {
                self.wake();
            }
            return;
        }
        // Look.
        self.yaw += inp.look.x;
        self.pitch = (self.pitch + inp.look.y).clamp(-1.45, 1.45);
        if inp.radio && self.dlg.is_none() {
            self.radio_hint();
        }
        if inp.lamp {
            self.lamp_on = !self.lamp_on;
            self.event(Event::Lamp(self.lamp_on));
        }
        self.stun = (self.stun - dt).max(0.0);
        self.unclip_cd = (self.unclip_cd - dt).max(0.0);
        let dialogue_choosing = self.dlg.as_ref().is_some_and(|d| d.stage() == Stage::Choose);
        // A task takes over the controls while you stand at it.
        if self.task.is_some() {
            self.update_task(inp, dt);
        } else if !dialogue_choosing {
            self.bracing = inp.brace;
            match self.mode {
                Mode::Stand => self.update_stand(inp, dt),
                Mode::Mantle => self.update_mantle(dt),
                _ => self.update_air(inp, dt),
            }
            self.update_hands(inp, dt);
            if self.mode != Mode::Stand && self.mode != Mode::Mantle {
                self.update_clip(inp);
            }
            self.interact(inp);
        }
        self.update_resources(inp, dt);
        self.update_static(dt);
        self.update_progress(dt);
        self.keep_out_of_mast();
        self.update_guide(inp, dt);
        // Sway for the camera.
        self.update_sway(dt);
    }

    fn wake(&mut self) {
        // Back on the last landing, standing.
        let l = self.landing;
        let (p, deck) = self.spawn_point(l);
        self.pos = p;
        self.on_deck = deck;
        self.mode = Mode::Stand;
        self.hands = [Hand { state: HandState::Free }; 2];
        self.clip = None;
        self.vel = Vec3::ZERO;
        self.strength = self.strength.max(self.cap() * 0.5);
        self.event(Event::Wake);
        self.trigger(&format!("fall{}", self.falls.min(4)));
    }

    pub fn spawn_point(&self, landing: usize) -> (Vec3, Option<usize>) {
        if landing == 0 {
            return (Vec3::new(0.0, STAND_H, -4.0), None);
        }
        let face = [1usize, 1, 1, 1, 2, 0, 1, 1][landing.min(7)];
        let d = self.world.deck_at_landing(landing).copied().unwrap_or(Deck { y: LANDINGS[landing], r_in: 1.7, r_out: 4.0, landing });
        let r = (d.r_in + 0.8).max(2.3);
        (face_n(face) * r + Vec3::Y * (d.y + STAND_H), self.world.decks.iter().position(|x| x.landing == landing))
    }

    fn update_weather(&mut self, dt: f32) {
        let w = self.weather();
        // Gusts: a rumble, a peak, a fade.
        if self.gust_t < 0.0 {
            self.gust_in -= dt;
            if self.gust_in <= 0.0 && w.eye < 0.6 {
                self.gust_t = 0.0;
                self.gust_peaked = false;
                self.event(Event::GustWarn);
                if self.flag("gust_seen") == 0 {
                    self.flags.set("gust_seen", 1);
                }
            } else if self.gust_in <= 0.0 {
                self.gust_in = 6.0;
            }
        }
        if self.gust_t >= 0.0 {
            self.gust_t += dt;
            let t = self.gust_t;
            let k = w.storm.max(0.35);
            self.gust = if t < 2.0 {
                0.2 * (t / 2.0) * k
            } else if t < 5.0 {
                if !self.gust_peaked {
                    self.gust_peaked = true;
                    self.event(Event::GustPeak);
                }
                k
            } else if t < 6.5 {
                k * (1.0 - (t - 5.0) / 1.5)
            } else {
                self.gust_t = -1.0;
                self.gust_in = 8.0 + hash1((self.time * 10.0) as u32) * 9.0 - w.storm * 3.0;
                0.0
            };
            self.gust *= 1.0 - w.eye;
        } else {
            self.gust = 0.0;
        }
        // Lightning, mostly far away.
        self.flash = (self.flash - dt * 3.0).max(0.0);
        self.next_flash -= dt;
        if self.next_flash <= 0.0 {
            let r = hash1((self.time * 100.0) as u32 ^ 77);
            if w.eye < 0.5 {
                self.flash = 0.7 + 0.3 * r;
                let d = 0.4 + r * 3.0;
                self.thunder_in.push(d);
            }
            self.next_flash = 5.0 + r * 11.0 / (0.4 + w.storm);
        }
        for t in self.thunder_in.iter_mut() {
            *t -= dt;
        }
        let ready: Vec<f32> = self.thunder_in.iter().cloned().filter(|t| *t <= 0.0).collect();
        self.thunder_in.retain(|t| *t > 0.0);
        for _ in ready {
            self.events.push(Event::Thunder(0.5));
        }
    }

    fn update_sway(&mut self, dt: f32) {
        let w = self.weather();
        let zone = self.world.zone_at(self.pos.y).map_or(1.0, |z| z.kind.wind());
        let exposure = if self.mode == Mode::Stand { 0.15 } else { 1.0 };
        let shelter = if self.in_shelter() { 0.0 } else { 1.0 };
        let brace = if self.bracing { 0.3 } else { 1.0 };
        let amp = (self.gust * 0.5 + w.wind * 0.06) * zone * exposure * shelter * brace;
        let wind_dir = dir(rad(215.0));
        let t = self.time;
        let target = wind_dir * amp * (1.0 + 0.3 * (t * 2.3).sin()) + Vec3::Y * (0.02 * (t * 1.7).sin()) * amp;
        self.sway += (target - self.sway) * (dt * 6.0).min(1.0);
    }

    // ----- standing --------------------------------------------------------

    fn floor_y(&self) -> f32 {
        self.on_deck.map_or(0.0, |d| self.world.decks[d].y)
    }

    fn update_stand(&mut self, inp: &Input, dt: f32) {
        let sprint = if inp.sprint { 1.6 } else { 1.0 };
        let speed = 3.0 * sprint;
        let fwd = Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin());
        let right = self.right();
        let mut mv = fwd * inp.mv.y + right * inp.mv.x;
        if mv.length() > 1.0 {
            mv = mv.normalize();
        }
        let before = self.pos;
        let mut p = self.pos + mv * speed * dt;
        // Collisions.
        match self.on_deck {
            None => {
                for b in &self.world.blocks {
                    let pad = 0.35;
                    if p.x > b.min.x - pad && p.x < b.max.x + pad && p.z > b.min.y - pad && p.z < b.max.y + pad {
                        // Push out along the shallowest axis.
                        let dx = (p.x - (b.min.x - pad)).min((b.max.x + pad) - p.x);
                        let dz = (p.z - (b.min.y - pad)).min((b.max.y + pad) - p.z);
                        if dx < dz {
                            p.x = if (p.x - b.min.x).abs() < (p.x - b.max.x).abs() { b.min.x - pad } else { b.max.x + pad };
                        } else {
                            p.z = if (p.z - b.min.y).abs() < (p.z - b.max.y).abs() { b.min.y - pad } else { b.max.y + pad };
                        }
                    }
                }
                let r = Vec2::new(p.x, p.z).length();
                if r < 1.55 {
                    let n = Vec2::new(p.x, p.z).normalize_or_zero();
                    p.x = n.x * 1.55;
                    p.z = n.y * 1.55;
                }
                if r > MOOR_R - 5.0 {
                    let n = Vec2::new(p.x, p.z).normalize_or_zero();
                    p.x = n.x * (MOOR_R - 5.0);
                    p.z = n.y * (MOOR_R - 5.0);
                }
            }
            Some(di) => {
                let d = self.world.decks[di];
                let r = Vec2::new(p.x, p.z).length().max(1e-3);
                let rc = r.clamp(d.r_in + 0.15, d.r_out - 0.45);
                p.x *= rc / r;
                p.z *= rc / r;
            }
        }
        p.y = self.floor_y() + STAND_H;
        self.pos = p;
        let moved = (self.pos - before).length();
        if moved > 0.001 {
            self.step_acc += moved;
            if self.step_acc > 1.9 {
                self.step_acc = 0.0;
                self.event(Event::Step(self.on_deck.is_some()));
            }
        }
        self.stood_ticks += dt;
        self.walk_t += moved;
        // Reaching for the mast from where you stand.
        if self.hands_n() > 0 {
            self.mode = Mode::Climb;
        }
        // Mast shelter regen is in update_resources.
        // Landing arrival.
        if let Some(di) = self.on_deck {
            let l = self.world.decks[di].landing;
            if l > self.landing || (l == self.landing && self.flag(&format!("arrived{l}")) == 0) {
                self.arrive(l);
            }
        }
    }

    fn arrive(&mut self, l: usize) {
        self.landing = self.landing.max(l);
        self.flags.set(&format!("arrived{l}"), 1);
        self.event(Event::Landing(l));
        self.trigger(&format!("land{l}"));
    }

    fn update_mantle(&mut self, dt: f32) {
        self.mantle_t += dt / 0.7;
        let t = self.mantle_t.clamp(0.0, 1.0);
        let e = t * t * (3.0 - 2.0 * t);
        let mut p = self.mantle_from.lerp(self.mantle_to, e);
        // Up first, then over.
        p.y = self.mantle_from.y + (self.mantle_to.y - self.mantle_from.y) * smooth(0.0, 0.6, t);
        self.pos = p;
        if self.mantle_t >= 1.0 {
            self.mode = Mode::Stand;
            self.pos = self.mantle_to;
            self.strength = (self.strength - 4.0).max(0.0);
        }
    }

    // ----- climbing / hanging / falling ----------------------------------------

    fn body_target(&self) -> Option<Vec3> {
        let grips: Vec<usize> = self
            .hands
            .iter()
            .filter_map(|h| if let HandState::Grip(i) = h.state { Some(i) } else { None })
            .collect();
        if grips.is_empty() {
            return None;
        }
        let f = self.world.footing(self.pos.y);
        let mut mid = Vec3::ZERO;
        let mut n = Vec3::ZERO;
        for &i in &grips {
            mid += self.hold_pos(i);
            n += self.world.holds[i].n;
        }
        mid /= grips.len() as f32;
        n = (n / grips.len() as f32).normalize_or_zero();
        let down = if grips.len() == 2 { 0.5 + (1.0 - f) * 0.45 } else { 0.75 + (1.0 - f) * 0.4 };
        Some(mid + n * 0.6 - Vec3::Y * down)
    }

    fn update_air(&mut self, inp: &Input, dt: f32) {
        // Hands decide between climbing, hanging and falling.
        if self.hands_n() > 0 {
            if self.mode != Mode::Climb {
                self.mode = Mode::Climb;
                self.vel = Vec3::ZERO;
            }
            if let Some(t) = self.body_target() {
                let k = (dt * 9.0).min(1.0);
                self.pos += (t - self.pos) * k;
            }
            self.hang_t = 0.0;
            if inp.mantle {
                self.try_mantle();
            }
            // Resting on the deck you climbed to.
            return;
        }
        // No hands on anything.
        if self.mode == Mode::Climb {
            // Standing on a deck/ground right here?
            if let Some(floor) = self.floor_under() {
                if self.pos.y - (floor.0 + STAND_H) < 0.9 {
                    self.on_deck = floor.1;
                    self.mode = Mode::Stand;
                    self.pos.y = floor.0 + STAND_H;
                    self.vel = Vec3::ZERO;
                    return;
                }
            }
            if self.clip.is_some() {
                self.mode = Mode::Hang;
                self.vel = Vec3::ZERO;
            } else {
                self.mode = Mode::Fall;
                self.fall_start = self.pos.y;
                self.vel = Vec3::ZERO;
            }
        }
        match self.mode {
            Mode::Hang => {
                self.hang_t += dt;
                let a = self.world.holds[self.clip.unwrap()].pos;
                let n = self.world.holds[self.clip.unwrap()].n;
                let target = a + n * 0.9 - Vec3::Y * (LANYARD - 0.5);
                let k = (dt * 5.0).min(1.0);
                self.pos += (target - self.pos) * k;
                if inp.mantle {
                    self.try_mantle();
                }
            }
            Mode::Fall => {
                self.vel.y -= 15.0 * dt;
                self.pos += self.vel * dt;
                // The lanyard catches you.
                if let Some(ci) = self.clip {
                    let a = self.world.holds[ci].pos;
                    let d = self.pos - a;
                    if d.length() > LANYARD {
                        let fell = self.fall_start - self.pos.y;
                        self.pos = a + d.normalize() * LANYARD;
                        self.vel = Vec3::ZERO;
                        self.mode = Mode::Hang;
                        self.hang_t = 0.0;
                        self.event(Event::Jolt);
                        let total = fell + (a.y - self.fall_start).max(0.0);
                        if total > 4.0 {
                            self.strength = (self.strength - (total - 4.0) * 6.0).max(0.0);
                            self.hurt = (self.hurt + 0.04 * (total - 4.0)).min(0.6);
                        }
                        return;
                    }
                }
                // Landing on the deck (or the ground) below.
                if let Some((fy, deck)) = self.floor_under() {
                    if self.pos.y <= fy + STAND_H {
                        let dist = self.fall_start - (fy + STAND_H);
                        self.pos.y = fy + STAND_H;
                        self.on_deck = deck;
                        self.vel = Vec3::ZERO;
                        self.hands = [Hand { state: HandState::Free }; 2];
                        self.mode = Mode::Stand;
                        self.falls += 1;
                        self.flags.set("falls", self.falls as i32);
                        self.clip = None;
                        let hard = dist > 9.0;
                        self.event(Event::Land { hard });
                        if hard {
                            self.black = 2.2;
                            self.event(Event::Black);
                        }
                        self.strength = (self.strength - (dist - 2.0).max(0.0) * 3.0).max(0.0);
                        self.hurt = (self.hurt + (dist / 90.0).min(0.2)).min(0.6);
                        if !hard {
                            self.trigger(&format!("fall{}", self.falls.min(4)));
                        }
                        return;
                    }
                }
            }
            _ => {}
        }
    }

    /// The deck or ground a body at this height would land on.
    fn floor_under(&self) -> Option<(f32, Option<usize>)> {
        let y = self.pos.y - STAND_H + 0.6;
        match self.world.deck_below(y) {
            Some(i) => {
                let d = self.world.decks[i];
                // The deck only exists up to the height unlocked; past it you'd never have been.
                Some((d.y, Some(i)))
            }
            None => Some((0.0, None)),
        }
    }

    fn try_mantle(&mut self) {
        // A deck at about body height, within a stride.
        let Some(di) = self.world.decks.iter().position(|d| (self.pos.y - STAND_H * 0.6 - d.y).abs() < 2.4) else { return };
        let d = self.world.decks[di];
        let r = Vec2::new(self.pos.x, self.pos.z).length().max(1e-3);
        let rc = (r + 0.9).clamp(d.r_in + 0.45, d.r_out - 0.5);
        let dirx = Vec2::new(self.pos.x, self.pos.z) / r;
        let to = Vec3::new(dirx.x * rc, d.y + STAND_H, dirx.y * rc);
        self.mantle_from = self.pos;
        self.mantle_to = to;
        self.mantle_t = 0.0;
        self.mode = Mode::Mantle;
        self.clip = None;
        self.hands = [Hand { state: HandState::Free }; 2];
        self.on_deck = Some(di);
        self.event(Event::Mantle);
    }

    fn update_hands(&mut self, inp: &Input, dt: f32) {
        // Presses.
        if inp.release && self.stun <= 0.0 {
            if self.clip.is_some() || self.mode == Mode::Stand {
                self.hands = [Hand { state: HandState::Free }; 2];
            }
        }
        if inp.l {
            self.start_reach(0);
        }
        if inp.r {
            self.start_reach(1);
        }
        // Stun throws the hands off.
        if self.stun > 0.0 {
            self.hands = [Hand { state: HandState::Free }; 2];
        }
        for h in 0..2 {
            match self.hands[h].state {
                HandState::Reach { from, hold, t } => {
                    let t2 = t + dt * if self.chill > 0.6 { 0.8 } else { 1.0 };
                    if !self.hold_active(hold) {
                        self.hands[h].state = HandState::Free;
                    } else if t2 >= REACH_T {
                        self.hands[h].state = HandState::Grip(hold);
                        self.loose_t[h] = 0.0;
                        let k = self.world.holds[hold].kind;
                        self.event(Event::Grab(k));
                        if self.mode == Mode::Stand || self.mode == Mode::Hang {
                            self.mode = Mode::Climb;
                        }
                        self.max_y = self.max_y.max(self.world.holds[hold].pos.y);
                    } else {
                        self.hands[h].state = HandState::Reach { from, hold, t: t2 };
                    }
                }
                HandState::Grip(i) => {
                    if self.broken[i] {
                        self.hands[h].state = HandState::Free;
                        continue;
                    }
                    if self.world.holds[i].loose && self.mode != Mode::Stand {
                        self.loose_t[h] += dt;
                        if self.loose_t[h] > 0.55 {
                            self.broken[i] = true;
                            self.hands[h].state = HandState::Free;
                            self.loose_t[h] = 0.0;
                            self.event(Event::Snap);
                        }
                    }
                }
                HandState::Free => {}
            }
        }
        // A hold gets shut off above the interlock: let go of it.
        for h in 0..2 {
            if let HandState::Grip(i) = self.hands[h].state {
                if !self.hold_active(i) && !self.broken[i] {
                    // Still holding what you were already holding is fine.
                }
            }
        }
    }

    fn update_clip(&mut self, inp: &Input) {
        if !inp.clip || self.unclip_cd > 0.0 {
            return;
        }
        self.unclip_cd = 0.5;
        if self.clip.is_some() {
            self.clip = None;
            self.event(Event::Unclip);
            return;
        }
        // The nearest ring in reach, in front of you.
        let s = self.shoulder();
        let mut best: Option<(f32, usize)> = None;
        for i in self.world.holds_near(s, REACH + 0.4) {
            if self.world.holds[i].kind != Kind::Anchor {
                continue;
            }
            let d = self.world.holds[i].pos.distance(s);
            if d <= REACH + 0.4 && best.map_or(true, |b| d < b.0) {
                best = Some((d, i));
            }
        }
        if let Some((_, i)) = best {
            self.clip = Some(i);
            self.event(Event::Clip);
            if self.flag("clipped_once") == 0 {
                self.flags.set("clipped_once", 1);
            }
        }
    }

    // ----- resources -----------------------------------------------------------

    fn update_resources(&mut self, inp: &Input, dt: f32) {
        let w = self.weather();
        let cap = self.cap();
        let mut regen = 0.0;
        let mut drain = 0.0;
        let sheltered = self.in_shelter();
        match self.mode {
            Mode::Stand | Mode::Mantle => {
                regen = if sheltered { 14.0 } else { 6.0 };
            }
            Mode::Hang => {
                regen = 2.0;
            }
            Mode::Climb => {
                let f = self.world.footing(self.pos.y);
                let n = self.hands_n().max(1) as f32;
                let handload = 1.0 - 0.75 * f;
                let mut r = 2.4 * handload;
                if n < 2.0 {
                    r *= 1.5;
                }
                r *= 1.0 + 0.3 * w.rain;
                let g = self.gust * (if self.bracing { 0.3 } else { 1.0 });
                r *= 1.0 + 1.6 * g;
                if self.bracing && self.hands_n() >= 1 {
                    r *= 0.25;
                    if f > 0.45 && self.hands_n() == 2 {
                        regen = 2.0 + 6.0 * f;
                        self.brace_t += dt;
                    }
                } else {
                    self.brace_t = 0.0;
                }
                drain = r;
            }
            Mode::Fall => {}
        }
        if self.mode != Mode::Climb {
            self.brace_t = 0.0;
        }
        self.strength = (self.strength + (regen - drain) * dt).clamp(0.0, cap);
        // Cold climbs with you; a heater takes it away.
        let exposed = !matches!(self.mode, Mode::Stand) || !sheltered;
        if sheltered {
            self.chill = (self.chill - 0.05 * dt).max(0.0);
            self.hurt = (self.hurt - 0.01 * dt).max(0.0);
        } else if exposed && self.pos.y > 4.0 {
            self.chill = (self.chill + 0.0012 * w.storm * dt).min(1.0);
        }
        // A gust at its peak takes a hand from a tired climber who isn't braced.
        if self.gust > 0.5 && !self.bracing && self.mode == Mode::Climb && self.stun <= 0.0 {
            let tired = self.strength < 35.0 + 25.0 * self.gust;
            if (tired || self.hands_n() == 1) && self.flag("yank_cd") == 0 {
                // One hand is shaken loose; a short cooldown so it isn't instant doom.
                let h = if matches!(self.hands[0].state, HandState::Grip(_)) { 0 } else { 1 };
                self.hands[h].state = HandState::Free;
                self.flags.set("yank_cd", 1);
                self.event(Event::Weak);
            }
        }
        if self.gust < 0.2 {
            self.flags.set("yank_cd", 0);
        }
        // Out of strength: the hands let go one by one.
        if self.mode == Mode::Climb && self.strength <= 0.01 {
            self.weak_t += dt;
            if self.weak_t > 0.9 {
                self.weak_t = 0.0;
                let h = if matches!(self.hands[0].state, HandState::Grip(_)) { 0 } else { 1 };
                self.hands[h].state = HandState::Free;
                self.event(Event::Weak);
            }
        } else {
            self.weak_t = 0.0;
        }
        let _ = inp;
    }

    fn update_static(&mut self, dt: f32) {
        let w = self.weather();
        self.strike_cool = (self.strike_cool - dt).max(0.0);
        let zone_static = self.world.zone_at(self.pos.y).map_or(false, |z| z.kind == ZoneKind::Static);
        let building = self.mode == Mode::Climb
            && self.hands.iter().any(|h| match h.state {
                HandState::Grip(i) => self.world.holds[i].kind != Kind::Insul,
                _ => false,
            });
        if self.strike_t > 0.0 {
            self.strike_t -= dt;
            if self.strike_t <= 0.0 {
                self.do_strike();
            }
            return;
        }
        if building && w.eye < 0.5 && self.strike_cool <= 0.0 {
            let rate = 0.004 + 0.016 * smooth(40.0, 230.0, self.pos.y) + if zone_static { 0.045 } else { 0.0 };
            self.charge += rate * dt * (0.6 + w.storm);
        } else {
            self.charge = (self.charge - 0.06 * dt).max(0.0);
        }
        if self.charge >= 1.0 {
            self.strike_t = 3.0;
            self.event(Event::StrikeWarn);
        }
    }

    pub fn is_strike_safe_now(&self) -> bool {
        self.strike_is_safe()
    }

    fn strike_is_safe(&self) -> bool {
        match self.mode {
            Mode::Stand | Mode::Mantle => true,
            Mode::Hang => self.hands_n() == 0 && self.clip.is_some(),
            Mode::Climb => {
                let mut any = false;
                for h in &self.hands {
                    if let HandState::Grip(i) = h.state {
                        any = true;
                        if self.world.holds[i].kind != Kind::Insul {
                            return false;
                        }
                    }
                }
                any
            }
            Mode::Fall => true,
        }
    }

    fn do_strike(&mut self) {
        let safe = self.strike_is_safe();
        self.charge = 0.05;
        self.strike_cool = 24.0;
        self.flash = 1.0;
        self.thunder_in.push(0.15);
        self.event(Event::Strike { safe });
        if safe {
            self.sparks += 1;
            self.flags.set("sparks", self.sparks as i32);
            self.trigger(&format!("strike{}", self.sparks.min(3)));
        } else {
            self.stun = 2.2;
            self.strength = (self.strength - 35.0).max(0.0);
            self.hurt = (self.hurt + 0.15).min(0.6);
            self.hands = [Hand { state: HandState::Free }; 2];
            self.event(Event::Shock);
            if self.flag("struck_once") == 0 {
                self.flags.set("struck_once", 1);
            }
            self.trigger("struck");
        }
    }

    // ----- progress ----------------------------------------------------------------

    fn update_progress(&mut self, dt: f32) {
        if self.mode != Mode::Stand || self.landing > 0 || self.tasks_done > 0 {
            // The night only moves as you climb.
        }
        let prog = (self.max_y / TOP).clamp(0.0, 1.0);
        let target = 21.0 * 60.0 + 50.0 + prog * (5.0 * 60.0 + 50.0 - 20.0);
        self.clock = self.clock.max(target) ;
        for (k, h) in [(1, 60.0f32), (2, 100.0), (3, 150.0), (4, 195.0), (5, 240.0)] {
            if self.max_y >= h && self.flag(&format!("h{k}")) == 0 {
                self.flags.set(&format!("h{k}"), 1);
                self.trigger(&format!("h{k}"));
            }
        }
        if self.flag("fleet_close") == 0 && prog > 0.5 {
            self.flags.set("fleet_close", 1);
        }
        self.thanks += dt;
        if self.mode == Mode::Stand {
            self.idle_t += dt;
        } else {
            self.idle_t = 0.0;
        }
    }

    fn keep_out_of_mast(&mut self) {
        if self.mode == Mode::Stand || self.mode == Mode::Mantle {
            return;
        }
        let p = Vec2::new(self.pos.x, self.pos.z);
        // Distance outward along each face normal; inside the triangle when all are < APO + margin.
        let m = APO + 0.45;
        let mut worst = (f32::MIN, 0usize);
        for f in 0..3 {
            let n = Vec2::new(face_n(f).x, face_n(f).z);
            let d = p.dot(n);
            if d > worst.0 {
                worst = (d, f);
            }
        }
        if worst.0 < m && self.pos.y < SPIRE {
            let n = face_n(worst.1);
            self.pos.x += n.x * (m - worst.0);
            self.pos.z += n.z * (m - worst.0);
        }
    }

    // ----- interaction ---------------------------------------------------------------

    fn nearest_interact(&self) -> Option<usize> {
        let p = self.pos;
        let climbing = self.mode == Mode::Climb || self.mode == Mode::Hang;
        let mut best: Option<(f32, usize)> = None;
        for (i, it) in self.world.interacts.iter().enumerate() {
            let d = it.pos.distance(p);
            let ok = match it.kind {
                IKind::Tape(2) | IKind::Tape(5) => d <= it.radius && (climbing || self.mode == Mode::Stand),
                _ => self.mode == Mode::Stand && Vec2::new(it.pos.x - p.x, it.pos.z - p.z).length() <= it.radius && (it.pos.y - p.y).abs() < 2.2,
            };
            if ok && best.map_or(true, |b| d < b.0) {
                best = Some((d, i));
            }
        }
        best.map(|b| b.1)
    }

    pub fn prompt(&self) -> Option<(String, Interact)> {
        if self.task.is_some() || self.dlg.is_some() {
            return None;
        }
        let i = self.nearest_interact()?;
        let it = self.world.interacts[i];
        let text = match it.kind {
            IKind::Task(n) => {
                if (n as usize) == self.tasks_done {
                    format!("{}", Task::new(n).name())
                } else if (n as usize) < self.tasks_done {
                    return None;
                } else {
                    return None;
                }
            }
            IKind::Tape(n) => if self.has_tape(n) { "PLAY TAPE AGAIN".into() } else { "TAKE THE TAPE".into() },
            IKind::Log(_) => "READ".into(),
            IKind::Key => {
                if self.tasks_done >= 7 { "THE KEY".into() } else { return None }
            }
            IKind::Heater => return None,
        };
        Some((text, it))
    }

    fn interact(&mut self, inp: &Input) {
        if !inp.use_ || self.dlg.as_ref().is_some_and(|d| d.stage() == Stage::Choose) {
            return;
        }
        let Some(i) = self.nearest_interact() else { return };
        let it = self.world.interacts[i];
        match it.kind {
            IKind::Task(n) => {
                if n as usize == self.tasks_done && self.mode == Mode::Stand {
                    self.task = Some(Task::new(n));
                    self.event(Event::TaskStart(n));
                }
            }
            IKind::Tape(n) => {
                let first = !self.has_tape(n);
                self.tapes |= 1 << n;
                self.event(Event::TapeGot(n));
                if self.dlg.is_none() {
                    self.replay_scene(&format!("tape{n}"));
                }
                if first {
                    self.flags.set("tapes", self.tapes_count() as i32);
                }
            }
            IKind::Log(n) => {
                self.logs |= 1 << n;
                self.event(Event::LogRead(n));
                if self.dlg.is_none() {
                    self.replay_scene(&format!("log{n}"));
                }
            }
            IKind::Key => {
                if self.tasks_done >= 7 && self.dlg.is_none() {
                    self.prepare_final();
                    self.trigger("final");
                }
            }
            IKind::Heater => {}
        }
    }

    /// Play a scene that may already have been seen (tapes and logs can be re-read).
    fn replay_scene(&mut self, when: &str) {
        let story = self.story.clone();
        if let Some(idx) = story.dlg.scenes.iter().position(|s| s.when == when && self.flags.satisfies(&s.requires)) {
            let id = story.dlg.scenes[idx].id.clone();
            if !self.scenes_seen.contains(&id) {
                self.scenes_seen.push(id);
            }
            self.dlg = Some(Runner::start(idx));
            self.dlg_auto = 0.0;
            self.dlg_last.clear();
            self.last_scene = Some(idx);
            self.event(Event::SceneStart);
        }
    }

    /// Flags the last conversation reads.
    pub fn prepare_final(&mut self) {
        let all = self.tapes_count() >= 9;
        let chorus = all && self.flag("tuned_perfect") > 0 && self.flag("trust_orla") + self.flag("bond_teague") >= 3;
        self.flags.set("chorus_ready", chorus as i32);
    }

    fn update_task(&mut self, inp: &Input, dt: f32) {
        let Some(mut task) = self.task.take() else { return };
        let cx = Ctx { gust: self.gust, time: self.time, brace: inp.brace };
        let out = task.update(inp, dt, &cx);
        if out.tick {
            self.event(Event::TaskTick);
        }
        if let Some(t) = out.tone {
            self.event(Event::TaskTone(t));
        }
        if out.shock {
            self.strength = (self.strength - 8.0).max(0.0);
            self.event(Event::Shock);
            self.flags.add("shocks", 1);
        }
        if out.abort {
            return;
        }
        if out.done {
            let n = self.tasks_done as u8;
            if out.perfect {
                self.flags.set("tuned_perfect", 1);
            }
            self.finish_task(n);
            return;
        }
        // Walking away leaves the job.
        self.task = Some(task);
    }

    fn finish_task(&mut self, n: u8) {
        self.tasks_done = n as usize + 1;
        self.flags.set(&format!("task{n}"), 1);
        self.event(Event::TaskDone(n));
        self.trigger(&format!("task{n}"));
        if n == 1 {
            self.flags.set("lamp", 1);
        }
    }

    // ----- tutorial guide ------------------------------------------------------------

    fn update_guide(&mut self, inp: &Input, dt: f32) {
        if self.tut_done || self.guide.skipped {
            return;
        }
        let g = &mut self.guide;
        g.t += dt;
        g.look += inp.look.length();
        let step = g.step;
        let ok = match step {
            0 => g.look > 1.2,
            1 => self.walk_t > 8.0,
            2 => self.tasks_done >= 1,
            3 => self.hands.iter().any(|h| matches!(h.state, HandState::Grip(_))),
            4 => self.hands_n() == 2,
            5 => self.pos.y > 3.5,
            6 => self.brace_t > 1.2,
            7 => self.clip.is_some(),
            8 => self.landing >= 1,
            _ => true,
        };
        if ok {
            let g = &mut self.guide;
            g.step += 1;
            g.t = 0.0;
            if g.step > 8 {
                self.tut_done = true;
            }
        }
    }

    pub fn guide_text(&self, pad: bool) -> Option<String> {
        if self.tut_done || self.guide.skipped || self.dlg.is_some() || self.task.is_some() {
            return None;
        }
        let (kb, gp) = match self.guide.step {
            0 => ("Look around: move the mouse", "Look around: right stick"),
            1 => ("Walk to the breaker panel: W A S D", "Walk to the breaker panel: left stick"),
            2 => ("At the panel, hold E to throw the breaker", "At the panel, hold X to throw the breaker"),
            3 => ("Go to the mast. Aim at a rung, click the LEFT mouse button to reach", "Go to the mast. Aim at a rung, LB or LT reaches with the left hand"),
            4 => ("Now the RIGHT mouse button: your right hand", "Now RB or RT: your right hand"),
            5 => ("Alternate hands, left, right, one rung at a time", "Alternate hands, left, right, one rung at a time"),
            6 => ("Tired? Hold SPACE with both hands on to brace and rest", "Tired? Hold A with both hands on to brace and rest"),
            7 => ("Press C beside a yellow ring to clip your lanyard", "Press Y beside a yellow ring to clip your lanyard"),
            _ => ("Keep climbing to the first landing, then press SPACE to climb up onto it", "Keep climbing to the first landing, then press A to climb onto it"),
        };
        Some((if pad { gp } else { kb }).to_string())
    }

    pub fn skip_guide(&mut self) {
        self.guide.skipped = true;
    }

    // ----- save ----------------------------------------------------------------------

    pub fn to_save(&self) -> Save {
        Save {
            landing: self.landing,
            tasks_done: self.tasks_done,
            tapes: self.tapes,
            logs: self.logs,
            falls: self.falls,
            sparks: self.sparks,
            flags: self.flags.clone(),
            scenes_seen: self.scenes_seen.clone(),
            max_y: self.max_y,
            clock: self.clock,
            tut_done: self.tut_done,
            ending: self.ending,
            endings_seen: self.endings_seen.clone(),
            broken: self.broken.iter().enumerate().filter(|(_, b)| **b).map(|(i, _)| i).collect(),
            play_time: self.play_time,
        }
    }

    pub fn apply_save(&mut self, s: &Save) {
        self.landing = s.landing;
        self.tasks_done = s.tasks_done;
        self.tapes = s.tapes;
        self.logs = s.logs;
        self.falls = s.falls;
        self.sparks = s.sparks;
        self.flags = s.flags.clone();
        self.scenes_seen = s.scenes_seen.clone();
        self.max_y = s.max_y;
        self.clock = s.clock;
        self.tut_done = s.tut_done;
        self.endings_seen = s.endings_seen.clone();
        self.play_time = s.play_time;
        for b in self.broken.iter_mut() {
            *b = false;
        }
        for &i in &s.broken {
            if i < self.broken.len() {
                self.broken[i] = true;
            }
        }
        self.hands = [Hand { state: HandState::Free }; 2];
        self.clip = None;
        self.mode = Mode::Stand;
        self.dlg = None;
        self.queue.clear();
        self.task = None;
        self.ending = None;
        self.phase = Phase::Play;
        let (p, deck) = if self.landing == 0 && self.tasks_done == 0 {
            (self.world.start + Vec3::Y * STAND_H, None)
        } else {
            self.spawn_point(self.landing)
        };
        self.pos = p;
        self.on_deck = deck;
        self.strength = self.cap();
        self.charge = 0.0;
        self.strike_t = 0.0;
        self.black = 0.0;
        self.stun = 0.0;
    }

    /// Label for a save slot.
    pub fn label(&self) -> String {
        format!("{} - {} m - {} tapes", crate::world::LANDING_NAMES[self.landing.min(7)], self.max_y as i32, self.tapes_count())
    }
}

pub const REACH_T: f32 = 0.22;
