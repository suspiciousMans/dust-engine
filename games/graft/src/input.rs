//! A device-independent snapshot of what the player did this frame, so the
//! whole game can be driven (and tested) without a window.

use glam::Vec2;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    /// Enter / A: place, select, confirm.
    Enter,
    /// Backspace / B: clear a slot, back out.
    Back,
    /// Escape / Start: pause.
    Esc,
    /// Space / X: run and pause.
    Act,
    /// Tab / Y: stop the run and return to editing.
    Alt,
    /// Q, E / LB, RB: previous / next instruction, page.
    Prev,
    Next,
    /// Hold: faster playback (Shift / RT).
    Fast,
    /// N / Back button: the keepers' ledger.
    Notes,
    /// Delete: remove a column and close the gap.
    Delete,
    /// I: open a blank column.
    Insert,
    /// M / L3: the arms menu.
    Arms,
    /// H / R3: the keeper's notes (a hint).
    Hint,
    /// W: a wait.
    Wait,
    /// Comma / period: step the run back / forward one cycle.
    StepBack,
    StepFwd,
    /// B: edit the board in the sandbox.
    Board,
    /// 1-9, 0: the numbered instructions.
    Digit(u8),
}

#[derive(Clone, Default, Debug)]
pub struct Input {
    pub pressed: Vec<Key>,
    pub held: Vec<Key>,
    /// Left stick, deadzoned, y down.
    pub stick: Vec2,
    /// The controller is the device in use: show its button prompts.
    pub pad: bool,
    /// Mouse position in canvas pixels, when it moved or is over the window.
    pub mouse: Option<Vec2>,
    pub click: bool,
    pub rclick: bool,
    pub wheel: f32,
}

#[allow(dead_code)]
impl Input {
    pub fn pressed(&self, k: Key) -> bool {
        self.pressed.contains(&k)
    }
    pub fn held(&self, k: Key) -> bool {
        self.held.contains(&k)
    }
    pub fn with_pressed(keys: &[Key]) -> Self {
        Self { pressed: keys.to_vec(), held: keys.to_vec(), ..Default::default() }
    }
    /// Confirm, by key or click.
    pub fn confirm(&self) -> bool {
        self.pressed(Key::Enter) || self.click
    }
    pub fn back(&self) -> bool {
        self.pressed(Key::Back) || self.pressed(Key::Esc) || self.rclick
    }
}
