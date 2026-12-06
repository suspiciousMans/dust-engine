use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// A single gameplay checkpoint — enough to drop the player back where they
/// were, plus a small amount of world-state delta (health, which named
/// entities were removed, and a game-defined scalar bag) so a checkpoint
/// doesn't feel like a full level reset. A full per-object/script state
/// snapshot (inventory, arbitrary world flags, ...) is still out of scope
/// for this pass; add it once a concrete game actually needs it rather than
/// guessing at the shape now.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaveData {
    pub level_name: String,
    pub player_position: [f32; 3],
    pub player_yaw: f32,
    pub player_pitch: f32,
    pub saved_at_elapsed: f32,
    /// (current, max) health, if the player had a `Health` component when
    /// saved. `#[serde(default)]` so saves from before this field existed
    /// still load (as `None`/full health).
    #[serde(default)]
    pub player_health: Option<(f32, f32)>,
    /// Names of level entities (objects/characters) that were despawned
    /// since the level loaded — replayed by re-despawning the matching
    /// freshly-spawned entity after `apply_level` on load. `#[serde(default)]`
    /// so saves from before this field existed still load (as empty/nothing
    /// despawned).
    #[serde(default)]
    pub despawned_names: Vec<String>,
    /// A small game-defined scalar bag for whatever bit of state a specific
    /// game needs to restore that doesn't fit the fields above (e.g. which
    /// mushroom is currently active). The engine stays generic — it never
    /// reads or writes keys itself. `#[serde(default)]` so saves from before
    /// this field existed still load (as empty).
    #[serde(default)]
    pub extra: HashMap<String, f32>,
}

pub fn load_from_file(path: &Path) -> anyhow::Result<SaveData> {
    let text = std::fs::read_to_string(path)?;
    Ok(ron::from_str(&text)?)
}

pub fn save_to_file(data: &SaveData, path: &Path) -> anyhow::Result<()> {
    let text = ron::ser::to_string_pretty(data, ron::ser::PrettyConfig::default())?;
    std::fs::write(path, text)?;
    Ok(())
}

// ------------------------------------------------------------ save slots

/// Versioned, slot-based persistence for any serializable game state.
///
/// Each slot is one RON file `<dir>/slot_<n>.ron` holding an [`Envelope`]
/// (format version, save time, a short label for menus, and the payload).
/// Writes go to a temp file first and are renamed into place, so a crash
/// mid-save never destroys the previous save. Older versions are upgraded by
/// a game-supplied migration function when loaded.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Envelope<T> {
    pub version: u32,
    /// Seconds since the Unix epoch when written (0 if the clock was unavailable).
    pub saved_at_unix: u64,
    /// Short text for slot-picker menus ("Ch. 2 - Lantern Hill").
    pub label: String,
    pub data: T,
}

/// Menu-facing summary of one slot; cheap to read, payload not required.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotInfo {
    pub slot: u32,
    pub version: u32,
    pub saved_at_unix: u64,
    pub label: String,
}

#[derive(Debug, thiserror::Error)]
pub enum SlotError {
    #[error("slot {0} is empty")]
    Empty(u32),
    #[error("slot {slot} was written by a newer version ({found} > {supported})")]
    TooNew { slot: u32, found: u32, supported: u32 },
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("format: {0}")]
    Format(String),
}

/// A directory of numbered save slots for payload type `T`.
pub struct SaveSlots {
    dir: std::path::PathBuf,
    /// Current format version written by `save`.
    pub version: u32,
}

impl SaveSlots {
    pub fn new(dir: impl Into<std::path::PathBuf>, version: u32) -> Self {
        Self { dir: dir.into(), version }
    }

    fn path(&self, slot: u32) -> std::path::PathBuf {
        self.dir.join(format!("slot_{slot}.ron"))
    }

    pub fn exists(&self, slot: u32) -> bool {
        self.path(slot).is_file()
    }

    /// Writes `data` to `slot` atomically (temp file + rename).
    pub fn save<T: Serialize>(&self, slot: u32, label: &str, data: &T) -> Result<(), SlotError> {
        std::fs::create_dir_all(&self.dir)?;
        let env = Envelope {
            version: self.version,
            saved_at_unix: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            label: label.to_string(),
            data,
        };
        let text = ron::ser::to_string_pretty(&env, ron::ser::PrettyConfig::default())
            .map_err(|e| SlotError::Format(e.to_string()))?;
        let tmp = self.dir.join(format!("slot_{slot}.ron.tmp"));
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, self.path(slot))?;
        Ok(())
    }

    /// Loads `slot`. Payloads older than `self.version` are first parsed as a
    /// generic RON value and passed to `migrate(from_version, value)`, which
    /// must return a value of the current shape.
    pub fn load<T, F>(&self, slot: u32, migrate: F) -> Result<Envelope<T>, SlotError>
    where
        T: serde::de::DeserializeOwned,
        F: Fn(u32, ron::Value) -> Result<ron::Value, String>,
    {
        let text = match std::fs::read_to_string(self.path(slot)) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(SlotError::Empty(slot)),
            Err(e) => return Err(e.into()),
        };
        let raw: Envelope<ron::Value> =
            ron::from_str(&text).map_err(|e| SlotError::Format(e.to_string()))?;
        if raw.version > self.version {
            return Err(SlotError::TooNew { slot, found: raw.version, supported: self.version });
        }
        let value = if raw.version < self.version {
            migrate(raw.version, raw.data).map_err(SlotError::Format)?
        } else {
            raw.data
        };
        let data = value.into_rust::<T>().map_err(|e| SlotError::Format(e.to_string()))?;
        Ok(Envelope { version: self.version, saved_at_unix: raw.saved_at_unix, label: raw.label, data })
    }

    pub fn delete(&self, slot: u32) -> Result<(), SlotError> {
        match std::fs::remove_file(self.path(slot)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    /// Summaries of all readable slots, sorted by slot number. Unreadable or
    /// corrupt files are skipped.
    pub fn list(&self) -> Vec<SlotInfo> {
        let mut out = Vec::new();
        let Ok(rd) = std::fs::read_dir(&self.dir) else { return out };
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some(n) = name.strip_prefix("slot_").and_then(|s| s.strip_suffix(".ron")) else { continue };
            let Ok(slot) = n.parse::<u32>() else { continue };
            let Ok(text) = std::fs::read_to_string(entry.path()) else { continue };
            if let Ok(env) = ron::from_str::<Envelope<ron::Value>>(&text) {
                out.push(SlotInfo { slot, version: env.version, saved_at_unix: env.saved_at_unix, label: env.label });
            }
        }
        out.sort_by_key(|i| i.slot);
        out
    }
}

#[cfg(test)]
mod slot_tests {
    use super::*;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Game {
        hp: i32,
        #[serde(default)]
        coins: u32,
    }

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("dust_slots_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn no_migrate(_: u32, v: ron::Value) -> Result<ron::Value, String> {
        Ok(v)
    }

    #[test]
    fn save_load_list_delete() {
        let d = dir("basic");
        let s = SaveSlots::new(&d, 1);
        assert!(matches!(s.load::<Game, _>(1, no_migrate), Err(SlotError::Empty(1))));
        s.save(2, "Two", &Game { hp: 7, coins: 3 }).unwrap();
        s.save(1, "One", &Game { hp: 1, coins: 0 }).unwrap();
        assert!(s.exists(1) && s.exists(2));
        let got = s.load::<Game, _>(2, no_migrate).unwrap();
        assert_eq!(got.data, Game { hp: 7, coins: 3 });
        assert_eq!(got.label, "Two");
        let l: Vec<_> = s.list().into_iter().map(|i| (i.slot, i.label)).collect();
        assert_eq!(l, vec![(1, "One".to_string()), (2, "Two".to_string())]);
        s.delete(1).unwrap();
        s.delete(1).unwrap();
        assert_eq!(s.list().len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn newer_saves_are_refused_and_older_are_migrated() {
        let d = dir("ver");
        SaveSlots::new(&d, 3).save(1, "x", &Game { hp: 5, coins: 0 }).unwrap();
        let old = SaveSlots::new(&d, 2);
        assert!(matches!(old.load::<Game, _>(1, no_migrate), Err(SlotError::TooNew { found: 3, supported: 2, .. })));

        // A v1 save with the old field name `health` is upgraded by the game.
        std::fs::write(
            d.join("slot_9.ron"),
            "(version:1,saved_at_unix:0,label:\"old\",data:(health:4))",
        )
        .unwrap();
        let cur = SaveSlots::new(&d, 3);
        let got = cur
            .load::<Game, _>(9, |from, v| {
                assert_eq!(from, 1);
                let text = ron::to_string(&v).map_err(|e| e.to_string())?.replace("health", "hp");
                ron::from_str::<ron::Value>(&text).map_err(|e| e.to_string())
            })
            .unwrap();
        assert_eq!(got.data, Game { hp: 4, coins: 0 });
        assert_eq!(got.version, 3);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn corrupt_slot_is_skipped_in_list_and_errors_on_load() {
        let d = dir("bad");
        let s = SaveSlots::new(&d, 1);
        s.save(1, "ok", &Game { hp: 1, coins: 1 }).unwrap();
        std::fs::write(d.join("slot_2.ron"), "not ron {{").unwrap();
        assert_eq!(s.list().len(), 1);
        assert!(matches!(s.load::<Game, _>(2, no_migrate), Err(SlotError::Format(_))));
        let _ = std::fs::remove_dir_all(&d);
    }
}
