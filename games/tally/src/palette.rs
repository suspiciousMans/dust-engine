//! TALLY: green baize and cream card stock under one brass lamp, with red ink kept for suits and mistakes.
//! A short ladder, so every screen reads as the same room.

use dust_engine::pixel::{hex, Color, CrtParams};

pub const W: i32 = 320;
pub const H: i32 = 200;

pub const BLACK: Color = hex(0x07100b);
/// Structure only: borders, dividers, unlit baize. Never text.
pub const DIM: Color = hex(0x1d4a31);
/// Baize: the table surface itself.
pub const FELT: Color = hex(0x14402a);
/// Body text, inactive outlines.
pub const MID: Color = hex(0x9fd3ae);
/// Active text, selection fill, card stock.
pub const BRIGHT: Color = hex(0xfff1c9);
/// Red ink: hearts, diamonds, mistakes, heat.
pub const RED: Color = hex(0xea5a4f);
/// Brass: chips, the lamp, stars.
pub const GOLD: Color = hex(0xf0bf4e);
/// Spade and club ink on a card.
pub const INK: Color = hex(0x16241c);
/// Cool blue for the casino side of the story (the Heron's neon).
pub const NEON: Color = hex(0x6fd9ff);

pub fn crt() -> CrtParams {
    CrtParams {
        curvature: 0.05,
        scanline: 0.22,
        persistence: 0.45,
        bloom: 0.7,
        vignette: 0.5,
        tint: [1.02, 1.0, 0.94],
        ..CrtParams::default()
    }
}
