//! NIGHTWICK, in PHOSPHOR's manner: true black, a few steps of one cold blue, and one warm
//! amber that belongs to light somebody lit. Everything the lamps reach is remapped from the
//! blue ramp into the amber ramp (see `world::lighting`); the Hush are the only violet.

use dust_engine::pixel::{hex, Color, CrtParams};

pub const W: i32 = 320;
pub const H: i32 = 192;

pub const INK: Color = hex(0x05060F);
pub const NIGHT: Color = hex(0x0B1030);
/// Dim body text, shadows of brick.
pub const DIM: Color = hex(0x3A4270);
/// Normal text.
pub const MID: Color = hex(0x9AA3D0);
/// Bright text, moonlit edges.
pub const PALE: Color = hex(0xE4E8FF);
/// Lamplight.
pub const AMBER: Color = hex(0xFFB84A);
pub const AMBER_HI: Color = hex(0xFFE7A8);
pub const EMBER: Color = hex(0xE0602A);
/// The Hush.
pub const HUSH: Color = hex(0x9C7CFF);
pub const HUSH_DK: Color = hex(0x241846);
/// Taper, the moth.
pub const MOTH: Color = hex(0xBFF3FF);
/// Water and canals.
pub const WATER: Color = hex(0x2A5C86);
/// Kept evenings.
pub const EVENING: Color = hex(0xFF8FC8);

pub fn lerp_c(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2]), 255]
}

pub fn scale_c(a: Color, k: f32) -> Color {
    let f = |x: u8| (x as f32 * k).clamp(0.0, 255.0) as u8;
    [f(a[0]), f(a[1]), f(a[2]), a[3]]
}

pub fn alpha(a: Color, al: u8) -> Color {
    [a[0], a[1], a[2], al]
}

/// The warm ramp lit things are remapped into: black, ember, copper, amber, cream.
pub const WARM: [Color; 5] = [hex(0x000000), hex(0x4A2208), hex(0xA85A18), hex(0xFFB347), hex(0xFFF0C4)];

/// A small, sharp monitor: light scanlines, a little glow, short trails so scrolling stays crisp.
pub fn crt() -> CrtParams {
    CrtParams {
        curvature: 0.035,
        scanline: 0.32,
        mask: 0.08,
        noise: 0.045,
        flicker: 0.015,
        persistence: 0.30,
        bloom: 0.55,
        vignette: 0.5,
        tint: [0.96, 1.0, 1.06],
        ..CrtParams::default()
    }
}
