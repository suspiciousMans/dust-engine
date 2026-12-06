//! Save slots: three numbered slots on the engine's versioned `SaveSlots`.

use dust_engine::save::{SaveSlots, SlotInfo};

use crate::settings::data_dir;
use crate::sim::Save;

pub const COUNT: u32 = 3;
pub const VERSION: u32 = 1;

pub fn store() -> SaveSlots {
    SaveSlots::new(data_dir().join("slots"), VERSION)
}

pub fn migrate(_from: u32, value: ron::Value) -> Result<ron::Value, String> {
    Ok(value)
}

pub fn load(store: &SaveSlots, slot: u32) -> Option<Save> {
    store.load::<Save, _>(slot, migrate).ok().map(|e| e.data)
}

pub fn latest(list: &[SlotInfo]) -> Option<u32> {
    list.iter().max_by_key(|i| (i.saved_at_unix, i.slot)).map(|i| i.slot)
}

pub fn slot_for_new_game(list: &[SlotInfo]) -> u32 {
    (1..=COUNT).find(|s| !list.iter().any(|i| i.slot == *s)).or_else(|| list.iter().min_by_key(|i| (i.saved_at_unix, i.slot)).map(|i| i.slot)).unwrap_or(1)
}

pub fn ago(saved_at_unix: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let s = now.saturating_sub(saved_at_unix);
    match s {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86399 => format!("{} h ago", s / 3600),
        86400..=172799 => "yesterday".into(),
        _ => format!("{} days ago", s / 86400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(slot: u32, at: u64) -> SlotInfo {
        SlotInfo { slot, version: VERSION, saved_at_unix: at, label: String::new() }
    }

    #[test]
    fn slot_choice() {
        assert_eq!(slot_for_new_game(&[]), 1);
        assert_eq!(slot_for_new_game(&[info(1, 10), info(3, 5)]), 2);
        assert_eq!(slot_for_new_game(&[info(1, 30), info(2, 10), info(3, 20)]), 2);
        assert_eq!(latest(&[info(1, 30), info(2, 50)]), Some(2));
    }

    #[test]
    fn a_save_round_trips() {
        let dir = std::env::temp_dir().join(format!("lw_slots_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = SaveSlots::new(&dir, VERSION);
        let sim = crate::tests::new_sim();
        let mut save = sim.to_save();
        save.landing = 3;
        save.tapes = 0b101;
        store.save(2, "x", &save).unwrap();
        let back = load(&store, 2).unwrap();
        assert_eq!((back.landing, back.tapes), (3, 0b101));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
