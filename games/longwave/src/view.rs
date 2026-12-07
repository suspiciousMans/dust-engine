//! A tiny software 3D renderer onto the low-res canvas: depth-tested lines and
//! flat quads in palette ramps. Distance fades by dithering down the ramp;
//! lightning lifts everything; your headlamp turns nearby steel amber.

use dust_engine::glam::Vec3;
use dust_engine::pixel::{Color, PixelCanvas};

use crate::palette::{ramp, BG, H, W};
use crate::prims::{Hue, Line, Prims, Quad, Tone};

const BAYER: [f32; 16] = [0., 8., 2., 10., 12., 4., 14., 6., 3., 11., 1., 9., 15., 7., 13., 5.];

fn dither(x: i32, y: i32) -> f32 {
    BAYER[((y & 3) * 4 + (x & 3)) as usize] / 16.0
}

pub struct Cam {
    pub eye: Vec3,
    pub fwd: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub f: f32,
}

pub struct Gfx {
    pub z: Vec<f32>,
    pub cam: Cam,
    /// Metres per brightness level lost.
    pub fog: f32,
    pub flash: f32,
    pub lamp_r: f32,
    pub time: f32,
}

impl Gfx {
    pub fn new() -> Self {
        Gfx {
            z: vec![f32::MAX; (W * H) as usize],
            cam: Cam { eye: Vec3::ZERO, fwd: Vec3::X, right: Vec3::Z, up: Vec3::Y, f: 200.0 },
            fog: 14.0,
            flash: 0.0,
            lamp_r: 11.0,
            time: 0.0,
        }
    }

    pub fn begin(&mut self, eye: Vec3, yaw: f32, pitch: f32, roll: f32, fov_deg: f32) {
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let fwd = Vec3::new(cy * cp, sp, sy * cp);
        let right0 = Vec3::new(-sy, 0.0, cy);
        let up0 = right0.cross(fwd).normalize_or_zero();
        let (sr, cr) = roll.sin_cos();
        let right = right0 * cr + up0 * sr;
        let up = up0 * cr - right0 * sr;
        let f = (W as f32 * 0.5) / (fov_deg.to_radians() * 0.5).tan();
        self.cam = Cam { eye, fwd, right, up, f };
        for z in self.z.iter_mut() {
            *z = f32::MAX;
        }
    }

    /// Camera-space point (x right, y up, z forward).
    fn to_cam(&self, p: Vec3) -> Vec3 {
        let d = p - self.cam.eye;
        Vec3::new(d.dot(self.cam.right), d.dot(self.cam.up), d.dot(self.cam.fwd))
    }

    fn screen(&self, c: Vec3) -> (f32, f32) {
        (W as f32 * 0.5 + c.x / c.z * self.cam.f, H as f32 * 0.5 - c.y / c.z * self.cam.f)
    }

    pub fn project(&self, p: Vec3) -> Option<(f32, f32, f32)> {
        let c = self.to_cam(p);
        if c.z < 0.12 {
            return None;
        }
        let (x, y) = self.screen(c);
        Some((x, y, c.z))
    }

    /// The pixel colour for a tone seen at depth `z`; `None` when it has faded out.
    pub fn shade(&self, tone: Tone, z: f32, x: i32, y: i32, boost: f32) -> Option<Color> {
        let d = dither(x, y);
        let mut hue = tone.hue;
        let mut lvl = tone.lvl as f32 - z / self.fog + self.flash * 2.4 + boost;
        if self.lamp_r > 0.0 && z < self.lamp_r && hue == Hue::Cold {
            let w = 1.0 - z / self.lamp_r;
            if d < w * 0.9 {
                hue = Hue::Warm;
                lvl += w * 1.4;
            }
        }
        let l = (lvl + d - 0.5).floor().clamp(0.0, 4.0) as usize;
        if l == 0 {
            return None;
        }
        Some(ramp(hue)[l])
    }

    fn plot(&mut self, c: &mut PixelCanvas, x: i32, y: i32, z: f32, col: Color) {
        if x < 0 || y < 0 || x >= W || y >= H {
            return;
        }
        let i = (y * W + x) as usize;
        if z < self.z[i] {
            self.z[i] = z;
            c.set(x, y, col);
        }
    }

    pub fn line(&mut self, c: &mut PixelCanvas, a: Vec3, b: Vec3, tone: Tone, thick: bool) {
        let (mut ca, mut cb) = (self.to_cam(a), self.to_cam(b));
        const NEAR: f32 = 0.15;
        if ca.z < NEAR && cb.z < NEAR {
            return;
        }
        if ca.z < NEAR {
            let t = (NEAR - ca.z) / (cb.z - ca.z);
            ca = ca + (cb - ca) * t;
        } else if cb.z < NEAR {
            let t = (NEAR - cb.z) / (ca.z - cb.z);
            cb = cb + (ca - cb) * t;
        }
        let dist = ca.z.min(cb.z);
        if dist > self.fog * (7.0 + self.flash * 2.4) {
            return;
        }
        let (x0, y0) = self.screen(ca);
        let (x1, y1) = self.screen(cb);
        // Trivially off screen.
        let (wf, hf) = (W as f32, H as f32);
        if (x0 < 0.0 && x1 < 0.0) || (x0 > wf && x1 > wf) || (y0 < 0.0 && y1 < 0.0) || (y0 > hf && y1 > hf) {
            return;
        }
        let steps = ((x1 - x0).abs().max((y1 - y0).abs()).ceil() as i32).clamp(1, 1400);
        let (dx, dy) = ((x1 - x0) / steps as f32, (y1 - y0) / steps as f32);
        for s in 0..=steps {
            let (fx, fy) = (x0 + dx * s as f32, y0 + dy * s as f32);
            let (px, py) = (fx.round() as i32, fy.round() as i32);
            if px < -2 || py < -2 || px > W + 1 || py > H + 1 {
                continue;
            }
            let t = s as f32 / steps as f32;
            // Interpolate 1/z for correct depth along the line.
            let iz = (1.0 / ca.z) * (1.0 - t) + (1.0 / cb.z) * t;
            let z = 1.0 / iz;
            if let Some(col) = self.shade(tone, z, px, py, 0.0) {
                self.plot(c, px, py, z - 0.04, col);
                if thick {
                    self.plot(c, px + 1, py, z - 0.04, col);
                    self.plot(c, px, py + 1, z - 0.04, col);
                }
            }
        }
    }

    pub fn quad(&mut self, c: &mut PixelCanvas, q: &Quad) {
        // Clip against the near plane, then fan-triangulate.
        let cs: Vec<Vec3> = q.p.iter().map(|p| self.to_cam(*p)).collect();
        const NEAR: f32 = 0.15;
        let mut poly: Vec<Vec3> = Vec::with_capacity(5);
        for i in 0..4 {
            let (a, b) = (cs[i], cs[(i + 1) % 4]);
            if a.z >= NEAR {
                poly.push(a);
            }
            if (a.z >= NEAR) != (b.z >= NEAR) {
                let t = (NEAR - a.z) / (b.z - a.z);
                poly.push(a + (b - a) * t);
            }
        }
        if poly.len() < 3 {
            return;
        }
        let dist = poly.iter().map(|p| p.z).fold(f32::MAX, f32::min);
        if dist > self.fog * (7.0 + self.flash * 2.4) {
            return;
        }
        let pts: Vec<(f32, f32, f32)> = poly.iter().map(|p| {
            let (x, y) = self.screen(*p);
            (x, y, p.z)
        }).collect();
        for k in 1..pts.len() - 1 {
            self.tri(c, pts[0], pts[k], pts[k + 1], q.tone);
        }
    }

    fn tri(&mut self, c: &mut PixelCanvas, a: (f32, f32, f32), b: (f32, f32, f32), d: (f32, f32, f32), tone: Tone) {
        let minx = a.0.min(b.0).min(d.0).floor().max(0.0) as i32;
        let maxx = a.0.max(b.0).max(d.0).ceil().min(W as f32 - 1.0) as i32;
        let miny = a.1.min(b.1).min(d.1).floor().max(0.0) as i32;
        let maxy = a.1.max(b.1).max(d.1).ceil().min(H as f32 - 1.0) as i32;
        let area = (b.0 - a.0) * (d.1 - a.1) - (b.1 - a.1) * (d.0 - a.0);
        if area.abs() < 1e-3 {
            return;
        }
        let (ia, ib, id) = (1.0 / a.2, 1.0 / b.2, 1.0 / d.2);
        for y in miny..=maxy {
            for x in minx..=maxx {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let w0 = ((b.0 - px) * (d.1 - py) - (b.1 - py) * (d.0 - px)) / area;
                let w1 = ((d.0 - px) * (a.1 - py) - (d.1 - py) * (a.0 - px)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let z = 1.0 / (w0 * ia + w1 * ib + w2 * id);
                let col = self.shade(tone, z, x, y, 0.0).unwrap_or(BG);
                self.plot(c, x, y, z, col);
            }
        }
    }

    pub fn draw(&mut self, c: &mut PixelCanvas, p: &Prims) {
        for q in &p.quads {
            self.quad(c, q);
        }
        for Line { a, b, tone, thick } in &p.lines {
            self.line(c, *a, *b, *tone, *thick);
        }
    }

    /// A glowing dot (lamps, boats, sparks), visible at any distance.
    pub fn dot(&mut self, c: &mut PixelCanvas, p: Vec3, col: Color, r: i32) {
        if let Some((x, y, z)) = self.project(p) {
            let (x, y) = (x.round() as i32, y.round() as i32);
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx * dx + dy * dy <= r * r + r {
                        self.plot(c, x + dx, y + dy, z - 0.2, col);
                    }
                }
            }
        }
    }
}
