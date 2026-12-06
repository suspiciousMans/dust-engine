//! Save slots: three numbered slots on the engine's versioned `SaveSlots`.
//! The payload is the game's `SaveData`; the label says where the party was.

use dust_engine::save::{SaveData, SaveSlots, SlotError, SlotInfo};

use crate::settings::data_dir;
use crate::sim::Sim;

pub const COUNT: u32 = 3;
/// Bump when `SaveData` changes shape in a way old files can't deserialize into, and
/// teach `migrate` the step.
pub const VERSION: u32 = 1;

pub fn store() -> SaveSlots {
    SaveSlots::new(data_dir().join("slots"), VERSION)
}

/// Upgrades an older payload to the current shape. Version 1 is the first slot format
/// (the single-file save from before slots was imported as-is), so there is nothing to do yet.
pub fn migrate(_from: u32, value: ron::Value) -> Result<ron::Value, String> {
    Ok(value)
}

/// "Night III · Shield Lake · 7 echoes"
pub fn label(sim: &Sim) -> String {
    let n = sim.night + 1;
    let mut s = format!("Night {} · {} · {} echoes", crate::ui::roman(n), sim.region_info().name, sim.total_found());
    if sim.players() > 1 {
        s.push_str(&format!(" · {} players", sim.players()));
    }
    s
}

/// The slot saved most recently.
pub fn latest(list: &[SlotInfo]) -> Option<u32> {
    list.iter().max_by_key(|i| (i.saved_at_unix, i.slot)).map(|i| i.slot)
}

/// Where a new game goes: the first empty slot, else the oldest one.
pub fn slot_for_new_game(list: &[SlotInfo]) -> u32 {
    (1..=COUNT).find(|s| !list.iter().any(|i| i.slot == *s)).or_else(|| list.iter().min_by_key(|i| (i.saved_at_unix, i.slot)).map(|i| i.slot)).unwrap_or(1)
}

/// "3 min ago", "2 h ago", "yesterday"...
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

/// Brings the pre-slots `save.ron` into slot 1 once, if there are no slots yet.
pub fn import_legacy(store: &SaveSlots) {
    let legacy = data_dir().join("save.ron");
    if !legacy.is_file() || !store.list().is_empty() {
        return;
    }
    match dust_engine::save::load_from_file(&legacy) {
        Ok(data) => match store.save(1, "Earlier save", &data) {
            Ok(()) => {
                let _ = std::fs::rename(&legacy, data_dir().join("save.ron.imported"));
            }
            Err(e) => log::warn!("could not import the old save: {e}"),
        },
        Err(e) => log::warn!("old save unreadable: {e}"),
    }
}

pub fn load(store: &SaveSlots, slot: u32) -> Result<SaveData, SlotError> {
    store.load::<SaveData, _>(slot, migrate).map(|e| e.data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(slot: u32, at: u64) -> SlotInfo {
        SlotInfo { slot, version: VERSION, saved_at_unix: at, label: String::new() }
    }

    #[test]
    fn a_new_game_takes_the_first_empty_slot_then_the_oldest() {
        assert_eq!(slot_for_new_game(&[]), 1);
        assert_eq!(slot_for_new_game(&[info(1, 10), info(3, 5)]), 2);
        assert_eq!(slot_for_new_game(&[info(1, 30), info(2, 10), info(3, 20)]), 2);
    }

    #[test]
    fn continue_picks_the_newest_slot() {
        assert_eq!(latest(&[]), None);
        assert_eq!(latest(&[info(1, 30), info(2, 50), info(3, 20)]), Some(2));
    }

    #[test]
    fn a_save_round_trips_through_a_slot() {
        let dir = std::env::temp_dir().join(format!("moonlit_slots_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = SaveSlots::new(&dir, VERSION);
        let mut sim = crate::sim::Sim::new(crate::story::Story::default());
        sim.night = 3;
        sim.songs_done = 0b101;
        sim.flags.add("trust", 2);
        store.save(2, &label(&sim), &sim.to_save()).unwrap();
        let data = load(&store, 2).unwrap();
        let mut t = crate::sim::Sim::new(crate::story::Story::default());
        t.apply_save(&data);
        assert_eq!((t.night, t.songs_done, t.flags.get("trust")), (3, 0b101, 2));
        assert_eq!(store.list().len(), 1);
        store.delete(2).unwrap();
        assert!(store.list().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
