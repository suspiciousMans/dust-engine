//! Built-in "hi-fi" shaders: per-pixel metal/rough shading for meshes and an
//! HDR tonemapping composite. Opt-in; nothing in the engine uses them unless
//! a game does.
//!
//! ```ignore
//! use dust_engine::renderer::TargetOptions;
//! use dust_engine::shader::{builtin, ShaderVariantCache, TONEMAP_COMPOSITE_FRAG};
//!
//! let mut renderer = Renderer::new(gl, size, 1.0, TONEMAP_COMPOSITE_FRAG)?;
//! renderer.set_target_options(gl, TargetOptions::hifi())?;
//! let mut pbr = ShaderVariantCache::new(builtin::PBR_MESH_VERT, builtin::PBR_MESH_FRAG);
//! // per frame: program = pbr.get_or_compile(gl, 0)?; use it;
//! // lighting.upload(gl, program, camera_pos); per draw: material.upload(gl, program);
//! ```
//!
//! For shadows, run the two sources through `renderer::patch_mesh_shaders`
//! (output `FragColor`) before handing them to `ShaderVariantCache`.

use glow::HasContext;

/// Vertex stage (no `#version` line; for `ShaderVariantCache`). Supports
/// the `AFFINE_UV` and `INSTANCED` variant bits.
pub const PBR_MESH_VERT: &str = include_str!("builtin/pbr_mesh.vert");
/// Fragment stage (no `#version` line). Writes linear colour to `FragColor`.
pub const PBR_MESH_FRAG: &str = include_str!("builtin/pbr_mesh.frag");
/// A full composite fragment shader (with `#version`) for `Renderer::new` /
/// `set_composite_shader`: exposure, ACES, sRGB, tint, optional posterize.
pub const TONEMAP_COMPOSITE_FRAG: &str = include_str!("builtin/tonemap_composite.frag");

/// Point lights the built-in fragment shader loops over.
pub const MAX_POINT_LIGHTS: usize = 8;

/// One point light (linear colour; `intensity` scales it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointLight {
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub intensity: f32,
    pub range: f32,
}

/// Per-frame scene lighting for the built-in PBR shader. Colours are linear.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneLighting {
    /// Direction *toward* the sun (normalised by the shader).
    pub sun_dir: [f32; 3],
    pub sun_color: [f32; 3],
    pub sky_color: [f32; 3],
    pub ground_color: [f32; 3],
    pub fog_color: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    /// Height fog (see [`crate::fog`]); `None` = off.
    pub height_fog: Option<crate::fog::HeightFog>,
    /// Only the first [`MAX_POINT_LIGHTS`] are used.
    pub point_lights: Vec<PointLight>,
}

impl Default for SceneLighting {
    /// A warm key light from upper left, cool sky fill, fog pushed far away.
    fn default() -> Self {
        Self {
            sun_dir: [-0.4, 1.0, 0.35],
            sun_color: [3.2, 3.0, 2.7],
            sky_color: [0.22, 0.26, 0.34],
            ground_color: [0.08, 0.07, 0.06],
            fog_color: [0.02, 0.02, 0.03],
            fog_start: 1.0e4,
            fog_end: 2.0e4,
            height_fog: None,
            point_lights: Vec::new(),
        }
    }
}

impl SceneLighting {
    /// Uploads lighting, fog and the camera position to `program` (makes it
    /// current). Uniforms the program does not declare are skipped.
    ///
    /// Resolves every uniform name on each call (about 40 lookups with the
    /// point-light arrays); in a per-frame path prefer [`Self::upload_to`]
    /// with a [`PbrUniforms`] resolved once per program.
    pub fn upload(&self, gl: &glow::Context, program: glow::Program, camera_pos: [f32; 3]) {
        let u = PbrUniforms::resolve(gl, program);
        unsafe { gl.use_program(Some(program)) };
        self.upload_to(gl, &u, camera_pos);
    }

    /// Uploads with pre-resolved locations. The program `u` was resolved
    /// from must be current.
    pub fn upload_to(&self, gl: &glow::Context, u: &PbrUniforms, camera_pos: [f32; 3]) {
        unsafe {
            let v3 = |l: &Option<glow::UniformLocation>, v: [f32; 3]| {
                gl.uniform_3_f32(l.as_ref(), v[0], v[1], v[2])
            };
            v3(&u.camera_pos, camera_pos);
            v3(&u.light_dir, self.sun_dir);
            v3(&u.light_color, self.sun_color);
            v3(&u.sky_color, self.sky_color);
            v3(&u.ground_color, self.ground_color);
            v3(&u.fog_color, self.fog_color);
            gl.uniform_1_f32(u.fog_start.as_ref(), self.fog_start);
            gl.uniform_1_f32(u.fog_end.as_ref(), self.fog_end);
            let hf = self.height_fog.unwrap_or(crate::fog::HeightFog::OFF);
            gl.uniform_1_f32(u.height_fog_density.as_ref(), hf.density);
            gl.uniform_1_f32(u.height_fog_base.as_ref(), hf.base_y);
            gl.uniform_1_f32(u.height_fog_falloff.as_ref(), hf.falloff);
            let lights = &self.point_lights[..self.point_lights.len().min(MAX_POINT_LIGHTS)];
            gl.uniform_1_i32(u.point_light_count.as_ref(), lights.len() as i32);
            for (i, l) in lights.iter().enumerate() {
                v3(&u.point_light_pos[i], l.position);
                v3(&u.point_light_color[i], l.color);
                gl.uniform_1_f32(u.point_light_intensity[i].as_ref(), l.intensity);
                gl.uniform_1_f32(u.point_light_range[i].as_ref(), l.range);
            }
        }
    }
}

/// Every uniform location the built-in mesh shaders (PBR and the
/// [`crate::style`] presets) read, resolved once per linked program.
/// `None` for names a program does not declare (uploads to `None` are GL
/// no-ops), so one struct serves every shader that follows the contract.
#[derive(Clone, Debug, Default)]
pub struct PbrUniforms {
    pub model: Option<glow::UniformLocation>,
    pub view: Option<glow::UniformLocation>,
    pub proj: Option<glow::UniformLocation>,
    pub camera_pos: Option<glow::UniformLocation>,
    pub light_dir: Option<glow::UniformLocation>,
    pub light_color: Option<glow::UniformLocation>,
    pub sky_color: Option<glow::UniformLocation>,
    pub ground_color: Option<glow::UniformLocation>,
    pub fog_color: Option<glow::UniformLocation>,
    pub fog_start: Option<glow::UniformLocation>,
    pub fog_end: Option<glow::UniformLocation>,
    pub height_fog_density: Option<glow::UniformLocation>,
    pub height_fog_base: Option<glow::UniformLocation>,
    pub height_fog_falloff: Option<glow::UniformLocation>,
    pub point_light_count: Option<glow::UniformLocation>,
    pub point_light_pos: [Option<glow::UniformLocation>; MAX_POINT_LIGHTS],
    pub point_light_color: [Option<glow::UniformLocation>; MAX_POINT_LIGHTS],
    pub point_light_intensity: [Option<glow::UniformLocation>; MAX_POINT_LIGHTS],
    pub point_light_range: [Option<glow::UniformLocation>; MAX_POINT_LIGHTS],
    pub base_color_factor: Option<glow::UniformLocation>,
    pub roughness: Option<glow::UniformLocation>,
    pub metallic: Option<glow::UniformLocation>,
    pub emissive: Option<glow::UniformLocation>,
    pub normal_scale: Option<glow::UniformLocation>,
    pub unlit: Option<glow::UniformLocation>,
    pub tex: Option<glow::UniformLocation>,
    pub normal_map: Option<glow::UniformLocation>,
    pub metal_rough_map: Option<glow::UniformLocation>,
    pub has_normal_map: Option<glow::UniformLocation>,
    pub has_metal_rough_map: Option<glow::UniformLocation>,
    pub fade_out: Option<glow::UniformLocation>,
}

impl PbrUniforms {
    pub fn resolve(gl: &glow::Context, program: glow::Program) -> Self {
        let loc = |n: &str| unsafe { gl.get_uniform_location(program, n) };
        let arr = |base: &str| -> [Option<glow::UniformLocation>; MAX_POINT_LIGHTS] {
            std::array::from_fn(|i| loc(&format!("{base}[{i}]")))
        };
        Self {
            model: loc("uModel"),
            view: loc("uView"),
            proj: loc("uProj"),
            camera_pos: loc("uCameraPos"),
            light_dir: loc("uLightDir"),
            light_color: loc("uLightColor"),
            sky_color: loc("uSkyColor"),
            ground_color: loc("uGroundColor"),
            fog_color: loc("uFogColor"),
            fog_start: loc("uFogStart"),
            fog_end: loc("uFogEnd"),
            height_fog_density: loc("uHeightFogDensity"),
            height_fog_base: loc("uHeightFogBase"),
            height_fog_falloff: loc("uHeightFogFalloff"),
            point_light_count: loc("uPointLightCount"),
            point_light_pos: arr("uPointLightPos"),
            point_light_color: arr("uPointLightColor"),
            point_light_intensity: arr("uPointLightIntensity"),
            point_light_range: arr("uPointLightRange"),
            base_color_factor: loc("uBaseColorFactor"),
            roughness: loc("uRoughness"),
            metallic: loc("uMetallic"),
            emissive: loc("uEmissive"),
            normal_scale: loc("uNormalScale"),
            unlit: loc("uUnlit"),
            tex: loc("uTex"),
            normal_map: loc("uNormalMap"),
            metal_rough_map: loc("uMetalRoughMap"),
            has_normal_map: loc("uHasNormalMap"),
            has_metal_rough_map: loc("uHasMetalRoughMap"),
            fade_out: loc("uFadeOut"),
        }
    }

    /// Uploads view and projection. The program must be current.
    pub fn upload_camera(&self, gl: &glow::Context, view: &glam::Mat4, proj: &glam::Mat4) {
        unsafe {
            gl.uniform_matrix_4_f32_slice(self.view.as_ref(), false, &view.to_cols_array());
            gl.uniform_matrix_4_f32_slice(self.proj.as_ref(), false, &proj.to_cols_array());
        }
    }

    /// Uploads one draw's model matrix. The program must be current.
    pub fn upload_model(&self, gl: &glow::Context, model: &glam::Mat4) {
        unsafe {
            gl.uniform_matrix_4_f32_slice(self.model.as_ref(), false, &model.to_cols_array());
        }
    }
}

/// Per-draw surface values for the built-in PBR shader.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PbrMaterial {
    /// Linear RGB + alpha, multiplied with the base colour texture.
    pub base_color: [f32; 4],
    pub roughness: f32,
    pub metallic: f32,
    pub emissive: [f32; 3],
    pub normal_scale: f32,
    pub unlit: bool,
    /// Bound to unit 0 (`uTex`). `None` = the caller already bound one.
    pub base_texture: Option<glow::Texture>,
    /// Bound to unit 1 when present.
    pub normal_map: Option<glow::Texture>,
    /// Bound to unit 2 when present (G = roughness, B = metallic).
    pub metal_rough_map: Option<glow::Texture>,
}

impl Default for PbrMaterial {
    fn default() -> Self {
        Self {
            base_color: [1.0, 1.0, 1.0, 1.0],
            roughness: 0.5,
            metallic: 0.0,
            emissive: [0.0; 3],
            normal_scale: 1.0,
            unlit: false,
            base_texture: None,
            normal_map: None,
            metal_rough_map: None,
        }
    }
}

impl PbrMaterial {
    /// A plain painted-plastic look in `rgb` (linear).
    pub fn plastic(rgb: [f32; 3]) -> Self {
        Self { base_color: [rgb[0], rgb[1], rgb[2], 1.0], roughness: 0.45, ..Self::default() }
    }

    /// A metal in `rgb` (linear) with the given roughness.
    pub fn metal(rgb: [f32; 3], roughness: f32) -> Self {
        Self {
            base_color: [rgb[0], rgb[1], rgb[2], 1.0],
            roughness,
            metallic: 1.0,
            ..Self::default()
        }
    }

    /// Uploads the material and binds its textures. `program` must be current.
    ///
    /// Resolves the uniform names on every call; per draw, prefer
    /// [`Self::upload_to`] with a [`PbrUniforms`] resolved once.
    pub fn upload(&self, gl: &glow::Context, program: glow::Program) {
        self.upload_to(gl, &PbrUniforms::resolve(gl, program));
    }

    /// Uploads with pre-resolved locations. The program `u` was resolved
    /// from must be current.
    pub fn upload_to(&self, gl: &glow::Context, u: &PbrUniforms) {
        unsafe {
            let c = self.base_color;
            gl.uniform_4_f32(u.base_color_factor.as_ref(), c[0], c[1], c[2], c[3]);
            gl.uniform_1_f32(u.roughness.as_ref(), self.roughness);
            gl.uniform_1_f32(u.metallic.as_ref(), self.metallic);
            let e = self.emissive;
            gl.uniform_3_f32(u.emissive.as_ref(), e[0], e[1], e[2]);
            gl.uniform_1_f32(u.normal_scale.as_ref(), self.normal_scale);
            gl.uniform_1_i32(u.unlit.as_ref(), self.unlit as i32);
            gl.uniform_1_i32(u.tex.as_ref(), 0);
            gl.uniform_1_i32(u.normal_map.as_ref(), 1);
            gl.uniform_1_i32(u.metal_rough_map.as_ref(), 2);
            if let Some(t) = self.base_texture {
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
            }
            gl.uniform_1_i32(u.has_normal_map.as_ref(), self.normal_map.is_some() as i32);
            if let Some(t) = self.normal_map {
                gl.active_texture(glow::TEXTURE1);
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
            }
            gl.uniform_1_i32(u.has_metal_rough_map.as_ref(), self.metal_rough_map.is_some() as i32);
            if let Some(t) = self.metal_rough_map {
                gl.active_texture(glow::TEXTURE2);
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
            }
            gl.active_texture(glow::TEXTURE0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mesh_stages_have_no_version_line_and_composite_does() {
        assert!(!PBR_MESH_VERT.contains("#version"));
        assert!(!PBR_MESH_FRAG.contains("#version"));
        assert!(TONEMAP_COMPOSITE_FRAG.trim_start().starts_with("#version 330 core"));
    }

    #[test]
    fn mesh_stages_meet_the_shadow_patcher_contract() {
        let (v, f) =
            crate::renderer::patch_mesh_shaders(PBR_MESH_VERT, PBR_MESH_FRAG, "FragColor").unwrap();
        assert!(v.contains("dust_user_main") && f.contains("dust_user_main"));
    }

    #[test]
    fn fragment_light_array_matches_the_rust_limit() {
        assert!(PBR_MESH_FRAG.contains(&format!("#define DUST_MAX_POINT_LIGHTS {MAX_POINT_LIGHTS}")));
    }

    #[test]
    fn composite_declares_every_uniform_the_composite_pass_drives() {
        for u in ["uSourceTex", "uExposure", "uTintColor", "uTintStrength", "uColorLevels", "uDitherStrength"] {
            assert!(TONEMAP_COMPOSITE_FRAG.contains(u), "{u}");
        }
    }
}
