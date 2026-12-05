//! The whole game is four greens on true black, plus one warm amber that is
//! reserved for the mug, the cat's eyes and Mara's callsign. Keep it that way:
//! when amber shows up somewhere it should not, the player feels it.

use dust_engine::pixel::{hex, Color};

pub const BLACK: Color = hex(0x000000);
/// Grids, ghosts, unlit furniture.
pub const DIM: Color = hex(0x0B3D1A);
/// UI body text and lines.
pub const MID: Color = hex(0x1FA64A);
/// Active text, the beacon, anything the player is touching.
pub const BRIGHT: Color = hex(0x39FF6E);
/// Reserved. See module docs.
#[allow(dead_code)]
pub const AMBER: Color = hex(0xFFB347);

