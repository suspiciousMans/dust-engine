//! The whole game as a state machine: title, boot, a night, the report, the end.
//! Window-free, so tests can play it with scripted input.

use std::path::PathBuf;

use dust_engine::pixel::PixelCanvas;

use crate::audio::Sfx;
use crate::chrome;
use crate::input::{Input, Key};
use crate::kit::{self, Rect};
use crate::nights::NIGHTS;
use crate::palette::*;
use crate::report::Report;
use crate::save::Save;
use crate::shift::{Shift, View};
use crate::story::Story;
use crate::title;

pub enum Phase {
    Title { sel: usize },
    Boot(f32),
    Shift(Box<Shift>),
    Report(Box<Report>),
    End { ending: &'static str, save: Save, time: f32 },
}

pub struct Game {
    pub phase: Phase,
    pub story: Story,
    pub save: Save,
    save_path: Option<PathBuf>,
    seed: u64,
    pub quit: bool,
    pub time: f32,
    pause: Option<usize>,
    pub autoplay: bool,
}

/// What the renderer should do to the CRT this frame.
#[derive(Clone, Copy, Default, Debug)]
pub struct Fx {
    pub tension: f32,
    pub glitch: f32,
}

impl Game {
    pub fn new(story: Story, save_path: Option<PathBuf>, seed: u64) -> Self {
        let save = save_path.as_deref().and_then(Save::read).unwrap_or_default();
        Self { phase: Phase::Title { sel: 0 }, story, save, save_path, seed, quit: false, time: 0.0, pause: None, autoplay: false }
    }

    fn has_continue(&self) -> bool {
        self.save.night > 0 && self.save.night < NIGHTS
    }

    pub fn start_night(&mut self, night: usize) {
        let mut s = Shift::new(night, self.seed, &self.save, &self.story);
        s.autopilot = self.autoplay;
        self.phase = Phase::Shift(Box::new(s));
        self.pause = None;
    }

    pub fn fx(&self) -> Fx {
        match &self.phase {
            Phase::Shift(s) => Fx { tension: s.tension, glitch: (s.glitch / 0.6).min(1.0) },
            Phase::Title { .. } | Phase::Boot(_) => Fx::default(),
            _ => Fx { tension: 0.15, glitch: 0.0 },
        }
    }

    pub fn update(&mut self, dt: f32, input: &Input) -> Vec<Sfx> {
        self.time += dt;
        let mut sfx = Vec::new();
        let story = &self.story;
        let mut next: Option<Phase> = None;
        match &mut self.phase {
            Phase::Title { sel } => {
                let items = title::items(self.save.night > 0 && self.save.night < NIGHTS);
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
                let click_row = input.click && input.mouse.is_some_and(|m| (0..n).any(|i| title::row_rect(i).contains(m)));
                if input.pressed(Key::Enter) || input.pressed(Key::Space) || click_row {
                    sfx.push(Sfx::Confirm);
                    match items[*sel] {
                        "CONTINUE" => next = Some(Phase::Boot(2.6)),
                        "NEW SHIFT" => {
                            self.save = Save::default();
                            next = Some(Phase::Boot(0.0));
                        }
                        _ => self.quit = true,
                    }
                }
            }
            Phase::Boot(t) => {
                let was = *t;
                *t += dt;
                if (was * 7.0) as i32 != (*t * 7.0) as i32 && *t < 5.0 {
                    sfx.push(Sfx::Key);
                }
                if *t > 5.2 || (input.any() && *t > 0.6) {
                    let n = self.save.night.min(NIGHTS - 1);
                    sfx.push(Sfx::Boot);
                    let mut s = Shift::new(n, self.seed, &self.save, &self.story);
                    s.autopilot = self.autoplay;
                    next = Some(Phase::Shift(Box::new(s)));
                }
            }
            Phase::Shift(shift) => {
                if let Some(sel) = &mut self.pause {
                    if input.pressed(Key::Down) || input.pressed(Key::Up) {
                        *sel = 1 - *sel;
                        sfx.push(Sfx::Select);
                    }
                    if input.pressed(Key::Esc) {
                        self.pause = None;
                    } else if input.pressed(Key::Enter) || input.pressed(Key::Space) {
                        if *sel == 0 {
                            self.pause = None;
                        } else {
                            self.pause = None;
                            next = Some(Phase::Title { sel: 0 });
                        }
                        sfx.push(Sfx::Confirm);
                    }
                } else if shift.view == View::Desk && shift.lean <= 0.0 && input.pressed(Key::Esc) {
                    self.pause = Some(0);
                    sfx.push(Sfx::Select);
                } else {
                    sfx.extend(shift.update(dt, input, story));
                    if shift.done {
                        let result = shift.result();
                        next = Some(Phase::Report(Box::new(Report::new(result, &self.save, story))));
                    }
                }
            }
            Phase::Report(report) => {
                let (s, done) = report.update(dt, input, story);
                sfx.extend(s);
                if let Some(save) = done {
                    if let Some(p) = &self.save_path {
                        if let Err(e) = save.write(p) {
                            log::error!("could not write save {}: {e}", p.display());
                        }
                    }
                    if save.night >= NIGHTS {
                        let ending = if save.flags.contains("wren_home") {
                            "end_home"
                        } else if save.flags.contains("wren_lost") {
                            "end_left"
                        } else {
                            "end_ignored"
                        };
                        self.save = save.clone();
                        next = Some(Phase::End { ending, save, time: 0.0 });
                    } else {
                        self.save = save;
                        let n = self.save.night;
                        let mut s = Shift::new(n, self.seed, &self.save, &self.story);
                        s.autopilot = self.autoplay;
                        next = Some(Phase::Shift(Box::new(s)));
                    }
                }
            }
            Phase::End { time, .. } => {
                *time += dt;
                if *time > 1.0 && (input.pressed(Key::Enter) || input.pressed(Key::Space) || input.pressed(Key::Esc)) {
                    sfx.push(Sfx::Confirm);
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
            Phase::Title { sel } => title::draw(c, story, &title::items(has_continue), *sel, self.time),
            Phase::Boot(t) => {
                c.clear(BLACK);
                boot_screen(c, &story.boot_lines, *t);
            }
            Phase::Shift(s) => {
                s.render(c, story);
                if let Some(sel) = self.pause {
                    pause_menu(c, sel);
                }
            }
            Phase::Report(r) => r.render(c, story),
            Phase::End { ending, save, time } => end_screen(c, story, ending, save, *time),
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

fn pause_menu(c: &mut PixelCanvas, sel: usize) {
    let r = Rect::new(112, 74, 96, 52);
    c.fill_rect(r.x, r.y, r.w, r.h, BLACK);
    let inner = kit::panel(c, r, "PAUSED", true);
    for (i, l) in ["RESUME", "QUIT TO TITLE"].iter().enumerate() {
        kit::row(c, Rect::new(inner.x, inner.y + 4 + i as i32 * 13, inner.w, 11), i == sel, l, "");
    }
}

fn end_screen(c: &mut PixelCanvas, story: &Story, ending: &str, save: &Save, time: f32) {
    c.clear(BLACK);
    chrome::status_bar(c, &story.station, NIGHTS - 1, 480.0, save.credits);
    let r = Rect::new(36, 34, 248, 120);
    let inner = kit::panel(c, r, "SHIFT COMPLETE", true);
    let mut y = inner.y + 4;
    let text = story.line(ending);
    let shown = ((time * 45.0) as usize).min(text.chars().count());
    let typed: String = text.chars().take(shown).collect();
    for line in kit::wrap(&typed, 38) {
        c.text(inner.x, y, &line, BRIGHT);
        y += 9;
    }
    y = inner.bottom() - 42;
    c.hline(inner.x, inner.right() - 1, y - 4, DIM);
    kit::kv(c, inner.x, y, inner.w, "SHIPS HOME", &save.ships_home.to_string(), BRIGHT);
    kit::kv(c, inner.x, y + 9, inner.w, "SHIPS LOST", &save.ships_lost.to_string(), if save.ships_lost > 0 { MID } else { DIM });
    kit::kv(c, inner.x, y + 18, inner.w, "CREDITS", &kit::credits(save.credits), BRIGHT);
    c.text_centered(160, 160, story.line("demo_end"), MID);
    kit::hint(c, 8, 189, "ENTER", "TITLE");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(dir: &str) -> (Game, PathBuf) {
        let path = std::env::temp_dir().join(format!("phosphor_game_{dir}_{}", std::process::id())).join("save.ron");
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
    fn quit_item_quits() {
        let (mut g, _) = game("quit");
        step(&mut g, &[Key::Down]);
        step(&mut g, &[Key::Enter]);
        assert!(g.quit);
    }

    #[test]
    fn esc_at_the_desk_pauses_and_can_return_to_title() {
        let (mut g, _) = game("pause");
        g.start_night(0);
        step(&mut g, &[Key::Esc]);
        assert!(g.pause.is_some());
        let t0 = if let Phase::Shift(s) = &g.phase { s.t } else { panic!() };
        idle(&mut g, 1.0);
        let t1 = if let Phase::Shift(s) = &g.phase { s.t } else { panic!() };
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
        assert_eq!(nights_seen, NIGHTS);
        assert_eq!(g.save.night, NIGHTS);
        g.render(&mut c);
        // The last save is on disk and is a finished one.
        let on_disk = Save::read(&path).expect("save written");
        assert_eq!(on_disk.night, NIGHTS);
        assert!(on_disk.flags.iter().any(|f| f.starts_with("log1")));
        assert!(on_disk.flags.iter().any(|f| f.starts_with("wren_")));
        // And Enter returns to the title.
        idle(&mut g, 1.2);
        step(&mut g, &[Key::Enter]);
        assert!(matches!(g.phase, Phase::Title { .. }));
    }

    #[test]
    fn continue_resumes_from_the_saved_night() {
        let (mut g, path) = game("continue");
        let save = Save { night: 1, credits: 55, ..Default::default() };
        save.write(&path).unwrap();
        let mut g2 = Game::new(Story::builtin(), Some(path), 9);
        assert!(g2.has_continue());
        step(&mut g2, &[Key::Enter]); // CONTINUE is first
        idle(&mut g2, 2.7);
        let Phase::Shift(s) = &g2.phase else { panic!("expected a shift") };
        assert_eq!(s.night, 1);
        assert_eq!(s.credits(), 55);
        let _ = &mut g;
    }

    #[test]
    fn fx_is_calm_on_the_title_and_tense_late_in_a_night() {
        let (mut g, _) = game("fx");
        assert_eq!(g.fx().tension, 0.0);
        g.start_night(2);
        let Phase::Shift(s) = &mut g.phase else { panic!() };
        s.autopilot = true;
        let (story, _) = (Story::builtin(), 0);
        while s.frac() < 0.95 {
            s.update(0.05, &Input::default(), &story);
        }
        assert!(s.tension > 0.5, "tension {}", s.tension);
    }
}
