//! Vector-display geometry: lines and flat quads, each with a hue and a base
//! brightness. The mast, decks, hut and rails are built from these once and
//! drawn every frame by `view.rs` into the low-res canvas.

use dust_engine::glam::{Quat, Vec3};

/// A palette hue; `view::color` turns hue + brightness level into pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hue {
    /// Cold teal steel: the storm.
    Cold,
    /// Amber: lamps, your headlamp, the radio.
    Warm,
    /// Aviation red.
    Red,
    /// Yellow: anchor rings, insulators.
    Yellow,
    /// Lightning white.
    White,
    /// The radio's one green LED.
    Green,
}

/// Hue and base brightness (1 dim .. 4 bright).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tone {
    pub hue: Hue,
    pub lvl: u8,
}

pub const fn tone(hue: Hue, lvl: u8) -> Tone {
    Tone { hue, lvl }
}

#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub a: Vec3,
    pub b: Vec3,
    pub tone: Tone,
    pub thick: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Quad {
    pub p: [Vec3; 4],
    pub tone: Tone,
    /// Draw the outline too.
    pub edge: bool,
}

#[derive(Default, Clone)]
pub struct Prims {
    pub lines: Vec<Line>,
    pub quads: Vec<Quad>,
}

impl Prims {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn line(&mut self, a: Vec3, b: Vec3, tone: Tone) {
        self.lines.push(Line { a, b, tone, thick: false });
    }

    /// A bar between two points; `t` over 0.09 draws two pixels wide.
    pub fn bar(&mut self, a: Vec3, b: Vec3, t: f32, tone: Tone) {
        self.lines.push(Line { a, b, tone, thick: t > 0.09 });
    }

    pub fn quad(&mut self, p: [Vec3; 4], tone: Tone, edge: bool) {
        self.quads.push(Quad { p, tone, edge });
    }

    /// A box centred on `center`, `half` extents along its own axes, rotated by `rot`.
    /// Faces fill dim, edges draw in `tone`.
    pub fn box_(&mut self, center: Vec3, half: Vec3, rot: Quat, tone: Tone) {
        let m = dust_engine::glam::Mat3::from_quat(rot);
        let (ax, ay, az) = (m.x_axis, m.y_axis, m.z_axis);
        let p = |sx: f32, sy: f32, sz: f32| center + ax * (half.x * sx) + ay * (half.y * sy) + az * (half.z * sz);
        let fill = Tone { hue: tone.hue, lvl: tone.lvl.saturating_sub(1).max(1) };
        let c = [p(-1., -1., 1.), p(1., -1., 1.), p(1., 1., 1.), p(-1., 1., 1.), p(-1., -1., -1.), p(1., -1., -1.), p(1., 1., -1.), p(-1., 1., -1.)];
        for f in [[0, 1, 2, 3], [5, 4, 7, 6], [1, 5, 6, 2], [4, 0, 3, 7], [3, 2, 6, 7], [4, 5, 1, 0]] {
            self.quad([c[f[0]], c[f[1]], c[f[2]], c[f[3]]], fill, false);
        }
        for (a, b) in [(0, 1), (1, 2), (2, 3), (3, 0), (4, 5), (5, 6), (6, 7), (7, 4), (0, 4), (1, 5), (2, 6), (3, 7)] {
            self.line(c[a], c[b], tone);
        }
    }

    pub fn aabb(&mut self, min: Vec3, max: Vec3, tone: Tone) {
        self.box_((min + max) * 0.5, (max - min) * 0.5, Quat::IDENTITY, tone);
    }

    /// A post: a vertical line pair, read as a round pole.
    pub fn post(&mut self, base: Vec3, height: f32, r: f32, tone: Tone) {
        let top = base + Vec3::Y * height;
        for (dx, dz) in [(-r, 0.0), (r, 0.0), (0.0, -r), (0.0, r)] {
            self.line(base + Vec3::new(dx, 0.0, dz), top + Vec3::new(dx, 0.0, dz), tone);
        }
        for (a, b) in [((-r, 0.0), (0.0, -r)), ((0.0, -r), (r, 0.0)), ((r, 0.0), (0.0, r)), ((0.0, r), (-r, 0.0))] {
            self.line(top + Vec3::new(a.0, 0.0, a.1), top + Vec3::new(b.0, 0.0, b.1), tone);
        }
    }

    /// A horizontal ring of lines.
    pub fn ring(&mut self, center: Vec3, radius: f32, segs: usize, tone: Tone) {
        for i in 0..segs {
            let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
            self.line(center + Vec3::new(a0.cos(), 0.0, a0.sin()) * radius, center + Vec3::new(a1.cos(), 0.0, a1.sin()) * radius, tone);
        }
    }

    /// A flat grating deck between two radii at height `y`.
    pub fn annulus(&mut self, y: f32, r_in: f32, r_out: f32, segs: usize, tone: Tone) {
        let fill = Tone { hue: tone.hue, lvl: tone.lvl.saturating_sub(1).max(1) };
        for i in 0..segs {
            let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
            let p = |a: f32, r: f32| Vec3::new(a.cos() * r, y, a.sin() * r);
            self.quad([p(a0, r_in), p(a0, r_out), p(a1, r_out), p(a1, r_in)], fill, false);
            // Grating: a radial line on every segment and a mid ring.
            self.line(p(a0, r_in), p(a0, r_out), tone);
        }
        self.ring(Vec3::new(0.0, y, 0.0), (r_in + r_out) * 0.5, segs, tone);
        self.ring(Vec3::new(0.0, y, 0.0), r_out, segs, tone);
        self.ring(Vec3::new(0.0, y, 0.0), r_in, segs, tone);
    }
}
