//! COMMS: the inbox. Messages and documents arrive from the night's cues,
//! survey finds and earlier replies; the player reads them and answers.
//! What they say lives in `story.ron`; this file is only the machinery.

use std::collections::BTreeSet;

use dust_engine::pixel::PixelCanvas;

use crate::art;
use crate::chrome::CONTENT;
use crate::input::{Input, Key};
use crate::kit::{self, Rect};
use crate::palette::*;
use crate::story::{flags_allow, Story};

#[derive(Clone, Debug)]
pub struct Item {
    pub key: String,
    pub read: bool,
    pub answered: Option<usize>,
    pub lapsed: bool,
    /// Seconds left to answer, if the thread expires.
    pub left: Option<f32>,
}

/// What the inbox tells the shift happened.
#[derive(Clone, Debug, PartialEq)]
pub enum CommsEvent {
    Opened(String),
    Sent { key: String, reply: usize },
    Lapsed(String),
}

#[derive(Default)]
pub struct Inbox {
    pub items: Vec<Item>,
    pub sel: usize,
    /// Highlighted reply (confirm with Enter).
    pub reply: usize,
    scroll: usize,
    typed: f32,
    shown: Option<String>,
}

pub const LIST: Rect = Rect::new(4, 28, 104, 136);
pub const PANE: Rect = Rect::new(112, 28, 204, 136);
const BODY_COLS: usize = 31;
const ROW_H: i32 = 11;
const LIST_ROWS: usize = 11;

fn list_row(i: usize) -> Rect {
    Rect::new(
        LIST.x + 4,
        LIST.y + 5 + i as i32 * ROW_H,
        LIST.w - 8,
        ROW_H - 1,
    )
}

fn reply_rect(i: usize, n: usize) -> Rect {
    let top = PANE.bottom() - 5 - n as i32 * ROW_H;
    Rect::new(PANE.x + 4, top + i as i32 * ROW_H, PANE.w - 8, ROW_H - 1)
}

impl Inbox {
    pub fn has(&self, key: &str) -> bool {
        self.items.iter().any(|i| i.key == key)
    }

    /// Adds a thread (once). Newest goes on top. Returns true if it was new.
    pub fn deliver(&mut self, key: &str, story: &Story) -> bool {
        if self.has(key) {
            return false;
        }
        let Some(t) = story.thread(key) else {
            return false;
        };
        self.items.insert(
            0,
            Item {
                key: key.to_string(),
                read: false,
                answered: None,
                lapsed: false,
                left: t.expires,
            },
        );
        // Keep the selection on what the player was reading.
        if self.sel > 0 || self.items.len() == 1 {
            self.sel = (self.sel + 1).min(self.items.len() - 1);
        }
        true
    }

    /// First row shown, so the selection is always on screen.
    fn list_offset(&self) -> usize {
        self.sel.saturating_sub(LIST_ROWS - 1)
    }

    /// Layout tests: show the whole body at once.
    #[cfg(test)]
    pub fn reveal(&mut self) {
        self.typed = 1.0e6;
    }

    pub fn unread(&self) -> usize {
        self.items.iter().filter(|i| !i.read).count()
    }

    /// Open threads that want an answer.
    pub fn waiting(&self, story: &Story) -> usize {
        self.items
            .iter()
            .filter(|i| {
                i.answered.is_none()
                    && !i.lapsed
                    && story.thread(&i.key).is_some_and(|t| !t.replies.is_empty())
            })
            .count()
    }

    #[allow(dead_code)]
    pub fn urgent(&self) -> bool {
        self.items
            .iter()
            .any(|i| i.left.is_some() && i.answered.is_none() && !i.lapsed)
    }

    /// Replies available to the player right now for an item.
    fn replies_shown(
        &self,
        story: &Story,
        flags: &BTreeSet<String>,
        item: &Item,
    ) -> Vec<(String, bool)> {
        let Some(t) = story.thread(&item.key) else {
            return vec![];
        };
        t.replies
            .iter()
            .map(|r| {
                if flags_allow(flags, &r.requires, &[]) {
                    (r.label.clone(), true)
                } else {
                    (r.locked_label_or("UNAVAILABLE"), false)
                }
            })
            .collect()
    }

    /// Brings back the mail of earlier nights, oldest first: all read; anything
    /// that was never answered has lapsed.
    pub fn restore(&mut self, saved: &[(String, Option<usize>)], story: &Story) {
        for (key, answered) in saved {
            if story.thread(key).is_none() {
                continue;
            }
            self.deliver(key, story);
            if let Some(it) = self.items.first_mut() {
                it.read = true;
                it.answered = *answered;
                it.lapsed = answered.is_none() && it.left.is_some();
                it.left = None;
            }
        }
        self.sel = 0;
    }

    /// Answers a thread directly (used by the test bot and demo autoplay).
    pub fn answer(&mut self, key: &str, reply: usize) -> Option<CommsEvent> {
        let it = self.items.iter_mut().find(|i| i.key == key)?;
        if it.answered.is_some() || it.lapsed {
            return None;
        }
        it.answered = Some(reply);
        it.read = true;
        Some(CommsEvent::Sent {
            key: key.to_string(),
            reply,
        })
    }

    /// Time passing: expiry of threads. `active` is true while the player is on this tab.
    /// A message is on screen (the clock waits while the player reads).
    pub fn is_reading(&self) -> bool {
        !self.items.is_empty()
    }

    pub fn tick(&mut self, dt: f32) -> Vec<CommsEvent> {
        let mut ev = Vec::new();
        for it in &mut self.items {
            if it.answered.is_none() && !it.lapsed {
                if let Some(l) = &mut it.left {
                    *l -= dt;
                    if *l <= 0.0 {
                        it.lapsed = true;
                        ev.push(CommsEvent::Lapsed(it.key.clone()));
                    }
                }
            }
        }
        ev
    }

    pub fn update(
        &mut self,
        dt: f32,
        input: &Input,
        story: &Story,
        flags: &BTreeSet<String>,
    ) -> Vec<CommsEvent> {
        let mut ev = Vec::new();
        if self.items.is_empty() {
            return ev;
        }
        self.typed += dt * 90.0;
        let n = self.items.len();
        let mut changed = false;
        if input.pressed(Key::Down) {
            self.sel = (self.sel + 1) % n;
            changed = true;
        }
        if input.pressed(Key::Up) {
            self.sel = (self.sel + n - 1) % n;
            changed = true;
        }
        // The wheel scrolls the list (over it) or the message.
        let wheel_over_list = input.mouse.is_some_and(|m| LIST.contains(m));
        if input.wheel != 0 && wheel_over_list {
            self.sel = if input.wheel > 0 {
                (self.sel + n - 1) % n
            } else {
                (self.sel + 1) % n
            };
            changed = true;
        }
        if let Some(m) = input.mouse {
            if input.click {
                if let Some(i) = (0..n.min(LIST_ROWS)).find(|i| list_row(*i).contains(m)) {
                    self.sel = i + self.list_offset();
                    changed = true;
                }
            }
        }
        self.sel = self.sel.min(n - 1);
        let key = self.items[self.sel].key.clone();
        if changed || self.shown.as_deref() != Some(&key) {
            self.shown = Some(key.clone());
            self.typed = 0.0;
            self.scroll = 0;
            self.reply = 0;
        }
        if !self.items[self.sel].read {
            self.items[self.sel].read = true;
            ev.push(CommsEvent::Opened(key.clone()));
        }
        let lines = body_lines(story, &key);
        let max_scroll = lines.len().saturating_sub(body_rows(story, &key));
        if input.pressed(Key::Right) || input.pressed(Key::Plus) {
            self.scroll = (self.scroll + 3).min(max_scroll);
        }
        if input.pressed(Key::Left) || input.pressed(Key::Minus) {
            self.scroll = self.scroll.saturating_sub(3);
        }
        if input.wheel != 0 && !wheel_over_list {
            self.scroll = if input.wheel > 0 {
                self.scroll.saturating_sub(3 * input.wheel as usize)
            } else {
                (self.scroll + 3 * (-input.wheel) as usize).min(max_scroll)
            };
        }
        let item = self.items[self.sel].clone();
        let shown = self.replies_shown(story, flags, &item);
        if item.answered.is_none() && !item.lapsed && !shown.is_empty() {
            let count = shown.len();
            for (i, k) in [Key::N1, Key::N2, Key::N3].iter().enumerate() {
                if input.pressed(*k) && i < count {
                    self.reply = i;
                }
            }
            if input.pressed(Key::Tab) {
                self.reply = (self.reply + 1) % count;
            }
            let mut send = input.pressed(Key::Enter);
            if let Some(m) = input.mouse {
                if input.click {
                    if let Some(i) = (0..count).find(|i| reply_rect(*i, count).contains(m)) {
                        if self.reply == i {
                            send = true;
                        }
                        self.reply = i;
                    }
                }
            }
            if send && shown[self.reply].1 {
                self.items[self.sel].answered = Some(self.reply);
                ev.push(CommsEvent::Sent {
                    key,
                    reply: self.reply,
                });
            }
        }
        ev
    }

    pub fn draw(&self, c: &mut PixelCanvas, story: &Story, flags: &BTreeSet<String>, time: f32) {
        let list = kit::panel(c, LIST, "INBOX", false);
        let _ = list;
        if self.items.is_empty() {
            c.text_centered(LIST.x + LIST.w / 2, LIST.y + 20, "NO MESSAGES", DIM);
            kit::panel(c, PANE, "MESSAGE", false);
            c.text_centered(PANE.x + PANE.w / 2, PANE.y + 60, "NOTHING WAITING.", DIM);
            return;
        }
        let off = self.list_offset();
        for (i, it) in self.items.iter().enumerate().skip(off).take(LIST_ROWS) {
            let r = list_row(i - off);
            let Some(t) = story.thread(&it.key) else {
                continue;
            };
            let sel = i == self.sel;
            let mark = if !it.read {
                if (time * 2.0) as i32 % 2 == 0 {
                    "NEW"
                } else {
                    ""
                }
            } else if it.left.is_some() && it.answered.is_none() && !it.lapsed {
                "!"
            } else if it.answered.is_some() {
                "OK"
            } else {
                ""
            };
            let from: String = t.from.chars().take(12).collect();
            kit::row(c, r, sel, &from, mark);
        }
        let n = self.items.len();
        if n > LIST_ROWS {
            let (y0, y1) = (list_row(0).y, list_row(LIST_ROWS - 1).bottom());
            let span = (y1 - y0) as f32;
            let top = y0 + (span * off as f32 / n as f32) as i32;
            let len = (span * LIST_ROWS as f32 / n as f32) as i32;
            c.vline(LIST.right() - 2, top, top + len, MID);
        }
        let item = &self.items[self.sel.min(self.items.len() - 1)];
        let Some(t) = story.thread(&item.key) else {
            return;
        };
        let inner = kit::panel(c, PANE, if t.doc { "DOCUMENT" } else { "MESSAGE" }, true);
        art::ornate(c, PANE, MID);
        art::portrait(c, inner.x, inner.y, art::Who::from_sender(&t.from), time);
        let hx = inner.x + art::PORTRAIT_W + 4;
        c.text(hx, inner.y + 1, &format!("FROM  {}", t.from), BRIGHT);
        if let Some(left) = item
            .left
            .filter(|_| item.answered.is_none() && !item.lapsed)
        {
            let s = format!("{:>2} S", left.ceil() as i32);
            c.text_right(
                inner.right(),
                inner.y,
                &s,
                if (time * 3.0) as i32 % 2 == 0 {
                    BRIGHT
                } else {
                    MID
                },
            );
        }
        c.text(hx, inner.y + 10, &format!("RE  {}", t.subject), MID);
        c.hline(inner.x, inner.right() - 1, inner.y + 20, DIM);
        let lines = body_lines(story, &item.key);
        let rows = body_rows(story, &item.key);
        let mut budget = self.typed as usize;
        for (r, line) in lines.iter().skip(self.scroll).take(rows).enumerate() {
            let n = line.chars().count();
            let shown = budget.min(n);
            budget = budget.saturating_sub(n + 1);
            let text: String = line.chars().take(shown).collect();
            c.text(inner.x, inner.y + 23 + r as i32 * 8, &text, MID);
            if shown < n {
                break;
            }
        }
        if lines.len() > rows {
            let more = format!("{} MORE", kit::key_label("L/R"));
            let w = PixelCanvas::text_width(&more);
            c.fill_rect(PANE.right() - w - 8, PANE.y, w + 4, 1, BLACK);
            c.text(PANE.right() - w - 6, PANE.y - 3, &more, MID);
            let more = self.scroll + rows < lines.len();
            let x = inner.right() - 5;
            let y0 = inner.y + 22;
            let y1 = y0 + rows as i32 * 8 - 3;
            c.vline(x, y0, y1, DIM);
            let span = (y1 - y0 - 3).max(1) as f32;
            let top = y0 + (span * self.scroll as f32 / (lines.len() - rows).max(1) as f32) as i32;
            c.fill_rect(x - 1, top, 3, 4, if more { BRIGHT } else { MID });
        }
        let shown = self.replies_shown(story, flags, item);
        if let Some(a) = item.answered {
            let label = t.replies.get(a).map(|r| r.label.as_str()).unwrap_or("");
            let y = PANE.bottom() - 15;
            c.hline(inner.x, inner.right() - 1, y - 4, DIM);
            c.text(inner.x, y, "SENT", DIM);
            let w = PixelCanvas::text_width("SENT") + 6;
            let l: String = label.chars().take(((inner.w - w) / 6) as usize).collect();
            c.text(inner.x + w, y, &l, MID);
        } else if item.lapsed {
            let y = PANE.bottom() - 15;
            c.hline(inner.x, inner.right() - 1, y - 4, DIM);
            c.text(inner.x, y, "NO ANSWER. THE LINE WENT QUIET.", MID);
        } else if !shown.is_empty() {
            let top = reply_rect(0, shown.len()).y;
            c.hline(inner.x, inner.right() - 1, top - 3, DIM);
            for (i, (label, ok)) in shown.iter().enumerate() {
                let r = reply_rect(i, shown.len());
                let txt: String = format!("{} {}", i + 1, label)
                    .chars()
                    .take(((r.w - 6) / 6) as usize)
                    .collect();
                if i == self.reply && *ok {
                    kit::row(c, r, true, &txt, "");
                } else if *ok {
                    kit::row(c, r, false, &txt, "");
                } else {
                    c.text(r.x + 3, r.y + 2, &txt, DIM);
                }
            }
        }
        let _ = CONTENT;
    }
}

impl crate::story::Reply {
    pub fn locked_label_or(&self, d: &str) -> String {
        if self.locked_label.is_empty() {
            d.to_string()
        } else {
            self.locked_label.clone()
        }
    }
}

/// The body wrapped to the pane, one paragraph per entry in the RON list.
pub fn body_lines(story: &Story, key: &str) -> Vec<String> {
    let Some(t) = story.thread(key) else {
        return vec![];
    };
    let mut out = Vec::new();
    for (i, p) in t.body.iter().enumerate() {
        if i > 0 {
            out.push(String::new());
        }
        out.extend(kit::wrap(p, BODY_COLS));
    }
    out
}

/// How many body lines fit above the replies.
pub fn body_rows(story: &Story, key: &str) -> usize {
    let n = story.thread(key).map(|t| t.replies.len()).unwrap_or(0) as i32;
    let body_top = PANE.y + 4 + 23;
    let limit = if n == 0 {
        PANE.bottom() - 5
    } else {
        PANE.bottom() - 5 - n * ROW_H - 4
    };
    ((limit - body_top) / 8).max(3) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inbox_with(keys: &[&str], story: &Story) -> Inbox {
        let mut i = Inbox::default();
        for k in keys {
            assert!(i.deliver(k, story), "story is missing thread {k}");
        }
        i
    }

    fn first_with_replies(story: &Story) -> String {
        let mut keys: Vec<&String> = story
            .threads
            .iter()
            .filter(|(_, t)| !t.replies.is_empty())
            .map(|(k, _)| k)
            .collect();
        keys.sort();
        keys[0].clone()
    }

    #[test]
    fn deliver_is_idempotent_and_ignores_unknown_keys() {
        let story = Story::builtin();
        let k = first_with_replies(&story);
        let mut i = Inbox::default();
        assert!(i.deliver(&k, &story));
        assert!(!i.deliver(&k, &story));
        assert!(!i.deliver("no_such_thread_zzz", &story));
        assert_eq!(i.items.len(), 1);
        assert_eq!(i.unread(), 1);
    }

    #[test]
    fn reading_marks_read_and_reply_needs_confirmation() {
        let story = Story::builtin();
        let k = first_with_replies(&story);
        let mut i = inbox_with(&[&k], &story);
        let flags = BTreeSet::new();
        let ev = i.update(0.016, &Input::default(), &story, &flags);
        assert_eq!(ev, vec![CommsEvent::Opened(k.clone())]);
        assert_eq!(i.unread(), 0);
        // Pressing 1 only highlights.
        let ev = i.update(0.016, &Input::with_pressed(&[Key::N1]), &story, &flags);
        assert!(ev.is_empty());
        assert!(i.items[0].answered.is_none());
        let ev = i.update(0.016, &Input::with_pressed(&[Key::Enter]), &story, &flags);
        assert_eq!(ev, vec![CommsEvent::Sent { key: k, reply: 0 }]);
        // Answered once: Enter again does nothing.
        assert!(i
            .update(0.016, &Input::with_pressed(&[Key::Enter]), &story, &flags)
            .is_empty());
    }

    #[test]
    fn locked_replies_cannot_be_sent() {
        let story = Story::builtin();
        let (k, idx) = story
            .threads
            .iter()
            .find_map(|(k, t)| {
                t.replies
                    .iter()
                    .position(|r| !r.requires.is_empty())
                    .map(|i| (k.clone(), i))
            })
            .expect("the story should have at least one gated reply (the final call)");
        let mut i = inbox_with(&[&k], &story);
        let flags = BTreeSet::new();
        i.update(0.016, &Input::default(), &story, &flags);
        let key = [Key::N1, Key::N2, Key::N3][idx];
        i.update(0.016, &Input::with_pressed(&[key]), &story, &flags);
        let ev = i.update(0.016, &Input::with_pressed(&[Key::Enter]), &story, &flags);
        assert!(ev.is_empty(), "gated reply must not send");
        // With the flags it sends.
        let mut flags = BTreeSet::new();
        for f in &story.threads[&k].replies[idx].requires {
            flags.insert(f.clone());
        }
        let ev = i.update(0.016, &Input::with_pressed(&[Key::Enter]), &story, &flags);
        assert!(matches!(ev.as_slice(), [CommsEvent::Sent { .. }]));
    }

    #[test]
    fn expiring_threads_lapse_once() {
        let story = Story::builtin();
        let Some((k, t)) = story.threads.iter().find(|(_, t)| t.expires.is_some()) else {
            panic!("story needs one timed thread")
        };
        let mut i = inbox_with(&[k], &story);
        let total = t.expires.unwrap();
        assert!(i.tick(total * 0.5).is_empty());
        assert_eq!(i.tick(total), vec![CommsEvent::Lapsed(k.clone())]);
        assert!(i.tick(10.0).is_empty());
        assert!(i.urgent() == false);
    }

    #[test]
    fn every_thread_fits_its_pane_or_scrolls() {
        let story = Story::builtin();
        for (k, t) in &story.threads {
            assert!(!t.body.is_empty(), "{k} has no body");
            assert!(t.replies.len() <= 3, "{k}: at most three replies fit");
            assert!(
                t.from.chars().count() <= 12,
                "{k}: sender '{}' is too long for the inbox",
                t.from
            );
            assert!(t.subject.chars().count() <= 24, "{k}: subject too long");
            for r in &t.replies {
                assert!(
                    r.label.chars().count() <= 31,
                    "{k}: reply '{}' is too long",
                    r.label
                );
            }
        }
    }

    #[test]
    fn draws_every_thread_without_panicking() {
        let story = Story::builtin();
        let mut c = PixelCanvas::new(320, 200);
        let flags = BTreeSet::new();
        for k in story.threads.keys() {
            let mut i = inbox_with(&[k], &story);
            i.update(1.0, &Input::default(), &story, &flags);
            i.draw(&mut c, &story, &flags, 0.0);
        }
    }
}
