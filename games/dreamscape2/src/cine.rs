//! The flashback camera: a smooth spline sweep through the place a note was
//! found, out of the player's view and back into it.

use dust_engine::glam::Vec3;

pub const SECS: f32 = 3.8;

/// Catmull-Rom between `p1` and `p2`.
pub fn catmull(p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, t: f32) -> Vec3 {
    let (t2, t3) = (t * t, t * t * t);
    0.5 * ((2.0 * p1) + (-p0 + p2) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2 + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

/// A point `u` (0..=1) of the way along a chain of points (end points repeated).
pub fn sample(pts: &[Vec3], u: f32) -> Vec3 {
    match pts.len() {
        0 => return Vec3::ZERO,
        1 => return pts[0],
        _ => {}
    }
    let segs = pts.len() - 1;
    let x = u.clamp(0.0, 1.0) * segs as f32;
    let i = (x.floor() as usize).min(segs - 1);
    let t = x - i as f32;
    let at = |k: isize| pts[k.clamp(0, segs as isize) as usize];
    catmull(at(i as isize - 1), at(i as isize), at(i as isize + 1), at(i as isize + 2), t)
}

fn smooth(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

#[derive(Clone, Debug)]
pub struct Cine {
    pub pos: Vec<Vec3>,
    pub look: Vec<Vec3>,
}

impl Cine {
    /// Out of the view at `cam_pos`/`cam_target`, round the place at `spot`,
    /// and back to where it began.
    pub fn flashback(cam_pos: Vec3, cam_target: Vec3, spot: Vec3) -> Cine {
        let away = Vec3::new(cam_pos.x - spot.x, 0.0, cam_pos.z - spot.z);
        let a0 = if away.length() > 0.01 { away.z.atan2(away.x) } else { 0.0 };
        let ring = |k: usize, r: f32, h: f32| {
            let a = a0 + k as f32 * 1.15;
            spot + Vec3::new(a.cos() * r, h, a.sin() * r)
        };
        let pos = vec![cam_pos, ring(0, 10.0, 6.0), ring(1, 6.5, 3.0), ring(2, 4.2, 1.7), ring(3, 5.5, 2.6), ring(4, 9.0, 5.5), cam_pos];
        let focus = |dy: f32, dx: f32| spot + Vec3::new(dx, dy, 0.0);
        let look = vec![cam_target, focus(1.0, 0.0), focus(1.1, 0.4), focus(0.9, 0.0), focus(1.3, -0.4), focus(1.0, 0.0), cam_target];
        Cine { pos, look }
    }

    /// Camera position and target `secs` into the sweep.
    pub fn at(&self, secs: f32) -> (Vec3, Vec3) {
        let u = smooth(secs / SECS);
        (sample(&self.pos, u), sample(&self.look, u))
    }
}

/// Black bars as a share of the screen height at `secs` (slide in, hold, slide out).
pub fn bars(secs: f32) -> f32 {
    let k = (secs / 0.5).min((SECS - secs) / 0.5).clamp(0.0, 1.0);
    0.11 * smooth(k)
}

/// How much sepia is on at `secs`.
pub fn sepia_at(secs: f32) -> f32 {
    smooth((secs / 0.6).min((SECS - secs) / 0.6))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cine() -> Cine {
        Cine::flashback(Vec3::new(20.0, 9.0, 30.0), Vec3::new(10.0, 1.8, 20.0), Vec3::new(8.0, 0.0, 18.0))
    }

    #[test]
    fn the_sweep_starts_and_ends_at_the_players_view() {
        let c = cine();
        let (p0, t0) = c.at(0.0);
        let (p1, t1) = c.at(SECS);
        assert!((p0 - Vec3::new(20.0, 9.0, 30.0)).length() < 1e-3);
        assert!((t0 - Vec3::new(10.0, 1.8, 20.0)).length() < 1e-3);
        assert!((p1 - p0).length() < 1e-3 && (t1 - t0).length() < 1e-3);
    }

    #[test]
    fn it_passes_close_to_the_place_and_looks_at_it() {
        let c = cine();
        let spot = Vec3::new(8.0, 0.0, 18.0);
        let mut nearest = f32::MAX;
        for i in 0..=100 {
            let (p, t) = c.at(SECS * i as f32 / 100.0);
            nearest = nearest.min((p - spot).length());
            if (0.35..0.65).contains(&(i as f32 / 100.0)) {
                assert!((t - spot).length() < 3.0, "looking away from the place mid-sweep");
            }
        }
        assert!(nearest < 6.5, "never got near: {nearest}");
    }

    #[test]
    fn it_never_jumps() {
        let c = cine();
        let mut last = c.at(0.0).0;
        for i in 1..=400 {
            let p = c.at(SECS * i as f32 / 400.0).0;
            assert!((p - last).length() < 1.5, "jump of {} at {i}", (p - last).length());
            last = p;
        }
    }

    #[test]
    fn the_camera_stays_above_the_ground() {
        let c = cine();
        for i in 0..=200 {
            assert!(c.at(SECS * i as f32 / 200.0).0.y > 0.5);
        }
    }

    #[test]
    fn bars_slide_in_and_out_and_sepia_follows() {
        assert_eq!(bars(0.0), 0.0);
        assert!(bars(SECS * 0.5) > 0.1);
        assert!(bars(SECS - 0.01) < 0.01);
        assert!(sepia_at(SECS * 0.5) > 0.99);
        assert!(sepia_at(0.0) < 0.01);
    }

    #[test]
    fn spline_passes_through_its_points() {
        let pts = [Vec3::ZERO, Vec3::X, Vec3::new(1.0, 1.0, 0.0), Vec3::new(2.0, 1.0, 1.0)];
        for (i, p) in pts.iter().enumerate() {
            let u = i as f32 / (pts.len() - 1) as f32;
            assert!((sample(&pts, u) - *p).length() < 1e-4);
        }
    }
}
