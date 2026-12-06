//! BLACKSEAM: coal black and tallow amber, the way PHOSPHOR is green on black.
//! Light is the only colour: amber for flame, cyan for lumen, violet for the Hush.

use dust_engine::pixel::{hex, Color, CrtParams};

pub const W: i32 = 400;
pub const H: i32 = 240;

pub const BG: Color = hex(0x060403);
pub const BLACK: Color = BG;
/// Structure, unlit panels.
pub const DIM: Color = hex(0x4a3320);
/// Body text.
pub const MID: Color = hex(0xd0963f);
/// What the player can act on; selection fill.
pub const BRIGHT: Color = hex(0xffd27a);
pub const WHITE: Color = hex(0xfff2d0);
/// Lumen, bottled daylight.
pub const CYAN: Color = hex(0x7ce8ff);
pub const CYAN_DIM: Color = hex(0x1d5566);
/// The Hush, the Dim, dread.
pub const VIOLET: Color = hex(0xa874ff);
pub const VIOLET_DIM: Color = hex(0x3a2466);
/// Alarms only.
pub const RED: Color = hex(0xff5a3c);
pub const GREEN: Color = hex(0x9bd25a);

pub fn crt() -> CrtParams {
    CrtParams {
        curvature: 0.07,
        scanline: 0.28,
        persistence: 0.55,
        bloom: 0.9,
        vignette: 0.6,
        tint: [1.02, 0.97, 0.9],
        ..CrtParams::default()
    }
}
