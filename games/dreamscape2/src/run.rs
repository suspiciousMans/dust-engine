//! The roguelike layer: abilities, upgrades, picks, combos, events,
//! ascension and the run itself. No GL, fully testable.

use crate::dream::{next_theme, Theme, Twist, ALL_TWISTS};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------- abilities

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
pub enum Ability {
    Dash,
    Blink,
    Stillness,
    Phase,
    ShardCall,
    Float,
    Flare,
    Ward,
    Leap,
    Decoy,
    Step,
    Tether,
    Hush,
    Gust,
    Anchor,
    Slam,
    Rewind,
    Veil,
    Bind,
    Pulse,
    Mirror,
    Quake,
    Surge,
    Haste,
    Echo,
    Recall,
    Swap,
    Mulligan,
    Wager,
    Overload,
    Glide,
    Grapple,
    Skylook,
    Dowse,
    Homeward,
}

/// Abilities for finding your way: offered early, so the first dreams go quicker.
pub const FINDERS: [Ability; 6] = [Ability::Dowse, Ability::Skylook, Ability::Pulse, Ability::ShardCall, Ability::Tether, Ability::Grapple];

pub const ALL_ABILITIES: [Ability; 35] = [
    Ability::Dash,
    Ability::Blink,
    Ability::Stillness,
    Ability::Phase,
    Ability::ShardCall,
    Ability::Float,
    Ability::Flare,
    Ability::Ward,
    Ability::Leap,
    Ability::Decoy,
    Ability::Step,
    Ability::Tether,
    Ability::Hush,
    Ability::Gust,
    Ability::Anchor,
    Ability::Slam,
    Ability::Rewind,
    Ability::Veil,
    Ability::Bind,
    Ability::Pulse,
    Ability::Mirror,
    Ability::Quake,
    Ability::Surge,
    Ability::Haste,
    Ability::Echo,
    Ability::Recall,
    Ability::Swap,
    Ability::Mulligan,
    Ability::Wager,
    Ability::Overload,
    Ability::Glide,
    Ability::Grapple,
    Ability::Skylook,
    Ability::Dowse,
    Ability::Homeward,
];

impl Ability {
    pub fn name(self) -> &'static str {
        match self {
            Ability::Dash => "DASH",
            Ability::Blink => "BLINK",
            Ability::Stillness => "STILLNESS",
            Ability::Phase => "PHASE",
            Ability::ShardCall => "SHARD CALL",
            Ability::Float => "FLOAT",
            Ability::Flare => "FLARE",
            Ability::Ward => "WARD",
            Ability::Leap => "LEAP",
            Ability::Decoy => "DECOY",
            Ability::Step => "STEP",
            Ability::Tether => "TETHER",
            Ability::Hush => "HUSH",
            Ability::Gust => "GUST",
            Ability::Anchor => "ANCHOR",
            Ability::Slam => "SLAM",
            Ability::Rewind => "REWIND",
            Ability::Veil => "VEIL",
            Ability::Bind => "BIND",
            Ability::Pulse => "PULSE",
            Ability::Mirror => "MIRROR",
            Ability::Quake => "QUAKE",
            Ability::Surge => "SURGE",
            Ability::Haste => "HASTE",
            Ability::Echo => "ECHO",
            Ability::Recall => "RECALL",
            Ability::Swap => "SWAP",
            Ability::Mulligan => "MULLIGAN",
            Ability::Wager => "WAGER",
            Ability::Overload => "OVERLOAD",
            Ability::Glide => "GLIDE",
            Ability::Grapple => "GRAPPLE",
            Ability::Skylook => "SKYLOOK",
            Ability::Dowse => "DOWSE",
            Ability::Homeward => "HOMEWARD",
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Ability::Dash => "A burst of speed nothing can touch.",
            Ability::Blink => "Step a cell and a half forward, if there is floor.",
            Ability::Stillness => "Every foe freezes for a moment.",
            Ability::Phase => "For a few seconds, foes pass straight through you.",
            Ability::ShardCall => "The shard drifts toward you.",
            Ability::Float => "Gravity drops to a third. Jump again, and again.",
            Ability::Flare => "The dark pulls back: sight doubled.",
            Ability::Ward => "The next blow breaks the ward instead of you.",
            Ability::Leap => "A great hop, high over anything.",
            Ability::Decoy => "Hunters lose your trail for a few seconds.",
            Ability::Step => "One cell forward, over a gap if need be.",
            Ability::Tether => "The shard is hauled in from afar.",
            Ability::Hush => "Every foe slows to half speed.",
            Ability::Gust => "A small hand shoves nearby foes away.",
            Ability::Anchor => "Mark this spot. You wake up here after a fall.",
            Ability::Slam => "Land hard: nearby foes are struck and stunned.",
            Ability::Rewind => "It is a few seconds ago again.",
            Ability::Veil => "Sentries and stalkers lose you for a while.",
            Ability::Bind => "Everything near you stops for a breath.",
            Ability::Pulse => "You hear where the shard is.",
            Ability::Mirror => "Your reflection takes two blows.",
            Ability::Quake => "The floor shudders: every foe staggers.",
            Ability::Surge => "A longer, faster dash.",
            Ability::Haste => "You run half again as fast.",
            Ability::Echo => "Your next strike lands twice.",
            Ability::Recall => "What sank comes drifting back: your head clears.",
            Ability::Swap => "Trade places with the nearest foe.",
            Ability::Mulligan => "The pattern deals itself again.",
            Ability::Wager => "Even odds: mend yourself, or shake.",
            Ability::Overload => "Every ability is ready again, and you are quick.",
            Ability::Glide => "Fall slowly and run fast through the air for a while.",
            Ability::Grapple => "Pull yourself to the far end of what you look at, over gaps.",
            Ability::Skylook => "Rise high above the dream and see all of it on the map.",
            Ability::Dowse => "Pieces, caches and doors shine through every wall.",
            Ability::Homeward => "Back to the beacon (or where you began) in a blink.",
        }
    }
    pub fn cooldown(self) -> f32 {
        match self {
            Ability::Dash => 6.0,
            Ability::Blink => 7.0,
            Ability::Stillness => 16.0,
            Ability::Phase => 14.0,
            Ability::ShardCall => 18.0,
            Ability::Float => 12.0,
            Ability::Flare => 14.0,
            Ability::Ward => 20.0,
            Ability::Leap => 8.0,
            Ability::Decoy => 15.0,
            Ability::Step => 5.0,
            Ability::Tether => 16.0,
            Ability::Hush => 15.0,
            Ability::Gust => 9.0,
            Ability::Anchor => 12.0,
            Ability::Slam => 12.0,
            Ability::Rewind => 16.0,
            Ability::Veil => 15.0,
            Ability::Bind => 14.0,
            Ability::Pulse => 10.0,
            Ability::Mirror => 20.0,
            Ability::Quake => 18.0,
            Ability::Surge => 9.0,
            Ability::Haste => 14.0,
            Ability::Echo => 8.0,
            Ability::Recall => 24.0,
            Ability::Swap => 10.0,
            Ability::Mulligan => 10.0,
            Ability::Wager => 14.0,
            Ability::Overload => 30.0,
            Ability::Glide => 12.0,
            Ability::Grapple => 7.0,
            Ability::Skylook => 22.0,
            Ability::Dowse => 16.0,
            Ability::Homeward => 30.0,
        }
    }
}

// ---------------------------------------------------------------- upgrades

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
pub enum Boon {
    SwiftFeet,
    Spring,
    WideEyes,
    HeavyAir,
    ShardSense,
    DreamAnchor,
    DustHoarder,
    LuckyMemory,
    SecondHeartbeat,
    DoubleJump,
    Quicken,
    SharpEdge,
    LongReach,
    LucidHeart,
    WideChoice,
}

pub const COMMON_BOONS: [Boon; 10] = [
    Boon::SwiftFeet,
    Boon::Spring,
    Boon::WideEyes,
    Boon::HeavyAir,
    Boon::ShardSense,
    Boon::DustHoarder,
    Boon::LuckyMemory,
    Boon::SharpEdge,
    Boon::LongReach,
    Boon::Quicken,
];
pub const RARE_BOONS: [Boon; 3] = [Boon::DreamAnchor, Boon::SecondHeartbeat, Boon::DoubleJump];
pub const MYTHIC_BOONS: [Boon; 2] = [Boon::LucidHeart, Boon::WideChoice];

impl Boon {
    pub fn name(self) -> &'static str {
        match self {
            Boon::SwiftFeet => "SWIFT FEET",
            Boon::Spring => "SPRING",
            Boon::WideEyes => "WIDE EYES",
            Boon::HeavyAir => "HEAVY AIR",
            Boon::ShardSense => "SHARD SENSE",
            Boon::DreamAnchor => "DREAM ANCHOR",
            Boon::DustHoarder => "DUST HOARDER",
            Boon::LuckyMemory => "LUCKY MEMORY",
            Boon::SecondHeartbeat => "SECOND HEARTBEAT",
            Boon::DoubleJump => "DOUBLE JUMP",
            Boon::Quicken => "QUICKEN",
            Boon::SharpEdge => "SHARP EDGE",
            Boon::LongReach => "LONG REACH",
            Boon::LucidHeart => "LUCID HEART",
            Boon::WideChoice => "WIDE CHOICE",
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Boon::SwiftFeet => "Run 10% faster.",
            Boon::Spring => "Jump 12% higher.",
            Boon::WideEyes => "See 25% farther into the dark.",
            Boon::HeavyAir => "Every foe moves 8% slower.",
            Boon::ShardSense => "The shard shows through walls from farther away.",
            Boon::DreamAnchor => "Once per dream, when lucidity runs out you stay, barely.",
            Boon::DustHoarder => "+15% dust when you wake.",
            Boon::LuckyMemory => "Remembered dreams become better cards.",
            Boon::SecondHeartbeat => "A steadier mind: every blow shakes you less.",
            Boon::DoubleJump => "One extra jump in mid-air.",
            Boon::Quicken => "Abilities recharge 15% faster.",
            Boon::SharpEdge => "Strikes bite deeper into a reeling foe.",
            Boon::LongReach => "A longer strike.",
            Boon::LucidHeart => "A shard, banked right now.",
            Boon::WideChoice => "One more card at every pick.",
        }
    }
    pub fn rarity(self) -> Rarity {
        if MYTHIC_BOONS.contains(&self) {
            Rarity::Mythic
        } else if RARE_BOONS.contains(&self) {
            Rarity::Rare
        } else {
            Rarity::Common
        }
    }
    /// Stackable boons can be taken again.
    pub fn stacks(self) -> bool {
        !matches!(self, Boon::DoubleJump | Boon::WideChoice | Boon::DreamAnchor | Boon::LuckyMemory)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
pub enum Bane {
    Louder,
    Dim,
    Heavy,
    Thin,
    Brittle,
}

impl Bane {
    pub fn name(self) -> &'static str {
        match self {
            Bane::Louder => "LOUDER FOES",
            Bane::Dim => "DIMMER DREAMS",
            Bane::Heavy => "HEAVY LEGS",
            Bane::Thin => "THIN DUST",
            Bane::Brittle => "BRITTLE NERVE",
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Bane::Louder => "Foes are 15% faster.",
            Bane::Dim => "Sight shrinks by 20%.",
            Bane::Heavy => "Run 10% slower.",
            Bane::Thin => "-25% dust.",
            Bane::Brittle => "A shakier mind: every blow shakes you more.",
        }
    }
}
const BANES: [Bane; 5] = [Bane::Louder, Bane::Dim, Bane::Heavy, Bane::Thin, Bane::Brittle];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
pub enum Rarity {
    Common,
    Rare,
    Mythic,
}

impl Rarity {
    pub fn name(self) -> &'static str {
        match self {
            Rarity::Common => "COMMON",
            Rarity::Rare => "RARE",
            Rarity::Mythic => "MYTHIC",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Pick {
    Boon(Boon),
    Ability(Ability),
    /// Strong, with a price.
    Cursed(Boon, Bane),
    /// A run-long rule that pays dust at wake.
    Pact(crate::pacts::Pact),
}

impl Pick {
    pub fn name(&self) -> String {
        match self {
            Pick::Boon(b) => b.name().to_string(),
            Pick::Ability(a) => a.name().to_string(),
            Pick::Cursed(b, _) => format!("{} (CURSED)", b.name()),
            Pick::Pact(p) => format!("PACT: {}", p.name().to_uppercase()),
        }
    }
    pub fn text(&self) -> String {
        match self {
            Pick::Boon(b) => b.text().to_string(),
            Pick::Ability(a) => a.text().to_string(),
            Pick::Cursed(b, c) => format!("{} But: {}", b.text(), c.text()),
            Pick::Pact(p) => format!("{} Pays +{}% dust at wake.", p.desc(), (p.bonus() * 100.0).round() as i32),
        }
    }
    pub fn rarity(&self) -> Rarity {
        match self {
            Pick::Boon(b) => b.rarity(),
            Pick::Ability(_) => Rarity::Rare,
            Pick::Cursed(b, _) => b.rarity().max_rare(),
            Pick::Pact(_) => Rarity::Rare,
        }
    }
}

impl Rarity {
    fn max_rare(self) -> Rarity {
        if self == Rarity::Common {
            Rarity::Rare
        } else {
            self
        }
    }
}

// ---------------------------------------------------------------- combos

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Combo {
    GhostStep,
    Skyhop,
    Lull,
    Dowsing,
    Springheel,
    Glaive,
}

impl Combo {
    pub fn name(self) -> &'static str {
        match self {
            Combo::GhostStep => "GHOST STEP",
            Combo::Skyhop => "SKYHOP",
            Combo::Lull => "LULL",
            Combo::Dowsing => "DOWSING",
            Combo::Springheel => "SPRINGHEEL",
            Combo::Glaive => "GLAIVE",
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Combo::GhostStep => "DASH + PHASE: dashing phases through everything.",
            Combo::Skyhop => "BLINK + FLOAT: blink recharges 35% faster.",
            Combo::Lull => "STILLNESS + FLARE: stillness lasts half again as long.",
            Combo::Dowsing => "SHARD CALL + WIDE EYES: the shard is always on your map.",
            Combo::Springheel => "SWIFT FEET + SPRING: faster and higher still.",
            Combo::Glaive => "SHARP EDGE + LONG REACH: strikes cut two deep.",
        }
    }
}

// ---------------------------------------------------------------- ascension

#[derive(Clone, Copy, Debug)]
pub struct Asc {
    pub foe_speed: f32,
    pub dust_mul: f32,
    pub no_reroll: bool,
    pub caught_costs_shard: bool,
    pub curse_odds: f32,
    pub fewer_picks: bool,
    pub boss_hp: i32,
    pub nerve_cap: i32,
    pub twists_early: bool,
}

pub const ASCENSION_NAMES: [&str; 11] = [
    "CALM SLEEP",
    "RESTLESS FOES",
    "THE PRICE OF BEING CAUGHT",
    "NO SECOND CHANCES",
    "EARLY TWISTS",
    "SLIM PICKINGS",
    "SOUR LUCK",
    "HARD SLEEPER",
    "THIN DUST",
    "NIGHT TERRORS",
    "INSOMNIA",
];

pub fn ascension(level: u8) -> Asc {
    let l = level;
    Asc {
        foe_speed: 1.0 + if l >= 1 { 0.10 } else { 0.0 } + if l >= 7 { 0.10 } else { 0.0 },
        dust_mul: if l >= 8 { 0.8 } else { 1.0 },
        no_reroll: l >= 3,
        caught_costs_shard: l >= 2,
        curse_odds: if l >= 6 { 0.33 } else { 0.2 },
        fewer_picks: l >= 5,
        boss_hp: if l >= 9 { 2 } else { 0 },
        nerve_cap: if l >= 10 { 4 } else { 5 },
        twists_early: l >= 4,
    }
}

// ---------------------------------------------------------------- events

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Outcome {
    Dust(i32),
    Nerve(i32),
    Shard,
    RandomBoon,
    Curse(i32),
    Nothing,
}

pub struct Event {
    pub title: &'static str,
    pub text: &'static str,
    pub a: (&'static str, Outcome),
    pub b: (&'static str, Outcome),
}

pub const EVENTS: [Event; 8] = [
    Event { title: "A MOTH ON THE LAMP", text: "A very large, very sleepy moth watches you. It seems to be waiting for you to do something kind.",
        a: ("OFFER IT 20 DUST", Outcome::Nerve(1)), b: ("LEAVE IT BE", Outcome::Nothing) },
    Event { title: "THE DOOR THAT ISN'T", text: "A door stands in an open field. It is warm to the touch, and it hums when you lean on it.",
        a: ("OPEN IT", Outcome::RandomBoon), b: ("WALK AROUND IT", Outcome::Dust(10)) },
    Event { title: "A JAR OF DUST", text: "Someone left a jar of dream dust on the ground, and a note: 'borrow'.",
        a: ("TAKE IT ALL", Outcome::Curse(30)), b: ("TAKE A PINCH", Outcome::Dust(12)) },
    Event { title: "THE LUCID POOL", text: "A still pool shows a clearer version of the dream. It isn't looking at you, but it knows.",
        a: ("DRINK", Outcome::Shard), b: ("WASH YOUR HANDS", Outcome::Nerve(1)) },
    Event { title: "A STRANGER'S COAT", text: "A coat hangs in mid-air with its pockets full. It does not seem to mind.",
        a: ("TRY IT ON", Outcome::RandomBoon), b: ("CHECK THE POCKETS", Outcome::Dust(18)) },
    Event { title: "THE QUIET ROOM", text: "Nothing happens in this room, loudly.",
        a: ("SIT FOR A WHILE", Outcome::Nerve(1)), b: ("KEEP MOVING", Outcome::Dust(8)) },
    Event { title: "A SHARD IN THE WALL", text: "You can see a shard embedded in the wall. Pulling it free would hurt.",
        a: ("PULL IT OUT", Outcome::Curse(0)), b: ("LEAVE IT", Outcome::Nothing) },
    Event { title: "THE LONG HALL", text: "It goes on and on. Every door is labelled with your name, in a different handwriting.",
        a: ("OPEN THE NEAREST", Outcome::Dust(15)), b: ("OPEN THE FARTHEST", Outcome::RandomBoon) },
];

// ---------------------------------------------------------------- the run

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DreamRecord {
    pub theme: Option<Theme>,
    pub name: String,
    pub depth: u32,
    pub twists: Vec<Twist>,
    pub shard: bool,
    pub nightmare: bool,
    /// What the hand was worth, in hundredths, when this dream was finished (0 = not set).
    #[serde(default)]
    pub pct: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RunStats {
    #[serde(default)]
    pub tickets: u32,
    pub caught: u32,
    pub hits: u32,
    pub falls: u32,
    pub kills: u32,
    pub nightmares: u32,
    pub abilities_used: u32,
    pub twists_survived: u32,
    pub picks_taken: u32,
    pub deeper: u32,
    pub seconds: f32,
    pub shards_total: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Run {
    pub seed: u64,
    pub long: bool,
    pub ascension: u8,
    pub daily: bool,
    /// 1-based depth of the dream being played.
    pub depth: u32,
    pub shards: u32,
    pub need: u32,
    pub boons: Vec<Boon>,
    pub banes: Vec<Bane>,
    pub abilities: [Option<Ability>; 2],
    pub rerolls: u32,
    pub nerve_bonus: i32,
    pub nerve: i32,
    pub theme: Theme,
    pub history: Vec<DreamRecord>,
    pub stats: RunStats,
    pub dust_bonus: i32,
    pub salt: u64,
    /// Perk effects chosen in the Lucid Store for this run.
    pub perks: Vec<String>,
    pub dream_no_pick: u32,
    /// The relic carried this run: its numbers, reach multiplier and strike bonus.
    #[serde(default)]
    pub relic_fx: crate::relics::RelicEffect,
    #[serde(default)]
    pub relic_reach: f32,
    #[serde(default)]
    pub relic_dmg: i32,
    /// Pacts taken this run, and who the dreamer is.
    #[serde(default)]
    pub pacts: Vec<crate::pacts::Pact>,
    #[serde(default)]
    pub form: crate::forms::Form,
    /// A collected dreamer's weight, carried this run.
    #[serde(default)]
    pub burden: Option<crate::lore::Weight>,
    /// What happened this night, for the morning journal.
    #[serde(default)]
    pub log: crate::journal::NightLog,
    /// Sealed packets picked up in this night's dreams, by the theme they were found in.
    #[serde(default)]
    pub packets: Vec<Theme>,
    /// Lifetime shards when the run began (the ladder's gifts).
    #[serde(default)]
    pub ladder: u32,
    /// What kind of dream this one is (the door you came through).
    #[serde(default)]
    pub door: crate::route::Door,
    /// The shard's pick was already taken in this dream.
    #[serde(default)]
    pub picked_here: bool,
}

impl Run {
    pub fn new(seed: u64, long: bool, asc_level: u8, daily: bool, perks: Vec<String>) -> Self {
        let mut r = Run {
            seed, long, ascension: asc_level, daily, depth: 1, shards: 0, need: if long { 6 } else { 3 },
            boons: vec![], banes: vec![], abilities: [None, None], rerolls: 1, nerve_bonus: 0, nerve: 3,
            theme: Theme::Lobby, history: vec![], stats: RunStats::default(), dust_bonus: 0, salt: 0,
            perks, dream_no_pick: 0, relic_fx: Default::default(), relic_reach: 1.0, relic_dmg: 0, pacts: vec![], form: Default::default(), burden: None, log: Default::default(), packets: vec![], ladder: 0, door: Default::default(), picked_here: false,
        };
        if ascension(ascension_clamp(r.ascension)).no_reroll {
            r.rerolls = 0;
        }
        if r.perks.iter().any(|p| p == "second_wind") {
            r.nerve_bonus += 1;
        }
        r.nerve = r.nerve_max();
        r
    }

    pub fn asc(&self) -> Asc {
        ascension(ascension_clamp(self.ascension))
    }
    pub fn has(&self, b: Boon) -> bool {
        self.boons.contains(&b)
    }
    pub fn count(&self, b: Boon) -> i32 {
        self.boons.iter().filter(|x| **x == b).count() as i32
    }
    pub fn nerve_max(&self) -> i32 {
        let brittle = self.banes.iter().filter(|b| **b == Bane::Brittle).count() as i32;
        (3 + self.nerve_bonus + self.count(Boon::SecondHeartbeat) + self.relic_fx.max_nerve as i32 - brittle).clamp(2, self.asc().nerve_cap)
    }
    pub fn combos(&self) -> Vec<Combo> {
        let a = |x: Ability| self.abilities.contains(&Some(x));
        let mut v = vec![];
        if a(Ability::Dash) && a(Ability::Phase) {
            v.push(Combo::GhostStep);
        }
        if a(Ability::Blink) && a(Ability::Float) {
            v.push(Combo::Skyhop);
        }
        if a(Ability::Stillness) && a(Ability::Flare) {
            v.push(Combo::Lull);
        }
        if a(Ability::ShardCall) && self.has(Boon::WideEyes) {
            v.push(Combo::Dowsing);
        }
        if self.has(Boon::SwiftFeet) && self.has(Boon::Spring) {
            v.push(Combo::Springheel);
        }
        if self.has(Boon::SharpEdge) && self.has(Boon::LongReach) {
            v.push(Combo::Glaive);
        }
        v
    }
    pub fn pact_fx(&self) -> crate::pacts::Effects {
        crate::pacts::effects(&self.pacts)
    }
    pub fn dust_mul(&self) -> f32 {
        let mut m = 1.0 + 0.15 * self.count(Boon::DustHoarder) as f32;
        m *= 0.75f32.powi(self.banes.iter().filter(|b| **b == Bane::Thin).count() as i32);
        if self.perks.iter().any(|p| p == "dust_magnet") {
            m *= 1.2;
        }
        m *= crate::route::ladder_dust(self.ladder);
        m * self.asc().dust_mul * (1.0 + 0.35 * self.stats.deeper as f32) * (1.0 + self.relic_fx.dust_bonus_pct as f32 / 100.0) * (1.0 + crate::pacts::dust_bonus(&self.pacts)) * if self.burden == Some(crate::lore::Weight::Pressure) { 0.92 } else { 1.0 }
    }
    /// How hard foes press at this depth.
    pub fn difficulty(&self) -> f32 {
        let d = (self.depth.max(1) - 1) as f32;
        let base = if self.long { 1.07f32.powf(d).min(2.6) } else { 1.0 + 0.04 * d };
        let mut f = base * self.asc().foe_speed;
        f *= 1.0 + 0.15 * self.banes.iter().filter(|b| **b == Bane::Louder).count() as f32;
        f *= 0.92f32.powi(self.count(Boon::HeavyAir));
        f *= self.form.difficulty_mult() * self.pact_fx().enemy_speed_mult;
        if self.burden == Some(crate::lore::Weight::Insomnia) {
            f *= 1.12;
        }
        if self.perks.iter().any(|p| p == "heavy_eyelids") && self.depth <= 3 {
            f *= 0.85;
        }
        f.clamp(0.5, 3.2)
    }
    pub fn is_nightmare_depth(depth: u32) -> bool {
        depth >= 5 && depth % 5 == 0
    }
    /// Twists for the dream at `depth`.
    pub fn roll_twists(&self, rng: &mut Rng, depth: u32) -> Vec<Twist> {
        let start = if self.asc().twists_early { 1 } else { 3 };
        if depth < start || Run::is_nightmare_depth(depth) {
            return vec![];
        }
        // REM makes the dream stranger: twists come likelier.
        let odds = (0.25 + 0.03 * depth as f32 + crate::sleep::strange_bonus(depth)).min(0.8);
        if !rng.chance(odds) {
            return vec![];
        }
        let mut pool = ALL_TWISTS.to_vec();
        rng.shuffle(&mut pool);
        let n = if self.long && depth >= 8 && rng.chance(0.4) { 2 } else { 1 };
        pool.truncate(n);
        pool
    }
    pub fn dream_seed(&self) -> u64 {
        self.seed.wrapping_mul(0x9E37_79B9).wrapping_add(self.depth as u64 * 1_000_003).wrapping_add(self.salt)
    }
    pub fn next_theme(&self, rng: &mut Rng) -> Theme {
        next_theme(self.theme, rng)
    }

    /// Roll the cards offered after a dream.
    pub fn roll_picks(&self, rng: &mut Rng, nightmare_reward: bool) -> Vec<Pick> {
        let mut n = 3 + self.count(Boon::WideChoice) as usize;
        if self.asc().fewer_picks {
            n = n.saturating_sub(1).max(2);
        }
        n = n.saturating_sub(self.form.fewer_choices() + self.pact_fx().fewer_cards + usize::from(self.burden == Some(crate::lore::Weight::Loneliness))).max(2);
        let mut out: Vec<Pick> = vec![];
        let deep = (self.depth as f32 / 20.0).min(0.25);
        let luck = if self.has(Boon::LuckyMemory) { 0.06 } else { 0.0 };
        let mut guard = 0;
        while out.len() < n && guard < 200 {
            guard += 1;
            let mythic = 0.04 + deep * 0.4 + luck + if nightmare_reward { 0.25 } else { 0.0 };
            let rare = 0.22 + deep + luck + if nightmare_reward { 0.5 } else { 0.0 };
            let roll = rng.f();
            let p = if roll < mythic {
                Pick::Boon(*rng.pick(&MYTHIC_BOONS))
            } else if roll < mythic + rare {
                if rng.chance(0.55) {
                    Pick::Ability(*rng.pick(&ALL_ABILITIES))
                } else {
                    Pick::Boon(*rng.pick(&RARE_BOONS))
                }
            } else {
                Pick::Boon(*rng.pick(&COMMON_BOONS))
            };
            let p = match p {
                Pick::Boon(b) if rng.chance(self.asc().curse_odds) && !nightmare_reward && b.rarity() != Rarity::Mythic => Pick::Cursed(b, *rng.pick(&BANES)),
                x => x,
            };
            let allowed = match p {
                Pick::Boon(b) | Pick::Cursed(b, _) => b.stacks() || !self.has(b),
                Pick::Ability(a) => !self.abilities.contains(&Some(a)),
                Pick::Pact(_) => false,
            };
            if allowed && !out.contains(&p) && !out.iter().any(|o| same_card(o, &p)) {
                out.push(p);
            }
        }
        // Early on, if you have nothing to find your way with, one card always is.
        let finds = self.abilities.iter().flatten().any(|a| FINDERS.contains(a)) || self.has(Boon::ShardSense);
        if self.depth <= 2 && !finds && !nightmare_reward {
            let f = if rng.chance(0.5) { Pick::Ability(Ability::Dowse) } else { Pick::Ability(*rng.pick(&FINDERS)) };
            if !out.contains(&f) {
                if let Some(first) = out.first_mut() {
                    *first = f;
                }
            }
        }
        // From depth 3 a pact may replace the last card.
        if let Some(pact) = crate::pacts::roll_pact(self.dream_seed() ^ 0x9AC7, self.depth, &self.pacts) {
            if !nightmare_reward {
                if let Some(last) = out.last_mut() {
                    *last = Pick::Pact(pact);
                }
            }
        }
        out
    }

    /// Apply a pick; returns a banked shard if the pick gave one.
    pub fn take(&mut self, p: Pick) -> bool {
        self.stats.picks_taken += 1;
        match p {
            Pick::Boon(b) => self.take_boon(b),
            Pick::Cursed(b, bane) => {
                self.banes.push(bane);
                self.take_boon(b)
            }
            Pick::Pact(p) => {
                self.pacts.push(p);
                self.need += p.effects().extra_shards;
                false
            }
            Pick::Ability(a) => {
                if self.abilities[0].is_none() {
                    self.abilities[0] = Some(a);
                } else if self.abilities[1].is_none() {
                    self.abilities[1] = Some(a);
                } else {
                    self.abilities[0] = self.abilities[1];
                    self.abilities[1] = Some(a);
                }
                false
            }
        }
    }
    fn take_boon(&mut self, b: Boon) -> bool {
        match b {
            Boon::LucidHeart => {
                self.shards += 1;
                self.stats.shards_total += 1;
                true
            }
            Boon::SecondHeartbeat => {
                self.boons.push(b);
                self.nerve = (self.nerve + 1).min(self.nerve_max());
                false
            }
            _ => {
                self.boons.push(b);
                false
            }
        }
    }
    /// Enough shards to wake. A long night also has to get through the act's nightmare first.
    pub fn can_wake(&self) -> bool {
        self.shards >= self.need && (!self.long || self.stats.nightmares >= 1)
    }
    /// Dust paid for waking now.
    pub fn payout(&self) -> i32 {
        let base = self.depth as f32 * 8.0 + self.stats.shards_total as f32 * 5.0 + self.stats.nightmares as f32 * 20.0 + self.dust_bonus as f32;
        let long = if self.long { 1.5 } else { 1.0 };
        // The hand's rank multiplies what you earn: the mean over the dreams you finished.
        let pcts: Vec<u32> = self.history.iter().filter(|h| h.pct > 0).map(|h| h.pct).collect();
        let hand = if pcts.is_empty() { 1.0 } else { pcts.iter().sum::<u32>() as f32 / pcts.len() as f32 / 100.0 };
        (base * long * self.dust_mul() * hand).round().max(1.0) as i32
    }
    /// Refuse to wake: three more shards and a steeper climb.
    pub fn go_deeper(&mut self) {
        self.need += 3;
        self.stats.deeper += 1;
        self.long = true;
    }
}

fn same_card(a: &Pick, b: &Pick) -> bool {
    let key = |p: &Pick| match p {
        Pick::Boon(b) | Pick::Cursed(b, _) => format!("b{:?}", b),
        Pick::Ability(a) => format!("a{:?}", a),
        Pick::Pact(p) => format!("p{:?}", p),
    };
    key(a) == key(b)
}

pub fn ascension_clamp(l: u8) -> u8 {
    l.min(10)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run() -> Run {
        Run::new(1, false, 0, false, vec![])
    }

    #[test]
    fn picks_are_unique_and_sized() {
        let mut r = run();
        let mut rng = Rng::new(5);
        for _ in 0..200 {
            let p = r.roll_picks(&mut rng, false);
            assert_eq!(p.len(), 3);
            for i in 0..p.len() {
                for j in i + 1..p.len() {
                    assert!(!same_card(&p[i], &p[j]));
                }
            }
        }
        r.boons.push(Boon::WideChoice);
        assert_eq!(r.roll_picks(&mut rng, false).len(), 4);
    }

    #[test]
    fn nightmare_rewards_are_never_common_only() {
        let r = run();
        let mut rng = Rng::new(9);
        let mut rare = 0;
        for _ in 0..100 {
            for p in r.roll_picks(&mut rng, true) {
                if p.rarity() != Rarity::Common {
                    rare += 1;
                }
            }
        }
        assert!(rare > 150, "{rare}");
    }

    #[test]
    fn combos_form() {
        let mut r = run();
        r.take(Pick::Ability(Ability::Dash));
        r.take(Pick::Ability(Ability::Phase));
        assert_eq!(r.combos(), vec![Combo::GhostStep]);
        r.take(Pick::Ability(Ability::Blink));
        assert_eq!(r.abilities, [Some(Ability::Phase), Some(Ability::Blink)]);
        assert!(r.combos().is_empty());
    }

    #[test]
    fn a_way_finder_is_offered_early() {
        let r = run();
        let mut rng = Rng::new(3);
        for _ in 0..50 {
            let p = r.roll_picks(&mut rng, false);
            assert!(p.iter().any(|x| matches!(x, Pick::Ability(a) if FINDERS.contains(a))), "{p:?}");
        }
    }

    #[test]
    fn lucid_heart_banks_a_shard() {
        let mut r = run();
        assert!(r.take(Pick::Boon(Boon::LucidHeart)));
        assert_eq!(r.shards, 1);
    }

    #[test]
    fn nerve_bounds() {
        let mut r = run();
        assert_eq!(r.nerve_max(), 3);
        for _ in 0..9 {
            r.take(Pick::Boon(Boon::SecondHeartbeat));
        }
        assert_eq!(r.nerve_max(), 5);
        for _ in 0..20 {
            r.banes.push(Bane::Brittle);
        }
        assert_eq!(r.nerve_max(), 2);
    }

    #[test]
    fn go_deeper_raises_the_bar_and_the_payout() {
        let mut r = run();
        r.depth = 5;
        r.stats.shards_total = 3;
        let before = r.payout();
        r.go_deeper();
        assert_eq!(r.need, 6);
        assert!(r.payout() > before);
    }

    #[test]
    fn difficulty_grows_and_ascension_adds_rules() {
        let mut r = Run::new(1, true, 0, false, vec![]);
        let d1 = r.difficulty();
        r.depth = 12;
        assert!(r.difficulty() > d1);
        assert!(ascension(10).no_reroll && !ascension(0).no_reroll);
        assert_eq!(Run::new(1, false, 3, false, vec![]).rerolls, 0);
    }

    #[test]
    fn twists_wait_until_depth_three() {
        let r = run();
        let mut rng = Rng::new(2);
        for _ in 0..50 {
            assert!(r.roll_twists(&mut rng, 1).is_empty());
            assert!(r.roll_twists(&mut rng, 5).is_empty(), "nightmares have no twists");
        }
    }

    #[test]
    fn rem_dreams_roll_more_twists() {
        let r = run();
        let mut rng = Rng::new(9);
        let count = |d: u32, rng: &mut Rng| (0..600).filter(|_| !r.roll_twists(rng, d).is_empty()).count();
        let deep = count(2, &mut rng);
        let rem = count(4, &mut rng);
        assert!(rem > deep + 80, "deep {deep} rem {rem}");
    }
}
