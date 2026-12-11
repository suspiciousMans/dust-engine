//! The writing. Everything lives in `story/story.ron`; this is its shape.

use std::path::Path;

use dust_engine::dialogue::Story;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    /// A puzzle id or a scene id: the note is in the journal once that is solved or seen.
    pub id: String,
    pub title: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Chapter {
    pub title: String,
    pub line: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Content {
    pub title: String,
    pub tagline: String,
    pub intro: Vec<String>,
    pub chapters: Vec<Chapter>,
    pub notes: Vec<Note>,
    pub credits: Vec<String>,
    pub story: Story,
}

pub const EMBEDDED: &str = include_str!("../story/story.ron");

impl Content {
    pub fn parse(src: &str) -> anyhow::Result<Self> {
        Ok(ron::from_str(src)?)
    }

    /// The story next to the executable if present (so it can be edited), else the one built in.
    pub fn load(root: &Path) -> Self {
        let path = root.join("story").join("story.ron");
        if let Ok(src) = std::fs::read_to_string(&path) {
            match Self::parse(&src) {
                Ok(c) => return c,
                Err(e) => log::warn!("{}: {e}; using the built-in story", path.display()),
            }
        }
        Self::parse(EMBEDDED).expect("the built-in story parses")
    }

    pub fn chapter(&self, i: usize) -> Chapter {
        self.chapters.get(i).cloned().unwrap_or_default()
    }
}
