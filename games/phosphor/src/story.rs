//! Story data and the one place story events are turned into text.
//!
//! The words live in `story/story.ron` (see the STORY markers there). The
//! hooks at the bottom of this file are where James can react to what the
//! player does: add branches, flags and new lines without touching the sim.

use std::collections::HashMap;

use serde::Deserialize;

const BUILTIN: &str = include_str!("../story/story.ron");

#[derive(Clone, Debug, Deserialize)]
pub struct Pilot {
    pub callsign: String,
    #[allow(dead_code)]
    pub name: String,
    pub skill: f32,
    pub nerve: f32,
    pub greeting: String,
    pub thanks: String,
    pub lost: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LogChoice {
    pub label: String,
    pub flag: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Night {
    pub handover: String,
    #[allow(dead_code)]
    pub dead_hour: String,
    #[serde(default)]
    pub log_prompt: String,
    #[serde(default)]
    pub log_choices: Vec<LogChoice>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Story {
    pub station: String,
    pub belt: String,
    pub boot_lines: Vec<String>,
    pub nights: Vec<Night>,
    pub pilots: Vec<Pilot>,
    #[serde(default)]
    pub lines: HashMap<String, String>,
    #[allow(dead_code)]
    pub fallback_line: String,
}

impl Story {
    /// The copy compiled into the binary.
    pub fn builtin() -> Self {
        ron::from_str(BUILTIN).expect("built-in story/story.ron must parse")
    }

    /// Loads `story/story.ron` under `root` if present, else the built-in copy.
    /// A broken file is reported and ignored so a typo never blocks the game.
    pub fn load(root: &std::path::Path) -> Self {
        let path = root.join("story").join("story.ron");
        match std::fs::read_to_string(&path) {
            Ok(text) => match ron::from_str::<Story>(&text) {
                Ok(s) if !s.pilots.is_empty() => s,
                Ok(_) => {
                    log::error!("{}: needs at least one pilot; using built-in story", path.display());
                    Self::builtin()
                }
                Err(e) => {
                    log::error!("{}: {e}; using built-in story", path.display());
                    Self::builtin()
                }
            },
            Err(_) => Self::builtin(),
        }
    }

    pub fn night(&self, n: usize) -> &Night {
        &self.nights[n.min(self.nights.len() - 1)]
    }

    /// A scripted one-liner by key; empty if the writer removed it.
    pub fn line(&self, key: &str) -> &str {
        self.lines.get(key).map(|s| s.as_str()).unwrap_or("")
    }

    pub fn pilot(&self, callsign: &str) -> Option<&Pilot> {
        self.pilots.iter().find(|p| p.callsign == callsign)
    }
}

/// Things that happen that the story may want to comment on.
#[derive(Clone, Debug)]
pub enum StoryEvent<'a> {
    NightStart { night: usize },
    ShipArrived { callsign: &'a str },
    ShipHome { callsign: &'a str },
    ShipLost { callsign: &'a str },
    BeaconPulse,
}

/// STORY HOOK: called for every `StoryEvent`; return radio/log text to print.
///
/// This is deliberately the only function that decides what the station says,
/// so the haunting (Mara, WREN-4, the Choir) can later hang off it: count
/// nights, check flags, and return different lines. `None` stays silent.
pub fn on_event(story: &Story, ev: &StoryEvent) -> Option<String> {
    match ev {
        StoryEvent::NightStart { night } => Some(story.night(*night).handover.clone()),
        StoryEvent::ShipArrived { callsign } => story.pilot(callsign).map(|p| p.greeting.clone()),
        StoryEvent::ShipHome { callsign } => story.pilot(callsign).map(|p| p.thanks.clone()),
        StoryEvent::ShipLost { callsign } => story.pilot(callsign).map(|p| p.lost.clone()),
        // STORY: silence is fine. Later nights could answer a pulse with something odd.
        StoryEvent::BeaconPulse => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_story_parses_and_has_pilots() {
        let s = Story::builtin();
        assert!(s.pilots.len() >= 3);
        assert!(!s.nights.is_empty());
        assert!(s.pilots.iter().all(|p| (0.0..=1.0).contains(&p.skill) && (0.0..=1.0).contains(&p.nerve)));
    }

    #[test]
    fn night_index_clamps_to_last_entry() {
        let s = Story::builtin();
        assert_eq!(s.night(99).handover, s.nights.last().unwrap().handover);
    }

    #[test]
    fn hook_speaks_for_known_pilots_only() {
        let s = Story::builtin();
        let cs = s.pilots[0].callsign.clone();
        assert!(on_event(&s, &StoryEvent::ShipHome { callsign: &cs }).is_some());
        assert!(on_event(&s, &StoryEvent::ShipHome { callsign: "NOBODY" }).is_none());
    }
}
