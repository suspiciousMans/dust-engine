//! One run is one night. The dreams go down through the stages of sleep (light, deep,
//! REM) and come up toward waking, and the stage colours everything: the fog, the music
//! and how strange the dream is allowed to get. It is a pure function of how deep you
//! are and how long you have been in this dream, so saving and resuming change nothing.

/// The stages, in the order a night takes them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Stage {
    Light,
    Deep,
    Rem,
    Waking,
}

pub const ALL_STAGES: [Stage; 4] = [Stage::Light, Stage::Deep, Stage::Rem, Stage::Waking];

/// One night is this many dreams long (the next night starts light again).
pub const NIGHT: f32 = 4.5;
/// A dream counts for this much of the night once it has run for `DREAM_SECS`.
const DREAM_SHARE: f32 = 0.9;
pub const DREAM_SECS: f32 = 150.0;
/// Where each stage after the first begins, in dreams into the night.
const STARTS: [f32; 3] = [1.3, 2.4, 3.5];
/// Half the width of the blend across a boundary, in dreams (about 15 s of play).
const BLEND: f32 = 0.12;

impl Stage {
    pub fn name(self) -> &'static str {
        match self {
            Stage::Light => "LIGHT SLEEP",
            Stage::Deep => "DEEP SLEEP",
            Stage::Rem => "REM",
            Stage::Waking => "WAKING",
        }
    }
    /// The line under the stage's name on its card.
    pub fn line(self) -> &'static str {
        match self {
            Stage::Light => "the dream is thin and easy to leave",
            Stage::Deep => "the fog thickens; the dark is heavy",
            Stage::Rem => "now the dreams turn strange",
            Stage::Waking => "morning is leaking in at the edges",
        }
    }
    pub fn index(self) -> usize {
        self as usize
    }
}

/// How far into the night you are: 0 .. NIGHT, in dreams.
pub fn units(depth: u32, secs: f32) -> f32 {
    let into = (depth.max(1) - 1) as f32 + (secs / DREAM_SECS).clamp(0.0, 1.0) * DREAM_SHARE;
    into % NIGHT
}

pub fn stage_at(u: f32) -> Stage {
    let u = u.rem_euclid(NIGHT);
    if u < STARTS[0] {
        Stage::Light
    } else if u < STARTS[1] {
        Stage::Deep
    } else if u < STARTS[2] {
        Stage::Rem
    } else {
        Stage::Waking
    }
}

pub fn stage(depth: u32, secs: f32) -> Stage {
    stage_at(units(depth, secs))
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The stage you are leaving, the one you are entering, and how far across (0..1).
/// Away from a boundary both are the same stage.
pub fn blend(u: f32) -> (Stage, Stage, f32) {
    let u = u.rem_euclid(NIGHT);
    for (i, &b) in STARTS.iter().enumerate() {
        if (u - b).abs() < BLEND {
            return (ALL_STAGES[i], ALL_STAGES[i + 1], smooth(b - BLEND, b + BLEND, u));
        }
    }
    // The night's end rolls into the next night's light.
    let u2 = if u < BLEND { u + NIGHT } else { u };
    if (u2 - NIGHT).abs() < BLEND {
        return (Stage::Waking, Stage::Light, smooth(NIGHT - BLEND, NIGHT + BLEND, u2));
    }
    let s = stage_at(u);
    (s, s, 0.0)
}

/// What a stage does to the look of the dream.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Feel {
    /// Multiplies how far you can see in the fog.
    pub fog: f32,
    /// The fog takes this colour, this much (0..1).
    pub tint: [f32; 3],
    pub tint_k: f32,
    /// Overall brightness of the fog and the sky.
    pub light: f32,
    /// Extra warping of the dream's surfaces.
    pub warp: f32,
    /// How strange things are allowed to be, 0..1 (REM is 1).
    pub strange: f32,
}

fn feel_of(s: Stage, t: f32) -> Feel {
    match s {
        Stage::Light => Feel { fog: 1.0, tint: [0.0; 3], tint_k: 0.0, light: 1.0, warp: 0.0, strange: 0.0 },
        Stage::Deep => Feel { fog: 0.66, tint: [0.03, 0.05, 0.16], tint_k: 0.5, light: 0.72, warp: 0.0, strange: 0.0 },
        Stage::Rem => {
            // The fog's colour drifts between a bruised magenta and a sick teal.
            let k = 0.5 + 0.5 * (t * 0.17).sin();
            Feel { fog: 0.9, tint: [0.55 - 0.4 * k, 0.12 + 0.5 * k, 0.5 + 0.1 * k], tint_k: 0.55, light: 1.05, warp: 0.3, strange: 1.0 }
        }
        Stage::Waking => Feel { fog: 1.35, tint: [1.0, 0.82, 0.6], tint_k: 0.4, light: 1.25, warp: 0.0, strange: 0.0 },
    }
}

fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}

/// The look at `u` into the night, blended smoothly across stage boundaries.
pub fn feel(u: f32, t: f32) -> Feel {
    let (a, b, k) = blend(u);
    let (fa, fb) = (feel_of(a, t), feel_of(b, t));
    Feel {
        fog: lerp(fa.fog, fb.fog, k),
        tint: [lerp(fa.tint[0], fb.tint[0], k), lerp(fa.tint[1], fb.tint[1], k), lerp(fa.tint[2], fb.tint[2], k)],
        tint_k: lerp(fa.tint_k, fb.tint_k, k),
        light: lerp(fa.light, fb.light, k),
        warp: lerp(fa.warp, fb.warp, k),
        strange: lerp(fa.strange, fb.strange, k),
    }
}

/// How much likelier twists and turns are when the dream opens in this stage.
pub fn strange_bonus(depth: u32) -> f32 {
    if stage(depth, 0.0) == Stage::Rem { 0.25 } else if stage(depth, DREAM_SECS) == Stage::Rem { 0.12 } else { 0.0 }
}

/// A small phase of the moon for the HUD: how full it is (0 new .. 1 full), by stage.
pub fn moon(s: Stage) -> f32 {
    match s {
        Stage::Light => 0.35,
        Stage::Deep => 0.0,
        Stage::Rem => 0.7,
        Stage::Waking => 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_night_goes_light_deep_rem_waking() {
        let mut seen = vec![];
        for d in 1..=5 {
            for s in 0..=15 {
                let st = stage(d, s as f32 * 10.0);
                if seen.last() != Some(&st) {
                    seen.push(st);
                }
            }
        }
        assert_eq!(&seen[..4], &ALL_STAGES);
        // The next night begins light again.
        assert_eq!(seen[4], Stage::Light);
    }

    #[test]
    fn first_dream_is_light_and_time_advances_the_stage() {
        assert_eq!(stage(1, 0.0), Stage::Light);
        assert_eq!(stage(1, 400.0), Stage::Light);
        assert_eq!(stage(2, 0.0), Stage::Light);
        assert_eq!(stage(2, 100.0), Stage::Deep);
        assert_eq!(stage(3, 120.0), Stage::Rem);
        assert_eq!(stage(4, 150.0), Stage::Waking);
    }

    #[test]
    fn units_stay_inside_the_night() {
        for d in 1..40 {
            for s in [0.0, 30.0, 149.0, 9999.0] {
                let u = units(d, s);
                assert!((0.0..NIGHT).contains(&u), "{d} {s} {u}");
            }
        }
    }

    #[test]
    fn the_look_is_continuous_across_boundaries() {
        let mut prev = feel(0.0, 0.0);
        let mut u = 0.0;
        while u < NIGHT {
            u += 0.002;
            let f = feel(u, 0.0);
            assert!((f.fog - prev.fog).abs() < 0.03, "fog jumps at {u}");
            assert!((f.light - prev.light).abs() < 0.03, "light jumps at {u}");
            assert!((f.strange - prev.strange).abs() < 0.05, "strange jumps at {u}");
            prev = f;
        }
    }

    #[test]
    fn stages_differ_where_they_should() {
        let l = feel(0.5, 0.0);
        let d = feel(1.8, 0.0);
        let r = feel(3.0, 0.0);
        let w = feel(4.0, 0.0);
        assert!(d.fog < l.fog && d.light < l.light, "deep is thicker and darker");
        assert!(r.strange > 0.99 && l.strange == 0.0 && w.strange == 0.0);
        assert!(r.warp > l.warp);
        assert!(w.fog > l.fog && w.light > l.light, "waking is open and bright");
    }

    #[test]
    fn rem_makes_turns_likelier_only_when_it_opens_or_nears() {
        assert_eq!(strange_bonus(1), 0.0);
        assert!(strange_bonus(3) > 0.0);
        assert!(strange_bonus(4) > 0.0);
    }
}
