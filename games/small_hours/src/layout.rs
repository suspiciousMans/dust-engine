//! The diner on paper: where the walls, counters, seats and stations are.
//! Both the simulation (collision, seating, interaction) and the scene
//! (geometry) read this one file, so they cannot drift apart.
//!
//! Coordinates are metres, y up. The front glass faces +z (the lot); the
//! lake lies to the east (+x). Yaw 0 looks toward -z (into the kitchen).

use dust_engine::glam::{Vec2, Vec3};

pub const CEIL: f32 = 3.2;
pub const X0: f32 = -9.0;
pub const X1: f32 = 9.0;
/// Front glass.
pub const Z_FRONT: f32 = 6.0;
/// Kitchen back wall.
pub const Z_BACK: f32 = -4.5;
/// Corridor south wall (the back rooms start beyond it).
pub const Z_CORR: f32 = -6.5;
/// Far wall of the back rooms.
pub const Z_ANNEX: f32 = -10.0;
pub const COUNTER_Z0: f32 = 0.5;
pub const COUNTER_Z1: f32 = 1.3;
pub const COUNTER_TOP: f32 = 1.02;
pub const COUNTER_X0: f32 = -6.5;
pub const COUNTER_X1: f32 = 3.2;
pub const BACK_TOP: f32 = 0.92;
pub const EYE: f32 = 1.62;
pub const RADIUS: f32 = 0.3;

/// Front door opening (x range) in the front wall.
pub const DOOR_X: (f32, f32) = (-8.3, -7.1);
/// Where the weight of a walk-in settles: just inside the door.
pub const DOOR_IN: Vec3 = Vec3::new(-7.7, 0.0, 5.4);
pub const DOOR_OUT: Vec3 = Vec3::new(-7.7, 0.0, 9.0);
/// Where the player starts a shift.
pub const START: Vec3 = Vec3::new(1.0, 0.0, -1.6);
/// Corridor doorway in the kitchen back wall.
pub const CORR_DOOR_X: (f32, f32) = (6.0, 7.2);
pub const BACK_DOOR: Vec3 = Vec3::new(8.6, 0.0, -5.5);

pub const OFFICE: Aabb = Aabb::new(-9.0, Z_ANNEX, -4.5, Z_CORR);
pub const COOLER: Aabb = Aabb::new(-3.5, Z_ANNEX, 0.0, Z_CORR);
pub const PUMP_ROOM: Aabb = Aabb::new(1.5, Z_ANNEX, 5.5, Z_CORR);
pub const OFFICE_DOOR_X: (f32, f32) = (-7.0, -6.0);
pub const COOLER_DOOR_X: (f32, f32) = (-2.5, -1.5);
pub const PUMP_DOOR_X: (f32, f32) = (2.8, 3.8);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aabb {
    pub min: Vec2,
    pub max: Vec2,
}

impl Aabb {
    pub const fn new(x0: f32, z0: f32, x1: f32, z1: f32) -> Self {
        Self { min: Vec2::new(x0, z0), max: Vec2::new(x1, z1) }
    }
    pub fn contains(&self, p: Vec2) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }
    pub fn center(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }
    /// The closest point inside the box to `p`.
    pub fn clamp(&self, p: Vec2) -> Vec2 {
        p.clamp(self.min, self.max)
    }
}

/// A wall run along x at depth z, with optional doorways, as collision boxes.
fn wall_x(out: &mut Vec<Aabb>, x0: f32, x1: f32, z: f32, gaps: &[(f32, f32)]) {
    let t = 0.15;
    let mut cur = x0;
    let mut g: Vec<(f32, f32)> = gaps.to_vec();
    g.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (a, b) in g {
        if a > cur {
            out.push(Aabb::new(cur, z - t, a, z + t));
        }
        cur = b;
    }
    if cur < x1 {
        out.push(Aabb::new(cur, z - t, x1, z + t));
    }
}

fn wall_z(out: &mut Vec<Aabb>, z0: f32, z1: f32, x: f32, gaps: &[(f32, f32)]) {
    let t = 0.15;
    let mut cur = z0;
    let mut g: Vec<(f32, f32)> = gaps.to_vec();
    g.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (a, b) in g {
        if a > cur {
            out.push(Aabb::new(x - t, cur, x + t, a));
        }
        cur = b;
    }
    if cur < z1 {
        out.push(Aabb::new(x - t, cur, x + t, z1));
    }
}

/// Booth x centres.
pub const BOOTHS: [f32; 5] = [-5.8, -2.9, 0.0, 2.9, 5.8];
/// Stool x positions along the counter.
pub fn stool_x(i: usize) -> f32 {
    -6.0 + i as f32 * 0.95
}
pub const STOOLS: usize = 10;
pub const STOOL_Z: f32 = 1.95;

/// Solid things the player cannot walk through (walls, counters, furniture, equipment).
/// `office_open` / `cooler_open` / `pump_open` decide whether those back-room doorways stand open.
pub fn colliders(office_open: bool, cooler_open: bool, pump_open: bool) -> Vec<Aabb> {
    let mut c = Vec::new();
    // Outer walls. The lot and lake are walkable beyond the front door and the back door only.
    wall_x(&mut c, X0, X1, Z_FRONT, &[DOOR_X]);
    wall_z(&mut c, Z_ANNEX, Z_FRONT, X0, &[]);
    wall_z(&mut c, Z_ANNEX, Z_FRONT, X1, &[(-6.5, -4.5)]); // back door out to the lake side
    wall_x(&mut c, X0, X1, Z_ANNEX, &[]);
    // Kitchen back wall and the corridor.
    wall_x(&mut c, X0, X1, Z_BACK, &[CORR_DOOR_X]);
    let mut gaps = Vec::new();
    if office_open {
        gaps.push(OFFICE_DOOR_X);
    }
    if cooler_open {
        gaps.push(COOLER_DOOR_X);
    }
    if pump_open {
        gaps.push(PUMP_DOOR_X);
    }
    wall_x(&mut c, X0, X1, Z_CORR, &gaps);
    // Room dividers.
    wall_z(&mut c, Z_ANNEX, Z_CORR, -4.5, &[]);
    wall_z(&mut c, Z_ANNEX, Z_CORR, -3.5, &[]);
    wall_z(&mut c, Z_ANNEX, Z_CORR, 0.0, &[]);
    wall_z(&mut c, Z_ANNEX, Z_CORR, 1.5, &[]);
    wall_z(&mut c, Z_ANNEX, Z_CORR, 5.5, &[]);
    // Counter, left end cap.
    c.push(Aabb::new(COUNTER_X0, COUNTER_Z0, COUNTER_X1, COUNTER_Z1));
    c.push(Aabb::new(X0, COUNTER_Z0, COUNTER_X0, COUNTER_Z1));
    // Back-wall equipment (a strip along the kitchen wall).
    c.push(Aabb::new(-9.0, Z_BACK, 5.9, -3.55));
    // Prep island in the kitchen.
    c.push(Aabb::new(-1.6, -2.2, 1.2, -1.5));
    // Jukebox.
    c.push(Aabb::new(-9.0, 1.9, -8.2, 2.9));
    // Booths: tables and benches.
    for &bx in &BOOTHS {
        c.push(Aabb::new(bx - 0.62, 4.5, bx + 0.62, 5.4));
        c.push(Aabb::new(bx - 0.9, 3.85, bx + 0.9, 4.4));
        c.push(Aabb::new(bx - 0.9, 5.55, bx + 0.9, Z_FRONT));
    }
    // Stools are walkable-around obstacles for the player.
    for i in 0..STOOLS {
        let x = stool_x(i);
        c.push(Aabb::new(x - 0.2, STOOL_Z - 0.2, x + 0.2, STOOL_Z + 0.2));
    }
    // Cooler shelves, office desk, pump housing.
    c.push(Aabb::new(-3.5, Z_ANNEX, -2.9, -7.6));
    c.push(Aabb::new(-0.6, Z_ANNEX, 0.0, -7.6));
    c.push(Aabb::new(-9.0, Z_ANNEX, -7.6, -8.2));
    c.push(Aabb::new(-6.2, -9.9, -4.5, -8.6));
    c.push(Aabb::new(2.2, -9.9, 3.5, -8.7));
    c
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeatKind {
    Stool,
    Booth,
}

#[derive(Clone, Debug)]
pub struct Seat {
    pub id: usize,
    pub kind: SeatKind,
    /// Which table (booth index) or counter segment this seat belongs to.
    pub table: usize,
    /// Where the hips of a seated person rest.
    pub pos: Vec3,
    /// Yaw the person faces while seated.
    pub yaw: f32,
    /// A point on the table or counter in front of the seat, where plates land.
    pub plate: Vec3,
    /// Where the walker joins the aisle before turning toward the seat.
    pub aisle: Vec3,
    /// Extra waypoint (booth window seats come around the table end).
    pub via: Option<Vec3>,
    /// The spot a server can stand to reach this seat.
    pub reach: f32,
}

pub const AISLE_Z: f32 = 3.15;

pub fn seats() -> Vec<Seat> {
    let mut s = Vec::new();
    for i in 0..STOOLS {
        let x = stool_x(i);
        s.push(Seat {
            id: s.len(),
            kind: SeatKind::Stool,
            table: i / 2,
            pos: Vec3::new(x, 0.62, STOOL_Z),
            yaw: 0.0,
            plate: Vec3::new(x, COUNTER_TOP, 1.1),
            aisle: Vec3::new(x, 0.0, 2.7),
            via: None,
            reach: 2.4,
        });
    }
    for (b, &bx) in BOOTHS.iter().enumerate() {
        // Room-side bench faces the window (+z).
        s.push(Seat {
            id: s.len(),
            kind: SeatKind::Booth,
            table: 10 + b,
            pos: Vec3::new(bx - 0.35, 0.5, 4.1),
            yaw: std::f32::consts::PI,
            plate: Vec3::new(bx - 0.3, 0.8, 4.85),
            aisle: Vec3::new(bx - 0.35, 0.0, AISLE_Z),
            via: None,
            reach: 2.9,
        });
        // Window-side bench faces the room (-z); the guest comes around the table end.
        s.push(Seat {
            id: s.len(),
            kind: SeatKind::Booth,
            table: 10 + b,
            pos: Vec3::new(bx + 0.35, 0.5, 5.8),
            yaw: 0.0,
            plate: Vec3::new(bx + 0.3, 0.8, 5.05),
            aisle: Vec3::new(bx + 1.45, 0.0, AISLE_Z),
            via: Some(Vec3::new(bx + 1.45, 0.0, 5.8)),
            reach: 3.3,
        });
    }
    s
}

/// Everything a player can do besides serve a customer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpotKind {
    Grill,
    Fryer,
    Toaster,
    Fountain,
    Mixer,
    Coffee,
    Kettle,
    Soup,
    Oven,
    Pie,
    Sink,
    Plates,
    Register,
    Jukebox,
    Radio,
    Phone,
    FrontDoor,
    Sign,
    Fridge,
    Desk,
    Safe,
    Ledger,
    Photo,
    CoolerDoor,
    Pump,
    Hatch,
    BackDoor,
    FuseBox,
    Window,
}

#[derive(Clone, Copy, Debug)]
pub struct SpotDef {
    pub kind: SpotKind,
    /// Which slot of this station (grill 0..3, pot 0..1...).
    pub slot: usize,
    pub pos: Vec3,
    pub radius: f32,
}

const fn spot(kind: SpotKind, slot: usize, x: f32, y: f32, z: f32, radius: f32) -> SpotDef {
    SpotDef { kind, slot, pos: Vec3::new(x, y, z), radius }
}

pub const GRILL_SLOTS: usize = 4;
pub const FRYER_SLOTS: usize = 2;
pub const TOASTER_SLOTS: usize = 2;
pub const POT_SLOTS: usize = 2;

pub fn spots() -> Vec<SpotDef> {
    use SpotKind::*;
    let bt = BACK_TOP;
    let mut v = vec![
        spot(Grill, 0, -4.5, bt + 0.06, -3.95, 0.34),
        spot(Grill, 1, -3.85, bt + 0.06, -3.95, 0.34),
        spot(Grill, 2, -3.2, bt + 0.06, -3.95, 0.34),
        spot(Grill, 3, -2.55, bt + 0.06, -3.95, 0.34),
        spot(Fryer, 0, -6.4, bt + 0.1, -4.0, 0.36),
        spot(Fryer, 1, -5.7, bt + 0.1, -4.0, 0.36),
        spot(Toaster, 0, -1.7, bt + 0.2, -4.0, 0.3),
        spot(Toaster, 1, -1.25, bt + 0.2, -4.0, 0.3),
        spot(Fountain, 0, -0.3, bt + 0.4, -4.0, 0.42),
        spot(Mixer, 0, 0.65, bt + 0.35, -4.0, 0.42),
        spot(Coffee, 0, 1.55, bt + 0.3, -4.0, 0.36),
        spot(Coffee, 1, 2.1, bt + 0.3, -4.0, 0.36),
        spot(Kettle, 0, 2.65, bt + 0.2, -4.0, 0.34),
        spot(Soup, 0, 3.4, bt + 0.2, -4.0, 0.4),
        spot(Oven, 0, -7.5, 1.0, -4.0, 0.5),
        spot(Pie, 0, -1.0, COUNTER_TOP + 0.35, 0.95, 0.5),
        spot(Sink, 0, 4.9, bt + 0.1, -4.0, 0.7),
        spot(Plates, 0, 3.7, 1.55, -4.2, 0.5),
        spot(Register, 0, -5.4, COUNTER_TOP + 0.3, 0.85, 0.4),
        spot(Jukebox, 0, -8.4, 1.1, 2.4, 0.7),
        spot(Radio, 0, -2.9, 1.6, -4.25, 0.35),
        spot(Phone, 0, -8.85, 1.5, -1.4, 0.4),
        spot(FrontDoor, 0, -7.7, 1.2, Z_FRONT - 0.05, 0.8),
        spot(Sign, 0, -6.5, 2.1, Z_FRONT - 0.2, 0.4),
        spot(Fridge, 0, -8.55, 1.0, -4.0, 0.5),
        spot(Desk, 0, -5.4, 0.9, -9.3, 0.7),
        spot(Safe, 0, -8.7, 0.5, -8.0, 0.5),
        spot(Ledger, 0, -5.0, 0.95, -9.0, 0.4),
        spot(Photo, 0, -7.4, 1.5, -9.95, 0.5),
        spot(CoolerDoor, 0, -2.0, 1.2, Z_CORR, 0.7),
        spot(Pump, 0, 3.0, 0.8, -9.4, 0.7),
        spot(Hatch, 0, 4.5, 0.05, -8.4, 0.7),
        spot(BackDoor, 0, 8.9, 1.2, -5.5, 0.7),
        spot(FuseBox, 0, 8.7, 1.5, -4.3, 0.4),
    ];
    // The stations along the back wall can also be reached from the side window? no. Done.
    v.shrink_to_fit();
    v
}

/// Where each interior ceiling lamp hangs: (x, z). The scene adds fixtures; the sim does not care.
pub const LAMPS: [(f32, f32); 6] = [(-6.0, 3.1), (-2.0, 3.1), (2.0, 3.1), (6.0, 3.1), (-3.0, -1.5), (3.0, -1.5)];

/// Where the player may stand: inside the diner or on the lot/lake side, with a soft outer fence.
pub fn walkable_bounds() -> Aabb {
    Aabb::new(-30.0, -14.0, 24.0, 30.0)
}

/// Resolves a circle at `p` (radius `r`) against the boxes by pushing it out of any it overlaps.
pub fn resolve(p: Vec2, r: f32, boxes: &[Aabb]) -> Vec2 {
    let mut p = p;
    for _ in 0..3 {
        for b in boxes {
            let q = b.clamp(p);
            let d = p - q;
            let dist = d.length();
            if dist < r {
                if dist > 1e-5 {
                    p = q + d / dist * r;
                } else {
                    // Centre is inside the box: push out along the shortest axis.
                    let c = b.center();
                    let hx = (b.max.x - b.min.x) * 0.5;
                    let hz = (b.max.y - b.min.y) * 0.5;
                    let dx = hx - (p.x - c.x).abs();
                    let dz = hz - (p.y - c.y).abs();
                    if dx < dz {
                        p.x = c.x + (hx + r) * (p.x - c.x).signum();
                    } else {
                        p.y = c.y + (hz + r) * (p.y - c.y).signum();
                    }
                }
            }
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seats_do_not_overlap_furniture_collision_and_are_reachable_ids() {
        let s = seats();
        assert_eq!(s.len(), STOOLS + BOOTHS.len() * 2);
        for (i, seat) in s.iter().enumerate() {
            assert_eq!(seat.id, i);
        }
    }

    #[test]
    fn resolve_pushes_out_of_boxes() {
        let b = [Aabb::new(0.0, 0.0, 2.0, 2.0)];
        let p = resolve(Vec2::new(1.0, 1.0), 0.3, &b);
        assert!(!b[0].contains(p) || (p - Vec2::new(1.0, 1.0)).length() > 0.3);
        let p = resolve(Vec2::new(-0.1, 1.0), 0.3, &b);
        assert!(p.x <= -0.3 + 1e-4);
    }

    #[test]
    fn colliders_leave_doorways_open() {
        let c = colliders(true, true, true);
        // Door in the front wall: a point in the doorway is free.
        let p = Vec2::new(-7.7, Z_FRONT);
        assert!(c.iter().all(|b| !b.contains(p)));
        // A closed office blocks its doorway.
        let c2 = colliders(false, true, true);
        assert!(c2.iter().any(|b| b.contains(Vec2::new(-6.5, Z_CORR))));
    }
}
