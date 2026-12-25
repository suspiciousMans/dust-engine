//! A device-independent snapshot of what the player did this frame, so the
//! whole game can be driven (and tested) without a window.

use glam::Vec2;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    /// Space / A: jump (hold in the air to glide).
    Jump,
    /// E / X: light a lamp, talk, read, pull a lever.
    Act,
    /// F / Y or RT: throw a spark.
    Spark,
    /// Enter / A: confirm in menus.
    Enter,
    /// Backspace / B: back out.
    Back,
    /// Escape / START: pause.
    Esc,
    /// M / VIEW: the ledger (map and journal).
    Ledger,
    /// Q, E / LB, RB: previous / next page.
    PrevTab,
    NextTab,
    /// Tab / Y: secondary (erase a slot).
    Alt,
    /// C / L3: call Taper.
    Taper,
}

#[derive(Clone, Default, Debug)]
pub struct Input {
    pub pressed: Vec<Key>,
    pub held: Vec<Key>,
    /// Left stick, deadzoned, y down.
    pub stick: Vec2,
    /// The controller is the device in use: show its button prompts.
    pub pad: bool,
}

#[allow(dead_code)]
impl Input {
    pub fn pressed(&self, k: Key) -> bool {
        self.pressed.contains(&k)
    }
    pub fn held(&self, k: Key) -> bool {
        self.held.contains(&k)
    }
    /// -1..1 from a pair of held keys plus the stick.
    pub fn axis(&self, neg: Key, pos: Key) -> f32 {
        let keys = (self.held(pos) as i32 - self.held(neg) as i32) as f32;
        let stick = match (neg, pos) {
            (Key::Left, Key::Right) => self.stick.x,
            (Key::Up, Key::Down) => self.stick.y,
            _ => 0.0,
        };
        (keys + stick).clamp(-1.0, 1.0)
    }
    pub fn with_pressed(keys: &[Key]) -> Self {
        Self { pressed: keys.to_vec(), held: keys.to_vec(), ..Default::default() }
    }
    pub fn with_held(keys: &[Key]) -> Self {
        Self { held: keys.to_vec(), ..Default::default() }
    }
}
