//! Game-side GL: the mesh program, the light-map texture and a draw helper.
//! The engine owns the offscreen target, bloom and composite.

use anyhow::Result;
use dust_engine::glam::{Mat4, Vec3};
use dust_engine::glow::{self, HasContext};
use dust_engine::mesh::{primitives, GpuMesh};
use dust_engine::shader::link_program;

use crate::light::{LH, LW};
use crate::map::{H, TILE, W};
use crate::sim::Town;

pub const MESH_VERT: &str = include_str!("../assets/shaders/mesh.vert");
pub const MESH_FRAG: &str = include_str!("../assets/shaders/mesh.frag");
pub const POST_FRAG: &str = include_str!("../assets/shaders/post.frag");

#[derive(Clone)]
pub struct Frame {
    pub view: Mat4,
    pub proj: Mat4,
    pub time: f32,
    pub snap: [f32; 2],
    pub dim: f32,
    pub sky: [f32; 3],
}

#[derive(Clone, Copy)]
pub struct Style {
    pub color: [f32; 4],
    pub emissive: f32,
    /// 0 normal, 1 shows through the unknown, 2 ignores the light map.
    pub unlit: f32,
    pub vc: f32,
    pub water: bool,
}

impl Style {
    pub fn solid() -> Self {
        Self { color: [1.0; 4], emissive: 0.0, unlit: 0.0, vc: 1.0, water: false }
    }
    pub fn tint(c: [f32; 3]) -> Self {
        Self { color: [c[0], c[1], c[2], 1.0], vc: 0.0, ..Self::solid() }
    }
    pub fn glow(c: [f32; 3], e: f32) -> Self {
        Self { color: [c[0], c[1], c[2], 1.0], emissive: e, vc: 0.0, ..Self::solid() }
    }
    pub fn alpha(mut self, a: f32) -> Self {
        self.color[3] = a;
        self
    }
    pub fn unlit(mut self, u: f32) -> Self {
        self.unlit = u;
        self
    }
}

struct Locs {
    model: Option<glow::UniformLocation>,
    view: Option<glow::UniformLocation>,
    proj: Option<glow::UniformLocation>,
    color: Option<glow::UniformLocation>,
    emissive: Option<glow::UniformLocation>,
    unlit: Option<glow::UniformLocation>,
    vc: Option<glow::UniformLocation>,
    snap: Option<glow::UniformLocation>,
    time: Option<glow::UniformLocation>,
    dim: Option<glow::UniformLocation>,
    water: Option<glow::UniformLocation>,
    sky: Option<glow::UniformLocation>,
    map_rect: Option<glow::UniformLocation>,
    light_map: Option<glow::UniformLocation>,
}

pub struct Prims {
    pub cube: GpuMesh,
    pub sphere: GpuMesh,
    pub cylinder: GpuMesh,
}

pub struct Gfx {
    mesh: glow::Program,
    l: Locs,
    tex: glow::Texture,
    pub prims: Prims,
    buf: Vec<u8>,
}

impl Gfx {
    pub fn new(gl: &glow::Context) -> Result<Self> {
        let mesh = link_program(gl, MESH_VERT, MESH_FRAG)?;
        let u = |n: &str| unsafe { gl.get_uniform_location(mesh, n) };
        let l = Locs {
            model: u("uModel"),
            view: u("uView"),
            proj: u("uProj"),
            color: u("uColor"),
            emissive: u("uEmissive"),
            unlit: u("uUnlit"),
            vc: u("uVc"),
            snap: u("uSnap"),
            time: u("uTime"),
            dim: u("uDim"),
            water: u("uWater"),
            sky: u("uSky"),
            map_rect: u("uMapRect"),
            light_map: u("uLightMap"),
        };
        let tex = unsafe {
            let t = gl.create_texture().map_err(anyhow::Error::msg)?;
            gl.bind_texture(glow::TEXTURE_2D, Some(t));
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, LW as i32, LH as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, Some(&vec![0u8; LW * LH * 4]));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            t
        };
        let prims = Prims {
            cube: GpuMesh::upload(gl, &primitives::cube())?,
            sphere: GpuMesh::upload(gl, &primitives::uv_sphere(12, 8))?,
            cylinder: GpuMesh::upload(gl, &primitives::cylinder(16))?,
        };
        Ok(Self { mesh, l, tex, prims, buf: vec![0; LW * LH * 4] })
    }

    /// Writes the town's light and what has been seen into the map texture.
    pub fn upload_light(&mut self, gl: &glow::Context, t: &Town) {
        for j in 0..LH {
            for i in 0..LW {
                let k = (j * LW + i) * 4;
                let tile = (j / 2) * W + i / 2;
                self.buf[k] = (t.light.v[j * LW + i].clamp(0.0, 1.0) * 255.0) as u8;
                self.buf[k + 1] = if t.explored[tile] { 255 } else { 0 };
                self.buf[k + 2] = (t.light.tint[j * LW + i].clamp(0.0, 1.0) * 255.0) as u8;
                self.buf[k + 3] = 255;
            }
        }
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(self.tex));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, LW as i32, LH as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(&self.buf));
        }
    }

    pub fn begin(&self, gl: &glow::Context, f: &Frame) {
        let l = &self.l;
        unsafe {
            gl.clear_color(0.004, 0.006, 0.012, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            gl.use_program(Some(self.mesh));
            gl.enable(glow::DEPTH_TEST);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
            gl.disable(glow::BLEND);
            gl.depth_mask(true);
            gl.uniform_matrix_4_f32_slice(l.view.as_ref(), false, &f.view.to_cols_array());
            gl.uniform_matrix_4_f32_slice(l.proj.as_ref(), false, &f.proj.to_cols_array());
            gl.uniform_2_f32(l.snap.as_ref(), f.snap[0], f.snap[1]);
            gl.uniform_1_f32(l.time.as_ref(), f.time);
            gl.uniform_1_f32(l.dim.as_ref(), f.dim);
            gl.uniform_3_f32(l.sky.as_ref(), f.sky[0], f.sky[1], f.sky[2]);
            gl.uniform_4_f32(l.map_rect.as_ref(), 0.0, 0.0, 1.0 / (W as f32 * TILE), 1.0 / (H as f32 * TILE));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.tex));
            gl.uniform_1_i32(l.light_map.as_ref(), 0);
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

    pub fn draw(&self, gl: &glow::Context, mesh: &GpuMesh, model: &Mat4, s: &Style) {
        let l = &self.l;
        unsafe {
            gl.uniform_matrix_4_f32_slice(l.model.as_ref(), false, &model.to_cols_array());
            gl.uniform_4_f32(l.color.as_ref(), s.color[0], s.color[1], s.color[2], s.color[3]);
            gl.uniform_1_f32(l.emissive.as_ref(), s.emissive);
            gl.uniform_1_f32(l.unlit.as_ref(), s.unlit);
            gl.uniform_1_f32(l.vc.as_ref(), s.vc);
            gl.uniform_1_f32(l.water.as_ref(), s.water as i32 as f32);
        }
        mesh.draw(gl);
    }
}

pub fn v3(a: [f32; 3]) -> Vec3 {
    Vec3::from(a)
}
