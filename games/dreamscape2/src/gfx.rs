//! Game-side GL: the mesh and sky programs, a small primitive library and the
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
    pub time: f32,
    pub sun: Vec3,
    pub sun_color: [f32; 3],
    pub ambient: [f32; 3],
    pub fog_color: [f32; 3],
    pub fog_start: f32,
    pub fog_end: f32,
    pub snap: [f32; 2],
    pub accent: [f32; 3],
    pub pattern: i32,
    /// Per-dream texture warp: amount, frequency, phase.
    pub warp: [f32; 3],
    /// The pool of sight: x, z, radius, how dark it is outside.
    pub spot: [f32; 4],
    pub pal: [[f32; 3]; 5],
    pub pal_n: i32,
    pub bands: f32,
    pub nk: [f32; 2],
    pub waves: [[f32; 3]; 4],
    pub glow: f32,
    pub breathe: f32,
    pub rise: f32,
    pub pulse: f32,
    /// The mood look (see mood.rs): which, and how strongly.
    pub style: i32,
    pub style_k: f32,
    pub lights: Vec<(Vec3, f32, [f32; 3])>,
}

pub struct Prims {
    pub cube: GpuMesh,
    pub sphere: GpuMesh,
    pub cylinder: GpuMesh,
    pub cone: GpuMesh,
    pub octa: GpuMesh,
    pub torus: GpuMesh,
    pub gem: GpuMesh,
    pub spiky: GpuMesh,
    pub knot: GpuMesh,
    pub helix: GpuMesh,
    pub mobius: GpuMesh,
    pub frame: GpuMesh,
    /// The Blender parts, in `blend::Part` order.
    pub blend: Vec<GpuMesh>,
}

/// A cone of base radius 0.5 at y = -0.5 and apex at y = 0.5.
pub fn cone_mesh(segments: u32) -> MeshData {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let slope = Vec3::new(1.0, 0.5, 0.0).normalize();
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

/// Eight flat faces, tips at +-0.5 on every axis.
pub fn octahedron_mesh() -> MeshData {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for sx in [-1.0f32, 1.0] {
        for sy in [-1.0f32, 1.0] {
            for sz in [-1.0f32, 1.0] {
                let a = Vec3::new(0.5 * sx, 0.0, 0.0);
                let b = Vec3::new(0.0, 0.5 * sy, 0.0);
                let c = Vec3::new(0.0, 0.0, 0.5 * sz);
                let mut n = (b - a).cross(c - a).normalize();
                let flip = n.dot(Vec3::new(sx, sy, sz)) < 0.0;
                if flip {
                    n = -n;
                }
                let base = vertices.len() as u32;
                for (p, uv) in [(a, [0.0, 0.0]), (b, [1.0, 0.0]), (c, [0.5, 1.0])] {
                    vertices.push(Vertex { position: p.to_array(), normal: n.to_array(), uv, color: [0.0; 3] });
                }
                if flip {
                    indices.extend_from_slice(&[base, base + 2, base + 1]);
                } else {
                    indices.extend_from_slice(&[base, base + 1, base + 2]);
                }
            }
        }
    }
    MeshData { vertices, indices }
}

/// A ring lying in the XY plane.
pub fn torus_mesh(major_seg: u32, minor_seg: u32, major: f32, minor: f32) -> MeshData {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for i in 0..=major_seg {
        let u = i as f32 / major_seg as f32 * std::f32::consts::TAU;
        let (su, cu) = u.sin_cos();
        for j in 0..=minor_seg {
            let v = j as f32 / minor_seg as f32 * std::f32::consts::TAU;
            let (sv, cv) = v.sin_cos();
            let r = major + minor * cv;
            let n = Vec3::new(cv * cu, cv * su, sv);
            vertices.push(Vertex { position: [r * cu, r * su, minor * sv], normal: n.to_array(), uv: [i as f32 / major_seg as f32, j as f32 / minor_seg as f32], color: [0.0; 3] });
        }
    }
    let row = minor_seg + 1;
    for i in 0..major_seg {
        for j in 0..minor_seg {
            let a = i * row + j;
            let b = a + row;
            indices.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
        }
    }
    MeshData { vertices, indices }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mesh {
    Cube,
    Sphere,
    Cylinder,
    Cone,
    /// The dreamer's crystal.
    Octahedron,
    /// A flat ring (major radius 0.5).
    Torus,
    /// A faceted icosahedron, radius 0.5.
    Gem,
    /// A star of twenty spikes, radius 0.5.
    Spiky,
    /// A (2,3) torus knot.
    Knot,
    /// A rising spiral, three turns.
    Helix,
    /// A twisted ribbon.
    Mobius,
    /// The wire edges of a unit cube.
    Frame,
    /// A part sculpted in Blender (see `blend.rs`).
    Blend(crate::blend::Part),
}

/// Per-draw options.
#[derive(Clone, Copy)]
pub struct Look {
    pub color: [f32; 4],
    pub emissive: f32,
    /// How much of the dream's surface pattern shows (0 = flat).
    pub pattern: f32,
    pub breathe: bool,
}

impl Look {
    pub fn flat(c: [f32; 3]) -> Look {
        Look { color: [c[0], c[1], c[2], 1.0], emissive: 0.0, pattern: 0.0, breathe: false }
    }
    pub fn glow(c: [f32; 3], e: f32) -> Look {
        Look { color: [c[0], c[1], c[2], 1.0], emissive: e, pattern: 0.0, breathe: false }
    }
    pub fn alpha(mut self, a: f32) -> Look {
        self.color[3] = a;
        self
    }
}

pub struct Gfx {
    mesh: glow::Program,
    sky: glow::Program,
    sky_vao: glow::VertexArray,
    pub prims: Prims,
    loc: std::collections::HashMap<&'static str, Option<glow::UniformLocation>>,
    breathe: std::cell::Cell<f32>,
    /// The current dream's ground: one soft mesh per plane.
    ground: Vec<Option<GpuMesh>>,
}

const UNIFORMS: [&str; 39] = [
    "uModel", "uView", "uProj", "uColor", "uSun", "uSunColor", "uAmbient", "uLightPos", "uLightCol", "uLightCount", "uSnap",
    "uFogStart", "uFogEnd", "uFogCap", "uBreathe", "uRise", "uTime", "uPulse", "uEmissive", "uAccent", "uFogColor",
    "uPattern", "uPatternAmt", "uClay", "uClayMove", "uGlow", "uA", "uB", "uC", "uD", "uWarp", "uSpot", "uPal", "uPalN", "uBands", "uNK", "uWv",
    "uStyle", "uStyleK",
];

impl Gfx {
    pub fn new(gl: &glow::Context) -> Result<Self> {
        let mesh = link_program(gl, MESH_VERT, MESH_FRAG)?;
        let sky = link_program(gl, SKY_VERT, SKY_FRAG)?;
        let mut loc = std::collections::HashMap::new();
        for n in UNIFORMS {
            loc.insert(n, unsafe { gl.get_uniform_location(mesh, n) });
        }
        let prims = Prims {
            cube: GpuMesh::upload(gl, &primitives::cube())?,
            sphere: GpuMesh::upload(gl, &primitives::uv_sphere(12, 8))?,
            cylinder: GpuMesh::upload(gl, &primitives::cylinder(12))?,
            cone: GpuMesh::upload(gl, &cone_mesh(12))?,
            octa: GpuMesh::upload(gl, &octahedron_mesh())?,
            torus: GpuMesh::upload(gl, &torus_mesh(28, 10, 0.5, 0.12))?,
            gem: GpuMesh::upload(gl, &crate::shapes::gem_mesh())?,
            spiky: GpuMesh::upload(gl, &crate::shapes::spiky_mesh())?,
            knot: GpuMesh::upload(gl, &crate::shapes::knot_mesh())?,
            helix: GpuMesh::upload(gl, &crate::shapes::helix_mesh())?,
            mobius: GpuMesh::upload(gl, &crate::shapes::mobius_mesh())?,
            frame: GpuMesh::upload(gl, &crate::shapes::frame_mesh())?,
            blend: crate::blend::load_all().iter().map(|m| GpuMesh::upload(gl, m)).collect::<Result<_>>()?,
        };
        let sky_vao = unsafe { gl.create_vertex_array().map_err(anyhow::Error::msg)? };
        Ok(Self { mesh, sky, sky_vao, prims, loc, breathe: std::cell::Cell::new(0.0), ground: vec![] })
    }

    fn l(&self, n: &'static str) -> Option<&glow::UniformLocation> {
        self.loc.get(n).and_then(|o| o.as_ref())
    }

    pub fn draw_sky(&self, gl: &glow::Context, f: &Frame, horizon: [f32; 3], zenith: [f32; 3], stars: f32) {
        let vp = (f.proj * f.view).inverse();
        unsafe {
            gl.depth_mask(false);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::DEPTH_TEST);
            gl.use_program(Some(self.sky));
            let u = |n: &str| gl.get_uniform_location(self.sky, n);
            gl.uniform_matrix_4_f32_slice(u("uInvViewProj").as_ref(), false, &vp.to_cols_array());
            gl.uniform_3_f32(u("uHorizon").as_ref(), horizon[0], horizon[1], horizon[2]);
            gl.uniform_3_f32(u("uZenith").as_ref(), zenith[0], zenith[1], zenith[2]);
            gl.uniform_1_f32(u("uTime").as_ref(), f.time);
            gl.uniform_1_f32(u("uStars").as_ref(), stars);
            gl.bind_vertex_array(Some(self.sky_vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.depth_mask(true);
            gl.enable(glow::DEPTH_TEST);
        }
    }

    pub fn begin_meshes(&self, gl: &glow::Context, f: &Frame) {
        self.breathe.set(f.breathe);
        unsafe {
            gl.use_program(Some(self.mesh));
            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LEQUAL);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
            gl.uniform_matrix_4_f32_slice(self.l("uView"), false, &f.view.to_cols_array());
            gl.uniform_matrix_4_f32_slice(self.l("uProj"), false, &f.proj.to_cols_array());
            gl.uniform_3_f32(self.l("uSun"), f.sun.x, f.sun.y, f.sun.z);
            gl.uniform_3_f32(self.l("uSunColor"), f.sun_color[0], f.sun_color[1], f.sun_color[2]);
            gl.uniform_3_f32(self.l("uAmbient"), f.ambient[0], f.ambient[1], f.ambient[2]);
            gl.uniform_2_f32(self.l("uSnap"), f.snap[0], f.snap[1]);
            gl.uniform_1_f32(self.l("uFogStart"), f.fog_start);
            gl.uniform_1_f32(self.l("uFogEnd"), f.fog_end);
            gl.uniform_1_f32(self.l("uFogCap"), 1.0);
            gl.uniform_3_f32(self.l("uFogColor"), f.fog_color[0], f.fog_color[1], f.fog_color[2]);
            gl.uniform_3_f32(self.l("uAccent"), f.accent[0], f.accent[1], f.accent[2]);
            gl.uniform_1_i32(self.l("uPattern"), f.pattern);
            gl.uniform_3_f32(self.l("uWarp"), f.warp[0], f.warp[1], f.warp[2]);
            let pal: Vec<f32> = f.pal.iter().flatten().copied().collect();
            gl.uniform_3_f32_slice(self.l("uPal"), &pal);
            gl.uniform_1_i32(self.l("uPalN"), f.pal_n);
            gl.uniform_1_f32(self.l("uBands"), f.bands);
            gl.uniform_2_f32(self.l("uNK"), f.nk[0], f.nk[1]);
            let wv: Vec<f32> = f.waves.iter().flatten().copied().collect();
            gl.uniform_3_f32_slice(self.l("uWv"), &wv);
            gl.uniform_4_f32(self.l("uSpot"), f.spot[0], f.spot[1], f.spot[2], f.spot[3]);
            gl.uniform_1_f32(self.l("uGlow"), f.glow);
            gl.uniform_1_f32(self.l("uRise"), f.rise);
            gl.uniform_1_f32(self.l("uTime"), f.time);
            gl.uniform_1_f32(self.l("uPulse"), f.pulse);
            gl.uniform_1_i32(self.l("uStyle"), f.style);
            gl.uniform_1_f32(self.l("uStyleK"), f.style_k);
            gl.uniform_1_f32(self.l("uClay"), 0.0);
            gl.uniform_1_f32(self.l("uClayMove"), 0.0);
            let n = f.lights.len().min(12);
            let mut pos = [0.0f32; 48];
            let mut col = [0.0f32; 36];
            for (i, (p, r, c)) in f.lights.iter().take(n).enumerate() {
                pos[i * 4..i * 4 + 4].copy_from_slice(&[p.x, p.y, p.z, *r]);
                col[i * 3..i * 3 + 3].copy_from_slice(c);
            }
            gl.uniform_4_f32_slice(self.l("uLightPos"), &pos);
            gl.uniform_3_f32_slice(self.l("uLightCol"), &col);
            gl.uniform_1_i32(self.l("uLightCount"), n as i32);
        }
    }

    /// Fog cap for what is drawn next (below 1.0 keeps things readable far away).
    pub fn set_fog_cap(&self, gl: &glow::Context, cap: f32) {
        unsafe { gl.uniform_1_f32(self.l("uFogCap"), cap) };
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

    pub fn mesh(&self, m: Mesh) -> &GpuMesh {
        match m {
            Mesh::Cube => &self.prims.cube,
            Mesh::Sphere => &self.prims.sphere,
            Mesh::Cylinder => &self.prims.cylinder,
            Mesh::Cone => &self.prims.cone,
            Mesh::Octahedron => &self.prims.octa,
            Mesh::Torus => &self.prims.torus,
            Mesh::Gem => &self.prims.gem,
            Mesh::Spiky => &self.prims.spiky,
            Mesh::Knot => &self.prims.knot,
            Mesh::Helix => &self.prims.helix,
            Mesh::Mobius => &self.prims.mobius,
            Mesh::Frame => &self.prims.frame,
            Mesh::Blend(p) => &self.prims.blend[p as usize],
        }
    }

    /// Replace the dream's ground meshes, one per plane.
    pub fn set_grounds(&mut self, gl: &glow::Context, data: Vec<Option<MeshData>>) {
        for old in self.ground.drain(..).flatten() {
            unsafe { old.destroy(gl) };
        }
        self.ground = data.iter().map(|d| d.as_ref().and_then(|d| GpuMesh::upload(gl, d).ok())).collect();
    }
    pub fn has_ground(&self, i: usize) -> bool {
        self.ground.get(i).map_or(false, |g| g.is_some())
    }
    pub fn draw_ground(&self, gl: &glow::Context, i: usize, offset: Vec3, look: &Look) {
        let Some(Some(m)) = self.ground.get(i) else { return };
        unsafe {
            gl.uniform_matrix_4_f32_slice(self.l("uModel"), false, &Mat4::from_translation(offset).to_cols_array());
            gl.uniform_4_f32(self.l("uColor"), look.color[0], look.color[1], look.color[2], look.color[3]);
            gl.uniform_1_f32(self.l("uEmissive"), look.emissive);
            gl.uniform_1_f32(self.l("uPatternAmt"), look.pattern);
            gl.uniform_1_f32(self.l("uBreathe"), 0.0);
            gl.disable(glow::CULL_FACE);
        }
        m.draw(gl);
        unsafe { gl.enable(glow::CULL_FACE) };
    }

    /// Everything drawn until the next call is modelling clay (k 0..1): thumbprint dents
    /// and a jelly squash-and-stretch (mesh.vert / mesh.frag `uClay`).
    pub fn set_clay(&self, gl: &glow::Context, k: f32) {
        // Debug: DREAMSCAPE_NOCLAY=1 draws everything as before, for comparisons.
        self.set_clay_parts(gl, k, k);
    }

    /// Clay shading `shade` and clay movement `wobble` (lumps, boil, squash) apart: walls and
    /// floors take the look but must not move, or their seams would open.
    pub fn set_clay_parts(&self, gl: &glow::Context, shade: f32, wobble: f32) {
        let off = std::env::var_os("DREAMSCAPE_NOCLAY").is_some();
        unsafe {
            gl.uniform_1_f32(self.l("uClay"), if off { 0.0 } else { shade });
            gl.uniform_1_f32(self.l("uClayMove"), if off { 0.0 } else { wobble });
        }
    }

    pub fn draw(&self, gl: &glow::Context, m: Mesh, model: &Mat4, look: &Look) {
        unsafe {
            gl.uniform_matrix_4_f32_slice(self.l("uModel"), false, &model.to_cols_array());
            gl.uniform_4_f32(self.l("uColor"), look.color[0], look.color[1], look.color[2], look.color[3]);
            gl.uniform_1_f32(self.l("uEmissive"), look.emissive);
            gl.uniform_1_f32(self.l("uPatternAmt"), look.pattern);
            gl.uniform_1_f32(self.l("uBreathe"), if look.breathe { self.breathe.get() } else { 0.0 });
        }
        // The giants' frames (`models::Basis`) are mirrored; the primitives are closed
        // and symmetric enough not to care, but a sculpted part would turn inside out.
        let flip = matches!(m, Mesh::Blend(_)) && model.determinant() < 0.0;
        if flip {
            unsafe { gl.front_face(glow::CW) };
        }
        self.mesh(m).draw(gl);
        if flip {
            unsafe { gl.front_face(glow::CCW) };
        }
    }
}

pub fn xform(pos: Vec3, scale: Vec3) -> Mat4 {
    Mat4::from_scale_rotation_translation(scale, dust_engine::glam::Quat::IDENTITY, pos)
}

pub fn xform_rot(pos: Vec3, scale: Vec3, yaw: f32, pitch: f32, roll: f32) -> Mat4 {
    Mat4::from_scale_rotation_translation(scale, dust_engine::glam::Quat::from_euler(dust_engine::glam::EulerRot::YXZ, yaw, pitch, roll), pos)
}
