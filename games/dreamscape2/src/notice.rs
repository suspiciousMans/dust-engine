//! The giants out in the fog notice a dreamer who stands still, and a dreamer who stares
//! at one. This is the slow state behind that: no drawing, no clocks but `dt`.

/// Seconds of standing still before a giant stops drifting and turns to look.
pub const STILL_AFTER: f32 = 3.0;
/// How wide the stare is: the cosine of the angle between where you look and the giant.
pub const STARE_COS: f32 = 0.93;

#[derive(Clone, Copy, Default, Debug)]
pub struct Attention {
    /// 0 drifting past, 1 stopped and turned fully toward you.
    pub notice: f32,
    /// How long and how steadily you have looked at it, 0..1: it leans in and its eyes burn.
    pub gaze: f32,
    /// Seconds the giant has spent drifting (it does not advance while it watches).
    pub drift: f32,
}

/// Is the dreamer being still: no moving for a few seconds, or reading a note?
pub fn is_still(idle: f32, reading: bool) -> bool {
    reading || idle >= STILL_AFTER
}

/// Is the camera pointed at something `to` away (unit vectors, the view's `look`)?
pub fn is_staring(look: dust_engine::glam::Vec3, to: dust_engine::glam::Vec3) -> bool {
    look.normalize_or_zero().dot(to.normalize_or_zero()) >= STARE_COS
}

impl Attention {
    /// Advance by `dt`. `still`: the dreamer is standing still or reading. `staring`: the camera
    /// is on this giant.
    pub fn step(&mut self, dt: f32, still: bool, staring: bool) {
        let dt = dt.clamp(0.0, 0.25);
        // It turns to you in a couple of seconds, and loses interest a little quicker.
        let to = if still { 1.0 } else { 0.0 };
        let rate = if still { 0.45 } else { 0.7 };
        self.notice += (to - self.notice) * (1.0 - (-dt * rate * 2.0).exp());
        // Only a giant that has noticed you returns the stare. It takes about ten seconds to come
        // all the way in, and a few to sink back into the fog.
        if staring && self.notice > 0.6 {
            self.gaze = (self.gaze + dt / 10.0).min(1.0);
        } else {
            self.gaze = (self.gaze - dt / 4.0).max(0.0);
        }
        self.drift += dt * (1.0 - self.notice);
    }
    /// How close it has leant, eased.
    pub fn lean(&self) -> f32 {
        self.gaze * self.gaze * (3.0 - 2.0 * self.gaze)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dust_engine::glam::Vec3;

    fn run(a: &mut Attention, secs: f32, still: bool, staring: bool) {
        for _ in 0..(secs * 60.0) as i32 {
            a.step(1.0 / 60.0, still, staring);
        }
    }

    #[test]
    fn stillness_needs_a_few_seconds_or_a_note() {
        assert!(!is_still(1.0, false));
        assert!(is_still(3.5, false));
        assert!(is_still(0.0, true));
    }

    #[test]
    fn it_stops_drifting_and_turns_when_you_stand_still() {
        let mut a = Attention::default();
        run(&mut a, 2.0, false, false);
        let moving = a.drift;
        assert!(moving > 1.9 && a.notice < 0.01);
        run(&mut a, 6.0, true, false);
        assert!(a.notice > 0.9, "notice {}", a.notice);
        let d = a.drift;
        run(&mut a, 5.0, true, false);
        assert!(a.drift - d < 0.1, "still drifting");
        // You move on: it lets go and drifts again.
        run(&mut a, 6.0, false, false);
        assert!(a.notice < 0.1);
    }

    #[test]
    fn a_long_stare_leans_it_in_and_looking_away_sinks_it_back() {
        let mut a = Attention::default();
        run(&mut a, 5.0, true, true);
        let early = a.lean();
        assert!(early > 0.0 && early < 0.6, "{early}");
        run(&mut a, 8.0, true, true);
        assert!(a.gaze > 0.99);
        run(&mut a, 6.0, true, false);
        assert!(a.gaze < 0.05, "{}", a.gaze);
    }

    #[test]
    fn staring_at_something_unaware_does_nothing() {
        let mut a = Attention::default();
        run(&mut a, 10.0, false, true);
        assert_eq!(a.gaze, 0.0);
    }

    #[test]
    fn staring_is_a_narrow_cone() {
        assert!(is_staring(Vec3::Z, Vec3::new(0.1, 0.0, 1.0)));
        assert!(!is_staring(Vec3::Z, Vec3::new(1.0, 0.0, 1.0)));
    }
}
