//! End of night: the ledger, the log entry you write, and what to spend on.

use std::collections::BTreeSet;

use dust_engine::pixel::PixelCanvas;

use crate::art;
use crate::audio::Sfx;
use crate::chrome;
use crate::input::{Input, Key};
use crate::kit::{self, Rect};
use crate::palette::*;
use crate::save::Save;
use crate::shift::NightResult;
use crate::story::Story;

pub struct Upgrade {
    pub id: &'static str,
    pub name: &'static str,
    pub cost: u32,
    pub blurb: &'static str,
}

pub const UPGRADES: [Upgrade; 4] = [
    Upgrade {
        id: "capacitor",
        name: "BEACON CAPACITOR",
        cost: 60,
        blurb: "PULSE RECHARGES IN 3 S",
    },
    Upgrade {
        id: "lens",
        name: "SWEEP LENS",
        cost: 80,
        blurb: "LONGER SWEEP AND PULSE",
    },
    Upgrade {
        id: "autoplot",
        name: "AUTOPLOT",
        cost: 120,
        blurb: "[P] PLOTS AROUND KNOWN ROCK",
    },
    Upgrade {
        id: "dish",
        name: "RELAY DISH",
        cost: 70,
        blurb: "DISH FINDS PAY 25% MORE",
    },
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    Log,
    Shop,
}

pub struct Report {
    pub result: NightResult,
    pub upkeep: u32,
    credits: u32,
    flags: BTreeSet<String>,
    upgrades: BTreeSet<String>,
    stage: Stage,
    sel: usize,
    wrote: Option<usize>,
    ships_home: u32,
    ships_lost: u32,
    endings_seen: BTreeSet<String>,
    pets: u32,
    slow: bool,
    pub time: f32,
}

pub fn upkeep(night: usize) -> u32 {
    12 + 6 * night as u32
}

impl Report {
    pub fn new(result: NightResult, save: &Save, story: &Story) -> Self {
        let upkeep = upkeep(result.night).min(result.credits_end);
        let has_log = !story.night(result.night).log_choices.is_empty();
        Self {
            credits: result.credits_end - upkeep,
            flags: result.flags.clone(),
            upgrades: save.upgrades.clone(),
            stage: if has_log { Stage::Log } else { Stage::Shop },
            sel: 0,
            wrote: None,
            ships_home: save.ships_home + result.home,
            ships_lost: save.ships_lost + result.lost,
            endings_seen: save.endings_seen.clone(),
            pets: save.pets + result.pets,
            slow: save.slow,
            upkeep,
            result,
            time: 0.0,
        }
    }

    #[allow(dead_code)]
    pub fn credits(&self) -> u32 {
        self.credits
    }

    pub fn can_buy(&self, i: usize) -> bool {
        i < UPGRADES.len()
            && !self.upgrades.contains(UPGRADES[i].id)
            && self.credits >= UPGRADES[i].cost
    }

    /// Where each selectable row is drawn (same layout as `render`), for the mouse.
    fn row_rects(&self, story: &Story) -> Vec<Rect> {
        let inner = Rect::new(158, 30, 158, 136).inset(4);
        let mut out = Vec::new();
        match self.stage {
            Stage::Log => {
                let n = story.night(self.result.night);
                let mut y = inner.y + 2;
                y += kit::wrap(&n.log_prompt, 24).len() as i32 * 8 + 6;
                for ch in &n.log_choices {
                    let h = kit::wrap(&ch.label, 22).len() as i32 * 8 + 3;
                    out.push(Rect::new(inner.x - 1, y - 2, inner.w + 2, h));
                    y += h + 3;
                }
            }
            Stage::Shop => {
                let mut y = inner.y + 1;
                for u in UPGRADES.iter() {
                    let blurb = u
                        .blurb
                        .replace("[P]", &format!("[{}]", kit::key_label("P")));
                    let lines = kit::wrap(&blurb, 24).len() as i32;
                    out.push(Rect::new(inner.x, y, inner.w, 12 + lines * 8 + 3));
                    y += 12 + lines * 8 + 5;
                }
                out.push(Rect::new(inner.x, inner.bottom() - 13, inner.w, 12));
            }
        }
        out
    }

    fn rows(&self, story: &Story) -> usize {
        match self.stage {
            Stage::Log => story.night(self.result.night).log_choices.len(),
            Stage::Shop => UPGRADES.len() + 1,
        }
    }

    /// Returns the save to continue from once the player leaves the shop.
    pub fn update(&mut self, dt: f32, input: &Input, story: &Story) -> (Vec<Sfx>, Option<Save>) {
        self.time += dt;
        let mut sfx = Vec::new();
        let rows = self.rows(story).max(1);
        if input.pressed(Key::Down) || input.pressed(Key::Tab) {
            self.sel = (self.sel + 1) % rows;
            sfx.push(Sfx::Select);
        }
        if input.pressed(Key::Up) {
            self.sel = (self.sel + rows - 1) % rows;
            sfx.push(Sfx::Select);
        }
        for (i, k) in [Key::N1, Key::N2, Key::N3, Key::N4, Key::N5]
            .iter()
            .enumerate()
        {
            if input.pressed(*k) && i < rows {
                self.sel = i;
            }
        }
        // Mouse: hover moves the highlight, a click picks.
        let mut clicked = false;
        if let Some(m) = input.mouse {
            if input.mouse_moved || input.click {
                if let Some(i) = self.row_rects(story).iter().position(|r| r.contains(m)) {
                    if i != self.sel {
                        self.sel = i;
                        sfx.push(Sfx::Select);
                    }
                    clicked = input.click;
                }
            }
        }
        let pick = clicked
            || input.pressed(Key::Enter)
            || input.pressed(Key::Space)
            || [Key::N1, Key::N2, Key::N3, Key::N4, Key::N5]
                .iter()
                .any(|k| input.pressed(*k));
        if !pick {
            return (sfx, None);
        }
        match self.stage {
            Stage::Log => {
                let choices = &story.night(self.result.night).log_choices;
                if let Some(c) = choices.get(self.sel) {
                    self.flags.insert(c.flag.clone());
                    self.wrote = Some(self.sel);
                    self.stage = Stage::Shop;
                    self.sel = 0;
                    sfx.push(Sfx::Confirm);
                }
            }
            Stage::Shop => {
                if self.sel == UPGRADES.len() {
                    sfx.push(Sfx::Confirm);
                    return (sfx, Some(self.finish()));
                }
                if self.can_buy(self.sel) {
                    self.credits -= UPGRADES[self.sel].cost;
                    self.upgrades.insert(UPGRADES[self.sel].id.to_string());
                    sfx.push(Sfx::Home);
                } else {
                    sfx.push(Sfx::Deny);
                }
            }
        }
        (sfx, None)
    }

    pub fn finish(&self) -> Save {
        Save {
            night: self.result.night + 1,
            credits: self.credits,
            upgrades: self.upgrades.clone(),
            flags: self.flags.clone(),
            ships_home: self.ships_home,
            ships_lost: self.ships_lost,
            inbox: self.result.inbox.clone(),
            endings_seen: self.endings_seen.clone(),
            pets: self.pets,
            slow: self.slow,
        }
    }

    /// Ledger figures roll up one after another as the report opens.
    fn roll(&self, v: u32, slot: usize) -> u32 {
        let t = ((self.time - 0.15 - slot as f32 * 0.25) / 0.45).clamp(0.0, 1.0);
        (v as f32 * t).round() as u32
    }

    pub fn last_night(&self, story: &Story) -> bool {
        self.result.night + 1 >= story.night_count()
    }

    pub fn render(&self, c: &mut PixelCanvas, story: &Story) {
        c.clear(BLACK);
        chrome::status_bar(
            c,
            &story.station,
            self.result.night,
            480.0,
            self.result.credits_end,
        );
        let title = &story.night(self.result.night).title;
        c.text(
            5,
            15,
            &format!("NIGHT {:02} COMPLETE  {}", self.result.night + 1, title),
            BRIGHT,
        );
        c.hline(3, 316, 24, DIM);

        // Ledger.
        let left = Rect::new(4, 30, 150, 136);
        let inner = kit::panel(c, left, "LEDGER", false);
        let mut y = inner.y + 2;
        let r = &self.result;
        for (label, value, hot) in [
            ("SHIPS HOME", self.roll(r.home, 0).to_string(), r.home > 0),
            ("SHIPS LOST", self.roll(r.lost, 1).to_string(), r.lost > 0),
        ] {
            kit::kv(
                c,
                inner.x,
                y,
                inner.w,
                label,
                &value,
                if hot { BRIGHT } else { DIM },
            );
            y += 10;
        }
        y += 4;
        c.hline(inner.x, inner.right() - 1, y - 2, DIM);
        kit::kv(
            c,
            inner.x,
            y,
            inner.w,
            "TOLLS",
            &format!("+{}", kit::credits(self.roll(r.tolls, 2))),
            BRIGHT,
        );
        y += 10;
        if r.earned_other > 0 {
            kit::kv(
                c,
                inner.x,
                y,
                inner.w,
                "OTHER",
                &format!("+{}", kit::credits(self.roll(r.earned_other, 3))),
                BRIGHT,
            );
            y += 10;
        }
        kit::kv(
            c,
            inner.x,
            y,
            inner.w,
            "UPKEEP",
            &format!("-{}", self.roll(self.upkeep, 4)),
            MID,
        );
        y += 12;
        c.hline(inner.x, inner.right() - 1, y - 3, MID);
        kit::kv(
            c,
            inner.x,
            y,
            inner.w,
            "BALANCE",
            &kit::credits(self.roll(self.credits, 5)),
            BRIGHT,
        );
        y += 16;
        if let Some(i) = self.wrote {
            let ch = &story.night(r.night).log_choices[i];
            c.text(inner.x, y, "LOG ENTRY", DIM);
            for (k, line) in kit::wrap(&ch.label, 22).iter().enumerate() {
                c.text(inner.x, y + 9 + k as i32 * 8, line, MID);
            }
        }
        // The Choir's key so far: the long goal, one cell per tone.
        let found: Vec<bool> = (1..=7)
            .map(|n| self.flags.contains(&format!("note_{n}")))
            .collect();
        if found.iter().any(|f| *f) {
            let ky = inner.bottom() - 8;
            c.text(inner.x, ky, "KEY", MID);
            for (i, lit) in found.iter().enumerate() {
                let x = inner.x + 24 + i as i32 * 11;
                if *lit {
                    c.fill_rect(x, ky, 8, 7, BRIGHT);
                } else {
                    c.rect(x, ky, 8, 7, DIM);
                }
            }
            let n = found.iter().filter(|f| **f).count();
            c.text_right(
                inner.right(),
                ky,
                &format!("{n}/7"),
                if n == 7 { BRIGHT } else { MID },
            );
        }

        // Tomorrow: an open question to sleep on.
        let teaser = &story.night(r.night).teaser;
        if !teaser.is_empty() && self.time > 1.6 {
            let lines = kit::wrap(teaser, 42);
            c.text(6, 171, "TOMORROW", MID);
            for (k, l) in lines.iter().take(2).enumerate() {
                c.text(60, 171 + k as i32 * 8, l, DIM);
            }
        }

        // Right: the log prompt, then the shop.
        let right = Rect::new(158, 30, 158, 136);
        match self.stage {
            Stage::Log => {
                let inner = kit::panel(c, right, "WRITE YOUR LOG", true);
                art::dawn(
                    c,
                    Rect::new(inner.x, inner.bottom() - 46, inner.w, 46),
                    self.time,
                    r.home,
                    r.lost,
                );
                let n = story.night(r.night);
                let mut y = inner.y + 2;
                for line in kit::wrap(&n.log_prompt, 24) {
                    c.text(inner.x, y, &line, BRIGHT);
                    y += 8;
                }
                y += 6;
                for (i, ch) in n.log_choices.iter().enumerate() {
                    let lines = kit::wrap(&ch.label, 22);
                    let h = lines.len() as i32 * 8 + 3;
                    if i == self.sel {
                        c.fill_rect(inner.x - 1, y - 2, inner.w + 2, h, BRIGHT);
                    }
                    c.text(
                        inner.x + 2,
                        y,
                        &format!("{}", i + 1),
                        if i == self.sel { BLACK } else { DIM },
                    );
                    for (k, l) in lines.iter().enumerate() {
                        c.text(
                            inner.x + 12,
                            y + k as i32 * 8,
                            l,
                            if i == self.sel { BLACK } else { MID },
                        );
                    }
                    y += h + 3;
                }
            }
            Stage::Shop => {
                let inner = kit::panel(c, right, "STATION UPGRADES", true);
                let mut y = inner.y + 1;
                for (i, u) in UPGRADES.iter().enumerate() {
                    let owned = self.upgrades.contains(u.id);
                    let price = if owned {
                        "OWNED".to_string()
                    } else {
                        format!("{} CR", u.cost)
                    };
                    let sel = i == self.sel;
                    kit::row(c, Rect::new(inner.x, y, inner.w, 10), sel, u.name, &price);
                    let dim = if owned || self.credits >= u.cost {
                        MID
                    } else {
                        DIM
                    };
                    let blurb = u
                        .blurb
                        .replace("[P]", &format!("[{}]", kit::key_label("P")));
                    for (k, l) in kit::wrap(&blurb, 24).iter().enumerate() {
                        c.text(
                            inner.x + 3,
                            y + 12 + k as i32 * 8,
                            l,
                            if sel { BRIGHT } else { dim },
                        );
                    }
                    y += 12 + kit::wrap(&blurb, 24).len() as i32 * 8 + 5;
                }
                let go = Rect::new(inner.x, inner.bottom() - 13, inner.w, 12);
                let last = self.last_night(story);
                kit::button(
                    c,
                    go,
                    if last {
                        "FINISH SHIFT"
                    } else {
                        "SLEEP. NEXT NIGHT"
                    },
                    self.sel == UPGRADES.len(),
                    true,
                );
            }
        }
        let mut x = 6;
        x = kit::hint(c, x, 189, "UP/DN", "SELECT");
        kit::hint(
            c,
            x,
            189,
            "ENTER",
            if self.stage == Stage::Log {
                "WRITE"
            } else {
                "BUY / CONTINUE"
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(credits: u32, night: usize) -> NightResult {
        NightResult {
            night,
            home: 3,
            lost: 1,
            tolls: credits,
            earned_other: 0,
            credits_end: credits,
            flags: Default::default(),
            inbox: Vec::new(),
            pets: 0,
        }
    }

    fn press(r: &mut Report, story: &Story, k: Key) -> Option<Save> {
        r.update(0.016, &Input::with_pressed(&[k]), story).1
    }

    #[test]
    fn log_entry_sets_its_flag_then_opens_the_shop() {
        let story = Story::builtin();
        let mut r = Report::new(result(100, 0), &Save::default(), &story);
        press(&mut r, &story, Key::Down);
        press(&mut r, &story, Key::Enter);
        assert!(r.flags.contains("log1_book"));
        assert_eq!(r.stage, Stage::Shop);
    }

    #[test]
    fn upkeep_is_charged_but_never_below_zero() {
        let story = Story::builtin();
        let r = Report::new(result(5, 2), &Save::default(), &story);
        assert_eq!(r.credits(), 0);
        let r = Report::new(result(100, 0), &Save::default(), &story);
        assert_eq!(r.credits(), 100 - upkeep(0));
    }

    #[test]
    fn shop_buys_once_checks_the_price_and_continues_with_a_save() {
        let story = Story::builtin();
        let mut r = Report::new(result(200, 1), &Save::default(), &story);
        press(&mut r, &story, Key::Enter); // log choice 1
        let before = r.credits();
        press(&mut r, &story, Key::Enter); // buy capacitor
        assert_eq!(r.credits(), before - 60);
        assert!(!r.can_buy(0), "already owned");
        press(&mut r, &story, Key::Enter); // buying again is denied, no charge
        assert_eq!(r.credits(), before - 60);
        for _ in 0..UPGRADES.len() {
            press(&mut r, &story, Key::Down);
        }
        let save = press(&mut r, &story, Key::Enter).expect("continue returns a save");
        assert_eq!(save.night, 2);
        assert!(save.upgrades.contains("capacitor"));
        assert_eq!(save.credits, before - 60);
        assert_eq!(save.ships_home, 3);
    }

    #[test]
    fn cannot_buy_what_you_cannot_afford() {
        let story = Story::builtin();
        let mut r = Report::new(result(30, 0), &Save::default(), &story);
        press(&mut r, &story, Key::Enter);
        let c = r.credits();
        press(&mut r, &story, Key::Enter);
        assert_eq!(r.credits(), c);
        assert!(r.upgrades.is_empty());
    }

    #[test]
    fn renders_both_stages() {
        let story = Story::builtin();
        let mut r = Report::new(result(150, 0), &Save::default(), &story);
        let mut c = PixelCanvas::new(320, 200);
        r.render(&mut c, &story);
        press(&mut r, &story, Key::Enter);
        r.render(&mut c, &story);
        assert!(c.pixels().chunks(4).any(|p| p[1] > 0));
    }
}
