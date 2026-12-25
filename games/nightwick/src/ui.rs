//! Small drawing helpers shared by the HUD and menus.

use dust_engine::pixel::{BlendMode, Color, PixelCanvas};

use crate::palette::*;

pub fn panel(c: &mut PixelCanvas, x: i32, y: i32, w: i32, h: i32) {
    c.blend = BlendMode::Alpha;
    c.fill_rect(x, y, w, h, [6, 8, 24, 224]);
    c.blend = BlendMode::Replace;
    c.rect(x, y, w, h, DIM);
    c.hline(x + 1, x + w - 2, y + 1, [30, 36, 78, 255]);
    c.set(x, y, INK);
    c.set(x + w - 1, y, INK);
    c.set(x, y + h - 1, INK);
    c.set(x + w - 1, y + h - 1, INK);
}

pub fn shadow_text(c: &mut PixelCanvas, x: i32, y: i32, text: &str, col: Color) {
    c.text(x + 1, y + 1, text, INK);
    c.text(x, y, text, col);
}

pub fn centered(c: &mut PixelCanvas, y: i32, text: &str, col: Color) {
    let w = PixelCanvas::text_width(text);
    shadow_text(c, (W - w) / 2, y, text, col);
}

pub fn big_centered(c: &mut PixelCanvas, y: i32, text: &str, col: Color, scale: i32) {
    let w = PixelCanvas::text_width_scaled(text, scale);
    let x = (W - w) / 2;
    c.text_scaled(x + scale, y + scale, text, INK, scale);
    c.text_scaled(x, y, text, col, scale);
}

/// A vertical menu; the selected row is bracketed in amber.
pub fn menu(c: &mut PixelCanvas, y0: i32, items: &[String], sel: usize, t: f32) {
    for (i, it) in items.iter().enumerate() {
        let y = y0 + i as i32 * 13;
        let w = PixelCanvas::text_width(it);
        let x = (W - w) / 2;
        if i == sel {
            let pulse = 0.75 + 0.25 * (t * 6.0).sin();
            let col = scale_c(AMBER_HI, pulse);
            c.text(x - 12, y, ">", AMBER);
            c.text(x + w + 8, y, "<", AMBER);
            shadow_text(c, x, y, it, col);
        } else {
            shadow_text(c, x, y, it, MID);
        }
    }
}

pub fn bar(c: &mut PixelCanvas, x: i32, y: i32, w: i32, h: i32, f: f32, col: Color, back: Color) {
    c.fill_rect(x, y, w, h, back);
    let n = ((w - 2) as f32 * f.clamp(0.0, 1.0)) as i32;
    if n > 0 {
        c.fill_rect(x + 1, y + 1, n, h - 2, col);
        c.hline(x + 1, x + n, y + 1, scale_c(col, 1.3));
    }
    c.rect(x, y, w, h, INK);
}

/// A small lantern icon: the flame meter's badge.
pub fn lantern_icon(c: &mut PixelCanvas, x: i32, y: i32, lit: f32, t: f32) {
    c.fill_rect(x + 1, y, 5, 1, hex_i(0x30344A));
    c.fill_rect(x, y + 1, 7, 8, hex_i(0x161A30));
    c.fill_rect(x + 1, y + 2, 5, 6, lerp_c(hex_i(0x1C2448), AMBER, lit));
    if lit > 0.1 {
        let f = ((t * 9.0).sin() * 0.5 + 0.5) as i32;
        c.fill_rect(x + 3, y + 3 + f, 1, 3 - f, AMBER_HI);
    }
    c.fill_rect(x + 1, y + 9, 5, 1, hex_i(0x30344A));
}

fn hex_i(v: u32) -> Color {
    dust_engine::pixel::hex(v)
}

/// Key cap: `[E]`.
pub fn keycap(c: &mut PixelCanvas, x: i32, y: i32, label: &str, col: Color) -> i32 {
    let w = PixelCanvas::text_width(label) + 6;
    c.fill_rect(x, y, w, 10, [20, 24, 52, 255]);
    c.rect(x, y, w, 10, col);
    c.text(x + 3, y + 1, label, col);
    w
}

pub fn dots_wave(c: &mut PixelCanvas, y: i32, t: f32) {
    // Three small lamps blinking in sequence: the "go on" cue.
    for k in 0..3 {
        let on = ((t * 3.0) as i32 % 3) == k;
        c.fill_rect(W - 40 + k * 6, y, 3, 3, if on { AMBER } else { DIM });
    }
}
