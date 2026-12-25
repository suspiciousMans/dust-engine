//! SCALD: co-op horror comedy in a boiling kitchen. `sim` is the whole game
//! with no window (the tests drive it); `net` is host/join over TCP; `scene`
//! draws it at 480x270 through the grainy post shader; this file is input,
//! screens and screenshots.

mod audio;
mod net;
mod save;
mod scene;
mod sim;
mod story;
#[cfg(test)]
mod tests;

use anyhow::Result;
use dust_engine::app::{App, Context, Game};
use dust_engine::glam::{Vec2, Vec3, Vec4};
use dust_engine::glow::{self, HasContext};
use dust_engine::renderer::{BloomSettings, PostParams, Renderer, ScreenOverlay};
use dust_engine::sdl2::controller::Button as Pad;
use dust_engine::sdl2::event::Event as SdlEvent;
use dust_engine::sdl2::keyboard::Keycode;
use dust_engine::ui::egui::{Align2, Color32, FontId, LayerId, Order, Painter, Pos2, Rect, Rounding, Vec2 as EVec};
use dust_engine::ui::EguiState;

use sim::{Phase, Sim, SimInput, Victim};

const POST_FRAG: &str = include_str!("../assets/shaders/post.frag");
const INTERNAL_H: f32 = 270.0;
const BLOOM: BloomSettings = BloomSettings { threshold: 0.75, knee: 0.25, intensity: 0.55, iterations: 2 };

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Title,
    JoinEntry,
    Playing,
    Paused,
}

enum Mode {
    Solo,
    Host(net::Host),
    Client(net::Client),
}

pub struct Scald {
    pub sim: Sim,
    pub screen: Screen,
    mode: Mode,
    viewer: usize,
    gfx: Option<scene::Gfx>,
    renderer: Option<Renderer>,
    egui: Option<EguiState>,
    audio: audio::Audio,
    save: save::Save,
    cursor: usize,
    screen_t: f32,
    name: String,
    hat: u8,
    color: u8,
    join_text: String,
    notice: String,
    // Client-side view state.
    look: (f32, f32),
    pred: Vec2,
    smooth: Vec<Vec2>,
    smooth_cook: Vec2,
    shots: Option<Shots>,
    fixed_dt: Option<f32>,
    quit: bool,
}

struct Shot {
    name: &'static str,
    settle: u32,
    setup: fn(&mut Scald),
}

struct Shots {
    dir: std::path::PathBuf,
    list: Vec<Shot>,
    idx: usize,
    frame: u32,
}

fn v2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

fn begin(a: &mut Scald, night: usize) {
    a.sim = Sim::new();
    a.sim.cook_enabled = false;
    a.sim.start_night(night);
    a.sim.phase = Phase::Play;
    if night == 4 {
        a.sim.players[0].chained = true;
    }
    a.screen = Screen::Playing;
    a.viewer = 0;
}

fn party(a: &mut Scald, n: usize, night: usize) {
    begin(a, night);
    for i in 1..n {
        a.sim.add_player(["", "MOCHI", "DAVE", "BIG TOM"][i]);
    }
    a.sim.reset_night();
    a.sim.phase = Phase::Play;
}

fn shot_list() -> Vec<Shot> {
    vec![
        Shot { name: "01_title", settle: 30, setup: |a| a.screen = Screen::Title },
        Shot { name: "02_card", settle: 40, setup: |a| {
            a.sim.start_night(0);
            a.screen = Screen::Playing;
        } },
        Shot { name: "03_kitchen", settle: 30, setup: |a| begin(a, 0) },
        Shot { name: "04_harrow", settle: 30, setup: |a| {
            begin(a, 1);
            a.sim.players[0].pos = v2(0.5, 3.5);
            a.sim.cook.pos = v2(-1.2, 0.8);
            a.sim.cook.yaw = 3.14;
            a.sim.players[0].skin = 0.3;
        } },
        Shot { name: "05_boil", settle: 30, setup: |a| {
            begin(a, 2);
            a.sim.players[0].pos = v2(0.0, 2.6);
            a.sim.players[0].pitch = 0.2;
            a.sim.victim = Victim::Lowering;
            a.sim.lowered = 0.45;
        } },
        Shot { name: "06_hands_peel", settle: 30, setup: |a| {
            begin(a, 3);
            a.sim.players[0].skin = 0.85;
            a.sim.players[0].pos = v2(3.0, 3.0);
            a.sim.players[0].pitch = -0.5;
            a.sim.players[0].yaw = 0.3;
        } },
        Shot { name: "07_boiler_hall", settle: 20, setup: |a| {
            begin(a, 1);
            a.sim.time = 1.0;
            a.sim.players[0].pos = v2(7.5, 0.0);
            a.sim.players[0].yaw = -1.57;
            a.sim.players[0].skin = 0.5;
        } },
        Shot { name: "08_cold_room", settle: 20, setup: |a| {
            begin(a, 0);
            a.sim.players[0].pos = v2(-8.0, 0.0);
            a.sim.players[0].yaw = 1.57;
        } },
        Shot { name: "09_note", settle: 20, setup: |a| {
            begin(a, 0);
            a.sim.players[0].reading = Some(4);
        } },
        Shot { name: "10_chained", settle: 40, setup: |a| {
            begin(a, 4);
            a.sim.players[0].self_lower = 0.55;
            a.sim.players[0].skin = 0.6;
            a.sim.players[0].pitch = -0.9;
        } },
        Shot { name: "11_caught", settle: 30, setup: |a| {
            begin(a, 1);
            a.sim.die();
        } },
        Shot { name: "12_ending_apron", settle: 20, setup: |a| {
            begin(a, 4);
            a.sim.finish(0);
        } },
        Shot { name: "13_locker", settle: 20, setup: |a| {
            begin(a, 0);
            a.sim.players[0].hidden = Some(0);
            a.sim.players[0].pos = sim::lockers()[0];
            a.sim.cook.pos = v2(-5.0, 1.0);
        } },
        Shot { name: "14_pause", settle: 20, setup: |a| {
            begin(a, 0);
            a.screen = Screen::Paused;
        } },
        Shot { name: "15_lobby", settle: 30, setup: |a| {
            a.sim = Sim::lobby("JAMES");
            a.sim.add_player("MOCHI");
            a.sim.add_player("DAVE");
            a.mode = Mode::Solo;
            a.screen = Screen::Playing;
        } },
        Shot { name: "16_friends", settle: 40, setup: |a| {
            party(a, 4, 1);
            let s = &mut a.sim;
            s.players[0].pos = v2(-1.5, 3.4);
            s.players[0].yaw = -0.35;
            s.players[1].pos = v2(0.4, 2.2);
            s.players[1].yaw = 0.5;
            s.players[1].hat = 1;
            s.players[2].pos = v2(2.6, 2.8);
            s.players[2].yaw = -0.4;
            s.players[2].hat = 3;
            s.players[2].skin = 0.6;
            s.players[3].alive = false;
            s.players[3].pos = v2(-2.4, 0.2);
            s.victim = Victim::Lowering;
            s.lowered = 0.3;
        } },
        Shot { name: "17_slip", settle: 40, setup: |a| {
            party(a, 3, 2);
            let s = &mut a.sim;
            s.players[0].pos = v2(-0.6, 4.4);
            s.players[0].yaw = 0.5;
            s.players[0].pitch = -0.25;
            s.players[0].soaps = 1;
            s.cook.pos = v2(-2.2, 2.0);
            s.cook.yaw = 3.14;
            s.cook.mode = sim::CookMode::Slipped;
            s.cook.timer = 100.0;
            s.cook.tilt = 1.5;
            s.players[1].pos = v2(2.8, 2.2);
            s.players[1].yaw = 0.7;
            s.players[1].hat = 2;
            s.say = Some(("Harrow slips on the soap. He is furious about it. The kitchen is silent. Somebody giggles.".into(), 20.0));
        } },
    ]
}

fn default_name() -> String {
    std::env::var("SCALD_NAME").or_else(|_| std::env::var("USERNAME")).or_else(|_| std::env::var("USER")).map(|s| s.to_uppercase().chars().take(10).collect()).unwrap_or_else(|_| "PLAYER".into())
}

impl Scald {
    fn new() -> Self {
        let shots = std::env::var_os("SCALD_SHOTS").map(|d| {
            let dir = std::path::PathBuf::from(d);
            let _ = std::fs::create_dir_all(&dir);
            let mut list = shot_list();
            if let Ok(only) = std::env::var("SCALD_ONLY") {
                let want: Vec<&str> = only.split(',').collect();
                list.retain(|s| want.iter().any(|w| s.name.starts_with(w)));
            }
            Shots { dir, list, idx: 0, frame: 0 }
        });
        Self {
            sim: Sim::new(),
            screen: Screen::Title,
            mode: Mode::Solo,
            viewer: 0,
            gfx: None,
            renderer: None,
            egui: None,
            audio: audio::Audio::new(),
            save: save::Save::load(),
            cursor: 0,
            screen_t: 0.0,
            name: default_name(),
            hat: 0,
            color: 0,
            join_text: std::env::var("SCALD_JOIN").unwrap_or_default(),
            notice: String::new(),
            look: (0.0, -0.05),
            pred: Vec2::ZERO,
            smooth: Vec::new(),
            smooth_cook: Vec2::ZERO,
            shots,
            fixed_dt: None,
            quit: false,
        }
    }

    fn new_game(&mut self) {
        self.mode = Mode::Solo;
        self.viewer = 0;
        self.sim = Sim::new();
        self.sim.players[0].name = self.name.clone();
        self.sim.players[0].hat = self.hat;
        self.sim.players[0].color = self.color;
        self.sim.cook_enabled = true;
        self.sim.new_game();
        self.save = save::Save { endings: self.save.endings, ..Default::default() };
        self.screen = Screen::Playing;
    }

    fn continue_game(&mut self) {
        self.mode = Mode::Solo;
        self.viewer = 0;
        self.sim = Sim::new();
        self.sim.players[0].name = self.name.clone();
        self.save.apply(&mut self.sim);
        self.screen = Screen::Playing;
    }

    fn host_game(&mut self) {
        match net::Host::bind(net::PORT) {
            Ok(h) => {
                self.sim = Sim::lobby(&self.name);
                self.sim.players[0].hat = self.hat;
                self.sim.players[0].color = self.color;
                self.mode = Mode::Host(h);
                self.viewer = 0;
                self.screen = Screen::Playing;
                self.notice.clear();
            }
            Err(e) => self.notice = format!("could not host on port {}: {e}", net::PORT),
        }
    }

    fn join_game(&mut self) {
        match net::Client::connect(self.join_text.trim(), &self.name) {
            Ok(c) => {
                self.mode = Mode::Client(c);
                self.sim = Sim::lobby("");
                self.screen = Screen::Playing;
                self.notice.clear();
            }
            Err(e) => self.notice = format!("could not reach {}: {e}", self.join_text),
        }
    }

    fn title_items(&self) -> Vec<&'static str> {
        let mut v = Vec::new();
        if self.save.has_run {
            v.push("CONTINUE");
        }
        v.extend(["SOLO", "HOST WITH FRIENDS", "JOIN A FRIEND", "QUIT"]);
        v
    }

    fn autosave(&mut self) {
        if matches!(self.mode, Mode::Solo) {
            self.save.capture(&self.sim);
            self.save.store();
        }
    }

    fn handle_events(&mut self, evs: Vec<sim::Event>) {
        for e in evs {
            self.audio.on_event(e);
            if e == sim::Event::NightStart && self.sim.night > 0 && self.screen == Screen::Playing && self.shots.is_none() {
                self.autosave();
            }
            if e == sim::Event::Ending {
                if let Phase::Ending(i) = self.sim.phase {
                    self.save.endings[i] = true;
                    self.save.has_run = false;
                    self.save.store();
                }
            }
        }
    }

    fn leave_to_title(&mut self) {
        self.mode = Mode::Solo;
        self.viewer = 0;
        self.screen = Screen::Title;
        self.cursor = 0;
    }
}

fn nav(inp: &dust_engine::input::Input) -> (i32, bool, bool) {
    let up = inp.just_pressed(Keycode::Up) || inp.just_pressed(Keycode::W) || inp.controller_just_pressed(Pad::DPadUp);
    let down = inp.just_pressed(Keycode::Down) || inp.just_pressed(Keycode::S) || inp.controller_just_pressed(Pad::DPadDown);
    let ok = inp.just_pressed(Keycode::Return) || inp.just_pressed(Keycode::E) || inp.just_pressed(Keycode::Space) || inp.controller_just_pressed(Pad::A);
    let back = inp.just_pressed(Keycode::Escape) || inp.controller_just_pressed(Pad::B);
    ((down as i32) - (up as i32), ok, back)
}

fn typed_char(k: Keycode) -> Option<char> {
    Some(match k {
        Keycode::Num0 | Keycode::Kp0 => '0',
        Keycode::Num1 | Keycode::Kp1 => '1',
        Keycode::Num2 | Keycode::Kp2 => '2',
        Keycode::Num3 | Keycode::Kp3 => '3',
        Keycode::Num4 | Keycode::Kp4 => '4',
        Keycode::Num5 | Keycode::Kp5 => '5',
        Keycode::Num6 | Keycode::Kp6 => '6',
        Keycode::Num7 | Keycode::Kp7 => '7',
        Keycode::Num8 | Keycode::Kp8 => '8',
        Keycode::Num9 | Keycode::Kp9 => '9',
        Keycode::Period | Keycode::KpPeriod => '.',
        Keycode::Semicolon | Keycode::Colon => ':',
        _ => return None,
    })
}

impl Game for Scald {
    fn init(&mut self, ctx: &mut Context) -> Result<()> {
        let gl = ctx.gl();
        self.gfx = Some(scene::Gfx::new(gl)?);
        let mut r = Renderer::new(gl, ctx.drawable_size(), INTERNAL_H / ctx.drawable_size().1.max(1) as f32, POST_FRAG)?;
        r.set_bloom(gl, Some(BLOOM));
        self.renderer = Some(r);
        self.egui = Some(EguiState::new(ctx.gl_arc())?);
        if self.shots.is_some() {
            self.fixed_dt = Some(1.0 / 30.0);
        }
        Ok(())
    }

    fn handle_event(&mut self, _ctx: &mut Context, _event: &SdlEvent) {}

    fn update(&mut self, ctx: &mut Context, real_dt: f32) -> Result<()> {
        let dt = self.fixed_dt.unwrap_or(real_dt).min(0.1);
        self.screen_t += dt;
        let shots_on = self.shots.is_some();
        let in_game = self.screen == Screen::Playing && !shots_on;
        let want_mouse = in_game && !self.sim.players.get(self.viewer).map_or(false, |p| p.reading.is_some()) && !matches!(self.sim.phase, Phase::Lobby | Phase::Card(_) | Phase::Ending(_));
        ctx.platform.sdl.mouse().set_relative_mouse_mode(want_mouse);
        ctx.platform.sdl.mouse().show_cursor(!want_mouse);
        if let Some(sh) = self.shots.take() {
            let mut sh = sh;
            if sh.idx >= sh.list.len() {
                ctx.should_quit = true;
            } else if sh.frame == 0 {
                (sh.list[sh.idx].setup)(self);
                self.screen_t = 0.0;
            }
            sh.frame += 1;
            self.shots = Some(sh);
        }
        let inp = &ctx.input;
        let (dy, ok, back) = nav(inp);
        match self.screen {
            Screen::Title => {
                self.sim.time += dt;
                let items = self.title_items();
                if !shots_on {
                    let n = items.len() as i32;
                    self.cursor = ((self.cursor as i32 + dy).rem_euclid(n)) as usize;
                    if inp.just_pressed(Keycode::H) {
                        self.hat = (self.hat + 1) % sim::HATS as u8;
                    }
                    if inp.just_pressed(Keycode::J) {
                        self.color = (self.color + 1) % 4;
                    }
                    if ok {
                        match items[self.cursor] {
                            "CONTINUE" => self.continue_game(),
                            "SOLO" => self.new_game(),
                            "HOST WITH FRIENDS" => self.host_game(),
                            "JOIN A FRIEND" => {
                                self.screen = Screen::JoinEntry;
                                self.notice.clear();
                            }
                            _ => self.quit = true,
                        }
                        self.cursor = 0;
                    }
                }
            }
            Screen::JoinEntry => {
                for k in inp.keys_just_pressed() {
                    if let Some(c) = typed_char(k) {
                        if self.join_text.len() < 40 {
                            self.join_text.push(c);
                        }
                    } else if k == Keycode::Backspace {
                        self.join_text.pop();
                    }
                }
                if back {
                    self.screen = Screen::Title;
                } else if inp.just_pressed(Keycode::Return) || inp.controller_just_pressed(Pad::A) {
                    self.join_game();
                }
            }
            Screen::Paused => {
                self.cursor = ((self.cursor as i32 + dy).rem_euclid(3)) as usize;
                // Multiplayer never stops for one person's pause menu.
                self.tick(ctx, dt, true);
                let inp = &ctx.input;
                let (_, ok, back) = nav(inp);
                if back {
                    self.screen = Screen::Playing;
                } else if ok {
                    match self.cursor {
                        0 => self.screen = Screen::Playing,
                        1 => {
                            self.autosave();
                            self.leave_to_title();
                        }
                        _ => self.quit = true,
                    }
                    self.cursor = 0;
                }
            }
            Screen::Playing => {
                let phase = self.sim.phase;
                let reading = self.sim.players.get(self.viewer).map_or(false, |p| p.reading.is_some());
                if matches!(phase, Phase::Play) && !reading && (inp.just_pressed(Keycode::Escape) || inp.controller_just_pressed(Pad::Start)) && !shots_on {
                    self.screen = Screen::Paused;
                    self.cursor = 0;
                } else {
                    self.tick(ctx, dt, false);
                }
            }
        }
        let playing = self.screen == Screen::Playing;
        let v = self.viewer.min(self.sim.players.len() - 1);
        self.audio.update(dt, &self.sim, v, playing);
        if self.quit {
            ctx.should_quit = true;
        }
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> Result<()> {
        let size = ctx.drawable_size();
        let gl = ctx.platform.gl.clone();
        let gl = &*gl;
        let res = (INTERNAL_H / size.1.max(1) as f32).min(1.0);
        let internal = ((size.0 as f32 * res).round(), (size.1 as f32 * res).round());
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let viewer = self.viewer.min(self.sim.players.len() - 1);
        let mut view_sim = self.view_sim(viewer);
        let mut v = viewer;
        if self.screen == Screen::Title {
            view_sim.night = 1;
            view_sim.phase = Phase::Play;
            view_sim.victim = Victim::Hanging;
            let t = view_sim.time * 0.12;
            let p = &mut view_sim.players[0];
            p.hidden = None;
            p.alive = true;
            p.chained = false;
            p.pos = Vec2::new(t.sin() * 4.2, -1.0 + t.cos() * 4.2);
            p.yaw = t;
            p.pitch = -0.12;
            p.dread = 0.5;
            p.heat = 0.5;
            p.skin = 0.0;
            view_sim.cook.pos = Vec2::new(-30.0, 0.0);
            v = 0;
        }
        let s: &Sim = &view_sim;
        let me = &s.players[v];
        let mut renderer = self.renderer.take().unwrap();
        renderer.set_resolution_scale(res);
        renderer.resize_if_needed(gl, size)?;
        renderer.set_time(s.time);
        renderer.set_overlay(Some(ScreenOverlay {
            centre_px: [me.heat, me.dread],
            half_diag_px: 1.0,
            inner: me.pain,
            outer: 0.0,
            ring_alpha: [0.0; dust_engine::renderer::VIGNETTE_RINGS],
            grain_offset: [0.0, 0.0],
            grain_tile_px: 1.0,
            grain_strength: 0.0,
        }));
        renderer.begin_scene(gl);
        scene::render(gl, self.gfx.as_ref().unwrap(), s, v, internal, aspect, self.screen != Screen::Title);
        let fade = match s.phase {
            Phase::Card(t) => (1.0 - (t - 0.2) / 1.2).clamp(0.0, 1.0).max(if t < 0.2 { 1.0 } else { 0.0 }),
            Phase::Dead(t) => (t / 3.5).clamp(0.0, 1.0),
            Phase::Ending(_) => 0.9,
            _ => 0.0,
        };
        let fade = if self.screen == Screen::Title || s.phase == Phase::Lobby { 0.0 } else { fade.max((1.0 - s.time / 1.0).clamp(0.0, 1.0)) };
        let tint = if matches!(s.phase, Phase::Dead(_)) { [0.35, 0.0, 0.02] } else { [0.0, 0.0, 0.0] };
        let post = PostParams { color_levels: 256.0, dither_strength: 0.0, tint_color: tint, tint_strength: fade };
        renderer.present(gl, size, &post);
        self.renderer = Some(renderer);

        // Name tags float over friends.
        let vp = scene::proj(s, v, aspect) * scene::cam_world(s, v).inverse();
        let mut tags: Vec<(Pos2, String, Color32, f32)> = Vec::new();
        if self.screen != Screen::Title {
            for (i, p) in s.players.iter().enumerate() {
                if i == v || !p.connected || p.hidden.is_some() {
                    continue;
                }
                let head = if p.alive { 2.25 } else { 2.3 };
                let c = vp * Vec4::new(p.pos.x, head, p.pos.y, 1.0);
                if c.w > 0.2 {
                    let nx = c.x / c.w;
                    let ny = c.y / c.w;
                    if nx.abs() < 1.1 && ny.abs() < 1.1 {
                        let col = sim::COLORS[p.color as usize % 4];
                        let nm = if p.alive { p.name.clone() } else { format!("{} (duck)", p.name) };
                        tags.push((Pos2::new(nx * 0.5 + 0.5, 1.0 - (ny * 0.5 + 0.5)), nm, Color32::from_rgb((col[0] * 255.0) as u8, (col[1] * 255.0) as u8, (col[2] * 255.0) as u8), c.w));
                    }
                }
            }
        }
        // Interface.
        let screen = self.screen;
        let cursor = self.cursor;
        let items = self.title_items();
        let screen_t = self.screen_t;
        let endings = self.save.endings;
        let prompt = if screen == Screen::Playing { s.prompt(v) } else { None };
        let notes_n = s.notes_found();
        let is_host = matches!(self.mode, Mode::Host(_));
        let is_client = matches!(self.mode, Mode::Client(_));
        let ip = if is_host { format!("{}:{}", net::local_ip(), net::PORT) } else { String::new() };
        let join_text = self.join_text.clone();
        let notice = self.notice.clone();
        let (hat, color) = (self.hat, self.color);
        let sim_ref = s;
        let es = self.egui.as_mut().unwrap();
        let out = es.run(size, |c| {
            let p = c.layer_painter(LayerId::new(Order::Foreground, dust_engine::ui::egui::Id::new("scald")));
            let r = c.screen_rect();
            for (pos, name, col, w) in &tags {
                let a = (255.0 * (1.0 - (w / 22.0)).clamp(0.2, 1.0)) as u8;
                let pos = Pos2::new(r.min.x + pos.x * r.width(), r.min.y + pos.y * r.height());
                text(&p, pos, Align2::CENTER_BOTTOM, name, 14.0, Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), a));
            }
            match screen {
                Screen::Title => draw_title(&p, r, &items, cursor, screen_t, endings, hat, color, &notice),
                Screen::JoinEntry => draw_join(&p, r, &join_text, &notice, screen_t),
                Screen::Paused => {
                    draw_hud(&p, r, sim_ref, v, None, notes_n);
                    draw_menu(&p, r, "PAUSED", &["RESUME", "SAVE AND QUIT TO TITLE", "QUIT"], cursor);
                }
                Screen::Playing => {
                    draw_hud(&p, r, sim_ref, v, prompt.as_deref(), notes_n);
                    draw_phase(&p, r, sim_ref, v, screen_t, is_host, is_client, &ip);
                }
            }
        });
        es.paint(size, out);

        if let Some(sh) = self.shots.as_mut() {
            if let Some(shot) = sh.list.get(sh.idx) {
                if sh.frame >= shot.settle {
                    let (w, h) = (size.0 as usize, size.1 as usize);
                    let mut buf = vec![0u8; w * h * 4];
                    unsafe {
                        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                        gl.read_buffer(glow::BACK);
                        gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
                        gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(&mut buf));
                    }
                    let mut flipped = vec![0u8; buf.len()];
                    for row in 0..h {
                        flipped[(h - 1 - row) * w * 4..(h - row) * w * 4].copy_from_slice(&buf[row * w * 4..(row + 1) * w * 4]);
                    }
                    let path = sh.dir.join(format!("{}.png", shot.name));
                    let _ = image::save_buffer(&path, &flipped, w as u32, h as u32, image::ColorType::Rgba8);
                    log::info!("wrote {}", path.display());
                    sh.idx += 1;
                    sh.frame = 0;
                }
            }
        }
        Ok(())
    }
}

impl Scald {
    /// Reads the keyboard, mouse and pad into one SimInput (look as deltas).
    fn read_input(&self, ctx: &Context, dt: f32, paused: bool) -> SimInput {
        let inp = &ctx.input;
        let mut si = SimInput { hat: self.hat, color: self.color, ..Default::default() };
        if paused {
            return si;
        }
        let k = |c: Keycode| if inp.is_key_down(c) { 1.0f32 } else { 0.0 };
        let (lx, ly) = inp.left_stick();
        let (mx, my) = inp.mouse_delta();
        let (rx, ry) = inp.right_stick();
        si.mv = ((k(Keycode::D) - k(Keycode::A) + lx).clamp(-1.0, 1.0), (k(Keycode::W) - k(Keycode::S) - ly).clamp(-1.0, 1.0));
        si.look = (mx as f32 * 0.0025 + rx * 2.4 * dt, my as f32 * 0.0025 + ry * 1.7 * dt);
        si.run = inp.is_key_down(Keycode::LShift) || inp.controller_button_down(Pad::LeftShoulder);
        si.crouch = inp.is_key_down(Keycode::LCtrl) || inp.is_key_down(Keycode::C) || inp.controller_button_down(Pad::B);
        si.act = inp.just_pressed(Keycode::E) || inp.just_pressed(Keycode::Return) || inp.just_pressed(Keycode::Space) || inp.controller_just_pressed(Pad::A);
        si.free = inp.just_pressed(Keycode::F) || inp.controller_just_pressed(Pad::X);
        si.quack = inp.just_pressed(Keycode::Q) || inp.controller_just_pressed(Pad::Y);
        si.shove = inp.just_pressed(Keycode::G) || inp.controller_just_pressed(Pad::RightShoulder);
        si.drop = inp.just_pressed(Keycode::R) || inp.controller_just_pressed(Pad::DPadLeft);
        si
    }

    /// Advances the game one frame in whichever mode we are in.
    fn tick(&mut self, ctx: &mut Context, dt: f32, paused: bool) {
        PAD.with(|p| p.set(ctx.input.last_device() == dust_engine::input::Device::Controller));
        let shots_on = self.shots.is_some();
        let mut si = self.read_input(ctx, dt, paused);
        if shots_on {
            si = SimInput::default();
        }
        // Lobby controls.
        if self.sim.phase == Phase::Lobby && !paused {
            let inp = &ctx.input;
            if inp.just_pressed(Keycode::H) {
                self.hat = (self.hat + 1) % sim::HATS as u8;
            }
            if inp.just_pressed(Keycode::J) {
                self.color = (self.color + 1) % 4;
            }
            si.hat = self.hat;
            si.color = self.color;
        }
        let lobby_start = self.sim.phase == Phase::Lobby && !paused && (ctx.input.just_pressed(Keycode::Return) || ctx.input.controller_just_pressed(Pad::A));
        let ending_exit = matches!(self.sim.phase, Phase::Ending(_)) && self.screen_t > 3.0 && !shots_on && !paused && si.act;
        match &mut self.mode {
            Mode::Solo => {
                if !paused {
                    self.sim.step_all(&[si], dt);
                    let ev = self.sim.events.clone();
                    self.handle_events(ev);
                }
            }
            Mode::Host(h) => {
                h.poll(&mut self.sim);
                if lobby_start {
                    self.sim.cook_enabled = true;
                    self.sim.new_game();
                }
                let inputs = h.inputs(si, self.sim.players.len());
                self.sim.step_all(&inputs, dt);
                h.note_events(&self.sim.events);
                h.broadcast(&self.sim, dt);
                let ev = self.sim.events.clone();
                self.handle_events(ev);
            }
            Mode::Client(c) => {
                let events = c.poll();
                if !c.connected() {
                    self.notice = "the host went away".into();
                    self.leave_to_title();
                    return;
                }
                if let Some(me) = c.me {
                    self.viewer = me;
                }
                if c.fresh {
                    if let Some(snap) = c.latest.take() {
                        c.fresh = false;
                        self.sim = snap;
                        let me = self.viewer.min(self.sim.players.len() - 1);
                        let auth = self.sim.players[me].pos;
                        if self.pred.distance(auth) > 1.4 {
                            self.pred = auth;
                        } else {
                            self.pred += (auth - self.pred) * 0.25;
                        }
                    }
                }
                // Our own look is ours; send it absolute. Movement is predicted.
                self.look.0 -= si.look.0;
                self.look.1 = (self.look.1 - si.look.1).clamp(-1.4, 1.4);
                let mut out = si;
                out.look = (0.0, 0.0);
                out.abs_look = Some(self.look);
                if !paused || true {
                    c.send(&out);
                }
                let me = self.viewer.min(self.sim.players.len() - 1);
                let p = &self.sim.players[me];
                if p.alive && !p.chained && p.hidden.is_none() && p.stun <= 0.0 && self.sim.phase == Phase::Play && p.reading.is_none() {
                    let fwd = Vec2::new(-self.look.0.sin(), -self.look.0.cos());
                    let right = Vec2::new(-fwd.y, fwd.x);
                    let wish = fwd * si.mv.1 + right * si.mv.0;
                    let speed = if si.crouch { 1.1 } else if si.run && p.stamina > 0.05 { 3.6 } else { 2.2 };
                    self.pred = sim::resolve(self.pred + wish.normalize_or_zero() * wish.length().min(1.0) * speed * dt, sim::PLAYER_R, &sim::solids());
                } else {
                    self.pred = p.pos;
                }
                self.handle_events(events);
            }
        }
        if lobby_start && matches!(self.mode, Mode::Solo) {
            self.sim.new_game();
        }
        if ending_exit {
            self.leave_to_title();
        }
        // Smooth everyone else's motion for display.
        let n = self.sim.players.len();
        if self.smooth.len() != n {
            self.smooth = self.sim.players.iter().map(|p| p.pos).collect();
        }
        let k = 1.0 - (-14.0 * dt).exp();
        for (i, p) in self.sim.players.iter().enumerate() {
            let d = p.pos - self.smooth[i];
            self.smooth[i] = if d.length() > 3.0 { p.pos } else { self.smooth[i] + d * k };
        }
        let dc = self.sim.cook.pos - self.smooth_cook;
        self.smooth_cook = if dc.length() > 4.0 { self.sim.cook.pos } else { self.smooth_cook + dc * k };
    }

    /// The state to draw: on a client, smoothed and with our own look.
    fn view_sim(&self, viewer: usize) -> Sim {
        let mut s = self.sim.clone();
        if let Mode::Client(_) = self.mode {
            for (i, p) in s.players.iter_mut().enumerate() {
                if i == viewer {
                    p.pos = self.pred;
                    p.yaw = self.look.0;
                    p.pitch = self.look.1;
                } else if let Some(sm) = self.smooth.get(i) {
                    p.pos = *sm;
                }
            }
            s.cook.pos = self.smooth_cook;
        }
        s
    }
}

const BONE: Color32 = Color32::from_rgb(214, 210, 200);
const BLOOD: Color32 = Color32::from_rgb(190, 24, 36);
const NEON: Color32 = Color32::from_rgb(40, 255, 110);
const MAG: Color32 = Color32::from_rgb(255, 30, 190);

thread_local! {
    static PAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Rewrites keyboard hints as controller buttons while a pad is the last device used.
fn pk(s: &str) -> std::borrow::Cow<'_, str> {
    if !PAD.with(|p| p.get()) {
        return std::borrow::Cow::Borrowed(s);
    }
    let mut o = s.to_string();
    for (k, v) in [
        ("WASD move  E act  F unlock  Q quack  G shove  R soap  SHIFT run  CTRL crouch", "STICK move  A act  X unlock  Y quack  RB shove  D-PAD LEFT soap  LB run  B crouch"),
        ("[E] STRUGGLE", "[A] STRUGGLE"),
        ("[E] lower the guest    [F] unlock the shackles", "[A] lower the guest    [X] unlock the shackles"),
        ("[E] lower the guest    [F] shackles (key needed)", "[A] lower the guest    [X] shackles (key needed)"),
        ("[R] drop soap", "[D-PAD LEFT] drop soap"),
        ("[G] shove", "[RB] shove"),
        ("[Q] quack", "[Y] quack"),
        ("Press R to drop", "Press D-PAD LEFT to drop"),
        ("[E] close", "[A] close"),
        ("[E] begin", "[A] begin"),
        ("[E] return to title", "[A] return to title"),
        ("[ENTER] start the night", "[A] start the night"),
        ("host to press ENTER", "host to press A"),
        ("ESC back", "B back"),
    ] {
        o = o.replace(k, v);
    }
    std::borrow::Cow::Owned(o)
}

fn text(p: &Painter, pos: Pos2, a: Align2, s: &str, size: f32, c: Color32) {
    let s = &*pk(s);
    p.text(pos + EVec::new(1.5, 1.5), a, s, FontId::monospace(size), Color32::BLACK);
    p.text(pos, a, s, FontId::monospace(size), c);
}

fn wrapped(p: &Painter, pos: Pos2, s: &str, size: f32, c: Color32, width: f32) -> f32 {
    let s = &*pk(s);
    let g = p.layout(s.to_string(), FontId::monospace(size), c, width);
    let h = g.size().y;
    p.galley(pos, g, c);
    h
}

fn veil(p: &Painter, r: Rect, a: u8) {
    p.rect_filled(r, Rounding::ZERO, Color32::from_black_alpha(a));
}

fn col32(i: u8) -> Color32 {
    let c = sim::COLORS[i as usize % 4];
    Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8)
}

const HAT_NAMES: [&str; 5] = ["PARTY CONE", "SOUP POT", "TALL BOY", "DUCK ON HEAD", "NO HAT (BORING)"];

fn draw_title(p: &Painter, r: Rect, items: &[&str], cursor: usize, t: f32, endings: [bool; 4], hat: u8, color: u8, notice: &str) {
    let a = (t / 1.5).clamp(0.0, 1.0);
    let c = r.center();
    text(p, Pos2::new(c.x, r.min.y + r.height() * 0.2), Align2::CENTER_CENTER, "SCALD", r.height() * 0.2, Color32::from_rgba_unmultiplied(190, 24, 36, (255.0 * a) as u8));
    text(p, Pos2::new(c.x, r.min.y + r.height() * 0.34), Align2::CENTER_CENTER, "a co-op horror about being soup", r.height() * 0.03, Color32::from_rgba_unmultiplied(214, 210, 200, (200.0 * a) as u8));
    for (i, it) in items.iter().enumerate() {
        let sel = i == cursor;
        let y = r.min.y + r.height() * 0.5 + i as f32 * r.height() * 0.07;
        text(p, Pos2::new(c.x, y), Align2::CENTER_CENTER, &format!("{}{}", if sel { "> " } else { "  " }, it), r.height() * 0.04, if sel { NEON } else { BONE });
    }
    text(p, Pos2::new(c.x, r.max.y - 70.0), Align2::CENTER_CENTER, &format!("[H] hat: {}     [J] colour", HAT_NAMES[hat as usize % 5]), 15.0, col32(color));
    if !notice.is_empty() {
        text(p, Pos2::new(c.x, r.max.y - 100.0), Align2::CENTER_CENTER, notice, 15.0, MAG);
    }
    let seen = endings.iter().filter(|e| **e).count();
    text(p, Pos2::new(c.x, r.max.y - 34.0), Align2::CENTER_CENTER, &format!("endings seen {seen}/3    WASD move  E act  F unlock  Q quack  G shove  R soap  SHIFT run  CTRL crouch"), 12.0, Color32::from_rgb(130, 126, 120));
}

fn draw_join(p: &Painter, r: Rect, ip: &str, notice: &str, t: f32) {
    veil(p, r, 220);
    let c = r.center();
    text(p, Pos2::new(c.x, c.y - 90.0), Align2::CENTER_CENTER, "JOIN A FRIEND", 34.0, BLOOD);
    text(p, Pos2::new(c.x, c.y - 30.0), Align2::CENTER_CENTER, "type the host's address (like 192.168.1.20 or 100.64.0.3:7777), then ENTER", 16.0, BONE);
    let cur = if (t * 2.0) as i32 % 2 == 0 { "_" } else { " " };
    text(p, Pos2::new(c.x, c.y + 20.0), Align2::CENTER_CENTER, &format!("{ip}{cur}"), 30.0, NEON);
    if !notice.is_empty() {
        text(p, Pos2::new(c.x, c.y + 80.0), Align2::CENTER_CENTER, notice, 15.0, MAG);
    }
    text(p, Pos2::new(c.x, r.max.y - 40.0), Align2::CENTER_CENTER, "ESC back", 14.0, Color32::from_rgb(130, 126, 120));
}

fn draw_menu(p: &Painter, r: Rect, title: &str, items: &[&str], cursor: usize) {
    veil(p, r, 160);
    let c = r.center();
    text(p, Pos2::new(c.x, c.y - 80.0), Align2::CENTER_CENTER, title, 36.0, BLOOD);
    for (i, it) in items.iter().enumerate() {
        let sel = i == cursor;
        text(p, Pos2::new(c.x, c.y + i as f32 * 34.0), Align2::CENTER_CENTER, &format!("{}{}", if sel { "> " } else { "  " }, it), 22.0, if sel { NEON } else { BONE });
    }
}

fn draw_hud(p: &Painter, r: Rect, s: &Sim, v: usize, prompt: Option<&str>, notes_n: usize) {
    let me = &s.players[v];
    if !matches!(s.phase, Phase::Play) || me.reading.is_some() {
        return;
    }
    let pad = 16.0;
    let grey = Color32::from_rgb(150, 146, 140);
    text(p, Pos2::new(r.min.x + pad, r.min.y + pad), Align2::LEFT_TOP, if me.alive { sim::ROOM_NAMES[sim::room_at(me.pos)] } else { "RUBBER DUCK (QUACK WITH Q)" }, 15.0, grey);
    let has_key = s.players.iter().any(|p| p.has_key);
    text(p, Pos2::new(r.max.x - pad, r.min.y + pad), Align2::RIGHT_TOP, &format!("NIGHT {}   NOTES {}/6{}", s.night + 1, notes_n, if has_key { "   KEY" } else { "" }), 15.0, grey);
    if s.players.len() > 1 {
        for (i, p2) in s.players.iter().enumerate().filter(|(_, p)| p.connected) {
            let col = col32(p2.color);
            let st = if !p2.alive { "duck".to_string() } else { format!("skin {}%", ((1.0 - p2.skin) * 100.0) as i32) };
            text(p, Pos2::new(r.max.x - pad, r.min.y + pad + 22.0 + i as f32 * 18.0), Align2::RIGHT_TOP, &format!("{}  {}", p2.name, st), 13.0, col);
        }
    }
    if me.alive {
        let w = 180.0;
        let y = r.max.y - pad - 12.0;
        text(p, Pos2::new(r.min.x + pad, y - 18.0), Align2::LEFT_BOTTOM, "SKIN", 13.0, BONE);
        let bar = Rect::from_min_size(Pos2::new(r.min.x + pad, y - 12.0), EVec::new(w, 8.0));
        p.rect_filled(bar, Rounding::ZERO, Color32::from_rgb(30, 10, 12));
        p.rect_filled(Rect::from_min_size(bar.min, EVec::new(w * (1.0 - me.skin), 8.0)), Rounding::ZERO, if me.skin > 0.7 { BLOOD } else { BONE });
        let sb = Rect::from_min_size(Pos2::new(r.min.x + pad, y), EVec::new(w, 3.0));
        p.rect_filled(sb, Rounding::ZERO, Color32::from_rgb(20, 20, 20));
        p.rect_filled(Rect::from_min_size(sb.min, EVec::new(w * me.stamina, 3.0)), Rounding::ZERO, Color32::from_rgb(120, 120, 116));
    }
    if s.victim == Victim::Hanging && s.night < 4 && s.pressure > 0.5 {
        text(p, Pos2::new(r.center().x, r.min.y + pad + 40.0), Align2::CENTER_TOP, "the water is about to boil", 14.0, if (s.time * 3.0) as i32 % 2 == 0 { MAG } else { BONE });
    }
    if let Some(m) = prompt {
        text(p, Pos2::new(r.center().x, r.max.y - 64.0), Align2::CENTER_CENTER, m, 18.0, if me.chained { MAG } else { BONE });
    } else if !me.alive {
        text(p, Pos2::new(r.center().x, r.max.y - 64.0), Align2::CENTER_CENTER, "[Q] QUACK  (Harrow comes to see who is quacking)", 17.0, Color32::from_rgb(255, 220, 60));
    }
    if let Some((line, t)) = &s.say {
        let a = (t / 0.6).clamp(0.0, 1.0);
        let w = (r.width() * 0.6).min(900.0);
        let g = p.layout(line.clone(), FontId::monospace(17.0), Color32::from_rgba_unmultiplied(230, 224, 214, (255.0 * a) as u8), w);
        let size = g.size();
        let pos = Pos2::new(r.center().x - size.x / 2.0, r.max.y - 140.0 - size.y);
        p.rect_filled(Rect::from_min_size(pos - EVec::new(10.0, 6.0), size + EVec::new(20.0, 12.0)), Rounding::ZERO, Color32::from_black_alpha((150.0 * a) as u8));
        p.galley(pos, g, BONE);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_phase(p: &Painter, r: Rect, s: &Sim, v: usize, t: f32, is_host: bool, is_client: bool, ip: &str) {
    let c = r.center();
    if let Some(i) = s.players[v].reading {
        veil(p, r, 220);
        let (title, body) = s.note(i);
        let w = r.width().min(760.0);
        text(p, Pos2::new(c.x, r.min.y + r.height() * 0.2), Align2::CENTER_CENTER, title, 24.0, NEON);
        wrapped(p, Pos2::new(c.x - w / 2.0, r.min.y + r.height() * 0.3), body, 18.0, BONE, w);
        text(p, Pos2::new(c.x, r.max.y - 50.0), Align2::CENTER_CENTER, "[E] close", 16.0, MAG);
        return;
    }
    match s.phase {
        Phase::Lobby => {
            veil(p, r, 140);
            text(p, Pos2::new(c.x, r.min.y + r.height() * 0.14), Align2::CENTER_CENTER, "THE LOBBY (a locker room, spiritually)", 28.0, BLOOD);
            if is_host {
                text(p, Pos2::new(c.x, r.min.y + r.height() * 0.24), Align2::CENTER_CENTER, &format!("friends type this to join:  {ip}"), 20.0, NEON);
                text(p, Pos2::new(c.x, r.min.y + r.height() * 0.29), Align2::CENTER_CENTER, "(same wifi, or a Tailscale / Radmin / port-forward address over the internet)", 13.0, Color32::from_rgb(150, 146, 140));
            } else if is_client {
                text(p, Pos2::new(c.x, r.min.y + r.height() * 0.24), Align2::CENTER_CENTER, "waiting for the host to press ENTER", 20.0, NEON);
            }
            for (i, pl) in s.players.iter().enumerate().filter(|(_, p)| p.connected) {
                let y = r.min.y + r.height() * 0.4 + i as f32 * 36.0;
                text(p, Pos2::new(c.x, y), Align2::CENTER_CENTER, &format!("{}{}   hat: {}", if i == v { "> " } else { "  " }, if pl.name.is_empty() { "FRIEND" } else { &pl.name }, HAT_NAMES[pl.hat as usize % 5]), 22.0, col32(pl.color));
            }
            text(p, Pos2::new(c.x, r.max.y - 80.0), Align2::CENTER_CENTER, "[H] change hat    [J] change colour", 16.0, BONE);
            if is_host {
                text(p, Pos2::new(c.x, r.max.y - 50.0), Align2::CENTER_CENTER, "[ENTER] start the night", 20.0, NEON);
            }
        }
        Phase::Card(ct) => {
            veil(p, r, 200);
            let n = &story::NIGHTS[s.night];
            text(p, Pos2::new(c.x, r.min.y + r.height() * 0.2), Align2::CENTER_CENTER, n.title, 30.0, BLOOD);
            let mut y = r.min.y + r.height() * 0.32;
            for (i, l) in n.intro.iter().enumerate() {
                let a = ((ct - i as f32 * 0.9) / 0.8).clamp(0.0, 1.0);
                if a > 0.0 {
                    y += wrapped(p, Pos2::new(c.x - r.width().min(900.0) * 0.4, y), l, 19.0, Color32::from_rgba_unmultiplied(214, 210, 200, (255.0 * a) as u8), r.width().min(900.0) * 0.8) + 14.0;
                }
            }
            if ct > 4.0 {
                text(p, Pos2::new(c.x, r.max.y - 50.0), Align2::CENTER_CENTER, "[E] begin", 16.0, NEON);
            }
            if s.deaths > 0 {
                text(p, Pos2::new(c.x, r.max.y - 90.0), Align2::CENTER_CENTER, &format!("everybody has been soup {} time(s)", s.deaths), 14.0, Color32::from_rgb(150, 40, 46));
            }
        }
        Phase::Dead(dt) => {
            let a = (dt / 1.5).clamp(0.0, 1.0);
            text(p, Pos2::new(c.x, c.y), Align2::CENTER_CENTER, "SCALDED", 64.0, Color32::from_rgba_unmultiplied(220, 20, 30, (255.0 * a) as u8));
            text(p, Pos2::new(c.x, c.y + 56.0), Align2::CENTER_CENTER, "the night begins again (with the duck)", 18.0, Color32::from_rgba_unmultiplied(214, 210, 200, (200.0 * a) as u8));
        }
        Phase::Ending(i) => {
            veil(p, r, 120);
            let e = &story::ENDINGS[i];
            text(p, Pos2::new(c.x, r.min.y + r.height() * 0.2), Align2::CENTER_CENTER, e.title, 34.0, BLOOD);
            let w = r.width().min(820.0);
            let mut y = r.min.y + r.height() * 0.34;
            for (k, l) in e.lines.iter().enumerate() {
                let a = ((t - k as f32 * 1.2) / 1.0).clamp(0.0, 1.0);
                if a > 0.0 {
                    y += wrapped(p, Pos2::new(c.x - w / 2.0, y), l, 19.0, Color32::from_rgba_unmultiplied(214, 210, 200, (255.0 * a) as u8), w) + 14.0;
                }
            }
            if t > 4.0 {
                text(p, Pos2::new(c.x, r.max.y - 50.0), Align2::CENTER_CENTER, "[E] return to title", 16.0, NEON);
            }
        }
        _ => {}
    }
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    App::run("SCALD", 1280, 720, Scald::new())
}

#[allow(dead_code)]
fn _unused(_: Vec3) {}
