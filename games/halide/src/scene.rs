//! Draws the world from the player's eyes into the small offscreen target.

use std::collections::HashMap;

use anyhow::Result;
use dust_engine::glam::{Mat4, Quat, Vec2, Vec3};
use dust_engine::glow;
use dust_engine::mesh::GpuMesh;

use crate::gfx::{Frame, Gfx, Target};
use crate::models::Model;
use crate::sim::creatures::{Creature, St};
use crate::sim::{env, Sim};
use crate::species::{Kind, Zone};
use crate::world::{SpotKind, SEA_Y, WATER_Y};

pub struct Scene {
    pub gfx: Gfx,
    pub target: Target,
    chunks: HashMap<(usize, usize, usize), GpuMesh>,
    boardwalk: GpuMesh,
}

fn hash(i: f32) -> f32 {
    ((i * 12.9898).sin() * 43758.5).fract().abs()
}

fn m(pos: Vec3, yaw: f32, scale: Vec3) -> Mat4 {
    Mat4::from_scale_rotation_translation(scale, Quat::from_rotation_y(yaw), pos)
}

impl Scene {
    pub fn new(gl: &glow::Context, sim: &Sim, w: i32, h: i32) -> Result<Self> {
        let gfx = Gfx::new(gl)?;
        let target = Target::new(gl, w, h)?;
        let mut chunks = HashMap::new();
        let c = &sim.world.chunks;
        for cz in 0..c.chunks_z {
            for cx in 0..c.chunks_x {
                for lod in 0..=c.max_lod() {
                    chunks.insert((cx, cz, lod), gfx.upload(gl, &sim.world.chunk_mesh(cx, cz, lod))?);
                }
            }
        }
        let boardwalk = gfx.upload(gl, &sim.world.boardwalk_mesh())?;
        Ok(Self { gfx, target, chunks, boardwalk })
    }

    pub fn resize(&mut self, gl: &glow::Context, w: i32, h: i32) -> Result<()> {
        if self.target.w != w || self.target.h != h {
            unsafe { self.target.destroy(gl) };
            self.target = Target::new(gl, w, h)?;
        }
        Ok(())
    }

    fn camera(sim: &Sim) -> (Vec3, Vec3) {
        let raised = sim.cam.raise_t > 0.3;
        let dir = if raised { sim.look_dir() } else { sim.look_dir_plain() };
        let mut eye = sim.eye_pos();
        if !raised && sim.player.speed > 0.4 {
            eye.y += (sim.player.bob).sin() * 0.035;
        }
        (eye, dir)
    }

    fn lights(sim: &Sim, eye: Vec3, dir: Vec3) -> Vec<(Vec3, f32, [f32; 3])> {
        let mut l = Vec::new();
        if sim.cam.flash_age < 0.14 {
            let k = 1.0 - sim.cam.flash_age / 0.14;
            l.push((eye + dir * 0.3, 30.0, [3.0 * k, 2.8 * k, 2.2 * k]));
        }
        if sim.cam.lantern {
            let fl = 0.92 + 0.08 * (sim.time * 9.0).sin();
            l.push((eye + dir * 0.6 + Vec3::new(0.0, -0.3, 0.0), 13.0, [1.3 * fl, 0.85 * fl, 0.42 * fl]));
        }
        // Creature glows.
        for c in sim.creatures.iter().filter(|c| c.present && c.alpha > 0.3) {
            let (col, r) = match c.kind {
                Kind::Fawn => ([0.9, 0.55, 0.2], 7.0),
                Kind::Stilts => ([0.9, 0.6, 0.25], 8.0),
                Kind::Moths => ([0.3, 0.9, 0.85], 9.0),
                Kind::Frogs if c.a > 0.3 => ([0.3, 0.9, 0.7], 5.0 * c.a),
                Kind::Stag => ([0.8, 0.9, 0.85], 10.0),
                Kind::Elder => ([0.8, 0.95, 0.9], 30.0),
                _ => continue,
            };
            if (c.pos - eye).length() < 60.0 {
                l.push((c.pos + Vec3::new(0.0, 1.5, 0.0), r, col));
            }
        }
        // The nearest lamp posts and the hut windows.
        let mut near: Vec<&Vec3> = sim.world.lamps.iter().filter(|p| p.distance(eye) < 70.0).collect();
        near.sort_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye)));
        for p in near.into_iter().take(3) {
            l.push((*p, 12.0, [1.1, 0.78, 0.4]));
        }
        l.truncate(8);
        l
    }

    pub fn render(&mut self, gl: &glow::Context, sim: &Sim) {
        use dust_engine::glow::HasContext;
        let (eye, dir) = Self::camera(sim);
        let sky = env::sky(sim.hour);
        let fog_end = sim.fog_end();
        let aspect = self.target.w as f32 / self.target.h as f32;
        let fov = sim.fov().to_radians();
        let ground = sim.world.terrain_y(eye.x, eye.z);
        let frame = Frame {
            view: Mat4::look_at_rh(eye, eye + dir, Vec3::Y),
            proj: Mat4::perspective_rh_gl(fov, aspect, 0.2, 420.0),
            time: sim.time,
            sun_dir: sky.sun_dir,
            sun_color: sky.sun_color,
            ambient: sky.ambient,
            fog_color: sky.fog,
            horizon: sky.horizon,
            zenith: sky.zenith,
            stars: sky.stars,
            fog_start: 1.5,
            fog_end,
            snap: [self.target.w as f32, self.target.h as f32],
            fog_floor: ground.max(WATER_Y) + 1.0,
            ground_fog: 0.35 + 0.5 * sim.fog,
            lights: Self::lights(sim, eye, dir),
        };
        self.target.bind(gl);
        unsafe {
            gl.clear_color(sky.fog[0], sky.fog[1], sky.fog[2], 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            gl.enable(glow::DEPTH_TEST);
        }
        let g = &self.gfx;
        g.draw_sky(gl, &frame);
        g.begin_meshes(gl, &frame);
        let white = [1.0, 1.0, 1.0, 1.0];
        g.set_vertex_colors(gl, 1.0);
        let cull_cos = ((fov * 0.5 * aspect.max(1.0)).min(1.4) + 0.35).cos();

        // Terrain.
        let ident = Mat4::IDENTITY;
        let w = &sim.world;
        let far = fog_end + 40.0;
        for cz in 0..w.chunks.chunks_z {
            for cx in 0..w.chunks.chunks_x {
                let c = w.chunks.chunk_center(&w.map, cx, cz);
                let to = Vec3::new(c.x - eye.x, 0.0, c.y - eye.z);
                let d = to.length();
                if d > far + 30.0 {
                    continue;
                }
                if d > 45.0 && to.normalize().dot(Vec3::new(dir.x, 0.0, dir.z).normalize_or_zero()) < cull_cos - 0.4 {
                    continue;
                }
                let lod = w.chunks.lod_for(&w.map, cx, cz, eye).min(w.chunks.max_lod());
                if let Some(mesh) = self.chunks.get(&(cx, cz, lod)) {
                    g.draw(gl, mesh, &ident, white, 0.0);
                }
            }
        }
        g.draw(gl, &self.boardwalk, &ident, white, 0.0);

        // Anything with a body in the world.
        let raised = sim.cam.raise_t > 0.5;
        let hide_boulder: Vec<Vec3> = if raised { sim.creatures.iter().filter(|c| c.kind == Kind::Mossback && c.present && c.alpha > 0.3).map(|c| c.home).collect() } else { Vec::new() };
        let mut sway_on = false;
        for it in &w.items {
            let to = it.pos - eye;
            let d = to.length();
            if d > fog_end + 14.0 {
                continue;
            }
            if d > 9.0 && to.dot(dir) / d < cull_cos {
                continue;
            }
            if it.model == Model::Boulder && hide_boulder.iter().any(|h| h.distance(it.pos) < 0.5) {
                continue;
            }
            if it.sway != sway_on {
                sway_on = it.sway;
                g.set_sway(gl, if sway_on { sim.time } else { 0.0 });
            }
            let mat = m(it.pos, it.yaw, Vec3::splat(it.scale));
            g.draw(gl, &g.models[it.model.index()], &mat, [it.tint[0], it.tint[1], it.tint[2], 1.0], it.emissive);
        }
        g.set_sway(gl, 0.0);
        // The lamps burn.
        for p in &w.lamps {
            if p.distance(eye) < fog_end + 8.0 {
                let fl = 0.9 + 0.1 * (sim.time * 7.0 + p.x).sin();
                g.draw(gl, &g.models[Model::LampGlass.index()], &m(*p - Vec3::new(0.0, 2.7, 0.0), 0.0, Vec3::ONE), white, 1.4 * fl);
            }
        }
        // The pit fire at the hut.
        {
            let f = crate::world::FIREPIT;
            let fy = w.terrain_y(f.x, f.z);
            let fl = 0.85 + 0.15 * (sim.time * 11.0).sin();
            g.draw(gl, &g.prims.sphere, &m(Vec3::new(f.x, fy + 0.45, f.z), 0.0, Vec3::new(0.42, 0.6 * fl, 0.42)), [1.0, 0.62, 0.2, 1.0], 1.6);
            g.draw(gl, &g.prims.sphere, &m(Vec3::new(f.x, fy + 0.32, f.z), 0.0, Vec3::new(0.25, 0.4, 0.25)), [1.0, 0.9, 0.5, 1.0], 2.0);
        }

        // Pickups glint so they can be found.
        g.set_vertex_colors(gl, 0.0);
        for s in &w.spots {
            let (col, show) = match s.kind {
                SpotKind::Tape(i) => ([1.0, 0.75, 0.35, 1.0], !sim.spot_taken(s.kind) && (i < 6 || sim.day >= 7)),
                SpotKind::Film(_) => ([1.0, 0.95, 0.75, 1.0], !sim.spot_taken(s.kind)),
                SpotKind::Bulbs(_) => ([1.0, 0.85, 0.4, 1.0], !sim.spot_taken(s.kind)),
                SpotKind::Trap(_) => ([1.0, 0.35, 0.25, 1.0], !sim.spot_taken(s.kind)),
                _ => ([0.0; 4], false),
            };
            if show && s.pos.distance(eye) < 38.0 {
                let bob = (sim.time * 2.0 + s.pos.x).sin() * 0.08;
                let mat = Mat4::from_scale_rotation_translation(Vec3::splat(0.09), Quat::from_rotation_y(sim.time * 1.5) * Quat::from_rotation_x(0.8), s.pos + Vec3::new(0.0, 0.9 + bob, 0.0));
                g.draw(gl, &g.prims.cube, &mat, col, 2.0);
            }
        }

        // Water and cloud.
        g.set_blend(gl, true);
        g.set_vertex_colors(gl, 0.0);
        g.set_cull(gl, false);
        {
            let (mx, mz, _) = Zone::Mere.centre();
            g.draw(gl, &g.prims.cylinder, &m(Vec3::new(mx, WATER_Y, mz), 0.0, Vec3::new(150.0, 0.2, 150.0)), [0.2, 0.3, 0.32, 0.9], 0.35);
            let (rx, rz, _) = Zone::Ridge.centre();
            let drift = (sim.time * 0.05).sin() * 3.0;
            g.draw(gl, &g.prims.cylinder, &m(Vec3::new(rx + 8.0, SEA_Y, rz + 8.0), 0.0, Vec3::new(120.0, 0.3, 120.0)), [0.78, 0.82, 0.82, 0.94], 0.55);
            g.draw(gl, &g.prims.cylinder, &m(Vec3::new(rx + 8.0 + drift, SEA_Y + 0.5, rz + 8.0), 0.8, Vec3::new(108.0, 0.2, 108.0)), [0.86, 0.9, 0.9, 0.55], 0.6);
        }
        // The fog will not let you into places the story has not opened.
        for z in Zone::ALL {
            if z.open_day() > sim.day {
                let (cx, cz, r) = z.centre();
                if Vec2::new(eye.x - cx, eye.z - cz).length() < r + 80.0 {
                    let k = 2.0 * (r + 0.5);
                    g.draw(gl, &g.prims.cylinder, &m(Vec3::new(cx, 10.0, cz), 0.0, Vec3::new(k, 70.0, k)), [sky.fog[0], sky.fog[1], sky.fog[2], 0.97], 0.9);
                }
            }
        }
        g.set_cull(gl, true);
        g.set_vertex_colors(gl, 1.0);

        // Creatures (ghostly blending when they fade), people.
        for c in &sim.creatures {
            if c.present || c.alpha > 0.02 {
                self.draw_creature(gl, sim, c, eye);
            }
        }
        for n in &sim.npcs {
            if n.pos.distance(eye) < fog_end + 10.0 {
                g.draw(gl, &g.models[n.who.index()], &m(n.pos, n.yaw, Vec3::ONE), white, 0.0);
            }
        }
        if sim.watcher.active && sim.watcher.alpha > 0.02 {
            g.set_blend(gl, true);
            g.draw(gl, &g.models[Model::Watcher.index()], &m(sim.watcher.pos, (eye.x - sim.watcher.pos.x).atan2(eye.z - sim.watcher.pos.z), Vec3::ONE), [0.6, 0.65, 0.7, sim.watcher.alpha], 0.15);
            g.set_blend(gl, false);
        }

        // Dust turning in the air.
        g.set_vertex_colors(gl, 0.0);
        for i in 0..36 {
            let f = i as f32;
            let base = Vec3::new(hash(f) * 20.0 - 10.0, hash(f + 70.0) * 5.0 - 1.0, hash(f + 140.0) * 20.0 - 10.0);
            let drift = Vec3::new((sim.time * 0.12 + f).sin() * 0.6, (sim.time * 0.2 + f * 2.0).sin() * 0.3, (sim.time * 0.1 + f * 3.0).cos() * 0.6);
            let snap = (eye * 0.1).floor() * 10.0;
            let p = snap + Vec3::new(0.0, 1.0, 0.0) + base + drift;
            let p = Vec3::new(eye.x + wrap(p.x - eye.x, 10.0), eye.y + wrap(p.y - eye.y, 3.0), eye.z + wrap(p.z - eye.z, 10.0));
            g.draw(gl, &g.prims.cube, &m(p, f, Vec3::splat(0.035)), [0.95, 0.95, 0.85, 1.0], 1.0);
        }
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
    }

    fn draw_creature(&self, gl: &glow::Context, sim: &Sim, c: &Creature, eye: Vec3) {
        let g = &self.gfx;
        let raise = sim.cam.raise_t;
        let mut a = c.alpha;
        let lens_only = c.kind.info().lens_only;
        if lens_only {
            a *= ((raise - 0.5) * 3.0).clamp(0.0, 1.0);
        }
        if a < 0.03 || (c.pos - eye).length() > sim.fog_end() + 10.0 {
            return;
        }
        g.set_vertex_colors(gl, 1.0);
        g.set_blend(gl, a < 0.97);
        let col = [1.0, 1.0, 1.0, a];
        let mut draw = |model: Model, pos: Vec3, yaw: f32, scale: Vec3, emissive: f32| {
            g.draw(gl, &g.models[model.index()], &m(pos, yaw, scale), col, emissive);
        };
        match c.kind {
            Kind::Hare => {
                let model = if c.st == St::Flee { Model::HareRun } else { Model::Hare };
                let tilt = if c.st == St::Idle { 0.45 } else { 0.0 };
                let mat = Mat4::from_scale_rotation_translation(Vec3::ONE, Quat::from_rotation_y(c.yaw) * Quat::from_rotation_x(tilt), c.pos + Vec3::Y * (if c.st == St::Flee { (c.t * 14.0).sin().abs() * 0.3 } else { 0.0 }));
                g.draw(gl, &g.models[model.index()], &mat, col, 0.0);
            }
            Kind::Moths => {
                g.set_vertex_colors(gl, 0.0);
                let tight = c.b;
                for i in 0..18 {
                    let f = i as f32;
                    let t = sim.time * (0.6 + hash(f) * 0.6) + f;
                    let r = (2.4 - 1.7 * tight) * (0.4 + hash(f + 3.0) * 0.8);
                    let ang = t + tight * (f * 0.6 + sim.time * 2.0);
                    let p = c.pos + Vec3::new(ang.cos() * r, (t * 0.7).sin() * 0.9 + tight * (f - 9.0) * 0.1, ang.sin() * r);
                    g.draw(gl, &g.prims.cube, &m(p, t, Vec3::splat(0.07)), [0.5, 1.0, 0.9, a], 2.2);
                }
            }
            Kind::Mossback => {
                draw(Model::MossbackBody, c.pos, c.yaw, Vec3::ONE, 0.0);
                let pitch = -c.a * 0.7;
                let mat = Mat4::from_translation(c.pos + Quat::from_rotation_y(c.yaw) * Vec3::new(0.0, 1.0, 1.3)) * Mat4::from_rotation_y(c.yaw) * Mat4::from_rotation_x(pitch + 0.3);
                g.draw(gl, &g.models[Model::MossbackHead.index()], &mat, col, 0.0);
            }
            Kind::Heron => {
                let model = match c.st {
                    St::Fly => Model::HeronFly,
                    St::Call => Model::HeronUp,
                    _ => Model::HeronBow,
                };
                draw(model, c.pos, c.yaw, Vec3::ONE, 0.0);
            }
            Kind::Frogs => {
                draw(Model::Frog, c.pos, c.yaw, Vec3::splat(1.4), 0.0);
                if c.a > 0.05 {
                    g.set_vertex_colors(gl, 0.0);
                    g.draw(gl, &g.prims.sphere, &m(c.pos + Vec3::Y * 0.25, 0.0, Vec3::splat(0.2 + 0.14 * c.a)), [0.5, 1.0, 0.8, a * c.a], 2.4);
                }
            }
            Kind::Stilts => {
                let sway = (sim.time * 1.1 + c.id as f32).sin() * 0.03;
                let mat = Mat4::from_scale_rotation_translation(Vec3::splat(1.0), Quat::from_rotation_y(c.yaw) * Quat::from_rotation_z(sway), c.pos);
                g.draw(gl, &g.models[Model::Stilts.index()], &mat, col, 0.0);
                g.set_vertex_colors(gl, 0.0);
                let fl = 0.8 + 0.2 * (sim.time * 8.0).sin();
                g.draw(gl, &g.prims.sphere, &m(c.pos + Vec3::new(0.0, 3.5, 0.0), 0.0, Vec3::new(0.1, 0.18 * fl, 0.1)), [1.0, 0.75, 0.3, a], 2.5);
            }
            Kind::Fawn => {
                let s = if c.st == St::Sit { Vec3::new(1.0, 0.78, 1.0) } else { Vec3::ONE };
                draw(Model::Fawn, c.pos, c.yaw, s, 0.0);
                g.set_vertex_colors(gl, 0.0);
                let fl = 0.85 + 0.15 * (sim.time * 6.0).sin();
                g.draw(gl, &g.prims.sphere, &m(c.pos + Quat::from_rotation_y(c.yaw) * Vec3::new(0.0, 0.62, 0.22), 0.0, Vec3::splat(0.11 * fl)), [1.0, 0.7, 0.3, a], 2.6);
            }
            Kind::Owl => {
                let model = if c.st == St::Fly { Model::OwlFly } else { Model::Owl };
                draw(model, c.pos, c.yaw, Vec3::splat(1.3), 0.35);
            }
            Kind::Lynx => {
                if c.st == St::Idle {
                    g.set_vertex_colors(gl, 0.0);
                    if sim.hour > 16.5 || sim.fog > 0.6 {
                        let rot = Quat::from_rotation_y(c.yaw);
                        for s in [-1.0f32, 1.0] {
                            g.draw(gl, &g.prims.sphere, &m(c.pos + rot * Vec3::new(s * 0.07, 0.15, 0.45), 0.0, Vec3::new(0.035, 0.025, 0.02)), [1.0, 0.75, 0.2, a], 3.0);
                        }
                    }
                } else {
                    draw(Model::Lynx, Vec3::new(c.pos.x, c.pos.y - 0.7, c.pos.z), c.yaw, Vec3::splat(1.1), if c.st == St::Stunned { 0.7 } else { 0.0 });
                    g.set_vertex_colors(gl, 0.0);
                    let rot = Quat::from_rotation_y(c.yaw);
                    for s in [-1.0f32, 1.0] {
                        g.draw(gl, &g.prims.sphere, &m(c.pos + rot * Vec3::new(s * 0.07, -0.12, 0.62), 0.0, Vec3::new(0.04, 0.03, 0.02)), [1.0, 0.8, 0.3, a], 3.0);
                    }
                }
            }
            Kind::Wolves => {
                draw(Model::Wolf, c.pos, c.yaw, Vec3::splat(1.0), 0.15);
            }
            Kind::Whale => {
                draw(Model::Whale, c.pos, c.yaw, Vec3::splat(1.2), 0.1);
            }
            Kind::Stag => {
                draw(Model::Stag, c.pos, c.yaw, Vec3::ONE, 0.0);
                g.set_vertex_colors(gl, 0.0);
                g.draw(gl, &g.models[Model::StagGlow.index()], &m(c.pos, c.yaw, Vec3::ONE), [0.9, 0.95, 0.92, a * 0.6], 1.4);
            }
            Kind::Elder => {
                let s = Vec3::splat(2.3);
                draw(Model::Stag, c.pos, c.yaw, s, 0.1);
                draw(Model::ElderCrown, c.pos, c.yaw, s, 0.2);
                g.set_vertex_colors(gl, 0.0);
                g.draw(gl, &g.models[Model::StagGlow.index()], &m(c.pos, c.yaw, s), [0.9, 0.97, 0.94, a * 0.75], 1.6);
            }
        }
        g.set_blend(gl, false);
        g.set_vertex_colors(gl, 1.0);
    }
}

fn wrap(v: f32, half: f32) -> f32 {
    (v + half).rem_euclid(2.0 * half) - half
}
