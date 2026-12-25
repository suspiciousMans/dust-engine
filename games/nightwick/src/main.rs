// NIGHTWICK: a lamplighter relights a dark city before dawn.

mod art;
mod audio;
mod game;
mod input;
mod level;
mod palette;
#[cfg(test)]
mod reach;
mod save;
mod sim;
mod story;
mod ui;
mod world;

use std::path::PathBuf;

use dust_engine::app::{App, Context, Game as EngineGame};
use dust_engine::input::{Device, NavDir};
use dust_engine::pixel::{save_screenshot, CrtPass, PixelCanvas};
use glam::Vec2;
use sdl2::controller::{Axis, Button};
use sdl2::event::Event;
use sdl2::keyboard::Keycode;

use audio::AudioOut;
use game::{Game, Phase};
use input::{Input, Key};
use palette::{H, W};
use story::Story;

struct Opts {
    shot: Option<PathBuf>,
    frames: u32,
    step: f32,
    level: Option<usize>,
    phase: Option<String>,
    /// Put the lamplighter at this tile column.
    x: Option<f32>,
    /// Light the first N lamps first.
    lit: usize,
    /// Run the street idle for this many seconds before the first frame.
    ff: f32,
    abil: Vec<String>,
    mute: bool,
    flame: Option<f32>,
    scene: Option<String>,
    dawn: Option<f32>,
}

fn parse_args() -> Opts {
    let mut o = Opts { shot: None, frames: 30, step: 1.0 / 60.0, level: None, phase: None, x: None, lit: 0, ff: 0.0, abil: vec![], mute: false, flame: None, scene: None, dawn: None };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--shot" => o.shot = args.next().map(PathBuf::from),
            "--frames" => o.frames = args.next().and_then(|v| v.parse().ok()).unwrap_or(o.frames),
            "--step" => o.step = args.next().and_then(|v| v.parse().ok()).unwrap_or(o.step),
            "--level" => o.level = args.next().and_then(|v| v.parse::<usize>().ok()).map(|n| n.saturating_sub(1)),
            "--phase" => o.phase = args.next(),
            "--x" => o.x = args.next().and_then(|v| v.parse().ok()),
            "--lit" => o.lit = args.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--ff" => o.ff = args.next().and_then(|v| v.parse().ok()).unwrap_or(0.0),
            "--abil" => o.abil = args.next().map(|v| v.split(',').map(String::from).collect()).unwrap_or_default(),
            "--flame" => o.flame = args.next().and_then(|v| v.parse().ok()),
            "--scene" => o.scene = args.next(),
            "--dawn" => o.dawn = args.next().and_then(|v| v.parse().ok()),
            "--mute" => o.mute = true,
            other => eprintln!("unknown argument {other}"),
        }
    }
    o
}

const KEYS: [(Keycode, &[Key]); 20] = [
    (Keycode::Up, &[Key::Up]),
    (Keycode::W, &[Key::Up]),
    (Keycode::Down, &[Key::Down]),
    (Keycode::S, &[Key::Down]),
    (Keycode::Left, &[Key::Left]),
    (Keycode::A, &[Key::Left]),
    (Keycode::Right, &[Key::Right]),
    (Keycode::D, &[Key::Right]),
    (Keycode::Space, &[Key::Jump]),
    (Keycode::Z, &[Key::Jump]),
    (Keycode::Return, &[Key::Enter]),
    (Keycode::KpEnter, &[Key::Enter]),
    (Keycode::Backspace, &[Key::Back]),
    (Keycode::Escape, &[Key::Esc]),
    (Keycode::E, &[Key::Act, Key::NextTab]),
    (Keycode::X, &[Key::Act]),
    (Keycode::F, &[Key::Spark]),
    (Keycode::Q, &[Key::PrevTab]),
    (Keycode::M, &[Key::Ledger]),
    (Keycode::C, &[Key::Taper]),
];

/// A jumps and confirms, X lights and talks, Y or RT throws a spark, B backs out,
/// START pauses, VIEW opens the ledger, LB/RB turn its pages, L3 calls Taper.
const PAD: [(Button, &[Key]); 9] = [
    (Button::A, &[Key::Jump, Key::Enter]),
    (Button::B, &[Key::Back]),
    (Button::X, &[Key::Act]),
    (Button::Y, &[Key::Spark, Key::Alt]),
    (Button::LeftShoulder, &[Key::PrevTab]),
    (Button::RightShoulder, &[Key::NextTab]),
    (Button::Start, &[Key::Esc]),
    (Button::Back, &[Key::Ledger]),
    (Button::LeftStick, &[Key::Taper]),
];

struct Shell {
    opts: Opts,
    canvas: PixelCanvas,
    crt: Option<CrtPass>,
    game: Game,
    frame: u32,
    time: f32,
    rt_was: bool,
    audio: AudioOut,
    last_level: Option<usize>,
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
        // Tab (erase a slot) shares the Alt key with Y.
        if i.just_pressed(Keycode::Tab) {
            push(&mut inp.pressed, Key::Alt);
        }
        for (code, keys) in KEYS {
            for k in keys {
                if i.just_pressed(code) {
                    push(&mut inp.pressed, *k);
                }
                if i.is_key_down(code) {
                    push(&mut inp.held, *k);
                }
            }
        }
        inp.pad = i.last_device() == Device::Controller;
        if i.controller_connected() {
            for (b, keys) in PAD {
                for k in keys {
                    if i.controller_just_pressed(b) {
                        push(&mut inp.pressed, *k);
                    }
                    if i.controller_button_down(b) {
                        push(&mut inp.held, *k);
                    }
                }
            }
            for (d, k, b) in [
                (NavDir::Up, Key::Up, Button::DPadUp),
                (NavDir::Down, Key::Down, Button::DPadDown),
                (NavDir::Left, Key::Left, Button::DPadLeft),
                (NavDir::Right, Key::Right, Button::DPadRight),
            ] {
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
            if rt && !self.rt_was {
                push(&mut inp.pressed, Key::Spark);
            }
            if rt {
                push(&mut inp.held, Key::Spark);
            }
            self.rt_was = rt;
        } else {
            self.rt_was = false;
        }
        inp
    }

    /// Screenshots: jump straight to a street and a moment.
    fn stage(&mut self) {
        let o = &self.opts;
        let g = &mut self.game;
        if let Some(d) = o.dawn {
            g.save.play_secs = d * 2700.0;
        }
        match o.phase.as_deref() {
            Some("title") => g.phase = Phase::Title { sel: 0 },
            Some("slots") => g.phase = Phase::Slots { sel: 0, confirm: 0 },
            Some("controls") => g.phase = Phase::Controls { back: Box::new(Phase::Title { sel: 1 }) },
            Some("endings") => g.phase = Phase::Endings,
            Some("intro") => g.phase = Phase::Intro { page: 1, t: 2.0 },
            Some("boot") => g.phase = Phase::Boot(1.5),
            Some(p) => {
                let lv = o.level.unwrap_or(0);
                for k in 0..lv {
                    g.save.done.insert(k);
                }
                for (n, abil) in [(1, "glide"), (2, "spark"), (4, "wall")] {
                    if lv >= n && !g.save.abilities.contains(&abil.to_string()) {
                        g.save.abilities.push(abil.to_string());
                    }
                }
                for a in &o.abil {
                    if !g.save.abilities.contains(a) {
                        g.save.abilities.push(a.clone());
                    }
                }
                g.begin_level(lv);
                g.phase = Phase::Play;
                g.sim.frozen = false;
                if o.lit > 0 {
                    let n = o.lit.min(g.sim.lamps.len());
                    let all: Vec<usize> = (0..n).collect();
                    g.sim.restore_lamps(&all, None);
                }
                if let Some(x) = o.x {
                    let y = g.sim.p.y;
                    g.sim.place(sim::Anchor { x: x * 8.0 + 4.0, y });
                    // Drop onto whatever is below.
                    for _ in 0..240 {
                        g.sim.update(&Input::default());
                    }
                    g.cam = (g.sim.p.x - W as f32 / 2.0, 0.0);
                }
                if let Some(f) = o.flame {
                    g.sim.p.flame = f;
                }
                g.sim.p.hurt_t = 0.0;
                let mut left = o.ff;
                while left > 0.0 {
                    g.update(0.05, &Input::default());
                    left -= 0.05;
                }
                match p {
                    "card" => g.phase = Phase::Card { t: 1.0 },
                    "pause" => {
                        g.phase = Phase::Pause { sel: 1 };
                        g.sim.frozen = true;
                    }
                    "ledger" => g.phase = Phase::Ledger { tab: 0, street: lv },
                    "journal" => g.phase = Phase::Ledger { tab: 1, street: lv },
                    "end" => g.phase = Phase::StreetEnd { t: 2.0 },
                    "talk" => {
                        if let Some(sc) = &o.scene {
                            g.debug_scene(sc);
                        }
                    }
                    s if s.starts_with("ending:") => g.debug_ending(&s[7..]),
                    _ => {}
                }
            }
            None => {}
        }
    }
}

impl EngineGame for Shell {
    fn init(&mut self, ctx: &mut Context) -> anyhow::Result<()> {
        self.crt = Some(CrtPass::new(ctx.gl(), W as u32, H as u32)?);
        ctx.platform.sdl.mouse().show_cursor(false);
        self.stage();
        Ok(())
    }

    fn handle_event(&mut self, _ctx: &mut Context, _event: &Event) {}

    fn update(&mut self, ctx: &mut Context, dt: f32) -> anyhow::Result<()> {
        let dt = if self.opts.shot.is_some() { self.opts.step } else { dt.min(0.1) };
        self.time += dt;
        let input = self.gather(ctx);
        self.game.update(dt, &input);
        for sfx in self.game.sfx.drain(..) {
            self.audio.play(sfx);
        }
        self.audio.start_ambience();
        let lvl = match self.game.phase {
            Phase::Play | Phase::Talk | Phase::Note { .. } | Phase::Pause { .. } | Phase::Card { .. } | Phase::StreetEnd { .. } => Some(self.game.sim.lv.index),
            _ => None,
        };
        if lvl != self.last_level {
            self.audio.set_level(lvl);
            self.last_level = lvl;
        }
        self.audio.set_mix(self.game.city_lit(), self.game.tension(), self.game.music_on);
        self.audio.update();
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
        p.bloom = self.game.bloom();
        p.noise += 0.05 * self.game.tension();
        p.glitch = (self.game.tension() - 0.85).max(0.0);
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

/// Android entry point: SDL's Java activity loads this library and calls `SDL_main`.
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "C" fn SDL_main(_argc: std::os::raw::c_int, _argv: *mut *mut std::os::raw::c_char) -> std::os::raw::c_int {
    android_logger::init_once(android_logger::Config::default().with_tag("nightwick").with_max_level(log::LevelFilter::Info));
    match dust_engine::platform::android::init("nightwick") {
        Ok((_, saves)) => std::env::set_var("NIGHTWICK_SAVE", saves),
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
    let save_path = if opts.shot.is_some() { None } else { Some(save::default_dir()) };
    let audio = AudioOut::new(!opts.mute && opts.shot.is_none());
    let mut game = Game::new(Story::builtin(), save_path);
    if opts.shot.is_some() {
        game.phase = Phase::Title { sel: 0 };
    }
    let shell = Shell { opts, canvas: PixelCanvas::new(W as u32, H as u32), crt: None, game, frame: 0, time: 0.0, rt_was: false, audio, last_level: None };
    App::run("NIGHTWICK", 1280, 720, shell)
}

#[cfg(test)]
mod tests {
    use crate::level;
    use crate::reach;
    use crate::sim::Abilities;

    fn abilities_for(i: usize) -> Abilities {
        let mut a = Abilities::default();
        for (n, name) in [(1, "glide"), (2, "spark"), (4, "wall")] {
            if i >= n {
                a.grant(name);
            }
        }
        a
    }

    fn check(i: usize) {
        let lv = level::load(i);
        let rep = reach::analyse(&lv, abilities_for(i));
        let missing = rep.missing(&lv);
        if std::env::var("REACH_DUMP").is_ok() {
            let mut sp = rep.spots.clone();
            sp.sort();
            eprintln!("{:?}", sp.iter().filter(|p| p.0 > 300 && p.0 < 900).collect::<Vec<_>>());
        }
        eprintln!("street {} ({}): {} spots, {}/{} lamps", i + 1, lv.name, rep.nodes, rep.lamps_ok(), lv.lamps.len());
        assert!(rep.lamps_ok() >= lv.need, "not enough reachable lamps for the gate: {missing:?}");
        assert!(missing.is_empty(), "unreachable in {}: {missing:?}", lv.name);
    }

    fn trap_check(i: usize) {
        let lv = level::load(i);
        let rep = reach::analyse(&lv, abilities_for(i));
        let t = reach::traps(&lv, &rep);
        let tiles: Vec<String> = t.iter().map(|p| format!("({},{})", p.0 / 8, p.1 / 8 - 1)).collect();
        eprintln!("street {} ({}): {} of {} spots cannot reach the exit: {}", i + 1, lv.name, t.len(), rep.spots.len(), tiles.join(" "));
        if std::env::var("TRAPS_STRICT").is_ok() {
            assert!(t.is_empty(), "trapped in {}: {tiles:?}", lv.name);
        }
    }

    #[test]
    fn traps_all_streets() {
        for i in 0..7 {
            trap_check(i);
        }
    }

    #[test]
    fn street_1_can_be_finished() {
        check(0);
    }
    #[test]
    fn street_2_can_be_finished() {
        check(1);
    }
    #[test]
    fn street_3_can_be_finished() {
        check(2);
    }
    #[test]
    fn street_4_can_be_finished() {
        check(3);
    }
    #[test]
    fn street_5_can_be_finished() {
        check(4);
    }
    #[test]
    fn street_6_can_be_finished() {
        check(5);
    }
    #[test]
    fn street_7_can_be_finished() {
        check(6);
    }
}
