//! The frame every console screen shares: status bar, tab strip, radio log.

use dust_engine::pixel::PixelCanvas;

use crate::kit::{self, Rect};
use crate::palette::*;

/// Status bar baseline: low enough that the tube's curve never takes the corners.
pub const SB_Y: i32 = 4;
pub const W: i32 = 320;
pub const H: i32 = 200;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Nav,
    Survey,
    Station,
    Comms,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Nav, Tab::Survey, Tab::Station, Tab::Comms];
    pub fn label(self) -> &'static str {
        match self {
            Tab::Nav => "NAV",
            Tab::Survey => "SURVEY",
            Tab::Station => "STATION",
            Tab::Comms => "COMMS",
        }
    }
}

/// Where the active screen draws.
pub const CONTENT: Rect = Rect::new(4, 28, 312, 136);

pub fn clock_text(clock_min: f32) -> String {
    let m = clock_min.max(0.0) as i32;
    format!("{:02}:{:02}", (22 + m / 60) % 24, m % 60)
}

pub fn status_bar(c: &mut PixelCanvas, station: &str, night: usize, clock_min: f32, credits: u32) {
    c.text(7, SB_Y, station, BRIGHT);
    c.text(
        7 + PixelCanvas::text_width(station) + 6,
        SB_Y,
        "BEACON STATION",
        DIM,
    );
    let right = format!("NIGHT {:02}  {}", night + 1, clock_text(clock_min));
    c.text_right(W - 7, SB_Y, &right, MID);
    let cr = format!("CR {}", kit::credits(credits));
    c.text_right(
        W - 7 - PixelCanvas::text_width(&right) - 12,
        SB_Y,
        &cr,
        BRIGHT,
    );
    c.hline(3, W - 4, 12, DIM);
}

/// A just-earned amount, shown beside the credits for a moment.
pub fn credit_gain(
    c: &mut PixelCanvas,
    station: &str,
    night: usize,
    clock_min: f32,
    credits: u32,
    gain: u32,
    left: f32,
) {
    if gain == 0 || left <= 0.0 {
        return;
    }
    let right = format!("NIGHT {:02}  {}", night + 1, clock_text(clock_min));
    let cr = format!("CR {}", kit::credits(credits));
    let x = W - 7 - PixelCanvas::text_width(&right) - 12 - PixelCanvas::text_width(&cr) - 6;
    let s = format!("+{gain}");
    // The dim subtitle steps aside while the figure shows.
    let from = 7 + PixelCanvas::text_width(station) + 4;
    kit::cover(c, Rect::new(from, SB_Y - 1, (x + 1 - from).max(0), 9));
    // Bright, then fading to the structure colour before it goes.
    c.text_right(x, SB_Y, &s, if left > 0.6 { BRIGHT } else { MID });
}

/// Per-tab marker: a count or `!` shown after the label.
#[derive(Clone, Copy, Default)]
pub struct Badge(pub u8);

pub fn tab_rects() -> [Rect; 4] {
    let mut out = [Rect::new(0, 0, 0, 0); 4];
    let mut x = 4;
    for (i, t) in Tab::ALL.iter().enumerate() {
        let w = PixelCanvas::text_width(&format!("F{} {}", i + 1, t.label())) + 8;
        out[i] = Rect::new(x, 13, w, 10);
        x += w + 2;
    }
    out
}

pub fn tabs(c: &mut PixelCanvas, active: Tab, badges: [Badge; 4], locked: [bool; 4], time: f32) {
    for (i, (tab, r)) in Tab::ALL.iter().zip(tab_rects()).enumerate() {
        let label = format!("F{} {}", i + 1, tab.label());
        let on = *tab == active;
        if locked[i] {
            c.dotted_line(r.x, r.y, r.right() - 1, r.y, 2, DIM);
            c.dotted_line(r.x, r.bottom() - 1, r.right() - 1, r.bottom() - 1, 2, DIM);
            c.text(r.x + 4, r.y + 2, &label, DIM);
            continue;
        }
        // A badge makes an idle tab blink: it wants you.
        let calling = badges[i].0 > 0 && !on && (time * 2.0) as i32 % 2 == 0;
        if on {
            c.fill_rect(r.x, r.y, r.w, r.h, BRIGHT);
            c.text(r.x + 4, r.y + 2, &label, BLACK);
        } else if calling {
            c.rect(r.x, r.y, r.w, r.h, BRIGHT);
            c.text(r.x + 4, r.y + 2, &label, BRIGHT);
        } else {
            c.rect(r.x, r.y, r.w, r.h, DIM);
            c.text(r.x + 4, r.y + 2, &label, MID);
        }
    }
}

/// The radio log. Long lines wrap; the newest message types itself out.
#[derive(Default, Clone)]
pub struct Log {
    lines: Vec<String>,
    /// Index of the first line of the newest message.
    group: usize,
    typed: f32,
}

const LOG_COLS: usize = 49;

impl Log {
    pub fn push(&mut self, s: impl Into<String>) {
        let s: String = s.into();
        self.group = self.lines.len();
        let wrapped = kit::wrap(&s, LOG_COLS);
        if wrapped.is_empty() {
            self.group = self.lines.len();
            return;
        }
        self.lines.extend(wrapped);
        self.typed = 0.0;
    }
    pub fn tick(&mut self, dt: f32) {
        self.typed += dt * 60.0;
    }
    /// True while the newest message is still typing, and for a moment after.
    pub fn busy(&self) -> bool {
        let g = self.group.min(self.lines.len());
        let all: usize = self.lines[g..].iter().map(|l| l.chars().count()).sum();
        !self.lines.is_empty() && (self.typed as usize) < all + 200
    }
    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.lines.len()
    }
    #[allow(dead_code)]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }
    /// True if any line contains `needle`.
    #[allow(dead_code)]
    pub fn contains(&self, needle: &str) -> bool {
        self.lines.iter().any(|l| l.contains(needle))
    }
}

pub fn log_box(c: &mut PixelCanvas, log: &Log, time: f32) {
    let r = Rect::new(4, 168, W - 8, 30);
    let inner = kit::panel(c, r, "RADIO", false);
    let n = log.lines.len();
    let start = n.saturating_sub(3);
    let group = log.group.min(n);
    let typed = log.typed as usize;
    let mut cursor: Option<(i32, i32)> = None;
    for (row, line) in log.lines[start..].iter().enumerate() {
        let idx = start + row;
        let total = line.chars().count();
        let (shown, col) = if idx >= group {
            let before: usize = log.lines[group..idx]
                .iter()
                .map(|l| l.chars().count())
                .sum();
            (typed.saturating_sub(before).min(total), BRIGHT)
        } else {
            (total, if idx + 1 == group { MID } else { DIM })
        };
        let text: String = line.chars().take(shown).collect();
        let y = inner.y + 1 + row as i32 * 8;
        let end = c.text(inner.x, y, &text, col);
        if idx >= group && (shown < total || idx + 1 == n) && cursor.is_none() {
            cursor = Some((end, y));
        }
    }
    if let Some((x, y)) = cursor {
        let all: usize = log.lines[group..].iter().map(|l| l.chars().count()).sum();
        if typed < all || (time * 2.0) as i32 % 2 == 0 {
            c.fill_rect(x, y, 5, 7, BRIGHT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_runs_from_22_to_06() {
        assert_eq!(clock_text(0.0), "22:00");
        assert_eq!(clock_text(119.0), "23:59");
        assert_eq!(clock_text(120.0), "00:00");
        assert_eq!(clock_text(479.0), "05:59");
    }

    #[test]
    fn tab_strip_fits_left_of_the_edge_and_never_overlaps() {
        let rs = tab_rects();
        for w in rs.windows(2) {
            assert!(w[0].right() < w[1].x);
        }
        assert!(rs[3].right() < 248, "leave room for hints on the right");
    }

    #[test]
    fn log_keeps_everything_and_types_newest_first() {
        let mut l = Log::default();
        l.push("ONE");
        l.push("TWO");
        l.push(
            "A VERY LONG MESSAGE THAT SURELY NEEDS TO WRAP ONTO A SECOND LINE OF THE RADIO PANEL",
        );
        l.tick(0.01);
        assert_eq!(l.len(), 4);
        assert!(l.lines().iter().all(|s| s.chars().count() <= 49));
        assert!(l.contains("WRAP"));
        let mut c = PixelCanvas::new(W as u32, H as u32);
        log_box(&mut c, &l, 0.0);
    }
}
