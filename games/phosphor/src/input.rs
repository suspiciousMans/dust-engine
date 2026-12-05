//! A device-independent snapshot of what the player did this frame, so the
//! whole game can be driven (and tested) without a window.

use glam::Vec2;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Back,
    Tab,
    Space,
    Esc,
    F1,
    F2,
    F3,
    F4,
    F5,
    N1,
    N2,
    N3,
    N4,
    N5,
    N6,
    Plus,
    Minus,
    P,
    C,
    N,
    /// Controller shoulder buttons: previous / next console tab.
    PrevTab,
    NextTab,
    Shift,
}

#[derive(Clone, Default, Debug)]
pub struct Input {
    pub pressed: Vec<Key>,
    pub held: Vec<Key>,
    /// Mouse position in canvas pixels, when it is over the picture.
    pub mouse: Option<Vec2>,
    pub click: bool,
    pub rclick: bool,
    /// Left button is down (drags).
    pub click_held: bool,
    /// Wheel notches this frame, up positive.
    pub wheel: i32,
    /// True if the mouse moved this frame (to decide who owns the cursor).
    pub mouse_moved: bool,
    /// Left stick, deadzoned, y down. Adds analog control wherever arrows steer.
    pub stick: Vec2,
    /// The controller is the device in use: show its button prompts.
    pub pad: bool,
}

impl Input {
    pub fn pressed(&self, k: Key) -> bool {
        self.pressed.contains(&k)
    }
    pub fn held(&self, k: Key) -> bool {
        self.held.contains(&k)
    }
    /// -1, 0 or 1 from a pair of held keys.
    pub fn axis(&self, neg: Key, pos: Key) -> f32 {
        let keys = (self.held(pos) as i32 - self.held(neg) as i32) as f32;
        let stick = match (neg, pos) {
            (Key::Left, Key::Right) => self.stick.x,
            (Key::Up, Key::Down) => self.stick.y,
            (Key::Down, Key::Up) => -self.stick.y,
            _ => 0.0,
        };
        (keys + stick).clamp(-1.0, 1.0)
    }
    /// Any key, click or tap this frame.
    pub fn any(&self) -> bool {
        !self.pressed.is_empty() || self.click || self.rclick
    }
    /// A script-friendly constructor for tests.
    #[allow(dead_code)]
    pub fn with_pressed(keys: &[Key]) -> Self {
        Self {
            pressed: keys.to_vec(),
            held: keys.to_vec(),
            ..Default::default()
        }
    }
    #[allow(dead_code)]
    pub fn with_held(keys: &[Key]) -> Self {
        Self {
            held: keys.to_vec(),
            ..Default::default()
        }
    }
    #[allow(dead_code)]
    pub fn clicking(at: Vec2) -> Self {
        Self {
            mouse: Some(at),
            click: true,
            click_held: true,
            mouse_moved: true,
            ..Default::default()
        }
    }
}
