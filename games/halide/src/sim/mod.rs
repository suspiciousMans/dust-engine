//! The whole game with no window attached: the player, the day, the creatures, the
//! camera, the darkroom and the story. `main.rs` feeds it input and draws it; the tests
//! drive it directly.

pub mod creatures;
pub mod env;
pub mod photo;

use std::collections::HashSet;

use dust_engine::dialogue::{DialogueEvent, Flags, Runner, Story, VoterInput};
use dust_engine::glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::species::{Kind, Zone, COUNT, DAY_GOAL};
use crate::world::{SpotKind, World, FIREPIT, HALF, HUT};
use creatures::{Creature, Ctx, St};
use photo::{Plate, View};

pub const EYE: f32 = 1.65;
pub const EYE_CROUCH: f32 = 1.0;
pub const DAY_SECONDS: f32 = 540.0;
pub const FILM_PER_DAY: u32 = 24;
pub const BULBS_PER_DAY: u32 = 5;
pub const MAX_FILM: u32 = 48;
pub const LAST_DAY: u32 = 7;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Footstep(bool),
    Shutter,
    Flash,
    Whistle,
    Touched(Vec3),
    Hoot(Vec3),
    PlateTaken(u8),
    Filed(u8),
    Pickup,
    TapeStart,
    SceneStart,
    Blip,
    Choice,
    Sleep,
    NewDay(u32),
    WatcherSeen,
    ZoneEntered(Zone),
    Gasp,
    Ending(usize),
    Toast(String),
    Develop(u8),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    /// The title card at the start of a day (seconds shown).
    Card(f32),
    Play,
    Dialogue,
    /// The last frame: raise the camera and take the Elder.
    FinalShot,
    /// Fading out and in around a night's sleep.
    Sleeping(f32),
    Darkroom,
    Ending(usize, f32),
}

#[derive(Clone, Copy, Default)]
pub struct Input {
    /// Strafe, forward: -1..1.
    pub mv: Vec2,
    /// Yaw and pitch change in radians this frame.
    pub look: Vec2,
    pub run: bool,
    pub crouch: bool,
    pub interact: bool,
    pub raise: bool,
    pub shutter: bool,
    pub zoom: f32,
    pub breath: bool,
    pub flash: bool,
    pub lantern: bool,
    pub whistle: bool,
    pub wait: bool,
    pub confirm: bool,
    pub nav: i32,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub vel: Vec2,
    pub crouch: bool,
    pub stamina: f32,
    pub eye: f32,
    pub stride: f32,
    pub bob: f32,
    pub speed: f32,
    pub still: f32,
}

#[derive(Clone, Debug)]
pub struct Camera {
    pub raised: bool,
    pub raise_t: f32,
    pub zoom_target: f32,
    pub zoom: f32,
    pub sway: Vec2,
    pub shake: f32,
    pub breath: f32,
    pub holding: bool,
    pub gasp: f32,
    pub steady_t: f32,
    pub focus: Option<usize>,
    pub focus_lock: f32,
    pub cooldown: f32,
    pub flash_on: bool,
    pub flash_age: f32,
    pub film: u32,
    pub bulbs: u32,
    pub lantern: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Npc {
    pub who: crate::models::Model,
    pub pos: Vec3,
    pub yaw: f32,
}

#[derive(Clone, Debug)]
pub struct Watcher {
    pub pos: Vec3,
    pub alpha: f32,
    pub look_t: f32,
    pub life: f32,
    pub active: bool,
    pub cool: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct SaveData {
    pub day: u32,
    pub attempt: u32,
    pub hour: f32,
    pub pos: [f32; 3],
    pub yaw: f32,
    pub flags: Flags,
    pub seen: Vec<String>,
    pub album: Vec<Option<Plate>>,
    pub roll: Vec<Plate>,
    pub film: u32,
    pub bulbs: u32,
    pub taken: Vec<String>,
    pub plate_counter: u32,
    pub play_time: f32,
    pub zones_seen: Vec<Zone>,
    pub negative: bool,
    pub stag_called: bool,
}

pub struct Sim {
    pub world: World,
    pub story: Story,
    pub flags: Flags,
    pub seen: Vec<String>,
    pub runner: Option<Runner>,
    pub player: Player,
    pub cam: Camera,
    pub creatures: Vec<Creature>,
    pub haunts: Vec<Vec<Vec3>>,
    pub watcher: Watcher,
    pub npcs: Vec<Npc>,
    pub album: Vec<Option<Plate>>,
    pub roll: Vec<Plate>,
    pub plate_counter: u32,
    pub taken: HashSet<String>,
    pub zones_seen: Vec<Zone>,
    pub day: u32,
    pub attempt: u32,
    pub hour: f32,
    pub time: f32,
    pub play_time: f32,
    pub phase: Phase,
    pub fog: f32,
    pub zone: Option<Zone>,
    pub events: Vec<Event>,
    pub toast: Option<(String, f32)>,
    pub last_plate: Option<(Plate, f32)>,
    pub white: f32,
    pub stag_called: bool,
    pub negative: bool,
    pub whistle_t: f32,
    pub prompt: Option<(SpotKind, String)>,
    pub ending: Option<usize>,
    /// Plate id waiting for a thumbnail from the renderer.
    pub thumb_request: Option<u32>,
    pub slow_clock: bool,
    pub hints_on: bool,
    /// Vertical field of view of the plain view, degrees.
    pub base_fov: f32,
    pub tut: Tutorial,
    pub final_wait: f32,
    pub zone_lock_t: f32,
    seed: u32,
    rng: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Tutorial {
    pub moved: f32,
    pub raised: bool,
    pub zoomed: bool,
    pub shot: bool,
    pub darkroom: bool,
    pub filed: bool,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Sim {
    pub fn new(story: Story) -> Self {
        let world = World::build();
        let mut haunts = vec![Vec::new(); COUNT];
        for (k, p) in &world.haunts {
            haunts[k.idx()].push(*p);
        }
        let mut creatures = Vec::new();
        for k in Kind::ALL {
            let n = match k {
                Kind::Frogs => 5,
                Kind::Wolves => 3,
                _ => 1,
            };
            for i in 0..n {
                creatures.push(Creature::new(k, i as u8));
            }
        }
        let start = Vec3::new(HUT.x - 1.0, world.floor(HUT.x - 1.0, HUT.z + 9.0), HUT.z + 9.0);
        let mut s = Sim {
            world,
            story,
            flags: Flags::default(),
            seen: Vec::new(),
            runner: None,
            player: Player { pos: start, yaw: 0.0, pitch: 0.0, vel: Vec2::ZERO, crouch: false, stamina: 1.0, eye: EYE, stride: 0.0, bob: 0.0, speed: 0.0, still: 0.0 },
            cam: Camera { raised: false, raise_t: 0.0, zoom_target: 1.0, zoom: 1.0, sway: Vec2::ZERO, shake: 0.0, breath: 1.0, holding: false, gasp: 0.0, steady_t: 0.0, focus: None, focus_lock: 0.0, cooldown: 0.0, flash_on: false, flash_age: 99.0, film: FILM_PER_DAY, bulbs: BULBS_PER_DAY, lantern: false },
            creatures,
            haunts,
            watcher: Watcher { pos: Vec3::ZERO, alpha: 0.0, look_t: 0.0, life: 0.0, active: false, cool: 40.0 },
            npcs: Vec::new(),
            album: vec![None; COUNT],
            roll: Vec::new(),
            plate_counter: 0,
            taken: HashSet::new(),
            zones_seen: vec![Zone::Meadow],
            day: 1,
            attempt: 0,
            hour: env::DAWN,
            time: 0.0,
            play_time: 0.0,
            phase: Phase::Card(0.0),
            fog: 0.9,
            zone: Some(Zone::Meadow),
            events: Vec::new(),
            toast: None,
            last_plate: None,
            white: 0.0,
            stag_called: false,
            negative: false,
            whistle_t: 0.0,
            prompt: None,
            ending: None,
            thumb_request: None,
            slow_clock: false,
            hints_on: true,
            base_fov: 52.0,
            tut: Tutorial::default(),
            final_wait: 0.0,
            zone_lock_t: 0.0,
            seed: 0x4841_4C49,
            rng: 0xC0FFEE,
        };
        s.begin_day();
        s
    }

    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng >> 8) as f32 / (1u32 << 24) as f32
    }

    // ---- queries ---------------------------------------------------------------------

    pub fn eye_pos(&self) -> Vec3 {
        self.player.pos + Vec3::Y * self.player.eye
    }

    /// Where the camera looks, with the viewfinder's sway.
    pub fn look_dir(&self) -> Vec3 {
        let yaw = self.player.yaw + self.cam.sway.x;
        let pitch = (self.player.pitch + self.cam.sway.y).clamp(-1.5, 1.5);
        Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos())
    }

    /// The vertical field of view in degrees at the current zoom.
    pub fn fov(&self) -> f32 {
        let k = (self.base_fov.to_radians() * 0.5).tan() / self.cam.zoom_eff();
        2.0 * k.atan().to_degrees()
    }

    pub fn goal(&self) -> usize {
        DAY_GOAL[(self.day.clamp(1, LAST_DAY) - 1) as usize]
    }

    pub fn logged(&self) -> usize {
        Kind::ALL.iter().filter(|k| k.is_common() && self.album[k.idx()].as_ref().map_or(false, |p| p.stars() >= 1)).count()
    }

    pub fn goal_met(&self) -> bool {
        self.logged() >= self.goal().min(12)
    }

    pub fn stars_total(&self) -> u32 {
        self.album.iter().flatten().map(|p| p.stars() as u32).sum()
    }

    pub fn fog_end(&self) -> f32 {
        photo::fog_end(self.fog, self.cam.raise_t > 0.5, self.cam.zoom)
    }

    pub fn tape_count(&self) -> i32 {
        self.flags.get("tapes")
    }

    pub fn toast(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), 4.0));
    }

    pub fn is_taken(&self, key: &str) -> bool {
        self.taken.contains(key)
    }

    fn spot_key(k: SpotKind) -> String {
        match k {
            SpotKind::Tape(i) => format!("tape{i}"),
            SpotKind::Film(i) => format!("film{i}"),
            SpotKind::Bulbs(i) => format!("bulbs{i}"),
            SpotKind::Trap(i) => format!("trap{i}"),
            other => format!("{other:?}"),
        }
    }

    pub fn spot_taken(&self, k: SpotKind) -> bool {
        matches!(k, SpotKind::Tape(_) | SpotKind::Film(_) | SpotKind::Bulbs(_) | SpotKind::Trap(_)) && self.taken.contains(&Self::spot_key(k))
    }

    // ---- days --------------------------------------------------------------------------

    fn begin_day(&mut self) {
        self.hour = env::DAWN;
        self.flags.set("day", self.day as i32);
        self.flags.set("attempt", self.attempt as i32);
        self.stag_called = false;
        for c in self.creatures.iter_mut() {
            c.present = false;
            c.alpha = 0.0;
            c.hide_t = 0.0;
            c.spawns = c.spawns.wrapping_add(self.day * 7 + self.attempt * 3);
            c.st = St::Hidden;
        }
        self.cam.film = self.cam.film.max(FILM_PER_DAY).min(MAX_FILM);
        self.cam.bulbs = self.cam.bulbs.max(BULBS_PER_DAY);
        self.cam.cooldown = 0.0;
        self.cam.raised = false;
        self.cam.lantern = false;
        self.watcher.active = false;
        self.watcher.alpha = 0.0;
        self.watcher.cool = 30.0;
        self.seed = 0x4841_4C49u32.wrapping_add(self.day * 7919 + self.attempt * 104_729);
        // Where the people are today.
        self.npcs.clear();
        if self.day < LAST_DAY {
            self.npcs.push(Npc { who: crate::models::Model::Orrin, pos: Vec3::new(FIREPIT.x + 0.6, self.world.terrain_y(FIREPIT.x + 0.6, FIREPIT.z + 0.4), FIREPIT.z + 0.4), yaw: 2.4 });
        }
        if let Some(p) = self.dov_spot() {
            self.npcs.push(Npc { who: crate::models::Model::Dov, pos: p, yaw: 0.0 });
        }
        if self.day == LAST_DAY {
            let (hx, hz, _) = Zone::Heart.centre();
            let at = |dx: f32, dz: f32| Vec3::new(hx + dx, self.world.terrain_y(hx + dx, hz + dz), hz + dz);
            self.npcs.push(Npc { who: crate::models::Model::Orrin, pos: at(-5.0, 5.0), yaw: 0.6 });
            self.npcs.push(Npc { who: crate::models::Model::Jonah, pos: at(0.0, -4.5), yaw: 0.0 });
        }
        self.update_flags();
        self.phase = Phase::Card(0.0);
    }

    /// Dov Harrow's place on the days he is about.
    pub fn dov_spot(&self) -> Option<Vec3> {
        let wells = |z: Zone, dx: f32, dz: f32| {
            let (cx, cz, _) = z.centre();
            Vec3::new(cx + dx, self.world.terrain_y(cx + dx, cz + dz), cz + dz)
        };
        match self.day {
            4 => Some(wells(Zone::Orchard, 12.0, 6.0)),
            5 => Some(wells(Zone::Kiln, 0.0, -30.0)),
            7 => {
                let (hx, hz, _) = Zone::Heart.centre();
                Some(Vec3::new(hx + 6.0, self.world.terrain_y(hx + 6.0, hz + 6.0), hz + 6.0))
            }
            6 => {
                let (rx, rz, _) = Zone::Ridge.centre();
                let d = Vec2::new(rx, rz).normalize();
                let p = Vec2::new(rx, rz) - d * 22.0;
                Some(Vec3::new(p.x, self.world.terrain_y(p.x, p.y), p.y))
            }
            _ => None,
        }
    }

    fn new_day(&mut self) {
        // Anything left in the tray is printed as it is.
        let n = self.roll.len();
        for i in (0..n).rev() {
            self.file_plate(i, 0.0);
        }
        if self.goal_met() && self.day < LAST_DAY {
            self.day += 1;
            self.attempt = 0;
        } else {
            self.attempt += 1;
        }
        let p = Vec3::new(HUT.x - 1.0, self.world.floor(HUT.x - 1.0, HUT.z + 5.5), HUT.z + 5.5);
        self.player.pos = p;
        self.player.yaw = 0.0;
        self.player.pitch = 0.0;
        self.begin_day();
        self.events.push(Event::NewDay(self.day));
        self.events.push(Event::Sleep);
    }

    pub fn update_flags(&mut self) {
        let n = self.logged() as i32;
        self.flags.set("logged", n);
        self.flags.set("goal", self.goal_met() as i32);
        self.flags.set("logged12", (n >= 12) as i32);
        self.flags.set("logged8", (n >= 8) as i32);
        self.flags.set("thin", (n < 6) as i32);
        self.flags.set("stars3", self.album.iter().flatten().filter(|p| p.stars() >= 3).count() as i32);
        for k in Kind::ALL {
            let has = self.album[k.idx()].as_ref().map_or(0, |p| (p.stars() >= 1) as i32);
            self.flags.set(&format!("has_{}", species_key(k)), has);
        }
    }

    // ---- stepping --------------------------------------------------------------------

    pub fn step(&mut self, inp: &Input, dt: f32) {
        self.time += dt;
        if let Some((_, t)) = self.toast.as_mut() {
            *t -= dt;
            if *t <= 0.0 {
                self.toast = None;
            }
        }
        if let Some((_, t)) = self.last_plate.as_mut() {
            *t -= dt;
            if *t <= 0.0 {
                self.last_plate = None;
            }
        }
        self.white = (self.white - dt * 1.4).max(0.0);
        match self.phase {
            Phase::Card(t) => {
                let t = t + dt;
                self.phase = if t > 3.4 { self.after_card() } else { Phase::Card(t) };
            }
            Phase::Play | Phase::FinalShot => {
                self.play_time += dt;
                self.step_play(inp, dt);
            }
            Phase::Dialogue => {
                self.play_time += dt;
                self.step_dialogue(inp, dt);
            }
            Phase::Sleeping(t) => {
                let t2 = t + dt;
                if t < 1.6 && t2 >= 1.6 {
                    self.new_day();
                }
                self.phase = if t2 > 3.4 { Phase::Card(0.0) } else { Phase::Sleeping(t2) };
                if matches!(self.phase, Phase::Card(_)) {
                    // begin_day already put us on the card; keep it fresh.
                }
            }
            Phase::Darkroom => {}
            Phase::Ending(i, t) => self.phase = Phase::Ending(i, t + dt),
        }
    }

    fn after_card(&mut self) -> Phase {
        Phase::Play
    }

    fn step_play(&mut self, inp: &Input, dt: f32) {
        // Clock.
        let mut rate = (21.0 - env::DAWN) / DAY_SECONDS * if self.slow_clock { 0.5 } else { 1.0 };
        let waiting = inp.wait && self.player.speed < 0.3 && !self.cam.raised && self.phase == Phase::Play;
        if waiting {
            rate *= 14.0;
        }
        self.hour += rate * dt;
        if self.hour > env::LATE && self.phase == Phase::Play {
            self.toast("The fog turns you around and walks you home.");
            self.white = 1.0;
            self.hour = 22.5;
            let p = Vec3::new(HUT.x - 1.0, self.world.floor(HUT.x - 1.0, HUT.z + 7.0), HUT.z + 7.0);
            self.player.pos = p;
        }
        self.update_environment(dt);
        self.move_player(inp, dt);
        self.update_camera(inp, dt);
        self.update_creatures(inp, dt);
        self.update_watcher(dt);
        self.update_interact(inp);
        self.check_zone();
        self.check_scenes();
        if self.phase == Phase::FinalShot {
            self.final_wait += dt;
        }
        // Tutorial progress.
        if self.day == 1 {
            self.tut.moved += self.player.speed * dt;
            if self.cam.raise_t > 0.9 {
                self.tut.raised = true;
            }
            if self.cam.zoom_target > 1.8 {
                self.tut.zoomed = true;
            }
        }
    }

    fn update_environment(&mut self, dt: f32) {
        let day_mod = [0.0, 0.0, 0.05, 0.05, 0.08, 0.05, 0.1][(self.day.clamp(1, LAST_DAY) - 1) as usize];
        let zone_mod = match self.zone {
            Some(Zone::Mere) => 0.12,
            Some(Zone::Kiln) => 0.05,
            Some(Zone::Heart) => 0.1,
            Some(Zone::Ridge) => -0.05,
            _ => 0.0,
        };
        let want = (env::base_fog(self.hour) + day_mod + zone_mod).clamp(0.0, 1.0);
        self.fog += (want - self.fog) * (dt * 0.6).min(1.0);
        // Day one is gentle: the fog never falls so thick that the hare vanishes.
        if self.day == 1 {
            self.fog = self.fog.min(0.82);
        }
    }

    fn move_player(&mut self, inp: &Input, dt: f32) {
        let free = self.phase == Phase::Play || self.phase == Phase::FinalShot;
        let zoom = self.cam.zoom_eff();
        let k = if self.cam.raise_t > 0.5 { 1.0 / zoom.powf(0.75) } else { 1.0 };
        if free {
            self.player.yaw += inp.look.x * k;
            self.player.pitch = (self.player.pitch + inp.look.y * k).clamp(-1.35, 1.35);
        }
        if inp.crouch && free {
            self.player.crouch = !self.player.crouch;
        }
        let want_eye = if self.player.crouch { EYE_CROUCH } else { EYE };
        self.player.eye += (want_eye - self.player.eye) * (dt * 9.0).min(1.0);
        let mv = if free { inp.mv.clamp_length_max(1.0) } else { Vec2::ZERO };
        let raised = self.cam.raise_t > 0.4;
        let running = inp.run && mv.y > 0.3 && self.player.stamina > 0.04 && !self.player.crouch && !raised;
        let mut speed = if self.player.crouch { 1.5 } else if running { 5.0 } else { 2.9 };
        if raised {
            speed *= 0.5;
        }
        if running {
            self.player.stamina = (self.player.stamina - dt / 6.0).max(0.0);
        } else {
            self.player.stamina = (self.player.stamina + dt / 4.0).min(1.0);
        }
        let (s, c) = self.player.yaw.sin_cos();
        let fwd = Vec2::new(s, -c);
        let right = Vec2::new(c, s);
        let want = (fwd * mv.y + right * mv.x) * speed;
        self.player.vel += (want - self.player.vel) * (dt * 12.0).min(1.0);
        let from = Vec2::new(self.player.pos.x, self.player.pos.z);
        let mut to = from + self.player.vel * dt;
        // Slopes and water.
        let h0 = self.world.floor(from.x, from.y);
        let h1 = self.world.floor(to.x, to.y);
        let step = (to - from).length().max(1e-4);
        if (h1 - h0) / step > 1.5 || self.world.in_deep_water(to.x, to.y) {
            to = from;
            self.player.vel = Vec2::ZERO;
        }
        to = self.world.slide(from, to, 0.35);
        // The fog will not let you into places the story has not opened.
        for z in Zone::ALL {
            if z.open_day() > self.day {
                let (cx, cz, r) = z.centre();
                let c = Vec2::new(cx, cz);
                let d = to.distance(c);
                if d < r + 1.0 {
                    let dir = (to - c).normalize_or_zero();
                    to = c + dir * (r + 1.0);
                    if self.zone_lock_t <= 0.0 {
                        self.toast("The fog is too thick to go further. Not yet.");
                        self.zone_lock_t = 6.0;
                    }
                }
            }
        }
        self.zone_lock_t = (self.zone_lock_t - dt).max(0.0);
        to = to.clamp(Vec2::splat(-HALF + 5.0), Vec2::splat(HALF - 5.0));
        let moved = (to - from).length();
        self.player.speed = moved / dt.max(1e-4);
        self.player.pos = Vec3::new(to.x, self.world.floor(to.x, to.y), to.y);
        self.player.stride += moved;
        let stride_len = if running { 2.3 } else { 1.7 };
        if self.player.stride > stride_len {
            self.player.stride = 0.0;
            let boards = self.world.on_boardwalk(to);
            self.events.push(Event::Footstep(boards));
        }
        self.player.bob += moved * 2.4;
        if self.player.speed < 0.35 {
            self.player.still += dt;
        } else {
            self.player.still = 0.0;
        }
    }

    fn update_camera(&mut self, inp: &Input, dt: f32) {
        let free = self.phase == Phase::Play || self.phase == Phase::FinalShot;
        let setting = if self.steady_setting() { 0.45 } else { 1.0 };
        let c = &mut self.cam;
        c.raised = inp.raise && free;
        let target = if c.raised { 1.0 } else { 0.0 };
        c.raise_t += (target - c.raise_t).clamp(-dt * 6.0, dt * 6.0);
        if !c.raised {
            c.zoom_target = 1.0;
        } else if inp.zoom != 0.0 {
            c.zoom_target = (c.zoom_target * (1.0 + 0.22 * inp.zoom)).clamp(1.0, 6.0);
        }
        c.zoom += (c.zoom_target - c.zoom) * (dt * 8.0).min(1.0);
        c.cooldown = (c.cooldown - dt).max(0.0);
        c.flash_age += dt;
        if inp.lantern && free {
            c.lantern = !c.lantern;
        }
        if inp.flash && free {
            c.flash_on = !c.flash_on;
        }
        // Breath.
        let holding = inp.breath && c.raised && c.breath > 0.0 && c.gasp <= 0.0;
        if holding {
            c.breath = (c.breath - dt / 5.0).max(0.0);
            if c.breath <= 0.0 {
                c.gasp = 2.5;
                self.events.push(Event::Gasp);
            }
        } else {
            c.breath = (c.breath + dt / 4.5).min(1.0);
        }
        c.holding = holding;
        c.gasp = (c.gasp - dt).max(0.0);
        // Sway: the hands are never quite still.
        let t = self.time;
        let moving = if self.player.speed > 0.5 { 2.6 } else { 1.0 };
        let crouch = if self.player.crouch { 0.7 } else { 1.0 };
        let breath_k = if holding { 0.12 } else if c.gasp > 0.0 { 2.2 } else { 1.0 };
        let amp_deg = 0.18 * (0.5 + 0.5 * c.zoom) * moving * crouch * setting * breath_k;
        c.shake = amp_deg;
        let a = amp_deg.to_radians() * if c.raise_t > 0.3 { 1.0 } else { 0.0 };
        c.sway = Vec2::new(((t * 1.3).sin() * 0.7 + (t * 2.9 + 1.0).sin() * 0.3) * a, ((t * 1.7 + 2.0).sin() * 0.6 + (t * 3.3).sin() * 0.4) * a);
        let calm = amp_deg < 0.2 && c.raised;
        if calm {
            c.steady_t += dt;
        } else {
            c.steady_t = (c.steady_t - dt * 2.0).max(0.0);
        }
        // Focus ring.
        if c.raise_t > 0.8 {
            let half_h = self.half_h();
            let v = View { world: &self.world, cs: &self.creatures, eye: self.player.pos + Vec3::Y * self.player.eye, fwd: self.look_dir(), half_h, aspect: 16.0 / 9.0, flash: self.cam.flash_on && self.cam.bulbs > 0, lantern: self.cam.lantern, hour: self.hour, fog: self.fog, steady_t: self.cam.steady_t, focus: None, zoom: self.cam.zoom, watcher: None };
            let pick = photo::pick_focus(&v);
            let c = &mut self.cam;
            match pick {
                Some(i) if c.focus == Some(i) => c.focus_lock = (c.focus_lock + dt / 0.55).min(1.0),
                Some(i) => {
                    c.focus = Some(i);
                    c.focus_lock = 0.0;
                }
                None => {
                    c.focus_lock = (c.focus_lock - dt * 2.5).max(0.0);
                    if c.focus_lock <= 0.0 {
                        c.focus = None;
                    }
                }
            }
        } else {
            self.cam.focus = None;
            self.cam.focus_lock = 0.0;
        }
        // The shutter.
        if inp.shutter && self.cam.raised && self.cam.raise_t > 0.8 && self.cam.cooldown <= 0.0 {
            if self.cam.film == 0 {
                self.toast("No film. Find a canister, or sleep for a fresh roll.");
                self.cam.cooldown = 0.5;
            } else {
                self.take_photo();
            }
        }
    }

    fn steady_setting(&self) -> bool {
        self.flags.get("opt_steady") > 0
    }

    pub fn set_steady(&mut self, on: bool) {
        self.flags.set("opt_steady", on as i32);
    }

    /// Half the horizontal field of view in radians (for a 16:9 frame at the current zoom).
    pub fn half_h(&self) -> f32 {
        let base = self.base_fov.to_radians();
        let tv = (base * 0.5).tan() / self.cam.zoom_eff();
        (tv * 16.0 / 9.0).atan()
    }

    fn view(&self, flash: bool) -> View<'_> {
        let focus = self.cam.focus.and_then(|i| self.creatures.get(i)).map(|c| (c.kind, self.cam.focus_lock));
        View {
            world: &self.world,
            cs: &self.creatures,
            eye: self.eye_pos(),
            fwd: self.look_dir(),
            half_h: self.half_h(),
            aspect: 16.0 / 9.0,
            flash,
            lantern: self.cam.lantern,
            hour: self.hour,
            fog: self.fog,
            steady_t: self.cam.steady_t,
            focus,
            zoom: self.cam.zoom,
            watcher: self.watcher.active.then_some((self.watcher.pos, self.watcher.alpha)),
        }
    }

    fn take_photo(&mut self) {
        self.cam.film -= 1;
        self.cam.cooldown = 0.9;
        let flash = self.cam.flash_on && self.cam.bulbs > 0;
        if flash {
            self.cam.bulbs -= 1;
            self.cam.flash_age = 0.0;
            self.events.push(Event::Flash);
            self.white = 0.85;
            if self.cam.bulbs == 0 {
                self.toast("That was your last bulb.");
            }
        }
        self.events.push(Event::Shutter);
        self.tut.shot = true;
        let shot = photo::evaluate(&self.view(flash));
        if shot.stun_lynx {
            for c in self.creatures.iter_mut().filter(|c| c.kind == Kind::Lynx && c.present) {
                c.st = St::Stunned;
                c.t = 0.0;
            }
        }
        if self.phase == Phase::FinalShot {
            self.finish_final_shot(&shot);
            return;
        }
        match shot.subject {
            Some(kind) if shot.quality >= 12.0 => {
                self.plate_counter += 1;
                let plate = Plate {
                    id: self.plate_counter,
                    kind: Some(kind),
                    also: shot.also.clone(),
                    quality: shot.quality,
                    dev_bonus: 0.0,
                    developed: false,
                    day: self.day,
                    hour: self.hour,
                    zone: self.zone,
                    flash,
                    watcher: shot.watcher,
                    pose: shot.pose.clone(),
                    notes: shot.notes.clone(),
                    thumb: String::new(),
                    at: shot.at,
                    zoom: self.cam.zoom,
                    title: if shot.pose.is_empty() { kind.name().to_string() } else { format!("{}, {}", kind.name(), shot.pose) },
                };
                if shot.watcher {
                    self.flags.add("watcher_shots", 1);
                }
                self.thumb_request = Some(plate.id);
                self.events.push(Event::PlateTaken(plate.stars()));
                self.last_plate = Some((plate.clone(), 6.5));
                self.roll.push(plate);
            }
            _ => {
                let note = shot.notes.first().cloned().unwrap_or_else(|| "Nothing in the frame.".into());
                self.toast(note);
            }
        }
    }

    fn finish_final_shot(&mut self, shot: &photo::Shot) {
        let stars = if shot.subject == Some(Kind::Elder) { photo::stars_for(shot.quality) } else { 0 };
        self.flags.set("elder1", (stars >= 1) as i32);
        self.flags.set("elder2", (stars >= 2) as i32);
        self.flags.set("elder3", (stars >= 3) as i32);
        self.flags.set("elder_stars", stars as i32);
        if stars == 0 {
            self.toast("Not that. Frame the Elder, and wait for it to look at you.");
            // One more try: film is free here.
            self.cam.film += 1;
            return;
        }
        if self.cam.flash_on {
            self.white = 1.0;
        }
        self.start_ending();
    }

    fn update_creatures(&mut self, inp: &Input, dt: f32) {
        if inp.whistle && self.flags.get("whistle") > 0 && self.whistle_t <= 0.0 {
            self.whistle_t = 2.0;
            self.events.push(Event::Whistle);
            // The hollow stag answers a whistle on the ridge at first light.
            let near_ridge = self.haunts[Kind::Stag.idx()].iter().any(|h| Vec2::new(h.x - self.player.pos.x, h.z - self.player.pos.z).length() < 75.0);
            if near_ridge && self.hour < 7.5 {
                self.stag_called = true;
            }
        } else if inp.whistle && self.flags.get("whistle") == 0 && self.whistle_t <= 0.0 {
            self.whistle_t = 1.0;
            self.toast("You have no whistle.");
        }
        self.whistle_t = (self.whistle_t - dt).max(0.0);
        let whistle = inp.whistle && self.flags.get("whistle") > 0 && self.whistle_t > 1.9;
        let flash_now = self.cam.flash_age < 0.05;
        let mut cs = std::mem::take(&mut self.creatures);
        let ctx = Ctx {
            world: &self.world,
            haunts: &self.haunts,
            eye: self.eye_pos(),
            fwd: self.look_dir(),
            player: self.player.pos,
            speed: self.player.speed,
            crouch: self.player.crouch,
            raised: self.cam.raise_t > 0.5,
            half_fov: self.half_h(),
            lantern: self.cam.lantern,
            flash: flash_now,
            flash_age: self.cam.flash_age,
            whistle,
            hour: self.hour,
            fog: self.fog,
            day: self.day,
            time: self.time,
            still: self.player.still,
            steady: (self.cam.steady_t / 0.6).min(1.0),
            zone: self.zone,
            seed: self.seed,
            stag_called: self.stag_called,
        };
        let mut ev = Vec::new();
        creatures::update(&mut cs, &ctx, dt, &mut ev);
        self.creatures = cs;
        for e in ev {
            if let Event::Touched(p) = e {
                // A stilt reached you: a cold whiteout, and you stand somewhere else.
                self.white = 1.0;
                let away = Vec2::new(self.player.pos.x - p.x, self.player.pos.z - p.z).normalize_or_zero();
                let mut to = Vec2::new(self.player.pos.x, self.player.pos.z) + away * 14.0;
                for _ in 0..12 {
                    if !self.world.blocked(to, 0.5) && !self.world.in_deep_water(to.x, to.y) {
                        break;
                    }
                    to += Vec2::new(away.y, -away.x) * 1.5;
                }
                self.player.pos = Vec3::new(to.x, self.world.floor(to.x, to.y), to.y);
                self.toast("Something cold passed through you. It was only curious.");
                self.events.push(Event::Touched(p));
            } else {
                self.events.push(e);
            }
        }
    }

    fn update_watcher(&mut self, dt: f32) {
        let plain = self.look_dir_plain();
        let w = &mut self.watcher;
        w.cool -= dt;
        if w.active {
            w.life += dt;
            w.alpha = (w.alpha + dt * 0.4).min(0.85);
            let to = w.pos - self.player.pos;
            let eye = self.player.pos + Vec3::Y * self.player.eye;
            let looking = (w.pos + Vec3::Y * 1.5 - eye).normalize_or_zero().dot(plain) > 0.992;
            if looking {
                w.look_t += dt;
            } else {
                w.look_t = (w.look_t - dt * 0.5).max(0.0);
            }
            let mut gone = w.life > 45.0 || Vec2::new(to.x, to.z).length() < 9.0;
            if w.look_t > if self.cam.raised { 1.4 } else { 2.4 } {
                gone = true;
                self.flags.add("watcher_seen", 1);
                self.events.push(Event::WatcherSeen);
            }
            if gone {
                self.watcher.active = false;
                self.watcher.alpha = 0.0;
                self.watcher.cool = 70.0 + self.rand() * 60.0;
            }
        } else if self.watcher.cool <= 0.0 && self.day >= 3 && self.fog > 0.5 && self.player.speed > 0.5 && !matches!(self.zone, Some(Zone::Meadow)) && self.phase == Phase::Play {
            let a = self.player.yaw + (self.rand() - 0.5) * 0.9;
            let d = 24.0 + self.rand() * 12.0;
            let p = Vec2::new(self.player.pos.x + a.sin() * d, self.player.pos.z - a.cos() * d);
            if !self.world.blocked(p, 0.5) && !self.world.in_deep_water(p.x, p.y) && p.abs().max_element() < HALF - 10.0 {
                self.watcher.pos = Vec3::new(p.x, self.world.terrain_y(p.x, p.y), p.y);
                self.watcher.active = true;
                self.watcher.alpha = 0.0;
                self.watcher.life = 0.0;
                self.watcher.look_t = 0.0;
            } else {
                self.watcher.cool = 4.0;
            }
        }
    }

    pub fn look_dir_plain(&self) -> Vec3 {
        let (yaw, pitch) = (self.player.yaw, self.player.pitch);
        Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos())
    }

    fn check_zone(&mut self) {
        let z = Zone::ALL.into_iter().find(|zn| {
            let (cx, cz, r) = zn.centre();
            Vec2::new(self.player.pos.x - cx, self.player.pos.z - cz).length() < r
        });
        if z != self.zone {
            self.zone = z;
            if let Some(zn) = z {
                if !self.zones_seen.contains(&zn) {
                    self.zones_seen.push(zn);
                    self.events.push(Event::ZoneEntered(zn));
                }
            }
        }
    }

    // ---- interaction ------------------------------------------------------------------

    pub fn nearest_spot(&self) -> Option<(SpotKind, f32)> {
        let eye = self.eye_pos();
        let fwd = self.look_dir_plain();
        let mut best: Option<(SpotKind, f32)> = None;
        // The fireside: Orrin stands where the story puts him.
        for s in &self.world.spots {
            if self.spot_taken(s.kind) {
                continue;
            }
            if s.kind == SpotKind::Orrin && !self.npcs.iter().any(|n| n.who == crate::models::Model::Orrin) {
                continue;
            }
            if s.kind == SpotKind::Heart && !(self.day >= LAST_DAY) {
                continue;
            }
            if let SpotKind::Tape(i) = s.kind {
                if i == 6 && self.day < LAST_DAY {
                    continue;
                }
            }
            let d = Vec2::new(s.pos.x - self.player.pos.x, s.pos.z - self.player.pos.z).length();
            if d > s.radius {
                continue;
            }
            let to = (Vec3::new(s.pos.x, s.pos.y + 0.6, s.pos.z) - eye).normalize_or_zero();
            if d > 1.3 && to.dot(fwd) < 0.2 {
                continue;
            }
            if best.map_or(true, |(_, bd)| d < bd) {
                best = Some((s.kind, d));
            }
        }
        best
    }

    fn update_interact(&mut self, inp: &Input) {
        if self.phase != Phase::Play || self.cam.raise_t > 0.3 {
            self.prompt = None;
            return;
        }
        self.prompt = self.nearest_spot().map(|(k, _)| (k, self.prompt_text(k)));
        if inp.interact {
            if let Some((k, _)) = self.prompt.clone() {
                self.interact(k);
            }
        }
    }

    pub fn prompt_text(&self, k: SpotKind) -> String {
        match k {
            SpotKind::Bed => "Sleep until morning".into(),
            SpotKind::Darkroom => "Enter the darkroom".into(),
            SpotKind::Radio => "Use the radio".into(),
            SpotKind::Orrin => "Talk to Orrin".into(),
            SpotKind::Tape(_) => "Play the tape".into(),
            SpotKind::Film(_) => "Take the film".into(),
            SpotKind::Bulbs(_) => "Take the flash bulbs".into(),
            SpotKind::Trap(_) => "Spring the trap".into(),
            SpotKind::Heart => "Step into the clearing".into(),
        }
    }

    pub fn interact(&mut self, k: SpotKind) {
        match k {
            SpotKind::Bed => {
                if self.hour < 15.0 && !self.goal_met() {
                    self.toast("Too early to turn in. The fog is still working.");
                } else {
                    self.phase = Phase::Sleeping(0.0);
                }
            }
            SpotKind::Darkroom => {
                self.tut.darkroom = true;
                self.phase = Phase::Darkroom;
            }
            SpotKind::Radio => {
                if !self.start_scene_when("radio") {
                    self.toast("Only static. Ilse will call when she has something to say.");
                }
            }
            SpotKind::Orrin => {
                if !self.start_scene_when("orrin") {
                    self.toast("Orrin nods at you over the fire, and says nothing.");
                }
            }
            SpotKind::Tape(i) => {
                self.taken.insert(Self::spot_key(k));
                self.events.push(Event::Pickup);
                self.events.push(Event::TapeStart);
                let when = format!("tape{}", i + 1);
                if !self.start_scene_when(&when) {
                    self.toast("A cassette, wound back. The tape inside is blank.");
                }
            }
            SpotKind::Film(_) => {
                self.taken.insert(Self::spot_key(k));
                self.cam.film = (self.cam.film + 12).min(MAX_FILM);
                self.events.push(Event::Pickup);
                self.toast("A canister of film. Twelve more exposures.");
            }
            SpotKind::Bulbs(_) => {
                self.taken.insert(Self::spot_key(k));
                self.cam.bulbs += 4;
                self.events.push(Event::Pickup);
                self.toast("Four flash bulbs.");
            }
            SpotKind::Trap(_) => {
                self.taken.insert(Self::spot_key(k));
                self.flags.add("traps", 1);
                self.events.push(Event::Pickup);
                self.toast("You spring the snare and bury the wire. One less.");
            }
            SpotKind::Heart => {
                if !self.start_scene_when("heart") {
                    self.start_scene_when("heart_choice");
                }
            }
        }
    }

    // ---- story ---------------------------------------------------------------------

    fn scene_ok(&self, id: &str) -> bool {
        let day_prefix = id.starts_with('d') && id.as_bytes().get(1).map_or(false, |b| b.is_ascii_digit());
        !day_prefix || id.starts_with(&format!("d{}_", self.day))
    }

    pub fn start_scene_when(&mut self, when: &str) -> bool {
        let day = self.day;
        let idx = self.story.find_scene(when, &self.flags, &self.seen, |sc| {
            let id = sc.id.as_str();
            let day_prefix = id.starts_with('d') && id.as_bytes().get(1).map_or(false, |b| b.is_ascii_digit());
            !day_prefix || id.starts_with(&format!("d{}_", day))
        });
        if let Some(i) = idx {
            self.start_scene(i);
            true
        } else {
            false
        }
    }

    pub fn start_scene(&mut self, idx: usize) {
        self.runner = Some(Runner::start(idx));
        self.phase = Phase::Dialogue;
        self.cam.raised = false;
        self.events.push(Event::SceneStart);
    }

    fn check_scenes(&mut self) {
        if self.phase != Phase::Play {
            return;
        }
        // Each morning starts with a few words.
        if self.hour < env::DAWN + 0.3 && self.start_scene_when("wake") {
            return;
        }
        // First footsteps into a place.
        if let Some(z) = self.zone {
            let key = format!("zone_{}", zone_key(z));
            if let Some(i) = self.story.find_scene(&key, &self.flags, &self.seen, |_| true) {
                self.start_scene(i);
                return;
            }
        }
        // Dov, standing where he stands.
        if let Some(p) = self.dov_spot() {
            let near = Vec2::new(p.x - self.player.pos.x, p.z - self.player.pos.z).length() < 15.0;
            if near && self.start_scene_when("dov") {
                return;
            }
        }
        // A thought after the first plate of a day-one hare, a nudge toward home at dusk.
        if self.hour > 18.5 && self.start_scene_when("dusk") {
            return;
        }
        if self.flags.get("watcher_seen") >= 1 && self.start_scene_when("watcher") {
            return;
        }
    }

    fn step_dialogue(&mut self, inp: &Input, dt: f32) {
        self.update_environment(dt);
        let Some(mut run) = self.runner.take() else {
            self.phase = Phase::Play;
            return;
        };
        let voter = [VoterInput { confirm: inp.confirm, nav: inp.nav }];
        let (done, evs) = run.update(dt, &self.story, &mut self.flags, &voter);
        for e in evs {
            match e {
                DialogueEvent::Blip => self.events.push(Event::Blip),
                DialogueEvent::Choice { .. } => self.events.push(Event::Choice),
                DialogueEvent::SceneEnd { scene } => {
                    let id = self.story.scenes[scene].id.clone();
                    self.on_scene_end(&id);
                }
                DialogueEvent::SceneStart => {}
            }
        }
        if done {
            if self.phase == Phase::Dialogue {
                self.phase = Phase::Play;
            }
        } else {
            self.runner = Some(run);
        }
    }

    fn on_scene_end(&mut self, id: &str) {
        if !self.seen.iter().any(|s| s == id) {
            self.seen.push(id.to_string());
        }
        self.flags.set(&format!("seen_{id}"), 1);
        if id.starts_with("tape") {
            self.flags.add("tapes", 1);
        }
        match id {
            "d2_orrin" => {
                self.flags.set("whistle", 1);
                self.toast("Orrin gave you his whistle. Press Q (or D-pad left) to blow it.");
            }
            "d2_orrin_b" => {
                self.negative = true;
                self.toast("Orrin gave you an old negative. Take it to the darkroom.");
            }
            "hoax_reveal" => {
                self.flags.set("hoax_real", 1);
            }
            "heart_choice" => {
                self.after_heart_choice();
            }
            _ => {}
        }
        if id.starts_with("heart_intro") {
            self.flags.set("heart_intro_done", 1);
            let ids: Vec<String> = self.story.scenes.iter().filter(|s| s.id.starts_with("heart_intro")).map(|s| s.id.clone()).collect();
            for s in ids {
                if !self.seen.contains(&s) {
                    self.seen.push(s);
                }
            }
        }
        self.update_flags();
        // A scene that began from a pickup or a threshold may chain into its follow-up.
        if self.phase == Phase::Dialogue {
            self.phase = Phase::Play;
        }
    }

    fn after_heart_choice(&mut self) {
        let f = &self.flags;
        let shot_needed = f.get("end_witness") > 0 || f.get("end_publish") > 0 || f.get("end_swap") > 0;
        if shot_needed {
            self.phase = Phase::FinalShot;
            self.cam.film = self.cam.film.max(4);
            self.toast("Raise the camera, frame the Elder, and wait until it looks at you.");
            self.final_wait = 0.0;
        } else {
            self.start_ending();
        }
    }

    fn start_ending(&mut self) {
        self.update_flags();
        let idx = self.story.pick_ending(&self.flags).unwrap_or(self.story.endings.len().saturating_sub(1));
        self.ending = Some(idx);
        self.events.push(Event::Ending(idx));
        self.phase = Phase::Ending(idx, 0.0);
    }

    // ---- darkroom ------------------------------------------------------------------------

    /// Prints plate `i` of the roll, with the bonus (or penalty) its development earned.
    pub fn file_plate(&mut self, i: usize, bonus: f32) -> Option<Plate> {
        if i >= self.roll.len() {
            return None;
        }
        let mut p = self.roll.remove(i);
        p.dev_bonus = bonus;
        p.developed = true;
        let stars = p.stars();
        if p.watcher {
            self.flags.add("watcher_prints", 1);
        }
        if let Some(k) = p.kind {
            let better = self.album[k.idx()].as_ref().map_or(true, |old| p.score() > old.score());
            if better && stars >= 1 {
                self.album[k.idx()] = Some(p.clone());
            }
        }
        self.tut.filed = true;
        self.events.push(Event::Filed(stars));
        self.update_flags();
        Some(p)
    }

    /// The old negative from Orrin: developing it is a scene, not a score.
    pub fn develop_negative(&mut self) -> bool {
        if !self.negative {
            return false;
        }
        self.negative = false;
        if let Some(i) = self.story.scenes.iter().position(|s| s.id == "hoax_reveal") {
            self.start_scene(i);
        }
        true
    }

    pub fn leave_darkroom(&mut self) {
        if self.phase == Phase::Darkroom {
            self.phase = Phase::Play;
        }
    }

    // ---- hints ----------------------------------------------------------------------------

    /// The tutorial line for day one, if one applies.
    pub fn hint(&self) -> Option<String> {
        if !self.hints_on || self.day != 1 || self.phase != Phase::Play {
            return None;
        }
        let t = &self.tut;
        if t.moved < 8.0 {
            return Some("MOVE with WASD / left stick. LOOK with the mouse / right stick.".into());
        }
        if !self.logged_any_or_roll() {
            if !t.raised {
                return Some("The hare sits at the far edge of the meadow. HOLD right mouse / LT to raise the camera.".into());
            }
            if !t.zoomed {
                return Some("ZOOM with the mouse wheel / LB RB. Crouch (C / B) and creep: hares hate speed.".into());
            }
            if !t.shot {
                return Some("Keep the hare in the middle until the focus ring locks. HOLD SHIFT / A to steady, then click / RT.".into());
            }
            return Some("Not quite. Look at the note on your plate: it says what to fix. Try again, or find the hare sitting up.".into());
        }
        if !self.tut.filed && self.roll.iter().any(|p| !p.developed) {
            return Some("Good. Back at the hut, the shed is the DARKROOM. Press E there to develop your plate.".into());
        }
        if !self.goal_met() {
            return Some("Plates count once they are filed. Develop and file at least one hare.".into());
        }
        Some("That is today's commission. Sleep in the hut (E at the door) when you are ready for day two.".into())
    }

    fn logged_any_or_roll(&self) -> bool {
        !self.roll.is_empty() || self.logged() > 0
    }

    // ---- saving ---------------------------------------------------------------------------

    pub fn to_save(&self) -> SaveData {
        let mut taken: Vec<String> = self.taken.iter().cloned().collect();
        taken.sort();
        SaveData {
            day: self.day,
            attempt: self.attempt,
            hour: self.hour,
            pos: self.player.pos.to_array(),
            yaw: self.player.yaw,
            flags: self.flags.clone(),
            seen: self.seen.clone(),
            album: self.album.clone(),
            roll: self.roll.clone(),
            film: self.cam.film,
            bulbs: self.cam.bulbs,
            taken,
            plate_counter: self.plate_counter,
            play_time: self.play_time,
            zones_seen: self.zones_seen.clone(),
            negative: self.negative,
            stag_called: self.stag_called,
        }
    }

    pub fn load_save(&mut self, s: &SaveData) {
        self.day = s.day.clamp(1, LAST_DAY);
        self.attempt = s.attempt;
        self.flags = s.flags.clone();
        self.seen = s.seen.clone();
        self.album = s.album.clone();
        self.album.resize(COUNT, None);
        self.roll = s.roll.clone();
        self.plate_counter = s.plate_counter;
        self.taken = s.taken.iter().cloned().collect();
        self.play_time = s.play_time;
        self.zones_seen = if s.zones_seen.is_empty() { vec![Zone::Meadow] } else { s.zones_seen.clone() };
        self.negative = s.negative;
        self.begin_day();
        self.hour = s.hour;
        self.cam.film = s.film;
        self.cam.bulbs = s.bulbs;
        self.stag_called = s.stag_called;
        let p = Vec3::from_array(s.pos);
        self.player.pos = Vec3::new(p.x, self.world.floor(p.x, p.z), p.z);
        self.player.yaw = s.yaw;
        self.zone = None;
        self.phase = Phase::Play;
        self.update_flags();
    }

    pub fn label(&self) -> String {
        format!("Day {} · {} plates · {} min", self.day, self.logged(), (self.play_time / 60.0) as u32)
    }
}

impl Camera {
    pub fn zoom_eff(&self) -> f32 {
        1.0 + (self.zoom - 1.0) * self.raise_t.clamp(0.0, 1.0)
    }
}

pub fn zone_key(z: Zone) -> &'static str {
    match z {
        Zone::Meadow => "meadow",
        Zone::Mere => "mere",
        Zone::Orchard => "orchard",
        Zone::Kiln => "kiln",
        Zone::Ridge => "ridge",
        Zone::Heart => "heart",
    }
}

pub fn species_key(k: Kind) -> &'static str {
    match k {
        Kind::Hare => "hare",
        Kind::Moths => "moths",
        Kind::Mossback => "mossback",
        Kind::Heron => "heron",
        Kind::Frogs => "frogs",
        Kind::Stilts => "stilts",
        Kind::Fawn => "fawn",
        Kind::Owl => "owl",
        Kind::Lynx => "lynx",
        Kind::Wolves => "wolves",
        Kind::Whale => "whale",
        Kind::Stag => "stag",
        Kind::Elder => "elder",
    }
}

#[allow(dead_code)]
fn _unused(_: f32) -> f32 {
    smooth(0.0, 1.0, 0.5)
}
