//! The booth: a window onto the belt, the monitor, a mug going cold, and the
//! station cat asleep on the warm relay. Leaning in zooms into the console.
//!
//! Drawn procedurally in the same four greens; amber appears only on the mug,
//! the cat's eyes and (elsewhere) Mara's callsign.

use dust_engine::pixel::PixelCanvas;
use glam::Vec2;

use crate::kit::Rect;
use crate::palette::*;

/// Where the console's screen sits on the desk.
pub const SCREEN: Rect = Rect::new(104, 90, 112, 70);
const WINDOW: Rect = Rect::new(20, 8, 280, 72);

pub struct View<'a> {
    pub time: f32,
    pub sweep: f32,
    /// 0..1 flash when the beacon pulses.
    pub pulse: f32,
    /// 0..1 dread: stars thin, the cat lifts her head.
    pub tension: f32,
    /// Ships waiting for a lane: the monitor LED blinks.
    pub waiting: u32,
    /// Ships logged home / lost tonight, drawn as tally marks on the ledger sheet.
    pub home: u32,
    pub lost: u32,
    /// Seconds left of the cat's purr (she was just petted).
    pub purr: f32,
    /// Open questions in the notebook: a mark on its cover.
    pub questions: usize,
    /// The guided first night's note taped over the ledger, while at the desk.
    pub guide_note: bool,
    pub console: &'a PixelCanvas,
}

fn hash(n: i32) -> u32 {
    let mut x = (n as u32).wrapping_mul(0x9E37_79B1) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^ (x >> 12)
}

fn window(c: &mut PixelCanvas, v: &View) {
    let w = WINDOW;
    c.fill_rect(w.x, w.y, w.w, w.h, BLACK);
    // Stars: a fixed field that thins out as the night turns.
    let keep = 1.0 - 0.55 * v.tension;
    for i in 0..110 {
        let h = hash(i);
        if (h % 100) as f32 / 100.0 > keep {
            continue;
        }
        let x = w.x + 3 + (h >> 8) as i32 % (w.w - 6);
        let y = w.y + 3 + (h >> 18) as i32 % (w.h - 18);
        let tw = ((v.time * (0.6 + (h % 7) as f32 * 0.15) + i as f32).sin() > 0.82) as i32;
        c.set(
            x,
            y,
            if tw == 1 {
                BRIGHT
            } else if h % 5 == 0 {
                MID
            } else {
                DIM
            },
        );
    }
    // The moonlet and the beacon mast.
    let ground = w.y + w.h - 12;
    for x in 0..w.w - 4 {
        let fx = x as f32 / (w.w - 4) as f32;
        let h = (6.0 * (fx * 5.0 + 1.0).sin() + 3.0 * (fx * 13.0).sin()).abs() as i32 / 2;
        c.vline(w.x + 2 + x, ground - h, w.y + w.h - 3, DIM);
        c.set(w.x + 2 + x, ground - h, MID);
    }
    let (mx, my) = (w.x + w.w - 56, ground - 24);
    c.vline(mx, my, ground, MID);
    c.vline(mx + 1, my, ground, DIM);
    c.hline(mx - 3, mx + 4, my + 6, DIM);
    // The beam: a cone swung by the sweep arm, strongest when it faces us.
    let facing = v.sweep.cos();
    let reach = 14.0 + 120.0 * facing.max(0.0).powi(2);
    let dir = Vec2::new(-1.0, -0.12 + 0.2 * v.sweep.sin());
    for k in 0..6 {
        let spread = (k as f32 - 2.5) * 0.045;
        for d in (4..reach as i32).step_by(2) {
            let p = Vec2::new(mx as f32, (my) as f32)
                + (dir + Vec2::new(0.0, spread)).normalize() * d as f32;
            let (x, y) = (p.x as i32, p.y as i32);
            if x > w.x + 1 && y > w.y + 1 && y < ground - 1 && (x + y + k) % 2 == 0 {
                c.set(x, y, if k == 2 || k == 3 { MID } else { DIM });
            }
        }
    }
    c.fill_rect(
        mx - 1,
        my - 2,
        3,
        3,
        if facing > 0.0 || v.pulse > 0.2 {
            BRIGHT
        } else {
            MID
        },
    );
    if v.pulse > 0.0 {
        c.circle(
            mx,
            my - 1,
            (v.pulse * 18.0) as i32 + 3,
            if v.pulse > 0.5 { BRIGHT } else { MID },
        );
    }
    // Frame with a deep sill.
    c.rect(w.x - 2, w.y - 2, w.w + 4, w.h + 4, MID);
    c.rect(w.x - 1, w.y - 1, w.w + 2, w.h + 2, DIM);
    c.hline(w.x - 6, w.right() + 5, w.bottom() + 3, MID);
    c.hline(w.x - 6, w.right() + 5, w.bottom() + 4, DIM);
    // Mullion.
    c.vline(w.x + w.w / 2, w.y, w.bottom() - 1, DIM);
}

/// Outline-then-fill so every shape has the same clean edge.
fn blob(c: &mut PixelCanvas, shapes: &[(i32, i32, i32)], rects: &[(i32, i32, i32, i32)]) {
    for &(x, y, r) in shapes {
        c.fill_circle(x, y, r + 1, MID);
    }
    for &(x, y, w, h) in rects {
        c.fill_rect(x - 1, y - 1, w + 2, h + 2, MID);
    }
    for &(x, y, r) in shapes {
        c.fill_circle(x, y, r, DIM);
    }
    for &(x, y, w, h) in rects {
        c.fill_rect(x, y, w, h, DIM);
    }
}

fn cat(c: &mut PixelCanvas, v: &View) {
    let (x, y) = (252, 150);
    // The relay she sleeps on: a warm box with a status LED.
    c.fill_rect(x - 22, y + 14, 66, 22, BLACK);
    c.rect(x - 22, y + 14, 66, 22, MID);
    c.hline(x - 20, x + 40, y + 18, DIM);
    for i in 0..6 {
        c.set(
            x - 16 + i * 5,
            y + 26,
            if ((v.time * 1.5) as i32 + i) % 3 == 0 {
                BRIGHT
            } else {
                DIM
            },
        );
    }
    let breathe = if v.purr > 0.0 {
        ((v.time * 30.0).sin() > 0.0) as i32
    } else {
        ((v.time * 1.1).sin() * 0.6) as i32
    };
    // Loaf body and head.
    blob(
        c,
        &[
            (x, y + 6 - breathe, 11),
            (x + 14, y + 8, 8),
            (x - 10, y + 8, 7),
        ],
        &[(x - 12, y + 6, 36, 8)],
    );
    let head_up = v.tension > 0.55 || v.purr > 0.0;
    let (hx, hy) = (x - 14, y + if head_up { -1 } else { 4 });
    blob(c, &[(hx, hy, 6)], &[]);
    // Ears.
    for (ex, dir) in [(hx - 5, -1), (hx + 2, 1)] {
        c.polygon(
            &[
                (ex, hy - 4),
                (ex + 3, hy - 4),
                (ex + if dir < 0 { 0 } else { 3 }, hy - 9),
            ],
            MID,
        );
    }
    // Eyes: closed lines most of the time, amber slits when she wakes, rarely a blink.
    let open = head_up || ((v.time * 0.37).sin() > 0.97);
    if v.purr > 0.0 {
        // Content: eyes squeezed into little arches.
        for ex in [hx - 4, hx + 1] {
            c.set(ex, hy, AMBER);
            c.set(ex + 1, hy - 1, AMBER);
            c.set(ex + 2, hy, AMBER);
        }
        // Purr lines rising off her back.
        for k in 0..3 {
            let ph = (v.time * 1.6 + k as f32 * 0.33).fract();
            let py = y - 2 - (ph * 10.0) as i32;
            let px = x + 2 + k * 7;
            if ph < 0.8 {
                c.set(px, py, MID);
                c.set(px + 1, py - 1, DIM);
                c.set(px + 2, py, MID);
            }
        }
    } else if open {
        c.hline(hx - 4, hx - 3, hy - 1, AMBER);
        c.hline(hx + 1, hx + 2, hy - 1, AMBER);
        c.set(hx - 4, hy, AMBER);
        c.set(hx + 2, hy, AMBER);
    } else {
        c.hline(hx - 4, hx - 2, hy, MID);
        c.hline(hx + 1, hx + 3, hy, MID);
    }
    // Tail flicks.
    let flick = ((v.time * 0.8).sin() * 3.0) as i32;
    c.line(x + 22, y + 12, x + 30, y + 10 + flick, MID);
    c.line(x + 30, y + 10 + flick, x + 33, y + 6 + flick, MID);
}

fn mug(c: &mut PixelCanvas, v: &View) {
    let (x, y) = (50, 170);
    c.fill_rect(x, y, 16, 18, BLACK);
    c.rect(x, y, 16, 18, AMBER);
    c.rect(x + 16, y + 4, 5, 9, AMBER);
    c.hline(x + 2, x + 13, y + 3, AMBER);
    // Steam: three wisps that thin out as the coffee goes cold over the night.
    let warmth = (1.0 - v.tension).max(0.0);
    for k in 0..3 {
        let phase = v.time * 0.9 + k as f32 * 2.1;
        for j in 0..9 {
            let t = j as f32 / 9.0;
            if t > warmth + 0.2 {
                break;
            }
            let wx = x + 4 + k * 4 + ((phase + t * 4.0).sin() * 2.0) as i32;
            let wy = y - 2 - j * 2;
            if (j + k) % 2 == 0 {
                c.set(wx, wy, if j < 4 { MID } else { DIM });
            }
        }
    }
}

/// The paper ledger beside the monitor: a tally mark for every ship brought home.
fn ledger(c: &mut PixelCanvas, v: &View) {
    let r = Rect::new(14, 96, 68, 54);
    c.fill_rect(r.x, r.y, r.w, r.h, BLACK);
    c.rect(r.x, r.y, r.w, r.h, MID);
    c.hline(r.x + 1, r.right() - 2, r.y + 11, DIM);
    c.text(r.x + 4, r.y + 3, "LEDGER", MID);
    // Ruled lines.
    for k in 0..4 {
        c.hline(r.x + 4, r.right() - 5, r.y + 22 + k * 8, DIM);
    }
    // Tally marks in fives: four strokes and a slash.
    let (mut x, mut y) = (r.x + 5, r.y + 14);
    let mut left = v.home.min(30);
    while left > 0 {
        let n = left.min(5);
        for i in 0..n.min(4) {
            c.vline(x + i as i32 * 3, y, y + 5, BRIGHT);
        }
        if n == 5 {
            c.line(x - 1, y + 5, x + 10, y, BRIGHT);
        }
        left -= n;
        x += 15;
        if x > r.right() - 16 {
            x = r.x + 5;
            y += 8;
        }
    }
    // Lost ships: a small X each, along the bottom.
    for i in 0..v.lost.min(8) {
        let (lx, ly) = (r.x + 5 + i as i32 * 7, r.bottom() - 8);
        c.line(lx, ly, lx + 4, ly + 4, MID);
        c.line(lx + 4, ly, lx, ly + 4, MID);
    }
    // A pen.
    c.line(
        r.right() - 6,
        r.bottom() + 6,
        r.right() + 8,
        r.bottom() - 6,
        MID,
    );
}

fn keyboard(c: &mut PixelCanvas, v: &View) {
    let r = Rect::new(96, 176, 128, 18);
    c.fill_rect(r.x, r.y, r.w, r.h, BLACK);
    c.rect(r.x, r.y, r.w, r.h, MID);
    for row in 0..3 {
        for col in 0..20 {
            let lit = ((v.time * 7.0) as i32 + col * 3 + row) % 97 == 0;
            c.fill_rect(
                r.x + 3 + col * 6,
                r.y + 3 + row * 4,
                4,
                2,
                if lit { BRIGHT } else { DIM },
            );
        }
    }
}

fn monitor(c: &mut PixelCanvas, v: &View, lean: f32) {
    // Housing.
    c.fill_rect(92, 82, 136, 92, BLACK);
    c.rect(92, 82, 136, 92, MID);
    c.rect(94, 84, 132, 88, DIM);
    c.hline(120, 200, 178, DIM);
    // Screen: the live console, shrunk.
    c.blit_scaled(
        v.console,
        0,
        0,
        v.console.width(),
        v.console.height(),
        SCREEN.x,
        SCREEN.y,
        SCREEN.w,
        SCREEN.h,
    );
    if lean < 0.05 {
        // A slight glass reflection and a status LED.
        for i in 0..SCREEN.w / 3 {
            c.set(SCREEN.x + 4 + i, SCREEN.y + 2 + i / 6, DIM);
        }
        let blink = v.waiting > 0 && (v.time * 3.0) as i32 % 2 == 0;
        c.fill_rect(212 + 4, 168, 4, 2, if blink { BRIGHT } else { DIM });
        c.text(
            100,
            164,
            if v.waiting > 0 { "CONTACT" } else { "" },
            if blink { BRIGHT } else { MID },
        );
    }
}

/// Draws the booth and the console zoomed by `lean` (0 = at rest, 1 = full screen).
pub fn draw(c: &mut PixelCanvas, v: &View, lean: f32) {
    c.clear(BLACK);
    window(c, v);
    // Desk edge.
    c.hline(0, 319, 150, DIM);
    c.hline(0, 319, 151, MID);
    for x in (0..320).step_by(16) {
        c.vline(x, 152, 199, DIM);
    }
    cat(c, v);
    mug(c, v);
    keyboard(c, v);
    ledger(c, v);
    notebook(c, v);
    hints(c, v);
    monitor(c, v, lean);
    if v.guide_note && lean <= 0.0 {
        guide_note(c);
    }
    if lean > 0.0 {
        let e = lean * lean * (3.0 - 2.0 * lean);
        let l = |a: i32, b: i32| (a as f32 + (b - a) as f32 * e).round() as i32;
        c.fill_rect(0, 0, 0, 0, BLACK);
        let (x, y, w, h) = (
            l(SCREEN.x, 0),
            l(SCREEN.y, 0),
            l(SCREEN.w, 320),
            l(SCREEN.h, 200),
        );
        // Dim the room as we lean in.
        if lean > 0.3 {
            c.fill_rect(0, 0, 320, 200, BLACK);
        }
        c.blit_scaled(
            v.console,
            0,
            0,
            v.console.width(),
            v.console.height(),
            x,
            y,
            w,
            h,
        );
    }
}

/// The keeper's notebook, on the desk by the mug. A mark on the cover when
/// a question is open.
const NOTEBOOK: Rect = Rect::new(8, 160, 34, 26);

fn notebook(c: &mut PixelCanvas, v: &View) {
    let r = NOTEBOOK;
    c.fill_rect(r.x, r.y, r.w, r.h, BLACK);
    c.rect(r.x, r.y, r.w, r.h, MID);
    c.vline(r.x + 4, r.y + 1, r.bottom() - 2, DIM);
    for k in 0..3 {
        c.hline(r.x + 8, r.right() - 4, r.y + 8 + k * 5, DIM);
    }
    if v.questions > 0 {
        let on = (v.time * 1.5) as i32 % 2 == 0;
        c.text(r.right() - 9, r.y + 3, "?", if on { BRIGHT } else { MID });
    }
}

/// Quiet key reminders along the front edge of the desk.
fn hints(c: &mut PixelCanvas, _v: &View) {
    let items: Vec<(&str, &str)> = [("N", "NOTES"), ("C", "CAT")]
        .iter()
        .map(|(k, w)| (crate::kit::key_label(k), *w))
        .collect();
    // Right-aligned to the desk edge, whatever the prompts are called.
    let total: i32 = items
        .iter()
        .map(|(k, w)| PixelCanvas::text_width(k) + PixelCanvas::text_width(w) + 14)
        .sum::<i32>()
        - 10;
    let mut x = 314 - total;
    for (k, what) in items {
        let w = PixelCanvas::text_width(k);
        c.fill_rect(x - 2, 191, w + PixelCanvas::text_width(what) + 9, 9, BLACK);
        c.text(x, 192, k, MID);
        c.text(x + w + 4, 192, what, DIM);
        x += w + PixelCanvas::text_width(what) + 14;
    }
}

pub fn notebook_hit(p: Vec2) -> bool {
    NOTEBOOK.contains(p)
}

/// The cat and her relay box.
const NOTE: Rect = Rect::new(2, 84, 90, 66);
const SKIP: Rect = Rect::new(4, 136, 86, 12);

/// Anselm's first note, taped over the ledger on the guided night.
fn guide_note(c: &mut PixelCanvas) {
    let r = NOTE;
    crate::kit::cover(c, r);
    let inner = crate::kit::panel(c, r, "ANSELM", true);
    for (i, l) in ["SIT DOWN.", "LEAN IN AND", "WATCH THE", "RADAR."].iter().enumerate() {
        c.text(inner.x, inner.y + 2 + i as i32 * 9, l, MID);
    }
    crate::kit::hint(c, inner.x, inner.y + 41, "ENTER", "LEAN IN");
    crate::kit::hint(c, inner.x, inner.y + 51, "BKSP", "SKIP");
}

/// Click on the "I know this" line of the guided note.
pub fn skip_hit(p: Vec2) -> bool {
    SKIP.contains(p)
}

pub fn cat_hit(p: Vec2) -> bool {
    Rect::new(226, 136, 74, 50).contains(p)
}

pub fn monitor_hit(p: Vec2) -> bool {
    Rect::new(92, 82, 136, 92).contains(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(c: &PixelCanvas) -> usize {
        c.pixels().chunks(4).filter(|p| p[1] > 0).count()
    }

    #[test]
    fn booth_draws_and_uses_amber_only_where_allowed() {
        let console = PixelCanvas::new(320, 200);
        let mut c = PixelCanvas::new(320, 200);
        let v = View {
            time: 3.0,
            sweep: 0.5,
            pulse: 0.0,
            tension: 0.8,
            waiting: 1,
            home: 7,
            lost: 2,
            purr: 0.0,
            questions: 0,
            guide_note: false,
            console: &console,
        };
        draw(&mut c, &v, 0.0);
        assert!(lit(&c) > 1500, "booth is nearly empty");
        let amber = c
            .pixels()
            .chunks(4)
            .filter(|p| p[0] == 255 && p[1] == 0xB3)
            .count();
        assert!(amber > 20, "the mug should be amber");
        // Amber lives only on the mug (left) and the cat (right), never in the window or on the monitor.
        for y in 0..200 {
            for x in 0..320 {
                let p = c.get(x, y).unwrap();
                if p == AMBER {
                    assert!(
                        !(WINDOW.contains(Vec2::new(x as f32, y as f32))),
                        "amber in the window at {x},{y}"
                    );
                    assert!(
                        !SCREEN.contains(Vec2::new(x as f32, y as f32)),
                        "amber on the screen at {x},{y}"
                    );
                }
            }
        }
    }

    #[test]
    fn leaning_all_the_way_in_shows_exactly_the_console() {
        let mut console = PixelCanvas::new(320, 200);
        console.fill_rect(10, 10, 50, 50, BRIGHT);
        let mut c = PixelCanvas::new(320, 200);
        let v = View {
            time: 0.0,
            sweep: 0.0,
            pulse: 0.0,
            tension: 0.0,
            waiting: 0,
            home: 0,
            lost: 0,
            purr: 1.0,
            questions: 2,
            guide_note: false,
            console: &console,
        };
        draw(&mut c, &v, 1.0);
        assert_eq!(c.pixels(), console.pixels());
    }

    #[test]
    fn monitor_hit_test() {
        assert!(monitor_hit(Vec2::new(160.0, 120.0)));
        assert!(!monitor_hit(Vec2::new(10.0, 10.0)));
    }
}
