//! Draws the world described by [`Sim`]. Holds GPU resources only; every
//! decision about what exists or where lives in the simulation.

use std::collections::HashMap;

use anyhow::Result;
use dust_engine::glam::{Mat4, Quat, Vec3};
use dust_engine::glow::{self, HasContext};
use dust_engine::mesh::GpuMesh;

use crate::gfx::{Frame, Gfx};
use crate::legs::PickKind;
use crate::models::Model;
use crate::sim::{Hold, Phase, Sim, WalkerMode, LANTERN_R};
use crate::world::{CHUNK, N};


pub const FAR: f32 = 420.0;

#[derive(Clone, Copy, Debug)]
pub struct Cam {
    pub eye: Vec3,
    pub target: Vec3,
    pub fov: f32,
}

pub struct Scene {
    pub gfx: Gfx,
    chunks: HashMap<(usize, usize), GpuMesh>,
    leg: usize,
    built: bool,
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

/// Snow, wind, frost and whiteout amounts for the composite pass.
pub fn weather(sim: &Sim) -> [f32; 4] {
    let snow = (sim.world.def.snow * (0.4 + 0.5 * sim.storm) + sim.storm * 0.6).clamp(0.0, 1.0) * 0.8;
    let wind = 0.3 + sim.storm * 1.8;
    let frost = ((1.0 - sim.warmth).powf(1.6) * 0.95 + sim.cold_flash * 0.5).clamp(0.0, 1.0);
    let white = (sim.storm * 0.9).clamp(0.0, 1.0);
    [snow, wind, frost, white]
}

impl Scene {
    pub fn new(gl: &glow::Context) -> Result<Self> {
        Ok(Self { gfx: Gfx::new(gl)?, chunks: HashMap::new(), leg: usize::MAX, built: false })
    }

    fn ensure_terrain(&mut self, gl: &glow::Context, sim: &Sim) {
        if self.built && self.leg == sim.leg {
            return;
        }
        self.chunks.clear();
        let n = (N - 1 + CHUNK - 1) / CHUNK;
        for cz in 0..n {
            for cx in 0..n {
                let d = sim.world.chunk_mesh(cx, cz);
                if let Ok(m) = GpuMesh::upload(gl, &d) {
                    self.chunks.insert((cx, cz), m);
                }
            }
        }
        self.leg = sim.leg;
        self.built = true;
    }

    pub fn frame(&self, sim: &Sim, cam: &Cam, internal: (f32, f32), aspect: f32) -> Frame {
        let night = sim.night;
        let storm = sim.storm;
        let day = 1.0 - night;
        let h = sim.hour.rem_euclid(24.0);
        let t = ((h - 7.0) / 10.0).clamp(0.0, 1.0);
        let sun = Vec3::new(-(std::f32::consts::PI * t).cos(), (std::f32::consts::PI * t).sin() * 0.42 + 0.06, 0.5).normalize();
        let moon = Vec3::new(0.3, 0.5, -0.6).normalize();
        let body = if night > 0.5 { moon } else { sun };
        let dusk = (4.0 * night * (1.0 - night)).clamp(0.0, 1.0);
        let day_ambient = [0.27, 0.33, 0.45];
        let night_ambient = [0.13, 0.18, 0.31];
        let mut ambient = lerp3(day_ambient, night_ambient, night);
        let dim = 1.0 - storm * 0.3;
        for a in ambient.iter_mut() {
            *a *= dim;
        }
        let sun_c = lerp3(lerp3([1.0, 0.9, 0.78], [0.95, 0.62, 0.45], dusk), [0.2, 0.3, 0.5], night);
        let sun_k = (0.68 - storm * 0.45) * (0.35 + 0.65 * day);
        let fog = lerp3(lerp3([0.5, 0.58, 0.7], [0.62, 0.55, 0.6], dusk * 0.5), [0.05, 0.07, 0.13], night);
        let fog = lerp3(fog, lerp3([0.6, 0.65, 0.73], [0.1, 0.12, 0.17], night), storm);
        // The sky's horizon band IS the fog colour, so distant ground melts into it with no seam.
        let horizon = fog;
        let zenith = lerp3([0.42, 0.55, 0.76], [0.01, 0.02, 0.07], night);
        let mut lights = Vec::new();
        let p = sim.player.pos;
        if sim.lantern_on && sim.oil > 0.0 {
            let f = 0.94 + 0.06 * (sim.time * 7.0).sin();
            lights.push((p + Vec3::new(0.0, 1.5, 0.0), LANTERN_R * 1.5, [1.05 * f, 0.66 * f, 0.3 * f]));
        }
        if sim.flare_t > 0.0 {
            let k = sim.flare_t / 1.4;
            lights.push((p + Vec3::new(0.0, 2.5, 0.0), 46.0, [1.6 * k, 1.35 * k, 0.9 * k]));
        }
        let mut cands: Vec<(f32, Vec3, f32, [f32; 3])> = Vec::new();
        for s in &sim.world.stations {
            let k = 0.92 + 0.08 * (sim.time * 9.0 + s.hearth.x).sin();
            cands.push((s.hearth.distance(p) - 30.0, s.hearth + Vec3::new(0.0, 1.4, 0.0), 24.0, [0.95 * k, 0.46 * k, 0.2 * k]));
        }
        for f in &sim.fires {
            let k = (f.left / 12.0).min(1.0) * (0.9 + 0.1 * (sim.time * 11.0 + f.pos.z).sin());
            cands.push((f.pos.distance(p) - 22.0, f.pos + Vec3::new(0.0, 1.0, 0.0), 17.0, [1.1 * k, 0.54 * k, 0.22 * k]));
        }
        for l in &sim.world.lamps {
            if l.pool {
                let k = 0.93 + 0.07 * (sim.time * 3.1 + l.pos.x).sin();
                cands.push((l.pos.distance(p) - l.radius, l.pos, l.radius, [l.color[0] * k * 0.8, l.color[1] * k * 0.8, l.color[2] * k * 0.8]));
            }
        }
        cands.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, pos, r, c) in cands {
            if lights.len() >= 12 {
                break;
            }
            lights.push((pos, r, c));
        }
        let fog_end = 300.0 - 235.0 * storm - 60.0 * night * (1.0 - storm);
        Frame {
            view: Mat4::look_at_rh(cam.eye, cam.target, Vec3::Y),
            proj: Mat4::perspective_rh_gl(cam.fov.to_radians(), aspect, 0.3, FAR),
            time: sim.time,
            sun_dir: body,
            sun_color: [sun_c[0] * sun_k, sun_c[1] * sun_k, sun_c[2] * sun_k],
            ambient,
            fog_color: fog,
            fog_start: 16.0,
            fog_end: fog_end.max(55.0),
            snap: [internal.0, internal.1],
            fog_floor: 0.0,
            ground_fog: 0.35 + 0.4 * night,
            sway: 1.0 + storm * 2.5,
            body_dir: body,
            body_color: if night > 0.5 { [0.85, 0.9, 1.0] } else { [1.0, 0.92, 0.75] },
            body_radius: if night > 0.5 { 0.055 } else { 0.04 },
            horizon,
            zenith,
            night,
            aurora: sim.world.def.aurora * night,
            cloud: (sim.world.def.cloud + storm).min(1.0),
            lights,
        }
    }

    pub fn render(&mut self, gl: &glow::Context, sim: &Sim, cam: &Cam, internal: (f32, f32), aspect: f32) {
        self.ensure_terrain(gl, sim);
        let frame = self.frame(sim, cam, internal, aspect);
        unsafe {
            gl.clear_color(0.02, 0.03, 0.06, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }
        let g = &self.gfx;
        g.draw_sky(gl, &frame);
        g.begin_meshes(gl, &frame);
        let w = &sim.world;
        let eye = cam.eye;
        let fwd = (cam.target - eye).normalize_or_zero();
        let seen = |p: Vec3, r: f32| -> bool {
            let d = p - eye;
            let l = d.length();
            l < r || d.dot(fwd) > -r * 0.6
        };
        let white = [1.0, 1.0, 1.0, 1.0];

        // Terrain.
        g.set_vertex_colors(gl, 1.0);
        g.set_sparkle(gl, 0.5 * (1.0 - sim.night * 0.6));
        for m in self.chunks.values() {
            g.draw(gl, m, &Mat4::IDENTITY, white, 0.0);
        }
        g.set_sparkle(gl, 0.0);

        // Trees.
        let reach = frame.fog_end + 30.0;
        g.set_sway(gl, true);
        for t in &w.trees {
            if t.pos.distance(eye) > reach || !seen(t.pos, 12.0) {
                continue;
            }
            let m = Mat4::from_translation(t.pos) * Mat4::from_rotation_y(t.yaw) * Mat4::from_scale(t.scale);
            g.set_sway(gl, t.sway);
            g.draw(gl, &g.models[t.model.index()], &m, white, 0.0);
        }
        g.set_sway(gl, false);

        // Props with lit windows.
        for p in &w.props {
            if p.pos.distance(eye) > p.cull.min(reach + 60.0) || !seen(p.pos, 14.0) {
                continue;
            }
            let base = Mat4::from_translation(p.pos) * Mat4::from_rotation_y(p.yaw);
            g.draw(gl, &g.models[p.model.index()], &(base * Mat4::from_scale(p.scale)), white, 0.0);
            g.set_vertex_colors(gl, 0.0);
            for gl_ in &p.glows {
                let flick = 0.9 + 0.1 * (sim.time * 5.0 + p.pos.x).sin();
                let c = [gl_.color[0], gl_.color[1], gl_.color[2], 1.0];
                g.draw(gl, &g.prims.cube, &(base * Mat4::from_translation(gl_.local) * Mat4::from_scale(gl_.size)), c, gl_.strength * flick);
            }
            g.set_vertex_colors(gl, 1.0);
        }

        // Hearths and player fires.
        let flame = |pos: Vec3, k: f32| {
            g.set_vertex_colors(gl, 0.0);
            let fl = 0.85 + 0.15 * (sim.time * 13.0 + pos.x * 3.0).sin();
            let m = Mat4::from_translation(pos + Vec3::new(0.0, 0.55 * k * fl, 0.0)) * Mat4::from_scale(Vec3::new(0.38, 0.7 * fl, 0.38) * k);
            g.draw(gl, &g.prims.sphere, &m, [1.0, 0.6, 0.2, 1.0], 2.4);
            let m = Mat4::from_translation(pos + Vec3::new(0.0, 0.35 * k, 0.0)) * Mat4::from_scale(Vec3::new(0.55, 0.45, 0.55) * k);
            g.draw(gl, &g.prims.sphere, &m, [0.95, 0.3, 0.1, 1.0], 1.6);
            g.set_vertex_colors(gl, 1.0);
        };
        for s in &w.stations {
            if s.hearth.distance(eye) < reach {
                g.draw(gl, &g.models[Model::Hearth.index()], &Mat4::from_translation(s.hearth), white, 0.0);
                flame(s.hearth, 1.0);
            }
        }
        for f in &sim.fires {
            g.draw(gl, &g.models[Model::Kindling.index()], &Mat4::from_translation(f.pos), white, 0.0);
            flame(f.pos, (f.left / 10.0).clamp(0.2, 1.0));
        }

        // Ice.
        for (i, z) in w.ice.iter().enumerate() {
            let c = sim.crack_of(i);
            let m = Mat4::from_translation(Vec3::new(z.c.x, w.ground(z.c.x, z.c.y) + 0.03, z.c.y)) * Mat4::from_scale(Vec3::new(z.r, 1.0, z.r));
            g.set_vertex_colors(gl, 0.0);
            g.draw(gl, &g.prims.cube, &(m * Mat4::from_scale(Vec3::new(1.0, 0.06, 1.0))), [0.6 - 0.2 * c, 0.78 - 0.2 * c, 0.9, 1.0], 0.2);
            g.set_vertex_colors(gl, 1.0);
        }

        // Things to pick up.
        let bob = |t: f32| 0.25 + 0.08 * (sim.time * 2.0 + t).sin();
        for (i, pk) in w.pickups.iter().enumerate() {
            if sim.picked[i] || pk.pos.distance(eye) > 90.0 {
                continue;
            }
            let model = match pk.kind {
                PickKind::Kindling => Model::Kindling,
                PickKind::Oil => Model::OilCan,
                PickKind::Flask => Model::Flask,
                PickKind::Note(_) | PickKind::CarrierLetter(_) => Model::Letter,
            };
            let glowc = match pk.kind {
                PickKind::CarrierLetter(_) => [1.0, 0.5, 0.3, 1.0],
                PickKind::Note(_) => [0.8, 0.9, 1.0, 1.0],
                _ => white,
            };
            let m = Mat4::from_translation(pk.pos + Vec3::new(0.0, bob(i as f32), 0.0)) * Mat4::from_rotation_y(sim.time * 0.8 + i as f32);
            g.draw(gl, &g.models[model.index()], &m, glowc, if matches!(pk.kind, PickKind::Kindling) { 0.0 } else { 0.5 });
        }
        for d in &sim.drops {
            let m = Mat4::from_translation(d.pos + Vec3::new(0.0, bob(d.entry as f32), 0.0)) * Mat4::from_rotation_y(sim.time);
            g.draw(gl, &g.models[Model::Letter.index()], &m, [1.0, 0.7, 0.4, 1.0], 0.9);
        }

        // The Hush.
        for wk in &sim.walkers {
            if wk.pos.distance(eye) > reach || wk.visible < -1.0 {
                continue;
            }
            let moving = matches!(wk.mode, WalkerMode::Stalking | WalkerMode::Fleeing);
            let swing = if moving { (wk.stride).sin() * 0.5 } else { 0.0 };
            g.set_vertex_colors(gl, 1.0);
            figure(gl, g, wk.pos, wk.yaw, swing, 1.0, Model::HushBody, Model::HushArm, Model::HushLeg, (0.26, 2.0, 0.95), 1.0, 0.0, 0.0);
        }

        // The carrier.
        let pl = &sim.player;
        let swing = if pl.moving { pl.stride / std::f32::consts::PI * 2.0 - 1.0 } else { 0.0 } * if pl.running { 0.9 } else { 0.55 };
        let crouch = if sim.hunkering { 0.45 } else { 0.0 };
        figure(gl, g, pl.pos, pl.yaw, swing, 1.0, Model::CarrierBody, Model::CarrierArm, Model::CarrierLeg, (0.3, 1.32, 0.78), 1.0, crouch, if sim.lantern_on { 1.0 } else { 0.0 });
        if sim.lantern_on {
            let m = Mat4::from_translation(pl.pos + Quat::from_rotation_y(pl.yaw) * Vec3::new(-0.36, 0.78 - crouch, 0.5)) * Mat4::from_scale(Vec3::splat(1.6));
            g.draw(gl, &g.models[Model::Lantern.index()], &m, white, 2.2);
        }
        let _ = sim.phase;
    }
}

/// A walking figure: body, two arms and two legs swinging about their hips.
#[allow(clippy::too_many_arguments)]
fn figure(gl: &glow::Context, g: &Gfx, pos: Vec3, yaw: f32, swing: f32, scale: f32, body: Model, arm: Model, leg: Model, (sx, sy, hy): (f32, f32, f32), arm_k: f32, crouch: f32, raise: f32) {
    let base = Mat4::from_translation(pos - Vec3::new(0.0, crouch * 0.45, 0.0)) * Mat4::from_rotation_y(yaw + std::f32::consts::PI) * Mat4::from_scale(Vec3::splat(scale));
    let white = [1.0, 1.0, 1.0, 1.0];
    let em = if body == Model::HushBody { 0.5 } else { 0.0 };
    g.set_vertex_colors(gl, 1.0);
    g.draw(gl, &g.models[body.index()], &(base * Mat4::from_rotation_x(crouch * 0.3)), white, em);
    for side in [-1.0f32, 1.0] {
        let a = swing * side * -arm_k;
        let (a, extra) = if side < 0.0 && raise > 0.0 { (-0.9, 0.0) } else { (a, 0.0) };
        let _ = extra;
        g.draw(gl, &g.models[arm.index()], &(base * Mat4::from_translation(Vec3::new(sx * side, sy - crouch * 0.3, 0.0)) * Mat4::from_rotation_x(a)), white, em);
        g.draw(gl, &g.models[leg.index()], &(base * Mat4::from_translation(Vec3::new(sx * 0.4 * side, hy - crouch * 0.2, 0.0)) * Mat4::from_rotation_x(swing * side * 1.1)), white, em);
    }
}

#[allow(dead_code)]
fn _unused(_: Hold, _: Phase) {}
