//! The ground of a dream as one soft mesh: the floor cells are blurred into a field,
//! cut at a wobbly contour (marching squares) and given a gentle roll, so islands
//! have curved, uneven edges instead of tile steps. Collision still uses the cells.

use crate::dream::{Cell, Grid, CELL};
#[cfg(test)]
use crate::dream::Dream;
use dust_engine::mesh::{MeshData, Vertex};
use std::collections::HashMap;

/// Samples per cell side.
const SUB: usize = 2;
/// How thick the islands look at their edges.
const SKIRT: f32 = 1.1;

pub struct Field {
    w: usize,
    h: usize,
    occ: Vec<f32>,
    seed: f32,
    /// How much the edge wanders and the ground rolls.
    wobble: f32,
    roll: f32,
}

impl Field {
    pub fn new(g: &Grid, seed: u64, wobble: f32, roll: f32) -> Field {
        let occ = g.cells.iter().map(|c| if *c == Cell::Floor { 1.0 } else { 0.0 }).collect();
        Field { w: g.w, h: g.h, occ, seed: (seed % 1000) as f32 * 0.37, wobble, roll }
    }
    fn cell(&self, x: i32, z: i32) -> f32 {
        if x < 0 || z < 0 || x >= self.w as i32 || z >= self.h as i32 {
            0.0
        } else {
            self.occ[z as usize * self.w + x as usize]
        }
    }
    /// The blurred floor value at a world point, with a wandering edge.
    pub fn value(&self, x: f32, z: f32) -> f32 {
        let (u, v) = (x / CELL - 0.5, z / CELL - 0.5);
        let (i, j) = (u.floor() as i32, v.floor() as i32);
        let (fu, fv) = (u - i as f32, v - j as f32);
        let s = |t: f32| t * t * (3.0 - 2.0 * t);
        let (a, b) = (s(fu), s(fv));
        let v0 = self.cell(i, j) * (1.0 - a) + self.cell(i + 1, j) * a;
        let v1 = self.cell(i, j + 1) * (1.0 - a) + self.cell(i + 1, j + 1) * a;
        let base = v0 * (1.0 - b) + v1 * b;
        let k = self.seed;
        let n = (x * 0.73 + k).sin() * (z * 0.61 - k).cos() * 0.5 + (x * 1.9 - z * 1.3 + k * 2.0).sin() * 0.3 + (z * 2.7 + x * 0.4).cos() * 0.2;
        base + n * self.wobble
    }
    /// Gentle hills, flat near the edges.
    pub fn height(&self, x: f32, z: f32, inside: f32) -> f32 {
        let k = self.seed;
        let r = (x * 0.21 + k).sin() * (z * 0.17 + k * 0.5).sin() + 0.5 * (x * 0.43 - z * 0.37).sin();
        r * self.roll * inside.clamp(0.0, 1.0)
    }
}

const THR: f32 = 0.38;

pub fn build(g: &Grid, seed: u64, wobble: f32, roll: f32) -> MeshData {
    let f = Field::new(g, seed, wobble, roll);
    let s = CELL / SUB as f32;
    let nx = g.w * SUB;
    let nz = g.h * SUB;
    // Sample values on the lattice.
    let mut val = vec![0.0f32; (nx + 1) * (nz + 1)];
    for j in 0..=nz {
        for i in 0..=nx {
            val[j * (nx + 1) + i] = f.value(i as f32 * s, j as f32 * s) - THR;
        }
    }
    let at = |i: usize, j: usize| val[j * (nx + 1) + i];
    let mut verts: Vec<Vertex> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let mut corner: HashMap<usize, u32> = HashMap::new();
    let mut edge: HashMap<usize, u32> = HashMap::new();
    let vertex = |x: f32, z: f32, inside: f32, verts: &mut Vec<Vertex>| -> u32 {
        let y = f.height(x, z, inside * 3.0);
        let e = 0.15;
        let dx = f.height(x + e, z, inside * 3.0) - f.height(x - e, z, inside * 3.0);
        let dz = f.height(x, z + e, inside * 3.0) - f.height(x, z - e, inside * 3.0);
        let n = dust_engine::glam::Vec3::new(-dx / (2.0 * e), 1.0, -dz / (2.0 * e)).normalize();
        verts.push(Vertex { position: [x, y, z], normal: n.to_array(), uv: [x * 0.25, z * 0.25], color: [0.0; 3] });
        (verts.len() - 1) as u32
    };
    let mut skirts: Vec<([f32; 3], [f32; 3])> = Vec::new();
    for j in 0..nz {
        for i in 0..nx {
            let c = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let v = [at(c[0].0, c[0].1), at(c[1].0, c[1].1), at(c[2].0, c[2].1), at(c[3].0, c[3].1)];
            if v.iter().all(|x| *x <= 0.0) {
                continue;
            }
            // Edges: (corner a, corner b, id).
            let eid = |a: (usize, usize), b: (usize, usize)| -> usize {
                if a.1 == b.1 {
                    2 * (a.1 * (nx + 1) + a.0.min(b.0))
                } else {
                    2 * (a.1.min(b.1) * (nx + 1) + a.0) + 1
                }
            };
            let mut poly: Vec<u32> = Vec::new();
            let mut cross: Vec<u32> = Vec::new();
            for k in 0..4 {
                let (ca, cb) = (c[k], c[(k + 1) % 4]);
                let (va, vb) = (v[k], v[(k + 1) % 4]);
                if va > 0.0 {
                    let key = ca.1 * (nx + 1) + ca.0;
                    let id = *corner.entry(key).or_insert_with(|| vertex(ca.0 as f32 * s, ca.1 as f32 * s, va, &mut verts));
                    poly.push(id);
                }
                if (va > 0.0) != (vb > 0.0) {
                    let key = eid(ca, cb);
                    let t = va / (va - vb);
                    let x = (ca.0 as f32 + (cb.0 as f32 - ca.0 as f32) * t) * s;
                    let z = (ca.1 as f32 + (cb.1 as f32 - ca.1 as f32) * t) * s;
                    let id = *edge.entry(key).or_insert_with(|| vertex(x, z, 0.0, &mut verts));
                    poly.push(id);
                    cross.push(id);
                }
            }
            for k in 1..poly.len().saturating_sub(1) {
                let (a, b, cc) = (poly[0], poly[k], poly[k + 1]);
                let pa = verts[a as usize].position;
                let pb = verts[b as usize].position;
                let pc = verts[cc as usize].position;
                // Face up: (b - a) x (c - a) must point to +y.
                let ny = (pb[2] - pa[2]) * (pc[0] - pa[0]) - (pb[0] - pa[0]) * (pc[2] - pa[2]);
                if ny >= 0.0 {
                    idx.extend([a, b, cc]);
                } else {
                    idx.extend([a, cc, b]);
                }
            }
            for pair in cross.chunks(2) {
                if pair.len() == 2 {
                    skirts.push((verts[pair[0] as usize].position, verts[pair[1] as usize].position));
                }
            }
        }
    }
    // The island's sides: a band down from every edge, seen from both sides.
    for (a, b) in skirts {
        let dir = [b[0] - a[0], b[2] - a[2]];
        let len = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt().max(1e-4);
        let n = [dir[1] / len, 0.0, -dir[0] / len];
        let base = verts.len() as u32;
        for (p, y) in [(a, a[1]), (b, b[1]), (b, -SKIRT), (a, -SKIRT)] {
            verts.push(Vertex { position: [p[0], y, p[2]], normal: n, uv: [p[0] * 0.25, y * 0.25], color: [0.0; 3] });
        }
        idx.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        idx.extend([base, base + 2, base + 1, base, base + 3, base + 2]);
    }
    MeshData { vertices: verts, indices: idx }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dream::{generate, Theme};

    #[test]
    fn every_floor_cell_is_mostly_covered() {
        let d = generate(Theme::Garden, 6, 3, false, false);
        let f = Field::new(&d.grid, d.seed, 0.18, 0.12);
        let mut miss = 0;
        let mut n = 0;
        for z in 0..d.grid.h {
            for x in 0..d.grid.w {
                if d.grid.cells[z * d.grid.w + x] == Cell::Floor {
                    n += 1;
                    let (cx, cz) = Dream::center((x, z));
                    if f.value(cx, cz) < THR {
                        miss += 1;
                    }
                }
            }
        }
        assert!(miss * 50 < n, "{miss} of {n} floor centres fall outside the ground");
        let m = build(&d.grid, d.seed, 0.18, 0.12);
        assert!(!m.indices.is_empty() && m.vertices.len() < 200_000, "{} vertices", m.vertices.len());
    }
}
