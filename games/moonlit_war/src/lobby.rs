//! The party lobby: players join with their own controller (or the keyboard), pick a character
//! and ready up. The rest of the game only sees the resulting roster and input sources.

use dust_engine::input::Input;
use dust_engine::sdl2::controller::Button;
use dust_engine::sdl2::keyboard::Keycode;

use crate::party::Kind;

/// Where a player's input comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Src {
    Keyboard,
    /// SDL instance id of the pad.
    Pad(u32),
}

#[derive(Clone, Copy, Debug)]
pub struct Slot {
    pub src: Src,
    /// Index into `Kind::PLAYABLE`.
    pub pick: usize,
    pub locked: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    None,
    Back,
    Start,
}

pub struct Lobby {
    pub slots: Vec<Slot>,
    pub shuffle: bool,
    /// Left stick x last frame per pad id, for edge-triggered picking.
    prev: Vec<(u32, f32)>,
}

impl Lobby {
    pub fn new() -> Self {
        Self { slots: Vec::new(), shuffle: true, prev: Vec::new() }
    }

    pub fn all_locked(&self) -> bool {
        !self.slots.is_empty() && self.slots.iter().all(|s| s.locked)
    }

    /// Characters locked in by someone other than `slot`.
    fn taken(&self, kind: usize, except: usize) -> bool {
        self.slots.iter().enumerate().any(|(i, s)| i != except && s.locked && s.pick == kind)
    }

    fn first_free(&self) -> usize {
        (0..Kind::PLAYABLE.len()).find(|&k| !self.slots.iter().any(|s| s.pick == k)).unwrap_or(0)
    }

    fn cycle(&mut self, i: usize, dir: i32) {
        let n = Kind::PLAYABLE.len() as i32;
        let mut k = self.slots[i].pick as i32;
        for _ in 0..n {
            k = (k + dir).rem_euclid(n);
            if !self.taken(k as usize, i) {
                self.slots[i].pick = k as usize;
                return;
            }
        }
    }

    fn lock(&mut self, i: usize) {
        if !self.taken(self.slots[i].pick, i) {
            self.slots[i].locked = true;
        }
    }

    pub fn roster(&self) -> Vec<Kind> {
        self.slots.iter().map(|s| Kind::PLAYABLE[s.pick]).collect()
    }

    pub fn sources(&self) -> Vec<Src> {
        self.slots.iter().map(|s| s.src).collect()
    }

    fn prev_x(&self, id: u32) -> f32 {
        self.prev.iter().find(|(i, _)| *i == id).map_or(0.0, |(_, x)| *x)
    }

    /// One frame of lobby input.
    pub fn update(&mut self, inp: &Input) -> Outcome {
        let mut out = Outcome::None;
        // Every pad: join, move, ready, leave.
        for i in 0..inp.pad_count() {
            let Some(id) = inp.pad_id(i) else { continue };
            let src = Src::Pad(id);
            let sx = inp.pad_left_stick(i).0;
            let edge = sx.abs() > 0.6 && self.prev_x(id).abs() <= 0.6;
            let dir = if inp.pad_just_pressed(i, Button::DPadLeft) || (edge && sx < 0.0) {
                -1
            } else if inp.pad_just_pressed(i, Button::DPadRight) || (edge && sx > 0.0) {
                1
            } else {
                0
            };
            let a = inp.pad_just_pressed(i, Button::A);
            let b = inp.pad_just_pressed(i, Button::B);
            let start = inp.pad_just_pressed(i, Button::Start);
            let y = inp.pad_just_pressed(i, Button::Y);
            out = self.handle(src, dir, a, b, start, y, out);
        }
        // The keyboard, as another player.
        let kb = |k: Keycode| inp.just_pressed(k);
        let dir = (kb(Keycode::D) || kb(Keycode::Right)) as i32 - (kb(Keycode::A) || kb(Keycode::Left)) as i32;
        let a = kb(Keycode::Return) || kb(Keycode::Space) || kb(Keycode::KpEnter);
        let b = kb(Keycode::Escape) || kb(Keycode::Backspace);
        out = self.handle(Src::Keyboard, dir, a, b, false, kb(Keycode::Tab), out);
        self.prev = (0..inp.pad_count()).filter_map(|i| inp.pad_id(i).map(|id| (id, inp.pad_left_stick(i).0))).collect();
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn handle(&mut self, src: Src, dir: i32, a: bool, b: bool, start: bool, y: bool, mut out: Outcome) -> Outcome {
        let idx = self.slots.iter().position(|s| s.src == src);
        match idx {
            None => {
                if a && self.slots.len() < 4 {
                    let pick = self.first_free();
                    self.slots.push(Slot { src, pick, locked: false });
                } else if b && self.slots.is_empty() {
                    out = Outcome::Back;
                }
            }
            Some(i) => {
                if dir != 0 && !self.slots[i].locked {
                    self.cycle(i, dir);
                }
                if y {
                    self.shuffle = !self.shuffle;
                }
                if a {
                    if !self.slots[i].locked {
                        self.lock(i);
                    } else if self.all_locked() {
                        out = Outcome::Start;
                    }
                }
                if start && self.all_locked() {
                    out = Outcome::Start;
                }
                if b {
                    if self.slots[i].locked {
                        self.slots[i].locked = false;
                    } else {
                        self.slots.remove(i);
                    }
                }
            }
        }
        out
    }

    /// Forget pads that were unplugged.
    pub fn drop_missing(&mut self, inp: &Input) {
        self.slots.retain(|s| match s.src {
            Src::Keyboard => true,
            Src::Pad(id) => inp.pad_index(id).is_some(),
        });
    }
}
