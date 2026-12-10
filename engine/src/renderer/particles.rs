use glow::HasContext;

use crate::mesh::GpuMesh;
use crate::shader::link_program;

const VERTEX_SRC: &str = r#"
#version 330 core
layout (location = 0) in vec3 aPos;
layout (location = 1) in vec3 aNormal;
layout (location = 2) in vec2 aUV;

uniform mat4 uModel;
uniform mat4 uView;
uniform mat4 uProj;

void main() {
    gl_Position = uProj * uView * uModel * vec4(aPos, 1.0);
}
"#;

/// Instanced variant: the model matrix (locations 4..8) and colour
/// (location 8) come from per-instance attributes, so a whole emitter is
/// one draw call instead of one per particle.
const INSTANCED_VERTEX_SRC: &str = r#"
#version 330 core
layout (location = 0) in vec3 aPos;
layout (location = 4) in mat4 aModel;
layout (location = 8) in vec4 aColor;

uniform mat4 uView;
uniform mat4 uProj;
out vec4 vColor;

void main() {
    vColor = aColor;
    gl_Position = uProj * uView * aModel * vec4(aPos, 1.0);
}
"#;

const INSTANCED_FRAGMENT_SRC: &str = r#"
#version 330 core
in vec4 vColor;
out vec4 FragColor;
void main() {
    FragColor = vColor;
}
"#;

/// Floats per instance: a column-major mat4 then an RGBA colour.
const INSTANCE_FLOATS: usize = 20;
const MODEL_ATTR: u32 = 4;
const COLOR_ATTR: u32 = 8;

const FRAGMENT_SRC: &str = r#"
#version 330 core
out vec4 FragColor;
uniform vec4 uColor;
void main() {
    FragColor = uColor;
}
"#;

/// Draws particles as flat-colored, camera-facing (billboarded) quads —
/// unlike `mesh.vert`/`mesh.frag`, no texture/lighting/fog, just a per-draw
/// solid color with alpha. The first thing in the engine to use GL
/// blending: enabled only for the span between `begin`/`end`, so the rest
/// of the (opaque) pipeline is untouched. Not instanced — particle counts
/// are meant to stay low and PS2-chunky, so one draw call per particle
/// keeps this simple. [`Self::draw_batch`] is the instanced path the
/// renderer uses: runs of particles sharing a mesh go out as one draw.
pub struct ParticlePass {
    program: glow::Program,
    instanced: Option<Instanced>,
    scratch: std::cell::RefCell<Vec<f32>>,
    uniform_model: Option<glow::UniformLocation>,
    uniform_view: Option<glow::UniformLocation>,
    uniform_proj: Option<glow::UniformLocation>,
    uniform_color: Option<glow::UniformLocation>,
}

impl ParticlePass {
    pub fn new(gl: &glow::Context) -> anyhow::Result<Self> {
        let program = link_program(gl, VERTEX_SRC, FRAGMENT_SRC)?;
        Ok(Self {
            uniform_model: unsafe { gl.get_uniform_location(program, "uModel") },
            uniform_view: unsafe { gl.get_uniform_location(program, "uView") },
            uniform_proj: unsafe { gl.get_uniform_location(program, "uProj") },
            uniform_color: unsafe { gl.get_uniform_location(program, "uColor") },
            program,
            instanced: match Instanced::new(gl) {
                Ok(i) => Some(i),
                Err(e) => {
                    log::warn!("instanced particles unavailable, drawing one by one: {e}");
                    None
                }
            },
            scratch: std::cell::RefCell::new(Vec::new()),
        })
    }

    /// Draws every particle, batching consecutive particles that share a
    /// mesh into one instanced draw. Sets up and restores the same state as
    /// `begin`/`end`. Falls back to one draw per particle when the instanced
    /// program failed to build.
    pub fn draw_batch(
        &self,
        gl: &glow::Context,
        view: &[f32; 16],
        proj: &[f32; 16],
        particles: impl Iterator<Item = (std::sync::Arc<GpuMesh>, [f32; 16], [f32; 4])>,
    ) {
        let Some(inst) = &self.instanced else {
            self.begin(gl, view, proj);
            for (mesh, model, color) in particles {
                self.draw_particle(gl, &mesh, &model, color);
            }
            self.end(gl);
            return;
        };
        let mut scratch = self.scratch.borrow_mut();
        let mut current: Option<std::sync::Arc<GpuMesh>> = None;
        let mut started = false;
        for (mesh, model, color) in particles {
            if !started {
                inst.begin(gl, view, proj);
                started = true;
            }
            if current.as_ref().is_some_and(|c| !std::sync::Arc::ptr_eq(c, &mesh)) {
                inst.flush(gl, current.as_ref().unwrap(), &scratch);
                scratch.clear();
            }
            current = Some(mesh);
            scratch.extend_from_slice(&model);
            scratch.extend_from_slice(&color);
        }
        if let Some(mesh) = &current {
            inst.flush(gl, mesh, &scratch);
        }
        scratch.clear();
        if started {
            self.end(gl);
        }
    }

    /// Enables blending and disables depth *writes* (particles still test
    /// against existing scene depth, so real geometry still occludes them —
    /// they just don't occlude each other or write into the depth buffer).
    pub fn begin(&self, gl: &glow::Context, view: &[f32; 16], proj: &[f32; 16]) {
        unsafe {
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.depth_mask(false);
            gl.use_program(Some(self.program));
            gl.uniform_matrix_4_f32_slice(self.uniform_view.as_ref(), false, view);
            gl.uniform_matrix_4_f32_slice(self.uniform_proj.as_ref(), false, proj);
        }
    }

    pub fn draw_particle(&self, gl: &glow::Context, mesh: &GpuMesh, model: &[f32; 16], color: [f32; 4]) {
        unsafe {
            gl.uniform_matrix_4_f32_slice(self.uniform_model.as_ref(), false, model);
            gl.uniform_4_f32(self.uniform_color.as_ref(), color[0], color[1], color[2], color[3]);
        }
        mesh.draw(gl);
    }

    pub fn end(&self, gl: &glow::Context) {
        unsafe {
            gl.depth_mask(true);
            gl.disable(glow::BLEND);
        }
    }

    /// # Safety
    /// The pass must not be used after this call.
    pub unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_program(self.program);
        if let Some(i) = &self.instanced {
            gl.delete_program(i.program);
            gl.delete_buffer(i.vbo);
        }
    }
}

struct Instanced {
    program: glow::Program,
    vbo: glow::Buffer,
    view: Option<glow::UniformLocation>,
    proj: Option<glow::UniformLocation>,
}

impl Instanced {
    fn new(gl: &glow::Context) -> anyhow::Result<Self> {
        let program = link_program(gl, INSTANCED_VERTEX_SRC, INSTANCED_FRAGMENT_SRC)?;
        unsafe {
            let vbo = match gl.create_buffer() {
                Ok(b) => b,
                Err(e) => {
                    gl.delete_program(program);
                    anyhow::bail!(e);
                }
            };
            Ok(Self {
                view: gl.get_uniform_location(program, "uView"),
                proj: gl.get_uniform_location(program, "uProj"),
                program,
                vbo,
            })
        }
    }

    fn begin(&self, gl: &glow::Context, view: &[f32; 16], proj: &[f32; 16]) {
        unsafe {
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.depth_mask(false);
            gl.use_program(Some(self.program));
            gl.uniform_matrix_4_f32_slice(self.view.as_ref(), false, view);
            gl.uniform_matrix_4_f32_slice(self.proj.as_ref(), false, proj);
        }
    }

    /// One instanced draw of `mesh` for every packed instance in `data`.
    fn flush(&self, gl: &glow::Context, mesh: &GpuMesh, data: &[f32]) {
        let n = data.len() / INSTANCE_FLOATS;
        if n == 0 {
            return;
        }
        let stride = (INSTANCE_FLOATS * 4) as i32;
        unsafe {
            gl.bind_vertex_array(Some(mesh.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemuck::cast_slice(data), glow::STREAM_DRAW);
            for i in 0..4u32 {
                let loc = MODEL_ATTR + i;
                gl.enable_vertex_attrib_array(loc);
                gl.vertex_attrib_pointer_f32(loc, 4, glow::FLOAT, false, stride, (i * 16) as i32);
                gl.vertex_attrib_divisor(loc, 1);
            }
            gl.enable_vertex_attrib_array(COLOR_ATTR);
            gl.vertex_attrib_pointer_f32(COLOR_ATTR, 4, glow::FLOAT, false, stride, 64);
            gl.vertex_attrib_divisor(COLOR_ATTR, 1);
            gl.draw_elements_instanced(glow::TRIANGLES, mesh.index_count, glow::UNSIGNED_INT, 0, n as i32);
            for loc in (MODEL_ATTR..MODEL_ATTR + 4).chain(std::iter::once(COLOR_ATTR)) {
                gl.vertex_attrib_divisor(loc, 0);
                gl.disable_vertex_attrib_array(loc);
            }
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
        }
    }
}
