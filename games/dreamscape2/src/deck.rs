//! The deck: the cards you built before the run. A hand of five is drawn;
//! a used card goes to the discard, is shuffled back after a beat, and the
//! empty slot draws a replacement. Pure: `dt` in, ids out. A card id is a
//! booklet index; ids from [`TOOL_BASE`] up are run-only tool cards.

use crate::rng::Rng;
use crate::run::{Ability, ALL_ABILITIES};
use serde::{Deserialize, Serialize};

pub const DECK_MIN: usize = 3;
pub const DECK_MAX: usize = 12;
pub const HAND_SIZE: usize = 5;
pub const DRAW_DELAY: f32 = 0.35;
pub const SHUFFLE_DELAY: f32 = 0.30;
pub const TOOL_BASE: u32 = u32::MAX - 64;

pub fn tool_id(a: Ability) -> u32 {
    TOOL_BASE + ALL_ABILITIES.iter().position(|x| *x == a).unwrap_or(0) as u32
}
pub fn tool_ability(id: u32) -> Option<Ability> {
    if id >= TOOL_BASE {
        ALL_ABILITIES.get((id - TOOL_BASE) as usize).copied()
    } else {
        None
    }
}
pub fn is_tool(id: u32) -> bool {
    id >= TOOL_BASE
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeckEvent {
    Drawn { slot: usize, card: u32 },
    Played { slot: usize, card: u32 },
    Shuffled { card: u32 },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Deck {
    draw: Vec<u32>,
    hand: Vec<Option<u32>>,
    discard: Vec<(u32, f32)>,
    waiting: Vec<(usize, f32)>,
    cooldowns: Vec<(u32, f32)>,
    rng_state: u64,
    #[serde(skip)]
    events: Vec<DeckEvent>,
}

impl Deck {
    /// A shuffled deck of these cards (repeats dropped).
    pub fn new(cards: &[u32], seed: u64) -> Deck {
        let mut unique: Vec<u32> = vec![];
        for &c in cards {
            if !unique.contains(&c) {
                unique.push(c);
            }
        }
        let mut rng = Rng::new(seed ^ 0xDEC0_DEC0);
        rng.shuffle(&mut unique);
        Deck { cooldowns: unique.iter().map(|&c| (c, 0.0)).collect(), draw: unique, hand: vec![], discard: vec![], waiting: vec![], rng_state: rng_next(seed), events: vec![] }
    }

    fn rng(&mut self) -> Rng {
        let r = Rng::new(self.rng_state);
        self.rng_state = rng_next(self.rng_state);
        r
    }

    pub fn draw_to_fill(&mut self, size: usize) {
        self.hand.resize(size, None);
        for slot in 0..self.hand.len() {
            if self.hand[slot].is_none() && !self.waiting.iter().any(|w| w.0 == slot) {
                self.draw_into(slot);
            }
        }
    }

    fn draw_into(&mut self, slot: usize) -> bool {
        match self.draw.pop() {
            Some(card) => {
                self.hand[slot] = Some(card);
                self.events.push(DeckEvent::Drawn { slot, card });
                true
            }
            None => false,
        }
    }

    /// Use the card in `slot`: it goes to the discard carrying `cooldown`.
    pub fn play(&mut self, slot: usize, cooldown: f32) -> Option<u32> {
        let card = self.hand.get_mut(slot)?.take()?;
        if let Some(c) = self.cooldowns.iter_mut().find(|c| c.0 == card) {
            c.1 = cooldown.max(0.0);
        }
        self.discard.push((card, SHUFFLE_DELAY));
        self.waiting.push((slot, DRAW_DELAY));
        self.events.push(DeckEvent::Played { slot, card });
        Some(card)
    }

    /// Every card in hand goes back into the pile, the pile is shuffled, and every slot draws.
    pub fn mulligan(&mut self) {
        for slot in 0..self.hand.len() {
            if let Some(card) = self.hand[slot].take() {
                self.draw.push(card);
            }
        }
        let mut r = self.rng();
        r.shuffle(&mut self.draw);
        for slot in 0..self.hand.len() {
            if self.hand[slot].is_none() && self.draw_into(slot) {
                self.waiting.retain(|w| w.0 != slot);
            }
        }
    }

    /// Slip a run-only card into the pile.
    pub fn insert_shuffled(&mut self, id: u32) {
        if self.all_cards().contains(&id) {
            return;
        }
        self.cooldowns.push((id, 0.0));
        let mut r = self.rng();
        let at = r.below(self.draw.len() + 1);
        self.draw.insert(at, id);
    }

    pub fn tick(&mut self, dt: f32) {
        for c in self.cooldowns.iter_mut() {
            c.1 = (c.1 - dt).max(0.0);
        }
        let mut back = vec![];
        for d in self.discard.iter_mut() {
            d.1 -= dt;
            if d.1 <= 0.0 {
                back.push(d.0);
            }
        }
        self.discard.retain(|d| d.1 > 0.0);
        for card in back {
            let mut r = self.rng();
            let at = r.below(self.draw.len() + 1);
            self.draw.insert(at, card);
            self.events.push(DeckEvent::Shuffled { card });
        }
        for w in self.waiting.iter_mut() {
            w.1 -= dt;
        }
        let ready: Vec<usize> = self.waiting.iter().filter(|w| w.1 <= 0.0).map(|w| w.0).collect();
        for slot in ready {
            if self.draw_into(slot) {
                self.waiting.retain(|w| w.0 != slot);
            }
        }
    }

    pub fn events(&mut self) -> Vec<DeckEvent> {
        std::mem::take(&mut self.events)
    }
    pub fn hand(&self) -> &[Option<u32>] {
        &self.hand
    }
    pub fn draw_len(&self) -> usize {
        self.draw.len()
    }
    pub fn discard_len(&self) -> usize {
        self.discard.len()
    }
    pub fn cooldown(&self, card: u32) -> f32 {
        self.cooldowns.iter().find(|c| c.0 == card).map_or(0.0, |c| c.1)
    }
    pub fn all_cards(&self) -> Vec<u32> {
        let mut v: Vec<u32> = self.draw.clone();
        v.extend(self.hand.iter().flatten());
        v.extend(self.discard.iter().map(|d| d.0));
        v
    }
    pub fn total(&self) -> usize {
        self.all_cards().len()
    }
}

fn rng_next(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Drop ids that are no longer owned.
pub fn clean(saved: &[u32], owned: impl Fn(u32) -> bool) -> Vec<u32> {
    let mut out: Vec<u32> = vec![];
    for &c in saved {
        if owned(c) && !out.contains(&c) {
            out.push(c);
        }
        if out.len() >= DECK_MAX {
            break;
        }
    }
    out
}

/// Add or remove a card; false if the deck is full.
pub fn toggle(deck: &mut Vec<u32>, card: u32) -> bool {
    if let Some(i) = deck.iter().position(|c| *c == card) {
        deck.remove(i);
        true
    } else if deck.len() < DECK_MAX {
        deck.push(card);
        true
    } else {
        false
    }
}

/// How many cards a deck needs given what is owned (a small booklet plays whole).
pub fn needed(owned: usize) -> usize {
    DECK_MIN.min(owned)
}
pub fn valid(len: usize, owned: usize) -> bool {
    len >= needed(owned) && len <= DECK_MAX
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hand_fills_and_a_played_card_comes_back_through_the_pile() {
        let mut d = Deck::new(&[1, 2, 3, 4, 5, 6, 7], 9);
        d.draw_to_fill(HAND_SIZE);
        assert_eq!(d.hand().iter().flatten().count(), 5);
        assert_eq!(d.draw_len(), 2);
        let c = d.play(2, 3.0).unwrap();
        assert_eq!(d.hand()[2], None);
        d.tick(0.4);
        assert!(d.hand()[2].is_some(), "the slot draws again");
        assert_eq!(d.cooldown(c), 2.6_f32.max(d.cooldown(c)).min(3.0));
        d.tick(0.5);
        assert!(d.all_cards().contains(&c), "the used card is back in the deck");
        assert_eq!(d.total(), 7);
    }

    #[test]
    fn a_small_deck_leaves_slots_empty_and_can_redraw_the_same_card() {
        let mut d = Deck::new(&[10, 11, 12], 1);
        d.draw_to_fill(HAND_SIZE);
        assert_eq!(d.hand().iter().flatten().count(), 3);
        d.play(0, 0.0);
        d.tick(2.0);
        assert_eq!(d.total(), 3);
        assert_eq!(d.hand().iter().flatten().count(), 3);
    }

    #[test]
    fn mulligan_keeps_every_card() {
        let mut d = Deck::new(&[1, 2, 3, 4, 5, 6, 7, 8], 4);
        d.draw_to_fill(HAND_SIZE);
        d.mulligan();
        assert_eq!(d.total(), 8);
        assert_eq!(d.hand().iter().flatten().count(), 5);
    }

    #[test]
    fn tools_and_toggling() {
        for a in ALL_ABILITIES {
            assert_eq!(tool_ability(tool_id(a)), Some(a));
        }
        let mut deck = vec![];
        for i in 0..DECK_MAX as u32 {
            assert!(toggle(&mut deck, i));
        }
        assert!(!toggle(&mut deck, 99));
        assert!(toggle(&mut deck, 3));
        assert_eq!(deck.len(), DECK_MAX - 1);
        assert!(valid(3, 40) && !valid(2, 40) && valid(1, 1));
    }
}
