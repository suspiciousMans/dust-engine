//! The workbench: the board you edit, the part in your hand, undo, and a run
//! that plays out tick by tick with the signals lit.

use crate::circuit::{idx, Board, Cell, Circuit, Kind, Machine, BH, BW, EMPTY};
use crate::levels::{self, DEFS};
use crate::save::SBoard;
use crate::spec::{fresh_board, run, Goal, In, Score, Seg, Spec, Trace};

pub struct Run {
    pub trace: Trace,
    pub score: Score,
    pub playhead: f32,
    /// Ticks already stepped through the machine.
    pub tick: usize,
    pub machine: Machine,
    pub playing: bool,
    /// Voice period for the finale / sandbox listening.
    pub total: usize,
}

pub struct Bench {
    pub level: Option<usize>,
    pub spec: Spec,
    pub avail: Vec<Kind>,
    pub board: Board,
    pub circuit: Circuit,
    pub undo: Vec<Board>,
    pub redo: Vec<Board>,
    pub cx: usize,
    pub cy: usize,
    pub sel: usize,
    pub rot: u8,
    pub run: Option<Run>,
    /// Sandbox keys held (bit 0 = K0).
    pub keys: u8,
    pub msg: String,
    pub msg_t: f32,
    pub par: (u32, u32, u32),
    pub edits: u32,
}

pub fn sandbox_spec() -> Spec {
    Spec {
        inputs: vec![In::Phase(0), In::Phase(1), In::Phase(2), In::Phase(3), In::Phase(4), In::Clk, In::Go, In::Key(0), In::Key(1)],
        bits: 5,
        segs: vec![Seg { keys: 0, goal: Goal::Free, len: 512 }],
        targets: vec![],
        hz: 110.0,
    }
}

impl Bench {
    pub fn new(level: Option<usize>, saved: Option<&SBoard>) -> Self {
        let (spec, avail, par) = match level {
            Some(l) => (levels::spec(l), DEFS[l].parts.to_vec(), levels::par(l)),
            None => (sandbox_spec(), Kind::PARTS.to_vec(), (0, 0, 0)),
        };
        let fresh = fresh_board(&spec);
        let board = match saved {
            Some(s) => s.apply(fresh),
            None => fresh,
        };
        let circuit = board.compile(spec.inputs.len(), spec.bits);
        Self { level, spec, avail, board, circuit, undo: vec![], redo: vec![], cx: 4, cy: 8, sel: 0, rot: 0, run: None, keys: 0, msg: String::new(), msg_t: 0.0, par, edits: 0 }
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.msg = s.into();
        self.msg_t = 3.0;
    }

    pub fn recompile(&mut self) {
        self.circuit = self.board.compile(self.spec.inputs.len(), self.spec.bits);
    }

    pub fn kind(&self) -> Kind {
        self.avail.get(self.sel).copied().unwrap_or(Kind::Wire)
    }

    pub fn select(&mut self, i: usize) {
        if i < self.avail.len() {
            self.sel = i;
        }
    }

    pub fn cycle(&mut self, d: i32) {
        let n = self.avail.len() as i32;
        self.sel = ((self.sel as i32 + d).rem_euclid(n.max(1))) as usize;
    }

    pub fn rotate(&mut self) {
        self.rot = (self.rot + 1) % 4;
    }

    pub fn move_cursor(&mut self, dx: i32, dy: i32) {
        self.cx = (self.cx as i32 + dx).clamp(0, BW as i32 - 1) as usize;
        self.cy = (self.cy as i32 + dy).clamp(0, BH as i32 - 1) as usize;
    }

    fn push_undo(&mut self) {
        self.undo.push(self.board.clone());
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn changed(&mut self) {
        self.recompile();
        self.run = None;
        self.edits += 1;
    }

    /// Places the part in hand at `(x, y)`. Returns whether anything changed.
    pub fn place(&mut self, x: usize, y: usize) -> bool {
        if x >= BW || y >= BH || self.board.is_port(x, y) {
            return false;
        }
        let kind = self.kind();
        let rot = if matches!(kind, Kind::Wire | Kind::Bridge) { 0 } else { self.rot };
        let c = Cell { kind, rot };
        if self.board.get(x, y) == c {
            return false;
        }
        self.push_undo();
        self.board.set(x, y, c);
        self.changed();
        true
    }

    pub fn erase(&mut self, x: usize, y: usize) -> bool {
        if x >= BW || y >= BH || self.board.is_port(x, y) || self.board.get(x, y).kind == Kind::Empty {
            return false;
        }
        self.push_undo();
        self.board.set(x, y, EMPTY);
        self.changed();
        true
    }

    pub fn clear(&mut self) {
        self.push_undo();
        self.board = fresh_board(&self.spec);
        self.changed();
    }

    /// Picks up the part under the cursor.
    pub fn pick(&mut self, x: usize, y: usize) -> bool {
        let c = self.board.get(x, y);
        if let Some(i) = self.avail.iter().position(|k| *k == c.kind) {
            self.sel = i;
            self.rot = c.rot;
            return true;
        }
        false
    }

    pub fn undo(&mut self) -> bool {
        match self.undo.pop() {
            Some(b) => {
                self.redo.push(std::mem::replace(&mut self.board, b));
                self.changed();
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some(b) => {
                self.undo.push(std::mem::replace(&mut self.board, b));
                self.changed();
                true
            }
            None => false,
        }
    }

    /// Shifts the whole build one cell (keeps ports in place).
    pub fn shift(&mut self, dx: i32, dy: i32) -> bool {
        let mut next = fresh_board(&self.spec);
        for y in 0..BH {
            for x in 0..BW {
                let c = self.board.get(x, y);
                if matches!(c.kind, Kind::Empty | Kind::PortIn(_) | Kind::PortOut(_)) {
                    continue;
                }
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx < 0 || ny < 0 || nx >= BW as i32 || ny >= BH as i32 || next.is_port(nx as usize, ny as usize) {
                    return false;
                }
                next.set(nx as usize, ny as usize, c);
            }
        }
        self.push_undo();
        self.board = next;
        self.changed();
        true
    }

    // ----------------------------------------------------------------- run

    fn keys_at(&self, t: usize) -> u8 {
        if self.level.is_none() {
            return self.keys;
        }
        let mut at = 0;
        for s in &self.spec.segs {
            if t < at + s.len {
                return s.keys;
            }
            at += s.len;
        }
        0
    }

    pub fn inputs_at(&self, t: usize) -> Vec<bool> {
        let k = self.keys_at(t);
        (0..self.spec.inputs.len()).map(|i| self.spec.input_bit(i, t, k)).collect()
    }

    /// Grades the circuit and starts the replay. False if the board has a fault.
    pub fn start_run(&mut self) -> bool {
        self.recompile();
        if self.level.is_none() {
            self.spec.segs = vec![Seg { keys: self.keys, goal: Goal::Free, len: 512 }];
        }
        let (trace, score) = run(&self.spec, &self.circuit);
        if !self.circuit.ok() {
            self.say(self.circuit.faults[0].text());
            self.run = None;
            return false;
        }
        let total = self.spec.total_ticks();
        self.run = Some(Run { trace, score, playhead: 0.0, tick: 0, machine: Machine::new(&self.circuit), playing: true, total });
        true
    }

    pub fn stop_run(&mut self) {
        self.run = None;
    }

    /// Advances the replay by `dt` seconds at `tps` ticks a second.
    pub fn advance(&mut self, dt: f32, tps: f32) {
        self.msg_t = (self.msg_t - dt).max(0.0);
        let Some(r) = self.run.as_mut() else { return };
        if !r.playing {
            return;
        }
        r.playhead += dt * tps;
        let target = (r.playhead as usize).min(r.total);
        let mut out = Vec::new();
        while r.tick < target {
            let t = r.tick;
            let k = Self::seg_keys(&self.spec, self.level.is_none(), self.keys, t);
            let ins: Vec<bool> = (0..self.spec.inputs.len()).map(|i| self.spec.input_bit(i, t, k)).collect();
            r.machine.tick(&self.circuit, &ins, &mut out);
            r.tick += 1;
        }
        if r.tick >= r.total {
            r.playing = false;
        }
    }

    fn seg_keys(spec: &Spec, sandbox: bool, keys: u8, t: usize) -> u8 {
        if sandbox {
            return keys;
        }
        let mut at = 0;
        for s in &spec.segs {
            if t < at + s.len {
                return s.keys;
            }
            at += s.len;
        }
        0
    }

    /// Jumps the replay to tick `t` (scrubbing).
    pub fn seek(&mut self, t: usize) {
        let Some(r) = self.run.as_mut() else { return };
        let t = t.min(r.total);
        r.machine = Machine::new(&self.circuit);
        r.tick = 0;
        let mut out = Vec::new();
        while r.tick < t {
            let k = Self::seg_keys(&self.spec, self.level.is_none(), self.keys, r.tick);
            let ins: Vec<bool> = (0..self.spec.inputs.len()).map(|i| self.spec.input_bit(i, r.tick, k)).collect();
            r.machine.tick(&self.circuit, &ins, &mut out);
            r.tick += 1;
        }
        r.playhead = t as f32;
        r.playing = false;
    }

    /// Value of the net on `side` of a cell during the replay; None if no replay
    /// has started or the side touches nothing.
    pub fn net_high(&self, cell: usize, side: usize) -> Option<bool> {
        let r = self.run.as_ref()?;
        if r.tick == 0 {
            return None;
        }
        let n = *self.circuit.cell_nets.get(cell)?.get(side)?;
        if n == usize::MAX {
            return None;
        }
        r.machine.nets.get(n).copied()
    }

    /// The output value being sounded right now, if replaying.
    pub fn out_now(&self) -> Option<u8> {
        let r = self.run.as_ref()?;
        if r.tick == 0 {
            return None;
        }
        r.trace.out.get(r.tick - 1).copied()
    }

    pub fn cell_at(&self, x: usize, y: usize) -> Cell {
        self.board.cells[idx(x, y)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_undo_redo() {
        let mut b = Bench::new(Some(0), None);
        assert!(b.place(5, 5));
        assert!(!b.place(5, 5), "same part twice changes nothing");
        assert_eq!(b.board.get(5, 5).kind, Kind::Wire);
        assert!(b.erase(5, 5));
        assert!(b.undo());
        assert_eq!(b.board.get(5, 5).kind, Kind::Wire);
        assert!(b.undo());
        assert_eq!(b.board.get(5, 5).kind, Kind::Empty);
        assert!(b.redo());
        assert!(!b.place(0, 1), "ports are fixed");
    }
}
