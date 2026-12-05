//! Conversations: scenes from the story file, played as a frozen moment with
//! typewriter lines, optional choices, and flags that decide the ending.

use crate::sim::{Event, Phase, Sim, SimInput};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    /// Reading `scene.lines[idx]`.
    Lines,
    /// Picking one of `scene.choices`.
    Choose,
    /// Reading the reply to the chosen option.
    Reply,
}

#[derive(Clone, Debug)]
pub struct Dialogue {
    pub scene: usize,
    pub stage: Stage,
    pub idx: usize,
    /// Seconds spent on the current line (drives the typewriter).
    pub t: f32,
    /// Seconds since the scene began.
    pub age: f32,
    pub cursor: usize,
    pub reply: Vec<(String, String)>,
    /// Party vote: each player's own pick and whether they have locked it in.
    pub picks: [usize; 4],
    pub locked: [bool; 4],
}

/// Characters revealed per second by the typewriter.
pub const CPS: f32 = 52.0;

impl Dialogue {
    pub fn visible_chars(&self) -> usize {
        (self.t * CPS) as usize
    }
}

/// What the HUD needs to draw a conversation.
pub struct View {
    pub speaker: String,
    pub text: String,
    pub visible: usize,
    pub choices: Vec<String>,
    pub cursor: usize,
    pub more: bool,
    pub age: f32,
    pub line_done: bool,
    /// Party vote: (player, their pick, locked in). Empty when playing alone.
    pub votes: Vec<(usize, usize, bool)>,
}

impl Sim {
    pub fn flag(&self, name: &str) -> i32 {
        self.flags.get(name).copied().unwrap_or(0)
    }

    pub fn scene_seen(&self, id: &str) -> bool {
        self.scenes_seen.iter().any(|s| s == id)
    }

    fn requires_ok(&self, req: &[(String, i32)]) -> bool {
        req.iter().all(|(k, v)| self.flag(k) >= *v)
    }

    /// The first unplayed scene of `when` whose conditions hold.
    pub fn find_scene(&self, when: &str) -> Option<usize> {
        self.story.scenes.iter().position(|sc| {
            sc.when == when
                && !self.scene_seen(&sc.id)
                && self.night >= sc.night
                && self.total_found() >= sc.echoes
                && (sc.region < 0 || sc.region as usize == self.region)
                && self.requires_ok(&sc.requires)
                && !sc.lines.is_empty()
        })
    }

    /// Begin a scene. Returns false if one is already playing.
    pub fn start_scene(&mut self, idx: usize) -> bool {
        if self.dialogue.is_some() || idx >= self.story.scenes.len() {
            return false;
        }
        let id = self.story.scenes[idx].id.clone();
        if !self.scene_seen(&id) {
            self.scenes_seen.push(id);
        }
        self.dialogue = Some(Dialogue { scene: idx, stage: Stage::Lines, idx: 0, t: 0.0, age: 0.0, cursor: 0, reply: Vec::new(), picks: [0; 4], locked: [false; 4] });
        self.events.push(Event::SceneStart);
        true
    }

    /// The ending that the flags earn (first whose requirements all hold).
    pub fn pick_ending(&self) -> Option<usize> {
        self.story.endings.iter().position(|e| self.requires_ok(&e.requires))
    }

    fn finish_scene(&mut self) {
        let Some(d) = self.dialogue.take() else { return };
        self.events.push(Event::SceneEnd);
        let when = self.story.scenes[d.scene].when.clone();
        if when == "final" {
            self.ending = self.pick_ending();
            self.phase = Phase::Ending;
            self.phase_t = 0.0;
            self.events.push(Event::EndingStart);
        }
    }

    /// Queue a scene to begin after `delay` seconds of free play.
    pub fn queue_scene(&mut self, idx: usize, delay: f32) {
        self.queued = Some((idx, delay));
    }

    /// Screenshot tour: a party vote part-way through.
    pub fn vote_for_shot(&mut self) {
        if let Some(d) = self.dialogue.as_mut() {
            d.stage = Stage::Choose;
            d.picks = [0, 1, 1, 0];
            d.locked = [true, false, true, false];
        }
    }

    pub fn dialogue_view(&self) -> Option<View> {
        let d = self.dialogue.as_ref()?;
        let sc = &self.story.scenes[d.scene];
        let (speaker, text, visible, choices) = match d.stage {
            Stage::Lines => {
                let (sp, tx) = sc.lines.get(d.idx).cloned().unwrap_or_default();
                (sp, tx, d.visible_chars(), Vec::new())
            }
            Stage::Choose => {
                let (sp, tx) = sc.lines.last().cloned().unwrap_or_default();
                (sp, tx, usize::MAX, sc.choices.iter().map(|c| c.text.clone()).collect())
            }
            Stage::Reply => {
                let (sp, tx) = d.reply.get(d.idx).cloned().unwrap_or_default();
                (sp, tx, d.visible_chars(), Vec::new())
            }
        };
        let line_done = visible >= text.chars().count();
        let votes = if d.stage == Stage::Choose && self.roster.len() > 1 { (0..self.roster.len().min(4)).map(|i| (i, d.picks[i], d.locked[i])).collect() } else { Vec::new() };
        Some(View { speaker, text, visible, choices, cursor: d.cursor, more: true, age: d.age, line_done, votes })
    }

    pub(crate) fn update_dialogue(&mut self, dt: f32, input: &SimInput) {
        // Begin a queued scene once play is free.
        if self.dialogue.is_none() {
            if let Some((idx, delay)) = self.queued {
                if self.phase == Phase::Play && self.echo.is_none() && self.rest.is_none() {
                    if delay <= dt {
                        self.queued = None;
                        self.start_scene(idx);
                    } else {
                        self.queued = Some((idx, delay - dt));
                    }
                }
            }
        }
        let Some(mut d) = self.dialogue.take() else { return };
        let sc = &self.story.scenes[d.scene];
        d.t += dt;
        d.age += dt;
        let line_len = |s: &str| s.chars().count();
        match d.stage {
            Stage::Lines | Stage::Reply => {
                let text_len = match d.stage {
                    Stage::Lines => sc.lines.get(d.idx).map(|l| line_len(&l.1)).unwrap_or(0),
                    _ => d.reply.get(d.idx).map(|l| line_len(&l.1)).unwrap_or(0),
                };
                if input.confirm || input.others.iter().any(|o| o.confirm) {
                    if d.visible_chars() < text_len {
                        d.t = text_len as f32 / CPS + 0.01;
                    } else {
                        d.idx += 1;
                        d.t = 0.0;
                        let total = if d.stage == Stage::Lines { sc.lines.len() } else { d.reply.len() };
                        if d.idx >= total {
                            if d.stage == Stage::Lines && !sc.choices.is_empty() {
                                d.stage = Stage::Choose;
                                d.cursor = 0;
                            } else {
                                self.dialogue = Some(d);
                                self.finish_scene();
                                return;
                            }
                        }
                    }
                }
            }
            Stage::Choose => {
                let n = sc.choices.len().max(1) as i32;
                let humans = self.roster.len().clamp(1, 4);
                let mut decided = false;
                if humans == 1 {
                    if input.nav != 0 {
                        d.cursor = (d.cursor as i32 + input.nav).rem_euclid(n) as usize;
                        self.events.push(Event::Blip);
                    }
                    decided = input.confirm;
                } else {
                    // The party votes: everyone moves their own marker and locks it in; most votes
                    // wins, and a tie goes to whoever leads.
                    for i in 0..humans {
                        let pi = input.slot(i);
                        if pi.nav != 0 {
                            d.picks[i] = (d.picks[i] as i32 + pi.nav).rem_euclid(n) as usize;
                            d.locked[i] = false;
                            self.events.push(Event::Blip);
                        } else if pi.confirm && !d.locked[i] {
                            d.locked[i] = true;
                            self.events.push(Event::Blip);
                        }
                    }
                    let mut tally = vec![0u32; n as usize];
                    for i in 0..humans {
                        tally[d.picks[i]] += 1;
                    }
                    let top = *tally.iter().max().unwrap_or(&0);
                    d.cursor = if tally[d.picks[0]] == top { d.picks[0] } else { tally.iter().position(|&c| c == top).unwrap_or(0) };
                    decided = (0..humans).all(|i| d.locked[i]);
                }
                if decided {
                    let ch = sc.choices[d.cursor].clone();
                    for (k, v) in &ch.set {
                        *self.flags.entry(k.clone()).or_insert(0) += *v;
                    }
                    self.events.push(Event::Choice);
                    if ch.reply.is_empty() {
                        self.dialogue = Some(d);
                        self.finish_scene();
                        return;
                    }
                    d.reply = ch.reply;
                    d.stage = Stage::Reply;
                    d.idx = 0;
                    d.t = 0.0;
                }
            }
        }
        self.dialogue = Some(d);
    }
}
