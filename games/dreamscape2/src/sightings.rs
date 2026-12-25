//! Rare sightings: things that almost never happen (about one dream in forty), seen for a few
//! seconds and then gone. Each one is written in MEMORIES > FINDS the first time, so players can
//! compare notes and wonder about the ones they have not seen.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Sighting {
    SkyWhale,
    DoorInTheAir,
    TrainOverhead,
    FarWaver,
    SecondMoon,
    EyeInTheGround,
    TinyHouse,
    BusStop,
    PaperBirds,
    UpwardSnow,
}

pub const ALL: [Sighting; 10] = [
    Sighting::SkyWhale,
    Sighting::DoorInTheAir,
    Sighting::TrainOverhead,
    Sighting::FarWaver,
    Sighting::SecondMoon,
    Sighting::EyeInTheGround,
    Sighting::TinyHouse,
    Sighting::BusStop,
    Sighting::PaperBirds,
    Sighting::UpwardSnow,
];

/// About one dream in this many.
pub const ONE_IN: usize = 40;
/// How long it stays.
pub const LASTS: f32 = 22.0;

impl Sighting {
    pub fn name(self) -> &'static str {
        match self {
            Sighting::SkyWhale => "a whale swimming through the sky",
            Sighting::DoorInTheAir => "a door standing open in the air",
            Sighting::TrainOverhead => "a train passing overhead, on no tracks",
            Sighting::FarWaver => "someone waving from very far away",
            Sighting::SecondMoon => "a second moon",
            Sighting::EyeInTheGround => "an eye opening in the ground",
            Sighting::TinyHouse => "your own house, tiny, on the horizon",
            Sighting::BusStop => "a bus stop with no road",
            Sighting::PaperBirds => "a flock of paper birds",
            Sighting::UpwardSnow => "snow falling up",
        }
    }
}

/// The sighting this dream holds, if any, and when it shows (seconds in).
pub fn plan(seed: u64, nightmare: bool) -> Option<(Sighting, f32)> {
    if let Some(i) = std::env::var("DREAMSCAPE_SIGHTING").ok().and_then(|v| v.parse::<usize>().ok()) {
        return Some((ALL[i % ALL.len()], 0.5));
    }
    if nightmare {
        return None;
    }
    let mut r = Rng::new(seed ^ 0x51_6417);
    if r.below(ONE_IN) != 0 {
        return None;
    }
    let s = ALL[r.below(ALL.len())];
    Some((s, 15.0 + r.below(40) as f32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sightings_are_rare_and_all_can_happen() {
        let got: Vec<Sighting> = (0..20000u64).filter_map(|s| plan(s, false)).map(|p| p.0).collect();
        assert!((300..700).contains(&got.len()), "{}", got.len());
        for s in ALL {
            assert!(got.contains(&s), "{s:?} never shows");
        }
        assert!((0..2000u64).all(|s| plan(s, true).is_none()));
    }
}
