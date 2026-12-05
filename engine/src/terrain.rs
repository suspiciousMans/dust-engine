//! Heightmap terrain: a regular grid of heights with bilinear sampling and
//! chunked mesh generation at several levels of detail.
//!
//! Everything here is CPU-side and GL-free (it produces [`MeshData`]; upload
//! with `GpuMesh::upload`), so it is unit-tested headlessly. Characters and
//! props stay on the ground by calling [`Heightmap::height_at`]; no physics
//! collider is involved (a heightfield *is* the collider).
//!
//! Chunks are meshed with a vertex step of `1 << lod` and a short vertical
//! skirt around the border, which hides the cracks between neighbouring
//! chunks of different detail without any stitching logic.

use glam::{Vec2, Vec3};

use crate::mesh::{MeshData, Vertex};

/// A grid of `nx` x `nz` height samples, `cell` world units apart, whose
/// first sample sits at `origin` (world X/Z).
#[derive(Clone, Debug)]
pub struct Heightmap {
    nx: usize,
    nz: usize,
    cell: f32,
    origin: Vec2,
    heights: Vec<f32>,
}

impl Heightmap {
    /// Samples `f(world_x, world_z)` at every grid point.
    pub fn from_fn(
        nx: usize,
        nz: usize,
        cell: f32,
        origin: Vec2,
        f: impl Fn(f32, f32) -> f32,
    ) -> Self {
        assert!(nx >= 2 && nz >= 2, "heightmap needs at least 2x2 samples");
        assert!(cell > 0.0, "cell size must be positive");
        let mut heights = Vec::with_capacity(nx * nz);
        for iz in 0..nz {
            for ix in 0..nx {
                heights.push(f(origin.x + ix as f32 * cell, origin.y + iz as f32 * cell));
            }
        }
        Self { nx, nz, cell, origin, heights }
    }

    /// Wraps existing row-major (`z * nx + x`) heights.
    pub fn from_heights(nx: usize, nz: usize, cell: f32, origin: Vec2, heights: Vec<f32>) -> Self {
        assert!(nx >= 2 && nz >= 2, "heightmap needs at least 2x2 samples");
        assert_eq!(heights.len(), nx * nz, "heights length must be nx * nz");
        Self { nx, nz, cell, origin, heights }
    }

    pub fn samples(&self) -> (usize, usize) {
        (self.nx, self.nz)
    }

    pub fn cell_size(&self) -> f32 {
        self.cell
    }

    /// World-space X/Z extent: `(min, max)`.
    pub fn bounds_xz(&self) -> (Vec2, Vec2) {
        (
            self.origin,
            self.origin + Vec2::new((self.nx - 1) as f32, (self.nz - 1) as f32) * self.cell,
        )
    }

    /// Raw sample, clamped to the grid.
    pub fn sample(&self, ix: usize, iz: usize) -> f32 {
        self.heights[iz.min(self.nz - 1) * self.nx + ix.min(self.nx - 1)]
    }

    /// Bilinear height at a world X/Z. Outside the grid the nearest edge
    /// height is returned, so a character that walks off the map stays put
    /// at ground level instead of falling.
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        let gx = ((x - self.origin.x) / self.cell).clamp(0.0, (self.nx - 1) as f32);
        let gz = ((z - self.origin.y) / self.cell).clamp(0.0, (self.nz - 1) as f32);
        let (ix, iz) = (gx.floor() as usize, gz.floor() as usize);
        let (fx, fz) = (gx - ix as f32, gz - iz as f32);
        let h00 = self.sample(ix, iz);
        let h10 = self.sample(ix + 1, iz);
        let h01 = self.sample(ix, iz + 1);
        let h11 = self.sample(ix + 1, iz + 1);
        let a = h00 + (h10 - h00) * fx;
        let b = h01 + (h11 - h01) * fx;
        a + (b - a) * fz
    }

    /// Surface normal from central differences of [`Self::height_at`].
    pub fn normal_at(&self, x: f32, z: f32) -> Vec3 {
        let e = self.cell;
        let dx = self.height_at(x + e, z) - self.height_at(x - e, z);
        let dz = self.height_at(x, z + e) - self.height_at(x, z - e);
        Vec3::new(-dx, 2.0 * e, -dz).normalize()
    }

    /// Slope in degrees (0 = flat, 90 = vertical).
    pub fn slope_deg(&self, x: f32, z: f32) -> f32 {
        self.normal_at(x, z).y.clamp(-1.0, 1.0).acos().to_degrees()
    }

    /// Meshes the block of cells `[cx0, cx1) x [cz0, cz1)` (cell indices)
    /// taking every `step`th sample, plus a skirt of `skirt` world units
    /// dropping below the border. `uv_scale` is world units per texture tile.
    pub fn build_mesh(
        &self,
        cx0: usize,
        cz0: usize,
        cx1: usize,
        cz1: usize,
        step: usize,
        skirt: f32,
        uv_scale: f32,
    ) -> MeshData {
        let step = step.max(1);
        let cx1 = cx1.min(self.nx - 1);
        let cz1 = cz1.min(self.nz - 1);
        let mut mesh = MeshData::default();
        if cx1 <= cx0 || cz1 <= cz0 {
            return mesh;
        }
        // Sample columns/rows, always ending exactly on the block edge.
        let axis = |a: usize, b: usize| -> Vec<usize> {
            let mut v: Vec<usize> = (a..b).step_by(step).collect();
            v.push(b);
            v
        };
        let xs = axis(cx0, cx1);
        let zs = axis(cz0, cz1);
        let vertex = |ix: usize, iz: usize, drop: f32| -> Vertex {
            let x = self.origin.x + ix as f32 * self.cell;
            let z = self.origin.y + iz as f32 * self.cell;
            let n = self.normal_at(x, z);
            Vertex {
                position: [x, self.sample(ix, iz) - drop, z],
                normal: n.to_array(),
                uv: [x / uv_scale, z / uv_scale],
                color: [0.0; 3],
            }
        };
        let (w, d) = (xs.len(), zs.len());
        for &iz in &zs {
            for &ix in &xs {
                mesh.vertices.push(vertex(ix, iz, 0.0));
            }
        }
        for j in 0..d - 1 {
            for i in 0..w - 1 {
                let a = (j * w + i) as u32;
                let (b, c, e) = (a + 1, a + w as u32, a + w as u32 + 1);
                // CCW seen from above (+Y).
                mesh.indices.extend_from_slice(&[a, c, b, b, c, e]);
            }
        }
        if skirt > 0.0 {
            // Four border strips: (vertex ids along the edge, outward flip).
            let mut edges: Vec<(Vec<u32>, bool)> = Vec::new();
            edges.push(((0..w).map(|i| i as u32).collect(), false)); // -Z edge
            edges.push(((0..w).map(|i| ((d - 1) * w + i) as u32).collect(), true)); // +Z
            edges.push(((0..d).map(|j| (j * w) as u32).collect(), true)); // -X
            edges.push(((0..d).map(|j| (j * w + w - 1) as u32).collect(), false)); // +X
            for (ids, flip) in edges {
                let base = mesh.vertices.len() as u32;
                for &id in &ids {
                    let mut v = mesh.vertices[id as usize];
                    v.position[1] -= skirt;
                    mesh.vertices.push(v);
                }
                for k in 0..ids.len() - 1 {
                    let (t0, t1) = (ids[k], ids[k + 1]);
                    let (b0, b1) = (base + k as u32, base + k as u32 + 1);
                    if flip {
                        mesh.indices.extend_from_slice(&[t0, t1, b0, t1, b1, b0]);
                    } else {
                        mesh.indices.extend_from_slice(&[t0, b0, t1, t1, b0, b1]);
                    }
                }
            }
        }
        mesh
    }
}

/// Splits a [`Heightmap`] into square chunks of `chunk_cells` cells and picks
/// a detail level per chunk from its distance to the camera.
#[derive(Clone, Debug)]
pub struct TerrainChunks {
    pub chunk_cells: usize,
    pub chunks_x: usize,
    pub chunks_z: usize,
    /// Distances (world units) at which detail drops one level: a chunk
    /// closer than `lod_distances[0]` uses LOD 0, and so on.
    pub lod_distances: Vec<f32>,
    pub skirt: f32,
    pub uv_scale: f32,
}

impl TerrainChunks {
    pub fn new(map: &Heightmap, chunk_cells: usize, lod_distances: Vec<f32>) -> Self {
        let (nx, nz) = map.samples();
        Self {
            chunk_cells,
            chunks_x: (nx - 1).div_ceil(chunk_cells),
            chunks_z: (nz - 1).div_ceil(chunk_cells),
            lod_distances,
            skirt: 2.0,
            uv_scale: 8.0,
        }
    }

    pub fn max_lod(&self) -> usize {
        self.lod_distances.len()
    }

    /// World-space centre (X/Z) of chunk `(cx, cz)`.
    pub fn chunk_center(&self, map: &Heightmap, cx: usize, cz: usize) -> Vec2 {
        let (lo, _) = map.bounds_xz();
        let size = self.chunk_cells as f32 * map.cell_size();
        lo + Vec2::new((cx as f32 + 0.5) * size, (cz as f32 + 0.5) * size)
    }

    /// Detail level for a chunk seen from `eye` (0 = finest).
    pub fn lod_for(&self, map: &Heightmap, cx: usize, cz: usize, eye: Vec3) -> usize {
        let c = self.chunk_center(map, cx, cz);
        let d = Vec2::new(eye.x, eye.z).distance(c);
        crate::lod::select_level(d, &self.lod_distances)
    }

    /// Builds the mesh of chunk `(cx, cz)` at `lod` (clamped to the chunk's
    /// size so a coarse level never has fewer than one cell).
    pub fn build_chunk(&self, map: &Heightmap, cx: usize, cz: usize, lod: usize) -> MeshData {
        let step = (1usize << lod).min(self.chunk_cells.max(1));
        map.build_mesh(
            cx * self.chunk_cells,
            cz * self.chunk_cells,
            (cx + 1) * self.chunk_cells,
            (cz + 1) * self.chunk_cells,
            step,
            self.skirt,
            self.uv_scale,
        )
    }
}

/// Deterministic hash of an integer lattice point to `[0, 1)`.
fn lattice(ix: i32, iz: i32, seed: u32) -> f32 {
    let mut h = (ix as u32).wrapping_mul(0x9E37_79B1)
        ^ (iz as u32).wrapping_mul(0x85EB_CA77)
        ^ seed.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h & 0x00FF_FFFF) as f32 / 16_777_216.0
}

/// Smooth value noise in `[0, 1)`.
pub fn value_noise(x: f32, z: f32, seed: u32) -> f32 {
    let (ix, iz) = (x.floor(), z.floor());
    let (fx, fz) = (x - ix, z - iz);
    let (ix, iz) = (ix as i32, iz as i32);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (u, v) = (s(fx), s(fz));
    let a = lattice(ix, iz, seed);
    let b = lattice(ix + 1, iz, seed);
    let c = lattice(ix, iz + 1, seed);
    let d = lattice(ix + 1, iz + 1, seed);
    let top = a + (b - a) * u;
    let bot = c + (d - c) * u;
    top + (bot - top) * v
}

/// Fractal noise: `octaves` layers of [`value_noise`], normalised to `[0, 1)`.
pub fn fbm(x: f32, z: f32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut freq, mut norm) = (0.0, 1.0, 1.0, 0.0);
    for o in 0..octaves.max(1) {
        sum += amp * value_noise(x * freq, z * freq, seed.wrapping_add(o * 101));
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / norm
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slope_map() -> Heightmap {
        // h = 2x + z over a 5x5 grid of 1-unit cells.
        Heightmap::from_fn(5, 5, 1.0, Vec2::ZERO, |x, z| 2.0 * x + z)
    }

    #[test]
    fn bilinear_reproduces_planes_between_samples() {
        let m = slope_map();
        assert!((m.height_at(1.5, 2.25) - (3.0 + 2.25)).abs() < 1e-5);
        assert!((m.height_at(0.0, 0.0)).abs() < 1e-6);
    }

    #[test]
    fn outside_grid_clamps_to_edge() {
        let m = slope_map();
        assert_eq!(m.height_at(-50.0, -50.0), m.height_at(0.0, 0.0));
        assert_eq!(m.height_at(99.0, 99.0), m.height_at(4.0, 4.0));
    }

    #[test]
    fn flat_ground_has_up_normal_and_zero_slope() {
        let m = Heightmap::from_fn(4, 4, 2.0, Vec2::ZERO, |_, _| 3.0);
        let n = m.normal_at(3.0, 3.0);
        assert!((n - Vec3::Y).length() < 1e-5);
        assert!(m.slope_deg(3.0, 3.0) < 1e-3);
    }

    #[test]
    fn steep_ramp_reports_slope() {
        let m = Heightmap::from_fn(8, 8, 1.0, Vec2::ZERO, |x, _| x); // 45 degrees
        assert!((m.slope_deg(3.0, 3.0) - 45.0).abs() < 0.5);
    }

    #[test]
    fn mesh_counts_match_grid() {
        let m = slope_map();
        let mesh = m.build_mesh(0, 0, 4, 4, 1, 0.0, 1.0);
        assert_eq!(mesh.vertices.len(), 25);
        assert_eq!(mesh.indices.len(), 4 * 4 * 6);
        assert!(mesh.indices.iter().all(|&i| (i as usize) < mesh.vertices.len()));
    }

    #[test]
    fn mesh_faces_up() {
        let m = Heightmap::from_fn(3, 3, 1.0, Vec2::ZERO, |_, _| 0.0);
        let mesh = m.build_mesh(0, 0, 2, 2, 1, 0.0, 1.0);
        for tri in mesh.indices.chunks(3) {
            let p = |i: u32| Vec3::from(mesh.vertices[i as usize].position);
            let n = (p(tri[1]) - p(tri[0])).cross(p(tri[2]) - p(tri[0]));
            assert!(n.y > 0.0, "triangle winding must face +Y");
        }
    }

    #[test]
    fn coarser_lod_has_fewer_triangles_and_same_bounds() {
        let m = Heightmap::from_fn(33, 33, 1.0, Vec2::ZERO, |x, z| (x * 0.3).sin() + z * 0.1);
        let fine = m.build_mesh(0, 0, 32, 32, 1, 1.0, 1.0);
        let coarse = m.build_mesh(0, 0, 32, 32, 4, 1.0, 1.0);
        assert!(coarse.indices.len() < fine.indices.len() / 4);
        let max_x = |mm: &MeshData| mm.vertices.iter().map(|v| v.position[0]).fold(f32::MIN, f32::max);
        assert_eq!(max_x(&fine), max_x(&coarse));
    }

    #[test]
    fn skirt_adds_geometry_below_the_surface() {
        let m = Heightmap::from_fn(5, 5, 1.0, Vec2::ZERO, |_, _| 10.0);
        let plain = m.build_mesh(0, 0, 4, 4, 1, 0.0, 1.0);
        let skirted = m.build_mesh(0, 0, 4, 4, 1, 3.0, 1.0);
        assert!(skirted.vertices.len() > plain.vertices.len());
        let min_y = skirted.vertices.iter().map(|v| v.position[1]).fold(f32::MAX, f32::min);
        assert!((min_y - 7.0).abs() < 1e-5);
    }

    #[test]
    fn chunks_cover_map_and_pick_lod_by_distance() {
        let m = Heightmap::from_fn(65, 65, 1.0, Vec2::ZERO, |_, _| 0.0);
        let c = TerrainChunks::new(&m, 16, vec![20.0, 50.0]);
        assert_eq!((c.chunks_x, c.chunks_z), (4, 4));
        let eye = Vec3::new(8.0, 5.0, 8.0);
        assert_eq!(c.lod_for(&m, 0, 0, eye), 0);
        assert_eq!(c.lod_for(&m, 3, 3, eye), 2);
        let near = c.build_chunk(&m, 0, 0, 0);
        let far = c.build_chunk(&m, 0, 0, 2);
        assert!(far.indices.len() < near.indices.len());
    }

    #[test]
    fn noise_is_deterministic_and_bounded() {
        for i in 0..200 {
            let (x, z) = (i as f32 * 0.37, i as f32 * 0.91);
            let a = fbm(x, z, 4, 7);
            assert_eq!(a, fbm(x, z, 4, 7));
            assert!((0.0..1.0).contains(&a));
        }
        assert_ne!(fbm(1.3, 2.7, 4, 1), fbm(1.3, 2.7, 4, 2));
    }
}
