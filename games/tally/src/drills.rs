//! The drills: small windowless state machines. Each is driven with `update(dt, &Input)` and
//! hands back an `Outcome` when it is finished.

use crate::audio::Sfx;
use crate::bj::{self, Act, DEVIATIONS};
use crate::cards::{deck, true_count, Card, Rng, Shoe, System};
use crate::input::{Input, Key};

/// What a finished drill reports.
#[derive(Clone, Debug, Default)]
pub struct Outcome {
    /// Skill, 0..=1: what stars are measured on.
    pub acc: f32,
    pub lines: Vec<String>,
    /// Chips won or lost, for table drills (luck, shown but not scored).
    pub profit: Option<i32>,
    /// The player was thrown out (heat) or went broke.
    pub failed: bool,
    /// Story flags raised by what happened at the table.
    pub flags: Vec<(String, i32)>,
}

/// A short flash of feedback.
#[derive(Clone, Debug)]
pub struct Fb {
    pub good: bool,
    pub text: String,
    pub t: f32,
}

impl Fb {
    pub fn new(good: bool, text: impl Into<String>) -> Self {
        Self { good, text: text.into(), t: 0.0 }
    }
}

pub fn pct(right: u32, total: u32) -> f32 {
    if total == 0 {
        0.0
    } else {
        right as f32 / total as f32
    }
}

/// Decks, shuffled, cut to `n` cards.
pub fn shuffled_cards(n: usize, rng: &mut Rng) -> Vec<Card> {
    let mut v: Vec<Card> = deck();
    while v.len() < n {
        v.extend(deck());
    }
    rng.shuffle(&mut v);
    v.truncate(n);
    v
}

// ---- flash: name the tag --------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Flash {
    pub sys: System,
    pub cards: Vec<Card>,
    pub idx: usize,
    pub right: u32,
    pub wrong: u32,
    pub streak: u32,
    pub best_streak: u32,
    pub fb: Option<Fb>,
    /// Seconds allowed in all (0 = untimed).
    pub limit: f32,
    pub left: f32,
    pub elapsed: f32,
    pub started: bool,
}

impl Flash {
    pub fn new(sys: System, n: usize, limit: f32, rng: &mut Rng) -> Self {
        Self { sys, cards: shuffled_cards(n, rng), idx: 0, right: 0, wrong: 0, streak: 0, best_streak: 0, fb: None, limit, left: limit, elapsed: 0.0, started: false }
    }

    pub fn current(&self) -> Option<Card> {
        self.cards.get(self.idx).copied()
    }

    /// The tag the keys say, if any: left/right/down, doubled while Fast is held.
    pub fn read_tag(&self, inp: &Input) -> Option<i32> {
        if let Some(t) = inp.pressed.iter().find_map(|k| if let Key::Tag(t) = k { Some(*t as i32) } else { None }) {
            return Some(t.clamp(-self.sys.span(), self.sys.span()));
        }
        let big = self.sys.span() == 2 && inp.held(Key::Fast);
        let m = if big { 2 } else { 1 };
        if inp.pressed(Key::Right) {
            Some(m)
        } else if inp.pressed(Key::Left) {
            Some(-m)
        } else if inp.pressed(Key::Down) {
            Some(0)
        } else {
            None
        }
    }

    pub fn answer(&mut self, tag: i32, sfx: &mut Vec<Sfx>) {
        let Some(c) = self.current() else { return };
        let want = self.sys.tag(c.rank);
        if tag == want {
            self.right += 1;
            self.streak += 1;
            self.best_streak = self.best_streak.max(self.streak);
            self.fb = Some(Fb::new(true, "OK"));
            sfx.push(Sfx::Tick);
        } else {
            self.wrong += 1;
            self.streak = 0;
            self.fb = Some(Fb::new(false, format!("{} IS {:+}", c.label(), want)));
            sfx.push(Sfx::Deny);
        }
        self.idx += 1;
    }

    pub fn update(&mut self, dt: f32, inp: &Input, sfx: &mut Vec<Sfx>) -> Option<Outcome> {
        if let Some(f) = &mut self.fb {
            f.t += dt;
        }
        if self.started {
            self.elapsed += dt;
            if self.limit > 0.0 {
                self.left = (self.left - dt).max(0.0);
            }
        }
        if let Some(t) = self.read_tag(inp) {
            self.started = true;
            self.answer(t, sfx);
        }
        let timed_out = self.limit > 0.0 && self.left <= 0.0;
        if self.idx >= self.cards.len() || timed_out {
            let n = self.cards.len() as u32;
            let mut lines = vec![format!("{} OF {} RIGHT", self.right, n), format!("BEST STREAK {}", self.best_streak), format!("{:.1} SECONDS", self.elapsed)];
            if timed_out && self.idx < self.cards.len() {
                lines.push("TIME RAN OUT".into());
            }
            return Some(Outcome { acc: pct(self.right, n), lines, ..Default::default() });
        }
        None
    }
}

// ---- count: keep the running count and say it at the end -----------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountMode {
    /// One card at a time.
    Single,
    /// Two at a time: pairs cancel.
    Pairs,
    /// A whole deck with one card missing. End on zero and the missing card is a 7, 8 or 9.
    DeckZero,
    /// Hands dealt round a table from a small shoe; asks the running and the true count.
    Shoe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CPhase {
    Show,
    AskRc,
    AskTc,
    Reveal,
}

#[derive(Clone, Debug)]
pub struct Count {
    pub sys: System,
    pub mode: CountMode,
    pub trials: u32,
    pub trial: u32,
    pub cps: f32,
    pub n: usize,
    pub decks: u8,
    pub groups: Vec<Vec<Card>>,
    pub g: usize,
    pub t: f32,
    pub phase: CPhase,
    pub entry: i32,
    pub hidden: Option<Card>,
    pub rc: i32,
    pub decks_left: f32,
    pub right: u32,
    pub asked: u32,
    pub last_ok: bool,
    pub last_tc_ok: Option<bool>,
    pub pulled: Vec<Card>,
    pub shown: Vec<Card>,
    pub rng: Rng,
}

impl Count {
    pub fn new(sys: System, mode: CountMode, trials: u32, n: usize, cps: f32, seed: u64) -> Self {
        let mut c = Self { sys, mode, trials, trial: 0, cps, n, decks: 2, groups: vec![], g: 0, t: 0.0, phase: CPhase::Show, entry: 0, hidden: None, rc: 0, decks_left: 1.0, right: 0, asked: 0, last_ok: false, last_tc_ok: None, pulled: vec![], shown: vec![], rng: Rng::new(seed) };
        c.deal_trial();
        c
    }

    fn deal_trial(&mut self) {
        self.g = 0;
        self.t = 0.0;
        self.phase = CPhase::Show;
        self.entry = 0;
        self.hidden = None;
        self.shown.clear();
        self.last_tc_ok = None;
        let mut cards = match self.mode {
            CountMode::DeckZero => {
                let mut d = shuffled_cards(52, &mut self.rng);
                // The missing card is always a 7, 8 or 9 on the first trials, so zero is the clean answer.
                let pos = d.iter().position(|c| (7..=9).contains(&c.rank) || self.trial >= 2).unwrap_or(0);
                let pick = if self.trial >= 1 { self.rng.range(52) as usize } else { pos };
                self.hidden = Some(d.remove(pick.min(d.len() - 1)));
                d
            }
            CountMode::Shoe => {
                let mut shoe = Shoe::new(self.decks, 0.9, &mut self.rng);
                let mut v = Vec::new();
                for _ in 0..self.n {
                    v.push(shoe.draw());
                }
                self.decks_left = shoe.decks_left_half();
                self.pulled = v.clone();
                v
            }
            _ => shuffled_cards(self.n, &mut self.rng),
        };
        let size = match self.mode {
            CountMode::Pairs => 2,
            CountMode::Shoe => 0,
            _ => 1,
        };
        self.groups.clear();
        if size == 0 {
            while !cards.is_empty() {
                let k = (2 + self.rng.range(4) as usize).min(cards.len());
                self.groups.push(cards.drain(..k).collect());
            }
        } else {
            while !cards.is_empty() {
                let k = size.min(cards.len());
                self.groups.push(cards.drain(..k).collect());
            }
        }
        let all: Vec<Card> = self.groups.iter().flatten().copied().collect();
        self.rc = self.sys.count(&all);
    }

    fn group_time(&self) -> f32 {
        let k = self.groups.get(self.g).map_or(1, |g| g.len()) as f32;
        k / self.cps.max(0.1)
    }

    pub fn current(&self) -> &[Card] {
        self.groups.get(self.g).map(|g| g.as_slice()).unwrap_or(&[])
    }

    pub fn true_answer(&self) -> i32 {
        true_count(self.rc, self.decks_left)
    }

    pub fn update(&mut self, dt: f32, inp: &Input, sfx: &mut Vec<Sfx>) -> Option<Outcome> {
        match self.phase {
            CPhase::Show => {
                self.t += dt;
                if inp.pressed(Key::Act) {
                    self.t = self.group_time();
                }
                if self.t >= self.group_time() {
                    let cur: Vec<Card> = self.current().to_vec();
                    self.shown.extend(cur);
                    self.t = 0.0;
                    self.g += 1;
                    sfx.push(Sfx::Card);
                    if self.g >= self.groups.len() {
                        self.phase = CPhase::AskRc;
                        self.entry = 0;
                    }
                }
            }
            CPhase::AskRc | CPhase::AskTc => {
                let step = if inp.held(Key::Fast) { 5 } else { 1 };
                if inp.pressed(Key::Up) || inp.pressed(Key::Right) {
                    self.entry += step;
                    sfx.push(Sfx::Move);
                }
                if inp.pressed(Key::Down) || inp.pressed(Key::Left) {
                    self.entry -= step;
                    sfx.push(Sfx::Move);
                }
                if inp.confirm() {
                    if self.phase == CPhase::AskRc {
                        self.asked += 1;
                        self.last_ok = self.entry == self.rc;
                        if self.last_ok {
                            self.right += 1;
                        }
                        sfx.push(if self.last_ok { Sfx::Confirm } else { Sfx::Deny });
                        if self.mode == CountMode::Shoe {
                            self.phase = CPhase::AskTc;
                            self.entry = 0;
                        } else {
                            self.phase = CPhase::Reveal;
                        }
                    } else {
                        self.asked += 1;
                        let ok = self.entry == self.true_answer();
                        self.last_tc_ok = Some(ok);
                        if ok {
                            self.right += 1;
                        }
                        sfx.push(if ok { Sfx::Confirm } else { Sfx::Deny });
                        self.phase = CPhase::Reveal;
                    }
                }
            }
            CPhase::Reveal => {
                if inp.confirm() || inp.pressed(Key::Act) {
                    self.trial += 1;
                    if self.trial >= self.trials {
                        let acc = pct(self.right, self.asked);
                        let lines = vec![format!("{} OF {} ANSWERS RIGHT", self.right, self.asked), format!("{:.1} CARDS A SECOND", self.cps)];
                        return Some(Outcome { acc, lines, ..Default::default() });
                    }
                    self.deal_trial();
                }
            }
        }
        None
    }
}

// ---- true count arithmetic ----------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TcKind {
    /// Look at the discard tray and say how many decks are left.
    DecksLeft,
    /// Running count and decks left in hand: say the true count.
    Divide,
}

#[derive(Clone, Debug)]
pub struct TcQuiz {
    pub kind: TcKind,
    pub n: u32,
    pub q: u32,
    pub right: u32,
    /// Question: running count and decks left (halves).
    pub rc: i32,
    pub decks_left: f32,
    pub decks: u8,
    /// The entry: half-decks for DecksLeft (2 = one deck), whole numbers for Divide.
    pub entry: i32,
    pub fb: Option<Fb>,
    pub rng: Rng,
}

impl TcQuiz {
    pub fn new(kind: TcKind, n: u32, decks: u8, seed: u64) -> Self {
        let mut s = Self { kind, n, q: 0, right: 0, rc: 0, decks_left: 1.0, decks, entry: 0, fb: None, rng: Rng::new(seed) };
        s.ask();
        s
    }

    fn ask(&mut self) {
        let halves = 1 + self.rng.range(self.decks as u32 * 2 - 1) as i32; // 0.5 ..= decks - 0.5
        self.decks_left = halves as f32 / 2.0;
        self.rc = self.rng.range(25) as i32 - 6;
        self.entry = if self.kind == TcKind::DecksLeft { 2 } else { 0 };
    }

    /// The answer in the entry's own units.
    pub fn answer(&self) -> i32 {
        match self.kind {
            TcKind::DecksLeft => (self.decks_left * 2.0).round() as i32,
            TcKind::Divide => true_count(self.rc, self.decks_left),
        }
    }

    pub fn update(&mut self, dt: f32, inp: &Input, sfx: &mut Vec<Sfx>) -> Option<Outcome> {
        if let Some(f) = &mut self.fb {
            f.t += dt;
        }
        let step = if inp.held(Key::Fast) && self.kind == TcKind::Divide { 3 } else { 1 };
        if inp.pressed(Key::Up) || inp.pressed(Key::Right) {
            self.entry += step;
            sfx.push(Sfx::Move);
        }
        if inp.pressed(Key::Down) || inp.pressed(Key::Left) {
            self.entry -= step;
            sfx.push(Sfx::Move);
        }
        if self.kind == TcKind::DecksLeft {
            self.entry = self.entry.clamp(1, self.decks as i32 * 2);
        }
        if inp.confirm() {
            let want = self.answer();
            let ok = self.entry == want;
            if ok {
                self.right += 1;
                self.fb = Some(Fb::new(true, "RIGHT"));
                sfx.push(Sfx::Confirm);
            } else {
                let w = if self.kind == TcKind::DecksLeft { format!("{:.1} DECKS", want as f32 / 2.0) } else { format!("{:+}", want) };
                self.fb = Some(Fb::new(false, format!("IT WAS {w}")));
                sfx.push(Sfx::Deny);
            }
            self.q += 1;
            if self.q >= self.n {
                let acc = pct(self.right, self.n);
                return Some(Outcome { acc, lines: vec![format!("{} OF {} RIGHT", self.right, self.n)], ..Default::default() });
            }
            self.ask();
        }
        None
    }
}

// ---- strategy: what do you do? -----------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct StratQ {
    pub cards: Vec<Card>,
    pub up: Card,
    pub tc: Option<i32>,
    /// An insurance question instead of a play.
    pub insurance: bool,
    pub note: String,
}

#[derive(Clone, Debug)]
pub struct Strat {
    pub devs: bool,
    pub n: u32,
    pub q: u32,
    pub right: u32,
    pub cur: StratQ,
    pub fb: Option<Fb>,
    pub rng: Rng,
}

fn card_of(value: u8, rng: &mut Rng) -> Card {
    let suit = rng.range(4) as u8;
    let rank = match value {
        11 | 1 => 1,
        10 => 10 + rng.range(4) as u8,
        v => v,
    };
    Card::new(rank, suit)
}

fn hard_pair_of(total: u8, rng: &mut Rng) -> Vec<Card> {
    // Two cards with no ace summing to `total` (4..=20).
    loop {
        let a = 2 + rng.range(9) as u8; // 2..=10
        let b = total as i32 - a as i32;
        if (2..=10).contains(&b) {
            return vec![card_of(a, rng), card_of(b as u8, rng)];
        }
    }
}

impl Strat {
    pub fn new(devs: bool, n: u32, seed: u64) -> Self {
        let mut s = Self { devs, n, q: 0, right: 0, cur: StratQ { cards: vec![], up: Card::new(2, 0), tc: None, insurance: false, note: String::new() }, fb: None, rng: Rng::new(seed) };
        s.cur = s.make();
        s
    }

    fn make(&mut self) -> StratQ {
        let rng = &mut self.rng;
        if self.devs {
            if rng.chance(0.18) {
                let tc = rng.range(10) as i32 - 3;
                return StratQ { cards: hard_pair_of(12 + rng.range(8) as u8, rng), up: Card::new(1, rng.range(4) as u8), tc: Some(tc), insurance: true, note: "INSURANCE: TAKE IT AT +3 OR MORE".into() };
            }
            for _ in 0..200 {
                let d = DEVIATIONS[rng.range(DEVIATIONS.len() as u32) as usize];
                let (cards, ok) = match d.hand {
                    bj::DevHand::Hard(h) => {
                        let c = hard_pair_of(h, rng);
                        (c, true)
                    }
                    bj::DevHand::TenTen => (vec![card_of(10, rng), card_of(10, rng)], true),
                };
                let up = card_of(d.up, rng);
                if !ok || bj::find_dev(&cards, &up).is_none() {
                    continue;
                }
                // Mostly within two of the index, so the count really decides.
                let tc = d.at + rng.range(5) as i32 - 2;
                let note = format!("{}: {} AT {:+} OR MORE, {} BELOW", d.label, d.ge.name(), d.at, d.lt.name());
                return StratQ { cards, up, tc: Some(tc), insurance: false, note };
            }
        }
        loop {
            let kind = rng.range(10);
            let cards = if kind < 5 {
                hard_pair_of(5 + rng.range(13) as u8, rng) // hard 5..=17
            } else if kind < 8 {
                vec![card_of(11, rng), card_of(2 + rng.range(8) as u8, rng)] // soft 13..=20
            } else {
                let v = 2 + rng.range(9) as u8;
                let v = if v == 10 && rng.chance(0.5) { 11 } else { v };
                vec![card_of(v, rng), card_of(v, rng)]
            };
            let t = bj::total(&cards).0;
            if t >= 21 || (t == 20 && !bj::is_pair(&cards)) {
                continue;
            }
            let up = card_of(2 + rng.range(10) as u8, rng);
            return StratQ { cards, up, tc: None, insurance: false, note: String::new() };
        }
    }

    pub fn right_answer(&self) -> Act {
        bj::best(&self.cur.cards, &self.cur.up, self.cur.tc, true, true)
    }

    pub fn update(&mut self, dt: f32, inp: &Input, sfx: &mut Vec<Sfx>) -> Option<Outcome> {
        if let Some(f) = &mut self.fb {
            f.t += dt;
        }
        let ans: Option<bool> = if self.cur.insurance {
            if inp.pressed(Key::Ins) || inp.pressed(Key::Hit) {
                Some(self.cur.tc.unwrap_or(0) >= bj::INSURANCE_AT)
            } else if inp.pressed(Key::Stand) {
                Some(self.cur.tc.unwrap_or(0) < bj::INSURANCE_AT)
            } else {
                None
            }
        } else {
            let a = if inp.pressed(Key::Hit) {
                Some(Act::Hit)
            } else if inp.pressed(Key::Stand) {
                Some(Act::Stand)
            } else if inp.pressed(Key::Dbl) {
                Some(Act::Double)
            } else if inp.pressed(Key::Split) {
                Some(Act::Split)
            } else {
                None
            };
            a.map(|a| a == self.right_answer())
        };
        if let Some(ok) = ans {
            let why = if self.cur.insurance {
                format!("INSURANCE AT {:+}: {}", self.cur.tc.unwrap_or(0), if self.cur.tc.unwrap_or(0) >= bj::INSURANCE_AT { "TAKE IT" } else { "DECLINE" })
            } else if !self.cur.note.is_empty() {
                self.cur.note.clone()
            } else {
                format!("BASIC STRATEGY SAYS {}", self.right_answer().name())
            };
            if ok {
                self.right += 1;
                self.fb = Some(Fb::new(true, format!("RIGHT. {why}")));
                sfx.push(Sfx::Confirm);
            } else {
                self.fb = Some(Fb::new(false, format!("NO. {why}")));
                sfx.push(Sfx::Deny);
            }
            self.q += 1;
            if self.q >= self.n {
                let acc = pct(self.right, self.n);
                return Some(Outcome { acc, lines: vec![format!("{} OF {} PLAYS RIGHT", self.right, self.n)], ..Default::default() });
            }
            self.cur = self.make();
        }
        None
    }
}

// ---- the spread: how much do you bet? ------------------------------------------------------------------------

/// Bet steps in units, and the ramp that picks one from a true count.
pub const RAMP_STEPS: [i32; 5] = [1, 2, 4, 6, 8];

pub fn ramp(tc: i32) -> i32 {
    match tc {
        ..=1 => 1,
        2 => 2,
        3 => 4,
        4 => 6,
        _ => 8,
    }
}

#[derive(Clone, Debug)]
pub struct RampQuiz {
    pub n: u32,
    pub q: u32,
    pub right: u32,
    pub tc: i32,
    pub step: usize,
    pub fb: Option<Fb>,
    pub rng: Rng,
}

impl RampQuiz {
    pub fn new(n: u32, seed: u64) -> Self {
        let mut r = Self { n, q: 0, right: 0, tc: 0, step: 0, fb: None, rng: Rng::new(seed) };
        r.tc = r.rng.range(11) as i32 - 3;
        r
    }

    pub fn update(&mut self, dt: f32, inp: &Input, sfx: &mut Vec<Sfx>) -> Option<Outcome> {
        if let Some(f) = &mut self.fb {
            f.t += dt;
        }
        if (inp.pressed(Key::Up) || inp.pressed(Key::Right)) && self.step + 1 < RAMP_STEPS.len() {
            self.step += 1;
            sfx.push(Sfx::Chip);
        }
        if (inp.pressed(Key::Down) || inp.pressed(Key::Left)) && self.step > 0 {
            self.step -= 1;
            sfx.push(Sfx::Chip);
        }
        if inp.confirm() {
            let want = ramp(self.tc);
            let got = RAMP_STEPS[self.step];
            if want == got {
                self.right += 1;
                self.fb = Some(Fb::new(true, format!("RIGHT: {want} UNITS AT {:+}", self.tc)));
                sfx.push(Sfx::Confirm);
            } else {
                self.fb = Some(Fb::new(false, format!("{want} UNITS AT {:+}, NOT {got}", self.tc)));
                sfx.push(Sfx::Deny);
            }
            self.q += 1;
            if self.q >= self.n {
                let acc = pct(self.right, self.n);
                return Some(Outcome { acc, lines: vec![format!("{} OF {} BETS RIGHT", self.right, self.n)], ..Default::default() });
            }
            self.tc = self.rng.range(11) as i32 - 3;
            self.step = 0;
        }
        None
    }
}

// ---- the floor: which table is hottest? ----------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct FloorTable {
    pub shoe: Shoe,
    pub last: Vec<Card>,
    pub rounds: u32,
}

#[derive(Clone, Debug)]
pub struct Floor {
    pub sys: System,
    pub tables: usize,
    pub steps: u32,
    pub trials: u32,
    pub trial: u32,
    pub tbl: Vec<FloorTable>,
    /// The script of the walk: which table deals next.
    pub script: Vec<usize>,
    pub sizes: Vec<usize>,
    pub step: u32,
    pub t: f32,
    pub per_step: f32,
    pub asking: bool,
    pub cursor: usize,
    pub right: u32,
    pub reveal: bool,
    pub rng: Rng,
}

impl Floor {
    pub fn new(sys: System, tables: usize, steps: u32, trials: u32, per_step: f32, seed: u64) -> Self {
        let mut f = Self { sys, tables, steps, trials, trial: 0, tbl: vec![], script: vec![], sizes: vec![], step: 0, t: 0.0, per_step, asking: false, cursor: 0, right: 0, reveal: false, rng: Rng::new(seed) };
        f.setup();
        f
    }

    pub fn tc_of(&self, i: usize) -> i32 {
        self.tbl[i].shoe.true_count(self.sys)
    }

    pub fn hottest(&self) -> usize {
        (0..self.tbl.len()).max_by_key(|&i| (self.tc_of(i), std::cmp::Reverse(i))).unwrap_or(0)
    }

    fn setup(&mut self) {
        // Re-roll until one table is clearly hottest, so the answer is a call and not a coin flip.
        for _ in 0..400 {
            self.tbl.clear();
            for _ in 0..self.tables {
                let shoe = Shoe::new(6, 0.8, &mut self.rng);
                self.tbl.push(FloorTable { shoe, last: vec![], rounds: 0 });
            }
            self.script.clear();
            self.sizes.clear();
            for s in 0..self.steps {
                self.script.push((s as usize) % self.tables);
                self.sizes.push(4 + self.rng.range(3) as usize);
            }
            // Pre-deal in a scratch copy to find what the count will be at the end.
            let mut scratch: Vec<(i32, f32)> = vec![];
            let mut probe = self.tbl.clone();
            for s in 0..self.steps {
                let t = self.script[s as usize];
                let k = self.sizes[s as usize];
                for _ in 0..k {
                    probe[t].shoe.draw();
                }
            }
            for t in &probe {
                scratch.push((t.shoe.true_count(self.sys), t.shoe.decks_left_half()));
            }
            let mut tcs: Vec<i32> = scratch.iter().map(|x| x.0).collect();
            tcs.sort_unstable_by(|a, b| b.cmp(a));
            if tcs[0] - tcs[1] >= 2 && tcs[0] >= 1 {
                break;
            }
            self.rng.next_u32();
        }
        self.step = 0;
        self.t = 0.0;
        self.asking = false;
        self.reveal = false;
        self.cursor = 0;
    }

    pub fn current_table(&self) -> usize {
        self.script.get(self.step as usize).copied().unwrap_or(0)
    }

    pub fn update(&mut self, dt: f32, inp: &Input, sfx: &mut Vec<Sfx>) -> Option<Outcome> {
        if self.reveal {
            if inp.confirm() || inp.pressed(Key::Act) {
                self.trial += 1;
                if self.trial >= self.trials {
                    return Some(Outcome { acc: pct(self.right, self.trials), lines: vec![format!("{} OF {} TABLES CALLED", self.right, self.trials)], ..Default::default() });
                }
                self.setup();
            }
            return None;
        }
        if !self.asking {
            self.t += dt;
            if inp.pressed(Key::Act) {
                self.t = self.per_step;
            }
            if self.t >= self.per_step {
                let t = self.current_table();
                let k = self.sizes[self.step as usize];
                let mut hand = Vec::new();
                for _ in 0..k {
                    hand.push(self.tbl[t].shoe.draw());
                }
                self.tbl[t].last = hand;
                self.tbl[t].rounds += 1;
                self.step += 1;
                self.t = 0.0;
                sfx.push(Sfx::Card);
                if self.step >= self.steps {
                    self.asking = true;
                }
            }
            return None;
        }
        let n = self.tables;
        if inp.pressed(Key::Right) || inp.pressed(Key::Down) {
            self.cursor = (self.cursor + 1) % n;
            sfx.push(Sfx::Move);
        }
        if inp.pressed(Key::Left) || inp.pressed(Key::Up) {
            self.cursor = (self.cursor + n - 1) % n;
            sfx.push(Sfx::Move);
        }
        if let Some(d) = inp.digit() {
            if (1..=n as u8).contains(&d) {
                self.cursor = d as usize - 1;
            }
        }
        if inp.confirm() {
            let ok = self.tc_of(self.cursor) == self.tc_of(self.hottest());
            if ok {
                self.right += 1;
            }
            sfx.push(if ok { Sfx::Confirm } else { Sfx::Deny });
            self.asking = false;
            self.reveal = true;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(keys: &[Key]) -> Input {
        Input::with_pressed(keys)
    }

    #[test]
    fn flash_scores_right_and_wrong() {
        let mut rng = Rng::new(1);
        let mut f = Flash::new(System::HiLo, 10, 0.0, &mut rng);
        let mut sfx = vec![];
        let mut out = None;
        for i in 0..10 {
            let want = System::HiLo.tag(f.current().unwrap().rank);
            let say = if i < 8 { want } else { if want == 0 { 1 } else { 0 } };
            let key = match say {
                1 => Key::Right,
                -1 => Key::Left,
                _ => Key::Down,
            };
            out = f.update(0.1, &press(&[key]), &mut sfx);
        }
        let o = out.expect("finished");
        assert!((o.acc - 0.8).abs() < 1e-5);
    }

    #[test]
    fn flash_level_two_reads_big_tags() {
        let mut rng = Rng::new(1);
        let f = Flash::new(System::Omega2, 4, 0.0, &mut rng);
        let inp = Input { pressed: vec![Key::Right], held: vec![Key::Right, Key::Fast], ..Default::default() };
        assert_eq!(f.read_tag(&inp), Some(2));
        let f1 = Flash::new(System::HiLo, 4, 0.0, &mut rng);
        assert_eq!(f1.read_tag(&inp), Some(1));
    }

    #[test]
    fn flash_times_out() {
        let mut rng = Rng::new(1);
        let mut f = Flash::new(System::HiLo, 20, 5.0, &mut rng);
        let mut sfx = vec![];
        f.update(0.1, &press(&[Key::Down]), &mut sfx);
        let o = f.update(6.0, &Input::default(), &mut sfx).expect("timed out");
        assert!(o.lines.iter().any(|l| l.contains("TIME")));
    }

    #[test]
    fn count_trial_reads_the_deck_and_checks_the_answer() {
        let mut c = Count::new(System::HiLo, CountMode::DeckZero, 1, 51, 20.0, 3);
        let mut sfx = vec![];
        for _ in 0..400 {
            if c.phase != CPhase::Show {
                break;
            }
            c.update(0.2, &Input::default(), &mut sfx);
        }
        assert_eq!(c.phase, CPhase::AskRc);
        // A deck missing a 7, 8 or 9 ends on zero.
        assert_eq!(c.rc, 0);
        assert!(matches!(c.hidden.map(|h| h.rank), Some(7..=9)));
        c.entry = 0;
        c.update(0.0, &press(&[Key::Enter]), &mut sfx);
        assert!(c.last_ok);
        let out = c.update(0.0, &press(&[Key::Enter]), &mut sfx).expect("done");
        assert_eq!(out.acc, 1.0);
    }

    #[test]
    fn deck_zero_later_trials_miss_other_cards() {
        let mut c = Count::new(System::HiLo, CountMode::DeckZero, 6, 51, 50.0, 9);
        let mut seen_nonzero = false;
        let mut sfx = vec![];
        for _ in 0..6 {
            while c.phase == CPhase::Show {
                c.update(1.0, &Input::default(), &mut sfx);
            }
            if c.rc != 0 {
                seen_nonzero = true;
                assert_eq!(c.rc, -System::HiLo.tag(c.hidden.unwrap().rank));
            }
            c.entry = c.rc;
            c.update(0.0, &press(&[Key::Enter]), &mut sfx);
            c.update(0.0, &press(&[Key::Enter]), &mut sfx);
        }
        assert!(seen_nonzero);
    }

    #[test]
    fn shoe_mode_asks_both_counts() {
        let mut c = Count::new(System::HiLo, CountMode::Shoe, 1, 52, 30.0, 5);
        let mut sfx = vec![];
        while c.phase == CPhase::Show {
            c.update(1.0, &Input::default(), &mut sfx);
        }
        c.entry = c.rc;
        c.update(0.0, &press(&[Key::Enter]), &mut sfx);
        assert_eq!(c.phase, CPhase::AskTc);
        c.entry = c.true_answer();
        c.update(0.0, &press(&[Key::Enter]), &mut sfx);
        assert_eq!(c.last_tc_ok, Some(true));
        let o = c.update(0.0, &press(&[Key::Enter]), &mut sfx).unwrap();
        assert_eq!(o.acc, 1.0);
    }

    #[test]
    fn tc_quiz_divides() {
        let mut q = TcQuiz::new(TcKind::Divide, 3, 6, 4);
        let mut sfx = vec![];
        let mut last = None;
        for _ in 0..3 {
            q.entry = q.answer();
            last = q.update(0.0, &press(&[Key::Enter]), &mut sfx);
        }
        assert_eq!(last.unwrap().acc, 1.0);
    }

    #[test]
    fn decks_left_entry_stays_in_range() {
        let mut q = TcQuiz::new(TcKind::DecksLeft, 3, 6, 4);
        let mut sfx = vec![];
        for _ in 0..40 {
            q.update(0.0, &press(&[Key::Down]), &mut sfx);
        }
        assert_eq!(q.entry, 1);
        for _ in 0..40 {
            q.update(0.0, &press(&[Key::Up]), &mut sfx);
        }
        assert_eq!(q.entry, 12);
    }

    #[test]
    fn strategy_questions_always_have_a_play_and_devs_need_the_count() {
        for devs in [false, true] {
            let mut s = Strat::new(devs, 400, 12);
            let mut sfx = vec![];
            let mut ins = 0;
            let mut count_changes = 0;
            for _ in 0..399 {
                if s.cur.insurance {
                    ins += 1;
                } else {
                    let a = s.right_answer();
                    let key = match a {
                        Act::Hit => Key::Hit,
                        Act::Stand => Key::Stand,
                        Act::Double => Key::Dbl,
                        Act::Split => Key::Split,
                    };
                    if devs && bj::needs_count(&s.cur.cards, &s.cur.up, s.cur.tc.unwrap()) {
                        count_changes += 1;
                    }
                    let _ = key;
                }
                let key = if s.cur.insurance {
                    if s.cur.tc.unwrap() >= 3 {
                        Key::Ins
                    } else {
                        Key::Stand
                    }
                } else {
                    match s.right_answer() {
                        Act::Hit => Key::Hit,
                        Act::Stand => Key::Stand,
                        Act::Double => Key::Dbl,
                        Act::Split => Key::Split,
                    }
                };
                s.update(0.0, &press(&[key]), &mut sfx);
            }
            assert_eq!(s.right, 399, "answering the right play is always right (devs {devs})");
            if devs {
                assert!(ins > 20, "insurance questions appear");
                assert!(count_changes > 100, "the count decides many questions: {count_changes}");
            }
        }
    }

    #[test]
    fn ramp_quiz_and_table() {
        assert_eq!(ramp(-2), 1);
        assert_eq!(ramp(1), 1);
        assert_eq!(ramp(2), 2);
        assert_eq!(ramp(3), 4);
        assert_eq!(ramp(4), 6);
        assert_eq!(ramp(9), 8);
        let mut q = RampQuiz::new(2, 3);
        let mut sfx = vec![];
        for _ in 0..2 {
            let want = ramp(q.tc);
            q.step = RAMP_STEPS.iter().position(|s| *s == want).unwrap();
            q.update(0.0, &press(&[Key::Enter]), &mut sfx);
        }
        assert_eq!(q.right, 2);
    }

    #[test]
    fn floor_has_one_clear_hot_table_and_scores_the_call() {
        let mut f = Floor::new(System::HiLo, 3, 9, 2, 1.0, 21);
        let mut sfx = vec![];
        let mut res = None;
        for _ in 0..2 {
            while !f.asking {
                f.update(1.0, &Input::default(), &mut sfx);
            }
            let tcs: Vec<i32> = (0..3).map(|i| f.tc_of(i)).collect();
            let mx = *tcs.iter().max().unwrap();
            assert!(tcs.iter().filter(|t| **t == mx).count() == 1, "a clear winner {tcs:?}");
            f.cursor = f.hottest();
            f.update(0.0, &press(&[Key::Enter]), &mut sfx);
            res = f.update(0.0, &press(&[Key::Enter]), &mut sfx);
        }
        assert_eq!(res.unwrap().acc, 1.0);
    }
}
