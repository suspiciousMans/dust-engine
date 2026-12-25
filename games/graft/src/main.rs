// GRAFT: program grafting arms to splice a dying orchard back to life.

mod art;
mod audio;
mod game;
mod hex;
mod input;
mod kit;
mod palette;
mod plan;
mod puzzles;
mod score;
mod settings;
mod sim;
mod slots;
mod story;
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
    puzzle: Option<String>,
    hint: bool,
    run: Option<u32>,
    nosound: bool,
}

fn parse_args() -> Opts {
    let mut o = Opts { shot: None, frames: 30, step: 1.0 / 60.0, phase: None, puzzle: None, hint: false, run: None, nosound: false };
    let mut a = std::env::args().skip(1);
    while let Some(x) = a.next() {
        match x.as_str() {
            "--shot" => o.shot = a.next().map(PathBuf::from),
            "--frames" => o.frames = a.next().and_then(|v| v.parse().ok()).unwrap_or(o.frames),
            "--step" => o.step = a.next().and_then(|v| v.parse().ok()).unwrap_or(o.step),
            "--phase" => o.phase = a.next(),
            "--puzzle" => o.puzzle = a.next(),
            "--hint" => o.hint = true,
            "--run" => o.run = a.next().and_then(|v| v.parse().ok()),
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
    (Keycode::Delete, Key::Delete),
    (Keycode::I, Key::Insert),
    (Keycode::Insert, Key::Insert),
    (Keycode::M, Key::Arms),
    (Keycode::H, Key::Hint),
    (Keycode::W, Key::Wait),
    (Keycode::Comma, Key::StepBack),
    (Keycode::Period, Key::StepFwd),
    (Keycode::B, Key::Board),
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
    (Button::X, Key::Act),
    (Button::Y, Key::Alt),
    (Button::LeftShoulder, Key::Prev),
    (Button::RightShoulder, Key::Next),
    (Button::Start, Key::Esc),
    (Button::Back, Key::Notes),
    (Button::LeftStick, Key::Arms),
    (Button::RightStick, Key::Hint),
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
    /// How long each arrow key has been held, for key repeat.
    held_for: [f32; 4],
    lt_was: bool,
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
            let rt = i.pad_axis(Axis::TriggerRight) > 0.5;
            if rt {
                push(&mut inp.held, Key::Fast);
            }
            // The left trigger is a modifier for the keys a pad has no button for:
            // LT+LEFT/RIGHT step a run back/forward (or pick the board tool),
            // LT+UP/DOWN insert/delete a column, LT+A places a wait, LT+X edits the sandbox board.
            let lt = i.pad_axis(Axis::TriggerLeft) > 0.5;
            if lt || self.lt_was {
                let map = [(Key::Left, Key::StepBack), (Key::Right, Key::StepFwd), (Key::Up, Key::Insert), (Key::Down, Key::Delete), (Key::Enter, Key::Wait), (Key::Act, Key::Board)];
                for (from, to) in map {
                    if let Some(n) = inp.pressed.iter().position(|k| *k == from) {
                        inp.pressed.remove(n);
                        if lt {
                            push(&mut inp.pressed, to);
                        }
                    }
                    inp.held.retain(|k| *k != from);
                }
            }
            self.lt_was = lt;
            let (sx, sy) = i.left_stick();
            inp.stick = Vec2::new(sx, sy);
        }
        // Key repeat for the arrows: a held arrow moves again after a beat.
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
        let nothing = Input::default();
        let tick = |g: &mut Game, n: usize| {
            for _ in 0..n {
                g.update(1.0 / 60.0, &Input::default());
            }
        };
        // Pretend the player has worked through everything before this puzzle.
        let progress = |g: &mut Game, upto: &str| {
            g.profile.started = true;
            let ids: Vec<String> = g.campaign().iter().map(|p| p.id.clone()).collect();
            for id in ids {
                if id == upto {
                    break;
                }
                g.profile.solved.insert(id.clone(), game::Record { best_cycles: 30, best_cost: 40, best_area: 8, ..Default::default() });
                g.profile.seen.push(format!("before:{id}"));
            }
            for s in &g.content.story.scenes.clone() {
                if s.when != "intro" && !s.when.ends_with(upto) {
                    g.profile.seen.push(s.id.clone());
                }
            }
        };
        let id = o.puzzle.clone().unwrap_or_else(|| "pearapple".into());
        match o.phase.as_deref().unwrap_or("title") {
            "title" => {}
            "map" => {
                progress(g, &id);
                g.screen = game::Screen::Map { cursor: g.campaign().iter().position(|p| p.id == id).unwrap_or(0) };
            }
            "bench" | "run" | "result" | "ledger" | "fault" => {
                progress(g, &id);
                g.enter_bench(&id);
                if o.hint || matches!(o.phase.as_deref(), Some("run" | "result" | "ledger")) {
                    g.update(0.016, &Input::with_pressed(&[Key::Hint]));
                }
                if let Some(n) = o.run {
                    g.update(0.016, &Input::with_pressed(&[Key::Act]));
                    if let Some(b) = &mut g.bench {
                        if let Some(p) = &mut b.play {
                            p.pos = n as f32 + 0.5;
                            p.playing = false;
                        }
                    }
                }
                if o.phase.as_deref() == Some("result") {
                    g.update(0.016, &Input::with_pressed(&[Key::Act]));
                    for _ in 0..4000 {
                        g.update(0.2, &nothing);
                        if matches!(g.screen, game::Screen::Result) {
                            break;
                        }
                    }
                }
                if o.phase.as_deref() == Some("ledger") {
                    g.screen = game::Screen::Ledger;
                }
            }
            "arms" => {
                progress(g, &id);
                g.enter_bench(&id);
                g.update(0.016, &Input::with_pressed(&[Key::Arms]));
            }
            "sandbox" => {
                g.open_sandbox();
                if let Some(b) = &mut g.bench {
                    b.prog.tracks[0].reach = 2;
                    b.board_cursor = Some(hex::h(1, 0));
                }
            }
            "dialogue" => {
                let want = o.puzzle.clone().unwrap_or_else(|| "intro".into());
                g.profile.started = true;
                if want.contains("heartrow") || want == "loft" || want == "finale_choice" || want == "dessa_survey" {
                    progress(g, "zzz");
                    g.profile.seen.retain(|s| *s != want);
                }
                if let Some(i) = g.content.story.scenes.iter().position(|s| s.id == want) {
                    g.start_scene(i, game::Next::Map);
                    tick(g, 150);
                }
            }
            "journal" => {
                progress(g, "mother");
                g.screen = game::Screen::Journal { cursor: 1 };
            }
            "pause" => {
                progress(g, &id);
                g.enter_bench(&id);
                g.pause_from_bench = true;
                g.screen = game::Screen::Pause { cursor: 0 };
            }
            "settings" => g.screen = game::Screen::Settings { cursor: 1, from_pause: false },
            "controls" => g.screen = game::Screen::Controls { from_pause: false },
            "ending" => {
                progress(g, "zzz");
                g.profile.finale = Some(id.clone());
                g.profile.flags.set(&format!("end_{id}"), 1);
                g.profile.flags.set(&format!("ending_{id}"), 1);
                g.screen = game::Screen::Ending { page: 0 };
            }
            "credits" => g.screen = game::Screen::Credits { t: 2.0 },
            _ => {}
        }
        let _ = W;
        let _ = H;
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

/// Android entry point: SDL's Java activity loads this library and calls
/// `SDL_main`. Point the saves at app storage, then run the game.
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "C" fn SDL_main(_argc: std::os::raw::c_int, _argv: *mut *mut std::os::raw::c_char) -> std::os::raw::c_int {
    android_logger::init_once(android_logger::Config::default().with_tag("graft").with_max_level(log::LevelFilter::Info));
    match dust_engine::platform::android::init("graft") {
        Ok((_, saves)) => std::env::set_var("GRAFT_HOME", saves),
        Err(e) => {
            log::error!("asset setup failed: {e:#}");
            dust_engine::platform::android::show_error("Could not start", &format!("{e:#}"));
            return 1;
        }
    }
    match main() {
        Ok(()) => 0,
        Err(e) => {
            log::error!("game exited with error: {e:#}");
            dust_engine::platform::android::show_error("The game stopped", &format!("{e:#}"));
            1
        }
    }
}

fn main() -> anyhow::Result<()> {
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).try_init();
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
    let shell = Shell { audio, opts, canvas: PixelCanvas::new(W as u32, H as u32), crt: None, game, frame: 0, time: 0.0, win: (1280, 800), held_for: [0.0; 4], lt_was: false };
    App::run("GRAFT", 1280, 800, shell)
}
