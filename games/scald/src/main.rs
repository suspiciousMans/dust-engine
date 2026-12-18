//! SCALD: first-person horror in a boiling room. This file is the renderer
//! setup (grainy, uncanny, low-res 3D), a walkable test room and screenshots.

use anyhow::Result;
use dust_engine::app::{App, Context, Game};
use dust_engine::glam::{Mat4, Quat, Vec3};
use dust_engine::glow::{self, HasContext};
use dust_engine::mesh::{primitives, GpuMesh};
use dust_engine::renderer::{BloomSettings, PostParams, Renderer, ScreenOverlay};
use dust_engine::sdl2::controller::Button as Pad;
use dust_engine::sdl2::event::Event as SdlEvent;
use dust_engine::sdl2::keyboard::Keycode;
use dust_engine::shader::link_program;
use dust_engine::ui::egui::{Align2, Color32, FontId, LayerId, Order, Pos2};
use dust_engine::ui::EguiState;

const MESH_VERT: &str = include_str!("../assets/shaders/mesh.vert");
const MESH_FRAG: &str = include_str!("../assets/shaders/mesh.frag");
const POST_FRAG: &str = include_str!("../assets/shaders/post.frag");
/// Internal picture height: crunchy, but readable.
const INTERNAL_H: f32 = 270.0;
const BLOOM: BloomSettings = BloomSettings { threshold: 0.75, knee: 0.25, intensity: 0.55, iterations: 2 };
const ROOM: f32 = 6.0;
const CAULDRON: Vec3 = Vec3::new(0.0, 0.0, -1.0);
const CAULDRON_R: f32 = 1.55;

struct Sim {
    pos: Vec3,
    yaw: f32,
    pitch: f32,
    time: f32,
    bob: f32,
    /// 0 = body hangs high, 1 = body in the water.
    lowered: f32,
    target: f32,
    heat: f32,
    dread: f32,
    pain: f32,
    started: bool,
}

impl Sim {
    fn new() -> Self {
        Self { pos: Vec3::new(0.0, 1.6, 4.6), yaw: 0.0, pitch: -0.05, time: 0.0, bob: 0.0, lowered: 0.0, target: 0.0, heat: 0.0, dread: 0.15, pain: 0.0, started: false }
    }
    fn near_cauldron(&self) -> bool {
        Vec3::new(self.pos.x - CAULDRON.x, 0.0, self.pos.z - CAULDRON.z).length() < CAULDRON_R + 1.5
    }
    fn step(&mut self, dt: f32, mv: (f32, f32), look: (f32, f32), interact: bool) {
        self.time += dt;
        self.yaw -= look.0;
        self.pitch = (self.pitch - look.1).clamp(-1.3, 1.3);
        let fwd = Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos());
        let right = Vec3::new(fwd.z * -1.0, 0.0, fwd.x);
        let wish = fwd * mv.1 + right * mv.0;
        let speed = 2.1;
        let mut p = self.pos + wish * speed * dt;
        p.x = p.x.clamp(-ROOM + 0.5, ROOM - 0.5);
        p.z = p.z.clamp(-ROOM + 0.5, ROOM - 0.5);
        let d = Vec3::new(p.x - CAULDRON.x, 0.0, p.z - CAULDRON.z);
        if d.length() < CAULDRON_R + 0.35 {
            let n = d.normalize_or_zero();
            p.x = CAULDRON.x + n.x * (CAULDRON_R + 0.35);
            p.z = CAULDRON.z + n.z * (CAULDRON_R + 0.35);
        }
        if wish.length() > 0.05 {
            self.bob += dt * 7.5;
        }
        self.pos = Vec3::new(p.x, 1.62 + (self.bob).sin() * 0.025 * wish.length().min(1.0), p.z);
        if interact && self.near_cauldron() {
            self.target = 1.0 - self.target;
            self.started = true;
        }
        let k = (self.target - self.lowered).signum() * 0.18 * dt;
        self.lowered = (self.lowered + k).clamp(0.0, 1.0);
        let dist = Vec3::new(self.pos.x - CAULDRON.x, 0.0, self.pos.z - CAULDRON.z).length();
        let near = (1.0 - ((dist - CAULDRON_R) / 5.0)).clamp(0.0, 1.0);
        self.heat = near * 0.8 + self.lowered * 0.2;
        self.dread = 0.15 + 0.35 * near + 0.5 * self.lowered;
        self.pain = (self.pain - dt * 1.5).max(0.0);
        if self.lowered > 0.55 && self.lowered < 1.0 && (self.time * 1.7).fract() < dt * 1.7 {
            self.pain = 0.9;
        }
    }
    fn view(&self) -> Mat4 {
        let roll = (self.time * 0.31).sin() * 0.012 * (0.5 + self.dread);
        let rot = Quat::from_rotation_y(self.yaw) * Quat::from_rotation_x(self.pitch) * Quat::from_rotation_z(roll);
        Mat4::from_rotation_translation(rot, self.pos).inverse()
    }
    fn fov(&self) -> f32 {
        (66.0 + (self.time * 0.9).sin() * 1.2 + self.dread * 4.0).to_radians()
    }
}

struct Locs {
    model: Option<glow::UniformLocation>,
    color: Option<glow::UniformLocation>,
    emissive: Option<glow::UniformLocation>,
    surface: Option<glow::UniformLocation>,
}

struct Gfx {
    prog: glow::Program,
    l: Locs,
    cube: GpuMesh,
    sphere: GpuMesh,
    cyl: GpuMesh,
}

impl Gfx {
    fn new(gl: &glow::Context) -> Result<Self> {
        let prog = link_program(gl, MESH_VERT, MESH_FRAG)?;
        let u = |n: &str| unsafe { gl.get_uniform_location(prog, n) };
        let l = Locs { model: u("uModel"), color: u("uColor"), emissive: u("uEmissive"), surface: u("uSurface") };
        Ok(Self {
            prog,
            l,
            cube: GpuMesh::upload(gl, &primitives::cube())?,
            sphere: GpuMesh::upload(gl, &primitives::uv_sphere(9, 6))?,
            cyl: GpuMesh::upload(gl, &primitives::cylinder(14))?,
        })
    }
}

#[derive(Clone, Copy)]
enum Shape {
    Cube,
    Sphere,
    Cyl,
}

struct Draw<'a> {
    gl: &'a glow::Context,
    g: &'a Gfx,
}

impl Draw<'_> {
    fn put(&self, s: Shape, pos: Vec3, size: Vec3, rot: Quat, color: [f32; 3], a: f32, emissive: f32, surface: f32) {
        let m = Mat4::from_scale_rotation_translation(size, rot, pos);
        let l = &self.g.l;
        unsafe {
            self.gl.uniform_matrix_4_f32_slice(l.model.as_ref(), false, &m.to_cols_array());
            self.gl.uniform_4_f32(l.color.as_ref(), color[0], color[1], color[2], a);
            self.gl.uniform_1_f32(l.emissive.as_ref(), emissive);
            self.gl.uniform_1_f32(l.surface.as_ref(), surface);
        }
        let mesh = match s {
            Shape::Cube => &self.g.cube,
            Shape::Sphere => &self.g.sphere,
            Shape::Cyl => &self.g.cyl,
        };
        mesh.draw(self.gl);
    }
    fn cube(&self, pos: Vec3, size: Vec3, color: [f32; 3], emissive: f32, surface: f32) {
        self.put(Shape::Cube, pos, size, Quat::IDENTITY, color, 1.0, emissive, surface);
    }
}

const TILE: [f32; 3] = [0.62, 0.62, 0.6];
const IRON: [f32; 3] = [0.2, 0.2, 0.21];
const FLESH: [f32; 3] = [0.72, 0.62, 0.58];

fn lights(s: &Sim) -> Vec<(Vec3, f32, [f32; 3])> {
    let t = s.time;
    let flick = 0.8 + 0.2 * (t * 13.0).sin() * (t * 7.3).cos() + 0.1 * (t * 31.0).sin();
    let bulb = if (t * 0.4).fract() > 0.93 { 0.15 } else { 1.0 };
    vec![
        (Vec3::new(0.0, 0.5, -1.0), 10.0, [2.0 * flick, 0.8 * flick, 0.5 * flick]),
        (Vec3::new(0.0 + (t * 0.8).sin() * 0.4, 3.4, 0.5), 11.0, [1.1 * bulb, 1.1 * bulb, 1.05 * bulb]),
        (Vec3::new(-5.4, 2.6, -2.0), 7.5, [1.2, 0.05, 0.75]),
        (Vec3::new(5.4, 2.3, 2.5), 7.0, [0.05, 0.9, 1.0]),
        (Vec3::new(0.0, 2.6, -5.6), 4.5, [0.1, 1.0, 0.2]),
    ]
}

fn draw_scene(d: &Draw, s: &Sim) {
    let t = s.time;
    let r = ROOM;
    // Room shell.
    d.cube(Vec3::new(0.0, -0.25, 0.0), Vec3::new(r * 2.0 + 2.0, 0.5, r * 2.0 + 2.0), TILE, 0.0, 1.0);
    d.cube(Vec3::new(0.0, 4.25, 0.0), Vec3::new(r * 2.0 + 2.0, 0.5, r * 2.0 + 2.0), [0.42, 0.42, 0.4], 0.0, 1.0);
    for (p, sz) in [
        (Vec3::new(0.0, 2.0, -r - 0.5), Vec3::new(r * 2.0 + 2.0, 4.0, 1.0)),
        (Vec3::new(0.0, 2.0, r + 0.5), Vec3::new(r * 2.0 + 2.0, 4.0, 1.0)),
        (Vec3::new(-r - 0.5, 2.0, 0.0), Vec3::new(1.0, 4.0, r * 2.0)),
        (Vec3::new(r + 0.5, 2.0, 0.0), Vec3::new(1.0, 4.0, r * 2.0)),
    ] {
        d.cube(p, sz, TILE, 0.0, 1.0);
    }
    // Floor drain, with a dark glint.
    d.put(Shape::Cyl, Vec3::new(2.4, 0.01, 1.6), Vec3::new(0.7, 0.02, 0.7), Quat::IDENTITY, [0.05, 0.05, 0.05], 1.0, 0.0, 3.0);

    // The cauldron: iron body, rim, red liquid, fire logs underneath.
    d.put(Shape::Cyl, CAULDRON + Vec3::new(0.0, 0.7, 0.0), Vec3::new(CAULDRON_R * 2.0, 1.4, CAULDRON_R * 2.0), Quat::IDENTITY, IRON, 1.0, 0.0, 3.0);
    d.put(Shape::Cyl, CAULDRON + Vec3::new(0.0, 1.38, 0.0), Vec3::new(CAULDRON_R * 2.1, 0.12, CAULDRON_R * 2.1), Quat::IDENTITY, [0.3, 0.3, 0.3], 1.0, 0.0, 3.0);
    let swell = 1.0 + 0.01 * (t * 3.0).sin();
    d.put(Shape::Cyl, CAULDRON + Vec3::new(0.0, 1.31, 0.0), Vec3::new(CAULDRON_R * 1.8 * swell, 0.05, CAULDRON_R * 1.8 * swell), Quat::IDENTITY, [0.85, 0.05, 0.07], 1.0, 0.7 + 0.2 * (t * 5.0).sin(), 0.0);
    for i in 0..5 {
        let a = i as f32 * 1.26;
        d.put(Shape::Cyl, CAULDRON + Vec3::new(a.cos() * 0.5, 0.12, a.sin() * 0.5), Vec3::new(0.18, 1.2, 0.18), Quat::from_rotation_z(1.5707) * Quat::from_rotation_y(a), [1.0, 0.35, 0.1], 1.0, 0.9, 0.0);
    }
    // Bubbles.
    for i in 0..9 {
        let ph = i as f32 * 1.7;
        let life = ((t * 0.5 + ph).fract()).max(0.0);
        let a = ph * 2.4;
        let rad = 0.2 + (i % 4) as f32 * 0.32;
        let sz = 0.1 + 0.16 * (life * 3.14).sin();
        d.put(Shape::Sphere, CAULDRON + Vec3::new(a.cos() * rad, 1.34 + sz * 0.3, a.sin() * rad), Vec3::splat(sz), Quat::IDENTITY, [0.9, 0.12, 0.14], 1.0, 0.5, 0.0);
    }

    // Winch beam, chain and the hanging body.
    d.cube(Vec3::new(0.0, 3.8, -1.0), Vec3::new(0.35, 0.3, 7.5), IRON, 0.0, 3.0);
    let y = 3.4 - s.lowered * 2.15;
    d.cube(Vec3::new(0.0, (3.8 + y + 0.55) * 0.5, -1.0), Vec3::new(0.07, 3.8 - y - 0.55, 0.07), [0.25, 0.25, 0.26], 0.0, 3.0);
    let sw = (t * 0.9).sin() * 0.06 * (1.0 - s.lowered);
    let struggle = if s.lowered > 0.5 { (t * 18.0).sin() * 0.25 * (1.0 - (s.lowered - 0.5) * 1.6).max(0.0) } else { 0.0 };
    let b = Vec3::new(sw, y, -1.0);
    d.put(Shape::Cube, b + Vec3::new(0.0, -0.45, 0.0), Vec3::new(0.46, 0.7, 0.24), Quat::from_rotation_z(sw), FLESH, 1.0, 0.0, 2.0);
    d.put(Shape::Sphere, b + Vec3::new(0.0, -0.02, 0.0), Vec3::new(0.26, 0.3, 0.27), Quat::from_rotation_z(sw * 1.5), [0.8, 0.7, 0.66], 1.0, 0.0, 2.0);
    for sx in [-1.0f32, 1.0] {
        d.put(Shape::Cube, b + Vec3::new(sx * 0.34, -0.3, 0.0), Vec3::new(0.12, 0.7, 0.12), Quat::from_rotation_z(sx * (0.15 + struggle)), FLESH, 1.0, 0.0, 2.0);
        d.put(Shape::Cube, b + Vec3::new(sx * 0.13, -1.1, 0.0), Vec3::new(0.15, 0.9, 0.15), Quat::from_rotation_z(-sx * struggle * 0.5), [0.7, 0.58, 0.55], 1.0, 0.0, 2.0);
    }
    // Steam: translucent blobs drifting up.
    for i in 0..10 {
        let ph = i as f32 * 0.37;
        let life = (t * 0.22 + ph).fract();
        let a = ph * 9.0;
        d.put(Shape::Sphere, CAULDRON + Vec3::new(a.cos() * 0.8 * life + (t + ph).sin() * 0.2, 1.5 + life * 2.2, a.sin() * 0.8 * life), Vec3::splat(0.5 + life * 1.1), Quat::IDENTITY, [0.7, 0.7, 0.7], 0.12 * (1.0 - life), 0.1, 0.0);
    }

    // Meat hooks along the back wall, shelves of jars, a slab.
    for i in 0..7 {
        let x = -4.8 + i as f32 * 1.6;
        d.cube(Vec3::new(x, 3.0, -r + 0.2), Vec3::new(0.05, 1.2, 0.05), IRON, 0.0, 3.0);
        d.cube(Vec3::new(x, 2.35, -r + 0.28), Vec3::new(0.05, 0.05, 0.25), IRON, 0.0, 3.0);
        if i % 3 == 1 {
            d.put(Shape::Sphere, Vec3::new(x, 1.9, -r + 0.3), Vec3::new(0.3, 0.6, 0.25), Quat::IDENTITY, [0.7, 0.18, 0.2], 1.0, 0.0, 2.0);
        }
    }
    d.cube(Vec3::new(-4.6, 0.45, 2.8), Vec3::new(1.2, 0.9, 2.6), [0.55, 0.55, 0.55], 0.0, 3.0);
    d.cube(Vec3::new(-4.6, 0.95, 2.8), Vec3::new(1.3, 0.1, 2.7), [0.75, 0.75, 0.75], 0.0, 3.0);
    for i in 0..6 {
        let z = 0.5 + i as f32 * 0.7;
        d.cube(Vec3::new(r - 0.35, 1.2 + (i % 2) as f32 * 0.9, z - 3.0), Vec3::new(0.5, 0.05, 0.6), IRON, 0.0, 3.0);
        d.put(Shape::Cyl, Vec3::new(r - 0.35, 1.45 + (i % 2) as f32 * 0.9, z - 3.0), Vec3::new(0.3, 0.4, 0.3), Quat::IDENTITY, [0.8, 0.7, 0.6], 0.9, 0.2, 0.0);
    }

    // Neon: magenta strip, cyan tube, green exit slab.
    let pulse = 0.85 + 0.15 * (t * 40.0).sin() * (if (t * 0.7).fract() > 0.9 { 1.0 } else { 0.2 });
    d.cube(Vec3::new(-r + 0.05, 2.6, -2.0), Vec3::new(0.06, 0.12, 3.0), [1.0, 0.05, 0.7], 2.0 * pulse, 0.0);
    d.cube(Vec3::new(-r + 0.05, 2.9, -2.0), Vec3::new(0.06, 0.5, 0.12), [1.0, 0.05, 0.7], 2.0 * pulse, 0.0);
    d.cube(Vec3::new(r - 0.05, 2.3, 2.5), Vec3::new(0.06, 0.12, 2.4), [0.0, 0.9, 1.0], 2.0, 0.0);
    d.cube(Vec3::new(0.0, 2.6, -r + 0.05), Vec3::new(1.0, 0.35, 0.05), [0.1, 1.0, 0.25], 2.0, 0.0);
}

struct Scald {
    sim: Sim,
    gfx: Option<Gfx>,
    renderer: Option<Renderer>,
    egui: Option<EguiState>,
    shots: Option<Shots>,
    fixed_dt: Option<f32>,
}

struct Shots {
    dir: std::path::PathBuf,
    idx: usize,
    frame: u32,
}

/// (name, x, z, yaw, pitch, lowered, settle frames)
const SHOTS: [(&str, f32, f32, f32, f32, f32, u32); 5] = [
    ("01_entry", 0.0, 4.8, 0.0, -0.05, 0.0, 40),
    ("02_cauldron", 0.0, 2.0, 0.0, -0.3, 0.0, 40),
    ("03_neon", 3.5, 3.0, 1.2, 0.0, 0.0, 40),
    ("04_lowering", 0.0, 2.2, 0.0, 0.1, 0.7, 40),
    ("05_hooks", -3.0, -1.0, 0.0 - 0.9, 0.05, 0.0, 40),
];

impl Scald {
    fn new() -> Self {
        let shots = std::env::var_os("SCALD_SHOTS").map(|d| {
            let dir = std::path::PathBuf::from(d);
            let _ = std::fs::create_dir_all(&dir);
            Shots { dir, idx: 0, frame: 0 }
        });
        Self { sim: Sim::new(), gfx: None, renderer: None, egui: None, shots, fixed_dt: None }
    }
}

impl Game for Scald {
    fn init(&mut self, ctx: &mut Context) -> Result<()> {
        let gl = ctx.gl();
        self.gfx = Some(Gfx::new(gl)?);
        let mut r = Renderer::new(gl, ctx.drawable_size(), INTERNAL_H / ctx.drawable_size().1.max(1) as f32, POST_FRAG)?;
        r.set_bloom(gl, Some(BLOOM));
        self.renderer = Some(r);
        self.egui = Some(EguiState::new(ctx.gl_arc())?);
        if self.shots.is_some() {
            self.fixed_dt = Some(1.0 / 30.0);
        }
        Ok(())
    }

    fn handle_event(&mut self, _ctx: &mut Context, _event: &SdlEvent) {}

    fn update(&mut self, ctx: &mut Context, real_dt: f32) -> Result<()> {
        let dt = self.fixed_dt.unwrap_or(real_dt).min(0.1);
        let shots_on = self.shots.is_some();
        ctx.platform.sdl.mouse().set_relative_mouse_mode(!shots_on);
        ctx.platform.sdl.mouse().show_cursor(shots_on);
        if let Some(sh) = self.shots.as_mut() {
            if let Some(&(_, x, z, yaw, pitch, low, _)) = SHOTS.get(sh.idx) {
                if sh.frame == 0 {
                    self.sim.pos = Vec3::new(x, 1.62, z);
                    self.sim.yaw = yaw;
                    self.sim.pitch = pitch;
                    self.sim.lowered = low;
                    self.sim.target = low;
                }
                sh.frame += 1;
            } else {
                ctx.should_quit = true;
            }
        }
        let inp = &ctx.input;
        if inp.just_pressed(Keycode::Escape) || inp.controller_just_pressed(Pad::Start) {
            ctx.should_quit = true;
        }
        let k = |c: Keycode| if inp.is_key_down(c) { 1.0 } else { 0.0 };
        let (lx, ly) = inp.left_stick();
        let mv = ((k(Keycode::D) - k(Keycode::A) + lx).clamp(-1.0, 1.0), (k(Keycode::W) - k(Keycode::S) - ly).clamp(-1.0, 1.0));
        let (mx, my) = inp.mouse_delta();
        let (rx, ry) = inp.right_stick();
        let look = (mx as f32 * 0.0025 + rx * 2.2 * dt, my as f32 * 0.0025 + ry * 1.6 * dt);
        let act = inp.just_pressed(Keycode::E) || inp.controller_just_pressed(Pad::A);
        if shots_on {
            self.sim.step(dt, (0.0, 0.0), (0.0, 0.0), false);
        } else {
            self.sim.step(dt, mv, look, act);
        }
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> Result<()> {
        let size = ctx.drawable_size();
        let gl = ctx.platform.gl.clone();
        let gl = &*gl;
        let res = (INTERNAL_H / size.1.max(1) as f32).min(1.0);
        let internal = ((size.0 as f32 * res).round(), (size.1 as f32 * res).round());
        let mut renderer = self.renderer.take().unwrap();
        renderer.set_resolution_scale(res);
        renderer.resize_if_needed(gl, size)?;
        renderer.set_time(self.sim.time);
        let s = &self.sim;
        renderer.set_overlay(Some(ScreenOverlay {
            centre_px: [s.heat, s.dread],
            half_diag_px: 1.0,
            inner: s.pain,
            outer: 0.0,
            ring_alpha: [0.0; dust_engine::renderer::VIGNETTE_RINGS],
            grain_offset: [0.0, 0.0],
            grain_tile_px: 1.0,
            grain_strength: 0.0,
        }));
        renderer.begin_scene(gl);
        let g = self.gfx.as_ref().unwrap();
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let proj = Mat4::perspective_rh_gl(s.fov(), aspect, 0.08, 60.0);
        unsafe {
            gl.clear_color(0.03, 0.0, 0.01, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            gl.enable(glow::DEPTH_TEST);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
            gl.use_program(Some(g.prog));
            let u = |n: &str| gl.get_uniform_location(g.prog, n);
            gl.uniform_matrix_4_f32_slice(u("uView").as_ref(), false, &s.view().to_cols_array());
            gl.uniform_matrix_4_f32_slice(u("uProj").as_ref(), false, &proj.to_cols_array());
            gl.uniform_2_f32(u("uSnap").as_ref(), internal.0, internal.1);
            gl.uniform_1_f32(u("uTime").as_ref(), s.time);
            gl.uniform_1_f32(u("uBreath").as_ref(), 0.3 + s.dread);
            gl.uniform_3_f32(u("uAmbient").as_ref(), 0.2, 0.17, 0.17);
            gl.uniform_3_f32(u("uFogColor").as_ref(), 0.1, 0.01, 0.015);
            gl.uniform_1_f32(u("uFogStart").as_ref(), 4.0);
            gl.uniform_1_f32(u("uFogEnd").as_ref(), 30.0);
            gl.uniform_1_f32(u("uGore").as_ref(), 0.25 + 0.6 * s.lowered);
            let ls = lights(s);
            let mut pos = [0.0f32; 48];
            let mut col = [0.0f32; 36];
            for (i, (p, r, c)) in ls.iter().enumerate().take(12) {
                pos[i * 4..i * 4 + 4].copy_from_slice(&[p.x, p.y, p.z, *r]);
                col[i * 3..i * 3 + 3].copy_from_slice(c);
            }
            gl.uniform_4_f32_slice(u("uLightPos[0]").as_ref(), &pos);
            gl.uniform_3_f32_slice(u("uLightCol[0]").as_ref(), &col);
            gl.uniform_1_i32(u("uLightCount").as_ref(), ls.len() as i32);
        }
        let d = Draw { gl, g };
        // Opaque first, then the translucent steam (last in draw_scene) without depth writes.
        unsafe {
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        }
        draw_scene(&d, s);
        unsafe { gl.disable(glow::BLEND) };
        let post = PostParams { color_levels: 256.0, dither_strength: 0.0, tint_color: [0.0, 0.0, 0.0], tint_strength: (1.0 - s.time / 1.5).clamp(0.0, 1.0) };
        renderer.present(gl, size, &post);
        self.renderer = Some(renderer);

        let near = s.near_cauldron();
        let lowered = s.target > 0.5;
        let es = self.egui.as_mut().unwrap();
        let out = es.run(size, |c| {
            let p = c.layer_painter(LayerId::new(Order::Foreground, dust_engine::ui::egui::Id::new("scald")));
            let r = c.screen_rect();
            if near {
                let msg = if lowered { "[E] haul it back up" } else { "[E] lower the winch" };
                p.text(Pos2::new(r.center().x, r.max.y - 60.0), Align2::CENTER_CENTER, msg, FontId::monospace(18.0), Color32::from_rgb(210, 210, 205));
            }
            p.text(Pos2::new(r.min.x + 14.0, r.min.y + 12.0), Align2::LEFT_TOP, "SCALD  render test", FontId::monospace(13.0), Color32::from_rgb(170, 30, 40));
        });
        es.paint(size, out);

        if let Some(sh) = self.shots.as_mut() {
            if let Some(&(name, .., settle)) = SHOTS.get(sh.idx) {
                if sh.frame >= settle {
                    let (w, h) = (size.0 as usize, size.1 as usize);
                    let mut buf = vec![0u8; w * h * 4];
                    unsafe {
                        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                        gl.read_buffer(glow::BACK);
                        gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
                        gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(&mut buf));
                    }
                    let mut flipped = vec![0u8; buf.len()];
                    for row in 0..h {
                        flipped[(h - 1 - row) * w * 4..(h - row) * w * 4].copy_from_slice(&buf[row * w * 4..(row + 1) * w * 4]);
                    }
                    let path = sh.dir.join(format!("{name}.png"));
                    let _ = image::save_buffer(&path, &flipped, w as u32, h as u32, image::ColorType::Rgba8);
                    log::info!("wrote {}", path.display());
                    sh.idx += 1;
                    sh.frame = 0;
                }
            }
        }
        Ok(())
    }
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    App::run("SCALD", 1280, 720, Scald::new())
}
