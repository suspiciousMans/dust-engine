mod camera;
mod defs;
mod gfx;
mod light;
mod map;
mod models;
mod scene;
mod sim;

use anyhow::Result;
use dust_engine::app::{App, Context, Game};
use dust_engine::glam::Vec2;
use dust_engine::renderer::{BloomSettings, PostParams, Renderer};

use camera::Rig;
use defs::*;
use scene::{Overlay, Scene};
use sim::Town;

const BLOOM: BloomSettings = BloomSettings { threshold: 0.8, knee: 0.25, intensity: 0.7, iterations: 2 };

struct Game0 {
    scene: Option<Scene>,
    renderer: Option<Renderer>,
    town: Town,
    rig: Rig,
    t: f32,
    shot: Option<String>,
    frames: u32,
}

impl Game for Game0 {
    fn init(&mut self, ctx: &mut Context) -> Result<()> {
        let gl = ctx.gl();
        let mut s = Scene::new(gl)?;
        s.warm(gl, &self.town);
        self.scene = Some(s);
        let mut r = Renderer::new(gl, ctx.drawable_size(), 0.5, gfx::POST_FRAG)?;
        r.set_bloom(gl, Some(BLOOM));
        self.renderer = Some(r);
        Ok(())
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) -> Result<()> {
        self.t += dt;
        self.town.step(dt.min(0.1) * 4.0);
        self.frames += 1;
        if self.frames > 40 && self.shot.is_some() {
            ctx.should_quit = true;
        }
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> Result<()> {
        let size = ctx.drawable_size();
        let gl = ctx.platform.gl.clone();
        let gl = &*gl;
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let cam = self.rig.pose(&self.town.map);
        let mut r = self.renderer.take().unwrap();
        r.resize_if_needed(gl, size)?;
        r.set_time(self.t);
        r.begin_scene(gl);
        let sc = self.scene.as_mut().unwrap();
        sc.anim = self.t;
        sc.gfx.upload_light(gl, &self.town);
        sc.render(gl, &self.town, &cam, (size.0 as f32 * 0.5, size.1 as f32 * 0.5), aspect, &Overlay::default());
        r.present(gl, size, &PostParams { color_levels: 30.0, dither_strength: 1.0, tint_color: [0.0; 3], tint_strength: 0.0 });
        self.renderer = Some(r);
        if self.frames == 38 {
            if let Some(path) = &self.shot {
                let (w, h) = (size.0 as usize, size.1 as usize);
                let mut buf = vec![0u8; w * h * 4];
                unsafe {
                    use dust_engine::glow::HasContext;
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
                image::save_buffer(path, &flipped, w as u32, h as u32, image::ColorType::Rgba8).ok();
            }
        }
        Ok(())
    }
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let mut town = Town::new();
    town.skip_guide();
    town.pop = 24;
    town.stock.set(Res::Timber, 400.0);
    town.stock.set(Res::Stone, 200.0);
    town.stock.set(Res::Iron, 100.0);
    town.night = 4;
    let mut near = |k: Kind, x: i32, z: i32, town: &mut Town| {
        for r in 0..8i32 {
            for dz in -r..=r {
                for dx in -r..=r {
                    if town.place(k, x + dx, z + dz).is_ok() {
                        for _ in 0..300 { town.step(0.1); }
                        return;
                    }
                }
            }
        }
    };
    near(Kind::Lamp, 24, 41, &mut town);
    near(Kind::Lamp, 38, 36, &mut town);
    near(Kind::Cabin, 35, 44, &mut town);
    near(Kind::Cabin, 27, 45, &mut town);
    near(Kind::Woodcutter, 22, 41, &mut town);
    near(Kind::Lamplighter, 34, 38, &mut town);
    near(Kind::Tavern, 29, 37, &mut town);
    near(Kind::Storehouse, 38, 42, &mut town);
    near(Kind::Cellar, 31, 46, &mut town);
    near(Kind::Chapel, 25, 36, &mut town);
    near(Kind::WatchPost, 36, 40, &mut town);
    near(Kind::Lamp, 20, 43, &mut town);
    let hearth = Vec2::new((town.map.hearth.0 as f32 + 1.5) * 2.0, (town.map.hearth.1 as f32 + 1.5) * 2.0);
    let mut rig = Rig::new(hearth);
    rig.yaw = 0.35;
    rig.dist = std::env::var("BS_DIST").ok().and_then(|v| v.parse().ok()).unwrap_or(30.0);
    rig.pitch = 0.8;
    let shot = std::env::var("BS_SHOT").ok();
    App::run("BLACKSEAM", 1280, 720, Game0 { scene: None, renderer: None, town, rig, t: 0.0, shot, frames: 0 })
}
