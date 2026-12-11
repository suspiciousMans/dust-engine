//! Game state: screens, the hub, dialogue, results, saves.

use std::collections::VecDeque;
use std::sync::Arc;

use dust_engine::dialogue::{DialogueEvent, Runner, VoterInput};
use dust_engine::save::{SaveSlots, SlotInfo};

use crate::audio::{self, Event};
use crate::bench::Bench;
use crate::circuit::{BH, BW};
use crate::hist;
use crate::levels::{COUNT, DEFS};
use crate::save::{self, Best, SBoard, Save};
use crate::settings::{data_dir, Settings};
use crate::story::Story;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Title,
    Slots { new: bool },
    Settings,
    Controls,
    Hub,
    Dialogue,
    Bench,
    Result,
    Journal,
    Pause,
    Ending,
    Credits,
}

#[derive(Clone, Copy, Debug, Default)]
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
    pub tab_l: bool,
    pub tab_r: bool,
}

/// Bench input for one frame.
#[derive(Clone, Debug, Default)]
pub struct Bin {
    /// Mouse position in canvas pixels, if it moved this frame or is over the window.
    pub mouse: Option<(i32, i32)>,
    pub mouse_moved: bool,
    pub click: bool,
    pub click_held: bool,
    pub rclick_held: bool,
    pub mclick: bool,
    pub wheel: i32,
    pub step: (i32, i32),
    pub place: bool,
    pub place_held: bool,
    pub erase: bool,
    pub erase_held: bool,
    pub rotate: bool,
    pub next: bool,
    pub prev: bool,
    pub pick: bool,
    pub digit: Option<usize>,
    pub run: bool,
    pub hear: bool,
    pub target: bool,
    pub undo: bool,
    pub redo: bool,
    pub scrub: i32,
    pub clear: bool,
    pub shift: (i32, i32),
    pub keys: [bool; 3],
    pub speed: bool,
    pub pause: bool,
    pub journal: bool,
    pub stop: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub menu: Menu,
    pub bin: Bin,
    pub pad: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HubPos {
    Level(usize),
    Bar(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JournalTab {
    Notebook,
    Roster,
    Ledger,
}

#[derive(Clone, Debug)]
pub struct ResultData {
    pub level: usize,
    pub you: Best,
    pub par: (u32, u32, u32),
    pub hists: Vec<hist::Histogram>,
    pub new_best: [bool; 3],
    pub first: bool,
}

pub const TITLE_ITEMS: [&str; 5] = ["CONTINUE", "NEW GAME", "SETTINGS", "CONTROLS", "QUIT"];
pub const PAUSE_ITEMS: [&str; 5] = ["RESUME", "STOP LIST", "SETTINGS", "CONTROLS", "TITLE"];
pub const SETTINGS_ITEMS: [&str; 6] = ["VOLUME", "MUSIC", "REPLAY SPEED", "SCREEN GLOW", "GRID", "BACK"];

pub struct Game {
    pub story: Arc<Story>,
    pub settings: Settings,
    pub screen: Screen,
    pub back_to: Screen,
    pub pause_src: Screen,
    pub save: Save,
    pub slot: u32,
    pub store: SaveSlots,
    pub slots: Vec<SlotInfo>,
    pub persist: bool,
    pub cur: usize,
    pub hub: HubPos,
    pub bench: Option<Bench>,
    pub dlg: Option<Runner>,
    pub dlg_after: Vec<String>,
    pub queue: VecDeque<String>,
    pub result: Option<ResultData>,
    pub tab: JournalTab,
    pub page: usize,
    pub ending: Option<usize>,
    pub ending_page: usize,
    pub credits_t: f32,
    pub t: f32,
    pub quit: bool,
    pub events: Vec<Event>,
    pub sounds: Vec<Vec<f32>>,
    pub toast: String,
    pub toast_t: f32,
    pub dlg_t: f32,
    pub last_blip: usize,
}

impl Game {
    pub fn new(story: Arc<Story>, persist: bool) -> Self {
        let store = save::store();
        let slots = if persist { store.list() } else { Vec::new() };
        let settings = if persist { Settings::load(&data_dir().join("settings.ron")) } else { Settings::default() };
        Self {
            story,
            settings,
            screen: Screen::Title,
            back_to: Screen::Title,
            pause_src: Screen::Hub,
            save: Save::default(),
            slot: 1,
            store,
            slots,
            persist,
            cur: 0,
            hub: HubPos::Level(0),
            bench: None,
            dlg: None,
            dlg_after: Vec::new(),
            queue: VecDeque::new(),
            result: None,
            tab: JournalTab::Notebook,
            page: 0,
            ending: None,
            ending_page: 0,
            credits_t: 0.0,
            t: 0.0,
            quit: false,
            events: Vec::new(),
            sounds: Vec::new(),
            toast: String::new(),
            toast_t: 0.0,
            dlg_t: 0.0,
            last_blip: 0,
        }
    }

    pub fn ev(&mut self, e: Event) {
        self.events.push(e);
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.toast = s.into();
        self.toast_t = 2.5;
    }

    /// Which stop the music should follow.
    pub fn music_stop(&self) -> usize {
        match (self.screen, self.bench.as_ref().and_then(|b| b.level)) {
            (Screen::Bench, Some(l)) => DEFS[l].stop,
            _ => (0..5).rev().find(|s| *s == 0 || self.save.stop_done(*s - 1)).unwrap_or(0),
        }
    }

    pub fn quiet(&self) -> bool {
        matches!(self.screen, Screen::Pause | Screen::Title | Screen::Settings | Screen::Controls)
    }

    pub fn write_settings(&self) {
        if self.persist {
            let _ = self.settings.save(&data_dir().join("settings.ron"));
        }
    }

    pub fn write_save(&mut self) {
        if !self.persist || !self.save.started {
            return;
        }
        if let Some(b) = self.bench.as_ref() {
            match b.level {
                Some(l) => self.save.boards[l] = SBoard::from_board(&b.board),
                None => self.save.sandbox = SBoard::from_board(&b.board),
            }
        }
        let label = format!("{}/{} SETTLED", self.save.solved_count(), COUNT);
        let _ = self.store.save(self.slot, &label, &self.save);
        self.slots = self.store.list();
    }

    // ------------------------------------------------------------ flow

    pub fn new_game(&mut self, slot: u32) {
        self.slot = slot;
        self.save = Save { started: true, ..Default::default() };
        self.hub = HubPos::Level(0);
        self.queue.clear();
        self.queue.push_back("start".into());
        self.write_save();
        self.next_scene();
    }

    pub fn load_game(&mut self, slot: u32) {
        if let Some(s) = save::load(&self.store, slot) {
            self.slot = slot;
            self.save = s;
            self.save.started = true;
            let l = self.save.cursor.min(COUNT - 1).min(self.save.unlocked() - 1);
            self.hub = HubPos::Level(l);
            self.screen = Screen::Hub;
            self.ev(Event::Confirm);
        }
    }

    /// Plays the next queued scene, or returns to the stop list.
    pub fn next_scene(&mut self) {
        while let Some(when) = self.queue.pop_front() {
            let seen = self.save.seen.clone();
            if let Some(idx) = self.story.dlg.find_scene(&when, &self.save.flags, &seen, |_| true) {
                self.dlg = Some(Runner::start(idx));
                self.dlg_t = 0.0;
                self.last_blip = 0;
                self.screen = Screen::Dialogue;
                return;
            }
        }
        self.after_scenes();
    }

    fn after_scenes(&mut self) {
        self.dlg = None;
        if self.save.flags.get("__final") > 0 && self.save.ending.is_none() {
            self.begin_ending();
            return;
        }
        if let Some(b) = self.bench.as_ref() {
            if let Some(l) = b.level {
                if self.save.solved[l].is_none() {
                    self.screen = Screen::Bench;
                    return;
                }
            }
        }
        self.screen = Screen::Hub;
    }

    pub fn begin_ending(&mut self) {
        let flags = self.save.flags.clone();
        let idx = self.story.dlg.pick_ending(&flags);
        self.ending = idx;
        self.ending_page = 0;
        self.dlg_t = 0.0;
        if let Some(i) = idx {
            self.save.ending = Some(self.story.dlg.endings[i].id.clone());
            // The thirteenth voice joins the choir.
            let mut buf = audio::synth_chorus(12, 5.0);
            if !self.save.voice.is_empty() {
                let v = audio::render_table(&self.save.voice, 15, 196.0, 5.0);
                audio::mix(&mut buf, &v);
            }
            self.sounds.push(buf);
        }
        self.write_save();
        self.screen = Screen::Ending;
    }

    pub fn open_level(&mut self, l: usize) {
        if l >= self.save.unlocked() {
            self.ev(Event::Error);
            return;
        }
        let saved = self.save.boards.get(l).filter(|b| !b.0.is_empty()).cloned();
        self.bench = Some(Bench::new(Some(l), saved.as_ref()));
        self.save.cursor = l;
        let when = format!("b{}", l + 1);
        self.queue.clear();
        self.queue.push_back(when);
        self.ev(Event::Confirm);
        // Briefing first; the bench opens when it ends.
        self.screen = Screen::Bench;
        self.next_scene();
        if self.screen == Screen::Hub {
            self.screen = Screen::Bench;
        }
    }

    pub fn open_sandbox(&mut self) {
        let saved = if self.save.sandbox.0.is_empty() { None } else { Some(self.save.sandbox.clone()) };
        self.bench = Some(Bench::new(None, saved.as_ref()));
        self.ev(Event::Confirm);
        self.queue.clear();
        self.queue.push_back("sandbox".into());
        self.screen = Screen::Bench;
        self.next_scene();
        if self.screen == Screen::Hub {
            self.screen = Screen::Bench;
        }
    }

    fn finish_scene(&mut self, scene: usize) {
        let id = self.story.dlg.scenes[scene].id.clone();
        if !self.save.seen.contains(&id) {
            self.save.seen.push(id);
        }
        if self.story.dlg.scenes[scene].when == "final" {
            self.save.flags.set("__final", 1);
        }
        self.write_save();
        self.next_scene();
    }

    /// The circuit passed: record, open the result screen, queue the story.
    pub fn complete(&mut self, l: usize) {
        let (cycles, cost, area, voice) = {
            let b = self.bench.as_ref().unwrap();
            let r = b.run.as_ref().unwrap();
            let voice = if DEFS[l].title == "THE THIRTEENTH STALL" {
                let p = r.trace.segs.first().map(|s| s.rot).unwrap_or(0).max(1);
                let n = r.trace.out.len();
                r.trace.out[n.saturating_sub(p)..].to_vec()
            } else {
                Vec::new()
            };
            (r.score.cycles, r.score.cost, r.score.area, voice)
        };
        let you = Best { cycles, cost, area };
        let par = self.bench.as_ref().unwrap().par;
        let first = self.save.solved[l].is_none();
        let old = self.save.solved[l];
        let best = match old {
            Some(o) => Best { cycles: o.cycles.min(you.cycles), cost: o.cost.min(you.cost), area: o.area.min(you.area) },
            None => you,
        };
        let new_best = [old.map_or(true, |o| you.cycles < o.cycles), old.map_or(true, |o| you.cost < o.cost), old.map_or(true, |o| you.area < o.area)];
        self.save.solved[l] = Some(best);
        if !voice.is_empty() {
            self.save.voice = voice;
        }
        let pars = [par.0, par.1, par.2];
        let vals = [you.cycles, you.cost, you.area];
        let hists = (0..3).map(|m| hist::build(&hist::crowd(l, m, pars[m]), vals[m], 20)).collect();
        self.result = Some(ResultData { level: l, you, par, hists, new_best, first });
        self.queue.clear();
        if first {
            self.queue.push_back(format!("d{}", l + 1));
            let stop = DEFS[l].stop;
            if stop < 4 && self.save.stop_done(stop) {
                self.queue.push_back(format!("stop{}", stop + 1));
            }
            if l == COUNT - 1 {
                self.queue.push_back("final".into());
            }
        }
        self.write_save();
        self.screen = Screen::Result;
        self.ev(Event::Pass);
        if first && l + 1 < COUNT && DEFS[l + 1].stop != DEFS[l].stop {
            self.sounds.push(audio::synth_chorus(3 * (DEFS[l].stop + 1) + 1, 3.6));
        }
    }

    // ------------------------------------------------------------ update

    pub fn update(&mut self, dt: f32, f: &Frame) {
        self.t += dt;
        self.toast_t = (self.toast_t - dt).max(0.0);
        if !matches!(self.screen, Screen::Title | Screen::Slots { .. } | Screen::Settings | Screen::Controls | Screen::Credits) {
            self.save.secs += dt;
        }
        let m = f.menu;
        match self.screen {
            Screen::Title => self.update_title(&m),
            Screen::Slots { new } => self.update_slots(&m, new),
            Screen::Settings => self.update_settings(&m),
            Screen::Controls => {
                if m.back || m.confirm {
                    self.ev(Event::Back);
                    self.screen = self.back_to;
                }
            }
            Screen::Hub => self.update_hub(&m),
            Screen::Dialogue => self.update_dialogue(dt, &m),
            Screen::Bench => self.update_bench(dt, f),
            Screen::Result => self.update_result(&m),
            Screen::Journal => self.update_journal(&m),
            Screen::Pause => self.update_pause(&m),
            Screen::Ending => self.update_ending(dt, &m),
            Screen::Credits => {
                self.credits_t += dt;
                if m.back || m.confirm || self.credits_t > 40.0 {
                    self.screen = Screen::Title;
                    self.cur = 0;
                }
            }
        }
    }

    fn step(cur: usize, n: usize, m: &Menu) -> usize {
        if m.up {
            (cur + n - 1) % n
        } else if m.down {
            (cur + 1) % n
        } else {
            cur
        }
    }

    fn update_title(&mut self, m: &Menu) {
        let has = !self.slots.is_empty();
        let old = self.cur;
        loop {
            self.cur = Self::step(self.cur, TITLE_ITEMS.len(), m);
            if self.cur == 0 && !has && (m.up || m.down) {
                continue;
            }
            break;
        }
        if self.cur != old {
            self.ev(Event::Move);
        }
        if !has && self.cur == 0 && !m.up && !m.down {
            self.cur = 1;
        }
        if m.confirm {
            self.ev(Event::Confirm);
            match self.cur {
                0 => {
                    if let Some(s) = save::latest(&self.slots) {
                        self.load_game(s);
                    }
                }
                1 => {
                    self.cur = 0;
                    self.screen = Screen::Slots { new: true };
                }
                2 => {
                    self.back_to = Screen::Title;
                    self.cur = 0;
                    self.screen = Screen::Settings;
                }
                3 => {
                    self.back_to = Screen::Title;
                    self.screen = Screen::Controls;
                }
                _ => self.quit = true,
            }
        }
    }

    fn update_slots(&mut self, m: &Menu, new: bool) {
        let old = self.cur;
        self.cur = Self::step(self.cur, save::COUNT_SLOTS as usize, m);
        if self.cur != old {
            self.ev(Event::Move);
        }
        if m.back {
            self.ev(Event::Back);
            self.cur = 1;
            self.screen = Screen::Title;
        }
        let slot = self.cur as u32 + 1;
        if m.confirm {
            let exists = self.slots.iter().any(|i| i.slot == slot);
            if new {
                self.new_game(slot);
            } else if exists {
                self.load_game(slot);
            }
        }
        if m.del && !new {
            let _ = self.store.delete(slot);
            self.slots = self.store.list();
        }
    }

    fn update_settings(&mut self, m: &Menu) {
        let old = self.cur;
        self.cur = Self::step(self.cur, SETTINGS_ITEMS.len(), m);
        if self.cur != old {
            self.ev(Event::Move);
        }
        let d = m.right as i32 - m.left as i32;
        let s = &mut self.settings;
        match self.cur {
            0 if d != 0 => s.volume += d as f32 * 0.1,
            1 if d != 0 => s.music += d as f32 * 0.1,
            2 if d != 0 => s.speed = (s.speed as i32 + d).clamp(0, 3) as u8,
            3 if d != 0 || m.confirm => s.bloom = !s.bloom,
            4 if d != 0 || m.confirm => s.grid = !s.grid,
            5 if m.confirm => {
                self.leave_settings();
                return;
            }
            _ => {}
        }
        s.clamp();
        if d != 0 {
            self.ev(Event::Pick);
        }
        if m.back {
            self.leave_settings();
        }
    }

    fn leave_settings(&mut self) {
        self.write_settings();
        self.ev(Event::Back);
        self.cur = 2;
        self.screen = self.back_to;
    }

    // -------------------------------------------------------------- hub

    pub fn stop_levels(stop: usize) -> Vec<usize> {
        (0..COUNT).filter(|i| DEFS[*i].stop == stop).collect()
    }

    fn update_hub(&mut self, m: &Menu) {
        let old = self.hub;
        match self.hub {
            HubPos::Level(l) => {
                let stop = DEFS[l].stop;
                let col = Self::stop_levels(stop);
                let row = col.iter().position(|x| *x == l).unwrap_or(0);
                if m.up && row > 0 {
                    self.hub = HubPos::Level(col[row - 1]);
                } else if m.down {
                    if row + 1 < col.len() {
                        self.hub = HubPos::Level(col[row + 1]);
                    } else {
                        self.hub = HubPos::Bar(stop.min(2));
                    }
                } else if m.left || m.right {
                    let ns = if m.left { (stop + 4) % 5 } else { (stop + 1) % 5 };
                    let c2 = Self::stop_levels(ns);
                    self.hub = HubPos::Level(c2[row.min(c2.len() - 1)]);
                }
            }
            HubPos::Bar(b) => {
                if m.up {
                    let stop = b.min(4);
                    let c = Self::stop_levels(stop);
                    self.hub = HubPos::Level(*c.last().unwrap());
                } else if m.left {
                    self.hub = HubPos::Bar((b + 2) % 3);
                } else if m.right {
                    self.hub = HubPos::Bar((b + 1) % 3);
                }
            }
        }
        if self.hub != old {
            self.ev(Event::Move);
        }
        if m.journal {
            self.open_journal();
            return;
        }
        if m.back || m.start {
            self.pause_from(Screen::Hub);
            return;
        }
        if m.confirm {
            match self.hub {
                HubPos::Level(l) => self.open_level(l),
                HubPos::Bar(0) => {
                    if self.save.sandbox_open() {
                        self.open_sandbox();
                    } else {
                        self.ev(Event::Error);
                        self.say("THE FREE BENCH OPENS WHEN THE DIAPASON IS SETTLED");
                    }
                }
                HubPos::Bar(1) => self.open_journal(),
                HubPos::Bar(_) => self.pause_from(Screen::Hub),
            }
        }
    }

    pub fn open_journal(&mut self) {
        self.ev(Event::Page);
        self.page = 0;
        self.back_to = self.screen;
        self.screen = Screen::Journal;
    }

    pub fn pause_from(&mut self, from: Screen) {
        self.pause_src = from;
        self.back_to = Screen::Pause;
        self.cur = 0;
        self.screen = Screen::Pause;
        self.ev(Event::Confirm);
    }

    fn update_pause(&mut self, m: &Menu) {
        let old = self.cur;
        self.cur = Self::step(self.cur, PAUSE_ITEMS.len(), m);
        if self.cur != old {
            self.ev(Event::Move);
        }
        let from = self.pause_src;
        if m.back || m.start {
            self.screen = from;
            self.ev(Event::Back);
            return;
        }
        if m.confirm {
            self.ev(Event::Confirm);
            match self.cur {
                0 => self.screen = from,
                1 => {
                    self.write_save();
                    self.bench = None;
                    self.screen = Screen::Hub;
                }
                2 => {
                    self.back_to = Screen::Pause;
                    self.screen = Screen::Settings;
                    self.cur = 0;
                }
                3 => {
                    self.back_to = Screen::Pause;
                    self.screen = Screen::Controls;
                }
                _ => {
                    self.write_save();
                    self.bench = None;
                    self.slots = self.store.list();
                    self.cur = 0;
                    self.screen = Screen::Title;
                }
            }
        }
    }

    // --------------------------------------------------------- dialogue

    fn update_dialogue(&mut self, dt: f32, m: &Menu) {
        let Some(mut d) = self.dlg.take() else {
            self.next_scene();
            return;
        };
        let story = self.story.clone();
        let view = d.view(&story.dlg, 1);
        self.dlg_t += dt;
        let nav = m.down as i32 - m.up as i32;
        let confirm = m.confirm;
        let skip = m.skip && view.choices.is_empty();
        let (finished, evs) = d.update(dt, &story.dlg, &mut self.save.flags, &[VoterInput { confirm: confirm || skip, nav }]);
        for e in evs {
            match e {
                DialogueEvent::Blip => {
                    if self.last_blip % 3 == 0 {
                        self.ev(Event::Line);
                    }
                    self.last_blip += 1;
                }
                DialogueEvent::Choice { .. } => self.ev(Event::Choose),
                _ => {}
            }
        }
        if finished {
            let scene = d.scene();
            self.finish_scene(scene);
        } else {
            self.dlg = Some(d);
        }
    }

    // ----------------------------------------------------------- result

    fn update_result(&mut self, m: &Menu) {
        if m.confirm {
            self.ev(Event::Confirm);
            self.next_scene_after_result();
        } else if m.back {
            // Keep tuning the same board.
            self.ev(Event::Back);
            self.queue.clear();
            self.screen = Screen::Bench;
        }
    }

    fn next_scene_after_result(&mut self) {
        // Scenes first, then the hub.
        self.screen = Screen::Hub;
        let l = self.result.as_ref().map(|r| r.level).unwrap_or(0);
        self.hub = HubPos::Level((l + 1).min(COUNT - 1).min(self.save.unlocked() - 1));
        self.bench = None;
        self.next_scene();
    }

    // ---------------------------------------------------------- journal

    fn update_journal(&mut self, m: &Menu) {
        let n = self.journal_len();
        if m.tab_l || m.tab_r {
            let tabs = [JournalTab::Notebook, JournalTab::Roster, JournalTab::Ledger];
            let i = tabs.iter().position(|t| *t == self.tab).unwrap();
            self.tab = tabs[if m.tab_l { (i + 2) % 3 } else { (i + 1) % 3 }];
            self.page = 0;
            self.ev(Event::Page);
        }
        if m.left && !m.tab_l {
            self.page = (self.page + n.max(1) - 1) % n.max(1);
            self.ev(Event::Move);
        } else if m.right && !m.tab_r {
            self.page = (self.page + 1) % n.max(1);
            self.ev(Event::Move);
        }
        if m.up {
            self.page = (self.page + n.max(1) - 1) % n.max(1);
            self.ev(Event::Move);
        } else if m.down {
            self.page = (self.page + 1) % n.max(1);
            self.ev(Event::Move);
        }
        if m.back || m.journal {
            self.ev(Event::Back);
            self.screen = self.back_to;
        }
    }

    pub fn journal_len(&self) -> usize {
        match self.tab {
            JournalTab::Notebook => self.save.solved_count().max(1),
            JournalTab::Roster => 13,
            JournalTab::Ledger => COUNT,
        }
    }

    /// Roster entry `i` (0..13) is open once its stop is settled.
    pub fn roster_open(&self, i: usize) -> bool {
        match i {
            0..=11 => self.save.stop_done(i / 3),
            _ => self.save.seen.iter().any(|s| s == "stop3"),
        }
    }

    // ----------------------------------------------------------- ending

    fn update_ending(&mut self, dt: f32, m: &Menu) {
        self.dlg_t += dt;
        let n = self.ending.map(|i| self.story.dlg.endings[i].lines.len()).unwrap_or(0);
        if m.confirm {
            self.ev(Event::Page);
            if self.ending_page + 1 >= n {
                self.credits_t = 0.0;
                self.screen = Screen::Credits;
                self.write_save();
            } else {
                self.ending_page += 1;
                self.dlg_t = 0.0;
            }
        }
    }

    // ------------------------------------------------------------ bench

    fn update_bench(&mut self, dt: f32, f: &Frame) {
        let tps = self.settings.ticks_per_sec();
        let mut b = f.bin.clone();
        if b.click {
            if let Some((mx, my)) = b.mouse {
                match crate::ui::button_hit(mx, my) {
                    Some(0) => b.run = true,
                    Some(1) => b.hear = true,
                    Some(2) => b.target = true,
                    Some(3) => b.undo = true,
                    Some(4) => b.clear = true,
                    Some(5) => b.pause = true,
                    _ => {}
                }
                if crate::ui::button_hit(mx, my).is_some() {
                    b.click = false;
                    b.click_held = false;
                }
            }
        }
        let m = f.menu;
        let Some(bench) = self.bench.as_mut() else {
            self.screen = Screen::Hub;
            return;
        };
        let mut evs: Vec<Event> = Vec::new();
        let mut sounds: Vec<Vec<f32>> = Vec::new();
        let mut finished: Option<usize> = None;
        let mut to_pause = false;
        let mut to_journal = false;
        let was_playing = bench.run.as_ref().map_or(false, |r| r.playing);
        bench.advance(dt * if b.speed { 3.0 } else { 1.0 }, tps);
        let now_playing = bench.run.as_ref().map_or(false, |r| r.playing);

        if m.start || b.pause {
            to_pause = true;
        } else if m.journal || b.journal {
            to_journal = true;
        } else {
            // Mouse picks the cell and the palette.
            if let Some((mx, my)) = b.mouse {
                if b.mouse_moved || b.click || b.click_held || b.rclick_held {
                    if let Some((x, y)) = crate::ui::board_cell(mx, my) {
                        bench.cx = x;
                        bench.cy = y;
                    }
                }
            }
            if b.click {
                if let Some((mx, my)) = b.mouse {
                    if let Some(i) = crate::ui::palette_hit(mx, my, bench.avail.len()) {
                        bench.select(i);
                        evs.push(Event::Pick);
                    }
                }
            }
            if b.wheel != 0 {
                bench.cycle(-b.wheel.signum());
                evs.push(Event::Pick);
            }
            if b.next {
                bench.cycle(1);
                evs.push(Event::Pick);
            }
            if b.prev {
                bench.cycle(-1);
                evs.push(Event::Pick);
            }
            if let Some(d) = b.digit {
                if d < bench.avail.len() {
                    bench.select(d);
                    evs.push(Event::Pick);
                }
            }
            if b.rotate {
                bench.rotate();
                evs.push(Event::Rotate);
            }
            if b.pick {
                let (x, y) = (bench.cx, bench.cy);
                if bench.pick(x, y) {
                    evs.push(Event::Pick);
                }
            }
            if b.step != (0, 0) {
                bench.move_cursor(b.step.0, b.step.1);
                evs.push(Event::Move);
            }
            let mouse_on_board = b.mouse.map_or(false, |(mx, my)| crate::ui::board_cell(mx, my).is_some());
            let want_place = b.place || b.click && mouse_on_board || ((b.place_held || b.click_held && mouse_on_board) && (b.step != (0, 0) || b.mouse_moved));
            let want_erase = b.erase || b.mclick || ((b.erase_held || b.rclick_held && mouse_on_board) && (b.step != (0, 0) || b.mouse_moved));
            let (cx, cy) = (bench.cx, bench.cy);
            if want_erase && !want_place {
                if bench.erase(cx, cy) {
                    evs.push(Event::Erase);
                }
            } else if want_place {
                if bench.place(cx, cy) {
                    evs.push(Event::Place);
                }
            }
            if b.undo && bench.undo() {
                evs.push(Event::Rotate);
            }
            if b.redo && bench.redo() {
                evs.push(Event::Rotate);
            }
            if b.clear {
                bench.clear();
                evs.push(Event::Erase);
            }
            if b.shift != (0, 0) && bench.shift(b.shift.0, b.shift.1) {
                evs.push(Event::Move);
            }
            for (i, k) in b.keys.iter().enumerate() {
                if *k && bench.level.is_none() && i < 2 {
                    bench.keys ^= 1 << i;
                    evs.push(Event::Pick);
                    if bench.run.is_some() {
                        bench.start_run();
                    }
                }
            }
            if b.stop {
                bench.stop_run();
            }
            if b.scrub != 0 {
                if let Some(r) = bench.run.as_ref() {
                    let t = (r.tick as i32 + b.scrub).clamp(0, r.total as i32) as usize;
                    bench.seek(t);
                }
            }
            let mut do_run = b.run;
            if do_run {
                if bench.start_run() {
                    evs.push(Event::RunStart);
                    let r = bench.run.as_ref().unwrap();
                    let buf = if bench.level.is_some() { audio::listen_buffer(&bench.spec, &r.trace) } else { sandbox_buffer(&bench.spec, &r.trace) };
                    sounds.push(buf);
                } else {
                    evs.push(Event::Error);
                }
                do_run = false;
            }
            let _ = do_run;
            if b.hear {
                if let Some(r) = bench.run.as_ref() {
                    let buf = if bench.level.is_some() { audio::listen_buffer(&bench.spec, &r.trace) } else { sandbox_buffer(&bench.spec, &r.trace) };
                    sounds.push(buf);
                } else {
                    bench.say("RUN THE CIRCUIT FIRST");
                    evs.push(Event::Error);
                }
            }
            if b.target {
                if bench.level.is_some() {
                    let buf = audio::target_buffer(&bench.spec);
                    if buf.is_empty() {
                        bench.say("THIS VOICE IS YOURS TO COMPOSE");
                    } else {
                        sounds.push(buf);
                    }
                } else {
                    bench.say("THE FREE BENCH HAS NO TARGET");
                }
            }
            if was_playing && !now_playing {
                if let (Some(l), Some(r)) = (bench.level, bench.run.as_ref()) {
                    if r.score.pass {
                        finished = Some(l);
                    } else {
                        evs.push(Event::Fail);
                        let note = r.score.note.clone();
                        bench.say(note);
                    }
                }
            }
        }
        self.events.extend(evs);
        self.sounds.extend(sounds);
        if let Some(l) = finished {
            self.complete(l);
        } else if to_pause {
            self.pause_from(Screen::Bench);
        } else if to_journal {
            self.open_journal();
        }
        let _ = (BW, BH);
    }
}

/// Listens to a sandbox run: finds the shortest period in the tail and
/// loops it.
pub fn sandbox_buffer(spec: &crate::spec::Spec, tr: &crate::spec::Trace) -> Vec<f32> {
    let out = &tr.out;
    let tail = &out[out.len().saturating_sub(256)..];
    let mut period = 64.min(tail.len().max(1));
    for p in 1..=128usize.min(tail.len() / 2) {
        if (p..tail.len()).all(|j| tail[j] == tail[j - p]) {
            period = p;
            break;
        }
    }
    let window = &tail[tail.len().saturating_sub(period)..];
    let hz = (spec.hz * 64.0 / period.max(1) as f32 / 4.0).clamp(55.0, 440.0);
    audio::render_table(window, spec.max_value(), hz, 2.4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_list_matches_defs() {
        assert_eq!(crate::levels::DEFS.len(), COUNT);
        let mut n = 0;
        for s in 0..5 {
            n += Game::stop_levels(s).len();
        }
        assert_eq!(n, COUNT);
    }
}
