//! The console's design language, in one place so every screen speaks it.
//!
//! * Everything sits on a 4 px grid; text on an 8 px baseline.
//! * Four greens only. DIM draws structure, MID draws content, BRIGHT draws what
//!   the player can act on. Inverse (black on BRIGHT) means "selected".
//! * Panels have a notched title; values are right-aligned; no decoration
//!   that does not carry information.

use dust_engine::pixel::{Color, PixelCanvas};
use glam::Vec2;

use crate::palette::*;

thread_local! {
    static PAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Switches every on-screen key prompt between keyboard keys and controller buttons.
pub fn set_pad_prompts(on: bool) {
    PAD.with(|p| p.set(on));
}

pub fn pad_prompts() -> bool {
    PAD.with(|p| p.get())
}

/// The controller button for a keyboard prompt (see `main.rs` for the mapping).
/// `what` tells the two uses of ESC apart: the menu is START, backing out is B.
pub fn pad_label<'a>(key: &'a str, what: &str) -> &'a str {
    match key {
        "ENTER" | "CLICK" | "1-0" => "A",
        "HOLD ENTER" => "HOLD A",
        "ESC" => {
            if what == "MENU" {
                "START"
            } else {
                "B"
            }
        }
        "R-CLICK" | "C" | "BKSP" => "B",
        "TAB" | "1-3" => "Y",
        "SPC" | "SPACE" => "X",
        "SHIFT" => "RT",
        "," => "LT+LEFT",
        "." => "LT+RIGHT",
        "B" => "LT+X",
        "F1-F4" | "Q/E" => "LB/RB",
        "N" => "VIEW",
        "M" => "L3",
        "H" | "P" => "R3",
        "UP/DN" | "L/R" | "LEFT/RIGHT" | "ARW" | "ARROWS" => "DPAD",
        other => other,
    }
}

/// `key` as the player should read it right now.
pub fn key_label<'a>(key: &'a str, what: &str) -> &'a str {
    if pad_prompts() {
        pad_label(key, what)
    } else {
        key
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(&self, p: Vec2) -> bool {
        p.x >= self.x as f32
            && p.y >= self.y as f32
            && p.x < (self.x + self.w) as f32
            && p.y < (self.y + self.h) as f32
    }
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
    pub fn inset(&self, d: i32) -> Rect {
        Rect::new(
            self.x + d,
            self.y + d,
            (self.w - 2 * d).max(0),
            (self.h - 2 * d).max(0),
        )
    }
}

/// A framed region with a notched title. Returns the inner content rect.
pub fn panel(c: &mut PixelCanvas, r: Rect, title: &str, active: bool) -> Rect {
    let line = if active { MID } else { DIM };
    c.rect(r.x, r.y, r.w, r.h, line);
    // Corner ticks: the frame reads as hardware, not a box.
    for (cx, cy, dx, dy) in [(r.x, r.y, 1, 1), (r.right() - 1, r.y, -1, 1), (r.x, r.bottom() - 1, 1, -1), (r.right() - 1, r.bottom() - 1, -1, -1)] {
        c.set(cx + dx, cy + dy, line);
        c.set(cx + 2 * dx, cy + dy, line);
        c.set(cx + dx, cy + 2 * dy, line);
    }
    if !title.is_empty() {
        let tw = PixelCanvas::text_width(title) + 6;
        c.fill_rect(r.x + 5, r.y - 1, tw, 3, BLACK);
        c.text(r.x + 8, r.y - 3, title, if active { BRIGHT } else { MID });
        c.hline(r.x + 5, r.x + 5 + tw, r.y + 4, line);
    }
    r.inset(4)
}

/// Blacks out `r` and forgets any recorded text under it, so a note laid over
/// the picture does not count as overlapping what it hides.
pub fn cover(c: &mut PixelCanvas, r: Rect) {
    c.fill_rect(r.x, r.y, r.w, r.h, BLACK);
    if let Some(log) = &mut c.text_log {
        log.retain(|b| {
            b.x >= r.right() || b.x + b.w <= r.x || b.y >= r.bottom() || b.y + b.h <= r.y
        });
    }
}

/// Corner brackets (selection / focus).
pub fn brackets(c: &mut PixelCanvas, r: Rect, len: i32, col: Color) {
    for (cx, dx) in [(r.x, 1), (r.right() - 1, -1)] {
        for (cy, dy) in [(r.y, 1), (r.bottom() - 1, -1)] {
            c.hline(cx, cx + dx * (len - 1), cy, col);
            c.vline(cx, cy, cy + dy * (len - 1), col);
        }
    }
}

/// Segmented meter, `frac` in 0..1.
pub fn meter(c: &mut PixelCanvas, r: Rect, frac: f32, col: Color) {
    c.rect(r.x, r.y, r.w, r.h, DIM);
    let inner = r.inset(2);
    let filled = (inner.w as f32 * frac.clamp(0.0, 1.0)).round() as i32;
    c.fill_rect(inner.x, inner.y, filled, inner.h, col);
    // Segment ticks every 4 px keep it reading as an instrument, not a progress bar.
    let mut x = inner.x + 3;
    while x < inner.x + filled {
        c.vline(x, inner.y, inner.y + inner.h - 1, BLACK);
        x += 4;
    }
}

/// Label on the left, value on the right, on one baseline.
pub fn kv(c: &mut PixelCanvas, x: i32, y: i32, w: i32, label: &str, value: &str, vcol: Color) {
    c.text(x, y, label, MID);
    c.text_right(x + w, y, value, vcol);
}

/// A list row; `selected` draws it inverted.
pub fn row(c: &mut PixelCanvas, r: Rect, selected: bool, label: &str, right: &str) {
    if selected {
        c.fill_rect(r.x, r.y, r.w, r.h, BRIGHT);
        c.text(r.x + 3, r.y + (r.h - 7) / 2, label, BLACK);
        c.text_right(r.right() - 3, r.y + (r.h - 7) / 2, right, BLACK);
    } else {
        c.text(r.x + 3, r.y + (r.h - 7) / 2, label, MID);
        c.text_right(r.right() - 3, r.y + (r.h - 7) / 2, right, MID);
    }
}

/// A keycap followed by what it does: `[SPACE] PULSE`. Returns the next x.
pub fn hint(c: &mut PixelCanvas, x: i32, y: i32, key: &str, what: &str) -> i32 {
    let key = key_label(key, what);
    let kw = PixelCanvas::text_width(key) + 5;
    c.rect(x, y - 1, kw, 9, DIM);
    c.text(x + 3, y, key, MID);
    let end = c.text(x + kw + 3, y, what, MID);
    end + 4
}

/// A clickable button; returns its rect so the caller can hit-test it.
pub fn button(c: &mut PixelCanvas, r: Rect, label: &str, hot: bool, enabled: bool) -> Rect {
    if !enabled {
        c.rect(r.x, r.y, r.w, r.h, DIM);
        c.text_centered(r.x + r.w / 2, r.y + (r.h - 7) / 2, label, DIM);
    } else if hot {
        c.fill_rect(r.x, r.y, r.w, r.h, BRIGHT);
        c.text_centered(r.x + r.w / 2, r.y + (r.h - 7) / 2, label, BLACK);
    } else {
        c.rect(r.x, r.y, r.w, r.h, MID);
        c.text_centered(r.x + r.w / 2, r.y + (r.h - 7) / 2, label, MID);
    }
    r
}

/// Word-wraps `text` to `max_chars` columns.
pub fn wrap(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        if !cur.is_empty() && cur.chars().count() + 1 + word.chars().count() > max_chars {
            lines.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Number formatted with a thin grouping for credits: 1 240.
pub fn credits(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrap_respects_width_and_keeps_words() {
        let l = wrap("THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG", 12);
        assert!(l.iter().all(|s| s.chars().count() <= 12), "{l:?}");
        assert_eq!(l.join(" "), "THE QUICK BROWN FOX JUMPS OVER THE LAZY DOG");
        assert_eq!(
            wrap("SUPERCALIFRAGILISTIC", 5),
            vec!["SUPERCALIFRAGILISTIC"]
        );
        assert!(wrap("", 10).is_empty());
    }

    #[test]
    fn credits_groups_thousands() {
        assert_eq!(credits(0), "0");
        assert_eq!(credits(999), "999");
        assert_eq!(credits(1240), "1 240");
        assert_eq!(credits(1234567), "1 234 567");
    }

    #[test]
    fn rect_contains_and_inset() {
        let r = Rect::new(10, 10, 20, 10);
        assert!(r.contains(Vec2::new(10.0, 10.0)));
        assert!(!r.contains(Vec2::new(30.0, 10.0)));
        assert_eq!(r.inset(2), Rect::new(12, 12, 16, 6));
    }

    #[test]
    fn widgets_draw_inside_the_canvas_without_panicking() {
        let mut c = PixelCanvas::new(320, 200);
        let inner = panel(&mut c, Rect::new(4, 25, 100, 60), "TITLE", true);
        meter(&mut c, Rect::new(inner.x, inner.y, 60, 7), 0.5, BRIGHT);
        row(
            &mut c,
            Rect::new(inner.x, inner.y + 10, 90, 9),
            true,
            "ROW",
            "OK",
        );
        hint(&mut c, 8, 190, "ENTER", "LOCK");
        button(&mut c, Rect::new(200, 100, 40, 11), "GO", true, true);
        brackets(&mut c, Rect::new(0, 0, 320, 200), 5, BRIGHT);
        assert!(c.pixels().chunks(4).any(|p| p[1] > 0));
    }
}
