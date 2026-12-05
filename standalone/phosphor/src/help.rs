//! The controls screen, reached from the title menu.

use dust_engine::pixel::PixelCanvas;

use crate::chrome;
use crate::kit::{self, Rect};
use crate::palette::*;

/// (heading, [(key, what it does)])
pub const SECTIONS: [(&str, [(&str, &str); 5]); 5] = [
    (
        "DESK",
        [
            ("ENTER", "LEAN IN"),
            ("ESC", "LEAN OUT, PAUSE"),
            ("F1-F4", "JUMP TO A TAB"),
            ("C", "PET THE CAT"),
            ("N", "NOTEBOOK"),
        ],
    ),
    (
        "NAV",
        [
            ("CLICK", "PLOT A WAYPOINT"),
            ("R-CLICK", "UNDO WAYPOINT"),
            ("TAB", "NEXT SHIP"),
            ("SPACE", "PULSE THE BEACON"),
            ("P", "AUTOPLOT"),
        ],
    ),
    (
        "SURVEY",
        [
            ("ARROWS", "TUNE THE DISH"),
            ("SHIFT", "FINE TUNING"),
            ("TAB", "NEXT SOURCE"),
            ("", "HOLD HOT: SAMPLE"),
            ("", ""),
        ],
    ),
    (
        "STATION",
        [
            ("UP/DN", "PICK A BREAKER"),
            ("L/R", "SET ITS LEVEL"),
            ("HOLD ENTER", "RESET A TRIP"),
            ("1-3", "SWITCH CAMERA"),
            ("", ""),
        ],
    ),
    (
        "COMMS",
        [
            ("UP/DN", "PICK A MESSAGE"),
            ("1-3", "PICK A REPLY"),
            ("ENTER", "SEND IT"),
            ("L/R", "SCROLL TEXT"),
            ("", ""),
        ],
    ),
];

fn box_rect(i: usize) -> Rect {
    let col = (i % 2) as i32;
    let row = (i / 2) as i32;
    Rect::new(8 + col * 156, 22 + row * 54, 148, 51)
}

pub fn draw(c: &mut PixelCanvas, time: f32) {
    c.clear(BLACK);
    c.text(5, 2, "CONTROLS", BRIGHT);
    c.text_right(
        chrome::W - 5,
        2,
        if kit::pad_prompts() {
            "CONTROLLER"
        } else {
            "KEYBOARD AND MOUSE"
        },
        MID,
    );
    c.hline(3, chrome::W - 4, 11, DIM);
    for (i, (name, rows)) in SECTIONS.iter().enumerate() {
        let r = box_rect(i);
        let inner = kit::panel(c, r, name, i == 0);
        for (k, (key, what)) in rows.iter().enumerate() {
            let y = inner.y + 3 + k as i32 * 8;
            if !key.is_empty() {
                c.text(inner.x, y, kit::key_label(key), BRIGHT);
            }
            c.text_right(inner.right(), y, what, MID);
        }
    }
    let r = box_rect(5);
    let inner = kit::panel(c, r, "THE JOB", false);
    for (k, l) in [
        "BRING EVERY SHIP HOME.",
        "WATCH THE DISH, ROOMS",
        "AND THE INBOX.",
        "THE LIGHT NEVER SLEEPS.",
    ]
    .iter()
    .enumerate()
    {
        c.text(
            inner.x,
            inner.y + 3 + k as i32 * 8,
            l,
            if k == 3 { BRIGHT } else { MID },
        );
    }
    let _ = time;
    let x = kit::hint(c, 8, 189, "ENTER", "BACK");
    if !kit::pad_prompts() {
        c.text(x + 8, 189, "A CONTROLLER WORKS TOO", DIM);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_boxes_fit_the_screen_and_each_other() {
        let rects: Vec<Rect> = (0..6).map(box_rect).collect();
        for (i, a) in rects.iter().enumerate() {
            assert!(
                a.x >= 0 && a.right() <= chrome::W && a.bottom() <= 188,
                "box {i} leaves the screen"
            );
            for b in &rects[i + 1..] {
                let apart =
                    a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y;
                assert!(apart, "boxes overlap");
            }
        }
    }

    #[test]
    fn every_line_fits_its_box() {
        for (name, rows) in SECTIONS {
            for (key, what) in rows {
                for k in [key, kit::pad_label(key)] {
                    let w = PixelCanvas::text_width(k) + PixelCanvas::text_width(what) + 6;
                    assert!(w <= 148 - 8, "{name}: '{k}' + '{what}' is too wide ({w})");
                }
            }
        }
    }

    #[test]
    fn draws() {
        let mut c = PixelCanvas::new(320, 200);
        draw(&mut c, 0.0);
    }
}
