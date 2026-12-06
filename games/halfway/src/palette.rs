//! The look: a fixed palette of lamplight amber, storm blue and a handful of
//! decade colours on true black, in the spirit of PHOSPHOR. The 3D scene is
//! rendered tiny, snapped onto this palette with an ordered dither, then shown
//! through the CRT pass.

use dust_engine::pixel::{hex, Color, PixelCanvas};

pub const W: i32 = 320;
pub const H: i32 = 180;

// Warm ramp: the inn by lamplight.
pub const BLACK: Color = hex(0x000000);
pub const EMBER0: Color = hex(0x120808);
pub const EMBER1: Color = hex(0x2a120e);
pub const EMBER2: Color = hex(0x4d2412);
pub const EMBER3: Color = hex(0x7a3a18);
pub const EMBER4: Color = hex(0xb05a20);
pub const GLOW: Color = hex(0xe08a2c);
pub const AMBER: Color = hex(0xffb347);
pub const CREAM: Color = hex(0xffd98a);
pub const PAPER: Color = hex(0xfff1cc);
// Cool ramp: the storm outside.
pub const NIGHT0: Color = hex(0x030a14);
pub const NIGHT1: Color = hex(0x071a2e);
pub const NIGHT2: Color = hex(0x0e3354);
pub const NIGHT3: Color = hex(0x18567e);
pub const ICE0: Color = hex(0x3a88ae);
pub const ICE1: Color = hex(0x7cc0d8);
pub const ICE2: Color = hex(0xc4ecf4);
pub const SNOW: Color = hex(0xf4ffff);

pub const PALETTE: &[Color] = &[
    BLACK, EMBER0, EMBER1, EMBER2, EMBER3, EMBER4, GLOW, AMBER, CREAM, PAPER,
    NIGHT0, NIGHT1, NIGHT2, NIGHT3, ICE0, ICE1, ICE2, SNOW,
    // 1983 fluorescent greens
    hex(0x0b2a18), hex(0x1b6a3a), hex(0x39c06a), hex(0x8dffb0),
    // 1968 pinks
    hex(0x3a0e2a), hex(0x8a1f5c), hex(0xd03e8a), hex(0xff8ac0),
    // 1999 screen blues
    hex(0x0a1a5a), hex(0x2a4ad8), hex(0x7a9aff),
    // 2031 teal
    hex(0x0a4a4a), hex(0x22c8c0),
    // 2064 violet
    hex(0x2a1a4a), hex(0x7a52c8), hex(0xc8a0f0),
    // red for danger and fire
    hex(0x5a0a0a), hex(0xc42020), hex(0xff6050),
    // skin and stone greys
    hex(0xd49a78), hex(0x3a3a42), hex(0x7a7a86), hex(0xb8b8c4),
    // wood and moss
    hex(0x6a4a2a), hex(0x2a4a2a),
];

pub struct Quantizer {
    lut: Vec<u8>,
}

const BAYER: [i32; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

impl Quantizer {
    pub fn new() -> Self {
        let mut lut = vec![0u8; 32 * 32 * 32];
        for r in 0..32 {
            for g in 0..32 {
                for b in 0..32 {
                    let (cr, cg, cb) = (r as i32 * 8 + 4, g as i32 * 8 + 4, b as i32 * 8 + 4);
                    let mut best = 0usize;
                    let mut bd = i32::MAX;
                    for (i, p) in PALETTE.iter().enumerate() {
                        let (dr, dg, db) = (cr - p[0] as i32, cg - p[1] as i32, cb - p[2] as i32);
                        // Weighted: green matters most to the eye, blue least.
                        let d = dr * dr * 3 + dg * dg * 4 + db * db * 2;
                        if d < bd {
                            bd = d;
                            best = i;
                        }
                    }
                    lut[(r * 32 + g) * 32 + b] = best as u8;
                }
            }
        }
        Self { lut }
    }

    /// Writes `rgba` (bottom-up GL rows, size w*h) into `canvas`, snapped to the palette.
    pub fn blit(&self, canvas: &mut PixelCanvas, rgba: &[u8], w: i32, h: i32, dither: f32) {
        let amp = 15.0 * dither;
        for y in 0..h {
            let src_row = (h - 1 - y) as usize * w as usize * 4;
            for x in 0..w {
                let i = src_row + x as usize * 4;
                let t = (BAYER[((y & 3) * 4 + (x & 3)) as usize] as f32 - 7.5) / 16.0 * amp;
                let q = |v: u8| (((v as f32 + t).clamp(0.0, 255.0)) as usize) >> 3;
                let idx = self.lut[(q(rgba[i]) * 32 + q(rgba[i + 1])) * 32 + q(rgba[i + 2])];
                canvas.set(x, y, PALETTE[idx as usize]);
            }
        }
    }
}

impl Default for Quantizer {
    fn default() -> Self {
        Self::new()
    }
}
