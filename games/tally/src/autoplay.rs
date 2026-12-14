//! A perfect player, for tests and screenshots: reads the right answer out of an activity and
//! presses the key for it.

use crate::bj::{self, Act};
use crate::cards::System;
use crate::drills::{self, CPhase};
use crate::game::Activity;
use crate::input::{Input, Key};
use crate::table::{BPhase, TPhase};

fn key_for(a: Act) -> Key {
    match a {
        Act::Hit => Key::Hit,
        Act::Stand => Key::Stand,
        Act::Double => Key::Dbl,
        Act::Split => Key::Split,
    }
}

pub fn tag_key(t: i32) -> Key {
    Key::Tag(t as i8)
}

/// Sets any entry the activity is waiting on to the right value and returns the key to press.
pub fn step(act: &mut Activity) -> Input {
    let none = Input::default();
    let key = match act {
        Activity::Flash(f) => match f.current() {
            Some(c) => Some(tag_key(f.sys.tag(c.rank))),
            None => None,
        },
        Activity::Count(c) => match c.phase {
            CPhase::Show => None,
            CPhase::AskRc => {
                c.entry = c.rc;
                Some(Key::Enter)
            }
            CPhase::AskTc => {
                c.entry = c.true_answer();
                Some(Key::Enter)
            }
            CPhase::Reveal => Some(Key::Enter),
        },
        Activity::Tc(q) => {
            q.entry = q.answer();
            Some(Key::Enter)
        }
        Activity::Strat(s) => Some(if s.cur.insurance {
            if s.cur.tc.unwrap_or(0) >= bj::INSURANCE_AT {
                Key::Ins
            } else {
                Key::Stand
            }
        } else {
            key_for(s.right_answer())
        }),
        Activity::Ramp(q) => {
            q.step = drills::RAMP_STEPS.iter().position(|s| *s == drills::ramp(q.tc)).unwrap_or(0);
            Some(Key::Enter)
        }
        Activity::Floor(f) => {
            if f.asking {
                f.cursor = f.hottest();
                Some(Key::Enter)
            } else if f.reveal {
                Some(Key::Enter)
            } else {
                None
            }
        }
        Activity::Table(t) => match t.phase {
            TPhase::Preroll => {
                if let Some(p) = &mut t.pre {
                    if p.asking {
                        p.entry = p.rc;
                    }
                }
                Some(Key::Enter)
            }
            TPhase::Bet => {
                let units = drills::ramp(t.tc_now()).min(t.cfg.max_units);
                t.bet = (units * t.cfg.unit).clamp(t.min_bet(), t.max_bet().max(t.min_bet()));
                Some(Key::Enter)
            }
            TPhase::Insure => Some(if t.cfg.devs && t.tc_now() >= bj::INSURANCE_AT { Key::Ins } else { Key::Stand }),
            TPhase::Play => t.coach_play().map(key_for),
            TPhase::Check => {
                if t.check_note.is_none() {
                    t.check_entry = if t.check_stage == 1 { t.shoe.running(System::HiLo) } else { t.tc_now() };
                }
                Some(Key::Enter)
            }
            TPhase::Audit => {
                if t.audit_asking {
                    t.audit_entry = t.shoe.running(System::HiLo);
                    Some(Key::Enter)
                } else {
                    None
                }
            }
            _ => Some(Key::Enter),
        },
        Activity::Bacc(b) => match b.phase {
            BPhase::Preroll => {
                if let Some(p) = &mut b.pre {
                    if p.asking {
                        p.entry = p.rc;
                    }
                }
                Some(Key::Enter)
            }
            BPhase::Bet => {
                b.d7_units = b.d7_hot() as i32;
                b.p8_units = b.p8_hot() as i32;
                Some(Key::Enter)
            }
            BPhase::Check => {
                if b.check_note.is_none() {
                    b.check_entry = if b.check_stage == 1 { b.rc_d7() } else { b.rc_p8() };
                }
                Some(Key::Enter)
            }
            _ => Some(Key::Enter),
        },
    };
    match key {
        Some(k) => Input::with_pressed(&[k]),
        None => none,
    }
}
