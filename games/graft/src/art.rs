//! Pixel drawing for the bench: hexes, the five kinds of cell and the Heart, arms, and the
//! orchard seen through the greenhouse glass. Four greys of one hue and one pink, nothing else.

use dust_engine::pixel::{Color, PixelCanvas};

use crate::hex::{Hex, DIRS};
use crate::palette::*;
use crate::sim::Kind;

pub const SQRT3: f32 = 1.732_050_8;

pub fn fill_hex(c: &mut PixelCanvas, cx: f32, cy: f32, s: f32, col: Color) {
    let h = s * SQRT3 / 2.0;
    let y0 = (cy - h).ceil() as i32;
    let y1 = (cy + h).floor() as i32;
    for y in y0..=y1 {
        let dy = (y as f32 - cy).abs();
        // Flat-top hex: full width at the middle, narrowing to half at the edges.
        let half = s - dy / (SQRT3) ;
        let x0 = (cx - half).ceil() as i32;
        let x1 = (cx + half).floor() as i32;
        c.hline(x0, x1, y, col);
    }
}

pub fn hex_corners(cx: f32, cy: f32, s: f32) -> [(i32, i32); 6] {
    let mut v = [(0, 0); 6];
    for (i, p) in v.iter_mut().enumerate() {
        let a = std::f32::consts::FRAC_PI_3 * i as f32;
        *p = ((cx + s * a.cos()).round() as i32, (cy + s * a.sin()).round() as i32);
    }
    v
}

pub fn outline_hex(c: &mut PixelCanvas, cx: f32, cy: f32, s: f32, col: Color) {
    let v = hex_corners(cx, cy, s);
    for i in 0..6 {
        let (a, b) = (v[i], v[(i + 1) % 6]);
        c.line(a.0, a.1, b.0, b.1, col);
    }
}

fn disc(c: &mut PixelCanvas, x: i32, y: i32, r: i32, col: Color) {
    if r <= 0 {
        c.set(x, y, col);
    } else {
        c.fill_circle(x, y, r, col);
    }
}

/// One cell, `rr` pixels from the centre to the edge. `ghost` draws a faint outline instead.
pub fn glyph(c: &mut PixelCanvas, x: i32, y: i32, kind: Kind, rr: i32, ghost: bool) {
    let rr = rr.max(2);
    if ghost {
        match kind {
            Kind::Root => {
                for dy in [-rr, rr] {
                    c.set(x, y + dy, DIM);
                }
                c.hline(x - rr, x + rr, y - rr, DIM);
                c.line(x - rr, y - rr, x, y + rr, DIM);
                c.line(x + rr, y - rr, x, y + rr, DIM);
            }
            Kind::Sap => {
                c.line(x - rr, y, x, y - rr, DIM);
                c.line(x, y - rr, x + rr, y, DIM);
                c.line(x + rr, y, x, y + rr, DIM);
                c.line(x, y + rr, x - rr, y, DIM);
            }
            Kind::Bark => c.rect(x - rr, y - rr, rr * 2 + 1, rr * 2 + 1, DIM),
            _ => c.circle(x, y, rr, DIM),
        }
        return;
    }
    match kind {
        Kind::Root => {
            for dy in -rr..=rr {
                let half = (rr - dy) / 2;
                c.hline(x - half, x + half, y + dy, MID);
            }
            c.set(x, y - rr + 1, BRIGHT);
        }
        Kind::Sap => {
            for dy in -rr..=rr {
                let half = rr - dy.abs();
                c.hline(x - half, x + half, y + dy, MID);
            }
            c.line(x - rr, y, x, y - rr, BRIGHT);
            c.line(x, y - rr, x + rr, y, BRIGHT);
            c.line(x + rr, y, x, y + rr, BRIGHT);
            c.line(x, y + rr, x - rr, y, BRIGHT);
        }
        Kind::Leaf => {
            let ry = (rr * 3 / 5).max(1);
            for dy in -ry..=ry {
                let half = ((rr as f32) * (1.0 - (dy as f32 / (ry as f32 + 0.5)).powi(2)).max(0.0).sqrt()).round() as i32;
                c.hline(x - half, x + half, y + dy, MID);
            }
            c.hline(x - rr + 1, x + rr - 1, y, BLACK);
            c.set(x + rr, y, BRIGHT);
            c.set(x - rr, y, BRIGHT);
        }
        Kind::Fruit => {
            disc(c, x, y + 1.min(rr / 3), rr - 1, BRIGHT);
            c.set(x, y - rr + 1, MID);
            c.set(x + 1, y - rr, MID);
            if rr >= 3 {
                c.set(x - rr / 2, y, BLACK);
            }
        }
        Kind::Bark => {
            c.fill_rect(x - rr + 1, y - rr + 1, rr * 2 - 1, rr * 2 - 1, MID);
            let mut i = -rr + 2;
            while i <= rr - 2 {
                c.vline(x + i, y - rr + 1, y + rr - 1, BLACK);
                i += 2;
            }
            c.rect(x - rr + 1, y - rr + 1, rr * 2 - 1, rr * 2 - 1, BRIGHT);
        }
        Kind::Heart => {
            let r2 = (rr / 2).max(1);
            disc(c, x - r2, y - r2 / 2, r2, ACCENT);
            disc(c, x + r2, y - r2 / 2, r2, ACCENT);
            for dy in 0..=rr {
                let half = (rr - dy).max(0);
                c.hline(x - half, x + half, y + dy - r2 / 2, ACCENT);
            }
        }
    }
}

/// A bond between two cell centres.
pub fn bond(c: &mut PixelCanvas, a: (f32, f32), b: (f32, f32)) {
    c.line(a.0.round() as i32, a.1.round() as i32, b.0.round() as i32, b.1.round() as i32, BRIGHT);
}

pub fn sun_mark(c: &mut PixelCanvas, x: i32, y: i32, r: i32) {
    c.circle(x, y, (r / 3).max(1), MID);
    for d in DIRS {
        let (dx, dy) = d.to_pixel(1.0);
        let (ux, uy) = (dx / 1.5, dy / 1.5);
        let l = (r as f32 * 0.9).max(3.0);
        c.set(x + (ux * l).round() as i32, y + (uy * l).round() as i32, MID);
    }
    c.set(x, y, BRIGHT);
}

pub fn frost_mark(c: &mut PixelCanvas, x: i32, y: i32, r: i32) {
    let r = (r * 2 / 3).max(2);
    for (dx, dy) in [(1, 0), (0, 1)] {
        c.line(x - dx * r, y - dy * r, x + dx * r, y + dy * r, MID);
    }
    c.line(x - r + 1, y - r + 1, x + r - 1, y + r - 1, DIM);
    c.line(x - r + 1, y + r - 1, x + r - 1, y - r + 1, DIM);
}

pub fn wall_mark(c: &mut PixelCanvas, cx: f32, cy: f32, s: f32) {
    fill_hex(c, cx, cy, s - 1.0, DIM);
    let r = (s * 0.5) as i32;
    c.line(cx as i32 - r, cy as i32 - r, cx as i32 + r, cy as i32 + r, MID);
    c.line(cx as i32 - r, cy as i32 + r, cx as i32 + r, cy as i32 - r, MID);
}

/// Pixel offset of a hex from the origin hex, for hex size `s`.
pub fn hex_px(h: Hex, s: f32) -> (f32, f32) {
    h.to_pixel(s)
}

/// Rain and rows of trees seen from the greenhouse. `grey` is how many of the seven trees
/// are going grey (0..=7), `t` seconds for the rain and the Mother Tree's pulse.
pub fn orchard(c: &mut PixelCanvas, x: i32, y: i32, w: i32, h: i32, grey: usize, t: f32, heart: bool) {
    let ground = y + h * 3 / 4;
    c.hline(x, x + w - 1, ground, DIM);
    // far hills
    for i in 0..w {
        let hh = ((i as f32 * 0.05).sin() * 4.0 + (i as f32 * 0.021 + 1.0).sin() * 6.0) as i32;
        c.set(x + i, ground - 8 + hh / 2, DIM);
    }
    let n = 7;
    for k in 0..n {
        let tx = x + 18 + k * (w - 36) / (n - 1);
        let big = k == 3;
        let th = if big { h / 2 + 6 } else { h / 3 };
        let sick = k < grey as i32 || (big && grey > 3);
        let top = ground - th;
        c.vline(tx, top + 4, ground, if sick { DIM } else { MID });
        if big {
            c.vline(tx + 1, top + 4, ground, if sick { DIM } else { MID });
        }
        let r = if big { 12 } else { 7 };
        let col = if sick { DIM } else { MID };
        for (dx, dy) in [(-r / 2, 2), (r / 2, 2), (0, -r / 2)] {
            c.circle(tx + dx, top + dy, r * 2 / 3, col);
        }
        if !sick {
            for (dx, dy) in [(-r / 2, 3), (r / 3, -1), (0, 5)] {
                c.set(tx + dx, top + dy, BRIGHT);
            }
        }
        if big && heart {
            let pulse = (t * 1.6).sin() * 0.5 + 0.5;
            let r2 = 1 + (pulse * 1.5) as i32;
            c.fill_circle(tx, top + 3, r2, ACCENT);
        }
    }
    // rain
    for i in 0..48 {
        let seed = (i * 7919 + 13) as f32;
        let rx = x + ((seed * 0.37 + t * 9.0 * 0.0) as i32).rem_euclid(w);
        let ry = y + (((seed * 1.9) + t * 62.0) as i32).rem_euclid(h);
        c.set(rx, ry, DIM);
        c.set(rx - 1, ry - 2, DIM);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_draws_inside_its_box() {
        for rr in 2..=7 {
            for k in [Kind::Root, Kind::Sap, Kind::Leaf, Kind::Fruit, Kind::Bark, Kind::Heart] {
                for ghost in [false, true] {
                    let mut c = PixelCanvas::new(40, 40);
                    glyph(&mut c, 20, 20, k, rr, ghost);
                    let lit: Vec<(i32, i32)> = (0..40).flat_map(|y| (0..40).map(move |x| (x, y))).filter(|&(x, y)| c.get(x, y).unwrap()[1] > 0).collect();
                    assert!(!lit.is_empty(), "{k:?} {rr} {ghost}");
                    assert!(lit.iter().all(|&(x, y)| (x - 20).abs() <= rr + 1 && (y - 20).abs() <= rr + 2), "{k:?} {rr} {ghost} spills: {lit:?}");
                }
            }
        }
    }

    #[test]
    fn hexes_fill_without_gaps() {
        let mut c = PixelCanvas::new(60, 60);
        fill_hex(&mut c, 30.0, 30.0, 10.0, BRIGHT);
        assert_eq!(c.get(30, 30), Some(BRIGHT));
        assert_eq!(c.get(30, 22), Some(BRIGHT));
        assert_ne!(c.get(41, 30), Some(BRIGHT));
    }
}
