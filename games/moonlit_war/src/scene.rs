//! Draws the world described by [`Sim`]. Holds GPU resources only; every
//! decision about what exists or where lives in the simulation.

use std::collections::HashMap;

use anyhow::Result;
use dust_engine::follow::heading_of;
use dust_engine::glam::{Mat4, Quat, Vec3};
use dust_engine::glow;
use dust_engine::lod::select_level_hysteresis;
use dust_engine::mesh::GpuMesh;

use crate::gfx::{Frame, Gfx};
use crate::sim::{Phase, Sim, ECHO_LEN};
use crate::models::Model;
use crate::world::{part, rot_z, Part, Shape, SWORD};

pub const FAR: f32 = 1200.0;
pub const MOON_RADIUS: f32 = 0.15;

#[derive(Clone, Copy, Debug)]
pub struct Cam {
    pub eye: Vec3,
    pub target: Vec3,
    pub fov: f32,
}

/// Direction of the giant moon in the sky.
pub fn moon_sky_dir() -> Vec3 {
    Vec3::new(0.22, 0.30, -0.93).normalize()
}
/// Direction used for lighting (higher than the sky moon so the ground reads).
pub fn moon_light_dir() -> Vec3 {
    Vec3::new(0.25, 0.72, -0.55).normalize()
}

pub struct Scene {
    pub gfx: Gfx,
    chunk_meshes: HashMap<(usize, usize, usize), GpuMesh>,
    chunk_lod: HashMap<(usize, usize), usize>,
    motes: Vec<Vec3>,
    region: usize,
    /// Campfire flicker and fog colour, supplied each frame by the scripts.
    pub mood: crate::scripting::Mood,
}

/// Which echo scene is on screen and how far into it (the ending replays the last one).
pub fn echo_clock(sim: &Sim) -> Option<(usize, f32)> {
    if let Some(e) = sim.echo {
        Some((e.index, e.t))
    } else if sim.phase == Phase::Ending {
        Some((2, (sim.phase_t * 1.4).min(ECHO_LEN - 3.0)))
    } else {
        None
    }
}

fn hash(i: f32) -> f32 {
    ((i * 12.9898).sin() * 43758.5).fract().abs()
}

pub fn draw_parts(gl: &glow::Context, g: &Gfx, base: &Mat4, parts: &[Part], alpha: f32, emissive_boost: f32) {
    draw_parts_vc(gl, g, base, parts, alpha, emissive_boost, 1.0)
}

/// `vc` scales how much baked vertex colour sculpted models keep (ghosts use 0).
pub fn draw_parts_vc(gl: &glow::Context, g: &Gfx, base: &Mat4, parts: &[Part], alpha: f32, emissive_boost: f32, vc: f32) {
    for p in parts {
        let (mesh, k) = match p.shape {
            Shape::Cube => (&g.prims.cube, 0.0),
            Shape::Sphere => (&g.prims.sphere, 0.0),
            Shape::Cylinder => (&g.prims.cylinder, 0.0),
            Shape::Cone => (&g.prims.cone, 0.0),
            Shape::Model(m) => (&g.models[m.index()], vc),
        };
        g.set_vertex_colors(gl, k);
        let mut c = p.color;
        c[3] *= alpha;
        g.draw(gl, mesh, &(*base * p.local), c, p.emissive + emissive_boost);
    }
    g.set_vertex_colors(gl, 0.0);
}

impl Scene {
    pub fn new(gl: &glow::Context) -> Result<Self> {
        let motes = (0..90)
            .map(|i| {
                let f = i as f32;
                Vec3::new(hash(f) * 90.0 - 45.0, hash(f + 400.0) * 5.0 + 0.5, hash(f + 800.0) * 90.0 - 45.0)
            })
            .collect();
        Ok(Self { gfx: Gfx::new(gl)?, chunk_meshes: HashMap::new(), chunk_lod: HashMap::new(), motes, region: 0, mood: crate::scripting::fallback(0.0, 0, 0.0, ECHO_LEN, [0.032, 0.048, 0.092]) })
    }

    /// Streams terrain chunk meshes in for the LOD each chunk currently wants.
    fn ensure_terrain(&mut self, gl: &glow::Context, sim: &Sim, eye: Vec3) {
        let w = &sim.world;
        let c = &w.chunks;
        let mut want = Vec::new();
        for cz in 0..c.chunks_z {
            for cx in 0..c.chunks_x {
                let center = c.chunk_center(&w.map, cx, cz);
                let dist = ((center.x - eye.x).powi(2) + (center.y - eye.z).powi(2)).sqrt();
                if dist > FAR {
                    continue;
                }
                let lod = match self.chunk_lod.get(&(cx, cz)) {
                    Some(&cur) => select_level_hysteresis(dist, &c.lod_distances, cur, 12.0),
                    None => c.lod_for(&w.map, cx, cz, eye),
                };
                want.push(((cx, cz), lod));
            }
        }
        for ((cx, cz), lod) in want {
            self.chunk_lod.insert((cx, cz), lod);
            self.chunk_meshes.entry((cx, cz, lod)).or_insert_with(|| {
                let data = w.chunks.build_chunk(&w.map, cx, cz, lod);
                GpuMesh::upload(gl, &data).expect("terrain chunk upload")
            });
        }
    }

    pub fn lights(&self, sim: &Sim) -> Vec<(Vec3, f32, [f32; 3])> {
        let fl = self.mood.flicker;
        let f = sim.fire_pos();
        let mut l = vec![(f + Vec3::new(0.0, 1.8, 0.0), 30.0, [1.25 * fl, 0.62 * fl, 0.24 * fl])];
        for c in &sim.party {
            if let Some(p) = c.light() {
                let k = self.mood.lantern;
                l.push((p, 18.0, [0.95 * k, 0.62 * k, 0.3 * k]));
            }
        }
        // Lit rune plates glow.
        for v in &sim.world.vaults {
            for k in 0..2 {
                if v.hold[k] > 0.0 && v.open < 1.0 {
                    l.push((v.plates[k] + Vec3::new(0.0, 1.2, 0.0), 12.0, [0.35, 0.55, 1.0]));
                }
            }
        }
        // The Wizard's lantern when a player (or the leader's body) carries it.
        if sim.kind_of(0) == crate::party::Kind::Wizard {
            let k = self.mood.lantern;
            l.push((sim.player.pos + Quat::from_rotation_y(sim.player.yaw) * crate::cast::WIZARD_LANTERN, 18.0, [0.95 * k, 0.62 * k, 0.3 * k]));
        }
        // Pilgrim lantern on the Riverblade steps.
        l.push((SWORD + Vec3::new(104.0, 2.4, -13.0), 14.0, [0.9, 0.55, 0.25]));
        if let Some((index, _)) = echo_clock(sim) {
            let a = self.mood.echo_alpha;
            let site = sim.world.echoes[index.min(sim.world.echoes.len() - 1)].pos;
            l.push((site + Vec3::new(0.0, 12.0, 0.0), 70.0, [0.3 * a, 0.55 * a, 1.0 * a]));
        }
        if let (true, Some(sp)) = (sim.span_anim > 0.01, sim.world.spans.first()) {
            let k = sp.ledge + Vec3::new(0.0, 6.0, 0.0) + (sp.slabs.last().map(|s| (s.min + s.max) * 0.5).unwrap_or(sp.ledge) - sp.ledge) * 0.5;
            let a = sim.span_anim;
            l.push((k, 26.0, [sp.color[0] * a, sp.color[1] * a * 0.9, sp.color[2] * a * 0.8]));
        }
        // The nearest few street lamps and braziers, so warm pools sit on the ground.
        let p = sim.player.pos;
        let mut near: Vec<&crate::world::Lamp> = sim.world.lamps.iter().filter(|m| m.pos.distance(p) < 80.0 + m.radius).collect();
        near.sort_by(|a, b| (a.pos.distance(p) - a.radius).total_cmp(&(b.pos.distance(p) - b.radius)));
        for m in near.into_iter().take(12usize.saturating_sub(l.len() + 1).min(5)) {
            let k = 0.92 + 0.08 * (sim.time * 3.1 + m.pos.x).sin();
            l.push((m.pos, m.radius, [m.color[0] * k, m.color[1] * k, m.color[2] * k]));
        }
        // The lantern flare.
        if sim.flare_t > 0.0 {
            l.truncate(11);
            l.push((sim.flare_at + Vec3::new(0.0, 2.5, 0.0), sim.flare_r, [0.95 * sim.flare_t, 0.82 * sim.flare_t, 0.55 * sim.flare_t]));
        }
        // The gate's pale doorway.
        if sim.gate_open {
            l.push((sim.world.gate + Vec3::new(0.0, 6.0, 4.0), 40.0, [0.4, 0.6, 0.9]));
        }
        l
    }

    pub fn frame(&self, sim: &Sim, cam: &Cam, internal: (f32, f32), aspect: f32) -> Frame {
        Frame {
            view: Mat4::look_at_rh(cam.eye, cam.target, Vec3::Y),
            proj: Mat4::perspective_rh_gl(cam.fov.to_radians(), aspect, 0.3, FAR),
            eye: cam.eye,
            time: sim.time,
            moon_dir: moon_sky_dir(),
            light_dir: moon_light_dir(),
            fog_color: self.mood.fog,
            fog_start: 18.0,
            fog_end: 430.0,
            snap: [internal.0, internal.1],
            moon_phase: (sim.night as f32 * 0.1).min(0.5),
            moon_tint: (sim.night as f32 * 0.14).min(0.7),
            fog_floor: crate::regions::height_fog(sim.world.region).base_y,
            ground_fog: crate::regions::height_fog(sim.world.region).density,
            lights: self.lights(sim),
        }
    }

    /// Draws everything into the currently bound scene target.
    pub fn render(&mut self, gl: &glow::Context, sim: &Sim, cam: &Cam, internal: (f32, f32), aspect: f32, anim_time: f32) {
        if self.region != sim.world.region {
            self.region = sim.world.region;
            self.chunk_meshes.clear();
            self.chunk_lod.clear();
        }
        let frame = self.frame(sim, cam, internal, aspect);
        let eye = cam.eye;
        self.ensure_terrain(gl, sim, eye);
        use glow::HasContext;
        unsafe {
            gl.clear_color(0.02, 0.03, 0.06, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }
        let g = &self.gfx;
        g.draw_sky(gl, &frame, MOON_RADIUS, [0.12, 0.2, 0.34], [0.012, 0.02, 0.05]);
        g.begin_meshes(gl, &frame);
        let w = &sim.world;

        // Terrain chunks within sight.
        g.set_terrain(gl, true);
        g.set_fog_cap(gl, 1.0);
        let ident = Mat4::IDENTITY;
        let flat_fwd = Vec3::new(cam.target.x - eye.x, 0.0, cam.target.z - eye.z).normalize_or_zero();
        for (&(cx, cz), &lod) in &self.chunk_lod {
            let c = w.chunks.chunk_center(&w.map, cx, cz);
            let to = Vec3::new(c.x - eye.x, 0.0, c.y - eye.z);
            if to.length() > 70.0 && to.normalize().dot(flat_fwd) < -0.35 {
                continue;
            }
            if let Some(m) = self.chunk_meshes.get(&(cx, cz, lod)) {
                g.draw(gl, m, &ident, [1.0, 1.0, 1.0, 1.0], 0.0);
            }
        }
        g.set_terrain(gl, false);

        // Static dressing.
        for prop in &w.props {
            if prop.pos.distance(eye) > prop.cull + 60.0 {
                continue;
            }
            draw_parts(gl, g, &Mat4::from_translation(prop.pos), &prop.parts, 1.0, 0.0);
        }

        // Lantern path slabs rising out of the dark, one by one.
        if let Some(sp) = w.spans.first() {
            let n = sp.slabs.len();
            for k in 0..sim.slabs_visible() {
                let (top, mut size) = sp.slab(k);
                // A hair of gap on the travel axis so the planks read as separate steps.
                if size.x < size.z { size.x *= 0.9 } else { size.z *= 0.9 }
                let grow = ((sim.span_anim * n as f32) - k as f32).clamp(0.0, 1.0);
                let rise = (1.0 - grow) * 2.5;
                let m = Mat4::from_translation(top - Vec3::new(0.0, rise, 0.0)) * Mat4::from_scale(size);
                let c = sp.color;
                g.draw(gl, &g.prims.cube, &m, [c[0] * 0.4, c[1] * 0.4, c[2] * 0.36, 1.0], 0.22 * grow + 0.1);
                // A glowing frame rather than a glowing plate, so each step reads on its own.
                let t = 0.16;
                let y = top + Vec3::new(0.0, 0.2 - rise, 0.0);
                for (off, sc) in [
                    (Vec3::new(size.x * 0.5 - t * 0.5, 0.0, 0.0), Vec3::new(t, 0.06, size.z)),
                    (Vec3::new(-size.x * 0.5 + t * 0.5, 0.0, 0.0), Vec3::new(t, 0.06, size.z)),
                    (Vec3::new(0.0, 0.0, size.z * 0.5 - t * 0.5), Vec3::new(size.x, 0.06, t)),
                    (Vec3::new(0.0, 0.0, -size.z * 0.5 + t * 0.5), Vec3::new(size.x, 0.06, t)),
                ] {
                    let rim = Mat4::from_translation(y + off) * Mat4::from_scale(sc);
                    g.draw(gl, &g.prims.cube, &rim, [c[0], c[1], c[2], 1.0], 1.6 * grow);
                }
            }
        }

        // Far landmarks: always visible, pulled inside the far plane.
        let drift = Quat::from_rotation_y(sim.night as f32 * 0.02);
        for fl in &w.far {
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

        self.draw_pools(gl, sim, eye);
        self.draw_fire(gl, sim);
        self.draw_vaults(gl, sim, anim_time);
        self.draw_song_plates(gl, sim, anim_time);
        self.draw_actors(gl, sim, anim_time);
        self.draw_watchers(gl, sim, eye);
        self.draw_siege(gl, sim, anim_time);
        self.draw_motes(gl, sim);
        self.draw_drift(gl, sim);
        self.draw_echo(gl, sim);
    }

    fn draw_fire(&self, gl: &glow::Context, sim: &Sim) {
        let g = &self.gfx;
        let fl = self.mood.flicker;
        let fire_pos = sim.fire_pos();
        let flame = [
            part(Shape::Cone, Vec3::new(0.0, 0.9, 0.0), Quat::IDENTITY, Vec3::new(1.5 * fl, 2.2 * fl, 1.5 * fl), [1.0, 0.45, 0.12], 1.6),
            part(Shape::Cone, Vec3::new(0.15, 0.7, 0.1), Quat::from_rotation_y(sim.time), Vec3::new(0.9, 1.5 * (2.0 - fl), 0.9), [1.0, 0.8, 0.35], 2.4),
            part(Shape::Cylinder, Vec3::new(0.0, 0.2, 0.0), Quat::from_rotation_z(1.2), Vec3::new(0.35, 2.0, 0.35), [0.12, 0.07, 0.05], 0.0),
        ];
        draw_parts(gl, g, &Mat4::from_translation(fire_pos), &flame, 1.0, 0.0);
        // Embers lifting off the flames and winking out.
        for i in 0..28 {
            let f = i as f32;
            let life = (sim.time * (0.22 + hash(f) * 0.18) + hash(f + 50.0)).fract();
            let ang = hash(f + 9.0) * std::f32::consts::TAU + sim.time * 0.4;
            let r = 0.3 + life * 1.1 * hash(f + 3.0);
            let pos = fire_pos + Vec3::new(ang.cos() * r + (sim.time * 1.3 + f).sin() * 0.25 * life, 1.0 + life * 5.5, ang.sin() * r);
            let s = 0.05 * (1.0 - life);
            let m = Mat4::from_translation(pos) * Mat4::from_scale(Vec3::splat(s));
            g.draw(gl, &g.prims.cube, &m, [1.0, 0.45 + 0.25 * (1.0 - life), 0.15, 1.0], 1.4);
        }
    }

    /// Soft pools of lamplight laid on the ground, so the dark has warm islands in it.
    fn draw_pools(&self, gl: &glow::Context, sim: &Sim, eye: Vec3) {
        let g = &self.gfx;
        g.set_blend(gl, true);
        g.set_fog_cap(gl, 0.6);
        for m in &sim.world.lamps {
            if !m.pool || m.pos.distance(eye) > 190.0 {
                continue;
            }
            let y = sim.world.map.height_at(m.pos.x, m.pos.z).max(m.floor) + 0.06;
            let k = 0.9 + 0.1 * (sim.time * 2.3 + m.pos.z).sin();
            for (r, a) in [(m.radius * 0.42, 0.05), (m.radius * 0.28, 0.07), (m.radius * 0.15, 0.09)] {
                let t = Mat4::from_translation(Vec3::new(m.pos.x, y, m.pos.z)) * Mat4::from_scale(Vec3::new(r, 0.02, r));
                g.draw(gl, &g.prims.cylinder, &t, [m.color[0], m.color[1], m.color[2], a * k], 0.5);
            }
        }
        g.set_blend(gl, false);
        g.set_fog_cap(gl, 1.0);
    }

    fn blob_shadow(&self, gl: &glow::Context, sim: &Sim, pos: Vec3, radius: f32) {
        let y = sim.world.support_with(pos.x, pos.z, pos.y + 0.6, sim.unlocked);
        let m = Mat4::from_translation(Vec3::new(pos.x, y + 0.05, pos.z)) * Mat4::from_scale(Vec3::new(radius, 0.02, radius));
        self.gfx.draw(gl, &self.gfx.prims.cylinder, &m, [0.0, 0.0, 0.0, 0.5], 0.0);
    }

    /// Draws `parts` flattened onto the ground along the moonlight: a cast shadow.
    fn cast_shadow(&self, gl: &glow::Context, ground_y: f32, base: &Mat4, parts: &[Part]) {
        let l = moon_light_dir();
        let (kx, kz) = (l.x / l.y, l.z / l.y);
        // x' = x - kx (y - gy), y' = gy + lift, z' = z - kz (y - gy)
        let proj = Mat4::from_cols_array(&[1.0, 0.0, 0.0, 0.0, -kx, 0.0, -kz, 0.0, 0.0, 0.0, 1.0, 0.0, kx * ground_y, ground_y + 0.04, kz * ground_y, 1.0]);
        for p in parts {
            if p.emissive > 0.6 {
                continue;
            }
            let mesh = match p.shape {
                Shape::Cube => &self.gfx.prims.cube,
                Shape::Sphere => &self.gfx.prims.sphere,
                Shape::Cylinder => &self.gfx.prims.cylinder,
                Shape::Cone => &self.gfx.prims.cone,
                Shape::Model(m) => &self.gfx.models[m.index()],
            };
            self.gfx.draw(gl, mesh, &(proj * *base * p.local), [0.025, 0.04, 0.08, 1.0], 0.0);
        }
    }

    /// The vault's moving parts: the door slab and the two rune plates.
    fn draw_vaults(&self, gl: &glow::Context, sim: &Sim, anim_time: f32) {
        let g = &self.gfx;
        for v in &sim.world.vaults {
            let sink = v.open * v.open * (3.0 - 2.0 * v.open) * 5.3;
            let door = crate::world::part(Shape::Model(Model::SealDoor), v.center + Vec3::new(0.0, -sink, 4.5), Quat::IDENTITY, Vec3::ONE, [1.0; 3], 0.0);
            draw_parts(gl, g, &Mat4::IDENTITY, &[door], 1.0, 0.0);
            for k in 0..2 {
                let lit = (v.hold[k] / 3.0).clamp(0.0, 1.0);
                let pulse = if v.open >= 1.0 { 0.9 } else { 0.25 + 1.7 * lit * (0.85 + 0.15 * (anim_time * 6.0).sin()) };
                let plate = crate::world::part(Shape::Model(Model::RunePlate), v.plates[k] + Vec3::new(0.0, -0.05 - 0.12 * lit, 0.0), Quat::IDENTITY, Vec3::ONE, [1.0; 3], pulse);
                draw_parts(gl, g, &Mat4::IDENTITY, &[plate], 1.0, 0.0);
            }
        }
    }

    fn draw_actors(&self, gl: &glow::Context, sim: &Sim, anim_time: f32) {
        let g = &self.gfx;
        // Contact blobs, then moonlight shadows, so figures stand on them.
        g.set_blend(gl, true);
        self.blob_shadow(gl, sim, sim.player.pos, 0.7);
        for c in &sim.party {
            self.blob_shadow(gl, sim, c.pos, 0.7);
        }
        g.set_blend(gl, false);
        g.set_fog_cap(gl, 1.0);
        let pp = crate::party::parts_for(sim.kind_of(0), sim.player.stride, sim.player.moving, anim_time, 0.0);
        let ground = |p: Vec3| sim.world.support_with(p.x, p.z, p.y + 0.6, sim.unlocked);
        self.cast_shadow(gl, ground(sim.player.pos), &(Mat4::from_translation(sim.player.pos) * Mat4::from_rotation_y(sim.player.yaw)), &pp);
        for c in &sim.party {
            self.cast_shadow(gl, ground(c.pos), &(Mat4::from_translation(c.pos) * Mat4::from_rotation_y(c.yaw)), &c.parts(anim_time));
        }

        let p = &sim.player;
        let (bob, sway) = if p.moving { ((p.stride).sin().abs() * 0.1, (p.stride).sin() * 0.05) } else { ((anim_time * 1.3).sin() * 0.012, 0.0) };
        let pbase = Mat4::from_translation(p.pos + Vec3::new(0.0, bob, 0.0)) * Mat4::from_rotation_y(p.yaw) * Mat4::from_rotation_z(sway);
        draw_parts(gl, g, &pbase, &pp, 1.0, 0.0);

        for c in &sim.party {
            let base = Mat4::from_translation(c.pos) * Mat4::from_rotation_y(c.yaw);
            draw_parts(gl, g, &base, &c.parts(anim_time), 1.0, 0.0);
        }
        // A raised shield: a standing disc of pale light in front of Brannoc and a ring on the ground.
        let shields = sim.shields();
        if !shields.is_empty() {
            g.set_blend(gl, true);
            for (pos, yaw) in shields {
                let pulse = 0.8 + 0.2 * (anim_time * 5.0).sin();
                let base = Mat4::from_translation(pos) * Mat4::from_rotation_y(yaw);
                let disc = crate::world::part(Shape::Model(Model::ShieldBoss), Vec3::new(0.0, 1.5, -1.5), Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2), Vec3::splat(0.1), [0.55, 0.78, 1.0], 1.2);
                draw_parts_vc(gl, g, &base, &[disc], 0.55 * pulse, 0.6, 0.0);
                let ring = crate::world::part(Shape::Cylinder, Vec3::new(0.0, 0.08, 0.0), Quat::IDENTITY, Vec3::new(16.0, 0.05, 16.0), [0.5, 0.75, 1.0], 1.0);
                draw_parts_vc(gl, g, &Mat4::from_translation(pos), &[ring], 0.16 * pulse, 0.4, 0.0);
            }
            g.set_blend(gl, false);
        }
    }

    /// Four plates around the camp fire; they glow when the stones sing.
    fn draw_song_plates(&self, gl: &glow::Context, sim: &Sim, anim_time: f32) {
        let g = &self.gfx;
        let tint = [[0.45, 0.85, 0.8], [0.75, 0.55, 1.0], [0.9, 0.75, 0.45], [1.0, 0.55, 0.45]];
        for k in 0..4 {
            let lit = sim.song.as_ref().map_or(0.0, |s| (s.lit[k] / 0.75).clamp(0.0, 1.0));
            let on = sim.song.as_ref().map_or(false, |s| s.on[k]);
            let done = sim.song_done();
            let glow = 0.12 + 1.9 * lit + if on { 0.6 } else { 0.0 } + if done { 0.25 + 0.1 * (anim_time * 2.0 + k as f32).sin() } else { 0.0 };
            let c = tint[k];
            let p = sim.plate_pos(k) + Vec3::new(0.0, -0.05 - 0.1 * lit, 0.0);
            let plate = crate::world::part(Shape::Model(Model::RunePlate), p, Quat::IDENTITY, Vec3::ONE, c, glow);
            draw_parts(gl, g, &Mat4::IDENTITY, &[plate], 1.0, 0.0);
        }
    }

    /// The Long Night: shades walking in, and a ring of pale light where someone is down.
    fn draw_siege(&self, gl: &glow::Context, sim: &Sim, anim_time: f32) {
        let g = &self.gfx;
        let Some(siege) = sim.siege.as_ref() else { return };
        for (i, sh) in siege.shades.iter().enumerate() {
            let sway = 1.0 + 0.06 * (anim_time * 2.3 + i as f32 * 1.7).sin();
            let base = Mat4::from_translation(sh.pos) * Mat4::from_rotation_y(sh.yaw + std::f32::consts::PI) * Mat4::from_scale(Vec3::new(sway, 0.92, sway));
            draw_parts(gl, g, &base, &crate::cast::watcher(2.9, true), 1.0, 0.0);
        }
        g.set_blend(gl, true);
        for i in 0..sim.players() {
            let Some(prog) = sim.downed.get(i).copied().flatten() else { continue };
            let p = sim.pos_of(i);
            let pulse = 0.7 + 0.3 * (anim_time * 5.0).sin();
            let ring = crate::world::part(Shape::Cylinder, Vec3::new(0.0, 0.08, 0.0), Quat::IDENTITY, Vec3::new(5.0 + prog * 2.0, 0.05, 5.0 + prog * 2.0), [1.0, 0.55 + 0.4 * prog, 0.5 + 0.4 * prog], 1.0);
            draw_parts_vc(gl, g, &Mat4::from_translation(p), &[ring], 0.35 * pulse, 0.5, 0.0);
        }
        g.set_blend(gl, false);
    }

    fn draw_watchers(&self, gl: &glow::Context, sim: &Sim, eye: Vec3) {
        let g = &self.gfx;
        for (i, s) in sim.world.staring.iter().enumerate() {
            if s.from_night > sim.night || s.pos.distance(eye) > 260.0 {
                continue;
            }
            let yaw = heading_of(sim.player.pos - s.pos).unwrap_or(s.yaw);
            let morph = 1.0 + 0.05 * (sim.time * 0.2 + i as f32 * 2.0).sin();
            let base = Mat4::from_translation(s.pos) * Mat4::from_rotation_y(yaw) * Mat4::from_scale(Vec3::new(morph, 1.0, morph));
            draw_parts(gl, g, &base, &crate::cast::watcher(3.2, true), 1.0, 0.0);
        }
        // The stranger at camp that nobody else sees.
        if sim.night >= 1 {
            let sp = Vec3::new(-10.5, sim.world.map.height_at(-10.5, 12.0), 12.0);
            let yaw = heading_of(sim.player.pos - sp).unwrap_or(0.0);
            let base = Mat4::from_translation(sp) * Mat4::from_rotation_y(yaw);
            let mut parts = crate::cast::watcher(3.6, true);
            parts[0].color = [0.12, 0.12, 0.14, 1.0];
            draw_parts(gl, g, &base, &parts, 1.0, 0.0);
        }
    }

    fn draw_motes(&self, gl: &glow::Context, sim: &Sim) {
        let g = &self.gfx;
        let t = sim.time;
        for (i, m) in self.motes.iter().enumerate() {
            let f = i as f32;
            let off = Vec3::new(m.x + (t * 0.3 + f * 1.7).cos() * 0.8, m.y + (t * 0.6 + f).sin() * 0.4, m.z + (t * 0.25 + f).sin() * 0.8);
            // Wrap around the player so they never run out.
            let p = sim.player.pos;
            let wrap = |v: f32| ((v + 45.0).rem_euclid(90.0)) - 45.0;
            let wp = Vec3::new(p.x + wrap(off.x - p.x), 0.0, p.z + wrap(off.z - p.z));
            let y = sim.world.map.height_at(wp.x, wp.z) + off.y;
            let c = if i % 3 == 0 { [1.0, 0.8, 0.4] } else { [0.5, 0.75, 1.0] };
            g.draw(gl, &g.prims.cube, &(Mat4::from_translation(Vec3::new(wp.x, y, wp.z)) * Mat4::from_scale(Vec3::splat(0.07))), [c[0], c[1], c[2], 1.0], 2.2);
        }
    }

    /// Slow drifting ash, pollen or dust that gives still air a direction.
    fn draw_drift(&self, gl: &glow::Context, sim: &Sim) {
        let g = &self.gfx;
        let (count, col, fall, size): (usize, [f32; 3], f32, f32) = match sim.world.region {
            0 => (50, [0.55, 0.6, 0.7], 0.25, 0.05),
            1 => (90, [0.75, 0.6, 0.5], 0.9, 0.06),
            2 => (60, [0.8, 0.7, 0.55], 0.3, 0.05),
            3 => (40, [0.6, 0.75, 0.9], 0.1, 0.05),
            _ => (110, [0.85, 0.82, 0.8], 0.6, 0.07),
        };
        let p = sim.player.pos;
        let t = sim.time;
        for i in 0..count {
            let f = i as f32;
            let sx = hash(f * 1.3) * 60.0;
            let sz = hash(f * 2.7 + 5.0) * 60.0;
            let life = (t * (0.05 + hash(f + 11.0) * 0.04) * fall * 4.0 + hash(f + 3.0)).fract();
            let x = p.x + (sx + t * 1.4 + (t * 0.3 + f).sin() * 1.5).rem_euclid(60.0) - 30.0;
            let z = p.z + (sz + t * 0.6 + (t * 0.4 + f * 0.7).cos() * 1.5).rem_euclid(60.0) - 30.0;
            let y = sim.world.map.height_at(x, z).max(-2.0) + 9.0 * (1.0 - life) + 0.2;
            let m = Mat4::from_translation(Vec3::new(x, y, z)) * Mat4::from_scale(Vec3::new(size, size * 0.3, size));
            g.draw(gl, &g.prims.cube, &m, [col[0], col[1], col[2], 1.0], 0.55);
        }
    }

    fn ghost(&self, gl: &glow::Context, pos: Vec3, yaw: f32, height: f32, tilt: f32, alpha: f32, extra: Option<Part>) {
        let base = Mat4::from_translation(pos) * Mat4::from_rotation_y(yaw) * Mat4::from_rotation_x(tilt);
        let mut parts = crate::cast::ghost(height);
        if let Some(e) = extra {
            parts.push(e);
        }
        draw_parts_vc(gl, &self.gfx, &base, &parts, alpha, 0.9, 0.0);
    }

    fn draw_echo(&self, gl: &glow::Context, sim: &Sim) {
        let Some((index, t)) = echo_clock(sim) else { return };
        let g = &self.gfx;
        g.set_blend(gl, true);
        let a = self.mood.echo_alpha * 0.7;
        let u = (t / ECHO_LEN).clamp(0.0, 1.0);
        let spear = |x: f32| part(Shape::Model(Model::BrokenSpear), Vec3::new(x, -0.1, 0.0), Quat::IDENTITY, Vec3::splat(0.4), [0.7, 0.85, 1.0], 0.8);
        let half = std::f32::consts::FRAC_PI_2;
        match (sim.world.region, index) {
            (0, 0) => {
                // The host marches up the blade toward the kneeling giant.
                for i in 0..14 {
                    let lane = if i % 2 == 0 { -2.4 } else { 2.4 };
                    let x = 170.0 - 120.0 * ((u * 1.1) - i as f32 * 0.03).clamp(0.0, 1.0);
                    let hop = (sim.time * 6.0 + i as f32).sin().abs() * 0.12;
                    self.ghost(gl, SWORD + Vec3::new(x, 5.0 + hop, lane), half, 2.0, 0.0, a, Some(spear(0.5)));
                }
                self.ghost(gl, SWORD + Vec3::new(150.0, 5.0, 0.0), -half, 46.0, 0.0, a * 0.6, None);
            }
            (0, 1) => {
                // Ranks stand shoulder to shoulder across the blade and wait.
                for rank in 0..3 {
                    for k in 0..5 {
                        let z = -4.0 + k as f32 * 2.0;
                        let x = 66.0 - rank as f32 * 4.0;
                        let wob = (sim.time * 1.5 + k as f32 + rank as f32).sin() * 0.05;
                        let rise = ((u * 3.0) - rank as f32 * 0.6).clamp(0.0, 1.0);
                        self.ghost(gl, SWORD + Vec3::new(x, 5.0, z), -half + wob, 2.0, 0.0, a * rise, Some(spear(0.5)));
                    }
                }
                // A banner that never lands.
                let sway = (sim.time * 1.2).sin() * 0.2;
                let flag = part(Shape::Model(Model::Banner), Vec3::ZERO, Quat::from_rotation_z(sway * 0.3), Vec3::splat(1.15), [0.55, 0.75, 1.0], 0.9);
                let base = Mat4::from_translation(SWORD + Vec3::new(70.0, 5.0, 0.0));
                draw_parts_vc(gl, g, &base, &[flag], a, 0.4, 0.0);
            }
            (0, _) => {
                // At the tip the host kneels, and so does the giant.
                let bow = (u * 2.0).clamp(0.0, 1.0) * 0.55;
                for k in 0..9 {
                    let z = (k as f32 - 4.0) * 1.6;
                    let x = 152.0 + (k % 3) as f32 * 3.0;
                    self.ghost(gl, SWORD + Vec3::new(x, 9.0, z), half, 2.0, bow, a, None);
                }
                let gy = sim.world.map.height_at(SWORD.x + 196.0, SWORD.z).max(9.0);
                self.ghost(gl, Vec3::new(SWORD.x + 196.0, gy, SWORD.z), half, 64.0, 0.35 * (1.0 - u) + 0.1, a * 0.8, None);
                // The sword it holds out, a column of pale light.
                let col = part(Shape::Cylinder, Vec3::new(0.0, 60.0, 0.0), Quat::IDENTITY, Vec3::new(0.7, 120.0, 0.7), [0.6, 0.8, 1.0], 1.2);
                draw_parts(gl, g, &Mat4::from_translation(SWORD + Vec3::new(168.0, 9.0, 0.0)), &[col], a * 0.4 * u, 0.2);
            }
            (1, 0) => {
                // A column of spearmen files north towards the shaft, one rank after another.
                for i in 0..16 {
                    let lane = if i % 2 == 0 { -1.2 } else { 1.2 };
                    let z = 40.0 - 74.0 * ((u * 1.15) - i as f32 * 0.035).clamp(0.0, 1.0);
                    let hop = (sim.time * 6.0 + i as f32).sin().abs() * 0.1;
                    let shaft = part(Shape::Model(Model::BrokenSpear), Vec3::new(0.5, -0.1, 0.0), Quat::IDENTITY, Vec3::splat(0.45), [0.7, 0.85, 1.0], 0.8);
                    self.ghost(gl, Vec3::new(crate::regions::SPX + lane, 0.4 + hop, z), 0.0, 2.0, 0.0, a, Some(shaft));
                }
            }
            (1, 1) => {
                // They cross the shaft in file. When the shaft breaks, the rest of the file walks on into the dark.
                for i in 0..12 {
                    let prog = ((u * 1.3) - i as f32 * 0.05).clamp(0.0, 1.0);
                    let z = -34.0 - 70.0 * prog;
                    let falling = z < -58.0;
                    let drop = if falling { ((-58.0 - z) * 0.5).powi(2).min(40.0) } else { 0.0 };
                    let tilt = if falling { 0.25 * ((-58.0 - z) / 8.0).min(3.0) } else { 0.0 };
                    self.ghost(gl, Vec3::new(crate::regions::SPX, 3.0 - drop, z), 0.0, 2.0, tilt, a * (1.0 - drop / 50.0).max(0.0), None);
                }
            }
            (1, _) => {
                // At the keep a giant draws the spear back to throw, and the host kneels around it.
                for k in 0..10 {
                    let ang = k as f32 / 10.0 * std::f32::consts::TAU;
                    let p = Vec3::new(crate::regions::SPX + ang.cos() * 14.0, 3.0, -135.0 + ang.sin() * 14.0);
                    self.ghost(gl, p, -ang - std::f32::consts::FRAC_PI_2, 2.0, 0.5, a, None);
                }
                let gy = sim.world.map.height_at(crate::regions::SPX, -160.0).max(3.0);
                self.ghost(gl, Vec3::new(crate::regions::SPX, gy, -165.0), 0.0, 60.0, -0.25 + 0.4 * u, a * 0.75, None);
                let col = part(Shape::Cylinder, Vec3::new(0.0, 60.0, 0.0), Quat::IDENTITY, Vec3::new(0.6, 120.0, 0.6), [0.6, 0.8, 1.0], 1.2);
                draw_parts(gl, g, &Mat4::from_translation(Vec3::new(crate::regions::SPX, 3.0, -176.0)), &[col], a * 0.4 * u, 0.2);
            }
            (2, 0) => {
                // The market trades: ghosts drift around the well, each carrying something small.
                for i in 0..14 {
                    let ang = i as f32 / 14.0 * std::f32::consts::TAU + sim.time * (0.12 + (i % 3) as f32 * 0.03) * if i % 2 == 0 { 1.0 } else { -1.0 };
                    let rad = 9.0 + (i % 4) as f32 * 2.2;
                    let p = Vec3::new(ang.cos() * rad, 0.2, -50.0 + ang.sin() * rad);
                    let m = [Model::Sack, Model::Barrel, Model::CrateBox, Model::Doll][i % 4];
                    let goods = part(Shape::Model(m), Vec3::new(0.5, 0.7, 0.3), Quat::from_rotation_z(0.3), Vec3::splat(if m == Model::Barrel { 0.45 } else { 0.8 }), [1.0, 0.8, 0.5], 1.0);
                    self.ghost(gl, p, -ang, 2.0, 0.0, a * (u * 4.0).min(1.0), Some(goods));
                }
            }
            (2, 1) => {
                // The crowd runs for the bolt; it falls out of the sky and breaks across the street.
                let zc = -crate::regions::BOLT_Z;
                for i in 0..10 {
                    let prog = ((u * 1.5) - i as f32 * 0.04).clamp(0.0, 1.0);
                    let x = -46.0 + prog * 40.0;
                    let hop = (sim.time * 7.0 + i as f32).sin().abs() * 0.12;
                    self.ghost(gl, Vec3::new(x, 9.0 + hop, zc + (i % 3) as f32 * 1.4 - 1.4), -half, 2.0, 0.0, a * (1.0 - ((u - 0.75) * 4.0).clamp(0.0, 1.0)), None);
                }
                let drop = ((u - 0.55) * 3.0).clamp(0.0, 1.0);
                let col = part(Shape::Cylinder, Vec3::new(0.0, 90.0 * (1.0 - drop * drop), 0.0), Quat::IDENTITY, Vec3::new(1.4, 180.0, 1.4), [0.7, 0.85, 1.0], 1.3);
                draw_parts(gl, g, &Mat4::from_translation(Vec3::new(0.0, 0.0, zc)), &[col], a * 0.8 * (1.0 - drop * 0.8), 0.2);
            }
            (2, _) => {
                // A child holds out a loaf to a giant that kneels in the street.
                let gy = sim.world.map.height_at(0.0, -200.0);
                self.ghost(gl, Vec3::new(0.0, gy, -200.0), 0.0, 60.0, 0.25 + 0.1 * (sim.time * 0.4).sin(), a * 0.8, None);
                let loaf = part(Shape::Sphere, Vec3::new(0.0, 1.0, 0.9), Quat::IDENTITY, Vec3::new(0.7, 0.35, 0.45), [1.0, 0.8, 0.5], 1.4);
                self.ghost(gl, Vec3::new(0.0, sim.world.map.height_at(0.0, -170.0), -170.0), 0.0, 1.3, 0.0, a * (u * 3.0).min(1.0), Some(loaf));
                let beam = part(Shape::Cylinder, Vec3::new(0.0, 60.0, 0.0), Quat::IDENTITY, Vec3::new(0.5, 120.0, 0.5), [1.0, 0.85, 0.6], 1.1);
                draw_parts(gl, g, &Mat4::from_translation(Vec3::new(0.0, 0.0, -170.0)), &[beam], a * 0.3 * u, 0.2);
            }
            (3, 0) => {
                // Shield-bearers march down the pier, a disc of steel on every arm.
                for i in 0..12 {
                    let prog = ((u * 1.2) - i as f32 * 0.05).clamp(0.0, 1.0);
                    let z = -28.0 - 34.0 * prog;
                    let lane = if i % 2 == 0 { -1.0 } else { 1.0 };
                    let shield = part(Shape::Model(Model::ShieldBoss), Vec3::new(0.7, 1.1, 0.0), rot_z(-90.0), Vec3::splat(0.045), [0.7, 0.85, 1.0], 0.9);
                    self.ghost(gl, Vec3::new(lane, 0.8, z), 0.0, 2.0, 0.0, a, Some(shield));
                }
            }
            (3, 1) => {
                // They lock shields in a ring on the boss, and the ring lifts the moon out of the water.
                for i in 0..16 {
                    let ang = i as f32 / 16.0 * std::f32::consts::TAU;
                    let p = Vec3::new(ang.cos() * 11.0, 0.8, -112.0 + ang.sin() * 11.0);
                    let shield = part(Shape::Model(Model::ShieldBoss), Vec3::new(0.0, 1.1, 0.9), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), Vec3::splat(0.048), [0.7, 0.85, 1.0], 0.9);
                    self.ghost(gl, p, -ang + half, 2.0, 0.0, a * (u * 4.0).min(1.0), Some(shield));
                }
                let moon = part(Shape::Sphere, Vec3::new(0.0, 6.0 + 20.0 * u, 0.0), Quat::IDENTITY, Vec3::splat(9.0), [0.8, 0.9, 1.0], 1.6);
                draw_parts(gl, g, &Mat4::from_translation(Vec3::new(0.0, 0.0, -112.0)), &[moon], a * 0.7 * u, 0.2);
            }
            (3, _) => {
                // The giant lies down in the lake, and the lake closes over it like a lid.
                let sink = (u * 1.4).clamp(0.0, 1.0);
                self.ghost(gl, Vec3::new(0.0, -2.0 - sink * 18.0, -190.0), 0.0, 60.0, 1.2, a * 0.8 * (1.0 - sink * 0.5), None);
                for k in 0..7 {
                    let x = (k as f32 - 3.0) * 3.0;
                    self.ghost(gl, Vec3::new(x, sim.world.map.height_at(x, -168.0).max(0.8), -168.0), 0.0, 2.0, 0.5, a, None);
                }
            }
            (4, 0) => {
                // The host gathers on the field, banners up, and turns to face the giant.
                for i in 0..24 {
                    let row = i / 8;
                    let x = (i % 8) as f32 * 3.0 - 10.5;
                    let z = -30.0 - row as f32 * 4.0;
                    let pole = part(Shape::Model(Model::Banner), Vec3::new(0.5, -0.1, 0.0), Quat::IDENTITY, Vec3::splat(0.55), [0.55, 0.75, 1.0], 0.9);
                    self.ghost(gl, Vec3::new(x, sim.world.map.height_at(x, z), z), 0.0, 2.0, 0.0, a * (u * 3.0 - row as f32 * 0.4).clamp(0.0, 1.0), if i % 3 == 0 { Some(pole) } else { None });
                }
            }
            (4, 1) => {
                // A small figure with a hammer and a lantern forges the Crown on the giant's open palm.
                let hammer = part(Shape::Cube, Vec3::new(0.6, 1.8 + (sim.time * 6.0).sin().abs() * 0.8, 0.0), Quat::IDENTITY, Vec3::new(0.5, 0.4, 0.4), [1.0, 0.8, 0.5], 1.0);
                self.ghost(gl, Vec3::new(0.0, 3.0, -108.0), 0.0, 2.2, 0.0, a, Some(hammer));
                let ring = part(Shape::Cylinder, Vec3::new(0.0, 1.0, 0.0), Quat::IDENTITY, Vec3::new(5.0, 0.4, 5.0), [1.0, 0.62, 0.3], 1.5);
                draw_parts(gl, g, &Mat4::from_translation(Vec3::new(0.0, 3.0 + 6.0 * u, -112.0)), &[ring], a * 0.9, 0.2);
            }
            (4, _) => {
                // Ossan bows, the Crown comes down, and for one breath the great eye in the sky looks back.
                let eye = part(Shape::Sphere, Vec3::new(0.0, 97.0, -174.0), Quat::IDENTITY, Vec3::new(9.0 * (0.3 + 0.7 * u), 9.0 * (0.3 + 0.7 * u), 2.0), [0.9, 0.95, 1.0], 2.0);
                draw_parts(gl, g, &Mat4::IDENTITY, &[eye], a * 0.8, 0.2);
                for k in 0..4 {
                    self.ghost(gl, Vec3::new((k as f32 - 1.5) * 2.4, sim.world.map.height_at(0.0, -170.0).max(12.6), -181.0), 0.0, 2.0, 0.0, a, None);
                }
            }
            _ => {}
        }
        g.set_blend(gl, false);
    }
}
