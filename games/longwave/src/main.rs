//! LONGWAVE: first-person climb of a radio mast in a storm.

mod audio;
mod bot;
mod game;
mod palette;
mod prims;
mod render;
mod settings;
mod sim;
mod slots;
mod story;
mod tasks;
mod ui;
mod view;
mod world;

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;

use dust_engine::app::{App, Context, Game as EngineGame};
use dust_engine::glam::{Vec2, Vec3};
use dust_engine::input::{Device, NavDir};
use dust_engine::pixel::{save_screenshot, CrtPass, PixelCanvas};
use dust_engine::sdl2::controller::{Axis, Button};
use dust_engine::sdl2::event::Event;
use dust_engine::sdl2::keyboard::Keycode as K;
use dust_engine::sdl2::mouse::MouseButton;

use game::{Frame, Game, Menu, Screen};
use palette::{H, W};

#[derive(Default)]
struct Opts {
    shot: Option<PathBuf>,
    frames: u32,
    step: f32,
    phase: Option<String>,
    landing: Option<usize>,
    tapes: Option<u16>,
    ending: Option<String>,
    pos: Option<Vec3>,
    yaw: Option<f32>,
    pitch: Option<f32>,
    bot: f32,
    mute: bool,
    flags: Vec<String>,
    gust: bool,
}

fn parse_args() -> Opts {
    let mut o = Opts { frames: 30, step: 1.0 / 60.0, ..Default::default() };
    let mut a = std::env::args().skip(1);
    while let Some(k) = a.next() {
        let mut v = || a.next().unwrap_or_default();
        match k.as_str() {
            "--shot" => o.shot = Some(PathBuf::from(v())),
            "--frames" => o.frames = v().parse().unwrap_or(30),
            "--step" => o.step = v().parse().unwrap_or(1.0 / 60.0),
            "--phase" => o.phase = Some(v()),
            "--landing" => o.landing = v().parse().ok(),
            "--tapes" => o.tapes = v().parse().ok(),
            "--ending" => o.ending = Some(v()),
            "--pos" => {
                let p: Vec<f32> = v().split(',').filter_map(|s| s.parse().ok()).collect();
                if p.len() == 3 {
                    o.pos = Some(Vec3::new(p[0], p[1], p[2]));
                }
            }
            "--yaw" => o.yaw = v().parse().ok(),
            "--pitch" => o.pitch = v().parse().ok(),
            "--bot" => o.bot = v().parse().unwrap_or(0.0),
            "--flags" => o.flags = v().split(',').map(String::from).collect(),
            "--mute" => o.mute = true,
            "--gust" => o.gust = true,
            other => eprintln!("unknown argument {other}"),
        }
    }
    o
}

struct Shell {
    opts: Opts,
    canvas: PixelCanvas,
    crt: Option<CrtPass>,
    game: Game,
    audio: audio::Audio,
    frame: u32,
    time: f32,
}

impl Shell {
    fn gather(&mut self, ctx: &Context) -> Frame {
        let i = &ctx.input;
        let mut f = Frame::default();
        let kd = |k: K| i.is_key_down(k);
        let kp = |k: K| i.just_pressed(k);
        let pad_on = i.controller_connected();
        f.pad = i.last_device() == Device::Controller;
        let s = &mut f.sim;
        // Walk.
        let mut mv = Vec2::new((kd(K::D) as i32 - kd(K::A) as i32) as f32, (kd(K::W) as i32 - kd(K::S) as i32) as f32);
        // Look.
        let (dx, dy) = i.mouse_delta();
        let mut look = Vec2::new(dx as f32 * 0.0022, -(dy as f32) * 0.0022);
        s.l = i.button_just_pressed(MouseButton::Left);
        s.r = i.button_just_pressed(MouseButton::Right);
        s.l_held = i.is_button_down(MouseButton::Left);
        s.r_held = i.is_button_down(MouseButton::Right);
        s.brace = kd(K::Space);
        s.mantle = kp(K::Space);
        s.use_ = kp(K::E);
        s.use_held = kd(K::E);
        s.clip = kp(K::C);
        s.release = kp(K::Q);
        s.sprint = kd(K::LShift);
        s.lamp = kp(K::F);
        s.radio = kp(K::R);
        s.confirm = kp(K::E) || kp(K::Return);
        s.dirs = [kp(K::Up), kp(K::Down), kp(K::Left), kp(K::Right)];
        s.nav = (kp(K::S) || kp(K::Down)) as i32 - (kp(K::W) || kp(K::Up)) as i32;
        let mut m = Menu {
            up: kp(K::W) || kp(K::Up),
            down: kp(K::S) || kp(K::Down),
            left: kp(K::A) || kp(K::Left),
            right: kp(K::D) || kp(K::Right),
            confirm: kp(K::Return) || kp(K::Space) || kp(K::KpEnter),
            back: kp(K::Escape) || kp(K::Backspace),
            start: kp(K::Escape),
            journal: kp(K::Tab),
            skip: kp(K::Backspace),
            del: kp(K::X) || kp(K::Delete),
        };
        if pad_on {
            let (lx, ly) = i.left_stick();
            let (rx, ry) = i.right_stick();
            mv += Vec2::new(lx, ly);
            look += Vec2::new(rx, -ry) * 0.045;
            s.stick = Vec2::new(lx, ly);
            let lt = i.pad_axis(Axis::TriggerLeft) > 0.5;
            let rt = i.pad_axis(Axis::TriggerRight) > 0.5;
            let b = |x: Button| i.controller_button_down(x);
            let bp = |x: Button| i.controller_just_pressed(x);
            s.l |= bp(Button::LeftShoulder);
            s.r |= bp(Button::RightShoulder);
            s.l_held |= b(Button::LeftShoulder) || lt;
            s.r_held |= b(Button::RightShoulder) || rt;
            s.brace |= b(Button::A);
            s.mantle |= bp(Button::A);
            s.use_ |= bp(Button::X);
            s.use_held |= b(Button::X);
            s.confirm |= bp(Button::X) || bp(Button::A);
            s.clip |= bp(Button::Y);
            s.release |= bp(Button::B);
            s.sprint |= b(Button::LeftStick);
            let task = self.game.sim.task.is_some();
            let (up, down, left, right) = (i.nav_just_pressed(NavDir::Up), i.nav_just_pressed(NavDir::Down), i.nav_just_pressed(NavDir::Left), i.nav_just_pressed(NavDir::Right));
            if task {
                s.dirs = [s.dirs[0] || up, s.dirs[1] || down, s.dirs[2] || left, s.dirs[3] || right];
            } else {
                s.lamp |= up;
                s.radio |= down;
            }
            if self.game.sim.dlg.is_some() {
                s.nav += down as i32 - up as i32;
            }
            m.up |= up;
            m.down |= down;
            m.left |= left;
            m.right |= right;
            m.confirm |= bp(Button::A);
            m.back |= bp(Button::B);
            m.start |= bp(Button::Start);
            m.journal |= bp(Button::Back);
            m.skip |= bp(Button::RightStick);
            m.del |= bp(Button::X);
        }
        s.mv = if mv.length() > 1.0 { mv.normalize() } else { mv };
        s.look = look;
        f.menu = m;
        f
    }
}

impl EngineGame for Shell {
    fn init(&mut self, ctx: &mut Context) -> anyhow::Result<()> {
        self.crt = Some(CrtPass::new(ctx.gl(), W as u32, H as u32)?);
        if self.opts.shot.is_some() {
            self.setup_shot();
        }
        Ok(())
    }

    fn handle_event(&mut self, _ctx: &mut Context, _event: &Event) {}

    fn update(&mut self, ctx: &mut Context, dt: f32) -> anyhow::Result<()> {
        let dt = if self.opts.shot.is_some() { self.opts.step } else { dt.min(0.1) };
        self.time += dt;
        let capture = self.game.mouse_captured() && self.opts.shot.is_none();
        ctx.platform.sdl.mouse().set_relative_mouse_mode(capture);
        ctx.platform.sdl.mouse().show_cursor(!capture && self.opts.shot.is_none());
        let frame = self.gather(ctx);
        self.game.update(dt, &frame);
        for e in self.game.events.drain(..) {
            self.audio.on_event(&e);
        }
        for e in self.game.sim.events.drain(..) {
            self.audio.on_event(&e);
        }
        self.audio.set_volume(self.game.settings.volume);
        let paused = self.game.screen != Screen::Play;
        let sim = if matches!(self.game.screen, Screen::Title | Screen::Slots { .. }) { None } else { Some(&self.game.sim) };
        self.audio.update(sim, paused);
        if self.game.quit {
            ctx.should_quit = true;
        }
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> anyhow::Result<()> {
        let dt = if self.opts.shot.is_some() { 1.0 / 60.0 } else { ctx.time.delta.min(0.1) };
        self.game.render(&mut self.canvas);
        let mut p = palette::crt();
        p.time = self.time;
        p.bloom = if self.game.settings.bloom { self.game.bloom() } else { 0.0 };
        let (w, h) = ctx.drawable_size();
        let gl = ctx.gl();
        if let Some(crt) = &mut self.crt {
            crt.update(gl, &self.canvas, dt, p.persistence);
            crt.present(gl, w, h, &p);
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

impl Shell {
    fn setup_shot(&mut self) {
        let g = &mut self.game;
        let o = &self.opts;
        let begin_play = |g: &mut Game| {
            g.sim = sim::Sim::new(g.story.clone());
            g.sim.begin();
            g.screen = Screen::Play;
        };
        if let Some(l) = o.landing {
            let mut sim = sim::Sim::new(g.story.clone());
            let sv = sim::Save { landing: l, tasks_done: l, tut_done: true, max_y: world::LANDINGS[l.min(7)], tapes: o.tapes.unwrap_or(0), ..Default::default() };
            sim.apply_save(&sv);
            g.sim = sim;
            g.screen = Screen::Play;
        }
        match o.phase.as_deref() {
            Some("play") | None if o.landing.is_none() && o.phase.is_some() => begin_play(g),
            Some("title") => g.screen = Screen::Title,
            Some("slots") => g.screen = Screen::Slots { new: false },
            Some("settings") => g.screen = Screen::Settings,
            Some("controls") => g.screen = Screen::Controls,
            Some("pause") => {
                if o.landing.is_none() {
                    begin_play(g);
                }
                g.screen = Screen::Pause;
            }
            Some("journal") => {
                if o.landing.is_none() {
                    begin_play(g);
                }
                g.sim.tapes = o.tapes.unwrap_or(0b101011);
                g.sim.logs = 0b1011;
                g.screen = Screen::Journal;
            }
            Some("ending") => {
                begin_play(g);
                let key = o.ending.clone().unwrap_or_else(|| "stay".into());
                for (k, v) in [("chorus", "end_chorus"), ("turned", "turn_back"), ("silence", "end_silence"), ("stay", "end_stay"), ("teague", "end_teague"), ("again", "end_again")] {
                    if key == k {
                        g.sim.flags.set(v, 1);
                    }
                }
                if key == "silence_saved" {
                    for f in ["end_silence", "fleet_warned", "lamp"] {
                        g.sim.flags.set(f, 1);
                    }
                }
                g.sim.begin_ending();
                g.screen = Screen::Ending;
                g.page = 99;
            }
            _ => {}
        }
        if g.screen == Screen::Play {
            for f in &o.flags {
                g.sim.flags.set(f, 1);
            }
            if let Some(p) = o.pos {
                g.sim.pos = p;
            }
            if let Some(y) = o.yaw {
                g.sim.yaw = y;
            }
            if let Some(p) = o.pitch {
                g.sim.pitch = p;
            }
            if o.bot > 0.0 {
                let mut b = bot::Bot::new();
                let dt = 1.0 / 30.0;
                let mut t = 0.0;
                while t < o.bot {
                    let inp = b.drive(&mut g.sim, dt);
                    g.sim.step(&inp, dt);
                    g.sim.events.clear();
                    t += dt;
                }
            }
            if o.gust {
                g.sim.gust = 1.0;
            }
        }
    }
}

fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let opts = parse_args();
    let shot = opts.shot.is_some();
    let story = Arc::new(story::Story::load()?);
    let audio = audio::Audio::new(opts.mute || shot);
    let shell = Shell { canvas: PixelCanvas::new(W as u32, H as u32), crt: None, game: Game::new(story, !shot), audio, frame: 0, time: 0.0, opts };
    App::run("LONGWAVE", 1280, 800, shell)
}
