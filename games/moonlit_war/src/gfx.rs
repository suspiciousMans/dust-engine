//! Game-side GL: the mesh/sky programs, a small primitive library and the
//! draw helper. The engine owns the offscreen target, bloom and composite.

use anyhow::Result;
use dust_engine::glam::{Mat4, Vec3};
use dust_engine::glow::{self, HasContext};
use dust_engine::mesh::{primitives, GpuMesh, MeshData, Vertex};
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
    pub eye: Vec3,
    pub time: f32,
    /// Where the moon sits in the sky.
    pub moon_dir: Vec3,
    /// Direction the moonlight arrives from (higher than the sky moon so ground reads).
    pub light_dir: Vec3,
    pub fog_color: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    pub snap: [f32; 2],
    /// Height below which low fog pools, and how thick it is (0..1).
    pub fog_floor: f32,
    pub ground_fog: f32,
    /// Moon shadow offset (0 = full) and how warm/red it has turned.
    pub moon_phase: f32,
    pub moon_tint: f32,
    /// Up to 12 point lights: (pos, radius, rgb).
    pub lights: Vec<(Vec3, f32, [f32; 3])>,
}

pub struct Prims {
    pub cube: GpuMesh,
    pub sphere: GpuMesh,
    pub cylinder: GpuMesh,
    pub cone: GpuMesh,
}

/// A cone of base radius 0.5 at y = -0.5 and apex at y = 0.5.
pub fn cone_mesh(segments: u32) -> MeshData {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let slope = Vec3::new(1.0, 0.5, 0.0).normalize(); // normal tilt for r=0.5,h=1
    for s in 0..=segments {
        let u = s as f32 / segments as f32;
        let (sin, cos) = (u * std::f32::consts::TAU).sin_cos();
        let n = Vec3::new(cos * slope.x, slope.y, sin * slope.x).normalize();
        vertices.push(Vertex { position: [cos * 0.5, -0.5, sin * 0.5], normal: n.to_array(), uv: [u, 1.0], color: [0.0; 3] });
        vertices.push(Vertex { position: [0.0, 0.5, 0.0], normal: n.to_array(), uv: [u, 0.0], color: [0.0; 3] });
    }
    for s in 0..segments {
        let a = s * 2;
        indices.extend_from_slice(&[a, a + 1, a + 2]);
    }
    // Base cap.
    let c = vertices.len() as u32;
    vertices.push(Vertex { position: [0.0, -0.5, 0.0], normal: [0.0, -1.0, 0.0], uv: [0.5, 0.5], color: [0.0; 3] });
    for s in 0..=segments {
        let (sin, cos) = ((s as f32 / segments as f32) * std::f32::consts::TAU).sin_cos();
        vertices.push(Vertex { position: [cos * 0.5, -0.5, sin * 0.5], normal: [0.0, -1.0, 0.0], uv: [0.5, 0.5], color: [0.0; 3] });
    }
    for s in 0..segments {
        indices.extend_from_slice(&[c, c + 2 + s, c + 1 + s]);
    }
    MeshData { vertices, indices }
}

struct MeshLocs {
    model: Option<glow::UniformLocation>,
    view: Option<glow::UniformLocation>,
    proj: Option<glow::UniformLocation>,
    color: Option<glow::UniformLocation>,
    emissive: Option<glow::UniformLocation>,
    terrain: Option<glow::UniformLocation>,
    vc: Option<glow::UniformLocation>,
    moon_dir: Option<glow::UniformLocation>,
    moon_color: Option<glow::UniformLocation>,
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
}

pub struct Gfx {
    mesh: glow::Program,
    locs: MeshLocs,
    sky: glow::Program,
    sky_vao: glow::VertexArray,
    pub prims: Prims,
    /// Sculpted models, indexed by `Model::index`.
    pub models: Vec<GpuMesh>,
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
            terrain: u("uTerrain"),
            vc: u("uVc"),
            moon_dir: u("uMoonDir"),
            moon_color: u("uMoonColor"),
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
        };
        let prims = Prims {
            cube: GpuMesh::upload(gl, &primitives::cube())?,
            sphere: GpuMesh::upload(gl, &primitives::uv_sphere(10, 7))?,
            cylinder: GpuMesh::upload(gl, &primitives::cylinder(10))?,
            cone: GpuMesh::upload(gl, &cone_mesh(10))?,
        };
        let sky_vao = unsafe { gl.create_vertex_array().map_err(anyhow::Error::msg)? };
        let models = crate::models::Model::ALL.iter().map(|m| GpuMesh::upload(gl, &m.mesh())).collect::<Result<Vec<_>>>()?;
        Ok(Self { mesh, locs, sky, sky_vao, prims, models })
    }

    /// Draws the sky (call right after `begin_scene`).
    pub fn draw_sky(&self, gl: &glow::Context, f: &Frame, moon_radius: f32, horizon: [f32; 3], zenith: [f32; 3]) {
        let vp = (f.proj * f.view).inverse();
        unsafe {
            gl.depth_mask(false);
            gl.disable(glow::CULL_FACE);
            gl.use_program(Some(self.sky));
            let u = |n: &str| gl.get_uniform_location(self.sky, n);
            gl.uniform_matrix_4_f32_slice(u("uInvViewProj").as_ref(), false, &vp.to_cols_array());
            gl.uniform_3_f32(u("uMoonDir").as_ref(), f.moon_dir.x, f.moon_dir.y, f.moon_dir.z);
            gl.uniform_1_f32(u("uMoonRadius").as_ref(), moon_radius);
            gl.uniform_3_f32(u("uHorizon").as_ref(), horizon[0], horizon[1], horizon[2]);
            gl.uniform_3_f32(u("uZenith").as_ref(), zenith[0], zenith[1], zenith[2]);
            gl.uniform_1_f32(u("uTime").as_ref(), f.time);
            gl.uniform_1_f32(u("uPhase").as_ref(), f.moon_phase);
            gl.uniform_1_f32(u("uTint").as_ref(), f.moon_tint);
            gl.bind_vertex_array(Some(self.sky_vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.depth_mask(true);
        }
    }

    /// Uploads the per-frame uniforms and makes the mesh program current.
    pub fn begin_meshes(&self, gl: &glow::Context, f: &Frame) {
        let l = &self.locs;
        unsafe {
            gl.use_program(Some(self.mesh));
            gl.enable(glow::DEPTH_TEST);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
            gl.uniform_matrix_4_f32_slice(l.view.as_ref(), false, &f.view.to_cols_array());
            gl.uniform_matrix_4_f32_slice(l.proj.as_ref(), false, &f.proj.to_cols_array());
            gl.uniform_3_f32(l.moon_dir.as_ref(), f.light_dir.x, f.light_dir.y, f.light_dir.z);
            gl.uniform_3_f32(l.moon_color.as_ref(), 0.50, 0.64, 0.92);
            gl.uniform_3_f32(l.ambient.as_ref(), 0.13, 0.17, 0.27);
            gl.uniform_2_f32(l.snap.as_ref(), f.snap[0], f.snap[1]);
            gl.uniform_1_f32(l.fog_start.as_ref(), f.fog_start);
            gl.uniform_1_f32(l.fog_end.as_ref(), f.fog_end);
            gl.uniform_1_f32(l.fog_cap.as_ref(), 1.0);
            gl.uniform_3_f32(l.fog_color.as_ref(), f.fog_color[0], f.fog_color[1], f.fog_color[2]);
            gl.uniform_1_f32(l.fog_floor.as_ref(), f.fog_floor);
            gl.uniform_1_f32(l.ground_fog.as_ref(), f.ground_fog);
            gl.uniform_1_f32(l.time.as_ref(), f.time);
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
            gl.uniform_1_i32(l.terrain.as_ref(), 0);
        }
    }

    /// Fog cap for what is drawn next: 1.0 swallows distant things entirely,
    /// below 1.0 keeps landmarks readable as silhouettes.
    pub fn set_fog_cap(&self, gl: &glow::Context, cap: f32) {
        unsafe { gl.uniform_1_f32(self.locs.fog_cap.as_ref(), cap) };
    }

    pub fn set_terrain(&self, gl: &glow::Context, on: bool) {
        unsafe { gl.uniform_1_i32(self.locs.terrain.as_ref(), on as i32) };
    }

    /// Enables alpha blending for ghosts (depth writes off).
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
