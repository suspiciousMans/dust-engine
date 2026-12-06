//! UNDELIVERED: a mail carrier on foot through a haunted winter forest.
//! `sim` is the whole game with no window (the tests drive it); `scene`
//! draws it at 320x180; `ui` is the interface; this file turns SDL input
//! into `SimInput`/`UiInput` and runs the screens.

mod audio;
mod gfx;
mod legs;
mod models;
mod scene;
mod settings;
mod shots;
mod sim;
mod slots;
mod story;
#[cfg(test)]
mod tests;
mod ui;
mod world;

use std::path::PathBuf;

use anyhow::Result;
use dust_engine::app::{App, Context, Game};
use dust_engine::glam::{Mat4, Vec2, Vec3, Vec4};
use dust_engine::renderer::{BloomSettings, PostParams, Renderer, ScreenOverlay};
use dust_engine::sdl2::controller::{Axis as PadAxis, Button as Pad};
use dust_engine::sdl2::event::Event as SdlEvent;
use dust_engine::sdl2::keyboard::Keycode;
use dust_engine::sdl2::mouse::MouseButton;
use dust_engine::ui::EguiState;

use gfx::POST_FRAG;
use scene::{Cam, Scene};
use settings::Settings;
use sim::{Event, Phase, Sim, SimInput, ENDING_LEN, INTRO_LEN};
use story::Story;
use ui::{Action, MenuState, Metrics, SatchelOut, UiInput};

const BLOOM: BloomSettings = BloomSettings { threshold: 0.7, knee: 0.2, intensity: 0.5, iterations: 2 };
/// The internal picture height: PHOSPHOR's bit look.
const INTERNAL_H: f32 = 180.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Title,
    Playing,
    Paused,
    Settings { from_pause: bool },
    Slots { from_pause: bool },
    Satchel,
    End,
}

pub struct Undelivered {
    scene: Option<Scene>,
    renderer: Option<Renderer>,
    egui: Option<EguiState>,
    audio: audio::Audio,
    pub sim: Sim,
    pub screen: Screen,
    pub settings: Settings,
    menu: MenuState,
    settings_menu: MenuState,
    screen_t: f32,
    banner: Option<(String, String, f32, f32)>,
    wall: f32,
    pub shots: Option<shots::Tour>,
    fixed_dt: Option<f32>,
    can_continue: bool,
    slot: u32,
    slots_menu: MenuState,
    slots_armed: Option<(u32, bool)>,
    satchel_cursor: usize,
    quit: bool,
    fonts_ready: bool,
    last_mouse: (i32, i32),
    pad_active: bool,
    stick_prev: (f32, f32),
    root: PathBuf,
}

fn settings_path() -> PathBuf {
    settings::data_dir().join("settings.ron")
}

impl Undelivered {
    fn new() -> Self {
        let root = dust_engine::platform::asset_root(env!("CARGO_MANIFEST_DIR"));
        let sim = Sim::new(Story::load(&root));
        let settings = Settings::load(&settings_path());
        Self {
            scene: None,
            renderer: None,
            egui: None,
            audio: audio::Audio::new(),
            sim,
            screen: Screen::Title,
            settings,
            menu: MenuState::default(),
            settings_menu: MenuState::default(),
            screen_t: 0.0,
            banner: None,
            wall: 0.0,
            shots: shots::Tour::from_env(),
            fixed_dt: None,
            can_continue: false,
            slot: 1,
            slots_menu: MenuState::default(),
            slots_armed: None,
            satchel_cursor: 0,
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
        self.slot = slots::slot_for_new_game(&self.slot_list());
        self.sim.gentle = self.settings.slow;
        self.sim.new_game();
        self.banner = None;
        self.set_screen(Screen::Playing);
    }

    fn slot_list(&self) -> Vec<dust_engine::save::SlotInfo> {
        slots::store().list()
    }

    fn refresh_saves(&mut self) {
        self.can_continue = !self.slot_list().is_empty();
    }

    fn continue_game(&mut self) {
        match slots::latest(&self.slot_list()) {
            Some(slot) => self.load_slot(slot),
            None => self.begin_game(),
        }
    }

    fn load_slot(&mut self, slot: u32) {
        match slots::load(&slots::store(), slot) {
            Ok(s) => {
                self.slot = slot;
                self.sim.gentle = self.settings.slow;
                self.sim.apply_save(&s);
                self.banner = None;
                self.set_screen(Screen::Playing);
            }
            Err(e) => {
                log::warn!("could not load slot {slot}: {e}");
                self.set_banner("", "That save could not be read", 3.0);
            }
        }
    }

    fn save_to(&mut self, slot: u32, quiet: bool) {
        match slots::store().save(slot, &slots::label(&self.sim), &self.sim.to_save()) {
            Ok(()) => {
                self.slot = slot;
                self.refresh_saves();
                if !quiet {
                    self.set_banner("", &format!("Saved to slot {slot}"), 2.0);
                }
            }
            Err(e) => {
                log::error!("save failed: {e}");
                self.set_banner("", "Could not save", 3.0);
            }
        }
    }

    fn set_banner(&mut self, kicker: &str, title: &str, secs: f32) {
        self.banner = Some((kicker.to_uppercase(), title.to_string(), secs, secs));
    }

    fn camera(&self) -> Cam {
        let s = &self.sim;
        match (self.screen, s.phase) {
            (Screen::Title, _) => {
                let t = self.wall;
                let p = s.player.pos;
                Cam { eye: p + Vec3::new(-6.0 + (t * 0.1).sin() * 3.0, 2.4, 11.0), target: p + Vec3::new(2.0, 1.8 + (t * 0.2).sin() * 0.2, -10.0), fov: 56.0 }
            }
            (_, Phase::Ending) | (Screen::End, _) => {
                let t = s.phase_t.min(ENDING_LEN);
                let k = t / ENDING_LEN;
                let p = s.player.pos;
                Cam { eye: p + Vec3::new(-4.0 + 8.0 * k, 3.0 + 14.0 * k, 9.0 + 6.0 * k), target: p + Vec3::new(0.0, 1.5 + 6.0 * k, 0.0), fov: 56.0 }
            }
            _ => {
                let target = s.cam_target();
                let mut eye = s.cam_eye();
                let ground = s.world.ground(eye.x, eye.z) + 0.7;
                if eye.y < ground {
                    eye.y = ground;
                }
                Cam { eye, target, fov: self.settings.fov }
            }
        }
    }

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

    fn sim_input(&self, ctx: &Context) -> SimInput {
        let inp = &ctx.input;
        let sens = self.settings.sensitivity;
        let dt = 1.0 / 60.0;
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
        let mv = if mv.length() > 1.0 { mv.normalize() } else { mv };
        let (dx, dy) = inp.mouse_delta();
        let mut look = Vec2::new(dx as f32 * 0.0035, dy as f32 * 0.003) * sens;
        if inp.is_key_down(Keycode::Left) {
            look.x -= 1.8 * dt * sens;
        }
        if inp.is_key_down(Keycode::Right) {
            look.x += 1.8 * dt * sens;
        }
        let (rx, ry) = inp.right_stick();
        look += Vec2::new(rx * 2.6 * dt, ry * 1.8 * dt) * sens;
        if self.settings.invert_y {
            look.y = -look.y;
        }
        let confirm = inp.just_pressed(Keycode::Return) || inp.just_pressed(Keycode::Space) || inp.just_pressed(Keycode::E) || inp.button_just_pressed(MouseButton::Left) || inp.controller_just_pressed(Pad::A);
        let nav = (inp.just_pressed(Keycode::Down) || inp.just_pressed(Keycode::S) || self.pad_nav(inp).1) as i32 - (inp.just_pressed(Keycode::Up) || inp.just_pressed(Keycode::W) || self.pad_nav(inp).0) as i32;
        SimInput {
            mv,
            look,
            run: inp.is_key_down(Keycode::LShift) || inp.is_key_down(Keycode::RShift) || inp.pad_axis(PadAxis::TriggerRight) > 0.4,
            interact: inp.just_pressed(Keycode::E) || inp.controller_just_pressed(Pad::A),
            lantern: inp.just_pressed(Keycode::L) || inp.controller_just_pressed(Pad::X),
            flare: inp.just_pressed(Keycode::F) || inp.controller_just_pressed(Pad::RightShoulder),
            fire: inp.just_pressed(Keycode::G) || inp.controller_just_pressed(Pad::LeftShoulder),
            flask: inp.just_pressed(Keycode::R) || inp.controller_just_pressed(Pad::B),
            hunker: inp.is_key_down(Keycode::C) || inp.pad_axis(PadAxis::TriggerLeft) > 0.4,
            confirm,
            nav,
        }
    }

    fn track_device(&mut self, inp: &dust_engine::input::Input) {
        let pad = inp.controller_buttons_just_pressed().next().is_some() || inp.left_stick() != (0.0, 0.0) || inp.right_stick() != (0.0, 0.0);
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
            back: inp.just_pressed(Keycode::Escape) || inp.just_pressed(Keycode::Backspace) || inp.just_pressed(Keycode::Tab) || inp.controller_just_pressed(Pad::B) || inp.controller_just_pressed(Pad::Start) || inp.controller_just_pressed(Pad::Y),
            alt: inp.just_pressed(Keycode::Delete) || inp.just_pressed(Keycode::B) || inp.controller_just_pressed(Pad::X),
            mouse_pos_changed: (mx, my) != self.last_mouse,
        }
    }

    fn handle_sim_events(&mut self) {
        let events: Vec<Event> = self.sim.events.drain(..).collect();
        for e in events {
            self.audio.on_event(e);
            match e {
                Event::Travel(n) => {
                    let d = legs::leg(n);
                    self.set_banner(d.subtitle, d.name, 5.0);
                }
                Event::Delivered => self.set_banner("", "Delivered", 2.5),
                Event::Burned => self.set_banner("", "It burns. Someone will wait for it.", 3.0),
                Event::Collapse => self.set_banner("", "You go down in the snow", 3.5),
                Event::Taken => self.set_banner("", "It touched you. The cold goes in.", 3.0),
                Event::Plunge => self.set_banner("", "The ice gives", 2.5),
                Event::StormStart => self.set_banner("", "Whiteout", 3.0),
                Event::Dusk => self.set_banner("", "Night is coming", 3.5),
                Event::Autosave => self.save_to(self.slot, true),
                _ => {}
            }
        }
    }

    fn apply_settings(&mut self, gl: &dust_engine::glow::Context) {
        self.settings.clamp();
        if let Some(r) = self.renderer.as_mut() {
            r.set_bloom(gl, self.settings.bloom.then_some(BLOOM));
        }
        self.audio.set_volume(self.settings.volume);
        self.sim.gentle = self.settings.slow;
        if let Err(e) = self.settings.save(&settings_path()) {
            log::warn!("could not save settings: {e}");
        }
    }
}

impl Game for Undelivered {
    fn init(&mut self, ctx: &mut Context) -> Result<()> {
        let gl = ctx.gl();
        self.scene = Some(Scene::new(gl)?);
        let mut r = Renderer::new(gl, ctx.drawable_size(), INTERNAL_H / ctx.drawable_size().1.max(1) as f32, POST_FRAG)?;
        r.set_bloom(gl, self.settings.bloom.then_some(BLOOM));
        self.renderer = Some(r);
        self.egui = Some(EguiState::new(ctx.gl_arc())?);
        self.audio.set_volume(self.settings.volume);
        self.refresh_saves();
        if self.shots.is_some() {
            self.fixed_dt = Some(1.0 / 30.0);
        }
        log::info!("story loaded: {} scenes (assets {})", self.sim.story.dlg.scenes.len(), self.root.display());
        Ok(())
    }

    fn handle_event(&mut self, _ctx: &mut Context, _event: &SdlEvent) {}

    fn update(&mut self, ctx: &mut Context, real_dt: f32) -> Result<()> {
        let dt = self.fixed_dt.unwrap_or(real_dt).min(0.1);
        if let Some(mut tour) = self.shots.take() {
            tour.update(self, dt);
            if tour.finished() {
                ctx.should_quit = true;
            }
            self.shots = Some(tour);
        }
        self.wall += dt;
        self.screen_t += dt;
        let mouse_free = !matches!(self.screen, Screen::Playing) || self.shots.is_some();
        ctx.platform.sdl.mouse().set_relative_mouse_mode(!mouse_free);
        ctx.platform.sdl.mouse().show_cursor(mouse_free);
        self.track_device(&ctx.input);
        let inp = &ctx.input;
        match self.screen {
            Screen::Title => {
                self.sim.time += dt;
            }
            Screen::Playing => {
                if (inp.just_pressed(Keycode::Escape) || inp.controller_just_pressed(Pad::Start)) && self.sim.dialogue.is_none() {
                    self.set_screen(Screen::Paused);
                } else if (inp.just_pressed(Keycode::Tab) || inp.controller_just_pressed(Pad::Y)) && self.sim.phase == Phase::Play && self.sim.dialogue.is_none() {
                    self.sim.note_satchel_open();
                    self.satchel_cursor = 0;
                    self.set_screen(Screen::Satchel);
                } else {
                    if (inp.just_pressed(Keycode::Backspace) || inp.controller_just_pressed(Pad::Back)) && self.sim.tutorial {
                        self.sim.skip_guide();
                    }
                    if self.sim.phase == Phase::Intro && self.sim.phase_t > 0.8 && (inp.keys_just_pressed().next().is_some() || inp.controller_buttons_just_pressed().next().is_some()) {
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
            Screen::Satchel | Screen::Paused | Screen::Settings { .. } | Screen::Slots { .. } => {}
            Screen::End => {
                self.sim.time += dt;
            }
        }
        if let Some((_, _, left, _)) = self.banner.as_mut() {
            *left -= dt;
            if *left <= 0.0 {
                self.banner = None;
            }
        }
        self.audio.update(dt, self.screen, &self.sim);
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
        let res = (INTERNAL_H / size.1.max(1) as f32).min(1.0);
        let internal = ((size.0 as f32 * res).round(), (size.1 as f32 * res).round());

        let mut renderer = self.renderer.take().unwrap();
        renderer.set_resolution_scale(res);
        renderer.resize_if_needed(gl, size)?;
        renderer.set_time(self.sim.time);
        let w = scene::weather(&self.sim);
        renderer.set_overlay(Some(ScreenOverlay {
            centre_px: [w[0], w[1]],
            half_diag_px: 1.0,
            inner: w[2],
            outer: w[3],
            ring_alpha: [0.0; dust_engine::renderer::VIGNETTE_RINGS],
            grain_offset: [0.0, 0.0],
            grain_tile_px: 1.0,
            grain_strength: 0.0,
        }));
        renderer.begin_scene(gl);
        self.scene.as_mut().unwrap().render(gl, &self.sim, &cam, internal, aspect);
        let s = &self.sim;
        let fade = match s.phase {
            Phase::Intro => (1.0 - s.phase_t / 1.6).clamp(0.0, 1.0),
            Phase::Ending => ((s.phase_t - (ENDING_LEN - 2.5)) / 2.5).clamp(0.0, 1.0),
            _ => match s.rest {
                Some(t) if t < 2.0 => (t / 2.0).clamp(0.0, 1.0),
                Some(t) => ((sim::REST_LEN - t) / 3.0).clamp(0.0, 1.0),
                None => (1.0 - s.phase_t / 1.2).clamp(0.0, 1.0),
            },
        };
        let post = PostParams { color_levels: 256.0, dither_strength: 0.0, tint_color: [0.0, 0.0, 0.0], tint_strength: if self.screen == Screen::Playing { fade } else { 0.0 } };
        renderer.present(gl, size, &post);
        self.renderer = Some(renderer);

        // Interface.
        let mut ui_in = self.ui_input(ctx, scale);
        if self.screen_t <= 0.0 {
            ui_in.back = false;
            ui_in.confirm = false;
            ui_in.click = false;
            ui_in.alt = false;
        }
        self.last_mouse = ctx.input.mouse_pos();
        self.stick_prev = ctx.input.left_stick();
        let mut action = Action::None;
        let screen = self.screen;
        let screen_t = self.screen_t;
        let mut settings = self.settings.clone();
        let mut menu = std::mem::take(&mut self.menu);
        let mut smenu = std::mem::take(&mut self.settings_menu);
        let can_continue = self.can_continue;
        let slot_rows: Vec<ui::SlotRow> = if matches!(self.screen, Screen::Slots { .. }) {
            let list = self.slot_list();
            (1..=slots::COUNT)
                .map(|n| {
                    let info = list.iter().find(|i| i.slot == n);
                    ui::SlotRow { slot: n, label: info.map(|i| i.label.clone()), ago: info.map(|i| slots::ago(i.saved_at_unix)).unwrap_or_default(), current: n == self.slot }
                })
                .collect()
        } else {
            Vec::new()
        };
        let mut slots_menu = std::mem::take(&mut self.slots_menu);
        let mut slots_armed = self.slots_armed;
        let mut slots_out = ui::SlotsOut::None;
        let mut cursor = self.satchel_cursor;
        let mut sat_out = SatchelOut::None;
        let s = &self.sim;
        let prompt = if screen == Screen::Playing && s.phase == Phase::Play && s.dialogue.is_none() { ui::prompt_for(s) } else { None };
        let banner = self.banner.as_ref().map(|(k, t, left, total)| {
            let age = total - left;
            (k.clone(), t.clone(), (age / 0.5).clamp(0.0, 1.0).min((left / 0.8).clamp(0.0, 1.0)))
        });
        let title_banner = (s.phase == Phase::Intro && s.phase_t > 1.2 && s.phase_t < 4.8).then(|| {
            let a = ((s.phase_t - 1.2) / 1.0).clamp(0.0, 1.0).min(((4.8 - s.phase_t) / 1.0).clamp(0.0, 1.0));
            (String::new(), "UNDELIVERED".to_string(), a)
        });
        let banner = banner.or(title_banner);
        let (end_title, end_lines) = match s.ending.and_then(|i| s.story.dlg.endings.get(i)) {
            Some(e) => (e.title.clone(), e.lines.clone()),
            None => ("Unfinished".to_string(), vec!["The Post is still waiting.".to_string()]),
        };
        let dlg = s.dialogue_view().map(|v| ui::DialogueModel { speaker: v.speaker, text: v.text, visible: v.visible, choices: v.choices, cursor: v.cursor, t: v.age, line_done: v.line_done, votes: Vec::new() });
        let es = self.egui.as_mut().unwrap();
        es.ui_scale = scale;
        let install = !self.fonts_ready;
        self.fonts_ready = true;
        let out = es.run(size, |c| {
            if install {
                ui::install_fonts(c);
                return;
            }
            use dust_engine::ui::egui::{LayerId, Order};
            let p = c.layer_painter(LayerId::new(Order::Foreground, dust_engine::ui::egui::Id::new("undelivered")));
            let m = Metrics::new(c.screen_rect());
            let bn = banner.as_ref().map(|(k, t, a)| (k.as_str(), t.as_str(), *a));
            match screen {
                Screen::Title => action = ui::draw_title(&p, &m, &mut menu, can_continue, &ui_in, (screen_t / 1.6).clamp(0.0, 1.0)),
                Screen::Playing => {
                    ui::draw_hud(&p, &m, s, prompt.as_deref(), bn, fade);
                    if let Some(d) = &dlg {
                        ui::draw_dialogue(&p, &m, d);
                    }
                }
                Screen::Paused => {
                    ui::draw_hud(&p, &m, s, None, None, 0.0);
                    action = ui::draw_pause(&p, &m, &mut menu, s, &ui_in);
                }
                Screen::Satchel => sat_out = ui::draw_satchel(&p, &m, s, &mut cursor, &ui_in),
                Screen::Slots { from_pause } => slots_out = ui::draw_slots(&p, &m, &mut slots_menu, &slot_rows, from_pause, &mut slots_armed, &ui_in),
                Screen::Settings { from_pause } => action = ui::draw_settings(&p, &m, &mut smenu, &mut settings, &ui_in, from_pause),
                Screen::End => {
                    let ready = ui::draw_end(&p, &m, &end_title, &end_lines, s, screen_t);
                    if ready && ui_in.confirm {
                        action = Action::ToTitle;
                    }
                }
            }
        });
        es.paint(size, out);
        self.menu = menu;
        self.settings_menu = smenu;
        self.slots_menu = slots_menu;
        self.slots_armed = slots_armed;
        self.satchel_cursor = cursor;
        self.handle_slots(slots_out);
        match sat_out {
            SatchelOut::Close => self.set_screen(Screen::Playing),
            SatchelOut::Burn(i) => {
                self.sim.burn(i);
                self.handle_sim_events();
            }
            _ => {}
        }
        if self.screen == Screen::Satchel {
            // Reading counts: whatever is on the page is read.
            let held = self.sim.held();
            if let Some(&e) = held.get(self.satchel_cursor.min(held.len().saturating_sub(1))) {
                if self.screen_t > 0.3 {
                    self.sim.mark_read(e);
                }
            }
            if self.screen_t > 0.0 && (ctx.input.just_pressed(Keycode::R) || ctx.input.controller_just_pressed(Pad::B)) {
                self.sim.use_flask();
                self.handle_sim_events();
            }
        }
        if settings != self.settings {
            self.settings = settings;
            self.apply_settings(gl);
        }
        self.handle_action(action, ctx);
        if let Some(mut tour) = self.shots.take() {
            tour.after_render(gl, size);
            self.shots = Some(tour);
        }
        Ok(())
    }
}

impl Undelivered {
    fn handle_slots(&mut self, out: ui::SlotsOut) {
        match out {
            ui::SlotsOut::None => {}
            ui::SlotsOut::Back => {
                let back = match self.screen {
                    Screen::Slots { from_pause: true } => Screen::Paused,
                    _ => Screen::Title,
                };
                self.set_screen(back);
            }
            ui::SlotsOut::Load(slot) => self.load_slot(slot),
            ui::SlotsOut::New(slot) => {
                self.begin_game();
                self.slot = slot;
            }
            ui::SlotsOut::Save(slot) => {
                self.save_to(slot, false);
                self.set_screen(Screen::Paused);
            }
            ui::SlotsOut::Delete(slot) => {
                let _ = slots::store().delete(slot);
                self.refresh_saves();
            }
        }
    }

    fn handle_action(&mut self, action: Action, ctx: &mut Context) {
        match action {
            Action::None | Action::Changed => {}
            Action::Continue => self.continue_game(),
            Action::NewGame => self.begin_game(),
            Action::OpenSlots => {
                let from_pause = self.screen == Screen::Paused;
                self.slots_armed = None;
                self.slots_menu = MenuState::default();
                self.set_screen(Screen::Slots { from_pause });
            }
            Action::Resume => self.set_screen(Screen::Playing),
            Action::OpenSettings => {
                let from_pause = self.screen == Screen::Paused;
                self.set_screen(Screen::Settings { from_pause });
            }
            Action::OpenSatchel => {
                self.sim.note_satchel_open();
                self.satchel_cursor = 0;
                self.set_screen(Screen::Satchel);
            }
            Action::Save => self.save_to(self.slot, false),
            Action::ToTitle => {
                self.sim.new_game();
                self.sim.phase = Phase::Intro;
                self.set_screen(Screen::Title);
            }
            Action::Back => match self.screen {
                Screen::Settings { from_pause: true } | Screen::Slots { from_pause: true } => self.set_screen(Screen::Paused),
                Screen::Settings { from_pause: false } | Screen::Slots { from_pause: false } => self.set_screen(Screen::Title),
                _ => self.set_screen(Screen::Playing),
            },
            Action::Quit => ctx.should_quit = true,
        }
    }
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    App::run("UNDELIVERED", 1280, 720, Undelivered::new())
}

#[allow(dead_code)]
fn _unused(_: Mat4, _: Vec4) {}
