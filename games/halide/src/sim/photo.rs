//! Judging a photograph: what is in the frame, how well, and why.

use dust_engine::glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::creatures::{Creature, St};
use super::env;
use crate::species::{FlashRule, Kind, Zone};
use crate::world::World;

pub const ONE_STAR: f32 = 38.0;
pub const TWO_STARS: f32 = 60.0;
pub const THREE_STARS: f32 = 80.0;

pub fn stars_for(q: f32) -> u8 {
    if q >= THREE_STARS {
        3
    } else if q >= TWO_STARS {
        2
    } else if q >= ONE_STAR {
        1
    } else {
        0
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Plate {
    pub id: u32,
    pub kind: Option<Kind>,
    pub also: Vec<Kind>,
    pub quality: f32,
    pub dev_bonus: f32,
    pub developed: bool,
    pub day: u32,
    pub hour: f32,
    pub zone: Option<Zone>,
    pub flash: bool,
    pub watcher: bool,
    pub pose: String,
    pub notes: Vec<String>,
    /// File name of the printed thumbnail (PNG), empty when there is none.
    pub thumb: String,
    /// Where the subject sat in the frame (-1..1), so the print can show it.
    pub at: (f32, f32),
    pub zoom: f32,
    /// The one-line caption.
    pub title: String,
}

impl Plate {
    pub fn score(&self) -> f32 {
        (self.quality + self.dev_bonus).clamp(0.0, 100.0)
    }
    pub fn stars(&self) -> u8 {
        stars_for(self.score())
    }
}

pub struct View<'a> {
    pub world: &'a World,
    pub cs: &'a [Creature],
    pub eye: Vec3,
    pub fwd: Vec3,
    pub half_h: f32,
    pub aspect: f32,
    pub flash: bool,
    pub lantern: bool,
    pub hour: f32,
    pub fog: f32,
    pub steady_t: f32,
    pub focus: Option<(Kind, f32)>,
    pub zoom: f32,
    pub watcher: Option<(Vec3, f32)>,
}

pub struct Shot {
    pub subject: Option<Kind>,
    pub also: Vec<Kind>,
    pub quality: f32,
    pub notes: Vec<String>,
    pub pose: String,
    pub watcher: bool,
    pub at: (f32, f32),
    pub parts: [f32; 5],
    /// A lynx was caught by the flash in this frame.
    pub stun_lynx: bool,
}

/// Fog distance at which things vanish.
pub fn fog_end(fog: f32, raised: bool, zoom: f32) -> f32 {
    let base = 95.0 + (22.0 - 95.0) * fog;
    if raised {
        base * (1.5 + 0.1 * zoom)
    } else {
        base
    }
}

/// Is there open air between two points (trees, rocks, buildings and hills in the way)?
pub fn los(world: &World, from: Vec3, to: Vec3) -> bool {
    let d = to - from;
    let len = d.length();
    if len < 2.0 {
        return true;
    }
    let steps = (len / 0.8) as i32;
    for i in 1..steps {
        let t = i as f32 / steps as f32;
        let p = from + d * t;
        if len * t < 1.2 || len * (1.0 - t) < 1.2 {
            continue;
        }
        if p.y < world.terrain_y(p.x, p.z) + 0.1 {
            return false;
        }
        // Tree trunks and walls are tall; rocks are not.
        if p.y < 6.0 && world.blocked(Vec2::new(p.x, p.z), 0.1) {
            return false;
        }
    }
    true
}

fn body_point(c: &Creature) -> Vec3 {
    let i = c.kind.info();
    match c.kind {
        Kind::Whale | Kind::Owl | Kind::Moths | Kind::Heron | Kind::Frogs => c.pos + Vec3::Y * 0.5,
        _ => c.pos + Vec3::Y * (i.size * 0.4).min(1.8),
    }
}

/// Where a point lands in the frame: (x, y) in -1..1 and depth, if in front of the lens.
pub fn project(eye: Vec3, fwd: Vec3, half_h: f32, aspect: f32, p: Vec3) -> Option<(f32, f32, f32)> {
    let right = fwd.cross(Vec3::Y).normalize_or_zero();
    let up = right.cross(fwd);
    let d = p - eye;
    let z = d.dot(fwd);
    if z <= 0.2 {
        return None;
    }
    let th = half_h.tan();
    let tv = th / aspect;
    Some((d.dot(right) / z / th, d.dot(up) / z / tv, z))
}

pub fn evaluate(v: &View) -> Shot {
    let light_day = env::daylight(v.hour) * (1.0 - 0.3 * v.fog);
    let lens_range = fog_end(v.fog, true, v.zoom);
    let half_v = (v.half_h.tan() / v.aspect).atan();
    let mut best: Vec<(Kind, f32, [f32; 5], (f32, f32), String, Vec<String>)> = Vec::new();
    let mut stun = false;
    for kind in Kind::ALL {
        // Pick this species' member best placed in the frame.
        let mut pick: Option<(&Creature, f32, f32, f32, f32)> = None;
        let mut in_frame = 0usize;
        let mut glowing = 0usize;
        for c in v.cs.iter().filter(|c| c.kind == kind && c.visible()) {
            let p = body_point(c);
            let Some((x, y, z)) = project(v.eye, v.fwd, v.half_h, v.aspect, p) else { continue };
            if x.abs() > 0.97 || y.abs() > 0.97 {
                continue;
            }
            let dist = (p - v.eye).length();
            if dist > lens_range || !los(v.world, v.eye, p) {
                continue;
            }
            in_frame += 1;
            if c.a > 0.6 {
                glowing += 1;
            }
            let off = (x * x + y * y).sqrt();
            if pick.map_or(true, |(_, o, ..)| off < o) {
                pick = Some((c, off, x, y, z.max(dist)));
            }
        }
        let Some((c, off, x, y, dist)) = pick else { continue };
        let info = kind.info();
        let mut notes: Vec<String> = Vec::new();
        // The lynx lives in the dark: only a flash at a fair range finds it.
        if kind == Kind::Lynx {
            if !v.flash || !(3.8..=12.5).contains(&dist) {
                continue;
            }
            stun = true;
        }
        if info.flash == FlashRule::Required && !v.flash {
            continue;
        }
        let pose = match kind {
            Kind::Frogs => (glowing as f32 / 5.0).min(1.0) * if glowing >= 3 { 1.0 } else { 0.6 },
            Kind::Wolves => (in_frame as f32 / 3.0).min(1.0),
            _ => c.pose,
        };
        let pose_name = match kind {
            Kind::Frogs => format!("{glowing} singing"),
            Kind::Wolves => format!("{in_frame} of the pack"),
            _ => c.pose_name.to_string(),
        };
        // Framing: dead centre is best, the edge is poor.
        let framing = 22.0 * (1.0 - (off / 1.05).clamp(0.0, 1.0).powf(1.2)).max(0.08);
        // Size: how much of the frame height it fills.
        let size_m = info.size * if kind == Kind::Frogs { 1.0 } else { 1.0 };
        let frac = (size_m / dist) / (2.0 * half_v.tan());
        let mut size_pts = 20.0 * (frac / 0.28).clamp(0.0, 1.0);
        if frac > 0.85 {
            size_pts *= (1.0 - (frac - 0.85) * 2.5).clamp(0.2, 1.0);
            notes.push("Too tight: it is cut off at the edge.".into());
        }
        // Sharpness: focus settled, hands steady for long enough.
        let focus = match v.focus {
            Some((k, lock)) if k == kind => lock,
            Some((_, lock)) => lock * 0.3,
            None => 0.0,
        };
        let steady = (v.steady_t / info.exposure).clamp(0.0, 1.0);
        let sharp = focus * steady;
        // Light: its own glow, the day, the lantern, or the flash.
        let glow = match kind {
            Kind::Moths | Kind::Frogs => 0.85,
            Kind::Fawn => 0.6,
            Kind::Stilts => 0.5,
            Kind::Elder => 0.8,
            Kind::Stag => 0.35,
            Kind::Whale => 0.4,
            _ => 0.0,
        };
        let flash_l = if v.flash { (1.0 - (dist / 16.0).powi(2)).clamp(0.0, 1.0) } else { 0.0 };
        let lantern_l = if v.lantern { (1.0 - dist / 8.0).clamp(0.0, 1.0) * 0.7 } else { 0.0 };
        let light = light_day.max(glow).max(flash_l).max(lantern_l);
        let clarity = (1.0 - (dist / lens_range).powf(1.3)).clamp(0.0, 1.0);
        let light_pts = 7.0 * (light / 0.5).clamp(0.0, 1.0) + 6.0 * clarity;
        let mut q = framing + size_pts + 25.0 * sharp + 20.0 * pose.clamp(0.0, 1.0) + light_pts;
        if light < 0.3 {
            q = q.min(34.0);
            notes.push("Underexposed: too dark to print. Wait for light, or use a bulb.".into());
        }
        if info.flash == FlashRule::Forbidden && v.flash {
            q *= 0.4;
            notes.push("The flash flattened it and frightened it.".into());
        }
        if clarity < 0.25 {
            notes.push("The fog swallowed most of it.".into());
        }
        if framing < 12.0 {
            notes.push("Off-centre.".into());
        }
        if frac < 0.14 {
            notes.push("Too small: zoom or step closer.".into());
        }
        if sharp < 0.6 {
            notes.push("Soft focus: hold your breath and let the ring settle.".into());
        }
        if pose < 0.55 && kind != Kind::Elder {
            notes.push("Not its moment. Watch what it does.".into());
        }
        best.push((kind, q.clamp(0.0, 100.0), [framing, size_pts, 25.0 * sharp, 20.0 * pose, light_pts], (x, y), pose_name, notes));
    }
    best.sort_by(|a, b| b.1.total_cmp(&a.1));
    let watcher = v.watcher.map_or(false, |(p, alpha)| {
        alpha > 0.4 && project(v.eye, v.fwd, v.half_h, v.aspect, p + Vec3::Y * 1.4).map_or(false, |(x, y, _)| x.abs() < 0.97 && y.abs() < 0.97) && los(v.world, v.eye, p + Vec3::Y * 1.4)
    });
    match best.first().cloned() {
        Some((k, q, parts, at, pose, notes)) => Shot { subject: Some(k), also: best.iter().skip(1).filter(|b| b.1 > 20.0).map(|b| b.0).collect(), quality: q, notes, pose, watcher, at, parts, stun_lynx: stun && k == Kind::Lynx },
        None => Shot { subject: None, also: Vec::new(), quality: 0.0, notes: vec!["Nothing in the frame worth keeping.".into()], pose: String::new(), watcher, at: (0.0, 0.0), parts: [0.0; 5], stun_lynx: false },
    }
}

/// The creature the focus ring would lock onto: nearest the middle of the frame.
pub fn pick_focus(v: &View) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (i, c) in v.cs.iter().enumerate() {
        if !c.visible() || (c.kind == Kind::Lynx && c.st != St::Stunned && !v.flash) {
            continue;
        }
        let p = body_point(c);
        let Some((x, y, _)) = project(v.eye, v.fwd, v.half_h, v.aspect, p) else { continue };
        let off = (x * x + y * y).sqrt();
        let dist = (p - v.eye).length();
        if off > 0.3 || dist > fog_end(v.fog, true, v.zoom) || !los(v.world, v.eye, p) {
            continue;
        }
        if best.map_or(true, |(_, o)| off < o) {
            best = Some((i, off));
        }
    }
    best.map(|(i, _)| i)
}
