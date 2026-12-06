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
mod lobby;
mod dialogue;
mod gfx;
use dust_engine::mesh::modeling;
mod models;
mod notes;
mod props;
mod party;
mod regions;
mod scene;
mod scripting;
mod settings;
mod slots;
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
use lobby::{Lobby, Outcome, Src};
use party::Kind;
use sim::PadInput;
use dust_engine::sdl2::keyboard::Keycode;
use dust_engine::ui::EguiState;

use gfx::POST_FRAG;
use scene::{Cam, Scene};
use settings::Settings;
use sim::{Event, Phase, Sim, SimInput, SPAWN, ENDING_LEN, INTRO_LEN, REST_LEN};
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
    /// The save slot picker (`from_pause`: pick where to save instead of what to load).
    Slots { from_pause: bool },
    Map,
    Journal,
    /// Couch co-op: gather the party.
    Lobby,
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
    /// Which slot this game saves to.
    slot: u32,
    slots_menu: MenuState,
    slots_armed: Option<(u32, bool)>,
    quit: bool,
    fonts_ready: bool,
    last_mouse: (i32, i32),
    /// The last input came from a controller: hints and prompts show button names.
    pad_active: bool,
    lobby: Lobby,
    /// Couch co-op session: where each player's input comes from (slot order).
    sources: Vec<Src>,
    party_mode: bool,
    /// Left stick last frame, for edge-triggered menu movement.
    stick_prev: (f32, f32),
    root: PathBuf,
}

fn settings_path() -> PathBuf {
    settings::data_dir().join("settings.ron")
}

impl Moonlit {
    fn new() -> Self {
        let root = dust_engine::platform::asset_root(env!("CARGO_MANIFEST_DIR"));
        let sim = Sim::new(Story::load(&root));
        let settings = Settings::load(&settings_path());
        slots::import_legacy(&slots::store());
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
            can_continue: false,
            slot: 1,
            slots_menu: MenuState::default(),
            slots_armed: None,
            quit: false,
            fonts_ready: false,
            last_mouse: (0, 0),
            pad_active: false,
            lobby: Lobby::new(),
            sources: Vec::new(),
            party_mode: false,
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

    /// Line the four heroes up in front of the camera for the lobby.
    fn stage_lobby(&mut self) {
        self.sim.configure(&[Kind::Walker]);
        self.lobby = Lobby::new();
        let z = world::CAMP.z + 8.5;
        let xs = [-4.8f32, -1.6, 1.6, 4.8].map(|x| x + world::CAMP.x);
        let at = |sim: &Sim, x: f32| Vec3::new(x, sim.world.support(x, z, 50.0), z);
        let p = at(&self.sim, xs[0]);
        self.sim.player.pos = p;
        self.sim.player.yaw = std::f32::consts::PI;
        for c in &mut self.sim.party {
            c.moving = false;
        }
        let mut place = |kind: Kind, x: f32, sim: &mut Sim| {
            let pos = Vec3::new(x, sim.world.support(x, z, 50.0), z);
            if let Some(c) = sim.party.iter_mut().find(|c| c.kind == kind) {
                c.pos = pos;
                c.yaw = std::f32::consts::PI;
            }
        };
        place(Kind::Wizard, xs[1], &mut self.sim);
        place(Kind::Brannoc, xs[2], &mut self.sim);
        place(Kind::Wren, xs[3], &mut self.sim);
        if let Some(c) = self.sim.party.iter_mut().find(|c| c.kind == Kind::Hollow) {
            c.pos = Vec3::new(300.0, 0.0, z);
        }
        self.banner = None;
        self.set_screen(Screen::Lobby);
    }

    /// Everyone is ready: begin with the chosen characters and devices.
    fn start_party(&mut self) {
        let roster = self.lobby.roster();
        self.sources = self.lobby.sources();
        self.sim.configure(&roster);
        self.sim.shuffle = self.lobby.shuffle;
        self.party_mode = true;
        self.slot = slots::slot_for_new_game(&self.slot_list());
        self.banner = None;
        self.set_screen(Screen::Playing);
    }

    /// Players plugging in join the party; unplugged pads hand their character back.
    fn update_party_devices(&mut self, inp: &dust_engine::input::Input) {
        // Leavers first.
        let mut slot = 0;
        while slot < self.sources.len() {
            if let Src::Pad(id) = self.sources[slot] {
                if inp.pad_index(id).is_none() && self.sources.len() > 1 {
                    self.sources.remove(slot);
                    self.sim.release(slot);
                    self.set_banner("", "A player left. Their character follows.", 3.5);
                    continue;
                }
            }
            slot += 1;
        }
        // Joiners: any pad nobody uses, pressing A.
        for i in 0..inp.pad_count() {
            let Some(id) = inp.pad_id(i) else { continue };
            if self.sources.contains(&Src::Pad(id)) || !inp.pad_just_pressed(i, Pad::A) {
                continue;
            }
            if self.sim.join().is_some() {
                self.sources.push(Src::Pad(id));
            }
        }
    }

    fn begin_game(&mut self) {
        self.slot = slots::slot_for_new_game(&self.slot_list());
        self.party_mode = false;
        self.sources.clear();
        self.sim.configure(&[Kind::Walker]);
        self.banner = None;
        self.set_screen(Screen::Playing);
    }

    /// The slot list, newest first for "continue".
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
                self.party_mode = false;
                self.sources.clear();
                self.sim.configure(&[Kind::Walker]);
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

    fn save_game(&mut self) {
        self.save_to(self.slot);
    }

    fn save_to(&mut self, slot: u32) {
        match slots::store().save(slot, &slots::label(&self.sim), &self.sim.to_save()) {
            Ok(()) => {
                self.slot = slot;
                self.refresh_saves();
                self.set_banner("", &format!("Saved to slot {slot}"), 2.0);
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

    fn cam_forward_pose(&self) -> Cam {
        let s = &self.sim;
        let target = s.focus() + Vec3::new(0.0, 1.7, 0.0);
        let dir = Vec3::new(s.cam_yaw.sin() * s.cam_pitch.cos(), s.cam_pitch.sin(), s.cam_yaw.cos() * s.cam_pitch.cos());
        // The shared camera backs away as the players spread out.
        let mut eye = target + dir * (s.cam_dist + (s.spread() * 1.1).min(34.0));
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
            (Screen::Lobby, _) => {
                let (cx, z) = (world::CAMP.x, world::CAMP.z + 8.5);
                let t = self.wall;
                Cam { eye: Vec3::new(cx + 1.5 + (t * 0.2).sin() * 0.8, 2.1, z + 8.0), target: Vec3::new(cx, 1.45, z - 3.0), fov: 54.0 }
            }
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

    /// One co-op player's controls, from their own device.
    fn pad_slot(&self, inp: &dust_engine::input::Input, src: Src) -> PadInput {
        match src {
            Src::Keyboard => {
                let k = |c: Keycode| inp.is_key_down(c);
                let mut mv = Vec2::ZERO;
                mv.y += (k(Keycode::W) || k(Keycode::Up)) as i32 as f32 - (k(Keycode::S) || k(Keycode::Down)) as i32 as f32;
                mv.x += k(Keycode::D) as i32 as f32 - k(Keycode::A) as i32 as f32;
                PadInput {
                    mv: if mv.length() > 1.0 { mv.normalize() } else { mv },
                    run: k(Keycode::LShift) || k(Keycode::RShift),
                    interact: inp.just_pressed(Keycode::E),
                    ability: inp.just_pressed(Keycode::Q),
                    special: inp.just_pressed(Keycode::F),
                    swap: inp.just_pressed(Keycode::Tab),
                    nav: (inp.just_pressed(Keycode::Down) || inp.just_pressed(Keycode::S)) as i32 - (inp.just_pressed(Keycode::Up) || inp.just_pressed(Keycode::W)) as i32,
                    confirm: inp.just_pressed(Keycode::Return) || inp.just_pressed(Keycode::Space) || inp.just_pressed(Keycode::E),
                }
            }
            Src::Pad(id) => {
                let Some(i) = inp.pad_index(id) else { return PadInput::default() };
                let (sx, sy) = inp.pad_left_stick(i);
                PadInput {
                    mv: Vec2::new(sx, -sy),
                    run: inp.pad_n_axis(i, PadAxis::TriggerRight) > 0.4 || inp.pad_button_down(i, Pad::LeftStick),
                    interact: inp.pad_just_pressed(i, Pad::A),
                    ability: inp.pad_just_pressed(i, Pad::X),
                    special: inp.pad_just_pressed(i, Pad::RightShoulder),
                    swap: inp.pad_just_pressed(i, Pad::Y),
                    nav: inp.pad_just_pressed(i, Pad::DPadDown) as i32 - inp.pad_just_pressed(i, Pad::DPadUp) as i32,
                    confirm: inp.pad_just_pressed(i, Pad::A),
                }
            }
        }
    }

    fn sim_input(&self, ctx: &Context) -> SimInput {
        let inp = &ctx.input;
        let co_op = self.party_mode && self.sources.len() == self.sim.players() && self.sim.players() > 1;
        let sens = self.settings.sensitivity;
        let dt = 1.0 / 60.0;
        let confirm = inp.just_pressed(Keycode::Return) || inp.just_pressed(Keycode::Space) || inp.just_pressed(Keycode::KpEnter) || inp.just_pressed(Keycode::E) || inp.button_just_pressed(MouseButton::Left) || inp.controller_just_pressed(Pad::A);
        let nav = (inp.just_pressed(Keycode::Down) || inp.just_pressed(Keycode::S) || self.pad_nav(inp).1) as i32 - (inp.just_pressed(Keycode::Up) || inp.just_pressed(Keycode::W) || self.pad_nav(inp).0) as i32;
        let mouse_look = |inp: &dust_engine::input::Input| {
            let (dx, dy) = inp.mouse_delta();
            let mut look = Vec2::new(dx as f32 * 0.0035, dy as f32 * 0.003) * sens;
            if self.settings.invert_y {
                look.y = -look.y;
            }
            if inp.is_key_down(Keycode::Left) {
                look.x -= 1.8 * dt * sens;
            }
            if inp.is_key_down(Keycode::Right) {
                look.x += 1.8 * dt * sens;
            }
            look
        };
        let stick_look = |rx: f32, ry: f32| {
            let ry = if self.settings.invert_y { -ry } else { ry };
            Vec2::new(rx * 2.6 * dt, ry * 1.8 * dt) * sens
        };
        if co_op {
            // Each player drives their own character; player one's device also steers the camera.
            let p0 = self.pad_slot(inp, self.sources[0]);
            let look = match self.sources[0] {
                Src::Keyboard => mouse_look(inp),
                Src::Pad(id) => inp.pad_index(id).map_or(Vec2::ZERO, |i| {
                    let (rx, ry) = inp.pad_right_stick(i);
                    stick_look(rx, ry)
                }),
            };
            let mut others = [PadInput::default(); 3];
            for (k, src) in self.sources.iter().skip(1).take(3).enumerate() {
                others[k] = self.pad_slot(inp, *src);
            }
            return SimInput { mv: p0.mv, run: p0.run, interact: p0.interact, ability: p0.ability, special: p0.special, swap: p0.swap, others, look, confirm: p0.confirm, nav: p0.nav };
        }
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
        let (rx, ry) = inp.right_stick();
        let look = mouse_look(inp) + stick_look(rx, ry);
        SimInput {
            mv,
            run: inp.is_key_down(Keycode::LShift) || inp.is_key_down(Keycode::RShift) || inp.pad_axis(PadAxis::TriggerRight) > 0.4 || inp.controller_button_down(Pad::LeftStick),
            interact: inp.just_pressed(Keycode::E) || inp.controller_just_pressed(Pad::A),
            ability: inp.just_pressed(Keycode::Q) || inp.controller_just_pressed(Pad::X),
            special: inp.just_pressed(Keycode::F) || inp.controller_just_pressed(Pad::RightShoulder),
            swap: inp.just_pressed(Keycode::Tab) || inp.controller_just_pressed(Pad::Y),
            others: [PadInput::default(); 3],
            look,
            confirm,
            nav,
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
            alt: inp.just_pressed(Keycode::Delete) || inp.controller_just_pressed(Pad::X),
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
                Event::EndingStart | Event::Footstep { .. } | Event::SceneStart | Event::SceneEnd | Event::Choice | Event::Blip | Event::Stillness | Event::Stalked | Event::Flare | Event::Brace | Event::Scamper | Event::Banished | Event::Downed | Event::Revived => {}
                Event::SongStart => self.set_banner("", "The stones begin to sing", 3.0),
                Event::SongSung => self.set_banner("", "The song is whole", 4.5),
                Event::SongNote(_) | Event::SongMiss => {}
                Event::SiegeStart => self.set_banner("", "The Long Night", 4.0),
                Event::SiegeWon => self.set_banner("", "Dawn. The fire held.", 4.5),
                Event::SiegeLost => self.set_banner("", "The fire gutters", 3.5),
                Event::VaultOpened => self.set_banner("", "A seal gives way", 4.0),
                Event::Swapped => {
                    let k = self.sim.kind_of(0);
                    self.set_banner("Now playing", k.name(), 2.5);
                }
                Event::Shuffled => {
                    let who: Vec<String> = (0..self.sim.players()).map(|i| format!("P{} {}", i + 1, self.sim.kind_of(i).short())).collect();
                    self.set_banner(&who.join("   ·   "), "The dream deals the party again", 5.0);
                }
                Event::Joined => self.set_banner("", "A player joins the party", 3.0),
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
        self.sim.siege_on = self.settings.long_night;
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
            letterbox: letter.max(if s.echo.is_some() { 0.6 } else { 0.0 }).max(if s.dialogue.is_some() { (s.dialogue_view().map_or(0.0, |v| v.age) / 0.6).min(1.0) * 0.55 } else { 0.0 }),
            banner: banner.or(title_banner),
            fade,
            center_text: None,
            controls_hint: if s.phase == Phase::Play { (1.0 - (s.phase_t - 18.0) / 3.0).clamp(0.0, 1.0) * (s.night == 0) as u8 as f32 } else { 0.0 },
            flash: s.flare_t,
            skills: self.skill_views(),
            markers: Vec::new(),
            extra_prompts: Vec::new(),
            siege: s.siege_view().map(|(p, b, _)| (p, b)),
            song: s.song_view(),
            downs: Vec::new(),
            show_hud: s.phase == Phase::Play && s.echo.is_none() && s.dialogue.is_none(),
            dialogue: s.dialogue_view().map(|v| ui::DialogueModel { speaker: v.speaker, text: v.text, visible: v.visible, choices: v.choices, cursor: v.cursor, t: v.age, line_done: v.line_done, votes: v.votes.iter().map(|&(i, pick, lock)| (format!("P{}", i + 1), self.sim.kind_of(i).color(), pick, lock)).collect() }),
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
        self.sim.siege_on = self.settings.long_night;
        self.refresh_saves();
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
                } else if (inp.just_pressed(Keycode::J) || inp.controller_just_pressed(Pad::DPadUp)) && self.sim.phase == Phase::Play && self.sim.dialogue.is_none() {
                    self.journal_page = self.sim.region;
                    self.set_screen(Screen::Journal);
                } else {
                    if self.sim.phase == Phase::Intro && self.sim.phase_t > 0.8 && (inp.keys_just_pressed().next().is_some() || inp.controller_buttons_just_pressed().next().is_some() || inp.button_just_pressed(MouseButton::Left)) {
                        self.sim.phase_t = INTRO_LEN;
                    }
                    if self.party_mode && self.shots.is_none() {
                        self.update_party_devices(&ctx.input);
                    }
                    let input = if self.shots.is_some() { SimInput::default() } else { self.sim_input(ctx) };
                    self.sim.step(&input, dt);
                    self.handle_sim_events();
                    if self.sim.phase == Phase::Finished {
                        self.set_screen(Screen::End);
                    }
                }
            }
            Screen::Lobby => {
                self.sim.time += dt;
                if self.shots.is_none() {
                    self.lobby.drop_missing(inp);
                }
                match self.lobby.update(inp) {
                    Outcome::Back => self.set_screen(Screen::Title),
                    Outcome::Start => self.start_party(),
                    Outcome::None => {}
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
                if inp.just_pressed(Keycode::J) || inp.controller_just_pressed(Pad::DPadUp) || inp.controller_just_pressed(Pad::Y) {
                    self.set_screen(Screen::Playing);
                }
            }
            Screen::Paused | Screen::Settings { .. } | Screen::Slots { .. } | Screen::Map | Screen::End => {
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
        // Bloom swells with bright magic: a flare, a singing stone, a lit seal plate, the dawn after a siege.
        if self.settings.bloom {
            let s = &self.sim;
            let song = s.song.as_ref().map_or(0.0, |g| g.lit.iter().cloned().fold(0.0, f32::max));
            let vault = s.world.vaults.iter().map(|v| v.hold[0].min(v.hold[1]).max(0.0) / 3.0).fold(0.0, f32::max).min(1.0);
            let surge = s.flare_t.max(song).max(vault * 0.8).clamp(0.0, 1.0);
            renderer.set_bloom(gl, Some(BloomSettings { intensity: BLOOM.intensity + 0.7 * surge, threshold: BLOOM.threshold - 0.1 * surge, ..BLOOM }));
        }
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
            let mut ps = self.prompts(&cam, size, scale).into_iter();
            hud.prompt = ps.next();
            hud.extra_prompts = ps.collect();
            hud.markers = self.player_markers(&cam, size, scale);
            hud.downs = self.down_markers(&cam, size, scale);
        }
        let mut action = Action::None;
        let screen = self.screen;
        let screen_t = self.screen_t;
        let wall = self.wall;
        let mut settings = self.settings.clone();
        let mut menu = std::mem::take(&mut self.menu);
        let mut smenu = std::mem::take(&mut self.settings_menu);
        let can_continue = self.can_continue;
        let slot_rows: Vec<ui::SlotRow> = if matches!(self.screen, Screen::Slots { .. }) {
            let list = self.slot_list();
            (1..=slots::COUNT).map(|n| {
                let info = list.iter().find(|i| i.slot == n);
                ui::SlotRow { slot: n, label: info.map(|i| i.label.clone()), ago: info.map(|i| slots::ago(i.saved_at_unix)).unwrap_or_default(), current: n == self.slot }
            }).collect()
        } else {
            Vec::new()
        };
        let mut slots_menu = std::mem::take(&mut self.slots_menu);
        let mut slots_armed = self.slots_armed;
        let mut slots_out = ui::SlotsOut::None;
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
        let lobby_view = (screen == Screen::Lobby).then(|| {
            let lobby = &self.lobby;
            let cards = Kind::PLAYABLE
                .iter()
                .enumerate()
                .map(|(k, kind)| ui::LobbyCard {
                    name: kind.name(),
                    role: kind.role(),
                    special: kind.special_name(),
                    special_text: kind.special_text(),
                    color: kind.color(),
                    owners: lobby.slots.iter().enumerate().filter(|(_, sl)| sl.pick == k).map(|(i, sl)| (i, sl.locked)).collect(),
                })
                .collect();
            // Badges over the heads of the characters players are leaning on.
            let mut markers = Vec::new();
            for (i, sl) in lobby.slots.iter().enumerate() {
                let kind = Kind::PLAYABLE[sl.pick];
                let pos = if kind == Kind::Walker { s.player.pos } else { s.party.iter().find(|c| c.kind == kind).map_or(s.player.pos, |c| c.pos) };
                let n = lobby.slots.iter().take(i).filter(|o| o.pick == sl.pick).count() as f32;
                if let Some(at) = self.project(&cam, pos + Vec3::new(0.0, 3.3, 0.0), size, scale) {
                    markers.push(ui::Marker { at: at + Vec2::new(n * 46.0 - 0.0, -n * 4.0), label: format!("P{}", i + 1), color: kind.color(), dim: !sl.locked });
                }
            }
            ui::LobbyView { cards, shuffle: lobby.shuffle, joined: lobby.slots.len(), all_locked: lobby.all_locked(), markers }
        });
        let s = &self.sim;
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
                Screen::Lobby => {
                    if let Some(v) = &lobby_view {
                        ui::draw_lobby(&p, &m, v, (screen_t / 0.8).clamp(0.0, 1.0), wall);
                    }
                }
                Screen::Paused => {
                    ui::draw_hud(&p, &m, &hud);
                    action = ui::draw_pause(&p, &m, &mut menu, s.night, s.total_found(), &ui_in);
                }
                Screen::Slots { from_pause } => {
                    slots_out = ui::draw_slots(&p, &m, &mut slots_menu, &slot_rows, from_pause, &mut slots_armed, &ui_in);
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
        self.slots_menu = slots_menu;
        self.slots_armed = slots_armed;
        self.handle_slots(slots_out);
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
    /// Is slot `slot` playing on a controller (so prompts show button names)?
    fn slot_uses_pad(&self, slot: usize) -> bool {
        if self.party_mode && self.sources.len() == self.sim.players() && self.sim.players() > 1 {
            matches!(self.sources.get(slot), Some(Src::Pad(_)))
        } else {
            self.pad_active
        }
    }

    fn skill_views(&self) -> Vec<ui::SkillView> {
        let s = &self.sim;
        if s.phase != Phase::Play {
            return Vec::new();
        }
        let co_op = s.co_op();
        (0..s.players())
            .filter_map(|slot| {
                let (kind, ready, active) = s.skill_view(slot)?;
                if !co_op && !(ready < 1.0 || s.flare_t > 0.0 || s.watcher_near(50.0)) {
                    return None;
                }
                Some(ui::SkillView { player: slot, who: kind.short(), name: kind.special_name(), ready, active, color: kind.color() })
            })
            .collect()
    }

    /// Everything that hangs in the world for each player: prompts, in player order.
    fn prompts(&self, cam: &Cam, size: (u32, u32), scale: f32) -> Vec<Prompt> {
        let s = &self.sim;
        let mut out = Vec::new();
        if s.echo.is_some() || s.dialogue.is_some() || s.queued.is_some() {
            return out;
        }
        for slot in 0..s.players() {
            let pos = s.pos_of(slot);
            let pad = self.slot_uses_pad(slot);
            let (interact, ability) = if pad { ("A", "X") } else { ("E", "Q") };
            if let Some(k) = s.span_at(pos) {
                let at = self.project(cam, pos + Vec3::new(0.0, 3.4, 0.0), size, scale);
                if s.can_lend(slot, k) {
                    out.push(Prompt { at, key: ability, label: s.world.spans[k].verb.into() });
                } else {
                    let owner = sim::ability_owner(s.world.spans[k].who);
                    out.push(Prompt { at, key: "•", label: format!("{} must do this", owner.short().to_lowercase()) });
                }
            } else if let Some(i) = s.note_at(pos) {
                let n = &notes::NOTES[i];
                let y = s.world.map.height_at(n.at.0, n.at.1);
                let at = self.project(cam, Vec3::new(n.at.0, y + 1.6, n.at.1), size, scale);
                out.push(Prompt { at, key: interact, label: if s.note_seen(i) { "Look again".into() } else { "Look closer".into() } });
            } else if s.song_ready(pos) && s.song.is_none() && slot == 0 {
                let at = self.project(cam, s.plate_pos(0) + Vec3::new(0.0, 3.0, 0.0), size, scale);
                out.push(Prompt { at, key: ability, label: "Wake the stones".into() });
            } else if s.near_fire_at(pos) && s.rest.is_none() && s.siege.is_none() {
                let at = self.project(cam, s.fire_pos() + Vec3::new(0.0, 3.4, 0.0), size, scale);
                out.push(Prompt { at, key: interact, label: "Rest by the fire".into() });
            }
        }
        // Together at the gate.
        if s.co_op() && s.gate_open && !s.near_gate() {
            let g = s.world.gate;
            let near = s.human_positions().into_iter().any(|p| Vec2::new(p.x - g.x, p.z - g.z).length() < 16.0);
            if near {
                let at = self.project(cam, g + Vec3::new(0.0, 5.0, 0.0), size, scale);
                out.push(Prompt { at, key: "•", label: "Everyone to the gate".into() });
            }
        }
        out
    }

    /// "DOWN" badges over anyone a shade has put on the ground, with how far along their revive is.
    fn down_markers(&self, cam: &Cam, size: (u32, u32), scale: f32) -> Vec<ui::Marker> {
        let s = &self.sim;
        let Some((_, _, down)) = s.siege_view() else { return Vec::new() };
        down.into_iter()
            .filter_map(|(slot, prog)| {
                let at = self.project(cam, s.pos_of(slot) + Vec3::new(0.0, 2.8, 0.0), size, scale)?;
                Some(ui::Marker { at, label: format!("DOWN  {}%", (prog * 100.0) as u32), color: [1.0, 0.45, 0.4], dim: false })
            })
            .collect()
    }

    /// Player badges over each character in co-op.
    fn player_markers(&self, cam: &Cam, size: (u32, u32), scale: f32) -> Vec<ui::Marker> {
        let s = &self.sim;
        if !s.co_op() {
            return Vec::new();
        }
        (0..s.players())
            .filter_map(|slot| {
                let at = self.project(cam, s.pos_of(slot) + Vec3::new(0.0, 4.2, 0.0), size, scale)?;
                Some(ui::Marker { at, label: format!("P{}", slot + 1), color: s.kind_of(slot).color(), dim: false })
            })
            .collect()
    }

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
                self.save_to(slot);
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
            Action::Party => self.stage_lobby(),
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
            Action::OpenMap => self.set_screen(Screen::Map),
            Action::Save => self.save_game(),
            Action::ToTitle => {
                self.sim.restart();
                self.sim.phase = Phase::Intro;
                self.set_screen(Screen::Title);
            }
            Action::Back => match self.screen {
                Screen::Settings { from_pause: true } | Screen::Slots { from_pause: true } | Screen::Map => self.set_screen(Screen::Paused),
                Screen::Settings { from_pause: false } | Screen::Slots { from_pause: false } => self.set_screen(Screen::Title),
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
