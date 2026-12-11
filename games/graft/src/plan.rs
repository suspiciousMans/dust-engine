//! The keeper's notes: a tiny script language that turns "fetch the cell at A, put it at B"
//! into arm instructions by searching for a collision-free way to swing and reach. The
//! reference solution of every commission is written in it, and the game can load the result
//! into the bench as a hint.

use std::collections::{HashSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::hex::{Hex, DIRS};
use crate::sim::{Instr, Program, Puzzle, Shape, State};

/// Arm numbers here count the arms in `sol_arms`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Op {
    /// Move the hand onto this hex.
    Goto(usize, Hex),
    Grab(usize),
    Drop(usize),
    Graft(usize),
    Sever(usize),
    /// Turn the held cutting this many sixty degree steps (positive: clockwise).
    Twist(usize, i8),
    /// Let the bench run this many cycles (the first arm waits).
    Wait(u32),
    /// Raw instructions for one arm.
    Raw(usize, Vec<Instr>),
}

struct Builder<'a> {
    p: &'a Puzzle,
    st: State,
    cols: Vec<Vec<Instr>>,
    n: usize,
}

impl Builder<'_> {
    fn push(&mut self, arm: usize, i: Instr) -> Result<(), String> {
        let mut col = vec![Instr::Empty; self.n];
        col[arm] = i;
        self.st.step(self.p, &col).map_err(|f| format!("{} at cycle {} ({:?}, arm {})", f.text(), self.st.t, f.at, arm))?;
        self.cols.push(col);
        Ok(())
    }

    fn goto(&mut self, arm: usize, target: Hex) -> Result<(), String> {
        let a = &self.st.arms[arm];
        let (base, reach) = (a.base, a.reach);
        let ok = (0..6u8).any(|d| (1..=reach).any(|e| base + DIRS[d as usize] * e as i32 == target));
        if !ok {
            return Err(format!("arm {arm} (base {base:?} reach {reach}) cannot reach {target:?}"));
        }
        if a.hand() == target {
            return Ok(());
        }
        let mut seen: HashSet<(u8, u8)> = HashSet::new();
        seen.insert((a.dir, a.ext));
        let mut q: VecDeque<(State, Vec<Instr>)> = VecDeque::new();
        q.push_back((self.st.clone(), vec![]));
        while let Some((st, path)) = q.pop_front() {
            for ins in [Instr::RotR, Instr::RotL, Instr::Ret, Instr::Ext] {
                let mut s2 = st.clone();
                let mut col = vec![Instr::Empty; self.n];
                col[arm] = ins;
                if s2.step(self.p, &col).is_err() {
                    continue;
                }
                let arm2 = &s2.arms[arm];
                let mut p2 = path.clone();
                p2.push(ins);
                if arm2.hand() == target {
                    for i in p2 {
                        self.push(arm, i)?;
                    }
                    return Ok(());
                }
                if seen.insert((arm2.dir, arm2.ext)) {
                    q.push_back((s2, p2));
                }
            }
        }
        Err(format!("arm {arm} finds no clear way to {target:?} at cycle {}", self.st.t))
    }
}

/// Compiles the script into a straight-line program (one arm moves at a time).
pub fn build(p: &Puzzle, arms: &[(usize, u8)], ops: &[Op]) -> Result<Program, String> {
    build_state(p, arms, ops).map(|(prog, _)| prog)
}

/// Like `build`, and also returns the board the script leaves behind.
pub fn build_state(p: &Puzzle, arms: &[(usize, u8)], ops: &[Op]) -> Result<(Program, State), String> {
    let mut prog = Program::new(p.mounts.len());
    for &(m, r) in arms {
        prog.tracks[m].reach = r;
    }
    let order = prog.active();
    let n = order.len();
    // `arms` may list mounts in any order; scripts number them by position in `arms`.
    let idx: Vec<usize> = arms.iter().map(|(m, _)| order.iter().position(|o| o == m).unwrap()).collect();
    let mut b = Builder { p, st: State::new(p, &prog), cols: vec![], n };
    for op in ops {
        match op {
            Op::Goto(a, x) => b.goto(idx[*a], *x)?,
            Op::Grab(a) => b.push(idx[*a], Instr::Grab)?,
            Op::Drop(a) => b.push(idx[*a], Instr::Drop)?,
            Op::Graft(a) => b.push(idx[*a], Instr::Graft)?,
            Op::Sever(a) => b.push(idx[*a], Instr::Sever)?,
            Op::Twist(a, k) => {
                for _ in 0..k.unsigned_abs() {
                    b.push(idx[*a], if *k > 0 { Instr::TwistR } else { Instr::TwistL })?;
                }
            }
            Op::Wait(k) => {
                for _ in 0..*k {
                    b.push(0, Instr::Wait)?;
                }
            }
            Op::Raw(a, v) => {
                for &i in v {
                    b.push(idx[*a], i)?;
                }
            }
        }
        if b.st.done(p) {
            break;
        }
    }
    for (k, &m) in order.iter().enumerate() {
        let steps: Vec<Instr> = b.cols.iter().map(|c| c[k]).collect();
        prog.tracks[m].steps = steps;
    }
    Ok((prog, b.st))
}

/// The molecule standing on `probe` after running `ops` once, as a goal shape (positions absolute).
pub fn derive_shape(p: &Puzzle, arms: &[(usize, u8)], ops: &[Op], probe: Hex) -> Shape {
    let mut tmp = p.clone();
    tmp.goals.clear();
    let (_, st) = build_state(&tmp, arms, ops).unwrap_or_else(|e| panic!("{}: {e}", p.id));
    let id = st.cell_at(probe).unwrap_or_else(|| panic!("{}: nothing at {probe:?}", p.id)).id;
    let comp = st.component(id);
    let cells: Vec<(Hex, crate::sim::Kind)> = comp.iter().map(|&c| {
        let c = st.cell(c).unwrap();
        (c.pos, c.kind)
    }).collect();
    let bonds = st.bonds.iter().filter(|(a, _)| comp.contains(a)).map(|&(a, b)| (comp.iter().position(|&x| x == a).unwrap(), comp.iter().position(|&x| x == b).unwrap())).collect();
    Shape { cells, bonds }
}

/// The reference program of a puzzle.
pub fn reference(p: &Puzzle) -> Result<Program, String> {
    build(p, &p.sol_arms, &p.solution)
}
