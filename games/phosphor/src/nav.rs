//! NAV mode simulation: a drifting rock belt, the beacon that reveals it,
//! and ships that follow a corridor of waypoints the player draws.
//! Everything here is pure logic (no drawing, no GL) so it can be tested.

use glam::Vec2;

use crate::rng::Rng;
use crate::story::Story;

pub const PLOT_W: f32 = 228.0;
pub const PLOT_H: f32 = 128.0;
/// The station (and its dock) sits on the right edge of the plot.
pub const STATION: Vec2 = Vec2::new(204.0, 64.0);
pub const DOCK_R: f32 = 7.0;
/// Seconds for the beacon sweep arm to go all the way round.
pub const SWEEP_PERIOD: f32 = 8.0;
const PULSE_SPEED: f32 = 95.0;
/// Seconds a revealed rock takes to fade back into the dark.
pub const AFTERGLOW: f32 = 5.5;
pub const MAX_ACTIVE_SHIPS: usize = 3;

#[derive(Clone, Debug)]
pub struct Rock {
    anchor: Vec2,
    orbit_r: f32,
    phase: f32,
    omega: f32,
    pub pos: Vec2,
    pub radius: f32,
    /// Per-vertex radius multipliers of the 8-sided outline.
    pub shape: [f32; 8],
    pub angle: f32,
    spin: f32,
    /// 1.0 the instant the beacon touches it, fading to 0.
    pub glow: f32,
}

impl Rock {
    pub fn outline(&self) -> [Vec2; 8] {
        let mut pts = [Vec2::ZERO; 8];
        for (i, p) in pts.iter_mut().enumerate() {
            let a = self.angle + i as f32 * std::f32::consts::TAU / 8.0;
            *p = self.pos + Vec2::new(a.cos(), a.sin()) * self.radius * self.shape[i];
        }
        pts
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShipState {
    /// Waiting at the gate or at the end of its corridor for further orders.
    Holding,
    Underway,
    Docked,
    Lost,
}

#[derive(Clone, Debug)]
pub struct Ship {
    pub callsign: String,
    pub skill: f32,
    pub nerve: f32,
    pub pos: Vec2,
    pub vel: Vec2,
    pub waypoints: Vec<Vec2>,
    /// Index of the waypoint being flown to.
    pub next: usize,
    pub state: ShipState,
    /// True once the corridor ends at the dock.
    pub locked: bool,
    /// Seconds since the ship reached a terminal state.
    pub gone_for: f32,
    wobble_phase: f32,
    age: f32,
}

impl Ship {
    pub fn heading(&self) -> Vec2 {
        if self.vel.length() > 0.2 {
            self.vel.normalize()
        } else {
            Vec2::X
        }
    }
    pub fn active(&self) -> bool {
        matches!(self.state, ShipState::Holding | ShipState::Underway)
    }
    pub fn age_secs(&self) -> f32 {
        self.age
    }
}

/// A contact with no transponder: shows for a few seconds, then is gone.
#[derive(Clone, Debug)]
pub struct Ghost {
    pub pos: Vec2,
    pub label: String,
    age: f32,
    life: f32,
    drift: Vec2,
}

impl Ghost {
    /// 0..1 visibility: fades up, flickers, fades out.
    pub fn alpha(&self) -> f32 {
        let t = (self.age / self.life).clamp(0.0, 1.0);
        let base = (t * 6.0).min(1.0) * ((1.0 - t) * 3.0).min(1.0);
        let flicker = if ((self.age * 11.0) as i32) % 5 == 0 {
            0.35
        } else {
            1.0
        };
        base * flicker
    }
}

#[derive(Clone, Debug)]
pub enum NavEvent {
    ShipArrived {
        callsign: String,
    },
    ShipHome {
        callsign: String,
        toll: u32,
    },
    ShipLost {
        callsign: String,
    },
    Pulse,
    /// The sweep arm passed its starting angle: the station's heartbeat.
    Beat,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub home: u32,
    pub lost: u32,
    pub credits: u32,
}

/// Numbers the night plan and the player's upgrades adjust.
#[derive(Clone, Copy, Debug)]
pub struct Tune {
    pub pulse_cooldown: f32,
    pub pulse_range: f32,
    pub sweep_range: f32,
    /// Seconds between arrivals (min, max).
    pub spawn_gap: (f32, f32),
    pub max_ships: usize,
    /// Ships cannot be lost (the guided first night).
    pub safe: bool,
    /// Multiplier on the gap between arrivals: above 1 is calmer.
    pub pace: f32,
}

impl Default for Tune {
    fn default() -> Self {
        Self {
            pulse_cooldown: 5.0,
            pulse_range: 150.0,
            sweep_range: 190.0,
            spawn_gap: (20.0, 30.0),
            max_ships: MAX_ACTIVE_SHIPS,
            safe: false,
            pace: 1.0,
        }
    }
}

pub struct Nav {
    pub tune: Tune,
    pub rocks: Vec<Rock>,
    pub ships: Vec<Ship>,
    pub ghosts: Vec<Ghost>,
    pub selected: Option<usize>,
    pub time: f32,
    pub sweep: f32,
    /// Radius of the manual beacon pulse ring, while it is expanding.
    pub pulse: Option<f32>,
    pub pulse_cooldown: f32,
    pub stats: Stats,
    /// Callsigns of echoes: they dock, but pay nothing.
    pub echoes: Vec<String>,
    rng: Rng,
    spawn_in: f32,
    next_pilot: usize,
}

pub fn wrap_angle(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    (a + std::f32::consts::PI).rem_euclid(t) - std::f32::consts::PI
}

impl Nav {
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let rocks = Self::make_belt(&mut rng);
        Self {
            tune: Tune::default(),
            rocks,
            ships: Vec::new(),
            ghosts: Vec::new(),
            echoes: Vec::new(),
            selected: None,
            time: 0.0,
            sweep: 0.0,
            pulse: None,
            pulse_cooldown: 0.0,
            stats: Stats::default(),
            rng,
            spawn_in: 2.0,
            next_pilot: 0,
        }
    }

    fn make_belt(rng: &mut Rng) -> Vec<Rock> {
        let mut rocks: Vec<Rock> = Vec::new();
        let mut tries = 0;
        while rocks.len() < 22 && tries < 4000 {
            tries += 1;
            let anchor = Vec2::new(rng.range(58.0, 172.0), rng.range(8.0, PLOT_H - 8.0));
            if anchor.distance(STATION) < 40.0 {
                continue;
            }
            if rocks.iter().any(|r| r.anchor.distance(anchor) < 27.0) {
                continue;
            }
            let mut shape = [1.0; 8];
            for s in &mut shape {
                *s = rng.range(0.72, 1.15);
            }
            let omega = rng.range(0.07, 0.22) * if rng.f32() < 0.5 { -1.0 } else { 1.0 };
            let phase = rng.range(0.0, std::f32::consts::TAU);
            let orbit_r = rng.range(3.0, 8.0);
            rocks.push(Rock {
                anchor,
                orbit_r,
                phase,
                omega,
                pos: anchor + Vec2::new(phase.cos(), phase.sin()) * orbit_r,
                radius: rng.range(2.8, 6.0),
                shape,
                angle: rng.range(0.0, 6.28),
                spin: rng.range(-0.6, 0.6),
                glow: 0.0,
            });
        }
        rocks
    }

    /// Adds a transponder-less contact that drifts for `life` seconds.
    pub fn spawn_ghost(&mut self, label: &str, pos: Vec2, drift: Vec2, life: f32) {
        self.ghosts.push(Ghost {
            pos,
            label: label.to_string(),
            age: 0.0,
            life: life.max(0.5),
            drift,
        });
    }

    /// Position of the rock the beacon touched most recently (where a ghost likes to hide).
    pub fn freshest_rock(&self) -> Option<Vec2> {
        self.rocks
            .iter()
            .filter(|r| r.glow > 0.0)
            .max_by(|a, b| a.glow.total_cmp(&b.glow))
            .map(|r| r.pos)
    }

    pub fn fire_pulse(&mut self) -> bool {
        if self.pulse_cooldown > 0.0 || self.pulse.is_some() {
            return false;
        }
        self.pulse = Some(0.0);
        self.pulse_cooldown = self.tune.pulse_cooldown;
        true
    }

    pub fn selected_ship(&self) -> Option<&Ship> {
        self.selected.and_then(|i| self.ships.get(i))
    }

    /// Selects the active ship nearest `p` within `radius`; true if it changed the selection.
    pub fn select_near(&mut self, p: Vec2, radius: f32) -> bool {
        let best = self
            .ships
            .iter()
            .enumerate()
            .filter(|(_, s)| s.active() && s.pos.distance(p) <= radius)
            .min_by(|a, b| a.1.pos.distance(p).total_cmp(&b.1.pos.distance(p)))
            .map(|(i, _)| i);
        match best {
            Some(i) if self.selected != Some(i) => {
                self.selected = Some(i);
                true
            }
            _ => false,
        }
    }

    pub fn cycle_selection(&mut self) {
        let n = self.ships.len();
        if n == 0 {
            self.selected = None;
            return;
        }
        let start = self.selected.map_or(0, |s| s + 1);
        for k in 0..n {
            let i = (start + k) % n;
            if self.ships[i].active() {
                self.selected = Some(i);
                return;
            }
        }
        self.selected = None;
    }

    /// Adds a waypoint to the selected ship's corridor. Clicking the dock
    /// snaps to it and locks the corridor. Returns false if nothing was added.
    pub fn add_waypoint(&mut self, p: Vec2) -> bool {
        let Some(i) = self.selected else { return false };
        let Some(ship) = self.ships.get_mut(i) else {
            return false;
        };
        if !ship.active() || ship.locked {
            return false;
        }
        let p = p.clamp(Vec2::ZERO, Vec2::new(PLOT_W, PLOT_H));
        if p.distance(STATION) <= DOCK_R + 5.0 {
            ship.waypoints.push(STATION);
            ship.locked = true;
        } else {
            ship.waypoints.push(p);
        }
        true
    }

    pub fn undo_waypoint(&mut self) -> bool {
        let Some(i) = self.selected else { return false };
        let Some(ship) = self.ships.get_mut(i) else {
            return false;
        };
        if !ship.active() || ship.waypoints.len() <= ship.next {
            return false;
        }
        ship.waypoints.pop();
        ship.locked = false;
        true
    }

    /// Holds the next ordinary arrival back for `secs` from now.
    pub fn delay_spawn(&mut self, secs: f32) {
        self.spawn_in = secs;
    }

    pub fn spawn_ship(&mut self, story: &Story) -> Option<usize> {
        let regulars = story.regulars();
        let pilot = (*regulars[self.next_pilot % regulars.len()]).clone();
        self.next_pilot += 1;
        self.spawn_named(&pilot.callsign, pilot.skill, pilot.nerve)
    }

    /// Brings in a specific ship (used for scripted arrivals).
    pub fn spawn_named(&mut self, callsign: &str, skill: f32, nerve: f32) -> Option<usize> {
        let y = self.rng.range(14.0, PLOT_H - 14.0);
        let ship = Ship {
            callsign: callsign.to_string(),
            skill,
            nerve,
            pos: Vec2::new(1.0, y),
            vel: Vec2::new(4.0, 0.0),
            waypoints: Vec::new(),
            next: 0,
            state: ShipState::Holding,
            locked: false,
            gone_for: 0.0,
            wobble_phase: self.rng.range(0.0, 6.28),
            age: 0.0,
        };
        self.ships.push(ship);
        let idx = self.ships.len() - 1;
        if self.selected.is_none_or(|s| !self.ships[s].active()) {
            self.selected = Some(idx);
        }
        Some(idx)
    }

    /// Advances the simulation by `dt` seconds and returns what happened.
    pub fn update(&mut self, dt: f32, story: &Story, spawning: bool) -> Vec<NavEvent> {
        let mut events = Vec::new();
        self.time += dt;

        // Rocks drift on slow orbits and tumble; their glow fades like phosphor.
        for r in &mut self.rocks {
            r.phase += r.omega * dt;
            r.pos = r.anchor + Vec2::new(r.phase.cos(), r.phase.sin()) * r.orbit_r;
            r.angle += r.spin * dt;
            r.glow = (r.glow - dt / AFTERGLOW).max(0.0);
        }

        // Beacon sweep arm.
        let prev = self.sweep;
        self.sweep = (self.sweep + std::f32::consts::TAU / SWEEP_PERIOD * dt)
            .rem_euclid(std::f32::consts::TAU);
        if self.sweep < prev {
            events.push(NavEvent::Beat);
        }
        let swept = wrap_angle(self.sweep - prev).abs().max(0.0) + 0.05;
        for r in &mut self.rocks {
            let d = r.pos - STATION;
            if d.length() < self.tune.sweep_range
                && wrap_angle(d.y.atan2(d.x) - self.sweep).abs() < swept
            {
                r.glow = 1.0;
            }
        }

        // Manual pulse ring.
        self.pulse_cooldown = (self.pulse_cooldown - dt).max(0.0);
        if let Some(radius) = self.pulse {
            let next = radius + PULSE_SPEED * dt;
            for r in &mut self.rocks {
                let d = r.pos.distance(STATION);
                if d + r.radius >= radius - 3.0 && d - r.radius <= next + 3.0 {
                    r.glow = 1.0;
                }
            }
            self.pulse = (next < self.tune.pulse_range).then_some(next);
            if radius == 0.0 {
                events.push(NavEvent::Pulse);
            }
        }

        for g in &mut self.ghosts {
            g.age += dt;
            g.pos += g.drift * dt;
        }
        self.ghosts.retain(|g| g.age < g.life);

        // Traffic.
        if spawning {
            self.spawn_in -= dt;
        }
        let active = self.ships.iter().filter(|s| s.active()).count();
        if spawning && self.spawn_in <= 0.0 && active < self.tune.max_ships {
            self.spawn_in = self.rng.range(self.tune.spawn_gap.0, self.tune.spawn_gap.1)
                * self.tune.pace.max(0.1);
            if let Some(i) = self.spawn_ship(story) {
                events.push(NavEvent::ShipArrived {
                    callsign: self.ships[i].callsign.clone(),
                });
            }
        }

        let rocks = &self.rocks;
        let time = self.time;
        for ship in &mut self.ships {
            ship.age += dt;
            match ship.state {
                ShipState::Docked | ShipState::Lost => {
                    ship.gone_for += dt;
                    continue;
                }
                _ => {}
            }
            Self::fly(ship, rocks, dt, time);

            if ship.pos.distance(STATION) < DOCK_R && ship.locked {
                ship.state = ShipState::Docked;
                ship.vel = Vec2::ZERO;
                self.stats.home += 1;
                let toll = if self.echoes.iter().any(|e| *e == ship.callsign) {
                    0
                } else {
                    20 + (ship.skill * -20.0 + 20.0) as u32
                }; // rookies pay a little more; echoes pay nothing
                self.stats.credits += toll;
                events.push(NavEvent::ShipHome {
                    callsign: ship.callsign.clone(),
                    toll,
                });
            } else if !self.tune.safe
                && rocks
                    .iter()
                    .any(|r| r.pos.distance(ship.pos) < r.radius * 0.85 + 1.2)
            {
                ship.state = ShipState::Lost;
                ship.vel = Vec2::ZERO;
                self.stats.lost += 1;
                events.push(NavEvent::ShipLost {
                    callsign: ship.callsign.clone(),
                });
            }
        }

        // Fix selection after ships leave the plot.
        self.ships.retain(|s| s.active() || s.gone_for < 4.0);
        if self
            .selected
            .is_none_or(|s| self.ships.get(s).is_none_or(|sh| !sh.active()))
        {
            self.selected = self.ships.iter().position(|s| s.active());
        }
        events
    }

    fn fly(ship: &mut Ship, rocks: &[Rock], dt: f32, time: f32) {
        let cruise = 6.0 + 3.5 * ship.skill;
        let max_accel = 11.0;

        let mut desired = Vec2::ZERO;
        if ship.next < ship.waypoints.len() {
            let target = ship.waypoints[ship.next];
            let to = target - ship.pos;
            let dist = to.length();
            if dist < 3.5 {
                ship.next += 1;
            } else {
                // Unsteady pilots weave a little around the line they were given.
                let dir = to / dist;
                let perp = Vec2::new(-dir.y, dir.x);
                let weave = (time * 1.3 + ship.wobble_phase).sin() * (1.0 - ship.skill) * 0.45;
                let mut speed = cruise.min(dist * 2.0 + 1.0);
                // Nervous pilots slow down when something unseen might be ahead.
                let ahead = ship.pos + ship.heading() * 20.0;
                let spooked = rocks
                    .iter()
                    .any(|r| r.glow < 0.15 && r.pos.distance(ahead) < r.radius + 9.0);
                if spooked {
                    speed *= 1.0 - (1.0 - ship.nerve) * 0.65;
                }
                desired = (dir + perp * weave).normalize_or_zero() * speed;
                ship.state = ShipState::Underway;
            }
        }
        if ship.next >= ship.waypoints.len() && ship.state == ShipState::Underway {
            ship.state = ShipState::Holding;
        }

        let dv = desired - ship.vel;
        let step = max_accel * dt;
        ship.vel += if dv.length() > step {
            dv.normalize() * step
        } else {
            dv
        };
        if desired == Vec2::ZERO {
            ship.vel *= (1.0 - 0.8 * dt).max(0.0);
        }
        ship.pos += ship.vel * dt;
    }

    /// Plots a corridor for the selected ship the way a careful player would:
    /// the cheapest path to the dock that keeps clear of rocks *as they are
    /// right now* (Dijkstra over a 4 px grid). Used by the demo/autoplay mode
    /// and tests, and a natural base for an "auto-plot" station upgrade.
    pub fn auto_corridor(&mut self, known_only: bool) {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;

        let Some(i) = self.selected else { return };
        let start = self.ships[i].pos;
        const CELL: f32 = 4.0;
        let (gw, gh) = ((PLOT_W / CELL) as i32 + 1, (PLOT_H / CELL) as i32 + 1);
        let idx = |x: i32, y: i32| (y * gw + x) as usize;
        let center = |x: i32, y: i32| Vec2::new(x as f32 * CELL, y as f32 * CELL);

        // Per-cell step cost: 10 = free space, more near rocks, huge inside the safety margin.
        let mut cost = vec![10u32; (gw * gh) as usize];
        for y in 0..gh {
            for x in 0..gw {
                let p = center(x, y);
                for r in self.rocks.iter().filter(|r| !known_only || r.glow > 0.04) {
                    let gap = r
                        .pos
                        .distance(p)
                        .min(r.anchor.distance(p) - r.orbit_r * 0.5)
                        - r.radius;
                    if gap < 8.5 {
                        cost[idx(x, y)] += 4000;
                    } else if gap < 15.0 {
                        cost[idx(x, y)] += ((15.0 - gap) * 14.0) as u32;
                    }
                }
            }
        }
        let cell_of = |p: Vec2| {
            (
                (p.x / CELL).round().clamp(0.0, (gw - 1) as f32) as i32,
                (p.y / CELL).round().clamp(0.0, (gh - 1) as f32) as i32,
            )
        };
        let (sx, sy) = cell_of(start);
        let (tx, ty) = cell_of(STATION);
        let mut dist = vec![u32::MAX; (gw * gh) as usize];
        let mut from = vec![usize::MAX; (gw * gh) as usize];
        let mut heap = BinaryHeap::new();
        dist[idx(sx, sy)] = 0;
        heap.push(Reverse((0u32, sx, sy)));
        while let Some(Reverse((d, x, y))) = heap.pop() {
            if d > dist[idx(x, y)] {
                continue;
            }
            if (x, y) == (tx, ty) {
                break;
            }
            for (dx, dy) in [
                (-1, 0),
                (1, 0),
                (0, -1),
                (0, 1),
                (-1, -1),
                (1, -1),
                (-1, 1),
                (1, 1),
            ] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= gw || ny >= gh {
                    continue;
                }
                let step = if dx != 0 && dy != 0 { 14 } else { 10 };
                let nd = d + cost[idx(nx, ny)] * step / 10;
                if nd < dist[idx(nx, ny)] {
                    dist[idx(nx, ny)] = nd;
                    from[idx(nx, ny)] = idx(x, y);
                    heap.push(Reverse((nd, nx, ny)));
                }
            }
        }
        let mut path = Vec::new();
        let mut cur = idx(tx, ty);
        while cur != usize::MAX && cur != idx(sx, sy) {
            path.push(Vec2::new(
                (cur as i32 % gw) as f32 * CELL,
                (cur as i32 / gw) as f32 * CELL,
            ));
            cur = from[cur];
        }
        path.reverse();
        // Keep a waypoint roughly every 24 px; the last one is the dock.
        let mut last = start;
        for p in path {
            if p.distance(last) >= 24.0 && p.distance(STATION) > DOCK_R + 14.0 {
                self.add_waypoint(p);
                last = p;
            }
        }
        self.add_waypoint(STATION);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn story() -> Story {
        Story::builtin()
    }

    #[test]
    fn belt_is_reproducible_and_keeps_clear_of_station() {
        let a = Nav::new(7);
        let b = Nav::new(7);
        assert_eq!(a.rocks.len(), b.rocks.len());
        assert!(a.rocks.len() >= 13);
        for (x, y) in a.rocks.iter().zip(&b.rocks) {
            assert_eq!(x.pos, y.pos);
        }
        assert!(a.rocks.iter().all(|r| r.pos.distance(STATION) > 25.0));
    }

    #[test]
    fn rocks_drift_and_glow_fades() {
        let mut n = Nav::new(1);
        let p0 = n.rocks[0].pos;
        let d = p0 - STATION;
        // Park the sweep on the far side so only the fade is observed.
        n.sweep = wrap_angle(d.y.atan2(d.x) + std::f32::consts::PI);
        n.rocks[0].glow = 1.0;
        n.update(0.5, &story(), false);
        assert_ne!(n.rocks[0].pos, p0);
        assert!(
            n.rocks[0].glow < 0.95 && n.rocks[0].glow > 0.8,
            "glow {}",
            n.rocks[0].glow
        );
    }

    #[test]
    fn sweep_reveals_rocks_over_a_full_turn() {
        let mut n = Nav::new(3);
        let s = story();
        let mut seen = vec![false; n.rocks.len()];
        for _ in 0..(SWEEP_PERIOD * 30.0) as usize {
            n.update(1.0 / 30.0, &s, false);
            for (i, r) in n.rocks.iter().enumerate() {
                if r.glow > 0.99 {
                    seen[i] = true;
                }
            }
        }
        let frac = seen.iter().filter(|s| **s).count() as f32 / seen.len() as f32;
        assert!(frac > 0.9, "sweep only revealed {frac}");
    }

    #[test]
    fn pulse_has_cooldown_and_reveals() {
        let mut n = Nav::new(3);
        let s = story();
        assert!(n.fire_pulse());
        assert!(!n.fire_pulse());
        for _ in 0..120 {
            n.update(1.0 / 30.0, &s, false);
        }
        assert!(n.pulse.is_none());
        assert!(n.pulse_cooldown > 0.0);
    }

    #[test]
    fn ship_holds_without_orders_then_flies_and_docks() {
        let s = story();
        let mut n = Nav::new(1);
        n.rocks.clear();
        n.spawn_ship(&s);
        for _ in 0..60 {
            n.update(1.0 / 30.0, &s, false);
        }
        assert_eq!(n.ships[0].state, ShipState::Holding);
        n.auto_corridor(false);
        assert!(n.ships[0].locked);
        let mut home = false;
        for _ in 0..(60.0 * 30.0) as usize {
            for e in n.update(1.0 / 30.0, &s, false) {
                if matches!(e, NavEvent::ShipHome { .. }) {
                    home = true;
                }
            }
        }
        assert!(home, "ship never made it home");
        assert_eq!(n.stats.home, 1);
        assert!(n.stats.credits >= 20);
    }

    #[test]
    fn flying_straight_into_a_rock_loses_the_ship() {
        let s = story();
        let mut n = Nav::new(1);
        n.rocks.truncate(1);
        n.rocks[0].anchor = Vec2::new(100.0, 70.0);
        n.rocks[0].orbit_r = 0.0;
        n.rocks[0].radius = 6.0;
        n.spawn_ship(&s);
        n.ships[0].pos = Vec2::new(60.0, 70.0);
        n.add_waypoint(Vec2::new(150.0, 70.0));
        let mut lost = false;
        for _ in 0..(20.0 * 30.0) as usize {
            for e in n.update(1.0 / 30.0, &s, false) {
                if matches!(e, NavEvent::ShipLost { .. }) {
                    lost = true;
                }
            }
        }
        assert!(lost);
        assert_eq!(n.stats.lost, 1);
    }

    #[test]
    fn waypoints_can_be_undone_and_dock_locks_the_corridor() {
        let s = story();
        let mut n = Nav::new(1);
        n.spawn_ship(&s);
        assert!(n.add_waypoint(Vec2::new(50.0, 50.0)));
        assert!(n.add_waypoint(STATION + Vec2::new(-3.0, 2.0)));
        assert!(n.ships[0].locked);
        assert_eq!(*n.ships[0].waypoints.last().unwrap(), STATION);
        assert!(
            !n.add_waypoint(Vec2::new(10.0, 10.0)),
            "locked corridors take no more points"
        );
        assert!(n.undo_waypoint());
        assert!(!n.ships[0].locked);
    }

    #[test]
    fn traffic_spawns_up_to_the_limit() {
        let s = story();
        let mut n = Nav::new(5);
        for _ in 0..(300.0 * 10.0) as usize {
            n.update(0.1, &s, true);
            assert!(n.ships.iter().filter(|s| s.active()).count() <= n.tune.max_ships);
        }
        assert!(n.ships.len() + (n.stats.home + n.stats.lost) as usize >= 3);
    }
}

#[cfg(test)]
mod balance {
    use super::*;

    /// A careful (auto) player should get most ships home; a careless one should not.
    #[test]
    fn careful_play_mostly_succeeds() {
        let s = Story::builtin();
        let (mut home, mut lost) = (0, 0);
        for seed in 1..=12u64 {
            let mut n = Nav::new(seed);
            for step in 0..(240.0 * 30.0) as usize {
                for i in 0..n.ships.len() {
                    if n.ships[i].active()
                        && n.ships[i].waypoints.is_empty()
                        && n.ships[i].age_secs() > 1.0
                    {
                        n.selected = Some(i);
                        n.auto_corridor(false);
                    }
                }
                n.update(1.0 / 30.0, &s, true);
                let _ = step;
            }
            home += n.stats.home;
            lost += n.stats.lost;
        }
        println!("careful play: home {home} lost {lost}");
        assert!(
            home as f32 / (home + lost).max(1) as f32 > 0.75,
            "home {home} lost {lost}"
        );
    }

    /// Ignoring the rocks should be punished.
    #[test]
    fn careless_play_loses_ships() {
        let s = Story::builtin();
        let (mut home, mut lost) = (0, 0);
        for seed in 1..=12u64 {
            let mut n = Nav::new(seed);
            for _ in 0..(240.0 * 30.0) as usize {
                for i in 0..n.ships.len() {
                    if n.ships[i].active()
                        && n.ships[i].waypoints.is_empty()
                        && n.ships[i].age_secs() > 1.0
                    {
                        n.selected = Some(i);
                        n.add_waypoint(STATION);
                    }
                }
                n.update(1.0 / 30.0, &s, true);
            }
            home += n.stats.home;
            lost += n.stats.lost;
        }
        assert!(
            lost > home,
            "straight lines should usually fail: home {home} lost {lost}"
        );
    }
}
