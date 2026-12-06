//! A tiny clipped pen so a sprite can be drawn "partly built" and shifted
//! about without every call doing its own arithmetic.

use dust_engine::pixel::{Color, PixelCanvas};

pub struct Pen<'a> {
    pub c: &'a mut PixelCanvas,
    pub ox: i32,
    pub oy: i32,
    /// Screen rows above this are not drawn (partly built sprites, viewport edge).
    pub clip_top: i32,
    pub clip_bottom: i32,
}

impl<'a> Pen<'a> {
    pub fn new(c: &'a mut PixelCanvas, ox: i32, oy: i32, clip_top: i32, clip_bottom: i32) -> Self {
        Self { c, ox, oy, clip_top, clip_bottom }
    }

    pub fn px(&mut self, x: i32, y: i32, col: Color) {
        let (sx, sy) = (self.ox + x, self.oy + y);
        if sy >= self.clip_top && sy < self.clip_bottom {
            self.c.set(sx, sy, col);
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, col: Color) {
        for j in 0..h {
            for i in 0..w {
                self.px(x + i, y + j, col);
            }
        }
    }

    pub fn hl(&mut self, x: i32, y: i32, w: i32, col: Color) {
        self.rect(x, y, w, 1, col);
    }

    pub fn vl(&mut self, x: i32, y: i32, h: i32, col: Color) {
        self.rect(x, y, 1, h, col);
    }

    /// A gabled roof: `x..x+w` at `ybase`, rising `rise` rows to a ridge, with a darker right half.
    pub fn gable(&mut self, x: i32, w: i32, ybase: i32, rise: i32, col: Color, shade: Color) {
        for r in 0..rise {
            let inset = (r * (w / 2)) / rise.max(1);
            let y = ybase - r;
            self.hl(x + inset, y, w - 2 * inset, if r % 2 == 1 { shade } else { col });
        }
    }

    /// A flat-topped slab with a lit top edge and a shaded base.
    pub fn block(&mut self, x: i32, y: i32, w: i32, h: i32, col: Color, top: Color, base: Color) {
        self.rect(x, y, w, h, col);
        self.hl(x, y, w, top);
        self.hl(x, y + h - 1, w, base);
    }

    pub fn disc(&mut self, cx: i32, cy: i32, r: i32, col: Color) {
        for j in -r..=r {
            for i in -r..=r {
                if i * i + j * j <= r * r + r / 2 {
                    self.px(cx + i, cy + j, col);
                }
            }
        }
    }
}

pub fn shade(c: Color, k: f32) -> Color {
    [(c[0] as f32 * k).min(255.0) as u8, (c[1] as f32 * k).min(255.0) as u8, (c[2] as f32 * k).min(255.0) as u8, 255]
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    [l(a[0], b[0]), l(a[1], b[1]), l(a[2], b[2]), 255]
}
