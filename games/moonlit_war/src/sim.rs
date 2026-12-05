//! The game simulation: everything that happens, with no window, GL or SDL.
//! `Sim::step` takes an abstract [`SimInput`], which is what lets the whole
//! game be unit-tested and driven by scripts.

use dust_engine::camera_rail::{CameraRail, RailKey};
use dust_engine::follow::{heading_of, FollowTuning, PartyTrail};
use dust_engine::glam::{Quat, Vec2, Vec3};

use crate::party::{Companion, Kind};
use crate::story::Story;
use crate::world::{World, CAMP, LANTERN_SLABS};

pub const PLAYER_SPEED: f32 = 4.4;
pub const ECHO_LEN: f32 = 24.0;
pub const INTRO_LEN: f32 = 10.0;
pub const ECHO_COUNT: usize = 3;
/// Seconds the screen is dark while the party sleeps.
pub const REST_LEN: f32 = 5.0;
pub const ENDING_LEN: f32 = 16.0;

#[derive(Clone, Copy, Default, Debug)]
pub struct SimInput {
    /// x = right, y = forward, each -1..1.
    pub mv: Vec2,
    pub run: bool,
    /// Pressed this frame.
    pub interact: bool,
    pub ability: bool,
    /// Camera look this frame, radians (x = yaw, y = pitch).
    pub look: Vec2,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    EchoStart(usize),
    EchoEnd(usize),
    NightPassed(u32),
    PathLit,
    EndingStart,
    Footstep { metal: bool },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Intro,
    Play,
    Ending,
    Finished,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub speaker: String,
    pub text: String,
    pub secs: f32,
}

pub struct Player {
    pub pos: Vec3,
    pub vy: f32,
    pub yaw: f32,
    pub moving: bool,
    pub stride: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct EchoPlay {
    pub index: usize,
    pub t: f32,
}

pub struct Sim {
    pub world: World,
    pub story: Story,
    pub phase: Phase,
    pub phase_t: f32,
    pub time: f32,
    pub player: Player,
    pub cam_yaw: f32,
    pub cam_pitch: f32,
    pub cam_dist: f32,
    pub trail: PartyTrail,
    pub party: Vec<Companion>,
    pub idle_for: f32,
    pub night: u32,
    /// Seconds into the current rest, if resting.
    pub rest: Option<f32>,
    /// Bitmask of echoes heard.
    pub found: u32,
    pub echo: Option<EchoPlay>,
    pub echo_cooldown: f32,
    pub lantern_lit: bool,
    pub lantern_anim: f32,
    pub lines: Vec<Line>,
    pub line: Option<(Line, f32)>,
    pub events: Vec<Event>,
    pub rail: CameraRail,
    /// Distance walked, for stats.
    pub walked: f32,
    /// Map fog-of-war, `MAP_N` x `MAP_N` cells over the whole valley.
    pub explored: Vec<bool>,
}

pub const MAP_N: usize = 64;
const MAP_REVEAL: f32 = 46.0;

pub const SPAWN: (f32, f32) = (-6.0, 22.0);

impl Sim {
    pub fn new(story: Story) -> Self {
        let world = World::new();
        let y = world.support(SPAWN.0, SPAWN.1, 50.0);
        let spawn = Vec3::new(SPAWN.0, y, SPAWN.1);
        let mut s = Self {
            world,
            story,
            phase: Phase::Intro,
            phase_t: 0.0,
            time: 0.0,
            player: Player { pos: spawn, vy: 0.0, yaw: 0.0, moving: false, stride: 0.0 },
            cam_yaw: 0.0,
            cam_pitch: 0.3,
            cam_dist: 12.0,
            trail: PartyTrail::new(spawn, 0.4, 60.0),
            party: Vec::new(),
            idle_for: 0.0,
            night: 0,
            rest: None,
            found: 0,
            echo: None,
            echo_cooldown: 0.0,
            lantern_lit: false,
            lantern_anim: 0.0,
            lines: Vec::new(),
            line: None,
            events: Vec::new(),
            rail: CameraRail::new(vec![RailKey { eye: Vec3::ZERO, target: Vec3::ZERO }], 1.0),
            walked: 0.0,
            explored: vec![false; MAP_N * MAP_N],
        };
        s.place_party(0.0);
        s.build_rail();
        s.reveal();
        s
    }

    /// Back to the first morning, keeping the (large) world.
    pub fn restart(&mut self) {
        let y = self.world.support(SPAWN.0, SPAWN.1, 50.0);
        self.phase = Phase::Intro;
        self.phase_t = 0.0;
        self.time = 0.0;
        self.player = Player { pos: Vec3::new(SPAWN.0, y, SPAWN.1), vy: 0.0, yaw: 0.0, moving: false, stride: 0.0 };
        self.cam_yaw = 0.0;
        self.cam_pitch = 0.3;
        self.cam_dist = 12.0;
        self.idle_for = 0.0;
        self.night = 0;
        self.rest = None;
        self.found = 0;
        self.echo = None;
        self.echo_cooldown = 0.0;
        self.lantern_lit = false;
        self.lantern_anim = 0.0;
        self.lines.clear();
        self.line = None;
        self.events.clear();
        self.walked = 0.0;
        self.explored = vec![false; MAP_N * MAP_N];
        self.place_party(0.0);
        self.build_rail();
        self.reveal();
    }

    /// Marks the map cells around `at` (world xz) as seen.
    pub fn reveal_at(&mut self, at: Vec2, radius: f32) {
        let half = crate::world::HALF;
        let cell = half * 2.0 / MAP_N as f32;
        for z in 0..MAP_N {
            for x in 0..MAP_N {
                let c = Vec2::new(-half + (x as f32 + 0.5) * cell, -half + (z as f32 + 0.5) * cell);
                if c.distance(at) < radius {
                    self.explored[z * MAP_N + x] = true;
                }
            }
        }
    }

    fn reveal(&mut self) {
        let p = Vec2::new(self.player.pos.x, self.player.pos.z);
        self.reveal_at(p, MAP_REVEAL);
    }

    pub fn echoes_found(&self) -> u32 {
        self.found.count_ones()
    }

    pub fn has_echo(&self, i: usize) -> bool {
        self.found & (1 << i) != 0
    }

    /// Index of the objective the player should be working toward.
    pub fn objective(&self) -> usize {
        match self.phase {
            Phase::Intro => 0,
            Phase::Ending | Phase::Finished => 4,
            Phase::Play => {
                if !self.has_echo(0) {
                    0
                } else if !self.has_echo(1) {
                    1
                } else if !self.has_echo(2) {
                    2
                } else {
                    3
                }
            }
        }
    }

    pub fn near_fire(&self) -> bool {
        let f = self.fire_pos();
        Vec2::new(self.player.pos.x - f.x, self.player.pos.z - f.z).length() < 10.0
    }

    pub fn fire_pos(&self) -> Vec3 {
        Vec3::new(CAMP.x, self.world.map.height_at(CAMP.x, CAMP.z + 5.0), CAMP.z + 5.0)
    }

    /// True when the lantern path can be lit from here.
    pub fn can_light_path(&self) -> bool {
        !self.lantern_lit
            && self.phase == Phase::Play
            && Vec2::new(self.player.pos.x - self.world.ledge.x, self.player.pos.z - self.world.ledge.z).length() < 14.0
            && self.player.pos.y > 3.5
    }

    pub fn build_rail(&mut self) {
        let p = self.player.pos;
        let tp_target = p + Vec3::new(0.0, 1.7, 0.0);
        let tp_eye = tp_target + Vec3::new(0.0, self.cam_pitch.sin(), self.cam_pitch.cos()) * self.cam_dist;
        self.rail = CameraRail::new(
            vec![
                RailKey { eye: p + Vec3::new(-34.0, 24.0, 70.0), target: p + Vec3::new(18.0, 16.0, -80.0) },
                RailKey { eye: p + Vec3::new(-18.0, 10.0, 46.0), target: p + Vec3::new(14.0, 11.0, -70.0) },
                RailKey { eye: p + Vec3::new(-6.0, 7.0, 28.0), target: p + Vec3::new(6.0, 7.0, -50.0) },
                RailKey { eye: tp_eye, target: tp_target },
            ],
            INTRO_LEN,
        );
    }

    /// Resting positions around the leader: two flanking, two further back.
    pub fn formation_slots(&self) -> [Vec3; 4] {
        let rot = Quat::from_rotation_y(self.player.yaw);
        let p = self.player.pos;
        [Vec3::new(-3.4, 0.0, 2.2), Vec3::new(3.4, 0.0, 2.2), Vec3::new(-5.0, 0.0, 5.0), Vec3::new(5.0, 0.0, 5.0)].map(|o| p + rot * o)
    }

    /// Puts the party beside the player, as if they had just walked here.
    pub fn place_party(&mut self, heading: f32) {
        let p = self.player.pos;
        let back = Quat::from_rotation_y(heading) * Vec3::Z;
        let pts: Vec<Vec3> = (1..=24).map(|i| p + back * (i as f32 * 0.5)).rev().collect();
        let mut t = PartyTrail::new(pts[0], 0.4, 60.0);
        for q in pts.iter().skip(1) {
            t.record(*q);
        }
        t.record(p);
        self.trail = t;
        self.player.yaw = heading;
        let slots = self.formation_slots();
        let kinds = [Kind::Wizard, Kind::Brannoc, Kind::Wren, Kind::Hollow];
        let gaps = [3.2, 3.6, 5.6, 6.4];
        let lateral = [-3.0, 3.2, -4.6, 5.0];
        self.party = kinds
            .iter()
            .enumerate()
            .map(|(i, &k)| {
                let mut c = Companion::new(k, slots[i], gaps[i], lateral[i]);
                c.pos.y = self.world.support(c.pos.x, c.pos.z, p.y + 1.0);
                c.yaw = heading;
                c
            })
            .collect();
    }

    pub fn say(&mut self, speaker: impl Into<String>, text: impl Into<String>, secs: f32) {
        self.lines.push(Line { speaker: speaker.into(), text: text.into(), secs });
    }

    /// The subtitle to show right now (speaker, text), if any.
    pub fn subtitle(&self) -> Option<(String, String)> {
        if let Some(e) = self.echo {
            let echo = self.story.echoes.get(e.index).or_else(|| self.story.echoes.first())?;
            let n = echo.lines.len().max(1);
            let idx = (((e.t / ECHO_LEN) * n as f32) as usize).min(n - 1);
            return echo.lines.get(idx).map(|l| ("ECHO".to_string(), l.clone()));
        }
        if self.phase == Phase::Intro {
            let n = self.story.intro_lines.len().max(1);
            let idx = (((self.phase_t / INTRO_LEN) * n as f32) as usize).min(n - 1);
            if self.phase_t > 3.0 {
                return self.story.intro_lines.get(idx).map(|l| (String::new(), l.clone()));
            }
        }
        self.line.as_ref().map(|(l, _)| (l.speaker.clone(), l.text.clone()))
    }

    pub fn step(&mut self, input: &SimInput, dt: f32) {
        self.time += dt;
        self.phase_t += dt;
        match self.phase {
            Phase::Intro => {
                if self.phase_t >= INTRO_LEN {
                    self.phase = Phase::Play;
                    self.phase_t = 0.0;
                }
            }
            Phase::Ending => {
                if self.phase_t >= ENDING_LEN {
                    self.phase = Phase::Finished;
                    self.phase_t = 0.0;
                }
            }
            _ => {}
        }
        // Camera look is always available (even during the intro rail).
        self.cam_yaw -= input.look.x;
        self.cam_pitch = (self.cam_pitch + input.look.y).clamp(-0.25, 1.2);

        let can_move = self.phase == Phase::Play && self.rest.is_none();
        let mut input = *input;
        if !can_move {
            input.mv = Vec2::ZERO;
        }
        self.update_player(&input, dt);
        self.update_party(dt);
        self.update_echo(dt);
        self.update_rest(dt, &input);
        self.update_lantern(dt, &input);
        self.update_lines(dt);
        if self.phase == Phase::Play && (self.time * 4.0).floor() != ((self.time - dt) * 4.0).floor() {
            self.reveal();
        }
    }

    fn update_player(&mut self, input: &SimInput, dt: f32) {
        let f = Vec3::new(-self.cam_yaw.sin(), 0.0, -self.cam_yaw.cos());
        let r = Vec3::new(self.cam_yaw.cos(), 0.0, -self.cam_yaw.sin());
        let mv = r * input.mv.x + f * input.mv.y;
        self.player.moving = mv.length_squared() > 1e-4;
        let lit = self.lantern_lit;
        if self.player.moving {
            let dir = mv.normalize();
            let speed = if input.run { PLAYER_SPEED * 1.7 } else { PLAYER_SPEED };
            let step = dir * speed * dt * mv.length().min(1.0);
            let p = self.player.pos;
            for cand in [p + step, p + Vec3::new(step.x, 0.0, 0.0), p + Vec3::new(0.0, 0.0, step.z)] {
                if !self.world.blocked_with(cand.x, cand.z, p.y, lit) && !too_steep(&self.world, p, cand) {
                    self.walked += Vec2::new(cand.x - p.x, cand.z - p.z).length();
                    self.player.pos.x = cand.x;
                    self.player.pos.z = cand.z;
                    break;
                }
            }
            if let Some(h) = heading_of(dir) {
                let mut d = h - self.player.yaw;
                while d > std::f32::consts::PI {
                    d -= std::f32::consts::TAU;
                }
                while d < -std::f32::consts::PI {
                    d += std::f32::consts::TAU;
                }
                self.player.yaw += d * (dt * 10.0).min(1.0);
            }
            let before = self.player.stride;
            self.player.stride += speed_stride(input.run) * dt;
            if (before * 0.5 / std::f32::consts::PI).floor() != (self.player.stride * 0.5 / std::f32::consts::PI).floor() {
                let on_platform = self.player.pos.y - self.world.map.height_at(self.player.pos.x, self.player.pos.z) > 0.3;
                self.events.push(Event::Footstep { metal: on_platform });
            }
        }
        let ground = self.world.support_with(self.player.pos.x, self.player.pos.z, self.player.pos.y, lit);
        if self.player.pos.y > ground + 0.02 {
            self.player.vy -= 24.0 * dt;
            self.player.pos.y = (self.player.pos.y + self.player.vy * dt).max(ground);
        } else {
            self.player.vy = 0.0;
            self.player.pos.y = ground;
        }
        let p = self.player.pos;
        self.trail.record(p);
    }

    fn update_party(&mut self, dt: f32) {
        let tune = FollowTuning::default();
        self.idle_for = if self.player.moving { 0.0 } else { self.idle_for + dt };
        let slots = self.formation_slots();
        for (i, c) in self.party.iter_mut().enumerate() {
            let f = (self.idle_for > 0.6).then(|| slots[i]);
            c.update(&self.world, &self.trail, dt, &tune, f);
        }
    }

    fn update_echo(&mut self, dt: f32) {
        self.echo_cooldown = (self.echo_cooldown - dt).max(0.0);
        if let Some(e) = self.echo.as_mut() {
            e.t += dt;
            if e.t >= ECHO_LEN {
                let idx = e.index;
                self.echo = None;
                self.echo_cooldown = 6.0;
                self.found |= 1 << idx;
                self.events.push(Event::EchoEnd(idx));
                self.after_echo(idx);
            }
            return;
        }
        if self.phase != Phase::Play || self.echo_cooldown > 0.0 {
            return;
        }
        for (i, site) in self.world.echoes.iter().enumerate() {
            if self.has_echo(i) {
                continue;
            }
            let d = Vec2::new(self.player.pos.x - site.pos.x, self.player.pos.z - site.pos.z).length();
            if d < site.radius && (self.player.pos.y - site.pos.y).abs() < 6.0 {
                self.echo = Some(EchoPlay { index: i, t: 0.0 });
                self.events.push(Event::EchoStart(i));
                break;
            }
        }
    }

    fn after_echo(&mut self, idx: usize) {
        // Someone in the party reacts.
        let comp = idx % self.story.companions.len().max(1);
        if let Some(c) = self.story.companions.get(comp) {
            let line = c.echo_reactions.get(idx % c.echo_reactions.len().max(1)).cloned().unwrap_or_default();
            if !line.is_empty() {
                let name = c.name.clone();
                self.say(name, line, 6.0);
            }
        }
        if self.echoes_found() as usize >= ECHO_COUNT {
            self.phase = Phase::Ending;
            self.phase_t = 0.0;
            self.events.push(Event::EndingStart);
        }
    }

    fn update_rest(&mut self, dt: f32, input: &SimInput) {
        if self.rest.is_none() && input.interact && self.near_fire() && self.phase == Phase::Play && self.echo.is_none() {
            self.rest = Some(0.0);
        }
        if let Some(t) = self.rest {
            let nt = t + dt;
            if t < 2.0 && nt >= 2.0 {
                self.night += 1;
                self.events.push(Event::NightPassed(self.night));
                let n = self.story.dreams.len().max(1);
                if let Some(d) = self.story.dreams.get((self.night as usize - 1) % n).cloned() {
                    self.say("", d, 4.0);
                }
                // After waking, each companion speaks once.
                for i in 0..self.story.companions.len() {
                    if let Some((name, line)) = self.story.companion_line(i, self.night - 1).map(|(a, b)| (a.to_string(), b.to_string())) {
                        self.say(name, line, 5.0);
                    }
                }
            }
            self.rest = if nt > REST_LEN { None } else { Some(nt) };
        }
    }

    fn update_lantern(&mut self, dt: f32, input: &SimInput) {
        if input.ability && self.can_light_path() {
            self.lantern_lit = true;
            self.events.push(Event::PathLit);
            let name = self.story.companions.first().map(|c| c.name.clone()).unwrap_or_default();
            let line = self.story.path_line.clone();
            self.say(name, line, 5.0);
        }
        let target = if self.lantern_lit { 1.0 } else { 0.0 };
        self.lantern_anim += (target - self.lantern_anim).clamp(-dt * 0.6, dt * 0.6);
    }

    fn update_lines(&mut self, dt: f32) {
        if let Some((_, t)) = self.line.as_mut() {
            *t -= dt;
            if *t <= 0.0 {
                self.line = None;
            }
        }
        if self.line.is_none() && !self.lines.is_empty() {
            let l = self.lines.remove(0);
            let secs = l.secs;
            self.line = Some((l, secs));
        }
    }

    /// Number of lantern slabs currently solid (they appear one by one).
    pub fn slabs_visible(&self) -> usize {
        ((self.lantern_anim * LANTERN_SLABS as f32 * 1.0).ceil() as usize).min(LANTERN_SLABS)
    }

    // ---- save / load ------------------------------------------------------

    pub fn to_save(&self) -> dust_engine::save::SaveData {
        let mut extra = std::collections::HashMap::new();
        extra.insert("night".to_string(), self.night as f32);
        extra.insert("found".to_string(), self.found as f32);
        extra.insert("lantern".to_string(), self.lantern_lit as u8 as f32);
        extra.insert("walked".to_string(), self.walked);
        dust_engine::save::SaveData {
            level_name: "riverblade".into(),
            player_position: self.player.pos.to_array(),
            player_yaw: self.cam_yaw,
            player_pitch: self.cam_pitch,
            saved_at_elapsed: self.time,
            player_health: None,
            despawned_names: Vec::new(),
            extra,
        }
    }

    pub fn apply_save(&mut self, s: &dust_engine::save::SaveData) {
        let g = |k: &str| s.extra.get(k).copied().unwrap_or(0.0);
        self.night = g("night") as u32;
        self.found = g("found") as u32;
        self.lantern_lit = g("lantern") > 0.5;
        self.lantern_anim = if self.lantern_lit { 1.0 } else { 0.0 };
        self.walked = g("walked");
        self.player.pos = Vec3::from(s.player_position);
        self.cam_yaw = s.player_yaw;
        self.cam_pitch = s.player_pitch;
        self.phase = Phase::Play;
        self.phase_t = 0.0;
        self.echo = None;
        self.rest = None;
        self.lines.clear();
        self.line = None;
        let heading = heading_of(Vec3::new(-s.player_yaw.sin(), 0.0, -s.player_yaw.cos())).unwrap_or(0.0);
        self.place_party(heading);
        self.explored = vec![false; MAP_N * MAP_N];
        self.reveal_at(Vec2::new(CAMP.x, CAMP.z), 70.0);
        self.reveal();
        for i in 0..ECHO_COUNT {
            if self.has_echo(i) {
                let p = self.world.echoes[i].pos;
                self.reveal_at(Vec2::new(p.x, p.z), 40.0);
            }
        }
    }
}

fn speed_stride(run: bool) -> f32 {
    if run {
        13.0
    } else {
        9.0
    }
}

/// Maximum terrain slope (rise over run) that can be walked up.
pub const MAX_SLOPE: f32 = 1.4;

/// True if stepping from `from` to `to` would climb bare terrain too steeply.
/// Platforms (steps, the blade) are handled by their own rules.
pub fn too_steep(world: &World, from: Vec3, to: Vec3) -> bool {
    let h0 = world.map.height_at(from.x, from.z);
    if from.y - h0 > 0.3 {
        return false;
    }
    let run = Vec2::new(to.x - from.x, to.z - from.z).length().max(1e-4);
    (world.map.height_at(to.x, to.z) - h0) / run > MAX_SLOPE
}
