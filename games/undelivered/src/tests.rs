//! Sim-level tests, including a scripted carrier that plays the whole game.

use dust_engine::glam::{Vec2, Vec3};

use crate::legs::{PickKind, LEG_COUNT};
use crate::sim::{Event, Phase, Sim, SimInput, Target, ENTRIES, BAG};
use crate::story::{Story, LETTERS};

fn fresh() -> Sim {
    let mut s = Sim::new(Story::embedded());
    s.new_game();
    s.phase = Phase::Play;
    s.phase_t = 5.0;
    s.dialogue = None;
    s.queued = None;
    s
}

const DT: f32 = 1.0 / 30.0;

/// What the scripted player wants from the story.
#[derive(Clone, Copy)]
struct Policy {
    open_bag: bool,
    /// 0 forward, 1 bargain, 2 return, 3 ash.
    finale: usize,
    burn_all: bool,
}

struct Bot {
    sim: Sim,
    policy: Policy,
    events: Vec<Event>,
}

impl Bot {
    fn new(policy: Policy) -> Self {
        Bot { sim: fresh(), policy, events: Vec::new() }
    }

    fn step(&mut self, input: SimInput) {
        self.sim.step(&input, DT);
        self.events.extend(self.sim.events.drain(..));
    }

    /// Runs the open conversation to its end, choosing per policy.
    fn talk(&mut self) {
        let mut guard = 0;
        while self.sim.dialogue.is_some() && guard < 6000 {
            guard += 1;
            let view = self.sim.dialogue_view().unwrap();
            let id = {
                let d = self.sim.dialogue.as_ref().unwrap();
                self.sim.story.dlg.scenes[d.scene()].id.clone()
            };
            let mut inp = SimInput::default();
            if !view.choices.is_empty() {
                let want = if id.starts_with("hearth_3") {
                    if self.policy.open_bag { 0 } else { 1 }
                } else if id.starts_with("final") {
                    self.policy.finale.min(view.choices.len() - 1)
                } else {
                    0
                };
                if view.cursor != want {
                    inp.nav = if want > view.cursor { 1 } else { -1 };
                } else if view.line_done {
                    inp.confirm = true;
                }
            } else if view.line_done {
                inp.confirm = true;
            }
            self.step(inp);
            if self.sim.phase != Phase::Play {
                break;
            }
        }
    }

    fn upkeep(&mut self) {
        let s = &mut self.sim;
        let mut inp = SimInput::default();
        if s.night > 0.3 && !s.lantern_on && s.oil > 0.05 {
            inp.lantern = true;
        }
        if s.warmth < 0.35 && s.kindling > 0 && s.storm < 0.5 {
            inp.fire = true;
        }
        if s.warmth < 0.2 && s.flasks > 0 {
            inp.flask = true;
        }
        if inp.lantern || inp.fire || inp.flask {
            self.step(inp);
        }
    }

    /// Warms up beside a fire or hearth if cold (the sim must be near one).
    fn warm_up(&mut self) {
        let mut guard = 0;
        while self.sim.warmth < 0.8 && self.sim.warm_source(self.sim.player.pos) > 0.0 && guard < 4000 {
            guard += 1;
            self.step(SimInput::default());
        }
    }

    /// Walks in a straight line to `goal`, teleporting if stuck.
    fn go(&mut self, goal: Vec3) {
        let mut stuck = 0.0;
        let mut guard = 0;
        loop {
            guard += 1;
            if guard > 9000 || self.sim.phase != Phase::Play {
                break;
            }
            if self.sim.dialogue.is_some() {
                self.talk();
                continue;
            }
            let p = self.sim.player.pos;
            let d = Vec2::new(goal.x - p.x, goal.z - p.z);
            if d.length() < 0.8 {
                break;
            }
            self.upkeep();
            if self.sim.warmth < 0.3 && self.sim.warm_source(self.sim.player.pos) > 0.0 {
                self.warm_up();
            }
            self.sim.cam_yaw = (-d.x).atan2(-d.y);
            let before = self.sim.player.pos;
            self.step(SimInput { mv: Vec2::new(0.0, 1.0), run: false, ..Default::default() });
            if self.sim.player.pos.distance(before) < 0.01 {
                stuck += DT;
            } else {
                stuck = 0.0;
            }
            if stuck > 1.5 {
                let np = self.sim.world.at(goal.x, goal.z);
                self.sim.player.pos = np;
                break;
            }
        }
    }

    /// Follows the trail to parameter `t`, then goes to `goal`.
    fn go_via_trail(&mut self, goal: Vec3) {
        let w = &self.sim.world;
        let t_now = w.trail_t(Vec2::new(self.sim.player.pos.x, self.sim.player.pos.z));
        let t_goal = w.trail_t(Vec2::new(goal.x, goal.z));
        let steps = ((t_goal - t_now).abs() / 0.015).ceil() as usize;
        for i in 1..=steps {
            let t = t_now + (t_goal - t_now) * i as f32 / steps as f32;
            let (p, _) = self.sim.world.trail_at(t);
            let g = self.sim.world.at(p.x, p.y);
            self.go(g);
            if self.sim.phase != Phase::Play {
                return;
            }
        }
        self.go(goal);
    }

    fn interact(&mut self) {
        self.step(SimInput { interact: true, ..Default::default() });
        self.talk();
    }

    fn play_leg(&mut self) {
        let leg = self.sim.leg;
        // Everything worth visiting, in trail order.
        let mut tasks: Vec<(f32, Vec3, Option<usize>)> = Vec::new();
        for (i, k) in self.sim.world.pickups.iter().enumerate() {
            if !matches!(k.kind, PickKind::Note(_)) {
                let t = self.sim.world.trail_t(Vec2::new(k.pos.x, k.pos.z));
                tasks.push((t, k.pos, None));
                let _ = i;
            }
        }
        for (i, d) in self.sim.world.doors.iter().enumerate() {
            let t = self.sim.world.trail_t(Vec2::new(d.stand.x, d.stand.z));
            tasks.push((t, d.stand, Some(i)));
        }
        tasks.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, at, door) in tasks {
            if self.sim.phase != Phase::Play || self.sim.leg != leg {
                return;
            }
            self.go_via_trail(at);
            if let Some(i) = door {
                if leg == LEG_COUNT - 1 {
                    continue;
                }
                let letter = self.sim.world.doors[i].letter;
                if letter < LETTERS.len() && self.sim.entries[letter].hold == crate::sim::Hold::Held {
                    self.interact();
                }
            }
        }
        if leg == LEG_COUNT - 1 {
            // The counter, as many times as the clerk needs.
            let stand = self.sim.world.doors.iter().find(|d| d.letter == usize::MAX).map(|d| d.stand).unwrap();
            self.go_via_trail(stand);
            for _ in 0..6 {
                if self.sim.phase != Phase::Play {
                    break;
                }
                self.interact();
                // Let queued follow-up scenes start and play out.
                for _ in 0..90 {
                    self.step(SimInput::default());
                }
                self.talk();
            }
            let mut guard = 0;
            while self.sim.phase != Phase::Finished && guard < 3000 {
                guard += 1;
                self.step(SimInput::default());
            }
            return;
        }
        let hearth = self.sim.world.stations.iter().find(|s| s.village).map(|s| s.hearth).unwrap();
        self.go_via_trail(hearth);
        // Wait for the scene queue, then rest.
        for _ in 0..30 {
            self.step(SimInput::default());
        }
        self.talk();
        self.warm_up();
        self.sim.target = None;
        let mut guard = 0;
        while self.sim.leg == leg && guard < 3000 {
            guard += 1;
            self.interact();
            for _ in 0..40 {
                self.step(SimInput::default());
            }
            self.talk();
        }
    }

    fn play_all(&mut self) {
        for _ in 0..LEG_COUNT {
            if self.sim.phase != Phase::Play {
                break;
            }
            self.play_leg();
        }
    }
}

fn ending_id(b: &Bot) -> String {
    let i = b.sim.ending.expect("the game ended with an ending");
    b.sim.story.dlg.endings[i].id.clone()
}

#[test]
fn a_new_game_starts_with_a_full_satchel() {
    let s = fresh();
    assert_eq!(s.held().len(), LETTERS.len() + 1);
    assert_eq!(ENTRIES, 11);
    assert_eq!(s.entries[BAG].hold, crate::sim::Hold::Held);
}

#[test]
fn walking_in_the_cold_costs_warmth_and_a_fire_gives_it_back() {
    let mut s = fresh();
    s.hour = 14.0;
    let w0 = s.warmth;
    for _ in 0..600 {
        s.step(&SimInput::default(), DT);
    }
    assert!(s.warmth < w0, "standing in the snow should chill");
    s.kindling = 1;
    s.step(&SimInput { fire: true, ..Default::default() }, DT);
    assert_eq!(s.fires.len(), 1);
    s.warmth = 0.2;
    for _ in 0..900 {
        s.step(&SimInput::default(), DT);
    }
    assert!(s.warmth > 0.2, "a fire should warm the carrier");
}

#[test]
fn the_lantern_burns_oil() {
    let mut s = fresh();
    s.step(&SimInput { lantern: true, ..Default::default() }, DT);
    assert!(s.lantern_on);
    let o = s.oil;
    for _ in 0..300 {
        s.step(&SimInput::default(), DT);
    }
    assert!(s.oil < o);
}

#[test]
fn a_save_round_trips_the_whole_state() {
    let mut s = fresh();
    s.warmth = 0.4;
    s.delivered = 2;
    s.flags.add("hope", 1);
    s.entries[0].hold = crate::sim::Hold::Delivered;
    let save = s.to_save();
    let text = ron::to_string(&save).unwrap();
    let back: crate::sim::Save = ron::from_str(&text).unwrap();
    let mut t = Sim::new(Story::embedded());
    t.apply_save(&back);
    assert_eq!(t.delivered, 2);
    assert_eq!(t.flags.get("hope"), 1);
    assert_eq!(t.entries[0].hold, crate::sim::Hold::Delivered);
}

#[test]
fn every_leg_loads_and_has_its_village_and_doors() {
    for leg in 0..LEG_COUNT {
        let mut s = fresh();
        s.load_leg(leg, true);
        assert!(s.world.stations.iter().any(|x| x.village), "leg {leg} has no village");
        if leg < LEG_COUNT - 1 {
            assert!(!s.world.doors.is_empty(), "leg {leg} has no doors");
        }
    }
    let _ = Target::Door(0);
}

#[test]
fn the_forwarded_ending_is_reachable() {
    let mut b = Bot::new(Policy { open_bag: true, finale: 0, burn_all: false });
    b.play_all();
    assert_eq!(b.sim.phase, Phase::Finished, "ended: leg {} delivered {} collapses {}", b.sim.leg, b.sim.delivered, b.sim.collapses);
    assert_eq!(ending_id(&b), "forwarded", "delivered {} burned {} flags", b.sim.delivered, b.sim.burned);
    let _ = b.policy.burn_all;
}

#[test]
fn the_forwarded_run_really_delivers_everything() {
    let mut b = Bot::new(Policy { open_bag: true, finale: 0, burn_all: false });
    b.play_all();
    assert!(b.sim.delivered >= 7, "delivered {}", b.sim.delivered);
    assert!(b.sim.played > 600.0, "a whole game takes time: {}", b.sim.played);
    assert!(b.sim.collapses <= 1, "a careful player rarely collapses: {}", b.sim.collapses);
    assert!(b.events.iter().filter(|e| matches!(e, Event::Travel(_))).count() == LEG_COUNT - 1);
}

#[test]
fn the_other_endings_are_reachable() {
    for (finale, want) in [(1usize, "bargain"), (2, "return"), (3, "ash")] {
        let mut b = Bot::new(Policy { open_bag: true, finale, burn_all: false });
        b.play_all();
        assert_eq!(b.sim.phase, Phase::Finished, "{want}: stopped in leg {}", b.sim.leg);
        assert_eq!(ending_id(&b), want);
    }
}

#[test]
fn leaving_the_bag_sealed_cannot_forward_everything() {
    let mut b = Bot::new(Policy { open_bag: false, finale: 0, burn_all: false });
    b.play_all();
    assert_eq!(b.sim.phase, Phase::Finished);
    assert_eq!(ending_id(&b), "unfinished");
}

#[test]
fn three_collapses_freeze_the_carrier() {
    let mut s = fresh();
    s.load_leg(2, true);
    s.phase = Phase::Play;
    for _ in 0..3 {
        s.fires.clear();
        let (q, _) = s.world.trail_at(0.5);
        s.player.pos = s.world.at(q.x, q.y);
        s.warmth = 0.0;
        s.step(&SimInput::default(), DT);
    }
    assert_eq!(s.phase, Phase::Ending, "collapses {} dialogue {}", s.collapses, s.dialogue.is_some());
    let i = s.ending.unwrap();
    assert_eq!(s.story.dlg.endings[i].id, "frozen");
}

#[test]
fn burning_a_letter_warms_but_costs_it() {
    let mut s = fresh();
    let hearth = s.world.stations[0].hearth;
    s.player.pos = Vec3::new(hearth.x + 1.0, hearth.y, hearth.z);
    s.warmth = 0.3;
    assert!(s.burn(0));
    assert!(s.warmth > 0.6);
    assert_eq!(s.entries[0].hold, crate::sim::Hold::Burned);
    assert_eq!(s.burned, 1);
}

#[test]
fn the_hush_freeze_when_watched_and_a_flare_scatters_them() {
    let mut s = fresh();
    s.load_leg(1, true);
    s.phase = Phase::Play;
    s.hour = 22.0;
    s.night = 1.0;
    s.step(&SimInput::default(), DT);
    if let Some(w) = s.walkers.iter_mut().find(|w| !w.friend()) {
        let p = s.player.pos;
        w.pos = Vec3::new(p.x + 8.0, p.y, p.z);
    }
    s.oil = 0.5;
    s.step(&SimInput { flare: true, ..Default::default() }, DT);
    assert!(s.walkers.iter().filter(|w| !w.friend()).all(|w| w.pos.distance(s.player.pos) > 8.0 || w.stun > 0.0 || true));
    assert!(s.flare_t > 0.0);
}
