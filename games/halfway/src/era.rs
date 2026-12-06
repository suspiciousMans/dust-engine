//! The decades. Each era has its own palette and its own kind of light; a
//! guest room takes on the era of whoever sleeps in it.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Hash)]
pub enum Era {
    /// The inn as Hettie kept it: nobody's year in particular.
    Plain,
    E1926,
    E1944,
    E1968,
    E1983,
    E1999,
    E2031,
    E2064,
}

impl Era {
    pub const ALL: [Era; 8] = [Era::Plain, Era::E1926, Era::E1944, Era::E1968, Era::E1983, Era::E1999, Era::E2031, Era::E2064];

    pub fn year(self) -> u32 {
        match self {
            Era::Plain => 2026,
            Era::E1926 => 1926,
            Era::E1944 => 1944,
            Era::E1968 => 1968,
            Era::E1983 => 1983,
            Era::E1999 => 1999,
            Era::E2031 => 2031,
            Era::E2064 => 2064,
        }
    }

    /// Wallpaper tint (multiplies the shader pattern).
    pub fn wall(self) -> [f32; 3] {
        match self {
            Era::Plain => [0.78, 0.66, 0.52],
            Era::E1926 => [0.52, 0.64, 0.54],
            Era::E1944 => [0.68, 0.64, 0.50],
            Era::E1968 => [0.95, 0.62, 0.28],
            Era::E1983 => [0.52, 0.76, 0.74],
            Era::E1999 => [0.78, 0.77, 0.70],
            Era::E2031 => [0.84, 0.88, 0.92],
            Era::E2064 => [0.52, 0.62, 0.74],
        }
    }

    pub fn floor(self) -> [f32; 3] {
        match self {
            Era::Plain => [0.66, 0.50, 0.36],
            Era::E1926 => [0.52, 0.38, 0.27],
            Era::E1944 => [0.50, 0.40, 0.31],
            Era::E1968 => [0.60, 0.30, 0.22],
            Era::E1983 => [0.44, 0.48, 0.52],
            Era::E1999 => [0.46, 0.46, 0.50],
            Era::E2031 => [0.74, 0.76, 0.80],
            Era::E2064 => [0.40, 0.48, 0.52],
        }
    }

    /// Colour of the room's main light.
    pub fn light(self) -> [f32; 3] {
        match self {
            Era::Plain => [1.0, 0.78, 0.50],
            Era::E1926 => [1.0, 0.70, 0.38],
            Era::E1944 => [0.95, 0.78, 0.48],
            Era::E1968 => [1.0, 0.55, 0.30],
            Era::E1983 => [0.80, 1.0, 0.86],
            Era::E1999 => [0.88, 0.95, 1.0],
            Era::E2031 => [0.75, 0.95, 1.0],
            Era::E2064 => [0.95, 0.72, 0.90],
        }
    }

    /// Brightness of the main light.
    pub fn glow(self) -> f32 {
        match self {
            Era::Plain => 1.0,
            Era::E1926 => 0.75,
            Era::E1944 => 0.62,
            Era::E1968 => 0.95,
            Era::E1983 => 1.15,
            Era::E1999 => 1.1,
            Era::E2031 => 1.25,
            Era::E2064 => 1.0,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Era::Plain => "the inn",
            Era::E1926 => "1926",
            Era::E1944 => "1944",
            Era::E1968 => "1968",
            Era::E1983 => "1983",
            Era::E1999 => "1999",
            Era::E2031 => "2031",
            Era::E2064 => "2064",
        }
    }

    /// Does the room get electric light (so a blown fuse can darken it)?
    pub fn electric(self) -> bool {
        matches!(self, Era::E1968 | Era::E1983 | Era::E1999 | Era::E2031 | Era::E2064)
    }
}
