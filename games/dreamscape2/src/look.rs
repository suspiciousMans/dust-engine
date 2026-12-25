//! How the whole picture is graded this frame: lucidity, photo filters and
//! the sepia of a flashback and the dream's mood style all end up as one `Grade` for the composite shader.

use crate::lucid::Look;
use dust_engine::renderer::ColorGrade;

/// Numbers in the overlay table that still carries blur and drift (the engine's VIGNETTE_RINGS).
pub const RING: usize = 11;
/// The slot of that table that carries how much of the house print shows (post.frag).
pub const PRINT_SLOT: usize = 9;

/// What the composite shader is told (see assets/shaders/post.frag).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grade {
    pub saturation: f32,
    pub contrast: f32,
    pub tint: [f32; 3],
    pub vignette: f32,
    pub grain: f32,
    /// Blur radius in screen pixels.
    pub blur: f32,
    /// Colour wander, 0..1.
    pub drift: f32,
    /// Extra bloom on top of the dream's own.
    pub bloom: f32,
    /// 0..1: red pixels keep their colour while the rest greys out (noir).
    pub keep_red: f32,
    /// 0..1: ink lines where the light changes sharply (toon).
    pub edge: f32,
    /// 0..1: tilt-shift, the top and bottom of the picture out of focus, as in a close
    /// photograph of a model set.
    pub tilt: f32,
    /// 0..1: stop-motion film: the frame weaves and the exposure flickers, twelve times a second.
    pub reel: f32,
}

impl Default for Grade {
    fn default() -> Self {
        Grade { saturation: 1.0, contrast: 1.0, tint: [1.0; 3], vignette: 0.0, grain: 0.0, blur: 0.0, drift: 0.0, bloom: 0.0, keep_red: 0.0, edge: 0.0, tilt: 0.0, reel: 0.0 }
    }
}

impl Grade {
    /// What the engine's composite uniforms (`uGrade*`) are given.
    pub fn to_engine(&self) -> ColorGrade {
        ColorGrade {
            saturation: self.saturation,
            contrast: self.contrast,
            tint: self.tint,
            keep_red: self.keep_red,
            vignette: self.vignette,
            grain: self.grain,
            edge: self.edge,
            ..ColorGrade::default()
        }
    }

    /// Blur and colour drift, the two things the engine's grade has no slot for
    /// (the composite shader reads them from the overlay table).
    pub fn to_ring(&self) -> Option<[f32; RING]> {
        if self.blur <= 0.0 && self.drift <= 0.0 && self.tilt <= 0.0 && self.reel <= 0.0 {
            return None;
        }
        let mut r = [0.0; RING];
        r[7] = self.blur;
        r[8] = self.drift;
        r[9] = self.tilt;
        r[10] = self.reel;
        Some(r)
    }

    pub fn is_neutral(&self) -> bool {
        *self == Grade::default()
    }

    pub fn from_lucid(l: Look) -> Grade {
        Grade { saturation: l.saturation, vignette: l.vignette, blur: l.blur, drift: l.drift, ..Grade::default() }
    }

    /// The warm brown wash of a memory; `k` fades it in and out.
    pub fn sepia(k: f32) -> Grade {
        let k = k.clamp(0.0, 1.0);
        let lerp = |a: f32, b: f32| a + (b - a) * k;
        Grade { saturation: lerp(1.0, 0.22), contrast: lerp(1.0, 1.08), tint: [lerp(1.0, 1.18), lerp(1.0, 0.98), lerp(1.0, 0.74)], vignette: lerp(0.0, 0.55), grain: lerp(0.0, 0.22), blur: 0.0, drift: 0.0, bloom: lerp(0.0, 0.05), keep_red: 0.0, edge: 0.0, tilt: 0.0, reel: 0.0 }
    }

    /// Lay `top` over `self`: saturations and contrasts multiply, tints multiply,
    /// the rest take the larger.
    pub fn over(self, top: Grade) -> Grade {
        Grade {
            saturation: self.saturation * top.saturation,
            contrast: self.contrast * top.contrast,
            tint: [self.tint[0] * top.tint[0], self.tint[1] * top.tint[1], self.tint[2] * top.tint[2]],
            vignette: self.vignette.max(top.vignette),
            grain: self.grain.max(top.grain),
            blur: self.blur.max(top.blur),
            drift: self.drift.max(top.drift),
            bloom: self.bloom.max(top.bloom),
            keep_red: self.keep_red.max(top.keep_red),
            edge: self.edge.max(top.edge),
            tilt: self.tilt.max(top.tilt),
            reel: self.reel.max(top.reel),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neutral_is_neutral_and_lucid_calm_changes_nothing() {
        assert!(Grade::default().is_neutral());
        assert!(Grade::from_lucid(crate::lucid::Lucid::new(0.6).look()).is_neutral());
    }

    #[test]
    fn sepia_fades_in_from_nothing_to_brown() {
        assert!(Grade::sepia(0.0).is_neutral() || Grade::sepia(0.0).bloom == 0.0);
        let s = Grade::sepia(1.0);
        assert!(s.saturation < 0.3);
        assert!(s.tint[0] > s.tint[2], "warm");
        let half = Grade::sepia(0.5);
        assert!(half.saturation > s.saturation && half.saturation < 1.0);
    }

    #[test]
    fn the_grade_reaches_the_shader() {
        assert_eq!(RING, dust_engine::renderer::VIGNETTE_RINGS);
        let g = Grade { saturation: 0.5, contrast: 1.2, tint: [1.1, 1.0, 0.9], vignette: 0.3, grain: 0.2, blur: 2.0, drift: 0.7, bloom: 0.0, ..Grade::default() };
        let r = g.to_ring().unwrap();
        assert_eq!((r[7], r[8]), (2.0, 0.7));
        let e = g.to_engine();
        assert_eq!((e.saturation, e.contrast, e.tint, e.vignette, e.grain), (0.5, 1.2, [1.1, 1.0, 0.9], 0.3, 0.2));
        assert!(Grade::default().to_ring().is_none());
    }

    #[test]
    fn layers_combine() {
        let panic = Grade::from_lucid(crate::lucid::Lucid::new(0.0).look());
        let both = Grade::sepia(1.0).over(panic);
        assert!(both.saturation < panic.saturation);
        assert!(both.blur > 0.0 && both.vignette >= 0.5);
    }
}
