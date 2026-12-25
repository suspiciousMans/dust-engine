//! The Gray Man, after LSD Dream Emulator: now and then a tall gray figure shows up at the edge
//! of a dream and walks toward you, slowly, through anything. He does no harm you can see, but if he
//! reaches you the rest of the night will not be remembered: no flashbacks, no postcards, a blank page.

use crate::rng::Rng;
use dust_engine::glam::Vec3;

/// How often he comes, past the first dreams of a night (never in nightmares).
pub const CHANCE: f32 = 0.12;
/// Walking pace: a little slower than you walk, so you can always get away.
pub const SPEED: f32 = 1.6;
/// He gives up after this long, or if you get this far from him.
pub const PATIENCE: f32 = 45.0;
pub const LOSE_AT: f32 = 45.0;
/// Close enough to touch.
pub const TOUCH: f32 = 1.1;

#[derive(Clone, Debug)]
pub struct GrayMan {
    pub pos: Vec3,
    /// Seconds since he appeared.
    pub t: f32,
    /// Fading out (after a touch or when he gives up), seconds left.
    pub fade: Option<f32>,
}

/// When (seconds into the dream) he will come to this dream, if at all.
pub fn plan(seed: u64, depth: u32, nightmare: bool) -> Option<f32> {
    if nightmare || depth < 2 {
        return None;
    }
    if std::env::var("DREAMSCAPE_GRAY").is_ok() {
        return Some(1.0);
    }
    let mut r = Rng::new(seed ^ 0x6A_7E_11);
    r.chance(CHANCE).then(|| 25.0 + r.below(50) as f32)
}

/// Where he stands when he appears: behind you, far enough off to be a shape in the fog.
pub fn arrive(player: Vec3, facing: dust_engine::glam::Vec2) -> Vec3 {
    let mut back = if facing.length() > 0.1 { -facing.normalize() } else { dust_engine::glam::Vec2::new(0.0, 1.0) };
    // Debug: DREAMSCAPE_GRAY=front stands him ahead of you, for screenshots.
    if std::env::var("DREAMSCAPE_GRAY").map_or(false, |v| v == "front") {
        back = -back * 0.6;
    }
    Vec3::new(player.x + back.x * 16.0, 0.0, player.z + back.y * 16.0)
}

pub enum Step {
    Walking,
    Touched,
    Gone,
}

impl GrayMan {
    pub fn new(pos: Vec3) -> GrayMan {
        GrayMan { pos, t: 0.0, fade: None }
    }

    /// Walk toward the dreamer; say if he touched you or is finished.
    pub fn step(&mut self, player: Vec3, dt: f32) -> Step {
        self.t += dt;
        if let Some(f) = self.fade.as_mut() {
            *f -= dt;
            return if *f <= 0.0 { Step::Gone } else { Step::Walking };
        }
        let to = Vec3::new(player.x - self.pos.x, 0.0, player.z - self.pos.z);
        let d = to.length();
        if d < TOUCH {
            self.fade = Some(0.6);
            return Step::Touched;
        }
        if self.t > PATIENCE || d > LOSE_AT {
            self.fade = Some(2.0);
            return Step::Walking;
        }
        self.pos += to / d * (SPEED * dt).min(d);
        Step::Walking
    }

    /// How solid he looks, 0..1 (he fades in, and out).
    pub fn alpha(&self) -> f32 {
        let fade = self.fade.map_or(1.0, |f| (f / 0.6).clamp(0.0, 1.0));
        (self.t / 3.0).clamp(0.0, 1.0) * fade
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn he_is_rare_and_never_in_nightmares_or_the_first_dream() {
        let n = (0..1000u64).filter(|s| plan(*s, 3, false).is_some()).count();
        assert!((60..200).contains(&n), "{n}");
        assert!((0..200u64).all(|s| plan(s, 5, true).is_none() && plan(s, 1, false).is_none()));
    }

    #[test]
    fn standing_still_he_reaches_you_and_running_he_cannot() {
        let mut g = GrayMan::new(Vec3::new(10.0, 0.0, 0.0));
        let mut touched = false;
        for _ in 0..400 {
            if let Step::Touched = g.step(Vec3::ZERO, 0.05) {
                touched = true;
                break;
            }
        }
        assert!(touched);
        let mut g = GrayMan::new(Vec3::new(10.0, 0.0, 0.0));
        let mut me = Vec3::ZERO;
        for _ in 0..400 {
            me.x -= 4.0 * 0.05;
            assert!(!matches!(g.step(me, 0.05), Step::Touched));
        }
    }
}
