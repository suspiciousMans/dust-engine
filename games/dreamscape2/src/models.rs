//! Abstract composite models: small recipes that build intricate shapes out of
//! a handful of primitives (rings in gimbals, spinning totems, gem clusters,
//! spiral stairs, broken columns). Every recipe is a few draw calls so whole
//! dreams stay light enough for the web build.

use crate::blend::Part::*;
use crate::gfx::*;
use dust_engine::glam::Vec3;
use dust_engine::glow;
use std::f32::consts::{FRAC_PI_2, TAU};

pub struct Kit<'a> {
    pub g: &'a Gfx,
    pub gl: &'a glow::Context,
}

pub fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn rnd(seed: f32, k: f32) -> f32 {
    ((seed * 12.9898 + k * 78.233).sin() * 43758.547).fract().abs()
}

impl<'a> Kit<'a> {
    pub fn d(&self, m: Mesh, at: Vec3, s: Vec3, yaw: f32, pitch: f32, roll: f32, look: &Look) {
        self.g.draw(self.gl, m, &xform_rot(at, s, yaw, pitch, roll), look);
    }

    /// Three rings turning in a gimbal around a core.
    pub fn gimbal(&self, at: Vec3, r: f32, t: f32, ring: &Look, thick: f32) {
        for k in 0..3 {
            let kf = k as f32;
            let s = r * (1.0 - kf * 0.18);
            self.d(Mesh::Torus, at, Vec3::new(s * 2.0, s * 2.0, thick), t * (0.5 + kf * 0.35) + kf * 1.1, kf * 1.05 + t * 0.2 * kf, 0.0, ring);
        }
    }

    /// Small things circling a centre on a tilted plane.
    pub fn orbit(&self, c: Vec3, r: f32, n: usize, t: f32, tilt: f32, m: Mesh, size: f32, look: &Look) {
        for k in 0..n {
            let a = k as f32 / n as f32 * TAU + t;
            let o = Vec3::new(a.cos() * r, a.sin() * r * tilt.sin(), a.sin() * r * tilt.cos());
            self.d(m, c + o, Vec3::splat(size), a * 2.0, a, 0.0, look);
        }
    }

    /// A gem core caged in gimbal rings with satellites: the default "orb".
    pub fn orrery(&self, at: Vec3, s: f32, t: f32, core: [f32; 3], ring: [f32; 3], e: f32) {
        self.d(Mesh::Gem, at, Vec3::splat(s * 0.7), t * 0.7, t * 0.4, 0.0, &Look::glow(core, e * 1.3));
        self.gimbal(at, s * 0.75, t, &Look::glow(ring, e * 0.6), s * 0.18);
        self.orbit(at, s * 1.15, 3, t * 1.3, 0.5, Mesh::Octahedron, s * 0.16, &Look::glow(core, e * 1.5));
    }

    /// A stack of different shapes, each turned a little further, rising from `at`.
    pub fn totem(&self, at: Vec3, h: f32, w: f32, t: f32, seed: f32, col: [f32; 3], acc: [f32; 3]) {
        let n = 4;
        let step = h / n as f32;
        for i in 0..n {
            let fi = i as f32;
            let k = rnd(seed, fi);
            let y = step * (fi + 0.5);
            let ww = w * (1.0 - fi * 0.13) * (0.8 + 0.4 * k);
            let yaw = t * (0.15 + 0.1 * fi) * if i % 2 == 0 { 1.0 } else { -1.0 } + k * 6.0;
            let c = lerp3(col, acc, fi / n as f32 * 0.6);
            // Carved faces (sculpted in Blender) stacked with plainer shapes between them,
            // each one turned to look somewhere else.
            let m = [Mesh::Blend(TotemHead), Mesh::Gem, Mesh::Blend(TotemWing), Mesh::Blend(TotemHead), Mesh::Octahedron][((k * 5.0) as usize + i) % 5];
            let s = match m {
                Mesh::Blend(_) => Vec3::new(ww * 1.05, step * 1.1, ww * 1.05),
                _ => Vec3::new(ww * 0.8, step * 0.9, ww * 0.8),
            };
            self.d(m, at + Vec3::Y * (y + 0.12 * (t * 0.9 + fi).sin()), s, yaw, 0.0, (k - 0.5) * 0.3, &Look::flat(c));
            if i % 2 == 1 {
                self.d(Mesh::Torus, at + Vec3::Y * (y + step * 0.5), Vec3::new(ww * 1.5, ww * 1.5, 0.18), yaw, FRAC_PI_2, 0.0, &Look::glow(acc, 0.7));
            }
        }
    }

    /// Several gems leaning out of one point, like a crystal geode.
    pub fn cluster(&self, at: Vec3, s: f32, n: usize, seed: f32, t: f32, col: [f32; 3], e: f32) {
        for i in 0..n {
            let fi = i as f32;
            let a = fi / n as f32 * TAU + rnd(seed, fi) * 0.8;
            let lean = 0.35 + rnd(seed, fi + 9.0) * 0.5;
            let len = s * (0.8 + rnd(seed, fi + 3.0) * 0.9);
            let off = Vec3::new(a.cos() * lean, 1.0, a.sin() * lean).normalize() * len * 0.45;
            let m = if i % 2 == 0 { Mesh::Octahedron } else { Mesh::Gem };
            self.d(m, at + off, Vec3::new(s * 0.32, len, s * 0.32), -a, lean * a.sin(), -lean * a.cos(), &Look::glow(lerp3(col, [1.0, 1.0, 1.0], 0.15 * (i % 3) as f32), e));
        }
        self.d(Mesh::Spiky, at + Vec3::Y * s * 0.25, Vec3::splat(s * 0.5), t * 0.6, 0.0, 0.0, &Look::glow(lerp3(col, [1.0, 1.0, 1.0], 0.5), e * 1.4));
    }

    /// Slabs winding up around an axis, each floating apart from the next.
    pub fn spiral_stair(&self, at: Vec3, r: f32, h: f32, n: usize, t: f32, col: [f32; 3], acc: [f32; 3]) {
        for i in 0..n {
            let fi = i as f32;
            let a = fi * 0.6 + t * 0.1;
            let p = at + Vec3::new(a.cos() * r, h * fi / n as f32 + 0.05 * (t + fi).sin(), a.sin() * r);
            self.d(Mesh::Blend(StairSlab), p, Vec3::new(r * 0.9, 0.42, 0.6), -a, 0.0, 0.06 * (t * 0.6 + fi).sin(), &Look::flat(lerp3(col, acc, fi / n as f32 * 0.4)));
        }
        self.d(Mesh::Helix, at + Vec3::Y * h * 0.5, Vec3::new(r * 0.7, h, r * 0.7), t * 0.3, 0.0, 0.0, &Look::glow(acc, 0.8));
    }

    /// A column in pieces, the pieces hanging in the air with gaps between.
    pub fn broken_column(&self, at: Vec3, h: f32, r: f32, t: f32, seed: f32, col: [f32; 3], acc: [f32; 3]) {
        let n = 4;
        let seg = h / n as f32;
        for i in 0..n {
            let fi = i as f32;
            let k = rnd(seed, fi);
            let y = seg * (fi + 0.5) + fi * 0.18 + 0.1 * (t * 0.7 + fi * 1.7).sin() * fi;
            let off = Vec3::new((k - 0.5) * 0.15 * fi, 0.0, (rnd(seed, fi + 5.0) - 0.5) * 0.15 * fi);
            // Fluted, chipped drums sculpted in Blender, the top one a scrolled capital.
            let m = if i == n - 1 { Mesh::Blend(ColumnCap) } else { Mesh::Blend(ColumnDrum) };
            self.d(m, at + off + Vec3::Y * y, Vec3::new(r * 2.0, seg * 0.82, r * 2.0), k * 6.0 + t * 0.05 * fi, (k - 0.5) * 0.12 * fi, 0.0, &Look::flat(col));
        }
        self.d(Mesh::Torus, at + Vec3::Y * h * 0.62, Vec3::new(r * 4.0, r * 4.0, 0.12), t * 0.4, FRAC_PI_2 + 0.25 * (t * 0.5).sin(), 0.0, &Look::glow(acc, 0.9));
        self.d(Mesh::Gem, at + Vec3::Y * (h + 0.9 + 0.15 * (t * 1.3).sin()), Vec3::splat(r * 1.1), t * 0.8, 0.0, 0.0, &Look::glow(acc, 1.2));
    }

    /// A wire cube with a smaller turning shape inside.
    pub fn cage(&self, at: Vec3, s: f32, t: f32, frame: &Look, inner: Mesh, inner_look: &Look) {
        self.d(Mesh::Frame, at, Vec3::splat(s), t * 0.3, 0.0, 0.0, frame);
        self.d(inner, at, Vec3::splat(s * 0.55), -t * 0.9, t * 0.5, 0.0, inner_look);
    }

    /// Flower-like bloom: curled petals (sculpted in Blender) that open and close round a
    /// fuzzy heart of stamens.
    pub fn bloom(&self, at: Vec3, s: f32, n: usize, t: f32, petal: [f32; 3], heart: [f32; 3]) {
        for i in 0..n {
            let a = i as f32 / n as f32 * TAU + t * 0.2;
            let open = 0.5 + 0.25 * (t * 1.5 + i as f32).sin();
            let o = Vec3::new(a.cos(), 0.0, a.sin()) * s * 0.12 + Vec3::Y * s * 0.15;
            self.d(Mesh::Blend(BloomPetal), at + o, Vec3::splat(s * 0.62), a.cos().atan2(a.sin()), -open, 0.0, &Look::glow(petal, 0.5));
        }
        self.d(Mesh::Blend(BloomHeart), at + Vec3::Y * s * 0.2, Vec3::splat(s * 0.8), t * 0.5, 0.0, 0.0, &Look::glow(heart, 1.4));
    }
}

impl<'a> Kit<'a> {
    /// A limb from `a` to `b`: a stretched shape (cylinder, cone...) whose y axis runs a to b.
    pub fn limb(&self, m: Mesh, a: Vec3, b: Vec3, r: f32, look: &Look) {
        let d = b - a;
        let len = d.length();
        if len < 1e-4 {
            return;
        }
        let q = dust_engine::glam::Quat::from_rotation_arc(Vec3::Y, d / len);
        let mat = dust_engine::glam::Mat4::from_scale_rotation_translation(Vec3::new(r * 2.0, len, r * 2.0), q, (a + b) * 0.5);
        self.g.draw(self.gl, m, &mat, look);
    }
}

/// A right / up / forward frame, for building things that turn to look at you.
#[derive(Clone, Copy)]
pub struct Basis {
    pub r: Vec3,
    pub u: Vec3,
    pub f: Vec3,
}

impl Basis {
    /// Facing `f`, with the world's up kept as up as it can be, then rolled about `f`.
    pub fn facing(f: Vec3, roll: f32) -> Basis {
        let f = f.try_normalize().unwrap_or(Vec3::Z);
        let r = f.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
        let u = r.cross(f);
        let (s, c) = roll.sin_cos();
        Basis { r: r * c + u * s, u: u * c - r * s, f }
    }
    /// Facing `f`, with `up` as near to up as it can be.
    pub fn aim(f: Vec3, up: Vec3) -> Basis {
        let f = f.try_normalize().unwrap_or(Vec3::Z);
        let r = f.cross(up).try_normalize().unwrap_or(Vec3::X);
        Basis { r, u: r.cross(f), f }
    }
    /// A point `x` right, `y` up and `z` forward of `o`.
    pub fn p(&self, o: Vec3, x: f32, y: f32, z: f32) -> Vec3 {
        o + self.r * x + self.u * y + self.f * z
    }
    pub fn mat(&self, at: Vec3, s: Vec3) -> dust_engine::glam::Mat4 {
        use dust_engine::glam::Vec4;
        dust_engine::glam::Mat4::from_cols((self.r * s.x).extend(0.0), (self.u * s.y).extend(0.0), (self.f * s.z).extend(0.0), Vec4::new(at.x, at.y, at.z, 1.0))
    }
}

/// A chain of `n` joints from `root`, each `len` long (shrinking by `shrink`), the
/// heading turning by `bend` about `axis` at every joint: fingers, tendrils, ribs.
pub fn curl(root: Vec3, dir: Vec3, axis: Vec3, n: usize, len: f32, bend: f32, shrink: f32) -> Vec<Vec3> {
    let q = dust_engine::glam::Quat::from_axis_angle(axis.try_normalize().unwrap_or(Vec3::X), bend);
    let mut d = dir.try_normalize().unwrap_or(Vec3::Y);
    let mut p = root;
    let mut l = len;
    let mut out = Vec::with_capacity(n + 1);
    out.push(p);
    for _ in 0..n {
        p += d * l;
        out.push(p);
        d = q * d;
        l *= shrink;
    }
    out
}

/// Like `curl`, but the bend ripples along the chain: tendrils, hair, things in water.
pub fn wave(root: Vec3, dir: Vec3, axis: Vec3, n: usize, len: f32, bend: f32, amp: f32, phase: f32, shrink: f32) -> Vec<Vec3> {
    let axis = axis.try_normalize().unwrap_or(Vec3::X);
    let mut d = dir.try_normalize().unwrap_or(Vec3::Y);
    let mut p = root;
    let mut l = len;
    let mut out = Vec::with_capacity(n + 1);
    out.push(p);
    for i in 0..n {
        p += d * l;
        out.push(p);
        let b = bend + amp * (phase - i as f32 * 0.9).sin();
        d = dust_engine::glam::Quat::from_axis_angle(axis, b) * d;
        l *= shrink;
    }
    out
}

/// A slow thing's sudden movement: every so often (by `seed`) it snaps to one side
/// and then eases back over a few seconds. Returns -1..1.
pub fn twitch(t: f32, period: f32, seed: f32) -> f32 {
    let x = t / period + seed;
    let k = x.floor();
    let ph = (x - k) * period;
    let h = rnd(seed + 3.1, k);
    if h < 0.45 {
        return 0.0;
    }
    let sign = if rnd(seed + 7.7, k) < 0.5 { -1.0 } else { 1.0 };
    let attack = (ph / 0.12).clamp(0.0, 1.0);
    let release = 1.0 - ((ph - 0.6) / (period * 0.5)).clamp(0.0, 1.0);
    sign * (0.5 + h) * attack * attack * (3.0 - 2.0 * attack) * release
}

/// Draws the far giants: smooth tapered limbs, hands, and eyes that turn to follow
/// the camera, with the fog swallowing whatever hangs low in the abyss.
pub struct Colossus<'a> {
    pub kit: Kit<'a>,
    /// Where the camera is (the eyes look here).
    pub cam: Vec3,
    /// Fog cap at and above `top`, and at and below `bottom` (heights in the world).
    pub top: f32,
    pub bottom: f32,
    pub cap_hi: f32,
    pub cap_lo: f32,
    pub last_cap: std::cell::Cell<f32>,
}

impl<'a> Colossus<'a> {
    fn cap(&self, y: f32, eye: bool) {
        let k = ((self.top - y) / (self.top - self.bottom).max(1.0)).clamp(0.0, 1.0);
        let mut c = self.cap_hi + (self.cap_lo - self.cap_hi) * k * k;
        if eye {
            c = 0.18 + c * 0.35;
        }
        if (c - self.last_cap.get()).abs() > 0.02 {
            self.kit.g.set_fog_cap(self.kit.gl, c);
            self.last_cap.set(c);
        }
    }

    /// One shape in a frame.
    pub fn part(&self, m: Mesh, b: &Basis, at: Vec3, s: Vec3, look: &Look) {
        self.cap(at.y, look.emissive > 1.0);
        self.kit.g.draw(self.kit.gl, m, &b.mat(at, s), look);
    }

    /// Like `bone`, with another mesh of the sphere's size (radius 0.5, along Y).
    pub fn segment(&self, m: Mesh, a: Vec3, b: Vec3, r: f32, look: &Look) {
        let d = b - a;
        let len = d.length();
        if len < 1e-4 {
            return;
        }
        self.cap((a.y + b.y) * 0.5, false);
        let q = dust_engine::glam::Quat::from_rotation_arc(Vec3::Y, d / len);
        let mat = dust_engine::glam::Mat4::from_scale_rotation_translation(Vec3::new(r * 2.0, len * 1.4, r * 2.0), q, (a + b) * 0.5);
        self.kit.g.draw(self.kit.gl, m, &mat, look);
    }

    /// A stretched blob from `a` to `b`, overlapping its neighbours so chains read as one limb.
    pub fn bone(&self, a: Vec3, b: Vec3, r: f32, look: &Look) {
        let d = b - a;
        let len = d.length();
        if len < 1e-4 {
            return;
        }
        self.cap((a.y + b.y) * 0.5, false);
        let q = dust_engine::glam::Quat::from_rotation_arc(Vec3::Y, d / len);
        let mat = dust_engine::glam::Mat4::from_scale_rotation_translation(Vec3::new(r * 2.0, len * 1.4, r * 2.0), q, (a + b) * 0.5);
        self.kit.g.draw(self.kit.gl, Mesh::Sphere, &mat, look);
    }

    /// A tapering limb through `pts`, `r0` thick at the root and `r1` at the end; with
    /// `tip` the last joint is a needle point.
    pub fn tube(&self, pts: &[Vec3], r0: f32, r1: f32, tip: bool, look: &Look) {
        let n = pts.len().saturating_sub(1);
        for i in 0..n {
            let k = if n > 1 { i as f32 / (n - 1) as f32 } else { 0.0 };
            let r = r0 + (r1 - r0) * k;
            if tip && i == n - 1 {
                self.cap(pts[i].y, false);
                self.kit.limb(Mesh::Cone, pts[i], pts[i + 1], r, look);
            } else {
                self.bone(pts[i], pts[i + 1], r, look);
            }
        }
    }

    /// A long-fingered hand at `wrist`: fingers point along `b.f`, the back of the hand is
    /// `b.u`; `close` curls the fingers under (radians a joint), `flex` 0..1 lifts one.
    pub fn hand(&self, wrist: Vec3, b: &Basis, size: f32, close: f32, flex: f32, seed: f32, look: &Look) {
        self.part(Mesh::Sphere, b, b.p(wrist, 0.0, 0.0, size * 0.55), Vec3::new(size * 1.0, size * 0.35, size * 1.25), look);
        for k in 0..4 {
            let kf = k as f32 - 1.5;
            let root = b.p(wrist, kf * size * 0.3, 0.0, size * 1.05);
            let lift = if k == (seed as usize) % 4 { flex } else { 0.0 };
            let dir = (b.f + b.r * kf * 0.22 + b.u * lift * 0.9).normalize();
            let len = size * (0.95 - (kf.abs() - 0.5) * 0.18) * (0.9 + 0.2 * rnd(seed, kf));
            let pts = curl(root, dir, -b.r, 3, len, close * (1.0 - lift * 0.8), 0.82);
            self.tube(&pts, size * 0.13, size * 0.08, true, look);
        }
        let root = b.p(wrist, size * 0.55, 0.0, size * 0.3);
        let pts = curl(root, b.f * 0.6 + b.r * 0.8, -b.r, 2, size * 0.6, close * 0.7, 0.8);
        self.tube(&pts, size * 0.13, size * 0.09, true, look);
    }

    /// An eye of radius `r` that turns to watch the camera: a dark socket with a glowing
    /// iris swivelled toward you inside it, a slit pupil on the big ones, and a lid that
    /// now and then blinks shut.
    pub fn eye(&self, at: Vec3, r: f32, iris: [f32; 3], e: f32, slit: f32, t: f32, seed: f32) {
        let to = (self.cam - at).try_normalize().unwrap_or(Vec3::Z);
        let b = Basis::facing(to, 0.0);
        let blink = {
            let x = t * 0.21 + seed * 1.7;
            let ph = x.fract();
            if rnd(seed, x.floor()) > 0.55 && ph < 0.04 { 0.1 } else { 1.0 }
        };
        self.cap(at.y, true);
        self.kit.g.draw(self.kit.gl, Mesh::Sphere, &b.mat(at, Vec3::splat(r * 2.0)), &Look::flat([0.03, 0.02, 0.03]));
        self.kit.g.draw(self.kit.gl, Mesh::Sphere, &b.mat(at + to * r * 0.55, Vec3::new(r * 1.25, r * 1.25 * blink, r * 0.8)), &Look::glow(iris, e));
        if slit > 0.0 && blink > 0.5 {
            self.kit.g.draw(self.kit.gl, Mesh::Sphere, &b.mat(at + to * r * 0.9, Vec3::new(r * slit, r * 1.05, r * 0.25)), &Look::flat([0.02, 0.0, 0.01]));
        }
    }

}
