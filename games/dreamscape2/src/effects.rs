//! Effects, after Yume Nikki: small changes to the dreamer, each hidden once in its own kind of dream,
//! kept forever once found and worn one at a time (G cycles through them).

use crate::dream::{Dream, Pos, Theme};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Effect {
    /// Drift down slowly from any height.
    Umbrella,
    /// See farther, and the dark no longer frightens you.
    Lamp,
    /// Ride: faster on the ground.
    Bicycle,
    /// Jump higher and land soft.
    Cat,
    /// Shrink to a mouse's height.
    Small,
    /// Water and flooding do not slow you.
    Frog,
}

pub const ALL: [Effect; 6] = [Effect::Umbrella, Effect::Lamp, Effect::Bicycle, Effect::Cat, Effect::Small, Effect::Frog];

impl Effect {
    pub fn name(self) -> &'static str {
        match self {
            Effect::Umbrella => "UMBRELLA",
            Effect::Lamp => "LAMP",
            Effect::Bicycle => "BICYCLE",
            Effect::Cat => "CAT",
            Effect::Small => "SMALL",
            Effect::Frog => "FROG",
        }
    }
    pub fn line(self) -> &'static str {
        match self {
            Effect::Umbrella => "you drift down from any height",
            Effect::Lamp => "you see farther, and the dark cannot frighten you",
            Effect::Bicycle => "you ride: faster on the ground",
            Effect::Cat => "you jump higher and land soft",
            Effect::Small => "you are as small as a mouse",
            Effect::Frog => "water does not slow you",
        }
    }
    /// The kind of dream it is hidden in.
    pub fn home(self) -> Theme {
        match self {
            Effect::Umbrella => Theme::RainyRooftops,
            Effect::Lamp => Theme::Clocktower,
            Effect::Bicycle => Theme::PaperTown,
            Effect::Cat => Theme::Garden,
            Effect::Small => Theme::Dollhouse,
            Effect::Frog => Theme::SunkenCity,
        }
    }
    pub fn color(self) -> [f32; 3] {
        match self {
            Effect::Umbrella => [0.55, 0.75, 1.0],
            Effect::Lamp => [1.0, 0.85, 0.45],
            Effect::Bicycle => [0.9, 0.4, 0.35],
            Effect::Cat => [0.95, 0.75, 0.9],
            Effect::Small => [0.8, 1.0, 0.6],
            Effect::Frog => [0.4, 0.95, 0.55],
        }
    }
    pub fn speed(self) -> f32 {
        if self == Effect::Bicycle { 1.35 } else { 1.0 }
    }
    pub fn jump(self) -> f32 {
        if self == Effect::Cat { 1.3 } else { 1.0 }
    }
    pub fn sight(self) -> f32 {
        if self == Effect::Lamp { 1.35 } else { 1.0 }
    }
}

/// The effect hidden in this kind of dream, if you do not have it yet.
pub fn hidden_here(theme: Theme, have: &[Effect]) -> Option<Effect> {
    ALL.iter().copied().find(|e| e.home() == theme && !have.contains(e))
}

/// Where it lies: in one of the farthest corners from where you wake, off the beaten track.
pub fn spot(d: &Dream, avoid: &[Pos]) -> Option<Pos> {
    if d.nightmare {
        return None;
    }
    let g = &d.grid;
    let dist = g.dists(d.start);
    let max = dist.iter().copied().max()?;
    let mut busy: Vec<Pos> = vec![d.start, d.portal, d.shard];
    busy.extend(d.pieces.iter().chain(&d.caches).chain(&d.tokens).copied());
    busy.extend(d.exits.iter().map(|e| e.pos));
    busy.extend(avoid.iter().copied());
    let cells: Vec<Pos> = (0..dist.len())
        .map(|i| (i % g.w, i / g.w))
        .filter(|p| g.floor(p.0 as i32, p.1 as i32) && dist[g.idx(p.0, p.1)] as f32 >= max as f32 * 0.75)
        .filter(|p| busy.iter().all(|b| (b.0 as i32 - p.0 as i32).abs() + (b.1 as i32 - p.1 as i32).abs() >= 3))
        .collect();
    if cells.is_empty() {
        return None;
    }
    let mut r = Rng::new(d.seed ^ 0xEFFEC7);
    Some(cells[r.below(cells.len())])
}

/// The next effect to wear after `now` (None is wearing nothing), in the order they were found.
pub fn cycle(have: &[Effect], now: Option<Effect>) -> Option<Effect> {
    match now.and_then(|e| have.iter().position(|h| *h == e)) {
        None => have.first().copied(),
        Some(i) => have.get(i + 1).copied(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_effect_has_its_own_dream_and_lies_far_from_the_start() {
        for e in ALL {
            assert!(ALL.iter().filter(|o| o.home() == e.home()).count() == 1);
            let d = crate::dream::generate(e.home(), 2, 11, false, false);
            let at = spot(&d, &[]).unwrap_or_else(|| panic!("{e:?} has nowhere to lie"));
            let dist = d.grid.dists(d.start);
            assert!(dist[d.grid.idx(at.0, at.1)] >= 3, "{e:?} is too close");
        }
    }

    #[test]
    fn found_effects_are_not_hidden_again_and_cycling_ends_with_none() {
        assert_eq!(hidden_here(Theme::Garden, &[]), Some(Effect::Cat));
        assert_eq!(hidden_here(Theme::Garden, &[Effect::Cat]), None);
        let have = [Effect::Cat, Effect::Lamp];
        assert_eq!(cycle(&have, None), Some(Effect::Cat));
        assert_eq!(cycle(&have, Some(Effect::Cat)), Some(Effect::Lamp));
        assert_eq!(cycle(&have, Some(Effect::Lamp)), None);
        assert_eq!(cycle(&[], None), None);
    }
}
