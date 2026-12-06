//! HALFWAY: keep a mountain inn through a week of storms. Guests arrive from
//! different decades; keep them warm, fed and rested, and keep the lamp lit.
#![allow(dead_code)]
mod audio;
mod content;
mod era;
mod eraprops;
mod figures;
mod furnish;
mod geom;
mod gfx;
mod inn;
mod models;
mod palette;
mod scene;
mod sim;
mod target;
mod ui;
mod world;

#[cfg(test)]
mod tests;

use anyhow::Result;
use dust_engine::app::{App, Context, Game};
use dust_engine::dialogue::Story;
use dust_engine::glam::Vec3;
use dust_engine::input::{Device, NavDir};
use dust_engine::pixel::{save_screenshot, CrtParams, CrtPass, PixelCanvas};
use dust_engine::save::SaveSlots;
use dust_engine::sdl2::controller::Button;
use dust_engine::sdl2::keyboard::Keycode as K;
use dust_engine::sdl2::mouse::MouseButton;

use content::GuestId;
use scene::{RoomDress, Scene, View};
use sim::{Phase, SaveData, Sim, SimInput};
use world::*;

pub const STORY_SRC: &str = include_str!("../story/story.ron");

pub fn load_story() -> Story {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for p in [dir.join("story").join("story.ron"), dir.join("story.ron")] {
                if let Ok(s) = std::fs::read_to_string(&p) {
                    if let Ok(st) = Story::from_ron(&s) {
                        return st;
                    }
                }
            }
        }
    }
    sim::story_from_ron(STORY_SRC)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Screen {
    Title,
    Slots(bool),
    Controls(bool),
    Play,
    Pause,
    Ending,
}

struct Halfway {
    scene: Option<Scene>,
    low: Option<target::LowRes>,
    canvas: PixelCanvas,
    crt: Option<CrtPass>,
    quant: palette::Quantizer,
    audio: audio::AudioOut,
    story: Story,
    slots: SaveSlots,
    sim: Option<Sim>,
    screen: Screen,
    cursor: usize,
    page: usize,
    reg_cursor: usize,
    slot: u32,
    t: f32,
    note: String,
    ending_shown: usize,
    pad: bool,
    shot: Option<String>,
    frames: u32,
    shot_frames: u32,
    mute: bool,
}

fn home_dir() -> std::path::PathBuf {
    if let Ok(h) = std::env::var("HALFWAY_HOME") {
        return h.into();
    }
    let base = std::env::var("APPDATA").or_else(|_| std::env::var("HOME")).unwrap_or_else(|_| ".".into());
    std::path::PathBuf::from(base).join("halfway")
}

impl Halfway {
    fn new() -> Self {
        let shot = std::env::var("HALFWAY_SHOT").ok();
        let mute = std::env::var("HALFWAY_MUTE").is_ok() || shot.is_some();
        Self {
            scene: None,
            low: None,
            canvas: PixelCanvas::new(palette::W as u32, palette::H as u32),
            crt: None,
            quant: palette::Quantizer::new(),
            audio: audio::AudioOut::new(!mute),
            story: load_story(),
            slots: SaveSlots::new(home_dir().join("slots"), 1),
            sim: None,
            screen: Screen::Title,
            cursor: 0,
            page: 0,
            reg_cursor: 0,
            slot: 1,
            t: 0.0,
            note: String::new(),
            ending_shown: 1,
            pad: false,
            shot,
            frames: 0,
            shot_frames: std::env::var("HALFWAY_FRAMES").ok().and_then(|s| s.parse().ok()).unwrap_or(8),
            mute,
        }
    }

    fn slot_labels(&self) -> Vec<String> {
        (1..=3u32)
            .map(|s| match self.slots.load::<SaveData, _>(s, |_, v| Ok(v)) {
                Ok(e) => format!("Slot {s}: {}", e.label),
                Err(_) => format!("Slot {s}: empty"),
            })
            .collect()
    }

    fn new_game(&mut self, slot: u32) {
        self.slot = slot;
        let mut s = Sim::new(self.story.clone());
        s.trigger("intro", None);
        self.sim = Some(s);
        self.screen = Screen::Play;
        self.save();
    }

    fn continue_game(&mut self, slot: u32) -> bool {
        match self.slots.load::<SaveData, _>(slot, |_, v| Ok(v)) {
            Ok(e) => {
                self.slot = slot;
                self.sim = Some(Sim::restore(self.story.clone(), &e.data));
                self.screen = Screen::Play;
                true
            }
            Err(_) => false,
        }
    }

    fn save(&mut self) {
        if let Some(s) = &self.sim {
            let snap = s.snapshot();
            let label = snap.summary();
            if let Err(e) = self.slots.save(self.slot, &label, &snap) {
                log::warn!("save failed: {e}");
            }
        }
    }

    fn prompts(&self) -> ui::Prompts {
        ui::Prompts { pad: self.pad }
    }
}

fn nav_dir(ctx: &Context) -> i32 {
    let i = &ctx.input;
    let mut v = 0;
    if i.just_pressed(K::W) || i.just_pressed(K::Up) || i.nav_just_pressed(NavDir::Up) {
        v -= 1;
    }
    if i.just_pressed(K::S) || i.just_pressed(K::Down) || i.nav_just_pressed(NavDir::Down) {
        v += 1;
    }
    v
}

fn nav_side(ctx: &Context) -> i32 {
    let i = &ctx.input;
    let mut v = 0;
    if i.just_pressed(K::A) || i.just_pressed(K::Left) || i.nav_just_pressed(NavDir::Left) {
        v -= 1;
    }
    if i.just_pressed(K::D) || i.just_pressed(K::Right) || i.nav_just_pressed(NavDir::Right) {
        v += 1;
    }
    v
}

fn confirm(ctx: &Context) -> bool {
    let i = &ctx.input;
    i.just_pressed(K::Return) || i.just_pressed(K::Space) || i.just_pressed(K::E) || i.button_just_pressed(MouseButton::Left) || i.controller_just_pressed(Button::A)
}

fn back(ctx: &Context) -> bool {
    let i = &ctx.input;
    i.just_pressed(K::Escape) || i.controller_just_pressed(Button::B)
}

fn sim_input(ctx: &Context) -> SimInput {
    let i = &ctx.input;
    let mut mv = dust_engine::glam::Vec2::ZERO;
    if i.is_key_down(K::W) || i.is_key_down(K::Up) {
        mv.y += 1.0;
    }
    if i.is_key_down(K::S) || i.is_key_down(K::Down) {
        mv.y -= 1.0;
    }
    if i.is_key_down(K::D) || i.is_key_down(K::Right) {
        mv.x += 1.0;
    }
    if i.is_key_down(K::A) || i.is_key_down(K::Left) {
        mv.x -= 1.0;
    }
    let (lx, ly) = i.left_stick();
    mv.x += lx;
    mv.y -= ly;
    let mut look = dust_engine::glam::Vec2::ZERO;
    let (dx, dy) = i.mouse_delta();
    look.x += dx as f32 * 0.0028;
    look.y -= dy as f32 * 0.0028;
    let (rx, ry) = i.right_stick();
    look.x += rx * 0.045;
    look.y -= ry * 0.035;
    SimInput {
        mv,
        look,
        run: i.is_key_down(K::LShift) || i.is_key_down(K::RShift) || i.controller_button_down(Button::LeftStick),
        interact: i.just_pressed(K::E) || i.button_just_pressed(MouseButton::Left) || i.controller_just_pressed(Button::A),
        hold: i.is_key_down(K::E) || i.is_button_down(MouseButton::Left) || i.controller_button_down(Button::A),
        put_back: i.just_pressed(K::Q) || i.controller_just_pressed(Button::X),
        confirm: confirm(ctx),
        nav: nav_dir(ctx),
        skip_guide: i.just_pressed(K::G) || i.controller_just_pressed(Button::LeftShoulder),
    }
}

impl Game for Halfway {
    fn init(&mut self, ctx: &mut Context) -> Result<()> {
        let gl = ctx.gl();
        self.scene = Some(Scene::new(gl)?);
        self.low = Some(target::LowRes::new(gl, palette::W, palette::H)?);
        self.crt = Some(CrtPass::new(gl, palette::W as u32, palette::H as u32)?);
        if self.shot.is_some() {
            self.setup_shot();
        }
        Ok(())
    }

    fn update(&mut self, ctx: &mut Context, dt: f32) -> Result<()> {
        let dt = dt.min(0.1);
        self.t += dt;
        self.pad = ctx.input.last_device() == Device::Controller;
        if self.shot.is_some() {
            return Ok(());
        }
        let playing = self.screen == Screen::Play && self.sim.as_ref().map_or(false, |s| s.dialogue.is_none() && s.register.is_none() && !s.notebook_open && s.phase == Phase::Play);
        ctx.platform.sdl.mouse().set_relative_mouse_mode(playing);
        self.audio.update();
        match self.screen {
            Screen::Title => {
                let items = 4;
                self.cursor = (self.cursor as i32 + nav_dir(ctx)).rem_euclid(items) as usize;
                if confirm(ctx) {
                    match self.cursor {
                        0 => {
                            self.screen = Screen::Slots(true);
                            self.cursor = 0;
                        }
                        1 => {
                            self.screen = Screen::Slots(false);
                            self.cursor = 0;
                        }
                        2 => self.screen = Screen::Controls(false),
                        _ => ctx.should_quit = true,
                    }
                }
            }
            Screen::Slots(new) => {
                self.cursor = (self.cursor as i32 + nav_dir(ctx)).rem_euclid(3) as usize;
                if back(ctx) {
                    self.screen = Screen::Title;
                    self.cursor = if new { 0 } else { 1 };
                } else if confirm(ctx) {
                    let s = self.cursor as u32 + 1;
                    if new {
                        self.new_game(s);
                        self.audio.start_ambience();
                    } else if !self.continue_game(s) {
                        self.note = "That slot is empty.".into();
                    } else {
                        self.audio.start_ambience();
                    }
                }
            }
            Screen::Controls(from_pause) => {
                if back(ctx) || confirm(ctx) {
                    self.screen = if from_pause { Screen::Pause } else { Screen::Title };
                }
            }
            Screen::Pause => {
                self.cursor = (self.cursor as i32 + nav_dir(ctx)).rem_euclid(4) as usize;
                if back(ctx) || ctx.input.controller_just_pressed(Button::Start) {
                    self.screen = Screen::Play;
                } else if confirm(ctx) {
                    match self.cursor {
                        0 => self.screen = Screen::Play,
                        1 => self.screen = Screen::Controls(true),
                        2 => {
                            self.audio.master = if self.audio.master > 0.1 { 0.0 } else { 0.8 };
                        }
                        _ => {
                            self.save();
                            self.screen = Screen::Title;
                            self.cursor = 0;
                        }
                    }
                }
            }
            Screen::Ending => {
                if confirm(ctx) {
                    let total = self.sim.as_ref().and_then(|s| s.ending).map_or(1, |e| self.story.endings[e].lines.len());
                    if self.ending_shown < total {
                        self.ending_shown += 1;
                    } else {
                        self.screen = Screen::Title;
                        self.cursor = 0;
                        self.sim = None;
                    }
                }
            }
            Screen::Play => self.update_play(ctx, dt),
        }
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> Result<()> {
        let (w, h) = ctx.drawable_size();
        let gl = ctx.platform.gl.clone();
        let gl = &*gl;
        let in_world = matches!(self.screen, Screen::Play | Screen::Pause) && self.sim.as_ref().map_or(false, |s| s.phase == Phase::Play);
        let pr = self.prompts();
        if in_world {
            let sim = self.sim.as_ref().unwrap();
            let mut dress = [RoomDress::default(); 17];
            for r in &sim.rooms {
                let electric = r.era.electric();
                let on = r.lamp_on && !(sim.tripped && electric);
                dress[r.id.idx()] = RoomDress { era: r.era, lamp: if on { 1.0 } else { 0.0 } };
            }
            let v = View {
                eye: sim.eye(),
                yaw: sim.player.yaw,
                pitch: sim.player.pitch,
                fov: 74.0,
                aspect: palette::W as f32 / palette::H as f32,
                time: sim.time,
                snap: [palette::W as f32, palette::H as f32],
                dress,
                door_open: sim.doors.iter().map(|d| d.open).collect(),
                storm: sim.storm,
            };
            let low = self.low.as_mut().unwrap();
            low.bind(gl);
            self.scene.as_ref().unwrap().render(gl, &v, Some(sim));
            let rgba = low.read(gl).to_vec();
            self.quant.blit(&mut self.canvas, &rgba, palette::W, palette::H, 1.0);
            self.draw_overlays(&pr);
        } else {
            self.draw_flat(&pr);
        }
        let crt = self.crt.as_mut().unwrap();
        crt.update(gl, &self.canvas, ctx.time.delta.min(0.1), 0.55);
        let bloom = 0.55 + self.sim.as_ref().map_or(0.0, |s| if s.phase == Phase::Ending { 0.2 } else { 0.0 });
        crt.present(gl, w, h, &CrtParams { time: self.t, curvature: 0.05, persistence: 0.5, bloom, ..CrtParams::default() });
        self.frames += 1;
        if let Some(path) = self.shot.clone() {
            if self.frames == self.shot_frames {
                save_screenshot(gl, w, h, std::path::Path::new(&path))?;
                ctx.should_quit = true;
            }
        }
        Ok(())
    }
}

impl Halfway {
    fn update_play(&mut self, ctx: &mut Context, dt: f32) {
        let input = sim_input(ctx);
        let pad_pause = ctx.input.controller_just_pressed(Button::Start);
        let open_book = ctx.input.just_pressed(K::N) || ctx.input.just_pressed(K::Tab) || ctx.input.controller_just_pressed(Button::Y);
        let pressed_back = back(ctx);
        let side = nav_side(ctx);
        let Some(sim) = self.sim.as_mut() else {
            self.screen = Screen::Title;
            return;
        };
        match sim.phase {
            Phase::DayEnd => {
                sim.step(&input, dt);
                if input.confirm && sim.phase_t > 0.6 {
                    sim.next_day();
                    self.save();
                }
                return;
            }
            Phase::Ending => {
                self.ending_shown = 1;
                self.screen = Screen::Ending;
                return;
            }
            _ => {}
        }
        // Register overlay.
        if let Some(g) = sim.register {
            let free = sim.free_rooms();
            if !free.is_empty() {
                self.reg_cursor = (self.reg_cursor as i32 + input.nav).rem_euclid(free.len() as i32) as usize;
            }
            if input.confirm && !free.is_empty() {
                let r = free[self.reg_cursor.min(free.len() - 1)];
                sim.assign_room(g, r);
                self.reg_cursor = 0;
            }
        } else if sim.notebook_open {
            self.page = (self.page as i32 + side).max(0) as usize;
            if pressed_back || open_book || input.interact {
                sim.notebook_open = false;
            }
        } else if sim.dialogue.is_none() {
            if pressed_back || pad_pause {
                self.screen = Screen::Pause;
                self.cursor = 0;
                return;
            }
            if open_book {
                sim.notebook_open = true;
            }
        }
        let mut inp = input;
        if sim.register.is_some() || sim.notebook_open {
            inp.interact = false;
            inp.confirm = false;
        }
        sim.step(&inp, dt);
        let evs: Vec<_> = sim.events.drain(..).collect();
        let (storm, warm, inside) = (sim.storm, sim.room(sim.player_room()).fuel.min(60.0) / 60.0, sim.player_room() != RoomId::Yard);
        for e in evs {
            self.audio.play(e);
        }
        self.audio.set_mix(storm, warm, inside);
    }

    fn draw_overlays(&mut self, pr: &ui::Prompts) {
        let sim = self.sim.as_ref().unwrap();
        let c = &mut self.canvas;
        if let Some(d) = sim.current_scene_view() {
            ui::draw_dialogue(c, &d, pr);
        } else if let Some(g) = sim.register {
            ui::draw_register(c, sim, g, self.reg_cursor, pr);
        } else if sim.notebook_open {
            ui::draw_notebook(c, sim, self.page, pr);
        } else {
            ui::draw_hud(c, sim, pr);
        }
        if self.screen == Screen::Pause {
            ui::dim_all(c, 2);
            ui::panel(c, 90, 50, 140, 80);
            c.text_centered(palette::W / 2, 58, "PAUSED", ui::INK);
            let items = vec!["Resume".to_string(), "Controls".to_string(), format!("Sound: {}", if self.audio.master > 0.1 { "on" } else { "off" }), "Save and quit".to_string()];
            ui::draw_menu(c, 74, &items, self.cursor);
        }
    }

    fn draw_flat(&mut self, pr: &ui::Prompts) {
        let labels = self.slot_labels();
        let sim_ending = self.sim.as_ref().and_then(|s| s.ending);
        let phase = self.sim.as_ref().map(|s| s.phase);
        let c = &mut self.canvas;
        match self.screen {
            Screen::Title => {
                let items: Vec<String> = ["New game", "Continue", "Controls", "Quit"].iter().map(|s| s.to_string()).collect();
                ui::draw_title(c, self.t, &items, self.cursor, &self.note);
            }
            Screen::Slots(new) => ui::draw_slots(c, &labels, self.cursor, new, pr),
            Screen::Controls(_) => ui::draw_controls(c, pr),
            Screen::Ending => {
                if let Some(e) = sim_ending {
                    let en = &self.story.endings[e];
                    ui::draw_ending(c, &en.title, &en.lines, self.ending_shown, pr, self.t);
                }
            }
            _ => {
                if phase == Some(Phase::DayEnd) {
                    ui::draw_dayend(c, self.sim.as_ref().unwrap(), pr);
                } else {
                    c.fill_rect(0, 0, palette::W, palette::H, palette::BLACK);
                }
            }
        }
    }

    /// Screenshot mode: build a state from environment variables.
    fn setup_shot(&mut self) {
        let get = |k: &str| std::env::var(k).ok();
        let phase = get("HALFWAY_PHASE").unwrap_or_else(|| "play".into());
        match phase.as_str() {
            "title" => return,
            "slots" => {
                self.screen = Screen::Slots(true);
                return;
            }
            "controls" => {
                self.screen = Screen::Controls(false);
                return;
            }
            _ => {}
        }
        let day: u32 = get("HALFWAY_DAY").and_then(|s| s.parse().ok()).unwrap_or(1);
        let mut s = Sim::new(self.story.clone());
        if day > 1 {
            s.begin_day(day);
            for g in GuestId::ALL {
                if g.def().last_night < day {
                    s.guest_mut(g).state = sim::GState::Gone;
                    s.guest_mut(g).arriving_at = None;
                }
            }
        }
        s.guide_on = get("HALFWAY_GUIDE").is_some();
        if get("HALFWAY_COZY").is_some() {
            for r in sim::STOVES {
                s.room_mut(r).fuel = sim::FUEL_CAP;
                s.room_mut(r).temp = 17.0;
            }
            s.lamp = 16.0;
        }
        if let Some(ff) = get("HALFWAY_FF").and_then(|v| v.parse::<f32>().ok()) {
            let mut t = 0.0;
            while t < ff {
                if s.knocking().is_some() {
                    s.doors[FRONT_DOOR].want = true;
                }
                let inp = SimInput { confirm: true, interact: s.dialogue.is_some(), ..Default::default() };
                for g in GuestId::ALL {
                    if get("HALFWAY_NOAUTO").is_none() && s.guest(g).state == sim::GState::Waiting && !s.guest(g).greeted && s.guest(g).route.is_empty() && s.dialogue.is_none() && s.register.is_none() {
                        s.start_arrival(g);
                    }
                }
                if let Some(g) = s.register {
                    let free = s.free_rooms();
                    if let Some(r) = free.first() {
                        s.assign_room(g, *r);
                    }
                }
                if s.dialogue.is_some() && get("HALFWAY_KEEPDLG").is_none() {
                    s.step(&inp, 0.05);
                } else {
                    s.step(&SimInput::default(), 0.05);
                }
                s.events.clear();
                t += 0.05;
            }
        }
        if get("HALFWAY_DEBUG").is_some() {
            for g in &s.guests {
                eprintln!("GUEST {:?} {:?} {:?} {:?} chill {:.2} warm {:.2}", g.id, g.state, g.pos, g.posture, g.chill, g.warm);
            }
        }
        if get("HALFWAY_CLOSE").is_some() {
            s.doors[FRONT_DOOR].want = false;
        }
        if let Some(at) = get("HALFWAY_AT") {
            let v: Vec<f32> = at.split(',').filter_map(|x| x.trim().parse().ok()).collect();
            if v.len() == 3 {
                s.player.pos = Vec3::new(v[0], v[1], v[2]);
            }
        }
        let rad = |k: &str| get(k).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0).to_radians();
        if get("HALFWAY_YAW").is_some() {
            s.player.yaw = rad("HALFWAY_YAW");
        }
        s.player.pitch = rad("HALFWAY_PITCH");
        if let Some(item) = get("HALFWAY_HOLD") {
            let it = match item.as_str() {
                "soup" => content::Item::Soup,
                "oil" => content::Item::OilCan,
                "linen" => content::Item::Linen,
                _ => content::Item::Log,
            };
            s.player.hand = Some(sim::Held { item: it, n: 1 });
        }
        if let Some(sc) = get("HALFWAY_SCENE") {
            s.dialogue = None;
            if let Some(i) = s.story.scenes.iter().position(|x| x.id == sc) {
                s.start_scene(i, None);
                for _ in 0..20 {
                    s.step(&SimInput::default(), 0.1);
                }
            }
        }
        match phase.as_str() {
            "notebook" => s.notebook_open = true,
            "register" => {
                if s.register.is_none() {
                    s.register = Some(GuestId::Tobias);
                    s.guest_mut(GuestId::Tobias).greeted = true;
                }
            }
            "dayend" => {
                s.clock = content::DAY_END;
                s.step(&SimInput::default(), 0.05);
            }
            "ending" => {
                s.flags.set(&get("HALFWAY_FLAG").unwrap_or_else(|| "final_keep".into()), 1);
                let e = s.story.pick_ending(&s.flags);
                s.ending = e;
                s.phase = Phase::Ending;
                self.screen = Screen::Ending;
                self.ending_shown = 99;
            }
            _ => {}
        }
        if self.screen != Screen::Ending {
            self.screen = if phase == "pause" { Screen::Pause } else { Screen::Play };
        }
        self.sim = Some(s);
    }
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    App::run("HALFWAY", 1280, 720, Halfway::new())
}
