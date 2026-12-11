//! The relay board: a grid of parts and wires, the nets they form, and the
//! tick-by-tick simulation.
//!
//! Signals are single bits (a relay is closed or open). Every part occupies
//! one cell and has an `rot` (0=E 1=S 2=W 3=N) that points its output.
//! Wires join all four sides of their cell; a bridge joins E-W and N-S as two
//! separate nets; touching sides of neighbouring cells are the same net.
//!
//! Timing: gates are instant, `Delay` and `Latch` answer on the next tick,
//! `Toggle` flips on the rising edge of its input in the same tick (a ratchet
//! relay), so a chain of toggles is a clean ripple counter.

use serde::{Deserialize, Serialize};

pub const BW: usize = 34;
pub const BH: usize = 17;

pub const DX: [i32; 4] = [1, 0, -1, 0];
pub const DY: [i32; 4] = [0, 1, 0, -1];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Empty,
    Wire,
    Bridge,
    Src,
    Not,
    And,
    Or,
    Xor,
    Nand,
    Nor,
    Delay,
    Latch,
    Toggle,
    /// Level input `i`: drives its east side. Fixed on the west edge.
    PortIn(u8),
    /// Level output rank `i`: reads its west side. Fixed on the east edge.
    PortOut(u8),
}

impl Kind {
    pub fn price(self) -> u32 {
        match self {
            Kind::Empty | Kind::Wire | Kind::PortIn(_) | Kind::PortOut(_) => 0,
            Kind::Bridge | Kind::Src | Kind::Not => 1,
            Kind::Nand | Kind::Nor => 2,
            Kind::And | Kind::Or | Kind::Delay => 3,
            Kind::Xor => 4,
            Kind::Latch => 5,
            Kind::Toggle => 6,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Empty => "ERASE",
            Kind::Wire => "WIRE",
            Kind::Bridge => "BRIDGE",
            Kind::Src => "BUS BAR",
            Kind::Not => "BREAK",
            Kind::And => "SERIES",
            Kind::Or => "PARALLEL",
            Kind::Xor => "EITHER",
            Kind::Nand => "NAND",
            Kind::Nor => "NOR",
            Kind::Delay => "SLOW RELAY",
            Kind::Latch => "LATCH",
            Kind::Toggle => "RATCHET",
            Kind::PortIn(_) => "INPUT",
            Kind::PortOut(_) => "RANK",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Kind::Empty => "REMOVE A PART OR WIRE",
            Kind::Wire => "CARRIES A SIGNAL TO ALL 4 SIDES",
            Kind::Bridge => "CROSSES E-W OVER N-S",
            Kind::Src => "ALWAYS HIGH",
            Kind::Not => "OUT = NOT IN (BACK)",
            Kind::And => "HIGH WHEN ALL INPUTS HIGH",
            Kind::Or => "HIGH WHEN ANY INPUT HIGH",
            Kind::Xor => "HIGH WHEN ODD INPUTS HIGH",
            Kind::Nand => "NOT AND",
            Kind::Nor => "NOT OR",
            Kind::Delay => "OUT = IN, ONE TICK LATE",
            Kind::Latch => "SET (LEFT) HOLDS, RESET (RIGHT) CLEARS",
            Kind::Toggle => "FLIPS WHEN IN RISES",
            Kind::PortIn(_) => "",
            Kind::PortOut(_) => "",
        }
    }

    /// Glyph letter shown on the board.
    pub fn glyph(self) -> &'static str {
        match self {
            Kind::Empty => " ",
            Kind::Wire => "+",
            Kind::Bridge => "#",
            Kind::Src => "1",
            Kind::Not => "!",
            Kind::And => "&",
            Kind::Or => "|",
            Kind::Xor => "^",
            Kind::Nand => "@",
            Kind::Nor => "~",
            Kind::Delay => "D",
            Kind::Latch => "L",
            Kind::Toggle => "T",
            Kind::PortIn(_) | Kind::PortOut(_) => " ",
        }
    }

    pub const PARTS: [Kind; 12] = [Kind::Wire, Kind::Bridge, Kind::Src, Kind::Not, Kind::And, Kind::Or, Kind::Xor, Kind::Nand, Kind::Nor, Kind::Delay, Kind::Latch, Kind::Toggle];

    /// Stable code for saves (ron's loose values lose enum names).
    pub fn code(self) -> u8 {
        match self {
            Kind::Empty => 0,
            Kind::Wire => 1,
            Kind::Bridge => 2,
            Kind::Src => 3,
            Kind::Not => 4,
            Kind::And => 5,
            Kind::Or => 6,
            Kind::Xor => 7,
            Kind::Nand => 8,
            Kind::Nor => 9,
            Kind::Delay => 10,
            Kind::Latch => 11,
            Kind::Toggle => 12,
            Kind::PortIn(_) | Kind::PortOut(_) => 0,
        }
    }

    pub fn from_code(c: u8) -> Kind {
        match c {
            1 => Kind::Wire,
            2 => Kind::Bridge,
            3 => Kind::Src,
            4 => Kind::Not,
            5 => Kind::And,
            6 => Kind::Or,
            7 => Kind::Xor,
            8 => Kind::Nand,
            9 => Kind::Nor,
            10 => Kind::Delay,
            11 => Kind::Latch,
            12 => Kind::Toggle,
            _ => Kind::Empty,
        }
    }

    pub fn is_logic(self) -> bool {
        matches!(self, Kind::Not | Kind::And | Kind::Or | Kind::Xor | Kind::Nand | Kind::Nor | Kind::Delay | Kind::Latch | Kind::Toggle | Kind::Src)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    pub kind: Kind,
    pub rot: u8,
}

pub const EMPTY: Cell = Cell { kind: Kind::Empty, rot: 0 };

/// What a side of a part does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pin {
    None,
    Out,
    In,
    Set,
    Reset,
}

/// The role of side `side` (absolute) of a cell.
pub fn pin_of(c: Cell, side: usize) -> Pin {
    let r = c.rot as usize % 4;
    let back = (r + 2) % 4;
    let left = (r + 3) % 4;
    let right = (r + 1) % 4;
    match c.kind {
        Kind::Src => {
            if side == r {
                Pin::Out
            } else {
                Pin::None
            }
        }
        Kind::Not | Kind::Delay | Kind::Toggle => {
            if side == r {
                Pin::Out
            } else if side == back {
                Pin::In
            } else {
                Pin::None
            }
        }
        Kind::And | Kind::Or | Kind::Xor | Kind::Nand | Kind::Nor => {
            if side == r {
                Pin::Out
            } else {
                Pin::In
            }
        }
        Kind::Latch => {
            if side == r {
                Pin::Out
            } else if side == left {
                Pin::Set
            } else if side == right {
                Pin::Reset
            } else {
                Pin::None
            }
        }
        Kind::PortIn(_) => {
            if side == 0 {
                Pin::Out
            } else {
                Pin::None
            }
        }
        Kind::PortOut(_) => {
            if side == 2 {
                Pin::In
            } else {
                Pin::None
            }
        }
        _ => Pin::None,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    /// Two outputs drive one net; the cells that drive it.
    Short(Vec<usize>),
    /// A loop with no slow relay in it; the cells in the loop.
    Feedback(Vec<usize>),
}

impl Fault {
    pub fn text(&self) -> &'static str {
        match self {
            Fault::Short(_) => "SHORT CIRCUIT: TWO OUTPUTS ON ONE WIRE",
            Fault::Feedback(_) => "CHATTER: A LOOP WITH NO SLOW RELAY",
        }
    }
    pub fn cells(&self) -> &[usize] {
        match self {
            Fault::Short(c) | Fault::Feedback(c) => c,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Elem {
    pub kind: Kind,
    pub cell: usize,
    pub out: Option<usize>,
    pub ins: Vec<usize>,
    /// Set / reset nets for latches.
    pub set: Option<usize>,
    pub reset: Option<usize>,
}

/// A compiled circuit: elements wired by net ids.
#[derive(Clone, Debug, Default)]
pub struct Circuit {
    pub elems: Vec<Elem>,
    pub nets: usize,
    /// Net driven by input port i (None if the port touches nothing).
    pub in_nets: Vec<Option<usize>>,
    /// Net read by output rank i.
    pub out_nets: Vec<Option<usize>>,
    pub order: Vec<usize>,
    pub faults: Vec<Fault>,
    /// For each cell: the net on each side (usize::MAX when none), for drawing.
    pub cell_nets: Vec<[usize; 4]>,
    pub cost: u32,
    pub area: u32,
    pub parts: u32,
    /// Longest chain of contacts a signal passes through.
    pub depth: u32,
}

struct Dsu(Vec<usize>);
impl Dsu {
    fn new(n: usize) -> Self {
        Dsu((0..n).collect())
    }
    fn find(&mut self, mut x: usize) -> usize {
        while self.0[x] != x {
            self.0[x] = self.0[self.0[x]];
            x = self.0[x];
        }
        x
    }
    fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.0[b] = a;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Board {
    pub cells: Vec<Cell>,
}

impl Default for Board {
    fn default() -> Self {
        Self { cells: vec![EMPTY; BW * BH] }
    }
}

pub fn idx(x: usize, y: usize) -> usize {
    y * BW + x
}

impl Board {
    pub fn get(&self, x: usize, y: usize) -> Cell {
        self.cells[idx(x, y)]
    }
    pub fn set(&mut self, x: usize, y: usize, c: Cell) {
        self.cells[idx(x, y)] = c;
    }
    pub fn is_port(&self, x: usize, y: usize) -> bool {
        matches!(self.get(x, y).kind, Kind::PortIn(_) | Kind::PortOut(_))
    }

    /// Cost of parts, footprint (cells used) and part count.
    pub fn tally(&self) -> (u32, u32, u32) {
        let (mut cost, mut parts, mut area) = (0, 0, 0);
        for c in &self.cells {
            if matches!(c.kind, Kind::Empty | Kind::PortIn(_) | Kind::PortOut(_)) {
                continue;
            }
            area += 1;
            cost += c.kind.price();
            if c.kind.is_logic() {
                parts += 1;
            }
        }
        (cost, area, parts)
    }

    /// Extracts nets and elements. `n_in`/`n_out` size the port tables.
    pub fn compile(&self, n_in: usize, n_out: usize) -> Circuit {
        let node = |cell: usize, side: usize| cell * 4 + side;
        let mut d = Dsu::new(BW * BH * 4);
        let mut present = vec![false; BW * BH * 4];
        for y in 0..BH {
            for x in 0..BW {
                let i = idx(x, y);
                let c = self.cells[i];
                match c.kind {
                    Kind::Empty => continue,
                    Kind::Wire => {
                        for s in 1..4 {
                            d.union(node(i, 0), node(i, s));
                        }
                    }
                    Kind::Bridge => {
                        d.union(node(i, 0), node(i, 2));
                        d.union(node(i, 1), node(i, 3));
                    }
                    _ => {}
                }
                for s in 0..4 {
                    present[node(i, s)] = true;
                }
                for s in 0..4 {
                    let (nx, ny) = (x as i32 + DX[s], y as i32 + DY[s]);
                    if nx < 0 || ny < 0 || nx >= BW as i32 || ny >= BH as i32 {
                        continue;
                    }
                    let j = idx(nx as usize, ny as usize);
                    if self.cells[j].kind != Kind::Empty {
                        d.union(node(i, s), node(j, (s + 2) % 4));
                    }
                }
            }
        }
        // Compact net ids: only nets that touch more than one side or a pin.
        let mut net_of_root = std::collections::HashMap::new();
        let mut cell_nets = vec![[usize::MAX; 4]; BW * BH];
        let mut nets = 0usize;
        for i in 0..BW * BH {
            if self.cells[i].kind == Kind::Empty {
                continue;
            }
            for s in 0..4 {
                let r = d.find(node(i, s));
                let id = *net_of_root.entry(r).or_insert_with(|| {
                    nets += 1;
                    nets - 1
                });
                cell_nets[i][s] = id;
            }
        }
        // Size of each net (touching sides) to know if a pin is connected.
        let mut size = vec![0usize; nets];
        for i in 0..BW * BH {
            if self.cells[i].kind == Kind::Empty {
                continue;
            }
            for s in 0..4 {
                size[cell_nets[i][s]] += 1;
            }
        }
        let mut c = Circuit { nets, cell_nets: cell_nets.clone(), in_nets: vec![None; n_in], out_nets: vec![None; n_out], ..Default::default() };
        let mut drivers: Vec<Vec<usize>> = vec![Vec::new(); nets];
        let connected = |net: usize, size: &Vec<usize>| size[net] > 1;
        for i in 0..BW * BH {
            let cell = self.cells[i];
            match cell.kind {
                Kind::Empty | Kind::Wire | Kind::Bridge => continue,
                Kind::PortIn(p) => {
                    let n = cell_nets[i][0];
                    if connected(n, &size) {
                        if (p as usize) < n_in {
                            c.in_nets[p as usize] = Some(n);
                        }
                        drivers[n].push(i);
                    }
                    continue;
                }
                Kind::PortOut(p) => {
                    let n = cell_nets[i][2];
                    if connected(n, &size) && (p as usize) < n_out {
                        c.out_nets[p as usize] = Some(n);
                    }
                    continue;
                }
                _ => {}
            }
            let mut e = Elem { kind: cell.kind, cell: i, out: None, ins: vec![], set: None, reset: None };
            for s in 0..4 {
                let n = cell_nets[i][s];
                match pin_of(cell, s) {
                    Pin::Out => {
                        if connected(n, &size) {
                            e.out = Some(n);
                            drivers[n].push(i);
                        }
                    }
                    Pin::In => {
                        if connected(n, &size) {
                            e.ins.push(n);
                        }
                    }
                    Pin::Set => {
                        if connected(n, &size) {
                            e.set = Some(n);
                        }
                    }
                    Pin::Reset => {
                        if connected(n, &size) {
                            e.reset = Some(n);
                        }
                    }
                    Pin::None => {}
                }
            }
            c.elems.push(e);
        }
        for d in drivers.iter() {
            if d.len() > 1 {
                c.faults.push(Fault::Short(d.clone()));
            }
        }
        let (cost, area, parts) = self.tally();
        c.cost = cost;
        c.area = area;
        c.parts = parts;
        c.finish();
        c
    }
}

impl Circuit {
    /// Orders the combinational elements; loops become faults.
    pub fn finish(&mut self) {
        let n = self.elems.len();
        let mut driver_of: Vec<Option<usize>> = vec![None; self.nets];
        for (i, e) in self.elems.iter().enumerate() {
            if let Some(o) = e.out {
                driver_of[o] = Some(i);
            }
        }
        let comb = |k: Kind| matches!(k, Kind::Not | Kind::And | Kind::Or | Kind::Xor | Kind::Nand | Kind::Nor | Kind::Toggle);
        // Edges: comb element depends on comb drivers of its inputs.
        let mut indeg = vec![0usize; n];
        let mut users: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (i, e) in self.elems.iter().enumerate() {
            if !comb(e.kind) {
                continue;
            }
            for &net in &e.ins {
                if let Some(d) = driver_of[net] {
                    if comb(self.elems[d].kind) {
                        indeg[i] += 1;
                        users[d].push(i);
                    }
                }
            }
        }
        let mut queue: Vec<usize> = (0..n).filter(|&i| comb(self.elems[i].kind) && indeg[i] == 0).collect();
        let mut order = Vec::new();
        while let Some(i) = queue.pop() {
            order.push(i);
            for &u in &users[i] {
                indeg[u] -= 1;
                if indeg[u] == 0 {
                    queue.push(u);
                }
            }
        }
        let total = (0..n).filter(|&i| comb(self.elems[i].kind)).count();
        if order.len() < total {
            let stuck: Vec<usize> = (0..n).filter(|&i| comb(self.elems[i].kind) && !order.contains(&i)).map(|i| self.elems[i].cell).collect();
            self.faults.push(Fault::Feedback(stuck));
        }
        self.order = order;
        let mut nd = vec![0u32; self.nets];
        for &i in &self.order {
            let e = &self.elems[i];
            let d = e.ins.iter().map(|&n| nd[n]).max().unwrap_or(0) + 1;
            if let Some(o) = e.out {
                nd[o] = d;
            }
        }
        let mut depth = self.out_nets.iter().flatten().map(|&n| nd[n]).max().unwrap_or(0);
        for e in &self.elems {
            if matches!(e.kind, Kind::Delay | Kind::Latch) {
                for &n in e.ins.iter().chain(e.set.iter()).chain(e.reset.iter()) {
                    depth = depth.max(nd[n]);
                }
            }
        }
        self.depth = depth;
    }

    pub fn ok(&self) -> bool {
        self.faults.is_empty()
    }
}

/// Running state of a compiled circuit.
#[derive(Clone, Debug)]
pub struct Machine {
    pub state: Vec<bool>,
    pub prev_in: Vec<bool>,
    pub nets: Vec<bool>,
}

impl Machine {
    pub fn new(c: &Circuit) -> Self {
        Self { state: vec![false; c.elems.len()], prev_in: vec![false; c.elems.len()], nets: vec![false; c.nets] }
    }

    /// One tick: drive inputs, settle gates, read outputs, clock the registers.
    pub fn tick(&mut self, c: &Circuit, inputs: &[bool], outputs: &mut Vec<bool>) {
        for v in self.nets.iter_mut() {
            *v = false;
        }
        for (i, n) in c.in_nets.iter().enumerate() {
            if let Some(n) = n {
                self.nets[*n] = inputs.get(i).copied().unwrap_or(false);
            }
        }
        for (i, e) in c.elems.iter().enumerate() {
            if let Some(o) = e.out {
                match e.kind {
                    Kind::Src => self.nets[o] = true,
                    Kind::Delay | Kind::Latch => self.nets[o] = self.state[i],
                    _ => {}
                }
            }
        }
        for &i in &c.order {
            let e = &c.elems[i];
            let vals = e.ins.iter().map(|&n| self.nets[n]);
            let v = match e.kind {
                Kind::Not => !e.ins.first().map(|&n| self.nets[n]).unwrap_or(false),
                Kind::And => !e.ins.is_empty() && vals.clone().all(|b| b),
                Kind::Or => vals.clone().any(|b| b),
                Kind::Xor => vals.clone().filter(|b| *b).count() % 2 == 1,
                Kind::Nand => !(!e.ins.is_empty() && vals.clone().all(|b| b)),
                Kind::Nor => !vals.clone().any(|b| b),
                Kind::Toggle => {
                    let inp = e.ins.first().map(|&n| self.nets[n]).unwrap_or(false);
                    if inp && !self.prev_in[i] {
                        self.state[i] = !self.state[i];
                    }
                    self.prev_in[i] = inp;
                    self.state[i]
                }
                _ => false,
            };
            if let Some(o) = e.out {
                self.nets[o] = v;
            }
        }
        outputs.clear();
        for n in &c.out_nets {
            outputs.push(n.map(|n| self.nets[n]).unwrap_or(false));
        }
        for (i, e) in c.elems.iter().enumerate() {
            match e.kind {
                Kind::Delay => self.state[i] = e.ins.first().map(|&n| self.nets[n]).unwrap_or(false),
                Kind::Latch => {
                    let s = e.set.map(|n| self.nets[n]).unwrap_or(false);
                    let r = e.reset.map(|n| self.nets[n]).unwrap_or(false);
                    if s {
                        self.state[i] = true;
                    } else if r {
                        self.state[i] = false;
                    }
                }
                _ => {}
            }
        }
    }
}

/// Logical netlist builder (reference solutions, tests): signals are net ids.
pub struct Nb {
    pub c: Circuit,
}

impl Nb {
    pub fn new(n_in: usize, n_out: usize) -> Self {
        let mut c = Circuit { in_nets: Vec::new(), out_nets: vec![None; n_out], ..Default::default() };
        for _ in 0..n_in {
            c.in_nets.push(Some(c.nets));
            c.nets += 1;
        }
        Self { c }
    }
    pub fn input(&self, i: usize) -> usize {
        self.c.in_nets[i].unwrap()
    }
    fn net(&mut self) -> usize {
        self.c.nets += 1;
        self.c.nets - 1
    }
    fn add(&mut self, kind: Kind, ins: Vec<usize>) -> usize {
        let o = self.net();
        self.c.elems.push(Elem { kind, cell: self.c.elems.len(), out: Some(o), ins, set: None, reset: None });
        self.c.cost += kind.price();
        self.c.parts += 1;
        o
    }
    pub fn src(&mut self) -> usize {
        self.add(Kind::Src, vec![])
    }
    pub fn not(&mut self, a: usize) -> usize {
        self.add(Kind::Not, vec![a])
    }
    /// Gates take at most three inputs (back, left, right): wider ones become trees.
    fn tree(&mut self, kind: Kind, v: &[usize]) -> usize {
        if v.len() <= 3 {
            return self.add(kind, v.to_vec());
        }
        let parts: Vec<usize> = v.chunks(3).map(|ch| if ch.len() == 1 { ch[0] } else { self.add(kind, ch.to_vec()) }).collect();
        self.tree(kind, &parts)
    }
    pub fn and(&mut self, v: &[usize]) -> usize {
        self.tree(Kind::And, v)
    }
    pub fn or(&mut self, v: &[usize]) -> usize {
        self.tree(Kind::Or, v)
    }
    pub fn xor(&mut self, v: &[usize]) -> usize {
        self.tree(Kind::Xor, v)
    }
    pub fn nand(&mut self, v: &[usize]) -> usize {
        self.add(Kind::Nand, v.to_vec())
    }
    pub fn nor(&mut self, v: &[usize]) -> usize {
        self.add(Kind::Nor, v.to_vec())
    }
    pub fn toggle(&mut self, a: usize) -> usize {
        self.add(Kind::Toggle, vec![a])
    }
    /// Delay whose input is wired later with `feed` (for loops).
    pub fn delay_open(&mut self) -> (usize, usize) {
        let o = self.add(Kind::Delay, vec![]);
        (o, self.c.elems.len() - 1)
    }
    pub fn feed(&mut self, elem: usize, net: usize) {
        self.c.elems[elem].ins = vec![net];
    }
    pub fn delay(&mut self, a: usize) -> usize {
        self.add(Kind::Delay, vec![a])
    }
    pub fn latch(&mut self, s: usize, r: usize) -> usize {
        let o = self.add(Kind::Latch, vec![]);
        let i = self.c.elems.len() - 1;
        self.c.elems[i].set = Some(s);
        self.c.elems[i].reset = Some(r);
        o
    }
    pub fn out(&mut self, rank: usize, net: usize) {
        self.c.out_nets[rank] = Some(net);
    }
    pub fn build(mut self) -> Circuit {
        self.c.area = (self.c.parts * 3 + 6).max(8);
        self.c.finish();
        self.c
    }
}
