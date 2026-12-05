use glow::HasContext;

use crate::shader::link_program;

const VERTEX_SRC: &str = r#"
#version 330 core
out vec2 vUV;
void main() {
    vec2 positions[3] = vec2[3](vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    vec2 uvs[3] = vec2[3](vec2(0.0, 0.0), vec2(2.0, 0.0), vec2(0.0, 2.0));
    gl_Position = vec4(positions[gl_VertexID], 0.0, 1.0);
    vUV = uvs[gl_VertexID];
}
"#;

/// Keeps only what is brighter than `uThreshold`, with a soft knee so light
/// sources fade into the glow instead of cutting off.
const BRIGHT_FRAG: &str = r#"
#version 330 core
in vec2 vUV;
out vec4 FragColor;
uniform sampler2D uSrc;
uniform float uThreshold;
uniform float uKnee;
void main() {
    vec3 c = texture(uSrc, vUV).rgb;
    float l = max(c.r, max(c.g, c.b));
    float soft = clamp((l - uThreshold + uKnee) / (2.0 * uKnee + 1e-4), 0.0, 1.0);
    soft = soft * soft;
    float w = max(soft, step(uThreshold, l));
    FragColor = vec4(c * w, 1.0);
}
"#;

/// 9-tap separable gaussian (linear-sampled), direction in `uDir` (texels).
const BLUR_FRAG: &str = r#"
#version 330 core
in vec2 vUV;
out vec4 FragColor;
uniform sampler2D uSrc;
uniform vec2 uDir;
void main() {
    vec3 sum = texture(uSrc, vUV).rgb * 0.2270270270;
    sum += texture(uSrc, vUV + uDir * 1.3846153846).rgb * 0.3162162162;
    sum += texture(uSrc, vUV - uDir * 1.3846153846).rgb * 0.3162162162;
    sum += texture(uSrc, vUV + uDir * 3.2307692308).rgb * 0.0702702703;
    sum += texture(uSrc, vUV - uDir * 3.2307692308).rgb * 0.0702702703;
    FragColor = vec4(sum, 1.0);
}
"#;

/// Straight copy (used for the down/up sampling steps; blend state decides
/// whether it overwrites or adds).
const COPY_FRAG: &str = r#"
#version 330 core
in vec2 vUV;
out vec4 FragColor;
uniform sampler2D uSrc;
uniform float uGain;
void main() {
    FragColor = vec4(texture(uSrc, vUV).rgb * uGain, 1.0);
}
"#;

/// Bloom look. `intensity` is applied by the composite pass.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BloomSettings {
    /// Brightness (max channel, 0..1+) above which pixels glow.
    pub threshold: f32,
    /// Soft-knee width around the threshold.
    pub knee: f32,
    /// How much glow is added back to the frame.
    pub intensity: f32,
    /// Blur passes at half resolution (1-3 is plenty; more = wider halo).
    pub iterations: u32,
}

impl Default for BloomSettings {
    fn default() -> Self {
        Self { threshold: 0.7, knee: 0.15, intensity: 0.8, iterations: 2 }
    }
}

struct ColorTarget {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    w: i32,
    h: i32,
}

impl ColorTarget {
    fn new(gl: &glow::Context, w: u32, h: u32, hdr: bool) -> anyhow::Result<Self> {
        let (w, h) = (w.max(1) as i32, h.max(1) as i32);
        unsafe {
            let tex = gl.create_texture().map_err(anyhow::Error::msg)?;
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            let (internal, ty) = if hdr {
                (glow::RGBA16F, glow::HALF_FLOAT)
            } else {
                (glow::RGBA8, glow::UNSIGNED_BYTE)
            };
            gl.tex_image_2d(glow::TEXTURE_2D, 0, internal as i32, w, h, 0, glow::RGBA, ty, None);
            for (p, v) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, p, v as i32);
            }
            let fbo = gl.create_framebuffer().map_err(anyhow::Error::msg)?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
            let ok = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            if !ok {
                gl.delete_framebuffer(fbo);
                gl.delete_texture(tex);
                anyhow::bail!("bloom target incomplete");
            }
            Ok(Self { fbo, tex, w, h })
        }
    }

    unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_framebuffer(self.fbo);
        gl.delete_texture(self.tex);
    }
}

/// Bright-pass + separable blur at half and quarter resolution, summed into
/// one texture the composite pass adds back. Created lazily by
/// `Renderer::set_bloom`; costs nothing when off.
pub struct BloomPass {
    bright: glow::Program,
    blur: glow::Program,
    copy: glow::Program,
    vao: glow::VertexArray,
    half: [ColorTarget; 2],
    quarter: [ColorTarget; 2],
    hdr: bool,
}

impl BloomPass {
    pub fn new(gl: &glow::Context, source_size: (u32, u32), hdr: bool) -> anyhow::Result<Self> {
        let (w, h) = source_size;
        let (hw, hh) = ((w / 2).max(1), (h / 2).max(1));
        let (qw, qh) = ((w / 4).max(1), (h / 4).max(1));
        Ok(Self {
            bright: link_program(gl, VERTEX_SRC, BRIGHT_FRAG)?,
            blur: link_program(gl, VERTEX_SRC, BLUR_FRAG)?,
            copy: link_program(gl, VERTEX_SRC, COPY_FRAG)?,
            vao: unsafe { gl.create_vertex_array().map_err(anyhow::Error::msg)? },
            half: [ColorTarget::new(gl, hw, hh, hdr)?, ColorTarget::new(gl, hw, hh, hdr)?],
            quarter: [ColorTarget::new(gl, qw, qh, hdr)?, ColorTarget::new(gl, qw, qh, hdr)?],
            hdr,
        })
    }

    /// True when the targets still match the scene target.
    pub fn matches(&self, source_size: (u32, u32), hdr: bool) -> bool {
        self.hdr == hdr
            && self.half[0].w == (source_size.0 / 2).max(1) as i32
            && self.half[0].h == (source_size.1 / 2).max(1) as i32
    }

    /// Runs the bloom chain on `source` and returns the glow texture.
    /// Leaves the default framebuffer bound; the caller re-sets viewport.
    pub fn run(&self, gl: &glow::Context, source: glow::Texture, s: &BloomSettings) -> glow::Texture {
        unsafe {
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::BLEND);
            gl.bind_vertex_array(Some(self.vao));
            let draw = |prog: glow::Program, target: &ColorTarget, src: glow::Texture, f: &dyn Fn(&glow::Context)| {
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.fbo));
                gl.viewport(0, 0, target.w, target.h);
                gl.use_program(Some(prog));
                gl.active_texture(glow::TEXTURE0);
                gl.bind_texture(glow::TEXTURE_2D, Some(src));
                gl.uniform_1_i32(gl.get_uniform_location(prog, "uSrc").as_ref(), 0);
                f(gl);
                gl.draw_arrays(glow::TRIANGLES, 0, 3);
            };
            let [h0, h1] = &self.half;
            let [q0, q1] = &self.quarter;
            // The source may be nearest-filtered (retro target); sample it linearly.
            gl.bind_texture(glow::TEXTURE_2D, Some(source));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            draw(self.bright, h0, source, &|gl| {
                gl.uniform_1_f32(gl.get_uniform_location(self.bright, "uThreshold").as_ref(), s.threshold);
                gl.uniform_1_f32(gl.get_uniform_location(self.bright, "uKnee").as_ref(), s.knee.max(1e-3));
            });
            // Restore the nearest filtering the composite pass expects.
            gl.bind_texture(glow::TEXTURE_2D, Some(source));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);

            let blur = |src: &ColorTarget, dst: &ColorTarget, dir: [f32; 2]| {
                draw(self.blur, dst, src.tex, &|gl| {
                    gl.uniform_2_f32(
                        gl.get_uniform_location(self.blur, "uDir").as_ref(),
                        dir[0] / src.w as f32,
                        dir[1] / src.h as f32,
                    );
                });
            };
            // Quarter-res: wide halo.
            draw(self.copy, q0, h0.tex, &|gl| {
                gl.uniform_1_f32(gl.get_uniform_location(self.copy, "uGain").as_ref(), 1.0);
            });
            for _ in 0..s.iterations.clamp(1, 4) {
                blur(q0, q1, [1.0, 0.0]);
                blur(q1, q0, [0.0, 1.0]);
            }
            // Half-res: tight glow.
            blur(h0, h1, [1.0, 0.0]);
            blur(h1, h0, [0.0, 1.0]);
            // Add the wide halo on top of the tight glow.
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(h0.fbo));
            gl.viewport(0, 0, h0.w, h0.h);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE);
            gl.use_program(Some(self.copy));
            gl.bind_texture(glow::TEXTURE_2D, Some(q0.tex));
            gl.uniform_1_f32(gl.get_uniform_location(self.copy, "uGain").as_ref(), 0.9);
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.disable(glow::BLEND);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            h0.tex
        }
    }

    /// # Safety
    /// The pass must not be used after this call.
    pub unsafe fn destroy(&self, gl: &glow::Context) {
        for t in self.half.iter().chain(self.quarter.iter()) {
            t.destroy(gl);
        }
        gl.delete_program(self.bright);
        gl.delete_program(self.blur);
        gl.delete_program(self.copy);
        gl.delete_vertex_array(self.vao);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_are_sane() {
        let d = BloomSettings::default();
        assert!(d.threshold > 0.0 && d.intensity > 0.0 && d.iterations >= 1);
    }

    #[test]
    fn settings_roundtrip_through_ron() {
        let s = BloomSettings { threshold: 0.5, knee: 0.1, intensity: 1.2, iterations: 3 };
        let text = ron::to_string(&s).unwrap();
        assert_eq!(ron::from_str::<BloomSettings>(&text).unwrap(), s);
    }
}
