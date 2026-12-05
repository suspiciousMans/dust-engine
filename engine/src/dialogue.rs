//! Data-driven dialogue with flags: scenes of typewriter lines, optional
//! choices (single player or party vote), replies, and flags that later
//! scenes and endings test.
//!
//! Generalised from Moonlit War's `dialogue.rs` / `story.ron`: the same scene
//! shape and the same state machine, minus the game's `Sim`. The game owns a
//! [`Flags`] (save it with the rest of its state) and a [`Runner`], loads a
//! [`Story`] from RON, and each frame calls [`Runner::update`] with the
//! players' input and draws [`Runner::view`].
//!
//! ```ron
//! (scenes: [(id: "camp1", when: "camp", requires: [("trust", 1)],
//!   lines: [("Ossan", "Do you hear that?")],
//!   choices: [(text: "Yes", set: [("trust", 1)], reply: [("Ossan", "Good.")])])])
//! ```

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Characters revealed per second by the typewriter.
pub const CPS: f32 = 52.0;
/// Most simultaneous voters.
pub const MAX_VOTERS: usize = 4;

/// Named integer flags. Missing flags read as 0.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flags(pub BTreeMap<String, i32>);

impl Flags {
    pub fn get(&self, name: &str) -> i32 {
        self.0.get(name).copied().unwrap_or(0)
    }
    pub fn add(&mut self, name: &str, amount: i32) {
        *self.0.entry(name.to_string()).or_insert(0) += amount;
    }
    pub fn set(&mut self, name: &str, value: i32) {
        self.0.insert(name.to_string(), value);
    }
    /// True when every `(flag, minimum)` holds.
    pub fn satisfies(&self, requires: &[(String, i32)]) -> bool {
        requires.iter().all(|(k, v)| self.get(k) >= *v)
    }
}

/// A spoken line: (speaker, text).
pub type Spoken = (String, String);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    pub text: String,
    /// Flags to raise: (name, amount added).
    pub set: Vec<(String, i32)>,
    pub reply: Vec<Spoken>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Scene {
    pub id: String,
    /// Game-defined trigger name ("camp", "arrive", "final", ...).
    pub when: String,
    /// Flags that must be at least this value.
    pub requires: Vec<(String, i32)>,
    pub lines: Vec<Spoken>,
    pub choices: Vec<Choice>,
}

impl Default for Scene {
    fn default() -> Self {
        Self { id: String::new(), when: String::new(), requires: Vec::new(), lines: Vec::new(), choices: Vec::new() }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ending {
    pub id: String,
    pub title: String,
    pub requires: Vec<(String, i32)>,
    pub lines: Vec<String>,
}

/// All scenes and endings of a game's story.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Story {
    pub scenes: Vec<Scene>,
    pub endings: Vec<Ending>,
}

impl Story {
    pub fn from_ron(src: &str) -> anyhow::Result<Self> {
        Ok(ron::from_str(src)?)
    }

    /// First scene with trigger `when` that has not been `seen`, has lines,
    /// and whose flag requirements hold. `extra` lets the game add its own
    /// conditions (night, region, ...).
    pub fn find_scene(&self, when: &str, flags: &Flags, seen: &[String], extra: impl Fn(&Scene) -> bool) -> Option<usize> {
        self.scenes.iter().position(|sc| {
            sc.when == when
                && !sc.lines.is_empty()
                && !seen.iter().any(|s| *s == sc.id)
                && flags.satisfies(&sc.requires)
                && extra(sc)
        })
    }

    /// The first ending whose requirements all hold.
    pub fn pick_ending(&self, flags: &Flags) -> Option<usize> {
        self.endings.iter().position(|e| flags.satisfies(&e.requires))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    Lines,
    Choose,
    Reply,
}

/// One player's input this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct VoterInput {
    pub confirm: bool,
    /// -1 / 0 / +1 menu step.
    pub nav: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DialogueEvent {
    SceneStart,
    SceneEnd { scene: usize },
    Blip,
    Choice { scene: usize, choice: usize },
}

/// What the HUD needs to draw a conversation.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub speaker: String,
    pub text: String,
    pub visible: usize,
    pub choices: Vec<String>,
    pub cursor: usize,
    pub line_done: bool,
    pub age: f32,
    /// Party vote: (player, their pick, locked in). Empty when playing alone.
    pub votes: Vec<(usize, usize, bool)>,
}

/// Plays one scene at a time.
#[derive(Clone, Debug)]
pub struct Runner {
    scene: usize,
    stage: Stage,
    idx: usize,
    t: f32,
    age: f32,
    cursor: usize,
    reply: Vec<Spoken>,
    picks: [usize; MAX_VOTERS],
    locked: [bool; MAX_VOTERS],
}

impl Runner {
    pub fn start(scene: usize) -> Self {
        Self { scene, stage: Stage::Lines, idx: 0, t: 0.0, age: 0.0, cursor: 0, reply: Vec::new(), picks: [0; MAX_VOTERS], locked: [false; MAX_VOTERS] }
    }

    pub fn scene(&self) -> usize {
        self.scene
    }
    pub fn stage(&self) -> Stage {
        self.stage
    }

    fn visible_chars(&self) -> usize {
        (self.t * CPS) as usize
    }

    pub fn view(&self, story: &Story, voters: usize) -> View {
        let sc = &story.scenes[self.scene];
        let (speaker, text, visible, choices) = match self.stage {
            Stage::Lines => {
                let (s, t) = sc.lines.get(self.idx).cloned().unwrap_or_default();
                (s, t, self.visible_chars(), Vec::new())
            }
            Stage::Choose => {
                let (s, t) = sc.lines.last().cloned().unwrap_or_default();
                (s, t, usize::MAX, sc.choices.iter().map(|c| c.text.clone()).collect())
            }
            Stage::Reply => {
                let (s, t) = self.reply.get(self.idx).cloned().unwrap_or_default();
                (s, t, self.visible_chars(), Vec::new())
            }
        };
        let line_done = visible >= text.chars().count();
        let n = voters.clamp(1, MAX_VOTERS);
        let votes = if self.stage == Stage::Choose && n > 1 { (0..n).map(|i| (i, self.picks[i], self.locked[i])).collect() } else { Vec::new() };
        View { speaker, text, visible, choices, cursor: self.cursor, line_done, age: self.age, votes }
    }

    /// Advances by `dt`. `inputs[i]` is voter `i`'s input (one entry when
    /// playing alone). Returns `(finished, events)`; choices apply their
    /// `set` flags to `flags`.
    pub fn update(&mut self, dt: f32, story: &Story, flags: &mut Flags, inputs: &[VoterInput]) -> (bool, Vec<DialogueEvent>) {
        let mut ev = Vec::new();
        let sc = &story.scenes[self.scene];
        self.t += dt;
        self.age += dt;
        let any_confirm = inputs.iter().any(|i| i.confirm);
        match self.stage {
            Stage::Lines | Stage::Reply => {
                let (len, total) = if self.stage == Stage::Lines {
                    (sc.lines.get(self.idx).map_or(0, |l| l.1.chars().count()), sc.lines.len())
                } else {
                    (self.reply.get(self.idx).map_or(0, |l| l.1.chars().count()), self.reply.len())
                };
                if any_confirm {
                    if self.visible_chars() < len {
                        self.t = len as f32 / CPS + 0.01;
                    } else {
                        self.idx += 1;
                        self.t = 0.0;
                        if self.idx >= total {
                            if self.stage == Stage::Lines && !sc.choices.is_empty() {
                                self.stage = Stage::Choose;
                                self.cursor = 0;
                            } else {
                                ev.push(DialogueEvent::SceneEnd { scene: self.scene });
                                return (true, ev);
                            }
                        }
                    }
                }
            }
            Stage::Choose => {
                let n = sc.choices.len().max(1) as i32;
                let voters = inputs.len().clamp(1, MAX_VOTERS);
                let decided;
                if voters == 1 {
                    let i = inputs.first().copied().unwrap_or_default();
                    if i.nav != 0 {
                        self.cursor = (self.cursor as i32 + i.nav).rem_euclid(n) as usize;
                        ev.push(DialogueEvent::Blip);
                    }
                    decided = i.confirm;
                } else {
                    for (v, i) in inputs.iter().take(voters).enumerate() {
                        if i.nav != 0 {
                            self.picks[v] = (self.picks[v] as i32 + i.nav).rem_euclid(n) as usize;
                            self.locked[v] = false;
                            ev.push(DialogueEvent::Blip);
                        } else if i.confirm && !self.locked[v] {
                            self.locked[v] = true;
                            ev.push(DialogueEvent::Blip);
                        }
                    }
                    // Most votes wins; a tie goes to the first player's pick if
                    // it is among the leaders, else the lowest tied option.
                    let mut tally = vec![0u32; n as usize];
                    for v in 0..voters {
                        tally[self.picks[v]] += 1;
                    }
                    let top = *tally.iter().max().unwrap_or(&0);
                    self.cursor = if tally[self.picks[0]] == top { self.picks[0] } else { tally.iter().position(|&c| c == top).unwrap_or(0) };
                    decided = (0..voters).all(|v| self.locked[v]);
                }
                if decided {
                    let ch = sc.choices[self.cursor].clone();
                    for (k, v) in &ch.set {
                        flags.add(k, *v);
                    }
                    ev.push(DialogueEvent::Choice { scene: self.scene, choice: self.cursor });
                    if ch.reply.is_empty() {
                        ev.push(DialogueEvent::SceneEnd { scene: self.scene });
                        return (true, ev);
                    }
                    self.reply = ch.reply;
                    self.stage = Stage::Reply;
                    self.idx = 0;
                    self.t = 0.0;
                }
            }
        }
        (false, ev)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = r#"(
        scenes: [
            (id: "a", when: "camp", lines: [("Ossan", "Hi."), ("Ossan", "Well?")],
             choices: [(text: "Trust", set: [("trust", 1)], reply: [("Ossan", "Good.")]),
                       (text: "Doubt", set: [("doubt", 1)])]),
            (id: "b", when: "camp", requires: [("trust", 1)], lines: [("Ossan", "Thanks.")]),
        ],
        endings: [(id: "good", requires: [("trust", 1)]), (id: "plain")],
    )"#;

    fn confirm() -> [VoterInput; 1] {
        [VoterInput { confirm: true, nav: 0 }]
    }

    /// Presses confirm until the stage changes or the scene ends.
    fn skip_lines(r: &mut Runner, s: &Story, f: &mut Flags) {
        while r.stage() == Stage::Lines {
            r.update(10.0, s, f, &[]); // let the typewriter finish
            r.update(0.0, s, f, &confirm());
        }
    }

    #[test]
    fn story_parses_and_scene_conditions_gate_selection() {
        let s = Story::from_ron(SRC).unwrap();
        let mut f = Flags::default();
        assert_eq!(s.find_scene("camp", &f, &[], |_| true), Some(0));
        assert_eq!(s.find_scene("camp", &f, &["a".into()], |_| true), None, "b needs trust");
        f.add("trust", 1);
        assert_eq!(s.find_scene("camp", &f, &["a".into()], |_| true), Some(1));
        assert_eq!(s.find_scene("camp", &f, &[], |sc| sc.id != "a"), Some(1), "game conditions apply");
        assert_eq!(s.pick_ending(&f), Some(0));
        assert_eq!(s.pick_ending(&Flags::default()), Some(1));
    }

    #[test]
    fn typewriter_then_choice_sets_flags_and_plays_reply() {
        let s = Story::from_ron(SRC).unwrap();
        let mut f = Flags::default();
        let mut r = Runner::start(0);
        // First confirm on a half-typed line finishes it instead of advancing.
        r.update(0.05, &s, &mut f, &confirm());
        assert!(r.view(&s, 1).line_done);
        assert_eq!(r.stage(), Stage::Lines);
        skip_lines(&mut r, &s, &mut f);
        assert_eq!(r.stage(), Stage::Choose);
        assert_eq!(r.view(&s, 1).choices, vec!["Trust", "Doubt"]);
        let (done, _) = r.update(0.0, &s, &mut f, &confirm());
        assert!(!done);
        assert_eq!(f.get("trust"), 1);
        assert_eq!(r.stage(), Stage::Reply);
        r.update(10.0, &s, &mut f, &[]);
        let (done, ev) = r.update(0.0, &s, &mut f, &confirm());
        assert!(done);
        assert!(ev.contains(&DialogueEvent::SceneEnd { scene: 0 }));
    }

    #[test]
    fn choice_without_reply_ends_the_scene_immediately() {
        let s = Story::from_ron(SRC).unwrap();
        let mut f = Flags::default();
        let mut r = Runner::start(0);
        skip_lines(&mut r, &s, &mut f);
        r.update(0.0, &s, &mut f, &[VoterInput { confirm: false, nav: 1 }]);
        let (done, ev) = r.update(0.0, &s, &mut f, &confirm());
        assert!(done);
        assert_eq!(f.get("doubt"), 1);
        assert!(ev.contains(&DialogueEvent::Choice { scene: 0, choice: 1 }));
    }

    #[test]
    fn party_vote_needs_everyone_locked_and_majority_wins() {
        let s = Story::from_ron(SRC).unwrap();
        let mut f = Flags::default();
        let mut r = Runner::start(0);
        skip_lines(&mut r, &s, &mut f);
        let nav1 = VoterInput { confirm: false, nav: 1 };
        let ok = VoterInput { confirm: true, nav: 0 };
        let idle = VoterInput::default();
        // Voters 1 and 2 move to "Doubt"; voter 0 stays on "Trust".
        r.update(0.0, &s, &mut f, &[idle, nav1, nav1]);
        let (done, _) = r.update(0.0, &s, &mut f, &[ok, ok, idle]);
        assert!(!done, "voter 2 has not locked in");
        assert_eq!(r.view(&s, 3).votes, vec![(0, 0, true), (1, 1, true), (2, 1, false)]);
        let (done, _) = r.update(0.0, &s, &mut f, &[idle, idle, ok]);
        assert!(done, "all locked, doubt wins 2-1");
        assert_eq!(f.get("doubt"), 1);
        assert_eq!(f.get("trust"), 0);
    }

    #[test]
    fn flags_roundtrip_for_saving() {
        let mut f = Flags::default();
        f.add("x", 2);
        f.set("y", 5);
        let back: Flags = ron::from_str(&ron::to_string(&f).unwrap()).unwrap();
        assert_eq!(back, f);
        assert_eq!(back.get("missing"), 0);
    }
}
