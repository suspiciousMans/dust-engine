//! NULL CHOIR: wire relay logic so a drowned cathedral organ plays exact waveforms.

mod audio;
mod bench;
mod circuit;
mod demo;
mod game;
mod hist;
mod levels;
mod palette;
mod save;
mod settings;
mod spec;
mod story;
mod ui;

#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;

use dust_engine::app::{App, Context, Game as EngineGame};
use dust_engine::input::{Device, NavDir};
use dust_engine::pixel::{save_screenshot, CrtPass, PixelCanvas};
use dust_engine::sdl2::controller::{Axis, Button};
use dust_engine::sdl2::event::Event;
use dust_engine::sdl2::keyboard::Keycode as K;
use dust_engine::sdl2::mouse::MouseButton;

use game::{Bin, Frame, Game, Menu, Screen};
use palette::{H, W};

#[derive(Default)]
struct Opts {
    shot: Option<PathBuf>,
    frames: u32,
    phase: Option<String>,
    level: Option<usize>,
    solve: bool,
    run: f32,
    mute: bool,
    solved: usize,
    page: usize,
    ending: Option<String>,
    tab: Option<String>,
}

fn parse_args() -> Opts {
    let mut o = Opts { frames: 20, ..Default::default() };
    let mut a = std::env::args().skip(1);
    while let Some(k) = a.next() {
        let mut v = || a.next().unwrap_or_default();
        match k.as_str() {
            "--shot" => o.shot = Some(PathBuf::from(v())),
            "--frames" => o.frames = v().parse().unwrap_or(20),
            "--phase" => o.phase = Some(v()),
            "--level" => o.level = v().parse::<usize>().ok().map(|l| l.saturating_sub(1)),
            "--solve" => o.solve = true,
            "--run" => o.run = v().parse().unwrap_or(0.0),
            "--solved" => o.solved = v().parse().unwrap_or(0),
            "--page" => o.page = v().parse().unwrap_or(0),
            "--ending" => o.ending = Some(v()),
            "--tab" => o.tab = Some(v()),
            "--mute" => o.mute = true,
            other => eprintln!("unknown argument {other}"),
        }
    }
    o
}

/// Key repeat for moving the cursor: first press at once, then after a pause.
#[derive(Default)]
struct Repeat {
    dir: (i32, i32),
    t: f32,
}

impl Repeat {
    fn feed(&mut self, dir: (i32, i32), dt: f32) -> (i32, i32) {
        if dir == (0, 0) {
            self.dir = (0, 0);
            return (0, 0);
        }
        if dir != self.dir {
            self.dir = dir;
            self.t = 0.2;
            return dir;
        }
        self.t -= dt;
        if self.t <= 0.0 {
            self.t = 0.045;
            return dir;
        }
        (0, 0)
    }
}

struct Shell {
    opts: Opts,
    canvas: PixelCanvas,
    crt: Option<CrtPass>,
    game: Game,
    audio: audio::Audio,
    frame: u32,
    time: f32,
    rep: Repeat,
    last_mouse: (i32, i32),
    pad: bool,
    pad_trig_l: bool,
    pad_trig_r: bool,
    pad_scrub: f32,
}

impl Shell {
    fn mouse_canvas(&self, ctx: &Context) -> (i32, i32) {
        let (mx, my) = ctx.input.mouse_pos();
        let (ww, wh) = ctx.platform.window.size();
        let (dw, dh) = ctx.drawable_size();
        let (px, py) = (mx as f32 * dw as f32 / ww.max(1) as f32, my as f32 * dh as f32 / wh.max(1) as f32);
        let scale = (dw as f32 / W as f32).min(dh as f32 / H as f32);
        let (vw, vh) = ((W as f32 * scale).floor(), (H as f32 * scale).floor());
        let (vx, vy) = (((dw as f32 - vw) / 2.0).floor(), ((dh as f32 - vh) / 2.0).floor());
        (((px - vx) / scale).floor() as i32, ((py - vy) / scale).floor() as i32)
    }

    fn gather(&mut self, ctx: &Context, dt: f32) -> Frame {
        let i = &ctx.input;
        let kd = |k: K| i.is_key_down(k);
        let kp = |k: K| i.just_pressed(k);
        let pad_on = i.controller_connected();
        let pad_last = i.last_device() == Device::Controller;
        self.pad = pad_on && pad_last;
        let shift = kd(K::LShift) || kd(K::RShift);
        let ctrl = kd(K::LCtrl) || kd(K::RCtrl);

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
            tab_l: kp(K::Q),
            tab_r: kp(K::E),
        };
        let mut b = Bin::default();
        // Cursor.
        let mut dir = (kd(K::Right) as i32 + kd(K::D) as i32).min(1) - (kd(K::Left) as i32 + kd(K::A) as i32).min(1);
        let mut diry = (kd(K::Down) as i32 + kd(K::S) as i32).min(1) - (kd(K::Up) as i32 + kd(K::W) as i32).min(1);
        b.place = kp(K::Space);
        b.place_held = kd(K::Space);
        b.erase = kp(K::X) && !ctrl;
        b.erase_held = kd(K::X);
        b.rotate = kp(K::R);
        b.next = kp(K::E) || kp(K::RightBracket);
        b.prev = kp(K::Q) || kp(K::LeftBracket);
        b.pick = kp(K::C);
        for (n, k) in [K::Num1, K::Num2, K::Num3, K::Num4, K::Num5, K::Num6, K::Num7, K::Num8, K::Num9].iter().enumerate() {
            if kp(*k) {
                b.digit = Some(n);
            }
        }
        b.run = kp(K::Return) || kp(K::KpEnter);
        b.hear = kp(K::H);
        b.target = kp(K::T);
        b.undo = (kp(K::Z) && !shift) || (ctrl && kp(K::Z));
        b.redo = kp(K::Y) || (shift && kp(K::Z));
        b.scrub = kp(K::Period) as i32 * if shift { 8 } else { 1 } - kp(K::Comma) as i32 * if shift { 8 } else { 1 };
        b.clear = kp(K::Delete);
        b.keys = [kp(K::N), kp(K::M), false];
        b.speed = kd(K::F);
        b.stop = kp(K::Backspace);
        b.journal = false;
        let (wheel, mouse_pos) = (i.mouse_wheel(), self.mouse_canvas(ctx));
        b.wheel = wheel;
        b.mouse = Some(mouse_pos);
        b.mouse_moved = mouse_pos != self.last_mouse && i.last_device() != Device::Controller;
        self.last_mouse = mouse_pos;
        b.click = i.button_just_pressed(MouseButton::Left);
        b.click_held = i.is_button_down(MouseButton::Left);
        b.rclick_held = i.is_button_down(MouseButton::Right);
        b.mclick = i.button_just_pressed(MouseButton::Right);
        if i.button_just_pressed(MouseButton::Middle) {
            b.rotate = true;
        }
        if pad_on {
            let bd = |x: Button| i.controller_button_down(x);
            let bp = |x: Button| i.controller_just_pressed(x);
            let (lx, ly) = i.left_stick();
            if lx.abs() > 0.5 {
                dir += lx.signum() as i32;
            }
            if ly.abs() > 0.5 {
                diry += ly.signum() as i32;
            }
            if bd(Button::DPadRight) {
                dir += 1;
            }
            if bd(Button::DPadLeft) {
                dir -= 1;
            }
            if bd(Button::DPadDown) {
                diry += 1;
            }
            if bd(Button::DPadUp) {
                diry -= 1;
            }
            b.place |= bp(Button::A);
            b.place_held |= bd(Button::A);
            b.erase |= bp(Button::X);
            b.erase_held |= bd(Button::X);
            b.rotate |= bp(Button::Y);
            b.next |= bp(Button::RightShoulder) && !bd(Button::LeftShoulder);
            b.prev |= bp(Button::LeftShoulder) && !bd(Button::RightShoulder);
            b.target |= bp(Button::RightShoulder) && bd(Button::LeftShoulder);
            b.undo |= bp(Button::B);
            b.run |= i.pad_axis(Axis::TriggerRight) > 0.6 && !self.pad_trig_r;
            b.hear |= i.pad_axis(Axis::TriggerLeft) > 0.6 && !self.pad_trig_l;
            b.keys[0] |= bp(Button::LeftStick);
            b.keys[1] |= bp(Button::RightStick);
            b.pick |= bp(Button::RightStick) && false;
            let (rx, _) = i.right_stick();
            if rx.abs() > 0.6 && self.pad_scrub <= 0.0 {
                b.scrub = rx.signum() as i32;
                self.pad_scrub = 0.12;
            }
            m.up |= i.nav_just_pressed(NavDir::Up);
            m.down |= i.nav_just_pressed(NavDir::Down);
            m.left |= i.nav_just_pressed(NavDir::Left);
            m.right |= i.nav_just_pressed(NavDir::Right);
            m.confirm |= bp(Button::A);
            m.back |= bp(Button::B);
            m.start |= bp(Button::Start);
            m.journal |= bp(Button::Back);
            m.skip |= bp(Button::X);
            m.del |= bp(Button::X);
            m.tab_l |= bp(Button::LeftShoulder);
            m.tab_r |= bp(Button::RightShoulder);
            self.pad_trig_r = i.pad_axis(Axis::TriggerRight) > 0.6;
            self.pad_trig_l = i.pad_axis(Axis::TriggerLeft) > 0.6;
        }
        self.pad_scrub = (self.pad_scrub - dt).max(0.0);
        let want = (dir.clamp(-1, 1), diry.clamp(-1, 1));
        let step = self.rep.feed(want, dt);
        b.step = step;
        if shift && step != (0, 0) {
            b.shift = step;
            b.step = (0, 0);
        }
        let mut f = Frame { menu: m, bin: b, pad: self.pad };
        f.menu.journal |= kp(K::Tab);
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
        let shot = self.opts.shot.is_some();
        let dt = if shot { 1.0 / 60.0 } else { dt.min(0.1) };
        self.time += dt;
        ctx.platform.sdl.mouse().show_cursor(!shot);
        let frame = if shot { Frame::default() } else { self.gather(ctx, dt) };
        self.game.update(dt, &frame);
        for e in self.game.events.drain(..) {
            self.audio.on_event(e);
        }
        for s in self.game.sounds.drain(..) {
            self.audio.play(&s);
        }
        self.audio.set_levels(self.game.settings.volume, self.game.settings.music);
        let stop = self.game.music_stop();
        self.audio.update(stop, self.game.quiet());
        if self.game.quit {
            self.game.write_save();
            ctx.should_quit = true;
        }
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> anyhow::Result<()> {
        let dt = if self.opts.shot.is_some() { 1.0 / 60.0 } else { ctx.time.delta.min(0.1) };
        ui::render(&mut self.canvas, &self.game, self.pad);
        let mut p = palette::crt();
        p.time = self.time;
        p.bloom = if self.game.settings.bloom { p.bloom } else { 0.0 };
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
        let o = &self.opts;
        let g = &mut self.game;
        g.save.started = true;
        // Pretend `solved` commissions are settled, each at par.
        for l in 0..o.solved.min(levels::COUNT) {
            let p = levels::par(l);
            g.save.solved[l] = Some(save::Best { cycles: p.0, cost: p.1, area: p.2 });
        }
        if o.solved > 0 {
            g.save.voice = vec![0, 3, 6, 9, 12, 15, 12, 9, 6, 3];
        }
        let open_level = |g: &mut Game, l: usize, solve: bool| {
            g.bench = Some(bench::Bench::new(Some(l), None));
            if solve {
                if let Some(b) = demo::board(l) {
                    let bn = g.bench.as_mut().unwrap();
                    bn.board = b;
                    bn.recompile();
                }
            }
            g.screen = Screen::Bench;
        };
        match o.phase.as_deref() {
            Some("title") => {
                g.slots = vec![dust_engine::save::SlotInfo { slot: 1, version: 1, saved_at_unix: 0, label: "7/23 SETTLED".into() }];
                g.screen = Screen::Title;
            }
            Some("slots") => {
                g.slots = vec![dust_engine::save::SlotInfo { slot: 1, version: 1, saved_at_unix: 0, label: "7/23 SETTLED".into() }, dust_engine::save::SlotInfo { slot: 3, version: 1, saved_at_unix: 0, label: "23/23 SETTLED".into() }];
                g.screen = Screen::Slots { new: false };
            }
            Some("settings") => g.screen = Screen::Settings,
            Some("controls") => g.screen = Screen::Controls,
            Some("hub") => {
                g.hub = game::HubPos::Level(o.level.unwrap_or(o.solved.min(22)));
                g.screen = Screen::Hub;
            }
            Some("bench") | Some("run") => {
                let l = o.level.unwrap_or(0);
                open_level(g, l, o.solve);
                if o.phase.as_deref() == Some("run") {
                    let b = g.bench.as_mut().unwrap();
                    if b.start_run() {
                        let total = b.run.as_ref().unwrap().total as f32;
                        let at = if o.run > 0.0 { o.run } else { total };
                        let t = at.min(total) as usize;
                        b.seek(t);
                    }
                }
            }
            Some("sandbox") => {
                g.bench = Some(bench::Bench::new(None, None));
                g.screen = Screen::Bench;
            }
            Some("dialogue") => {
                let when = o.ending.clone().unwrap_or_else(|| "start".into());
                g.queue.push_back(when);
                g.next_scene();
                if let Some(d) = g.dlg.as_mut() {
                    let mut flags = g.save.flags.clone();
                    for _ in 0..(40 + o.page * 40) {
                        let _ = d.update(0.1, &g.story.dlg, &mut flags, &[dust_engine::dialogue::VoterInput { confirm: false, nav: 0 }]);
                    }
                }
                g.dlg_t = 5.0;
            }
            Some("result") => {
                let l = o.level.unwrap_or(0);
                open_level(g, l, true);
                let b = g.bench.as_mut().unwrap();
                if b.start_run() {
                    let t = b.run.as_ref().unwrap().total;
                    b.seek(t);
                    g.save.solved[l] = None;
                    let sc = b.run.as_ref().unwrap().score.clone();
                    let _ = sc;
                    if let Some(r) = g.bench.as_mut().unwrap().run.as_mut() {
                        r.playing = false;
                    }
                    g.complete(l);
                }
            }
            Some("journal") => {
                g.back_to = Screen::Hub;
                g.screen = Screen::Journal;
                g.page = o.page;
                g.tab = match o.tab.as_deref() {
                    Some("roster") => game::JournalTab::Roster,
                    Some("ledger") => game::JournalTab::Ledger,
                    _ => game::JournalTab::Notebook,
                };
            }
            Some("pause") => {
                g.pause_src = Screen::Hub;
                g.screen = Screen::Pause;
            }
            Some("ending") => {
                let key = o.ending.clone().unwrap_or_else(|| "sing".into());
                for f in ["voss", "wren"] {
                    g.save.flags.set(f, 3);
                }
                match key.as_str() {
                    "restore" => g.save.flags.set("end_restore", 1),
                    "release" => g.save.flags.set("end_release", 1),
                    "silence" => g.save.flags.set("end_silence", 1),
                    "hollow" => {
                        g.save.flags.set("wren", 0);
                        g.save.flags.set("end_sing", 1)
                    }
                    _ => g.save.flags.set("end_sing", 1),
                }
                g.begin_ending();
                g.ending_page = o.page;
                g.dlg_t = 9.0;
                g.sounds.clear();
            }
            Some("credits") => {
                g.credits_t = 6.0;
                g.screen = Screen::Credits;
            }
            _ => {}
        }
    }
}

fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let opts = parse_args();
    let shot = opts.shot.is_some();
    let story = Arc::new(story::Story::load()?);
    let audio = audio::Audio::new(opts.mute || shot);
    let shell = Shell { canvas: PixelCanvas::new(W as u32, H as u32), crt: None, game: Game::new(story, !shot), audio, frame: 0, time: 0.0, rep: Repeat::default(), last_mouse: (-1, -1), pad: false, opts, pad_trig_l: false, pad_trig_r: false, pad_scrub: 0.0 };
    App::run("NULL CHOIR", 1280, 720, shell)
}
