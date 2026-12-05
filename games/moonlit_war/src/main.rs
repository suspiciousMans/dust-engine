//! MOONLIT WAR (working title): a third-person dark-fantasy walk through a
//! valley where the night never ended. See `story/story.ron` for the writing.
//!
//! Engine features exercised here: heightmap terrain with chunk LOD, far
//! landmark impostors, bloom, party follow, camera rails, the PS2 composite.

mod gfx;
mod party;
mod shots;
mod story;
mod world;

use std::collections::HashMap;
use std::path::PathBuf;

use anyhow::Result;
use dust_engine::app::{App, Context, Game};
use dust_engine::camera_rail::{CameraRail, RailKey};
use dust_engine::follow::{heading_of, FollowTuning, PartyTrail};
use dust_engine::glam::{Mat4, Quat, Vec3};
use dust_engine::glow::HasContext;
use dust_engine::lod::select_level_hysteresis;
use dust_engine::mesh::GpuMesh;
use dust_engine::renderer::{BloomSettings, PostParams, Renderer};
use dust_engine::sdl2::event::Event;
use dust_engine::sdl2::keyboard::Keycode;
use dust_engine::ui::{egui, EguiState};

use gfx::{Frame, Gfx, POST_FRAG};
use party::{Companion, Kind};
use story::Story;
use world::{figure_parts, part, Part, Shape, World, CAMP, SWORD};

const RES_SCALE: f32 = 0.375;
const FAR: f32 = 1200.0;
const MOON_RADIUS: f32 = 0.15;
const PLAYER_SPEED: f32 = 4.4;
const ECHO_LEN: f32 = 24.0;

/// Direction of the giant moon in the sky.
fn moon_sky_dir() -> Vec3 {
    Vec3::new(0.22, 0.30, -0.93).normalize()
}
/// Direction used for lighting (higher than the sky moon so the ground reads).
fn moon_light_dir() -> Vec3 {
    Vec3::new(0.25, 0.72, -0.55).normalize()
}

struct Player {
    pos: Vec3,
    vy: f32,
    yaw: f32,
    moving: bool,
}

struct Echo {
    t: f32,
    active: bool,
    cooldown: f32,
    found: u32,
}

pub struct Moonlit {
    gfx: Option<Gfx>,
    renderer: Option<Renderer>,
    egui: Option<EguiState>,
    world: World,
    story: Story,
    chunk_meshes: HashMap<(usize, usize, usize), GpuMesh>,
    chunk_lod: HashMap<(usize, usize), usize>,
    player: Player,
    cam_yaw: f32,
    cam_pitch: f32,
    cam_dist: f32,
    trail: PartyTrail,
    party: Vec<Companion>,
    night: u32,
    rest: Option<f32>,
    time: f32,
    rail: CameraRail,
    rail_t: Option<f32>,
    echo: Echo,
    caption: Option<(String, f32)>,
    motes: Vec<Vec3>,
    shots: Option<shots::Tour>,
    fixed_dt: Option<f32>,
    idle_for: f32,
    /// Cinematic camera pose (eye, target) that overrides the follow camera.
    cam_override: Option<(Vec3, Vec3)>,
    bloom: bool,
    root: PathBuf,
}

impl Moonlit {
    fn new() -> Self {
        let root = dust_engine::platform::asset_root(env!("CARGO_MANIFEST_DIR"));
        let world = World::new();
        let spawn_xz = (-6.0, 22.0);
        let y = world.support(spawn_xz.0, spawn_xz.1, 50.0);
        let spawn = Vec3::new(spawn_xz.0, y, spawn_xz.1);
        let mut m = Self {
            gfx: None,
            renderer: None,
            egui: None,
            story: Story::load(&root),
            chunk_meshes: HashMap::new(),
            chunk_lod: HashMap::new(),
            player: Player { pos: spawn, vy: 0.0, yaw: 0.0, moving: false },
            cam_yaw: 0.0,
            cam_pitch: 0.3,
            cam_dist: 12.0,
            trail: PartyTrail::new(spawn, 0.4, 60.0),
            party: Vec::new(),
            night: 0,
            rest: None,
            time: 0.0,
            rail: CameraRail::new(vec![RailKey { eye: Vec3::ZERO, target: Vec3::ZERO }], 1.0),
            rail_t: Some(0.0),
            echo: Echo { t: 0.0, active: false, cooldown: 0.0, found: 0 },
            caption: None,
            motes: Vec::new(),
            shots: shots::Tour::from_env(),
            fixed_dt: None,
            idle_for: 0.0,
            cam_override: None,
            bloom: std::env::var_os("MOONLIT_NOBLOOM").is_none(),
            root,
            world,
        };
        m.place_party_behind(0.0);
        m.build_rail();
        for i in 0..90 {
            let f = i as f32;
            m.motes.push(Vec3::new(((f * 12.9898).sin() * 43758.5).fract() * 90.0 - 45.0, ((f * 78.233).sin() * 12345.6).fract().abs() * 5.0 + 0.5, ((f * 39.346).sin() * 9876.5).fract() * 90.0 - 45.0));
        }
        m
    }

    fn build_rail(&mut self) {
        let p = self.player.pos;
        // The last key is exactly the follow camera, so the hand-off is seamless.
        let tp_target = p + Vec3::new(0.0, 1.7, 0.0);
        let tp_eye = tp_target + Vec3::new(0.0, self.cam_pitch.sin(), self.cam_pitch.cos()) * self.cam_dist;
        self.rail = CameraRail::new(
            vec![
                RailKey { eye: p + Vec3::new(-34.0, 24.0, 70.0), target: p + Vec3::new(18.0, 16.0, -80.0) },
                RailKey { eye: p + Vec3::new(-18.0, 10.0, 46.0), target: p + Vec3::new(14.0, 11.0, -70.0) },
                RailKey { eye: p + Vec3::new(-6.0, 7.0, 28.0), target: p + Vec3::new(6.0, 7.0, -50.0) },
                RailKey { eye: tp_eye, target: tp_target },
            ],
            10.0,
        );
    }

    /// Lines the party up behind the player along the heading, as if they had walked here.
    fn place_party_behind(&mut self, heading: f32) {
        let back = Quat::from_rotation_y(heading) * Vec3::Z;
        let side = Quat::from_rotation_y(heading) * Vec3::X;
        let p = self.player.pos;
        self.trail.reset(p);
        for i in 1..=24 {
            self.trail.record(p + back * (i as f32 * 0.5));
        }
        // record() stores newest first, so rebuild with the oldest last.
        self.trail.reset(p);
        let mut pts: Vec<Vec3> = (1..=24).map(|i| p + back * (i as f32 * 0.5)).collect();
        pts.reverse();
        let mut t = PartyTrail::new(pts[0], 0.4, 60.0);
        for q in pts.iter().skip(1) {
            t.record(*q);
        }
        t.record(p);
        self.trail = t;
        self.player.yaw = heading;
        let slots = self.formation_slots();
        let kinds = [Kind::Wizard, Kind::Brannoc, Kind::Wren, Kind::Hollow];
        let gaps = [3.2, 3.6, 5.6, 6.4];
        let lateral = [-3.0, 3.2, -4.6, 5.0];
        self.party = kinds
            .iter()
            .enumerate()
            .map(|(i, &k)| {
                let pos = slots[i];
                let _ = side;
                let mut c = Companion::new(k, pos, gaps[i], lateral[i]);
                c.pos.y = self.world.support(c.pos.x, c.pos.z, p.y + 1.0);
                c.yaw = heading;
                c
            })
            .collect();
    }

    /// Resting positions around the leader: two flanking, two further back.
    fn formation_slots(&self) -> [Vec3; 4] {
        let rot = Quat::from_rotation_y(self.player.yaw);
        let p = self.player.pos;
        let offs = [Vec3::new(-3.4, 0.0, 2.2), Vec3::new(3.4, 0.0, 2.2), Vec3::new(-5.0, 0.0, 5.0), Vec3::new(5.0, 0.0, 5.0)];
        offs.map(|o| p + rot * o)
    }

    fn cam_forward(&self) -> Vec3 {
        Vec3::new(-self.cam_yaw.sin(), 0.0, -self.cam_yaw.cos())
    }

    fn camera_pose(&self) -> (Vec3, Vec3) {
        if let Some(pose) = self.cam_override {
            return pose;
        }
        if let Some(t) = self.rail_t {
            let pose = self.rail.sample(t);
            return (pose.eye, pose.target);
        }
        let target = self.player.pos + Vec3::new(0.0, 1.7, 0.0);
        let dir = Vec3::new(
            self.cam_yaw.sin() * self.cam_pitch.cos(),
            self.cam_pitch.sin(),
            self.cam_yaw.cos() * self.cam_pitch.cos(),
        );
        let mut eye = target + dir * self.cam_dist;
        let ground = self.world.map.height_at(eye.x, eye.z) + 0.9;
        if eye.y < ground {
            eye.y = ground;
        }
        (eye, target)
    }

    fn fire_flicker(&self) -> f32 {
        let t = self.time;
        0.82 + 0.12 * (t * 11.0).sin() + 0.08 * (t * 23.0 + 1.3).sin() + 0.05 * (t * 41.0).sin()
    }

    fn near_fire(&self) -> bool {
        self.player.pos.distance(Vec3::new(CAMP.x, self.player.pos.y, CAMP.z + 5.0)) < 10.0
    }

    fn start_rest(&mut self) {
        if self.rest.is_none() {
            self.rest = Some(0.0);
        }
    }

    fn say(&mut self, text: impl Into<String>, secs: f32) {
        self.caption = Some((text.into(), secs));
    }

    fn update_player(&mut self, ctx: &Context, dt: f32) {
        let inp = &ctx.input;
        let mut mv = Vec3::ZERO;
        let f = self.cam_forward();
        let r = Vec3::new(self.cam_yaw.cos(), 0.0, -self.cam_yaw.sin());
        if inp.is_key_down(Keycode::W) || inp.is_key_down(Keycode::Up) {
            mv += f;
        }
        if inp.is_key_down(Keycode::S) || inp.is_key_down(Keycode::Down) {
            mv -= f;
        }
        if inp.is_key_down(Keycode::D) {
            mv += r;
        }
        if inp.is_key_down(Keycode::A) {
            mv -= r;
        }
        let (sx, sy) = inp.left_stick();
        mv += r * sx - f * sy;
        self.player.moving = mv.length_squared() > 1e-4 && self.rest.is_none();
        if self.player.moving {
            let dir = mv.normalize();
            let speed = if inp.is_key_down(Keycode::LShift) { PLAYER_SPEED * 1.7 } else { PLAYER_SPEED };
            let step = dir * speed * dt;
            let p = self.player.pos;
            for cand in [p + step, p + Vec3::new(step.x, 0.0, 0.0), p + Vec3::new(0.0, 0.0, step.z)] {
                if !self.world.blocked(cand.x, cand.z, p.y) {
                    self.player.pos.x = cand.x;
                    self.player.pos.z = cand.z;
                    break;
                }
            }
            if let Some(h) = heading_of(dir) {
                let mut d = h - self.player.yaw;
                while d > std::f32::consts::PI {
                    d -= std::f32::consts::TAU;
                }
                while d < -std::f32::consts::PI {
                    d += std::f32::consts::TAU;
                }
                self.player.yaw += d * (dt * 10.0).min(1.0);
            }
        }
        // Gravity against terrain and platforms.
        let ground = self.world.support(self.player.pos.x, self.player.pos.z, self.player.pos.y);
        if self.player.pos.y > ground + 0.02 {
            self.player.vy -= 24.0 * dt;
            self.player.pos.y = (self.player.pos.y + self.player.vy * dt).max(ground);
        } else {
            self.player.vy = 0.0;
            self.player.pos.y = ground;
        }
        let p = self.player.pos;
        self.trail.record(p);
    }

    fn update_echo(&mut self, dt: f32) {
        let trig = self.world.echo_trigger;
        let d = Vec3::new(self.player.pos.x - trig.x, 0.0, self.player.pos.z - trig.z).length();
        self.echo.cooldown = (self.echo.cooldown - dt).max(0.0);
        if !self.echo.active && d < 12.0 && self.echo.cooldown <= 0.0 {
            self.echo.active = true;
            self.echo.t = 0.0;
        }
        if self.echo.active {
            self.echo.t += dt;
            let lines = &self.story.echoes[0].lines;
            let idx = ((self.echo.t / ECHO_LEN) * lines.len() as f32) as usize;
            if let Some(l) = lines.get(idx.min(lines.len().saturating_sub(1))) {
                self.caption = Some((l.clone(), 0.5));
            }
            if self.echo.t >= ECHO_LEN {
                self.echo.active = false;
                self.echo.cooldown = 30.0;
                self.echo.found += 1;
                if let Some((name, line)) = self.story.companions.first().and_then(|c| c.echo_reactions.first().map(|l| (c.name.clone(), l.clone()))) {
                    self.say(format!("{name}: {line}"), 6.0);
                }
            }
        }
    }

    fn update_rest(&mut self, dt: f32) {
        if let Some(t) = self.rest {
            let nt = t + dt;
            if t < 2.0 && nt >= 2.0 {
                self.night += 1;
                let d = self.story.dreams.get((self.night as usize - 1) % self.story.dreams.len().max(1)).cloned().unwrap_or_default();
                self.say(d, 4.5);
            }
            self.rest = if nt > 5.0 { None } else { Some(nt) };
        }
    }

    /// Streams terrain chunk meshes in for the LOD each chunk currently wants.
    fn ensure_terrain(&mut self, gl: &dust_engine::glow::Context, eye: Vec3) {
        let c = &self.world.chunks;
        let mut want = Vec::new();
        for cz in 0..c.chunks_z {
            for cx in 0..c.chunks_x {
                let center = c.chunk_center(&self.world.map, cx, cz);
                let dist = ((center.x - eye.x).powi(2) + (center.y - eye.z).powi(2)).sqrt();
                if dist > FAR {
                    continue;
                }
                let current = self.chunk_lod.get(&(cx, cz)).copied().unwrap_or(0);
                let lod = if self.chunk_lod.contains_key(&(cx, cz)) {
                    select_level_hysteresis(dist, &c.lod_distances, current, 12.0)
                } else {
                    c.lod_for(&self.world.map, cx, cz, eye)
                };
                want.push(((cx, cz), lod));
            }
        }
        for ((cx, cz), lod) in want {
            self.chunk_lod.insert((cx, cz), lod);
            self.chunk_meshes.entry((cx, cz, lod)).or_insert_with(|| {
                let data = self.world.chunks.build_chunk(&self.world.map, cx, cz, lod);
                GpuMesh::upload(gl, &data).expect("terrain chunk upload")
            });
        }
    }


    fn lights(&self) -> Vec<(Vec3, f32, [f32; 3])> {
        let fl = self.fire_flicker();
        let mut l = vec![(Vec3::new(CAMP.x, self.world.map.height_at(CAMP.x, CAMP.z + 5.0) + 1.8, CAMP.z + 5.0), 30.0, [1.25 * fl, 0.62 * fl, 0.24 * fl])];
        for c in &self.party {
            if let Some(p) = c.light() {
                l.push((p, 18.0, [0.95, 0.62, 0.3]));
            }
        }
        // Pilgrim lantern on the Riverblade steps.
        l.push((SWORD + Vec3::new(104.0, 2.4, -13.0), 14.0, [0.9, 0.55, 0.25]));
        if self.echo.active {
            let a = echo_alpha(self.echo.t);
            l.push((SWORD + Vec3::new(105.0, 14.0, 0.0), 70.0, [0.3 * a, 0.55 * a, 1.0 * a]));
        }
        l
    }

    fn fog_color(&self) -> [f32; 3] {
        let n = (self.night as f32).min(6.0);
        [0.032 + n * 0.006, 0.048, 0.092 - n * 0.006]
    }
}

fn draw_parts(gl: &dust_engine::glow::Context, g: &Gfx, base: &Mat4, parts: &[Part], alpha: f32, emissive_boost: f32) {
        for p in parts {
            let mesh = match p.shape {
                Shape::Cube => &g.prims.cube,
                Shape::Sphere => &g.prims.sphere,
                Shape::Cylinder => &g.prims.cylinder,
                Shape::Cone => &g.prims.cone,
            };
            let mut c = p.color;
            c[3] *= alpha;
            g.draw(gl, mesh, &(*base * p.local), c, p.emissive + emissive_boost);
        }
}

fn echo_alpha(t: f32) -> f32 {
    let fin = (t / 2.5).clamp(0.0, 1.0);
    let fout = ((ECHO_LEN - t) / 2.5).clamp(0.0, 1.0);
    fin.min(fout)
}

impl Game for Moonlit {
    fn init(&mut self, ctx: &mut Context) -> Result<()> {
        let gl = ctx.gl();
        unsafe {
            gl.enable(dust_engine::glow::DEPTH_TEST);
        }
        self.gfx = Some(Gfx::new(gl)?);
        let mut r = Renderer::new(gl, ctx.drawable_size(), RES_SCALE, POST_FRAG)?;
        if self.bloom {
            r.set_bloom(gl, Some(BloomSettings { threshold: 0.72, knee: 0.2, intensity: 0.6, iterations: 2 }));
        }
        self.renderer = Some(r);
        self.egui = Some(EguiState::new(ctx.gl_arc())?);
        if self.shots.is_some() {
            self.fixed_dt = Some(1.0 / 30.0);
        } else {
            ctx.platform.sdl.mouse().set_relative_mouse_mode(true);
        }
        log::info!("story loaded: {} companions, {} echoes", self.story.companions.len(), self.story.echoes.len());
        Ok(())
    }

    fn handle_event(&mut self, ctx: &mut Context, event: &Event) {
        if let Event::KeyDown { keycode: Some(k), repeat: false, .. } = event {
            if *k == Keycode::Escape {
                ctx.should_quit = true;
            }
            if self.rail_t.is_some() && *k != Keycode::Escape {
                self.rail_t = None;
            }
            if *k == Keycode::E && self.near_fire() {
                self.start_rest();
            }
            if *k == Keycode::B {
                self.bloom = !self.bloom;
                let gl = ctx.platform.gl.clone();
                if let Some(r) = self.renderer.as_mut() {
                    r.set_bloom(&gl, self.bloom.then(|| BloomSettings { threshold: 0.72, knee: 0.2, intensity: 0.6, iterations: 2 }));
                }
            }
        }
    }

    fn update(&mut self, ctx: &mut Context, real_dt: f32) -> Result<()> {
        let dt = self.fixed_dt.unwrap_or(real_dt).min(0.1);
        // Screenshot tour drives the whole game state.
        if let Some(mut tour) = self.shots.take() {
            tour.update(self, dt);
            if tour.finished() {
                ctx.should_quit = true;
            }
            self.shots = Some(tour);
        }
        self.time += dt;
        if let Some(t) = self.rail_t.as_mut() {
            *t += dt;
            if self.rail.is_finished(*t) {
                self.rail_t = None;
            }
        }
        if self.rail_t.is_none() {
            let (dx, dy) = ctx.input.mouse_delta();
            self.cam_yaw -= dx as f32 * 0.0035;
            self.cam_pitch = (self.cam_pitch + dy as f32 * 0.003).clamp(-0.25, 1.2);
            if ctx.input.is_key_down(Keycode::Left) {
                self.cam_yaw += 1.8 * dt;
            }
            if ctx.input.is_key_down(Keycode::Right) {
                self.cam_yaw -= 1.8 * dt;
            }
            if self.shots.is_none() {
                self.update_player(ctx, dt);
            }
        }
        if self.shots.is_some() && self.rail_t.is_none() {
            // The tour sets positions; still settle gravity and record the trail.
            let g = self.world.support(self.player.pos.x, self.player.pos.z, self.player.pos.y + 0.5);
            self.player.pos.y = g;
        }
        let tune = FollowTuning::default();
        // When the leader stands still the party fans out beside and behind them.
        self.idle_for = if self.player.moving { 0.0 } else { self.idle_for + dt };
        let slots = self.formation_slots();
        for (i, c) in self.party.iter_mut().enumerate() {
            let f = (self.idle_for > 0.6).then(|| slots[i]);
            c.update(&self.world, &self.trail, dt, &tune, f);
        }
        self.update_echo(dt);
        self.update_rest(dt);
        if let Some((_, t)) = self.caption.as_mut() {
            *t -= dt;
            if *t <= 0.0 {
                self.caption = None;
            }
        }
        // Dust motes drift around the player.
        let t = self.time;
        for (i, m) in self.motes.iter_mut().enumerate() {
            let f = i as f32;
            m.y += (t * 0.6 + f).sin() * 0.004;
            m.x += (t * 0.3 + f * 1.7).cos() * 0.004;
        }
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> Result<()> {
        let size = ctx.drawable_size();
        let gl = ctx.platform.gl.clone();
        let gl = &*gl;
        let (eye, target) = self.camera_pose();
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let fov = if self.rail_t.is_some() { 62f32 } else { 58f32 };
        let view = Mat4::look_at_rh(eye, target, Vec3::Y);
        let proj = Mat4::perspective_rh_gl(fov.to_radians(), aspect, 0.3, FAR);
        let internal = ((size.0 as f32 * RES_SCALE).round(), (size.1 as f32 * RES_SCALE).round());
        let frame = Frame {
            view,
            proj,
            eye,
            time: self.time,
            moon_dir: moon_sky_dir(),
            light_dir: moon_light_dir(),
            fog_color: self.fog_color(),
            fog_start: 18.0,
            fog_end: 430.0,
            snap: [internal.0, internal.1],
            lights: self.lights(),
        };

        self.ensure_terrain(gl, eye);
        let mut renderer = self.renderer.take().unwrap();
        renderer.resize_if_needed(gl, size)?;
        renderer.set_time(self.time);
        renderer.begin_scene(gl);
        unsafe {
            gl.clear_color(0.02, 0.03, 0.06, 1.0);
            gl.clear(dust_engine::glow::COLOR_BUFFER_BIT | dust_engine::glow::DEPTH_BUFFER_BIT);
        }
        let g = self.gfx.as_ref().unwrap();
        g.draw_sky(gl, &frame, MOON_RADIUS, [0.12, 0.2, 0.34], [0.012, 0.02, 0.05]);
        g.begin_meshes(gl, &frame);

        // Terrain chunks (only those within sight).
        g.set_terrain(gl, true);
        g.set_fog_cap(gl, 1.0);
        let ident = Mat4::IDENTITY;
        let fwd = (target - eye).normalize();
        for (&(cx, cz), &lod) in &self.chunk_lod {
            let c = self.world.chunks.chunk_center(&self.world.map, cx, cz);
            let to = Vec3::new(c.x - eye.x, 0.0, c.y - eye.z);
            // Cheap cull: chunks well behind the camera.
            let flat_fwd = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero();
            if to.length() > 70.0 && to.normalize().dot(flat_fwd) < -0.35 {
                continue;
            }
            if let Some(m) = self.chunk_meshes.get(&(cx, cz, lod)) {
                g.draw(gl, m, &ident, [1.0, 1.0, 1.0, 1.0], 0.0);
            }
        }
        g.set_terrain(gl, false);

        // Static dressing.
        for prop in &self.world.props {
            if prop.pos.distance(eye) > prop.cull + 60.0 {
                continue;
            }
            let base = Mat4::from_translation(prop.pos);
            draw_parts(gl, g, &base, &prop.parts, 1.0, 0.0);
        }

        // Far landmarks: always visible, pulled inside the far plane.
        let drift = Quat::from_rotation_y(self.night as f32 * 0.02);
        for fl in &self.world.far {
            let mut lm = fl.landmark;
            lm.position = drift * lm.position;
            let d = lm.resolve(eye, FAR);
            let base = Mat4::from_translation(d.position) * Mat4::from_scale(Vec3::splat(d.scale));
            for p in &fl.parts {
                g.set_fog_cap(gl, if p.emissive > 0.5 { 0.62 } else { d.fog_cap + 0.07 });
                draw_parts(gl, g, &base, std::slice::from_ref(p), 1.0, 0.0);
            }
        }
        g.set_fog_cap(gl, 1.0);

        // Campfire.
        let fl = self.fire_flicker();
        let fire_pos = Vec3::new(CAMP.x, self.world.map.height_at(CAMP.x, CAMP.z + 5.0), CAMP.z + 5.0);
        let flame = [
            part(Shape::Cone, Vec3::new(0.0, 0.9, 0.0), Quat::IDENTITY, Vec3::new(1.5 * fl, 2.2 * fl, 1.5 * fl), [1.0, 0.45, 0.12], 1.6),
            part(Shape::Cone, Vec3::new(0.15, 0.7, 0.1), Quat::from_rotation_y(self.time), Vec3::new(0.9, 1.5 * (2.0 - fl), 0.9), [1.0, 0.8, 0.35], 2.4),
            part(Shape::Cylinder, Vec3::new(0.0, 0.2, 0.0), Quat::from_rotation_z(1.2), Vec3::new(0.35, 2.0, 0.35), [0.12, 0.07, 0.05], 0.0),
        ];
        draw_parts(gl, g, &Mat4::from_translation(fire_pos), &flame, 1.0, 0.0);

        // The player.
        let mut pp = figure_parts([0.16, 0.30, 0.36], 1.85, true);
        let bob = if self.player.moving { (self.time * 9.0).sin() * 0.06 } else { 0.0 };
        pp.push(part(Shape::Cone, Vec3::new(0.0, 0.7, 0.18), Quat::IDENTITY, Vec3::new(0.95, 1.4, 0.35), [0.12, 0.22, 0.27], 0.3));
        let pbase = Mat4::from_translation(self.player.pos + Vec3::new(0.0, bob, 0.0)) * Mat4::from_rotation_y(self.player.yaw);
        draw_parts(gl, g, &pbase, &pp, 1.0, 0.0);

        // Companions.
        for c in &self.party {
            let base = Mat4::from_translation(c.pos) * Mat4::from_rotation_y(c.yaw);
            draw_parts(gl, g, &base, &c.parts(self.time), 1.0, 0.0);
        }

        // Staring figures that turn to watch you and never blink.
        for (i, s) in self.world.staring.iter().enumerate() {
            if s.from_night > self.night || s.pos.distance(eye) > 260.0 {
                continue;
            }
            let to = self.player.pos - s.pos;
            let yaw = heading_of(to).unwrap_or(s.yaw);
            let morph = 1.0 + 0.05 * (self.time * 0.2 + i as f32 * 2.0).sin();
            let base = Mat4::from_translation(s.pos) * Mat4::from_rotation_y(yaw) * Mat4::from_scale(Vec3::new(morph, 1.0, morph));
            let parts = figure_parts([0.34, 0.34, 0.4], 3.2, true);
            draw_parts(gl, g, &base, &parts, 1.0, 0.0);
        }
        // The stranger at camp that nobody else sees.
        if self.night >= 1 {
            let sp = Vec3::new(-10.5, self.world.map.height_at(-10.5, 12.0), 12.0);
            let yaw = heading_of(self.player.pos - sp).unwrap_or(0.0);
            let base = Mat4::from_translation(sp) * Mat4::from_rotation_y(yaw);
            let mut parts = figure_parts([0.02, 0.02, 0.03], 3.6, false);
            parts[1].color = [0.02, 0.02, 0.03, 1.0];
            for sx in [-1.0f32, 1.0] {
                parts.push(part(Shape::Sphere, Vec3::new(sx * 0.16, 3.2, -0.33), Quat::IDENTITY, Vec3::splat(0.1), [0.9, 0.95, 1.0], 3.0));
            }
            draw_parts(gl, g, &base, &parts, 1.0, 0.0);
        }

        // Dust motes / fireflies.
        for (i, m) in self.motes.iter().enumerate() {
            let p = self.player.pos + *m;
            let c = if i % 3 == 0 { [1.0, 0.8, 0.4] } else { [0.5, 0.75, 1.0] };
            g.draw(gl, &g.prims.cube, &(Mat4::from_translation(Vec3::new(p.x, p.y + self.world.map.height_at(p.x, p.z) - self.player.pos.y + 1.0, p.z)) * Mat4::from_scale(Vec3::splat(0.07))), [c[0], c[1], c[2], 1.0], 2.2);
        }

        // Echo: the war replayed as ghosts.
        if self.echo.active {
            g.set_blend(gl, true);
            let a = echo_alpha(self.echo.t) * 0.55;
            let a0 = SWORD;
            let u = (self.echo.t / ECHO_LEN).clamp(0.0, 1.0);
            for i in 0..14 {
                let lane = if i % 2 == 0 { -2.4 } else { 2.4 };
                let x = 170.0 - 120.0 * ((u * 1.1) - i as f32 * 0.03).clamp(0.0, 1.0);
                let base = Mat4::from_translation(a0 + Vec3::new(x, 5.0 + (self.time * 6.0 + i as f32).sin().abs() * 0.12, lane + (i / 2) as f32 * 0.0)) * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2 * 1.0 + 0.0);
                let mut parts = figure_parts([0.55, 0.75, 1.0], 2.0, true);
                parts.push(part(Shape::Cylinder, Vec3::new(0.5, 1.4, 0.0), Quat::IDENTITY, Vec3::new(0.06, 3.0, 0.06), [0.7, 0.85, 1.0], 0.8));
                draw_parts(gl, g, &base, &parts, a, 0.9);
            }
            // The kneeling giant.
            let gb = Mat4::from_translation(a0 + Vec3::new(150.0, 5.0, 0.0)) * Mat4::from_rotation_y(-std::f32::consts::FRAC_PI_2);
            let giant = figure_parts([0.45, 0.65, 0.95], 46.0, true);
            draw_parts(gl, g, &gb, &giant, a * 0.6, 0.6);
            g.set_blend(gl, false);
        }

        // Compose to the window.
        let tint = match self.rest {
            Some(t) if t < 2.0 => (t / 2.0).clamp(0.0, 1.0),
            Some(t) => ((5.0 - t) / 3.0).clamp(0.0, 1.0),
            None => 0.0,
        };
        let intro_fade = if self.rail_t.is_some() { (1.0 - self.rail_t.unwrap() / 1.5).clamp(0.0, 1.0) } else { 0.0 };
        let post = PostParams {
            color_levels: 30.0,
            dither_strength: 1.0,
            tint_color: [0.0, 0.0, 0.0],
            tint_strength: tint.max(intro_fade),
        };
        renderer.present(gl, size, &post);
        self.renderer = Some(renderer);

        // HUD text.
        let hud = self.hud_state(ctx.time.elapsed);
        let es = self.egui.as_mut().unwrap();
        let out = es.run(size, |c| draw_hud(c, &hud));
        es.paint(size, out);

        if let Some(mut tour) = self.shots.take() {
            tour.after_render(gl, size);
            self.shots = Some(tour);
        }
        Ok(())
    }
}

struct Hud {
    title: Option<(String, String, f32)>,
    caption: Option<String>,
    hint: Option<String>,
    echoes: u32,
    night: u32,
    intro_line: Option<String>,
    fade: f32,
}

impl Moonlit {
    fn hud_state(&self, _wall: f32) -> Hud {
        let intro = self.rail_t;
        let title = intro.filter(|&t| t > 1.0 && t < 8.0).map(|t| {
            let a = ((t - 1.0) / 1.5).clamp(0.0, 1.0).min(((8.0 - t) / 1.5).clamp(0.0, 1.0));
            (self.story.title.clone(), self.story.tagline.clone(), a)
        });
        let intro_line = intro.and_then(|t| {
            let lines = &self.story.intro_lines;
            let idx = ((t / 10.0) * lines.len() as f32) as usize;
            (t > 3.0).then(|| lines.get(idx.min(lines.len().saturating_sub(1))).cloned()).flatten()
        });
        let hint = if self.rail_t.is_some() {
            Some("any key to skip".to_string())
        } else if self.near_fire() && self.rest.is_none() {
            Some("E: rest by the fire".to_string())
        } else {
            None
        };
        Hud {
            title,
            caption: self.caption.as_ref().map(|(s, _)| s.clone()),
            hint,
            echoes: self.echo.found,
            night: self.night,
            intro_line,
            fade: 0.0,
        }
    }
}

fn draw_hud(ctx: &egui::Context, h: &Hud) {
    let p = ctx.layer_painter(egui::LayerId::background());
    let r = ctx.screen_rect();
    let font = |s: f32| egui::FontId::proportional(s);
    let shadowed = |pos: egui::Pos2, al: egui::Align2, t: &str, s: f32, col: egui::Color32| {
        p.text(pos + egui::vec2(2.0, 2.0), al, t, font(s), egui::Color32::from_black_alpha(200));
        p.text(pos, al, t, font(s), col);
    };
    if let Some((title, tag, a)) = &h.title {
        let al = (a * 255.0) as u8;
        shadowed(r.center() - egui::vec2(0.0, 40.0), egui::Align2::CENTER_CENTER, title, 64.0, egui::Color32::from_rgba_unmultiplied(220, 230, 255, al));
        shadowed(r.center() + egui::vec2(0.0, 20.0), egui::Align2::CENTER_CENTER, tag, 18.0, egui::Color32::from_rgba_unmultiplied(170, 190, 230, al));
    }
    if let Some(l) = &h.intro_line {
        shadowed(egui::pos2(r.center().x, r.bottom() - 70.0), egui::Align2::CENTER_BOTTOM, l, 20.0, egui::Color32::from_rgb(200, 215, 240));
    }
    if let Some(c) = &h.caption {
        shadowed(egui::pos2(r.center().x, r.bottom() - 48.0), egui::Align2::CENTER_BOTTOM, c, 22.0, egui::Color32::from_rgb(235, 235, 245));
    }
    if let Some(t) = &h.hint {
        shadowed(egui::pos2(r.center().x, r.bottom() - 18.0), egui::Align2::CENTER_BOTTOM, t, 16.0, egui::Color32::from_rgb(255, 210, 150));
    }
    let s = format!("Night {}   Echoes {}/5", h.night + 1, h.echoes);
    shadowed(egui::pos2(r.left() + 18.0, r.top() + 14.0), egui::Align2::LEFT_TOP, &s, 15.0, egui::Color32::from_rgb(170, 190, 225));
    let _ = h.fade;
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let (w, h) = (1280, 720);
    App::run("Moonlit War", w, h, Moonlit::new())
}
