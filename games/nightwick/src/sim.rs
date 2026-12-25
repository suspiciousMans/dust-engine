//! The street itself: a headless, deterministic platformer sim. No window, no
//! sound; the game feeds it an `Input` at a fixed 60 Hz step and reads back
//! `Event`s. Everything is tested without a display.

use crate::input::{Input, Key};
use crate::level::{Level, Tile, T};

pub const STEP: f32 = 1.0 / 60.0;

// Player body (pixels). Position is the centre of the feet.
pub const HALF_W: f32 = 3.0;
pub const BODY_H: f32 = 12.0;

const RUN: f32 = 74.0;
const GROUND_ACC: f32 = 720.0;
const AIR_ACC: f32 = 470.0;
const GRAVITY: f32 = 540.0;
const FALL_MUL: f32 = 1.25;
const MAX_FALL: f32 = 230.0;
const JUMP_V: f32 = 172.0;
const COYOTE: f32 = 0.1;
const BUFFER: f32 = 0.12;
const GLIDE_FALL: f32 = 34.0;
const GLIDE_TIME: f32 = 1.9;
const CLIMB: f32 = 50.0;
const WALL_SLIDE: f32 = 42.0;
const BOUNCE_V: f32 = 268.0;

pub const FLAME_MAX: f32 = 100.0;
const DARK_DRAIN: f32 = 2.4;
const LIGHT_REGEN: f32 = 13.0;
pub const LAMP_RADIUS: f32 = 66.0;
const LIGHT_COST: f32 = 6.0;
const SPARK_COST: f32 = 7.0;
pub const OIL_GAIN: f32 = 38.0;
const HURT_FLAME: f32 = 26.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Abilities {
    pub glide: bool,
    pub spark: bool,
    pub wall: bool,
}

impl Abilities {
    pub fn grant(&mut self, name: &str) {
        match name {
            "glide" => self.glide = true,
            "spark" => self.spark = true,
            "wall" => self.wall = true,
            _ => {}
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Step,
    Jump,
    Land(f32),
    Bounce,
    WallJump,
    GlideStart,
    Lit { lamp: usize, spark: bool },
    Evening(usize),
    Oil,
    Hurt,
    Gutter(GutterWhy),
    Spark,
    Dissolve,
    Lever(usize),
    DoorOpen(u8),
    GateOpen,
    Note(usize),
    Talk(usize),
    Zone(usize),
    Exit,
    Snuff(usize),
    BossBeaten,
    ChaseStart,
    Reach,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GutterWhy {
    /// The flame ran out.
    Dark,
    /// Water or ooze put it out.
    Doused,
    /// The dark wall caught up.
    Dimmed,
    /// Fell off the edge of the city.
    Fell,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub face: f32,
    pub on_ground: bool,
    pub coyote: f32,
    pub buffer: f32,
    pub glide_left: f32,
    pub gliding: bool,
    pub climbing: bool,
    pub wall: f32,
    pub hurt_t: f32,
    pub flame: f32,
    pub lighting: Option<(usize, f32)>,
    pub spark_cd: f32,
    pub drop_t: f32,
    pub anim: f32,
    pub step_t: f32,
    pub ride: Option<usize>,
    pub was_ground: bool,
    pub air_vy: f32,
}

#[derive(Clone, Debug)]
pub struct Lamp {
    pub lit: bool,
    /// 0..1 glow, eased toward `lit`.
    pub glow: f32,
    pub flick: f32,
    /// How long since it was lit (ring effect).
    pub age: f32,
}

#[derive(Clone, Debug)]
pub struct Creeper {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub home: f32,
    pub alive: bool,
    pub dis: f32,
    pub face: f32,
    pub grounded: bool,
    pub vy: f32,
}

#[derive(Clone, Debug)]
pub struct Wisp {
    pub x: f32,
    pub y: f32,
    pub hx: f32,
    pub hy: f32,
    pub alive: bool,
    pub dis: f32,
    pub t: f32,
}

#[derive(Clone, Debug)]
pub struct Boss {
    pub x: f32,
    pub y: f32,
    pub active: bool,
    pub beaten: bool,
    pub arena: Vec<usize>,
    pub snuff_t: f32,
    pub target: Option<usize>,
    pub held: f32,
    pub stun: f32,
    pub flash: f32,
    pub t: f32,
    pub hx: f32,
    pub hy: f32,
}

#[derive(Clone, Debug)]
pub struct Spark {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
}

#[derive(Clone, Debug)]
pub struct Mover {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub dx: f32,
    pub dy: f32,
}

/// Where the lamplighter stood when something was lit or saved.
#[derive(Clone, Copy, Debug)]
pub struct Anchor {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug)]
pub struct Sim {
    pub lv: Level,
    pub p: Player,
    pub ab: Abilities,
    pub lamps: Vec<Lamp>,
    pub evenings: Vec<bool>,
    pub oils: Vec<bool>,
    pub creepers: Vec<Creeper>,
    pub wisps: Vec<Wisp>,
    pub boss: Option<Boss>,
    pub sparks: Vec<Spark>,
    pub movers: Vec<Mover>,
    pub lever_on: Vec<bool>,
    pub doors: [bool; 4],
    pub zones_fired: Vec<bool>,
    pub gate_open: bool,
    pub exit_fired: bool,
    pub chase_front: Option<f32>,
    pub chase_done: bool,
    pub t: f32,
    pub events: Vec<Event>,
    /// Analysis only: vents always blow.
    pub vents_forced: bool,
    pub checkpoint: Anchor,
    pub last_safe: Anchor,
    pub safe_t: f32,
    /// A conversation or card has the player's attention: the street holds its breath.
    pub frozen: bool,
    pub gutters: u32,
    pub hush_scale: f32,
    pub last_lamp: Option<usize>,
}

fn solid_tile(t: Tile, gate_open: bool, doors: &[bool; 4]) -> bool {
    match t {
        Tile::Solid | Tile::Grip => true,
        Tile::Gate => !gate_open,
        Tile::Door(n) => !doors[(n as usize).min(3)],
        _ => false,
    }
}

impl Sim {
    pub fn new(lv: Level, ab: Abilities) -> Sim {
        let lamps = lv.lamps.iter().map(|_| Lamp { lit: false, glow: 0.0, flick: 0.0, age: 9.0 }).collect();
        let movers = lv.movers.iter().map(|m| Mover { x: m.x * T as f32, y: m.y * T as f32, w: m.w * T as f32, dx: 0.0, dy: 0.0 }).collect();
        let start = Anchor { x: lv.start.tx as f32 * T as f32 + 4.0, y: (lv.start.ty + 1) as f32 * T as f32 };
        let creepers = lv
            .creepers
            .iter()
            .map(|s| Creeper { x: s.tx as f32 * T as f32 + 4.0, y: s.ty as f32 * T as f32 + 8.0, vx: 0.0, home: s.tx as f32 * T as f32 + 4.0, alive: true, dis: 0.0, face: -1.0, grounded: false, vy: 0.0 })
            .collect();
        let wisps = lv
            .wisps
            .iter()
            .map(|s| {
                let (x, y) = (s.tx as f32 * T as f32 + 4.0, s.ty as f32 * T as f32 + 4.0);
                Wisp { x, y, hx: x, hy: y, alive: true, dis: 0.0, t: x * 0.13 }
            })
            .collect();
        let boss = lv.boss.as_ref().map(|b| {
            let (x, y) = (b.tx as f32 * T as f32 + 4.0, b.ty as f32 * T as f32 + 4.0);
            let arena: Vec<usize> = lv.lamps.iter().enumerate().filter(|(_, l)| (l.tx as f32 * T as f32 - x).abs() < 190.0).map(|(i, _)| i).collect();
            Boss { x, y, active: false, beaten: false, arena, snuff_t: 6.0, target: None, held: 0.0, stun: 0.0, flash: 0.0, t: 0.0, hx: x, hy: y }
        });
        let p = Player {
            x: start.x,
            y: start.y,
            vx: 0.0,
            vy: 0.0,
            face: 1.0,
            on_ground: true,
            coyote: 0.0,
            buffer: 0.0,
            glide_left: GLIDE_TIME,
            gliding: false,
            climbing: false,
            wall: 0.0,
            hurt_t: 0.0,
            flame: 70.0,
            lighting: None,
            spark_cd: 0.0,
            drop_t: 0.0,
            anim: 0.0,
            step_t: 0.0,
            ride: None,
            was_ground: true,
            air_vy: 0.0,
        };
        let n_lev = lv.levers.len();
        let n_zone = lv.zones.len();
        let (ne, no) = (lv.evenings.len(), lv.oils.len());
        let mut s = Sim {
            lv,
            p,
            ab,
            lamps,
            evenings: vec![false; ne],
            oils: vec![false; no],
            creepers,
            wisps,
            boss,
            sparks: Vec::new(),
            movers,
            lever_on: vec![false; n_lev],
            doors: [false; 4],
            zones_fired: vec![false; n_zone],
            gate_open: false,
            exit_fired: false,
            chase_front: None,
            chase_done: false,
            t: 0.0,
            events: Vec::new(),
            vents_forced: false,
            checkpoint: start,
            last_safe: start,
            safe_t: 0.0,
            frozen: false,
            gutters: 0,
            hush_scale: 1.0,
            last_lamp: None,
        };
        s.update_movers(0.0);
        s
    }

    /// Restore lamps lit on a previous visit (without ceremony).
    pub fn restore_lamps(&mut self, lit: &[usize], at: Option<usize>) {
        for &i in lit {
            if let Some(l) = self.lamps.get_mut(i) {
                l.lit = true;
                l.glow = 1.0;
                l.age = 9.0;
            }
        }
        // Hush do not wait in light.
        let lamps: Vec<(f32, f32)> = self.lv.lamps.iter().zip(&self.lamps).filter(|(_, l)| l.lit).map(|(d, _)| d.pos()).collect();
        for c in &mut self.creepers {
            if lamps.iter().any(|(lx, ly)| ((c.x - lx).powi(2) + (c.y - 10.0 - ly).powi(2)).sqrt() < LAMP_RADIUS) {
                c.alive = false;
            }
        }
        for w in &mut self.wisps {
            if lamps.iter().any(|(lx, ly)| ((w.x - lx).powi(2) + (w.y - ly).powi(2)).sqrt() < LAMP_RADIUS) {
                w.alive = false;
            }
        }
        self.refresh_gate(false);
        if let Some(i) = at {
            if let Some(a) = self.lamp_anchor(i) {
                self.checkpoint = a;
                self.last_lamp = Some(i);
                self.place(a);
            }
        }
    }

    /// The pause menu's way out of any bad spot: back to the last lit lamp, nothing lost.
    pub fn return_to_lamp(&mut self) {
        let a = self.checkpoint;
        self.place(a);
        self.p.flame = self.p.flame.max(60.0);
        self.p.hurt_t = 0.0;
        if self.chase_front.is_some() && !self.chase_done {
            self.chase_front = None;
        }
    }

    pub fn place(&mut self, a: Anchor) {
        self.p.x = a.x;
        self.p.y = a.y;
        self.p.vx = 0.0;
        self.p.vy = 0.0;
        self.p.lighting = None;
        self.p.climbing = false;
        self.p.gliding = false;
        self.last_safe = a;
    }

    fn lamp_anchor(&self, i: usize) -> Option<Anchor> {
        let d = self.lv.lamps.get(i)?;
        if d.hang {
            return None;
        }
        // Stand one step to the right of the post, on the ground.
        let x = d.tx as f32 * T as f32 + 4.0 + 9.0;
        let right_ok = !self.solid(d.tx + 1, d.ty) && self.supported(d.tx + 1, d.ty + 1);
        let x = if right_ok { x } else { d.tx as f32 * T as f32 + 4.0 - 9.0 };
        Some(Anchor { x, y: (d.ty + 1) as f32 * T as f32 })
    }

    fn supported(&self, tx: i32, ty: i32) -> bool {
        matches!(self.lv.tile(tx, ty), Tile::Solid | Tile::Grip | Tile::OneWay)
    }

    pub fn lit_count(&self) -> usize {
        self.lamps.iter().filter(|l| l.lit).count()
    }

    pub fn evenings_count(&self) -> usize {
        self.evenings.iter().filter(|e| **e).count()
    }

    pub fn solid(&self, tx: i32, ty: i32) -> bool {
        solid_tile(self.lv.tile(tx, ty), self.gate_open, &self.doors)
    }

    fn refresh_gate(&mut self, announce: bool) {
        let open = self.lit_count() >= self.lv.need;
        if open && !self.gate_open {
            self.gate_open = true;
            if announce {
                self.events.push(Event::GateOpen);
            }
        } else if !open && self.gate_open {
            self.gate_open = false;
        }
    }

    pub fn lamp_pos(&self, i: usize) -> (f32, f32) {
        self.lv.lamps[i].pos()
    }

    /// Light at a point from lit lamps (0..1).
    pub fn light_at(&self, x: f32, y: f32) -> f32 {
        let mut best = 0.0f32;
        for (i, l) in self.lamps.iter().enumerate() {
            if l.glow < 0.2 {
                continue;
            }
            let (lx, ly) = self.lv.lamps[i].pos();
            let d = ((x - lx).powi(2) + (y - ly).powi(2)).sqrt();
            if d < LAMP_RADIUS {
                best = best.max((1.0 - d / LAMP_RADIUS) * l.glow);
            }
        }
        best
    }

    pub fn in_light(&self, x: f32, y: f32) -> bool {
        self.light_at(x, y) > 0.12
    }

    /// Radius of the wick's own light.
    pub fn wick_radius(&self) -> f32 {
        12.0 + self.p.flame * 0.16
    }

    // ---- Collision -----------------------------------------------------

    fn box_hits_solid(&self, x: f32, y: f32) -> bool {
        let (x0, x1) = (((x - HALF_W) / T as f32).floor() as i32, ((x + HALF_W - 0.001) / T as f32).floor() as i32);
        let (y0, y1) = (((y - BODY_H) / T as f32).floor() as i32, ((y - 0.001) / T as f32).floor() as i32);
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                if self.solid(tx, ty) {
                    return true;
                }
            }
        }
        false
    }

    /// Standing surface under the feet: (top y, is it a bounce awning, mover index).
    fn floor_under(&self, x: f32, prev_y: f32, y: f32) -> Option<(f32, bool, Option<usize>)> {
        let (x0, x1) = (((x - HALF_W) / T as f32).floor() as i32, ((x + HALF_W - 0.001) / T as f32).floor() as i32);
        let ty = (y / T as f32).floor() as i32;
        let mut best: Option<(f32, bool, Option<usize>)> = None;
        for tx in x0..=x1 {
            let top = ty as f32 * T as f32;
            let t = self.lv.tile(tx, ty);
            let hit = match t {
                Tile::OneWay | Tile::Bounce => prev_y <= top + 0.5 && y >= top && self.p.drop_t <= 0.0,
                _ => false,
            };
            if hit && best.map_or(true, |b| top < b.0) {
                best = Some((top, t == Tile::Bounce, None));
            }
        }
        for (i, m) in self.movers.iter().enumerate() {
            if x + HALF_W > m.x && x - HALF_W < m.x + m.w && prev_y <= m.y + 0.5 + m.dy.max(0.0) && y >= m.y && self.p.drop_t <= 0.0 && best.map_or(true, |b| m.y < b.0) {
                best = Some((m.y, false, Some(i)));
            }
        }
        best
    }

    fn update_movers(&mut self, dt: f32) {
        for (i, d) in self.lv.movers.iter().enumerate() {
            let ph = (self.t / d.period + d.phase) * std::f32::consts::TAU;
            let k = 0.5 - 0.5 * ph.cos();
            let nx = d.x * T as f32 + d.dx * T as f32 * k;
            let ny = d.y * T as f32 + d.dy * T as f32 * k;
            let m = &mut self.movers[i];
            m.dx = nx - m.x;
            m.dy = ny - m.y;
            m.x = nx;
            m.y = ny;
        }
        let _ = dt;
    }

    // ---- Per-frame update ---------------------------------------------

    pub fn update(&mut self, inp: &Input) {
        self.events.clear();
        let dt = STEP;
        if self.frozen {
            for l in &mut self.lamps {
                l.flick += dt;
                l.glow += ((l.lit as i32 as f32) - l.glow) * (dt * 6.0).min(1.0);
            }
            return;
        }
        self.t += dt;
        self.update_movers(dt);
        self.player(inp, dt);
        self.lamps_tick(dt);
        self.sparks_tick(dt);
        self.hush_tick(dt);
        self.boss_tick(dt);
        self.chase_tick(dt);
        self.pickups_and_zones();
        self.refresh_gate(true);
        self.flame_tick(dt);
    }

    fn lamps_tick(&mut self, dt: f32) {
        for l in &mut self.lamps {
            l.flick += dt;
            l.age += dt;
            l.glow += ((l.lit as i32 as f32) - l.glow) * (dt * 5.0).min(1.0);
        }
    }

    fn nearest_unlit_lamp(&self) -> Option<usize> {
        let (hx, hy) = (self.p.x, self.p.y - 8.0);
        let mut best: Option<(usize, f32)> = None;
        for (i, l) in self.lamps.iter().enumerate() {
            if l.lit {
                continue;
            }
            let (lx, ly) = self.lamp_pos(i);
            let d = ((hx - lx).powi(2) + (hy - ly).powi(2)).sqrt();
            if d <= 21.0 && best.map_or(true, |b| d < b.1) {
                best = Some((i, d));
            }
        }
        best.map(|b| b.0)
    }

    pub fn interact_target(&self) -> Option<Interact> {
        if let Some(i) = self.nearest_unlit_lamp() {
            return Some(Interact::Lamp(i));
        }
        let (px, py) = (self.p.x, self.p.y);
        for (i, pe) in self.lv.people.iter().enumerate() {
            let (x, y) = (pe.tx as f32 * T as f32 + 4.0, (pe.ty + 1) as f32 * T as f32);
            if (px - x).abs() < 20.0 && (py - y).abs() < 14.0 {
                return Some(Interact::Talk(i));
            }
        }
        for (i, (sp, _)) in self.lv.notes.iter().enumerate() {
            let (x, y) = (sp.tx as f32 * T as f32 + 4.0, (sp.ty + 1) as f32 * T as f32);
            if (px - x).abs() < 14.0 && (py - y).abs() < 14.0 {
                return Some(Interact::Note(i));
            }
        }
        for (i, lv) in self.lv.levers.iter().enumerate() {
            let (x, y) = (lv.tx as f32 * T as f32 + 4.0, (lv.ty + 1) as f32 * T as f32);
            if (px - x).abs() < 12.0 && (py - y).abs() < 14.0 {
                return Some(Interact::Lever(i));
            }
        }
        None
    }

    fn player(&mut self, inp: &Input, dt: f32) {
        // Timers.
        {
            let p = &mut self.p;
            p.hurt_t = (p.hurt_t - dt).max(0.0);
            p.spark_cd = (p.spark_cd - dt).max(0.0);
            p.drop_t = (p.drop_t - dt).max(0.0);
            p.coyote = (p.coyote - dt).max(0.0);
            p.buffer = (p.buffer - dt).max(0.0);
            p.anim += dt;
        }
        // Lighting animation: a short reach with the pole.
        if let Some((i, t)) = self.p.lighting {
            let t = t - dt;
            if t <= 0.0 {
                self.p.lighting = None;
                self.ignite(i, false);
            } else {
                self.p.lighting = Some((i, t));
            }
        }
        let locked = self.p.lighting.is_some();
        let mx = if locked { 0.0 } else { inp.axis(Key::Left, Key::Right) };
        let my = inp.axis(Key::Up, Key::Down);
        let jump_pressed = inp.pressed(Key::Jump);
        let jump_held = inp.held(Key::Jump);
        if jump_pressed && !locked {
            self.p.buffer = BUFFER;
        }
        if mx.abs() > 0.2 {
            self.p.face = mx.signum();
        }

        // Interact.
        if inp.pressed(Key::Act) && self.p.lighting.is_none() {
            match self.interact_target() {
                Some(Interact::Lamp(i)) => {
                    let secs = if self.p.on_ground { 0.34 } else { 0.12 };
                    self.p.lighting = Some((i, secs));
                    let (lx, _) = self.lamp_pos(i);
                    if (lx - self.p.x).abs() > 2.0 {
                        self.p.face = (lx - self.p.x).signum();
                    }
                }
                Some(Interact::Talk(i)) => self.events.push(Event::Talk(i)),
                Some(Interact::Note(i)) => self.events.push(Event::Note(i)),
                Some(Interact::Lever(i)) => self.pull_lever(i),
                None => {}
            }
        }
        // Spark.
        if inp.pressed(Key::Spark) && self.ab.spark && self.p.spark_cd <= 0.0 && self.p.flame >= SPARK_COST && !locked {
            self.p.flame -= SPARK_COST;
            self.p.spark_cd = 0.35;
            let (ax, ay) = (self.p.face, if my < -0.5 { -0.8 } else if my > 0.5 { 0.8 } else { 0.0 });
            let n = (ax * ax + ay * ay).sqrt();
            self.sparks.push(Spark { x: self.p.x + self.p.face * 5.0, y: self.p.y - 9.0, vx: ax / n * 190.0, vy: ay / n * 190.0, life: 0.75 });
            self.events.push(Event::Spark);
        }

        // Ladders.
        let ladder_here = self.ladder_at(self.p.x, self.p.y - 5.0) || (my > 0.5 && self.ladder_at(self.p.x, self.p.y + 2.0));
        if self.p.climbing {
            if !ladder_here && my < -0.5 {
                // Stepping off the top onto the ledge.
                let ty = ((self.p.y + 3.0) / T as f32).floor() as i32;
                if self.lv.tile((self.p.x / T as f32).floor() as i32, ty) == Tile::Ladder {
                    self.p.y = ty as f32 * T as f32;
                    self.p.on_ground = true;
                    self.p.vy = 0.0;
                    // Step onto whichever side has a floor, so the ledge holds you.
                    let tx = (self.p.x / T as f32).floor() as i32;
                    let side = if self.solid(tx + 1, ty) && !self.solid(tx + 1, ty - 1) {
                        1
                    } else if self.solid(tx - 1, ty) && !self.solid(tx - 1, ty - 1) {
                        -1
                    } else {
                        0
                    };
                    if side != 0 {
                        self.p.x = (tx + side) as f32 * T as f32 + T as f32 * 0.5;
                    }
                }
            }
            if !ladder_here || (self.p.on_ground && my > 0.5) || (jump_pressed && !locked) {
                if jump_pressed {
                    self.p.vy = -JUMP_V * 0.75;
                    self.p.vx = mx * RUN * 0.8;
                    self.events.push(Event::Jump);
                }
                self.p.climbing = false;
            }
        } else if ladder_here && my.abs() > 0.5 && !locked && (my < -0.5 || !self.p.on_ground) {
            self.p.climbing = true;
        }
        if self.p.climbing {
            let cx = ((self.p.x / T as f32).floor() + 0.5) * T as f32;
            self.p.x += (cx - self.p.x) * (dt * 14.0).min(1.0);
            self.p.vx = 0.0;
            self.p.vy = my * CLIMB;
            let ny = self.p.y + self.p.vy * dt;
            if !self.box_hits_solid(self.p.x, ny) {
                self.p.y = ny;
            }
            self.p.on_ground = false;
            self.p.gliding = false;
            self.p.glide_left = GLIDE_TIME;
            self.p.coyote = COYOTE;
            self.track_safe(dt);
            return;
        }

        // Horizontal.
        let was_air = !self.p.on_ground;
        let acc = if self.p.on_ground { GROUND_ACC } else { AIR_ACC };
        let air_speed = if self.p.gliding { RUN * 1.15 } else { RUN };
        let target = mx * air_speed;
        if mx.abs() > 0.05 {
            let k = if (target - self.p.vx).abs() < acc * dt { 1.0 } else { 0.0 };
            if k > 0.5 {
                self.p.vx = target;
            } else {
                self.p.vx += (target - self.p.vx).signum() * acc * dt * if self.p.vx.signum() != target.signum() { 1.4 } else { 1.0 };
            }
        } else {
            let f = GROUND_ACC * if self.p.on_ground { 1.0 } else { 0.35 } * dt;
            if self.p.vx.abs() <= f {
                self.p.vx = 0.0;
            } else {
                self.p.vx -= self.p.vx.signum() * f;
            }
        }

        // Jump.
        let can_ground_jump = self.p.on_ground || self.p.coyote > 0.0;
        if self.p.buffer > 0.0 && can_ground_jump {
            if inp.held(Key::Down) && self.standing_on_oneway() {
                self.p.drop_t = 0.28;
                self.p.on_ground = false;
                self.p.y += 1.0;
                self.p.buffer = 0.0;
            } else {
                self.p.vy = -JUMP_V;
                self.p.on_ground = false;
                self.p.coyote = 0.0;
                self.p.buffer = 0.0;
                self.events.push(Event::Jump);
            }
        } else if self.p.buffer > 0.0 && self.ab.wall && self.p.wall != 0.0 && !self.p.on_ground {
            self.p.vy = -JUMP_V * 0.95;
            self.p.vx = -self.p.wall * RUN * 1.25;
            self.p.face = -self.p.wall;
            self.p.buffer = 0.0;
            self.p.wall = 0.0;
            self.events.push(Event::WallJump);
        }
        // Variable height.
        if !jump_held && self.p.vy < -60.0 && !self.p.on_ground {
            self.p.vy *= 1.0 - (dt * 9.0).min(1.0);
        }

        // Gravity, glide, wall slide.
        let was_gliding = self.p.gliding;
        self.p.gliding = false;
        if !self.p.on_ground {
            let g = if self.p.vy > 0.0 { GRAVITY * FALL_MUL } else { GRAVITY };
            self.p.vy = (self.p.vy + g * dt).min(MAX_FALL);
            if self.ab.glide && jump_held && self.p.vy > 0.0 && self.p.glide_left > 0.0 && self.p.wall == 0.0 && !locked {
                self.p.gliding = true;
                self.p.vy = self.p.vy.min(GLIDE_FALL);
                self.p.glide_left -= dt;
                if !was_gliding {
                    self.events.push(Event::GlideStart);
                }
            } else if self.p.wall != 0.0 && self.p.vy > WALL_SLIDE {
                self.p.vy = WALL_SLIDE;
            }
        }

        // Updraft from steam vents.
        if let Some(lift) = self.vent_lift() {
            self.p.vy = (self.p.vy - lift * dt).max(-130.0);
            self.p.on_ground = false;
        }

        // Ride a mover.
        if let Some(i) = self.p.ride {
            if self.p.on_ground {
                let m = &self.movers[i];
                let (dx, dy) = (m.dx, m.dy);
                let nx = self.p.x + dx;
                if !self.box_hits_solid(nx, self.p.y) {
                    self.p.x = nx;
                }
                self.p.y += dy;
            }
        }

        // Move X.
        let nx = self.p.x + self.p.vx * dt;
        self.p.wall = 0.0;
        if self.box_hits_solid(nx, self.p.y) {
            // Step up tiny lips so the street doesn't catch your toes.
            if self.p.on_ground && !self.box_hits_solid(nx, self.p.y - 2.0) && !self.box_hits_solid(self.p.x, self.p.y - 2.0) {
                self.p.x = nx;
                self.p.y -= 2.0;
            } else {
                let dir = self.p.vx.signum();
                // Snap to the tile edge.
                let edge = if dir > 0.0 { ((nx + HALF_W) / T as f32).floor() * T as f32 - HALF_W - 0.001 } else { (((nx - HALF_W) / T as f32).floor() + 1.0) * T as f32 + HALF_W + 0.001 };
                if !self.box_hits_solid(edge, self.p.y) {
                    self.p.x = edge;
                }
                if !self.p.on_ground && self.ab.wall && mx.signum() == dir && self.grip_at(dir) {
                    self.p.wall = dir;
                }
                self.p.vx = 0.0;
            }
        } else {
            self.p.x = nx;
        }
        if !self.p.on_ground && self.ab.wall && self.p.wall == 0.0 && mx.abs() > 0.2 && self.grip_at(mx.signum()) {
            self.p.wall = mx.signum();
        }
        self.p.x = self.p.x.clamp(HALF_W + 0.01, self.lv.px_w() - HALF_W - 0.01);

        // Move Y.
        let prev_y = self.p.y;
        let mut ny = self.p.y + self.p.vy * dt;
        let mut landed: Option<(f32, bool, Option<usize>)> = None;
        if self.p.vy >= 0.0 {
            // Solid floor.
            if self.box_hits_solid(self.p.x, ny) {
                let ty = (ny / T as f32).floor() as i32;
                let top = ty as f32 * T as f32;
                landed = Some((top, false, None));
            } else if let Some(f) = self.floor_under(self.p.x, prev_y + self.mover_dy_under(), ny) {
                landed = Some(f);
            }
        } else if self.box_hits_solid(self.p.x, ny) {
            // Bonk.
            let head = ((ny - BODY_H) / T as f32).floor() as i32 + 1;
            ny = head as f32 * T as f32 + BODY_H + 0.001;
            if self.box_hits_solid(self.p.x, ny) {
                ny = self.p.y;
            }
            self.p.vy = 0.0;
        }
        let was_on = self.p.on_ground;
        if let Some((top, bounce, mover)) = landed {
            self.p.y = top;
            self.p.ride = mover;
            if bounce {
                self.p.vy = -BOUNCE_V;
                self.p.on_ground = false;
                self.events.push(Event::Bounce);
            } else {
                let impact = self.p.vy;
                self.p.vy = 0.0;
                self.p.on_ground = true;
                self.p.coyote = COYOTE;
                self.p.glide_left = GLIDE_TIME;
                if !was_on && impact > 90.0 {
                    self.events.push(Event::Land(impact));
                }
            }
        } else {
            self.p.y = ny;
            // Walked off a ledge?
            if self.p.on_ground {
                let below = self.floor_probe();
                if !below {
                    self.p.on_ground = false;
                    self.p.coyote = COYOTE;
                    self.p.ride = None;
                }
            }
        }
        let _ = was_air;
        // Footsteps.
        if self.p.on_ground && self.p.vx.abs() > 20.0 {
            self.p.step_t -= dt * (self.p.vx.abs() / RUN);
            if self.p.step_t <= 0.0 {
                self.p.step_t = 0.27;
                self.events.push(Event::Step);
            }
        }
        self.track_safe(dt);
        self.hazards();
    }

    fn mover_dy_under(&self) -> f32 {
        0.0
    }

    /// Is there still ground right under the feet?
    fn floor_probe(&self) -> bool {
        let (x0, x1) = (((self.p.x - HALF_W) / T as f32).floor() as i32, ((self.p.x + HALF_W - 0.001) / T as f32).floor() as i32);
        let ty = ((self.p.y + 0.6) / T as f32).floor() as i32;
        for tx in x0..=x1 {
            let t = self.lv.tile(tx, ty);
            if solid_tile(t, self.gate_open, &self.doors) {
                return true;
            }
            if matches!(t, Tile::OneWay | Tile::Bounce) && self.p.drop_t <= 0.0 && ((self.p.y / T as f32).round() * T as f32 - self.p.y).abs() < 0.9 {
                return true;
            }
        }
        for m in &self.movers {
            if self.p.x + HALF_W > m.x && self.p.x - HALF_W < m.x + m.w && (self.p.y - m.y).abs() < 1.5 && self.p.drop_t <= 0.0 {
                return true;
            }
        }
        false
    }

    fn standing_on_oneway(&self) -> bool {
        if !self.p.on_ground {
            return false;
        }
        let ty = ((self.p.y + 0.5) / T as f32).floor() as i32;
        let (x0, x1) = (((self.p.x - HALF_W) / T as f32).floor() as i32, ((self.p.x + HALF_W - 0.001) / T as f32).floor() as i32);
        let on_ow = (x0..=x1).any(|tx| self.lv.tile(tx, ty) == Tile::OneWay);
        let solid_below = (x0..=x1).any(|tx| self.solid(tx, ty));
        let on_mover = self.p.ride.is_some();
        (on_ow || on_mover) && !solid_below
    }

    fn ladder_at(&self, x: f32, y: f32) -> bool {
        self.lv.tile((x / T as f32).floor() as i32, (y / T as f32).floor() as i32) == Tile::Ladder
    }

    fn grip_at(&self, dir: f32) -> bool {
        let x = self.p.x + dir * (HALF_W + 1.0);
        let tx = (x / T as f32).floor() as i32;
        let (y0, y1) = (((self.p.y - BODY_H + 1.0) / T as f32).floor() as i32, ((self.p.y - 1.0) / T as f32).floor() as i32);
        (y0..=y1).any(|ty| self.lv.tile(tx, ty) == Tile::Grip)
    }

    fn vent_lift(&self) -> Option<f32> {
        let tx = (self.p.x / T as f32).floor() as i32;
        let (y0, y1) = (((self.p.y - BODY_H) / T as f32).floor() as i32, ((self.p.y - 1.0) / T as f32).floor() as i32);
        for vy in (y0..=y1 + 8).rev() {
            if self.lv.tile(tx, vy) == Tile::Vent {
                // The column above a vent is lifted while it blows.
                let top = vy - 8;
                if y1 >= top && y1 <= vy && self.vent_on(tx) {
                    return Some(1500.0);
                }
            }
        }
        None
    }

    pub fn vent_on(&self, tx: i32) -> bool {
        if self.vents_forced {
            return true;
        }
        let cyc = (self.t + tx as f32 * 0.37) % 4.0;
        cyc < 2.6
    }

    fn track_safe(&mut self, dt: f32) {
        if self.p.on_ground && self.p.ride.is_none() {
            self.safe_t += dt;
            if self.safe_t > 0.25 {
                let (tx0, tx1) = (((self.p.x - HALF_W) / T as f32).floor() as i32, ((self.p.x + HALF_W) / T as f32).floor() as i32);
                let ty = (self.p.y / T as f32).floor() as i32;
                let firm = (tx0..=tx1).all(|tx| matches!(self.lv.tile(tx, ty), Tile::Solid | Tile::Grip | Tile::OneWay));
                let wet_near = (tx0 - 2..=tx1 + 2).any(|tx| matches!(self.lv.tile(tx, ty), Tile::Water | Tile::Ooze) || matches!(self.lv.tile(tx, ty + 1), Tile::Water | Tile::Ooze));
                let edge_near = !(self.supported(tx0 - 1, ty) && self.supported(tx1 + 1, ty));
                if firm && !wet_near && !edge_near {
                    self.last_safe = Anchor { x: self.p.x, y: self.p.y };
                }
            }
        } else {
            self.safe_t = 0.0;
        }
    }

    fn hazards(&mut self) {
        let (x, y) = (self.p.x, self.p.y);
        let (x0, x1) = (((x - HALF_W) / T as f32).floor() as i32, ((x + HALF_W - 0.001) / T as f32).floor() as i32);
        let (y0, y1) = (((y - BODY_H * 0.6) / T as f32).floor() as i32, ((y - 0.5) / T as f32).floor() as i32);
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                match self.lv.tile(tx, ty) {
                    Tile::Water | Tile::Ooze => {
                        self.douse(GutterWhy::Doused);
                        return;
                    }
                    _ => {}
                }
            }
        }
        if y > self.lv.px_h() + 36.0 {
            self.douse(GutterWhy::Fell);
        }
    }

    /// Put out by water, ooze, or the edge: back to the last firm ground, a little poorer.
    fn douse(&mut self, why: GutterWhy) {
        self.p.flame = (self.p.flame - 18.0).max(1.0);
        let a = self.last_safe;
        self.place(a);
        self.p.hurt_t = 1.0;
        self.events.push(Event::Gutter(why));
    }

    /// The flame ran out or the dark caught you: back to the last lit lamp.
    fn gutter(&mut self, why: GutterWhy) {
        self.gutters += 1;
        let a = self.checkpoint;
        self.place(a);
        self.p.flame = self.p.flame.max(45.0);
        self.p.hurt_t = 1.5;
        if self.chase_front.is_some() && !self.chase_done {
            self.chase_front = None;
        }
        self.events.push(Event::Gutter(why));
    }

    fn ignite(&mut self, i: usize, spark: bool) {
        if self.lamps[i].lit {
            return;
        }
        self.lamps[i].lit = true;
        self.lamps[i].age = 0.0;
        if !spark {
            self.p.flame = (self.p.flame - LIGHT_COST).max(1.0);
        }
        if let Some(a) = self.lamp_anchor(i) {
            self.checkpoint = a;
            self.last_lamp = Some(i);
        }
        self.events.push(Event::Lit { lamp: i, spark });
    }

    fn pull_lever(&mut self, i: usize) {
        self.lever_on[i] = !self.lever_on[i];
        let door = self.lv.levers[i].door;
        let any_on = self.lv.levers.iter().zip(&self.lever_on).any(|(l, on)| l.door == door && *on);
        let was = self.doors[(door as usize).min(3)];
        self.doors[(door as usize).min(3)] = any_on;
        self.events.push(Event::Lever(i));
        if any_on && !was {
            self.events.push(Event::DoorOpen(door));
            // Do not leave the lamplighter inside a door that closes later.
        }
    }

    fn sparks_tick(&mut self, dt: f32) {
        let mut lights: Vec<usize> = Vec::new();
        for s in &mut self.sparks {
            s.x += s.vx * dt;
            s.y += s.vy * dt;
            s.life -= dt;
        }
        for k in 0..self.sparks.len() {
            let (sx, sy) = (self.sparks[k].x, self.sparks[k].y);
            if solid_tile(self.lv.tile((sx / T as f32).floor() as i32, (sy / T as f32).floor() as i32), self.gate_open, &self.doors) {
                self.sparks[k].life = 0.0;
                continue;
            }
            for (i, l) in self.lamps.iter().enumerate() {
                if l.lit {
                    continue;
                }
                let (lx, ly) = self.lv.lamps[i].pos();
                if (lx - sx).abs() < 9.0 && (ly - sy).abs() < 12.0 {
                    lights.push(i);
                    self.sparks[k].life = 0.0;
                    break;
                }
            }
            if self.sparks[k].life <= 0.0 {
                continue;
            }
            for c in &mut self.creepers {
                if c.alive && (c.x - sx).abs() < 7.0 && (c.y - 6.0 - sy).abs() < 9.0 {
                    c.alive = false;
                    self.events.push(Event::Dissolve);
                    self.sparks[k].life = 0.0;
                    break;
                }
            }
            for w in &mut self.wisps {
                if w.alive && (w.x - sx).abs() < 8.0 && (w.y - sy).abs() < 8.0 {
                    w.alive = false;
                    self.events.push(Event::Dissolve);
                    self.sparks[k].life = 0.0;
                    break;
                }
            }
            if let Some(b) = &mut self.boss {
                if b.active && !b.beaten && (b.x - sx).abs() < 14.0 && (b.y - sy).abs() < 14.0 {
                    b.stun = 2.2;
                    b.flash = 0.4;
                    self.sparks[k].life = 0.0;
                }
            }
        }
        self.sparks.retain(|s| s.life > 0.0);
        for i in lights {
            self.ignite(i, true);
        }
    }

    fn hurt(&mut self, from_x: f32) {
        if self.p.hurt_t > 0.0 {
            return;
        }
        self.p.flame -= HURT_FLAME;
        self.p.hurt_t = 1.2;
        let d = if self.p.x >= from_x { 1.0 } else { -1.0 };
        self.p.vx = d * 100.0;
        self.p.vy = -120.0;
        self.p.on_ground = false;
        self.p.climbing = false;
        self.events.push(Event::Hurt);
    }

    fn hush_tick(&mut self, dt: f32) {
        let wick = self.wick_radius();
        let (px, py) = (self.p.x, self.p.y);
        let lamps: Vec<(f32, f32, f32)> = self.lv.lamps.iter().zip(&self.lamps).filter(|(_, l)| l.glow > 0.2).map(|(d, l)| (d.pos().0, d.pos().1, l.glow)).collect();
        let lit = |x: f32, y: f32| lamps.iter().any(|(lx, ly, g)| *g > 0.2 && ((x - lx).powi(2) + (y - ly).powi(2)).sqrt() < LAMP_RADIUS * 0.9);
        let mut hits: Vec<f32> = Vec::new();
        let mut drain = 0.0;
        let scale = self.hush_scale;
        let tiles: Vec<Tile> = Vec::new();
        let _ = tiles;
        for ci in 0..self.creepers.len() {
            let mut c = self.creepers[ci].clone();
            if !c.alive {
                continue;
            }
            let in_lamp = lit(c.x, c.y - 6.0);
            let dwick = ((px - c.x).powi(2) + (py - 6.0 - c.y).powi(2)).sqrt();
            let in_wick = dwick < wick && self.p.flame > 8.0;
            if in_lamp || in_wick {
                c.dis += dt * if in_wick && !in_lamp { 1.1 } else { 1.0 };
                if in_wick && !in_lamp {
                    drain += 5.0 * dt;
                }
                c.vx = 0.0;
                if c.dis > 1.2 {
                    c.alive = false;
                    self.events.push(Event::Dissolve);
                    self.creepers[ci] = c;
                    continue;
                }
            } else {
                c.dis = (c.dis - dt * 0.5).max(0.0);
                let band = (py - c.y).abs() < 26.0;
                let chase = band && (px - c.x).abs() < 120.0 && self.p.hurt_t < 0.6;
                let want = if chase { (px - c.x).signum() * 30.0 * scale } else {
                    let to_home = c.home - c.x;
                    if c.face == 0.0 { c.face = -1.0; }
                    if to_home.abs() > 38.0 { c.face = to_home.signum(); }
                    c.face * 13.0
                };
                c.vx += (want - c.vx) * (dt * 4.0).min(1.0);
            }
            if c.vx.abs() > 1.0 {
                c.face = c.vx.signum();
            }
            // Walk, staying on its ledge.
            let nx = c.x + c.vx * dt;
            let ahead = nx + c.face * 4.0;
            let (atx, aty) = ((ahead / T as f32).floor() as i32, (c.y / T as f32).floor() as i32);
            let wall = self.solid(atx, aty - 1) || self.solid(atx, aty - 2 + 1);
            let floor = self.supported(atx, aty) || self.solid(atx, aty);
            if wall || !floor {
                c.vx = 0.0;
                c.face = -c.face;
            } else {
                c.x = nx;
            }
            // Gravity until grounded.
            let (gtx, gty) = ((c.x / T as f32).floor() as i32, ((c.y + 0.5) / T as f32).floor() as i32);
            if self.solid(gtx, gty) || self.lv.tile(gtx, gty) == Tile::OneWay {
                c.y = (gty as f32 * T as f32).min(c.y);
                c.grounded = true;
                c.vy = 0.0;
            } else {
                c.vy = (c.vy + 400.0 * dt).min(200.0);
                c.y += c.vy * dt;
                if c.y > self.lv.px_h() + 40.0 {
                    c.alive = false;
                }
            }
            if (px - c.x).abs() < 7.0 && py > c.y - 13.0 && py - BODY_H < c.y {
                hits.push(c.x);
            }
            self.creepers[ci] = c;
        }
        for wi in 0..self.wisps.len() {
            let mut w = self.wisps[wi].clone();
            if !w.alive {
                continue;
            }
            w.t += dt;
            let in_lamp = lit(w.x, w.y);
            let dwick = ((px - w.x).powi(2) + (py - 6.0 - w.y).powi(2)).sqrt();
            let in_wick = dwick < wick && self.p.flame > 8.0;
            if in_lamp || in_wick {
                w.dis += dt;
                if in_wick && !in_lamp {
                    drain += 4.0 * dt;
                }
                if w.dis > 1.0 {
                    w.alive = false;
                    self.events.push(Event::Dissolve);
                    self.wisps[wi] = w;
                    continue;
                }
            } else {
                w.dis = (w.dis - dt * 0.5).max(0.0);
            }
            let near = dwick < 130.0 && self.p.hurt_t < 0.5;
            let (tx, ty) = if near && !in_lamp { (px, py - 8.0) } else { (w.hx + (w.t * 0.7).sin() * 14.0, w.hy + (w.t * 1.1).cos() * 6.0) };
            let sp = if near { 27.0 * scale } else { 12.0 };
            let (dx, dy) = (tx - w.x, ty - w.y);
            let d = (dx * dx + dy * dy).sqrt().max(0.01);
            if !in_lamp && !in_wick || near {
                w.x += dx / d * sp.min(d / dt) * dt;
                w.y += dy / d * sp.min(d / dt) * dt;
            }
            if ((px - w.x).powi(2) + (py - 6.0 - w.y).powi(2)).sqrt() < 7.0 {
                hits.push(w.x);
            }
            self.wisps[wi] = w;
        }
        self.p.flame -= drain;
        if let Some(x) = hits.first() {
            self.hurt(*x);
        }
    }

    fn boss_tick(&mut self, dt: f32) {
        let (px, py) = (self.p.x, self.p.y);
        let Some(mut b) = self.boss.clone() else { return };
        if b.beaten {
            return;
        }
        b.t += dt;
        b.flash = (b.flash - dt).max(0.0);
        if !b.active {
            if (px - b.hx).abs() < 150.0 && (py - b.hy).abs() < 120.0 {
                b.active = true;
                b.snuff_t = 7.0;
            }
            self.boss = Some(b);
            return;
        }
        b.stun = (b.stun - dt).max(0.0);
        let all_lit = b.arena.iter().all(|&i| self.lamps[i].lit);
        if all_lit {
            b.held += dt;
            if b.held > 3.0 {
                b.beaten = true;
                self.events.push(Event::BossBeaten);
                self.boss = Some(b);
                return;
            }
        } else {
            b.held = 0.0;
        }
        // Drift toward the lamp it is about to snuff, or hover near the lamplighter.
        if b.stun <= 0.0 {
            b.snuff_t -= dt * self.hush_scale;
            if b.target.is_none() && b.snuff_t <= 0.0 {
                let lit: Vec<usize> = b.arena.iter().copied().filter(|&i| self.lamps[i].lit).collect();
                // The lamp farthest from the lamplighter goes first.
                let mut pick: Option<(usize, f32)> = None;
                for i in lit {
                    let (lx, _) = self.lamp_pos(i);
                    let d = (lx - px).abs();
                    if (self.lamp_pos(i).0 - px).abs() > 34.0 && pick.map_or(true, |p| d > p.1) {
                        pick = Some((i, d));
                    }
                }
                b.target = pick.map(|p| p.0);
                if b.target.is_none() {
                    b.snuff_t = 1.5;
                }
            }
            let (tx, ty, sp) = if let Some(i) = b.target {
                let (lx, ly) = self.lamp_pos(i);
                (lx, ly, 56.0)
            } else {
                (px + (b.t * 0.8).sin() * 60.0, py - 30.0 + (b.t * 1.3).cos() * 14.0, 20.0 * self.hush_scale)
            };
            let (dx, dy) = (tx - b.x, ty - b.y);
            let d = (dx * dx + dy * dy).sqrt().max(0.01);
            b.x += dx / d * sp.min(d / dt) * dt;
            b.y += dy / d * sp.min(d / dt) * dt;
            if let Some(i) = b.target {
                let (lx, ly) = self.lamp_pos(i);
                if ((lx - b.x).powi(2) + (ly - b.y).powi(2)).sqrt() < 9.0 {
                    // A lamplighter standing close keeps the flame.
                    if (lx - px).abs() < 30.0 && (ly - py + 8.0).abs() < 34.0 {
                        b.target = None;
                        b.snuff_t = 3.0;
                        b.stun = 1.2;
                    } else {
                        self.lamps[i].lit = false;
                        self.events.push(Event::Snuff(i));
                        b.target = None;
                        b.snuff_t = 6.0;
                    }
                }
            }
        }
        let touch = ((px - b.x).powi(2) + (py - 8.0 - b.y).powi(2)).sqrt() < 14.0;
        self.boss = Some(b);
        if touch {
            self.hurt(self.boss.as_ref().unwrap().x);
        }
    }

    fn chase_tick(&mut self, dt: f32) {
        let Some((spot, speed, stop)) = self.lv.chase.clone() else { return };
        if self.chase_done {
            return;
        }
        let trigger_x = spot.tx as f32 * T as f32;
        if self.chase_front.is_none() {
            if self.p.x > trigger_x {
                self.chase_front = Some(trigger_x - 110.0);
                self.events.push(Event::ChaseStart);
            }
            return;
        }
        let f = self.chase_front.unwrap() + speed * dt * self.hush_scale;
        self.chase_front = Some(f);
        if self.p.x > stop as f32 * T as f32 {
            self.chase_done = true;
            return;
        }
        if self.p.x < f + 2.0 {
            // Back to the last lamp, and the dark starts over from behind.
            self.gutter(GutterWhy::Dimmed);
            self.chase_front = Some(trigger_x - 110.0 - (self.p.x - trigger_x).min(0.0));
            if self.checkpoint.x > trigger_x {
                self.chase_front = Some(self.checkpoint.x - 120.0);
            }
        }
    }

    fn pickups_and_zones(&mut self) {
        let (px, py) = (self.p.x, self.p.y - 6.0);
        for i in 0..self.evenings.len() {
            if self.evenings[i] {
                continue;
            }
            let s = &self.lv.evenings[i];
            let (x, y) = (s.tx as f32 * T as f32 + 4.0, s.ty as f32 * T as f32 + 4.0);
            if (px - x).abs() < 9.0 && (py - y).abs() < 12.0 {
                self.evenings[i] = true;
                self.events.push(Event::Evening(i));
            }
        }
        for i in 0..self.oils.len() {
            if self.oils[i] {
                continue;
            }
            let s = &self.lv.oils[i];
            let (x, y) = (s.tx as f32 * T as f32 + 4.0, s.ty as f32 * T as f32 + 4.0);
            if (px - x).abs() < 9.0 && (py - y).abs() < 12.0 {
                self.oils[i] = true;
                self.p.flame = (self.p.flame + OIL_GAIN).min(FLAME_MAX);
                self.events.push(Event::Oil);
            }
        }
        for i in 0..self.zones_fired.len() {
            if self.zones_fired[i] {
                continue;
            }
            let z = &self.lv.zones[i];
            let (x0, y0) = (z.tx as f32 * T as f32, z.ty as f32 * T as f32);
            if px > x0 - 2.0 && px < x0 + T as f32 + 2.0 && py > y0 - 4.0 && py < y0 + (z.th * T) as f32 + 4.0 {
                self.zones_fired[i] = true;
                self.events.push(Event::Zone(i));
            }
        }
        if self.gate_open && !self.exit_fired {
            let e = &self.lv.exit;
            let (x, y) = (e.tx as f32 * T as f32 + 4.0, (e.ty + 1) as f32 * T as f32);
            if (self.p.x - x).abs() < 9.0 && (self.p.y - y).abs() < 14.0 {
                self.exit_fired = true;
                self.events.push(Event::Exit);
            }
        }
    }

    fn flame_tick(&mut self, dt: f32) {
        let light = self.light_at(self.p.x, self.p.y - 8.0);
        if light > 0.05 {
            self.p.flame = (self.p.flame + LIGHT_REGEN * (0.5 + light) * dt).min(FLAME_MAX);
        } else if self.p.lighting.is_none() {
            self.p.flame -= DARK_DRAIN * dt * self.hush_scale;
        }
        if self.p.flame <= 0.0 {
            self.p.flame = 0.0;
            self.gutter(GutterWhy::Dark);
        }
    }

    /// Total seconds of pause-free play.
    pub fn is_boss_fight(&self) -> bool {
        self.boss.as_ref().map_or(false, |b| b.active && !b.beaten)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interact {
    Lamp(usize),
    Talk(usize),
    Note(usize),
    Lever(usize),
}
