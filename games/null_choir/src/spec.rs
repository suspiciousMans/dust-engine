//! What a puzzle asks for, and how a circuit is graded against it.

use crate::circuit::{Circuit, Kind, Machine, BH, BW};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum In {
    /// Bit `n` of the running tick count.
    Phase(u8),
    /// Square wave: low on even ticks, high on odd ticks.
    Clk,
    /// High on the first tick only.
    Go,
    /// Key bit `n` of the current segment.
    Key(u8),
}

impl In {
    pub fn name(self) -> String {
        match self {
            In::Phase(n) => format!("P{n}"),
            In::Clk => "CLK".into(),
            In::Go => "GO".into(),
            In::Key(n) => format!("K{n}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    /// Not scored (a key being pressed).
    Free,
    /// Must settle into this table (any rotation).
    Table(usize),
    /// The finale: any steady, full-bodied voice.
    Voice,
}

#[derive(Clone, Copy, Debug)]
pub struct Seg {
    pub keys: u8,
    pub goal: Goal,
    pub len: usize,
}

#[derive(Clone, Debug)]
pub struct Spec {
    pub inputs: Vec<In>,
    pub bits: usize,
    pub segs: Vec<Seg>,
    pub targets: Vec<Vec<u8>>,
    /// Pitch of one period, for listening.
    pub hz: f32,
}

impl Spec {
    pub fn total_ticks(&self) -> usize {
        self.segs.iter().map(|s| s.len).sum()
    }

    pub fn input_bit(&self, i: usize, t: usize, keys: u8) -> bool {
        match self.inputs[i] {
            In::Phase(n) => (t >> n) & 1 == 1,
            In::Clk => t & 1 == 1,
            In::Go => t == 0,
            In::Key(n) => (keys >> n) & 1 == 1,
        }
    }

    pub fn max_value(&self) -> u8 {
        ((1u16 << self.bits) - 1) as u8
    }
}

/// Port rows on the west edge for `n` inputs.
pub fn in_row(i: usize, n: usize) -> usize {
    let start = if n <= 8 { 1 } else { 0 };
    (start + i * 2).min(BH - 1)
}

/// Port rows on the east edge for `n` ranks.
pub fn out_row(j: usize, n: usize) -> usize {
    let gap = if n <= 4 { 4 } else { 3 };
    let total = gap * (n - 1);
    let top = (BH - 1 - total) / 2;
    top + j * gap
}

/// The board as it starts: ports in place.
pub fn fresh_board(spec: &Spec) -> crate::circuit::Board {
    let mut b = crate::circuit::Board::default();
    let n = spec.inputs.len();
    for i in 0..n {
        b.set(0, in_row(i, n), crate::circuit::Cell { kind: Kind::PortIn(i as u8), rot: 0 });
    }
    for j in 0..spec.bits {
        b.set(BW - 1, out_row(j, spec.bits), crate::circuit::Cell { kind: Kind::PortOut(j as u8), rot: 2 });
    }
    b
}

#[derive(Clone, Debug, Default)]
pub struct SegResult {
    pub start: usize,
    pub len: usize,
    pub rot: usize,
    /// Ticks before the output was right for good; None when it never was.
    pub settle: Option<usize>,
    pub scored: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Trace {
    /// Output value per tick.
    pub out: Vec<u8>,
    /// Each input's bits per tick.
    pub inputs: Vec<Vec<bool>>,
    pub segs: Vec<SegResult>,
}

#[derive(Clone, Debug, Default)]
pub struct Score {
    pub pass: bool,
    pub cycles: u32,
    pub cost: u32,
    pub area: u32,
    pub parts: u32,
    pub note: String,
}

fn value(bits: &[bool]) -> u8 {
    bits.iter().fold(0u8, |a, b| (a << 1) | *b as u8)
}

/// Longest suffix of `o` that matches `tt` cyclically at rotation `r`.
fn suffix_match(o: &[u8], tt: &[u8], r: usize) -> usize {
    let p = tt.len();
    let mut n = 0;
    for j in (0..o.len()).rev() {
        if o[j] == tt[(j + r) % p] {
            n += 1;
        } else {
            break;
        }
    }
    n
}

/// Runs the circuit through the whole test and grades it.
pub fn run(spec: &Spec, c: &Circuit) -> (Trace, Score) {
    let mut m = Machine::new(c);
    let mut tr = Trace { inputs: vec![Vec::new(); spec.inputs.len()], ..Default::default() };
    let mut inbuf = vec![false; spec.inputs.len()];
    let mut outbuf = Vec::new();
    let mut t = 0usize;
    for seg in &spec.segs {
        for _ in 0..seg.len {
            for i in 0..spec.inputs.len() {
                inbuf[i] = spec.input_bit(i, t, seg.keys);
                tr.inputs[i].push(inbuf[i]);
            }
            m.tick(c, &inbuf, &mut outbuf);
            outbuf.resize(spec.bits, false);
            tr.out.push(value(&outbuf));
            t += 1;
        }
    }
    let mut score = Score { cost: c.cost, area: c.area, parts: c.parts, ..Default::default() };
    if !c.ok() {
        score.note = c.faults[0].text().into();
        for seg in &spec.segs {
            tr.segs.push(SegResult { len: seg.len, scored: false, ..Default::default() });
        }
        return (tr, score);
    }
    let mut start = 0;
    let mut worst = 0usize;
    let mut all = true;
    let mut note = String::new();
    for seg in &spec.segs {
        let o = &tr.out[start..start + seg.len];
        let mut r = SegResult { start, len: seg.len, ..Default::default() };
        match seg.goal {
            Goal::Free => {}
            Goal::Table(ti) => {
                r.scored = true;
                let tt = &spec.targets[ti];
                let mut best = (0usize, 0usize);
                for rot in 0..tt.len() {
                    let n = suffix_match(o, tt, rot);
                    if n > best.0 {
                        best = (n, rot);
                    }
                }
                r.rot = best.1;
                if best.0 >= 2 * tt.len() {
                    r.settle = Some(seg.len - best.0);
                    worst = worst.max(seg.len - best.0);
                } else {
                    all = false;
                    if note.is_empty() {
                        note = format!("OUTPUT NEVER SETTLES TO THE TARGET (TICK {})", start + seg.len - best.0);
                    }
                }
            }
            Goal::Voice => {
                r.scored = true;
                let tail = &o[o.len().saturating_sub(128)..];
                let mut found = None;
                for p in 4..=64usize {
                    if tail.len() >= 2 * p && (p..tail.len()).all(|j| tail[j] == tail[j - p]) {
                        found = Some(p);
                        break;
                    }
                }
                let (lo, hi) = (tail.iter().min().copied().unwrap_or(0), tail.iter().max().copied().unwrap_or(0));
                let mut seen = [false; 32];
                for v in tail {
                    seen[*v as usize & 31] = true;
                }
                let distinct = seen.iter().filter(|b| **b).count();
                match found {
                    Some(p) if hi - lo >= 8 && distinct >= 6 => {
                        r.rot = p;
                        let mut s = 0;
                        while s + p < o.len() && o[o.len() - 1 - s] == o[o.len() - 1 - s - p] {
                            s += 1;
                        }
                        r.settle = Some(o.len().saturating_sub(s + p));
                        worst = worst.max(r.settle.unwrap());
                    }
                    Some(_) => {
                        all = false;
                        note = "THE VOICE IS TOO THIN: NEEDS 6 LEVELS AND A SWING OF 8".into();
                    }
                    None => {
                        all = false;
                        note = "THE VOICE NEVER REPEATS WITHIN 64 TICKS".into();
                    }
                }
            }
        }
        tr.segs.push(r);
        start += seg.len;
    }
    score.pass = all;
    score.cycles = worst as u32 + c.depth;
    score.note = if all { String::new() } else if note.is_empty() { "WRONG".into() } else { note };
    (tr, score)
}
