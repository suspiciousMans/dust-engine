//! LONGWAVE's look: true black, four cold teals, one warm amber (lamps, your
//! headlamp, the voice of the station), aviation red, signal yellow, lightning
//! white, and PHOSPHOR's own green for the radio. Few colours, hard contrast.

use dust_engine::pixel::{hex, Color, CrtParams};

use crate::prims::Hue;

pub const W: i32 = 400;
pub const H: i32 = 225;

pub const BG: Color = hex(0x02050A);
pub const COLD: [Color; 5] = [BG, hex(0x0B2A36), hex(0x1D6073), hex(0x45B0C2), hex(0xB4F4FA)];
pub const WARM: [Color; 5] = [BG, hex(0x3A1D08), hex(0x93501A), hex(0xE98E2E), hex(0xFFD894)];
pub const RED: [Color; 5] = [BG, hex(0x3A0A0A), hex(0x8C1717), hex(0xFF3030), hex(0xFF9C8C)];
pub const YELLOW: [Color; 5] = [BG, hex(0x3A3309), hex(0x8E7C14), hex(0xEAD232), hex(0xFFF59A)];
pub const WHITE: [Color; 5] = [BG, hex(0x303B46), hex(0x8D9BAA), hex(0xDDE9F2), hex(0xFFFFFF)];
pub const GREEN: [Color; 5] = [BG, hex(0x0B3D1A), hex(0x1FA64A), hex(0x39FF6E), hex(0xB6FFCB)];

pub fn ramp(h: Hue) -> &'static [Color; 5] {
    match h {
        Hue::Cold => &COLD,
        Hue::Warm => &WARM,
        Hue::Red => &RED,
        Hue::Yellow => &YELLOW,
        Hue::White => &WHITE,
        Hue::Green => &GREEN,
    }
}

// UI shorthands.
pub const DIM: Color = COLD[1];
pub const MID: Color = COLD[2];
pub const BRIGHT: Color = COLD[3];
pub const PALE: Color = COLD[4];
pub const AMBER: Color = WARM[3];
pub const AMBER_D: Color = WARM[2];
pub const LED: Color = GREEN[3];
pub const LED_D: Color = GREEN[2];
pub const ALARM: Color = RED[3];

/// A rain-lashed monitor: hard scanlines, some tube curve, trails for lightning.
pub fn crt() -> CrtParams {
    CrtParams {
        curvature: 0.05,
        scanline: 0.38,
        noise: 0.07,
        mask: 0.14,
        persistence: 0.45,
        vignette: 0.6,
        bloom: 0.75,
        tint: [0.96, 1.0, 1.05],
        ..CrtParams::default()
    }
}
