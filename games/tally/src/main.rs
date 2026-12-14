//! TALLY: learn to count cards, room by room, in a back room above a laundromat.

mod art;
mod audio;
mod autoplay;
mod bacc;
mod bj;
mod cards;
mod drills;
mod game;
mod input;
mod kit;
mod palette;
mod settings;
mod slots;
mod story;
mod table;
mod tasks;
#[cfg(test)]
mod tests;
mod ui;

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
    phase: Option<String>,
    task: Option<String>,
    scene: Option<String>,
    room: usize,
    page: usize,
    play: u32,
    progress: Option<usize>,
    nosound: bool,
}

fn parse_args() -> Opts {
    let mut o = Opts { shot: None, frames: 30, step: 1.0 / 60.0, phase: None, task: None, scene: None, room: 0, page: 0, play: 0, progress: None, nosound: false };
    let mut a = std::env::args().skip(1);
    while let Some(x) = a.next() {
        match x.as_str() {
            "--shot" => o.shot = a.next().map(PathBuf::from),
            "--frames" => o.frames = a.next().and_then(|v| v.parse().ok()).unwrap_or(o.frames),
            "--step" => o.step = a.next().and_then(|v| v.parse().ok()).unwrap_or(o.step),
            "--phase" => o.phase = a.next(),
            "--task" => o.task = a.next(),
            "--scene" => o.scene = a.next(),
            "--room" => o.room = a.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--page" => o.page = a.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--play" => o.play = a.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--progress" => o.progress = a.next().and_then(|v| v.parse().ok()),
            "--nosound" => o.nosound = true,
            other => eprintln!("unknown argument {other}"),
        }
    }
    o
}

const KEYS: &[(Keycode, Key)] = &[
    (Keycode::Up, Key::Up),
    (Keycode::Down, Key::Down),
    (Keycode::Left, Key::Left),
    (Keycode::Right, Key::Right),
    (Keycode::W, Key::Up),
    (Keycode::A, Key::Left),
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
    (Keycode::H, Key::Hit),
    (Keycode::S, Key::Stand),
    (Keycode::D, Key::Dbl),
    (Keycode::P, Key::Split),
    (Keycode::I, Key::Ins),
    (Keycode::T, Key::Tip),
    (Keycode::C, Key::Coach),
    (Keycode::R, Key::Retry),
    (Keycode::L, Key::Lesson),
    (Keycode::Num1, Key::Digit(1)),
    (Keycode::Num2, Key::Digit(2)),
    (Keycode::Num3, Key::Digit(3)),
    (Keycode::Num4, Key::Digit(4)),
    (Keycode::Num5, Key::Digit(5)),
    (Keycode::Num6, Key::Digit(6)),
    (Keycode::Num7, Key::Digit(7)),
    (Keycode::Num8, Key::Digit(8)),
    (Keycode::Num9, Key::Digit(9)),
    (Keycode::Num0, Key::Digit(0)),
];

const PAD: &[(Button, Key)] = &[
    (Button::A, Key::Enter),
    (Button::B, Key::Back),
    (Button::X, Key::Hit),
    (Button::Y, Key::Stand),
    (Button::LeftShoulder, Key::Dbl),
    (Button::RightShoulder, Key::Split),
    (Button::Start, Key::Esc),
    (Button::Back, Key::Notes),
    (Button::LeftStick, Key::Act),
    (Button::RightStick, Key::Ins),
];

struct Shell {
    opts: Opts,
    canvas: PixelCanvas,
    crt: Option<CrtPass>,
    game: Game,
    audio: audio::AudioOut,
    frame: u32,
    time: f32,
    win: (u32, u32),
    held_for: [f32; 4],
}

impl Shell {
    fn gather(&mut self, ctx: &Context, dt: f32) -> Input {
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
            if i.pad_axis(Axis::TriggerRight) > 0.5 {
                push(&mut inp.held, Key::Fast);
            }
            let (sx, sy) = i.left_stick();
            inp.stick = Vec2::new(sx, sy);
        }
        for (n, k) in [Key::Up, Key::Down, Key::Left, Key::Right].into_iter().enumerate() {
            if inp.held.contains(&k) {
                self.held_for[n] += dt;
                if self.held_for[n] > 0.38 && !inp.pressed.contains(&k) && ((self.held_for[n] - 0.38) % 0.07) < dt {
                    inp.pressed.push(k);
                }
            } else {
                self.held_for[n] = 0.0;
            }
        }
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
        let o = &self.opts;
        let g = &mut self.game;
        g.profile.started = true;
        // Pretend the player has cleared every room before `--progress N`.
        if let Some(n) = o.progress {
            let ids: Vec<(&'static str, usize)> = g.tasks.iter().map(|t| (t.id, t.room)).collect();
            for (id, room) in ids {
                if room < n {
                    g.profile.done.insert(id.to_string(), game::Record { best: 0.97, stars: 2, runs: 2, best_profit: 120 });
                }
            }
            let scenes: Vec<String> = g.content.story.scenes.iter().map(|s| s.id.clone()).collect();
            let rooms: Vec<&'static str> = g.rooms.iter().map(|r| r.id).collect();
            for (i, r) in rooms.iter().enumerate() {
                if i < n {
                    g.profile.seen.push(format!("room:{r}"));
                    g.profile.seen.push(format!("lesson:{r}"));
                }
            }
            for s in scenes {
                let when = g.content.story.scenes.iter().find(|x| x.id == s).map(|x| x.when.clone()).unwrap_or_default();
                let room_of = |w: &str| -> Option<usize> {
                    let id = w.split(':').nth(1)?;
                    g.rooms.iter().position(|r| r.id == id).or_else(|| g.tasks.iter().find(|t| t.id == id).map(|t| t.room))
                };
                if when == "intro" || room_of(&when).is_some_and(|r| r < n) {
                    g.profile.seen.push(s);
                }
            }
        }
        let nothing = Input::default();
        match o.phase.as_deref().unwrap_or("title") {
            "title" => {}
            "hub" => g.screen = game::Screen::Hub { cursor: o.room },
            "room" => g.screen = game::Screen::Room { room: o.room, cursor: 0 },
            "lesson" => g.screen = game::Screen::Lesson { room: o.room, page: o.page },
            "practice" => g.screen = game::Screen::Practice { cursor: 0 },
            "task" | "result" => {
                let id = o.task.clone().unwrap_or_else(|| "flash_pips".into());
                if let Some(i) = g.task_index(&id) {
                    g.start_task(i);
                    for _ in 0..o.play {
                        g.autoplay(0.05);
                        if matches!(g.screen, game::Screen::Result) {
                            break;
                        }
                    }
                    if o.phase.as_deref() == Some("result") {
                        for _ in 0..200_000 {
                            if matches!(g.screen, game::Screen::Result) {
                                break;
                            }
                            g.autoplay(0.1);
                        }
                    }
                }
            }
            "dialogue" => {
                let want = o.scene.clone().unwrap_or_else(|| "intro".into());
                if let Some(i) = g.content.story.scenes.iter().position(|s| s.id == want) {
                    g.start_scene(i, game::Next::Hub);
                    for _ in 0..(o.page * 40 + 150) {
                        let inp = if o.page > 0 && g.runner.is_some() { Input::with_pressed(&[Key::Enter]) } else { Input::default() };
                        let _ = &nothing;
                        g.update(1.0 / 60.0, &if (g.time * 60.0) as u32 % 40 == 0 && o.page > 0 { inp } else { Input::default() });
                    }
                }
            }
            "journal" => {
                for s in g.content.notes.iter().map(|n| n.id.clone()).collect::<Vec<_>>() {
                    g.profile.seen.push(s);
                }
                g.screen = game::Screen::Journal { cursor: o.page };
            }
            "pause" => {
                g.screen = game::Screen::Pause { cursor: 0 };
            }
            "settings" => g.screen = game::Screen::Settings { cursor: 1, from_pause: false },
            "controls" => g.screen = game::Screen::Controls { from_pause: false },
            "ending" => {
                let id = o.task.clone().unwrap_or_else(|| "fair".into());
                g.profile.flags.set(&format!("end_{}", if id == "fair" { "expose" } else { &id }), 1);
                if id == "fair" {
                    g.profile.flags.set("found_drift", 1);
                }
                g.screen = game::Screen::Ending { page: o.page };
            }
            "credits" => g.screen = game::Screen::Credits { t: 2.0 },
            _ => {}
        }
        let _ = (W, H);
    }
}

impl EngineGame for Shell {
    fn init(&mut self, ctx: &mut Context) -> anyhow::Result<()> {
        self.crt = Some(CrtPass::new(ctx.gl(), W as u32, H as u32)?);
        ctx.platform.sdl.mouse().show_cursor(true);
        if self.opts.shot.is_some() {
            self.game.shot_mode = true;
            self.setup_shot();
        }
        Ok(())
    }

    fn handle_event(&mut self, _ctx: &mut Context, _event: &Event) {}

    fn update(&mut self, ctx: &mut Context, dt: f32) -> anyhow::Result<()> {
        let dt = if self.opts.shot.is_some() { self.opts.step } else { dt.min(0.1) };
        self.time += dt;
        self.win = ctx.drawable_size();
        let input = if self.opts.shot.is_some() { Input::default() } else { self.gather(ctx, dt) };
        kit::set_pad_prompts(input.pad);
        self.game.update(dt, &input);
        self.audio.set_volume(self.game.settings.volume);
        for s in std::mem::take(&mut self.game.sfx) {
            self.audio.start_ambience();
            self.audio.play(s);
        }
        self.audio.update();
        if self.game.quit {
            ctx.should_quit = true;
        }
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> anyhow::Result<()> {
        ui::draw(&mut self.canvas, &self.game);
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
        p.time = self.time;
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
    }
    let audio = audio::AudioOut::new(!opts.nosound && opts.shot.is_none());
    let shell = Shell { audio, opts, canvas: PixelCanvas::new(W as u32, H as u32), crt: None, game, frame: 0, time: 0.0, win: (1280, 800), held_for: [0.0; 4] };
    App::run("TALLY", 1280, 800, shell)
}
