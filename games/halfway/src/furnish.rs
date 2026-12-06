//! Where everything stands: furniture and period props per room, the colliders
//! they leave behind, the seats and beds guests use, and every spot the
//! keeper can interact with.

use dust_engine::glam::Vec3;

use crate::era::Era;
use crate::models::{footprint, Model};
use crate::world::*;

/// Dynamic behaviour tied to a prop.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tag {
    None,
    /// A bed whose linen shows when the bed is made.
    Bed(RoomId),
    Pendulum,
    /// Hung on a pivot at its top (swings).
    BigPendulum,
    Gear(f32),
    /// Drawn only while the room holds this era.
    Era(RoomId, Era),
    /// A stove or hearth whose glow follows its fuel.
    Fire(RoomId),
    /// Wall curtain for a room's window (visible when drawn).
    Curtain(RoomId),
    HettieLamp,
    Photo(usize),
    /// Keepsakes appear on the desk when in the drawer.
    DrawerItem(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub model: Model,
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub room: RoomId,
    pub tag: Tag,
    pub tint: [f32; 4],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpotKind {
    Door(usize),
    Stove(RoomId),
    WoodPile,
    ChopBlock,
    LinenShelf,
    Bed(RoomId),
    Pot,
    Oven,
    Kettle,
    FoodCrate,
    OilBarrel,
    HettieLamp,
    Clock,
    Register,
    Drawer,
    Switch(RoomId),
    Curtain(RoomId),
    Record,
    Phone,
    PhoneLine,
    Breaker,
    KeeperBed,
    GreatWheel,
    Hiding,
    Radio,
    Piano,
    Stash(usize),
}

#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub kind: SpotKind,
    pub pos: Vec3,
    pub radius: f32,
    pub room: RoomId,
}

pub struct Furnished {
    pub props: Vec<Prop>,
    pub blocks: Vec<Block>,
    pub spots: Vec<Spot>,
}

/// A seat or bed a guest can take: where to stand/sit, facing yaw, and posture.
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    pub pos: Vec3,
    pub yaw: f32,
    pub room: RoomId,
}

pub const SUPPER_SEATS: [Seat; 6] = [
    Seat { pos: Vec3::new(-7.9, 0.0, 3.5), yaw: 0.0, room: RoomId::Common },
    Seat { pos: Vec3::new(-7.0, 0.0, 3.5), yaw: 0.0, room: RoomId::Common },
    Seat { pos: Vec3::new(-6.1, 0.0, 3.5), yaw: 0.0, room: RoomId::Common },
    Seat { pos: Vec3::new(-7.9, 0.0, 4.95), yaw: std::f32::consts::PI, room: RoomId::Common },
    Seat { pos: Vec3::new(-7.0, 0.0, 4.95), yaw: std::f32::consts::PI, room: RoomId::Common },
    Seat { pos: Vec3::new(-6.1, 0.0, 4.95), yaw: std::f32::consts::PI, room: RoomId::Common },
];

pub const FIRE_SEATS: [Seat; 3] = [
    Seat { pos: Vec3::new(-6.4, 0.0, 1.8), yaw: -0.3, room: RoomId::Common },
    Seat { pos: Vec3::new(-3.9, 0.0, 1.8), yaw: 0.3, room: RoomId::Common },
    Seat { pos: Vec3::new(-5.1, 0.0, 2.3), yaw: 0.0, room: RoomId::Common },
];

/// Bed centre for a guest room (head at -x end, pillow side). The sleeper lies along x.
pub fn bed_pos(r: RoomId) -> Vec3 {
    let i = r.info();
    let y = if i.level == 0 { 0.0 } else { UPPER };
    Vec3::new(i.x0 + 1.35, y, i.z1 - 0.8)
}

/// Where a guest stands to wait in their room (by the stove), and where their chair is.
pub fn room_chair(r: RoomId) -> Seat {
    let i = r.info();
    let y = if i.level == 0 { 0.0 } else { UPPER };
    Seat { pos: Vec3::new(i.x1 - 1.0, y, i.z0 + 1.8), yaw: -std::f32::consts::FRAC_PI_2, room: r }
}

/// The stove spot in a guest room.
pub fn room_stove(r: RoomId) -> Vec3 {
    let i = r.info();
    let y = if i.level == 0 { 0.0 } else { UPPER };
    Vec3::new(i.x1 - 0.5, y, i.z0 + 0.5)
}

/// Where the door switch panel sits (inside, beside the door).
pub fn room_switch(r: RoomId) -> Vec3 {
    let o = OPENINGS.iter().find(|o| o.kind == OpenKind::Door && o.leaf && (o.a == r || o.b == r) && (r.is_guest_room() || r == RoomId::Keeper));
    match o {
        Some(o) => {
            let c = o.center();
            Vec3::new(c.x + 0.8, c.y + 1.3, c.z + o.side_of(r) * 0.3)
        }
        None => Vec3::ZERO,
    }
}

fn floor(r: RoomId) -> f32 {
    if r.info().level == 0 || r == RoomId::Yard {
        0.0
    } else {
        UPPER
    }
}

struct B {
    props: Vec<Prop>,
    blocks: Vec<Block>,
    spots: Vec<Spot>,
}

impl B {
    fn add(&mut self, model: Model, room: RoomId, x: f32, z: f32, yaw: f32) -> usize {
        self.add_at(model, room, x, 0.0, z, yaw, Tag::None)
    }
    fn add_at(&mut self, model: Model, room: RoomId, x: f32, y: f32, z: f32, yaw: f32, tag: Tag) -> usize {
        let base = floor(room);
        self.props.push(Prop { model, pos: Vec3::new(x, base + y, z), yaw, scale: 1.0, room, tag, tint: [1.0; 4] });
        if let Some((hx, hz)) = footprint(model) {
            if tag == Tag::None || matches!(tag, Tag::Bed(_) | Tag::Fire(_)) {
                // Rotate the footprint by yaw (quarter turns only here).
                let q = ((yaw / std::f32::consts::FRAC_PI_2).round() as i32).rem_euclid(2);
                let (hx, hz) = if q == 1 { (hz, hx) } else { (hx, hz) };
                self.blocks.push(Block::new(x, z, hx, hz, room.info().level));
            }
        }
        self.props.len() - 1
    }
    fn tinted(&mut self, i: usize, c: [f32; 4]) {
        self.props[i].tint = c;
    }
    fn spot(&mut self, kind: SpotKind, room: RoomId, x: f32, y: f32, z: f32, radius: f32) {
        self.spots.push(Spot { kind, pos: Vec3::new(x, floor(room) + y, z), radius, room });
    }
}

use std::f32::consts::{FRAC_PI_2 as Q, PI};

pub fn furnish() -> Furnished {
    let mut b = B { props: Vec::new(), blocks: Vec::new(), spots: Vec::new() };
    let wood = [1.0, 1.0, 1.0, 1.0];
    let _ = wood;

    // ------------------------------------------------------------ foyer
    {
        let r = RoomId::Foyer;
        b.add(Model::Desk, r, -1.95, 0.95, 0.0);
        b.add_at(Model::Register, r, -1.95, 0.98, 0.95, 0.15, Tag::None);
        b.add_at(Model::Bell, r, -1.35, 0.98, 0.85, 0.0, Tag::None);
        b.spot(SpotKind::Register, r, -1.95, 1.0, 0.95, 1.4);
        b.spot(SpotKind::Drawer, r, -2.55, 0.7, 1.35, 1.0);
        b.add(Model::GrandfatherClock, r, 2.55, 0.5, 0.0);
        b.add_at(Model::Pendulum, r, 2.55, 1.15, 0.72, 0.0, Tag::Pendulum);
        b.spot(SpotKind::Clock, r, 2.55, 1.4, 0.9, 1.4);
        b.add(Model::IronStove, r, 2.4, 2.1, 0.0);
        b.props.last_mut().unwrap().tag = Tag::Fire(r);
        b.spot(SpotKind::Stove(r), r, 2.4, 0.5, 2.1, 1.3);
        b.add(Model::Bench, r, -1.9, 5.5, PI);
        b.add(Model::CoatRack, r, -2.8, 3.0, Q);
        b.props.last_mut().unwrap().pos.y = 0.0;
        b.add_at(Model::Rug, r, 0.0, 0.0, 3.2, 0.0, Tag::None);
        b.add_at(Model::Lamp, r, 2.1, 0.95, 5.78, 0.0, Tag::HettieLamp);
        b.spot(SpotKind::HettieLamp, r, 2.1, 1.1, 5.7, 1.5);
        b.add_at(Model::FrameBig, r, 0.0, 1.9, 0.12, 0.0, Tag::None);
        for (i, x) in [-0.9f32, 0.9].iter().enumerate() {
            b.add_at(Model::Frame, r, *x, 1.7, 0.12, 0.0, Tag::Photo(i));
        }
        b.add_at(Model::Frame, r, 2.9, 1.7, 3.5, -Q, Tag::Photo(2));
        b.spot(SpotKind::Switch(r), r, 0.9, 1.3, 5.85, 0.8);
    }
    // ----------------------------------------------------------- common
    {
        let r = RoomId::Common;
        let fp = b.add(Model::Fireplace, r, -5.0, 0.1, 0.0);
        b.props[fp].tag = Tag::Fire(r);
        b.spot(SpotKind::Stove(r), r, -5.0, 0.4, 0.9, 1.6);
        b.add(Model::Armchair, r, -6.4, 1.9, 0.25);
        b.add(Model::Armchair, r, -3.8, 1.9, -0.25);
        b.add(Model::Piano, r, -10.45, 1.5, Q);
        b.spot(SpotKind::Piano, r, -10.0, 1.1, 1.5, 1.3);
        b.add(Model::LongTable, r, -7.0, 4.2, 0.0);
        for x in [-7.9f32, -7.0, -6.1] {
            b.add(Model::Chair, r, x, 3.5, 0.0);
            b.add(Model::Chair, r, x, 4.95, PI);
        }
        b.add(Model::Bookcase, r, -10.55, 5.0, Q);
        b.add(Model::Bookcase, r, -4.0, 5.65, PI);
        b.add(Model::Gramophone, r, -3.45, 0.6, -0.3);
        b.props.last_mut().unwrap().pos.y = 0.0;
        b.spot(SpotKind::Record, r, -3.5, 0.9, 0.7, 1.3);
        b.add(Model::RoundTable, r, -9.9, 4.0, 0.0);
        b.add(Model::Stool, r, -9.9, 3.2, 0.0);
        b.add(Model::Rug, r, r_x(-5.0), 2.2, 0.0);
        b.add_at(Model::Candle, r, -7.0, 0.76, 4.2, 0.0, Tag::None);
        b.add_at(Model::Frame, r, -10.88, 1.7, 5.4, Q, Tag::Photo(3));
        b.spot(SpotKind::Switch(r), r, -3.2, 1.3, 2.6, 0.8);
    }
    // ---------------------------------------------------------- kitchen
    {
        let r = RoomId::Kitchen;
        let fp = b.add(Model::Range, r, -1.6, -5.4, 0.0);
        b.props[fp].tag = Tag::Fire(r);
        b.add_at(Model::Pot, r, -1.95, 0.95, -5.25, 0.0, Tag::None);
        b.add_at(Model::Kettle, r, -1.25, 0.95, -5.25, 0.0, Tag::None);
        b.spot(SpotKind::Stove(r), r, -1.6, 0.6, -4.8, 1.2);
        b.spot(SpotKind::Pot, r, -1.95, 1.0, -5.0, 1.0);
        b.spot(SpotKind::Kettle, r, -1.25, 1.0, -5.0, 0.9);
        b.add(Model::Sink, r, 0.0, -5.55, 0.0);
        b.add(Model::BrickOven, r, 1.85, -5.45, 0.0);
        b.spot(SpotKind::Oven, r, 1.85, 0.8, -4.8, 1.2);
        b.add(Model::PrepTable, r, 1.3, -1.6, 0.0);
        b.add(Model::Cupboard, r, 2.75, -4.0, -Q);
        b.add(Model::Cupboard, r, -2.75, -1.2, Q);
        b.add_at(Model::Frame, r, 0.0, 1.8, -5.88, 0.0, Tag::None);
        b.spot(SpotKind::Switch(r), r, -0.9, 1.3, -0.15, 0.8);
    }
    // ----------------------------------------------------------- larder
    {
        let r = RoomId::Larder;
        b.add(Model::JarShelf, r, -9.0, -5.78, 0.0);
        b.add(Model::JarShelf, r, -5.4, -5.78, 0.0);
        b.add(Model::Crate, r, -10.2, -3.0, Q);
        b.add(Model::Crate, r, -10.2, -2.0, Q);
        b.add(Model::Crate, r, -10.2, -4.0, Q);
        b.spot(SpotKind::FoodCrate, r, -10.0, 0.7, -3.0, 1.5);
        b.add(Model::Barrel, r, -4.2, -4.9, 0.0);
        b.add(Model::Barrel, r, -4.2, -3.9, 0.0);
        b.spot(SpotKind::OilBarrel, r, -4.3, 0.9, -4.4, 1.4);
        b.add(Model::Sack, r, -8.6, -1.0, 0.0);
        b.add(Model::Sack, r, -8.0, -0.9, 0.5);
        b.spot(SpotKind::Hiding, r, -8.4, 0.6, -1.0, 1.0);
        b.add_at(Model::Sausages, r, -7.5, 2.1, -5.8, 0.0, Tag::None);
        b.add(Model::Barrel, r, -3.9, -1.1, 0.0);
    }
    // ----------------------------------------------------------- parlor
    {
        let r = RoomId::Parlor;
        b.add(Model::Armchair, r, 9.8, 4.6, PI + 0.5);
        b.add(Model::Armchair, r, 8.2, 4.7, PI - 0.4);
        b.add(Model::Bookcase, r, 10.65, 2.6, -Q);
        b.add(Model::SideTable, r, 10.5, 0.9, 0.0);
        b.add_at(Model::PhoneRotary, r, 10.5, 0.62, 0.9, PI * 0.5, Tag::None);
        b.spot(SpotKind::Phone, r, 10.5, 0.8, 0.9, 1.4);
        b.add(Model::SideTable, r, 7.6, 0.9, 0.0);
        b.add_at(Model::Radio, r, 7.6, 0.62, 0.9, 0.0, Tag::None);
        b.spot(SpotKind::Radio, r, 7.6, 0.8, 0.9, 1.2);
        let fp = b.add(Model::IronStove, r, 9.1, 0.8, 0.0);
        b.props[fp].tag = Tag::Fire(r);
        b.spot(SpotKind::Stove(r), r, 9.1, 0.5, 0.8, 1.3);
        b.add(Model::Rug, r, 9.0, 3.2, 0.0);
        b.spot(SpotKind::Switch(r), r, 7.3, 1.3, 4.4, 0.8);
    }
    // --------------------------------------------------------- woodshed
    {
        let r = RoomId::Woodshed;
        b.add(Model::LogPile, r, 5.0, -5.5, 0.0);
        b.add(Model::LogPile, r, 6.9, -5.5, 0.0);
        b.add(Model::LogPile, r, 8.8, -5.5, 0.0);
        b.spot(SpotKind::WoodPile, r, 6.9, 0.7, -5.2, 2.6);
        b.add(Model::ChopBlock, r, 8.2, -1.8, 0.0);
        b.spot(SpotKind::ChopBlock, r, 8.2, 0.6, -1.8, 1.3);
        b.add_at(Model::Breaker, r, 5.5, 1.3, -0.15, PI, Tag::None);
        b.spot(SpotKind::Breaker, r, 5.5, 1.5, -0.4, 1.2);
        b.add(Model::Workbench, r, 10.0, -3.8, -Q);
        b.add_at(Model::Frame, r, 7.0, 1.7, -5.9, 0.0, Tag::None);
        b.spot(SpotKind::PhoneLine, r, 3.45, 1.4, -4.5, 1.2);
    }
    // ---------------------------------------------------------- corridor
    {
        let r = RoomId::Corridor;
        b.add(Model::RugLong, r, 0.0, 0.0, Q);
        b.props.last_mut().unwrap().scale = 1.0;
        for (i, x) in [-9.0f32, -3.5, 2.0, 9.0].iter().enumerate() {
            b.add_at(Model::Frame, r, *x, 1.75, -0.88, 0.0, Tag::Photo(4 + i));
        }
        b.spot(SpotKind::Switch(r), r, -10.5, 1.3, 0.0, 0.9);
    }
    // ------------------------------------------------------- guest rooms
    for r in RoomId::GUEST_ROOMS {
        let i = r.info();
        let (x0, x1, z0, z1) = (i.x0, i.x1, i.z0, i.z1);
        let bp = bed_pos(r);
        let bi = b.add_at(Model::Bed, r, bp.x, 0.0, bp.z, 0.0, Tag::Bed(r));
        let _ = bi;
        b.add(Model::Nightstand, r, x0 + 2.75, z1 - 0.5, PI);
        let sp = room_stove(r);
        let si = b.add(Model::TileStove, r, sp.x, sp.z, 0.0);
        b.props[si].tag = Tag::Fire(r);
        b.add(Model::Wardrobe, r, x0 + 0.55, z0 + 0.45, 0.0);
        let ch = room_chair(r);
        b.add(Model::Chair, r, ch.pos.x, ch.pos.z, ch.yaw);
        b.add(Model::Rug, r, (x0 + x1) * 0.5, (z0 + z1) * 0.5 + 0.2, 0.0);
        b.spot(SpotKind::Bed(r), r, bp.x, 0.6, bp.z, 1.7);
        b.spot(SpotKind::Stove(r), r, sp.x, 0.6, sp.z + 0.1, 1.3);
        b.spot(SpotKind::Switch(r), r, room_switch(r).x, room_switch(r).y - floor(r), room_switch(r).z, 0.8);
        let cx = (x0 + x1) * 0.5;
        b.spot(SpotKind::Curtain(r), r, cx, 1.3, z1 - 0.3, 1.6);
        // Era dressings: three small props per era per room.
        for (era, items) in era_dressing(r) {
            for (model, x, y, z, yaw) in items {
                let k = b.add_at(model, r, x, y, z, yaw, Tag::Era(r, era));
                if model == Model::Bed {
                    let _ = k;
                }
            }
        }
    }
    // ------------------------------------------------------- linen room
    {
        let r = RoomId::Linen;
        b.add(Model::LinenShelf, r, -8.0, -5.65, 0.0);
        b.add(Model::LinenShelf, r, -10.6, -3.0, Q);
        b.add(Model::Tub, r, -6.2, -2.0, 0.0);
        b.spot(SpotKind::LinenShelf, r, -8.0, 1.1, -5.2, 1.7);
        b.spot(SpotKind::Switch(r), r, -7.2, 1.3, -1.15, 0.8);
    }
    // ----------------------------------------------------- keeper's room
    {
        let r = RoomId::Keeper;
        b.add_at(Model::Bed, r, -3.4, 0.0, -4.9, 0.0, Tag::Bed(r));
        b.add(Model::WritingDesk, r, -1.0, -5.5, 0.0);
        b.add(Model::Wardrobe, r, -4.3, -2.0, 0.0);
        let si = b.add(Model::TileStove, r, 0.4, -1.6, 0.0);
        b.props[si].tag = Tag::Fire(r);
        b.add(Model::Trunk, r, -1.2, -2.0, 0.0);
        b.add(Model::Rug, r, -2.4, -3.2, 0.0);
        b.add_at(Model::Letter, r, -1.0, 0.77, -5.5, 0.3, Tag::None);
        b.spot(SpotKind::KeeperBed, r, -3.4, 0.7, -4.9, 1.8);
        b.spot(SpotKind::Stove(r), r, 0.4, 0.6, -1.5, 1.3);
        b.spot(SpotKind::Switch(r), r, -1.2, 1.3, -1.15, 0.8);
        b.spot(SpotKind::Stash(0), r, -1.0, 0.9, -5.4, 1.4);
    }
    // ---------------------------------------------------------- clock room
    {
        let r = RoomId::ClockRoom;
        b.add_at(Model::GearWheel, r, 4.0, 1.6, -5.7, 0.0, Tag::Gear(1.0));
        b.add_at(Model::GearWheel, r, 7.4, 2.0, -5.7, 0.0, Tag::Gear(-1.6));
        b.add_at(Model::BigPendulum, r, 6.0, 2.7, -5.4, 0.0, Tag::BigPendulum);
        b.add(Model::Workbench, r, 9.8, -4.0, -Q);
        b.add(Model::Trunk, r, 2.0, -5.0, 0.0);
        b.add(Model::Rug, r, 6.0, -3.2, 0.0);
        b.spot(SpotKind::GreatWheel, r, 6.0, 1.2, -4.6, 2.0);
        b.spot(SpotKind::Switch(r), r, 4.2, 1.3, -1.15, 0.8);
    }
    // ------------------------------------------------------------ doors
    for (i, o) in OPENINGS.iter().enumerate() {
        if o.kind == OpenKind::Door && o.leaf {
            let c = o.center();
            b.spots.push(Spot { kind: SpotKind::Door(i), pos: Vec3::new(c.x, c.y + 1.1, c.z), radius: 1.5, room: o.a });
        }
    }
    // Keeper's bed counts as bed spot for linen? No: kept separate. Wood pile etc. done.
    Furnished { props: b.props, blocks: b.blocks, spots: b.spots }
}

#[inline]
fn r_x(x: f32) -> f32 {
    x
}

/// Three small period props per guest room, per era. (model, x, y, z, yaw)
fn era_dressing(r: RoomId) -> Vec<(Era, Vec<(Model, f32, f32, f32, f32)>)> {
    let i = r.info();
    let (x0, x1, z0, z1) = (i.x0, i.x1, i.z0, i.z1);
    let ns = (x0 + 2.75, z1 - 0.5); // nightstand
    let desk_x = x1 - 0.55;
    let (cx, cz) = ((x0 + x1) * 0.5, (z0 + z1) * 0.5);
    vec![
        (Era::E1926, vec![
            (Model::OilLamp, ns.0, 0.55, ns.1, 0.0),
            (Model::Washstand, x0 + 1.2, 0.0, z0 + 0.45, 0.0),
            (Model::Skis, x1 - 0.3, 0.0, z1 - 0.3, 0.0),
        ]),
        (Era::E1944, vec![
            (Model::OilLamp, ns.0, 0.55, ns.1, 0.0),
            (Model::MedCase, ns.0 + 0.25, 0.0, ns.1 - 0.1, 0.4),
            (Model::BlackoutBox, cx, 1.0, z1 - 0.2, PI),
        ]),
        (Era::E1968, vec![
            (Model::RecordPlayer, ns.0, 0.55, ns.1, 0.0),
            (Model::LavaLamp, desk_x - 0.2, 0.0, z1 - 0.45, 0.0),
            (Model::Cushion, cx, 0.0, cz + 0.6, 0.0),
            (Model::GuitarCase, x1 - 0.7, 0.0, cz + 0.4, 0.0),
            (Model::Poster, x0 + 0.13, 1.5, cz, Q),
        ]),
        (Era::E1983, vec![
            (Model::CrtTv, x0 + 0.5, 0.0, cz + 0.5, Q),
            (Model::Boombox, ns.0, 0.55, ns.1, 0.0),
            (Model::CbRadio, desk_x - 0.2, 0.0, z0 + 0.35, 0.0),
        ]),
        (Era::E1999, vec![
            (Model::DeskPc, desk_x - 0.2, 0.0, z1 - 0.5, -Q),
            (Model::Laptop, ns.0, 0.55, ns.1, 0.2),
            (Model::Floppy, ns.0 + 0.1, 0.55, ns.1 + 0.05, 0.3),
        ]),
        (Era::E2031, vec![
            (Model::ChargePad, ns.0, 0.55, ns.1, 0.0),
            (Model::Drone, desk_x - 0.2, 0.9, z1 - 0.5, 0.2),
            (Model::WallScreen, cx, 1.5, z1 - 0.14, PI),
        ]),
        (Era::E2064, vec![
            (Model::Orb, ns.0, 0.7, ns.1, 0.0),
            (Model::TinRobot, ns.0 + 0.25, 0.55, ns.1, 0.4),
            (Model::Cushion, cx + 0.4, 0.0, cz + 0.5, 0.0),
        ]),
    ]
}

