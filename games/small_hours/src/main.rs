//! SMALL HOURS: an all-night diner where the regulars tell you things.

mod audio;
mod cast;
mod chars;
mod dynamic;
mod furnish;
mod geo;
mod gfx;
mod items;
mod layout;
mod music;
mod props;
mod scene;
mod shell;
mod sim;
mod story;
mod ui;
#[cfg(test)]
mod tests;

use anyhow::Result;
use dust_engine::app::{App, Context, Game};
use dust_engine::glam::{Mat4, Vec2, Vec3};
use dust_engine::renderer::{BloomSettings, PostParams, Renderer};
use dust_engine::save::SaveSlots;
use dust_engine::sdl2::controller::{Axis as PadAxis, Button as Pad};
use dust_engine::sdl2::keyboard::Keycode;
use dust_engine::sdl2::mouse::MouseButton;
use dust_engine::ui::egui::{LayerId, Order, Pos2};
use dust_engine::ui::EguiState;

use scene::{Cam, Mood, Scene};
use sim::flow::SaveData;
use sim::{CState, Ev, Phase, Sim};
use story::Story;

const LINES: f32 = 216.0;
const SLOT_VERSION: u32 = 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Title,
    Slots { new: bool },
    Card,
    Playing,
    Paused,
    Ledger,
    Report,
    Ending,
}

#[derive(Default, Clone, Copy)]
struct Nav {
    up: bool,
    down: bool,
    left: bool,
    right: bool,
    confirm: bool,
    back: bool,
    del: bool,
}

struct Hours {
    scene: Option<Scene>,
    renderer: Option<Renderer>,
    egui: Option<EguiState>,
    fonts_ready: bool,
    sim: Sim,
    screen: Screen,
    screen_t: f32,
    cursor: usize,
    page: usize,
    slot: u32,
    time: f32,
    cam_dir: Vec3,
    banner: Option<(String, f32)>,
    pad: bool,
    store: SaveSlots,
    shot: Option<std::path::PathBuf>,
    frames: u32,
    shot_phase: String,
    shot_ff: f32,
    shot_night: usize,
    shot_at: Option<(f32, f32, f32, f32)>,
    shot_pitch: Option<f32>,
    shot_setup: bool,
    mute: bool,
    audio: Option<audio::Audio>,
    ev_n: usize,
}

fn data_dir() -> std::path::PathBuf {
    std::env::var_os("SMALL_HOURS_HOME").map(Into::into).unwrap_or_else(|| "small_hours_saves".into())
}

impl Hours {
    fn new() -> Self {
        let args: Vec<String> = std::env::args().collect();
        let mut h = Self {
            scene: None,
            renderer: None,
            egui: None,
            fonts_ready: false,
            sim: Sim::new(Story::load(std::path::Path::new("."))),
            screen: Screen::Title,
            screen_t: 0.0,
            cursor: 0,
            page: 0,
            slot: 1,
            time: 0.0,
            cam_dir: Vec3::NEG_Z,
            banner: None,
            pad: false,
            store: SaveSlots::new(data_dir().join("slots"), SLOT_VERSION),
            shot: None,
            frames: 0,
            shot_phase: "play".into(),
            shot_ff: 0.0,
            shot_night: 0,
            shot_at: None,
            shot_pitch: None,
            shot_setup: false,
            mute: false,
            audio: None,
            ev_n: 0,
        };
        let mut i = 1;
        while i < args.len() {
            let next = args.get(i + 1).cloned().unwrap_or_default();
            match args[i].as_str() {
                "--shot" => {
                    h.shot = Some(next.into());
                    i += 1;
                }
                "--phase" => {
                    h.shot_phase = next;
                    i += 1;
                }
                "--ff" => {
                    h.shot_ff = next.parse().unwrap_or(0.0);
                    i += 1;
                }
                "--night" => {
                    h.shot_night = next.parse::<usize>().unwrap_or(1).saturating_sub(1);
                    i += 1;
                }
                "--at" => {
                    let v: Vec<f32> = next.split(',').filter_map(|s| s.parse().ok()).collect();
                    if v.len() >= 3 {
                        h.shot_at = Some((v[0], v[1], v[2].to_radians(), v.get(3).copied().unwrap_or(layout::EYE)));
                    }
                    i += 1;
                }
                "--pitch" => {
                    h.shot_pitch = next.parse::<f32>().ok().map(f32::to_radians);
                    i += 1;
                }
                "--mute" => h.mute = true,
                _ => {}
            }
            i += 1;
        }
        h
    }

    fn set_screen(&mut self, s: Screen) {
        self.screen = s;
        self.screen_t = 0.0;
        self.cursor = 0;
    }

    fn slot_rows(&self) -> Vec<ui::SlotRow> {
        let list = self.store.list();
        (1..=3).map(|n| ui::SlotRow { n, label: list.iter().find(|i| i.slot == n).map(|i| i.label.clone()) }).collect()
    }

    fn any_saves(&self) -> bool {
        !self.store.list().is_empty()
    }

    fn new_game(&mut self, slot: u32) {
        self.slot = slot;
        self.sim = Sim::new(Story::load(std::path::Path::new(".")));
        self.set_screen(Screen::Card);
    }

    fn load_game(&mut self, slot: u32) {
        match self.store.load::<SaveData, _>(slot, |_, v| Ok(v)) {
            Ok(e) => {
                self.slot = slot;
                self.sim = Sim::new(Story::load(std::path::Path::new(".")));
                self.sim.restore(&e.data);
                self.set_screen(Screen::Card);
            }
            Err(e) => log::warn!("load failed: {e}"),
        }
    }

    /// Writes the state as it stands at the start of the next night.
    fn save(&mut self, next_night: bool) {
        let mut d = self.sim.snapshot();
        if next_night {
            d.night = (d.night + 1).min(sim::NIGHTS - 1);
        }
        let label = format!("Night {} · ${} · {} secrets", d.night + 1, d.money, d.regs.iter().map(|r| r.secrets as u32).sum::<u32>());
        if let Err(e) = self.store.save(self.slot, &label, &d) {
            log::warn!("save failed: {e}");
        }
    }

    fn nav(&self, ctx: &Context) -> Nav {
        let i = &ctx.input;
        use dust_engine::input::NavDir;
        Nav {
            up: i.just_pressed(Keycode::Up) || i.just_pressed(Keycode::W) || i.nav_just_pressed(NavDir::Up),
            down: i.just_pressed(Keycode::Down) || i.just_pressed(Keycode::S) || i.nav_just_pressed(NavDir::Down),
            left: i.just_pressed(Keycode::Left) || i.just_pressed(Keycode::A) || i.nav_just_pressed(NavDir::Left),
            right: i.just_pressed(Keycode::Right) || i.just_pressed(Keycode::D) || i.nav_just_pressed(NavDir::Right),
            confirm: i.just_pressed(Keycode::Return) || i.just_pressed(Keycode::Space) || i.just_pressed(Keycode::KpEnter) || i.controller_just_pressed(Pad::A),
            back: i.just_pressed(Keycode::Escape) || i.controller_just_pressed(Pad::B) || i.controller_just_pressed(Pad::Start),
            del: i.just_pressed(Keycode::Delete) || i.controller_just_pressed(Pad::X),
        }
    }

    fn play_input(&self, ctx: &Context, dt: f32) -> sim::Input {
        let i = &ctx.input;
        let mut mv = Vec2::ZERO;
        if i.is_key_down(Keycode::W) || i.is_key_down(Keycode::Up) {
            mv.y += 1.0;
        }
        if i.is_key_down(Keycode::S) || i.is_key_down(Keycode::Down) {
            mv.y -= 1.0;
        }
        if i.is_key_down(Keycode::D) {
            mv.x += 1.0;
        }
        if i.is_key_down(Keycode::A) {
            mv.x -= 1.0;
        }
        let (sx, sy) = i.left_stick();
        mv += Vec2::new(sx, -sy);
        let (mx, my) = i.mouse_delta();
        let (rx, ry) = i.right_stick();
        let look = Vec2::new(mx as f32 * 0.0026 + rx * 2.6 * dt, my as f32 * 0.0026 + ry * 2.0 * dt);
        let nav = self.nav(ctx);
        sim::Input {
            mv: mv.clamp_length_max(1.0),
            look,
            run: i.is_key_down(Keycode::LShift) || i.is_key_down(Keycode::RShift) || i.pad_axis(PadAxis::TriggerRight) > 0.4 || i.controller_button_down(Pad::LeftStick),
            interact_pressed: i.just_pressed(Keycode::E) || i.button_just_pressed(MouseButton::Left) || i.controller_just_pressed(Pad::A),
            interact_held: i.is_key_down(Keycode::E) || i.is_button_down(MouseButton::Left) || i.controller_button_down(Pad::A),
            drop: i.just_pressed(Keycode::Q) || i.controller_just_pressed(Pad::X),
            confirm: nav.confirm || i.just_pressed(Keycode::E) || i.button_just_pressed(MouseButton::Left),
            nav: nav.down as i32 - nav.up as i32,
            skip: i.just_pressed(Keycode::Tab) || i.controller_just_pressed(Pad::Y),
        }
    }

    fn handle_events(&mut self) {
        for e in self.sim.take_events() {
            self.ev_n += 1;
            if let Some(a) = self.audio.as_mut() {
                a.event(&e, self.ev_n);
            }
            if let Ev::Banner(s) = e {
                self.banner = Some((s, 5.0));
            }
        }
    }

    fn camera(&self) -> Cam {
        let p = &self.sim.player;
        let eye = p.eye();
        Cam { eye, target: eye + self.cam_dir, fov: 68.0 }
    }

    fn project(&self, cam: &Cam, size: (u32, u32), pt: Vec3) -> Option<Pos2> {
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let vp = Mat4::perspective_rh_gl(cam.fov.to_radians(), aspect, 0.08, 600.0) * Mat4::look_at_rh(cam.eye, cam.target, Vec3::Y);
        let c = vp * pt.extend(1.0);
        if c.w <= 0.05 {
            return None;
        }
        let n = c.truncate() / c.w;
        if n.x.abs() > 1.2 || n.y.abs() > 1.2 {
            return None;
        }
        Some(Pos2::new((n.x * 0.5 + 0.5) * size.0 as f32, (0.5 - n.y * 0.5) * size.1 as f32))
    }

    fn hud(&self, cam: &Cam, size: (u32, u32)) -> ui::Hud {
        let s = &self.sim;
        let mut bars = Vec::new();
        let mut talk = Vec::new();
        for c in &s.customers {
            if !matches!(c.state, CState::Seated | CState::Waiting) {
                if c.wants_talk {
                    if let Some(p) = self.project(cam, size, c.pos + Vec3::new(0.0, 1.75, 0.0)) {
                        talk.push(p);
                    }
                }
                continue;
            }
            if let Some(p) = self.project(cam, size, c.pos + Vec3::new(0.0, 1.55, 0.0)) {
                let v = c.patience / c.patience_max.max(1.0);
                bars.push((p, v, v < 0.3));
                if c.wants_talk {
                    talk.push(p - dust_engine::ui::egui::Vec2::new(0.0, 22.0));
                }
            }
        }
        let hold = s.focus.as_ref().map(|f| match f.target {
            sim::target::Target::Spot(k, _) => s.hold_need(k),
            _ => 0.6,
        });
        let prompt = s.focus.as_ref().map(|f| (f.text.clone(), f.hold, f.ok, if f.hold { s.hold_t / hold.unwrap_or(0.6) } else { 0.0 }));
        ui::Hud {
            clock: s.clock_text(),
            night: s.night,
            money: s.money,
            calm: s.calm,
            water: s.water,
            pressure: s.st.pressure,
            tickets: s
                .tickets
                .iter()
                .map(|t| ui::TicketView { label: s.label_of_seat(t.seat), items: t.items.iter().zip(&t.done).map(|(i, d)| (i.name().to_string(), *d)).collect(), age: t.age })
                .collect(),
            hands: s.hands.iter().map(|h| (h.item.name().to_string(), match h.q { items::Quality::Perfect => 0, items::Quality::Fine => 1, items::Quality::Burnt => 2 })).collect(),
            prompt,
            captions: s.captions.iter().map(|c| (c.who.clone(), c.text.clone())).collect(),
            guide: s.guide.text().map(|t| self.pad_text(t.trim_start_matches("Benny: "))),
            banner: self.banner.as_ref().map(|(t, ttl)| (t.clone(), (ttl / 1.0).min(1.0))),
            phone: s.phone_ringing.is_some(),
            blackout: s.blackout,
            pad: self.pad,
            bars,
            talk,
            hint: None,
        }
    }

    fn pad_text(&self, t: &str) -> String {
        let (mv, us) = if self.pad { ("the left stick", "A") } else { ("WASD", "E") };
        t.replace("{move}", &format!("Walk with {}.", mv)).replace("{use}", us)
    }

    fn mood(&self) -> Mood {
        let s = &self.sim;
        Mood {
            time: self.time,
            night_t: s.night_t(),
            flicker: if s.blackout { 0.04 } else if s.flicker_t > 0.0 { 0.5 + 0.5 * (self.time * 37.0).sin().signum() * 0.6 } else { 1.0 },
            dim: if s.blackout { 0.15 } else { 1.0 },
            water: s.water / 100.0,
            storm: s.storm,
            dawn: if matches!(s.phase, Phase::Closing | Phase::Report) { (s.phase_t / 6.0).clamp(0.0, 1.0) } else { ((s.night_t() - 0.93) / 0.07).clamp(0.0, 1.0) },
        }
    }
}

impl Game for Hours {
    fn init(&mut self, ctx: &mut Context) -> Result<()> {
        let gl = ctx.gl();
        self.scene = Some(Scene::new(gl)?);
        let mut r = Renderer::new(gl, ctx.drawable_size(), LINES / ctx.drawable_size().1 as f32, gfx::POST_FRAG)?;
        r.set_bloom(gl, Some(BloomSettings { threshold: 0.72, knee: 0.2, intensity: 0.6, iterations: 2 }));
        self.renderer = Some(r);
        self.egui = Some(EguiState::new(ctx.gl_arc())?);
        self.audio = Some(audio::Audio::new(self.mute || self.shot.is_some()));
        if self.shot.is_some() {
            self.slot = 1;
        }
        Ok(())
    }

    fn update(&mut self, ctx: &mut Context, real_dt: f32) -> Result<()> {
        let dt = if self.shot.is_some() { 1.0 / 30.0 } else { real_dt.min(0.1) };
        self.time += dt;
        self.screen_t += dt;
        if let Some((_, ttl)) = self.banner.as_mut() {
            *ttl -= dt;
        }
        if self.banner.as_ref().is_some_and(|b| b.1 <= 0.0) {
            self.banner = None;
        }
        self.pad = ctx.input.last_device() == dust_engine::input::Device::Controller;
        ui::set_pad(self.pad);
        if self.shot.is_some() && !self.shot_setup {
            self.setup_shot();
        }
        if let Some(a) = self.audio.as_mut() {
            a.update(dt, self.screen, &self.sim);
        }
        let nav = self.nav(ctx);
        let nav = if self.screen_t < 0.15 { Nav::default() } else { nav };
        let want_mouse = self.screen == Screen::Playing && self.sim.dialogue.is_none() && self.shot.is_none();
        ctx.platform.sdl.mouse().set_relative_mouse_mode(want_mouse);
        match self.screen {
            Screen::Title => {
                let n = if self.any_saves() { 3 } else { 2 };
                self.menu_move(nav, n);
                if nav.confirm {
                    let has = self.any_saves();
                    match (self.cursor, has) {
                        (0, _) => self.set_screen(Screen::Slots { new: true }),
                        (1, true) => self.set_screen(Screen::Slots { new: false }),
                        (1, false) | (2, true) => ctx.should_quit = true,
                        _ => {}
                    }
                }
            }
            Screen::Slots { new } => {
                self.menu_move(nav, 3);
                let rows = self.slot_rows();
                if nav.back {
                    self.set_screen(Screen::Title);
                } else if nav.del && rows[self.cursor].label.is_some() {
                    let _ = self.store.delete(self.cursor as u32 + 1);
                } else if nav.confirm {
                    let slot = self.cursor as u32 + 1;
                    if new {
                        self.new_game(slot);
                    } else if rows[self.cursor].label.is_some() {
                        self.load_game(slot);
                    }
                }
            }
            Screen::Card => {
                if nav.confirm && self.screen_t > 1.2 {
                    self.sim.begin_play();
                    self.cam_dir = self.sim.player.forward();
                    self.set_screen(Screen::Playing);
                }
            }
            Screen::Playing => {
                if nav.back && self.sim.dialogue.is_none() {
                    self.set_screen(Screen::Paused);
                    return Ok(());
                }
                if ctx.input.just_pressed(Keycode::L) || ctx.input.controller_just_pressed(Pad::Back) {
                    self.set_screen(Screen::Ledger);
                    return Ok(());
                }
                let inp = self.play_input(ctx, dt);
                let mut inp = inp;
                if self.sim.dialogue.is_some() {
                    inp.interact_held = false;
                    inp.interact_pressed = false;
                    inp.nav = nav.down as i32 - nav.up as i32;
                    inp.confirm = nav.confirm || ctx.input.just_pressed(Keycode::E) || ctx.input.button_just_pressed(MouseButton::Left);
                }
                self.sim.step(&inp, dt);
                self.handle_events();
                let want = match self.sim.dialogue.as_ref().and_then(|d| d.focus) {
                    Some(f) => (f - self.sim.player.eye()).normalize_or_zero(),
                    None => self.sim.player.forward(),
                };
                let k = if self.sim.dialogue.is_some() { 1.0 - (-5.0 * dt).exp() } else { 1.0 };
                self.cam_dir = self.cam_dir.lerp(want, k).normalize_or_zero();
                if self.sim.phase == Phase::Report {
                    self.save(true);
                    if self.sim.ending.is_some() {
                        self.set_screen(Screen::Ending);
                    } else {
                        self.set_screen(Screen::Report);
                    }
                }
            }
            Screen::Paused => {
                self.menu_move(nav, 4);
                if nav.back {
                    self.set_screen(Screen::Playing);
                } else if nav.confirm {
                    match self.cursor {
                        0 => self.set_screen(Screen::Playing),
                        1 => self.set_screen(Screen::Ledger),
                        2 => {
                            self.save(false);
                            self.set_screen(Screen::Title);
                        }
                        _ => ctx.should_quit = true,
                    }
                }
            }
            Screen::Ledger => {
                let n = self.sim.ledger_entries().len();
                if nav.left && self.page > 0 {
                    self.page -= 1;
                }
                if nav.right && self.page + 1 < n {
                    self.page += 1;
                }
                if nav.back || nav.confirm || ctx.input.just_pressed(Keycode::L) || ctx.input.controller_just_pressed(Pad::Back) {
                    let back = if self.sim.phase == Phase::Play { Screen::Playing } else { Screen::Paused };
                    self.set_screen(back);
                }
            }
            Screen::Report => {
                let shop = self.sim.shop();
                self.menu_move(nav, shop.len() + 1);
                if nav.confirm {
                    if self.cursor < shop.len() {
                        let id = shop[self.cursor].id;
                        self.sim.buy(id);
                    } else {
                        self.save_after_shop();
                        self.sim.advance();
                        self.set_screen(Screen::Card);
                    }
                }
            }
            Screen::Ending => {
                if nav.confirm && self.screen_t > 6.0 {
                    self.set_screen(Screen::Title);
                }
            }
        }
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> Result<()> {
        let size = ctx.drawable_size();
        let gl = ctx.platform.gl.clone();
        let gl = &*gl;
        let k = LINES / size.1 as f32;
        let internal = ((size.0 as f32 * k).round(), LINES);
        let mut r = self.renderer.take().unwrap();
        r.set_resolution_scale(k);
        r.resize_if_needed(gl, size)?;
        r.set_time(self.time);
        r.begin_scene(gl);
        let mood = self.mood();
        let cam = if matches!(self.screen, Screen::Title | Screen::Slots { .. }) {
            let a = self.time * 0.07;
            Cam { eye: Vec3::new(-6.5 + a.sin() * 1.5, 1.7, 5.0), target: Vec3::new(-1.0, 1.1, 0.0), fov: 70.0 }
        } else {
            self.camera()
        };
        let sim_ref = if matches!(self.screen, Screen::Title | Screen::Slots { .. }) { None } else { Some(&self.sim) };
        // The scene borrows the sim immutably while owning itself mutably.
        let mut scene = self.scene.take().unwrap();
        scene.render(gl, &cam, size, internal, &mood, sim_ref);
        self.scene = Some(scene);
        let dawn = mood.dawn;
        r.present(gl, size, &PostParams { color_levels: 100.0 * dawn.round(), dither_strength: 1.0, tint_color: [0.0; 3], tint_strength: 0.0 });
        self.renderer = Some(r);

        // Interface.
        let hud = if self.screen == Screen::Playing || self.screen == Screen::Paused { Some(self.hud(&cam, size)) } else { None };
        let dlg = self.sim.dialogue.as_ref().filter(|_| self.screen == Screen::Playing).map(|a| {
            let v = a.runner.view(&self.sim.story.dlg, 1);
            ui::Dlg { speaker: v.speaker, text: v.text, visible: v.visible, choices: v.choices, cursor: v.cursor, done: v.line_done, pad: self.pad }
        });
        let slot_rows = self.slot_rows();
        let has = self.any_saves();
        let card = self.card();
        let report = self.report_view();
        let ledger: Vec<(String, String, String)> = self.sim.ledger_entries().iter().map(|e| (e.who.clone(), e.title.clone(), e.text.clone())).collect();
        let ending = self.ending_view();
        let (screen, cursor, st, page) = (self.screen, self.cursor, self.screen_t, self.page);
        let (title, tag) = (self.sim.story.extras.title.clone(), self.sim.story.extras.tagline.clone());
        let es = self.egui.as_mut().unwrap();
        es.ui_scale = 1.0;
        let install = !self.fonts_ready;
        self.fonts_ready = true;
        let out = es.run(size, |c| {
            if install {
                ui::install_fonts(c);
                return;
            }
            let p = c.layer_painter(LayerId::new(Order::Foreground, dust_engine::ui::egui::Id::new("hours")));
            let m = ui::M::new(c.screen_rect());
            match screen {
                Screen::Title => {
                    let items: Vec<&str> = if has { vec!["NEW GAME", "CONTINUE", "QUIT"] } else { vec!["NEW GAME", "QUIT"] };
                    ui::draw_title(&p, &m, &items, cursor, &title, &tag, st / 1.5);
                }
                Screen::Slots { new } => ui::draw_slots(&p, &m, &slot_rows, cursor, new),
                Screen::Card => {
                    if let Some((k, t, l)) = &card {
                        ui::draw_card(&p, &m, k, t, l, st);
                    }
                }
                Screen::Playing => {
                    if let Some(h) = &hud {
                        ui::draw_hud(&p, &m, h);
                    }
                    if let Some(d) = &dlg {
                        ui::draw_dialogue(&p, &m, d);
                    }
                }
                Screen::Paused => {
                    if let Some(h) = &hud {
                        ui::draw_hud(&p, &m, h);
                    }
                    ui::draw_menu(&p, &m, "PAUSED", &["RESUME".to_string(), "DOT'S LEDGER".to_string(), "SAVE AND QUIT TO TITLE".to_string(), "QUIT GAME".to_string()], cursor);
                }
                Screen::Ledger => ui::draw_ledger(&p, &m, &ledger, page),
                Screen::Report => {
                    if let Some(r) = &report {
                        ui::draw_report(&p, &m, r);
                    }
                }
                Screen::Ending => {
                    if let Some((t, l)) = &ending {
                        ui::draw_ending(&p, &m, t, l, st);
                    }
                }
            }
        });
        es.paint(size, out);
        if let Some(path) = self.shot.clone() {
            self.frames += 1;
            if self.frames == 40 {
                save_shot(gl, size, &path);
                ctx.should_quit = true;
            }
        }
        Ok(())
    }
}

impl Hours {
    fn menu_move(&mut self, nav: Nav, n: usize) {
        if nav.down {
            self.cursor = (self.cursor + 1) % n;
        }
        if nav.up {
            self.cursor = (self.cursor + n - 1) % n;
        }
    }

    fn save_after_shop(&mut self) {
        self.save(true);
    }

    fn card(&self) -> Option<(String, String, Vec<String>)> {
        let n = self.sim.story.extras.nights.get(self.sim.night)?;
        Some((n.kicker.clone(), n.title.clone(), n.lines.clone()))
    }

    fn report_view(&self) -> Option<ui::ReportView> {
        let r = self.sim.report.as_ref()?;
        let n = self.sim.story.extras.nights.get(r.night)?;
        Some(ui::ReportView {
            night: r.night,
            dawn: n.dawn.clone(),
            rows: vec![
                ("Served".into(), r.stats.served.to_string()),
                ("Perfect plates".into(), r.stats.perfect.to_string()),
                ("Burnt".into(), r.stats.burnt.to_string()),
                ("Walked out angry".into(), r.stats.angry.to_string()),
                ("Sales".into(), format!("${}", r.stats.sales)),
                ("Tips".into(), format!("${}", r.stats.tips)),
                ("Secrets heard".into(), r.stats.secrets.to_string()),
                ("Lake".into(), format!("{}%", r.water as i32)),
            ],
            shop: self.sim.shop().into_iter().map(|s| (s.name.to_string(), s.desc.to_string(), s.cost, s.owned)).collect(),
            cursor: self.cursor,
            money: self.sim.money,
            last: false,
        })
    }

    fn ending_view(&self) -> Option<(String, Vec<String>)> {
        let e = self.sim.story.dlg.endings.get(self.sim.ending?)?;
        Some((e.title.clone(), e.lines.clone()))
    }

    /// Screenshot setup: jump to a night, play it forward with no input, pick the view.
    fn setup_shot(&mut self) {
        self.shot_setup = true;
        self.sim = Sim::new(Story::load(std::path::Path::new(".")));
        self.sim.begin_night(self.shot_night);
        self.sim.flags.set("guide_done", 1);
        self.sim.guide.on = false;
        self.sim.begin_play();
        let steps = (self.shot_ff * 30.0) as usize;
        for _ in 0..steps {
            let mut inp = sim::Input::default();
            if self.sim.dialogue.is_some() {
                inp.confirm = true;
            }
            self.sim.step(&inp, 1.0 / 30.0);
            self.sim.take_events();
        }
        if let Some((x, z, yaw, eye)) = self.shot_at {
            self.sim.player.pos = Vec3::new(x, 0.0, z);
            self.sim.player.yaw = yaw;
            let _ = eye;
        }
        if let Some(p) = self.shot_pitch {
            self.sim.player.pitch = p;
        }
        self.cam_dir = self.sim.player.forward();
        match self.shot_phase.as_str() {
            "title" => self.set_screen(Screen::Title),
            "card" => {
                self.sim.begin_night(self.shot_night);
                self.set_screen(Screen::Card);
                self.screen_t = 5.0;
            }
            "report" => {
                self.sim.clock = sim::NIGHT_MINUTES;
                for _ in 0..400 {
                    self.sim.step(&sim::Input::default(), 0.1);
                    if self.sim.phase == Phase::Report {
                        break;
                    }
                }
                self.set_screen(Screen::Report);
            }
            "ledger" => {
                for id in ["gus1", "gus2", "margo1", "tobe1", "mavis1"] {
                    self.sim.ledger.push(id.to_string());
                }
                self.set_screen(Screen::Ledger);
            }
            "ending" => {
                self.sim.ending = Some(0);
                self.set_screen(Screen::Ending);
                self.screen_t = 30.0;
            }
            "talk" => {
                self.sim.start_scene_by_id("sit:gus", None, false);
                self.set_screen(Screen::Playing);
                self.screen_t = 3.0;
            }
            _ => {
                self.set_screen(Screen::Playing);
                self.screen_t = 3.0;
            }
        }
    }
}

fn save_shot(gl: &dust_engine::glow::Context, size: (u32, u32), path: &std::path::Path) {
    use dust_engine::glow::HasContext;
    let (w, h) = (size.0 as usize, size.1 as usize);
    let mut buf = vec![0u8; w * h * 4];
    unsafe {
        gl.bind_framebuffer(dust_engine::glow::FRAMEBUFFER, None);
        gl.read_buffer(dust_engine::glow::BACK);
        gl.pixel_store_i32(dust_engine::glow::PACK_ALIGNMENT, 1);
        gl.read_pixels(0, 0, w as i32, h as i32, dust_engine::glow::RGBA, dust_engine::glow::UNSIGNED_BYTE, dust_engine::glow::PixelPackData::Slice(&mut buf));
    }
    let mut flipped = vec![0u8; buf.len()];
    for row in 0..h {
        let src = &buf[row * w * 4..(row + 1) * w * 4];
        let dst = (h - 1 - row) * w * 4;
        flipped[dst..dst + w * 4].copy_from_slice(src);
    }
    let _ = image::save_buffer(path, &flipped, w as u32, h as u32, image::ColorType::Rgba8);
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    App::run("SMALL HOURS", 1280, 720, Hours::new())
}
