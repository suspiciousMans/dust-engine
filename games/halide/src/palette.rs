//! The look: PHOSPHOR's low-resolution, hard-palette, high-contrast pixels, in the colours
//! of fog. The 3D scene is rendered small, then every pixel is snapped to this palette
//! with an ordered dither, so shading reads as stippled bands rather than gradients.

use dust_engine::pixel::{hex, Color};

pub const INK: Color = hex(0x06080b);
pub const NIGHT: Color = hex(0x0e161b);
pub const DEEP: Color = hex(0x182830);
pub const SLATE: Color = hex(0x26403f);
pub const MOSS: Color = hex(0x3b5d55);
pub const SAGE: Color = hex(0x5c8272);
pub const MIST: Color = hex(0x8ab09a);
pub const PALE: Color = hex(0xb9d3bd);
pub const BONE: Color = hex(0xe6f0dc);
pub const UMBER: Color = hex(0x2b1a16);
pub const BARK: Color = hex(0x5a3624);
pub const RUST: Color = hex(0x9b5f35);
pub const AMBER: Color = hex(0xd69a45);
pub const FLASH: Color = hex(0xffd36e);
pub const CREAM: Color = hex(0xfff3c4);
pub const RED: Color = hex(0xd6452f);
pub const GLOW: Color = hex(0x7ff0e1);
pub const DUSK: Color = hex(0x4b3f78);
pub const LILAC: Color = hex(0xa98bd8);
pub const LEAF: Color = hex(0x2f6b3a);
pub const PAPER: Color = hex(0xc9c2a8);

pub const PAL: [Color; 21] = [
    INK, NIGHT, DEEP, SLATE, MOSS, SAGE, MIST, PALE, BONE, UMBER, BARK, RUST, AMBER, FLASH, CREAM, RED, GLOW, DUSK, LILAC, LEAF, PAPER,
];

pub fn alpha(c: Color, a: f32) -> Color {
    [c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8]
}

/// Lookup from a 5-bit-per-channel colour to the nearest palette entry.
pub struct Quantizer {
    lut: Vec<u8>,
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    // Weighted so greys do not drift green or blue.
    let dr = a[0] - b[0];
    let dg = a[1] - b[1];
    let db = a[2] - b[2];
    0.30 * dr * dr + 0.55 * dg * dg + 0.15 * db * db
}

impl Quantizer {
    pub fn new() -> Self {
        let mut lut = vec![0u8; 32 * 32 * 32];
        for r in 0..32 {
            for g in 0..32 {
                for b in 0..32 {
                    let c = [(r as f32 + 0.5) / 32.0, (g as f32 + 0.5) / 32.0, (b as f32 + 0.5) / 32.0];
                    let mut best = (f32::MAX, 0usize);
                    for (i, p) in PAL.iter().enumerate() {
                        let d = dist(c, [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0]);
                        if d < best.0 {
                            best = (d, i);
                        }
                    }
                    lut[(r * 32 + g) * 32 + b] = best.1 as u8;
                }
            }
        }
        Self { lut }
    }

    /// Snaps one pixel (0..255 per channel) to the palette with a 4x4 ordered dither.
    pub fn snap(&self, x: i32, y: i32, rgb: [u8; 3], strength: f32) -> Color {
        const BAYER: [f32; 16] = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0];
        let t = (BAYER[((y & 3) * 4 + (x & 3)) as usize] / 16.0 - 0.5) * strength * 255.0;
        // A touch of contrast first: the scene is soft, the look is not.
        let f = |v: u8| -> usize {
            let c = ((v as f32 - 128.0) * 1.22 + 128.0 + t).clamp(0.0, 255.0);
            (c as usize) >> 3
        };
        PAL[self.lut[(f(rgb[0]) * 32 + f(rgb[1])) * 32 + f(rgb[2])] as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extremes_land_on_extremes() {
        let q = Quantizer::new();
        assert_eq!(q.snap(0, 0, [0, 0, 0], 0.0), INK);
        let w = q.snap(1, 1, [250, 250, 245], 0.0);
        assert!(w == BONE || w == CREAM);
        assert_eq!(q.snap(0, 0, [214, 69, 47], 0.0), RED);
    }

    #[test]
    fn every_output_is_in_the_palette() {
        let q = Quantizer::new();
        for i in 0..200 {
            let c = q.snap(i, i * 3, [(i * 7 % 256) as u8, (i * 13 % 256) as u8, (i * 29 % 256) as u8], 0.12);
            assert!(PAL.contains(&c));
        }
    }
}
