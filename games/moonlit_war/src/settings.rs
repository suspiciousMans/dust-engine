use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub sensitivity: f32,
    pub invert_y: bool,
    pub bloom: bool,
    /// 0 coarse, 1 standard, 2 fine, 3 native.
    pub pixel: u8,
    pub volume: f32,
    pub fov: f32,
    /// The siege at the fire from the second night on.
    pub long_night: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { sensitivity: 1.0, invert_y: false, bloom: true, pixel: 1, volume: 0.8, fov: 58.0, long_night: true }
    }
}

pub const PIXEL_NAMES: [&str; 4] = ["COARSE", "STANDARD", "FINE", "NATIVE"];
pub const PIXEL_SCALES: [f32; 4] = [0.28, 0.375, 0.5, 1.0];

impl Settings {
    pub fn res_scale(&self) -> f32 {
        PIXEL_SCALES[(self.pixel as usize).min(3)]
    }

    pub fn clamp(&mut self) {
        self.sensitivity = self.sensitivity.clamp(0.3, 2.5);
        self.volume = self.volume.clamp(0.0, 1.0);
        self.fov = self.fov.clamp(46.0, 80.0);
        self.pixel = self.pixel.min(3);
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

/// Where settings and saves live: `$MOONLIT_HOME`, else `./moonlit_saves`.
pub fn data_dir() -> PathBuf {
    std::env::var_os("MOONLIT_HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("moonlit_saves"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_clamp() {
        let dir = std::env::temp_dir().join(format!("moonlit_settings_{}", std::process::id()));
        let path = dir.join("settings.ron");
        let s = Settings { sensitivity: 9.0, pixel: 9, volume: -1.0, fov: 200.0, ..Default::default() };
        s.save(&path).unwrap();
        let back = Settings::load(&path);
        assert_eq!(back.sensitivity, 2.5);
        assert_eq!(back.pixel, 3);
        assert_eq!(back.volume, 0.0);
        assert_eq!(back.fov, 80.0);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_or_corrupt_file_gives_defaults() {
        assert_eq!(Settings::load(Path::new("/nonexistent/x.ron")), Settings::default());
        let p = std::env::temp_dir().join(format!("moonlit_bad_{}.ron", std::process::id()));
        std::fs::write(&p, "((((not ron").unwrap();
        assert_eq!(Settings::load(&p), Settings::default());
        std::fs::remove_file(&p).ok();
    }
}
