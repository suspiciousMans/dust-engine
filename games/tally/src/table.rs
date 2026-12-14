//! The two tables: blackjack (with a count, a bet ramp and a pit boss watching) and EZ baccarat
//! with the Dragon 7 and Panda 8 side counts.

use crate::audio::Sfx;
use crate::bacc::{self, Bet as BBet, Out};
use crate::bj::{self, Act, Hand};
use crate::cards::{true_count, Card, Rng, Shoe, System};
use crate::drills::{pct, Outcome};
use crate::input::{Input, Key};

/// A shoe in progress that the player watches go by before sitting down.
#[derive(Clone, Debug)]
pub struct Preroll {
    pub sys: System,
    pub cards: Vec<Card>,
    pub idx: usize,
    pub t: f32,
    pub cps: f32,
    pub asking: bool,
    pub entry: i32,
    pub rc: i32,
    pub right: Option<bool>,
}

impl Preroll {
    pub fn new(sys: System, cards: Vec<Card>, cps: f32) -> Self {
        let rc = sys.count(&cards);
        Self { sys, cards, idx: 0, t: 0.0, cps, asking: false, entry: 0, rc, right: None }
    }

    pub fn current(&self) -> Option<Card> {
        self.cards.get(self.idx).copied()
    }

    /// True when the pre-roll is over and the player has said the count.
    pub fn update(&mut self, dt: f32, inp: &Input, sfx: &mut Vec<Sfx>) -> bool {
        if self.right.is_some() {
            if inp.confirm() || inp.pressed(Key::Act) {
                return true;
            }
            return false;
        }
        if !self.asking {
            self.t += dt;
            if inp.pressed(Key::Act) {
                self.t = 1.0 / self.cps;
            }
            if self.t >= 1.0 / self.cps {
                self.t = 0.0;
                self.idx += 1;
                sfx.push(Sfx::Card);
                if self.idx >= self.cards.len() {
                    self.asking = true;
                }
            }
            return false;
        }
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
            let ok = self.entry == self.rc;
            self.right = Some(ok);
            sfx.push(if ok { Sfx::Confirm } else { Sfx::Deny });
        }
        false
    }
}

// ---- blackjack ---------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct TableCfg {
    pub decks: u8,
    pub pen: f32,
    /// Dollars per betting unit.
    pub unit: i32,
    pub min_units: i32,
    pub max_units: i32,
    pub bankroll: i32,
    pub hands: u32,
    pub coach: bool,
    /// The running count sits on the felt for the whole task.
    pub show_count: bool,
    /// Hold TAB to look at the count (a peek is noted).
    pub peek: bool,
    /// Index plays count: the coach and the scoring use the true count.
    pub devs: bool,
    pub bet_score: bool,
    pub checks: u32,
    pub tc_checks: bool,
    pub heat: bool,
    pub cooked: Vec<u8>,
    /// Cards already gone when the player sits down, leaning low so the count is high.
    pub prime: usize,
    pub prime_bias: f32,
    pub audit: bool,
}

impl Default for TableCfg {
    fn default() -> Self {
        Self { decks: 6, pen: 0.75, unit: 10, min_units: 1, max_units: 8, bankroll: 1000, hands: 20, coach: false, show_count: false, peek: false, devs: false, bet_score: false, checks: 0, tc_checks: false, heat: false, cooked: vec![], prime: 0, prime_bias: 0.0, audit: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TPhase {
    Preroll,
    Bet,
    Deal,
    Insure,
    Play,
    Dealer,
    Settle,
    Check,
    Audit,
    Done,
}

#[derive(Clone, Debug)]
pub struct Table {
    pub cfg: TableCfg,
    pub rng: Rng,
    pub shoe: Shoe,
    pub phase: TPhase,
    pub timer: f32,
    pub pre: Option<Preroll>,
    pub bankroll: i32,
    pub start_bankroll: i32,
    pub bet: i32,
    pub hands: Vec<Hand>,
    pub active: usize,
    pub dealer: Vec<Card>,
    pub hole_hidden: bool,
    pub insurance: i32,
    pub round: u32,
    pub decisions: u32,
    pub good_decisions: u32,
    pub bets_n: u32,
    pub bets_good: u32,
    pub checks_asked: u32,
    pub checks_right: u32,
    pub check_rounds: Vec<u32>,
    pub check_stage: u8,
    pub check_entry: i32,
    pub check_note: Option<(bool, String)>,
    pub last_net: i32,
    pub msg: String,
    pub msg_good: Option<bool>,
    pub coach_on: bool,
    pub peeking: bool,
    pub peeks: u32,
    pub heat: f32,
    pub heat_peak: f32,
    pub recent: Vec<i32>,
    pub tipped_round: i32,
    pub backed_off: bool,
    pub shuffles: u32,
    pub busted_out: bool,
    pub audit_idx: usize,
    pub audit_rest: Vec<Card>,
    pub audit_asking: bool,
    pub audit_entry: i32,
    pub audit_result: Option<(i32, bool)>,
    pub flags: Vec<(String, i32)>,
}

impl Table {
    pub fn new(cfg: TableCfg, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let shoe = Self::fresh_shoe(&cfg, &mut rng, true);
        let bankroll = cfg.bankroll;
        let bet = cfg.min_units * cfg.unit;
        let mut check_rounds = vec![];
        if cfg.checks > 0 {
            let gap = (cfg.hands / (cfg.checks + 1)).max(2);
            for i in 1..=cfg.checks {
                check_rounds.push(gap * i);
            }
        }
        let pre = if cfg.prime > 0 { Some(Preroll::new(System::HiLo, shoe.dealt.clone(), 4.0)) } else { None };
        let phase = if pre.is_some() { TPhase::Preroll } else { TPhase::Bet };
        Self {
            coach_on: cfg.coach,
            cfg,
            rng,
            shoe,
            phase,
            timer: 0.0,
            pre,
            bankroll,
            start_bankroll: bankroll,
            bet,
            hands: vec![],
            active: 0,
            dealer: vec![],
            hole_hidden: false,
            insurance: 0,
            round: 0,
            decisions: 0,
            good_decisions: 0,
            bets_n: 0,
            bets_good: 0,
            checks_asked: 0,
            checks_right: 0,
            check_rounds,
            check_stage: 0,
            check_entry: 0,
            check_note: None,
            last_net: 0,
            msg: "PLACE YOUR BET".into(),
            msg_good: None,
            peeking: false,
            peeks: 0,
            heat: 0.0,
            heat_peak: 0.0,
            recent: vec![],
            tipped_round: -9,
            backed_off: false,
            shuffles: 0,
            busted_out: false,
            audit_idx: 0,
            audit_rest: vec![],
            audit_asking: false,
            audit_entry: 0,
            audit_result: None,
            flags: vec![],
        }
    }

    fn fresh_shoe(cfg: &TableCfg, rng: &mut Rng, first: bool) -> Shoe {
        if first && cfg.prime > 0 {
            Shoe::primed(cfg.decks, cfg.pen, cfg.prime, &[2, 3, 4, 5, 6], cfg.prime_bias, rng)
        } else if !cfg.cooked.is_empty() {
            Shoe::cooked(cfg.decks, cfg.pen, &cfg.cooked, rng)
        } else {
            Shoe::new(cfg.decks, cfg.pen, rng)
        }
    }

    pub fn up(&self) -> Option<Card> {
        self.dealer.first().copied()
    }

    /// The count the player could have, leaving out a hole card still face down.
    pub fn visible_rc(&self) -> i32 {
        let mut rc = self.shoe.running(System::HiLo);
        if self.hole_hidden {
            if let Some(h) = self.dealer.get(1) {
                rc -= System::HiLo.tag(h.rank);
            }
        }
        rc
    }

    pub fn tc_now(&self) -> i32 {
        true_count(self.visible_rc(), self.shoe.decks_left_half())
    }

    pub fn min_bet(&self) -> i32 {
        self.cfg.min_units * self.cfg.unit
    }
    pub fn max_bet(&self) -> i32 {
        (self.cfg.max_units * self.cfg.unit).min(self.bankroll)
    }

    pub fn can_double(&self) -> bool {
        self.phase == TPhase::Play && self.hands.get(self.active).is_some_and(|h| h.cards.len() == 2 && self.bankroll >= self.committed() + h.bet)
    }

    pub fn can_split(&self) -> bool {
        self.phase == TPhase::Play
            && self.hands.len() < 4
            && self.hands.get(self.active).is_some_and(|h| bj::is_pair(&h.cards) && self.bankroll >= self.committed() + h.bet)
    }

    /// Money already on the felt this round.
    pub fn committed(&self) -> i32 {
        self.hands.iter().map(|h| h.bet).sum::<i32>() + self.insurance
    }

    /// The play the coach recommends right now.
    pub fn coach_play(&self) -> Option<Act> {
        let h = self.hands.get(self.active)?;
        let up = self.up()?;
        let tc = if self.cfg.devs { Some(self.tc_now()) } else { None };
        Some(bj::best(&h.cards, &up, tc, self.can_double(), self.can_split()))
    }

    pub fn heat_label(&self) -> &'static str {
        match self.heat {
            h if h < 25.0 => "COLD",
            h if h < 50.0 => "WARM",
            h if h < 75.0 => "HOT",
            _ => "EYES ON YOU",
        }
    }

    fn ramp_good(&self, bet: i32, tc: i32) -> bool {
        let target = crate::drills::ramp(tc).min(self.cfg.max_units);
        let units = bet / self.cfg.unit.max(1);
        let lo = (target * 3 + 3) / 4;
        let hi = (target * 5 + 3) / 4;
        units >= lo && units <= hi.max(target)
    }

    fn deal_round(&mut self, sfx: &mut Vec<Sfx>) {
        if self.shoe.needs_shuffle() {
            if self.cfg.audit && self.audit_result.is_none() {
                // The pit boss spreads what is left; the player gives the count of the whole shoe.
                self.audit_rest = std::mem::take(&mut self.shoe.stack);
                self.audit_rest.reverse();
                self.audit_idx = 0;
                self.audit_asking = false;
                self.audit_entry = 0;
                self.phase = TPhase::Audit;
                self.timer = 0.0;
                self.msg = "THE DEALER SPREADS THE REST OF THE SHOE".into();
                return;
            }
            self.shoe = Self::fresh_shoe(&self.cfg, &mut self.rng, false);
            self.shuffles += 1;
            self.heat = (self.heat - 10.0).max(0.0);
            sfx.push(Sfx::Shuffle);
            self.msg = "NEW SHOE. THE COUNT IS ZERO".into();
        }
        // score the bet against the ramp
        if self.cfg.bet_score {
            let tc = self.tc_now();
            self.bets_n += 1;
            if self.ramp_good(self.bet, tc) {
                self.bets_good += 1;
            }
        }
        self.recent.push(self.bet / self.cfg.unit.max(1));
        if self.recent.len() > 12 {
            self.recent.remove(0);
        }
        self.hands = vec![Hand::new(self.bet)];
        self.active = 0;
        self.insurance = 0;
        self.dealer.clear();
        self.hole_hidden = true;
        let a = self.shoe.draw();
        let d1 = self.shoe.draw();
        let b = self.shoe.draw();
        let d2 = self.shoe.draw();
        self.hands[0].cards = vec![a, b];
        self.dealer = vec![d1, d2];
        self.phase = TPhase::Deal;
        self.timer = 0.0;
        self.round += 1;
        self.msg.clear();
        self.msg_good = None;
        sfx.push(Sfx::Card);
    }

    fn after_deal(&mut self, sfx: &mut Vec<Sfx>) {
        let up = self.dealer[0];
        if up.rank == 1 && self.bankroll >= self.committed() + self.bet / 2 && self.bet >= 2 {
            self.phase = TPhase::Insure;
            self.msg = "INSURANCE? [I] TAKE  [S] DECLINE".into();
            return;
        }
        self.peek_for_blackjack(sfx);
    }

    fn peek_for_blackjack(&mut self, sfx: &mut Vec<Sfx>) {
        let up = self.dealer[0];
        let dealer_bj = bj::is_blackjack(&self.dealer);
        let player_bj = bj::is_blackjack(&self.hands[0].cards);
        if (up.bj() >= 10 || up.rank == 1) && dealer_bj {
            self.finish_round(sfx);
            return;
        }
        if player_bj {
            self.finish_round(sfx);
            return;
        }
        self.phase = TPhase::Play;
        self.msg.clear();
    }

    fn score_decision(&mut self, act: Act) {
        let Some(want) = self.coach_play() else { return };
        self.decisions += 1;
        if act == want {
            self.good_decisions += 1;
            self.msg_good = Some(true);
            self.msg = format!("{} IS RIGHT", act.name());
        } else {
            self.msg_good = Some(false);
            self.msg = format!("{} WAS BETTER", want.name());
        }
    }

    fn next_hand_or_dealer(&mut self, sfx: &mut Vec<Sfx>) {
        while self.active < self.hands.len() && self.hands[self.active].done {
            self.active += 1;
        }
        if self.active >= self.hands.len() {
            self.start_dealer(sfx);
        }
    }

    fn start_dealer(&mut self, sfx: &mut Vec<Sfx>) {
        self.hole_hidden = false;
        sfx.push(Sfx::Flip);
        self.phase = TPhase::Dealer;
        self.timer = 0.0;
    }

    fn do_act(&mut self, act: Act, sfx: &mut Vec<Sfx>) {
        self.score_decision(act);
        let i = self.active;
        match act {
            Act::Hit => {
                let c = self.shoe.draw();
                self.hands[i].cards.push(c);
                sfx.push(Sfx::Card);
                let t = self.hands[i].total();
                if t >= 21 {
                    self.hands[i].done = true;
                }
            }
            Act::Stand => self.hands[i].done = true,
            Act::Double => {
                self.hands[i].bet *= 2;
                self.hands[i].doubled = true;
                let c = self.shoe.draw();
                self.hands[i].cards.push(c);
                self.hands[i].done = true;
                sfx.push(Sfx::Chip);
                sfx.push(Sfx::Card);
            }
            Act::Split => {
                let bet = self.hands[i].bet;
                let second = self.hands[i].cards.pop().unwrap();
                let aces = second.rank == 1;
                self.hands[i].from_split = true;
                let c1 = self.shoe.draw();
                self.hands[i].cards.push(c1);
                let mut h2 = Hand::new(bet);
                h2.from_split = true;
                h2.cards = vec![second];
                let c2 = self.shoe.draw();
                h2.cards.push(c2);
                if aces {
                    self.hands[i].done = true;
                    h2.done = true;
                }
                self.hands.insert(i + 1, h2);
                sfx.push(Sfx::Chip);
                sfx.push(Sfx::Card);
                for k in [i, i + 1] {
                    if self.hands[k].total() == 21 {
                        self.hands[k].done = true;
                    }
                }
            }
        }
        self.next_hand_or_dealer(sfx);
    }

    fn finish_round(&mut self, sfx: &mut Vec<Sfx>) {
        self.hole_hidden = false;
        // Insurance pays 2 to 1 when the dealer has blackjack.
        let mut net = 0;
        if self.insurance > 0 {
            net += if bj::is_blackjack(&self.dealer) { self.insurance * 2 } else { -self.insurance };
        }
        for h in &self.hands {
            net += bj::settle(h, &self.dealer);
        }
        self.last_net = net;
        self.bankroll += net;
        self.phase = TPhase::Settle;
        self.timer = 0.0;
        let dt = bj::total(&self.dealer).0;
        let busts = self.hands.iter().all(|h| h.bust());
        self.msg = if net > 0 {
            sfx.push(Sfx::Win);
            format!("YOU WIN ${net}")
        } else if net < 0 {
            sfx.push(if busts { Sfx::Bust } else { Sfx::Lose });
            format!("YOU LOSE ${}", -net)
        } else {
            sfx.push(Sfx::Push);
            "PUSH".into()
        };
        if bj::is_blackjack(&self.dealer) {
            self.msg = format!("DEALER BLACKJACK. {}", self.msg);
        } else if dt > 21 {
            self.msg = format!("DEALER BUSTS. {}", self.msg);
        }
        self.update_heat(sfx);
        if self.bankroll < self.min_bet() {
            self.busted_out = true;
        }
    }

    fn update_heat(&mut self, sfx: &mut Vec<Sfx>) {
        if !self.cfg.heat {
            return;
        }
        let units = self.hands.first().map_or(1, |h| (h.bet / self.cfg.unit.max(1)).max(1));
        // The first hand's bet before doubling: use the round's original bet.
        let units = units.min(self.cfg.max_units);
        let prev = if self.recent.len() >= 2 { self.recent[self.recent.len() - 2] } else { 1 };
        let mut gain: f32 = match units {
            1 => -2.5,
            2 => -0.5,
            3..=4 => 2.5,
            5..=6 => 4.5,
            _ => 6.5,
        };
        if units >= prev * 4 && units >= 4 {
            gain += 4.0;
        }
        let before = self.heat;
        self.heat = (self.heat + gain).clamp(0.0, 100.0);
        self.heat_peak = self.heat_peak.max(self.heat);
        if before < 50.0 && self.heat >= 50.0 {
            self.msg.push_str("  THE PIT BOSS GLANCES OVER");
            sfx.push(Sfx::Alarm);
        }
        if before < 75.0 && self.heat >= 75.0 {
            self.msg.push_str("  A SUIT STANDS BEHIND THE DEALER");
            sfx.push(Sfx::Alarm);
        }
        if self.heat >= 100.0 {
            self.backed_off = true;
        }
    }

    fn after_settle(&mut self, sfx: &mut Vec<Sfx>) {
        if self.backed_off || self.busted_out {
            self.phase = TPhase::Done;
            return;
        }
        if self.check_rounds.contains(&self.round) && self.check_stage == 0 && self.checks_asked < self.cfg.checks {
            self.phase = TPhase::Check;
            self.check_entry = 0;
            self.check_stage = 1;
            self.check_note = None;
            self.msg = "WHAT IS THE RUNNING COUNT?".into();
            return;
        }
        self.check_stage = 0;
        if self.round >= self.cfg.hands && !self.cfg.audit {
            self.phase = TPhase::Done;
            return;
        }
        self.phase = TPhase::Bet;
        self.bet = self.bet.clamp(self.min_bet(), self.max_bet().max(self.min_bet()));
        self.msg = "PLACE YOUR BET".into();
        self.msg_good = None;
        let _ = sfx;
    }

    pub fn tip(&mut self, sfx: &mut Vec<Sfx>) {
        if !self.cfg.heat || self.phase != TPhase::Bet || self.round as i32 - self.tipped_round < 2 || self.bankroll < self.min_bet() * 2 {
            sfx.push(Sfx::Deny);
            return;
        }
        self.bankroll -= self.min_bet();
        self.tipped_round = self.round as i32;
        self.heat = (self.heat - 9.0).max(0.0);
        self.msg = "YOU TIP THE DEALER. THE DEALER SMILES".into();
        sfx.push(Sfx::Chip);
    }

    pub fn outcome(&self) -> Outcome {
        let mut parts = vec![];
        let mut lines = vec![];
        if self.decisions > 0 {
            let a = pct(self.good_decisions, self.decisions);
            parts.push(a);
            lines.push(format!("PLAYS {} OF {} RIGHT", self.good_decisions, self.decisions));
        }
        if self.cfg.bet_score && self.bets_n > 0 {
            parts.push(pct(self.bets_good, self.bets_n));
            lines.push(format!("BETS {} OF {} ON THE RAMP", self.bets_good, self.bets_n));
        }
        if self.checks_asked > 0 {
            parts.push(pct(self.checks_right, self.checks_asked));
            lines.push(format!("COUNT CHECKS {} OF {}", self.checks_right, self.checks_asked));
        }
        let mut acc = if parts.is_empty() { 0.0 } else { parts.iter().sum::<f32>() / parts.len() as f32 };
        let profit = self.bankroll - self.start_bankroll;
        lines.push(format!("ROUNDS {}   NET ${}", self.round, profit));
        if self.cfg.heat {
            lines.push(format!("PEAK HEAT {:.0}", self.heat_peak));
        }
        if self.peeks > 0 {
            lines.push(format!("PEEKS AT THE COUNT {}", self.peeks));
            acc = (acc - 0.02 * self.peeks as f32).max(0.0);
        }
        let mut failed = false;
        if self.backed_off {
            lines.push("THE PIT BOSS BACKED YOU OFF".into());
            failed = true;
        }
        if self.busted_out {
            lines.push("YOU RAN OUT OF MONEY".into());
            failed = true;
        }
        if self.cfg.audit {
            match self.audit_result {
                Some((c, ok)) => {
                    lines.push(format!("WHOLE-SHOE COUNT {:+}  {}", c, if ok { "YOU HAD IT" } else { "YOU MISSED IT" }));
                    parts.push(if ok { 1.0 } else { 0.0 });
                    acc = parts.iter().sum::<f32>() / parts.len() as f32;
                }
                None => {
                    failed = true;
                }
            }
        }
        Outcome { acc, lines, profit: Some(profit), failed, flags: self.flags.clone() }
    }

    pub fn update(&mut self, dt: f32, inp: &Input, sfx: &mut Vec<Sfx>) -> Option<Outcome> {
        self.timer += dt;
        self.peeking = self.cfg.peek && inp.held(Key::Alt);
        if self.peeking && inp.pressed(Key::Alt) {
            self.peeks += 1;
        }
        if inp.pressed(Key::Coach) && self.cfg.coach {
            self.coach_on = !self.coach_on;
        }
        match self.phase {
            TPhase::Preroll => {
                if let Some(p) = &mut self.pre {
                    if p.update(dt, inp, sfx) {
                        self.checks_asked += 1;
                        if p.right == Some(true) {
                            self.checks_right += 1;
                        }
                        self.pre = None;
                        self.phase = TPhase::Bet;
                    }
                }
            }
            TPhase::Bet => {
                let step = if inp.held(Key::Fast) { 5 } else { 1 } * self.cfg.unit;
                if inp.pressed(Key::Up) || inp.pressed(Key::Right) {
                    self.bet = (self.bet + step).min(self.max_bet());
                    sfx.push(Sfx::Chip);
                }
                if inp.pressed(Key::Down) || inp.pressed(Key::Left) {
                    self.bet = (self.bet - step).max(self.min_bet());
                    sfx.push(Sfx::Chip);
                }
                if inp.pressed(Key::Tip) {
                    self.tip(sfx);
                }
                if inp.confirm() {
                    self.bet = self.bet.clamp(self.min_bet(), self.max_bet().max(self.min_bet()));
                    self.deal_round(sfx);
                }
            }
            TPhase::Deal => {
                if self.timer > 0.7 || inp.pressed(Key::Act) {
                    self.after_deal(sfx);
                }
            }
            TPhase::Insure => {
                let take = inp.pressed(Key::Ins) || inp.pressed(Key::Hit);
                let decline = inp.pressed(Key::Stand);
                if take || decline {
                    let tc = self.tc_now();
                    let right = take == (self.cfg.devs && tc >= bj::INSURANCE_AT);
                    if self.cfg.devs || !take {
                        self.decisions += 1;
                        if right {
                            self.good_decisions += 1;
                        }
                    } else {
                        self.decisions += 1;
                    }
                    if take {
                        self.insurance = self.hands[0].bet / 2;
                        sfx.push(Sfx::Chip);
                    }
                    self.msg_good = Some(right);
                    self.msg = format!("INSURANCE {}: {}", if take { "TAKEN" } else { "DECLINED" }, if right { "RIGHT" } else { "NOT AT THIS COUNT" });
                    self.peek_for_blackjack(sfx);
                }
            }
            TPhase::Play => {
                let can_d = self.can_double();
                let can_s = self.can_split();
                let act = if inp.pressed(Key::Hit) {
                    Some(Act::Hit)
                } else if inp.pressed(Key::Stand) {
                    Some(Act::Stand)
                } else if inp.pressed(Key::Dbl) && can_d {
                    Some(Act::Double)
                } else if inp.pressed(Key::Split) && can_s {
                    Some(Act::Split)
                } else {
                    None
                };
                if let Some(a) = act {
                    self.do_act(a, sfx);
                } else if inp.pressed(Key::Dbl) || inp.pressed(Key::Split) {
                    sfx.push(Sfx::Deny);
                }
            }
            TPhase::Dealer => {
                let all_bust = self.hands.iter().all(|h| h.bust());
                if self.timer > 0.55 {
                    self.timer = 0.0;
                    if !all_bust && bj::dealer_must_draw(&self.dealer) {
                        let c = self.shoe.draw();
                        self.dealer.push(c);
                        sfx.push(Sfx::Card);
                    } else {
                        self.finish_round(sfx);
                    }
                }
                if inp.pressed(Key::Act) {
                    self.timer = 0.6;
                }
            }
            TPhase::Settle => {
                if inp.confirm() || inp.pressed(Key::Act) {
                    self.after_settle(sfx);
                }
            }
            TPhase::Check => {
                let step = if inp.held(Key::Fast) { 5 } else { 1 };
                if self.check_note.is_none() {
                    if inp.pressed(Key::Up) || inp.pressed(Key::Right) {
                        self.check_entry += step;
                        sfx.push(Sfx::Move);
                    }
                    if inp.pressed(Key::Down) || inp.pressed(Key::Left) {
                        self.check_entry -= step;
                        sfx.push(Sfx::Move);
                    }
                    if inp.confirm() {
                        let (want, label) = if self.check_stage == 1 { (self.shoe.running(System::HiLo), "RUNNING COUNT") } else { (self.tc_now(), "TRUE COUNT") };
                        let ok = self.check_entry == want;
                        self.checks_asked += 1;
                        if ok {
                            self.checks_right += 1;
                        }
                        sfx.push(if ok { Sfx::Confirm } else { Sfx::Deny });
                        self.check_note = Some((ok, format!("{label} {:+}", want)));
                    }
                } else if inp.confirm() || inp.pressed(Key::Act) {
                    if self.check_stage == 1 && self.cfg.tc_checks {
                        self.check_stage = 2;
                        self.check_entry = 0;
                        self.check_note = None;
                        self.msg = "WHAT IS THE TRUE COUNT?".into();
                    } else {
                        self.check_stage = 0;
                        self.check_rounds.retain(|r| *r != self.round);
                        self.check_note = None;
                        self.phase = TPhase::Settle;
                        self.after_settle(sfx);
                    }
                }
            }
            TPhase::Audit => {
                if !self.audit_asking {
                    if self.timer > 0.045 {
                        self.timer = 0.0;
                        if self.audit_idx < self.audit_rest.len() {
                            let c = self.audit_rest[self.audit_idx];
                            self.shoe.dealt.push(c);
                            self.audit_idx += 1;
                        } else {
                            self.audit_asking = true;
                            self.msg = "THE WHOLE SHOE IS OUT. WHAT IS THE COUNT?".into();
                        }
                    }
                } else {
                    let step = if inp.held(Key::Fast) { 5 } else { 1 };
                    if inp.pressed(Key::Up) || inp.pressed(Key::Right) {
                        self.audit_entry += step;
                    }
                    if inp.pressed(Key::Down) || inp.pressed(Key::Left) {
                        self.audit_entry -= step;
                    }
                    if inp.confirm() {
                        let actual = self.shoe.running(System::HiLo);
                        let ok = self.audit_entry == actual;
                        self.audit_result = Some((actual, ok));
                        if actual != 0 {
                            self.flags.push(("shoe_drift".into(), actual));
                        }
                        if ok && actual != 0 {
                            self.flags.push(("found_drift".into(), 1));
                        }
                        sfx.push(if ok { Sfx::Confirm } else { Sfx::Deny });
                        self.phase = TPhase::Done;
                    }
                }
            }
            TPhase::Done => {
                if inp.confirm() || inp.pressed(Key::Act) {
                    return Some(self.outcome());
                }
            }
        }
        None
    }
}

// ---- baccarat ---------------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct BaccCfg {
    pub rounds: u32,
    pub bankroll: i32,
    pub unit: i32,
    pub checks: u32,
    pub coach: bool,
    pub show_count: bool,
    /// Cards already gone, leaning toward what the side bets want to see go.
    pub prime: usize,
    pub favor: Vec<u8>,
}

impl Default for BaccCfg {
    fn default() -> Self {
        Self { rounds: 24, bankroll: 1000, unit: 10, checks: 0, coach: false, show_count: false, prime: 0, favor: vec![] }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BPhase {
    Preroll,
    Bet,
    Deal,
    Result,
    Check,
    Done,
}

#[derive(Clone, Debug)]
pub struct Bacc {
    pub cfg: BaccCfg,
    pub rng: Rng,
    pub shoe: Shoe,
    pub phase: BPhase,
    pub timer: f32,
    pub pre: Option<Preroll>,
    pub bankroll: i32,
    pub start: i32,
    pub main: BBet,
    pub main_units: i32,
    pub d7_units: i32,
    pub p8_units: i32,
    pub cursor: usize,
    pub round: u32,
    pub last: Option<Round2>,
    pub road: Vec<Out>,
    pub decisions: u32,
    pub good: u32,
    pub checks_asked: u32,
    pub checks_right: u32,
    pub check_stage: u8,
    pub check_entry: i32,
    pub check_note: Option<(bool, String)>,
    pub check_rounds: Vec<u32>,
    pub msg: String,
    pub last_net: i32,
    pub coach_on: bool,
}

pub type Round2 = bacc::Round;

impl Bacc {
    pub fn new(cfg: BaccCfg, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let shoe = if cfg.prime > 0 { Shoe::primed(8, 0.8, cfg.prime, &cfg.favor, 0.6, &mut rng) } else { Shoe::new(8, 0.8, &mut rng) };
        let mut check_rounds = vec![];
        if cfg.checks > 0 {
            let gap = (cfg.rounds / (cfg.checks + 1)).max(2);
            for i in 1..=cfg.checks {
                check_rounds.push(gap * i);
            }
        }
        let pre = if cfg.prime > 0 { Some(Preroll::new(System::Dragon7, shoe.dealt.clone(), 5.0)) } else { None };
        let phase = if pre.is_some() { BPhase::Preroll } else { BPhase::Bet };
        let bankroll = cfg.bankroll;
        Self {
            coach_on: cfg.coach,
            cfg,
            rng,
            shoe,
            phase,
            timer: 0.0,
            pre,
            bankroll,
            start: bankroll,
            main: BBet::Banker,
            main_units: 1,
            d7_units: 0,
            p8_units: 0,
            cursor: 0,
            round: 0,
            last: None,
            road: vec![],
            decisions: 0,
            good: 0,
            checks_asked: 0,
            checks_right: 0,
            check_stage: 0,
            check_entry: 0,
            check_note: None,
            check_rounds,
            msg: "PLACE YOUR BETS".into(),
            last_net: 0,
        }
    }

    pub fn rc_d7(&self) -> i32 {
        System::Dragon7.count(&self.shoe.dealt)
    }
    pub fn rc_p8(&self) -> i32 {
        System::Panda8.count(&self.shoe.dealt)
    }
    pub fn tc_d7(&self) -> f32 {
        bacc::side_tc(self.rc_d7(), self.shoe.decks_left())
    }
    pub fn tc_p8(&self) -> f32 {
        bacc::side_tc(self.rc_p8(), self.shoe.decks_left())
    }
    pub fn d7_hot(&self) -> bool {
        self.tc_d7() >= bacc::D7_AT
    }
    pub fn p8_hot(&self) -> bool {
        self.tc_p8() >= bacc::P8_AT
    }

    fn deal(&mut self, sfx: &mut Vec<Sfx>) {
        if self.shoe.needs_shuffle() {
            self.shoe = Shoe::new(8, 0.8, &mut self.rng);
            sfx.push(Sfx::Shuffle);
            self.road.clear();
        }
        // Score the side-bet decisions: bet when the count says so, and only then.
        let (d7h, p8h) = (self.d7_hot(), self.p8_hot());
        self.decisions += 2;
        if (self.d7_units > 0) == d7h {
            self.good += 1;
        }
        if (self.p8_units > 0) == p8h {
            self.good += 1;
        }
        let r = bacc::play(&mut self.shoe);
        let u = self.cfg.unit;
        let mut net = bacc::settle(self.main, self.main_units * u, &r);
        net += bacc::settle(BBet::Dragon7, self.d7_units * u, &r) * (self.d7_units > 0) as i32;
        net += bacc::settle(BBet::Panda8, self.p8_units * u, &r) * (self.p8_units > 0) as i32;
        self.bankroll += net;
        self.last_net = net;
        self.road.push(r.out);
        self.last = Some(r);
        self.phase = BPhase::Deal;
        self.timer = 0.0;
        self.round += 1;
        sfx.push(Sfx::Card);
    }

    pub fn shown_cards(&self) -> usize {
        ((self.timer / 0.35) as usize + 1).min(6)
    }

    pub fn outcome(&self) -> Outcome {
        let mut parts = vec![];
        let mut lines = vec![];
        if self.decisions > 0 {
            parts.push(pct(self.good, self.decisions));
            lines.push(format!("SIDE-BET CALLS {} OF {} RIGHT", self.good, self.decisions));
        }
        if self.checks_asked > 0 {
            parts.push(pct(self.checks_right, self.checks_asked));
            lines.push(format!("COUNT CHECKS {} OF {}", self.checks_right, self.checks_asked));
        }
        let acc = if parts.is_empty() { 0.0 } else { parts.iter().sum::<f32>() / parts.len() as f32 };
        let profit = self.bankroll - self.start;
        lines.push(format!("COUPS {}   NET ${}", self.round, profit));
        Outcome { acc, lines, profit: Some(profit), failed: self.bankroll <= 0, ..Default::default() }
    }

    pub fn update(&mut self, dt: f32, inp: &Input, sfx: &mut Vec<Sfx>) -> Option<Outcome> {
        self.timer += dt;
        if inp.pressed(Key::Coach) && self.cfg.coach {
            self.coach_on = !self.coach_on;
        }
        match self.phase {
            BPhase::Preroll => {
                if let Some(p) = &mut self.pre {
                    if p.update(dt, inp, sfx) {
                        self.checks_asked += 1;
                        if p.right == Some(true) {
                            self.checks_right += 1;
                        }
                        self.pre = None;
                        self.phase = BPhase::Bet;
                    }
                }
            }
            BPhase::Bet => {
                if inp.pressed(Key::Up) {
                    self.cursor = (self.cursor + 3) % 4;
                    sfx.push(Sfx::Move);
                }
                if inp.pressed(Key::Down) {
                    self.cursor = (self.cursor + 1) % 4;
                    sfx.push(Sfx::Move);
                }
                let d = if inp.pressed(Key::Right) {
                    1
                } else if inp.pressed(Key::Left) {
                    -1
                } else {
                    0
                };
                if d != 0 {
                    sfx.push(Sfx::Chip);
                    match self.cursor {
                        0 => self.main = if self.main == BBet::Banker { BBet::Player } else { BBet::Banker },
                        1 => self.main_units = (self.main_units + d).clamp(1, 8),
                        2 => self.d7_units = (self.d7_units + d).clamp(0, 4),
                        _ => self.p8_units = (self.p8_units + d).clamp(0, 4),
                    }
                }
                if inp.confirm() {
                    let at_risk = (self.main_units + self.d7_units + self.p8_units) * self.cfg.unit;
                    if at_risk <= self.bankroll {
                        self.deal(sfx);
                    } else {
                        sfx.push(Sfx::Deny);
                    }
                }
            }
            BPhase::Deal => {
                if self.timer > 2.2 || inp.pressed(Key::Act) {
                    self.phase = BPhase::Result;
                    self.timer = 0.0;
                    if let Some(r) = &self.last {
                        sfx.push(if self.last_net > 0 { Sfx::Win } else if self.last_net < 0 { Sfx::Lose } else { Sfx::Push });
                        let w = match r.out {
                            Out::Player => "PLAYER WINS",
                            Out::Banker => "BANKER WINS",
                            Out::Tie => "TIE",
                        };
                        self.msg = format!("{} {}-{}. {}", w, r.player_total(), r.banker_total(), if r.dragon7 { "DRAGON 7!" } else if r.panda8 { "PANDA 8!" } else { "" });
                    }
                }
            }
            BPhase::Result => {
                if inp.confirm() || inp.pressed(Key::Act) {
                    if self.check_rounds.contains(&self.round) && self.check_stage == 0 && self.checks_asked < self.cfg.checks * 2 + 1 {
                        self.phase = BPhase::Check;
                        self.check_stage = 1;
                        self.check_entry = 0;
                        self.check_note = None;
                    } else if self.round >= self.cfg.rounds || self.bankroll <= 0 {
                        self.phase = BPhase::Done;
                    } else {
                        self.phase = BPhase::Bet;
                        self.msg = "PLACE YOUR BETS".into();
                    }
                }
            }
            BPhase::Check => {
                let step = if inp.held(Key::Fast) { 5 } else { 1 };
                if self.check_note.is_none() {
                    if inp.pressed(Key::Up) || inp.pressed(Key::Right) {
                        self.check_entry += step;
                    }
                    if inp.pressed(Key::Down) || inp.pressed(Key::Left) {
                        self.check_entry -= step;
                    }
                    if inp.confirm() {
                        let (want, label) = if self.check_stage == 1 { (self.rc_d7(), "DRAGON 7 COUNT") } else { (self.rc_p8(), "PANDA 8 COUNT") };
                        let ok = self.check_entry == want;
                        self.checks_asked += 1;
                        if ok {
                            self.checks_right += 1;
                        }
                        sfx.push(if ok { Sfx::Confirm } else { Sfx::Deny });
                        self.check_note = Some((ok, format!("{label} {:+}", want)));
                    }
                } else if inp.confirm() || inp.pressed(Key::Act) {
                    if self.check_stage == 1 {
                        self.check_stage = 2;
                        self.check_entry = 0;
                        self.check_note = None;
                    } else {
                        self.check_stage = 0;
                        self.check_rounds.retain(|r| *r != self.round);
                        self.check_note = None;
                        if self.round >= self.cfg.rounds {
                            self.phase = BPhase::Done;
                        } else {
                            self.phase = BPhase::Bet;
                            self.msg = "PLACE YOUR BETS".into();
                        }
                    }
                }
            }
            BPhase::Done => {
                if inp.confirm() || inp.pressed(Key::Act) {
                    return Some(self.outcome());
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(k: &[Key]) -> Input {
        Input::with_pressed(k)
    }

    /// Plays a whole table by the book, returning the outcome.
    fn play_perfectly(cfg: TableCfg, seed: u64) -> (Table, Outcome) {
        let mut t = Table::new(cfg, seed);
        let mut sfx = vec![];
        for _ in 0..40_000 {
            let key = match t.phase {
                TPhase::Preroll => {
                    if let Some(p) = &mut t.pre {
                        if p.asking {
                            p.entry = p.rc;
                        }
                    }
                    Key::Enter
                }
                TPhase::Bet => {
                    // bet by the ramp
                    let units = crate::drills::ramp(t.tc_now()).min(t.cfg.max_units);
                    t.bet = (units * t.cfg.unit).clamp(t.min_bet(), t.max_bet());
                    Key::Enter
                }
                TPhase::Insure => {
                    if t.cfg.devs && t.tc_now() >= bj::INSURANCE_AT {
                        Key::Ins
                    } else {
                        Key::Stand
                    }
                }
                TPhase::Play => match t.coach_play().unwrap() {
                    Act::Hit => Key::Hit,
                    Act::Stand => Key::Stand,
                    Act::Double => Key::Dbl,
                    Act::Split => Key::Split,
                },
                TPhase::Check => {
                    if t.check_note.is_none() {
                        t.check_entry = if t.check_stage == 1 { t.shoe.running(System::HiLo) } else { t.tc_now() };
                    }
                    Key::Enter
                }
                TPhase::Audit => {
                    if t.audit_asking {
                        t.audit_entry = t.shoe.running(System::HiLo);
                    }
                    Key::Enter
                }
                _ => Key::Enter,
            };
            if let Some(o) = t.update(0.3, &press(&[key]), &mut sfx) {
                return (t, o);
            }
        }
        panic!("table never finished: {:?}", t.phase);
    }

    #[test]
    fn a_table_plays_out_with_perfect_decisions() {
        let cfg = TableCfg { hands: 30, devs: true, bet_score: true, checks: 3, tc_checks: true, ..Default::default() };
        let (t, o) = play_perfectly(cfg, 17);
        assert_eq!(t.round, 30);
        assert!(o.acc > 0.99, "perfect play scores {}: {:?}", o.acc, o.lines);
        assert!(!o.failed);
    }

    #[test]
    fn the_bankroll_balances_to_the_chip() {
        let cfg = TableCfg { hands: 60, ..Default::default() };
        let (t, o) = play_perfectly(cfg, 5);
        assert_eq!(o.profit, Some(t.bankroll - t.start_bankroll));
        assert!(t.bankroll >= 0);
    }

    #[test]
    fn primed_tables_start_with_a_high_count_and_ask_for_it() {
        let cfg = TableCfg { prime: 80, prime_bias: 0.6, hands: 5, ..Default::default() };
        let t = Table::new(cfg, 3);
        assert_eq!(t.phase, TPhase::Preroll);
        assert!(t.shoe.running(System::HiLo) > 5, "count {}", t.shoe.running(System::HiLo));
        let (_, o) = play_perfectly(TableCfg { prime: 80, prime_bias: 0.6, hands: 5, ..Default::default() }, 3);
        assert!(o.lines.iter().any(|l| l.contains("COUNT CHECKS 1 OF 1")), "{:?}", o.lines);
    }

    #[test]
    fn heavy_spreads_heat_up_and_get_you_backed_off() {
        let cfg = TableCfg { hands: 200, heat: true, ..Default::default() };
        let mut t = Table::new(cfg, 8);
        let mut sfx = vec![];
        let mut out = None;
        for _ in 0..40_000 {
            let key = match t.phase {
                TPhase::Bet => {
                    t.bet = t.max_bet();
                    Key::Enter
                }
                TPhase::Insure => Key::Stand,
                TPhase::Play => Key::Stand,
                _ => Key::Enter,
            };
            if let Some(o) = t.update(0.3, &press(&[key]), &mut sfx) {
                out = Some(o);
                break;
            }
        }
        let o = out.expect("finished");
        assert!(t.backed_off || t.busted_out, "{:?}", o.lines);
        assert!(o.failed);
    }

    #[test]
    fn tipping_cools_the_heat_but_costs_money() {
        let cfg = TableCfg { hands: 10, heat: true, ..Default::default() };
        let mut t = Table::new(cfg, 8);
        t.heat = 40.0;
        t.round = 5;
        let mut sfx = vec![];
        t.tip(&mut sfx);
        assert!(t.heat < 40.0);
        assert_eq!(t.bankroll, 990);
        t.tip(&mut sfx);
        assert_eq!(t.bankroll, 990, "only once every couple of rounds");
    }

    #[test]
    fn the_audit_finds_a_cooked_shoe() {
        let cfg = TableCfg { hands: 400, audit: true, cooked: vec![10, 10, 10, 11, 12, 13, 1, 1], pen: 0.5, ..Default::default() };
        let (t, o) = play_perfectly(cfg, 33);
        let (c, ok) = t.audit_result.expect("audited");
        assert_eq!(c, 8);
        assert!(ok);
        assert!(o.flags.iter().any(|f| f.0 == "found_drift"));
        // a fair shoe finishes on zero
        let (t2, o2) = play_perfectly(TableCfg { hands: 400, audit: true, pen: 0.5, ..Default::default() }, 33);
        assert_eq!(t2.audit_result.unwrap().0, 0);
        assert!(!o2.flags.iter().any(|f| f.0 == "found_drift"));
    }

    #[test]
    fn baccarat_table_scores_side_bet_calls_and_checks() {
        let cfg = BaccCfg { rounds: 12, checks: 2, prime: 150, favor: vec![8, 9], ..Default::default() };
        let mut b = Bacc::new(cfg, 4);
        let mut sfx = vec![];
        let mut out = None;
        for _ in 0..5000 {
            match b.phase {
                BPhase::Preroll => {
                    if let Some(p) = &mut b.pre {
                        if p.asking {
                            p.entry = p.rc;
                        }
                    }
                }
                BPhase::Bet => {
                    b.d7_units = b.d7_hot() as i32;
                    b.p8_units = b.p8_hot() as i32;
                }
                BPhase::Check => {
                    if b.check_note.is_none() {
                        b.check_entry = if b.check_stage == 1 { b.rc_d7() } else { b.rc_p8() };
                    }
                }
                _ => {}
            }
            if let Some(o) = b.update(0.5, &press(&[Key::Enter]), &mut sfx) {
                out = Some(o);
                break;
            }
        }
        let o = out.expect("finished");
        assert!(o.acc > 0.99, "{:?}", o.lines);
        assert!(b.round == 12);
    }

    #[test]
    fn priming_makes_the_dragon_count_run_hot() {
        let mut hot = 0;
        for seed in 0..20 {
            let b = Bacc::new(BaccCfg { prime: 150, favor: vec![8, 9], ..Default::default() }, seed);
            if b.d7_hot() {
                hot += 1;
            }
        }
        assert!(hot >= 8, "{hot} of 20 primed shoes start hot");
    }
}
