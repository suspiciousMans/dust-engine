//! What can be built, what it costs, and what each thing does. Pure data.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, PartialOrd, Ord)]
pub enum Res {
    Timber,
    Stone,
    Ore,
    Iron,
    Food,
    Tallow,
    Lumen,
}

pub const RES_COUNT: usize = 7;
pub const ALL_RES: [Res; RES_COUNT] = [Res::Timber, Res::Stone, Res::Ore, Res::Iron, Res::Food, Res::Tallow, Res::Lumen];

impl Res {
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn name(self) -> &'static str {
        ["Timber", "Stone", "Ore", "Iron", "Food", "Tallow", "Lumen"][self.index()]
    }
    pub fn color(self) -> [f32; 3] {
        match self {
            Res::Timber => [0.72, 0.52, 0.30],
            Res::Stone => [0.62, 0.64, 0.68],
            Res::Ore => [0.55, 0.42, 0.36],
            Res::Iron => [0.52, 0.62, 0.74],
            Res::Food => [0.62, 0.78, 0.42],
            Res::Tallow => [0.95, 0.76, 0.42],
            Res::Lumen => [0.60, 0.90, 1.00],
        }
    }
}

/// A resource stockpile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Stock(pub [f32; RES_COUNT]);

impl Stock {
    pub fn get(&self, r: Res) -> f32 {
        self.0[r.index()]
    }
    pub fn add(&mut self, r: Res, v: f32) {
        self.0[r.index()] += v;
    }
    pub fn set(&mut self, r: Res, v: f32) {
        self.0[r.index()] = v;
    }
    pub fn has(&self, cost: &[(Res, f32)]) -> bool {
        cost.iter().all(|&(r, v)| self.get(r) + 1e-3 >= v)
    }
    pub fn pay(&mut self, cost: &[(Res, f32)]) {
        for &(r, v) in cost {
            self.0[r.index()] -= v;
        }
    }
    pub fn refund(&mut self, cost: &[(Res, f32)], k: f32) {
        for &(r, v) in cost {
            self.0[r.index()] += v * k;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, PartialOrd, Ord)]
pub enum Kind {
    Hearth,
    Lamp,
    Lantern,
    Beacon,
    Cabin,
    Tenement,
    Woodcutter,
    Quarry,
    IronMine,
    Smelter,
    LumenShaft,
    Cellar,
    Chandlery,
    Foundry,
    Storehouse,
    Lamplighter,
    Tavern,
    Chapel,
    WatchPost,
    Searchlight,
    BellTower,
    RadioMast,
    NamesWall,
    CageLift,
}

pub const ALL_KINDS: [Kind; 24] = [
    Kind::Hearth,
    Kind::Lamp,
    Kind::Lantern,
    Kind::Beacon,
    Kind::Cabin,
    Kind::Tenement,
    Kind::Woodcutter,
    Kind::Quarry,
    Kind::IronMine,
    Kind::Smelter,
    Kind::LumenShaft,
    Kind::Cellar,
    Kind::Chandlery,
    Kind::Foundry,
    Kind::Storehouse,
    Kind::Lamplighter,
    Kind::Tavern,
    Kind::Chapel,
    Kind::WatchPost,
    Kind::Searchlight,
    Kind::BellTower,
    Kind::RadioMast,
    Kind::NamesWall,
    Kind::CageLift,
];

/// Build-menu category.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cat {
    Light,
    Home,
    Work,
    Civic,
}

pub const CATS: [(Cat, &str); 4] = [(Cat::Light, "LIGHT"), (Cat::Home, "HOMES"), (Cat::Work, "WORK"), (Cat::Civic, "CIVIC")];

/// Where a building may stand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Site {
    /// Open ground (soil or cleared ruin).
    Open,
    /// At least one footprint tile must be ore.
    OnOre,
    /// At least one footprint tile must be a lumen seam.
    OnLumen,
    /// Beside the throat shaft.
    NearThroat,
}

#[derive(Clone, Copy, Debug)]
pub struct Def {
    pub name: &'static str,
    pub w: i32,
    pub h: i32,
    pub cost: &'static [(Res, f32)],
    /// Seconds of work (one builder = 1.0 speed).
    pub build: f32,
    pub jobs: u32,
    /// First night this appears in the build menu.
    pub unlock: u32,
    /// Light radius in tiles (0 = none).
    pub light: f32,
    pub tank: f32,
    pub cat: Cat,
    pub site: Site,
    pub desc: &'static str,
}

pub fn def(k: Kind) -> Def {
    use Res::*;
    let d = |name, w, h, cost, build, jobs, unlock, light, tank, cat, site, desc| Def { name, w, h, cost, build, jobs, unlock, light, tank, cat, site, desc };
    match k {
        Kind::Hearth => d("Hearth Hall", 3, 3, &[], 0.0, 0, 99, 9.0, 0.0, Cat::Civic, Site::Open, "The old stove-hall. Its lamp has never gone out. Six beds."),
        Kind::Lamp => d("Tallow Lamp", 1, 1, &[(Timber, 4.0)], 6.0, 0, 1, 5.0, 24.0, Cat::Light, Site::Open, "A smoky little flame. Reaches 5 tiles. Burns tallow."),
        Kind::Lantern => d("Lumen Lantern", 1, 1, &[(Timber, 4.0), (Iron, 4.0)], 9.0, 0, 3, 8.0, 40.0, Cat::Light, Site::Open, "Bottled daylight. Reaches 8 tiles. Burns lumen (or weakly, tallow)."),
        Kind::Beacon => d("Beacon", 2, 2, &[(Timber, 20.0), (Stone, 20.0), (Iron, 30.0)], 40.0, 0, 8, 14.0, 120.0, Cat::Light, Site::Open, "A tower of white light. Reaches 14 tiles. Burns lumen, fast."),
        Kind::Cabin => d("Cabin", 2, 2, &[(Timber, 10.0)], 12.0, 0, 1, 0.0, 0.0, Cat::Home, Site::Open, "Four beds. A lit window is its own small lamp."),
        Kind::Tenement => d("Tenement", 2, 3, &[(Timber, 12.0), (Stone, 14.0)], 24.0, 0, 3, 0.0, 0.0, Cat::Home, Site::Open, "Ten beds, stacked. Warmer for being crowded."),
        Kind::Woodcutter => d("Woodcutter's Camp", 2, 2, &[(Timber, 6.0)], 8.0, 2, 1, 0.0, 0.0, Cat::Work, Site::Open, "Fells trees within 5 tiles. Needs forest nearby."),
        Kind::Quarry => d("Quarry", 2, 2, &[(Timber, 8.0)], 10.0, 3, 1, 0.0, 0.0, Cat::Work, Site::Open, "Breaks stone from boulder fields within 5 tiles."),
        Kind::IronMine => d("Ore Mine", 2, 2, &[(Timber, 12.0), (Stone, 4.0)], 16.0, 3, 2, 0.0, 0.0, Cat::Work, Site::OnOre, "Digs ore. Must stand on the vein."),
        Kind::Smelter => d("Smelter", 2, 2, &[(Stone, 14.0), (Timber, 6.0)], 18.0, 2, 2, 0.0, 0.0, Cat::Work, Site::Open, "Turns ore into iron. Eats a little timber for fuel."),
        Kind::LumenShaft => d("Lumen Shaft", 2, 2, &[(Timber, 15.0), (Iron, 8.0)], 24.0, 3, 3, 0.0, 0.0, Cat::Work, Site::OnLumen, "Draws solid daylight out of the seam. Must stand on it."),
        Kind::Cellar => d("Gloomcap Cellar", 3, 2, &[(Timber, 10.0)], 12.0, 3, 1, 0.0, 0.0, Cat::Work, Site::Open, "Grows pale mushrooms in the dark. Food, steady and sour."),
        Kind::Chandlery => d("Chandlery", 2, 2, &[(Timber, 10.0), (Stone, 4.0)], 14.0, 2, 2, 0.0, 0.0, Cat::Work, Site::Open, "Renders food into tallow. Clean light, weak light."),
        Kind::Foundry => d("Foundry", 3, 3, &[(Stone, 30.0), (Iron, 20.0)], 36.0, 3, 6, 0.0, 0.0, Cat::Work, Site::Open, "Unlocks Beacons and Searchlights. Steadies the iron."),
        Kind::Storehouse => d("Storehouse", 2, 2, &[(Timber, 12.0), (Stone, 6.0)], 12.0, 0, 2, 0.0, 0.0, Cat::Civic, Site::Open, "Raises every stockpile cap by 250."),
        Kind::Lamplighter => d("Lamplighters' Hall", 2, 2, &[(Timber, 10.0), (Stone, 4.0)], 12.0, 2, 1, 0.0, 0.0, Cat::Light, Site::Open, "Crews refill and relight lanterns within 14 tiles."),
        Kind::Tavern => d("The Slack Pint", 2, 2, &[(Timber, 14.0), (Stone, 4.0)], 16.0, 2, 3, 0.0, 0.0, Cat::Civic, Site::Open, "A fire, a song. Lifts hope."),
        Kind::Chapel => d("Chapel", 2, 3, &[(Timber, 20.0), (Stone, 20.0)], 28.0, 1, 4, 3.5, 0.0, Cat::Civic, Site::Open, "Candles for the missing. Lifts hope, lights the yard."),
        Kind::WatchPost => d("Watch Post", 1, 1, &[(Timber, 6.0), (Iron, 4.0)], 8.0, 1, 2, 3.0, 0.0, Cat::Civic, Site::Open, "A watcher with a flare. Burns Hushes within 8 tiles."),
        Kind::Searchlight => d("Searchlight", 1, 1, &[(Iron, 12.0), (Stone, 6.0)], 14.0, 1, 8, 0.0, 0.0, Cat::Civic, Site::Open, "A lumen beam, 14 tiles. Strong, thirsty, and it darkens the world."),
        Kind::BellTower => d("Bell Tower", 2, 2, &[(Stone, 25.0), (Iron, 10.0)], 30.0, 1, 5, 0.0, 0.0, Cat::Civic, Site::Open, "Its toll slows every Hush within 14 tiles."),
        Kind::RadioMast => d("Radio Mast", 1, 1, &[(Iron, 25.0), (Lumen, 8.0)], 30.0, 0, 6, 0.0, 0.0, Cat::Civic, Site::Open, "Reaches Harrow Junction, if anyone is listening."),
        Kind::NamesWall => d("Names Wall", 3, 1, &[(Stone, 16.0)], 14.0, 0, 3, 2.0, 0.0, Cat::Civic, Site::Open, "A wall for the brass check tags. Return a name and it is carved."),
        Kind::CageLift => d("Cage Lift", 3, 3, &[(Iron, 40.0), (Timber, 20.0), (Lumen, 10.0)], 48.0, 0, 9, 0.0, 0.0, Cat::Civic, Site::NearThroat, "The old cage, rebuilt. Lets you ride down to the Throat."),
    }
}

impl Kind {
    pub fn is_lantern(self) -> bool {
        matches!(self, Kind::Lamp | Kind::Lantern | Kind::Beacon)
    }
    pub fn is_home(self) -> bool {
        matches!(self, Kind::Cabin | Kind::Tenement | Kind::Hearth)
    }
    pub fn beds(self) -> u32 {
        match self {
            Kind::Hearth => 6,
            Kind::Cabin => 4,
            Kind::Tenement => 10,
            _ => 0,
        }
    }
    pub fn name(self) -> &'static str {
        def(self).name
    }
}

/// Buildings the Warden may place (the Hearth is given).
pub fn buildable() -> impl Iterator<Item = Kind> {
    ALL_KINDS.iter().copied().filter(|k| def(*k).unlock < 99)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_a_sane_def() {
        for k in ALL_KINDS {
            let d = def(k);
            assert!(d.w >= 1 && d.h >= 1, "{k:?}");
            assert!(!d.name.is_empty() && !d.desc.is_empty());
            if k.is_lantern() {
                assert!(d.light > 0.0 && d.tank > 0.0, "{k:?}");
            }
        }
    }

    #[test]
    fn stock_math() {
        let mut s = Stock::default();
        s.add(Res::Timber, 10.0);
        assert!(s.has(&[(Res::Timber, 10.0)]));
        assert!(!s.has(&[(Res::Timber, 10.1)]));
        s.pay(&[(Res::Timber, 4.0)]);
        assert_eq!(s.get(Res::Timber), 6.0);
        s.refund(&[(Res::Timber, 4.0)], 0.5);
        assert_eq!(s.get(Res::Timber), 8.0);
    }
}
