//! Packs: five cards from a night's dreams. On waking you are offered up to
//! [`MAX_OFFERS`] sealed packs, one per dream theme you dreamed, and packets you
//! picked up inside a dream are offered first. You open one; the rest fade.
//!
//! A pack holds [`PACK_SIZE`] cards: one or two dream cards (the dreams of that
//! theme, each remembered or faded to dust) and the rest of the nine other card
//! kinds. The last card is the rare slot and is always shown last.
//!
//! Only dream cards go in the deck and hand. Every other kind is kept in its
//! own collection (`SaveFile::collection`) and used from the Basement.
//!
//! Pure: no clock, no GL. Every roll is a function of the pack's seed.

use crate::dream::{Dream, Pos, Theme};
use crate::meta::{Card, CardRarity};
use crate::rng::Rng;
use crate::run::{DreamRecord, Run};
use serde::{Deserialize, Serialize};

pub const PACK_SIZE: usize = 5;
pub const MAX_OFFERS: usize = 3;
/// Most packets a dreamer can carry out of one night.
pub const MAX_CARRIED: usize = 3;
/// Chance an ordinary (not nightmare, not final) dream holds a packet.
pub const PACKET_CHANCE: f32 = 0.5;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum CardKind {
    Dream,
    Keepsake,
    Being,
    Place,
    Echo,
    PlaneKey,
    Turn,
    Look,
    Shadow,
    Sleep,
}

pub const EXTRA_KINDS: [CardKind; 9] = [
    CardKind::Keepsake,
    CardKind::Being,
    CardKind::Place,
    CardKind::Echo,
    CardKind::PlaneKey,
    CardKind::Turn,
    CardKind::Look,
    CardKind::Shadow,
    CardKind::Sleep,
];

impl CardKind {
    pub fn name(self) -> &'static str {
        match self {
            CardKind::Dream => "DREAM",
            CardKind::Keepsake => "KEEPSAKE",
            CardKind::Being => "BEING",
            CardKind::Place => "PLACE",
            CardKind::Echo => "ECHO",
            CardKind::PlaneKey => "PLANE KEY",
            CardKind::Turn => "TURN",
            CardKind::Look => "LOOK",
            CardKind::Shadow => "SHADOW",
            CardKind::Sleep => "SLEEP",
        }
    }
    /// Where the card is kept once it is out of the pack.
    pub fn home(self) -> &'static str {
        match self {
            CardKind::Dream => "the booklet",
            CardKind::Keepsake => "the satchel by the bed",
            CardKind::Being => "the booklet's back pages",
            CardKind::Place | CardKind::Turn | CardKind::Sleep => "the bedside table",
            CardKind::Echo => "the journal",
            CardKind::PlaneKey => "the Basement door",
            CardKind::Look => "the wardrobe",
            CardKind::Shadow => "the high shelf, face down",
        }
    }
    /// The kind's colour on the card's banner (0..1 rgb).
    pub fn tint(self) -> [f32; 3] {
        match self {
            CardKind::Dream => [0.95, 0.92, 0.86],
            CardKind::Keepsake => [0.98, 0.78, 0.45],
            CardKind::Being => [0.55, 0.92, 0.7],
            CardKind::Place => [0.95, 0.62, 0.5],
            CardKind::Echo => [0.92, 0.88, 0.7],
            CardKind::PlaneKey => [0.55, 0.75, 1.0],
            CardKind::Turn => [1.0, 0.55, 0.8],
            CardKind::Look => [0.75, 0.6, 1.0],
            CardKind::Shadow => [0.45, 0.35, 0.55],
            CardKind::Sleep => [0.6, 0.85, 0.95],
        }
    }
    /// How often the kind fills an ordinary slot (the rare slot uses [`rare_weight`]).
    fn weight(self) -> u32 {
        match self {
            CardKind::Keepsake => 30,
            CardKind::Echo => 22,
            CardKind::Being => 14,
            CardKind::Place => 10,
            CardKind::Sleep => 10,
            CardKind::Turn => 7,
            CardKind::Look => 5,
            CardKind::PlaneKey => 2,
            CardKind::Shadow | CardKind::Dream => 0,
        }
    }
    fn rare_weight(self) -> u32 {
        match self {
            CardKind::Being => 20,
            CardKind::PlaneKey => 16,
            CardKind::Look => 14,
            CardKind::Turn => 14,
            CardKind::Place => 10,
            CardKind::Shadow => 10,
            CardKind::Echo => 8,
            CardKind::Sleep => 6,
            CardKind::Keepsake => 2,
            CardKind::Dream => 0,
        }
    }
}

/// One entry of a kind's pool: the card's name and what it does.
type Entry = (&'static str, &'static str);

pub fn pool(kind: CardKind) -> &'static [Entry] {
    match kind {
        CardKind::Keepsake => &[
            ("A SPOOL OF THREAD", "Mend: one use. Lucidity refills to full."),
            ("A STUB OF CANDLE", "Light: one use. Shows the way out for a while."),
            ("A MUSIC BOX KEY", "Lull: one use. Everything hostile sleeps six seconds."),
            ("A POCKET WATCH", "Still: one use. The dream holds its breath."),
            ("A PAPER CRANE", "Thread-pull: one use. Pulls you to the next mark."),
            ("A WARM STONE", "Calm: one use. A nightmare's pull eases."),
        ],
        CardKind::Being => &[
            ("THE CARTOGRAPHER", "Once a night, marks every cache on the map."),
            ("THE FERRYMAN", "Once a night, carries you across a gap."),
            ("A GRAZER", "Walks beside you; critters stay calm near it."),
            ("A STRIDER", "Once a night, lifts you to a high place."),
            ("THE KEEPER", "Once a night, holds a door open for you."),
            ("THE HOLLOW ONE", "A giant looks away from you for one dream."),
            ("THE WATCHER", "A giant's stare lowers for one dream."),
        ],
        CardKind::Place => &[
            ("THE NIGHT BUS", "The next dream starts on the night bus."),
            ("THE LAUNDRETTE", "The next dream starts among the machines."),
            ("THE DINER", "The next dream starts at the counter."),
            ("THE STAIRWELL", "The next dream starts on the landing."),
            ("A BEDROOM, YEARS AGO", "The next dream starts somewhere you slept as a child."),
        ],
        CardKind::Echo => &[
            ("A TORN RECEIPT", "A story fragment. Three echoes make a journal page."),
            ("HALF A POSTCARD", "A story fragment. Three echoes make a journal page."),
            ("A NAME, CROSSED OUT", "A story fragment. Three echoes make a journal page."),
            ("A VOICE ON TAPE", "A story fragment. Three echoes make a journal page."),
            ("A CHILD'S DRAWING", "A story fragment. Three echoes make a journal page."),
        ],
        CardKind::PlaneKey => &[
            ("SIGIL OF THE SKY ISLANDS", "Opens the way up in the next dream."),
            ("SIGIL OF THE UNDERWORLD", "Opens the way down in the next dream."),
            ("SIGIL OF THE OTHER SIDE", "Opens the mirror way in the next dream."),
        ],
        CardKind::Turn => &[
            ("METEOR SHOWER", "The next dream's turn: stars fall, and leave things behind."),
            ("CLOSING TIME", "The next dream's turn: the lights go out one by one."),
            ("THE GARDEN OPENS", "The next dream's turn: the dream softens and blooms."),
            ("THE HUSH", "The next dream's turn: everything holds its breath."),
            ("SOMETHING LOOKING", "The next dream's turn: a hunt begins."),
        ],
        CardKind::Look => &[
            ("NOIR", "Paints one dream in black and white."),
            ("TOON", "Paints one dream in flat ink."),
            ("PSX", "Paints one dream in wobbling low polygons."),
            ("PIXEL", "Paints one dream in big pixels."),
            ("LIGHTMAP", "Paints one dream in soft baked light."),
        ],
        CardKind::Shadow => &[
            ("YOUR SHADOW'S HAND", "Strong: double shard pull. Cost: lucidity drains faster."),
            ("A DOOR THAT WASN'T", "Strong: skip one dream. Cost: a nightmare follows."),
            ("THE OTHER YOU", "Strong: every card in hand recharges. Cost: the giants notice."),
        ],
        CardKind::Sleep => &[
            ("LIGHT SLEEP", "Next night: more short dreams."),
            ("DEEP SLEEP", "Next night: fewer dreams, deeper and calmer."),
            ("REM", "Next night: stranger dreams, more turns."),
            ("SLOW WAKING", "Next night: the waking door comes later."),
        ],
        CardKind::Dream => &[],
    }
}

/// A card that is not a dream: kept in the save's collection, used from the Basement.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Extra {
    pub kind: CardKind,
    pub name: String,
    pub text: String,
    pub rarity: CardRarity,
    /// The dream theme it came out of (colours its art).
    pub theme: Theme,
    /// Seeds the card's procedural art.
    pub seed: u64,
}

/// What came out of a pack, in the order it is turned over.
#[derive(Clone, Debug)]
pub enum PackCard {
    Dream(Card),
    /// A dream that was not remembered: it pays dust instead.
    Faded { name: String, theme: Theme, dust: i32 },
    Extra(Extra),
}

impl PackCard {
    pub fn kind(&self) -> CardKind {
        match self {
            PackCard::Dream(_) | PackCard::Faded { .. } => CardKind::Dream,
            PackCard::Extra(e) => e.kind,
        }
    }
    pub fn rarity(&self) -> Option<CardRarity> {
        match self {
            PackCard::Dream(c) => Some(c.rarity),
            PackCard::Faded { .. } => None,
            PackCard::Extra(e) => Some(e.rarity),
        }
    }
    pub fn theme(&self) -> Theme {
        match self {
            PackCard::Dream(c) => c.theme,
            PackCard::Faded { theme, .. } => *theme,
            PackCard::Extra(e) => e.theme,
        }
    }
    /// For ordering the flip: dullest first.
    fn rank(&self) -> i32 {
        self.rarity().map_or(-1, |r| r as i32)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum PackSource {
    /// Offered on waking, made from the night's dreams of one theme.
    Waking,
    /// Picked up inside a dream and carried out.
    Found,
}

#[derive(Clone, Debug)]
pub struct Pack {
    pub theme: Theme,
    pub source: PackSource,
    /// The night's dreams of this theme (at most two become dream slots).
    pub dreams: Vec<DreamRecord>,
    pub seed: u64,
}

impl Pack {
    /// How many of the five are dream cards.
    pub fn dream_slots(&self) -> usize {
        self.dreams.len().clamp(1, 2)
    }
    /// A found packet was held in the hand: you know its rare slot's kind.
    pub fn peek(&self) -> Option<CardKind> {
        (self.source == PackSource::Found).then(|| rare_kind(&mut Rng::new(self.seed ^ 0x9EE7)))
    }
}

/// The chance a dream in a pack is remembered rather than fading to dust.
pub fn memory_chance(rec: &DreamRecord, run: &Run) -> f32 {
    let deep = run.perks.iter().any(|p| p == "deep_memory");
    let p = 0.55 + if rec.shard { 0.15 } else { 0.0 } + if rec.nightmare { 0.3 } else { 0.0 } + if deep { 0.15 } else { 0.0 } + if run.has(crate::run::Boon::LuckyMemory) { 0.12 } else { 0.0 } + run.relic_fx.memory_bonus;
    p.min(0.95)
}

fn mix(a: u64, b: u64) -> u64 {
    let mut z = a ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Up to [`MAX_OFFERS`] packs: found packets first, then the night's themes, deepest first.
pub fn offer(run: &Run) -> Vec<Pack> {
    let of_theme = |t: Theme| -> Vec<DreamRecord> {
        let mut v: Vec<DreamRecord> = run.history.iter().filter(|r| r.theme == Some(t)).cloned().collect();
        v.sort_by(|a, b| b.depth.cmp(&a.depth));
        v
    };
    let mut out: Vec<Pack> = vec![];
    for (i, &t) in run.packets.iter().take(MAX_CARRIED).enumerate() {
        out.push(Pack { theme: t, source: PackSource::Found, dreams: of_theme(t), seed: mix(run.seed, 0xF0_0000 + i as u64) });
    }
    let mut themes: Vec<(Theme, u32)> = vec![];
    for r in &run.history {
        if let Some(t) = r.theme {
            match themes.iter_mut().find(|x| x.0 == t) {
                Some(x) => x.1 = x.1.max(r.depth),
                None => themes.push((t, r.depth)),
            }
        }
    }
    themes.sort_by(|a, b| b.1.cmp(&a.1));
    for (t, _) in themes {
        if out.len() >= MAX_OFFERS {
            break;
        }
        if out.iter().any(|p| p.theme == t) {
            continue;
        }
        out.push(Pack { theme: t, source: PackSource::Waking, dreams: of_theme(t), seed: mix(run.seed, 0xAA_0000 + out.len() as u64) });
    }
    if out.is_empty() {
        out.push(Pack { theme: run.theme, source: PackSource::Waking, dreams: vec![], seed: mix(run.seed, 0xAA_0000) });
    }
    out.truncate(MAX_OFFERS);
    out
}

fn rare_kind(r: &mut Rng) -> CardKind {
    let w: Vec<(CardKind, u32)> = EXTRA_KINDS.iter().map(|k| (*k, k.rare_weight())).collect();
    r.weighted(&w)
}

fn extra(kind: CardKind, rarity: CardRarity, theme: Theme, r: &mut Rng) -> Extra {
    let (name, text) = *r.pick(pool(kind));
    Extra { kind, name: name.to_string(), text: text.to_string(), rarity, theme, seed: r.next_u64() }
}

fn roll_rarity(r: &mut Rng, rare: bool) -> CardRarity {
    let x = r.f();
    if rare {
        match x {
            x if x < 0.45 => CardRarity::Vivid,
            x if x < 0.85 => CardRarity::Lucid,
            _ => CardRarity::Prophetic,
        }
    } else {
        match x {
            x if x < 0.55 => CardRarity::Faint,
            x if x < 0.88 => CardRarity::Hazy,
            _ => CardRarity::Vivid,
        }
    }
}

/// Open a pack: exactly [`PACK_SIZE`] cards, dullest first, the rare slot last.
/// `dream_card` makes the card for a remembered dream (the waking rules own that).
pub fn open(pack: &Pack, run: &Run, dream_card: &mut dyn FnMut(&DreamRecord) -> Card) -> Vec<PackCard> {
    let mut r = Rng::new(pack.seed);
    let rare = {
        let mut pr = Rng::new(pack.seed ^ 0x9EE7);
        let kind = rare_kind(&mut pr);
        let rarity = roll_rarity(&mut pr, true);
        extra(kind, rarity, pack.theme, &mut pr)
    };
    let mut cards: Vec<PackCard> = vec![];
    let slots = pack.dream_slots();
    for i in 0..slots {
        match pack.dreams.get(i) {
            Some(rec) => {
                if r.chance(memory_chance(rec, run)) {
                    cards.push(PackCard::Dream(dream_card(rec)));
                } else {
                    cards.push(PackCard::Faded { name: rec.name.clone(), theme: pack.theme, dust: 3 + rec.depth as i32 / 3 });
                }
            }
            None => {
                // A packet with no dream of its own still holds one: the dream it was found in.
                let rec = DreamRecord { theme: Some(pack.theme), name: crate::dream::dream_name(pack.theme, &mut r).0, depth: run.depth.max(1), twists: vec![], shard: false, nightmare: false, pct: 0 };
                cards.push(PackCard::Dream(dream_card(&rec)));
            }
        }
    }
    let w: Vec<(CardKind, u32)> = EXTRA_KINDS.iter().map(|k| (*k, k.weight())).filter(|x| x.1 > 0).collect();
    while cards.len() < PACK_SIZE - 1 {
        let kind = r.weighted(&w);
        let rarity = roll_rarity(&mut r, false);
        cards.push(PackCard::Extra(extra(kind, rarity, pack.theme, &mut r)));
    }
    cards.sort_by_key(|c| c.rank());
    cards.push(PackCard::Extra(rare));
    cards
}

/// Where a packet lies in a dream, if this dream holds one: a free floor cell
/// well away from the start and from everything else placed there.
/// `near_start` (screenshots) always places one, close to where you begin.
pub fn packet_spot(d: &Dream, avoid: &[Pos], near_start: bool) -> Option<Pos> {
    if d.nightmare {
        return None;
    }
    let mut rng = Rng::new(d.seed ^ 0x9AC_4E7);
    if !rng.chance(PACKET_CHANCE) && !near_start {
        return None;
    }
    let g = &d.grid;
    let dist = g.dists(d.start);
    let mut busy: Vec<Pos> = vec![d.start, d.portal, d.shard];
    busy.extend(d.pieces.iter().chain(&d.caches).chain(&d.tokens).chain(&d.lanterns).copied());
    busy.extend(d.exits.iter().map(|e| e.pos));
    busy.extend(avoid.iter().copied());
    let free = |p: Pos| g.floor(p.0 as i32, p.1 as i32) && dist[g.idx(p.0, p.1)] >= 0 && busy.iter().all(|b| (b.0 as i32 - p.0 as i32).abs() + (b.1 as i32 - p.1 as i32).abs() >= 3);
    let max = dist.iter().copied().max()?;
    if near_start {
        return (0..dist.len()).map(|i| (i % g.w, i / g.w)).filter(|p| free(*p) && dist[g.idx(p.0, p.1)] >= 3).min_by_key(|p| dist[g.idx(p.0, p.1)]);
    }
    let cells: Vec<Pos> = (0..dist.len()).map(|i| (i % g.w, i / g.w)).filter(|p| free(*p) && dist[g.idx(p.0, p.1)] as f32 >= max as f32 * 0.3).collect();
    if cells.is_empty() {
        return None;
    }
    Some(cells[rng.below(cells.len())])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dream::ALL_THEMES;

    fn run_with(themes: &[(Theme, u32)]) -> Run {
        let mut r = Run::new(42, false, 0, false, vec![]);
        for (i, (t, d)) in themes.iter().enumerate() {
            r.history.push(DreamRecord { theme: Some(*t), name: format!("dream {i}"), depth: *d, twists: vec![], shard: false, nightmare: false, pct: 0 });
        }
        r
    }
    fn card(rec: &DreamRecord) -> Card {
        Card { name: rec.name.clone(), theme: rec.theme.unwrap(), rarity: CardRarity::Hazy, dread: 1, drift: 1, depth: rec.depth, fused: None }
    }

    #[test]
    fn every_pack_holds_five_and_the_rare_slot_is_last() {
        for s in 0..200u64 {
            let mut run = run_with(&[(ALL_THEMES[(s % 55) as usize], 3), (ALL_THEMES[(s % 55) as usize], 5), (Theme::Garden, 2)]);
            run.seed = s;
            for pack in offer(&run) {
                let cards = open(&pack, &run, &mut card);
                assert_eq!(cards.len(), PACK_SIZE);
                let dreams = cards.iter().filter(|c| c.kind() == CardKind::Dream).count();
                assert!(dreams >= 1 && dreams <= 2, "{dreams} dream cards");
                let last = cards.last().unwrap();
                assert!(last.rarity().unwrap() >= CardRarity::Vivid, "rare slot is Vivid or better");
                assert_ne!(last.kind(), CardKind::Dream);
            }
        }
    }

    #[test]
    fn every_extra_kind_turns_up_and_shadow_only_in_the_rare_slot() {
        let mut seen = std::collections::HashSet::new();
        for s in 0..2000u64 {
            let mut run = run_with(&[(Theme::Lobby, 2)]);
            run.seed = s;
            let p = &offer(&run)[0];
            let cards = open(p, &run, &mut card);
            for (i, c) in cards.iter().enumerate() {
                seen.insert(c.kind());
                if c.kind() == CardKind::Shadow {
                    assert_eq!(i, PACK_SIZE - 1);
                }
            }
        }
        for k in EXTRA_KINDS {
            assert!(seen.contains(&k), "{k:?} never appeared");
            assert!(!pool(k).is_empty());
        }
    }

    #[test]
    fn found_packets_come_first_and_offers_are_capped() {
        let mut run = run_with(&[(Theme::Lobby, 2), (Theme::Garden, 6), (Theme::LiminalOffice, 4), (Theme::VoidPlatforms, 3)]);
        let o = offer(&run);
        assert_eq!(o.len(), MAX_OFFERS);
        assert_eq!(o[0].theme, Theme::Garden, "deepest first");
        assert!(o.iter().all(|p| p.peek().is_none()));
        run.packets = vec![Theme::VoidPlatforms];
        let o = offer(&run);
        assert_eq!(o[0].source, PackSource::Found);
        assert_eq!(o[0].theme, Theme::VoidPlatforms);
        assert!(o[0].peek().is_some());
        assert_eq!(o.iter().filter(|p| p.theme == Theme::VoidPlatforms).count(), 1, "no duplicate theme");
    }

    #[test]
    fn the_peek_tells_the_truth_about_the_rare_slot() {
        let mut run = run_with(&[(Theme::Garden, 2)]);
        for s in 0..100 {
            run.seed = s;
            run.packets = vec![Theme::Garden];
            let p = &offer(&run)[0];
            let cards = open(p, &run, &mut card);
            assert_eq!(Some(cards.last().unwrap().kind()), p.peek());
        }
    }

    #[test]
    fn an_empty_night_still_offers_one_pack() {
        let run = run_with(&[]);
        let o = offer(&run);
        assert_eq!(o.len(), 1);
        assert_eq!(open(&o[0], &run, &mut card).len(), PACK_SIZE);
    }

    #[test]
    fn about_half_of_ordinary_dreams_hold_a_packet() {
        let mut n = 0;
        for s in 0..60u64 {
            let d = crate::dream::generate(Theme::Garden, 3, s * 7919 + 1, false, false);
            if let Some(c) = packet_spot(&d, &[], false) {
                n += 1;
                assert!(d.grid.floor(c.0 as i32, c.1 as i32));
                assert_ne!(c, d.start);
            }
        }
        assert!((15..=45).contains(&n), "{n} of 60");
    }

    #[test]
    fn opening_is_deterministic() {
        let run = run_with(&[(Theme::Garden, 4), (Theme::Garden, 2)]);
        let p = &offer(&run)[0];
        assert_eq!(format!("{:?}", open(p, &run, &mut card)), format!("{:?}", open(p, &run, &mut card)));
    }
}
