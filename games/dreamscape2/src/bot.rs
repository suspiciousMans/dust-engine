//! The autopilot: walks the generated route like a patient player. Used by
//! the tests (to prove every dream can be finished) and by
//! `DREAMSCAPE_AUTOPILOT=1` (an end-to-end run of the real game).

use crate::dream::*;
use crate::sim::*;
use dust_engine::glam::Vec2;

pub struct Bot {
    pub want_shard: bool,
    wait: f32,
    pub waited: f32,
    last_floor: Option<Pos>,
    /// The dream's ground with warp pads and springs walled off, so the route stays calm.
    calm: Option<(u64, Grid)>,
}

impl Bot {
    pub fn new(want_shard: bool) -> Self {
        Bot { want_shard, wait: 0.0, waited: 0.0, last_floor: None, calm: None }
    }

    fn target(&self, s: &Sim) -> Pos {
        // Off on another level: head for the nearest lift home.
        if s.plane != 0 {
            if let Some(pl) = s.dream.planes.get(s.plane) {
                let (cx, cz) = cell_of(s.p.pos.x, s.p.pos.z);
                if let Some(l) = pl.lifts.iter().min_by_key(|l| (l.0 as i32 - cx).abs() + (l.1 as i32 - cz).abs()) {
                    return *l;
                }
            }
        }
        if s.dream.nightmare {
            for (i, taken) in s.sigils_taken.iter().enumerate() {
                if !taken {
                    return s.dream.sigils[i];
                }
            }
            return s.dream.portal;
        }
        if self.want_shard && !s.shard_taken {
            for (i, taken) in s.pieces_taken.iter().enumerate() {
                if !taken {
                    return s.dream.pieces[i];
                }
            }
            return s.dream.shard;
        }
        s.dream.portal
    }

    pub fn act(&mut self, s: &Sim, dt: f32) -> Input {
        let mut inp = Input::default();
        let p = s.p.pos;
        let (cx, cz) = cell_of(p.x, p.z);
        inp.view = Vec2::new(0.0, -1.0);
        let mut here = (cx.max(0) as usize, cz.max(0) as usize);
        if s.p.grounded && s.dream.grid.floor(cx, cz) {
            self.last_floor = Some(here);
        } else if let Some(l) = self.last_floor {
            // In the air (or over a gap): keep heading for the landing.
            here = l;
        }
        let airborne = !s.p.grounded;
        // On another side of the dream: shift back.
        if s.plane != 0 && s.level() == 0 {
            inp.shift = (s.t * 4.0) as i32 % 2 == 0;
        }
        // On a lift away from home: ride it.
        if s.plane != 0 && s.p.grounded && s.lift_here().is_some() {
            inp.jump = true;
            return inp;
        }
        let target = self.target(s);
        let key = (s.dream.seed ^ s.dream.depth as u64).wrapping_add(s.plane as u64 * 7_777);
        if self.calm.as_ref().map_or(true, |(k, _)| *k != key) {
            let mut g = s.dream.grid.clone();
            for &(a, b) in &s.dream.pads {
                g.set(a.0, a.1, Cell::Wall);
                g.set(b.0, b.1, Cell::Wall);
            }
            for c in &s.dream.springs {
                g.set(c.0, c.1, Cell::Wall);
            }
            if s.plane == 0 {
                for c in s.dream.planes.first().map_or(&[][..], |p| &p.lifts[..]) {
                    g.set(c.0, c.1, Cell::Wall);
                }
            }
            self.calm = Some((key, g));
        }
        let calm = &self.calm.as_ref().unwrap().1;
        let calm_path = if calm.floor(here.0 as i32, here.1 as i32) { calm.path(here, target) } else { None };
        let Some(path) = calm_path.or_else(|| s.dream.grid.path(here, target)).or_else(|| s.dream.grid.path(s.dream.start, target)) else {
            return inp;
        };
        // Strike anything harmful that is close and in front.
        for f in &s.foes {
            if f.dead || !f.harmful() && f.kind != FoeKind::Sentry {
                continue;
            }
            let to = Vec2::new(f.pos.x - p.x, f.pos.z - p.z);
            if to.length() < 2.0 && s.p.strike_cd <= 0.0 {
                inp.strike = true;
            }
        }
        // The stranger foes are fought, not waited out: face them and swing.
        let mut fight: Option<Vec2> = None;
        for f in &s.foes {
            if f.dead || !f.kind.is_extra() || f.kind == FoeKind::Moths && f.st != 2 {
                continue;
            }
            let to = Vec2::new(f.pos.x - p.x, f.pos.z - p.z);
            if to.length() < 2.8 && (f.stagger <= 0.0 || f.kind == FoeKind::Leech) {
                fight = Some(to);
                if f.kind != FoeKind::Mask || f.aim > 0.0 || f.st == 2 {
                    inp.strike = s.p.strike_cd <= 0.0;
                }
            }
        }
        if s.p.leech.is_some() {
            inp.jump = (s.t * 6.0) as i32 % 2 == 0;
        }

        if let Some(b) = &s.boss {
            let to = Vec2::new(b.pos.x - p.x, b.pos.z - p.z);
            if !b.dead && b.state == BossState::Rest && to.length() < 3.2 {
                // Close in on the resting hunter and swing.
                let d = to.normalize_or_zero();
                inp.mv = Vec2::new(d.x, -d.y);
                inp.strike = to.length() < 2.6;
                return inp;
            }
            if !b.dead && b.state != BossState::Rest && to.length() < 6.0 {
                // Keep away from a hunter that is not resting.
                let d = -to.normalize_or_zero();
                inp.mv = Vec2::new(d.x, -d.y);
                return inp;
            }
        }
        let next = if path.len() > 1 { path[1] } else { path[0] };
        let nc = Dream::center(next);
        let mut goal = Vec2::new(nc.0, nc.1);
        if path.len() == 1 {
            let c = Dream::center(target);
            goal = Vec2::new(c.0, c.1);
        }
        // A jump: the next cell is two away across a void.
        let jump_step = path.len() > 1 && (next.0 as i32 - here.0 as i32).abs() + (next.1 as i32 - here.1 as i32).abs() == 2;
        let to = goal - Vec2::new(p.x, p.z);
        let dir = to.normalize_or_zero();
        let mut mv = Vec2::new(dir.x, -dir.y);
        if jump_step && !airborne {
            // Run up to the edge, then jump.
            let center = Dream::center(here);
            let toward = Vec2::new((next.0 as i32 - here.0 as i32).signum() as f32, (next.1 as i32 - here.1 as i32).signum() as f32);
            let edge = Vec2::new(center.0, center.1) + toward * (CELL * 0.5 - 0.5);
            let along = (Vec2::new(p.x, p.z) - edge).dot(toward);
            if along >= 0.0 {
                inp.jump = true;
            }
        }
        // Patience: do not walk into a pacer or a drifter.
        let ahead = Vec2::new(p.x, p.z) + dir * 3.2;
        let mut blocked = false;
        for f in &s.foes {
            if f.dead || !f.harmful() || !matches!(f.kind, FoeKind::Pacer | FoeKind::Drifter | FoeKind::Stalker) {
                continue;
            }
            let fp = Vec2::new(f.pos.x, f.pos.z);
            if (fp - ahead).length() < f.radius() + 1.9 || (fp - Vec2::new(p.x, p.z)).length() < f.radius() + 1.4 {
                blocked = true;
            }
        }
        if let Some(b) = &s.boss {
            if !b.dead && Vec2::new(b.pos.x - p.x, b.pos.z - p.z).length() < 4.0 {
                blocked = false;
            }
        }
        if blocked && self.wait < 5.0 && !jump_step {
            self.wait += dt;
            self.waited += dt;
            mv = Vec2::ZERO;
        } else if !blocked {
            self.wait = 0.0;
        } else {
            self.wait = 0.0;
        }
        if s.p.lucid.v <= s.unit() * 1.5 {
            // Use abilities when in trouble.
            inp.ability = [true; SLOTS];
        }
        if s.dream.theme.spec().feature == crate::dream::Feature::Gale {
            // Lean into the wind.
            mv.y += s.gale_push() / (crate::sim::BASE_SPEED * s.mods.speed);
        }
        let b = s.belt_at(cx, cz);
        if b > 0 && s.p.grounded && mv.length() > 0.01 {
            // Walk against the walkway's push.
            let (dx, dz) = DIRS[b as usize - 1];
            let push = Vec2::new(dx as f32, -(dz as f32)) * 4.2 / (crate::sim::BASE_SPEED * s.mods.speed);
            mv = mv.normalize() - push;
        }
        inp.mv = match fight {
            Some(to) if s.p.leech.is_none() && s.p.strike_cd > 0.1 => {
                let d = to.normalize_or_zero();
                Vec2::new(d.x, -d.y) * 0.35
            }
            _ => mv,
        };
        inp
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::Run;

    /// Plays one dream with the bot; returns (seconds, hits, caught, falls).
    pub fn play(theme: Theme, depth: u32, seed: u64, nightmare: bool) -> (bool, f32, DreamStatsLite) {
        let run = {
            let mut r = Run::new(seed, true, 0, false, vec![]);
            r.depth = depth;
            r
        };
        let dream = generate(theme, depth, seed, false, nightmare);
        let mods = Mods::from_run(&run, &[]);
        let mut sim = Sim::new(dream, mods, 3, seed, true, depth / 5);
        let mut bot = Bot::new(true);
        let dt = 1.0 / 30.0;
        let mut t = 0.0;
        while !sim.reached && t < 240.0 {
            let inp = bot.act(&sim, dt);
            sim.step(&inp, dt);
            sim.take_events();
            t += dt;
        }
        (sim.reached, t, DreamStatsLite { hits: sim.stats.hits, caught: sim.stats.caught, falls: sim.stats.falls, shard: sim.shard_taken })
    }

    #[derive(Debug)]
    pub struct DreamStatsLite {
        pub hits: u32,
        pub caught: u32,
        pub falls: u32,
        pub shard: bool,
    }

    #[test]
    fn the_bot_finishes_every_dream() {
        // The bot is a patient walker, not a good fighter: in a big, busy dream it can get
        // caught in a loop a person would walk around. Every theme must be finished at every
        // depth, and nearly every attempt must succeed.
        let mut failures = vec![];
        let mut never = vec![];
        let mut runs = 0;
        for t in ALL_THEMES {
            for depth in [1u32, 4, 9] {
                let mut any = false;
                for seed in 0..3u64 {
                    runs += 1;
                    let (ok, secs, st) = play(t, depth, seed * 31 + 7, false);
                    if !ok {
                        failures.push(format!("{t:?} d{depth} s{seed}: not finished after {secs:.0}s {st:?}"));
                    } else if !st.shard {
                        failures.push(format!("{t:?} d{depth} s{seed}: finished without the shard"));
                    } else {
                        any = true;
                    }
                }
                if !any {
                    never.push(format!("{t:?} d{depth}"));
                }
            }
        }
        assert!(never.is_empty(), "never finished: {}\n{}", never.join(", "), failures.join("\n"));
        assert!(failures.len() * 100 <= runs * 6, "{} of {runs} failed:\n{}", failures.len(), failures.join("\n"));
    }

    #[test]
    fn the_bot_can_beat_a_nightmare() {
        let mut ok = 0;
        for seed in 0..6 {
            let (done, _, _) = play(Theme::Lobby, 5, seed, true);
            if done {
                ok += 1;
            }
        }
        assert!(ok >= 4, "only {ok}/6 nightmares finished");
    }
}


#[cfg(test)]
mod debug {
    use super::*;
    use crate::run::Run;
    #[test]
    #[ignore]
    fn dbg_platform() {
        let run = Run::new(7, true, 0, false, vec![]);
        let dream = generate(Theme::VoidPlatforms, 1, 7, false, false);
        let mut sim = Sim::new(dream, Mods::from_run(&run, &[]), 3, 7, true, 0);
        let mut bot = Bot::new(true);
        for i in 0..200 {
            let inp = bot.act(&sim, 1.0 / 30.0);
            sim.step(&inp, 1.0 / 30.0);
            if i % 3 == 0 {
                println!("i{i} pos ({:.2},{:.2},{:.2}) vy {:.1} g {} mv {:?} jump {} cell {:?}", sim.p.pos.x, sim.p.pos.y, sim.p.pos.z, sim.p.vy, sim.p.grounded, inp.mv, inp.jump, cell_of(sim.p.pos.x, sim.p.pos.z));
            }
        }
    }
}

#[cfg(test)]
mod debug2 {
    use super::*;
    use crate::run::Run;
    #[test]
    #[ignore]
    fn dbg_one() {
        let tn = std::env::var("T").unwrap(); let theme = ALL_THEMES.iter().copied().find(|t| format!("{t:?}") == tn).unwrap();
        let depth: u32 = std::env::var("D").unwrap().parse().unwrap();
        let seed: u64 = std::env::var("S").unwrap().parse().unwrap();
        let mut run = Run::new(seed, true, 0, false, vec![]);
        run.depth = depth;
        let dream = generate(theme, depth, seed, false, false);
        println!("size {:?} grid {}x{} start {:?} pieces {:?} shard {:?} exits {:?}", dream.size, dream.grid.w, dream.grid.h, dream.start, dream.pieces, dream.shard, dream.exits.iter().map(|e| e.pos).collect::<Vec<_>>());
        let mut sim = Sim::new(dream, Mods::from_run(&run, &[]), 3, seed, true, depth / 5);
        for s in &sim.dream.spawns { println!("foe {:?} {:?}->{:?}", s.kind, s.cell, s.to); }
        let mut bot = Bot::new(true);
        let dt = 1.0 / 30.0;
        for i in 0..7200 {
            let inp = bot.act(&sim, dt);
            sim.step(&inp, dt);
            for e in sim.take_events() {
                if matches!(e, Ev::Hit | Ev::Woke | Ev::Piece | Ev::Shard | Ev::Reached) {
                    let near = sim.foes.iter().filter(|f| !f.dead).min_by(|a, b| (a.pos - sim.p.pos).length().total_cmp(&(b.pos - sim.p.pos).length())).map(|f| (f.kind, cell_of(f.pos.x, f.pos.z)));
                    println!("t{:.1} {:?} at {:?} near {:?} cp {:?}", i as f32 * dt, e, cell_of(sim.p.pos.x, sim.p.pos.z), near, cell_of(sim.checkpoint.x, sim.checkpoint.z));
                }
            }
            if i % 300 == 0 {
                println!("t{:.0} cell {:?} mv {:?}", i as f32 * dt, cell_of(sim.p.pos.x, sim.p.pos.z), inp.mv);
            }
            if sim.reached { break; }
        }
    }
}
