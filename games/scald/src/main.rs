//! SCALD: first-person horror in a boiling room. `sim` is the whole game
//! with no window (the tests drive it); `scene` draws it at 480x270 through
//! the grainy post shader; this file is input, screens and screenshots.

mod audio;
mod save;
mod scene;
mod sim;
mod story;
#[cfg(test)]
mod tests;

use anyhow::Result;
use dust_engine::app::{App, Context, Game};
use dust_engine::glam::Mat4;
use dust_engine::glow::{self, HasContext};
use dust_engine::renderer::{BloomSettings, PostParams, Renderer, ScreenOverlay};
use dust_engine::sdl2::controller::Button as Pad;
use dust_engine::sdl2::event::Event as SdlEvent;
use dust_engine::sdl2::keyboard::Keycode;
use dust_engine::ui::egui::{Align2, Color32, FontId, LayerId, Order, Painter, Pos2, Rect, Rounding, Vec2 as EVec};
use dust_engine::ui::EguiState;

use sim::{Phase, Sim, SimInput, Victim};

const POST_FRAG: &str = include_str!("../assets/shaders/post.frag");
/// Internal picture height: crunchy, but readable.
const INTERNAL_H: f32 = 270.0;
const BLOOM: BloomSettings = BloomSettings { threshold: 0.75, knee: 0.25, intensity: 0.55, iterations: 2 };

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Title,
    Playing,
    Paused,
}

pub struct Scald {
    pub sim: Sim,
    pub screen: Screen,
    gfx: Option<scene::Gfx>,
    renderer: Option<Renderer>,
    egui: Option<EguiState>,
    audio: audio::Audio,
    save: save::Save,
    cursor: usize,
    screen_t: f32,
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

fn begin(a: &mut Scald, night: usize) {
    a.sim.cook_enabled = false;
    a.sim.start_night(night);
    a.sim.phase = if night == 4 { Phase::Chained(0) } else { Phase::Play };
    a.screen = Screen::Playing;
}

fn shot_list() -> Vec<Shot> {
    vec![
        Shot { name: "01_title", settle: 30, setup: |a| a.screen = Screen::Title },
        Shot { name: "02_card", settle: 40, setup: |a| {
            a.sim.start_night(0);
            a.screen = Screen::Playing;
        } },
        Shot { name: "03_kitchen", settle: 30, setup: |a| {
            begin(a, 0);
            a.sim.pos = sim::START;
        } },
        Shot { name: "04_harrow", settle: 30, setup: |a| {
            begin(a, 1);
            a.sim.pos = dust_engine::glam::Vec2::new(0.5, 3.5);
            a.sim.yaw = 0.0;
            a.sim.cook.pos = dust_engine::glam::Vec2::new(-1.2, 0.8);
            a.sim.cook.yaw = 3.14;
            a.sim.skin = 0.3;
        } },
        Shot { name: "05_boil", settle: 30, setup: |a| {
            begin(a, 2);
            a.sim.pos = dust_engine::glam::Vec2::new(0.0, 2.6);
            a.sim.pitch = 0.18;
            a.sim.victim = Victim::Lowering;
            a.sim.lowered = 0.8;
        } },
        Shot { name: "06_hands_peel", settle: 30, setup: |a| {
            begin(a, 3);
            a.sim.skin = 0.85;
            a.sim.pos = dust_engine::glam::Vec2::new(3.0, 3.0);
            a.sim.pitch = -0.5;
            a.sim.yaw = 0.3;
        } },
        Shot { name: "07_boiler_hall", settle: 20, setup: |a| {
            begin(a, 1);
            a.sim.time = 1.0;
            a.sim.pos = dust_engine::glam::Vec2::new(7.5, 0.0);
            a.sim.yaw = -1.57;
            a.sim.skin = 0.5;
        } },
        Shot { name: "08_cold_room", settle: 20, setup: |a| {
            begin(a, 0);
            a.sim.pos = dust_engine::glam::Vec2::new(-8.0, 0.0);
            a.sim.yaw = 1.57;
        } },
        Shot { name: "09_note", settle: 20, setup: |a| {
            begin(a, 0);
            a.sim.phase = Phase::Reading(4);
        } },
        Shot { name: "10_chained", settle: 40, setup: |a| {
            begin(a, 4);
            a.sim.self_lower = 0.55;
            a.sim.skin = 0.6;
            a.sim.pitch = -0.9;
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
            a.sim.hidden = Some(0);
            a.sim.pos = sim::lockers()[0];
            a.sim.cook_enabled = false;
            a.sim.cook.pos = dust_engine::glam::Vec2::new(-5.0, 1.0);
        } },
        Shot { name: "14_pause", settle: 20, setup: |a| {
            begin(a, 0);
            a.screen = Screen::Paused;
        } },
    ]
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
        Self { sim: Sim::new(), screen: Screen::Title, gfx: None, renderer: None, egui: None, audio: audio::Audio::new(), save: save::Save::load(), cursor: 0, screen_t: 0.0, shots, fixed_dt: None, quit: false }
    }

    fn new_game(&mut self) {
        self.sim.cook_enabled = true;
        self.sim.new_game();
        self.save = save::Save { endings: self.save.endings, ..Default::default() };
        self.screen = Screen::Playing;
    }

    fn continue_game(&mut self) {
        self.sim = Sim::new();
        self.save.apply(&mut self.sim);
        self.screen = Screen::Playing;
    }

    fn title_items(&self) -> Vec<&'static str> {
        let mut v = Vec::new();
        if self.save.has_run {
            v.push("CONTINUE");
        }
        v.push("NEW GAME");
        v.push("QUIT");
        v
    }

    fn autosave(&mut self) {
        self.save.capture(&self.sim);
        self.save.store();
    }

    fn handle_events(&mut self) {
        let evs = self.sim.events.clone();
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
}

fn nav(inp: &dust_engine::input::Input) -> (i32, bool, bool) {
    let up = inp.just_pressed(Keycode::Up) || inp.just_pressed(Keycode::W) || inp.controller_just_pressed(Pad::DPadUp);
    let down = inp.just_pressed(Keycode::Down) || inp.just_pressed(Keycode::S) || inp.controller_just_pressed(Pad::DPadDown);
    let ok = inp.just_pressed(Keycode::Return) || inp.just_pressed(Keycode::E) || inp.just_pressed(Keycode::Space) || inp.controller_just_pressed(Pad::A);
    let back = inp.just_pressed(Keycode::Escape) || inp.controller_just_pressed(Pad::B);
    ((down as i32) - (up as i32), ok, back)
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
        let want_mouse = self.screen == Screen::Playing && matches!(self.sim.phase, Phase::Play | Phase::Chained(_)) && !shots_on;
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
                    if ok {
                        match items[self.cursor] {
                            "CONTINUE" => self.continue_game(),
                            "NEW GAME" => self.new_game(),
                            _ => self.quit = true,
                        }
                        self.cursor = 0;
                    }
                }
            }
            Screen::Paused => {
                self.cursor = ((self.cursor as i32 + dy).rem_euclid(3)) as usize;
                if back {
                    self.screen = Screen::Playing;
                } else if ok {
                    match self.cursor {
                        0 => self.screen = Screen::Playing,
                        1 => {
                            self.autosave();
                            self.screen = Screen::Title;
                        }
                        _ => self.quit = true,
                    }
                    self.cursor = 0;
                }
            }
            Screen::Playing => {
                let phase = self.sim.phase;
                if matches!(phase, Phase::Play | Phase::Chained(_)) && (inp.just_pressed(Keycode::Escape) || inp.controller_just_pressed(Pad::Start)) && !shots_on {
                    self.screen = Screen::Paused;
                    self.cursor = 0;
                } else {
                    let k = |c: Keycode| if inp.is_key_down(c) { 1.0f32 } else { 0.0 };
                    let (lx, ly) = inp.left_stick();
                    let (mx, my) = inp.mouse_delta();
                    let (rx, ry) = inp.right_stick();
                    let mut si = SimInput {
                        mv: ((k(Keycode::D) - k(Keycode::A) + lx).clamp(-1.0, 1.0), (k(Keycode::W) - k(Keycode::S) - ly).clamp(-1.0, 1.0)),
                        look: (mx as f32 * 0.0025 + rx * 2.4 * dt, my as f32 * 0.0025 + ry * 1.7 * dt),
                        run: inp.is_key_down(Keycode::LShift) || inp.controller_button_down(Pad::LeftShoulder),
                        crouch: inp.is_key_down(Keycode::LCtrl) || inp.is_key_down(Keycode::C) || inp.controller_button_down(Pad::B),
                        act: inp.just_pressed(Keycode::E) || inp.just_pressed(Keycode::Return) || inp.just_pressed(Keycode::Space) || inp.controller_just_pressed(Pad::A),
                        free: inp.just_pressed(Keycode::F) || inp.controller_just_pressed(Pad::X),
                    };
                    if shots_on {
                        si = SimInput::default();
                    }
                    self.sim.step(&si, dt);
                    if matches!(self.sim.phase, Phase::Ending(_)) && ok && self.screen_t > 3.0 && !shots_on {
                        self.screen = Screen::Title;
                        self.cursor = 0;
                    }
                    self.handle_events();
                }
            }
        }
        let playing = self.screen == Screen::Playing;
        self.audio.update(dt, &self.sim, playing);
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
        // The title orbits the kitchen.
        let mut view_sim;
        let s: &Sim = if self.screen == Screen::Title {
            view_sim = self.sim.clone();
            view_sim.night = 1;
            view_sim.phase = Phase::Play;
            view_sim.victim = Victim::Hanging;
            view_sim.hidden = None;
            let t = view_sim.time * 0.12;
            view_sim.pos = dust_engine::glam::Vec2::new(t.sin() * 4.2, -1.0 + t.cos() * 4.2);
            view_sim.yaw = t;
            view_sim.pitch = -0.12;
            view_sim.dread = 0.5;
            view_sim.heat = 0.5;
            view_sim.skin = 0.0;
            view_sim.cook.pos = dust_engine::glam::Vec2::new(-30.0, 0.0);
            &view_sim
        } else {
            &self.sim
        };
        let mut renderer = self.renderer.take().unwrap();
        renderer.set_resolution_scale(res);
        renderer.resize_if_needed(gl, size)?;
        renderer.set_time(s.time);
        renderer.set_overlay(Some(ScreenOverlay {
            centre_px: [s.heat, s.dread],
            half_diag_px: 1.0,
            inner: s.pain,
            outer: 0.0,
            ring_alpha: [0.0; dust_engine::renderer::VIGNETTE_RINGS],
            grain_offset: [0.0, 0.0],
            grain_tile_px: 1.0,
            grain_strength: 0.0,
        }));
        renderer.begin_scene(gl);
        scene::render(gl, self.gfx.as_ref().unwrap(), s, internal, aspect, self.screen != Screen::Title);
        let fade = match s.phase {
            Phase::Card(t) => (1.0 - (t - 0.2) / 1.2).clamp(0.0, 1.0).max(if t < 0.2 { 1.0 } else { 0.0 }),
            Phase::Dead(t) => (t / 3.5).clamp(0.0, 1.0),
            Phase::Ending(_) => 0.9,
            _ => 0.0,
        };
        let fade = if self.screen == Screen::Title { 0.0 } else { fade.max((1.0 - s.time / 1.0).clamp(0.0, 1.0)) };
        let tint = if matches!(s.phase, Phase::Dead(_)) { [0.35, 0.0, 0.02] } else { [0.0, 0.0, 0.0] };
        let post = PostParams { color_levels: 256.0, dither_strength: 0.0, tint_color: tint, tint_strength: fade };
        renderer.present(gl, size, &post);
        self.renderer = Some(renderer);

        // Interface.
        let screen = self.screen;
        let cursor = self.cursor;
        let items = self.title_items();
        let screen_t = self.screen_t;
        let endings = self.save.endings;
        let prompt = if screen == Screen::Playing { s.prompt() } else { None };
        let notes_n = s.notes_found();
        let sim = s;
        let es = self.egui.as_mut().unwrap();
        let out = es.run(size, |c| {
            let p = c.layer_painter(LayerId::new(Order::Foreground, dust_engine::ui::egui::Id::new("scald")));
            let r = c.screen_rect();
            match screen {
                Screen::Title => draw_title(&p, r, &items, cursor, screen_t, endings),
                Screen::Paused => {
                    draw_hud(&p, r, sim, None, notes_n);
                    draw_menu(&p, r, "PAUSED", &["RESUME", "SAVE AND QUIT TO TITLE", "QUIT"], cursor);
                }
                Screen::Playing => {
                    draw_hud(&p, r, sim, prompt.as_deref(), notes_n);
                    draw_phase(&p, r, sim, screen_t);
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

const BONE: Color32 = Color32::from_rgb(214, 210, 200);
const BLOOD: Color32 = Color32::from_rgb(190, 24, 36);
const NEON: Color32 = Color32::from_rgb(40, 255, 110);
const MAG: Color32 = Color32::from_rgb(255, 30, 190);

fn text(p: &Painter, pos: Pos2, a: Align2, s: &str, size: f32, c: Color32) {
    p.text(pos + EVec::new(1.5, 1.5), a, s, FontId::monospace(size), Color32::BLACK);
    p.text(pos, a, s, FontId::monospace(size), c);
}

fn wrapped(p: &Painter, pos: Pos2, s: &str, size: f32, c: Color32, width: f32) -> f32 {
    let g = p.layout(s.to_string(), FontId::monospace(size), c, width);
    let h = g.size().y;
    p.galley(pos, g, c);
    h
}

fn veil(p: &Painter, r: Rect, a: u8) {
    p.rect_filled(r, Rounding::ZERO, Color32::from_black_alpha(a));
}

fn draw_title(p: &Painter, r: Rect, items: &[&str], cursor: usize, t: f32, endings: [bool; 4]) {
    let a = (t / 1.5).clamp(0.0, 1.0);
    let c = r.center();
    text(p, Pos2::new(c.x, r.min.y + r.height() * 0.24), Align2::CENTER_CENTER, "SCALD", r.height() * 0.2, Color32::from_rgba_unmultiplied(190, 24, 36, (255.0 * a) as u8));
    text(p, Pos2::new(c.x, r.min.y + r.height() * 0.38), Align2::CENTER_CENTER, "the water is always on", r.height() * 0.03, Color32::from_rgba_unmultiplied(214, 210, 200, (200.0 * a) as u8));
    for (i, it) in items.iter().enumerate() {
        let sel = i == cursor;
        let y = r.min.y + r.height() * 0.58 + i as f32 * r.height() * 0.07;
        text(p, Pos2::new(c.x, y), Align2::CENTER_CENTER, &format!("{}{}", if sel { "> " } else { "  " }, it), r.height() * 0.04, if sel { NEON } else { BONE });
    }
    let seen = endings.iter().filter(|e| **e).count();
    text(p, Pos2::new(c.x, r.max.y - 34.0), Align2::CENTER_CENTER, &format!("endings seen {seen}/3    WASD move  E act  F unlock  SHIFT run  CTRL crouch  ESC pause"), 13.0, Color32::from_rgb(130, 126, 120));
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

fn draw_hud(p: &Painter, r: Rect, s: &Sim, prompt: Option<&str>, notes_n: usize) {
    if !matches!(s.phase, Phase::Play | Phase::Chained(_)) {
        return;
    }
    let pad = 16.0;
    text(p, Pos2::new(r.min.x + pad, r.min.y + pad), Align2::LEFT_TOP, sim::ROOM_NAMES[sim::room_at(s.pos)], 15.0, Color32::from_rgb(150, 146, 140));
    text(p, Pos2::new(r.max.x - pad, r.min.y + pad), Align2::RIGHT_TOP, &format!("NIGHT {}   NOTES {}/6{}", s.night + 1, notes_n, if s.has_key { "   KEY" } else { "" }), 15.0, Color32::from_rgb(150, 146, 140));
    // Skin meter.
    let w = 180.0;
    let y = r.max.y - pad - 12.0;
    text(p, Pos2::new(r.min.x + pad, y - 18.0), Align2::LEFT_BOTTOM, "SKIN", 13.0, BONE);
    let bar = Rect::from_min_size(Pos2::new(r.min.x + pad, y - 12.0), EVec::new(w, 8.0));
    p.rect_filled(bar, Rounding::ZERO, Color32::from_rgb(30, 10, 12));
    p.rect_filled(Rect::from_min_size(bar.min, EVec::new(w * (1.0 - s.skin), 8.0)), Rounding::ZERO, if s.skin > 0.7 { BLOOD } else { BONE });
    let sb = Rect::from_min_size(Pos2::new(r.min.x + pad, y), EVec::new(w, 3.0));
    p.rect_filled(sb, Rounding::ZERO, Color32::from_rgb(20, 20, 20));
    p.rect_filled(Rect::from_min_size(sb.min, EVec::new(w * s.stamina, 3.0)), Rounding::ZERO, Color32::from_rgb(120, 120, 116));
    if s.victim == Victim::Hanging && s.night < 4 && s.pressure > 0.5 {
        text(p, Pos2::new(r.center().x, r.min.y + pad + 40.0), Align2::CENTER_TOP, "the water is about to boil", 14.0, if (s.time * 3.0) as i32 % 2 == 0 { MAG } else { BONE });
    }
    if let Some(m) = prompt {
        text(p, Pos2::new(r.center().x, r.max.y - 64.0), Align2::CENTER_CENTER, m, 18.0, BONE);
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
    if let Phase::Chained(n) = s.phase {
        text(p, Pos2::new(r.center().x, r.max.y - 64.0), Align2::CENTER_CENTER, &format!("[E] STRUGGLE  {}/10", n), 22.0, MAG);
    }
}

fn draw_phase(p: &Painter, r: Rect, s: &Sim, t: f32) {
    let c = r.center();
    match s.phase {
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
                text(p, Pos2::new(c.x, r.max.y - 90.0), Align2::CENTER_CENTER, &format!("scalded {} time(s)", s.deaths), 14.0, Color32::from_rgb(150, 40, 46));
            }
        }
        Phase::Reading(i) => {
            veil(p, r, 220);
            let (title, body) = s.note(i);
            let w = r.width().min(760.0);
            text(p, Pos2::new(c.x, r.min.y + r.height() * 0.2), Align2::CENTER_CENTER, title, 24.0, NEON);
            wrapped(p, Pos2::new(c.x - w / 2.0, r.min.y + r.height() * 0.3), body, 18.0, BONE, w);
            text(p, Pos2::new(c.x, r.max.y - 50.0), Align2::CENTER_CENTER, "[E] close", 16.0, MAG);
        }
        Phase::Dead(dt) => {
            let a = (dt / 1.5).clamp(0.0, 1.0);
            text(p, Pos2::new(c.x, c.y), Align2::CENTER_CENTER, "SCALDED", 64.0, Color32::from_rgba_unmultiplied(220, 20, 30, (255.0 * a) as u8));
            text(p, Pos2::new(c.x, c.y + 56.0), Align2::CENTER_CENTER, "the night begins again", 18.0, Color32::from_rgba_unmultiplied(214, 210, 200, (200.0 * a) as u8));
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
            let _ = Mat4::IDENTITY;
        }
        _ => {}
    }
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    App::run("SCALD", 1280, 720, Scald::new())
}
