//! Can the street be finished? A flood-fill over where the lamplighter can stand, using the real
//! sim: from each spot, try walking, jumping (three heights), gliding, kicking off walls, dropping
//! through planks and climbing, and note every lamp, evening, oil, lever and exit touched on the way.

use std::collections::{HashSet, VecDeque};

use crate::input::{Input, Key};
use crate::level::{Level, Tile, T};
use crate::sim::{Abilities, Anchor, Event, Sim, BODY_H};

#[derive(Debug, Default, Clone)]
pub struct Report {
    pub nodes: usize,
    pub lamps: Vec<bool>,
    pub evenings: Vec<bool>,
    pub oils: Vec<bool>,
    pub levers: Vec<bool>,
    pub exit: bool,
    pub people: Vec<bool>,
    pub notes: Vec<bool>,
    pub spots: Vec<(i32, i32)>,
    /// Every move the flood-fill found, as (from, to) spot keys.
    pub edges: Vec<((i32, i32), (i32, i32))>,
}

impl Report {
    pub fn lamps_ok(&self) -> usize {
        self.lamps.iter().filter(|b| **b).count()
    }
    pub fn missing(&self, lv: &Level) -> Vec<String> {
        let mut m = Vec::new();
        for (i, ok) in self.lamps.iter().enumerate() {
            if !ok {
                m.push(format!("lamp {i} at tile ({},{})", lv.lamps[i].tx, lv.lamps[i].ty));
            }
        }
        for (i, ok) in self.evenings.iter().enumerate() {
            if !ok {
                m.push(format!("evening {i} at tile ({},{})", lv.evenings[i].tx, lv.evenings[i].ty));
            }
        }
        for (i, ok) in self.oils.iter().enumerate() {
            if !ok {
                m.push(format!("oil {i} at tile ({},{})", lv.oils[i].tx, lv.oils[i].ty));
            }
        }
        for (i, ok) in self.levers.iter().enumerate() {
            if !ok {
                m.push(format!("lever {i} at tile ({},{})", lv.levers[i].tx, lv.levers[i].ty));
            }
        }
        for (i, ok) in self.people.iter().enumerate() {
            if !ok {
                m.push(format!("person {i}"));
            }
        }
        for (i, ok) in self.notes.iter().enumerate() {
            if !ok {
                m.push(format!("note {i}"));
            }
        }
        if !self.exit {
            m.push("exit".into());
        }
        m
    }
}

/// Movers become planks at both ends of their travel.
fn static_copy(lv: &Level) -> Level {
    let mut l = lv.clone();
    for m in &lv.movers {
        for (x, y) in [(m.x, m.y), (m.x + m.dx, m.y + m.dy)] {
            for k in 0..(m.w.round() as i32) {
                let (tx, ty) = ((x.round() as i32) + k, y.round() as i32);
                if tx >= 0 && tx < l.w && ty >= 0 && ty < l.h {
                    let i = (ty * l.w + tx) as usize;
                    if l.tiles[i] == Tile::Air {
                        l.tiles[i] = Tile::OneWay;
                    }
                }
            }
        }
    }
    l.movers.clear();
    l
}

struct Ctx {
    sim: Sim,
    rep: Report,
}

fn inp(held: &[Key], pressed: &[Key]) -> Input {
    Input { held: held.to_vec(), pressed: pressed.to_vec(), ..Default::default() }
}

impl Ctx {
    fn mark(&mut self) {
        let s = &self.sim;
        let (px, py) = (s.p.x, s.p.y);
        let (hx, hy) = (px, py - 8.0);
        for i in 0..s.lamps.len() {
            let (lx, ly) = s.lamp_pos(i);
            if ((hx - lx).powi(2) + (hy - ly).powi(2)).sqrt() <= 21.0 {
                self.rep.lamps[i] = true;
            }
        }
        for (i, sp) in s.lv.evenings.iter().enumerate() {
            let (x, y) = (sp.tx as f32 * T as f32 + 4.0, sp.ty as f32 * T as f32 + 4.0);
            if (px - x).abs() < 9.0 && (py - 6.0 - y).abs() < 12.0 {
                self.rep.evenings[i] = true;
            }
        }
        for (i, sp) in s.lv.oils.iter().enumerate() {
            let (x, y) = (sp.tx as f32 * T as f32 + 4.0, sp.ty as f32 * T as f32 + 4.0);
            if (px - x).abs() < 9.0 && (py - 6.0 - y).abs() < 12.0 {
                self.rep.oils[i] = true;
            }
        }
        for (i, lv) in s.lv.levers.iter().enumerate() {
            let (x, y) = (lv.tx as f32 * T as f32 + 4.0, (lv.ty + 1) as f32 * T as f32);
            if (px - x).abs() < 12.0 && (py - y).abs() < 14.0 {
                self.rep.levers[i] = true;
            }
        }
        for (i, pe) in s.lv.people.iter().enumerate() {
            let (x, y) = (pe.tx as f32 * T as f32 + 4.0, (pe.ty + 1) as f32 * T as f32);
            if (px - x).abs() < 20.0 && (py - y).abs() < 14.0 {
                self.rep.people[i] = true;
            }
        }
        for (i, (sp, _)) in s.lv.notes.iter().enumerate() {
            let (x, y) = (sp.tx as f32 * T as f32 + 4.0, (sp.ty + 1) as f32 * T as f32);
            if (px - x).abs() < 14.0 && (py - y).abs() < 14.0 {
                self.rep.notes[i] = true;
            }
        }
        let e = &s.lv.exit;
        let (x, y) = (e.tx as f32 * T as f32 + 4.0, (e.ty + 1) as f32 * T as f32);
        if (px - x).abs() < 9.0 && (py - y).abs() < 14.0 {
            self.rep.exit = true;
        }
    }

    fn reset(&mut self, x: f32, y: f32) {
        let p = &mut self.sim.p;
        p.x = x;
        p.y = y;
        p.vx = 0.0;
        p.vy = 0.0;
        p.on_ground = true;
        p.climbing = false;
        p.gliding = false;
        p.wall = 0.0;
        p.coyote = 0.0;
        p.buffer = 0.0;
        p.hurt_t = 0.0;
        p.lighting = None;
        p.flame = 100.0;
        p.glide_left = 1.9;
        p.drop_t = 0.0;
        p.ride = None;
        self.sim.events.clear();
        self.sim.vents_forced = true;
    }

    fn step(&mut self, i: &Input) -> bool {
        self.sim.p.flame = 100.0;
        self.sim.update(i);
        self.mark();
        !self.sim.events.iter().any(|e| matches!(e, Event::Gutter(_)))
    }

    fn settled(&self) -> bool {
        self.sim.p.on_ground && self.sim.p.vy.abs() < 1.0
    }

    /// Run `run` frames walking `dir`, optionally jump (hold, air dir, glide). Returns where it came to rest.
    fn trial(&mut self, from: (f32, f32), dir: i32, run: usize, jump: Option<(usize, i32, bool, bool)>, drop: bool) -> Option<(f32, f32)> {
        self.reset(from.0, from.1);
        let key = |d: i32| -> Vec<Key> { if d < 0 { vec![Key::Left] } else if d > 0 { vec![Key::Right] } else { vec![] } };
        for _ in 0..run {
            if !self.step(&inp(&key(dir), &[])) {
                return None;
            }
        }
        let mut frames = 0;
        match jump {
            None => {
                if drop {
                    let mut h = key(dir);
                    h.push(Key::Down);
                    h.push(Key::Jump);
                    if !self.step(&inp(&h, &[Key::Jump])) {
                        return None;
                    }
                }
            }
            Some((hold, air_dir, glide, spam)) => {
                let mut h = key(air_dir);
                h.push(Key::Jump);
                if !self.step(&inp(&h, &[Key::Jump])) {
                    return None;
                }
                for f in 0..420 {
                    frames = f;
                    let mut held = key(air_dir);
                    let mut pressed = vec![];
                    if f < hold || (glide && f > 0) {
                        held.push(Key::Jump);
                    }
                    if spam && self.sim.p.wall != 0.0 && f % 5 == 0 {
                        pressed.push(Key::Jump);
                        held.push(Key::Jump);
                    }
                    if !self.step(&inp(&held, &pressed)) {
                        return None;
                    }
                    if self.sim.p.on_ground && f > 3 {
                        break;
                    }
                }
            }
        }
        // Settle: walking off a ledge or a drop falls until it lands.
        for _ in 0..400 {
            if self.settled() && frames >= 0 {
                break;
            }
            if !self.step(&inp(&[], &[])) {
                return None;
            }
        }
        if !self.settled() {
            return None;
        }
        Some((self.sim.p.x, self.sim.p.y))
    }

    /// Climb up or down a ladder from here.
    fn climb(&mut self, from: (f32, f32), up: bool) -> Option<(f32, f32)> {
        self.reset(from.0, from.1);
        let k = if up { Key::Up } else { Key::Down };
        for _ in 0..260 {
            if !self.step(&inp(&[k], &[])) {
                return None;
            }
        }
        for _ in 0..200 {
            if self.settled() && !self.sim.p.climbing {
                break;
            }
            if !self.step(&inp(&[], &[])) {
                return None;
            }
        }
        if self.settled() { Some((self.sim.p.x, self.sim.p.y)) } else { None }
    }

    /// Sparks from here: mark lamps they would light.
    fn sparks(&mut self, from: (f32, f32)) {
        for face in [-1.0f32, 1.0] {
            for ay in [-0.8f32, 0.0, 0.8] {
                let n = (1.0 + ay * ay).sqrt();
                let (mut x, mut y) = (from.0 + face * 5.0, from.1 - 9.0);
                let (vx, vy) = (face / n * 190.0, ay / n * 190.0);
                for _ in 0..45 {
                    x += vx / 60.0;
                    y += vy / 60.0;
                    if self.sim.solid((x / T as f32).floor() as i32, (y / T as f32).floor() as i32) {
                        break;
                    }
                    for i in 0..self.sim.lamps.len() {
                        let (lx, ly) = self.sim.lamp_pos(i);
                        if (lx - x).abs() < 9.0 && (ly - y).abs() < 12.0 {
                            self.rep.lamps[i] = true;
                        }
                    }
                }
            }
        }
    }
}

pub fn analyse(lv: &Level, ab: Abilities) -> Report {
    let mut lv = static_copy(lv);
    // Without the Hush, and with every story trigger quiet.
    lv.creepers.clear();
    lv.wisps.clear();
    lv.boss = None;
    lv.chase = None;
    lv.zones.clear();
    let mut doors_open = [false; 4];
    let mut gate_open = false;
    let mut last: Option<Report> = None;
    for _round in 0..6 {
        let mut sim = Sim::new(lv.clone(), ab);
        sim.doors = doors_open;
        sim.gate_open = gate_open;
        sim.lv.need = if gate_open { 0 } else { usize::MAX };
        let rep = Report {
            nodes: 0,
            lamps: vec![false; lv.lamps.len()],
            evenings: vec![false; lv.evenings.len()],
            oils: vec![false; lv.oils.len()],
            levers: vec![false; lv.levers.len()],
            exit: false,
            people: vec![false; lv.people.len()],
            notes: vec![false; lv.notes.len()],
            spots: vec![],
            edges: vec![],
        };
        let mut cx = Ctx { sim, rep };
        let start = (lv.start.tx as f32 * T as f32 + 4.0, (lv.start.ty + 1) as f32 * T as f32);
        let key = |p: (f32, f32)| ((p.0 / 3.0).round() as i32, p.1.round() as i32);
        let mut seen: HashSet<(i32, i32)> = HashSet::new();
        let mut edges: Vec<((i32, i32), (i32, i32))> = Vec::new();
        let mut q: VecDeque<(f32, f32)> = VecDeque::new();
        seen.insert(key(start));
        q.push_back(start);
        let mut count = 0;
        while let Some(n) = q.pop_front() {
            count += 1;
            if count > 6000 {
                break;
            }
            let mut found: Vec<(f32, f32)> = Vec::new();
            cx.reset(n.0, n.1);
            cx.mark();
            if ab.spark {
                cx.sparks(n);
            }
            for dir in [-1i32, 0, 1] {
                for run in if dir == 0 { vec![0usize] } else { vec![0usize, 6, 20, 48] } {
                    if let Some(p) = cx.trial(n, dir, run, None, false) {
                        found.push(p);
                    }
                    if dir != 0 && run == 0 {
                        // Step off a plank.
                        if let Some(p) = cx.trial(n, dir, 0, None, true) {
                            found.push(p);
                        }
                    }
                    if dir == 0 && run == 0 {
                        if let Some(p) = cx.trial(n, 0, 0, None, true) {
                            found.push(p);
                        }
                    }
                    for hold in [5usize, 11, 40] {
                        for air in [-1i32, 0, 1] {
                            if dir == 0 && air == 0 && hold != 40 {
                                continue;
                            }
                            for glide in if ab.glide { vec![false, true] } else { vec![false] } {
                                let spam = ab.wall;
                                if let Some(p) = cx.trial(n, dir, run, Some((hold, air, glide, spam)), false) {
                                    found.push(p);
                                }
                            }
                        }
                    }
                }
            }
            for up in [true, false] {
                let near = {
                    let (tx, ty) = ((n.0 / T as f32).floor() as i32, ((n.1 - 5.0) / T as f32).floor() as i32);
                    let below = (n.1 / T as f32).floor() as i32;
                    cx.sim.lv.tile(tx, ty) == Tile::Ladder || cx.sim.lv.tile(tx, below) == Tile::Ladder
                };
                if near {
                    if let Some(p) = cx.climb(n, up) {
                        found.push(p);
                    }
                }
            }
            for p in found {
                edges.push((key(n), key(p)));
                if p.1 < -40.0 || p.1 > lv.px_h() + 20.0 {
                    continue;
                }
                if seen.insert(key(p)) {
                    q.push_back(p);
                }
            }
        }
        let mut rep = cx.rep;
        rep.nodes = seen.len();
        rep.edges = edges;
        rep.spots = seen.iter().map(|k| (k.0 * 3, k.1)).collect();
        let _ = BODY_H;
        let _ = Anchor { x: 0.0, y: 0.0 };
        // Open any door whose lever can be reached, and the gate if the quota is met.
        let mut changed = false;
        for (i, l) in lv.levers.iter().enumerate() {
            if rep.levers[i] && !doors_open[(l.door as usize).min(3)] {
                doors_open[(l.door as usize).min(3)] = true;
                changed = true;
            }
        }
        if rep.lamps_ok() >= lv.need && !gate_open {
            gate_open = true;
            changed = true;
        }
        last = Some(rep);
        if !changed {
            break;
        }
    }
    last.unwrap()
}

/// Spots you can reach but cannot leave toward the exit: dead ends and one-way pits.
/// Returns (spot, pixel x, pixel y) for each. The exit region is wherever the exit can be touched.
pub fn traps(lv: &Level, rep: &Report) -> Vec<(i32, i32)> {
    use std::collections::HashMap;
    let e = &lv.exit;
    let (ex, ey) = (e.tx as f32 * T as f32 + 4.0, (e.ty + 1) as f32 * T as f32);
    let mut rev: HashMap<(i32, i32), Vec<(i32, i32)>> = HashMap::new();
    for (a, b) in &rep.edges {
        rev.entry(*b).or_default().push(*a);
    }
    let mut good: HashSet<(i32, i32)> = HashSet::new();
    let mut q = VecDeque::new();
    for k in &rep.spots {
        let (x, y) = (k.0 as f32, k.1 as f32);
        if (x - ex).abs() < 9.0 && (y - ey).abs() < 14.0 {
            good.insert((k.0 / 3, k.1));
            q.push_back((k.0 / 3, k.1));
        }
    }
    while let Some(n) = q.pop_front() {
        if let Some(v) = rev.get(&n) {
            for a in v {
                if good.insert(*a) {
                    q.push_back(*a);
                }
            }
        }
    }
    rep.spots.iter().filter(|k| !good.contains(&(k.0 / 3, k.1))).copied().collect()
}
