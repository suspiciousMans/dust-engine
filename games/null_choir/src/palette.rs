//! NULL CHOIR's look: black, a four-step violet ladder, and one warm gold that
//! only ever means "a pipe is speaking" (output ranks and the live waveform).

use dust_engine::pixel::{hex, Color, CrtParams};

pub const W: i32 = 400;
pub const H: i32 = 225;

pub const BLACK: Color = hex(0x07040C);
pub const DIM: Color = hex(0x2B1746);
pub const MID: Color = hex(0x8A56C6);
pub const BRIGHT: Color = hex(0xD9AAFF);
pub const PALE: Color = hex(0xF7ECFF);
pub const GOLD: Color = hex(0xFFC24D);

pub fn crt() -> CrtParams {
    CrtParams {
        curvature: 0.02,
        scanline: 0.30,
        noise: 0.05,
        mask: 0.10,
        persistence: 0.35,
        vignette: 0.55,
        bloom: 0.6,
        tint: [1.02, 0.98, 1.04],
        ..CrtParams::default()
    }
}
