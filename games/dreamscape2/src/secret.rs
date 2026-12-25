//! Secret rooms: now and then a dead end of a dream is walled off by a wall that is not there.
//! It looks like every other wall, shimmers a little if you are very lucid or very close, and lets you
//! walk straight through into a small pocket with a gift of dust waiting.

use crate::dream::{Dream, Pos};
use crate::rng::Rng;

/// How often a dream with a dead end hides one.
pub const CHANCE: f32 = 0.45;

/// The walled-off pocket, if this dream has one: a dead end well away from where you wake.
pub fn spot(d: &Dream, avoid: &[Pos]) -> Option<Pos> {
    if d.nightmare {
        return None;
    }
    let mut r = Rng::new(d.seed ^ 0x5EC2E7);
    let forced = std::env::var("DREAMSCAPE_SECRET").is_ok();
    if !forced && !r.chance(CHANCE) {
        return None;
    }
    let g = &d.grid;
    let dist = g.dists(d.start);
    let max = dist.iter().copied().max()?;
    let mut busy: Vec<Pos> = vec![d.start, d.portal, d.shard];
    busy.extend(d.pieces.iter().chain(&d.caches).chain(&d.tokens).chain(&d.lanterns).copied());
    busy.extend(d.exits.iter().map(|e| e.pos));
    busy.extend(avoid.iter().copied());
    let dead_end = |x: i32, z: i32| [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|(dx, dz)| g.floor(x + dx, z + dz)).count() == 1;
    let min = if forced { 2 } else { (max as f32 * 0.35) as i32 };
    let cells: Vec<Pos> = (0..dist.len())
        .map(|i| (i % g.w, i / g.w))
        .filter(|p| g.floor(p.0 as i32, p.1 as i32) && dist[g.idx(p.0, p.1)] >= min.max(2) && dead_end(p.0 as i32, p.1 as i32))
        .filter(|p| !busy.contains(p))
        .collect();
    if cells.is_empty() {
        return None;
    }
    if forced {
        return cells.into_iter().min_by_key(|p| dist[g.idx(p.0, p.1)]);
    }
    Some(cells[r.below(cells.len())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_dead_ends_and_not_in_every_dream() {
        let mut found = 0;
        for seed in 0..60u64 {
            let d = crate::dream::generate(crate::dream::Theme::Garden, 3, seed, false, false);
            if let Some(p) = spot(&d, &[]) {
                found += 1;
                let g = &d.grid;
                let open = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|(dx, dz)| g.floor(p.0 as i32 + dx, p.1 as i32 + dz)).count();
                assert_eq!(open, 1, "a pocket has one way in");
                assert!(p != d.start && p != d.shard && p != d.portal);
            }
        }
        assert!(found > 5 && found < 60, "{found}");
    }
}
