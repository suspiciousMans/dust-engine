//! PHOSPHOR: a green-phosphor night shift at the edge of an asteroid belt.

mod audio;
mod chrome;
mod comms;
mod desk;
mod epilogue;
#[cfg(test)]
mod gallery;
mod game;
mod help;
mod input;
mod kit;
mod nav;
mod nav_view;
mod notebook;
mod ox;
mod palette;
mod report;
mod rng;
mod save;
mod shift;
mod station;
mod story;
mod survey;
mod title;

/// The Oxidized script resolves its `fn native` calls through this module.
#[allow(non_snake_case)]
mod __oxidized_natives {
    pub use crate::ox::natives::*;
}

use std::path::PathBuf;

use dust_engine::app::{App, Context, Game as EngineGame};
use dust_engine::pixel::{save_screenshot, CrtParams, CrtPass, PixelCanvas};
use glam::Vec2;
use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::mouse::MouseButton;

use audio::AudioOut;
use game::{Game, Phase};
use input::{Input, Key};
use story::Story;

#[derive(Default)]
struct Opts {
    /// Write a PNG after `frames` fixed-step frames, then quit.
    shot: Option<PathBuf>,
    frames: u32,
    autoplay: bool,
    /// Autoplay flies the ships but does not answer mail or work the dish.
    nobot: bool,
    /// With --night: play the earlier nights with the scripted player first.
    ff: bool,
    /// Camera to show on the STATION tab.
    cam: Option<usize>,
    /// Seconds of game time per frame in --shot mode.
    step: f32,
    /// Hold the dish just off its target (for screenshots).
    tune: bool,
    seed: u64,
    night: Option<usize>,
    tab: Option<usize>,
    lean: bool,
    phase: Option<String>,
    mute: bool,
    fresh: bool,
}

fn parse_args() -> Opts {
    let mut o = Opts {
        frames: 600,
        step: 1.0 / 60.0,
        seed: 1,
        ..Default::default()
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--shot" => o.shot = args.next().map(PathBuf::from),
            "--frames" => o.frames = args.next().and_then(|v| v.parse().ok()).unwrap_or(o.frames),
            "--seed" => o.seed = args.next().and_then(|v| v.parse().ok()).unwrap_or(o.seed),
            "--night" => {
                o.night = args
                    .next()
                    .and_then(|v| v.parse::<usize>().ok())
                    .map(|n| n.saturating_sub(1))
            }
            "--tab" => {
                o.tab = args
                    .next()
                    .and_then(|v| v.parse::<usize>().ok())
                    .map(|n| n.saturating_sub(1))
            }
            "--phase" => o.phase = args.next(),
            "--lean" => o.lean = true,
            "--autoplay" => o.autoplay = true,
            "--mute" => o.mute = true,
            "--nobot" => o.nobot = true,
            "--ff" => o.ff = true,
            "--cam" => {
                o.cam = args
                    .next()
                    .and_then(|v| v.parse::<usize>().ok())
                    .map(|n| n.saturating_sub(1))
            }
            "--step" => o.step = args.next().and_then(|v| v.parse().ok()).unwrap_or(o.step),
            "--tune" => o.tune = true,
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
    params: CrtParams,
    game: Game,
    audio: AudioOut,
    frame: u32,
    time: f32,
}

fn map_key(k: Keycode) -> Option<Key> {
    Some(match k {
        Keycode::Up | Keycode::W => Key::Up,
        Keycode::Down | Keycode::S => Key::Down,
        Keycode::Left | Keycode::A => Key::Left,
        Keycode::Right | Keycode::D => Key::Right,
        Keycode::Return | Keycode::KpEnter => Key::Enter,
        Keycode::Backspace => Key::Back,
        Keycode::Tab => Key::Tab,
        Keycode::Space => Key::Space,
        Keycode::Escape => Key::Esc,
        Keycode::F1 => Key::F1,
        Keycode::F2 => Key::F2,
        Keycode::F3 => Key::F3,
        Keycode::F4 => Key::F4,
        Keycode::F5 => Key::F5,
        Keycode::Num1 | Keycode::Kp1 => Key::N1,
        Keycode::Num2 | Keycode::Kp2 => Key::N2,
        Keycode::Num3 | Keycode::Kp3 => Key::N3,
        Keycode::Num4 | Keycode::Kp4 => Key::N4,
        Keycode::Num5 | Keycode::Kp5 => Key::N5,
        Keycode::Num6 | Keycode::Kp6 => Key::N6,
        Keycode::Plus | Keycode::Equals | Keycode::KpPlus => Key::Plus,
        Keycode::Minus | Keycode::KpMinus => Key::Minus,
        Keycode::P => Key::P,
        Keycode::C => Key::C,
        Keycode::N => Key::N,
        Keycode::LShift | Keycode::RShift => Key::Shift,
        _ => return None,
    })
}

const ALL_KEYS: [Keycode; 39] = [
    Keycode::C,
    Keycode::N,
    Keycode::Up,
    Keycode::Down,
    Keycode::Left,
    Keycode::Right,
    Keycode::W,
    Keycode::A,
    Keycode::S,
    Keycode::D,
    Keycode::Return,
    Keycode::KpEnter,
    Keycode::Backspace,
    Keycode::Tab,
    Keycode::Space,
    Keycode::Escape,
    Keycode::F1,
    Keycode::F2,
    Keycode::F3,
    Keycode::F4,
    Keycode::F5,
    Keycode::Num1,
    Keycode::Num2,
    Keycode::Num3,
    Keycode::Num4,
    Keycode::Num5,
    Keycode::Num6,
    Keycode::Kp1,
    Keycode::Kp2,
    Keycode::Kp3,
    Keycode::Kp4,
    Keycode::Kp5,
    Keycode::Kp6,
    Keycode::Plus,
    Keycode::Equals,
    Keycode::Minus,
    Keycode::P,
    Keycode::LShift,
    Keycode::RShift,
];

impl App2 {
    fn gather(&self, ctx: &Context) -> Input {
        let mut inp = Input::default();
        for k in ALL_KEYS {
            if let Some(m) = map_key(k) {
                if ctx.input.just_pressed(k) {
                    inp.pressed.push(m);
                }
                if ctx.input.is_key_down(k) {
                    inp.held.push(m);
                }
            }
        }
        if let Some(crt) = &self.crt {
            let (dw, dh) = ctx.drawable_size();
            let (ww, wh) = ctx.platform.window.size();
            let (mx, my) = ctx.input.mouse_pos();
            let (sx, sy) = (dw as f32 / ww.max(1) as f32, dh as f32 / wh.max(1) as f32);
            inp.mouse = crt
                .window_to_canvas(dw, dh, mx as f32 * sx, my as f32 * sy)
                .map(|(x, y)| Vec2::new(x, y));
        }
        inp.mouse_moved = ctx.input.mouse_delta() != (0, 0);
        inp.click = ctx.input.button_just_pressed(MouseButton::Left);
        inp.rclick = ctx.input.button_just_pressed(MouseButton::Right);
        inp
    }

    fn jump(&mut self) {
        let o = &self.opts;
        let Some(phase) = o.phase.clone() else {
            if let (Some(n), false) = (o.night, o.ff) {
                self.game.start_night(n);
            }
            return;
        };
        let n = o.night.unwrap_or(0);
        self.game.start_night(n);
        match phase.as_str() {
            "title" => self.game.phase = Phase::Title { sel: 0 },
            "boot" => self.game.phase = Phase::Boot(0.0),
            "help" => self.game.phase = Phase::Help,
            _ => {}
        }
    }
}

impl EngineGame for App2 {
    fn init(&mut self, ctx: &mut Context) -> anyhow::Result<()> {
        self.crt = Some(CrtPass::new(ctx.gl(), chrome::W as u32, chrome::H as u32)?);
        ctx.platform.sdl.mouse().show_cursor(false);
        self.jump();
        if let Phase::Shift(s) = &mut self.game.phase {
            if let Some(c) = self.opts.cam {
                s.station.cam = c;
            }
            if self.opts.lean {
                s.view = shift::View::Console;
                s.lean = 1.0;
            }
            if let Some(t) = self.opts.tab {
                s.tab = chrome::Tab::ALL[t.min(3)];
            }
        }
        self.audio.start_ambience();
        Ok(())
    }

    fn handle_event(&mut self, _ctx: &mut Context, _event: &Event) {}

    fn update(&mut self, ctx: &mut Context, dt: f32) -> anyhow::Result<()> {
        let dt = if self.opts.shot.is_some() {
            self.opts.step
        } else {
            dt.min(0.1)
        };
        self.time += dt;
        let input = self.gather(ctx);
        let sfx = self.game.update(dt, &input);
        for s in sfx {
            self.audio.play(s);
        }
        let fx = self.game.fx();
        self.audio.set_tension(fx.tension);
        self.audio.update();
        self.params.time = self.time;
        self.params.glitch = fx.glitch;
        self.params.noise = 0.05 + 0.07 * fx.tension;
        self.params.flicker = 0.02 + 0.05 * fx.tension;
        if self.game.quit {
            ctx.should_quit = true;
        }
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> anyhow::Result<()> {
        let dt = if self.opts.shot.is_some() {
            1.0 / 60.0
        } else {
            ctx.time.delta.min(0.1)
        };
        self.game.render(&mut self.canvas);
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
    let root = dust_engine::platform::asset_root(env!("CARGO_MANIFEST_DIR"));
    let story = Story::load(&root);
    let save_path = if opts.fresh || opts.shot.is_some() {
        None
    } else {
        Some(save::default_path())
    };
    let mut game = Game::new(story, save_path, opts.seed);
    game.autoplay = opts.autoplay;
    if opts.autoplay && !opts.nobot {
        game.bot = Some("final_sing");
    }
    game.tune_demo = opts.tune;
    game.story_root = Some(root.clone());
    if let (Some(n), true) = (opts.night, opts.ff) {
        game.fast_forward(n, "final_sing");
    }
    let audio = AudioOut::new(!opts.mute && opts.shot.is_none());
    let app = App2 {
        canvas: PixelCanvas::new(chrome::W as u32, chrome::H as u32),
        crt: None,
        // A slightly flatter tube than the engine default, so the status bar's
        // corners (clock, station name) never bend off the glass.
        params: CrtParams {
            curvature: 0.055,
            ..CrtParams::default()
        },
        game,
        audio,
        frame: 0,
        time: 0.0,
        opts,
    };
    App::run("PHOSPHOR", 1280, 800, app)
}
