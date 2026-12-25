//! What a dream card *is*: its attribute, the ability it teaches, the pair
//! that resonates with it, and how a hand of five scores like poker.
//! Pure: no clock, no GL.

use crate::dream::Theme;
use crate::meta::CardRarity;
use crate::run::{Ability, Boon};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Attribute {
    Velvet,
    Static,
    Void,
    Bloom,
    Rust,
    Dawn,
    Hex,
    Tide,
    Aether,
    Glass,
    Spore,
    Abyss,
    Halo,
    Jest,
    Trace,
    Chord,
    Hour,
    Lumen,
    Gaze,
    Blank,
    Coil,
    Swell,
    Gale,
    Hinge,
    Root,
}

impl Attribute {
    pub fn of(t: Theme) -> Attribute {
        use Attribute::*;
        match t {
            Theme::Lobby => Velvet,
            Theme::LiminalOffice => Static,
            Theme::VoidPlatforms => Void,
            Theme::Garden => Bloom,
            Theme::NightmareFactory => Rust,
            Theme::Awakening => Dawn,
            Theme::CursedForest => Hex,
            Theme::DrownedLibrary => Tide,
            Theme::SkyStairs => Aether,
            Theme::MirrorHall => Glass,
            Theme::MyceliumGrove => Spore,
            Theme::TheTunnel => Abyss,
            Theme::FractalCathedral => Halo,
            Theme::Elfworks => Jest,
            Theme::AfterimageFields => Trace,
            Theme::SynesthesiaHall => Chord,
            Theme::MeltingClockworks => Hour,
            Theme::JellyfishSky => Lumen,
            Theme::WatchingWallpaper => Gaze,
            Theme::WhiteDissolve => Blank,
            Theme::TheLongDescent => Coil,
            Theme::TidalAtrium => Swell,
            Theme::GaleTerraces => Gale,
            Theme::HallOfDoors => Hinge,
            Theme::InverseGarden => Root,
            Theme::EndlessMall | Theme::ClosedThemePark => Static,
            Theme::GrandmothersHouse | Theme::Dollhouse => Velvet,
            Theme::SchoolAtNight | Theme::ExamHall => Hour,
            Theme::FrozenLake | Theme::SnowGlobe => Glass,
            Theme::BouncyCastle | Theme::CarnivalAfterHours | Theme::GiantsBedroom => Jest,
            Theme::MeteorDesert | Theme::VolcanoHeart => Rust,
            Theme::AmberMuseum | Theme::Clocktower => Hour,
            Theme::SunkenCity | Theme::GlowingReef | Theme::LighthouseCoast => Tide,
            Theme::EndlessTrain => Coil,
            Theme::CandyWorks | Theme::WeddingCake => Bloom,
            Theme::CloudKingdom | Theme::RainyRooftops => Aether,
            Theme::HospitalOfEchoes => Trace,
            Theme::Observatory | Theme::DriftingStation => Lumen,
            Theme::HauntedBallroom => Chord,
            Theme::PaperTown => Blank,
            Theme::ImpossibleStairs => Halo,
            Theme::DesertOfDoors => Hinge,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Attribute::Velvet => "VELVET",
            Attribute::Static => "STATIC",
            Attribute::Void => "VOID",
            Attribute::Bloom => "BLOOM",
            Attribute::Rust => "RUST",
            Attribute::Dawn => "DAWN",
            Attribute::Hex => "HEX",
            Attribute::Tide => "TIDE",
            Attribute::Aether => "AETHER",
            Attribute::Glass => "GLASS",
            Attribute::Spore => "SPORE",
            Attribute::Abyss => "ABYSS",
            Attribute::Halo => "HALO",
            Attribute::Jest => "JEST",
            Attribute::Trace => "TRACE",
            Attribute::Chord => "CHORD",
            Attribute::Hour => "HOUR",
            Attribute::Lumen => "LUMEN",
            Attribute::Gaze => "GAZE",
            Attribute::Blank => "BLANK",
            Attribute::Coil => "COIL",
            Attribute::Swell => "SWELL",
            Attribute::Gale => "GALE",
            Attribute::Hinge => "HINGE",
            Attribute::Root => "ROOT",
        }
    }
}

/// What a card does: its dream's attribute teaches one active ability and
/// one passive boon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Power {
    pub active: Ability,
    pub passive: Boon,
    pub flavour: &'static str,
}

pub fn power(theme: Theme) -> Power {
    use Ability::*;
    use Boon::*;
    let (active, passive, flavour) = match Attribute::of(theme) {
        Attribute::Velvet => (Stillness, SecondHeartbeat, "the carpet hushes everything"),
        Attribute::Static => (Phase, LongReach, "you're between channels"),
        Attribute::Void => (Blink, Spring, "the gap is shorter than it looks"),
        Attribute::Bloom => (ShardCall, LuckyMemory, "things grow toward you"),
        Attribute::Rust => (Flare, HeavyAir, "sparks off the old machines"),
        Attribute::Dawn => (Leap, WideEyes, "the light lifts you early"),
        Attribute::Hex => (Decoy, DreamAnchor, "the trees argue about which one is you"),
        Attribute::Tide => (Float, LongReach, "hold your breath and drift"),
        Attribute::Aether => (Step, DoubleJump, "one more step than there should be"),
        Attribute::Glass => (Ward, WideEyes, "your reflection takes the hit"),
        Attribute::Spore => (Tether, ShardSense, "the roots haul it up to you"),
        Attribute::Abyss => (Dash, SwiftFeet, "the far end pulls you in"),
        Attribute::Halo => (Hush, Quicken, "every room waits for the next"),
        Attribute::Jest => (Gust, DustHoarder, "a small hand shoves them back"),
        Attribute::Trace => (Anchor, SwiftFeet, "you left a copy back there"),
        Attribute::Chord => (Slam, Quicken, "land on the beat"),
        Attribute::Hour => (Rewind, DreamAnchor, "it's still a few seconds ago"),
        Attribute::Lumen => (Veil, Spring, "soft light, and nobody sees you in it"),
        Attribute::Gaze => (Bind, ShardSense, "they stop when you look"),
        Attribute::Blank => (Pulse, DustHoarder, "you hear where the walls are not"),
        Attribute::Coil => (Surge, SwiftFeet, "the stair keeps you moving"),
        Attribute::Swell => (Gust, HeavyAir, "the tide takes the weight"),
        Attribute::Gale => (Leap, DoubleJump, "lean in and let it lift"),
        Attribute::Hinge => (Step, ShardSense, "every door is a second chance"),
        Attribute::Root => (Anchor, LuckyMemory, "up is a matter of opinion"),
    };
    Power { active, passive, flavour }
}

/// A resonant pair carries a way of moving neither dream teaches alone.
pub const PAIRS: [(Theme, Theme, Ability, &str); 10] = [
    (Theme::MirrorHall, Theme::WatchingWallpaper, Ability::Mirror, "the glass and the eyes agree: not you"),
    (Theme::NightmareFactory, Theme::LiminalOffice, Ability::Quake, "the whole floor remembers being a machine"),
    (Theme::TheTunnel, Theme::Awakening, Ability::Surge, "the far end and the morning pull together"),
    (Theme::MeltingClockworks, Theme::AfterimageFields, Ability::Haste, "every hour leaves a faster copy behind"),
    (Theme::SynesthesiaHall, Theme::Lobby, Ability::Echo, "the hall says it again, softer"),
    (Theme::DrownedLibrary, Theme::JellyfishSky, Ability::Recall, "what sank comes drifting back up"),
    (Theme::SkyStairs, Theme::VoidPlatforms, Ability::Swap, "up and down trade places"),
    (Theme::FractalCathedral, Theme::Elfworks, Ability::Mulligan, "the pattern deals itself again"),
    (Theme::CursedForest, Theme::WhiteDissolve, Ability::Wager, "the forest keeps no promises"),
    (Theme::Garden, Theme::MyceliumGrove, Ability::Overload, "the roots gather, then let go"),
];

pub fn pair_ability(a: Theme, b: Theme) -> Option<Ability> {
    PAIRS.iter().find(|(x, y, _, _)| (*x, *y) == (a, b) || (*y, *x) == (a, b)).map(|p| p.2)
}

pub fn is_resonant(a: Theme, b: Theme) -> bool {
    pair_ability(a, b).is_some()
}

// ------------------------------------------------------------ hand scoring

/// A full hand; smaller decks score on what exists.
pub const FULL_HAND: usize = 5;
pub const SCORE_MAX_PCT: u32 = 180;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum HandRank {
    #[default]
    None,
    Pair,
    TwoPair,
    Trio,
    FullHouse,
    Quad,
    FiveOfAKind,
    Flush,
    Rainbow,
    ResonantPair,
}

impl HandRank {
    pub fn name(self) -> &'static str {
        match self {
            HandRank::None => "NONE",
            HandRank::Pair => "PAIR",
            HandRank::TwoPair => "TWO PAIR",
            HandRank::Trio => "TRIO",
            HandRank::FullHouse => "FULL HOUSE",
            HandRank::Quad => "QUAD",
            HandRank::FiveOfAKind => "FIVE OF A KIND",
            HandRank::Flush => "FLUSH",
            HandRank::Rainbow => "RAINBOW",
            HandRank::ResonantPair => "RESONANT PAIR",
        }
    }
    pub fn pct(self) -> u32 {
        let p = match self {
            HandRank::None => 100,
            HandRank::Pair => 110,
            HandRank::TwoPair => 120,
            HandRank::Trio => 130,
            HandRank::FullHouse => 145,
            HandRank::Quad => 160,
            HandRank::FiveOfAKind => 180,
            HandRank::Flush => 150,
            HandRank::Rainbow => 135,
            HandRank::ResonantPair => 140,
        };
        p.clamp(100, SCORE_MAX_PCT)
    }
    pub fn mult_label(self) -> String {
        format!("x{}.{:02}", self.pct() / 100, self.pct() % 100)
    }
    pub fn best(self, other: HandRank) -> HandRank {
        if other.pct() > self.pct() {
            other
        } else {
            self
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandFace {
    pub theme: Theme,
    pub attribute: Attribute,
    pub rarity: CardRarity,
    pub ability: Ability,
    pub wild: bool,
}

impl HandFace {
    pub fn of(theme: Theme, rarity: CardRarity, fused: Option<Theme>) -> HandFace {
        let ability = fused.and_then(|f| pair_ability(theme, f)).unwrap_or(power(theme).active);
        HandFace { theme, attribute: Attribute::of(theme), rarity, ability, wild: false }
    }
    /// A tool card is wild: it counts as whatever attribute helps, once per hand.
    pub fn wild(ability: Ability) -> HandFace {
        HandFace { theme: Theme::Lobby, attribute: Attribute::Velvet, rarity: CardRarity::Faint, ability, wild: true }
    }
}

fn groups(faces: &[HandFace]) -> Vec<usize> {
    let mut seen: Vec<(Attribute, usize)> = Vec::new();
    for f in faces.iter().filter(|f| !f.wild) {
        match seen.iter_mut().find(|(a, _)| *a == f.attribute) {
            Some(e) => e.1 += 1,
            None => seen.push((f.attribute, 1)),
        }
    }
    let mut counts: Vec<usize> = seen.into_iter().map(|e| e.1).collect();
    counts.sort_unstable_by(|a, b| b.cmp(a));
    if faces.iter().any(|f| f.wild) {
        match counts.first_mut() {
            Some(c) => *c += 1,
            None => counts.push(1),
        }
    }
    counts
}

/// The single best rank of what is in the hand (ranks never stack).
pub fn classify(hand: &[HandFace]) -> HandRank {
    let hand = &hand[..hand.len().min(FULL_HAND)];
    let g = groups(hand);
    let full = hand.len() == FULL_HAND;
    let real: Vec<&HandFace> = hand.iter().filter(|f| !f.wild).collect();
    let mut best = match (g.first().copied().unwrap_or(0), g.get(1).copied().unwrap_or(0)) {
        (n, _) if n >= 5 && full => HandRank::FiveOfAKind,
        (4, _) => HandRank::Quad,
        (3, 2) => HandRank::FullHouse,
        (3, _) => HandRank::Trio,
        (2, 2) => HandRank::TwoPair,
        (2, _) => HandRank::Pair,
        _ => HandRank::None,
    };
    if full && real.len() == FULL_HAND {
        if real.iter().all(|f| f.rarity == real[0].rarity) {
            best = best.best(HandRank::Flush);
        }
        let distinct = real.iter().enumerate().all(|(i, f)| real[..i].iter().all(|g| g.ability != f.ability));
        if distinct {
            best = best.best(HandRank::Rainbow);
        }
    }
    let resonant = real.iter().enumerate().any(|(i, a)| real[i + 1..].iter().any(|b| is_resonant(a.theme, b.theme)));
    if resonant {
        best = best.best(HandRank::ResonantPair);
    }
    best
}

/// The best rank any hand drawn from `deck` could reach.
pub fn best_in_deck(deck: &[HandFace]) -> HandRank {
    let deck: Vec<HandFace> = deck.iter().copied().filter(|f| !f.wild).collect();
    let k = deck.len().min(FULL_HAND);
    let mut best = HandRank::None;
    if k == 0 {
        return best;
    }
    let mut idx: Vec<usize> = (0..k).collect();
    loop {
        let hand: Vec<HandFace> = idx.iter().map(|&i| deck[i]).collect();
        best = best.best(classify(&hand));
        let Some(i) = (0..k).rev().find(|&i| idx[i] != i + deck.len() - k) else {
            return best;
        };
        idx[i] += 1;
        for j in i + 1..k {
            idx[j] = idx[j - 1] + 1;
        }
    }
}

/// Scales dust earned by a rank. Round half up; a rank above NONE always
/// adds at least +1 when the base is 1 or more. Never below `base`.
pub fn scale_dust(base: u32, rank: HandRank) -> u32 {
    let scaled = ((base as u64 * rank.pct() as u64 + 50) / 100) as u32;
    if rank != HandRank::None && base >= 1 {
        scaled.max(base + 1)
    } else {
        scaled.max(base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Attribute as A;

    fn f(a: A, r: CardRarity, ab: Ability) -> HandFace {
        HandFace { theme: Theme::Lobby, attribute: a, rarity: r, ability: ab, wild: false }
    }
    const RAR: [CardRarity; 4] = [CardRarity::Faint, CardRarity::Vivid, CardRarity::Prophetic, CardRarity::Lucid];
    fn hand(attrs: &[A]) -> Vec<HandFace> {
        attrs.iter().enumerate().map(|(i, &a)| f(a, RAR[i % 4], Ability::Dash)).collect()
    }

    #[test]
    fn every_shape_ranks() {
        assert_eq!(classify(&hand(&[A::Velvet, A::Static, A::Void, A::Bloom, A::Rust])), HandRank::None);
        assert_eq!(classify(&hand(&[A::Velvet, A::Velvet, A::Void, A::Bloom, A::Rust])), HandRank::Pair);
        assert_eq!(classify(&hand(&[A::Velvet, A::Velvet, A::Void, A::Void, A::Rust])), HandRank::TwoPair);
        assert_eq!(classify(&hand(&[A::Velvet, A::Velvet, A::Velvet, A::Void, A::Rust])), HandRank::Trio);
        assert_eq!(classify(&hand(&[A::Velvet, A::Velvet, A::Velvet, A::Void, A::Void])), HandRank::FullHouse);
        assert_eq!(classify(&hand(&[A::Velvet, A::Velvet, A::Velvet, A::Velvet, A::Rust])), HandRank::Quad);
        assert_eq!(classify(&hand(&[A::Velvet; 5])), HandRank::FiveOfAKind);
    }

    #[test]
    fn flush_rainbow_resonant_and_the_cap() {
        let atts = [A::Velvet, A::Static, A::Void, A::Bloom, A::Rust];
        let flush: Vec<_> = atts.iter().map(|&a| f(a, CardRarity::Vivid, Ability::Dash)).collect();
        assert_eq!(classify(&flush), HandRank::Flush);
        let abs = [Ability::Dash, Ability::Blink, Ability::Stillness, Ability::Phase, Ability::Float];
        let rainbow: Vec<_> = atts.iter().enumerate().map(|(i, &a)| f(a, RAR[i % 4], abs[i])).collect();
        assert_eq!(classify(&rainbow), HandRank::Rainbow);
        let mut res = hand(&[A::Velvet, A::Static, A::Void]);
        res[0].theme = Theme::Garden;
        res[1].theme = Theme::MyceliumGrove;
        assert_eq!(classify(&res), HandRank::ResonantPair);
        let five: Vec<_> = (0..5).map(|_| f(A::Velvet, CardRarity::Vivid, Ability::Dash)).collect();
        assert_eq!(classify(&five).pct(), SCORE_MAX_PCT);
    }

    #[test]
    fn a_wild_joins_the_biggest_group_once() {
        let mut h = hand(&[A::Velvet, A::Velvet, A::Velvet, A::Void]);
        h.push(HandFace::wild(Ability::Dash));
        assert_eq!(classify(&h), HandRank::Quad);
    }

    #[test]
    fn dust_scaling_never_loses_and_always_adds_one() {
        assert_eq!(scale_dust(10, HandRank::None), 10);
        assert_eq!(scale_dust(1, HandRank::Pair), 2);
        assert_eq!(scale_dust(100, HandRank::FiveOfAKind), 180);
    }

    #[test]
    fn every_theme_has_a_power_and_a_distinct_attribute() {
        // The first twenty-five dreams each have their own attribute; the newer ones share theirs.
        let mut seen = vec![];
        for t in crate::dream::ALL_THEMES {
            let _ = power(t);
        }
        for t in crate::dream::ALL_THEMES.iter().copied().take(25) {
            assert!(!seen.contains(&Attribute::of(t)));
            seen.push(Attribute::of(t));
            let _ = power(t);
        }
    }
}
