//! The game proper, windowless: screens, the school's progress, the running task, the profile and
//! its saves. Tests drive it with `Input`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use dust_engine::dialogue::{DialogueEvent, Flags, Runner, VoterInput};
use dust_engine::save::{SaveSlots, SlotInfo};
use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::audio::Sfx;
use crate::cards::{Rng, System, SYSTEMS};
use crate::drills::{Count, CountMode, Floor, Flash, Outcome, RampQuiz, Strat, TcQuiz};
use crate::input::{Input, Key};
use crate::settings::Settings;
use crate::slots;
use crate::story::Content;
use crate::table::{Bacc, BaccCfg, Table, TableCfg};
use crate::tasks::{self, Kind, Room, Task};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub best: f32,
    pub stars: u8,
    pub runs: u32,
    pub best_profit: i32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub done: BTreeMap<String, Record>,
    pub flags: Flags,
    pub seen: Vec<String>,
    pub started: bool,
    pub ending: Option<String>,
    pub seed: u64,
    /// Lifetime tallies, for the ledger.
    pub cards_seen: u64,
    pub total_runs: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    Hub,
    Room(usize),
    /// A room's lesson, then the room.
    Lesson(usize),
    Ending,
    Title,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Screen {
    Title { cursor: usize },
    Slots { cursor: usize },
    Settings { cursor: usize, from_pause: bool },
    Controls { from_pause: bool },
    Hub { cursor: usize },
    Room { room: usize, cursor: usize },
    Lesson { room: usize, page: usize },
    Practice { cursor: usize },
    Dialogue,
    Task,
    Result,
    Journal { cursor: usize },
    Pause { cursor: usize },
    Ending { page: usize },
    Credits { t: f32 },
}

#[derive(Clone, Debug)]
pub enum Activity {
    Flash(Flash),
    Count(Count),
    Tc(TcQuiz),
    Strat(Strat),
    Ramp(RampQuiz),
    Floor(Floor),
    Table(Box<Table>),
    Bacc(Box<Bacc>),
}

#[derive(Clone, Debug)]
pub struct ResultInfo {
    pub task: usize,
    pub outcome: Outcome,
    pub stars: u8,
    pub passed: bool,
    pub new_best: bool,
    pub practice: bool,
}

/// The practice bench: any drill, any system, as long as you like.
#[derive(Clone, Debug, PartialEq)]
pub struct Practice {
    pub drill: usize,
    pub sys: usize,
    pub len: usize,
    pub speed: usize,
}

pub const PRACTICE_DRILLS: [&str; 6] = ["FLASH THE TAGS", "RUNNING COUNT", "DECK ZERO", "BASIC STRATEGY", "INDEX PLAYS", "BET THE RAMP"];
pub const PRACTICE_LENS: [usize; 4] = [20, 40, 52, 104];
pub const PRACTICE_SPEEDS: [f32; 4] = [1.0, 1.6, 2.4, 3.4];

impl Default for Practice {
    fn default() -> Self {
        Self { drill: 0, sys: 0, len: 1, speed: 1 }
    }
}

pub struct Game {
    pub content: Content,
    pub settings: Settings,
    pub settings_path: Option<PathBuf>,
    pub profile: Profile,
    pub store: Option<SaveSlots>,
    pub slot: u32,
    pub screen: Screen,
    pub rooms: Vec<Room>,
    pub tasks: Vec<Task>,
    pub act: Option<(usize, Activity)>,
    pub result: Option<ResultInfo>,
    pub runner: Option<Runner>,
    pub after: Next,
    pub queue: Vec<usize>,
    pub sfx: Vec<Sfx>,
    pub quit: bool,
    pub time: f32,
    pub banner: Option<(String, f32)>,
    pub slot_list: Vec<SlotInfo>,
    pub last_mouse: Vec2,
    pub pause_from_task: bool,
    pub shot_mode: bool,
    pub practice: Practice,
    last_scene: Option<String>,
}

impl Game {
    pub fn new(content: Content, settings: Settings, store: Option<SaveSlots>) -> Self {
        let slot_list = store.as_ref().map(|s| s.list()).unwrap_or_default();
        Self {
            content,
            settings,
            settings_path: None,
            profile: Profile::default(),
            store,
            slot: 1,
            screen: Screen::Title { cursor: 0 },
            rooms: tasks::rooms(),
            tasks: tasks::tasks(),
            act: None,
            result: None,
            runner: None,
            after: Next::Hub,
            queue: vec![],
            sfx: vec![],
            quit: false,
            time: 0.0,
            banner: None,
            slot_list,
            last_mouse: Vec2::ZERO,
            pause_from_task: false,
            shot_mode: false,
            practice: Practice::default(),
            last_scene: None,
        }
    }

    // ---- the school ------------------------------------------------------------------------------

    pub fn task_index(&self, id: &str) -> Option<usize> {
        self.tasks.iter().position(|t| t.id == id)
    }

    pub fn room_tasks(&self, room: usize) -> Vec<usize> {
        (0..self.tasks.len()).filter(|&i| self.tasks[i].room == room).collect()
    }

    pub fn passed(&self, id: &str) -> bool {
        self.profile.done.get(id).is_some_and(|r| r.stars > 0)
    }

    pub fn stars_of(&self, id: &str) -> u8 {
        self.profile.done.get(id).map_or(0, |r| r.stars)
    }

    pub fn room_cleared(&self, room: usize) -> bool {
        self.tasks.iter().filter(|t| t.room == room && !t.optional).all(|t| self.passed(t.id))
    }

    pub fn room_unlocked(&self, room: usize) -> bool {
        room == 0 || self.room_cleared(room - 1)
    }

    pub fn all_cleared(&self) -> bool {
        (0..self.rooms.len()).all(|r| self.room_cleared(r))
    }

    pub fn stars_total(&self) -> (u32, u32) {
        let got: u32 = self.tasks.iter().map(|t| self.stars_of(t.id) as u32).sum();
        (got, self.tasks.len() as u32 * 3)
    }

    pub fn room_stars(&self, room: usize) -> (u32, u32) {
        let ts = self.room_tasks(room);
        (ts.iter().map(|&i| self.stars_of(self.tasks[i].id) as u32).sum(), ts.len() as u32 * 3)
    }

    /// The first room not yet cleared: where the player should go next.
    pub fn frontier(&self) -> usize {
        (0..self.rooms.len()).find(|&r| !self.room_cleared(r)).unwrap_or(self.rooms.len() - 1)
    }

    // ---- profile and slots -------------------------------------------------------------------------

    pub fn new_game(&mut self) {
        self.profile = Profile { started: true, seed: 0x7A11_u64 ^ (self.time * 1000.0) as u64, ..Default::default() };
        self.slot = slots::slot_for_new_game(&self.slot_list);
        self.act = None;
        self.result = None;
        self.sfx.push(Sfx::Boot);
        if let Some(i) = self.scene_for("intro") {
            self.start_scene(i, Next::Hub);
        } else {
            self.screen = Screen::Hub { cursor: 0 };
        }
    }

    pub fn save(&mut self) {
        let total = self.tasks.len();
        if let Some(st) = &self.store {
            let _ = slots::save(st, self.slot, &self.profile, total);
            let _ = slots::save(st, slots::AUTO, &self.profile, total);
            self.slot_list = st.list();
        }
    }

    pub fn load_slot(&mut self, slot: u32) -> bool {
        let Some(st) = &self.store else { return false };
        match slots::load(st, slot) {
            Ok(p) => {
                self.profile = p;
                self.slot = if slot == slots::AUTO { slots::slot_for_new_game(&self.slot_list) } else { slot };
                self.act = None;
                self.screen = Screen::Hub { cursor: self.frontier() };
                self.sfx.push(Sfx::Confirm);
                true
            }
            Err(_) => {
                self.sfx.push(Sfx::Deny);
                false
            }
        }
    }

    pub fn save_settings(&self) {
        if let Some(p) = &self.settings_path {
            let _ = self.settings.save(p);
        }
    }

    // ---- scenes ---------------------------------------------------------------------------------------

    pub fn start_scene(&mut self, scene: usize, next: Next) {
        self.runner = Some(Runner::start(scene));
        self.after = next;
        self.screen = Screen::Dialogue;
    }

    fn scene_for(&self, when: &str) -> Option<usize> {
        self.content.story.find_scene(when, &self.profile.flags, &self.profile.seen, |_| true)
    }

    fn finish_scene(&mut self, scene: usize) {
        let id = self.content.story.scenes[scene].id.clone();
        if !self.profile.seen.contains(&id) {
            self.profile.seen.push(id.clone());
        }
        self.last_scene = Some(id.clone());
        if id == "finale_choice" {
            self.after = Next::Ending;
        }
        self.save();
    }

    fn dialogue(&mut self, dt: f32, inp: &Input) {
        let confirm = inp.confirm() || inp.pressed(Key::Act);
        let nav = if inp.pressed(Key::Up) || inp.pressed(Key::Left) { -1 } else if inp.pressed(Key::Down) || inp.pressed(Key::Right) { 1 } else { 0 };
        let vi = VoterInput { confirm, nav };
        let Some(mut r) = self.runner.take() else {
            self.leave_dialogue();
            return;
        };
        let (done, evs) = r.update(dt, &self.content.story, &mut self.profile.flags, &[vi]);
        let mut ended = None;
        for e in evs {
            match e {
                DialogueEvent::Blip => self.sfx.push(Sfx::Blip),
                DialogueEvent::Choice { .. } => self.sfx.push(Sfx::Confirm),
                DialogueEvent::SceneEnd { scene } => ended = Some(scene),
                _ => {}
            }
        }
        if let Some(s) = ended {
            self.finish_scene(s);
        }
        if done {
            self.leave_dialogue();
        } else {
            self.runner = Some(r);
        }
    }

    fn leave_dialogue(&mut self) {
        self.runner = None;
        // Some scenes run straight on from another.
        if let Some(prev) = self.last_scene.take() {
            if let Some(i) = self.scene_for(&format!("then:{prev}")) {
                let next = std::mem::replace(&mut self.after, Next::Hub);
                return self.start_scene(i, next);
            }
        }
        if !self.queue.is_empty() {
            let i = self.queue.remove(0);
            let next = std::mem::replace(&mut self.after, Next::Hub);
            return self.start_scene(i, next);
        }
        match std::mem::replace(&mut self.after, Next::Hub) {
            Next::Hub => self.screen = Screen::Hub { cursor: self.frontier() },
            Next::Room(r) => self.screen = Screen::Room { room: r, cursor: self.first_open(r) },
            Next::Lesson(r) => {
                if self.content.lesson(r).is_some() {
                    self.screen = Screen::Lesson { room: r, page: 0 };
                } else {
                    self.screen = Screen::Room { room: r, cursor: self.first_open(r) };
                }
            }
            Next::Ending => self.start_ending(),
            Next::Title => self.screen = Screen::Title { cursor: 0 },
        }
    }

    fn first_open(&self, room: usize) -> usize {
        let ts = self.room_tasks(room);
        ts.iter().position(|&i| !self.passed(self.tasks[i].id)).unwrap_or(0)
    }

    fn start_ending(&mut self) {
        let every_two = self.tasks.iter().all(|t| self.stars_of(t.id) >= 2);
        let notes = self.content.notes.iter().filter(|n| self.note_open(n)).count();
        if every_two && notes + 2 >= self.content.notes.len() {
            self.profile.flags.set("complete", 1);
        }
        let idx = self.content.story.pick_ending(&self.profile.flags);
        self.profile.ending = idx.map(|i| self.content.story.endings[i].id.clone());
        self.sfx.push(Sfx::Ending);
        self.save();
        self.screen = Screen::Ending { page: 0 };
    }

    pub fn note_open(&self, n: &crate::story::Note) -> bool {
        self.profile.seen.contains(&n.id) || self.passed(&n.id)
    }

    // ---- update ---------------------------------------------------------------------------------------

    pub fn update(&mut self, dt: f32, inp: &Input) {
        self.time += dt;
        if let Some(b) = &mut self.banner {
            b.1 -= dt;
        }
        if self.banner.as_ref().is_some_and(|b| b.1 <= 0.0) {
            self.banner = None;
        }
        if let Some(m) = inp.mouse {
            self.last_mouse = m;
        }
        let mut inp = inp.clone();
        if matches!(self.screen, Screen::Task) && inp.click {
            if let Some(k) = crate::ui::task_click(self, inp.mouse) {
                inp.pressed.push(k);
            }
            inp.click = false;
        }
        let inp = &inp;
        match self.screen.clone() {
            Screen::Title { cursor } => self.title(cursor, inp),
            Screen::Slots { cursor } => self.slots_screen(cursor, inp),
            Screen::Settings { cursor, from_pause } => self.settings_screen(cursor, from_pause, inp),
            Screen::Controls { from_pause } => {
                if inp.back() || inp.confirm() {
                    self.screen = if from_pause { Screen::Pause { cursor: 1 } } else { Screen::Title { cursor: self.title_items().len() - 2 } };
                    self.sfx.push(Sfx::Page);
                }
            }
            Screen::Hub { cursor } => self.hub(cursor, inp),
            Screen::Room { room, cursor } => self.room(room, cursor, inp),
            Screen::Lesson { room, page } => self.lesson(room, page, inp),
            Screen::Practice { cursor } => self.practice_screen(cursor, inp),
            Screen::Dialogue => self.dialogue(dt, inp),
            Screen::Task => self.task_update(dt, inp),
            Screen::Result => self.result_screen(inp),
            Screen::Journal { cursor } => self.journal(cursor, inp),
            Screen::Pause { cursor } => self.pause(cursor, inp),
            Screen::Ending { page } => self.ending(page, inp),
            Screen::Credits { t } => {
                self.screen = Screen::Credits { t: t + dt };
                if inp.back() || (inp.confirm() && t > 1.0) || t > 45.0 {
                    self.screen = Screen::Title { cursor: 0 };
                    self.slot_list = self.store.as_ref().map(|s| s.list()).unwrap_or_default();
                }
            }
        }
    }

    pub fn nav(&self, inp: &Input) -> i32 {
        if inp.pressed(Key::Up) {
            -1
        } else if inp.pressed(Key::Down) {
            1
        } else {
            0
        }
    }

    fn move_cursor(&mut self, cursor: usize, n: usize, inp: &Input) -> usize {
        let d = self.nav(inp);
        let mut c = cursor;
        if d != 0 && n > 0 {
            c = (cursor as i32 + d).rem_euclid(n as i32) as usize;
            self.sfx.push(Sfx::Move);
        }
        c
    }

    pub fn title_items(&self) -> Vec<&'static str> {
        let mut v = vec![];
        if !self.slot_list.is_empty() {
            v.push("CONTINUE");
        }
        v.push("NEW GAME");
        if self.slot_list.len() > 1 {
            v.push("LOAD");
        }
        v.push("PRACTICE");
        v.push("SETTINGS");
        v.push("CONTROLS");
        v.push("QUIT");
        v
    }

    fn title(&mut self, cursor: usize, inp: &Input) {
        let items = self.title_items();
        let c = self.move_cursor(cursor, items.len(), inp);
        self.screen = Screen::Title { cursor: c };
        let mut pick = inp.pressed(Key::Enter).then_some(c);
        if let Some(m) = inp.mouse {
            for i in 0..items.len() {
                if crate::ui::title_rect(i).contains(m) && inp.click {
                    pick = Some(i);
                }
            }
        }
        let Some(p) = pick else { return };
        match items[p] {
            "CONTINUE" => {
                let l = slots::latest(&self.slot_list).unwrap_or(1);
                if !self.load_slot(l) {
                    self.new_game();
                }
            }
            "NEW GAME" => self.new_game(),
            "LOAD" => self.screen = Screen::Slots { cursor: 0 },
            "PRACTICE" => self.screen = Screen::Practice { cursor: 0 },
            "SETTINGS" => self.screen = Screen::Settings { cursor: 0, from_pause: false },
            "CONTROLS" => self.screen = Screen::Controls { from_pause: false },
            _ => self.quit = true,
        }
        self.sfx.push(Sfx::Select);
    }

    fn slots_screen(&mut self, cursor: usize, inp: &Input) {
        let n = self.slot_list.len().max(1);
        let c = self.move_cursor(cursor, n, inp);
        self.screen = Screen::Slots { cursor: c };
        if inp.back() {
            self.screen = Screen::Title { cursor: 0 };
            return;
        }
        let mut pick = inp.pressed(Key::Enter).then_some(c);
        if let Some(m) = inp.mouse {
            for i in 0..self.slot_list.len() {
                if crate::ui::slot_rect(i).contains(m) && inp.click {
                    pick = Some(i);
                }
            }
        }
        if let Some(i) = pick {
            if let Some(info) = self.slot_list.get(i).cloned() {
                self.load_slot(info.slot);
            }
        }
    }

    pub fn settings_items(&self) -> Vec<(&'static str, String)> {
        let s = &self.settings;
        let on = |b: bool| if b { "ON" } else { "OFF" }.to_string();
        vec![
            ("VOLUME", format!("{}%", (s.volume * 100.0).round() as i32)),
            ("CRT GLASS", on(s.crt)),
            ("BLOOM", on(s.bloom)),
            ("DRILL PACE", crate::settings::SPEED_NAMES[s.speed as usize].to_string()),
            ("COACH HINTS", on(s.tips)),
            ("BACK", String::new()),
        ]
    }

    fn settings_screen(&mut self, cursor: usize, from_pause: bool, inp: &Input) {
        let n = self.settings_items().len();
        let c = self.move_cursor(cursor, n, inp);
        self.screen = Screen::Settings { cursor: c, from_pause };
        let dir = if inp.pressed(Key::Left) { -1 } else if inp.pressed(Key::Right) || inp.pressed(Key::Enter) || inp.click { 1 } else { 0 };
        if dir != 0 {
            let s = &mut self.settings;
            match c {
                0 => s.volume = (s.volume + 0.1 * dir as f32).clamp(0.0, 1.0),
                1 => s.crt = !s.crt,
                2 => s.bloom = !s.bloom,
                3 => s.speed = (s.speed as i32 + dir).rem_euclid(3) as u8,
                4 => s.tips = !s.tips,
                _ => {
                    self.back_from_settings(from_pause);
                    return;
                }
            }
            self.sfx.push(Sfx::Select);
            self.save_settings();
        }
        if inp.back() {
            self.back_from_settings(from_pause);
        }
    }

    fn back_from_settings(&mut self, from_pause: bool) {
        self.screen = if from_pause { Screen::Pause { cursor: 2 } } else { Screen::Title { cursor: self.title_items().len() - 3 } };
        self.sfx.push(Sfx::Page);
    }

    // ---- hub, room, lesson -----------------------------------------------------------------------------

    fn hub(&mut self, cursor: usize, inp: &Input) {
        let n = self.rooms.len();
        let mut c = self.move_cursor(cursor, n, inp).min(n - 1);
        let mut pick = inp.pressed(Key::Enter).then_some(c);
        if let Some(m) = inp.mouse {
            for i in 0..n {
                if crate::ui::hub_rect(i).contains(m) && inp.click {
                    pick = Some(i);
                }
            }
        }
        if let Some(i) = pick {
            c = i;
        }
        self.screen = Screen::Hub { cursor: c };
        if inp.pressed(Key::Notes) {
            self.screen = Screen::Journal { cursor: 0 };
            self.sfx.push(Sfx::Page);
            return;
        }
        if inp.pressed(Key::Esc) || inp.pressed(Key::Back) || inp.rclick {
            self.pause_from_task = false;
            self.screen = Screen::Pause { cursor: 0 };
            self.sfx.push(Sfx::Page);
            return;
        }
        if let Some(i) = pick {
            if self.room_unlocked(i) {
                self.enter_room(i);
            } else {
                self.sfx.push(Sfx::Deny);
            }
        }
    }

    pub fn enter_room(&mut self, room: usize) {
        self.sfx.push(Sfx::Select);
        let key = format!("room:{}", self.rooms[room].id);
        if !self.profile.seen.contains(&key) {
            self.profile.seen.push(key);
            let when = format!("enter:{}", self.rooms[room].id);
            if let Some(i) = self.scene_for(&when) {
                return self.start_scene(i, Next::Lesson(room));
            }
            if self.content.lesson(room).is_some() {
                return self.screen = Screen::Lesson { room, page: 0 };
            }
        }
        self.screen = Screen::Room { room, cursor: self.first_open(room) };
    }

    fn room(&mut self, room: usize, cursor: usize, inp: &Input) {
        let ts = self.room_tasks(room);
        let n = ts.len();
        let mut c = self.move_cursor(cursor, n, inp).min(n.saturating_sub(1));
        let mut pick = inp.pressed(Key::Enter).then_some(c);
        if let Some(m) = inp.mouse {
            for i in 0..n {
                if crate::ui::room_rect(i).contains(m) && inp.click {
                    pick = Some(i);
                }
            }
        }
        if let Some(i) = pick {
            c = i;
        }
        self.screen = Screen::Room { room, cursor: c };
        if inp.pressed(Key::Lesson) && self.content.lesson(room).is_some() {
            self.screen = Screen::Lesson { room, page: 0 };
            self.sfx.push(Sfx::Page);
            return;
        }
        if inp.pressed(Key::Notes) {
            self.screen = Screen::Journal { cursor: 0 };
            self.sfx.push(Sfx::Page);
            return;
        }
        if inp.back() {
            self.screen = Screen::Hub { cursor: room };
            self.sfx.push(Sfx::Page);
            return;
        }
        if let Some(i) = pick {
            self.start_task(ts[i.min(n - 1)]);
        }
    }

    fn lesson(&mut self, room: usize, page: usize, inp: &Input) {
        let n = self.content.lesson(room).map_or(0, |l| l.pages.len());
        let mut p = page;
        let adv = inp.pressed(Key::Right) || inp.pressed(Key::Next) || inp.pressed(Key::Enter) || inp.pressed(Key::Down) || inp.click;
        let back = inp.pressed(Key::Left) || inp.pressed(Key::Prev) || inp.pressed(Key::Up);
        if adv && p + 1 < n {
            p += 1;
            self.sfx.push(Sfx::Page);
        } else if back && p > 0 {
            p -= 1;
            self.sfx.push(Sfx::Page);
        } else if adv || inp.back() {
            let key = format!("lesson:{}", self.rooms[room].id);
            if !self.profile.seen.contains(&key) {
                self.profile.seen.push(key);
            }
            self.screen = Screen::Room { room, cursor: self.first_open(room) };
            self.sfx.push(Sfx::Page);
            return;
        }
        self.screen = Screen::Lesson { room, page: p };
    }

    // ---- tasks --------------------------------------------------------------------------------------------

    fn pace(&self) -> (f32, f32) {
        // (speed multiplier for cards per second, time multiplier for clocks)
        match self.settings.speed {
            0 => (0.8, 1.3),
            2 => (1.2, 0.85),
            _ => (1.0, 1.0),
        }
    }

    fn next_seed(&mut self) -> u64 {
        self.profile.seed = self.profile.seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.profile.seed >> 8
    }

    pub fn build(&mut self, kind: &Kind) -> Activity {
        let seed = self.next_seed();
        let (cps_m, time_m) = self.pace();
        match kind {
            Kind::Flash { sys, n, limit } => {
                let mut rng = Rng::new(seed);
                Activity::Flash(Flash::new(*sys, *n, limit * time_m, &mut rng))
            }
            Kind::Count { sys, mode, trials, n, cps } => Activity::Count(Count::new(*sys, *mode, *trials, *n, cps * cps_m, seed)),
            Kind::Tc { kind, n } => Activity::Tc(TcQuiz::new(*kind, *n, 6, seed)),
            Kind::Strat { devs, n } => Activity::Strat(Strat::new(*devs, *n, seed)),
            Kind::Ramp { n } => Activity::Ramp(RampQuiz::new(*n, seed)),
            Kind::Floor { tables, steps, trials, per_step } => Activity::Floor(Floor::new(System::HiLo, *tables, *steps, *trials, per_step * time_m, seed)),
            Kind::Table(cfg) => {
                let mut cfg: TableCfg = cfg.clone();
                if !self.settings.tips {
                    cfg.coach = false;
                }
                Activity::Table(Box::new(Table::new(cfg, seed)))
            }
            Kind::Bacc(cfg) => {
                let mut cfg: BaccCfg = cfg.clone();
                if !self.settings.tips {
                    cfg.coach = false;
                }
                Activity::Bacc(Box::new(Bacc::new(cfg, seed)))
            }
        }
    }

    pub fn start_task(&mut self, idx: usize) {
        let kind = self.tasks[idx].kind.clone();
        let act = self.build(&kind);
        self.act = Some((idx, act));
        self.result = None;
        self.pause_from_task = true;
        self.screen = Screen::Task;
        self.sfx.push(Sfx::Shuffle);
    }

    /// A practice drill from the bench settings.
    pub fn start_practice(&mut self) {
        let p = self.practice.clone();
        let sys = SYSTEMS[p.sys % SYSTEMS.len()];
        let n = PRACTICE_LENS[p.len % PRACTICE_LENS.len()];
        let cps = PRACTICE_SPEEDS[p.speed % PRACTICE_SPEEDS.len()];
        let seed = self.next_seed();
        let act = match p.drill {
            0 => {
                let mut rng = Rng::new(seed);
                Activity::Flash(Flash::new(sys, n, 0.0, &mut rng))
            }
            1 => Activity::Count(Count::new(sys, CountMode::Single, 3, n.min(40), cps, seed)),
            2 => Activity::Count(Count::new(sys, CountMode::DeckZero, 3, 51, cps, seed)),
            3 => Activity::Strat(Strat::new(false, n as u32, seed)),
            4 => Activity::Strat(Strat::new(true, n as u32, seed)),
            _ => Activity::Ramp(RampQuiz::new(n as u32 / 2, seed)),
        };
        self.act = Some((usize::MAX, act));
        self.result = None;
        self.pause_from_task = true;
        self.screen = Screen::Task;
    }

    /// One frame of the perfect player on the running task (tests and screenshots).
    pub fn autoplay(&mut self, dt: f32) {
        let inp = match &mut self.act {
            Some((_, a)) => crate::autoplay::step(a),
            None => Input::default(),
        };
        self.update(dt, &inp);
    }

    fn task_update(&mut self, dt: f32, inp: &Input) {
        if inp.pressed(Key::Esc) {
            self.screen = Screen::Pause { cursor: 0 };
            self.sfx.push(Sfx::Page);
            return;
        }
        let Some((idx, mut act)) = self.act.take() else {
            self.screen = Screen::Hub { cursor: 0 };
            return;
        };
        let mut sfx = std::mem::take(&mut self.sfx);
        let out = match &mut act {
            Activity::Flash(a) => a.update(dt, inp, &mut sfx),
            Activity::Count(a) => a.update(dt, inp, &mut sfx),
            Activity::Tc(a) => a.update(dt, inp, &mut sfx),
            Activity::Strat(a) => a.update(dt, inp, &mut sfx),
            Activity::Ramp(a) => a.update(dt, inp, &mut sfx),
            Activity::Floor(a) => a.update(dt, inp, &mut sfx),
            Activity::Table(a) => a.update(dt, inp, &mut sfx),
            Activity::Bacc(a) => a.update(dt, inp, &mut sfx),
        };
        self.sfx = sfx;
        match out {
            Some(o) => self.finish_task(idx, o),
            None => self.act = Some((idx, act)),
        }
    }

    fn finish_task(&mut self, idx: usize, outcome: Outcome) {
        self.profile.total_runs += 1;
        if idx == usize::MAX {
            self.result = Some(ResultInfo { task: idx, outcome, stars: 0, passed: false, new_best: false, practice: true });
            self.screen = Screen::Result;
            self.sfx.push(Sfx::Confirm);
            return;
        }
        let task = self.tasks[idx].clone();
        let stars = if outcome.failed { 0 } else { tasks::stars(&task, outcome.acc) };
        let rec = self.profile.done.entry(task.id.to_string()).or_default();
        rec.runs += 1;
        let new_best = outcome.acc > rec.best + 1e-4;
        if new_best {
            rec.best = outcome.acc;
        }
        let was = rec.stars;
        rec.stars = rec.stars.max(stars);
        if let Some(p) = outcome.profit {
            rec.best_profit = rec.best_profit.max(p);
        }
        for (f, v) in &outcome.flags {
            if self.profile.flags.get(f) < *v || *v < 0 {
                self.profile.flags.set(f, *v);
            }
        }
        self.sfx.push(if stars > 0 { Sfx::Star } else { Sfx::Deny });
        let passed = stars > 0;
        self.result = Some(ResultInfo { task: idx, outcome, stars, passed, new_best: new_best && stars >= was, practice: false });
        self.screen = Screen::Result;
        self.save();
    }

    fn result_screen(&mut self, inp: &Input) {
        let Some(r) = self.result.clone() else {
            self.screen = Screen::Hub { cursor: 0 };
            return;
        };
        if inp.pressed(Key::Retry) {
            if r.practice {
                self.start_practice();
            } else {
                self.start_task(r.task);
            }
            return;
        }
        if inp.confirm() || inp.pressed(Key::Act) || inp.back() {
            self.sfx.push(Sfx::Page);
            if r.practice {
                self.screen = Screen::Practice { cursor: 0 };
                return;
            }
            let room = self.tasks[r.task].room;
            if !r.passed {
                self.screen = Screen::Room { room, cursor: self.first_open(room) };
                return;
            }
            // The scenes that follow a pass, in order: this task's, then the room's if it is now cleared.
            self.queue.clear();
            let id = self.tasks[r.task].id;
            if let Some(i) = self.scene_for(&format!("after:{id}")) {
                self.queue.push(i);
            }
            let rid = self.rooms[room].id;
            if self.room_cleared(room) {
                if let Some(i) = self.scene_for(&format!("clear:{rid}")) {
                    self.queue.push(i);
                }
            }
            let next = if self.room_cleared(room) && room + 1 < self.rooms.len() { Next::Hub } else { Next::Room(room) };
            // The finale choice comes with the Heron's last task.
            if self.queue.is_empty() {
                self.screen = match next {
                    Next::Hub => Screen::Hub { cursor: self.frontier() },
                    _ => Screen::Room { room, cursor: self.first_open(room) },
                };
            } else {
                let first = self.queue.remove(0);
                self.start_scene(first, next);
            }
        }
    }

    fn practice_screen(&mut self, cursor: usize, inp: &Input) {
        let c = self.move_cursor(cursor, 5, inp);
        let d = if inp.pressed(Key::Left) { -1 } else if inp.pressed(Key::Right) { 1 } else { 0 };
        if d != 0 {
            let p = &mut self.practice;
            let wrap = |v: usize, n: usize| ((v as i32 + d).rem_euclid(n as i32)) as usize;
            match c {
                0 => p.drill = wrap(p.drill, PRACTICE_DRILLS.len()),
                1 => p.sys = wrap(p.sys, SYSTEMS.len()),
                2 => p.len = wrap(p.len, PRACTICE_LENS.len()),
                3 => p.speed = wrap(p.speed, PRACTICE_SPEEDS.len()),
                _ => {}
            }
            self.sfx.push(Sfx::Select);
        }
        self.screen = Screen::Practice { cursor: c };
        if inp.back() {
            self.screen = Screen::Title { cursor: 0 };
            self.sfx.push(Sfx::Page);
            return;
        }
        let mut pick = inp.pressed(Key::Enter).then_some(c);
        if let Some(m) = inp.mouse {
            for i in 0..5 {
                if crate::ui::practice_rect(i).contains(m) && inp.click {
                    pick = Some(i);
                }
            }
        }
        if let Some(i) = pick {
            if i == 4 || inp.pressed(Key::Enter) && c == 4 {
                self.start_practice();
            } else if inp.click {
                self.screen = Screen::Practice { cursor: i };
            }
        }
    }

    fn journal(&mut self, cursor: usize, inp: &Input) {
        let n = self.content.notes.iter().filter(|n| self.note_open(n)).count();
        let c = self.move_cursor(cursor, n, inp);
        self.screen = Screen::Journal { cursor: c };
        if inp.back() || inp.pressed(Key::Notes) {
            self.screen = if self.act.is_some() && self.pause_from_task { Screen::Pause { cursor: 0 } } else { Screen::Hub { cursor: self.frontier() } };
            self.sfx.push(Sfx::Page);
        }
    }

    pub fn pause_items(&self) -> Vec<&'static str> {
        let mut v = vec!["RESUME", "CONTROLS", "SETTINGS", "JOURNAL"];
        if self.act.is_some() && self.pause_from_task {
            v.push("LEAVE TASK");
        } else {
            v.push("SAVE GAME");
        }
        v.push("QUIT TO TITLE");
        v
    }

    fn pause(&mut self, cursor: usize, inp: &Input) {
        let items = self.pause_items();
        let c = self.move_cursor(cursor, items.len(), inp).min(items.len() - 1);
        self.screen = Screen::Pause { cursor: c };
        let mut pick = inp.pressed(Key::Enter).then_some(c);
        if let Some(m) = inp.mouse {
            for i in 0..items.len() {
                if crate::ui::pause_rect(i).contains(m) && inp.click {
                    pick = Some(i);
                }
            }
        }
        if inp.back() {
            pick = Some(0);
        }
        let Some(p) = pick else { return };
        self.sfx.push(Sfx::Select);
        let in_task = self.act.is_some() && self.pause_from_task;
        match items[p] {
            "RESUME" => self.screen = if in_task { Screen::Task } else { Screen::Hub { cursor: self.frontier() } },
            "CONTROLS" => self.screen = Screen::Controls { from_pause: true },
            "SETTINGS" => self.screen = Screen::Settings { cursor: 0, from_pause: true },
            "JOURNAL" => self.screen = Screen::Journal { cursor: 0 },
            "LEAVE TASK" => {
                let idx = self.act.as_ref().map(|a| a.0).unwrap_or(0);
                self.act = None;
                self.screen = if idx == usize::MAX { Screen::Practice { cursor: 0 } } else { Screen::Room { room: self.tasks[idx].room, cursor: 0 } };
            }
            "SAVE GAME" => {
                self.save();
                self.banner = Some(("SAVED".into(), 1.5));
            }
            _ => {
                self.save();
                self.act = None;
                self.slot_list = self.store.as_ref().map(|s| s.list()).unwrap_or_default();
                self.screen = Screen::Title { cursor: 0 };
            }
        }
    }

    fn ending(&mut self, page: usize, inp: &Input) {
        let Some(i) = self.content.story.pick_ending(&self.profile.flags) else {
            self.screen = Screen::Credits { t: 0.0 };
            return;
        };
        let pages = self.content.story.endings[i].lines.len();
        if inp.confirm() || inp.pressed(Key::Act) {
            self.sfx.push(Sfx::Page);
            if page + 1 >= pages {
                self.screen = Screen::Credits { t: 0.0 };
            } else {
                self.screen = Screen::Ending { page: page + 1 };
            }
        }
    }
}
