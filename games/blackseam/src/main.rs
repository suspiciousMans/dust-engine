//! BLACKSEAM: rebuild a mining town in the dark, one lantern at a time.

mod art;
mod audio;
mod defs;
mod game;
mod input;
mod kit;
mod light;
mod map;
mod palette;
mod pen;
mod settings;
mod sim;
mod slots;
mod sprites;
mod story;
mod ui;
#[cfg(test)]
mod tests;

use std::path::PathBuf;

use dust_engine::app::{App, Context, Game as EngineGame};
use dust_engine::input::{Device, NavDir};
use dust_engine::pixel::{save_screenshot, CrtPass, PixelCanvas};
use glam::Vec2;
use sdl2::controller::{Axis, Button};
use sdl2::event::Event;
use sdl2::keyboard::Keycode;

use game::Game;
use input::{Input, Key};
use palette::{H, W};

struct Opts {
    shot: Option<PathBuf>,
    frames: u32,
    step: f32,
    night: Option<u32>,
    phase: Option<String>,
    nosound: bool,
    focus: Option<(i32, i32)>,
    build: Option<String>,
    ending: Option<usize>,
    page: usize,
    play: bool,
}

fn parse_args() -> Opts {
    let mut o = Opts { shot: None, frames: 120, step: 1.0 / 60.0, night: None, phase: None, nosound: false, focus: None, build: None, ending: None, page: 0, play: false };
    let mut a = std::env::args().skip(1);
    while let Some(x) = a.next() {
        match x.as_str() {
            "--shot" => o.shot = a.next().map(PathBuf::from),
            "--frames" => o.frames = a.next().and_then(|v| v.parse().ok()).unwrap_or(o.frames),
            "--step" => o.step = a.next().and_then(|v| v.parse().ok()).unwrap_or(o.step),
            "--night" => o.night = a.next().and_then(|v| v.parse().ok()),
            "--phase" => o.phase = a.next(),
            "--nosound" => o.nosound = true,
            "--focus" => {
                let v: Vec<i32> = a.next().unwrap_or_default().split(',').filter_map(|s| s.parse().ok()).collect();
                if v.len() == 2 {
                    o.focus = Some((v[0], v[1]));
                }
            }
            "--build" => o.build = a.next(),
            "--ending" => o.ending = a.next().and_then(|v| v.parse().ok()),
            "--page" => o.page = a.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--play" => o.play = true,
            other => eprintln!("unknown argument {other}"),
        }
    }
    o
}

const KEYS: &[(Keycode, Key)] = &[
    (Keycode::Up, Key::Up),
    (Keycode::W, Key::Up),
    (Keycode::Down, Key::Down),
    (Keycode::S, Key::Down),
    (Keycode::Left, Key::Left),
    (Keycode::A, Key::Left),
    (Keycode::Right, Key::Right),
    (Keycode::D, Key::Right),
    (Keycode::Return, Key::Enter),
    (Keycode::KpEnter, Key::Enter),
    (Keycode::Backspace, Key::Back),
    (Keycode::Escape, Key::Esc),
    (Keycode::Space, Key::Act),
    (Keycode::Tab, Key::Alt),
    (Keycode::Q, Key::Prev),
    (Keycode::E, Key::Next),
    (Keycode::LShift, Key::Fast),
    (Keycode::RShift, Key::Fast),
    (Keycode::N, Key::Notes),
    (Keycode::Delete, Key::Demolish),
    (Keycode::X, Key::Demolish),
    (Keycode::F, Key::Fuel),
    (Keycode::C, Key::Call),
    (Keycode::M, Key::Map),
    (Keycode::O, Key::Offer),
    (Keycode::Num1, Key::Digit(1)),
    (Keycode::Num2, Key::Digit(2)),
    (Keycode::Num3, Key::Digit(3)),
    (Keycode::Num4, Key::Digit(4)),
];

const PAD: &[(Button, Key)] = &[
    (Button::A, Key::Enter),
    (Button::B, Key::Back),
    (Button::X, Key::Act),
    (Button::Y, Key::Alt),
    (Button::LeftShoulder, Key::Prev),
    (Button::RightShoulder, Key::Next),
    (Button::Start, Key::Esc),
    (Button::Back, Key::Notes),
    (Button::LeftStick, Key::Call),
    (Button::RightStick, Key::Offer),
];

struct Shell {
    opts: Opts,
    canvas: PixelCanvas,
    crt: Option<CrtPass>,
    game: Game,
    art: art::Art,
    audio: audio::AudioOut,
    frame: u32,
    time: f32,
    rt_was: bool,
    win: (u32, u32),
}

impl Shell {
    fn gather(&mut self, ctx: &Context) -> Input {
        let i = &ctx.input;
        let mut inp = Input::default();
        let push = |v: &mut Vec<Key>, k: Key| {
            if !v.contains(&k) {
                v.push(k);
            }
        };
        for &(code, k) in KEYS {
            if i.just_pressed(code) {
                push(&mut inp.pressed, k);
            }
            if i.is_key_down(code) {
                push(&mut inp.held, k);
            }
        }
        inp.pad = i.last_device() == Device::Controller;
        if i.controller_connected() {
            for &(b, k) in PAD {
                if i.controller_just_pressed(b) {
                    push(&mut inp.pressed, k);
                }
                if i.controller_button_down(b) {
                    push(&mut inp.held, k);
                }
            }
            for (d, k, b) in [(NavDir::Up, Key::Up, Button::DPadUp), (NavDir::Down, Key::Down, Button::DPadDown), (NavDir::Left, Key::Left, Button::DPadLeft), (NavDir::Right, Key::Right, Button::DPadRight)] {
                if i.nav_just_pressed(d) {
                    push(&mut inp.pressed, k);
                }
                if i.controller_button_down(b) {
                    push(&mut inp.held, k);
                }
            }
            let (sx, sy) = i.left_stick();
            inp.stick = Vec2::new(sx, sy);
            let rt = i.pad_axis(Axis::TriggerRight) > 0.5;
            if rt {
                push(&mut inp.held, Key::Fast);
            }
            self.rt_was = rt;
        }
        // Mouse, in canvas pixels.
        let (mx, my) = i.mouse_pos();
        if let Some(crt) = &self.crt {
            if let Some((x, y)) = crt.window_to_canvas(self.win.0, self.win.1, mx as f32, my as f32) {
                inp.mouse = Some(Vec2::new(x, y));
            }
        }
        inp.click = i.button_just_pressed(sdl2::mouse::MouseButton::Left);
        inp.rclick = i.button_just_pressed(sdl2::mouse::MouseButton::Right);
        inp.wheel = i.mouse_wheel() as f32;
        inp
    }

    fn setup_shot(&mut self) {
        let g = &mut self.game;
        if let Some(p) = self.opts.phase.clone() {
            match p.as_str() {
                "title" => {}
                "dialogue" => {
                    g.new_game(1);
                    g.update(0.1, &Input::default());
                    g.update(1.0, &Input::default());
                }
                "report" => {
                    g.new_game(1);
                    g.town.skip_guide();
                    g.town.triggers.clear();
                    g.screen = game::Screen::Report { t: 3.0 };
                    g.town.report.kills = 7;
                }
                "ledger" => {
                    g.new_game(1);
                    g.town.triggers.clear();
                    g.screen = game::Screen::Ledger { page: 0, scroll: 0 };
                }
                "build" => {
                    g.new_game(1);
                    g.town.skip_guide();
                    g.town.triggers.clear();
                    g.runner = None;
                    g.tool = game::Tool::Build;
                    g.banner = 0.0;
                }
                "play" => {
                    g.new_game(1);
                    g.town.skip_guide();
                    g.runner = None;
                    g.town.triggers.clear();
                }
                "demo" => {
                    g.new_game(1);
                    g.town.skip_guide();
                    g.runner = None;
                    g.town.triggers.clear();
                    g.town.night = 12;
                    for r in defs::ALL_RES {
                        g.town.stock.set(r, 200.0);
                    }
                    let (hx, hz) = (g.town.map.hearth.0 as i32, g.town.map.hearth.1 as i32);
                    use defs::Kind::*;
                    let spots = [(Lamp, -5, 4), (Lantern, 5, 4), (Cabin, -9, 0), (Tenement, -9, 4), (Woodcutter, 6, -4), (Quarry, 10, 0), (Smelter, 10, 4), (Cellar, -3, 6), (Chandlery, 3, 7), (Tavern, -6, -4), (Chapel, 2, -6), (WatchPost, 8, 8), (BellTower, -8, 8), (Beacon, 13, 6), (Storehouse, 6, 6), (Lamplighter, -2, 4)];
                    for (k, dx, dz) in spots {
                        g.town.stock.add(defs::Res::Timber, 100.0);
                        for _ in 0..3 {
                            g.town.step(2.0);
                        }
                        let r = g.town.place(k, hx + dx, hz + dz);
                        if let Ok(id) = r {
                            if let Some(b) = g.town.building_mut(id) {
                                b.progress = 1.0;
                                b.fuel = 20.0;
                                b.lit = true;
                                b.glow = 1.0;
                            }
                        } else {
                            eprintln!("demo: {k:?} {r:?}");
                        }
                        g.town.step(1.0);
                    }
                    g.town.pop = 24;
                }
                _ => {}
            }
        }
        if let Some(n) = self.opts.night {
            let _ = n;
        }
        if let Some((x, z)) = self.opts.focus {
            g.focus(x, z);
        }
    }
}

impl EngineGame for Shell {
    fn init(&mut self, ctx: &mut Context) -> anyhow::Result<()> {
        self.crt = Some(CrtPass::new(ctx.gl(), W as u32, H as u32)?);
        ctx.platform.sdl.mouse().show_cursor(true);
        if self.opts.shot.is_some() {
            self.setup_shot();
        }
        Ok(())
    }

    fn handle_event(&mut self, _ctx: &mut Context, _event: &Event) {}

    fn update(&mut self, ctx: &mut Context, dt: f32) -> anyhow::Result<()> {
        let dt = if self.opts.shot.is_some() { self.opts.step } else { dt.min(0.1) };
        self.time += dt;
        self.win = ctx.drawable_size();
        let input = self.gather(ctx);
        kit::set_pad_prompts(input.pad);
        self.game.update(dt, &input);
        self.audio.set_volume(self.game.settings.volume);
        for s in std::mem::take(&mut self.game.sfx) {
            self.audio.start_ambience();
            self.audio.play(s);
        }
        self.audio.set_tension(self.game.tension());
        self.audio.update();
        if self.game.quit {
            ctx.should_quit = true;
        }
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> anyhow::Result<()> {
        ui::draw(&mut self.canvas, &self.game, &mut self.art);
        let mut p = palette::crt();
        let st = &self.game.settings;
        if !st.crt {
            p.curvature = 0.0;
            p.scanline = 0.0;
            p.vignette = 0.2;
        }
        if !st.bloom {
            p.bloom = 0.0;
        }
        let tension = self.game.tension();
        p.time = self.time;
        p.noise += 0.05 * tension;
        p.bloom += self.game.bloom_boost();
        p.glitch = (tension - 0.85).max(0.0);
        let (w, h) = ctx.drawable_size();
        let dt = if self.opts.shot.is_some() { 1.0 / 60.0 } else { ctx.time.delta.min(0.1) };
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

fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let opts = parse_args();
    let dir = settings::data_dir();
    let spath = dir.join("settings.ron");
    let settings = settings::Settings::load(&spath);
    let root = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_default();
    let content = story::Content::load(&root);
    let store = if opts.shot.is_some() { None } else { Some(slots::store()) };
    let mut game = Game::new(content, settings, store);
    if opts.shot.is_none() {
        game.settings_path = Some(spath);
        game.load_profile(dir.join("profile.ron"));
    }
    let audio = audio::AudioOut::new(!opts.nosound && opts.shot.is_none());
    let art = art::Art::new(&game.town);
    let shell = Shell { audio, opts, canvas: PixelCanvas::new(W as u32, H as u32), crt: None, game, art, frame: 0, time: 0.0, rt_was: false, win: (1280, 800) };
    App::run("BLACKSEAM", 1280, 800, shell)
}
