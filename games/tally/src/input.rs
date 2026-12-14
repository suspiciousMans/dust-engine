//! A device-independent snapshot of what the player did this frame, so the
//! whole game can be driven (and tested) without a window.

use glam::Vec2;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    /// Enter / A: confirm, deal.
    Enter,
    /// Backspace / B: back out, undo.
    Back,
    /// Escape / Start: pause.
    Esc,
    /// Space / X: skip, hurry, next.
    Act,
    /// Tab / Y: alternate view (peek at the count when the coach allows).
    Alt,
    /// Q, E / LB, RB: previous / next page.
    Prev,
    Next,
    /// Hold: bigger tags (+2 / -2) and bigger bet steps.
    Fast,
    /// N / View: the journal.
    Notes,
    /// H: hit.
    Hit,
    /// S: stand.
    Stand,
    /// D: double down.
    Dbl,
    /// P: split.
    Split,
    /// I: insurance.
    Ins,
    /// T: tip the dealer.
    Tip,
    /// C: coach on/off.
    Coach,
    /// R: go again.
    Retry,
    /// L: the lesson.
    Lesson,
    /// A tag clicked on screen: -2 ..= 2.
    Tag(i8),
    /// 1-9, 0.
    Digit(u8),
}

#[derive(Clone, Default, Debug)]
pub struct Input {
    pub pressed: Vec<Key>,
    pub held: Vec<Key>,
    pub stick: Vec2,
    /// The controller is the device in use: show its button prompts.
    pub pad: bool,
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
    pub fn digit(&self) -> Option<u8> {
        self.pressed.iter().find_map(|k| if let Key::Digit(d) = k { Some(*d) } else { None })
    }
}
