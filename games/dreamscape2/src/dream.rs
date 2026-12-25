//! Procedural dreams: themes, layouts, validation and names.
//!
//! Everything here is pure data and geometry (no GL), so every dream can be
//! generated and walked in tests.

use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// World size of one grid cell.
pub const CELL: f32 = 2.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Cell {
    Void,
    Floor,
    Wall,
}

pub type Pos = (usize, usize);

#[derive(Clone, Debug, PartialEq)]
pub struct Grid {
    pub w: usize,
    pub h: usize,
    pub cells: Vec<Cell>,
}

impl Grid {
    pub fn new(w: usize, h: usize, fill: Cell) -> Self {
        Grid { w, h, cells: vec![fill; w * h] }
    }
    pub fn idx(&self, x: usize, z: usize) -> usize {
        z * self.w + x
    }
    pub fn at(&self, x: i32, z: i32) -> Cell {
        if x < 0 || z < 0 || x >= self.w as i32 || z >= self.h as i32 {
            Cell::Void
        } else {
            self.cells[z as usize * self.w + x as usize]
        }
    }
    pub fn set(&mut self, x: usize, z: usize, c: Cell) {
        let i = self.idx(x, z);
        self.cells[i] = c;
    }
    pub fn floor(&self, x: i32, z: i32) -> bool {
        self.at(x, z) == Cell::Floor
    }
    /// Distances from `from` over floor, where a single void cell can be jumped.
    pub fn dists(&self, from: Pos) -> Vec<i32> {
        let mut d = vec![-1; self.w * self.h];
        let mut q = VecDeque::new();
        d[self.idx(from.0, from.1)] = 0;
        q.push_back(from);
        while let Some((x, z)) = q.pop_front() {
            let cur = d[self.idx(x, z)];
            for (dx, dz) in DIRS {
                let (nx, nz) = (x as i32 + dx, z as i32 + dz);
                let mut step = None;
                match self.at(nx, nz) {
                    Cell::Floor => step = Some((nx, nz, 1)),
                    Cell::Void => {
                        if self.at(nx + dx, nz + dz) == Cell::Floor {
                            step = Some((nx + dx, nz + dz, 2));
                        }
                    }
                    Cell::Wall => {}
                }
                if let Some((sx, sz, c)) = step {
                    let i = self.idx(sx as usize, sz as usize);
                    if d[i] < 0 {
                        d[i] = cur + c;
                        q.push_back((sx as usize, sz as usize));
                    }
                }
            }
        }
        d
    }
    /// A shortest walk (cells) from `a` to `b`, using the same moves as `dists`.
    pub fn path(&self, a: Pos, b: Pos) -> Option<Vec<Pos>> {
        let d = self.dists(b);
        if d[self.idx(a.0, a.1)] < 0 {
            return None;
        }
        let mut out = vec![a];
        let mut cur = a;
        while cur != b {
            let here = d[self.idx(cur.0, cur.1)];
            let mut best = None;
            for (dx, dz) in DIRS {
                let (nx, nz) = (cur.0 as i32 + dx, cur.1 as i32 + dz);
                for k in [1, 2] {
                    let (tx, tz) = (cur.0 as i32 + dx * k, cur.1 as i32 + dz * k);
                    if k == 2 && self.at(nx, nz) != Cell::Void {
                        continue;
                    }
                    if self.at(tx, tz) != Cell::Floor {
                        continue;
                    }
                    let dd = d[self.idx(tx as usize, tz as usize)];
                    if dd >= 0 && dd < here && best.map_or(true, |(_, _, bd)| dd < bd) {
                        best = Some((tx as usize, tz as usize, dd));
                    }
                }
            }
            let (x, z, _) = best?;
            cur = (x, z);
            out.push(cur);
        }
        Some(out)
    }
}

pub const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

// ---------------------------------------------------------------- themes

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Theme {
    Lobby,
    LiminalOffice,
    VoidPlatforms,
    Garden,
    CursedForest,
    DrownedLibrary,
    MirrorHall,
    MyceliumGrove,
    TheTunnel,
    FractalCathedral,
    Elfworks,
    MeltingClockworks,
    JellyfishSky,
    WhiteDissolve,
    NightmareFactory,
    SkyStairs,
    AfterimageFields,
    SynesthesiaHall,
    WatchingWallpaper,
    Awakening,
    TheLongDescent,
    TidalAtrium,
    GaleTerraces,
    HallOfDoors,
    InverseGarden,
    EndlessMall,
    GrandmothersHouse,
    SchoolAtNight,
    FrozenLake,
    BouncyCastle,
    MeteorDesert,
    AmberMuseum,
    CarnivalAfterHours,
    SunkenCity,
    EndlessTrain,
    CandyWorks,
    CloudKingdom,
    Clocktower,
    HospitalOfEchoes,
    Dollhouse,
    SnowGlobe,
    LighthouseCoast,
    VolcanoHeart,
    Observatory,
    HauntedBallroom,
    PaperTown,
    ImpossibleStairs,
    GiantsBedroom,
    RainyRooftops,
    DriftingStation,
    GlowingReef,
    ExamHall,
    WeddingCake,
    ClosedThemePark,
    DesertOfDoors,
}

pub const ALL_THEMES: [Theme; 55] = [
    Theme::Lobby,
    Theme::LiminalOffice,
    Theme::VoidPlatforms,
    Theme::Garden,
    Theme::CursedForest,
    Theme::DrownedLibrary,
    Theme::MirrorHall,
    Theme::MyceliumGrove,
    Theme::TheTunnel,
    Theme::FractalCathedral,
    Theme::Elfworks,
    Theme::MeltingClockworks,
    Theme::JellyfishSky,
    Theme::WhiteDissolve,
    Theme::NightmareFactory,
    Theme::SkyStairs,
    Theme::AfterimageFields,
    Theme::SynesthesiaHall,
    Theme::WatchingWallpaper,
    Theme::Awakening,
    Theme::TheLongDescent,
    Theme::TidalAtrium,
    Theme::GaleTerraces,
    Theme::HallOfDoors,
    Theme::InverseGarden,
    Theme::EndlessMall,
    Theme::GrandmothersHouse,
    Theme::SchoolAtNight,
    Theme::FrozenLake,
    Theme::BouncyCastle,
    Theme::MeteorDesert,
    Theme::AmberMuseum,
    Theme::CarnivalAfterHours,
    Theme::SunkenCity,
    Theme::EndlessTrain,
    Theme::CandyWorks,
    Theme::CloudKingdom,
    Theme::Clocktower,
    Theme::HospitalOfEchoes,
    Theme::Dollhouse,
    Theme::SnowGlobe,
    Theme::LighthouseCoast,
    Theme::VolcanoHeart,
    Theme::Observatory,
    Theme::HauntedBallroom,
    Theme::PaperTown,
    Theme::ImpossibleStairs,
    Theme::GiantsBedroom,
    Theme::RainyRooftops,
    Theme::DriftingStation,
    Theme::GlowingReef,
    Theme::ExamHall,
    Theme::WeddingCake,
    Theme::ClosedThemePark,
    Theme::DesertOfDoors,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LayoutKind {
    Hall,
    Maze,
    Platforms,
    Scatter,
    Corridor,
    Rings,
    Network,
    Mirrored,
    /// A square spiral winding in to the middle.
    Spiral,
    /// Switchback ledges over a void, joined by narrow bridges.
    Terraces,
    /// Rooms inside rooms, joined by doorways.
    Rooms,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum FoeKind {
    Pacer,
    Stalker,
    Mimic,
    Sentry,
    Drifter,
    Jester,
    Tooth,
    Weeper,
    Lullaby,
    Moths,
    Mask,
    Leech,
}

pub const ALL_FOES: [FoeKind; 12] = [
    FoeKind::Pacer,
    FoeKind::Stalker,
    FoeKind::Mimic,
    FoeKind::Sentry,
    FoeKind::Drifter,
    FoeKind::Jester,
    FoeKind::Tooth,
    FoeKind::Weeper,
    FoeKind::Lullaby,
    FoeKind::Moths,
    FoeKind::Mask,
    FoeKind::Leech,
];

impl FoeKind {
    /// The first depth this foe can turn up on its own.
    pub fn min_depth(self) -> u32 {
        match self {
            FoeKind::Tooth => 2,
            FoeKind::Weeper => 3,
            FoeKind::Lullaby => 5,
            FoeKind::Moths => 6,
            FoeKind::Mask => 7,
            FoeKind::Leech => 8,
            _ => 0,
        }
    }
    pub fn is_extra(self) -> bool {
        self.min_depth() > 0
    }

    pub fn name(self) -> &'static str {
        match self {
            FoeKind::Pacer => "PACER",
            FoeKind::Stalker => "STALKER",
            FoeKind::Mimic => "MIMIC",
            FoeKind::Sentry => "SENTRY",
            FoeKind::Drifter => "DRIFTER",
            FoeKind::Jester => "JESTER",
            FoeKind::Tooth => "TOOTH",
            FoeKind::Weeper => "WEEPER",
            FoeKind::Lullaby => "LULLABY",
            FoeKind::Moths => "MOTHS",
            FoeKind::Mask => "MASK",
            FoeKind::Leech => "LEECH",
        }
    }
    pub fn blurb(self) -> &'static str {
        match self {
            FoeKind::Pacer => "Walks the same line forever. Time it, or go around.",
            FoeKind::Stalker => "Only moves while you are not looking at it.",
            FoeKind::Mimic => "Walks your own footsteps, three seconds behind.",
            FoeKind::Sentry => "Sweeps a beam. Being seen wakes the pacers.",
            FoeKind::Drifter => "Swings across the gaps you have to jump.",
            FoeKind::Jester => "Harmless. Its touch throws you somewhere else.",
            FoeKind::Tooth => "A fast, short lunge out of the dark. Watch it wind up.",
            FoeKind::Weeper => "Keeps its distance and spits slow tears.",
            FoeKind::Lullaby => "Slow, big, armoured in front. Its song rings the floor.",
            FoeKind::Moths => "Four pale flyers ring you and dive one at a time.",
            FoeKind::Mask => "A shield on its face. Strike it from behind, or after it slams.",
            FoeKind::Leech => "Latches on and drains your nerve. Jump to shake it off.",
        }
    }
    pub fn hp(self) -> i32 {
        match self {
            FoeKind::Pacer => 2,
            FoeKind::Stalker => 2,
            FoeKind::Mimic => 3,
            FoeKind::Sentry => 3,
            FoeKind::Drifter => 2,
            FoeKind::Jester => 1,
            FoeKind::Tooth => 2,
            FoeKind::Weeper => 2,
            FoeKind::Lullaby => 6,
            FoeKind::Moths => 1,
            FoeKind::Mask => 3,
            FoeKind::Leech => 2,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Feature {
    None,
    /// Glowing veins along the way; you run faster on them.
    Veins,
    /// Gates across the corridor open and close in a travelling wave.
    Gates,
    /// Floor tiles sink and rise.
    Sinking,
    /// Platforms crumble a moment after you step on them.
    Crumble,
    /// Every 20 s the dream resets; only what you collected stays.
    Loop,
    /// Purple fog patches slow you down.
    Fog,
    /// Ghosts of you trail behind as you move (Afterimage Fields).
    Echoes,
    /// Eyes set in the walls turn to look at the shard.
    Watchers,
    /// The floor dissolves behind you while you move.
    Dissolve,
    /// Low gravity, always.
    Drift,
    /// A tide sweeps across the dream and slows everything in it.
    Tide,
    /// Gusts shove you sideways, toward the edge.
    Gale,
    /// Glowing pads carry you to their twin.
    Warp,
    /// The whole picture hangs upside down.
    Upside,
    /// The floor pulses on the beat; hazard on the downbeat.
    Beat,
    /// Spring pads throw you high.
    Bounce,
    /// The floor keeps your momentum.
    Ice,
    /// Walkways push you along their arrows.
    Conveyor,
    /// Deep dark; lanterns light the way and hold your place.
    Lanterns,
    /// Shadows grow under you, then something lands.
    Meteors,
    /// Honey patches where foes crawl.
    Amber,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prop {
    Pillar,
    Orb,
    Spire,
    Crystal,
    Mushroom,
    Doorway,
    Clock,
    Book,
    Hoop,
    Desk,
    Partition,
    Tree,
    Hedge,
    Machine,
    Pipe,
    Bench,
    Lamp,
    Bookshelf,
    CloudPuff,
    Moon,
    FloatingStairs,
    RingGate,
}

/// Every prop, for debug close-ups (`DREAMSCAPE_PROPS`).
pub const ALL_PROPS: [Prop; 22] = [
    Prop::Pillar, Prop::Orb, Prop::Spire, Prop::Crystal, Prop::Mushroom, Prop::Doorway, Prop::Clock, Prop::Book, Prop::Hoop, Prop::Desk, Prop::Partition,
    Prop::Tree, Prop::Hedge, Prop::Machine, Prop::Pipe, Prop::Bench, Prop::Lamp, Prop::Bookshelf, Prop::CloudPuff, Prop::Moon, Prop::FloatingStairs, Prop::RingGate,
];

#[derive(Clone, Copy, Debug)]
pub struct Mood {
    /// Breathing walls (0..1).
    pub breathe: f32,
    /// Emissive glow (0..1).
    pub glow: f32,
    /// Beat pulse per minute (0 = none).
    pub bpm: f32,
    /// Motion trails (0..0.9).
    pub trails: f32,
}

pub struct Spec {
    pub name: &'static str,
    pub blurb: &'static str,
    pub layout: LayoutKind,
    pub floor: [f32; 3],
    pub wall: [f32; 3],
    pub accent: [f32; 3],
    pub fog: [f32; 3],
    pub sky_top: [f32; 3],
    /// Texture pattern id understood by the mesh shader.
    pub pattern: i32,
    pub props: [Prop; 2],
    pub mood: Mood,
    pub foes: &'static [FoeKind],
    pub feature: Feature,
    pub nouns: &'static [&'static str],
    pub next: &'static [(Theme, u32)],
    /// Music: root note (Hz) and scale steps (semitones).
    pub root: f32,
    pub scale: &'static [i32],
    /// Is there a void under the floor (floating islands)?
    pub sky: bool,
}

const MAJ: &[i32] = &[0, 2, 4, 7, 9];
const MIN: &[i32] = &[0, 3, 5, 7, 10];
const ODD: &[i32] = &[0, 1, 5, 6, 10];
const WHOLE: &[i32] = &[0, 2, 4, 6, 8, 10];

const fn mood(breathe: f32, glow: f32, bpm: f32, trails: f32) -> Mood {
    Mood { breathe, glow, bpm, trails }
}

impl Theme {
    /// Dreams that are calm places first: few or no foes (the story lives here).
    pub fn is_gentle(self) -> bool {
        use Theme::*;
        matches!(
            self,
            Lobby | LiminalOffice | VoidPlatforms | Garden | Awakening | JellyfishSky | SkyStairs | WhiteDissolve | Elfworks | TidalAtrium | GaleTerraces | FrozenLake | BouncyCastle | GrandmothersHouse | AmberMuseum | InverseGarden | DrownedLibrary | MyceliumGrove | AfterimageFields | SynesthesiaHall | EndlessMall | HallOfDoors
        )
    }

    pub fn spec(self) -> Spec {
        use FoeKind::*;
        use LayoutKind as L;
        use Theme::*;
        match self {
            Lobby => Spec {
                name: "The Lobby",
                blurb: "Carpet, fluorescent hum, a reception desk with nobody behind it.",
                layout: L::Hall,
                floor: [0.55, 0.50, 0.62], wall: [0.72, 0.68, 0.80], accent: [1.0, 0.85, 0.5],
                fog: [0.62, 0.62, 0.82], sky_top: [0.3, 0.35, 0.6], pattern: 1,
                props: [Prop::Desk, Prop::Lamp], mood: mood(0.0, 0.2, 0.0, 0.0),
                foes: &[Pacer, Jester], feature: Feature::None,
                nouns: &["LOBBY", "RECEPTION", "ELEVATOR", "CARPET", "WAITING ROOM", "DESK", "LIFT", "HALLWAY"],
                next: &[(LiminalOffice, 3), (Garden, 3), (VoidPlatforms, 2), (MirrorHall, 2)],
                root: 196.0, scale: MAJ, sky: false,
            },
            LiminalOffice => Spec {
                name: "Liminal Office",
                blurb: "Cubicle maze under a ceiling that is not there.",
                layout: L::Maze,
                floor: [0.50, 0.55, 0.40], wall: [0.78, 0.76, 0.58], accent: [0.9, 1.0, 0.6],
                fog: [0.58, 0.60, 0.40], sky_top: [0.45, 0.48, 0.3], pattern: 2,
                props: [Prop::Partition, Prop::Desk], mood: mood(0.0, 0.1, 0.0, 0.0),
                foes: &[Stalker, Sentry], feature: Feature::None,
                nouns: &["OFFICE", "CUBICLE", "PRINTER", "STAIRWELL", "MEETING", "FILING CABINET", "BREAK ROOM", "SPREADSHEET"],
                next: &[(NightmareFactory, 1), (DrownedLibrary, 3), (Lobby, 2)],
                root: 174.6, scale: MIN, sky: false,
            },
            VoidPlatforms => Spec {
                name: "Void Platforms",
                blurb: "Islands of floor over nothing. The gaps are exactly jumpable.",
                layout: L::Platforms,
                floor: [0.40, 0.45, 0.75], wall: [0.5, 0.5, 0.8], accent: [0.6, 1.0, 1.0],
                fog: [0.12, 0.10, 0.28], sky_top: [0.05, 0.04, 0.15], pattern: 3,
                props: [Prop::Moon, Prop::Crystal], mood: mood(0.0, 0.5, 0.0, 0.1),
                foes: &[Drifter, Jester], feature: Feature::Crumble,
                nouns: &["VOID", "ISLAND", "STEPPING STONE", "EDGE", "CHASM", "LEDGE", "ABYSS", "PLATFORM"],
                next: &[(SkyStairs, 2), (JellyfishSky, 3), (Garden, 2), (MyceliumGrove, 2), (Lobby, 2)],
                root: 130.8, scale: WHOLE, sky: true,
            },
            Garden => Spec {
                name: "The Garden",
                blurb: "Hedges that rearranged themselves while you blinked.",
                layout: L::Scatter,
                floor: [0.30, 0.58, 0.35], wall: [0.16, 0.40, 0.24], accent: [1.0, 0.6, 0.8],
                fog: [0.40, 0.66, 0.52], sky_top: [0.3, 0.55, 0.65], pattern: 4,
                props: [Prop::Hedge, Prop::Bench], mood: mood(0.15, 0.2, 0.0, 0.0),
                foes: &[Pacer, Stalker], feature: Feature::Fog,
                nouns: &["GARDEN", "HEDGE", "FOUNTAIN", "ROSE", "TRELLIS", "POND", "ORCHARD", "GAZEBO"],
                next: &[(AfterimageFields, 2), (CursedForest, 3), (MyceliumGrove, 3), (Lobby, 1), (Elfworks, 1)],
                root: 220.0, scale: MAJ, sky: false,
            },
            CursedForest => Spec {
                name: "Cursed Forest",
                blurb: "Trees lean in to listen. Purple fog pools between the roots.",
                layout: L::Scatter,
                floor: [0.20, 0.26, 0.20], wall: [0.10, 0.14, 0.12], accent: [0.8, 0.4, 1.0],
                fog: [0.20, 0.10, 0.28], sky_top: [0.08, 0.04, 0.14], pattern: 5,
                props: [Prop::Tree, Prop::Spire], mood: mood(0.25, 0.3, 0.0, 0.0),
                foes: &[Stalker, Mimic, Pacer], feature: Feature::Fog,
                nouns: &["FOREST", "ROOT", "HOLLOW", "THICKET", "CLEARING", "OAK", "LANTERN", "TRAIL"],
                next: &[(DrownedLibrary, 3), (MyceliumGrove, 3), (Garden, 2)],
                root: 146.8, scale: MIN, sky: false,
            },
            DrownedLibrary => Spec {
                name: "Drowned Library",
                blurb: "Shelves to the ceiling, water to the knee, a page turning somewhere.",
                layout: L::Maze,
                floor: [0.25, 0.40, 0.45], wall: [0.35, 0.28, 0.22], accent: [1.0, 0.85, 0.4],
                fog: [0.12, 0.25, 0.30], sky_top: [0.06, 0.12, 0.18], pattern: 6,
                props: [Prop::Bookshelf, Prop::Book], mood: mood(0.1, 0.2, 0.0, 0.1),
                foes: &[Stalker, Sentry, Mimic], feature: Feature::Fog,
                nouns: &["LIBRARY", "SHELF", "CATALOGUE", "ARCHIVE", "READING ROOM", "MARGIN", "LEDGER", "INDEX"],
                next: &[(MeltingClockworks, 3), (LiminalOffice, 2), (MirrorHall, 2), (FractalCathedral, 2)],
                root: 164.8, scale: MIN, sky: false,
            },
            MirrorHall => Spec {
                name: "Mirror Hall",
                blurb: "The left half of the room is a rumour about the right.",
                layout: L::Mirrored,
                floor: [0.70, 0.75, 0.85], wall: [0.85, 0.9, 1.0], accent: [0.5, 0.9, 1.0],
                fog: [0.55, 0.62, 0.78], sky_top: [0.45, 0.55, 0.75], pattern: 7,
                props: [Prop::Pillar, Prop::Crystal], mood: mood(0.0, 0.35, 0.0, 0.2),
                foes: &[Mimic, Pacer], feature: Feature::None,
                nouns: &["MIRROR", "REFLECTION", "GLASS", "TWIN", "HALL OF MIRRORS", "SILVER", "FRAME", "ECHO"],
                next: &[(WatchingWallpaper, 2), (FractalCathedral, 3), (Lobby, 2), (Elfworks, 2)],
                root: 261.6, scale: MAJ, sky: false,
            },
            MyceliumGrove => Spec {
                name: "Mycelium Grove",
                blurb: "Clearings over the void, joined by root bridges. The veins know the way.",
                layout: L::Network,
                floor: [0.14, 0.16, 0.20], wall: [0.2, 0.3, 0.3], accent: [0.3, 1.0, 0.7],
                fog: [0.04, 0.10, 0.12], sky_top: [0.02, 0.06, 0.08], pattern: 8,
                props: [Prop::Mushroom, Prop::Orb], mood: mood(0.3, 0.8, 0.0, 0.0),
                foes: &[Stalker, Jester], feature: Feature::Veins,
                nouns: &["GROVE", "SPORE", "MYCELIUM", "TOADSTOOL", "VEIN", "COLONY", "BLOOM", "ROOT BRIDGE"],
                next: &[(TheTunnel, 3), (JellyfishSky, 2), (Elfworks, 2), (VoidPlatforms, 2)],
                root: 110.0, scale: WHOLE, sky: true,
            },
            TheTunnel => Spec {
                name: "The Tunnel",
                blurb: "One long corridor toward a white light. Gates breathe across it.",
                layout: L::Corridor,
                floor: [0.20, 0.18, 0.30], wall: [0.35, 0.28, 0.55], accent: [1.0, 1.0, 1.0],
                fog: [0.06, 0.04, 0.12], sky_top: [0.02, 0.02, 0.06], pattern: 9,
                props: [Prop::Hoop, Prop::Orb], mood: mood(0.5, 0.6, 0.0, 0.3),
                foes: &[Pacer, Sentry], feature: Feature::Gates,
                nouns: &["TUNNEL", "LIGHT", "CORRIDOR", "MEMBRANE", "THROAT", "APERTURE", "BIRTH", "RING"],
                next: &[(FractalCathedral, 3), (MeltingClockworks, 1)],
                root: 98.0, scale: ODD, sky: false,
            },
            FractalCathedral => Spec {
                name: "Fractal Cathedral",
                blurb: "A room that holds a smaller copy of itself, which holds a smaller copy.",
                layout: L::Rings,
                floor: [0.60, 0.40, 0.70], wall: [0.85, 0.55, 0.40], accent: [1.0, 0.9, 0.4],
                fog: [0.30, 0.18, 0.40], sky_top: [0.2, 0.1, 0.35], pattern: 10,
                props: [Prop::RingGate, Prop::Pillar], mood: mood(0.1, 0.5, 60.0, 0.0),
                foes: &[Sentry, Pacer], feature: Feature::None,
                nouns: &["CATHEDRAL", "NAVE", "MANDALA", "WINDOW", "ALTAR", "SPIRAL", "FRACTAL", "VAULT"],
                next: &[(Elfworks, 3), (MeltingClockworks, 2), (MirrorHall, 2)],
                root: 130.8, scale: MAJ, sky: false,
            },
            Elfworks => Spec {
                name: "Elfworks",
                blurb: "A jewelled toy workshop full of jesters. The floor tiles are not decided.",
                layout: L::Hall,
                floor: [0.20, 0.70, 0.55], wall: [0.85, 0.25, 0.55], accent: [1.0, 0.85, 0.2],
                fog: [0.20, 0.35, 0.45], sky_top: [0.25, 0.1, 0.45], pattern: 11,
                props: [Prop::Lamp, Prop::Machine], mood: mood(0.2, 0.7, 110.0, 0.1),
                foes: &[Jester, Pacer, Mimic], feature: Feature::Sinking,
                nouns: &["WORKSHOP", "JESTER", "TOY", "GEAR", "JEWEL", "BAUBLE", "AUTOMATON", "CARNIVAL"],
                next: &[(SynesthesiaHall, 2), (MeltingClockworks, 3), (VoidPlatforms, 2), (JellyfishSky, 2)],
                root: 233.1, scale: MAJ, sky: false,
            },
            MeltingClockworks => Spec {
                name: "Melting Clockworks",
                blurb: "Every twenty seconds the dream forgets where you were. Only what you hold stays.",
                layout: L::Maze,
                floor: [0.60, 0.45, 0.20], wall: [0.75, 0.55, 0.25], accent: [1.0, 0.8, 0.3],
                fog: [0.38, 0.26, 0.10], sky_top: [0.25, 0.15, 0.05], pattern: 12,
                props: [Prop::Clock, Prop::Hoop], mood: mood(0.4, 0.3, 72.0, 0.2),
                foes: &[Stalker, Sentry], feature: Feature::Loop,
                nouns: &["CLOCK", "PENDULUM", "HOUR", "GEARWORK", "TICK", "MINUTE", "SUNDIAL", "ALARM"],
                next: &[(SynesthesiaHall, 1), (JellyfishSky, 3), (Lobby, 2)],
                root: 123.5, scale: ODD, sky: false,
            },
            JellyfishSky => Spec {
                name: "Jellyfish Sky",
                blurb: "Low gravity and a deep blue sea overhead. Things with tendrils drift through.",
                layout: L::Platforms,
                floor: [0.20, 0.50, 0.80], wall: [0.3, 0.6, 0.9], accent: [0.9, 0.5, 1.0],
                fog: [0.04, 0.12, 0.30], sky_top: [0.02, 0.06, 0.2], pattern: 3,
                props: [Prop::CloudPuff, Prop::Hoop], mood: mood(0.2, 0.7, 0.0, 0.25),
                foes: &[Drifter, Jester], feature: Feature::Drift,
                nouns: &["JELLYFISH", "TIDE", "BLOOM", "CURRENT", "LANTERN", "DRIFT", "REEF", "SWELL"],
                next: &[(VoidPlatforms, 2), (TheTunnel, 2), (Garden, 2)],
                root: 146.8, scale: WHOLE, sky: true,
            },
            WhiteDissolve => Spec {
                name: "White Dissolve",
                blurb: "Almost nothing. The floor forgets you as you leave it.",
                layout: L::Hall,
                floor: [0.95, 0.95, 1.0], wall: [1.0, 1.0, 1.0], accent: [0.8, 0.9, 1.0],
                fog: [0.95, 0.95, 1.0], sky_top: [1.0, 1.0, 1.0], pattern: 0,
                props: [Prop::Orb, Prop::Orb], mood: mood(0.2, 1.0, 0.0, 0.5),
                foes: &[Jester], feature: Feature::Dissolve,
                nouns: &["NOTHING", "WHITE", "BLANK", "PAGE", "SILENCE", "HORIZON", "SNOW", "WAKING"],
                next: &[(Lobby, 1)],
                root: 261.6, scale: MAJ, sky: true,
            },
            NightmareFactory => Spec {
                name: "Nightmare Factory",
                blurb: "Pipes, presses and a shift that never ends. Something is being made.",
                layout: L::Maze,
                floor: [0.30, 0.25, 0.22], wall: [0.47, 0.24, 0.16], accent: [1.0, 0.47, 0.0],
                fog: [0.20, 0.08, 0.08], sky_top: [0.12, 0.04, 0.04], pattern: 3,
                props: [Prop::Machine, Prop::Pipe], mood: mood(0.1, 0.1, 96.0, 0.0),
                foes: &[Sentry, Sentry, Mimic, Stalker], feature: Feature::None,
                nouns: &["FACTORY", "ASSEMBLY LINE", "PRESS", "FURNACE", "BOILER", "CONVEYOR", "SHIFT", "RIVET"],
                next: &[(VoidPlatforms, 1), (LiminalOffice, 2), (Garden, 1), (CursedForest, 1), (DrownedLibrary, 1), (Elfworks, 1)],
                root: 110.0, scale: ODD, sky: false,
            },
            SkyStairs => Spec {
                name: "Sky Stairs",
                blurb: "Staircases of cloud climb in a spiral to nowhere in particular.",
                layout: L::Platforms,
                floor: [0.90, 0.92, 1.0], wall: [0.78, 0.82, 0.94], accent: [1.0, 0.78, 0.47],
                fog: [0.55, 0.70, 0.95], sky_top: [0.30, 0.50, 0.90], pattern: 8,
                props: [Prop::FloatingStairs, Prop::CloudPuff], mood: mood(0.0, 0.3, 0.0, 0.3),
                foes: &[Drifter, Drifter, Jester], feature: Feature::Drift,
                nouns: &["STAIRS", "CLOUD", "LANDING", "BALUSTRADE", "HEIGHT", "UPSTAIRS", "STEP", "SPIRAL"],
                next: &[(VoidPlatforms, 1), (MirrorHall, 2), (Garden, 1), (JellyfishSky, 1)],
                root: 261.6, scale: MAJ, sky: true,
            },
            AfterimageFields => Spec {
                name: "Afterimage Fields",
                blurb: "Pastel meadow. Everything you do is repeated a moment later, by someone else.",
                layout: L::Scatter,
                floor: [0.92, 0.84, 0.96], wall: [0.98, 0.78, 0.86], accent: [1.0, 0.59, 0.78],
                fog: [0.85, 0.80, 0.90], sky_top: [0.75, 0.70, 0.95], pattern: 8,
                props: [Prop::Orb, Prop::Mushroom], mood: mood(0.3, 0.2, 0.0, 0.9),
                foes: &[Mimic, Mimic, Mimic, Pacer], feature: Feature::Echoes,
                nouns: &["FIELD", "AFTERIMAGE", "ECHO", "MEADOW", "TRACE", "BLUR", "REPEAT", "GHOST"],
                next: &[(Garden, 2), (SynesthesiaHall, 1), (MirrorHall, 1), (JellyfishSky, 1)],
                root: 293.7, scale: WHOLE, sky: false,
            },
            SynesthesiaHall => Spec {
                name: "Synesthesia Hall",
                blurb: "You can hear the colours. The floor keeps the beat, and does not forgive.",
                layout: L::Hall,
                floor: [0.12, 0.08, 0.24], wall: [0.24, 0.12, 0.47], accent: [1.0, 0.24, 0.47],
                fog: [0.10, 0.05, 0.20], sky_top: [0.08, 0.03, 0.18], pattern: 5,
                props: [Prop::Pillar, Prop::Crystal], mood: mood(0.2, 0.6, 110.0, 0.3),
                foes: &[Sentry, Sentry, Jester], feature: Feature::Beat,
                nouns: &["HALL", "CHORD", "PULSE", "TONE", "BASS", "SPECTRUM", "BEAT", "HUM"],
                next: &[(AfterimageFields, 1), (Elfworks, 1), (LiminalOffice, 1), (MeltingClockworks, 1)],
                root: 164.8, scale: ODD, sky: false,
            },
            WatchingWallpaper => Spec {
                name: "The Watching Wallpaper",
                blurb: "Floral wallpaper. The flowers are eyes, and they follow what you want.",
                layout: L::Maze,
                floor: [0.31, 0.24, 0.20], wall: [0.67, 0.59, 0.43], accent: [1.0, 0.90, 0.78],
                fog: [0.20, 0.17, 0.12], sky_top: [0.15, 0.12, 0.08], pattern: 9,
                props: [Prop::Doorway, Prop::Bookshelf], mood: mood(0.5, 0.1, 0.0, 0.1),
                foes: &[Stalker, Stalker, Stalker, Sentry], feature: Feature::Watchers,
                nouns: &["WALLPAPER", "PARLOUR", "DOILY", "EYE", "CURTAIN", "SETTEE", "MANTEL", "GAZE"],
                next: &[(LiminalOffice, 1), (MirrorHall, 1), (MeltingClockworks, 1), (CursedForest, 1)],
                root: 207.7, scale: MIN, sky: false,
            },
            Awakening => Spec {
                name: "The Awakening",
                blurb: "Warm light on a bench. Nothing here wants anything from you.",
                layout: L::Hall,
                floor: [0.94, 0.86, 0.71], wall: [0.98, 0.92, 0.78], accent: [1.0, 0.94, 0.78],
                fog: [0.95, 0.85, 0.70], sky_top: [1.0, 0.92, 0.80], pattern: 0,
                props: [Prop::Bench, Prop::Lamp], mood: mood(0.0, 0.5, 0.0, 0.0),
                foes: &[], feature: Feature::None,
                nouns: &["MORNING", "WINDOW", "SHEET", "SUNLIGHT", "KETTLE", "ALARM", "BENCH", "WARMTH"],
                next: &[(Lobby, 1)],
                root: 261.6, scale: MAJ, sky: false,
            },
            TheLongDescent => Spec {
                name: "The Long Descent",
                blurb: "A stair that is also a corridor that is also a spiral. Down is the only direction.",
                layout: L::Spiral,
                floor: [0.45, 0.30, 0.22], wall: [0.62, 0.42, 0.30], accent: [1.0, 0.65, 0.25],
                fog: [0.28, 0.16, 0.12], sky_top: [0.15, 0.08, 0.06], pattern: 17,
                props: [Prop::Lamp, Prop::Pipe], mood: mood(0.3, 0.35, 0.0, 0.1),
                foes: &[Pacer, Sentry, Stalker], feature: Feature::None,
                nouns: &["STAIR", "LANDING", "SPIRAL", "BANISTER", "DESCENT", "COIL", "TURN", "SHAFT"],
                next: &[(TheTunnel, 2), (Lobby, 1), (DrownedLibrary, 2), (TidalAtrium, 1)],
                root: 130.8, scale: MIN, sky: false,
            },
            TidalAtrium => Spec {
                name: "The Tidal Atrium",
                blurb: "A glass hall where the sea comes in every few minutes, and goes out again, and takes your pace with it.",
                layout: L::Hall,
                floor: [0.30, 0.55, 0.62], wall: [0.55, 0.80, 0.85], accent: [0.5, 0.95, 1.0],
                fog: [0.35, 0.65, 0.75], sky_top: [0.25, 0.55, 0.70], pattern: 9,
                props: [Prop::Bench, Prop::Crystal], mood: mood(0.1, 0.4, 0.0, 0.15),
                foes: &[Drifter, Jester, Pacer], feature: Feature::Tide,
                nouns: &["ATRIUM", "TIDE", "SHORE", "FOUNTAIN", "AQUARIUM", "WAVE", "BASIN", "SALT"],
                next: &[(Garden, 2), (JellyfishSky, 2), (Lobby, 1), (InverseGarden, 1)],
                root: 174.6, scale: WHOLE, sky: false,
            },
            GaleTerraces => Spec {
                name: "Gale Terraces",
                blurb: "Ledges in a wind that keeps changing its mind. Lean into it. Do not trust the edge.",
                layout: L::Terraces,
                floor: [0.55, 0.62, 0.50], wall: [0.70, 0.78, 0.65], accent: [0.9, 1.0, 0.7],
                fog: [0.60, 0.72, 0.78], sky_top: [0.45, 0.62, 0.85], pattern: 7,
                props: [Prop::Orb, Prop::Spire], mood: mood(0.0, 0.3, 0.0, 0.2),
                foes: &[Drifter, Sentry], feature: Feature::Gale,
                nouns: &["TERRACE", "LEDGE", "GALE", "STEPPE", "BALCONY", "UPDRAFT", "CLIFF", "KITE"],
                next: &[(SkyStairs, 2), (VoidPlatforms, 2), (JellyfishSky, 1), (HallOfDoors, 1)],
                root: 220.0, scale: MAJ, sky: true,
            },
            HallOfDoors => Spec {
                name: "The Hall of Doors",
                blurb: "Rooms inside rooms. Some doors are only a way to somewhere else in the same room.",
                layout: L::Rooms,
                floor: [0.48, 0.38, 0.30], wall: [0.66, 0.52, 0.40], accent: [0.8, 0.55, 1.0],
                fog: [0.22, 0.16, 0.26], sky_top: [0.12, 0.08, 0.18], pattern: 16,
                props: [Prop::Doorway, Prop::Bookshelf], mood: mood(0.15, 0.3, 0.0, 0.0),
                foes: &[Stalker, Mimic, Pacer, Sentry], feature: Feature::Warp,
                nouns: &["DOOR", "HINGE", "THRESHOLD", "KEYHOLE", "LATCH", "ROOM", "FOYER", "VESTIBULE"],
                next: &[(LiminalOffice, 2), (MirrorHall, 2), (FractalCathedral, 1), (Lobby, 1)],
                root: 146.8, scale: ODD, sky: false,
            },
            InverseGarden => Spec {
                name: "The Inverse Garden",
                blurb: "The sky is underfoot and the roots are overhead. Your hands still know the way.",
                layout: L::Scatter,
                floor: [0.35, 0.62, 0.40], wall: [0.55, 0.80, 0.50], accent: [1.0, 0.55, 0.75],
                fog: [0.50, 0.75, 0.60], sky_top: [0.40, 0.70, 0.55], pattern: 14,
                props: [Prop::Tree, Prop::Mushroom], mood: mood(0.25, 0.45, 0.0, 0.0),
                foes: &[Jester, Moths, Pacer], feature: Feature::Upside,
                nouns: &["ROOT", "CANOPY", "BLOOM", "HEDGE", "SPROUT", "TRELLIS", "SOIL", "PETAL"],
                next: &[(Garden, 2), (MyceliumGrove, 2), (TidalAtrium, 1), (Lobby, 1)],
                root: 246.9, scale: MAJ, sky: false,
            },
            EndlessMall => Spec {
                name: "The Endless Mall",
                blurb: "Every shop is closing. The escalators never stop.",
                layout: L::Rooms,
                floor: [0.78, 0.74, 0.70], wall: [0.92, 0.86, 0.82], accent: [1.0, 0.45, 0.65],
                fog: [0.70, 0.62, 0.70], sky_top: [0.55, 0.45, 0.60], pattern: 1,
                props: [Prop::Bench, Prop::Lamp], mood: mood(0.0, 0.3, 0.0, 0.0),
                foes: &[Pacer, Sentry, Mask], feature: Feature::Conveyor,
                nouns: &["MALL", "FOOD COURT", "ESCALATOR", "STOREFRONT", "ATRIUM", "PARKING LEVEL", "FOUNTAIN", "KIOSK"],
                next: &[(ClosedThemePark, 2), (Lobby, 2), (LiminalOffice, 1), (CandyWorks, 1)],
                root: 207.7, scale: MAJ, sky: false,
            },
            GrandmothersHouse => Spec {
                name: "Grandmother's House",
                blurb: "It smells of soap and dust. Somebody keeps turning the lamps off.",
                layout: L::Rooms,
                floor: [0.45, 0.30, 0.25], wall: [0.70, 0.58, 0.42], accent: [1.0, 0.80, 0.45],
                fog: [0.12, 0.08, 0.06], sky_top: [0.05, 0.03, 0.02], pattern: 4,
                props: [Prop::Clock, Prop::Lamp], mood: mood(0.15, 0.3, 0.0, 0.0),
                foes: &[Stalker, Lullaby], feature: Feature::Lanterns,
                nouns: &["PARLOUR", "KITCHEN", "ATTIC", "STAIRCASE", "SEWING ROOM", "PANTRY", "PORCH", "CELLAR"],
                next: &[(Dollhouse, 2), (GiantsBedroom, 2), (Garden, 1), (DrownedLibrary, 1)],
                root: 174.6, scale: MIN, sky: false,
            },
            SchoolAtNight => Spec {
                name: "School at Night",
                blurb: "The bell rings for a class you never signed up for.",
                layout: L::Maze,
                floor: [0.42, 0.45, 0.50], wall: [0.55, 0.65, 0.58], accent: [1.0, 0.95, 0.4],
                fog: [0.10, 0.12, 0.18], sky_top: [0.04, 0.05, 0.10], pattern: 2,
                props: [Prop::Desk, Prop::Clock], mood: mood(0.0, 0.2, 0.0, 0.0),
                foes: &[Sentry, Stalker], feature: Feature::Gates,
                nouns: &["CLASSROOM", "LOCKER", "GYM", "HALLWAY", "CAFETERIA", "CHALKBOARD", "LAB", "PRINCIPAL'S OFFICE"],
                next: &[(ExamHall, 3), (LiminalOffice, 2), (HospitalOfEchoes, 1)],
                root: 164.8, scale: MIN, sky: false,
            },
            FrozenLake => Spec {
                name: "The Frozen Lake",
                blurb: "Clear ice over something that is still swimming.",
                layout: L::Scatter,
                floor: [0.70, 0.85, 0.95], wall: [0.85, 0.92, 1.0], accent: [0.5, 0.9, 1.0],
                fog: [0.70, 0.80, 0.90], sky_top: [0.45, 0.60, 0.80], pattern: 3,
                props: [Prop::Crystal, Prop::Tree], mood: mood(0.0, 0.3, 0.0, 0.2),
                foes: &[Drifter, Moths, Pacer], feature: Feature::Ice,
                nouns: &["LAKE", "ICE", "THAW", "SHORE", "FROST", "HOLE IN THE ICE", "PINE", "HUSH"],
                next: &[(SnowGlobe, 2), (CursedForest, 1), (TidalAtrium, 1), (LighthouseCoast, 2)],
                root: 233.1, scale: WHOLE, sky: false,
            },
            BouncyCastle => Spec {
                name: "The Bouncy Castle",
                blurb: "A party nobody remembers throwing. The floor wants you up.",
                layout: L::Hall,
                floor: [0.95, 0.45, 0.45], wall: [0.35, 0.55, 1.0], accent: [1.0, 0.95, 0.3],
                fog: [0.85, 0.70, 0.90], sky_top: [0.50, 0.70, 1.0], pattern: 4,
                props: [Prop::Orb, Prop::Hoop], mood: mood(0.4, 0.3, 120.0, 0.0),
                foes: &[Jester, Pacer], feature: Feature::Bounce,
                nouns: &["CASTLE", "TURRET", "PARTY", "BALLOON", "SLIDE", "BALL PIT", "CAKE", "RIBBON"],
                next: &[(CarnivalAfterHours, 2), (WeddingCake, 2), (GiantsBedroom, 1)],
                root: 261.6, scale: MAJ, sky: false,
            },
            MeteorDesert => Spec {
                name: "Meteor Desert",
                blurb: "Dunes under a sky that keeps dropping pieces of itself.",
                layout: L::Scatter,
                floor: [0.85, 0.65, 0.40], wall: [0.70, 0.45, 0.30], accent: [1.0, 0.55, 0.2],
                fog: [0.55, 0.30, 0.25], sky_top: [0.15, 0.05, 0.20], pattern: 6,
                props: [Prop::Spire, Prop::Crystal], mood: mood(0.0, 0.4, 0.0, 0.1),
                foes: &[Weeper, Pacer, Tooth], feature: Feature::Meteors,
                nouns: &["DUNE", "CRATER", "MIRAGE", "OASIS", "SANDS", "STARFALL", "MESA", "CARAVAN"],
                next: &[(DesertOfDoors, 3), (VolcanoHeart, 2), (Observatory, 1)],
                root: 146.8, scale: ODD, sky: false,
            },
            AmberMuseum => Spec {
                name: "The Amber Museum",
                blurb: "Everything here was caught mid-moment. Move through the honey and they slow too.",
                layout: L::Rooms,
                floor: [0.55, 0.40, 0.25], wall: [0.80, 0.70, 0.55], accent: [1.0, 0.70, 0.2],
                fog: [0.40, 0.25, 0.10], sky_top: [0.20, 0.12, 0.05], pattern: 12,
                props: [Prop::Pillar, Prop::Crystal], mood: mood(0.0, 0.5, 0.0, 0.3),
                foes: &[Stalker, Mask, Sentry], feature: Feature::Amber,
                nouns: &["GALLERY", "EXHIBIT", "VITRINE", "WING", "PLINTH", "ARCHIVE", "ROTUNDA", "FOSSIL"],
                next: &[(Clocktower, 2), (DrownedLibrary, 2), (HauntedBallroom, 1), (FractalCathedral, 1)],
                root: 196.0, scale: MIN, sky: false,
            },
            CarnivalAfterHours => Spec {
                name: "Carnival After Hours",
                blurb: "The rides still run. The barker is still smiling.",
                layout: L::Hall,
                floor: [0.30, 0.15, 0.30], wall: [0.90, 0.25, 0.30], accent: [1.0, 0.85, 0.2],
                fog: [0.18, 0.06, 0.18], sky_top: [0.06, 0.02, 0.10], pattern: 9,
                props: [Prop::Hoop, Prop::Lamp], mood: mood(0.1, 0.7, 100.0, 0.1),
                foes: &[Jester, Moths, Tooth], feature: Feature::Bounce,
                nouns: &["CARNIVAL", "FERRIS WHEEL", "TENT", "MIDWAY", "CAROUSEL", "SIDESHOW", "TICKET BOOTH", "FUNHOUSE"],
                next: &[(ClosedThemePark, 2), (HauntedBallroom, 2), (BouncyCastle, 1), (MirrorHall, 1)],
                root: 185.0, scale: ODD, sky: false,
            },
            SunkenCity => Spec {
                name: "The Sunken City",
                blurb: "Streetlights under the sea. The tide comes through on schedule.",
                layout: L::Network,
                floor: [0.20, 0.40, 0.45], wall: [0.30, 0.50, 0.55], accent: [0.4, 1.0, 0.9],
                fog: [0.04, 0.16, 0.22], sky_top: [0.02, 0.06, 0.10], pattern: 8,
                props: [Prop::Pillar, Prop::Lamp], mood: mood(0.2, 0.6, 0.0, 0.2),
                foes: &[Leech, Drifter, Weeper], feature: Feature::Tide,
                nouns: &["CITY", "PLAZA", "AVENUE", "SPIRE", "AQUEDUCT", "TEMPLE", "MARKET", "REEF"],
                next: &[(GlowingReef, 3), (TidalAtrium, 2), (LighthouseCoast, 1)],
                root: 123.5, scale: MIN, sky: true,
            },
            EndlessTrain => Spec {
                name: "The Train That Never Stops",
                blurb: "Carriage after carriage. The floor moves; the stations do not come.",
                layout: L::Corridor,
                floor: [0.35, 0.25, 0.22], wall: [0.55, 0.20, 0.18], accent: [1.0, 0.85, 0.55],
                fog: [0.20, 0.15, 0.20], sky_top: [0.10, 0.08, 0.12], pattern: 2,
                props: [Prop::Bench, Prop::Lamp], mood: mood(0.0, 0.25, 90.0, 0.3),
                foes: &[Pacer, Sentry], feature: Feature::Conveyor,
                nouns: &["CARRIAGE", "PLATFORM", "DINING CAR", "SLEEPER", "TICKET", "TUNNEL", "WHISTLE", "LUGGAGE RACK"],
                next: &[(EndlessMall, 1), (DesertOfDoors, 2), (TheTunnel, 2), (Lobby, 1)],
                root: 110.0, scale: MIN, sky: false,
            },
            CandyWorks => Spec {
                name: "The Candy Works",
                blurb: "A factory of sweets that nobody is allowed to eat.",
                layout: L::Rooms,
                floor: [1.0, 0.75, 0.85], wall: [0.55, 0.85, 0.95], accent: [1.0, 0.35, 0.55],
                fog: [0.95, 0.80, 0.90], sky_top: [0.80, 0.60, 0.85], pattern: 16,
                props: [Prop::Machine, Prop::Pipe], mood: mood(0.2, 0.4, 110.0, 0.0),
                foes: &[Jester, Tooth, Pacer], feature: Feature::Conveyor,
                nouns: &["FACTORY", "TAFFY", "VAT", "WRAPPER", "SUGAR", "LINE", "BONBON", "MIXER"],
                next: &[(NightmareFactory, 1), (Elfworks, 2), (WeddingCake, 2), (BouncyCastle, 1)],
                root: 293.7, scale: MAJ, sky: false,
            },
            CloudKingdom => Spec {
                name: "Cloud Kingdom",
                blurb: "Castles on clouds, kingdoms of weather, and nothing underneath.",
                layout: L::Platforms,
                floor: [0.95, 0.95, 1.0], wall: [0.85, 0.90, 1.0], accent: [1.0, 0.85, 0.4],
                fog: [0.70, 0.80, 1.0], sky_top: [0.35, 0.55, 0.95], pattern: 5,
                props: [Prop::CloudPuff, Prop::Spire], mood: mood(0.1, 0.4, 0.0, 0.1),
                foes: &[Moths, Drifter, Jester], feature: Feature::Drift,
                nouns: &["CLOUD", "KINGDOM", "THRONE", "BALCONY", "RAINBOW", "GATEHOUSE", "COURT", "STORM"],
                next: &[(SkyStairs, 2), (JellyfishSky, 2), (RainyRooftops, 2), (Observatory, 1)],
                root: 293.7, scale: WHOLE, sky: true,
            },
            Clocktower => Spec {
                name: "The Clocktower",
                blurb: "A spiral climb through gears. Some moments are stuck like honey.",
                layout: L::Spiral,
                floor: [0.45, 0.35, 0.28], wall: [0.70, 0.55, 0.30], accent: [1.0, 0.80, 0.3],
                fog: [0.22, 0.16, 0.12], sky_top: [0.10, 0.08, 0.06], pattern: 10,
                props: [Prop::Clock, Prop::Machine], mood: mood(0.0, 0.4, 60.0, 0.0),
                foes: &[Sentry, Lullaby, Pacer], feature: Feature::Amber,
                nouns: &["CLOCKTOWER", "GEAR", "PENDULUM", "BELFRY", "HOUR", "SPRING", "DIAL", "ESCAPEMENT"],
                next: &[(MeltingClockworks, 2), (AmberMuseum, 2), (ImpossibleStairs, 2)],
                root: 130.8, scale: MIN, sky: false,
            },
            HospitalOfEchoes => Spec {
                name: "Hospital of Echoes",
                blurb: "Long wards. Your footsteps come back as somebody else's.",
                layout: L::Corridor,
                floor: [0.70, 0.78, 0.75], wall: [0.82, 0.88, 0.86], accent: [0.4, 1.0, 0.7],
                fog: [0.50, 0.60, 0.58], sky_top: [0.30, 0.38, 0.36], pattern: 2,
                props: [Prop::Bench, Prop::Partition], mood: mood(0.1, 0.2, 0.0, 0.4),
                foes: &[Weeper, Stalker, Mimic], feature: Feature::Echoes,
                nouns: &["WARD", "CORRIDOR", "WAITING ROOM", "THEATRE", "PHARMACY", "NURSERY", "LIFT", "RECOVERY"],
                next: &[(AfterimageFields, 2), (SchoolAtNight, 1), (WhiteDissolve, 0), (LiminalOffice, 2)],
                root: 155.6, scale: MIN, sky: false,
            },
            Dollhouse => Spec {
                name: "The Dollhouse",
                blurb: "Tiny rooms, painted windows, and the dolls all turn to watch.",
                layout: L::Rooms,
                floor: [0.85, 0.65, 0.70], wall: [0.95, 0.85, 0.75], accent: [0.9, 0.3, 0.5],
                fog: [0.60, 0.45, 0.50], sky_top: [0.40, 0.30, 0.38], pattern: 18,
                props: [Prop::Desk, Prop::Lamp], mood: mood(0.0, 0.2, 0.0, 0.0),
                foes: &[Mimic, Stalker], feature: Feature::Watchers,
                nouns: &["DOLLHOUSE", "NURSERY", "PARLOUR", "TEA PARTY", "STAIRWELL", "WARDROBE", "ROOF", "PAINTED WINDOW"],
                next: &[(GrandmothersHouse, 2), (GiantsBedroom, 2), (WatchingWallpaper, 1), (MirrorHall, 1)],
                root: 277.2, scale: ODD, sky: false,
            },
            SnowGlobe => Spec {
                name: "The Snow Globe",
                blurb: "A small round winter. Somebody outside keeps shaking it.",
                layout: L::Rings,
                floor: [0.90, 0.92, 1.0], wall: [0.60, 0.75, 0.95], accent: [1.0, 0.4, 0.4],
                fog: [0.80, 0.85, 0.95], sky_top: [0.55, 0.65, 0.90], pattern: 3,
                props: [Prop::Tree, Prop::Lamp], mood: mood(0.0, 0.3, 0.0, 0.2),
                foes: &[Pacer, Moths], feature: Feature::Ice,
                nouns: &["GLOBE", "VILLAGE", "SNOWDRIFT", "CHIMNEY", "SLED", "CAROL", "SQUARE", "FIR"],
                next: &[(FrozenLake, 2), (Elfworks, 2), (WeddingCake, 1)],
                root: 311.1, scale: MAJ, sky: false,
            },
            LighthouseCoast => Spec {
                name: "Lighthouse Coast",
                blurb: "Cliffs in a dark that eats the shore. Light the lamps; they remember you.",
                layout: L::Scatter,
                floor: [0.35, 0.38, 0.30], wall: [0.45, 0.42, 0.40], accent: [1.0, 0.90, 0.5],
                fog: [0.05, 0.07, 0.10], sky_top: [0.02, 0.03, 0.06], pattern: 5,
                props: [Prop::Lamp, Prop::Spire], mood: mood(0.1, 0.3, 0.0, 0.0),
                foes: &[Weeper, Drifter, Stalker], feature: Feature::Lanterns,
                nouns: &["COAST", "CLIFF", "LIGHTHOUSE", "COVE", "HARBOUR", "BEACON", "TIDEPOOL", "SHIPWRECK"],
                next: &[(SunkenCity, 2), (FrozenLake, 1), (TidalAtrium, 2), (RainyRooftops, 1)],
                root: 138.6, scale: MIN, sky: false,
            },
            VolcanoHeart => Spec {
                name: "The Volcano Heart",
                blurb: "Stepping stones over glowing rock, and the mountain coughing fire.",
                layout: L::Platforms,
                floor: [0.30, 0.20, 0.18], wall: [0.40, 0.25, 0.20], accent: [1.0, 0.45, 0.1],
                fog: [0.35, 0.08, 0.04], sky_top: [0.15, 0.02, 0.02], pattern: 19,
                props: [Prop::Spire, Prop::Crystal], mood: mood(0.3, 0.9, 0.0, 0.2),
                foes: &[Tooth, Drifter], feature: Feature::Meteors,
                nouns: &["CALDERA", "MAGMA", "VENT", "OBSIDIAN", "ASH", "FORGE", "CRATER", "EMBER"],
                next: &[(MeteorDesert, 2), (NightmareFactory, 1), (CloudKingdom, 1)],
                root: 98.0, scale: ODD, sky: true,
            },
            Observatory => Spec {
                name: "The Observatory",
                blurb: "Domes open to a sky full of wrong constellations. Step on a star to be somewhere else.",
                layout: L::Rings,
                floor: [0.15, 0.15, 0.28], wall: [0.35, 0.35, 0.55], accent: [0.8, 0.85, 1.0],
                fog: [0.04, 0.04, 0.12], sky_top: [0.01, 0.01, 0.05], pattern: 7,
                props: [Prop::Moon, Prop::Orb], mood: mood(0.0, 0.7, 0.0, 0.2),
                foes: &[Sentry, Moths, Drifter], feature: Feature::Warp,
                nouns: &["OBSERVATORY", "DOME", "TELESCOPE", "STAR CHART", "ORRERY", "ECLIPSE", "COMET", "ZENITH"],
                next: &[(CloudKingdom, 2), (FractalCathedral, 2), (JellyfishSky, 1), (MeteorDesert, 1)],
                root: 220.0, scale: WHOLE, sky: false,
            },
            HauntedBallroom => Spec {
                name: "Haunted Ballroom",
                blurb: "The orchestra plays to nobody. The floor flashes on the downbeat.",
                layout: L::Hall,
                floor: [0.30, 0.20, 0.35], wall: [0.60, 0.50, 0.70], accent: [1.0, 0.80, 0.95],
                fog: [0.15, 0.10, 0.20], sky_top: [0.08, 0.05, 0.12], pattern: 7,
                props: [Prop::Pillar, Prop::Lamp], mood: mood(0.1, 0.5, 96.0, 0.4),
                foes: &[Mask, Mimic, Lullaby], feature: Feature::Beat,
                nouns: &["BALLROOM", "WALTZ", "CHANDELIER", "BALCONY", "MASQUERADE", "ORCHESTRA", "STAIRCASE", "GALLERY"],
                next: &[(MirrorHall, 2), (SynesthesiaHall, 2), (AmberMuseum, 1), (CarnivalAfterHours, 1)],
                root: 174.6, scale: MIN, sky: false,
            },
            PaperTown => Spec {
                name: "Paper Town",
                blurb: "A folded city. The streets tear if you stand still.",
                layout: L::Rooms,
                floor: [0.92, 0.90, 0.84], wall: [0.85, 0.82, 0.75], accent: [0.9, 0.3, 0.3],
                fog: [0.85, 0.83, 0.78], sky_top: [0.70, 0.70, 0.68], pattern: 3,
                props: [Prop::Partition, Prop::Tree], mood: mood(0.0, 0.1, 0.0, 0.0),
                foes: &[Pacer, Jester, Stalker], feature: Feature::Crumble,
                nouns: &["TOWN", "STREET", "FOLD", "ORIGAMI", "SQUARE", "CREASE", "ROOFTOP", "POSTBOX"],
                next: &[(DrownedLibrary, 2), (ImpossibleStairs, 1), (EndlessMall, 1), (Garden, 1)],
                root: 246.9, scale: MAJ, sky: false,
            },
            ImpossibleStairs => Spec {
                name: "The Impossible Stairs",
                blurb: "Every staircase goes up. Somehow you are below where you started.",
                layout: L::Terraces,
                floor: [0.75, 0.70, 0.65], wall: [0.60, 0.55, 0.52], accent: [0.6, 0.4, 1.0],
                fog: [0.40, 0.38, 0.45], sky_top: [0.25, 0.22, 0.35], pattern: 17,
                props: [Prop::FloatingStairs, Prop::Pillar], mood: mood(0.0, 0.3, 0.0, 0.2),
                foes: &[Stalker, Drifter], feature: Feature::Upside,
                nouns: &["STAIRS", "LANDING", "BANISTER", "ARCH", "LOOP", "STEP", "ATRIUM", "PARADOX"],
                next: &[(SkyStairs, 2), (Clocktower, 2), (TheLongDescent, 2)],
                root: 207.7, scale: WHOLE, sky: true,
            },
            GiantsBedroom => Spec {
                name: "The Giant's Bedroom",
                blurb: "You are small again. The toys are the size of houses and the bed bounces.",
                layout: L::Scatter,
                floor: [0.40, 0.55, 0.80], wall: [0.95, 0.80, 0.40], accent: [1.0, 0.4, 0.3],
                fog: [0.30, 0.35, 0.55], sky_top: [0.12, 0.15, 0.35], pattern: 1,
                props: [Prop::Desk, Prop::Lamp], mood: mood(0.0, 0.3, 0.0, 0.0),
                foes: &[Jester, Moths, Mimic], feature: Feature::Bounce,
                nouns: &["BEDROOM", "TOY BOX", "BLANKET FORT", "BOOKSHELF", "NIGHTLIGHT", "RUG", "MOBILE", "PILLOW"],
                next: &[(Dollhouse, 2), (BouncyCastle, 2), (GrandmothersHouse, 1)],
                root: 261.6, scale: MAJ, sky: false,
            },
            RainyRooftops => Spec {
                name: "Rainy Rooftops",
                blurb: "A city of roofs in the rain. The wind wants you over the edge.",
                layout: L::Platforms,
                floor: [0.35, 0.38, 0.45], wall: [0.45, 0.45, 0.50], accent: [1.0, 0.75, 0.3],
                fog: [0.20, 0.24, 0.32], sky_top: [0.08, 0.10, 0.16], pattern: 2,
                props: [Prop::Pipe, Prop::Lamp], mood: mood(0.0, 0.3, 0.0, 0.3),
                foes: &[Pacer, Weeper, Drifter], feature: Feature::Gale,
                nouns: &["ROOFTOP", "GUTTER", "CHIMNEY", "SKYLIGHT", "FIRE ESCAPE", "WATER TOWER", "ANTENNA", "PUDDLE"],
                next: &[(GaleTerraces, 2), (CloudKingdom, 1), (LighthouseCoast, 1), (EndlessTrain, 1)],
                root: 138.6, scale: MIN, sky: true,
            },
            DriftingStation => Spec {
                name: "The Drifting Station",
                blurb: "A space station with nobody aboard. You float between the modules.",
                layout: L::Rooms,
                floor: [0.55, 0.58, 0.62], wall: [0.80, 0.82, 0.85], accent: [0.3, 1.0, 0.6],
                fog: [0.02, 0.02, 0.06], sky_top: [0.0, 0.0, 0.03], pattern: 1,
                props: [Prop::Machine, Prop::Pipe], mood: mood(0.0, 0.5, 0.0, 0.1),
                foes: &[Sentry, Leech, Drifter], feature: Feature::Drift,
                nouns: &["MODULE", "AIRLOCK", "BRIDGE", "HANGAR", "SOLAR ARRAY", "CORRIDOR", "POD", "ORBIT"],
                next: &[(Observatory, 2), (JellyfishSky, 1), (VoidPlatforms, 2)],
                root: 116.5, scale: WHOLE, sky: false,
            },
            GlowingReef => Spec {
                name: "The Glowing Reef",
                blurb: "Coral islands joined by bright currents. Follow the light; something lives in the dark.",
                layout: L::Network,
                floor: [0.10, 0.20, 0.30], wall: [0.20, 0.40, 0.50], accent: [1.0, 0.4, 0.9],
                fog: [0.02, 0.08, 0.16], sky_top: [0.0, 0.03, 0.08], pattern: 8,
                props: [Prop::Mushroom, Prop::Orb], mood: mood(0.3, 0.9, 0.0, 0.2),
                foes: &[Leech, Moths, Jester], feature: Feature::Veins,
                nouns: &["REEF", "CORAL", "LAGOON", "ANEMONE", "CURRENT", "KELP", "GROTTO", "SHOAL"],
                next: &[(SunkenCity, 2), (MyceliumGrove, 2), (JellyfishSky, 1)],
                root: 130.8, scale: WHOLE, sky: true,
            },
            ExamHall => Spec {
                name: "The Exam Hall",
                blurb: "The test you forgot to study for. It starts again every time the bell rings.",
                layout: L::Hall,
                floor: [0.60, 0.55, 0.45], wall: [0.75, 0.72, 0.65], accent: [1.0, 0.3, 0.3],
                fog: [0.55, 0.52, 0.45], sky_top: [0.40, 0.38, 0.32], pattern: 1,
                props: [Prop::Desk, Prop::Clock], mood: mood(0.0, 0.1, 0.0, 0.0),
                foes: &[Sentry, Stalker], feature: Feature::Loop,
                nouns: &["EXAM", "DESK", "INVIGILATOR", "QUESTION", "BELL", "PENCIL", "CLOCK", "MARGIN"],
                next: &[(SchoolAtNight, 2), (LiminalOffice, 2), (MeltingClockworks, 1)],
                root: 185.0, scale: ODD, sky: false,
            },
            WeddingCake => Spec {
                name: "The Wedding Cake",
                blurb: "Tier on tier of icing. It gives way under heavy thoughts.",
                layout: L::Rings,
                floor: [1.0, 0.95, 0.90], wall: [0.95, 0.80, 0.85], accent: [1.0, 0.55, 0.7],
                fog: [0.95, 0.88, 0.90], sky_top: [0.85, 0.75, 0.85], pattern: 16,
                props: [Prop::Pillar, Prop::Orb], mood: mood(0.1, 0.3, 0.0, 0.0),
                foes: &[Jester, Pacer], feature: Feature::Crumble,
                nouns: &["CAKE", "TIER", "ICING", "VOW", "BOUQUET", "VEIL", "TOAST", "RING"],
                next: &[(HauntedBallroom, 2), (CandyWorks, 2), (Garden, 1)],
                root: 329.6, scale: MAJ, sky: false,
            },
            ClosedThemePark => Spec {
                name: "The Closed Theme Park",
                blurb: "Rides with chains across them, queues that still move, a parade with no one in it.",
                layout: L::Scatter,
                floor: [0.40, 0.40, 0.48], wall: [0.70, 0.35, 0.60], accent: [0.3, 1.0, 1.0],
                fog: [0.22, 0.18, 0.30], sky_top: [0.10, 0.06, 0.16], pattern: 9,
                props: [Prop::RingGate, Prop::Lamp], mood: mood(0.1, 0.6, 0.0, 0.1),
                foes: &[Tooth, Jester, Mask], feature: Feature::Conveyor,
                nouns: &["PARK", "ROLLER COASTER", "QUEUE", "PARADE", "LOG FLUME", "MASCOT", "GIFT SHOP", "CASTLE"],
                next: &[(CarnivalAfterHours, 2), (EndlessMall, 2), (HallOfDoors, 1)],
                root: 164.8, scale: ODD, sky: false,
            },
            DesertOfDoors => Spec {
                name: "Desert of Doors",
                blurb: "Doorframes stand alone in the sand. Some of them go somewhere.",
                layout: L::Scatter,
                floor: [0.80, 0.70, 0.50], wall: [0.50, 0.35, 0.30], accent: [0.4, 0.8, 1.0],
                fog: [0.75, 0.60, 0.45], sky_top: [0.45, 0.55, 0.80], pattern: 6,
                props: [Prop::Doorway, Prop::Spire], mood: mood(0.0, 0.3, 0.0, 0.1),
                foes: &[Mimic, Drifter, Stalker], feature: Feature::Warp,
                nouns: &["DESERT", "DOORWAY", "THRESHOLD", "DUNE", "KEYHOLE", "LINTEL", "SANDS", "HINGE"],
                next: &[(HallOfDoors, 3), (MeteorDesert, 2), (EndlessTrain, 1)],
                root: 155.6, scale: ODD, sky: false,
            },
        }
    }

    /// How this dream looks and feels.
    pub fn style(self) -> Style {
        use Style::*;
        use Theme::*;
        match self {
            Lobby | LiminalOffice | MirrorHall | WatchingWallpaper | TheTunnel | NightmareFactory | HospitalOfEchoes | SchoolAtNight | Dollhouse | ExamHall | EndlessMall | DrownedLibrary | ImpossibleStairs | DesertOfDoors | HallOfDoors | EndlessTrain => Uncanny,
            VoidPlatforms | SkyStairs | JellyfishSky | CloudKingdom | MeteorDesert | FrozenLake | Observatory | GaleTerraces | TheLongDescent | WhiteDissolve | Awakening | RainyRooftops | DriftingStation => Vast,
            BouncyCastle | CarnivalAfterHours | CandyWorks | GiantsBedroom | Elfworks | WeddingCake | SnowGlobe | ClosedThemePark | PaperTown | InverseGarden => Playful,
            GrandmothersHouse | LighthouseCoast | SunkenCity | HauntedBallroom | AmberMuseum | Clocktower | Garden | CursedForest | TidalAtrium | VolcanoHeart | GlowingReef => Spirit,
            FractalCathedral | MyceliumGrove | MeltingClockworks | SynesthesiaHall | AfterimageFields => Trippy,
        }
    }

    pub fn is_secret(self) -> bool {
        self == Theme::WhiteDissolve
    }

    /// Dreams the director owns: never picked as an exit.
    pub fn is_special(self) -> bool {
        self == Theme::Awakening || self == Theme::WhiteDissolve
    }
}

/// The next dream, chosen from the current dream's exits (never the secret one).
pub fn next_theme(cur: Theme, rng: &mut Rng) -> Theme {
    let opts: Vec<(Theme, u32)> = cur.spec().next.iter().copied().filter(|(t, w)| *w > 0 && !t.is_special()).collect();
    if opts.is_empty() {
        Theme::Lobby
    } else {
        rng.weighted(&opts)
    }
}


// ---------------------------------------------------------------- styles

/// The look of a dream: five moods that every dream borrows from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    /// Lo-fi and wrong: rooms that hang in the dark, doors to nowhere (LSD Dream Emulator, Yume Nikki).
    Uncanny,
    /// Huge, calm and bright: monoliths and ruins on islands in an open sky (Journey).
    Vast,
    /// Soft, round and loud: toy-box worlds that bounce (Psychonauts).
    Playful,
    /// Warm and a little haunted: wooden houses, roofs and lanterns (Spirited Away).
    Spirit,
    /// The first game's shifting psychedelic surfaces.
    Trippy,
}

impl Style {
    /// How much of the shifting surface pattern shows.
    pub fn pattern(self) -> f32 {
        match self {
            Style::Trippy => 1.0,
            Style::Playful => 0.6,
            Style::Uncanny => 0.5,
            Style::Spirit => 0.35,
            Style::Vast => 0.2,
        }
    }
}

// ---------------------------------------------------------------- sizes and wishes

/// How big a dream is: a glimpse, a dream, a deep dream or an odyssey.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum Size {
    Small,
    Medium,
    Large,
    Vast,
}

impl Size {
    pub fn name(self) -> &'static str {
        match self {
            Size::Small => "A GLIMPSE",
            Size::Medium => "A DREAM",
            Size::Large => "A DEEP DREAM",
            Size::Vast => "AN ODYSSEY",
        }
    }
    pub fn short(self) -> &'static str {
        match self {
            Size::Small => "small",
            Size::Medium => "medium",
            Size::Large => "large",
            Size::Vast => "vast",
        }
    }
    /// Districts across and down.
    pub fn districts(self) -> (usize, usize) {
        match self {
            Size::Small => (1, 1),
            Size::Medium => (2, 2),
            Size::Large => (3, 3),
            Size::Vast => (4, 3),
        }
    }
    pub fn n_districts(self) -> usize {
        let (c, r) = self.districts();
        c * r
    }
    /// Pieces that must be found before the shard comes loose.
    pub fn pieces(self) -> usize {
        match self {
            Size::Small => 0,
            Size::Medium => 1,
            Size::Large | Size::Vast => 2,
        }
    }
    pub fn exits(self) -> usize {
        match self {
            Size::Small => 1,
            Size::Medium => 2,
            Size::Large | Size::Vast => 3,
        }
    }
    pub fn caches(self) -> usize {
        match self {
            Size::Small => 1,
            Size::Medium => 3,
            Size::Large => 5,
            Size::Vast => 7,
        }
    }
    pub fn tokens(self) -> usize {
        match self {
            Size::Small => 3,
            Size::Medium => 5,
            Size::Large => 7,
            Size::Vast => 9,
        }
    }
    /// How much a dream of this size pays, relative to a small one.
    pub fn pay(self) -> i32 {
        match self {
            Size::Small => 1,
            Size::Medium => 2,
            Size::Large => 3,
            Size::Vast => 4,
        }
    }
    fn up(self) -> Size {
        match self {
            Size::Small => Size::Medium,
            Size::Medium => Size::Large,
            _ => Size::Vast,
        }
    }
    fn down(self) -> Size {
        match self {
            Size::Vast => Size::Large,
            Size::Large => Size::Medium,
            _ => Size::Small,
        }
    }
}

impl Theme {
    /// The size this dream usually comes in.
    pub fn home_size(self) -> Size {
        use Size::*;
        use Theme::*;
        match self {
            MirrorHall | TheTunnel | MeltingClockworks | WhiteDissolve | WatchingWallpaper | Awakening | TheLongDescent => Small,
            GrandmothersHouse | BouncyCastle | Dollhouse | SnowGlobe | GiantsBedroom | ExamHall | WeddingCake => Small,
            Lobby | VoidPlatforms | DrownedLibrary | FractalCathedral | Elfworks | SkyStairs | SynesthesiaHall | TidalAtrium | GaleTerraces | InverseGarden => Medium,
            SchoolAtNight | FrozenLake | AmberMuseum | EndlessTrain | CandyWorks | Clocktower | HospitalOfEchoes | VolcanoHeart | Observatory | HauntedBallroom | ImpossibleStairs | DriftingStation | GlowingReef => Medium,
            LiminalOffice | Garden | CursedForest | MyceliumGrove | JellyfishSky | NightmareFactory | HallOfDoors => Large,
            MeteorDesert | CarnivalAfterHours | SunkenCity | LighthouseCoast | PaperTown | RainyRooftops | DesertOfDoors => Large,
            AfterimageFields | EndlessMall | CloudKingdom | ClosedThemePark => Vast,
        }
    }

    /// The size of this dream at this depth: the first dreams stay modest, deeper ones may swell.
    pub fn size_at(self, depth: u32, seed: u64) -> Size {
        let mut s = self.home_size();
        if self.spec().feature == Feature::Loop || self.is_special() || self.home_size() == Size::Small {
            return Size::Small;
        }
        // The first act stays quick: nothing past medium until depth four, nothing vast until seven.
        if depth <= 3 && s > Size::Medium {
            s = Size::Medium;
        } else if depth <= 6 && s == Size::Vast {
            s = s.down();
        }
        let mut r = Rng::new(seed ^ 0x51_2E);
        if depth >= 8 && r.chance(0.25) {
            s = s.up();
        }
        s
    }

    /// Other layouts this dream's districts can take.
    pub fn alts(self) -> &'static [LayoutKind] {
        use LayoutKind as L;
        use Theme::*;
        match self {
            Lobby => &[L::Rooms, L::Hall],
            LiminalOffice => &[L::Rooms, L::Hall],
            VoidPlatforms => &[L::Network],
            Garden => &[L::Maze, L::Hall],
            CursedForest => &[L::Maze],
            DrownedLibrary => &[L::Rooms],
            MyceliumGrove => &[L::Platforms],
            FractalCathedral => &[L::Spiral],
            Elfworks => &[L::Rooms],
            JellyfishSky => &[L::Network],
            NightmareFactory => &[L::Rooms, L::Corridor],
            SkyStairs => &[L::Terraces],
            AfterimageFields => &[L::Hall, L::Rooms],
            SynesthesiaHall => &[L::Rings, L::Mirrored],
            TidalAtrium => &[L::Rooms],
            GaleTerraces => &[L::Platforms],
            HallOfDoors => &[L::Maze],
            InverseGarden => &[L::Maze],
            EndlessMall => &[L::Hall, L::Corridor],
            SchoolAtNight => &[L::Rooms, L::Corridor],
            FrozenLake => &[L::Hall],
            MeteorDesert => &[L::Platforms, L::Hall],
            AmberMuseum => &[L::Hall, L::Mirrored],
            CarnivalAfterHours => &[L::Network, L::Scatter],
            SunkenCity => &[L::Rooms, L::Platforms],
            EndlessTrain => &[L::Rooms],
            CandyWorks => &[L::Maze, L::Corridor],
            CloudKingdom => &[L::Network],
            Clocktower => &[L::Rings],
            HospitalOfEchoes => &[L::Rooms],
            VolcanoHeart => &[L::Network],
            Observatory => &[L::Hall, L::Spiral],
            HauntedBallroom => &[L::Mirrored, L::Rooms],
            PaperTown => &[L::Hall, L::Maze],
            ImpossibleStairs => &[L::Spiral],
            RainyRooftops => &[L::Network, L::Terraces],
            DriftingStation => &[L::Corridor],
            GlowingReef => &[L::Scatter],
            ClosedThemePark => &[L::Rooms, L::Hall],
            DesertOfDoors => &[L::Rooms],
            _ => &[],
        }
    }

    /// This dream's wish: the things it asks you to gather.
    pub fn wish(self) -> &'static str {
        use Theme::*;
        match self {
            Lobby => "ROOM KEYS",
            LiminalOffice => "LOST MEMOS",
            VoidPlatforms => "FALLEN STARS",
            Garden => "WHITE ROSES",
            CursedForest => "WILL-O-WISPS",
            DrownedLibrary => "OVERDUE BOOKS",
            MirrorHall => "SILVER SLIVERS",
            MyceliumGrove => "GLOW SPORES",
            TheTunnel => "HEARTBEATS",
            FractalCathedral => "HYMNS",
            Elfworks => "TOY PARTS",
            MeltingClockworks => "LOST MINUTES",
            JellyfishSky => "SKY JELLIES",
            WhiteDissolve => "WHITE FEATHERS",
            NightmareFactory => "SPARE TEETH",
            SkyStairs => "CLOUD STEPS",
            AfterimageFields => "AFTERGLOWS",
            SynesthesiaHall => "COLOURED NOTES",
            WatchingWallpaper => "PEELING EYES",
            Awakening => "ALARM BELLS",
            TheLongDescent => "FALLING COINS",
            TidalAtrium => "SEA GLASS",
            GaleTerraces => "KITES",
            HallOfDoors => "DOORKNOBS",
            InverseGarden => "UPSIDE SEEDS",
            EndlessMall => "LOST SHOPPING BAGS",
            GrandmothersHouse => "OLD PHOTOGRAPHS",
            SchoolAtNight => "FORGOTTEN HOMEWORK",
            FrozenLake => "FROZEN FISH",
            BouncyCastle => "BALLOONS",
            MeteorDesert => "STAR FRAGMENTS",
            AmberMuseum => "EXHIBITS",
            CarnivalAfterHours => "PRIZE TICKETS",
            SunkenCity => "PEARLS",
            EndlessTrain => "LUGGAGE TAGS",
            CandyWorks => "WRAPPED SWEETS",
            CloudKingdom => "FEATHERS",
            Clocktower => "LOOSE COGS",
            HospitalOfEchoes => "PATIENT CHARTS",
            Dollhouse => "PORCELAIN DOLLS",
            SnowGlobe => "SNOWFLAKES",
            LighthouseCoast => "MESSAGE BOTTLES",
            VolcanoHeart => "EMBERS",
            Observatory => "CONSTELLATIONS",
            HauntedBallroom => "MASQUERADE MASKS",
            PaperTown => "PAPER CRANES",
            ImpossibleStairs => "BRASS KEYS",
            GiantsBedroom => "TOY SOLDIERS",
            RainyRooftops => "UMBRELLAS",
            DriftingStation => "FUEL CELLS",
            GlowingReef => "SHELLS",
            ExamHall => "ANSWER SHEETS",
            WeddingCake => "SUGAR ROSES",
            ClosedThemePark => "RIDE TOKENS",
            DesertOfDoors => "SAND KEYS",
        }
    }
}

/// A part of an open dream with its own name and shape.
#[derive(Clone, Debug)]
pub struct District {
    pub name: String,
    pub x0: usize,
    pub z0: usize,
    pub x1: usize,
    pub z1: usize,
    /// Where you come back after being caught here (the district's dreamstone).
    pub anchor: Pos,
    pub layout: LayoutKind,
}

impl District {
    pub fn contains(&self, c: (i32, i32)) -> bool {
        c.0 >= self.x0 as i32 && c.0 < self.x1 as i32 && c.1 >= self.z0 as i32 && c.1 < self.z1 as i32
    }
}

/// A way out of the dream, and where it leads.
#[derive(Clone, Copy, Debug)]
pub struct Exit {
    pub pos: Pos,
    pub theme: Theme,
    /// What kind of dream waits behind it.
    pub door: crate::route::Door,
}

/// Next dreams for a dream's exits: mostly its own neighbours, now and then anywhere.
pub fn exit_themes(cur: Theme, n: usize, rng: &mut Rng) -> Vec<Theme> {
    let mut out: Vec<Theme> = Vec::new();
    let mut guard = 0;
    while out.len() < n && guard < 60 {
        guard += 1;
        let t = if rng.chance(0.65) {
            next_theme(cur, rng)
        } else {
            let pool: Vec<Theme> = ALL_THEMES.iter().copied().filter(|t| !t.is_special() && *t != cur).collect();
            *rng.pick(&pool)
        };
        if !out.contains(&t) || guard > 40 {
            out.push(t);
        }
    }
    out
}

// ---------------------------------------------------------------- twists

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum Twist {
    LowGravity,
    Flooded,
    Blackout,
    Swarm,
    Frozen,
    Hasty,
    Gilded,
    NightShift,
    Tiny,
    Mirrored,
    Kaleidoscope,
    Breathing,
    /// The picture turns upside down; the controls do not.
    Inverted,
    /// A ghost of you, five seconds behind, can bank the shard.
    Echo,
}

pub const ALL_TWISTS: [Twist; 14] = [
    Twist::LowGravity,
    Twist::Flooded,
    Twist::Blackout,
    Twist::Swarm,
    Twist::Frozen,
    Twist::Hasty,
    Twist::Gilded,
    Twist::NightShift,
    Twist::Tiny,
    Twist::Mirrored,
    Twist::Kaleidoscope,
    Twist::Breathing,
    Twist::Inverted,
    Twist::Echo,
];

impl Twist {
    pub fn name(self) -> &'static str {
        match self {
            Twist::LowGravity => "WEIGHTLESS",
            Twist::Flooded => "FLOODED",
            Twist::Blackout => "BLACKOUT",
            Twist::Swarm => "SWARMING",
            Twist::Frozen => "STUTTERING",
            Twist::Hasty => "HURRIED",
            Twist::Gilded => "GILDED",
            Twist::NightShift => "FLICKERING",
            Twist::Tiny => "TINY",
            Twist::Mirrored => "MIRRORED",
            Twist::Kaleidoscope => "KALEIDOSCOPE",
            Twist::Breathing => "BREATHING",
            Twist::Inverted => "UPSIDE DOWN",
            Twist::Echo => "ECHOING",
        }
    }
    pub fn blurb(self) -> &'static str {
        match self {
            Twist::LowGravity => "Half gravity. Jumps go very high.",
            Twist::Flooded => "Knee-deep water slows every step.",
            Twist::Blackout => "You see less; the shard burns brighter.",
            Twist::Swarm => "Twice the foes, but slower ones.",
            Twist::Frozen => "Foes freeze for a second every few seconds.",
            Twist::Hasty => "Reach the portal before the timer ends for bonus dust.",
            Twist::Gilded => "A sure shard and double dust. The foes are quicker.",
            Twist::NightShift => "The lights cut out for a couple of seconds, over and over.",
            Twist::Tiny => "Your eyes sink to knee height. A small dreamer in a huge dream.",
            Twist::Mirrored => "Left is right and right is left.",
            Twist::Kaleidoscope => "The frame folds into four mirrored quadrants.",
            Twist::Breathing => "The walls swell and settle.",
            Twist::Inverted => "Everything is the wrong way up. Your hands know the right way.",
            Twist::Echo => "You are five seconds ago. Your ghost can take the shard for you.",
        }
    }
}

// ---------------------------------------------------------------- the dream

#[derive(Clone, Copy, Debug)]
pub struct Spawn {
    pub kind: FoeKind,
    /// Which plane of the dream it lives on (0 is the dream itself).
    pub plane: u8,
    pub cell: Pos,
    /// Pacers and drifters: the other end of the patrol.
    pub to: Pos,
    pub phase: f32,
}

#[derive(Clone, Debug)]
pub struct Gate {
    pub cells: Vec<Pos>,
    pub phase: f32,
}

#[derive(Clone, Debug)]
pub struct Dream {
    pub theme: Theme,
    pub depth: u32,
    pub seed: u64,
    pub grid: Grid,
    pub start: Pos,
    pub portal: Pos,
    pub shard: Pos,
    pub sigils: Vec<Pos>,
    pub spawns: Vec<Spawn>,
    pub props: Vec<(Pos, Prop)>,
    pub veins: Vec<bool>,
    pub fog: Vec<bool>,
    pub gates: Vec<Gate>,
    /// Warp pads, in twin pairs.
    pub pads: Vec<(Pos, Pos)>,
    pub route: Vec<Pos>,
    pub nightmare: bool,
    pub name: String,
    pub line: String,
    pub size: Size,
    pub districts: Vec<District>,
    /// The beacon in the middle of an open dream, where the sealed shard waits.
    pub hub: Option<Pos>,
    /// Shard pieces: all of them unseal the shard.
    pub pieces: Vec<Pos>,
    /// Memory caches: open them for a surprise.
    pub caches: Vec<Pos>,
    /// The dream's wish: things to gather.
    pub tokens: Vec<Pos>,
    /// Ways out; the first is the portal.
    pub exits: Vec<Exit>,
    /// Spring pads (Bounce).
    pub springs: Vec<Pos>,
    /// Walkway direction per cell (Conveyor): 0 none, 1..=4 an index into DIRS plus one.
    pub belts: Vec<u8>,
    /// Lanterns (Lanterns).
    pub lanterns: Vec<Pos>,
    /// Other planes of an open dream: parallel sides, the sky above and the underworld below.
    /// Empty for dreams with only the one plane; otherwise plane 0 is a copy of the dream's own grid.
    pub planes: Vec<crate::planes::Plane>,
    /// Which plane each cache and wish token sits on.
    pub cache_plane: Vec<u8>,
    pub token_plane: Vec<u8>,
    /// People to talk to, and wildlife.
    pub npcs: Vec<crate::beings::NpcSpawn>,
    pub critters: Vec<crate::beings::CritterSpawn>,
    /// The lost one's keepsake: where it lies, and on which plane.
    pub keepsake: Option<(Pos, u8)>,
}

impl Dream {
    pub fn center(c: Pos) -> (f32, f32) {
        ((c.0 as f32 + 0.5) * CELL, (c.1 as f32 + 0.5) * CELL)
    }
}

const ADJ: &[&str] = &[
    "QUIET", "SECOND", "UNFINISHED", "BORROWED", "SLOW", "HOLLOW", "LATE", "FORGOTTEN", "WARM", "UNDERLIT",
    "ENDLESS", "FOLDED", "SOFT", "BACKWARDS", "SLEEPING", "PAPER", "DISTANT", "LOANED", "TENDER", "LOST",
];
const LINES: &[&str] = &[
    "your footprint is falling with you.",
    "somebody left the light on for you.",
    "the floor remembers a different you.",
    "you have been here, but never this way.",
    "the exits are all marked, none of them are true.",
    "it smells like the inside of a word.",
    "something is humming in a key you almost know.",
    "everything is lit from the wrong side.",
    "the walls agree with whatever you think.",
    "you are carrying something you can't see.",
    "the sound of it is slightly late.",
    "the distance keeps changing its mind.",
    "someone has been moving the furniture.",
    "it feels like Sunday, forever.",
    "you left the door open behind you.",
    "the quiet has a texture.",
    "nothing here is in a hurry.",
    "the shadows are working on something.",
    "a clock somewhere is counting down gently.",
    "the dream is still deciding what you are.",
];

pub fn dream_name(theme: Theme, rng: &mut Rng) -> (String, String) {
    let s = theme.spec();
    let n = *rng.pick(s.nouns);
    let n2 = *rng.pick(s.nouns);
    let adj = *rng.pick(ADJ);
    let name = match rng.below(5) {
        0 => format!("THE {n} THAT ISN'T THERE"),
        1 => format!("{adj} {n}"),
        2 => format!("{} {n} OF {n2}S", if n.starts_with(['A', 'E', 'I', 'O', 'U']) { "AN" } else { "A" }),
        3 => format!("WHERE THE {n} REMEMBERS"),
        _ => format!("THE {adj} {n}"),
    };
    (name, rng.pick(LINES).to_string())
}

// ---------------------------------------------------------------- layouts

fn odd(n: usize) -> usize {
    n | 1
}

fn border_walls(g: &mut Grid) {
    for x in 0..g.w {
        g.set(x, 0, Cell::Wall);
        g.set(x, g.h - 1, Cell::Wall);
    }
    for z in 0..g.h {
        g.set(0, z, Cell::Wall);
        g.set(g.w - 1, z, Cell::Wall);
    }
}

fn gen_hall(w: usize, h: usize, rng: &mut Rng, mirror: bool) -> Grid {
    let mut g = Grid::new(w, h, Cell::Floor);
    if mirror {
        border_walls(&mut g);
    }
    let half = if mirror { w / 2 + 1 } else { w };
    for z in 2..h - 2 {
        for x in 2..half.min(w - 2) {
            if z >= h - 5 && (x as i32 - (w / 2) as i32).abs() <= 2 {
                continue;
            }
            if rng.chance(0.07) {
                g.set(x, z, Cell::Wall);
                if mirror {
                    g.set(w - 1 - x, z, Cell::Wall);
                }
            }
        }
    }
    g
}

fn gen_maze(w: usize, h: usize, rng: &mut Rng) -> Grid {
    let (w, h) = (odd(w), odd(h));
    let mut g = Grid::new(w, h, Cell::Wall);
    let mut stack = vec![(1usize, h - 2)];
    g.set(1, h - 2, Cell::Floor);
    while let Some(&(x, z)) = stack.last() {
        let mut opts = Vec::new();
        for (dx, dz) in DIRS {
            let (nx, nz) = (x as i32 + dx * 2, z as i32 + dz * 2);
            if nx > 0 && nz > 0 && nx < w as i32 - 1 && nz < h as i32 - 1 && g.at(nx, nz) == Cell::Wall {
                opts.push((dx, dz));
            }
        }
        if opts.is_empty() {
            stack.pop();
            continue;
        }
        let (dx, dz) = opts[rng.below(opts.len())];
        g.set((x as i32 + dx) as usize, (z as i32 + dz) as usize, Cell::Floor);
        g.set((x as i32 + dx * 2) as usize, (z as i32 + dz * 2) as usize, Cell::Floor);
        stack.push(((x as i32 + dx * 2) as usize, (z as i32 + dz * 2) as usize));
    }
    // Loops, so a stalker is never the only way through.
    for z in 1..h - 1 {
        for x in 1..w - 1 {
            if g.at(x as i32, z as i32) == Cell::Wall && rng.chance(0.10) {
                let horiz = g.floor(x as i32 - 1, z as i32) && g.floor(x as i32 + 1, z as i32);
                let vert = g.floor(x as i32, z as i32 - 1) && g.floor(x as i32, z as i32 + 1);
                if horiz != vert {
                    g.set(x, z, Cell::Floor);
                }
            }
        }
    }
    // Wider halls: knock out a few pillars so it isn't all single file.
    g
}

fn gen_scatter(w: usize, h: usize, rng: &mut Rng) -> Grid {
    // Clumps of growth on open ground, never in straight lines.
    let mut g = Grid::new(w, h, Cell::Floor);
    for _ in 0..(w * h / 70) {
        let (cx, cz) = (2.0 + rng.f() * (w - 4) as f32, 2.0 + rng.f() * (h - 7) as f32);
        let r = 0.6 + rng.f() * 1.3;
        for z in 0..h {
            for x in 0..w {
                let (dx, dz) = (x as f32 + 0.5 - cx, z as f32 + 0.5 - cz);
                if dx * dx + dz * dz * 1.4 < r * r {
                    g.set(x, z, Cell::Wall);
                }
            }
        }
    }
    g
}

/// Cut a grid down to a wobbly island: everything outside a noisy loop falls away into the void.
/// `k` is how far the loop reaches (about 1 = touching the sides); `wob` how much it wanders.
fn blob_mask(g: &mut Grid, k: f32, wob: f32, rng: &mut Rng) {
    let (cx, cz) = (g.w as f32 * 0.5, g.h as f32 * 0.5);
    let base = 0.5 * g.w.min(g.h) as f32 * k;
    let ph: Vec<f32> = (0..4).map(|_| rng.f() * 6.283).collect();
    let amp: Vec<f32> = (0..4).map(|_| (0.4 + rng.f() * 0.6) * wob).collect();
    for z in 0..g.h {
        for x in 0..g.w {
            let (dx, dz) = (x as f32 + 0.5 - cx, (z as f32 + 0.5 - cz) * g.w as f32 / g.h as f32);
            let a = dz.atan2(dx);
            let r = base * (1.0 + amp[0] * (2.0 * a + ph[0]).sin() + amp[1] * (3.0 * a + ph[1]).sin() + amp[2] * (5.0 * a + ph[2]).sin() * 0.6 + amp[3] * (7.0 * a + ph[3]).sin() * 0.3);
            if (dx * dx + dz * dz).sqrt() > r {
                g.set(x, z, Cell::Void);
            }
        }
    }
}

fn gen_corridor(w: usize, bands: usize, rng: &mut Rng) -> Grid {
    let h = bands * 4 + 1;
    let mut g = Grid::new(w, h, Cell::Wall);
    for k in 0..bands {
        let z0 = 1 + 4 * k;
        for z in z0..z0 + 3 {
            for x in 1..w - 1 {
                g.set(x, z, Cell::Floor);
            }
        }
        if k + 1 < bands {
            let wallz = z0 + 3;
            let left = k % 2 == 0;
            for x in 0..3 {
                let xx = if left { 1 + x } else { w - 4 + x };
                g.set(xx, wallz, Cell::Floor);
            }
        }
    }
    let _ = rng;
    g
}

fn gen_rings(rings: usize, rng: &mut Rng, void: bool) -> Grid {
    let n = 6 * rings + 5;
    let barrier = if void { Cell::Void } else { Cell::Wall };
    let mut g = Grid::new(n, n, barrier);
    for z in 0..n {
        for x in 0..n {
            let cheb = x.min(z).min(n - 1 - x).min(n - 1 - z);
            if cheb >= 3 * rings + 1 {
                g.set(x, z, Cell::Floor);
            } else if cheb % 3 != 0 {
                g.set(x, z, Cell::Floor);
            }
        }
    }
    border_walls(&mut g);
    for k in 1..rings + 1 {
        let side = (k + rng.below(2)) % 4;
        let off = 3 * k;
        let m = n / 2;
        let (x, z) = match side {
            0 => (m, off),
            1 => (n - 1 - off, m),
            2 => (m, n - 1 - off),
            _ => (off, m),
        };
        g.set(x, z, Cell::Floor);
    }
    g
}

/// A square spiral corridor, three cells wide, one wall between the arms.
fn gen_spiral(n: usize) -> (Grid, Pos) {
    let mut g = Grid::new(n, n, Cell::Wall);
    let carve = |g: &mut Grid, cx: i32, cz: i32| {
        for dz in -1..=1 {
            for dx in -1..=1 {
                let (x, z) = (cx + dx, cz + dz);
                if x > 0 && z > 0 && (x as usize) < g.w - 1 && (z as usize) < g.h - 1 {
                    g.set(x as usize, z as usize, Cell::Floor);
                }
            }
        }
    };
    let (mut x, mut z) = (2i32, n as i32 - 3);
    let start = (x as usize, z as usize);
    let dirs = [(1i32, 0i32), (0, -1), (-1, 0), (0, 1)];
    let l0 = n as i32 - 5;
    carve(&mut g, x, z);
    let mut i = 0usize;
    loop {
        let len = l0 - 4 * ((i.max(1) as i32 - 1) / 2);
        if len < 2 {
            break;
        }
        let dd = dirs[i % 4];
        for _ in 0..len {
            x += dd.0;
            z += dd.1;
            carve(&mut g, x, z);
        }
        i += 1;
    }
    (g, start)
}

/// Ledges of floor over a void, each joined to the next by a narrow bridge at alternating ends.
fn gen_terraces(w: usize, bands: usize, rng: &mut Rng) -> (Grid, Pos) {
    let h = bands * 5 + 1;
    let mut g = Grid::new(w, h, Cell::Void);
    for k in 0..bands {
        let z0 = 1 + 5 * k;
        for z in z0..z0 + 3 {
            for x in 1..w - 1 {
                g.set(x, z, Cell::Floor);
            }
        }
        // A few columns of void in a ledge, so it is not a plain road.
        for _ in 0..(w / 9) {
            let x = 4 + rng.below(w - 8);
            g.set(x, z0 + 1 - rng.below(2) * 0, Cell::Void);
            if rng.chance(0.4) {
                g.set(x + 1, z0 + 1, Cell::Void);
            }
        }
        if k + 1 < bands {
            let left = k % 2 == 0;
            let bx = if left { 2 } else { w - 4 };
            for z in z0 + 3..z0 + 5 {
                for x in bx..bx + 2 {
                    g.set(x, z, Cell::Floor);
                }
            }
        }
    }
    // The ledge edges stay solid enough to start on.
    let start = (2, h - 3);
    (g, start)
}

/// Rooms in rooms: split the hall again and again, carve a room in each piece, join neighbours.
fn gen_rooms(w: usize, h: usize, rng: &mut Rng) -> Grid {
    let mut g = Grid::new(w, h, Cell::Wall);
    let mut rooms: Vec<(usize, usize)> = Vec::new();
    fn split(g: &mut Grid, x0: usize, z0: usize, x1: usize, z1: usize, rng: &mut Rng, rooms: &mut Vec<(usize, usize)>) {
        let (sw, sh) = (x1 - x0, z1 - z0);
        if sw < 11 && sh < 11 || sw < 7 || sh < 7 {
            for z in z0 + 1..z1 - 1 {
                for x in x0 + 1..x1 - 1 {
                    g.set(x, z, Cell::Floor);
                }
            }
            rooms.push(((x0 + x1) / 2, (z0 + z1) / 2));
            return;
        }
        if sw >= sh {
            let cut = x0 + 5 + rng.below(sw - 9);
            split(g, x0, z0, cut + 1, z1, rng, rooms);
            split(g, cut, z0, x1, z1, rng, rooms);
        } else {
            let cut = z0 + 5 + rng.below(sh - 9);
            split(g, x0, z0, x1, cut + 1, rng, rooms);
            split(g, x0, cut, x1, z1, rng, rooms);
        }
    }
    split(&mut g, 0, 0, w, h, rng, &mut rooms);
    // Doorways: an L-shaped passage between rooms that follow each other.
    for pair in rooms.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let (mut x, mut z) = (a.0 as i32, a.1 as i32);
        while x != b.0 as i32 {
            x += (b.0 as i32 - x).signum();
            if g.at(x, z) == Cell::Wall {
                g.set(x as usize, z as usize, Cell::Floor);
            }
        }
        while z != b.1 as i32 {
            z += (b.1 as i32 - z).signum();
            if g.at(x, z) == Cell::Wall {
                g.set(x as usize, z as usize, Cell::Floor);
            }
        }
    }
    // A few extra doors so it loops.
    for _ in 0..rooms.len() / 3 {
        let a = rooms[rng.below(rooms.len())];
        let b = rooms[rng.below(rooms.len())];
        let (mut x, mut z) = (a.0 as i32, a.1 as i32);
        while z != b.1 as i32 {
            z += (b.1 as i32 - z).signum();
            if g.at(x, z) == Cell::Wall {
                g.set(x as usize, z as usize, Cell::Floor);
            }
        }
        while x != b.0 as i32 {
            x += (b.0 as i32 - x).signum();
            if g.at(x, z) == Cell::Wall {
                g.set(x as usize, z as usize, Cell::Floor);
            }
        }
    }
    border_walls(&mut g);
    g
}

fn gen_islands(cols: usize, rows: usize, bridge: bool, rng: &mut Rng) -> (Grid, Pos) {
    let s = if bridge { 6 } else { 4 };
    let (w, h) = (cols * s + 2, rows * s + 2);
    let mut g = Grid::new(w, h, Cell::Void);
    let node = |c: usize, r: usize| (1 + c * s + 1, 1 + r * s + 1);
    // Random self-avoiding-ish walk from the bottom row to the top row.
    let mut cur = (rng.below(cols), rows - 1);
    let start_node = cur;
    let mut keep = vec![cur];
    let mut edges = Vec::new();
    let mut visited = vec![cur];
    let mut guard = 0;
    while cur.1 > 0 && guard < 200 {
        guard += 1;
        let mut opts = vec![(cur.0, cur.1 - 1), (cur.0, cur.1 - 1)];
        if cur.0 > 0 {
            opts.push((cur.0 - 1, cur.1));
        }
        if cur.0 + 1 < cols {
            opts.push((cur.0 + 1, cur.1));
        }
        let nx = opts[rng.below(opts.len())];
        if visited.contains(&nx) {
            continue;
        }
        edges.push((cur, nx));
        visited.push(nx);
        keep.push(nx);
        cur = nx;
    }
    // A couple of side islands hanging off the route.
    for _ in 0..(cols + rows) / 2 {
        let base = *rng.pick(&keep);
        let dirs = [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)];
        let (dx, dz) = dirs[rng.below(4)];
        let (nx, nz) = (base.0 as i32 + dx, base.1 as i32 + dz);
        if nx >= 0 && nz >= 0 && (nx as usize) < cols && (nz as usize) < rows && !keep.contains(&(nx as usize, nz as usize)) {
            keep.push((nx as usize, nz as usize));
            edges.push((base, (nx as usize, nz as usize)));
        }
    }
    for &(c, r) in &keep {
        let (cx, cz) = node(c, r);
        for dz in 0..3 {
            for dx in 0..3 {
                g.set(cx + dx - 1, cz + dz - 1, Cell::Floor);
            }
        }
    }
    if bridge {
        for (a, b) in &edges {
            let (ax, az) = node(a.0, a.1);
            let (bx, bz) = node(b.0, b.1);
            let (mut x, mut z) = (ax as i32, az as i32);
            while (x, z) != (bx as i32, bz as i32) {
                x += (bx as i32 - x).signum();
                z += (bz as i32 - z).signum();
                if g.at(x, z) == Cell::Void {
                    g.set(x as usize, z as usize, Cell::Floor);
                }
            }
        }
    }
    let sn = node(start_node.0, start_node.1);
    (g, (sn.0, sn.1))
}

fn make_grid(theme: Theme, depth: u32, rng: &mut Rng) -> (Grid, Option<Pos>) {
    let spec = theme.spec();
    let grow = (depth as usize / 2).min(7);
    let n = 17 + grow * 2;
    match spec.layout {
        LayoutKind::Hall => {
            let mut g = gen_hall(n, n, rng, false);
            blob_mask(&mut g, 0.98, 0.15, rng);
            (g, None)
        }
        LayoutKind::Mirrored => (gen_hall(odd(n), n, rng, true), None),
        LayoutKind::Maze => (gen_maze(odd(n), odd(n), rng), None),
        LayoutKind::Scatter => {
            let mut g = gen_scatter(n, n, rng);
            blob_mask(&mut g, 0.98, 0.18, rng);
            (g, None)
        }
        LayoutKind::Corridor => (gen_corridor(n + 6, 3 + grow / 2, rng), None),
        LayoutKind::Rings => (gen_rings(2 + grow / 3, rng, false), None),
        LayoutKind::Spiral => {
            let (g, s) = gen_spiral(odd(25 + grow * 2));
            (g, Some(s))
        }
        LayoutKind::Terraces => {
            let (g, s) = gen_terraces(31 + grow * 2, 4 + grow / 3, rng);
            (g, Some(s))
        }
        LayoutKind::Rooms => (gen_rooms(odd(27 + grow * 2), odd(27 + grow * 2), rng), None),
        LayoutKind::Platforms => {
            let (g, s) = gen_islands(3 + grow / 3, 3 + grow / 3, false, rng);
            (g, Some(s))
        }
        LayoutKind::Network => {
            let (g, s) = gen_islands(3 + grow / 4, 3 + grow / 4, true, rng);
            (g, Some(s))
        }
    }
}

/// Floor cells with room around them (for patrols).
/// A theme's own foes, now and then something stranger once the depth allows.
fn pick_foe_kind(own: &[FoeKind], depth: u32, theme: Theme, rng: &mut Rng, spawns: &[Spawn]) -> FoeKind {
    if theme != Theme::Lobby && rng.chance(0.28) {
        let have = |k: FoeKind| spawns.iter().filter(|s| s.kind == k).count();
        let pool: Vec<FoeKind> = ALL_FOES
            .iter()
            .copied()
            .filter(|k| k.is_extra() && depth >= k.min_depth())
            .filter(|k| !(matches!(k, FoeKind::Lullaby | FoeKind::Moths) && have(*k) >= 1))
            .filter(|k| !(*k == FoeKind::Weeper && have(*k) >= 2) && !(*k == FoeKind::Tooth && have(*k) >= 3) && !(*k == FoeKind::Mask && have(*k) >= 2) && !(*k == FoeKind::Leech && have(*k) >= 2))
            .collect();
        if !pool.is_empty() {
            return *rng.pick(&pool);
        }
    }
    *rng.pick(own)
}

pub(crate) fn open_cell(g: &Grid, c: Pos) -> bool {
    let mut n = 0;
    for dz in -2i32..=2 {
        for dx in -2i32..=2 {
            if g.floor(c.0 as i32 + dx, c.1 as i32 + dz) {
                n += 1;
            }
        }
    }
    n >= 20
}

pub fn generate(theme: Theme, depth: u32, seed: u64, swarm: bool, nightmare: bool) -> Dream {
    let mut attempt = 0u64;
    loop {
        let mut rng = Rng::new(seed.wrapping_add(attempt.wrapping_mul(7919)));
        let d = if nightmare { build_nightmare(theme, depth, seed, &mut rng) } else { build(theme, depth, seed, swarm, &mut rng) };
        if let Some(mut d) = d {
            d.cache_plane = vec![0; d.caches.len()];
            d.token_plane = vec![0; d.tokens.len()];
            crate::planes::add_planes(&mut d, &mut rng);
            crate::beings::add_beings(&mut d, &mut rng);
            return d;
        }
        attempt += 1;
        if attempt > 40 {
            // Fall back to an empty hall; it always works.
            let mut rng = Rng::new(seed);
            return build_nightmare(Theme::Lobby, depth, seed, &mut rng).expect("fallback hall");
        }
    }
}

fn pick_start(g: &Grid, hint: Option<Pos>) -> Option<Pos> {
    if let Some(s) = hint {
        return Some(s);
    }
    let (x, z) = (g.w / 2, g.h - 2);
    for dz in 0..4i32 {
        for dx in 0..6i32 {
            for sx in [-1, 1] {
                let (cx, cz) = (x as i32 + dx * sx, z as i32 - dz);
                if g.floor(cx, cz) {
                    return Some((cx as usize, cz as usize));
                }
            }
        }
    }
    // Anywhere low in the dream will do.
    for z in (0..g.h as i32).rev() {
        for x in 0..g.w as i32 {
            if g.floor(x, z) {
                return Some((x as usize, z as usize));
            }
        }
    }
    None
}

/// One district's ground, at most `d` cells square.
fn district_grid(kind: LayoutKind, d: usize, rng: &mut Rng) -> Grid {
    match kind {
        LayoutKind::Hall => gen_hall(d, d, rng, false),
        LayoutKind::Mirrored => gen_hall(d, d, rng, true),
        LayoutKind::Maze => gen_maze(d, d, rng),
        LayoutKind::Scatter => gen_scatter(d, d, rng),
        LayoutKind::Corridor => gen_corridor(d, (d - 1) / 4, rng),
        LayoutKind::Rings => gen_rings(((d - 5) / 6).max(1), rng, false),
        LayoutKind::Spiral => gen_spiral(d).0,
        LayoutKind::Terraces => gen_terraces(d, (d - 1) / 5, rng).0,
        LayoutKind::Rooms => gen_rooms(d, d, rng),
        LayoutKind::Platforms => gen_islands((d - 2) / 4, (d - 2) / 4, false, rng).0,
        LayoutKind::Network => gen_islands((d - 2) / 6, (d - 2) / 6, true, rng).0,
    }
}

/// Cells of one district's side.
const DISTRICT: usize = 23;

/// Carve a curving road from `a` to `b`: a bent line, about `wide` cells across.
pub(crate) fn carve_curve(g: &mut Grid, a: Pos, b: Pos, wide: usize, rng: &mut Rng) {
    let (ax, az, bx, bz) = (a.0 as f32 + 0.5, a.1 as f32 + 0.5, b.0 as f32 + 0.5, b.1 as f32 + 0.5);
    let (mx, mz) = ((ax + bx) * 0.5, (az + bz) * 0.5);
    let (dx, dz) = (bx - ax, bz - az);
    let len = (dx * dx + dz * dz).sqrt().max(1.0);
    let bend = (rng.f() - 0.5) * 0.6 * len;
    let (cx, cz) = (mx - dz / len * bend, mz + dx / len * bend);
    let steps = (len * 3.0) as usize + 2;
    let r = wide as f32 * 0.5 + 0.25;
    for k in 0..=steps {
        let t = k as f32 / steps as f32;
        let (u, v) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t));
        let (x, z) = (u * ax + v * cx + t * t * bx, u * az + v * cz + t * t * bz);
        let rr = r + 0.35 * (t * 9.0).sin().abs();
        let ri = rr.ceil() as i32;
        for oz in -ri..=ri {
            for ox in -ri..=ri {
                let (px, pz) = (x.floor() as i32 + ox, z.floor() as i32 + oz);
                let (ddx, ddz) = (px as f32 + 0.5 - x, pz as f32 + 0.5 - z);
                if ddx * ddx + ddz * ddz <= rr * rr && px > 0 && pz > 0 && (px as usize) < g.w - 1 && (pz as usize) < g.h - 1 {
                    g.set(px as usize, pz as usize, Cell::Floor);
                }
            }
        }
    }
}

/// Carve an L-shaped road from `a` to `b`, `wide` cells wide.
#[allow(dead_code)]
fn carve_road(g: &mut Grid, a: Pos, b: Pos, wide: usize, x_first: bool) {
    let mut put = |g: &mut Grid, x: i32, z: i32| {
        for k in 0..wide as i32 {
            for (px, pz) in [(x + k, z), (x, z + k)] {
                if px > 0 && pz > 0 && (px as usize) < g.w - 1 && (pz as usize) < g.h - 1 {
                    g.set(px as usize, pz as usize, Cell::Floor);
                }
            }
        }
    };
    let (mut x, mut z) = (a.0 as i32, a.1 as i32);
    put(g, x, z);
    if x_first {
        while x != b.0 as i32 {
            x += (b.0 as i32 - x).signum();
            put(g, x, z);
        }
    }
    while z != b.1 as i32 {
        z += (b.1 as i32 - z).signum();
        put(g, x, z);
    }
    while x != b.0 as i32 {
        x += (b.0 as i32 - x).signum();
        put(g, x, z);
    }
}

fn district_name(theme: Theme, used: &mut Vec<&'static str>, rng: &mut Rng) -> String {
    let s = theme.spec();
    let mut n = *rng.pick(s.nouns);
    for _ in 0..8 {
        if !used.contains(&n) {
            break;
        }
        n = *rng.pick(s.nouns);
    }
    used.push(n);
    let adj = *rng.pick(ADJ);
    match rng.below(3) {
        0 => format!("THE {adj} {n}"),
        1 => format!("{n} OF THE {adj}"),
        _ => format!("THE {n}"),
    }
}

/// An open dream: districts around a hub, joined by roads and rings.
fn make_world(theme: Theme, size: Size, rng: &mut Rng) -> (Grid, Pos, Vec<District>, Pos) {
    let spec = theme.spec();
    let (cols, rows) = size.districts();
    let d = DISTRICT;
    // Every district is its own island: void between them, crossed by bridges.
    let gap = 4;
    let (w, h) = (cols * d + (cols - 1) * gap + 2, rows * d + (rows - 1) * gap + 2);
    let bg = Cell::Void;
    let mut g = Grid::new(w, h, bg);
    let mut districts = Vec::new();
    let mut used = Vec::new();
    let alts = theme.alts();
    for r in 0..rows {
        for c in 0..cols {
            let i = r * cols + c;
            let kind = if alts.is_empty() || i % 3 == 0 || rng.chance(0.35) { spec.layout } else { *rng.pick(alts) };
            let mut sub = district_grid(kind, d, rng);
            let (k, wob) = match kind {
                LayoutKind::Hall | LayoutKind::Scatter | LayoutKind::Rooms => (0.98, 0.16),
                LayoutKind::Platforms | LayoutKind::Network | LayoutKind::Mirrored => (1.2, 0.1),
                _ => (1.22, 0.12),
            };
            blob_mask(&mut sub, k, wob, rng);
            let (x0, z0) = (1 + c * (d + gap), 1 + r * (d + gap));
            let (ox, oz) = (x0 + (d - sub.w.min(d)) / 2, z0 + (d - sub.h.min(d)) / 2);
            for sz in 0..sub.h.min(d) {
                for sx in 0..sub.w.min(d) {
                    let cell = sub.cells[sub.idx(sx, sz)];
                    // Walls in a sky dream are only kept inside the district's own shape.
                    g.set(ox + sx, oz + sz, cell);
                }
            }
            // The district's dreamstone: the floor nearest its middle.
            let (mx, mz) = (x0 + d / 2, z0 + d / 2);
            let mut best: Option<(Pos, i32)> = None;
            for z in z0..z0 + d {
                for x in x0..x0 + d {
                    if g.floor(x as i32, z as i32) {
                        let dd = (x as i32 - mx as i32).pow(2) + (z as i32 - mz as i32).pow(2);
                        if best.map_or(true, |(_, b)| dd < b) {
                            best = Some(((x, z), dd));
                        }
                    }
                }
            }
            let anchor = match best {
                Some((p, _)) => p,
                None => {
                    for z in mz - 1..=mz + 1 {
                        for x in mx - 1..=mx + 1 {
                            g.set(x, z, Cell::Floor);
                        }
                    }
                    (mx, mz)
                }
            };
            districts.push(District { name: district_name(theme, &mut used, rng), x0, z0, x1: x0 + d, z1: z0 + d, anchor, layout: kind });
        }
    }
    // The hub: a round plaza in the middle with the beacon.
    let hub = (w / 2, h / 2);
    for z in hub.1 - 4..=hub.1 + 4 {
        for x in hub.0 - 4..=hub.0 + 4 {
            let (dx, dz) = (x as i32 - hub.0 as i32, z as i32 - hub.1 as i32);
            if dx * dx + dz * dz <= 13 {
                g.set(x, z, Cell::Floor);
            }
        }
    }
    let wide = if spec.sky { 1 } else { 2 };
    // Spokes from every district to the hub, and rings between neighbours, so there is never one way only.
    for dd in districts.iter() {
        carve_curve(&mut g, dd.anchor, hub, wide, rng);
    }
    for r in 0..rows {
        for c in 0..cols {
            let i = r * cols + c;
            if c + 1 < cols && rng.chance(0.65) {
                carve_curve(&mut g, districts[i].anchor, districts[i + 1].anchor, wide, rng);
            }
            if r + 1 < rows && rng.chance(0.65) {
                carve_curve(&mut g, districts[i].anchor, districts[i + cols].anchor, wide, rng);
            }
        }
    }
    let start = districts[(rows - 1) * cols].anchor;
    // Drop what cannot be reached.
    let dist = g.dists(start);
    for i in 0..g.cells.len() {
        if g.cells[i] == Cell::Floor && dist[i] < 0 {
            g.cells[i] = bg;
        }
    }
    (g, start, districts, hub)
}

/// Spread `n` cells over `cands`, preferring the first ones, at least `gap` apart from each other and from `taken`.
pub(crate) fn spread(cands: &[Pos], n: usize, gap: i32, taken: &mut Vec<Pos>) -> Vec<Pos> {
    let far = |a: Pos, b: Pos| (a.0 as i32 - b.0 as i32).abs() + (a.1 as i32 - b.1 as i32).abs();
    let mut out = Vec::new();
    for g in [gap, gap / 2, 2] {
        for &c in cands {
            if out.len() >= n {
                return out;
            }
            if taken.iter().all(|t| far(*t, c) >= g) {
                taken.push(c);
                out.push(c);
            }
        }
    }
    out
}

pub(crate) fn shuffle<T>(v: &mut [T], rng: &mut Rng) {
    for i in (1..v.len()).rev() {
        let j = rng.below(i + 1);
        v.swap(i, j);
    }
}

fn build(theme: Theme, depth: u32, seed: u64, swarm: bool, rng: &mut Rng) -> Option<Dream> {
    let spec = theme.spec();
    let size = theme.size_at(depth, seed);
    let mut districts = Vec::new();
    let mut hub = None;
    let (mut grid, mut start) = if size == Size::Small {
        let (grid, hint) = make_grid(theme, depth, rng);
        let mut start = if spec.layout == LayoutKind::Maze { (1, grid.h - 2) } else { pick_start(&grid, hint)? };
        if spec.layout == LayoutKind::Corridor {
            start = (2, grid.h - 3);
        }
        if spec.layout == LayoutKind::Rings {
            start = (grid.w / 2, grid.h - 2);
        }
        (grid, start)
    } else {
        let (g, s, ds, hb) = make_world(theme, size, rng);
        districts = ds;
        hub = Some(hb);
        (g, s)
    };
    if !grid.floor(start.0 as i32, start.1 as i32) {
        // Any floor will do.
        start = pick_start(&grid, None)?;
    }
    let dist = grid.dists(start);
    let max = *dist.iter().max()?;
    if max < 12 {
        return None;
    }
    let reach: Vec<(Pos, i32)> = (0..grid.cells.len()).filter(|&i| dist[i] >= 0).map(|i| ((i % grid.w, i / grid.w), dist[i])).collect();
    let mut taken: Vec<Pos> = vec![start];
    let far_from = |a: Pos, b: Pos| (a.0 as i32 - b.0 as i32).abs() + (a.1 as i32 - b.1 as i32).abs();

    let (shard, pieces, exits_at) = if let Some(hb) = hub {
        // The shard waits, sealed, at the beacon. Its pieces lie in far districts; the exits in others.
        let shard = hb;
        taken.push(shard);
        let mut order: Vec<usize> = (0..districts.len()).filter(|&i| !districts[i].contains((start.0 as i32, start.1 as i32))).collect();
        order.sort_by_key(|&i| -dist[grid.idx(districts[i].anchor.0, districts[i].anchor.1)]);
        let in_d = |i: usize| -> Vec<(Pos, i32)> {
            let dd = &districts[i];
            reach.iter().copied().filter(|(p, _)| dd.contains((p.0 as i32, p.1 as i32))).collect()
        };
        // Exits: the farthest districts, at their farthest cells.
        let mut exits_at = Vec::new();
        for &i in order.iter().take(size.exits()) {
            let mut cells = in_d(i);
            cells.sort_by_key(|(p, d)| (-*d, p.1, p.0));
            let c: Vec<Pos> = cells.iter().map(|c| c.0).collect();
            exits_at.extend(spread(&c, 1, 8, &mut taken));
        }
        // Pieces: the districts the exits did not take first, then any other, deep inside each.
        let mut pieces = Vec::new();
        let mut porder: Vec<usize> = order.iter().copied().skip(size.exits()).collect();
        porder.extend(order.iter().copied().take(size.exits()));
        for &i in porder.iter().take(size.pieces()) {
            let dd = &districts[i];
            let local = grid.dists(dd.anchor);
            let mut cells = in_d(i);
            cells.sort_by_key(|(p, _)| -local[grid.idx(p.0, p.1)]);
            let top: Vec<Pos> = cells.iter().take(12).map(|c| c.0).collect();
            let mut top = top;
            shuffle(&mut top, rng);
            pieces.extend(spread(&top, 1, 6, &mut taken));
        }
        (shard, pieces, exits_at)
    } else {
        // A glimpse: the portal at the far end, the shard somewhere well off to the side.
        let portal = reach.iter().max_by_key(|(p, d)| (*d, p.1, p.0))?.0;
        let cells: Vec<Pos> = reach.iter().filter(|(p, d)| *d as f32 >= max as f32 * 0.5 && *d as f32 <= max as f32 * 0.85 && *p != portal && *p != start).map(|c| c.0).collect();
        if cells.is_empty() {
            return None;
        }
        let shard = cells[rng.below(cells.len())];
        taken.push(portal);
        taken.push(shard);
        (shard, vec![], vec![portal])
    };
    if exits_at.is_empty() {
        return None;
    }
    let portal = exits_at[0];
    let route = grid.path(start, portal)?;
    let _ = grid.path(start, shard)?;
    let themes = exit_themes(theme, exits_at.len(), rng);
    let exits: Vec<Exit> = exits_at.iter().zip(themes).map(|(p, t)| Exit { pos: *p, theme: t, door: Default::default() }).collect();

    // Veins follow the route, and spurs to the shard and every piece.
    let mut veins = vec![false; grid.w * grid.h];
    if spec.feature == Feature::Veins {
        let mut ways = vec![route.clone(), grid.path(start, shard)?];
        for p in &pieces {
            if let Some(w) = grid.path(start, *p) {
                ways.push(w);
            }
        }
        for way in ways {
            for (x, z) in way {
                veins[grid.idx(x, z)] = true;
            }
        }
    }
    let scale = size.n_districts();
    // Fog (or amber) patches.
    let mut fog = vec![false; grid.w * grid.h];
    if matches!(spec.feature, Feature::Fog | Feature::Amber) {
        let r2 = if spec.feature == Feature::Amber { 3 } else { 5 };
        for _ in 0..6 * scale {
            let (cx, cz) = (rng.below(grid.w) as i32, rng.below(grid.h) as i32);
            for dz in -2i32..=2 {
                for dx in -2i32..=2 {
                    if dx * dx + dz * dz <= r2 && grid.floor(cx + dx, cz + dz) {
                        let (px, pz) = ((cx + dx) as usize, (cz + dz) as usize);
                        if (px, pz) != start && (px, pz) != portal && (px, pz) != shard {
                            fog[grid.idx(px, pz)] = true;
                        }
                    }
                }
            }
        }
    }
    // Gates: across the corridor's bands, or across the narrow places of an open dream.
    let mut gates = Vec::new();
    if spec.feature == Feature::Gates {
        if size == Size::Small && spec.layout == LayoutKind::Corridor {
            let bands = (grid.h - 1) / 4;
            for k in 0..bands {
                let z0 = 1 + 4 * k;
                let mut x = 8;
                while x < grid.w - 8 {
                    gates.push(Gate { cells: (z0..z0 + 3).map(|z| (x, z)).collect(), phase: x as f32 * 0.5 + k as f32 });
                    x += 7;
                }
            }
        } else {
            let mut cands: Vec<Pos> = reach
                .iter()
                .map(|c| c.0)
                .filter(|&(x, z)| {
                    let (x, z) = (x as i32, z as i32);
                    let lr = grid.at(x - 1, z) == Cell::Wall && grid.at(x + 1, z) == Cell::Wall;
                    let ud = grid.at(x, z - 1) == Cell::Wall && grid.at(x, z + 1) == Cell::Wall;
                    lr != ud
                })
                .collect();
            shuffle(&mut cands, rng);
            let mut tk = taken.clone();
            for c in spread(&cands, 5 * scale, 6, &mut tk) {
                gates.push(Gate { cells: vec![c], phase: (c.0 + c.1) as f32 * 0.7 });
            }
        }
    }
    // Warp pads: a shortcut and a way back, and one more pair per district beyond the first.
    let mut pads: Vec<(Pos, Pos)> = Vec::new();
    if spec.feature == Feature::Warp {
        let at = |frac: f32, rng: &mut Rng, used: &[Pos]| -> Option<Pos> {
            let want = (max as f32 * frac) as i32;
            let opts: Vec<Pos> = reach
                .iter()
                .filter(|(_, d)| (*d - want).abs() <= 2)
                .map(|c| c.0)
                .filter(|p| *p != start && *p != portal && *p != shard && open_cell(&grid, *p) && used.iter().all(|u| far_from(*u, *p) > 4))
                .collect();
            if opts.is_empty() { None } else { Some(opts[rng.below(opts.len())]) }
        };
        let mut used = taken.clone();
        let mut pairs = vec![(0.25f32, 0.7f32), (0.55, 0.12)];
        for k in 1..scale.min(4) {
            pairs.push((0.15 + 0.2 * k as f32 % 0.8, 0.9 - 0.2 * k as f32 % 0.8));
        }
        for (a, b) in pairs {
            if let (Some(pa), Some(pb)) = (at(a, rng, &used), at(b, rng, &used)) {
                used.push(pa);
                used.push(pb);
                pads.push((pa, pb));
            }
        }
    }
    // Foes: more of them in a bigger dream, but never crowding the start.
    let per = if spec.foes.is_empty() { 0 } else { (1 + depth as usize / 2).min(9) };
    let old_want = (per * if size == Size::Small { 1 } else { scale.div_ceil(2) + 1 }).min(26);
    // The game is about what the dreams hold, not what hunts you in them: gentle
    // dreams are nearly foe-free, the rest keep a handful. Nightmares carry the tension.
    let want = if per == 0 {
        0
    } else if theme.is_gentle() {
        (depth as usize / 6).min(2)
    } else {
        ((old_want as f32 * 0.35).round() as usize).clamp(1, 9)
    } * if swarm { 2 } else { 1 };
    let mut spawns = Vec::new();
    for p in pieces.iter().chain(exits_at.iter()).chain(districts.iter().map(|d| &d.anchor)).chain(hub.iter()) {
        if !taken.contains(p) {
            taken.push(*p);
        }
    }
    let mut tries = 0;
    while spawns.len() < want && tries < 400 * scale {
        tries += 1;
        let kind = pick_foe_kind(spec.foes, depth, theme, rng, &spawns);
        let c = (1 + rng.below(grid.w - 2), 1 + rng.below(grid.h - 2));
        if !grid.floor(c.0 as i32, c.1 as i32) || taken.iter().any(|t| far_from(*t, c) < 5) {
            continue;
        }
        if dist[grid.idx(c.0, c.1)] < 8 {
            continue;
        }
        let mut to = c;
        match kind {
            FoeKind::Pacer => {
                if !open_cell(&grid, c) {
                    continue;
                }
                let dirs = [(1i32, 0i32), (0, 1)];
                let (dx, dz) = dirs[rng.below(2)];
                let len = 3 + rng.below(3) as i32;
                let t = (c.0 as i32 + dx * len, c.1 as i32 + dz * len);
                let ok = (0..=len).all(|k| grid.floor(c.0 as i32 + dx * k, c.1 as i32 + dz * k) && open_cell(&grid, ((c.0 as i32 + dx * k) as usize, (c.1 as i32 + dz * k) as usize)));
                if !ok {
                    continue;
                }
                to = (t.0 as usize, t.1 as usize);
            }
            FoeKind::Drifter => {
                // A void cell next to a floor cell: it swings across the gap.
                let mut found = None;
                for (dx, dz) in DIRS {
                    let (gx, gz) = (c.0 as i32 + dx, c.1 as i32 + dz);
                    if grid.at(gx, gz) == Cell::Void && grid.floor(gx + dx, gz + dz) {
                        found = Some((gx, gz, dx, dz));
                        break;
                    }
                }
                let Some((gx, gz, dx, dz)) = found else { continue };
                let (px, pz) = (dz.abs(), dx.abs());
                let a = (gx - px * 2, gz - pz * 2);
                let b = (gx + px * 2, gz + pz * 2);
                if a.0 < 0 || a.1 < 0 || b.0 < 0 || b.1 < 0 || grid.at(a.0, a.1) == Cell::Wall || grid.at(b.0, b.1) == Cell::Wall {
                    continue;
                }
                spawns.push(Spawn { kind, plane: 0, cell: (a.0 as usize, a.1 as usize), to: (b.0 as usize, b.1 as usize), phase: rng.f() * 6.28 });
                taken.push((gx as usize, gz as usize));
                continue;
            }
            k if k.is_extra() => {
                if !open_cell(&grid, c) || spec.layout == LayoutKind::Platforms && matches!(k, FoeKind::Lullaby | FoeKind::Mask) {
                    continue;
                }
            }
            _ => {}
        }
        taken.push(c);
        spawns.push(Spawn { kind, plane: 0, cell: c, to, phase: rng.f() * 6.28 });
    }
    // Props.
    let mut props = Vec::new();
    for _ in 0..(grid.w * grid.h / 30) {
        let c = (rng.below(grid.w), rng.below(grid.h));
        let ok = match spec.layout {
            LayoutKind::Hall | LayoutKind::Mirrored | LayoutKind::Scatter => grid.floor(c.0 as i32, c.1 as i32) && !taken.iter().any(|t| far_from(*t, c) < 3) && rng.chance(0.4),
            _ => grid.at(c.0 as i32, c.1 as i32) == Cell::Wall && rng.chance(0.25),
        };
        if ok {
            props.push((c, spec.props[rng.below(2)]));
        }
    }
    // Memory caches like dead ends and corners: the places you only find by looking.
    let floor_n = |p: Pos| DIRS.iter().filter(|(dx, dz)| grid.floor(p.0 as i32 + dx, p.1 as i32 + dz)).count();
    let mut cands: Vec<(Pos, i32)> = reach.iter().copied().filter(|(p, d)| *d >= 8 && !taken.contains(p)).collect();
    shuffle(&mut cands, rng);
    cands.sort_by_key(|(p, _)| floor_n(*p));
    let cc: Vec<Pos> = cands.iter().map(|c| c.0).collect();
    let caches = spread(&cc, size.caches(), if size == Size::Small { 6 } else { 9 }, &mut taken);
    // Wish tokens: some in every district.
    let mut tokens = Vec::new();
    let n_tok = size.tokens();
    if districts.is_empty() {
        let mut c: Vec<Pos> = reach.iter().filter(|(_, d)| *d >= 4).map(|c| c.0).collect();
        shuffle(&mut c, rng);
        tokens = spread(&c, n_tok, 5, &mut taken);
    } else {
        let mut k = 0;
        let mut order: Vec<usize> = (0..districts.len()).collect();
        shuffle(&mut order, rng);
        while tokens.len() < n_tok && k < n_tok * 3 {
            let dd = &districts[order[k % order.len()]];
            let mut c: Vec<Pos> = reach.iter().filter(|(p, d)| *d >= 4 && dd.contains((p.0 as i32, p.1 as i32))).map(|c| c.0).collect();
            shuffle(&mut c, rng);
            tokens.extend(spread(&c, 1, 5, &mut taken));
            k += 1;
        }
    }
    // Spring pads, walkways and lanterns.
    let mut springs = Vec::new();
    if spec.feature == Feature::Bounce {
        let mut c: Vec<Pos> = reach.iter().filter(|(p, d)| *d >= 3 && open_cell(&grid, *p)).map(|c| c.0).collect();
        shuffle(&mut c, rng);
        let mut tk = taken.clone();
        springs = spread(&c, 5 * scale, 5, &mut tk);
    }
    let mut belts = vec![0u8; grid.w * grid.h];
    if spec.feature == Feature::Conveyor {
        // Runs of walkway along the route and elsewhere.
        let mut runs = 0;
        let mut guard = 0;
        while runs < 6 * scale && guard < 400 * scale {
            guard += 1;
            let (p, _) = reach[rng.below(reach.len())];
            let di = rng.below(4);
            let (dx, dz) = DIRS[di];
            let mut cells = vec![];
            let (mut x, mut z) = (p.0 as i32, p.1 as i32);
            while grid.floor(x, z) && cells.len() < 9 {
                cells.push((x as usize, z as usize));
                x += dx;
                z += dz;
            }
            if cells.len() < 4 || cells.iter().any(|c| belts[grid.idx(c.0, c.1)] != 0 || *c == start) {
                continue;
            }
            for c in cells {
                belts[grid.idx(c.0, c.1)] = di as u8 + 1;
            }
            runs += 1;
        }
    }
    let mut lanterns = Vec::new();
    if spec.feature == Feature::Lanterns {
        let mut c: Vec<Pos> = districts.iter().map(|d| d.anchor).collect();
        let mut more: Vec<Pos> = reach.iter().filter(|(p, d)| *d >= 6 && open_cell(&grid, *p)).map(|c| c.0).collect();
        shuffle(&mut more, rng);
        c.extend(more);
        let mut tk = vec![start, portal, shard];
        lanterns = spread(&c, 4 + 3 * scale, 7, &mut tk);
    }
    let (name, line) = dream_name(theme, rng);
    for p in [start, portal, shard] {
        grid.set(p.0, p.1, Cell::Floor);
    }
    Some(Dream {
        theme, depth, seed, grid, start, portal, shard, sigils: vec![], spawns, props, veins, fog, gates, pads, route, nightmare: false, name, line,
        size, districts, hub, pieces, caches, tokens, exits, springs, belts, lanterns, planes: vec![], cache_plane: vec![], token_plane: vec![], npcs: vec![], critters: vec![], keepsake: None,
    })
}

fn build_nightmare(theme: Theme, depth: u32, seed: u64, rng: &mut Rng) -> Option<Dream> {
    let n = 19;
    let mut grid = Grid::new(n, n, Cell::Floor);
    border_walls(&mut grid);
    // A few pillars to run around.
    for (x, z) in [(6, 6), (12, 6), (6, 12), (12, 12), (9, 9)] {
        grid.set(x, z, Cell::Wall);
    }
    let start = (9, 16);
    let portal = (9, 2);
    let sigils = vec![(2, 2), (16, 2), (9, 9 + 3)];
    let spec = theme.spec();
    let veins = vec![false; n * n];
    Some(Dream {
        theme, depth, seed, grid, start, portal, shard: (9, 4), sigils, spawns: vec![],
        props: vec![((1, 9), spec.props[0]), ((17, 9), spec.props[0])],
        veins, fog: vec![false; n * n], gates: vec![], pads: vec![], route: vec![start, portal], nightmare: true,
        name: "THE HUNTER'S ROOM".into(), line: "something that knows your name is waiting.".into(),
        size: Size::Small, districts: vec![], hub: None, pieces: vec![], caches: vec![], tokens: vec![],
        exits: vec![Exit { pos: portal, theme: next_theme(theme, rng), door: Default::default() }], springs: vec![], belts: vec![0; n * n], lanterns: vec![], planes: vec![], cache_plane: vec![], token_plane: vec![], npcs: vec![], critters: vec![], keepsake: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_every_depth_is_solvable() {
        for t in ALL_THEMES {
            for depth in [1, 4, 8, 14, 22] {
                for seed in 0..6u64 {
                    let d = generate(t, depth, seed * 977 + depth as u64, seed % 2 == 0, false);
                    let g = &d.grid;
                    let dist = g.dists(d.start);
                    assert!(dist[g.idx(d.portal.0, d.portal.1)] > 0, "{t:?} d{depth} s{seed}: portal unreachable");
                    assert!(dist[g.idx(d.shard.0, d.shard.1)] > 0, "{t:?} d{depth} s{seed}: shard unreachable");
                    assert!(g.floor(d.start.0 as i32, d.start.1 as i32));
                    assert!(!d.name.is_empty());
                    for s in d.spawns.iter().filter(|s| s.plane == 0) {
                        assert!(g.at(s.cell.0 as i32, s.cell.1 as i32) != Cell::Wall, "{t:?} foe in wall");
                    }
                    // Things on the other planes are checked by the planes tests.
                    let home_caches = d.caches.iter().enumerate().filter(|(i, _)| d.cache_plane[*i] == 0).map(|c| c.1);
                    let home_tokens = d.tokens.iter().enumerate().filter(|(i, _)| d.token_plane[*i] == 0).map(|c| c.1);
                    for p in d.pieces.iter().chain(home_caches).chain(home_tokens).chain(d.exits.iter().map(|e| &e.pos)).chain(d.lanterns.iter()) {
                        assert!(dist[g.idx(p.0, p.1)] >= 0, "{t:?} d{depth} s{seed}: something unreachable at {p:?}");
                    }
                    assert_eq!(d.pieces.len(), d.size.pieces(), "{t:?} d{depth} s{seed}: pieces");
                    assert!(!d.exits.is_empty() && d.exits[0].pos == d.portal);
                    assert!(d.tokens.len() >= d.size.tokens() - 1, "{t:?} d{depth} s{seed}: tokens {}", d.tokens.len());
                }
            }
        }
    }

    #[test]
    fn every_size_can_be_built() {
        for t in ALL_THEMES {
            for size in [Size::Medium, Size::Large, Size::Vast] {
                let mut rng = Rng::new(7);
                let (g, start, ds, hub) = make_world(t, size, &mut rng);
                assert_eq!(ds.len(), size.n_districts());
                let dist = g.dists(start);
                assert!(dist[g.idx(hub.0, hub.1)] >= 0, "{t:?} {size:?}: hub unreachable");
                for d in &ds {
                    assert!(dist[g.idx(d.anchor.0, d.anchor.1)] >= 0, "{t:?} {size:?}: district {} unreachable", d.name);
                }
            }
        }
    }

    #[test]
    fn same_seed_same_dream() {
        let a = generate(Theme::Garden, 5, 42, false, false);
        let b = generate(Theme::Garden, 5, 42, false, false);
        assert_eq!(a.grid.cells, b.grid.cells);
        assert_eq!(a.portal, b.portal);
        assert_eq!(a.name, b.name);
    }

    #[test]
    fn nightmare_is_solvable() {
        let d = generate(Theme::Lobby, 5, 1, false, true);
        let dist = d.grid.dists(d.start);
        for s in d.sigils.iter().chain([&d.portal]) {
            assert!(dist[d.grid.idx(s.0, s.1)] >= 0);
        }
    }

    #[test]
    fn exits_never_lead_to_the_secret_dream() {
        let mut rng = Rng::new(3);
        for t in ALL_THEMES {
            for _ in 0..30 {
                assert!(!next_theme(t, &mut rng).is_secret());
            }
        }
    }

    #[test]
    fn path_follows_dists() {
        let d = generate(Theme::VoidPlatforms, 6, 9, false, false);
        let p = d.grid.path(d.start, d.portal).unwrap();
        assert_eq!(*p.first().unwrap(), d.start);
        assert_eq!(*p.last().unwrap(), d.portal);
    }
}
