//! Checkpoint save: written at the end of every night.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Save {
    /// Index of the night to play next (0 = first night).
    pub night: usize,
    pub credits: u32,
    pub upgrades: BTreeSet<String>,
    /// Story flags (what you said, what you found, who you trusted).
    pub flags: BTreeSet<String>,
    pub ships_home: u32,
    pub ships_lost: u32,
    /// Mail and documents from earlier nights (thread key, reply sent).
    #[serde(default)]
    pub inbox: Vec<(String, Option<usize>)>,
    /// Endings reached on any playthrough; survives a new shift.
    #[serde(default)]
    pub endings_seen: BTreeSet<String>,
    /// Times the cat has been scratched behind the ears.
    #[serde(default)]
    pub pets: u32,
    /// Slow mode: more room between ships, longer reply timers. Survives a new shift.
    #[serde(default)]
    pub slow: bool,
}

impl Save {
    /// Adds the flags that are worked out from the whole playthrough, just
    /// before the ending is chosen: `notes_all`, `lost_many`, `lost_none`.
    pub fn finalize(&mut self, story: &crate::story::Story) {
        let notes = story.note_targets();
        if !notes.is_empty()
            && notes
                .iter()
                .all(|(n, _)| self.flags.contains(&format!("note_{n}")))
        {
            self.flags.insert("notes_all".into());
        }
        if self.ships_lost >= 6 {
            self.flags.insert("lost_many".into());
        }
        if self.ships_lost == 0 {
            self.flags.insert("lost_none".into());
        }
    }

    #[allow(dead_code)]
    pub fn to_text(&self) -> String {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .expect("save serialises")
    }

    pub fn from_text(s: &str) -> Result<Self, ron::error::SpannedError> {
        ron::from_str(s)
    }

    #[allow(dead_code)]
    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // Write-then-rename so a crash never leaves half a save.
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, self.to_text())?;
        std::fs::rename(&tmp, path)
    }

    pub fn read(path: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(path).ok()?;
        match Self::from_text(&text) {
            Ok(s) => Some(s),
            Err(e) => {
                log::error!("{}: unreadable save ({e}); ignoring it", path.display());
                None
            }
        }
    }
}

/// Where the save lives: `$PHOSPHOR_SAVE`, else the platform's data folder.
pub fn default_path() -> PathBuf {
    if let Some(p) = std::env::var_os("PHOSPHOR_SAVE") {
        return PathBuf::from(p);
    }
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_DATA_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("share")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("phosphor").join("save.ron")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Save {
        let mut s = Save {
            night: 2,
            credits: 140,
            ships_home: 7,
            ships_lost: 1,
            ..Default::default()
        };
        s.upgrades.insert("lens".into());
        s.flags.insert("said_goodnight_to_dez".into());
        s
    }

    #[test]
    fn round_trips_through_text_and_disk() {
        let s = sample();
        assert_eq!(Save::from_text(&s.to_text()).unwrap(), s);
        let dir = std::env::temp_dir().join(format!("phosphor_save_{}", std::process::id()));
        let path = dir.join("nested").join("save.ron");
        s.write(&path).unwrap();
        assert_eq!(Save::read(&path), Some(s));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn corrupt_or_missing_saves_are_ignored() {
        let dir = std::env::temp_dir().join(format!("phosphor_save_bad_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bad = dir.join("save.ron");
        std::fs::write(&bad, "not a save {{{").unwrap();
        assert_eq!(Save::read(&bad), None);
        assert_eq!(Save::read(&dir.join("missing.ron")), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
