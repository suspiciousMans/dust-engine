#![allow(dead_code)]
mod content;
mod era;
mod eraprops;
mod figures;
mod furnish;
mod models;
mod sim;
mod geom;
mod gfx;
mod inn;
mod palette;
mod scene;
mod target;
mod world;

use anyhow::Result;
use dust_engine::app::{App, Context, Game};
use dust_engine::glam::Vec3;
use dust_engine::pixel::{save_screenshot, CrtParams, CrtPass, PixelCanvas};
use dust_engine::sdl2::keyboard::Keycode;

use scene::{RoomDress, Scene, View};
use world::*;

struct Viewer {
    scene: Option<Scene>,
    low: Option<target::LowRes>,
    canvas: PixelCanvas,
    crt: Option<CrtPass>,
    quant: palette::Quantizer,
    pos: Vec3,
    yaw: f32,
    pitch: f32,
    col: Collision,
    t: f32,
    shot: Option<String>,
    frames: u32,
}

impl Viewer {
    fn new() -> Self {
        let at = std::env::var("HALFWAY_AT").ok().map(|s| {
            let v: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            Vec3::new(v[0], v[1], v[2])
        });
        let rad = |k: &str| std::env::var(k).ok().and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0).to_radians();
        Self {
            scene: None,
            low: None,
            canvas: PixelCanvas::new(palette::W as u32, palette::H as u32),
            crt: None,
            quant: palette::Quantizer::new(),
            pos: at.unwrap_or(Vec3::new(0.0, 0.0, 9.0)),
            yaw: rad("HALFWAY_YAW"),
            pitch: rad("HALFWAY_PITCH"),
            col: Collision::new(),
            t: 0.0,
            shot: std::env::var("HALFWAY_SHOT").ok(),
            frames: 0,
        }
    }
}

impl Game for Viewer {
    fn init(&mut self, ctx: &mut Context) -> Result<()> {
        let gl = ctx.gl();
        self.scene = Some(Scene::new(gl)?);
        self.low = Some(target::LowRes::new(gl, palette::W, palette::H)?);
        self.crt = Some(CrtPass::new(gl, palette::W as u32, palette::H as u32)?);
        Ok(())
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) -> Result<()> {
        let dt = dt.min(0.1);
        self.t += dt;
        let inp = &ctx.input;
        if self.shot.is_none() {
            ctx.platform.sdl.mouse().set_relative_mouse_mode(true);
            let (dx, dy) = inp.mouse_delta();
            self.yaw += dx as f32 * 0.003;
            self.pitch = (self.pitch - dy as f32 * 0.003).clamp(-1.4, 1.4);
            let (mut mx, mut mz) = (0.0f32, 0.0f32);
            if inp.is_key_down(Keycode::W) { mz += 1.0; }
            if inp.is_key_down(Keycode::S) { mz -= 1.0; }
            if inp.is_key_down(Keycode::D) { mx += 1.0; }
            if inp.is_key_down(Keycode::A) { mx -= 1.0; }
            let fwd = Vec3::new(self.yaw.sin(), 0.0, -self.yaw.cos());
            let right = Vec3::new(self.yaw.cos(), 0.0, self.yaw.sin());
            let step = (fwd * mz + right * mx) * 3.0 * dt;
            let from = dust_engine::glam::Vec2::new(self.pos.x, self.pos.z);
            let to = self.col.slide(from, from + dust_engine::glam::Vec2::new(step.x, step.z), level_of(self.pos.y), RADIUS);
            self.pos.x = to.x;
            self.pos.z = to.y;
            self.pos.y = floor_y(self.pos.x, self.pos.z, self.pos.y);
            if inp.just_pressed(Keycode::Escape) {
                ctx.should_quit = true;
            }
        }
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> Result<()> {
        let (w, h) = ctx.drawable_size();
        let gl = ctx.platform.gl.clone();
        let gl = &*gl;
        let v = View {
            eye: self.pos + Vec3::new(0.0, EYE, 0.0),
            yaw: self.yaw,
            pitch: self.pitch,
            fov: 74.0,
            aspect: palette::W as f32 / palette::H as f32,
            time: self.t,
            snap: [palette::W as f32, palette::H as f32],
            dress: [RoomDress::default(); 17],
            door_open: vec![0.0; OPENINGS.len()],
            storm: 0.5,
        };
        let low = self.low.as_mut().unwrap();
        low.bind(gl);
        self.scene.as_ref().unwrap().render(gl, &v);
        let rgba = low.read(gl).to_vec();
        self.quant.blit(&mut self.canvas, &rgba, palette::W, palette::H, 1.0);
        let crt = self.crt.as_mut().unwrap();
        crt.update(gl, &self.canvas, ctx.time.delta.min(0.1), 0.6);
        crt.present(gl, w, h, &CrtParams { time: self.t, curvature: 0.05, persistence: 0.5, ..CrtParams::default() });
        self.frames += 1;
        if let Some(path) = self.shot.clone() {
            if self.frames == 6 {
                save_screenshot(gl, w, h, std::path::Path::new(&path))?;
                ctx.should_quit = true;
            }
        }
        Ok(())
    }
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    App::run("HALFWAY", 1280, 720, Viewer::new())
}
