//! Quiet guidance toward the one current goal: the geometry of the glowing thread laid on
//! the ground, and the maths of the hum that pans and swells as you near it. Pure functions;
//! the scene draws the thread and the audio module plays the hum.

use crate::dream::{Grid, CELL};
use dust_engine::glam::{Vec2, Vec3};

/// The thread fades out this far from the dreamer (metres).
pub const THREAD_LEN: f32 = 22.0;
/// Spacing of the points the thread is drawn at.
pub const THREAD_STEP: f32 = 1.1;

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where `to` lies relative to the camera, as an angle around the vertical: 0 dead ahead,
/// positive to the right, +-pi behind. `fwd` and the points are on the ground plane (x, z).
pub fn rel_angle(fwd: Vec2, from: Vec2, to: Vec2) -> f32 {
    let f = fwd.try_normalize().unwrap_or(Vec2::new(0.0, -1.0));
    let d = to - from;
    if d.length_squared() < 1e-6 {
        return 0.0;
    }
    let right = Vec2::new(-f.y, f.x);
    d.dot(right).atan2(d.dot(f))
}

/// 0 while the goal is in front of you, rising to 1 as you turn your back on it.
pub fn away(rel: f32) -> f32 {
    smooth(1.0, 2.4, rel.abs())
}

/// What the hum should do: where it sits (-1 left .. 1 right), how loud, and how clear.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hum {
    pub pan: f32,
    /// The low, soft body of the hum.
    pub gain: f32,
    /// The airy upper partials: they open up as you near it and face it.
    pub clear: f32,
}

pub fn hum(rel: f32, dist: f32) -> Hum {
    let facing = 0.5 + 0.5 * rel.cos();
    let near = 1.0 / (1.0 + (dist / 16.0).powi(2));
    // At the goal itself it settles instead of droning in your ear.
    let arrive = 0.7 + 0.3 * smooth(2.0, 6.0, dist);
    Hum {
        pan: (rel.sin() * 0.92).clamp(-1.0, 1.0),
        gain: (0.1 + 0.5 * near * (0.55 + 0.45 * facing)) * arrive,
        clear: near.powf(0.8) * facing * facing * arrive,
    }
}

/// The walkable route from `from` to `to` as points on the ground (cell centres), without
/// the start; empty when either is off the floor or they are not connected.
pub fn route(grid: &Grid, from: Vec3, to: Vec3) -> Vec<Vec3> {
    let cell = |p: Vec3| ((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32);
    let (a, b) = (cell(from), cell(to));
    if a.0 < 0 || a.1 < 0 || b.0 < 0 || b.1 < 0 || !grid.floor(a.0, a.1) || !grid.floor(b.0, b.1) {
        return vec![];
    }
    let (a, b) = ((a.0 as usize, a.1 as usize), (b.0 as usize, b.1 as usize));
    if a.0 >= grid.w || a.1 >= grid.h || b.0 >= grid.w || b.1 >= grid.h {
        return vec![];
    }
    grid.path(a, b).map_or(vec![], |p| p.into_iter().skip(1).map(|c| Vec3::new((c.0 as f32 + 0.5) * CELL, from.y, (c.1 as f32 + 0.5) * CELL)).collect())
}

fn chaikin(p: &[Vec3]) -> Vec<Vec3> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let mut out = vec![p[0]];
    for w in p.windows(2) {
        out.push(w[0] * 0.75 + w[1] * 0.25);
        out.push(w[0] * 0.25 + w[1] * 0.75);
    }
    out.push(*p.last().unwrap());
    out
}

/// The thread: from `from` along `route` (if any) to `goal`, smoothed, cut off at `len`
/// metres and resampled every `step`. Each point carries its distance along the thread.
pub fn thread_points(from: Vec3, route: &[Vec3], goal: Vec3, len: f32, step: f32) -> Vec<(Vec3, f32)> {
    let mut line = vec![from];
    for &r in route {
        // Drop the first centres if they are behind the dreamer's feet.
        if (r - *line.last().unwrap()).length() > 0.6 {
            line.push(r);
        }
    }
    if (goal - *line.last().unwrap()).length() > 0.3 {
        line.push(goal);
    }
    let mut line = chaikin(&chaikin(&line));
    // Keep the thread at a steady height: the ground is where the route runs.
    for p in line.iter_mut() {
        p.y = from.y;
    }
    // Resample by arc length.
    let mut out = vec![(line[0], 0.0)];
    let (mut run, mut next) = (0.0f32, step);
    for w in line.windows(2) {
        let seg = (w[1] - w[0]).length();
        if seg < 1e-5 {
            continue;
        }
        while next <= run + seg && next <= len {
            out.push((w[0].lerp(w[1], (next - run) / seg), next));
            next += step;
        }
        run += seg;
        if run >= len {
            break;
        }
    }
    out
}

/// A traveling mote's place along a thread of `total` metres at time `t`: they stream
/// from the dreamer toward the goal, each on its own phase.
pub fn mote_at(k: usize, n: usize, t: f32, total: f32) -> f32 {
    let u = (t * 0.11 + k as f32 / n.max(1) as f32).fract();
    u * total
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dream::{Cell, Grid};

    #[test]
    fn angle_is_signed_by_side() {
        let f = Vec2::new(0.0, -1.0); // looking along -z: right is +x
        let o = Vec2::ZERO;
        assert!(rel_angle(f, o, Vec2::new(0.0, -5.0)).abs() < 1e-4);
        assert!(rel_angle(f, o, Vec2::new(5.0, 0.0)) > 1.4);
        assert!(rel_angle(f, o, Vec2::new(-5.0, 0.0)) < -1.4);
        assert!(rel_angle(f, o, Vec2::new(0.0, 5.0)).abs() > 3.1);
        // Turn to face +x: now +z is on the right.
        assert!(rel_angle(Vec2::X, o, Vec2::new(0.0, 5.0)) > 1.4);
    }

    #[test]
    fn hum_pans_toward_the_goal() {
        let right = hum(1.2, 20.0);
        let left = hum(-1.2, 20.0);
        let ahead = hum(0.0, 20.0);
        assert!(right.pan > 0.6 && left.pan < -0.6 && ahead.pan.abs() < 1e-4);
        assert!((right.pan + left.pan).abs() < 1e-4);
    }

    #[test]
    fn hum_is_louder_nearer_and_clearer_when_facing() {
        for rel in [0.0f32, 0.8, 2.0, 3.1] {
            assert!(hum(rel, 8.0).gain > hum(rel, 40.0).gain, "rel {rel}");
            assert!(hum(rel, 8.0).clear > hum(rel, 40.0).clear, "rel {rel}");
        }
        assert!(hum(0.0, 15.0).gain > hum(3.1, 15.0).gain);
        assert!(hum(0.0, 15.0).clear > hum(3.1, 15.0).clear * 3.0);
        // Always a little audible, never over the top, and settles at the goal.
        for d in [0.0f32, 1.0, 5.0, 30.0, 200.0] {
            for rel in [0.0f32, 1.5, 3.14] {
                let h = hum(rel, d);
                assert!(h.gain >= 0.05 && h.gain <= 0.65 && (0.0..=1.0).contains(&h.clear) && h.pan.abs() <= 1.0, "{h:?}");
            }
        }
        assert!(hum(0.0, 0.5).gain < hum(0.0, 6.0).gain);
    }

    #[test]
    fn away_rises_as_you_turn_your_back() {
        assert_eq!(away(0.0), 0.0);
        assert_eq!(away(0.7), 0.0);
        assert!(away(1.8) > 0.3 && away(1.8) < 0.8);
        assert_eq!(away(3.0), 1.0);
        assert_eq!(away(-3.0), 1.0);
    }

    #[test]
    fn the_thread_leads_from_you_and_fades_out_at_its_length() {
        let from = Vec3::new(2.0, 0.6, 2.0);
        let far = Vec3::new(80.0, 0.6, 2.0);
        let p = thread_points(from, &[], far, THREAD_LEN, THREAD_STEP);
        assert_eq!(p[0].0, from);
        let last = p.last().unwrap();
        assert!(last.1 <= THREAD_LEN && last.1 > THREAD_LEN - 2.0 * THREAD_STEP, "{}", last.1);
        assert!(p.windows(2).all(|w| w[1].1 > w[0].1));
        // Points keep going toward the goal.
        assert!(p.iter().all(|(q, _)| q.x >= from.x - 1e-3));
    }

    #[test]
    fn a_near_goal_ends_the_thread_at_the_goal() {
        let from = Vec3::new(0.0, 0.6, 0.0);
        let goal = Vec3::new(6.0, 0.6, 0.0);
        let p = thread_points(from, &[], goal, THREAD_LEN, THREAD_STEP);
        assert!(p.last().unwrap().1 <= 6.01 && p.last().unwrap().1 > 4.5);
    }

    #[test]
    fn the_thread_follows_the_walk_around_a_wall() {
        // A U-shaped corridor: floor everywhere except a wall in the middle column.
        let mut g = Grid::new(7, 5, Cell::Floor);
        for z in 0..4 {
            g.set(3, z, Cell::Wall);
        }
        let from = Vec3::new(2.0 * CELL + 1.0, 0.6, 1.0);
        let goal = Vec3::new(5.0 * CELL + 1.0, 0.6, 1.0);
        let r = route(&g, from, goal);
        assert!(!r.is_empty());
        let p = thread_points(from, &r, goal, 60.0, THREAD_STEP);
        // The thread dips down to the gap at z = 4 instead of cutting through the wall.
        assert!(p.iter().any(|(q, _)| q.z > 3.5 * CELL), "thread never went round");
        // And none of its points sit inside the wall column's body.
        assert!(p.iter().all(|(q, _)| !((3.0 * CELL..4.0 * CELL).contains(&q.x) && q.z < 3.5 * CELL)), "thread cuts the wall");
    }

    #[test]
    fn motes_stay_on_the_thread() {
        for k in 0..6 {
            for t in [0.0f32, 3.3, 41.0] {
                let s = mote_at(k, 6, t, 17.0);
                assert!((0.0..17.0).contains(&s));
            }
        }
    }
}
