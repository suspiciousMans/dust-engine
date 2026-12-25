//! The roguelike route: what kind of dream each door leads to, the act ahead,
//! the lifetime ladder of unlocks, and the score of a night. No GL, fully testable.

use crate::dream::{Exit, Size};
use crate::rng::Rng;
use crate::run::{Ability, Run};
use serde::{Deserialize, Serialize};

/// What waits behind a door: the next dream's kind.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Door {
    /// An ordinary dream.
    #[default]
    Plain,
    /// Fewer foes, a gentler dream.
    Calm,
    /// The shard pieces are guarded by elites; pays more.
    Hunt,
    /// A packet is sure to be there, and the shard's pick offers one more card.
    Hoard,
    /// You arrive with a clear head: lucidity full.
    Rest,
    /// The moth's shop opens on the way.
    Moth,
    /// A risk: you carry a curse in, and the pick is rare and the dust doubled.
    Red,
    /// The quick way out that opens where you take the shard.
    Rift,
}

impl Door {
    pub fn name(self) -> &'static str {
        match self {
            Door::Plain => "A DREAM",
            Door::Calm => "A CALM DREAM",
            Door::Hunt => "A HUNT",
            Door::Hoard => "A HOARD",
            Door::Rest => "A REST",
            Door::Moth => "THE MOTH'S SHOP",
            Door::Red => "A RED DOOR",
            Door::Rift => "A RIFT",
        }
    }
    pub fn line(self) -> &'static str {
        match self {
            Door::Plain => "nothing more, nothing less",
            Door::Calm => "half the foes; a gentler walk",
            Door::Hunt => "elites guard the pieces · +20 dust",
            Door::Hoard => "a sure packet · one more card to choose from",
            Door::Rest => "you arrive with a clear head",
            Door::Moth => "the moth opens its shop on the way",
            Door::Red => "carry a curse in · rare picks, double dust",
            Door::Rift => "the quick way on",
        }
    }
    /// A short glyph for the route strip and the door signs.
    pub fn glyph(self) -> &'static str {
        match self {
            Door::Plain => "o",
            Door::Calm => "~",
            Door::Hunt => "!",
            Door::Hoard => "$",
            Door::Rest => "+",
            Door::Moth => "m",
            Door::Red => "X",
            Door::Rift => ">",
        }
    }
    pub fn color(self) -> [f32; 3] {
        match self {
            Door::Plain => [0.6, 0.95, 1.0],
            Door::Calm => [0.55, 1.0, 0.7],
            Door::Hunt => [1.0, 0.6, 0.3],
            Door::Hoard => [1.0, 0.85, 0.35],
            Door::Rest => [0.7, 0.8, 1.0],
            Door::Moth => [0.95, 0.7, 1.0],
            Door::Red => [1.0, 0.2, 0.25],
            Door::Rift => [0.95, 0.95, 1.0],
        }
    }
}

const KINDS: [Door; 6] = [Door::Calm, Door::Hunt, Door::Hoard, Door::Rest, Door::Moth, Door::Red];

/// Give each of a dream's doors a kind. The door into a nightmare is just the nightmare;
/// otherwise the doors differ, so which one you walk to is a real choice.
pub fn assign_doors(exits: &mut [Exit], next_depth: u32, seed: u64) {
    if Run::is_nightmare_depth(next_depth) {
        for e in exits.iter_mut() {
            e.door = Door::Plain;
        }
        return;
    }
    let mut r = Rng::new(seed ^ 0xD00D_5);
    let mut pool = KINDS.to_vec();
    if next_depth <= 2 {
        pool.retain(|d| *d != Door::Red);
    }
    r.shuffle(&mut pool);
    for (i, e) in exits.iter_mut().enumerate() {
        // The nearest-to-hand door (the first) stays ordinary now and then.
        e.door = if i == 0 && r.chance(0.4) { Door::Plain } else { pool[i % pool.len()] };
    }
}

/// Dreams per act: the fifth is the nightmare that ends it.
pub const ACT_LEN: u32 = 5;

/// The act you are in (1-based), and each dream of it: done, here, or ahead.
/// The last of each act is the nightmare.
pub fn act_strip(depth: u32) -> (u32, Vec<(bool, bool, bool)>) {
    let d = depth.max(1);
    let act = (d - 1) / ACT_LEN + 1;
    let first = (act - 1) * ACT_LEN + 1;
    let v = (first..first + ACT_LEN).map(|x| (x < d, x == d, Run::is_nightmare_depth(x))).collect();
    (act, v)
}

/// The route strip as text: "ACT 1  * * @ o X" (done, here, ahead, the nightmare).
pub fn strip_text(depth: u32) -> String {
    let (act, v) = act_strip(depth);
    let marks: Vec<&str> = v.iter().map(|&(done, here, nm)| if here { "@" } else if done { "*" } else if nm { "#" } else { "o" }).collect();
    format!("ACT {act}  {}", marks.join(" "))
}

/// How long a dream holds before it starts to fray (seconds), by its size.
pub fn par_secs(size: Size) -> f32 {
    match size {
        Size::Small => 70.0,
        Size::Medium => 110.0,
        Size::Large => 160.0,
        Size::Vast => 210.0,
    }
}

/// How frayed the dream is, 0..1, `t` seconds in: nothing until par, all of it a minute later.
pub fn fray(t: f32, par: f32) -> f32 {
    ((t - par) / 60.0).clamp(0.0, 1.0)
}

/// A shard taken this early is swift.
pub fn swift(t: f32, par: f32) -> bool {
    t <= par * 0.6
}

// ---------------------------------------------------------------- the ladder

/// A lifetime unlock: earned with shards across every run, kept through death.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rung {
    /// Every run starts with DOWSE.
    Dowser,
    /// One more reroll each run.
    Reroll,
    /// One more point of lucidity.
    Steady,
    /// GLIDE starts in the second slot.
    Glider,
    /// A shard in hand at the start.
    HeadStart,
    /// More dust.
    Rich,
}

pub const LADDER: [(u32, Rung); 6] = [(3, Rung::Dowser), (8, Rung::Reroll), (15, Rung::Steady), (25, Rung::Glider), (40, Rung::HeadStart), (60, Rung::Rich)];

impl Rung {
    pub fn name(self) -> &'static str {
        match self {
            Rung::Dowser => "DOWSER",
            Rung::Reroll => "SECOND THOUGHTS",
            Rung::Steady => "STEADY",
            Rung::Glider => "GLIDER",
            Rung::HeadStart => "HEAD START",
            Rung::Rich => "DUST IN THE BLOOD",
        }
    }
    pub fn line(self) -> &'static str {
        match self {
            Rung::Dowser => "every run begins with DOWSE",
            Rung::Reroll => "one more reroll each run",
            Rung::Steady => "one more point of lucidity",
            Rung::Glider => "every run begins with GLIDE",
            Rung::HeadStart => "every run begins with a shard",
            Rung::Rich => "+15% dust",
        }
    }
}

/// The rungs reached with this many lifetime shards.
pub fn rungs(shards: u32) -> Vec<Rung> {
    LADDER.iter().filter(|(n, _)| shards >= *n).map(|(_, r)| *r).collect()
}

/// The next rung and the shards it needs.
pub fn next_rung(shards: u32) -> Option<(u32, Rung)> {
    LADDER.iter().copied().find(|(n, _)| shards < *n)
}

/// Rungs newly reached going from `before` to `after` lifetime shards.
pub fn new_rungs(before: u32, after: u32) -> Vec<Rung> {
    LADDER.iter().filter(|(n, _)| before < *n && after >= *n).map(|(_, r)| *r).collect()
}

/// Put the ladder's gifts on a new run.
pub fn apply_ladder(run: &mut Run, shards: u32) {
    for r in rungs(shards) {
        match r {
            Rung::Dowser => give(run, Ability::Dowse),
            Rung::Reroll => run.rerolls += 1,
            Rung::Steady => run.nerve_bonus += 1,
            Rung::Glider => give(run, Ability::Glide),
            Rung::HeadStart => run.shards = (run.shards + 1).min(run.need.saturating_sub(1)),
            Rung::Rich => {}
        }
    }
}

/// The dust multiplier the ladder adds.
pub fn ladder_dust(shards: u32) -> f32 {
    if rungs(shards).contains(&Rung::Rich) { 1.15 } else { 1.0 }
}

fn give(run: &mut Run, a: Ability) {
    if run.abilities.contains(&Some(a)) {
        return;
    }
    if let Some(slot) = run.abilities.iter_mut().find(|s| s.is_none()) {
        *slot = Some(a);
    }
}

// ---------------------------------------------------------------- the score

/// A night's score, for the daily board: depth, shards and nightmares count;
/// time spent counts against.
pub fn score(run: &Run) -> u32 {
    let s = &run.stats;
    let plus = run.depth as i64 * 100 + s.shards_total as i64 * 60 + s.nightmares as i64 * 200 + s.kills as i64 * 5 + s.twists_survived as i64 * 25;
    let minus = (s.seconds / 3.0) as i64 + s.hits as i64 * 10;
    (plus - minus).max(0) as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dream::Theme;

    fn exits(n: usize) -> Vec<Exit> {
        (0..n).map(|i| Exit { pos: (i, 0), theme: Theme::Garden, door: Door::Plain }).collect()
    }

    #[test]
    fn doors_differ_and_a_nightmare_door_is_plain() {
        for seed in 0..50 {
            let mut e = exits(3);
            assign_doors(&mut e, 3, seed);
            let kinds: Vec<Door> = e.iter().map(|x| x.door).collect();
            assert!(kinds[1] != kinds[2], "{kinds:?}");
            let mut n = exits(3);
            assign_doors(&mut n, 5, seed);
            assert!(n.iter().all(|x| x.door == Door::Plain));
        }
        // No red door before depth three.
        for seed in 0..50 {
            let mut e = exits(3);
            assign_doors(&mut e, 2, seed);
            assert!(e.iter().all(|x| x.door != Door::Red));
        }
    }

    #[test]
    fn the_act_strip_ends_in_a_nightmare() {
        let (act, v) = act_strip(3);
        assert_eq!(act, 1);
        assert_eq!(v.len(), 5);
        assert!(v[0].0 && v[1].0 && v[2].1 && v[4].2);
        assert_eq!(act_strip(6).0, 2);
        assert_eq!(strip_text(1), "ACT 1  @ o o o #");
    }

    #[test]
    fn the_dream_frays_after_par() {
        assert_eq!(fray(50.0, 70.0), 0.0);
        assert!(fray(100.0, 70.0) > 0.4);
        assert_eq!(fray(500.0, 70.0), 1.0);
        assert!(swift(40.0, 70.0) && !swift(60.0, 70.0));
    }

    #[test]
    fn the_ladder_climbs_and_gives() {
        assert!(rungs(0).is_empty());
        assert_eq!(new_rungs(2, 9), vec![Rung::Dowser, Rung::Reroll]);
        assert_eq!(next_rung(9), Some((15, Rung::Steady)));
        let mut r = Run::new(1, false, 0, false, vec![]);
        apply_ladder(&mut r, 100);
        assert_eq!(r.abilities, [Some(Ability::Dowse), Some(Ability::Glide)]);
        assert_eq!(r.shards, 1);
        assert_eq!(r.rerolls, 2);
    }

    #[test]
    fn deeper_nights_score_higher() {
        let mut a = Run::new(1, false, 0, false, vec![]);
        let b = a.clone();
        a.depth = 6;
        a.stats.shards_total = 3;
        assert!(score(&a) > score(&b));
    }
}
