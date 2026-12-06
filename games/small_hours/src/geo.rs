//! A tiny geometry builder. Every vertex carries an albedo colour, an
//! emissive amount (uv.x) and a material id (uv.y) that `mesh.frag` turns
//! into linoleum, tile, wood, chrome...

use dust_engine::glam::{Mat4, Vec2, Vec3};
use dust_engine::mesh::{MeshData, Vertex};

pub type Rgb = [f32; 3];

/// Material ids understood by `mesh.frag`.
pub mod mat {
    pub const PLAIN: f32 = 0.0;
    pub const CHECKER: f32 = 1.0;
    pub const TILE: f32 = 2.0;
    pub const WOOD: f32 = 3.0;
    pub const CHROME: f32 = 4.0;
    pub const VINYL: f32 = 5.0;
    pub const ASPHALT: f32 = 6.0;
    pub const WATER: f32 = 7.0;
    pub const CONCRETE: f32 = 8.0;
    pub const GRASS: f32 = 9.0;
    pub const BACKTILE: f32 = 10.0;
    pub const CLOTH: f32 = 11.0;
    pub const PAINT: f32 = 12.0;
}

pub fn hex(c: u32) -> Rgb {
    [((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

pub fn shade(c: Rgb, k: f32) -> Rgb {
    [c[0] * k, c[1] * k, c[2] * k]
}

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

#[derive(Clone)]
pub struct Geo {
    pub verts: Vec<Vertex>,
    pub idx: Vec<u32>,
    pub col: Rgb,
    pub em: f32,
    pub mat: f32,
    stack: Vec<Mat4>,
    m: Mat4,
}

impl Default for Geo {
    fn default() -> Self {
        Self::new()
    }
}

impl Geo {
    pub fn new() -> Self {
        Self { verts: Vec::new(), idx: Vec::new(), col: [1.0; 3], em: 0.0, mat: 0.0, stack: Vec::new(), m: Mat4::IDENTITY }
    }

    pub fn style(&mut self, col: Rgb, mat: f32, em: f32) -> &mut Self {
        self.col = col;
        self.mat = mat;
        self.em = em;
        self
    }
    pub fn color(&mut self, col: Rgb) -> &mut Self {
        self.col = col;
        self
    }
    pub fn material(&mut self, mat: f32) -> &mut Self {
        self.mat = mat;
        self
    }
    pub fn emissive(&mut self, em: f32) -> &mut Self {
        self.em = em;
        self
    }

    pub fn push(&mut self, m: Mat4) -> &mut Self {
        self.stack.push(self.m);
        self.m *= m;
        self
    }
    pub fn pop(&mut self) -> &mut Self {
        if let Some(m) = self.stack.pop() {
            self.m = m;
        }
        self
    }
    /// Runs `f` with `m` applied on top of the current transform.
    pub fn at(&mut self, m: Mat4, f: impl FnOnce(&mut Geo)) -> &mut Self {
        self.push(m);
        f(self);
        self.pop()
    }

    pub fn tri_count(&self) -> usize {
        self.idx.len() / 3
    }

    fn v(&mut self, p: Vec3, n: Vec3) -> u32 {
        let wp = self.m.transform_point3(p);
        let wn = self.m.transform_vector3(n).normalize_or_zero();
        self.verts.push(Vertex { position: wp.to_array(), normal: wn.to_array(), uv: [self.em, self.mat], color: self.col });
        (self.verts.len() - 1) as u32
    }

    /// A quad with corners in counter-clockwise order seen from the normal side.
    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> &mut Self {
        let n = (b - a).cross(d - a).normalize_or_zero();
        let (ia, ib, ic, id) = (self.v(a, n), self.v(b, n), self.v(c, n), self.v(d, n));
        self.idx.extend_from_slice(&[ia, ib, ic, ia, ic, id]);
        self
    }

    /// An axis-aligned box centred at `c`.
    pub fn cuboid(&mut self, c: Vec3, size: Vec3) -> &mut Self {
        let h = size * 0.5;
        let (x0, x1, y0, y1, z0, z1) = (c.x - h.x, c.x + h.x, c.y - h.y, c.y + h.y, c.z - h.z, c.z + h.z);
        let p = Vec3::new;
        // +y
        self.quad(p(x0, y1, z1), p(x1, y1, z1), p(x1, y1, z0), p(x0, y1, z0));
        // -y
        self.quad(p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1));
        // +z
        self.quad(p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1));
        // -z
        self.quad(p(x1, y0, z0), p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0));
        // +x
        self.quad(p(x1, y0, z1), p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1));
        // -x
        self.quad(p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1), p(x0, y1, z0));
        self
    }

    /// A box from min corner to max corner.
    pub fn bbox(&mut self, min: Vec3, max: Vec3) -> &mut Self {
        self.cuboid((min + max) * 0.5, max - min)
    }

    /// Like `cuboid` but leaves out the faces named in `skip` bits: 1 +y, 2 -y, 4 +z, 8 -z, 16 +x, 32 -x.
    pub fn cuboid_open(&mut self, c: Vec3, size: Vec3, skip: u32) -> &mut Self {
        let h = size * 0.5;
        let (x0, x1, y0, y1, z0, z1) = (c.x - h.x, c.x + h.x, c.y - h.y, c.y + h.y, c.z - h.z, c.z + h.z);
        let p = Vec3::new;
        if skip & 1 == 0 {
            self.quad(p(x0, y1, z1), p(x1, y1, z1), p(x1, y1, z0), p(x0, y1, z0));
        }
        if skip & 2 == 0 {
            self.quad(p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1));
        }
        if skip & 4 == 0 {
            self.quad(p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1));
        }
        if skip & 8 == 0 {
            self.quad(p(x1, y0, z0), p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0));
        }
        if skip & 16 == 0 {
            self.quad(p(x1, y0, z1), p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1));
        }
        if skip & 32 == 0 {
            self.quad(p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1), p(x0, y1, z0));
        }
        self
    }

    /// A flat horizontal slab, top at `y`, spanning min..max in x/z (only the top face).
    pub fn floor(&mut self, x0: f32, x1: f32, z0: f32, z1: f32, y: f32) -> &mut Self {
        let p = Vec3::new;
        self.quad(p(x0, y, z1), p(x1, y, z1), p(x1, y, z0), p(x0, y, z0))
    }

    /// Ceiling facing down.
    pub fn ceiling(&mut self, x0: f32, x1: f32, z0: f32, z1: f32, y: f32) -> &mut Self {
        let p = Vec3::new;
        self.quad(p(x0, y, z0), p(x1, y, z0), p(x1, y, z1), p(x0, y, z1))
    }

    /// A vertical wall panel along x at depth z, facing `+z` when `face_pos`.
    pub fn wall_x(&mut self, x0: f32, x1: f32, y0: f32, y1: f32, z: f32, face_pos: bool) -> &mut Self {
        let p = Vec3::new;
        if face_pos {
            self.quad(p(x0, y0, z), p(x1, y0, z), p(x1, y1, z), p(x0, y1, z))
        } else {
            self.quad(p(x1, y0, z), p(x0, y0, z), p(x0, y1, z), p(x1, y1, z))
        }
    }

    /// A vertical wall panel along z at x, facing `+x` when `face_pos`.
    pub fn wall_z(&mut self, z0: f32, z1: f32, y0: f32, y1: f32, x: f32, face_pos: bool) -> &mut Self {
        let p = Vec3::new;
        if face_pos {
            self.quad(p(x, y0, z1), p(x, y0, z0), p(x, y1, z0), p(x, y1, z1))
        } else {
            self.quad(p(x, y0, z0), p(x, y0, z1), p(x, y1, z1), p(x, y1, z0))
        }
    }

    /// A surface of revolution about the local y axis. `profile` is (radius, y)
    /// from bottom to top; `closed` caps flat ends.
    pub fn lathe(&mut self, profile: &[(f32, f32)], segs: usize, smooth: bool) -> &mut Self {
        let segs = segs.max(3);
        for w in profile.windows(2) {
            let (r0, y0) = w[0];
            let (r1, y1) = w[1];
            let slope = Vec2::new(y1 - y0, -(r1 - r0)); // outward normal in (r, y)
            let nl = slope.normalize_or_zero();
            for s in 0..segs {
                let a0 = s as f32 / segs as f32 * std::f32::consts::TAU;
                let a1 = (s + 1) as f32 / segs as f32 * std::f32::consts::TAU;
                let (s0, c0) = a0.sin_cos();
                let (s1, c1) = a1.sin_cos();
                let p00 = Vec3::new(c0 * r0, y0, s0 * r0);
                let p10 = Vec3::new(c1 * r0, y0, s1 * r0);
                let p01 = Vec3::new(c0 * r1, y1, s0 * r1);
                let p11 = Vec3::new(c1 * r1, y1, s1 * r1);
                let n0 = Vec3::new(c0 * nl.x, nl.y, s0 * nl.x);
                let n1 = Vec3::new(c1 * nl.x, nl.y, s1 * nl.x);
                let fnorm = ((p10 - p00).cross(p01 - p00)).normalize_or_zero();
                let (na, nb) = if smooth { (n0, n1) } else { (fnorm, fnorm) };
                // Triangles wind so the outside faces out: (p00, p01, p10) has normal -tangent x up...
                let a = self.v(p00, na);
                let b = self.v(p10, nb);
                let c = self.v(p11, nb);
                let d = self.v(p01, na);
                self.idx.extend_from_slice(&[a, d, c, a, c, b]);
            }
        }
        self
    }

    pub fn disc(&mut self, c: Vec3, r: f32, segs: usize, up: bool) -> &mut Self {
        let segs = segs.max(3);
        let n = if up { Vec3::Y } else { -Vec3::Y };
        let ctr = self.v(c, n);
        let ring: Vec<u32> = (0..segs)
            .map(|s| {
                let a = s as f32 / segs as f32 * std::f32::consts::TAU;
                self.v(c + Vec3::new(a.cos() * r, 0.0, a.sin() * r), n)
            })
            .collect();
        for s in 0..segs {
            let (a, b) = (ring[s], ring[(s + 1) % segs]);
            if up {
                self.idx.extend_from_slice(&[ctr, b, a]);
            } else {
                self.idx.extend_from_slice(&[ctr, a, b]);
            }
        }
        self
    }

    /// A capped cylinder, base centre at `c`, standing on +y.
    pub fn cylinder(&mut self, c: Vec3, r: f32, h: f32, segs: usize) -> &mut Self {
        self.at(Mat4::from_translation(c), |g| {
            g.lathe(&[(r, 0.0), (r, h)], segs, true);
            g.disc(Vec3::new(0.0, h, 0.0), r, segs, true);
            g.disc(Vec3::ZERO, r, segs, false);
        })
    }

    /// An ellipsoid.
    pub fn ellipsoid(&mut self, c: Vec3, radii: Vec3, segs: usize, rows: usize) -> &mut Self {
        let segs = segs.max(4);
        let rows = rows.max(3);
        let mut ring_start = Vec::new();
        for r in 0..=rows {
            let t = r as f32 / rows as f32;
            let phi = t * std::f32::consts::PI;
            let (sp, cp) = phi.sin_cos();
            let start = self.verts.len() as u32;
            ring_start.push(start);
            for s in 0..=segs {
                let a = s as f32 / segs as f32 * std::f32::consts::TAU;
                let (sa, ca) = a.sin_cos();
                let n = Vec3::new(ca * sp / radii.x, cp / radii.y, sa * sp / radii.z).normalize_or_zero();
                let p = c + Vec3::new(ca * sp * radii.x, cp * radii.y, sa * sp * radii.z);
                self.v(p, n);
            }
        }
        // The vertices pushed by self.v are already world-transformed; re-fix normals through the matrix inverse is
        // unnecessary because v() transformed them above. Index the grid.
        let w = (segs + 1) as u32;
        for r in 0..rows as u32 {
            for s in 0..segs as u32 {
                let a = ring_start[r as usize] + s;
                let b = a + 1;
                let c2 = ring_start[r as usize + 1] + s;
                let d = c2 + 1;
                let _ = w;
                self.idx.extend_from_slice(&[a, b, d, a, d, c2]);
            }
        }
        self
    }

    pub fn sphere(&mut self, c: Vec3, r: f32) -> &mut Self {
        self.ellipsoid(c, Vec3::splat(r), 10, 6)
    }

    /// A cone / tapered cylinder between two radii.
    pub fn frustum(&mut self, base: Vec3, r0: f32, r1: f32, h: f32, segs: usize) -> &mut Self {
        self.at(Mat4::from_translation(base), |g| {
            g.lathe(&[(r0, 0.0), (r1, h)], segs, true);
            g.disc(Vec3::new(0.0, h, 0.0), r1, segs, true);
            g.disc(Vec3::ZERO, r0, segs, false);
        })
    }

    /// A cylinder between two points (limbs, pipes, rails).
    pub fn rod(&mut self, a: Vec3, b: Vec3, r: f32, segs: usize) -> &mut Self {
        let d = b - a;
        let len = d.length();
        if len < 1e-5 {
            return self;
        }
        let dir = d / len;
        let rot = rotation_from_y(dir);
        self.at(Mat4::from_translation(a) * rot, |g| {
            g.cylinder(Vec3::ZERO, r, len, segs);
        })
    }

    pub fn finish(self) -> MeshData {
        MeshData { vertices: self.verts, indices: self.idx }
    }

    /// Appends another geometry's triangles (already in world space).
    pub fn append(&mut self, other: &Geo) -> &mut Self {
        let base = self.verts.len() as u32;
        self.verts.extend_from_slice(&other.verts);
        self.idx.extend(other.idx.iter().map(|i| i + base));
        self
    }
}

/// A rotation taking +y to `dir`.
pub fn rotation_from_y(dir: Vec3) -> Mat4 {
    let d = dir.normalize_or_zero();
    if d.dot(Vec3::Y) > 0.9999 {
        return Mat4::IDENTITY;
    }
    if d.dot(Vec3::Y) < -0.9999 {
        return Mat4::from_rotation_x(std::f32::consts::PI);
    }
    let axis = Vec3::Y.cross(d).normalize();
    let ang = Vec3::Y.dot(d).clamp(-1.0, 1.0).acos();
    Mat4::from_axis_angle(axis, ang)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outward_ok(g: &Geo, centre: Vec3) {
        // Every triangle's geometric normal should point away from the centre.
        let mut bad = 0;
        for t in g.idx.chunks(3) {
            let p: Vec<Vec3> = t.iter().map(|&i| Vec3::from(g.verts[i as usize].position)).collect();
            let n = (p[1] - p[0]).cross(p[2] - p[0]);
            if n.length() < 1e-9 {
                continue;
            }
            let mid = (p[0] + p[1] + p[2]) / 3.0;
            if n.dot(mid - centre) < 0.0 {
                bad += 1;
            }
        }
        assert_eq!(bad, 0, "{bad} inward-facing triangles");
    }

    #[test]
    fn solids_face_outward() {
        let mut g = Geo::new();
        g.cuboid(Vec3::new(1.0, 2.0, 3.0), Vec3::new(1.0, 2.0, 0.5));
        outward_ok(&g, Vec3::new(1.0, 2.0, 3.0));
        let mut g = Geo::new();
        g.cylinder(Vec3::new(0.0, 0.0, 0.0), 0.5, 1.0, 12);
        outward_ok(&g, Vec3::new(0.0, 0.5, 0.0));
        let mut g = Geo::new();
        g.sphere(Vec3::new(0.0, 1.0, 0.0), 0.7);
        outward_ok(&g, Vec3::new(0.0, 1.0, 0.0));
        let mut g = Geo::new();
        g.frustum(Vec3::ZERO, 0.6, 0.2, 1.0, 10);
        outward_ok(&g, Vec3::new(0.0, 0.4, 0.0));
        let mut g = Geo::new();
        g.rod(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 0.0), 0.1, 8);
        outward_ok(&g, Vec3::new(0.5, 0.5, 0.0));
    }

    #[test]
    fn transforms_apply_to_normals() {
        let mut g = Geo::new();
        g.at(Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2), |g| {
            g.quad(Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), Vec3::new(1.0, 1.0, 0.0), Vec3::new(0.0, 1.0, 0.0));
        });
        let n = Vec3::from(g.verts[0].normal);
        assert!((n - Vec3::X).length() < 1e-4, "{n:?}");
    }

    #[test]
    fn rotation_from_y_maps_axis() {
        for d in [Vec3::X, -Vec3::Z, Vec3::new(1.0, 1.0, 1.0).normalize(), -Vec3::Y] {
            let r = rotation_from_y(d);
            assert!((r.transform_vector3(Vec3::Y) - d).length() < 1e-4);
        }
    }
}
