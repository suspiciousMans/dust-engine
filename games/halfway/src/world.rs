//! The inn as data: rooms, doorways, stairs, collision and the walking graph.
//!
//! Units are metres. X is east, Z is south (the front door faces +Z), Y is up.
//! Two levels: the ground floor at y = 0 and the upper floor at y = `UPPER`.

use dust_engine::glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

pub const UPPER: f32 = 3.4;
pub const CEIL: f32 = 2.8;
pub const WALL_T: f32 = 0.2;
pub const EYE: f32 = 1.62;
pub const RADIUS: f32 = 0.30;
/// The staircase: treads between z = STAIR_Z1 (top) and STAIR_Z0 (bottom), x in STAIR_X.
pub const STAIR_X: (f32, f32) = (3.3, 5.3);
pub const STAIR_Z1: f32 = 1.0;
pub const STAIR_Z0: f32 = 4.8;
pub const STEPS: usize = 15;
/// Everything outside the building is bounded by a snow fence.
pub const YARD: (f32, f32, f32, f32) = (-19.0, -11.0, 19.0, 23.0);
pub const FOOTPRINT: (f32, f32, f32, f32) = (-11.0, -6.0, 11.0, 6.0);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, PartialOrd, Ord)]
pub enum RoomId {
    Foyer,
    Common,
    Kitchen,
    Larder,
    Stairs,
    Parlor,
    Woodshed,
    Yard,
    Corridor,
    Landing,
    R1,
    R2,
    R3,
    R4,
    Linen,
    Keeper,
    ClockRoom,
}

impl RoomId {
    pub const ALL: [RoomId; 17] = [
        RoomId::Foyer,
        RoomId::Common,
        RoomId::Kitchen,
        RoomId::Larder,
        RoomId::Stairs,
        RoomId::Parlor,
        RoomId::Woodshed,
        RoomId::Yard,
        RoomId::Corridor,
        RoomId::Landing,
        RoomId::R1,
        RoomId::R2,
        RoomId::R3,
        RoomId::R4,
        RoomId::Linen,
        RoomId::Keeper,
        RoomId::ClockRoom,
    ];
    pub const GUEST_ROOMS: [RoomId; 4] = [RoomId::R1, RoomId::R2, RoomId::R3, RoomId::R4];
    pub fn idx(self) -> usize {
        self as usize
    }
    pub fn is_guest_room(self) -> bool {
        Self::GUEST_ROOMS.contains(&self)
    }
    pub fn info(self) -> &'static Room {
        &ROOMS[self.idx()]
    }
    pub fn name(self) -> &'static str {
        self.info().name
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Room {
    pub id: RoomId,
    pub name: &'static str,
    /// 0 ground, 1 upper.
    pub level: u8,
    pub x0: f32,
    pub z0: f32,
    pub x1: f32,
    pub z1: f32,
    /// A room that holds heat (the yard and the woodshed leak).
    pub snug: bool,
}

const fn room(id: RoomId, name: &'static str, level: u8, x0: f32, z0: f32, x1: f32, z1: f32, snug: bool) -> Room {
    Room { id, name, level, x0, z0, x1, z1, snug }
}

/// Indexed by `RoomId as usize`.
pub const ROOMS: [Room; 17] = [
    room(RoomId::Foyer, "Foyer", 0, -3.0, 0.0, 3.0, 6.0, true),
    room(RoomId::Common, "Common Room", 0, -11.0, 0.0, -3.0, 6.0, true),
    room(RoomId::Kitchen, "Kitchen", 0, -3.0, -6.0, 3.0, 0.0, true),
    room(RoomId::Larder, "Larder", 0, -11.0, -6.0, -3.0, 0.0, false),
    room(RoomId::Stairs, "Stairs", 0, 3.0, 0.0, 7.0, 6.0, false),
    room(RoomId::Parlor, "Parlor", 0, 7.0, 0.0, 11.0, 6.0, true),
    room(RoomId::Woodshed, "Woodshed", 0, 3.0, -6.0, 11.0, 0.0, false),
    room(RoomId::Yard, "Outside", 0, YARD.0, YARD.1, YARD.2, YARD.3, false),
    room(RoomId::Corridor, "Upper Hall", 1, -11.0, -1.0, 11.0, 1.0, false),
    room(RoomId::Landing, "Stairwell", 1, 3.0, 1.0, 7.0, 6.0, false),
    room(RoomId::R1, "Room 1", 1, -11.0, 1.0, -6.0, 6.0, true),
    room(RoomId::R2, "Room 2", 1, -6.0, 1.0, -1.0, 6.0, true),
    room(RoomId::R3, "Room 3", 1, -1.0, 1.0, 3.0, 6.0, true),
    room(RoomId::R4, "Room 4", 1, 7.0, 1.0, 11.0, 6.0, true),
    room(RoomId::Linen, "Linen Room", 1, -11.0, -6.0, -5.0, -1.0, true),
    room(RoomId::Keeper, "Keeper's Room", 1, -5.0, -6.0, 1.0, -1.0, true),
    room(RoomId::ClockRoom, "Clock Room", 1, 1.0, -6.0, 11.0, -1.0, false),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Axis {
    /// A wall on the line z = `line`, running along x.
    Z,
    /// A wall on the line x = `line`, running along z.
    X,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OpenKind {
    Door,
    Arch,
    Window,
}

#[derive(Clone, Copy, Debug)]
pub struct Opening {
    pub kind: OpenKind,
    pub level: u8,
    pub axis: Axis,
    pub line: f32,
    pub c: f32,
    pub w: f32,
    /// Rooms either side: (lower coordinate side, higher coordinate side).
    pub a: RoomId,
    pub b: RoomId,
    /// A door with a swinging leaf (can be shut).
    pub leaf: bool,
    /// Which side the leaf hinges on (+1 / -1 along the wall).
    pub hinge: f32,
}

const fn op(kind: OpenKind, level: u8, axis: Axis, line: f32, c: f32, w: f32, a: RoomId, b: RoomId, leaf: bool) -> Opening {
    Opening { kind, level, axis, line, c, w, a, b, leaf, hinge: 1.0 }
}

use Axis::{X, Z};
use OpenKind::{Arch, Door, Window};
use RoomId::*;

pub const OPENINGS: &[Opening] = &[
    // ---- ground: doors
    op(Door, 0, Z, 6.0, 0.0, 1.4, Foyer, Yard, true),     // 0 front door
    op(Arch, 0, X, -3.0, 3.0, 2.2, Common, Foyer, false), // 1
    op(Arch, 0, Z, 0.0, 0.0, 1.4, Kitchen, Foyer, false), // 2
    op(Arch, 0, X, 3.0, 5.4, 1.0, Foyer, Stairs, false),  // 3
    op(Door, 0, X, 7.0, 5.4, 1.0, Stairs, Parlor, true),  // 4
    op(Arch, 0, X, -3.0, -3.0, 1.2, Larder, Kitchen, false), // 5
    op(Door, 0, X, 3.0, -3.0, 1.2, Kitchen, Woodshed, true), // 6
    op(Door, 0, Z, 0.0, -7.0, 1.2, Larder, Common, true), // 7
    op(Door, 0, X, 11.0, -3.0, 1.4, Woodshed, Yard, true), // 8 back door
    // ---- upper: doors on the hall
    op(Door, 1, Z, 1.0, -8.5, 1.0, Corridor, R1, true),   // 9
    op(Door, 1, Z, 1.0, -3.5, 1.0, Corridor, R2, true),   // 10
    op(Door, 1, Z, 1.0, 1.0, 1.0, Corridor, R3, true),    // 11
    op(Door, 1, Z, 1.0, 9.0, 1.0, Corridor, R4, true),    // 12
    op(Door, 1, Z, -1.0, -8.0, 1.0, Linen, Corridor, true), // 13
    op(Door, 1, Z, -1.0, -2.0, 1.0, Keeper, Corridor, true), // 14
    op(Door, 1, Z, -1.0, 5.0, 1.0, ClockRoom, Corridor, true), // 15
    op(Arch, 1, Z, 1.0, 5.0, 4.0, Corridor, Landing, false), // 16 head of the stairs
    // ---- windows (decorative, lit glass)
    op(Window, 0, Z, 6.0, 2.1, 1.0, Foyer, Yard, false),  // 17 the lamp window
    op(Window, 0, Z, 6.0, -5.5, 1.4, Common, Yard, false), // 18
    op(Window, 0, Z, 6.0, -8.8, 1.2, Common, Yard, false), // 19
    op(Window, 0, X, -11.0, 3.0, 1.4, Yard, Common, false), // 20
    op(Window, 0, Z, -6.0, 0.0, 1.2, Yard, Kitchen, false), // 21
    op(Window, 0, Z, -6.0, -7.0, 1.0, Yard, Larder, false), // 22
    op(Window, 0, Z, 6.0, 9.0, 1.2, Parlor, Yard, false),  // 23
    op(Window, 0, Z, 6.0, 5.0, 1.0, Stairs, Yard, false),  // 24
    op(Window, 0, Z, -6.0, 7.0, 1.0, Yard, Woodshed, false), // 25
    op(Window, 1, Z, 6.0, -8.5, 1.2, R1, Yard, false),    // 26
    op(Window, 1, Z, 6.0, -3.5, 1.2, R2, Yard, false),    // 27
    op(Window, 1, Z, 6.0, 1.0, 1.2, R3, Yard, false),     // 28
    op(Window, 1, Z, 6.0, 9.0, 1.2, R4, Yard, false),     // 29
    op(Window, 1, X, -11.0, 3.5, 1.2, Yard, R1, false),   // 30
    op(Window, 1, X, 11.0, 3.5, 1.2, R4, Yard, false),    // 31
    op(Window, 1, X, -11.0, 0.0, 1.0, Yard, Corridor, false), // 32
    op(Window, 1, X, 11.0, 0.0, 1.0, Corridor, Yard, false), // 33
    op(Window, 1, X, -11.0, -3.5, 1.2, Yard, Linen, false), // 34
    op(Window, 1, Z, -6.0, -2.0, 1.2, Yard, Keeper, false), // 35
    op(Window, 1, Z, -6.0, 6.0, 2.0, Yard, ClockRoom, false), // 36
    op(Window, 1, Z, 6.0, 5.0, 1.0, Landing, Yard, false), // 37
];

pub const FRONT_DOOR: usize = 0;
pub const LAMP_WINDOW: usize = 17;
/// Window glass sits between these heights above the floor.
pub const WIN_Y: (f32, f32) = (0.95, 2.05);
pub const DOOR_H: f32 = 2.1;

impl Opening {
    pub fn base_y(&self) -> f32 {
        if self.level == 0 {
            0.0
        } else {
            UPPER
        }
    }
    pub fn center(&self) -> Vec3 {
        match self.axis {
            Axis::Z => Vec3::new(self.c, self.base_y(), self.line),
            Axis::X => Vec3::new(self.line, self.base_y(), self.c),
        }
    }
    pub fn height(&self) -> (f32, f32) {
        match self.kind {
            OpenKind::Window => WIN_Y,
            _ => (0.0, DOOR_H),
        }
    }
    /// Unit vector along the wall.
    pub fn along(&self) -> Vec3 {
        match self.axis {
            Axis::Z => Vec3::X,
            Axis::X => Vec3::Z,
        }
    }
    /// Unit vector from room `a` toward room `b`.
    pub fn across(&self) -> Vec3 {
        match self.axis {
            Axis::Z => Vec3::Z,
            Axis::X => Vec3::X,
        }
    }
    /// Which side of the wall holds `r` (-1 lower coordinate, +1 higher).
    pub fn side_of(&self, r: RoomId) -> f32 {
        let a_low = self.a_is_low();
        if r == self.a {
            if a_low { -1.0 } else { 1.0 }
        } else if a_low { 1.0 } else { -1.0 }
    }
    /// True when room `a` lies on the lower-coordinate side of the wall.
    pub fn a_is_low(&self) -> bool {
        let ra = self.a.info();
        match self.axis {
            Axis::Z => (ra.z0 + ra.z1) * 0.5 < self.line,
            Axis::X => (ra.x0 + ra.x1) * 0.5 < self.line,
        }
    }
    /// A point `d` metres from the doorway on the side of room `r`.
    pub fn point_in(&self, r: RoomId, d: f32) -> Vec3 {
        self.center() + self.across() * self.side_of(r) * d
    }
}

// ---------------------------------------------------------------- walls

/// An axis-aligned wall box on one level (collision and rendering share this).
#[derive(Clone, Copy, Debug)]
pub struct Wall {
    pub x0: f32,
    pub z0: f32,
    pub x1: f32,
    pub z1: f32,
    pub level: u8,
    /// y range above the level floor that blocks (windows block the whole height for walking).
    pub door: Option<usize>,
}

fn merge(mut v: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut out: Vec<(f32, f32)> = Vec::new();
    for (a, b) in v {
        if let Some(last) = out.last_mut() {
            if a <= last.1 + 1e-4 {
                last.1 = last.1.max(b);
                continue;
            }
        }
        out.push((a, b));
    }
    out
}

/// Every wall line on a level as merged intervals: (axis, line, from, to).
pub fn wall_lines(level: u8) -> Vec<(Axis, f32, f32, f32)> {
    use std::collections::BTreeMap;
    let key = |f: f32| (f * 100.0).round() as i32;
    let mut zs: BTreeMap<i32, Vec<(f32, f32)>> = BTreeMap::new();
    let mut xs: BTreeMap<i32, Vec<(f32, f32)>> = BTreeMap::new();
    for r in ROOMS.iter().filter(|r| r.id != RoomId::Yard) {
        // The stairwell is one tall room that belongs to both levels.
        let here = r.level == level || (r.id == RoomId::Stairs && level == 1);
        if !here {
            continue;
        }
        let (x0, z0, x1, z1) = if r.id == RoomId::Stairs && level == 1 { (3.0, 1.0, 7.0, 6.0) } else { (r.x0, r.z0, r.x1, r.z1) };
        zs.entry(key(z0)).or_default().push((x0, x1));
        zs.entry(key(z1)).or_default().push((x0, x1));
        xs.entry(key(x0)).or_default().push((z0, z1));
        xs.entry(key(x1)).or_default().push((z0, z1));
    }
    let mut out = Vec::new();
    for (k, v) in zs {
        for (a, b) in merge(v) {
            out.push((Axis::Z, k as f32 / 100.0, a, b));
        }
    }
    for (k, v) in xs {
        for (a, b) in merge(v) {
            out.push((Axis::X, k as f32 / 100.0, a, b));
        }
    }
    out
}

/// Wall boxes with doorway gaps cut out. Windows keep a solid (blocking) wall.
pub fn walls(level: u8) -> Vec<Wall> {
    let mut out = Vec::new();
    for (axis, line, a, b) in wall_lines(level) {
        // Cut gaps for doors and arches on this line.
        let mut gaps: Vec<(f32, f32)> = OPENINGS
            .iter()
            .filter(|o| o.level == level && o.axis == axis && (o.line - line).abs() < 0.01 && o.kind != OpenKind::Window && o.c >= a - 0.01 && o.c <= b + 0.01)
            .map(|o| (o.c - o.w * 0.5, o.c + o.w * 0.5))
            .collect();
        gaps.sort_by(|p, q| p.partial_cmp(q).unwrap());
        let mut cur = a - WALL_T * 0.5;
        let end = b + WALL_T * 0.5;
        let mut push = |from: f32, to: f32| {
            if to - from < 0.01 {
                return;
            }
            let t = WALL_T * 0.5;
            out.push(match axis {
                Axis::Z => Wall { x0: from, z0: line - t, x1: to, z1: line + t, level, door: None },
                Axis::X => Wall { x0: line - t, z0: from, x1: line + t, z1: to, level, door: None },
            });
        };
        for (g0, g1) in gaps {
            push(cur, g0);
            cur = g1;
        }
        push(cur, end);
    }
    out
}

/// A door leaf's closed blocker (only active while the door is shut).
pub fn door_blocker(i: usize) -> Wall {
    let o = &OPENINGS[i];
    let t = 0.12;
    let (h0, h1) = (o.c - o.w * 0.5, o.c + o.w * 0.5);
    let lv = o.level;
    match o.axis {
        Axis::Z => Wall { x0: h0, z0: o.line - t, x1: h1, z1: o.line + t, level: lv, door: Some(i) },
        Axis::X => Wall { x0: o.line - t, z0: h0, x1: o.line + t, z1: h1, level: lv, door: Some(i) },
    }
}

// ------------------------------------------------------------- queries

pub fn room_at(p: Vec3) -> RoomId {
    let upper = p.y > UPPER * 0.5;
    let (x, z) = (p.x, p.z);
    // On the stairs: the stairwell.
    if x >= STAIR_X.0 && x <= STAIR_X.1 && z >= STAIR_Z1 && z <= STAIR_Z0 {
        return if p.y > UPPER - 0.35 { RoomId::Landing } else { RoomId::Stairs };
    }
    for r in ROOMS.iter() {
        if r.id == RoomId::Yard {
            continue;
        }
        let on = if r.id == RoomId::Landing { upper } else { (r.level == 1) == upper };
        if !on && r.id != RoomId::Stairs {
            continue;
        }
        if r.id == RoomId::Stairs && upper {
            continue;
        }
        if x >= r.x0 && x < r.x1 && z >= r.z0 && z < r.z1 {
            return r.id;
        }
    }
    RoomId::Yard
}

pub fn in_footprint(x: f32, z: f32) -> bool {
    x > FOOTPRINT.0 && x < FOOTPRINT.2 && z > FOOTPRINT.1 && z < FOOTPRINT.3
}

pub fn on_stairs(x: f32, z: f32) -> bool {
    x >= STAIR_X.0 && x <= STAIR_X.1 && z >= STAIR_Z1 && z <= STAIR_Z0
}

/// Height of the stair surface at z (0 at the bottom, UPPER at the top).
pub fn stair_y(z: f32) -> f32 {
    let t = ((STAIR_Z0 - z) / (STAIR_Z0 - STAIR_Z1)).clamp(0.0, 1.0);
    // Stepped, like the real thing, but smoothed a little so the camera glides.
    let step = (t * STEPS as f32).floor() / STEPS as f32;
    let frac = (t * STEPS as f32).fract();
    (step + frac * frac * frac * (1.0 / STEPS as f32)) * UPPER
}

/// Colliders for one level plus furniture, as boxes on the XZ plane.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub x0: f32,
    pub z0: f32,
    pub x1: f32,
    pub z1: f32,
    pub level: u8,
}

impl Block {
    pub fn new(cx: f32, cz: f32, hx: f32, hz: f32, level: u8) -> Self {
        Self { x0: cx - hx, z0: cz - hz, x1: cx + hx, z1: cz + hz, level }
    }
    pub fn contains(&self, x: f32, z: f32) -> bool {
        x >= self.x0 && x <= self.x1 && z >= self.z0 && z <= self.z1
    }
}

/// Pushes a circle out of a box; returns the corrected centre.
pub fn push_out(p: Vec2, r: f32, b: &Block) -> Vec2 {
    let cx = p.x.clamp(b.x0, b.x1);
    let cz = p.y.clamp(b.z0, b.z1);
    let d = Vec2::new(p.x - cx, p.y - cz);
    let dist = d.length();
    if dist >= r {
        return p;
    }
    if dist > 1e-5 {
        return Vec2::new(cx, cz) + d / dist * r;
    }
    // Centre inside the box: leave by the nearest face.
    let left = p.x - b.x0;
    let right = b.x1 - p.x;
    let up = p.y - b.z0;
    let down = b.z1 - p.y;
    let m = left.min(right).min(up).min(down);
    if m == left {
        Vec2::new(b.x0 - r, p.y)
    } else if m == right {
        Vec2::new(b.x1 + r, p.y)
    } else if m == up {
        Vec2::new(p.x, b.z0 - r)
    } else {
        Vec2::new(p.x, b.z1 + r)
    }
}

/// Static colliders: walls, stair sides, the fence and outer bounds are handled in `Collision`.
pub struct Collision {
    pub fixed: Vec<Block>,
    pub furniture: Vec<Block>,
    /// Door leaves currently shut (indices into OPENINGS).
    pub shut: Vec<usize>,
}

impl Collision {
    pub fn new() -> Self {
        let mut fixed = Vec::new();
        for lv in 0..2u8 {
            for w in walls(lv) {
                fixed.push(Block { x0: w.x0, z0: w.z0, x1: w.x1, z1: w.z1, level: lv });
            }
            // Windows keep their wall.
            for o in OPENINGS.iter().filter(|o| o.kind == OpenKind::Window && o.level == lv) {
                let t = WALL_T * 0.5;
                let (h0, h1) = (o.c - o.w * 0.5, o.c + o.w * 0.5);
                fixed.push(match o.axis {
                    Axis::Z => Block { x0: h0, z0: o.line - t, x1: h1, z1: o.line + t, level: lv },
                    Axis::X => Block { x0: o.line - t, z0: h0, x1: o.line + t, z1: h1, level: lv },
                });
            }
        }
        // Stair sides, on both levels (you cannot step off the flight).
        for lv in 0..2u8 {
            fixed.push(Block { x0: STAIR_X.0 - 0.1, z0: STAIR_Z1, x1: STAIR_X.0, z1: STAIR_Z0, level: lv });
            fixed.push(Block { x0: STAIR_X.1, z0: STAIR_Z1, x1: STAIR_X.1 + 0.1, z1: STAIR_Z0, level: lv });
        }
        // The upper rail either side of the stairwell opening, keeping you off the drop.
        fixed.push(Block { x0: STAIR_X.1, z0: STAIR_Z1 - 0.1, x1: 7.0, z1: STAIR_Z1 + 0.05, level: 1 });
        fixed.push(Block { x0: 3.0, z0: STAIR_Z1 - 0.1, x1: STAIR_X.0, z1: STAIR_Z1 + 0.05, level: 1 });
        // The stairs' underside is solid at ground level.
        fixed.push(Block { x0: STAIR_X.0, z0: STAIR_Z1, x1: STAIR_X.1, z1: STAIR_Z0 - 0.35, level: 0 });
        Self { fixed, furniture: Vec::new(), shut: Vec::new() }
    }

    /// Move a circle on `level` from `from` to `to`, sliding along walls.
    pub fn slide(&self, from: Vec2, to: Vec2, level: u8, r: f32) -> Vec2 {
        let mut p = to;
        let outside = |q: Vec2| !in_footprint(q.x, q.y);
        for _ in 0..3 {
            for b in self.fixed.iter().chain(self.furniture.iter()).filter(|b| b.level == level) {
                p = push_out(p, r, b);
            }
            for &i in &self.shut {
                let w = door_blocker(i);
                if w.level == level {
                    p = push_out(p, r, &Block { x0: w.x0, z0: w.z0, x1: w.x1, z1: w.z1, level });
                }
            }
        }
        // Keep the player in the yard.
        if level == 0 && outside(p) {
            p.x = p.x.clamp(YARD.0 + 0.5, YARD.2 - 0.5);
            p.y = p.y.clamp(YARD.1 + 0.5, YARD.3 - 0.5);
        }
        let _ = from;
        p
    }
}

impl Default for Collision {
    fn default() -> Self {
        Self::new()
    }
}

/// Height of the floor under a walker, given the height they stand at.
pub fn floor_y(x: f32, z: f32, y: f32) -> f32 {
    if on_stairs(x, z) {
        return stair_y(z).min(UPPER);
    }
    if y > UPPER * 0.5 {
        UPPER
    } else {
        0.0
    }
}

pub fn level_of(y: f32) -> u8 {
    if y > UPPER * 0.5 {
        1
    } else {
        0
    }
}

// ------------------------------------------------------------ walk graph

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub p: Vec3,
    pub room: RoomId,
}

/// A hand-placed walking graph: one anchor per room, two nodes per doorway.
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Vec<usize>>,
    pub anchor: [usize; 17],
}

pub fn anchor_pos(r: RoomId) -> Vec3 {
    match r {
        RoomId::Foyer => Vec3::new(0.0, 0.0, 3.2),
        RoomId::Common => Vec3::new(-6.5, 0.0, 3.4),
        RoomId::Kitchen => Vec3::new(0.0, 0.0, -2.6),
        RoomId::Larder => Vec3::new(-7.0, 0.0, -2.6),
        RoomId::Stairs => Vec3::new(5.0, 0.0, 5.4),
        RoomId::Parlor => Vec3::new(9.0, 0.0, 3.0),
        RoomId::Woodshed => Vec3::new(7.0, 0.0, -3.0),
        RoomId::Yard => Vec3::new(0.0, 0.0, 10.0),
        RoomId::Corridor => Vec3::new(0.0, UPPER, 0.0),
        RoomId::Landing => Vec3::new(5.0, UPPER, 0.0),
        RoomId::R1 => Vec3::new(-8.5, UPPER, 3.8),
        RoomId::R2 => Vec3::new(-3.5, UPPER, 3.8),
        RoomId::R3 => Vec3::new(1.0, UPPER, 3.8),
        RoomId::R4 => Vec3::new(9.0, UPPER, 3.8),
        RoomId::Linen => Vec3::new(-8.0, UPPER, -3.5),
        RoomId::Keeper => Vec3::new(-2.0, UPPER, -3.5),
        RoomId::ClockRoom => Vec3::new(6.0, UPPER, -3.5),
    }
}

impl Graph {
    pub fn new() -> Self {
        let mut nodes = Vec::new();
        let mut anchor = [0usize; 17];
        for r in RoomId::ALL {
            anchor[r.idx()] = nodes.len();
            nodes.push(Node { p: anchor_pos(r), room: r });
        }
        let mut edges = vec![Vec::new(); 64];
        let mut link = |a: usize, b: usize, edges: &mut Vec<Vec<usize>>| {
            if edges.len() <= a.max(b) {
                edges.resize(a.max(b) + 1, Vec::new());
            }
            edges[a].push(b);
            edges[b].push(a);
        };
        for (i, o) in OPENINGS.iter().enumerate().filter(|(_, o)| o.kind != OpenKind::Window) {
            let _ = i;
            let n0 = nodes.len();
            nodes.push(Node { p: o.point_in(o.a, 0.9), room: o.a });
            let n1 = nodes.len();
            nodes.push(Node { p: o.point_in(o.b, 0.9), room: o.b });
            link(n0, n1, &mut edges);
            if i == 8 {
                // The back door: round the east end of the house.
                let w1 = nodes.len();
                nodes.push(Node { p: Vec3::new(13.5, 0.0, -3.0), room: RoomId::Yard });
                let w2 = nodes.len();
                nodes.push(Node { p: Vec3::new(13.5, 0.0, 9.0), room: RoomId::Yard });
                link(anchor[o.a.idx()], n0, &mut edges);
                link(n1, w1, &mut edges);
                link(w1, w2, &mut edges);
                link(w2, anchor[RoomId::Yard.idx()], &mut edges);
                continue;
            }
            link(anchor[o.a.idx()], n0, &mut edges);
            link(anchor[o.b.idx()], n1, &mut edges);
        }
        // The flight: bottom to top.
        let bot = nodes.len();
        nodes.push(Node { p: Vec3::new(4.3, 0.0, 5.2), room: RoomId::Stairs });
        let top = nodes.len();
        nodes.push(Node { p: Vec3::new(4.3, UPPER, 0.6), room: RoomId::Landing });
        link(bot, top, &mut edges);
        link(anchor[RoomId::Stairs.idx()], bot, &mut edges);
        link(anchor[RoomId::Landing.idx()], top, &mut edges);
        link(anchor[RoomId::Corridor.idx()], top, &mut edges);
        edges.resize(nodes.len(), Vec::new());
        Self { nodes, edges, anchor }
    }

    /// Dijkstra over the graph; returns waypoints from `from` to `to` rooms (excluding the start).
    pub fn route(&self, from: Vec3, to_room: RoomId) -> Vec<Vec3> {
        let start = self.nearest(from);
        let goal = self.anchor[to_room.idx()];
        let n = self.nodes.len();
        let mut dist = vec![f32::MAX; n];
        let mut prev = vec![usize::MAX; n];
        let mut done = vec![false; n];
        dist[start] = 0.0;
        for _ in 0..n {
            let mut u = usize::MAX;
            let mut best = f32::MAX;
            for i in 0..n {
                if !done[i] && dist[i] < best {
                    best = dist[i];
                    u = i;
                }
            }
            if u == usize::MAX {
                break;
            }
            done[u] = true;
            for &v in &self.edges[u] {
                let w = (self.nodes[u].p - self.nodes[v].p).length() + if (self.nodes[u].p.y - self.nodes[v].p.y).abs() > 1.0 { 4.0 } else { 0.0 };
                if dist[u] + w < dist[v] {
                    dist[v] = dist[u] + w;
                    prev[v] = u;
                }
            }
        }
        let mut path = Vec::new();
        let mut cur = goal;
        while cur != usize::MAX && cur != start {
            path.push(self.nodes[cur].p);
            cur = prev[cur];
        }
        path.reverse();
        path
    }

    pub fn nearest(&self, p: Vec3) -> usize {
        let mut best = 0;
        let mut bd = f32::MAX;
        for (i, n) in self.nodes.iter().enumerate() {
            if (n.p.y - p.y).abs() > 1.5 && !(on_stairs(p.x, p.z) && (n.p.y - p.y).abs() < 4.0) {
                continue;
            }
            let d = (n.p - p).length();
            if d < bd {
                bd = d;
                best = i;
            }
        }
        best
    }
}

impl Default for Graph {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rooms_table_matches_ids() {
        for (i, r) in ROOMS.iter().enumerate() {
            assert_eq!(r.id.idx(), i);
            assert_eq!(RoomId::ALL[i], r.id);
        }
    }

    #[test]
    fn stairs_climb_the_full_height() {
        assert!(stair_y(STAIR_Z0).abs() < 0.01);
        assert!((stair_y(STAIR_Z1) - UPPER).abs() < 0.01);
        let mut last = -1.0;
        let mut z = STAIR_Z0;
        while z >= STAIR_Z1 {
            let y = stair_y(z);
            assert!(y >= last - 1e-4, "monotonic");
            last = y;
            z -= 0.05;
        }
    }

    #[test]
    fn every_room_is_reachable_from_the_foyer() {
        let g = Graph::new();
        for r in RoomId::ALL {
            let route = g.route(anchor_pos(RoomId::Foyer), r);
            if r != RoomId::Foyer {
                assert!(!route.is_empty(), "no route to {:?}", r);
            }
        }
    }

    #[test]
    fn graph_hops_are_walkable_in_the_collision_world() {
        // Walk each graph edge with a circle and make sure nothing blocks it.
        let g = Graph::new();
        let col = Collision::new();
        for (u, es) in g.edges.iter().enumerate() {
            for &v in es {
                let (a, b) = (g.nodes[u].p, g.nodes[v].p);
                if (a.y - b.y).abs() > 1.0 {
                    continue; // stairs: tested by the flight test
                }
                let lv = level_of(a.y);
                let mut p = Vec2::new(a.x, a.z);
                let target = Vec2::new(b.x, b.z);
                for _ in 0..400 {
                    let d = target - p;
                    if d.length() < 0.05 {
                        break;
                    }
                    p = col.slide(p, p + d.normalize() * (0.05f32).min(d.length()), lv, RADIUS);
                }
                assert!((p - target).length() < 0.3, "edge {:?} -> {:?} blocked at {:?}", g.nodes[u].room, g.nodes[v].room, p);
            }
        }
    }

    #[test]
    fn walls_leave_the_doorways_open() {
        let col = Collision::new();
        for (i, o) in OPENINGS.iter().enumerate().filter(|(_, o)| o.kind != OpenKind::Window) {
            let lv = o.level;
            let a = o.point_in(o.a, 0.8);
            let b = o.point_in(o.b, 0.8);
            let mut p = Vec2::new(a.x, a.z);
            let t = Vec2::new(b.x, b.z);
            for _ in 0..200 {
                let d = t - p;
                if d.length() < 0.05 {
                    break;
                }
                p = col.slide(p, p + d.normalize() * 0.05, lv, RADIUS);
            }
            assert!((p - t).length() < 0.2, "opening {} blocked ({:?})", i, p);
        }
    }

    #[test]
    fn shut_doors_block() {
        let mut col = Collision::new();
        col.shut.push(FRONT_DOOR);
        let o = &OPENINGS[FRONT_DOOR];
        let a = o.point_in(o.a, 0.8);
        let b = o.point_in(o.b, 0.8);
        let mut p = Vec2::new(a.x, a.z);
        let t = Vec2::new(b.x, b.z);
        for _ in 0..200 {
            let d = t - p;
            if d.length() < 0.05 {
                break;
            }
            p = col.slide(p, p + d.normalize() * 0.05, 0, RADIUS);
        }
        assert!((p - t).length() > 0.5);
    }

    #[test]
    fn rooms_resolve_from_positions() {
        assert_eq!(room_at(Vec3::new(0.0, 0.0, 3.0)), RoomId::Foyer);
        assert_eq!(room_at(Vec3::new(-6.0, UPPER, 3.0)), RoomId::R2);
        assert_eq!(room_at(Vec3::new(0.0, 0.0, 12.0)), RoomId::Yard);
        assert_eq!(room_at(Vec3::new(4.0, 1.0, 3.0)), RoomId::Stairs);
        assert_eq!(room_at(Vec3::new(5.0, UPPER, 0.0)), RoomId::Corridor);
    }
}
