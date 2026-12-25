//! CRT presentation for a [`PixelCanvas`]: uploads the canvas as a texture,
//! runs a phosphor-persistence feedback pass (moving things leave fading
//! trails), then composites to the window with scanlines, barrel curvature,
//! bloom, a faint aperture mask, vignette, noise and flicker.
//!
//! The canvas keeps its own low resolution; the window just scales it with
//! the aspect ratio preserved (letterboxed in black).

use glow::HasContext;

use super::canvas::PixelCanvas;
use crate::shader::link_program;

const VERTEX_SRC: &str = r#"
#version 330 core
// A real vertex buffer (one oversized triangle) rather than gl_VertexID, so the
// draw doesn't depend on attribute-less rendering being supported.
layout(location = 0) in vec2 aPos;
out vec2 vUV;
void main() {
    gl_Position = vec4(aPos, 0.0, 1.0);
    vUV = aPos * 0.5 + 0.5;
}
"#;

const PERSIST_FRAG: &str = r#"
#version 330 core
in vec2 vUV;
out vec4 FragColor;
uniform sampler2D uCurrent;
uniform sampler2D uPrevious;
uniform float uDecay;
void main() {
    vec3 now = texture(uCurrent, vUV).rgb;
    vec3 before = texture(uPrevious, vUV).rgb;
    // Old light fades multiplicatively, then by a small constant so 8-bit
    // targets reach true black instead of stalling on faint ghosts.
    vec3 faded = max(before * uDecay - vec3(1.5 / 255.0), vec3(0.0));
    FragColor = vec4(max(now, faded), 1.0);
}
"#;

/// Fragment shader for the CRT composite. Exposed so a game can start from it.
pub const CRT_FRAG: &str = r#"
#version 330 core
in vec2 vUV;
out vec4 FragColor;
uniform sampler2D uTex;
uniform vec2 uCanvas;
uniform vec2 uView;
uniform float uTime;
uniform float uScan;
uniform float uCurve;
uniform float uBloom;
uniform float uVignette;
uniform float uNoise;
uniform float uFlicker;
uniform float uMask;
uniform float uGlitch;
uniform vec3 uTint;

float hash(vec2 p) {
    p = fract(p * vec2(443.897, 441.423));
    p += dot(p, p.yx + 19.19);
    return fract((p.x + p.y) * p.x);
}

void main() {
    vec2 uv = vec2(vUV.x, 1.0 - vUV.y); // canvas row 0 is the top row
    vec2 c = uv * 2.0 - 1.0;
    c *= 1.0 + uCurve * vec2(c.y * c.y, c.x * c.x);
    c /= 1.0 + uCurve * 0.45;
    uv = c * 0.5 + 0.5;

    // Rounded, softly feathered screen edge.
    vec2 edge = smoothstep(vec2(0.0), vec2(0.012), uv) * smoothstep(vec2(0.0), vec2(0.012), 1.0 - uv);
    float inside = edge.x * edge.y;
    if (inside <= 0.0) { FragColor = vec4(0.0, 0.0, 0.0, 1.0); return; }

    // Glitch: a travelling band of horizontal tearing plus a brief global wobble.
    if (uGlitch > 0.0) {
        float bandY = fract(uTime * 0.37 + sin(uTime * 3.1) * 0.1);
        float band = smoothstep(0.05 * uGlitch + 0.01, 0.0, abs(uv.y - bandY));
        uv.x += band * uGlitch * 0.05 * sin(uv.y * 520.0 + uTime * 60.0);
        uv.x += uGlitch * 0.004 * sin(uTime * 90.0 + uv.y * 30.0);
    }

    vec2 px = uv * uCanvas;
    vec2 snapped = (floor(px) + 0.5) / uCanvas;
    vec3 col = texture(uTex, snapped).rgb;

    // Bloom: 12-tap spiral over the (linear-filtered) canvas, soft knee on the highlights.
    vec3 glow = vec3(0.0);
    for (int i = 0; i < 12; i++) {
        float a = float(i) * 2.39996;
        float r = sqrt((float(i) + 0.5) / 12.0) * 3.5;
        vec3 s = texture(uTex, uv + vec2(cos(a), sin(a)) * r / uCanvas).rgb;
        glow += s * s;
    }
    col += (glow / 12.0) * uBloom * 2.2;

    // Scanlines (dark gap between canvas rows) and a faint aperture mask.
    vec2 f = fract(px);
    col *= 1.0 - uScan * pow(abs(f.y - 0.5) * 2.0, 3.0);
    col *= 1.0 - uMask * pow(abs(f.x - 0.5) * 2.0, 3.0);

    // Slow rolling brightness band + fast flicker.
    float band = 0.5 + 0.5 * sin(uv.y * 6.2831 * 1.5 - uTime * 0.9);
    col *= 1.0 - uFlicker * (0.35 * band + 0.65 * (0.5 + 0.5 * sin(uTime * 61.0 + sin(uTime * 7.3) * 3.0)));

    // Sensor noise, strongest on dark areas, tinted like the phosphor.
    float n = hash(floor(uv * uView * 0.5) + fract(uTime) * 91.7) - 0.5;
    col += uNoise * n * (0.25 + 0.75 * (1.0 - max(col.r, max(col.g, col.b))));

    col *= uTint;
    col *= 1.0 - uVignette * dot(c, c) * 0.5;
    FragColor = vec4(max(col, vec3(0.0)) * inside, 1.0);
}
"#;

/// Look of the CRT composite. [`CrtParams::default`] is a tasteful green-screen terminal.
#[derive(Clone, Copy, Debug)]
pub struct CrtParams {
    /// Seconds, drives flicker and noise.
    pub time: f32,
    /// Darkness of the gap between scanlines, 0..1.
    pub scanline: f32,
    /// Barrel distortion, 0 = flat, ~0.1 = a real tube.
    pub curvature: f32,
    pub bloom: f32,
    pub vignette: f32,
    pub noise: f32,
    pub flicker: f32,
    /// Vertical aperture-mask darkening between pixel columns.
    pub mask: f32,
    /// 0..1: horizontal tearing and wobble (signal trouble).
    pub glitch: f32,
    /// Multiplied onto the final colour.
    pub tint: [f32; 3],
    /// Fraction of the previous frame's light kept each 1/60 s: 0 = none, 0.85 = long trails.
    pub persistence: f32,
}

impl Default for CrtParams {
    fn default() -> Self {
        Self {
            time: 0.0,
            scanline: 0.45,
            curvature: 0.08,
            bloom: 0.55,
            vignette: 0.55,
            noise: 0.06,
            flicker: 0.025,
            mask: 0.12,
            glitch: 0.0,
            tint: [1.0, 1.0, 1.0],
            persistence: 0.86,
        }
    }
}

struct Target {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
}

pub struct CrtPass {
    w: i32,
    h: i32,
    canvas_tex: glow::Texture,
    targets: [Target; 2],
    /// Index of the target that holds the latest persisted frame.
    latest: usize,
    persist: glow::Program,
    composite: glow::Program,
    vao: glow::VertexArray,
    primed: bool,
}

/// A VAO holding one triangle that covers the whole screen (attribute 0, clip space).
unsafe fn make_triangle_vao(gl: &glow::Context) -> anyhow::Result<glow::VertexArray> {
    let vao = gl.create_vertex_array().map_err(anyhow::Error::msg)?;
    let vbo = gl.create_buffer().map_err(anyhow::Error::msg)?;
    let verts: [f32; 6] = [-1.0, -1.0, 3.0, -1.0, -1.0, 3.0];
    let bytes: Vec<u8> = verts.iter().flat_map(|v| v.to_le_bytes()).collect();
    gl.bind_vertex_array(Some(vao));
    gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STATIC_DRAW);
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
    gl.bind_vertex_array(None);
    gl.bind_buffer(glow::ARRAY_BUFFER, None);
    Ok(vao)
}

fn make_texture(gl: &glow::Context, w: i32, h: i32, filter: u32) -> anyhow::Result<glow::Texture> {
    unsafe {
        let tex = gl.create_texture().map_err(anyhow::Error::msg)?;
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, w, h, 0, glow::RGBA, glow::UNSIGNED_BYTE, None);
        for (p, v) in [
            (glow::TEXTURE_MIN_FILTER, filter),
            (glow::TEXTURE_MAG_FILTER, filter),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, p, v as i32);
        }
        Ok(tex)
    }
}

impl CrtPass {
    pub fn new(gl: &glow::Context, canvas_w: u32, canvas_h: u32) -> anyhow::Result<Self> {
        let (w, h) = (canvas_w.max(1) as i32, canvas_h.max(1) as i32);
        let canvas_tex = make_texture(gl, w, h, glow::NEAREST)?;
        let mut targets = Vec::new();
        for _ in 0..2 {
            let tex = make_texture(gl, w, h, glow::LINEAR)?;
            unsafe {
                let fbo = gl.create_framebuffer().map_err(anyhow::Error::msg)?;
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
                gl.clear_color(0.0, 0.0, 0.0, 1.0);
                gl.clear(glow::COLOR_BUFFER_BIT);
                let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
                if status != glow::FRAMEBUFFER_COMPLETE {
                    log::warn!("CRT framebuffer incomplete: 0x{status:x}");
                }
                gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                targets.push(Target { fbo, tex });
            }
        }
        let [a, b]: [Target; 2] = targets.try_into().ok().expect("two targets");
        Ok(Self {
            w,
            h,
            canvas_tex,
            targets: [a, b],
            latest: 0,
            persist: link_program(gl, VERTEX_SRC, PERSIST_FRAG)?,
            composite: link_program(gl, VERTEX_SRC, CRT_FRAG)?,
            vao: unsafe { make_triangle_vao(gl)? },
            primed: false,
        })
    }

    pub fn canvas_size(&self) -> (i32, i32) {
        (self.w, self.h)
    }

    /// Uploads `canvas` and folds it into the phosphor-persistence buffer.
    /// Call once per frame with the frame's `dt`; `persistence` is the
    /// per-1/60 s retention from [`CrtParams`].
    pub fn update(&mut self, gl: &glow::Context, canvas: &PixelCanvas, dt: f32, persistence: f32) {
        assert_eq!((canvas.width(), canvas.height()), (self.w, self.h), "canvas size changed");
        let decay = if self.primed { persistence.clamp(0.0, 0.999).powf(dt.max(0.0) * 60.0) } else { 0.0 };
        self.primed = true;
        let (prev, next) = (self.latest, 1 - self.latest);
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(self.canvas_tex));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_sub_image_2d(
                glow::TEXTURE_2D, 0, 0, 0, self.w, self.h, glow::RGBA, glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(canvas.pixels()),
            );
            #[cfg(target_os = "android")]
            {
                use std::sync::atomic::{AtomicU32, Ordering};
                static N: AtomicU32 = AtomicU32::new(0);
                if N.fetch_add(1, Ordering::Relaxed) % 300 == 5 {
                    let px = canvas.pixels();
                    let lit = px.chunks(4).filter(|p| p[0] | p[1] | p[2] != 0).count();
                    log::info!(
                        "CRT upload: canvas {}x{} has {lit} lit px ({} bytes), GL error 0x{:x}, decay {decay}",
                        self.w, self.h, px.len(), gl.get_error()
                    );
                }
            }

            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.targets[next].fbo));
            gl.viewport(0, 0, self.w, self.h);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::BLEND);
            gl.disable(glow::SCISSOR_TEST);
            gl.use_program(Some(self.persist));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.canvas_tex));
            gl.uniform_1_i32(gl.get_uniform_location(self.persist, "uCurrent").as_ref(), 0);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.targets[prev].tex));
            gl.uniform_1_i32(gl.get_uniform_location(self.persist, "uPrevious").as_ref(), 1);
            gl.uniform_1_f32(gl.get_uniform_location(self.persist, "uDecay").as_ref(), decay);
            gl.bind_vertex_array(Some(self.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        self.latest = next;
    }

    /// Draws the persisted frame to the window (default framebuffer), aspect
    /// fitted and letterboxed in black.
    pub fn present(&self, gl: &glow::Context, win_w: u32, win_h: u32, p: &CrtParams) {
        let (ww, wh) = (win_w.max(1) as f32, win_h.max(1) as f32);
        let scale = (ww / self.w as f32).min(wh / self.h as f32);
        let (vw, vh) = ((self.w as f32 * scale).floor(), (self.h as f32 * scale).floor());
        let (vx, vy) = (((ww - vw) / 2.0).floor(), ((wh - vh) / 2.0).floor());
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::BLEND);
            gl.disable(glow::SCISSOR_TEST);
            gl.viewport(0, 0, win_w as i32, win_h as i32);
            gl.clear_color(0.0, 0.0, 0.0, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.viewport(vx as i32, vy as i32, vw as i32, vh as i32);
            gl.use_program(Some(self.composite));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.targets[self.latest].tex));
            let u = |n: &str| gl.get_uniform_location(self.composite, n);
            gl.uniform_1_i32(u("uTex").as_ref(), 0);
            gl.uniform_2_f32(u("uCanvas").as_ref(), self.w as f32, self.h as f32);
            gl.uniform_2_f32(u("uView").as_ref(), vw, vh);
            gl.uniform_1_f32(u("uTime").as_ref(), p.time);
            gl.uniform_1_f32(u("uScan").as_ref(), p.scanline);
            gl.uniform_1_f32(u("uCurve").as_ref(), p.curvature);
            gl.uniform_1_f32(u("uBloom").as_ref(), p.bloom);
            gl.uniform_1_f32(u("uVignette").as_ref(), p.vignette);
            gl.uniform_1_f32(u("uNoise").as_ref(), p.noise);
            gl.uniform_1_f32(u("uFlicker").as_ref(), p.flicker);
            gl.uniform_1_f32(u("uMask").as_ref(), p.mask);
            gl.uniform_1_f32(u("uGlitch").as_ref(), p.glitch);
            gl.uniform_3_f32(u("uTint").as_ref(), p.tint[0], p.tint[1], p.tint[2]);
            gl.bind_vertex_array(Some(self.vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            #[cfg(target_os = "android")]
            self.probe(gl, win_w as i32, win_h as i32, (vx as i32, vy as i32, vw as i32, vh as i32));
            gl.viewport(0, 0, win_w as i32, win_h as i32);
        }
    }

    /// Android diagnostics, every ~5 s: how much of what was just drawn is
    /// lit, read back from the persistence buffer and from the window itself.
    /// Tells "drawn but not shown" apart from "never drawn".
    #[cfg(target_os = "android")]
    unsafe fn probe(&self, gl: &glow::Context, ww: i32, wh: i32, view: (i32, i32, i32, i32)) {
        use std::sync::atomic::{AtomicU32, Ordering};
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        if n % 300 != 5 {
            return;
        }
        let lit = |buf: &[u8]| {
            let lit = buf.chunks(4).filter(|p| p[0] | p[1] | p[2] != 0).count();
            let max = buf.chunks(4).map(|p| p[0].max(p[1]).max(p[2])).max().unwrap_or(0);
            (lit, max)
        };
        let mut win = vec![0u8; (ww * wh * 4) as usize];
        gl.read_pixels(0, 0, ww, wh, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(&mut win));
        let mut canvas = vec![0u8; (self.w * self.h * 4) as usize];
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.targets[self.latest].fbo));
        gl.read_pixels(0, 0, self.w, self.h, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(&mut canvas));
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        // Is the uploaded canvas texture itself lit? (read back through a scratch FBO)
        let scratch = gl.create_framebuffer().ok();
        let mut ctex = vec![0u8; (self.w * self.h * 4) as usize];
        if let Some(f) = scratch {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(f));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(self.canvas_tex), 0);
            gl.read_pixels(0, 0, self.w, self.h, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(&mut ctex));
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.delete_framebuffer(f);
        }
        let (tl, tm) = lit(&ctex);
        // Can a render target be cleared and read back at all?
        let other = &self.targets[1 - self.latest];
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(other.fbo));
        gl.clear_color(1.0, 0.0, 1.0, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT);
        let mut one = [0u8; 4];
        gl.read_pixels(0, 0, 1, 1, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(&mut one));
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        log::info!("CRT probe: canvas texture {tl} lit px (max {tm}); clear-to-magenta reads back {one:?}, GL error 0x{:x}", gl.get_error());
        let (wl, wm) = lit(&win);
        let (cl, cm) = lit(&canvas);
        log::info!(
            "CRT probe: window {ww}x{wh} view {view:?}: {wl} lit px (max {wm}); persistence buffer {}x{}: {cl} lit px (max {cm})",
            self.w, self.h
        );
    }

    /// Window-space position of a window pixel inside the canvas, accounting
    /// for the letterbox (curvature is ignored). `None` outside the picture.
    pub fn window_to_canvas(&self, win_w: u32, win_h: u32, x: f32, y: f32) -> Option<(f32, f32)> {
        let (ww, wh) = (win_w.max(1) as f32, win_h.max(1) as f32);
        let scale = (ww / self.w as f32).min(wh / self.h as f32);
        let (vw, vh) = ((self.w as f32 * scale).floor(), (self.h as f32 * scale).floor());
        let (vx, vy) = (((ww - vw) / 2.0).floor(), ((wh - vh) / 2.0).floor());
        let (cx, cy) = ((x - vx) / vw * self.w as f32, (y - vy) / vh * self.h as f32);
        (cx >= 0.0 && cy >= 0.0 && cx < self.w as f32 && cy < self.h as f32).then_some((cx, cy))
    }

    /// # Safety
    /// The pass must not be used after this call.
    pub unsafe fn destroy(&self, gl: &glow::Context) {
        gl.delete_texture(self.canvas_tex);
        for t in &self.targets {
            gl.delete_texture(t.tex);
            gl.delete_framebuffer(t.fbo);
        }
        gl.delete_program(self.persist);
        gl.delete_program(self.composite);
        gl.delete_vertex_array(self.vao);
    }
}

/// Reads the current default framebuffer back and writes it as a PNG
/// (handy for screenshots and golden-image tests). Call before swapping.
pub fn save_screenshot(gl: &glow::Context, w: u32, h: u32, path: &std::path::Path) -> anyhow::Result<()> {
    let mut buf = vec![0u8; (w * h * 4) as usize];
    unsafe {
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
        gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(&mut buf));
    }
    let row = (w * 4) as usize;
    let mut flipped = vec![0u8; buf.len()];
    for y in 0..h as usize {
        flipped[y * row..(y + 1) * row].copy_from_slice(&buf[(h as usize - 1 - y) * row..(h as usize - y) * row]);
    }
    for px in flipped.chunks_exact_mut(4) {
        px[3] = 255;
    }
    image::save_buffer(path, &flipped, w, h, image::ColorType::Rgba8)?;
    Ok(())
}
