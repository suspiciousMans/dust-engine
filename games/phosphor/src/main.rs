//! PHOSPHOR: a green-phosphor night shift at the edge of an asteroid belt.
//! Milestones 1 and 2: the CRT look and a playable NAV radar.

mod nav;
mod palette;
mod rng;
mod story;
mod ui;

use std::path::PathBuf;

use dust_engine::app::{App, Context, Game};
use dust_engine::pixel::{save_screenshot, CrtParams, CrtPass, PixelCanvas};
use glam::Vec2;
use sdl2::event::Event;
use sdl2::keyboard::Keycode;
use sdl2::mouse::MouseButton;

use nav::{Nav, NavEvent};
use story::{on_event, Story, StoryEvent};
use ui::{Log, Tab};

#[derive(Default)]
struct Opts {
    /// Write a PNG after `frames` fixed-step frames, then quit.
    shot: Option<PathBuf>,
    frames: u32,
    autoplay: bool,
    boot: bool,
    seed: u64,
    start_tab: Option<Tab>,
}

fn parse_args() -> Opts {
    let mut o = Opts { frames: 600, seed: 1, ..Default::default() };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--shot" => o.shot = args.next().map(PathBuf::from),
            "--frames" => o.frames = args.next().and_then(|v| v.parse().ok()).unwrap_or(o.frames),
            "--seed" => o.seed = args.next().and_then(|v| v.parse().ok()).unwrap_or(o.seed),
            "--tab" => {
                o.start_tab = args.next().and_then(|v| match v.as_str() {
                    "survey" => Some(Tab::Survey),
                    "station" => Some(Tab::Station),
                    "comms" => Some(Tab::Comms),
                    _ => Some(Tab::Nav),
                })
            }
            "--autoplay" => o.autoplay = true,
            "--boot" => o.boot = true,
            other => eprintln!("unknown argument {other}"),
        }
    }
    o
}

struct Phosphor {
    opts: Opts,
    canvas: PixelCanvas,
    crt: Option<CrtPass>,
    params: CrtParams,
    story: Story,
    story_root: PathBuf,
    nav: Nav,
    log: Log,
    tab: Tab,
    boot_t: Option<f32>,
    cursor: Vec2,
    cursor_on: bool,
    time: f32,
    clock_min: f32,
    night: usize,
    frame: u32,
}

impl Phosphor {
    fn new(opts: Opts) -> Self {
        let root = dust_engine::platform::asset_root(env!("CARGO_MANIFEST_DIR"));
        let story = Story::load(&root);
        let shot = opts.shot.is_some() && !opts.boot;
        Self {
            canvas: PixelCanvas::new(ui::W as u32, ui::H as u32),
            crt: None,
            params: CrtParams::default(),
            nav: Nav::new(opts.seed),
            log: Log::default(),
            tab: opts.start_tab.unwrap_or(Tab::Nav),
            boot_t: if shot { None } else { Some(0.0) },
            cursor: Vec2::new(120.0, 70.0),
            cursor_on: false,
            time: 0.0,
            clock_min: 0.0,
            night: 0,
            frame: 0,
            story_root: root,
            story,
            opts,
        }
    }

    fn say(&mut self, ev: StoryEvent) {
        if let Some(line) = on_event(&self.story, &ev) {
            self.log.push(line);
        }
    }

    fn start_night(&mut self) {
        self.say(StoryEvent::NightStart { night: self.night });
    }
}

impl Game for Phosphor {
    fn init(&mut self, ctx: &mut Context) -> anyhow::Result<()> {
        self.crt = Some(CrtPass::new(ctx.gl(), ui::W as u32, ui::H as u32)?);
        ctx.platform.sdl.mouse().show_cursor(false);
        if self.boot_t.is_none() {
            self.start_night();
        }
        Ok(())
    }

    fn handle_event(&mut self, ctx: &mut Context, event: &Event) {
        if let Event::KeyDown { keycode: Some(k), repeat: false, .. } = event {
            match *k {
                Keycode::Escape => ctx.should_quit = true,
                Keycode::F1 => self.tab = Tab::Nav,
                Keycode::F2 => self.tab = Tab::Survey,
                Keycode::F3 => self.tab = Tab::Station,
                Keycode::F4 => self.tab = Tab::Comms,
                Keycode::F5 => {
                    self.story = Story::load(&self.story_root);
                    self.log.push("STORY RELOADED.");
                }
                _ => {}
            }
        }
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) -> anyhow::Result<()> {
        let dt = if self.opts.shot.is_some() { 1.0 / 60.0 } else { dt.min(0.1) };
        self.time += dt;
        self.log.tick(dt);
        self.params.time = self.time;

        if let Some(t) = &mut self.boot_t {
            *t += dt;
            let any = ctx.input.keys_just_pressed().next().is_some() || ctx.input.buttons_just_pressed().next().is_some();
            if *t > 5.5 || (any && *t > 0.4) {
                self.boot_t = None;
                self.start_night();
            }
            return Ok(());
        }
        self.clock_min += dt / 1.5;

        // Cursor: mouse over the picture, arrow keys / WASD as a fallback.
        if let Some(crt) = &self.crt {
            let (ww, wh) = ctx.drawable_size();
            let (win_w, win_h) = ctx.platform.window.size();
            let (mx, my) = ctx.input.mouse_pos();
            let (sx, sy) = (ww as f32 / win_w.max(1) as f32, wh as f32 / win_h.max(1) as f32);
            if let Some((cx, cy)) = crt.window_to_canvas(ww, wh, mx as f32 * sx, my as f32 * sy) {
                if ctx.input.mouse_delta() != (0, 0) || ctx.input.button_just_pressed(MouseButton::Left) {
                    self.cursor = ui::plot_from_canvas(cx, cy);
                    self.cursor_on = true;
                }
            }
        }
        let speed = if ctx.input.is_key_down(Keycode::LShift) { 130.0 } else { 70.0 };
        let mut d = Vec2::ZERO;
        for (k, v) in [
            (Keycode::Left, -Vec2::X), (Keycode::A, -Vec2::X), (Keycode::Right, Vec2::X), (Keycode::D, Vec2::X),
            (Keycode::Up, -Vec2::Y), (Keycode::W, -Vec2::Y), (Keycode::Down, Vec2::Y), (Keycode::S, Vec2::Y),
        ] {
            if ctx.input.is_key_down(k) {
                d += v;
            }
        }
        if d != Vec2::ZERO {
            self.cursor += d.normalize() * speed * dt;
            self.cursor_on = true;
        }
        self.cursor = self.cursor.clamp(Vec2::ZERO, Vec2::new(nav::PLOT_W - 1.0, nav::PLOT_H - 1.0));

        if self.tab == Tab::Nav {
            let click = ctx.input.button_just_pressed(MouseButton::Left) && ui::in_plot(self.cursor.x + ui::PLOT_X as f32, self.cursor.y + ui::PLOT_Y as f32)
                || ctx.input.just_pressed(Keycode::Return);
            if click {
                self.nav.add_waypoint(self.cursor);
            }
            if ctx.input.button_just_pressed(MouseButton::Right) || ctx.input.just_pressed(Keycode::Backspace) {
                self.nav.undo_waypoint();
            }
            if ctx.input.just_pressed(Keycode::Tab) {
                self.nav.cycle_selection();
            }
            if ctx.input.just_pressed(Keycode::Space) {
                self.nav.fire_pulse();
            }
        }

        // Demo autoplay: plot a corridor for any ship that has none.
        if self.opts.autoplay {
            for i in 0..self.nav.ships.len() {
                let s = &self.nav.ships[i];
                if s.active() && s.waypoints.is_empty() && s.age_secs() > 1.5 {
                    self.nav.selected = Some(i);
                    self.nav.auto_corridor();
                }
            }
            if (self.time * 1.0) as i32 % 7 == 3 {
                self.nav.fire_pulse();
            }
        }

        for ev in self.nav.update(dt, &self.story, true) {
            match &ev {
                NavEvent::ShipArrived { callsign } => self.say(StoryEvent::ShipArrived { callsign }),
                NavEvent::ShipHome { callsign, toll } => {
                    self.say(StoryEvent::ShipHome { callsign });
                    self.log.push(format!("LOGGED HOME: {callsign}  +{toll} CR"));
                }
                NavEvent::ShipLost { callsign } => {
                    self.say(StoryEvent::ShipLost { callsign });
                    self.log.push(format!("CONTACT LOST: {callsign}"));
                }
                NavEvent::Pulse => self.say(StoryEvent::BeaconPulse),
            }
        }
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> anyhow::Result<()> {
        let dt = if self.opts.shot.is_some() { 1.0 / 60.0 } else { ctx.time.delta.min(0.1) };
        let c = &mut self.canvas;
        c.clear(palette::BLACK);
        if let Some(t) = self.boot_t {
            ui::boot_screen(c, &self.story.boot_lines, t);
        } else {
            ui::header(c, &self.story.station, self.night, self.clock_min);
            ui::tabs(c, self.tab);
            match self.tab {
                Tab::Nav => ui::nav_screen(c, &self.nav, self.cursor, self.cursor_on, &self.story, self.time),
                other => ui::offline_screen(c, other, self.time, self.opts.seed as u32),
            }
            ui::log_box(c, &self.log, self.time);
        }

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
    App::run("PHOSPHOR", 1280, 800, Phosphor::new(parse_args()))
}
