//! A small CPU-side RGBA canvas for low-resolution 2D: pixels, lines, rects,
//! circles, bitmap text and sprites. Pair it with [`super::CrtPass`] to put it
//! on screen, or read [`PixelCanvas::pixels`] and upload it yourself.

use super::font::{glyph, CELL_H, CELL_W};

/// RGBA, 8 bits per channel.
pub type Color = [u8; 4];

/// How a drawn pixel combines with what is already on the canvas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BlendMode {
    /// Overwrite (alpha is ignored; the pixel becomes opaque).
    #[default]
    Replace,
    /// Normal alpha-over using the colour's alpha.
    Alpha,
    /// Add the colour (scaled by its alpha) and clamp: glows, beams, blips.
    Additive,
}

/// Opaque colour from RGB.
pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    [r, g, b, 255]
}

/// Colour from `0xRRGGBB`.
pub const fn hex(c: u32) -> Color {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]
}

/// A small image with a transparent key, for drawing with [`PixelCanvas::sprite`].
#[derive(Clone, Debug)]
pub struct Sprite {
    pub w: i32,
    pub h: i32,
    /// RGBA, row-major. Alpha 0 is skipped when drawing.
    pub data: Vec<u8>,
}

impl Sprite {
    /// Builds a sprite from ASCII art. Each character is looked up in
    /// `palette`; anything not listed (usually `' '` or `'.'`) is transparent.
    pub fn from_art(rows: &[&str], palette: &[(char, Color)]) -> Self {
        let h = rows.len() as i32;
        let w = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0) as i32;
        let mut data = vec![0u8; (w * h * 4) as usize];
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                if let Some((_, c)) = palette.iter().find(|(k, _)| *k == ch) {
                    let i = (y * w as usize + x) * 4;
                    data[i..i + 4].copy_from_slice(c);
                }
            }
        }
        Self { w, h, data }
    }
}

#[derive(Clone)]
pub struct PixelCanvas {
    w: i32,
    h: i32,
    data: Vec<u8>,
    /// Blend mode used by every drawing call.
    pub blend: BlendMode,
    /// When `Some`, every [`text`](Self::text) call records its box here: layout tests
    /// use it to find labels that overlap or run off the canvas.
    pub text_log: Option<Vec<TextBox>>,
}

/// One recorded text draw: top-left, size in pixels, and the string.
#[derive(Clone, Debug, PartialEq)]
pub struct TextBox {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub text: String,
}

impl TextBox {
    /// True if the two boxes share at least one pixel.
    pub fn overlaps(&self, o: &TextBox) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
}

impl PixelCanvas {
    pub fn new(w: u32, h: u32) -> Self {
        let (w, h) = (w.max(1) as i32, h.max(1) as i32);
        let mut c = Self { w, h, data: vec![0; (w * h * 4) as usize], blend: BlendMode::Replace, text_log: None };
        c.clear([0, 0, 0, 255]);
        c
    }

    pub fn width(&self) -> i32 {
        self.w
    }
    pub fn height(&self) -> i32 {
        self.h
    }
    /// RGBA bytes, row-major, top row first.
    pub fn pixels(&self) -> &[u8] {
        &self.data
    }

    pub fn clear(&mut self, c: Color) {
        for px in self.data.chunks_exact_mut(4) {
            px.copy_from_slice(&c);
        }
    }

    pub fn get(&self, x: i32, y: i32) -> Option<Color> {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return None;
        }
        let i = ((y * self.w + x) * 4) as usize;
        Some([self.data[i], self.data[i + 1], self.data[i + 2], self.data[i + 3]])
    }

    /// Plots one pixel with the current blend mode; out-of-bounds is ignored.
    pub fn set(&mut self, x: i32, y: i32, c: Color) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return;
        }
        let i = ((y * self.w + x) * 4) as usize;
        let px = &mut self.data[i..i + 4];
        match self.blend {
            BlendMode::Replace => px.copy_from_slice(&[c[0], c[1], c[2], 255]),
            BlendMode::Alpha => {
                let a = c[3] as u32;
                for k in 0..3 {
                    px[k] = ((c[k] as u32 * a + px[k] as u32 * (255 - a)) / 255) as u8;
                }
                px[3] = 255;
            }
            BlendMode::Additive => {
                let a = c[3] as u32;
                for k in 0..3 {
                    px[k] = (px[k] as u32 + c[k] as u32 * a / 255).min(255) as u8;
                }
                px[3] = 255;
            }
        }
    }

    pub fn hline(&mut self, x0: i32, x1: i32, y: i32, c: Color) {
        for x in x0.min(x1)..=x0.max(x1) {
            self.set(x, y, c);
        }
    }

    pub fn vline(&mut self, x: i32, y0: i32, y1: i32, c: Color) {
        for y in y0.min(y1)..=y0.max(y1) {
            self.set(x, y, c);
        }
    }

    /// Bresenham line, both endpoints included.
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: Color) {
        let (mut x, mut y) = (x0, y0);
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.set(x, y, c);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    /// Dotted line: every `step`-th pixel along the Bresenham path.
    pub fn dotted_line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, step: i32, c: Color) {
        let n = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        let step = step.max(1);
        let mut i = 0;
        while i <= n {
            let x = x0 + (x1 - x0) * i / n;
            let y = y0 + (y1 - y0) * i / n;
            self.set(x, y, c);
            i += step;
        }
    }

    /// Outline rectangle with its top-left at (x, y).
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.hline(x, x + w - 1, y, c);
        self.hline(x, x + w - 1, y + h - 1, c);
        self.vline(x, y, y + h - 1, c);
        self.vline(x + w - 1, y, y + h - 1, c);
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        for yy in y.max(0)..(y + h).min(self.h) {
            for xx in x.max(0)..(x + w).min(self.w) {
                self.set(xx, yy, c);
            }
        }
    }

    /// Midpoint circle outline.
    pub fn circle(&mut self, cx: i32, cy: i32, r: i32, c: Color) {
        if r <= 0 {
            self.set(cx, cy, c);
            return;
        }
        let (mut x, mut y, mut err) = (r, 0, 1 - r);
        while x >= y {
            for (px, py) in [
                (x, y), (y, x), (-y, x), (-x, y), (-x, -y), (-y, -x), (y, -x), (x, -y),
            ] {
                self.set(cx + px, cy + py, c);
            }
            y += 1;
            if err < 0 {
                err += 2 * y + 1;
            } else {
                x -= 1;
                err += 2 * (y - x) + 1;
            }
        }
    }

    pub fn fill_circle(&mut self, cx: i32, cy: i32, r: i32, c: Color) {
        for dy in -r..=r {
            let dx = ((r * r - dy * dy) as f32).sqrt() as i32;
            self.hline(cx - dx, cx + dx, cy + dy, c);
        }
    }

    /// Closed polygon outline.
    pub fn polygon(&mut self, pts: &[(i32, i32)], c: Color) {
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            self.line(a.0, a.1, b.0, b.1, c);
        }
    }

    /// Width in pixels of `text` (no trailing spacing column).
    pub fn text_width(text: &str) -> i32 {
        let n = text.chars().count() as i32;
        if n == 0 { 0 } else { n * CELL_W - 1 }
    }

    /// Draws `text` with its top-left at (x, y); `\n` starts a new line.
    /// Returns the x just past the last glyph's cell.
    pub fn text(&mut self, x: i32, y: i32, text: &str, c: Color) -> i32 {
        if let Some(log) = &mut self.text_log {
            for (i, line) in text.split('\n').enumerate() {
                if !line.trim().is_empty() {
                    log.push(TextBox { x, y: y + i as i32 * CELL_H, w: Self::text_width(line), h: 7, text: line.to_string() });
                }
            }
        }
        let (mut cx, mut cy) = (x, y);
        for ch in text.chars() {
            if ch == '\n' {
                cx = x;
                cy += CELL_H;
                continue;
            }
            for (row, bits) in glyph(ch).iter().enumerate() {
                for col in 0..5 {
                    if bits & (0x10 >> col) != 0 {
                        self.set(cx + col, cy + row as i32, c);
                    }
                }
            }
            cx += CELL_W;
        }
        cx
    }

    /// Like [`text`](Self::text) but every glyph pixel becomes a `scale`x`scale` block.
    /// Returns the x just past the last cell.
    pub fn text_scaled(&mut self, x: i32, y: i32, text: &str, c: Color, scale: i32) -> i32 {
        let scale = scale.max(1);
        let (mut cx, mut cy) = (x, y);
        for ch in text.chars() {
            if ch == '\n' {
                cx = x;
                cy += CELL_H * scale;
                continue;
            }
            for (row, bits) in glyph(ch).iter().enumerate() {
                for col in 0..5 {
                    if bits & (0x10 >> col) != 0 {
                        self.fill_rect(cx + col * scale, cy + row as i32 * scale, scale, scale, c);
                    }
                }
            }
            cx += CELL_W * scale;
        }
        cx
    }

    /// Width of `text` drawn with [`text_scaled`](Self::text_scaled).
    pub fn text_width_scaled(text: &str, scale: i32) -> i32 {
        let n = text.chars().count() as i32;
        if n == 0 { 0 } else { (n * CELL_W - 1) * scale.max(1) }
    }

    /// Copies a rectangle of `src` into a rectangle of `self`, nearest-neighbour
    /// scaled up. When shrinking, each destination pixel takes the brightest
    /// source pixel under it (per channel), so thin lines and text survive a
    /// big reduction instead of aliasing away. Rectangles are clipped to their canvases.
    #[allow(clippy::too_many_arguments)]
    pub fn blit_scaled(&mut self, src: &PixelCanvas, sx: i32, sy: i32, sw: i32, sh: i32, dx: i32, dy: i32, dw: i32, dh: i32) {
        if sw <= 0 || sh <= 0 || dw <= 0 || dh <= 0 {
            return;
        }
        for y in 0..dh {
            let ty = dy + y;
            if ty < 0 || ty >= self.h {
                continue;
            }
            let (y0, y1) = (sy + y * sh / dh, (sy + (y + 1) * sh / dh).max(sy + y * sh / dh + 1));
            for x in 0..dw {
                let tx = dx + x;
                if tx < 0 || tx >= self.w {
                    continue;
                }
                let (x0, x1) = (sx + x * sw / dw, (sx + (x + 1) * sw / dw).max(sx + x * sw / dw + 1));
                let mut px = [0u8; 4];
                let mut any = false;
                for yy in y0.max(0)..y1.min(src.h) {
                    for xx in x0.max(0)..x1.min(src.w) {
                        let si = ((yy * src.w + xx) * 4) as usize;
                        for k in 0..3 {
                            px[k] = px[k].max(src.data[si + k]);
                        }
                        any = true;
                    }
                }
                if any {
                    let di = ((ty * self.w + tx) * 4) as usize;
                    self.data[di..di + 3].copy_from_slice(&px[..3]);
                    self.data[di + 3] = 255;
                }
            }
        }
    }

    pub fn text_centered(&mut self, cx: i32, y: i32, text: &str, c: Color) {
        self.text(cx - Self::text_width(text) / 2, y, text, c);
    }

    pub fn text_right(&mut self, right: i32, y: i32, text: &str, c: Color) {
        self.text(right - Self::text_width(text), y, text, c);
    }

    /// Blits a sprite with its top-left at (x, y), skipping transparent pixels.
    pub fn sprite(&mut self, x: i32, y: i32, s: &Sprite) {
        for sy in 0..s.h {
            for sx in 0..s.w {
                let i = ((sy * s.w + sx) * 4) as usize;
                if s.data[i + 3] != 0 {
                    self.set(x + sx, y + sy, [s.data[i], s.data[i + 1], s.data[i + 2], s.data[i + 3]]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: Color = [255, 255, 255, 255];

    #[test]
    fn set_ignores_out_of_bounds() {
        let mut c = PixelCanvas::new(4, 4);
        c.set(-1, 0, W);
        c.set(4, 0, W);
        c.set(0, 4, W);
        assert!(c.pixels().chunks(4).all(|p| p == [0, 0, 0, 255]));
    }

    #[test]
    fn line_includes_both_endpoints_and_is_connected() {
        let mut c = PixelCanvas::new(16, 16);
        c.line(1, 2, 12, 9, W);
        assert_eq!(c.get(1, 2), Some(W));
        assert_eq!(c.get(12, 9), Some(W));
        let lit = c.pixels().chunks(4).filter(|p| p[0] == 255).count();
        assert_eq!(lit, 12); // major axis length + 1
    }

    #[test]
    fn rect_and_fill_rect_cover_expected_pixels() {
        let mut c = PixelCanvas::new(8, 8);
        c.rect(1, 1, 4, 3, W);
        assert_eq!(c.pixels().chunks(4).filter(|p| p[0] == 255).count(), 4 + 4 + 1 + 1);
        c.clear([0, 0, 0, 255]);
        c.fill_rect(-2, -2, 4, 4, W);
        assert_eq!(c.pixels().chunks(4).filter(|p| p[0] == 255).count(), 4);
    }

    #[test]
    fn circle_is_symmetric() {
        let mut c = PixelCanvas::new(21, 21);
        c.circle(10, 10, 6, W);
        for y in 0..21 {
            for x in 0..21 {
                assert_eq!(c.get(x, y), c.get(20 - x, y));
                assert_eq!(c.get(x, y), c.get(x, 20 - y));
            }
        }
        assert_eq!(c.get(16, 10), Some(W));
    }

    #[test]
    fn text_draws_glyph_pixels_and_advances() {
        let mut c = PixelCanvas::new(32, 16);
        let end = c.text(0, 0, "I", W);
        assert_eq!(end, CELL_W);
        // 'I' is 0x0E,0x04 x5,0x0E: top row has 3 lit pixels at x=1..=3.
        assert_eq!(c.get(0, 0), Some([0, 0, 0, 255]));
        assert_eq!(c.get(1, 0), Some(W));
        assert_eq!(c.get(2, 3), Some(W));
        assert_eq!(PixelCanvas::text_width("ABC"), 17);
        assert_eq!(PixelCanvas::text_width(""), 0);
    }

    #[test]
    fn unknown_characters_fall_back_to_question_mark() {
        assert_eq!(glyph('é'), glyph('?'));
        assert_eq!(glyph('\u{1F600}'), glyph('?'));
    }

    #[test]
    fn additive_blend_clamps() {
        let mut c = PixelCanvas::new(2, 1);
        c.set(0, 0, [200, 10, 0, 255]);
        c.blend = BlendMode::Additive;
        c.set(0, 0, [100, 10, 0, 255]);
        assert_eq!(c.get(0, 0), Some([255, 20, 0, 255]));
    }

    #[test]
    fn alpha_blend_mixes() {
        let mut c = PixelCanvas::new(1, 1);
        c.blend = BlendMode::Alpha;
        c.set(0, 0, [255, 255, 255, 128]);
        let p = c.get(0, 0).unwrap();
        assert!((126..=129).contains(&p[0]));
    }

    #[test]
    fn scaled_text_is_wider_and_blockier() {
        let mut c = PixelCanvas::new(40, 24);
        let end = c.text_scaled(0, 0, "I", W, 2);
        assert_eq!(end, CELL_W * 2);
        assert_eq!(c.get(2, 0), Some(W)); // glyph column 1 -> pixels 2..4
        assert_eq!(c.get(3, 1), Some(W));
        assert_eq!(PixelCanvas::text_width_scaled("AB", 3), (2 * CELL_W - 1) * 3);
    }

    #[test]
    fn blit_scaled_zooms_nearest() {
        let mut src = PixelCanvas::new(2, 2);
        src.set(1, 1, W);
        let mut dst = PixelCanvas::new(8, 8);
        dst.blit_scaled(&src, 0, 0, 2, 2, 0, 0, 8, 8);
        assert_eq!(dst.get(7, 7), Some(W));
        assert_eq!(dst.get(4, 4), Some(W));
        assert_eq!(dst.get(3, 3), Some([0, 0, 0, 255]));
        // Shrinking keeps a lone bright pixel instead of dropping it.
        let mut big = PixelCanvas::new(16, 16);
        big.set(5, 9, W);
        let mut small = PixelCanvas::new(4, 4);
        small.blit_scaled(&big, 0, 0, 16, 16, 0, 0, 4, 4);
        assert_eq!(small.get(1, 2), Some(W));
        // Out-of-range destinations are clipped, not a panic.
        dst.blit_scaled(&src, 0, 0, 2, 2, -4, -4, 8, 8);
    }

    #[test]
    fn sprite_skips_transparent() {
        let s = Sprite::from_art(&["#.", ".#"], &[('#', W)]);
        let mut c = PixelCanvas::new(4, 4);
        c.sprite(1, 1, &s);
        assert_eq!(c.get(1, 1), Some(W));
        assert_eq!(c.get(2, 1), Some([0, 0, 0, 255]));
        assert_eq!(c.get(2, 2), Some(W));
    }
}
