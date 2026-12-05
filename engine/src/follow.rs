//! Party follow: companions trail the leader along the path the leader
//! actually walked (breadcrumbs), each a fixed distance further back, instead
//! of cutting corners straight toward the leader.
//!
//! Pure math, no ECS or GL. Typical use per frame:
//!
//! ```ignore
//! trail.record(leader_pos);
//! for (i, f) in followers.iter_mut().enumerate() {
//!     let slot = trail.point_behind(gap * (i + 1) as f32);
//!     f.pos = follow_step(f.pos, slot, dt, &FollowTuning::default());
//! }
//! ```

use std::collections::VecDeque;

use glam::Vec3;

/// The leader's recent path, newest point first.
#[derive(Clone, Debug)]
pub struct PartyTrail {
    points: VecDeque<Vec3>,
    /// A new breadcrumb is stored once the leader moved this far.
    pub min_step: f32,
    /// Total path length kept; older points are dropped.
    pub max_length: f32,
}

impl PartyTrail {
    pub fn new(start: Vec3, min_step: f32, max_length: f32) -> Self {
        let mut points = VecDeque::new();
        points.push_back(start);
        Self { points, min_step: min_step.max(0.01), max_length }
    }

    /// Newest point (the leader's last recorded position).
    pub fn head(&self) -> Vec3 {
        self.points[0]
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// Adds the leader's position if it moved far enough from the last one.
    pub fn record(&mut self, leader: Vec3) {
        if leader.distance(self.points[0]) >= self.min_step {
            self.points.push_front(leader);
            self.trim();
        }
    }

    fn trim(&mut self) {
        let mut total = 0.0;
        let mut keep = self.points.len();
        for i in 1..self.points.len() {
            total += self.points[i - 1].distance(self.points[i]);
            if total > self.max_length {
                keep = i + 1;
                break;
            }
        }
        self.points.truncate(keep.max(1));
    }

    /// The point `dist` along the path behind the head. If the path is
    /// shorter than `dist`, the oldest point is returned, so followers bunch
    /// up behind a leader who has barely moved rather than overlapping it.
    pub fn point_behind(&self, dist: f32) -> Vec3 {
        let mut remaining = dist.max(0.0);
        for i in 1..self.points.len() {
            let (a, b) = (self.points[i - 1], self.points[i]);
            let seg = a.distance(b);
            if seg >= remaining {
                return if seg < 1e-6 { a } else { a.lerp(b, remaining / seg) };
            }
            remaining -= seg;
        }
        *self.points.back().unwrap()
    }

    /// Forgets the path and restarts at `pos` (after a teleport).
    pub fn reset(&mut self, pos: Vec3) {
        self.points.clear();
        self.points.push_back(pos);
    }
}

/// How a follower closes on its slot.
#[derive(Clone, Copy, Debug)]
pub struct FollowTuning {
    /// Normal walking speed.
    pub speed: f32,
    /// Distance beyond which the follower runs at `speed * catch_up`.
    pub catch_up_dist: f32,
    pub catch_up: f32,
    /// Closer than this to the slot, the follower stands still.
    pub arrive_radius: f32,
}

impl Default for FollowTuning {
    fn default() -> Self {
        Self { speed: 3.2, catch_up_dist: 6.0, catch_up: 1.8, arrive_radius: 0.35 }
    }
}

/// Moves `pos` toward `slot` (horizontally; Y is left for the caller to snap
/// to the ground) and returns the new position. Never overshoots.
pub fn follow_step(pos: Vec3, slot: Vec3, dt: f32, t: &FollowTuning) -> Vec3 {
    let mut delta = slot - pos;
    delta.y = 0.0;
    let dist = delta.length();
    if dist <= t.arrive_radius {
        return pos;
    }
    let speed = if dist > t.catch_up_dist { t.speed * t.catch_up } else { t.speed };
    // Slow down smoothly over the last stretch so followers ease to a stop.
    let ease = ((dist - t.arrive_radius) / 1.5).clamp(0.25, 1.0);
    let step = (speed * ease * dt).min(dist - t.arrive_radius * 0.5).max(0.0);
    pos + delta / dist * step
}

/// Heading (radians about +Y, 0 = facing -Z like a default camera) for a
/// movement direction; `None` when the direction is ~zero.
pub fn heading_of(dir: Vec3) -> Option<f32> {
    let flat = Vec3::new(dir.x, 0.0, dir.z);
    (flat.length_squared() > 1e-8).then(|| (-flat.x).atan2(-flat.z))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walked_line() -> PartyTrail {
        let mut t = PartyTrail::new(Vec3::ZERO, 0.5, 100.0);
        for i in 1..=20 {
            t.record(Vec3::new(i as f32, 0.0, 0.0)); // east, 1 unit per record
        }
        t
    }

    #[test]
    fn records_only_after_min_step() {
        let mut t = PartyTrail::new(Vec3::ZERO, 1.0, 100.0);
        t.record(Vec3::new(0.3, 0.0, 0.0));
        assert_eq!(t.len(), 1);
        t.record(Vec3::new(1.2, 0.0, 0.0));
        assert_eq!(t.len(), 2);
    }

    #[test]
    fn point_behind_walks_back_along_the_path() {
        let t = walked_line();
        let p = t.point_behind(3.5);
        assert!((p - Vec3::new(16.5, 0.0, 0.0)).length() < 1e-4);
    }

    #[test]
    fn point_behind_follows_corners() {
        let mut t = PartyTrail::new(Vec3::ZERO, 0.5, 100.0);
        for i in 1..=10 {
            t.record(Vec3::new(i as f32, 0.0, 0.0));
        }
        for i in 1..=10 {
            t.record(Vec3::new(10.0, 0.0, i as f32));
        }
        // 14 back from the head (10,0,10): 10 along +Z leg, 4 along the X leg.
        let p = t.point_behind(14.0);
        assert!((p - Vec3::new(6.0, 0.0, 0.0)).length() < 1e-4);
    }

    #[test]
    fn short_path_returns_oldest_point() {
        let t = PartyTrail::new(Vec3::new(2.0, 0.0, 2.0), 0.5, 100.0);
        assert_eq!(t.point_behind(10.0), Vec3::new(2.0, 0.0, 2.0));
    }

    #[test]
    fn trail_length_is_bounded() {
        let mut t = PartyTrail::new(Vec3::ZERO, 0.5, 5.0);
        for i in 1..=100 {
            t.record(Vec3::new(i as f32, 0.0, 0.0));
        }
        assert!(t.len() <= 8, "kept {} points", t.len());
    }

    #[test]
    fn follower_converges_without_overshoot() {
        let tune = FollowTuning::default();
        let slot = Vec3::new(10.0, 0.0, 0.0);
        let mut p = Vec3::ZERO;
        for _ in 0..600 {
            let next = follow_step(p, slot, 1.0 / 60.0, &tune);
            assert!(next.x <= slot.x + 1e-4, "overshot");
            p = next;
        }
        assert!(p.distance(slot) <= tune.arrive_radius + 1e-3);
    }

    #[test]
    fn far_follower_runs_faster() {
        let tune = FollowTuning::default();
        let near = follow_step(Vec3::ZERO, Vec3::new(4.0, 0.0, 0.0), 0.1, &tune).x;
        let far = follow_step(Vec3::ZERO, Vec3::new(20.0, 0.0, 0.0), 0.1, &tune).x;
        assert!(far > near * 1.4);
    }

    #[test]
    fn heading_matches_axes() {
        assert!((heading_of(Vec3::new(0.0, 0.0, -1.0)).unwrap()).abs() < 1e-6);
        assert!((heading_of(Vec3::X).unwrap() + std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert!(heading_of(Vec3::Y).is_none());
    }
}
