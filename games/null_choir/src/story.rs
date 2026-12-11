//! The writing. Scenes, notebook pages, roster and endings live in
//! `story/story.ron` (the engine's dialogue format); this wraps it.

use dust_engine::dialogue;

pub struct Story {
    pub dlg: dialogue::Story,
}

impl Story {
    pub fn load() -> anyhow::Result<Self> {
        Ok(Self { dlg: dialogue::Story::from_ron(include_str!("../story/story.ron"))? })
    }

    /// Lines of a re-readable scene (notebook page, roster entry) by trigger.
    pub fn text_of(&self, when: &str) -> Option<(String, Vec<(String, String)>)> {
        let s = self.dlg.scenes.iter().find(|s| s.when == when)?;
        let title = s.lines.first().map(|l| l.0.clone()).unwrap_or_default();
        Some((title, s.lines.clone()))
    }
}
