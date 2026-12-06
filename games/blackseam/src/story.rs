//! The writing: dialogue scenes, nightly goals, the brass tags, the endings.
//! Everything lives in `story/story.ron`; this is its shape.

use std::path::Path;

use dust_engine::dialogue::Story;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NightInfo {
    pub title: String,
    /// One line shown with the night banner.
    pub line: String,
    /// (text, condition) pairs; conditions are parsed by `Town::goal_met`.
    pub goals: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TagInfo {
    pub no: String,
    pub name: String,
    pub note: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Content {
    pub title: String,
    pub tagline: String,
    pub intro: Vec<String>,
    pub guide: Vec<String>,
    pub nights: Vec<NightInfo>,
    pub tags: Vec<TagInfo>,
    /// (discovery id, journal note), e.g. ("ore", "...").
    pub finds: Vec<(String, String)>,
    /// Lines shown when the Hearth goes dark.
    pub lost: Vec<String>,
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

    pub fn night(&self, n: u32) -> &NightInfo {
        static EMPTY: NightInfo = NightInfo { title: String::new(), line: String::new(), goals: Vec::new() };
        self.nights.get((n as usize).saturating_sub(1)).unwrap_or(&EMPTY)
    }

    pub fn find(&self, id: &str) -> Option<&str> {
        self.finds.iter().find(|(k, _)| k == id).map(|(_, v)| v.as_str())
    }

    pub fn tag(&self, i: u32) -> Option<&TagInfo> {
        self.tags.get(i as usize)
    }
}
