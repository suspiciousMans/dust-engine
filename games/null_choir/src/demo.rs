//! A few hand-built boards, for screenshots and tests of the physical editor.

use crate::circuit::{Board, Cell, Kind, BW};
use crate::spec::{fresh_board, in_row, out_row};

fn wire(b: &mut Board, x: usize, y: usize) {
    b.set(x, y, Cell { kind: Kind::Wire, rot: 0 });
}

/// First Breath: a lead from P3 around the other inputs to the 8 rank.
pub fn first_breath() -> Board {
    let spec = crate::levels::spec(0);
    let mut b = fresh_board(&spec);
    let y_in = in_row(3, 4);
    let y_out = out_row(0, 4);
    wire(&mut b, 1, y_in);
    wire(&mut b, 2, y_in);
    for y in y_out..y_in {
        wire(&mut b, 2, y);
    }
    for x in 3..BW - 1 {
        wire(&mut b, x, y_out);
    }
    b
}

pub fn board(level: usize) -> Option<Board> {
    match level {
        0 => Some(first_breath()),
        _ => None,
    }
}
