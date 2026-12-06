//! SMALL HOURS: run an all-night diner at the edge of Harrow Falls.

mod furnish;
mod geo;
mod items;
mod cast;
mod chars;
mod props;
mod music;
mod sim;
mod story;
mod gfx;
mod layout;
mod scene;
mod shell;

use anyhow::Result;
use dust_engine::app::{App, Context, Game};
use dust_engine::glam::Vec3;
use dust_engine::renderer::{BloomSettings, PostParams, Renderer};
use dust_engine::sdl2::keyboard::Keycode;

use scene::{Cam, Mood, Scene};

struct Hours {
    scene: Option<Scene>,
    renderer: Option<Renderer>,
    pos: Vec3,
    yaw: f32,
    pitch: f32,
    time: f32,
    shot: Option<std::path::PathBuf>,
    frames: u32,
}

impl Hours {
    fn new() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let mut pos = Vec3::new(1.0, layout::EYE, -1.6);
        let mut yaw = 0.0;
        let mut pitch = 0.0;
        let mut shot = None;
        let mut i = 1;
        while i < args.len() {
            match args[i].as_str() {
                "--shot" => {
                    shot = Some(std::path::PathBuf::from(&args[i + 1]));
                    i += 1;
                }
                "--at" => {
                    let v: Vec<f32> = args[i + 1].split(',').map(|s| s.parse().unwrap()).collect();
                    pos = Vec3::new(v[0], v.get(3).copied().unwrap_or(layout::EYE), v[1]);
                    yaw = v[2].to_radians();
                    i += 1;
                }
                "--pitch" => {
                    pitch = args[i + 1].parse::<f32>().unwrap().to_radians();
                    i += 1;
                }
                _ => {}
            }
            i += 1;
        }
        Self { scene: None, renderer: None, pos, yaw, pitch, time: 0.0, shot, frames: 0 }
    }
}

impl Game for Hours {
    fn init(&mut self, ctx: &mut Context) -> Result<()> {
        let gl = ctx.gl();
        self.scene = Some(Scene::new(gl)?);
        let mut r = Renderer::new(gl, ctx.drawable_size(), 216.0 / ctx.drawable_size().1 as f32, gfx::POST_FRAG)?;
        r.set_bloom(gl, Some(BloomSettings { threshold: 0.72, knee: 0.2, intensity: 0.6, iterations: 2 }));
        self.renderer = Some(r);
        Ok(())
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) -> Result<()> {
        self.time += dt;
        let inp = &ctx.input;
        let fwd = Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos());
        let right = Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin());
        let mut mv = Vec3::ZERO;
        if inp.is_key_down(Keycode::W) { mv += fwd; }
        if inp.is_key_down(Keycode::S) { mv -= fwd; }
        if inp.is_key_down(Keycode::D) { mv += right; }
        if inp.is_key_down(Keycode::A) { mv -= right; }
        self.pos += mv * 3.0 * dt;
        let (dx, dy) = inp.mouse_delta();
        self.yaw -= dx as f32 * 0.003;
        self.pitch = (self.pitch - dy as f32 * 0.003).clamp(-1.4, 1.4);
        if self.shot.is_some() {
            self.frames += 1;
        } else {
            ctx.platform.sdl.mouse().set_relative_mouse_mode(true);
        }
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> Result<()> {
        let size = ctx.drawable_size();
        let gl = ctx.platform.gl.clone();
        let gl = &*gl;
        let k = 216.0 / size.1 as f32;
        let internal = ((size.0 as f32 * k).round(), 216.0);
        let mut r = self.renderer.take().unwrap();
        r.set_resolution_scale(k);
        r.resize_if_needed(gl, size)?;
        r.set_time(self.time);
        r.begin_scene(gl);
        let dir = Vec3::new(-self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), -self.yaw.cos() * self.pitch.cos());
        let cam = Cam { eye: self.pos, target: self.pos + dir, fov: 66.0 };
        self.scene.as_ref().unwrap().render(gl, &cam, size, internal, &Mood { time: self.time, ..Default::default() });
        r.present(gl, size, &PostParams { color_levels: 0.0, dither_strength: 1.0, tint_color: [0.0; 3], tint_strength: 0.0 });
        self.renderer = Some(r);
        if let Some(path) = self.shot.clone() {
            if self.frames == 40 {
                save_shot(gl, size, &path);
                ctx.should_quit = true;
            }
        }
        Ok(())
    }
}

fn save_shot(gl: &dust_engine::glow::Context, size: (u32, u32), path: &std::path::Path) {
    use dust_engine::glow::HasContext;
    let (w, h) = (size.0 as usize, size.1 as usize);
    let mut buf = vec![0u8; w * h * 4];
    unsafe {
        gl.bind_framebuffer(dust_engine::glow::FRAMEBUFFER, None);
        gl.read_buffer(dust_engine::glow::BACK);
        gl.pixel_store_i32(dust_engine::glow::PACK_ALIGNMENT, 1);
        gl.read_pixels(0, 0, w as i32, h as i32, dust_engine::glow::RGBA, dust_engine::glow::UNSIGNED_BYTE, dust_engine::glow::PixelPackData::Slice(&mut buf));
    }
    let mut flipped = vec![0u8; buf.len()];
    for row in 0..h {
        let src = &buf[row * w * 4..(row + 1) * w * 4];
        let dst = (h - 1 - row) * w * 4;
        flipped[dst..dst + w * 4].copy_from_slice(src);
    }
    let _ = image::save_buffer(path, &flipped, w as u32, h as u32, image::ColorType::Rgba8);
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    App::run("Small Hours", 1280, 720, Hours::new())
}
