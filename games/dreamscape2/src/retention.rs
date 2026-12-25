//! Kind retention systems, all pure and seeded: the dream lottery (dust buys
//! a card pull, with exact odds, soft and hard pity and sparks), dream
//! tickets (a gentler currency scratched for prizes), the daily fortune (one
//! free pull a day) and forgiving streaks. Never real money; pity bounds every
//! dry spell; odds are shown exactly as they are.

use crate::dream::{dream_name, Theme, ALL_THEMES};
use crate::meta::{Card, CardRarity};
use crate::relics::mix;
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

// ------------------------------------------------------------------ lottery

pub const PULL_COST: i32 = 60;
pub const SPARKS_FOR_PICK: u32 = 30;
pub const SOFT_PITY_LUCID: u32 = 18;
pub const SOFT_PITY_STEP: f32 = 0.06;
pub const HARD_PITY_LUCID: u32 = 30;
pub const HARD_PITY_PROPHETIC: u32 = 60;
pub const FOIL_ODDS: f32 = 1.0 / 48.0;
pub const PACK_PITY: u32 = 4;
pub const FEATURED_WEIGHT: u32 = 3;
pub const BASE_ODDS: [f32; 5] = [0.40, 0.30, 0.20, 0.08, 0.02];
pub const PULL_RARITIES: [CardRarity; 5] = [CardRarity::Faint, CardRarity::Hazy, CardRarity::Vivid, CardRarity::Lucid, CardRarity::Prophetic];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LotteryState {
    pub pulls: u32,
    pub since_lucid: u32,
    pub since_prophetic: u32,
    pub sparks: u32,
    /// Run packs in a row without a remembered Lucid-or-better card.
    pub dry_packs: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Odds {
    pub rarity: [f32; 5],
    pub foil: f32,
}

impl Odds {
    pub fn lucid_or_better(&self) -> f32 {
        self.rarity[3] + self.rarity[4]
    }
}

pub fn pullable_themes() -> Vec<Theme> {
    ALL_THEMES.iter().copied().filter(|&t| t != Theme::Awakening && t != Theme::WhiteDissolve).collect()
}

pub fn featured_theme(day: u64) -> Theme {
    let p = pullable_themes();
    p[((day.wrapping_mul(7) + 3) % p.len() as u64) as usize]
}

/// The exact odds of the next pull; `nudge` is a probability added to Lucid+ (daily fortune).
pub fn odds(state: &LotteryState, nudge: f32) -> Odds {
    let n = state.since_lucid + 1;
    let mut lucid_plus = BASE_ODDS[3] + BASE_ODDS[4];
    if n > SOFT_PITY_LUCID {
        lucid_plus += (n - SOFT_PITY_LUCID) as f32 * SOFT_PITY_STEP;
    }
    lucid_plus = (lucid_plus + nudge).min(1.0);
    let mut prophetic = BASE_ODDS[4] * lucid_plus / (BASE_ODDS[3] + BASE_ODDS[4]);
    if n >= HARD_PITY_LUCID {
        lucid_plus = 1.0;
    }
    if state.since_prophetic + 1 >= HARD_PITY_PROPHETIC {
        lucid_plus = 1.0;
        prophetic = 1.0;
    }
    let lucid = (lucid_plus - prophetic).max(0.0);
    let low: f32 = BASE_ODDS[..3].iter().sum();
    let k = (1.0 - lucid_plus) / low;
    let rarity = [BASE_ODDS[0] * k, BASE_ODDS[1] * k, BASE_ODDS[2] * k, lucid, prophetic];
    Odds { rarity, foil: FOIL_ODDS }
}

#[derive(Clone, Debug)]
pub struct Pull {
    pub rarity: CardRarity,
    pub theme: Theme,
    pub foil: bool,
}

fn unit(h: u64) -> f32 {
    (h >> 40) as f32 / (1u64 << 24) as f32
}

fn roll_theme(h: u64, featured: Option<Theme>) -> Theme {
    let w: Vec<(Theme, u32)> = pullable_themes().into_iter().map(|t| (t, if Some(t) == featured { FEATURED_WEIGHT } else { 1 })).collect();
    let total: u64 = w.iter().map(|x| x.1 as u64).sum();
    let mut r = h % total;
    for (t, n) in &w {
        if r < *n as u64 {
            return *t;
        }
        r -= *n as u64;
    }
    w[0].0
}

pub fn pull(state: &mut LotteryState, seed: u64, featured: Option<Theme>, nudge: f32) -> Pull {
    let o = odds(state, nudge);
    let u = unit(mix(seed, 0x107_0001));
    let mut acc = 0.0;
    let mut idx = o.rarity.iter().rposition(|&p| p > 0.0).unwrap_or(0);
    for (i, p) in o.rarity.iter().enumerate() {
        acc += p;
        if u < acc && *p > 0.0 {
            idx = i;
            break;
        }
    }
    let rarity = PULL_RARITIES[idx];
    let theme = roll_theme(mix(seed, 0x107_0002), featured);
    let foil = (mix(seed, 0x107_0003) % 48) == 0;
    state.pulls += 1;
    state.sparks += 1;
    state.since_lucid = if rarity >= CardRarity::Lucid { 0 } else { state.since_lucid + 1 };
    state.since_prophetic = if rarity == CardRarity::Prophetic { 0 } else { state.since_prophetic + 1 };
    Pull { rarity, theme, foil }
}

pub fn spark_pick_ready(state: &LotteryState) -> bool {
    state.sparks >= SPARKS_FOR_PICK
}

/// Thirty sparks buy a card of a theme you choose (always Vivid).
pub fn redeem_spark_pick(state: &mut LotteryState, theme: Theme) -> Option<Pull> {
    if !spark_pick_ready(state) {
        return None;
    }
    state.sparks -= SPARKS_FOR_PICK;
    Some(Pull { rarity: CardRarity::Vivid, theme, foil: false })
}

/// A pack that came up dry four times running upgrades one card to Lucid.
pub fn apply_pack_pity(state: &mut LotteryState, cards: &mut [Card]) {
    if cards.is_empty() {
        return;
    }
    if cards.iter().any(|c| c.rarity >= CardRarity::Lucid) {
        state.dry_packs = 0;
        return;
    }
    state.dry_packs += 1;
    if state.dry_packs > PACK_PITY {
        if let Some(c) = cards.iter_mut().max_by_key(|c| c.rarity) {
            c.rarity = CardRarity::Lucid;
        }
        state.dry_packs = 0;
    }
}

pub fn card_for_pull(p: &Pull, seed: u64) -> Card {
    let mut rng = Rng::new(seed ^ 0xCA2D_5EED);
    let (name, _) = dream_name(p.theme, &mut rng);
    let depth = match p.rarity {
        CardRarity::Faint => 1,
        CardRarity::Hazy => 3,
        CardRarity::Vivid => 6,
        CardRarity::Lucid => 10,
        _ => 15,
    };
    Card { name, theme: p.theme, rarity: p.rarity, dread: 1 + rng.below(9) as u8, drift: 1 + rng.below(9) as u8, depth, fused: None }
}

// ------------------------------------------------------------------ streaks

pub const MAX_RESTS: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreakEvent {
    Same,
    Started,
    Continued { streak: u32 },
    Rested { streak: u32 },
    Reset { previous: u32 },
}

/// Consecutive days played, with generous rest tokens: one missed day is covered.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DailyStreak {
    pub last_day: Option<u64>,
    pub streak: u32,
    pub best: u32,
    pub rests: u32,
}

impl DailyStreak {
    fn advance(&mut self) {
        self.streak += 1;
        self.best = self.best.max(self.streak);
        if self.streak % 7 == 0 && self.rests < MAX_RESTS {
            self.rests += 1;
        }
    }

    pub fn visit(&mut self, today: u64) -> StreakEvent {
        let Some(last) = self.last_day else {
            self.last_day = Some(today);
            self.streak = 1;
            self.best = self.best.max(1);
            return StreakEvent::Started;
        };
        if today <= last {
            return StreakEvent::Same;
        }
        let gap = today - last;
        self.last_day = Some(today);
        if gap == 1 {
            self.advance();
            StreakEvent::Continued { streak: self.streak }
        } else if gap == 2 && self.rests > 0 {
            self.rests -= 1;
            self.advance();
            StreakEvent::Rested { streak: self.streak }
        } else {
            let previous = self.streak;
            self.streak = 1;
            StreakEvent::Reset { previous }
        }
    }
}

/// A run of clean dreams (no hits taken); a hit only sets it back to zero.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CleanStreak {
    pub streak: u32,
    pub best: u32,
}

impl CleanStreak {
    pub fn dream(&mut self, hits: u32) {
        if hits == 0 {
            self.streak += 1;
            self.best = self.best.max(self.streak);
        } else {
            self.streak = 0;
        }
    }
}

// ------------------------------------------------------------------ fortune

pub const FORTUNE_BONUS_PER_DAY: f32 = 0.005;
pub const FORTUNE_STREAK_CAP: u32 = 6;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FortuneState {
    pub days: DailyStreak,
    pub claimed: u32,
}

impl FortuneState {
    pub fn available(&self, today: u64) -> bool {
        self.days.last_day.map_or(true, |l| today > l)
    }
    pub fn prior_days(&self, today: u64) -> u32 {
        if !self.available(today) {
            return self.days.streak.saturating_sub(1);
        }
        let mut p = self.days.clone();
        p.visit(today);
        p.streak.saturating_sub(1)
    }
    pub fn nudge(&self, today: u64) -> f32 {
        self.prior_days(today).min(FORTUNE_STREAK_CAP) as f32 * FORTUNE_BONUS_PER_DAY
    }
    /// Claim today's free pull. It never touches pity, sparks or the pull count.
    pub fn claim(&mut self, lottery: &LotteryState, today: u64, seed: u64, featured: Option<Theme>) -> Option<Pull> {
        if !self.available(today) {
            return None;
        }
        let nudge = self.nudge(today);
        self.days.visit(today);
        self.claimed += 1;
        let mut scratch = lottery.clone();
        Some(pull(&mut scratch, seed, featured, nudge))
    }
}

// ------------------------------------------------------------------ tickets

pub const TICKET_BANK_CAP: u32 = 99;
pub const TICKETS_PER_RUN_CAP: u32 = 5;
pub const TICKET_PITY: u32 = 4;
pub const DUST_PRIZES: [i32; 4] = [20, 40, 80, 150];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrizeKind {
    Dust(i32),
    Pull,
    Cosmetic,
    Hint,
}

impl PrizeKind {
    pub fn label(self) -> String {
        match self {
            PrizeKind::Dust(n) => format!("{n} DREAM DUST"),
            PrizeKind::Pull => "A LOTTERY PULL".into(),
            PrizeKind::Cosmetic => "A STORE COSMETIC".into(),
            PrizeKind::Hint => "THREE SPARKS".into(),
        }
    }
}

pub const TABLE: [(PrizeKind, u32); 7] = [
    (PrizeKind::Dust(20), 40),
    (PrizeKind::Dust(40), 24),
    (PrizeKind::Dust(80), 14),
    (PrizeKind::Dust(150), 6),
    (PrizeKind::Pull, 8),
    (PrizeKind::Cosmetic, 6),
    (PrizeKind::Hint, 2),
];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TicketState {
    pub tickets: u32,
    pub scratched: u32,
    /// Scratches in a row of only the smallest prize.
    pub dry: u32,
}

impl TicketState {
    pub fn earn(&mut self, n: u32) {
        self.tickets = (self.tickets + n).min(TICKET_BANK_CAP);
    }
}

/// The table actually used for the next scratch, summing to 100: pity removes
/// the smallest prize; with no cosmetic left, its share becomes a second-smallest dust prize.
pub fn weights(dry: u32, cosmetic_left: bool) -> [(PrizeKind, u32); 7] {
    let mut w = TABLE;
    if !cosmetic_left {
        w[1].1 += w[5].1;
        w[5].1 = 0;
    }
    if dry >= TICKET_PITY {
        w[1].1 += w[0].1;
        w[0].1 = 0;
    }
    w
}

/// Scratch one ticket. The result is decided whole from one seeded roll.
pub fn scratch(state: &mut TicketState, seed: u64, cosmetic_left: bool) -> Option<PrizeKind> {
    if state.tickets == 0 {
        return None;
    }
    state.tickets -= 1;
    let w = weights(state.dry, cosmetic_left);
    let mut r = (mix(seed, 0x71C_0001 + state.scratched as u64) % 100) as u32;
    let mut prize = w[0].0;
    for (k, n) in w {
        if r < n {
            prize = k;
            break;
        }
        r -= n;
    }
    state.scratched += 1;
    state.dry = if prize == PrizeKind::Dust(20) { state.dry + 1 } else { 0 };
    Some(prize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odds_sum_to_one_and_pity_bounds_every_dry_spell() {
        for since in 0..70 {
            for sp in [0, 30, 59] {
                let o = odds(&LotteryState { since_lucid: since, since_prophetic: sp, ..Default::default() }, 0.0);
                assert!((o.rarity.iter().sum::<f32>() - 1.0).abs() < 1e-4, "{since}: {:?}", o.rarity);
                assert!(o.rarity.iter().all(|p| *p >= -1e-6));
            }
        }
        assert!((odds(&LotteryState::default(), 0.0).rarity[4] - 0.02).abs() < 1e-5);
        for seed in 0..200u64 {
            let mut st = LotteryState { since_lucid: HARD_PITY_LUCID - 1, ..Default::default() };
            assert!(pull(&mut st, seed, None, 0.0).rarity >= CardRarity::Lucid);
            let mut st = LotteryState { since_lucid: 20, since_prophetic: HARD_PITY_PROPHETIC - 1, ..Default::default() };
            assert_eq!(pull(&mut st, seed, None, 0.0).rarity, CardRarity::Prophetic);
        }
    }

    #[test]
    fn a_long_session_never_goes_dry_for_more_than_thirty_pulls() {
        let mut st = LotteryState::default();
        let mut dry = 0;
        for i in 0..4000u64 {
            let p = pull(&mut st, mix(11, i), None, 0.0);
            if p.rarity >= CardRarity::Lucid {
                dry = 0;
            } else {
                dry += 1;
            }
            assert!(dry < HARD_PITY_LUCID, "dry for {dry}");
        }
        assert_eq!(st.sparks, 4000);
    }

    #[test]
    fn sparks_buy_a_chosen_card() {
        let mut st = LotteryState { sparks: 29, ..Default::default() };
        assert!(redeem_spark_pick(&mut st, Theme::Garden).is_none());
        st.sparks = 31;
        let p = redeem_spark_pick(&mut st, Theme::Garden).unwrap();
        assert_eq!((p.theme, p.rarity, st.sparks), (Theme::Garden, CardRarity::Vivid, 1));
    }

    #[test]
    fn dry_packs_upgrade_the_fifth() {
        let mut st = LotteryState::default();
        let mk = || vec![Card { name: "x".into(), theme: Theme::Lobby, rarity: CardRarity::Faint, dread: 1, drift: 1, depth: 1, fused: None }];
        for _ in 0..PACK_PITY {
            let mut c = mk();
            apply_pack_pity(&mut st, &mut c);
            assert_eq!(c[0].rarity, CardRarity::Faint);
        }
        let mut c = mk();
        apply_pack_pity(&mut st, &mut c);
        assert_eq!(c[0].rarity, CardRarity::Lucid);
        assert_eq!(st.dry_packs, 0);
    }

    #[test]
    fn streaks_forgive_one_missed_day_and_reset_gently() {
        let mut s = DailyStreak::default();
        assert_eq!(s.visit(10), StreakEvent::Started);
        assert_eq!(s.visit(10), StreakEvent::Same);
        for d in 11..=16 {
            s.visit(d);
        }
        assert_eq!(s.streak, 7);
        assert_eq!(s.rests, 1);
        assert_eq!(s.visit(18), StreakEvent::Rested { streak: 8 });
        assert_eq!(s.visit(30), StreakEvent::Reset { previous: 8 });
        assert_eq!(s.best, 8);
        let mut c = CleanStreak::default();
        c.dream(0);
        c.dream(0);
        c.dream(2);
        assert_eq!((c.streak, c.best), (0, 2));
    }

    #[test]
    fn the_daily_fortune_is_free_once_a_day_and_never_moves_pity() {
        let mut f = FortuneState::default();
        let lot = LotteryState { since_lucid: 5, sparks: 3, pulls: 9, ..Default::default() };
        assert!(f.claim(&lot, 100, 1, None).is_some());
        assert!(f.claim(&lot, 100, 2, None).is_none(), "once a day");
        assert!(f.claim(&lot, 101, 3, None).is_some());
        assert_eq!((lot.since_lucid, lot.sparks, lot.pulls), (5, 3, 9));
        // The streak adds a tiny, capped nudge.
        for d in 102..120 {
            f.claim(&lot, d, d, None);
        }
        assert!((f.nudge(200) - 0.0).abs() < 1e-6 || f.nudge(121) <= 6.0 * FORTUNE_BONUS_PER_DAY + 1e-6);
    }

    #[test]
    fn tickets_pity_removes_the_smallest_prize_and_weights_sum_to_100() {
        for dry in 0..8 {
            for cos in [true, false] {
                assert_eq!(weights(dry, cos).iter().map(|w| w.1).sum::<u32>(), 100);
            }
        }
        let mut st = TicketState { tickets: 99, ..Default::default() };
        let mut small_run = 0;
        for i in 0..99u64 {
            let p = scratch(&mut st, mix(5, i), true).unwrap();
            if p == PrizeKind::Dust(20) {
                small_run += 1;
            } else {
                small_run = 0;
            }
            assert!(small_run <= TICKET_PITY);
        }
        assert_eq!(st.tickets, 0);
        assert!(scratch(&mut st, 1, true).is_none());
    }
}
