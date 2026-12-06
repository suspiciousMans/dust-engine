//! Screens and flow: title, save slots, settings, controls, play, pause,
//! journal and the ending. The sim knows nothing about any of it.

use std::sync::Arc;

use dust_engine::pixel::PixelCanvas;
use dust_engine::save::SaveSlots;

use crate::palette::*;
use crate::render;
use crate::settings::{data_dir, Settings};
use crate::sim::{Event, Input, Phase, Sim};
use crate::slots;
use crate::story::Story;
use crate::ui::{self, panel, shadow, text_c, wrap, CH, CW};
use crate::view::Gfx;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Title,
    Slots { new: bool },
    Settings,
    Controls,
    Play,
    Pause,
    Journal,
    Ending,
}

/// Menu edges for one frame.
#[derive(Clone, Copy, Default, Debug)]
pub struct Menu {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub confirm: bool,
    pub back: bool,
    pub start: bool,
    pub journal: bool,
    pub skip: bool,
    pub del: bool,
}

#[derive(Clone, Default)]
pub struct Frame {
    pub sim: Input,
    pub menu: Menu,
    pub pad: bool,
}

pub struct Game {
    pub screen: Screen,
    pub prev: Screen,
    pub sel: usize,
    pub sim: Sim,
    pub story: Arc<Story>,
    pub settings: Settings,
    pub store: Option<SaveSlots>,
    pub slot: Option<u32>,
    pub gfx: Gfx,
    pub pad: bool,
    pub t: f32,
    pub quit: bool,
    pub banner: Option<(String, f32)>,
    pub events: Vec<Event>,
    pub tab: usize,
    pub page: usize,
    pub confirm_del: Option<u32>,
    endings_seen: Vec<String>,
    pub glow: f32,
    dirty: f32,
}

pub const TAPE_NAMES: [&str; 9] = ["HUT SHELF", "FIRST LANDING", "THE BRACKET", "THE STAYS", "THE ROT", "THE GALLERY BOX", "FEEDER GALLERY", "THE WHITEOUT", "THE SPARK GAP"];

impl Game {
    pub fn new(story: Arc<Story>, persist: bool) -> Self {
        let settings = if persist { Settings::load(&data_dir().join("settings.ron")) } else { Settings::default() };
        let store = if persist { Some(slots::store()) } else { None };
        let sim = Sim::new(story.clone());
        Self { screen: Screen::Title, prev: Screen::Title, sel: 0, sim, story, settings, store, slot: None, gfx: Gfx::new(), pad: false, t: 0.0, quit: false, banner: None, events: vec![], tab: 0, page: 0, confirm_del: None, endings_seen: vec![], glow: 0.0, dirty: 0.0 }
    }

    pub fn mouse_captured(&self) -> bool {
        self.screen == Screen::Play
    }

    fn infos(&self) -> Vec<dust_engine::save::SlotInfo> {
        self.store.as_ref().map(|s| s.list()).unwrap_or_default()
    }

    pub fn save_now(&mut self) {
        if let (Some(store), Some(slot)) = (&self.store, self.slot) {
            let mut s = self.sim.to_save();
            for e in &self.endings_seen {
                if !s.endings_seen.contains(e) {
                    s.endings_seen.push(e.clone());
                }
            }
            if let Err(e) = store.save(slot, &self.sim.label(), &s) {
                log::warn!("save failed: {e}");
            }
        }
        self.dirty = 0.0;
    }

    pub fn start_game(&mut self, slot: u32, load: bool) {
        let mut sim = Sim::new(self.story.clone());
        if load {
            if let Some(data) = self.store.as_ref().and_then(|s| slots::load(s, slot)) {
                sim.apply_save(&data);
                self.endings_seen = data.endings_seen.clone();
                if sim.landing == 0 && sim.tasks_done == 0 && !sim.tut_done {
                    sim.begin();
                }
            } else {
                sim.begin();
            }
        } else {
            let prior = self.store.as_ref().and_then(|s| slots::load(s, slot)).map(|d| d.endings_seen).unwrap_or_default();
            sim.endings_seen = prior.clone();
            self.endings_seen = prior;
            sim.begin();
        }
        self.sim = sim;
        self.slot = Some(slot);
        self.screen = Screen::Play;
        self.save_now();
    }

    pub fn save_settings(&self) {
        if self.store.is_some() {
            let _ = self.settings.save(&data_dir().join("settings.ron"));
        }
    }

    pub fn update(&mut self, dt: f32, f: &Frame) {
        self.t += dt;
        self.pad = f.pad;
        let m = f.menu;
        if let Some((_, t)) = self.banner.as_mut() {
            *t -= dt;
        }
        if self.banner.as_ref().is_some_and(|b| b.1 <= 0.0) {
            self.banner = None;
        }
        self.glow = (self.glow - dt * 2.5).max(0.0);
        match self.screen {
            Screen::Title => self.title(&m),
            Screen::Slots { new } => self.slots_screen(&m, new),
            Screen::Settings => self.settings_screen(&m),
            Screen::Controls => {
                if m.back || m.confirm || m.start {
                    self.screen = self.prev;
                }
            }
            Screen::Play => self.play(dt, f),
            Screen::Pause => self.pause(&m),
            Screen::Journal => self.journal(&m),
            Screen::Ending => {
                if m.confirm {
                    self.page += 1;
                    let n = self.ending_lines().len();
                    if self.page > n {
                        self.finish_run();
                    }
                }
            }
        }
    }

    fn nav(&mut self, m: &Menu, n: usize) {
        if m.down {
            self.sel = (self.sel + 1) % n;
        }
        if m.up {
            self.sel = (self.sel + n - 1) % n;
        }
    }

    fn title(&mut self, m: &Menu) {
        let has = !self.infos().is_empty();
        let items = if has { 5 } else { 4 };
        self.nav(m, items);
        if m.confirm {
            let label = self.title_items(has)[self.sel];
            match label {
                "NEW GAME" => {
                    self.screen = Screen::Slots { new: true };
                    self.sel = slots::slot_for_new_game(&self.infos()) as usize - 1;
                }
                "CONTINUE" => {
                    self.screen = Screen::Slots { new: false };
                    self.sel = slots::latest(&self.infos()).unwrap_or(1) as usize - 1;
                }
                "SETTINGS" => {
                    self.prev = Screen::Title;
                    self.screen = Screen::Settings;
                    self.sel = 0;
                }
                "CONTROLS" => {
                    self.prev = Screen::Title;
                    self.screen = Screen::Controls;
                }
                _ => self.quit = true,
            }
        }
    }

    pub fn title_items(&self, has: bool) -> Vec<&'static str> {
        if has { vec!["CONTINUE", "NEW GAME", "SETTINGS", "CONTROLS", "QUIT"] } else { vec!["NEW GAME", "SETTINGS", "CONTROLS", "QUIT"] }
    }

    fn slots_screen(&mut self, m: &Menu, new: bool) {
        self.nav(m, slots::COUNT as usize);
        let slot = self.sel as u32 + 1;
        if let Some(d) = self.confirm_del {
            if m.confirm {
                if let Some(s) = &self.store {
                    let _ = s.delete(d);
                }
                self.confirm_del = None;
            } else if m.back {
                self.confirm_del = None;
            }
            return;
        }
        if m.back {
            self.screen = Screen::Title;
            self.sel = 0;
        } else if m.del && self.infos().iter().any(|i| i.slot == slot) {
            self.confirm_del = Some(slot);
        } else if m.confirm {
            let exists = self.infos().iter().any(|i| i.slot == slot);
            if new {
                self.start_game(slot, false);
            } else if exists {
                self.start_game(slot, true);
            }
        }
    }

    fn settings_screen(&mut self, m: &Menu) {
        self.nav(m, 6);
        let d = m.right as i32 - m.left as i32;
        let s = &mut self.settings;
        match self.sel {
            0 => s.sensitivity += d as f32 * 0.1,
            1 if d != 0 || m.confirm => s.invert_y = !s.invert_y,
            2 => s.fov += d as f32 * 5.0,
            3 if d != 0 || m.confirm => s.bloom = !s.bloom,
            4 => s.volume += d as f32 * 0.1,
            5 if m.confirm => {
                self.settings.clamp();
                self.save_settings();
                self.screen = self.prev;
                self.sel = 0;
                return;
            }
            _ => {}
        }
        self.settings.clamp();
        if m.back {
            self.save_settings();
            self.screen = self.prev;
            self.sel = 0;
        }
    }

    fn pause(&mut self, m: &Menu) {
        self.nav(m, 5);
        if m.start || m.back {
            self.screen = Screen::Play;
            return;
        }
        if m.confirm {
            match self.sel {
                0 => self.screen = Screen::Play,
                1 => {
                    self.prev = Screen::Pause;
                    self.screen = Screen::Settings;
                    self.sel = 0;
                }
                2 => {
                    self.prev = Screen::Pause;
                    self.screen = Screen::Controls;
                }
                3 => {
                    self.save_now();
                    self.screen = Screen::Title;
                    self.sel = 0;
                }
                _ => {
                    self.save_now();
                    self.quit = true;
                }
            }
        }
    }

    fn journal(&mut self, m: &Menu) {
        if m.back || m.journal || m.start {
            self.screen = Screen::Play;
            return;
        }
        if m.left || m.right {
            self.tab = 1 - self.tab;
            self.sel = 0;
        }
        let n = if self.tab == 0 { 9 } else { 8 };
        self.nav(m, n);
    }

    fn play(&mut self, dt: f32, f: &Frame) {
        let m = f.menu;
        if m.start {
            self.save_now();
            self.screen = Screen::Pause;
            self.sel = 0;
            return;
        }
        if m.journal && self.sim.dlg.is_none() && self.sim.task.is_none() {
            self.screen = Screen::Journal;
            self.sel = 0;
            return;
        }
        if m.skip {
            self.sim.skip_guide();
        }
        let mut inp = f.sim.clone();
        inp.look.y *= if self.settings.invert_y { -1.0 } else { 1.0 };
        inp.look *= self.settings.sensitivity;
        self.sim.step(&inp, dt);
        let evs: Vec<Event> = self.sim.events.drain(..).collect();
        for e in &evs {
            match e {
                Event::Landing(l) => {
                    self.banner = Some((format!("{} - {} M", crate::world::LANDING_NAMES[(*l).min(7)], crate::world::LANDINGS[(*l).min(7)] as i32), 4.0));
                    self.save_now();
                }
                Event::TapeGot(n) => self.banner = Some((format!("TAPE {} OF 9 - {}", self.sim.tapes_count(), TAPE_NAMES[(*n as usize).min(8)]), 4.0)),
                Event::TaskDone(_) => self.save_now(),
                Event::Strike { .. } | Event::Thunder(_) => self.glow = 1.0,
                _ => {}
            }
        }
        self.events.extend(evs);
        self.dirty += dt;
        if self.dirty > 20.0 {
            self.save_now();
        }
        if self.sim.phase == Phase::Ending {
            self.screen = Screen::Ending;
            self.page = 0;
        }
    }

    pub fn ending_lines(&self) -> Vec<String> {
        self.sim.ending.map(|i| self.story.dlg.endings[i].lines.clone()).unwrap_or_default()
    }

    fn finish_run(&mut self) {
        if let Some(i) = self.sim.ending {
            let id = self.story.dlg.endings[i].id.clone();
            if !self.endings_seen.contains(&id) {
                self.endings_seen.push(id);
            }
        }
        // A fresh climb, remembering the endings.
        let seen = self.endings_seen.clone();
        let mut sim = Sim::new(self.story.clone());
        sim.endings_seen = seen;
        self.sim = sim;
        self.save_now();
        self.slot = None;
        self.screen = Screen::Title;
        self.sel = 0;
    }

    pub fn bloom(&self) -> f32 {
        if !self.settings.bloom {
            return 0.0;
        }
        0.75 + self.glow * 0.9 + self.sim.charge * 0.4
    }

    // ----- drawing ---------------------------------------------------------------

    pub fn render(&mut self, c: &mut PixelCanvas) {
        match self.screen {
            Screen::Title | Screen::Slots { .. } | Screen::Settings | Screen::Controls if self.prev != Screen::Pause || self.screen == Screen::Title || matches!(self.screen, Screen::Slots { .. }) => {
                self.backdrop(c);
            }
            _ => render::render(&mut self.gfx, c, &self.sim, self.settings.fov),
        }
        match self.screen {
            Screen::Title => self.draw_title(c),
            Screen::Slots { new } => self.draw_slots(c, new),
            Screen::Settings => self.draw_settings(c),
            Screen::Controls => self.draw_controls(c),
            Screen::Play => {
                ui::hud(c, &self.gfx, &self.sim, self.pad, self.banner.as_ref().map(|b| (b.0.as_str(), b.1)));
                ui::dialogue(c, &self.sim, self.pad, H - 24);
            }
            Screen::Pause => self.draw_pause(c),
            Screen::Journal => self.draw_journal(c),
            Screen::Ending => self.draw_ending(c),
        }
    }

    fn backdrop(&mut self, c: &mut PixelCanvas) {
        // The mast against the storm, slowly turning.
        let mut s = Sim::new(self.story.clone());
        s.pos = dust_engine::glam::Vec3::new(-5.0, 1.42, -14.0);
        s.yaw = 0.95 + (self.t * 0.05).sin() * 0.15;
        s.pitch = 0.62;
        s.time = self.t;
        render::render(&mut self.gfx, c, &s, 70.0);
    }

    fn dim(&self, c: &mut PixelCanvas) {
        for y in (0..H).step_by(2) {
            c.hline(0, W, y, BG);
        }
    }

    fn draw_title(&mut self, c: &mut PixelCanvas) {
        let has = !self.infos().is_empty();
        c.fill_rect(0, 40, W, 58, BG);
        c.hline(0, W, 40, MID);
        c.hline(0, W, 97, DIM);
        let t = "L O N G W A V E";
        for (i, ch) in t.chars().enumerate() {
            let x = W / 2 - (t.len() as i32 * 12) / 2 + i as i32 * 12;
            let s = if ch == ' ' { continue } else { ch.to_string() };
            c.text(x + 1, 52, &s, DIM);
            c.text(x, 51, &s, PALE);
        }
        text_c(c, W / 2, 72, "SKERROW MAST - NIGHT OF THE STORM ELLEN", AMBER_D);
        text_c(c, W / 2, 84, "ONE HOLD AT A TIME", MID);
        for (i, it) in self.title_items(has).iter().enumerate() {
            let sel = i == self.sel;
            let y = 122 + i as i32 * 14;
            if sel {
                c.fill_rect(W / 2 - 60, y - 2, 120, 11, DIM);
            }
            text_c(c, W / 2, y, it, if sel { PALE } else { MID });
        }
        text_c(c, W / 2, H - 10, ui::key(self.pad, "W S  SELECT   ENTER  OK", "D-PAD  SELECT   A  OK"), DIM);
    }

    fn draw_slots(&mut self, c: &mut PixelCanvas, new: bool) {
        self.dim(c);
        panel(c, 80, 40, 240, 130, MID);
        text_c(c, W / 2, 48, if new { "NEW GAME: CHOOSE A SLOT" } else { "CONTINUE: CHOOSE A SLOT" }, PALE);
        let infos = self.infos();
        for s in 1..=slots::COUNT {
            let y = 68 + (s as i32 - 1) * 28;
            let sel = self.sel as u32 + 1 == s;
            if sel {
                c.fill_rect(86, y - 3, 228, 24, DIM);
            }
            c.text(92, y, &format!("SLOT {s}"), if sel { PALE } else { MID });
            match infos.iter().find(|i| i.slot == s) {
                Some(i) => {
                    c.text(92, y + 10, &i.label.chars().take(34).collect::<String>(), BRIGHT);
                    let a = slots::ago(i.saved_at_unix);
                    c.text(308 - a.len() as i32 * CW, y, &a, MID);
                }
                None => {
                    c.text(92, y + 10, "EMPTY", DIM);
                }
            }
        }
        if let Some(d) = self.confirm_del {
            c.fill_rect(100, 100, 200, 34, BG);
            c.rect(100, 100, 200, 34, ALARM);
            text_c(c, W / 2, 108, &format!("DELETE SLOT {d}?"), ALARM);
            text_c(c, W / 2, 120, ui::key(self.pad, "ENTER YES   ESC NO", "A YES   B NO"), MID);
        }
        text_c(c, W / 2, 178, ui::key(self.pad, "ENTER  OK   X  DELETE   ESC  BACK", "A  OK   X  DELETE   B  BACK"), DIM);
    }

    fn draw_settings(&mut self, c: &mut PixelCanvas) {
        self.dim(c);
        panel(c, 90, 36, 220, 140, MID);
        text_c(c, W / 2, 44, "SETTINGS", PALE);
        let s = &self.settings;
        let rows = [
            ("LOOK SPEED".to_string(), format!("{:.1}", s.sensitivity)),
            ("INVERT Y".to_string(), if s.invert_y { "ON" } else { "OFF" }.to_string()),
            ("FIELD OF VIEW".to_string(), format!("{}", s.fov as i32)),
            ("BLOOM".to_string(), if s.bloom { "ON" } else { "OFF" }.to_string()),
            ("VOLUME".to_string(), format!("{}%", (s.volume * 100.0) as i32)),
            ("BACK".to_string(), String::new()),
        ];
        for (i, (k, v)) in rows.iter().enumerate() {
            let y = 62 + i as i32 * 17;
            let sel = i == self.sel;
            if sel {
                c.fill_rect(96, y - 3, 208, 13, DIM);
            }
            c.text(102, y, k, if sel { PALE } else { MID });
            c.text(298 - v.len() as i32 * CW, y, v, if sel { AMBER } else { BRIGHT });
        }
        text_c(c, W / 2, 168, ui::key(self.pad, "A D  CHANGE   ESC  BACK", "D-PAD  CHANGE   B  BACK"), DIM);
    }

    fn draw_controls(&mut self, c: &mut PixelCanvas) {
        self.dim(c);
        panel(c, 20, 14, 360, 196, MID);
        text_c(c, W / 2, 20, "CONTROLS", PALE);
        let kb = [
            ("WASD / MOUSE", "WALK / LOOK"),
            ("LEFT / RIGHT CLICK", "LEFT / RIGHT HAND: REACH, GRIP"),
            ("SPACE", "BRACE AND REST / CLIMB ONTO DECK"),
            ("E", "USE / CONFIRM"),
            ("C", "CLIP TO RING"),
            ("Q", "RELEASE (HANG ON LANYARD)"),
            ("F  /  R", "HEADLAMP  /  RADIO CONTROL"),
            ("TAB", "JOURNAL"),
            ("SHIFT", "SPRINT"),
            ("ESC", "PAUSE"),
        ];
        let gp = [
            ("L STICK / R STICK", "WALK / LOOK"),
            ("LB-LT / RB-RT", "LEFT / RIGHT HAND"),
            ("A", "BRACE AND REST / CLIMB ONTO DECK"),
            ("X", "USE / CONFIRM"),
            ("Y", "CLIP TO RING"),
            ("B", "RELEASE"),
            ("D-PAD UP / DOWN", "HEADLAMP / RADIO"),
            ("BACK", "JOURNAL"),
            ("L3", "SPRINT"),
            ("START", "PAUSE"),
        ];
        let rows = if self.pad { gp } else { kb };
        for (i, (k, v)) in rows.iter().enumerate() {
            let y = 36 + i as i32 * 14;
            c.text(32, y, k, AMBER);
            c.text(150, y, v, BRIGHT);
        }
        text_c(c, W / 2, 182, "LEFT HAND AND RIGHT HAND MOVE ONE AT A TIME. KEEP THREE POINTS ON THE STEEL.", MID);
        text_c(c, W / 2, 194, "CLIP IN AT EVERY RING. WHEN THE MAST SINGS, LET GO OF THE STEEL.", MID);
    }

    fn draw_pause(&mut self, c: &mut PixelCanvas) {
        self.dim(c);
        panel(c, 130, 50, 140, 110, MID);
        text_c(c, W / 2, 58, "PAUSED", PALE);
        for (i, it) in ["RESUME", "SETTINGS", "CONTROLS", "SAVE AND TITLE", "SAVE AND QUIT"].iter().enumerate() {
            let y = 78 + i as i32 * 15;
            let sel = i == self.sel;
            if sel {
                c.fill_rect(136, y - 3, 128, 13, DIM);
            }
            text_c(c, W / 2, y, it, if sel { PALE } else { MID });
        }
        text_c(c, W / 2, 150, &format!("{} - {} M - {} TAPES", crate::world::LANDING_NAMES[self.sim.landing.min(7)], self.sim.max_y as i32, self.sim.tapes_count()), DIM);
    }

    fn draw_journal(&mut self, c: &mut PixelCanvas) {
        self.dim(c);
        panel(c, 14, 10, 372, 205, MID);
        let tabs = ["TAPES", "LOGS"];
        for (i, t) in tabs.iter().enumerate() {
            let x = 24 + i as i32 * 60;
            if i == self.tab {
                c.fill_rect(x - 3, 16, 54, 11, DIM);
            }
            c.text(x, 18, &format!("{} {}", t, if i == 0 { self.sim.tapes_count() } else { self.sim.logs.count_ones() }), if i == self.tab { PALE } else { MID });
        }
        let names: Vec<(String, bool, String)> = if self.tab == 0 {
            (0..9u8).map(|n| (format!("{}. {}", n + 1, TAPE_NAMES[n as usize]), self.sim.has_tape(n), format!("tape{n}"))).collect()
        } else {
            (0..8u8).map(|n| (format!("LOG {}", crate::world::LANDING_NAMES[n as usize]), self.sim.logs & (1 << n) != 0, format!("log{n}"))).collect()
        };
        for (i, (name, have, _)) in names.iter().enumerate() {
            let y = 36 + i as i32 * 14;
            let sel = i == self.sel;
            if sel {
                c.fill_rect(20, y - 3, 130, 13, DIM);
            }
            let label = if *have { name.clone() } else { "? ? ?".to_string() };
            c.text(26, y, &label.chars().take(20).collect::<String>(), if !*have { DIM } else if sel { PALE } else { BRIGHT });
        }
        if let Some((_, have, when)) = names.get(self.sel) {
            if *have {
                if let Some((_, lines)) = self.story.text_of(when) {
                    let mut y = 36;
                    for (who, text) in lines {
                        c.text(160, y, &who, AMBER);
                        y += CH + 2;
                        for l in wrap(&text, 36) {
                            c.text(160, y, &l, PALE);
                            y += CH;
                        }
                        y += 6;
                    }
                }
            } else {
                c.text(160, 36, "NOT FOUND YET", DIM);
            }
        }
        text_c(c, W / 2, 202, ui::key(self.pad, "W S  SELECT   A D  TAPES / LOGS   TAB  CLOSE", "D-PAD  SELECT   LEFT RIGHT  TAB   B  CLOSE"), DIM);
    }

    fn draw_ending(&mut self, c: &mut PixelCanvas) {
        c.clear(BG);
        let Some(i) = self.sim.ending else { return };
        let e = &self.story.dlg.endings[i];
        let n = e.lines.len();
        let t = self.page;
        for k in 0..=3 {
            c.hline(0, W, 20 + k, WARM[1]);
        }
        text_c(c, W / 2, 34, &e.title, AMBER);
        let shown = t.min(n);
        let mut y = 70;
        for line in e.lines.iter().take(shown.max(1)) {
            for l in wrap(line, 56) {
                text_c(c, W / 2, y, &l, PALE);
                y += CH + 1;
            }
            y += 5;
        }
        if t >= n {
            text_c(c, W / 2, H - 40, &format!("ENDINGS FOUND  {} OF 6", self.endings_seen.len() + if self.endings_seen.contains(&e.id) { 0 } else { 1 }), MID);
            text_c(c, W / 2, H - 24, "THE MAST IS QUIET. CLIMB AGAIN FOR ANOTHER VOICE.", AMBER_D);
        }
        shadow(c, W - 70, H - 10, ui::key(self.pad, "ENTER", "A"), DIM);
    }
}
