//! Three save slots through the engine's `SaveSlots`; slot 0 remembers the endings you have seen.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use dust_engine::dialogue::Flags;
use dust_engine::save::{SaveSlots, SlotError, SlotInfo};
use serde::{Deserialize, Serialize};

pub const SLOTS: u32 = 3;
const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Save {
    /// Street being played (0 = Cobbler's Row).
    pub level: usize,
    /// Streets finished.
    pub done: BTreeSet<usize>,
    /// Lamps burning, by street.
    pub lit: BTreeMap<usize, Vec<usize>>,
    /// Last lit lamp on the street you are on (where you wake).
    pub at: BTreeMap<usize, usize>,
    /// Kept evenings, "street:index".
    pub evenings: BTreeSet<String>,
    pub oils: BTreeSet<String>,
    pub abilities: Vec<String>,
    pub flags: Flags,
    pub seen: Vec<String>,
    pub notes_read: BTreeSet<String>,
    pub hints: BTreeSet<String>,
    pub gutters: u32,
    pub play_secs: f32,
    /// Tutorial hints on.
    pub hints_on: bool,
    pub slow: bool,
}

impl Default for Save {
    fn default() -> Self {
        Self {
            level: 0,
            done: BTreeSet::new(),
            lit: BTreeMap::new(),
            at: BTreeMap::new(),
            evenings: BTreeSet::new(),
            oils: BTreeSet::new(),
            abilities: Vec::new(),
            flags: Flags::default(),
            seen: Vec::new(),
            notes_read: BTreeSet::new(),
            hints: BTreeSet::new(),
            gutters: 0,
            play_secs: 0.0,
            hints_on: true,
            slow: false,
        }
    }
}

impl Save {
    pub fn has_seen(&self, id: &str) -> bool {
        self.seen.iter().any(|s| s == id)
    }

    pub fn lamps_lit_total(&self) -> usize {
        self.lit.values().map(|v| v.len()).sum()
    }

    pub fn evening_key(level: usize, idx: usize) -> String {
        format!("{level}:{idx}")
    }

    pub fn has_evening(&self, level: usize, idx: usize) -> bool {
        self.evenings.contains(&Self::evening_key(level, idx))
    }

    /// Day of the night: 0 at dusk, 1 at first light.
    pub fn dawn(&self, level_progress: f32) -> f32 {
        let streets = (self.done.len() as f32 + level_progress.clamp(0.0, 1.0)) / 7.0;
        (streets * 0.82 + (self.play_secs / 2700.0).min(1.0) * 0.18).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Meta {
    endings_seen: BTreeSet<String>,
}

pub struct Store {
    slots: SaveSlots,
}

fn migrate(_from: u32, v: ron::Value) -> Result<ron::Value, String> {
    Ok(v)
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { slots: SaveSlots::new(dir, VERSION) }
    }

    pub fn load(&self, slot: u32) -> Option<Save> {
        match self.slots.load::<Save, _>(slot, migrate) {
            Ok(e) => Some(e.data),
            Err(SlotError::Empty(_)) => None,
            Err(e) => {
                log::error!("slot {slot}: {e}; ignoring it");
                None
            }
        }
    }

    pub fn save(&self, slot: u32, save: &Save) {
        if let Err(e) = self.slots.save(slot, &label(save), save) {
            log::warn!("could not write slot {slot}: {e}");
        }
    }

    pub fn delete(&self, slot: u32) {
        let _ = self.slots.delete(slot);
    }

    pub fn infos(&self) -> Vec<SlotInfo> {
        self.slots.list().into_iter().filter(|i| (1..=SLOTS).contains(&i.slot)).collect()
    }

    pub fn endings(&self) -> BTreeSet<String> {
        match self.slots.load::<Meta, _>(0, migrate) {
            Ok(e) => e.data.endings_seen,
            Err(_) => BTreeSet::new(),
        }
    }

    pub fn add_ending(&self, key: &str) {
        let mut m = Meta { endings_seen: self.endings() };
        m.endings_seen.insert(key.to_string());
        let _ = self.slots.save(0, "endings", &m);
    }

    pub fn latest(&self) -> Option<u32> {
        self.infos().into_iter().max_by_key(|i| i.saved_at_unix).map(|i| i.slot)
    }
}

pub const STREETS: [&str; 7] = ["COBBLER'S ROW", "THE WASH STEPS", "THE GASWORKS", "CANAL LOCKS", "THE CLOCK SPINE", "THE GLASSHOUSE", "LANTERN HILL"];

pub fn label(s: &Save) -> String {
    format!("{} - {} LAMPS - {} EVENINGS", STREETS[s.level.min(6)], s.lamps_lit_total(), s.evenings.len())
}

/// Where the saves live: `$NIGHTWICK_SAVE` (a folder), else the platform's data folder.
pub fn default_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("NIGHTWICK_SAVE") {
        return PathBuf::from(p);
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_DATA_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("nightwick")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_are_independent_and_endings_are_shared() {
        let dir = std::env::temp_dir().join(format!("nightwick_slots_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let st = Store::new(&dir);
        assert!(st.load(1).is_none() && st.latest().is_none());
        let mut a = Save { level: 2, ..Default::default() };
        a.lit.insert(0, vec![0, 1, 2]);
        a.evenings.insert(Save::evening_key(0, 1));
        let b = Save { level: 5, ..Default::default() };
        st.save(1, &a);
        st.save(3, &b);
        assert_eq!(st.load(1), Some(a));
        assert_eq!(st.load(3).unwrap().level, 5);
        assert_eq!(st.infos().len(), 2);
        st.add_ending("dawn");
        st.add_ending("warden");
        assert_eq!(st.endings().len(), 2);
        assert_eq!(st.infos().len(), 2, "the meta slot is not a playthrough");
        st.delete(1);
        assert!(st.load(1).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn dawn_runs_from_dusk_to_first_light() {
        let mut s = Save::default();
        assert!(s.dawn(0.0) < 0.01);
        s.done = (0..7).collect();
        assert!(s.dawn(0.0) > 0.8);
    }
}
