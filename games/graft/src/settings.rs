use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub bloom: bool,
    /// Curved glass and scanlines.
    pub crt: bool,
    pub volume: f32,
    /// Playback speed the bench starts at: 0 slow, 1 normal, 2 quick.
    pub speed: u8,
    /// Show the hint text in the log.
    pub tips: bool,
    /// Smooth arm and cell motion between cycles.
    pub tween: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { bloom: true, crt: true, volume: 0.8, speed: 1, tips: true, tween: true }
    }
}

pub const SPEED_NAMES: [&str; 3] = ["SLOW", "NORMAL", "QUICK"];

impl Settings {
    pub fn clamp(&mut self) {
        self.volume = self.volume.clamp(0.0, 1.0);
        self.speed = self.speed.min(2);
    }

    pub fn load(path: &Path) -> Self {
        let mut s: Settings = std::fs::read_to_string(path).ok().and_then(|t| ron::from_str(&t).ok()).unwrap_or_default();
        s.clamp();
        s
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())?)?;
        Ok(())
    }
}

/// Where settings and saves live: `$GRAFT_HOME`, else `./graft_saves`.
pub fn data_dir() -> PathBuf {
    std::env::var_os("GRAFT_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("graft_saves"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_clamp() {
        let dir = std::env::temp_dir().join(format!("graft_settings_{}", std::process::id()));
        let path = dir.join("settings.ron");
        let s = Settings { volume: -1.0, speed: 9, ..Default::default() };
        s.save(&path).unwrap();
        let back = Settings::load(&path);
        assert_eq!(back.volume, 0.0);
        assert_eq!(back.speed, 2);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_file_gives_defaults() {
        assert_eq!(Settings::load(Path::new("/nonexistent/x.ron")), Settings::default());
    }
}
