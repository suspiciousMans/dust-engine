//! The repairs: small hands-on jobs at each landing. Each is a state machine
//! driven by the same `Input` as the rest of the game, so the test bot can do them.

use dust_engine::glam::Vec2;

use crate::sim::Input;

#[derive(Clone, Debug)]
pub enum Task {
    /// Hold USE to throw the breaker.
    Breaker { t: f32 },
    /// Keep the cursor inside the ring while the wind pulls it.
    Lamp { cur: Vec2, t: f32 },
    /// Ratchet the turnbuckle: alternate left and right hand. Jammed during gusts.
    Turn { n: u32, next_left: bool, jam: f32 },
    /// Choose the right fuse.
    Fuse { cursor: usize, wrong: u32, flash: f32 },
    /// Repeat the tones: a tone-memory splice.
    Splice { stage: SpliceStage, shown: usize, t: f32, input_at: usize, len: usize, fails: u32 },
    /// Match the dial to the tone in your ear.
    Tune { dial: f32, held: f32, perfect: f32, hum: f32 },
    /// Press at the peak of the pulse, three times.
    Gap { phase: f32, hits: u32, miss: u32, flash: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpliceStage {
    Show,
    Input,
    Done,
}

pub const SPLICE_SEQ: [u8; 5] = [0, 2, 1, 3, 0];
pub const FUSES: [&str; 4] = ["1 A", "3 A", "7 A", "15 A"];
pub const FUSE_RIGHT: usize = 1;
pub const TUNE_TARGET: f32 = 0.62;
pub const TUNE_NEED: f32 = 4.0;
pub const LAMP_NEED: f32 = 6.0;
pub const TURN_NEED: u32 = 14;
pub const GAP_PERIOD: f32 = 1.5;

#[derive(Clone, Copy, Debug, Default)]
pub struct Ctx {
    pub gust: f32,
    pub time: f32,
    pub brace: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Out {
    pub done: bool,
    pub abort: bool,
    /// The task hurt you (a shock or a slip).
    pub shock: bool,
    /// Something clicked / a tone should play.
    pub tick: bool,
    pub tone: Option<u8>,
    pub perfect: bool,
}

impl Task {
    pub fn new(n: u8) -> Task {
        match n {
            0 => Task::Breaker { t: 0.0 },
            1 => Task::Lamp { cur: Vec2::new(0.5, -0.4), t: 0.0 },
            2 => Task::Turn { n: 0, next_left: true, jam: 0.0 },
            3 => Task::Fuse { cursor: 0, wrong: 0, flash: 0.0 },
            4 => Task::Splice { stage: SpliceStage::Show, shown: 0, t: -0.8, input_at: 0, len: SPLICE_SEQ.len(), fails: 0 },
            5 => Task::Tune { dial: 0.3, held: 0.0, perfect: 0.0, hum: 0.0 },
            _ => Task::Gap { phase: 0.0, hits: 0, miss: 0, flash: 0.0 },
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Task::Breaker { .. } => "MAIN BREAKER",
            Task::Lamp { .. } => "AVIATION LAMP",
            Task::Turn { .. } => "TURNBUCKLE",
            Task::Fuse { .. } => "FEEDER FUSE",
            Task::Splice { .. } => "COAX SPLICE",
            Task::Tune { .. } => "TUNING COIL",
            Task::Gap { .. } => "SPARK GAP",
        }
    }

    /// 0..1 how close to done.
    pub fn progress(&self) -> f32 {
        match self {
            Task::Breaker { t } => (t / 1.6).min(1.0),
            Task::Lamp { t, .. } => (t / LAMP_NEED).min(1.0),
            Task::Turn { n, .. } => *n as f32 / TURN_NEED as f32,
            Task::Fuse { .. } => 0.0,
            Task::Splice { input_at, len, .. } => *input_at as f32 / *len as f32,
            Task::Tune { held, .. } => (held / TUNE_NEED).min(1.0),
            Task::Gap { hits, .. } => *hits as f32 / 3.0,
        }
    }

    pub fn update(&mut self, inp: &Input, dt: f32, cx: &Ctx) -> Out {
        let mut o = Out::default();
        if inp.back || inp.release {
            o.abort = true;
            return o;
        }
        match self {
            Task::Breaker { t } => {
                if inp.use_held {
                    *t += dt;
                    if *t >= 1.6 {
                        o.done = true;
                    }
                } else {
                    *t = (*t - dt * 2.0).max(0.0);
                }
            }
            Task::Lamp { cur, t } => {
                // Wind pulls the cursor around; you pull it back.
                let amp = 0.3 + cx.gust * 1.2;
                let drift = Vec2::new((cx.time * 1.9).sin() + (cx.time * 3.7).sin() * 0.5, (cx.time * 1.4 + 1.0).cos() + (cx.time * 4.3).sin() * 0.4) * amp;
                *cur += drift * dt * 0.55 + inp.look * 2.2 + inp.stick * dt * 1.2;
                if cx.brace {
                    *cur -= drift * dt * 0.3;
                }
                cur.x = cur.x.clamp(-1.0, 1.0);
                cur.y = cur.y.clamp(-1.0, 1.0);
                if cur.length() < 0.24 {
                    *t += dt;
                } else {
                    *t = (*t - dt * 0.6).max(0.0);
                }
                if *t >= LAMP_NEED {
                    o.done = true;
                }
            }
            Task::Turn { n, next_left, jam } => {
                *jam = if cx.gust > 0.35 { 1.0 } else { (*jam - dt * 2.0).max(0.0) };
                let press = if *next_left { inp.l } else { inp.r };
                let wrong = if *next_left { inp.r } else { inp.l };
                if cx.gust > 0.35 {
                    if inp.l || inp.r {
                        o.shock = false;
                    }
                } else if press {
                    *n += 1;
                    *next_left = !*next_left;
                    o.tick = true;
                    if *n >= TURN_NEED {
                        o.done = true;
                    }
                } else if wrong {
                    *n = n.saturating_sub(1);
                }
            }
            Task::Fuse { cursor, wrong, flash } => {
                *flash = (*flash - dt * 2.0).max(0.0);
                if inp.dirs[2] {
                    *cursor = (*cursor + FUSES.len() - 1) % FUSES.len();
                    o.tick = true;
                }
                if inp.dirs[3] {
                    *cursor = (*cursor + 1) % FUSES.len();
                    o.tick = true;
                }
                if inp.use_ {
                    if *cursor == FUSE_RIGHT {
                        o.done = true;
                    } else {
                        *wrong += 1;
                        *flash = 1.0;
                        o.shock = true;
                    }
                }
            }
            Task::Splice { stage, shown, t, input_at, len, fails } => match *stage {
                SpliceStage::Show => {
                    *t += dt;
                    if *t >= 0.0 && *t < 0.01 + dt {
                        // fall through to the tone below
                    }
                    let step = 0.85;
                    let k = (*t / step).floor() as i32;
                    if k >= 0 && (k as usize) >= *shown && *shown < *len {
                        o.tone = Some(SPLICE_SEQ[*shown]);
                        *shown += 1;
                    }
                    if *shown >= *len && *t > step * *len as f32 + 0.4 {
                        *stage = SpliceStage::Input;
                        *input_at = 0;
                    }
                }
                SpliceStage::Input => {
                    for d in 0..4u8 {
                        if inp.dirs[d as usize] {
                            o.tone = Some(d);
                            if SPLICE_SEQ[*input_at] == d {
                                *input_at += 1;
                                if *input_at >= *len {
                                    *stage = SpliceStage::Done;
                                    o.done = true;
                                }
                            } else {
                                *fails += 1;
                                *input_at = 0;
                                o.shock = true;
                                *stage = SpliceStage::Show;
                                *shown = 0;
                                *t = -1.2;
                            }
                            break;
                        }
                    }
                }
                SpliceStage::Done => {}
            },
            Task::Tune { dial, held, perfect, hum } => {
                let fine = if cx.brace { 0.25 } else { 1.0 };
                let drift = (cx.time * 0.9).sin() * 0.012 * (0.4 + cx.gust);
                *dial += (inp.look.x * 0.9 + inp.stick.x * dt * 0.5) * fine + drift * dt;
                *dial = dial.clamp(0.0, 1.0);
                let err = (*dial - TUNE_TARGET).abs();
                *hum = err;
                if err < 0.035 {
                    *held += dt;
                    if err < 0.012 {
                        *perfect += dt;
                    }
                } else {
                    *held = (*held - dt * 1.5).max(0.0);
                    *perfect = (*perfect - dt * 2.0).max(0.0);
                }
                if *held >= TUNE_NEED {
                    o.done = true;
                    o.perfect = *perfect >= TUNE_NEED * 0.6;
                }
            }
            Task::Gap { phase, hits, miss, flash } => {
                *phase = (*phase + dt / GAP_PERIOD) % 1.0;
                *flash = (*flash - dt * 2.0).max(0.0);
                if inp.use_ {
                    // The peak is at phase 0.5.
                    if (*phase - 0.5).abs() < 0.09 {
                        *hits += 1;
                        o.tick = true;
                        if *hits >= 3 {
                            o.done = true;
                        }
                    } else {
                        *hits = 0;
                        *miss += 1;
                        *flash = 1.0;
                        o.shock = true;
                    }
                }
            }
        }
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press() -> Input {
        Input { use_: true, ..Input::default() }
    }

    #[test]
    fn splice_needs_the_right_tones() {
        let mut t = Task::new(4);
        let cx = Ctx::default();
        let mut tones = Vec::new();
        for _ in 0..400 {
            let o = t.update(&Input::default(), 0.05, &cx);
            if let Some(x) = o.tone {
                tones.push(x);
            }
        }
        assert_eq!(tones, SPLICE_SEQ.to_vec());
        let mut done = false;
        for d in SPLICE_SEQ {
            let mut i = Input::default();
            i.dirs[d as usize] = true;
            done = t.update(&i, 0.05, &cx).done;
        }
        assert!(done);
    }

    #[test]
    fn wrong_fuse_shocks_and_right_one_finishes() {
        let mut t = Task::new(3);
        let cx = Ctx::default();
        assert!(t.update(&press(), 0.1, &cx).shock);
        let mut r = Input::default();
        r.dirs[3] = true;
        t.update(&r, 0.1, &cx);
        assert!(t.update(&press(), 0.1, &cx).done);
    }

    #[test]
    fn breaker_needs_a_held_press() {
        let mut t = Task::new(0);
        let cx = Ctx::default();
        let hold = Input { use_held: true, ..Input::default() };
        let mut done = false;
        for _ in 0..40 {
            done |= t.update(&hold, 0.05, &cx).done;
        }
        assert!(done);
    }

    #[test]
    fn turnbuckle_jams_in_a_gust() {
        let mut t = Task::new(2);
        let gust = Ctx { gust: 0.8, ..Ctx::default() };
        let l = Input { l: true, ..Input::default() };
        t.update(&l, 0.05, &gust);
        assert!(matches!(t, Task::Turn { n: 0, .. }));
        let calm = Ctx::default();
        t.update(&l, 0.05, &calm);
        assert!(matches!(t, Task::Turn { n: 1, .. }));
    }
}
