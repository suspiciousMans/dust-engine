//! GRAFT: pear-leaf yellow-green on black, with blossom pink kept for one thing, the Heart.
//! The four-step ladder of the PHOSPHOR look, in this game's own hue. No other colours.

use dust_engine::pixel::{hex, Color, CrtParams};

pub const W: i32 = 320;
pub const H: i32 = 200;

pub const BLACK: Color = hex(0x000000);
/// Structure only: borders, dividers, unlit ground. Never text.
pub const DIM: Color = hex(0x2c4214);
/// Body text, inactive outlines.
pub const MID: Color = hex(0x8dbd47);
/// Active text, selection fill, what the player is touching.
pub const BRIGHT: Color = hex(0xdcff82);
/// The Heart, and nothing else.
pub const ACCENT: Color = hex(0xff6fa6);

pub fn crt() -> CrtParams {
    CrtParams {
        curvature: 0.06,
        scanline: 0.26,
        persistence: 0.5,
        bloom: 0.8,
        vignette: 0.55,
        tint: [0.98, 1.02, 0.92],
        ..CrtParams::default()
    }
}
