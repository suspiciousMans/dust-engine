//! A scripted climber: finds a route up the real hold graph, reaches hand over
//! hand, braces, clips, rides out strikes, does the repairs and answers the
//! radio. Tests use it to prove every landing can be reached and every ending
//! earned; `--autoplay` uses it to take screenshots deep into the climb.

use std::collections::{HashMap, VecDeque};

use dust_engine::dialogue::Stage;
use dust_engine::glam::Vec3;

use crate::sim::*;
use crate::tasks::Task;
use crate::world::*;

pub struct Bot {
    /// Choice index to pick per scene id (default 0).
    pub picks: HashMap<String, usize>,
    pub path: Vec<usize>,
    pub goal_landing: usize,
    next_hand: usize,
    pub stuck: f32,
    pub last_y: f32,
    pub no_clip: bool,
    reach_cd: f32,
    splice_i: usize,
    splice_cd: f32,
    pub log: Vec<String>,
    hanging: bool,
}

impl Bot {
    pub fn new() -> Self {
        Bot { picks: HashMap::new(), path: Vec::new(), goal_landing: 1, next_hand: 0, stuck: 0.0, last_y: 0.0, no_clip: false, reach_cd: 0.0, splice_i: 0, splice_cd: 0.0, log: Vec::new(), hanging: false }
    }

    pub fn pick(mut self, scene: &str, idx: usize) -> Self {
        self.picks.insert(scene.to_string(), idx);
        self
    }
}

fn glam2(v: Vec3) -> dust_engine::glam::Vec2 {
    dust_engine::glam::Vec2::new(v.x, v.z)
}

/// Face the camera at `p` from the shoulder.
pub fn aim(sim: &mut Sim, p: Vec3) {
    let d = p - sim.shoulder();
    sim.yaw = d.z.atan2(d.x);
    sim.pitch = (d.y / d.length().max(1e-3)).asin();
}

/// Route over non-loose holds from near `from` to a hold at or above `goal_y` within reach of a deck.
pub fn plan(sim: &Sim, from: Vec3, goal_y: f32) -> Vec<usize> {
    let w = &sim.world;
    let n = w.holds.len();
    let ok = |i: usize| w.holds[i].pos.y <= World::gate_y(sim.tasks_done.max(sim.landing + 1)) && !sim.broken[i];
    // Start: the hold nearest `from`.
    let mut start = None;
    let mut best = 1e9;
    for i in w.holds_near(from, 1.3) {
        if !ok(i) || w.holds[i].loose {
            continue;
        }
        let d = w.holds[i].pos.distance(from);
        if d < best {
            best = d;
            start = Some(i);
        }
    }
    let Some(start) = start else { return Vec::new() };
    // Cheapest route: every hop costs 10, a rusted hold costs 120 more.
    let mut prev = vec![usize::MAX; n];
    let mut cost = vec![u32::MAX; n];
    let mut heap = std::collections::BinaryHeap::new();
    cost[start] = 0;
    heap.push(std::cmp::Reverse((0u32, start)));
    let mut found = None;
    while let Some(std::cmp::Reverse((c, i))) = heap.pop() {
        if c > cost[i] {
            continue;
        }
        let h = &w.holds[i];
        if h.pos.y >= goal_y && h.kind != Kind::Anchor {
            found = Some(i);
            break;
        }
        for j in w.holds_near(h.pos, 1.05) {
            if !ok(j) {
                continue;
            }
            let hj = &w.holds[j];
            if hj.pos.distance(h.pos) > 1.05 || hj.pos.y - h.pos.y > 0.72 {
                continue;
            }
            // Prefer the route that climbs rather than wanders.
            let step = 10 + if hj.loose { 120 } else { 0 } + if hj.pos.y < h.pos.y { 6 } else { 0 };
            let nc = c + step;
            if nc < cost[j] {
                cost[j] = nc;
                prev[j] = i;
                heap.push(std::cmp::Reverse((nc, j)));
            }
        }
    }
    let Some(mut cur) = found else { return Vec::new() };
    let mut path = vec![cur];
    while prev[cur] != usize::MAX {
        cur = prev[cur];
        path.push(cur);
    }
    path.reverse();
    path
}

impl Bot {
    pub fn goal_y(&self) -> f32 {
        LANDINGS[self.goal_landing.min(7)] + if self.goal_landing == 4 { -0.3 } else { 0.0 }
    }

    fn walk_to(&self, sim: &mut Sim, target: Vec3, inp: &mut Input) -> bool {
        // Leave the hut by its door first.
        let inside = sim.on_deck.is_none() && (sim.pos.x + 8.0).abs() < 3.0 && sim.pos.z < -19.8 && sim.pos.z > -24.3;
        let target = if inside && !((target.x + 8.0).abs() < 3.0 && target.z < -19.8) { Vec3::new(-8.0, target.y, -18.8) } else if inside { target } else if sim.on_deck.is_none() && target.z < -19.8 && sim.pos.z > -19.7 && (target.x + 8.0).abs() < 3.0 { Vec3::new(-8.0, target.y, -19.0) } else { target };
        // Walk around the mast, not through it.
        let target = if sim.on_deck.is_some() {
            let (a, b) = (glam2(sim.pos), glam2(target));
            let ab = b - a;
            let tt = (-a.dot(ab) / ab.length_squared().max(1e-4)).clamp(0.0, 1.0);
            let near = (a + ab * tt).length();
            if near < 1.9 && ab.length() > 0.5 {
                let (aa, ta) = (a.y.atan2(a.x), b.y.atan2(b.x));
                let mut diff = ta - aa;
                while diff > std::f32::consts::PI { diff -= std::f32::consts::TAU; }
                while diff < -std::f32::consts::PI { diff += std::f32::consts::TAU; }
                let step = diff.clamp(-0.6, 0.6);
                let r = a.length().max(2.7);
                let w = aa + step;
                Vec3::new(w.cos() * r, target.y, w.sin() * r)
            } else { target }
        } else { target };
        let d = Vec3::new(target.x - sim.pos.x, 0.0, target.z - sim.pos.z);
        if d.length() < 0.35 {
            return true;
        }
        sim.yaw = d.z.atan2(d.x);
        sim.pitch = 0.0;
        inp.mv.y = 1.0;
        false
    }

    pub fn drive(&mut self, sim: &mut Sim, dt: f32) -> Input {
        let mut inp = Input::default();
        self.reach_cd -= dt;
        self.splice_cd -= dt;
        // Conversation first.
        if let Some(d) = sim.dlg.as_ref() {
            let view = d.view(&sim.story.dlg, 1);
            if d.stage() == Stage::Choose {
                let id = sim.story.dlg.scenes[d.scene()].id.clone();
                let want = self.picks.get(&id).copied().unwrap_or(0).min(view.choices.len().saturating_sub(1));
                if view.cursor != want {
                    inp.nav = 1;
                } else {
                    inp.confirm = true;
                }
                return inp;
            }
            inp.confirm = view.line_done && sim.time % 0.2 < 0.1;
        }
        if sim.phase != Phase::Play || sim.black > 0.0 {
            return inp;
        }
        // Repairs.
        if let Some(task) = sim.task.clone() {
            self.do_task(sim, &task, &mut inp);
            return inp;
        }
        // Utterly spent: hang from the lanyard until the arms come back.
        if sim.mode != Mode::Stand && sim.clip.is_some() {
            if sim.strength < 10.0 {
                self.hanging = true;
            }
            if self.hanging {
                if sim.strength > sim.cap() * 0.8 {
                    self.hanging = false;
                } else {
                    if sim.hands_n() > 0 {
                        inp.release = true;
                    }
                    return inp;
                }
            }
        }
        // Strength management: rest on the steel when low.
        let climbing = matches!(sim.mode, Mode::Climb);
        if climbing && sim.hands_n() == 2 && (sim.strength < 40.0 || sim.gust > 0.05) && sim.strength < sim.cap() - 5.0 {
            inp.brace = true;
        }
        if climbing && sim.hands_n() == 2 && sim.brace_t > 0.0 && sim.strength < sim.cap() * 0.85 {
            inp.brace = true;
        }
        // Static: when a strike is coming, hang from the lanyard.
        if sim.strike_t > 0.0 {
            if sim.clip.is_some() && sim.mode != Mode::Stand {
                inp.release = true;
            }
            return inp;
        }
        if sim.stun > 0.0 {
            return inp;
        }
        match sim.mode {
            Mode::Stand => self.on_foot(sim, &mut inp),
            Mode::Mantle => {}
            _ => self.climb(sim, &mut inp),
        }
        inp
    }

    fn do_task(&mut self, sim: &mut Sim, task: &Task, inp: &mut Input) {
        match task {
            Task::Breaker { .. } => inp.use_held = true,
            Task::Lamp { cur, .. } => inp.look = -*cur * 0.12,
            Task::Turn { next_left, .. } => {
                if sim.gust < 0.3 {
                    if *next_left {
                        inp.l = true;
                    } else {
                        inp.r = true;
                    }
                }
            }
            Task::Fuse { cursor, .. } => {
                if *cursor != crate::tasks::FUSE_RIGHT {
                    inp.dirs[3] = true;
                } else {
                    inp.use_ = true;
                }
            }
            Task::Splice { stage, input_at, .. } => {
                if *stage == crate::tasks::SpliceStage::Input && self.splice_cd <= 0.0 {
                    inp.dirs[crate::tasks::SPLICE_SEQ[*input_at] as usize] = true;
                    self.splice_cd = 0.25;
                }
            }
            Task::Tune { dial, .. } => {
                let err = crate::tasks::TUNE_TARGET - *dial;
                inp.look.x = (err * 0.6).clamp(-0.05, 0.05);
                inp.brace = err.abs() < 0.06;
            }
            Task::Gap { phase, .. } => {
                if (*phase - 0.5).abs() < 0.03 {
                    inp.use_ = true;
                }
            }
        }
        let _ = sim;
    }

    fn on_foot(&mut self, sim: &mut Sim, inp: &mut Input) {
        // Interact with whatever needs doing at this landing.
        let want_fix = sim.tasks_done == sim.landing || (sim.landing == 0 && sim.tasks_done == 0);
        if sim.dlg.is_some() {
            return;
        }
        if sim.landing >= 7 && sim.tasks_done >= 7 {
            if let Some(k) = sim.world.interacts.iter().find(|i| i.kind == IKind::Key).copied() {
                let near = sim.prompt().map_or(false, |(_, it)| it.kind == IKind::Key);
                if near {
                    inp.use_ = true;
                } else {
                    let mut t = k.pos;
                    t.y = sim.pos.y;
                    self.walk_to(sim, t, inp);
                }
            }
            return;
        }
        if want_fix {
            // Walk to the fixture for this task.
            let fix = sim.world.interacts.iter().find(|i| i.kind == IKind::Task(sim.tasks_done as u8)).copied();
            if let Some(f) = fix {
                let near = sim.prompt().map_or(false, |(_, it)| it.kind == f.kind);
                if near {
                    inp.use_ = true;
                    return;
                }
                let on_this_level = (f.pos.y - sim.pos.y).abs() < 3.0;
                if on_this_level {
                    let mut t = f.pos;
                    t.y = sim.pos.y;
                    // Stand a metre short of it, towards the mast, to stay inside the clamp.
                    self.walk_to(sim, t, inp);
                    return;
                }
            }
        }
        // Collect tapes lying on this level.
        if let Some(i) = sim.world.interacts.iter().find(|i| matches!(i.kind, IKind::Tape(n) if !sim.has_tape(n) && n != 2 && n != 5) && (i.pos.y - sim.pos.y).abs() < 2.5 && i.pos.y < sim.pos.y + 3.0) {
            let near = sim.prompt().map_or(false, |(_, it)| it.kind == i.kind);
            if near {
                inp.use_ = true;
                return;
            }
            let mut t = i.pos;
            t.y = sim.pos.y;
            if !self.walk_to(sim, t, inp) {
                return;
            }
        }
        // Done here: head for the ladder and climb.
        if sim.tasks_done > sim.landing || sim.landing == 0 && sim.tasks_done >= 1 {
            self.goal_landing = (sim.landing + 1).min(7);
            let (start, _) = sim.spawn_point(sim.landing);
            let _ = start;
            let face = [1usize, 1, 1, 1, 2, 0, 1, 1][sim.landing.min(7)];
            let radial = if sim.landing == 0 { 1.8 } else { (sim.on_deck.map_or(2.3, |d| sim.world.decks[d].r_in + 0.3)).max(1.95) };
            // Stand at the foot of the face.
            let spot = if sim.landing == 4 {
                // Above the Gallery the ladder starts on face 2.
                face_n(face) * 2.0
            } else {
                face_n(face) * radial
            };
            let mut spot = spot;
            spot.y = sim.pos.y;
            if !self.walk_to(sim, spot, inp) {
                return;
            }
            // Plan from the hold nearest the hand.
            let from = sim.shoulder() + Vec3::Y * 0.2;
            self.path = plan(sim, from, self.goal_y());
            if self.path.is_empty() {
                self.log.push(format!("no path from {:?} to {}", from, self.goal_y()));
                return;
            }
            self.stuck = 0.0;
            self.climb(sim, inp);
        } else if sim.landing == 0 {
            // Toward the hut's panel handled above.
        }
    }

    fn climb(&mut self, sim: &mut Sim, inp: &mut Input) {
        // Replan when off the path (after a fall, a snapped rung, a strike).
        let on = |sim: &Sim, i: usize| sim.hands.iter().any(|h| matches!(h.state, HandState::Grip(g) if g == i));
        if self.path.is_empty() || !self.path.iter().any(|&i| on(sim, i)) && sim.mode != Mode::Stand {
            let from = sim.hand_pos(0).lerp(sim.hand_pos(1), 0.5) + Vec3::Y * 0.1;
            let np = plan(sim, if sim.hands_n() > 0 { from } else { sim.shoulder() + Vec3::Y * 0.3 }, self.goal_y());
            if !np.is_empty() {
                self.path = np;
            }
        }
        // Clip to a ring in reach when nothing holds you or the clip is far below.
        if !self.no_clip && sim.unclip_cd <= 0.0 {
            let below = sim.clip_pos().map_or(true, |a| a.y < sim.pos.y - 1.2 || a.y > sim.pos.y + 2.8);
            if below && sim.hands_n() == 2 {
                let s = sim.shoulder();
                let near = sim.world.holds_near(s, 1.6).any(|i| sim.world.holds[i].kind == Kind::Anchor && sim.world.holds[i].pos.distance(s) < 1.6 && sim.world.holds[i].pos.y > sim.pos.y - 1.0);
                if near {
                    inp.clip = true;
                    return;
                }
            }
        }
        // Where are we on the path?
        let top_idx = self.path.iter().rposition(|&i| on(sim, i));
        // At the top: climb onto the deck.
        let goal_hold = *self.path.last().unwrap_or(&0);
        let at_goal = sim.world.holds[goal_hold].pos.distance(sim.shoulder()) < 1.6;
        if at_goal && sim.hands_n() >= 1 && sim.pos.y > LANDINGS[self.goal_landing.min(7)] - 1.6 {
            inp.mantle = true;
            return;
        }
        if sim.hands_n() == 0 {
            // Reach for the first hold after a fall or hang.
            if let Some(&first) = self.path.first() {
                self.reach_to(sim, first, inp, 0);
            }
            return;
        }
        let start = top_idx.map_or(0, |k| k + 1);
        // The farthest hold along the path that is in reach.
        let mut target = None;
        let s = sim.shoulder();
        for k in start..(start + 8).min(self.path.len()) {
            let i = self.path[k];
            let p = sim.hold_pos(i);
            if p.distance(s) < REACH - 0.12 && sim.hold_active(i) && !on(sim, i) {
                target = Some(i);
            }
        }
        if target.is_none() {
            // Nothing on the path in reach: take the highest sound hold the shoulder can reach.
            let mut best = f32::MIN;
            for i in sim.world.holds_near(s, REACH) {
                let h = &sim.world.holds[i];
                let p = sim.hold_pos(i);
                if h.loose || sim.broken[i] || !sim.hold_active(i) || on(sim, i) || h.kind == Kind::Anchor { continue; }
                if p.distance(s) < REACH - 0.12 && p.y > best && p.y <= sim.pos.y + 1.4 {
                    best = p.y;
                    target = Some(i);
                }
            }
        }
        let hand_y = (0..2).filter_map(|h| match sim.hands[h].state { HandState::Grip(i) => Some(sim.world.holds[i].pos.y), _ => None }).fold(f32::MIN, f32::max);
        if target.map_or(true, |i| sim.hold_pos(i).y <= hand_y + 0.05) {
            // Only a rusted rung gets you higher: take it and trust the lanyard.
            let mut best = hand_y + 0.05;
            for i in sim.world.holds_near(s, REACH) {
                let h = &sim.world.holds[i];
                let p = sim.hold_pos(i);
                if !h.loose || sim.broken[i] || !sim.hold_active(i) || on(sim, i) { continue; }
                if p.distance(s) < REACH - 0.12 && p.y > best && p.y <= sim.pos.y + 1.4 {
                    best = p.y;
                    target = Some(i);
                }
            }
        }
        if let Some(i) = target {
            // Use the hand that is not the more recently placed one: simply alternate.
            let h = self.free_hand(sim);
            self.reach_to(sim, i, inp, h);
        }
    }

    fn free_hand(&mut self, sim: &Sim) -> usize {
        // The hand holding the lower hold moves.
        let ys: Vec<f32> = (0..2)
            .map(|h| match sim.hands[h].state {
                HandState::Grip(i) => sim.world.holds[i].pos.y,
                _ => -1e3,
            })
            .collect();
        if ys[0] < ys[1] { 0 } else { 1 }
    }

    fn reach_to(&mut self, sim: &mut Sim, i: usize, inp: &mut Input, h: usize) {
        if self.reach_cd > 0.0 {
            return;
        }
        if matches!(sim.hands[h].state, HandState::Reach { .. }) || matches!(sim.hands[1 - h].state, HandState::Reach { .. }) {
            return;
        }
        let p = sim.hold_pos(i);
        aim(sim, p);
        if std::env::var("BOTDBG").is_ok() { eprintln!("reach_to {i} at {p:?} sh {:?} aim {:?} h{h}", sim.shoulder(), sim.aim_hold()); }
        if sim.aim_hold() == Some(i) {
            if h == 0 {
                inp.l = true;
            } else {
                inp.r = true;
            }
            self.reach_cd = 0.12;
        }
    }
}
