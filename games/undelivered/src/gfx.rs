//! Game-side GL: the mesh and sky programs and the draw helper. The engine
//! owns the offscreen target, bloom and composite.

use anyhow::Result;
use dust_engine::glam::{Mat4, Vec3};
use dust_engine::glow::{self, HasContext};
use dust_engine::mesh::{primitives, GpuMesh};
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

/// Everything about the current moment that the shaders need.
#[derive(Clone)]
pub struct Frame {
    pub view: Mat4,
    pub proj: Mat4,
    pub time: f32,
    pub sun_dir: Vec3,
    pub sun_color: [f32; 3],
    pub ambient: [f32; 3],
    pub fog_color: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    pub snap: [f32; 2],
    pub fog_floor: f32,
    pub ground_fog: f32,
    pub sway: f32,
    /// Sky: body (sun/moon) direction, colour and size; gradient; night, aurora and cloud amounts.
    pub body_dir: Vec3,
    pub body_color: [f32; 3],
    pub body_radius: f32,
    pub horizon: [f32; 3],
    pub zenith: [f32; 3],
    pub night: f32,
    pub aurora: f32,
    pub cloud: f32,
    /// Up to 12 point lights: (pos, radius, rgb).
    pub lights: Vec<(Vec3, f32, [f32; 3])>,
}

pub struct Prims {
    pub cube: GpuMesh,
    pub sphere: GpuMesh,
}

struct MeshLocs {
    model: Option<glow::UniformLocation>,
    view: Option<glow::UniformLocation>,
    proj: Option<glow::UniformLocation>,
    color: Option<glow::UniformLocation>,
    emissive: Option<glow::UniformLocation>,
    vc: Option<glow::UniformLocation>,
    sun_dir: Option<glow::UniformLocation>,
    sun_color: Option<glow::UniformLocation>,
    ambient: Option<glow::UniformLocation>,
    light_pos: Option<glow::UniformLocation>,
    light_col: Option<glow::UniformLocation>,
    light_count: Option<glow::UniformLocation>,
    snap: Option<glow::UniformLocation>,
    fog_start: Option<glow::UniformLocation>,
    fog_end: Option<glow::UniformLocation>,
    fog_cap: Option<glow::UniformLocation>,
    fog_color: Option<glow::UniformLocation>,
    fog_floor: Option<glow::UniformLocation>,
    ground_fog: Option<glow::UniformLocation>,
    time: Option<glow::UniformLocation>,
    sway: Option<glow::UniformLocation>,
    sparkle: Option<glow::UniformLocation>,
}

pub struct Gfx {
    mesh: glow::Program,
    locs: MeshLocs,
    sky: glow::Program,
    sky_vao: glow::VertexArray,
    pub prims: Prims,
    /// Sculpted models, indexed by `Model::index`.
    pub models: Vec<GpuMesh>,
    sway: std::cell::Cell<f32>,
}

impl Gfx {
    pub fn new(gl: &glow::Context) -> Result<Self> {
        let mesh = link_program(gl, MESH_VERT, MESH_FRAG)?;
        let sky = link_program(gl, SKY_VERT, SKY_FRAG)?;
        let u = |n: &str| unsafe { gl.get_uniform_location(mesh, n) };
        let locs = MeshLocs {
            model: u("uModel"),
            view: u("uView"),
            proj: u("uProj"),
            color: u("uColor"),
            emissive: u("uEmissive"),
            vc: u("uVc"),
            sun_dir: u("uSunDir"),
            sun_color: u("uSunColor"),
            ambient: u("uAmbient"),
            light_pos: u("uLightPos"),
            light_col: u("uLightCol"),
            light_count: u("uLightCount"),
            snap: u("uSnap"),
            fog_start: u("uFogStart"),
            fog_end: u("uFogEnd"),
            fog_cap: u("uFogCap"),
            fog_color: u("uFogColor"),
            fog_floor: u("uFogFloor"),
            ground_fog: u("uGroundFog"),
            time: u("uTime"),
            sway: u("uSway"),
            sparkle: u("uSparkle"),
        };
        let prims = Prims { cube: GpuMesh::upload(gl, &primitives::cube())?, sphere: GpuMesh::upload(gl, &primitives::uv_sphere(10, 7))? };
        let sky_vao = unsafe { gl.create_vertex_array().map_err(anyhow::Error::msg)? };
        let models = crate::models::Model::ALL.iter().map(|m| GpuMesh::upload(gl, &m.mesh())).collect::<Result<Vec<_>>>()?;
        Ok(Self { mesh, locs, sky, sky_vao, prims, models, sway: std::cell::Cell::new(0.0) })
    }

    /// Draws the sky (call right after `begin_scene`).
    pub fn draw_sky(&self, gl: &glow::Context, f: &Frame) {
        let vp = (f.proj * f.view).inverse();
        unsafe {
            gl.depth_mask(false);
            gl.disable(glow::CULL_FACE);
            gl.use_program(Some(self.sky));
            let u = |n: &str| gl.get_uniform_location(self.sky, n);
            gl.uniform_matrix_4_f32_slice(u("uInvViewProj").as_ref(), false, &vp.to_cols_array());
            gl.uniform_3_f32(u("uBodyDir").as_ref(), f.body_dir.x, f.body_dir.y, f.body_dir.z);
            gl.uniform_1_f32(u("uBodyRadius").as_ref(), f.body_radius);
            gl.uniform_3_f32(u("uBodyColor").as_ref(), f.body_color[0], f.body_color[1], f.body_color[2]);
            gl.uniform_3_f32(u("uHorizon").as_ref(), f.horizon[0], f.horizon[1], f.horizon[2]);
            gl.uniform_3_f32(u("uZenith").as_ref(), f.zenith[0], f.zenith[1], f.zenith[2]);
            gl.uniform_1_f32(u("uTime").as_ref(), f.time);
            gl.uniform_1_f32(u("uNight").as_ref(), f.night);
            gl.uniform_1_f32(u("uAurora").as_ref(), f.aurora);
            gl.uniform_1_f32(u("uCloud").as_ref(), f.cloud);
            gl.bind_vertex_array(Some(self.sky_vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.depth_mask(true);
        }
    }

    /// Uploads the per-frame uniforms and makes the mesh program current.
    pub fn begin_meshes(&self, gl: &glow::Context, f: &Frame) {
        let l = &self.locs;
        self.sway.set(f.sway);
        unsafe {
            gl.use_program(Some(self.mesh));
            gl.enable(glow::DEPTH_TEST);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
            gl.uniform_matrix_4_f32_slice(l.view.as_ref(), false, &f.view.to_cols_array());
            gl.uniform_matrix_4_f32_slice(l.proj.as_ref(), false, &f.proj.to_cols_array());
            gl.uniform_3_f32(l.sun_dir.as_ref(), f.sun_dir.x, f.sun_dir.y, f.sun_dir.z);
            gl.uniform_3_f32(l.sun_color.as_ref(), f.sun_color[0], f.sun_color[1], f.sun_color[2]);
            gl.uniform_3_f32(l.ambient.as_ref(), f.ambient[0], f.ambient[1], f.ambient[2]);
            gl.uniform_2_f32(l.snap.as_ref(), f.snap[0], f.snap[1]);
            gl.uniform_1_f32(l.fog_start.as_ref(), f.fog_start);
            gl.uniform_1_f32(l.fog_end.as_ref(), f.fog_end);
            gl.uniform_1_f32(l.fog_cap.as_ref(), 1.0);
            gl.uniform_3_f32(l.fog_color.as_ref(), f.fog_color[0], f.fog_color[1], f.fog_color[2]);
            gl.uniform_1_f32(l.fog_floor.as_ref(), f.fog_floor);
            gl.uniform_1_f32(l.ground_fog.as_ref(), f.ground_fog);
            gl.uniform_1_f32(l.time.as_ref(), f.time);
            gl.uniform_1_f32(l.sway.as_ref(), 0.0);
            gl.uniform_1_f32(l.sparkle.as_ref(), 0.0);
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
        }
    }

    pub fn set_fog_cap(&self, gl: &glow::Context, cap: f32) {
        unsafe { gl.uniform_1_f32(self.locs.fog_cap.as_ref(), cap) };
    }

    /// Wind sway on (trees) or off (everything else) for what is drawn next.
    pub fn set_sway(&self, gl: &glow::Context, on: bool) {
        unsafe { gl.uniform_1_f32(self.locs.sway.as_ref(), if on { self.sway.get() } else { 0.0 }) };
    }

    pub fn set_sparkle(&self, gl: &glow::Context, k: f32) {
        unsafe { gl.uniform_1_f32(self.locs.sparkle.as_ref(), k) };
    }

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

    /// How much of the baked vertex colour to use (1 = all, 0 = flat tint only).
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
