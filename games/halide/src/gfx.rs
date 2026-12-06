//! Game-side GL: mesh and sky programs, a few primitives, and the small offscreen target
//! the whole 3D scene is drawn into before it is snapped to the palette.

use anyhow::Result;
use dust_engine::glam::{Mat4, Vec3};
use dust_engine::glow::{self, HasContext};
use dust_engine::mesh::{primitives, GpuMesh, MeshData, Vertex};
use dust_engine::shader::link_program;

pub const MESH_VERT: &str = include_str!("../assets/shaders/mesh.vert");
pub const MESH_FRAG: &str = include_str!("../assets/shaders/mesh.frag");
pub const SKY_FRAG: &str = include_str!("../assets/shaders/sky.frag");

const SKY_VERT: &str = r#"
#version 330 core
out vec2 vClipPos;
void main() {
    vec2 p[3] = vec2[3](vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    gl_Position = vec4(p[gl_VertexID], 0.0, 1.0);
    vClipPos = p[gl_VertexID];
}
"#;

#[derive(Clone)]
pub struct Frame {
    pub view: Mat4,
    pub proj: Mat4,
    pub time: f32,
    pub sun_dir: Vec3,
    pub sun_color: [f32; 3],
    pub ambient: [f32; 3],
    pub fog_color: [f32; 3],
    pub horizon: [f32; 3],
    pub zenith: [f32; 3],
    pub stars: f32,
    pub fog_start: f32,
    pub fog_end: f32,
    pub snap: [f32; 2],
    pub fog_floor: f32,
    pub ground_fog: f32,
    /// Up to 8 point lights: (pos, radius, rgb).
    pub lights: Vec<(Vec3, f32, [f32; 3])>,
}

pub struct Prims {
    pub cube: GpuMesh,
    pub sphere: GpuMesh,
    pub cylinder: GpuMesh,
}

struct Locs {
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
}

/// A small colour+depth target.
pub struct Target {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    depth: glow::Renderbuffer,
    pub w: i32,
    pub h: i32,
}

impl Target {
    pub fn new(gl: &glow::Context, w: i32, h: i32) -> Result<Self> {
        unsafe {
            let tex = gl.create_texture().map_err(anyhow::Error::msg)?;
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0, glow::RGBA, glow::UNSIGNED_BYTE, None);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
            let depth = gl.create_renderbuffer().map_err(anyhow::Error::msg)?;
            gl.bind_renderbuffer(glow::RENDERBUFFER, Some(depth));
            gl.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT24, w, h);
            let fbo = gl.create_framebuffer().map_err(anyhow::Error::msg)?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
            gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, Some(depth));
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            Ok(Self { fbo, tex, depth, w, h })
        }
    }

    pub fn bind(&self, gl: &glow::Context) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.viewport(0, 0, self.w, self.h);
        }
    }

    /// RGBA, top row first.
    pub fn read(&self, gl: &glow::Context) -> Vec<u8> {
        let mut buf = vec![0u8; (self.w * self.h * 4) as usize];
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            gl.read_pixels(0, 0, self.w, self.h, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(&mut buf));
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        let row = (self.w * 4) as usize;
        let mut out = vec![0u8; buf.len()];
        for y in 0..self.h as usize {
            let src = (self.h as usize - 1 - y) * row;
            out[y * row..(y + 1) * row].copy_from_slice(&buf[src..src + row]);
        }
        out
    }

    /// # Safety
    /// The target must not be used afterwards.
    pub unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_framebuffer(self.fbo);
        gl.delete_texture(self.tex);
        gl.delete_renderbuffer(self.depth);
    }
}

pub struct Gfx {
    mesh: glow::Program,
    locs: Locs,
    sky: glow::Program,
    sky_vao: glow::VertexArray,
    pub prims: Prims,
    pub models: Vec<GpuMesh>,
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
        };
        let prims = Prims { cube: GpuMesh::upload(gl, &primitives::cube())?, sphere: GpuMesh::upload(gl, &primitives::uv_sphere(8, 6))?, cylinder: GpuMesh::upload(gl, &primitives::cylinder(14))? };
        let sky_vao = unsafe { gl.create_vertex_array().map_err(anyhow::Error::msg)? };
        let models = crate::models::Model::ALL.iter().map(|m| GpuMesh::upload(gl, &crate::models::mesh(*m))).collect::<Result<Vec<_>>>()?;
        Ok(Self { mesh, locs, sky, sky_vao, prims, models })
    }

    pub fn upload(&self, gl: &glow::Context, data: &MeshData) -> Result<GpuMesh> {
        GpuMesh::upload(gl, data)
    }

    pub fn draw_sky(&self, gl: &glow::Context, f: &Frame) {
        let vp = (f.proj * f.view).inverse();
        unsafe {
            gl.depth_mask(false);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::DEPTH_TEST);
            gl.use_program(Some(self.sky));
            let u = |n: &str| gl.get_uniform_location(self.sky, n);
            gl.uniform_matrix_4_f32_slice(u("uInvViewProj").as_ref(), false, &vp.to_cols_array());
            gl.uniform_3_f32(u("uSunDir").as_ref(), f.sun_dir.x, f.sun_dir.y, f.sun_dir.z);
            gl.uniform_3_f32(u("uSunColor").as_ref(), f.sun_color[0], f.sun_color[1], f.sun_color[2]);
            gl.uniform_3_f32(u("uHorizon").as_ref(), f.horizon[0], f.horizon[1], f.horizon[2]);
            gl.uniform_3_f32(u("uZenith").as_ref(), f.zenith[0], f.zenith[1], f.zenith[2]);
            gl.uniform_1_f32(u("uStars").as_ref(), f.stars);
            gl.uniform_1_f32(u("uTime").as_ref(), f.time);
            gl.bind_vertex_array(Some(self.sky_vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.depth_mask(true);
            gl.enable(glow::DEPTH_TEST);
        }
    }

    pub fn begin_meshes(&self, gl: &glow::Context, f: &Frame) {
        let l = &self.locs;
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
            let n = f.lights.len().min(8);
            let mut pos = [0.0f32; 32];
            let mut col = [0.0f32; 24];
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

    pub fn set_sway(&self, gl: &glow::Context, t: f32) {
        unsafe { gl.uniform_1_f32(self.locs.sway.as_ref(), t) };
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

    /// Whether baked vertex colour is used (1) or only the flat tint (0).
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

#[allow(dead_code)]
fn _v(_: Vertex) {}
