//! The game proper: screens, the cursor and camera, the build tool, the
//! dialogue and dawn flow, saving. Windowless, so tests drive it with `Input`.

use std::path::PathBuf;

use dust_engine::dialogue::{DialogueEvent, Runner, VoterInput};
use dust_engine::save::SaveSlots;
use glam::Vec2;

use crate::art::{T, VIEW_H, VIEW_W, VIEW_Y, WORLD_PX};
use crate::audio::Sfx;
use crate::defs::*;
use crate::input::{Input, Key};
use crate::map::{H, W};
use crate::settings::Settings;
use crate::sim::*;
use crate::slots;
use crate::story::Content;
use crate::ui;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SlotMode {
    Load,
    Save,
    New,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Screen {
    Title { sel: usize },
    Intro { page: usize, t: f32 },
    Play,
    Pause { sel: usize },
    Report { t: f32 },
    Ledger { page: usize, scroll: usize },
    Ending { page: usize, t: f32 },
    Lost { sel: usize },
    Slots { sel: usize, mode: SlotMode, back: Box<Screen> },
    Settings { sel: usize, back: Box<Screen> },
    Controls { back: Box<Screen> },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Select,
    Build,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
    pub t: f32,
    pub warn: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arm {
    Demolish(u32),
    Call,
}

pub struct Game {
    pub content: Content,
    pub town: Town,
    pub screen: Screen,
    pub settings: Settings,
    pub store: Option<SaveSlots>,
    pub cursor: (i32, i32),
    pub cam: (f32, f32),
    pub tool: Tool,
    pub item: usize,
    pub toasts: Vec<Toast>,
    pub runner: Option<Runner>,
    pub minimap: bool,
    pub banner: f32,
    pub flares: Vec<(Vec2, Vec2, f32)>,
    pub sfx: Vec<Sfx>,
    pub quit: bool,
    pub time: f32,
    pub pad: bool,
    pub mouse_mode: bool,
    pub armed: Option<(Arm, f32)>,
    pub ending: Option<usize>,
    pub endings_seen: Vec<String>,
    pub settings_path: Option<PathBuf>,
    pub profile_path: Option<PathBuf>,
    pub guide_kind_seen: Option<usize>,
    pub last_deny: Option<Deny>,
    pending_report: bool,
    rep: (i32, i32, f32),
    stick_acc: Vec2,
    last_mouse: Vec2,
    pub fast: bool,
    pub slot: u32,
    pub in_game: bool,
    pub saved_msg: f32,
    pub flash: f32,
    pub pulse: f32,
}

pub fn unlocked_kinds(t: &Town) -> Vec<Kind> {
    let mut v = Vec::new();
    for (cat, _) in CATS {
        for k in buildable() {
            if def(k).cat == cat && t.unlocked(k) {
                v.push(k);
            }
        }
    }
    v
}

impl Game {
    pub fn new(content: Content, settings: Settings, store: Option<SaveSlots>) -> Self {
        let mut town = Town::new();
        town.pace = settings.pace;
        let hc = town.map.hearth;
        let cursor = (hc.0 as i32 + 1, hc.1 as i32 + 4);
        let mut g = Self {
            content,
            town,
            screen: Screen::Title { sel: 0 },
            settings,
            store,
            cursor,
            cam: (0.0, 0.0),
            tool: Tool::Select,
            item: 0,
            toasts: Vec::new(),
            runner: None,
            minimap: true,
            banner: 0.0,
            flares: Vec::new(),
            sfx: Vec::new(),
            quit: false,
            time: 0.0,
            pad: false,
            mouse_mode: false,
            armed: None,
            ending: None,
            endings_seen: Vec::new(),
            settings_path: None,
            profile_path: None,
            guide_kind_seen: None,
            last_deny: None,
            pending_report: false,
            rep: (0, 0, 0.0),
            stick_acc: Vec2::ZERO,
            last_mouse: Vec2::ZERO,
            fast: false,
            slot: 1,
            in_game: false,
            saved_msg: 0.0,
            flash: 0.0,
            pulse: 0.0,
        };
        g.center_cam();
        g
    }

    pub fn load_profile(&mut self, path: PathBuf) {
        self.endings_seen = std::fs::read_to_string(&path).ok().and_then(|t| ron::from_str(&t).ok()).unwrap_or_default();
        self.profile_path = Some(path);
    }

    fn save_profile(&self) {
        if let Some(p) = &self.profile_path {
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            if let Ok(s) = ron::to_string(&self.endings_seen) {
                let _ = std::fs::write(p, s);
            }
        }
    }

    fn center_cam(&mut self) {
        let c = (self.cursor.0 * T + T / 2, self.cursor.1 * T + T / 2);
        self.cam = (c.0 as f32 - VIEW_W as f32 / 2.0, c.1 as f32 - VIEW_H as f32 / 2.0);
        self.clamp_cam();
    }

    fn clamp_cam(&mut self) {
        self.cam.0 = self.cam.0.clamp(0.0, (WORLD_PX - VIEW_W) as f32);
        self.cam.1 = self.cam.1.clamp(0.0, (WORLD_PX - VIEW_H) as f32);
    }

    pub fn cam_i(&self) -> (i32, i32) {
        (self.cam.0.round() as i32, self.cam.1.round() as i32)
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.toasts.push(Toast { text: text.into(), t: 4.5, warn: false });
        if self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
    }

    pub fn warn(&mut self, text: impl Into<String>) {
        self.toasts.push(Toast { text: text.into(), t: 5.5, warn: true });
        if self.toasts.len() > 5 {
            self.toasts.remove(0);
        }
    }

    /// Tension 0..1 for the audio and the CRT.
    pub fn tension(&self) -> f32 {
        if matches!(self.screen, Screen::Play) {
            (self.town.dim_ramp() * 0.85 + (self.town.pressure / 150.0).min(0.15)).min(1.0)
        } else {
            0.0
        }
    }

    /// Extra bloom for the CRT: dawn and flares flash, the Dim dulls.
    pub fn bloom_boost(&self) -> f32 {
        self.flash * 0.8 + 0.15 * self.pulse
    }

    pub fn menu(&self) -> Vec<Kind> {
        unlocked_kinds(&self.town)
    }

    pub fn selected_kind(&self) -> Option<Kind> {
        let m = self.menu();
        m.get(self.item.min(m.len().saturating_sub(1))).copied()
    }

    pub fn has_saves(&self) -> bool {
        self.store.as_ref().map_or(false, |s| !s.list().is_empty())
    }

    // ---------- starting and loading ----------
    pub fn new_game(&mut self, slot: u32) {
        let mut town = Town::new();
        town.pace = self.settings.pace;
        if !self.settings.guide {
            town.skip_guide();
        }
        self.town = town;
        self.slot = slot;
        self.in_game = true;
        self.runner = None;
        self.toasts.clear();
        self.tool = Tool::Select;
        self.item = 0;
        let hc = self.town.map.hearth;
        self.cursor = (hc.0 as i32 + 1, hc.1 as i32 + 4);
        self.center_cam();
        self.begin_night_goals();
        self.town.triggers.push_back("dusk1".into());
        self.banner = 6.0;
        self.pending_report = false;
        self.guide_kind_seen = None;
        self.ending = None;
        self.screen = Screen::Play;
    }

    fn begin_night_goals(&mut self) {
        let goals = self.content.night(self.town.night).goals.clone();
        self.town.set_goals(goals);
    }

    pub fn load_slot(&mut self, slot: u32) -> bool {
        let Some(store) = &self.store else { return false };
        match slots::load(store, slot) {
            Ok(mut t) => {
                t.pace = self.settings.pace;
                self.town = t;
                let goals = self.content.night(self.town.night).goals.clone();
                self.town.set_goals(goals);
                self.slot = if slot == slots::AUTO { 1 } else { slot };
                self.in_game = true;
                self.runner = None;
                self.toasts.clear();
                self.pending_report = self.town.phase == Phase::Dawn;
                let hc = self.town.map.hearth;
                self.cursor = (hc.0 as i32 + 1, hc.1 as i32 + 4);
                self.center_cam();
                self.screen = Screen::Play;
                self.banner = 3.0;
                true
            }
            Err(e) => {
                log::warn!("load failed: {e}");
                false
            }
        }
    }

    pub fn save_slot(&mut self, slot: u32) {
        if let Some(store) = &self.store {
            match slots::save(store, slot, &self.town) {
                Ok(()) => {
                    self.saved_msg = 2.0;
                }
                Err(e) => log::warn!("save failed: {e}"),
            }
        }
    }

    pub fn save_settings(&self) {
        if let Some(p) = &self.settings_path {
            let _ = self.settings.save(p);
        }
    }

    // ---------- the frame ----------
    pub fn update(&mut self, dt: f32, inp: &Input) {
        self.time += dt;
        self.pad = inp.pad;
        self.flash = (self.flash - dt * 1.2).max(0.0);
        self.saved_msg = (self.saved_msg - dt).max(0.0);
        for t in &mut self.toasts {
            t.t -= dt;
        }
        self.toasts.retain(|t| t.t > 0.0);
        for f in &mut self.flares {
            f.2 -= dt;
        }
        self.flares.retain(|f| f.2 > 0.0);
        if let Some((_, t)) = &mut self.armed {
            *t -= dt;
            if *t <= 0.0 {
                self.armed = None;
            }
        }
        self.pulse = (self.pulse - dt * 2.0).max(0.0);
        match self.screen.clone() {
            Screen::Title { sel } => self.title(inp, sel),
            Screen::Intro { page, t } => self.intro(dt, inp, page, t),
            Screen::Play => self.play(dt, inp),
            Screen::Pause { sel } => self.pause(inp, sel),
            Screen::Report { t } => self.report(dt, inp, t),
            Screen::Ledger { page, scroll } => self.ledger(inp, page, scroll),
            Screen::Ending { page, t } => self.ending_screen(dt, inp, page, t),
            Screen::Lost { sel } => self.lost(inp, sel),
            Screen::Slots { sel, mode, back } => self.slots_screen(inp, sel, mode, *back),
            Screen::Settings { sel, back } => self.settings_screen(inp, sel, *back),
            Screen::Controls { back } => {
                if inp.confirm() || inp.back() {
                    self.sfx.push(Sfx::Select);
                    self.screen = *back;
                }
            }
        }
    }

    // ---------- menus ----------
    pub fn nav(&self, inp: &Input) -> i32 {
        (inp.pressed(Key::Down) as i32) - (inp.pressed(Key::Up) as i32)
    }

    /// Mouse hover over menu rows; returns a hovered row, and whether it was clicked.
    fn hover_row(&mut self, inp: &Input, n: usize, first: i32, gap: i32) -> (Option<usize>, bool) {
        if let Some(m) = inp.mouse {
            if (m - self.last_mouse).length() > 0.5 || inp.click {
                self.last_mouse = m;
                for i in 0..n {
                    let r = ui::menu_row(i, first, gap);
                    if r.contains(m) {
                        return (Some(i), inp.click);
                    }
                }
            }
        }
        (None, false)
    }

    fn title(&mut self, inp: &Input, sel: usize) {
        let items = ui::title_items(self);
        let n = items.len();
        let mut sel = sel.min(n - 1);
        let (hov, clicked) = self.hover_row(inp, n, ui::TITLE_Y, 14);
        if let Some(h) = hov {
            sel = h;
        }
        let d = self.nav(inp);
        if d != 0 {
            sel = (sel as i32 + d).rem_euclid(n as i32) as usize;
            self.sfx.push(Sfx::Move);
        }
        self.screen = Screen::Title { sel };
        if inp.pressed(Key::Enter) || clicked {
            self.sfx.push(Sfx::Confirm);
            match items[sel] {
                "CONTINUE" => {
                    let latest = self.store.as_ref().and_then(|s| slots::latest(&s.list()));
                    if let Some(slot) = latest {
                        if !self.load_slot(slot) {
                            self.warn("That save would not load");
                        }
                    }
                }
                "NEW GAME" => {
                    let list = self.store.as_ref().map(|s| s.list()).unwrap_or_default();
                    let slot = slots::slot_for_new_game(&list);
                    self.screen = Screen::Intro { page: 0, t: 0.0 };
                    self.slot = slot;
                }
                "LOAD" => self.screen = Screen::Slots { sel: 0, mode: SlotMode::Load, back: Box::new(Screen::Title { sel }) },
                "SETTINGS" => self.screen = Screen::Settings { sel: 0, back: Box::new(Screen::Title { sel }) },
                "CONTROLS" => self.screen = Screen::Controls { back: Box::new(Screen::Title { sel }) },
                "QUIT" => self.quit = true,
                _ => {}
            }
        }
    }

    fn intro(&mut self, dt: f32, inp: &Input, page: usize, t: f32) {
        let t = t + dt;
        let n = self.content.intro.len();
        if n == 0 {
            let slot = self.slot;
            self.new_game(slot);
            return;
        }
        let len = self.content.intro[page.min(n - 1)].chars().count() as f32;
        if inp.confirm() {
            if t * 40.0 < len {
                self.screen = Screen::Intro { page, t: len / 40.0 + 0.1 };
            } else if page + 1 >= n {
                let slot = self.slot;
                self.sfx.push(Sfx::Boot);
                self.new_game(slot);
            } else {
                self.sfx.push(Sfx::Page);
                self.screen = Screen::Intro { page: page + 1, t: 0.0 };
            }
            return;
        }
        if inp.pressed(Key::Esc) {
            let slot = self.slot;
            self.new_game(slot);
            return;
        }
        self.screen = Screen::Intro { page, t };
    }

    fn pause(&mut self, inp: &Input, sel: usize) {
        let items = ui::pause_items(self);
        let n = items.len();
        let mut sel = sel.min(n - 1);
        let (hov, clicked) = self.hover_row(inp, n, ui::PAUSE_Y, 13);
        if let Some(h) = hov {
            sel = h;
        }
        let d = self.nav(inp);
        if d != 0 {
            sel = (sel as i32 + d).rem_euclid(n as i32) as usize;
            self.sfx.push(Sfx::Move);
        }
        self.screen = Screen::Pause { sel };
        if inp.pressed(Key::Esc) || inp.pressed(Key::Back) || inp.rclick {
            self.screen = Screen::Play;
            return;
        }
        if inp.pressed(Key::Enter) || clicked {
            self.sfx.push(Sfx::Confirm);
            let back = Box::new(Screen::Pause { sel });
            match items[sel] {
                "RESUME" => self.screen = Screen::Play,
                "SAVE" => self.screen = Screen::Slots { sel: 0, mode: SlotMode::Save, back },
                "LOAD" => self.screen = Screen::Slots { sel: 0, mode: SlotMode::Load, back },
                "SETTINGS" => self.screen = Screen::Settings { sel: 0, back },
                "CONTROLS" => self.screen = Screen::Controls { back },
                "SKIP GUIDE" => {
                    self.town.skip_guide();
                    self.screen = Screen::Play;
                }
                "TITLE" => {
                    self.save_slot(slots::AUTO);
                    self.screen = Screen::Title { sel: 0 };
                }
                _ => {}
            }
        }
    }

    fn lost(&mut self, inp: &Input, sel: usize) {
        let has_auto = self.store.as_ref().map_or(false, |s| s.exists(slots::AUTO));
        let n = if has_auto { 2 } else { 1 };
        let mut sel = sel.min(n - 1);
        let d = self.nav(inp);
        if d != 0 {
            sel = (sel as i32 + d).rem_euclid(n as i32) as usize;
            self.sfx.push(Sfx::Move);
        }
        self.screen = Screen::Lost { sel };
        if inp.pressed(Key::Enter) || inp.click {
            if has_auto && sel == 0 {
                if self.load_slot(slots::AUTO) {
                    return;
                }
            }
            self.in_game = false;
            self.screen = Screen::Title { sel: 0 };
        }
    }

    fn ledger(&mut self, inp: &Input, page: usize, scroll: usize) {
        let mut page = page;
        let mut scroll = scroll;
        if inp.pressed(Key::Next) || inp.pressed(Key::Right) {
            page = (page + 1) % 3;
            scroll = 0;
            self.sfx.push(Sfx::Page);
        }
        if inp.pressed(Key::Prev) || inp.pressed(Key::Left) {
            page = (page + 2) % 3;
            scroll = 0;
            self.sfx.push(Sfx::Page);
        }
        if inp.pressed(Key::Down) {
            scroll += 1;
        }
        if inp.pressed(Key::Up) {
            scroll = scroll.saturating_sub(1);
        }
        scroll = (scroll as f32 - inp.wheel).max(0.0) as usize;
        if inp.pressed(Key::Notes) || inp.back() || inp.pressed(Key::Enter) {
            self.screen = Screen::Play;
            return;
        }
        self.screen = Screen::Ledger { page, scroll };
    }

    fn slots_screen(&mut self, inp: &Input, sel: usize, mode: SlotMode, back: Screen) {
        let n = 4usize;
        let mut sel = sel.min(n - 1);
        let (hov, clicked) = self.hover_row(inp, n, ui::SLOT_Y, 30);
        if let Some(h) = hov {
            sel = h;
        }
        let d = self.nav(inp);
        if d != 0 {
            sel = (sel as i32 + d).rem_euclid(n as i32) as usize;
            self.sfx.push(Sfx::Move);
        }
        let slot = if sel == 3 { slots::AUTO } else { sel as u32 + 1 };
        self.screen = Screen::Slots { sel, mode, back: Box::new(back.clone()) };
        if inp.back() {
            self.screen = back;
            return;
        }
        if inp.pressed(Key::Enter) || clicked {
            let exists = self.store.as_ref().map_or(false, |s| s.exists(slot));
            match mode {
                SlotMode::Load => {
                    if exists && self.load_slot(slot) {
                        self.sfx.push(Sfx::Confirm);
                    } else {
                        self.sfx.push(Sfx::Deny);
                    }
                }
                SlotMode::Save => {
                    if slot == slots::AUTO {
                        self.sfx.push(Sfx::Deny);
                    } else {
                        self.save_slot(slot);
                        self.sfx.push(Sfx::Confirm);
                        self.screen = back;
                    }
                }
                SlotMode::New => {}
            }
        }
    }

    fn settings_screen(&mut self, inp: &Input, sel: usize, back: Screen) {
        let n = 7usize;
        let mut sel = sel.min(n - 1);
        let (hov, clicked) = self.hover_row(inp, n, ui::SET_Y, 14);
        if let Some(h) = hov {
            sel = h;
        }
        let d = self.nav(inp);
        if d != 0 {
            sel = (sel as i32 + d).rem_euclid(n as i32) as usize;
            self.sfx.push(Sfx::Move);
        }
        let step = (inp.pressed(Key::Right) as i32) - (inp.pressed(Key::Left) as i32) + (inp.pressed(Key::Enter) || clicked) as i32;
        if step != 0 {
            self.sfx.push(Sfx::Select);
            let s = &mut self.settings;
            match sel {
                0 => s.bloom = !s.bloom,
                1 => s.crt = !s.crt,
                2 => s.volume = ((s.volume * 10.0).round() / 10.0 + 0.1 * step as f32 + if step > 0 && s.volume >= 1.0 { -1.1 } else { 0.0 }).clamp(0.0, 1.0),
                3 => s.pace = (s.pace as i32 + step).rem_euclid(3) as u8,
                4 => s.edge_pan = !s.edge_pan,
                5 => s.guide = !s.guide,
                _ => {}
            }
            self.town.pace = self.settings.pace;
            if sel == 6 {
                self.save_settings();
                self.screen = back;
                return;
            }
        }
        if inp.back() {
            self.save_settings();
            self.screen = back;
            return;
        }
        self.screen = Screen::Settings { sel, back: Box::new(back) };
    }

    // ---------- the dawn report and the ending ----------
    fn report(&mut self, dt: f32, inp: &Input, t: f32) {
        self.screen = Screen::Report { t: t + dt };
        if t > 0.6 && (inp.confirm() || inp.pressed(Key::Act)) {
            self.sfx.push(Sfx::Confirm);
            // The dawn autosave: the town as it stands, before the next dusk.
            self.town.hold = false;
            if self.town.night >= NIGHTS {
                self.town.next_night();
                self.screen = Screen::Play;
                return;
            }
            self.save_slot(slots::AUTO);
            self.town.next_night();
            self.screen = Screen::Play;
        }
    }

    fn ending_screen(&mut self, dt: f32, inp: &Input, page: usize, t: f32) {
        let Some(e) = self.ending else {
            self.screen = Screen::Title { sel: 0 };
            return;
        };
        let lines = &self.content.story.endings[e].lines;
        let pages = lines.len() + 1;
        let t = t + dt;
        if inp.confirm() {
            let len = lines.get(page).map_or(0, |l| l.chars().count()) as f32;
            if page < lines.len() && t * 45.0 < len {
                self.screen = Screen::Ending { page, t: len / 45.0 + 0.1 };
            } else if page + 1 >= pages + 1 {
                self.in_game = false;
                self.screen = Screen::Title { sel: 0 };
            } else {
                self.sfx.push(Sfx::Page);
                self.screen = Screen::Ending { page: page + 1, t: 0.0 };
            }
            return;
        }
        self.screen = Screen::Ending { page, t };
    }

    fn finish_game(&mut self) {
        self.town.derive_flags();
        let idx = self.content.story.pick_ending(&self.town.flags);
        let idx = idx.unwrap_or(self.content.story.endings.len().saturating_sub(1));
        if self.content.story.endings.is_empty() {
            self.in_game = false;
            self.screen = Screen::Title { sel: 0 };
            return;
        }
        let id = self.content.story.endings[idx].id.clone();
        if !self.endings_seen.contains(&id) {
            self.endings_seen.push(id);
            self.save_profile();
        }
        self.ending = Some(idx);
        self.town.win();
        self.sfx.push(Sfx::Win);
        self.screen = Screen::Ending { page: 0, t: 0.0 };
    }

    // ---------- playing ----------
    fn play(&mut self, dt: f32, inp: &Input) {
        // Dialogue first: it owns the screen.
        if self.runner.is_some() {
            self.dialogue(dt, inp);
            return;
        }
        if let Some(trig) = self.town.triggers.pop_front() {
            let seen = self.town.seen.clone();
            let night = self.town.night;
            let found = self.content.story.find_scene(&trig, &self.town.flags, &seen, |_| true);
            let _ = night;
            if let Some(i) = found {
                self.runner = Some(Runner::start(i));
                self.sfx.push(Sfx::Page);
                return;
            }
        }
        if self.pending_report && self.town.triggers.is_empty() {
            self.pending_report = false;
            self.screen = Screen::Report { t: 0.0 };
            return;
        }
        if self.town.phase == Phase::Lost {
            self.sfx.push(Sfx::Lost);
            self.screen = Screen::Lost { sel: 0 };
            return;
        }
        if self.town.night >= NIGHTS && self.town.phase == Phase::Dawn && !self.town.hold && self.town.triggers.is_empty() && self.ending.is_none() {
            // The last dawn has been dismissed and the final scene has played out.
            self.finish_game();
            return;
        }
        if inp.pressed(Key::Esc) {
            self.screen = Screen::Pause { sel: 0 };
            return;
        }
        if inp.pressed(Key::Notes) {
            self.sfx.push(Sfx::Page);
            self.screen = Screen::Ledger { page: 0, scroll: 0 };
            return;
        }
        if inp.pressed(Key::Map) {
            self.minimap = !self.minimap;
        }
        self.input_tools(dt, inp);
        // The world.
        let fast = inp.held(Key::Fast) && !self.town.clock_held;
        self.fast = fast;
        let speed = if fast { 3.0 } else { 1.0 };
        self.town.step(dt * speed);
        for e in self.town.drain_events() {
            self.on_event(e);
        }
        self.banner = (self.banner - dt).max(0.0);
        self.follow_guide();
        self.update_cam(dt, inp);
    }

    fn dialogue(&mut self, dt: f32, inp: &Input) {
        let mut vi = VoterInput { confirm: inp.confirm() || inp.pressed(Key::Act), nav: self.nav(inp) };
        if let (Some(m), Some(r)) = (inp.mouse, &self.runner) {
            // Click a choice directly.
            let v = r.view(&self.content.story, 1);
            if !v.choices.is_empty() && (m - self.last_mouse).length() > 0.5 {
                self.last_mouse = m;
            }
            if inp.click && !v.choices.is_empty() {
                for i in 0..v.choices.len() {
                    if ui::choice_rect(i).contains(m) {
                        vi.nav = i as i32 - v.cursor as i32;
                        vi.confirm = false;
                        // Move first, confirm next frame via the pending click.
                        self.pending_click_choice(i);
                    }
                }
            }
        }
        let Some(mut r) = self.runner.take() else { return };
        let (done, evs) = r.update(dt, &self.content.story, &mut self.town.flags, &[vi]);
        for e in evs {
            match e {
                DialogueEvent::Blip => self.sfx.push(Sfx::Blip),
                DialogueEvent::Choice { .. } => self.sfx.push(Sfx::Confirm),
                DialogueEvent::SceneEnd { scene } => {
                    let id = self.content.story.scenes[scene].id.clone();
                    if !self.town.seen.contains(&id) {
                        self.town.seen.push(id.clone());
                    }
                    if id.starts_with("dusk") || id == "intro" {
                        self.banner = self.banner.max(5.0);
                    }
                    if id == "final" {
                        self.finish_game();
                    }
                }
                _ => {}
            }
        }
        if !done {
            self.runner = Some(r);
        }
    }

    fn pending_click_choice(&mut self, _i: usize) {}

    fn follow_guide(&mut self) {
        let Some(step) = self.town.guide_step() else {
            return;
        };
        if self.guide_kind_seen == Some(step) {
            return;
        }
        self.guide_kind_seen = Some(step);
        let want = match step {
            1 => Some(Kind::Lamp),
            2 => Some(Kind::Woodcutter),
            3 => Some(Kind::Cabin),
            4 => Some(Kind::Lamplighter),
            _ => None,
        };
        if let Some(k) = want {
            if let Some(i) = self.menu().iter().position(|&x| x == k) {
                self.item = i;
                self.tool = Tool::Build;
            }
        }
    }

    pub fn guide_text(&self) -> Option<&str> {
        let s = self.town.guide_step()?;
        self.content.guide.get(s).map(|s| s.as_str())
    }

    fn on_event(&mut self, e: Event) {
        match e {
            Event::NightBegan(n) => {
                let goals = self.content.night(n).goals.clone();
                self.town.set_goals(goals);
                self.banner = 6.0;
                self.sfx.push(Sfx::Dawn);
            }
            Event::DimBegan => {
                self.warn("THE DIM RISES");
                self.sfx.push(Sfx::Dim);
            }
            Event::DawnBegan => {
                self.pending_report = true;
                self.flash = 1.0;
                self.sfx.push(Sfx::Dawn);
            }
            Event::Placed(_) => {}
            Event::BuildDone(id) => {
                if let Some(b) = self.town.building(id) {
                    let n = b.kind.name();
                    let lantern = b.kind.is_lantern();
                    self.say(format!("{n} is finished"));
                    self.sfx.push(if lantern { Sfx::Light } else { Sfx::Done });
                }
            }
            Event::Demolished(k) => {
                self.say(format!("{} taken down", k.name()));
                self.sfx.push(Sfx::Demolish);
            }
            Event::LampOut(_) => {
                self.warn("A lantern has gone out");
                self.sfx.push(Sfx::Out);
            }
            Event::LampSnuffed(_) => {
                self.warn("A lantern was snuffed");
                self.sfx.push(Sfx::Out);
            }
            Event::Relit(_) => self.sfx.push(Sfx::Light),
            Event::HushSpawned(_) => {
                if self.town.hushes.len() < 3 {
                    self.sfx.push(Sfx::Hush);
                }
            }
            Event::HushDied(_, _) => {}
            Event::Tag(i) => {
                let name = self.content.tag(i).map(|t| t.name.clone()).unwrap_or_default();
                self.say(format!("A brass tag: {name}"));
                self.sfx.push(Sfx::Tag);
            }
            Event::Hollowed => {
                self.warn("Someone walked out into the dark");
                self.sfx.push(Sfx::Hush);
            }
            Event::Immigrants(n) => {
                self.say(format!("{n} newcomers reach the Hearth"));
                self.sfx.push(Sfx::Newcomers);
            }
            Event::Toll => self.sfx.push(Sfx::Toll),
            Event::Flare(a, b) => {
                self.flares.push((a, b, 0.25));
                self.sfx.push(Sfx::Flare);
            }
            Event::Discovered(what) => {
                let note = self.content.find(&what).map(|s| s.to_string()).or_else(|| {
                    what.strip_prefix("lm_").and_then(|n| self.town.map.landmarks.iter().find(|l| format!("{:?}", l.kind) == n)).map(|l| l.kind.name().to_string())
                });
                if let Some(n) = note {
                    let short: String = n.chars().take(44).collect();
                    self.say(format!("FOUND: {short}"));
                    self.sfx.push(Sfx::Found);
                }
            }
            Event::Collapsed(k) => {
                self.warn(format!("{} collapsed", k.name()));
                self.sfx.push(Sfx::Demolish);
            }
            Event::Alert(s) => self.warn(s),
            Event::GoalDone(i) => {
                let t = self.town.goal_defs.get(i).map(|g| g.0.clone()).unwrap_or_default();
                self.say(format!("GOAL: {t}"));
                self.sfx.push(Sfx::Goal);
            }
            Event::Offered(n) => {
                self.say(format!("{n} lumen given to the Throat"));
                self.sfx.push(Sfx::Offer);
            }
            Event::Starving => self.warn("The town is starving"),
            Event::Lost => {}
            Event::Won => {}
        }
    }

    // ---------- cursor, camera and tools ----------
    fn input_tools(&mut self, dt: f32, inp: &Input) {
        // Cursor movement: keys with repeat, the stick, or the mouse.
        let mut moved = false;
        let dir = (inp.held(Key::Right) as i32 - inp.held(Key::Left) as i32, inp.held(Key::Down) as i32 - inp.held(Key::Up) as i32);
        if dir != (0, 0) {
            if dir != (self.rep.0, self.rep.1) {
                self.rep = (dir.0, dir.1, 0.26);
                self.step_cursor(dir.0, dir.1);
                moved = true;
            } else {
                self.rep.2 -= dt;
                if self.rep.2 <= 0.0 {
                    self.rep.2 = 0.05;
                    self.step_cursor(dir.0, dir.1);
                    moved = true;
                }
            }
            self.mouse_mode = false;
        } else {
            self.rep = (0, 0, 0.0);
        }
        if inp.stick.length() > 0.2 {
            self.stick_acc += inp.stick * dt * 14.0;
            let (sx, sy) = (self.stick_acc.x.trunc(), self.stick_acc.y.trunc());
            if sx != 0.0 || sy != 0.0 {
                self.stick_acc -= Vec2::new(sx, sy);
                self.step_cursor(sx as i32, sy as i32);
                moved = true;
            }
            self.mouse_mode = false;
        }
        if let Some(m) = inp.mouse {
            if (m - self.last_mouse).length() > 0.5 || inp.click || inp.rclick {
                self.last_mouse = m;
                self.mouse_mode = true;
            }
            if self.mouse_mode {
                let vy = m.y - VIEW_Y as f32;
                if vy >= 0.0 && vy < VIEW_H as f32 {
                    let tx = ((m.x + self.cam.0) / T as f32).floor() as i32;
                    let tz = ((vy + self.cam.1) / T as f32).floor() as i32;
                    let c = (tx.clamp(0, W as i32 - 1), tz.clamp(0, H as i32 - 1));
                    if c != self.cursor {
                        self.cursor = c;
                        moved = true;
                    }
                }
            }
        }
        if moved {
            self.town.note_camera();
        }
        if inp.wheel != 0.0 && !self.menu().is_empty() && self.tool == Tool::Build {
            self.cycle_item(if inp.wheel > 0.0 { -1 } else { 1 });
        }
        // Build bar clicks.
        if inp.click {
            if let Some(m) = inp.mouse {
                if m.y >= (VIEW_Y + VIEW_H) as f32 {
                    let menu = self.menu();
                    for (i, r) in ui::bar_rects(self).iter().enumerate() {
                        if r.contains(m) {
                            if let Some(&k) = self.cat_menu().get(i) {
                                if let Some(pos) = menu.iter().position(|&x| x == k) {
                                    self.item = pos;
                                    self.tool = Tool::Build;
                                    self.sfx.push(Sfx::Select);
                                }
                            }
                        }
                    }
                    for (c, r) in ui::tab_rects().iter().enumerate() {
                        if r.contains(m) {
                            self.jump_cat(c);
                        }
                    }
                    return;
                }
            }
        }
        // Tools.
        if inp.pressed(Key::Alt) {
            self.tool = if self.tool == Tool::Build { Tool::Select } else { Tool::Build };
            self.sfx.push(Sfx::Select);
        }
        for k in 1..=4u8 {
            if inp.pressed(Key::Digit(k)) {
                self.jump_cat(k as usize - 1);
                self.tool = Tool::Build;
            }
        }
        match self.tool {
            Tool::Build => {
                if inp.pressed(Key::Prev) {
                    self.cycle_item(-1);
                }
                if inp.pressed(Key::Next) {
                    self.cycle_item(1);
                }
                if inp.pressed(Key::Back) || inp.rclick {
                    self.tool = Tool::Select;
                    self.sfx.push(Sfx::Select);
                }
                let in_view = inp.mouse.map_or(true, |m| !self.mouse_mode || (m.y >= VIEW_Y as f32 && m.y < (VIEW_Y + VIEW_H) as f32));
                if (inp.pressed(Key::Enter) || inp.click) && in_view {
                    self.try_place();
                }
            }
            Tool::Select => {
                if inp.pressed(Key::Act) || (inp.click && self.mouse_mode) {
                    self.context_action();
                }
                if inp.pressed(Key::Demolish) || inp.pressed(Key::Prev) {
                    self.demolish();
                }
                if inp.pressed(Key::Fuel) || inp.pressed(Key::Next) {
                    self.fuel_switch();
                }
                if inp.rclick {
                    self.demolish();
                }
            }
        }
        if inp.pressed(Key::Offer) {
            self.offer();
        }
        if inp.pressed(Key::Call) {
            self.call_dim();
        }
    }

    fn step_cursor(&mut self, dx: i32, dz: i32) {
        self.cursor.0 = (self.cursor.0 + dx).clamp(0, W as i32 - 1);
        self.cursor.1 = (self.cursor.1 + dz).clamp(0, H as i32 - 1);
        self.sfx.push(Sfx::Move);
    }

    /// Items of the category the current selection is in.
    pub fn cat_menu(&self) -> Vec<Kind> {
        let all = self.menu();
        let Some(&cur) = all.get(self.item.min(all.len().saturating_sub(1))) else { return Vec::new() };
        let cat = def(cur).cat;
        all.into_iter().filter(|&k| def(k).cat == cat).collect()
    }

    pub fn jump_cat(&mut self, c: usize) {
        let cat = CATS[c.min(3)].0;
        if let Some(i) = self.menu().iter().position(|&k| def(k).cat == cat) {
            self.item = i;
            self.sfx.push(Sfx::Select);
        }
    }

    fn cycle_item(&mut self, d: i32) {
        let n = self.menu().len() as i32;
        if n > 0 {
            self.item = (self.item as i32 + d).rem_euclid(n) as usize;
            self.sfx.push(Sfx::Select);
        }
    }

    pub fn footprint_origin(&self, kind: Kind) -> (i32, i32) {
        let d = def(kind);
        (self.cursor.0 - (d.w - 1) / 2, self.cursor.1 - (d.h - 1) / 2)
    }

    fn try_place(&mut self) {
        let Some(kind) = self.selected_kind() else { return };
        let (tx, tz) = self.footprint_origin(kind);
        match self.town.place(kind, tx, tz) {
            Ok(_) => {
                self.sfx.push(Sfx::Place);
                self.last_deny = None;
            }
            Err(d) => {
                self.last_deny = Some(d);
                self.warn(d.text());
                self.sfx.push(Sfx::Deny);
            }
        }
    }

    pub fn cursor_building(&self) -> Option<u32> {
        self.town.building_at(self.cursor.0, self.cursor.1).map(|b| b.id)
    }

    fn context_action(&mut self) {
        let Some(id) = self.cursor_building() else { return };
        let Some(b) = self.town.building(id) else { return };
        let (kind, lit, built, jobs) = (b.kind, b.lit, b.built(), def(b.kind).jobs);
        if kind.is_lantern() && built && !lit {
            if self.town.relight_by_hand(id) {
                self.sfx.push(Sfx::Light);
            } else {
                self.sfx.push(Sfx::Deny);
            }
        } else if jobs > 0 && built {
            self.town.cycle_prio(id);
            let p = self.town.building(id).map_or(0, |b| b.prio);
            let name = ["OFF", "LOW", "NORMAL", "FIRST"][p as usize % 4];
            self.say(format!("{}: {}", kind.name(), name));
            self.sfx.push(Sfx::Select);
        }
    }

    fn fuel_switch(&mut self) {
        let Some(id) = self.cursor_building() else { return };
        if self.town.building(id).map_or(false, |b| b.kind == Kind::Lantern) {
            self.town.toggle_fuel(id);
            let f = self.town.building(id).map_or(Res::Tallow, |b| b.fuel_kind);
            self.say(format!("Lantern now burns {}", f.name().to_lowercase()));
            self.sfx.push(Sfx::Select);
        }
    }

    fn demolish(&mut self) {
        let Some(id) = self.cursor_building() else { return };
        let Some(b) = self.town.building(id) else { return };
        if b.kind == Kind::Hearth {
            self.warn("The Hearth stays");
            self.sfx.push(Sfx::Deny);
            return;
        }
        if let Some((Arm::Demolish(a), _)) = self.armed {
            if a == id {
                self.town.demolish(id);
                self.armed = None;
                return;
            }
        }
        let n = b.kind.name();
        self.armed = Some((Arm::Demolish(id), 3.0));
        self.warn(format!("Press again to take down the {n}"));
    }

    fn call_dim(&mut self) {
        if self.town.phase != Phase::Dusk || self.town.clock_held {
            return;
        }
        if matches!(self.armed, Some((Arm::Call, _))) {
            self.town.call_the_dim();
            self.armed = None;
        } else {
            self.armed = Some((Arm::Call, 3.0));
            self.warn("Press again to call the Dim now");
        }
    }

    fn offer(&mut self) {
        let (tx, tz) = self.town.map.throat;
        let near = (self.cursor.0 as f32 - tx as f32).hypot(self.cursor.1 as f32 - tz as f32) < 5.0;
        if !near {
            self.say("Stand at the Throat to give lumen back");
            return;
        }
        if self.town.offer(6.0) {
            self.flash = 0.4;
        } else {
            self.warn("Not enough lumen to give (6)");
            self.sfx.push(Sfx::Deny);
        }
    }

    fn update_cam(&mut self, dt: f32, inp: &Input) {
        let c = (self.cursor.0 as f32 * T as f32 + 4.0, self.cursor.1 as f32 * T as f32 + 4.0);
        let m = 56.0;
        if !self.mouse_mode {
            let (mut tx, mut ty) = self.cam;
            if c.0 < tx + m {
                tx = c.0 - m;
            }
            if c.0 > tx + VIEW_W as f32 - m {
                tx = c.0 - VIEW_W as f32 + m;
            }
            if c.1 < ty + m {
                ty = c.1 - m;
            }
            if c.1 > ty + VIEW_H as f32 - m {
                ty = c.1 - VIEW_H as f32 + m;
            }
            let k = (dt * 10.0).min(1.0);
            self.cam.0 += (tx - self.cam.0) * k;
            self.cam.1 += (ty - self.cam.1) * k;
        } else if self.settings.edge_pan {
            if let Some(mp) = inp.mouse {
                let sp = 150.0 * dt;
                let vy = mp.y - VIEW_Y as f32;
                if vy >= 0.0 && vy < VIEW_H as f32 {
                    if mp.x < 6.0 {
                        self.cam.0 -= sp;
                    }
                    if mp.x > VIEW_W as f32 - 6.0 {
                        self.cam.0 += sp;
                    }
                    if vy < 6.0 {
                        self.cam.1 -= sp;
                    }
                    if vy > VIEW_H as f32 - 6.0 {
                        self.cam.1 += sp;
                    }
                    self.town.note_camera();
                }
            }
        }
        self.clamp_cam();
    }

    /// Screenshot and test helper: put the cursor on a tile and snap the camera to it.
    pub fn focus(&mut self, tx: i32, tz: i32) {
        self.cursor = (tx, tz);
        self.center_cam();
    }
}
