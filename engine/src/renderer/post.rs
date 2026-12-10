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

/// Plain passthrough; the posterize/dither look is layered on top of this in
/// a later shader-profile revision without changing the composite pipeline.
pub const DEFAULT_FRAGMENT_SRC: &str = r#"
#version 330 core
in vec2 vUV;
out vec4 FragColor;
uniform sampler2D uSourceTex;
void main() {
    FragColor = texture(uSourceTex, vUV);
}
"#;

/// Draws a fullscreen triangle sampling the offscreen color texture into
/// whatever framebuffer/viewport is currently bound (the upscale is "free" —
/// GL_NEAREST sampling a small texture into a larger viewport).
pub struct CompositePass {
    program: glow::Program,
    empty_vao: glow::VertexArray,
    uniform_source_tex: Option<glow::UniformLocation>,
    uniform_color_levels: Option<glow::UniformLocation>,
    uniform_dither_strength: Option<glow::UniformLocation>,
    uniform_tint_color: Option<glow::UniformLocation>,
    uniform_tint_strength: Option<glow::UniformLocation>,
    overlay: OverlayLocs,
    pub(crate) grain_tex: Option<glow::Texture>,
    uniform_exposure: Option<glow::UniformLocation>,
    /// Uploaded to `uExposure` when the shader declares it.
    pub(crate) exposure: f32,
    uniform_time: Option<glow::UniformLocation>,
    /// Seconds, uploaded to `uTime` when the shader declares it (animated grain).
    pub(crate) time: f32,
    uniform_bloom_tex: Option<glow::UniformLocation>,
    uniform_bloom_strength: Option<glow::UniformLocation>,
    /// Bloom glow texture + strength for the next draw (see `Renderer::set_bloom`).
    pub(crate) bloom: Option<(glow::Texture, f32)>,
    grade_locs: GradeLocs,
    /// Colour grade for shaders that declare the `uGrade*` uniforms.
    pub(crate) grade: ColorGrade,
    /// Pixel size of the source texture (for the grade's edge pass).
    pub(crate) source_size: (u32, u32),
}

/// A colour grade applied by composite shaders that declare the `uGrade*`
/// uniforms (the [`crate::style`] composite does; others ignore it). The
/// default is neutral apart from the ACES tonemap.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ColorGrade {
    /// 0 = clamp (no curve), 1 = ACES filmic.
    pub tonemap: u32,
    /// 1 = unchanged, 0 = greyscale, above 1 = more vivid.
    pub saturation: f32,
    /// 1 = unchanged; an S-curve around mid grey above 1.
    pub contrast: f32,
    /// Multiplies the final colour (a cheap white balance / tint).
    pub tint: [f32; 3],
    /// 0..1: keeps strongly red pixels in colour after desaturating (a
    /// selective-colour accent; only visible with low `saturation`).
    pub keep_red: f32,
    /// 0..1 darkening toward the corners.
    pub vignette: f32,
    /// 0..1 animated film grain (driven by `uTime`).
    pub grain: f32,
    /// Bits per channel to quantise to (0 = off; 5 gives 15-bit colour).
    pub color_bits: u32,
    /// Ordered-dither strength applied with `color_bits` (0..1).
    pub dither: f32,
    /// 0..1: draws dark lines where the luminance changes sharply (a
    /// screen-space ink pass on top of any outline geometry).
    pub edge: f32,
}

impl Default for ColorGrade {
    fn default() -> Self {
        Self {
            tonemap: 1,
            saturation: 1.0,
            contrast: 1.0,
            tint: [1.0; 3],
            keep_red: 0.0,
            vignette: 0.0,
            grain: 0.0,
            color_bits: 0,
            dither: 0.0,
            edge: 0.0,
        }
    }
}

struct GradeLocs {
    tonemap: Option<glow::UniformLocation>,
    sat_con: Option<glow::UniformLocation>,
    tint: Option<glow::UniformLocation>,
    fx: Option<glow::UniformLocation>,
    quant: Option<glow::UniformLocation>,
    texel: Option<glow::UniformLocation>,
}

/// Uniform locations of the optional overlay (all `None` in shaders without it).
struct OverlayLocs {
    on: Option<glow::UniformLocation>,
    centre: Option<glow::UniformLocation>,
    radii: Option<glow::UniformLocation>,
    ring: Option<glow::UniformLocation>,
    grain: Option<glow::UniformLocation>,
    grain_tex: Option<glow::UniformLocation>,
    view_h: Option<glow::UniformLocation>,
}

/// Rings in the vignette's alpha table (`ScreenOverlay::ring_alpha`).
pub const VIGNETTE_RINGS: usize = 11;

/// A vignette and film grain laid over the composited frame by the composite
/// pass itself (one shader, no extra full-screen blended layers). Only shaders
/// that declare the `uOv*` uniforms (the Dreamscape one) use it; the others
/// ignore it. Coordinates are window pixels, origin top-left.
#[derive(Clone, Copy, Debug)]
pub struct ScreenOverlay {
    /// Where the vignette is clear (the player's screen position).
    pub centre_px: [f32; 2],
    /// Half the screen diagonal in pixels: the unit the radii are fractions of.
    pub half_diag_px: f32,
    /// Fractions of `half_diag_px`: clear inside `inner`, fully dim past `outer`.
    pub inner: f32,
    pub outer: f32,
    /// Darkness (alpha of black) at `inner + (outer - inner) * i / 10`;
    /// linearly interpolated between them.
    pub ring_alpha: [f32; VIGNETTE_RINGS],
    /// Film grain: tile offset (UV), screen pixels per whole tile, and the
    /// strength (0 = off) as a 0..1 tint of the premultiplied texture.
    pub grain_offset: [f32; 2],
    pub grain_tile_px: f32,
    pub grain_strength: f32,
}

/// Values applied by the composite pass's posterize/dither stage. Levels this
/// high with zero dither strength is visually a no-op passthrough.
pub struct PostParams {
    pub color_levels: f32,
    pub dither_strength: f32,
    /// A full-screen color tint (e.g. a damage flash), mixed in before the
    /// posterize/dither stage so it still reads as native to the retro look
    /// rather than a crisp overlay. See `dust_engine::screen_effect`.
    pub tint_color: [f32; 3],
    pub tint_strength: f32,
}

impl Default for PostParams {
    fn default() -> Self {
        Self {
            color_levels: 256.0,
            dither_strength: 0.0,
            tint_color: [0.0; 3],
            tint_strength: 0.0,
        }
    }
}

impl CompositePass {
    pub fn new(gl: &glow::Context, fragment_src: &str) -> anyhow::Result<Self> {
        let program = link_program(gl, VERTEX_SRC, fragment_src)?;
        let uniform_source_tex = unsafe { gl.get_uniform_location(program, "uSourceTex") };
        let uniform_color_levels = unsafe { gl.get_uniform_location(program, "uColorLevels") };
        let uniform_dither_strength =
            unsafe { gl.get_uniform_location(program, "uDitherStrength") };
        let uniform_tint_color = unsafe { gl.get_uniform_location(program, "uTintColor") };
        let uniform_tint_strength = unsafe { gl.get_uniform_location(program, "uTintStrength") };
        let empty_vao = unsafe { gl.create_vertex_array().map_err(anyhow::Error::msg)? };
        let loc = |n: &str| unsafe { gl.get_uniform_location(program, n) };
        let overlay = OverlayLocs {
            on: loc("uOvOn"),
            centre: loc("uOvCentre"),
            radii: loc("uOvRadii"),
            ring: loc("uOvRing[0]").or_else(|| loc("uOvRing")),
            grain: loc("uOvGrain"),
            grain_tex: loc("uOvGrainTex"),
            view_h: loc("uOvViewH"),
        };

        Ok(Self {
            overlay,
            grain_tex: None,
            uniform_exposure: loc("uExposure"),
            exposure: 1.0,
            uniform_time: loc("uTime"),
            time: 0.0,
            uniform_bloom_tex: loc("uBloomTex"),
            uniform_bloom_strength: loc("uBloomStrength"),
            bloom: None,
            grade_locs: GradeLocs {
                tonemap: loc("uGradeTonemap"),
                sat_con: loc("uGradeSatCon"),
                tint: loc("uGradeTint"),
                fx: loc("uGradeFx"),
                quant: loc("uGradeQuant"),
                texel: loc("uGradeTexel"),
            },
            grade: ColorGrade::default(),
            source_size: (1, 1),
            program,
            empty_vao,
            uniform_source_tex,
            uniform_color_levels,
            uniform_dither_strength,
            uniform_tint_color,
            uniform_tint_strength,
        })
    }

    /// Uploads the film-grain tile (premultiplied RGBA8, `size` x `size`,
    /// nearest-filtered and repeating). Replaces any earlier one.
    pub fn set_grain_texture(&mut self, gl: &glow::Context, size: u32, rgba: &[u8]) {
        assert_eq!(rgba.len(), (size * size * 4) as usize, "grain tile size");
        unsafe {
            if let Some(old) = self.grain_tex.take() {
                gl.delete_texture(old);
            }
            let Ok(t) = gl.create_texture() else { return };
            gl.bind_texture(glow::TEXTURE_2D, Some(t));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                size as i32,
                size as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                Some(rgba),
            );
            for (pname, v) in [
                (glow::TEXTURE_MIN_FILTER, glow::NEAREST),
                (glow::TEXTURE_MAG_FILTER, glow::NEAREST),
                (glow::TEXTURE_WRAP_S, glow::REPEAT),
                (glow::TEXTURE_WRAP_T, glow::REPEAT),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, pname, v as i32);
            }
            self.grain_tex = Some(t);
        }
    }

    pub fn draw(
        &self,
        gl: &glow::Context,
        source_texture: glow::Texture,
        params: &PostParams,
        overlay: Option<&ScreenOverlay>,
        viewport_h: f32,
    ) {
        unsafe {
            gl.disable(glow::DEPTH_TEST);
            gl.use_program(Some(self.program));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(source_texture));
            gl.uniform_1_i32(self.uniform_source_tex.as_ref(), 0);
            gl.uniform_1_f32(self.uniform_color_levels.as_ref(), params.color_levels);
            gl.uniform_1_f32(
                self.uniform_dither_strength.as_ref(),
                params.dither_strength,
            );
            gl.uniform_3_f32(
                self.uniform_tint_color.as_ref(),
                params.tint_color[0],
                params.tint_color[1],
                params.tint_color[2],
            );
            gl.uniform_1_f32(self.uniform_tint_strength.as_ref(), params.tint_strength);
            gl.uniform_1_f32(self.uniform_exposure.as_ref(), self.exposure);
            gl.uniform_1_f32(self.uniform_time.as_ref(), self.time);
            if self.uniform_bloom_tex.is_some() {
                match self.bloom {
                    Some((tex, strength)) => {
                        gl.active_texture(glow::TEXTURE2);
                        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                        gl.uniform_1_i32(self.uniform_bloom_tex.as_ref(), 2);
                        gl.uniform_1_f32(self.uniform_bloom_strength.as_ref(), strength);
                        gl.active_texture(glow::TEXTURE0);
                    }
                    None => gl.uniform_1_f32(self.uniform_bloom_strength.as_ref(), 0.0),
                }
            }
            let g = &self.grade_locs;
            if g.tonemap.is_some() || g.sat_con.is_some() {
                let c = &self.grade;
                gl.uniform_1_i32(g.tonemap.as_ref(), c.tonemap as i32);
                gl.uniform_2_f32(g.sat_con.as_ref(), c.saturation, c.contrast);
                gl.uniform_3_f32(g.tint.as_ref(), c.tint[0], c.tint[1], c.tint[2]);
                gl.uniform_4_f32(g.fx.as_ref(), c.keep_red, c.vignette, c.grain, c.edge);
                gl.uniform_2_f32(g.quant.as_ref(), c.color_bits as f32, c.dither);
                let (w, h) = self.source_size;
                gl.uniform_2_f32(g.texel.as_ref(), 1.0 / w.max(1) as f32, 1.0 / h.max(1) as f32);
            }
            let o = &self.overlay;
            match overlay.filter(|_| o.on.is_some()) {
                Some(ov) => {
                    gl.uniform_1_i32(o.on.as_ref(), 1);
                    gl.uniform_2_f32(o.centre.as_ref(), ov.centre_px[0], ov.centre_px[1]);
                    gl.uniform_3_f32(o.radii.as_ref(), ov.half_diag_px, ov.inner, ov.outer);
                    gl.uniform_1_f32_slice(o.ring.as_ref(), &ov.ring_alpha);
                    let strength = if self.grain_tex.is_some() { ov.grain_strength } else { 0.0 };
                    gl.uniform_4_f32(
                        o.grain.as_ref(),
                        ov.grain_offset[0],
                        ov.grain_offset[1],
                        ov.grain_tile_px.max(1.0),
                        strength,
                    );
                    gl.uniform_1_f32(o.view_h.as_ref(), viewport_h);
                    if let Some(t) = self.grain_tex {
                        gl.active_texture(glow::TEXTURE1);
                        gl.bind_texture(glow::TEXTURE_2D, Some(t));
                        gl.uniform_1_i32(o.grain_tex.as_ref(), 1);
                        gl.active_texture(glow::TEXTURE0);
                    }
                }
                None => {
                    if o.on.is_some() {
                        gl.uniform_1_i32(o.on.as_ref(), 0);
                    }
                }
            }
            gl.bind_vertex_array(Some(self.empty_vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.enable(glow::DEPTH_TEST);
        }
    }

    /// # Safety
    /// The pass must not be used after this call.
    pub unsafe fn destroy(&self, gl: &glow::Context) {
        if let Some(t) = self.grain_tex {
            gl.delete_texture(t);
        }
        gl.delete_program(self.program);
        gl.delete_vertex_array(self.empty_vao);
    }
}

const TRAIL_FRAGMENT_SRC: &str = r#"
#version 330 core
in vec2 vUV;
out vec4 FragColor;
uniform sampler2D uCurrent;
uniform sampler2D uPrevious;
uniform float uAmount;
void main() {
    vec4 now = texture(uCurrent, vUV);
    vec4 before = texture(uPrevious, vUV);
    // Moving things leave fading afterimages: the old frame lingers, but
    // never darker than what's there now (so the scene doesn't dim).
    FragColor = vec4(max(now.rgb, mix(now.rgb, before.rgb, uAmount)), 1.0);
}
"#;

/// Tracers: blends the new frame with the last blended frame, so anything
/// that moves leaves a fading trail. Drawn into a ping-pong target before
/// the composite pass.
pub struct TrailPass {
    program: glow::Program,
    empty_vao: glow::VertexArray,
    uniform_current: Option<glow::UniformLocation>,
    uniform_previous: Option<glow::UniformLocation>,
    uniform_amount: Option<glow::UniformLocation>,
}

impl TrailPass {
    pub fn new(gl: &glow::Context) -> anyhow::Result<Self> {
        let program = link_program(gl, VERTEX_SRC, TRAIL_FRAGMENT_SRC)?;
        unsafe {
            Ok(Self {
                uniform_current: gl.get_uniform_location(program, "uCurrent"),
                uniform_previous: gl.get_uniform_location(program, "uPrevious"),
                uniform_amount: gl.get_uniform_location(program, "uAmount"),
                empty_vao: gl.create_vertex_array().map_err(anyhow::Error::msg)?,
                program,
            })
        }
    }

    pub fn draw(
        &self,
        gl: &glow::Context,
        current: glow::Texture,
        previous: glow::Texture,
        amount: f32,
    ) {
        unsafe {
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::BLEND);
            gl.use_program(Some(self.program));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(current));
            gl.uniform_1_i32(self.uniform_current.as_ref(), 0);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(previous));
            gl.uniform_1_i32(self.uniform_previous.as_ref(), 1);
            gl.uniform_1_f32(self.uniform_amount.as_ref(), amount);
            gl.bind_vertex_array(Some(self.empty_vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.active_texture(glow::TEXTURE0);
            gl.enable(glow::DEPTH_TEST);
        }
    }
}
