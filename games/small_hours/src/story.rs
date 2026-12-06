//! The words: dialogue scenes (on the engine's dialogue runner), the
//! ledger entries a secret leaves behind, endings.

use std::path::Path;

use dust_engine::dialogue::Story as Dialogue;
use serde::Deserialize;

/// What a secret looks like once it is written in Dot's ledger.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct LedgerEntry {
    pub scene: String,
    pub who: String,
    pub title: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct NightCard {
    pub title: String,
    pub kicker: String,
    pub lines: Vec<String>,
    /// Shown on the dawn report.
    pub dawn: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Extras {
    pub nights: Vec<NightCard>,
    pub ledger: Vec<LedgerEntry>,
    pub title: String,
    pub tagline: String,
}

#[derive(Clone)]
pub struct Story {
    pub dlg: Dialogue,
    pub extras: Extras,
}

const SCENES: &str = include_str!("../story/scenes.ron");
const EXTRAS: &str = include_str!("../story/extras.ron");

impl Story {
    pub fn load(_root: &Path) -> Self {
        // The story ships inside the executable; a story/ folder beside it overrides, for editing.
        let scenes = std::fs::read_to_string(_root.join("story/scenes.ron")).unwrap_or_else(|_| SCENES.to_string());
        let extras = std::fs::read_to_string(_root.join("story/extras.ron")).unwrap_or_else(|_| EXTRAS.to_string());
        Self::parse(&scenes, &extras).unwrap_or_else(|e| panic!("story: {e}"))
    }

    pub fn builtin() -> Self {
        Self::parse(SCENES, EXTRAS).unwrap_or_else(|e| panic!("story: {e}"))
    }

    pub fn parse(scenes: &str, extras: &str) -> anyhow::Result<Self> {
        Ok(Self { dlg: Dialogue::from_ron(scenes)?, extras: ron::from_str(extras)? })
    }

    pub fn scene_index(&self, id: &str) -> Option<usize> {
        self.dlg.scenes.iter().position(|s| s.id == id)
    }

    pub fn ledger_for(&self, scene: &str) -> Option<&LedgerEntry> {
        self.extras.ledger.iter().find(|l| l.scene == scene)
    }
}
