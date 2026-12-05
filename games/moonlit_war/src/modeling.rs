//! A small procedural modelling kit: smooth lathes, lofted tubes, faceted
//! blobs and rounded boxes, all built into one `MeshData` with per-vertex
//! colour. Everything is deterministic, windowless and unit-tested, so the
//! models can be iterated on without a GPU.

use std::collections::HashMap;
use std::rc::Rc;

use dust_engine::glam::{Mat3, Mat4, Quat, Vec2, Vec3};
use dust_engine::mesh::{MeshData, Vertex};

/// Raw geometry before it is committed: positions carry a smoothing group, so
/// caps and side walls never share normals.
#[derive(Default)]
struct Soup {
    pos: Vec<Vec3>,
    group: Vec<u32>,
    tris: Vec<[u32; 3]>,
}

impl Soup {
    fn v(&mut self, p: Vec3, group: u32) -> u32 {
        self.pos.push(p);
        self.group.push(group);
        (self.pos.len() - 1) as u32
    }
    fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.tris.push([a, b, c]);
    }
    /// Signed volume; positive when the winding faces outward.
    fn volume(&self) -> f32 {
        self.tris
            .iter()
            .map(|t| {
                let (a, b, c) = (self.pos[t[0] as usize], self.pos[t[1] as usize], self.pos[t[2] as usize]);
                a.dot(b.cross(c)) / 6.0
            })
            .sum()
    }
    fn flip(&mut self) {
        for t in &mut self.tris {
            t.swap(1, 2);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Orient {
    /// Closed surface: flip the winding if it faces inward.
    Auto,
    /// Open sheet: use the winding as built.
    AsIs,
}

type Paint = Rc<dyn Fn(Vec3) -> [f32; 3]>;

pub struct Builder {
    pub verts: Vec<Vertex>,
    pub idx: Vec<u32>,
    xf: Mat4,
    col: [f32; 3],
    paint: Option<Paint>,
    flat: bool,
}

fn key(p: Vec3, g: u32) -> (i32, i32, i32, u32) {
    let q = 2000.0;
    ((p.x * q).round() as i32, (p.y * q).round() as i32, (p.z * q).round() as i32, g)
}

impl Builder {
    pub fn new() -> Self {
        Self { verts: Vec::new(), idx: Vec::new(), xf: Mat4::IDENTITY, col: [0.5, 0.5, 0.5], paint: None, flat: false }
    }

    /// Faceted (per-triangle) shading for what is built next.
    pub fn flat(&mut self, on: bool) -> &mut Self {
        self.flat = on;
        self
    }

    pub fn color(&mut self, c: [f32; 3]) -> &mut Self {
        self.col = c;
        self.paint = None;
        self
    }

    /// Colour from the local-space position of each vertex.
    pub fn paint(&mut self, f: impl Fn(Vec3) -> [f32; 3] + 'static) -> &mut Self {
        self.paint = Some(Rc::new(f));
        self
    }

    /// Everything built inside is placed by `m`.
    pub fn at(&mut self, m: Mat4, f: impl FnOnce(&mut Builder)) -> &mut Self {
        let old = self.xf;
        self.xf = old * m;
        f(self);
        self.xf = old;
        self
    }

    pub fn finish(self) -> MeshData {
        MeshData { vertices: self.verts, indices: self.idx }
    }

    fn commit(&mut self, mut s: Soup, orient: Orient) {
        if orient == Orient::Auto && s.volume() < 0.0 {
            s.flip();
        }
        let nxf = Mat3::from_mat4(self.xf).inverse().transpose();
        let colour = |b: &Builder, p: Vec3| b.paint.as_ref().map(|f| f(p)).unwrap_or(b.col);
        if self.flat {
            for t in &s.tris {
                let (a, b, c) = (s.pos[t[0] as usize], s.pos[t[1] as usize], s.pos[t[2] as usize]);
                let n = (b - a).cross(c - a);
                if n.length_squared() < 1e-12 {
                    continue;
                }
                let n = (nxf * n.normalize()).normalize();
                let base = self.verts.len() as u32;
                let centre = (a + b + c) / 3.0;
                for p in [a, b, c] {
                    let col = colour(self, centre.lerp(p, 0.0));
                    let w = self.xf.transform_point3(p);
                    self.verts.push(Vertex { position: w.to_array(), normal: n.to_array(), uv: [0.0, 0.0], color: col });
                }
                self.idx.extend_from_slice(&[base, base + 1, base + 2]);
            }
            return;
        }
        // Smooth: area-weighted normals, welded within each smoothing group.
        let mut acc: HashMap<(i32, i32, i32, u32), Vec3> = HashMap::new();
        for t in &s.tris {
            let (a, b, c) = (s.pos[t[0] as usize], s.pos[t[1] as usize], s.pos[t[2] as usize]);
            let n = (b - a).cross(c - a);
            for &i in t {
                *acc.entry(key(s.pos[i as usize], s.group[i as usize])).or_insert(Vec3::ZERO) += n;
            }
        }
        let base = self.verts.len() as u32;
        for (i, p) in s.pos.iter().enumerate() {
            let n = acc.get(&key(*p, s.group[i])).copied().unwrap_or(Vec3::Y);
            let n = if n.length_squared() > 1e-14 { (nxf * n.normalize()).normalize() } else { Vec3::Y };
            let col = colour(self, *p);
            let w = self.xf.transform_point3(*p);
            self.verts.push(Vertex { position: w.to_array(), normal: n.to_array(), uv: [0.0, 0.0], color: col });
        }
        for t in &s.tris {
            if s.pos[t[0] as usize] == s.pos[t[1] as usize] || s.pos[t[1] as usize] == s.pos[t[2] as usize] || s.pos[t[0] as usize] == s.pos[t[2] as usize] {
                continue; // collapsed at a pole
            }
            self.idx.extend_from_slice(&[base + t[0], base + t[1], base + t[2]]);
        }
    }

    /// A grid surface: `nu` steps around (closed if `wrap`) by `nv` along.
    fn grid(nu: usize, nv: usize, wrap: bool, f: impl Fn(f32, f32) -> Vec3) -> (Soup, Vec<Vec<u32>>) {
        let mut s = Soup::default();
        let cols = if wrap { nu } else { nu + 1 };
        let mut ids = vec![vec![0u32; cols]; nv + 1];
        for j in 0..=nv {
            for i in 0..cols {
                ids[j][i] = s.v(f(i as f32 / nu as f32, j as f32 / nv as f32), 0);
            }
        }
        for j in 0..nv {
            for i in 0..(if wrap { nu } else { nu }) {
                let i2 = (i + 1) % cols;
                if !wrap && i + 1 >= cols {
                    continue;
                }
                let (a, b, c, d) = (ids[j][i], ids[j + 1][i], ids[j][i2], ids[j + 1][i2]);
                s.tri(a, b, c);
                s.tri(c, b, d);
            }
        }
        (s, ids)
    }

    /// Revolve `profile` (radius, height) about Y. `radial(angle, t)` scales the
    /// radius for folds and wobble. Open ends with a radius get flat caps.
    pub fn lathe(&mut self, profile: &[(f32, f32)], segs: usize, radial: impl Fn(f32, f32) -> f32) -> &mut Self {
        let pts = smooth_curve(&profile.iter().map(|&(r, y)| Vec3::new(r, y, 0.0)).collect::<Vec<_>>(), 3);
        let nv = pts.len() - 1;
        let (mut s, ids) = Self::grid(segs, nv, true, |u, v| {
            let p = sample(&pts, v);
            let a = u * std::f32::consts::TAU;
            let r = p.x.max(0.0) * radial(a, v);
            Vec3::new(r * a.cos(), p.y, r * a.sin())
        });
        for (row, up) in [(0usize, false), (nv, true)] {
            let p = pts[row];
            if p.x > 1e-4 {
                let c = s.v(Vec3::new(0.0, p.y, 0.0), 1 + row as u32);
                let ring: Vec<u32> = ids[row].iter().map(|&i| { let q = s.pos[i as usize]; s.v(q, 1 + row as u32) }).collect();
                for i in 0..segs {
                    let (a, b) = (ring[i], ring[(i + 1) % segs]);
                    if up { s.tri(c, b, a) } else { s.tri(c, a, b) }
                }
            }
        }
        self.commit(s, Orient::Auto);
        self
    }

    /// A tube/loft along `path` (smoothed). `outline` is the cross-section;
    /// `scale(t)` its size along the path (t: 0..1). Capped at both ends.
    pub fn sweep(&mut self, path: &[Vec3], outline: &[Vec2], scale: impl Fn(f32) -> Vec2, rings: usize) -> &mut Self {
        let pts = smooth_curve(path, 4);
        let n = rings.max(2);
        let samples: Vec<Vec3> = (0..=n).map(|i| sample(&pts, i as f32 / n as f32)).collect();
        // Parallel-transport frames.
        let tangent = |i: usize| -> Vec3 {
            let (a, b) = (samples[i.saturating_sub(1)], samples[(i + 1).min(n)]);
            (b - a).try_normalize().unwrap_or(Vec3::Y)
        };
        let t0 = tangent(0);
        let up = if t0.dot(Vec3::Y).abs() > 0.95 { Vec3::Z } else { Vec3::Y };
        let mut nrm = (up - t0 * up.dot(t0)).normalize();
        let mut frames = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let t = tangent(i);
            nrm = (nrm - t * nrm.dot(t)).try_normalize().unwrap_or(nrm);
            frames.push((nrm, t.cross(nrm)));
        }
        let m = outline.len();
        let (mut s, ids) = Self::grid(m, n, true, |u, v| {
            let i = ((v * n as f32).round() as usize).min(n);
            let o = outline[((u * m as f32).round() as usize) % m];
            let sc = scale(v);
            samples[i] + frames[i].0 * o.x * sc.x + frames[i].1 * o.y * sc.y
        });
        for (row, g) in [(0usize, 1u32), (n, 2u32)] {
            let sc = scale(row as f32 / n as f32);
            if sc.x * sc.y > 1e-6 {
                let c = s.v(samples[row], g);
                let ring: Vec<u32> = ids[row].iter().map(|&i| { let q = s.pos[i as usize]; s.v(q, g) }).collect();
                for i in 0..m {
                    let (a, b) = (ring[i], ring[(i + 1) % m]);
                    if row == 0 { s.tri(c, a, b) } else { s.tri(c, b, a) }
                }
            }
        }
        self.commit(s, Orient::Auto);
        self
    }

    /// Round tube with a radius profile.
    pub fn tube(&mut self, path: &[Vec3], radius: impl Fn(f32) -> f32, sides: usize) -> &mut Self {
        let outline: Vec<Vec2> = (0..sides).map(|i| { let a = i as f32 / sides as f32 * std::f32::consts::TAU; Vec2::new(a.cos(), a.sin()) }).collect();
        let rings = (path.len() * 4).max(8);
        self.sweep(path, &outline, |t| Vec2::splat(radius(t).max(0.0)), rings)
    }

    /// A noisy ellipsoid (rocks, heads, fruit). `noise` = (amplitude, seed).
    pub fn blob(&mut self, radii: Vec3, segs: usize, rows: usize, noise: Option<(f32, u32)>) -> &mut Self {
        let (mut s, _) = Self::grid(segs, rows, true, |u, v| {
            let a = u * std::f32::consts::TAU;
            let p = v * std::f32::consts::PI;
            let d = Vec3::new(p.sin() * a.cos(), p.cos(), p.sin() * a.sin());
            let k = noise.map(|(amp, seed)| 1.0 + amp * (vnoise(d * 2.2, seed) * 2.0 - 1.0)).unwrap_or(1.0);
            d * radii * k
        });
        // Pole rows collapse; give them a smoothing group so they weld.
        for g in s.group.iter_mut() {
            *g = 0;
        }
        self.commit(s, Orient::Auto);
        self
    }

    /// A rounded box (superquadric): `e` near 0.2 is crate-like, 1.0 is an ellipsoid.
    pub fn rounded_box(&mut self, size: Vec3, e: f32, segs: usize) -> &mut Self {
        let sg = |x: f32| x.signum() * x.abs().powf(e);
        let (s, _) = Self::grid(segs, segs, true, |u, v| {
            let a = u * std::f32::consts::TAU;
            let p = v * std::f32::consts::PI;
            Vec3::new(sg(p.sin()) * sg(a.cos()), sg(p.cos()), sg(p.sin()) * sg(a.sin())) * size * 0.5
        });
        self.commit(s, Orient::Auto);
        self
    }

    /// A double-sided cloth/sheet: `height(x, z)` over `w` by `d`, centred, facing +Y.
    pub fn sheet(&mut self, w: f32, d: f32, nx: usize, nz: usize, height: impl Fn(f32, f32) -> f32) -> &mut Self {
        let (mut s, _) = Self::grid(nx, nz, false, |u, v| {
            let (x, z) = ((u - 0.5) * w, (v - 0.5) * d);
            Vec3::new(x, height(x, z), z)
        });
        // Make it two-sided: a mirrored copy with reversed winding and its own group.
        let n = s.pos.len() as u32;
        let tris = s.tris.clone();
        for i in 0..n as usize {
            let p = s.pos[i];
            s.v(p, 7);
        }
        for t in tris {
            s.tri(t[0] + n, t[2] + n, t[1] + n);
        }
        // Up-facing winding for the first set: grid gives (a,b,c) with b along +z... check by normal.
        if s.tris.first().map(|t| (s.pos[t[1] as usize] - s.pos[t[0] as usize]).cross(s.pos[t[2] as usize] - s.pos[t[0] as usize]).y < 0.0).unwrap_or(false) {
            s.flip();
        }
        self.commit(s, Orient::AsIs);
        self
    }

    /// An open, two-sided sheet from a parametric surface (cloth, wings, canopies).
    pub fn cloth(&mut self, nu: usize, nv: usize, f: impl Fn(f32, f32) -> Vec3) -> &mut Self {
        let (mut s, _) = Self::grid(nu, nv, false, f);
        let n = s.pos.len() as u32;
        let tris = s.tris.clone();
        for i in 0..n as usize {
            let p = s.pos[i];
            s.v(p, 7);
        }
        for t in tris {
            s.tri(t[0] + n, t[2] + n, t[1] + n);
        }
        self.commit(s, Orient::AsIs);
        self
    }

    /// Triangle count so far.
    pub fn tri_count(&self) -> usize {
        self.idx.len() / 3
    }
}

// ---- curves, noise -------------------------------------------------------

/// Catmull-Rom through `pts`, `sub` extra points per span (endpoints kept).
pub fn smooth_curve(pts: &[Vec3], sub: usize) -> Vec<Vec3> {
    if pts.len() < 3 || sub == 0 {
        return pts.to_vec();
    }
    let mut out = Vec::new();
    for i in 0..pts.len() - 1 {
        let p0 = pts[i.saturating_sub(1)];
        let (p1, p2) = (pts[i], pts[i + 1]);
        let p3 = pts[(i + 2).min(pts.len() - 1)];
        for k in 0..=sub {
            if k == sub && i + 2 < pts.len() {
                break;
            }
            let t = k as f32 / (sub + 1) as f32;
            let t = if k == sub { 1.0 } else { t };
            let (t2, t3) = (t * t, t * t * t);
            out.push(0.5 * ((2.0 * p1) + (-p0 + p2) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2 + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3));
        }
    }
    out
}

/// Point at normalised arc position `t` of a polyline.
pub fn sample(pts: &[Vec3], t: f32) -> Vec3 {
    let n = pts.len() - 1;
    let f = (t.clamp(0.0, 1.0) * n as f32).min(n as f32 - 1e-4);
    let i = f.floor() as usize;
    pts[i].lerp(pts[(i + 1).min(n)], f - i as f32)
}

fn hash3(x: i32, y: i32, z: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6b343) ^ (y as u32).wrapping_mul(0xd8163841) ^ (z as u32).wrapping_mul(0xcb1ab31f) ^ seed.wrapping_mul(0x9e3779b9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a2d39);
    h ^= h >> 15;
    (h & 0xffffff) as f32 / 16_777_216.0
}

/// Smooth value noise in 0..1.
pub fn vnoise(p: Vec3, seed: u32) -> f32 {
    let (i, f) = (p.floor(), p - p.floor());
    let u = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let h = |dx: i32, dy: i32, dz: i32| hash3(i.x as i32 + dx, i.y as i32 + dy, i.z as i32 + dz, seed);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x00 = l(h(0, 0, 0), h(1, 0, 0), u.x);
    let x10 = l(h(0, 1, 0), h(1, 1, 0), u.x);
    let x01 = l(h(0, 0, 1), h(1, 0, 1), u.x);
    let x11 = l(h(0, 1, 1), h(1, 1, 1), u.x);
    l(l(x00, x10, u.y), l(x01, x11, u.y), u.z)
}

pub fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

pub fn mul3(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub fn rot(axis: Vec3, rad: f32) -> Mat4 {
    Mat4::from_quat(Quat::from_axis_angle(axis.normalize(), rad))
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn check(m: &MeshData, name: &str) {
        assert!(!m.vertices.is_empty() && !m.indices.is_empty(), "{name}: empty");
        assert_eq!(m.indices.len() % 3, 0);
        for v in &m.vertices {
            assert!(v.position.iter().all(|x| x.is_finite()), "{name}: bad position");
            let n = Vec3::from(v.normal);
            assert!((n.length() - 1.0).abs() < 0.02, "{name}: normal length {}", n.length());
            assert!(v.color.iter().all(|c| c.is_finite() && *c >= 0.0 && *c <= 1.5), "{name}: colour {:?}", v.color);
        }
        assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()), "{name}: index out of range");
    }

    /// Triangle winding agrees with the stored normals (so back-face culling shows the outside).
    fn winding_matches(m: &MeshData, name: &str) {
        let mut bad = 0;
        for t in m.indices.chunks(3) {
            let (a, b, c) = (Vec3::from(m.vertices[t[0] as usize].position), Vec3::from(m.vertices[t[1] as usize].position), Vec3::from(m.vertices[t[2] as usize].position));
            let face = (b - a).cross(c - a);
            let n = Vec3::from(m.vertices[t[0] as usize].normal) + Vec3::from(m.vertices[t[1] as usize].normal) + Vec3::from(m.vertices[t[2] as usize].normal);
            if face.dot(n) < -1e-6 {
                bad += 1;
            }
        }
        assert!(bad * 10 < m.indices.len() / 3 + 1, "{name}: {bad} triangles wound against their normals");
    }

    #[test]
    fn primitives_face_outward_and_are_valid() {
        let mut b = Builder::new();
        b.blob(Vec3::new(1.0, 2.0, 1.0), 12, 8, Some((0.2, 3)));
        let m = b.finish();
        check(&m, "blob");
        winding_matches(&m, "blob");
        // Every normal of a convex-ish blob points away from the centre.
        let outward = m.vertices.iter().filter(|v| Vec3::from(v.normal).dot(Vec3::from(v.position)) > 0.0).count();
        assert!(outward * 10 > m.vertices.len() * 9);

        let mut b = Builder::new();
        b.lathe(&[(0.0, 0.0), (1.0, 0.2), (0.6, 2.0), (0.0, 2.4)], 14, |_, _| 1.0);
        let m = b.finish();
        check(&m, "lathe");
        winding_matches(&m, "lathe");

        let mut b = Builder::new();
        b.tube(&[Vec3::ZERO, Vec3::new(0.0, 1.0, 0.3), Vec3::new(0.4, 2.0, 0.0)], |t| 0.3 * (1.0 - t * 0.6), 8);
        let m = b.finish();
        check(&m, "tube");
        winding_matches(&m, "tube");

        let mut b = Builder::new();
        b.rounded_box(Vec3::new(1.0, 2.0, 0.5), 0.25, 12);
        let m = b.finish();
        check(&m, "box");
        winding_matches(&m, "box");

        let mut b = Builder::new();
        b.flat(true).blob(Vec3::splat(1.0), 6, 5, Some((0.3, 9)));
        check(&b.finish(), "faceted");

        let mut b = Builder::new();
        b.sheet(2.0, 2.0, 6, 6, |x, _| 0.1 * x);
        let m = b.finish();
        check(&m, "sheet");
    }

    #[test]
    fn transforms_move_geometry() {
        let mut b = Builder::new();
        b.at(Mat4::from_translation(Vec3::new(10.0, 0.0, 0.0)), |b| {
            b.blob(Vec3::splat(1.0), 8, 6, None);
        });
        let m = b.finish();
        assert!(m.vertices.iter().all(|v| v.position[0] > 8.9 && v.position[0] < 11.1));
    }
}
