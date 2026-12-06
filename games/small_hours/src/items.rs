//! What the diner serves.

use serde::{Deserialize, Serialize};

use crate::layout::SpotKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Item {
    Coffee,
    Tea,
    Soda,
    Shake,
    Burger,
    Fries,
    Eggs,
    Toast,
    Pancakes,
    Soup,
    Pie,
    Meatloaf,
}

impl Item {
    pub const ALL: [Item; 12] = [Item::Coffee, Item::Tea, Item::Soda, Item::Shake, Item::Burger, Item::Fries, Item::Eggs, Item::Toast, Item::Pancakes, Item::Soup, Item::Pie, Item::Meatloaf];

    pub fn name(self) -> &'static str {
        match self {
            Item::Coffee => "Coffee",
            Item::Tea => "Tea",
            Item::Soda => "Cherry soda",
            Item::Shake => "Milkshake",
            Item::Burger => "Burger",
            Item::Fries => "Fries",
            Item::Eggs => "Eggs",
            Item::Toast => "Toast",
            Item::Pancakes => "Pancakes",
            Item::Soup => "Soup",
            Item::Pie => "Pie",
            Item::Meatloaf => "Dot's meatloaf",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Item::Coffee => "COF",
            Item::Tea => "TEA",
            Item::Soda => "SODA",
            Item::Shake => "SHAKE",
            Item::Burger => "BRGR",
            Item::Fries => "FRIES",
            Item::Eggs => "EGGS",
            Item::Toast => "TOAST",
            Item::Pancakes => "PANC",
            Item::Soup => "SOUP",
            Item::Pie => "PIE",
            Item::Meatloaf => "LOAF",
        }
    }

    pub fn price(self) -> i32 {
        match self {
            Item::Coffee => 2,
            Item::Tea => 2,
            Item::Soda => 3,
            Item::Shake => 5,
            Item::Burger => 8,
            Item::Fries => 4,
            Item::Eggs => 6,
            Item::Toast => 3,
            Item::Pancakes => 7,
            Item::Soup => 5,
            Item::Pie => 4,
            Item::Meatloaf => 10,
        }
    }

    /// Served in a cup (drinks) rather than on a plate.
    pub fn is_drink(self) -> bool {
        matches!(self, Item::Coffee | Item::Tea | Item::Soda | Item::Shake)
    }

    pub fn station(self) -> SpotKind {
        match self {
            Item::Coffee => SpotKind::Coffee,
            Item::Tea => SpotKind::Kettle,
            Item::Soda => SpotKind::Fountain,
            Item::Shake => SpotKind::Mixer,
            Item::Burger | Item::Eggs | Item::Pancakes => SpotKind::Grill,
            Item::Fries => SpotKind::Fryer,
            Item::Toast => SpotKind::Toaster,
            Item::Soup => SpotKind::Soup,
            Item::Pie => SpotKind::Pie,
            Item::Meatloaf => SpotKind::Oven,
        }
    }

    /// Seconds from raw to ready, how long it stays good, and when it burns (past ready), for cooked items.
    pub fn cook(self) -> Option<(f32, f32, f32)> {
        match self {
            Item::Burger => Some((9.0, 7.0, 7.0)),
            Item::Eggs => Some((6.0, 5.0, 6.0)),
            Item::Pancakes => Some((8.0, 6.0, 6.0)),
            Item::Fries => Some((8.0, 6.0, 6.0)),
            Item::Toast => Some((5.0, 4.0, 5.0)),
            Item::Meatloaf => Some((20.0, 25.0, 15.0)),
            _ => None,
        }
    }

    /// Hold-to-fill seconds for drinks poured at a tap.
    pub fn pour(self) -> Option<f32> {
        match self {
            Item::Coffee => Some(1.1),
            Item::Tea => Some(1.4),
            Item::Soda => Some(0.9),
            _ => None,
        }
    }

    /// Which night the item goes on the board.
    pub fn from_night(self) -> usize {
        match self {
            Item::Coffee | Item::Pie | Item::Burger | Item::Fries | Item::Soda => 0,
            Item::Tea | Item::Toast | Item::Shake => 0,
            Item::Eggs | Item::Soup => 1,
            Item::Pancakes => 2,
            Item::Meatloaf => 4,
        }
    }

    pub fn color(self) -> [f32; 3] {
        match self {
            Item::Coffee => [0.16, 0.09, 0.05],
            Item::Tea => [0.55, 0.32, 0.12],
            Item::Soda => [0.75, 0.1, 0.16],
            Item::Shake => [0.95, 0.78, 0.8],
            Item::Burger => [0.62, 0.38, 0.16],
            Item::Fries => [0.9, 0.7, 0.2],
            Item::Eggs => [0.95, 0.85, 0.35],
            Item::Toast => [0.78, 0.55, 0.28],
            Item::Pancakes => [0.82, 0.58, 0.28],
            Item::Soup => [0.72, 0.3, 0.14],
            Item::Pie => [0.7, 0.14, 0.18],
            Item::Meatloaf => [0.5, 0.26, 0.17],
        }
    }
}

/// How well it was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    Perfect,
    Fine,
    Burnt,
}

impl Quality {
    pub fn score(self) -> f32 {
        match self {
            Quality::Perfect => 1.0,
            Quality::Fine => 0.6,
            Quality::Burnt => 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    pub item: Item,
    pub q: Quality,
}

pub const HANDS: usize = 3;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_has_one_station_and_a_process() {
        for i in Item::ALL {
            assert!(i.price() > 0);
            let procs = i.cook().is_some() as u32 + i.pour().is_some() as u32;
            let instant = matches!(i, Item::Soup | Item::Pie | Item::Shake);
            assert!(procs == 1 || instant, "{:?}", i);
        }
    }
}
