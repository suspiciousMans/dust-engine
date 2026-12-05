//! The valley: terrain, the giant Riverblade, camp, dressing, far landmarks
//! and the (tiny) collision model the walkers use.

use dust_engine::glam::{Mat4, Quat, Vec2, Vec3};
use dust_engine::lod::Landmark;
use dust_engine::terrain::{fbm, Heightmap, TerrainChunks};

pub const HALF: f32 = 256.0;
pub const CELL: f32 = 2.0;
pub const STEP_UP: f32 = 0.95;

pub const CAMP: Vec3 = Vec3::new(0.0, 0.0, 0.0);
/// Riverblade pommel anchor (the blade lies along +X from here).
pub const SWORD: Vec3 = Vec3::new(-10.0, 0.0, -35.0);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Cube,
    Sphere,
    Cylinder,
    Cone,
}

#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub shape: Shape,
    pub local: Mat4,
    pub color: [f32; 4],
    pub emissive: f32,
}

pub fn part(shape: Shape, t: Vec3, rot: Quat, scale: Vec3, color: [f32; 3], emissive: f32) -> Part {
    Part {
        shape,
        local: Mat4::from_scale_rotation_translation(scale, rot, t),
        color: [color[0], color[1], color[2], 1.0],
        emissive,
    }
}

/// A group of parts drawn together, culled by distance.
#[derive(Clone, Debug)]
pub struct Prop {
    pub pos: Vec3,
    pub parts: Vec<Part>,
    pub cull: f32,
}

pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

pub struct Obstacle {
    pub x: f32,
    pub z: f32,
    pub r: f32,
}

pub struct Staring {
    pub pos: Vec3,
    pub yaw: f32,
    /// Becomes visible from this night onward (0 = from the start).
    pub from_night: u32,
}

pub struct FarLandmark {
    pub landmark: Landmark,
    pub parts: Vec<Part>,
    pub name: &'static str,
}

/// A place where the war can be heard again.
#[derive(Clone, Copy, Debug)]
pub struct EchoSite {
    pub pos: Vec3,
    pub radius: f32,
}

/// Ghost slabs of the Lantern Wizard's path up to the raised blade tip.
pub const LANTERN_SLABS: usize = 5;

pub struct World {
    pub map: Heightmap,
    pub chunks: TerrainChunks,
    pub platforms: Vec<Aabb>,
    pub obstacles: Vec<Obstacle>,
    pub props: Vec<Prop>,
    pub staring: Vec<Staring>,
    pub far: Vec<FarLandmark>,
    pub echoes: Vec<EchoSite>,
    /// Where the raised ledge starts; the Wizard can light a path here.
    pub ledge: Vec3,
    /// Platforms that only exist once the lantern path is lit.
    pub lantern_platforms: Vec<Aabb>,
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// X of the dry river's centre line at a given Z.
pub fn river_x(z: f32) -> f32 {
    62.0 + 18.0 * (z * 0.02 + 0.5).sin()
}

fn corridor_flat(x: f32, z: f32) -> f32 {
    let dx = (-30.0 - x).max(x - 185.0).max(0.0);
    let dz = ((z - SWORD.z).abs() - 22.0).max(0.0);
    1.0 - smooth(0.0, 30.0, (dx * dx + dz * dz).sqrt())
}

pub fn terrain_height(x: f32, z: f32) -> f32 {
    let n = fbm(x * 0.011, z * 0.011, 4, 3);
    let mut hills = (n - 0.42) * 30.0;
    let camp_d = Vec2::new(x, z).distance(Vec2::new(CAMP.x, CAMP.z));
    let flat = smooth(16.0, 50.0, camp_d).min(1.0 - corridor_flat(x, z));
    hills *= flat;
    // Ring of mountains closes the horizon.
    let edge = smooth(150.0, 245.0, x.abs().max(z.abs()));
    let mount = edge * (46.0 + 90.0 * fbm(x * 0.02, z * 0.02, 3, 9));
    // The dry river bed.
    let d = (x - river_x(z)).abs();
    let channel = -7.5 * (-(d / 15.0).powi(2)).exp();
    let bank = 1.4 * (-((d - 20.0) / 6.0).powi(2)).exp();
    hills + mount + channel + bank
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / 16_777_216.0
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

fn rot_z(deg: f32) -> Quat {
    Quat::from_rotation_z(deg.to_radians())
}

fn dead_tree(rng: &mut Rng) -> (Vec<Part>, f32) {
    let h = rng.range(4.0, 8.5);
    let bark = [0.10, 0.09, 0.12];
    let mut parts = vec![part(Shape::Cylinder, Vec3::new(0.0, h * 0.5, 0.0), Quat::IDENTITY, Vec3::new(0.7, h, 0.7), bark, 0.0)];
    for i in 0..rng.range(2.0, 5.0) as u32 {
        let y = h * rng.range(0.45, 0.95);
        let yaw = rng.range(0.0, std::f32::consts::TAU);
        let lean = rng.range(35.0, 70.0);
        let len = rng.range(1.8, 3.6) * (1.2 - y / (h * 1.4));
        let q = Quat::from_rotation_y(yaw) * rot_z(lean);
        let dir = q * Vec3::Y;
        parts.push(part(Shape::Cylinder, Vec3::new(0.0, y, 0.0) + dir * len * 0.5, q, Vec3::new(0.28, len, 0.28), bark, 0.0));
        let _ = i;
    }
    (parts, 0.6)
}

fn rock(rng: &mut Rng) -> Vec<Part> {
    let s = rng.range(1.2, 4.2);
    vec![part(
        Shape::Sphere,
        Vec3::new(0.0, s * 0.18, 0.0),
        Quat::from_rotation_y(rng.range(0.0, 6.28)),
        Vec3::new(s * rng.range(1.0, 1.6), s * rng.range(0.6, 1.0), s * rng.range(0.9, 1.4)),
        [0.21, 0.22, 0.26],
        0.0,
    )]
}

/// A hooded, faceless-or-blue-eyed standing figure used for NPCs.
pub fn figure_parts(robe: [f32; 3], height: f32, eyes: bool) -> Vec<Part> {
    let mut p = vec![
        part(Shape::Cone, Vec3::new(0.0, height * 0.38, 0.0), Quat::IDENTITY, Vec3::new(height * 0.36, height * 0.76, height * 0.36), robe, 0.0),
        part(Shape::Sphere, Vec3::new(0.0, height * 0.86, 0.0), Quat::IDENTITY, Vec3::splat(height * 0.2), [0.78, 0.76, 0.8], 0.0),
    ];
    if eyes {
        for sx in [-1.0, 1.0] {
            p.push(part(
                Shape::Sphere,
                Vec3::new(sx * height * 0.045, height * 0.885, -height * 0.092),
                Quat::IDENTITY,
                Vec3::splat(height * 0.034),
                [0.35, 0.75, 1.0],
                2.4,
            ));
        }
    }
    p
}

impl World {
    pub fn new() -> Self {
        let n = (HALF * 2.0 / CELL) as usize + 1;
        let map = Heightmap::from_fn(n, n, CELL, Vec2::splat(-HALF), terrain_height);
        let mut chunks = TerrainChunks::new(&map, 16, vec![95.0, 190.0, 380.0]);
        chunks.skirt = 3.0;
        chunks.uv_scale = 6.0;

        let mut w = World {
            map,
            chunks,
            platforms: Vec::new(),
            obstacles: Vec::new(),
            props: Vec::new(),
            staring: Vec::new(),
            far: Vec::new(),
            echoes: vec![
                EchoSite { pos: SWORD + Vec3::new(104.0, 0.0, -19.0), radius: 11.0 },
                EchoSite { pos: SWORD + Vec3::new(60.0, 5.0, 0.0), radius: 9.0 },
                EchoSite { pos: SWORD + Vec3::new(160.0, 9.0, 0.0), radius: 8.0 },
            ],
            ledge: SWORD + Vec3::new(128.0, 5.0, 0.0),
            lantern_platforms: Vec::new(),
        };
        w.build_sword();
        w.build_lantern_slabs();
        w.build_camp();
        w.scatter();
        w.build_staring();
        w.build_far_landmarks();
        w
    }

    /// Highest surface under (x, z) that a walker standing at `y` can step onto.
    pub fn support(&self, x: f32, z: f32, y: f32) -> f32 {
        self.support_with(x, z, y, false)
    }

    /// Like `support`, with the lantern path slabs counted when `lit`.
    pub fn support_with(&self, x: f32, z: f32, y: f32, lit: bool) -> f32 {
        let mut h = self.map.height_at(x, z);
        let extra: &[Aabb] = if lit { &self.lantern_platforms } else { &[] };
        for p in self.platforms.iter().chain(extra.iter()) {
            if x >= p.min.x && x <= p.max.x && z >= p.min.z && z <= p.max.z && p.max.y <= y + STEP_UP && p.max.y > h {
                h = p.max.y;
            }
        }
        h
    }

    /// True if a walker at height `y` cannot occupy (x, z).
    pub fn blocked(&self, x: f32, z: f32, y: f32) -> bool {
        self.blocked_with(x, z, y, false)
    }

    pub fn blocked_with(&self, x: f32, z: f32, y: f32, lit: bool) -> bool {
        if x.abs() > HALF - 6.0 || z.abs() > HALF - 6.0 {
            return true;
        }
        if self.map.height_at(x, z) > y + STEP_UP * 1.6 {
            return true;
        }
        let extra: &[Aabb] = if lit { &self.lantern_platforms } else { &[] };
        for p in self.platforms.iter().chain(extra.iter()) {
            if x >= p.min.x && x <= p.max.x && z >= p.min.z && z <= p.max.z && p.max.y > y + STEP_UP && p.min.y < y + 1.8 {
                return true;
            }
        }
        self.obstacles.iter().any(|o| {
            let (dx, dz) = (x - o.x, z - o.z);
            dx * dx + dz * dz < o.r * o.r
        })
    }

    fn build_sword(&mut self) {
        let a = SWORD;
        let steel = [0.23, 0.27, 0.37];
        let dark = [0.08, 0.09, 0.12];
        let leather = [0.16, 0.10, 0.09];
        let id = Quat::IDENTITY;
        let mut parts = vec![
            // Pommel.
            part(Shape::Sphere, Vec3::new(0.0, 5.0, 0.0), id, Vec3::splat(12.0), steel, 0.0),
            // Grip lying along +X.
            part(Shape::Cylinder, Vec3::new(20.0, 4.0, 0.0), rot_z(90.0), Vec3::new(6.4, 28.0, 6.4), leather, 0.0),
            // Crossguard, a wall of metal across the blade.
            part(Shape::Cube, Vec3::new(38.0, 5.5, 0.0), id, Vec3::new(6.0, 11.0, 66.0), steel, 0.0),
            part(Shape::Sphere, Vec3::new(38.0, 5.5, 33.0), id, Vec3::new(9.0, 12.0, 9.0), steel, 0.0),
            part(Shape::Sphere, Vec3::new(38.0, 5.5, -33.0), id, Vec3::new(9.0, 12.0, 9.0), steel, 0.0),
        ];
        for i in 0..6 {
            parts.push(part(Shape::Cylinder, Vec3::new(9.0 + i as f32 * 4.4, 4.0, 0.0), rot_z(90.0), Vec3::new(6.9, 0.9, 6.9), dark, 0.0));
        }
        // Blade in tapering segments. The last stretch is a raised shard: the
        // blade snapped long ago and the tip tilted up (top y = 9).
        let segs = [(41.0, 121.0, 16.0, 5.0), (121.0, 140.0, 12.5, 5.0), (140.0, 168.0, 8.0, 9.0)];
        for (x0, x1, wd, top) in segs {
            let len = x1 - x0;
            parts.push(part(Shape::Cube, Vec3::new((x0 + x1) * 0.5, top * 0.5, 0.0), id, Vec3::new(len, top, wd), steel, 0.0));
            self.platforms.push(Aabb {
                min: a + Vec3::new(x0, 0.0, -wd * 0.5),
                max: a + Vec3::new(x1, top, wd * 0.5),
            });
        }
        parts.push(part(Shape::Cone, Vec3::new(175.0, 4.5, 0.0), rot_z(-90.0), Vec3::new(8.0, 14.0, 8.0), steel, 0.0));
        // Fuller groove and a few rust stains along the top.
        parts.push(part(Shape::Cube, Vec3::new(85.0, 5.05, 0.0), id, Vec3::new(80.0, 0.2, 3.0), dark, 0.0));
        parts.push(part(Shape::Cube, Vec3::new(130.0, 5.05, 2.0), id, Vec3::new(18.0, 0.2, 5.0), [0.30, 0.17, 0.12], 0.0));
        self.props.push(Prop { pos: a, parts, cull: 99999.0 });
        // Crossguard and pommel are solid.
        self.platforms.push(Aabb { min: a + Vec3::new(35.0, 0.0, -33.0), max: a + Vec3::new(41.0, 11.0, 33.0) });
        self.platforms.push(Aabb { min: a + Vec3::new(-6.0, 0.0, -6.0), max: a + Vec3::new(6.0, 10.0, 6.0) });
        self.platforms.push(Aabb { min: a + Vec3::new(6.0, 0.0, -3.0), max: a + Vec3::new(34.0, 7.0, 3.0) });
        // Pilgrim steps up the blade's north side, past the river.
        let mut steps = Vec::new();
        // Six risers of 5/6 each: every step is within STEP_UP, and the top
        // one meets the blade's surface exactly.
        const RISERS: usize = 6;
        for k in 1..=RISERS {
            let rise = 5.0 * k as f32 / RISERS as f32;
            let depth = 1.7 * (RISERS + 1 - k) as f32;
            let (x0, x1) = (a.x + 106.0, a.x + 114.0);
            let (z0, z1) = (a.z - 8.0 - depth, a.z - 8.0);
            self.platforms.push(Aabb { min: Vec3::new(x0, 0.0, z0), max: Vec3::new(x1, rise, z1) });
            steps.push(part(
                Shape::Cube,
                Vec3::new((x0 + x1) * 0.5 - a.x, rise * 0.5, (z0 + z1) * 0.5 - a.z),
                id,
                Vec3::new(x1 - x0, rise, z1 - z0),
                [0.27, 0.29, 0.31],
                0.0,
            ));
        }
        // Lanterns of the pilgrims on the steps: tiny warm points.
        steps.push(part(Shape::Sphere, Vec3::new(104.0, 1.6, -13.0), id, Vec3::splat(0.5), [1.0, 0.65, 0.3], 2.6));
        self.props.push(Prop { pos: a, parts: steps, cull: 260.0 });
    }

    fn build_lantern_slabs(&mut self) {
        // Five slabs climbing from the blade (y 5) to the shard (y 9), 0.8 apart.
        for k in 0..LANTERN_SLABS {
            let x0 = SWORD.x + 128.0 + k as f32 * 2.4;
            self.lantern_platforms.push(Aabb {
                min: Vec3::new(x0, 0.0, SWORD.z - 3.0),
                max: Vec3::new(x0 + 2.4, 5.8 + k as f32 * 0.8, SWORD.z + 3.0),
            });
        }
    }

    /// Top surface of lantern slab `k` and its center, for drawing.
    pub fn lantern_slab(&self, k: usize) -> (Vec3, Vec3) {
        let b = &self.lantern_platforms[k];
        let c = (b.min + b.max) * 0.5;
        (Vec3::new(c.x, b.max.y - 0.2, c.z), Vec3::new(b.max.x - b.min.x, 0.4, b.max.z - b.min.z))
    }

    fn build_camp(&mut self) {
        let id = Quat::IDENTITY;
        let stone = [0.22, 0.23, 0.27];
        let mut parts = Vec::new();
        // Fire pit ring.
        for i in 0..9 {
            let a = i as f32 / 9.0 * std::f32::consts::TAU;
            parts.push(part(Shape::Sphere, Vec3::new(a.cos() * 1.5, 0.25, a.sin() * 1.5 + 5.0), id, Vec3::new(0.9, 0.55, 0.9), stone, 0.0));
        }
        // Log seats.
        for (x, z, yaw) in [(-4.0, 5.5, 0.4), (4.2, 6.0, -0.5), (0.5, 10.0, 1.5), (-0.5, 0.2, 0.0)] {
            parts.push(part(Shape::Cylinder, Vec3::new(x, 0.45, z), Quat::from_rotation_y(yaw) * rot_z(90.0), Vec3::new(0.9, 3.4, 0.9), [0.17, 0.11, 0.08], 0.0));
        }
        // Two low tents.
        for (x, z, yaw) in [(-9.0, 1.0, 0.7f32), (8.5, 0.5, -0.6)] {
            parts.push(part(Shape::Cone, Vec3::new(x, 1.5, z), Quat::from_rotation_y(yaw), Vec3::new(5.5, 3.0, 5.5), [0.13, 0.12, 0.16], 0.0));
        }
        self.props.push(Prop { pos: Vec3::ZERO, parts, cull: 400.0 });
        // A ring of standing stones with faint runes.
        let mut stones = Vec::new();
        for i in 0..9 {
            let a = i as f32 / 9.0 * std::f32::consts::TAU + 0.2;
            let (x, z) = (a.cos() * 17.0, a.sin() * 17.0 + 5.0);
            let h = 5.5 + (i % 3) as f32 * 1.4;
            let yaw = Quat::from_rotation_y(-a);
            stones.push(part(Shape::Cube, Vec3::new(x, h * 0.5, z), yaw, Vec3::new(1.8, h, 1.0), [0.20, 0.21, 0.26], 0.0));
            stones.push(part(Shape::Cube, Vec3::new(x, h * 0.62, z) + yaw * Vec3::new(0.0, 0.0, -0.52), yaw, Vec3::new(0.25, h * 0.4, 0.05), [0.3, 0.75, 1.0], 1.1));
            self.obstacles.push(Obstacle { x, z, r: 1.4 });
        }
        self.props.push(Prop { pos: Vec3::ZERO, parts: stones, cull: 500.0 });
    }

    fn scatter(&mut self) {
        let mut rng = Rng(0x9E3779B97F4A7C15);
        let (mut trees, mut rocks) = (0, 0);
        let mut guard = 0;
        while (trees < 260 || rocks < 140) && guard < 6000 {
            guard += 1;
            let (x, z) = (rng.range(-235.0, 235.0), rng.range(-235.0, 235.0));
            let h = self.map.height_at(x, z);
            if self.map.slope_deg(x, z) > 32.0 || h > 22.0 {
                continue;
            }
            if (x - river_x(z)).abs() < 20.0 || Vec2::new(x, z).distance(Vec2::new(0.0, 5.0)) < 24.0 {
                continue;
            }
            if corridor_flat(x, z) > 0.02 {
                continue;
            }
            if rng.next() < 0.5 && trees < 260 {
                let (parts, r) = dead_tree(&mut rng);
                self.props.push(Prop { pos: Vec3::new(x, h, z), parts, cull: 230.0 });
                self.obstacles.push(Obstacle { x, z, r });
                trees += 1;
            } else if rocks < 140 {
                let parts = rock(&mut rng);
                self.props.push(Prop { pos: Vec3::new(x, h, z), parts, cull: 190.0 });
                rocks += 1;
            }
        }
    }

    fn build_staring(&mut self) {
        let mut rng = Rng(0xC0FFEE);
        let spots = [
            (-60.0, 70.0), (85.0, 60.0), (-110.0, -20.0), (30.0, 130.0),
            (-40.0, -110.0), (140.0, -90.0), (-150.0, 100.0), (95.0, 175.0),
            (-20.0, 190.0), (160.0, 20.0),
        ];
        for (i, (x, z)) in spots.iter().enumerate() {
            let y = self.map.height_at(*x, *z);
            self.staring.push(Staring {
                pos: Vec3::new(*x, y, *z),
                yaw: rng.range(0.0, 6.28),
                from_night: if i < 4 { 0 } else { 1 + (i as u32 - 4) / 2 },
            });
        }
    }

    fn build_far_landmarks(&mut self) {
        let id = Quat::IDENTITY;
        let stone = [0.05, 0.06, 0.09];
        let steel = [0.07, 0.08, 0.11];
        // The Spear pinning a mountain (north-east).
        let mut spear = vec![
            part(Shape::Cone, Vec3::new(0.0, 280.0, 0.0), id, Vec3::new(900.0, 560.0, 700.0), stone, 0.0),
            part(Shape::Cylinder, Vec3::new(40.0, 520.0, 0.0), rot_z(-12.0), Vec3::new(34.0, 1100.0, 34.0), steel, 0.0),
            part(Shape::Cone, Vec3::new(160.0, 1120.0, 0.0), rot_z(-12.0), Vec3::new(70.0, 150.0, 70.0), steel, 0.0),
            part(Shape::Cube, Vec3::new(-35.0, 90.0, 0.0), rot_z(-12.0), Vec3::new(110.0, 14.0, 14.0), steel, 0.0),
        ];
        spear.push(part(Shape::Sphere, Vec3::new(-20.0, 130.0, -20.0), id, Vec3::splat(10.0), [1.0, 0.7, 0.35], 2.6));
        self.far.push(FarLandmark { landmark: Landmark::new(Vec3::new(1050.0, 0.0, -1500.0), 1.0), parts: spear, name: "Spearhold" });
        // The Bolt Market (west): a crossbow bolt as long as a street, windows lit.
        let mut bolt = vec![
            part(Shape::Cylinder, Vec3::new(0.0, 70.0, 0.0), Quat::from_rotation_y(0.4) * rot_z(90.0), Vec3::new(38.0, 900.0, 38.0), steel, 0.0),
            part(Shape::Cone, Vec3::new(-520.0 * 0.92, 70.0, 520.0 * 0.38 * -1.0), Quat::from_rotation_y(0.4) * rot_z(90.0), Vec3::new(90.0, 160.0, 90.0), steel, 0.0),
        ];
        for i in 0..14 {
            let t = -380.0 + i as f32 * 54.0;
            let (dx, dz) = (0.4f32.cos() * t, -(0.4f32.sin()) * t);
            bolt.push(part(Shape::Cube, Vec3::new(dx, 112.0 + (i % 3) as f32 * 9.0, dz), id, Vec3::new(9.0, 8.0, 9.0), [1.0, 0.72, 0.38], 2.8));
        }
        self.far.push(FarLandmark { landmark: Landmark::new(Vec3::new(-1500.0, 0.0, -950.0), 1.0), parts: bolt, name: "The Bolt Market" });
        // The Shield Lake (south-east): a rim of metal holding a second moon.
        let shield = vec![
            part(Shape::Cylinder, Vec3::new(0.0, 25.0, 0.0), id, Vec3::new(900.0, 60.0, 900.0), steel, 0.0),
            part(Shape::Cylinder, Vec3::new(0.0, 56.0, 0.0), id, Vec3::new(740.0, 3.0, 740.0), [0.55, 0.65, 0.85], 1.4),
        ];
        self.far.push(FarLandmark { landmark: Landmark::new(Vec3::new(1000.0, 0.0, 1100.0), 1.0), parts: shield, name: "The Shield Lake" });
        // The Crown Field helm (north-west): a broken helm where the moon sets.
        let helm = vec![
            part(Shape::Sphere, Vec3::new(0.0, 130.0, 0.0), id, Vec3::new(560.0, 520.0, 560.0), stone, 0.0),
            part(Shape::Cone, Vec3::new(-250.0, 440.0, 0.0), rot_z(18.0), Vec3::new(70.0, 400.0, 70.0), steel, 0.0),
            part(Shape::Cone, Vec3::new(250.0, 360.0, 0.0), rot_z(-26.0), Vec3::new(60.0, 260.0, 60.0), steel, 0.0),
        ];
        self.far.push(FarLandmark { landmark: Landmark::new(Vec3::new(-700.0, -60.0, -2000.0), 1.0), parts: helm, name: "The Crown Field" });
    }
}
