//! Cards, chips, portraits and the little rooms. Everything is drawn from rectangles and bitmaps.

use dust_engine::pixel::{Color, PixelCanvas};

use crate::cards::Card;
use crate::palette::*;

const HEART: [&str; 7] = [".XX.XX.", "XXXXXXX", "XXXXXXX", ".XXXXX.", "..XXX..", "...X...", "......."];
const DIAMOND: [&str; 7] = ["...X...", "..XXX..", ".XXXXX.", "XXXXXXX", ".XXXXX.", "..XXX..", "...X..."];
const SPADE: [&str; 7] = ["...X...", "..XXX..", ".XXXXX.", "XXXXXXX", "XXXXXXX", "...X...", "..XXX.."];
const CLUB: [&str; 7] = ["..XXX..", "..XXX..", "XXXXXXX", "XXXXXXX", "XX.X.XX", "...X...", "..XXX.."];

/// A 7x7 suit pip, `scale` pixels to the dot.
pub fn suit(c: &mut PixelCanvas, x: i32, y: i32, suit: u8, col: Color, scale: i32) {
    let bm = match suit {
        0 => &SPADE,
        1 => &HEART,
        2 => &DIAMOND,
        _ => &CLUB,
    };
    for (r, row) in bm.iter().enumerate() {
        for (k, ch) in row.chars().enumerate() {
            if ch == 'X' {
                c.fill_rect(x + k as i32 * scale, y + r as i32 * scale, scale, scale, col);
            }
        }
    }
}

pub const CARD_W: i32 = 22;
pub const CARD_H: i32 = 30;

fn ink(card: &Card) -> Color {
    if card.red() {
        RED
    } else {
        INK
    }
}

/// Dark rank text on a bright card gets eaten by the CRT bloom, so the rank
/// is cream on a solid suit-coloured badge.
fn badge(c: &mut PixelCanvas, x: i32, y: i32, t: &str, col: Color, scale: i32) {
    let w = Canvas_text_w(t, scale) + 2 * scale + 1;
    let h = 7 * scale + 2 * scale;
    c.fill_rect(x, y, w, h, col);
    if scale == 1 {
        c.text(x + 1, y + 1, t, BRIGHT);
    } else {
        c.text_scaled(x + scale, y + scale, t, BRIGHT, scale);
    }
}

#[allow(non_snake_case)]
fn Canvas_text_w(t: &str, scale: i32) -> i32 {
    PixelCanvas::text_width_scaled(t, scale)
}

/// A face-up card, top-left at (x, y); `scale` 1 is 22x30, 2 is 44x60.
pub fn card(c: &mut PixelCanvas, x: i32, y: i32, card: &Card, scale: i32) {
    let (w, h) = (CARD_W * scale, CARD_H * scale);
    c.fill_rect(x, y, w, h, BRIGHT);
    c.rect(x, y, w, h, INK);
    // rounded corners
    for (cx, cy) in [(x, y), (x + w - 1, y), (x, y + h - 1), (x + w - 1, y + h - 1)] {
        c.set(cx, cy, BLACK);
    }
    let col = ink(card);
    let label = card.label();
    if scale == 1 {
        badge(c, x + 1, y + 1, &label, col, 1);
        suit(c, x + 15, y + 2, card.suit, col, 1);
        suit(c, x + 4, y + 14, card.suit, col, 2);
    } else {
        badge(c, x + 2, y + 2, &label, col, 2);
        suit(c, x + 30, y + 4, card.suit, col, 2);
        suit(c, x + 8, y + 28, card.suit, col, 4);
    }
}

/// A face-down card.
pub fn card_back(c: &mut PixelCanvas, x: i32, y: i32, scale: i32) {
    let (w, h) = (CARD_W * scale, CARD_H * scale);
    c.fill_rect(x, y, w, h, BRIGHT);
    c.fill_rect(x + scale, y + scale, w - 2 * scale, h - 2 * scale, hexc(0x7a1f2a));
    c.rect(x, y, w, h, INK);
    // lattice
    let step = 4 * scale;
    let mut i = step;
    while i < w + h {
        for d in 0..(w - 2 * scale).min(h - 2 * scale) {
            let (px, py) = (x + scale + d, y + scale + (i - d).clamp(0, h - 2 * scale - 1));
            if (i - d) >= 0 && (i - d) < h - 2 * scale && (d + i) % 2 == 0 {
                c.set(px, py, hexc(0xb34a58));
            }
        }
        i += step;
    }
    c.rect(x + 2 * scale, y + 2 * scale, w - 4 * scale, h - 4 * scale, hexc(0xd88a94));
}

fn hexc(v: u32) -> Color {
    dust_engine::pixel::hex(v)
}

/// A small card for lists: 13x17, rank and a pip.
pub fn card_mini(c: &mut PixelCanvas, x: i32, y: i32, card: &Card) {
    c.fill_rect(x, y, 13, 17, BRIGHT);
    c.rect(x, y, 13, 17, INK);
    let col = ink(card);
    let l = card.label();
    badge(c, x + 1, y + 1, &l, col, 1);
    suit(c, x + 4, y + 11, card.suit, col, 1);
}

/// A tag under a card: +1, 0, -1.
pub fn tag_mark(c: &mut PixelCanvas, cx: i32, y: i32, tag: i32) {
    let s = if tag > 0 { format!("+{tag}") } else { format!("{tag}") };
    let col = if tag > 0 { GOLD } else if tag < 0 { RED } else { MID };
    c.text_centered(cx, y, &s, col);
}

/// A chip: gold disc with a ring, `n` high stack.
pub fn chip_stack(c: &mut PixelCanvas, x: i32, y: i32, n: i32) {
    for i in 0..n.clamp(1, 12) {
        let yy = y - i * 3;
        c.fill_rect(x, yy, 14, 4, GOLD);
        c.hline(x, x + 13, yy, hexc(0xfff0b0));
        c.hline(x, x + 13, yy + 3, hexc(0x8a6a1a));
        for k in [2, 6, 10] {
            c.set(x + k, yy + 1, RED);
        }
    }
}

/// The discard tray: `of` slots, `filled` of them stacked.
pub fn tray(c: &mut PixelCanvas, x: i32, y: i32, w: i32, filled_halves: i32, total_halves: i32) {
    c.fill_rect(x, y, w, 22, hexc(0x2a1a10));
    c.rect(x, y, w, 22, hexc(0x6a4a30));
    let inner = w - 6;
    let each = inner as f32 / total_halves as f32;
    for i in 0..filled_halves.clamp(0, total_halves) {
        let px = x + 3 + (i as f32 * each) as i32;
        let wdt = (each as i32 - 1).max(1);
        c.fill_rect(px, y + 4, wdt, 15, BRIGHT);
        c.vline(px, y + 4, y + 18, INK);
    }
    // half-deck ticks
    for i in 0..=total_halves {
        let px = x + 3 + (i as f32 * each) as i32;
        c.vline(px, y + 19, y + 21, MID);
    }
}

/// The Gilded Heron in neon.
pub fn heron(c: &mut PixelCanvas, x: i32, y: i32, t: f32, scale: i32) {
    let flick = if (t * 3.0) as i32 % 11 == 0 { DIM } else { NEON };
    let rows = [
        "......XXX.....",
        ".....XX.XX....",
        ".....XXXXX....",
        "......XX......",
        "......XX......",
        ".....XXX......",
        "....XXXXX.....",
        "...XXXXXXX....",
        "..XXXXXXXXX...",
        ".XXX.XXXXXXXX.",
        "XX...XX..XXXXX",
        ".....XX.......",
        ".....XX.......",
        ".....XX.......",
        "....XXXX......",
        "...XX..XX.....",
    ];
    for (r, row) in rows.iter().enumerate() {
        for (k, ch) in row.chars().enumerate() {
            if ch == 'X' {
                c.fill_rect(x + k as i32 * scale, y + r as i32 * scale, scale, scale, flick);
            }
        }
    }
}

/// A brass lamp throwing a cone of light on the baize.
pub fn lamp_scene(c: &mut PixelCanvas, x: i32, y: i32, w: i32, h: i32, t: f32) {
    c.fill_rect(x, y, w, h, BLACK);
    let cx = x + w / 2;
    // the cone
    for row in 0..h - 8 {
        let half = 6 + row * w / (h * 2) + 0;
        let shade = if row % 2 == 0 { hexc(0x24251a) } else { hexc(0x1d1f16) };
        c.hline(cx - half, cx + half, y + 12 + row, shade);
    }
    // table
    let ty = y + h - 28;
    c.fill_rect(x + 6, ty, w - 12, 20, FELT);
    c.hline(x + 6, x + w - 7, ty, DIM);
    c.hline(x + 6, x + w - 7, ty + 19, hexc(0x0b2517));
    c.rect(x + 6, ty, w - 12, 20, DIM);
    // the lamp
    c.fill_rect(cx - 1, y, 3, 8, hexc(0x6a4a20));
    c.polygon(&[(cx - 9, y + 12), (cx + 9, y + 12), (cx + 4, y + 6), (cx - 4, y + 6)], GOLD);
    c.hline(cx - 9, cx + 9, y + 12, hexc(0xfff0b0));
    // a fanned hand of cards
    for (i, (r, s)) in [(1u8, 0u8), (13, 1), (5, 2)].iter().enumerate() {
        let k = Card::new(*r, *s);
        card(c, cx - 30 + i as i32 * 18, ty - 10 + (i as i32 - 1).abs() * 2, &k, 1);
    }
    // chips
    chip_stack(c, x + w - 50, ty + 14, 4);
    chip_stack(c, x + w - 34, ty + 15, 2);
    // smoke
    for i in 0..14 {
        let f = (t * 0.25 + i as f32 * 0.071) % 1.0;
        let sx = cx + ((f * 6.28 + i as f32).sin() * (4.0 + f * 24.0)) as i32;
        let sy = y + h - 30 - (f * (h as f32 - 34.0)) as i32;
        let col = if f < 0.7 { hexc(0x4a4f3c) } else { hexc(0x2a2d22) };
        c.fill_rect(sx, sy, 2, 1, col);
    }
}

/// A cross-section of the building: Vasko's below, the Tally Room above, with the lit rooms.
pub fn building(c: &mut PixelCanvas, x: i32, y: i32, w: i32, h: i32, t: f32, lit: usize) {
    c.fill_rect(x, y, w, h, hexc(0x0b150f));
    c.rect(x, y, w, h, DIM);
    let mid = y + h / 2 + 8;
    // roof
    c.polygon(&[(x + 4, y + 14), (x + w - 5, y + 14), (x + w / 2, y + 3)], DIM);
    // the Tally Room windows
    let n = 11;
    let ww = (w - 14) / 6;
    for i in 0..n {
        let (col, row) = (i % 6, i / 6);
        let wx = x + 7 + col as i32 * ww;
        let wy = y + 18 + row as i32 * 14;
        if wy + 10 > mid {
            continue;
        }
        let on = i < lit;
        c.rect(wx, wy, ww - 3, 10, if on { GOLD } else { DIM });
        if on {
            c.fill_rect(wx + 1, wy + 1, ww - 5, 8, hexc(0x3a3118));
        }
    }
    // the laundromat
    c.fill_rect(x + 2, mid, w - 4, h - (mid - y) - 2, hexc(0x112018));
    c.hline(x + 2, x + w - 3, mid, MID);
    for i in 0..5 {
        let mx = x + 9 + i * ((w - 20) / 5);
        c.rect(mx, mid + 4, 14, 12, MID);
        let a = (t * 2.0 + i as f32).sin();
        let r = 3;
        c.circle(mx + 7, mid + 10, r, DIM);
        c.set(mx + 7 + (a * 3.0) as i32, mid + 10 + ((t * 2.0 + i as f32).cos() * 3.0) as i32, BRIGHT);
    }
    c.text(x + 6, y + h - 9, "VASKO'S WASH AND FOLD", hexc(0x3c6a4c));
}


/// The baize: a felt oval-ish table top with a brass rail and an inner line.
pub fn baize(c: &mut PixelCanvas, x: i32, y: i32, w: i32, h: i32) {
    c.fill_rect(x, y, w, h, hexc(0x3a2616));
    c.rect(x, y, w, h, hexc(0x6a4a2a));
    c.fill_rect(x + 3, y + 3, w - 6, h - 6, FELT);
    c.rect(x + 3, y + 3, w - 6, h - 6, hexc(0x0b2517));
    c.rect(x + 8, y + 8, w - 16, h - 16, DIM);
    for (cx, cy) in [(x + 8, y + 8), (x + w - 9, y + 8), (x + 8, y + h - 9), (x + w - 9, y + h - 9)] {
        c.fill_rect(cx - 1, cy - 1, 3, 3, DIM);
    }
}

/// Fourteen dryers turning, under a pink sign.
pub fn laundromat(c: &mut PixelCanvas, t: f32) {
    c.fill_rect(0, 0, 320, 104, hexc(0x0c1a1a));
    c.fill_rect(0, 86, 320, 18, hexc(0x0a1210));
    c.hline(0, 319, 86, hexc(0x2c4a44));
    let flick = if (t * 2.0) as i32 % 9 == 0 { hexc(0x7a3a44) } else { hexc(0xff7a8a) };
    let w = PixelCanvas::text_width_scaled("WASH + FOLD", 2);
    c.text_scaled(160 - w / 2, 10, "WASH + FOLD", flick, 2);
    for i in 0..7 {
        let x = 10 + i * 43;
        c.fill_rect(x, 36, 38, 50, hexc(0x15302b));
        c.rect(x, 36, 38, 50, hexc(0x3c6a60));
        c.fill_rect(x + 3, 39, 32, 6, hexc(0x0c1a1a));
        c.set(x + 6, 42, GOLD);
        c.set(x + 10, 42, RED);
        c.circle(x + 19, 64, 14, hexc(0x6a9a90));
        c.circle(x + 19, 64, 11, hexc(0x2c4a44));
        c.fill_circle(x + 19, 64, 9, hexc(0x0b1412));
        let a = t * (1.5 + i as f32 * 0.3) + i as f32;
        for k in 0..3 {
            let aa = a + k as f32 * 2.09;
            c.fill_rect(x + 19 + (aa.cos() * 6.0) as i32, 64 + (aa.sin() * 6.0) as i32, 2, 2, [BRIGHT, RED, GOLD][k]);
        }
    }
}

/// A window onto a car park, a chair beside it.
pub fn window_scene(c: &mut PixelCanvas, t: f32) {
    c.fill_rect(0, 0, 320, 104, hexc(0x14100c));
    c.fill_rect(96, 10, 140, 82, hexc(0x0a1018));
    c.rect(96, 10, 140, 82, hexc(0x6a4a2a));
    c.vline(166, 10, 92, hexc(0x6a4a2a));
    c.hline(96, 235, 51, hexc(0x6a4a2a));
    for i in 0..6 {
        c.vline(110 + i * 22, 70, 90, hexc(0x2a3a4a));
    }
    c.fill_rect(120, 62, 30, 8, hexc(0x24303c));
    c.fill_rect(190, 58, 36, 12, hexc(0x2a2a34));
    c.set(122, 66, GOLD);
    // a lamp post
    c.vline(104, 24, 90, hexc(0x2a3a4a));
    let glow = if (t * 2.0) as i32 % 13 == 0 { hexc(0x806a2a) } else { GOLD };
    c.fill_rect(101, 22, 7, 3, glow);
    // the chair and the green cardigan
    c.fill_rect(30, 56, 36, 36, hexc(0x4a2a20));
    c.fill_rect(36, 40, 24, 22, hexc(0x4a8a5a));
    c.fill_rect(42, 28, 12, 13, hexc(0xd8d8d0));
    c.fill_rect(44, 32, 8, 8, hexc(0xd9a87c));
    c.fill_rect(250, 40, 40, 50, hexc(0x1c1612));
    c.rect(250, 40, 40, 50, hexc(0x3a2a20));
    c.text(256, 46, "VISITING", hexc(0x6a5a4a));
    c.text(256, 56, "HOURS", hexc(0x6a5a4a));
}

/// Night on the roof, a skyline and a moon.
pub fn rooftop(c: &mut PixelCanvas, t: f32) {
    for y in 0..104 {
        let k = y as f32 / 104.0;
        let col = [(8.0 + 16.0 * k) as u8, (14.0 + 18.0 * k) as u8, (28.0 + 24.0 * k) as u8, 255];
        c.hline(0, 319, y, col);
    }
    c.fill_circle(250, 26, 12, hexc(0xe8e0c0));
    c.fill_circle(255, 23, 11, hexc(0x1c2a42));
    let mut x = 0;
    let mut s = 7u32;
    while x < 320 {
        s = s.wrapping_mul(1664525).wrapping_add(1013904223);
        let w = 14 + (s >> 24) as i32 % 18;
        let h = 18 + (s >> 16) as i32 % 36;
        c.fill_rect(x, 86 - h, w, h + 20, hexc(0x0a1018));
        for wy in 0..(h / 8) {
            for wx in 0..(w / 6) {
                if (s >> (wx + wy)) & 1 == 1 && ((t * 0.3) as i32 + wx + wy) % 5 != 0 {
                    c.set(x + 2 + wx * 6, 86 - h + 3 + wy * 8, hexc(0xf0bf4e));
                }
            }
        }
        x += w + 1;
    }
    c.fill_rect(0, 92, 320, 12, hexc(0x181c20));
    c.fill_rect(150, 84, 8, 8, hexc(0x4a4a4a));
}

/// The Heron's sign: a neon bird in a frame of chasing bulbs.
pub fn heron_sign(c: &mut PixelCanvas, t: f32) {
    c.fill_rect(0, 0, 320, 104, hexc(0x0a1018));
    c.rect(70, 6, 180, 92, NEON);
    c.rect(73, 9, 174, 86, hexc(0x2a5a70));
    for i in 0..45 {
        let on = ((t * 6.0) as i32 + i) % 3 == 0;
        let col = if on { GOLD } else { hexc(0x4a3a18) };
        c.fill_rect(70 + i * 4, 3, 2, 2, col);
        c.fill_rect(70 + i * 4, 99, 2, 2, col);
    }
    heron(c, 134, 14, t, 3);
    let w = PixelCanvas::text_width_scaled("GILDED HERON", 2);
    c.text_scaled(160 - w / 2, 70, "GILDED HERON", NEON, 2);
}

/// A face for each of the cast, 28x28 inside a frame.
pub fn portrait(c: &mut PixelCanvas, x: i32, y: i32, who: &str) {
    c.fill_rect(x, y, 28, 28, hexc(0x0b150f));
    c.rect(x, y, 28, 28, MID);
    let who = who.to_lowercase();
    let skin = hexc(0xd9a87c);
    let dark = hexc(0x3a2a20);
    let (hair, cloth): (Color, Color) = match who.as_str() {
        "hux" => (hexc(0xb8b8b0), hexc(0x6a4a30)),
        "wren" => (hexc(0x1b1411), hexc(0xc9962f)),
        "odile" => (hexc(0xd8d8d0), hexc(0x4a8a5a)),
        "verrick" => (hexc(0x14161a), hexc(0x2a3a5a)),
        "nina" => (hexc(0x5a2a1a), hexc(0xa83a3a)),
        "vasko" => (hexc(0x6a5a4a), hexc(0x6a8aa8)),
        _ => (hexc(0x2a2a2a), hexc(0x5a5a5a)),
    };
    // shoulders
    c.fill_rect(x + 4, y + 21, 20, 6, cloth);
    // neck + head
    c.fill_rect(x + 12, y + 17, 4, 5, skin);
    c.fill_rect(x + 8, y + 6, 12, 12, skin);
    // hair
    match who.as_str() {
        "wren" => {
            c.fill_rect(x + 7, y + 4, 14, 5, hair);
            c.fill_rect(x + 7, y + 4, 2, 12, hair);
            c.fill_rect(x + 19, y + 4, 2, 12, hair);
            c.fill_rect(x + 12, y + 1, 5, 4, hair);
        }
        "odile" => {
            c.fill_rect(x + 7, y + 4, 14, 5, hair);
            c.fill_rect(x + 6, y + 6, 3, 9, hair);
            c.fill_rect(x + 19, y + 6, 3, 9, hair);
            c.fill_rect(x + 11, y + 1, 6, 4, hair);
        }
        "hux" => {
            c.fill_rect(x + 7, y + 4, 14, 4, hair);
            c.fill_rect(x + 7, y + 4, 2, 7, hair);
            c.fill_rect(x + 19, y + 4, 2, 7, hair);
            c.hline(x + 9, x + 18, y + 11, BRIGHT);
        }
        "verrick" => {
            c.fill_rect(x + 7, y + 4, 14, 4, hair);
            c.fill_rect(x + 7, y + 4, 2, 5, hair);
        }
        "nina" => {
            c.fill_rect(x + 7, y + 4, 14, 4, hair);
            c.fill_rect(x + 6, y + 4, 3, 10, hair);
            c.fill_rect(x + 19, y + 4, 3, 10, hair);
        }
        "vasko" => {
            c.fill_rect(x + 6, y + 4, 16, 4, hexc(0x4a6a8a));
            c.fill_rect(x + 6, y + 7, 18, 2, hexc(0x4a6a8a));
        }
        _ => c.fill_rect(x + 7, y + 4, 14, 4, hair),
    }
    // eyes
    let eye = if who == "verrick" { NEON } else { dark };
    c.set(x + 11, y + 12, eye);
    c.set(x + 16, y + 12, eye);
    // mouth
    c.hline(x + 12, x + 15, y + 15, dark);
    if who == "hux" {
        c.rect(x + 9, y + 10, 4, 3, MID);
        c.rect(x + 14, y + 10, 4, 3, MID);
    }
    if who == "nina" {
        c.set(x + 12, y + 16, RED);
        c.set(x + 15, y + 16, RED);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::deck;

    #[test]
    fn every_card_draws_inside_its_box() {
        for k in deck() {
            let mut c = PixelCanvas::new(100, 100);
            let blank = c.get(0, 0).unwrap();
            card(&mut c, 10, 10, &k, 1);
            let mut c2 = PixelCanvas::new(100, 100);
            card(&mut c2, 10, 10, &k, 2);
            for (cv, w, h) in [(&c, CARD_W, CARD_H), (&c2, CARD_W * 2, CARD_H * 2)] {
                for y in 0..100 {
                    for x in 0..100 {
                        let inside = x >= 10 && x < 10 + w && y >= 10 && y < 10 + h;
                        let px = cv.get(x, y).unwrap();
                        if !inside {
                            assert_eq!(px, blank, "{} leaked at {x},{y}", k.code());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn scenes_draw_without_panicking() {
        let mut c = PixelCanvas::new(320, 200);
        lamp_scene(&mut c, 0, 0, 320, 120, 1.0);
        building(&mut c, 160, 18, 150, 70, 1.0, 5);
        heron(&mut c, 10, 10, 1.0, 2);
        card_back(&mut c, 5, 5, 1);
        card_back(&mut c, 40, 5, 2);
        tray(&mut c, 10, 150, 100, 5, 12);
        for who in ["hux", "wren", "odile", "verrick", "nina", "vasko", "you"] {
            portrait(&mut c, 4, 4, who);
        }
    }
}
