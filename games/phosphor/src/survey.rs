//! SURVEY: the relay dish. Tune frequency and gain until a faint source
//! locks, then sample it. Every find pays and may carry a piece of the story.

use std::collections::BTreeSet;

use dust_engine::pixel::PixelCanvas;

use crate::input::{Input, Key};
use crate::kit::{self, Rect};
use crate::ox;
use crate::palette::*;
use crate::story::Story;

/// How strong the signal must be, and for how long, to take a sample.
pub const LOCK_LEVEL: f32 = 0.9;
pub const LOCK_SECS: f32 = 1.4;
/// Within this much frequency of a source the scope shows a faint skirt.
pub const SKIRT: f32 = 0.16;

#[derive(Clone, Debug, PartialEq)]
pub enum SurveyEvent {
    /// Geiger-style tick (audio).
    Tick(f32),
    Sampled(String),
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub key: String,
    pub done: bool,
}

pub struct Survey {
    pub entries: Vec<Entry>,
    pub sel: usize,
    pub freq: f32,
    pub gain: f32,
    pub signal: f32,
    pub lock: f32,
    tick_acc: f32,
    time: f32,
    /// Flash after a sample.
    pub flash: f32,
    /// Lock speed multiplier (a fully fed dish locks faster).
    pub speed: f32,
}

pub const SCOPE: Rect = Rect::new(4, 28, 204, 84);
pub const SIDE: Rect = Rect::new(212, 28, 104, 136);
const LOCK_PANEL: Rect = Rect::new(4, 116, 204, 48);

impl Survey {
    pub fn new(flags: &BTreeSet<String>, story: &Story) -> Self {
        let mut keys: Vec<&String> = story
            .targets
            .keys()
            .filter(|k| flags.contains(&format!("seen_{k}")))
            .collect();
        keys.sort_by_key(|k| story.targets[*k].note.unwrap_or(99));
        let entries = keys
            .iter()
            .map(|k| Entry {
                key: (*k).clone(),
                done: flags.contains(&format!("sampled_{k}")),
            })
            .collect();
        Self {
            entries,
            sel: 0,
            freq: 0.5,
            gain: 0.5,
            signal: 0.0,
            lock: 0.0,
            tick_acc: 0.0,
            time: 0.0,
            flash: 0.0,
            speed: 1.0,
        }
    }

    pub fn add(&mut self, key: &str, story: &Story) -> bool {
        if story.targets.contains_key(key) && !self.entries.iter().any(|e| e.key == key) {
            self.entries.push(Entry {
                key: key.to_string(),
                done: false,
            });
            true
        } else {
            false
        }
    }

    pub fn open(&self) -> usize {
        self.entries.iter().filter(|e| !e.done).count()
    }

    pub fn current<'a>(&self, story: &'a Story) -> Option<&'a crate::story::Target> {
        self.entries
            .get(self.sel)
            .and_then(|e| story.targets.get(&e.key))
    }

    /// `active` is true while the player is looking at the dish.
    pub fn update(
        &mut self,
        dt: f32,
        input: &Input,
        story: &Story,
        active: bool,
        power: f32,
    ) -> Vec<SurveyEvent> {
        self.time += dt;
        self.flash = (self.flash - dt * 1.5).max(0.0);
        let mut ev = Vec::new();
        if self.entries.is_empty() {
            self.signal = 0.0;
            self.lock = 0.0;
            return ev;
        }
        if active {
            if input.pressed(Key::Tab) {
                self.sel = (self.sel + 1) % self.entries.len();
                self.lock = 0.0;
            }
            if let Some(m) = input.mouse {
                if input.click {
                    let off = self.list_offset();
                    if let Some(i) = (0..VISIBLE.min(self.entries.len() - off))
                        .find(|i| side_row(*i).contains(m))
                    {
                        self.sel = i + off;
                        self.lock = 0.0;
                    }
                }
            }
            // Mouse: drag the spectrum (or the FREQ bar) to tune, the GAIN bar to set gain.
            if input.click_held {
                if let Some(m) = input.mouse {
                    let frac = |r: Rect| ((m.x - r.x as f32) / r.w as f32).clamp(0.0, 1.0);
                    if bar_rect(0).contains(m) {
                        self.freq = frac(bar_rect(0));
                    } else if bar_rect(1).contains(m) {
                        self.gain = frac(bar_rect(1));
                    } else if SCOPE.contains(m) {
                        self.freq = frac(SCOPE.inset(4));
                    }
                }
            }
            let fine = input.held(Key::Shift);
            let rate = if fine { 0.12 } else { 0.5 };
            self.freq = (self.freq + input.axis(Key::Left, Key::Right) * rate * dt).clamp(0.0, 1.0);
            self.gain = (self.gain + input.axis(Key::Down, Key::Up) * rate * dt).clamp(0.0, 1.0);
            // Discrete steps for keyboard taps feel good too.
            if input.pressed(Key::Plus) {
                self.gain = (self.gain + 0.01).min(1.0);
            }
            if input.pressed(Key::Minus) {
                self.gain = (self.gain - 0.01).max(0.0);
            }
        }
        self.sel = self.sel.min(self.entries.len() - 1);
        let entry = self.entries[self.sel].clone();
        let Some(t) = story.targets.get(&entry.key) else {
            return ev;
        };
        self.signal = if entry.done {
            0.0
        } else {
            ox::lock_signal(self.freq, self.gain, t.freq, t.gain) * power.clamp(0.0, 1.0)
        };
        if active && !entry.done {
            // The dish ticks faster as it warms; quiet when nothing is in reach.
            self.tick_acc += dt * ox::tick_rate(self.signal);
            if self.tick_acc >= 1.0 {
                self.tick_acc -= 1.0;
                if self.signal > 0.05 {
                    ev.push(SurveyEvent::Tick(self.signal));
                }
            }
            if self.signal >= LOCK_LEVEL {
                self.lock += dt * self.speed / LOCK_SECS;
            } else {
                self.lock = (self.lock - dt * 1.2).max(0.0);
            }
            if self.lock >= 1.0 {
                self.lock = 0.0;
                self.entries[self.sel].done = true;
                self.flash = 1.0;
                ev.push(SurveyEvent::Sampled(entry.key));
            }
        } else {
            self.lock = 0.0;
        }
        ev
    }

    pub fn draw(&self, c: &mut PixelCanvas, story: &Story, time: f32) {
        let inner = kit::panel(c, SCOPE, "SPECTRUM", true);
        // Frequency graticule: eleven ticks along the bottom, a centre line.
        let base = inner.bottom() - 7;
        for i in 0..=10 {
            let x = inner.x + (inner.w - 1) * i / 10;
            c.vline(x, base, base + 2, if i % 5 == 0 { MID } else { DIM });
        }
        c.hline(inner.x, inner.right() - 1, base, DIM);
        c.dotted_line(inner.x, base - 22, inner.right() - 1, base - 22, 4, DIM);

        self.draw_dish(c, inner, time);
        let target = self
            .current(story)
            .filter(|_| self.entries.get(self.sel).is_some_and(|e| !e.done));
        let skirt = target
            .map(|t| ((1.0 - ((self.freq - t.freq).abs() / SKIRT)).clamp(0.0, 1.0)).powi(2))
            .unwrap_or(0.0);
        let height = (base - inner.y - 2) as f32;
        let w = inner.w;
        let mut prev: Option<(i32, i32)> = None;
        for px in 0..w {
            let x = px as f32 / (w - 1) as f32;
            let mut v = ox::scope_trace(x, self.freq, self.signal, time);
            // A faint skirt marks where the source really sits once you are near it.
            if let Some(t) = target {
                let d = x - t.freq;
                v += 0.22 * skirt * (-(d * d) / 0.0016).exp();
            }
            let y = base - 1 - (v.clamp(0.0, 1.05) * height * 0.82) as i32;
            if let Some((ox_, oy)) = prev {
                c.line(
                    ox_,
                    oy,
                    inner.x + px,
                    y,
                    if self.signal > 0.6 { BRIGHT } else { MID },
                );
            }
            prev = Some((inner.x + px, y));
        }
        // Tuning cursor.
        let cx = inner.x + (self.freq * (w - 1) as f32) as i32;
        c.dotted_line(cx, inner.y, cx, base - 1, 3, DIM);
        c.fill_rect(cx - 1, base + 3, 3, 2, BRIGHT);
        if self.flash > 0.0 {
            let r = (self.flash * 30.0) as i32;
            c.circle(cx, base - 10, r.max(1), BRIGHT);
        }
        if self.entries.is_empty() {
            c.text_centered(
                inner.x + inner.w / 2,
                inner.y + 18,
                "NO SOURCES CATALOGUED",
                MID,
            );
            c.text_centered(
                inner.x + inner.w / 2,
                inner.y + 28,
                "THE DISH IS LISTENING",
                DIM,
            );
        }

        // Instruments.
        let li = kit::panel(c, LOCK_PANEL, "DISH", false);
        let mut y = li.y + 1;
        for (label, v) in [("FREQ", self.freq), ("GAIN", self.gain)] {
            c.text(li.x, y, label, MID);
            kit::meter(c, Rect::new(li.x + 30, y - 1, 104, 9), v, MID);
            c.text_right(li.x + 168, y, &format!("{:03}", (v * 999.0) as i32), BRIGHT);
            y += 11;
        }
        c.text(li.x, y, "LOCK", MID);
        kit::meter(
            c,
            Rect::new(li.x + 30, y - 1, 104, 9),
            if self.signal >= LOCK_LEVEL {
                self.lock
            } else {
                self.lock * 0.6
            },
            if self.signal >= LOCK_LEVEL {
                BRIGHT
            } else {
                DIM
            },
        );
        let word = if self.entries.is_empty() {
            "IDLE"
        } else if self.entries.get(self.sel).is_some_and(|e| e.done) {
            "DONE"
        } else if self.signal >= LOCK_LEVEL {
            "HOLD"
        } else if self.signal > 0.5 {
            "WARM"
        } else if self.signal > 0.12 {
            "FAINT"
        } else {
            "COLD"
        };
        c.text_right(
            li.x + 168,
            y,
            word,
            if self.signal >= LOCK_LEVEL {
                BRIGHT
            } else {
                MID
            },
        );

        // Source list.
        let side = kit::panel(c, SIDE, "SOURCES", false);
        let _ = side;
        let off = self.list_offset();
        for (i, e) in self.entries.iter().enumerate().skip(off).take(VISIBLE) {
            let r = side_row(i - off);
            let Some(t) = story.targets.get(&e.key) else {
                continue;
            };
            kit::row(
                c,
                r,
                i == self.sel,
                &t.label,
                if e.done { "*" } else { "-" },
            );
        }
        if self.entries.len() > VISIBLE {
            // A thin scroll thumb on the list's right edge.
            let (y0, y1) = (side_row(0).y, side_row(VISIBLE - 1).bottom());
            let span = (y1 - y0) as f32;
            let n = self.entries.len() as f32;
            let top = y0 + (span * off as f32 / n) as i32;
            let len = (span * VISIBLE as f32 / n) as i32;
            c.vline(SIDE.right() - 2, top, top + len, MID);
        }
        // The Choir's key: one cell per note, lit once its source is sampled.
        let ky = SIDE.bottom() - 25;
        c.hline(SIDE.x + 4, SIDE.right() - 5, ky - 3, DIM);
        let notes = self.notes_found(story);
        let found = notes.iter().filter(|n| **n).count();
        c.text(SIDE.x + 6, ky, "KEY", if found > 0 { MID } else { DIM });
        c.text_right(
            SIDE.right() - 6,
            ky,
            &format!("{found}/7"),
            if found == 7 { BRIGHT } else { MID },
        );
        for (i, lit) in notes.iter().enumerate() {
            let x = SIDE.x + 6 + i as i32 * 13;
            let y = ky + 10;
            if *lit {
                let pulse = (time * 2.0 + i as f32 * 0.5).sin() > 0.6 && found < 7;
                c.fill_rect(x, y, 10, 6, if pulse { MID } else { BRIGHT });
            } else {
                c.rect(x, y, 10, 6, DIM);
            }
        }
        if let Some(t) = self.current(story) {
            if !t.hint.is_empty() && !self.entries.get(self.sel).is_some_and(|e| e.done) {
                for (i, l) in kit::wrap(&t.hint, 26).iter().take(2).enumerate() {
                    c.text(inner.x + 1, inner.y + 1 + i as i32 * 8, l, DIM);
                }
            }
        }
    }

    /// The dish itself in the scope's empty corner, tipping as you tune and
    /// ringing when the signal is strong.
    fn draw_dish(&self, c: &mut PixelCanvas, inner: Rect, time: f32) {
        let (bx, by) = (inner.right() - 14, inner.y + 26);
        let col = if self.signal >= LOCK_LEVEL {
            BRIGHT
        } else if self.signal > 0.12 {
            MID
        } else {
            DIM
        };
        c.vline(bx, by - 4, by, DIM);
        c.hline(bx - 4, bx + 4, by, DIM);
        let a = -0.5 - self.freq * 1.1;
        let (dx, dy) = ((a.cos() * 9.0) as i32, (a.sin() * 9.0) as i32);
        let (nx, ny) = (-dy / 2, dx / 2);
        let pivot = (bx, by - 5);
        c.line(pivot.0 + nx, pivot.1 + ny, pivot.0 - nx, pivot.1 - ny, col);
        c.line(
            pivot.0 + nx,
            pivot.1 + ny,
            pivot.0 + nx + dx / 3,
            pivot.1 + ny + dy / 3,
            col,
        );
        c.line(
            pivot.0 - nx,
            pivot.1 - ny,
            pivot.0 - nx + dx / 3,
            pivot.1 - ny + dy / 3,
            col,
        );
        if self.signal > 0.12 {
            for k in 1..=3 {
                let r = 4 + k * 4 + ((time * 8.0) as i32 % 4);
                let ang = a + (k as f32 - 2.0) * 0.12;
                c.set(
                    pivot.0 + (ang.cos() * r as f32) as i32,
                    pivot.1 + (ang.sin() * r as f32) as i32,
                    col,
                );
            }
        }
    }

    /// First row shown, so the selection stays visible.
    fn list_offset(&self) -> usize {
        let n = self.entries.len();
        if n <= VISIBLE {
            0
        } else {
            self.sel.saturating_sub(VISIBLE - 1).min(n - VISIBLE)
        }
    }

    /// Which of the seven notes have been sampled.
    pub fn notes_found(&self, story: &Story) -> [bool; 7] {
        let mut out = [false; 7];
        for e in self.entries.iter().filter(|e| e.done) {
            if let Some(n) = story.targets.get(&e.key).and_then(|t| t.note) {
                if (1..=7).contains(&n) {
                    out[n as usize - 1] = true;
                }
            }
        }
        out
    }
}

const VISIBLE: usize = 8;

/// The FREQ (0) and GAIN (1) meters in the DISH panel.
fn bar_rect(i: usize) -> Rect {
    let li = LOCK_PANEL.inset(4);
    Rect::new(li.x + 30, li.y + i as i32 * 11, 104, 9)
}

fn side_row(i: usize) -> Rect {
    Rect::new(SIDE.x + 4, SIDE.y + 5 + i as i32 * 11, SIDE.w - 8, 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn story_with_target() -> (Story, String) {
        let story = Story::builtin();
        let mut keys: Vec<&String> = story.targets.keys().collect();
        keys.sort();
        let k = keys[0].clone();
        (story, k)
    }

    fn survey_at(story: &Story, key: &str) -> Survey {
        let mut flags = BTreeSet::new();
        flags.insert(format!("seen_{key}"));
        Survey::new(&flags, story)
    }

    #[test]
    fn tuning_onto_a_target_locks_and_samples_it_once() {
        let (story, key) = story_with_target();
        let t = story.targets[&key].clone();
        let mut s = survey_at(&story, &key);
        s.freq = t.freq;
        s.gain = t.gain;
        let mut sampled = Vec::new();
        for _ in 0..200 {
            for e in s.update(0.02, &Input::default(), &story, true, 1.0) {
                if let SurveyEvent::Sampled(k) = e {
                    sampled.push(k);
                }
            }
        }
        assert_eq!(sampled, vec![key]);
        assert!(s.entries[0].done);
    }

    #[test]
    fn off_target_never_samples_and_lock_decays() {
        let (story, key) = story_with_target();
        let t = story.targets[&key].clone();
        let mut s = survey_at(&story, &key);
        s.freq = (t.freq + 0.3).min(1.0);
        s.gain = t.gain;
        for _ in 0..300 {
            let ev = s.update(0.02, &Input::default(), &story, true, 1.0);
            assert!(!ev.iter().any(|e| matches!(e, SurveyEvent::Sampled(_))));
        }
        // Briefly on target, then away: the lock bleeds off rather than banking.
        s.freq = t.freq;
        for _ in 0..30 {
            s.update(0.02, &Input::default(), &story, true, 1.0);
        }
        let held = s.lock;
        assert!(held > 0.0 && held < 1.0);
        s.freq = t.freq + 0.3;
        for _ in 0..100 {
            s.update(0.02, &Input::default(), &story, true, 1.0);
        }
        assert_eq!(s.lock, 0.0);
    }

    #[test]
    fn nothing_samples_while_the_player_is_elsewhere() {
        let (story, key) = story_with_target();
        let t = story.targets[&key].clone();
        let mut s = survey_at(&story, &key);
        s.freq = t.freq;
        s.gain = t.gain;
        for _ in 0..300 {
            assert!(s
                .update(0.02, &Input::default(), &story, false, 1.0)
                .is_empty());
        }
        assert!(!s.entries[0].done);
    }

    #[test]
    fn arrow_keys_tune_and_shift_is_fine_tuning() {
        let (story, key) = story_with_target();
        let mut s = survey_at(&story, &key);
        let f0 = s.freq;
        s.update(0.1, &Input::with_held(&[Key::Right]), &story, true, 1.0);
        let coarse = s.freq - f0;
        let f1 = s.freq;
        s.update(
            0.1,
            &Input::with_held(&[Key::Right, Key::Shift]),
            &story,
            true,
            1.0,
        );
        let fine = s.freq - f1;
        assert!(coarse > fine * 3.0 && fine > 0.0, "{coarse} vs {fine}");
        let g0 = s.gain;
        s.update(0.1, &Input::with_held(&[Key::Up]), &story, true, 1.0);
        assert!(s.gain > g0);
    }

    #[test]
    fn low_power_dulls_the_signal() {
        let (story, key) = story_with_target();
        let t = story.targets[&key].clone();
        let mut s = survey_at(&story, &key);
        s.freq = t.freq;
        s.gain = t.gain;
        s.update(0.02, &Input::default(), &story, true, 1.0);
        let full = s.signal;
        s.update(0.02, &Input::default(), &story, true, 0.5);
        assert!(s.signal < full * 0.6);
    }

    #[test]
    fn story_targets_are_reachable_on_the_knobs() {
        let story = Story::builtin();
        for (k, t) in &story.targets {
            assert!(
                (0.02..=0.98).contains(&t.freq) && (0.05..=0.95).contains(&t.gain),
                "{k} is off the dial"
            );
            if let Some(th) = &t.thread {
                assert!(
                    story.threads.contains_key(th),
                    "{k} delivers missing thread {th}"
                );
            }
            if let Some(n) = t.note {
                assert!((1..=7).contains(&n));
            }
        }
        // Targets must not sit on top of each other: you should have to retune.
        let mut v: Vec<_> = story.targets.values().collect();
        v.sort_by(|a, b| a.freq.total_cmp(&b.freq));
        for w in v.windows(2) {
            assert!(
                (w[1].freq - w[0].freq).abs() > 0.03 || (w[1].gain - w[0].gain).abs() > 0.2,
                "{} and {} overlap",
                w[0].label,
                w[1].label
            );
        }
    }

    #[test]
    fn draws_with_and_without_sources() {
        let (story, key) = story_with_target();
        let mut c = PixelCanvas::new(320, 200);
        Survey::new(&BTreeSet::new(), &story).draw(&mut c, &story, 0.0);
        survey_at(&story, &key).draw(&mut c, &story, 1.0);
    }
}
