//! EZ Baccarat with the Dragon 7 and Panda 8 side bets, and the side-bet counts that beat them.
//!
//! The tags were derived from exact enumeration of the effect of removing each rank from an
//! eight-deck shoe, rounded to small integers that sum to zero over a deck.

use serde::{Deserialize, Serialize};

use crate::cards::{Card, Shoe};

pub fn total(cards: &[Card]) -> u8 {
    cards.iter().map(|c| c.bac()).sum::<u8>() % 10
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Out {
    Player,
    Banker,
    Tie,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Round {
    pub player: Vec<Card>,
    pub banker: Vec<Card>,
    pub out: Out,
    /// Banker won with a three-card 7: the Dragon 7 pays, the banker bet pushes.
    pub dragon7: bool,
    /// Player won with a three-card 8: the Panda 8 pays.
    pub panda8: bool,
}

impl Round {
    pub fn player_total(&self) -> u8 {
        total(&self.player)
    }
    pub fn banker_total(&self) -> u8 {
        total(&self.banker)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Bet {
    Player,
    Banker,
    Dragon7,
    Panda8,
}

impl Bet {
    pub fn name(&self) -> &'static str {
        match self {
            Bet::Player => "PLAYER",
            Bet::Banker => "BANKER",
            Bet::Dragon7 => "DRAGON 7",
            Bet::Panda8 => "PANDA 8",
        }
    }
    pub fn pays(&self) -> &'static str {
        match self {
            Bet::Player => "1 TO 1",
            Bet::Banker => "1 TO 1 (PUSH ON 3-CARD 7)",
            Bet::Dragon7 => "40 TO 1",
            Bet::Panda8 => "25 TO 1",
        }
    }
}

/// Net chips for a stake of `stake` on `bet`.
pub fn settle(bet: Bet, stake: i32, r: &Round) -> i32 {
    match bet {
        Bet::Player => match r.out {
            Out::Player => stake,
            Out::Banker => -stake,
            Out::Tie => 0,
        },
        Bet::Banker => match r.out {
            Out::Banker if r.dragon7 => 0,
            Out::Banker => stake,
            Out::Player => -stake,
            Out::Tie => 0,
        },
        Bet::Dragon7 => {
            if r.dragon7 {
                stake * 40
            } else {
                -stake
            }
        }
        Bet::Panda8 => {
            if r.panda8 {
                stake * 25
            } else {
                -stake
            }
        }
    }
}

/// Deals one coup from the shoe by the standard tableau.
pub fn play(shoe: &mut Shoe) -> Round {
    let mut p = vec![shoe.draw()];
    let mut b = vec![shoe.draw()];
    p.push(shoe.draw());
    b.push(shoe.draw());
    let (pt, bt) = (total(&p), total(&b));
    let natural = pt >= 8 || bt >= 8;
    let mut p3: Option<u8> = None;
    if !natural {
        if pt <= 5 {
            let c = shoe.draw();
            p3 = Some(c.bac());
            p.push(c);
        }
        let draw = match p3 {
            None => bt <= 5,
            Some(x) => match bt {
                0..=2 => true,
                3 => x != 8,
                4 => (2..=7).contains(&x),
                5 => (4..=7).contains(&x),
                6 => (6..=7).contains(&x),
                _ => false,
            },
        };
        if draw {
            b.push(shoe.draw());
        }
    }
    let (pt, bt) = (total(&p), total(&b));
    let out = if pt > bt {
        Out::Player
    } else if bt > pt {
        Out::Banker
    } else {
        Out::Tie
    };
    let dragon7 = out == Out::Banker && b.len() == 3 && bt == 7;
    let panda8 = out == Out::Player && p.len() == 3 && pt == 8;
    Round { player: p, banker: b, out, dragon7, panda8 }
}

/// Dragon 7 count: 8s and 9s are good to see go, 4 through 7 are bad. Balanced.
pub fn d7_tag(rank: u8) -> i32 {
    match rank {
        8 | 9 => 2,
        4..=7 => -1,
        _ => 0,
    }
}

/// Panda 8 count. Balanced.
pub fn p8_tag(rank: u8) -> i32 {
    match rank {
        9 => 2,
        1 | 2 => 1,
        3..=5 | 8 => -1,
        _ => 0,
    }
}

/// Side-bet true count: running count over decks left.
pub fn side_tc(rc: i32, decks_left: f32) -> f32 {
    rc as f32 / decks_left.max(0.5)
}

/// The count at which each side bet turns positive (from the exact enumeration).
pub const D7_AT: f32 = 4.0;
pub const P8_AT: f32 = 6.0;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::Rng;

    fn c(r: u8) -> Card {
        Card::new(r, 0)
    }

    #[test]
    fn totals_drop_tens() {
        assert_eq!(total(&[c(10), c(13)]), 0);
        assert_eq!(total(&[c(9), c(8)]), 7);
        assert_eq!(total(&[c(1), c(5), c(3)]), 9);
    }

    #[test]
    fn tags_are_balanced_over_a_deck() {
        let d: Vec<Card> = crate::cards::deck();
        assert_eq!(d.iter().map(|x| d7_tag(x.rank)).sum::<i32>(), 0);
        assert_eq!(d.iter().map(|x| p8_tag(x.rank)).sum::<i32>(), 0);
    }

    #[test]
    fn rates_match_the_published_game() {
        let mut rng = Rng::new(11);
        let (mut n, mut d7, mut p8, mut banker, mut player) = (0u32, 0u32, 0u32, 0u32, 0u32);
        for _ in 0..4000 {
            let mut shoe = Shoe::new(8, 0.8, &mut rng);
            while !shoe.needs_shuffle() {
                let r = play(&mut shoe);
                n += 1;
                d7 += r.dragon7 as u32;
                p8 += r.panda8 as u32;
                banker += (r.out == Out::Banker) as u32;
                player += (r.out == Out::Player) as u32;
            }
        }
        let f = |x: u32| x as f32 / n as f32;
        assert!((f(d7) - 0.0225).abs() < 0.002, "d7 {}", f(d7));
        assert!((f(p8) - 0.0345).abs() < 0.003, "p8 {}", f(p8));
        assert!((f(banker) - 0.4586).abs() < 0.005, "banker {}", f(banker));
        assert!((f(player) - 0.4462).abs() < 0.005, "player {}", f(player));
    }

    #[test]
    fn settlement() {
        let r = Round { player: vec![c(2), c(3)], banker: vec![c(4), c(1), c(2)], out: Out::Banker, dragon7: true, panda8: false };
        assert_eq!(settle(Bet::Banker, 10, &r), 0);
        assert_eq!(settle(Bet::Dragon7, 5, &r), 200);
        assert_eq!(settle(Bet::Player, 10, &r), -10);
        assert_eq!(settle(Bet::Panda8, 2, &r), -2);
    }
}
