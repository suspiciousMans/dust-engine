//! The orbit camera over the valley, and picking the ground under the mouse.

use dust_engine::glam::{Mat4, Vec2, Vec3, Vec4};

use crate::map::{Map, H, TILE, W};

#[derive(Clone, Copy, Debug)]
pub struct Cam {
    pub eye: Vec3,
    pub target: Vec3,
    pub fov: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Rig {
    /// World x, z the camera looks at.
    pub focus: Vec2,
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub fov: f32,
}

pub const MIN_DIST: f32 = 14.0;
pub const MAX_DIST: f32 = 78.0;

impl Rig {
    pub fn new(focus: Vec2) -> Self {
        Self { focus, yaw: 0.0, pitch: 0.92, dist: 42.0, fov: 50.0 }
    }

    pub fn clamp(&mut self) {
        self.dist = self.dist.clamp(MIN_DIST, MAX_DIST);
        self.pitch = self.pitch.clamp(0.45, 1.35);
        self.focus.x = self.focus.x.clamp(8.0, W as f32 * TILE - 8.0);
        self.focus.y = self.focus.y.clamp(8.0, H as f32 * TILE - 8.0);
        self.yaw = self.yaw.rem_euclid(std::f32::consts::TAU);
    }

    /// Move the focus by screen-relative amounts (right, up) in world units.
    pub fn pan(&mut self, right: f32, up: f32) {
        let (s, c) = self.yaw.sin_cos();
        // Camera looks along -forward; "up" on screen is away from the camera.
        let fwd = Vec2::new(-s, -c);
        let rgt = Vec2::new(c, -s);
        self.focus += rgt * right + fwd * up;
        self.clamp();
    }

    pub fn pose(&self, map: &Map) -> Cam {
        let gy = map.height_at(self.focus.x, self.focus.y);
        let target = Vec3::new(self.focus.x, gy, self.focus.y);
        let dir = Vec3::new(self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), self.yaw.cos() * self.pitch.cos());
        Cam { eye: target + dir * self.dist, target, fov: self.fov }
    }
}

pub fn view_proj(cam: &Cam, aspect: f32) -> Mat4 {
    Mat4::perspective_rh_gl(cam.fov.to_radians(), aspect, 0.5, 400.0) * Mat4::look_at_rh(cam.eye, cam.target, Vec3::Y)
}

/// The ground point under normalized device coords (-1..1), refined against the heightfield.
pub fn pick(cam: &Cam, aspect: f32, ndc: Vec2, map: &Map) -> Option<Vec2> {
    let inv = view_proj(cam, aspect).inverse();
    let a = inv * Vec4::new(ndc.x, ndc.y, -1.0, 1.0);
    let b = inv * Vec4::new(ndc.x, ndc.y, 1.0, 1.0);
    let (a, b) = (a.truncate() / a.w, b.truncate() / b.w);
    let dir = (b - a).normalize_or_zero();
    if dir.y >= -0.01 {
        return None;
    }
    let mut y = cam.target.y;
    let mut p = Vec3::ZERO;
    for _ in 0..5 {
        let t = (y - a.y) / dir.y;
        p = a + dir * t;
        y = map.height_at(p.x, p.z);
    }
    Some(Vec2::new(p.x, p.z))
}

/// Project a world point to pixel-ish normalized coords (0..1 across, 0..1 down); None if behind.
pub fn project(cam: &Cam, aspect: f32, p: Vec3) -> Option<Vec2> {
    let c = view_proj(cam, aspect) * Vec4::new(p.x, p.y, p.z, 1.0);
    if c.w <= 0.1 {
        return None;
    }
    let n = c.truncate() / c.w;
    Some(Vec2::new(n.x * 0.5 + 0.5, 0.5 - n.y * 0.5))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picking_the_centre_finds_the_focus() {
        let map = Map::generate();
        let mut rig = Rig::new(Vec2::new(62.0, 84.0));
        rig.yaw = 0.7;
        let cam = rig.pose(&map);
        let p = pick(&cam, 16.0 / 9.0, Vec2::ZERO, &map).unwrap();
        assert!(p.distance(rig.focus) < 1.0, "{p:?} vs {:?}", rig.focus);
    }

    #[test]
    fn panning_is_relative_to_the_view() {
        let mut r = Rig::new(Vec2::new(60.0, 60.0));
        r.yaw = 0.0;
        r.pan(0.0, 5.0);
        assert!(r.focus.y < 60.0, "up moves away from the camera (toward -z)");
        let mut r = Rig::new(Vec2::new(60.0, 60.0));
        r.yaw = std::f32::consts::FRAC_PI_2;
        r.pan(5.0, 0.0);
        assert!(r.focus.y < 60.0 - 4.0);
    }

    #[test]
    fn project_roundtrips_the_centre() {
        let map = Map::generate();
        let rig = Rig::new(Vec2::new(62.0, 84.0));
        let cam = rig.pose(&map);
        let p = project(&cam, 1.5, cam.target).unwrap();
        assert!((p.x - 0.5).abs() < 0.01 && (p.y - 0.5).abs() < 0.01);
    }
}
