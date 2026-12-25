//! The whole game as a state machine: title, slots, intro, street cards, play,
//! conversations, pause, the ledger, endings. No window needed; `main.rs` feeds
//! it input and draws it.

use std::path::PathBuf;

use dust_engine::dialogue::{DialogueEvent, Runner, VoterInput};
use dust_engine::pixel::{BlendMode, PixelCanvas};

use crate::art;
use crate::audio::Sfx;
use crate::input::{Input, Key};
use crate::level::{self, T};
use crate::palette::*;
use crate::save::{Save, Store, SLOTS, STREETS};
use crate::sim::{Abilities, Event, GutterWhy, Interact, Sim, STEP};
use crate::story::{wrap, Story};
use crate::ui;
use crate::world::{self, View};

pub const STREET_COUNT: usize = 7;

#[derive(Clone, Debug, PartialEq)]
pub enum After {
    /// Back to the street.
    Play,
    /// The street is done: show the summary.
    StreetEnd,
    /// The final scene is done: roll the ending.
    Ending,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    Boot(f32),
    Title { sel: usize },
    Slots { sel: usize, confirm: u8 },
    Controls { back: Box<Phase> },
    Endings,
    Intro { page: usize, t: f32 },
    Card { t: f32 },
    Play,
    Talk,
    Note { title: String, text: String },
    Pause { sel: usize },
    Ledger { tab: usize, street: usize },
    StreetEnd { t: f32 },
    Ending { page: usize, t: f32 },
    Epilogue { t: f32 },
}

#[derive(Clone, Debug)]
struct Toast {
    text: String,
    t: f32,
}

#[derive(Clone, Debug)]
struct HintShow {
    id: &'static str,
    t: f32,
}

pub struct Game {
    pub story: Story,
    pub store: Option<Store>,
    pub slot: u32,
    pub save: Save,
    pub levels: Vec<crate::level::Level>,
    pub sim: Sim,
    pub phase: Phase,
    pub sfx: Vec<Sfx>,
    pub quit: bool,
    pub t: f32,
    acc: f32,
    runner: Option<Runner>,
    after: After,
    toasts: Vec<Toast>,
    hint: Option<HintShow>,
    pub cam: (f32, f32),
    taper: (f32, f32),
    taper_call: f32,
    fade: f32,
    shake: f32,
    pub endings_seen: std::collections::BTreeSet<String>,
    pub ending_key: String,
    pub pad: bool,
    pub music_on: bool,
    street_t: f32,
    ending_id: usize,
    lit_flash: f32,
    moved: f32,
    pub blink: f32,
    gate_note: bool,
    boss_note: bool,
}

pub const TITLE_ITEMS: [&str; 4] = ["PLAY", "CONTROLS", "ENDINGS", "QUIT"];

impl Game {
    pub fn new(story: Story, save_dir: Option<PathBuf>) -> Game {
        let store = save_dir.map(Store::new);
        let levels = level::load_all();
        let sim = Sim::new(levels[0].clone(), Abilities::default());
        let endings_seen = store.as_ref().map(|s| s.endings()).unwrap_or_default();
        Game {
            story,
            store,
            slot: 1,
            save: Save::default(),
            levels,
            sim,
            phase: Phase::Boot(0.0),
            sfx: Vec::new(),
            quit: false,
            t: 0.0,
            acc: 0.0,
            runner: None,
            after: After::Play,
            toasts: Vec::new(),
            hint: None,
            cam: (0.0, 0.0),
            taper: (0.0, 0.0),
            taper_call: 0.0,
            fade: 0.0,
            shake: 0.0,
            endings_seen,
            ending_key: String::new(),
            pad: false,
            music_on: true,
            street_t: 0.0,
            ending_id: 0,
            lit_flash: 0.0,
            moved: 0.0,
            blink: 0.0,
            gate_note: false,
            boss_note: false,
        }
    }

    // ------------------------------------------------------------ helpers

    fn key(&self, kb: &str, pad: &str) -> String {
        if self.pad { pad.to_string() } else { kb.to_string() }
    }

    fn toast(&mut self, text: impl Into<String>) {
        self.toasts.push(Toast { text: text.into(), t: 3.2 });
        if self.toasts.len() > 3 {
            self.toasts.remove(0);
        }
    }

    fn abilities(&self) -> Abilities {
        let mut a = Abilities::default();
        for n in &self.save.abilities {
            a.grant(n);
        }
        a
    }

    pub fn total_lamps(&self) -> usize {
        self.levels.iter().map(|l| l.lamps.len()).sum()
    }

    pub fn total_evenings(&self) -> usize {
        self.levels.iter().map(|l| l.evenings.len()).sum()
    }

    pub fn city_lit(&self) -> f32 {
        let mut n = self.save.lamps_lit_total();
        // Lamps lit this visit but not yet written.
        if matches!(self.phase, Phase::Play | Phase::Talk | Phase::Note { .. } | Phase::Pause { .. }) {
            let saved = self.save.lit.get(&self.save.level).map_or(0, |v| v.len());
            n = n - saved + self.sim.lit_count();
        }
        n as f32 / self.total_lamps().max(1) as f32
    }

    fn level_progress(&self) -> f32 {
        (self.sim.p.x / self.sim.lv.px_w()).clamp(0.0, 1.0)
    }

    pub fn dawn(&self) -> f32 {
        self.save.dawn(self.level_progress())
    }

    pub fn clock_text(&self) -> String {
        // 8:12 PM at dusk to 5:48 AM at first light.
        let mins = 20.0 * 60.0 + 12.0 + self.dawn() * (9.0 * 60.0 + 36.0);
        let m = mins as i32 % (24 * 60);
        let (h, mm) = (m / 60, m % 60);
        let (h12, ap) = if h == 0 { (12, "AM") } else if h < 12 { (h, "AM") } else if h == 12 { (12, "PM") } else { (h - 12, "PM") };
        format!("{h12}:{mm:02} {ap}")
    }

    pub fn tension(&self) -> f32 {
        if !matches!(self.phase, Phase::Play) {
            return 0.0;
        }
        let mut t = 0.0f32;
        let (px, py) = (self.sim.p.x, self.sim.p.y);
        for c in self.sim.creepers.iter().filter(|c| c.alive) {
            let d = ((c.x - px).powi(2) + (c.y - py).powi(2)).sqrt();
            t = t.max((1.0 - d / 120.0).max(0.0));
        }
        for w in self.sim.wisps.iter().filter(|w| w.alive) {
            let d = ((w.x - px).powi(2) + (w.y - py).powi(2)).sqrt();
            t = t.max((1.0 - d / 120.0).max(0.0));
        }
        if self.sim.is_boss_fight() || self.sim.chase_front.is_some() && !self.sim.chase_done {
            t = t.max(0.8);
        }
        t
    }

    pub fn bloom(&self) -> f32 {
        let base = 0.45 + 0.35 * self.city_lit();
        base + self.lit_flash * 0.5 + if matches!(self.phase, Phase::Ending { .. }) { 0.2 } else { 0.0 }
    }

    // ------------------------------------------------------------ debug staging (screenshots, tests)

    pub fn debug_scene(&mut self, id: &str) {
        self.start_scene(id, After::Play);
    }

    pub fn debug_ending(&mut self, key: &str) {
        let flag = match key {
            "every_window" => "final_share",
            "dawn" => "final_keep",
            "blue_hour" => "final_dark",
            _ => "final_warden",
        };
        self.save.flags.set(flag, 1);
        self.roll_ending();
        if let Phase::Ending { page, t } = &mut self.phase {
            *page = 3;
            *t = 2.0;
        }
    }

    // ------------------------------------------------------------ flow

    /// Start (or continue) a playthrough in `slot`.
    pub fn start_slot(&mut self, slot: u32, fresh: bool) {
        self.slot = slot;
        let loaded = if fresh { None } else { self.store.as_ref().and_then(|s| s.load(slot)) };
        let new = loaded.is_none();
        self.save = loaded.unwrap_or_default();
        if new {
            self.phase = Phase::Intro { page: 0, t: 0.0 };
        } else {
            self.begin_level(self.save.level);
        }
    }

    pub fn begin_level(&mut self, i: usize) {
        let i = i.min(STREET_COUNT - 1);
        self.save.level = i;
        let lv = self.levels[i].clone();
        for g in &lv.grants {
            if !self.save.abilities.contains(g) {
                self.save.abilities.push(g.clone());
            }
        }
        let mut sim = Sim::new(lv, self.abilities());
        let lit = self.save.lit.get(&i).cloned().unwrap_or_default();
        sim.restore_lamps(&lit, self.save.at.get(&i).copied());
        for k in 0..sim.evenings.len() {
            sim.evenings[k] = self.save.has_evening(i, k);
        }
        for k in 0..sim.oils.len() {
            sim.oils[k] = self.save.oils.contains(&Save::evening_key(i, k));
        }
        // A street is not asleep because you were: story zones you already passed stay quiet.
        for (k, z) in sim.lv.zones.clone().iter().enumerate() {
            if self.save.has_seen(&z.scene) {
                sim.zones_fired[k] = true;
            }
        }
        sim.p.flame = 70.0f32.max(sim.p.flame);
        self.sim = sim;
        self.cam = (self.sim.p.x - W as f32 / 2.0, 0.0);
        self.snap_camera();
        self.taper = (self.sim.p.x, self.sim.p.y - 20.0);
        self.hint = None;
        self.gate_note = self.sim.gate_open;
        self.boss_note = false;
        self.street_t = 0.0;
        self.fade = 0.0;
        self.save.flags.set("evenings", self.save.evenings.len() as i32);
        self.phase = Phase::Card { t: 0.0 };
        self.write_save();
    }

    fn write_save(&mut self) {
        let lv = self.sim.lv.index;
        let lit: Vec<usize> = self.sim.lamps.iter().enumerate().filter(|(_, l)| l.lit).map(|(i, _)| i).collect();
        if matches!(self.phase, Phase::Play | Phase::Talk | Phase::Note { .. } | Phase::Pause { .. } | Phase::Card { .. } | Phase::StreetEnd { .. }) {
            self.save.lit.insert(lv, lit);
            if let Some(a) = self.sim.last_lamp {
                self.save.at.insert(lv, a);
            }
        }
        self.save.flags.set("evenings", self.save.evenings.len() as i32);
        if let Some(st) = &self.store {
            st.save(self.slot, &self.save);
        }
    }

    fn start_scene(&mut self, id: &str, after: After) -> bool {
        if let Some(i) = self.story.scene(id) {
            self.save.flags.set("evenings", self.save.evenings.len() as i32);
            self.runner = Some(Runner::start(i));
            self.after = after;
            self.sim.frozen = true;
            self.phase = Phase::Talk;
            true
        } else {
            false
        }
    }

    /// Plays the first unseen scene named `id` or any with that `when` that fits.
    fn play_once(&mut self, id: &str, when: &str, after: After) -> bool {
        if id.is_empty() {
            return false;
        }
        // The street's intro or outro: pick the first variant whose flags fit.
        let seen = self.save.seen.clone();
        let found = if self.story.scene(id).is_some() {
            if seen.iter().any(|s| s == id) {
                None
            } else {
                self.story.scene(id)
            }
        } else {
            None
        };
        let found = found.or_else(|| {
            let prefix = id;
            self.story.talk.scenes.iter().position(|sc| sc.when == when && sc.id.starts_with(prefix) && !seen.contains(&sc.id) && self.save.flags.satisfies(&sc.requires) && !sc.lines.is_empty())
        });
        match found {
            Some(i) => {
                let sid = self.story.talk.scenes[i].id.clone();
                self.start_scene(&sid, after)
            }
            None => false,
        }
    }

    fn scene_over(&mut self, scene: usize) {
        let id = self.story.talk.scenes[scene].id.clone();
        if !self.save.seen.contains(&id) {
            self.save.seen.push(id.clone());
        }
        self.save.flags.set(&format!("seen:{id}"), 1);
        self.runner = None;
        self.sim.frozen = false;
        match self.after.clone() {
            After::Play => {
                // Intro finished: the street begins.
                self.phase = Phase::Play;
                self.write_save();
            }
            After::StreetEnd => {
                self.phase = Phase::StreetEnd { t: 0.0 };
                self.sfx.push(Sfx::Gate);
            }
            After::Ending => self.roll_ending(),
        }
    }

    fn roll_ending(&mut self) {
        let idx = self.story.talk.pick_ending(&self.save.flags).unwrap_or(0);
        self.ending_id = idx;
        self.ending_key = self.story.talk.endings[idx].id.clone();
        self.endings_seen.insert(self.ending_key.clone());
        if let Some(st) = &self.store {
            st.add_ending(&self.ending_key);
        }
        self.phase = Phase::Ending { page: 0, t: 0.0 };
        self.sfx.push(Sfx::Dawn);
    }

    fn finish_street(&mut self) {
        let lv = self.sim.lv.index;
        self.save.done.insert(lv);
        self.write_save();
        if lv + 1 >= STREET_COUNT {
            // The last street ends at the Great Lamp.
            self.save.flags.set("evenings", self.save.evenings.len() as i32);
            let when = "final";
            let seen = self.save.seen.clone();
            let pick = self.story.talk.find_scene(when, &self.save.flags, &seen, |_| true);
            if let Some(i) = pick {
                let id = self.story.talk.scenes[i].id.clone();
                self.start_scene(&id, After::Ending);
            } else {
                self.roll_ending();
            }
            return;
        }
        let outro = self.sim.lv.outro.clone();
        if !self.play_once(&outro, "outro", After::StreetEnd) {
            self.phase = Phase::StreetEnd { t: 0.0 };
            self.sfx.push(Sfx::Gate);
        }
    }

    fn open_note(&mut self, title: &str, text: &str) {
        self.sim.frozen = true;
        self.phase = Phase::Note { title: title.to_string(), text: text.to_string() };
        self.sfx.push(Sfx::Note);
    }

    // ------------------------------------------------------------ update

    pub fn update(&mut self, dt: f32, inp: &Input) {
        self.t += dt;
        self.pad = inp.pad;
        self.blink = (self.blink + dt) % 100.0;
        self.fade = (self.fade - dt * 1.4).max(0.0);
        self.shake = (self.shake - dt * 3.0).max(0.0);
        self.lit_flash = (self.lit_flash - dt * 1.6).max(0.0);
        for t in &mut self.toasts {
            t.t -= dt;
        }
        self.toasts.retain(|t| t.t > 0.0);
        let confirm = inp.pressed(Key::Enter) || inp.pressed(Key::Jump) || inp.pressed(Key::Act);
        let back = inp.pressed(Key::Back);
        let nav = inp.pressed(Key::Down) as i32 - inp.pressed(Key::Up) as i32;
        match self.phase.clone() {
            Phase::Boot(t) => {
                let t = t + dt;
                self.phase = if t > 3.2 || (t > 0.4 && (confirm || back)) { Phase::Title { sel: 0 } } else { Phase::Boot(t) };
            }
            Phase::Title { sel } => {
                let n = TITLE_ITEMS.len();
                let sel = (sel as i32 + nav).rem_euclid(n as i32) as usize;
                if nav != 0 {
                    self.sfx.push(Sfx::Select);
                }
                self.phase = Phase::Title { sel };
                if confirm {
                    self.sfx.push(Sfx::Confirm);
                    match sel {
                        0 => self.phase = Phase::Slots { sel: self.store.as_ref().and_then(|s| s.latest()).map_or(0, |s| s as usize - 1), confirm: 0 },
                        1 => self.phase = Phase::Controls { back: Box::new(Phase::Title { sel: 1 }) },
                        2 => self.phase = Phase::Endings,
                        _ => self.quit = true,
                    }
                }
            }
            Phase::Slots { sel, confirm: cf } => {
                let n = SLOTS as usize;
                let mut sel = sel;
                let mut cf = cf;
                if nav != 0 {
                    sel = (sel as i32 + nav).rem_euclid(n as i32) as usize;
                    cf = 0;
                    self.sfx.push(Sfx::Select);
                }
                let used = self.store.as_ref().map_or(false, |s| s.load(sel as u32 + 1).is_some());
                if back {
                    if cf > 0 {
                        cf = 0;
                    } else {
                        self.phase = Phase::Title { sel: 0 };
                        return;
                    }
                }
                if (inp.pressed(Key::Alt) || inp.pressed(Key::Taper)) && used {
                    cf = if cf == 2 { 0 } else { 2 };
                }
                if confirm {
                    self.sfx.push(Sfx::Confirm);
                    if cf == 2 {
                        if let Some(s) = &self.store {
                            s.delete(sel as u32 + 1);
                        }
                        cf = 0;
                    } else if used && cf == 0 {
                        cf = 1;
                    } else if used && cf == 1 {
                        self.start_slot(sel as u32 + 1, false);
                        return;
                    } else {
                        self.start_slot(sel as u32 + 1, true);
                        return;
                    }
                }
                // Continue happens on the first press: simpler than a confirm.
                if cf == 1 {
                    self.start_slot(sel as u32 + 1, false);
                    return;
                }
                self.phase = Phase::Slots { sel, confirm: cf };
            }
            Phase::Controls { back: b } => {
                if back || confirm || inp.pressed(Key::Esc) {
                    self.phase = *b;
                }
            }
            Phase::Endings => {
                if back || confirm || inp.pressed(Key::Esc) {
                    self.phase = Phase::Title { sel: 2 };
                }
            }
            Phase::Intro { page, t } => {
                let t = t + dt;
                let mut page = page;
                let mut t = t;
                if confirm && t > 0.5 {
                    page += 1;
                    t = 0.0;
                    self.sfx.push(Sfx::Blip);
                }
                if page >= INTRO.len() {
                    self.begin_level(0);
                } else {
                    self.phase = Phase::Intro { page, t };
                }
            }
            Phase::Card { t } => {
                let t = t + dt;
                if t > 3.6 || (t > 0.6 && confirm) {
                    // A conversation may open the street.
                    let intro = self.sim.lv.intro.clone();
                    self.phase = Phase::Play;
                    self.sim.frozen = false;
                    self.play_once(&intro, "intro", After::Play);
                } else {
                    self.phase = Phase::Card { t };
                }
            }
            Phase::Play => self.update_play(dt, inp),
            Phase::Talk => self.update_talk(dt, inp),
            Phase::Note { .. } => {
                if confirm || back {
                    self.sim.frozen = false;
                    self.phase = Phase::Play;
                    self.sfx.push(Sfx::Blip);
                }
            }
            Phase::Pause { sel } => self.update_pause(sel, inp, nav, confirm, back),
            Phase::Ledger { tab, street } => {
                let mut tab = tab;
                let mut street = street;
                if inp.pressed(Key::PrevTab) || inp.pressed(Key::NextTab) {
                    tab = 1 - tab;
                    self.sfx.push(Sfx::Select);
                }
                if inp.pressed(Key::Left) {
                    street = (street + STREET_COUNT - 1) % STREET_COUNT;
                    self.sfx.push(Sfx::Select);
                }
                if inp.pressed(Key::Right) {
                    street = (street + 1) % STREET_COUNT;
                    self.sfx.push(Sfx::Select);
                }
                if back || inp.pressed(Key::Ledger) || inp.pressed(Key::Esc) {
                    self.phase = Phase::Pause { sel: 2 };
                } else {
                    self.phase = Phase::Ledger { tab, street };
                }
            }
            Phase::StreetEnd { t } => {
                let t = t + dt;
                if t > 1.2 && confirm {
                    let next = self.sim.lv.index + 1;
                    self.begin_level(next);
                } else {
                    self.phase = Phase::StreetEnd { t };
                }
            }
            Phase::Ending { page, t } => {
                let e = &self.story.talk.endings[self.ending_id];
                let pages = e.lines.len() + 1;
                let t = t + dt;
                let mut page = page;
                let mut t = t;
                if confirm && t > 0.8 {
                    page += 1;
                    t = 0.0;
                    self.sfx.push(Sfx::Blip);
                }
                if page >= pages {
                    self.phase = Phase::Epilogue { t: 0.0 };
                } else {
                    self.phase = Phase::Ending { page, t };
                }
            }
            Phase::Epilogue { t } => {
                let t = t + dt;
                if t > 1.0 && confirm {
                    // The night is over; the save stays at the Hill so you can try another choice.
                    self.phase = Phase::Title { sel: 0 };
                } else {
                    self.phase = Phase::Epilogue { t };
                }
            }
        }
    }

    fn update_pause(&mut self, sel: usize, inp: &Input, nav: i32, confirm: bool, back: bool) {
        let n = 8;
        let sel = (sel as i32 + nav).rem_euclid(n) as usize;
        if nav != 0 {
            self.sfx.push(Sfx::Select);
        }
        self.phase = Phase::Pause { sel };
        if back || inp.pressed(Key::Esc) {
            self.phase = Phase::Play;
            self.sim.frozen = false;
            return;
        }
        if confirm {
            self.sfx.push(Sfx::Confirm);
            match sel {
                0 => {
                    self.phase = Phase::Play;
                    self.sim.frozen = false;
                }
                1 => {
                    // Stuck? Back to the last lit lamp (or the street's start), free of charge.
                    self.sim.return_to_lamp();
                    self.sim.frozen = false;
                    self.phase = Phase::Play;
                }
                2 => self.phase = Phase::Ledger { tab: 0, street: self.sim.lv.index },
                3 => {
                    self.save.hints_on = !self.save.hints_on;
                    if !self.save.hints_on {
                        self.hint = None;
                    }
                }
                4 => self.music_on = !self.music_on,
                5 => self.phase = Phase::Controls { back: Box::new(Phase::Pause { sel: 5 }) },
                6 => {
                    self.sim.frozen = false;
                    self.phase = Phase::Play;
                    self.write_save();
                    self.phase = Phase::Title { sel: 0 };
                }
                _ => {
                    self.sim.frozen = false;
                    self.phase = Phase::Play;
                    self.write_save();
                    self.quit = true;
                }
            }
        }
    }

    fn update_talk(&mut self, dt: f32, inp: &Input) {
        let Some(r) = self.runner.as_mut() else {
            self.phase = Phase::Play;
            return;
        };
        let vi = VoterInput { confirm: inp.pressed(Key::Enter) || inp.pressed(Key::Jump) || inp.pressed(Key::Act), nav: inp.pressed(Key::Down) as i32 - inp.pressed(Key::Up) as i32 };
        let (done, evs) = r.update(dt, &self.story.talk, &mut self.save.flags, &[vi]);
        let scene = r.scene();
        for e in evs {
            match e {
                DialogueEvent::Blip => self.sfx.push(Sfx::Select),
                DialogueEvent::Choice { .. } => self.sfx.push(Sfx::Confirm),
                _ => {}
            }
        }
        if done {
            self.scene_over(scene);
        } else if self.runner.as_ref().map_or(false, |r| r.view(&self.story.talk, 1).line_done) && (self.t * 20.0) as i32 % 3 == 0 {
            // (typewriter blips are driven below)
        }
        // Typewriter tick sound.
        if let Some(r) = &self.runner {
            let v = r.view(&self.story.talk, 1);
            if !v.line_done && (v.age * 52.0) as i32 % 3 == 0 && ((self.t * 60.0) as i32 % 2 == 0) {
                self.sfx.push(Sfx::Blip);
            }
        }
    }

    fn update_play(&mut self, dt: f32, inp: &Input) {
        if inp.pressed(Key::Esc) {
            self.phase = Phase::Pause { sel: 0 };
            self.sim.frozen = true;
            return;
        }
        if inp.pressed(Key::Ledger) {
            self.phase = Phase::Ledger { tab: 0, street: self.sim.lv.index };
            self.sim.frozen = true;
            return;
        }
        if inp.pressed(Key::Taper) {
            self.taper_call = 1.2;
            self.sfx.push(Sfx::Taper);
        }
        self.acc += dt.min(0.1);
        let mut guard = 0;
        while self.acc >= STEP && guard < 6 {
            self.acc -= STEP;
            guard += 1;
            // Keep presses for exactly one step.
            let mut step_in = inp.clone();
            if guard > 1 {
                step_in.pressed.clear();
            }
            self.sim.update(&step_in);
            self.save.play_secs += STEP;
            let evs = std::mem::take(&mut self.sim.events);
            for e in evs {
                self.on_event(e);
                if !matches!(self.phase, Phase::Play) {
                    break;
                }
            }
            if !matches!(self.phase, Phase::Play) {
                self.acc = 0.0;
                break;
            }
        }
        self.moved += self.sim.p.vx.abs() * dt;
        self.update_camera(dt);
        self.update_taper(dt);
        self.update_hints(dt, inp);
        self.sim.hush_scale = if self.save.slow { 0.8 } else { 1.0 };
    }

    fn on_event(&mut self, e: Event) {
        match e {
            Event::Step => self.sfx.push(Sfx::Step),
            Event::Jump => self.sfx.push(Sfx::Jump),
            Event::Land(v) => {
                if v > 120.0 {
                    self.sfx.push(Sfx::Land)
                }
            }
            Event::Bounce => self.sfx.push(Sfx::Bounce),
            Event::WallJump => self.sfx.push(Sfx::WallJump),
            Event::GlideStart => self.sfx.push(Sfx::Glide),
            Event::Spark => self.sfx.push(Sfx::Spark),
            Event::Dissolve => self.sfx.push(Sfx::Dissolve),
            Event::Hurt => {
                self.sfx.push(Sfx::Hurt);
                self.shake = 1.0;
            }
            Event::Lever(_) => self.sfx.push(Sfx::Lever),
            Event::DoorOpen(_) => self.sfx.push(Sfx::Door),
            Event::Snuff(_) => self.sfx.push(Sfx::Snuff),
            Event::ChaseStart => self.sfx.push(Sfx::Chase),
            Event::Oil => {
                self.sfx.push(Sfx::Oil);
                let i = self.sim.oils.iter().position(|o| *o && !self.save.oils.contains(&Save::evening_key(self.sim.lv.index, 0))).unwrap_or(0);
                let _ = i;
                for k in 0..self.sim.oils.len() {
                    if self.sim.oils[k] {
                        self.save.oils.insert(Save::evening_key(self.sim.lv.index, k));
                    }
                }
                self.toast("OIL: THE WICK BURNS BRIGHT");
            }
            Event::Lit { lamp, spark } => {
                self.sfx.push(Sfx::Light);
                self.lit_flash = 1.0;
                let n = self.sim.lit_count();
                let tot = self.sim.lamps.len();
                if spark {
                    self.toast(format!("A SPARK CATCHES: {n}/{tot} LIT"));
                }
                let _ = lamp;
                self.write_save();
            }
            Event::GateOpen => {
                self.sfx.push(Sfx::Gate);
                if !self.gate_note {
                    self.gate_note = true;
                    self.toast("THE DAWN GATE IS OPEN");
                }
            }
            Event::Gutter(why) => {
                self.sfx.push(Sfx::Gutter);
                self.fade = 1.0;
                self.shake = 0.6;
                let msg = match why {
                    GutterWhy::Dark => "THE FLAME GUTTERED. BACK TO THE LAST LAMP",
                    GutterWhy::Doused => "DOUSED! BACK TO SOLID GROUND",
                    GutterWhy::Dimmed => "THE DARK CAUGHT UP. BACK TO THE LAST LAMP",
                    GutterWhy::Fell => "OFF THE EDGE. BACK TO SOLID GROUND",
                };
                self.save.gutters += 1;
                self.toast(msg);
            }
            Event::Evening(i) => {
                let lv = self.sim.lv.index;
                self.save.evenings.insert(Save::evening_key(lv, i));
                self.save.flags.set("evenings", self.save.evenings.len() as i32);
                self.sfx.push(Sfx::Evening);
                let n = self.save.evenings.len();
                let tot = self.total_evenings();
                if let Some(ev) = self.story.evening(lv, i) {
                    self.open_note(&format!("A KEPT EVENING  {n}/{tot}"), &format!("{}\n\n{}", ev.title.to_uppercase(), ev.text));
                }
                self.write_save();
            }
            Event::Note(i) => {
                let id = self.sim.lv.notes[i].1.clone();
                self.save.notes_read.insert(id.clone());
                if let Some(n) = self.story.note(&id) {
                    self.open_note(&n.title, &n.text);
                }
            }
            Event::Talk(i) => {
                let id = self.sim.lv.people[i].scene.clone();
                if !self.save.has_seen(&id) {
                    self.start_scene(&id, After::Play);
                } else if !self.start_scene(&format!("{id}_again"), After::Play) {
                    // nothing more to say
                }
            }
            Event::Zone(i) => {
                let id = self.sim.lv.zones[i].scene.clone();
                if !self.save.has_seen(&id) {
                    if id.ends_with("boss") {
                        self.boss_note = true;
                    }
                    self.start_scene(&id, After::Play);
                }
            }
            Event::BossBeaten => {
                self.sfx.push(Sfx::BossWin);
                self.toast("THE HOLLOW COMES APART");
                self.lit_flash = 1.5;
            }
            Event::Exit => self.finish_street(),
            Event::Reach => {}
        }
    }

    fn snap_camera(&mut self) {
        let lv = &self.sim.lv;
        let max_x = (lv.px_w() - W as f32).max(0.0);
        let max_y = (lv.px_h() - H as f32).max(0.0);
        self.cam.0 = self.cam.0.clamp(0.0, max_x);
        self.cam.1 = self.cam.1.clamp(0.0, max_y);
    }

    fn update_camera(&mut self, dt: f32) {
        let p = &self.sim.p;
        let look = p.face * 22.0 + p.vx * 0.18;
        let tx = p.x + look - W as f32 / 2.0;
        let ty = p.y - H as f32 * 0.6;
        let k = (dt * 5.0).min(1.0);
        self.cam.0 += (tx - self.cam.0) * k;
        if self.sim.lv.px_h() > H as f32 + 1.0 {
            // Vertical streets: ease, with a deadzone so a hop doesn't bob the world.
            let dy = ty - self.cam.1;
            if dy.abs() > 18.0 {
                self.cam.1 += (dy - dy.signum() * 18.0) * (dt * 6.0).min(1.0);
            }
        }
        self.snap_camera();
    }

    fn update_taper(&mut self, dt: f32) {
        let p = &self.sim.p;
        let hover = if self.taper_call > 0.0 { 6.0 } else { 0.0 };
        let (gx, gy) = (p.x - p.face * 9.0 + (self.t * 1.3).sin() * 4.0, p.y - 22.0 + (self.t * 2.1).sin() * 3.0 - hover);
        let k = (dt * 3.2).min(1.0);
        self.taper.0 += (gx - self.taper.0) * k;
        self.taper.1 += (gy - self.taper.1) * k;
        self.taper_call = (self.taper_call - dt).max(0.0);
    }

    // ------------------------------------------------------------ hints

    fn hint_text(&self, id: &str) -> String {
        let jump = self.key("SPACE", "A");
        let act = self.key("E", "X");
        let spark = self.key("F", "Y OR RT");
        match id {
            "move" => format!("{}: RUN", self.key("A / D OR ARROWS", "LEFT STICK")),
            "jump" => format!("{jump}: JUMP. HOLD FOR HEIGHT, TAP FOR A HOP"),
            "light" => format!("{act}: LIGHT THE LAMP. LIT LAMPS REFILL YOUR FLAME"),
            "flame" => "YOUR FLAME DRAINS IN THE DARK. STAND IN LAMPLIGHT TO REFILL".to_string(),
            "hush" => "THE HUSH FEAR LIGHT. LIGHT A LAMP NEAR THEM, OR HOLD YOUR WICK CLOSE".to_string(),
            "glide" => format!("HOLD {jump} IN THE AIR: TAPER LIFTS YOU"),
            "spark" => format!("{spark}: THROW A SPARK. IT LIGHTS FAR LAMPS AND STINGS THE HUSH"),
            "ladder" => format!("{}: CLIMB THE LADDER", self.key("W / S OR UP / DOWN", "STICK UP / DOWN")),
            "drop" => format!("{} + {jump}: DROP THROUGH PLANKS", self.key("S / DOWN", "STICK DOWN")),
            "lever" => format!("{act}: PULL THE LEVER. COLOURS MATCH THE DOORS"),
            "wall" => format!("PRESS INTO PALE-PEGGED BRICK, THEN {jump} TO KICK OFF"),
            "boss" => "LIGHT EVERY LANTERN AND KEEP THEM ALL BURNING AT ONCE. STAND NEAR ONE TO GUARD IT".to_string(),
            "talk" => format!("{act}: TALK"),
            "note" => format!("{act}: READ"),
            "vent" => "STEAM LIFTS YOU WHILE IT BLOWS. WAIT FOR THE GUST".to_string(),
            "awning" => "AWNINGS BOUNCE. LAND ON ONE FROM HIGH FOR A BIGGER LEAP".to_string(),
            "pause" => format!("{}: PAUSE. THE LEDGER ({}) HOLDS YOUR MAP. STUCK? PAUSE, THEN BACK TO LAST LAMP", self.key("ESC", "START"), self.key("M", "VIEW")),
            _ => String::new(),
        }
    }

    fn near_tile(&self, tile: crate::level::Tile, rx: i32, ry: i32) -> bool {
        let (tx, ty) = ((self.sim.p.x / T as f32).floor() as i32, ((self.sim.p.y - 6.0) / T as f32).floor() as i32);
        for dy in -ry..=ry {
            for dx in -rx..=rx {
                if self.sim.lv.tile(tx + dx, ty + dy) == tile {
                    return true;
                }
            }
        }
        false
    }

    fn update_hints(&mut self, dt: f32, inp: &Input) {
        if !self.save.hints_on {
            self.hint = None;
            return;
        }
        if let Some(h) = &mut self.hint {
            h.t -= dt;
            let dismiss = inp.pressed(Key::Back);
            let done = match h.id {
                "move" => self.moved > 30.0,
                "jump" => inp.pressed(Key::Jump),
                "light" => self.sim.interact_target().map_or(true, |i| !matches!(i, Interact::Lamp(_))),
                _ => false,
            };
            if h.t <= 0.0 || dismiss || done {
                let id = h.id;
                self.save.hints.insert(id.to_string());
                self.hint = None;
            }
            return;
        }
        let s = &self.sim;
        let lv = s.lv.index;
        let tgt = s.interact_target();
        let unseen = |id: &str| !self.save.hints.contains(id);
        let cand: Option<&'static str> = if lv == 0 && unseen("move") && s.t > 1.2 && self.moved < 6.0 {
            Some("move")
        } else if lv == 0 && unseen("jump") && s.p.x > 11.0 * 8.0 && s.p.x < 17.0 * 8.0 && s.p.on_ground {
            Some("jump")
        } else if matches!(tgt, Some(Interact::Lamp(_))) && unseen("light") {
            Some("light")
        } else if matches!(tgt, Some(Interact::Talk(_))) && unseen("talk") {
            Some("talk")
        } else if matches!(tgt, Some(Interact::Note(_))) && unseen("note") {
            Some("note")
        } else if matches!(tgt, Some(Interact::Lever(_))) && unseen("lever") {
            Some("lever")
        } else if s.p.flame < 62.0 && s.light_at(s.p.x, s.p.y - 8.0) < 0.05 && unseen("flame") && s.t > 6.0 {
            Some("flame")
        } else if (s.creepers.iter().any(|c| c.alive && (c.x - s.p.x).abs() < 120.0 && (c.y - s.p.y).abs() < 40.0) || s.wisps.iter().any(|w| w.alive && (w.x - s.p.x).abs() < 120.0)) && unseen("hush") {
            Some("hush")
        } else if s.ab.glide && !s.p.on_ground && s.p.vy > 40.0 && unseen("glide") {
            Some("glide")
        } else if s.ab.spark && unseen("spark") && s.t > 3.0 && s.lv.index == 2 {
            Some("spark")
        } else if s.ab.wall && unseen("wall") && s.p.wall != 0.0 {
            Some("wall")
        } else if self.near_tile(crate::level::Tile::Ladder, 1, 1) && unseen("ladder") {
            Some("ladder")
        } else if self.near_tile(crate::level::Tile::Vent, 3, 3) && unseen("vent") {
            Some("vent")
        } else if self.near_tile(crate::level::Tile::Bounce, 2, 2) && unseen("awning") {
            Some("awning")
        } else if self.boss_note && unseen("boss") {
            Some("boss")
        } else if lv == 0 && unseen("drop") && s.p.on_ground && self.sim.lv.tile((s.p.x / 8.0) as i32, (s.p.y / 8.0) as i32) == crate::level::Tile::OneWay {
            Some("drop")
        } else if lv == 0 && unseen("pause") && s.lit_count() >= 3 {
            Some("pause")
        } else {
            None
        };
        if let Some(id) = cand {
            self.hint = Some(HintShow { id, t: 6.5 });
            self.sfx.push(Sfx::Taper);
        }
    }

    // ------------------------------------------------------------ drawing

    pub fn render(&mut self, c: &mut PixelCanvas) {
        c.blend = BlendMode::Replace;
        match self.phase.clone() {
            Phase::Boot(t) => self.draw_boot(c, t),
            Phase::Title { sel } => self.draw_title(c, sel),
            Phase::Slots { sel, confirm } => self.draw_slots(c, sel, confirm),
            Phase::Controls { .. } => {
                self.draw_backdrop(c);
                self.draw_controls(c);
            }
            Phase::Endings => {
                self.draw_backdrop(c);
                self.draw_endings(c);
            }
            Phase::Intro { page, t } => self.draw_intro(c, page, t),
            Phase::Card { t } => {
                self.draw_world(c);
                self.draw_card(c, t);
            }
            Phase::Play => {
                self.draw_world(c);
                self.draw_hud(c);
            }
            Phase::Talk => {
                self.draw_world(c);
                self.draw_hud(c);
                self.draw_talk(c);
            }
            Phase::Note { title, text } => {
                self.draw_world(c);
                self.draw_hud(c);
                self.draw_note(c, &title, &text);
            }
            Phase::Pause { sel } => {
                self.draw_world(c);
                self.draw_hud(c);
                self.draw_pause(c, sel);
            }
            Phase::Ledger { tab, street } => {
                self.draw_backdrop(c);
                self.draw_ledger(c, tab, street);
            }
            Phase::StreetEnd { t } => {
                self.draw_world(c);
                self.draw_street_end(c, t);
            }
            Phase::Ending { page, t } => self.draw_ending(c, page, t),
            Phase::Epilogue { t } => self.draw_epilogue(c, t),
        }
        if self.fade > 0.0 {
            c.blend = BlendMode::Alpha;
            c.fill_rect(0, 0, W, H, [0, 0, 8, (self.fade.min(1.0) * 255.0) as u8]);
            c.blend = BlendMode::Replace;
        }
    }

    fn view(&self) -> View {
        let shake = if self.shake > 0.0 { (((self.t * 90.0).sin() * 2.0 * self.shake) as i32, ((self.t * 71.0).cos() * 1.5 * self.shake) as i32) } else { (0, 0) };
        View {
            cam_x: self.cam.0 as i32 + shake.0,
            cam_y: self.cam.1 as i32 + shake.1,
            t: self.t,
            dawn: self.dawn(),
            city_lit: self.city_lit(),
            taper: self.taper,
            taper_big: self.sim.p.gliding,
            shake,
            lit_flash: self.lit_flash,
            level: self.sim.lv.index,
            progress: self.level_progress(),
        }
    }

    fn draw_world(&mut self, c: &mut PixelCanvas) {
        let v = self.view();
        world::draw(c, &self.sim, &v);
    }

    /// A night-street picture for menus: the skyline and the dark Great Lamp.
    fn draw_backdrop(&mut self, c: &mut PixelCanvas) {
        c.clear(NIGHT);
        let st = art::style("cobbler");
        for y in 0..H {
            let f = y as f32 / H as f32;
            c.hline(0, W - 1, y, lerp_c(st.sky_top, st.sky_bot, f.powf(1.4)));
        }
        for i in 0..70 {
            let x = (art::hash(i, 1, 5) % W as u32) as i32;
            let y = (art::hash(i, 2, 5) % 120) as i32;
            let b = (110.0 + 90.0 * ((self.t * 1.2 + i as f32).sin() * 0.5 + 0.5)) as u8;
            c.set(x, y, [b, b, b, 255]);
        }
        self.draw_skyline_menu(c);
        c.blend = BlendMode::Alpha;
        c.fill_rect(0, 0, W, H, [4, 5, 14, 120]);
        c.blend = BlendMode::Replace;
    }

    fn draw_skyline_menu(&self, c: &mut PixelCanvas) {
        let cols = [art::style("cobbler").far[0], art::style("cobbler").far[1], art::style("cobbler").far[2]];
        for (layer, base) in [(0usize, 150), (1, 175), (2, 205)] {
            let mut x = -20;
            let mut i = 0;
            while x < W {
                let h = 24 + (art::hash(i, 1, 100 + layer as u32) % (50 + layer as u32 * 10)) as i32;
                let w = 16 + (art::hash(i, 2, 100 + layer as u32) % 22) as i32;
                c.fill_rect(x, base - h, w, h + 60, cols[layer]);
                if art::hash(i, 3, 7 + layer as u32) % 3 == 0 {
                    c.polygon(&[(x - 1, base - h), (x + w / 2, base - h - 9), (x + w, base - h)], cols[layer]);
                }
                if layer > 0 {
                    for wy in (base - h + 5..base - 4).step_by(7) {
                        for wx in (x + 3..x + w - 3).step_by(6) {
                            let k = art::hf(wx + i, wy, 3);
                            let lit = ((self.t * 0.15 + k * 9.0).sin() > 0.55) && k < 0.3;
                            if lit {
                                c.fill_rect(wx, wy, 2, 3, lerp_c(cols[layer], AMBER, 0.7));
                            }
                        }
                    }
                }
                x += w + 2;
                i += 1;
            }
        }
        // The Great Lamp: dark, with the Hush's eyes.
        c.polygon(&[(250, 214), (320, 96), (390, 214)], art::style("cobbler").far[2]);
        c.fill_rect(318, 70, 4, 28, art::style("cobbler").far[2]);
        c.fill_rect(312, 52, 16, 18, art::style("cobbler").far[2]);
        c.fill_rect(314, 56, 12, 10, lerp_c(INK, AMBER, 0.05 + 0.03 * (self.t * 2.0).sin()));
    }

    fn draw_boot(&mut self, c: &mut PixelCanvas, t: f32) {
        c.clear(INK);
        let a = (t / 1.2).min(1.0) * (1.0 - ((t - 2.4) / 0.8).clamp(0.0, 1.0));
        // One small flame: the studio mark.
        let (cx, cy) = (W / 2, H / 2 - 8);
        c.blend = BlendMode::Additive;
        c.fill_circle(cx, cy, 20, [(14.0 * a) as u8, (9.0 * a) as u8, (2.0 * a) as u8, 255]);
        c.fill_circle(cx, cy, 8, [(50.0 * a) as u8, (32.0 * a) as u8, (8.0 * a) as u8, 255]);
        c.blend = BlendMode::Replace;
        c.fill_rect(cx - 1, cy - 4, 3, 7, scale_c(AMBER_HI, a));
        c.set(cx, cy - 6, scale_c(AMBER_HI, a));
        ui::centered(c, cy + 24, "A DUST ENGINE GAME", scale_c(MID, a));
    }

    fn draw_title(&mut self, c: &mut PixelCanvas, sel: usize) {
        self.draw_backdrop(c);
        // Lamps come on, one by one, along the front of the screen.
        let n = 12;
        for k in 0..n {
            let x = 16 + k * 32;
            let phase = (self.t * 0.5 - k as f32 * 0.35).rem_euclid(14.0);
            let lit = phase < 9.0 && self.t > k as f32 * 0.25;
            art::lamp(c, x, 205, false, if lit { 1.0 } else { 0.0 }, self.t + k as f32, &art::style("cobbler"));
            if lit {
                c.blend = BlendMode::Additive;
                c.fill_circle(x + 4, 205 - 21, 24, [22, 14, 4, 255]);
                c.fill_circle(x + 4, 205 - 21, 10, [40, 26, 8, 255]);
                c.blend = BlendMode::Replace;
            }
        }
        c.fill_rect(0, 206, W, 10, hex_t(0x10122A));
        ui::big_centered(c, 34, "NIGHTWICK", AMBER_HI, 4);
        ui::centered(c, 72, "A LAMPLIGHTER, A MOTH, AND ONE LONG NIGHT", MID);
        let items: Vec<String> = TITLE_ITEMS.iter().map(|s| s.to_string()).collect();
        ui::menu(c, 100, &items, sel, self.t);
        let hint = format!("{}: CHOOSE   {}: SELECT", self.key("UP / DOWN", "STICK"), self.key("ENTER", "A"));
        ui::centered(c, 196 - 12, &hint, DIM);
        // Taper drifts across the title.
        let tx = (self.t * 20.0) as i32 % (W + 40) - 20;
        art::taper(c, tx, 150 + ((self.t * 1.6).sin() * 8.0) as i32, self.t, false);
        let n = self.endings_seen.len();
        if n > 0 {
            c.text(6, 4, &format!("ENDINGS {n}/4"), DIM);
        }
    }

    fn draw_slots(&mut self, c: &mut PixelCanvas, sel: usize, confirm: u8) {
        self.draw_backdrop(c);
        ui::centered(c, 18, "CHOOSE A NIGHT", AMBER_HI);
        let infos = self.store.as_ref().map(|s| s.infos()).unwrap_or_default();
        for i in 0..SLOTS as usize {
            let y = 46 + i as i32 * 44;
            let used = infos.iter().find(|x| x.slot == i as u32 + 1);
            ui::panel(c, 52, y, W - 104, 36);
            if i == sel {
                c.rect(52, y, W - 104, 36, AMBER);
            }
            c.text(62, y + 6, &format!("SLOT {}", i + 1), if i == sel { AMBER_HI } else { MID });
            match used {
                Some(u) => {
                    c.text(62, y + 18, &u.label, PALE);
                }
                None => {
                    c.text(62, y + 18, "EMPTY. A NEW NIGHT BEGINS AT DUSK", DIM);
                }
            }
        }
        let used_sel = infos.iter().any(|x| x.slot == sel as u32 + 1);
        let msg = if confirm == 2 {
            format!("{}: REALLY ERASE THIS SLOT?   {}: NO", self.key("ENTER", "A"), self.key("BACKSPACE", "B"))
        } else if used_sel {
            format!("{}: CONTINUE   {}: ERASE   {}: BACK", self.key("ENTER", "A"), self.key("TAB", "Y"), self.key("BACKSPACE", "B"))
        } else {
            format!("{}: NEW GAME   {}: BACK", self.key("ENTER", "A"), self.key("BACKSPACE", "B"))
        };
        ui::centered(c, 190, &msg, if confirm == 2 { EMBER } else { MID });
    }

    fn draw_controls(&mut self, c: &mut PixelCanvas) {
        ui::panel(c, 28, 16, W - 56, H - 32);
        ui::centered(c, 24, "CONTROLS", AMBER_HI);
        let rows: [(&str, &str, &str); 12] = [
            ("RUN", "A / D, ARROWS", "LEFT STICK / D-PAD"),
            ("JUMP / GLIDE", "SPACE", "A"),
            ("LIGHT / TALK / READ", "E", "X"),
            ("SPARK", "F", "Y OR RT"),
            ("CLIMB", "W / S", "STICK UP / DOWN"),
            ("DROP THROUGH PLANK", "S + SPACE", "DOWN + A"),
            ("CALL TAPER", "C", "L3 (PRESS LEFT STICK)"),
            ("LEDGER", "M", "VIEW"),
            ("PAUSE", "ESC", "START"),
            ("MENUS", "ARROWS, ENTER", "D-PAD, A"),
            ("BACK / SKIP HINT", "BACKSPACE", "B"),
            ("LEDGER PAGE", "Q / E", "LB / RB"),
        ];
        c.text(40, 40, "ACTION", DIM);
        c.text(168, 40, "KEYBOARD", DIM);
        c.text(268, 40, "CONTROLLER", DIM);
        for (i, (a, k, p)) in rows.iter().enumerate() {
            let y = 54 + i as i32 * 12;
            c.text(40, y, a, MID);
            c.text(168, y, k, PALE);
            c.text(268, y, p, if self.pad { AMBER_HI } else { PALE });
        }
        ui::centered(c, 202 - 22, "THE FLAME DRAINS IN THE DARK AND REFILLS IN LAMPLIGHT.", DIM);
        ui::centered(c, 202 - 12, &self.key("ANY KEY: BACK", "ANY BUTTON: BACK"), DIM);
    }

    fn draw_endings(&mut self, c: &mut PixelCanvas) {
        ui::panel(c, 40, 20, W - 80, H - 40);
        ui::centered(c, 28, "ENDINGS", AMBER_HI);
        let hints = [
            ("every_window", "EVERY WINDOW", "Return what was given. Share the light."),
            ("dawn", "THE KEEPER", "Light the Great Lamp and keep it."),
            ("blue_hour", "THE BLUE HOUR", "Leave the Lamp dark."),
            ("warden", "THE WARDEN'S LAMP", "Hand the pole to someone else."),
        ];
        for (i, (k, name, hint)) in hints.iter().enumerate() {
            let y = 52 + i as i32 * 32;
            let seen = self.endings_seen.contains(*k);
            c.text(58, y, if seen { name } else { "???" }, if seen { AMBER_HI } else { DIM });
            c.text(58, y + 12, if seen { hint } else { "NOT YET SEEN" }, if seen { MID } else { DIM });
        }
        ui::centered(c, 190, &self.key("ANY KEY: BACK", "ANY BUTTON: BACK"), DIM);
    }

    fn draw_intro(&mut self, c: &mut PixelCanvas, page: usize, t: f32) {
        self.draw_backdrop(c);
        // Lamps going out across the skyline as the pages turn.
        let a = (t / 0.8).min(1.0);
        c.blend = BlendMode::Alpha;
        c.fill_rect(0, 0, W, H, [2, 3, 10, (60.0 + 80.0 * page as f32 / INTRO.len() as f32) as u8]);
        c.blend = BlendMode::Replace;
        let lines = wrap(INTRO[page.min(INTRO.len() - 1)], 52);
        let y0 = 84 - lines.len() as i32 * 5;
        for (i, l) in lines.iter().enumerate() {
            ui::centered(c, y0 + i as i32 * 12, l, scale_c(PALE, a));
        }
        let prompt = format!("{}", self.key("ENTER", "A"));
        ui::centered(c, 186, &prompt, if (self.t * 2.0) as i32 % 2 == 0 { MID } else { DIM });
    }

    fn draw_card(&mut self, c: &mut PixelCanvas, t: f32) {
        let a = ((t / 0.5).min(1.0) * (1.0 - ((t - 3.0) / 0.6).clamp(0.0, 1.0))).clamp(0.0, 1.0);
        c.blend = BlendMode::Alpha;
        c.fill_rect(0, 0, W, H, [3, 4, 12, (a * 200.0) as u8]);
        c.blend = BlendMode::Replace;
        let lv = &self.sim.lv;
        let n = lv.index + 1;
        ui::centered(c, 70, &format!("STREET {n} OF {STREET_COUNT}"), scale_c(MID, a));
        ui::big_centered(c, 86, &lv.name.to_uppercase(), scale_c(AMBER_HI, a), 2);
        ui::centered(c, 112, &lv.sub, scale_c(PALE, a));
        ui::centered(c, 132, &lv.clock, scale_c(DIM, a));
        ui::centered(c, 150, &format!("LIGHT {} OF {} LAMPS TO OPEN THE DAWN GATE", lv.need, lv.lamps.len()), scale_c(MID, a));
    }

    fn draw_hud(&mut self, c: &mut PixelCanvas) {
        let s = &self.sim;
        // Flame meter.
        let f = s.p.flame / 100.0;
        ui::panel(c, 4, 4, 98, 17);
        ui::lantern_icon(c, 9, 7, f.clamp(0.0, 1.0).max(0.1), self.t);
        let col = if f < 0.25 { if (self.t * 8.0) as i32 % 2 == 0 { EMBER } else { AMBER } } else { AMBER };
        ui::bar(c, 22, 9, 76, 7, f, col, hex_t(0x0E1128));
        // Lamps lit.
        let lit = s.lit_count();
        let need = s.lv.need;
        let total = s.lamps.len();
        ui::panel(c, W - 112, 4, 108, 29);
        c.text(W - 106, 8, &format!("LAMPS {lit}/{total}"), if s.gate_open { AMBER_HI } else { PALE });
        c.text(W - 106, 18, &if s.gate_open { "DAWN GATE OPEN".to_string() } else { format!("{need} OPEN THE GATE") }, if s.gate_open { AMBER } else { MID });
        let clock = self.clock_text();
        c.text_right(W - 8, 36, &clock, DIM);
        // Boss lanterns.
        if let Some(b) = &s.boss {
            if b.active && !b.beaten {
                let n = b.arena.len() as i32;
                let x0 = W / 2 - n * 5;
                ui::panel(c, x0 - 8, 4, n * 10 + 14, 22);
                for (k, &i) in b.arena.iter().enumerate() {
                    let lit = s.lamps[i].lit;
                    c.fill_rect(x0 + k as i32 * 10, 9, 6, 8, if lit { AMBER } else { hex_t(0x20244A) });
                }
                if b.held > 0.0 {
                    ui::bar(c, x0 - 2, 20, n * 10 + 2, 3, b.held / 3.0, AMBER_HI, hex_t(0x0E1128));
                }
            }
        }
        // Interact prompt.
        if matches!(self.phase, Phase::Play) {
            if let Some(i) = s.interact_target() {
                let (label, x, y) = match i {
                    Interact::Lamp(l) => {
                        let (lx, ly) = s.lamp_pos(l);
                        ("LIGHT", lx, ly - 12.0)
                    }
                    Interact::Talk(p) => ("TALK", s.lv.people[p].tx as f32 * 8.0 + 4.0, s.lv.people[p].ty as f32 * 8.0 - 12.0),
                    Interact::Note(n) => ("READ", s.lv.notes[n].0.tx as f32 * 8.0 + 4.0, s.lv.notes[n].0.ty as f32 * 8.0 - 12.0),
                    Interact::Lever(l) => ("PULL", s.lv.levers[l].tx as f32 * 8.0 + 4.0, s.lv.levers[l].ty as f32 * 8.0 - 6.0),
                };
                let k = self.key("E", "X");
                let text = format!("{k} {label}");
                let w = PixelCanvas::text_width(&text) + 6;
                let (sx, sy) = (x as i32 - self.cam.0 as i32 - w / 2, y as i32 - self.cam.1 as i32 - ((self.t * 4.0).sin() * 1.5) as i32);
                ui::panel(c, sx, sy, w, 11);
                c.text(sx + 3, sy + 2, &text, AMBER_HI);
            }
        }
        // Toasts.
        for (i, t) in self.toasts.iter().enumerate() {
            let a = (t.t / 0.5).min(1.0);
            let y = 160 + i as i32 * 12;
            let w = PixelCanvas::text_width(&t.text) + 10;
            c.blend = BlendMode::Alpha;
            c.fill_rect((W - w) / 2, y - 2, w, 11, [6, 8, 24, (a * 210.0) as u8]);
            c.blend = BlendMode::Replace;
            ui::centered(c, y, &t.text, scale_c(AMBER_HI, a));
        }
        // Tutorial hint from Taper.
        if let Some(h) = &self.hint {
            let text = self.hint_text(h.id);
            let lines = wrap(&text, 50);
            let w = lines.iter().map(|l| PixelCanvas::text_width(l)).max().unwrap_or(0) + 20;
            let hgt = lines.len() as i32 * 10 + 8;
            let x = (W - w) / 2;
            let y = 34;
            ui::panel(c, x, y, w, hgt);
            art::taper(c, x + 7, y + hgt / 2, self.t, false);
            for (i, l) in lines.iter().enumerate() {
                c.text(x + 14, y + 4 + i as i32 * 10, l, PALE);
            }
            c.text(x + w - 6 * 4 - 2, y + hgt + 2, &self.key("BKSP", "B"), DIM);
        }
    }

    fn draw_talk(&mut self, c: &mut PixelCanvas) {
        let Some(r) = &self.runner else { return };
        let v = r.view(&self.story.talk, 1);
        let h = if v.choices.is_empty() { 52 } else { 52 + v.choices.len() as i32 * 12 };
        let y = H - h - 6;
        ui::panel(c, 12, y, W - 24, h);
        if !v.speaker.is_empty() {
            let col = match v.speaker.as_str() {
                "IONE" => AMBER_HI,
                "MARROW" | "VANE" => HUSH,
                "QUILL" => AMBER,
                _ => MOTH,
            };
            c.fill_rect(18, y - 6, PixelCanvas::text_width(&v.speaker) + 10, 11, hex_t(0x10143A));
            c.rect(18, y - 6, PixelCanvas::text_width(&v.speaker) + 10, 11, DIM);
            c.text(23, y - 4, &v.speaker, col);
        }
        let full: String = v.text.chars().take(v.visible).collect();
        let narr = v.speaker.is_empty();
        let lines = wrap(&v.text, 58);
        let shown = wrap(&full, 58);
        for (i, l) in shown.iter().enumerate() {
            let _ = &lines;
            c.text(20, y + 8 + i as i32 * 10, l, if narr { MID } else { PALE });
        }
        if v.choices.is_empty() {
            if v.line_done {
                ui::dots_wave(c, y + h - 10, self.t);
            }
        } else {
            for (i, ch) in v.choices.iter().enumerate() {
                let cy = y + 38 + i as i32 * 12;
                let on = i == v.cursor;
                if on {
                    c.text(20, cy, ">", AMBER);
                }
                c.text(30, cy, ch, if on { AMBER_HI } else { MID });
            }
        }
    }

    fn draw_note(&mut self, c: &mut PixelCanvas, title: &str, text: &str) {
        let lines = wrap(text, 50);
        let h = 30 + lines.len() as i32 * 10;
        let y = (H - h) / 2;
        ui::panel(c, 40, y, W - 80, h);
        c.text(50, y + 7, title, AMBER_HI);
        c.hline(50, W - 51, y + 17, DIM);
        for (i, l) in lines.iter().enumerate() {
            c.text(50, y + 22 + i as i32 * 10, l, PALE);
        }
        ui::dots_wave(c, y + h - 10, self.t);
    }

    fn draw_pause(&mut self, c: &mut PixelCanvas, sel: usize) {
        c.blend = BlendMode::Alpha;
        c.fill_rect(0, 0, W, H, [2, 3, 10, 140]);
        c.blend = BlendMode::Replace;
        ui::panel(c, 96, 22, W - 192, 168);
        ui::centered(c, 30, "PAUSED", AMBER_HI);
        let items = vec![
            "RESUME".to_string(),
            "STUCK? BACK TO LAST LAMP".to_string(),
            "LEDGER".to_string(),
            format!("HINTS: {}", if self.save.hints_on { "ON" } else { "OFF" }),
            format!("MUSIC: {}", if self.music_on { "ON" } else { "OFF" }),
            "CONTROLS".to_string(),
            "SAVE AND QUIT TO TITLE".to_string(),
            "QUIT GAME".to_string(),
        ];
        ui::menu(c, 48, &items, sel, self.t);
        ui::centered(c, 176, &self.clock_text(), DIM);
    }

    fn draw_ledger(&mut self, c: &mut PixelCanvas, tab: usize, street: usize) {
        ui::panel(c, 14, 10, W - 28, H - 20);
        let tabs = ["MAP", "KEPT EVENINGS"];
        for (i, t) in tabs.iter().enumerate() {
            let x = 26 + i as i32 * 96;
            c.text(x, 18, t, if i == tab { AMBER_HI } else { DIM });
            if i == tab {
                c.hline(x, x + PixelCanvas::text_width(t), 28, AMBER);
            }
        }
        c.text_right(W - 24, 18, &self.clock_text(), MID);
        if tab == 0 {
            // A path of seven lamps from the Row to the Hill.
            let pts: Vec<(i32, i32)> = (0..STREET_COUNT as i32).map(|i| (44 + i * 49, 118 - ((i as f32 * 0.9).sin() * 36.0) as i32 - i * 5)).collect();
            for w in pts.windows(2) {
                c.dotted_line(w[0].0, w[0].1, w[1].0, w[1].1, 3, DIM);
            }
            for (i, &(x, y)) in pts.iter().enumerate() {
                let lv = &self.levels[i];
                let lit_n = self.save.lit.get(&i).map_or(0, |v| v.len());
                let f = lit_n as f32 / lv.lamps.len().max(1) as f32;
                let done = self.save.done.contains(&i);
                art::lamp(c, x - 4, y + 6, false, if done { 1.0 } else { f.max(0.0) }, self.t, &art::style("cobbler"));
                c.blend = BlendMode::Additive;
                if f > 0.0 {
                    c.fill_circle(x, y - 14, (6.0 + 10.0 * f) as i32, [(40.0 * f) as u8, (26.0 * f) as u8, 6, 255]);
                }
                c.blend = BlendMode::Replace;
                let name = STREETS[i];
                let short: String = name.split(' ').last().unwrap_or("").to_string();
                c.text(x - PixelCanvas::text_width(&short) / 2, y + 18, &short, if i == self.sim.lv.index { AMBER_HI } else { MID });
                c.text(x - 9, y + 28, &format!("{lit_n}/{}", lv.lamps.len()), if done { AMBER } else { DIM });
                if i == self.sim.lv.index {
                    c.text(x - 3, y - 40, "v", AMBER_HI);
                }
            }
            let ev = self.save.evenings.len();
            c.text(26, 168, &format!("LAMPS LIT {}   KEPT EVENINGS {ev}/{}   GUTTERED {}", self.save.lamps_lit_total(), self.total_evenings(), self.save.gutters), MID);
            let mins = (self.save.play_secs / 60.0) as i32;
            c.text(26, 180, &format!("PLAYED {mins} MIN   THE DAWN BELL RINGS AT 5:48 AM"), DIM);
        } else {
            c.text(26, 34, STREETS[street], AMBER);
            for k in 0..4 {
                let y = 48 + k as i32 * 35;
                let got = self.save.has_evening(street, k);
                match (got, self.story.evening(street, k)) {
                    (true, Some(e)) => {
                        c.text(26, y, &e.title.to_uppercase(), EVENING);
                        for (i, l) in wrap(&e.text, 56).iter().take(2).enumerate() {
                            c.text(26, y + 10 + i as i32 * 9, l, MID);
                        }
                    }
                    _ => {
                        c.text(26, y, "???", DIM);
                        c.text(26, y + 10, "NOT YET FOUND. THEY GLOW PINK IN THE DARK.", DIM);
                    }
                }
            }
        }
        let help = format!("{}: PAGE   {}/{}: STREET   {}: BACK", self.key("Q / E", "LB / RB"), self.key("LEFT", "D-PAD"), self.key("RIGHT", ""), self.key("BACKSPACE", "B"));
        ui::centered(c, H - 22, &help, DIM);
    }

    fn draw_street_end(&mut self, c: &mut PixelCanvas, t: f32) {
        let a = (t / 0.8).min(1.0);
        c.blend = BlendMode::Alpha;
        c.fill_rect(0, 0, W, H, [3, 4, 12, (a * 170.0) as u8]);
        c.blend = BlendMode::Replace;
        let lv = &self.sim.lv;
        ui::panel(c, 84, 40, W - 168, 126);
        ui::centered(c, 50, &format!("{} IS LIT", lv.name.to_uppercase()), AMBER_HI);
        let lit = self.sim.lit_count();
        let evs = self.sim.evenings_count();
        c.text(104, 74, &format!("LAMPS BURNING    {lit} / {}", lv.lamps.len()), PALE);
        c.text(104, 88, &format!("KEPT EVENINGS    {evs} / {}", lv.evenings.len()), EVENING);
        c.text(104, 102, &format!("GUTTERED         {}", self.sim.gutters), MID);
        c.text(104, 116, &format!("THE CITY         {}% LIT", (self.city_lit() * 100.0) as i32), MID);
        c.text(104, 130, &format!("THE CLOCK        {}", self.clock_text()), DIM);
        if t > 1.2 {
            ui::centered(c, 148, &format!("{}: ON TO THE NEXT STREET", self.key("ENTER", "A")), if (self.t * 2.0) as i32 % 2 == 0 { MID } else { DIM });
        }
    }

    fn draw_ending(&mut self, c: &mut PixelCanvas, page: usize, t: f32) {
        let key = self.ending_key.clone();
        let e = &self.story.talk.endings[self.ending_id];
        let (top, bot) = match key.as_str() {
            "every_window" => (hex_t(0x2A2A70), hex_t(0xFFC890)),
            "dawn" => (hex_t(0x30306E), hex_t(0xFFD890)),
            "blue_hour" => (hex_t(0x0A1030), hex_t(0x3A4C88)),
            "warden" => (hex_t(0x140A28), hex_t(0x6A4A88)),
            _ => (hex_t(0x10143A), hex_t(0x4A5090)),
        };
        for y in 0..H {
            c.hline(0, W - 1, y, lerp_c(top, bot, (y as f32 / H as f32).powf(1.2)));
        }
        // A sun, or its absence.
        let rise = (page as f32 / e.lines.len().max(1) as f32).clamp(0.0, 1.0);
        if key != "warden" {
            let sy = 170 - (rise * 70.0) as i32;
            c.blend = BlendMode::Additive;
            c.fill_circle(W / 2, sy, 40, [30, 20, 6, 255]);
            c.fill_circle(W / 2, sy, 16, [80, 56, 16, 255]);
            c.blend = BlendMode::Replace;
            c.fill_circle(W / 2, sy, 9, hex_t(0xFFE8B0));
        }
        // The city, with windows by ending.
        self.draw_skyline_menu(c);
        let glow = match key.as_str() {
            "every_window" => 1.0,
            "dawn" => 0.8,
            "blue_hour" => 0.25,
            _ => 0.5,
        };
        c.blend = BlendMode::Additive;
        for k in 0..60 {
            let x = (art::hash(k, 1, 9) % W as u32) as i32;
            let y = 130 + (art::hash(k, 2, 9) % 70) as i32;
            if art::hf(k, 3, 9) < glow {
                c.fill_rect(x, y, 2, 3, [90, 60, 20, 255]);
            }
        }
        c.blend = BlendMode::Replace;
        if page == 0 {
            let a = (t / 1.0).min(1.0);
            ui::big_centered(c, 66, &e.title, scale_c(AMBER_HI, a), 3);
            ui::centered(c, 100, &format!("ENDING {} OF 4", [ "every_window", "dawn", "blue_hour", "warden"].iter().position(|k| *k == key).map_or(0, |i| i + 1)), scale_c(MID, a));
        } else {
            let lines = wrap(&e.lines[(page - 1).min(e.lines.len() - 1)], 56);
            let a = (t / 0.8).min(1.0);
            ui::panel(c, 30, 66, W - 60, lines.len() as i32 * 11 + 18);
            for (i, l) in lines.iter().enumerate() {
                c.text(40, 74 + i as i32 * 11, l, scale_c(PALE, a));
            }
        }
    }

    fn draw_epilogue(&mut self, c: &mut PixelCanvas, t: f32) {
        self.draw_backdrop(c);
        let a = (t / 1.0).min(1.0);
        ui::panel(c, 70, 24, W - 140, 156);
        ui::centered(c, 34, "THE NIGHT IS OVER", scale_c(AMBER_HI, a));
        let rows = [
            format!("LAMPS LIT          {} / {}", self.save.lamps_lit_total(), self.total_lamps()),
            format!("KEPT EVENINGS      {} / {}", self.save.evenings.len(), self.total_evenings()),
            format!("TIMES GUTTERED     {}", self.save.gutters),
            format!("TIME               {} MIN", (self.save.play_secs / 60.0) as i32),
            format!("ENDINGS SEEN       {} / 4", self.endings_seen.len()),
        ];
        for (i, r) in rows.iter().enumerate() {
            c.text(88, 58 + i as i32 * 14, r, scale_c(PALE, a));
        }
        let tip = match self.ending_key.as_str() {
            "every_window" => "YOU GAVE IT ALL BACK. THERE IS NO BETTER NIGHT.",
            _ => "MORE EVENINGS AND KINDER CHOICES OPEN ANOTHER ENDING.",
        };
        for (i, l) in wrap(tip, 44).iter().enumerate() {
            c.text(88, 136 + i as i32 * 10, l, scale_c(MID, a));
        }
        if t > 1.0 {
            ui::centered(c, 160, &format!("{}: TITLE", self.key("ENTER", "A")), if (self.t * 2.0) as i32 % 2 == 0 { MID } else { DIM });
        }
    }
}

fn hex_t(v: u32) -> dust_engine::pixel::Color {
    dust_engine::pixel::hex(v)
}

const INTRO: [&str; 4] = [
    "HALLOWAY. A CITY OF FORTY THOUSAND LAMPS, EVERY ONE LIT BY HAND, EVERY NIGHT, FOR TWO HUNDRED AND TWELVE YEARS.",
    "TONIGHT, AT DUSK, THE GREAT LAMP ON LANTERN HILL WENT OUT. THEN THE OTHERS FOLLOWED, STREET BY STREET.",
    "THERE ARE SEVEN STREETS BETWEEN COBBLER'S ROW AND THE HILL, AND ONE LAMPLIGHTER LEFT WITH A POLE, A FLAME, AND A MOTH.",
    "DAWN IS NINE HOURS AWAY. WHAT COMES WITH IT DEPENDS ON WHAT YOU LIGHT.",
];

#[cfg(test)]
pub fn level_dims(g: &Game) -> (i32, i32) {
    (g.sim.lv.w, g.sim.lv.h)
}
