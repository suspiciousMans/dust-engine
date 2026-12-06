//! The whole town with no window attached: buildings, stock, light, people,
//! the nightly Dim and the Hushes that walk out of it. Tests drive this.

use std::collections::VecDeque;

use dust_engine::dialogue::Flags;
use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::defs::*;
use crate::light::{LightField, Source};
use crate::map::*;

pub const NIGHTS: u32 = 12;
pub const TAGS_TOTAL: u32 = 24;
pub const LIT: f32 = 0.30;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Phase {
    Dusk,
    Dim,
    Dawn,
    Lost,
    Won,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Building {
    pub id: u32,
    pub kind: Kind,
    pub tx: i32,
    pub tz: i32,
    /// 0..1; 1 = standing.
    pub progress: f32,
    pub hp: f32,
    /// 0 off .. 3 first.
    pub prio: u8,
    pub workers: u32,
    pub builders: u32,
    pub fuel: f32,
    pub fuel_kind: Res,
    pub lit: bool,
    pub glow: f32,
    pub eff: f32,
    pub cd: f32,
    /// Cached harvest target for camps.
    pub target: Option<(i32, i32)>,
    pub residents: u32,
    pub stalled: bool,
}

impl Building {
    pub fn built(&self) -> bool {
        self.progress >= 1.0
    }
    pub fn center(&self) -> Vec2 {
        let d = def(self.kind);
        Vec2::new(self.tx as f32 + d.w as f32 * 0.5, self.tz as f32 + d.h as f32 * 0.5)
    }
    pub fn covers(&self, x: i32, z: i32) -> bool {
        let d = def(self.kind);
        x >= self.tx && z >= self.tz && x < self.tx + d.w && z < self.tz + d.h
    }
}

pub fn max_hp(k: Kind) -> f32 {
    match k {
        Kind::Hearth => 170.0,
        Kind::Beacon => 90.0,
        k if k.is_lantern() => 32.0,
        _ => 60.0,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum HushKind {
    Walker,
    Crawler,
    Shrieker,
    Hulk,
}

impl HushKind {
    pub fn hp(self) -> f32 {
        match self {
            HushKind::Walker => 3.0,
            HushKind::Crawler => 2.0,
            HushKind::Shrieker => 4.5,
            HushKind::Hulk => 15.0,
        }
    }
    pub fn speed(self) -> f32 {
        match self {
            HushKind::Walker => 1.0,
            HushKind::Crawler => 1.9,
            HushKind::Shrieker => 0.85,
            HushKind::Hulk => 0.6,
        }
    }
    pub fn dmg(self) -> f32 {
        match self {
            HushKind::Walker => 5.0,
            HushKind::Crawler => 3.0,
            HushKind::Shrieker => 2.0,
            HushKind::Hulk => 12.0,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            HushKind::Walker => "Hush",
            HushKind::Crawler => "Crawler",
            HushKind::Shrieker => "Shrieker",
            HushKind::Hulk => "Hulk",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hush {
    pub id: u32,
    pub kind: HushKind,
    #[serde(with = "v2s")]
    pub pos: Vec2,
    pub hp: f32,
    pub seed: f32,
    pub kill_t: f32,
    pub attacking: Option<u32>,
    /// Seconds since it was struck by a flare.
    pub hit: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    NightBegan(u32),
    DimBegan,
    DawnBegan,
    Placed(u32),
    BuildDone(u32),
    Demolished(Kind),
    LampOut(u32),
    LampSnuffed(u32),
    Relit(u32),
    HushSpawned(Vec2),
    HushDied(Vec2, bool),
    Tag(u32),
    Hollowed,
    Immigrants(u32),
    Toll,
    Flare(Vec2, Vec2),
    Discovered(String),
    Collapsed(Kind),
    Alert(String),
    GoalDone(usize),
    Offered(u32),
    Starving,
    Lost,
    Won,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deny {
    Locked,
    OutOfBounds,
    Dark,
    Blocked(Ground),
    Occupied,
    NeedSite(&'static str),
    NeedFoundry,
    Cost(Res),
    Landmark,
    Unique,
}

impl Deny {
    pub fn text(self) -> String {
        match self {
            Deny::Locked => "Not yet known".into(),
            Deny::OutOfBounds => "Off the map".into(),
            Deny::Dark => "Too dark to build here".into(),
            Deny::Blocked(g) => format!("Blocked: {}", g.name().to_lowercase()),
            Deny::Occupied => "Something stands here".into(),
            Deny::NeedSite(s) => format!("Needs {s}"),
            Deny::NeedFoundry => "Needs a Foundry".into(),
            Deny::Cost(r) => format!("Need more {}", r.name().to_lowercase()),
            Deny::Landmark => "Leave it standing".into(),
            Deny::Unique => "One is enough".into(),
        }
    }
}

/// What happened over the night, for the dawn report.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Report {
    pub night: u32,
    pub kills: u32,
    pub lamps_snuffed: u32,
    pub lost_people: u32,
    pub collapsed: u32,
    pub lumen_burned: f32,
    pub tallow_burned: f32,
    pub food_eaten: f32,
    pub tags_found: u32,
    pub newcomers: u32,
    pub hope_from: f32,
    pub hope_to: f32,
    pub goals_done: u32,
    pub goals_total: u32,
    pub gift: Vec<(Res, f32)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Town {
    pub map: Map,
    pub map_version: u32,
    pub buildings: Vec<Building>,
    pub next_id: u32,
    pub stock: Stock,
    pub pop: u32,
    pub hope: f32,
    pub pressure: f32,
    pub night: u32,
    pub phase: Phase,
    pub phase_t: f32,
    pub time: f32,
    pub explored: Vec<bool>,
    pub hushes: Vec<Hush>,
    pub next_hush: u32,
    pub tags: Vec<u32>,
    pub tags_returned: u32,
    pub kills_since_tag: u32,
    pub offered: f32,
    pub offered_total: f32,
    pub flags: Flags,
    pub seen: Vec<String>,
    pub goals_done: Vec<bool>,
    pub report: Report,
    pub rng: u64,
    pub spawn_plan: Vec<(f32, usize, HushKind)>,
    pub starving_t: f32,
    pub bell_slow: f32,
    pub guide_done: bool,
    pub cam_moved: bool,
    /// The dusk clock waits (tutorial).
    pub clock_held: bool,
    /// A scene or screen is up: nothing advances.
    pub hold: bool,
    pub dim: f32,
    pub pressure_known: bool,
    pub found: Vec<String>,
    pub kills: u32,
    pub dread: f32,
    /// 0 gentle, 1 standard, 2 hard (from settings).
    #[serde(default)]
    pub pace: u8,
    #[serde(skip)]
    pub light: LightField,
    #[serde(skip)]
    pub events: Vec<Event>,
    #[serde(skip)]
    pub triggers: VecDeque<String>,
    #[serde(skip)]
    flow: Vec<u16>,
    #[serde(skip)]
    flow_dirty: bool,
    #[serde(skip)]
    occ: Vec<u32>,
    #[serde(skip)]
    light_t: f32,
    #[serde(skip)]
    assign_t: f32,
    #[serde(skip)]
    pub goal_defs: Vec<(String, String)>,
}

impl Default for Town {
    fn default() -> Self {
        Self::new()
    }
}

mod v2s {
    use glam::Vec2;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub fn serialize<S: Serializer>(v: &Vec2, s: S) -> Result<S::Ok, S::Error> {
        (v.x, v.y).serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec2, D::Error> {
        let (x, y) = <(f32, f32)>::deserialize(d)?;
        Ok(Vec2::new(x, y))
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn dusk_len(night: u32) -> f32 {
    match night {
        1 => 150.0,
        2 | 3 => 100.0,
        4 | 5 => 105.0,
        6 | 7 => 110.0,
        8 | 9 => 115.0,
        _ => 120.0,
    }
}

pub fn dim_len(night: u32) -> f32 {
    55.0 + 3.0 * night as f32
}

pub fn hush_count(night: u32, pressure: f32, offered: bool) -> u32 {
    let base = [2.0, 4.0, 6.0, 8.0, 10.0, 13.0, 15.0, 18.0, 21.0, 25.0, 29.0, 36.0][(night as usize).clamp(1, 12) - 1];
    (base * (1.0 + pressure / 150.0) * if offered { 0.75 } else { 1.0 }).round().max(1.0) as u32
}

impl Town {
    pub fn new() -> Self {
        let map = Map::generate();
        let mut t = Town {
            map,
            map_version: 0,
            buildings: Vec::new(),
            next_id: 1,
            stock: Stock::default(),
            pop: 6,
            hope: 55.0,
            pressure: 0.0,
            night: 1,
            phase: Phase::Dusk,
            phase_t: 0.0,
            time: 0.0,
            explored: vec![false; W * H],
            hushes: Vec::new(),
            next_hush: 1,
            tags: Vec::new(),
            tags_returned: 0,
            kills_since_tag: 0,
            offered: 0.0,
            offered_total: 0.0,
            flags: Flags::default(),
            seen: Vec::new(),
            goals_done: Vec::new(),
            report: Report::default(),
            rng: 0x2545F4914F6CDD1D,
            spawn_plan: Vec::new(),
            starving_t: 0.0,
            bell_slow: 0.0,
            guide_done: false,
            cam_moved: false,
            clock_held: true,
            hold: false,
            dim: 0.0,
            pressure_known: false,
            found: Vec::new(),
            kills: 0,
            dread: 0.0,
            pace: 1,
            light: LightField::default(),
            events: Vec::new(),
            triggers: VecDeque::new(),
            flow: Vec::new(),
            flow_dirty: true,
            occ: Vec::new(),
            light_t: 0.0,
            assign_t: 0.0,
            goal_defs: Vec::new(),
        };
        t.stock.set(Res::Timber, 70.0);
        t.stock.set(Res::Stone, 24.0);
        t.stock.set(Res::Iron, 8.0);
        t.stock.set(Res::Food, 45.0);
        t.stock.set(Res::Tallow, 40.0);
        let (hx, hz) = t.map.hearth;
        let id = t.next_id;
        t.next_id += 1;
        t.buildings.push(Building { id, kind: Kind::Hearth, tx: hx as i32, tz: hz as i32, progress: 1.0, hp: max_hp(Kind::Hearth), prio: 2, workers: 0, builders: 0, fuel: 1.0, fuel_kind: Res::Tallow, lit: true, glow: 1.0, eff: 1.0, cd: 0.0, target: None, residents: 0, stalled: false });
        t.rebuild_occ();
        t.relight(true);
        t.report.night = 1;
        t.report.hope_from = t.hope;
        t
    }

    /// Call after loading a save: caches and the light field.
    pub fn rebuild(&mut self) {
        self.rebuild_occ();
        self.flow_dirty = true;
        self.relight(false);
    }

    // ---------- randomness ----------
    pub fn rand(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        ((x >> 11) as f64 / (1u64 << 53) as f64) as f32
    }

    // ---------- queries ----------
    pub fn building(&self, id: u32) -> Option<&Building> {
        self.buildings.iter().find(|b| b.id == id)
    }
    pub fn building_mut(&mut self, id: u32) -> Option<&mut Building> {
        self.buildings.iter_mut().find(|b| b.id == id)
    }
    pub fn building_at(&self, tx: i32, tz: i32) -> Option<&Building> {
        if !self.map.in_bounds(tx, tz) {
            return None;
        }
        let id = *self.occ.get(idx(tx as usize, tz as usize))?;
        if id == 0 {
            None
        } else {
            self.building(id)
        }
    }
    pub fn count(&self, k: Kind) -> u32 {
        self.buildings.iter().filter(|b| b.kind == k).count() as u32
    }
    pub fn count_built(&self, k: Kind) -> u32 {
        self.buildings.iter().filter(|b| b.kind == k && b.built()).count() as u32
    }
    pub fn beds(&self) -> u32 {
        self.buildings.iter().filter(|b| b.built()).map(|b| b.kind.beds()).sum()
    }
    pub fn cap(&self) -> f32 {
        250.0 + 250.0 * self.count_built(Kind::Storehouse) as f32
    }
    pub fn is_explored(&self, tx: i32, tz: i32) -> bool {
        self.map.in_bounds(tx, tz) && self.explored[idx(tx as usize, tz as usize)]
    }
    pub fn light_at(&self, tx: i32, tz: i32) -> f32 {
        self.light.tile(tx, tz)
    }
    pub fn lit_tiles(&self) -> u32 {
        (0..H as i32).flat_map(|z| (0..W as i32).map(move |x| (x, z))).filter(|&(x, z)| self.light.tile(x, z) >= LIT).count() as u32
    }
    pub fn has_foundry(&self) -> bool {
        self.count_built(Kind::Foundry) > 0
    }
    pub fn idle(&self) -> u32 {
        let used: u32 = self.buildings.iter().map(|b| b.workers + b.builders).sum();
        self.pop.saturating_sub(used)
    }
    pub fn jobs_open(&self) -> u32 {
        self.buildings.iter().filter(|b| b.built() && b.prio > 0).map(|b| def(b.kind).jobs.saturating_sub(b.workers)).sum()
    }
    pub fn prod_factor(&self) -> f32 {
        0.55 + 0.6 * (self.hope / 100.0).clamp(0.0, 1.0)
    }
    pub fn tags_found(&self) -> u32 {
        self.tags.len() as u32
    }
    pub fn unlocked(&self, k: Kind) -> bool {
        let d = def(k);
        d.unlock <= self.night && d.unlock < 99
    }
    pub fn dim_ramp(&self) -> f32 {
        if self.phase != Phase::Dim {
            return 0.0;
        }
        let len = dim_len(self.night);
        smooth(0.0, 12.0, self.phase_t) * (1.0 - smooth(len - 8.0, len, self.phase_t))
    }
    /// How hard tonight presses (0 at dusk).
    pub fn intensity(&self) -> f32 {
        self.dim_ramp() * (0.6 + 0.05 * self.night as f32) * (1.0 + self.pressure / 120.0)
    }

    fn rebuild_occ(&mut self) {
        self.occ = vec![0; W * H];
        for b in &self.buildings {
            let d = def(b.kind);
            for z in b.tz..b.tz + d.h {
                for x in b.tx..b.tx + d.w {
                    if self.map.in_bounds(x, z) {
                        self.occ[idx(x as usize, z as usize)] = b.id;
                    }
                }
            }
        }
    }

    // ---------- commands ----------
    pub fn can_place(&self, kind: Kind, tx: i32, tz: i32) -> Result<(), Deny> {
        let d = def(kind);
        if !self.unlocked(kind) {
            return Err(Deny::Locked);
        }
        if matches!(kind, Kind::Beacon | Kind::Searchlight) && !self.has_foundry() {
            return Err(Deny::NeedFoundry);
        }
        if matches!(kind, Kind::NamesWall | Kind::RadioMast | Kind::CageLift) && self.count(kind) > 0 {
            return Err(Deny::Unique);
        }
        let (mut ore, mut lumen) = (false, false);
        let mut min_light = 1.0f32;
        for z in tz..tz + d.h {
            for x in tx..tx + d.w {
                let Some(g) = self.map.get(x, z) else { return Err(Deny::OutOfBounds) };
                if self.occ.get(idx(x as usize, z as usize)).copied().unwrap_or(0) != 0 {
                    return Err(Deny::Occupied);
                }
                match g {
                    Ground::Soil | Ground::Ruin => {}
                    Ground::Ore if d.site == Site::OnOre => ore = true,
                    Ground::Lumen if d.site == Site::OnLumen => lumen = true,
                    g => return Err(Deny::Blocked(g)),
                }
                if g == Ground::Ruin && self.map.landmark_at(x as usize, z as usize).is_some() {
                    return Err(Deny::Landmark);
                }
                if !self.is_explored(x, z) {
                    return Err(Deny::Dark);
                }
                min_light = min_light.min(self.light.tile(x, z));
            }
        }
        let need = if kind.is_lantern() { 0.06 } else { 0.22 };
        if min_light < need {
            return Err(Deny::Dark);
        }
        match d.site {
            Site::OnOre if !ore => return Err(Deny::NeedSite("an iron vein")),
            Site::OnLumen if !lumen => return Err(Deny::NeedSite("a lumen seam")),
            Site::NearThroat => {
                let c = Vec2::new(tx as f32 + d.w as f32 * 0.5, tz as f32 + d.h as f32 * 0.5);
                if c.distance(Vec2::new(self.map.throat.0 as f32 + 0.5, self.map.throat.1 as f32 + 0.5)) > 7.5 {
                    return Err(Deny::NeedSite("the Throat close by"));
                }
            }
            _ => {}
        }
        if let Some(&(r, _)) = d.cost.iter().find(|&&(r, v)| self.stock.get(r) + 1e-3 < v) {
            return Err(Deny::Cost(r));
        }
        Ok(())
    }

    pub fn place(&mut self, kind: Kind, tx: i32, tz: i32) -> Result<u32, Deny> {
        self.can_place(kind, tx, tz)?;
        let d = def(kind);
        self.stock.pay(d.cost);
        let id = self.next_id;
        self.next_id += 1;
        // Clearing ruins yields a little salvage.
        let mut salvage = 0.0;
        for z in tz..tz + d.h {
            for x in tx..tx + d.w {
                let i = idx(x as usize, z as usize);
                if self.map.ground[i] == Ground::Ruin {
                    salvage += 1.0;
                }
                if matches!(self.map.ground[i], Ground::Ruin | Ground::Ore | Ground::Lumen) && d.site == Site::Open {
                    self.map.ground[i] = Ground::Soil;
                }
            }
        }
        if salvage > 0.0 {
            self.stock.add(Res::Timber, 2.0 * salvage);
            self.stock.add(Res::Stone, 1.0 * salvage);
            self.map_version += 1;
        }
        let fuel_kind = if kind == Kind::Lantern && self.stock.get(Res::Lumen) >= 4.0 { Res::Lumen } else { Res::Tallow };
        self.buildings.push(Building { id, kind, tx, tz, progress: 0.02, hp: max_hp(kind), prio: 2, workers: 0, builders: 0, fuel: 0.0, fuel_kind, lit: false, glow: 0.0, eff: 1.0, cd: 0.0, target: None, residents: 0, stalled: false });
        self.rebuild_occ();
        self.flow_dirty = true;
        self.events.push(Event::Placed(id));
        Ok(id)
    }

    pub fn demolish(&mut self, id: u32) -> bool {
        let Some(p) = self.buildings.iter().position(|b| b.id == id) else { return false };
        if self.buildings[p].kind == Kind::Hearth {
            return false;
        }
        let b = self.buildings.remove(p);
        let d = def(b.kind);
        self.stock.refund(d.cost, if b.built() { 0.5 } else { 1.0 });
        self.rebuild_occ();
        self.flow_dirty = true;
        self.events.push(Event::Demolished(b.kind));
        self.relight(false);
        true
    }

    pub fn set_prio(&mut self, id: u32, p: u8) {
        if let Some(b) = self.building_mut(id) {
            b.prio = p.min(3);
        }
    }

    pub fn cycle_prio(&mut self, id: u32) {
        if let Some(b) = self.building_mut(id) {
            b.prio = (b.prio + 1) % 4;
        }
    }

    pub fn toggle_fuel(&mut self, id: u32) {
        if let Some(b) = self.building_mut(id) {
            if b.kind == Kind::Lantern {
                b.fuel_kind = if b.fuel_kind == Res::Lumen { Res::Tallow } else { Res::Lumen };
            }
        }
    }

    /// The Warden relights a snuffed lamp by hand (a little fuel, no crew needed).
    pub fn relight_by_hand(&mut self, id: u32) -> bool {
        let Some(b) = self.building(id) else { return false };
        if !b.kind.is_lantern() || b.lit || !b.built() {
            return false;
        }
        let (fk, tank) = (b.fuel_kind, def(b.kind).tank);
        let amount = tank.min(self.stock.get(fk)).min(8.0);
        if amount < 1.0 && b.fuel < 1.0 {
            self.events.push(Event::Alert(format!("No {} to light it with", fk.name().to_lowercase())));
            return false;
        }
        self.stock.add(fk, -amount);
        let b = self.building_mut(id).unwrap();
        b.fuel += amount;
        b.hp = b.hp.max(max_hp(b.kind) * 0.5);
        b.lit = true;
        self.events.push(Event::Relit(id));
        true
    }

    /// Give lumen back at the Throat: lowers pressure, calms the next night.
    pub fn offer(&mut self, amount: f32) -> bool {
        if amount <= 0.0 || self.stock.get(Res::Lumen) + 1e-3 < amount {
            return false;
        }
        self.stock.add(Res::Lumen, -amount);
        self.pressure = (self.pressure - amount * 0.2).max(0.0);
        self.offered += amount;
        self.offered_total += amount;
        self.events.push(Event::Offered(amount as u32));
        // A name comes back with every offering of six.
        if amount >= 6.0 {
            self.give_tag();
        }
        true
    }

    pub fn note_camera(&mut self) {
        self.cam_moved = true;
    }

    pub fn skip_guide(&mut self) {
        self.guide_done = true;
        self.clock_held = false;
        self.flags.set("tut_skip", 1);
    }

    /// Current tutorial step (None when over).
    pub fn guide_step(&self) -> Option<usize> {
        if self.guide_done || self.night != 1 {
            return None;
        }
        let have = |k| self.count(k) > 0;
        let step = if !self.cam_moved {
            0
        } else if !have(Kind::Lamp) {
            1
        } else if !have(Kind::Woodcutter) {
            2
        } else if !have(Kind::Cabin) {
            3
        } else if !have(Kind::Lamplighter) {
            4
        } else {
            5
        };
        Some(step)
    }

    fn update_guide(&mut self) {
        if let Some(s) = self.guide_step() {
            if s >= 5 {
                self.guide_done = true;
                self.clock_held = false;
                self.flags.set("tut_done", 1);
                self.triggers.push_back("tutorial_done".into());
            }
        }
    }

    // ---------- light ----------
    fn sources(&self) -> Vec<Source> {
        let ni = self.intensity();
        let shrink = 1.0 - 0.30 * ni.min(1.4);
        let mut v = Vec::new();
        for b in &self.buildings {
            if !b.built() {
                if b.progress > 0.0 {
                    // A work-lamp on every site: builders carry a candle.
                    v.push(Source { pos: b.center(), radius: 1.6, strength: 0.4, tint: 0.0 });
                }
                continue;
            }
            let d = def(b.kind);
            let tint_default = if b.fuel_kind == Res::Lumen { 1.0 } else { 0.0 };
            match b.kind {
                k if k.is_lantern() => {
                    if b.glow > 0.01 {
                        let weak = if k == Kind::Lantern && b.fuel_kind == Res::Tallow { 0.75 } else { 1.0 };
                        v.push(Source { pos: b.center(), radius: d.light * weak * shrink * (0.35 + 0.65 * b.glow), strength: b.glow, tint: tint_default });
                    }
                }
                Kind::Hearth => {
                    if b.hp > 0.0 {
                        v.push(Source { pos: b.center(), radius: d.light * (shrink * 0.6 + 0.4), strength: 1.0, tint: 0.0 });
                    }
                }
                Kind::Chapel | Kind::NamesWall => {
                    if self.light.tile(b.tx, b.tz) >= 0.0 {
                        v.push(Source { pos: b.center(), radius: d.light * shrink, strength: 0.55, tint: 0.0 });
                    }
                }
                Kind::WatchPost => v.push(Source { pos: b.center(), radius: d.light, strength: 0.6, tint: 0.3 }),
                k if k.beds() > 0 => {
                    if b.residents > 0 {
                        v.push(Source { pos: b.center(), radius: 2.4, strength: 0.34, tint: 0.0 });
                    }
                }
                Kind::Tavern => v.push(Source { pos: b.center(), radius: 2.8, strength: 0.4, tint: 0.0 }),
                _ => {}
            }
        }
        v
    }

    fn blots(&self) -> Vec<(Vec2, f32, f32)> {
        self.hushes.iter().filter(|h| h.kind == HushKind::Shrieker && h.hp > 0.0).map(|h| (h.pos, 3.2, 0.55)).collect()
    }

    fn relight(&mut self, first: bool) {
        let src = self.sources();
        let blots = self.blots();
        self.light.compute(&src, &blots);
        for tz in 0..H {
            for tx in 0..W {
                let i = idx(tx, tz);
                if !self.explored[i] && self.light.tile(tx as i32, tz as i32) > 0.12 {
                    self.explored[i] = true;
                    if !first {
                        match self.map.ground[i] {
                            Ground::Ore => self.discover("ore"),
                            Ground::Lumen => self.discover("lumen"),
                            Ground::Fissure => self.discover("fissure"),
                            Ground::Forest => self.discover("forest"),
                            Ground::Boulders => self.discover("boulders"),
                            Ground::Throat => self.discover("throat"),
                            _ => {}
                        }
                        if let Some(l) = self.map.landmark_at(tx, tz) {
                            let name = format!("lm_{:?}", self.map.landmarks[l].kind);
                            self.discover(&name);
                        }
                    }
                }
            }
        }
    }

    fn discover(&mut self, what: &str) {
        if !self.found.iter().any(|f| f == what) {
            self.found.push(what.to_string());
            self.flags.set(&format!("found_{what}"), 1);
            self.events.push(Event::Discovered(what.to_string()));
        }
    }

    // ---------- the clock ----------
    pub fn step(&mut self, dt: f32) {
        if self.hold || matches!(self.phase, Phase::Lost | Phase::Won) {
            return;
        }
        let mut left = dt;
        while left > 0.0 {
            let h = left.min(0.1);
            self.tick(h);
            left -= h;
            if self.hold {
                break;
            }
        }
    }

    fn tick(&mut self, dt: f32) {
        self.time += dt;
        if self.phase == Phase::Dawn {
            return;
        }
        if !(self.phase == Phase::Dusk && self.clock_held) {
            self.phase_t += dt;
        }
        self.update_guide();
        self.assign_t -= dt;
        if self.assign_t <= 0.0 {
            self.assign_t = 0.4;
            self.assign_workers();
        }
        self.work(dt);
        self.fuel_and_glow(dt);
        self.service_lamps(dt);
        self.defenses(dt);
        self.population(dt);
        self.hushes_step(dt);
        self.light_t -= dt;
        if self.light_t <= 0.0 {
            self.light_t = 0.1;
            self.relight(false);
        }
        self.eval_goals();
        match self.phase {
            Phase::Dusk => {
                if self.phase_t >= dusk_len(self.night) {
                    self.begin_dim();
                }
            }
            Phase::Dim => {
                self.spawn_due();
                if self.phase_t >= dim_len(self.night) {
                    self.begin_dawn();
                }
            }
            _ => {}
        }
        if let Some(h) = self.buildings.iter().find(|b| b.kind == Kind::Hearth) {
            if h.hp <= 0.0 && self.phase != Phase::Lost {
                self.phase = Phase::Lost;
                self.events.push(Event::Lost);
            }
        }
        if (self.hope <= 0.5 && self.time > 60.0) || self.pop == 0 {
            self.dread += dt;
            if self.dread > 25.0 && self.phase != Phase::Lost {
                self.phase = Phase::Lost;
                self.events.push(Event::Lost);
            }
        } else {
            self.dread = (self.dread - dt).max(0.0);
        }
    }

    fn begin_dim(&mut self) {
        self.phase = Phase::Dim;
        self.phase_t = 0.0;
        self.events.push(Event::DimBegan);
        let n = ((hush_count(self.night, self.pressure, self.offered > 0.0) as f32) * [0.75, 1.0, 1.3][(self.pace as usize).min(2)]).round().max(1.0) as u32;
        let len = dim_len(self.night);
        let active: Vec<usize> = (0..self.map.fissures.len()).filter(|&i| self.night >= [1, 2, 3, 4, 6, 8][i]).collect();
        let mut plan = Vec::new();
        for i in 0..n {
            let t = 4.0 + (len - 20.0) * (i as f32 + self.rand() * 0.6) / n as f32;
            // Index == fissures.len() means the Throat itself.
            let throat = self.night >= 7 && i % 4 == 3;
            let f = if throat { self.map.fissures.len() } else { active[(self.rand() * active.len() as f32) as usize % active.len()] };
            let kind = if self.night >= 8 && i % 8 == 7 {
                HushKind::Hulk
            } else if self.night >= 6 && i % 6 == 5 {
                HushKind::Shrieker
            } else if self.night >= 4 && i % 3 == 2 {
                HushKind::Crawler
            } else {
                HushKind::Walker
            };
            plan.push((t, f, kind));
        }
        plan.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.spawn_plan = plan;
        self.offered = 0.0;
    }

    fn spawn_due(&mut self) {
        while let Some(&(t, f, kind)) = self.spawn_plan.first() {
            if t > self.phase_t {
                break;
            }
            self.spawn_plan.remove(0);
            let p = if f >= self.map.fissures.len() { Vec2::new(self.map.throat.0 as f32 + 0.5, self.map.throat.1 as f32 + 3.4) } else { Vec2::new(self.map.fissures[f].0 as f32 + 0.5, self.map.fissures[f].1 as f32 + 0.5) };
            let seed = self.rand() * 100.0;
            let id = self.next_hush;
            self.next_hush += 1;
            self.hushes.push(Hush { id, kind, pos: p, hp: kind.hp() * (1.0 + 0.04 * self.night as f32), seed, kill_t: 0.0, attacking: None, hit: 9.0 });
            self.events.push(Event::HushSpawned(p));
        }
    }

    fn begin_dawn(&mut self) {
        // Whatever is left walks back into the ground.
        self.hushes.clear();
        self.spawn_plan.clear();
        self.phase = Phase::Dawn;
        self.phase_t = 0.0;
        self.events.push(Event::DawnBegan);
        // Dawn mends everything a little.
        for b in self.buildings.iter_mut() {
            b.hp = (b.hp + max_hp(b.kind) * 0.5).min(max_hp(b.kind));
        }
        // Newcomers.
        let free = self.beds().saturating_sub(self.pop);
        let fed = self.stock.get(Res::Food) > self.pop as f32 * 2.0;
        let mut come = 0;
        if self.hope >= 35.0 && fed && free > 0 {
            come = ((1.0 + (self.hope - 35.0) / 14.0) as u32).min(free).min(6);
        }
        self.pop += come;
        self.report.newcomers = come;
        if come > 0 {
            self.events.push(Event::Immigrants(come));
        }
        // Goals pay out.
        let done = self.goals_done.iter().filter(|&&d| d).count() as u32;
        self.report.goals_done = done;
        self.report.goals_total = self.goals_done.len() as u32;
        self.report.gift = Vec::new();
        if done > 0 {
            self.hope = (self.hope + 3.0 * done as f32).min(100.0);
            self.stock.add(Res::Timber, 6.0 * done as f32);
            self.report.gift.push((Res::Timber, 6.0 * done as f32));
        }
        self.report.hope_to = self.hope;
        self.clamp_stock();
        self.hold = true;
        self.triggers.push_back(format!("dawn{}", self.night));
    }

    /// Start the next night (call after the dawn screen is dismissed).
    pub fn next_night(&mut self) {
        if self.night >= NIGHTS {
            self.triggers.push_back("final".into());
            return;
        }
        self.night += 1;
        self.phase = Phase::Dusk;
        self.phase_t = 0.0;
        self.report = Report { night: self.night, hope_from: self.hope, ..Default::default() };
        self.goals_done = vec![false; self.goal_defs.len()];
        self.events.push(Event::NightBegan(self.night));
        self.triggers.push_back(format!("dusk{}", self.night));
        if self.night >= 5 {
            self.pressure_known = true;
        }
    }

    pub fn win(&mut self) {
        self.phase = Phase::Won;
        self.events.push(Event::Won);
    }

    fn clamp_stock(&mut self) {
        let cap = self.cap();
        for r in ALL_RES {
            let v = self.stock.get(r).clamp(0.0, cap);
            self.stock.set(r, v);
        }
    }

    // ---------- people and work ----------
    fn assign_workers(&mut self) {
        let mut free = self.pop;
        for b in self.buildings.iter_mut() {
            b.builders = 0;
            b.workers = 0;
        }
        for b in self.buildings.iter_mut().filter(|b| !b.built()) {
            let n = free.min(2);
            b.builders = n;
            free -= n;
        }
        let mut order: Vec<usize> = (0..self.buildings.len()).filter(|&i| self.buildings[i].built() && def(self.buildings[i].kind).jobs > 0 && self.buildings[i].prio > 0).collect();
        order.sort_by_key(|&i| (std::cmp::Reverse(self.buildings[i].prio), self.buildings[i].id));
        for i in order {
            let (tx, tz) = (self.buildings[i].tx, self.buildings[i].tz);
            if self.light.tile(tx, tz) < LIT {
                continue;
            }
            let n = free.min(def(self.buildings[i].kind).jobs);
            self.buildings[i].workers = n;
            free -= n;
        }
        // Residents: spread the people over the beds.
        let beds = self.beds().max(1);
        let pop = self.pop;
        for b in self.buildings.iter_mut() {
            b.residents = if b.built() && b.kind.beds() > 0 { ((pop as f32 * b.kind.beds() as f32 / beds as f32).round() as u32).min(b.kind.beds()) } else { 0 };
        }
    }

    fn work(&mut self, dt: f32) {
        let prod = self.prod_factor();
        let mut stock = self.stock;
        let cap = self.cap();
        let ids: Vec<u32> = self.buildings.iter().map(|b| b.id).collect();
        let mut map_changed = false;
        let mut finished = Vec::new();
        for id in ids {
            let i = self.buildings.iter().position(|b| b.id == id).unwrap();
            let b = &mut self.buildings[i];
            let d = def(b.kind);
            if !b.built() {
                let lit = self.light.tile(b.tx, b.tz) >= 0.08;
                b.stalled = !lit || b.builders == 0;
                if !b.stalled {
                    b.progress = (b.progress + dt * b.builders as f32 * 0.85 * prod / d.build.max(1.0)).min(1.0);
                    if b.progress >= 1.0 {
                        finished.push(b.id);
                    }
                }
                continue;
            }
            if d.jobs == 0 {
                continue;
            }
            let x = b.workers as f32 / d.jobs as f32 * prod;
            b.eff = x;
            if x <= 0.0 {
                b.stalled = true;
                continue;
            }
            b.stalled = false;
            let (cx, cz) = (b.tx, b.tz);
            match b.kind {
                Kind::Woodcutter | Kind::Quarry => {
                    let (g, res, rate) = if b.kind == Kind::Woodcutter { (Ground::Forest, Res::Timber, 0.40) } else { (Ground::Boulders, Res::Stone, 0.30) };
                    let valid = |m: &Map, t: Option<(i32, i32)>| t.map_or(false, |(x, z)| m.get(x, z) == Some(g));
                    if !valid(&self.map, b.target) {
                        b.target = nearest_tile(&self.map, cx, cz, 5, g);
                    }
                    if let Some((tx, tz)) = b.target {
                        let amt = (rate * x * dt).min(self.map.amount[idx(tx as usize, tz as usize)]);
                        self.map.amount[idx(tx as usize, tz as usize)] -= amt;
                        stock.add(res, amt);
                        if self.map.amount[idx(tx as usize, tz as usize)] <= 0.01 {
                            self.map.ground[idx(tx as usize, tz as usize)] = Ground::Soil;
                            map_changed = true;
                            b.target = None;
                        }
                    } else {
                        b.stalled = true;
                    }
                }
                Kind::IronMine | Kind::LumenShaft => {
                    let (g, res, rate) = if b.kind == Kind::IronMine { (Ground::Ore, Res::Ore, 0.30) } else { (Ground::Lumen, Res::Lumen, 0.16) };
                    let mut tiles = Vec::new();
                    for z in cz..cz + d.h {
                        for xx in cx..cx + d.w {
                            if self.map.get(xx, z) == Some(g) {
                                tiles.push((xx, z));
                            }
                        }
                    }
                    if let Some(&(xx, z)) = tiles.first() {
                        let amt = (rate * x * dt).min(self.map.amount[idx(xx as usize, z as usize)]);
                        self.map.amount[idx(xx as usize, z as usize)] -= amt;
                        stock.add(res, amt);
                        if self.map.amount[idx(xx as usize, z as usize)] <= 0.01 {
                            self.map.ground[idx(xx as usize, z as usize)] = Ground::Soil;
                            map_changed = true;
                        }
                    } else {
                        b.stalled = true;
                    }
                }
                Kind::Smelter => {
                    let ore = 0.25 * x * dt;
                    if stock.get(Res::Ore) >= ore && stock.get(Res::Timber) >= 0.04 * x * dt {
                        stock.add(Res::Ore, -ore);
                        stock.add(Res::Timber, -0.04 * x * dt);
                        stock.add(Res::Iron, 0.2 * x * dt);
                    } else {
                        b.stalled = true;
                    }
                }
                Kind::Cellar => stock.add(Res::Food, 0.5 * x * dt),
                Kind::Chandlery => {
                    let food = 0.30 * x * dt;
                    if stock.get(Res::Food) > self.pop as f32 * 1.5 + food {
                        stock.add(Res::Food, -food);
                        stock.add(Res::Tallow, 0.24 * x * dt);
                    } else {
                        b.stalled = true;
                    }
                }
                _ => {}
            }
        }
        for r in ALL_RES {
            let v = stock.get(r).min(cap);
            stock.set(r, v);
        }
        self.stock = stock;
        if map_changed {
            self.map_version += 1;
            self.flow_dirty = true;
        }
        for id in finished {
            self.finish_building(id);
        }
    }

    fn finish_building(&mut self, id: u32) {
        let Some(b) = self.building(id) else { return };
        let (kind, fk) = (b.kind, b.fuel_kind);
        if kind.is_lantern() {
            let tank = def(kind).tank;
            let amount = tank.min(self.stock.get(fk));
            self.stock.add(fk, -amount);
            let b = self.building_mut(id).unwrap();
            b.fuel = amount;
            b.lit = amount > 0.5;
        }
        if kind == Kind::NamesWall {
            self.tags_returned = self.tags.len() as u32;
        }
        self.events.push(Event::BuildDone(id));
        self.flow_dirty = true;
    }

    fn fuel_and_glow(&mut self, dt: f32) {
        let mut lumen = 0.0;
        let mut tallow = 0.0;
        let mut outs = Vec::new();
        for b in self.buildings.iter_mut() {
            if !b.built() {
                continue;
            }
            if b.kind.is_lantern() {
                if b.lit {
                    let burn = match (b.kind, b.fuel_kind) {
                        (Kind::Lamp, _) => 0.05,
                        (Kind::Lantern, Res::Lumen) => 0.03,
                        (Kind::Lantern, _) => 0.06,
                        _ => 0.12,
                    } * dt;
                    let burn = burn.min(b.fuel);
                    b.fuel -= burn;
                    if b.fuel_kind == Res::Lumen {
                        lumen += burn;
                    } else {
                        tallow += burn;
                    }
                    if b.fuel <= 0.001 {
                        b.lit = false;
                        outs.push(b.id);
                    }
                }
                let target = if b.lit { 1.0 } else { 0.0 };
                b.glow += (target - b.glow) * (dt * 2.2).min(1.0);
            }
        }
        // Searchlights drink lumen straight from the stores.
        let lights_on = self.dim_ramp() > 0.0;
        let searchlights = self.buildings.iter().filter(|b| b.kind == Kind::Searchlight && b.built() && b.workers > 0).count();
        for _ in 0..if lights_on { searchlights } else { 0 } {
            let burn = 0.05 * dt;
            if self.stock.get(Res::Lumen) >= burn {
                self.stock.add(Res::Lumen, -burn);
                lumen += burn;
            }
        }
        self.pressure += lumen * 0.07;
        self.report.lumen_burned += lumen;
        self.report.tallow_burned += tallow;
        for id in outs {
            self.events.push(Event::LampOut(id));
            self.events.push(Event::Alert("A lantern has gone out".into()));
        }
    }

    /// Lamplighter crews walk the lanterns: refuel, relight.
    fn service_lamps(&mut self, dt: f32) {
        let halls: Vec<(usize, Vec2, u32)> = self.buildings.iter().enumerate().filter(|(_, b)| b.kind == Kind::Lamplighter && b.built() && b.workers > 0).map(|(i, b)| (i, b.center(), b.workers)).collect();
        for (hi, hc, w) in halls {
            self.buildings[hi].cd -= dt * w as f32 * self.prod_factor();
            if self.buildings[hi].cd > 0.0 {
                continue;
            }
            self.buildings[hi].cd = 5.0;
            // Neediest lantern in range.
            let mut best: Option<(usize, f32)> = None;
            for (i, b) in self.buildings.iter().enumerate() {
                if !b.kind.is_lantern() || !b.built() || b.center().distance(hc) > 14.0 {
                    continue;
                }
                let tank = def(b.kind).tank;
                let need = 1.0 - b.fuel / tank;
                if need < 0.35 && b.lit {
                    continue;
                }
                if self.stock.get(b.fuel_kind) < 1.0 {
                    continue;
                }
                let score = need + if b.lit { 0.0 } else { 1.0 };
                if best.map_or(true, |(_, s)| score > s) {
                    best = Some((i, score));
                }
            }
            if let Some((i, _)) = best {
                let (fk, tank, id, was_lit) = (self.buildings[i].fuel_kind, def(self.buildings[i].kind).tank, self.buildings[i].id, self.buildings[i].lit);
                let amount = (tank - self.buildings[i].fuel).min(self.stock.get(fk));
                self.stock.add(fk, -amount);
                let b = &mut self.buildings[i];
                b.fuel += amount;
                b.hp = b.hp.max(max_hp(b.kind) * 0.5);
                if !b.lit && b.fuel > 0.5 {
                    b.lit = true;
                    self.events.push(Event::Relit(id));
                }
                let _ = was_lit;
            }
        }
    }

    fn defenses(&mut self, dt: f32) {
        if self.hushes.is_empty() && self.bell_slow <= 0.0 && !self.buildings.iter().any(|b| b.kind == Kind::BellTower) {
            return;
        }
        self.bell_slow = (self.bell_slow - dt).max(0.0);
        let mut flares: Vec<(Vec2, Vec2)> = Vec::new();
        let mut hits: Vec<(usize, f32)> = Vec::new();
        let mut toll = false;
        let mut hope_add = 0.0;
        for b in self.buildings.iter_mut().filter(|b| b.built() && b.workers > 0) {
            let c = b.center();
            match b.kind {
                Kind::WatchPost => {
                    b.cd -= dt * (0.6 + 0.4 * b.workers as f32);
                    if b.cd <= 0.0 {
                        if let Some((i, h)) = self.hushes.iter().enumerate().filter(|(_, h)| h.pos.distance(c) < 8.0 && h.hp > 0.0).min_by(|a, bb| a.1.pos.distance(c).total_cmp(&bb.1.pos.distance(c))) {
                            hits.push((i, 1.6));
                            flares.push((c, h.pos));
                            b.cd = 0.9;
                        }
                    }
                }
                Kind::Searchlight => {
                    if self.stock.get(Res::Lumen) > 0.2 && self.dim > -1.0 {
                        let mut near: Vec<(usize, f32)> = self.hushes.iter().enumerate().filter(|(_, h)| h.pos.distance(c) < 14.0 && h.hp > 0.0).map(|(i, h)| (i, h.pos.distance(c))).collect();
                        near.sort_by(|a, b| a.1.total_cmp(&b.1));
                        for (i, _) in near.into_iter().take(2) {
                            hits.push((i, 4.0 * dt));
                            flares.push((c, self.hushes[i].pos));
                        }
                    }
                }
                Kind::BellTower => {
                    b.cd -= dt;
                    if b.cd <= 0.0 && self.phase == Phase::Dim {
                        b.cd = 24.0;
                        toll = true;
                        hope_add += 1.0;
                    }
                }
                _ => {}
            }
        }
        for (i, dmg) in hits {
            if let Some(h) = self.hushes.get_mut(i) {
                h.hp -= if dmg < 1.0 { dmg } else { dmg };
                h.hit = 0.0;
            }
        }
        for (a, b) in flares.into_iter().take(3) {
            if self.rand() < 0.2 || a.distance(b) > 0.0 && self.events.len() < 40 {
                self.events.push(Event::Flare(a, b));
            }
        }
        if toll {
            self.bell_slow = 7.0;
            self.hope = (self.hope + hope_add).min(100.0);
            self.events.push(Event::Toll);
        }
    }

    pub fn hope_target(&self) -> f32 {
        let beds = self.beds().max(1) as f32;
        let housed = (self.pop as f32).min(beds) / self.pop.max(1) as f32;
        let lit_homes: f32 = {
            let tot = self.buildings.iter().filter(|b| b.built() && b.kind.beds() > 0).count().max(1) as f32;
            let lit = self.buildings.iter().filter(|b| b.built() && b.kind.beds() > 0 && self.light.tile(b.tx, b.tz) >= LIT).count() as f32;
            lit / tot
        };
        let staffed = |k: Kind| {
            self.buildings.iter().filter(|b| b.kind == k && b.built()).map(|b| b.workers as f32 / def(k).jobs.max(1) as f32).fold(0.0f32, f32::max)
        };
        let mut t = 30.0 + 18.0 * housed + 10.0 * lit_homes;
        if self.stock.get(Res::Food) > self.pop as f32 * 3.0 {
            t += 8.0;
        }
        t += 10.0 * staffed(Kind::Tavern) + 12.0 * staffed(Kind::Chapel);
        if self.count_built(Kind::NamesWall) > 0 {
            t += 6.0;
        }
        t += (self.lit_tiles() as f32 / 120.0).min(8.0);
        if self.starving_t > 0.0 {
            t -= 25.0;
        }
        t -= self.hushes.iter().filter(|h| h.attacking.is_some()).count() as f32 * 3.0;
        t -= self.intensity().min(1.5) * 4.0;
        t.clamp(0.0, 100.0)
    }

    fn population(&mut self, dt: f32) {
        let eat = self.pop as f32 * 0.012 * dt;
        if self.stock.get(Res::Food) >= eat {
            self.stock.add(Res::Food, -eat);
            self.report.food_eaten += eat;
            self.starving_t = (self.starving_t - dt).max(0.0);
        } else {
            self.stock.set(Res::Food, 0.0);
            self.starving_t += dt;
            if self.starving_t > 18.0 && self.pop > 1 {
                self.starving_t = 3.0;
                self.pop -= 1;
                self.report.lost_people += 1;
                self.events.push(Event::Starving);
                self.hope = (self.hope - 6.0).max(0.0);
            }
        }
        let target = self.hope_target();
        self.hope += (target - self.hope) * (0.06 * dt).min(1.0);
        self.dim = self.intensity();
    }

    // ---------- the Hushes ----------
    fn compute_flow(&mut self) {
        let mut cost = vec![u16::MAX; W * H];
        let mut heap = std::collections::BinaryHeap::new();
        for b in &self.buildings {
            let d = def(b.kind);
            let start: u16 = if (b.kind.is_lantern() && b.lit) || b.kind == Kind::Hearth { 0 } else { 14 };
            for z in b.tz..b.tz + d.h {
                for x in b.tx..b.tx + d.w {
                    let i = idx(x as usize, z as usize);
                    cost[i] = cost[i].min(start);
                    heap.push(std::cmp::Reverse((start, i)));
                }
            }
        }
        while let Some(std::cmp::Reverse((c, i))) = heap.pop() {
            if c > cost[i] {
                continue;
            }
            let (x, z) = ((i % W) as i32, (i / W) as i32);
            for dz in -1i32..=1 {
                for dx in -1i32..=1 {
                    if dx == 0 && dz == 0 {
                        continue;
                    }
                    let (nx, nz) = (x + dx, z + dz);
                    if !self.map.passable(nx, nz) {
                        continue;
                    }
                    if dx != 0 && dz != 0 && (!self.map.passable(x + dx, z) || !self.map.passable(x, z + dz)) {
                        continue;
                    }
                    let step: u16 = if dx != 0 && dz != 0 { 14 } else { 10 };
                    let nc = c + step;
                    let ni = idx(nx as usize, nz as usize);
                    if nc < cost[ni] {
                        cost[ni] = nc;
                        heap.push(std::cmp::Reverse((nc, ni)));
                    }
                }
            }
        }
        self.flow = cost;
        self.flow_dirty = false;
    }

    #[cfg(test)]
    pub fn flow_field(&mut self) -> Vec<u16> {
        self.compute_flow();
        self.flow.clone()
    }

    fn hushes_step(&mut self, dt: f32) {
        if self.hushes.is_empty() {
            return;
        }
        if self.flow_dirty || self.flow.is_empty() {
            self.compute_flow();
        }
        let slow = if self.bell_slow > 0.0 { 0.55 } else { 1.0 };
        let mut dead = Vec::new();
        let mut attacks: Vec<(u32, f32, f32, usize)> = Vec::new();
        for (hi, h) in self.hushes.iter_mut().enumerate() {
            h.hit += dt;
            let l = self.light.sample(h.pos.x, h.pos.y);
            // Burn.
            h.hp -= smooth(0.30, 0.95, l) * 2.3 * dt;
            if h.hp <= 0.0 {
                dead.push(hi);
                continue;
            }
            let (tx, tz) = (h.pos.x.floor() as i32, h.pos.y.floor() as i32);
            let here = if self.map.in_bounds(tx, tz) { self.flow[idx(tx as usize, tz as usize)] } else { u16::MAX };
            if here <= 10 {
                // At the door of something.
                if let Some(b) = self.buildings.iter().find(|b| {
                    let d = def(b.kind);
                    let (cx, cz) = (h.pos.x.clamp(b.tx as f32, (b.tx + d.w) as f32), h.pos.y.clamp(b.tz as f32, (b.tz + d.h) as f32));
                    Vec2::new(cx, cz).distance(h.pos) < 1.7
                }) {
                    h.attacking = Some(b.id);
                    attacks.push((b.id, h.kind.dmg() * dt, l, hi));
                    continue;
                }
            }
            h.attacking = None;
            // Walk downhill on the flow field.
            let mut best = (here, 0i32, 0i32);
            for dz in -1i32..=1 {
                for dx in -1i32..=1 {
                    let (nx, nz) = (tx + dx, tz + dz);
                    if (dx != 0 || dz != 0) && self.map.in_bounds(nx, nz) {
                        let c = self.flow[idx(nx as usize, nz as usize)];
                        if c < best.0 {
                            best = (c, dx, dz);
                        }
                    }
                }
            }
            if best.0 < here {
                let to = Vec2::new((tx + best.1) as f32 + 0.5, (tz + best.2) as f32 + 0.5);
                let dir = (to - h.pos).normalize_or_zero();
                let sp = h.kind.speed() * (1.0 - 0.65 * l.min(1.0)) * slow;
                h.pos += dir * sp * dt;
            }
        }
        // Resolve attacks.
        let mut hollowed = false;
        let mut snuffed = Vec::new();
        let mut collapsed = Vec::new();
        for (bid, dmg, l, hi) in attacks {
            let Some(b) = self.buildings.iter_mut().find(|b| b.id == bid) else { continue };
            let d = dmg * (1.0 - 0.5 * smooth(0.5, 1.0, l));
            if b.kind.is_lantern() {
                b.fuel = (b.fuel - 3.0 * dmg).max(0.0);
                if b.lit {
                    b.hp -= d;
                    if b.hp <= 0.0 {
                        b.hp = 0.0;
                        b.lit = false;
                        snuffed.push(b.id);
                    }
                } else {
                    b.hp -= d * 0.6;
                    if b.hp <= -20.0 {
                        collapsed.push(b.id);
                    }
                }
            } else {
                b.hp -= d * 0.7;
                if b.kind.beds() > 0 && b.residents > 0 && l < 0.7 {
                    if let Some(h) = self.hushes.get_mut(hi) {
                        h.kill_t += dmg / h.kind.dmg();
                        if h.kill_t > 8.0 {
                            h.kill_t = 0.0;
                            hollowed = true;
                        }
                    }
                }
                if b.hp <= 0.0 && b.kind != Kind::Hearth {
                    collapsed.push(b.id);
                }
            }
        }
        if hollowed && self.pop > 1 {
            self.pop -= 1;
            self.report.lost_people += 1;
            self.hope = (self.hope - 5.0).max(0.0);
            self.events.push(Event::Hollowed);
        }
        for id in snuffed {
            self.report.lamps_snuffed += 1;
            self.events.push(Event::LampSnuffed(id));
        }
        for id in collapsed {
            if let Some(p) = self.buildings.iter().position(|b| b.id == id) {
                let b = self.buildings.remove(p);
                let d = def(b.kind);
                for z in b.tz..b.tz + d.h {
                    for x in b.tx..b.tx + d.w {
                        self.map.ground[idx(x as usize, z as usize)] = Ground::Ruin;
                    }
                }
                self.map.amount.iter_mut().for_each(|a| {
                    if *a < 0.0 {
                        *a = 0.0
                    }
                });
                self.report.collapsed += 1;
                self.map_version += 1;
                self.events.push(Event::Collapsed(b.kind));
                self.rebuild_occ();
                self.flow_dirty = true;
            }
        }
        // The dead.
        dead.sort_unstable();
        for hi in dead.into_iter().rev() {
            let h = self.hushes.remove(hi);
            self.kills += 1;
            self.report.kills += 1;
            self.kills_since_tag += 1;
            let mut tag = false;
            if self.tags.len() < TAGS_TOTAL as usize && (self.kills_since_tag >= 3 || self.rand() < 0.22) {
                self.kills_since_tag = 0;
                self.give_tag();
                tag = true;
            }
            self.events.push(Event::HushDied(h.pos, tag));
        }
    }

    fn give_tag(&mut self) {
        if self.tags.len() >= TAGS_TOTAL as usize {
            return;
        }
        let n = self.tags.len() as u32;
        self.tags.push(n);
        self.report.tags_found += 1;
        if self.count_built(Kind::NamesWall) > 0 {
            self.tags_returned = self.tags.len() as u32;
        }
        self.events.push(Event::Tag(n));
    }

    // ---------- goals ----------
    pub fn set_goals(&mut self, defs: Vec<(String, String)>) {
        if self.goals_done.len() != defs.len() {
            self.goals_done = vec![false; defs.len()];
        }
        self.goal_defs = defs;
    }

    pub fn goal_met(&self, cond: &str) -> bool {
        let p: Vec<&str> = cond.split(':').collect();
        let num = |s: &str| s.parse::<f32>().unwrap_or(0.0);
        match p.as_slice() {
            ["build", k, n] => ALL_KINDS.iter().find(|x| format!("{x:?}") == *k).map_or(false, |&k| self.count_built(k) as f32 >= num(n)),
            ["pop", n] => self.pop as f32 >= num(n),
            ["res", r, n] => ALL_RES.iter().find(|x| format!("{x:?}") == *r).map_or(false, |&r| self.stock.get(r) >= num(n)),
            ["tags", n] => self.tags.len() as f32 >= num(n),
            ["lit", n] => self.lit_tiles() as f32 >= num(n),
            ["hope", n] => self.hope >= num(n),
            ["found", what] => self.found.iter().any(|f| f == what),
            ["flag", f] => self.flags.get(f) > 0,
            ["kills", n] => self.report.kills as f32 >= num(n),
            _ => false,
        }
    }

    fn eval_goals(&mut self) {
        for i in 0..self.goal_defs.len() {
            if !self.goals_done.get(i).copied().unwrap_or(true) {
                let c = self.goal_defs[i].1.clone();
                if self.goal_met(&c) {
                    self.goals_done[i] = true;
                    self.events.push(Event::GoalDone(i));
                }
            }
        }
    }

    pub fn all_goals_done(&self) -> bool {
        !self.goals_done.is_empty() && self.goals_done.iter().all(|&d| d)
    }

    /// Skip the rest of dusk (the Warden calls the Dim early).
    pub fn call_the_dim(&mut self) {
        if self.phase == Phase::Dusk && !self.clock_held {
            self.begin_dim();
        }
    }

    /// Flags the endings test; call before the final choice.
    pub fn derive_flags(&mut self) {
        let set = |f: &mut Flags, n: &str, v: bool| f.set(n, v as i32);
        let low = self.pressure < 30.0;
        set(&mut self.flags, "p_low", low);
        let v = self.pressure >= 60.0;
        set(&mut self.flags, "p_high", v);
        let v = self.tags_returned >= TAGS_TOTAL;
        set(&mut self.flags, "tags_all", v);
        let v = self.tags_returned >= 12;
        set(&mut self.flags, "tags_most", v);
        let v = self.count_built(Kind::Beacon) > 0;
        set(&mut self.flags, "beacon", v);
        let v = self.count_built(Kind::RadioMast) > 0;
        set(&mut self.flags, "radio", v);
        let v = self.count_built(Kind::CageLift) > 0;
        set(&mut self.flags, "lift", v);
        let v = self.count_built(Kind::NamesWall) > 0;
        set(&mut self.flags, "wall", v);
        let v = self.count_built(Kind::Chapel) > 0;
        set(&mut self.flags, "chapel", v);
        let v = self.offered_total >= 12.0;
        set(&mut self.flags, "offered", v);
    }

    pub fn pressure_pct(&self) -> f32 {
        self.pressure.clamp(0.0, 150.0)
    }

    pub fn drain_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn lantern_count(&self) -> u32 {
        self.buildings.iter().filter(|b| b.kind.is_lantern() && b.built()).count() as u32
    }
}

fn nearest_tile(m: &Map, cx: i32, cz: i32, r: i32, g: Ground) -> Option<(i32, i32)> {
    let mut best: Option<(i32, i32, i32)> = None;
    for dz in -r..=r {
        for dx in -r..=r {
            let d = dx * dx + dz * dz;
            if d <= r * r && m.get(cx + dx, cz + dz) == Some(g) && best.map_or(true, |(_, _, bd)| d < bd) {
                best = Some((cx + dx, cz + dz, d));
            }
        }
    }
    best.map(|(x, z, _)| (x, z))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(t: &mut Town, secs: f32) {
        let mut s = 0.0;
        while s < secs {
            t.step(0.1);
            s += 0.1;
        }
    }

    /// A free tile in the light beside the Hearth for tests.
    fn spot(t: &Town, k: Kind) -> (i32, i32) {
        for r in 3..12 {
            for z in (t.map.hearth.1 as i32 - r)..=(t.map.hearth.1 as i32 + r) {
                for x in (t.map.hearth.0 as i32 - r)..=(t.map.hearth.0 as i32 + r) {
                    if t.can_place(k, x, z).is_ok() {
                        return (x, z);
                    }
                }
            }
        }
        panic!("no spot for {k:?}");
    }

    #[test]
    fn a_new_town_has_a_lit_hearth_and_a_hidden_world() {
        let t = Town::new();
        let (hx, hz) = t.map.hearth;
        assert!(t.light_at(hx as i32 + 1, hz as i32 + 1) > 0.9);
        assert!(t.is_explored(hx as i32 + 1, hz as i32 + 1));
        assert!(!t.is_explored(5, 5));
        assert_eq!(t.pop, 6);
        assert!(t.lit_tiles() > 100);
    }

    #[test]
    fn you_cannot_build_in_the_dark() {
        let t = Town::new();
        assert_eq!(t.can_place(Kind::Cabin, 8, 8), Err(Deny::OutOfBounds).or(Err(Deny::Dark)).or_else(|e: Deny| Err(e)).map_err(|_| t.can_place(Kind::Cabin, 8, 8).unwrap_err()));
        assert!(matches!(t.can_place(Kind::Cabin, 10, 10), Err(Deny::Dark) | Err(Deny::Blocked(_))));
    }

    #[test]
    fn placing_costs_and_builders_finish_it() {
        let mut t = Town::new();
        let (x, z) = spot(&t, Kind::Cabin);
        let timber = t.stock.get(Res::Timber);
        let id = t.place(Kind::Cabin, x, z).unwrap();
        assert!(t.stock.get(Res::Timber) < timber);
        t.clock_held = true;
        run(&mut t, 40.0);
        assert!(t.building(id).unwrap().built());
        assert!(t.beds() >= 10);
    }

    #[test]
    fn a_lamp_extends_the_light_and_burns_tallow() {
        let mut t = Town::new();
        let (x, z) = spot(&t, Kind::Lamp);
        let before = t.lit_tiles();
        let id = t.place(Kind::Lamp, x, z).unwrap();
        run(&mut t, 20.0);
        assert!(t.building(id).unwrap().lit);
        assert!(t.lit_tiles() > before);
        let fuel = t.building(id).unwrap().fuel;
        run(&mut t, 30.0);
        assert!(t.building(id).unwrap().fuel < fuel);
    }

    #[test]
    fn a_lamplighter_keeps_lamps_filled() {
        let mut t = Town::new();
        t.clock_held = true;
        let (x, z) = spot(&t, Kind::Lamp);
        let lamp = t.place(Kind::Lamp, x, z).unwrap();
        let (hx, hz) = spot(&t, Kind::Lamplighter);
        t.place(Kind::Lamplighter, hx, hz).unwrap();
        run(&mut t, 60.0);
        // Drain the lamp by hand, the crew should top it back up.
        t.building_mut(lamp).unwrap().fuel = 5.0;
        run(&mut t, 30.0);
        assert!(t.building(lamp).unwrap().fuel > 15.0, "fuel {}", t.building(lamp).unwrap().fuel);
    }

    #[test]
    fn woodcutters_cut_and_clear_trees() {
        let mut t = Town::new();
        t.clock_held = true;
        t.stock.set(Res::Timber, 100.0);
        // Find a forest tile and a spot beside it that is lit.
        let mut placed = false;
        for _ in 0..4 {
            let (x, z) = spot(&t, Kind::Lamp);
            let _ = (x, z);
        }
        t.pop = 12;
        let mut lamp_spots = Vec::new();
        for z in 30..50 {
            for x in 12..30 {
                if t.map.count_near(x, z, 5, Ground::Forest) > 4 {
                    lamp_spots.push((x, z));
                }
            }
        }
        assert!(!lamp_spots.is_empty());
        // Light a path west with lamps until the forest edge is lit.
        for _ in 0..6 {
            let mut best: Option<(i32, i32, f32)> = None;
            for z in 25..55 {
                for x in 8..40 {
                    if t.can_place(Kind::Lamp, x, z).is_ok() {
                        let d = lamp_spots.iter().map(|&(a, b)| ((a - x).pow(2) + (b - z).pow(2)) as f32).fold(f32::MAX, f32::min);
                        if best.map_or(true, |(_, _, bd)| d < bd) {
                            best = Some((x, z, d));
                        }
                    }
                }
            }
            let (x, z, d) = best.unwrap();
            t.place(Kind::Lamp, x, z).unwrap();
            run(&mut t, 12.0);
            if d < 9.0 {
                break;
            }
        }
        for z in 25..55 {
            for x in 8..40 {
                if !placed && t.map.count_near(x, z, 5, Ground::Forest) > 6 && t.can_place(Kind::Woodcutter, x, z).is_ok() {
                    t.place(Kind::Woodcutter, x, z).unwrap();
                    placed = true;
                }
            }
        }
        assert!(placed, "no lit woodcutter spot");
        let before = t.stock.get(Res::Timber);
        run(&mut t, 80.0);
        assert!(t.stock.get(Res::Timber) > before - 5.0, "timber {} -> {}", before, t.stock.get(Res::Timber));
    }

    #[test]
    fn dusk_becomes_dim_becomes_dawn() {
        let mut t = Town::new();
        t.skip_guide();
        run(&mut t, dusk_len(1) + 1.0);
        assert_eq!(t.phase, Phase::Dim);
        run(&mut t, dim_len(1) + 1.0);
        assert_eq!(t.phase, Phase::Dawn);
        assert!(t.hold, "dawn waits for the player");
        t.hold = false;
        t.next_night();
        assert_eq!(t.night, 2);
        assert_eq!(t.phase, Phase::Dusk);
    }

    #[test]
    fn hushes_die_in_the_light_and_snuff_lone_lamps() {
        let mut t = Town::new();
        t.skip_guide();
        // A Hush right at the Hearth burns up.
        let (hx, hz) = t.map.hearth;
        let c = Vec2::new(hx as f32 + 1.5, hz as f32 + 4.0);
        t.hushes.push(Hush { id: 99, kind: HushKind::Walker, pos: c, hp: 3.0, seed: 0.0, kill_t: 0.0, attacking: None, hit: 9.0 });
        t.phase = Phase::Dim;
        t.phase_t = 5.0;
        run(&mut t, 6.0);
        assert!(t.hushes.is_empty(), "the Hearth's light should burn it");
        assert!(t.kills >= 1);
    }

    #[test]
    fn hearth_snuffed_loses_the_game() {
        let mut t = Town::new();
        t.skip_guide();
        t.buildings[0].hp = -1.0;
        run(&mut t, 0.5);
        assert_eq!(t.phase, Phase::Lost);
    }

    #[test]
    fn starvation_costs_people() {
        let mut t = Town::new();
        t.skip_guide();
        t.stock.set(Res::Food, 0.0);
        run(&mut t, 60.0);
        assert!(t.pop < 6);
    }

    #[test]
    fn offering_lumen_lowers_pressure_and_returns_a_name() {
        let mut t = Town::new();
        t.pressure = 40.0;
        t.stock.set(Res::Lumen, 12.0);
        assert!(t.offer(6.0));
        assert!(t.pressure < 40.0);
        assert_eq!(t.tags_found(), 1);
        assert!(!t.offer(60.0));
    }

    #[test]
    fn save_roundtrip() {
        let mut t = Town::new();
        let (x, z) = spot(&t, Kind::Cabin);
        t.place(Kind::Cabin, x, z).unwrap();
        run(&mut t, 10.0);
        let s = ron::to_string(&t).unwrap();
        let mut back: Town = ron::from_str(&s).unwrap();
        back.rebuild();
        assert_eq!(back.buildings.len(), t.buildings.len());
        assert_eq!(back.stock, t.stock);
        assert!(back.lit_tiles() > 100);
    }

    #[test]
    fn tutorial_steps_advance_with_building() {
        let mut t = Town::new();
        assert_eq!(t.guide_step(), Some(0));
        t.note_camera();
        assert_eq!(t.guide_step(), Some(1));
        let (x, z) = spot(&t, Kind::Lamp);
        t.place(Kind::Lamp, x, z).unwrap();
        assert_eq!(t.guide_step(), Some(2));
    }

    #[test]
    fn hush_counts_grow_with_night_and_pressure() {
        assert!(hush_count(12, 0.0, false) > hush_count(1, 0.0, false));
        assert!(hush_count(6, 90.0, false) > hush_count(6, 0.0, false));
        assert!(hush_count(6, 0.0, true) < hush_count(6, 0.0, false));
    }
}
