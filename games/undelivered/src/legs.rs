//! The five legs of the route, as data: where the trail winds, what stands
//! beside it, and what the weather and the Hush do. `world.rs` turns a
//! `LegDef` into terrain, trees and props.

use crate::models::Model;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bldg {
    Cabin,
    House,
    Mill,
    Chapel,
    Ruin,
    Office,
    Gate,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PickKind {
    Kindling,
    Oil,
    Flask,
    /// A found note (index into `story::NOTES`).
    Note(usize),
    /// A carrier's last letter (index into `story::CARRIER_LETTERS`).
    CarrierLetter(usize),
}

#[derive(Clone, Copy, Debug)]
pub enum Place {
    /// A waystation with a hearth: warm, safe from the Hush.
    Station { t: f32, off: f32, name: &'static str },
    /// The village at the end of the leg: its hearth is where the night is spent.
    Village { t: f32, off: f32, name: &'static str },
    /// Somewhere to deliver a letter (`letter` indexes `story::LETTERS`; `usize::MAX` = the Office counter).
    Door { t: f32, off: f32, letter: usize, kind: Bldg, name: &'static str, branch: bool, yaw: f32 },
    Rule { t: f32, off: f32, no: usize },
    Pick { t: f32, off: f32, kind: PickKind },
    Cairn { t: f32, off: f32, no: usize },
    Decor { t: f32, off: f32, m: Model, yaw: f32 },
    /// A Hush standing in the trees. `number` is the number on its cap (0 = Anselm's shadow).
    Hush { t: f32, off: f32, number: u8 },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wood {
    Birch,
    Drowned,
    Char,
    Glass,
    Bare,
}

#[derive(Clone, Copy, Debug)]
pub struct Storm {
    /// Clock hour the whiteout begins, how long it lasts (seconds) and how hard (0..1).
    pub at: f32,
    pub secs: f32,
    pub power: f32,
}

#[derive(Clone, Debug)]
pub struct LegDef {
    pub name: &'static str,
    pub subtitle: &'static str,
    pub seed: u32,
    /// Hour of day the leg starts (24 h clock).
    pub start_hour: f32,
    pub wood: Wood,
    /// Trees per jittered-grid cell: 0..1.
    pub density: f32,
    pub hills: f32,
    /// How many zigzags the trail makes and how far it swings.
    pub swings: usize,
    pub swing: f32,
    pub river: bool,
    pub storms: &'static [Storm],
    /// Extra pickups scattered along the trail: (kindling, oil, flask).
    pub extras: (usize, usize, usize),
    /// How hard the Hush press (0..1) and how many walk by day.
    pub hush_active: f32,
    pub snow: f32,
    pub aurora: f32,
    pub cloud: f32,
    pub places: &'static [Place],
}

pub const LEG_COUNT: usize = 5;

use Bldg::*;
use Place::*;

const LEG0: &[Place] = &[
    Station { t: 0.0, off: 7.0, name: "Hollin Post" },
    Decor { t: 0.0, off: -24.0, m: Model::House, yaw: 0.0 },
    Decor { t: 0.0, off: 30.0, m: Model::House, yaw: 0.0 },
    Decor { t: 0.012, off: 46.0, m: Model::Cabin, yaw: 0.0 },
    Decor { t: 0.01, off: -44.0, m: Model::Woodstack, yaw: 0.4 },
    Rule { t: 0.035, off: 3.0, no: 0 },
    Pick { t: 0.065, off: 6.0, kind: PickKind::Kindling },
    Pick { t: 0.08, off: -7.0, kind: PickKind::Kindling },
    Rule { t: 0.11, off: 3.2, no: 1 },
    Pick { t: 0.14, off: -5.0, kind: PickKind::Oil },
    Pick { t: 0.17, off: 9.0, kind: PickKind::Note(0) },
    Rule { t: 0.21, off: 3.0, no: 2 },
    Door { t: 0.29, off: -50.0, letter: 1, kind: Cabin, name: "Marsh Farm", branch: true, yaw: 0.0 },
    Pick { t: 0.35, off: 4.0, kind: PickKind::Flask },
    Station { t: 0.42, off: 7.0, name: "Birch Hut" },
    Rule { t: 0.47, off: 3.0, no: 3 },
    Pick { t: 0.5, off: -6.0, kind: PickKind::Kindling },
    Pick { t: 0.53, off: 8.0, kind: PickKind::Oil },
    Cairn { t: 0.59, off: 10.0, no: 1 },
    Pick { t: 0.63, off: -9.0, kind: PickKind::Note(1) },
    Hush { t: 0.79, off: 26.0, number: 1 },
    Rule { t: 0.83, off: 3.0, no: 4 },
    Door { t: 0.91, off: 15.0, letter: 0, kind: Mill, name: "Thistledown Mill", branch: false, yaw: 0.0 },
    Village { t: 0.965, off: -4.0, name: "Thistledown" },
    Decor { t: 0.935, off: -26.0, m: Model::House, yaw: 0.0 },
    Decor { t: 0.97, off: 22.0, m: Model::House, yaw: 3.1416 },
    Decor { t: 0.99, off: -30.0, m: Model::Well, yaw: 0.0 },
];

const LEG1: &[Place] = &[
    Station { t: 0.0, off: 8.0, name: "The Mill Ruin" },
    Decor { t: 0.0, off: -18.0, m: Model::RuinFrame, yaw: 0.3 },
    Decor { t: 0.01, off: 24.0, m: Model::MillWheel, yaw: 0.0 },
    Rule { t: 0.05, off: 3.0, no: 5 },
    Pick { t: 0.09, off: 6.0, kind: PickKind::Kindling },
    Pick { t: 0.12, off: -7.0, kind: PickKind::Oil },
    Pick { t: 0.2, off: 7.0, kind: PickKind::Note(2) },
    Hush { t: 0.26, off: 24.0, number: 5 },
    Pick { t: 0.3, off: -8.0, kind: PickKind::Kindling },
    Cairn { t: 0.36, off: 9.0, no: 3 },
    Rule { t: 0.4, off: 3.0, no: 6 },
    Door { t: 0.5, off: 52.0, letter: 3, kind: Cabin, name: "Pim's Ice Hut", branch: true, yaw: 0.0 },
    Pick { t: 0.55, off: 5.0, kind: PickKind::Flask },
    Station { t: 0.6, off: 7.0, name: "Ferryman's Hut" },
    Hush { t: 0.66, off: -22.0, number: 9 },
    Pick { t: 0.7, off: -6.0, kind: PickKind::Oil },
    Pick { t: 0.75, off: 8.0, kind: PickKind::Note(3) },
    Hush { t: 0.84, off: 20.0, number: 2 },
    Door { t: 0.92, off: 16.0, letter: 2, kind: Chapel, name: "Saint's Rest Chapel", branch: false, yaw: 0.0 },
    Village { t: 0.965, off: -4.0, name: "Saint's Rest" },
    Decor { t: 0.94, off: -26.0, m: Model::House, yaw: 0.0 },
    Decor { t: 0.985, off: -28.0, m: Model::Well, yaw: 0.0 },
];

const LEG2: &[Place] = &[
    Station { t: 0.0, off: 8.0, name: "Saint's Rest Gate" },
    Rule { t: 0.05, off: 3.0, no: 7 },
    Pick { t: 0.08, off: 6.0, kind: PickKind::Kindling },
    Hush { t: 0.12, off: 20.0, number: 4 },
    Pick { t: 0.16, off: -6.0, kind: PickKind::Oil },
    Pick { t: 0.22, off: 7.0, kind: PickKind::Note(4) },
    Hush { t: 0.3, off: -22.0, number: 0 },
    Station { t: 0.36, off: 7.0, name: "Charcoal Hut" },
    Pick { t: 0.4, off: -6.0, kind: PickKind::Flask },
    Hush { t: 0.46, off: 24.0, number: 7 },
    Cairn { t: 0.52, off: 9.0, no: 9 },
    Pick { t: 0.525, off: 11.0, kind: PickKind::CarrierLetter(0) },
    Pick { t: 0.6, off: -8.0, kind: PickKind::Note(5) },
    Hush { t: 0.7, off: 22.0, number: 3 },
    Pick { t: 0.72, off: -6.0, kind: PickKind::Oil },
    Door { t: 0.88, off: -16.0, letter: 5, kind: Cabin, name: "The Cooperage", branch: false, yaw: 0.0 },
    Door { t: 0.93, off: 17.0, letter: 4, kind: House, name: "The Lamb & Lantern", branch: false, yaw: 3.1416 },
    Village { t: 0.965, off: -3.0, name: "Cinderfold" },
    Decor { t: 0.9, off: 28.0, m: Model::RuinFrame, yaw: 0.2 },
    Decor { t: 0.97, off: -26.0, m: Model::RuinFrame, yaw: 1.2 },
    Decor { t: 0.985, off: 24.0, m: Model::Well, yaw: 0.0 },
];

const LEG3: &[Place] = &[
    Station { t: 0.0, off: 8.0, name: "Cinderfold Edge" },
    Rule { t: 0.05, off: 3.0, no: 8 },
    Pick { t: 0.09, off: 6.0, kind: PickKind::Oil },
    Hush { t: 0.14, off: 20.0, number: 6 },
    Pick { t: 0.18, off: -6.0, kind: PickKind::Kindling },
    Pick { t: 0.24, off: 7.0, kind: PickKind::Note(6) },
    Station { t: 0.32, off: 7.0, name: "Heron's Rest" },
    Hush { t: 0.36, off: -22.0, number: 8 },
    Door { t: 0.44, off: 48.0, letter: 6, kind: Cabin, name: "The Herons' Cabin", branch: true, yaw: 0.0 },
    Pick { t: 0.5, off: -7.0, kind: PickKind::Flask },
    Hush { t: 0.56, off: 24.0, number: 10 },
    Pick { t: 0.62, off: 7.0, kind: PickKind::Kindling },
    Cairn { t: 0.7, off: 9.0, no: 10 },
    Pick { t: 0.705, off: 11.0, kind: PickKind::CarrierLetter(1) },
    Pick { t: 0.78, off: -8.0, kind: PickKind::Note(7) },
    Hush { t: 0.84, off: 20.0, number: 0 },
    Pick { t: 0.86, off: 6.0, kind: PickKind::Oil },
    Door { t: 0.925, off: 0.0, letter: 7, kind: Gate, name: "Brack Gate", branch: false, yaw: 0.0 },
    Village { t: 0.975, off: -5.0, name: "Brack" },
    Decor { t: 0.95, off: -28.0, m: Model::House, yaw: 0.0 },
    Decor { t: 0.99, off: 26.0, m: Model::House, yaw: 3.1416 },
];

const LEG4: &[Place] = &[
    Station { t: 0.0, off: 8.0, name: "Brack Gate Inside" },
    Rule { t: 0.08, off: 3.0, no: 9 },
    Pick { t: 0.12, off: 6.0, kind: PickKind::Oil },
    Hush { t: 0.2, off: 18.0, number: 11 },
    Pick { t: 0.25, off: -6.0, kind: PickKind::Kindling },
    Hush { t: 0.32, off: -20.0, number: 1 },
    Pick { t: 0.38, off: 7.0, kind: PickKind::Note(8) },
    Station { t: 0.5, off: 7.0, name: "The Last Hut" },
    Hush { t: 0.56, off: 22.0, number: 9 },
    Pick { t: 0.62, off: -6.0, kind: PickKind::Flask },
    Hush { t: 0.7, off: -22.0, number: 3 },
    Pick { t: 0.74, off: 7.0, kind: PickKind::Note(9) },
    Hush { t: 0.82, off: 18.0, number: 7 },
    Door { t: 0.95, off: 22.0, letter: usize::MAX, kind: Office, name: "The Dead Letter Office", branch: false, yaw: 0.0 },
    Village { t: 0.955, off: -4.0, name: "The Office Steps" },
];

const NO_STORMS: &[Storm] = &[];
const STORMS1: &[Storm] = &[Storm { at: 12.8, secs: 95.0, power: 0.9 }];
const STORMS3: &[Storm] = &[Storm { at: 13.4, secs: 80.0, power: 0.85 }, Storm { at: 15.2, secs: 100.0, power: 1.0 }];
const STORMS4: &[Storm] = &[Storm { at: 21.5, secs: 70.0, power: 0.8 }];

pub fn leg(i: usize) -> LegDef {
    match i.min(LEG_COUNT - 1) {
        0 => LegDef { name: "The Hollin Road", subtitle: "Leg One", seed: 11, start_hour: 9.0, wood: Wood::Birch, density: 0.62, hills: 6.0, swings: 5, swing: 100.0, river: false, storms: NO_STORMS, extras: (3, 2, 1), hush_active: 0.08, snow: 0.45, aurora: 0.0, cloud: 0.75, places: LEG0 },
        1 => LegDef { name: "The Drowned Pines", subtitle: "Leg Two", seed: 23, start_hour: 8.5, wood: Wood::Drowned, density: 0.85, hills: 7.0, swings: 5, swing: 100.0, river: true, storms: STORMS1, extras: (3, 2, 1), hush_active: 0.2, snow: 0.6, aurora: 0.0, cloud: 0.85, places: LEG1 },
        2 => LegDef { name: "The Char", subtitle: "Leg Three", seed: 37, start_hour: 11.5, wood: Wood::Char, density: 0.55, hills: 12.0, swings: 6, swing: 100.0, river: false, storms: NO_STORMS, extras: (3, 3, 1), hush_active: 0.35, snow: 0.3, aurora: 0.1, cloud: 0.9, places: LEG2 },
        3 => LegDef { name: "The Glass Wood", subtitle: "Leg Four", seed: 41, start_hour: 12.5, wood: Wood::Glass, density: 0.7, hills: 9.0, swings: 6, swing: 100.0, river: false, storms: STORMS3, extras: (3, 3, 2), hush_active: 0.5, snow: 0.85, aurora: 0.5, cloud: 0.6, places: LEG3 },
        _ => LegDef { name: "The Dead Letter Office", subtitle: "Leg Five", seed: 59, start_hour: 20.5, wood: Wood::Bare, density: 0.4, hills: 9.0, swings: 5, swing: 90.0, river: false, storms: STORMS4, extras: (2, 2, 1), hush_active: 0.7, snow: 0.5, aurora: 1.0, cloud: 0.2, places: LEG4 },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_leg_has_a_start_station_and_a_village() {
        for i in 0..LEG_COUNT {
            let l = leg(i);
            assert!(l.places.iter().any(|p| matches!(p, Place::Station { t, .. } if *t < 0.01)), "leg {i} start station");
            assert!(l.places.iter().any(|p| matches!(p, Place::Village { .. })), "leg {i} village");
            assert!(l.places.iter().all(|p| match p {
                Place::Station { t, .. } | Place::Village { t, .. } | Place::Door { t, .. } | Place::Rule { t, .. } | Place::Pick { t, .. } | Place::Cairn { t, .. } | Place::Decor { t, .. } | Place::Hush { t, .. } => (0.0..=1.0).contains(t),
            }));
        }
    }
}
