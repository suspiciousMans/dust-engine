//! Distance-based level-of-detail selection and far-distance helpers.
//!
//! GL-free and generic: give it thresholds and a distance, get a level. Used
//! by terrain chunks, and by games that draw giant landmarks which must stay
//! visible from anywhere (see [`Landmark`]).

use glam::Vec3;

/// Index of the detail level for `distance`: the number of `thresholds` it has
/// passed. `thresholds` must be ascending; `thresholds[0]` is where LOD 0
/// ends. A distance exactly on a threshold stays at the finer level.
pub fn select_level(distance: f32, thresholds: &[f32]) -> usize {
    thresholds.iter().take_while(|&&t| distance > t).count()
}

/// Like [`select_level`] but with hysteresis: `current` is only left once the
/// distance is `margin` past the threshold, so a camera hovering on a border
/// does not flicker between two meshes.
pub fn select_level_hysteresis(
    distance: f32,
    thresholds: &[f32],
    current: usize,
    margin: f32,
) -> usize {
    let wanted = select_level(distance, thresholds);
    if wanted == current {
        return current;
    }
    // Moving coarser: need to be `margin` beyond the boundary we cross.
    // Moving finer: need to be `margin` inside it.
    let boundary = if wanted > current {
        thresholds.get(current).copied()
    } else {
        thresholds.get(wanted).copied()
    };
    match boundary {
        Some(b) if wanted > current && distance < b + margin => current,
        Some(b) if wanted < current && distance > b - margin => current,
        _ => wanted,
    }
}

/// A huge object (a giant sword, a spear holding up a mountain) that must be
/// readable as a silhouette from anywhere in the world.
///
/// Beyond the camera's far plane, geometry vanishes. A landmark instead
/// reports a *pulled-in* draw position along the same view ray, scaled so it
/// subtends the same angle, so it never clips and never pops. `fog_cap`
/// limits how much fog may swallow it, so it stays a dark shape against the
/// sky instead of fading to nothing.
#[derive(Clone, Copy, Debug)]
pub struct Landmark {
    pub position: Vec3,
    /// Uniform scale of the real object.
    pub scale: f32,
    /// Maximum fog factor (0..1) the draw may receive; < 1 keeps it visible.
    pub fog_cap: f32,
}

/// Where and how large to actually draw a landmark.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LandmarkDraw {
    pub position: Vec3,
    pub scale: f32,
    pub fog_cap: f32,
    /// True when the landmark was pulled in to fit inside the far plane.
    pub impostor: bool,
}

impl Landmark {
    pub fn new(position: Vec3, scale: f32) -> Self {
        Self { position, scale, fog_cap: 0.85 }
    }

    /// Resolves the draw transform for a camera at `eye` with far plane `far`
    /// (`margin` of the far plane is kept free so it never grazes the clip).
    pub fn resolve(&self, eye: Vec3, far: f32) -> LandmarkDraw {
        let to = self.position - eye;
        let dist = to.length();
        let limit = far * 0.9;
        if dist <= limit || dist < 1e-3 {
            return LandmarkDraw {
                position: self.position,
                scale: self.scale,
                fog_cap: self.fog_cap,
                impostor: false,
            };
        }
        let k = limit / dist;
        LandmarkDraw {
            position: eye + to * k,
            scale: self.scale * k,
            fog_cap: self.fog_cap,
            impostor: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_follow_thresholds() {
        let t = [10.0, 30.0, 90.0];
        assert_eq!(select_level(0.0, &t), 0);
        assert_eq!(select_level(10.0, &t), 0);
        assert_eq!(select_level(10.1, &t), 1);
        assert_eq!(select_level(500.0, &t), 3);
        assert_eq!(select_level(5.0, &[]), 0);
    }

    #[test]
    fn hysteresis_resists_flicker_at_the_border() {
        let t = [10.0];
        // Just past the border but inside the margin: stay fine.
        assert_eq!(select_level_hysteresis(10.5, &t, 0, 2.0), 0);
        // Well past: go coarse.
        assert_eq!(select_level_hysteresis(13.0, &t, 0, 2.0), 1);
        // Back just inside the border while coarse: stay coarse.
        assert_eq!(select_level_hysteresis(9.5, &t, 1, 2.0), 1);
        // Clearly inside: go fine again.
        assert_eq!(select_level_hysteresis(6.0, &t, 1, 2.0), 0);
    }

    #[test]
    fn near_landmark_is_untouched() {
        let l = Landmark::new(Vec3::new(0.0, 0.0, -100.0), 5.0);
        let d = l.resolve(Vec3::ZERO, 500.0);
        assert!(!d.impostor);
        assert_eq!(d.position, l.position);
        assert_eq!(d.scale, 5.0);
    }

    #[test]
    fn far_landmark_keeps_its_angular_size_inside_the_far_plane() {
        let l = Landmark::new(Vec3::new(0.0, 100.0, -4000.0), 200.0);
        let eye = Vec3::ZERO;
        let d = l.resolve(eye, 1000.0);
        assert!(d.impostor);
        let drawn_dist = (d.position - eye).length();
        assert!(drawn_dist <= 1000.0);
        // Same direction.
        let a = (l.position - eye).normalize();
        let b = (d.position - eye).normalize();
        assert!((a - b).length() < 1e-5);
        // Same apparent size: scale / distance is preserved.
        let before = l.scale / (l.position - eye).length();
        let after = d.scale / drawn_dist;
        assert!((before - after).abs() < 1e-6);
    }
}
