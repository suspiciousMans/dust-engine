#![allow(dead_code)]
mod era;
mod geom;
mod gfx;
mod inn;
mod scene;
mod world;

use anyhow::Result;
use dust_engine::app::{App, Context, Game};
use dust_engine::glam::Vec3;
use dust_engine::glow::{self, HasContext};
use dust_engine::renderer::{BloomSettings, PostParams, Renderer};
use dust_engine::sdl2::keyboard::Keycode;

use scene::{RoomDress, Scene, View};
use world::*;

struct Viewer {
    scene: Option<Scene>,
    renderer: Option<Renderer>,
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
            renderer: None,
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
        let mut r = Renderer::new(gl, ctx.drawable_size(), 0.5, gfx::POST_FRAG)?;
        r.set_bloom(gl, Some(BloomSettings { threshold: 0.8, knee: 0.2, intensity: 0.5, iterations: 2 }));
        self.renderer = Some(r);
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
        let size = ctx.drawable_size();
        let gl = ctx.platform.gl.clone();
        let gl = &*gl;
        let mut r = self.renderer.take().unwrap();
        r.resize_if_needed(gl, size)?;
        r.set_time(self.t);
        r.begin_scene(gl);
        let internal = ((size.0 as f32 * 0.5).round(), (size.1 as f32 * 0.5).round());
        let v = View {
            eye: self.pos + Vec3::new(0.0, EYE, 0.0),
            yaw: self.yaw,
            pitch: self.pitch,
            fov: 70.0,
            aspect: size.0 as f32 / size.1.max(1) as f32,
            time: self.t,
            snap: [internal.0, internal.1],
            dress: [RoomDress::default(); 17],
            door_open: vec![0.0; OPENINGS.len()],
            storm: 0.5,
        };
        self.scene.as_ref().unwrap().render(gl, &v);
        r.present(gl, size, &PostParams { color_levels: 32.0, dither_strength: 1.0, tint_color: [0.0; 3], tint_strength: 0.0 });
        self.renderer = Some(r);
        self.frames += 1;
        if let Some(path) = self.shot.clone() {
            if self.frames == 4 {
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
                image::save_buffer(&path, &flipped, w as u32, h as u32, image::ColorType::Rgba8).ok();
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
