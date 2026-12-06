//! The Greywold: a heightfield with six zones, the forest that grows on it, the trails,
//! the hut, and every place you can stand and press E.

use std::collections::HashMap;

use dust_engine::glam::{Mat4, Quat, Vec2, Vec3};
use dust_engine::mesh::modeling::Builder;
use dust_engine::mesh::MeshData;
use dust_engine::terrain::{fbm, Heightmap, TerrainChunks};

use crate::models::Model;
use crate::species::{Kind, Zone};

pub const HALF: f32 = 200.0;
pub const CELL: f32 = 1.6;
pub const WATER_Y: f32 = -1.1;
/// The cloud sea beneath Needle Ridge.
pub const SEA_Y: f32 = 9.0;
pub const HUT: Vec3 = Vec3::new(4.0, 0.0, -6.0);
pub const SHED: Vec3 = Vec3::new(-9.0, 0.0, -6.0);
pub const RADIO: Vec3 = Vec3::new(10.5, 0.0, -2.5);
pub const FIREPIT: Vec3 = Vec3::new(-2.0, 0.0, 2.0);

pub const TAPES: usize = 7;
pub const FILMS: usize = 10;
pub const BULBS: usize = 6;
pub const TRAPS: usize = 6;

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[derive(Clone, Debug)]
pub struct Item {
    pub model: Model,
    pub pos: Vec3,
    pub scale: f32,
    pub yaw: f32,
    pub tint: [f32; 3],
    pub sway: bool,
    pub emissive: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpotKind {
    Bed,
    Darkroom,
    Radio,
    Orrin,
    Tape(usize),
    Film(usize),
    Bulbs(usize),
    Trap(usize),
    /// The last plate: the Elder's clearing.
    Heart,
}

#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub kind: SpotKind,
    pub pos: Vec3,
    pub radius: f32,
}

pub struct World {
    pub map: Heightmap,
    pub chunks: TerrainChunks,
    pub items: Vec<Item>,
    /// Collision circles: (centre, radius).
    pub colliders: Vec<(Vec2, f32)>,
    /// Axis-aligned boxes: (min, max).
    pub boxes: Vec<(Vec2, Vec2)>,
    grid: HashMap<(i32, i32), Vec<u32>>,
    pub trails: Vec<Vec<Vec2>>,
    pub boardwalk: Vec<Vec2>,
    pub spots: Vec<Spot>,
    pub haunts: Vec<(Kind, Vec3)>,
    pub pads: Vec<Vec3>,
    pub lamps: Vec<Vec3>,
    pub kilns: Vec<Vec3>,
    pub snags: Vec<Vec3>,
}

fn catmull(pts: &[Vec2], sub: usize) -> Vec<Vec2> {
    let mut out = Vec::new();
    for i in 0..pts.len() - 1 {
        let p0 = pts[i.saturating_sub(1)];
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = pts[(i + 2).min(pts.len() - 1)];
        for k in 0..sub {
            let t = k as f32 / sub as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            out.push(0.5 * ((2.0 * p1) + (-p0 + p2) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2 + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3));
        }
    }
    out.push(*pts.last().unwrap());
    out
}

fn seg_dist(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0.0, 1.0);
    (p - (a + ab * t)).length()
}

fn poly_dist(p: Vec2, line: &[Vec2]) -> f32 {
    line.windows(2).map(|w| seg_dist(p, w[0], w[1])).fold(f32::MAX, f32::min)
}

fn trail_defs() -> Vec<Vec<Vec2>> {
    let v = Vec2::new;
    vec![
        catmull(&[v(-6.0, 4.0), v(-30.0, 2.0), v(-58.0, -4.0), v(-84.0, -10.0), v(-98.0, -18.0)], 8),
        catmull(&[v(8.0, 0.0), v(34.0, -12.0), v(62.0, -28.0), v(84.0, -42.0)], 8),
        catmull(&[v(-4.0, 10.0), v(-22.0, 42.0), v(-40.0, 78.0), v(-62.0, 104.0)], 8),
        catmull(&[v(6.0, 10.0), v(38.0, 42.0), v(74.0, 74.0), v(104.0, 98.0)], 8),
        catmull(&[v(2.0, -10.0), v(2.0, -52.0), v(-6.0, -100.0), v(0.0, -140.0)], 8),
    ]
}

fn boardwalk_def() -> Vec<Vec2> {
    let v = Vec2::new;
    catmull(&[v(-98.0, -18.0), v(-110.0, -26.0), v(-118.0, -36.0), v(-122.0, -48.0), v(-114.0, -58.0)], 8)
}

/// The shape of the land, before anything grows on it.
pub fn height(x: f32, z: f32) -> f32 {
    let n1 = fbm(x * 0.018 + 31.0, z * 0.018 + 17.0, 4, 7) - 0.5;
    let n2 = fbm(x * 0.07, z * 0.07, 3, 11) - 0.5;
    let mut h = n1 * 11.0 + n2 * 1.8 + 1.0;
    let p = Vec2::new(x, z);
    let zone = |zn: Zone, outer: f32, inner: f32| -> f32 {
        let (cx, cz, r) = zn.centre();
        smooth(r + outer, r - inner, p.distance(Vec2::new(cx, cz)))
    };
    // Hush Meadow: gently flat.
    let w = zone(Zone::Meadow, 18.0, 8.0);
    h = lerp(h, 0.2 + n2 * 1.0, w);
    // The Mere: a basin with islands.
    let (mx, mz, mr) = Zone::Mere.centre();
    let w = zone(Zone::Mere, 26.0, 6.0);
    let isl = fbm(x * 0.05 + 5.0, z * 0.05 + 9.0, 3, 21);
    let md = p.distance(Vec2::new(mx, mz)) / mr;
    let basin = -3.4 + n2 * 1.2 + 4.4 * smooth(0.6, 0.78, isl) * (1.0 - md * 0.5) + 3.5 * smooth(0.62, 0.95, md);
    h = lerp(h, basin, w);
    // The Orchard: terraced and level.
    let w = zone(Zone::Orchard, 24.0, 6.0);
    h = lerp(h, 2.4 + n2 * 0.9, w);
    // Kiln Hollow: a bowl with a lip.
    let (kx, kz, kr) = Zone::Kiln.centre();
    let kd = p.distance(Vec2::new(kx, kz)) / kr;
    let w = zone(Zone::Kiln, 24.0, 4.0);
    let bowl = -5.2 * (1.0 - kd * kd).max(0.0) + 2.2 * smooth(0.55, 0.9, kd) + n2 * 0.9;
    h = lerp(h, bowl, w);
    // Needle Ridge: a plateau that ends in a cliff over the cloud sea.
    let (rx, rz, rr) = Zone::Ridge.centre();
    let dir = (Vec2::new(rx, rz) - Vec2::ZERO).normalize();
    let u = (p - Vec2::new(rx, rz)).dot(dir);
    let w = zone(Zone::Ridge, 48.0, 6.0);
    let plateau = 20.0 - 42.0 * smooth(16.0, 24.0, u) + n2 * 2.2;
    h = lerp(h, plateau, w);
    // The Heart: a round clearing.
    let w = zone(Zone::Heart, 22.0, 10.0);
    h = lerp(h, 3.0 + n2 * 0.4, w);
    h
}

fn zone_at(x: f32, z: f32) -> Option<Zone> {
    Zone::ALL.into_iter().find(|zn| {
        let (cx, cz, r) = zn.centre();
        Vec2::new(x - cx, z - cz).length() < r
    })
}

impl World {
    pub fn build() -> Self {
        let n = (2.0 * HALF / CELL) as usize + 1;
        let map = Heightmap::from_fn(n, n, CELL, Vec2::new(-HALF, -HALF), |x, z| height(x, z));
        let chunks = TerrainChunks::new(&map, 25, vec![70.0, 130.0, 210.0]);
        let mut w = World {
            map,
            chunks,
            items: Vec::new(),
            colliders: Vec::new(),
            boxes: Vec::new(),
            grid: HashMap::new(),
            trails: trail_defs(),
            boardwalk: boardwalk_def(),
            spots: Vec::new(),
            haunts: Vec::new(),
            pads: Vec::new(),
            lamps: Vec::new(),
            kilns: Vec::new(),
            snags: Vec::new(),
        };
        w.plant();
        w.place_hut();
        w.place_story();
        w.reindex();
        w
    }

    pub fn terrain_y(&self, x: f32, z: f32) -> f32 {
        self.map.height_at(x, z)
    }

    pub fn trail_dist(&self, p: Vec2) -> f32 {
        let t = self.trails.iter().map(|l| poly_dist(p, l)).fold(f32::MAX, f32::min);
        t.min(poly_dist(p, &self.boardwalk))
    }

    pub fn on_boardwalk(&self, p: Vec2) -> bool {
        poly_dist(p, &self.boardwalk) < 1.0
    }

    /// Where your feet land: the ground, or the boardwalk planks above the water.
    pub fn floor(&self, x: f32, z: f32) -> f32 {
        let g = self.map.height_at(x, z);
        if self.on_boardwalk(Vec2::new(x, z)) {
            g.max(WATER_Y + 0.3)
        } else {
            g
        }
    }

    pub fn in_deep_water(&self, x: f32, z: f32) -> bool {
        self.map.height_at(x, z) < WATER_Y - 0.65 && !self.on_boardwalk(Vec2::new(x, z))
    }

    fn reindex(&mut self) {
        self.grid.clear();
        for (i, (c, _)) in self.colliders.iter().enumerate() {
            self.grid.entry(((c.x / 8.0).floor() as i32, (c.y / 8.0).floor() as i32)).or_default().push(i as u32);
        }
    }

    /// True if a body of radius `r` at `p` overlaps a tree, rock or building.
    pub fn blocked(&self, p: Vec2, r: f32) -> bool {
        let (cx, cz) = ((p.x / 8.0).floor() as i32, (p.y / 8.0).floor() as i32);
        for dx in -1..=1 {
            for dz in -1..=1 {
                if let Some(v) = self.grid.get(&(cx + dx, cz + dz)) {
                    for &i in v {
                        let (c, cr) = self.colliders[i as usize];
                        if c.distance_squared(p) < (cr + r) * (cr + r) {
                            return true;
                        }
                    }
                }
            }
        }
        self.boxes.iter().any(|(lo, hi)| p.x > lo.x - r && p.x < hi.x + r && p.y > lo.y - r && p.y < hi.y + r)
    }

    /// Pushes a circle out of whatever it overlaps; returns the corrected position.
    pub fn slide(&self, from: Vec2, to: Vec2, r: f32) -> Vec2 {
        if !self.blocked(to, r) {
            return to;
        }
        let tx = Vec2::new(to.x, from.y);
        if !self.blocked(tx, r) {
            return tx;
        }
        let tz = Vec2::new(from.x, to.y);
        if !self.blocked(tz, r) {
            return tz;
        }
        from
    }

    // ---- building the forest ---------------------------------------------------------

    fn item(&mut self, model: Model, pos: Vec3, scale: f32, yaw: f32, tint: [f32; 3], radius: f32) {
        let sway = matches!(model, Model::Spruce | Model::Birch | Model::Alder | Model::Apple | Model::Pine | Model::Oak | Model::Fern | Model::Reed | Model::Grass);
        if radius > 0.0 {
            self.colliders.push((Vec2::new(pos.x, pos.z), radius));
        }
        self.items.push(Item { model, pos, scale, yaw, tint, sway, emissive: 0.0 });
    }

    fn plant(&mut self) {
        let mut rng = Rng(0xBADC0DE5);
        let cellsz = 6.5;
        let n = (2.0 * (HALF - 8.0) / cellsz) as i32;
        let hut = Vec2::new(HUT.x, HUT.z);
        for i in 0..n {
            for j in 0..n {
                let x = -(HALF - 8.0) + (i as f32 + rng.next()) * cellsz;
                let z = -(HALF - 8.0) + (j as f32 + rng.next()) * cellsz;
                let p = Vec2::new(x, z);
                let h = height(x, z);
                let slope = (height(x + 1.0, z) - height(x - 1.0, z)).abs().max((height(x, z + 1.0) - height(x, z - 1.0)).abs()) * 0.5;
                if slope > 0.9 || h < WATER_Y - 0.5 && zone_at(x, z) != Some(Zone::Mere) {
                    continue;
                }
                let td = trail_defs_dist(p, &self.trails, &self.boardwalk);
                if td < 3.4 || p.distance(hut) < 17.0 || p.distance(Vec2::ZERO) < 6.0 {
                    continue;
                }
                let zone = zone_at(x, z);
                let roll = rng.next();
                let sc = rng.range(0.85, 1.3);
                let yaw = rng.range(0.0, 6.28);
                let tint = [rng.range(0.9, 1.05), rng.range(0.92, 1.05), rng.range(0.9, 1.05)];
                let pos = Vec3::new(x, h, z);
                let on_land = h > WATER_Y + 0.2;
                match zone {
                    Some(Zone::Meadow) => {
                        if roll < 0.22 {
                            self.item(Model::Birch, pos, sc, yaw, tint, 0.28 * sc);
                        } else if roll < 0.28 {
                            self.item(Model::Spruce, pos, sc * 0.9, yaw, tint, 0.3 * sc);
                        } else if roll < 0.5 {
                            self.item(Model::Fern, pos, sc, yaw, tint, 0.0);
                        } else if roll < 0.56 {
                            self.item(Model::Mushrooms, pos, sc, yaw, tint, 0.0);
                        }
                    }
                    Some(Zone::Mere) => {
                        if h < WATER_Y - 0.1 {
                            if h > WATER_Y - 0.9 && roll < 0.8 {
                                self.item(Model::Reed, pos + Vec3::new(0.0, 0.0, 0.0), sc, yaw, tint, 0.0);
                            } else if roll < 0.12 {
                                self.item(Model::Pad, Vec3::new(x, WATER_Y + 0.02, z), sc, yaw, tint, 0.0);
                            }
                        } else if roll < 0.28 {
                            self.item(Model::Snag, pos, sc, yaw, tint, 0.3 * sc);
                        } else if roll < 0.5 {
                            self.item(Model::Alder, pos, sc, yaw, tint, 0.25 * sc);
                        } else if roll < 0.65 {
                            self.item(Model::Reed, pos, sc, yaw, tint, 0.0);
                        } else if roll < 0.72 {
                            self.item(Model::Log, pos, sc, yaw, tint, 0.0);
                        }
                    }
                    Some(Zone::Orchard) => {
                        if roll < 0.12 {
                            self.item(Model::Fern, pos, sc, yaw, tint, 0.0);
                        } else if roll < 0.2 {
                            self.item(Model::Rock, pos, sc, yaw, tint, 0.3 * sc);
                        }
                    }
                    Some(Zone::Kiln) => {
                        if roll < 0.35 {
                            self.item(Model::Burnt, pos, sc, yaw, tint, 0.28 * sc);
                        } else if roll < 0.42 {
                            self.item(Model::Stump, pos, sc, yaw, tint, 0.4 * sc);
                        } else if roll < 0.52 {
                            self.item(Model::Rock, pos, sc, yaw, tint, 0.3 * sc);
                        } else if roll < 0.58 {
                            self.item(Model::Log, pos, sc, yaw, [0.5, 0.5, 0.5], 0.0);
                        }
                    }
                    Some(Zone::Ridge) => {
                        if roll < 0.35 && h > 6.0 {
                            self.item(if roll < 0.2 { Model::Pine } else { Model::Spruce }, pos, sc, yaw, tint, 0.3 * sc);
                        } else if roll < 0.5 {
                            self.item(Model::Rock, pos, sc * 1.4, yaw, tint, 0.45 * sc);
                        }
                    }
                    Some(Zone::Heart) => {
                        if roll < 0.08 {
                            self.item(Model::Fern, pos, sc, yaw, tint, 0.0);
                        }
                    }
                    None => {
                        if !on_land {
                            continue;
                        }
                        if roll < 0.5 {
                            self.item(Model::Spruce, pos, sc, yaw, tint, 0.3 * sc);
                        } else if roll < 0.68 {
                            self.item(Model::Birch, pos, sc, yaw, tint, 0.26 * sc);
                        } else if roll < 0.8 {
                            self.item(Model::Alder, pos, sc, yaw, tint, 0.25 * sc);
                        } else if roll < 0.9 {
                            self.item(Model::Fern, pos, sc, yaw, tint, 0.0);
                        } else if roll < 0.94 {
                            self.item(Model::Rock, pos, sc, yaw, tint, 0.35 * sc);
                        } else if roll < 0.97 {
                            self.item(Model::Log, pos, sc, yaw, tint, 0.0);
                        }
                    }
                }
            }
        }
        // The orchard: a grid of old apple trees, and low walls between the rows.
        let (ox, oz, or) = Zone::Orchard.centre();
        let mut gx = -or + 4.0;
        while gx < or - 3.0 {
            let mut gz = -or + 4.0;
            while gz < or - 3.0 {
                let (x, z) = (ox + gx + rng.range(-1.2, 1.2), oz + gz + rng.range(-1.2, 1.2));
                let p = Vec2::new(x, z);
                if p.distance(Vec2::new(ox, oz)) < or - 4.0 && trail_defs_dist(p, &self.trails, &self.boardwalk) > 3.6 {
                    let sc = rng.range(0.9, 1.25);
                    self.item(Model::Apple, Vec3::new(x, height(x, z), z), sc, rng.range(0.0, 6.28), [1.0, 1.0, 1.0], 0.34 * sc);
                }
                gz += 10.0;
            }
            gx += 10.0;
        }
        for k in 0..16 {
            let a = k as f32 * 0.9;
            let (x, z) = (ox + a.cos() * or * 0.78, oz + a.sin() * or * 0.78);
            if trail_defs_dist(Vec2::new(x, z), &self.trails, &self.boardwalk) > 4.0 {
                self.item(Model::WallSeg, Vec3::new(x, height(x, z) - 0.05, z), 1.0, a + 1.57, [1.0, 1.0, 1.0], 0.0);
                for s in [-0.9f32, 0.0, 0.9] {
                    let c = Vec2::new(x + (a + 1.57).cos() * s * 1.0, z - (a + 1.57).sin() * s * 1.0);
                    self.colliders.push((c, 0.55));
                }
            }
        }
        // Dead trees at the north of the orchard for the owl.
        for k in 0..4 {
            let x = ox - 24.0 + k as f32 * 15.0 + rng.range(-3.0, 3.0);
            let z = oz - or + 10.0 + rng.range(0.0, 6.0);
            if trail_defs_dist(Vec2::new(x, z), &self.trails, &self.boardwalk) > 3.5 {
                let p = Vec3::new(x, height(x, z), z);
                self.item(Model::Snag, p, 1.35, rng.range(0.0, 6.28), [1.0, 1.0, 1.0], 0.4);
                self.snags.push(p + Vec3::new(0.2, 5.4, 0.0));
            }
        }
        // The Heart: a ring of ancient oaks.
        let (hx, hz, _) = Zone::Heart.centre();
        for k in 0..18 {
            let a = k as f32 / 18.0 * std::f32::consts::TAU + rng.range(-0.08, 0.08);
            let r = 27.0 + rng.range(-1.5, 3.0);
            let (x, z) = (hx + a.cos() * r, hz + a.sin() * r);
            // Leave the gap where the trail comes in (from +z).
            if (a - std::f32::consts::FRAC_PI_2).abs() < 0.28 {
                continue;
            }
            self.item(Model::Oak, Vec3::new(x, height(x, z) - 0.2, z), rng.range(1.0, 1.4), rng.range(0.0, 6.28), [1.0, 1.0, 1.0], 1.35);
        }
        // Kilns around the rim of the hollow.
        let (kx, kz, kr) = Zone::Kiln.centre();
        for k in 0..5 {
            let a = 0.3 + k as f32 * 1.2;
            let (x, z) = (kx + a.cos() * kr * 0.46, kz + a.sin() * kr * 0.46);
            let p = Vec3::new(x, height(x, z), z);
            let yaw = (-a).rem_euclid(6.2832) + std::f32::consts::FRAC_PI_2 * 0.0;
            // The mouth faces the middle of the bowl.
            let face = (kx - x).atan2(kz - z);
            let _ = yaw;
            self.item(Model::Kiln, p, 1.0, face, [1.0, 1.0, 1.0], 2.8);
            self.kilns.push(p + Vec3::new(face.sin() * 2.3, 0.8, face.cos() * 2.3));
        }
        // A well in the orchard.
        let wx = ox + 6.0;
        let wz = oz + 5.0;
        self.item(Model::Well, Vec3::new(wx, height(wx, wz), wz), 1.0, 0.4, [1.0, 1.0, 1.0], 1.1);
        // Lamp posts along every trail.
        let trails = self.trails.clone();
        for t in &trails {
            let mut acc = 0.0;
            let mut side = 1.0;
            for w in t.windows(2) {
                acc += w[0].distance(w[1]);
                if acc > 22.0 {
                    acc = 0.0;
                    side = -side;
                    let d = (w[1] - w[0]).normalize_or_zero();
                    let q = w[1] + Vec2::new(-d.y, d.x) * 2.2 * side;
                    if zone_at(q.x, q.y) == Some(Zone::Heart) || height(q.x, q.y) < WATER_Y {
                        continue;
                    }
                    let p = Vec3::new(q.x, height(q.x, q.y), q.y);
                    self.item(Model::LampPost, p, 1.0, 0.0, [1.0, 1.0, 1.0], 0.12);
                    self.lamps.push(p + Vec3::new(0.0, 2.7, 0.0));
                }
            }
        }
    }

    fn place_hut(&mut self) {
        let white = [1.0, 1.0, 1.0];
        self.item(Model::Hut, Vec3::new(HUT.x, height(HUT.x, HUT.z), HUT.z), 1.0, 0.0, white, 0.0);
        self.boxes.push((Vec2::new(HUT.x - 3.6, HUT.z - 2.6), Vec2::new(HUT.x + 3.6, HUT.z + 2.6)));
        self.items.push(Item { model: Model::HutGlow, pos: Vec3::new(HUT.x, height(HUT.x, HUT.z), HUT.z), scale: 1.0, yaw: 0.0, tint: white, sway: false, emissive: 0.9 });
        self.item(Model::Shed, Vec3::new(SHED.x, height(SHED.x, SHED.z), SHED.z), 1.0, 0.0, white, 0.0);
        self.boxes.push((Vec2::new(SHED.x - 1.7, SHED.z - 1.6), Vec2::new(SHED.x + 1.7, SHED.z + 1.6)));
        self.items.push(Item { model: Model::ShedGlow, pos: Vec3::new(SHED.x, height(SHED.x, SHED.z), SHED.z), scale: 1.0, yaw: 0.0, tint: white, sway: false, emissive: 1.1 });
        self.item(Model::RadioSet, Vec3::new(RADIO.x, height(RADIO.x, RADIO.z), RADIO.z), 1.0, -0.5, white, 0.5);
        self.item(Model::Mast, Vec3::new(RADIO.x + 3.5, height(RADIO.x + 3.5, RADIO.z - 4.0), RADIO.z - 4.0), 1.0, 0.0, white, 0.6);
        self.item(Model::Bench, Vec3::new(FIREPIT.x - 1.5, height(FIREPIT.x - 1.5, FIREPIT.z), FIREPIT.z), 1.0, 1.57, white, 0.0);
        for k in 0..6 {
            let a = k as f32 * 1.05;
            let (x, z) = (FIREPIT.x + a.cos() * 0.8, FIREPIT.z + a.sin() * 0.8);
            self.item(Model::Rock, Vec3::new(x, height(x, z), z), 0.55, a, [0.8, 0.8, 0.8], 0.0);
        }
        self.colliders.push((Vec2::new(FIREPIT.x, FIREPIT.z), 0.9));
        // Lamps by the hut, so home is a glow in the fog.
        for (x, z) in [(HUT.x - 5.0, HUT.z + 6.5), (HUT.x + 6.5, HUT.z + 6.5), (-6.0, 3.0), (9.0, 0.0)] {
            let p = Vec3::new(x, height(x, z), z);
            self.item(Model::LampPost, p, 1.0, 0.0, white, 0.12);
            self.lamps.push(p + Vec3::new(0.0, 2.7, 0.0));
        }
        // Cairns at the mouths of the trails.
        for (x, z) in [(-30.0, 4.0), (34.0, -10.0), (-20.0, 38.0), (36.0, 36.0), (2.0, -48.0)] {
            self.item(Model::Cairn, Vec3::new(x, height(x, z), z), 1.2, 0.0, white, 0.4);
        }
        let y = |x: f32, z: f32| height(x, z);
        self.spots.push(Spot { kind: SpotKind::Bed, pos: Vec3::new(HUT.x, y(HUT.x, HUT.z + 3.6), HUT.z + 3.9), radius: 3.2 });
        self.spots.push(Spot { kind: SpotKind::Darkroom, pos: Vec3::new(SHED.x - 0.7, y(SHED.x, SHED.z + 2.6), SHED.z + 2.7), radius: 2.4 });
        self.spots.push(Spot { kind: SpotKind::Radio, pos: Vec3::new(RADIO.x, y(RADIO.x, RADIO.z), RADIO.z), radius: 2.4 });
        self.spots.push(Spot { kind: SpotKind::Orrin, pos: Vec3::new(FIREPIT.x + 1.2, y(FIREPIT.x, FIREPIT.z), FIREPIT.z + 0.4), radius: 3.0 });
    }

    /// Finds a standing place in `zone` that satisfies `pred`, away from trees, deterministically.
    fn pick(&self, zone: Zone, rng: &mut Rng, pred: impl Fn(f32, f32, f32) -> bool) -> Vec3 {
        let (cx, cz, r) = zone.centre();
        for _ in 0..4000 {
            let a = rng.range(0.0, 6.2832);
            let d = r * 0.9 * rng.next().sqrt();
            let (x, z) = (cx + a.cos() * d, cz + a.sin() * d);
            let h = height(x, z);
            let p = Vec2::new(x, z);
            if !pred(x, z, h) || self.blocked(p, 1.6) || self.in_deep_water(x, z) {
                continue;
            }
            // Gentle ground only.
            let s = (height(x + 1.0, z) - height(x - 1.0, z)).abs().max((height(x, z + 1.0) - height(x, z - 1.0)).abs()) * 0.5;
            if s > 0.45 {
                continue;
            }
            return Vec3::new(x, h, z);
        }
        let (cx, cz, _) = zone.centre();
        Vec3::new(cx, height(cx, cz), cz)
    }

    fn place_story(&mut self) {
        let mut rng = Rng(0x51A7E5);
        let white = [1.0, 1.0, 1.0];
        let land = |_x: f32, _z: f32, h: f32| h > WATER_Y + 0.5;
        // Hare: meadow spots away from the hut.
        for _ in 0..5 {
            let p = self.pick(Zone::Meadow, &mut rng, |x, z, h| land(x, z, h) && Vec2::new(x, z).length() > 16.0);
            self.haunts.push((Kind::Hare, p));
        }
        // Moths: over the water, near the boardwalk.
        let bw = self.boardwalk.clone();
        for k in 0..4 {
            let c = bw[(k + 1) * bw.len() / 5];
            let off = Vec2::new(rng.range(-9.0, 9.0), rng.range(-9.0, 9.0));
            let q = c + off;
            self.haunts.push((Kind::Moths, Vec3::new(q.x, WATER_Y + 1.2, q.y)));
        }
        // Mossback: boulders on the shore; one is real each day.
        for _ in 0..5 {
            let p = self.pick(Zone::Mere, &mut rng, |_, _, h| h > WATER_Y + 0.3 && h < WATER_Y + 2.2);
            self.item(Model::Boulder, p, 1.0, rng.range(0.0, 6.28), white, 2.1);
            self.haunts.push((Kind::Mossback, p));
        }
        // Heron: shallows.
        for _ in 0..4 {
            let p = self.pick(Zone::Mere, &mut rng, |_, _, h| h > WATER_Y - 0.6 && h < WATER_Y + 0.1);
            self.haunts.push((Kind::Heron, Vec3::new(p.x, WATER_Y - 0.1, p.z)));
        }
        // Frogs: a ring of lily pads in the open water.
        let (mx, mz, _) = Zone::Mere.centre();
        let mut best = (f32::MAX, Vec2::new(mx, mz));
        for i in -30..30 {
            for j in -30..30 {
                let q = Vec2::new(mx + i as f32 * 1.5, mz + j as f32 * 1.5);
                if self.on_boardwalk(q) {
                    continue;
                }
                // Open deep water within sight of the boardwalk, with no island near.
                let d = poly_dist(q, &bw);
                let deep = (-6..=6).all(|k| height(q.x + k as f32 * 1.1, q.y) < WATER_Y - 1.0 && height(q.x, q.y + k as f32 * 1.1) < WATER_Y - 1.0);
                if deep && (7.0..16.0).contains(&d) && d < best.0 {
                    best = (d, q);
                }
            }
        }
        let c = best.1;
        for k in 0..5 {
            let a = k as f32 / 5.0 * 6.2832;
            let q = c + Vec2::new(a.cos(), a.sin()) * 3.2;
            let p = Vec3::new(q.x, WATER_Y + 0.02, q.y);
            self.pads.push(p);
            self.haunts.push((Kind::Frogs, p));
            self.items.push(Item { model: Model::Pad, pos: p, scale: 1.4, yaw: a, tint: white, sway: false, emissive: 0.0 });
        }
        // Stilts and Fawn: the orchard.
        for _ in 0..4 {
            let p = self.pick(Zone::Orchard, &mut rng, |x, z, _| land(x, z, 1.0));
            self.haunts.push((Kind::Stilts, p));
        }
        for _ in 0..4 {
            let p = self.pick(Zone::Orchard, &mut rng, |x, z, _| land(x, z, 1.0));
            self.haunts.push((Kind::Fawn, p));
        }
        for s in self.snags.clone() {
            self.haunts.push((Kind::Owl, s));
        }
        // Lynx: the kiln mouths. Wolves: the rim of the hollow.
        for k in self.kilns.clone() {
            self.haunts.push((Kind::Lynx, k));
        }
        for _ in 0..4 {
            let p = self.pick(Zone::Kiln, &mut rng, |x, z, _| {
                let (kx, kz, kr) = Zone::Kiln.centre();
                Vec2::new(x - kx, z - kz).length() > kr * 0.5
            });
            self.haunts.push((Kind::Wolves, p));
        }
        // Whale: out over the cloud sea; stag: the crest.
        let (rx, rz, _) = Zone::Ridge.centre();
        let dir = Vec2::new(rx, rz).normalize();
        let perp = Vec2::new(-dir.y, dir.x);
        for k in 0..4 {
            let q = Vec2::new(rx, rz) + dir * (38.0 + k as f32 * 4.0) + perp * (k as f32 - 1.5) * 14.0;
            self.haunts.push((Kind::Whale, Vec3::new(q.x, SEA_Y - 0.5, q.y)));
        }
        for _ in 0..3 {
            let p = self.pick(Zone::Ridge, &mut rng, |x, z, h| {
                let u = (Vec2::new(x - rx, z - rz)).dot(dir);
                h > 15.0 && (4.0..14.0).contains(&u)
            });
            self.haunts.push((Kind::Stag, p));
        }
        let (hx, hz, _) = Zone::Heart.centre();
        self.haunts.push((Kind::Elder, Vec3::new(hx, height(hx, hz), hz - 4.0)));
        self.spots.push(Spot { kind: SpotKind::Heart, pos: Vec3::new(hx, height(hx, hz), hz + 8.0), radius: 5.0 });

        // Pickups.
        let tape_zones = [Zone::Meadow, Zone::Mere, Zone::Mere, Zone::Orchard, Zone::Kiln, Zone::Ridge, Zone::Heart];
        for (i, zone) in tape_zones.iter().enumerate() {
            let p = match zone {
                Zone::Meadow => self.pick(*zone, &mut rng, |x, z, _| Vec2::new(x, z).length() > 14.0 && Vec2::new(x, z).length() < 26.0),
                Zone::Heart => {
                    let (hx, hz, _) = Zone::Heart.centre();
                    Vec3::new(hx + 6.0, height(hx + 6.0, hz + 2.0), hz + 2.0)
                }
                z => self.pick(*z, &mut rng, |x, zz, h| land(x, zz, h)),
            };
            self.items.push(Item { model: Model::Recorder, pos: p, scale: 1.0, yaw: rng.range(0.0, 6.28), tint: white, sway: false, emissive: 0.15 });
            self.spots.push(Spot { kind: SpotKind::Tape(i), pos: p, radius: 2.0 });
        }
        let film_zones = [Zone::Meadow, Zone::Meadow, Zone::Mere, Zone::Mere, Zone::Orchard, Zone::Orchard, Zone::Kiln, Zone::Kiln, Zone::Ridge, Zone::Ridge];
        for (i, zone) in film_zones.iter().enumerate() {
            let p = self.pick(*zone, &mut rng, |x, z, h| land(x, z, h));
            self.items.push(Item { model: Model::Canister, pos: p, scale: 1.0, yaw: 0.0, tint: white, sway: false, emissive: 0.5 });
            self.spots.push(Spot { kind: SpotKind::Film(i), pos: p, radius: 1.8 });
        }
        let bulb_zones = [Zone::Mere, Zone::Orchard, Zone::Kiln, Zone::Kiln, Zone::Ridge, Zone::Orchard];
        for (i, zone) in bulb_zones.iter().enumerate() {
            let p = self.pick(*zone, &mut rng, |x, z, h| land(x, z, h));
            self.items.push(Item { model: Model::BulbBox, pos: p, scale: 1.0, yaw: rng.range(0.0, 6.28), tint: white, sway: false, emissive: 0.4 });
            self.spots.push(Spot { kind: SpotKind::Bulbs(i), pos: p, radius: 1.8 });
        }
        let trap_zones = [Zone::Orchard, Zone::Orchard, Zone::Kiln, Zone::Kiln, Zone::Ridge, Zone::Ridge];
        for (i, zone) in trap_zones.iter().enumerate() {
            let p = self.pick(*zone, &mut rng, |x, z, h| land(x, z, h));
            self.items.push(Item { model: Model::Trap, pos: p, scale: 1.0, yaw: 0.0, tint: white, sway: false, emissive: 0.3 });
            self.colliders.push((Vec2::new(p.x, p.z), 0.5));
            self.spots.push(Spot { kind: SpotKind::Trap(i), pos: p, radius: 2.2 });
        }
    }

    pub fn haunts_of(&self, k: Kind) -> Vec<Vec3> {
        self.haunts.iter().filter(|(kk, _)| *kk == k).map(|(_, p)| *p).collect()
    }

    // ---- looks ----------------------------------------------------------------------

    pub fn ground_color(&self, x: f32, z: f32, h: f32) -> [f32; 3] {
        let n = fbm(x * 0.2, z * 0.2, 2, 3);
        let p = Vec2::new(x, z);
        let mut c = [0.36, 0.42, 0.32];
        let blend = |c: &mut [f32; 3], to: [f32; 3], t: f32| {
            for i in 0..3 {
                c[i] = lerp(c[i], to[i], t.clamp(0.0, 1.0));
            }
        };
        let zw = |zn: Zone| {
            let (cx, cz, r) = zn.centre();
            smooth(r + 10.0, r - 12.0, p.distance(Vec2::new(cx, cz)))
        };
        blend(&mut c, [0.5, 0.55, 0.38], zw(Zone::Meadow));
        blend(&mut c, [0.25, 0.28, 0.23], zw(Zone::Mere));
        blend(&mut c, [0.46, 0.5, 0.3], zw(Zone::Orchard));
        blend(&mut c, [0.22, 0.21, 0.21], zw(Zone::Kiln));
        blend(&mut c, [0.4, 0.43, 0.4], zw(Zone::Ridge));
        blend(&mut c, [0.26, 0.38, 0.32], zw(Zone::Heart));
        if h < WATER_Y + 0.4 {
            blend(&mut c, [0.14, 0.18, 0.16], 0.8);
        }
        if h > 14.0 {
            blend(&mut c, [0.5, 0.52, 0.52], smooth(14.0, 22.0, h) * 0.6);
        }
        // Cliffs.
        let slope = (height(x + 1.0, z) - height(x - 1.0, z)).abs().max((height(x, z + 1.0) - height(x, z - 1.0)).abs()) * 0.5;
        blend(&mut c, [0.34, 0.34, 0.36], smooth(0.5, 1.1, slope));
        let td = self.trail_dist(p);
        blend(&mut c, [0.52, 0.47, 0.38], smooth(2.4, 0.9, td) * 0.85);
        let k = 0.88 + 0.24 * n;
        [c[0] * k, c[1] * k, c[2] * k]
    }

    /// Terrain chunk mesh with ground colours baked into its vertices.
    pub fn chunk_mesh(&self, cx: usize, cz: usize, lod: usize) -> MeshData {
        let mut m = self.chunks.build_chunk(&self.map, cx, cz, lod);
        for v in m.vertices.iter_mut() {
            let (x, z) = (v.position[0], v.position[2]);
            let h = self.map.height_at(x, z);
            v.color = self.ground_color(x, z, h);
        }
        m
    }

    /// The boardwalk planks as one mesh, in world coordinates.
    pub fn boardwalk_mesh(&self) -> MeshData {
        let mut b = Builder::new();
        b.color([0.3, 0.24, 0.18]);
        let mut acc = 0.0;
        for w in self.boardwalk.windows(2) {
            let d = w[1] - w[0];
            let len = d.length();
            let dir = d / len.max(1e-4);
            let yaw = dir.x.atan2(dir.y);
            let mut t = 0.0;
            while t < len {
                let p = w[0] + dir * t;
                let y = WATER_Y + 0.3;
                b.at(Mat4::from_rotation_translation(Quat::from_rotation_y(yaw), Vec3::new(p.x, y, p.y)), |b| {
                    b.rounded_box(Vec3::new(1.9, 0.09, 0.42), 0.3, 4);
                });
                acc += 0.5;
                if (acc as i32) % 6 == 0 {
                    for s in [-0.9f32, 0.9] {
                        let q = p + Vec2::new(dir.y, -dir.x) * s;
                        b.at(Mat4::from_translation(Vec3::new(q.x, y - 0.5, q.y)), |b| {
                            b.rounded_box(Vec3::new(0.14, 1.4, 0.14), 0.3, 4);
                        });
                    }
                }
                t += 0.5;
            }
        }
        b.finish()
    }
}

fn trail_defs_dist(p: Vec2, trails: &[Vec<Vec2>], boardwalk: &[Vec2]) -> f32 {
    let t = trails.iter().map(|l| poly_dist(p, l)).fold(f32::MAX, f32::min);
    t.min(poly_dist(p, boardwalk))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_has_sensible_shape() {
        assert!((height(0.0, 0.0) - 0.2).abs() < 2.0, "the hut sits on flat ground");
        assert!(height(Zone::Mere.centre().0, Zone::Mere.centre().1) < WATER_Y, "the mere is under water");
        let (rx, rz, _) = Zone::Ridge.centre();
        assert!(height(rx, rz) > 12.0, "the ridge is high");
        assert!(height(rx + 30.0, rz + 28.0) < SEA_Y - 5.0, "the cloud sea lies below the cliff");
    }

    #[test]
    fn world_builds_with_everything_placed() {
        let w = World::build();
        assert!(w.items.len() > 800, "{} items", w.items.len());
        for k in Kind::ALL {
            assert!(!w.haunts_of(k).is_empty(), "{k:?} has no haunt");
        }
        let count = |f: fn(&SpotKind) -> bool| w.spots.iter().filter(|s| f(&s.kind)).count();
        assert_eq!(count(|k| matches!(k, SpotKind::Tape(_))), TAPES);
        assert_eq!(count(|k| matches!(k, SpotKind::Film(_))), FILMS);
        assert_eq!(count(|k| matches!(k, SpotKind::Bulbs(_))), BULBS);
        assert_eq!(count(|k| matches!(k, SpotKind::Trap(_))), TRAPS);
        assert_eq!(w.pads.len(), 5);
    }

    #[test]
    fn chunk_meshes_are_coloured() {
        let w = World::build();
        let m = w.chunk_mesh(5, 5, 0);
        assert!(!m.vertices.is_empty());
        assert!(m.vertices.iter().all(|v| v.color.iter().all(|c| *c > 0.0 && *c < 1.0)));
    }
}
