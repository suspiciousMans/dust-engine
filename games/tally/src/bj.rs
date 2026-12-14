//! Blackjack: the hand maths, basic strategy (6 decks, dealer stands on soft 17, double after
//! split, no surrender) and the count-based deviations (the "Illustrious 18").

use serde::{Deserialize, Serialize};

use crate::cards::Card;

/// Best total of `cards` and whether an ace is still counting as 11.
pub fn total(cards: &[Card]) -> (u8, bool) {
    let mut t: u32 = cards.iter().map(|c| c.bj() as u32).sum();
    let mut aces = cards.iter().filter(|c| c.rank == 1).count();
    while t > 21 && aces > 0 {
        t -= 10;
        aces -= 1;
    }
    (t.min(99) as u8, aces > 0 && t <= 21)
}

pub fn is_blackjack(cards: &[Card]) -> bool {
    cards.len() == 2 && total(cards).0 == 21
}

pub fn is_pair(cards: &[Card]) -> bool {
    cards.len() == 2 && cards[0].bj() == cards[1].bj()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Hash)]
pub enum Act {
    Hit,
    Stand,
    Double,
    Split,
}

impl Act {
    pub fn name(&self) -> &'static str {
        match self {
            Act::Hit => "HIT",
            Act::Stand => "STAND",
            Act::Double => "DOUBLE",
            Act::Split => "SPLIT",
        }
    }
    pub fn key(&self) -> &'static str {
        match self {
            Act::Hit => "H",
            Act::Stand => "S",
            Act::Double => "D",
            Act::Split => "P",
        }
    }
}

/// Basic strategy for the school's rules. `up` is the dealer's upcard.
pub fn basic(cards: &[Card], up: &Card, can_double: bool, can_split: bool) -> Act {
    let u = up.bj();
    let (t, soft) = total(cards);
    if can_split && is_pair(cards) {
        let v = cards[0].bj();
        let split = match v {
            11 | 8 => true,
            2 | 3 | 7 => (2..=7).contains(&u),
            4 => (5..=6).contains(&u),
            6 => (2..=6).contains(&u),
            9 => (2..=6).contains(&u) || u == 8 || u == 9,
            _ => false,
        };
        if split {
            return Act::Split;
        }
    }
    let dbl = |ok: bool| if ok && can_double { Act::Double } else { Act::Hit };
    if soft && cards.len() >= 2 {
        return match t {
            ..=14 => dbl((5..=6).contains(&u)),
            15 | 16 => dbl((4..=6).contains(&u)),
            17 => dbl((3..=6).contains(&u)),
            18 => {
                if (3..=6).contains(&u) && can_double {
                    Act::Double
                } else if u <= 8 {
                    Act::Stand
                } else {
                    Act::Hit
                }
            }
            _ => Act::Stand,
        };
    }
    match t {
        ..=8 => Act::Hit,
        9 => dbl((3..=6).contains(&u)),
        10 => dbl((2..=9).contains(&u)),
        11 => dbl(u != 11),
        12 => {
            if (4..=6).contains(&u) {
                Act::Stand
            } else {
                Act::Hit
            }
        }
        13..=16 => {
            if (2..=6).contains(&u) {
                Act::Stand
            } else {
                Act::Hit
            }
        }
        _ => Act::Stand,
    }
}

/// What a deviation looks at.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DevHand {
    Hard(u8),
    TenTen,
}

/// One index play: at a true count of `at` or more play `ge`, otherwise `lt`.
#[derive(Clone, Copy, Debug)]
pub struct Dev {
    pub label: &'static str,
    pub hand: DevHand,
    pub up: u8,
    pub at: i32,
    pub ge: Act,
    pub lt: Act,
}

const fn dev(label: &'static str, hand: DevHand, up: u8, at: i32, ge: Act, lt: Act) -> Dev {
    Dev { label, hand, up, at, ge, lt }
}

use Act::{Double as D, Hit as H, Split as P, Stand as S};
use DevHand::{Hard, TenTen};

/// The Illustrious 18 minus insurance (which has its own rule): 17 index plays.
pub const DEVIATIONS: [Dev; 17] = [
    dev("16 v 10", Hard(16), 10, 0, S, H),
    dev("15 v 10", Hard(15), 10, 4, S, H),
    dev("10,10 v 5", TenTen, 5, 5, P, S),
    dev("10,10 v 6", TenTen, 6, 4, P, S),
    dev("10 v 10", Hard(10), 10, 4, D, H),
    dev("12 v 3", Hard(12), 3, 2, S, H),
    dev("12 v 2", Hard(12), 2, 3, S, H),
    dev("11 v A", Hard(11), 11, 1, D, H),
    dev("9 v 2", Hard(9), 2, 1, D, H),
    dev("10 v A", Hard(10), 11, 4, D, H),
    dev("9 v 7", Hard(9), 7, 3, D, H),
    dev("16 v 9", Hard(16), 9, 5, S, H),
    dev("13 v 2", Hard(13), 2, -1, S, H),
    dev("12 v 4", Hard(12), 4, 0, S, H),
    dev("12 v 5", Hard(12), 5, -2, S, H),
    dev("12 v 6", Hard(12), 6, -1, S, H),
    dev("13 v 3", Hard(13), 3, -2, S, H),
];

/// Take insurance at +3 or better.
pub const INSURANCE_AT: i32 = 3;

/// The deviation that applies to this hand, if any.
pub fn find_dev(cards: &[Card], up: &Card) -> Option<&'static Dev> {
    let (t, soft) = total(cards);
    let u = up.bj();
    DEVIATIONS.iter().find(|d| {
        d.up == u
            && match d.hand {
                Hard(h) => !soft && t == h && !(is_pair(cards) && basic(cards, up, true, true) == Act::Split),
                TenTen => is_pair(cards) && cards[0].bj() == 10,
            }
    })
}

/// The right play: basic strategy, changed by the count when `tc` is given.
pub fn best(cards: &[Card], up: &Card, tc: Option<i32>, can_double: bool, can_split: bool) -> Act {
    let base = basic(cards, up, can_double, can_split);
    let Some(tc) = tc else { return base };
    let Some(d) = find_dev(cards, up) else { return base };
    let want = if tc >= d.at { d.ge } else { d.lt };
    match want {
        Act::Double if !can_double => Act::Hit,
        Act::Split if !can_split => Act::Stand,
        a => a,
    }
}

/// Does the count change the play here? Used to pick drills that really need the count.
pub fn needs_count(cards: &[Card], up: &Card, tc: i32) -> bool {
    best(cards, up, Some(tc), true, true) != basic(cards, up, true, true)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Hand {
    pub cards: Vec<Card>,
    pub bet: i32,
    pub doubled: bool,
    pub from_split: bool,
    pub done: bool,
}

impl Hand {
    pub fn new(bet: i32) -> Self {
        Self { cards: vec![], bet, doubled: false, from_split: false, done: false }
    }
    pub fn total(&self) -> u8 {
        total(&self.cards).0
    }
    pub fn bust(&self) -> bool {
        self.total() > 21
    }
}

/// Dealer's play from `cards`: draws to 16, stands on every 17.
pub fn dealer_must_draw(cards: &[Card]) -> bool {
    total(cards).0 < 17
}

/// Net result of one player hand against the finished dealer hand, in chips.
pub fn settle(h: &Hand, dealer: &[Card]) -> i32 {
    let (pt, _) = total(&h.cards);
    let (dt, _) = total(dealer);
    let player_bj = is_blackjack(&h.cards) && !h.from_split;
    let dealer_bj = is_blackjack(dealer);
    if pt > 21 {
        return -h.bet;
    }
    if player_bj && !dealer_bj {
        return h.bet * 3 / 2;
    }
    if dealer_bj {
        return if player_bj { 0 } else { -h.bet };
    }
    if dt > 21 || pt > dt {
        h.bet
    } else if pt == dt {
        0
    } else {
        -h.bet
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(r: u8) -> Card {
        Card::new(r, 0)
    }
    fn hand(rs: &[u8]) -> Vec<Card> {
        rs.iter().map(|r| c(*r)).collect()
    }

    #[test]
    fn totals_and_softness() {
        assert_eq!(total(&hand(&[1, 6])), (17, true));
        assert_eq!(total(&hand(&[1, 6, 10])), (17, false));
        assert_eq!(total(&hand(&[1, 1, 9])), (21, true));
        assert_eq!(total(&hand(&[10, 6, 9])), (25, false));
        assert!(is_blackjack(&hand(&[1, 13])));
        assert!(!is_blackjack(&hand(&[5, 6, 10])));
    }

    #[test]
    fn basic_strategy_spot_checks() {
        let b = |h: &[u8], up: u8| basic(&hand(h), &c(up), true, true);
        assert_eq!(b(&[10, 6], 10), Act::Hit); // 16 v 10
        assert_eq!(b(&[10, 6], 6), Act::Stand);
        assert_eq!(b(&[5, 6], 6), Act::Double); // 11 v 6
        assert_eq!(b(&[5, 6], 1), Act::Hit); // 11 v A: hit with the dealer standing on soft 17
        assert_eq!(b(&[4, 5], 3), Act::Double); // 9 v 3
        assert_eq!(b(&[4, 5], 2), Act::Hit);
        assert_eq!(b(&[1, 7], 6), Act::Double); // soft 18
        assert_eq!(b(&[1, 7], 2), Act::Stand);
        assert_eq!(b(&[1, 7], 9), Act::Hit);
        assert_eq!(b(&[8, 8], 10), Act::Split);
        assert_eq!(b(&[1, 1], 10), Act::Split);
        assert_eq!(b(&[10, 13], 6), Act::Stand);
        assert_eq!(b(&[5, 5], 6), Act::Double); // never split fives
        assert_eq!(b(&[9, 9], 7), Act::Stand);
        assert_eq!(b(&[9, 9], 8), Act::Split);
        assert_eq!(b(&[4, 4], 5), Act::Split);
        assert_eq!(b(&[4, 4], 4), Act::Hit);
        assert_eq!(b(&[12, 2], 4), Act::Stand); // 12 v 4
        assert_eq!(b(&[12, 2], 3), Act::Hit);
    }

    #[test]
    fn unsplittable_aces_are_not_stood_on() {
        assert_eq!(basic(&hand(&[1, 1]), &c(10), true, false), Act::Hit);
        assert_eq!(basic(&hand(&[1, 1]), &c(5), true, false), Act::Double);
    }

    #[test]
    fn doubles_fall_back_when_not_allowed() {
        assert_eq!(basic(&hand(&[1, 7]), &c(5), false, false), Act::Stand);
        assert_eq!(basic(&hand(&[5, 6]), &c(6), false, false), Act::Hit);
        assert_eq!(basic(&hand(&[1, 4]), &c(5), false, false), Act::Hit);
    }

    #[test]
    fn deviations_follow_the_index() {
        let v = |h: &[u8], up: u8, tc: i32| best(&hand(h), &c(up), Some(tc), true, true);
        assert_eq!(v(&[10, 6], 10, 0), Act::Stand);
        assert_eq!(v(&[10, 6], 10, -1), Act::Hit);
        assert_eq!(v(&[10, 5], 10, 3), Act::Hit);
        assert_eq!(v(&[10, 5], 10, 4), Act::Stand);
        assert_eq!(v(&[5, 5], 10, 4), Act::Double);
        assert_eq!(v(&[5, 5], 10, 3), Act::Hit);
        assert_eq!(v(&[10, 13], 6, 4), Act::Split);
        assert_eq!(v(&[10, 13], 6, 3), Act::Stand);
        assert_eq!(v(&[5, 6], 1, 1), Act::Double);
        assert_eq!(v(&[5, 6], 1, 0), Act::Hit);
        assert_eq!(v(&[10, 3], 2, -1), Act::Stand);
        assert_eq!(v(&[10, 3], 2, -2), Act::Hit);
        assert_eq!(v(&[12, 2], 4, 0), Act::Stand);
        assert_eq!(v(&[12, 2], 4, -1), Act::Hit);
        assert_eq!(v(&[12, 2], 2, 3), Act::Stand);
        assert_eq!(v(&[12, 2], 2, 2), Act::Hit);
    }

    #[test]
    fn deviation_that_cannot_double_hits() {
        assert_eq!(best(&hand(&[5, 3, 2]), &c(10), Some(5), false, false), Act::Hit);
    }

    #[test]
    fn a_pair_of_sixes_still_splits_not_stands() {
        // 6,6 v 4 is basic split; the 12 v 4 index must not turn it into a hit.
        assert_eq!(best(&hand(&[6, 6]), &c(4), Some(-3), true, true), Act::Split);
    }

    #[test]
    fn needs_count_finds_real_deviations() {
        assert!(needs_count(&hand(&[10, 6]), &c(10), 0));
        assert!(!needs_count(&hand(&[10, 8]), &c(10), 5));
    }

    #[test]
    fn settlement() {
        let mut h = Hand::new(10);
        h.cards = hand(&[1, 13]);
        assert_eq!(settle(&h, &hand(&[10, 9])), 15);
        assert_eq!(settle(&h, &hand(&[1, 13])), 0);
        h.cards = hand(&[10, 9]);
        assert_eq!(settle(&h, &hand(&[10, 8])), 10);
        assert_eq!(settle(&h, &hand(&[10, 9])), 0);
        assert_eq!(settle(&h, &hand(&[10, 6, 10])), 10);
        h.cards = hand(&[10, 6, 10]);
        assert_eq!(settle(&h, &hand(&[10, 6, 10])), -10);
        h.cards = hand(&[1, 13]);
        h.from_split = true;
        assert_eq!(settle(&h, &hand(&[10, 9])), 10);
    }
}
