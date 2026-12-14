//! The writing. Everything lives in `story/story.ron`; this is its shape.

use std::path::Path;

use dust_engine::dialogue::Story;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    /// A scene id or a task id: the note is in the journal once that is seen or passed.
    pub id: String,
    pub title: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Page {
    pub head: String,
    pub text: String,
    /// What to draw under the text: none, tagtable, cards:AS,7H, chart:hard|soft|pair, ramp, devs, tray, systems, bacc.
    pub demo: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lesson {
    pub room: usize,
    pub pages: Vec<Page>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Content {
    pub title: String,
    pub tagline: String,
    pub notes: Vec<Note>,
    pub lessons: Vec<Lesson>,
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

    pub fn lesson(&self, room: usize) -> Option<&Lesson> {
        self.lessons.iter().find(|l| l.room == room)
    }
}
