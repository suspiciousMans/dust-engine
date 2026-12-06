//! In-play lessons: Anselm's margin note replaces the radio box while a new
//! mechanic is in front of you, ticks off each step as you do it, and points
//! at the part of the console you need.

use dust_engine::pixel::PixelCanvas;

use crate::kit::{self, Rect};
use crate::palette::*;

/// One step of a lesson.
pub struct Step {
    pub text: &'static str,
    pub done: bool,
    /// Where to look for this step.
    pub at: Option<Rect>,
}

pub struct Panel {
    pub title: &'static str,
    pub steps: Vec<Step>,
}

pub const BOX: Rect = Rect::new(4, 168, 312, 30);

impl Panel {
    /// The target of the first step still to do.
    pub fn target(&self) -> Option<Rect> {
        self.steps.iter().find(|s| !s.done).and_then(|s| s.at)
    }
}

/// Draws the margin note over the radio box, and a pulsing bracket on the target.
pub fn draw(c: &mut PixelCanvas, p: &Panel, time: f32) {
    kit::cover(c, BOX);
    let inner = kit::panel(c, BOX, p.title, true);
    let first = p.steps.iter().position(|s| !s.done);
    for (i, s) in p.steps.iter().take(3).enumerate() {
        let y = inner.y + 1 + i as i32 * 8;
        let now = Some(i) == first;
        let mark = if s.done { "X" } else if now { ">" } else { "-" };
        let col = if s.done {
            DIM
        } else if now {
            BRIGHT
        } else {
            MID
        };
        c.text(inner.x, y, mark, col);
        c.text(inner.x + 10, y, s.text, col);
    }
    if let Some(r) = p.target() {
        if (time * 3.0) as i32 % 2 == 0 {
            let r = r.inset(-1);
            // Corner brackets.
            let k = 4.min(r.w / 2).min(r.h / 2);
            for (x, dx) in [(r.x, 1), (r.right() - 1, -1)] {
                for (y, dy) in [(r.y, 1), (r.bottom() - 1, -1)] {
                    c.hline(x.min(x + dx * k), x.max(x + dx * k), y, BRIGHT);
                    c.vline(x, y.min(y + dy * k), y.max(y + dy * k), BRIGHT);
                }
            }
        }
    }
}
