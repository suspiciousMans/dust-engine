//! Story data loaded from `story/story.ron`.
//!
//! >>> THIS IS WHERE THE STORY GOES. <<<
//! Every string in `story/story.ron` is a clearly marked PLACEHOLDER. Edit
//! the RON file (no recompilation needed) to write the dialogue, echoes and
//! night-by-night changes. Missing fields fall back to the placeholders below.

use serde::Deserialize;
use std::path::Path;

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Echo {
    pub id: String,
    pub title: String,
    /// Shown one after another while the ghost scene replays.
    pub lines: Vec<String>,
}

impl Default for Echo {
    fn default() -> Self {
        Self {
            id: "riverblade_01".into(),
            title: "[STORY HOOK] Echo title".into(),
            lines: vec!["[STORY HOOK] What the ghosts say or what Wren sketches.".into()],
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Companion {
    pub id: String,
    pub name: String,
    /// Lines spoken at camp, one per night (wraps around).
    pub camp_lines: Vec<String>,
    /// Lines they murmur when an echo ends.
    pub echo_reactions: Vec<String>,
}

impl Default for Companion {
    fn default() -> Self {
        Self {
            id: "wizard".into(),
            name: "[STORY HOOK] Companion".into(),
            camp_lines: vec!["[STORY HOOK] Camp line.".into()],
            echo_reactions: vec!["[STORY HOOK] Reaction to an echo.".into()],
        }
    }
}

/// A spoken line: (speaker, text).
pub type Spoken = (String, String);

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(default)]
pub struct Choice {
    pub text: String,
    /// Flags to raise: (name, amount added).
    pub set: Vec<(String, i32)>,
    pub reply: Vec<Spoken>,
}

/// A conversation. `when` is "camp" (after a rest), "arrive" (on entering a region)
/// or "final" (the choice that ends the game). Each scene plays once.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Scene {
    pub id: String,
    pub when: String,
    /// Plays from this night on (0 = any).
    pub night: u32,
    /// Needs at least this many echoes heard in total.
    pub echoes: u32,
    /// Only in this region (-1 = anywhere; arrive scenes name the region entered).
    pub region: i32,
    /// Flags that must be at least this value: (name, minimum).
    pub requires: Vec<(String, i32)>,
    pub lines: Vec<Spoken>,
    pub choices: Vec<Choice>,
}

impl Default for Scene {
    fn default() -> Self {
        Self { id: String::new(), when: String::new(), night: 0, echoes: 0, region: -1, requires: Vec::new(), lines: Vec::new(), choices: Vec::new() }
    }
}

#[derive(Clone, Debug, Deserialize, Default)]
#[serde(default)]
pub struct Ending {
    pub id: String,
    pub title: String,
    pub requires: Vec<(String, i32)>,
    pub lines: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Story {
    pub title: String,
    pub tagline: String,
    /// Shown over the opening camera shot.
    pub intro_lines: Vec<String>,
    pub companions: Vec<Companion>,
    pub echoes: Vec<Echo>,
    /// One per night, shown while the camp sleeps (the Dream).
    pub dreams: Vec<String>,
    /// What the stranger at camp "says" (only the player sees them).
    pub stranger_lines: Vec<String>,
    /// What the Wizard says when the lantern path is lit.
    pub path_line: String,
    /// One line per region, said when that region's ability is used.
    pub ability_lines: Vec<String>,
    /// One short objective per stage (journal line at the top of the screen).
    pub objectives: Vec<String>,
    /// Shown on the closing card of the demo.
    pub ending_lines: Vec<String>,
    pub scenes: Vec<Scene>,
    pub endings: Vec<Ending>,
    /// The scenes and endings again in the engine's dialogue format (built on load).
    #[serde(skip)]
    pub dlg: dust_engine::dialogue::Story,
}

impl Default for Story {
    fn default() -> Self {
        Self {
            title: "MOONLIT WAR".into(),
            tagline: "[STORY HOOK] one line that sells the dream".into(),
            intro_lines: vec!["[STORY HOOK] Opening narration.".into()],
            companions: vec![Companion::default()],
            echoes: vec![Echo::default()],
            dreams: vec!["[STORY HOOK] The Dream, night one.".into()],
            stranger_lines: vec!["[STORY HOOK] ...".into()],
            path_line: "[STORY HOOK] The Wizard lifts the lantern; a path of light answers.".into(),
            ability_lines: Vec::new(),
            objectives: vec![
                "[STORY HOOK] objective 1: walk toward the sword".into(),
                "[STORY HOOK] objective 2: cross the blade".into(),
                "[STORY HOOK] objective 3: reach the broken tip".into(),
                "[STORY HOOK] objective 4: return to the fire".into(),
                "".into(),
            ],
            ending_lines: vec!["[STORY HOOK] closing line".into()],
            scenes: Vec::new(),
            endings: Vec::new(),
            dlg: Default::default(),
        }
    }
}

impl Story {
    pub fn load(root: &Path) -> Self {
        let path = root.join("story/story.ron");
        match std::fs::read_to_string(&path) {
            Ok(text) => match ron::from_str::<Story>(&text) {
                Ok(mut s) => {
                    s.dlg = s.engine_story();
                    s
                }
                Err(e) => {
                    log::error!("{}: {e}", path.display());
                    Story::default()
                }
            },
            Err(_) => {
                log::warn!("no {}; using built-in placeholders", path.display());
                Story::default()
            }
        }
    }

    /// The same scenes and endings in the engine's dialogue format (same indices), so
    /// the engine's `Runner` can play them.
    fn engine_story(&self) -> dust_engine::dialogue::Story {
        use dust_engine::dialogue as d;
        d::Story {
            scenes: self
                .scenes
                .iter()
                .map(|sc| d::Scene {
                    id: sc.id.clone(),
                    when: sc.when.clone(),
                    requires: sc.requires.clone(),
                    lines: sc.lines.clone(),
                    choices: sc.choices.iter().map(|c| d::Choice { text: c.text.clone(), set: c.set.clone(), reply: c.reply.clone() }).collect(),
                })
                .collect(),
            endings: self.endings.iter().map(|e| d::Ending { id: e.id.clone(), title: e.title.clone(), requires: e.requires.clone(), lines: e.lines.clone() }).collect(),
        }
    }

    /// What a companion says when their ability opens the way in `region`.
    pub fn ability_line(&self, region: usize) -> String {
        self.ability_lines.get(region).cloned().unwrap_or_else(|| self.path_line.clone())
    }

    pub fn companion_line(&self, idx: usize, night: u32) -> Option<(&str, &str)> {
        let c = self.companions.get(idx % self.companions.len().max(1))?;
        let l = c.camp_lines.get(night as usize % c.camp_lines.len().max(1))?;
        Some((c.name.as_str(), l.as_str()))
    }
}
