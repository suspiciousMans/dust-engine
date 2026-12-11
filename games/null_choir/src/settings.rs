use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub volume: f32,
    pub music: f32,
    pub bloom: bool,
    /// Ticks per second of the run animation: 0 slow .. 3 fast.
    pub speed: u8,
    pub grid: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { volume: 0.8, music: 0.6, bloom: true, speed: 1, grid: true }
    }
}

impl Settings {
    pub fn clamp(&mut self) {
        self.volume = self.volume.clamp(0.0, 1.0);
        self.music = self.music.clamp(0.0, 1.0);
        self.speed = self.speed.min(3);
    }

    pub fn ticks_per_sec(&self) -> f32 {
        [20.0, 40.0, 90.0, 220.0][self.speed.min(3) as usize]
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

/// Where settings and saves live: `$NULL_CHOIR_HOME`, else `./null_choir_saves`.
pub fn data_dir() -> PathBuf {
    std::env::var_os("NULL_CHOIR_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("null_choir_saves"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_clamp() {
        let dir = std::env::temp_dir().join(format!("nc_settings_{}", std::process::id()));
        let path = dir.join("settings.ron");
        let s = Settings { volume: 9.0, music: -1.0, speed: 9, ..Default::default() };
        s.save(&path).unwrap();
        let back = Settings::load(&path);
        assert_eq!((back.volume, back.music, back.speed), (1.0, 0.0, 3));
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(Settings::load(Path::new("/nonexistent/x.ron")), Settings::default());
    }
}
