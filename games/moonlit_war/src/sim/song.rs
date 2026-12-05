//! The stone song: four plates ring the camp fire. The stones sing a phrase; the party
//! has to walk it back, plate by plate. Each region has its own, a little longer, and
//! each one that is sung back gives up something Brannoc never told anyone.

use super::coop::dist2;
use super::*;

/// Where the four plates stand, relative to the fire.
pub const PLATE_OFFSETS: [(f32, f32); 4] = [(-8.5, -3.0), (8.5, -3.0), (-8.5, 11.0), (8.5, 11.0)];
const STEP_RADIUS: f32 = 2.1;
const LISTEN: f32 = 0.75;
const GAP: f32 = 0.3;
const WAIT: f32 = 9.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SongStage {
    /// The stones are singing the phrase; `.0` is the index being sung.
    Listen(usize),
    /// The party's turn; `.0` is how many they have got right.
    Repeat(usize),
}

#[derive(Clone, Debug)]
pub struct Song {
    pub seq: Vec<u8>,
    pub stage: SongStage,
    pub t: f32,
    /// How long each plate glows (seconds left).
    pub lit: [f32; 4],
    /// Plates a player already stood on (so one visit counts once).
    pub on: [bool; 4],
    pub misses: u32,
}

impl Sim {
    pub fn plate_pos(&self, k: usize) -> Vec3 {
        let f = self.fire_pos();
        let (dx, dz) = PLATE_OFFSETS[k];
        let (x, z) = (f.x + dx, f.z + dz);
        Vec3::new(x, self.world.map.height_at(x, z), z)
    }

    pub fn song_done(&self) -> bool {
        self.songs_done & (1 << self.region.min(4)) != 0
    }

    /// Whether the stones can be woken from `p` right now.
    pub fn song_ready(&self, p: Vec3) -> bool {
        self.song.is_none() && !self.song_done() && self.siege.is_none() && self.rest.is_none() && self.near_fire_at(p) && self.span_at(p).is_none()
    }

    /// (heard back so far, length, listening) for the HUD.
    pub fn song_view(&self) -> Option<(usize, usize, bool)> {
        let s = self.song.as_ref()?;
        Some(match s.stage {
            SongStage::Listen(i) => (0, s.seq.len(), i < usize::MAX),
            SongStage::Repeat(n) => (n, s.seq.len(), false),
        })
    }

    /// Screenshot tour: the stones mid-phrase.
    pub fn ability_for_shot(&mut self) {
        self.begin_song();
        if let Some(s) = self.song.as_mut() {
            s.stage = SongStage::Repeat(2);
            s.lit[1] = 0.7;
            s.lit[2] = 0.3;
        }
    }

    fn begin_song(&mut self) {
        let len = 3 + self.region.min(4);
        // The same phrase every time for a region, so it can be learned.
        let seq = (0..len).map(|i| ((i * 5 + self.region * 3 + (i * i) / 2 + 1) % 4) as u8).collect::<Vec<_>>();
        let seq = if seq.windows(2).all(|w| w[0] == w[1]) { vec![0, 1, 2, 3, 1, 0, 2][..len.min(7)].to_vec() } else { seq };
        self.song = Some(Song { seq, stage: SongStage::Listen(0), t: -0.8, lit: [0.0; 4], on: [false; 4], misses: 0 });
        self.events.push(Event::SongStart);
    }

    pub(super) fn update_song(&mut self, dt: f32, input: &SimInput) {
        if self.song.is_none() {
            let wake = (0..self.roster.len()).any(|i| input.slot(i).ability && !self.is_down(i) && self.song_ready(self.pos_of(i)));
            if wake && self.phase == Phase::Play && self.dialogue.is_none() && self.echo.is_none() {
                self.begin_song();
            }
            return;
        }
        let Some(mut s) = self.song.take() else { return };
        for l in &mut s.lit {
            *l = (*l - dt).max(0.0);
        }
        // Wandering off to bed or into a fight ends the song for now.
        if self.siege.is_some() || self.rest.is_some() || self.dialogue.is_some() {
            return;
        }
        s.t += dt;
        match s.stage {
            SongStage::Listen(i) => {
                if s.t >= LISTEN + GAP {
                    s.t = 0.0;
                    let next = i + 1;
                    if next >= s.seq.len() {
                        s.stage = SongStage::Repeat(0);
                        s.on = [false; 4];
                        s.t = 0.0;
                        self.say("", "Now you. Walk it back.", 3.0);
                    } else {
                        s.stage = SongStage::Listen(next);
                        s.lit[s.seq[next] as usize] = LISTEN;
                        self.events.push(Event::SongNote(s.seq[next]));
                    }
                } else if s.t >= 0.0 && s.t < dt && i == 0 && s.lit.iter().all(|l| *l <= 0.0) {
                    s.lit[s.seq[0] as usize] = LISTEN;
                    self.events.push(Event::SongNote(s.seq[0]));
                }
            }
            SongStage::Repeat(n) => {
                let humans = self.human_positions();
                let mut stepped: Option<usize> = None;
                for k in 0..4 {
                    let here = humans.iter().any(|p| dist2(*p, self.plate_pos(k)) < STEP_RADIUS);
                    if here && !s.on[k] && stepped.is_none() {
                        stepped = Some(k);
                    }
                    s.on[k] = here;
                }
                if let Some(k) = stepped {
                    s.t = 0.0;
                    if s.seq[n] as usize == k {
                        s.lit[k] = 0.9;
                        self.events.push(Event::SongNote(k as u8));
                        if n + 1 >= s.seq.len() {
                            self.songs_done |= 1 << self.region.min(4);
                            self.events.push(Event::SongSung);
                            let line = crate::notes::SONGS[self.region.min(4)];
                            self.say("Brannoc", line, 9.0);
                            *self.flags.entry("songs_sung".to_string()).or_insert(0) += 1;
                            return;
                        }
                        s.stage = SongStage::Repeat(n + 1);
                    } else {
                        s.misses += 1;
                        self.events.push(Event::SongMiss);
                        self.say("", "The stones go quiet, then begin again.", 3.0);
                        s.stage = SongStage::Listen(0);
                        s.t = -1.4;
                        s.lit = [0.0; 4];
                    }
                } else if s.t > WAIT {
                    s.misses += 1;
                    s.stage = SongStage::Listen(0);
                    s.t = -1.4;
                    self.say("", "The stones wait too long, and start over.", 3.0);
                }
            }
        }
        self.song = Some(s);
    }
}
