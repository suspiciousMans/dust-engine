//! The shadow you: a dark silhouette of the dreamer that walks, at a distance,
//! the way you walked in earlier dreams, toward whatever the story wants next.
//! Come close and it fades, leaving a trail of motes. Pure logic (the sim owns
//! one and `scene.rs` draws it); its footsteps come from recorded breadcrumbs.

use crate::dream::{Grid, Pos, CELL};
use crate::rng::Rng;
use dust_engine::follow::PartyTrail;
use dust_engine::glam::Vec3;

/// Chance a dream holds the shadow, by act: it comes more as the story goes on.
pub const APPEAR: [f32; 4] = [0.2, 0.35, 0.55, 0.8];
/// Breadcrumbs: one every few cells, never more than this many saved.
pub const CRUMB_STEP: f32 = 2.0 * CELL;
pub const MAX_CRUMBS: usize = 48;
/// How close you can come before it goes.
pub const SHY: f32 = 6.5;
pub const SPEED: f32 = 2.4;
pub const FADE_SECS: f32 = 0.9;

pub fn appears(save_seed: u64, dream_seed: u64, act: usize) -> bool {
    Rng::new(save_seed ^ dream_seed.rotate_left(23) ^ 0x5AD0_0E).chance(APPEAR[act.min(3)])
}

/// A recorder for the path the dreamer walks (the engine's breadcrumb trail).
pub fn recorder(start: Vec3) -> PartyTrail {
    PartyTrail::new(start, 1.0, 600.0)
}

/// The recorded path as cell offsets from the start, oldest first, a crumb every
/// few cells.
pub fn export(trail: &PartyTrail, start: Vec3) -> Vec<(i16, i16)> {
    let mut out: Vec<(i16, i16)> = vec![];
    let mut last = trail.head();
    let mut d = 0.0;
    let mut n = 0;
    loop {
        let p = trail.point_behind(d);
        let off = (((p.x - start.x) / CELL).round() as i16, ((p.z - start.z) / CELL).round() as i16);
        if out.last() != Some(&off) {
            out.push(off);
        }
        n += 1;
        // `point_behind` stops moving once the path runs out.
        if (p - last).length() < 1e-4 && d > 0.0 || n > MAX_CRUMBS * 3 || out.len() >= MAX_CRUMBS {
            break;
        }
        last = p;
        d += CRUMB_STEP;
    }
    out.reverse();
    out
}

fn nearest_floor(g: &Grid, c: (i32, i32)) -> Option<Pos> {
    for r in 0..=6i32 {
        let mut best: Option<(i32, Pos)> = None;
        for dz in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dz.abs()) != r {
                    continue;
                }
                let (x, z) = (c.0 + dx, c.1 + dz);
                if g.floor(x, z) {
                    let k = dx * dx + dz * dz;
                    if best.map_or(true, |b| k < b.0) {
                        best = Some((k, (x as usize, z as usize)));
                    }
                }
            }
        }
        if let Some((_, p)) = best {
            return Some(p);
        }
    }
    None
}

/// Where the shadow walks: your old breadcrumbs, laid down so that their end
/// lands on `beat`, snapped to floor and joined along the dream's own paths.
/// With no usable breadcrumbs it simply comes the long way round. Always ends
/// at `beat`, starts well away from where you start, and is made of floor.
pub fn route(g: &Grid, crumbs: &[(i16, i16)], player_start: Pos, beat: Pos) -> Vec<Pos> {
    let from_start = g.dists(player_start);
    let far_enough = |p: Pos| from_start[g.idx(p.0, p.1)] >= 12;
    let mut out: Vec<Pos> = vec![];
    if crumbs.len() >= 3 {
        let last = *crumbs.last().unwrap();
        let mut snapped: Vec<Pos> = vec![];
        for c in crumbs {
            let want = (beat.0 as i32 + (c.0 - last.0) as i32, beat.1 as i32 + (c.1 - last.1) as i32);
            if let Some(p) = nearest_floor(g, want) {
                if snapped.last() != Some(&p) {
                    snapped.push(p);
                }
            }
        }
        if snapped.last() != Some(&beat) {
            snapped.push(beat);
        }
        for w in snapped.windows(2) {
            if let Some(path) = g.path(w[0], w[1]) {
                for p in path {
                    if out.last() != Some(&p) {
                        out.push(p);
                    }
                }
            }
        }
    }
    // Keep the end of the walk, starting where you are not.
    if let Some(i) = out.iter().position(|p| far_enough(*p)) {
        out.drain(..i);
    } else {
        out.clear();
    }
    if out.len() < 6 {
        // The long way round: from the farthest cell within a walk of the beat.
        out.clear();
        let from_beat = g.dists(beat);
        let mut cand: Vec<(i32, Pos)> = (0..from_beat.len()).filter(|&i| from_beat[i] >= 8 && from_beat[i] <= 40).map(|i| (from_beat[i], (i % g.w, i / g.w))).filter(|(_, p)| far_enough(*p)).collect();
        cand.sort_by_key(|(d, p)| (-*d, p.1, p.0));
        if let Some((_, from)) = cand.first() {
            out = g.path(*from, beat).unwrap_or_default();
        }
    }
    if out.last() != Some(&beat) {
        out.push(beat);
    }
    if out.len() > 80 {
        out.drain(..out.len() - 80);
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Standing where it will start walking.
    Waiting,
    Walking,
    /// At the beat, facing it.
    Standing,
    Fading,
    Gone,
}

#[derive(Clone, Debug)]
pub struct Shadow {
    pub route: Vec<Pos>,
    pub i: usize,
    pub pos: Vec3,
    pub face: f32,
    pub state: State,
    /// Opacity 1..0.
    pub fade: f32,
    pub age: f32,
    /// The last dream's shadow does not run from you.
    pub stays: bool,
    pub seen: bool,
}

fn at(c: Pos) -> Vec3 {
    let (x, z) = crate::dream::Dream::center(c);
    Vec3::new(x, 0.0, z)
}

impl Shadow {
    pub fn walker(route: Vec<Pos>) -> Shadow {
        let pos = at(route[0]);
        Shadow { route, i: 1, pos, face: 0.0, state: State::Waiting, fade: 1.0, age: 0.0, stays: false, seen: false }
    }

    /// The shadow of the last dream: standing by the note, staying.
    pub fn standing(cell: Pos, face: f32) -> Shadow {
        Shadow { route: vec![cell], i: 1, pos: at(cell), face, state: State::Standing, fade: 1.0, age: 0.0, stays: true, seen: false }
    }

    pub fn visible(&self) -> bool {
        self.state != State::Gone && self.fade > 0.0
    }

    /// One step. Returns the motes it leaves behind, once, when it goes.
    pub fn update(&mut self, dt: f32, player: Vec3) -> Option<Vec<Vec3>> {
        self.age += dt;
        let d = Vec3::new(self.pos.x - player.x, 0.0, self.pos.z - player.z).length();
        match self.state {
            State::Waiting => {
                if self.age > 1.5 {
                    self.state = State::Walking;
                }
            }
            State::Walking => {
                let to = at(self.route[self.i.min(self.route.len() - 1)]) - self.pos;
                let len = to.length();
                let step = SPEED * dt;
                if len <= step.max(0.05) {
                    self.pos = at(self.route[self.i.min(self.route.len() - 1)]);
                    self.i += 1;
                    if self.i >= self.route.len() {
                        self.state = State::Standing;
                    }
                } else {
                    let dir = to / len;
                    self.pos += dir * step;
                    self.face = dir.x.atan2(dir.z);
                }
            }
            State::Standing | State::Fading | State::Gone => {}
        }
        if !self.stays && matches!(self.state, State::Waiting | State::Walking | State::Standing) && d < SHY {
            self.state = State::Fading;
        }
        if self.state == State::Fading {
            self.fade -= dt / FADE_SECS;
            if self.fade <= 0.0 {
                self.fade = 0.0;
                self.state = State::Gone;
                return Some(self.trail());
            }
        }
        None
    }

    /// Motes along the way it was going (or, at the end of the way, a small ring).
    pub fn trail(&self) -> Vec<Vec3> {
        let mut pts = vec![self.pos];
        for c in self.route.iter().skip(self.i.min(self.route.len())) {
            pts.push(at(*c));
        }
        let mut out = vec![];
        if pts.len() >= 3 {
            let mut carry = 0.0;
            for w in pts.windows(2) {
                let seg = (w[1] - w[0]).length();
                let mut s = carry;
                while s < seg && out.len() < 16 {
                    out.push(w[0].lerp(w[1], s / seg.max(1e-4)));
                    s += 1.5;
                }
                carry = s - seg;
            }
        } else {
            for k in 0..8 {
                let a = k as f32 / 8.0 * std::f32::consts::TAU;
                out.push(self.pos + Vec3::new(a.cos() * 1.1, 0.0, a.sin() * 1.1));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dream::{generate, Dream, Theme, ALL_THEMES};

    #[test]
    fn it_comes_more_often_as_the_acts_go_on() {
        let mut n = [0u32; 4];
        for s in 0..400u64 {
            for (act, slot) in n.iter_mut().enumerate() {
                *slot += appears(7, s * 13 + 1, act) as u32;
            }
        }
        assert!(n[0] < n[1] && n[1] < n[2] && n[2] < n[3], "{n:?}");
        assert!(n[0] > 0 && n[3] < 400, "never always, never never: {n:?}");
        assert_eq!(appears(7, 99, 2), appears(7, 99, 2), "a save decides the same way every time");
    }

    #[test]
    fn breadcrumbs_record_and_export_the_walked_path() {
        let start = Vec3::new(10.0, 0.0, 10.0);
        let mut t = recorder(start);
        for k in 1..=60 {
            t.record(start + Vec3::new(k as f32 * 0.5, 0.0, 0.0));
        }
        let c = export(&t, start);
        assert!(c.len() >= 5, "{c:?}");
        assert_eq!(c.first().copied(), Some((0, 0)), "oldest first, from the start");
        assert!(c.last().unwrap().0 >= 14, "{c:?}");
        assert!(c.len() <= MAX_CRUMBS);
        assert!(c.windows(2).all(|w| w[1].0 >= w[0].0));
    }

    #[test]
    fn the_route_is_floor_joined_ends_on_the_beat_and_starts_far_from_you() {
        for (i, t) in ALL_THEMES.iter().enumerate().take(30) {
            let d = generate(*t, 4, 311 + i as u64, false, false);
            let beat = d.portal;
            let dist = d.grid.dists(d.start);
            // Old crumbs: a line of cells out from the start.
            let crumbs: Vec<(i16, i16)> = (0..12).map(|k| (k as i16 * 2, (k as i16 % 3))).collect();
            for cr in [&crumbs[..], &[][..]] {
                let r = route(&d.grid, cr, d.start, beat);
                assert!(r.len() >= 2, "{t:?}");
                assert_eq!(*r.last().unwrap(), beat);
                assert!(r.iter().all(|p| d.grid.floor(p.0 as i32, p.1 as i32)), "{t:?}: off the floor");
                assert!(r.windows(2).all(|w| (w[0].0 as i32 - w[1].0 as i32).abs() + (w[0].1 as i32 - w[1].1 as i32).abs() <= 2), "{t:?}: a gap in the walk");
                assert!(dist[d.grid.idx(r[0].0, r[0].1)] >= 12 || r.len() <= 2, "{t:?}: it starts right beside you");
            }
        }
    }

    #[test]
    fn it_walks_to_the_beat_and_stands_there() {
        let d = generate(Theme::Garden, 4, 5, false, false);
        let r = route(&d.grid, &[], d.start, d.portal);
        let mut s = Shadow::walker(r);
        let far = Vec3::new(9999.0, 0.0, 9999.0);
        for _ in 0..60 * 400 {
            s.update(1.0 / 60.0, far);
        }
        assert_eq!(s.state, State::Standing);
        assert!((s.pos - at(d.portal)).length() < 0.3);
    }

    #[test]
    fn come_close_and_it_fades_leaving_a_trail_of_motes() {
        let d = generate(Theme::Garden, 4, 5, false, false);
        let r = route(&d.grid, &[], d.start, d.portal);
        let mut s = Shadow::walker(r);
        let far = Vec3::new(9999.0, 0.0, 9999.0);
        for _ in 0..120 {
            assert!(s.update(1.0 / 60.0, far).is_none());
        }
        assert!(s.visible());
        let near = s.pos + Vec3::new(3.0, 0.0, 0.0);
        let mut motes = None;
        for _ in 0..120 {
            if let Some(m) = s.update(1.0 / 60.0, near) {
                motes = Some(m);
            }
        }
        assert_eq!(s.state, State::Gone);
        assert!(!s.visible());
        assert!(motes.expect("it leaves motes").len() >= 3);
    }

    #[test]
    fn the_last_shadow_stays_when_you_come_close() {
        let mut s = Shadow::standing((10, 4), 0.0);
        for _ in 0..300 {
            s.update(1.0 / 60.0, s.pos + Vec3::new(1.5, 0.0, 0.0));
        }
        assert_eq!(s.state, State::Standing);
        assert_eq!(s.fade, 1.0);
        let _ = Dream::center((0, 0));
    }
}
