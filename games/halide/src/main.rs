//! HALIDE: a photographer, a fog forest, and the things nobody believes in.

mod audio;
mod game;
mod gfx;
mod models;
mod palette;
mod scene;
mod settings;
mod sim;
mod species;
mod story;
mod ui;
mod world;

#[cfg(test)]
mod tests;

use std::path::PathBuf;

use dust_engine::app::{App, Context, Game as EngineGame};
use dust_engine::glam::Vec2;
use dust_engine::input::NavDir;
use dust_engine::pixel::{save_screenshot, CrtParams, CrtPass, PixelCanvas};
use sdl2::controller::{Axis, Button};
use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::mouse::MouseButton;

use audio::AudioOut;
use game::{Ctl, Game, Screen};
use palette::Quantizer;
use scene::Scene;

#[derive(Default)]
struct Opts {
    shot: Option<PathBuf>,
    frames: u32,
    step: f32,
    day: Option<u32>,
    hour: Option<f32>,
    pos: Option<(f32, f32)>,
    yaw: Option<f32>,
    pitch: Option<f32>,
    screen: Option<String>,
    raise: bool,
    zoom: Option<f32>,
    flash: bool,
    demo: bool,
    mute: bool,
    fresh: bool,
    fog: Option<f32>,
}

fn parse_args() -> Opts {
    let mut o = Opts { frames: 30, step: 1.0 / 30.0, ..Default::default() };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut next = || args.next().unwrap_or_default();
        match a.as_str() {
            "--shot" => o.shot = Some(PathBuf::from(next())),
            "--frames" => o.frames = next().parse().unwrap_or(o.frames),
            "--step" => o.step = next().parse().unwrap_or(o.step),
            "--day" => o.day = next().parse().ok(),
            "--hour" => o.hour = next().parse().ok(),
            "--yaw" => o.yaw = next().parse().ok(),
            "--pitch" => o.pitch = next().parse().ok(),
            "--zoom" => o.zoom = next().parse().ok(),
            "--fog" => o.fog = next().parse().ok(),
            "--pos" => {
                let s = next();
                let mut it = s.split(',').filter_map(|v| v.parse::<f32>().ok());
                if let (Some(x), Some(z)) = (it.next(), it.next()) {
                    o.pos = Some((x, z));
                }
            }
            "--screen" => o.screen = Some(next()),
            "--raise" => o.raise = true,
            "--flash" => o.flash = true,
            "--demo" => o.demo = true,
            "--mute" => o.mute = true,
            "--fresh" => o.fresh = true,
            other => eprintln!("unknown argument {other}"),
        }
    }
    o
}

struct App2 {
    opts: Opts,
    canvas: PixelCanvas,
    crt: Option<CrtPass>,
    scene: Option<Scene>,
    quant: Quantizer,
    params: CrtParams,
    game: Game,
    audio: AudioOut,
    frame: u32,
    time: f32,
    rt_was: bool,
    lt_was: bool,
}

const PAD_LOOK: f32 = 2.6;

impl App2 {
    fn gather(&mut self, ctx: &Context, dt: f32) -> Ctl {
        let i = &ctx.input;
        let k = |c: Keycode| i.is_key_down(c);
        let kp = |c: Keycode| i.just_pressed(c);
        let mut c = Ctl::default();
        let p = &mut c.play;
        // Keyboard and mouse.
        let (mx, my) = i.mouse_delta();
        p.look = Vec2::new(mx as f32 * 0.0024, -(my as f32) * 0.0024);
        p.mv = Vec2::new((k(Keycode::D) as i32 - k(Keycode::A) as i32) as f32, (k(Keycode::W) as i32 - k(Keycode::S) as i32) as f32);
        p.run = k(Keycode::LShift) || k(Keycode::RShift);
        p.breath = p.run;
        p.crouch = kp(Keycode::C) || kp(Keycode::LCtrl);
        p.interact = kp(Keycode::E);
        p.raise = i.is_button_down(MouseButton::Right);
        p.shutter = i.button_just_pressed(MouseButton::Left);
        p.zoom = i.mouse_wheel().signum() as f32 + (kp(Keycode::R) as i32 - kp(Keycode::V) as i32) as f32;
        p.flash = kp(Keycode::F);
        p.lantern = kp(Keycode::L);
        p.whistle = kp(Keycode::Q);
        p.wait = k(Keycode::T);
        c.up = kp(Keycode::Up) || kp(Keycode::W);
        c.down = kp(Keycode::Down) || kp(Keycode::S);
        c.left = kp(Keycode::Left) || kp(Keycode::A);
        c.right = kp(Keycode::Right) || kp(Keycode::D);
        c.ok = kp(Keycode::Return) || kp(Keycode::KpEnter) || kp(Keycode::Space) || i.button_just_pressed(MouseButton::Left);
        c.back = kp(Keycode::Escape) || kp(Keycode::Backspace);
        c.pause = kp(Keycode::Escape) || kp(Keycode::P);
        c.journal = kp(Keycode::Tab) || kp(Keycode::J);
        c.alt = kp(Keycode::Tab);
        c.prev = kp(Keycode::Q);
        c.next = kp(Keycode::E);
        c.erase = kp(Keycode::X) || kp(Keycode::Delete);
        // Controller.
        if i.controller_connected() {
            let (sx, sy) = i.left_stick();
            if sx.abs() + sy.abs() > 0.0 {
                p.mv = Vec2::new(sx, -sy);
            }
            let (rx, ry) = i.right_stick();
            p.look += Vec2::new(rx * PAD_LOOK * dt, -ry * PAD_LOOK * 0.8 * dt);
            let pr = |b: Button| i.controller_just_pressed(b);
            let dn = |b: Button| i.controller_button_down(b);
            let lt = i.pad_axis(Axis::TriggerLeft) > 0.35;
            let rt = i.pad_axis(Axis::TriggerRight) > 0.5;
            p.raise |= lt;
            p.shutter |= rt && !self.rt_was;
            self.rt_was = rt;
            self.lt_was = lt;
            p.run |= dn(Button::LeftStick);
            p.breath |= dn(Button::A);
            p.interact |= pr(Button::A);
            p.crouch |= pr(Button::B);
            p.flash |= pr(Button::X);
            p.lantern |= pr(Button::Y);
            p.whistle |= pr(Button::DPadLeft);
            p.wait |= dn(Button::DPadDown);
            p.zoom += (pr(Button::RightShoulder) as i32 - pr(Button::LeftShoulder) as i32) as f32;
            c.up |= i.nav_just_pressed(NavDir::Up);
            c.down |= i.nav_just_pressed(NavDir::Down);
            c.left |= i.nav_just_pressed(NavDir::Left);
            c.right |= i.nav_just_pressed(NavDir::Right);
            c.ok |= pr(Button::A);
            c.back |= pr(Button::B);
            c.pause |= pr(Button::Start);
            c.journal |= pr(Button::Back);
            c.alt |= pr(Button::Y);
            c.prev |= pr(Button::LeftShoulder);
            c.next |= pr(Button::RightShoulder);
            c.erase |= pr(Button::X);
            c.pad = true;
        }
        ui::set_pad(c.pad && i.last_device() == dust_engine::input::Device::Controller);
        // Screenshot scripting.
        if self.opts.shot.is_some() {
            p.raise |= self.opts.raise;
            p.flash |= self.opts.flash && self.frame == 2;
        }
        c
    }

    fn setup_shot(&mut self) {
        let o = &self.opts;
        if o.screen.as_deref() == Some("title") {
            return;
        }
        let day = o.day.unwrap_or(1);
        self.game.settings.hints = true;
        self.game.debug_state(day, o.hour.unwrap_or(9.0), o.pos, o.yaw);
        if o.demo {
            self.game.debug_demo();
        }
        let sim = &mut self.game.sim;
        if let Some(p) = o.pitch {
            sim.player.pitch = p;
        }
        if let Some(z) = o.zoom {
            sim.cam.zoom = z;
            sim.cam.zoom_target = z;
        }
        if let Some(f) = o.fog {
            sim.fog = f;
        }
        match o.screen.as_deref() {
            Some("journal") => self.game.screen = Screen::Journal { tab: 0, sel: 0 },
            Some("album") => self.game.screen = Screen::Journal { tab: 1, sel: 0 },
            Some("tapes") => self.game.screen = Screen::Journal { tab: 2, sel: 0 },
            Some("map") => self.game.screen = Screen::Journal { tab: 3, sel: 0 },
            Some("pause") => self.game.screen = Screen::Pause(0),
            Some("settings") => self.game.screen = Screen::Settings { sel: 0, from_pause: false },
            Some("slots") => self.game.screen = Screen::Slots { new: true, sel: 0, note: String::new(), armed: false },
            Some("darkroom") => self.game.sim.phase = sim::Phase::Darkroom,
            Some("card") => self.game.sim.phase = sim::Phase::Card(1.0),
            Some("dialogue") => {
                self.game.sim.start_scene_when("wake");
            }
            Some("ending") => {
                self.game.sim.flags.set("end_witness", 1);
                self.game.sim.ending = Some(1);
                self.game.sim.phase = sim::Phase::Ending(1, 4.0);
                self.game.end_page = 2;
            }
            _ => {}
        }
    }
}

impl EngineGame for App2 {
    fn init(&mut self, ctx: &mut Context) -> anyhow::Result<()> {
        self.crt = Some(CrtPass::new(ctx.gl(), ui::W as u32, ui::H as u32)?);
        self.scene = Some(Scene::new(ctx.gl(), &self.game.sim, ui::W, ui::H)?);
        if self.opts.shot.is_none() {
            ctx.platform.sdl.mouse().set_relative_mouse_mode(true);
        }
        if self.opts.shot.is_some() {
            self.setup_shot();
        }
        self.audio.start_ambience();
        Ok(())
    }

    fn handle_event(&mut self, _ctx: &mut Context, _event: &Event) {}

    fn update(&mut self, ctx: &mut Context, dt: f32) -> anyhow::Result<()> {
        let dt = if self.opts.shot.is_some() { self.opts.step } else { dt.min(0.1) };
        self.time += dt;
        let ctl = self.gather(ctx, dt);
        self.game.update(&ctl, dt);
        for s in self.game.drain_sfx() {
            self.audio.play(s);
        }
        let (fog, night, hush) = self.game.mood();
        self.audio.master = self.game.settings.volume;
        self.audio.set_mood(fog, night, hush);
        self.audio.update();
        self.params.time = self.time;
        let bloom = if self.game.settings.bloom { 0.5 } else { 0.0 };
        self.params.bloom = bloom * (1.0 + 1.6 * self.game.glow());
        if self.game.quit {
            ctx.should_quit = true;
        }
        // The mouse is only captured while you are walking around.
        if self.opts.shot.is_none() {
            let want = matches!(self.game.screen, Screen::Play);
            ctx.platform.sdl.mouse().set_relative_mouse_mode(want);
        }
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> anyhow::Result<()> {
        let dt = if self.opts.shot.is_some() { 1.0 / 60.0 } else { ctx.time.delta.min(0.1) };
        if self.game.show_world() || !matches!(self.game.screen, Screen::Play) {
            if let Some(scene) = &mut self.scene {
                scene.render(ctx.gl(), &self.game.sim);
                let px = scene.target.read(ctx.gl());
                let (w, h) = (scene.target.w, scene.target.h);
                for y in 0..h {
                    for x in 0..w {
                        let i = ((y * w + x) * 4) as usize;
                        let c = self.quant.snap(x, y, [px[i], px[i + 1], px[i + 2]], 0.14);
                        self.canvas.set(x, y, c);
                    }
                }
            }
        } else {
            self.canvas.clear(palette::INK);
        }
        self.game.capture(&self.canvas);
        self.game.draw(&mut self.canvas);
        let (w, h) = ctx.drawable_size();
        let gl = ctx.gl();
        if let Some(crt) = &mut self.crt {
            crt.update(gl, &self.canvas, dt, self.params.persistence);
            crt.present(gl, w, h, &self.params);
        }
        self.frame += 1;
        if let Some(path) = &self.opts.shot {
            if self.frame >= self.opts.frames {
                save_screenshot(gl, w, h, path)?;
                println!("saved {}", path.display());
                ctx.should_quit = true;
            }
        }
        Ok(())
    }
}

fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let opts = parse_args();
    let persist = !opts.fresh && opts.shot.is_none();
    let game = Game::new(game::default_dir(), persist);
    let audio = AudioOut::new(!opts.mute && opts.shot.is_none(), game.settings.volume);
    let app = App2 {
        canvas: PixelCanvas::new(ui::W as u32, ui::H as u32),
        crt: None,
        scene: None,
        quant: Quantizer::new(),
        params: CrtParams { curvature: 0.05, scanline: 0.32, vignette: 0.42, noise: 0.04, flicker: 0.015, persistence: 0.3, ..CrtParams::default() },
        game,
        audio,
        frame: 0,
        time: 0.0,
        rt_was: false,
        lt_was: false,
        opts,
    };
    App::run("HALIDE", 1280, 720, app)
}
