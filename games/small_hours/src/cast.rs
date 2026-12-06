//! Who comes in: the six regulars, the quiet ones, strangers.

use crate::geo::{hex, Rgb};
use crate::items::Item;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hair {
    Bald,
    Short,
    Long,
    Cap,
    Hat,
    Bun,
    Helmet,
    Slick,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gear {
    None,
    Glasses,
    Tie,
    Badge,
    Apron,
    Scarf,
    Lamp,
}

#[derive(Clone, Debug)]
pub struct Look {
    pub skin: Rgb,
    pub hair_col: Rgb,
    pub hair: Hair,
    pub top: Rgb,
    pub bottom: Rgb,
    pub height: f32,
    pub girth: f32,
    pub gear: Gear,
    pub gear_col: Rgb,
}

/// One of the people the diner knows.
pub struct Regular {
    pub id: &'static str,
    pub name: &'static str,
    pub nick: &'static str,
    pub look: fn() -> Look,
    /// What they order, by night index (cycled); the last entry repeats.
    pub orders: &'static [&'static [Item]],
    pub prefers_booth: bool,
    pub first_night: usize,
    /// Pitch of their voice blips.
    pub voice: f32,
}

pub const GUS: usize = 0;
pub const MARGO: usize = 1;
pub const TOBE: usize = 2;
pub const MAVIS: usize = 3;
pub const BRANDT: usize = 4;
pub const PELL: usize = 5;
pub const COUNT: usize = 6;

pub static REGULARS: [Regular; COUNT] = [
    Regular {
        id: "gus",
        name: "Gus Harlan",
        nick: "Gus",
        look: || Look { skin: hex(0xd1a07c), hair_col: hex(0x9a9a98), hair: Hair::Cap, top: hex(0x6c5a2e), bottom: hex(0x2c3340), height: 1.04, girth: 1.25, gear: Gear::None, gear_col: hex(0x7a1f1f) },
        orders: &[&[Item::Coffee, Item::Pie], &[Item::Coffee, Item::Pie], &[Item::Coffee, Item::Burger]],
        prefers_booth: false,
        first_night: 0,
        voice: 0.8,
    },
    Regular {
        id: "margo",
        name: "Margo Vance",
        nick: "Margo",
        look: || Look { skin: hex(0xc58b6a), hair_col: hex(0x2a1d1a), hair: Hair::Bun, top: hex(0x4a8c8c), bottom: hex(0x4a8c8c), height: 0.97, girth: 1.0, gear: Gear::Badge, gear_col: hex(0xe8e8e0) },
        orders: &[&[Item::Tea, Item::Toast], &[Item::Burger], &[Item::Tea, Item::Toast]],
        prefers_booth: true,
        first_night: 0,
        voice: 1.15,
    },
    Regular {
        id: "tobe",
        name: "Tobe Okafor",
        nick: "Tobe",
        look: || Look { skin: hex(0x7a4d33), hair_col: hex(0x14100f), hair: Hair::Short, top: hex(0x8a2b2b), bottom: hex(0x23262e), height: 1.06, girth: 0.85, gear: Gear::Scarf, gear_col: hex(0xd9b64a) },
        orders: &[&[Item::Fries, Item::Shake], &[Item::Fries, Item::Soda], &[Item::Burger, Item::Fries]],
        prefers_booth: false,
        first_night: 0,
        voice: 1.3,
    },
    Regular {
        id: "mavis",
        name: "Mavis Thorne",
        nick: "Mavis",
        look: || Look { skin: hex(0xe0c3a8), hair_col: hex(0xd8d8d6), hair: Hair::Bun, top: hex(0x6b4a7a), bottom: hex(0x3a3340), height: 0.9, girth: 0.9, gear: Gear::Glasses, gear_col: hex(0x6a6a6a) },
        orders: &[&[Item::Tea, Item::Pie], &[Item::Soup, Item::Tea], &[Item::Tea, Item::Pie]],
        prefers_booth: true,
        first_night: 1,
        voice: 1.0,
    },
    Regular {
        id: "brandt",
        name: "Deputy Brandt",
        nick: "Brandt",
        look: || Look { skin: hex(0xd8aa86), hair_col: hex(0x4a3524), hair: Hair::Hat, top: hex(0x5d6b55), bottom: hex(0x3a3d34), height: 1.1, girth: 1.1, gear: Gear::Badge, gear_col: hex(0xd8c068) },
        orders: &[&[Item::Coffee, Item::Eggs, Item::Toast], &[Item::Coffee, Item::Eggs], &[Item::Coffee, Item::Pancakes]],
        prefers_booth: false,
        first_night: 1,
        voice: 0.9,
    },
    Regular {
        id: "pell",
        name: "Walter Pell",
        nick: "Pell",
        look: || Look { skin: hex(0xe3c2a4), hair_col: hex(0x2e2a28), hair: Hair::Slick, top: hex(0x2e3440), bottom: hex(0x2a2f3a), height: 1.0, girth: 0.9, gear: Gear::Tie, gear_col: hex(0x8a2a3a) },
        orders: &[&[Item::Soda], &[Item::Soda], &[Item::Soda, Item::Meatloaf]],
        prefers_booth: true,
        first_night: 2,
        voice: 0.95,
    },
];

pub fn by_id(id: &str) -> Option<usize> {
    REGULARS.iter().position(|r| r.id == id)
}

/// Strangers: a handful of faces for the rest of the town.
pub fn stranger_look(v: usize) -> Look {
    let skins = [hex(0xd9b08c), hex(0x8d5a3b), hex(0xe8c9a8), hex(0xb9835f), hex(0xf0d2b4), hex(0x6a4330)];
    let tops = [hex(0x3c5a7a), hex(0x7a3c3c), hex(0x4a6b4a), hex(0x8a7a3c), hex(0x5a4a6b), hex(0x6b5a4a), hex(0x2f3b4a), hex(0x8a5a3c)];
    let hairs = [Hair::Short, Hair::Long, Hair::Cap, Hair::Bald, Hair::Hat, Hair::Short, Hair::Long, Hair::Cap];
    let hcols = [hex(0x2a1d1a), hex(0x6b4a2a), hex(0xb9a37a), hex(0x1a1a1a), hex(0x8a5a3a), hex(0x5a5a5a)];
    Look {
        skin: skins[v % skins.len()],
        hair_col: hcols[(v / 2) % hcols.len()],
        hair: hairs[v % hairs.len()],
        top: tops[v % tops.len()],
        bottom: [hex(0x2c3340), hex(0x3a3330), hex(0x2a2f2a)][v % 3],
        height: 0.92 + (v % 5) as f32 * 0.04,
        girth: 0.85 + (v % 4) as f32 * 0.12,
        gear: [Gear::None, Gear::Glasses, Gear::None, Gear::Scarf][v % 4],
        gear_col: hex(0x8a6a3a),
    }
}

/// The quiet ones: eleven men from the quarry, still in their wet work clothes.
pub fn miner_look(v: usize) -> Look {
    Look {
        skin: hex(0x9aa5a0),
        hair_col: hex(0x1d2020),
        hair: Hair::Helmet,
        top: [hex(0x3b4540), hex(0x4a4a40), hex(0x34403f)][v % 3],
        bottom: hex(0x2a2e2b),
        height: 0.95 + (v % 4) as f32 * 0.05,
        girth: 0.95 + (v % 3) as f32 * 0.1,
        gear: Gear::Lamp,
        gear_col: hex(0xffe08a),
    }
}

pub fn benny_look() -> Look {
    Look { skin: hex(0xc9a083), hair_col: hex(0x3b3b3b), hair: Hair::Cap, top: hex(0xd8d4c4), bottom: hex(0x4a4a48), height: 1.12, girth: 1.4, gear: Gear::Apron, gear_col: hex(0xe8e4d4) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regulars_have_unique_ids() {
        for (i, r) in REGULARS.iter().enumerate() {
            assert_eq!(by_id(r.id), Some(i));
            assert!(!r.orders.is_empty());
            let _ = (r.look)();
        }
    }
}
