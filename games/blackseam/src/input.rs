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
    /// Backspace / B: back out, leave build mode.
    Back,
    /// Escape / Start: pause.
    Esc,
    /// Space / X: the thing under the cursor (relight, priority).
    Act,
    /// Tab / Y: build menu on and off.
    Alt,
    /// Q, E / LB, RB: previous / next (item, page).
    Prev,
    Next,
    /// Hold: three times speed (Shift / RT).
    Fast,
    /// N / Back button: the ledger.
    Notes,
    /// Delete / (pad: hold LB in select mode): tear down.
    Demolish,
    /// F / RB in select mode: switch a lantern's fuel.
    Fuel,
    /// C / L-stick click: call the Dim now.
    Call,
    /// M: minimap on and off.
    Map,
    /// O / L3: offer lumen at the Throat.
    Offer,
    /// 1-4: jump to a build category.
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
