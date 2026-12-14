//! Save slots: three numbered slots plus an autosave written after every filled order,
//! on the engine's versioned `SaveSlots`.

use dust_engine::save::{SaveSlots, SlotInfo};

use crate::game::Profile;
use crate::settings::data_dir;

pub const COUNT: u32 = 3;
pub const AUTO: u32 = 9;
pub const VERSION: u32 = 1;

pub fn store() -> SaveSlots {
    SaveSlots::new(data_dir().join("slots"), VERSION)
}

pub fn migrate(_from: u32, value: ron::Value) -> Result<ron::Value, String> {
    Ok(value)
}

pub fn label(p: &Profile, total: usize) -> String {
    format!("{} of {} tasks", p.done.values().filter(|r| r.stars > 0).count(), total)
}

pub fn save(store: &SaveSlots, slot: u32, p: &Profile, total: usize) -> anyhow::Result<()> {
    let text = ron::to_string(p)?;
    store.save(slot, &label(p, total), &text).map_err(|e| anyhow::anyhow!("{e:?}"))
}

pub fn load(store: &SaveSlots, slot: u32) -> anyhow::Result<Profile> {
    let env = store.load::<String, _>(slot, migrate).map_err(|e| anyhow::anyhow!("{e:?}"))?;
    Ok(ron::from_str(&env.data)?)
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
    fn save_and_load_a_profile() {
        let dir = std::env::temp_dir().join(format!("tally_slots_{}", std::process::id()));
        let st = SaveSlots::new(&dir, VERSION);
        let mut p = Profile::default();
        p.flags.set("trust", 3);
        p.seen.push("intro".into());
        save(&st, 2, &p, 20).unwrap();
        let back = load(&st, 2).unwrap();
        assert_eq!(back.flags.get("trust"), 3);
        assert_eq!(back.seen, vec!["intro".to_string()]);
        assert!(st.list()[0].label.contains("of 20"));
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
