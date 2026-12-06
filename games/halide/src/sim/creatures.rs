//! How the creatures of the Greywold behave. Each one has a rule about you: how close,
//! how fast, how lit, whether you are looking. Learn the rule and the plate follows.

use dust_engine::glam::{Vec2, Vec3};

use super::Event;
use crate::species::{Kind, Zone};
use crate::world::{World, SEA_Y, WATER_Y};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum St {
    Hidden,
    Idle,
    Alert,
    Flee,
    Sit,
    Call,
    Fly,
    Stalk,
    Lure,
    Perch,
    Turn,
    Stunned,
    Watch,
    Away,
    Surface,
}

#[derive(Clone, Debug)]
pub struct Creature {
    pub kind: Kind,
    pub id: u8,
    pub pos: Vec3,
    pub yaw: f32,
    pub st: St,
    pub t: f32,
    pub alpha: f32,
    pub home: Vec3,
    /// Per-kind scratch values (see each rule).
    pub a: f32,
    pub b: f32,
    pub present: bool,
    pub hide_t: f32,
    pub spawns: u32,
    /// How good a moment this is to take its picture, 0..1, and what to call it.
    pub pose: f32,
    pub pose_name: &'static str,
}

impl Creature {
    pub fn new(kind: Kind, id: u8) -> Self {
        Self { kind, id, pos: Vec3::ZERO, yaw: 0.0, st: St::Hidden, t: 0.0, alpha: 0.0, home: Vec3::ZERO, a: 0.0, b: 0.0, present: false, hide_t: 0.0, spawns: 0, pose: 0.0, pose_name: "" }
    }

    /// Something the lens could catch right now.
    pub fn visible(&self) -> bool {
        self.alpha > 0.45 && self.st != St::Hidden
    }
}

pub struct Ctx<'a> {
    pub world: &'a World,
    pub haunts: &'a [Vec<Vec3>],
    pub eye: Vec3,
    pub fwd: Vec3,
    pub player: Vec3,
    pub speed: f32,
    pub crouch: bool,
    pub raised: bool,
    pub half_fov: f32,
    pub lantern: bool,
    pub flash: bool,
    pub flash_age: f32,
    pub whistle: bool,
    pub hour: f32,
    pub fog: f32,
    pub day: u32,
    pub time: f32,
    pub still: f32,
    pub steady: f32,
    pub zone: Option<Zone>,
    pub seed: u32,
    pub stag_called: bool,
}

impl Ctx<'_> {
    pub fn dist(&self, p: Vec3) -> f32 {
        Vec2::new(p.x - self.player.x, p.z - self.player.z).length()
    }
    pub fn angle_to(&self, p: Vec3) -> f32 {
        (p - self.eye).normalize_or_zero().dot(self.fwd).clamp(-1.0, 1.0).acos()
    }
    pub fn in_view(&self, p: Vec3, margin: f32) -> bool {
        self.angle_to(p) < self.half_fov * margin
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hash(a: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ 0x85EB_CA77;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    (h & 0xFFFF) as f32 / 65536.0
}

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

fn toward(from: Vec3, to: Vec3) -> Vec3 {
    flat(to - from).normalize_or_zero()
}

fn step_to(c: &mut Creature, dir: Vec3, speed: f32, dt: f32) {
    if dir.length_squared() > 1e-6 {
        c.pos += dir * speed * dt;
        c.yaw = dir.x.atan2(dir.z);
    }
}

fn face(c: &mut Creature, to: Vec3, rate: f32, dt: f32) {
    let want = (to.x - c.pos.x).atan2(to.z - c.pos.z);
    let mut d = (want - c.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    d = d.clamp(-rate * dt, rate * dt);
    c.yaw += d;
}

pub fn window_open(kind: Kind, hour: f32, fog: f32, day: u32, stag_called: bool) -> bool {
    let i = kind.info();
    let in_win = i.window.iter().any(|&(a, b)| b > a && hour >= a && hour < b);
    if !in_win || fog < i.fog_min {
        return false;
    }
    match kind {
        Kind::Elder => day >= 7,
        Kind::Stag => stag_called,
        _ => true,
    }
}

const LAND: [Kind; 5] = [Kind::Hare, Kind::Fawn, Kind::Stilts, Kind::Stag, Kind::Wolves];

fn spawn(c: &mut Creature, ctx: &Ctx) {
    let hs = &ctx.haunts[c.kind.idx()];
    if hs.is_empty() {
        return;
    }
    c.spawns += 1;
    let mut pick = (hash(ctx.seed ^ (c.kind.idx() as u32 * 977) ^ (c.id as u32 * 131) ^ c.spawns.wrapping_mul(7919)) * hs.len() as f32) as usize % hs.len();
    // Frogs sit on their own pad; everything else picks a haunt, avoiding the one on top of you.
    if c.kind == Kind::Frogs {
        pick = c.id as usize % hs.len();
    } else {
        for k in 0..hs.len() {
            let j = (pick + k) % hs.len();
            if ctx.dist(hs[j]) > 14.0 || c.kind == Kind::Whale || c.kind == Kind::Lynx {
                pick = j;
                break;
            }
        }
    }
    c.home = hs[pick];
    c.pos = hs[pick];
    c.t = 0.0;
    c.a = 0.0;
    c.b = 0.0;
    c.yaw = hash(ctx.seed.wrapping_add(c.spawns * 31 + c.id as u32)) * std::f32::consts::TAU;
    c.st = match c.kind {
        Kind::Owl | Kind::Mossback | Kind::Heron | Kind::Frogs => St::Idle,
        Kind::Lynx => St::Hidden,
        Kind::Elder | Kind::Stag => St::Watch,
        _ => St::Idle,
    };
    if c.kind == Kind::Lynx {
        c.st = St::Idle;
    }
    if c.kind == Kind::Wolves {
        c.a = c.id as f32 * 2.1 + hash(ctx.seed) * 6.0;
        c.b = 30.0 + c.id as f32 * 3.0;
        c.pos = ctx.player + Vec3::new(c.a.cos(), 0.0, c.a.sin()) * c.b;
    }
    if c.kind == Kind::Mossback {
        c.a = 0.0;
    }
}

fn relocate(c: &mut Creature, hide: f32) {
    c.present = false;
    c.hide_t = hide;
}

pub fn update(cs: &mut [Creature], ctx: &Ctx, dt: f32, ev: &mut Vec<Event>) {
    for c in cs.iter_mut() {
        c.hide_t = (c.hide_t - dt).max(0.0);
        let open = window_open(c.kind, ctx.hour, ctx.fog, ctx.day, ctx.stag_called);
        // The wolves only pace you at the hollow; everything else is about its own place.
        let place_ok = match c.kind {
            Kind::Wolves => {
                let (kx, kz, kr) = Zone::Kiln.centre();
                Vec2::new(ctx.player.x - kx, ctx.player.z - kz).length() < kr + 16.0
            }
            Kind::Stag => ctx.dist(c.pos) < 130.0 || !c.present,
            _ => true,
        };
        if !c.present && open && c.hide_t <= 0.0 && place_ok {
            // Only appear where the player is not standing on the spot.
            c.present = true;
            c.alpha = 0.0;
            spawn(c, ctx);
        } else if c.present && (!open || !place_ok) {
            if c.kind != Kind::Stag || !open {
                c.present = false;
            }
        }
        let target = if c.present { 1.0 } else { 0.0 };
        let rate = if target > c.alpha { 0.7 } else { 1.0 };
        c.alpha = (c.alpha + (target - c.alpha).signum() * rate * dt).clamp(0.0, 1.0);
        if c.alpha <= 0.0 && !c.present {
            c.st = St::Hidden;
            c.pose = 0.0;
            continue;
        }
        c.t += dt;
        c.pose = 0.2;
        c.pose_name = "";
        let d = ctx.dist(c.pos);
        match c.kind {
            Kind::Hare => hare(c, ctx, d, dt),
            Kind::Moths => moths(c, ctx, d, dt),
            Kind::Mossback => mossback(c, ctx, d, dt),
            Kind::Heron => heron(c, ctx, d, dt),
            Kind::Frogs => frogs(c, ctx, d, dt),
            Kind::Stilts => stilts(c, ctx, d, dt, ev),
            Kind::Fawn => fawn(c, ctx, d, dt),
            Kind::Owl => owl(c, ctx, d, dt, ev),
            Kind::Lynx => lynx(c, ctx, d, dt),
            Kind::Wolves => wolves(c, ctx, dt),
            Kind::Whale => whale(c, ctx, dt),
            Kind::Stag => stag(c, ctx, d, dt),
            Kind::Elder => elder(c, ctx, dt),
        }
        if LAND.contains(&c.kind) && c.kind != Kind::Wolves {
            c.pos.y = ctx.world.terrain_y(c.pos.x, c.pos.z);
        }
    }
}

fn hare(c: &mut Creature, ctx: &Ctx, d: f32, dt: f32) {
    let danger = (ctx.flash && d < 40.0) || d < if ctx.crouch { 3.0 } else { 5.2 } || (ctx.speed > 4.0 && d < 16.0);
    match c.st {
        St::Idle => {
            c.pose = 0.45;
            c.pose_name = "grazing";
            // A slow wander round the haunt.
            let a = ctx.time * 0.3 + c.id as f32;
            let want = c.home + Vec3::new(a.cos(), 0.0, a.sin()) * 2.0;
            let dir = toward(c.pos, want);
            if (want - c.pos).length() > 0.3 {
                step_to(c, dir, 0.25, dt);
            }
            if danger {
                c.st = St::Flee;
                c.t = 0.0;
            } else if d < 20.0 && ctx.speed < 2.2 {
                c.st = St::Alert;
                c.t = 0.0;
            }
        }
        St::Alert => {
            c.pose = 1.0;
            c.pose_name = "sitting up, ears high";
            face(c, ctx.player, 2.0, dt);
            if danger || (ctx.speed > 3.6 && d < 14.0) {
                c.st = St::Flee;
                c.t = 0.0;
            } else if d > 26.0 || (ctx.speed > 2.6 && d > 14.0) {
                c.st = St::Idle;
            }
        }
        _ => {
            c.pose = 0.55;
            c.pose_name = "mid-leap";
            let away = -toward(c.pos, ctx.player);
            let zig = (c.t * 9.0).sin() * 0.5;
            let dir = (away + Vec3::new(-away.z, 0.0, away.x) * zig).normalize_or_zero();
            step_to(c, dir, 7.5, dt);
            if c.t > 2.4 {
                relocate(c, 14.0);
            }
        }
    }
}

fn moths(c: &mut Creature, ctx: &Ctx, d: f32, dt: f32) {
    c.pos.y = WATER_Y + 1.3 + (ctx.time * 0.6).sin() * 0.2;
    let phase = (ctx.time / 12.0 + c.id as f32 * 0.17).fract();
    let tight = smooth(0.4, 0.55, phase) * (1.0 - smooth(0.78, 0.9, phase));
    c.b = tight;
    c.pose = tight * if d < 20.0 { 1.0 } else { 0.5 };
    c.pose_name = if tight > 0.6 { "winding into a spiral" } else { "loose drift" };
    if ctx.flash && d < 40.0 {
        c.st = St::Flee;
        c.t = 0.0;
    }
    match c.st {
        St::Flee => {
            c.pose = 0.1;
            step_to(c, -toward(c.pos, ctx.player), 4.0, dt);
            if c.t > 6.0 {
                c.st = St::Idle;
            }
        }
        St::Lure => {
            let want = ctx.player + flat(ctx.fwd).normalize_or_zero() * 7.0;
            step_to(c, toward(c.pos, want), 1.8, dt);
            if ctx.lantern || ctx.speed > 2.0 {
                c.st = St::Idle;
            }
        }
        _ => {
            let a = ctx.time * 0.2 + c.id as f32;
            let want = c.home + Vec3::new(a.cos(), 0.0, a.sin()) * 3.0;
            step_to(c, toward(c.pos, want), 0.6, dt);
            if ctx.lantern && d < 14.0 {
                step_to(c, -toward(c.pos, ctx.player), 2.5, dt);
            } else if !ctx.lantern && ctx.still > 3.0 && d < 40.0 {
                c.st = St::Lure;
            }
        }
    }
}

fn mossback(c: &mut Creature, ctx: &Ctx, d: f32, dt: f32) {
    let head = c.pos + Vec3::new(0.0, 1.6, 0.0);
    let looking = ctx.raised && ctx.angle_to(head) < ctx.half_fov * 0.5 && d > 6.0 && d < 45.0 && ctx.steady > 0.5;
    if looking {
        c.a += dt / 2.2;
    } else {
        c.a -= dt * 0.35;
    }
    if d < 7.0 {
        c.a -= dt * 2.0;
    }
    c.a = c.a.clamp(0.0, 1.0);
    c.pose = 0.15 + 0.85 * c.a;
    c.pose_name = if c.a > 0.85 { "head raised" } else { "asleep" };
    c.st = if c.a > 0.1 { St::Alert } else { St::Idle };
}

fn heron(c: &mut Creature, ctx: &Ctx, d: f32, dt: f32) {
    let r = if ctx.crouch && ctx.speed < 1.3 { 13.0 } else { 24.0 };
    let alarm = d < r || (ctx.speed > 4.0 && d < 34.0) || (ctx.flash && d < 40.0);
    match c.st {
        St::Idle => {
            c.pose = 0.45;
            c.pose_name = "head bowed";
            if alarm {
                c.st = St::Fly;
                c.t = 0.0;
            } else if c.t > 16.0 + c.id as f32 * 3.0 {
                c.st = St::Call;
                c.t = 0.0;
            }
        }
        St::Call => {
            c.pose = 1.0;
            c.pose_name = "calling";
            if alarm {
                c.st = St::Fly;
                c.t = 0.0;
            } else if c.t > 3.4 {
                c.st = St::Idle;
                c.t = 0.0;
            }
        }
        _ => {
            c.pose = if c.t < 1.8 { 0.85 } else { 0.4 };
            c.pose_name = "wings spread";
            let away = -toward(c.pos, ctx.player);
            c.pos += away * 5.0 * dt + Vec3::Y * 2.2 * dt;
            c.yaw = away.x.atan2(away.z);
            if c.t > 4.5 {
                relocate(c, 30.0);
            }
        }
    }
}

fn frogs(c: &mut Creature, ctx: &Ctx, d: f32, dt: f32) {
    let phase = (ctx.time * 0.5 + c.id as f32 * 0.8) % 4.0;
    let quiet = ctx.flash_age > 9.0 && !(ctx.speed > 3.0 && d < 14.0);
    let singing = phase < 1.7 && quiet;
    c.a += ((if singing { 1.0 } else { 0.0 }) - c.a) * (dt * 5.0).min(1.0);
    c.pose = c.a;
    c.pose_name = "singing";
}

fn stilts(c: &mut Creature, ctx: &Ctx, d: f32, dt: f32, ev: &mut Vec<Event>) {
    let in_view = ctx.in_view(c.pos + Vec3::Y * 2.0, 1.05);
    face(c, ctx.player, 1.5, dt);
    c.pose = if d < 6.0 { 1.0 } else if d < 10.0 { 0.8 } else if d < 16.0 { 0.55 } else { 0.3 };
    c.pose_name = if d < 8.0 { "close enough to touch" } else { "watching" };
    match c.st {
        St::Idle => {
            if d < 55.0 {
                c.st = St::Stalk;
            }
        }
        _ => {
            if !in_view {
                step_to(c, toward(c.pos, ctx.player), 2.4, dt);
            }
            if d < 2.4 {
                ev.push(Event::Touched(c.pos));
                relocate(c, 30.0);
            }
        }
    }
}

fn fawn(c: &mut Creature, ctx: &Ctx, d: f32, dt: f32) {
    if (ctx.flash && d < 40.0) || d < 2.2 {
        c.st = St::Flee;
        c.t = 0.0;
    }
    match c.st {
        St::Flee => {
            c.pose = 0.2;
            step_to(c, -toward(c.pos, ctx.player), 6.5, dt);
            if c.t > 3.0 {
                relocate(c, 22.0);
            }
        }
        _ => {
            if ctx.lantern && d < 45.0 {
                if ctx.speed > 2.3 && d < 14.0 {
                    step_to(c, -toward(c.pos, ctx.player), 2.2, dt);
                    c.st = St::Lure;
                } else if d > 5.5 {
                    step_to(c, toward(c.pos, ctx.player), 1.7, dt);
                    c.st = St::Lure;
                } else if ctx.speed < 0.8 {
                    c.st = St::Sit;
                }
                if c.st == St::Sit {
                    face(c, ctx.player, 3.0, dt);
                }
            } else {
                c.st = St::Idle;
                let a = ctx.time * 0.15 + c.id as f32;
                let want = c.home + Vec3::new(a.cos(), 0.0, a.sin()) * 2.5;
                if (want - c.pos).length() > 0.4 {
                    step_to(c, toward(c.pos, want), 0.4, dt);
                }
            }
            c.pose = match c.st {
                St::Sit => 1.0,
                St::Lure => 0.55,
                _ => 0.3,
            };
            c.pose_name = if c.st == St::Sit { "sitting, watching the lantern" } else { "walking" };
        }
    }
}

fn owl(c: &mut Creature, ctx: &Ctx, d: f32, dt: f32, ev: &mut Vec<Event>) {
    c.a -= dt;
    if c.a < 0.0 && d < 60.0 {
        ev.push(Event::Hoot(c.pos));
        c.a = 12.0 + hash(ctx.seed.wrapping_add((ctx.time * 3.0) as u32)) * 12.0;
    }
    if ctx.flash && d < 45.0 && ctx.in_view(c.pos, 1.5) && c.st != St::Fly {
        c.st = St::Fly;
        c.t = 0.0;
    }
    match c.st {
        St::Fly => {
            c.pose = 0.15;
            c.pose_name = "in flight";
            let away = -toward(c.pos, ctx.player);
            c.pos += away * 5.0 * dt + Vec3::Y * 1.0 * dt;
            if c.t > 3.0 {
                relocate(c, 30.0);
            }
        }
        St::Turn => {
            c.pose = 1.0;
            c.pose_name = "face turned to you";
            face(c, ctx.player, 4.0, dt);
            if c.t > 5.0 {
                c.st = St::Perch;
                c.t = 0.0;
            }
        }
        _ => {
            c.st = St::Perch;
            c.pose = 0.35;
            c.pose_name = "looking away";
            c.yaw += ((ctx.time * 0.3 + c.id as f32).sin() * 0.3) * dt;
            if ctx.whistle && d < 55.0 {
                c.st = St::Turn;
                c.t = 0.0;
            }
        }
    }
}

fn lynx(c: &mut Creature, ctx: &Ctx, d: f32, dt: f32) {
    match c.st {
        St::Stunned => {
            c.pose = 1.0;
            c.pose_name = "caught in the flash";
            if c.t > 1.5 {
                c.st = St::Flee;
                c.t = 0.0;
            }
        }
        St::Flee => {
            c.pose = 0.3;
            let away = -toward(c.pos, ctx.player);
            step_to(c, away, 6.0, dt);
            if c.t > 2.5 {
                relocate(c, 16.0);
            }
        }
        _ => {
            c.pose = 0.7;
            c.pose_name = "eyes in the dark";
            face(c, ctx.player, 2.0, dt);
            if d < 3.2 {
                c.st = St::Flee;
                c.t = 0.0;
            }
        }
    }
}

fn wolves(c: &mut Creature, ctx: &Ctx, dt: f32) {
    if ctx.flash && ctx.dist(c.pos) < 45.0 {
        relocate(c, 28.0);
        return;
    }
    let thresh = (ctx.half_fov * 0.8).max(0.14);
    let watched = ctx.angle_to(c.pos + Vec3::Y * 0.8) < thresh;
    c.a += dt * 0.07 * if c.id % 2 == 0 { 1.0 } else { -1.0 };
    if !watched {
        c.b = (c.b - 1.5 * dt).max(10.5);
    }
    let p = ctx.player + Vec3::new(c.a.cos(), 0.0, c.a.sin()) * c.b;
    c.yaw = if watched { c.yaw } else { (ctx.player.x - p.x).atan2(ctx.player.z - p.z) };
    c.pos = Vec3::new(p.x, ctx.world.terrain_y(p.x, p.z), p.z);
    c.pose = 0.5;
    c.pose_name = "pack in frame";
    c.st = if watched { St::Alert } else { St::Stalk };
}

fn whale(c: &mut Creature, ctx: &Ctx, dt: f32) {
    let phase = (ctx.time / 26.0 + c.id as f32 * 0.37).fract();
    let a = ctx.time * 0.05 + c.id as f32;
    let h = c.home;
    c.pos.x = h.x + a.cos() * 9.0;
    c.pos.z = h.z + (a * 0.8).sin() * 7.0;
    c.yaw = (-a.sin() * 9.0 * 0.05).atan2(a.cos() * 7.0 * 0.04) + 0.6;
    let up = smooth(0.5, 0.64, phase) * (1.0 - smooth(0.9, 0.99, phase));
    c.pos.y = SEA_Y - 5.5 + 6.2 * up;
    let _ = dt;
    c.st = if up > 0.4 { St::Surface } else { St::Hidden };
    if up < 0.25 {
        c.alpha = c.alpha.min(0.3);
    }
    c.pose = if up > 0.9 { 1.0 } else { 0.25 + 0.8 * up };
    c.pose_name = if phase > 0.76 { "flukes lifting" } else { "back breaking the cloud" };
}

fn stag(c: &mut Creature, ctx: &Ctx, d: f32, dt: f32) {
    let lit = smooth(5.3, 6.0, ctx.hour) * (1.0 - smooth(6.9, 7.7, ctx.hour));
    match c.st {
        St::Away => {
            c.pose = 0.2;
            step_to(c, -toward(c.pos, ctx.player), 1.7, dt);
            c.alpha = (c.alpha - 0.12 * dt).max(0.0);
            if c.alpha <= 0.0 {
                c.present = false;
                c.hide_t = 999.0;
            }
        }
        _ => {
            face(c, ctx.eye, 1.2, dt);
            let facing = (flat(ctx.player - c.pos).normalize_or_zero()).dot(Vec3::new(c.yaw.sin(), 0.0, c.yaw.cos())).max(0.0);
            c.pose = (0.25 + 0.75 * lit) * (0.5 + 0.5 * facing);
            c.pose_name = if lit > 0.6 { "antlers catching the light" } else { "watching from the fog" };
            if ctx.lantern || ctx.flash || d < 12.0 {
                c.st = St::Away;
            }
        }
    }
}

fn elder(c: &mut Creature, ctx: &Ctx, dt: f32) {
    face(c, ctx.player, 0.6, dt);
    let facing = flat(ctx.player - c.pos).normalize_or_zero().dot(Vec3::new(c.yaw.sin(), 0.0, c.yaw.cos())).max(0.0);
    c.pose = 0.5 + 0.5 * facing;
    c.pose_name = "looking into the lens";
    c.pos.y = ctx.world.terrain_y(c.pos.x, c.pos.z);
}
