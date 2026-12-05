//! The valley: terrain, the giant Riverblade, camp, dressing, far landmarks
//! and the (tiny) collision model the walkers use.

use dust_engine::glam::{Mat4, Quat, Vec2, Vec3};
use dust_engine::lod::Landmark;
use dust_engine::terrain::{fbm, Heightmap, TerrainChunks};

use crate::models::Model;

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
    /// A sculpted, vertex-coloured model.
    Model(crate::models::Model),
}

#[derive(Clone, Copy, Debug)]
pub struct Lamp {
    pub pos: Vec3,
    pub color: [f32; 3],
    pub radius: f32,
    /// Lowest y the light pool may sit at (water or deck).
    pub floor: f32,
    /// Whether a soft pool of light is drawn on the ground beneath.
    pub pool: bool,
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

/// A sealed stone house that opens when both of its rune plates are held at once.
pub struct Vault {
    /// Floor centre of the house (door on +Z).
    pub center: Vec3,
    pub plates: [Vec3; 2],
    /// How close counts as standing on a plate.
    pub radius: f32,
    /// The door slab while it is shut.
    pub door: Aabb,
    /// 0 shut, 1 open (the slab has sunk into the ground).
    pub open: f32,
    /// Seconds each plate stays lit after someone steps off it.
    pub hold: [f32; 2],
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
    /// Where it stands when nobody is near.
    pub home: Vec3,
    /// Seconds a lantern flare still holds it back.
    pub stun: f32,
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

/// A gap that one companion's ability can bridge: the slabs only exist (and
/// can only be walked on) once `bit` is set in the unlocked mask.
pub struct Span {
    pub bit: u32,
    pub ledge: Vec3,
    pub radius: f32,
    pub slabs: Vec<Aabb>,
    /// Which companion lends the ability (index into the story's companions).
    pub who: usize,
    pub color: [f32; 3],
    pub verb: &'static str,
}

impl Span {
    /// Top surface of slab `k` and its size, for drawing.
    pub fn slab(&self, k: usize) -> (Vec3, Vec3) {
        let b = &self.slabs[k];
        let c = (b.min + b.max) * 0.5;
        (Vec3::new(c.x, b.max.y - 0.2, c.z), Vec3::new(b.max.x - b.min.x, 0.4, b.max.z - b.min.z))
    }
}

pub struct World {
    pub region: usize,
    pub map: Heightmap,
    pub chunks: TerrainChunks,
    pub platforms: Vec<Aabb>,
    pub obstacles: Vec<Obstacle>,
    pub props: Vec<Prop>,
    pub staring: Vec<Staring>,
    pub far: Vec<FarLandmark>,
    pub echoes: Vec<EchoSite>,
    pub spans: Vec<Span>,
    /// The arch that leads on to the next region (opens when all echoes are heard).
    pub gate: Vec3,
    /// Landmark centre lines for the map.
    pub landmark_line: Vec<(Vec2, Vec2)>,
    /// Y below which a walker has fallen out of the world.
    pub fall_y: f32,
    pub river: bool,
    /// Street lamps, braziers and lanterns: they light the ground nearby.
    pub lamps: Vec<Lamp>,
    pub vaults: Vec<Vault>,
}

pub(crate) fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// X of the dry river's centre line at a given Z.
pub fn river_x(z: f32) -> f32 {
    62.0 + 18.0 * (z * 0.02 + 0.5).sin()
}

pub(crate) fn corridor_flat(x: f32, z: f32) -> f32 {
    let dx = (-30.0 - x).max(x - 185.0).max(0.0);
    let dz = ((z - SWORD.z).abs() - 22.0).max(0.0);
    1.0 - smooth(0.0, 30.0, (dx * dx + dz * dz).sqrt())
}

pub fn terrain_height_r0(x: f32, z: f32) -> f32 {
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

pub(crate) struct Rng(pub u64);
impl Rng {
    pub(crate) fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / 16_777_216.0
    }
    pub(crate) fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

pub(crate) fn rot_z(deg: f32) -> Quat {
    Quat::from_rotation_z(deg.to_radians())
}

pub(crate) fn dead_tree(rng: &mut Rng) -> (Vec<Part>, f32) {
    let m = [Model::Tree0, Model::Tree1, Model::Tree2, Model::Tree3][(rng.next() * 4.0) as usize % 4];
    let k = rng.range(0.85, 1.35);
    let q = Quat::from_rotation_y(rng.range(0.0, std::f32::consts::TAU));
    (vec![part(Shape::Model(m), Vec3::ZERO, q, Vec3::splat(k), [1.0; 3], 0.0)], 0.6 * k)
}

pub(crate) fn rock(rng: &mut Rng) -> Vec<Part> {
    let m = [Model::Rock0, Model::Rock1, Model::Rock2, Model::Rock3][(rng.next() * 4.0) as usize % 4];
    let s = rng.range(0.9, 2.6);
    let q = Quat::from_rotation_y(rng.range(0.0, std::f32::consts::TAU));
    vec![part(Shape::Model(m), Vec3::new(0.0, -s * 0.05, 0.0), q, Vec3::new(s * rng.range(0.9, 1.3), s, s * rng.range(0.9, 1.3)), [1.0; 3], 0.0)]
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
    pub fn new(region: usize) -> Self {
        let n = (HALF * 2.0 / CELL) as usize + 1;
        let map = Heightmap::from_fn(n, n, CELL, Vec2::splat(-HALF), |x, z| crate::regions::terrain(region, x, z));
        let mut chunks = TerrainChunks::new(&map, 16, vec![95.0, 190.0, 380.0]);
        chunks.skirt = 3.0;
        chunks.uv_scale = 6.0;

        let mut w = World {
            region,
            map,
            chunks,
            platforms: Vec::new(),
            obstacles: Vec::new(),
            props: Vec::new(),
            staring: Vec::new(),
            far: Vec::new(),
            echoes: Vec::new(),
            spans: Vec::new(),
            gate: Vec3::ZERO,
            landmark_line: Vec::new(),
            fall_y: -60.0,
            river: region == 0,
            lamps: Vec::new(),
            vaults: Vec::new(),
        };
        crate::regions::build(&mut w);
        crate::dressing::build(&mut w);
        w.build_vault();
        w.build_camp();
        w.scatter();
        w.build_staring();
        if region + 1 < crate::regions::REGION_COUNT {
            w.build_gate();
        }
        w
    }

    /// The arch to the next region: two pillars and a lintel with a pale door of light.
    fn build_gate(&mut self) {
        let g = self.gate;
        let id = Quat::IDENTITY;
        let stone = [0.16, 0.17, 0.22];
        let parts = vec![
            part(Shape::Model(Model::GateArch), Vec3::ZERO, id, Vec3::ONE, [1.0; 3], 0.0),
            part(Shape::Cube, Vec3::new(0.0, 6.0, 0.0), id, Vec3::new(7.6, 11.0, 0.1), [0.6, 0.78, 1.0], 1.4),
        ];
        self.props.push(Prop { pos: g, parts, cull: 900.0 });
        self.obstacles.push(Obstacle { x: g.x - 5.0, z: g.z, r: 1.6 });
        self.obstacles.push(Obstacle { x: g.x + 5.0, z: g.z, r: 1.6 });
    }

    /// Highest surface under (x, z) that a walker standing at `y` can step onto.
    pub fn support(&self, x: f32, z: f32, y: f32) -> f32 {
        self.support_with(x, z, y, 0)
    }

    /// Slabs of every span whose bit is set in `open`.
    fn open_slabs(&self, open: u32) -> impl Iterator<Item = &Aabb> {
        self.spans.iter().filter(move |s| open & s.bit != 0).flat_map(|s| s.slabs.iter())
    }

    /// Like `support`, with unlocked span slabs counted.
    pub fn support_with(&self, x: f32, z: f32, y: f32, open: u32) -> f32 {
        let mut h = self.map.height_at(x, z);
        for p in self.platforms.iter().chain(self.open_slabs(open)) {
            if x >= p.min.x && x <= p.max.x && z >= p.min.z && z <= p.max.z && p.max.y <= y + STEP_UP && p.max.y > h {
                h = p.max.y;
            }
        }
        h
    }

    /// True if a walker at height `y` cannot occupy (x, z).
    pub fn blocked(&self, x: f32, z: f32, y: f32) -> bool {
        self.blocked_with(x, z, y, 0)
    }

    pub fn blocked_with(&self, x: f32, z: f32, y: f32, open: u32) -> bool {
        if x.abs() > HALF - 6.0 || z.abs() > HALF - 6.0 {
            return true;
        }
        if self.map.height_at(x, z) > y + STEP_UP * 1.6 {
            return true;
        }
        for p in self.platforms.iter().chain(self.open_slabs(open)) {
            if x >= p.min.x && x <= p.max.x && z >= p.min.z && z <= p.max.z && p.max.y > y + STEP_UP && p.min.y < y + 1.8 {
                return true;
            }
        }
        if self.vaults.iter().any(|v| v.open < 0.85 && x >= v.door.min.x && x <= v.door.max.x && z >= v.door.min.z && z <= v.door.max.z) {
            return true;
        }
        self.obstacles.iter().any(|o| {
            let (dx, dz) = (x - o.x, z - o.z);
            dx * dx + dz * dz < o.r * o.r
        })
    }

    /// The region's sealed house: stone walls, a sunken door, two rune plates out front.
    fn build_vault(&mut self) {
        let (cx, cz) = crate::notes::VAULTS[self.region.min(4)];
        let h = self.map.height_at(cx, cz);
        let c = Vec3::new(cx, h, cz);
        let wall = |x0: f32, x1: f32, z0: f32, z1: f32| Aabb { min: Vec3::new(cx + x0, h - 3.0, cz + z0), max: Vec3::new(cx + x1, h + 5.4, cz + z1) };
        self.platforms.push(wall(-5.1, 5.1, -5.1, -3.9));
        self.platforms.push(wall(-5.1, -3.9, -5.1, 5.1));
        self.platforms.push(wall(3.9, 5.1, -5.1, 5.1));
        self.platforms.push(wall(-5.1, -1.5, 3.9, 5.1));
        self.platforms.push(wall(1.5, 5.1, 3.9, 5.1));
        let p0 = Vec3::new(cx - 6.8, self.map.height_at(cx - 6.8, cz + 9.0), cz + 9.0);
        let p1 = Vec3::new(cx + 6.8, self.map.height_at(cx + 6.8, cz + 9.0), cz + 9.0);
        self.vaults.push(Vault { center: c, plates: [p0, p1], radius: 2.1, door: wall(-1.6, 1.6, 3.9, 5.1), open: 0.0, hold: [0.0; 2] });
        self.props.push(Prop { pos: c, parts: vec![part(Shape::Model(Model::VaultHouse), Vec3::ZERO, Quat::IDENTITY, Vec3::ONE, [1.0; 3], 0.0)], cull: 320.0 });
        // A cold blue light over the door so it can be seen from afar.
        self.lamps.push(Lamp { pos: c + Vec3::new(0.0, 5.6, 6.0), color: [0.45, 0.62, 1.0], radius: 22.0, floor: -99.0, pool: true });
    }

    pub(crate) fn build_sword(&mut self) {
        let a = SWORD;
        let id = Quat::IDENTITY;
        let w = [1.0f32; 3];
        let mm = |m: Model| part(Shape::Model(m), Vec3::ZERO, id, Vec3::ONE, w, 0.0);
        let parts = vec![mm(Model::SwordHilt), mm(Model::SwordGuard), mm(Model::SwordBlade), mm(Model::SwordShard)];
        // Collision stays a few plain boxes: blade segments, then the guard and grip below.
        for (x0, x1, wd, top) in [(41.0f32, 121.0f32, 16.0f32, 5.0f32), (121.0, 140.0, 12.5, 5.0), (140.0, 168.0, 8.0, 9.0)] {
            self.platforms.push(Aabb {
                min: a + Vec3::new(x0, 0.0, -wd * 0.5),
                max: a + Vec3::new(x1, top, wd * 0.5),
            });
        }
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
            steps.push(part(Shape::Model(Model::StairBlock), Vec3::new((x0 + x1) * 0.5 - a.x, 0.0, (z0 + z1) * 0.5 - a.z), id, Vec3::new(x1 - x0, rise, z1 - z0), [1.0; 3], 0.0));
        }
        // Lanterns of the pilgrims on the steps: tiny warm points.
        steps.push(part(Shape::Sphere, Vec3::new(104.0, 1.6, -13.0), id, Vec3::splat(0.5), [1.0, 0.65, 0.3], 2.6));
        self.props.push(Prop { pos: a, parts: steps, cull: 260.0 });
    }

    fn build_camp(&mut self) {
        let id = Quat::IDENTITY;
        let w = [1.0f32; 3];
        let mut parts = Vec::new();
        // Fire pit ring.
        for i in 0..9 {
            let a = i as f32 / 9.0 * std::f32::consts::TAU;
            parts.push(part(Shape::Model(Model::FireStone), Vec3::new(a.cos() * 1.5, 0.0, a.sin() * 1.5 + 5.0), Quat::from_rotation_y(i as f32 * 1.7), Vec3::splat(1.0), w, 0.0));
        }
        // Log seats.
        for (x, z, yaw) in [(-4.0, 5.5, 0.4), (4.2, 6.0, -0.5), (0.5, 10.0, 1.5), (-0.5, 0.2, 0.0)] {
            parts.push(part(Shape::Model(Model::Log), Vec3::new(x, 0.0, z), Quat::from_rotation_y(yaw), Vec3::ONE, w, 0.0));
        }
        // Two low tents.
        for (x, z, yaw) in [(-9.0, 1.0, 0.7f32), (8.5, 0.5, -0.6)] {
            parts.push(part(Shape::Model(Model::Tent), Vec3::new(x, 0.0, z), Quat::from_rotation_y(yaw), Vec3::splat(1.25), w, 0.0));
        }
        self.props.push(Prop { pos: Vec3::ZERO, parts, cull: 400.0 });
        // A ring of standing stones with faint runes.
        let mut stones = Vec::new();
        for i in 0..9 {
            let a = i as f32 / 9.0 * std::f32::consts::TAU + 0.2;
            let (x, z) = (a.cos() * 17.0, a.sin() * 17.0 + 5.0);
            let h = 5.5 + (i % 3) as f32 * 1.4;
            let yaw = Quat::from_rotation_y(-a);
            stones.push(part(Shape::Model(Model::StandingStone), Vec3::new(x, 0.0, z), yaw, Vec3::new(1.8, h, 1.8), w, 0.0));
            stones.push(part(Shape::Cube, Vec3::new(x, h * 0.62, z) + yaw * Vec3::new(0.0, 0.0, -0.52), yaw, Vec3::new(0.25, h * 0.4, 0.05), [0.3, 0.75, 1.0], 1.1));
            self.obstacles.push(Obstacle { x, z, r: 1.4 });
        }
        let _ = id;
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
            if Vec2::new(x, z).distance(Vec2::new(0.0, 5.0)) < 24.0 {
                continue;
            }
            if self.region == 0 && ((x - river_x(z)).abs() < 20.0 || corridor_flat(x, z) > 0.02) {
                continue;
            }
            if crate::regions::keep_clear(self.region, x, z) {
                continue;
            }
            {
                let (vx, vz) = crate::notes::VAULTS[self.region.min(4)];
                if (x - vx).abs() < 14.0 && z > vz - 9.0 && z < vz + 17.0 {
                    continue;
                }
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
                home: Vec3::new(*x, y, *z),
                stun: 0.0,
            });
        }
    }
}
