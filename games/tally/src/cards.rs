//! Cards, shoes, a seeded shuffle and the counting systems (the tags).

use serde::{Deserialize, Serialize};

/// xorshift64*: small, seedable, and the same on every machine, so drills are reproducible.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }
    /// 0..n
    pub fn range(&mut self, n: u32) -> u32 {
        if n == 0 {
            0
        } else {
            self.next_u32() % n
        }
    }
    pub fn chance(&mut self, p: f32) -> bool {
        (self.next_u32() as f32 / u32::MAX as f32) < p
    }
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = self.range(i as u32 + 1) as usize;
            v.swap(i, j);
        }
    }
    pub fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.range(v.len() as u32) as usize]
    }
}

/// Spades, hearts, diamonds, clubs.
pub const SUITS: [char; 4] = ['S', 'H', 'D', 'C'];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Hash)]
pub struct Card {
    /// 1 = ace, 2..=10, 11 = jack, 12 = queen, 13 = king.
    pub rank: u8,
    pub suit: u8,
}

impl Card {
    pub const fn new(rank: u8, suit: u8) -> Self {
        Self { rank, suit }
    }
    pub fn red(&self) -> bool {
        self.suit == 1 || self.suit == 2
    }
    /// Blackjack value, aces as 11.
    pub fn bj(&self) -> u8 {
        match self.rank {
            1 => 11,
            2..=10 => self.rank,
            _ => 10,
        }
    }
    /// Baccarat value: tens and faces are 0.
    pub fn bac(&self) -> u8 {
        match self.rank {
            1..=9 => self.rank,
            _ => 0,
        }
    }
    pub fn is_ten(&self) -> bool {
        self.rank >= 10
    }
    pub fn label(&self) -> String {
        rank_label(self.rank).to_string()
    }
    /// "AS", "10H": the text form used in the story file.
    pub fn code(&self) -> String {
        format!("{}{}", rank_label(self.rank), SUITS[self.suit as usize])
    }
    pub fn parse(s: &str) -> Option<Card> {
        let s = s.trim().to_uppercase();
        let (r, su) = s.split_at(s.len().checked_sub(1)?);
        let rank = match r {
            "A" => 1,
            "J" => 11,
            "Q" => 12,
            "K" => 13,
            n => n.parse::<u8>().ok().filter(|v| (2..=10).contains(v))?,
        };
        let suit = SUITS.iter().position(|c| su.starts_with(*c))? as u8;
        Some(Card { rank, suit })
    }
}

pub fn rank_label(rank: u8) -> &'static str {
    ["?", "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K"].get(rank as usize).copied().unwrap_or("?")
}

/// A counting system: a tag for every rank.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Hash)]
pub enum System {
    HiLo,
    Ko,
    HiOpt1,
    Omega2,
    Zen,
    /// Baccarat side-count for the Dragon 7.
    Dragon7,
    /// Baccarat side-count for the Panda 8.
    Panda8,
}

pub const SYSTEMS: [System; 7] = [System::HiLo, System::Ko, System::HiOpt1, System::Omega2, System::Zen, System::Dragon7, System::Panda8];

impl System {
    pub fn name(&self) -> &'static str {
        match self {
            System::HiLo => "HI-LO",
            System::Ko => "KO",
            System::HiOpt1 => "HI-OPT I",
            System::Omega2 => "OMEGA II",
            System::Zen => "ZEN",
            System::Dragon7 => "DRAGON 7",
            System::Panda8 => "PANDA 8",
        }
    }
    pub fn level(&self) -> u8 {
        match self {
            System::HiLo | System::Ko | System::HiOpt1 => 1,
            _ => 2,
        }
    }
    /// A balanced system sums to zero over a whole shoe, so it needs a true count.
    pub fn balanced(&self) -> bool {
        !matches!(self, System::Ko)
    }
    pub fn tag(&self, rank: u8) -> i32 {
        let r = rank.clamp(1, 13);
        let ten = r >= 10;
        match self {
            System::HiLo => match r {
                2..=6 => 1,
                7..=9 => 0,
                _ => -1,
            },
            System::Ko => match r {
                2..=7 => 1,
                8 | 9 => 0,
                _ => -1,
            },
            System::HiOpt1 => match r {
                3..=6 => 1,
                _ if ten => -1,
                _ => 0,
            },
            System::Omega2 => match r {
                2 | 3 | 7 => 1,
                4..=6 => 2,
                9 => -1,
                _ if ten => -2,
                _ => 0,
            },
            System::Zen => match r {
                2 | 3 | 7 => 1,
                4..=6 => 2,
                1 => -1,
                _ if ten => -2,
                _ => 0,
            },
            System::Dragon7 => crate::bacc::d7_tag(r),
            System::Panda8 => crate::bacc::p8_tag(r),
        }
    }
    /// Largest tag magnitude: how many tag keys the player needs.
    pub fn span(&self) -> i32 {
        if self.level() == 2 {
            2
        } else {
            1
        }
    }
    /// One-line summary of the tags, for lesson pages.
    pub fn summary(&self) -> &'static str {
        match self {
            System::HiLo => "2-6 +1   7-9 0   10-A -1",
            System::Ko => "2-7 +1   8-9 0   10-A -1",
            System::HiOpt1 => "3-6 +1   2,7-9,A 0   10 -1",
            System::Omega2 => "2,3,7 +1  4-6 +2  9 -1  10 -2",
            System::Zen => "2,3,7 +1  4-6 +2  A -1  10 -2",
            System::Dragon7 => "8,9 +2   4-7 -1   REST 0",
            System::Panda8 => "9 +2  A,2 +1  3,4,5,8 -1",
        }
    }
    pub fn count(&self, cards: &[Card]) -> i32 {
        cards.iter().map(|c| self.tag(c.rank)).sum()
    }
}

/// Hi-Lo tag, the system the whole school is built on.
pub fn hilo(c: &Card) -> i32 {
    System::HiLo.tag(c.rank)
}

/// A new, ordered deck (not shuffled).
pub fn deck() -> Vec<Card> {
    (0..4u8).flat_map(|s| (1..=13u8).map(move |r| Card::new(r, s))).collect()
}

/// A dealing shoe. Cards are drawn from the back of `stack`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shoe {
    pub stack: Vec<Card>,
    pub dealt: Vec<Card>,
    pub decks: u8,
    /// How many cards the dealer will deal before the cut card stops play.
    pub cut_at: usize,
    /// Total cards this shoe started with (a cooked shoe starts short).
    pub start_len: usize,
}

impl Shoe {
    /// `pen` is the fraction dealt before the cut card (0.75 = 75% penetration).
    pub fn new(decks: u8, pen: f32, rng: &mut Rng) -> Self {
        Self::cooked(decks, pen, &[], rng)
    }

    /// A shoe with some cards quietly pulled out before the shuffle.
    pub fn cooked(decks: u8, pen: f32, pulled: &[u8], rng: &mut Rng) -> Self {
        let mut stack = Vec::with_capacity(decks as usize * 52);
        for _ in 0..decks {
            stack.extend(deck());
        }
        for &r in pulled {
            if let Some(i) = stack.iter().position(|c| c.rank == r) {
                stack.remove(i);
            }
        }
        rng.shuffle(&mut stack);
        let start_len = stack.len();
        let cut_at = ((start_len as f32 * pen) as usize).min(start_len.saturating_sub(12));
        Self { stack, dealt: Vec::new(), decks, cut_at, start_len }
    }

    /// A shoe already part way through: `n` cards have gone, leaning toward the ranks in `favor`
    /// with chance `bias`, so the count starts somewhere worth betting on.
    pub fn primed(decks: u8, pen: f32, n: usize, favor: &[u8], bias: f32, rng: &mut Rng) -> Self {
        let mut s = Self::new(decks, pen, rng);
        for _ in 0..n {
            let pick = if rng.chance(bias) { s.stack.iter().rposition(|c| favor.contains(&c.rank)) } else { None };
            let c = match pick {
                Some(i) => s.stack.remove(i),
                None => s.stack.pop().unwrap_or(Card::new(10, 0)),
            };
            s.dealt.push(c);
        }
        s
    }

    pub fn draw(&mut self) -> Card {
        let c = self.stack.pop().unwrap_or(Card::new(10, 0));
        self.dealt.push(c);
        c
    }

    pub fn remaining(&self) -> usize {
        self.stack.len()
    }

    pub fn decks_left(&self) -> f32 {
        self.stack.len() as f32 / 52.0
    }

    /// Decks left rounded to the nearest half, never below one half.
    pub fn decks_left_half(&self) -> f32 {
        ((self.decks_left() * 2.0).round() / 2.0).max(0.5)
    }

    pub fn needs_shuffle(&self) -> bool {
        self.dealt.len() >= self.cut_at
    }

    pub fn running(&self, sys: System) -> i32 {
        sys.count(&self.dealt)
    }

    pub fn true_count(&self, sys: System) -> i32 {
        true_count(self.running(sys), self.decks_left_half())
    }
}

/// Running count over decks left, rounded to the nearest whole number.
pub fn true_count(rc: i32, decks_left: f32) -> i32 {
    (rc as f32 / decks_left.max(0.5)).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_balanced_system_sums_to_zero_over_a_deck() {
        for s in SYSTEMS {
            let sum = s.count(&deck());
            if s.balanced() {
                assert_eq!(sum, 0, "{s:?}");
            } else {
                assert_eq!(sum, 4, "{s:?}");
            }
        }
    }

    #[test]
    fn hilo_tags() {
        assert_eq!(hilo(&Card::new(2, 0)), 1);
        assert_eq!(hilo(&Card::new(6, 1)), 1);
        assert_eq!(hilo(&Card::new(7, 2)), 0);
        assert_eq!(hilo(&Card::new(9, 3)), 0);
        assert_eq!(hilo(&Card::new(10, 0)), -1);
        assert_eq!(hilo(&Card::new(1, 0)), -1);
    }

    #[test]
    fn parse_roundtrip() {
        for c in deck() {
            assert_eq!(Card::parse(&c.code()), Some(c));
        }
        assert_eq!(Card::parse("zz"), None);
    }

    #[test]
    fn shoe_deals_and_counts_back_to_zero() {
        let mut rng = Rng::new(7);
        let mut s = Shoe::new(6, 0.75, &mut rng);
        assert_eq!(s.remaining(), 312);
        while s.remaining() > 0 {
            s.draw();
        }
        assert_eq!(s.running(System::HiLo), 0);
    }

    #[test]
    fn a_cooked_shoe_does_not_count_back_to_zero() {
        let mut rng = Rng::new(7);
        let mut s = Shoe::cooked(6, 0.75, &[10, 10, 11, 12, 13, 1], &mut rng);
        while s.remaining() > 0 {
            s.draw();
        }
        assert_eq!(s.running(System::HiLo), 6);
    }

    #[test]
    fn true_count_rounds() {
        assert_eq!(true_count(8, 2.0), 4);
        assert_eq!(true_count(5, 2.0), 3);
        assert_eq!(true_count(-5, 2.0), -3);
        assert_eq!(true_count(3, 0.0), 6);
    }

    #[test]
    fn rng_is_deterministic() {
        let mut a = Rng::new(5);
        let mut b = Rng::new(5);
        assert_eq!(a.next_u32(), b.next_u32());
        let mut v: Vec<u32> = (0..20).collect();
        a.shuffle(&mut v);
        assert_ne!(v, (0..20).collect::<Vec<u32>>());
    }
}
