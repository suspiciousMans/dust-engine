//! Save slots: three numbered slots plus a dawn autosave, on the engine's versioned `SaveSlots`.

use dust_engine::save::{SaveSlots, SlotInfo};

use crate::settings::data_dir;
use crate::sim::Town;

pub const COUNT: u32 = 3;
/// The slot the dawn autosave writes to.
pub const AUTO: u32 = 9;
pub const VERSION: u32 = 1;

pub fn store() -> SaveSlots {
    SaveSlots::new(data_dir().join("slots"), VERSION)
}

pub fn migrate(_from: u32, value: ron::Value) -> Result<ron::Value, String> {
    Ok(value)
}

/// "Night IV · 31 souls · Hope 62"
pub fn label(t: &Town) -> String {
    format!("Night {} · {} souls · {} lanterns", crate::ui::roman(t.night), t.pop, t.lantern_count())
}

pub fn save(store: &SaveSlots, slot: u32, t: &Town) -> anyhow::Result<()> {
    let text = ron::to_string(t)?;
    store.save(slot, &label(t), &text).map_err(|e| anyhow::anyhow!("{e:?}"))
}

pub fn load(store: &SaveSlots, slot: u32) -> anyhow::Result<Town> {
    let env = store.load::<String, _>(slot, migrate).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let mut t: Town = ron::from_str(&env.data)?;
    t.rebuild();
    Ok(t)
}

/// The slot saved most recently (autosave included).
pub fn latest(list: &[SlotInfo]) -> Option<u32> {
    list.iter().max_by_key(|i| (i.saved_at_unix, i.slot)).map(|i| i.slot)
}

/// Where a new game goes: the first empty manual slot, else the oldest.
pub fn slot_for_new_game(list: &[SlotInfo]) -> u32 {
    (1..=COUNT).find(|s| !list.iter().any(|i| i.slot == *s)).or_else(|| list.iter().filter(|i| i.slot <= COUNT).min_by_key(|i| (i.saved_at_unix, i.slot)).map(|i| i.slot)).unwrap_or(1)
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

    #[test]
    fn save_and_load_a_town() {
        let dir = std::env::temp_dir().join(format!("blackseam_slots_{}", std::process::id()));
        let st = SaveSlots::new(&dir, VERSION);
        let mut t = Town::new();
        t.pop = 17;
        t.night = 4;
        save(&st, 2, &t).unwrap();
        let back = load(&st, 2).unwrap();
        assert_eq!(back.pop, 17);
        assert_eq!(back.night, 4);
        assert!(back.lit_tiles() > 100, "light is rebuilt on load");
        assert_eq!(st.list().len(), 1);
        assert!(st.list()[0].label.contains("Night IV"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn new_games_take_empty_slots_first() {
        let info = |slot, at| SlotInfo { slot, version: 1, label: String::new(), saved_at_unix: at };
        assert_eq!(slot_for_new_game(&[]), 1);
        assert_eq!(slot_for_new_game(&[info(1, 10)]), 2);
        assert_eq!(slot_for_new_game(&[info(1, 10), info(2, 5), info(3, 7)]), 2);
        assert_eq!(slot_for_new_game(&[info(AUTO, 99)]), 1);
    }
}
