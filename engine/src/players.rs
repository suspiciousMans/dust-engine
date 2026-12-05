//! Local multiplayer: N player slots, each bound to one input device, with
//! join/leave.
//!
//! [`PlayerSlots`] is pure bookkeeping (no SDL), so it is unit-testable and
//! games can drive it from any source. [`PlayerSlots::poll_join_leave`] is the
//! ready-made driver: Start / Enter joins the pressing device, Back / Escape
//! (pressed on the player's own device) leaves. Gameplay then asks
//! [`PlayerSlots::move_axis`] and [`PlayerSlots::action_pressed`] for a slot,
//! which only read that slot's device.

use sdl2::controller::{Axis, Button};
use sdl2::keyboard::Keycode;

use crate::input::Input;

/// A physical input source a player can be bound to. Pads are identified by
/// SDL instance id (`Input::pad_id`), so a binding survives other pads
/// connecting or leaving.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PlayerDevice {
    Keyboard,
    Pad(u32),
}

/// Fixed-capacity table of player slots.
#[derive(Clone, Debug)]
pub struct PlayerSlots {
    slots: Vec<Option<PlayerDevice>>,
}

impl PlayerSlots {
    pub fn new(max_players: usize) -> Self {
        Self { slots: vec![None; max_players] }
    }

    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// Number of joined players.
    pub fn count(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    /// Device bound to `slot`, if joined.
    pub fn device(&self, slot: usize) -> Option<PlayerDevice> {
        self.slots.get(slot).copied().flatten()
    }

    /// Slot a device is bound to.
    pub fn slot_of(&self, device: PlayerDevice) -> Option<usize> {
        self.slots.iter().position(|d| *d == Some(device))
    }

    /// Joined slot numbers in ascending order.
    pub fn active(&self) -> impl Iterator<Item = usize> + '_ {
        self.slots.iter().enumerate().filter_map(|(i, d)| d.map(|_| i))
    }

    /// Binds `device` to the lowest free slot. Returns its slot; if the device
    /// is already joined, returns the existing slot; `None` when full.
    pub fn join(&mut self, device: PlayerDevice) -> Option<usize> {
        if let Some(s) = self.slot_of(device) {
            return Some(s);
        }
        let free = self.slots.iter().position(Option::is_none)?;
        self.slots[free] = Some(device);
        Some(free)
    }

    /// Frees `slot`. Returns the device it held.
    pub fn leave(&mut self, slot: usize) -> Option<PlayerDevice> {
        self.slots.get_mut(slot).and_then(Option::take)
    }

    /// Drops every slot bound to a pad that is no longer connected.
    /// Returns the slots that were freed.
    pub fn drop_disconnected(&mut self, input: &Input) -> Vec<usize> {
        let mut freed = Vec::new();
        for (i, d) in self.slots.iter_mut().enumerate() {
            if let Some(PlayerDevice::Pad(id)) = *d {
                if input.pad_index(id).is_none() {
                    *d = None;
                    freed.push(i);
                }
            }
        }
        freed
    }

    /// Reads join/leave presses for this frame. Returns `(joined, left)` slots.
    pub fn poll_join_leave(&mut self, input: &Input) -> (Vec<usize>, Vec<usize>) {
        let mut joined = Vec::new();
        let mut left = Vec::new();
        // Leave first, so a device cannot leave and re-join in one frame.
        let leaving: Vec<usize> = self
            .active()
            .filter(|&s| match self.device(s) {
                Some(PlayerDevice::Keyboard) => input.just_pressed(Keycode::Escape),
                Some(PlayerDevice::Pad(id)) => {
                    input.pad_index(id).is_some_and(|i| input.pad_just_pressed(i, Button::Back))
                }
                None => false,
            })
            .collect();
        for s in leaving {
            self.leave(s);
            left.push(s);
        }
        if input.just_pressed(Keycode::Return) && self.slot_of(PlayerDevice::Keyboard).is_none() {
            if let Some(s) = self.join(PlayerDevice::Keyboard) {
                joined.push(s);
            }
        }
        for i in 0..input.pad_count() {
            let Some(id) = input.pad_id(i) else { continue };
            let dev = PlayerDevice::Pad(id);
            if input.pad_just_pressed(i, Button::Start) && self.slot_of(dev).is_none() {
                if let Some(s) = self.join(dev) {
                    joined.push(s);
                }
            }
        }
        (joined, left)
    }

    /// Movement stick for `slot`: left stick of its pad, or WASD / arrows for
    /// the keyboard player. Up is -y. `(0,0)` if the slot is empty.
    pub fn move_axis(&self, slot: usize, input: &Input) -> (f32, f32) {
        match self.device(slot) {
            Some(PlayerDevice::Pad(id)) => input.pad_index(id).map_or((0.0, 0.0), |i| input.pad_left_stick(i)),
            Some(PlayerDevice::Keyboard) => {
                let k = |a, b| (input.is_key_down(a) || input.is_key_down(b)) as i32 as f32;
                (
                    k(Keycode::D, Keycode::Right) - k(Keycode::A, Keycode::Left),
                    k(Keycode::S, Keycode::Down) - k(Keycode::W, Keycode::Up),
                )
            }
            None => (0.0, 0.0),
        }
    }

    /// Primary action: pad `A`, or keyboard Space, just pressed this frame.
    pub fn action_pressed(&self, slot: usize, input: &Input) -> bool {
        match self.device(slot) {
            Some(PlayerDevice::Pad(id)) => input.pad_index(id).is_some_and(|i| input.pad_just_pressed(i, Button::A)),
            Some(PlayerDevice::Keyboard) => input.just_pressed(Keycode::Space),
            None => false,
        }
    }

    /// Trigger-style analog read for a slot's pad (0 for keyboard / empty).
    pub fn pad_axis(&self, slot: usize, axis: Axis, input: &Input) -> f32 {
        match self.device(slot) {
            Some(PlayerDevice::Pad(id)) => input.pad_index(id).map_or(0.0, |i| input.pad_n_axis(i, axis)),
            _ => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_assigns_lowest_free_slot_and_is_idempotent() {
        let mut p = PlayerSlots::new(2);
        assert_eq!(p.join(PlayerDevice::Keyboard), Some(0));
        assert_eq!(p.join(PlayerDevice::Pad(7)), Some(1));
        assert_eq!(p.join(PlayerDevice::Keyboard), Some(0));
        assert_eq!(p.count(), 2);
        assert_eq!(p.join(PlayerDevice::Pad(9)), None, "full");
    }

    #[test]
    fn leave_frees_the_slot_for_the_next_joiner() {
        let mut p = PlayerSlots::new(3);
        p.join(PlayerDevice::Pad(1));
        p.join(PlayerDevice::Pad(2));
        assert_eq!(p.leave(0), Some(PlayerDevice::Pad(1)));
        assert_eq!(p.leave(0), None);
        assert_eq!(p.join(PlayerDevice::Pad(3)), Some(0));
        assert_eq!(p.active().collect::<Vec<_>>(), vec![0, 1]);
        assert_eq!(p.slot_of(PlayerDevice::Pad(2)), Some(1));
    }

    #[test]
    fn empty_slots_read_as_idle() {
        let p = PlayerSlots::new(2);
        let input = Input::new();
        assert_eq!(p.move_axis(0, &input), (0.0, 0.0));
        assert!(!p.action_pressed(1, &input));
        assert_eq!(p.device(5), None);
    }

    #[test]
    fn disconnected_pads_are_dropped_but_keyboard_stays() {
        let mut p = PlayerSlots::new(3);
        p.join(PlayerDevice::Keyboard);
        p.join(PlayerDevice::Pad(4));
        let freed = p.drop_disconnected(&Input::new()); // no pads connected
        assert_eq!(freed, vec![1]);
        assert_eq!(p.count(), 1);
    }
}
