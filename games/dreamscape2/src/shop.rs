//! The Lucid Store's spending, on the save: relic pulls, lottery pulls, the
//! daily fortune, ticket scratching and equipping. Pure functions on
//! `SaveFile` so they are tested without a window.

use crate::dream::Theme;
use crate::meta::*;
use crate::relics::{self, Relic};
use crate::retention::{self, PrizeKind};
use crate::rng::Rng;

pub const RELIC_PULL_COST: i32 = 60;
pub const MAX_RELICS: usize = 120;

/// The day number since the epoch, from a `YYYY-MM-DD` string.
pub fn day_number(date: &str) -> u64 {
    let p: Vec<i64> = date.split('-').filter_map(|x| x.parse().ok()).collect();
    if p.len() != 3 {
        return 0;
    }
    let (y, m, d) = (p[0] - if p[1] <= 2 { 1 } else { 0 }, p[1], p[2]);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    (era * 146097 + doe - 719468).max(0) as u64
}

pub struct Outcome {
    pub text: String,
    pub sub: String,
    pub rarity: CardRarityOrRelic,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CardRarityOrRelic {
    Card(CardRarity),
    Relic(relics::RelicRarity),
    Plain,
}

impl SaveFile {
    fn nonce(&self, salt: u64) -> u64 {
        relics::mix(self.booklet.runs as u64 * 0x9E37 + self.relic_state.total_pulls as u64 * 31 + self.lottery.pulls as u64 * 131 + self.tickets.scratched as u64 * 7 + self.booklet.dust as u64, salt)
    }

    pub fn featured_relic(&self, date: &str) -> Theme {
        relics::featured_theme(day_number(date))
    }
    pub fn featured_card(&self, date: &str) -> Theme {
        retention::featured_theme(day_number(date))
    }

    /// Spend dust on one relic pull. Returns the index of the new relic.
    pub fn pull_relic(&mut self, date: &str, salt: u64) -> Result<usize, &'static str> {
        if self.booklet.dust < RELIC_PULL_COST {
            return Err("not enough dust");
        }
        if self.relics.len() >= MAX_RELICS {
            return Err("the case is full");
        }
        self.booklet.dust -= RELIC_PULL_COST;
        let seed = self.nonce(salt ^ 0x4E11C);
        let featured = Some(self.featured_relic(date));
        let p = relics::pull(&mut self.relic_state, seed, featured);
        let id = self.relics.iter().map(|r| r.id + 1).max().unwrap_or(1);
        let taken: Vec<String> = self.relics.iter().map(|r| r.name.clone()).collect();
        let relic = relics::make_relic(id, &p, seed, &taken);
        self.relics.push(relic);
        self.booklet.purchases += 1;
        Ok(self.relics.len() - 1)
    }

    pub fn equip(&mut self, id: u32) {
        self.equipped = if self.equipped == Some(id) { None } else { Some(id) };
    }

    pub fn equipped_relic(&self) -> Option<&Relic> {
        let id = self.equipped?;
        self.relics.iter().find(|r| r.id == id)
    }

    /// Scrap a relic for a share of its pull price (never the one you carry).
    pub fn scrap_relic(&mut self, id: u32) -> Result<i32, &'static str> {
        if self.equipped == Some(id) {
            return Err("you are carrying it");
        }
        let i = self.relics.iter().position(|r| r.id == id).ok_or("no such relic")?;
        let r = self.relics.remove(i);
        let dust = 10 + r.rarity as i32 * 15;
        self.booklet.dust += dust;
        Ok(dust)
    }

    /// Spend dust on one card pull from the lottery.
    pub fn pull_card(&mut self, date: &str, salt: u64) -> Result<usize, &'static str> {
        if self.booklet.dust < retention::PULL_COST {
            return Err("not enough dust");
        }
        if self.booklet.cards.len() >= 100 {
            return Err("the booklet is full");
        }
        self.booklet.dust -= retention::PULL_COST;
        let seed = self.nonce(salt ^ 0x107);
        let featured = Some(self.featured_card(date));
        let p = retention::pull(&mut self.lottery, seed, featured, 0.0);
        let card = retention::card_for_pull(&p, seed);
        self.booklet.cards.push(card);
        self.booklet.purchases += 1;
        Ok(self.booklet.cards.len() - 1)
    }

    pub fn redeem_spark(&mut self, theme: Theme) -> Result<usize, &'static str> {
        if self.booklet.cards.len() >= 100 {
            return Err("the booklet is full");
        }
        let p = retention::redeem_spark_pick(&mut self.lottery, theme).ok_or("not enough sparks")?;
        let seed = self.nonce(0x5BA2);
        self.booklet.cards.push(retention::card_for_pull(&p, seed));
        Ok(self.booklet.cards.len() - 1)
    }

    /// The free pull of the day.
    pub fn claim_fortune(&mut self, date: &str) -> Result<usize, &'static str> {
        if self.booklet.cards.len() >= 100 {
            return Err("the booklet is full");
        }
        let day = day_number(date);
        let seed = self.nonce(day ^ 0xF027);
        let featured = Some(self.featured_card(date));
        let lot = self.lottery.clone();
        let p = self.fortune.claim(&lot, day, seed, featured).ok_or("come back tomorrow")?;
        self.booklet.cards.push(retention::card_for_pull(&p, seed));
        Ok(self.booklet.cards.len() - 1)
    }

    fn cosmetics_left(&self) -> Vec<&'static str> {
        STORE.iter().filter(|i| !i.perk && !self.booklet.cosmetics.iter().any(|c| c == i.id)).map(|i| i.id).collect()
    }

    /// Scratch one ticket.
    pub fn scratch_ticket(&mut self, date: &str, salt: u64) -> Result<Outcome, &'static str> {
        let left = self.cosmetics_left();
        let seed = self.nonce(salt ^ 0x71C);
        let prize = retention::scratch(&mut self.tickets, seed, !left.is_empty()).ok_or("no tickets")?;
        let mut out = Outcome { text: prize.label(), sub: String::new(), rarity: CardRarityOrRelic::Plain };
        match prize {
            PrizeKind::Dust(n) => self.booklet.dust += n,
            PrizeKind::Pull => {
                let seed2 = relics::mix(seed, 9);
                let featured = Some(self.featured_card(date));
                let p = retention::pull(&mut self.lottery, seed2, featured, 0.0);
                if self.booklet.cards.len() < 100 {
                    self.booklet.cards.push(retention::card_for_pull(&p, seed2));
                }
                out.sub = format!("a {} dream card", p.rarity.name());
                out.rarity = CardRarityOrRelic::Card(p.rarity);
            }
            PrizeKind::Cosmetic => {
                let mut r = Rng::new(seed);
                if !left.is_empty() {
                    let id = *r.pick(&left);
                    self.booklet.cosmetics.push(id.to_string());
                    out.sub = id.replace('_', " ");
                }
            }
            PrizeKind::Hint => self.lottery.sparks += 3,
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rich() -> SaveFile {
        let mut s = SaveFile::default();
        s.booklet.dust = 10_000;
        s
    }

    #[test]
    fn day_numbers_count_from_the_epoch() {
        assert_eq!(day_number("1970-01-01"), 0);
        assert_eq!(day_number("1970-01-02"), 1);
        assert_eq!(day_number("2000-03-01"), 11017);
        assert_eq!(day_number("nonsense"), 0);
    }

    #[test]
    fn relic_pulls_cost_dust_make_unique_relics_and_hit_pity() {
        let mut s = rich();
        let mut mythics = 0;
        let mut since = 0;
        for i in 0..80 {
            let idx = s.pull_relic("2026-12-06", i).unwrap();
            if s.relics[idx].rarity == relics::RelicRarity::Mythic {
                mythics += 1;
                since = 0;
            } else {
                since += 1;
            }
            assert!(since < relics::HARD_PITY);
        }
        assert!(mythics >= 3);
        assert_eq!(s.booklet.dust, 10_000 - 80 * RELIC_PULL_COST);
        let mut names: Vec<_> = s.relics.iter().map(|r| r.name.clone()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 80, "no two relics share a name");
        let mut poor = SaveFile::default();
        assert!(poor.pull_relic("2026-12-06", 0).is_err());
    }

    #[test]
    fn equipping_toggles_and_a_carried_relic_cannot_be_scrapped() {
        let mut s = rich();
        s.pull_relic("2026-12-06", 1).unwrap();
        let id = s.relics[0].id;
        s.equip(id);
        assert_eq!(s.equipped_relic().unwrap().id, id);
        assert!(s.scrap_relic(id).is_err());
        s.equip(id);
        assert!(s.equipped_relic().is_none());
        let before = s.booklet.dust;
        assert!(s.scrap_relic(id).unwrap() > 0);
        assert!(s.booklet.dust > before && s.relics.is_empty());
    }

    #[test]
    fn card_pulls_fortune_sparks_and_tickets_all_work() {
        let mut s = rich();
        for i in 0..32 {
            s.pull_card("2026-12-06", i).unwrap();
        }
        assert!(s.lottery.sparks >= 30);
        assert!(s.redeem_spark(Theme::Garden).is_ok());
        assert_eq!(s.booklet.cards.last().unwrap().theme, Theme::Garden);
        let n = s.booklet.cards.len();
        s.claim_fortune("2026-12-06").unwrap();
        assert!(s.claim_fortune("2026-12-06").is_err());
        assert_eq!(s.booklet.cards.len(), n + 1);
        s.tickets.earn(10);
        let dust = s.booklet.dust;
        for i in 0..10 {
            let o = s.scratch_ticket("2026-12-06", i).unwrap();
            assert!(!o.text.is_empty());
        }
        assert_eq!(s.tickets.tickets, 0);
        assert!(s.booklet.dust >= dust);
        assert!(s.scratch_ticket("2026-12-06", 1).is_err());
    }
}
