//! Render-style gallery: one scene drawn through every built-in style.
//!
//! `cargo run -p dust_engine --example render_styles`
//! 1-6 pick a style, Tab cycles, left-drag orbits, wheel zooms, Esc quits.
//! `DUST_STYLE=toon` starts in that style.
//! `DUST_SCREENSHOT=dir` saves `dir/<style>.png` for every style and exits.

use dust_engine::app::{App, Context, Game};
use dust_engine::camera::OrbitCamera;
use dust_engine::glam::{Mat4, Quat, Vec3};
use dust_engine::glow::{self, HasContext};
use dust_engine::mesh::{primitives, GpuMesh};
use dust_engine::renderer::{Renderer, ShadowBounds, ShadowSettings};
use dust_engine::sdl2::event::Event;
use dust_engine::sdl2::keyboard::Keycode;
use dust_engine::sdl2::mouse::MouseButton;
use dust_engine::shader::builtin::{PbrMaterial, PointLight, SceneLighting};
use dust_engine::style::{StyleFrame, StylePipeline, StyleRegistry};
use dust_engine::texture::{GpuTexture, TextureFilter};

struct Item {
    mesh: usize,
    model: Mat4,
    material: PbrMaterial,
    checker: bool,
}

const CUBE: usize = 0;
const SPHERE: usize = 1;
const CYLINDER: usize = 2;
const PLANE: usize = 3;

fn scene() -> Vec<Item> {
    let t = |p: Vec3, s: Vec3| Mat4::from_scale_rotation_translation(s, Quat::IDENTITY, p);
    let item = |mesh, model, material, checker| Item { mesh, model, material, checker };
    let mut items = vec![
        item(PLANE, t(Vec3::ZERO, Vec3::new(9.0, 1.0, 9.0)), PbrMaterial { roughness: 0.8, ..PbrMaterial::plastic([0.8, 0.75, 0.7]) }, true),
        // a crate stack
        item(CUBE, t(Vec3::new(-2.6, 0.6, -1.0), Vec3::splat(1.2)), PbrMaterial { roughness: 0.7, ..PbrMaterial::plastic([0.75, 0.5, 0.25]) }, true),
        item(CUBE, t(Vec3::new(-2.2, 1.6, -1.3), Vec3::splat(0.8)), PbrMaterial { roughness: 0.7, ..PbrMaterial::plastic([0.7, 0.45, 0.2]) }, true),
        // red barrel (the noir accent)
        item(CYLINDER, t(Vec3::new(-0.6, 0.7, -2.4), Vec3::new(0.7, 1.4, 0.7)), PbrMaterial { roughness: 0.35, ..PbrMaterial::plastic([0.8, 0.05, 0.04]) }, false),
        // chrome and plastic spheres
        item(SPHERE, t(Vec3::new(1.0, 0.8, 0.2), Vec3::splat(0.8)), PbrMaterial::metal([0.9, 0.9, 0.92], 0.15), false),
        item(SPHERE, t(Vec3::new(2.6, 0.55, -1.2), Vec3::splat(0.55)), PbrMaterial { roughness: 0.25, ..PbrMaterial::plastic([0.1, 0.35, 0.85]) }, false),
        item(SPHERE, t(Vec3::new(0.2, 0.45, 2.2), Vec3::splat(0.45)), PbrMaterial { roughness: 0.5, ..PbrMaterial::plastic([0.2, 0.7, 0.25]) }, false),
        // a lamp post with a glowing head
        item(CYLINDER, t(Vec3::new(2.8, 1.5, 1.8), Vec3::new(0.12, 3.0, 0.12)), PbrMaterial::metal([0.3, 0.3, 0.32], 0.5), false),
        item(SPHERE, t(Vec3::new(2.8, 3.1, 1.8), Vec3::splat(0.25)), PbrMaterial { emissive: [4.0, 3.0, 1.6], ..PbrMaterial::plastic([1.0, 0.9, 0.6]) }, false),
    ];
    // a low wall
    for i in 0..5 {
        items.push(item(
            CUBE,
            t(Vec3::new(-4.0 + i as f32 * 1.0, 0.5, 3.6), Vec3::new(0.95, 1.0, 0.5)),
            PbrMaterial { roughness: 0.9, ..PbrMaterial::plastic([0.55, 0.55, 0.6]) },
            true,
        ));
    }
    items
}

fn checker_rgba(size: u32, cells: u32) -> Vec<u8> {
    let mut px = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let on = ((x * cells / size) + (y * cells / size)) % 2 == 0;
            let v = if on { 255 } else { 150 };
            px.extend_from_slice(&[v, v, v, 255]);
        }
    }
    px
}

struct Gallery {
    renderer: Option<Renderer>,
    registry: StyleRegistry,
    pipeline: Option<StylePipeline>,
    style_index: usize,
    meshes: Vec<GpuMesh>,
    white: Option<GpuTexture>,
    checker: Option<GpuTexture>,
    items: Vec<Item>,
    camera: OrbitCamera,
    lighting: SceneLighting,
    dragging: bool,
    time: f32,
    frame: u32,
    screenshot_dir: Option<std::path::PathBuf>,
}

impl Gallery {
    fn new() -> Self {
        let mut camera = OrbitCamera::new(Vec3::new(0.0, 0.8, 0.0), 10.0);
        camera.pitch = 0.45;
        camera.yaw = 0.6;
        camera.min_distance = 3.0;
        camera.max_distance = 30.0;
        let lighting = SceneLighting {
            sun_dir: [-0.5, 0.9, 0.35],
            point_lights: vec![PointLight { position: [2.8, 2.8, 1.8], color: [1.0, 0.75, 0.4], intensity: 6.0, range: 7.0 }],
            ..SceneLighting::default()
        };
        let registry = StyleRegistry::with_presets();
        let style_index = std::env::var("DUST_STYLE")
            .ok()
            .and_then(|n| registry.all().iter().position(|s| s.name == n))
            .unwrap_or(1);
        Self {
            renderer: None,
            registry,
            pipeline: None,
            style_index,
            meshes: Vec::new(),
            white: None,
            checker: None,
            items: scene(),
            camera,
            lighting,
            dragging: false,
            time: 0.0,
            frame: 0,
            screenshot_dir: std::env::var_os("DUST_SCREENSHOT").map(Into::into),
        }
    }

    fn select(&mut self, gl: &glow::Context, index: usize) -> anyhow::Result<()> {
        self.style_index = index % self.registry.all().len();
        let style = self.registry.all()[self.style_index].clone();
        log::info!("style: {}", style.name);
        if let Some(mut old) = self.pipeline.take() {
            old.destroy(gl);
        }
        let mut p = StylePipeline::new(style, true)?;
        p.prewarm(gl)?;
        p.apply(gl, self.renderer.as_mut().unwrap())?;
        self.pipeline = Some(p);
        Ok(())
    }
}

impl Game for Gallery {
    fn init(&mut self, ctx: &mut Context) -> anyhow::Result<()> {
        let gl = ctx.gl();
        let mut renderer = Renderer::new(gl, ctx.drawable_size(), 1.0, dust_engine::style::STYLE_COMPOSITE_FRAG)?;
        renderer.set_shadow_settings(gl, ShadowSettings::smooth());
        self.renderer = Some(renderer);
        for m in [primitives::cube(), primitives::uv_sphere(24, 12), primitives::cylinder(20), primitives::plane()] {
            self.meshes.push(GpuMesh::upload(gl, &m)?);
        }
        self.white = Some(GpuTexture::from_rgba8(gl, &[255; 4], 1, 1, TextureFilter::Nearest)?);
        self.checker = Some(GpuTexture::from_rgba8(gl, &checker_rgba(64, 8), 64, 64, TextureFilter::Nearest)?);
        if self.screenshot_dir.is_some() {
            self.style_index = 0;
        }
        self.select(gl, self.style_index)
    }

    fn handle_event(&mut self, ctx: &mut Context, event: &Event) {
        let pick = match event {
            Event::KeyDown { keycode: Some(Keycode::Escape), .. } => {
                ctx.should_quit = true;
                None
            }
            Event::KeyDown { keycode: Some(Keycode::Tab), .. } => Some(self.style_index + 1),
            Event::KeyDown { keycode: Some(k), .. } => {
                let keys = [Keycode::Num1, Keycode::Num2, Keycode::Num3, Keycode::Num4, Keycode::Num5, Keycode::Num6];
                keys.iter().position(|x| x == k)
            }
            Event::MouseButtonDown { mouse_btn: MouseButton::Left, .. } => {
                self.dragging = true;
                None
            }
            Event::MouseButtonUp { mouse_btn: MouseButton::Left, .. } => {
                self.dragging = false;
                None
            }
            Event::MouseMotion { xrel, yrel, .. } if self.dragging => {
                self.camera.orbit(-*xrel as f32 * 0.005, *yrel as f32 * 0.005);
                None
            }
            Event::MouseWheel { y, .. } => {
                self.camera.zoom(-*y as f32);
                None
            }
            _ => None,
        };
        if let Some(i) = pick {
            if let Err(e) = self.select(ctx.gl(), i) {
                log::error!("{e}");
            }
        }
    }

    fn update(&mut self, _ctx: &mut Context, dt: f32) -> anyhow::Result<()> {
        self.time += dt;
        if !self.dragging && self.screenshot_dir.is_none() {
            self.camera.orbit(dt * 0.15, 0.0);
        }
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> anyhow::Result<()> {
        let size = ctx.drawable_size();
        let gl = ctx.gl();
        let renderer = self.renderer.as_mut().unwrap();
        let pipeline = self.pipeline.as_mut().unwrap();
        pipeline.sync_resolution(renderer, size);
        renderer.resize_if_needed(gl, size)?;
        renderer.set_time(self.time);

        let frame = StyleFrame {
            view: self.camera.view_matrix(),
            proj: self.camera.projection_matrix(ctx.aspect_ratio()),
            camera_pos: self.camera.position(),
        };
        let sun = Vec3::from(self.lighting.sun_dir).normalize();
        let bounds = ShadowBounds::Aabb { min: Vec3::new(-9.0, -0.5, -9.0), max: Vec3::new(9.0, 4.0, 9.0) };
        if renderer.begin_shadow_pass(gl, sun, &bounds) {
            for it in self.items.iter().filter(|i| i.mesh != PLANE) {
                renderer.shadow_draw(gl, &it.model, &self.meshes[it.mesh]);
            }
            renderer.end_shadow_pass(gl);
        }

        renderer.begin_scene(gl);
        unsafe {
            let fog = self.lighting.fog_color;
            gl.clear_color(fog[0], fog[1], fog[2], 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
        }
        let sky = [0.55, 0.65, 0.8];
        renderer.draw_skybox(gl, (frame.proj * frame.view).inverse().to_cols_array(), sky, [0.15, 0.3, 0.6]);

        pipeline.begin(gl, renderer, &frame, &self.lighting)?;
        let (white, checker) = (self.white.as_ref().unwrap().handle, self.checker.as_ref().unwrap().handle);
        for it in &self.items {
            let tex = if it.checker { checker } else { white };
            let mat = PbrMaterial { base_texture: Some(tex), ..it.material };
            pipeline.draw(gl, &self.meshes[it.mesh], &it.model, &mat);
        }
        let outlined = self.items.iter().filter(|i| i.mesh != PLANE).map(|i| (&self.meshes[i.mesh], &i.model));
        pipeline.draw_outlines(gl, renderer, &frame, &self.lighting, outlined)?;
        unsafe { gl.disable(glow::CULL_FACE) };
        renderer.present(gl, size, &pipeline.post_params());

        self.frame += 1;
        if let Some(dir) = self.screenshot_dir.clone() {
            if self.frame % 3 == 0 {
                let name = pipeline.style().name.clone();
                save_screenshot(gl, size, &dir.join(format!("{name}.png")))?;
                if self.style_index + 1 >= self.registry.all().len() {
                    ctx.should_quit = true;
                } else {
                    self.select(gl, self.style_index + 1)?;
                }
            }
        }
        Ok(())
    }
}

fn save_screenshot(gl: &glow::Context, (w, h): (u32, u32), path: &std::path::Path) -> anyhow::Result<()> {
    let mut px = vec![0u8; (w * h * 4) as usize];
    unsafe {
        gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(&mut px));
    }
    let row = (w * 4) as usize;
    let flipped: Vec<u8> = px.chunks(row).rev().flatten().copied().collect();
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    dust_engine::texture::save_rgba8_png(path, &flipped, w, h)?;
    log::info!("saved {}", path.display());
    Ok(())
}

fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    App::run("Dust render styles", 1280, 720, Gallery::new())
}
