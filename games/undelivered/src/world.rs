//! One leg of the route as a place: terrain, the trail, the forest, the
//! waystations and villages, and the little collision model the carrier
//! walks against. Everything is generated from a `LegDef`, deterministically.

use std::collections::HashMap;

use dust_engine::glam::{Vec2, Vec3};
use dust_engine::mesh::modeling::{lerp3, smooth_curve};
use dust_engine::mesh::{MeshData, Vertex};
use dust_engine::terrain::{fbm, Heightmap};

use crate::legs::{self, Bldg, LegDef, PickKind, Place, Wood};
use crate::models::Model;

pub const HALF: f32 = 230.0;
pub const CELL: f32 = 2.5;
pub const N: usize = 185;
pub const CHUNK: usize = 16;
/// How far in from the map edge the carrier may walk.
pub const WALK_EDGE: f32 = HALF - 7.0;

pub struct Rng(pub u32);
impl Rng {
    pub fn next_u32(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    /// 0..1
    pub fn f(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / 16_777_216.0
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Glow {
    pub local: Vec3,
    pub size: Vec3,
    pub color: [f32; 3],
    pub strength: f32,
}

#[derive(Clone, Debug)]
pub struct Prop {
    pub model: Model,
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: Vec3,
    pub glows: Vec<Glow>,
    pub cull: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Tree {
    pub model: Model,
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: Vec3,
    pub sway: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Lamp {
    pub pos: Vec3,
    pub color: [f32; 3],
    pub radius: f32,
    pub pool: bool,
}

#[derive(Clone, Debug)]
pub struct Station {
    pub name: &'static str,
    pub pos: Vec3,
    /// The hearth's own position (where the fire is).
    pub hearth: Vec3,
    /// Warm and safe within this distance of the hearth.
    pub radius: f32,
    pub village: bool,
}

#[derive(Clone, Debug)]
pub struct DoorSpot {
    pub name: &'static str,
    pub letter: usize,
    /// Where the carrier stands to knock.
    pub stand: Vec3,
    pub building: Vec3,
    pub kind: Bldg,
}

#[derive(Clone, Copy, Debug)]
pub struct PickSpot {
    pub pos: Vec3,
    pub kind: PickKind,
}

#[derive(Clone, Copy, Debug)]
pub struct RuleSpot {
    pub pos: Vec3,
    pub no: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct CairnSpot {
    pub pos: Vec3,
    pub no: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct HushSpawn {
    pub pos: Vec3,
    pub number: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct IceZone {
    pub c: Vec2,
    pub r: f32,
}

#[derive(Clone, Copy, Debug)]
pub enum Collider {
    Circle { c: Vec2, r: f32 },
    /// An oriented rectangle: centre, half extents (local X, Z), yaw.
    Box { c: Vec2, half: Vec2, yaw: f32 },
}

pub struct World {
    pub leg: usize,
    pub def: LegDef,
    pub map: Heightmap,
    pub colors: Vec<[f32; 3]>,
    pub depth: Vec<f32>,
    pub tdist: Vec<f32>,
    pub trail: Vec<Vec2>,
    pub cum: Vec<f32>,
    pub branches: Vec<Vec<Vec2>>,
    pub trees: Vec<Tree>,
    pub props: Vec<Prop>,
    pub lamps: Vec<Lamp>,
    pub stations: Vec<Station>,
    pub doors: Vec<DoorSpot>,
    pub pickups: Vec<PickSpot>,
    pub posts: Vec<Vec3>,
    pub rules: Vec<RuleSpot>,
    pub cairns: Vec<CairnSpot>,
    pub hush: Vec<HushSpawn>,
    pub ice: Vec<IceZone>,
    /// River centre line z at x = 0 and its wiggle, when the leg has a river.
    pub river: Option<(f32, f32)>,
    pub colliders: Vec<Collider>,
    grid: HashMap<(i32, i32), Vec<u32>>,
    pub start: Vec3,
    pub trail_len: f32,
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn river_z(river: (f32, f32), x: f32) -> f32 {
    river.0 + river.1 * (x * 0.04).sin()
}

fn idx(ix: usize, iz: usize) -> usize {
    iz * N + ix
}

fn to_cell(x: f32) -> f32 {
    (x + HALF) / CELL
}

impl World {
    pub fn trail_at(&self, t: f32) -> (Vec2, Vec2) {
        let d = t.clamp(0.0, 1.0) * self.trail_len;
        let i = match self.cum.binary_search_by(|c| c.partial_cmp(&d).unwrap()) {
            Ok(i) => i,
            Err(i) => i.min(self.trail.len() - 1),
        };
        let i = i.clamp(1, self.trail.len() - 1);
        let (a, b) = (self.trail[i - 1], self.trail[i]);
        let seg = (self.cum[i] - self.cum[i - 1]).max(1e-4);
        let f = ((d - self.cum[i - 1]) / seg).clamp(0.0, 1.0);
        let dir = (b - a).normalize_or_zero();
        (a.lerp(b, f), dir)
    }

    /// Fraction along the trail of the point nearest `p`.
    pub fn trail_t(&self, p: Vec2) -> f32 {
        let mut best = (f32::MAX, 0usize);
        for (i, q) in self.trail.iter().enumerate() {
            let d = q.distance_squared(p);
            if d < best.0 {
                best = (d, i);
            }
        }
        self.cum[best.1] / self.trail_len
    }

    pub fn ground(&self, x: f32, z: f32) -> f32 {
        self.map.height_at(x, z)
    }

    pub fn at(&self, x: f32, z: f32) -> Vec3 {
        Vec3::new(x, self.map.height_at(x, z), z)
    }

    fn cell_of(x: f32, z: f32) -> (usize, usize) {
        let ix = (to_cell(x).round().max(0.0) as usize).min(N - 1);
        let iz = (to_cell(z).round().max(0.0) as usize).min(N - 1);
        (ix, iz)
    }

    /// Distance to the nearest trail, branch or settlement (capped at 40).
    pub fn trail_dist(&self, x: f32, z: f32) -> f32 {
        let (ix, iz) = Self::cell_of(x, z);
        self.tdist[idx(ix, iz)]
    }

    /// Snow depth 0..1.
    pub fn snow_depth(&self, x: f32, z: f32) -> f32 {
        let (ix, iz) = Self::cell_of(x, z);
        self.depth[idx(ix, iz)]
    }

    pub fn in_river(&self, x: f32, z: f32) -> bool {
        self.river.map_or(false, |r| (z - river_z(r, x)).abs() < 7.5)
    }

    pub fn ice_zone_at(&self, x: f32, z: f32) -> Option<usize> {
        self.ice.iter().position(|ic| ic.c.distance(Vec2::new(x, z)) < ic.r)
    }

    pub fn village(&self) -> Option<&Station> {
        self.stations.iter().find(|s| s.village)
    }

    pub fn nearest_station(&self, p: Vec3) -> Option<(usize, f32)> {
        self.stations.iter().enumerate().map(|(i, s)| (i, s.hearth.distance(p))).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    /// Pushes a circle of radius `r` out of anything solid. Returns the new X/Z.
    pub fn resolve(&self, mut p: Vec2, r: f32) -> Vec2 {
        let cx = ((p.x + HALF) / 10.0).floor() as i32;
        let cz = ((p.y + HALF) / 10.0).floor() as i32;
        for _ in 0..2 {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let Some(list) = self.grid.get(&(cx + dx, cz + dz)) else { continue };
                    for &i in list {
                        match self.colliders[i as usize] {
                            Collider::Circle { c, r: cr } => {
                                let d = p - c;
                                let dist = d.length();
                                let min = cr + r;
                                if dist < min {
                                    p = c + if dist > 1e-4 { d / dist * min } else { Vec2::new(min, 0.0) };
                                }
                            }
                            Collider::Box { c, half, yaw } => {
                                let (s, co) = yaw.sin_cos();
                                let d = p - c;
                                // World -> local (rotate by -yaw about Y).
                                let l = Vec2::new(d.x * co - d.y * s, d.x * s + d.y * co);
                                let ext = half + Vec2::splat(r);
                                if l.x.abs() < ext.x && l.y.abs() < ext.y {
                                    let (px, pz) = (ext.x - l.x.abs(), ext.y - l.y.abs());
                                    let mut nl = l;
                                    if px < pz {
                                        nl.x = ext.x * l.x.signum();
                                    } else {
                                        nl.y = ext.y * l.y.signum();
                                    }
                                    let back = Vec2::new(nl.x * co + nl.y * s, -nl.x * s + nl.y * co);
                                    p = c + back;
                                }
                            }
                        }
                    }
                }
            }
        }
        p.x = p.x.clamp(-WALK_EDGE, WALK_EDGE);
        p.y = p.y.clamp(-WALK_EDGE, WALK_EDGE);
        p
    }

    fn index_colliders(&mut self) {
        self.grid.clear();
        for (i, c) in self.colliders.iter().enumerate() {
            let (lo, hi) = match *c {
                Collider::Circle { c, r } => (c - Vec2::splat(r), c + Vec2::splat(r)),
                Collider::Box { c, half, .. } => {
                    let e = half.length();
                    (c - Vec2::splat(e), c + Vec2::splat(e))
                }
            };
            for gz in ((lo.y + HALF) / 10.0).floor() as i32..=((hi.y + HALF) / 10.0).floor() as i32 {
                for gx in ((lo.x + HALF) / 10.0).floor() as i32..=((hi.x + HALF) / 10.0).floor() as i32 {
                    self.grid.entry((gx, gz)).or_default().push(i as u32);
                }
            }
        }
    }

    /// The mesh of one terrain chunk (`CHUNK` cells square), vertex-coloured.
    pub fn chunk_mesh(&self, cx: usize, cz: usize) -> MeshData {
        let (x0, z0) = (cx * CHUNK, cz * CHUNK);
        let (x1, z1) = ((x0 + CHUNK).min(N - 1), (z0 + CHUNK).min(N - 1));
        let w = x1 - x0 + 1;
        let mut vertices = Vec::with_capacity(w * (z1 - z0 + 1));
        for iz in z0..=z1 {
            for ix in x0..=x1 {
                let x = -HALF + ix as f32 * CELL;
                let z = -HALF + iz as f32 * CELL;
                let n = self.map.normal_at(x, z);
                vertices.push(Vertex { position: [x, self.map.sample(ix, iz), z], normal: n.to_array(), uv: [x * 0.1, z * 0.1], color: self.colors[idx(ix, iz)] });
            }
        }
        let mut indices = Vec::new();
        for iz in 0..(z1 - z0) {
            for ix in 0..(x1 - x0) {
                let a = (iz * w + ix) as u32;
                let (b, c, d) = (a + 1, a + w as u32, a + w as u32 + 1);
                indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
        MeshData { vertices, indices }
    }

    pub fn chunk_count() -> usize {
        (N - 1 + CHUNK - 1) / CHUNK
    }
}

// ---- generation -------------------------------------------------------------

struct Flat {
    c: Vec2,
    r_in: f32,
    r_out: f32,
    h: Option<f32>,
}

fn bldg_model(k: Bldg) -> Model {
    match k {
        Bldg::Cabin => Model::Cabin,
        Bldg::House => Model::House,
        Bldg::Mill => Model::Mill,
        Bldg::Chapel => Model::Chapel,
        Bldg::Ruin => Model::RuinFrame,
        Bldg::Office => Model::Office,
        Bldg::Gate => Model::GateArch,
    }
}

/// (width, depth, door x offset, glow height) of a building, local to its model.
fn bldg_dims(m: Model) -> (f32, f32, f32, f32) {
    match m {
        Model::Cabin => (5.6, 4.4, -1.0, 1.8),
        Model::House => (6.4, 5.0, -1.15, 2.2),
        Model::Mill => (7.5, 6.0, -1.5, 2.2),
        Model::Chapel => (6.0, 10.0, 0.0, 3.2),
        Model::Office => (14.0, 9.0, 0.0, 4.4),
        Model::Waystation => (5.0, 4.2, 0.0, 1.8),
        Model::RuinFrame => (6.0, 5.0, 0.0, 1.0),
        _ => (2.0, 2.0, 0.0, 1.0),
    }
}

fn rot_y(v: Vec2, yaw: f32) -> Vec2 {
    // Local (x, z) -> world, for a model turned by `yaw` about Y.
    let (s, c) = yaw.sin_cos();
    Vec2::new(v.x * c + v.y * s, -v.x * s + v.y * c)
}

fn window_glows(m: Model) -> Vec<Glow> {
    let warm = [1.0, 0.72, 0.38];
    match m {
        Model::Cabin | Model::House | Model::Mill => {
            let (w, d, _, _) = bldg_dims(m);
            let (y1, y2) = match m {
                Model::Cabin => (1.9, 1.9),
                Model::House => (2.6, 4.4),
                _ => (2.7, 5.2),
            };
            let mut g = vec![
                Glow { local: Vec3::new(w * 0.3, y1, d * 0.5 + 0.05), size: Vec3::new(0.7, 0.55, 0.05), color: warm, strength: 1.8 },
                Glow { local: Vec3::new(-w * 0.42, y1, d * 0.5 + 0.05), size: Vec3::new(0.7, 0.55, 0.05), color: warm, strength: 1.8 },
            ];
            if m != Model::Cabin {
                g.push(Glow { local: Vec3::new(-w * 0.15, y2, d * 0.5 + 0.05), size: Vec3::new(0.6, 0.5, 0.05), color: warm, strength: 1.6 });
            }
            g
        }
        Model::Chapel => vec![
            Glow { local: Vec3::new(-3.05, 3.2, -2.5), size: Vec3::new(0.05, 1.8, 0.7), color: [0.55, 0.65, 1.0], strength: 1.4 },
            Glow { local: Vec3::new(3.05, 3.2, -2.5), size: Vec3::new(0.05, 1.8, 0.7), color: [0.55, 0.65, 1.0], strength: 1.4 },
            Glow { local: Vec3::new(-3.05, 3.2, 0.5), size: Vec3::new(0.05, 1.8, 0.7), color: [0.55, 0.65, 1.0], strength: 1.4 },
            Glow { local: Vec3::new(3.05, 3.2, 0.5), size: Vec3::new(0.05, 1.8, 0.7), color: [0.55, 0.65, 1.0], strength: 1.4 },
        ],
        Model::Office => {
            let mut g = Vec::new();
            for row in 0..3 {
                for col in 0..6 {
                    if (row * 6 + col) % 3 != 1 {
                        g.push(Glow { local: Vec3::new(-14.0 * 0.5 + 1.6 + col as f32 * 2.2, 4.4 + row as f32 * 2.4, 4.55), size: Vec3::new(0.7, 0.9, 0.05), color: [0.55, 0.95, 0.75], strength: 1.2 });
                    }
                }
            }
            g
        }
        Model::Waystation => vec![Glow { local: Vec3::new(-2.5 * 0.5 - 0.6, 2.75, 2.1), size: Vec3::new(0.14, 0.2, 0.14), color: warm, strength: 2.6 }],
        _ => Vec::new(),
    }
}

impl World {
    pub fn build(leg: usize) -> World {
        let def = legs::leg(leg);
        let mut rng = Rng(def.seed.wrapping_mul(2654435761) | 1);
        let seed = def.seed;

        // ---- the trail ----
        let z0 = HALF - 36.0;
        let z1 = -HALF + 36.0;
        let mut ctrl = vec![Vec3::new(0.0, 0.0, z0)];
        for i in 1..=def.swings {
            let f = i as f32 / (def.swings + 1) as f32;
            let side = if i % 2 == 1 { 1.0 } else { -1.0 };
            ctrl.push(Vec3::new(side * def.swing * rng.range(0.7, 1.0), 0.0, z0 + (z1 - z0) * f));
        }
        ctrl.push(Vec3::new(0.0, 0.0, z1));
        let dense = smooth_curve(&ctrl, 14);
        let pts2: Vec<Vec2> = dense.iter().map(|p| Vec2::new(p.x, p.z)).collect();
        let mut trail = vec![pts2[0]];
        let mut cum = vec![0.0f32];
        // Walk the curve and drop a point every two units.
        let mut carry = 0.0f32;
        for k in 1..pts2.len() {
            let (a, b) = (pts2[k - 1], pts2[k]);
            let seg = a.distance(b);
            let mut at = 2.0 - carry;
            while at <= seg {
                trail.push(a.lerp(b, at / seg));
                cum.push(cum.last().unwrap() + 2.0);
                at += 2.0;
            }
            carry = seg - (at - 2.0);
        }
        let trail_len = *cum.last().unwrap();

        let mut w = World {
            leg,
            def: def.clone(),
            map: Heightmap::from_heights(2, 2, CELL, Vec2::ZERO, vec![0.0; 4]),
            colors: Vec::new(),
            depth: Vec::new(),
            tdist: Vec::new(),
            trail,
            cum,
            branches: Vec::new(),
            trees: Vec::new(),
            props: Vec::new(),
            lamps: Vec::new(),
            stations: Vec::new(),
            doors: Vec::new(),
            pickups: Vec::new(),
            posts: Vec::new(),
            rules: Vec::new(),
            cairns: Vec::new(),
            hush: Vec::new(),
            ice: Vec::new(),
            river: None,
            colliders: Vec::new(),
            grid: HashMap::new(),
            start: Vec3::ZERO,
            trail_len,
        };

        // River: crosses the trail once, near t = 0.48.
        if def.river {
            let (p, _) = w.trail_at(0.48);
            w.river = Some((p.y, 5.0));
        }

        // ---- positions of places (xz) ----
        struct Spot {
            place: Place,
            pos: Vec2,
            tangent: Vec2,
        }
        let mut spots: Vec<Spot> = Vec::new();
        for pl in def.places {
            let (t, off) = match *pl {
                Place::Station { t, off, .. } | Place::Village { t, off, .. } | Place::Door { t, off, .. } | Place::Rule { t, off, .. } | Place::Pick { t, off, .. } | Place::Cairn { t, off, .. } | Place::Decor { t, off, .. } | Place::Hush { t, off, .. } => (t, off),
            };
            let (p, dir) = w.trail_at(t);
            let right = Vec2::new(-dir.y, dir.x);
            let mut pos = p + right * off;
            pos.x = pos.x.clamp(-WALK_EDGE + 6.0, WALK_EDGE - 6.0);
            pos.y = pos.y.clamp(-WALK_EDGE + 6.0, WALK_EDGE - 6.0);
            spots.push(Spot { place: *pl, pos, tangent: dir });
        }

        // Branch paths from the trail to each branching door.
        for s in &spots {
            if let Place::Door { t, branch: true, .. } = s.place {
                let (p, _) = w.trail_at(t);
                let mut pts = Vec::new();
                let n = ((s.pos - p).length() / 2.0).ceil().max(2.0) as usize;
                let perp = (s.pos - p).normalize_or_zero();
                let side = Vec2::new(-perp.y, perp.x);
                let bend = rng.range(-8.0, 8.0);
                for i in 0..=n {
                    let f = i as f32 / n as f32;
                    pts.push(p.lerp(s.pos, f) + side * bend * (f * std::f32::consts::PI).sin());
                }
                w.branches.push(pts);
            }
        }

        // ---- terrain heights ----
        let climb = if leg == 4 { 30.0 } else { 0.0 };
        let hills = def.hills;
        let river = w.river;
        let raw = |x: f32, z: f32| -> f32 {
            let n = fbm(x * 0.011 + 3.0, z * 0.011, 4, seed) - 0.5;
            let ridge = (fbm(x * 0.023, z * 0.023 + 9.0, 3, seed + 5) - 0.5).abs() * 2.0;
            let mut h = n * 2.0 * hills + (1.0 - ridge) * hills * 0.35 + climb * ((z0 - z) / (z0 - z1)).clamp(0.0, 1.0);
            if let Some(r) = river {
                let d = (z - river_z(r, x)).abs();
                h *= 0.15 + 0.85 * smoothstep(10.0, 46.0, d);
            }
            h
        };
        let carve = |x: f32, z: f32| -> f32 {
            river.map_or(0.0, |r| 1.0 - smoothstep(5.5, 15.0, (z - river_z(r, x)).abs()))
        };
        let bed = -1.6f32;
        let base_h = |x: f32, z: f32| -> f32 {
            let h = raw(x, z);
            let c = carve(x, z);
            h + (bed - h) * c
        };

        // Heights along the trail: smoothed, with the river gap bridged by a causeway.
        let mut th: Vec<f32> = w.trail.iter().map(|p| raw(p.x, p.y)).collect();
        let n = th.len();
        let in_gap: Vec<bool> = w.trail.iter().map(|p| carve(p.x, p.y) > 0.02).collect();
        // Bank heights either side of the gap, then a straight bridge between them.
        let mut i = 0;
        while i < n {
            if in_gap[i] {
                let mut j = i;
                while j < n && in_gap[j] {
                    j += 1;
                }
                let a = th[i.saturating_sub(1)];
                let b = th[j.min(n - 1)];
                let (lo, hi) = (i.saturating_sub(1), j.min(n - 1));
                let span = (hi - lo).max(1) as f32;
                for k in i..j {
                    th[k] = a + (b - a) * ((k - lo) as f32 / span);
                }
                i = j;
            } else {
                i += 1;
            }
        }
        let sm: Vec<f32> = (0..n)
            .map(|k| {
                let (lo, hi) = (k.saturating_sub(7), (k + 7).min(n - 1));
                (lo..=hi).map(|q| th[q]).sum::<f32>() / (hi - lo + 1) as f32
            })
            .collect();

        // Flat disks: stations, villages, doors, decor.
        let mut flats: Vec<Flat> = Vec::new();
        for s in &spots {
            match s.place {
                Place::Station { .. } => flats.push(Flat { c: s.pos, r_in: 7.0, r_out: 14.0, h: None }),
                Place::Village { .. } => flats.push(Flat { c: s.pos, r_in: 16.0, r_out: 30.0, h: None }),
                Place::Door { kind, .. } => {
                    let big = matches!(kind, Bldg::Office | Bldg::Chapel | Bldg::Mill);
                    flats.push(Flat { c: s.pos, r_in: if big { 12.0 } else { 8.0 }, r_out: if big { 22.0 } else { 15.0 }, h: None });
                }
                Place::Decor { m, .. } if matches!(m, Model::House | Model::Cabin | Model::RuinFrame | Model::MillWheel) => flats.push(Flat { c: s.pos, r_in: 6.0, r_out: 12.0, h: None }),
                _ => {}
            }
        }
        // Each disk takes the height of the ground at its centre (before flattening).
        for f in flats.iter_mut() {
            // Settlements sit at the height of the nearest bit of trail, so the way in is never a step.
            let (mut bi, mut bd) = (0usize, f32::MAX);
            for (i, q) in w.trail.iter().enumerate() {
                let d = q.distance_squared(f.c);
                if d < bd {
                    bd = d;
                    bi = i;
                }
            }
            f.h = Some(if bd.sqrt() < 30.0 { sm[bi] } else { base_h(f.c.x, f.c.y) });
        }

        let mut heights = vec![0.0f32; N * N];
        for iz in 0..N {
            for ix in 0..N {
                let (x, z) = (-HALF + ix as f32 * CELL, -HALF + iz as f32 * CELL);
                heights[idx(ix, iz)] = base_h(x, z);
            }
        }
        // Trail corridor.
        let blend = |heights: &mut Vec<f32>, p: Vec2, target: f32, r_in: f32, r_out: f32| {
            let rc = (r_out / CELL).ceil() as i32 + 1;
            let (cx, cz) = (to_cell(p.x).round() as i32, to_cell(p.y).round() as i32);
            for dz in -rc..=rc {
                for dx in -rc..=rc {
                    let (ix, iz) = (cx + dx, cz + dz);
                    if ix < 0 || iz < 0 || ix >= N as i32 || iz >= N as i32 {
                        continue;
                    }
                    let (x, z) = (-HALF + ix as f32 * CELL, -HALF + iz as f32 * CELL);
                    let d = Vec2::new(x, z).distance(p);
                    let wgt = 1.0 - smoothstep(r_in, r_out, d);
                    if wgt > 0.0 {
                        let h = &mut heights[idx(ix as usize, iz as usize)];
                        *h += (target - *h) * wgt;
                    }
                }
            }
        };
        for (k, p) in w.trail.iter().enumerate() {
            let gap = carve(p.x, p.y) > 0.02;
            let (ri, ro) = if gap { (1.8, 4.2) } else { (3.2, 8.0) };
            blend(&mut heights, *p, sm[k], ri, ro);
        }
        for br in &w.branches {
            let n = br.len();
            let h0 = base_h(br[0].x, br[0].y);
            let h1 = base_h(br[n - 1].x, br[n - 1].y);
            for (k, p) in br.iter().enumerate() {
                let f = k as f32 / (n - 1) as f32;
                let target = if carve(p.x, p.y) > 0.02 { bed + 0.05 } else { h0 + (h1 - h0) * f };
                blend(&mut heights, *p, target, 2.2, 5.5);
            }
        }
        for f in &flats {
            blend(&mut heights, f.c, f.h.unwrap(), f.r_in, f.r_out);
        }
        w.map = Heightmap::from_heights(N, N, CELL, Vec2::new(-HALF, -HALF), heights);

        // ---- distance to anything walked, snow depth, ground colour ----
        let mut tdist = vec![40.0f32; N * N];
        let mut stamp = |p: Vec2, r: f32, tdist: &mut Vec<f32>| {
            let rc = ((r + 40.0) / CELL).ceil() as i32;
            let _ = rc;
            let reach = 40.0;
            let rc = (reach / CELL).ceil() as i32;
            let (cx, cz) = (to_cell(p.x).round() as i32, to_cell(p.y).round() as i32);
            for dz in -rc..=rc {
                for dx in -rc..=rc {
                    let (ix, iz) = (cx + dx, cz + dz);
                    if ix < 0 || iz < 0 || ix >= N as i32 || iz >= N as i32 {
                        continue;
                    }
                    let (x, z) = (-HALF + ix as f32 * CELL, -HALF + iz as f32 * CELL);
                    let d = (Vec2::new(x, z).distance(p) - r).max(0.0);
                    let e = &mut tdist[idx(ix as usize, iz as usize)];
                    if d < *e {
                        *e = d;
                    }
                }
            }
        };
        // Stamping every trail point at full reach is heavy; use a coarser stride with a wide radius.
        for (k, p) in w.trail.iter().enumerate() {
            if k % 2 == 0 {
                stamp(*p, 0.0, &mut tdist);
            }
        }
        for br in &w.branches {
            for (k, p) in br.iter().enumerate() {
                if k % 2 == 0 {
                    stamp(*p, 0.0, &mut tdist);
                }
            }
        }
        for f in &flats {
            stamp(f.c, f.r_in * 0.9, &mut tdist);
        }
        w.tdist = tdist;

        let mut depth = vec![0.0f32; N * N];
        let mut colors = vec![[0.0f32; 3]; N * N];
        let snow_lit = [0.86, 0.90, 0.97];
        let snow_shade = [0.62, 0.70, 0.84];
        let packed = [0.58, 0.64, 0.76];
        let ice_c = [0.50, 0.68, 0.84];
        let (ash, dirt) = ([0.16, 0.15, 0.17], [0.3, 0.27, 0.26]);
        for iz in 0..N {
            for ix in 0..N {
                let (x, z) = (-HALF + ix as f32 * CELL, -HALF + iz as f32 * CELL);
                let td = w.tdist[idx(ix, iz)];
                let nz = fbm(x * 0.08, z * 0.08, 3, seed + 21);
                let d = (0.35 + 0.65 * fbm(x * 0.03 + 7.0, z * 0.03, 3, seed + 3)) * smoothstep(1.5, 9.0, td);
                depth[idx(ix, iz)] = d;
                let n = w.map.normal_at(x, z);
                let up = n.y.clamp(0.0, 1.0).powi(2);
                let mut c = lerp3(snow_shade, snow_lit, up);
                // Drifts: broad light and dark swells.
                let k = 0.93 + 0.12 * nz;
                c = [c[0] * k, c[1] * k, c[2] * k];
                if matches!(def.wood, Wood::Char) {
                    let burn = smoothstep(0.42, 0.58, fbm(x * 0.02 + 40.0, z * 0.02, 3, seed + 9));
                    c = lerp3(c, ash, burn * 0.85);
                    c = lerp3(c, dirt, smoothstep(0.62, 0.7, nz) * 0.4);
                }
                if matches!(def.wood, Wood::Glass) {
                    c = lerp3(c, [0.7, 0.84, 0.98], 0.35);
                }
                if matches!(def.wood, Wood::Bare) {
                    c = lerp3(c, [0.62, 0.7, 0.86], 0.25);
                }
                c = lerp3(c, packed, (1.0 - smoothstep(0.8, 3.4, td)) * 0.85);
                if w.in_river(x, z) {
                    c = lerp3(c, ice_c, 0.85);
                }
                colors[idx(ix, iz)] = c;
            }
        }
        // Thin ice reads darker and cracked.
        w.depth = depth;
        w.colors = colors;

        // ---- places ----
        let spot_pos3 = |w: &World, p: Vec2| -> Vec3 { w.at(p.x, p.y) };
        let face = |from: Vec2, to: Vec2| -> f32 {
            let d = to - from;
            d.x.atan2(d.y)
        };
        // The nearest point on the trail, for "face the trail".
        let nearest_trail = |w: &World, p: Vec2| -> (Vec2, Vec2) {
            let (mut bi, mut bd) = (0usize, f32::MAX);
            for (i, q) in w.trail.iter().enumerate() {
                let d = q.distance_squared(p);
                if d < bd {
                    bd = d;
                    bi = i;
                }
            }
            let a = w.trail[bi.saturating_sub(1)];
            let b = w.trail[(bi + 1).min(w.trail.len() - 1)];
            (w.trail[bi], (b - a).normalize_or_zero())
        };

        let mut clear: Vec<(Vec2, f32)> = Vec::new(); // no trees within r of these
        for s in &spots {
            match s.place {
                Place::Station { name, .. } => {
                    let (tp, _) = nearest_trail(&w, s.pos);
                    let yaw = face(s.pos, tp);
                    let fwd = Vec2::new(yaw.sin(), yaw.cos());
                    let p3 = spot_pos3(&w, s.pos);
                    w.props.push(Prop { model: Model::Waystation, pos: p3, yaw, scale: Vec3::ONE, glows: window_glows(Model::Waystation), cull: 150.0 });
                    let hp = s.pos + fwd * 4.6;
                    let hearth = w.at(hp.x, hp.y);
                    w.stations.push(Station { name, pos: p3, hearth, radius: 12.0, village: false });
                    w.colliders.push(Collider::Box { c: s.pos, half: Vec2::new(2.7, 2.3), yaw });
                    // The hook lamp's glow over the doorway.
                    let lp = s.pos + rot_y(Vec2::new(-3.1, 2.1), yaw);
                    w.lamps.push(Lamp { pos: Vec3::new(lp.x, p3.y + 2.9, lp.y), color: [1.0, 0.7, 0.36], radius: 16.0, pool: true });
                    clear.push((s.pos, 11.0));
                }
                Place::Village { name, .. } => {
                    let hearth = w.at(s.pos.x, s.pos.y);
                    w.stations.push(Station { name, pos: hearth, hearth, radius: 14.0, village: true });
                    // Lamp posts around the hearth.
                    for k in 0..3 {
                        let a = k as f32 * 2.1 + 0.6;
                        let p = s.pos + Vec2::new(a.cos(), a.sin()) * 9.0;
                        let g = w.at(p.x, p.y);
                        w.props.push(Prop { model: Model::LanternHang, pos: g + Vec3::new(0.0, 2.4, 0.0), yaw: 0.0, scale: Vec3::splat(2.0), glows: vec![], cull: 120.0 });
                        w.props.push(Prop { model: Model::TrailPost, pos: g, yaw: a, scale: Vec3::new(1.0, 1.0, 1.0), glows: vec![], cull: 120.0 });
                        w.lamps.push(Lamp { pos: g + Vec3::new(0.0, 2.2, 0.0), color: [1.0, 0.7, 0.36], radius: 14.0, pool: true });
                    }
                    let (tp, _) = nearest_trail(&w, s.pos);
                    w.start = w.start; // (set below)
                    let _ = tp;
                    clear.push((s.pos, 17.0));
                }
                Place::Door { name, letter, kind, .. } => {
                    let m = bldg_model(kind);
                    let (tp, tdir) = nearest_trail(&w, s.pos);
                    let p3 = spot_pos3(&w, s.pos);
                    let yaw = if kind == Bldg::Gate { face(tp - tdir, tp + tdir) } else { face(s.pos, tp) };
                    let (bw, bd, dx, _) = bldg_dims(m);
                    match kind {
                        Bldg::Gate => {
                            // The gate stands across the trail; the Warden waits before it.
                            let gp = tp;
                            let g3 = w.at(gp.x, gp.y);
                            w.props.push(Prop { model: Model::GateArch, pos: g3, yaw, scale: Vec3::ONE, glows: vec![], cull: 200.0 });
                            for sx in [-4.0f32, 4.0] {
                                let c = gp + rot_y(Vec2::new(sx, 0.0), yaw);
                                w.colliders.push(Collider::Circle { c, r: 1.3 });
                            }
                            // Long wall wings so the gate reads as a wall in the trees.
                            for sx in [-1.0f32, 1.0] {
                                for k in 1..6 {
                                    let c = gp + rot_y(Vec2::new(sx * (5.0 + k as f32 * 2.6), 0.0), yaw);
                                    let cg = w.at(c.x, c.y);
                                    w.props.push(Prop { model: Model::Boulder0, pos: cg, yaw: k as f32, scale: Vec3::new(1.8, 2.2, 1.8), glows: vec![], cull: 160.0 });
                                    w.colliders.push(Collider::Circle { c, r: 2.2 });
                                }
                            }
                            let stand = gp - tdir * 5.5;
                            w.doors.push(DoorSpot { name, letter, stand: w.at(stand.x, stand.y), building: g3, kind });
                            w.lamps.push(Lamp { pos: g3 + Vec3::new(0.0, 6.0, 2.0), color: [1.0, 0.64, 0.34], radius: 24.0, pool: true });
                            clear.push((gp, 8.0));
                        }
                        _ => {
                            w.props.push(Prop { model: m, pos: p3, yaw, scale: Vec3::ONE, glows: if kind == Bldg::Ruin { vec![] } else { window_glows(m) }, cull: 220.0 });
                            w.colliders.push(Collider::Box { c: s.pos, half: Vec2::new(bw * 0.5 + 0.15, bd * 0.5 + 0.15), yaw });
                            let fd = bd * 0.5 + 2.2;
                            let st = s.pos + rot_y(Vec2::new(dx, fd), yaw);
                            let s3 = w.at(st.x, st.y);
                            w.doors.push(DoorSpot { name, letter, stand: s3, building: p3, kind });
                            // Mailbox beside the step, warm lamp over the door.
                            let mb = s.pos + rot_y(Vec2::new(dx + 2.0, fd + 0.4), yaw);
                            if kind != Bldg::Office && kind != Bldg::Chapel {
                                let mg = w.at(mb.x, mb.y);
                                w.props.push(Prop { model: Model::Mailbox, pos: mg, yaw: yaw + 3.4, scale: Vec3::ONE, glows: vec![], cull: 120.0 });
                            }
                            let lh = bldg_dims(m).3;
                            let lp = s.pos + rot_y(Vec2::new(dx, bd * 0.5 + 1.2), yaw);
                            w.lamps.push(Lamp { pos: Vec3::new(lp.x, p3.y + lh + 0.6, lp.y), color: if kind == Bldg::Office { [0.5, 0.95, 0.75] } else { [1.0, 0.68, 0.34] }, radius: if kind == Bldg::Office { 30.0 } else { 17.0 }, pool: true });
                            clear.push((s.pos, bw.max(bd) * 0.5 + 6.0));
                        }
                    }
                }
                Place::Rule { no, .. } => {
                    let (tp, _) = nearest_trail(&w, s.pos);
                    let yaw = face(s.pos, tp);
                    let p3 = spot_pos3(&w, s.pos);
                    w.props.push(Prop { model: Model::RulePost, pos: p3, yaw, scale: Vec3::ONE, glows: vec![], cull: 110.0 });
                    w.rules.push(RuleSpot { pos: p3, no });
                    w.colliders.push(Collider::Circle { c: s.pos, r: 0.2 });
                }
                Place::Pick { kind, .. } => {
                    w.pickups.push(PickSpot { pos: spot_pos3(&w, s.pos), kind });
                }
                Place::Cairn { no, .. } => {
                    let p3 = spot_pos3(&w, s.pos);
                    w.props.push(Prop { model: Model::Cairn, pos: p3, yaw: 0.3 * no as f32, scale: Vec3::splat(1.3), glows: vec![], cull: 120.0 });
                    w.cairns.push(CairnSpot { pos: p3, no });
                    w.colliders.push(Collider::Circle { c: s.pos, r: 0.9 });
                    clear.push((s.pos, 4.0));
                }
                Place::Decor { m, yaw, .. } => {
                    let p3 = spot_pos3(&w, s.pos);
                    let (tp, _) = nearest_trail(&w, s.pos);
                    let yaw = if matches!(m, Model::House | Model::Cabin) { face(s.pos, tp) } else { yaw };
                    let mut gl = window_glows(m);
                    if m == Model::RuinFrame {
                        gl.clear();
                    }
                    w.props.push(Prop { model: m, pos: p3, yaw, scale: Vec3::ONE, glows: gl, cull: 200.0 });
                    let (bw, bd, _, lh) = bldg_dims(m);
                    match m {
                        Model::House | Model::Cabin | Model::RuinFrame => {
                            w.colliders.push(Collider::Box { c: s.pos, half: Vec2::new(bw * 0.5 + 0.15, bd * 0.5 + 0.15), yaw });
                            if m != Model::RuinFrame {
                                let lp = s.pos + rot_y(Vec2::new(0.0, bd * 0.5 + 1.2), yaw);
                                w.lamps.push(Lamp { pos: Vec3::new(lp.x, p3.y + lh + 0.4, lp.y), color: [1.0, 0.66, 0.32], radius: 15.0, pool: true });
                            }
                            clear.push((s.pos, bw.max(bd) * 0.5 + 5.0));
                        }
                        Model::Well => {
                            w.colliders.push(Collider::Circle { c: s.pos, r: 1.3 });
                            clear.push((s.pos, 4.0));
                        }
                        _ => {}
                    }
                }
                Place::Hush { number, .. } => {
                    w.hush.push(HushSpawn { pos: spot_pos3(&w, s.pos), number });
                }
            }
        }

        // The start: the first station's hearth side of the trail head.
        let (p0, d0) = w.trail_at(0.012);
        let st = p0 + d0 * 0.0;
        w.start = w.at(st.x, st.y);

        // ---- trail posts ----
        let mut dist = 8.0;
        let mut side = 1.0f32;
        while dist < trail_len {
            let (p, dir) = w.trail_at(dist / trail_len);
            let right = Vec2::new(-dir.y, dir.x);
            let q = p + right * (2.7 * side);
            side = -side;
            if !w.in_river(q.x, q.y) || true {
                let g = w.at(q.x, q.y);
                w.posts.push(g);
                w.colliders.push(Collider::Circle { c: q, r: 0.12 });
            }
            dist += 17.0;
        }
        for br in &w.branches.clone() {
            let mut k = 6;
            while k < br.len() {
                let q = br[k] + Vec2::new(1.8, 0.0);
                let g = w.at(q.x, q.y);
                w.posts.push(g);
                k += 9;
            }
        }
        // The river: posts along the safe lane (Pim's branch), thin ice either side.
        if let Some(r) = w.river {
            let lane = w.branches.first().cloned().unwrap_or_default();
            let mut zones = 0;
            let mut tries = 0;
            while zones < 16 && tries < 400 {
                tries += 1;
                let (tp, _) = w.trail_at(0.48);
                let x = tp.x + rng.range(-60.0, 80.0);
                let z = river_z(r, x) + rng.range(-5.0, 5.0);
                let c = Vec2::new(x, z);
                let near_lane = lane.iter().map(|p| p.distance(c)).fold(f32::MAX, f32::min);
                let near_bridge = (c - tp).length();
                if near_lane > 5.5 && near_bridge > 7.0 && w.ice.iter().all(|i| i.c.distance(c) > 6.5) {
                    w.ice.push(IceZone { c, r: 3.2 });
                    zones += 1;
                }
            }
            // The bridge itself.
            let (tp, td) = w.trail_at(0.48);
            let g = w.at(tp.x, tp.y);
            let yaw = (-td.y).atan2(td.x) + 0.0;
            w.props.push(Prop { model: Model::BridgeLog, pos: g + Vec3::new(0.0, 0.05, 0.0), yaw, scale: Vec3::ONE, glows: vec![], cull: 200.0 });
            // A bait oil can on the thin ice.
            if let Some(z) = w.ice.first() {
                let g = w.at(z.c.x, z.c.y);
                w.pickups.push(PickSpot { pos: g, kind: PickKind::Oil });
            }
        }

        // ---- scattered pickups ----
        let (ek, eo, ef) = def.extras;
        for (kind, count) in [(PickKind::Kindling, ek), (PickKind::Oil, eo), (PickKind::Flask, ef)] {
            for _ in 0..count {
                for _ in 0..40 {
                    let t = rng.range(0.06, 0.92);
                    let off = rng.range(4.0, 12.0) * if rng.f() < 0.5 { -1.0 } else { 1.0 };
                    let (p, dir) = w.trail_at(t);
                    let q = p + Vec2::new(-dir.y, dir.x) * off;
                    let g = w.at(q.x, q.y);
                    if w.in_river(q.x, q.y) || w.pickups.iter().any(|k| k.pos.distance(g) < 14.0) || w.stations.iter().any(|s| s.hearth.distance(g) < 20.0) {
                        continue;
                    }
                    w.pickups.push(PickSpot { pos: g, kind });
                    break;
                }
            }
        }

        // ---- forest ----
        let cellsz = 6.5;
        let nc = (HALF * 2.0 / cellsz) as i32;
        let mut tree_n = 0;
        for gz in 0..nc {
            for gx in 0..nc {
                let x = -HALF + (gx as f32 + rng.f()) * cellsz;
                let z = -HALF + (gz as f32 + rng.f()) * cellsz;
                let td = w.trail_dist(x, z);
                let edge = x.abs().max(z.abs()) > HALF - 12.0;
                let clump = fbm(x * 0.02 + 17.0, z * 0.02, 3, seed + 33);
                let dens = def.density * (0.45 + 0.9 * clump);
                if !edge && (rng.f() > dens || td < 4.2) {
                    continue;
                }
                if w.river.is_some() && w.in_river(x, z) {
                    continue;
                }
                if clear.iter().any(|(c, r)| c.distance(Vec2::new(x, z)) < *r) {
                    continue;
                }
                if w.map.slope_deg(x, z) > 38.0 {
                    continue;
                }
                let r = rng.f();
                let m = match def.wood {
                    Wood::Birch => if r < 0.42 { Model::Birch } else if r < 0.75 { Model::PineMid } else if r < 0.88 { Model::PineTall } else { Model::PineYoung },
                    Wood::Drowned => if r < 0.34 { Model::PineTall } else if r < 0.62 { Model::PineMid } else if r < 0.84 { Model::Spruce } else if r < 0.95 { Model::PineYoung } else { Model::Birch },
                    Wood::Char => if r < 0.38 { Model::BurnedSnag } else if r < 0.6 { Model::BurnedStump } else if r < 0.92 { Model::DeadTree } else { Model::PineYoung },
                    Wood::Glass => if r < 0.7 { Model::GlassTree } else if r < 0.86 { Model::GlassShard } else if r < 0.96 { Model::DeadTree } else { Model::PineMid },
                    Wood::Bare => if r < 0.4 { Model::DeadTree } else if r < 0.65 { Model::GlassShard } else if r < 0.88 { Model::BurnedSnag } else { Model::PineMid },
                };
                let s = rng.range(0.85, 1.3);
                let g = w.at(x, z);
                let sc = match m {
                    Model::BurnedStump | Model::GlassShard => Vec3::splat(s),
                    _ => Vec3::new(s, s * rng.range(0.9, 1.2), s),
                };
                let rad = match m {
                    Model::PineTall | Model::Spruce | Model::PineMid => 0.55 * s,
                    Model::BurnedStump => 0.55 * s,
                    Model::GlassShard => 0.35 * s,
                    _ => 0.4 * s,
                };
                w.trees.push(Tree { model: m, pos: g - Vec3::new(0.0, 0.1, 0.0), yaw: rng.range(0.0, 6.28), scale: sc, sway: !matches!(m, Model::BurnedStump | Model::GlassShard) });
                w.colliders.push(Collider::Circle { c: Vec2::new(x, z), r: rad });
                tree_n += 1;
            }
        }
        let _ = tree_n;
        // Understory: bushes, mounds, stumps, boulders.
        for _ in 0..(def.density * 520.0) as usize {
            let x = rng.range(-HALF + 8.0, HALF - 8.0);
            let z = rng.range(-HALF + 8.0, HALF - 8.0);
            if w.trail_dist(x, z) < 3.0 || clear.iter().any(|(c, r)| c.distance(Vec2::new(x, z)) < *r) || w.in_river(x, z) {
                continue;
            }
            let r = rng.f();
            let m = if r < 0.34 { Model::Mound } else if r < 0.6 { Model::Bush } else if r < 0.72 { Model::Stump } else if r < 0.84 { Model::LogPile } else if r < 0.94 { Model::Boulder0 } else { Model::Boulder1 };
            let s = rng.range(0.8, 1.5);
            let g = w.at(x, z);
            w.props.push(Prop { model: m, pos: g, yaw: rng.range(0.0, 6.28), scale: Vec3::splat(s), glows: vec![], cull: 90.0 });
            if matches!(m, Model::Boulder0 | Model::Boulder1) {
                w.colliders.push(Collider::Circle { c: Vec2::new(x, z), r: 1.3 * s });
            }
        }
        w.index_colliders();
        w
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::legs::LEG_COUNT;

    #[test]
    fn every_leg_builds_a_connected_walkable_trail() {
        for leg in 0..LEG_COUNT {
            let w = World::build(leg);
            assert!(w.trail_len > 600.0, "leg {leg}: trail {} too short", w.trail_len);
            assert!(w.trail_len < 1700.0, "leg {leg}: trail {} too long", w.trail_len);
            // No tree may block the trail, and the slope along it stays walkable.
            for pair in w.trail.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let dh = (w.ground(a.x, a.y) - w.ground(b.x, b.y)).abs();
                assert!(dh / a.distance(b) < 0.9, "leg {leg}: steep trail {dh} at {a:?}");
                let p = w.resolve(a, 0.45);
                assert!(p.distance(a) < 0.3, "leg {leg}: the trail runs into something at {a:?} (pushed {})", p.distance(a));
            }
            assert!(!w.stations.is_empty() && w.village().is_some());
            assert!(w.trees.len() > 300, "leg {leg}: only {} trees", w.trees.len());
        }
    }

    #[test]
    fn doors_pickups_and_posts_are_reachable_on_foot() {
        for leg in 0..LEG_COUNT {
            let w = World::build(leg);
            for d in &w.doors {
                let p = w.resolve(Vec2::new(d.stand.x, d.stand.z), 0.45);
                assert!(p.distance(Vec2::new(d.stand.x, d.stand.z)) < 0.4, "leg {leg}: door {} stand is inside something", d.name);
            }
            for k in &w.pickups {
                let p = w.resolve(Vec2::new(k.pos.x, k.pos.z), 0.45);
                assert!(p.distance(Vec2::new(k.pos.x, k.pos.z)) < 1.2, "leg {leg}: pickup {:?} is inside something", k.kind);
            }
            for s in &w.stations {
                let p = w.resolve(Vec2::new(s.hearth.x, s.hearth.z), 0.45);
                assert!(p.distance(Vec2::new(s.hearth.x, s.hearth.z)) < 1.0, "leg {leg}: hearth {} is inside something", s.name);
            }
        }
    }

    #[test]
    fn terrain_chunks_are_valid() {
        let w = World::build(0);
        let m = w.chunk_mesh(3, 4);
        assert!(m.vertices.len() > 200 && m.indices.len() % 3 == 0);
        assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
    }
}

