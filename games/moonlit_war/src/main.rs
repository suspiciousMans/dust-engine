//! MOONLIT WAR (working title): a third-person dark-fantasy walk through a
//! valley where the night never ended. See `story/story.ron` for the writing.
//!
//! Layout: `sim` is the whole game with no window attached (and is what the
//! tests drive); `scene` draws it; `ui` is the interface; this file is the
//! glue that turns SDL input into `SimInput`/`UiInput` and runs the screens.

mod audio;
mod cast;
mod dressing;
mod landmarks;
mod dialogue;
mod gfx;
mod modeling;
mod models;
mod notes;
mod props;
mod party;
mod regions;
mod scene;
mod scripting;
mod settings;
mod shots;
mod sim;
mod story;
#[cfg(test)]
mod tests;
mod ui;
mod world;

use std::path::PathBuf;

use anyhow::Result;
use dust_engine::app::{App, Context, Game};
use dust_engine::camera_rail::RailKey;
use dust_engine::glam::{Mat4, Vec2, Vec3, Vec4};
use dust_engine::sdl2::mouse::MouseButton;
use dust_engine::renderer::{BloomSettings, PostParams, Renderer};
use dust_engine::sdl2::event::Event as SdlEvent;
use dust_engine::sdl2::controller::{Axis as PadAxis, Button as Pad};
use dust_engine::sdl2::keyboard::Keycode;
use dust_engine::ui::EguiState;

use gfx::POST_FRAG;
use scene::{Cam, Scene};
use settings::Settings;
use sim::{Event, Phase, Sim, SimInput, ENDING_LEN, INTRO_LEN, REST_LEN};
use story::Story;
use ui::{Action, HudModel, MenuState, Metrics, Prompt, UiInput};
use world::{HALF, SWORD};

const BLOOM: BloomSettings = BloomSettings { threshold: 0.72, knee: 0.2, intensity: 0.6, iterations: 2 };

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Title,
    Playing,
    Paused,
    Settings { from_pause: bool },
    Map,
    Journal,
    End,
}

pub struct Moonlit {
    scene: Option<Scene>,
    renderer: Option<Renderer>,
    egui: Option<EguiState>,
    audio: audio::Audio,
    scripts: scripting::Scripts,
    pub sim: Sim,
    pub screen: Screen,
    pub settings: Settings,
    menu: MenuState,
    settings_menu: MenuState,
    /// Seconds on the current screen, for fades.
    screen_t: f32,
    banner: Option<(String, String, f32, f32)>,
    relief: Vec<f32>,
    pub journal_page: usize,
    pub shots: Option<shots::Tour>,
    fixed_dt: Option<f32>,
    pub cam_override: Option<Cam>,
    wall: f32,
    can_continue: bool,
    quit: bool,
    fonts_ready: bool,
    last_mouse: (i32, i32),
    /// The last input came from a controller: hints and prompts show button names.
    pad_active: bool,
    /// Left stick last frame, for edge-triggered menu movement.
    stick_prev: (f32, f32),
    root: PathBuf,
}

fn save_path() -> PathBuf {
    settings::data_dir().join("save.ron")
}

fn settings_path() -> PathBuf {
    settings::data_dir().join("settings.ron")
}

impl Moonlit {
    fn new() -> Self {
        let root = dust_engine::platform::asset_root(env!("CARGO_MANIFEST_DIR"));
        let sim = Sim::new(Story::load(&root));
        let settings = Settings::load(&settings_path());
        let relief = build_relief(&sim);
        Self {
            scene: None,
            renderer: None,
            egui: None,
            audio: audio::Audio::new(),
            scripts: scripting::Scripts::start(scripting::scripts_dir(&root), settings::data_dir().join("ox_cache")),
            sim,
            screen: Screen::Title,
            settings,
            menu: MenuState::default(),
            settings_menu: MenuState::default(),
            screen_t: 0.0,
            banner: None,
            relief,
            journal_page: 0,
            shots: shots::Tour::from_env(),
            fixed_dt: None,
            cam_override: None,
            wall: 0.0,
            can_continue: save_path().exists(),
            quit: false,
            fonts_ready: false,
            last_mouse: (0, 0),
            pad_active: false,
            stick_prev: (0.0, 0.0),
            root,
        }
    }

    fn set_screen(&mut self, s: Screen) {
        self.screen = s;
        self.screen_t = 0.0;
        self.menu = MenuState::default();
        self.settings_menu = MenuState::default();
    }

    fn begin_game(&mut self) {
        self.sim.restart();
        self.banner = None;
        self.set_screen(Screen::Playing);
    }

    fn continue_game(&mut self) {
        match dust_engine::save::load_from_file(&save_path()) {
            Ok(s) => {
                self.sim.restart();
                self.sim.apply_save(&s);
                self.banner = None;
                self.set_screen(Screen::Playing);
            }
            Err(e) => {
                log::warn!("could not load save: {e}");
                self.begin_game();
            }
        }
    }

    fn save_game(&mut self) {
        let path = save_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        match dust_engine::save::save_to_file(&self.sim.to_save(), &path) {
            Ok(()) => {
                self.can_continue = true;
                self.set_banner("", "Saved", 2.0);
            }
            Err(e) => log::error!("save failed: {e}"),
        }
    }

    fn set_banner(&mut self, kicker: &str, title: &str, secs: f32) {
        self.banner = Some((kicker.to_uppercase(), title.to_string(), secs, secs));
    }

    fn cam_forward_pose(&self) -> Cam {
        let s = &self.sim;
        let target = s.player.pos + Vec3::new(0.0, 1.7, 0.0);
        let dir = Vec3::new(s.cam_yaw.sin() * s.cam_pitch.cos(), s.cam_pitch.sin(), s.cam_yaw.cos() * s.cam_pitch.cos());
        let mut eye = target + dir * s.cam_dist;
        let ground = s.world.map.height_at(eye.x, eye.z) + 0.9;
        if eye.y < ground {
            eye.y = ground;
        }
        Cam { eye, target, fov: self.settings.fov }
    }

    fn camera(&self) -> Cam {
        if let Some(c) = self.cam_override {
            return c;
        }
        let s = &self.sim;
        match (self.screen, s.phase) {
            (Screen::Title, _) => {
                let t = self.wall;
                let p = s.player.pos;
                Cam {
                    eye: p + Vec3::new(-18.0 + (t * 0.05).sin() * 6.0, 9.0 + (t * 0.07).sin() * 1.5, 46.0),
                    target: p + Vec3::new(14.0 + (t * 0.04).cos() * 4.0, 11.0, -70.0),
                    fov: 58.0,
                }
            }
            (_, Phase::Intro) => {
                let r = s.rail.sample(s.phase_t);
                Cam { eye: r.eye, target: r.target, fov: 62.0 }
            }
            (_, Phase::Ending) | (Screen::End, _) => {
                let t = s.phase_t.min(ENDING_LEN);
                let p = s.player.pos;
                let k = t / ENDING_LEN;
                let gy = s.world.map.height_at(SWORD.x + 196.0, SWORD.z).max(9.0);
                Cam {
                    eye: p + Vec3::new(-16.0 + 6.0 * k, 4.0 + 9.0 * k, 18.0 - 3.0 * k),
                    target: Vec3::new(SWORD.x + 196.0, gy + 18.0 + 30.0 * k, SWORD.z),
                    fov: 60.0 + 6.0 * k,
                }
            }
            _ => self.cam_forward_pose(),
        }
    }

    fn sim_input(&self, ctx: &Context) -> SimInput {
        let inp = &ctx.input;
        let mut mv = Vec2::ZERO;
        if inp.is_key_down(Keycode::W) || inp.is_key_down(Keycode::Up) {
            mv.y += 1.0;
        }
        if inp.is_key_down(Keycode::S) || inp.is_key_down(Keycode::Down) {
            mv.y -= 1.0;
        }
        if inp.is_key_down(Keycode::D) {
            mv.x += 1.0;
        }
        if inp.is_key_down(Keycode::A) {
            mv.x -= 1.0;
        }
        let (sx, sy) = inp.left_stick();
        mv += Vec2::new(sx, -sy);
        if inp.controller_button_down(Pad::DPadUp) {
            mv.y += 1.0;
        }
        if inp.controller_button_down(Pad::DPadDown) {
            mv.y -= 1.0;
        }
        let mv = if mv.length() > 1.0 { mv.normalize() } else { mv };
        let (dx, dy) = inp.mouse_delta();
        let sens = self.settings.sensitivity;
        let mut look = Vec2::new(dx as f32 * 0.0035, dy as f32 * 0.003) * sens;
        if self.settings.invert_y {
            look.y = -look.y;
        }
        let dt = 1.0 / 60.0;
        let (rx, ry) = inp.right_stick();
        let ry = if self.settings.invert_y { -ry } else { ry };
        look += Vec2::new(rx * 2.6 * dt, ry * 1.8 * dt) * sens;
        if inp.is_key_down(Keycode::Left) {
            look.x -= 1.8 * dt * sens;
        }
        if inp.is_key_down(Keycode::Right) {
            look.x += 1.8 * dt * sens;
        }
        SimInput {
            mv,
            run: inp.is_key_down(Keycode::LShift) || inp.is_key_down(Keycode::RShift) || inp.pad_axis(PadAxis::TriggerRight) > 0.4 || inp.controller_button_down(Pad::LeftStick),
            interact: inp.just_pressed(Keycode::E) || inp.controller_just_pressed(Pad::A),
            ability: inp.just_pressed(Keycode::Q) || inp.controller_just_pressed(Pad::X),
            flare: inp.just_pressed(Keycode::F) || inp.controller_just_pressed(Pad::RightShoulder),
            look,
            confirm: inp.just_pressed(Keycode::Return) || inp.just_pressed(Keycode::Space) || inp.just_pressed(Keycode::KpEnter) || inp.just_pressed(Keycode::E) || inp.button_just_pressed(MouseButton::Left) || inp.controller_just_pressed(Pad::A),
            nav: (inp.just_pressed(Keycode::Down) || inp.just_pressed(Keycode::S) || self.pad_nav(inp).1) as i32 - (inp.just_pressed(Keycode::Up) || inp.just_pressed(Keycode::W) || self.pad_nav(inp).0) as i32,
        }
    }

    /// Menu movement from the d-pad or the left stick, edge-triggered: (up, down, left, right).
    fn pad_nav(&self, inp: &dust_engine::input::Input) -> (bool, bool, bool, bool) {
        let (sx, sy) = inp.left_stick();
        let (px, py) = self.stick_prev;
        let edge = |now: f32, was: f32| now.abs() > 0.6 && was.abs() <= 0.6;
        let up = inp.controller_just_pressed(Pad::DPadUp) || (edge(sy, py) && sy < 0.0);
        let down = inp.controller_just_pressed(Pad::DPadDown) || (edge(sy, py) && sy > 0.0);
        let left = inp.controller_just_pressed(Pad::DPadLeft) || (edge(sx, px) && sx < 0.0);
        let right = inp.controller_just_pressed(Pad::DPadRight) || (edge(sx, px) && sx > 0.0);
        (up, down, left, right)
    }

    /// Switch hint wording to whichever device was touched last.
    fn track_device(&mut self, inp: &dust_engine::input::Input) {
        let pad = inp.controller_buttons_just_pressed().next().is_some()
            || inp.left_stick() != (0.0, 0.0)
            || inp.right_stick() != (0.0, 0.0);
        let kb = inp.keys_just_pressed().next().is_some() || inp.mouse_delta() != (0, 0) || inp.buttons_just_pressed().next().is_some();
        if kb {
            self.pad_active = false;
        } else if pad {
            self.pad_active = true;
        }
        ui::set_pad(self.pad_active);
    }

    fn ui_input(&self, ctx: &Context, scale: f32) -> UiInput {
        let inp = &ctx.input;
        let (mx, my) = inp.mouse_pos();
        let (ww, wh) = ctx.platform.window.size();
        let (dw, dh) = ctx.drawable_size();
        let rx = dw as f32 / ww.max(1) as f32;
        let ry = dh as f32 / wh.max(1) as f32;
        UiInput {
            mouse: Vec2::new(mx as f32 * rx / scale, my as f32 * ry / scale),
            click: inp.button_just_pressed(MouseButton::Left),
            up: inp.just_pressed(Keycode::Up) || inp.just_pressed(Keycode::W) || self.pad_nav(inp).0,
            down: inp.just_pressed(Keycode::Down) || inp.just_pressed(Keycode::S) || self.pad_nav(inp).1,
            left: inp.just_pressed(Keycode::Left) || inp.just_pressed(Keycode::A) || self.pad_nav(inp).2,
            right: inp.just_pressed(Keycode::Right) || inp.just_pressed(Keycode::D) || self.pad_nav(inp).3,
            confirm: inp.just_pressed(Keycode::Return) || inp.just_pressed(Keycode::Space) || inp.just_pressed(Keycode::KpEnter) || inp.controller_just_pressed(Pad::A),
            back: inp.just_pressed(Keycode::Escape) || inp.just_pressed(Keycode::Backspace) || inp.controller_just_pressed(Pad::B) || inp.controller_just_pressed(Pad::Start),
            mouse_pos_changed: (mx, my) != self.last_mouse,
        }
    }

    fn handle_sim_events(&mut self) {
        let events: Vec<Event> = self.sim.events.drain(..).collect();
        for e in events {
            self.audio.on_event(e);
            match e {
                Event::EchoStart(i) => {
                    let title = self.sim.story.echoes.get(i).map(|e| e.title.clone()).unwrap_or_default();
                    self.set_banner(&format!("Echo {}", ui::roman(i as u32 + 1)), &title, 5.0);
                }
                Event::EchoEnd(_) => self.set_banner("", "Echo heard", 3.0),
                Event::NightPassed(n) => self.set_banner("", &format!("Night {}", ui::roman(n)), 4.0),
                Event::PathLit => {
                    let v = self.sim.world.spans.first().map(|s| s.verb).unwrap_or("");
                    self.set_banner("", v, 3.5)
                }
                Event::GateOpened => self.set_banner("", "The way on is open", 4.0),
                Event::Travel(r) => {
                    let info = &regions::INFO[r.min(4)];
                    self.set_banner(&format!("Region {}", ui::roman(r as u32 + 1)), info.name, 5.0);
                }
                Event::Fell => self.set_banner("", "You slip. The dream sets you back.", 2.5),
                Event::EndingStart | Event::Footstep { .. } | Event::SceneStart | Event::SceneEnd | Event::Choice | Event::Blip | Event::Stillness | Event::Stalked | Event::Flare => {}
                Event::Taken => self.set_banner("", "They were close. The dream sets you back.", 3.0),
            }
        }
    }

    fn apply_settings(&mut self, gl: &dust_engine::glow::Context) {
        self.settings.clamp();
        if let Some(r) = self.renderer.as_mut() {
            r.set_resolution_scale(self.settings.res_scale());
            r.set_bloom(gl, self.settings.bloom.then_some(BLOOM));
        }
        self.audio.set_volume(self.settings.volume);
        if let Err(e) = self.settings.save(&settings_path()) {
            log::warn!("could not save settings: {e}");
        }
    }

    /// Projects a world point to egui points, if in front of the camera.
    fn project(&self, cam: &Cam, p: Vec3, size: (u32, u32), scale: f32) -> Option<Vec2> {
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let vp = Mat4::perspective_rh_gl(cam.fov.to_radians(), aspect, 0.3, scene::FAR) * Mat4::look_at_rh(cam.eye, cam.target, Vec3::Y);
        let c = vp * Vec4::new(p.x, p.y, p.z, 1.0);
        if c.w <= 0.1 {
            return None;
        }
        let n = c.truncate() / c.w;
        Some(Vec2::new((n.x * 0.5 + 0.5) * size.0 as f32 / scale, (0.5 - n.y * 0.5) * size.1 as f32 / scale))
    }

    fn hud_model(&self) -> HudModel {
        let s = &self.sim;
        let obj = s.objective();
        let objective = s.story.objectives.get(obj).or(s.story.objectives.last()).cloned().unwrap_or_default();
        let letter = match s.phase {
            Phase::Intro => 1.0 - (s.phase_t / 1.2).clamp(0.0, 1.0) * 0.0,
            Phase::Ending => (s.phase_t / 2.0).clamp(0.0, 1.0),
            _ => 0.0,
        };
        let fade = match s.phase {
            Phase::Intro => (1.0 - s.phase_t / 1.6).clamp(0.0, 1.0).max(((s.phase_t - (INTRO_LEN - 1.2)) / 1.2).clamp(0.0, 1.0) * 0.0),
            Phase::Ending => ((s.phase_t - (ENDING_LEN - 2.5)) / 2.5).clamp(0.0, 1.0),
            Phase::Travel => (s.phase_t / (sim::TRAVEL_LEN * 0.8)).clamp(0.0, 1.0),
            _ => match s.rest {
                Some(t) if t < 2.0 => (t / 2.0).clamp(0.0, 1.0),
                Some(t) => ((REST_LEN - t) / 3.0).clamp(0.0, 1.0),
                None => (1.0 - s.phase_t / 1.4).clamp(0.0, 1.0).max(if s.fall_t > 0.0 { (s.fall_t / 1.2).min(1.0) * 0.7 } else { 0.0 }),
            },
        };
        let banner = self.banner.as_ref().map(|(k, t, left, total)| {
            let age = total - left;
            (k.clone(), t.clone(), (age / 0.6).clamp(0.0, 1.0).min((left / 0.8).clamp(0.0, 1.0)))
        });
        let title_banner = (s.phase == Phase::Intro && s.phase_t > 1.2 && s.phase_t < 8.5).then(|| {
            let a = ((s.phase_t - 1.2) / 1.5).clamp(0.0, 1.0).min(((8.5 - s.phase_t) / 1.5).clamp(0.0, 1.0));
            (String::new(), s.story.title.clone(), a)
        });
        HudModel {
            objective,
            objective_no: obj + 1,
            objective_total: 4,
            echoes: [s.has_echo(0), s.has_echo(1), s.has_echo(2)],
            night: s.night,
            subtitle: s.subtitle(),
            prompt: None,
            letterbox: letter.max(if s.echo.is_some() { 0.6 } else { 0.0 }).max(if s.dialogue.is_some() { (s.dialogue.as_ref().map_or(0.0, |d| d.age) / 0.6).min(1.0) * 0.55 } else { 0.0 }),
            banner: banner.or(title_banner),
            fade,
            center_text: None,
            controls_hint: if s.phase == Phase::Play { (1.0 - (s.phase_t - 18.0) / 3.0).clamp(0.0, 1.0) * (s.night == 0) as u8 as f32 } else { 0.0 },
            oil: (s.phase == Phase::Play && s.echo.is_none() && s.dialogue.is_none() && (s.oil < 0.999 || s.flare_t > 0.0 || s.watcher_near(50.0))).then(|| (s.oil, s.flare_t)),
            show_hud: s.phase == Phase::Play && s.echo.is_none() && s.dialogue.is_none(),
            dialogue: s.dialogue_view().map(|v| ui::DialogueModel { speaker: v.speaker, text: v.text, visible: v.visible, choices: v.choices, cursor: v.cursor, t: v.age, line_done: v.line_done }),
        }
    }
}

/// Coarse shaded relief of the whole valley for the map.
fn build_relief(sim: &Sim) -> Vec<f32> {
    let n = ui::MAP_N;
    let cell = HALF * 2.0 / n as f32;
    let mut v = vec![0.0; n * n];
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for z in 0..n {
        for x in 0..n {
            let h = sim.world.map.height_at(-HALF + (x as f32 + 0.5) * cell, -HALF + (z as f32 + 0.5) * cell);
            v[z * n + x] = h;
            lo = lo.min(h);
            hi = hi.max(h);
        }
    }
    for h in v.iter_mut() {
        *h = (*h - lo) / (hi - lo).max(1e-3);
    }
    v
}

impl Game for Moonlit {
    fn init(&mut self, ctx: &mut Context) -> Result<()> {
        let gl = ctx.gl();
        self.scene = Some(Scene::new(gl)?);
        let mut r = Renderer::new(gl, ctx.drawable_size(), self.settings.res_scale(), POST_FRAG)?;
        r.set_bloom(gl, self.settings.bloom.then_some(BLOOM));
        self.renderer = Some(r);
        self.egui = Some(EguiState::new(ctx.gl_arc())?);
        self.audio.set_volume(self.settings.volume);
        if self.shots.is_some() {
            self.fixed_dt = Some(1.0 / 30.0);
        }
        log::info!("story loaded: {} companions, {} echoes (assets {})", self.sim.story.companions.len(), self.sim.story.echoes.len(), self.root.display());
        Ok(())
    }

    fn handle_event(&mut self, _ctx: &mut Context, _event: &SdlEvent) {}

    fn update(&mut self, ctx: &mut Context, real_dt: f32) -> Result<()> {
        let dt = self.fixed_dt.unwrap_or(real_dt).min(0.1);
        self.wall += dt;
        self.screen_t += dt;
        if let Some(mut tour) = self.shots.take() {
            tour.update(self, dt);
            if tour.finished() {
                ctx.should_quit = true;
            }
            self.shots = Some(tour);
        }
        let mouse_free = !matches!(self.screen, Screen::Playing) || self.shots.is_some();
        ctx.platform.sdl.mouse().set_relative_mouse_mode(!mouse_free);
        ctx.platform.sdl.mouse().show_cursor(mouse_free && self.shots.is_none());

        self.track_device(&ctx.input);
        let inp = &ctx.input;
        match self.screen {
            Screen::Title => {
                self.sim.time += dt;
            }
            Screen::Playing => {
                if (inp.just_pressed(Keycode::Escape) || inp.controller_just_pressed(Pad::Start)) && self.shots.is_none() {
                    self.set_screen(Screen::Paused);
                } else if (inp.just_pressed(Keycode::M) || inp.controller_just_pressed(Pad::Back)) && self.sim.phase == Phase::Play {
                    self.set_screen(Screen::Map);
                } else if (inp.just_pressed(Keycode::J) || inp.controller_just_pressed(Pad::Y)) && self.sim.phase == Phase::Play && self.sim.dialogue.is_none() {
                    self.journal_page = self.sim.region;
                    self.set_screen(Screen::Journal);
                } else {
                    if self.sim.phase == Phase::Intro && self.sim.phase_t > 0.8 && (inp.keys_just_pressed().next().is_some() || inp.controller_buttons_just_pressed().next().is_some() || inp.button_just_pressed(MouseButton::Left)) {
                        self.sim.phase_t = INTRO_LEN;
                    }
                    let input = if self.shots.is_some() { SimInput::default() } else { self.sim_input(ctx) };
                    self.sim.step(&input, dt);
                    self.handle_sim_events();
                    if self.sim.phase == Phase::Finished {
                        self.set_screen(Screen::End);
                    }
                }
            }
            Screen::Journal => {
                let n = regions::REGION_COUNT;
                let nav = self.pad_nav(inp);
                if inp.just_pressed(Keycode::Right) || inp.just_pressed(Keycode::D) || nav.3 || inp.controller_just_pressed(Pad::RightShoulder) {
                    self.journal_page = (self.journal_page + 1) % n;
                }
                if inp.just_pressed(Keycode::Left) || inp.just_pressed(Keycode::A) || nav.2 || inp.controller_just_pressed(Pad::LeftShoulder) {
                    self.journal_page = (self.journal_page + n - 1) % n;
                }
                if inp.just_pressed(Keycode::J) || inp.controller_just_pressed(Pad::Y) {
                    self.set_screen(Screen::Playing);
                }
            }
            Screen::Paused | Screen::Settings { .. } | Screen::Map | Screen::End => {
                // The world holds its breath; only the clock for animation moves.
                if self.screen == Screen::End {
                    self.sim.time += dt;
                }
            }
        }
        if let Some((_, _, left, _)) = self.banner.as_mut() {
            *left -= dt;
            if *left <= 0.0 {
                self.banner = None;
            }
        }
        let night_drive = self.sim.echo.is_some() as u8 as f32;
        self.audio.update(dt, self.screen, &self.sim, night_drive);
        if self.quit {
            ctx.should_quit = true;
        }
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> Result<()> {
        let size = ctx.drawable_size();
        let gl = ctx.platform.gl.clone();
        let gl = &*gl;
        let scale = (size.1 as f32 / 720.0).max(0.7);
        let cam = self.camera();
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let res = self.settings.res_scale();
        let internal = ((size.0 as f32 * res).round(), (size.1 as f32 * res).round());

        let echo_t = scene::echo_clock(&self.sim).map(|(_, t)| t).unwrap_or(0.0);
        let mood = self.scripts.tick(self.sim.time, 1.0 / 60.0, self.sim.night, echo_t, sim::ECHO_LEN, self.sim.region_info().fog);
        self.scene.as_mut().unwrap().mood = mood;
        let mut renderer = self.renderer.take().unwrap();
        renderer.resize_if_needed(gl, size)?;
        renderer.set_time(self.sim.time);
        renderer.begin_scene(gl);
        let anim = self.sim.time;
        self.scene.as_mut().unwrap().render(gl, &self.sim, &cam, internal, aspect, anim);

        let hud = self.hud_model();
        // Post tint doubles as the fade to black.
        let post = PostParams { color_levels: 30.0, dither_strength: 1.0, tint_color: [0.0, 0.0, 0.0], tint_strength: if self.screen == Screen::Playing { hud.fade } else { 0.0 } };
        renderer.present(gl, size, &post);
        self.renderer = Some(renderer);

        // Interface.
        let mut ui_in = self.ui_input(ctx, scale);
        if self.screen_t <= 0.0 {
            // The press that opened this screen must not also act inside it.
            ui_in.back = false;
            ui_in.confirm = false;
            ui_in.click = false;
        }
        self.last_mouse = ctx.input.mouse_pos();
        self.stick_prev = ctx.input.left_stick();
        let mut hud = hud;
        if self.screen == Screen::Playing && self.sim.phase == Phase::Play {
            hud.prompt = self.prompt(&cam, size, scale);
        }
        let mut action = Action::None;
        let screen = self.screen;
        let screen_t = self.screen_t;
        let wall = self.wall;
        let mut settings = self.settings.clone();
        let mut menu = std::mem::take(&mut self.menu);
        let mut smenu = std::mem::take(&mut self.settings_menu);
        let can_continue = self.can_continue;
        let relief = std::mem::take(&mut self.relief);
        let s = &self.sim;
        let title = s.story.title.clone();
        let tagline = s.story.tagline.clone();
        let (end_kicker, ending_lines) = match s.ending.and_then(|i| s.story.endings.get(i)) {
            Some(e) => (e.title.clone(), e.lines.clone()),
            None => ("END OF THE DEMO".to_string(), s.story.ending_lines.clone()),
        };
        let fire = Vec2::new(s.fire_pos().x, s.fire_pos().z);
        let shots_mode = self.shots.is_some();
        let es = self.egui.as_mut().unwrap();
        es.ui_scale = scale;
        let install = !self.fonts_ready;
        self.fonts_ready = true;
        let out = es.run(size, |c| {
            if install {
                // Fonts apply from the next frame; draw nothing until then.
                ui::install_fonts(c);
                return;
            }
            use dust_engine::ui::egui::{LayerId, Order};
            let p = c.layer_painter(LayerId::new(Order::Foreground, dust_engine::ui::egui::Id::new("moonlit")));
            let m = Metrics::new(c.screen_rect());
            match screen {
                Screen::Title => {
                    action = ui::draw_title(&p, &m, &mut menu, &title, &tagline, can_continue, &ui_in, (screen_t / 1.6).clamp(0.0, 1.0));
                    let _ = wall;
                }
                Screen::Playing => ui::draw_hud(&p, &m, &hud),
                Screen::Paused => {
                    ui::draw_hud(&p, &m, &hud);
                    action = ui::draw_pause(&p, &m, &mut menu, s.night, s.total_found(), &ui_in);
                }
                Screen::Settings { from_pause } => {
                    action = ui::draw_settings(&p, &m, &mut smenu, &mut settings, &ui_in, from_pause);
                }
                Screen::Map => {
                    let mm = ui::MapModel {
                        relief: &relief,
                        explored: &s.explored,
                        player: Vec2::new(s.player.pos.x, s.player.pos.z),
                        player_yaw: s.player.yaw,
                        fire,
                        landmark: s.world.landmark_line.clone(),
                        gate: Some((Vec2::new(s.world.gate.x, s.world.gate.z), s.gate_open)),
                        title: s.region_info().name.to_string(),
                        echoes: s.world.echoes.iter().enumerate().map(|(i, e)| (Vec2::new(e.pos.x, e.pos.z), s.has_echo(i))).collect(),
                        river: if s.world.river { (0..40).map(|i| {
                            let z = -HALF + i as f32 * (HALF * 2.0 / 39.0);
                            Vec2::new(world::river_x(z), z)
                        }).collect() } else { Vec::new() },
                    };
                    ui::draw_map(&p, &m, &mm, s.night);
                    if ui_in.back || ui_in.confirm {
                        action = Action::Back;
                    }
                }
                Screen::Journal => {
                    let region = self.journal_page.min(regions::REGION_COUNT - 1);
                    let entries: Vec<(&str, &str, bool)> = notes::NOTES
                        .iter()
                        .enumerate()
                        .filter(|(_, n)| n.region == region)
                        .map(|(i, n)| (n.title, n.text, s.note_seen(i)))
                        .collect();
                    let seen = (0..notes::NOTES.len()).filter(|&i| s.note_seen(i)).count();
                    ui::draw_journal(&p, &m, regions::INFO[region].name, region, regions::REGION_COUNT, &entries, seen, notes::NOTES.len());
                    if ui_in.back || ui_in.confirm {
                        action = Action::Back;
                    }
                }
                Screen::End => {
                    let ready = ui::draw_end(&p, &m, &end_kicker, &ending_lines, s.total_found(), (regions::REGION_COUNT * 3) as u32, s.night, s.walked, screen_t);
                    if ready && ui_in.confirm {
                        action = Action::ToTitle;
                    }
                }
            }
        });
        es.paint(size, out);
        self.menu = menu;
        self.settings_menu = smenu;
        self.relief = relief;
        let _ = shots_mode;

        if settings != self.settings {
            self.settings = settings;
            self.apply_settings(gl);
        }
        self.handle_action(action, ctx);
        // Escape / M close the map and settings from the keyboard.
        if self.screen == Screen::Map && self.screen_t > 0.0 && (ctx.input.just_pressed(Keycode::M) || ctx.input.controller_just_pressed(Pad::Back)) {
            self.set_screen(Screen::Playing);
        }

        if let Some(mut tour) = self.shots.take() {
            tour.after_render(gl, size);
            self.shots = Some(tour);
        }
        Ok(())
    }
}

impl Moonlit {
    fn prompt(&self, cam: &Cam, size: (u32, u32), scale: f32) -> Option<Prompt> {
        let s = &self.sim;
        if s.echo.is_some() || s.dialogue.is_some() || s.queued.is_some() {
            return None;
        }
        if let Some(k) = s.span_here() {
            let at = self.project(cam, s.player.pos + Vec3::new(0.0, 3.4, 0.0), size, scale);
            return Some(Prompt { at, key: if self.pad_active { "X" } else { "Q" }, label: s.world.spans[k].verb.into() });
        }
        if let Some(i) = s.note_here() {
            let n = &notes::NOTES[i];
            let y = s.world.map.height_at(n.at.0, n.at.1);
            let at = self.project(cam, Vec3::new(n.at.0, y + 1.6, n.at.1), size, scale);
            return Some(Prompt { at, key: if self.pad_active { "A" } else { "E" }, label: if s.note_seen(i) { "Look again".into() } else { "Look closer".into() } });
        }
        if s.near_fire() && s.rest.is_none() {
            let at = self.project(cam, s.fire_pos() + Vec3::new(0.0, 3.4, 0.0), size, scale);
            return Some(Prompt { at, key: if self.pad_active { "A" } else { "E" }, label: "Rest by the fire".into() });
        }
        None
    }

    fn handle_action(&mut self, action: Action, ctx: &mut Context) {
        match action {
            Action::None | Action::Changed => {}
            Action::Continue => self.continue_game(),
            Action::NewGame => self.begin_game(),
            Action::Resume => self.set_screen(Screen::Playing),
            Action::OpenSettings => {
                let from_pause = self.screen == Screen::Paused;
                self.set_screen(Screen::Settings { from_pause });
            }
            Action::OpenMap => self.set_screen(Screen::Map),
            Action::Save => self.save_game(),
            Action::ToTitle => {
                self.sim.restart();
                self.sim.phase = Phase::Intro;
                self.set_screen(Screen::Title);
            }
            Action::Back => match self.screen {
                Screen::Settings { from_pause: true } | Screen::Map => self.set_screen(Screen::Paused),
                Screen::Settings { from_pause: false } => self.set_screen(Screen::Title),
                _ => self.set_screen(Screen::Playing),
            },
            Action::Quit => ctx.should_quit = true,
        }
    }
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let (w, h) = (1280, 720);
    App::run("Moonlit War", w, h, Moonlit::new())
}

#[allow(dead_code)]
fn _unused(_: RailKey) {}
