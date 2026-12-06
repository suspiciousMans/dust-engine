//! The valley: a 64x64 tile grid, hand-placed features over seeded noise.
//! Pure data, no GL. World units: one tile is `TILE` units square.

use dust_engine::glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

pub const W: usize = 64;
pub const H: usize = 64;
pub const TILE: f32 = 2.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Ground {
    Soil,
    Rock,
    Water,
    Forest,
    Boulders,
    Ore,
    Lumen,
    Ruin,
    Fissure,
    Throat,
}

impl Ground {
    /// Can a Hush (or anyone) walk here?
    pub fn passable(self) -> bool {
        !matches!(self, Ground::Rock | Ground::Water | Ground::Throat | Ground::Boulders)
    }
    pub fn name(self) -> &'static str {
        match self {
            Ground::Soil => "Open ground",
            Ground::Rock => "Cliff",
            Ground::Water => "River",
            Ground::Forest => "Pine wood",
            Ground::Boulders => "Boulder field",
            Ground::Ore => "Iron vein",
            Ground::Lumen => "Lumen seam",
            Ground::Ruin => "Old ruins",
            Ground::Fissure => "A crack in the world",
            Ground::Throat => "The Throat",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum LandmarkKind {
    CompanyOffice,
    PellowHouse,
    ChapelRuin,
    OldMast,
    CageHead,
    RailTunnel,
    SchoolBell,
    Gallows,
    Shrine,
    Cemetery,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Landmark {
    pub kind: LandmarkKind,
    pub tx: usize,
    pub tz: usize,
}

impl LandmarkKind {
    pub fn name(self) -> &'static str {
        match self {
            LandmarkKind::CompanyOffice => "The Company Office",
            LandmarkKind::PellowHouse => "The Pellow house",
            LandmarkKind::ChapelRuin => "The old chapel",
            LandmarkKind::OldMast => "The radio mast",
            LandmarkKind::CageHead => "The cage head",
            LandmarkKind::RailTunnel => "The Harrow tunnel",
            LandmarkKind::SchoolBell => "The school bell",
            LandmarkKind::Gallows => "The headframe",
            LandmarkKind::Shrine => "A roadside shrine",
            LandmarkKind::Cemetery => "The Row",
        }
    }
    /// A line for the journal when it comes into the light.
    pub fn note(self) -> &'static str {
        match self {
            LandmarkKind::CompanyOffice => "Pay window shuttered. Behind it, a desk, and a ledger bound in oilcloth that nobody wanted to burn.",
            LandmarkKind::PellowHouse => "A blue door, one hinge gone. A child's boots by the step, a good size for a boy of nine. Nan says nothing, and steps over them.",
            LandmarkKind::ChapelRuin => "Roof gone, bell gone, pews all turned the same way: toward the Throat. Someone has kept candles here.",
            LandmarkKind::OldMast => "A radio mast, snapped halfway. The cable runs south, under the ground, toward Harrow Junction.",
            LandmarkKind::CageHead => "The cage head, wheel still turning very slowly in a wind that is not there.",
            LandmarkKind::RailTunnel => "The tunnel mouth to Harrow Junction. The rails go in bright. They do not come out.",
            LandmarkKind::SchoolBell => "A school with the roll still chalked up. Every name has a brass tick beside it, except the last six.",
            LandmarkKind::Gallows => "The headframe over the old drift, a steel gallows nobody ever hanged anyone from. The cables are singing.",
            LandmarkKind::Shrine => "A shelf of tin cups at a bend in the road, each with a stub of candle. Some are warm.",
            LandmarkKind::Cemetery => "The Row: one hundred and forty-one markers, and a hundred and forty-one tags on a wire, ticking in the draught.",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Map {
    pub ground: Vec<Ground>,
    /// What each tile still holds (timber, stone, ore, lumen).
    pub amount: Vec<f32>,
    /// Corner heights, (W+1) x (H+1).
    pub height: Vec<f32>,
    pub fissures: Vec<(usize, usize)>,
    pub landmarks: Vec<Landmark>,
    /// Hearth origin tile (top-left of its 3x3).
    pub hearth: (usize, usize),
    pub throat: (usize, usize),
}

pub fn hash2(x: i32, z: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E3779B1) ^ (z as u32).wrapping_mul(0x85EBCA6B) ^ seed.wrapping_mul(0xC2B2AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A2D39);
    h ^= h >> 15;
    (h & 0xFFFFFF) as f32 / 0xFFFFFF as f32
}

/// Smooth value noise in 0..1.
pub fn vnoise(x: f32, z: f32, seed: u32) -> f32 {
    let (xi, zi) = (x.floor() as i32, z.floor() as i32);
    let (fx, fz) = (x - xi as f32, z - zi as f32);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (s(fx), s(fz));
    let a = hash2(xi, zi, seed);
    let b = hash2(xi + 1, zi, seed);
    let c = hash2(xi, zi + 1, seed);
    let d = hash2(xi + 1, zi + 1, seed);
    (a + (b - a) * u) + ((c + (d - c) * u) - (a + (b - a) * u)) * v
}

pub fn idx(tx: usize, tz: usize) -> usize {
    tz * W + tx
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}

impl Map {
    pub fn generate() -> Self {
        let hearth = (30usize, 40usize);
        let hc = (hearth.0 as f32 + 1.5, hearth.1 as f32 + 1.5);
        let throat = (32usize, 9usize);
        let mut ground = vec![Ground::Soil; W * H];
        let mut amount = vec![0.0f32; W * H];
        let seed = 7u32;
        for tz in 0..H {
            for tx in 0..W {
                let p = (tx as f32 + 0.5, tz as f32 + 0.5);
                let edge = tx.min(tz).min(W - 1 - tx).min(H - 1 - tz) as f32;
                let n = vnoise(p.0 * 0.22, p.1 * 0.22, seed);
                let n2 = vnoise(p.0 * 0.09, p.1 * 0.09, seed + 5);
                let mut g = Ground::Soil;
                // The cliff ring, ragged.
                if edge < 3.0 + n * 3.5 {
                    g = Ground::Rock;
                }
                // Interior spurs and buttresses.
                if g == Ground::Soil && n2 > 0.74 && dist(p, hc) > 13.0 && dist(p, (throat.0 as f32, throat.1 as f32)) > 12.0 {
                    g = Ground::Rock;
                }
                // The river runs down the east side.
                if (14..H - 3).contains(&tz) {
                    let cx = 52.5 + 3.0 * (tz as f32 * 0.13).sin() + 1.5 * (tz as f32 * 0.31).sin();
                    if (p.0 - cx).abs() < 1.6 {
                        g = Ground::Water;
                    }
                }
                if g == Ground::Soil || g == Ground::Water && false {
                    // Forest belts: west, south-west, a copse north-west.
                    let f = |c: (f32, f32), r: f32| (1.0 - dist(p, c) / r).max(0.0);
                    let forest = f((12.0, 40.0), 11.0).max(f((19.0, 54.0), 8.0)).max(f((21.0, 24.0), 6.0)).max(f((41.0, 55.0), 5.0));
                    if forest > 0.0 && vnoise(p.0 * 0.55, p.1 * 0.55, seed + 11) < 0.32 + forest * 0.9 {
                        g = Ground::Forest;
                    }
                    let boulders = f((14.0, 17.0), 8.0).max(f((45.0, 47.0), 6.0)).max(f((24.0, 30.0), 3.0));
                    if g == Ground::Soil && boulders > 0.0 && vnoise(p.0 * 0.6, p.1 * 0.6, seed + 21) < 0.2 + boulders * 0.9 {
                        g = Ground::Boulders;
                    }
                    let ore = f((46.0, 20.0), 6.0).max(f((12.0, 28.0), 3.5));
                    if g == Ground::Soil && ore > 0.0 && vnoise(p.0 * 0.5, p.1 * 0.5, seed + 31) < 0.15 + ore * 0.85 {
                        g = Ground::Ore;
                    }
                    let td = dist(p, (throat.0 as f32 + 0.5, throat.1 as f32 + 0.5));
                    let lumen_near = if (4.0..9.5).contains(&td) { 1.0 } else { 0.0 };
                    let lum2 = f((49.0, 31.0), 3.5).max(f((10.0, 52.0), 3.0));
                    if g == Ground::Soil && (lumen_near > 0.0 && vnoise(p.0 * 0.6, p.1 * 0.6, seed + 41) > 0.55 || lum2 > 0.0 && vnoise(p.0 * 0.6, p.1 * 0.6, seed + 43) < 0.1 + lum2 * 0.9) {
                        g = Ground::Lumen;
                    }
                    // Old streets: broken walls around the Hearth.
                    let hd = dist(p, hc);
                    if g == Ground::Soil && (3.5..13.0).contains(&hd) && hash2(tx as i32, tz as i32, seed + 51) < 0.15 {
                        g = Ground::Ruin;
                    }
                }
                ground[idx(tx, tz)] = g;
            }
        }
        // The Throat and its collar.
        for tz in 0..H {
            for tx in 0..W {
                let d = dist((tx as f32 + 0.5, tz as f32 + 0.5), (throat.0 as f32 + 0.5, throat.1 as f32 + 0.5));
                if d < 2.7 {
                    ground[idx(tx, tz)] = Ground::Throat;
                } else if d < 3.7 && matches!(ground[idx(tx, tz)], Ground::Rock | Ground::Forest | Ground::Boulders | Ground::Ore) {
                    ground[idx(tx, tz)] = Ground::Soil;
                }
            }
        }
        // Clear the Hearth yard and a lane south and west.
        for tz in 0..H {
            for tx in 0..W {
                let d = dist((tx as f32 + 0.5, tz as f32 + 0.5), hc);
                if d < 4.2 {
                    ground[idx(tx, tz)] = Ground::Soil;
                }
            }
        }
        // Fissures: cracks in the dark ring where the Hushes come up.
        let fissures: Vec<(usize, usize)> = vec![(8, 12), (7, 50), (30, 59), (46, 58), (49, 8), (5, 31)];
        for &(fx, fz) in &fissures {
            for dz in -1i32..=1 {
                for dx in -1i32..=1 {
                    let (x, z) = ((fx as i32 + dx) as usize, (fz as i32 + dz) as usize);
                    if dx == 0 && dz == 0 {
                        ground[idx(x, z)] = Ground::Fissure;
                    } else if matches!(ground[idx(x, z)], Ground::Rock | Ground::Water) {
                        ground[idx(x, z)] = Ground::Soil;
                    }
                }
            }
        }
        // Every fissure must have a way down to the Hearth, or its Hush stand there forever.
        let hearth_c = (hearth.0 + 1, hearth.1 + 1);
        for &(fx, fz) in &fissures {
            if !reaches(&ground, (fx, fz), hearth_c) {
                let (mut x, mut z) = (fx as i32, fz as i32);
                while (x, z) != (hearth_c.0 as i32, hearth_c.1 as i32) {
                    if (x - hearth_c.0 as i32).abs() >= (z - hearth_c.1 as i32).abs() {
                        x += (hearth_c.0 as i32 - x).signum();
                    } else {
                        z += (hearth_c.1 as i32 - z).signum();
                    }
                    let i = idx(x as usize, z as usize);
                    if matches!(ground[i], Ground::Rock | Ground::Water | Ground::Boulders) {
                        ground[i] = Ground::Soil;
                    }
                    if reaches(&ground, (fx, fz), hearth_c) {
                        break;
                    }
                }
            }
        }
        // Landmarks; each stands in a cleared pad so it is never buried.
        let landmarks = vec![
            Landmark { kind: LandmarkKind::CompanyOffice, tx: 21, tz: 38 },
            Landmark { kind: LandmarkKind::PellowHouse, tx: 37, tz: 47 },
            Landmark { kind: LandmarkKind::ChapelRuin, tx: 41, tz: 36 },
            Landmark { kind: LandmarkKind::OldMast, tx: 44, tz: 29 },
            Landmark { kind: LandmarkKind::CageHead, tx: 32, tz: 14 },
            Landmark { kind: LandmarkKind::RailTunnel, tx: 31, tz: 56 },
            Landmark { kind: LandmarkKind::SchoolBell, tx: 26, tz: 49 },
            Landmark { kind: LandmarkKind::Gallows, tx: 22, tz: 21 },
            Landmark { kind: LandmarkKind::Shrine, tx: 38, tz: 25 },
            Landmark { kind: LandmarkKind::Cemetery, tx: 48, tz: 40 },
        ];
        for l in &landmarks {
            for dz in -1i32..=1 {
                for dx in -1i32..=1 {
                    let (x, z) = ((l.tx as i32 + dx) as usize, (l.tz as i32 + dz) as usize);
                    ground[idx(x, z)] = if dx == 0 && dz == 0 { Ground::Ruin } else { Ground::Soil };
                }
            }
        }
        for i in 0..W * H {
            amount[i] = match ground[i] {
                Ground::Forest => 90.0,
                Ground::Boulders => 120.0,
                Ground::Ore => 360.0,
                Ground::Lumen => 260.0,
                Ground::Ruin => 1.0,
                _ => 0.0,
            };
        }
        let mut m = Map { ground, amount, height: vec![0.0; (W + 1) * (H + 1)], fissures, landmarks, hearth, throat };
        m.build_heights();
        m
    }

    fn build_heights(&mut self) {
        let hc = (self.hearth.0 as f32 + 1.5, self.hearth.1 as f32 + 1.5);
        let seed = 3u32;
        for cz in 0..=H {
            for cx in 0..=W {
                // Rock density around the corner lifts the cliffs.
                let mut rock = 0.0;
                let mut water = 0.0;
                let mut pit = 0.0;
                let mut n = 0.0;
                for dz in -1i32..=0 {
                    for dx in -1i32..=0 {
                        let (x, z) = (cx as i32 + dx, cz as i32 + dz);
                        if x < 0 || z < 0 || x >= W as i32 || z >= H as i32 {
                            rock += 1.0;
                            n += 1.0;
                            continue;
                        }
                        match self.ground[idx(x as usize, z as usize)] {
                            Ground::Rock => rock += 1.0,
                            Ground::Water => water += 1.0,
                            Ground::Throat => pit += 1.0,
                            _ => {}
                        }
                        n += 1.0;
                    }
                }
                let (rock, water, pit) = (rock / n, water / n, pit / n);
                let p = (cx as f32, cz as f32);
                let rough = vnoise(p.0 * 0.35, p.1 * 0.35, seed);
                let gentle = (vnoise(p.0 * 0.08, p.1 * 0.08, seed + 9) - 0.5) * 0.9;
                let flat = ((dist(p, hc) - 8.0) / 10.0).clamp(0.0, 1.0);
                let h = gentle * flat + rock * (3.0 + 5.0 * rough) - water * 0.45 - pit * 3.5;
                self.height[cz * (W + 1) + cx] = h;
            }
        }
    }

    pub fn in_bounds(&self, tx: i32, tz: i32) -> bool {
        tx >= 0 && tz >= 0 && (tx as usize) < W && (tz as usize) < H
    }

    pub fn at(&self, tx: usize, tz: usize) -> Ground {
        self.ground[idx(tx, tz)]
    }

    pub fn get(&self, tx: i32, tz: i32) -> Option<Ground> {
        self.in_bounds(tx, tz).then(|| self.ground[idx(tx as usize, tz as usize)])
    }

    pub fn passable(&self, tx: i32, tz: i32) -> bool {
        self.get(tx, tz).map_or(false, Ground::passable)
    }

    pub fn corner(&self, cx: usize, cz: usize) -> f32 {
        self.height[cz.min(H) * (W + 1) + cx.min(W)]
    }

    /// Ground height at world (x, z), bilinear over the tile corners.
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        let (fx, fz) = ((x / TILE).clamp(0.0, W as f32 - 0.001), (z / TILE).clamp(0.0, H as f32 - 0.001));
        let (cx, cz) = (fx.floor() as usize, fz.floor() as usize);
        let (u, v) = (fx - cx as f32, fz - cz as f32);
        let a = self.corner(cx, cz);
        let b = self.corner(cx + 1, cz);
        let c = self.corner(cx, cz + 1);
        let d = self.corner(cx + 1, cz + 1);
        (a + (b - a) * u) + ((c + (d - c) * u) - (a + (b - a) * u)) * v
    }

    /// Base height of a whole tile (what buildings stand on).
    pub fn tile_height(&self, tx: usize, tz: usize) -> f32 {
        (self.corner(tx, tz) + self.corner(tx + 1, tz) + self.corner(tx, tz + 1) + self.corner(tx + 1, tz + 1)) * 0.25
    }

    pub fn tile_center(tx: i32, tz: i32) -> Vec2 {
        Vec2::new((tx as f32 + 0.5) * TILE, (tz as f32 + 0.5) * TILE)
    }

    pub fn world_pos(&self, tx: f32, tz: f32) -> Vec3 {
        let (x, z) = (tx * TILE, tz * TILE);
        Vec3::new(x, self.height_at(x, z), z)
    }

    pub fn landmark_at(&self, tx: usize, tz: usize) -> Option<usize> {
        self.landmarks.iter().position(|l| l.tx == tx && l.tz == tz)
    }

    /// Distance from the nearest tile of `g` within `r` tiles, as a count of such tiles.
    pub fn count_near(&self, tx: i32, tz: i32, r: i32, g: Ground) -> u32 {
        let mut n = 0;
        for dz in -r..=r {
            for dx in -r..=r {
                if dx * dx + dz * dz <= r * r && self.get(tx + dx, tz + dz) == Some(g) {
                    n += 1;
                }
            }
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    fn flood(m: &Map, from: (usize, usize)) -> Vec<bool> {
        let mut seen = vec![false; W * H];
        let mut q = VecDeque::new();
        seen[idx(from.0, from.1)] = true;
        q.push_back(from);
        while let Some((x, z)) = q.pop_front() {
            for (dx, dz) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (nx, nz) = (x as i32 + dx, z as i32 + dz);
                if m.in_bounds(nx, nz) && !seen[idx(nx as usize, nz as usize)] && (m.passable(nx, nz) || m.get(nx, nz) == Some(Ground::Boulders)) {
                    seen[idx(nx as usize, nz as usize)] = true;
                    q.push_back((nx as usize, nz as usize));
                }
            }
        }
        seen
    }

    #[test]
    fn generation_is_deterministic() {
        let a = Map::generate();
        let b = Map::generate();
        assert_eq!(a.ground, b.ground);
        assert_eq!(a.height, b.height);
    }

    #[test]
    fn features_exist_in_useful_amounts() {
        let m = Map::generate();
        let count = |g: Ground| m.ground.iter().filter(|&&x| x == g).count();
        assert!(count(Ground::Forest) > 120, "forest {}", count(Ground::Forest));
        assert!(count(Ground::Boulders) > 50, "boulders {}", count(Ground::Boulders));
        assert!(count(Ground::Ore) > 20, "ore {}", count(Ground::Ore));
        assert!(count(Ground::Lumen) > 20, "lumen {}", count(Ground::Lumen));
        assert!(count(Ground::Ruin) > 25, "ruin {}", count(Ground::Ruin));
        assert!(count(Ground::Throat) >= 15);
        assert!(count(Ground::Soil) > 1200);
    }

    #[test]
    fn everything_important_is_reachable_from_the_hearth() {
        let m = Map::generate();
        let seen = flood(&m, (m.hearth.0 + 1, m.hearth.1 + 1));
        for &(x, z) in &m.fissures {
            assert!(seen[idx(x, z)], "fissure {x},{z} unreachable");
        }
        for l in &m.landmarks {
            assert!(seen[idx(l.tx, l.tz)], "{:?} unreachable", l.kind);
        }
        for tz in 0..H {
            for tx in 0..W {
                if matches!(m.at(tx, tz), Ground::Forest | Ground::Ore | Ground::Lumen) {
                    // Resources may sit behind the river; most must be reachable.
                }
            }
        }
        let reach = |g: Ground| m.ground.iter().enumerate().filter(|(i, &x)| x == g && seen[*i]).count();
        let total = |g: Ground| m.ground.iter().filter(|&&x| x == g).count();
        for g in [Ground::Forest, Ground::Ore, Ground::Lumen, Ground::Boulders] {
            assert!(reach(g) * 10 >= total(g) * 8, "{g:?}: {} of {}", reach(g), total(g));
        }
    }

    #[test]
    fn the_hearth_yard_is_clear_and_flat_ish() {
        let m = Map::generate();
        for dz in 0..3 {
            for dx in 0..3 {
                assert_eq!(m.at(m.hearth.0 + dx, m.hearth.1 + dz), Ground::Soil);
            }
        }
        let h0 = m.tile_height(m.hearth.0, m.hearth.1);
        let h1 = m.tile_height(m.hearth.0 + 2, m.hearth.1 + 2);
        assert!((h0 - h1).abs() < 0.1);
    }

    #[test]
    fn height_is_continuous() {
        let m = Map::generate();
        let a = m.height_at(40.0, 40.0);
        let b = m.height_at(40.01, 40.01);
        assert!((a - b).abs() < 0.05);
    }
}

#[cfg(test)]
mod dump {
    use super::*;
    #[test]
    #[ignore]
    fn ascii() {
        let m = Map::generate();
        for z in 0..H {
            let mut s = String::new();
            for x in 0..W {
                let c = if m.landmark_at(x, z).is_some() { 'L' } else if (x, z) == m.hearth { 'H' } else { match m.at(x, z) {
                    Ground::Soil => '.', Ground::Rock => '#', Ground::Water => '~', Ground::Forest => 'T', Ground::Boulders => 'o', Ground::Ore => 'i', Ground::Lumen => '*', Ground::Ruin => 'r', Ground::Fissure => 'X', Ground::Throat => 'O' } };
                s.push(c);
            }
            println!("{s}");
        }
    }
}


/// Flood fill over passable ground.
fn reaches(ground: &[Ground], from: (usize, usize), to: (usize, usize)) -> bool {
    let mut seen = vec![false; W * H];
    let mut stack = vec![from];
    seen[idx(from.0, from.1)] = true;
    while let Some((x, z)) = stack.pop() {
        if (x, z) == to {
            return true;
        }
        for (dx, dz) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
            let (nx, nz) = (x as i32 + dx, z as i32 + dz);
            if nx < 0 || nz < 0 || nx >= W as i32 || nz >= H as i32 {
                continue;
            }
            let i = idx(nx as usize, nz as usize);
            if !seen[i] && (ground[i].passable() || ground[i] == Ground::Fissure) {
                seen[i] = true;
                stack.push((nx as usize, nz as usize));
            }
        }
    }
    false
}
