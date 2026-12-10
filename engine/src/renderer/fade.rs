//! Draws entities with a [`Fade`](crate::effects::Fade) alpha.
//!
//! Shaders opt in by declaring `uniform float uFadeOut;` (0 = opaque, the
//! GL default, so shaders that never set it are unaffected) and multiplying
//! their output alpha by `1.0 - uFadeOut`. Call [`begin`] before drawing a
//! mesh and [`end`] after; fully opaque entities cost nothing.

use glow::HasContext;
use hecs::{Entity, World};

use crate::effects::Fade;

/// Alpha an entity should be drawn with: its `Fade` alpha, else 1.
pub fn entity_alpha(world: &World, entity: Entity) -> f32 {
    world.get::<&Fade>(entity).map(|f| f.alpha()).unwrap_or(1.0).clamp(0.0, 1.0)
}

/// Value for `uFadeOut` given an alpha.
pub fn fade_out_value(alpha: f32) -> f32 {
    1.0 - alpha.clamp(0.0, 1.0)
}

/// True when drawing at `alpha` needs blending.
pub fn needs_blend(alpha: f32) -> bool {
    alpha < 0.999
}

/// Sets `uFadeOut` on the current `program` and enables alpha blending when
/// `alpha < 1`. Returns whether blending was enabled (pass to [`end`]).
pub fn begin(gl: &glow::Context, program: glow::Program, alpha: f32) -> bool {
    begin_at(gl, location(gl, program).as_ref(), alpha)
}

/// Like [`begin`] but with `uFadeOut`'s location already resolved (see
/// [`location`]), so the per-draw path makes no `glGetUniformLocation`
/// call. Use this in mesh loops; `begin` resolves the name every call.
pub fn begin_at(gl: &glow::Context, fade_loc: Option<&glow::UniformLocation>, alpha: f32) -> bool {
    unsafe {
        gl.uniform_1_f32(fade_loc, fade_out_value(alpha));
        if needs_blend(alpha) {
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            true
        } else {
            false
        }
    }
}

/// `uFadeOut`'s location in `program` (`None` when it is not declared).
/// Resolve once per program and pass to [`begin_at`].
pub fn location(gl: &glow::Context, program: glow::Program) -> Option<glow::UniformLocation> {
    unsafe { gl.get_uniform_location(program, "uFadeOut") }
}

/// Restores state after [`begin`].
pub fn end(gl: &glow::Context, blended: bool) {
    if blended {
        unsafe { gl.disable(glow::BLEND) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effects::{Fade, Lifetime};

    #[test]
    fn alpha_defaults_to_one_without_fade() {
        let mut w = World::new();
        let e = w.spawn(());
        assert_eq!(entity_alpha(&w, e), 1.0);
    }

    #[test]
    fn alpha_follows_fade_and_maps_to_uniform() {
        let mut w = World::new();
        let e = w.spawn((Lifetime::new(1.0), Fade::fade_out()));
        crate::effects::tick(&mut w, 0.5);
        let a = entity_alpha(&w, e);
        assert!((a - 0.5).abs() < 1e-4, "{a}");
        assert!((fade_out_value(a) - 0.5).abs() < 1e-4);
        assert!(needs_blend(a));
        assert!(!needs_blend(1.0));
    }

    #[test]
    fn builtin_pbr_shader_declares_fade_uniform() {
        assert!(include_str!("../shader/builtin/pbr_mesh.frag").contains("uFadeOut"));
    }
}
