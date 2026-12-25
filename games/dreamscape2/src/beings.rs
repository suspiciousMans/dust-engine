//! The dream's inhabitants that are not trying to catch you.
//!
//! - Characters you can talk to: a keeper at the beacon, a cartographer, a lost
//!   one who wants something back, another sleeper, a ferryman between planes.
//! - Wildlife that roams the islands: wisps, hoppers, grazers, flutters and
//!   crawlers. Some flee, some follow, all are harmless.
//! - (The giants on the horizon are scenery only; see scene.rs.)

use crate::dream::*;
use crate::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NpcKind {
    /// At the beacon: knows where the shard's pieces fell.
    Keeper,
    /// Draws you the map of districts you have not seen.
    Cartographer,
    /// Lost a keepsake, somewhere in this dream (often on another plane).
    LostOne,
    /// Another dreamer, asleep on their feet: soothes you.
    Sleeper,
    /// Knows what waits on the other planes.
    Ferryman,
}

impl NpcKind {
    pub fn name(self) -> &'static str {
        match self {
            NpcKind::Keeper => "THE KEEPER OF THE BEACON",
            NpcKind::Cartographer => "THE CARTOGRAPHER",
            NpcKind::LostOne => "A LOST ONE",
            NpcKind::Sleeper => "ANOTHER SLEEPER",
            NpcKind::Ferryman => "THE FERRYMAN",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CritterKind {
    /// A floating light that drifts after you.
    Wisp,
    /// Small and round; bounces away if you come close.
    Hopper,
    /// Big, slow, long-necked; ignores you.
    Grazer,
    /// A little flock of paper wings, startled easily.
    Flutter,
    /// A spiral-shelled crawler, very slow.
    Crawler,
}

impl CritterKind {
    pub fn speed(self) -> f32 {
        match self {
            CritterKind::Wisp => 2.6,
            CritterKind::Hopper => 3.4,
            CritterKind::Grazer => 1.1,
            CritterKind::Flutter => 4.2,
            CritterKind::Crawler => 0.5,
        }
    }
    /// Runs from you when you come near.
    pub fn skittish(self) -> bool {
        matches!(self, CritterKind::Hopper | CritterKind::Flutter)
    }
    /// Follows you a while.
    pub fn curious(self) -> bool {
        matches!(self, CritterKind::Wisp)
    }
    /// How far it wanders from where it was born (cells).
    pub fn range(self) -> i32 {
        match self {
            CritterKind::Grazer => 7,
            CritterKind::Crawler => 2,
            _ => 5,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct NpcSpawn {
    pub kind: NpcKind,
    pub cell: Pos,
    pub plane: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct CritterSpawn {
    pub kind: CritterKind,
    pub cell: Pos,
    pub plane: u8,
}

fn kinds_for(style: Style) -> [CritterKind; 2] {
    use CritterKind::*;
    match style {
        Style::Uncanny => [Flutter, Crawler],
        Style::Vast => [Grazer, Flutter],
        Style::Playful => [Hopper, Wisp],
        Style::Spirit => [Wisp, Grazer],
        Style::Trippy => [Crawler, Wisp],
    }
}

/// Reachable floor of every plane (or of the dream itself when it has none).
fn reachable(d: &Dream) -> Vec<Vec<bool>> {
    if d.planes.is_empty() {
        vec![d.grid.dists(d.start).iter().map(|x| *x >= 0).collect()]
    } else {
        crate::planes::reach(&d.planes, d.start)
    }
}

fn grid_of(d: &Dream, plane: usize) -> &Grid {
    d.planes.get(plane).map_or(&d.grid, |p| &p.grid)
}

/// People and animals for a dream.
pub fn add_beings(d: &mut Dream, rng: &mut Rng) {
    if d.nightmare || d.theme.is_special() {
        return;
    }
    let r = reachable(d);
    let w = d.grid.w;
    let mut taken: Vec<(usize, Pos)> = vec![(0, d.start), (0, d.portal), (0, d.shard)];
    taken.extend(d.exits.iter().map(|e| (0, e.pos)));
    taken.extend(d.pieces.iter().map(|p| (0, *p)));
    taken.extend(d.caches.iter().enumerate().map(|(i, c)| (d.cache_plane.get(i).copied().unwrap_or(0) as usize, *c)));
    taken.extend(d.tokens.iter().enumerate().map(|(i, c)| (d.token_plane.get(i).copied().unwrap_or(0) as usize, *c)));
    for (pi, p) in d.planes.iter().enumerate() {
        taken.extend(p.lifts.iter().map(|l| (pi, *l)));
    }
    let free = |taken: &Vec<(usize, Pos)>, pl: usize, c: Pos, gap: i32| !taken.iter().any(|(tp, t)| *tp == pl && (t.0 as i32 - c.0 as i32).abs() <= gap && (t.1 as i32 - c.1 as i32).abs() <= gap);
    let cells = |pl: usize| -> Vec<Pos> {
        let g = grid_of(d, pl);
        (0..g.cells.len()).filter(|&i| g.cells[i] == Cell::Floor && r.get(pl).map_or(false, |rr| rr[i])).map(|i| (i % w, i / w)).collect()
    };
    // A spot near `c` on plane `pl`, open ground, not on top of anything.
    let near_spot = |taken: &Vec<(usize, Pos)>, pl: usize, c: Pos, lo: i32, hi: i32| -> Option<Pos> {
        let g = grid_of(d, pl);
        let mut best = None;
        for dz in -hi..=hi {
            for dx in -hi..=hi {
                let m = dx.abs().max(dz.abs());
                if m < lo {
                    continue;
                }
                let (x, z) = (c.0 as i32 + dx, c.1 as i32 + dz);
                if !g.floor(x, z) || !r.get(pl).map_or(false, |rr| rr[z as usize * w + x as usize]) {
                    continue;
                }
                let p = (x as usize, z as usize);
                if !free(taken, pl, p, 1) || !open_cell(g, p) {
                    continue;
                }
                let k = dx.abs() + dz.abs();
                if best.map_or(true, |(bk, _)| k < bk) {
                    best = Some((k, p));
                }
            }
        }
        best.map(|b| b.1)
    };

    // Characters.
    let mut npcs = vec![];
    if let Some(h) = d.hub {
        if let Some(c) = near_spot(&taken, 0, h, 3, 6) {
            npcs.push(NpcSpawn { kind: NpcKind::Keeper, cell: c, plane: 0 });
            taken.push((0, c));
        }
    }
    let mut pool = vec![NpcKind::Cartographer, NpcKind::LostOne, NpcKind::Sleeper];
    shuffle(&mut pool, rng);
    let extra = match d.size {
        Size::Small => usize::from(rng.chance(0.5)),
        Size::Medium => 1,
        Size::Large => 2,
        Size::Vast => 3,
    };
    if !d.planes.is_empty() && d.size != Size::Medium {
        pool.insert(0, NpcKind::Ferryman);
    }
    let mut order: Vec<usize> = (0..d.districts.len()).collect();
    shuffle(&mut order, rng);
    for (k, kind) in pool.into_iter().take(extra).enumerate() {
        let at = if kind == NpcKind::Ferryman {
            d.planes[0].lifts.first().copied().or_else(|| d.districts.first().map(|x| x.anchor))
        } else if let Some(&di) = order.get(k) {
            Some(d.districts[di].anchor)
        } else {
            let c = cells(0);
            if c.is_empty() { None } else { Some(c[rng.below(c.len())]) }
        };
        let Some(at) = at else { continue };
        if let Some(c) = near_spot(&taken, 0, at, 2, 6) {
            npcs.push(NpcSpawn { kind, cell: c, plane: 0 });
            taken.push((0, c));
        }
    }
    // The lost one's keepsake: on another plane when there is one.
    let mut keepsake = None;
    if npcs.iter().any(|n| n.kind == NpcKind::LostOne) {
        let pl = if d.planes.len() > 1 { 1 + rng.below(d.planes.len() - 1) } else { 0 };
        let mut c = cells(pl);
        shuffle(&mut c, rng);
        let lost = npcs.iter().find(|n| n.kind == NpcKind::LostOne).unwrap().cell;
        if let Some(&p) = c.iter().find(|p| free(&taken, pl, **p, 3) && (p.0 as i32 - lost.0 as i32).abs() + (p.1 as i32 - lost.1 as i32).abs() > 14) {
            keepsake = Some((p, pl as u8));
            taken.push((pl, p));
        } else {
            npcs.retain(|n| n.kind != NpcKind::LostOne);
        }
    }

    // Wildlife, in the look of each plane.
    let mut critters = vec![];
    let n_planes = d.planes.len().max(1);
    let per = match d.size {
        Size::Small => 4,
        Size::Medium => 8,
        Size::Large => 12,
        Size::Vast => 16,
    };
    for pl in 0..n_planes {
        let look = d.planes.get(pl).map_or(d.theme, |p| p.look);
        let kinds = kinds_for(look.style());
        let n = if pl == 0 { per } else { (per / 3).max(2) };
        let mut c = cells(pl);
        shuffle(&mut c, rng);
        let mut placed = 0;
        for p in c {
            if placed >= n {
                break;
            }
            if !free(&taken, pl, p, 2) {
                continue;
            }
            let kind = kinds[placed % 2];
            critters.push(CritterSpawn { kind, cell: p, plane: pl as u8 });
            taken.push((pl, p));
            placed += 1;
        }
    }
    d.npcs = npcs;
    d.critters = critters;
    d.keepsake = keepsake;
}

/// Which way a cell lies from another, in words.
pub fn direction(from: Pos, to: Pos) -> &'static str {
    let (dx, dz) = (to.0 as f32 - from.0 as f32, to.1 as f32 - from.1 as f32);
    let a = dz.atan2(dx).to_degrees();
    // Screen up is -z: north.
    match ((a + 360.0 + 22.5) % 360.0 / 45.0) as i32 {
        0 => "east",
        1 => "south-east",
        2 => "south",
        3 => "south-west",
        4 => "west",
        5 => "north-west",
        6 => "north",
        _ => "north-east",
    }
}

/// What a character says. `stage` is 0 the first time, 1 while a promise is open, 2 after.
pub fn lines(kind: NpcKind, d: &Dream, stage: u8, at: Pos, have_keepsake: bool, rng: &mut Rng) -> Vec<String> {
    let spec = d.theme.spec();
    let noun = rng.pick(spec.nouns).to_lowercase();
    let wish = d.theme.wish().to_lowercase();
    let pick = |rng: &mut Rng, s: &[&str]| rng.pick(s).to_string();
    match (kind, stage) {
        (NpcKind::Keeper, 0) => {
            let mut v = vec![pick(rng, &["Oh. A waking one. It has been a long night.", "You came up the long way. Everyone does.", "Shh. The beacon is listening."])];
            if d.pieces.is_empty() {
                v.push("Nothing is sealed here. Go where the light points.".into());
            } else {
                let dirs: Vec<&str> = d.pieces.iter().map(|p| direction(at, *p)).collect();
                v.push(format!("The shard broke when the dream turned over. {} pieces of it fell {}.", d.pieces.len(), dirs.join(", then ")));
                v.push("I'll mark where they lie. Bring them home and the seal will open.".into());
            }
            v
        }
        (NpcKind::Keeper, _) => vec![pick(rng, &["The beacon keeps the dream from forgetting itself.", "Go on. I'll keep the light on.", "Every piece you bring makes it hum louder."])],
        (NpcKind::Cartographer, 0) => vec![
            pick(rng, &["Hold still, I'm measuring you.", "Ah, a new line on the map. You.", "Careful, the ink is still wet."]),
            format!("I have walked every {noun} in this dream. Twice, some of them, and once backwards."),
            "Here. The parts you haven't seen yet. Don't fold it, it folds itself.".into(),
        ],
        (NpcKind::Cartographer, _) => vec![pick(rng, &["The map is right. The dream is wrong, sometimes.", "North moves around here. Don't trust it.", "I left the edges blank on purpose."])],
        (NpcKind::LostOne, 0) => {
            let place = match d.keepsake.map(|k| k.1 as usize).and_then(|p| d.planes.get(p)) {
                Some(p) if p.level == 1 => "up above, on the islands in the sky".to_string(),
                Some(p) if p.level == -1 => "down under the dream, in the dark".to_string(),
                Some(p) if p.level == 0 => format!("on the other side of the dream ({})", p.name.to_lowercase()),
                _ => "somewhere in this dream".to_string(),
            };
            let dir = d.keepsake.map_or("away", |k| direction(at, k.0));
            vec![
                pick(rng, &["Have you seen it? You haven't. Nobody has.", "Please, I'm not supposed to be here without it.", "I keep forgetting what I'm looking for. Then I remember."]),
                format!("My {}. I dropped it {place}, off to the {dir}.", keepsake_name(d)),
                "If you find it, bring it back to me. I'll wait. I'm good at waiting.".into(),
            ]
        }
        (NpcKind::LostOne, 1) if have_keepsake => vec![
            format!("That's it. That's my {}.", keepsake_name(d)),
            "I can wake up now, I think. Take this, it was in my pocket the whole time.".into(),
        ],
        (NpcKind::LostOne, 1) => vec![format!("Still looking? It's {}... I think.", d.keepsake.map_or("out there", |k| direction(at, k.0)))],
        (NpcKind::LostOne, _) => vec![pick(rng, &["Thank you. I'm going to sleep properly now.", "I won't drop it again. Probably.", "When you wake, say hello to my real self."])],
        (NpcKind::Sleeper, 0) => vec![
            pick(rng, &["Mm? Oh, are you dreaming me, or am I dreaming you?", "Don't wake me. I'm having the best part.", "Five more minutes. Five more years."]),
            format!("I dreamed of {wish} once. They were warm."),
            "Here, sit a moment. You look like you've been running.".into(),
        ],
        (NpcKind::Sleeper, _) => vec![pick(rng, &["Zzz... the floor is soft here...", "...no, the other door...", "...tell the moon I said goodnight..."])],
        (NpcKind::Ferryman, 0) => vec![
            pick(rng, &["Going up? Going down? Going sideways? All the same fare.", "I take people between the floors of the dream.", "Every dream has more rooms than it admits."]),
            "Jump on the updrafts to rise, fall off the edge to sink, and shift to see the other side.".into(),
            "I'll show you what waits over there. No charge. The dream pays me in sleep.".into(),
        ],
        (NpcKind::Ferryman, _) => vec![pick(rng, &["The roots below always lead back up.", "Mind the gap between the sides.", "The sky islands drift. Don't wait too long up there."])],
    }
}

pub fn keepsake_name(d: &Dream) -> &'static str {
    const K: [&str; 8] = ["music box", "paper crown", "blue marble", "house key", "glass bird", "first letter", "pocket watch", "button eye"];
    K[(d.seed % 8) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beings_live_on_reachable_ground() {
        let mut npcs = 0;
        let mut crit = 0;
        for (i, t) in ALL_THEMES.iter().enumerate() {
            for depth in [2u32, 5, 9] {
                let d = generate(*t, depth, 3 + i as u64, false, depth == 5);
                let r = reachable(&d);
                let w = d.grid.w;
                for n in &d.npcs {
                    assert!(r[n.plane as usize][n.cell.1 * w + n.cell.0], "{t:?} npc unreachable");
                }
                for c in &d.critters {
                    assert!(grid_of(&d, c.plane as usize).floor(c.cell.0 as i32, c.cell.1 as i32), "{t:?} critter off floor");
                }
                if let Some((k, pl)) = d.keepsake {
                    assert!(r[pl as usize][k.1 * w + k.0], "{t:?} keepsake unreachable");
                    assert!(d.npcs.iter().any(|n| n.kind == NpcKind::LostOne));
                }
                npcs += d.npcs.len();
                crit += d.critters.len();
                for k in [NpcKind::Keeper, NpcKind::Cartographer, NpcKind::LostOne, NpcKind::Sleeper, NpcKind::Ferryman] {
                    for s in 0..3 {
                        let mut rng = Rng::new(s);
                        assert!(!lines(k, &d, s as u8, d.start, s == 1, &mut rng).is_empty());
                    }
                }
            }
        }
        assert!(npcs > 60 && crit > 300, "{npcs} npcs, {crit} critters");
    }
}
