//! Game-side GL: the mesh and sky programs and the draw helper. The engine
//! owns the offscreen target, bloom and the composite pass.

use anyhow::Result;
use dust_engine::glam::{Mat4, Vec3};
use dust_engine::glow::{self, HasContext};
use dust_engine::mesh::GpuMesh;
use dust_engine::shader::link_program;

pub const MESH_VERT: &str = include_str!("../assets/shaders/mesh.vert");
pub const MESH_FRAG: &str = include_str!("../assets/shaders/mesh.frag");
pub const SKY_FRAG: &str = include_str!("../assets/shaders/sky.frag");
pub const POST_FRAG: &str = include_str!("../assets/shaders/post.frag");

const SKY_VERT: &str = r#"
#version 330 core
out vec2 vClipPos;
void main() {
    vec2 p[3] = vec2[3](vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    gl_Position = vec4(p[gl_VertexID], 0.0, 1.0);
    vClipPos = p[gl_VertexID];
}
"#;

/// A point light: position, radius, rgb.
pub type Light = (Vec3, f32, [f32; 3]);

#[derive(Clone)]
pub struct Frame {
    pub view: Mat4,
    pub proj: Mat4,
    pub eye: Vec3,
    pub time: f32,
    pub moon_dir: Vec3,
    pub moon_color: [f32; 3],
    pub ambient: [f32; 3],
    pub fog_color: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    pub snap: [f32; 2],
    pub water_y: f32,
    pub dim: f32,
    pub lights: Vec<Light>,
    pub horizon: [f32; 3],
    pub zenith: [f32; 3],
    pub dawn: f32,
    pub storm: f32,
}

struct Locs {
    model: Option<glow::UniformLocation>,
    view: Option<glow::UniformLocation>,
    proj: Option<glow::UniformLocation>,
    color: Option<glow::UniformLocation>,
    emissive: Option<glow::UniformLocation>,
    vc: Option<glow::UniformLocation>,
    eye: Option<glow::UniformLocation>,
    ambient: Option<glow::UniformLocation>,
    moon_dir: Option<glow::UniformLocation>,
    moon_color: Option<glow::UniformLocation>,
    light_pos: Option<glow::UniformLocation>,
    light_col: Option<glow::UniformLocation>,
    light_count: Option<glow::UniformLocation>,
    fog_color: Option<glow::UniformLocation>,
    fog_start: Option<glow::UniformLocation>,
    fog_end: Option<glow::UniformLocation>,
    snap: Option<glow::UniformLocation>,
    time: Option<glow::UniformLocation>,
    water_y: Option<glow::UniformLocation>,
    building: Option<glow::UniformLocation>,
    dim: Option<glow::UniformLocation>,
}

pub struct Gfx {
    mesh: glow::Program,
    locs: Locs,
    sky: glow::Program,
    sky_vao: glow::VertexArray,
}

impl Gfx {
    pub fn new(gl: &glow::Context) -> Result<Self> {
        let mesh = link_program(gl, MESH_VERT, MESH_FRAG)?;
        let sky = link_program(gl, SKY_VERT, SKY_FRAG)?;
        let u = |n: &str| unsafe { gl.get_uniform_location(mesh, n) };
        let locs = Locs {
            model: u("uModel"),
            view: u("uView"),
            proj: u("uProj"),
            color: u("uColor"),
            emissive: u("uEmissive"),
            vc: u("uVc"),
            eye: u("uEye"),
            ambient: u("uAmbient"),
            moon_dir: u("uMoonDir"),
            moon_color: u("uMoonColor"),
            light_pos: u("uLightPos"),
            light_col: u("uLightCol"),
            light_count: u("uLightCount"),
            fog_color: u("uFogColor"),
            fog_start: u("uFogStart"),
            fog_end: u("uFogEnd"),
            snap: u("uSnap"),
            time: u("uTime"),
            water_y: u("uWaterY"),
            building: u("uBuilding"),
            dim: u("uDim"),
        };
        let sky_vao = unsafe { gl.create_vertex_array().map_err(anyhow::Error::msg)? };
        Ok(Self { mesh, locs, sky, sky_vao })
    }

    pub fn draw_sky(&self, gl: &glow::Context, f: &Frame) {
        let vp = (f.proj * f.view).inverse();
        unsafe {
            gl.depth_mask(false);
            gl.disable(glow::CULL_FACE);
            gl.use_program(Some(self.sky));
            let u = |n: &str| gl.get_uniform_location(self.sky, n);
            gl.uniform_matrix_4_f32_slice(u("uInvViewProj").as_ref(), false, &vp.to_cols_array());
            gl.uniform_3_f32(u("uMoonDir").as_ref(), f.moon_dir.x, f.moon_dir.y, f.moon_dir.z);
            gl.uniform_3_f32(u("uHorizon").as_ref(), f.horizon[0], f.horizon[1], f.horizon[2]);
            gl.uniform_3_f32(u("uZenith").as_ref(), f.zenith[0], f.zenith[1], f.zenith[2]);
            gl.uniform_1_f32(u("uTime").as_ref(), f.time);
            gl.uniform_1_f32(u("uDawn").as_ref(), f.dawn);
            gl.uniform_1_f32(u("uStorm").as_ref(), f.storm);
            gl.bind_vertex_array(Some(self.sky_vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.depth_mask(true);
        }
    }

    /// Uploads per-frame uniforms and makes the mesh program current.
    pub fn begin_meshes(&self, gl: &glow::Context, f: &Frame) {
        let l = &self.locs;
        unsafe {
            gl.use_program(Some(self.mesh));
            gl.enable(glow::DEPTH_TEST);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
            gl.uniform_matrix_4_f32_slice(l.view.as_ref(), false, &f.view.to_cols_array());
            gl.uniform_matrix_4_f32_slice(l.proj.as_ref(), false, &f.proj.to_cols_array());
            gl.uniform_3_f32(l.eye.as_ref(), f.eye.x, f.eye.y, f.eye.z);
            gl.uniform_3_f32(l.moon_dir.as_ref(), f.moon_dir.x, f.moon_dir.y, f.moon_dir.z);
            gl.uniform_3_f32(l.moon_color.as_ref(), f.moon_color[0], f.moon_color[1], f.moon_color[2]);
            gl.uniform_3_f32(l.ambient.as_ref(), f.ambient[0], f.ambient[1], f.ambient[2]);
            gl.uniform_2_f32(l.snap.as_ref(), f.snap[0], f.snap[1]);
            gl.uniform_1_f32(l.fog_start.as_ref(), f.fog_start);
            gl.uniform_1_f32(l.fog_end.as_ref(), f.fog_end);
            gl.uniform_3_f32(l.fog_color.as_ref(), f.fog_color[0], f.fog_color[1], f.fog_color[2]);
            gl.uniform_1_f32(l.time.as_ref(), f.time);
            gl.uniform_1_f32(l.water_y.as_ref(), f.water_y);
            gl.uniform_1_f32(l.dim.as_ref(), f.dim);
            gl.uniform_4_f32(l.building.as_ref(), crate::layout::X0, crate::layout::X1, crate::layout::Z_ANNEX, crate::layout::Z_FRONT);
            let n = f.lights.len().min(12);
            let mut pos = [0.0f32; 48];
            let mut col = [0.0f32; 36];
            for (i, (p, r, c)) in f.lights.iter().take(n).enumerate() {
                pos[i * 4..i * 4 + 4].copy_from_slice(&[p.x, p.y, p.z, *r]);
                col[i * 3..i * 3 + 3].copy_from_slice(c);
            }
            gl.uniform_4_f32_slice(l.light_pos.as_ref(), &pos);
            gl.uniform_3_f32_slice(l.light_col.as_ref(), &col);
            gl.uniform_1_i32(l.light_count.as_ref(), n as i32);
            gl.uniform_1_f32(l.vc.as_ref(), 1.0);
        }
    }

    /// Alpha blending for glass and ghosts (depth writes off).
    pub fn set_blend(&self, gl: &glow::Context, on: bool) {
        unsafe {
            if on {
                gl.enable(glow::BLEND);
                gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                gl.depth_mask(false);
            } else {
                gl.disable(glow::BLEND);
                gl.depth_mask(true);
            }
        }
    }

    pub fn set_cull(&self, gl: &glow::Context, on: bool) {
        unsafe {
            if on {
                gl.enable(glow::CULL_FACE);
            } else {
                gl.disable(glow::CULL_FACE);
            }
        }
    }

    /// 1 = use baked vertex colours, 0 = flat `color` only.
    pub fn set_vertex_colors(&self, gl: &glow::Context, k: f32) {
        unsafe { gl.uniform_1_f32(self.locs.vc.as_ref(), k) };
    }

    pub fn draw(&self, gl: &glow::Context, mesh: &GpuMesh, model: &Mat4, color: [f32; 4], emissive: f32) {
        let l = &self.locs;
        unsafe {
            gl.uniform_matrix_4_f32_slice(l.model.as_ref(), false, &model.to_cols_array());
            gl.uniform_4_f32(l.color.as_ref(), color[0], color[1], color[2], color[3]);
            gl.uniform_1_f32(l.emissive.as_ref(), emissive);
        }
        mesh.draw(gl);
    }
}
