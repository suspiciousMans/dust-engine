//! The game shell: title, slots, pause, settings, journal and darkroom around the `Sim`.

use std::collections::HashMap;
use std::path::PathBuf;

use dust_engine::pixel::PixelCanvas;
use dust_engine::save::{SaveSlots, SlotError};
use serde::{Deserialize, Serialize};

use crate::audio::{sfx_for, Sfx};
use crate::settings::{data_dir, Settings};
use crate::sim::{Input, Phase, SaveData, Sim};
use crate::species::Zone;
use crate::ui::{self, DStage, SlotRow, Thumb, DEVELOP_SECS};

/// One frame of player intent, after the platform layer has mapped keys, mouse and pad.
#[derive(Clone, Copy, Default)]
pub struct Ctl {
    pub play: Input,
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub ok: bool,
    pub back: bool,
    pub pause: bool,
    pub journal: bool,
    pub alt: bool,
    pub prev: bool,
    pub next: bool,
    pub erase: bool,
    /// Pad in use: swaps key names for button names in prompts (reserved).
    pub pad: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Screen {
    Title(usize),
    Slots { new: bool, sel: usize, note: String, armed: bool },
    Play,
    Pause(usize),
    Settings { sel: usize, from_pause: bool },
    Journal { tab: usize, sel: usize },
}

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Meta {
    pub endings: Vec<String>,
    pub last_slot: u32,
}

pub const SAVE_VERSION: u32 = 1;

pub struct Game {
    pub sim: Sim,
    pub settings: Settings,
    pub screen: Screen,
    pub slot: u32,
    pub meta: Meta,
    pub thumbs: HashMap<u32, Thumb>,
    pub dark: DStage,
    pub dsel: usize,
    pub end_page: usize,
    pub quit: bool,
    pub t: f32,
    pub saved_toast: f32,
    dir: PathBuf,
    slots: SaveSlots,
    pub sfx: Vec<Sfx>,
    persist: bool,
}

fn hash(i: u32) -> f32 {
    (((i as f32) * 12.9898).sin() * 43758.5).fract().abs()
}

impl Game {
    pub fn new(dir: PathBuf, persist: bool) -> Self {
        let settings = if persist { Settings::load(&dir.join("settings.ron")) } else { Settings::default() };
        let meta: Meta = if persist { std::fs::read_to_string(dir.join("meta.ron")).ok().and_then(|t| ron::from_str(&t).ok()).unwrap_or_default() } else { Meta::default() };
        let mut g = Self {
            sim: Sim::new(crate::story::load()),
            settings,
            screen: Screen::Title(0),
            slot: 0,
            meta,
            thumbs: HashMap::new(),
            dark: DStage::Pick,
            dsel: 0,
            end_page: 0,
            quit: false,
            t: 0.0,
            saved_toast: 0.0,
            slots: SaveSlots::new(dir.join("slots"), SAVE_VERSION),
            dir,
            sfx: Vec::new(),
            persist,
        };
        g.apply_settings();
        g
    }

    pub fn apply_settings(&mut self) {
        self.settings.clamp();
        self.sim.slow_clock = self.settings.slow_clock;
        self.sim.hints_on = self.settings.hints;
        self.sim.base_fov = self.settings.fov;
        self.sim.set_steady(self.settings.steady);
    }

    fn save_settings(&self) {
        if self.persist {
            let _ = self.settings.save(&self.dir.join("settings.ron"));
        }
    }

    fn save_meta(&self) {
        if self.persist {
            let _ = std::fs::create_dir_all(&self.dir);
            if let Ok(t) = ron::ser::to_string_pretty(&self.meta, ron::ser::PrettyConfig::default()) {
                let _ = std::fs::write(self.dir.join("meta.ron"), t);
            }
        }
    }

    // ---- slots -----------------------------------------------------------------------

    pub fn slot_rows(&self) -> Vec<SlotRow> {
        let list = self.slots.list();
        (1..=3)
            .map(|n| match list.iter().find(|i| i.slot == n) {
                Some(i) => SlotRow { label: i.label.clone(), empty: false },
                None => SlotRow { label: String::new(), empty: true },
            })
            .collect()
    }

    pub fn any_save(&self) -> bool {
        self.slot_rows().iter().any(|r| !r.empty)
    }

    pub fn save(&mut self) {
        if self.slot == 0 || !self.persist {
            return;
        }
        let data = self.sim.to_save();
        match self.slots.save(self.slot, &self.sim.label(), &data) {
            Ok(()) => {
                self.saved_toast = 2.0;
                self.meta.last_slot = self.slot;
                self.save_meta();
            }
            Err(e) => log::warn!("save failed: {e}"),
        }
    }

    fn thumb_dir(&self, slot: u32) -> PathBuf {
        self.dir.join("plates").join(format!("slot{slot}"))
    }

    fn load_thumbs(&mut self) {
        self.thumbs.clear();
        let dir = self.thumb_dir(self.slot);
        let plates: Vec<(u32, String)> = self.sim.album.iter().flatten().chain(self.sim.roll.iter()).map(|p| (p.id, p.thumb.clone())).collect();
        for (id, name) in plates {
            if name.is_empty() {
                continue;
            }
            if let Some(t) = std::fs::read(dir.join(&name)).ok().and_then(|b| Thumb::from_png(&b)) {
                self.thumbs.insert(id, t);
            }
        }
    }

    pub fn new_game(&mut self, slot: u32) {
        self.sim = Sim::new(crate::story::load());
        self.slot = slot;
        self.thumbs.clear();
        if self.persist {
            let _ = std::fs::remove_dir_all(self.thumb_dir(slot));
        }
        self.apply_settings();
        self.end_page = 0;
        self.dark = DStage::Pick;
        self.screen = Screen::Play;
        self.save();
    }

    pub fn load_slot(&mut self, slot: u32) -> Result<(), String> {
        let env = self.slots.load::<SaveData, _>(slot, |_, v| Ok(v)).map_err(|e: SlotError| e.to_string())?;
        self.sim = Sim::new(crate::story::load());
        self.slot = slot;
        self.apply_settings();
        self.sim.load_save(&env.data);
        self.apply_settings();
        self.load_thumbs();
        self.dark = DStage::Pick;
        self.screen = Screen::Play;
        Ok(())
    }

    /// For screenshots and tests: jump straight into a state.
    pub fn debug_state(&mut self, day: u32, hour: f32, pos: Option<(f32, f32)>, yaw: Option<f32>) {
        let p = pos.unwrap_or((self.sim.player.pos.x, self.sim.player.pos.z));
        let mut s = SaveData { day, hour, pos: [p.0, 0.0, p.1], yaw: yaw.unwrap_or(0.0), film: 24, bulbs: 5, ..Default::default() };
        s.zones_seen = Zone::ALL.iter().copied().filter(|z| z.open_day() <= day).collect();
        self.sim.load_save(&s);
        self.apply_settings();
        self.screen = Screen::Play;
        self.sim.phase = Phase::Play;
    }

    // ---- per frame ---------------------------------------------------------------------

    pub fn update(&mut self, ctl: &Ctl, dt: f32) {
        self.t += dt;
        self.saved_toast = (self.saved_toast - dt).max(0.0);
        let screen = self.screen.clone();
        match screen {
            Screen::Title(sel) => self.update_title(ctl, sel, dt),
            Screen::Slots { new, sel, note, armed } => self.update_slots(ctl, new, sel, note, armed),
            Screen::Pause(sel) => self.update_pause(ctl, sel),
            Screen::Settings { sel, from_pause } => self.update_settings(ctl, sel, from_pause),
            Screen::Journal { tab, sel } => self.update_journal(ctl, tab, sel),
            Screen::Play => self.update_play(ctl, dt),
        }
    }

    fn title_items(&self) -> Vec<(&'static str, u8)> {
        let mut v = Vec::new();
        if self.any_save() {
            v.push(("CONTINUE", 0));
        }
        v.push(("NEW GAME", 1));
        if self.any_save() {
            v.push(("LOAD", 2));
        }
        v.push(("SETTINGS", 3));
        v.push(("QUIT", 4));
        v
    }

    fn menu_nav(ctl: &Ctl, sel: usize, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        if ctl.down {
            (sel + 1) % n
        } else if ctl.up {
            (sel + n - 1) % n
        } else {
            sel
        }
    }

    fn update_title(&mut self, ctl: &Ctl, sel: usize, dt: f32) {
        self.sim.time += dt;
        self.sim.player.yaw += dt * 0.04;
        let items = self.title_items();
        let n = items.len();
        let sel = Self::menu_nav(ctl, sel.min(n - 1), n);
        if sel != self.title_sel() {
            self.sfx.push(Sfx::Select);
        }
        self.screen = Screen::Title(sel);
        if ctl.ok {
            self.sfx.push(Sfx::Confirm);
            match items[sel].1 {
                0 => {
                    let s = if self.meta.last_slot > 0 && self.slots.exists(self.meta.last_slot) { self.meta.last_slot } else { self.slot_rows().iter().position(|r| !r.empty).map(|i| i as u32 + 1).unwrap_or(1) };
                    if let Err(e) = self.load_slot(s) {
                        self.screen = Screen::Slots { new: false, sel: 0, note: e, armed: false };
                    }
                }
                1 => self.screen = Screen::Slots { new: true, sel: 0, note: String::new(), armed: false },
                2 => self.screen = Screen::Slots { new: false, sel: 0, note: String::new(), armed: false },
                3 => self.screen = Screen::Settings { sel: 0, from_pause: false },
                _ => self.quit = true,
            }
        }
    }

    fn title_sel(&self) -> usize {
        match self.screen {
            Screen::Title(s) => s,
            _ => 0,
        }
    }

    fn update_slots(&mut self, ctl: &Ctl, new: bool, sel: usize, note: String, armed: bool) {
        let nsel = Self::menu_nav(ctl, sel, 3);
        let mut note = note;
        let mut armed = armed;
        if nsel != sel {
            self.sfx.push(Sfx::Select);
            armed = false;
            note.clear();
        }
        let rows = self.slot_rows();
        if ctl.back {
            self.screen = if self.slot > 0 && self.sim.phase != Phase::Card(0.0) && false { Screen::Play } else { Screen::Title(0) };
            return;
        }
        if ctl.erase && !rows[nsel].empty {
            if armed {
                let _ = self.slots.delete(nsel as u32 + 1);
                let _ = std::fs::remove_dir_all(self.thumb_dir(nsel as u32 + 1));
                note = "Erased.".into();
                armed = false;
            } else {
                note = "Press X again to erase this slot.".into();
                armed = true;
            }
        } else if ctl.ok {
            let slot = nsel as u32 + 1;
            if new {
                if !rows[nsel].empty && !armed {
                    note = ui::pk("This slot has a game. ENTER again to overwrite.");
                    armed = true;
                } else {
                    self.sfx.push(Sfx::Confirm);
                    self.new_game(slot);
                    return;
                }
            } else if rows[nsel].empty {
                note = "That slot is empty.".into();
                self.sfx.push(Sfx::Deny);
            } else {
                self.sfx.push(Sfx::Confirm);
                match self.load_slot(slot) {
                    Ok(()) => return,
                    Err(e) => note = format!("Could not load: {e}").chars().take(44).collect(),
                }
            }
        }
        self.screen = Screen::Slots { new, sel: nsel, note, armed };
    }

    fn update_pause(&mut self, ctl: &Ctl, sel: usize) {
        let n = 5;
        let sel = Self::menu_nav(ctl, sel, n);
        self.screen = Screen::Pause(sel);
        if ctl.back || ctl.pause {
            self.screen = Screen::Play;
            return;
        }
        if ctl.ok {
            self.sfx.push(Sfx::Confirm);
            match sel {
                0 => self.screen = Screen::Play,
                1 => {
                    self.save();
                }
                2 => self.screen = Screen::Journal { tab: 0, sel: 0 },
                3 => self.screen = Screen::Settings { sel: 0, from_pause: true },
                _ => {
                    self.save();
                    self.screen = Screen::Title(0);
                }
            }
        }
    }

    pub const SETTING_COUNT: usize = 9;

    fn update_settings(&mut self, ctl: &Ctl, sel: usize, from_pause: bool) {
        let sel = Self::menu_nav(ctl, sel, Self::SETTING_COUNT);
        let d = if ctl.right { 1.0 } else if ctl.left { -1.0 } else { 0.0 };
        let toggle = ctl.ok || d != 0.0;
        let s = &mut self.settings;
        match sel {
            0 => s.sensitivity += d * 0.1,
            1 if toggle => s.invert_y = !s.invert_y,
            2 => s.fov += d * 2.0,
            3 => {
                s.volume += d * 0.1;
            }
            4 if toggle => s.bloom = !s.bloom,
            5 if toggle => s.steady = !s.steady,
            6 if toggle => s.slow_clock = !s.slow_clock,
            7 if toggle => s.hints = !s.hints,
            _ => {}
        }
        if d != 0.0 || (ctl.ok && sel != 8) {
            self.sfx.push(Sfx::Select);
        }
        self.apply_settings();
        self.screen = Screen::Settings { sel, from_pause };
        if ctl.back || (ctl.ok && sel == 8) {
            self.save_settings();
            self.screen = if from_pause { Screen::Pause(3) } else { Screen::Title(0) };
        }
    }

    fn update_journal(&mut self, ctl: &Ctl, tab: usize, sel: usize) {
        let mut tab = tab;
        if ctl.prev {
            tab = (tab + 3) % 4;
        }
        if ctl.next {
            tab = (tab + 1) % 4;
        }
        let max = match tab {
            0 | 1 => 13,
            2 => 7,
            _ => 1,
        };
        let mut sel = sel.min(max - 1);
        if tab == 1 {
            if ctl.right {
                sel = (sel + 1) % max;
            }
            if ctl.left {
                sel = (sel + max - 1) % max;
            }
            if ctl.down {
                sel = (sel + 5).min(max - 1);
            }
            if ctl.up {
                sel = sel.saturating_sub(5);
            }
        } else {
            sel = Self::menu_nav(ctl, sel, max);
            if ctl.right && tab != 3 {
                tab = (tab + 1) % 4;
            }
            if ctl.left && tab != 3 {
                tab = (tab + 3) % 4;
            }
        }
        if ctl.prev || ctl.next {
            sel = 0;
            self.sfx.push(Sfx::Select);
        }
        self.screen = Screen::Journal { tab, sel };
        if ctl.back || ctl.journal || ctl.pause {
            self.screen = Screen::Play;
        }
    }

    fn input_for_sim(&self, ctl: &Ctl) -> Input {
        let mut i = ctl.play;
        let k = self.settings.sensitivity;
        i.look.x *= k;
        i.look.y *= k * if self.settings.invert_y { -1.0 } else { 1.0 };
        i.confirm = ctl.ok || ctl.play.interact;
        i.nav = ctl.down as i32 - ctl.up as i32;
        i
    }

    fn update_play(&mut self, ctl: &Ctl, dt: f32) {
        let phase = self.sim.phase;
        if ctl.pause && matches!(phase, Phase::Play | Phase::FinalShot | Phase::Dialogue) {
            self.screen = Screen::Pause(0);
            return;
        }
        if ctl.journal && phase == Phase::Play {
            self.screen = Screen::Journal { tab: 0, sel: 0 };
            return;
        }
        match phase {
            Phase::Darkroom => self.update_darkroom(ctl, dt),
            Phase::Ending(i, _) => {
                let n = self.sim.story.endings[i].lines.len();
                self.sim.step(&Input::default(), dt);
                if ctl.ok {
                    if self.end_page + 1 < n {
                        self.end_page += 1;
                        self.sfx.push(Sfx::Blip);
                    } else {
                        let id = self.sim.story.endings[i].id.clone();
                        if !self.meta.endings.contains(&id) {
                            self.meta.endings.push(id);
                        }
                        self.save_meta();
                        self.end_page = 0;
                        self.screen = Screen::Title(0);
                    }
                }
            }
            _ => {
                let inp = self.input_for_sim(ctl);
                self.sim.step(&inp, dt);
            }
        }
        // The sim's sounds.
        let events = std::mem::take(&mut self.sim.events);
        let mut slept = false;
        for e in &events {
            if let Some(s) = sfx_for(e) {
                self.sfx.push(s);
            }
            if matches!(e, crate::sim::Event::Sleep) {
                slept = true;
            }
        }
        if slept {
            self.save();
        }
    }

    fn update_darkroom(&mut self, ctl: &Ctl, dt: f32) {
        let n_extra = self.sim.negative as usize;
        let total = self.sim.roll.len() + n_extra;
        let stage = self.dark.clone();
        match stage {
            DStage::Pick => {
                if ctl.back {
                    self.sim.leave_darkroom();
                    return;
                }
                if total == 0 {
                    return;
                }
                self.dsel = self.dsel.min(total - 1);
                let ns = Self::menu_nav(ctl, self.dsel, total);
                if ns != self.dsel {
                    self.sfx.push(Sfx::Select);
                }
                self.dsel = ns;
                if ctl.ok || ctl.alt {
                    if self.dsel < n_extra {
                        self.sim.develop_negative();
                        return;
                    }
                    let idx = self.dsel - n_extra;
                    let id = self.sim.roll[idx].id;
                    if ctl.alt {
                        self.finish_develop(idx, 3.0, "BATH");
                    } else {
                        self.sfx.push(Sfx::Develop);
                        self.dark = DStage::Develop { t: 0.0, plate: idx, centre: 0.45 + hash(id) * 0.3 };
                    }
                }
            }
            DStage::Develop { t, plate, centre } => {
                let t2 = t + dt;
                if ctl.back {
                    self.dark = DStage::Pick;
                } else if ctl.ok {
                    let p = t2 / DEVELOP_SECS;
                    let off = p - centre;
                    let (b, how) = if off.abs() < 0.07 {
                        (10.0, "PERFECT")
                    } else if off.abs() < 0.17 {
                        (5.0, "GOOD")
                    } else if off < 0.0 {
                        (-3.0, "THIN")
                    } else {
                        (-4.0, "MUDDY")
                    };
                    self.finish_develop(plate, b, how);
                } else if ctl.alt {
                    self.finish_develop(plate, 3.0, "BATH");
                } else if t2 >= DEVELOP_SECS {
                    self.finish_develop(plate, -6.0, "OVERDONE");
                } else {
                    self.dark = DStage::Develop { t: t2, plate, centre };
                }
            }
            DStage::Result { plate, bonus, t, how } => {
                let t2 = t + dt;
                if ctl.ok || t2 > 2.6 {
                    self.dark = DStage::Pick;
                } else {
                    self.dark = DStage::Result { plate, bonus, t: t2, how };
                }
            }
        }
    }

    fn finish_develop(&mut self, idx: usize, bonus: f32, how: &'static str) {
        if let Some(p) = self.sim.file_plate(idx, bonus) {
            self.dark = DStage::Result { plate: p, bonus, t: 0.0, how };
        } else {
            self.dark = DStage::Pick;
        }
        let total = self.sim.roll.len() + self.sim.negative as usize;
        self.dsel = self.dsel.min(total.saturating_sub(1));
    }

    // ---- drawing -----------------------------------------------------------------------

    /// True when the 3D world should be drawn behind the UI.
    pub fn show_world(&self) -> bool {
        !matches!(self.sim.phase, Phase::Darkroom | Phase::Ending(..)) || !matches!(self.screen, Screen::Play)
    }

    /// Called after the 3D picture is on the canvas and before any UI goes on.
    pub fn capture(&mut self, c: &PixelCanvas) {
        if let Some(id) = self.sim.thumb_request.take() {
            let th = Thumb::capture(c);
            if self.persist && self.slot > 0 {
                let dir = self.thumb_dir(self.slot);
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::fs::write(dir.join(format!("{id}.png")), th.to_png());
            }
            let name = format!("{id}.png");
            if let Some(p) = self.sim.roll.iter_mut().find(|p| p.id == id) {
                p.thumb = name.clone();
            }
            if let Some((p, _)) = self.sim.last_plate.as_mut() {
                if p.id == id {
                    p.thumb = name;
                }
            }
            self.thumbs.insert(id, th);
        }
    }

    pub fn draw(&self, c: &mut PixelCanvas) {
        let thumbs = |id: u32| self.thumbs.get(&id).cloned();
        match &self.screen {
            Screen::Title(sel) => {
                let items: Vec<String> = self.title_items().iter().map(|i| i.0.to_string()).collect();
                ui::draw_title(c, &items, *sel, self.t);
                if !self.meta.endings.is_empty() {
                    c.text(5, 5, &format!("ENDINGS {}/{}", self.meta.endings.len(), self.sim.story.endings.len()), crate::palette::AMBER);
                }
            }
            Screen::Slots { new, sel, note, .. } => ui::draw_slots(c, if *new { "NEW GAME: CHOOSE A SLOT" } else { "LOAD GAME" }, &self.slot_rows(), *sel, note),
            Screen::Pause(sel) => {
                self.draw_play(c, &thumbs);
                ui::dim(c, 0.6);
                let items: Vec<String> = ["RESUME", "SAVE", "JOURNAL", "SETTINGS", "SAVE AND QUIT TO TITLE"].iter().map(|s| s.to_string()).collect();
                ui::draw_menu(c, "PAUSED", &items, *sel, 40);
                if self.saved_toast > 0.0 {
                    c.text_centered(ui::W / 2, 130, "SAVED", crate::palette::GLOW);
                }
            }
            Screen::Settings { sel, .. } => {
                ui::dim(c, 0.8);
                let s = &self.settings;
                let onoff = |b: bool| if b { "ON" } else { "OFF" };
                let items = vec![
                    format!("LOOK SPEED   {:.1}", s.sensitivity),
                    format!("INVERT Y     {}", onoff(s.invert_y)),
                    format!("FIELD OF VIEW {:.0}", s.fov),
                    format!("VOLUME       {:.0}", s.volume * 10.0),
                    format!("BLOOM        {}", onoff(s.bloom)),
                    format!("STEADY HANDS {}", onoff(s.steady)),
                    format!("SLOW CLOCK   {}", onoff(s.slow_clock)),
                    format!("HINTS        {}", onoff(s.hints)),
                    "BACK".to_string(),
                ];
                ui::draw_menu(c, "SETTINGS", &items, *sel, 14);
                ui::draw_hint_bar(c, "LEFT/RIGHT change   ESC back");
            }
            Screen::Journal { tab, sel } => ui::draw_journal(c, &self.sim, *tab, *sel, &thumbs),
            Screen::Play => self.draw_play(c, &thumbs),
        }
    }

    fn draw_play(&self, c: &mut PixelCanvas, thumbs: &dyn Fn(u32) -> Option<Thumb>) {
        let sim = &self.sim;
        match sim.phase {
            Phase::Card(t) => ui::draw_card(c, sim.day, sim.attempt, t),
            Phase::Play | Phase::FinalShot => {
                ui::draw_hud(c, sim, true);
                if let Some((p, _)) = &sim.last_plate {
                    ui::draw_last_plate(c, p, thumbs(p.id).as_ref());
                }
                ui::draw_white(c, sim.white);
            }
            Phase::Dialogue => {
                if let Some(r) = &sim.runner {
                    let v = r.view(&sim.story, 1);
                    ui::draw_dialogue(c, &v, r.stage(), self.t);
                }
                ui::draw_white(c, sim.white);
            }
            Phase::Sleeping(t) => ui::draw_sleep(c, t),
            Phase::Darkroom => ui::draw_darkroom(c, sim, &self.dark, self.dsel, thumbs),
            Phase::Ending(i, t) => {
                let e = &sim.story.endings[i];
                ui::draw_ending(c, &e.title, &e.lines, self.end_page, t);
            }
        }
        if self.saved_toast > 0.0 && matches!(sim.phase, Phase::Play | Phase::Card(_)) {
            c.text_right(ui::W - 5, 4, "SAVED", crate::palette::GLOW);
        }
    }

    /// 0..1 for the CRT bloom surge (flash, white-out).
    pub fn glow(&self) -> f32 {
        self.sim.white.min(1.0)
    }

    pub fn mood(&self) -> (f32, f32, f32) {
        let day = crate::sim::env::daylight(self.sim.hour);
        let hush = match self.screen {
            Screen::Play => 1.0,
            _ => 0.6,
        };
        (self.sim.fog, 1.0 - day, hush)
    }

    pub fn drain_sfx(&mut self) -> Vec<Sfx> {
        std::mem::take(&mut self.sfx)
    }
}

pub fn default_dir() -> PathBuf {
    data_dir()
}

impl Game {
    /// Screenshot helper: a few plates in the album and on the roll.
    pub fn debug_demo(&mut self) {
        use crate::sim::photo::Plate;
        use crate::species::Kind;
        for (i, k) in Kind::ALL.iter().enumerate().take(8) {
            let p = Plate { id: i as u32 + 1, kind: Some(*k), quality: 30.0 + i as f32 * 8.0, developed: true, day: 1 + i as u32 / 3, hour: 7.0 + i as f32, title: format!("{}, sitting up", k.name()), notes: vec!["Sharp, well framed, and the light was kind.".into()], ..Default::default() };
            self.sim.album[k.idx()] = Some(p);
        }
        for j in 0..3 {
            let p = Plate { id: 20 + j, kind: Some(Kind::ALL[j as usize]), quality: 55.0 + j as f32 * 9.0, day: 1, hour: 8.0 + j as f32, title: "Hare".into(), notes: vec!["A touch soft; steady next time.".into()], ..Default::default() };
            self.sim.roll.push(p);
        }
        self.sim.negative = true;
        self.sim.flags.add("tapes", 2);
        self.sim.seen.push("tape1".into());
        self.sim.seen.push("tape2".into());
        self.sim.update_flags();
    }
}
