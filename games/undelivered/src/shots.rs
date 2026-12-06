//! Scripted screenshots for review: `UNDELIVERED_SHOTS=<dir> [UNDELIVERED_ONLY=a,b]`
//! under xvfb. Each shot sets the sim up, lets it settle, and writes a PNG.

use std::path::PathBuf;

use dust_engine::glam::{Vec2, Vec3};
use dust_engine::glow::{self, HasContext};

use crate::sim::{Phase, Sim, Walker, WalkerMode};
use crate::{Screen, Undelivered};

type Setup = fn(&mut Undelivered);

pub struct Shot {
    pub name: &'static str,
    pub setup: Setup,
    pub settle: u32,
}

pub struct Tour {
    dir: PathBuf,
    shots: Vec<Shot>,
    idx: usize,
    frame: u32,
    started: bool,
}

/// Puts the carrier at trail position `t` (0..1), `off` units to the side, camera behind.
fn place(sim: &mut Sim, t: f32, off: f32) {
    let (p, d) = sim.world.trail_at(t);
    let side = Vec2::new(-d.y, d.x);
    let q = p + side * off;
    sim.player.pos = sim.world.at(q.x, q.y);
    sim.player.yaw = d.x.atan2(d.y);
    sim.cam_yaw = sim.player.yaw + std::f32::consts::PI;
    sim.cam_pitch = 0.28;
}

fn play(app: &mut Undelivered, leg: usize, hour: f32) {
    app.sim.new_game();
    if leg > 0 {
        app.sim.load_leg(leg, true);
    }
    app.sim.hour = hour;
    app.sim.night = 0.0;
    app.sim.phase = Phase::Play;
    app.sim.phase_t = 5.0;
    app.sim.dialogue = None;
    app.sim.queued = None;
    app.sim.tutorial = false;
    app.sim.guide = crate::sim::Guide::Done;
    app.banner = None;
    app.set_screen(Screen::Playing);
}

fn walker_ahead(sim: &mut Sim, dist: f32) {
    let p = sim.player.pos;
    let f = Vec3::new(-sim.cam_yaw.sin(), 0.0, -sim.cam_yaw.cos());
    let at = p + f * dist + Vec3::new(f.z, 0.0, -f.x) * 2.5;
    let g = sim.world.at(at.x, at.z);
    if sim.walkers.is_empty() {
        sim.walkers.push(Walker { pos: g, home: g, yaw: 0.0, number: 9, mode: WalkerMode::Waiting, stun: 0.0, stride: 0.0, cool: 0.0, visible: 0.0 });
    }
    let w = &mut sim.walkers[0];
    w.pos = g;
    w.home = g;
    w.yaw = (p.x - g.x).atan2(p.z - g.z);
}

fn all() -> Vec<Shot> {
    vec![
        Shot { name: "01_title", settle: 20, setup: |a| {
            a.sim.new_game();
            a.sim.phase = Phase::Play;
            a.set_screen(Screen::Title);
        } },
        Shot { name: "02_leg0_day", settle: 40, setup: |a| {
            play(a, 0, 9.5);
            place(&mut a.sim, 0.02, 0.0);
        } },
        Shot { name: "03_leg0_post", settle: 40, setup: |a| {
            play(a, 0, 10.0);
            place(&mut a.sim, 0.025, 0.0);
            a.sim.cam_yaw += 0.5;
        } },
        Shot { name: "04_dusk_lantern", settle: 50, setup: |a| {
            play(a, 0, 16.9);
            place(&mut a.sim, 0.08, 0.0);
            a.sim.lantern_on = true;
        } },
        Shot { name: "05_night_fire", settle: 60, setup: |a| {
            play(a, 0, 21.0);
            place(&mut a.sim, 0.1, 0.0);
            a.sim.lantern_on = true;
            a.sim.kindling = 2;
            let p = a.sim.player.pos + Vec3::new(a.sim.player.yaw.sin(), 0.0, a.sim.player.yaw.cos()) * 2.0;
            let g = a.sim.world.at(p.x, p.z);
            a.sim.fires.push(crate::sim::Fire { pos: g, left: 150.0 });
            a.sim.cam_pitch = 0.2;
        } },
        Shot { name: "06_hush", settle: 50, setup: |a| {
            play(a, 1, 21.0);
            place(&mut a.sim, 0.2, 0.0);
            a.sim.lantern_on = true;
            walker_ahead(&mut a.sim, 14.0);
        } },
        Shot { name: "07_storm", settle: 70, setup: |a| {
            play(a, 0, 12.0);
            place(&mut a.sim, 0.15, 0.0);
            a.sim.storm = 0.85;
            a.sim.storm_left = 30.0;
            a.sim.storm_peak = 0.85;
        } },
        Shot { name: "08_cold", settle: 40, setup: |a| {
            play(a, 0, 14.0);
            place(&mut a.sim, 0.2, 0.0);
            a.sim.warmth = 0.12;
        } },
        Shot { name: "09_leg1", settle: 40, setup: |a| {
            play(a, 1, 11.5);
            place(&mut a.sim, 0.3, 0.0);
        } },
        Shot { name: "10_leg2", settle: 40, setup: |a| {
            play(a, 2, 12.5);
            place(&mut a.sim, 0.3, 0.0);
        } },
        Shot { name: "11_leg3", settle: 40, setup: |a| {
            play(a, 3, 20.5);
            place(&mut a.sim, 0.3, 0.0);
            a.sim.lantern_on = true;
        } },
        Shot { name: "12_leg4_office", settle: 40, setup: |a| {
            play(a, 4, 22.0);
            place(&mut a.sim, 0.8, 0.0);
            a.sim.lantern_on = true;
        } },
        Shot { name: "13_door_prompt", settle: 40, setup: |a| {
            play(a, 0, 11.0);
            let stand = a.sim.world.doors.first().map(|d| d.stand).unwrap_or(a.sim.player.pos);
            a.sim.player.pos = stand;
            a.sim.cam_yaw = 0.5;
        } },
        Shot { name: "14_dialogue", settle: 80, setup: |a| {
            play(a, 0, 9.0);
            place(&mut a.sim, 0.02, 0.0);
            a.sim.start_scene("prologue");
        } },
        Shot { name: "15_satchel", settle: 20, setup: |a| {
            play(a, 0, 9.0);
            a.set_screen(Screen::Satchel);
        } },
        Shot { name: "16_pause", settle: 10, setup: |a| {
            play(a, 0, 9.0);
            a.set_screen(Screen::Paused);
        } },
    ]
}

impl Tour {
    pub fn from_env() -> Option<Self> {
        let dir = PathBuf::from(std::env::var_os("UNDELIVERED_SHOTS")?);
        let _ = std::fs::create_dir_all(&dir);
        let mut shots = all();
        if let Ok(only) = std::env::var("UNDELIVERED_ONLY") {
            let want: Vec<&str> = only.split(',').collect();
            shots.retain(|s| want.iter().any(|w| s.name.starts_with(w)));
        }
        Some(Self { dir, shots, idx: 0, frame: 0, started: false })
    }

    pub fn finished(&self) -> bool {
        self.idx >= self.shots.len()
    }

    pub fn update(&mut self, app: &mut Undelivered, _dt: f32) {
        let Some(s) = self.shots.get(self.idx) else { return };
        if self.frame == 0 || !self.started {
            (s.setup)(app);
            self.started = true;
        }
        self.frame += 1;
    }

    pub fn after_render(&mut self, gl: &glow::Context, size: (u32, u32)) {
        let Some(s) = self.shots.get(self.idx) else { return };
        if self.frame < s.settle {
            return;
        }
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
            let src = &buf[row * w * 4..(row + 1) * w * 4];
            let dst = (h - 1 - row) * w * 4;
            flipped[dst..dst + w * 4].copy_from_slice(src);
        }
        let path = self.dir.join(format!("{}.png", s.name));
        match image::save_buffer(&path, &flipped, w as u32, h as u32, image::ColorType::Rgba8) {
            Ok(()) => log::info!("wrote {}", path.display()),
            Err(e) => log::error!("screenshot {}: {e}", path.display()),
        }
        self.idx += 1;
        self.frame = 0;
        self.started = false;
    }
}
