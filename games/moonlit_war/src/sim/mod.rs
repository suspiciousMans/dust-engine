//! The game simulation: everything that happens, with no window, GL or SDL.
//! `Sim::step` takes an abstract [`SimInput`], which is what lets the whole
//! game be unit-tested and driven by scripts.

use dust_engine::camera_rail::{CameraRail, RailKey};
use dust_engine::follow::{heading_of, FollowTuning, PartyTrail};
use dust_engine::glam::{Quat, Vec2, Vec3};

mod coop;
mod siege;
mod song;
mod vault;
pub use vault::PLATE_HOLD;
pub use siege::{Shade, Siege, HOLD_RADIUS};
pub use song::{Song, SongStage, PLATE_OFFSETS};
pub use coop::{ability_owner, Body, PadInput, LEASH};

use crate::party::{Companion, Kind, Skill};
use crate::story::Story;
use crate::regions::REGION_COUNT;
use crate::world::{World, CAMP};

pub const PLAYER_SPEED: f32 = 4.4;
pub const ECHO_LEN: f32 = 24.0;
pub const INTRO_LEN: f32 = 10.0;
pub const ECHO_COUNT: usize = 3;
/// Seconds the screen is dark while the party sleeps.
pub const REST_LEN: f32 = 5.0;
pub const ENDING_LEN: f32 = 16.0;
pub const TRAVEL_LEN: f32 = 2.4;

#[derive(Clone, Copy, Default, Debug)]
pub struct SimInput {
    /// x = right, y = forward, each -1..1.
    pub mv: Vec2,
    pub run: bool,
    /// Pressed this frame.
    pub interact: bool,
    pub ability: bool,
    /// The character's special (flare, beacon, brace, scamper), pressed this frame.
    pub special: bool,
    /// Trade places with the next player (or the next companion when playing alone).
    pub swap: bool,
    /// Players 2 to 4 in couch co-op; unused when playing alone.
    pub others: [PadInput; 3],
    /// Camera look this frame, radians (x = yaw, y = pitch).
    pub look: Vec2,
    /// Advance / choose in a conversation (pressed this frame).
    pub confirm: bool,
    /// -1 / +1 to move the choice cursor (pressed this frame).
    pub nav: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    EchoStart(usize),
    EchoEnd(usize),
    NightPassed(u32),
    PathLit,
    GateOpened,
    Travel(usize),
    Fell,
    EndingStart,
    Footstep { metal: bool },
    SceneStart,
    SceneEnd,
    Choice,
    Blip,
    /// The world answers a long pause.
    Stillness,
    /// The lantern flares and the watchers recoil.
    Flare,
    /// Brannoc raises his shield.
    Brace,
    /// Wren bolts.
    Scamper,
    /// Two characters traded hands.
    Swapped,
    /// The dream dealt the party again.
    Shuffled,
    /// A new player took up a character.
    Joined,
    /// Both rune plates held: the region's vault opens.
    VaultOpened,
    /// The stones begin to sing.
    SongStart,
    /// A stone sounds (which plate).
    SongNote(u8),
    /// Wrong plate.
    SongMiss,
    /// The whole phrase was walked back.
    SongSung,
    /// The dark comes for the fire.
    SiegeStart,
    /// The fire held until dawn.
    SiegeWon,
    /// The fire guttered; the party gets another go.
    SiegeLost,
    /// A shade touched someone.
    Downed,
    /// A friend pulled someone up.
    Revived,
    /// A flare or beacon burned shades away.
    Banished,
    /// A watcher is close and nobody is looking at it.
    Stalked,
    /// The watchers reached the Walker; the dream sets them back.
    Taken,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Intro,
    Play,
    /// Walking through the gate to the next region.
    Travel,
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
    pub skill: Skill,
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
    /// Bit per found object read (see `notes::id`).
    pub notes_seen: u64,
    /// Which stillness moments have played (bit = region * 3 + k) and the cooldown before the next.
    pub stills_seen: u32,
    /// Bit per region whose vault has been opened.
    pub vaults_open: u32,
    /// The Long Night: the siege in progress, who is down (revive progress), nights held (bit per night), failed tries tonight.
    pub siege: Option<Siege>,
    pub downed: [Option<f32>; 4],
    pub sieges_won: u32,
    pub siege_fails: u32,
    /// Off in tests and for anyone who would rather just sleep.
    pub siege_on: bool,
    /// The stone song at the camp: the phrase being played, and which regions' songs have been sung (bit per region).
    pub song: Option<Song>,
    pub songs_done: u32,
    pub still_cooldown: f32,
    pub stalk_cooldown: f32,
    /// Who plays whom: slot 0 steers the leader's body, the rest steer companions.
    pub roster: Vec<Kind>,
    /// Re-deal the characters between players every morning (couch co-op).
    pub shuffle: bool,
    /// Counts down from 1 after a flare (drives the light and the HUD).
    pub flare_t: f32,
    pub flare_at: Vec3,
    pub flare_r: f32,
    pub deny_cd: f32,
    pub flare_tip: bool,
    /// Watchers creep closer whenever they are not looked at (switch off for movement tests).
    pub watchers_stalk: bool,
    pub echo: Option<EchoPlay>,
    pub echo_cooldown: f32,
    /// Bit per span ever unlocked (see `Span::bit`).
    pub unlocked: u32,
    pub span_anim: f32,
    pub region: usize,
    pub gate_open: bool,
    /// Where to put the player back after a fall.
    pub last_safe: Vec3,
    pub fall_t: f32,
    pub travel_to: usize,
    explored_store: Vec<Vec<bool>>,
    pub lines: Vec<Line>,
    pub line: Option<(Line, f32)>,
    pub events: Vec<Event>,
    pub rail: CameraRail,
    /// Distance walked, for stats.
    pub walked: f32,
    /// Map fog-of-war, `MAP_N` x `MAP_N` cells over the whole valley.
    pub explored: Vec<bool>,
    /// Story flags raised by choices (see `dialogue.rs`).
    pub flags: std::collections::BTreeMap<String, i32>,
    pub scenes_seen: Vec<String>,
    pub dialogue: Option<crate::dialogue::Dialogue>,
    /// A scene waiting for free play: (scene index, seconds to wait).
    pub queued: Option<(usize, f32)>,
    /// Index into `story.endings` once the final choice is made.
    pub ending: Option<usize>,
}

pub const MAP_N: usize = 64;
const MAP_REVEAL: f32 = 46.0;

pub const SPAWN: (f32, f32) = (-6.0, 22.0);

impl Sim {
    pub fn new(story: Story) -> Self {
        let world = World::new(0);
        let y = world.support(SPAWN.0, SPAWN.1, 50.0);
        let spawn = Vec3::new(SPAWN.0, y, SPAWN.1);
        let mut s = Self {
            world,
            story,
            phase: Phase::Intro,
            phase_t: 0.0,
            time: 0.0,
            player: Player { skill: Skill::default(), pos: spawn, vy: 0.0, yaw: 0.0, moving: false, stride: 0.0 },
            cam_yaw: 0.0,
            cam_pitch: 0.3,
            cam_dist: 12.0,
            trail: PartyTrail::new(spawn, 0.4, 60.0),
            party: Vec::new(),
            idle_for: 0.0,
            night: 0,
            rest: None,
            found: 0,
            notes_seen: 0,
            stills_seen: 0,
            vaults_open: 0,
            siege: None,
            downed: [None; 4],
            sieges_won: 0,
            siege_fails: 0,
            siege_on: true,
            song: None,
            songs_done: 0,
            still_cooldown: 12.0,
            stalk_cooldown: 0.0,
            roster: vec![Kind::Walker],
            shuffle: true,
            flare_t: 0.0,
            flare_at: Vec3::ZERO,
            flare_r: 34.0,
            deny_cd: 0.0,
            flare_tip: false,
            watchers_stalk: true,
            echo: None,
            echo_cooldown: 0.0,
            unlocked: 0,
            span_anim: 0.0,
            region: 0,
            gate_open: false,
            last_safe: spawn,
            fall_t: 0.0,
            travel_to: 0,
            explored_store: vec![Vec::new(); 5],
            lines: Vec::new(),
            line: None,
            events: Vec::new(),
            rail: CameraRail::new(vec![RailKey { eye: Vec3::ZERO, target: Vec3::ZERO }], 1.0),
            walked: 0.0,
            explored: vec![false; MAP_N * MAP_N],
            flags: Default::default(),
            scenes_seen: Vec::new(),
            dialogue: None,
            queued: None,
            ending: None,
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
        self.player = Player { skill: Skill::default(), pos: Vec3::new(SPAWN.0, y, SPAWN.1), vy: 0.0, yaw: 0.0, moving: false, stride: 0.0 };
        self.cam_yaw = 0.0;
        self.cam_pitch = 0.3;
        self.cam_dist = 12.0;
        self.idle_for = 0.0;
        self.night = 0;
        self.rest = None;
        self.found = 0;
        self.notes_seen = 0;
        self.stills_seen = 0;
        self.vaults_open = 0;
        self.siege = None;
        self.downed = [None; 4];
        self.sieges_won = 0;
        self.siege_fails = 0;
        self.song = None;
        self.songs_done = 0;
        self.still_cooldown = 12.0;
        self.echo = None;
        self.echo_cooldown = 0.0;
        self.unlocked = 0;
        self.span_anim = 0.0;
        self.gate_open = false;
        self.fall_t = 0.0;
        self.explored_store = vec![Vec::new(); 5];
        if self.region != 0 {
            self.world = World::new(0);
            self.region = 0;
        }
        self.sync_vaults();
        self.player.pos.y = self.world.support(SPAWN.0, SPAWN.1, 50.0);
        self.last_safe = self.player.pos;
        self.lines.clear();
        self.line = None;
        self.events.clear();
        self.walked = 0.0;
        self.flags.clear();
        self.scenes_seen.clear();
        self.dialogue = None;
        self.queued = None;
        self.ending = None;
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

    /// Echoes heard in the current region.
    pub fn echoes_found(&self) -> u32 {
        (0..ECHO_COUNT).filter(|&i| self.has_echo(i)).count() as u32
    }

    /// Echoes heard in the whole game.
    pub fn total_found(&self) -> u32 {
        self.found.count_ones()
    }

    /// Has echo `i` (0..3) of the current region been heard?
    pub fn has_echo(&self, i: usize) -> bool {
        self.found & (1 << (self.region * ECHO_COUNT + i)) != 0
    }

    pub fn is_last_region(&self) -> bool {
        self.region + 1 >= REGION_COUNT
    }

    pub fn region_info(&self) -> &'static crate::regions::RegionInfo {
        &crate::regions::INFO[self.region.min(4)]
    }

    /// Stage within the current region: 0..=2 = echoes still to hear, 3 = go to the gate.
    pub fn stage(&self) -> usize {
        match self.phase {
            Phase::Intro => 0,
            _ => (0..ECHO_COUNT).find(|&i| !self.has_echo(i)).unwrap_or(3),
        }
    }

    /// Index into the story's objective list.
    pub fn objective(&self) -> usize {
        match self.phase {
            Phase::Ending | Phase::Finished => REGION_COUNT * 4,
            _ => self.region * 4 + self.stage(),
        }
    }

    pub fn near_fire(&self) -> bool {
        self.human_positions().into_iter().any(|p| self.near_fire_at(p))
    }

    pub fn near_fire_at(&self, p: Vec3) -> bool {
        let f = self.fire_pos();
        Vec2::new(p.x - f.x, p.z - f.z).length() < 10.0
    }

    pub fn fire_pos(&self) -> Vec3 {
        Vec3::new(CAMP.x, self.world.map.height_at(CAMP.x, CAMP.z + 5.0), CAMP.z + 5.0)
    }

    /// The span (if any) whose ability can be used from where the player stands.
    pub fn span_here(&self) -> Option<usize> {
        self.span_at(self.player.pos)
    }

    pub fn span_at(&self, p: Vec3) -> Option<usize> {
        if self.phase != Phase::Play || self.echo.is_some() {
            return None;
        }
        self.world.spans.iter().position(|sp| {
            self.unlocked & sp.bit == 0
                && Vec2::new(p.x - sp.ledge.x, p.z - sp.ledge.z).length() < sp.radius
                && (p.y - sp.ledge.y).abs() < 2.5
        })
    }

    pub fn can_use_ability(&self) -> bool {
        self.span_here().is_some()
    }

    /// A closed gate is a wall of pale light across the arch.
    pub fn gate_shut_at(&self, x: f32, z: f32) -> bool {
        let g = self.world.gate;
        !self.gate_open && (x - g.x).abs() < 5.2 && (z - g.z).abs() < 1.2
    }

    /// Everyone playing stands at the gate (the party only moves on together).
    pub fn near_gate(&self) -> bool {
        let g = self.world.gate;
        self.phase == Phase::Play && self.human_positions().into_iter().all(|p| Vec2::new(p.x - g.x, p.z - g.z).length() < 9.0)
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
        let lead = self.roster.first().copied().unwrap_or(Kind::Walker);
        let kinds = [Kind::Wizard, Kind::Brannoc, Kind::Wren, Kind::Hollow].map(|k| if k == lead { Kind::Walker } else { k });
        let gaps = [3.2, 3.6, 5.6, 6.4];
        let lateral = [-3.0, 3.2, -4.6, 5.0];
        self.party = kinds
            .iter()
            .enumerate()
            .map(|(i, &k)| {
                let mut c = Companion::new(k, slots[i], gaps[i], lateral[i]);
                c.human = self.roster.iter().position(|&r| r == k).filter(|&s| s > 0);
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
        if self.dialogue.is_some() {
            return None;
        }
        if let Some(e) = self.echo {
            let echo = self.story.echoes.get(self.region * ECHO_COUNT + e.index).or_else(|| self.story.echoes.get(e.index)).or_else(|| self.story.echoes.first())?;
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
            Phase::Travel => {
                if self.phase_t >= TRAVEL_LEN {
                    let to = self.travel_to;
                    self.enter_region(to);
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

        let can_move = self.phase == Phase::Play && self.rest.is_none() && self.dialogue.is_none();
        let mut input = *input;
        if !can_move {
            input.mv = Vec2::ZERO;
            for o in &mut input.others {
                o.mv = Vec2::ZERO;
            }
        }
        // Anyone a shade has put down lies where they fell.
        for i in 0..4 {
            if self.downed[i].is_some() {
                if i == 0 {
                    input.mv = Vec2::ZERO;
                    input.interact = false;
                    input.ability = false;
                    input.special = false;
                    input.swap = false;
                } else {
                    input.others[i - 1] = PadInput::default();
                }
            }
        }
        self.update_bodies(&input, dt);
        self.update_party(dt);
        self.update_echo(dt);
        self.update_rest(dt, &input);
        self.update_notes(&input);
        self.update_stillness(dt);
        self.update_vaults(dt);
        self.update_swaps(&input);
        self.update_skills(dt, &input);
        self.update_siege(dt);
        self.update_song(dt, &input);
        self.update_watchers(dt);
        self.update_gate(dt);
        self.update_ability(dt, &input);
        self.update_fall(dt);
        self.update_lines(dt);
        self.update_dialogue(dt, &input);
        if self.phase == Phase::Play && (self.time * 4.0).floor() != ((self.time - dt) * 4.0).floor() {
            self.reveal();
        }
    }


    fn update_party(&mut self, dt: f32) {
        let tune = FollowTuning::default();
        let any_moving = self.player.moving || self.party.iter().any(|c| c.human.is_some() && c.moving);
        self.idle_for = if any_moving { 0.0 } else { self.idle_for + dt };
        let slots = self.formation_slots();
        for (i, c) in self.party.iter_mut().enumerate() {
            if c.human.is_some() {
                continue;
            }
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
                self.found |= 1 << (self.region * ECHO_COUNT + idx);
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
            let hit = self.human_positions().into_iter().any(|p| Vec2::new(p.x - site.pos.x, p.z - site.pos.z).length() < site.radius && (p.y - site.pos.y).abs() < 6.0);
            if hit {
                self.echo = Some(EchoPlay { index: i, t: 0.0 });
                self.events.push(Event::EchoStart(i));
                break;
            }
        }
    }

    fn after_echo(&mut self, idx: usize) {
        // Someone in the party reacts.
        let comp = (self.region * ECHO_COUNT + idx) % self.story.companions.len().max(1);
        if let Some(c) = self.story.companions.get(comp) {
            let line = c.echo_reactions.get((self.region * ECHO_COUNT + idx) % c.echo_reactions.len().max(1)).cloned().unwrap_or_default();
            if !line.is_empty() {
                let name = c.name.clone();
                self.say(name, line, 6.0);
            }
        }
        if self.echoes_found() as usize >= ECHO_COUNT {
            if self.is_last_region() {
                if let Some(i) = self.find_scene("final") {
                    self.queue_scene(i, 2.5);
                    return;
                }
                self.phase = Phase::Ending;
                self.phase_t = 0.0;
                self.events.push(Event::EndingStart);
            } else {
                self.gate_open = true;
                self.events.push(Event::GateOpened);
            }
        }
    }

    /// The note within reach, if the player could look closer right now.
    pub fn note_here(&self) -> Option<usize> {
        self.note_at(self.player.pos)
    }

    pub fn note_at(&self, p: Vec3) -> Option<usize> {
        if self.phase != Phase::Play || self.rest.is_some() || self.echo.is_some() || self.dialogue.is_some() {
            return None;
        }
        crate::notes::near(self.region, p.x, p.z)
    }

    pub fn note_seen(&self, index: usize) -> bool {
        self.notes_seen & (1u64 << crate::notes::id(index)) != 0
    }


    /// Is any watcher that has appeared within `r` of the Walker?
    pub fn watcher_near(&self, r: f32) -> bool {
        self.human_positions().into_iter().any(|p| self.world.staring.iter().any(|s| s.from_night <= self.night && Vec2::new(p.x - s.pos.x, p.z - s.pos.z).length() < r))
    }

    fn update_watchers(&mut self, dt: f32) {
        let live = self.watchers_stalk && self.siege.is_none() && self.phase == Phase::Play && self.rest.is_none() && self.dialogue.is_none() && self.echo.is_none();
        self.stalk_cooldown = (self.stalk_cooldown - dt).max(0.0);
        let humans = self.human_positions();
        let fwd = Vec2::new(-self.cam_yaw.sin(), -self.cam_yaw.cos());
        let night = self.night;
        let mut taken = false;
        let mut stalked = false;
        for i in 0..self.world.staring.len() {
            let (pos, home, from) = {
                let s = &self.world.staring[i];
                (s.pos, s.home, s.from_night)
            };
            if from > night {
                continue;
            }
            // The nearest player is the one it is after.
            let p = humans.iter().copied().min_by(|a, b| Vec2::new(a.x - pos.x, a.z - pos.z).length().total_cmp(&Vec2::new(b.x - pos.x, b.z - pos.z).length())).unwrap_or(self.player.pos);
            let safe = self.near_fire_at(p) || self.sheltered(p);
            let to = Vec2::new(p.x - pos.x, p.z - pos.z);
            let d = to.length();
            let dir = to / d.max(0.001);
            // In view: roughly the camera's cone, close enough to see.
            let seen = d < 90.0 && fwd.dot(-dir) > 0.5;
            let mut np = pos;
            let held = self.world.staring[i].stun > 0.0 || self.brace_covers(pos);
            if live && !safe && !held && d < 80.0 && !seen {
                let speed = 2.2 + 0.35 * night as f32;
                np.x += dir.x * speed * dt;
                np.z += dir.y * speed * dt;
                if d < 16.0 && self.stalk_cooldown <= 0.0 {
                    stalked = true;
                }
            } else if d > 120.0 || safe {
                let back = Vec2::new(home.x - pos.x, home.z - pos.z);
                if back.length() > 0.5 {
                    let step = back.normalize() * 4.0 * dt;
                    np.x += step.x;
                    np.z += step.y;
                }
            }
            np.y = self.world.map.height_at(np.x, np.z);
            self.world.staring[i].pos = np;
            let caught = humans.iter().any(|h| Vec2::new(h.x - pos.x, h.z - pos.z).length() < 2.4 && !self.near_fire_at(*h) && !self.sheltered(*h));
            if live && !held && caught {
                taken = true;
                self.world.staring[i].pos = home;
            }
        }
        if stalked {
            if !self.flare_tip {
                self.flare_tip = true;
                self.say("", "Something moves when you look away. Your special move can hold it off.", 6.5);
            }
            self.stalk_cooldown = 3.5;
            self.events.push(Event::Stalked);
        }
        if taken {
            self.player.pos = self.last_safe;
            self.player.vy = 0.0;
            self.fall_t = 1.4;
            self.events.push(Event::Taken);
            let s = self.last_safe;
            self.place_party_at(s);
        }
    }

    /// Stand still long enough and the place notices.
    fn update_stillness(&mut self, dt: f32) {
        self.still_cooldown -= dt;
        let quiet = self.phase == Phase::Play && self.rest.is_none() && self.echo.is_none() && self.dialogue.is_none() && self.lines.is_empty() && self.line.is_none();
        if !quiet || self.idle_for < 13.0 || self.still_cooldown > 0.0 || self.near_fire() {
            return;
        }
        let r = self.region.min(4);
        if let Some(k) = (0..3).find(|k| self.stills_seen & (1 << (r * 3 + k)) == 0) {
            self.stills_seen |= 1 << (r * 3 + k);
            self.say("", crate::notes::STILLNESS[r][k], 7.0);
            self.events.push(Event::Stillness);
            self.still_cooldown = 45.0;
        }
    }

    fn update_notes(&mut self, input: &SimInput) {
        for slot in 0..self.roster.len() {
            if !input.slot(slot).interact {
                continue;
            }
            if let Some(i) = self.note_at(self.pos_of(slot)) {
                let n = &crate::notes::NOTES[i];
                self.notes_seen |= 1u64 << crate::notes::id(i);
                self.say(n.title, n.text, 10.0);
                self.events.push(Event::Blip);
                break;
            }
        }
    }

    fn update_rest(&mut self, dt: f32, input: &SimInput) {
        let wants_rest = (0..self.roster.len()).any(|s| {
            let p = self.pos_of(s);
            input.slot(s).interact && self.near_fire_at(p) && self.note_at(p).is_none()
        });
        if self.rest.is_none() && self.siege.is_none() && wants_rest && self.phase == Phase::Play && self.echo.is_none() && self.dialogue.is_none() {
            if self.siege_on && self.night >= 1 && self.sieges_won & (1 << self.night.min(31)) == 0 && self.siege_fails < 2 {
                self.begin_siege();
            } else {
                self.rest = Some(0.0);
            }
        }
        if let Some(t) = self.rest {
            let nt = t + dt;
            if t < 2.0 && nt >= 2.0 {
                self.night += 1;
                self.siege_fails = 0;
                self.events.push(Event::NightPassed(self.night));
                if self.roster.len() > 1 && self.shuffle {
                    self.shuffle_roles();
                }
                let n = self.story.dreams.len().max(1);
                if let Some(d) = self.story.dreams.get((self.night as usize - 1) % n).cloned() {
                    self.say("", d, 4.0);
                }
                // A story scene replaces the morning banter.
                let scene = self.find_scene("camp");
                if let Some(i) = scene {
                    self.queue_scene(i, 0.4);
                }
                // After waking, each companion speaks once.
                for i in 0..self.story.companions.len() {
                    if scene.is_some() {
                        break;
                    }
                    if let Some((name, line)) = self.story.companion_line(i, self.night - 1).map(|(a, b)| (a.to_string(), b.to_string())) {
                        self.say(name, line, 5.0);
                    }
                }
            }
            self.rest = if nt > REST_LEN { None } else { Some(nt) };
        }
    }

    fn update_ability(&mut self, dt: f32, input: &SimInput) {
        self.deny_cd = (self.deny_cd - dt).max(0.0);
        for slot in 0..self.roster.len() {
            if !(input.slot(slot).ability && self.dialogue.is_none()) {
                continue;
            }
            let Some(k) = self.span_at(self.pos_of(slot)) else { continue };
            if !self.can_lend(slot, k) {
                if self.deny_cd <= 0.0 {
                    self.deny_cd = 3.0;
                    let owner = coop::ability_owner(self.world.spans[k].who);
                    self.say("", format!("{} has to do this one.", owner.name()), 3.0);
                }
                continue;
            }
            let sp = &self.world.spans[k];
            self.unlocked |= sp.bit;
            let who = sp.who;
            self.events.push(Event::PathLit);
            let name = self.story.companions.get(who).map(|c| c.name.clone()).unwrap_or_default();
            let line = self.story.ability_line(self.region);
            self.say(name, line, 5.0);
            break;
        }
        let on = self.world.spans.iter().any(|sp| self.unlocked & sp.bit != 0);
        let target = if on { 1.0 } else { 0.0 };
        self.span_anim += (target - self.span_anim).clamp(-dt * 0.6, dt * 0.6);
    }

    /// Walking into an open gate carries the party on to the next region.
    fn update_gate(&mut self, _dt: f32) {
        if self.gate_open && self.near_gate() && !self.is_last_region() {
            self.travel_to = self.region + 1;
            self.phase = Phase::Travel;
            self.phase_t = 0.0;
        }
    }

    /// Anything that falls out of the world is put back where it last stood safely.
    fn update_fall(&mut self, dt: f32) {
        self.fall_t = (self.fall_t - dt).max(0.0);
        let p = self.player.pos;
        let fallen = self.human_positions().into_iter().any(|q| q.y < self.world.fall_y);
        if fallen {
            self.player.pos = self.last_safe;
            self.player.vy = 0.0;
            self.fall_t = 1.2;
            self.events.push(Event::Fell);
            let s = self.last_safe;
            self.place_party_at(s);
        } else if self.player.vy == 0.0 && p.y > self.world.fall_y + 4.0 && self.fall_clear(p) {
            self.last_safe = p;
        }
    }

    /// A spot is a good place to return to if it is not at the edge of a drop.
    fn fall_clear(&self, p: Vec3) -> bool {
        [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y].iter().all(|d| {
            let q = p + Vec3::new(d.x, 0.0, d.y) * 2.5;
            self.world.support_with(q.x, q.z, p.y, self.unlocked) > self.world.fall_y + 4.0 && self.world.support_with(q.x, q.z, p.y, self.unlocked) > p.y - 3.0
        })
    }

    /// Re-seat the party around a position (after a fall).
    fn place_party_at(&mut self, p: Vec3) {
        self.player.pos = p;
        let h = self.player.yaw;
        self.place_party(h);
    }

    /// Rebuild the world for `region` and put the party at its camp.
    pub fn enter_region(&mut self, region: usize) {
        self.explored_store[self.region] = std::mem::take(&mut self.explored);
        self.world = World::new(region);
        self.region = region;
        self.sync_vaults();
        self.song = None;
        self.gate_open = (0..ECHO_COUNT).all(|i| self.has_echo(i));
        self.phase = Phase::Play;
        self.phase_t = 0.0;
        self.echo = None;
        self.rest = None;
        let y = self.world.support(SPAWN.0, SPAWN.1, 50.0);
        self.player.pos = Vec3::new(SPAWN.0, y, SPAWN.1);
        self.player.vy = 0.0;
        self.cam_yaw = 0.0;
        self.last_safe = self.player.pos;
        self.span_anim = if self.world.spans.iter().any(|sp| self.unlocked & sp.bit != 0) { 1.0 } else { 0.0 };
        self.explored = if self.explored_store[region].len() == MAP_N * MAP_N { self.explored_store[region].clone() } else { vec![false; MAP_N * MAP_N] };
        self.place_party(0.0);
        self.reveal();
        self.events.push(Event::Travel(region));
        if let Some(i) = self.find_scene("arrive") {
            self.queue_scene(i, 2.0);
        }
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

    /// Number of slabs of this region's span currently solid (they appear one by one).
    pub fn slabs_visible(&self) -> usize {
        let n = self.world.spans.first().map(|s| s.slabs.len()).unwrap_or(0);
        ((self.span_anim * n as f32).ceil() as usize).min(n)
    }

    // ---- save / load ------------------------------------------------------

    pub fn to_save(&self) -> dust_engine::save::SaveData {
        let mut extra = std::collections::HashMap::new();
        extra.insert("night".to_string(), self.night as f32);
        extra.insert("found".to_string(), self.found as f32);
        extra.insert("unlocked".to_string(), self.unlocked as f32);
        extra.insert("region".to_string(), self.region as f32);
        extra.insert("walked".to_string(), self.walked);
        extra.insert("stills".to_string(), self.stills_seen as f32);
        extra.insert("vaults".to_string(), self.vaults_open as f32);
        extra.insert("sieges".to_string(), self.sieges_won as f32);
        extra.insert("songs".to_string(), self.songs_done as f32);
        for i in 0..64 {
            if self.notes_seen & (1u64 << i) != 0 {
                extra.insert(format!("note:{i}"), 1.0);
            }
        }
        for (k, v) in &self.flags {
            extra.insert(format!("flag:{k}"), *v as f32);
        }
        for id in &self.scenes_seen {
            extra.insert(format!("seen:{id}"), 1.0);
        }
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
        self.unlocked = g("unlocked") as u32;
        self.walked = g("walked");
        self.stills_seen = g("stills") as u32;
        self.vaults_open = g("vaults") as u32;
        self.sieges_won = g("sieges") as u32;
        self.songs_done = g("songs") as u32;
        self.sync_vaults();
        self.notes_seen = 0;
        for i in 0..64 {
            if g(&format!("note:{i}")) > 0.5 {
                self.notes_seen |= 1u64 << i;
            }
        }
        self.flags.clear();
        self.scenes_seen.clear();
        for (k, v) in &s.extra {
            if let Some(n) = k.strip_prefix("flag:") {
                self.flags.insert(n.to_string(), *v as i32);
            } else if let Some(n) = k.strip_prefix("seen:") {
                self.scenes_seen.push(n.to_string());
            }
        }
        self.scenes_seen.sort();
        self.dialogue = None;
        self.queued = None;
        let region = (g("region") as usize).min(REGION_COUNT - 1);
        if region != self.region {
            self.world = World::new(region);
            self.region = region;
        }
        self.gate_open = (0..ECHO_COUNT).all(|i| self.has_echo(i));
        self.span_anim = if self.world.spans.iter().any(|sp| self.unlocked & sp.bit != 0) { 1.0 } else { 0.0 };
        self.player.pos = Vec3::from(s.player_position);
        self.last_safe = self.player.pos;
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

pub(crate) fn speed_stride(run: bool) -> f32 {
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
