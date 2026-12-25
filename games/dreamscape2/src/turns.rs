//! The turn: partway through a dream, something happens that changes it.
//! Every dream type has its own turn (and a rarer second one), timed by the dream's size.

use crate::dream::{Dream, Feature, Size, Theme};
use crate::rng::Rng;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TurnKind {
    /// The lights go out: you see far less for a while.
    Blackout,
    /// The shard (or the next piece) takes fright and runs when you come close.
    Flight,
    /// Everything freezes and holds its breath, then wakes up hunting.
    Hush,
    /// Something new comes looking for you.
    Hunt,
    /// The dream softens: its caches and wish show on the map, calm rains down.
    Bloom,
    /// The sides bleed together: you are pulled to the other side.
    Bleed,
    /// The doors change where they go, and a hidden memory appears.
    Reshuffle,
    /// The sky starts to fall.
    Starfall,
}

impl TurnKind {
    /// How long the turn lasts, in seconds (Flight ends when it is caught).
    pub fn secs(self) -> f32 {
        match self {
            TurnKind::Blackout => 30.0,
            TurnKind::Flight => 70.0,
            TurnKind::Hush => 10.0,
            TurnKind::Hunt => 4.0,
            TurnKind::Bloom => 20.0,
            TurnKind::Bleed => 4.0,
            TurnKind::Reshuffle => 4.0,
            TurnKind::Starfall => 24.0,
        }
    }
    /// The words for a turn when it is not the dream's own.
    pub fn generic(self) -> (&'static str, &'static str) {
        match self {
            TurnKind::Blackout => ("THE LIGHTS GO OUT", "keep moving; it will pass"),
            TurnKind::Flight => ("THE SHARD TAKES FRIGHT", "it runs when you come close"),
            TurnKind::Hush => ("THE DREAM HOLDS ITS BREATH", "everything stops... for now"),
            TurnKind::Hunt => ("SOMETHING NOTICED YOU", "it is coming"),
            TurnKind::Bloom => ("THE DREAM SOFTENS", "its secrets show on your map"),
            TurnKind::Bleed => ("THE SIDES BLEED", "you slip through"),
            TurnKind::Reshuffle => ("THE DOORS CHANGE", "every way out leads somewhere new"),
            TurnKind::Starfall => ("THE SKY IS FALLING", "watch for shadows"),
        }
    }
    /// A turn that hurts or helps: the HUD tints it.
    pub fn kind_word(self) -> &'static str {
        match self {
            TurnKind::Bloom => "gift",
            TurnKind::Reshuffle | TurnKind::Bleed => "shift",
            _ => "threat",
        }
    }
}

/// One planned turn.
#[derive(Clone, Debug)]
pub struct Turn {
    pub kind: TurnKind,
    pub title: String,
    pub line: String,
}

/// Each dream's own turn, its words, and its rarer second turn.
pub fn turn_of(t: Theme) -> (TurnKind, &'static str, &'static str, TurnKind) {
    use Theme::*;
    use TurnKind::*;
    match t {
        Lobby => (Reshuffle, "THE ELEVATOR CHIMES", "every floor is a different floor now", Hush),
        LiminalOffice => (Hush, "THE PRINTERS STOP", "the whole office is listening", Blackout),
        VoidPlatforms => (Starfall, "THE VOID SHEDS", "pieces of nothing fall from above", Bloom),
        Garden => (Bloom, "THE GARDEN OPENS", "every hidden thing turns toward the light", Flight),
        CursedForest => (Hunt, "THE TREES TURN THEIR HEADS", "something old is walking", Blackout),
        DrownedLibrary => (Blackout, "THE CANDLES DROWN", "read by the glow of the shelves", Flight),
        MirrorHall => (Flight, "YOUR REFLECTION TOOK IT", "the shard runs through the glass", Hush),
        MyceliumGrove => (Bloom, "THE SPORES WAKE", "the grove shows you what it hides", Hunt),
        TheTunnel => (Blackout, "THE TUNNEL LIGHTS FAIL", "only the far end glows", Hush),
        FractalCathedral => (Reshuffle, "THE NAVE REFOLDS", "its doors open onto other dreams", Starfall),
        Elfworks => (Hunt, "A FOREMAN CLOCKS IN", "it counts the workers, and you", Hush),
        MeltingClockworks => (Hush, "TIME STOPS", "every hand on every clock is still", Blackout),
        JellyfishSky => (Bloom, "THE SWARM GLOWS", "the sky lights up its secrets", Starfall),
        WhiteDissolve => (Blackout, "THE WHITE GOES GREY", "there is less of everything", Hush),
        NightmareFactory => (Hunt, "THE LINE STARTS UP", "it is making something for you", Starfall),
        SkyStairs => (Starfall, "THE UPPER STEPS FALL", "the stairs above come down", Flight),
        AfterimageFields => (Flight, "THE AFTERIMAGE MOVES", "the shard was only where it used to be", Bloom),
        SynesthesiaHall => (Hush, "THE MUSIC STOPS", "everyone is waiting for the beat", Bloom),
        WatchingWallpaper => (Hunt, "THE PATTERN STEPS OUT", "it has been watching long enough", Blackout),
        Awakening => (Bloom, "MORNING LEAKS IN", "warm light finds the hidden things", Hush),
        TheLongDescent => (Blackout, "THE LAST LAMP GOES OUT", "down is still down", Hunt),
        TidalAtrium => (Hush, "THE TIDE HOLDS", "the water stands still mid-wave", Bloom),
        GaleTerraces => (Starfall, "THE WIND THROWS STONES", "the terraces above are coming apart", Bleed),
        HallOfDoors => (Reshuffle, "THE DOORS SHUFFLE", "none of them lead where they did", Flight),
        InverseGarden => (Bleed, "THE GARDEN TURNS OVER", "you fall into its other side", Bloom),
        EndlessMall => (Blackout, "CLOSING TIME", "the shutters come down and the lights go off", Reshuffle),
        GrandmothersHouse => (Hush, "THE CLOCK IN THE HALL STOPS", "the house is holding its breath", Bloom),
        SchoolAtNight => (Hunt, "THE HALL MONITOR", "someone is checking the classrooms", Blackout),
        FrozenLake => (Hush, "THE ICE GROANS", "everything stops to listen", Starfall),
        BouncyCastle => (Flight, "THE PRIZE BOUNCES OFF", "catch it if you can", Bloom),
        MeteorDesert => (Starfall, "A SHOWER BEGINS", "the whole sky comes down", Bloom),
        AmberMuseum => (Hush, "THE EXHIBITS FREEZE", "and then they don't", Reshuffle),
        CarnivalAfterHours => (Hunt, "THE RINGMASTER RETURNS", "the show must go on", Flight),
        SunkenCity => (Blackout, "THE DEEP CURRENT", "the light from above is gone", Hunt),
        EndlessTrain => (Reshuffle, "THE TRAIN SWITCHES TRACKS", "every stop is a new stop", Hush),
        CandyWorks => (Bloom, "SUGAR RUSH", "everything sweet shows up on your map", Hunt),
        CloudKingdom => (Starfall, "HAIL", "the clouds are throwing ice", Bleed),
        Clocktower => (Hush, "THE BELL STRIKES THIRTEEN", "time stops to hear it", Hunt),
        HospitalOfEchoes => (Blackout, "THE POWER FAILS", "the emergency lights are not enough", Hunt),
        Dollhouse => (Hunt, "SOMEONE OPENS THE ROOF", "a hand is coming down", Hush),
        SnowGlobe => (Starfall, "SOMEONE SHAKES THE GLOBE", "the sky is coming down in pieces", Bloom),
        LighthouseCoast => (Blackout, "THE BEAM GOES OUT", "the coast is dark now", Bloom),
        VolcanoHeart => (Starfall, "ERUPTION", "the mountain is throwing fire", Hunt),
        Observatory => (Bleed, "THE STARS ALIGN", "you are pulled into the other sky", Reshuffle),
        HauntedBallroom => (Hush, "THE DANCERS FREEZE", "mid-step, they turn to look", Hunt),
        PaperTown => (Bloom, "THE PAGES TURN", "the town shows you its margins", Starfall),
        ImpossibleStairs => (Bleed, "THE STAIRS FOLD", "up was the other way all along", Reshuffle),
        GiantsBedroom => (Hunt, "THE GIANT STIRS", "something big turns over in its sleep", Starfall),
        RainyRooftops => (Starfall, "THE STORM BREAKS", "slates are flying off the roofs", Blackout),
        DriftingStation => (Blackout, "HULL BREACH", "the station goes dark", Bleed),
        GlowingReef => (Flight, "THE PEARL SWIMS", "the shard darts between the corals", Bloom),
        ExamHall => (Hush, "PENS DOWN", "nobody moves until the clock does", Blackout),
        WeddingCake => (Bloom, "THE CANDLES ARE LIT", "the whole cake glows", Hush),
        ClosedThemePark => (Reshuffle, "THE RIDES START UP", "every gate leads somewhere new", Hunt),
        DesertOfDoors => (Reshuffle, "THE WIND MOVES THE DOORS", "every door opens elsewhere now", Flight),
    }
}

/// A turn kind that a dream cannot use falls back to a safe one.
fn fits(kind: TurnKind, d: &Dream) -> TurnKind {
    let feature = d.theme.spec().feature;
    match kind {
        // A runaway shard needs plain ground it can be chased over.
        TurnKind::Flight
            if matches!(feature, Feature::Crumble | Feature::Dissolve | Feature::Sinking | Feature::Loop | Feature::Gates | Feature::Tide)
                || (d.pieces.is_empty() && d.size != Size::Small) =>
        {
            TurnKind::Blackout
        }
        TurnKind::Bleed if d.planes.is_empty() => TurnKind::Blackout,
        TurnKind::Reshuffle if d.exits.is_empty() => TurnKind::Bloom,
        k => k,
    }
}

/// The turns a dream will have, in order. Nightmares have none; vast dreams have two.
/// A small or medium dream now and then takes its rarer turn instead, so a dream you
/// know can still surprise you.
pub fn plan(d: &Dream) -> Vec<Turn> {
    if d.nightmare {
        return vec![];
    }
    let (main, title, line, alt) = turn_of(d.theme);
    let mut rng = Rng::new(d.seed ^ 0x7_0A2E);
    let make = |k: TurnKind, own: bool| {
        let k2 = fits(k, d);
        let (t, l) = if own && k2 == k { (title, line) } else { k2.generic() };
        let q = if own && k2 == k { format!("turn:{:?}", d.theme) } else { format!("turnkind:{k2:?}") };
        let (title, line) = crate::storyscript::turn(&q, d.depth as u32).unwrap_or((t.to_string(), l.to_string()));
        Turn { kind: k2, title, line }
    };
    // In REM the dream turns twice where it could have turned once.
    let rem = crate::sleep::strange_bonus(d.depth) > 0.0 && d.pieces.len() >= 2;
    match d.size {
        Size::Vast => vec![make(main, true), make(alt, false)],
        Size::Large if rem => vec![make(main, true), make(alt, false)],
        Size::Large => vec![make(main, true)],
        _ if rem => vec![make(main, true), make(alt, false)],
        _ => {
            if rng.chance(0.25) {
                vec![make(alt, false)]
            } else {
                vec![make(main, true)]
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dream::{generate, ALL_THEMES};

    #[test]
    fn every_dream_has_its_own_turn() {
        let mut titles = std::collections::HashSet::new();
        for t in ALL_THEMES {
            let (k, title, _, alt) = turn_of(t);
            assert_ne!(k, alt, "{t:?}: the second turn should differ");
            assert!(titles.insert(title), "{t:?}: title used twice");
        }
    }

    #[test]
    fn rem_dreams_turn_more_often() {
        let mut more = 0;
        for (i, t) in ALL_THEMES.iter().enumerate() {
            // Depth 3 opens in deep sleep and ends in REM; depth 4 opens in REM.
            let calm = plan(&generate(*t, 1, 500 + i as u64, false, false)).len();
            let rem = plan(&generate(*t, 4, 500 + i as u64, false, false)).len();
            assert!(rem >= 1);
            if rem > calm {
                more += 1;
            }
        }
        assert!(more > 0, "no dream turned more in REM");
    }

    #[test]
    fn turns_fit_their_dreams() {
        for (i, t) in ALL_THEMES.iter().enumerate() {
            for depth in [1, 4, 8] {
                let d = generate(*t, depth, 100 + i as u64 * 7 + depth as u64, false, false);
                let p = plan(&d);
                if d.nightmare {
                    assert!(p.is_empty());
                    continue;
                }
                assert!(!p.is_empty(), "{t:?}");
                for turn in &p {
                    assert_eq!(fits(turn.kind, &d), turn.kind, "{t:?}");
                }
                if d.size == Size::Vast {
                    assert_eq!(p.len(), 2);
                }
            }
        }
    }
}
