use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub sensitivity: f32,
    pub invert_y: bool,
    pub bloom: bool,
    pub volume: f32,
    pub fov: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { sensitivity: 1.0, invert_y: false, bloom: true, volume: 0.8, fov: 70.0 }
    }
}

impl Settings {
    pub fn clamp(&mut self) {
        self.sensitivity = self.sensitivity.clamp(0.3, 2.5);
        self.volume = self.volume.clamp(0.0, 1.0);
        self.fov = self.fov.clamp(55.0, 95.0);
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

/// Where settings and saves live: `$LONGWAVE_HOME`, else `./longwave_saves`.
pub fn data_dir() -> PathBuf {
    std::env::var_os("LONGWAVE_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("longwave_saves"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_clamp() {
        let dir = std::env::temp_dir().join(format!("lw_settings_{}", std::process::id()));
        let path = dir.join("settings.ron");
        let s = Settings { sensitivity: 9.0, volume: -1.0, fov: 200.0, ..Default::default() };
        s.save(&path).unwrap();
        let back = Settings::load(&path);
        assert_eq!((back.sensitivity, back.volume, back.fov), (2.5, 0.0, 95.0));
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(Settings::load(Path::new("/nonexistent/x.ron")), Settings::default());
    }
}
