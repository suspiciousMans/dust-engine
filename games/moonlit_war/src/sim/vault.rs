//! Sealed vaults: two rune plates, one door. Hold both at once (two players, or one player running
//! between them before the first goes dark) and the seal gives way for good.

use dust_engine::glam::{Vec2, Vec3};

use super::*;

/// How long a plate stays lit after the last body steps off it.
pub const PLATE_HOLD: f32 = 12.0;

impl Sim {
    /// Make the world's vault match what has been opened.
    pub(crate) fn sync_vaults(&mut self) {
        let bit = 1u32 << self.region.min(31);
        let opened = self.vaults_open & bit != 0;
        for v in &mut self.world.vaults {
            v.open = if opened { 1.0 } else { 0.0 };
            v.hold = [0.0; 2];
        }
    }

    pub fn vault_is_open(&self) -> bool {
        self.vaults_open & (1u32 << self.region.min(31)) != 0
    }

    /// Everyone who can stand on a plate: the players and the followers.
    fn bodies(&self) -> Vec<Vec3> {
        let mut v = self.human_positions();
        v.extend(self.party.iter().filter(|c| c.human.is_none() && c.kind != Kind::Hollow).map(|c| c.pos));
        v
    }

    pub(super) fn update_vaults(&mut self, dt: f32) {
        if self.phase != Phase::Play {
            return;
        }
        let bit = 1u32 << self.region.min(31);
        let bodies = self.bodies();
        let mut opened_now = false;
        let opened = self.vaults_open & bit != 0;
        for v in &mut self.world.vaults {
            if opened {
                v.open = (v.open + dt * 0.5).min(1.0);
                continue;
            }
            for k in 0..2 {
                let on = bodies.iter().any(|b| Vec2::new(b.x - v.plates[k].x, b.z - v.plates[k].z).length() < v.radius && (b.y - v.plates[k].y).abs() < 2.5);
                v.hold[k] = if on { PLATE_HOLD } else { (v.hold[k] - dt).max(0.0) };
            }
            if v.hold[0] > 0.0 && v.hold[1] > 0.0 {
                opened_now = true;
            }
        }
        if opened_now {
            self.vaults_open |= bit;
            self.events.push(Event::VaultOpened);
            self.say("", "Both plates hold. Somewhere in the stone, a seal gives way.", 5.0);
        }
    }
}
