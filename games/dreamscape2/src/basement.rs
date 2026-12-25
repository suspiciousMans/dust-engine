//! The basement: your subconscious as a place you can walk. A calm hub under the
//! Lobby that grows with the story. Each note of your own that you read adds a
//! room, in four wings that deepen with the acts; each dreamer you collect gets
//! an alcove; the deepest room opens in the last act, where the shadow waits.
//!
//! Everything here is pure data: the layout comes from the save, the furniture
//! of a room comes from its note, and only the rooms near you are built and
//! drawn (see `Streamer`). `scene.rs` draws it, `sim.rs` walks in it, `flow.rs`
//! takes you down and back up.

use crate::dream::{Cell, Dream, Grid, Pos, Theme, ALL_THEMES, CELL};
use crate::blend::Part;
use crate::gfx::Mesh;
use crate::lore::{self, Lore};
use crate::place::{self, PlaceProp};
use crate::rng::Rng;
use dust_engine::glam::Vec3;

pub const W: usize = 134;
pub const H: usize = 36;
/// The middle row the spine runs along.
const SPINE: usize = 17;
/// Your own notes, and so your rooms; the deepest room is one more.
pub const OWN_ROOMS: u32 = 12;
pub const DEEPEST: u32 = 12;
/// A room is built when you come within this many world units of it...
pub const LOAD_R: f32 = 30.0;
/// ...and dropped again only once you are this far (the gap stops it flickering at the edge).
pub const UNLOAD_R: f32 = 42.0;
/// How close you must stand to a pinned note or an alcove to touch it.
pub const REACH: f32 = 3.4;

// ------------------------------------------------------------------ what the save says

/// What the layout and the furniture are made from: a snapshot of the save's story.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Plan {
    pub save_seed: u64,
    /// Your own notes read (note numbers 0..12).
    pub own: Vec<u32>,
    /// Collected dreamers, in the order they were met.
    pub dreamers: Vec<u32>,
    /// Which dream each own note was found in.
    pub found_in: Vec<(u32, u32)>,
    pub visited: Vec<u32>,
    pub known: Vec<u32>,
    /// Every note of the other dreamers that has been read: (dreamer, k).
    pub others: Vec<(u32, u32)>,
    pub shadow_spoke: bool,
}

impl Plan {
    pub fn from_lore(l: &Lore) -> Plan {
        let mut own: Vec<u32> = l.notes.iter().filter(|(d, _)| *d == 0).map(|(_, k)| *k).filter(|k| *k < OWN_ROOMS).collect();
        own.sort_unstable();
        own.dedup();
        Plan {
            save_seed: l.save_seed,
            own,
            dreamers: l.dreamers.iter().copied().take(8).collect(),
            found_in: l.found_in.clone(),
            visited: l.basement_visited.clone(),
            known: l.basement_known.clone(),
            others: l.notes.iter().filter(|(d, _)| *d != 0).copied().collect(),
            shadow_spoke: l.shadow_spoke,
        }
    }

    pub fn has(&self, k: u32) -> bool {
        self.own.contains(&k)
    }
    pub fn act(&self) -> usize {
        lore::act_of(self.own.len() as u32)
    }
    /// The deepest room opens with the last act.
    pub fn deepest_open(&self) -> bool {
        self.own.len() as u32 >= 3 * lore::ACT_LEN
    }
    /// Every room that stands now, in the order they came.
    pub fn rooms(&self) -> Vec<u32> {
        let mut v = self.own.clone();
        if self.deepest_open() {
            v.push(DEEPEST);
        }
        v
    }
    fn wing_exists(&self, a: usize) -> bool {
        (0..3).any(|i| self.has(a as u32 * 3 + i))
    }
    /// The dream a note was found in (older saves, which did not write it down, get a steady guess).
    pub fn theme_of(&self, k: u32) -> Theme {
        let i = self.found_in.iter().find(|(n, _)| *n == k).map(|(_, t)| *t as usize).unwrap_or_else(|| {
            let mut r = Rng::new(self.save_seed ^ (0xBA5E_0000 + k as u64));
            r.below(ALL_THEMES.len())
        });
        ALL_THEMES[i.min(ALL_THEMES.len() - 1)]
    }
}

/// The wing a room is in.
pub fn wing_of(room: u32) -> usize {
    if room == DEEPEST {
        3
    } else {
        lore::act_of(room)
    }
}

pub const WING_NAMES: [&str; 4] = ["SURFACE", "UNDERTOW", "THE DEEP", "WHAT LISTENS"];

// ------------------------------------------------------------------ the layout

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Foyer,
    Room(u32),
    Hall(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    N,
    S,
    E,
}

/// A piece of the basement that is built and dropped as a whole.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub kind: Kind,
    /// Interior cells, inclusive.
    pub x0: usize,
    pub z0: usize,
    pub x1: usize,
    pub z1: usize,
    /// The wall its note is pinned to.
    pub pin_side: Side,
}

impl Region {
    pub fn centre(&self) -> Vec3 {
        Vec3::new((self.x0 + self.x1 + 1) as f32 * CELL * 0.5, 0.0, (self.z0 + self.z1 + 1) as f32 * CELL * 0.5)
    }
    pub fn size(&self) -> (f32, f32) {
        ((self.x1 - self.x0 + 1) as f32 * CELL, (self.z1 - self.z0 + 1) as f32 * CELL)
    }
    pub fn contains(&self, p: Vec3) -> bool {
        p.x >= self.x0 as f32 * CELL && p.x <= (self.x1 + 1) as f32 * CELL && p.z >= self.z0 as f32 * CELL && p.z <= (self.z1 + 1) as f32 * CELL
    }
    /// Distance from a point on the ground to the nearest part of the room (0 inside).
    pub fn dist(&self, x: f32, z: f32) -> f32 {
        let dx = (self.x0 as f32 * CELL - x).max(x - (self.x1 + 1) as f32 * CELL).max(0.0);
        let dz = (self.z0 as f32 * CELL - z).max(z - (self.z1 + 1) as f32 * CELL).max(0.0);
        dx.hypot(dz)
    }
    pub fn room(&self) -> Option<u32> {
        match self.kind {
            Kind::Room(k) => Some(k),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Alcove {
    pub dreamer: u32,
    /// Floor cells, inclusive.
    pub x0: usize,
    pub z0: usize,
    pub x1: usize,
    pub z1: usize,
    pub north: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub grid: Grid,
    pub regions: Vec<Region>,
    /// Which region each cell belongs to (-1: a passage between them).
    pub owner: Vec<i16>,
    pub start: Pos,
    pub portal: Pos,
    pub alcoves: Vec<Alcove>,
    /// A door that is not there yet: the east wall of the last hall, and which wing's door.
    pub sealed: Option<(Pos, usize)>,
}

fn gate_x(a: usize) -> usize {
    18 + 25 * a
}

struct Builder {
    g: Grid,
    owner: Vec<i16>,
    regions: Vec<Region>,
}

impl Builder {
    fn carve(&mut self, x0: usize, z0: usize, x1: usize, z1: usize, reg: i16) {
        for z in z0..=z1 {
            for x in x0..=x1 {
                self.g.set(x, z, Cell::Floor);
                if reg >= 0 {
                    let i = self.g.idx(x, z);
                    self.owner[i] = reg;
                }
            }
        }
    }
    fn region(&mut self, kind: Kind, x0: usize, z0: usize, x1: usize, z1: usize, pin_side: Side) -> i16 {
        self.regions.push(Region { kind, x0, z0, x1, z1, pin_side });
        let id = (self.regions.len() - 1) as i16;
        self.carve(x0, z0, x1, z1, id);
        id
    }
}

impl Layout {
    pub fn build(plan: &Plan) -> Layout {
        let mut b = Builder { g: Grid::new(W, H, Cell::Void), owner: vec![-1; W * H], regions: vec![] };
        let mut rng = Rng::new(plan.save_seed ^ 0xBA5E_3E47);
        // The foyer, with the stairs up at its west end.
        let foyer = b.region(Kind::Foyer, 2, 11, 13, 23, Side::N);
        let _ = foyer;
        let mut alcoves = vec![];
        for (i, &d) in plan.dreamers.iter().enumerate().take(8) {
            let north = i < 4;
            let x0 = 3 + 3 * (i % 4);
            let (z0, z1) = if north { (8, 10) } else { (24, 26) };
            b.carve(x0, z0, x0 + 1, z1, 0);
            alcoves.push(Alcove { dreamer: d, x0, z0, x1: x0 + 1, z1, north });
        }
        let mut sealed = None;
        let mut last_hall: Option<(usize, usize)> = None;
        for a in 0..4usize {
            if !plan.wing_exists(a) {
                break;
            }
            let x0 = gate_x(a);
            // The way in: from the foyer, or from the hall before.
            let from = if a == 0 { 14 } else { x0 - 4 };
            b.carve(from, SPINE - 1, x0 - 1, SPINE + 1, -1);
            let gate = b.region(Kind::Room(a as u32 * 3), x0, 13, x0 + 8, 21, Side::N);
            let _ = gate;
            b.carve(x0 + 9, SPINE - 1, x0 + 11, SPINE + 1, -1);
            let hx = x0 + 12;
            b.region(Kind::Hall(a as u8), hx, 13, hx + 8, 21, Side::N);
            let cx = hx + 4;
            // The two rooms off the hall: which is north and which south is the save's.
            let flip = rng.chance(0.5);
            for i in 1..3u32 {
                let k = a as u32 * 3 + i;
                let north = (i == 1) != flip;
                let w = if rng.chance(0.5) { 9 } else { 7 };
                let h = if rng.chance(0.5) { 7 } else { 6 };
                if !plan.has(k) {
                    continue;
                }
                let (rx0, rx1) = (cx - w / 2, cx + w / 2);
                if north {
                    b.carve(cx - 1, 9, cx + 1, 12, -1);
                    b.region(Kind::Room(k), rx0, 9 - h, rx1, 8, Side::N);
                } else {
                    b.carve(cx - 1, 22, cx + 1, 25, -1);
                    b.region(Kind::Room(k), rx0, 26, rx1, 25 + h, Side::S);
                }
            }
            last_hall = Some((hx + 8, a));
        }
        if plan.deepest_open() {
            let (hx1, _) = last_hall.expect("act four has a wing");
            b.carve(hx1 + 1, SPINE - 1, hx1 + 4, SPINE + 1, -1);
            b.region(Kind::Room(DEEPEST), hx1 + 5, 11, hx1 + 17, 23, Side::E);
        } else if let Some((hx1, a)) = last_hall {
            sealed = Some(((hx1 + 1, SPINE), a));
        }
        // Walls stand wherever a cell touches floor.
        let mut owner = b.owner.clone();
        let mut g = b.g.clone();
        for z in 0..H as i32 {
            for x in 0..W as i32 {
                if b.g.at(x, z) != Cell::Void {
                    continue;
                }
                let mut near = false;
                let mut own = -1i16;
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        if b.g.at(x + dx, z + dz) == Cell::Floor {
                            near = true;
                            let o = b.owner[(z + dz) as usize * W + (x + dx) as usize];
                            if o >= 0 && own < 0 {
                                own = o;
                            }
                        }
                    }
                }
                if near {
                    g.set(x as usize, z as usize, Cell::Wall);
                    owner[z as usize * W + x as usize] = own;
                }
            }
        }
        Layout { grid: g, regions: b.regions, owner, start: (5, SPINE), portal: (2, SPINE), alcoves, sealed }
    }

    pub fn region_of_room(&self, room: u32) -> Option<usize> {
        self.regions.iter().position(|r| r.room() == Some(room))
    }
    pub fn region_at(&self, p: Vec3) -> Option<usize> {
        self.regions.iter().position(|r| r.contains(p))
    }
    pub fn floor_cells(&self) -> usize {
        self.grid.cells.iter().filter(|c| **c == Cell::Floor).count()
    }
}

// ------------------------------------------------------------------ streaming

/// Which rooms are built: those near you. A room comes in at `LOAD_R` and goes out at
/// `UNLOAD_R`, so standing at the edge does not make it flicker.
#[derive(Clone, Debug, PartialEq)]
pub struct Streamer {
    pub loaded: Vec<bool>,
}

impl Streamer {
    pub fn new(n: usize) -> Streamer {
        Streamer { loaded: vec![false; n] }
    }
    /// One update from where you stand. Returns the regions built and the regions dropped.
    pub fn update(&mut self, regions: &[Region], x: f32, z: f32) -> (Vec<usize>, Vec<usize>) {
        let (mut built, mut dropped) = (vec![], vec![]);
        for (i, r) in regions.iter().enumerate() {
            let d = r.dist(x, z);
            if !self.loaded[i] && d <= LOAD_R {
                self.loaded[i] = true;
                built.push(i);
            } else if self.loaded[i] && d > UNLOAD_R {
                self.loaded[i] = false;
                dropped.push(i);
            }
        }
        (built, dropped)
    }
    pub fn count(&self) -> usize {
        self.loaded.iter().filter(|l| **l).count()
    }
}

// ------------------------------------------------------------------ furniture

/// One drawn thing in a room.
#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub mesh: Mesh,
    pub pos: Vec3,
    pub size: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub color: [f32; 3],
    pub emissive: f32,
    /// Seconds-scaled bobbing and turning.
    pub bob: f32,
    pub spin: f32,
    pub alpha: f32,
}

fn item(mesh: Mesh, pos: Vec3, size: Vec3, color: [f32; 3], emissive: f32) -> Item {
    Item { mesh, pos, size, yaw: 0.0, pitch: if matches!(mesh, Mesh::Torus) { std::f32::consts::FRAC_PI_2 } else { 0.0 }, color, emissive, bob: 0.0, spin: 0.0, alpha: 1.0 }
}

#[derive(Clone, Debug, PartialEq)]
pub enum PinKind {
    /// One of your own notes, pinned to the wall.
    Note(u32),
    /// A collected dreamer's alcove.
    Dreamer(u32),
    Shadow,
    /// The foyer's ledger.
    Ledger,
}

/// Something you can stand beside and touch.
#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub kind: PinKind,
    /// Where to stand.
    pub at: Vec3,
    pub label: String,
    pub sub: String,
}

#[derive(Clone, Debug, Default)]
pub struct Furniture {
    pub items: Vec<Item>,
    /// Pieces of your real place and how whole they are (0 bent .. 1 as it is).
    pub place: Vec<(PlaceProp, f32)>,
    pub lights: Vec<(Vec3, f32, [f32; 3])>,
    pub pins: Vec<Pin>,
}

const WARM: [f32; 3] = [1.0, 0.78, 0.5];

/// Colours of each wing: how warm it is, and how deep. Deeper wings are dimmer and bluer,
/// never cold.
pub fn wing_palette(w: f32) -> (/*floor*/ [f32; 3], /*wall*/ [f32; 3], /*light*/ [f32; 3], /*fog*/ [f32; 3]) {
    const FLOOR: [[f32; 3]; 4] = [[0.46, 0.34, 0.26], [0.42, 0.28, 0.26], [0.34, 0.25, 0.32], [0.24, 0.2, 0.34]];
    const WALL: [[f32; 3]; 4] = [[0.58, 0.43, 0.33], [0.54, 0.36, 0.34], [0.42, 0.31, 0.42], [0.30, 0.26, 0.46]];
    const LIGHT: [[f32; 3]; 4] = [[1.0, 0.8, 0.52], [1.0, 0.72, 0.5], [0.98, 0.68, 0.62], [0.85, 0.7, 0.95]];
    const FOG: [[f32; 3]; 4] = [[0.20, 0.13, 0.10], [0.19, 0.11, 0.10], [0.15, 0.10, 0.15], [0.09, 0.07, 0.15]];
    let w = w.clamp(0.0, 3.0);
    let i = (w.floor() as usize).min(2);
    let f = w - i as f32;
    let m = |t: &[[f32; 3]; 4]| [0, 1, 2].map(|c| t[i][c] + (t[i + 1][c] - t[i][c]) * f);
    (m(&FLOOR), m(&WALL), m(&LIGHT), m(&FOG))
}

fn mixc(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k]
}
fn scale(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

/// A floor lamp whose stem has gone soft, its shade drooping, and the light it gives.
fn lamp(f: &mut Furniture, at: Vec3, light: [f32; 3], reach: f32) {
    f.items.push(item(Mesh::Blend(Part::Lamp), at, Vec3::ONE, [0.18, 0.14, 0.14], 0.0));
    let top = at + Vec3::new(0.42, 2.78, 0.0);
    f.items.push(item(Mesh::Blend(Part::LampShade), top, Vec3::splat(1.2), light, 0.9));
    f.lights.push((top - Vec3::Y * 0.3, reach, light));
}

/// What shape a note's object is, drawn small and floating on its plinth.
pub fn object_shape(object: &str) -> (Mesh, Vec3, f32) {
    // Sculpted in Blender (blend.rs); sizes as the shapes they replaced.
    let o = object;
    if o.contains("plane") {
        (Mesh::Blend(Part::ObjPlane), Vec3::new(0.9, 1.5, 0.9), std::f32::consts::FRAC_PI_2)
    } else if o.contains("key") {
        (Mesh::Blend(Part::ObjKey), Vec3::new(0.9, 1.2, 0.9), 0.0)
    } else if o.contains("seed") {
        (Mesh::Blend(Part::ObjSeed), Vec3::new(0.8, 1.0, 0.8), 0.0)
    } else if o.contains("bark") {
        (Mesh::Blend(Part::ObjBark), Vec3::new(0.5, 1.3, 0.5), 0.4)
    } else if o.contains("leaf") {
        (Mesh::Blend(Part::ObjLeaf), Vec3::new(1.0, 0.6, 1.2), 0.0)
    } else if o.contains("backwards") {
        (Mesh::Frame, Vec3::new(1.1, 1.4, 0.1), 0.0)
    } else if o.contains("photo") || o.contains("postcard") || o.contains("card") || o.contains("tag") {
        (Mesh::Blend(Part::ObjPhoto), Vec3::new(1.1, 0.06, 0.75), 0.0)
    } else {
        // Notes, pages, receipts, bookmarks, papers: a folded sheet.
        (Mesh::Blend(Part::ObjPage), Vec3::new(0.9, 0.06, 1.2), 0.0)
    }
}

/// The weight each dreamer carries, as a colour.
pub fn weight_colour(w: lore::Weight) -> [f32; 3] {
    use lore::Weight::*;
    match w {
        Grief => [0.5, 0.65, 1.0],
        Burnout => [1.0, 0.6, 0.3],
        Anxiety => [1.0, 0.9, 0.4],
        Loneliness => [0.45, 0.9, 0.9],
        Guilt => [0.75, 0.55, 1.0],
        Insomnia => [0.55, 0.5, 1.0],
        Heartbreak => [1.0, 0.5, 0.65],
        Pressure => [0.6, 0.95, 0.5],
    }
}

fn yaw_to(from: Vec3, to: Vec3) -> f32 {
    (to.x - from.x).atan2(to.z - from.z)
}

/// What stands in one region: built when you come near, dropped when you leave.
pub fn furnish(plan: &Plan, layout: &Layout, reg: usize) -> Furniture {
    let r = &layout.regions[reg];
    let mut f = Furniture::default();
    let c = r.centre();
    let (w, d) = r.size();
    let me = lore::dreamer(plan.save_seed, 0);
    let info = place::of_save(plan.save_seed);
    let pi = std::f32::consts::PI;
    match r.kind {
        Kind::Foyer => {
            let (_, _, light, _) = wing_palette(0.0);
            // A round rug, a lamp, a bench of your place, and the stairs up.
            f.items.push(item(Mesh::Blend(Part::BaseRug), Vec3::new(c.x + 1.5, 0.02, c.z), Vec3::new(9.6, 0.05, 9.6), [WARM[0] * 0.7, WARM[1] * 0.7, WARM[2] * 0.7], 0.12));
            f.items.push(item(Mesh::Blend(Part::BaseRug), Vec3::new(c.x + 1.5, 0.07, c.z), Vec3::new(8.4, 0.08, 8.4), [0.45, 0.2, 0.16], 0.05));
            f.items.push(item(Mesh::Blend(Part::BaseRug), Vec3::new(c.x + 1.5, 0.1, c.z), Vec3::new(4.6, 0.08, 4.6), [0.6, 0.3, 0.22], 0.15));
            for z in [c.z - 7.5, c.z + 7.5] {
                let at = Vec3::new(c.x + 1.0, 0.0, z);
                lamp(&mut f, at, light, 11.0);
            }
            // The stairs up: a doorway of light in the west wall.
            let door = Vec3::new(4.15, 0.0, SPINE as f32 * CELL + CELL * 0.5);
            let mut frame = item(Mesh::Blend(Part::BaseCellarDoor), door + Vec3::Y * 2.0, Vec3::new(5.0, 4.0, 0.3), [0.2, 0.15, 0.14], 0.1);
            frame.yaw = pi * 0.5;
            f.items.push(frame);
            let mut glow = item(Mesh::Cube, door + Vec3::Y * 2.0, Vec3::new(0.08, 3.8, 4.6), [1.0, 0.92, 0.75], 1.4);
            glow.alpha = 0.55;
            f.items.push(glow);
            for i in 0..4 {
                f.items.push(item(Mesh::Blend(Part::BaseStep), door + Vec3::new(1.0 + 0.5 * (3 - i) as f32, 0.07 + 0.07 * i as f32, 0.0), Vec3::new(0.5, 0.14 + 0.14 * i as f32, 4.2), [0.38, 0.28, 0.24], 0.0));
            }
            f.lights.push((door + Vec3::new(1.2, 2.0, 0.0), 12.0, [1.0, 0.92, 0.75]));
            f.place.push((PlaceProp { cell: (12, 13), motif: info.motifs[0], yaw: pi }, 0.35));
            f.place.push((PlaceProp { cell: (12, 21), motif: info.motifs[1], yaw: pi }, 0.35));
            // The ledger: how much of you is down here.
            let at = Vec3::new(c.x + 6.5, 0.0, c.z);
            f.items.push(item(Mesh::Blend(Part::Plinth), at, Vec3::new(0.5, 1.33, 0.5), [0.3, 0.22, 0.2], 0.0));
            let mut book = item(Mesh::Blend(Part::BaseJournal), at + Vec3::Y * 1.4, Vec3::new(0.9, 0.12, 0.65), [1.0, 0.92, 0.75], 0.5);
            book.pitch = -0.35;
            f.items.push(book);
            f.lights.push((at + Vec3::Y * 2.0, 6.0, WARM));
            // Two armchairs on the rug, turned toward each other as if for a talk.
            for (dz, yaw) in [(-2.6f32, 0.25f32), (2.6, pi - 0.25)] {
                let mut chair = item(Mesh::Blend(Part::Armchair), Vec3::new(c.x + 1.5, 0.1, c.z + dz), Vec3::splat(1.35), [0.5, 0.24, 0.2], 0.1);
                chair.yaw = yaw;
                f.items.push(chair);
            }
            f.pins.push(Pin { kind: PinKind::Ledger, at: at + Vec3::new(-1.4, 0.0, 0.0), label: "the ledger".into(), sub: format!("{} of {} rooms · {} dreamers", plan.own.len(), OWN_ROOMS, plan.dreamers.len()) });
            // Each collected dreamer's alcove: a plinth, a card, a small light in their weight's colour.
            for al in &layout.alcoves {
                let dr = lore::dreamer(plan.save_seed, al.dreamer);
                let col = weight_colour(dr.weight);
                let cx = (al.x0 + al.x1 + 1) as f32 * CELL * 0.5;
                let (zc, back, face) = if al.north { ((al.z0) as f32 * CELL + 1.6, al.z0 as f32 * CELL + 0.1, 0.0) } else { ((al.z1 + 1) as f32 * CELL - 1.6, (al.z1 + 1) as f32 * CELL - 0.1, pi) };
                f.items.push(item(Mesh::Blend(Part::Plinth), Vec3::new(cx, 0.0, zc), Vec3::splat(0.75), [0.3, 0.22, 0.22], 0.0));
                let mut gem = item(Mesh::Gem, Vec3::new(cx, 1.55, zc), Vec3::splat(0.7), col, 1.1);
                gem.bob = 0.12;
                gem.spin = 0.8;
                f.items.push(gem);
                let mut card = item(Mesh::Blend(Part::BaseFrame), Vec3::new(cx, 2.3, back), Vec3::new(1.1, 1.4, 0.08), mixc(col, [1.0, 0.95, 0.85], 0.55), 0.5);
                card.yaw = face;
                f.items.push(card);
                f.lights.push((Vec3::new(cx, 2.0, zc), 6.5, col));
                let entry = if al.north { zc + 2.2 } else { zc - 2.2 };
                f.pins.push(Pin { kind: PinKind::Dreamer(al.dreamer), at: Vec3::new(cx, 0.0, entry), label: format!("{}'s alcove", dr.name), sub: format!("weight: {} · {} notes", dr.weight.label(), lore::notes_for(al.dreamer)) });
            }
        }
        Kind::Hall(a) => {
            let (_, _, light, _) = wing_palette(a as f32);
            // A ring for each act, hung over the middle; a lamp at each corner.
            for i in 0..=a as usize {
                let mut ring = item(Mesh::Torus, c + Vec3::new(0.0, 5.0 + i as f32 * 0.9, 0.0), Vec3::splat(2.2 - i as f32 * 0.35), light, 1.0);
                ring.pitch = std::f32::consts::FRAC_PI_2;
                ring.spin = 0.25 + 0.1 * i as f32;
                ring.bob = 0.1;
                f.items.push(ring);
            }
            f.lights.push((c + Vec3::Y * 4.5, 14.0, light));
            for (sx, sz) in [(-1.0, -1.0), (1.0, 1.0)] {
                let at = c + Vec3::new(sx * (w * 0.5 - 1.6), 0.0, sz * (d * 0.5 - 1.6));
                lamp(&mut f, at, light, 9.0);
            }
            f.place.push((PlaceProp { cell: (r.x0 + 4, r.z0 + 1), motif: info.motifs[(a as usize) % 3], yaw: 0.0 }, place::coherence(a as usize)));
            f.items.push(item(Mesh::Blend(Part::BaseRug), c + Vec3::Y * 0.03, Vec3::new(8.0, 0.06, 8.0), mixc(light, [0.25, 0.18, 0.2], 0.78), 0.1));
        }
        Kind::Room(DEEPEST) => {
            let col = [0.62, 0.5, 0.95];
            f.items.push(item(Mesh::Blend(Part::BaseRug), c + Vec3::Y * 0.04, Vec3::new(13.6, 0.08, 13.6), col, 0.7));
            f.items.push(item(Mesh::Blend(Part::BaseRug), c + Vec3::Y * 0.07, Vec3::new(12.6, 0.1, 12.6), [0.12, 0.09, 0.2], 0.04));
            for i in 0..12 {
                let an = i as f32 / 12.0 * std::f32::consts::TAU;
                let mut m = item(Mesh::Gem, c + Vec3::new(an.cos() * 7.0, 2.0 + (i % 3) as f32, an.sin() * 7.0), Vec3::splat(0.45), mixc(col, WARM, (i % 2) as f32 * 0.6), 1.2);
                m.bob = 0.3;
                m.spin = 0.5;
                f.items.push(m);
            }
            f.lights.push((c + Vec3::Y * 5.0, 22.0, [0.75, 0.62, 0.95]));
            f.lights.push((c + Vec3::new(8.0, 2.5, 0.0), 12.0, WARM));
            // Two seats of your real place, as it is, facing the shadow's.
            f.place.push((PlaceProp { cell: (r.x0 + 4, r.z0 + 4), motif: info.motifs[0], yaw: pi * 0.5 }, 1.0));
            f.place.push((PlaceProp { cell: (r.x0 + 4, r.z1 - 4), motif: info.motifs[0], yaw: pi * 0.5 }, 1.0));
            f.place.push((PlaceProp { cell: (r.x0 + 1, r.z0 + 6), motif: info.motifs[2], yaw: pi * 0.5 }, 1.0));
            let stand = Vec3::new(c.x + 6.0, 0.0, c.z);
            f.pins.push(Pin { kind: PinKind::Shadow, at: stand - Vec3::new(3.0, 0.0, 0.0), label: "the shadow".into(), sub: String::new() });
        }
        Kind::Room(k) => {
            let a = wing_of(k);
            let theme = plan.theme_of(k);
            let spec = theme.spec();
            let style = theme.style();
            let note = lore::note(&me, k, theme);
            let (_, _, light, _) = wing_palette(a as f32);
            let acc = spec.accent;
            // A rug in the colour of the dream it was found in.
f.items.push(item(Mesh::Blend(Part::BaseRug), c + Vec3::Y * 0.04, Vec3::new((w.min(d)) * 0.68, 0.08, (w.min(d)) * 0.68), scale(acc, 0.8), 0.45));
            f.items.push(item(Mesh::Blend(Part::BaseRug), c + Vec3::Y * 0.06, Vec3::new((w.min(d)) * 0.62, 0.1, (w.min(d)) * 0.62), scale(mixc(spec.floor, [0.45, 0.25, 0.2], 0.65), 0.7), 0.05));
            // The object, floating over a plinth.
            let (mesh, size, pitch) = object_shape(note.object);
            f.items.push(item(Mesh::Blend(Part::Plinth), c, Vec3::ONE, [0.28, 0.2, 0.2], 0.0));
            f.items.push(item(Mesh::Torus, c + Vec3::Y * 0.92, Vec3::new(1.35, 1.35, 0.1), acc, 0.9));
            let mut obj = item(mesh, c + Vec3::Y * 2.3, size * 1.5, mixc(acc, [1.0, 0.96, 0.88], 0.35), 0.9);
            obj.pitch = pitch;
            obj.bob = 0.18;
            obj.spin = 0.6;
            f.items.push(obj);
            f.lights.push((c + Vec3::Y * 2.4, 9.0, mixc(acc, WARM, 0.5)));
            // Shapes from that dream, drifting overhead: its style, its colours.
            let shape = match style {
                crate::dream::Style::Uncanny => Mesh::Cube,
                crate::dream::Style::Vast => Mesh::Octahedron,
                crate::dream::Style::Playful => Mesh::Sphere,
                crate::dream::Style::Spirit => Mesh::Cone,
                crate::dream::Style::Trippy => Mesh::Knot,
            };
            let mut r2 = Rng::new(plan.save_seed ^ (k as u64 * 977 + 3));
            for i in 0..5 {
                let an = i as f32 / 5.0 * std::f32::consts::TAU + r2.f();
                let rad = 2.6 + r2.f() * 2.0;
                let mut m = item(shape, c + Vec3::new(an.cos() * rad, 4.2 + r2.f() * 1.6, an.sin() * rad), Vec3::splat(0.5 + r2.f() * 0.5), if i % 2 == 0 { acc } else { mixc(spec.floor, [1.0, 0.9, 0.8], 0.35) }, 0.7);
                m.bob = 0.25;
                m.spin = 0.3 + r2.f() * 0.5;
                m.pitch = r2.f();
                f.items.push(m);
            }
            // A window onto that dream, on the side wall.
            let wx = r.x0 as f32 * CELL + 0.2;
            let mut frame = item(Mesh::Frame, Vec3::new(wx, 2.3, c.z), Vec3::new(3.4, 3.4, 0.2), [0.2, 0.15, 0.14], 0.1);
            frame.yaw = std::f32::consts::FRAC_PI_2;
            f.items.push(frame);
            let mut pane = item(Mesh::Cube, Vec3::new(wx, 2.3, c.z), Vec3::new(0.05, 3.1, 3.1), mixc(spec.fog, spec.sky_top, 0.5), 0.9);
            pane.alpha = 0.8;
            f.items.push(pane);
            f.items.push(item(Mesh::Sphere, Vec3::new(wx + 0.1, 1.5, c.z + 0.4), Vec3::new(0.2, 1.3, 1.3), mixc(acc, spec.fog, 0.3), 0.8));
            f.lights.push((Vec3::new(wx + 1.5, 2.3, c.z), 6.0, mixc(acc, spec.sky_top, 0.3)));
            // A piece of your real place, more whole the deeper the wing.
            let n_place = 1 + a / 2;
            for j in 0..n_place {
                let cell = if j == 0 { (r.x1.saturating_sub(1), r.z1.saturating_sub(1)) } else { (r.x1.saturating_sub(1), r.z0 + 1) };
                let pc = place::world(cell);
                f.place.push((PlaceProp { cell, motif: info.motifs[(k as usize + j as usize) % 3], yaw: yaw_to(pc, c) }, place::coherence(a)));
            }
            // A lamp in the corner by the door.
            let lamp = Vec3::new(r.x0 as f32 * CELL + 1.4, 0.0, r.z1 as f32 * CELL + 0.2);
            self::lamp(&mut f, lamp, light, 8.0);
            // A squashy armchair beside it, turned to the thing on the plinth.
            let seat = lamp + Vec3::new(1.6, 0.0, -1.4);
            let mut chair = item(Mesh::Blend(Part::Armchair), seat, Vec3::splat(1.3), mixc(acc, [0.35, 0.22, 0.2], 0.6), 0.08);
            chair.yaw = yaw_to(seat, c);
            f.items.push(chair);
            // The note, pinned to the far wall, readable again.
            let (pos, size, face, stand) = match r.pin_side {
                Side::N => (Vec3::new(c.x, 1.9, r.z0 as f32 * CELL + 0.12), Vec3::new(1.5, 1.9, 0.06), 0.0, Vec3::new(c.x, 0.0, r.z0 as f32 * CELL + 2.6)),
                Side::S => (Vec3::new(c.x, 1.9, (r.z1 + 1) as f32 * CELL - 0.12), Vec3::new(1.5, 1.9, 0.06), 0.0, Vec3::new(c.x, 0.0, (r.z1 + 1) as f32 * CELL - 2.6)),
                Side::E => (Vec3::new((r.x1 + 1) as f32 * CELL - 0.12, 1.9, c.z), Vec3::new(0.06, 1.9, 1.5), 0.0, Vec3::new((r.x1 + 1) as f32 * CELL - 2.6, 0.0, c.z)),
            };
            let _ = face;
            f.items.push(item(Mesh::Cube, pos, size, [1.0, 0.94, 0.8], 0.55));
            for (dx, dy) in [(-0.55f32, 0.8f32), (0.55, 0.8)] {
                let off = if matches!(r.pin_side, Side::E) { Vec3::new(0.0, dy, dx) } else { Vec3::new(dx, dy, 0.0) };
                let inward = match r.pin_side {
                    Side::N => Vec3::Z * 0.08,
                    Side::S => -Vec3::Z * 0.08,
                    Side::E => -Vec3::X * 0.08,
                };
                f.items.push(item(Mesh::Sphere, pos + off + inward, Vec3::splat(0.14), [0.9, 0.3, 0.25], 0.6));
            }
            f.lights.push((stand + Vec3::Y * 2.2, 5.0, [1.0, 0.9, 0.7]));
            f.pins.push(Pin { kind: PinKind::Note(k), at: stand, label: note.title.clone(), sub: format!("a {} · {}", note.object, theme.spec().name) });
        }
    }
    f
}

// ------------------------------------------------------------------ the walked basement

/// The basement as the sim holds it: the layout, what is built, what you have seen.
#[derive(Clone, Debug)]
pub struct Basement {
    pub plan: Plan,
    pub layout: Layout,
    pub stream: Streamer,
    pub furn: Vec<Option<Furniture>>,
    /// Rooms walked into (including earlier visits), and the ones walked into this time.
    pub visited: Vec<u32>,
    pub new_visits: Vec<u32>,
    /// Rooms that were not here the last time you came.
    pub fresh: Vec<u32>,
    /// What the dreamer asked to read this frame.
    pub want: Option<Pin>,
    /// How deep you are, smoothed (the light follows it).
    pub wing_f: f32,
    pub here: Option<usize>,
    /// Counters for tests: regions built and dropped over the visit.
    pub built: u32,
    pub dropped: u32,
}

impl Basement {
    pub fn new(plan: Plan) -> Basement {
        let layout = Layout::build(&plan);
        let n = layout.regions.len();
        let now = plan.rooms();
        let fresh = now.iter().copied().filter(|r| !plan.known.contains(r)).collect();
        let visited = plan.visited.clone();
        Basement { plan, layout, stream: Streamer::new(n), furn: vec![None; n], visited, new_visits: vec![], fresh, want: None, wing_f: 0.0, here: None, built: 0, dropped: 0 }
    }

    /// One frame: build and drop rooms by distance, note where you are, mark rooms as seen.
    pub fn update(&mut self, pos: Vec3, dt: f32) {
        let (built, dropped) = self.stream.update(&self.layout.regions, pos.x, pos.z);
        for i in built {
            self.furn[i] = Some(furnish(&self.plan, &self.layout, i));
            self.built += 1;
        }
        for i in dropped {
            self.furn[i] = None;
            self.dropped += 1;
        }
        self.here = self.layout.region_at(pos);
        if let Some(i) = self.here {
            let reg = &self.layout.regions[i];
            let target = match reg.kind {
                Kind::Foyer => 0.0,
                Kind::Hall(a) => a as f32,
                Kind::Room(k) => wing_of(k) as f32,
            };
            self.wing_f += (target - self.wing_f) * (1.0 - (-dt * 1.2).exp());
            if let Kind::Room(k) = reg.kind {
                if !self.visited.contains(&k) {
                    self.visited.push(k);
                    self.new_visits.push(k);
                }
            }
        }
    }

    /// Is the wall or floor cell in a region that is built (or in no region)?
    pub fn cell_built(&self, x: usize, z: usize) -> bool {
        let o = self.layout.owner[z * W + x];
        o < 0 || self.stream.loaded[o as usize]
    }

    /// The nearest thing you can touch, if you stand beside one.
    /// The music box: on the floor just beside where you come down.
    pub fn music_box(&self) -> Vec3 {
        let (sx, sz) = (self.layout.start.0 as i32, self.layout.start.1 as i32);
        for (dx, dz) in [(2, 2), (-2, 2), (2, -2), (-2, -2), (3, 0), (0, 3), (-3, 0), (0, -3), (1, 1), (-1, 1)] {
            if self.layout.grid.floor(sx + dx, sz + dz) {
                return place::world(((sx + dx) as usize, (sz + dz) as usize));
            }
        }
        place::world(self.layout.start) + Vec3::new(1.5, 0.0, 1.5)
    }

    pub fn pin_near(&self, pos: Vec3) -> Option<Pin> {
        let mut best: Option<(f32, &Pin)> = None;
        for f in self.furn.iter().flatten() {
            for p in &f.pins {
                let d = (p.at.x - pos.x).hypot(p.at.z - pos.z);
                if d < REACH && best.map_or(true, |b| d < b.0) {
                    best = Some((d, p));
                }
            }
        }
        best.map(|b| b.1.clone())
    }

    /// The newest room you have not walked into yet.
    pub fn newest_unvisited(&self) -> Option<u32> {
        let mut rooms = self.plan.rooms();
        rooms.retain(|r| !self.visited.contains(r));
        rooms.last().copied()
    }

    pub fn room_centre(&self, room: u32) -> Option<Vec3> {
        self.layout.region_of_room(room).map(|i| self.layout.regions[i].centre())
    }

    /// The one thing to do: go to the newest room you have not seen.
    pub fn next_step(&self) -> Option<(String, Vec3)> {
        let room = self.newest_unvisited()?;
        let at = self.room_centre(room)?;
        let line = if room == DEEPEST {
            "the deepest room is open: someone is waiting".to_string()
        } else if self.fresh.contains(&room) {
            "a new room has grown: go and see it".to_string()
        } else {
            "a room you have not been into".to_string()
        };
        Some((line, at))
    }

    /// Name of the part of the basement you stand in.
    pub fn place_name(&self) -> String {
        match self.here.map(|i| self.layout.regions[i].kind) {
            Some(Kind::Foyer) | None => "THE FOYER".into(),
            Some(Kind::Hall(a)) => format!("WING {} · {}", ["I", "II", "III", "IV"][a as usize % 4], WING_NAMES[a as usize % 4]),
            Some(Kind::Room(k)) if k == DEEPEST => "THE DEEPEST ROOM".into(),
            Some(Kind::Room(k)) => format!("WING {} · {}", ["I", "II", "III", "IV"][wing_of(k)], WING_NAMES[wing_of(k)]),
        }
    }

    /// Lights of everything built, nearest first.
    pub fn lights(&self, pos: Vec3, max: usize) -> Vec<(Vec3, f32, [f32; 3])> {
        let mut v: Vec<(Vec3, f32, [f32; 3])> = self.furn.iter().flatten().flat_map(|f| f.lights.iter().copied()).collect();
        v.sort_by(|a, b| (a.0 - pos).length().total_cmp(&(b.0 - pos).length()));
        v.truncate(max);
        v
    }

    /// Where the shadow stands in the deepest room, if it is open.
    pub fn shadow_spot(&self) -> Option<Pos> {
        let i = self.layout.region_of_room(DEEPEST)?;
        let r = &self.layout.regions[i];
        Some((r.x1 - 3, (r.z0 + r.z1) / 2))
    }
}

/// Make a dream of the basement: the layout is the grid, the stairs up are the portal.
pub fn apply(d: &mut Dream, lay: &Layout) {
    d.theme = Theme::Lobby;
    d.grid = lay.grid.clone();
    let n = W * H;
    d.start = lay.start;
    d.portal = lay.portal;
    d.shard = lay.start;
    d.sigils.clear();
    d.spawns.clear();
    d.props.clear();
    d.veins = vec![false; n];
    d.fog = vec![false; n];
    d.belts = vec![0; n];
    d.gates.clear();
    d.pads.clear();
    d.route = vec![lay.start];
    d.nightmare = false;
    d.name = "THE BASEMENT".into();
    d.line = "the part of you that keeps what you read".into();
    d.size = crate::dream::Size::Small;
    d.districts.clear();
    d.hub = None;
    d.pieces.clear();
    d.caches.clear();
    d.tokens.clear();
    d.exits.clear();
    d.springs.clear();
    d.lanterns.clear();
    d.planes.clear();
    d.cache_plane.clear();
    d.token_plane.clear();
    d.npcs.clear();
    d.critters.clear();
    d.keepsake = None;
}

/// A line for the shadow's room, by how far along you are.
pub fn shadow_line(plan: &Plan) -> &'static str {
    if plan.shadow_spoke {
        "it sits beside you. you are not carrying it alone any more."
    } else if plan.own.len() as u32 >= OWN_ROOMS {
        "it is ready. the last dream is where it will speak."
    } else {
        "it looks up. it does not speak yet. there are notes you have not read."
    }
}

/// Where the stairway down stands in a Lobby dream: some way from the start, on open floor.
pub fn stairs_cell(d: &Dream) -> Option<Pos> {
    if d.nightmare {
        return None;
    }
    let g = &d.grid;
    let dist = g.dists(d.start);
    let mut rng = Rng::new(d.seed ^ 0x57A1_25D0);
    let busy: Vec<Pos> = std::iter::once(d.start).chain(std::iter::once(d.portal)).chain(d.exits.iter().map(|e| e.pos)).chain(d.pieces.iter().copied()).collect();
    let open = |x: i32, z: i32| (-1..=1).all(|dz| (-1..=1).all(|dx| g.floor(x + dx, z + dz)));
    let mut cands: Vec<Pos> = vec![];
    for z in 0..g.h {
        for x in 0..g.w {
            let dd = dist[g.idx(x, z)];
            if (4..=9).contains(&dd) && open(x as i32, z as i32) && busy.iter().all(|b| (b.0 as i32 - x as i32).abs() + (b.1 as i32 - z as i32).abs() >= 4) {
                cands.push((x, z));
            }
        }
    }
    if cands.is_empty() {
        // Anywhere reachable, however tight.
        for z in 0..g.h {
            for x in 0..g.w {
                let dd = dist[g.idx(x, z)];
                if dd >= 3 && g.floor(x as i32, z as i32) {
                    cands.push((x, z));
                }
            }
        }
    }
    if cands.is_empty() {
        None
    } else {
        Some(cands[rng.below(cands.len())])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    fn plan(seed: u64, n: u32, dreamers: &[u32]) -> Plan {
        Plan { save_seed: seed, own: (0..n).collect(), dreamers: dreamers.to_vec(), ..Default::default() }
    }

    fn reach(l: &Layout) -> Vec<bool> {
        let g = &l.grid;
        let mut seen = vec![false; g.w * g.h];
        let mut q = VecDeque::new();
        seen[g.idx(l.start.0, l.start.1)] = true;
        q.push_back(l.start);
        while let Some((x, z)) = q.pop_front() {
            for (dx, dz) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (nx, nz) = (x as i32 + dx, z as i32 + dz);
                if g.floor(nx, nz) && !seen[g.idx(nx as usize, nz as usize)] {
                    seen[g.idx(nx as usize, nz as usize)] = true;
                    q.push_back((nx as usize, nz as usize));
                }
            }
        }
        seen
    }

    #[test]
    fn a_room_appears_for_each_note_of_yours_that_you_read() {
        let mut last = 0;
        for n in 0..=12u32 {
            let p = plan(11, n, &[]);
            let l = Layout::build(&p);
            let rooms = l.regions.iter().filter(|r| r.room().is_some()).count() as u32;
            // The gate of a wing is its first note's room; the deepest is one more, from the last act.
            assert_eq!(rooms, n + if n >= 9 { 1 } else { 0 }, "{n} notes");
            assert_eq!(p.rooms().len() as u32, rooms);
            let cells = l.floor_cells();
            assert!(cells > last, "{n} notes should add floor ({cells} vs {last})");
            last = cells;
            for k in 0..n {
                assert!(l.region_of_room(k).is_some(), "note {k} has no room at {n} notes");
            }
        }
    }

    #[test]
    fn rooms_group_into_four_wings_that_deepen_with_the_acts() {
        let l = Layout::build(&plan(5, 12, &[]));
        let mut x_of_wing = [0usize; 4];
        for k in 0..12u32 {
            let r = &l.regions[l.region_of_room(k).unwrap()];
            assert_eq!(wing_of(k), (k / 3) as usize);
            x_of_wing[wing_of(k)] = x_of_wing[wing_of(k)].max(r.x0);
        }
        assert!(x_of_wing.windows(2).all(|w| w[0] < w[1]), "each wing lies further along: {x_of_wing:?}");
        let d = &l.regions[l.region_of_room(DEEPEST).unwrap()];
        assert!(d.x0 > x_of_wing[3]);
    }

    #[test]
    fn the_deepest_room_waits_for_the_last_act() {
        for n in 0..9 {
            assert!(!plan(3, n, &[]).deepest_open());
            let l = Layout::build(&plan(3, n, &[]));
            assert!(l.region_of_room(DEEPEST).is_none(), "{n}");
        }
        let p = plan(3, 9, &[]);
        assert!(p.deepest_open());
        assert!(Layout::build(&p).region_of_room(DEEPEST).is_some());
        assert_eq!(p.rooms().last(), Some(&DEEPEST));
        // Before it opens, the last hall has a sealed door.
        assert!(Layout::build(&plan(3, 7, &[])).sealed.is_some());
        assert!(Layout::build(&p).sealed.is_none());
    }

    #[test]
    fn every_room_and_alcove_can_be_walked_to() {
        for seed in [1u64, 2, 3, 77, 4242] {
            for n in 0..=12u32 {
                let p = plan(seed, n, &[1, 2, 3, 4, 5, 6, 7, 8]);
                let l = Layout::build(&p);
                let seen = reach(&l);
                for (i, r) in l.regions.iter().enumerate() {
                    let c = r.centre();
                    let (cx, cz) = crate::sim::cell_of(c.x, c.z);
                    assert!(seen[l.grid.idx(cx as usize, cz as usize)], "seed {seed} n {n}: region {i} {:?} is cut off", r.kind);
                }
                for a in &l.alcoves {
                    assert!(seen[l.grid.idx(a.x0, a.z0)], "alcove of {} is cut off", a.dreamer);
                }
                let (px, pz) = l.portal;
                assert!(seen[l.grid.idx(px, pz)], "the stairs up must be reachable");
            }
        }
    }

    #[test]
    fn the_layout_is_the_same_every_time_for_a_save_and_differs_between_saves() {
        let a = Layout::build(&plan(99, 12, &[2, 5]));
        let b = Layout::build(&plan(99, 12, &[2, 5]));
        assert_eq!(a, b);
        let differs = (1..12u64).any(|s| Layout::build(&plan(s, 12, &[2, 5])).grid.cells != a.grid.cells);
        assert!(differs, "other saves lay the basement out differently");
        // The furniture is steady too.
        let fa = furnish(&plan(99, 12, &[]), &a, a.region_of_room(4).unwrap());
        let fb = furnish(&plan(99, 12, &[]), &b, b.region_of_room(4).unwrap());
        assert_eq!(fa.items.len(), fb.items.len());
        assert!(fa.items.iter().zip(&fb.items).all(|(x, y)| x.pos == y.pos && x.color == y.color));
    }

    #[test]
    fn a_room_is_furnished_from_its_note() {
        let mut p = plan(8, 6, &[]);
        p.found_in = vec![(4, ALL_THEMES.iter().position(|t| *t == Theme::DrownedLibrary).unwrap() as u32)];
        let l = Layout::build(&p);
        let reg = l.region_of_room(4).unwrap();
        let f = furnish(&p, &l, reg);
        let pin = f.pins.iter().find(|p| p.kind == PinKind::Note(4)).expect("the note is pinned to a wall");
        let me = lore::dreamer(8, 0);
        let n = lore::note(&me, 4, Theme::DrownedLibrary);
        assert_eq!(pin.label, n.title);
        assert!(pin.sub.contains(n.object), "{} / {}", pin.sub, n.object);
        assert!(pin.sub.contains(Theme::DrownedLibrary.spec().name));
        assert!(!f.place.is_empty(), "a piece of your real place");
        assert!(f.items.len() >= 12 && !f.lights.is_empty());
        // The pin is inside its room and reachable.
        assert!(l.regions[reg].contains(pin.at));
        // Objects are shaped by what they are.
        assert_ne!(object_shape("paper plane").0, object_shape("sticky note").0);
        // Deeper wings hold truer pieces of the place.
        let c0 = furnish(&plan(8, 12, &[]), &Layout::build(&plan(8, 12, &[])), Layout::build(&plan(8, 12, &[])).region_of_room(1).unwrap()).place[0].1;
        let l12 = Layout::build(&plan(8, 12, &[]));
        let c3 = furnish(&plan(8, 12, &[]), &l12, l12.region_of_room(10).unwrap()).place[0].1;
        assert!(c3 > c0 + 0.3, "{c0} -> {c3}");
    }

    #[test]
    fn each_collected_dreamer_gets_an_alcove() {
        for n in 0..=8usize {
            let ids: Vec<u32> = (1..=n as u32).collect();
            let p = plan(21, 3, &ids);
            let l = Layout::build(&p);
            assert_eq!(l.alcoves.len(), n);
            let f = furnish(&p, &l, 0);
            assert_eq!(f.pins.iter().filter(|p| matches!(p.kind, PinKind::Dreamer(_))).count(), n);
        }
        // They do not overlap.
        let l = Layout::build(&plan(21, 3, &[1, 2, 3, 4, 5, 6, 7, 8]));
        for (i, a) in l.alcoves.iter().enumerate() {
            for b in &l.alcoves[i + 1..] {
                let apart = a.x1 + 1 < b.x0 || b.x1 + 1 < a.x0 || a.north != b.north;
                assert!(apart, "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn rooms_load_by_distance_and_stay_loaded_across_the_gap() {
        let p = plan(4, 12, &[]);
        let l = Layout::build(&p);
        let mut s = Streamer::new(l.regions.len());
        // At the start only the near rooms are built.
        let (built, _) = s.update(&l.regions, l.start.0 as f32 * CELL, l.start.1 as f32 * CELL);
        assert!(!built.is_empty() && s.count() < l.regions.len(), "{} of {}", s.count(), l.regions.len());
        assert!(s.loaded[0], "the foyer is built where you stand");
        let far = l.region_of_room(11).unwrap();
        assert!(!s.loaded[far], "a room at the other end is not built");
        // Walk toward it: it is built once within LOAD_R...
        let r = &l.regions[far];
        let c = r.centre();
        let mut x = l.start.0 as f32 * CELL;
        while !s.loaded[far] && x < 400.0 {
            x += 1.0;
            s.update(&l.regions, x, SPINE as f32 * CELL);
        }
        assert!(s.loaded[far]);
        assert!(r.dist(x, SPINE as f32 * CELL) <= LOAD_R + 1.0);
        // ...and the foyer is dropped far behind.
        assert!(!s.loaded[0]);
        let _ = c;
    }

    #[test]
    fn streaming_has_hysteresis_so_the_edge_does_not_flicker() {
        let regions = vec![Region { kind: Kind::Room(0), x0: 50, z0: 10, x1: 58, z1: 18, pin_side: Side::N }];
        let mut s = Streamer::new(1);
        let (z, edge) = (28.0, 50.0 * CELL);
        // Just outside the load radius: nothing.
        s.update(&regions, edge - LOAD_R - 2.0, z);
        assert!(!s.loaded[0]);
        s.update(&regions, edge - LOAD_R + 1.0, z);
        assert!(s.loaded[0]);
        // Stepping back and forth across the load radius changes nothing.
        let mut flips = 0;
        let mut prev = s.loaded[0];
        for i in 0..200 {
            let x = edge - LOAD_R + if i % 2 == 0 { -3.0 } else { 3.0 };
            s.update(&regions, x, z);
            if s.loaded[0] != prev {
                flips += 1;
                prev = s.loaded[0];
            }
        }
        assert_eq!(flips, 0, "no thrash at the edge");
        // It goes only once you are past the unload radius.
        s.update(&regions, edge - UNLOAD_R + 1.0, z);
        assert!(s.loaded[0]);
        let (_, dropped) = s.update(&regions, edge - UNLOAD_R - 1.0, z);
        assert_eq!(dropped, vec![0]);
        assert!(UNLOAD_R > LOAD_R + 8.0);
    }

    #[test]
    fn only_built_rooms_hold_furniture() {
        let p = plan(6, 12, &[1, 2]);
        let mut b = Basement::new(p);
        let c = b.layout.start;
        b.update(Vec3::new(c.0 as f32 * CELL, 0.0, c.1 as f32 * CELL), 0.016);
        let built = b.furn.iter().filter(|f| f.is_some()).count();
        assert!(built >= 1 && built < b.layout.regions.len());
        assert_eq!(built, b.stream.count());
        // Walk to the far end: the first rooms are dropped.
        let d = b.room_centre(DEEPEST).unwrap();
        for i in 0..=100 {
            let x = c.0 as f32 * CELL + (d.x - c.0 as f32 * CELL) * i as f32 / 100.0;
            b.update(Vec3::new(x, 0.0, SPINE as f32 * CELL + 1.0), 0.016);
        }
        assert!(b.dropped > 0 && b.furn[0].is_none());
        assert!(b.built as usize > built);
    }

    #[test]
    fn the_step_points_at_the_newest_room_you_have_not_walked_into() {
        let p = plan(7, 5, &[]);
        let mut b = Basement::new(p);
        assert_eq!(b.newest_unvisited(), Some(4));
        let (line, at) = b.next_step().unwrap();
        assert!(line.contains("new room"), "{line}");
        assert_eq!(at, b.room_centre(4).unwrap());
        // Walking into it moves the marker on to the next newest.
        let c = b.room_centre(4).unwrap();
        b.update(c, 0.1);
        assert!(b.visited.contains(&4) && b.new_visits == vec![4]);
        assert_eq!(b.newest_unvisited(), Some(3));
        for k in 0..4 {
            let c = b.room_centre(k).unwrap();
            b.update(c, 0.1);
        }
        assert_eq!(b.newest_unvisited(), None);
        assert!(b.next_step().is_none());
    }

    #[test]
    fn rooms_that_were_here_last_time_are_not_new() {
        let mut p = plan(7, 5, &[]);
        p.known = vec![0, 1, 2];
        p.visited = vec![0, 1, 2];
        let b = Basement::new(p);
        assert_eq!(b.fresh, vec![3, 4]);
        assert_eq!(b.newest_unvisited(), Some(4));
    }

    #[test]
    fn plans_come_from_the_save() {
        let mut l = Lore::new(31);
        for k in [0, 1, 2, 3] {
            l.found(0, k);
        }
        l.found(5, 0);
        l.dreamers = vec![5];
        l.found_in.push((3, 7));
        l.basement_visited = vec![1];
        let p = Plan::from_lore(&l);
        assert_eq!(p.own, vec![0, 1, 2, 3]);
        assert_eq!(p.dreamers, vec![5]);
        assert_eq!(p.theme_of(3), ALL_THEMES[7]);
        assert_eq!(p.visited, vec![1]);
        assert_eq!(p.act(), 1);
        // A note with no record of its dream still gets a steady one.
        assert_eq!(p.theme_of(0), p.theme_of(0));
    }

    #[test]
    fn the_light_goes_from_warm_to_deep_without_going_cold() {
        let (_, _, l0, f0) = wing_palette(0.0);
        let (_, _, l3, f3) = wing_palette(3.0);
        assert!(l0[0] > l0[2] && l3[0] > 0.5, "warm light in every wing");
        assert!(f3[0] + f3[1] + f3[2] < f0[0] + f0[1] + f0[2], "deeper is darker");
        let (a, _, _, _) = wing_palette(1.5);
        assert!(a[0] > 0.0);
    }

    #[test]
    fn the_stairs_stand_on_open_floor_in_a_lobby() {
        for seed in 1..12u64 {
            let d = crate::dream::generate(Theme::Lobby, 1, seed, false, false);
            let c = stairs_cell(&d).expect("a lobby has room for stairs");
            assert!(d.grid.floor(c.0 as i32, c.1 as i32));
            assert_ne!(c, d.start);
        }
        let n = crate::dream::generate(Theme::Lobby, 5, 3, false, true);
        assert!(stairs_cell(&n).is_none(), "no stairs in a nightmare");
    }
}
