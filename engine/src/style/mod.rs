//! Render styles: a game picks a whole "look" (mesh shading, outline pass,
//! scene resolution and target, bloom and colour grade) by name, and can
//! switch it at runtime or plug in its own.
//!
//! A [`RenderStyle`] is plain data (RON-loadable); a [`StylePipeline`] owns
//! the GL programs for one style and draws meshes with it. Every style
//! shares the built-in mesh contract ([`PbrMaterial`], [`SceneLighting`]),
//! so a game written against one style renders with any other unchanged.
//!
//! Built-in presets ([`StylePreset`]) recreate rendering *techniques* of
//! well-known eras, with original shaders and no borrowed assets:
//!
//! | preset        | technique                                                        |
//! |---------------|------------------------------------------------------------------|
//! | `hifi`        | the built-in metal/rough PBR, HDR + MSAA, ACES                    |
//! | `lightmapped` | mid-2000s PC shooter: baked light, half-Lambert, Phong spec, bloom|
//! | `psx`         | early-console 3D: vertex lighting, affine UVs, vertex snap, 15-bit dither at 240p |
//! | `toon`        | cel shading: banded light, cool shadows, rim, inverted-hull outlines |
//! | `noir`        | hard light, deep shadows, B&W grade with red accents, grain, vignette |
//! | `pixel`       | 180p, two-band cel shading, 1px outlines, 512-colour dither      |
//!
//! ```ignore
//! use dust_engine::style::{StylePipeline, StylePreset, StyleFrame};
//!
//! let mut style = StylePipeline::new(StylePreset::Toon.style(), true)?;
//! style.apply(gl, &mut renderer)?;                    // once per switch
//! // per frame:
//! style.sync_resolution(&mut renderer, drawable_size);
//! renderer.begin_scene(gl);
//! style.begin(gl, &renderer, &frame, &lighting)?;
//! for item in &items { style.draw(gl, &mesh, &item.model, &item.material); }
//! style.draw_outlines(gl, &renderer, &frame, &lighting, items.iter().map(|i| (&mesh, &i.model)))?;
//! renderer.present(gl, size, &style.post_params());
//! ```

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use glam::{Mat4, Vec3};
use glow::HasContext;
use serde::{Deserialize, Serialize};

use crate::mesh::GpuMesh;
use crate::renderer::{patch_mesh_shaders, BloomSettings, ColorGrade, PostParams, Renderer, TargetOptions};
use crate::shader::builtin::{PbrMaterial, PbrUniforms, SceneLighting};
use crate::shader::{ShaderVariantCache, AFFINE_UV_BIT, INSTANCED_BIT};

/// Shared vertex stage of every style (no `#version`; see the file header
/// for its `STYLE_*` defines).
pub const STYLE_MESH_VERT: &str = include_str!("shaders/mesh.vert");
/// Prepended to every style fragment body (inputs, uniforms, helpers).
pub const STYLE_COMMON_FRAG: &str = include_str!("shaders/common.frag");
pub const LIGHTMAPPED_FRAG: &str = include_str!("shaders/lightmapped.frag");
pub const PSX_FRAG: &str = include_str!("shaders/psx.frag");
pub const TOON_FRAG: &str = include_str!("shaders/toon.frag");
pub const NOIR_FRAG: &str = include_str!("shaders/noir.frag");
pub const OUTLINE_FRAG: &str = include_str!("shaders/outline.frag");
/// Composite shader (with `#version`) every style presents through; driven
/// by [`ColorGrade`] uniforms.
pub const STYLE_COMPOSITE_FRAG: &str = include_str!("shaders/composite.frag");

/// The built-in looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StylePreset {
    HiFi,
    Lightmapped,
    Psx,
    Toon,
    Noir,
    Pixel,
}

impl StylePreset {
    pub const ALL: [StylePreset; 6] = [
        StylePreset::HiFi,
        StylePreset::Lightmapped,
        StylePreset::Psx,
        StylePreset::Toon,
        StylePreset::Noir,
        StylePreset::Pixel,
    ];

    pub fn name(self) -> &'static str {
        match self {
            StylePreset::HiFi => "hifi",
            StylePreset::Lightmapped => "lightmapped",
            StylePreset::Psx => "psx",
            StylePreset::Toon => "toon",
            StylePreset::Noir => "noir",
            StylePreset::Pixel => "pixel",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name().eq_ignore_ascii_case(name))
    }

    /// One line on the look, for menus.
    pub fn description(self) -> &'static str {
        match self {
            StylePreset::HiFi => "Modern PBR: HDR, MSAA, filmic tonemap",
            StylePreset::Lightmapped => "2000s PC shooter: baked light, Phong highlights, bloom",
            StylePreset::Psx => "Early console 3D: wobbly vertices, warped textures, 15-bit dither",
            StylePreset::Toon => "Cel shading with ink outlines",
            StylePreset::Noir => "Black and white, hard shadows, red accents, film grain",
            StylePreset::Pixel => "Low-res pixel art: flat bands, 1px outlines, small palette",
        }
    }

    /// The preset's full style description.
    pub fn style(self) -> RenderStyle {
        let base = RenderStyle { name: self.name().to_string(), ..RenderStyle::default() };
        match self {
            StylePreset::HiFi => RenderStyle {
                shading: Shading::Pbr,
                bloom: Some(BloomSettings { threshold: 1.0, knee: 0.3, intensity: 0.5, iterations: 2 }),
                ..base
            },
            StylePreset::Lightmapped => RenderStyle {
                shading: Shading::Lightmapped,
                knobs: StyleKnobs { a: [8.0, 64.0, 0.6, 1.0], b: [0.6, 1.0, 0.0, 0.0] },
                bloom: Some(BloomSettings { threshold: 1.0, knee: 0.3, intensity: 0.7, iterations: 3 }),
                grade: ColorGrade {
                    saturation: 1.1,
                    contrast: 1.08,
                    tint: [1.02, 1.0, 0.96],
                    ..ColorGrade::default()
                },
                ..base
            },
            StylePreset::Psx => RenderStyle {
                shading: Shading::Psx,
                gouraud: true,
                affine_uv: true,
                vertex_snap: Some([320.0, 240.0]),
                knobs: StyleKnobs { a: [0.0, 1.0, 0.0, 0.0], b: [0.0; 4] },
                target: StyleTarget { hdr: true, msaa: 0, smooth_upscale: false },
                resolution: StyleResolution::Height(240),
                grade: ColorGrade { tonemap: 0, color_bits: 5, dither: 1.0, ..ColorGrade::default() },
                ..base
            },
            StylePreset::Toon => RenderStyle {
                shading: Shading::Toon,
                knobs: StyleKnobs { a: [3.0, 0.04, 0.12, 0.6], b: [0.8, 0.45, 0.0, 0.0] },
                outline: Some(OutlineStyle { width_px: 2.0, color: [0.02, 0.02, 0.03, 1.0] }),
                grade: ColorGrade { saturation: 1.25, contrast: 1.05, ..ColorGrade::default() },
                ..base
            },
            StylePreset::Noir => RenderStyle {
                shading: Shading::Noir,
                knobs: StyleKnobs { a: [0.05, 48.0, 1.2, 0.8], b: [0.0, 0.25, 0.0, 0.0] },
                bloom: Some(BloomSettings { threshold: 0.9, knee: 0.2, intensity: 0.4, iterations: 2 }),
                grade: ColorGrade {
                    saturation: 0.0,
                    contrast: 1.45,
                    tint: [1.0, 0.98, 0.94],
                    keep_red: 1.0,
                    vignette: 0.6,
                    grain: 0.08,
                    ..ColorGrade::default()
                },
                ..base
            },
            StylePreset::Pixel => RenderStyle {
                shading: Shading::Toon,
                knobs: StyleKnobs { a: [2.0, 0.01, 0.0, 0.4], b: [0.6, 0.5, 0.0, 0.0] },
                outline: Some(OutlineStyle { width_px: 1.0, color: [0.01, 0.01, 0.02, 1.0] }),
                target: StyleTarget { hdr: true, msaa: 0, smooth_upscale: false },
                resolution: StyleResolution::Height(180),
                grade: ColorGrade { saturation: 1.15, color_bits: 3, dither: 0.4, ..ColorGrade::default() },
                ..base
            },
        }
    }
}

/// Which fragment shader the meshes use.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shading {
    /// The built-in metal/rough shader ([`crate::shader::PBR_MESH_FRAG`]).
    Pbr,
    Lightmapped,
    Psx,
    Toon,
    Noir,
    /// A fragment body file (relative to the style file when loaded with
    /// [`RenderStyle::load`]). [`STYLE_COMMON_FRAG`] is prepended, so the
    /// file only needs a `main()` that writes `FragColor`.
    File(PathBuf),
    /// A fragment body given in code; [`STYLE_COMMON_FRAG`] is prepended.
    Source(String),
}

/// Eight free floats each style's fragment shader reads as `uStyleA` /
/// `uStyleB`. Their meaning is documented at the top of each shader.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StyleKnobs {
    pub a: [f32; 4],
    pub b: [f32; 4],
}

/// The inverted-hull outline pass: meshes are redrawn pushed out along
/// their normals, back faces only, in a flat colour.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct OutlineStyle {
    /// Thickness in scene-target pixels.
    pub width_px: f32,
    /// Linear RGB + alpha.
    pub color: [f32; 4],
}

/// How the scene target is allocated (a serialisable [`TargetOptions`]).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StyleTarget {
    pub hdr: bool,
    pub msaa: u8,
    /// Linear (smooth) instead of nearest (blocky) upscale to the window.
    pub smooth_upscale: bool,
}

impl Default for StyleTarget {
    fn default() -> Self {
        Self { hdr: true, msaa: 4, smooth_upscale: true }
    }
}

impl StyleTarget {
    pub fn options(self) -> TargetOptions {
        TargetOptions { hdr: self.hdr, samples: self.msaa, linear: self.smooth_upscale }
    }
}

/// Scene resolution relative to the window.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum StyleResolution {
    /// A fraction of the window (1 = native).
    Scale(f32),
    /// A fixed number of rows, whatever the window height (240 = SD TV).
    Height(u32),
}

impl StyleResolution {
    /// The renderer resolution scale for a window `drawable_h` pixels tall.
    pub fn scale_for(self, drawable_h: u32) -> f32 {
        match self {
            StyleResolution::Scale(s) => s.clamp(0.05, 4.0),
            StyleResolution::Height(h) => (h.max(1) as f32 / drawable_h.max(1) as f32).min(1.0),
        }
    }
}

/// A complete look. Plain data: build one in code, start from a
/// [`StylePreset`], or load a RON file with [`RenderStyle::load`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RenderStyle {
    pub name: String,
    pub shading: Shading,
    /// Light per vertex (`vGouraud` in the fragment shader).
    pub gouraud: bool,
    /// Affine (perspective-incorrect) texture mapping.
    pub affine_uv: bool,
    /// Snap vertices to a virtual screen of this size (`None` = off).
    pub vertex_snap: Option<[f32; 2]>,
    pub knobs: StyleKnobs,
    pub outline: Option<OutlineStyle>,
    pub target: StyleTarget,
    pub resolution: StyleResolution,
    pub bloom: Option<BloomSettings>,
    pub exposure: f32,
    pub grade: ColorGrade,
}

impl Default for RenderStyle {
    fn default() -> Self {
        Self {
            name: "custom".into(),
            shading: Shading::Pbr,
            gouraud: false,
            affine_uv: false,
            vertex_snap: None,
            knobs: StyleKnobs::default(),
            outline: None,
            target: StyleTarget::default(),
            resolution: StyleResolution::Scale(1.0),
            bloom: None,
            exposure: 1.0,
            grade: ColorGrade::default(),
        }
    }
}

/// On-disk form: a preset to start from plus any fields to override.
/// `(name: "my_toon", base: Some(toon), knobs: Some((a: (4, 0.02, 0, 1), b: (1, .3, 0, 0))))`
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StyleFile {
    pub name: Option<String>,
    pub base: Option<StylePreset>,
    pub shading: Option<Shading>,
    pub gouraud: Option<bool>,
    pub affine_uv: Option<bool>,
    pub vertex_snap: Option<Option<[f32; 2]>>,
    pub knobs: Option<StyleKnobs>,
    pub outline: Option<Option<OutlineStyle>>,
    pub target: Option<StyleTarget>,
    pub resolution: Option<StyleResolution>,
    pub bloom: Option<Option<BloomSettings>>,
    pub exposure: Option<f32>,
    pub grade: Option<ColorGrade>,
}

impl StyleFile {
    /// Resolves to a full style; `File` shading paths are made relative to
    /// `dir` when not absolute.
    pub fn resolve(self, dir: Option<&Path>) -> RenderStyle {
        let mut s = self.base.map(StylePreset::style).unwrap_or_default();
        if let Some(v) = self.name {
            s.name = v;
        }
        if let Some(v) = self.shading {
            s.shading = match (v, dir) {
                (Shading::File(p), Some(d)) if p.is_relative() => Shading::File(d.join(p)),
                (v, _) => v,
            };
        }
        macro_rules! take {
            ($($f:ident),*) => { $(if let Some(v) = self.$f { s.$f = v; })* };
        }
        take!(gouraud, affine_uv, vertex_snap, knobs, outline, target, resolution, bloom, exposure, grade);
        s
    }
}

impl RenderStyle {
    pub fn from_ron(src: &str) -> anyhow::Result<Self> {
        let f: StyleFile = ron::from_str(src)?;
        Ok(f.resolve(None))
    }

    /// Loads a [`StyleFile`] (RON). The name defaults to the file stem.
    pub fn load(path: &Path) -> anyhow::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        let mut f: StyleFile = ron::from_str(&text)?;
        if f.name.is_none() {
            f.name = path.file_stem().map(|s| s.to_string_lossy().into_owned());
        }
        Ok(f.resolve(path.parent()))
    }

    /// The mesh shader pair (no `#version`; for [`ShaderVariantCache`]).
    pub fn mesh_sources(&self) -> anyhow::Result<(String, String)> {
        let body = match &self.shading {
            Shading::Pbr => None,
            Shading::Lightmapped => Some(LIGHTMAPPED_FRAG.to_string()),
            Shading::Psx => Some(PSX_FRAG.to_string()),
            Shading::Toon => Some(TOON_FRAG.to_string()),
            Shading::Noir => Some(NOIR_FRAG.to_string()),
            Shading::File(p) => Some(
                std::fs::read_to_string(p)
                    .map_err(|e| anyhow::anyhow!("style {}: {}: {e}", self.name, p.display()))?,
            ),
            Shading::Source(s) => Some(s.clone()),
        };
        let defines = self.defines();
        let vert = format!("{defines}{STYLE_MESH_VERT}");
        let frag = match body {
            None => format!("{defines}{}", crate::shader::PBR_MESH_FRAG),
            Some(b) => format!("{defines}{STYLE_COMMON_FRAG}\n{b}"),
        };
        Ok((vert, frag))
    }

    /// The outline pass's shader pair, when the style has one.
    pub fn outline_sources(&self) -> Option<(String, String)> {
        self.outline.map(|_| {
            (format!("{}#define STYLE_OUTLINE\n{STYLE_MESH_VERT}", self.defines()), OUTLINE_FRAG.to_string())
        })
    }

    fn defines(&self) -> String {
        let mut d = String::new();
        if self.gouraud {
            d.push_str("#define STYLE_GOURAUD\n");
        }
        d
    }

    /// The [`ShaderVariantCache`] flags for this style's mesh draws.
    pub fn variant_flags(&self, instanced: bool) -> u32 {
        let mut f = 0;
        if self.affine_uv {
            f |= AFFINE_UV_BIT;
        }
        if instanced {
            f |= INSTANCED_BIT;
        }
        f
    }
}

/// Named styles a game can choose between: the presets plus any it
/// registers or loads.
#[derive(Clone, Debug)]
pub struct StyleRegistry {
    styles: Vec<RenderStyle>,
}

impl Default for StyleRegistry {
    fn default() -> Self {
        Self::with_presets()
    }
}

impl StyleRegistry {
    pub fn with_presets() -> Self {
        Self { styles: StylePreset::ALL.iter().map(|p| p.style()).collect() }
    }

    pub fn empty() -> Self {
        Self { styles: Vec::new() }
    }

    /// Adds `style`, replacing any with the same name.
    pub fn register(&mut self, style: RenderStyle) {
        match self.styles.iter_mut().find(|s| s.name == style.name) {
            Some(slot) => *slot = style,
            None => self.styles.push(style),
        }
    }

    /// Registers every `*.ron` style in `dir` (sorted by file name). Bad
    /// files are logged and skipped. Returns how many loaded.
    pub fn load_dir(&mut self, dir: &Path) -> anyhow::Result<usize> {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|e| e == "ron"))
            .collect();
        paths.sort();
        let mut n = 0;
        for p in paths {
            match RenderStyle::load(&p) {
                Ok(s) => {
                    self.register(s);
                    n += 1;
                }
                Err(e) => log::warn!("skipping render style {p:?}: {e}"),
            }
        }
        Ok(n)
    }

    pub fn get(&self, name: &str) -> Option<&RenderStyle> {
        self.styles.iter().find(|s| s.name.eq_ignore_ascii_case(name))
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.styles.iter().map(|s| s.name.as_str())
    }

    pub fn all(&self) -> &[RenderStyle] {
        &self.styles
    }

    /// The style after `name` (wrapping), for a "next look" key.
    pub fn next_after(&self, name: &str) -> Option<&RenderStyle> {
        let i = self.styles.iter().position(|s| s.name == name).map_or(0, |i| i + 1);
        self.styles.get(i % self.styles.len().max(1))
    }
}

/// Per-frame camera values for [`StylePipeline::begin`].
#[derive(Clone, Copy, Debug)]
pub struct StyleFrame {
    pub view: Mat4,
    pub proj: Mat4,
    pub camera_pos: Vec3,
}

struct StyleLocs {
    style_a: Option<glow::UniformLocation>,
    style_b: Option<glow::UniformLocation>,
    snap: Option<glow::UniformLocation>,
    outline_width: Option<glow::UniformLocation>,
    viewport: Option<glow::UniformLocation>,
    outline_color: Option<glow::UniformLocation>,
}

impl StyleLocs {
    fn resolve(gl: &glow::Context, p: glow::Program) -> Self {
        let l = |n: &str| unsafe { gl.get_uniform_location(p, n) };
        Self {
            style_a: l("uStyleA"),
            style_b: l("uStyleB"),
            snap: l("uSnapResolution"),
            outline_width: l("uOutlineWidth"),
            viewport: l("uViewportSize"),
            outline_color: l("uOutlineColor"),
        }
    }
}

struct Linked {
    program: glow::Program,
    pbr: PbrUniforms,
    style: StyleLocs,
}

/// GL side of a [`RenderStyle`]: compiled mesh (and outline) programs with
/// their uniform locations resolved once, plus helpers to configure a
/// [`Renderer`] for the look.
pub struct StylePipeline {
    style: RenderStyle,
    mesh: ShaderVariantCache,
    outline: Option<ShaderVariantCache>,
    linked: HashMap<u32, Linked>,
    outline_linked: HashMap<u32, Linked>,
    active: Option<u32>,
    shadows: bool,
}

impl StylePipeline {
    /// Builds the shader sources (no GL yet). With `receive_shadows`, the
    /// mesh shaders are run through [`patch_mesh_shaders`]; bind the map
    /// each frame with [`Renderer::bind_shadows`] (done by [`Self::begin`]).
    pub fn new(style: RenderStyle, receive_shadows: bool) -> anyhow::Result<Self> {
        let (mut v, mut f) = style.mesh_sources()?;
        if receive_shadows {
            (v, f) = patch_mesh_shaders(&v, &f, "FragColor")?;
        }
        let outline = style.outline_sources().map(|(v, f)| ShaderVariantCache::new(v, f));
        Ok(Self {
            style,
            mesh: ShaderVariantCache::new(v, f),
            outline,
            linked: HashMap::new(),
            outline_linked: HashMap::new(),
            active: None,
            shadows: receive_shadows,
        })
    }

    pub fn style(&self) -> &RenderStyle {
        &self.style
    }

    pub fn receives_shadows(&self) -> bool {
        self.shadows
    }

    /// Compiles the non-instanced programs now (avoids a first-frame hitch
    /// and surfaces shader errors at load).
    pub fn prewarm(&mut self, gl: &glow::Context) -> anyhow::Result<()> {
        let f = self.style.variant_flags(false);
        Self::link(gl, &mut self.mesh, &mut self.linked, f)?;
        if let Some(o) = self.outline.as_mut() {
            Self::link(gl, o, &mut self.outline_linked, f)?;
        }
        Ok(())
    }

    /// Configures `renderer` for this look: composite shader, scene target,
    /// bloom, exposure and colour grade. Call once after switching styles.
    pub fn apply(&self, gl: &glow::Context, renderer: &mut Renderer) -> anyhow::Result<()> {
        renderer.set_composite_shader(gl, STYLE_COMPOSITE_FRAG)?;
        renderer.set_target_options(gl, self.style.target.options())?;
        renderer.set_bloom(gl, self.style.bloom);
        renderer.set_exposure(self.style.exposure);
        renderer.set_color_grade(self.style.grade);
        Ok(())
    }

    /// Keeps the scene resolution right for the window (fixed-height styles
    /// track the window height). Call each frame before `resize_if_needed`
    /// or `begin_scene`; cheap.
    pub fn sync_resolution(&self, renderer: &mut Renderer, drawable_size: (u32, u32)) {
        let s = self.style.resolution.scale_for(drawable_size.1);
        if (renderer.resolution_scale() - s).abs() > 1e-6 {
            renderer.set_resolution_scale(s);
        }
    }

    /// Post parameters to pass to `present` (the grade does the work; these
    /// stay neutral apart from any screen tint the game adds).
    pub fn post_params(&self) -> PostParams {
        PostParams::default()
    }

    fn link<'a>(
        gl: &glow::Context,
        cache: &mut ShaderVariantCache,
        linked: &'a mut HashMap<u32, Linked>,
        flags: u32,
    ) -> anyhow::Result<&'a Linked> {
        let program = cache.get_or_compile(gl, flags)?;
        let entry = linked.entry(flags).or_insert_with(|| Linked {
            program,
            pbr: PbrUniforms::resolve(gl, program),
            style: StyleLocs::resolve(gl, program),
        });
        Ok(entry)
    }

    fn snap_value(&self) -> [f32; 2] {
        self.style.vertex_snap.unwrap_or([0.0, 0.0])
    }

    /// Makes the style's mesh program current and uploads the camera,
    /// lighting, shadow and style uniforms. Draw with [`Self::draw`] after.
    /// `instanced` selects the `INSTANCED` variant (per-instance `aModel`;
    /// draw those through [`crate::mesh::InstanceBuffer`] after
    /// [`Self::upload_material`]).
    pub fn begin_with(
        &mut self,
        gl: &glow::Context,
        renderer: &Renderer,
        frame: &StyleFrame,
        lighting: &SceneLighting,
        instanced: bool,
    ) -> anyhow::Result<()> {
        let flags = self.style.variant_flags(instanced);
        let snap = self.snap_value();
        let knobs = self.style.knobs;
        let shadows = self.shadows;
        let l = Self::link(gl, &mut self.mesh, &mut self.linked, flags)?;
        if shadows {
            renderer.bind_shadows(gl, l.program);
        }
        unsafe {
            gl.use_program(Some(l.program));
            l.pbr.upload_camera(gl, &frame.view, &frame.proj);
            lighting.upload_to(gl, &l.pbr, frame.camera_pos.to_array());
            let (a, b) = (knobs.a, knobs.b);
            gl.uniform_4_f32(l.style.style_a.as_ref(), a[0], a[1], a[2], a[3]);
            gl.uniform_4_f32(l.style.style_b.as_ref(), b[0], b[1], b[2], b[3]);
            gl.uniform_2_f32(l.style.snap.as_ref(), snap[0], snap[1]);
        }
        self.active = Some(flags);
        Ok(())
    }

    /// [`Self::begin_with`] for ordinary (non-instanced) draws.
    pub fn begin(
        &mut self,
        gl: &glow::Context,
        renderer: &Renderer,
        frame: &StyleFrame,
        lighting: &SceneLighting,
    ) -> anyhow::Result<()> {
        self.begin_with(gl, renderer, frame, lighting, false)
    }

    /// Uniform locations of the program made current by the last `begin`.
    pub fn active_uniforms(&self) -> Option<&PbrUniforms> {
        self.active.and_then(|f| self.linked.get(&f)).map(|l| &l.pbr)
    }

    /// Uploads `material` (and binds its textures) to the active program.
    pub fn upload_material(&self, gl: &glow::Context, material: &PbrMaterial) {
        if let Some(u) = self.active_uniforms() {
            material.upload_to(gl, u);
        }
    }

    /// Draws one mesh with the active program. No-op before `begin`.
    pub fn draw(&self, gl: &glow::Context, mesh: &GpuMesh, model: &Mat4, material: &PbrMaterial) {
        self.draw_faded(gl, mesh, model, material, 1.0);
    }

    /// [`Self::draw`] with an extra alpha (a [`crate::effects::Fade`]);
    /// below 1 blends for this draw only.
    pub fn draw_faded(
        &self,
        gl: &glow::Context,
        mesh: &GpuMesh,
        model: &Mat4,
        material: &PbrMaterial,
        alpha: f32,
    ) {
        let Some(u) = self.active_uniforms() else { return };
        material.upload_to(gl, u);
        u.upload_model(gl, model);
        let blended = crate::renderer::fade::begin_at(gl, u.fade_out.as_ref(), alpha);
        mesh.draw(gl);
        crate::renderer::fade::end(gl, blended);
    }

    /// Draws the outline pass for `items` (no-op for styles without one).
    /// Call after the opaque meshes. Leaves back-face culling enabled the
    /// way it found it only if it was on; front faces are culled while it
    /// runs. Makes the outline program current (call `begin` again to keep
    /// drawing meshes).
    pub fn draw_outlines<'m>(
        &mut self,
        gl: &glow::Context,
        renderer: &Renderer,
        frame: &StyleFrame,
        lighting: &SceneLighting,
        items: impl IntoIterator<Item = (&'m GpuMesh, &'m Mat4)>,
    ) -> anyhow::Result<()> {
        let (Some(cache), Some(outline)) = (self.outline.as_mut(), self.style.outline) else {
            return Ok(());
        };
        let flags = self.style.variant_flags(false);
        let snap = self.style.vertex_snap.unwrap_or([0.0, 0.0]);
        let l = Self::link(gl, cache, &mut self.outline_linked, flags)?;
        let (w, h) = renderer.scene_size();
        unsafe {
            let was_culling = gl.is_enabled(glow::CULL_FACE);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::FRONT);
            gl.use_program(Some(l.program));
            l.pbr.upload_camera(gl, &frame.view, &frame.proj);
            lighting.upload_to(gl, &l.pbr, frame.camera_pos.to_array());
            gl.uniform_2_f32(l.style.snap.as_ref(), snap[0], snap[1]);
            gl.uniform_1_f32(l.style.outline_width.as_ref(), outline.width_px);
            gl.uniform_2_f32(l.style.viewport.as_ref(), w as f32, h as f32);
            let c = outline.color;
            gl.uniform_4_f32(l.style.outline_color.as_ref(), c[0], c[1], c[2], c[3]);
            gl.uniform_1_f32(l.pbr.fade_out.as_ref(), 0.0);
            for (mesh, model) in items {
                l.pbr.upload_model(gl, model);
                mesh.draw(gl);
            }
            gl.cull_face(glow::BACK);
            if !was_culling {
                gl.disable(glow::CULL_FACE);
            }
        }
        self.active = None;
        Ok(())
    }

    /// Deletes the GL programs. The pipeline recompiles if used again.
    pub fn destroy(&mut self, gl: &glow::Context) {
        self.mesh.destroy(gl);
        if let Some(o) = self.outline.as_mut() {
            o.destroy(gl);
        }
        self.linked.clear();
        self.outline_linked.clear();
        self.active = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_round_trips_by_name() {
        for p in StylePreset::ALL {
            assert_eq!(StylePreset::from_name(p.name()), Some(p));
            assert_eq!(p.style().name, p.name());
        }
    }

    #[test]
    fn every_preset_builds_sources_that_meet_the_shadow_contract() {
        for p in StylePreset::ALL {
            let style = p.style();
            let (v, f) = style.mesh_sources().unwrap();
            assert!(!v.contains("#version") && !f.contains("#version"), "{}", p.name());
            assert!(f.contains("void main()"), "{}", p.name());
            StylePipeline::new(style, true).unwrap_or_else(|e| panic!("{}: {e}", p.name()));
        }
    }

    #[test]
    fn gouraud_define_reaches_both_stages() {
        let (v, f) = StylePreset::Psx.style().mesh_sources().unwrap();
        assert!(v.starts_with("#define STYLE_GOURAUD"));
        assert!(f.starts_with("#define STYLE_GOURAUD"));
        assert!(f.contains("in vec3 vGouraud;"));
    }

    #[test]
    fn only_outlined_styles_have_an_outline_pass() {
        assert!(StylePreset::Toon.style().outline_sources().is_some());
        assert!(StylePreset::Pixel.style().outline_sources().is_some());
        assert!(StylePreset::Lightmapped.style().outline_sources().is_none());
        let (v, _) = StylePreset::Toon.style().outline_sources().unwrap();
        assert!(v.contains("#define STYLE_OUTLINE"));
    }

    #[test]
    fn style_bodies_use_the_shared_knob_uniforms() {
        for body in [LIGHTMAPPED_FRAG, PSX_FRAG, TOON_FRAG, NOIR_FRAG] {
            assert!(body.contains("uStyleA"));
            assert!(!body.contains("uniform vec4 uStyleA"), "declared in the prelude");
        }
    }

    #[test]
    fn composite_declares_every_uniform_the_pass_drives() {
        for u in [
            "uSourceTex", "uBloomTex", "uBloomStrength", "uExposure", "uTime", "uTintColor",
            "uTintStrength", "uColorLevels", "uDitherStrength", "uGradeTonemap", "uGradeSatCon",
            "uGradeTint", "uGradeFx", "uGradeQuant", "uGradeTexel",
        ] {
            assert!(STYLE_COMPOSITE_FRAG.contains(u), "{u}");
        }
        assert!(STYLE_COMPOSITE_FRAG.trim_start().starts_with("#version 330 core"));
    }

    #[test]
    fn prelude_light_array_matches_the_rust_limit() {
        let def = format!("#define DUST_MAX_POINT_LIGHTS {}", crate::shader::builtin::MAX_POINT_LIGHTS);
        assert!(STYLE_COMMON_FRAG.contains(&def));
        assert!(STYLE_MESH_VERT.contains(&def));
    }

    #[test]
    fn fixed_height_resolution_tracks_the_window() {
        let r = StyleResolution::Height(240);
        assert!((r.scale_for(720) - 1.0 / 3.0).abs() < 1e-6);
        assert_eq!(r.scale_for(120), 1.0);
        assert_eq!(StyleResolution::Scale(0.5).scale_for(1000), 0.5);
    }

    #[test]
    fn style_file_overrides_a_preset() {
        let s = RenderStyle::from_ron(
            "(name: Some(\"chunky_toon\"), base: Some(toon), outline: Some(None), resolution: Some(Height(200)))",
        )
        .unwrap();
        assert_eq!(s.name, "chunky_toon");
        assert_eq!(s.shading, Shading::Toon);
        assert!(s.outline.is_none());
        assert_eq!(s.resolution, StyleResolution::Height(200));
        assert_eq!(s.knobs, StylePreset::Toon.style().knobs);
    }

    #[test]
    fn style_file_custom_fragment_is_relative_to_the_file() {
        let dir = std::env::temp_dir().join("dust_style_test");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("flat.frag"), "void main() { FragColor = dustFinish(dustBase().rgb, 1.0); }").unwrap();
        std::fs::write(dir.join("flat.ron"), "(base: Some(lightmapped), shading: Some(file(\"flat.frag\")))").unwrap();
        let mut reg = StyleRegistry::empty();
        assert_eq!(reg.load_dir(&dir).unwrap(), 1);
        let s = reg.get("flat").unwrap();
        let (_, f) = s.mesh_sources().unwrap();
        assert!(f.contains("dustFinish(dustBase().rgb, 1.0)") && f.contains("uniform vec4 uStyleA"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn registry_replaces_by_name_and_cycles() {
        let mut reg = StyleRegistry::with_presets();
        let n = reg.all().len();
        reg.register(RenderStyle { name: "toon".into(), exposure: 2.0, ..StylePreset::Toon.style() });
        assert_eq!(reg.all().len(), n);
        assert_eq!(reg.get("toon").unwrap().exposure, 2.0);
        assert_eq!(reg.next_after("pixel").unwrap().name, "hifi");
        assert_eq!(reg.next_after("hifi").unwrap().name, "lightmapped");
    }

    #[test]
    fn preset_styles_serialize() {
        for p in StylePreset::ALL {
            let text = ron::to_string(&p.style()).unwrap();
            let back: RenderStyle = ron::from_str(&text).unwrap();
            assert_eq!(back, p.style());
        }
    }
}
