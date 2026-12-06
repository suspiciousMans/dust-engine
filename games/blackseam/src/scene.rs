//! Draws the town described by [`Town`]. GPU resources only; every decision
//! about what exists or where lives in the simulation.

use std::collections::HashMap;

use anyhow::Result;
use dust_engine::glam::{Mat4, Quat, Vec2, Vec3};
use dust_engine::glow;
use dust_engine::mesh::{GpuMesh, MeshData, Vertex};

use crate::camera::{view_proj, Cam};
use crate::defs::*;
use crate::gfx::{Frame, Gfx, Style};
use crate::map::*;
use crate::models::{self, bake, Model};
use crate::sim::{HushKind, Phase, Town};

pub const CHUNK: usize = 16;
const CH: usize = W / CHUNK;

/// Everything the player is pointing at, for the overlay pass.
#[derive(Default, Clone)]
pub struct Overlay {
    pub cursor: Option<(i32, i32)>,
    /// A building about to be placed: kind, tile, can-place.
    pub ghost: Option<(Kind, i32, i32, bool)>,
    pub hover: Option<u32>,
    pub selected: Option<u32>,
    /// Ring on the ground: centre (tile coords), radius (tiles), rgb.
    pub ring: Option<(Vec2, f32, [f32; 3])>,
    /// Tutorial pointer (tile coords).
    pub arrow: Option<Vec2>,
    pub hide_pawns: bool,
}

struct Chunk {
    solid: Option<GpuMesh>,
    glow: Option<GpuMesh>,
}

pub struct Scene {
    pub gfx: Gfx,
    models: Vec<GpuMesh>,
    houses: HashMap<Kind, GpuMesh>,
    dark_houses: HashMap<Kind, GpuMesh>,
    scaffolds: HashMap<(i32, i32), GpuMesh>,
    landmarks: Vec<GpuMesh>,
    terrain: Option<GpuMesh>,
    water: Option<GpuMesh>,
    ring: GpuMesh,
    chunks: Vec<Chunk>,
    version: u32,
    rebuild: Vec<usize>,
    prev: HashMap<u32, (Vec2, f32)>,
    pub anim: f32,
    pub light_t: f32,
}

fn vert(p: [f32; 3], n: [f32; 3], c: [f32; 3]) -> Vertex {
    Vertex { position: p, normal: n, uv: [0.0, 0.0], color: c }
}

fn shade(c: [f32; 3], k: f32) -> [f32; 3] {
    [c[0] * k, c[1] * k, c[2] * k]
}

pub fn ground_color(g: Ground, tx: usize, tz: usize, h: f32) -> [f32; 3] {
    let n = vnoise(tx as f32 * 0.7, tz as f32 * 0.7, 5) * 0.5 + hash2(tx as i32, tz as i32, 9) * 0.5;
    let k = 0.82 + 0.36 * n;
    match g {
        Ground::Soil => shade([0.30, 0.26, 0.21], k),
        Ground::Forest => shade([0.12, 0.17, 0.10], k),
        Ground::Boulders => shade([0.30, 0.29, 0.29], k),
        Ground::Ore => shade([0.31, 0.25, 0.22], k),
        Ground::Lumen => shade([0.22, 0.33, 0.36], k),
        Ground::Ruin => shade([0.27, 0.25, 0.23], k),
        Ground::Fissure => [0.01, 0.01, 0.02],
        Ground::Throat => [0.0, 0.0, 0.0],
        Ground::Rock => {
            let strata = 0.85 + 0.25 * ((h * 2.2).sin() * 0.5 + 0.5);
            shade([0.21, 0.21, 0.26], k * strata * (0.8 + (h * 0.07).min(0.5)))
        }
        Ground::Water => [0.05, 0.11, 0.19],
    }
}

fn terrain_meshes(map: &Map) -> (MeshData, MeshData) {
    let mut land = MeshData { vertices: Vec::new(), indices: Vec::new() };
    let mut water = MeshData { vertices: Vec::new(), indices: Vec::new() };
    let hgt = |x: i32, z: i32| map.corner(x.clamp(0, W as i32) as usize, z.clamp(0, H as i32) as usize);
    let normal = |x: i32, z: i32| {
        let dx = hgt(x + 1, z) - hgt(x - 1, z);
        let dz = hgt(x, z + 1) - hgt(x, z - 1);
        Vec3::new(-dx, 2.0 * TILE, -dz).normalize().to_array()
    };
    for tz in 0..H {
        for tx in 0..W {
            let g = map.at(tx, tz);
            let (x0, z0) = (tx as f32 * TILE, tz as f32 * TILE);
            let corners = [(0, 0), (1, 0), (1, 1), (0, 1)];
            let out = if g == Ground::Water { &mut water } else { &mut land };
            let base = out.vertices.len() as u32;
            for (dx, dz) in corners {
                let (cx, cz) = (tx as i32 + dx, tz as i32 + dz);
                let h = if g == Ground::Water { -0.12 } else { hgt(cx, cz) };
                let col = ground_color(g, tx, tz, h);
                let n = if g == Ground::Water { [0.0, 1.0, 0.0] } else { normal(cx, cz) };
                out.vertices.push(vert([x0 + dx as f32 * TILE, h, z0 + dz as f32 * TILE], n, col));
            }
            out.indices.extend_from_slice(&[base, base + 3, base + 1, base + 1, base + 3, base + 2]);
        }
    }
    (land, water)
}

/// A flat annulus (radius 1 outer) in the xz plane facing up.
fn ring_mesh(width: f32) -> MeshData {
    let n = 72;
    let mut m = MeshData { vertices: Vec::new(), indices: Vec::new() };
    for i in 0..=n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let (s, c) = a.sin_cos();
        m.vertices.push(vert([c, 0.0, s], [0.0, 1.0, 0.0], [1.0; 3]));
        m.vertices.push(vert([c * (1.0 - width), 0.0, s * (1.0 - width)], [0.0, 1.0, 0.0], [1.0; 3]));
    }
    for i in 0..n as u32 {
        let k = i * 2;
        m.indices.extend_from_slice(&[k, k + 2, k + 1, k + 1, k + 2, k + 3]);
    }
    m
}

/// Replace glowing vertex colours with dead ones.
fn douse(m: &MeshData) -> MeshData {
    let mut o = m.clone();
    for v in o.vertices.iter_mut() {
        if v.color.iter().cloned().fold(0.0, f32::max) > 1.35 {
            v.color = [0.13, 0.11, 0.1];
        }
    }
    o
}

impl Scene {
    pub fn new(gl: &glow::Context) -> Result<Self> {
        let gfx = Gfx::new(gl)?;
        let mut models_v = Vec::new();
        for m in models::MODELS {
            models_v.push(GpuMesh::upload(gl, &m.mesh())?);
        }
        let mut houses = HashMap::new();
        let mut dark = HashMap::new();
        for k in ALL_KINDS {
            let m = models::building(k);
            if k.is_lantern() || k.beds() > 0 || matches!(k, Kind::Tavern | Kind::Chapel | Kind::Smelter | Kind::Foundry | Kind::WatchPost | Kind::Searchlight | Kind::NamesWall | Kind::Lamplighter) {
                dark.insert(k, GpuMesh::upload(gl, &douse(&m))?);
            }
            houses.insert(k, GpuMesh::upload(gl, &m)?);
        }
        let mut scaffolds = HashMap::new();
        for (w, h) in [(1, 1), (2, 2), (3, 2), (2, 3), (3, 3), (3, 1)] {
            scaffolds.insert((w, h), GpuMesh::upload(gl, &models::scaffold(w as f32 * 2.0, h as f32 * 2.0))?);
        }
        let mut landmarks = Vec::new();
        for l in [LandmarkKind::CompanyOffice, LandmarkKind::PellowHouse, LandmarkKind::ChapelRuin, LandmarkKind::OldMast, LandmarkKind::CageHead, LandmarkKind::RailTunnel, LandmarkKind::SchoolBell, LandmarkKind::Gallows, LandmarkKind::Shrine, LandmarkKind::Cemetery] {
            landmarks.push(GpuMesh::upload(gl, &models::landmark(l))?);
        }
        let ring = GpuMesh::upload(gl, &ring_mesh(0.03))?;
        let chunks = (0..CH * CH).map(|_| Chunk { solid: None, glow: None }).collect();
        Ok(Self { gfx, models: models_v, houses, dark_houses: dark, scaffolds, landmarks, terrain: None, water: None, ring, chunks, version: u32::MAX, rebuild: Vec::new(), prev: HashMap::new(), anim: 0.0, light_t: 0.0 })
    }

    fn model(&self, m: Model) -> &GpuMesh {
        &self.models[m.index()]
    }

    fn build_chunk(&self, gl: &glow::Context, map: &Map, cx: usize, cz: usize) -> Chunk {
        let mut solid = MeshData { vertices: Vec::new(), indices: Vec::new() };
        let mut glow_m = MeshData { vertices: Vec::new(), indices: Vec::new() };
        let cache: Vec<MeshData> = models::MODELS.iter().map(|m| m.mesh()).collect();
        let get = |m: Model| &cache[m.index()];
        for tz in cz * CHUNK..(cz + 1) * CHUNK {
            for tx in cx * CHUNK..(cx + 1) * CHUNK {
                let g = map.at(tx, tz);
                let (hx, hz) = (hash2(tx as i32, tz as i32, 101), hash2(tx as i32, tz as i32, 102));
                let r = hash2(tx as i32, tz as i32, 103);
                let place = |m: Model, jx: f32, jz: f32, s: f32, rot: f32| {
                    let x = (tx as f32 + 0.5 + jx) * TILE;
                    let z = (tz as f32 + 0.5 + jz) * TILE;
                    Mat4::from_translation(Vec3::new(x, map.height_at(x, z), z)) * Mat4::from_rotation_y(rot) * Mat4::from_scale(Vec3::splat(s))
                };
                match g {
                    Ground::Forest => {
                        let n = if r > 0.45 { 2 } else { 1 };
                        for k in 0..n {
                            let (jx, jz) = ((hash2(tx as i32, tz as i32, 110 + k) - 0.5) * 0.7, (hash2(tx as i32, tz as i32, 120 + k) - 0.5) * 0.7);
                            let model = [Model::Tree0, Model::Tree1, Model::Tree2][((r * 7.0) as usize + k as usize) % 3];
                            bake(&mut solid, get(model), &place(model, jx, jz, 0.9 + 0.35 * hx, hz * 6.28));
                        }
                    }
                    Ground::Boulders => {
                        let model = [Model::Rock0, Model::Rock1, Model::Rock2][(r * 3.0) as usize % 3];
                        bake(&mut solid, get(model), &place(model, (hx - 0.5) * 0.5, (hz - 0.5) * 0.5, 0.9 + 0.5 * r, hz * 6.28));
                    }
                    Ground::Ore => {
                        let model = [Model::OreRock0, Model::OreRock1][(r * 2.0) as usize % 2];
                        bake(&mut solid, get(model), &place(model, (hx - 0.5) * 0.4, (hz - 0.5) * 0.4, 0.8 + 0.5 * r, hz * 6.28));
                    }
                    Ground::Lumen => {
                        let model = [Model::Crystal0, Model::Crystal1][(r * 2.0) as usize % 2];
                        bake(&mut glow_m, get(model), &place(model, (hx - 0.5) * 0.3, (hz - 0.5) * 0.3, 0.9 + 0.5 * r, hz * 6.28));
                    }
                    Ground::Ruin if map.landmark_at(tx, tz).is_none() => {
                        let model = [Model::Ruin0, Model::Ruin1, Model::Ruin2][(r * 3.0) as usize % 3];
                        bake(&mut solid, get(model), &place(model, 0.0, 0.0, 0.9 + 0.3 * hx, hz * 6.28));
                    }
                    Ground::Fissure => bake(&mut solid, get(Model::Fissure), &place(Model::Fissure, 0.0, 0.0, 1.0, hz * 6.28)),
                    Ground::Rock => {
                        // Spires on the high ground, thick near the edge.
                        if r < 0.22 && map.tile_height(tx, tz) > 2.0 {
                            let model = [Model::Spire0, Model::Spire1][(hx * 2.0) as usize % 2];
                            bake(&mut solid, get(model), &place(model, (hx - 0.5) * 0.6, (hz - 0.5) * 0.6, 0.7 + 0.8 * r * 4.0 * 0.25 + 0.4, hz * 6.28));
                        }
                    }
                    _ => {}
                }
            }
        }
        // The Throat's rim lives in the chunk that holds it.
        let (thx, thz) = map.throat;
        if thx / CHUNK == cx && thz / CHUNK == cz {
            let x = (thx as f32 + 0.5) * TILE;
            let z = (thz as f32 + 0.5) * TILE;
            bake(&mut solid, get(Model::ThroatRim), &Mat4::from_translation(Vec3::new(x, map.height_at(x, z) + 3.4, z)));
        }
        let up = |m: MeshData| (!m.indices.is_empty()).then(|| GpuMesh::upload(gl, &m).expect("chunk upload"));
        Chunk { solid: up(solid), glow: up(glow_m) }
    }

    fn sync(&mut self, gl: &glow::Context, town: &Town) {
        if self.terrain.is_none() || self.version != town.map_version {
            let (land, water) = terrain_meshes(&town.map);
            self.terrain = Some(GpuMesh::upload(gl, &land).expect("terrain"));
            self.water = Some(GpuMesh::upload(gl, &water).expect("water"));
            self.version = town.map_version;
            self.rebuild = (0..CH * CH).collect();
        }
        // One chunk per frame keeps harvesting smooth.
        if let Some(i) = self.rebuild.pop() {
            let c = self.build_chunk(gl, &town.map, i % CH, i / CH);
            self.chunks[i] = c;
        }
    }

    /// Build every chunk now (used before screenshots).
    pub fn warm(&mut self, gl: &glow::Context, town: &Town) {
        self.sync(gl, town);
        while !self.rebuild.is_empty() {
            self.sync(gl, town);
        }
    }

    fn at_tile(&self, map: &Map, c: Vec2, extra_y: f32) -> Vec3 {
        let (x, z) = (c.x * TILE, c.y * TILE);
        Vec3::new(x, map.height_at(x, z) + extra_y, z)
    }

    pub fn render(&mut self, gl: &glow::Context, town: &Town, cam: &Cam, internal: (f32, f32), aspect: f32, ov: &Overlay) {
        self.sync(gl, town);
        let f = Frame {
            view: Mat4::look_at_rh(cam.eye, cam.target, Vec3::Y),
            proj: Mat4::perspective_rh_gl(cam.fov.to_radians(), aspect, 0.5, 400.0),
            time: self.anim,
            snap: [internal.0, internal.1],
            dim: town.dim,
            sky: [0.012, 0.018, 0.034],
        };
        self.gfx.begin(gl, &f);
        let map = &town.map;
        let id = Mat4::IDENTITY;
        let solid = Style::solid();
        self.gfx.draw(gl, self.terrain.as_ref().unwrap(), &id, &solid);
        self.gfx.draw(gl, self.water.as_ref().unwrap(), &id, &Style { water: true, vc: 1.0, ..solid });
        for c in &self.chunks {
            if let Some(m) = &c.solid {
                self.gfx.draw(gl, m, &id, &solid);
            }
            if let Some(m) = &c.glow {
                self.gfx.draw(gl, m, &id, &solid);
            }
        }
        // Landmarks.
        for (i, l) in map.landmarks.iter().enumerate() {
            let c = Vec2::new(l.tx as f32 + 0.5, l.tz as f32 + 0.5);
            let rot = hash2(l.tx as i32, l.tz as i32, 55) * 0.8 - 0.4;
            let xf = Mat4::from_translation(self.at_tile(map, c, 0.0)) * Mat4::from_rotation_y(rot);
            self.gfx.draw(gl, &self.landmarks[i], &xf, &solid);
        }
        // Buildings.
        for b in &town.buildings {
            let d = def(b.kind);
            let c = b.center();
            let ground = map.height_at(c.x * TILE, c.y * TILE);
            let base = Mat4::from_translation(Vec3::new(c.x * TILE, ground, c.y * TILE));
            let rot = if matches!(b.kind, Kind::Cabin | Kind::Tenement | Kind::Tavern | Kind::Chapel | Kind::Storehouse | Kind::Lamplighter | Kind::Chandlery) { 0.0 } else { 0.0 };
            let _ = rot;
            if !b.built() {
                if let Some(s) = self.scaffolds.get(&(d.w, d.h)) {
                    self.gfx.draw(gl, s, &base, &solid);
                }
                let k = 0.12 + 0.88 * b.progress;
                let xf = base * Mat4::from_scale(Vec3::new(1.0, k, 1.0));
                if let Some(m) = self.houses.get(&b.kind) {
                    self.gfx.draw(gl, m, &xf, &Style { color: [0.85, 0.8, 0.75, 1.0], ..solid });
                }
                continue;
            }
            let dark = match b.kind {
                k if k.is_lantern() => !b.lit,
                k if k.beds() > 0 => b.residents == 0,
                Kind::Tavern | Kind::Chapel | Kind::Smelter | Kind::Foundry | Kind::WatchPost | Kind::Searchlight | Kind::Lamplighter => b.workers == 0,
                Kind::NamesWall => false,
                _ => false,
            };
            let mesh = if dark { self.dark_houses.get(&b.kind).or(self.houses.get(&b.kind)) } else { self.houses.get(&b.kind) };
            let hurt = (1.0 - b.hp / crate::sim::max_hp(b.kind)).clamp(0.0, 1.0);
            let tint = [1.0 - 0.25 * hurt, 1.0 - 0.45 * hurt, 1.0 - 0.45 * hurt, 1.0];
            if let Some(m) = mesh {
                self.gfx.draw(gl, m, &base, &Style { color: tint, ..solid });
            }
        }
        // Pawns: a few small people about their work.
        if !ov.hide_pawns {
            self.draw_pawns(gl, town);
        }
        // Hushes.
        self.draw_hushes(gl, town);
        // Overlay (blended, ignores the light map).
        self.gfx.set_blend(gl, true);
        self.gfx.set_cull(gl, false);
        self.draw_overlay(gl, town, cam, aspect, ov);
        self.gfx.set_cull(gl, true);
        self.gfx.set_blend(gl, false);
    }

    fn draw_pawns(&self, gl: &glow::Context, town: &Town) {
        let map = &town.map;
        let t = self.anim;
        let mut count = 0;
        let mut draw_one = |slf: &Scene, pos: Vec2, yaw: f32, col: [f32; 3], lamp: bool, bob: f32| {
            let p = slf.at_tile(map, pos, bob.abs() * 0.06);
            let xf = Mat4::from_translation(p) * Mat4::from_rotation_y(yaw);
            slf.gfx.draw(gl, slf.model(Model::Pawn), &xf, &Style { color: [col[0], col[1], col[2], 1.0], vc: 0.0, ..Style::solid() });
            slf.gfx.draw(gl, slf.model(Model::PawnHead), &xf, &Style::solid());
            if lamp {
                slf.gfx.draw(gl, slf.model(Model::PawnLamp), &xf, &Style::solid());
            }
        };
        let mut idle = town.idle();
        for b in &town.buildings {
            if !b.built() && b.builders == 0 {
                continue;
            }
            let c = b.center();
            let d = def(b.kind);
            let n = if b.built() { b.workers } else { b.builders };
            for i in 0..n.min(4) {
                count += 1;
                if count > 70 {
                    return;
                }
                let seed = b.id as f32 * 3.1 + i as f32 * 1.7;
                let ph = (t * 0.35 + seed).rem_euclid(2.0);
                let u = if ph < 1.0 { ph } else { 2.0 - ph };
                let u = u * u * (3.0 - 2.0 * u);
                let door = c + Vec2::new(0.0, d.h as f32 * 0.5 + 0.35);
                let work = if let Some((tx, tz)) = b.target.filter(|_| b.built()) { Vec2::new(tx as f32 + 0.5, tz as f32 + 0.5) } else { c + Vec2::new(((seed * 2.3).sin()) * (d.w as f32 * 0.5 + 1.0), (d.h as f32 * 0.5 + 0.9) + (seed * 1.3).cos() * 0.6) };
                let pos = door.lerp(work, u) + Vec2::new((seed).sin() * 0.15, 0.0);
                let yaw = if ph < 1.0 { (work - door).x.atan2((work - door).y) } else { (door - work).x.atan2((door - work).y) };
                let col = if !b.built() { [0.55, 0.45, 0.25] } else { role_color(b.kind) };
                draw_one(self, pos, yaw, col, b.kind == Kind::Lamplighter, (t * 6.0 + seed).sin());
            }
        }
        // The rest mill about the Hearth.
        let hc = Vec2::new(town.map.hearth.0 as f32 + 1.5, town.map.hearth.1 as f32 + 3.6);
        let mut k = 0;
        while idle > 0 && k < 12 {
            idle -= 1;
            k += 1;
            let seed = k as f32 * 2.9;
            let a = t * 0.12 + seed;
            let pos = hc + Vec2::new(a.cos() * (1.2 + 0.4 * (seed).sin()) + (seed * 1.7).sin() * 1.5, a.sin() * 0.8);
            draw_one(self, pos, a + 1.57, [0.5, 0.48, 0.5], false, 0.0);
        }
    }

    fn draw_hushes(&mut self, gl: &glow::Context, town: &Town) {
        let map = &town.map;
        let t = self.anim;
        for h in &town.hushes {
            let prev = self.prev.get(&h.id).copied().unwrap_or((h.pos, 0.0));
            let mv = h.pos - prev.0;
            let yaw = if mv.length() > 0.001 { mv.x.atan2(mv.y) } else { prev.1 };
            self.prev.insert(h.id, (h.pos, yaw));
            let bob = (t * 2.4 + h.seed).sin() * 0.06;
            let sway = (t * 1.3 + h.seed * 2.0).sin() * 0.07;
            let p = self.at_tile(map, h.pos, bob.abs());
            let (body, eyes, head, scale) = match h.kind {
                HushKind::Walker => (Model::Walker, Model::Eyes, 1.62, 1.0),
                HushKind::Crawler => (Model::Crawler, Model::Eyes, 0.42, 1.0),
                HushKind::Shrieker => (Model::Shrieker, Model::Eyes, 1.18, 1.0),
                HushKind::Hulk => (Model::Hulk, Model::EyesBig, 2.5, 1.0),
            };
            let flash = if h.hit < 0.18 { 1.0 - h.hit / 0.18 } else { 0.0 };
            let xf = Mat4::from_translation(p) * Mat4::from_rotation_y(yaw) * Mat4::from_rotation_z(sway) * Mat4::from_scale(Vec3::splat(scale));
            self.gfx.draw(gl, self.model(body), &xf, &Style { color: [1.0 + 2.0 * flash, 1.0 + 2.0 * flash, 1.0 + 3.0 * flash, 1.0], ..Style::solid() });
            let flick = if (t * 9.0 + h.seed).sin() > 0.93 { 0.2 } else { 1.0 };
            let exf = xf * Mat4::from_translation(Vec3::new(0.0, head, 0.18 * if h.kind == HushKind::Hulk { 2.0 } else { 1.0 }));
            self.gfx.draw(gl, self.model(eyes), &exf, &Style { color: [flick, flick, flick, 1.0], ..Style::solid().unlit(1.0) });
        }
        if self.prev.len() > 200 {
            let alive: Vec<u32> = town.hushes.iter().map(|h| h.id).collect();
            self.prev.retain(|k, _| alive.contains(k));
        }
    }

    fn draw_overlay(&self, gl: &glow::Context, town: &Town, cam: &Cam, _aspect: f32, ov: &Overlay) {
        let map = &town.map;
        let t = self.anim;
        let cube = self.model(Model::Cube);
        let ring = &self.ring;
        let _ = cam;
        let pulse = 0.55 + 0.25 * (t * 4.0).sin();
        // Footprint tiles.
        let footprint = |slf: &Scene, tx: i32, tz: i32, w: i32, h: i32, col: [f32; 3], a: f32| {
            for z in tz..tz + h {
                for x in tx..tx + w {
                    if !map.in_bounds(x, z) {
                        continue;
                    }
                    let c = Vec2::new(x as f32 + 0.5, z as f32 + 0.5);
                    let p = slf.at_tile(map, c, 0.06);
                    let xf = Mat4::from_translation(p) * Mat4::from_scale(Vec3::new(TILE * 0.94, 0.05, TILE * 0.94));
                    slf.gfx.draw(gl, cube, &xf, &Style { color: [col[0], col[1], col[2], a], vc: 0.0, ..Style::solid().unlit(2.0) });
                }
            }
        };
        if let Some((tx, tz)) = ov.cursor {
            if ov.ghost.is_none() {
                footprint(self, tx, tz, 1, 1, [0.9, 0.85, 0.6], 0.28);
            }
        }
        if let Some(id) = ov.hover.or(ov.selected) {
            if let Some(b) = town.building(id) {
                let d = def(b.kind);
                footprint(self, b.tx, b.tz, d.w, d.h, [0.9, 0.8, 0.5], 0.22 * pulse * 2.0);
            }
        }
        if let Some(id) = ov.selected {
            if let Some(b) = town.building(id) {
                let d = def(b.kind);
                footprint(self, b.tx, b.tz, d.w, d.h, [1.0, 0.9, 0.55], 0.35);
            }
        }
        if let Some((kind, tx, tz, ok)) = ov.ghost {
            let d = def(kind);
            let col = if ok { [0.55, 1.0, 0.7] } else { [1.0, 0.35, 0.3] };
            footprint(self, tx, tz, d.w, d.h, col, 0.32);
            let c = Vec2::new(tx as f32 + d.w as f32 * 0.5, tz as f32 + d.h as f32 * 0.5);
            let p = self.at_tile(map, c, 0.0);
            if let Some(m) = self.houses.get(&kind) {
                self.gfx.draw(gl, m, &Mat4::from_translation(p), &Style { color: [col[0], col[1], col[2], 0.55], vc: 1.0, ..Style::solid().unlit(2.0) });
            }
            if d.light > 0.0 {
                let k = if kind == Kind::Lantern { 8.0 } else { d.light };
                let p = self.at_tile(map, c, 0.15);
                let xf = Mat4::from_translation(p) * Mat4::from_scale(Vec3::new(k * TILE, 1.0, k * TILE));
                self.gfx.draw(gl, ring, &xf, &Style { color: [0.9, 0.8, 0.5, 0.8], vc: 0.0, ..Style::solid().unlit(2.0) });
            }
        }
        if let Some((c, r, col)) = ov.ring {
            let p = self.at_tile(map, c, 0.15);
            let xf = Mat4::from_translation(p) * Mat4::from_scale(Vec3::new(r * TILE, 1.0, r * TILE));
            self.gfx.draw(gl, ring, &xf, &Style { color: [col[0], col[1], col[2], 0.7], vc: 0.0, ..Style::solid().unlit(2.0) });
        }
        if let Some(c) = ov.arrow {
            let bob = (t * 3.0).sin() * 0.25;
            let p = self.at_tile(map, c, 3.4 + bob);
            let xf = Mat4::from_translation(p) * Mat4::from_rotation_y(t * 1.5) * Mat4::from_rotation_x(std::f32::consts::PI) * Mat4::from_translation(Vec3::new(0.0, -1.4, 0.0)) * Mat4::from_scale(Vec3::splat(1.1));
            self.gfx.draw(gl, self.model(Model::Arrow), &xf, &Style { color: [1.0, 0.85, 0.45, 0.92], vc: 0.0, ..Style::solid().unlit(2.0) });
        }
        // Flares from watch posts and searchlights.
        let _ = view_proj;
        let _ = Quat::IDENTITY;
    }
}

fn role_color(k: Kind) -> [f32; 3] {
    match k {
        Kind::Woodcutter => [0.45, 0.28, 0.18],
        Kind::Quarry => [0.45, 0.46, 0.5],
        Kind::IronMine | Kind::Smelter | Kind::Foundry => [0.5, 0.3, 0.22],
        Kind::LumenShaft => [0.3, 0.5, 0.55],
        Kind::Cellar | Kind::Chandlery => [0.5, 0.5, 0.3],
        Kind::Lamplighter => [0.55, 0.42, 0.2],
        Kind::WatchPost | Kind::Searchlight | Kind::BellTower => [0.28, 0.32, 0.46],
        Kind::Chapel => [0.5, 0.5, 0.52],
        _ => [0.42, 0.38, 0.34],
    }
}

#[allow(dead_code)]
fn _unused(_: Phase) {}
