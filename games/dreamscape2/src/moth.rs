//! The moth's room: a shelf of picks for sale, paid from dust earned this run.
use crate::run::{Pick, Rarity, Run};
use crate::rng::Rng;

pub const STOCK: usize = 4;
pub const SHOP_EVERY: u32 = 3;
pub const REROLL_BASE: i32 = 4;

pub fn price(p: &Pick, special: bool) -> i32 {
    let base = match p.rarity() {
        Rarity::Common => 8,
        Rarity::Rare => 16,
        Rarity::Mythic => 26,
    };
    let base = if matches!(p, Pick::Cursed(..)) { base / 2 } else { base };
    if special { (base * 6 / 10).max(1) } else { base }
}

/// Opens after every third depth and after any beaten nightmare.
pub fn due(depth: u32, after_nightmare: bool) -> bool {
    after_nightmare || (depth > 0 && depth % SHOP_EVERY == 0)
}

pub fn roll_stock(run: &Run, seed: u64) -> Vec<(Pick, i32)> {
    let mut r = Rng::new(seed ^ 0x0007_0B0C);
    let mut v = run.roll_picks(&mut r, false);
    v.retain(|p| !matches!(p, Pick::Pact(_)));
    v.truncate(STOCK);
    let special = if v.is_empty() { 0 } else { r.below(v.len()) };
    v.into_iter().enumerate().map(|(i, p)| { let c = price(&p, i == special); (p, c) }).collect()
}

pub fn reroll_cost(done: u32) -> i32 {
    REROLL_BASE + 2 * done as i32
}

pub const LINES: [&str; 4] = [
    "psst. everything here costs dust.",
    "i keep what you forget.",
    "take your time. the dream will wait.",
    "that one hums when you look at it.",
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stock_and_prices_are_sane() {
        let run = Run::new(7, false, 0, false, vec![]);
        let s = roll_stock(&run, 99);
        assert!(!s.is_empty() && s.len() <= STOCK);
        assert!(s.iter().all(|(_, c)| *c >= 1));
        assert!(due(3, false) && due(1, true) && !due(2, false) && !due(0, false));
        assert!(reroll_cost(2) > reroll_cost(0));
    }
}
