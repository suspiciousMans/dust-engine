//! The moment-to-moment game: the dreamer, the foes, the nightmare, the
//! rules that make each dream different. Pure and deterministic (no GL), so
//! the whole thing runs headless in tests and for the autopilot.

use crate::dream::*;
use crate::rng::Rng;
use crate::run::{Ability, Bane, Boon, Combo, Run};
use dust_engine::glam::{Vec2, Vec3};
use std::collections::VecDeque;

pub const SLOTS: usize = 5;
pub const RADIUS: f32 = 0.32;
/// How long a strike's flash lasts: the fan's sweep plus its last sparks.
pub const SWING_LIFE: f32 = 0.36;
pub const BASE_SPEED: f32 = 6.0;
/// A fear counts as seen when it is inside your view: cos of about 60 degrees off where you look.
pub const SEEN_COS: f32 = 0.5;
/// Seconds of listening to hear a fear out, how far a fear can be, and how
/// calm it must be to stop attacking.
pub const CALM_SECS: f32 = 2.0;
pub const CALM_RANGE: f32 = 3.4;
pub const CALM_STOP: f32 = 0.35;
/// Standing still this long, facing a fear, is listening too.
pub const STILL_LISTEN: f32 = 0.7;
pub const GRAVITY: f32 = 26.0;
pub const JUMP_V: f32 = 9.0;
const MIMIC_DELAY: f32 = 3.0;
const CRUMBLE_AT: f32 = 1.0;
const CRUMBLE_BACK: f32 = 4.5;

#[derive(Clone, Debug)]
pub struct Mods {
    pub speed: f32,
    pub jump: f32,
    pub gravity: f32,
    pub sight: f32,
    pub foe_speed: f32,
    pub nerve_max: i32,
    pub extra_jumps: u32,
    pub sharp: i32,
    pub reach: f32,
    pub cd_mul: f32,
    pub anchor: bool,
    pub abilities: [Option<Ability>; SLOTS],
    /// Ability slots are filled from a hand of cards (deck runs).
    pub deck_mode: bool,
    pub ghost_step: bool,
    pub skyhop: bool,
    pub lull: bool,
    pub dowsing: bool,
    pub glaive: bool,
    pub sense: f32,
    pub twists: Vec<Twist>,
    pub boss_hp: i32,
    pub strike_bonus: i32,
    pub grace: f32,
    /// How far foes notice you (pacts).
    pub alert: f32,
}

impl Mods {
    pub fn from_run(run: &Run, twists: &[Twist]) -> Mods {
        let combos = run.combos();
        let has = |c: Combo| combos.contains(&c);
        let banes = |b: Bane| run.banes.iter().filter(|x| **x == b).count() as i32;
        let mut speed = 1.0 + 0.10 * run.count(Boon::SwiftFeet) as f32;
        let mut jump = 1.0 + 0.12 * run.count(Boon::Spring) as f32;
        if has(Combo::Springheel) {
            speed += 0.05;
            jump += 0.05;
        }
        speed *= 0.9f32.powi(banes(Bane::Heavy));
        speed *= 1.0 + run.relic_fx.speed_pct as f32 / 100.0;
        speed *= run.form.speed_mult() * run.pact_fx().player_speed_mult;
        if run.burden == Some(crate::lore::Weight::Burnout) {
            speed *= 0.88;
        }
        if run.burden == Some(crate::lore::Weight::Heartbreak) {
            jump *= 0.88;
        }
        if run.perks.iter().any(|p| p == "long_stride") {
            speed *= 1.08;
        }
        let mut sight = 14.0 * 1.25f32.powi(run.count(Boon::WideEyes)) * 0.8f32.powi(banes(Bane::Dim));
        sight *= run.form.sight_mult() * if run.burden == Some(crate::lore::Weight::Grief) { 0.85 } else { 1.0 };
        if twists.contains(&Twist::Blackout) {
            sight *= 0.55;
        }
        let mut foe = run.difficulty() * (1.0 - run.relic_fx.calm_pct as f32 / 100.0);
        if twists.contains(&Twist::Swarm) {
            foe *= 0.8;
        }
        if twists.contains(&Twist::Gilded) {
            foe *= 1.25;
        }
        let mut gravity = 1.0;
        let mut jmp = jump;
        if twists.contains(&Twist::LowGravity) {
            gravity *= 0.5;
            jmp *= 0.85;
        }
        Mods {
            speed,
            jump: jmp,
            gravity,
            sight,
            foe_speed: foe,
            nerve_max: run.nerve_max(),
            extra_jumps: run.count(Boon::DoubleJump) as u32,
            sharp: run.count(Boon::SharpEdge),
            reach: (2.4 + 0.5 * run.count(Boon::LongReach) as f32) * run.relic_reach.max(1.0),
            cd_mul: 0.85f32.powi(run.count(Boon::Quicken)),
            anchor: run.has(Boon::DreamAnchor),
            abilities: [run.abilities[0], run.abilities[1], None, None, None],
            deck_mode: false,
            ghost_step: has(Combo::GhostStep),
            skyhop: has(Combo::Skyhop),
            lull: has(Combo::Lull),
            dowsing: has(Combo::Dowsing),
            glaive: has(Combo::Glaive),
            sense: 12.0 * (1.0 + 0.5 * run.count(Boon::ShardSense) as f32),
            twists: twists.to_vec(),
            boss_hp: run.asc().boss_hp,
            strike_bonus: run.relic_dmg,
            grace: 0.25 * run.relic_fx.grace_bonus as f32 * if run.burden == Some(crate::lore::Weight::Guilt) { 0.7 } else { 1.0 },
            alert: run.pact_fx().alert_mult * if run.burden == Some(crate::lore::Weight::Anxiety) { 1.25 } else { 1.0 },
        }
    }
    pub fn plain() -> Mods {
        Mods::from_run(&Run::new(1, false, 0, false, vec![]), &[])
    }
    pub fn has_twist(&self, t: Twist) -> bool {
        self.twists.contains(&t)
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Input {
    /// Move intent in world axes: x right, y forward (-z). Unit length or less.
    pub mv: Vec2,
    /// Camera forward on the ground plane (for "seen" tests).
    pub view: Vec2,
    pub jump: bool,
    pub strike: bool,
    /// Shift to the dream's next parallel side.
    pub shift: bool,
    /// Talk to whoever is near, or go on to the next line.
    pub talk: bool,
    pub ability: [bool; SLOTS],
    /// Look at your hands (standing still).
    pub hands: bool,
    /// Held: stand and listen to the fear in front of you.
    pub calm: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ev {
    Jump,
    Land,
    Hit,
    /// Lucidity ran out: the dreamer wakes up.
    Woke,
    /// Stepped on air (high lucidity).
    AirStep,
    /// Finished looking at your hands.
    Hands,
    Saved,
    Shard,
    Sigil,
    PortalOpen,
    Swing,
    StrikeHit,
    Kill,
    Ability(Ability),
    AbilityFail,
    Seen,
    Teleported,
    Fell,
    LoopReset,
    Calm,
    BossWindup,
    BossLunge,
    BossHurt,
    BossDown,
    Reached,
    WardBroke,
    Gate,
    Crumble,
    Latched,
    Shaken,
    Spit,
    Slam,
    Lunge,
    Clash,
    /// A hand card was used in this slot.
    Played(usize),
    MulliganNow,
    WagerWon,
    WagerLost,
    /// You touched the dream's note.
    Note,
    /// You picked up a sealed packet.
    Packet,
    /// A shard piece; the last one breaks the seal.
    Piece,
    /// The dream turns.
    Turn(crate::turns::TurnKind),
    /// The runaway shard (or piece) darts off.
    Flee,
    /// A turn is over.
    TurnEnd,
    Unsealed,
    /// A memory cache opened (its index).
    Cache(usize),
    /// A wish token, and the whole wish.
    Token,
    Wish,
    /// First steps into a district (its index).
    District(usize),
    Lantern,
    Spring,
    Meteor,
    /// Nearly all of the dream seen.
    Mapped,
    /// You crossed to another side of the dream.
    Shift,
    /// Nothing to stand on over there.
    ShiftFail,
    /// Carried up a level (updraft or roots).
    Rise,
    /// Dropped down a level.
    Sink,
    /// An errand moved on.
    Quest(crate::quests::QuestEv),
    /// A conversation began, or went on a line.
    Talk,
    /// A character kept their word.
    Gift(crate::beings::NpcKind),
    /// A creature took a liking to you.
    Befriend,
    /// You found the lost one's keepsake.
    Keepsake,
    /// You began to listen to a fear.
    Listen,
    /// A fear was heard out and dissolved into a memory fragment.
    Calmed(FoeKind),
    /// The shadow showed itself at a distance, and left (with its trail of motes).
    ShadowSeen,
    ShadowGone,
    /// You spoke to the shadow at the end.
    ShadowTalk,
    /// You spoke to another dreamer standing in this dream.
    Meet(u32),
    /// The Gray Man came into view, reached you, or left.
    GrayCame,
    /// You walked through a wall that was not there.
    Secret,
    /// Something rare showed itself (sightings.rs).
    Sighted(crate::sightings::Sighting),
    GrayTouch,
    GrayGone,
    /// You found an effect hidden in this dream.
    Effect(crate::effects::Effect),
    /// You leaned into the scenery long enough and it took you somewhere else (the dream "links").
    Linked,
}

/// Something falling out of a meteor sky.
#[derive(Clone, Copy, Debug)]
pub struct Meteor {
    pub pos: Vec3,
    /// Seconds until it lands.
    pub t: f32,
}

/// Seconds a lucid chain lasts after a pickup.
pub const CHAIN_TIME: f32 = 8.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Elite {
    None,
    Fast,
    Big,
}

/// A character standing in the dream.
#[derive(Clone, Debug)]
pub struct Npc {
    pub kind: crate::beings::NpcKind,
    pub pos: Vec3,
    pub cell: Pos,
    pub plane: u8,
    pub face: f32,
    /// 0 never spoken to, 1 a promise is open, 2 done.
    pub stage: u8,
}

/// Wildlife.
#[derive(Clone, Debug)]
pub struct Critter {
    pub kind: crate::beings::CritterKind,
    pub pos: Vec3,
    pub home: Pos,
    pub to: Vec3,
    pub plane: u8,
    pub wait: f32,
    pub face: f32,
    pub moving: bool,
    pub friend: bool,
    pub phase: f32,
    /// Seconds left following you.
    pub follow: f32,
}

/// The conversation on screen.
#[derive(Clone, Debug)]
pub struct Talk {
    pub npc: usize,
    pub lines: Vec<String>,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub struct Foe {
    pub kind: FoeKind,
    pub pos: Vec3,
    pub home: Vec3,
    pub to: Vec3,
    pub spawn: Spawn,
    pub t: f32,
    pub hp: i32,
    pub stagger: f32,
    pub alert: f32,
    pub moving: bool,
    pub seen: bool,
    pub elite: Elite,
    pub dead: bool,
    pub unravel: f32,
    /// How far you have listened it out (0..1); it slows, then stops, then dissolves.
    pub calm: f32,
    pub cool: f32,
    pub face: f32,
    pub beam: f32,
    /// New foes: state machine step, its timer, and a spare value (ring radius, armour wear, moth index).
    pub st: u8,
    pub stt: f32,
    pub aim: f32,
    pub dir: Vec2,
}

impl Foe {
    pub fn radius(&self) -> f32 {
        let r = match self.kind {
            FoeKind::Pacer => 0.75,
            FoeKind::Stalker => 0.7,
            FoeKind::Mimic => 0.6,
            FoeKind::Sentry => 0.6,
            FoeKind::Drifter => 0.75,
            FoeKind::Jester => 0.6,
            FoeKind::Tooth => 0.7,
            FoeKind::Weeper => 0.7,
            FoeKind::Lullaby => 1.2,
            FoeKind::Moths => 0.45,
            FoeKind::Mask => 0.9,
            FoeKind::Leech => 0.5,
        };
        if self.elite == Elite::Big {
            r * 1.45
        } else {
            r
        }
    }
    pub fn harmful(&self) -> bool {
        if self.dead || self.stagger > 0.0 || self.calm >= CALM_STOP {
            return false;
        }
        match self.kind {
            FoeKind::Pacer | FoeKind::Mimic | FoeKind::Drifter => true,
            FoeKind::Stalker => self.moving,
            FoeKind::Sentry | FoeKind::Jester => false,
            FoeKind::Tooth => self.st != 3,
            FoeKind::Weeper | FoeKind::Lullaby | FoeKind::Mask => true,
            FoeKind::Moths => self.st == 2,
            FoeKind::Leech => false,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BossState {
    Stalk,
    Windup,
    Lunge,
    Rest,
}

#[derive(Clone, Debug)]
pub struct Boss {
    pub pos: Vec3,
    pub hp: i32,
    pub hp_max: i32,
    pub state: BossState,
    pub t: f32,
    pub dir: Vec2,
    pub tier: u32,
    pub dead: bool,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub pos: Vec3,
    pub vy: f32,
    pub dir: Vec2,
    pub grounded: bool,
    pub coyote: f32,
    pub jumps_left: u32,
    pub iframes: f32,
    /// How clearly you know you are dreaming (replaces hearts).
    pub lucid: crate::lucid::Lucid,
    pub dash: f32,
    pub phase: f32,
    pub float_t: f32,
    pub flare: f32,
    pub ward: bool,
    pub swing: f32,
    pub strike_cd: f32,
    pub cd: [f32; SLOTS],
    pub last_safe: Vec3,
    safe_t: f32,
    pub anchor_used: bool,
    pub moving: bool,
    pub speed_now: f32,
    pub on_vein: bool,
    pub in_fog: bool,
    /// Index of the leech riding the dreamer, with the jumps toward shaking it and their window.
    pub leech: Option<usize>,
    pub shakes: u32,
    pub shake_t: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Mote {
    pub pos: Vec3,
    pub life: f32,
}

#[derive(Clone, Debug, Default)]
pub struct DreamStats {
    pub hits: u32,
    pub caught: u32,
    pub falls: u32,
    pub kills: u32,
    pub strikes: u32,
    pub calmed: u32,
    pub abilities: u32,
    pub loops: u32,
    pub time_bonus: bool,
}

/// How long SKYLOOK holds you up above the dream.
pub const SKYLOOK_SECS: f32 = 5.0;

/// Seconds behind you the ECHO ghost walks.
pub const ECHO_DELAY: f32 = 5.0;

pub struct Sim {
    pub dream: Dream,
    pub mods: Mods,
    pub p: Player,
    pub foes: Vec<Foe>,
    pub boss: Option<Boss>,
    pub t: f32,
    pub shard_taken: bool,
    pub pad_cd: f32,
    pub shard_pos: Vec3,
    pub sigils_taken: Vec<bool>,
    pub tiles: Vec<f32>,
    exempt: Vec<bool>,
    pub motes: Vec<Mote>,
    pub trail: VecDeque<(f32, Vec3)>,
    pub events: Vec<Ev>,
    pub stats: DreamStats,
    pub reached: bool,
    /// The dreamer ran out of lucidity and is waking up.
    pub woke: bool,
    pub freeze: f32,
    /// Debug close-ups: foes stand where they were put.
    pub hold_foes: bool,
    pub call: f32,
    pub time_limit: Option<f32>,
    pub loop_t: f32,
    pub field: Vec<i32>,
    field_cell: Pos,
    field_age: f32,
    portal_was_open: bool,
    rng: Rng,
    stutter: f32,
    pub last_view: Vec2,
    /// Seconds the dreamer has stood still (no move, jump, strike or ability).
    pub idle_t: f32,
    /// Set by the shell while a note is open: the giants watch you read.
    pub reading: bool,
    pub tears: Vec<Tear>,
    pub slow_t: f32,
    pub veil_t: f32,
    pub haste_t: f32,
    pub echo_t: f32,
    pub decoy_t: f32,
    pub anchor: Option<Vec3>,
    pub pieces_taken: Vec<bool>,
    pub caches_open: Vec<bool>,
    pub tokens_taken: Vec<bool>,
    pub wish_done: bool,
    pub visited: Vec<bool>,
    pub district: Option<usize>,
    /// Where you come back after being caught or falling for good.
    pub checkpoint: Vec3,
    /// Cells you have seen (the map).
    pub seen: Vec<bool>,
    seen_t: f32,
    pub seen_floor: usize,
    pub floor_total: usize,
    pub mapped: bool,
    /// Lucid chain: pickups in quick succession, and time left on it.
    pub chain_n: u32,
    pub chain_t: f32,
    pub best_chain: u32,
    pub lit: Vec<bool>,
    pub meteors: Vec<Meteor>,
    meteor_t: f32,
    /// Ice: the velocity you carry.
    pub slide: Vec2,
    spring_cd: f32,
    /// Which exit you left by.
    pub reached_exit: usize,
    /// Touch to link: seconds spent pushing into a wall, and the rest before it can happen again.
    pub link_t: f32,
    pub link_cd: f32,
    /// Which plane of the dream you are on (an index into dream.planes; 0 when it has none).
    pub plane: usize,
    /// Foes on the other planes, waiting.
    pub parked: Vec<Foe>,
    shift_cd: f32,
    safe_plane: usize,
    /// Seconds since the last plane change (for the ripple).
    pub plane_t: f32,
    /// Characters who give errands, and the errands themselves.
    pub givers: Vec<crate::quests::Giver>,
    pub quests: crate::quests::QuestLog,
    pub npcs: Vec<Npc>,
    pub critters: Vec<Critter>,
    pub talk: Option<Talk>,
    pub keepsake_taken: bool,
    /// The note this dream holds, and whether you have read it.
    pub note_at: Option<Pos>,
    pub note_taken: bool,
    /// A sealed card packet lying in this dream, and whether you hold it.
    pub packet_at: Option<Pos>,
    pub packet_taken: bool,
    /// Seconds before a packet you could not carry can be touched again.
    pub packet_refused: f32,
    /// The effect you are wearing, and one hidden in this dream (with whether you have it yet).
    pub effect: Option<crate::effects::Effect>,
    pub effect_at: Option<(crate::effects::Effect, Pos)>,
    pub effect_taken: bool,
    /// The Gray Man (gray.rs): when he is due, and where he is.
    pub gray_due: Option<f32>,
    pub gray: Option<crate::gray::GrayMan>,
    /// A rare sighting due in this dream, and the one on show (with where and when it began).
    pub sight_due: Option<(crate::sightings::Sighting, f32)>,
    /// Visits to this kind of dream, this one included (aging.rs).
    pub visits: u32,
    /// A pocket behind a wall that is not there (secret.rs), and whether you have been in.
    pub secret_at: Option<Pos>,
    pub secret_found: bool,
    pub sighting: Option<(crate::sightings::Sighting, Vec3, f32)>,
    pub befriended: u32,
    /// The dream's turns (planned), how many have fired, and the one under way.
    pub turns: Vec<crate::turns::Turn>,
    pub turn_i: usize,
    pub turn: Option<ActiveTurn>,
    /// What the fears say (set by the flow from your weight and act), and who is being heard now.
    pub fears: Vec<String>,
    pub listen: Option<(usize, f32)>,
    /// The last fear's words, for the flow to show.
    pub heard: Option<String>,
    still_t: f32,
    /// Your breadcrumbs this dream; the shadow of a later dream walks them.
    pub crumbs: dust_engine::follow::PartyTrail,
    pub shadow: Option<crate::shadow::Shadow>,
    pub shadow_motes: Vec<Mote>,
    /// Another dreamer standing in this dream, and a companion walking beside you at the start.
    pub meeting: Option<crate::meet::Figure>,
    pub walker: Option<crate::meet::Walker>,
    /// Pieces of your place, how whole they are, and whether this dream is the place itself.
    pub place_props: Vec<crate::place::PlaceProp>,
    pub place_coh: f32,
    pub place_idx: usize,
    pub final_room: bool,
    /// The stairway down in a Lobby dream, and the basement itself when you are in it.
    pub stairs: Option<Pos>,
    pub basement: Option<crate::basement::Basement>,
    /// GLIDE, SKYLOOK and DOWSE, seconds left of each.
    pub glide_t: f32,
    pub sky_t: f32,
    pub dowse_t: f32,
    /// SKYLOOK has shown the whole dream on the map.
    pub revealed: bool,
    /// Seconds the dream holds before it frays (0: never).
    pub par: f32,
    /// The rift that opens where you take the shard, once it has.
    pub rift: Option<usize>,
    call_acc: f32,
}

/// A turn under way.
#[derive(Clone, Debug)]
pub struct ActiveTurn {
    pub kind: crate::turns::TurnKind,
    pub title: String,
    pub line: String,
    pub left: f32,
    pub total: f32,
    /// Flight: how many more times it runs.
    pub hops: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct Tear {
    pub pos: Vec3,
    pub vel: Vec3,
    pub life: f32,
}

pub fn v3(c: (f32, f32), y: f32) -> Vec3 {
    Vec3::new(c.0, y, c.1)
}

pub fn cell_of(x: f32, z: f32) -> (i32, i32) {
    ((x / CELL).floor() as i32, (z / CELL).floor() as i32)
}

impl Sim {
    pub fn new(dream: Dream, mods: Mods, nerve: i32, seed: u64, long_run: bool, boss_tier: u32) -> Sim {
        let mut rng = Rng::new(seed ^ 0xA5A5);
        let start = v3(Dream::center(dream.start), 0.0);
        let mut foes = Vec::new();
        for s in &dream.spawns {
            let mut elite = Elite::None;
            if long_run && dream.depth >= 6 && s.kind == FoeKind::Pacer {
                let r = rng.f();
                elite = if r < 0.2 { Elite::Fast } else if r < 0.32 { Elite::Big } else { Elite::None };
            }
            foes.extend(make_foes(*s, elite));
        }
        let boss = if dream.nightmare {
            let tier = boss_tier.max(1);
            let hp = 3 + tier as i32 + mods.boss_hp;
            Some(Boss { pos: v3(Dream::center((9, 8)), 0.0), hp, hp_max: hp, state: BossState::Stalk, t: 0.0, dir: Vec2::Y, tier, dead: false })
        } else {
            None
        };
        let n = dream.grid.w * dream.grid.h;
        let mut exempt = vec![false; n];
        let mut mark = |c: Pos, r: i32| {
            for dz in -r..=r {
                for dx in -r..=r {
                    let (x, z) = (c.0 as i32 + dx, c.1 as i32 + dz);
                    if x >= 0 && z >= 0 && (x as usize) < dream.grid.w && (z as usize) < dream.grid.h {
                        exempt[z as usize * dream.grid.w + x as usize] = true;
                    }
                }
            }
        };
        mark(dream.start, 1);
        mark(dream.portal, 1);
        mark(dream.shard, 1);
        for &c in dream.pieces.iter().chain(dream.exits.iter().map(|e| &e.pos)) {
            mark(c, 1);
        }
        for &c in &dream.route {
            if dream.theme.spec().feature == Feature::Sinking {
                mark(c, 0);
            }
        }
        let sigil_n = dream.sigils.len();
        let shard_pos = v3(Dream::center(dream.shard), 0.9);
        let hasty = mods.has_twist(Twist::Hasty);
        let limit = if hasty { Some(28.0 + dream.route.len() as f32 * 0.5) } else { None };
        let p = Player {
            pos: start, vy: 0.0, dir: Vec2::new(0.0, -1.0), grounded: true, coyote: 0.0, jumps_left: mods.extra_jumps,
            iframes: 1.0, lucid: crate::lucid::Lucid::new(nerve.clamp(1, mods.nerve_max) as f32 / mods.nerve_max.max(1) as f32), dash: 0.0, phase: 0.0, float_t: 0.0, flare: 0.0,
            ward: false, swing: 0.0, strike_cd: 0.0, cd: [0.0; SLOTS], last_safe: start, safe_t: 0.0,
            anchor_used: false, moving: false, speed_now: 0.0, on_vein: false, in_fog: false, leech: None, shakes: 0, shake_t: 0.0,
        };
        let mut s = Sim {
            mods, p, foes, boss, t: 0.0, shard_taken: false, pad_cd: 0.0, shard_pos, sigils_taken: vec![false; sigil_n],
            tiles: vec![-1.0; n], exempt, motes: vec![], trail: VecDeque::new(), events: vec![], stats: DreamStats::default(),
            reached: false, woke: false, freeze: 0.0, hold_foes: false, call: 0.0, time_limit: limit, loop_t: 0.0, field: vec![], field_cell: (usize::MAX, 0),
            field_age: 9.0, portal_was_open: false, rng, stutter: 0.0, last_view: Vec2::new(0.0, -1.0), idle_t: 0.0, reading: false, tears: vec![], slow_t: 0.0, veil_t: 0.0, haste_t: 0.0, echo_t: 0.0, decoy_t: 0.0, anchor: None,
            pieces_taken: vec![false; dream.pieces.len()], caches_open: vec![false; dream.caches.len()], tokens_taken: vec![false; dream.tokens.len()], wish_done: false,
            visited: vec![false; dream.districts.len()], district: None, checkpoint: start, seen: vec![false; n], seen_t: 9.0, seen_floor: 0,
            floor_total: dream.grid.cells.iter().filter(|c| **c == Cell::Floor).count().max(1), mapped: false,
            chain_n: 0, chain_t: 0.0, best_chain: 0, lit: vec![false; dream.lanterns.len()], meteors: vec![], meteor_t: 0.0, slide: Vec2::ZERO, spring_cd: 0.0, reached_exit: 0, link_t: 0.0, link_cd: 0.0,
            plane: 0, parked: vec![], shift_cd: 0.0, safe_plane: 0, plane_t: 9.0,
            givers: vec![], quests: Default::default(),
            npcs: dream.npcs.iter().map(|n| Npc { kind: n.kind, pos: v3(Dream::center(n.cell), 0.0), cell: n.cell, plane: n.plane, face: 0.0, stage: 0 }).collect(),
            critters: dream.critters.iter().enumerate().map(|(i, c)| {
                let p = v3(Dream::center(c.cell), 0.0);
                Critter { kind: c.kind, pos: p, home: c.cell, to: p, plane: c.plane, wait: (i % 5) as f32 * 0.7, face: i as f32, moving: false, friend: false, phase: i as f32 * 1.7, follow: 0.0 }
            }).collect(),
            talk: None, keepsake_taken: false, note_at: None, note_taken: false, packet_at: None, packet_taken: false, packet_refused: 0.0, effect: None, effect_at: None, effect_taken: false, gray_due: None, gray: None, sight_due: None, sighting: None, visits: 1, secret_at: None, secret_found: false, befriended: 0,
            turns: crate::turns::plan(&dream), turn_i: 0, turn: None,
            fears: vec![], listen: None, heard: None, still_t: 0.0, crumbs: crate::shadow::recorder(start), shadow: None, shadow_motes: vec![], meeting: None, walker: None,
            place_props: vec![], place_coh: 0.0, place_idx: 0, final_room: false, stairs: None, basement: None,
            glide_t: 0.0, sky_t: 0.0, dowse_t: 0.0, revealed: false,
            par: if dream.nightmare { 0.0 } else { crate::route::par_secs(dream.size) }, rift: None, call_acc: 0.0,
            dream,
        };
        s.sort_foes();
        let givers = s.npcs.iter().map(|n| crate::quests::Giver { plane: n.plane, cell: n.cell, name: n.kind.name().to_string(), errand: n.kind != crate::beings::NpcKind::LostOne }).collect();
        s.set_givers(givers);
        // Gilded dreams hand you the shard.
        if s.mods.has_twist(Twist::Gilded) {
            s.shard_taken = false;
        }
        s.refresh_field();
        s
    }

    // ------------------------------------------------------------ queries

    pub fn start_pos(&self) -> Vec3 {
        v3(Dream::center(self.dream.start), 0.0)
    }
    pub fn portal_pos(&self) -> Vec3 {
        v3(Dream::center(self.dream.portal), 0.0)
    }
    pub fn portal_open(&self) -> bool {
        if !self.dream.nightmare {
            return true;
        }
        self.sigils_taken.iter().all(|s| *s) || self.boss.as_ref().map_or(false, |b| b.dead)
    }
    pub fn sight(&self) -> f32 {
        let mut k = 1.0;
        if self.dream.theme.spec().feature == Feature::Lanterns {
            // Deep dark, except near a lantern you have lit.
            let near = self.dream.lanterns.iter().zip(&self.lit).filter(|(_, l)| **l).map(|(c, _)| (v3(Dream::center(*c), 0.0) - self.p.pos).truncate_xz().length()).fold(99.0f32, f32::min);
            k = 0.7 + 0.3 * (1.0 - ((near - 6.0) / 6.0).clamp(0.0, 1.0));
        }
        if self.turn_is(crate::turns::TurnKind::Blackout) {
            k *= 0.55;
        }
        let up = if self.sky_t > 0.0 { 2.5 } else { 1.0 };
        self.mods.sight * k * up * (1.0 - 0.4 * self.fray()) * self.effect.map_or(1.0, |e| e.sight()) * if self.p.flare > 0.0 { 2.0 } else { 1.0 }
    }
    /// How far the dream has frayed for lingering, 0..1.
    pub fn fray(&self) -> f32 {
        if self.par <= 0.0 || self.final_room || self.basement.is_some() {
            return 0.0;
        }
        crate::route::fray(self.t, self.par)
    }
    /// How high SKYLOOK lifts your eyes right now.
    pub fn sky_rise(&self) -> f32 {
        let k = (self.sky_t.min(1.0)).min((SKYLOOK_SECS - self.sky_t).max(0.0) / 0.8).clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k) * 14.0
    }
    /// Where HOMEWARD takes you: the beacon, or where you began.
    pub fn home_cell(&self) -> Pos {
        self.dream.hub.unwrap_or(self.dream.start)
    }
    /// Open the rift: a quick way on, a few steps from where you stand.
    pub fn open_rift(&mut self) {
        if self.rift.is_some() || self.dream.nightmare || self.final_room || self.basement.is_some() || self.dream.exits.is_empty() {
            return;
        }
        let me = cell_of(self.p.pos.x, self.p.pos.z);
        if me.0 < 0 || me.1 < 0 {
            return;
        }
        let here = (me.0 as usize, me.1 as usize);
        let g = &self.dream.grid;
        if here.0 >= g.w || here.1 >= g.h {
            return;
        }
        let dist = g.dists(here);
        let busy: Vec<Pos> = self.dream.exits.iter().map(|e| e.pos).chain(self.dream.pieces.iter().copied()).chain([self.dream.start, self.dream.shard]).collect();
        let mut best: Option<(i32, Pos)> = None;
        for z in 0..g.h {
            for x in 0..g.w {
                let d = dist[g.idx(x, z)];
                if g.cells[g.idx(x, z)] != Cell::Floor || !(2..=4).contains(&d) || busy.contains(&(x, z)) {
                    continue;
                }
                let score = (d - 3).abs();
                if best.map_or(true, |b| score < b.0) {
                    best = Some((score, (x, z)));
                }
            }
        }
        if let Some((_, c)) = best {
            let theme = crate::dream::exit_themes(self.dream.theme, 1, &mut self.rng)[0];
            self.dream.exits.push(Exit { pos: c, theme, door: crate::route::Door::Rift });
            self.rift = Some(self.dream.exits.len() - 1);
        }
    }
    /// Guards on every shard piece: a fight, or a calming, at each. Elites in a hunt.
    pub fn add_guardians(&mut self, elite: bool) {
        if self.dream.nightmare || self.final_room || self.dream.depth < 2 {
            return;
        }
        let g = &self.dream.grid;
        let mut add = vec![];
        for &c in &self.dream.pieces {
            let mut to = c;
            for (dx, dz) in [(2i32, 0i32), (-2, 0), (0, 2), (0, -2), (1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (x, z) = (c.0 as i32 + dx, c.1 as i32 + dz);
                if x >= 0 && z >= 0 && g.at(x, z) == Cell::Floor {
                    to = (x as usize, z as usize);
                    break;
                }
            }
            let kind = if elite || self.dream.depth >= 4 { FoeKind::Stalker } else { FoeKind::Pacer };
            let sp = Spawn { kind, plane: 0, cell: to, to: c, phase: 0.0 };
            add.extend(make_foes(sp, if elite { Elite::Big } else { Elite::None }));
        }
        self.foes.extend(add);
        self.sort_foes();
    }
    /// The shard stays sealed until every piece is found.
    pub fn shard_sealed(&self) -> bool {
        self.pieces_taken.iter().any(|t| !*t)
    }
    /// How much of the dream you have seen (0..1).
    pub fn explored(&self) -> f32 {
        (self.seen_floor as f32 / self.floor_total as f32).min(1.0)
    }
    pub fn tokens_got(&self) -> usize {
        self.tokens_taken.iter().filter(|t| **t).count()
    }
    pub fn pieces_got(&self) -> usize {
        self.pieces_taken.iter().filter(|t| **t).count()
    }
    pub fn caches_got(&self) -> usize {
        self.caches_open.iter().filter(|t| **t).count()
    }
    /// The lucid chain's dust multiplier.
    pub fn chain_mult(&self) -> i32 {
        if self.chain_t > 0.0 { self.chain_n.clamp(1, 5) as i32 } else { 1 }
    }
    fn chain(&mut self) {
        self.chain_n = if self.chain_t > 0.0 { self.chain_n + 1 } else { 1 };
        self.chain_t = CHAIN_TIME;
        self.best_chain = self.best_chain.max(self.chain_n);
    }
    pub fn exit_pos(&self, i: usize) -> Vec3 {
        v3(Dream::center(self.dream.exits[i].pos), 0.0)
    }
    /// Where you should be heading: the nearest shard piece still out there,
    /// then the shard, then the way out once it opens. `None` when there is
    /// nothing to point at (a nightmare before its boss falls).
    pub fn objective(&self) -> Option<Vec3> {
        let me = self.p.pos;
        let flat = |v: Vec3| (v - me).truncate_xz().length();
        if !self.shard_taken && !self.dream.nightmare {
            let piece = self.pieces_taken.iter().zip(&self.dream.pieces).filter(|(t, _)| !**t).map(|(_, c)| v3(Dream::center(*c), 0.0)).min_by(|a, b| flat(*a).total_cmp(&flat(*b)));
            return Some(piece.unwrap_or(self.shard_pos));
        }
        if self.portal_open() {
            return Some(self.nearest_exit().map_or(self.portal_pos(), |(i, _)| self.exit_pos(i)));
        }
        None
    }
    /// Put a note in the dream, at a landmark away from the start.
    pub fn place_note(&mut self) {
        self.note_at = crate::story::spot(&self.dream);
        self.note_taken = false;
    }
    /// Where the unread note lies, for the direction marker to lead to.
    pub fn story_target(&self) -> Option<Vec3> {
        if let Some(b) = self.basement.as_ref() {
            return b.next_step().map(|(_, at)| at);
        }
        let c = self.note_at.filter(|_| !self.note_taken)?;
        Some(v3(Dream::center(c), 0.0))
    }
    /// The ONE thing to do now, as a short line and the spot to head for. The HUD shows
    /// it and the direction marker points at it. Priority: a story beat, shard pieces,
    /// the shard at the beacon, the nightmare's sigils, errands under way, then the way out.
    pub fn next_step(&self) -> Option<(String, Vec3)> {
        if let Some(b) = self.basement.as_ref() {
            return b.next_step();
        }
        if let Some(at) = self.story_target() {
            return Some(("a note is waiting: find it".to_string(), at));
        }
        if let Some(f) = self.meeting.as_ref().filter(|f| f.visible() && !f.leaving) {
            // Someone in this dream wants a word; if they asked a favour, it comes next.
            if let Some(q) = self.quests.of_giver(f.giver) {
                let quest = &self.quests.quests[q];
                match self.quests.stage[q] {
                    crate::quests::Stage::Out(k) => {
                        let m = &quest.marks[k];
                        return Some((format!("{}: {} (for {})", quest.title.to_lowercase(), m.label.to_lowercase(), f.name), v3(Dream::center(m.cell), 0.0)));
                    }
                    crate::quests::Stage::Return => return Some((format!("go back to {}", f.name), f.pos)),
                    _ => {}
                }
            }
            if !f.talked {
                return Some(("someone is standing there: go and speak with them".to_string(), f.pos));
            }
        }
        if self.final_room {
            if let Some(sh) = self.shadow.as_ref().filter(|s| s.visible()) {
                return Some(("the shadow is waiting: go and speak to it".to_string(), sh.pos));
            }
        }
        let me = self.p.pos;
        let flat = |v: Vec3| (v - me).truncate_xz().length();
        let nearest = |it: Vec<Vec3>| it.into_iter().min_by(|a, b| flat(*a).total_cmp(&flat(*b)));
        if !self.shard_taken && !self.dream.nightmare {
            let pieces: Vec<Vec3> = self.pieces_taken.iter().zip(&self.dream.pieces).filter(|(t, _)| !**t).map(|(_, c)| v3(Dream::center(*c), 0.0)).collect();
            if let Some(c) = nearest(pieces) {
                return Some((format!("gather the shard pieces ({}/{})", self.pieces_got(), self.dream.pieces.len()), c));
            }
            let line = if self.dream.hub.is_some() { "take the shard at the beacon" } else { "find the shard" };
            return Some((line.to_string(), self.shard_pos));
        }
        if self.dream.nightmare && !self.portal_open() {
            let s: Vec<Vec3> = self.sigils_taken.iter().zip(&self.dream.sigils).filter(|(t, _)| !**t).map(|(_, c)| v3(Dream::center(*c), 0.0)).collect();
            let n = self.sigils_taken.iter().filter(|s| **s).count();
            return nearest(s).map(|c| (format!("take the sigils ({n}/{}) or strike the hunter", self.sigils_taken.len()), c));
        }
        let errands = self.quests.targets(&self.givers);
        if let Some(c) = nearest(errands.iter().map(|(_, _, c)| v3(Dream::center(*c), 0.0)).collect()) {
            if let Some((q, pl, _)) = errands.iter().find(|(_, _, e)| v3(Dream::center(*e), 0.0) == c) {
                let line = self.quests.log_lines(&self.dream.planes).into_iter().nth(errands.iter().position(|x| x.0 == *q).unwrap_or(0)).unwrap_or_default();
                let hint = if *pl as usize != self.plane && !self.dream.planes.is_empty() { " · shift sides" } else { "" };
                return Some((format!("{}{hint}", line.to_lowercase()), c));
            }
        }
        if self.portal_open() {
            return Some(("the way out is open: step into the portal".to_string(), self.nearest_exit().map_or(self.portal_pos(), |(i, _)| self.exit_pos(i))));
        }
        None
    }
    /// How far into tonight's sleep this moment is (see `sleep`).
    pub fn sleep_units(&self) -> f32 {
        crate::sleep::units(self.dream.depth, self.t)
    }
    pub fn sleep_stage(&self) -> crate::sleep::Stage {
        crate::sleep::stage_at(self.sleep_units())
    }
    /// The exit nearest to you.
    pub fn nearest_exit(&self) -> Option<(usize, f32)> {
        self.dream.exits.iter().enumerate().map(|(i, e)| (i, (v3(Dream::center(e.pos), 0.0) - self.p.pos).truncate_xz().length())).min_by(|a, b| a.1.total_cmp(&b.1))
    }
    /// The level you are on: 1 sky, 0 the dream (any side), -1 the underworld.
    pub fn level(&self) -> i8 {
        self.dream.planes.get(self.plane).map_or(0, |p| p.level)
    }
    /// Whose look the plane you are on wears.
    pub fn look(&self) -> Theme {
        self.dream.planes.get(self.plane).map_or(self.dream.theme, |p| p.look)
    }
    /// The dream's spec, dressed in the current plane's colours.
    pub fn look_spec(&self) -> Spec {
        let real = self.dream.theme.spec();
        if let Some(b) = self.basement.as_ref() {
            let (floor, wall, light, fog) = crate::basement::wing_palette(b.wing_f);
            return Spec { floor, wall, accent: light, fog, sky_top: [fog[0] * 0.6, fog[1] * 0.6, fog[2] * 0.8], sky: false, ..real };
        }
        if self.final_room {
            // The place as it really is: its own colours, a warm dim room, a dark sky.
            let info = &crate::place::INFOS[self.place_idx.min(crate::place::INFOS.len() - 1)];
            let sc = |c: [f32; 3], k: f32| [c[0] * k, c[1] * k, c[2] * k];
            return Spec { floor: sc(info.col, 0.55), wall: sc(info.col, 0.8), accent: info.accent, fog: [0.16, 0.12, 0.14], sky_top: [0.08, 0.07, 0.14], sky: false, ..real };
        }
        if self.plane == 0 {
            return real;
        }
        let l = self.look().spec();
        let dark = if self.level() < 0 { 0.6 } else { 1.0 };
        let sc = |c: [f32; 3], k: f32| [c[0] * k, c[1] * k, c[2] * k];
        Spec { floor: sc(l.floor, dark), wall: sc(l.wall, dark), accent: l.accent, fog: sc(l.fog, dark), sky_top: sc(l.sky_top, dark), pattern: l.pattern, mood: l.mood, ..real }
    }
    pub fn plane_name(&self) -> Option<&str> {
        if self.dream.planes.is_empty() { None } else { Some(&self.dream.planes[self.plane].name) }
    }
    /// Can the dreamer shift right now, and to which side?
    pub fn shift_target(&self) -> Option<usize> {
        if self.dream.planes.is_empty() || self.level() != 0 {
            return None;
        }
        let sides = crate::planes::sides(&self.dream.planes);
        let i = sides.iter().position(|&s| s == self.plane)?;
        Some(sides[(i + 1) % sides.len()]).filter(|&s| s != self.plane)
    }
    /// The lift under you, if you stand on one.
    pub fn lift_here(&self) -> Option<usize> {
        let pl = self.dream.planes.get(self.plane)?;
        let (cx, cz) = cell_of(self.p.pos.x, self.p.pos.z);
        if cx < 0 || cz < 0 {
            return None;
        }
        let here = (cx as usize, cz as usize);
        if !pl.lifts.contains(&here) {
            return None;
        }
        crate::planes::lift_to(&self.dream.planes, self.plane)
    }
    /// Debug: stand on plane `k`, on the floor nearest to where you are.
    pub fn debug_plane(&mut self, k: usize) {
        if k >= self.dream.planes.len() {
            return;
        }
        self.set_plane(k);
        let g = &self.dream.grid;
        let (cx, cz) = cell_of(self.p.pos.x, self.p.pos.z);
        let best = (0..g.cells.len()).filter(|&i| g.cells[i] == Cell::Floor).min_by_key(|&i| ((i % g.w) as i32 - cx).abs() + ((i / g.w) as i32 - cz).abs());
        if let Some(i) = best {
            self.p.pos = v3(Dream::center((i % g.w, i / g.w)), 0.0);
            self.p.last_safe = self.p.pos;
            self.safe_plane = k;
        }
    }
    fn set_plane(&mut self, k: usize) {
        if k == self.plane || k >= self.dream.planes.len() {
            return;
        }
        self.plane = k;
        self.dream.grid = self.dream.planes[k].grid.clone();
        self.plane_t = 0.0;
        self.p.leech = None;
        self.field_age = 9.0;
        self.sort_foes();
    }
    /// Only the foes of your plane are awake.
    fn sort_foes(&mut self) {
        let mut all = std::mem::take(&mut self.foes);
        all.append(&mut self.parked);
        let plane = self.plane as u8;
        for f in all {
            if f.spawn.plane == plane || self.dream.planes.is_empty() {
                self.foes.push(f);
            } else {
                self.parked.push(f);
            }
        }
    }

    // ------------------------------------------------------------ turns

    pub fn turn_is(&self, k: crate::turns::TurnKind) -> bool {
        self.turn.as_ref().map_or(false, |t| t.kind == k)
    }
    /// The dream's own ground (plane 0), whatever plane you stand on.
    fn base_grid(&self) -> &crate::dream::Grid {
        if self.dream.planes.is_empty() { &self.dream.grid } else { &self.dream.planes[0].grid }
    }
    /// What a runaway turn chases: the next piece, or the shard itself.
    fn runaway(&self) -> Option<(Option<usize>, Pos)> {
        if self.shard_taken {
            return None;
        }
        if let Some(i) = self.pieces_taken.iter().position(|t| !*t) {
            return Some((Some(i), self.dream.pieces[i]));
        }
        if self.dream.pieces.is_empty() { Some((None, self.dream.shard)) } else { None }
    }
    /// Debug: start the dream's next turn now.
    pub fn debug_turn(&mut self) {
        if self.turn_i < self.turns.len() {
            self.start_turn();
        }
    }
    fn turns_step(&mut self, dt: f32) {
        use crate::turns::TurnKind;
        if let Some(t) = self.turn.as_mut() {
            t.left -= dt;
            if t.left <= 0.0 {
                let k = t.kind;
                self.turn = None;
                self.events.push(Ev::TurnEnd);
                // The held breath lets go.
                if k == TurnKind::Hush {
                    self.spawn_hunters(1 + (self.dream.depth >= 5) as usize);
                }
            }
        }
        if self.turn.is_none() && self.turn_i < self.turns.len() && !self.shard_taken && self.level() == 0 {
            // The first turn comes with the first piece (when there is more than one);
            // in a dream of one piece or none, once you have looked around a little.
            // A second turn comes with time, since the pieces are few and quick now.
            let fire = if self.turn_i > 0 {
                self.t >= self.par.max(60.0) * 0.45
            } else if self.dream.pieces.len() <= 1 {
                self.explored() >= 0.3 || self.t >= 30.0
            } else {
                self.pieces_got() >= 1 && self.shard_sealed()
            };
            if fire {
                self.start_turn();
            }
        }
        // The runaway darts off when you come close.
        let flight = self.turn.as_ref().map_or(false, |t| t.kind == TurnKind::Flight && t.hops > 0);
        if flight && self.plane == 0 {
            if let Some((idx, at)) = self.runaway() {
                let d = (v3(Dream::center(at), 0.0) - self.p.pos).truncate_xz().length();
                if d < 5.0 {
                    if let Some(to) = self.flee_cell(at) {
                        match idx {
                            Some(i) => self.dream.pieces[i] = to,
                            None => {
                                self.dream.shard = to;
                                self.shard_pos = v3(Dream::center(to), 0.9);
                            }
                        }
                        self.events.push(Ev::Flee);
                    }
                    let t = self.turn.as_mut().unwrap();
                    t.hops -= 1;
                    if t.hops == 0 {
                        t.left = t.left.min(1.5);
                    }
                }
            } else {
                self.turn = None;
                self.events.push(Ev::TurnEnd);
            }
        }
    }
    fn start_turn(&mut self) {
        use crate::turns::TurnKind;
        let tn = self.turns[self.turn_i].clone();
        self.turn_i += 1;
        let secs = tn.kind.secs();
        self.turn = Some(ActiveTurn { kind: tn.kind, title: tn.title, line: tn.line, left: secs, total: secs, hops: 3 });
        self.events.push(Ev::Turn(tn.kind));
        match tn.kind {
            TurnKind::Hush => self.freeze = self.freeze.max(secs),
            TurnKind::Hunt => self.spawn_hunters(2 + (self.dream.size == crate::dream::Size::Vast) as usize),
            TurnKind::Bloom => {
                let w = self.dream.grid.w;
                let mut marks: Vec<Pos> = self.dream.caches.clone();
                marks.extend(self.dream.tokens.iter().copied());
                marks.extend(self.dream.pieces.iter().copied());
                for c in marks {
                    self.seen[c.1 * w + c.0] = true;
                }
                for k in 0..6 {
                    let a = k as f32 * std::f32::consts::TAU / 6.0;
                    let pos = self.p.pos + Vec3::new(a.cos() * 2.5, 0.0, a.sin() * 2.5);
                    self.motes.push(Mote { pos, life: 20.0 });
                }
            }
            TurnKind::Bleed => {
                let (cx, cz) = cell_of(self.p.pos.x, self.p.pos.z);
                if let Some(to) = self.shift_target() {
                    if self.dream.planes[to].grid.floor(cx, cz) {
                        self.set_plane(to);
                        self.p.iframes = self.p.iframes.max(1.0);
                        self.events.push(Ev::Shift);
                    }
                }
            }
            TurnKind::Reshuffle => {
                // A hidden memory near the heart of the dream.
                let from = self.dream.hub.unwrap_or(self.dream.start);
                let g = self.base_grid();
                let d = g.dists(from);
                let taken: Vec<Pos> = self.dream.caches.iter().chain(&self.dream.tokens).chain(&self.dream.pieces).chain(self.dream.exits.iter().map(|e| &e.pos)).copied().chain([self.dream.shard, self.dream.start]).collect();
                let w = g.w;
                let spot = (0..d.len()).filter(|&i| d[i] >= 2 && d[i] <= 5 && !taken.contains(&(i % w, i / w))).min_by_key(|&i| d[i]);
                if let Some(i) = spot {
                    let c = (i % w, i / w);
                    self.dream.caches.push(c);
                    self.dream.cache_plane.push(0);
                    self.caches_open.push(false);
                    self.seen[i] = true;
                }
            }
            _ => {}
        }
    }
    /// Where the runaway goes: somewhere it can walk to, away from you.
    fn flee_cell(&mut self, from: Pos) -> Option<Pos> {
        let g = self.base_grid();
        let d = g.dists(from);
        let w = g.w;
        let (px, pz) = cell_of(self.p.pos.x, self.p.pos.z);
        let busy: Vec<Pos> = self.dream.exits.iter().map(|e| e.pos).chain([self.dream.start, self.dream.portal]).chain(self.dream.pieces.iter().copied()).collect();
        let mut best: Vec<(i32, Pos)> = (0..d.len())
            .filter(|&i| d[i] >= 6 && d[i] <= 14)
            .map(|i| (i % w, i / w))
            .filter(|c| !busy.contains(c) && !self.dream.springs.contains(c))
            .map(|c| ((c.0 as i32 - px).abs() + (c.1 as i32 - pz).abs(), c))
            .filter(|(m, _)| *m >= 7)
            .collect();
        if best.is_empty() {
            return None;
        }
        best.sort_by_key(|b| -b.0);
        let n = best.len().min(6);
        Some(best[self.rng.below(n)].1)
    }
    /// New foes come for you, from out of sight.
    fn spawn_hunters(&mut self, n: usize) {
        let (px, pz) = cell_of(self.p.pos.x, self.p.pos.z);
        let g = self.base_grid();
        let (w, h) = (g.w as i32, g.h as i32);
        if px < 0 || pz < 0 || px >= w || pz >= h || !g.floor(px, pz) {
            return;
        }
        let d = g.dists((px as usize, pz as usize));
        let gw = g.w;
        let cand: Vec<Pos> = (0..d.len()).filter(|&i| d[i] >= 12 && d[i] <= 18).map(|i| (i % gw, i / gw)).collect();
        if cand.is_empty() {
            return;
        }
        for _ in 0..n {
            let c = cand[self.rng.below(cand.len())];
            let elite = if self.dream.depth >= 4 { Elite::Fast } else { Elite::None };
            let s = Spawn { kind: FoeKind::Stalker, plane: 0, cell: c, to: c, phase: 0.0 };
            let f = make_foe(s, elite);
            if self.plane == 0 || self.dream.planes.is_empty() { self.foes.push(f) } else { self.parked.push(f) }
        }
    }

    fn planes_step(&mut self, inp: &Input, dt: f32) -> bool {
        self.shift_cd = (self.shift_cd - dt).max(0.0);
        self.plane_t += dt;
        if self.dream.planes.is_empty() {
            return false;
        }
        if inp.shift && self.shift_cd <= 0.0 {
            self.shift_cd = 0.5;
            match self.shift_target() {
                Some(to) if self.dream.planes[to].grid.floor(cell_of(self.p.pos.x, self.p.pos.z).0, cell_of(self.p.pos.x, self.p.pos.z).1) => {
                    self.set_plane(to);
                    self.p.iframes = self.p.iframes.max(0.6);
                    self.events.push(Ev::Shift);
                }
                _ => self.events.push(Ev::ShiftFail),
            }
        }
        // Jumping on an updraft or a root carries you to the next level.
        if inp.jump && self.p.grounded {
            if let Some(to) = self.lift_here() {
                let up = self.dream.planes[to].level > self.level();
                self.set_plane(to);
                self.p.pos.y = if up { 0.0 } else { crate::planes::LEVEL_H * 0.5 };
                self.p.vy = if up { JUMP_V * 1.1 } else { 0.0 };
                self.p.grounded = false;
                self.p.iframes = self.p.iframes.max(1.0);
                self.events.push(if up { Ev::Rise } else { Ev::Sink });
                return true;
            }
        }
        false
    }
    /// The character close enough to talk to.
    pub fn npc_near(&self) -> Option<usize> {
        let me = self.p.pos;
        let look = self.last_view.normalize_or_zero();
        // Within reach, the one you are looking at wins over the one merely nearest.
        let score = |n: &Npc| {
            let to = (n.pos - me).truncate_xz();
            let d = to.length();
            (d, d + (1.0 - look.dot(to.normalize_or_zero())) * 1.5)
        };
        self.npcs.iter().enumerate().filter(|(_, n)| n.plane as usize == self.plane).map(|(i, n)| (i, score(n))).filter(|(_, (d, _))| *d < 2.6).min_by(|a, b| a.1 .1.total_cmp(&b.1 .1)).map(|x| x.0)
    }

    /// The dreamer close enough to speak to.
    pub fn figure_near(&self) -> Option<&crate::meet::Figure> {
        let f = self.meeting.as_ref().filter(|f| f.visible() && !f.leaving)?;
        (self.plane == 0 && (f.pos - self.p.pos).truncate_xz().length() < 3.0).then_some(f)
    }

    /// Put another dreamer in the dream: where they stand, and (if there is
    /// one to ask) the favour they hang on the errand system. Returns false
    /// when the dream has no room for them.
    pub fn add_dreamer(&mut self, dr: &crate::lore::Dreamer, with_favour: bool) -> bool {
        let avoid: Vec<Pos> = self.npcs.iter().map(|n| n.cell).chain(self.note_at).chain(self.place_props.iter().map(|p| p.cell)).collect();
        let Some(cell) = crate::meet::place(&self.dream, dr.weight, self.dream.seed ^ dr.id as u64, &avoid) else { return false };
        let giver = self.givers.len();
        self.givers.push(crate::quests::Giver { plane: 0, cell, name: dr.name.to_uppercase(), errand: true });
        if with_favour {
            let mut taken: Vec<Pos> = vec![cell, self.dream.start, self.dream.portal, self.dream.shard];
            taken.extend(self.dream.exits.iter().map(|e| e.pos));
            taken.extend(self.dream.pieces.iter().copied());
            taken.extend(self.dream.caches.iter().copied());
            taken.extend(self.dream.tokens.iter().copied());
            taken.extend(avoid.iter().copied());
            if let Some(q) = crate::quests::favour(&self.dream, giver, cell, dr, &taken, self.dream.seed) {
                self.quests.push(q);
            }
        }
        let (px, pz) = Dream::center(self.dream.start);
        let pos = v3(Dream::center(cell), 0.0);
        self.meeting = Some(crate::meet::Figure { id: dr.id, name: dr.name.clone(), look: crate::meet::look(dr), pos, cell, face: (px - pos.x).atan2(pz - pos.z), giver, talked: false, fade: 1.0, leaving: false });
        true
    }

    /// Where their favour stands, for the talk.
    pub fn favour_state(&self, giver: usize) -> crate::meet::Fav {
        use crate::quests::Stage;
        let Some(q) = self.quests.of_giver(giver) else { return crate::meet::Fav::None };
        let quest = &self.quests.quests[q];
        match self.quests.stage[q] {
            Stage::Offered => crate::meet::Fav::Offer(quest.ask.clone()),
            Stage::Out(_) => crate::meet::Fav::Open(quest.nudge.clone()),
            Stage::Return => crate::meet::Fav::Ready(quest.thanks.clone()),
            Stage::Done => crate::meet::Fav::None,
        }
    }

    fn update_dreamers(&mut self, inp: &Input, dt: f32) {
        let me = self.p.pos;
        if let Some(f) = self.meeting.as_mut() {
            let to = me - f.pos;
            if to.truncate_xz().length() < 9.0 && !f.leaving {
                let want = to.x.atan2(to.z);
                let mut d = want - f.face;
                while d > std::f32::consts::PI {
                    d -= std::f32::consts::TAU;
                }
                while d < -std::f32::consts::PI {
                    d += std::f32::consts::TAU;
                }
                f.face += d * (1.0 - (-dt * 2.5).exp());
            }
            if f.leaving {
                f.fade = (f.fade - dt / 2.5).max(0.0);
            }
        }
        if inp.talk && self.talk.is_none() {
            if let Some(id) = self.figure_near().map(|f| f.id) {
                self.events.push(Ev::Meet(id));
            }
        }
        if let Some(w) = self.walker.as_mut() {
            w.update(dt, me, self.p.dir, &self.dream.grid);
            if w.done() {
                self.walker = None;
            }
        }
    }

    fn update_beings(&mut self, inp: &Input, dt: f32) {
        use crate::beings::{CritterKind, NpcKind};
        let me = self.p.pos;
        // ---- talking
        if let Some(tk) = &self.talk {
            let n = &self.npcs[tk.npc];
            if (n.pos - me).truncate_xz().length() > 4.5 || n.plane as usize != self.plane {
                self.talk = None;
            }
        }
        if inp.talk {
            if let Some(tk) = self.talk.as_mut() {
                tk.line += 1;
                if tk.line >= tk.lines.len() {
                    let i = tk.npc;
                    self.talk = None;
                    self.finish_talk(i);
                    self.talk_errand(i);
                } else {
                    self.events.push(Ev::Talk);
                }
            } else if let Some(i) = self.npc_near() {
                let n = &self.npcs[i];
                let mut rng = Rng::new(self.dream.seed ^ (i as u64 * 977) ^ (n.stage as u64 * 31) ^ (self.t as u64));
                let mut lines = crate::beings::lines(n.kind, &self.dream, n.stage, n.cell, self.keepsake_taken, &mut rng);
                // And their errand, if they have one.
                if let Some(l) = self.quests.peek(i) {
                    lines.push(l);
                }
                self.talk = Some(Talk { npc: i, lines, line: 0 });
                self.events.push(Ev::Talk);
            }
        }
        if self.talk.is_some() {
            // The dream holds its breath while you listen.
            self.freeze = self.freeze.max(0.1);
        }
        // Characters turn to face you.
        for n in self.npcs.iter_mut() {
            let to = me - n.pos;
            if to.truncate_xz().length() < 8.0 {
                let want = to.x.atan2(to.z);
                let mut d = want - n.face;
                while d > std::f32::consts::PI {
                    d -= std::f32::consts::TAU;
                }
                while d < -std::f32::consts::PI {
                    d += std::f32::consts::TAU;
                }
                n.face += d * (1.0 - (-dt * 3.0).exp());
            }
        }
        // ---- the keepsake
        if let Some((k, pl)) = self.dream.keepsake {
            if !self.keepsake_taken && pl as usize == self.plane && (v3(Dream::center(k), 0.0) - me).truncate_xz().length() < 1.3 && me.y < 2.5 {
                self.keepsake_taken = true;
                self.events.push(Ev::Keepsake);
            }
        }
        // ---- wildlife
        let plane = self.plane as u8;
        let grid = &self.dream.grid;
        for i in 0..self.critters.len() {
            let c = &mut self.critters[i];
            if c.plane != plane {
                continue;
            }
            c.phase += dt;
            let kind = c.kind;
            let to_me = (me - c.pos).truncate_xz();
            let dist = to_me.length();
            let mut speed = kind.speed();
            if kind.skittish() && dist < 3.5 {
                // Startled: away from you, if there is ground that way.
                let away = -to_me.normalize_or_zero() * 3.0;
                let t = c.pos + Vec3::new(away.x, 0.0, away.y);
                let (tx, tz) = cell_of(t.x, t.z);
                if grid.floor(tx, tz) {
                    c.to = t;
                    c.wait = 0.0;
                }
                speed *= 1.6;
            } else if kind.curious() && (c.follow > 0.0 || dist < 3.0) && dist < 9.0 {
                if c.follow <= 0.0 {
                    c.follow = 8.0;
                }
                c.follow -= dt;
                if dist > 2.2 {
                    c.to = me - Vec3::new(to_me.x, 0.0, to_me.y).normalize_or_zero() * 1.8;
                    c.to.y = 0.0;
                }
            }
            let d = (c.to - c.pos).truncate_xz();
            if d.length() > 0.15 {
                let step = d.normalize() * (speed * dt).min(d.length());
                let n = c.pos + Vec3::new(step.x, 0.0, step.y);
                let (nx, nz) = cell_of(n.x, n.z);
                if grid.floor(nx, nz) || kind == CritterKind::Wisp || kind == CritterKind::Flutter {
                    c.pos = n;
                    c.face = step.x.atan2(step.y);
                    c.moving = true;
                } else {
                    c.to = c.pos;
                }
            } else {
                c.moving = false;
                c.wait -= dt;
                if c.wait <= 0.0 {
                    // Somewhere new, not far from home.
                    let r = kind.range();
                    let h = (self.t * 13.7 + i as f32 * 7.3).sin().abs();
                    let h2 = (self.t * 5.1 + i as f32 * 3.1).cos().abs();
                    let (hx, hz) = (c.home.0 as i32 + ((h * 2.0 - 1.0) * r as f32) as i32, c.home.1 as i32 + ((h2 * 2.0 - 1.0) * r as f32) as i32);
                    if grid.floor(hx, hz) {
                        c.to = v3(Dream::center((hx as usize, hz as usize)), 0.0);
                    }
                    c.wait = 1.5 + h * 3.0;
                }
            }
            // Touch a creature that is not running from you, and it remembers you.
            if !c.friend && dist < 1.2 && !(kind.skittish() && c.moving) {
                c.friend = true;
                self.befriended += 1;
                self.events.push(Ev::Befriend);
            }
        }
        let _ = NpcKind::Keeper;
    }

    fn finish_talk(&mut self, i: usize) {
        use crate::beings::NpcKind;
        let kind = self.npcs[i].kind;
        let stage = self.npcs[i].stage;
        let reveal = |s: &mut Sim, c: Pos, r: i32| {
            let w = s.dream.grid.w as i32;
            let h = s.dream.grid.h as i32;
            for z in (c.1 as i32 - r).max(0)..=(c.1 as i32 + r).min(h - 1) {
                for x in (c.0 as i32 - r).max(0)..=(c.0 as i32 + r).min(w - 1) {
                    let k = (z * w + x) as usize;
                    if k < s.seen.len() {
                        s.seen[k] = true;
                    }
                }
            }
        };
        match (kind, stage) {
            (NpcKind::Keeper, 0) => {
                for p in self.dream.pieces.clone() {
                    reveal(self, p, 2);
                }
                self.npcs[i].stage = 2;
                self.events.push(Ev::Gift(kind));
            }
            (NpcKind::Cartographer, 0) => {
                let ds: Vec<Pos> = self.dream.districts.iter().enumerate().filter(|(k, _)| !self.visited.get(*k).copied().unwrap_or(true)).map(|(_, d)| d.anchor).take(2).collect();
                let ds = if ds.is_empty() { vec![self.npcs[i].cell] } else { ds };
                for c in ds {
                    reveal(self, c, 10);
                }
                self.npcs[i].stage = 2;
                self.events.push(Ev::Gift(kind));
            }
            (NpcKind::LostOne, 0) => {
                self.npcs[i].stage = 1;
            }
            (NpcKind::LostOne, 1) if self.keepsake_taken => {
                self.npcs[i].stage = 2;
                self.events.push(Ev::Gift(kind));
            }
            (NpcKind::Sleeper, 0) => {
                { let u = self.unit(); self.p.lucid.steady(u); }
                self.npcs[i].stage = 2;
                self.events.push(Ev::Gift(kind));
            }
            (NpcKind::Ferryman, 0) => {
                let mut cs: Vec<Pos> = self.dream.caches.iter().enumerate().filter(|(k, _)| self.dream.cache_plane.get(*k).map_or(false, |p| *p > 0)).map(|c| *c.1).collect();
                cs.extend(self.dream.tokens.iter().enumerate().filter(|(k, _)| self.dream.token_plane.get(*k).map_or(false, |p| *p > 0)).map(|c| *c.1));
                for c in cs {
                    reveal(self, c, 1);
                }
                self.npcs[i].stage = 2;
                self.events.push(Ev::Gift(kind));
            }
            _ => {}
        }
    }

    pub fn belt_at(&self, cx: i32, cz: i32) -> u8 {
        if self.level() != 0 {
            return 0;
        }
        self.cell_idx(cx, cz).map_or(0, |i| self.dream.belts.get(i).copied().unwrap_or(0))
    }
    fn cell_idx(&self, cx: i32, cz: i32) -> Option<usize> {
        if cx < 0 || cz < 0 || cx >= self.dream.grid.w as i32 || cz >= self.dream.grid.h as i32 {
            None
        } else {
            Some(cz as usize * self.dream.grid.w + cx as usize)
        }
    }
    /// Is this floor cell currently gone (crumbled, sunk or dissolved)?
    pub fn gone(&self, cx: i32, cz: i32) -> bool {
        let Some(i) = self.cell_idx(cx, cz) else { return false };
        match self.dream.theme.spec().feature {
            Feature::Crumble => self.tiles[i] >= CRUMBLE_AT,
            Feature::Dissolve => self.tiles[i] >= 0.6,
            Feature::Sinking => {
                if self.exempt[i] {
                    return false;
                }
                let h = ((cx * 73 + cz * 151) % 97) as f32 * 0.13;
                (self.t * 0.55 + h).sin() > 0.86
            }
            _ => false,
        }
    }
    pub fn gate_closed(&self, g: &Gate) -> bool {
        (self.t * 1.1 + g.phase).sin() < -0.25
    }
    fn blocked(&self, cx: i32, cz: i32, cur: (i32, i32)) -> bool {
        match self.dream.grid.at(cx, cz) {
            Cell::Wall => return true,
            _ => {}
        }
        if (cx, cz) != cur && self.level() == 0 {
            for g in &self.dream.gates {
                if self.gate_closed(g) && g.cells.contains(&(cx as usize, cz as usize)) {
                    return true;
                }
            }
        }
        false
    }
    pub fn supported(&self, x: f32, z: f32) -> bool {
        let (cx, cz) = cell_of(x, z);
        self.dream.grid.floor(cx, cz) && !self.gone(cx, cz)
    }
    fn solid_at(&self, x: f32, z: f32, cur: (i32, i32)) -> bool {
        for (ox, oz) in [(-RADIUS, -RADIUS), (RADIUS, -RADIUS), (-RADIUS, RADIUS), (RADIUS, RADIUS)] {
            let (cx, cz) = cell_of(x + ox, z + oz);
            if self.blocked(cx, cz, cur) {
                return true;
            }
        }
        false
    }

    fn refresh_field(&mut self) {
        let (cx, cz) = cell_of(self.p.pos.x, self.p.pos.z);
        if cx < 0 || cz < 0 {
            return;
        }
        let c = (cx as usize, cz as usize);
        if c.0 >= self.dream.grid.w || c.1 >= self.dream.grid.h || !self.dream.grid.floor(cx, cz) {
            return;
        }
        if c != self.field_cell || self.field_age > 0.6 {
            self.field = self.dream.grid.dists(c);
            self.field_cell = c;
            self.field_age = 0.0;
        }
    }

    // ------------------------------------------------------------ step

    /// Who can give errands here. Their errands are made from the dream's seed,
    /// so the same dream always asks the same things.
    pub fn set_givers(&mut self, givers: Vec<crate::quests::Giver>) {
        let qs = crate::quests::make_quests(&self.dream, &givers, self.dream.seed);
        self.givers = givers;
        self.quests = crate::quests::QuestLog::new(qs);
    }

    /// Talk to giver `i` about their errand: what they say, if they have one.
    pub fn talk_errand(&mut self, i: usize) -> Option<String> {
        let t = self.quests.talk(i)?;
        if let Some(ev) = t.ev {
            if let crate::quests::QuestEv::Done(_, r) = ev {
                { let u = self.unit() * r.nerve as f32; self.p.lucid.steady(u); }
            }
            self.events.push(Ev::Quest(ev));
        }
        Some(t.line)
    }

    pub fn take_events(&mut self) -> Vec<Ev> {
        std::mem::take(&mut self.events)
    }

    pub fn step(&mut self, inp: &Input, dt: f32) {
        // Keep the physics stable whatever the frame time.
        let mut left = dt.min(0.25);
        while left > 0.0 {
            let h = left.min(1.0 / 60.0);
            self.step_once(inp, h);
            left -= h;
        }
    }

    fn step_once(&mut self, inp: &Input, dt: f32) {
        if self.reached {
            return;
        }
        self.t += dt;
        if let Some(b) = self.basement.as_mut() {
            b.update(self.p.pos, dt);
            self.p.lucid.v = self.p.lucid.v.max(0.8);
        }
        self.field_age += dt;
        if inp.view.length() > 0.01 {
            self.last_view = inp.view;
        }
        if inp.mv.length() > 0.05 || inp.jump || inp.strike || inp.shift || inp.ability.iter().any(|a| *a) {
            self.idle_t = 0.0;
        } else {
            self.idle_t += dt;
        }
        let feature = self.dream.theme.spec().feature;
        // Timers.
        let p = &mut self.p;
        for c in p.cd.iter_mut() {
            *c = (*c - dt).max(0.0);
        }
        p.iframes = (p.iframes - dt).max(0.0);
        p.dash = (p.dash - dt).max(0.0);
        p.phase = (p.phase - dt).max(0.0);
        p.float_t = (p.float_t - dt).max(0.0);
        p.flare = (p.flare - dt).max(0.0);
        p.swing = (p.swing - dt).max(0.0);
        p.strike_cd = (p.strike_cd - dt).max(0.0);
        self.freeze = (self.freeze - dt).max(0.0);
        self.call = (self.call - dt).max(0.0);
        // Stuttering dreams freeze foes for a second every few seconds.
        if self.mods.has_twist(Twist::Frozen) {
            self.stutter += dt;
            if self.stutter > 5.0 {
                self.stutter = 0.0;
                self.freeze = self.freeze.max(1.0);
            }
        }
        self.refresh_field();

        if inp.hands {
            let moving = self.p.moving;
            self.p.lucid.start_hands(moving);
        }
        // ---- abilities and strike
        for slot in 0..SLOTS {
            if inp.ability[slot] {
                self.use_ability(slot);
            }
        }
        if inp.strike && self.p.strike_cd <= 0.0 {
            let echo = self.echo_t > 0.0;
            self.do_strike();
            if echo {
                self.echo_t = 0.0;
                self.do_strike();
            }
        }

        // ---- planes, then movement (you stand still to listen)
        let held = if inp.calm && self.listen_target().is_some() { Input { mv: Vec2::ZERO, ..*inp } } else { *inp };
        let inp = &held;
        if self.planes_step(inp, dt) {
            let calm = Input { jump: false, ..*inp };
            self.move_player(&calm, dt, feature);
        } else {
            self.move_player(inp, dt, feature);
        }

        // ---- tiles
        match feature {
            Feature::Crumble | Feature::Dissolve => {
                let (cx, cz) = cell_of(self.p.pos.x, self.p.pos.z);
                if self.p.grounded {
                    if let Some(i) = self.cell_idx(cx, cz) {
                        if !self.exempt[i] && self.tiles[i] < 0.0 {
                            self.tiles[i] = 0.0;
                            self.events.push(Ev::Crumble);
                        }
                    }
                }
                let back = if feature == Feature::Dissolve { 5.0 } else { CRUMBLE_BACK };
                for t in self.tiles.iter_mut() {
                    if *t >= 0.0 {
                        *t += dt;
                        if *t >= back {
                            *t = -1.0;
                        }
                    }
                }
            }
            _ => {}
        }

        // ---- warp pads
        self.pad_cd = (self.pad_cd - dt).max(0.0);
        if self.pad_cd <= 0.0 && self.p.grounded && self.plane == 0 {
            let here = self.p.pos;
            let mut to = None;
            for &(a, b) in &self.dream.pads {
                for (from, dest) in [(a, b), (b, a)] {
                    let c = Dream::center(from);
                    if (here - v3(c, 0.0)).truncate_xz().length() < 0.9 {
                        to = Some(dest);
                    }
                }
            }
            if let Some(dest) = to {
                let c = Dream::center(dest);
                self.p.pos = v3(c, 0.0);
                self.pad_cd = 1.4;
                self.p.last_safe = self.p.pos;
                self.events.push(Ev::Teleported);
            }
        }
        // ---- trail for mimics and echo
        self.trail.push_back((self.t, self.p.pos));
        while self.trail.front().map_or(false, |f| f.0 < self.t - MIMIC_DELAY.max(ECHO_DELAY) - 1.0) {
            self.trail.pop_front();
        }

        // ---- breadcrumbs, listening, the shadow
        self.crumbs.record(self.p.pos);
        self.update_calm(inp, dt);
        self.update_shadow(inp, dt);

        // ---- foes, boss
        self.update_foes(dt);
        self.update_extras(dt);
        self.gray_step(dt);
        self.update_boss(dt);

        // ---- pickups
        self.update_pickups(dt);
        self.update_beings(inp, dt);
        self.update_dreamers(inp, dt);
        self.turns_step(dt);
        self.update_world(dt, feature);
        self.lucid_step(dt);

        // ---- loop feature
        if feature == Feature::Loop {
            self.loop_t += dt;
            if self.loop_t >= self.loop_period() {
                self.loop_t = 0.0;
                self.stats.loops += 1;
                self.events.push(Ev::LoopReset);
                self.reset_positions();
            }
        }

        // ---- portal
        let open = self.portal_open();
        if open && !self.portal_was_open && self.dream.nightmare {
            self.events.push(Ev::PortalOpen);
        }
        self.portal_was_open = open;
        let mut at_exit = None;
        for (i, e) in self.dream.exits.iter().enumerate() {
            let d = (self.p.pos - v3(Dream::center(e.pos), 0.0)).truncate_xz();
            if d.length() < 1.2 && self.p.pos.y < 1.2 {
                at_exit = Some(i);
            }
        }
        if self.dream.exits.is_empty() && (self.p.pos - self.portal_pos()).truncate_xz().length() < 1.2 && self.p.pos.y < 1.2 {
            at_exit = Some(0);
        }
        if self.level() != 0 {
            at_exit = None;
        }
        if open {
            if let Some(i) = at_exit {
                self.reached_exit = i;
                self.reached = true;
                if let Some(l) = self.time_limit {
                    self.stats.time_bonus = self.t <= l;
                }
                self.events.push(Ev::Reached);
            }
        }
    }

    /// Lucidity for this tick: fear from what is near, the dark, the hands gesture.
    fn lucid_step(&mut self, dt: f32) {
        let me = self.p.pos;
        let nightmare = self.dream.nightmare;
        let mut near = f32::MAX;
        for f in self.foes.iter().filter(|f| !f.dead && (f.harmful() || f.kind == FoeKind::Stalker)) {
            near = near.min((f.pos - me).truncate_xz().length());
        }
        if let Some(b) = self.boss.as_ref().filter(|b| !b.dead) {
            near = near.min((b.pos - me).truncate_xz().length());
        }
        let calmed = self.freeze > 0.0 || self.decoy_t > 0.0;
        let dread = if calmed { 0.0 } else { crate::lucid::dread_of(near, if nightmare { 9.0 } else { 6.0 }) };
        let dark = self.turn_is(crate::turns::TurnKind::Blackout) || (self.dream.theme.spec().feature == Feature::Lanterns && self.sight() < self.mods.sight * 0.8);
        let moving = self.p.moving;
        let dark = dark && self.effect != Some(crate::effects::Effect::Lamp);
        self.p.lucid.tick(dt, moving, dread, dark, nightmare);
        self.check_zero();
        if self.p.lucid.tick_hands(dt, moving) {
            self.events.push(Ev::Hands);
        }
    }

    /// Seconds between resets: long enough to walk the route and back out.
    pub fn loop_period(&self) -> f32 {
        (self.dream.route.len() as f32 * 0.6 + 12.0).max(20.0)
    }

    fn reset_positions(&mut self) {
        let s = if self.dream.theme.spec().feature == Feature::Loop { self.start_pos() } else { self.checkpoint };
        self.p.pos = s;
        self.p.vy = 0.0;
        self.p.last_safe = s;
        self.p.iframes = 1.2;
        self.set_plane(0);
        self.safe_plane = 0;
        let spawns: Vec<_> = self.foes.iter().chain(self.parked.iter()).filter(|f| !f.dead).map(|f| (f.spawn, f.elite, f.hp, f.aim)).collect();
        self.foes.retain(|f| f.dead);
        self.parked.clear();
        for (s, e, hp, idx) in spawns {
            let mut f = make_foe(s, e);
            f.hp = hp;
            if s.kind == FoeKind::Moths {
                f.aim = idx;
            }
            self.foes.push(f);
        }
        self.p.leech = None;
        self.p.shakes = 0;
        self.tears.clear();
        for t in self.tiles.iter_mut() {
            *t = -1.0;
        }
        self.trail.clear();
        self.sort_foes();
        if let Some(b) = self.boss.as_mut() {
            if !b.dead {
                b.pos = v3(Dream::center((9, 8)), 0.0);
                b.state = BossState::Stalk;
                b.t = 0.0;
            }
        }
    }

    /// The tide's band along the dream: (centre z, half width).
    pub fn tide_band(&self) -> (f32, f32) {
        let span = self.dream.grid.h as f32 * CELL;
        let k = 0.5 + 0.5 * (self.t * 0.28).sin();
        (CELL + k * (span - 2.0 * CELL), 3.6)
    }

    pub fn in_tide(&self, z: f32) -> bool {
        let (c, hw) = self.tide_band();
        (z - c).abs() < hw
    }

    /// The gale's push along z right now (units per second): a 3 s gust every 9 s, alternating way.
    pub fn gale_push(&self) -> f32 {
        let period = 9.0;
        let ph = self.t % period;
        let n = (self.t / period) as i32;
        let gust_len = 3.0;
        if ph < period - gust_len {
            return 0.0;
        }
        let k = (ph - (period - gust_len)) / gust_len;
        let env = (k * std::f32::consts::PI).sin();
        let dir = if n % 2 == 0 { 1.0 } else { -1.0 };
        dir * env * 3.4
    }

    /// Where you stood ECHO_DELAY seconds ago (with the Echo twist).
    pub fn echo_ghost(&self) -> Option<Vec3> {
        if !self.mods.has_twist(Twist::Echo) {
            return None;
        }
        let want = self.t - ECHO_DELAY;
        self.trail.iter().find(|(ts, _)| *ts >= want).map(|(_, p)| *p).filter(|_| self.t >= ECHO_DELAY)
    }

    // ------------------------------------------------------------ player

    /// Standing inside a wall (a plane change, warp or swap put you there)
    /// would block every step, so hop to the nearest open floor.
    fn unstick(&mut self) {
        let cur = cell_of(self.p.pos.x, self.p.pos.z);
        if !self.solid_at(self.p.pos.x, self.p.pos.z, cur) {
            return;
        }
        let here = Vec2::new(self.p.pos.x, self.p.pos.z);
        let mut best: Option<(f32, (f32, f32))> = None;
        for r in 0..=6i32 {
            for dz in -r..=r {
                for dx in -r..=r {
                    let (cx, cz) = (cur.0 + dx, cur.1 + dz);
                    if dx.abs().max(dz.abs()) != r || cx < 0 || cz < 0 || !self.dream.grid.floor(cx, cz) || self.gone(cx, cz) {
                        continue;
                    }
                    let c = Dream::center((cx as usize, cz as usize));
                    if self.solid_at(c.0, c.1, (cx, cz)) {
                        continue;
                    }
                    let d = (Vec2::new(c.0, c.1) - here).length();
                    if best.map_or(true, |b| d < b.0) {
                        best = Some((d, c));
                    }
                }
            }
            if best.is_some() {
                break;
            }
        }
        if let Some((_, c)) = best {
            self.p.pos.x = c.0;
            self.p.pos.z = c.1;
        }
    }

    fn move_player(&mut self, inp: &Input, dt: f32, feature: Feature) {
        self.unstick();
        let cur = cell_of(self.p.pos.x, self.p.pos.z);
        let mut dir = inp.mv;
        if self.mods.has_twist(Twist::Mirrored) {
            dir.x = -dir.x;
        }
        if dir.length() > 1.0 {
            dir = dir.normalize();
        }
        for t in [&mut self.slow_t, &mut self.veil_t, &mut self.haste_t, &mut self.echo_t, &mut self.decoy_t, &mut self.glide_t, &mut self.sky_t, &mut self.dowse_t] {
            *t = (*t - dt).max(0.0);
        }
        let mut speed = BASE_SPEED * self.mods.speed;
        let mut mul = if self.haste_t > 0.0 { 1.5 } else { 1.0 };
        if self.glide_t > 0.0 && !self.p.grounded {
            mul *= 1.7;
        }
        if self.p.grounded {
            mul *= self.effect.map_or(1.0, |e| e.speed());
        }
        if self.mods.has_twist(Twist::Flooded) && self.effect != Some(crate::effects::Effect::Frog) {
            mul *= 0.7;
        }
        let ci = self.cell_idx(cur.0, cur.1);
        self.p.on_vein = ci.map_or(false, |i| self.dream.veins[i]);
        self.p.in_fog = ci.map_or(false, |i| self.dream.fog[i]);
        if self.p.on_vein {
            mul *= 1.35;
        }
        if self.p.in_fog && feature != Feature::Amber {
            mul *= 0.6;
        }
        if feature == Feature::Drift {
            mul *= 1.0;
        }
        if feature == Feature::Tide && self.in_tide(self.p.pos.z) {
            mul *= 0.55;
        }
        speed *= mul;
        if self.p.dash > 0.0 {
            let d = if self.p.dir.length() > 0.01 { self.p.dir } else { Vec2::new(0.0, -1.0) };
            dir = d;
            speed = BASE_SPEED * 3.4 * self.mods.speed;
        }
        let moving = dir.length() > 0.05;
        self.p.moving = moving;
        self.p.speed_now = if moving { speed * dir.length() } else { 0.0 };
        if moving {
            let d = dir.normalize();
            self.p.dir = Vec2::new(d.x, -d.y);
        }
        if inp.view.length() > 0.1 {
            // You face where you look.
            self.p.dir = inp.view.normalize();
        }
        // Convert intent (x right, y forward = -z) to world.
        let mut wv = Vec2::new(dir.x, -dir.y) * speed;
        if feature == Feature::Gale {
            wv.y += self.gale_push();
        }
        if feature == Feature::Conveyor && self.p.grounded {
            let b = self.belt_at(cur.0, cur.1);
            if b > 0 {
                let (dx, dz) = DIRS[b as usize - 1];
                wv += Vec2::new(dx as f32, dz as f32) * 4.2;
            }
        }
        if feature == Feature::Ice && self.p.dash <= 0.0 {
            // The ice keeps what you had; turning takes a while.
            let k = if self.p.grounded { 1.0 - (-dt * 1.6).exp() } else { 1.0 - (-dt * 0.6).exp() };
            self.slide = self.slide.lerp(wv * 1.15, k);
            wv = self.slide;
        } else {
            self.slide = wv;
        }
        let mut nx = self.p.pos.x + wv.x * dt;
        let mut nz = self.p.pos.z + wv.y * dt;
        // Touch to link: walking straight into the scenery (not sliding along it) fills the link.
        let push = moving && self.p.grounded && wv.length() > 0.5 && {
            let a = wv.normalize() * 0.45;
            self.solid_at(self.p.pos.x + a.x, self.p.pos.z + a.y, cur)
        };
        self.link_step(push, dt);
        // Axis-separated collision against walls and closed gates.
        if self.solid_at(nx, self.p.pos.z, cur) {
            nx = self.p.pos.x;
            self.slide.x = 0.0;
        }
        if self.solid_at(nx, nz, cur) {
            nz = self.p.pos.z;
            self.slide.y = 0.0;
        }
        // Falling into the side of a floor tile you are below is not allowed.
        if self.p.pos.y < -0.45 && (self.supported(nx, nz)) && !self.supported(self.p.pos.x, self.p.pos.z) {
            nx = self.p.pos.x;
            nz = self.p.pos.z;
        }
        self.p.pos.x = nx;
        self.p.pos.z = nz;

        // Vertical.
        let was_grounded = self.p.grounded;
        let supported = self.supported(nx, nz);
        if was_grounded || self.p.coyote > 0.0 {
            self.p.coyote = if was_grounded { 0.1 } else { self.p.coyote - dt };
        }
        if inp.jump && self.p.leech.is_some() {
            self.p.shakes += 1;
            if self.p.shakes == 1 {
                self.p.shake_t = 2.0;
            }
        }
        if inp.jump {
            let can_ground = was_grounded || self.p.coyote > 0.0;
            let air = self.p.float_t > 0.0 || self.p.jumps_left > 0;
            if can_ground {
                self.p.vy = JUMP_V * self.mods.jump * self.effect.map_or(1.0, |e| e.jump());
                self.p.grounded = false;
                self.p.coyote = 0.0;
                self.events.push(Ev::Jump);
            } else if air {
                if self.p.float_t <= 0.0 {
                    self.p.jumps_left -= 1;
                }
                self.p.vy = JUMP_V * 0.85 * self.mods.jump;
                self.events.push(Ev::Jump);
            } else if self.p.lucid.power() && !self.p.lucid.air_used {
                // Lucid enough to know the air will hold you.
                self.p.lucid.air_used = true;
                self.p.vy = JUMP_V * 0.9 * self.mods.jump;
                self.events.push(Ev::AirStep);
            }
        }
        let mut g = GRAVITY * self.mods.gravity;
        if self.p.float_t > 0.0 {
            g *= 0.3;
        }
        self.p.vy -= g * dt;
        if self.glide_t > 0.0 && self.p.vy < -1.6 {
            self.p.vy = -1.6;
        }
        // The umbrella: never fall faster than a drift.
        if self.effect == Some(crate::effects::Effect::Umbrella) && !self.p.grounded {
            self.p.vy = self.p.vy.max(-3.5);
        }
        let prev_y = self.p.pos.y;
        self.p.pos.y += self.p.vy * dt;
        // Landing: at the floor, or crossing it this frame (a long fall is fast).
        if supported && self.p.pos.y <= 0.0 && self.p.vy <= 0.0 && (self.p.pos.y > -0.45 || prev_y >= 0.0) {
            if !was_grounded && self.p.vy < -6.0 {
                self.events.push(Ev::Land);
            }
            self.p.pos.y = 0.0;
            self.p.vy = 0.0;
            self.p.grounded = true;
            self.p.jumps_left = self.mods.extra_jumps;
            self.p.lucid.air_used = false;
        } else {
            self.p.grounded = false;
        }
        // Remember the last solid ground.
        if self.p.grounded {
            self.p.safe_t += dt;
            let (cx, cz) = cell_of(nx, nz);
            let safe_cell = DIRS.iter().all(|(dx, dz)| self.dream.grid.at(cx + dx, cz + dz) != Cell::Void) && !self.gone(cx, cz);
            if self.p.safe_t > 0.3 && safe_cell {
                self.p.last_safe = self.p.pos;
                self.safe_plane = self.plane;
                self.p.safe_t = 0.0;
            }
        }
        if self.p.pos.y < -2.5 && !self.dream.planes.is_empty() {
            let (cx, cz) = cell_of(self.p.pos.x, self.p.pos.z);
            if let Some(lo) = crate::planes::below(&self.dream.planes, self.plane) {
                if self.dream.planes[lo].grid.floor(cx, cz) {
                    self.set_plane(lo);
                    self.p.pos.y += crate::planes::LEVEL_H;
                    self.events.push(Ev::Sink);
                }
            }
        }
        if self.p.pos.y < -10.0 {
            self.stats.falls += 1;
            self.events.push(Ev::Fell);
            let sp = self.safe_plane;
            self.set_plane(sp);
            self.p.pos = self.p.last_safe;
            self.p.vy = 0.0;
            self.p.iframes = 1.2;
        }
    }

    pub fn use_ability(&mut self, slot: usize) {
        let Some(a) = self.mods.abilities[slot] else { return };
        if self.p.cd[slot] > 0.0 {
            return;
        }
        let mut cd = a.cooldown() * self.mods.cd_mul;
        match a {
            Ability::Dash => {
                self.p.dash = 0.28;
                if self.mods.ghost_step {
                    self.p.phase = self.p.phase.max(0.6);
                }
            }
            Ability::Blink => {
                let d = if self.p.dir.length() > 0.01 { self.p.dir.normalize() } else { Vec2::new(0.0, -1.0) };
                let mut done = false;
                for dist in [3.0, 2.4, 1.8, 1.2] {
                    let n = self.p.pos + Vec3::new(d.x, 0.0, d.y) * dist;
                    let cur = cell_of(self.p.pos.x, self.p.pos.z);
                    if self.supported(n.x, n.z) && !self.solid_at(n.x, n.z, cur) {
                        self.p.pos.x = n.x;
                        self.p.pos.z = n.z;
                        done = true;
                        break;
                    }
                }
                if !done {
                    self.events.push(Ev::AbilityFail);
                    return;
                }
                if self.mods.skyhop {
                    cd *= 0.65;
                }
            }
            Ability::Stillness => {
                self.freeze = if self.mods.lull { 4.5 } else { 3.0 };
            }
            Ability::Phase => self.p.phase = 3.5,
            Ability::ShardCall => {
                self.call = 5.0;
            }
            Ability::Float => self.p.float_t = 4.0,
            Ability::Flare => self.p.flare = 6.0,
            Ability::Ward => self.p.ward = true,
            Ability::Leap => {
                self.p.vy = JUMP_V * 1.55 * self.mods.jump;
                self.p.grounded = false;
                self.events.push(Ev::Jump);
            }
            Ability::Decoy => self.decoy_t = 4.0,
            Ability::Step => {
                let d = if self.p.dir.length() > 0.01 { self.p.dir.normalize() } else { Vec2::new(0.0, -1.0) };
                let cur = cell_of(self.p.pos.x, self.p.pos.z);
                let mut done = false;
                for dist in [CELL, CELL * 0.75, CELL * 1.5] {
                    let n = self.p.pos + Vec3::new(d.x, 0.0, d.y) * dist;
                    if self.supported(n.x, n.z) && !self.solid_at(n.x, n.z, cur) {
                        self.p.pos.x = n.x;
                        self.p.pos.z = n.z;
                        done = true;
                        break;
                    }
                }
                if !done {
                    self.events.push(Ev::AbilityFail);
                    return;
                }
            }
            Ability::Tether => self.call = 8.0,
            Ability::Hush => self.slow_t = 6.0,
            Ability::Gust => {
                let o = self.p.pos;
                for f in self.foes.iter_mut().filter(|f| !f.dead) {
                    let to = Vec2::new(f.pos.x - o.x, f.pos.z - o.z);
                    if to.length() < 5.0 {
                        let p = if to.length() > 0.01 { to.normalize() } else { Vec2::X };
                        f.stagger = f.stagger.max(0.9);
                        f.dir += Vec2::ZERO;
                        let np = Vec3::new(f.pos.x + p.x * 2.5, f.pos.y, f.pos.z + p.y * 2.5);
                        let (cx, cz) = cell_of(np.x, np.z);
                        if self.dream.grid.floor(cx, cz) {
                            f.pos = np;
                        }
                    }
                }
            }
            Ability::Anchor => {
                self.anchor = Some(self.p.pos);
                self.p.last_safe = self.p.pos;
            }
            Ability::Slam => {
                let o = self.p.pos;
                for f in self.foes.iter_mut().filter(|f| !f.dead) {
                    if Vec2::new(f.pos.x - o.x, f.pos.z - o.z).length() < 3.6 {
                        f.stagger = f.stagger.max(1.5);
                        f.hp -= 1;
                        if f.hp <= 0 {
                            f.dead = true;
                            f.unravel = 0.7;
                            self.stats.kills += 1;
                        }
                    }
                }
            }
            Ability::Rewind => {
                let want = self.t - 3.0;
                if let Some((_, p)) = self.trail.iter().find(|(ts, _)| *ts >= want) {
                    let (cx, cz) = cell_of(p.x, p.z);
                    if self.dream.grid.floor(cx, cz) {
                        self.p.pos = Vec3::new(p.x, 0.0, p.z);
                        self.p.vy = 0.0;
                    }
                }
            }
            Ability::Veil => self.veil_t = 6.0,
            Ability::Bind => {
                for f in self.foes.iter_mut().filter(|f| !f.dead) {
                    if Vec2::new(f.pos.x - self.p.pos.x, f.pos.z - self.p.pos.z).length() < 9.0 {
                        f.stagger = f.stagger.max(2.5);
                    }
                }
            }
            Ability::Pulse => {
                self.call = 3.0;
                self.p.flare = 4.0;
            }
            Ability::Mirror => {
                self.p.ward = true;
                self.p.phase = self.p.phase.max(2.0);
            }
            Ability::Quake => {
                for f in self.foes.iter_mut().filter(|f| !f.dead) {
                    f.stagger = f.stagger.max(1.5);
                }
            }
            Ability::Surge => self.p.dash = 0.5,
            Ability::Haste => self.haste_t = 5.0,
            Ability::Echo => self.echo_t = 6.0,
            Ability::Recall => {
                { let u = self.unit(); self.p.lucid.steady(u); }
            }
            Ability::Swap => {
                let me = self.p.pos;
                let best = self.foes.iter().enumerate().filter(|(_, f)| !f.dead).map(|(i, f)| (i, Vec2::new(f.pos.x - me.x, f.pos.z - me.z).length())).filter(|(_, d)| *d < 9.0).min_by(|a, b| a.1.total_cmp(&b.1));
                match best {
                    Some((i, _)) => {
                        let fp = self.foes[i].pos;
                        self.foes[i].pos = Vec3::new(me.x, fp.y, me.z);
                        self.foes[i].stagger = 1.0;
                        self.p.pos = Vec3::new(fp.x, 0.0, fp.z);
                        self.p.iframes = self.p.iframes.max(0.8);
                    }
                    None => {
                        self.events.push(Ev::AbilityFail);
                        return;
                    }
                }
            }
            Ability::Mulligan => self.events.push(Ev::MulliganNow),
            Ability::Wager => {
                if self.rng.chance(0.5) {
                    { let u = self.unit(); self.p.lucid.steady(u); }
                    self.p.ward = true;
                    self.events.push(Ev::WagerWon);
                } else {
                    self.p.iframes = 0.0;
                    self.events.push(Ev::WagerLost);
                }
            }
            Ability::Overload => {
                self.p.cd = [0.0; SLOTS];
                self.haste_t = 4.0;
            }
            Ability::Glide => {
                self.glide_t = 6.0;
                if self.p.grounded {
                    self.p.vy = JUMP_V * 1.2 * self.mods.jump;
                    self.p.grounded = false;
                    self.events.push(Ev::Jump);
                }
            }
            Ability::Grapple => {
                let d = if self.p.dir.length() > 0.01 { self.p.dir.normalize() } else { Vec2::new(0.0, -1.0) };
                let mut land = None;
                let mut k = 0.5;
                while k <= 15.0 {
                    let n = self.p.pos + Vec3::new(d.x, 0.0, d.y) * k;
                    let (cx, cz) = cell_of(n.x, n.z);
                    if self.dream.grid.at(cx, cz) == Cell::Wall {
                        break;
                    }
                    if k >= 3.0 && self.supported(n.x, n.z) {
                        land = Some(n);
                    }
                    k += 0.5;
                }
                match land {
                    Some(n) if self.level() == 0 => {
                        self.p.pos.x = n.x;
                        self.p.pos.z = n.z;
                        self.p.vy = 0.0;
                        self.p.iframes = self.p.iframes.max(0.4);
                    }
                    _ => {
                        self.events.push(Ev::AbilityFail);
                        return;
                    }
                }
            }
            Ability::Skylook => {
                self.sky_t = SKYLOOK_SECS;
                self.revealed = true;
            }
            Ability::Dowse => self.dowse_t = 12.0,
            Ability::Homeward => {
                if self.level() != 0 || self.dream.nightmare {
                    self.events.push(Ev::AbilityFail);
                    return;
                }
                let h = v3(Dream::center(self.home_cell()), 0.0);
                self.p.pos = h;
                self.p.vy = 0.0;
                self.p.last_safe = h;
                self.p.iframes = self.p.iframes.max(1.0);
            }
        }
        self.p.cd[slot] = if a == Ability::Overload { 0.0 } else { cd };
        self.stats.abilities += 1;
        self.events.push(Ev::Ability(a));
        self.events.push(Ev::Played(slot));
    }

    fn do_strike(&mut self) {
        self.p.strike_cd = 0.45;
        self.p.swing = SWING_LIFE;
        self.stats.strikes += 1;
        self.events.push(Ev::Swing);
        let origin = self.p.pos;
        let dir = if self.p.dir.length() > 0.01 { self.p.dir.normalize() } else { Vec2::new(0.0, -1.0) };
        let reach = self.mods.reach;
        let (sharp, glaive) = (self.mods.sharp, self.mods.glaive);
        let mut hit_any = false;
        for i in 0..self.foes.len() {
            let f = &mut self.foes[i];
            if f.dead {
                continue;
            }
            let to = Vec2::new(f.pos.x - origin.x, f.pos.z - origin.z);
            let d = to.length();
            if d > reach + f.radius() || (d > 0.4 && to.normalize().dot(dir) < 0.2) {
                continue;
            }
            // The mask's shield turns a strike from the front; the lullaby's armour halves it.
            let toward_striker = Vec2::new(origin.x - f.pos.x, origin.z - f.pos.z);
            if f.kind == FoeKind::Mask && f.aim <= 0.0 && f.st != 2 && Sim::front_cone(f, toward_striker, std::f32::consts::FRAC_PI_3) {
                f.stagger = f.stagger.max(0.15);
                self.events.push(Ev::Clash);
                continue;
            }
            let armoured = f.kind == FoeKind::Lullaby && Sim::front_cone(f, toward_striker, 60f32.to_radians());
            let mut dmg = 1 + self.mods.strike_bonus;
            if f.stagger > 0.0 {
                dmg += sharp.min(2);
            }
            if glaive {
                dmg += 1;
            }
            if armoured {
                f.dir.x += 0.5;
                if f.dir.x >= 1.0 {
                    f.dir.x -= 1.0;
                } else {
                    dmg = 0;
                }
            }
            f.hp -= dmg;
            f.stagger = 1.3;
            let push = if d > 0.01 { to / d } else { dir };
            f.pos.x += push.x * 1.1;
            f.pos.z += push.y * 1.1;
            hit_any = true;
            if f.hp <= 0 {
                f.dead = true;
                f.unravel = 0.7;
                self.stats.kills += 1;
                self.events.push(Ev::Kill);
                // Striking a fear down leaves little behind; listening to it leaves more.
                if self.rng.chance(0.15) {
                    let pos = f.pos;
                    self.motes.push(Mote { pos, life: 14.0 });
                }
            }
        }
        if let Some(b) = self.boss.as_mut() {
            let to = Vec2::new(b.pos.x - origin.x, b.pos.z - origin.z);
            if !b.dead && b.state == BossState::Rest && to.length() < reach + 1.2 {
                b.hp -= 1 + if glaive { 1 } else { 0 };
                hit_any = true;
                self.events.push(Ev::BossHurt);
                if b.hp <= 0 {
                    b.dead = true;
                    self.events.push(Ev::BossDown);
                }
            }
        }
        if hit_any {
            self.events.push(Ev::StrikeHit);
        }
    }

    pub fn damage(&mut self, from: Vec3) {
        let p = &mut self.p;
        if p.iframes > 0.0 || p.phase > 0.0 || p.dash > 0.0 {
            return;
        }
        if p.ward {
            p.ward = false;
            p.iframes = 1.0;
            self.events.push(Ev::WardBroke);
            return;
        }
        let unit = 1.0 / self.mods.nerve_max.max(1) as f32;
        p.lucid.panic(unit);
        p.iframes = 1.2 + self.mods.grace;
        self.stats.hits += 1;
        // Knock back along the line from the foe.
        let away = Vec2::new(p.pos.x - from.x, p.pos.z - from.z);
        if away.length() > 0.01 {
            let a = away.normalize() * 1.0;
            let (nx, nz) = (p.pos.x + a.x, p.pos.z + a.y);
            let cur = cell_of(p.pos.x, p.pos.z);
            let snapshot = (nx, nz);
            if !self.solid_at(snapshot.0, snapshot.1, cur) && self.supported(snapshot.0, snapshot.1) {
                self.p.pos.x = snapshot.0;
                self.p.pos.z = snapshot.1;
            }
        }
        self.events.push(Ev::Hit);
        self.check_zero();
    }

    /// At zero lucidity the dream lets go: the anchor holds you once, else you wake.
    fn check_zero(&mut self) {
        if !self.p.lucid.is_zero() || self.woke {
            return;
        }
        if self.mods.anchor && !self.p.anchor_used {
            let unit = self.unit();
            self.p.anchor_used = true;
            self.p.lucid.v = unit;
            self.p.lucid.shown = unit;
            self.p.iframes = 2.0;
            self.events.push(Ev::Saved);
        } else {
            // Not death: the dream simply lets go of you.
            self.woke = true;
            self.events.push(Ev::Woke);
        }
    }

    /// One nerve unit as a share of the lucidity meter.
    pub fn unit(&self) -> f32 {
        1.0 / self.mods.nerve_max.max(1) as f32
    }

    /// Lucidity in whole nerve units, rounded (for the run's carry-over).
    pub fn nerve_units(&self) -> i32 {
        (self.p.lucid.v * self.mods.nerve_max as f32).round() as i32
    }

    /// Debug (screenshots): a fear of `kind` a few steps in front of the dreamer, who faces it.
    pub fn debug_foe_near(&mut self, kind: FoeKind) {
        let me = self.p.pos;
        let (cx, cz) = cell_of(me.x, me.z);
        let mut at = None;
        for (dx, dz) in [(0, -2), (2, 0), (-2, 0), (0, 2), (0, -1), (1, 0), (-1, 0), (0, 1)] {
            if self.dream.grid.floor(cx + dx, cz + dz) {
                at = Some(((cx + dx) as usize, (cz + dz) as usize));
                break;
            }
        }
        let Some(cell) = at else { return };
        let s = Spawn { kind, plane: 0, cell, to: cell, phase: 0.0 };
        let f = make_foe(s, Elite::None);
        self.p.dir = Vec2::new(f.pos.x - me.x, f.pos.z - me.z).normalize_or_zero();
        self.last_view = self.p.dir;
        self.foes.push(f);
    }

    // ------------------------------------------------------------ calming fears

    /// Seconds of listening a fear needs.
    fn calm_need(f: &Foe) -> f32 {
        CALM_SECS * if f.elite == Elite::Big { 1.4 } else { 1.0 }
    }

    /// The fear you are listening to, if you are: the nearest one in reach that you face.
    pub fn listen_target(&self) -> Option<usize> {
        let me = self.p.pos;
        let dir = if self.p.dir.length() > 0.01 { self.p.dir.normalize() } else { Vec2::new(0.0, -1.0) };
        self.foes
            .iter()
            .enumerate()
            .filter(|(i, f)| !f.dead && self.p.leech != Some(*i))
            .filter_map(|(i, f)| {
                let to = Vec2::new(f.pos.x - me.x, f.pos.z - me.z);
                let d = to.length();
                // A flock circles wide, and flies high.
                let wide = if f.kind == FoeKind::Moths { 2.4 } else { 0.0 };
                if d > CALM_RANGE + wide + f.radius() || (f.pos.y - me.y).abs() > 2.0 {
                    return None;
                }
                // In front of you, or so close it hardly matters.
                (d < f.radius() + 0.9 || f.kind == FoeKind::Moths || to.normalize_or_zero().dot(dir) > 0.25).then_some((i, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
    }

    /// Listening: hold the key (or stand still facing it) and the ring fills.
    fn update_calm(&mut self, inp: &Input, dt: f32) {
        if inp.mv.length() < 0.1 && self.p.grounded {
            self.still_t += dt;
        } else {
            self.still_t = 0.0;
        }
        let want = inp.calm || self.still_t >= STILL_LISTEN;
        let target = if want && self.talk.is_none() { self.listen_target() } else { None };
        let was_listening = self.listen.is_some();
        self.listen = None;
        for i in 0..self.foes.len() {
            let need = Sim::calm_need(&self.foes[i]);
            let f = &mut self.foes[i];
            if f.dead {
                continue;
            }
            if Some(i) == target {
                f.calm = (f.calm + dt / need).min(1.0);
                self.listen = Some((i, f.calm));
            } else if f.calm > 0.0 {
                f.calm = (f.calm - dt * 0.4).max(0.0);
            }
        }
        if !was_listening && self.listen.is_some() {
            self.events.push(Ev::Listen);
        }
        if let Some((i, k)) = self.listen {
            if k >= 1.0 {
                self.dissolve(i);
            }
        }
    }

    /// A fear has been heard out: it comes undone, and leaves a memory fragment.
    fn dissolve(&mut self, i: usize) {
        let kind = self.foes[i].kind;
        let (home, pos) = (self.foes[i].spawn.cell, self.foes[i].pos);
        // A flock of moths is one fear.
        let mates: Vec<usize> = (0..self.foes.len()).filter(|&j| j == i || (kind == FoeKind::Moths && self.foes[j].kind == FoeKind::Moths && self.foes[j].spawn.cell == home && !self.foes[j].dead)).collect();
        for j in mates {
            let f = &mut self.foes[j];
            f.dead = true;
            f.unravel = 0.9;
            f.calm = 1.0;
            if self.p.leech == Some(j) {
                self.p.leech = None;
            }
        }
        self.listen = None;
        if !self.fears.is_empty() {
            self.heard = Some(self.fears[i % self.fears.len()].clone());
        }
        self.stats.calmed += 1;
        self.events.push(Ev::Calmed(kind));
        self.motes.push(Mote { pos: Vec3::new(pos.x, 0.0, pos.z), life: 20.0 });
    }

    // ------------------------------------------------------------ the shadow

    /// The shadow walks; it shows itself once, goes when you come near, and (at
    /// the very end) waits for you to speak.
    fn update_shadow(&mut self, inp: &Input, dt: f32) {
        let me = self.p.pos;
        for m in self.shadow_motes.iter_mut() {
            m.life -= dt;
        }
        self.shadow_motes.retain(|m| m.life > 0.0);
        let Some(sh) = self.shadow.as_mut() else { return };
        let pos = sh.pos;
        let seen_before = sh.seen;
        if let Some(motes) = sh.update(dt, me) {
            self.shadow_motes = motes.into_iter().map(|p| Mote { pos: p, life: 22.0 }).collect();
            self.events.push(Ev::ShadowGone);
        }
        let d = Vec2::new(pos.x - me.x, pos.z - me.z).length();
        let sh = self.shadow.as_mut().unwrap();
        if !seen_before && sh.visible() && d < 30.0 && Vec2::new(pos.x - me.x, pos.z - me.z).normalize_or_zero().dot(self.last_view.normalize_or_zero()) > -0.2 {
            sh.seen = true;
            self.events.push(Ev::ShadowSeen);
        }
        // The last one: speak to it once the last note is read.
        if self.final_room && self.note_taken && inp.talk && sh.visible() && d < 3.4 {
            self.events.push(Ev::ShadowTalk);
        }
    }

    /// Is the shadow close enough, in the last dream, to speak to?
    pub fn shadow_near(&self) -> bool {
        let me = self.p.pos;
        self.final_room && self.note_taken && self.shadow.as_ref().map_or(false, |s| s.visible() && Vec2::new(s.pos.x - me.x, s.pos.z - me.z).length() < 3.4)
    }

    // ------------------------------------------------------------ foes

    fn seen_by_player(&self, pos: Vec3, view: Vec2) -> bool {
        let to = Vec2::new(pos.x - self.p.pos.x, pos.z - self.p.pos.z);
        let d = to.length();
        if d > self.sight() {
            return false;
        }
        if d < 1.2 {
            return true;
        }
        // Seen means on screen: inside the eyes' view (about 60 degrees either side).
        view.normalize_or_zero().dot(to / d) > SEEN_COS
    }

    fn update_foes(&mut self, dt: f32) {
        if self.hold_foes {
            for f in self.foes.iter_mut() {
                f.t += dt;
            }
            return;
        }
        let frozen_all = self.freeze > 0.0;
        let diff = self.mods.foe_speed * (1.0 + 0.3 * self.fray()) * if self.slow_t > 0.0 { 0.5 } else { 1.0 };
        let ppos = self.p.pos;
        let view = self.last_view;
        let grid_w = self.dream.grid.w;
        let t = self.t;
        let mut alerts: Vec<Vec3> = vec![];
        let mut touches: Vec<(usize, Vec3)> = vec![];
        let mut tele = false;
        let mut latch: Option<usize> = None;
        for i in 0..self.foes.len() {
            if self.foes[i].dead {
                self.foes[i].unravel -= dt;
                continue;
            }
            self.foes[i].stagger = (self.foes[i].stagger - dt).max(0.0);
            self.foes[i].alert = (self.foes[i].alert - dt).max(0.0);
            self.foes[i].cool = (self.foes[i].cool - dt).max(0.0);
            self.foes[i].moving = false;
            // A fear being heard out slows, then stops, and does not attack.
            let calm = self.foes[i].calm;
            if calm >= CALM_STOP {
                continue;
            }
            // Being listened to, even before it is calm, it hesitates (a weeper stops backing away).
            let hearing = self.listen.map_or(false, |(j, _)| j == i);
            let dt = dt * (1.0 - calm * 2.0).max(0.2).min(if hearing { 0.25 } else { 1.0 });
            let kind = self.foes[i].kind;
            let lost_you = (self.decoy_t > 0.0 && matches!(kind, FoeKind::Stalker | FoeKind::Mimic | FoeKind::Tooth | FoeKind::Leech | FoeKind::Mask | FoeKind::Lullaby)) || (self.veil_t > 0.0 && matches!(kind, FoeKind::Stalker | FoeKind::Sentry));
            if frozen_all || lost_you || self.foes[i].stagger > 0.0 {
                continue;
            }
            let mut speed = diff * if self.foes[i].alert > 0.0 { 1.4 } else { 1.0 };
            if self.dream.theme.spec().feature == Feature::Amber {
                let (fx, fz) = cell_of(self.foes[i].pos.x, self.foes[i].pos.z);
                if self.cell_idx(fx, fz).map_or(false, |c| self.dream.fog[c]) {
                    speed *= 0.3;
                }
            }
            if self.foes[i].elite == Elite::Fast {
                speed *= 1.6;
            }
            match kind {
                FoeKind::Pacer => {
                    let len = (self.foes[i].to - self.foes[i].home).length().max(0.5);
                    self.foes[i].t += dt * 2.0 * speed / len;
                    let ph = self.foes[i].t + self.foes[i].spawn.phase * 0.1;
                    let u = 0.5 - 0.5 * (ph * std::f32::consts::PI).cos();
                    let old = self.foes[i].pos;
                    self.foes[i].pos = self.foes[i].home.lerp(self.foes[i].to, u);
                    self.foes[i].moving = true;
                    let d = self.foes[i].pos - old;
                    if d.length() > 1e-4 {
                        self.foes[i].face = d.x.atan2(d.z);
                    }
                }
                FoeKind::Drifter => {
                    self.foes[i].t += dt * 0.8 * speed;
                    let u = 0.5 - 0.5 * (self.foes[i].t * std::f32::consts::PI + self.foes[i].spawn.phase).cos();
                    self.foes[i].pos = self.foes[i].home.lerp(self.foes[i].to, u);
                    self.foes[i].pos.y = 0.6 + 0.2 * (t * 2.0 + self.foes[i].spawn.phase).sin();
                    self.foes[i].moving = true;
                }
                FoeKind::Stalker => {
                    let seen = self.seen_by_player(self.foes[i].pos, view);
                    if seen != self.foes[i].seen {
                        self.foes[i].seen = seen;
                    }
                    let d = Vec2::new(self.foes[i].pos.x - ppos.x, self.foes[i].pos.z - ppos.z).length();
                    if !seen && d < self.sight() * 1.6 {
                        self.foes[i].moving = true;
                        let target = self.chase_target(self.foes[i].pos, ppos, grid_w);
                        let mv = Vec3::new(target.x - self.foes[i].pos.x, 0.0, target.z - self.foes[i].pos.z);
                        let step = (BASE_SPEED * 0.62 * speed * dt).min(mv.length());
                        if mv.length() > 1e-4 {
                            let m = mv.normalize() * step;
                            self.foes[i].pos += m;
                            self.foes[i].face = mv.x.atan2(mv.z);
                        }
                    }
                }
                FoeKind::Mimic => {
                    if t > MIMIC_DELAY {
                        let want = t - MIMIC_DELAY;
                        let mut pos = self.foes[i].pos;
                        for (ts, p) in self.trail.iter() {
                            if *ts >= want {
                                pos = *p;
                                break;
                            }
                        }
                        let from = self.foes[i].pos;
                        let mv = pos - from;
                        if mv.length() > 1e-4 {
                            self.foes[i].face = mv.x.atan2(mv.z);
                        }
                        self.foes[i].pos = Vec3::new(pos.x, 0.0, pos.z);
                        self.foes[i].moving = true;
                    }
                }
                FoeKind::Sentry => {
                    self.foes[i].beam = t * 0.9 * speed.min(1.5) + self.foes[i].spawn.phase;
                    let to = Vec2::new(ppos.x - self.foes[i].pos.x, ppos.z - self.foes[i].pos.z);
                    let d = to.length();
                    if d < self.sight() * 0.9 * self.mods.alert && d > 0.1 {
                        let ang = to.y.atan2(to.x);
                        let mut diff_a = (ang - self.foes[i].beam).rem_euclid(std::f32::consts::TAU);
                        if diff_a > std::f32::consts::PI {
                            diff_a -= std::f32::consts::TAU;
                        }
                        if diff_a.abs() < 0.3 && self.p.phase <= 0.0 {
                            self.foes[i].seen = true;
                            alerts.push(self.foes[i].pos);
                        } else {
                            self.foes[i].seen = false;
                        }
                    }
                }
                FoeKind::Tooth | FoeKind::Weeper | FoeKind::Lullaby | FoeKind::Moths | FoeKind::Mask | FoeKind::Leech => {
                    self.update_new_foe(i, dt, speed);
                }
                FoeKind::Jester => {
                    self.foes[i].t += dt;
                    let a = self.foes[i].t * 0.7 + self.foes[i].spawn.phase;
                    let home = self.foes[i].home;
                    self.foes[i].pos = home + Vec3::new(a.cos() * 1.4, 0.0, (a * 1.3).sin() * 1.4);
                    self.foes[i].moving = true;
                    // Keep it on floor.
                    if !self.dream.grid.floor(cell_of(self.foes[i].pos.x, self.foes[i].pos.z).0, cell_of(self.foes[i].pos.x, self.foes[i].pos.z).1) {
                        self.foes[i].pos = home;
                    }
                }
            }
            // Contact.
            let f = &self.foes[i];
            let d = Vec2::new(f.pos.x - ppos.x, f.pos.z - ppos.z).length();
            let dy = (f.pos.y - ppos.y).abs();
            if d < f.radius() + 0.32 && dy < 1.4 {
                if f.kind == FoeKind::Leech && f.stagger <= 0.0 && self.p.leech.is_none() && self.p.iframes <= 0.0 {
                    latch = Some(i);
                } else if f.harmful() {
                    touches.push((i, f.pos));
                } else if f.kind == FoeKind::Jester && f.cool <= 0.0 && f.stagger <= 0.0 {
                    tele = true;
                    self.foes[i].cool = 3.0;
                }
            }
        }
        for a in alerts {
            self.events.push(Ev::Seen);
            for f in self.foes.iter_mut() {
                if f.kind == FoeKind::Pacer && (f.pos - a).length() < 14.0 * self.mods.alert {
                    f.alert = 4.0;
                }
            }
        }
        if let Some(i) = latch {
            self.p.leech = Some(i);
            self.p.shakes = 0;
            self.foes[i].st = 2;
            self.foes[i].stt = 2.0;
            self.events.push(Ev::Latched);
        }
        if tele {
            self.teleport_player();
        }
        if let Some((_, from)) = touches.first().copied() {
            self.damage(from);
        }
    }


    // ------------------------------------------------------------ the stranger foes

    /// Move `pos` by `delta` if the destination is still floor.
    fn foe_walk(&self, pos: Vec3, delta: Vec3) -> Vec3 {
        let np = pos + delta;
        let (cx, cz) = cell_of(np.x, np.z);
        if self.dream.grid.floor(cx, cz) && !self.gone(cx, cz) {
            Vec3::new(np.x, pos.y, np.z)
        } else {
            // Slide along one axis.
            let a = Vec3::new(pos.x + delta.x, pos.y, pos.z);
            let (ax, az) = cell_of(a.x, a.z);
            if self.dream.grid.floor(ax, az) && !self.gone(ax, az) {
                return a;
            }
            let b = Vec3::new(pos.x, pos.y, pos.z + delta.z);
            let (bx, bz) = cell_of(b.x, b.z);
            if self.dream.grid.floor(bx, bz) && !self.gone(bx, bz) {
                return b;
            }
            pos
        }
    }

    /// Is `from_dir` (a direction from the foe toward the striker) inside the foe's front cone?
    pub fn front_cone(f: &Foe, toward: Vec2, half_angle: f32) -> bool {
        let fwd = Vec2::new(f.face.sin(), f.face.cos());
        toward.normalize_or_zero().dot(fwd) > half_angle.cos()
    }

    fn update_new_foe(&mut self, i: usize, dt: f32, speed: f32) {
        let ppos = self.p.pos;
        let grid_w = self.dream.grid.w;
        let kind = self.foes[i].kind;
        let pos = self.foes[i].pos;
        let to_p = Vec2::new(ppos.x - pos.x, ppos.z - pos.z);
        let d = to_p.length();
        let dirp = if d > 1e-3 { to_p / d } else { Vec2::new(0.0, 1.0) };
        let home = self.foes[i].home;
        let leash_ok = |p: Vec3, r: f32| Vec2::new(p.x - home.x, p.z - home.z).length() < r;
        match kind {
            FoeKind::Tooth => {
                self.foes[i].stt -= dt;
                match self.foes[i].st {
                    0 => {
                        if d < 12.0 && leash_ok(pos, 8.0 + 4.0) {
                            self.foes[i].face = dirp.x.atan2(dirp.y);
                            let step = Vec3::new(dirp.x, 0.0, dirp.y) * BASE_SPEED * 0.6 * speed * dt;
                            self.foes[i].pos = self.foe_walk(pos, step);
                            self.foes[i].moving = true;
                            if d < 6.0 {
                                self.foes[i].st = 1;
                                self.foes[i].stt = 0.5;
                                self.foes[i].dir = dirp;
                            }
                        }
                    }
                    1 => {
                        self.foes[i].dir = dirp;
                        if self.foes[i].stt <= 0.0 {
                            self.foes[i].st = 2;
                            self.foes[i].stt = 0.5;
                            self.events.push(Ev::Lunge);
                        }
                    }
                    2 => {
                        let dir = self.foes[i].dir;
                        let step = Vec3::new(dir.x, 0.0, dir.y) * (5.0 / 0.5) * dt;
                        self.foes[i].pos = self.foe_walk(pos, step);
                        self.foes[i].face = dir.x.atan2(dir.y);
                        self.foes[i].moving = true;
                        if self.foes[i].stt <= 0.0 {
                            self.foes[i].st = 3;
                            self.foes[i].stt = 1.5;
                        }
                    }
                    _ => {
                        if self.foes[i].stt <= 0.0 {
                            self.foes[i].st = 0;
                        }
                    }
                }
            }
            FoeKind::Weeper => {
                self.foes[i].t += dt;
                self.foes[i].face = dirp.x.atan2(dirp.y);
                let sp = BASE_SPEED * 0.8 * 0.5 * speed * dt;
                if d < 8.0 {
                    self.foes[i].pos = self.foe_walk(pos, Vec3::new(-dirp.x, 0.0, -dirp.y) * sp);
                    self.foes[i].moving = true;
                } else if d > 12.0 && d < 24.0 && leash_ok(pos, 12.0) {
                    let target = self.chase_target(pos, ppos, grid_w);
                    let mv = Vec3::new(target.x - pos.x, 0.0, target.z - pos.z).normalize_or_zero() * sp;
                    self.foes[i].pos = self.foe_walk(pos, mv);
                    self.foes[i].moving = true;
                }
                self.foes[i].stt -= dt;
                if self.foes[i].st == 0 {
                    if self.foes[i].stt <= 0.0 && d < 14.0 && self.tears.len() < 2 {
                        self.foes[i].st = 1;
                        self.foes[i].stt = 0.8;
                    } else if self.foes[i].stt <= 0.0 {
                        self.foes[i].stt = 0.3;
                    }
                } else if self.foes[i].stt <= 0.0 {
                    self.foes[i].st = 0;
                    self.foes[i].stt = 3.0;
                    let from = self.foes[i].pos + Vec3::Y * 1.0;
                    let v = Vec3::new(dirp.x, 0.0, dirp.y) * BASE_SPEED * 0.4;
                    self.tears.push(Tear { pos: from, vel: v, life: 6.0 });
                    self.events.push(Ev::Spit);
                }
            }
            FoeKind::Lullaby => {
                // Turn slowly toward you; walk at a crawl; sing the floor into a ring now and then.
                let want = dirp.x.atan2(dirp.y);
                let mut da = (want - self.foes[i].face + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                da = da.clamp(-1.6 * dt, 1.6 * dt);
                self.foes[i].face += da;
                self.foes[i].stt -= dt;
                match self.foes[i].st {
                    0 => {
                        if d < 12.0 && d > 2.2 && leash_ok(pos, 10.0) {
                            let target = self.chase_target(pos, ppos, grid_w);
                            let mv = Vec3::new(target.x - pos.x, 0.0, target.z - pos.z).normalize_or_zero() * BASE_SPEED * 0.35 * speed * dt;
                            self.foes[i].pos = self.foe_walk(pos, mv);
                            self.foes[i].moving = true;
                        }
                        if self.foes[i].stt <= 0.0 && d < 5.0 {
                            self.foes[i].st = 1;
                            self.foes[i].stt = 0.8;
                        } else if self.foes[i].stt <= 0.0 {
                            self.foes[i].stt = 0.4;
                        }
                    }
                    1 => {
                        if self.foes[i].stt <= 0.0 {
                            self.foes[i].st = 2;
                            self.foes[i].aim = 0.0;
                            self.events.push(Ev::Slam);
                        }
                    }
                    _ => {
                        self.foes[i].aim += 8.0 * dt;
                        let ring = self.foes[i].aim;
                        if self.p.grounded && self.p.phase <= 0.0 && (d - ring).abs() < 0.6 && self.p.iframes <= 0.0 {
                            self.damage(self.foes[i].pos);
                        }
                        if ring > 6.0 {
                            self.foes[i].st = 0;
                            self.foes[i].stt = 5.0;
                            self.foes[i].aim = 0.0;
                        }
                    }
                }
            }
            FoeKind::Mask => {
                let want = dirp.x.atan2(dirp.y);
                let mut da = (want - self.foes[i].face + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                da = da.clamp(-std::f32::consts::FRAC_PI_2 * dt, std::f32::consts::FRAC_PI_2 * dt);
                self.foes[i].stt -= dt;
                if self.foes[i].aim > 0.0 {
                    self.foes[i].aim -= dt;
                }
                match self.foes[i].st {
                    0 => {
                        self.foes[i].face += da;
                        if d < 8.0 && leash_ok(pos, 12.0) {
                            let target = self.chase_target(pos, ppos, grid_w);
                            let mv = Vec3::new(target.x - pos.x, 0.0, target.z - pos.z).normalize_or_zero() * BASE_SPEED * 0.5 * speed * dt;
                            self.foes[i].pos = self.foe_walk(pos, mv);
                            self.foes[i].moving = true;
                        }
                        if d < 6.0 && self.foes[i].aim <= 0.0 {
                            self.foes[i].st = 1;
                            self.foes[i].stt = 0.7;
                        }
                    }
                    1 => {
                        if self.foes[i].stt <= 0.0 {
                            self.foes[i].st = 2;
                            self.foes[i].stt = 0.2;
                            self.events.push(Ev::Slam);
                        }
                    }
                    2 => {
                        if d < 3.0 && self.p.iframes <= 0.0 {
                            self.damage(self.foes[i].pos);
                        }
                        if self.foes[i].stt <= 0.0 {
                            self.foes[i].st = 3;
                            self.foes[i].stt = 0.8;
                        }
                    }
                    _ => {
                        if self.foes[i].stt <= 0.0 {
                            self.foes[i].st = 0;
                            self.foes[i].aim = 2.0; // shield down while it recovers its breath
                        }
                    }
                }
            }
            FoeKind::Moths => {
                // Ring the dreamer; one dives at a time.
                let idx = self.foes[i].aim as usize % 4;
                self.foes[i].t += dt;
                let awake = d < 14.0;
                match self.foes[i].st {
                    0 => {
                        let a = self.t * 0.6 + idx as f32 * std::f32::consts::FRAC_PI_2;
                        let r = 4.0 + (self.t * 0.7 + idx as f32).sin();
                        let target = if awake { Vec3::new(ppos.x + a.cos() * r, 1.6, ppos.z + a.sin() * r) } else { Vec3::new(home.x + a.cos() * 1.5, 1.6, home.z + a.sin() * 1.5) };
                        let mv = (target - pos) * (1.0 - (-dt * 3.0).exp());
                        let np = pos + mv;
                        let (cx, cz) = cell_of(np.x, np.z);
                        self.foes[i].pos = if self.dream.grid.at(cx, cz) == Cell::Wall { pos } else { np };
                        self.foes[i].moving = true;
                        let turn = ((self.t / 2.5) as usize) % 4;
                        if awake && turn == idx && (self.t % 2.5) < dt * 1.5 {
                            self.foes[i].st = 1;
                            self.foes[i].stt = 0.5;
                        }
                    }
                    1 => {
                        self.foes[i].stt -= dt;
                        if self.foes[i].stt <= 0.0 {
                            self.foes[i].st = 2;
                            self.foes[i].stt = 1.1;
                            let dir = Vec3::new(ppos.x - pos.x, 0.4 - pos.y, ppos.z - pos.z).normalize_or_zero();
                            self.foes[i].dir = Vec2::new(dir.x, dir.z);
                            self.foes[i].aim = idx as f32 + 0.0;
                        }
                    }
                    2 => {
                        self.foes[i].stt -= dt;
                        let dir = self.foes[i].dir;
                        let mut np = pos + Vec3::new(dir.x, 0.0, dir.y) * BASE_SPEED * speed * dt;
                        np.y = (pos.y - 3.0 * dt).max(0.6);
                        let (cx, cz) = cell_of(np.x, np.z);
                        if self.dream.grid.at(cx, cz) != Cell::Wall {
                            self.foes[i].pos = np;
                        }
                        self.foes[i].moving = true;
                        if self.foes[i].stt <= 0.0 {
                            self.foes[i].st = 3;
                            self.foes[i].stt = 1.0;
                        }
                    }
                    _ => {
                        self.foes[i].stt -= dt;
                        self.foes[i].pos.y += 2.0 * dt;
                        if self.foes[i].stt <= 0.0 {
                            self.foes[i].st = 0;
                        }
                    }
                }
            }
            FoeKind::Leech => {
                if self.foes[i].st == 2 && self.p.leech == Some(i) {
                    // Riding the dreamer.
                    self.foes[i].pos = Vec3::new(ppos.x, ppos.y + 0.6, ppos.z);
                    self.foes[i].stt -= dt;
                    if self.foes[i].stt <= 0.0 {
                        self.foes[i].stt = 2.0;
                        self.p.iframes = 0.0;
                        self.damage(self.foes[i].pos);
                        self.p.iframes = 0.6;
                    }
                } else {
                    self.foes[i].st = 0;
                    self.foes[i].pos.y = 0.0;
                    if d < 10.0 && leash_ok(pos, 14.0) {
                        self.foes[i].face = dirp.x.atan2(dirp.y);
                        let target = self.chase_target(pos, ppos, grid_w);
                        let mv = Vec3::new(target.x - pos.x, 0.0, target.z - pos.z).normalize_or_zero() * BASE_SPEED * 0.6 * speed * dt;
                        self.foes[i].pos = self.foe_walk(pos, mv);
                        self.foes[i].moving = true;
                    }
                }
            }
            _ => {}
        }
    }

    fn update_extras(&mut self, dt: f32) {
        // Tears drift toward where you were.
        let ppos = self.p.pos;
        let mut hit: Option<Vec3> = None;
        for t in self.tears.iter_mut() {
            t.pos += t.vel * dt;
            t.life -= dt;
            if Vec2::new(t.pos.x - ppos.x, t.pos.z - ppos.z).length() < 0.6 + RADIUS && (t.pos.y - ppos.y - 0.6).abs() < 1.2 {
                hit = Some(t.pos);
                t.life = 0.0;
            }
        }
        let g = &self.dream.grid;
        self.tears.retain(|t| {
            let (cx, cz) = cell_of(t.pos.x, t.pos.z);
            t.life > 0.0 && g.at(cx, cz) != Cell::Wall
        });
        if let Some(from) = hit {
            self.damage(from);
        }
        // A leech lets go after three jumps in two seconds.
        if self.p.leech.is_some() {
            if self.p.shake_t > 0.0 {
                self.p.shake_t -= dt;
                if self.p.shake_t <= 0.0 {
                    self.p.shakes = 0;
                }
            }
            if self.p.shakes >= 3 {
                if let Some(i) = self.p.leech.take() {
                    let away = Vec2::new(self.foes[i].pos.x - ppos.x, self.foes[i].pos.z - ppos.z);
                    let a = if away.length() > 0.01 { away.normalize() } else { Vec2::new(1.0, 0.0) };
                    self.foes[i].st = 0;
                    self.foes[i].stagger = 1.5;
                    let np = self.foe_walk(Vec3::new(ppos.x, 0.0, ppos.z), Vec3::new(a.x, 0.0, a.y) * 3.0);
                    self.foes[i].pos = np;
                    self.events.push(Ev::Shaken);
                }
                self.p.shakes = 0;
            }
        }
        if let Some(i) = self.p.leech {
            if self.foes.get(i).map_or(true, |f| f.dead) {
                self.p.leech = None;
            }
        }
    }

    /// Seconds of leaning into a wall before the dream links.
    pub const LINK_TIME: f32 = 1.2;

    /// How full the link is, 0..1, for the ring in the middle of the view.
    pub fn link_fill(&self) -> f32 {
        (self.link_t / Self::LINK_TIME).clamp(0.0, 1.0)
    }

    /// Touch to link, after LSD Dream Emulator: lean into any wall for a moment and the dream takes you elsewhere.
    /// Once you hold the dream's shard it carries you through a door you did not choose; before that it drops you
    /// somewhere far off in this same dream. Never in nightmares, on other levels or while something holds you.
    fn link_step(&mut self, push: bool, dt: f32) {
        self.link_cd = (self.link_cd - dt).max(0.0);
        let can = push && self.link_cd <= 0.0 && !self.dream.nightmare && self.level() == 0 && self.p.leech.is_none() && !self.reached;
        if !can {
            self.link_t = (self.link_t - dt * 2.0).max(0.0);
            return;
        }
        self.link_t += dt;
        if self.link_t < Self::LINK_TIME {
            return;
        }
        self.link_t = 0.0;
        self.link_cd = 4.0;
        self.events.push(Ev::Linked);
        if self.shard_taken && self.portal_open() && !self.dream.exits.is_empty() {
            self.reached_exit = self.rng.below(self.dream.exits.len());
            self.reached = true;
            if let Some(l) = self.time_limit {
                self.stats.time_bonus = self.t <= l;
            }
            self.events.push(Ev::Reached);
        } else {
            self.link_far();
        }
    }

    /// Drop the dreamer on open floor far from here.
    fn link_far(&mut self) {
        let (cx, cz) = cell_of(self.p.pos.x, self.p.pos.z);
        let g = &self.dream.grid;
        let mut options = vec![];
        for z in 0..g.h as i32 {
            for x in 0..g.w as i32 {
                let d = (x - cx).abs() + (z - cz).abs();
                if d >= 8 && g.floor(x, z) && !self.gone(x, z) && (x as usize, z as usize) != self.dream.portal {
                    options.push((x, z));
                }
            }
        }
        if options.is_empty() {
            return self.teleport_player();
        }
        let (x, z) = options[self.rng.below(options.len())];
        let c = Dream::center((x as usize, z as usize));
        self.p.pos = Vec3::new(c.0, 0.0, c.1);
        self.p.last_safe = self.p.pos;
        self.p.iframes = 1.0;
        self.slide = Vec2::ZERO;
        self.events.push(Ev::Teleported);
    }

    fn gray_step(&mut self, dt: f32) {
        use crate::gray::*;
        if let Some((s, at)) = self.sight_due {
            if self.t >= at && self.level() == 0 {
                self.sight_due = None;
                // Ahead of you, far off, where you will look.
                let f = if self.p.dir.length() > 0.1 { self.p.dir.normalize() } else { Vec2::new(0.0, -1.0) };
                let pos = Vec3::new(self.p.pos.x + f.x * 30.0, 0.0, self.p.pos.z + f.y * 30.0);
                self.sighting = Some((s, pos, self.t));
                self.events.push(Ev::Sighted(s));
            }
        }
        if self.sighting.map_or(false, |(_, _, t0)| self.t - t0 > crate::sightings::LASTS) {
            self.sighting = None;
        }
        if let Some(due) = self.gray_due {
            if self.t >= due && self.level() == 0 && !self.reached {
                self.gray_due = None;
                self.gray = Some(GrayMan::new(arrive(self.p.pos, self.p.dir)));
                self.events.push(Ev::GrayCame);
            }
        }
        let me = self.p.pos;
        if let Some(g) = self.gray.as_mut() {
            match g.step(me, dt) {
                Step::Touched => self.events.push(Ev::GrayTouch),
                Step::Gone => {
                    self.gray = None;
                    self.events.push(Ev::GrayGone);
                }
                Step::Walking => {}
            }
        }
    }

    /// Seen from a small dreamer's height (the Tiny twist, or the Small effect).
    pub fn tiny(&self) -> bool {
        self.mods.has_twist(Twist::Tiny) || self.effect == Some(crate::effects::Effect::Small)
    }

    pub fn teleport_player(&mut self) {
        let (cx, cz) = cell_of(self.p.pos.x, self.p.pos.z);
        let mut options = vec![];
        for dz in -4i32..=4 {
            for dx in -4i32..=4 {
                let (x, z) = (cx + dx, cz + dz);
                let d = dx.abs() + dz.abs();
                if (3..=5).contains(&d) && self.dream.grid.floor(x, z) && !self.gone(x, z) && (x as usize, z as usize) != self.dream.portal {
                    options.push((x, z));
                }
            }
        }
        if options.is_empty() {
            return;
        }
        let (x, z) = options[self.rng.below(options.len())];
        let c = Dream::center((x as usize, z as usize));
        self.p.pos = Vec3::new(c.0, 0.0, c.1);
        self.p.last_safe = self.p.pos;
        self.p.iframes = 1.0;
        self.events.push(Ev::Teleported);
    }

    fn chase_target(&self, pos: Vec3, ppos: Vec3, _w: usize) -> Vec3 {
        let (cx, cz) = cell_of(pos.x, pos.z);
        let g = &self.dream.grid;
        if cx < 0 || cz < 0 || cx as usize >= g.w || cz as usize >= g.h || self.field.is_empty() {
            return ppos;
        }
        let here = self.field[g.idx(cx as usize, cz as usize)];
        if here <= 0 {
            return ppos;
        }
        let mut best = (here, None);
        for (dx, dz) in DIRS {
            let (nx, nz) = (cx + dx, cz + dz);
            if g.floor(nx, nz) {
                let d = self.field[g.idx(nx as usize, nz as usize)];
                if d >= 0 && d < best.0 {
                    best = (d, Some((nx as usize, nz as usize)));
                }
            }
        }
        match best.1 {
            Some(c) => v3(Dream::center(c), 0.0),
            None => pos,
        }
    }

    // ------------------------------------------------------------ boss

    fn update_boss(&mut self, dt: f32) {
        let ppos = self.p.pos;
        let freeze = self.freeze > 0.0;
        let diff = self.mods.foe_speed * (1.0 + 0.3 * self.fray());
        let Some(mut b) = self.boss.take() else { return };
        if b.dead {
            self.boss = Some(b);
            return;
        }
        if !freeze {
            b.t += dt;
        }
        let to = Vec2::new(ppos.x - b.pos.x, ppos.z - b.pos.z);
        let d = to.length();
        let dir = if d > 0.01 { to / d } else { b.dir };
        let mut touch = false;
        if !freeze {
            match b.state {
                BossState::Stalk => {
                    let spd = BASE_SPEED * (0.55 + 0.08 * b.tier as f32).min(0.9) * diff.min(1.6);
                    b.dir = dir;
                    self.move_boss(&mut b, dir * spd * dt);
                    if b.t > 3.0 || d < 4.0 {
                        b.state = BossState::Windup;
                        b.t = 0.0;
                        self.events.push(Ev::BossWindup);
                    }
                    touch = d < 1.4;
                }
                BossState::Windup => {
                    b.dir = dir;
                    let wind = (0.9 - 0.05 * b.tier as f32).max(0.5);
                    if b.t >= wind {
                        b.state = BossState::Lunge;
                        b.t = 0.0;
                        self.events.push(Ev::BossLunge);
                    }
                }
                BossState::Lunge => {
                    let mv = b.dir * 12.0 * dt;
                    self.move_boss(&mut b, mv);
                    touch = d < 1.6;
                    if b.t >= 0.55 {
                        b.state = BossState::Rest;
                        b.t = 0.0;
                    }
                }
                BossState::Rest => {
                    if b.t >= 2.4 {
                        b.state = BossState::Stalk;
                        b.t = 0.0;
                    }
                }
            }
        }
        let bpos = b.pos;
        self.boss = Some(b);
        if touch {
            self.damage(bpos);
        }
    }

    fn move_boss(&self, b: &mut Boss, mv: Vec2) {
        let cur = cell_of(b.pos.x, b.pos.z);
        let nx = b.pos.x + mv.x;
        if !self.solid_at_r(nx, b.pos.z, cur, 0.7) {
            b.pos.x = nx;
        }
        let nz = b.pos.z + mv.y;
        if !self.solid_at_r(b.pos.x, nz, cur, 0.7) {
            b.pos.z = nz;
        }
    }

    fn solid_at_r(&self, x: f32, z: f32, cur: (i32, i32), r: f32) -> bool {
        for (ox, oz) in [(-r, -r), (r, -r), (-r, r), (r, r)] {
            let (cx, cz) = cell_of(x + ox, z + oz);
            if self.dream.grid.at(cx, cz) == Cell::Wall && (cx, cz) != cur {
                return true;
            }
        }
        false
    }

    // ------------------------------------------------------------ pickups

    fn update_pickups(&mut self, dt: f32) {
        // Shard call hauls the nearest piece in, a cell at a time.
        if self.call > 0.0 && self.shard_sealed() && self.level() == 0 {
            self.call_acc += dt;
            if self.call_acc >= 0.22 {
                self.call_acc = 0.0;
                let me = cell_of(self.p.pos.x, self.p.pos.z);
                let mep = (me.0.max(0) as usize, me.1.max(0) as usize);
                let near = self.pieces_taken.iter().zip(&self.dream.pieces).enumerate().filter(|(_, (t, _))| !**t).map(|(i, (_, c))| (i, *c)).min_by_key(|(_, c)| (c.0 as i32 - me.0).abs() + (c.1 as i32 - me.1).abs());
                if let Some((i, c)) = near {
                    if (c.0 as i32 - me.0).abs() + (c.1 as i32 - me.1).abs() <= 12 {
                        if let Some(path) = self.dream.grid.path(c, mep) {
                            if path.len() > 1 {
                                self.dream.pieces[i] = path[1];
                            }
                        }
                    }
                }
            }
        }
        // Shard call drags the shard toward you.
        if self.call > 0.0 && !self.shard_taken && !self.shard_sealed() {
            let to = self.p.pos + Vec3::Y * 0.9 - self.shard_pos;
            if to.length() < 24.0 && to.length() > 0.05 {
                let step = (to.normalize() * 4.5 * dt).clamp_length_max(to.length());
                let np = self.shard_pos + step;
                let (cx, cz) = cell_of(np.x, np.z);
                if self.dream.grid.at(cx, cz) != Cell::Wall {
                    self.shard_pos = np;
                }
            }
        }
        if !self.shard_taken && !self.dream.nightmare && !self.shard_sealed() && self.mods.has_twist(Twist::Echo) {
            if let Some(g) = self.echo_ghost() {
                if (g + Vec3::Y * 0.9 - self.shard_pos).length() < 0.9 {
                    self.shard_taken = true;
                    self.events.push(Ev::Shard);
                }
            }
        }
        let ground = self.level() == 0;
        if ground && !self.shard_taken && !self.dream.nightmare && !self.shard_sealed() && (self.p.pos + Vec3::Y * 0.9 - self.shard_pos).length() < 1.25 {
            self.shard_taken = true;
            self.chain();
            self.events.push(Ev::Shard);
        }
        let here = self.p.pos;
        let near = |c: Pos, r: f32| (here - v3(Dream::center(c), 0.0)).truncate_xz().length() < r && here.y < 2.5;
        for i in 0..self.pieces_taken.len() {
            if ground && !self.pieces_taken[i] && near(self.dream.pieces[i], 1.25) {
                self.pieces_taken[i] = true;
                self.chain();
                self.events.push(Ev::Piece);
                if !self.shard_sealed() {
                    self.events.push(Ev::Unsealed);
                    // The pieces fuse in your hand: no walk back to the beacon.
                    if !self.shard_taken && !self.dream.nightmare {
                        self.shard_taken = true;
                        self.shard_pos = here + Vec3::Y * 0.9;
                        self.events.push(Ev::Shard);
                    }
                }
            }
        }
        if self.shard_taken && self.rift.is_none() && !self.dream.nightmare {
            self.open_rift();
        }
        if let (Some(c), false) = (self.note_at, self.note_taken) {
            if ground && self.plane == 0 && near(c, 1.5) {
                self.note_taken = true;
                self.p.lucid.notice(0.3);
                self.events.push(Ev::Note);
            }
        }
        if let (Some(c), false) = (self.secret_at, self.secret_found) {
            if self.plane == 0 && cell_of(here.x, here.z) == (c.0 as i32, c.1 as i32) {
                self.secret_found = true;
                self.events.push(Ev::Secret);
            }
        }
        if let (Some((e, c)), false) = (self.effect_at, self.effect_taken) {
            if ground && self.plane == 0 && near(c, 1.3) {
                self.effect_taken = true;
                self.effect = Some(e);
                self.events.push(Ev::Effect(e));
            }
        }
        self.packet_refused = (self.packet_refused - dt).max(0.0);
        if let (Some(c), false) = (self.packet_at, self.packet_taken) {
            if ground && self.plane == 0 && self.packet_refused <= 0.0 && near(c, 1.3) {
                self.packet_taken = true;
                self.events.push(Ev::Packet);
            }
        }
        for i in 0..self.caches_open.len() {
            if !self.caches_open[i] && self.dream.cache_plane.get(i).map_or(0, |p| *p as usize) == self.plane && near(self.dream.caches[i], 1.3) {
                self.caches_open[i] = true;
                self.chain();
                self.events.push(Ev::Cache(i));
            }
        }
        for i in 0..self.tokens_taken.len() {
            if !self.tokens_taken[i] && self.dream.token_plane.get(i).map_or(0, |p| *p as usize) == self.plane && near(self.dream.tokens[i], 1.2) {
                self.tokens_taken[i] = true;
                self.chain();
                self.events.push(Ev::Token);
                if !self.wish_done && self.tokens_taken.iter().all(|t| *t) {
                    self.wish_done = true;
                    self.events.push(Ev::Wish);
                }
            }
        }
        if here.y < 2.5 {
            for ev in self.quests.step(self.plane, here.x, here.z) {
                self.chain();
                self.events.push(Ev::Quest(ev));
            }
        }
        for i in 0..self.lit.len() {
            if ground && !self.lit[i] && near(self.dream.lanterns[i], 1.6) {
                self.lit[i] = true;
                self.checkpoint = v3(Dream::center(self.dream.lanterns[i]), 0.0);
                self.p.lucid.notice(0.12);
                self.events.push(Ev::Lantern);
            }
        }
        for i in 0..self.sigils_taken.len() {
            if !self.sigils_taken[i] {
                let c = Dream::center(self.dream.sigils[i]);
                if (self.p.pos - v3(c, 0.0)).truncate_xz().length() < 1.2 {
                    self.sigils_taken[i] = true;
                    self.events.push(Ev::Sigil);
                }
            }
        }
        let mut i = 0;
        while i < self.motes.len() {
            self.motes[i].life -= dt;
            let m = self.motes[i];
            if (m.pos - self.p.pos).truncate_xz().length() < 1.1 && self.p.lucid.v < 1.0 {
                let u = self.unit();
                self.p.lucid.steady(u);
                self.events.push(Ev::Calm);
                self.motes.swap_remove(i);
            } else if m.life <= 0.0 {
                self.motes.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// Districts, the map, the chain, springs and meteors.
    fn update_world(&mut self, dt: f32, feature: Feature) {
        self.chain_t = (self.chain_t - dt).max(0.0);
        self.spring_cd = (self.spring_cd - dt).max(0.0);
        let (cx, cz) = cell_of(self.p.pos.x, self.p.pos.z);
        // Districts: entering one names it and sets your dreamstone.
        let now = self.dream.districts.iter().position(|d| d.contains((cx, cz)));
        if now != self.district && self.p.grounded && self.plane == 0 {
            if let Some(i) = now {
                if !self.visited[i] {
                    self.visited[i] = true;
                    self.p.lucid.notice(0.07);
                    self.events.push(Ev::District(i));
                }
                let a = self.dream.districts[i].anchor;
                let lit_here = self.dream.lanterns.iter().zip(&self.lit).any(|(c, l)| *l && self.dream.districts[i].contains((c.0 as i32, c.1 as i32)));
                if !lit_here {
                    self.checkpoint = v3(Dream::center(a), 0.0);
                }
            }
            self.district = now;
        }
        // The map fills in as you see it.
        self.seen_t += dt;
        if self.seen_t > 0.2 {
            self.seen_t = 0.0;
            let r = (self.sight() * 0.9 / CELL).ceil() as i32 + 1;
            let g = &self.dream.grid;
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx * dx + dz * dz > r * r {
                        continue;
                    }
                    let (x, z) = (cx + dx, cz + dz);
                    if x < 0 || z < 0 || x >= g.w as i32 || z >= g.h as i32 {
                        continue;
                    }
                    let i = z as usize * g.w + x as usize;
                    if !self.seen[i] {
                        self.seen[i] = true;
                        if g.cells[i] == Cell::Floor {
                            self.seen_floor += 1;
                        }
                    }
                }
            }
            if !self.mapped && self.explored() >= 0.95 && !self.dream.nightmare {
                self.mapped = true;
                self.events.push(Ev::Mapped);
            }
        }
        // Springs throw you up.
        if feature == Feature::Bounce && self.p.grounded && self.spring_cd <= 0.0 && self.level() == 0 {
            let here = self.p.pos;
            if self.dream.springs.iter().any(|c| (here - v3(Dream::center(*c), 0.0)).truncate_xz().length() < 0.9) {
                self.p.vy = JUMP_V * 1.75 * self.mods.jump;
                self.p.grounded = false;
                self.p.coyote = 0.0;
                self.spring_cd = 0.6;
                self.events.push(Ev::Spring);
            }
        }
        // Meteors: a shadow grows where you stand, then it lands.
        if (feature == Feature::Meteors || self.turn_is(crate::turns::TurnKind::Starfall)) && !self.dream.nightmare {
            self.meteor_t += dt;
            let every = (3.6 - self.dream.depth as f32 * 0.08).max(1.8);
            if self.meteor_t >= every {
                self.meteor_t = 0.0;
                let a = self.rng.f() * std::f32::consts::TAU;
                let r = self.rng.f() * 3.0;
                let lead = Vec3::new(self.p.dir.x, 0.0, self.p.dir.y) * if self.p.moving { 2.5 } else { 0.0 };
                let at = self.p.pos + lead + Vec3::new(a.cos() * r, 0.0, a.sin() * r);
                self.meteors.push(Meteor { pos: Vec3::new(at.x, 0.0, at.z), t: 1.6 });
            }
            let mut i = 0;
            while i < self.meteors.len() {
                self.meteors[i].t -= dt;
                if self.meteors[i].t <= 0.0 {
                    let m = self.meteors.swap_remove(i);
                    self.events.push(Ev::Meteor);
                    if (m.pos - self.p.pos).truncate_xz().length() < 1.5 && self.p.pos.y < 1.2 {
                        self.damage(m.pos);
                    }
                } else {
                    i += 1;
                }
            }
        }
    }

    /// Is the shard worth drawing through the walls right now?
    pub fn shard_visible_far(&self) -> bool {
        if self.shard_taken || self.shard_sealed() {
            return false;
        }
        let d = (self.shard_pos - self.p.pos).length();
        d < self.mods.sense * if self.mods.dowsing { 3.0 } else { 1.0 } || self.mods.has_twist(Twist::Blackout)
    }
}

// Small helper for Vec3 -> ground plane distance.
trait TruncateXz {
    fn truncate_xz(self) -> Vec2;
}
impl TruncateXz for Vec3 {
    fn truncate_xz(self) -> Vec2 {
        Vec2::new(self.x, self.z)
    }
}

fn make_foe(s: Spawn, elite: Elite) -> Foe {
    let pos = v3(Dream::center(s.cell), if s.kind == FoeKind::Drifter { 0.6 } else { 0.0 });
    let to = v3(Dream::center(s.to), pos.y);
    Foe {
        kind: s.kind, pos, home: pos, to, spawn: s, t: 0.0, hp: s.kind.hp() + if elite == Elite::Big { 1 } else { 0 },
        stagger: 0.0, alert: 0.0, moving: false, seen: false, elite, dead: false, unravel: 0.0, calm: 0.0, cool: 0.0, face: 0.0, beam: s.phase,
        st: 0, stt: 0.0, aim: 0.0, dir: Vec2::new(0.0, 1.0),
    }
}

/// A foe stood at `at` facing +Z, for debug close-ups.
pub fn debug_foe(kind: FoeKind, at: Vec3) -> Foe {
    let s = Spawn { kind, plane: 0, cell: (0, 0), to: (0, 0), phase: at.x };
    let mut f = make_foe(s, Elite::None);
    f.pos = at;
    f.home = at;
    f.to = at;
    f
}

/// Moths come four to a flock; everything else comes alone.
fn make_foes(s: Spawn, elite: Elite) -> Vec<Foe> {
    if s.kind == FoeKind::Moths {
        (0..4)
            .map(|k| {
                let mut f = make_foe(s, elite);
                f.aim = k as f32;
                f.hp = 1;
                f
            })
            .collect()
    } else {
        vec![make_foe(s, elite)]
    }
}

#[cfg(test)]
mod foe_tests {
    use super::*;

    fn arena(kind: FoeKind, off: f32) -> Sim {
        let run = Run::new(1, true, 0, false, vec![]);
        let dream = generate(Theme::Awakening, 9, 5, false, false);
        let mut sim = Sim::new(dream, Mods::from_run(&run, &[]), 3, 1, true, 0);
        sim.foes.clear();
        let c = Dream::center(sim.dream.start);
        sim.p.pos = Vec3::new(c.0, 0.0, c.1);
        sim.p.iframes = 0.0;
        let sp = Spawn { kind, plane: 0, cell: sim.dream.start, to: sim.dream.start, phase: 0.0 };
        let mut f = make_foe(sp, Elite::None);
        f.pos = Vec3::new(c.0 + off, 0.0, c.1);
        f.home = f.pos;
        sim.foes.push(f);
        sim
    }

    fn run(sim: &mut Sim, secs: f32, inp: Input) {
        for _ in 0..(secs * 60.0) as i32 {
            sim.step(&inp, 1.0 / 60.0);
        }
    }

    /// No look input: the tests turn the dreamer with `face`, and through your eyes you face where you look.
    fn idle() -> Input {
        Input { mv: Vec2::ZERO, view: Vec2::ZERO, jump: false, strike: false, shift: false, talk: false, ability: [false; SLOTS], hands: false, calm: false }
    }

    fn pin(sim: &mut Sim) {
        for f in sim.foes.iter_mut() {
            f.to = f.home;
        }
    }

    fn face(sim: &mut Sim, toward: Vec3) {
        sim.p.dir = Vec2::new(toward.x - sim.p.pos.x, toward.z - sim.p.pos.z).normalize_or_zero();
    }

    #[test]
    fn a_tooth_lunges_and_then_has_to_recover() {
        let mut s = arena(FoeKind::Tooth, 5.0);
        run(&mut s, 3.0, idle());
        assert!(s.stats.hits >= 1 || s.foes[0].st != 0, "the tooth did nothing");
    }

    #[test]
    fn holding_the_key_near_a_fear_fills_the_ring_and_it_dissolves() {
        let mut s = arena(FoeKind::Pacer, 2.2);
        pin(&mut s);
        let at = s.foes[0].pos;
        face(&mut s, at);
        let hold = Input { calm: true, ..idle() };
        run(&mut s, CALM_SECS * 0.5, hold);
        assert!(s.foes[0].calm > 0.4 && s.foes[0].calm < 0.7, "half way: {}", s.foes[0].calm);
        assert!(s.listen.is_some(), "the HUD shows the ring");
        assert!(!s.foes[0].harmful(), "a fear half heard stops attacking");
        assert!(!s.foes[0].dead);
        run(&mut s, CALM_SECS * 0.7, hold);
        assert!(s.foes[0].dead, "heard out, it is gone");
        assert_eq!(s.stats.calmed, 1);
        assert_eq!(s.stats.kills, 0, "calming is not killing");
        assert_eq!(s.stats.hits, 0, "and it never touched you");
        let evs = s.take_events();
        assert!(evs.contains(&Ev::Listen));
        assert!(evs.contains(&Ev::Calmed(FoeKind::Pacer)));
        assert!(!s.motes.is_empty(), "it leaves a fragment you can take");
    }

    #[test]
    fn standing_still_facing_a_fear_is_listening_too() {
        let mut s = arena(FoeKind::Sentry, 2.2);
        pin(&mut s);
        let at = s.foes[0].pos;
        face(&mut s, at);
        run(&mut s, STILL_LISTEN + CALM_SECS + 0.5, idle());
        assert!(s.foes[0].dead && s.stats.calmed == 1);
    }

    #[test]
    fn turning_your_back_or_walking_off_does_not_calm_it() {
        let mut s = arena(FoeKind::Pacer, 2.2);
        pin(&mut s);
        s.p.dir = Vec2::new(-1.0, 0.0);
        run(&mut s, 3.0, Input { calm: true, ..idle() });
        assert_eq!(s.foes[0].calm, 0.0, "you have to face it");
        let mut s = arena(FoeKind::Pacer, 9.0);
        pin(&mut s);
        let at = s.foes[0].pos;
        face(&mut s, at);
        run(&mut s, 3.0, Input { calm: true, ..idle() });
        assert_eq!(s.foes[0].calm, 0.0, "and be close");
    }

    #[test]
    fn a_fear_being_heard_slows_and_stays_off_you() {
        // A drifter sweeps back and forth; heard half out it barely moves.
        let mut a = arena(FoeKind::Pacer, 1.2);
        let mut b = arena(FoeKind::Pacer, 1.2);
        for s in [&mut a, &mut b] {
            s.foes[0].to = s.foes[0].home + Vec3::new(6.0, 0.0, 0.0);
            s.p.iframes = 99.0;
        }
        run(&mut a, 0.6, idle());
        b.foes[0].calm = 0.3;
        run(&mut b, 0.6, idle());
        let moved = |s: &Sim| (s.foes[0].pos - s.foes[0].home).length();
        assert!(moved(&b) < moved(&a) * 0.8, "calm foe {} vs wild {}", moved(&b), moved(&a));
    }

    #[test]
    fn a_calm_foe_on_top_of_you_does_no_harm() {
        let mut s = arena(FoeKind::Pacer, 0.0);
        pin(&mut s);
        s.foes[0].calm = CALM_STOP + 0.01;
        run(&mut s, 1.0, Input { calm: true, ..idle() });
        assert_eq!(s.stats.hits, 0);
        let mut s = arena(FoeKind::Pacer, 0.0);
        run(&mut s, 2.0, idle());
        assert!(s.stats.hits > 0, "an unheard one does");
    }

    #[test]
    fn a_calm_that_is_not_kept_up_ebbs() {
        let mut s = arena(FoeKind::Pacer, 2.2);
        pin(&mut s);
        let at = s.foes[0].pos;
        face(&mut s, at);
        run(&mut s, 1.0, Input { calm: true, ..idle() });
        let k = s.foes[0].calm;
        s.p.dir = Vec2::new(-1.0, 0.0);
        run(&mut s, 1.0, idle());
        assert!(s.foes[0].calm < k);
    }

    #[test]
    fn a_flock_of_moths_is_one_fear() {
        let mut s = arena(FoeKind::Moths, 2.0);
        let sp = s.foes[0].spawn;
        s.foes.clear();
        s.foes.extend(make_foes(sp, Elite::None));
        s.p.iframes = 99.0;
        let n = s.foes.len();
        assert!(n > 1);
        let at = s.foes[0].pos;
        face(&mut s, at);
        s.foes[0].pos = Vec3::new(s.p.pos.x + 2.0, 0.0, s.p.pos.z);
        run(&mut s, CALM_SECS + 1.5, Input { calm: true, ..idle() });
        assert!(s.foes.iter().all(|f| f.dead), "the whole flock goes");
        assert_eq!(s.stats.calmed, 1);
    }

    #[test]
    fn striking_a_fear_leaves_less_behind_than_listening() {
        let motes = |strike: bool| {
            let mut n = 0;
            for seed in 0..30u64 {
                let mut s = arena(FoeKind::Pacer, 1.0);
                pin(&mut s);
                s.rng = Rng::new(seed);
                let at = s.foes[0].pos;
                face(&mut s, at);
                s.foes[0].hp = 1;
                if strike {
                    run(&mut s, 0.1, Input { strike: true, ..idle() });
                } else {
                    run(&mut s, CALM_SECS + 0.3, Input { calm: true, ..idle() });
                }
                assert!(s.foes[0].dead, "seed {seed}");
                n += s.motes.len();
            }
            n
        };
        assert_eq!(motes(false), 30, "listening always leaves a fragment");
        assert!(motes(true) < 15, "striking mostly leaves nothing");
    }

    #[test]
    fn a_leech_latches_and_three_jumps_shake_it() {
        let mut s = arena(FoeKind::Leech, 0.6);
        run(&mut s, 0.2, idle());
        assert_eq!(s.p.leech, Some(0));
        let nerve = s.p.lucid.v;
        run(&mut s, 2.3, idle());
        assert!(s.p.lucid.v < nerve, "a latched leech drains nerve");
        let jump = Input { jump: true, ..idle() };
        for _ in 0..3 {
            run(&mut s, 0.02, jump.clone());
            run(&mut s, 0.3, idle());
        }
        assert!(s.p.leech.is_none(), "three jumps shake the leech off");
    }

    #[test]
    fn a_mask_blocks_a_front_strike() {
        let mut s = arena(FoeKind::Mask, 1.6);
        s.foes[0].face = -std::f32::consts::FRAC_PI_2; // faces the player (negative x)
        s.p.dir = Vec2::new(1.0, 0.0);
        s.foes[0].stagger = 0.0;
        let hp = s.foes[0].hp;
        s.step(&Input { strike: true, ..idle() }, 1.0 / 60.0);
        assert_eq!(s.foes[0].hp, hp, "the shield turns the strike");
    }

    #[test]
    fn a_weeper_spits_tears() {
        let mut s = arena(FoeKind::Weeper, 9.0);
        run(&mut s, 5.0, idle());
        assert!(!s.tears.is_empty() || s.stats.hits > 0);
    }

    #[test]
    fn moths_come_four_at_a_time() {
        let sp = Spawn { kind: FoeKind::Moths, plane: 0, cell: (3, 3), to: (3, 3), phase: 0.0 };
        assert_eq!(make_foes(sp, Elite::None).len(), 4);
    }

    fn on(theme: Theme, seed: u64) -> Sim {
        let run = Run::new(1, true, 0, false, vec![]);
        let dream = generate(theme, 5, seed, false, false);
        let mut sim = Sim::new(dream, Mods::from_run(&run, &[]), 3, 1, true, 0);
        sim.foes.clear();
        sim
    }

    #[test]
    fn the_tide_slows_what_stands_in_it() {
        let mut sim = on(Theme::TidalAtrium, 3);
        let (c, _) = sim.tide_band();
        let x = Dream::center(sim.dream.start).0;
        sim.p.pos = Vec3::new(x, 0.0, c);
        assert!(sim.in_tide(sim.p.pos.z));
        let mut dry = on(Theme::TidalAtrium, 3);
        dry.t = sim.t;
        let far = if c > sim.dream.grid.h as f32 * CELL * 0.5 { 2.0 } else { sim.dream.grid.h as f32 * CELL - 2.0 };
        dry.p.pos = Vec3::new(x, 0.0, far);
        assert!(!dry.in_tide(far));
    }

    #[test]
    fn the_gale_blows_in_gusts_and_both_ways() {
        let mut sim = on(Theme::GaleTerraces, 2);
        let mut seen = [false, false];
        for i in 0..(30.0 * 60.0) as i32 {
            sim.t = i as f32 / 60.0;
            let p = sim.gale_push();
            assert!(p.abs() <= 3.4 + 1e-3);
            if p > 0.5 {
                seen[0] = true;
            }
            if p < -0.5 {
                seen[1] = true;
            }
        }
        assert!(seen[0] && seen[1]);
        sim.t = 1.0;
        assert_eq!(sim.gale_push(), 0.0, "calm between gusts");
    }

    #[test]
    fn a_warp_pad_carries_you_to_its_twin() {
        for seed in 0..40 {
            let mut sim = on(Theme::HallOfDoors, seed);
            let Some(&(a, b)) = sim.dream.pads.first() else { continue };
            let ca = Dream::center(a);
            sim.p.pos = Vec3::new(ca.0, 0.0, ca.1);
            sim.p.grounded = true;
            sim.step(&Input::default(), 1.0 / 60.0);
            let cb = Dream::center(b);
            assert!((sim.p.pos.x - cb.0).abs() < 1.0 && (sim.p.pos.z - cb.1).abs() < 1.0, "seed {seed}");
            return;
        }
        panic!("no hall of doors had a pad in 40 seeds");
    }
}

#[cfg(test)]
mod plane_tests {
    use super::*;

    fn open_sim() -> Sim {
        let run = Run::new(1, true, 0, false, vec![]);
        for seed in 0..40 {
            let d = generate(Theme::Observatory, 4, seed, false, false);
            if d.planes.iter().any(|p| p.level == 1) && d.planes.iter().any(|p| p.level == -1) {
                let mut s = Sim::new(d, Mods::from_run(&run, &[]), 3, 1, true, 0);
                s.foes.clear();
                s.parked.clear();
                return s;
            }
        }
        panic!("no dream with every plane");
    }
    fn tick(s: &mut Sim, inp: Input, n: usize) {
        for _ in 0..n {
            s.step(&inp, 1.0 / 60.0);
        }
    }
    fn stand(s: &mut Sim, c: Pos) {
        s.p.pos = v3(Dream::center(c), 0.0);
        s.p.vy = 0.0;
        s.p.grounded = true;
    }
    fn idle() -> Input {
        Input { view: Vec2::new(0.0, -1.0), ..Input::default() }
    }

    #[test]
    fn landing_inside_a_wall_does_not_trap_you() {
        let mut s = open_sim();
        let g = s.dream.grid.clone();
        let wall = (1..g.h as i32 - 1)
            .flat_map(|z| (1..g.w as i32 - 1).map(move |x| (x, z)))
            .find(|&(x, z)| g.at(x, z) == Cell::Wall && DIRS.iter().any(|(dx, dz)| g.floor(x + dx, z + dz)))
            .expect("a wall beside floor");
        stand(&mut s, (wall.0 as usize, wall.1 as usize));
        tick(&mut s, idle(), 2);
        let start = s.p.pos;
        assert!(!s.solid_at(start.x, start.z, cell_of(start.x, start.z)), "still inside the wall");
        assert!(start.distance(v3(Dream::center((wall.0 as usize, wall.1 as usize)), 0.0)) < CELL * 1.5, "moved too far");
    }

    #[test]
    fn an_errand_from_a_character_sends_you_across_planes_and_pays() {
        let mut s = open_sim();
        let q = (0..s.quests.quests.len()).next().expect("characters with errands");
        let gi = s.quests.quests[q].giver;
        let talk_to = |s: &mut Sim| {
            s.p.pos = s.npcs[gi].pos + Vec3::new(1.0, 0.0, 0.0);
            if s.plane != s.npcs[gi].plane as usize {
                s.debug_plane(s.npcs[gi].plane as usize);
                s.p.pos = s.npcs[gi].pos + Vec3::new(1.0, 0.0, 0.0);
            }
            let mut evs = vec![];
            for _ in 0..12 {
                tick(s, Input { talk: true, ..idle() }, 1);
                tick(s, idle(), 2);
                evs.extend(s.take_events());
                if s.talk.is_none() {
                    break;
                }
            }
            evs
        };
        let ev = talk_to(&mut s);
        assert!(ev.contains(&Ev::Quest(crate::quests::QuestEv::Accepted(q))), "{ev:?}");
        for m in s.quests.quests[q].marks.clone() {
            s.debug_plane(m.plane as usize);
            stand(&mut s, m.cell);
            tick(&mut s, idle(), 2);
        }
        assert_eq!(s.quests.stage[q], crate::quests::Stage::Return);
        let ev = talk_to(&mut s);
        assert!(ev.iter().any(|e| matches!(e, Ev::Quest(crate::quests::QuestEv::Done(qq, _)) if *qq == q)), "{ev:?}");
    }

    #[test]
    fn shift_rides_and_falls_between_planes() {
        let mut s = open_sim();
        // Shift to the other side where both sides have ground, and back.
        let side = crate::planes::sides(&s.dream.planes)[1];
        let start = s.dream.start;
        assert!(s.dream.planes[side].grid.floor(start.0 as i32, start.1 as i32));
        stand(&mut s, start);
        tick(&mut s, Input { shift: true, ..idle() }, 1);
        assert_eq!(s.plane, side);
        assert_eq!(s.dream.grid.cells, s.dream.planes[side].grid.cells);
        tick(&mut s, idle(), 40);
        tick(&mut s, Input { shift: true, ..idle() }, 1);
        assert_eq!(s.plane, 0);
        // The updraft carries you up to the sky.
        let lift = s.dream.planes[0].lifts[0];
        stand(&mut s, lift);
        tick(&mut s, Input { jump: true, ..idle() }, 1);
        assert_eq!(s.level(), 1, "updraft");
        tick(&mut s, idle(), 90);
        assert!(s.p.grounded, "landed on the sky island");
        // Off the edge of a sky island you fall back to the dream (or the underworld).
        let g = s.dream.grid.clone();
        let w = g.w;
        let edge = (0..g.cells.len()).map(|i| (i % w, i / w)).find(|&(x, z)| {
            g.cells[z * w + x] == Cell::Floor && g.at(x as i32 + 1, z as i32) == Cell::Void && g.at(x as i32 + 2, z as i32) == Cell::Void && s.dream.planes[0].grid.floor(x as i32 + 1, z as i32)
        });
        if let Some(e) = edge {
            stand(&mut s, e);
            s.p.pos.x += CELL * 0.9;
            s.p.grounded = false;
            tick(&mut s, idle(), 240);
            assert_eq!(s.level(), 0, "fell to the dream");
        }
        // And from the underworld, the roots take you home.
        let under = s.dream.planes.iter().position(|p| p.level == -1).unwrap();
        let root = s.dream.planes[under].lifts[0];
        s.debug_plane(under);
        stand(&mut s, root);
        tick(&mut s, Input { jump: true, ..idle() }, 1);
        assert_eq!(s.plane, 0, "roots");
    }
}

#[cfg(test)]
mod being_tests {
    use super::*;
    use crate::beings::NpcKind;

    fn sim_with(kind: NpcKind) -> Sim {
        let run = Run::new(1, true, 0, false, vec![]);
        for t in ALL_THEMES {
            for seed in 0..12 {
                let d = generate(t, 7, seed, false, false);
                if d.npcs.iter().any(|n| n.kind == kind) {
                    let mut s = Sim::new(d, Mods::from_run(&run, &[]), 3, 1, true, 0);
                    s.foes.clear();
                    s.parked.clear();
                    return s;
                }
            }
        }
        panic!("no {kind:?}");
    }
    fn talk_through(s: &mut Sim, i: usize) {
        let c = s.npcs[i].pos + Vec3::new(1.2, 0.0, 0.0);
        s.p.pos = c;
        let talk = Input { talk: true, view: Vec2::new(0.0, -1.0), ..Input::default() };
        let idle = Input { view: Vec2::new(0.0, -1.0), ..Input::default() };
        for _ in 0..12 {
            s.step(&talk, 1.0 / 60.0);
            s.step(&idle, 1.0 / 60.0);
            s.p.pos = c;
            if s.talk.is_none() {
                break;
            }
        }
        assert!(s.talk.is_none(), "conversation never ended");
    }

    #[test]
    fn keeper_marks_the_pieces() {
        let mut s = sim_with(NpcKind::Keeper);
        let i = s.npcs.iter().position(|n| n.kind == NpcKind::Keeper).unwrap();
        let w = s.dream.grid.w;
        talk_through(&mut s, i);
        assert_eq!(s.npcs[i].stage, 2);
        for p in &s.dream.pieces {
            assert!(s.seen[p.1 * w + p.0], "piece not marked");
        }
    }

    #[test]
    fn the_lost_one_wants_its_keepsake() {
        let mut s = sim_with(NpcKind::LostOne);
        let i = s.npcs.iter().position(|n| n.kind == NpcKind::LostOne).unwrap();
        talk_through(&mut s, i);
        assert_eq!(s.npcs[i].stage, 1, "quest given");
        talk_through(&mut s, i);
        assert_eq!(s.npcs[i].stage, 1, "not without the keepsake");
        s.keepsake_taken = true;
        s.events.clear();
        talk_through(&mut s, i);
        assert_eq!(s.npcs[i].stage, 2);
    }

    #[test]
    fn wildlife_keeps_to_the_ground() {
        let mut s = sim_with(NpcKind::Keeper);
        let idle = Input { view: Vec2::new(0.0, -1.0), ..Input::default() };
        for _ in 0..1200 {
            s.step(&idle, 1.0 / 60.0);
        }
        let g = &s.dream.grid;
        for c in s.critters.iter().filter(|c| c.plane == 0 && !matches!(c.kind, crate::beings::CritterKind::Wisp | crate::beings::CritterKind::Flutter)) {
            let (x, z) = cell_of(c.pos.x, c.pos.z);
            assert!(g.floor(x, z), "{:?} wandered off the ground", c.kind);
        }
        assert!(s.critters.iter().any(|c| c.moving || c.pos != v3(Dream::center(c.home), 0.0)), "nothing moved");
    }
}

#[cfg(test)]
mod turn_tests {
    use super::*;
    use crate::turns::TurnKind;

    fn sim_for(t: Theme, seed: u64) -> Sim {
        let run = Run::new(1, true, 0, false, vec![]);
        let d = generate(t, 8, seed, false, false);
        let mut s = Sim::new(d, Mods::from_run(&run, &[]), 3, 1, true, 0);
        s.foes.clear();
        s.parked.clear();
        s
    }
    fn first_with(kind: TurnKind) -> Sim {
        for t in ALL_THEMES {
            for seed in 0..8 {
                let s = sim_for(t, seed);
                if s.turns.first().map_or(false, |x| x.kind == kind) && s.dream.pieces.len() >= 2 {
                    return s;
                }
            }
        }
        panic!("no {kind:?}");
    }
    fn take_piece(s: &mut Sim) {
        let i = s.pieces_taken.iter().position(|t| !*t).unwrap();
        s.p.pos = v3(Dream::center(s.dream.pieces[i]), 0.0);
        s.step(&Input::default(), 1.0 / 60.0);
    }

    #[test]
    fn the_first_piece_turns_the_dream() {
        let mut s = first_with(TurnKind::Hush);
        assert!(s.turn.is_none());
        take_piece(&mut s);
        s.step(&Input::default(), 1.0 / 60.0);
        assert!(s.turn_is(TurnKind::Hush));
        assert!(s.freeze > 5.0);
        // When it lets go, something comes hunting.
        for _ in 0..(12 * 60) {
            s.step(&Input::default(), 1.0 / 60.0);
        }
        assert!(s.turn.is_none());
        assert!(s.foes.len() + s.parked.len() >= 1);
    }

    #[test]
    fn the_runaway_stays_on_reachable_ground() {
        let mut s = first_with(TurnKind::Flight);
        take_piece(&mut s);
        s.step(&Input::default(), 1.0 / 60.0);
        assert!(s.turn_is(TurnKind::Flight));
        let reach = s.base_grid().dists(s.dream.start);
        let w = s.dream.grid.w;
        let mut fled = 0;
        for _ in 0..3 {
            let i = s.pieces_taken.iter().position(|t| !*t).unwrap();
            let before = s.dream.pieces[i];
            s.p.pos = v3(Dream::center(before), 0.0) + Vec3::new(3.0, 0.0, 0.0);
            s.step(&Input::default(), 1.0 / 60.0);
            let after = s.dream.pieces[i];
            if after != before {
                fled += 1;
                assert!(reach[after.1 * w + after.0] >= 0, "fled off the walkable ground");
            }
        }
        assert!(fled >= 2);
        assert_eq!(s.turn.as_ref().map_or(0, |t| t.hops), 0);
    }

    #[test]
    fn the_last_piece_is_the_shard_and_a_rift_opens_beside_you() {
        let mut s = (0..20).map(|k| sim_for(Theme::Garden, k)).find(|s| s.dream.pieces.len() >= 2).expect("a dream with pieces");
        s.turns.clear();
        let exits = s.dream.exits.len();
        while s.shard_sealed() {
            take_piece(&mut s);
        }
        assert!(s.shard_taken, "the pieces fuse into the shard");
        assert_eq!(s.dream.exits.len(), exits + 1);
        let r = s.rift.unwrap();
        assert_eq!(s.dream.exits[r].door, crate::route::Door::Rift);
        let d = (s.exit_pos(r) - s.p.pos).truncate_xz().length();
        assert!(d < 5.0 * CELL, "the rift is close: {d}");
    }

    #[test]
    fn new_abilities_find_the_way() {
        let mut s = (0..20).map(|k| sim_for(Theme::Garden, k)).find(|s| s.dream.hub.is_some()).expect("an open dream");
        s.turns.clear();
        s.mods.abilities[0] = Some(Ability::Skylook);
        s.mods.abilities[1] = Some(Ability::Homeward);
        s.use_ability(0);
        assert!(s.revealed && s.sky_t > 0.0);
        s.step(&Input::default(), 0.5);
        assert!(s.sky_rise() > 3.0);
        s.use_ability(1);
        let h = v3(Dream::center(s.dream.hub.unwrap()), 0.0);
        assert!((s.p.pos - h).truncate_xz().length() < 0.1);
        s.mods.abilities[0] = Some(Ability::Glide);
        s.p.cd = [0.0; SLOTS];
        s.use_ability(0);
        for _ in 0..30 {
            s.step(&Input::default(), 1.0 / 60.0);
        }
        assert!(s.p.vy >= -1.7, "glide holds the fall: {}", s.p.vy);
    }

    #[test]
    fn lingering_frays_the_dream() {
        let mut s = sim_for(Theme::Garden, 1);
        let sight = s.sight();
        s.t = s.par + 60.0;
        assert_eq!(s.fray(), 1.0);
        assert!(s.sight() < sight * 0.7);
    }

    #[test]
    fn reshuffle_hides_a_new_memory() {
        let mut s = first_with(TurnKind::Reshuffle);
        let n = s.dream.caches.len();
        take_piece(&mut s);
        s.step(&Input::default(), 1.0 / 60.0);
        assert_eq!(s.dream.caches.len(), n + 1);
        assert_eq!(s.caches_open.len(), n + 1);
        assert_eq!(s.dream.cache_plane.len(), n + 1);
    }
}

#[cfg(test)]
mod sweep_tests {
    use super::*;
    use crate::run::Run;

    /// A playability sweep: the bot plays every dream at a spread of depths,
    /// hopping planes now and then like a curious player. The dreamer must never
    /// stay inside a wall, never leave the numbers, and always have something
    /// to point the objective arrow at until the dream is done.
    #[test]
    fn every_dream_stays_playable_while_you_wander() {
        let mut trouble = vec![];
        for (n, t) in ALL_THEMES.iter().copied().enumerate() {
            for depth in [2u32, 7] {
                let seed = n as u64 * 13 + depth as u64;
                let mut r = Run::new(seed, true, 0, false, vec![]);
                r.depth = depth;
                let mut sim = Sim::new(generate(t, depth, seed, false, false), Mods::from_run(&r, &[]), 3, seed, true, depth / 5);
                let mut bot = crate::bot::Bot::new(true);
                let dt = 1.0 / 30.0;
                let mut inside = 0;
                let mut secs = 0.0;
                while !sim.reached && secs < 120.0 {
                    let mut inp = bot.act(&sim, dt);
                    // Shift sides every so often (the bot alone rarely does).
                    inp.shift |= (secs as i32) % 17 == 5 && (secs * 30.0) as i32 % 30 == 0;
                    sim.step(&inp, dt);
                    sim.take_events();
                    secs += dt;
                    let p = sim.p.pos;
                    if !(p.x.is_finite() && p.y.is_finite() && p.z.is_finite()) {
                        trouble.push(format!("{t:?} d{depth}: position broke at {secs:.1}s"));
                        break;
                    }
                    if sim.p.grounded && sim.solid_at(p.x, p.z, cell_of(p.x, p.z)) {
                        inside += 1;
                    } else {
                        inside = 0;
                    }
                    if inside > 15 {
                        trouble.push(format!("{t:?} d{depth} plane {}: stuck in a wall at {secs:.1}s", sim.plane));
                        break;
                    }
                    if !sim.shard_taken && sim.objective().is_none() {
                        trouble.push(format!("{t:?} d{depth}: nothing to point at before the shard"));
                        break;
                    }
                }
            }
        }
        assert!(trouble.is_empty(), "{}", trouble.join("\n"));
    }

    #[test]
    fn leaning_into_a_wall_links_you_far_away_but_not_in_a_nightmare() {
        let d = crate::dream::generate(crate::dream::Theme::Garden, 3, 41, false, false);
        let run = crate::run::Run::new(1, false, 0, false, vec![]);
        let mut s = Sim::new(d, Mods::from_run(&run, &[]), 3, 1, true, 0);
        let start = cell_of(s.p.pos.x, s.p.pos.z);
        for _ in 0..5 {
            s.link_step(true, 0.1);
        }
        s.link_step(false, 0.3);
        assert!(s.link_t < 0.3, "letting go drains the link");
        for _ in 0..13 {
            s.link_step(true, 0.1);
        }
        assert!(s.events.iter().any(|e| matches!(e, Ev::Linked)));
        let now = cell_of(s.p.pos.x, s.p.pos.z);
        assert!((now.0 - start.0).abs() + (now.1 - start.1).abs() >= 8, "linked far: {start:?} -> {now:?}");
        assert!(s.link_cd > 0.0 && !s.reached, "without the shard you stay in this dream");
        s.shard_taken = true;
        s.link_cd = 0.0;
        for _ in 0..13 {
            s.link_step(true, 0.1);
        }
        assert!(s.reached && s.reached_exit < s.dream.exits.len().max(1), "with the shard it takes you through a door you did not pick");

        let d = crate::dream::generate(crate::dream::Theme::Garden, 5, 41, false, true);
        let mut n = Sim::new(d, Mods::from_run(&run, &[]), 5, 1, true, 0);
        for _ in 0..20 {
            n.link_step(true, 0.1);
        }
        assert!(!n.events.iter().any(|e| matches!(e, Ev::Linked)), "nightmares never let go");
    }

    #[test]
    fn touching_the_note_reads_it_once_and_the_marker_leads_there() {
        let d = crate::dream::generate(crate::dream::Theme::Garden, 3, 41, false, false);
        let run = crate::run::Run::new(1, false, 0, false, vec![]);
        let mut s = Sim::new(d, Mods::from_run(&run, &[]), 3, 1, true, 0);
        assert!(s.story_target().is_none(), "no note until one is placed");
        s.place_note();
        let at = s.story_target().expect("a note is placed");
        assert!(s.note_at.is_some() && !s.note_taken);
        assert!((at - s.p.pos).truncate_xz().length() > 8.0, "not at the start");
        s.take_events();
        s.p.pos = at;
        s.step(&Input::default(), 0.05);
        let evs = s.take_events();
        assert_eq!(evs.iter().filter(|e| matches!(e, Ev::Note)).count(), 1);
        assert!(s.story_target().is_none(), "read: the marker moves on");
        s.step(&Input::default(), 0.05);
        assert!(!s.take_events().iter().any(|e| matches!(e, Ev::Note)));
    }

    #[test]
    fn calm_dreams_are_nearly_foe_free_and_the_rest_are_lighter() {
        use crate::dream::{generate, Theme, ALL_THEMES};
        let mut calm = 0;
        let mut calm_n = 0;
        for t in ALL_THEMES.iter().filter(|t| t.is_gentle()) {
            for seed in 0..3u64 {
                calm_n += 1;
                let d = generate(*t, 4, seed + 100, false, false);
                calm += d.spawns.len();
            }
        }
        assert!(calm as f32 / (calm_n as f32) < 0.8, "gentle dreams average {calm} foes over {calm_n}");
        for t in [Theme::CursedForest, Theme::NightmareFactory] {
            let d = generate(t, 8, 5, false, false);
            assert!(d.spawns.iter().filter(|s| s.plane == 0).count() <= 9, "{t:?}: {}", d.spawns.len());
            assert!(d.spawns.len() <= 14, "{t:?}: {}", d.spawns.len());
        }
    }
}

#[cfg(test)]
mod lucid_tests {
    use super::*;

    fn open_sim() -> Sim {
        let run = Run::new(1, true, 0, false, vec![]);
        let d = generate(Theme::Garden, 2, 3, false, false);
        let mut s = Sim::new(d, Mods::from_run(&run, &[]), 3, 1, true, 0);
        s.foes.clear();
        s.parked.clear();
        s.p.iframes = 0.0;
        s
    }

    #[test]
    fn a_hit_costs_one_nerve_unit_of_lucidity_and_the_last_one_wakes_you_once() {
        let mut s = open_sim();
        let unit = s.unit();
        s.p.lucid = crate::lucid::Lucid::new(1.0);
        s.p.iframes = 0.0;
        let before = s.p.lucid.v;
        s.damage(Vec3::new(50.0, 0.0, 50.0));
        assert!((before - s.p.lucid.v - unit).abs() < 1e-4);
        assert!(s.p.lucid.since_panic < 1.0, "being hit is a panic");
        s.take_events();
        for _ in 0..8 {
            s.p.iframes = 0.0;
            s.damage(Vec3::new(50.0, 0.0, 50.0));
        }
        let evs = s.take_events();
        assert!(s.p.lucid.is_zero());
        assert_eq!(evs.iter().filter(|e| matches!(e, Ev::Woke)).count(), 1, "wakes exactly once");
        assert!(s.woke);
    }

    #[test]
    fn the_dream_anchor_holds_you_once_before_you_wake() {
        let mut s = open_sim();
        s.mods.anchor = true;
        s.p.lucid = crate::lucid::Lucid::new(0.2);
        s.p.iframes = 0.0;
        s.p.lucid.panic(1.0);
        s.damage(Vec3::new(50.0, 0.0, 50.0));
        assert!(s.take_events().iter().any(|e| matches!(e, Ev::Saved)));
        assert!(!s.woke && s.p.lucid.v > 0.0);
        s.p.iframes = 0.0;
        s.p.lucid.v = 0.0;
        s.damage(Vec3::new(50.0, 0.0, 50.0));
        assert!(s.woke);
    }

    #[test]
    fn reading_a_note_and_finding_a_landmark_raise_lucidity() {
        let mut s = open_sim();
        s.place_note();
        let c = s.note_at.expect("a note");
        s.p.lucid = crate::lucid::Lucid::new(0.4);
        s.p.pos = v3(Dream::center(c), 0.0);
        s.step(&Input::default(), 0.05);
        assert!(s.take_events().iter().any(|e| matches!(e, Ev::Note)));
        assert!(s.p.lucid.v >= 0.69, "noticing a note lifts it: {}", s.p.lucid.v);
    }

    #[test]
    fn high_lucidity_lets_you_step_on_air_once_per_jump() {
        let mut s = open_sim();
        s.mods.extra_jumps = 0;
        s.p.lucid = crate::lucid::Lucid::new(0.95);
        let jump = Input { jump: true, ..Input::default() };
        s.step(&jump, 1.0 / 60.0);
        s.take_events();
        for _ in 0..10 {
            s.step(&Input::default(), 1.0 / 60.0);
        }
        assert!(!s.p.grounded);
        s.p.lucid.v = 0.95;
        s.step(&jump, 1.0 / 60.0);
        assert!(s.take_events().iter().any(|e| matches!(e, Ev::AirStep)), "a second jump in the air");
        s.p.lucid.v = 0.95;
        s.step(&Input::default(), 1.0 / 60.0);
        s.step(&jump, 1.0 / 60.0);
        assert!(!s.take_events().iter().any(|e| matches!(e, Ev::AirStep)), "only once until you land");
    }

    #[test]
    fn without_lucidity_there_is_no_air_to_step_on() {
        let mut s = open_sim();
        s.mods.extra_jumps = 0;
        s.p.lucid = crate::lucid::Lucid::new(0.5);
        let jump = Input { jump: true, ..Input::default() };
        s.step(&jump, 1.0 / 60.0);
        for _ in 0..10 {
            s.step(&Input::default(), 1.0 / 60.0);
        }
        s.p.lucid.v = 0.5;
        s.step(&jump, 1.0 / 60.0);
        assert!(!s.take_events().iter().any(|e| matches!(e, Ev::AirStep)));
    }

    #[test]
    fn standing_still_and_looking_at_your_hands_pays_in_lucidity() {
        let mut s = open_sim();
        s.p.lucid = crate::lucid::Lucid::new(0.5);
        let look = Input { hands: true, ..Input::default() };
        s.step(&look, 1.0 / 60.0);
        assert!(s.p.lucid.hands > 0.0);
        let mut done = false;
        for _ in 0..200 {
            s.step(&Input::default(), 1.0 / 60.0);
            done |= s.take_events().iter().any(|e| matches!(e, Ev::Hands));
        }
        assert!(done, "the gesture completes");
        assert!(s.p.lucid.v > 0.6);
        // Walking away from it does nothing.
        let mut w = open_sim();
        w.p.lucid = crate::lucid::Lucid::new(0.5);
        let walk = Input { mv: Vec2::new(0.0, 1.0), hands: true, ..Input::default() };
        w.step(&Input::default(), 1.0 / 60.0);
        w.step(&walk, 1.0 / 60.0);
        for _ in 0..200 {
            w.step(&Input { mv: Vec2::new(0.0, 1.0), ..Input::default() }, 1.0 / 60.0);
        }
        assert!(!w.take_events().iter().any(|e| matches!(e, Ev::Hands)));
    }

    #[test]
    fn nerve_units_convert_both_ways() {
        let mut s = open_sim();
        for n in 1..=s.mods.nerve_max {
            s.p.lucid = crate::lucid::Lucid::new(n as f32 / s.mods.nerve_max as f32);
            assert_eq!(s.nerve_units(), n);
        }
    }
}
