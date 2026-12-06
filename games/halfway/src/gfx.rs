//! Game-side GL: the one mesh program, per-fragment lights with room masks,
//! and a small draw helper. The engine owns the offscreen target, bloom and
//! the composite pass.

use anyhow::Result;
use dust_engine::glam::{Mat4, Vec3};
use dust_engine::glow::{self, HasContext};
use dust_engine::mesh::{GpuMesh, MeshData};
use dust_engine::shader::link_program;

pub const MESH_VERT: &str = include_str!("../assets/shaders/mesh.vert");
pub const MESH_FRAG: &str = include_str!("../assets/shaders/mesh.frag");
pub const POST_FRAG: &str = include_str!("../assets/shaders/post.frag");

pub const MAX_LIGHTS: usize = 12;

#[derive(Clone, Copy, Debug)]
pub struct Light {
    pub pos: Vec3,
    pub radius: f32,
    pub color: [f32; 3],
    /// Room index that this light belongs to (-1: lights everything) and one it spills into.
    pub room: f32,
    pub spill: f32,
}

#[derive(Clone)]
pub struct Frame {
    pub view: Mat4,
    pub proj: Mat4,
    pub eye: Vec3,
    pub time: f32,
    pub ambient: [f32; 3],
    pub moon_dir: Vec3,
    pub moon_color: [f32; 3],
    pub fog_color: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    pub snap: [f32; 2],
    pub lights: Vec<Light>,
}

#[derive(Clone, Copy)]
pub struct Look {
    pub tint: [f32; 4],
    pub emissive: f32,
    pub pattern: i32,
    pub room: f32,
    pub base_y: f32,
    pub outdoor: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self { tint: [1.0; 4], emissive: 0.0, pattern: 0, room: -1.0, base_y: 0.0, outdoor: false }
    }
}

struct Locs {
    model: Option<glow::UniformLocation>,
    view: Option<glow::UniformLocation>,
    proj: Option<glow::UniformLocation>,
    snap: Option<glow::UniformLocation>,
    color: Option<glow::UniformLocation>,
    emissive: Option<glow::UniformLocation>,
    pattern: Option<glow::UniformLocation>,
    base: Option<glow::UniformLocation>,
    room: Option<glow::UniformLocation>,
    outdoor: Option<glow::UniformLocation>,
    ambient: Option<glow::UniformLocation>,
    moon_dir: Option<glow::UniformLocation>,
    moon_color: Option<glow::UniformLocation>,
    light_pos: Option<glow::UniformLocation>,
    light_col: Option<glow::UniformLocation>,
    light_room: Option<glow::UniformLocation>,
    light_count: Option<glow::UniformLocation>,
    fog_start: Option<glow::UniformLocation>,
    fog_end: Option<glow::UniformLocation>,
    fog_color: Option<glow::UniformLocation>,
    time: Option<glow::UniformLocation>,
}

pub struct Gfx {
    prog: glow::Program,
    l: Locs,
    pub cube: GpuMesh,
}

impl Gfx {
    pub fn new(gl: &glow::Context) -> Result<Self> {
        let prog = link_program(gl, MESH_VERT, MESH_FRAG)?;
        let u = |n: &str| unsafe { gl.get_uniform_location(prog, n) };
        let l = Locs {
            model: u("uModel"),
            view: u("uView"),
            proj: u("uProj"),
            snap: u("uSnap"),
            color: u("uColor"),
            emissive: u("uEmissive"),
            pattern: u("uPattern"),
            base: u("uBase"),
            room: u("uRoom"),
            outdoor: u("uOutdoor"),
            ambient: u("uAmbient"),
            moon_dir: u("uMoonDir"),
            moon_color: u("uMoonColor"),
            light_pos: u("uLightPos"),
            light_col: u("uLightCol"),
            light_room: u("uLightRoom"),
            light_count: u("uLightCount"),
            fog_start: u("uFogStart"),
            fog_end: u("uFogEnd"),
            fog_color: u("uFogColor"),
            time: u("uTime"),
        };
        let mut cube = crate::geom::Geo::new();
        cube.bx(Vec3::ZERO, Vec3::splat(0.5), [1.0; 3]);
        let cube = GpuMesh::upload(gl, &cube.finish())?;
        Ok(Self { prog, l, cube })
    }

    pub fn upload(&self, gl: &glow::Context, m: &MeshData) -> Result<GpuMesh> {
        GpuMesh::upload(gl, m)
    }

    /// Clears to the sky colour and loads the per-frame uniforms.
    pub fn begin(&self, gl: &glow::Context, f: &Frame, clear: [f32; 3]) {
        let l = &self.l;
        unsafe {
            gl.clear_color(clear[0], clear[1], clear[2], 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            gl.use_program(Some(self.prog));
            gl.enable(glow::DEPTH_TEST);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
            gl.disable(glow::BLEND);
            gl.uniform_matrix_4_f32_slice(l.view.as_ref(), false, &f.view.to_cols_array());
            gl.uniform_matrix_4_f32_slice(l.proj.as_ref(), false, &f.proj.to_cols_array());
            gl.uniform_2_f32(l.snap.as_ref(), f.snap[0], f.snap[1]);
            gl.uniform_3_f32(l.ambient.as_ref(), f.ambient[0], f.ambient[1], f.ambient[2]);
            gl.uniform_3_f32(l.moon_dir.as_ref(), f.moon_dir.x, f.moon_dir.y, f.moon_dir.z);
            gl.uniform_3_f32(l.moon_color.as_ref(), f.moon_color[0], f.moon_color[1], f.moon_color[2]);
            gl.uniform_1_f32(l.fog_start.as_ref(), f.fog_start);
            gl.uniform_1_f32(l.fog_end.as_ref(), f.fog_end);
            gl.uniform_3_f32(l.fog_color.as_ref(), f.fog_color[0], f.fog_color[1], f.fog_color[2]);
            gl.uniform_1_f32(l.time.as_ref(), f.time);
            let n = f.lights.len().min(MAX_LIGHTS);
            let mut pos = [0.0f32; MAX_LIGHTS * 4];
            let mut col = [0.0f32; MAX_LIGHTS * 3];
            let mut room = [0.0f32; MAX_LIGHTS * 2];
            for (i, li) in f.lights.iter().take(n).enumerate() {
                pos[i * 4..i * 4 + 4].copy_from_slice(&[li.pos.x, li.pos.y, li.pos.z, li.radius]);
                col[i * 3..i * 3 + 3].copy_from_slice(&li.color);
                room[i * 2..i * 2 + 2].copy_from_slice(&[li.room, li.spill]);
            }
            gl.uniform_4_f32_slice(l.light_pos.as_ref(), &pos);
            gl.uniform_3_f32_slice(l.light_col.as_ref(), &col);
            gl.uniform_2_f32_slice(l.light_room.as_ref(), &room);
            gl.uniform_1_i32(l.light_count.as_ref(), n as i32);
        }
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

    pub fn set_cull(&self, gl: &glow::Context, on: bool) {
        unsafe {
            if on {
                gl.enable(glow::CULL_FACE);
            } else {
                gl.disable(glow::CULL_FACE);
            }
        }
    }

    pub fn draw(&self, gl: &glow::Context, mesh: &GpuMesh, model: &Mat4, look: &Look) {
        let l = &self.l;
        unsafe {
            gl.uniform_matrix_4_f32_slice(l.model.as_ref(), false, &model.to_cols_array());
            gl.uniform_4_f32(l.color.as_ref(), look.tint[0], look.tint[1], look.tint[2], look.tint[3]);
            gl.uniform_1_f32(l.emissive.as_ref(), look.emissive);
            gl.uniform_1_i32(l.pattern.as_ref(), look.pattern);
            gl.uniform_1_f32(l.base.as_ref(), look.base_y);
            gl.uniform_1_f32(l.room.as_ref(), look.room);
            gl.uniform_1_i32(l.outdoor.as_ref(), look.outdoor as i32);
        }
        mesh.draw(gl);
    }
}
