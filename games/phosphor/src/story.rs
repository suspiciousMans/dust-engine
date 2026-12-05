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
    /// Only ever arrives when a night's cue calls for it.
    #[serde(default)]
    pub scripted: bool,
    /// An echo of someone lost in the Drift: pays no toll.
    #[serde(default)]
    pub echo: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct LogChoice {
    pub label: String,
    pub flag: String,
}

/// Something the director can do at a moment in the night.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub enum Ev {
    /// Print the story line stored under this key.
    Say(String),
    /// The screen tears for this many seconds.
    Glitch(f32),
    /// An unidentified contact drifts in for this many seconds.
    Ghost(f32),
    /// The beacon's next beat is skipped.
    SkipBeat,
    /// Heartbeat thump (audio only).
    Heartbeat,
    /// A named pilot calls in and must be brought home.
    Arrival(String),
    /// A message thread lands in COMMS.
    Message(String),
    /// A survey target appears on SURVEY.
    Target(String),
    /// Set a story flag.
    Flag(String),
    /// A brownout: the reactor drops to half for this many seconds.
    Dim(f32),
    /// Something shows on a camera ("DOCK", "RELAY", "BOOTH") for this many seconds.
    Figure(String, f32),
    /// Trips a breaker ("BEACON", "DISH", "HEAT").
    Trip(String),
    /// Credits paid (or lost, if negative).
    Credits(i32),
}

/// One beat of a night: at `at` (0..1 of the night) do `ev`, if the flags allow.
#[derive(Clone, Debug, Deserialize)]
pub struct Cue {
    pub at: f32,
    pub ev: Ev,
    /// Only fires if every one of these flags is set.
    #[serde(default)]
    pub if_all: Vec<String>,
    /// Only fires if none of these flags is set.
    #[serde(default)]
    pub if_none: Vec<String>,
}

impl Cue {
    pub fn allowed(&self, flags: &std::collections::BTreeSet<String>) -> bool {
        flags_allow(flags, &self.if_all, &self.if_none)
    }
}

pub fn flags_allow(
    flags: &std::collections::BTreeSet<String>,
    all: &[String],
    none: &[String],
) -> bool {
    all.iter().all(|f| flags.contains(f)) && !none.iter().any(|f| flags.contains(f))
}

fn d_secs() -> f32 {
    240.0
}
fn d_gap() -> (f32, f32) {
    (22.0, 30.0)
}
fn d_until() -> f32 {
    0.74
}
fn d_ships() -> usize {
    3
}

#[derive(Clone, Debug, Deserialize)]
pub struct Night {
    /// Short name shown on the report.
    #[serde(default)]
    pub title: String,
    pub handover: String,
    #[allow(dead_code)]
    pub dead_hour: String,
    #[serde(default)]
    pub log_prompt: String,
    /// The open question shown on the report: what tomorrow holds.
    #[serde(default)]
    pub teaser: String,
    #[serde(default)]
    pub log_choices: Vec<LogChoice>,
    /// Real seconds the night lasts (22:00 to 06:00).
    #[serde(default = "d_secs")]
    pub secs: f32,
    #[serde(default = "d_gap")]
    pub spawn_gap: (f32, f32),
    /// Fraction of the night after which no more ordinary ships arrive.
    #[serde(default = "d_until")]
    pub spawn_until: f32,
    #[serde(default = "d_ships")]
    pub max_ships: usize,
    /// 0..1 background dread for this night.
    #[serde(default)]
    pub tension: f32,
    /// Tabs the technician cannot use yet: "SURVEY", "STATION", "COMMS".
    #[serde(default)]
    pub locked: Vec<String>,
    #[serde(default)]
    pub cues: Vec<Cue>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Reply {
    pub label: String,
    /// Flag set when this reply is sent.
    #[serde(default)]
    pub flag: Option<String>,
    /// What comes back, printed to the radio log.
    #[serde(default)]
    pub answer: String,
    /// A thread that follows, and how many seconds later.
    #[serde(default)]
    pub follow: Option<(String, f32)>,
    /// Greyed out unless these flags are set.
    #[serde(default)]
    pub requires: Vec<String>,
    /// Shown instead of the label while `requires` is unmet.
    #[serde(default)]
    pub locked_label: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Thread {
    pub from: String,
    pub subject: String,
    pub body: Vec<String>,
    #[serde(default)]
    pub replies: Vec<Reply>,
    /// A document rather than a message: nothing to answer.
    #[serde(default)]
    pub doc: bool,
    /// Seconds to answer before it lapses (the flag `missed_<key>` is set).
    #[serde(default)]
    pub expires: Option<f32>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Target {
    pub label: String,
    /// Where the signal sits, 0..1 on each knob.
    pub freq: f32,
    pub gain: f32,
    pub reward: u32,
    /// Thread delivered when the target is sampled.
    #[serde(default)]
    pub thread: Option<String>,
    #[serde(default)]
    pub flag: Option<String>,
    /// Which of the Choir's seven notes this is (1 to 7), if any.
    #[serde(default)]
    pub note: Option<u8>,
    /// Marker text shown on the target list.
    #[serde(default)]
    pub hint: String,
}

/// A question the keeper writes down, and the answer once it is found.
#[derive(Clone, Debug, Deserialize)]
pub struct Question {
    pub ask: String,
    pub answer: String,
    /// Any of these flags opens the question.
    pub open_any: Vec<String>,
    /// Any of these flags answers it.
    pub close_any: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Ending {
    #[allow(dead_code)]
    pub id: String,
    pub title: String,
    pub text: Vec<String>,
    /// The first ending whose conditions match wins.
    #[serde(default)]
    pub if_all: Vec<String>,
    #[serde(default)]
    pub if_none: Vec<String>,
    /// Extra paragraphs added when the flag is set (fates, small payoffs).
    #[serde(default)]
    pub extras: Vec<(String, String)>,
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
    #[serde(default)]
    pub threads: HashMap<String, Thread>,
    #[serde(default)]
    pub targets: HashMap<String, Target>,
    #[serde(default)]
    pub endings: Vec<Ending>,
    /// The keeper's notebook: questions that open and close on story flags.
    #[serde(default)]
    pub questions: Vec<Question>,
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
                    log::error!(
                        "{}: needs at least one pilot; using built-in story",
                        path.display()
                    );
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

    /// Pilots who turn up on ordinary nights.
    pub fn regulars(&self) -> Vec<&Pilot> {
        self.pilots.iter().filter(|p| !p.scripted).collect()
    }

    pub fn thread(&self, key: &str) -> Option<&Thread> {
        self.threads.get(key)
    }

    pub fn night_count(&self) -> usize {
        self.nights.len()
    }

    /// The ending these flags earn: the first whose conditions match.
    pub fn ending_index(&self, flags: &std::collections::BTreeSet<String>) -> Option<usize> {
        self.endings
            .iter()
            .position(|e| flags_allow(flags, &e.if_all, &e.if_none))
    }

    /// Survey targets that carry one of the Choir's notes, by note number.
    pub fn note_targets(&self) -> Vec<(u8, &str)> {
        let mut v: Vec<(u8, &str)> = self
            .targets
            .iter()
            .filter_map(|(k, t)| t.note.map(|n| (n, k.as_str())))
            .collect();
        v.sort();
        v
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
        assert!(s
            .pilots
            .iter()
            .all(|p| (0.0..=1.0).contains(&p.skill) && (0.0..=1.0).contains(&p.nerve)));
    }

    #[test]
    fn every_reference_in_the_story_points_at_something() {
        let s = Story::builtin();
        let mut flags_set: std::collections::BTreeSet<String> = Default::default();
        for t in s.threads.values() {
            for r in &t.replies {
                if let Some(f) = &r.flag {
                    flags_set.insert(f.clone());
                }
            }
        }
        for (n, night) in s.nights.iter().enumerate() {
            assert!(
                !night.title.is_empty()
                    && night.secs >= 120.0
                    && night.spawn_gap.0 <= night.spawn_gap.1,
                "night {n}"
            );
            for cue in &night.cues {
                assert!(
                    (0.0..1.0).contains(&cue.at),
                    "night {n}: cue at {} is outside the night",
                    cue.at
                );
                match &cue.ev {
                    Ev::Say(k) => assert!(!s.line(k).is_empty(), "night {n}: missing line '{k}'"),
                    Ev::Message(k) => {
                        assert!(s.threads.contains_key(k), "night {n}: missing thread '{k}'")
                    }
                    Ev::Target(k) => {
                        assert!(s.targets.contains_key(k), "night {n}: missing target '{k}'")
                    }
                    Ev::Arrival(c) => {
                        assert!(s.pilot(c).is_some(), "night {n}: missing pilot '{c}'")
                    }
                    Ev::Figure(c, secs) => assert!(
                        crate::station::CAMS.contains(&c.as_str()) && *secs > 0.0,
                        "night {n}: bad camera '{c}'"
                    ),
                    Ev::Trip(c) => assert!(
                        crate::station::SYSTEMS.contains(&c.as_str()),
                        "night {n}: bad system '{c}'"
                    ),
                    _ => {}
                }
            }
        }
        for (k, t) in &s.threads {
            for r in &t.replies {
                if let Some((next, secs)) = &r.follow {
                    assert!(
                        s.threads.contains_key(next),
                        "{k}: follow-up '{next}' is missing"
                    );
                    assert!(*secs > 0.0);
                }
            }
        }
        // Every thread is reachable: cue, survey target, or a follow-up.
        for k in s.threads.keys() {
            let by_cue = s
                .nights
                .iter()
                .flat_map(|n| &n.cues)
                .any(|c| c.ev == Ev::Message(k.clone()));
            let by_target = s.targets.values().any(|t| t.thread.as_deref() == Some(k));
            let by_follow = s
                .threads
                .values()
                .flat_map(|t| &t.replies)
                .any(|r| r.follow.as_ref().is_some_and(|f| &f.0 == k));
            assert!(
                by_cue || by_target || by_follow,
                "thread '{k}' can never arrive"
            );
        }
        // Every target is shown by some night's cue, and all seven notes exist exactly once.
        for k in s.targets.keys() {
            assert!(
                s.nights
                    .iter()
                    .flat_map(|n| &n.cues)
                    .any(|c| c.ev == Ev::Target(k.clone())),
                "target '{k}' never appears"
            );
        }
        let notes: Vec<u8> = s.note_targets().iter().map(|(n, _)| *n).collect();
        assert_eq!(notes, vec![1, 2, 3, 4, 5, 6, 7]);
        // Conditions only use flags something can set.
        let known = |f: &String| {
            flags_set.contains(f)
                || [
                    "read_", "replied_", "missed_", "seen_", "sampled_", "note_", "home_", "lost_",
                ]
                .iter()
                .any(|p| f.starts_with(p))
                || s.targets.values().any(|t| t.flag.as_ref() == Some(f))
                || ["notes_all", "lost_many", "lost_none"].contains(&f.as_str())
        };
        for night in &s.nights {
            for c in &night.cues {
                for f in c.if_all.iter().chain(&c.if_none) {
                    assert!(known(f), "cue condition uses a flag nothing sets: {f}");
                }
            }
        }
        for e in &s.endings {
            for f in e
                .if_all
                .iter()
                .chain(&e.if_none)
                .chain(e.extras.iter().map(|x| &x.0))
            {
                assert!(known(f), "ending '{}' uses a flag nothing sets: {f}", e.id);
            }
        }
        // Reply gates and thread/target hooks too.
        for t in s.threads.values() {
            for r in &t.replies {
                for f in &r.requires {
                    assert!(known(f), "reply gate uses a flag nothing sets: {f}");
                }
            }
        }
        assert!(
            s.endings.last().unwrap().if_all.is_empty(),
            "the last ending must be the fallback"
        );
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

    #[test]
    fn report_and_title_card_text_fits() {
        let s = Story::builtin();
        for (i, n) in s.nights.iter().enumerate() {
            assert!(
                crate::kit::wrap(&n.teaser, 42).len() <= 2,
                "night {} teaser too long",
                i + 1
            );
            assert!(
                n.title.chars().count() <= 18,
                "night {} title too wide for the card",
                i + 1
            );
            let brief = n
                .handover
                .split_once(". ")
                .map(|(_, b)| b)
                .unwrap_or(&n.handover);
            assert!(
                crate::kit::wrap(brief, 36).len() <= 2,
                "night {} handover too long",
                i + 1
            );
        }
        for k in 1..=4 {
            assert!(!s.line(&format!("pet_{k}")).is_empty());
        }
    }
}
