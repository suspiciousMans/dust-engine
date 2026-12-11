//! The twenty-three commissions: specs, reference circuits (the par), and the
//! parts each stop of the organ puts on the bench.

use crate::circuit::{Circuit, Kind, Nb};
use crate::spec::{Goal, In, Seg, Spec};

pub const STOPS: [&str; 5] = ["DIAPASON", "PRINCIPAL", "REED", "MIXTURE", "VOX HUMANA"];
pub const COUNT: usize = 23;

pub struct Def {
    pub title: &'static str,
    pub stop: usize,
    /// One-line statement of the commission.
    pub task: &'static str,
    /// Spec-sheet lines shown beside the board.
    pub sheet: &'static [&'static str],
    pub parts: &'static [Kind],
}

use Kind::*;

pub const DEFS: [Def; COUNT] = [
    Def { title: "FIRST BREATH", stop: 0, task: "OPEN ONE PIPE FOR HALF EACH CYCLE", sheet: &["INPUTS P0-P3 COUNT 0..15", "RANK 8 SPEAKS WHEN P3 IS HIGH", "OTHER RANKS STAY SILENT", "OUT = 8 x P3   (A SQUARE VOICE)"], parts: &[Wire] },
    Def { title: "THE RAMP", stop: 0, task: "MAKE THE RANKS FOLLOW THE COUNT", sheet: &["OUT = P   (A SAW VOICE)", "P3 IS THE 8 RANK, P0 THE 1 RANK", "THE LEADS RUN BACKWARDS: CROSS THEM", "BRIDGES CROSS WITHOUT TOUCHING"], parts: &[Wire, Bridge] },
    Def { title: "FALLING RAMP", stop: 0, task: "TURN THE SAW UPSIDE DOWN", sheet: &["OUT = 15 - P", "A BREAK CONTACT FLIPS A SIGNAL", "ITS OUTPUT FACES THE ARROW"], parts: &[Wire, Bridge, Not] },
    Def { title: "STAIRCASE", stop: 0, task: "FOUR STEPS: 0, 5, 10, 15", sheet: &["OUT = 5 x (P >> 2)", "ONE WIRE MAY FEED TWO RANKS", "WIRES JOIN ON ALL FOUR SIDES"], parts: &[Wire, Bridge] },
    Def { title: "TRIANGLE", stop: 0, task: "UP TO 15, THEN BACK DOWN", sheet: &["0,2,4..14 THEN 15,13..1", "EITHER-RELAY: HIGH IF ODD COUNT HIGH", "FOLD THE LOW BITS WITH P3"], parts: &[Wire, Bridge, Not, Xor] },
    Def { title: "NARROW PULSE", stop: 1, task: "ALL RANKS SPEAK FOR 4 TICKS IN 32", sheet: &["INPUTS P0-P4 COUNT 0..31", "OUT = 15 WHEN P2,P3,P4 ARE ALL HIGH", "SERIES CONTACTS TAKE THREE INPUTS"], parts: &[Wire, Bridge, Not, And, Or] },
    Def { title: "OCTAVE MIX", stop: 1, task: "ADD TWO SQUARE VOICES, ONE OCTAVE APART", sheet: &["OUT = 7 x (P4 + P2)", "BOTH HIGH GIVES 14, ONE GIVES 7", "A HALF ADDER: AND, OR, EITHER"], parts: &[Wire, Bridge, Not, And, Or, Xor] },
    Def { title: "BOUNCE", stop: 1, task: "RAMP UP, THEN RAMP DOWN", sheet: &["OUT = P[3:0] FOR P4 = 0", "OUT = 15 - P[3:0] FOR P4 = 1", "FOUR EITHER-RELAYS DO IT"], parts: &[Wire, Bridge, Not, And, Or, Xor] },
    Def { title: "THREE VOICES", stop: 1, task: "ADD THREE SQUARE VOICES", sheet: &["OUT = 4 x (P2 + P3 + P4)", "SUM IS 0..3: A FULL ADDER", "RANK 4 = ODD COUNT, RANK 8 = TWO OR MORE"], parts: &[Wire, Bridge, Not, And, Or, Xor, Nand, Nor] },
    Def { title: "SPLIT TONE", stop: 1, task: "SAW FOR HALF A CYCLE, THEN A SQUARE", sheet: &["P4 = 0: OUT = P[3:0]", "P4 = 1: OUT = 8 x P3", "RANK 8 IS P3 EITHER WAY"], parts: &[Wire, Bridge, Not, And, Or, Xor, Nand, Nor] },
    Def { title: "DIVIDE BY FOUR", stop: 2, task: "A SQUARE VOICE FROM A BARE CLOCK", sheet: &["INPUT CLK: LOW, HIGH, LOW, HIGH...", "RANK 8: 4 TICKS LOW, 4 TICKS HIGH", "A RATCHET FLIPS WHEN ITS INPUT RISES", "WHEN IT RISES IT CAN FLIP THE NEXT"], parts: &[Wire, Bridge, Toggle] },
    Def { title: "DESCENT", stop: 2, task: "COUNT DOWN 15 TO 0, TWO TICKS A STEP", sheet: &["OUT FALLS 15,15,14,14...0,0", "CHAIN FOUR RATCHETS FROM CLK", "THE CHAIN COUNTS DOWN BY ITSELF"], parts: &[Wire, Bridge, Toggle, Not] },
    Def { title: "ASCENT", stop: 2, task: "NOW COUNT UP, TWO TICKS A STEP", sheet: &["OUT RISES 0,0,1,1...15,15", "A DOWN COUNT, TURNED OVER"], parts: &[Wire, Bridge, Toggle, Not, Xor, Nor] },
    Def { title: "RING OF EIGHT", stop: 2, task: "PLAY EIGHT NOTES, ONE PER TICK, FOREVER", sheet: &["INPUT GO: HIGH ON THE FIRST TICK", "MELODY 0,9,5,12,3,10,6,15", "A SLOW RELAY HOLDS A SIGNAL A TICK", "EIGHT IN A RING PASS ONE PULSE ROUND"], parts: &[Wire, Bridge, Delay, Toggle, Or, And, Not, Xor, Nor, Nand] },
    Def { title: "RISE AND FALL", stop: 2, task: "A SLOW TRIANGLE FROM A BARE CLOCK", sheet: &["OUT RISES 0..15 THEN FALLS 15..0", "TWO TICKS A STEP: 64 TICKS A CYCLE", "FIVE RATCHETS, AND THE FOLD FROM L5"], parts: &[Wire, Bridge, Toggle, Not, Xor, And, Or, Nor] },
    Def { title: "REVERSE KNOB", stop: 3, task: "KEY K0 TURNS THE SAW UPSIDE DOWN", sheet: &["INPUT K0 IS A STOP KNOB", "K0 = 0: OUT = P   K0 = 1: OUT = 15 - P", "THE KNOB IS TURNED WHILE IT PLAYS"], parts: &[Wire, Bridge, Not, And, Or, Xor] },
    Def { title: "COUPLER", stop: 3, task: "K0 COUPLES THE OCTAVE ABOVE", sheet: &["K0 = 0: SAW   OUT = P", "K0 = 1: SAW AN OCTAVE UP", "OUT = 2 x P MOD 16", "A MUX: KEY PICKS WHICH WIRE PASSES"], parts: &[Wire, Bridge, Not, And, Or, Xor, Nand, Nor] },
    Def { title: "FOUR STOPS", stop: 3, task: "TWO KEYS CHOOSE ONE OF FOUR VOICES", sheet: &["K1K0 = 0: SQUARE   1: SAW", "K1K0 = 2: FALLING SAW   3: STAIRCASE", "DECODE THE KEYS, GATE EACH VOICE"], parts: &[Wire, Bridge, Not, And, Or, Xor, Nand, Nor] },
    Def { title: "SWELL", stop: 3, task: "KEYS SET THE VOLUME BY HALVING", sheet: &["K1K0 = 0..3 SHIFTS THE SAW DOWN", "OUT = P >> K   (P[3:0], 0..3 STEPS)", "RANKS SHIFT DOWN THE LADDER"], parts: &[Wire, Bridge, Not, And, Or, Xor, Nand, Nor] },
    Def { title: "SUSTAIN PEDAL", stop: 3, task: "A TAP ON K0 HOLDS THE NOTE, A TAP ON K1 ENDS IT", sheet: &["K0: PRESS   K1: RELEASE (BRIEF TAPS)", "AFTER PRESS, THE SAW KEEPS SOUNDING", "AFTER RELEASE, SILENCE", "A LATCH REMEMBERS: SET LEFT, RESET RIGHT"], parts: &[Wire, Bridge, Not, And, Or, Latch, Xor, Nand, Nor] },
    Def { title: "DUET", stop: 4, task: "TWO SAWS, ADDED, BEATING AGAINST EACH OTHER", sheet: &["OUT = P[3:0] + P[4:1]  (MOD 16)", "FOUR ADDER STAGES: RIPPLE THE CARRY", "SUM = ODD COUNT, CARRY = MAJORITY"], parts: &[Wire, Bridge, Not, And, Or, Xor, Nand, Nor] },
    Def { title: "RESPONSORY", stop: 4, task: "EACH TAP ON K0 ANSWERS WITH THE OTHER VOICE", sheet: &["PLAYS THE SAW; TAP K0: FALLING SAW", "TAP AGAIN: THE SAW AGAIN", "A RATCHET REMEMBERS WHICH VOICE", "TOGGLE ON THE KEY, FOLD WITH EITHER"], parts: &[Wire, Bridge, Not, And, Or, Xor, Toggle, Latch, Delay, Nand, Nor] },
    Def { title: "THE THIRTEENTH STALL", stop: 4, task: "SING YOUR OWN VOICE", sheet: &["ANY STEADY VOICE WILL DO", "IT MUST REPEAT WITHIN 64 TICKS", "AT LEAST 6 LEVELS, A SWING OF 8", "THE CHOIR WILL SING IT BACK"], parts: &[Wire, Bridge, Src, Not, And, Or, Xor, Nand, Nor, Delay, Latch, Toggle] },
];

pub fn name_of(i: usize) -> String {
    format!("{:02} {}", i + 1, DEFS[i].title)
}

fn phases(n: u8) -> Vec<In> {
    (0..n).map(In::Phase).collect()
}

fn table(n: usize, f: impl Fn(usize) -> u8) -> Vec<u8> {
    (0..n).map(f).collect()
}

fn one(len: usize) -> Vec<Seg> {
    vec![Seg { keys: 0, goal: Goal::Table(0), len }]
}

pub fn spec(i: usize) -> Spec {
    let mut s = Spec { inputs: vec![], bits: 4, segs: vec![], targets: vec![], hz: 130.8 };
    match i {
        0 => {
            s.inputs = phases(4);
            s.targets = vec![table(16, |i| if i & 8 != 0 { 8 } else { 0 })];
            s.segs = one(96);
        }
        1 => {
            s.inputs = phases(4);
            s.targets = vec![table(16, |i| i as u8)];
            s.segs = one(96);
        }
        2 => {
            s.inputs = phases(4);
            s.targets = vec![table(16, |i| 15 - i as u8)];
            s.segs = one(96);
        }
        3 => {
            s.inputs = phases(4);
            s.targets = vec![table(16, |i| 5 * (i as u8 >> 2))];
            s.segs = one(96);
        }
        4 => {
            s.inputs = phases(4);
            s.targets = vec![table(16, |i| if i < 8 { 2 * i as u8 } else { 2 * (15 - i as u8) + 1 })];
            s.segs = one(96);
        }
        5 => {
            s.inputs = phases(5);
            s.targets = vec![table(32, |i| if i >> 2 == 7 { 15 } else { 0 })];
            s.segs = one(192);
            s.hz = 98.0;
        }
        6 => {
            s.inputs = phases(5);
            s.targets = vec![table(32, |i| 7 * (((i >> 4) & 1) + ((i >> 2) & 1)) as u8)];
            s.segs = one(192);
            s.hz = 98.0;
        }
        7 => {
            s.inputs = phases(5);
            s.targets = vec![table(32, |i| (i as u8 & 15) ^ if i >= 16 { 15 } else { 0 })];
            s.segs = one(192);
            s.hz = 98.0;
        }
        8 => {
            s.inputs = phases(5);
            s.targets = vec![table(32, |i| 4 * (((i >> 4) & 1) + ((i >> 3) & 1) + ((i >> 2) & 1)) as u8)];
            s.segs = one(192);
            s.hz = 98.0;
        }
        9 => {
            s.inputs = phases(5);
            s.targets = vec![table(32, |i| if i < 16 { i as u8 } else { 8 * ((i as u8 >> 3) & 1) })];
            s.segs = one(192);
            s.hz = 98.0;
        }
        10 => {
            s.inputs = vec![In::Clk];
            s.targets = vec![table(8, |i| if i < 4 { 0 } else { 8 })];
            s.segs = one(96);
            s.hz = 55.0;
        }
        11 => {
            s.inputs = vec![In::Clk];
            s.targets = vec![table(32, |i| 15 - (i as u8 >> 1))];
            s.segs = one(192);
            s.hz = 55.0;
        }
        12 => {
            s.inputs = vec![In::Clk];
            s.targets = vec![table(32, |i| i as u8 >> 1)];
            s.segs = one(192);
            s.hz = 55.0;
        }
        13 => {
            s.inputs = vec![In::Clk, In::Go];
            s.targets = vec![vec![0, 9, 5, 12, 3, 10, 6, 15]];
            s.segs = one(96);
            s.hz = 73.4;
        }
        14 => {
            s.inputs = vec![In::Clk];
            s.targets = vec![table(64, |i| if i < 32 { i as u8 >> 1 } else { 15 - ((i as u8 - 32) >> 1) })];
            s.segs = one(384);
            s.hz = 36.7;
        }
        15 => {
            s.inputs = vec![In::Phase(0), In::Phase(1), In::Phase(2), In::Phase(3), In::Key(0)];
            s.targets = vec![table(16, |i| i as u8), table(16, |i| 15 - i as u8)];
            s.segs = vec![Seg { keys: 0, goal: Goal::Table(0), len: 96 }, Seg { keys: 1, goal: Goal::Table(1), len: 96 }, Seg { keys: 0, goal: Goal::Table(0), len: 96 }];
        }
        16 => {
            s.inputs = vec![In::Phase(0), In::Phase(1), In::Phase(2), In::Phase(3), In::Key(0)];
            s.targets = vec![table(16, |i| i as u8), table(16, |i| (2 * i as u8) & 15)];
            s.segs = vec![Seg { keys: 0, goal: Goal::Table(0), len: 96 }, Seg { keys: 1, goal: Goal::Table(1), len: 96 }, Seg { keys: 0, goal: Goal::Table(0), len: 96 }];
        }
        17 => {
            s.inputs = vec![In::Phase(0), In::Phase(1), In::Phase(2), In::Phase(3), In::Key(0), In::Key(1)];
            s.targets = vec![table(16, |i| if i & 8 != 0 { 8 } else { 0 }), table(16, |i| i as u8), table(16, |i| 15 - i as u8), table(16, |i| 5 * (i as u8 >> 2))];
            s.segs = (0..4).map(|k| Seg { keys: k, goal: Goal::Table(k as usize), len: 96 }).collect();
            s.segs.push(Seg { keys: 1, goal: Goal::Table(1), len: 96 });
        }
        18 => {
            s.inputs = vec![In::Phase(0), In::Phase(1), In::Phase(2), In::Phase(3), In::Key(0), In::Key(1)];
            s.targets = (0..4).map(|k| table(16, |i| (i as u8) >> k)).collect();
            s.segs = vec![0, 1, 2, 3, 0].into_iter().map(|k| Seg { keys: k, goal: Goal::Table(k as usize), len: 96 }).collect();
        }
        19 => {
            s.inputs = vec![In::Phase(0), In::Phase(1), In::Phase(2), In::Phase(3), In::Key(0), In::Key(1)];
            s.targets = vec![vec![0; 16], table(16, |i| i as u8)];
            s.segs = vec![
                Seg { keys: 0, goal: Goal::Table(0), len: 64 },
                Seg { keys: 1, goal: Goal::Free, len: 3 },
                Seg { keys: 0, goal: Goal::Table(1), len: 96 },
                Seg { keys: 2, goal: Goal::Free, len: 3 },
                Seg { keys: 0, goal: Goal::Table(0), len: 96 },
            ];
        }
        20 => {
            s.inputs = phases(5);
            s.targets = vec![table(32, |i| ((i as u8 & 15) + ((i as u8 >> 1) & 15)) & 15)];
            s.segs = one(192);
            s.hz = 98.0;
        }
        21 => {
            s.inputs = vec![In::Phase(0), In::Phase(1), In::Phase(2), In::Phase(3), In::Key(0)];
            s.targets = vec![table(16, |i| i as u8), table(16, |i| 15 - i as u8)];
            s.segs = vec![
                Seg { keys: 0, goal: Goal::Table(0), len: 96 },
                Seg { keys: 1, goal: Goal::Free, len: 3 },
                Seg { keys: 0, goal: Goal::Table(1), len: 96 },
                Seg { keys: 1, goal: Goal::Free, len: 3 },
                Seg { keys: 0, goal: Goal::Table(0), len: 96 },
            ];
        }
        _ => {
            s.inputs = vec![In::Phase(0), In::Phase(1), In::Phase(2), In::Phase(3), In::Phase(4), In::Clk, In::Go];
            s.segs = vec![Seg { keys: 0, goal: Goal::Voice, len: 256 }];
            s.hz = 98.0;
        }
    }
    s
}

/// The reference circuit: what the Choir Master would build. Sets the par.
pub fn reference(i: usize) -> Circuit {
    let s = spec(i);
    let mut b = Nb::new(s.inputs.len(), s.bits);
    let p = |b: &Nb, n: usize| b.input(n);
    // Rank j (0 = the 8 rank) takes phase bit 3-j.
    match i {
        0 => {
            let a = p(&b, 3);
            b.out(0, a);
        }
        1 => {
            for j in 0..4 {
                let a = p(&b, 3 - j);
                b.out(j, a);
            }
        }
        2 => {
            for j in 0..4 {
                let a = p(&b, 3 - j);
                let n = b.not(a);
                b.out(j, n);
            }
        }
        3 => {
            let (p3, p2) = (p(&b, 3), p(&b, 2));
            b.out(0, p3);
            b.out(1, p2);
            b.out(2, p3);
            b.out(3, p2);
        }
        4 => {
            let p3 = p(&b, 3);
            for j in 0..3 {
                let a = p(&b, 2 - j);
                let x = b.xor(&[a, p3]);
                b.out(j, x);
            }
            b.out(3, p3);
        }
        5 => {
            let a = b.and(&[p(&b, 2), p(&b, 3), p(&b, 4)]);
            for j in 0..4 {
                b.out(j, a);
            }
        }
        6 => {
            let (a, c) = (p(&b, 4), p(&b, 2));
            let and = b.and(&[a, c]);
            let or = b.or(&[a, c]);
            let xor = b.xor(&[a, c]);
            b.out(0, and);
            b.out(1, or);
            b.out(2, or);
            b.out(3, xor);
        }
        7 => {
            let p4 = p(&b, 4);
            for j in 0..4 {
                let a = p(&b, 3 - j);
                let x = b.xor(&[a, p4]);
                b.out(j, x);
            }
        }
        8 => {
            let (a, c, d) = (p(&b, 2), p(&b, 3), p(&b, 4));
            let (ab, ac, bc) = (b.and(&[a, c]), b.and(&[a, d]), b.and(&[c, d]));
            let maj = b.or(&[ab, ac, bc]);
            let odd = b.xor(&[a, c, d]);
            b.out(0, maj);
            b.out(1, odd);
        }
        9 => {
            let p4 = p(&b, 4);
            let n4 = b.not(p4);
            b.out(0, p(&b, 3));
            for j in 1..4 {
                let a = p(&b, 3 - j);
                let x = b.and(&[n4, a]);
                b.out(j, x);
            }
        }
        10 => {
            let t1 = b.toggle(p(&b, 0));
            let t2 = b.toggle(t1);
            b.out(0, t2);
        }
        11 => {
            let mut x = p(&b, 0);
            let mut bits = vec![];
            for _ in 0..4 {
                x = b.toggle(x);
                bits.push(x);
            }
            for j in 0..4 {
                b.out(j, bits[3 - j]);
            }
        }
        12 => {
            let mut x = p(&b, 0);
            let mut bits = vec![];
            for _ in 0..4 {
                x = b.toggle(x);
                bits.push(x);
            }
            for j in 0..4 {
                let n = b.not(bits[3 - j]);
                b.out(j, n);
            }
        }
        13 => {
            let go = p(&b, 1);
            let mut ds = vec![];
            for _ in 0..8 {
                ds.push(b.delay_open());
            }
            let ring = b.or(&[go, ds[7].0]);
            b.feed(ds[0].1, ring);
            for k in 1..8 {
                let prev = ds[k - 1].0;
                b.feed(ds[k].1, prev);
            }
            let tab = [0u8, 9, 5, 12, 3, 10, 6, 15];
            for j in 0..4 {
                let bit = 3 - j;
                let taps: Vec<usize> = (0..8).filter(|k| tab[*k] >> bit & 1 == 1).map(|k| ds[k].0).collect();
                let o = b.or(&taps);
                b.out(j, o);
            }
        }
        14 => {
            let mut x = p(&b, 0);
            let mut d = vec![];
            for _ in 0..5 {
                x = b.toggle(x);
                d.push(x);
            }
            for j in 0..4 {
                let r = b.xor(&[d[3 - j], d[4]]);
                b.out(j, r);
            }
        }
        15 => {
            let k = p(&b, 4);
            for j in 0..4 {
                let r = b.xor(&[p(&b, 3 - j), k]);
                b.out(j, r);
            }
        }
        16 => {
            let k = p(&b, 4);
            let nk = b.not(k);
            // out bit 3 = K ? P2 : P3, bit 2 = K ? P1 : P2, bit 1 = K ? P0 : P1, bit 0 = !K & P0
            for j in 0..3 {
                let (a, c) = (p(&b, 2 - j), p(&b, 3 - j));
                let (x, y) = (b.and(&[k, a]), b.and(&[nk, c]));
                let o = b.or(&[x, y]);
                b.out(j, o);
            }
            let o = b.and(&[nk, p(&b, 0)]);
            b.out(3, o);
        }
        17 => {
            let (k0, k1) = (p(&b, 4), p(&b, 5));
            let (n0, n1) = (b.not(k0), b.not(k1));
            let d0 = b.and(&[n0, n1]);
            let d1 = b.and(&[k0, n1]);
            let d2 = b.and(&[n0, k1]);
            let d3 = b.and(&[k0, k1]);
            let (p0, p1, p2, p3) = (p(&b, 0), p(&b, 1), p(&b, 2), p(&b, 3));
            let ps = [p3, p2, p1, p0];
            let invs: Vec<usize> = ps.iter().map(|&x| b.not(x)).collect();
            for j in 0..4 {
                let mut terms = vec![];
                if j == 0 {
                    terms.push(b.and(&[d0, p3]));
                }
                terms.push(b.and(&[d1, ps[j]]));
                terms.push(b.and(&[d2, invs[j]]));
                let w3 = [p3, p2, p3, p2][j];
                terms.push(b.and(&[d3, w3]));
                let o = b.or(&terms);
                b.out(j, o);
            }
        }
        18 => {
            let (k0, k1) = (p(&b, 4), p(&b, 5));
            let (n0, n1) = (b.not(k0), b.not(k1));
            let d = [b.and(&[n0, n1]), b.and(&[k0, n1]), b.and(&[n0, k1]), b.and(&[k0, k1])];
            let ps = [p(&b, 3), p(&b, 2), p(&b, 1), p(&b, 0)];
            for j in 0..4 {
                // out bit (3-j) = P(3-j+s) when 3-j+s <= 3 for shift s: P index (3-j)+s
                let mut terms = vec![];
                for s in 0..4usize {
                    let src = (3 - j) + s;
                    if src <= 3 {
                        terms.push(b.and(&[d[s], p(&b, src)]));
                    }
                }
                let _ = &ps;
                let o = if terms.len() == 1 { terms[0] } else { b.or(&terms) };
                b.out(j, o);
            }
        }
        19 => {
            let (k0, k1) = (p(&b, 4), p(&b, 5));
            let q = b.latch(k0, k1);
            for j in 0..4 {
                let o = b.and(&[q, p(&b, 3 - j)]);
                b.out(j, o);
            }
        }
        20 => {
            // A = P[3:0], B = P[4:1]; ripple adder, carry out dropped.
            let a = |b: &Nb, n: usize| b.input(n);
            let mut carry: Option<usize> = None;
            let mut sums = [0usize; 4];
            for n in 0..4 {
                let (x, y) = (a(&b, n), a(&b, n + 1));
                match carry {
                    None => {
                        sums[n] = b.xor(&[x, y]);
                        carry = Some(b.and(&[x, y]));
                    }
                    Some(c) => {
                        sums[n] = b.xor(&[x, y, c]);
                        if n < 3 {
                            let (xy, xc, yc) = (b.and(&[x, y]), b.and(&[x, c]), b.and(&[y, c]));
                            carry = Some(b.or(&[xy, xc, yc]));
                        }
                    }
                }
            }
            for j in 0..4 {
                b.out(j, sums[3 - j]);
            }
        }
        21 => {
            let q = b.toggle(p(&b, 4));
            for j in 0..4 {
                let o = b.xor(&[p(&b, 3 - j), q]);
                b.out(j, o);
            }
        }
        _ => {
            // A voice: saw folded by the clock, plus a stair. Any steady sound passes.
            let x = b.xor(&[p(&b, 3), p(&b, 4)]);
            b.out(0, x);
            b.out(1, p(&b, 2));
            let a = b.and(&[p(&b, 1), p(&b, 4)]);
            b.out(2, a);
            b.out(3, p(&b, 0));
        }
    }
    b.build()
}

/// Par for the histograms: (cycles, cost, area). Area is a footprint estimate:
/// each distinct output lead crosses the board (about 30 cells), each part
/// brings a few cells of wiring, each input used a stub.
pub fn par(i: usize) -> (u32, u32, u32) {
    let c = reference(i);
    let s = spec(i);
    let (_, sc) = crate::spec::run(&s, &c);
    let mut outs: Vec<usize> = c.out_nets.iter().flatten().copied().collect();
    outs.sort();
    outs.dedup();
    let mut used: Vec<usize> = Vec::new();
    for n in c.in_nets.iter().flatten() {
        let fed = c.elems.iter().any(|e| e.ins.contains(n) || e.set == Some(*n) || e.reset == Some(*n)) || outs.contains(n);
        if fed && !used.contains(n) {
            used.push(*n);
        }
    }
    let area = outs.len() as u32 * 30 + 5 * c.parts + 8 * used.len() as u32;
    (sc.cycles, c.cost, area)
}
