//! The grafting bench, windowless: cells on a hex board, arms on mounts, a program of
//! one instruction per arm per cycle. Everything here is deterministic so a run can be
//! recorded once and played back, scrubbed and scored.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::hex::{arc, h, Hex, DIRS};

pub const MAX_CYCLES: u32 = 600;
/// Cycles a cell must rest on a sun or frost tile before it changes.
pub const RIPEN: u8 = 2;
pub const MAX_COLS: usize = 96;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
pub enum Kind {
    Root,
    Sap,
    Leaf,
    Fruit,
    Bark,
    Heart,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Root => "ROOT",
            Kind::Sap => "SAP",
            Kind::Leaf => "LEAF",
            Kind::Fruit => "FRUIT",
            Kind::Bark => "BARK",
            Kind::Heart => "HEART",
        }
    }
    /// What a sun tile turns it into.
    pub fn ripened(self) -> Kind {
        match self {
            Kind::Sap => Kind::Leaf,
            Kind::Leaf => Kind::Fruit,
            k => k,
        }
    }
    /// What a frost tile turns it into.
    pub fn chilled(self) -> Kind {
        match self {
            Kind::Fruit => Kind::Leaf,
            Kind::Leaf => Kind::Sap,
            k => k,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
pub enum Instr {
    /// A blank slot; it does not stretch the program.
    Empty,
    Wait,
    RotL,
    RotR,
    Ext,
    Ret,
    TwistL,
    TwistR,
    Grab,
    Drop,
    Graft,
    Sever,
}

impl Instr {
    /// The palette, in the order of the number keys.
    pub const PALETTE: [Instr; 11] = [Instr::RotL, Instr::RotR, Instr::Ext, Instr::Ret, Instr::TwistL, Instr::TwistR, Instr::Grab, Instr::Drop, Instr::Graft, Instr::Sever, Instr::Wait];

    pub fn name(self) -> &'static str {
        match self {
            Instr::Empty => "BLANK",
            Instr::Wait => "WAIT",
            Instr::RotL => "SWING LEFT",
            Instr::RotR => "SWING RIGHT",
            Instr::Ext => "EXTEND",
            Instr::Ret => "RETRACT",
            Instr::TwistL => "TWIST LEFT",
            Instr::TwistR => "TWIST RIGHT",
            Instr::Grab => "GRAB",
            Instr::Drop => "DROP",
            Instr::Graft => "GRAFT",
            Instr::Sever => "SEVER",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Instr::Empty => "Nothing here.",
            Instr::Wait => "Do nothing this cycle. Counts toward the loop length.",
            Instr::RotL => "Swing the arm 60 degrees anticlockwise about its mount. Carries what it holds.",
            Instr::RotR => "Swing the arm 60 degrees clockwise about its mount. Carries what it holds.",
            Instr::Ext => "Reach one hex further along the arm.",
            Instr::Ret => "Pull one hex back toward the mount.",
            Instr::TwistL => "Turn the held cutting 60 degrees anticlockwise about the hand.",
            Instr::TwistR => "Turn the held cutting 60 degrees clockwise about the hand.",
            Instr::Grab => "Take the cell under the hand and everything bonded to it.",
            Instr::Drop => "Let go.",
            Instr::Graft => "Bond the cell under the hand to every cell next to it.",
            Instr::Sever => "Cut every bond on the cell under the hand.",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            Instr::Empty => " ",
            Instr::Wait => "W",
            Instr::RotL => "<",
            Instr::RotR => ">",
            Instr::Ext => "+",
            Instr::Ret => "-",
            Instr::TwistL => "(",
            Instr::TwistR => ")",
            Instr::Grab => "G",
            Instr::Drop => "D",
            Instr::Graft => "X",
            Instr::Sever => "/",
        }
    }

    pub fn cost(self) -> u32 {
        match self {
            Instr::Empty | Instr::Wait => 0,
            Instr::Graft | Instr::Sever => 2,
            _ => 1,
        }
    }
}

pub fn arm_price(reach: u8) -> u32 {
    match reach {
        0 => 0,
        1 => 10,
        2 => 20,
        _ => 30,
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub cells: Vec<(Hex, Kind)>,
    pub bonds: Vec<(usize, usize)>,
}

impl Shape {
    /// Cells with a bond between every adjacent pair.
    pub fn solid(cells: &[(i32, i32, Kind)]) -> Shape {
        let cs: Vec<(Hex, Kind)> = cells.iter().map(|&(q, r, k)| (h(q, r), k)).collect();
        let mut bonds = Vec::new();
        for i in 0..cs.len() {
            for j in i + 1..cs.len() {
                if cs[i].0.adjacent(cs[j].0) {
                    bonds.push((i, j));
                }
            }
        }
        Shape { cells: cs, bonds }
    }

    /// Cells with exactly these bonds.
    pub fn with_bonds(cells: &[(i32, i32, Kind)], bonds: &[(usize, usize)]) -> Shape {
        Shape { cells: cells.iter().map(|&(q, r, k)| (h(q, r), k)).collect(), bonds: bonds.to_vec() }
    }

    /// A straight bonded line starting at the origin going along direction `dir`.
    pub fn line(kinds: &[Kind], dir: usize) -> Shape {
        let cells: Vec<(Hex, Kind)> = kinds.iter().enumerate().map(|(i, &k)| (DIRS[dir % 6] * i as i32, k)).collect();
        let bonds = (1..cells.len()).map(|i| (i - 1, i)).collect();
        Shape { cells, bonds }
    }

    pub fn one(k: Kind) -> Shape {
        Shape { cells: vec![(h(0, 0), k)], bonds: vec![] }
    }

    pub fn len(&self) -> usize {
        self.cells.len()
    }

    pub fn shifted(mut self, q: i32, r: i32) -> Shape {
        for c in &mut self.cells {
            c.0 = c.0 + h(q, r);
        }
        self
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Feeder {
    pub shape: Shape,
    pub at: Hex,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Goal {
    pub shape: Shape,
    pub at: Hex,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Puzzle {
    pub id: String,
    pub title: String,
    pub chapter: usize,
    /// The order, as the client wrote it.
    pub blurb: String,
    /// A line for the log while the puzzle is open.
    pub tip: String,
    /// Set on the three last commissions: which ending plays it.
    pub finale: Option<String>,
    pub radius: i32,
    pub blocked: Vec<Hex>,
    pub sun: Vec<Hex>,
    pub frost: Vec<Hex>,
    pub mounts: Vec<Hex>,
    pub max_arms: usize,
    pub reaches: Vec<u8>,
    pub tools: Vec<Instr>,
    pub feeders: Vec<Feeder>,
    pub goals: Vec<Goal>,
    /// Arms already standing when the puzzle opens: (mount index, reach).
    pub preset: Vec<(usize, u8)>,
    /// The keeper's reference solution: arms (mount index, reach) and the ops.
    pub sol_arms: Vec<(usize, u8)>,
    pub solution: Vec<crate::plan::Op>,
    /// Cycles/cost/area that the archived keepers cluster around, (best, typical) each.
    pub ledger: [(u32, u32); 3],
}

impl Puzzle {
    pub fn on_board(&self, x: Hex) -> bool {
        x.ring() <= self.radius
    }
    pub fn is_mount(&self, x: Hex) -> bool {
        self.mounts.contains(&x)
    }
    pub fn allows(&self, i: Instr) -> bool {
        i == Instr::Empty || self.tools.contains(&i)
    }
    pub fn total_needed(&self) -> u32 {
        self.goals.iter().map(|g| g.count).sum()
    }
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Track {
    /// 0: no arm on this mount.
    pub reach: u8,
    pub steps: Vec<Instr>,
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Program {
    /// One track per mount of the puzzle.
    pub tracks: Vec<Track>,
}

impl Program {
    pub fn new(mounts: usize) -> Self {
        Self { tracks: vec![Track::default(); mounts] }
    }

    pub fn fit(&mut self, mounts: usize) {
        self.tracks.resize(mounts, Track::default());
    }

    /// Mount indices that have an arm.
    pub fn active(&self) -> Vec<usize> {
        (0..self.tracks.len()).filter(|&i| self.tracks[i].reach > 0).collect()
    }

    pub fn arm_count(&self) -> usize {
        self.tracks.iter().filter(|t| t.reach > 0).count()
    }

    /// Loop length: through the last slot that is not blank, in any active track.
    pub fn len(&self) -> usize {
        self.tracks.iter().filter(|t| t.reach > 0).map(|t| t.steps.iter().rposition(|&s| s != Instr::Empty).map_or(0, |p| p + 1)).max().unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn cost(&self) -> u32 {
        self.tracks.iter().filter(|t| t.reach > 0).map(|t| arm_price(t.reach) + t.steps.iter().map(|i| i.cost()).sum::<u32>()).sum()
    }

    pub fn get(&self, track: usize, col: usize) -> Instr {
        self.tracks.get(track).and_then(|t| t.steps.get(col)).copied().unwrap_or(Instr::Empty)
    }

    pub fn set(&mut self, track: usize, col: usize, i: Instr) {
        if track >= self.tracks.len() || col >= MAX_COLS {
            return;
        }
        let t = &mut self.tracks[track];
        if t.steps.len() <= col {
            if i == Instr::Empty {
                return;
            }
            t.steps.resize(col + 1, Instr::Empty);
        }
        t.steps[col] = i;
        while t.steps.last() == Some(&Instr::Empty) {
            t.steps.pop();
        }
    }

    pub fn insert_col(&mut self, track: usize, col: usize) {
        if let Some(t) = self.tracks.get_mut(track) {
            if col < t.steps.len() && t.steps.len() < MAX_COLS {
                t.steps.insert(col, Instr::Empty);
            }
        }
    }

    pub fn delete_col(&mut self, track: usize, col: usize) {
        if let Some(t) = self.tracks.get_mut(track) {
            if col < t.steps.len() {
                t.steps.remove(col);
            }
        }
    }

    /// Drop instructions the puzzle does not offer and arms it cannot mount.
    pub fn sanitize(&mut self, p: &Puzzle) {
        self.fit(p.mounts.len());
        for t in &mut self.tracks {
            if t.reach > 0 && !p.reaches.contains(&t.reach) {
                t.reach = *p.reaches.iter().filter(|&&r| r <= t.reach).max().unwrap_or(&p.reaches[0]);
            }
            for s in &mut t.steps {
                if !p.allows(*s) {
                    *s = Instr::Empty;
                }
            }
            while t.steps.last() == Some(&Instr::Empty) {
                t.steps.pop();
            }
        }
        let mut seen = 0;
        for t in &mut self.tracks {
            if t.reach > 0 {
                seen += 1;
                if seen > p.max_arms {
                    t.reach = 0;
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub id: u32,
    pub kind: Kind,
    pub pos: Hex,
    pub warm: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arm {
    pub mount: usize,
    pub base: Hex,
    pub reach: u8,
    pub dir: u8,
    pub ext: u8,
    pub held: Option<u32>,
}

impl Arm {
    pub fn hand(&self) -> Hex {
        self.base + DIRS[self.dir as usize % 6] * self.ext as i32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaultKind {
    Collision,
    Overreach,
    Tangle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fault {
    pub kind: FaultKind,
    /// Index into the active arms.
    pub arm: usize,
    pub at: Hex,
}

impl Fault {
    pub fn text(&self) -> &'static str {
        match self.kind {
            FaultKind::Collision => "CUTTING JAMMED",
            FaultKind::Overreach => "ARM OVERREACHED",
            FaultKind::Tangle => "TWO ARMS, ONE CUTTING",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MotionKind {
    Swing { pivot: Hex, steps: i32 },
    Slide { by: Hex },
    Twist { pivot: Hex, steps: i32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    pub arm: usize,
    pub ids: Vec<u32>,
    pub kind: MotionKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev {
    Grab(usize),
    Drop(usize),
    Graft(Hex),
    Sever(Hex),
    Deliver(usize),
    Spawn,
    Ripen(Hex),
    Chill(Hex),
}

#[derive(Clone, Debug, Default)]
pub struct StepOut {
    pub motions: Vec<Motion>,
    pub events: Vec<Ev>,
}

#[derive(Clone, Debug)]
pub struct State {
    pub cells: Vec<Cell>,
    pub bonds: BTreeSet<(u32, u32)>,
    pub arms: Vec<Arm>,
    pub t: u32,
    pub delivered: Vec<u32>,
    pub next_id: u32,
    pub area: BTreeSet<Hex>,
}

fn ord(a: u32, b: u32) -> (u32, u32) {
    if a < b {
        (a, b)
    } else {
        (b, a)
    }
}

impl State {
    pub fn new(p: &Puzzle, prog: &Program) -> State {
        let arms = prog
            .active()
            .into_iter()
            .filter(|&i| i < p.mounts.len())
            .map(|i| Arm { mount: i, base: p.mounts[i], reach: prog.tracks[i].reach, dir: 0, ext: 1, held: None })
            .collect();
        let mut s = State { cells: vec![], bonds: BTreeSet::new(), arms, t: 0, delivered: vec![0; p.goals.len()], next_id: 1, area: BTreeSet::new() };
        s.spawn(p, &mut Vec::new());
        s.mark_area();
        s
    }

    pub fn done(&self, p: &Puzzle) -> bool {
        !p.goals.is_empty() && p.goals.iter().enumerate().all(|(i, g)| self.delivered[i] >= g.count)
    }

    pub fn cell(&self, id: u32) -> Option<&Cell> {
        self.cells.iter().find(|c| c.id == id)
    }

    pub fn cell_at(&self, x: Hex) -> Option<&Cell> {
        self.cells.iter().find(|c| c.pos == x)
    }

    fn adjacency(&self) -> HashMap<u32, Vec<u32>> {
        let mut m: HashMap<u32, Vec<u32>> = HashMap::new();
        for &(a, b) in &self.bonds {
            m.entry(a).or_default().push(b);
            m.entry(b).or_default().push(a);
        }
        m
    }

    /// Ids of the molecule `id` belongs to.
    pub fn component(&self, id: u32) -> Vec<u32> {
        component_in(&self.adjacency(), id)
    }

    fn mark_area(&mut self) {
        for a in &self.arms {
            for k in 0..=a.ext as i32 {
                self.area.insert(a.base + DIRS[a.dir as usize % 6] * k);
            }
        }
        for c in &self.cells {
            self.area.insert(c.pos);
        }
    }

    fn spawn(&mut self, p: &Puzzle, ev: &mut Vec<Ev>) {
        for f in &p.feeders {
            if f.shape.cells.iter().any(|(o, _)| self.cell_at(f.at + *o).is_some()) {
                continue;
            }
            let base = self.next_id;
            for (o, k) in &f.shape.cells {
                self.cells.push(Cell { id: self.next_id, kind: *k, pos: f.at + *o, warm: 0 });
                self.next_id += 1;
            }
            for &(a, b) in &f.shape.bonds {
                self.bonds.insert(ord(base + a as u32, base + b as u32));
            }
            ev.push(Ev::Spawn);
        }
    }

    fn goal_match(&self, p: &Puzzle, adj: &HashMap<u32, Vec<u32>>, gi: usize) -> Option<Vec<u32>> {
        let g = &p.goals[gi];
        let first = g.at + g.shape.cells.first()?.0;
        let c0 = self.cell_at(first)?;
        let comp = component_in(adj, c0.id);
        if comp.len() != g.shape.cells.len() || self.arms.iter().any(|a| a.held.is_some_and(|x| comp.contains(&x))) {
            return None;
        }
        let mut want: Vec<(Hex, Kind)> = g.shape.cells.iter().map(|(o, k)| (g.at + *o, *k)).collect();
        let mut have: Vec<(Hex, Kind)> = comp.iter().map(|&i| {
            let c = self.cell(i).unwrap();
            (c.pos, c.kind)
        }).collect();
        want.sort_by_key(|x| (x.0, x.1 as u8));
        have.sort_by_key(|x| (x.0, x.1 as u8));
        if want != have {
            return None;
        }
        let mut wb: Vec<(Hex, Hex)> = g.shape.bonds.iter().map(|&(a, b)| norm(g.at + g.shape.cells[a].0, g.at + g.shape.cells[b].0)).collect();
        let mut hb: Vec<(Hex, Hex)> = self.bonds.iter().filter(|(a, _)| comp.contains(a)).map(|&(a, b)| norm(self.cell(a).unwrap().pos, self.cell(b).unwrap().pos)).collect();
        wb.sort();
        hb.sort();
        if wb != hb {
            return None;
        }
        Some(comp)
    }

    /// Runs one cycle. On a fault the state is left as it was.
    pub fn step(&mut self, p: &Puzzle, ins: &[Instr]) -> Result<StepOut, Fault> {
        let mut s = self.clone();
        let out = s.step_inner(p, ins)?;
        *self = s;
        Ok(out)
    }

    fn step_inner(&mut self, p: &Puzzle, ins: &[Instr]) -> Result<StepOut, Fault> {
        let mut out = StepOut::default();
        let adj = self.adjacency();
        let mut moved: HashMap<u32, Hex> = HashMap::new();
        let mut owner: HashMap<u32, usize> = HashMap::new();
        let mut sweeps: Vec<(u32, usize, Vec<Hex>)> = Vec::new();
        let mut poses: Vec<(u8, u8)> = self.arms.iter().map(|a| (a.dir, a.ext)).collect();
        for i in 0..self.arms.len() {
            let ins_i = ins.get(i).copied().unwrap_or(Instr::Empty);
            let a = self.arms[i].clone();
            let comp = a.held.map(|id| component_in(&adj, id)).unwrap_or_default();
            let mut swing = |steps: i32, pivot: Hex, kind_swing: bool, out: &mut StepOut| {
                if comp.is_empty() {
                    return;
                }
                for &id in &comp {
                    let pos = self.cell(id).unwrap().pos;
                    moved.insert(id, pos.rot_about(pivot, steps));
                    owner.insert(id, i);
                    sweeps.push((id, i, arc(pos, pivot, steps)));
                }
                let kind = if kind_swing { MotionKind::Swing { pivot, steps } } else { MotionKind::Twist { pivot, steps } };
                out.motions.push(Motion { arm: i, ids: comp.clone(), kind });
            };
            match ins_i {
                Instr::RotL | Instr::RotR => {
                    let st = if ins_i == Instr::RotL { -1 } else { 1 };
                    poses[i].0 = (a.dir as i32 + st).rem_euclid(6) as u8;
                    swing(st, a.base, true, &mut out);
                }
                Instr::TwistL | Instr::TwistR => {
                    let st = if ins_i == Instr::TwistL { -1 } else { 1 };
                    swing(st, a.hand(), false, &mut out);
                }
                Instr::Ext | Instr::Ret => {
                    let up = ins_i == Instr::Ext;
                    if (up && a.ext >= a.reach) || (!up && a.ext <= 1) {
                        return Err(Fault { kind: FaultKind::Overreach, arm: i, at: a.hand() });
                    }
                    poses[i].1 = if up { a.ext + 1 } else { a.ext - 1 };
                    let by = if up { DIRS[a.dir as usize % 6] } else { DIRS[a.dir as usize % 6] * -1 };
                    if !comp.is_empty() {
                        for &id in &comp {
                            moved.insert(id, self.cell(id).unwrap().pos + by);
                            owner.insert(id, i);
                        }
                        out.motions.push(Motion { arm: i, ids: comp.clone(), kind: MotionKind::Slide { by } });
                    }
                }
                _ => {}
            }
        }
        // Where everything ends up must be free ground.
        let mut seen: HashMap<Hex, u32> = HashMap::new();
        for c in &self.cells {
            let np = moved.get(&c.id).copied().unwrap_or(c.pos);
            let bad = !p.on_board(np) || p.blocked.contains(&np) || self.arms.iter().any(|a| a.base == np) || seen.insert(np, c.id).is_some();
            if bad {
                let arm = owner.get(&c.id).copied().or_else(|| seen.get(&np).and_then(|o| owner.get(o).copied())).unwrap_or(0);
                return Err(Fault { kind: FaultKind::Collision, arm, at: np });
            }
        }
        // And nothing may be in the way of a swing.
        let still: HashSet<Hex> = self.cells.iter().filter(|c| !moved.contains_key(&c.id)).map(|c| c.pos).collect();
        for (_, arm, hexes) in &sweeps {
            for x in hexes {
                if p.blocked.contains(x) || self.arms.iter().any(|a| a.base == *x) || still.contains(x) {
                    return Err(Fault { kind: FaultKind::Collision, arm: *arm, at: *x });
                }
            }
        }
        for c in &mut self.cells {
            if let Some(np) = moved.get(&c.id) {
                c.pos = *np;
            }
        }
        for (a, pose) in self.arms.iter_mut().zip(&poses) {
            a.dir = pose.0;
            a.ext = pose.1;
        }
        // Hands act.
        for i in 0..self.arms.len() {
            let ins_i = ins.get(i).copied().unwrap_or(Instr::Empty);
            let hand = self.arms[i].hand();
            match ins_i {
                Instr::Grab => {
                    if self.arms[i].held.is_none() {
                        if let Some(id) = self.cell_at(hand).map(|c| c.id) {
                            let comp = self.component(id);
                            let taken = self.arms.iter().any(|a| a.held.is_some_and(|x| comp.contains(&x)));
                            if !taken {
                                self.arms[i].held = Some(id);
                                out.events.push(Ev::Grab(i));
                            }
                        }
                    }
                }
                Instr::Drop => {
                    if self.arms[i].held.take().is_some() {
                        out.events.push(Ev::Drop(i));
                    }
                }
                Instr::Graft => {
                    if let Some(id) = self.cell_at(hand).map(|c| c.id) {
                        let mut any = false;
                        for n in hand.neighbors() {
                            if let Some(o) = self.cell_at(n).map(|c| c.id) {
                                any |= self.bonds.insert(ord(id, o));
                            }
                        }
                        if any {
                            out.events.push(Ev::Graft(hand));
                        }
                    }
                }
                Instr::Sever => {
                    if let Some(id) = self.cell_at(hand).map(|c| c.id) {
                        let before = self.bonds.len();
                        self.bonds.retain(|&(a, b)| a != id && b != id);
                        if self.bonds.len() != before {
                            out.events.push(Ev::Sever(hand));
                        }
                    }
                }
                _ => {}
            }
        }
        // One arm per molecule.
        let adj = self.adjacency();
        for i in 0..self.arms.len() {
            for j in 0..i {
                if let (Some(a), Some(b)) = (self.arms[i].held, self.arms[j].held) {
                    if component_in(&adj, a).contains(&b) {
                        return Err(Fault { kind: FaultKind::Tangle, arm: i, at: self.arms[i].hand() });
                    }
                }
            }
        }
        // Sun and frost.
        for c in &mut self.cells {
            let (sun, frost) = (p.sun.contains(&c.pos), p.frost.contains(&c.pos));
            let (up, down) = (c.kind.ripened() != c.kind, c.kind.chilled() != c.kind);
            if sun && up || frost && down {
                c.warm += 1;
                if c.warm >= RIPEN {
                    c.warm = 0;
                    if sun {
                        c.kind = c.kind.ripened();
                        out.events.push(Ev::Ripen(c.pos));
                    } else {
                        c.kind = c.kind.chilled();
                        out.events.push(Ev::Chill(c.pos));
                    }
                }
            } else {
                c.warm = 0;
            }
        }
        // Orders are filled.
        let adj = self.adjacency();
        for gi in 0..p.goals.len() {
            while let Some(comp) = self.goal_match(p, &adj_fresh(self, &adj), gi) {
                self.cells.retain(|c| !comp.contains(&c.id));
                self.bonds.retain(|&(a, b)| !comp.contains(&a) && !comp.contains(&b));
                self.delivered[gi] += 1;
                out.events.push(Ev::Deliver(gi));
            }
        }
        self.spawn(p, &mut out.events);
        self.t += 1;
        self.mark_area();
        Ok(out)
    }
}

// The adjacency changes when a molecule is delivered; rebuilding it keeps the loop honest.
fn adj_fresh(s: &State, _old: &HashMap<u32, Vec<u32>>) -> HashMap<u32, Vec<u32>> {
    s.adjacency()
}

fn norm(a: Hex, b: Hex) -> (Hex, Hex) {
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

fn component_in(adj: &HashMap<u32, Vec<u32>>, id: u32) -> Vec<u32> {
    let mut seen = vec![id];
    let mut q = VecDeque::from([id]);
    while let Some(x) = q.pop_front() {
        for &y in adj.get(&x).map(|v| v.as_slice()).unwrap_or(&[]) {
            if !seen.contains(&y) {
                seen.push(y);
                q.push_back(y);
            }
        }
    }
    seen
}

#[derive(Clone, Debug, PartialEq)]
pub struct CellSnap {
    pub id: u32,
    pub kind: Kind,
    pub pos: Hex,
    pub warm: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArmSnap {
    pub mount: usize,
    pub base: Hex,
    pub reach: u8,
    pub dir: u8,
    pub ext: u8,
    pub held: Option<u32>,
}

/// The board after a cycle, plus how it got there (for animation and sound).
#[derive(Clone, Debug)]
pub struct Frame {
    pub t: u32,
    pub cells: Vec<CellSnap>,
    pub bonds: Vec<(u32, u32)>,
    pub arms: Vec<ArmSnap>,
    pub motions: Vec<Motion>,
    pub events: Vec<Ev>,
    pub delivered: Vec<u32>,
    pub instrs: Vec<Instr>,
    /// Column of the program that ran to reach this frame.
    pub col: Option<usize>,
}

impl State {
    pub fn snapshot(&self, out: Option<StepOut>, instrs: Vec<Instr>, col: Option<usize>) -> Frame {
        let out = out.unwrap_or_default();
        Frame {
            t: self.t,
            cells: self.cells.iter().map(|c| CellSnap { id: c.id, kind: c.kind, pos: c.pos, warm: c.warm }).collect(),
            bonds: self.bonds.iter().copied().collect(),
            arms: self.arms.iter().map(|a| ArmSnap { mount: a.mount, base: a.base, reach: a.reach, dir: a.dir, ext: a.ext, held: a.held }).collect(),
            motions: out.motions,
            events: out.events,
            delivered: self.delivered.clone(),
            instrs,
            col,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Stats {
    pub cycles: u32,
    pub cost: u32,
    pub area: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Solved(Stats),
    Fault { t: u32, fault: Fault, col: usize },
    Timeout,
    Empty,
}

pub struct RunResult {
    pub frames: Vec<Frame>,
    pub outcome: Outcome,
}

/// The instructions each active arm runs at cycle `t`.
pub fn instrs_at(prog: &Program, t: u32) -> (Vec<Instr>, usize) {
    let l = prog.len().max(1);
    let col = t as usize % l;
    (prog.active().iter().map(|&i| prog.get(i, col)).collect(), col)
}

pub fn run(p: &Puzzle, prog: &Program) -> RunResult {
    let mut s = State::new(p, prog);
    let mut frames = vec![s.snapshot(None, vec![], None)];
    if prog.is_empty() || prog.arm_count() == 0 {
        return RunResult { frames, outcome: Outcome::Empty };
    }
    while s.t < MAX_CYCLES {
        let (ins, col) = instrs_at(prog, s.t);
        match s.step(p, &ins) {
            Ok(out) => {
                frames.push(s.snapshot(Some(out), ins, Some(col)));
                if s.done(p) {
                    let stats = Stats { cycles: s.t, cost: prog.cost(), area: s.area.len() as u32 };
                    return RunResult { frames, outcome: Outcome::Solved(stats) };
                }
            }
            Err(f) => return RunResult { frames, outcome: Outcome::Fault { t: s.t, fault: f, col } },
        }
    }
    RunResult { frames, outcome: Outcome::Timeout }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny() -> Puzzle {
        Puzzle {
            id: "t".into(),
            title: "T".into(),
            chapter: 0,
            blurb: String::new(),
            tip: String::new(),
            finale: None,
            radius: 2,
            blocked: vec![],
            sun: vec![],
            frost: vec![],
            mounts: vec![h(0, 0)],
            max_arms: 1,
            reaches: vec![1, 2],
            tools: Instr::PALETTE.to_vec(),
            feeders: vec![Feeder { shape: Shape::one(Kind::Sap), at: h(1, 0) }],
            goals: vec![Goal { shape: Shape::one(Kind::Sap), at: h(-1, 1), count: 1 }],
            preset: vec![],
            sol_arms: vec![],
            solution: vec![],
            ledger: [(1, 2); 3],
        }
    }

    fn prog(steps: &[Instr]) -> Program {
        Program { tracks: vec![Track { reach: 1, steps: steps.to_vec() }] }
    }

    #[test]
    fn carries_a_cell_and_fills_the_order() {
        use Instr::*;
        let p = tiny();
        // Hand starts on (1,0); swing right x2 reaches (-1,1).
        let r = run(&p, &prog(&[Grab, RotR, RotR, Drop]));
        match r.outcome {
            Outcome::Solved(s) => {
                assert_eq!(s.cycles, 4);
                assert_eq!(s.cost, 10 + 4);
            }
            o => panic!("{o:?}"),
        }
    }

    #[test]
    fn a_held_cell_hits_the_wall() {
        use Instr::*;
        let mut p = tiny();
        p.blocked.push(h(0, 1));
        let r = run(&p, &prog(&[Grab, RotR, RotR, Drop]));
        assert!(matches!(r.outcome, Outcome::Fault { fault: Fault { kind: FaultKind::Collision, .. }, .. }), "{:?}", r.outcome);
    }

    #[test]
    fn overreach_is_a_fault() {
        let p = tiny();
        let r = run(&p, &prog(&[Instr::Ext]));
        assert!(matches!(r.outcome, Outcome::Fault { fault: Fault { kind: FaultKind::Overreach, .. }, .. }));
    }

    #[test]
    fn graft_bonds_neighbours_and_sever_cuts() {
        use Instr::*;
        let mut p = tiny();
        p.feeders = vec![Feeder { shape: Shape::with_bonds(&[(1, 0, Kind::Sap), (0, 1, Kind::Leaf)], &[]), at: h(0, 0) }];
        p.mounts = vec![h(-2, 0)];
        let prog = Program { tracks: vec![Track { reach: 2, steps: vec![] }] };
        let _ = prog;
        let mut s = State::new(&p, &Program { tracks: vec![Track { reach: 1, steps: vec![] }] });
        assert!(s.bonds.is_empty());
        // Mount (-2,0): hand (-1,0). Put the first cell there by hand-editing for the test.
        s.cells[0].pos = h(-1, 0);
        s.cells[1].pos = h(-1, 1);
        s.step(&p, &[Graft]).unwrap();
        assert_eq!(s.bonds.len(), 1);
        s.step(&p, &[Sever]).unwrap();
        assert!(s.bonds.is_empty());
    }

    #[test]
    fn molecules_move_together_and_twist() {
        use Instr::*;
        let mut p = tiny();
        p.mounts = vec![h(0, 0)];
        p.feeders = vec![Feeder { shape: Shape::line(&[Kind::Root, Kind::Sap], 0), at: h(1, 0) }];
        p.goals = vec![Goal { shape: Shape::line(&[Kind::Root, Kind::Sap], 1), at: h(1, 0), count: 1 }];
        // Grab the root at (1,0), twist the pair a sixty-degree turn clockwise about the hand, drop.
        let r = run(&p, &prog(&[Grab, TwistR, Drop]));
        assert!(matches!(r.outcome, Outcome::Solved(_)), "{:?}", r.outcome);
    }

    #[test]
    fn sun_ripens_after_two_cycles() {
        use Instr::*;
        let mut p = tiny();
        p.sun = vec![h(1, 0)];
        p.goals = vec![Goal { shape: Shape::one(Kind::Leaf), at: h(1, 0), count: 1 }];
        let r = run(&p, &prog(&[Wait, Wait]));
        assert!(matches!(r.outcome, Outcome::Solved(Stats { cycles: 2, .. })), "{:?}", r.outcome);
    }

    #[test]
    fn two_arms_cannot_share_a_molecule() {
        use Instr::*;
        let mut p = tiny();
        p.mounts = vec![h(-2, 0), h(0, 1)];
        p.max_arms = 2;
        p.feeders = vec![Feeder { shape: Shape::one(Kind::Root), at: h(-1, 0) }, Feeder { shape: Shape::one(Kind::Sap), at: h(0, 0) }];
        let prog = Program { tracks: vec![Track { reach: 1, steps: vec![] }, Track { reach: 1, steps: vec![] }] };
        let mut s = State::new(&p, &prog);
        s.arms[1].dir = 4;
        s.step(&p, &[Grab, Grab]).unwrap();
        assert!(s.arms[0].held.is_some() && s.arms[1].held.is_some());
        let f = s.step(&p, &[Graft, Empty]).unwrap_err();
        assert_eq!(f.kind, FaultKind::Tangle);
    }

    #[test]
    fn program_length_ignores_trailing_blanks() {
        let mut pr = Program::new(2);
        pr.tracks[0].reach = 1;
        pr.set(0, 3, Instr::Grab);
        assert_eq!(pr.len(), 4);
        pr.set(0, 3, Instr::Empty);
        assert_eq!(pr.len(), 0);
        pr.set(0, 0, Instr::Wait);
        assert_eq!(pr.len(), 1);
    }
}
