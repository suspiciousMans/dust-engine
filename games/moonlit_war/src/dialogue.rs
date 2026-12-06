//! Conversations: scenes from the story file, played as a frozen moment with
//! typewriter lines, optional choices (a party vote in co-op), and flags that decide
//! the ending. The state machine is the engine's `dust_engine::dialogue::Runner`; this
//! file connects it to the game: which scene may play now, who is voting, what the
//! flags change.

use dust_engine::dialogue::{DialogueEvent, Flags, Runner, VoterInput};

use crate::sim::{Event, Phase, Sim, SimInput};

pub use dust_engine::dialogue::{Stage, View};

/// A conversation in progress.
pub type Dialogue = Runner;

impl Sim {
    pub fn flag(&self, name: &str) -> i32 {
        self.flags.get(name)
    }

    pub fn scene_seen(&self, id: &str) -> bool {
        self.scenes_seen.iter().any(|s| s == id)
    }

    /// The first unplayed scene of `when` whose conditions hold.
    pub fn find_scene(&self, when: &str) -> Option<usize> {
        let sc = &self.story.scenes;
        self.story.dlg.find_scene(when, &self.flags, &self.scenes_seen, |d| {
            // The engine decides trigger, flags and "seen"; the game adds night, echoes and region.
            sc.iter().find(|s| s.id == d.id).map_or(false, |s| self.night >= s.night && self.total_found() >= s.echoes && (s.region < 0 || s.region as usize == self.region))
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
        self.dialogue = Some(Runner::start(idx));
        self.events.push(Event::SceneStart);
        true
    }

    /// The ending that the flags earn (first whose requirements all hold).
    pub fn pick_ending(&self) -> Option<usize> {
        self.story.dlg.pick_ending(&self.flags)
    }

    fn finish_scene(&mut self, scene: usize) {
        self.dialogue = None;
        self.events.push(Event::SceneEnd);
        if self.story.scenes[scene].when == "final" {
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

    pub fn dialogue_view(&self) -> Option<View> {
        let d = self.dialogue.as_ref()?;
        Some(d.view(&self.story.dlg, self.roster.len()))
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
        let voters = self.roster.len().clamp(1, 4);
        let inputs: Vec<VoterInput> = (0..voters)
            .map(|i| {
                let p = input.slot(i);
                // Any player moving on in the lines is enough; votes are each their own.
                VoterInput { confirm: p.confirm || (i == 0 && input.others.iter().any(|o| o.confirm) && d.stage() != Stage::Choose), nav: p.nav }
            })
            .collect();
        let (finished, events) = d.update(dt, &self.story.dlg, &mut self.flags, &inputs);
        for e in events {
            match e {
                DialogueEvent::Blip => self.events.push(Event::Blip),
                DialogueEvent::Choice { .. } => self.events.push(Event::Choice),
                DialogueEvent::SceneStart | DialogueEvent::SceneEnd { .. } => {}
            }
        }
        if finished {
            self.finish_scene(d.scene());
        } else {
            self.dialogue = Some(d);
        }
    }
}

pub fn flags_of(extra: &std::collections::HashMap<String, f32>) -> Flags {
    let mut f = Flags::default();
    for (k, v) in extra {
        if let Some(n) = k.strip_prefix("flag:") {
            f.set(n, *v as i32);
        }
    }
    f
}
