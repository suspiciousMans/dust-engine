//! The school: eleven rooms, each with its tasks. A task is one drill or table with a pass mark.

use crate::cards::System;
use crate::drills::{CountMode, TcKind};
use crate::table::{BaccCfg, TableCfg};

#[derive(Clone, Debug)]
pub enum Kind {
    Flash { sys: System, n: usize, limit: f32 },
    Count { sys: System, mode: CountMode, trials: u32, n: usize, cps: f32 },
    Tc { kind: TcKind, n: u32 },
    Strat { devs: bool, n: u32 },
    Ramp { n: u32 },
    Floor { tables: usize, steps: u32, trials: u32, per_step: f32 },
    Table(TableCfg),
    Bacc(BaccCfg),
}

#[derive(Clone, Debug)]
pub struct Task {
    pub id: &'static str,
    pub room: usize,
    pub title: &'static str,
    pub blurb: &'static str,
    pub kind: Kind,
    /// Accuracy needed to pass (one star).
    pub pass: f32,
    /// Accuracy for the third star.
    pub gold: f32,
    pub optional: bool,
}

#[derive(Clone, Debug)]
pub struct Room {
    pub id: &'static str,
    pub name: &'static str,
    pub line: &'static str,
}

pub fn rooms() -> Vec<Room> {
    vec![
        Room { id: "flash", name: "THE FLASH ROOM", line: "Every card has a tag. Learn them until you stop translating." },
        Room { id: "deck", name: "ONE DECK", line: "Add the tags as they fall. A whole deck sums to zero." },
        Room { id: "basic", name: "THE BLUE TABLE", line: "Before you count, play right. Basic strategy, cold." },
        Room { id: "north", name: "TRUE NORTH", line: "A count means nothing until you divide by what is left." },
        Room { id: "spread", name: "THE SPREAD", line: "Counting is worth nothing if you bet the same every hand." },
        Room { id: "index", name: "THE INDEX", line: "The count changes the play. Seventeen plays, and insurance." },
        Room { id: "floor", name: "THE FLOOR", line: "Do not sit in a cold shoe. Count from behind the rail." },
        Room { id: "heat", name: "THE HEAT", line: "They are watching the bets. Look like money that will lose." },
        Room { id: "beyond", name: "BEYOND HI-LO", line: "Other systems trade speed for accuracy. Wren wants Omega." },
        Room { id: "dragon", name: "THE DRAGON ROOM", line: "Baccarat is not about the road. It is about what has left the shoe." },
        Room { id: "heron", name: "THE HERON", line: "The last shoe. Count the whole thing." },
    ]
}

fn t(id: &'static str, room: usize, title: &'static str, blurb: &'static str, kind: Kind, pass: f32, gold: f32) -> Task {
    Task { id, room, title, blurb, kind, pass, gold, optional: false }
}

fn opt(mut task: Task) -> Task {
    task.optional = true;
    task
}

pub fn tasks() -> Vec<Task> {
    use CountMode::*;
    use Kind::*;
    let base = TableCfg::default();
    vec![
        // 0: the flash room
        t("flash_pips", 0, "Pips and Faces", "Twenty cards, no clock. Left is minus one, down is zero, right is plus one.", Flash { sys: System::HiLo, n: 20, limit: 0.0 }, 0.85, 0.98),
        t("flash_quick", 0, "Quick Hands", "Forty cards in forty-five seconds.", Flash { sys: System::HiLo, n: 40, limit: 45.0 }, 0.9, 0.98),
        t("flash_deck", 0, "A Full Deck", "All fifty-two in forty seconds. Odile did it in twenty-six.", Flash { sys: System::HiLo, n: 52, limit: 40.0 }, 0.94, 1.0),
        // 1: one deck
        t("count_single", 1, "Single File", "Cards fall one at a time. Keep the running count and say it at the end.", Count { sys: System::HiLo, mode: Single, trials: 4, n: 16, cps: 1.2 }, 0.75, 1.0),
        t("count_pairs", 1, "Pairs", "Two at a time. Plus one and minus one cancel: do not add them, see them.", Count { sys: System::HiLo, mode: Pairs, trials: 4, n: 24, cps: 1.6 }, 0.75, 1.0),
        t("deck_zero", 1, "Deck Zero", "A whole deck with one card missing. A full deck ends on zero, so what you end on names what is gone.", Count { sys: System::HiLo, mode: DeckZero, trials: 3, n: 51, cps: 2.2 }, 0.66, 1.0),
        t("deck_zero_fast", 1, "Deck Zero, Fast", "The same, at the speed a dealer actually deals.", Count { sys: System::HiLo, mode: DeckZero, trials: 4, n: 51, cps: 3.2 }, 0.75, 1.0),
        // 2: the blue table
        t("strat_chart", 2, "The Chart", "A hand and the dealer's card. Hit, stand, double or split.", Strat { devs: false, n: 20 }, 0.85, 1.0),
        t("strat_long", 2, "The Chart, Long", "Forty hands. The chart should be in your hands, not your head.", Strat { devs: false, n: 40 }, 0.92, 1.0),
        t("coached_table", 2, "Coached Table", "Real hands from a real shoe. The coach says what is right and you may still be wrong.", Table(TableCfg { hands: 16, coach: true, ..base.clone() }), 0.8, 0.95),
        t("cold_table", 2, "Cold Table", "No coach. Twenty-four hands.", Table(TableCfg { hands: 24, ..base.clone() }), 0.9, 0.98),
        // 3: true north
        t("tc_decks", 3, "Decks Left", "Read the discard tray and say how many decks remain, to the half.", Tc { kind: TcKind::DecksLeft, n: 10 }, 0.8, 1.0),
        t("tc_divide", 3, "Divide", "A running count and the decks left. Say the true count.", Tc { kind: TcKind::Divide, n: 12 }, 0.8, 1.0),
        t("count_shoe", 3, "A Shoe, Dealt", "Hands go round a two-deck shoe. Give the running count, then the true count.", Count { sys: System::HiLo, mode: Shoe, trials: 3, n: 52, cps: 3.0 }, 0.67, 1.0),
        t("tc_table", 3, "Mid-Shoe", "You sit down behind a shoe already in progress. Count what you watched, then play.", Table(TableCfg { prime: 60, prime_bias: 0.5, hands: 12, checks: 3, tc_checks: true, ..base.clone() }), 0.75, 0.95),
        // 4: the spread
        t("ramp_quiz", 4, "The Ramp", "A true count and a bet. One unit when it is cold, eight when it is hot.", Ramp { n: 15 }, 0.85, 1.0),
        t("spread_coached", 4, "Spread, Counted", "The count is on the felt. Bet the ramp and play right.", Table(TableCfg { prime: 70, prime_bias: 0.55, hands: 16, show_count: true, bet_score: true, coach: true, ..base.clone() }), 0.8, 0.95),
        t("spread_cold", 4, "Spread, Cold", "The count is in your head. Bet it.", Table(TableCfg { prime: 70, prime_bias: 0.55, hands: 24, bet_score: true, checks: 3, ..base.clone() }), 0.8, 0.95),
        // 5: the index
        t("index_drill", 5, "Insurance and Index", "A hand, a card, and a true count. The chart changes.", Strat { devs: true, n: 20 }, 0.8, 1.0),
        t("index_long", 5, "Index, Long", "Forty. Sixteen against ten stands at zero. Learn the rest.", Strat { devs: true, n: 40 }, 0.9, 1.0),
        t("index_table", 5, "Index at the Table", "Bet the ramp, play the index, and say the count when asked.", Table(TableCfg { prime: 60, prime_bias: 0.5, hands: 24, devs: true, bet_score: true, checks: 3, tc_checks: true, ..base.clone() }), 0.85, 0.95),
        // 6: the floor
        t("floor_two", 6, "Two Tables", "Watch two tables deal. Which is hotter?", Floor { tables: 2, steps: 8, trials: 3, per_step: 2.6 }, 0.67, 1.0),
        t("floor_three", 6, "Three Tables", "Three shoes, one head.", Floor { tables: 3, steps: 12, trials: 3, per_step: 2.4 }, 0.67, 1.0),
        t("floor_four", 6, "Four Tables", "The whole pit. Do not sit until you know.", Floor { tables: 4, steps: 16, trials: 3, per_step: 2.2 }, 0.67, 1.0),
        // 7: the heat
        t("heat_low", 7, "Cold Cover", "The pit boss watches your bets. Keep the heat under the line and bet the ramp.", Table(TableCfg { prime: 50, prime_bias: 0.5, hands: 30, heat: true, show_count: true, bet_score: true, ..base.clone() }), 0.7, 0.9),
        t("heat_hard", 7, "Hot Table", "Count in your head, spread with care, tip when it burns.", Table(TableCfg { prime: 40, prime_bias: 0.4, hands: 50, heat: true, bet_score: true, checks: 4, ..base.clone() }), 0.8, 0.93),
        t("long_shoe", 7, "A Long Shoe", "A full shoe at a heated table. Everything at once.", Table(TableCfg { bankroll: 1500, hands: 70, heat: true, devs: true, bet_score: true, checks: 5, tc_checks: true, ..base.clone() }), 0.85, 0.95),
        // 8: beyond hi-lo
        t("ko_flash", 8, "Knockout", "KO has no true count: two through seven are plus one. Fifty-two cards.", Flash { sys: System::Ko, n: 52, limit: 45.0 }, 0.94, 1.0),
        t("ko_count", 8, "Knockout, Counting", "Keep a KO running count. A deck does not end on zero.", Count { sys: System::Ko, mode: Single, trials: 3, n: 20, cps: 1.4 }, 0.67, 1.0),
        opt(t("hiopt_flash", 8, "Hi-Opt I", "Aces and twos are ignored. Fewer plus ones, fewer mistakes.", Flash { sys: System::HiOpt1, n: 52, limit: 45.0 }, 0.94, 1.0)),
        t("omega_flash", 8, "Omega II", "Two-point tags. Hold shift for the big ones: shift-right is plus two.", Flash { sys: System::Omega2, n: 52, limit: 60.0 }, 0.9, 1.0),
        opt(t("zen_flash", 8, "Zen", "Aces count against you. Tens count twice.", Flash { sys: System::Zen, n: 52, limit: 60.0 }, 0.9, 1.0)),
        // 9: the dragon room
        t("d7_flash", 9, "The Dragon Tags", "Eights and nines plus two, four through seven minus one.", Flash { sys: System::Dragon7, n: 52, limit: 60.0 }, 0.9, 1.0),
        t("p8_flash", 9, "The Panda Tags", "Nines plus two, aces and twos plus one, three four five eight minus one.", Flash { sys: System::Panda8, n: 52, limit: 60.0 }, 0.9, 1.0),
        t("dragon_table", 9, "Dragon Table", "A shoe that has been running. Bet the Dragon 7 only when the side count says so.", Bacc(BaccCfg { rounds: 20, checks: 2, coach: true, show_count: true, prime: 140, favor: vec![8, 9], ..Default::default() }), 0.75, 0.95),
        t("both_cold", 9, "Both Bets, Cold", "Dragon and Panda. The count is in your head.", Bacc(BaccCfg { rounds: 30, checks: 3, prime: 120, favor: vec![8, 9], ..Default::default() }), 0.8, 0.95),
        // 10: the heron
        t("heron_open", 10, "The Gilded Heron", "Six decks, a spotter, and your whole training. Do not get backed off.", Table(TableCfg { hands: 30, heat: true, devs: true, bet_score: true, checks: 3, tc_checks: true, cooked: vec![10, 11, 12, 13, 10, 11, 12, 13], bankroll: 1500, ..base.clone() }), 0.85, 0.95),
        t("heron_audit", 10, "Count the Shoe", "Play the shoe to the cut card. Then count what is left, and say what the whole shoe adds to.", Table(TableCfg { hands: 400, pen: 0.55, heat: true, devs: true, bet_score: true, audit: true, cooked: vec![10, 11, 12, 13, 10, 11, 12, 13], bankroll: 1500, ..base.clone() }), 0.8, 0.95),
        t("heron_last", 10, "The Last Shoe", "The shoe is cooked. You know it. Win anyway, or do not.", Table(TableCfg { hands: 40, heat: true, devs: true, bet_score: true, checks: 4, tc_checks: true, bankroll: 2000, max_units: 10, ..base.clone() }), 0.9, 0.97),
    ]
}

/// Stars for an accuracy: 0 below the pass mark.
pub fn stars(task: &Task, acc: f32) -> u8 {
    if acc + 1e-4 < task.pass {
        0
    } else if acc + 1e-4 >= task.gold {
        3
    } else if acc + 1e-4 >= (task.pass + task.gold) / 2.0 {
        2
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_task_has_a_room_and_unique_id() {
        let r = rooms();
        let ts = tasks();
        let mut ids: Vec<&str> = ts.iter().map(|t| t.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), ts.len());
        for t in &ts {
            assert!(t.room < r.len(), "{}", t.id);
            assert!(t.pass <= t.gold && t.pass > 0.0 && t.gold <= 1.0, "{}", t.id);
        }
        for i in 0..r.len() {
            assert!(ts.iter().any(|t| t.room == i && !t.optional), "room {i} has a required task");
        }
    }

    #[test]
    fn stars_follow_the_marks() {
        let ts = tasks();
        let t = &ts[0];
        assert_eq!(stars(t, 0.5), 0);
        assert_eq!(stars(t, t.pass), 1);
        assert_eq!(stars(t, (t.pass + t.gold) / 2.0), 2);
        assert_eq!(stars(t, 1.0), 3);
    }
}
