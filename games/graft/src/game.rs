//! The game proper, windowless: screens, the bench editor, playback of recorded runs,
//! the profile and its saves. Tests drive it with `Input`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use dust_engine::dialogue::{DialogueEvent, Flags, Runner, VoterInput};
use dust_engine::save::{SaveSlots, SlotInfo};
use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::audio::Sfx;
use crate::hex::{h, Hex};
use crate::input::{Input, Key};
use crate::plan;
use crate::puzzles;
use crate::score::{self, Histogram};
use crate::settings::Settings;
use crate::sim::{self, Ev, Frame, Instr, Kind, Outcome, Program, Puzzle, RunResult, Shape, Stats};
use crate::slots;
use crate::story::Content;

/// Seconds per cycle at each playback speed.
pub const PERIODS: [f32; 4] = [0.8, 0.4, 0.18, 0.06];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub best_cycles: u32,
    pub best_cost: u32,
    pub best_area: u32,
    pub last: Stats,
    pub hinted: bool,
    pub runs: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub solved: BTreeMap<String, Record>,
    pub programs: BTreeMap<String, Program>,
    pub flags: Flags,
    pub seen: Vec<String>,
    pub finale: Option<String>,
    pub ending: Option<String>,
    pub started: bool,
    pub sandbox: Option<(Puzzle, Program)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Next {
    /// Open the bench on the puzzle with this id.
    Bench(String),
    Map,
    Ending,
    Title,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Screen {
    Title { cursor: usize },
    Slots { cursor: usize },
    Settings { cursor: usize, from_pause: bool },
    Controls { from_pause: bool },
    Map { cursor: usize },
    Bench,
    Dialogue,
    Result,
    Ledger,
    Journal { cursor: usize },
    Pause { cursor: usize },
    Ending { page: usize },
    Credits { t: f32 },
}

pub struct Play {
    pub frames: Vec<Frame>,
    pub outcome: Outcome,
    pub pos: f32,
    pub playing: bool,
    pub speed: usize,
    pub finished: bool,
    last_idx: usize,
}

impl Play {
    pub fn idx(&self) -> usize {
        (self.pos.floor() as usize).min(self.frames.len() - 1)
    }
    pub fn frac(&self) -> f32 {
        if self.pos as usize >= self.frames.len() - 1 {
            0.0
        } else {
            self.pos.fract()
        }
    }
    pub fn last(&self) -> usize {
        self.frames.len() - 1
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Stock,
    Sun,
    Frost,
    Wall,
    Mount,
    Erase,
}

pub const STOCKS: usize = 9;

pub fn stock_shape(i: usize) -> Shape {
    use Kind::*;
    match i % STOCKS {
        0 => Shape::one(Sap),
        1 => Shape::one(Leaf),
        2 => Shape::one(Fruit),
        3 => Shape::one(Root),
        4 => Shape::one(Bark),
        5 => Shape::one(Heart),
        6 => Shape::line(&[Root, Sap], 0),
        7 => Shape::line(&[Leaf, Fruit], 0),
        _ => Shape::line(&[Bark, Leaf, Fruit], 0),
    }
}

pub struct Bench {
    pub puz: Puzzle,
    pub prog: Program,
    /// Row (index into active arms) and column.
    pub cur: (usize, usize),
    pub scroll: usize,
    pub sel: usize,
    pub play: Option<Play>,
    pub arms_menu: Option<usize>,
    pub board_cursor: Option<Hex>,
    pub tool: Tool,
    pub stock: usize,
    pub sandbox: bool,
    pub hinted: bool,
    pub fault_at: Option<(usize, usize)>,
    pub result: Option<ResultInfo>,
    pub msg: String,
    pub msg_t: f32,
    pub hist: [Histogram; 3],
}

#[derive(Clone, Debug)]
pub struct ResultInfo {
    pub stats: Stats,
    pub best: [bool; 3],
    pub first: bool,
    pub pct: [u32; 3],
}

impl Bench {
    pub fn new(puz: Puzzle, prog: Option<Program>, sandbox: bool) -> Self {
        let mut prog = prog.unwrap_or_else(|| {
            let mut p = Program::new(puz.mounts.len());
            for &(m, r) in &puz.preset {
                p.tracks[m].reach = r;
            }
            p
        });
        prog.sanitize(&puz);
        let hist = [score::histogram(&puz, 0), score::histogram(&puz, 1), score::histogram(&puz, 2)];
        Self { puz, prog, cur: (0, 0), scroll: 0, sel: 0, play: None, arms_menu: None, board_cursor: None, tool: Tool::Stock, stock: 0, sandbox, hinted: false, fault_at: None, result: None, msg: String::new(), msg_t: 0.0, hist }
    }

    pub fn palette(&self) -> Vec<Instr> {
        Instr::PALETTE.iter().copied().filter(|i| self.puz.allows(*i)).collect()
    }

    pub fn rows(&self) -> Vec<usize> {
        self.prog.active()
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.msg = s.into();
        self.msg_t = 6.0;
    }

    pub fn selected(&self) -> Option<Instr> {
        self.palette().get(self.sel).copied()
    }

    pub fn running(&self) -> bool {
        self.play.is_some()
    }

    fn clamp_cursor(&mut self) {
        let n = self.rows().len();
        self.cur.0 = self.cur.0.min(n.saturating_sub(1));
        self.cur.1 = self.cur.1.min(sim::MAX_COLS - 1);
        let vis = crate::ui::COLS;
        if self.cur.1 < self.scroll {
            self.scroll = self.cur.1;
        }
        if self.cur.1 >= self.scroll + vis {
            self.scroll = self.cur.1 + 1 - vis;
        }
    }

    pub fn place(&mut self, i: Instr) -> bool {
        let rows = self.rows();
        let Some(&m) = rows.get(self.cur.0) else { return false };
        if !self.puz.allows(i) {
            return false;
        }
        self.prog.set(m, self.cur.1, i);
        self.fault_at = None;
        true
    }

    /// The current program, validated against the puzzle's rules.
    pub fn stats_now(&self) -> (u32, usize, usize) {
        (self.prog.cost(), self.prog.len(), self.prog.arm_count())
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
    pub puzzles: Vec<Puzzle>,
    pub bench: Option<Bench>,
    pub runner: Option<Runner>,
    pub after: Next,
    pub sfx: Vec<Sfx>,
    pub quit: bool,
    pub time: f32,
    pub banner: Option<(String, f32)>,
    pub slot_list: Vec<SlotInfo>,
    pub last_mouse: Vec2,
    pub pause_from_bench: bool,
    pub shot_mode: bool,
    last_scene: Option<String>,
}

pub fn roman(n: usize) -> String {
    ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X"].get(n.saturating_sub(1)).copied().unwrap_or("?").to_string()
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
            puzzles: puzzles::all(),
            bench: None,
            runner: None,
            after: Next::Map,
            sfx: vec![],
            quit: false,
            time: 0.0,
            banner: None,
            slot_list,
            last_mouse: Vec2::ZERO,
            pause_from_bench: false,
            shot_mode: false,
            last_scene: None,
        }
    }

    pub fn puzzle(&self, id: &str) -> Option<&Puzzle> {
        self.puzzles.iter().find(|p| p.id == id)
    }

    /// The commissions in play order: the main run and the chosen finale.
    pub fn campaign(&self) -> Vec<&Puzzle> {
        self.puzzles.iter().filter(|p| match &p.finale {
            None => true,
            Some(f) => self.profile.finale.as_deref() == Some(f.as_str()),
        }).collect()
    }

    pub fn solved(&self, id: &str) -> bool {
        self.profile.solved.contains_key(id)
    }

    pub fn unlocked(&self, i: usize) -> bool {
        let c = self.campaign();
        i == 0 || c.get(i - 1).is_some_and(|p| self.solved(&p.id))
    }

    pub fn finale_ready(&self) -> bool {
        self.solved("oldwood") && self.profile.finale.is_none()
    }

    // ---- profile and slots -------------------------------------------------------------

    pub fn new_game(&mut self) {
        self.profile = Profile { started: true, ..Default::default() };
        self.slot = slots::slot_for_new_game(&self.slot_list);
        self.bench = None;
        self.sfx.push(Sfx::Boot);
        if let Some(i) = self.content.story.find_scene("intro", &self.profile.flags, &self.profile.seen, |_| true) {
            self.start_scene(i, Next::Map);
        } else {
            self.screen = Screen::Map { cursor: 0 };
        }
    }

    pub fn save(&mut self) {
        let total = self.campaign().len();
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
                self.bench = None;
                let at = self.campaign().iter().position(|p| !self.solved(&p.id)).unwrap_or(0);
                self.screen = Screen::Map { cursor: at };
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

    // ---- scenes ---------------------------------------------------------------------------

    pub fn start_scene(&mut self, scene: usize, next: Next) {
        self.runner = Some(Runner::start(scene));
        self.after = next;
        self.screen = Screen::Dialogue;
    }

    fn scene_for(&self, when: &str) -> Option<usize> {
        self.content.story.find_scene(when, &self.profile.flags, &self.profile.seen, |_| true)
    }

    /// Opens a puzzle, with any scenes that come before it.
    pub fn open_puzzle(&mut self, id: &str) {
        let Some(p) = self.puzzle(id).cloned() else { return };
        let ch = format!("chapter:{}", p.chapter);
        let first_of_chapter = self.campaign().iter().find(|q| q.chapter == p.chapter).map(|q| q.id == p.id).unwrap_or(false);
        if first_of_chapter {
            if let Some(i) = self.scene_for(&ch) {
                return self.start_scene(i, Next::Bench(id.into()));
            }
        }
        if let Some(i) = self.scene_for(&format!("before:{id}")) {
            return self.start_scene(i, Next::Bench(id.into()));
        }
        self.enter_bench(id);
    }

    pub fn enter_bench(&mut self, id: &str) {
        let Some(p) = self.puzzle(id).cloned() else { return };
        let prog = self.profile.programs.get(id).cloned();
        let mut b = Bench::new(p, prog, false);
        if self.settings.tips {
            let tip = b.puz.tip.clone();
            b.say(tip);
        }
        b.hist = [score::histogram(&b.puz, 0), score::histogram(&b.puz, 1), score::histogram(&b.puz, 2)];
        self.bench = Some(b);
        self.screen = Screen::Bench;
        self.sfx.push(Sfx::Confirm);
    }

    pub fn open_sandbox(&mut self) {
        let (puz, prog) = self.profile.sandbox.clone().unwrap_or_else(|| (sandbox_puzzle(), Program::new(3)));
        let mut b = Bench::new(puz, Some(prog), true);
        b.say("FREE BENCH. B EDITS THE BOARD, M MOUNTS ARMS, SPACE RUNS.");
        self.bench = Some(b);
        self.profile.started = true;
        self.screen = Screen::Bench;
        self.sfx.push(Sfx::Confirm);
    }

    fn finish_scene(&mut self, scene: usize) {
        let id = self.content.story.scenes[scene].id.clone();
        if !self.profile.seen.contains(&id) {
            self.profile.seen.push(id.clone());
        }
        self.last_scene = Some(id.clone());
        if id == "finale_choice" {
            let f = &self.profile.flags;
            self.profile.finale = Some(if f.get("end_heart") > 0 { "heart" } else if f.get("end_fallow") > 0 { "fallow" } else { "scatter" }.to_string());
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
                let next = std::mem::replace(&mut self.after, Next::Map);
                return self.start_scene(i, next);
            }
        }
        match std::mem::replace(&mut self.after, Next::Map) {
            Next::Bench(id) => {
                // The chapter scene comes first; the puzzle's own scene follows.
                if self.scene_for(&format!("before:{id}")).is_some() {
                    self.open_puzzle(&id)
                } else {
                    self.enter_bench(&id)
                }
            }
            Next::Map => {
                let at = self.campaign().iter().position(|p| !self.solved(&p.id)).unwrap_or(0);
                self.screen = Screen::Map { cursor: at };
            }
            Next::Ending => self.start_ending(),
            Next::Title => self.screen = Screen::Title { cursor: 0 },
        }
    }

    fn start_ending(&mut self) {
        let fin = self.profile.finale.clone().unwrap_or_else(|| "scatter".into());
        self.profile.flags.set(&format!("ending_{fin}"), 1);
        let all = self.campaign().iter().all(|p| self.solved(&p.id));
        let clean = self.profile.solved.values().filter(|r| !r.hinted).count() >= 15;
        let notes = self.content.notes.iter().filter(|n| self.note_open(n)).count();
        if all && clean && notes >= self.content.notes.len().saturating_sub(1) {
            self.profile.flags.set("complete", 1);
        }
        let idx = self.content.story.pick_ending(&self.profile.flags);
        self.profile.ending = idx.map(|i| self.content.story.endings[i].id.clone());
        self.sfx.push(Sfx::Ending);
        self.save();
        self.screen = Screen::Ending { page: 0 };
    }

    #[cfg(test)]
    pub fn after_for_test(&mut self) {
        self.start_ending();
    }

    pub fn note_open(&self, n: &crate::story::Note) -> bool {
        self.profile.seen.contains(&n.id) || self.solved(&n.id)
    }

    // ---- update ---------------------------------------------------------------------------

    pub fn update(&mut self, dt: f32, inp: &Input) {
        self.time += dt;
        if let Some(b) = &mut self.banner {
            b.1 -= dt;
        }
        if self.banner.as_ref().is_some_and(|b| b.1 <= 0.0) {
            self.banner = None;
        }
        if let Some(b) = &mut self.bench {
            b.msg_t = (b.msg_t - dt).max(0.0);
        }
        let mouse_moved = inp.mouse.is_some_and(|m| (m - self.last_mouse).length() > 0.5);
        if let Some(m) = inp.mouse {
            self.last_mouse = m;
        }
        let _ = mouse_moved;
        match self.screen.clone() {
            Screen::Title { cursor } => self.title(cursor, inp),
            Screen::Slots { cursor } => self.slots_screen(cursor, inp),
            Screen::Settings { cursor, from_pause } => self.settings_screen(cursor, from_pause, inp),
            Screen::Controls { from_pause } => {
                if inp.back() || inp.confirm() {
                    self.screen = if from_pause { Screen::Pause { cursor: 1 } } else { Screen::Title { cursor: 5 } };
                    self.sfx.push(Sfx::Page);
                }
            }
            Screen::Map { cursor } => self.map(cursor, inp),
            Screen::Bench => self.bench_update(dt, inp),
            Screen::Dialogue => self.dialogue(dt, inp),
            Screen::Result => {
                if inp.pressed(Key::Enter) || inp.pressed(Key::Act) || inp.click {
                    self.after_result();
                } else if inp.back() || inp.pressed(Key::Alt) {
                    self.screen = Screen::Bench;
                    self.sfx.push(Sfx::Page);
                }
            }
            Screen::Ledger => {
                if inp.back() || inp.confirm() || inp.pressed(Key::Notes) {
                    self.screen = Screen::Bench;
                    self.sfx.push(Sfx::Page);
                }
            }
            Screen::Journal { cursor } => self.journal(cursor, inp),
            Screen::Pause { cursor } => self.pause(cursor, inp),
            Screen::Ending { page } => self.ending(page, inp),
            Screen::Credits { t } => {
                self.screen = Screen::Credits { t: t + dt };
                if inp.back() || (inp.confirm() && t > 1.0) || t > 40.0 {
                    self.screen = Screen::Title { cursor: 0 };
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
        if let Some(m) = inp.mouse {
            if inp.mouse.is_some() && (m - self.last_mouse).length() > 0.0 {}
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
        v.push("SANDBOX");
        v.push("SETTINGS");
        v.push("CONTROLS");
        v.push("QUIT");
        v
    }

    fn title(&mut self, cursor: usize, inp: &Input) {
        let items = self.title_items();
        let c = self.move_cursor(cursor, items.len(), inp);
        self.screen = Screen::Title { cursor: c };
        let mut pick = if inp.confirm() { Some(c) } else { None };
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
            "SANDBOX" => self.open_sandbox(),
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
        let mut pick = inp.confirm().then_some(c);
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
            ("PLAYBACK", crate::settings::SPEED_NAMES[s.speed as usize].to_string()),
            ("TIPS IN THE LOG", on(s.tips)),
            ("SMOOTH MOTION", on(s.tween)),
            ("BACK", String::new()),
        ]
    }

    fn settings_screen(&mut self, cursor: usize, from_pause: bool, inp: &Input) {
        let n = self.settings_items().len();
        let c = self.move_cursor(cursor, n, inp);
        self.screen = Screen::Settings { cursor: c, from_pause };
        let dir = if inp.pressed(Key::Left) { -1 } else if inp.pressed(Key::Right) || inp.confirm() { 1 } else { 0 };
        if dir != 0 {
            let s = &mut self.settings;
            match c {
                0 => s.volume = (s.volume + 0.1 * dir as f32).clamp(0.0, 1.0),
                1 => s.crt = !s.crt,
                2 => s.bloom = !s.bloom,
                3 => s.speed = (s.speed as i32 + dir).rem_euclid(3) as u8,
                4 => s.tips = !s.tips,
                5 => s.tween = !s.tween,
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
        self.screen = if from_pause { Screen::Pause { cursor: 2 } } else { Screen::Title { cursor: 4 } };
        self.sfx.push(Sfx::Page);
    }

    // ---- map -------------------------------------------------------------------------------

    fn map(&mut self, cursor: usize, inp: &Input) {
        let n = self.campaign().len();
        let mut c = self.move_cursor(cursor, n, inp).min(n.saturating_sub(1));
        if inp.pressed(Key::Left) || inp.pressed(Key::Prev) {
            c = c.saturating_sub(4);
            self.sfx.push(Sfx::Move);
        }
        if inp.pressed(Key::Right) || inp.pressed(Key::Next) {
            c = (c + 4).min(n.saturating_sub(1));
            self.sfx.push(Sfx::Move);
        }
        let mut pick = inp.confirm().then_some(c);
        if let Some(m) = inp.mouse {
            for i in 0..n {
                if crate::ui::map_rect(i, c, n).contains(m) {
                    if inp.click {
                        pick = Some(i);
                    }
                }
            }
        }
        if let Some(i) = pick {
            c = i;
        }
        self.screen = Screen::Map { cursor: c };
        if inp.pressed(Key::Notes) {
            self.screen = Screen::Journal { cursor: 0 };
            self.sfx.push(Sfx::Page);
            return;
        }
        if inp.pressed(Key::Esc) || inp.pressed(Key::Back) || inp.rclick {
            self.pause_from_bench = false;
            self.screen = Screen::Pause { cursor: 0 };
            self.sfx.push(Sfx::Page);
            return;
        }
        if let Some(i) = pick {
            if self.unlocked(i) {
                let id = self.campaign()[i].id.clone();
                self.open_puzzle(&id);
            } else {
                self.sfx.push(Sfx::Deny);
            }
        }
        // If the game was left between the Old Wood and the choice, the choice comes back.
        if self.finale_ready() && self.profile.seen.iter().any(|s| s == "after_oldwood") {
            if let Some(i) = self.content.story.scenes.iter().position(|s| s.id == "finale_choice") {
                self.start_scene(i, Next::Map);
            }
        }
    }

    fn journal(&mut self, cursor: usize, inp: &Input) {
        let n = self.content.notes.iter().filter(|n| self.note_open(n)).count();
        let c = self.move_cursor(cursor, n, inp);
        self.screen = Screen::Journal { cursor: c };
        if inp.back() || inp.pressed(Key::Notes) {
            self.screen = if self.pause_from_bench && self.bench.is_some() { Screen::Pause { cursor: 0 } } else { Screen::Map { cursor: 0 } };
            self.sfx.push(Sfx::Page);
        }
    }

    pub fn pause_items(&self) -> Vec<&'static str> {
        let mut v = vec!["RESUME", "CONTROLS", "SETTINGS", "JOURNAL"];
        if self.bench.is_some() && self.pause_from_bench {
            v.push("BACK TO MAP");
        }
        v.push("SAVE GAME");
        v.push("QUIT TO TITLE");
        v
    }

    fn pause(&mut self, cursor: usize, inp: &Input) {
        let items = self.pause_items();
        let c = self.move_cursor(cursor, items.len(), inp).min(items.len() - 1);
        self.screen = Screen::Pause { cursor: c };
        let mut pick = inp.confirm().then_some(c);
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
        match items[p] {
            "RESUME" => self.screen = if self.pause_from_bench && self.bench.is_some() { Screen::Bench } else { Screen::Map { cursor: 0 } },
            "CONTROLS" => self.screen = Screen::Controls { from_pause: true },
            "SETTINGS" => self.screen = Screen::Settings { cursor: 0, from_pause: true },
            "JOURNAL" => self.screen = Screen::Journal { cursor: 0 },
            "BACK TO MAP" => {
                self.stash_program();
                self.bench = None;
                let at = self.campaign().iter().position(|p| !self.solved(&p.id)).unwrap_or(0);
                self.screen = Screen::Map { cursor: at };
            }
            "SAVE GAME" => {
                self.stash_program();
                self.save();
                self.banner = Some(("SAVED".into(), 1.5));
            }
            _ => {
                self.stash_program();
                self.save();
                self.slot_list = self.store.as_ref().map(|s| s.list()).unwrap_or_default();
                self.bench = None;
                self.screen = Screen::Title { cursor: 0 };
            }
        }
    }

    fn ending(&mut self, page: usize, inp: &Input) {
        let Some(i) = self.content.story.pick_ending(&self.profile.flags) else {
            self.screen = Screen::Credits { t: 0.0 };
            return;
        };
        let e = &self.content.story.endings[i];
        let pages = e.lines.len();
        if inp.confirm() || inp.pressed(Key::Act) {
            self.sfx.push(Sfx::Page);
            if page + 1 >= pages {
                self.screen = Screen::Credits { t: 0.0 };
            } else {
                self.screen = Screen::Ending { page: page + 1 };
            }
        }
    }

    // ---- bench -----------------------------------------------------------------------------

    pub fn stash_program(&mut self) {
        if let Some(b) = &self.bench {
            if b.sandbox {
                self.profile.sandbox = Some((b.puz.clone(), b.prog.clone()));
            } else {
                self.profile.programs.insert(b.puz.id.clone(), b.prog.clone());
            }
        }
    }

    fn after_result(&mut self) {
        let Some(b) = &self.bench else { return };
        let id = b.puz.id.clone();
        let finale = b.puz.finale.is_some();
        self.stash_program();
        self.bench = None;
        self.sfx.push(Sfx::Select);
        if let Some(i) = self.scene_for(&format!("after:{id}")) {
            return self.start_scene(i, if finale { Next::Ending } else { Next::Map });
        }
        if finale {
            return self.start_ending();
        }
        let at = self.campaign().iter().position(|p| !self.solved(&p.id)).unwrap_or(0);
        self.screen = Screen::Map { cursor: at };
    }

    pub fn start_run(&mut self) {
        let Some(b) = &mut self.bench else { return };
        b.prog.sanitize(&b.puz);
        let r = sim::run(&b.puz, &b.prog);
        if matches!(r.outcome, Outcome::Empty) {
            b.say(if b.prog.arm_count() == 0 { "NO ARMS ON THE BENCH. PRESS M TO MOUNT ONE." } else { "THE PROGRAM IS EMPTY. PLACE SOME INSTRUCTIONS." });
            self.sfx.push(Sfx::Deny);
            return;
        }
        let RunResult { frames, outcome } = r;
        b.fault_at = None;
        b.result = None;
        let speed = self.settings.speed as usize + 1;
        b.play = Some(Play { frames, outcome, pos: 0.0, playing: true, speed: speed.min(3), finished: false, last_idx: 0 });
        self.sfx.push(Sfx::Confirm);
    }

    fn stop_run(&mut self) {
        if let Some(b) = &mut self.bench {
            b.play = None;
            b.fault_at = None;
        }
    }

    fn bench_update(&mut self, dt: f32, inp: &Input) {
        let Some(mut b) = self.bench.take() else {
            self.screen = Screen::Map { cursor: 0 };
            return;
        };
        let mut sfx = std::mem::take(&mut self.sfx);
        let mut next: Option<Screen> = None;
        self.bench_input(&mut b, inp, &mut sfx, &mut next);
        if next.is_none() {
            self.playback(&mut b, dt, inp, &mut sfx, &mut next);
        }
        self.sfx = sfx;
        self.bench = Some(b);
        if let Some(s) = next {
            self.screen = s;
        }
    }

    fn bench_input(&mut self, b: &mut Bench, inp: &Input, sfx: &mut Vec<Sfx>, next: &mut Option<Screen>) {
        if inp.pressed(Key::Esc) {
            self.pause_from_bench = true;
            *next = Some(Screen::Pause { cursor: 0 });
            sfx.push(Sfx::Page);
            return;
        }
        if inp.pressed(Key::Notes) {
            *next = Some(Screen::Ledger);
            sfx.push(Sfx::Page);
            return;
        }
        // Arms menu.
        if let Some(mc) = b.arms_menu {
            let n = b.puz.mounts.len();
            let mut c = mc;
            if inp.pressed(Key::Up) {
                c = (c + n - 1) % n;
                sfx.push(Sfx::Move);
            }
            if inp.pressed(Key::Down) {
                c = (c + 1) % n;
                sfx.push(Sfx::Move);
            }
            if let Some(m) = inp.mouse {
                for i in 0..n {
                    if crate::ui::arm_row(i).contains(m) && inp.click {
                        c = i;
                        self.cycle_arm(b, c, 1, sfx);
                    }
                }
            }
            let d = if inp.pressed(Key::Left) { -1 } else if inp.pressed(Key::Right) || inp.pressed(Key::Enter) { 1 } else { 0 };
            if d != 0 {
                self.cycle_arm(b, c, d, sfx);
            }
            b.arms_menu = Some(c);
            if inp.pressed(Key::Arms) || inp.back() {
                b.arms_menu = None;
                b.clamp_cursor();
                sfx.push(Sfx::Page);
            }
            return;
        }
        // Board editor (sandbox).
        if let Some(bc) = b.board_cursor {
            self.board_edit(b, bc, inp, sfx);
            return;
        }
        if inp.pressed(Key::Arms) && !b.running() {
            b.arms_menu = Some(0);
            sfx.push(Sfx::Page);
            return;
        }
        if inp.pressed(Key::Board) && b.sandbox && !b.running() {
            b.board_cursor = Some(h(0, 0));
            b.say("BOARD EDIT. 1 STOCK 2 SUN 3 FROST 4 WALL 5 MOUNT 6 ERASE. Q/E STOCK. ENTER PLACES.");
            sfx.push(Sfx::Page);
            return;
        }
        if inp.pressed(Key::Hint) && !b.sandbox {
            if let Some(f) = &mut b.play {
                f.playing = false;
            }
            match plan::reference(&b.puz) {
                Ok(p) => {
                    b.play = None;
                    b.prog = p;
                    b.hinted = true;
                    b.cur = (0, 0);
                    b.scroll = 0;
                    b.say("THE KEEPER'S NOTES ARE ON THE BENCH. RUN THEM, THEN MAKE THEM BETTER.");
                    sfx.push(Sfx::Win);
                }
                Err(_) => sfx.push(Sfx::Deny),
            }
            return;
        }
        // Run controls.
        if inp.pressed(Key::Act) || run_button_clicked(inp, b) {
            if b.running() {
                let f = b.play.as_mut().unwrap();
                if f.finished {
                    f.pos = 0.0;
                    f.finished = false;
                    f.last_idx = 0;
                    f.playing = true;
                } else {
                    f.playing = !f.playing;
                }
                sfx.push(Sfx::Select);
            } else {
                self.start_run_in(b, sfx);
            }
            return;
        }
        if inp.pressed(Key::Alt) && b.running() {
            b.play = None;
            b.fault_at = None;
            sfx.push(Sfx::Page);
            return;
        }
        if let Some(f) = &mut b.play {
            if inp.pressed(Key::StepFwd) {
                f.playing = false;
                f.pos = (f.pos.floor() + 1.0).min(f.last() as f32);
            }
            if inp.pressed(Key::StepBack) {
                f.playing = false;
                f.pos = (f.pos.ceil() - 1.0).max(0.0);
                f.finished = false;
                f.last_idx = f.pos as usize;
            }
            if inp.pressed(Key::Left) || inp.pressed(Key::Right) || inp.pressed(Key::Enter) || inp.pressed(Key::Up) || inp.pressed(Key::Down) {
                // Any edit key leaves playback so nothing is lost.
                if inp.pressed(Key::Enter) {
                    b.play = None;
                }
            }
            if b.running() {
                if let Some(m) = inp.mouse {
                    if inp.click {
                        if let Some((r, c)) = crate::ui::timeline_hit(b, m) {
                            let _ = (r, c);
                            b.play = None;
                        }
                    }
                }
                return;
            }
        }
        // Editing.
        let rows = b.rows();
        let (mut r, mut c) = b.cur;
        if inp.pressed(Key::Left) {
            c = c.saturating_sub(1);
        }
        if inp.pressed(Key::Right) {
            c = (c + 1).min(sim::MAX_COLS - 1);
        }
        if inp.pressed(Key::Up) {
            r = r.saturating_sub(1);
        }
        if inp.pressed(Key::Down) {
            r = (r + 1).min(rows.len().saturating_sub(1));
        }
        if (r, c) != b.cur {
            b.cur = (r, c);
            sfx.push(Sfx::Move);
        }
        let pal = b.palette();
        if inp.pressed(Key::Prev) && !pal.is_empty() {
            b.sel = (b.sel + pal.len() - 1) % pal.len();
            sfx.push(Sfx::Blip);
        }
        if inp.pressed(Key::Next) && !pal.is_empty() {
            b.sel = (b.sel + 1) % pal.len();
            sfx.push(Sfx::Blip);
        }
        // Mouse.
        let mut place: Option<Instr> = None;
        if let Some(m) = inp.mouse {
            if let Some(i) = crate::ui::palette_hit(b, m) {
                if inp.click {
                    b.sel = i;
                    sfx.push(Sfx::Blip);
                }
            }
            if let Some((rr, cc)) = crate::ui::timeline_hit(b, m) {
                if inp.click {
                    b.cur = (rr, cc);
                    place = b.selected();
                }
                if inp.rclick {
                    b.cur = (rr, cc);
                    if b.place(Instr::Empty) {
                        sfx.push(Sfx::Clear);
                    }
                }
            }
        }
        if inp.pressed(Key::Enter) {
            place = b.selected();
        }
        if inp.pressed(Key::Wait) && b.puz.allows(Instr::Wait) {
            place = Some(Instr::Wait);
        }
        for k in &inp.pressed {
            if let Key::Digit(d) = k {
                let i = if *d == 0 { 9 } else { *d as usize - 1 };
                if let Some(&ins) = pal.get(i) {
                    if ins != Instr::Wait {
                        b.sel = i;
                        place = Some(ins);
                    }
                }
            }
        }
        if let Some(ins) = place {
            if b.place(ins) {
                sfx.push(Sfx::Place);
                if !inp.click {
                    b.cur.1 = (b.cur.1 + 1).min(sim::MAX_COLS - 1);
                }
            } else {
                sfx.push(Sfx::Deny);
                if rows.is_empty() {
                    b.say("MOUNT AN ARM FIRST: PRESS M.");
                }
            }
        }
        if inp.pressed(Key::Back) {
            let (rr, cc) = b.cur;
            let empty = rows.get(rr).is_none_or(|&m| b.prog.get(m, cc) == Instr::Empty);
            if empty {
                b.cur.1 = cc.saturating_sub(1);
            }
            if b.place(Instr::Empty) {
                sfx.push(Sfx::Clear);
            }
        }
        if inp.pressed(Key::Delete) {
            if let Some(&m) = rows.get(b.cur.0) {
                b.prog.delete_col(m, b.cur.1);
                sfx.push(Sfx::Clear);
            }
        }
        if inp.pressed(Key::Insert) {
            if let Some(&m) = rows.get(b.cur.0) {
                b.prog.insert_col(m, b.cur.1);
                sfx.push(Sfx::Place);
            }
        }
        b.clamp_cursor();
    }

    fn start_run_in(&mut self, b: &mut Bench, sfx: &mut Vec<Sfx>) {
        b.prog.sanitize(&b.puz);
        let r = sim::run(&b.puz, &b.prog);
        if matches!(r.outcome, Outcome::Empty) {
            b.say(if b.prog.arm_count() == 0 { "NO ARMS ON THE BENCH. PRESS M TO MOUNT ONE." } else { "THE PROGRAM IS EMPTY. PLACE SOME INSTRUCTIONS." });
            sfx.push(Sfx::Deny);
            return;
        }
        let RunResult { frames, outcome } = r;
        b.fault_at = None;
        b.result = None;
        let speed = (self.settings.speed as usize + 1).min(3);
        b.play = Some(Play { frames, outcome, pos: 0.0, playing: true, speed, finished: false, last_idx: 0 });
        sfx.push(Sfx::Confirm);
    }

    fn cycle_arm(&mut self, b: &mut Bench, mount: usize, d: i32, sfx: &mut Vec<Sfx>) {
        let mut opts: Vec<u8> = vec![0];
        opts.extend(b.puz.reaches.iter().copied());
        let cur = opts.iter().position(|&r| r == b.prog.tracks[mount].reach).unwrap_or(0);
        let nxt = (cur as i32 + d).rem_euclid(opts.len() as i32) as usize;
        let want = opts[nxt];
        let others = b.prog.tracks.iter().enumerate().filter(|(i, t)| *i != mount && t.reach > 0).count();
        if want > 0 && others >= b.puz.max_arms {
            b.say(format!("ONLY {} ARM{} ON THIS BENCH.", b.puz.max_arms, if b.puz.max_arms == 1 { "" } else { "S" }));
            sfx.push(Sfx::Deny);
            return;
        }
        b.prog.tracks[mount].reach = want;
        sfx.push(if want > 0 { Sfx::Place } else { Sfx::Clear });
        b.play = None;
    }

    fn board_edit(&mut self, b: &mut Bench, bc: Hex, inp: &Input, sfx: &mut Vec<Sfx>) {
        let mut c = bc;
        let mut moved = |d: Hex| {
            let n = c + d;
            if b.puz.on_board(n) {
                c = n;
            }
        };
        if inp.pressed(Key::Left) {
            moved(h(-1, 0));
        }
        if inp.pressed(Key::Right) {
            moved(h(1, 0));
        }
        if inp.pressed(Key::Up) {
            moved(h(0, -1));
        }
        if inp.pressed(Key::Down) {
            moved(h(0, 1));
        }
        if let Some(m) = inp.mouse {
            if inp.click || inp.rclick {
                if let Some(x) = crate::ui::board_hit(b, m) {
                    c = x;
                }
            }
        }
        if c != bc {
            sfx.push(Sfx::Move);
        }
        b.board_cursor = Some(c);
        for k in &inp.pressed {
            if let Key::Digit(d) = k {
                match d {
                    1 => b.tool = Tool::Stock,
                    2 => b.tool = Tool::Sun,
                    3 => b.tool = Tool::Frost,
                    4 => b.tool = Tool::Wall,
                    5 => b.tool = Tool::Mount,
                    6 => b.tool = Tool::Erase,
                    8 => {
                        if b.puz.radius > 2 {
                            b.puz.radius -= 1;
                            sandbox_trim(b);
                        }
                    }
                    9 => {
                        if b.puz.radius < 4 {
                            b.puz.radius += 1;
                        }
                    }
                    _ => {}
                }
                sfx.push(Sfx::Blip);
            }
        }
        // LT+LEFT/RIGHT on a pad (the "," and "." keys): previous / next tool.
        let tools = [Tool::Stock, Tool::Sun, Tool::Frost, Tool::Wall, Tool::Mount, Tool::Erase];
        for (k, d) in [(Key::StepBack, tools.len() - 1), (Key::StepFwd, 1)] {
            if inp.pressed(k) {
                let i = tools.iter().position(|t| *t == b.tool).unwrap_or(0);
                b.tool = tools[(i + d) % tools.len()];
                sfx.push(Sfx::Blip);
            }
        }
        if inp.pressed(Key::Prev) {
            b.stock = (b.stock + STOCKS - 1) % STOCKS;
            sfx.push(Sfx::Blip);
        }
        if inp.pressed(Key::Next) {
            b.stock = (b.stock + 1) % STOCKS;
            sfx.push(Sfx::Blip);
        }
        let apply = inp.pressed(Key::Enter) || inp.click;
        let erase = inp.pressed(Key::Back) || inp.rclick;
        if apply || erase {
            let tool = if erase { Tool::Erase } else { b.tool };
            sandbox_apply(b, c, tool, sfx);
        }
        if inp.pressed(Key::Board) || inp.pressed(Key::Esc) {
            b.board_cursor = None;
            sfx.push(Sfx::Page);
        }
    }

    fn playback(&mut self, b: &mut Bench, dt: f32, inp: &Input, sfx: &mut Vec<Sfx>, next: &mut Option<Screen>) {
        let Some(f) = &mut b.play else { return };
        if f.playing && !f.finished {
            let fast = inp.held(Key::Fast);
            let period = PERIODS[if fast { 3 } else { f.speed }];
            f.pos = (f.pos + dt / period).min(f.last() as f32);
        }
        // Sounds for each cycle we crossed.
        let now = f.pos.floor() as usize;
        while f.last_idx < now {
            f.last_idx += 1;
            let fr = &f.frames[f.last_idx];
            if !fr.motions.is_empty() {
                sfx.push(Sfx::Tick);
            }
            for e in &fr.events {
                match e {
                    Ev::Grab(_) => sfx.push(Sfx::Grab),
                    Ev::Drop(_) => sfx.push(Sfx::Drop),
                    Ev::Graft(_) => sfx.push(Sfx::Graft),
                    Ev::Sever(_) => sfx.push(Sfx::Sever),
                    Ev::Deliver(_) => sfx.push(Sfx::Deliver),
                    Ev::Ripen(_) => sfx.push(Sfx::Ripen),
                    Ev::Chill(_) => sfx.push(Sfx::Chill),
                    Ev::Spawn => {}
                }
            }
        }
        if f.pos >= f.last() as f32 && !f.finished {
            f.finished = true;
            f.playing = false;
            let outcome = f.outcome.clone();
            let rows = b.prog.active();
            match outcome {
                Outcome::Solved(stats) => {
                    self.record_win(b, stats, sfx);
                    *next = Some(Screen::Result);
                }
                Outcome::Fault { t, fault, col } => {
                    let row = fault.arm.min(rows.len().saturating_sub(1));
                    b.fault_at = Some((row, col));
                    b.say(format!("ARM {}: {} AT CYCLE {}. THE RUN STOPS.", fault.arm + 1, fault.text(), t + 1));
                    sfx.push(Sfx::Fault);
                }
                Outcome::Timeout => {
                    if b.sandbox {
                        b.say(format!("{} CYCLES RUN. TAB RETURNS TO EDITING.", sim::MAX_CYCLES));
                    } else {
                        b.say(format!("{} CYCLES AND THE ORDER IS NOT FILLED. TAB TO EDIT.", sim::MAX_CYCLES));
                        sfx.push(Sfx::Deny);
                    }
                }
                Outcome::Empty => {}
            }
        }
    }

    fn record_win(&mut self, b: &mut Bench, stats: Stats, sfx: &mut Vec<Sfx>) {
        let id = b.puz.id.clone();
        let first = !self.profile.solved.contains_key(&id);
        let rec = self.profile.solved.entry(id.clone()).or_default();
        let mut best = [false; 3];
        for (i, (cur, new)) in [(rec.best_cycles, stats.cycles), (rec.best_cost, stats.cost), (rec.best_area, stats.area)].into_iter().enumerate() {
            if first || new < cur {
                best[i] = true;
            }
        }
        if first || stats.cycles < rec.best_cycles {
            rec.best_cycles = stats.cycles;
        }
        if first || stats.cost < rec.best_cost {
            rec.best_cost = stats.cost;
        }
        if first || stats.area < rec.best_area {
            rec.best_area = stats.area;
        }
        rec.last = stats;
        rec.runs += 1;
        rec.hinted |= b.hinted;
        let pct = [b.hist[0].percent_beaten(stats.cycles), b.hist[1].percent_beaten(stats.cost), b.hist[2].percent_beaten(stats.area)];
        b.result = Some(ResultInfo { stats, best, first, pct });
        self.profile.programs.insert(id, b.prog.clone());
        sfx.push(Sfx::Win);
        // The autosave is written when the result is dismissed; do it now too so nothing is lost.
        let total = self.campaign().len();
        if let Some(st) = &self.store {
            let _ = slots::save(st, self.slot, &self.profile, total);
            let _ = slots::save(st, slots::AUTO, &self.profile, total);
        }
    }
}

fn run_button_clicked(inp: &Input, b: &Bench) -> bool {
    inp.click && inp.mouse.is_some_and(|m| crate::ui::run_button().contains(m)) && !b.sandbox_editing()
}

impl Bench {
    fn sandbox_editing(&self) -> bool {
        self.board_cursor.is_some() || self.arms_menu.is_some()
    }
}

fn sandbox_trim(b: &mut Bench) {
    let r = b.puz.radius;
    b.puz.feeders.retain(|f| f.shape.cells.iter().all(|(o, _)| (f.at + *o).ring() <= r));
    b.puz.blocked.retain(|x| x.ring() <= r);
    b.puz.sun.retain(|x| x.ring() <= r);
    b.puz.frost.retain(|x| x.ring() <= r);
    let keep: Vec<bool> = b.puz.mounts.iter().map(|m| m.ring() <= r).collect();
    let mut i = 0;
    b.puz.mounts.retain(|_| {
        i += 1;
        keep[i - 1]
    });
    let mut j = 0;
    b.prog.tracks.retain(|_| {
        j += 1;
        keep.get(j - 1).copied().unwrap_or(false)
    });
    b.prog.fit(b.puz.mounts.len());
}

fn sandbox_apply(b: &mut Bench, at: Hex, tool: Tool, sfx: &mut Vec<Sfx>) {
    let occupied = |b: &Bench| b.puz.feeders.iter().any(|f| f.shape.cells.iter().any(|(o, _)| f.at + *o == at));
    // Anything already here goes first.
    let clear = |b: &mut Bench| {
        b.puz.sun.retain(|x| *x != at);
        b.puz.frost.retain(|x| *x != at);
        b.puz.blocked.retain(|x| *x != at);
        let at2 = at;
        b.puz.feeders.retain(|f| !f.shape.cells.iter().any(|(o, _)| f.at + *o == at2));
        if let Some(i) = b.puz.mounts.iter().position(|m| *m == at) {
            b.puz.mounts.remove(i);
            if i < b.prog.tracks.len() {
                b.prog.tracks.remove(i);
            }
        }
    };
    match tool {
        Tool::Erase => {
            let had = b.puz.sun.contains(&at) || b.puz.frost.contains(&at) || b.puz.blocked.contains(&at) || b.puz.mounts.contains(&at) || occupied(b);
            clear(b);
            sfx.push(if had { Sfx::Clear } else { Sfx::Deny });
        }
        Tool::Sun | Tool::Frost | Tool::Wall => {
            let was = match tool {
                Tool::Sun => b.puz.sun.contains(&at),
                Tool::Frost => b.puz.frost.contains(&at),
                _ => b.puz.blocked.contains(&at),
            };
            clear(b);
            if !was {
                match tool {
                    Tool::Sun => b.puz.sun.push(at),
                    Tool::Frost => b.puz.frost.push(at),
                    _ => b.puz.blocked.push(at),
                }
            }
            sfx.push(Sfx::Place);
        }
        Tool::Mount => {
            if b.puz.mounts.contains(&at) {
                clear(b);
                sfx.push(Sfx::Clear);
            } else if b.puz.mounts.len() >= 4 {
                b.say("FOUR MOUNTS IS ALL THE FRAME TAKES.");
                sfx.push(Sfx::Deny);
            } else {
                clear(b);
                b.puz.mounts.push(at);
                b.prog.fit(b.puz.mounts.len());
                sfx.push(Sfx::Place);
            }
        }
        Tool::Stock => {
            if b.puz.feeders.len() >= 5 && !occupied(b) {
                b.say("FIVE STOCK BEDS IS ENOUGH.");
                sfx.push(Sfx::Deny);
                return;
            }
            let shape = stock_shape(b.stock);
            if shape.cells.iter().any(|(o, _)| !b.puz.on_board(at + *o) || b.puz.is_mount(at + *o)) {
                sfx.push(Sfx::Deny);
                return;
            }
            clear(b);
            b.puz.feeders.push(sim::Feeder { shape, at });
            sfx.push(Sfx::Place);
        }
    }
    b.play = None;
}

/// The free bench: a small board, three mounts, every tool, no orders.
pub fn sandbox_puzzle() -> Puzzle {
    use Kind::*;
    let mut p = puzzles::sandbox_base();
    p.feeders = vec![sim::Feeder { shape: Shape::one(Sap), at: h(1, 0) }, sim::Feeder { shape: Shape::line(&[Root, Bark], 0), at: h(-3, 0) }];
    p.sun = vec![h(0, 1)];
    p.frost = vec![h(0, -1)];
    p
}

#[allow(dead_code)]
pub fn stats_text(s: &Stats) -> String {
    format!("{} CYC  {} COST  {} AREA", s.cycles, s.cost, s.area)
}
