//! The other planes of an open dream.
//!
//! An open dream is more than one place. Beside it lie one or two parallel
//! sides: the same land, but walls gone soft, new bridges, and pockets that
//! only exist over there. You shift between them where you stand. Above float
//! sky islands, reached by updrafts; below lies the underworld, where you land
//! when you fall, and climb back out by the roots.
//!
//! Every plane shares the dream's cell grid size, so the simulation just swaps
//! which grid is active. Collision, paths and the map follow automatically.

use crate::dream::*;
use crate::rng::Rng;
use std::collections::VecDeque;

/// World-space height between levels when the other levels are drawn.
pub const LEVEL_H: f32 = 18.0;

#[derive(Clone, Debug)]
pub struct Plane {
    pub grid: Grid,
    /// 1 the sky, 0 the dream and its parallel sides, -1 the underworld.
    pub level: i8,
    /// Whose colours and style this plane borrows.
    pub look: Theme,
    pub name: String,
    /// Jump here to rise (dream, underworld) or sink (sky) to the next level.
    pub lifts: Vec<Pos>,
}

const SIDE_NAMES: [&str; 4] = ["THE OTHER SIDE", "THE FAR SIDE", "THE INSIDE-OUT", "THE BACK OF THE DREAM"];

fn pick_look(own: Theme, want: &[Style], avoid: &[Theme], rng: &mut Rng) -> Theme {
    let c: Vec<Theme> = ALL_THEMES.iter().copied().filter(|t| *t != own && !t.is_special() && want.contains(&t.style()) && !avoid.contains(t)).collect();
    if c.is_empty() { own } else { *rng.pick(&c) }
}

fn inside(g: &Grid, x: i32, z: i32) -> bool {
    x > 0 && z > 0 && x < g.w as i32 - 1 && z < g.h as i32 - 1
}

fn disc(g: &mut Grid, c: Pos, r: f32, wob: f32, cell: Cell, rng: &mut Rng) {
    let ph = rng.f() * 6.283;
    let ri = (r * (1.0 + wob)).ceil() as i32;
    for dz in -ri..=ri {
        for dx in -ri..=ri {
            let (x, z) = (c.0 as i32 + dx, c.1 as i32 + dz);
            let a = (dz as f32).atan2(dx as f32);
            let rr = r * (1.0 + wob * (3.0 * a + ph).sin());
            if (dx * dx + dz * dz) as f32 <= rr * rr && inside(g, x, z) {
                g.set(x as usize, z as usize, cell);
            }
        }
    }
}

fn near(a: Pos, b: Pos, r: i32) -> bool {
    (a.0 as i32 - b.0 as i32).abs() <= r && (a.1 as i32 - b.1 as i32).abs() <= r
}

fn district_centre(d: &District) -> Pos {
    ((d.x0 + d.x1) / 2, (d.z0 + d.z1) / 2)
}

/// Everything that must stay exactly as it is on every side.
fn protected(d: &Dream) -> Vec<Pos> {
    let mut v = vec![d.start, d.portal, d.shard];
    v.extend(d.hub);
    v.extend(d.exits.iter().map(|e| e.pos));
    v.extend(d.pieces.iter().copied());
    v.extend(d.caches.iter().copied());
    v.extend(d.tokens.iter().copied());
    v.extend(d.springs.iter().copied());
    v.extend(d.lanterns.iter().copied());
    v.extend(d.districts.iter().map(|x| x.anchor));
    for (a, b) in &d.pads {
        v.push(*a);
        v.push(*b);
    }
    for g in &d.gates {
        v.extend(g.cells.iter().copied());
    }
    v
}

fn parallel(d: &Dream, base: &Grid, keep: &[Pos], k: usize, avoid: &[Theme], rng: &mut Rng) -> Plane {
    let mut g = base.clone();
    let hub = d.hub.unwrap_or(d.start);
    let safe = |p: Pos| keep.iter().any(|q| near(p, *q, 1)) || near(p, hub, 4);
    // Walls go soft: some of them are simply not there on this side.
    for z in 1..g.h - 1 {
        for x in 1..g.w - 1 {
            if g.at(x as i32, z as i32) == Cell::Wall && !safe((x, z)) && rng.chance(0.3) {
                g.set(x, z, Cell::Floor);
            }
        }
    }
    // And other things are in the way instead: standing stones and holes.
    let floors: Vec<Pos> = (0..g.cells.len()).filter(|&i| base.cells[i] == Cell::Floor).map(|i| (i % g.w, i / g.w)).collect();
    let n_obst = d.districts.len() * 3;
    for _ in 0..n_obst {
        let c = floors[rng.below(floors.len())];
        if keep.iter().any(|q| near(c, *q, 3)) || near(c, hub, 6) {
            continue;
        }
        let cell = if rng.chance(0.5) { Cell::Wall } else { Cell::Void };
        disc(&mut g, c, rng.range(0.8, 1.8), 0.2, cell, rng);
    }
    // Bridges that only exist here: shortcuts across the void.
    let n = d.districts.len();
    let mut pairs = vec![];
    for i in 0..n {
        for j in i + 1..n {
            pairs.push((i, j));
        }
    }
    shuffle(&mut pairs, rng);
    for &(i, j) in pairs.iter().take(2 + k) {
        carve_curve(&mut g, d.districts[i].anchor, d.districts[j].anchor, 1, rng);
    }
    // Pockets: little islands out in the void, only on this side.
    let mut made = 0;
    for _ in 0..200 {
        if made >= n.min(4) {
            break;
        }
        let c = (1 + rng.below(g.w - 2), 1 + rng.below(g.h - 2));
        let clear = (-3i32..=3).all(|dz| (-3i32..=3).all(|dx| base.at(c.0 as i32 + dx, c.1 as i32 + dz) != Cell::Floor));
        if !clear {
            continue;
        }
        disc(&mut g, c, rng.range(2.0, 3.0), 0.25, Cell::Floor, rng);
        let to = d.districts.iter().min_by_key(|x| (x.anchor.0 as i32 - c.0 as i32).abs() + (x.anchor.1 as i32 - c.1 as i32).abs()).map(|x| x.anchor).unwrap_or(hub);
        carve_curve(&mut g, c, to, 1, rng);
        made += 1;
    }
    // What must stay, stays.
    for &p in keep {
        g.set(p.0, p.1, base.at(p.0 as i32, p.1 as i32));
    }
    let style = d.theme.style();
    let want: Vec<Style> = [Style::Uncanny, Style::Vast, Style::Playful, Style::Spirit, Style::Trippy].into_iter().filter(|s| *s != style).collect();
    Plane { grid: g, level: 0, look: pick_look(d.theme, &want, avoid, rng), name: SIDE_NAMES[(k + rng.below(4)) % 4].into(), lifts: vec![] }
}

/// A lift spot: floor on both grids, open ground on the dream's own, near `c`.
fn lift_near(base: &Grid, other: &Grid, c: Pos, keep: &[Pos], r: i32) -> Option<Pos> {
    let mut best: Option<(i32, Pos)> = None;
    for dz in -r..=r {
        for dx in -r..=r {
            let (x, z) = (c.0 as i32 + dx, c.1 as i32 + dz);
            if !base.floor(x, z) || !other.floor(x, z) {
                continue;
            }
            let p = (x as usize, z as usize);
            if keep.iter().any(|q| near(p, *q, 2)) || !open_cell(base, p) {
                continue;
            }
            let k = dx.abs() + dz.abs();
            if best.map_or(true, |b| k < b.0) {
                best = Some((k, p));
            }
        }
    }
    best.map(|b| b.1)
}

fn sky(d: &Dream, base: &Grid, keep: &[Pos], rng: &mut Rng) -> Option<(Plane, Vec<Pos>)> {
    let mut g = Grid::new(base.w, base.h, Cell::Void);
    let mut order: Vec<usize> = (0..d.districts.len()).collect();
    shuffle(&mut order, rng);
    let want = (d.districts.len() + 1) / 2;
    let mut lifts = vec![];
    let mut centres = vec![];
    for &i in &order {
        if lifts.len() >= want {
            break;
        }
        let c = district_centre(&d.districts[i]);
        let mut trial = g.clone();
        disc(&mut trial, c, rng.range(5.0, 7.5), 0.22, Cell::Floor, rng);
        if let Some(l) = lift_near(base, &trial, c, keep, 6) {
            g = trial;
            lifts.push(l);
            centres.push(c);
        }
    }
    if lifts.is_empty() {
        return None;
    }
    for w in centres.windows(2) {
        if rng.chance(0.6) {
            carve_curve(&mut g, w[0], w[1], 1, rng);
        }
    }
    for &l in &lifts {
        g.set(l.0, l.1, Cell::Floor);
    }
    let look = pick_look(d.theme, &[Style::Vast], &[], rng);
    Some((Plane { grid: g, level: 1, look, name: "ABOVE THE DREAM".into(), lifts: lifts.clone() }, lifts))
}

fn under(d: &Dream, base: &Grid, keep: &[Pos], rng: &mut Rng) -> Option<Plane> {
    let mut g = Grid::new(base.w, base.h, Cell::Void);
    // A cavern under everything, a little wider than the dream above it.
    for z in 0..base.h as i32 {
        for x in 0..base.w as i32 {
            if !base.floor(x, z) {
                continue;
            }
            for dz in -2i32..=2 {
                for dx in -2i32..=2 {
                    if dx * dx + dz * dz <= 5 && inside(&g, x + dx, z + dz) {
                        g.set((x + dx) as usize, (z + dz) as usize, Cell::Floor);
                    }
                }
            }
        }
    }
    // Stalagmites and fallen columns.
    for z in 1..g.h - 1 {
        for x in 1..g.w - 1 {
            if g.at(x as i32, z as i32) == Cell::Floor && rng.chance(0.07) {
                g.set(x, z, Cell::Wall);
            }
        }
    }
    // Roots to climb, one under each district.
    let mut lifts = vec![];
    for dd in &d.districts {
        let c = dd.anchor;
        let off = ((c.0 as i32 + rng.below(7) as i32 - 3).max(1) as usize, (c.1 as i32 + rng.below(7) as i32 - 3).max(1) as usize);
        if let Some(l) = lift_near(base, &g, off, keep, 5) {
            for (dx, dz) in DIRS {
                let (x, z) = (l.0 as i32 + dx, l.1 as i32 + dz);
                if g.at(x, z) == Cell::Wall {
                    g.set(x as usize, z as usize, Cell::Floor);
                }
            }
            lifts.push(l);
        }
    }
    if lifts.is_empty() {
        return None;
    }
    let look = pick_look(d.theme, &[Style::Uncanny, Style::Spirit], &[], rng);
    Some(Plane { grid: g, level: -1, look, name: "UNDER THE DREAM".into(), lifts })
}

/// Where a plane leads when you fall off it, or ride its lifts.
pub fn below(planes: &[Plane], p: usize) -> Option<usize> {
    let lv = planes[p].level;
    match lv {
        1 => Some(0),
        0 => planes.iter().position(|q| q.level == -1),
        _ => None,
    }
}
pub fn lift_to(planes: &[Plane], p: usize) -> Option<usize> {
    match planes[p].level {
        1 => Some(0),
        -1 => Some(0),
        _ if p == 0 => planes.iter().position(|q| q.level == 1),
        _ => None,
    }
}
/// The parallel sides you can shift between, in order.
pub fn sides(planes: &[Plane]) -> Vec<usize> {
    (0..planes.len()).filter(|&i| planes[i].level == 0).collect()
}

/// Which (plane, cell) states you can reach from the start, walking, jumping
/// single gaps, shifting, riding lifts and falling.
pub fn reach(planes: &[Plane], start: Pos) -> Vec<Vec<bool>> {
    let w = planes[0].grid.w;
    let mut seen: Vec<Vec<bool>> = planes.iter().map(|p| vec![false; p.grid.cells.len()]).collect();
    let mut q = VecDeque::new();
    seen[0][start.1 * w + start.0] = true;
    q.push_back((0usize, start));
    let sides = sides(planes);
    let mut push = |seen: &mut Vec<Vec<bool>>, q: &mut VecDeque<(usize, Pos)>, p: usize, c: Pos| {
        let i = c.1 * w + c.0;
        if !seen[p][i] {
            seen[p][i] = true;
            q.push_back((p, c));
        }
    };
    while let Some((p, c)) = q.pop_front() {
        let g = &planes[p].grid;
        for (dx, dz) in DIRS {
            let (nx, nz) = (c.0 as i32 + dx, c.1 as i32 + dz);
            match g.at(nx, nz) {
                Cell::Floor => push(&mut seen, &mut q, p, (nx as usize, nz as usize)),
                Cell::Void => {
                    if g.at(nx + dx, nz + dz) == Cell::Floor {
                        push(&mut seen, &mut q, p, ((nx + dx) as usize, (nz + dz) as usize));
                    }
                    if let Some(lo) = below(planes, p) {
                        if inside(g, nx, nz) && planes[lo].grid.floor(nx, nz) {
                            push(&mut seen, &mut q, lo, (nx as usize, nz as usize));
                        }
                    }
                }
                Cell::Wall => {}
            }
        }
        if planes[p].level == 0 {
            for &s in &sides {
                if s != p && planes[s].grid.floor(c.0 as i32, c.1 as i32) {
                    push(&mut seen, &mut q, s, c);
                }
            }
        }
        if planes[p].lifts.contains(&c) {
            if let Some(to) = lift_to(planes, p) {
                if planes[to].grid.floor(c.0 as i32, c.1 as i32) {
                    push(&mut seen, &mut q, to, c);
                }
            }
        }
    }
    seen
}

/// Give an open dream its other planes, and spread some of its things onto them.
pub fn add_planes(d: &mut Dream, rng: &mut Rng) {
    let spec = d.theme.spec();
    if d.nightmare || d.size == Size::Small || d.hub.is_none() || d.districts.is_empty() || d.theme.is_special() {
        return;
    }
    if matches!(spec.feature, Feature::Crumble | Feature::Dissolve | Feature::Sinking | Feature::Loop) {
        return;
    }
    let base = d.grid.clone();
    let keep = protected(d);
    let mut planes = vec![Plane { grid: base.clone(), level: 0, look: d.theme, name: d.name.clone(), lifts: vec![] }];
    let n_par = if d.size == Size::Medium { 1 } else { 2 };
    let mut looks = vec![];
    for k in 0..n_par {
        let p = parallel(d, &base, &keep, k, &looks, rng);
        looks.push(p.look);
        planes.push(p);
    }
    if let Some((s, lifts)) = sky(d, &base, &keep, rng) {
        planes[0].lifts = lifts;
        planes.push(s);
    }
    if let Some(u) = under(d, &base, &keep, rng) {
        planes.push(u);
    }
    // Anything you could never reach is not there.
    let r = reach(&planes, d.start);
    for (pi, p) in planes.iter_mut().enumerate().skip(1) {
        for i in 0..p.grid.cells.len() {
            if p.grid.cells[i] == Cell::Floor && !r[pi][i] {
                p.grid.cells[i] = Cell::Void;
            }
        }
    }
    let r = reach(&planes, d.start);
    let w = base.w;
    // Things to find over there: a cache of its own on every plane, and some of the wish.
    let mut taken: Vec<(usize, Pos)> = keep.iter().map(|p| (0, *p)).collect();
    for pi in 1..planes.len() {
        for l in &planes[pi].lifts {
            taken.push((pi, *l));
        }
    }
    for l in &planes[0].lifts {
        taken.push((0, *l));
    }
    let n_tok_move = (d.tokens.len() / (planes.len() + 1)).max(1);
    let mut tok_next = d.tokens.len();
    for pi in 1..planes.len() {
        let g = &planes[pi].grid;
        let exclusive = |c: Pos| planes[pi].level != 0 || !base.floor(c.0 as i32, c.1 as i32);
        let mut cands: Vec<Pos> = (0..g.cells.len()).filter(|&i| g.cells[i] == Cell::Floor && r[pi][i]).map(|i| (i % w, i / w)).collect();
        shuffle(&mut cands, rng);
        cands.sort_by_key(|c| if exclusive(*c) { 0 } else { 1 });
        let mut pick = |taken: &mut Vec<(usize, Pos)>| -> Option<Pos> {
            let c = *cands.iter().find(|c| !taken.iter().any(|(tp, t)| (*tp == pi || *tp == 0) && near(**c, *t, 4)))?;
            taken.push((pi, c));
            Some(c)
        };
        if let Some(c) = pick(&mut taken) {
            d.caches.push(c);
            d.cache_plane.push(pi as u8);
        }
        for _ in 0..n_tok_move {
            if tok_next == 0 {
                break;
            }
            tok_next -= 1;
            if let Some(c) = pick(&mut taken) {
                d.tokens[tok_next] = c;
                d.token_plane[tok_next] = pi as u8;
            }
        }
        // Their own dwellers.
        let kinds: Vec<FoeKind> = d.spawns.iter().filter(|s| s.plane == 0 && s.kind != FoeKind::Moths).map(|s| s.kind).collect();
        if kinds.is_empty() {
            continue;
        }
        // Other sides are quiet places; only the tenser dreams keep a dweller or two.
        let n_foe = if d.theme.is_gentle() { 0 } else { (d.spawns.len() / 6).clamp(0, 2) };
        for _ in 0..n_foe {
            let Some(c) = pick(&mut taken) else { break };
            let kind = *rng.pick(&kinds);
            let mut to = c;
            if matches!(kind, FoeKind::Pacer | FoeKind::Drifter) {
                let (dx, dz) = DIRS[rng.below(4)];
                for k in 1..=4 {
                    let (x, z) = (c.0 as i32 + dx * k, c.1 as i32 + dz * k);
                    if !g.floor(x, z) {
                        break;
                    }
                    to = (x as usize, z as usize);
                }
            }
            d.spawns.push(Spawn { kind, plane: pi as u8, cell: c, to, phase: rng.f() * 6.28 });
        }
    }
    d.planes = planes;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_dreams_get_planes_and_everything_is_reachable() {
        let mut with = 0;
        for (i, theme) in ALL_THEMES.iter().enumerate() {
            for depth in [4u32, 7, 9] {
                let d = generate(*theme, depth, 11 + i as u64 * 7, false, false);
                if d.planes.is_empty() {
                    continue;
                }
                with += 1;
                assert_eq!(d.planes[0].grid.cells, d.grid.cells, "plane 0 is the dream");
                let r = reach(&d.planes, d.start);
                let w = d.grid.w;
                for (k, c) in d.caches.iter().enumerate() {
                    assert!(r[d.cache_plane[k] as usize][c.1 * w + c.0], "{theme:?} cache {k} unreachable");
                }
                for (k, c) in d.tokens.iter().enumerate() {
                    assert!(r[d.token_plane[k] as usize][c.1 * w + c.0], "{theme:?} token {k} unreachable");
                }
                for s in d.spawns.iter().filter(|s| s.plane > 0) {
                    assert!(d.planes[s.plane as usize].grid.floor(s.cell.0 as i32, s.cell.1 as i32), "{theme:?} foe off its plane");
                }
                for (pi, p) in d.planes.iter().enumerate() {
                    for l in &p.lifts {
                        assert!(r[pi][l.1 * w + l.0], "{theme:?} lift on plane {pi} unreachable");
                    }
                }
                assert!(d.planes.iter().any(|p| p.level == -1), "{theme:?} has no underworld");
            }
        }
        assert!(with > 40, "only {with} dreams had planes");
    }
}
