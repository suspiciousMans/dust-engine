//! The whole game as a state machine: title, boot, a night, the report, the end.
//! Window-free, so tests can play it with scripted input.

use std::path::PathBuf;

use dust_engine::pixel::PixelCanvas;

use dust_engine::save::{SaveSlots, SlotError};

use crate::audio::Sfx;
use crate::input::{Input, Key};
use crate::kit::{self, Rect};
use crate::palette::*;
use crate::report::Report;
use crate::save::Save;
use crate::shift::{Shift, View};
use crate::story::Story;
use crate::title;

pub enum Phase {
    Title {
        sel: usize,
    },
    Boot(f32),
    Help,
    Shift(Box<Shift>),
    Report(Box<Report>),
    End {
        ending: Option<usize>,
        save: Save,
        time: f32,
        /// Epilogue page; the last page is the shift record.
        page: usize,
    },
}

pub struct Game {
    pub phase: Phase,
    pub story: Story,
    pub save: Save,
    /// The three save slots (engine `SaveSlots`) beside the legacy save file.
    slots: Option<SaveSlots>,
    /// The slot in play, 1..=SLOT_COUNT.
    pub slot: u32,
    seed: u64,
    pub quit: bool,
    pub time: f32,
    pause: Option<usize>,
    pub autoplay: bool,
    /// Scripted player (tests, demos): see `Shift::bot`.
    pub bot: Option<&'static str>,
    /// Screenshot aid: hold the dish just off its target.
    pub tune_demo: bool,
    /// Where `story/story.ron` is read from, for F5 reloads.
    pub story_root: Option<PathBuf>,
}

/// How many save slots the title offers.
pub const SLOT_COUNT: u32 = 3;

/// What the renderer should do to the CRT this frame.
#[derive(Clone, Copy, Default, Debug)]
pub struct Fx {
    pub tension: f32,
    pub glitch: f32,
    /// 0..1 swell of the CRT glow: the beacon pulse blooms the whole screen.
    pub bloom: f32,
}

impl Game {
    pub fn new(story: Story, save_path: Option<PathBuf>, seed: u64) -> Self {
        let slots = save_path.as_deref().map(|p| {
            let dir = p.parent().map(|d| d.join("slots")).unwrap_or_else(|| PathBuf::from("slots"));
            SaveSlots::new(dir, 1)
        });
        // An older single-file save becomes slot 1.
        if let (Some(s), Some(p)) = (&slots, save_path.as_deref()) {
            if !s.exists(1) {
                if let Some(old) = Save::read(p) {
                    if s.save(1, &Self::label(&old, 7), &old).is_ok() {
                        let _ = std::fs::rename(p, p.with_extension("ron.old"));
                    }
                }
            }
        }
        // Open the most recently written slot.
        let slot = slots
            .as_ref()
            .and_then(|s| s.list().into_iter().max_by_key(|i| i.saved_at_unix))
            .map(|i| i.slot.clamp(1, SLOT_COUNT))
            .unwrap_or(1);
        let save = slots
            .as_ref()
            .and_then(|s| Self::read_slot(s, slot))
            .unwrap_or_default();
        Self {
            slots,
            slot,
            phase: Phase::Title { sel: 0 },
            story,
            save,
            seed,
            quit: false,
            time: 0.0,
            pause: None,
            autoplay: false,
            bot: None,
            tune_demo: false,
            story_root: None,
        }
    }

    fn label(s: &Save, nights: usize) -> String {
        if s.night >= nights {
            format!("COMPLETE  CR {}", s.credits)
        } else {
            format!("NIGHT {:02}  CR {}", s.night + 1, s.credits)
        }
    }

    fn read_slot(slots: &SaveSlots, slot: u32) -> Option<Save> {
        match slots.load::<Save, _>(slot, |_, v| Ok(v)) {
            Ok(e) => Some(e.data),
            Err(SlotError::Empty(_)) => None,
            Err(e) => {
                log::error!("save slot {slot} unreadable ({e}); ignoring it");
                None
            }
        }
    }

    /// The saved game in `slot`, if any (tests, title screen).
    pub fn slot_save(&self, slot: u32) -> Option<Save> {
        self.slots.as_ref().and_then(|s| Self::read_slot(s, slot))
    }

    /// Writes `save` to the slot in play.
    fn persist(&self, save: &Save) {
        if let Some(s) = &self.slots {
            if let Err(e) = s.save(self.slot, &Self::label(save, self.story.night_count()), save) {
                log::error!("could not write save slot {}: {e}", self.slot);
            }
        }
    }

    /// Moves to the next slot, carrying what belongs to every playthrough.
    fn next_slot(&mut self) {
        self.slot = self.slot % SLOT_COUNT + 1;
        let endings = std::mem::take(&mut self.save.endings_seen);
        let slow = self.save.slow;
        self.save = self
            .slot_save(self.slot)
            .unwrap_or_default();
        self.save.endings_seen.extend(endings);
        self.save.slow = slow;
    }

    fn has_continue(&self) -> bool {
        self.save.night > 0 && self.save.night < self.story.night_count()
    }

    pub fn start_night(&mut self, night: usize) {
        let mut s = Shift::new(night, self.seed, &self.save, &self.story);
        s.autopilot = self.autoplay;
        s.bot = self.bot;
        self.phase = Phase::Shift(Box::new(s));
        self.pause = None;
    }

    /// Plays the nights before `night` with the scripted player (screenshots, tests),
    /// then starts that night with the player in control.
    pub fn fast_forward(&mut self, night: usize, choice: &'static str) {
        self.save = Save::default();
        for n in 0..night.min(self.story.night_count()) {
            let mut s = Shift::new(n, self.seed, &self.save, &self.story);
            s.autopilot = true;
            s.bot = Some(choice);
            while !s.done {
                s.update(0.05, &Input::default(), &self.story);
            }
            let mut r = Report::new(s.result(), &self.save, &self.story);
            // Write the first log entry, buy nothing, leave.
            r.update(0.0, &Input::with_pressed(&[Key::Enter]), &self.story);
            self.save = r.finish();
        }
        self.start_night(night);
    }

    pub fn fx(&self) -> Fx {
        match &self.phase {
            Phase::Shift(s) => Fx {
                tension: s.tension,
                glitch: (s.glitch / 0.6).min(1.0),
                bloom: s.pulse_flash.clamp(0.0, 1.0),
            },
            Phase::Title { .. } | Phase::Boot(_) | Phase::Help => Fx::default(),
            _ => Fx {
                tension: 0.15,
                glitch: 0.0,
                bloom: 0.0,
            },
        }
    }

    pub fn update(&mut self, dt: f32, input: &Input) -> Vec<Sfx> {
        self.time += dt;
        kit::set_pad_prompts(input.pad);
        let mut sfx = Vec::new();
        if input.pressed(Key::F5) {
            if let Some(root) = &self.story_root {
                self.story = Story::load(root);
                log::info!("story reloaded");
            }
        }
        let story = &self.story;
        let mut next: Option<Phase> = None;
        match &mut self.phase {
            Phase::Title { sel } => {
                let items =
                    title::items(
                        self.save.night > 0 && self.save.night < story.night_count(),
                        self.save.slow,
                        self.slot,
                    );
                let n = items.len();
                if input.pressed(Key::Down) {
                    *sel = (*sel + 1) % n;
                    sfx.push(Sfx::Select);
                }
                if input.pressed(Key::Up) {
                    *sel = (*sel + n - 1) % n;
                    sfx.push(Sfx::Select);
                }
                if let Some(m) = input.mouse {
                    if input.mouse_moved || input.click {
                        if let Some(i) = (0..n).find(|i| title::row_rect(*i).contains(m)) {
                            *sel = i;
                        }
                    }
                }
                let click_row = input.click
                    && input
                        .mouse
                        .is_some_and(|m| (0..n).any(|i| title::row_rect(i).contains(m)));
                if input.pressed(Key::Enter) || input.pressed(Key::Space) || click_row {
                    sfx.push(Sfx::Confirm);
                    match items[*sel].as_str() {
                        "CONTINUE" => next = Some(Phase::Boot(2.6)),
                        "NEW SHIFT" => {
                            self.save = Save {
                                endings_seen: std::mem::take(&mut self.save.endings_seen),
                                slow: self.save.slow,
                                ..Save::default()
                            };
                            next = Some(Phase::Boot(0.0));
                        }
                        "CONTROLS" => next = Some(Phase::Help),
                        "PACE: NORMAL" | "PACE: SLOW" => {
                            self.save.slow = !self.save.slow;
                            let s = self.save.clone();
                            self.persist(&s);
                        }
                        s if s.starts_with("SLOT") => {
                            self.next_slot();
                        }
                        _ => self.quit = true,
                    }
                }
            }
            Phase::Help => {
                if input.pressed(Key::Enter)
                    || input.pressed(Key::Esc)
                    || input.pressed(Key::Space)
                    || input.click
                {
                    sfx.push(Sfx::Confirm);
                    next = Some(Phase::Title { sel: 0 });
                }
            }
            Phase::Boot(t) => {
                let was = *t;
                *t += dt;
                if (was * 7.0) as i32 != (*t * 7.0) as i32 && *t < 5.0 {
                    sfx.push(Sfx::Key);
                }
                if *t > 5.2 || (input.any() && *t > 0.6) {
                    let n = self.save.night.min(story.night_count() - 1);
                    sfx.push(Sfx::Boot);
                    let mut s = Shift::new(n, self.seed, &self.save, &self.story);
                    s.autopilot = self.autoplay;
                    s.bot = self.bot;
                    next = Some(Phase::Shift(Box::new(s)));
                }
            }
            Phase::Shift(shift) => {
                if let Some(sel) = &mut self.pause {
                    if input.pressed(Key::Down) || input.pressed(Key::Up) {
                        *sel = 1 - *sel;
                        sfx.push(Sfx::Select);
                    }
                    // Mouse: hover picks a row, a click confirms it.
                    let mut clicked = false;
                    if let Some(m) = input.mouse {
                        if let Some(i) = (0..2).find(|i| pause_row(*i).contains(m)) {
                            if (input.mouse_moved || input.click) && *sel != i {
                                *sel = i;
                                sfx.push(Sfx::Select);
                            }
                            clicked = input.click;
                        }
                    }
                    if input.pressed(Key::Esc) {
                        self.pause = None;
                    } else if clicked || input.pressed(Key::Enter) || input.pressed(Key::Space) {
                        if *sel == 0 {
                            self.pause = None;
                        } else {
                            self.pause = None;
                            next = Some(Phase::Title { sel: 0 });
                        }
                        sfx.push(Sfx::Confirm);
                    }
                } else if shift.view == View::Desk
                    && shift.lean <= 0.0
                    && !shift.notebook
                    && input.pressed(Key::Esc)
                {
                    self.pause = Some(0);
                    sfx.push(Sfx::Select);
                } else {
                    if self.tune_demo {
                        shift.demo_tune(story);
                    }
                    sfx.extend(shift.update(dt, input, story));
                    if shift.done {
                        let result = shift.result();
                        next = Some(Phase::Report(Box::new(Report::new(
                            result, &self.save, story,
                        ))));
                    }
                }
            }
            Phase::Report(report) => {
                let (s, done) = report.update(dt, input, story);
                sfx.extend(s);
                if let Some(save) = done {
                    self.persist(&save);
                    if save.night >= story.night_count() {
                        let mut save = save;
                        save.finalize(story);
                        let ending = story.ending_index(&save.flags);
                        if let Some(e) = ending.and_then(|i| story.endings.get(i)) {
                            save.endings_seen.insert(e.id.clone());
                            self.persist(&save);
                        }
                        self.save = save.clone();
                        next = Some(Phase::End {
                            ending,
                            save,
                            time: 0.0,
                            page: 0,
                        });
                    } else {
                        self.save = save;
                        let n = self.save.night;
                        let mut s = Shift::new(n, self.seed, &self.save, &self.story);
                        s.autopilot = self.autoplay;
                        s.bot = self.bot;
                        next = Some(Phase::Shift(Box::new(s)));
                    }
                }
            }
            Phase::End {
                time,
                page,
                ending,
                save,
            } => {
                *time += dt;
                let pages = crate::epilogue::pages(story, *ending, save);
                let typing = *page < pages.len()
                    && ((*time * crate::epilogue::TYPE_RATE) as usize)
                        < crate::epilogue::page_chars(&pages[*page]);
                if *time > 0.4
                    && (input.pressed(Key::Enter) || input.pressed(Key::Space) || input.click)
                {
                    sfx.push(Sfx::Confirm);
                    if typing {
                        *time = 1.0e4;
                    } else if *page < pages.len() {
                        *page += 1;
                        *time = 0.0;
                    } else {
                        next = Some(Phase::Title { sel: 0 });
                    }
                } else if input.pressed(Key::Esc) && *time > 0.4 {
                    next = Some(Phase::Title { sel: 0 });
                }
            }
        }
        if let Some(p) = next {
            self.phase = p;
        }
        sfx
    }

    pub fn render(&mut self, c: &mut PixelCanvas) {
        let has_continue = self.has_continue();
        let story = &self.story;
        match &mut self.phase {
            Phase::Title { sel } => {
                let status = title_status(story, &self.save, has_continue, self.slot);
                title::draw(
                    c,
                    story,
                    &title::items(has_continue, self.save.slow, self.slot)
                        .iter()
                        .map(|s| s.as_str())
                        .collect::<Vec<_>>(),
                    *sel,
                    self.time,
                    &status,
                )
            }
            Phase::Boot(t) => {
                c.clear(BLACK);
                boot_screen(c, &story.boot_lines, *t);
                // The loading screen's picture: the lighthouse, lamp coming on as the
                // terminal wakes, its beam sweeping the open sky above the cottage.
                let (lx, ly) = crate::art::lighthouse(c, 266, 120, 84, *t);
                if *t > 1.2 {
                    let k = ((*t - 1.2) / 1.0).min(1.0);
                    crate::art::beam(
                        c,
                        lx,
                        ly,
                        -1.35 + (*t * 0.9).sin() * 0.6,
                        (110.0 * k) as i32,
                        0.5,
                        Rect::new(226, 0, 94, 128),
                    );
                    crate::art::lighthouse(c, 266, 120, 84, *t);
                }
                previously(c, story, &self.save, *t);
            }
            Phase::Shift(s) => {
                s.render(c, story);
                if let Some(sel) = self.pause {
                    pause_menu(c, sel);
                }
            }
            Phase::Help => crate::help::draw(c, self.time),
            Phase::Report(r) => r.render(c, story),
            Phase::End {
                ending,
                save,
                time,
                page,
            } => crate::epilogue::draw(c, story, *ending, save, *page, *time),
        }
    }
}

fn boot_screen(c: &mut PixelCanvas, lines: &[String], t: f32) {
    let mut chars = (t * 38.0) as usize;
    let mut y = 20;
    for (i, line) in lines.iter().enumerate() {
        let n = line.chars().count();
        let shown = chars.min(n);
        let text: String = line.chars().take(shown).collect();
        let end = c.text(12, y, &text, if i == 0 { BRIGHT } else { MID });
        if shown < n || (chars <= n + 3 && (t * 3.0) as i32 % 2 == 0) {
            c.fill_rect(end, y, 5, 7, BRIGHT);
        }
        if shown < n {
            break;
        }
        chars = chars.saturating_sub(n + 6);
        y += 10;
    }
}

/// Lines under the title: the shift in progress and the endings found so far.
fn title_status(story: &Story, save: &Save, has_continue: bool, slot: u32) -> Vec<String> {
    let mut v = Vec::new();
    if !has_continue {
        let done = save.night >= story.night_count();
        v.push(format!("SLOT {slot}  {}", if done { "COMPLETE" } else { "EMPTY" }));
    }
    if has_continue {
        let n = save.night.min(story.night_count() - 1);
        let mut l = format!("SLOT {slot}  NIGHT {:02} OF {:02}", n + 1, story.night_count());
        let key = crate::epilogue::notes_found(story, save);
        if key > 0 {
            l.push_str(&format!("   KEY {key}/7"));
        }
        v.push(l);
    }
    if !save.endings_seen.is_empty() {
        v.push(format!(
            "ENDINGS {}/{}",
            save.endings_seen.len(),
            story.endings.len()
        ));
    }
    v
}

/// On a continue, the boot screen reminds you where you left off.
fn previously(c: &mut PixelCanvas, story: &Story, save: &Save, t: f32) {
    if save.night == 0 || save.night >= story.night_count() || t < 2.55 {
        return;
    }
    let last = save.night - 1;
    let r = Rect::new(12, 128, 296, 48);
    let inner = kit::panel(c, r, "PREVIOUSLY", false);
    let prev = story.night(last);
    c.text(
        inner.x,
        inner.y + 2,
        &format!("NIGHT {:02}  {}", last + 1, prev.title),
        MID,
    );
    if let Some(ch) = prev
        .log_choices
        .iter()
        .find(|c| save.flags.contains(&c.flag))
    {
        c.text(inner.x, inner.y + 12, "YOU WROTE", DIM);
        let l: String = ch.label.chars().take(36).collect();
        c.text(inner.x + 60, inner.y + 12, &format!("\"{l}\""), BRIGHT);
    }
    let next = story.night(save.night);
    c.text(
        inner.x,
        inner.y + 26,
        &format!("TONIGHT  NIGHT {:02}  {}", save.night + 1, next.title),
        MID,
    );
}

fn pause_row(i: usize) -> Rect {
    let inner = Rect::new(112, 74, 96, 52).inset(4);
    Rect::new(inner.x, inner.y + 4 + i as i32 * 13, inner.w, 11)
}

fn pause_menu(c: &mut PixelCanvas, sel: usize) {
    let r = Rect::new(112, 74, 96, 52);
    c.fill_rect(r.x, r.y, r.w, r.h, BLACK);
    let inner = kit::panel(c, r, "PAUSED", true);
    for (i, l) in ["RESUME", "QUIT TO TITLE"].iter().enumerate() {
        kit::row(
            c,
            Rect::new(inner.x, inner.y + 4 + i as i32 * 13, inner.w, 11),
            i == sel,
            l,
            "",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(dir: &str) -> (Game, PathBuf) {
        let path = std::env::temp_dir()
            .join(format!("phosphor_game_{dir}_{}", std::process::id()))
            .join("save.ron");
        let _ = std::fs::remove_file(&path);
        (Game::new(Story::builtin(), Some(path.clone()), 9), path)
    }

    fn step(g: &mut Game, k: &[Key]) {
        g.update(0.05, &Input::with_pressed(k));
    }

    fn idle(g: &mut Game, secs: f32) {
        for _ in 0..(secs / 0.05) as usize {
            g.update(0.05, &Input::default());
        }
    }

    #[test]
    fn title_to_boot_to_the_desk() {
        let (mut g, _) = game("flow");
        let mut c = PixelCanvas::new(320, 200);
        g.render(&mut c);
        assert!(matches!(g.phase, Phase::Title { .. }));
        step(&mut g, &[Key::Enter]); // NEW SHIFT (no save yet, so it is first)
        assert!(matches!(g.phase, Phase::Boot(_)));
        idle(&mut g, 0.7);
        step(&mut g, &[Key::Space]); // skip the boot text
        assert!(matches!(g.phase, Phase::Shift(_)));
        g.render(&mut c);
    }

    #[test]
    fn the_pace_item_toggles_slow_mode_and_it_is_remembered() {
        let (mut g, _) = game("pace");
        assert!(!g.save.slow);
        for _ in 0..3 {
            step(&mut g, &[Key::Down]);
        }
        step(&mut g, &[Key::Enter]); // PACE: NORMAL -> SLOW
        assert!(g.save.slow);
        assert!(matches!(g.phase, Phase::Title { .. }));
        for _ in 0..3 {
            step(&mut g, &[Key::Up]);
        }
        step(&mut g, &[Key::Enter]); // NEW SHIFT keeps slow mode
        assert!(g.save.slow);
    }

    #[test]
    fn save_slots_keep_separate_shifts() {
        let (mut g, path) = game("slots");
        assert_eq!(g.slot, 1);
        g.save.night = 2;
        g.save.credits = 90;
        let s = g.save.clone();
        g.persist(&s);
        // CONTINUE, NEW SHIFT, then the slot item: moves to slot 2, which starts empty.
        step(&mut g, &[Key::Down]);
        step(&mut g, &[Key::Down]);
        step(&mut g, &[Key::Enter]);
        assert_eq!(g.slot, 2);
        assert_eq!(g.save.night, 0);
        // Slot 1 is still on disk, and a new game opens on the newest slot.
        assert_eq!(g.slot_save(1).map(|s| s.credits), Some(90));
        let mut g2 = Game::new(Story::builtin(), Some(path), 9);
        assert_eq!((g2.slot, g2.save.night), (1, 2));
        g2.next_slot();
        g2.next_slot();
        g2.next_slot();
        assert_eq!(g2.slot, 1);
        assert_eq!(g2.save.credits, 90);
    }

    #[test]
    fn quit_item_quits() {
        let (mut g, _) = game("quit");
        for _ in 0..4 {
            step(&mut g, &[Key::Down]);
        }
        step(&mut g, &[Key::Enter]);
        assert!(g.quit);
    }

    #[test]
    fn controls_screen_opens_and_returns_to_the_title() {
        let (mut g, _) = game("help");
        step(&mut g, &[Key::Down]);
        step(&mut g, &[Key::Down]);
        step(&mut g, &[Key::Enter]);
        assert!(matches!(g.phase, Phase::Help));
        let mut c = PixelCanvas::new(320, 200);
        g.render(&mut c);
        step(&mut g, &[Key::Enter]);
        assert!(matches!(g.phase, Phase::Title { .. }));
    }

    #[test]
    fn esc_at_the_desk_pauses_and_can_return_to_title() {
        let (mut g, _) = game("pause");
        g.start_night(0);
        step(&mut g, &[Key::Esc]);
        assert!(g.pause.is_some());
        let t0 = if let Phase::Shift(s) = &g.phase {
            s.t
        } else {
            panic!()
        };
        idle(&mut g, 1.0);
        let t1 = if let Phase::Shift(s) = &g.phase {
            s.t
        } else {
            panic!()
        };
        assert_eq!(t0, t1, "the night is frozen while paused");
        step(&mut g, &[Key::Down]);
        step(&mut g, &[Key::Enter]);
        assert!(matches!(g.phase, Phase::Title { .. }));
    }

    #[test]
    fn the_whole_demo_plays_through_with_saves_and_an_ending() {
        let (mut g, path) = game("full");
        g.autoplay = true;
        step(&mut g, &[Key::Enter]);
        idle(&mut g, 0.7);
        step(&mut g, &[Key::Space]);
        let mut nights_seen = 0;
        let mut guard = 0;
        let mut c = PixelCanvas::new(320, 200);
        while !matches!(g.phase, Phase::End { .. }) && guard < 200_000 {
            guard += 1;
            match &g.phase {
                Phase::Report(_) => {
                    nights_seen += 1;
                    step(&mut g, &[Key::Enter]); // write the first log entry
                    for _ in 0..4 {
                        step(&mut g, &[Key::Down]);
                    }
                    step(&mut g, &[Key::Enter]); // leave the shop
                }
                _ => {
                    g.update(0.05, &Input::default());
                }
            }
            if guard % 400 == 0 {
                g.render(&mut c);
            }
        }
        assert!(matches!(g.phase, Phase::End { .. }), "demo never ended");
        let nights = g.story.night_count();
        assert_eq!(nights_seen, nights);
        assert_eq!(g.save.night, nights);
        g.render(&mut c);
        // The last save is on disk and is a finished one.
        let on_disk = g.slot_save(1).expect("save written");
        assert_eq!(on_disk.night, nights);
        assert!(on_disk.flags.iter().any(|f| f.starts_with("log1")));
        // Esc returns to the title.
        idle(&mut g, 1.2);
        step(&mut g, &[Key::Esc]);
        assert!(matches!(g.phase, Phase::Title { .. }));
    }

    /// Plays the whole story with the scripted player; returns the ending's id.
    fn play_to_the_end(name: &str, choice: &'static str) -> (String, Save) {
        let (mut g, _) = game(name);
        g.autoplay = true;
        g.bot = Some(choice);
        step(&mut g, &[Key::Enter]);
        idle(&mut g, 0.7);
        step(&mut g, &[Key::Space]);
        let mut guard = 0;
        while !matches!(g.phase, Phase::End { .. }) && guard < 300_000 {
            guard += 1;
            if matches!(g.phase, Phase::Report(_)) {
                step(&mut g, &[Key::Enter]);
                for _ in 0..4 {
                    step(&mut g, &[Key::Down]);
                }
                step(&mut g, &[Key::Enter]);
            } else {
                g.update(0.05, &Input::default());
            }
        }
        let Phase::End { ending, save, .. } = &g.phase else {
            panic!("never ended")
        };
        let id = ending
            .map(|i| g.story.endings[i].id.clone())
            .unwrap_or_default();
        (id, save.clone())
    }

    #[test]
    fn singing_the_whole_key_earns_the_good_ending() {
        let (id, save) = play_to_the_end("sing", "final_sing");
        assert!(
            save.flags.contains("notes_all"),
            "the bot should find all seven notes: {:?}",
            save.flags
        );
        assert_eq!(id, "home");
    }

    #[test]
    fn firing_the_dish_and_holding_the_light_have_their_own_endings() {
        assert_eq!(play_to_the_end("fire", "final_fire").0, "clearwater");
        assert_eq!(play_to_the_end("hold", "final_hold").0, "long_light");
    }

    #[test]
    fn never_answering_the_last_call_becomes_the_next_keeper() {
        assert_eq!(play_to_the_end("missed", "").0, "next_keeper");
    }

    #[test]
    fn every_ending_renders_with_every_extra() {
        let story = Story::builtin();
        let mut c = PixelCanvas::new(320, 200);
        let mut save = Save::default();
        for e in &story.endings {
            for (f, _) in &e.extras {
                save.flags.insert(f.clone());
            }
        }
        for i in 0..story.endings.len() {
            let n = crate::epilogue::pages(&story, Some(i), &save).len();
            for p in 0..=n {
                crate::epilogue::draw(&mut c, &story, Some(i), &save, p, 99.0);
            }
        }
        crate::epilogue::draw(&mut c, &story, None, &save, 0, 1.0);
    }

    #[test]
    fn continue_resumes_from_the_saved_night() {
        let (mut g, path) = game("continue");
        let save = Save {
            night: 1,
            credits: 55,
            ..Default::default()
        };
        save.write(&path).unwrap();
        let mut g2 = Game::new(Story::builtin(), Some(path), 9);
        assert!(g2.has_continue());
        step(&mut g2, &[Key::Enter]); // CONTINUE is first
        idle(&mut g2, 2.7);
        let Phase::Shift(s) = &g2.phase else {
            panic!("expected a shift")
        };
        assert_eq!(s.night, 1);
        assert_eq!(s.credits(), 55);
        let _ = &mut g;
    }

    #[test]
    fn fx_is_calm_on_the_title_and_tense_late_in_a_night() {
        let (mut g, _) = game("fx");
        assert_eq!(g.fx().tension, 0.0);
        g.start_night(2);
        let Phase::Shift(s) = &mut g.phase else {
            panic!()
        };
        s.autopilot = true;
        let (story, _) = (Story::builtin(), 0);
        while s.frac() < 0.95 {
            s.update(0.05, &Input::default(), &story);
        }
        assert!(s.tension > 0.5, "tension {}", s.tension);
    }
}
