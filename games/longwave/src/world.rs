//! The place: Skerrow Head and Mast Nine. A triangular lattice mast on a moor,
//! climbed by holds. Everything here is data plus a static mesh build; the
//! simulation reads `holds`, `decks` and `zones`, the scene draws `bands`.

use std::f32::consts::{FRAC_PI_2, TAU};

use dust_engine::glam::{Quat, Vec2, Vec3};

use crate::prims::{tone, Hue, Prims, Tone};

/// Leg circumradius and face apothem of the triangular mast.
pub const R_LEG: f32 = 1.6;
pub const APO: f32 = 0.8;
pub const HALF_FACE: f32 = 1.386;
pub const TOP: f32 = 300.0;
pub const SPIRE: f32 = 338.0;
/// Landing heights: 0 is the moor, 1..=6 are the decks, 7 is the Crown.
pub const LANDINGS: [f32; 8] = [0.0, 40.0, 84.0, 128.0, 172.0, 216.0, 258.0, 300.0];
pub const LANDING_NAMES: [&str; 8] = ["THE FOOT", "FIRST LANDING", "THE STAYS", "THE ROT", "FEEDER GALLERY", "THE WHITEOUT", "THE SPARK GAP", "THE CROWN"];
pub const BAND: f32 = 12.0;
pub const MOOR_R: f32 = 170.0;
pub const LANYARD: f32 = 3.2;
pub const REACH: f32 = 1.55;

pub fn rad(deg: f32) -> f32 {
    deg.to_radians()
}
pub fn dir(a: f32) -> Vec3 {
    Vec3::new(a.cos(), 0.0, a.sin())
}
pub fn leg_angle(i: usize) -> f32 {
    rad(90.0 + 120.0 * i as f32)
}
pub fn face_angle(f: usize) -> f32 {
    rad([150.0, 270.0, 30.0][f % 3])
}
pub fn face_n(f: usize) -> Vec3 {
    dir(face_angle(f))
}
pub fn face_t(f: usize) -> Vec3 {
    dir(face_angle(f) + FRAC_PI_2)
}
/// A point on face `f`: `u` along it, height `y`, `off` out from the plane.
pub fn face_point(f: usize, u: f32, y: f32, off: f32) -> Vec3 {
    face_n(f) * (APO + off) + face_t(f) * u + Vec3::Y * y
}
/// Leg radius at height `y` (the spire tapers).
pub fn leg_r(y: f32) -> f32 {
    if y <= TOP {
        R_LEG
    } else {
        R_LEG * (1.0 - 0.72 * ((y - TOP) / (SPIRE - TOP)).min(1.0))
    }
}
pub fn leg_point(i: usize, y: f32, off: f32) -> Vec3 {
    dir(leg_angle(i)) * (leg_r(y) + off) + Vec3::Y * y
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Rung,
    Brace,
    Leg,
    Insul,
    Anchor,
    Rope,
    Rim,
}

#[derive(Clone, Copy, Debug)]
pub struct Hold {
    pub pos: Vec3,
    /// Outward normal: where the body hangs relative to the hold.
    pub n: Vec3,
    pub kind: Kind,
    /// Rusted: snaps if you hang on it.
    pub loose: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ZoneKind {
    Cage,
    Ladder,
    Lattice,
    Under,
    Rope,
    Static,
    Spiral,
}

impl ZoneKind {
    /// How much of your weight the feet carry.
    pub fn footing(self) -> f32 {
        match self {
            ZoneKind::Cage => 1.0,
            ZoneKind::Ladder => 0.85,
            ZoneKind::Lattice => 0.6,
            ZoneKind::Under => 0.0,
            ZoneKind::Rope => 0.55,
            ZoneKind::Static => 0.8,
            ZoneKind::Spiral => 0.75,
        }
    }
    pub fn wind(self) -> f32 {
        match self {
            ZoneKind::Cage => 0.45,
            ZoneKind::Under => 1.2,
            ZoneKind::Rope => 1.3,
            _ => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Zone {
    pub y0: f32,
    pub y1: f32,
    pub kind: ZoneKind,
    pub face: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Deck {
    pub y: f32,
    pub r_in: f32,
    pub r_out: f32,
    pub landing: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IKind {
    /// Repair fixture `n` (0 breaker .. 6 spark gap).
    Task(u8),
    Tape(u8),
    Log(u8),
    Key,
    Heater,
}

#[derive(Clone, Copy, Debug)]
pub struct Interact {
    pub pos: Vec3,
    pub radius: f32,
    pub kind: IKind,
}

#[derive(Clone, Copy, Debug)]
pub struct Shelter {
    pub min: Vec3,
    pub max: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub min: Vec2,
    pub max: Vec2,
}

pub struct World {
    pub holds: Vec<Hold>,
    pub zones: Vec<Zone>,
    pub decks: Vec<Deck>,
    pub interacts: Vec<Interact>,
    pub shelters: Vec<Shelter>,
    pub blocks: Vec<Block>,
    /// Static geometry in 12 m height bands (band 0 also holds the moor props).
    pub bands: Vec<Prims>,
    pub wires: Prims,
    /// Where the player starts (inside the hut) and the hut door.
    pub start: Vec3,
    pub tape_total: u8,
}

pub fn hash(a: f32, b: f32) -> f32 {
    ((a * 12.9898 + b * 78.233).sin() * 43758.5453).fract().abs()
}

const STEEL: Tone = tone(Hue::Cold, 3);
const STEEL_D: Tone = tone(Hue::Cold, 2);
const RUST: Tone = tone(Hue::Warm, 2);
const PAINT_R: Tone = tone(Hue::Red, 3);
const PAINT_W: Tone = tone(Hue::Cold, 4);
const DECK: Tone = tone(Hue::Cold, 3);
const YELLOW: Tone = tone(Hue::Yellow, 4);
const CONCRETE: Tone = tone(Hue::Cold, 2);
const WOOD: Tone = tone(Hue::Warm, 2);

fn shade(t: Tone, _k: f32) -> Tone {
    t
}

struct B {
    bands: Vec<Prims>,
}

impl B {
    fn at(&mut self, y: f32) -> &mut Prims {
        let i = ((y / BAND).floor().max(0.0) as usize).min(self.bands.len() - 1);
        &mut self.bands[i]
    }
}

pub fn landing_pos(i: usize, ang_deg: f32, r: f32) -> Vec3 {
    dir(rad(ang_deg)) * r + Vec3::Y * LANDINGS[i]
}

/// Heights where the ladder has no rungs, per ladder zone (y0, y1).
const GAPS_A: [(f32, f32); 2] = [(62.0, 63.7), (70.2, 71.1)];
const GAPS_B: [(f32, f32); 1] = [(141.0, 142.5)];
const GAPS_C: [(f32, f32); 1] = [(180.6, 182.2)];
const LOOSE_A: [f32; 4] = [52.2, 57.0, 75.6, 80.4];
const LOOSE_B: [f32; 4] = [133.2, 150.0, 158.4, 162.6];
const LOOSE_C: [f32; 2] = [176.4, 185.7];

fn in_ranges(y: f32, r: &[(f32, f32)]) -> bool {
    r.iter().any(|(a, b)| y >= *a && y <= *b)
}
fn near_list(y: f32, l: &[f32]) -> bool {
    l.iter().any(|v| (y - v).abs() < 0.16)
}

impl World {
    pub fn build() -> World {
        let zones = vec![
            Zone { y0: 0.0, y1: 40.0, kind: ZoneKind::Cage, face: 1 },
            Zone { y0: 40.0, y1: 84.0, kind: ZoneKind::Ladder, face: 1 },
            Zone { y0: 84.0, y1: 128.0, kind: ZoneKind::Lattice, face: 1 },
            Zone { y0: 128.0, y1: 166.0, kind: ZoneKind::Ladder, face: 1 },
            Zone { y0: 166.0, y1: 172.7, kind: ZoneKind::Under, face: 1 },
            Zone { y0: 172.7, y1: 190.0, kind: ZoneKind::Ladder, face: 2 },
            Zone { y0: 190.0, y1: 193.5, kind: ZoneKind::Lattice, face: 2 },
            Zone { y0: 193.5, y1: 216.0, kind: ZoneKind::Rope, face: 0 },
            Zone { y0: 216.0, y1: 258.0, kind: ZoneKind::Static, face: 1 },
            Zone { y0: 258.0, y1: 300.5, kind: ZoneKind::Spiral, face: 1 },
        ];
        let decks = vec![
            Deck { y: 40.0, r_in: 1.7, r_out: 4.0, landing: 1 },
            Deck { y: 84.0, r_in: 1.7, r_out: 4.0, landing: 2 },
            Deck { y: 128.0, r_in: 1.7, r_out: 4.0, landing: 3 },
            Deck { y: 172.0, r_in: 1.25, r_out: 6.2, landing: 4 },
            Deck { y: 216.0, r_in: 1.7, r_out: 4.0, landing: 5 },
            Deck { y: 258.0, r_in: 1.7, r_out: 4.0, landing: 6 },
            Deck { y: 300.0, r_in: 1.4, r_out: 4.6, landing: 7 },
        ];
        let nb = (SPIRE / BAND).ceil() as usize + 1;
        let mut b = B { bands: (0..nb).map(|_| Prims::new()).collect() };
        let mut holds: Vec<Hold> = Vec::new();
        let mut interacts: Vec<Interact> = Vec::new();
        let mut shelters = Vec::new();
        let mut blocks = Vec::new();

        build_mast_visuals(&mut b, &zones);
        build_holds(&mut holds, &zones, &mut b);
        for d in &decks {
            build_deck(&mut b, d, &mut interacts, &mut shelters);
        }
        let start = build_moor(&mut b, &mut interacts, &mut blocks);
        let wires = build_wires(&mut blocks);
        // Two tapes hidden on the mast: a bracket in the open ladder, a box on the Gallery chain.
        let t2 = face_point(0, 0.9, 72.0, 0.1);
        interacts.push(Interact { pos: t2, radius: 1.7, kind: IKind::Tape(2) });
        let t5 = face_point(1, -0.2, 170.4, 2.6);
        b.at(170.4).aabb(t5 - Vec3::new(0.14, 0.1, 0.14), t5 + Vec3::new(0.14, 0.1, 0.14), STEEL_D);
        interacts.push(Interact { pos: t5, radius: 1.7, kind: IKind::Tape(5) });
        holds.sort_by(|a, c| a.pos.y.total_cmp(&c.pos.y));
        let tape_total = interacts.iter().filter(|i| matches!(i.kind, IKind::Tape(_))).count() as u8;
        World {
            holds,
            zones,
            decks,
            interacts,
            shelters,
            blocks,
            bands: b.bands,
            wires,
            start,
            tape_total,
        }
    }

    pub fn zone_at(&self, y: f32) -> Option<&Zone> {
        self.zones.iter().find(|z| y >= z.y0 && y < z.y1)
    }

    pub fn footing(&self, y: f32) -> f32 {
        self.zone_at(y).map_or(1.0, |z| z.kind.footing())
    }

    /// Indices of holds within `r` of `p` (holds are sorted by height).
    pub fn holds_near(&self, p: Vec3, r: f32) -> impl Iterator<Item = usize> + '_ {
        let lo = self.holds.partition_point(|h| h.pos.y < p.y - r - 0.5);
        let hi = self.holds.partition_point(|h| h.pos.y <= p.y + r + 0.5);
        (lo..hi).filter(move |&i| self.holds[i].pos.distance(p) <= r + 0.5)
    }

    /// The highest deck at or below `y` that a fall at `xz` would be caught by (index into `decks`).
    pub fn deck_below(&self, y: f32) -> Option<usize> {
        self.decks.iter().rposition(|d| d.y <= y + 0.05)
    }

    pub fn in_shelter(&self, p: Vec3) -> bool {
        self.shelters.iter().any(|s| p.x >= s.min.x && p.x <= s.max.x && p.z >= s.min.z && p.z <= s.max.z && p.y >= s.min.y && p.y <= s.max.y)
    }

    /// Landing index for a deck height.
    pub fn deck_at_landing(&self, landing: usize) -> Option<&Deck> {
        self.decks.iter().find(|d| d.landing == landing)
    }

    /// Whether a hold is above the current interlock (it is dead until the repair below is done).
    pub fn gate_y(unlocked: usize) -> f32 {
        LANDINGS[unlocked.min(7)] + 1.3
    }
}

/// Position of a hold at time `t` (rope ladders sway).
pub fn hold_pos(h: &Hold, t: f32, wind: f32) -> Vec3 {
    if h.kind == Kind::Rope {
        let a = (t * 1.3 + h.pos.y * 0.21).sin() * 0.12 * wind + (t * 0.7).sin() * 0.05;
        h.pos + h.n * a
    } else {
        h.pos
    }
}

// ----- the mast ----------------------------------------------------------

fn paint(y: f32) -> Tone {
    if ((y / 7.5) as i32) % 2 == 0 {
        PAINT_R
    } else {
        PAINT_W
    }
}

fn build_mast_visuals(b: &mut B, zones: &[Zone]) {
    let mut y = 0.0;
    while y < SPIRE - 0.01 {
        let y1 = y + 2.0;
        let t = if y < TOP { 0.17 } else { 0.1 };
        let col = paint(y);
        for i in 0..3 {
            b.at(y).bar(leg_point(i, y, 0.0), leg_point(i, y1, 0.0), t, col);
        }
        let bt = if y < TOP { 0.075 } else { 0.05 };
        for i in 0..3 {
            let j = (i + 1) % 3;
            b.at(y).bar(leg_point(i, y, 0.0), leg_point(j, y, 0.0), bt, shade(STEEL, 1.1));
            // Zig-zag diagonal, alternating by cell and face.
            let cell = (y / 2.0) as i32;
            let (a, c) = if (cell + i as i32) % 2 == 0 { (i, j) } else { (j, i) };
            b.at(y).bar(leg_point(a, y, 0.0), leg_point(c, y1, 0.0), bt, STEEL);
        }
        y = y1;
    }
    // Spire cap and the red beacon housing.
    b.at(SPIRE - 1.0).post(Vec3::new(0.0, SPIRE - 2.0, 0.0), 6.0, 0.18, PAINT_R);
    // Ladders and cages.
    for z in zones {
        match z.kind {
            ZoneKind::Cage | ZoneKind::Ladder | ZoneKind::Static => ladder_visual(b, z),
            _ => {}
        }
    }
}

fn ladder_present(z: &Zone, y: f32) -> bool {
    match z.y0 as i32 {
        40 => !in_ranges(y, &GAPS_A),
        128 => !in_ranges(y, &GAPS_B),
        172 => !in_ranges(y, &GAPS_C),
        _ => true,
    }
}

fn ladder_visual(b: &mut B, z: &Zone) {
    let f = z.face;
    let (y0, y1) = (z.y0 + 0.1, if z.y1 >= 166.0 && z.y1 < 167.0 { 169.9 } else { z.y1 - 0.1 });
    let mut y = y0;
    while y < y1 {
        if ladder_present(z, y) {
            // Side rails in segments so gaps read as gaps.
            let seg = (face_point(f, -0.3, y, 0.14), face_point(f, -0.3, (y + 0.6).min(y1), 0.14));
            let seg2 = (face_point(f, 0.3, y, 0.14), face_point(f, 0.3, (y + 0.6).min(y1), 0.14));
            let rustc = if hash(y, f as f32) < 0.25 { RUST } else { shade(STEEL, 1.3) };
            b.at(y).bar(seg.0, seg.1, 0.05, rustc);
            b.at(y).bar(seg2.0, seg2.1, 0.05, rustc);
        }
        y += 0.6;
    }
    let mut y = y0 + 0.2;
    while y < y1 {
        if ladder_present(z, y) {
            let loose = rung_is_loose(z, y);
            b.at(y).bar(face_point(f, -0.3, y, 0.14), face_point(f, 0.3, y, 0.14), 0.045, if loose { RUST } else { shade(STEEL, 1.5) });
        }
        y += 0.3;
    }
    if z.kind == ZoneKind::Cage {
        let mut y = y0 + 1.6;
        while y < y1 - 0.4 {
            // Hoop: two forward arms and a back bar.
            for s in [-1.0f32, 1.0] {
                b.at(y).bar(face_point(f, 0.58 * s, y, 0.1), face_point(f, 0.58 * s, y, 0.7), 0.04, shade(STEEL, 1.2));
            }
            b.at(y).bar(face_point(f, -0.58, y, 0.7), face_point(f, 0.58, y, 0.7), 0.04, shade(STEEL, 1.2));
            y += 1.0;
        }
        for s in [-1.0f32, 1.0] {
            let mut y = y0 + 1.6;
            while y < y1 - 1.6 {
                b.at(y).bar(face_point(f, 0.58 * s, y, 0.7), face_point(f, 0.58 * s, (y + 4.0).min(y1), 0.7), 0.035, shade(STEEL, 1.2));
                y += 4.0;
            }
        }
    }
}

fn rung_is_loose(z: &Zone, y: f32) -> bool {
    match z.y0 as i32 {
        40 => near_list(y, &LOOSE_A),
        128 => near_list(y, &LOOSE_B),
        172 => near_list(y, &LOOSE_C),
        _ => false,
    }
}

fn push(holds: &mut Vec<Hold>, pos: Vec3, n: Vec3, kind: Kind, loose: bool) {
    holds.push(Hold { pos, n, kind, loose });
}

fn build_holds(holds: &mut Vec<Hold>, zones: &[Zone], b: &mut B) {
    for z in zones {
        let f = z.face;
        let n = face_n(f);
        // Ladder rungs: two grips per rung.
        if matches!(z.kind, ZoneKind::Cage | ZoneKind::Ladder | ZoneKind::Static) {
            let y1 = if z.y1 >= 166.0 && z.y1 < 167.0 { 169.9 } else { z.y1 - 0.1 };
            let mut y = z.y0 + 0.3;
            while y < y1 {
                if ladder_present(z, y) {
                    let loose = rung_is_loose(z, y);
                    for s in [-0.2f32, 0.2] {
                        push(holds, face_point(f, s, y, 0.16), n, Kind::Rung, loose);
                    }
                }
                y += 0.3;
            }
        }
        // The old ladder in the rotten stretch: stubs only.
        if z.y0 as i32 == 84 {
            let mut y = z.y0 + 0.3;
            let mut k = 0;
            while y < z.y1 - 0.2 {
                if k % 5 == 0 {
                    for s in [-0.2f32, 0.2] {
                        push(holds, face_point(f, s, y, 0.16), n, Kind::Rung, hash(y, 3.0) < 0.5);
                    }
                    b.at(y).bar(face_point(f, -0.3, y, 0.14), face_point(f, 0.3, y, 0.14), 0.045, RUST);
                }
                y += 0.3;
                k += 1;
            }
        }
        // Lattice holds.
        let density = match z.kind {
            ZoneKind::Under | ZoneKind::Spiral => 0,
            ZoneKind::Lattice => 2,
            _ => 1,
        };
        let loose_p = if z.y0 as i32 == 84 { 0.1 } else if z.kind == ZoneKind::Lattice { 0.08 } else { 0.0 };
        if density >= 1 {
            let mut y = z.y0 + 0.5;
            while y < z.y1 - 0.2 {
                for i in 0..3 {
                    push(holds, leg_point(i, y, 0.1), dir(leg_angle(i)), Kind::Leg, false);
                }
                y += 1.0;
            }
        }
        {
            let mut y = (z.y0 / 2.0).ceil() * 2.0;
            let top = if z.kind == ZoneKind::Lattice { z.y1 + 0.01 } else { z.y1 - 0.4 };
            while y < top {
                // Full lattice holds in rotten stretches, and around every missing piece of ladder.
                let patch = GAPS_A.iter().chain(GAPS_B.iter()).chain(GAPS_C.iter()).any(|(a, b)| y > *a - 2.6 && y < *b + 1.6);
                if !(density >= 2 || patch) {
                    y += 2.0;
                    continue;
                }
                for face in 0..3 {
                    let nn = face_n(face);
                    for u in [-0.8f32, 0.0, 0.8] {
                        let loose = hash(y + u, face as f32) < loose_p;
                        push(holds, face_point(face, u, y, 0.08), nn, Kind::Brace, loose);
                    }
                    for (t, u) in [(0.25f32, -0.69f32), (0.5, 0.0), (0.75, 0.69)] {
                        let loose = hash(y + t, face as f32 + 5.0) < loose_p;
                        push(holds, face_point(face, u, y + t * 2.0, 0.08), nn, Kind::Brace, loose);
                    }
                }
                y += if patch { 0.5 } else { 2.0 };
            }
        }
        // Anchor rings every 6 m along the route.
        if !matches!(z.kind, ZoneKind::Under | ZoneKind::Spiral) {
            let mut y = z.y0 + 3.2;
            while y < z.y1 - 1.5 {
                push(holds, face_point(f, 0.55, y, 0.12), n, Kind::Anchor, false);
                b.at(y).box_(face_point(f, 0.55, y, 0.12), Vec3::splat(0.07), Quat::IDENTITY, YELLOW);
                y += 3.0;
            }
        }
    }

    // Under the Feeder Gallery: a chain of hangers out to the rim.
    let f = 1;
    let yc = 169.7;
    for k in 0..=7 {
        let off = 0.14 + k as f32 * 0.75;
        push(holds, face_point(f, 0.0, yc, off), face_n(f), Kind::Brace, false);
        b.at(yc).bar(face_point(f, -0.25, yc, off), face_point(f, 0.25, yc, off), 0.05, RUST);
    }
    b.at(yc).bar(face_point(f, 0.0, yc + 0.05, 0.1), face_point(f, 0.0, yc + 0.05, 5.4), 0.05, shade(STEEL, 1.3));
    for off in [1.5, 3.6] {
        push(holds, face_point(f, 0.5, yc + 0.2, off), face_n(f), Kind::Anchor, false);
        b.at(yc).box_(face_point(f, 0.5, yc + 0.2, off), Vec3::splat(0.07), Quat::IDENTITY, YELLOW);
    }
    // Bolts on the deck's edge beam, up to the rim.
    for (off, y) in [(5.2f32, 170.3f32), (5.3, 170.9), (5.35, 171.5)] {
        push(holds, face_point(f, 0.0, y, off), face_n(f), Kind::Brace, false);
    }
    b.at(171.0).aabb(face_point(f, -0.6, 170.2, 5.5), face_point(f, 0.6, 171.9, 5.7), shade(STEEL, 0.9));
    // The rim of the gallery, above the end of the chain.
    for u in [-0.3f32, 0.3] {
        push(holds, face_point(f, u, 171.85, 5.4), face_n(f), Kind::Rim, false);
    }
    // Rope ladder (face 0): the rungs sway.
    {
        let f = 0;
        let mut y = 193.7;
        while y < 216.4 {
            for s in [-0.2f32, 0.2] {
                push(holds, face_point(f, s, y, 0.3), face_n(f), Kind::Rope, false);
            }
            b.at(y).bar(face_point(f, -0.3, y, 0.3), face_point(f, 0.3, y, 0.3), 0.04, WOOD);
            y += 0.35;
        }
        for s in [-0.32f32, 0.32] {
            b.at(194.0).bar(face_point(f, s, 193.5, 0.3), face_point(f, s, 216.0, 0.3), 0.025, STEEL_D);
        }
    }
    // Insulated chain in the static zone (face 0): yellow standoffs, two staggered columns.
    {
        let f = 0;
        let mut y = 216.6;
        while y < 258.4 {
            for (u, dy) in [(-0.4f32, 0.0f32), (0.4, 0.5)] {
                push(holds, face_point(f, u, y + dy, 0.12), face_n(f), Kind::Insul, false);
                b.at(y).bar(face_point(f, u, y + dy, 0.02), face_point(f, u, y + dy, 0.2), 0.07, YELLOW);
            }
            y += 1.0;
        }
    }
    // The Crown spiral.
    {
        let mut y = 258.5;
        while y < 300.4 {
            let th = rad(270.0) + (y - 258.0) * 0.349;
            for d in [-0.11f32, 0.11] {
                let p = dir(th + d) * 1.2 + Vec3::Y * y;
                push(holds, p, dir(th + d), Kind::Rung, false);
            }
            let p0 = dir(th - 0.18) * 1.2 + Vec3::Y * y;
            let p1 = dir(th + 0.18) * 1.2 + Vec3::Y * y;
            b.at(y).bar(p0, p1, 0.045, shade(STEEL, 1.4));
            y += 0.35;
        }
        let mut y = 258.0;
        while y < 300.0 {
            let th = |y: f32| rad(270.0) + (y - 258.0) * 0.349;
            b.at(y).bar(dir(th(y) + 0.25) * 1.2 + Vec3::Y * y, dir(th(y + 1.0) + 0.25) * 1.2 + Vec3::Y * (y + 1.0), 0.05, shade(STEEL, 1.2));
            y += 1.0;
        }
        for (k, y) in [261.0f32, 264.0, 267.0, 270.0, 273.0, 276.0, 279.0, 282.0, 285.0, 288.0, 291.0, 294.0, 297.0].iter().enumerate() {
            let th = rad(270.0) + (y - 258.0) * 0.349 + 0.3;
            let p = dir(th) * 1.2 + Vec3::Y * *y;
            push(holds, p, dir(th), Kind::Anchor, false);
            b.at(*y).box_(p, Vec3::splat(0.07), Quat::IDENTITY, YELLOW);
            let _ = k;
        }
    }
    // Hidden tape bracket on face 0 in the open-ladder section (a Brace hold you must climb to).
    push(holds, face_point(0, 0.9, 72.0, 0.1), face_n(0), Kind::Brace, false);
    b.at(72.0).aabb(face_point(0, 0.9, 72.0, 0.1) - Vec3::new(0.12, 0.1, 0.12), face_point(0, 0.9, 72.0, 0.1) + Vec3::new(0.12, 0.1, 0.12), STEEL_D);
}

// ----- decks, landings ---------------------------------------------------

fn build_deck(b: &mut B, d: &Deck, interacts: &mut Vec<Interact>, shelters: &mut Vec<Shelter>) {
    let y = d.y;
    b.at(y).annulus(y - 0.05, d.r_in, d.r_out, 24, DECK);
    // Rails: posts and two rings.
    let rr = d.r_out - 0.1;
    let n = (d.r_out * 5.0) as usize;
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU;
        b.at(y).bar(dir(a) * rr + Vec3::Y * y, dir(a) * rr + Vec3::Y * (y + 1.1), 0.05, shade(STEEL, 1.3));
    }
    b.at(y).ring(Vec3::new(0.0, y + 1.1, 0.0), rr, 28, STEEL);
    b.at(y).ring(Vec3::new(0.0, y + 0.55, 0.0), rr, 20, STEEL_D);
    // Ring of toe-board lights on the underside, as a visual aid.
    b.at(y).ring(Vec3::new(0.0, y - 0.16, 0.0), d.r_out - 0.05, 28, YELLOW);

    let l = d.landing;
    let base = [210.0f32, 90.0, 330.0, 200.0, 90.0, 330.0, 210.0][l - 1];
    // Shelter with a heater.
    let sc = landing_pos(l, base, d.r_out * 0.72);
    let (sx, sz) = (1.6, 1.3);
    let min = Vec3::new(sc.x - sx, y, sc.z - sz);
    let max = Vec3::new(sc.x + sx, y + 2.4, sc.z + sz);
    shelters.push(Shelter { min, max });
    b.at(y).aabb(Vec3::new(min.x, y + 2.3, min.z), Vec3::new(max.x, y + 2.4, max.z), shade(STEEL, 0.9));
    // Back and side walls: sheet steel facing away from the mast.
    let out = dir(rad(base));
    let tan = Vec3::new(-out.z, 0.0, out.x);
    b.at(y).box_(sc + out * 1.2 + Vec3::Y * 1.15, Vec3::new(0.05, 1.15, 1.3), Quat::from_rotation_y(-rad(base)), shade(RUST, 0.7));
    for s in [-1.0f32, 1.0] {
        b.at(y).box_(sc + tan * (1.3 * s) + Vec3::Y * 1.15, Vec3::new(1.6, 1.15, 0.05), Quat::from_rotation_y(-rad(base)), shade(RUST, 0.6));
    }
    // Heater: a squat orange stove.
    b.at(y).aabb(sc + out * 0.6 - Vec3::new(0.3, 0.0, 0.3) + Vec3::Y * 0.02, sc + out * 0.6 + Vec3::new(0.3, 0.7, 0.3), STEEL_D);
    interacts.push(Interact { pos: sc + Vec3::Y * 0.5, radius: 3.0, kind: IKind::Heater });
    // Fixture, tape deck, log board.
    let fix = landing_pos(l, base + 120.0, d.r_out * 0.62);
    b.at(y).aabb(fix + Vec3::new(-0.35, 0.0, -0.35), fix + Vec3::new(0.35, 1.0, 0.35), STEEL_D);
    b.at(y).aabb(fix + Vec3::new(-0.25, 1.0, -0.25), fix + Vec3::new(0.25, 1.08, 0.25), STEEL_D);
    interacts.push(Interact { pos: fix + Vec3::Y * 1.0, radius: 1.9, kind: IKind::Task(l as u8) });
    let tape_ids: [u8; 6] = [1, 3, 4, 6, 7, 8];
    let tp = landing_pos(l, base + 240.0, d.r_out * 0.62);
    b.at(y).aabb(tp + Vec3::new(-0.3, 0.0, -0.3), tp + Vec3::new(0.3, 0.8, 0.3), shade(STEEL, 1.1));
    b.at(y).aabb(tp + Vec3::new(-0.2, 0.8, -0.15), tp + Vec3::new(0.2, 0.95, 0.15), STEEL_D);
    if l <= 6 {
        // The Crown has no tape; tapes 2 and 5 are hidden on the mast itself.
        interacts.push(Interact { pos: tp + Vec3::Y * 0.9, radius: 1.8, kind: IKind::Tape(tape_ids[l - 1]) });
    }
    let lg = landing_pos(l, base + 60.0, d.r_out * 0.78);
    b.at(y).aabb(lg + Vec3::new(-0.4, 0.9, -0.05) - out * 0.0, lg + Vec3::new(0.4, 1.6, 0.05), WOOD);
    interacts.push(Interact { pos: lg + Vec3::Y * 1.2, radius: 1.8, kind: IKind::Log(l as u8) });
    // Hanging lamp over the shelter door.
    b.at(y).aabb(sc - out * 1.0 + Vec3::Y * 2.0 - Vec3::new(0.08, 0.0, 0.08), sc - out * 1.0 + Vec3::Y * 2.2 + Vec3::new(0.08, 0.0, 0.08), STEEL_D);
    if l == 7 {
        // The Crown: the key console beside the spire, a bench for Teague.
        let kc = landing_pos(7, 270.0, 2.4);
        b.at(y).aabb(kc + Vec3::new(-0.6, 0.0, -0.4), kc + Vec3::new(0.6, 1.1, 0.4), STEEL_D);
        interacts.push(Interact { pos: kc + Vec3::Y * 1.0, radius: 2.3, kind: IKind::Key });
    }
    // Gallery extras: an extra jammed hatch plate and cable drums.
    if l == 4 {
        for k in 0..4 {
            let p = landing_pos(4, 20.0 + k as f32 * 90.0, 4.6);
            b.at(y).post(p, 0.7, 0.4, WOOD);
        }
        b.at(y).aabb(Vec3::new(-1.0, y, -2.2), Vec3::new(1.0, y + 0.3, -1.4), YELLOW);
    }
}

// ----- the moor ----------------------------------------------------------

fn build_moor(b: &mut B, interacts: &mut Vec<Interact>, blocks: &mut Vec<Block>) -> Vec3 {
    // Mast foundations: a plinth and three ceramic insulators under the legs.
    let g = 0.0;
    b.at(g).annulus(0.1, 0.4, 3.0, 18, CONCRETE);
    for i in 0..3 {
        let p = leg_point(i, 0.0, 0.0);
        b.at(g).post(p, 0.5, 0.35, tone(Hue::Cold, 4));
    }
    // The hut: walls, roof, a gap for the door on the +z side.
    let hc = Vec3::new(-8.0, 0.0, -22.0);
    let mut put = |b: &mut B, min: Vec3, max: Vec3, c: Tone, blocks: &mut Vec<Block>, solid: bool| {
        b.at(0.0).aabb(hc + min, hc + max, c);
        if solid {
            blocks.push(Block { min: Vec2::new(hc.x + min.x, hc.z + min.z), max: Vec2::new(hc.x + max.x, hc.z + max.z) });
        }
    };
    let wallc = STEEL_D;
    put(b, Vec3::new(-3.1, 0.0, -2.25), Vec3::new(3.1, 3.0, -2.05), wallc, blocks, true);
    put(b, Vec3::new(-3.1, 0.0, -2.25), Vec3::new(-2.9, 3.0, 2.25), wallc, blocks, true);
    put(b, Vec3::new(2.9, 0.0, -2.25), Vec3::new(3.1, 3.0, 2.25), wallc, blocks, true);
    put(b, Vec3::new(-3.1, 0.0, 2.05), Vec3::new(-0.8, 3.0, 2.25), wallc, blocks, true);
    put(b, Vec3::new(0.8, 0.0, 2.05), Vec3::new(3.1, 3.0, 2.25), wallc, blocks, true);
    put(b, Vec3::new(-3.3, 3.0, -2.45), Vec3::new(3.3, 3.25, 2.45), STEEL_D, blocks, false);
    put(b, Vec3::new(-0.8, 2.5, 2.05), Vec3::new(0.8, 3.0, 2.25), wallc, blocks, false);
    // Desk with the radio, shelf with a tape, the breaker panel on the back wall.
    put(b, Vec3::new(-2.8, 0.0, -1.2), Vec3::new(-1.0, 0.9, 0.2), WOOD, blocks, true);
    put(b, Vec3::new(-2.7, 0.9, -1.0), Vec3::new(-1.7, 1.15, -0.3), STEEL_D, blocks, false);
    put(b, Vec3::new(1.2, 0.0, -2.05), Vec3::new(2.8, 1.8, -1.6), STEEL_D, blocks, true);
    put(b, Vec3::new(1.5, 1.0, -1.6), Vec3::new(2.5, 1.6, -1.55), STEEL_D, blocks, false);
    put(b, Vec3::new(2.7, 1.1, -0.2), Vec3::new(2.9, 1.2, 1.4), WOOD, blocks, false);
    interacts.push(Interact { pos: hc + Vec3::new(2.0, 1.3, -1.4), radius: 2.0, kind: IKind::Task(0) });
    interacts.push(Interact { pos: hc + Vec3::new(2.7, 1.3, 0.6), radius: 1.6, kind: IKind::Tape(0) });
    interacts.push(Interact { pos: hc + Vec3::new(-1.9, 1.1, -0.6), radius: 1.9, kind: IKind::Log(0) });
    // Generator shed and fuel drums on the way to the mast.
    let sh = Vec3::new(10.0, 0.0, -14.0);
    b.at(0.0).aabb(sh + Vec3::new(-2.0, 0.0, -1.5), sh + Vec3::new(2.0, 2.4, 1.5), STEEL_D);
    blocks.push(Block { min: Vec2::new(sh.x - 2.0, sh.z - 1.5), max: Vec2::new(sh.x + 2.0, sh.z + 1.5) });
    for k in 0..4 {
        let p = Vec3::new(5.0 + k as f32 * 0.9, 0.0, -17.0);
        b.at(0.0).post(p, 0.9, 0.34, tone(Hue::Red, 2));
    }
    // Fence around the mast, with a gap toward the hut.
    let n = 36;
    for k in 0..n {
        let a = k as f32 / n as f32 * TAU;
        if (a - rad(270.0)).abs() < 0.28 || (a - rad(270.0) - TAU).abs() < 0.28 {
            continue;
        }
        let p = dir(a) * 15.0;
        b.at(0.0).bar(p, p + Vec3::Y * 1.8, 0.1, WOOD);
        let a2 = (k + 1) as f32 / n as f32 * TAU;
        let q = dir(a2) * 15.0;
        b.at(0.0).bar(p + Vec3::Y * 1.5, q + Vec3::Y * 1.5, 0.03, shade(STEEL, 1.2));
        b.at(0.0).bar(p + Vec3::Y * 0.8, q + Vec3::Y * 0.8, 0.03, shade(STEEL, 1.2));
    }
    // Standing stones on the moor, so the dark has landmarks.
    for k in 0..24 {
        let a = hash(k as f32, 1.0) * TAU;
        let r = 30.0 + hash(k as f32, 2.0) * 100.0;
        let p = dir(a) * r;
        let h = 0.8 + hash(k as f32, 3.0) * 2.2;
        b.at(0.0).post(p, h, 0.5, STEEL_D);
    }
    hc + Vec3::new(0.0, 0.0, 0.5)
}

fn build_wires(blocks: &mut Vec<Block>) -> Prims {
    let mut m = Prims::new();
    for (h, k) in [(84.0f32, 0.5f32), (172.0, 0.5), (258.0, 0.5)] {
        for i in 0..3 {
            let a = leg_angle(i);
            let top = leg_point(i, h, 0.0);
            let foot = dir(a) * (h * k + 4.0);
            // Catenary-ish: a polyline with a slight sag.
            let n = 12;
            let mut prev = top;
            for s in 1..=n {
                let t = s as f32 / n as f32;
                let mut p = top.lerp(Vec3::new(foot.x, 0.0, foot.z), t);
                p.y -= (t * (1.0 - t)) * 1.6 * (h / 100.0);
                m.bar(prev, p, 0.07, STEEL_D);
                prev = p;
            }
            m.aabb(Vec3::new(foot.x - 1.0, 0.0, foot.z - 1.0), Vec3::new(foot.x + 1.0, 0.9, foot.z + 1.0), CONCRETE);
            blocks.push(Block { min: Vec2::new(foot.x - 1.0, foot.z - 1.0), max: Vec2::new(foot.x + 1.0, foot.z + 1.0) });
        }
    }
    m
}
