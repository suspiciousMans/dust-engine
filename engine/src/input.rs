use std::collections::HashSet;

use sdl2::controller::{Axis, Button, GameController};
use sdl2::event::{Event, WindowEvent};
use sdl2::keyboard::Keycode;
use sdl2::mouse::MouseButton;
use sdl2::GameControllerSubsystem;

/// Raw `i16` axis values below this fraction of full range are treated as
/// zero — cheap analog sticks rarely rest at exactly 0, so without a
/// deadzone a "centered" stick would still drive slow drift.
const STICK_DEADZONE: f32 = 0.15;
/// How far the left stick must lean to count as a d-pad press for menus.
const STICK_DIGITAL: f32 = 0.55;
/// Stick travel that marks the controller as the device in use.
const STICK_ACTIVE: f32 = 0.35;

/// Which kind of device the player touched last: games use it to switch
/// on-screen button prompts between keyboard keys and controller buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Device {
    #[default]
    KeyboardMouse,
    Controller,
}

/// A direction for menu navigation; see [`Input::nav_held`] and [`Input::nav_just_pressed`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavDir {
    Up,
    Down,
    Left,
    Right,
}

impl NavDir {
    pub const ALL: [NavDir; 4] = [NavDir::Up, NavDir::Down, NavDir::Left, NavDir::Right];
    fn idx(self) -> usize {
        self as usize
    }
}

#[derive(Default)]
pub struct Input {
    keys_down: HashSet<Keycode>,
    keys_pressed: HashSet<Keycode>,
    keys_released: HashSet<Keycode>,
    buttons_down: HashSet<MouseButton>,
    buttons_pressed: HashSet<MouseButton>,
    mouse_pos: (i32, i32),
    mouse_delta: (i32, i32),
    // Only one controller is tracked at a time — the first one connected;
    // fine for a single local player. Held here (rather than on `Platform`)
    // since `Input` already owns every other input state.
    controller: Option<GameController>,
    controller_buttons_down: HashSet<Button>,
    controller_buttons_pressed: HashSet<Button>,
    left_stick: (f32, f32),
    right_stick: (f32, f32),
    triggers: (f32, f32),
    last_device: Device,
    /// The left stick read as four digital directions, held and this frame's edges.
    stick_dirs: [bool; 4],
    stick_dirs_pressed: [bool; 4],
}

impl Input {
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears the per-frame edge-triggered state (just-pressed/released, mouse delta).
    /// Call once at the start of each frame, before draining events.
    pub fn begin_frame(&mut self) {
        self.keys_pressed.clear();
        self.keys_released.clear();
        self.buttons_pressed.clear();
        self.controller_buttons_pressed.clear();
        self.stick_dirs_pressed = [false; 4];
        self.mouse_delta = (0, 0);
    }

    /// Re-derives the stick's digital directions after it moved, recording new presses.
    fn update_stick_dirs(&mut self) {
        let (x, y) = self.left_stick;
        let now = [y < -STICK_DIGITAL, y > STICK_DIGITAL, x < -STICK_DIGITAL, x > STICK_DIGITAL];
        for i in 0..4 {
            if now[i] && !self.stick_dirs[i] {
                self.stick_dirs_pressed[i] = true;
            }
        }
        self.stick_dirs = now;
    }

    fn normalize_axis(raw: i16) -> f32 {
        let value = raw as f32 / i16::MAX as f32;
        if value.abs() < STICK_DEADZONE {
            0.0
        } else {
            value.clamp(-1.0, 1.0)
        }
    }

    /// Handles keyboard/mouse events unconditionally; controller connect/
    /// disconnect events additionally need `controller_subsystem` to open/
    /// query the device (only available from `Platform`, not stored here).
    pub fn handle_event(&mut self, event: &Event, controller_subsystem: &GameControllerSubsystem) {
        match *event {
            Event::KeyDown {
                keycode: Some(k),
                repeat: false,
                ..
            } => {
                self.keys_down.insert(k);
                self.keys_pressed.insert(k);
                self.last_device = Device::KeyboardMouse;
            }
            Event::KeyUp {
                keycode: Some(k), ..
            } => {
                self.keys_down.remove(&k);
                self.keys_released.insert(k);
            }
            Event::MouseButtonDown { mouse_btn, .. } => {
                self.buttons_down.insert(mouse_btn);
                self.buttons_pressed.insert(mouse_btn);
                self.last_device = Device::KeyboardMouse;
            }
            Event::MouseButtonUp { mouse_btn, .. } => {
                self.buttons_down.remove(&mouse_btn);
            }
            Event::MouseMotion {
                x, y, xrel, yrel, ..
            } => {
                self.mouse_pos = (x, y);
                self.mouse_delta.0 += xrel;
                self.mouse_delta.1 += yrel;
                if xrel.abs() + yrel.abs() > 2 {
                    self.last_device = Device::KeyboardMouse;
                }
            }
            Event::ControllerDeviceAdded { which, .. } => {
                if self.controller.is_none() {
                    match controller_subsystem.open(which) {
                        Ok(controller) => {
                            log::info!("controller connected: {}", controller.name());
                            self.controller = Some(controller);
                            self.last_device = Device::Controller;
                        }
                        Err(err) => log::warn!("failed to open controller {which}: {err}"),
                    }
                }
            }
            Event::ControllerDeviceRemoved { which, .. } => {
                if self.controller.as_ref().is_some_and(|c| c.instance_id() == which as u32) {
                    log::info!("controller disconnected");
                    self.controller = None;
                    self.controller_buttons_down.clear();
                    self.left_stick = (0.0, 0.0);
                    self.right_stick = (0.0, 0.0);
                    self.stick_dirs = [false; 4];
                    self.last_device = Device::KeyboardMouse;
                }
            }
            Event::ControllerAxisMotion { axis, value, .. } => {
                let normalized = Self::normalize_axis(value);
                match axis {
                    Axis::LeftX => self.left_stick.0 = normalized,
                    Axis::LeftY => self.left_stick.1 = normalized,
                    Axis::RightX => self.right_stick.0 = normalized,
                    Axis::RightY => self.right_stick.1 = normalized,
                    Axis::TriggerLeft => self.triggers.0 = normalized.max(0.0),
                    Axis::TriggerRight => self.triggers.1 = normalized.max(0.0),
                }
                if normalized.abs() > STICK_ACTIVE {
                    self.last_device = Device::Controller;
                }
                self.update_stick_dirs();
            }
            Event::ControllerButtonDown { button, .. } => {
                self.controller_buttons_down.insert(button);
                self.controller_buttons_pressed.insert(button);
                self.last_device = Device::Controller;
            }
            Event::ControllerButtonUp { button, .. } => {
                self.controller_buttons_down.remove(&button);
            }
            // SDL delivers no `KeyUp`/`ButtonUp` for inputs released while the
            // window is unfocused (holding W during an alt-tab, say), which
            // would otherwise leave them stuck "held" on return and keep the
            // character walking. Clear all held + edge state on focus loss so
            // nothing carries over.
            Event::Window { win_event: WindowEvent::FocusLost, .. } => {
                self.keys_down.clear();
                self.keys_pressed.clear();
                self.keys_released.clear();
                self.buttons_down.clear();
                self.buttons_pressed.clear();
                self.controller_buttons_down.clear();
                self.controller_buttons_pressed.clear();
                self.left_stick = (0.0, 0.0);
                self.right_stick = (0.0, 0.0);
                self.triggers = (0.0, 0.0);
                self.stick_dirs = [false; 4];
                self.stick_dirs_pressed = [false; 4];
                self.mouse_delta = (0, 0);
            }
            _ => {}
        }
    }

    pub fn is_key_down(&self, key: Keycode) -> bool {
        self.keys_down.contains(&key)
    }

    pub fn just_pressed(&self, key: Keycode) -> bool {
        self.keys_pressed.contains(&key)
    }

    pub fn just_released(&self, key: Keycode) -> bool {
        self.keys_released.contains(&key)
    }

    pub fn is_button_down(&self, button: MouseButton) -> bool {
        self.buttons_down.contains(&button)
    }

    pub fn button_just_pressed(&self, button: MouseButton) -> bool {
        self.buttons_pressed.contains(&button)
    }

    pub fn mouse_pos(&self) -> (i32, i32) {
        self.mouse_pos
    }

    pub fn mouse_delta(&self) -> (i32, i32) {
        self.mouse_delta
    }

    /// `(x, y)`, each in `-1.0..=1.0`, deadzoned. `y` follows SDL's raw axis
    /// convention (positive = down) — negate it if you want positive = up.
    pub fn left_stick(&self) -> (f32, f32) {
        self.left_stick
    }

    pub fn right_stick(&self) -> (f32, f32) {
        self.right_stick
    }

    pub fn controller_button_down(&self, button: Button) -> bool {
        self.controller_buttons_down.contains(&button)
    }

    pub fn controller_just_pressed(&self, button: Button) -> bool {
        self.controller_buttons_pressed.contains(&button)
    }

    /// Normalised (deadzoned) value of a controller axis; sticks keep SDL's convention (down = +).
    pub fn pad_axis(&self, axis: Axis) -> f32 {
        match axis {
            Axis::LeftX => self.left_stick.0,
            Axis::LeftY => self.left_stick.1,
            Axis::RightX => self.right_stick.0,
            Axis::RightY => self.right_stick.1,
            Axis::TriggerLeft => self.triggers.0,
            Axis::TriggerRight => self.triggers.1,
        }
    }

    /// The device the player used most recently (for button prompts).
    pub fn last_device(&self) -> Device {
        self.last_device
    }

    /// True while a controller is connected.
    pub fn controller_connected(&self) -> bool {
        self.controller.is_some()
    }

    /// Menu direction held on the d-pad or the left stick.
    pub fn nav_held(&self, dir: NavDir) -> bool {
        self.stick_dirs[dir.idx()] || self.controller_buttons_down.contains(&Self::dpad(dir))
    }

    /// Menu direction pressed this frame on the d-pad or the left stick
    /// (the stick counts once per push past its threshold, like a key).
    pub fn nav_just_pressed(&self, dir: NavDir) -> bool {
        self.stick_dirs_pressed[dir.idx()] || self.controller_buttons_pressed.contains(&Self::dpad(dir))
    }

    fn dpad(dir: NavDir) -> Button {
        match dir {
            NavDir::Up => Button::DPadUp,
            NavDir::Down => Button::DPadDown,
            NavDir::Left => Button::DPadLeft,
            NavDir::Right => Button::DPadRight,
        }
    }

    /// Test and replay hook: feed a stick position as if SDL reported it.
    pub fn set_left_stick(&mut self, x: f32, y: f32) {
        self.left_stick = (x, y);
        if x.abs().max(y.abs()) > STICK_ACTIVE {
            self.last_device = Device::Controller;
        }
        self.update_stick_dirs();
    }

    /// Every key currently held.
    pub fn keys_down(&self) -> impl Iterator<Item = Keycode> + '_ {
        self.keys_down.iter().copied()
    }

    /// Keys that went down this frame (for rebinding capture, see `input_map`).
    pub fn keys_just_pressed(&self) -> impl Iterator<Item = Keycode> + '_ {
        self.keys_pressed.iter().copied()
    }
    pub fn buttons_just_pressed(&self) -> impl Iterator<Item = MouseButton> + '_ {
        self.buttons_pressed.iter().copied()
    }
    pub fn controller_buttons_just_pressed(&self) -> impl Iterator<Item = Button> + '_ {
        self.controller_buttons_pressed.iter().copied()
    }
}

#[cfg(test)]
mod pad_tests {
    use super::*;

    #[test]
    fn stick_reads_as_digital_presses_once_per_push() {
        let mut i = Input::new();
        i.begin_frame();
        i.set_left_stick(0.0, 0.9);
        assert!(i.nav_just_pressed(NavDir::Down) && i.nav_held(NavDir::Down));
        assert_eq!(i.last_device(), Device::Controller);
        i.begin_frame();
        i.set_left_stick(0.0, 0.95);
        assert!(!i.nav_just_pressed(NavDir::Down), "holding is not a new press");
        assert!(i.nav_held(NavDir::Down));
        i.begin_frame();
        i.set_left_stick(0.0, 0.0);
        assert!(!i.nav_held(NavDir::Down));
        i.begin_frame();
        i.set_left_stick(-0.8, 0.0);
        assert!(i.nav_just_pressed(NavDir::Left));
        assert!(!i.nav_just_pressed(NavDir::Up));
    }
}
