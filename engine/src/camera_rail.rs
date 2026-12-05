//! Camera rails: authored spline shots for slow cinematic push-ins, reveals
//! and cutscenes. A [`CameraRail`] is a list of keys (eye + look target); it
//! is sampled with a time and returns the camera pose.
//!
//! Pure math (Catmull-Rom through the keys, smoothstep ease), so it is
//! deterministic and unit-tested without a window.

use glam::Vec3;

#[derive(Clone, Copy, Debug)]
pub struct RailKey {
    pub eye: Vec3,
    pub target: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RailPose {
    pub eye: Vec3,
    pub target: Vec3,
}

#[derive(Clone, Debug)]
pub struct CameraRail {
    keys: Vec<RailKey>,
    pub duration: f32,
    /// Ease in/out over the whole shot (slow start and stop).
    pub ease: bool,
}

fn catmull(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    let (t2, t3) = (t * t, t * t * t);
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

impl CameraRail {
    pub fn new(keys: Vec<RailKey>, duration: f32) -> Self {
        assert!(!keys.is_empty(), "a rail needs at least one key");
        Self { keys, duration: duration.max(1e-3), ease: true }
    }

    /// Straight push-in/out between two poses.
    pub fn dolly(from: RailKey, to: RailKey, duration: f32) -> Self {
        Self::new(vec![from, to], duration)
    }

    pub fn is_finished(&self, time: f32) -> bool {
        time >= self.duration
    }

    /// Camera pose at `time` seconds (clamped to the shot).
    pub fn sample(&self, time: f32) -> RailPose {
        let mut u = (time / self.duration).clamp(0.0, 1.0);
        if self.ease {
            u = u * u * (3.0 - 2.0 * u);
        }
        let n = self.keys.len();
        if n == 1 {
            return RailPose { eye: self.keys[0].eye, target: self.keys[0].target };
        }
        let f = u * (n - 1) as f32;
        let i = (f.floor() as usize).min(n - 2);
        let local = f - i as f32;
        let k = |j: isize| self.keys[j.clamp(0, n as isize - 1) as usize];
        let (a, b, c, d) = (k(i as isize - 1), k(i as isize), k(i as isize + 1), k(i as isize + 2));
        RailPose {
            eye: catmull(a.eye, b.eye, c.eye, d.eye, local),
            target: catmull(a.target, b.target, c.target, d.target, local),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(x: f32) -> RailKey {
        RailKey { eye: Vec3::new(x, 2.0, 10.0), target: Vec3::new(x, 2.0, 0.0) }
    }

    #[test]
    fn passes_through_every_key() {
        let mut r = CameraRail::new(vec![key(0.0), key(5.0), key(8.0), key(20.0)], 6.0);
        r.ease = false;
        for (i, x) in [0.0, 5.0, 8.0, 20.0].iter().enumerate() {
            let p = r.sample(6.0 * i as f32 / 3.0);
            assert!((p.eye.x - x).abs() < 1e-3, "key {i}: {}", p.eye.x);
        }
    }

    #[test]
    fn time_is_clamped() {
        let r = CameraRail::dolly(key(0.0), key(10.0), 4.0);
        assert_eq!(r.sample(-3.0), r.sample(0.0));
        assert_eq!(r.sample(99.0), r.sample(4.0));
        assert!(r.is_finished(4.0) && !r.is_finished(3.9));
    }

    #[test]
    fn ease_starts_slower_than_linear() {
        let mut lin = CameraRail::dolly(key(0.0), key(10.0), 4.0);
        lin.ease = false;
        let eased = CameraRail::dolly(key(0.0), key(10.0), 4.0);
        assert!(eased.sample(0.5).eye.x < lin.sample(0.5).eye.x);
        assert!((eased.sample(2.0).eye.x - 5.0).abs() < 1e-3); // midpoint matches
    }

    #[test]
    fn single_key_is_a_fixed_shot() {
        let r = CameraRail::new(vec![key(3.0)], 1.0);
        assert_eq!(r.sample(0.0), r.sample(1.0));
    }
}
