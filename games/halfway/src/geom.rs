//! A tiny quad/box mesh builder for the inn shell and furniture. UVs are in
//! metres (world-scaled) so shader patterns (planks, stone, stripes) line up
//! across faces without any textures.

use dust_engine::glam::{Mat4, Vec3};
use dust_engine::mesh::{MeshData, Vertex};

#[derive(Default, Clone)]
pub struct Geo {
    pub m: MeshData,
}

pub fn hash3(p: Vec3) -> f32 {
    let q = (p * 37.0).round();
    let h = (q.x * 127.1 + q.y * 311.7 + q.z * 74.7).sin() * 43758.5453;
    h - h.floor()
}

impl Geo {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn finish(self) -> MeshData {
        self.m
    }

    pub fn is_empty(&self) -> bool {
        self.m.indices.is_empty()
    }

    pub fn append(&mut self, other: &Geo) {
        let base = self.m.vertices.len() as u32;
        self.m.vertices.extend_from_slice(&other.m.vertices);
        self.m.indices.extend(other.m.indices.iter().map(|i| i + base));
    }

    pub fn append_mesh(&mut self, mesh: &MeshData, xf: Mat4) {
        let base = self.m.vertices.len() as u32;
        let nm = dust_engine::glam::Mat3::from_mat4(xf).inverse().transpose();
        for v in &mesh.vertices {
            let p = xf.transform_point3(Vec3::from(v.position));
            let n = (nm * Vec3::from(v.normal)).normalize_or_zero();
            self.m.vertices.push(Vertex { position: p.to_array(), normal: n.to_array(), uv: v.uv, color: v.color });
        }
        self.m.indices.extend(mesh.indices.iter().map(|i| i + base));
    }

    /// A quad, counter-clockwise seen from the front. UVs follow the dominant axis, in metres.
    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, col: [f32; 3]) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        let uvf = |p: Vec3| -> [f32; 2] {
            if n.y.abs() > 0.7 {
                [p.x, p.z]
            } else if n.x.abs() > 0.7 {
                [p.z, p.y]
            } else {
                [p.x, p.y]
            }
        };
        let base = self.m.vertices.len() as u32;
        for p in [a, b, c, d] {
            self.m.vertices.push(Vertex { position: p.to_array(), normal: n.to_array(), uv: uvf(p), color: col });
        }
        self.m.indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    /// An axis-aligned box. `faces`: bit 0 +x, 1 -x, 2 +y, 3 -y, 4 +z, 5 -z.
    pub fn cuboid_faces(&mut self, min: Vec3, max: Vec3, col: [f32; 3], faces: u8) {
        let (x0, y0, z0) = (min.x, min.y, min.z);
        let (x1, y1, z1) = (max.x, max.y, max.z);
        let v = Vec3::new;
        if faces & 1 != 0 {
            self.quad(v(x1, y0, z1), v(x1, y0, z0), v(x1, y1, z0), v(x1, y1, z1), col);
        }
        if faces & 2 != 0 {
            self.quad(v(x0, y0, z0), v(x0, y0, z1), v(x0, y1, z1), v(x0, y1, z0), col);
        }
        if faces & 4 != 0 {
            self.quad(v(x0, y1, z1), v(x1, y1, z1), v(x1, y1, z0), v(x0, y1, z0), col);
        }
        if faces & 8 != 0 {
            self.quad(v(x0, y0, z0), v(x1, y0, z0), v(x1, y0, z1), v(x0, y0, z1), col);
        }
        if faces & 16 != 0 {
            self.quad(v(x0, y0, z1), v(x1, y0, z1), v(x1, y1, z1), v(x0, y1, z1), col);
        }
        if faces & 32 != 0 {
            self.quad(v(x1, y0, z0), v(x0, y0, z0), v(x0, y1, z0), v(x1, y1, z0), col);
        }
    }

    pub fn cuboid(&mut self, min: Vec3, max: Vec3, col: [f32; 3]) {
        self.cuboid_faces(min, max, col, 63);
    }

    /// A box by centre and half-extents.
    pub fn bx(&mut self, c: Vec3, h: Vec3, col: [f32; 3]) {
        self.cuboid(c - h, c + h, col);
    }

    /// Box with a vertical tint gradient baked in (dark at the bottom).
    pub fn bx_grad(&mut self, c: Vec3, h: Vec3, bottom: [f32; 3], top: [f32; 3]) {
        let before = self.m.vertices.len();
        self.cuboid(c - h, c + h, top);
        let (lo, hi) = (c.y - h.y, c.y + h.y);
        for v in &mut self.m.vertices[before..] {
            let t = ((v.position[1] - lo) / (hi - lo).max(1e-4)).clamp(0.0, 1.0);
            for i in 0..3 {
                v.color[i] = bottom[i] + (top[i] - bottom[i]) * t;
            }
        }
    }

    /// A cylinder (n-gon prism) along Y from `base` with radius r and height h.
    pub fn cyl(&mut self, base: Vec3, r: f32, h: f32, col: [f32; 3], n: usize) {
        self.cone_frustum(base, r, r, h, col, n, true);
    }

    pub fn cone_frustum(&mut self, base: Vec3, r0: f32, r1: f32, h: f32, col: [f32; 3], n: usize, caps: bool) {
        let ring = |r: f32, y: f32, i: usize| -> Vec3 {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            base + Vec3::new(a.cos() * r, y, a.sin() * r)
        };
        for i in 0..n {
            let (a0, a1) = (i, i + 1);
            let b0 = ring(r0, 0.0, a0);
            let b1 = ring(r0, 0.0, a1);
            let t0 = ring(r1, h, a0);
            let t1 = ring(r1, h, a1);
            // Smooth normals: radial.
            let before = self.m.vertices.len() as u32;
            for (p, c) in [(b0, a0), (b1, a1), (t1, a1), (t0, a0)] {
                let a = c as f32 / n as f32 * std::f32::consts::TAU;
                let nv = Vec3::new(a.cos(), (r0 - r1) / h.max(1e-3), a.sin()).normalize();
                self.m.vertices.push(Vertex { position: p.to_array(), normal: nv.to_array(), uv: [a * r0, p.y], color: col });
            }
            self.m.indices.extend_from_slice(&[before, before + 2, before + 1, before, before + 3, before + 2]);
        }
        if caps {
            for (top, r, y) in [(true, r1, h), (false, r0, 0.0)] {
                if r <= 0.0 {
                    continue;
                }
                let centre = base + Vec3::new(0.0, y, 0.0);
                for i in 0..n {
                    let p0 = ring(r, y, i);
                    let p1 = ring(r, y, i + 1);
                    if top {
                        self.tri(centre, p1, p0, col);
                    } else {
                        self.tri(centre, p0, p1, col);
                    }
                }
            }
        }
    }

    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, col: [f32; 3]) {
        let n = (b - a).cross(c - a).normalize_or_zero();
        let base = self.m.vertices.len() as u32;
        for p in [a, b, c] {
            self.m.vertices.push(Vertex { position: p.to_array(), normal: n.to_array(), uv: [p.x, p.z], color: col });
        }
        self.m.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    /// A sphere-ish blob (UV sphere) at `c` with radii.
    pub fn ball(&mut self, c: Vec3, r: Vec3, col: [f32; 3], segs: usize, rows: usize) {
        let pt = |u: usize, v: usize| -> (Vec3, Vec3) {
            let a = u as f32 / segs as f32 * std::f32::consts::TAU;
            let b = v as f32 / rows as f32 * std::f32::consts::PI;
            let n = Vec3::new(b.sin() * a.cos(), b.cos(), b.sin() * a.sin());
            (c + n * r, n)
        };
        let base = self.m.vertices.len() as u32;
        for v in 0..=rows {
            for u in 0..=segs {
                let (p, n) = pt(u, v);
                self.m.vertices.push(Vertex { position: p.to_array(), normal: n.to_array(), uv: [u as f32, v as f32], color: col });
            }
        }
        for v in 0..rows {
            for u in 0..segs {
                let i = base + (v * (segs + 1) + u) as u32;
                let w = (segs + 1) as u32;
                self.m.indices.extend_from_slice(&[i, i + w, i + 1, i + 1, i + w, i + w + 1]);
            }
        }
    }

    /// Recolours everything built since `from` with a position-based variation.
    pub fn jitter(&mut self, from: usize, amount: f32) {
        for v in &mut self.m.vertices[from..] {
            let h = hash3(Vec3::from(v.position)) - 0.5;
            for i in 0..3 {
                v.color[i] = (v.color[i] * (1.0 + h * amount)).clamp(0.0, 1.5);
            }
        }
    }

    /// Transforms all vertices built since `from`.
    pub fn transform_from(&mut self, from: usize, xf: Mat4) {
        let nm = dust_engine::glam::Mat3::from_mat4(xf).inverse().transpose();
        for v in &mut self.m.vertices[from..] {
            let p = xf.transform_point3(Vec3::from(v.position));
            let n = (nm * Vec3::from(v.normal)).normalize_or_zero();
            v.position = p.to_array();
            v.normal = n.to_array();
        }
    }
}

pub fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

pub fn mul3(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub fn hex(c: u32) -> [f32; 3] {
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}
