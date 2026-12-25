//! Relics: strange held things pulled with dust. The pull engine is pure and
//! deterministic: every result is a function of `(RelicState, seed, featured)`.
//! Soft pity ramps Mythic odds from pull 14, hard pity guarantees one at 24.
//! One relic is carried per run; it nudges the run's numbers and your strike.

use crate::dream::{Theme, ALL_THEMES};
use serde::{Deserialize, Serialize};

pub const BASE_ODDS: [f32; 4] = [0.50, 0.30, 0.17, 0.03];
pub const FOIL_DENOM: u64 = 36;
pub const SOFT_PITY_START: u32 = 14;
pub const SOFT_PITY_STEP: f32 = 0.05;
pub const HARD_PITY: u32 = 24;
pub const FEATURED_WEIGHT: u32 = 2;
pub const COST: [i32; 4] = [40, 60, 80, 120];
pub const SHAPES: usize = 11;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, PartialOrd, Ord)]
pub enum RelicRarity {
    Cracked,
    Worn,
    Pristine,
    Mythic,
}
const RARITIES: [RelicRarity; 4] = [RelicRarity::Cracked, RelicRarity::Worn, RelicRarity::Pristine, RelicRarity::Mythic];
const MYTHIC: usize = 3;

impl RelicRarity {
    pub fn name(self) -> &'static str {
        match self {
            RelicRarity::Cracked => "CRACKED",
            RelicRarity::Worn => "WORN",
            RelicRarity::Pristine => "PRISTINE",
            RelicRarity::Mythic => "MYTHIC",
        }
    }
    pub fn cost(self) -> i32 {
        COST[self as usize]
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RelicState {
    pub total_pulls: u32,
    pub since_mythic: u32,
    pub since_pristine: u32,
    pub dust_spent: u32,
}

/// The numbers a relic adds to a run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RelicEffect {
    pub dust_bonus_pct: u32,
    pub memory_bonus: f32,
    pub speed_pct: u32,
    pub grace_bonus: u32,
    pub calm_pct: u32,
    pub free_rerolls: u32,
    pub start_shards: u32,
    pub max_nerve: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Relic {
    pub id: u32,
    pub theme: Theme,
    pub seed: u64,
    pub rarity: RelicRarity,
    pub foil: bool,
    pub name: String,
    pub flavour: String,
    pub effect: RelicEffect,
    pub shape: u8,
    pub scale_pct: u8,
}

impl Relic {
    /// Capped strike numbers: (reach multiplier, extra damage).
    pub fn strike_mods(&self) -> (f32, i32) {
        let r = self.rarity as u32 as f32;
        let size = (self.scale_pct.clamp(15, 35) - 15) as f32 / 20.0;
        ((1.0 + 0.05 * r + 0.10 * size).min(1.25), (self.rarity == RelicRarity::Mythic) as i32)
    }
    /// One line saying what it does.
    pub fn summary(&self) -> String {
        let e = &self.effect;
        let mut v = vec![];
        if e.dust_bonus_pct > 0 {
            v.push(format!("+{}% dust", e.dust_bonus_pct));
        }
        if e.speed_pct > 0 {
            v.push(format!("+{}% speed", e.speed_pct));
        }
        if e.calm_pct > 0 {
            v.push(format!("foes {}% slower", e.calm_pct));
        }
        if e.memory_bonus > 0.0 {
            v.push(format!("+{:.0}% card chance", e.memory_bonus * 100.0));
        }
        if e.free_rerolls > 0 {
            v.push(format!("+{} reroll", e.free_rerolls));
        }
        if e.grace_bonus > 0 {
            v.push(format!("+{} grace", e.grace_bonus));
        }
        if e.max_nerve > 0 {
            v.push(format!("+{} steadiness", e.max_nerve));
        }
        if e.start_shards > 0 {
            v.push(format!("start with {} shard", e.start_shards));
        }
        let (reach, dmg) = self.strike_mods();
        if reach > 1.0 {
            v.push(format!("reach x{reach:.2}"));
        }
        if dmg > 0 {
            v.push(format!("+{dmg} strike"));
        }
        v.join(", ")
    }
}

// ---------------------------------------------------------------- hashing

pub fn mix(a: u64, b: u64) -> u64 {
    let mut x = a ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^ (x >> 33)
}
fn unit(h: u64) -> f32 {
    (h >> 40) as f32 / (1u64 << 24) as f32
}

// ---------------------------------------------------------------- pulling

/// Themes a relic can come from (the Awakening is nobody's).
pub fn pullable_themes() -> Vec<Theme> {
    ALL_THEMES.iter().copied().filter(|&t| t != Theme::Awakening).collect()
}

pub fn featured_theme(day: u64) -> Theme {
    let pool = pullable_themes();
    pool[(day % pool.len() as u64) as usize]
}

/// `(natural, final)` rarity odds for the next pull. Both sum to 1.
pub fn rarity_tables(state: &RelicState) -> ([f32; 4], [f32; 4]) {
    let pull_no = state.since_mythic.saturating_add(1);
    let ramp = if pull_no >= SOFT_PITY_START { (pull_no - SOFT_PITY_START + 1) as f32 * SOFT_PITY_STEP } else { 0.0 };
    let mythic = (BASE_ODDS[MYTHIC] + ramp).min(1.0);
    let rest: f32 = BASE_ODDS[..MYTHIC].iter().sum();
    let scale = (1.0 - mythic) / rest;
    let mut natural = [0.0; 4];
    for i in 0..MYTHIC {
        natural[i] = BASE_ODDS[i] * scale;
    }
    natural[MYTHIC] = mythic;
    let sum: f32 = natural.iter().sum();
    natural.iter_mut().for_each(|v| *v /= sum);
    let fin = if pull_no >= HARD_PITY { [0.0, 0.0, 0.0, 1.0] } else { natural };
    (natural, fin)
}

fn pick_index(table: &[f32; 4], u: f32) -> usize {
    let mut acc = 0.0;
    for (i, p) in table.iter().enumerate() {
        acc += p;
        if u < acc && *p > 0.0 {
            return i;
        }
    }
    table.iter().rposition(|&p| p > 0.0).unwrap_or(0)
}

fn roll_theme(rng: u64, featured: Option<Theme>) -> Theme {
    let w: Vec<(Theme, u32)> = pullable_themes().into_iter().map(|t| (t, if Some(t) == featured { FEATURED_WEIGHT } else { 1 })).collect();
    let total: u64 = w.iter().map(|&(_, n)| n as u64).sum();
    let mut r = rng % total;
    for (t, n) in &w {
        if r < *n as u64 {
            return *t;
        }
        r -= *n as u64;
    }
    w[0].0
}

#[derive(Clone, Debug, PartialEq)]
pub struct RelicPull {
    pub rarity: RelicRarity,
    pub theme: Theme,
    pub foil: bool,
    pub pity: bool,
    pub cost: i32,
}

/// One pull. Advances the counters.
pub fn pull(state: &mut RelicState, seed: u64, featured: Option<Theme>) -> RelicPull {
    let (natural, fin) = rarity_tables(state);
    let u = unit(mix(seed, 0x5E11_0001));
    let idx = pick_index(&fin, u);
    let pity = idx != pick_index(&natural, u);
    let rarity = RARITIES[idx];
    let theme = roll_theme(mix(seed, 0x5E11_0002), featured);
    let foil = mix(seed, 0x5E11_0003) % FOIL_DENOM == 0;
    state.total_pulls += 1;
    state.dust_spent += rarity.cost() as u32;
    state.since_mythic = if rarity == RelicRarity::Mythic { 0 } else { state.since_mythic + 1 };
    state.since_pristine = if rarity >= RelicRarity::Pristine { 0 } else { state.since_pristine + 1 };
    RelicPull { rarity, theme, foil, pity, cost: rarity.cost() }
}

// ---------------------------------------------------------------- effects

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lever {
    Dust,
    Speed,
    Calm,
    Memory,
    Rerolls,
    Grace,
}
const LEVERS: [Lever; 6] = [Lever::Dust, Lever::Speed, Lever::Calm, Lever::Memory, Lever::Rerolls, Lever::Grace];

fn favoured(t: Theme) -> [Lever; 2] {
    use Theme::*;
    match t {
        Garden | MyceliumGrove | Elfworks => [Lever::Memory, Lever::Calm],
        MeltingClockworks | SkyStairs => [Lever::Speed, Lever::Grace],
        DrownedLibrary | MirrorHall | SynesthesiaHall => [Lever::Memory, Lever::Rerolls],
        NightmareFactory | CursedForest => [Lever::Dust, Lever::Grace],
        VoidPlatforms | TheTunnel | JellyfishSky => [Lever::Speed, Lever::Calm],
        _ => [Lever::Dust, Lever::Rerolls],
    }
}

fn scaled(cap: u32, pct: u32) -> u32 {
    ((cap * pct + 50) / 100).clamp(1, cap)
}

pub fn effect_for(rarity: RelicRarity, theme: Theme, seed: u64) -> RelicEffect {
    let (pct, n) = match rarity {
        RelicRarity::Cracked => (40, 1),
        RelicRarity::Worn => (70, 1),
        RelicRarity::Pristine => (85, 2),
        RelicRarity::Mythic => (100, 3),
    };
    let fav = favoured(theme);
    let mut pool = LEVERS.to_vec();
    let mut e = RelicEffect::default();
    for i in 0..n {
        let w = |l: &Lever| if fav.contains(l) { 3u64 } else { 1 };
        let total: u64 = pool.iter().map(w).sum();
        let mut roll = mix(seed, 0x4E11_0000 + i as u64) % total;
        let mut at = 0;
        for (j, l) in pool.iter().enumerate() {
            if roll < w(l) {
                at = j;
                break;
            }
            roll -= w(l);
        }
        match pool.remove(at) {
            Lever::Dust => e.dust_bonus_pct = scaled(15, pct),
            Lever::Speed => e.speed_pct = scaled(8, pct),
            Lever::Calm => e.calm_pct = scaled(10, pct),
            Lever::Memory => e.memory_bonus = scaled(60, pct) as f32 / 1000.0,
            Lever::Rerolls => e.free_rerolls = scaled(2, pct),
            Lever::Grace => e.grace_bonus = scaled(2, pct),
        }
    }
    if rarity == RelicRarity::Mythic {
        if mix(seed, 0x4E11_FFFF) % 2 == 0 {
            e.max_nerve = 1;
        } else {
            e.start_shards = scaled(2, pct);
        }
    }
    e
}

// ---------------------------------------------------------------- names

const NOUNS: [&[&str]; SHAPES] = [
    &["DIE", "RELIQUARY", "BRICK", "SUGAR LUMP", "CRATE", "MUSIC BOX", "KEYSTONE", "TILE"],
    &["DIAMOND", "LOZENGE", "PRISM", "CRYSTAL", "JEWEL", "SPINDLE", "KITE"],
    &["PEARL", "MARBLE", "EYE", "BAUBLE", "SNOW GLOBE", "SEED", "YOLK", "MOON"],
    &["PILLAR", "SCROLL", "CANDLE", "BATTERY", "TORCH", "ROLLING PIN", "FLASK", "SPOOL"],
    &["SPIRE", "FUNNEL", "PARTY HAT", "THORN", "FANG", "NEEDLE", "TUSK", "SNOW CONE"],
    &["HOOP", "HALO", "RING", "NOOSE", "WREATH", "LIFEBUOY", "DOUGHNUT", "COLLAR"],
    &["DOORWAY", "ARCHWAY", "TRELLIS", "STAPLE", "RAINBOW", "LINTEL", "WICKET"],
    &["PUFF", "SIGH", "FLEECE", "FOG", "WOOL", "BREATH", "SMUDGE", "STEAM"],
    &["CRESCENT", "SICKLE", "SMILE", "RIND", "FINGERNAIL", "SLIVER", "HORN"],
    &["ISLET", "PEBBLE", "CRAG", "ANCHOR", "BOULDER", "KEEL", "HILLOCK"],
    &["STAIRCASE", "LADDER", "STEPS", "RISER", "FLIGHT", "STOOP", "ESCALATOR"],
];
const ADJS: [&str; 16] = ["LOST", "SLEEPING", "BORROWED", "HUSHED", "FORGOTTEN", "GLASS", "PALE", "WEEPING", "SECOND", "WARM", "BITTEN", "HOLLOW", "TENDER", "LATE", "SPARE", "MURMURING"];
const MID: [&str; 6] = ["OF", "FOR", "FROM", "BENEATH", "AFTER", "BEFORE"];

pub fn make_name(shape: u8, theme: Theme, seed: u64, taken: &[String]) -> String {
    let nouns = NOUNS[shape as usize % SHAPES];
    let spec = theme.spec();
    for attempt in 0..24u64 {
        let h = mix(seed, 0x4A_0000 + attempt);
        let noun = nouns[(h % nouns.len() as u64) as usize];
        let n = if h >> 8 & 1 == 0 {
            format!("{} {}", ADJS[(h >> 16) as usize % ADJS.len()], noun)
        } else {
            format!("{} {} {}", noun, MID[(h >> 20) as usize % MID.len()], spec.nouns[(h >> 24) as usize % spec.nouns.len()])
        };
        if n.len() <= 28 && !taken.contains(&n) {
            return n;
        }
    }
    let mut i = 2;
    loop {
        let n = format!("{} {}", nouns[0], i);
        if !taken.contains(&n) {
            return n;
        }
        i += 1;
    }
}

const SHAPE_LINES: [&[&str]; SHAPES] = [
    &["it is heavier than it looks", "something rattles inside", "it always lands the same way up"],
    &["it splits the light into two", "it points both ways at once", "it is cold on one side only"],
    &["it rolls back to your hand", "it is watching a little", "you can see a room inside"],
    &["it rolls toward the door", "it is hollow, and not empty", "it ticks when nobody speaks"],
    &["it points at whatever you fear", "it leans toward the nearest exit", "the tip is never where you left it"],
    &["the hole is deeper than the ring", "it spins if you stop looking", "something is missing from the middle"],
    &["it frames whatever stands behind it", "it opens inward, sometimes", "walk through, if you must"],
    &["it weighs nothing and drags", "it follows a step behind", "it smells like rain that hasn't come"],
    &["it smiles when it cuts", "it keeps the shape of a moon", "it is thinner every night"],
    &["it floats a thumb above the table", "it remembers being a mountain", "it drifts when you sleep"],
    &["it climbs toward nothing", "every step is the first step", "it goes up when you look down"],
];

pub fn make_flavour(shape: u8, seed: u64) -> String {
    let lines = SHAPE_LINES[shape as usize % SHAPES];
    lines[(mix(seed, 0xF1A) % lines.len() as u64) as usize].to_string()
}

/// Turn a pull into the relic you hold.
pub fn make_relic(id: u32, p: &RelicPull, seed: u64, taken: &[String]) -> Relic {
    let shape = (mix(seed, 0x5EA9_0001) % SHAPES as u64) as u8;
    let size = 15 + 3 * p.rarity as u32 + (mix(seed, 0x5EA9_0002) % 12) as u32;
    Relic {
        id,
        theme: p.theme,
        seed,
        rarity: p.rarity,
        foil: p.foil,
        name: make_name(shape, p.theme, seed, taken),
        flavour: make_flavour(shape, seed),
        effect: effect_for(p.rarity, p.theme, seed),
        shape,
        scale_pct: size.clamp(15, 35) as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(m: u32) -> RelicState {
        RelicState { since_mythic: m, ..Default::default() }
    }

    #[test]
    fn hard_pity_gives_a_mythic_at_exactly_24() {
        for base in 0..100u64 {
            let mut st = RelicState::default();
            let mut since = 0;
            for i in 0..100u64 {
                let p = pull(&mut st, mix(base, i), None);
                since += 1;
                if p.rarity == RelicRarity::Mythic {
                    assert!(since <= HARD_PITY);
                    since = 0;
                } else {
                    assert!(since < HARD_PITY);
                }
            }
        }
        for seed in 0..300u64 {
            let mut st = s(HARD_PITY - 1);
            assert_eq!(pull(&mut st, seed, None).rarity, RelicRarity::Mythic);
        }
    }

    #[test]
    fn soft_pity_ramps_and_odds_sum_to_one() {
        assert_eq!(rarity_tables(&s(12)).1[MYTHIC], BASE_ODDS[MYTHIC]);
        assert!((rarity_tables(&s(13)).1[MYTHIC] - 0.08).abs() < 1e-5);
        for n in 0..40 {
            let (a, b) = rarity_tables(&s(n));
            assert!((a.iter().sum::<f32>() - 1.0).abs() < 1e-5);
            assert!((b.iter().sum::<f32>() - 1.0).abs() < 1e-5);
        }
    }

    #[test]
    fn foil_is_one_in_36_and_independent() {
        let n = 30000u64;
        let (mut foil, mut mythic, mut both) = (0u32, 0u32, 0u32);
        for i in 0..n {
            let p = pull(&mut RelicState::default(), mix(1, i), None);
            foil += p.foil as u32;
            mythic += (p.rarity == RelicRarity::Mythic) as u32;
            both += (p.foil && p.rarity == RelicRarity::Mythic) as u32;
        }
        let (pf, pm) = (foil as f32 / n as f32, mythic as f32 / n as f32);
        assert!((pf - 1.0 / 36.0).abs() < 0.006, "{pf}");
        assert!((both as f32 / n as f32 - pf * pm).abs() < 0.0015);
    }

    #[test]
    fn the_featured_dream_comes_up_twice_as_often_and_the_awakening_never() {
        let f = Theme::Garden;
        let n = 30000u64;
        let hits = (0..n).filter(|&i| roll_theme(mix(7, i), Some(f)) == f).count() as f32 / n as f32;
        let expect = 2.0 / (pullable_themes().len() as f32 + 1.0);
        assert!((hits - expect).abs() < 0.015, "{hits} vs {expect}");
        assert!((0..n).all(|i| roll_theme(mix(9, i), None) != Theme::Awakening));
    }

    #[test]
    fn pulls_and_effects_are_deterministic_and_capped() {
        for seed in 0..200u64 {
            let (mut a, mut b) = (s(seed as u32 % 25), s(seed as u32 % 25));
            assert_eq!(pull(&mut a, seed, None), pull(&mut b, seed, None));
            for r in RARITIES {
                for t in ALL_THEMES {
                    let e = effect_for(r, t, seed);
                    assert!(e.dust_bonus_pct <= 15 && e.speed_pct <= 8 && e.calm_pct <= 10 && e.free_rerolls <= 2 && e.grace_bonus <= 2 && e.memory_bonus <= 0.061 && e.max_nerve <= 1 && e.start_shards <= 2);
                    let n = [e.dust_bonus_pct > 0, e.speed_pct > 0, e.calm_pct > 0, e.memory_bonus > 0.0, e.free_rerolls > 0, e.grace_bonus > 0].iter().filter(|x| **x).count();
                    assert_eq!(n, match r { RelicRarity::Cracked | RelicRarity::Worn => 1, RelicRarity::Pristine => 2, RelicRarity::Mythic => 3 });
                }
            }
        }
    }

    #[test]
    fn names_are_unique_and_short() {
        let mut taken: Vec<String> = vec![];
        for i in 0..300u64 {
            let n = make_name((i % SHAPES as u64) as u8, Theme::Garden, mix(3, i), &taken);
            assert!(n.len() <= 40);
            assert!(!taken.contains(&n));
            taken.push(n);
        }
    }

    #[test]
    fn old_state_loads_from_empty_ron() {
        let st: RelicState = ron::from_str("()").unwrap();
        assert_eq!(st, RelicState::default());
    }
}
