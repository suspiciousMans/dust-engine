//! Builds the inn's shell: per-room floors, walls, ceilings and trim, the
//! facade, roof, stairs and the yard around it. Pure geometry, no GL.

use dust_engine::glam::Vec3;

use crate::geom::*;
use crate::world::*;

const WHITE: [f32; 3] = [1.0, 1.0, 1.0];
pub const HALF_T: f32 = WALL_T * 0.5;

pub struct RoomMesh {
    pub floor: Geo,
    pub walls: Geo,
    pub ceil: Geo,
    pub trim: Geo,
}

#[derive(Clone, Copy)]
struct Hole {
    c: f32,
    w: f32,
    y0: f32,
    y1: f32,
}

/// A wall face on a plane with rectangular holes. `plane` is the fixed coordinate,
/// `a..b` the extent along the wall, `y0..y1` the height; `sign` is the normal's direction
/// along the wall's perpendicular axis.
fn face(g: &mut Geo, axis: Axis, plane: f32, a: f32, b: f32, y0: f32, y1: f32, sign: f32, holes: &[Hole], col: [f32; 3]) {
    let mut holes: Vec<Hole> = holes.iter().copied().filter(|h| h.c + h.w * 0.5 > a && h.c - h.w * 0.5 < b).collect();
    holes.sort_by(|p, q| p.c.partial_cmp(&q.c).unwrap());
    let mut rect = |g: &mut Geo, s0: f32, s1: f32, ya: f32, yb: f32| {
        if s1 - s0 < 1e-4 || yb - ya < 1e-4 {
            return;
        }
        let pt = |s: f32, y: f32| match axis {
            Axis::Z => Vec3::new(s, y, plane),
            Axis::X => Vec3::new(plane, y, s),
        };
        // Counter-clockwise from the +normal side.
        let flip = match axis {
            Axis::Z => sign < 0.0,
            Axis::X => sign > 0.0,
        };
        if !flip {
            g.quad(pt(s0, ya), pt(s1, ya), pt(s1, yb), pt(s0, yb), col);
        } else {
            g.quad(pt(s1, ya), pt(s0, ya), pt(s0, yb), pt(s1, yb), col);
        }
    };
    let mut cur = a;
    for h in &holes {
        let h0 = (h.c - h.w * 0.5).max(a);
        let h1 = (h.c + h.w * 0.5).min(b);
        rect(g, cur, h0, y0, y1);
        rect(g, h0, h1, y0, h.y0.max(y0));
        rect(g, h0, h1, h.y1.min(y1), y1);
        cur = h1;
    }
    rect(g, cur, b, y0, y1);
}

fn holes_for(line: f32, axis: Axis, level: Option<u8>, room: Option<RoomId>, base: f32) -> Vec<Hole> {
    OPENINGS
        .iter()
        .filter(|o| o.axis == axis && (o.line - line).abs() < 0.01 && level.map_or(true, |l| o.level == l) && room.map_or(true, |r| o.a == r || o.b == r))
        .map(|o| {
            let (h0, h1) = o.height();
            let ob = if o.level == 0 { 0.0 } else { UPPER };
            Hole { c: o.c, w: o.w, y0: ob + h0 - base + base, y1: ob + h1 }
        })
        .collect()
}

/// Vertical extent of a room's walls.
fn extent(id: RoomId) -> (f32, f32) {
    match id {
        RoomId::Stairs => (0.0, UPPER),
        RoomId::Landing => (UPPER, UPPER + CEIL),
        _ => {
            let b = if id.info().level == 0 { 0.0 } else { UPPER };
            (b, b + CEIL)
        }
    }
}

pub fn room_mesh(id: RoomId) -> RoomMesh {
    let r = id.info();
    let (y0, y1) = extent(id);
    let mut floor = Geo::new();
    let mut walls = Geo::new();
    let mut ceil = Geo::new();
    let mut trim = Geo::new();
    let (x0, x1, z0, z1) = (r.x0 + HALF_T, r.x1 - HALF_T, r.z0 + HALF_T, r.z1 - HALF_T);
    let v = Vec3::new;

    // Floor (not for the open stairwell above).
    if id != RoomId::Landing {
        let fy = if id == RoomId::Stairs { 0.0 } else { y0 };
        floor.quad(v(x0, fy, z1), v(x1, fy, z1), v(x1, fy, z0), v(x0, fy, z0), WHITE);
    }
    // Ceiling. The stairwell is open except over its first metre, which sits under the upper hall.
    match id {
        RoomId::Stairs => {
            ceil.quad(v(x0, CEIL, z0), v(x1, CEIL, z0), v(x1, CEIL, z0 + 1.0), v(x0, CEIL, z0 + 1.0), WHITE);
        }
        _ => {
            ceil.quad(v(x0, y1, z0), v(x1, y1, z0), v(x1, y1, z1), v(x0, y1, z1), WHITE);
            // Ceiling beams give the planks something to read against.
            if id != RoomId::Landing {
                let mut i = 0.0;
                let mut x = x0 + 0.9;
                while x < x1 - 0.5 {
                    trim.cuboid(v(x - 0.07, y1 - 0.16, z0), v(x + 0.07, y1, z1), [0.30, 0.20, 0.13]);
                    x += 2.2;
                    i += 1.0;
                }
                let _ = i;
            }
        }
    }

    // Four walls, faces looking inward.
    let sides: [(Axis, f32, f32, f32, f32, f32); 4] = [
        (Axis::Z, r.z0, x0, x1, 1.0, z0),  // north wall, faces +z
        (Axis::Z, r.z1, x0, x1, -1.0, z1), // south wall, faces -z
        (Axis::X, r.x0, z0, z1, 1.0, x0),  // west wall, faces +x
        (Axis::X, r.x1, z0, z1, -1.0, x1), // east wall, faces -x
    ];
    for (axis, line, a, b, sign, plane) in sides {
        let mut holes = holes_for(line, axis, None, Some(id), 0.0);
        // The stairwell's levels: only holes from the matching level count.
        let lvl_lo = y0;
        holes.retain(|h| h.y1 > lvl_lo + 0.05 && h.y0 < y1);
        // The stair room also reaches the upper level's holes; keep those within its extent only.
        face(&mut walls, axis, plane, a, b, y0, y1, sign, &holes, WHITE);
        // Door and window reveals (jambs): drawn by the first-listed room only.
        for o in OPENINGS.iter().filter(|o| o.axis == axis && (o.line - line).abs() < 0.01 && (o.a == id || o.b == id)) {
            let ob = o.base_y();
            if ob + 0.01 < y0 - 0.01 || ob > y1 {
                continue;
            }
            if o.a != id {
                continue;
            }
            let (h0, h1) = o.height();
            let (ya, yb) = (ob + h0, ob + h1);
            let (c0, c1) = (o.c - o.w * 0.5, o.c + o.w * 0.5);
            let t = HALF_T;
            let wood = if o.kind == OpenKind::Window { [0.42, 0.34, 0.26] } else { [0.30, 0.20, 0.13] };
            match axis {
                Axis::Z => {
                    // jambs left/right, lintel and sill, across the wall thickness
                    trim.quad(v(c0, ya, line - t), v(c0, ya, line + t), v(c0, yb, line + t), v(c0, yb, line - t), wood);
                    trim.quad(v(c1, ya, line + t), v(c1, ya, line - t), v(c1, yb, line - t), v(c1, yb, line + t), wood);
                    trim.quad(v(c0, yb, line + t), v(c1, yb, line + t), v(c1, yb, line - t), v(c0, yb, line - t), wood);
                    if o.kind == OpenKind::Window {
                        trim.quad(v(c0, ya, line - t), v(c1, ya, line - t), v(c1, ya, line + t), v(c0, ya, line + t), [0.55, 0.47, 0.38]);
                    }
                }
                Axis::X => {
                    trim.quad(v(line + t, ya, c0), v(line - t, ya, c0), v(line - t, yb, c0), v(line + t, yb, c0), wood);
                    trim.quad(v(line - t, ya, c1), v(line + t, ya, c1), v(line + t, yb, c1), v(line - t, yb, c1), wood);
                    trim.quad(v(line - t, yb, c0), v(line + t, yb, c0), v(line + t, yb, c1), v(line - t, yb, c1), wood);
                    if o.kind == OpenKind::Window {
                        trim.quad(v(line + t, ya, c0), v(line - t, ya, c0), v(line - t, ya, c1), v(line + t, ya, c1), [0.55, 0.47, 0.38]);
                    }
                }
            }
            // Frame boards on this room's face.
            if o.kind != OpenKind::Arch || o.w < 3.0 {
                let fw = 0.07;
                let side = o.side_of(id);
                let off = -side * t; // toward this room's face... sign handled by plane choice
                let _ = off;
                let p = match axis {
                    Axis::Z => if side < 0.0 { line - t - 0.015 } else { line + t + 0.015 },
                    Axis::X => if side < 0.0 { line - t - 0.015 } else { line + t + 0.015 },
                };
                let _ = p;
            }
            let _ = (c0, c1, fw_unused());
        }
    }
    RoomMesh { floor, walls, ceil, trim }
}

fn fw_unused() {}

/// Facade, roof and chimneys; and window glass quads for the lit-from-inside look.
pub struct Outside {
    pub facade: Geo,
    pub roof: Geo,
    pub trim: Geo,
    pub ground: Geo,
    pub fence: Geo,
    pub range: Geo,
}

pub fn outside() -> Outside {
    let mut facade = Geo::new();
    let mut roof = Geo::new();
    let mut trim = Geo::new();
    let mut ground = Geo::new();
    let mut fence = Geo::new();
    let mut range = Geo::new();
    let v = Vec3::new;
    let top = UPPER + CEIL;
    let (fx0, fz0, fx1, fz1) = FOOTPRINT;
    let t = HALF_T;

    // Facade: four outer walls, ground to eaves, with every opening cut out.
    let faces: [(Axis, f32, f32, f32, f32); 4] = [
        (Axis::Z, fz1, fx0 - t, fx1 + t, 1.0),
        (Axis::Z, fz0, fx0 - t, fx1 + t, -1.0),
        (Axis::X, fx0, fz0 - t, fz1 + t, -1.0),
        (Axis::X, fx1, fz0 - t, fz1 + t, 1.0),
    ];
    for (axis, line, a, b, sign) in faces {
        let holes: Vec<Hole> = OPENINGS
            .iter()
            .filter(|o| o.axis == axis && (o.line - line).abs() < 0.01 && (o.a == RoomId::Yard || o.b == RoomId::Yard))
            .map(|o| {
                let (h0, h1) = o.height();
                let ob = o.base_y();
                Hole { c: o.c, w: o.w, y0: ob + h0, y1: ob + h1 }
            })
            .collect();
        face(&mut facade, axis, line + sign * t, a, b, 0.0, top, sign, &holes, WHITE);
        // Frames, sills and shutters.
        for o in OPENINGS.iter().filter(|o| o.axis == axis && (o.line - line).abs() < 0.01 && (o.a == RoomId::Yard || o.b == RoomId::Yard)) {
            let (h0, h1) = o.height();
            let ob = o.base_y();
            let (ya, yb) = (ob + h0, ob + h1);
            let (c0, c1) = (o.c - o.w * 0.5, o.c + o.w * 0.5);
            let plane = line + sign * (t + 0.04);
            let wood = [0.20, 0.14, 0.10];
            let ext = |g: &mut Geo, s0: f32, s1: f32, y0: f32, y1: f32, depth: f32, col: [f32; 3]| {
                let (lo, hi) = (plane.min(plane + sign * depth), plane.max(plane + sign * depth));
                match axis {
                    Axis::Z => g.cuboid(v(s0, y0, lo), v(s1, y1, hi), col),
                    Axis::X => g.cuboid(v(lo, y0, s0), v(hi, y1, s1), col),
                }
            };
            let fw = 0.09;
            ext(&mut trim, c0 - fw, c0, ya - fw, yb + fw, 0.04, wood);
            ext(&mut trim, c1, c1 + fw, ya - fw, yb + fw, 0.04, wood);
            ext(&mut trim, c0 - fw, c1 + fw, yb, yb + fw, 0.04, wood);
            if o.kind == OpenKind::Window {
                ext(&mut trim, c0 - 0.15, c1 + 0.15, ya - fw, ya, 0.14, [0.55, 0.52, 0.5]);
                // Shutters, folded back against the wall.
                ext(&mut trim, c0 - 0.1 - 0.42, c0 - 0.1, ya, yb, 0.03, [0.16, 0.22, 0.20]);
                ext(&mut trim, c1 + 0.1, c1 + 0.1 + 0.42, ya, yb, 0.03, [0.16, 0.22, 0.20]);
                // Mullions.
                ext(&mut trim, o.c - 0.025, o.c + 0.025, ya, yb, 0.02, wood);
                ext(&mut trim, c0, c1, (ya + yb) * 0.5 - 0.025, (ya + yb) * 0.5 + 0.025, 0.02, wood);
                // Snow on the sill.
                ext(&mut trim, c0 - 0.15, c1 + 0.15, ya, ya + 0.07, 0.12, [0.95, 0.97, 1.0]);
            } else if o.kind == OpenKind::Door {
                ext(&mut trim, c0 - fw, c1 + fw, 0.0, 0.05, 0.3, [0.4, 0.4, 0.42]);
            }
        }
    }

    // Plinth and corner posts.
    for &(cx, cz) in &[(fx0, fz0), (fx1, fz0), (fx0, fz1), (fx1, fz1)] {
        trim.cuboid(v(cx - 0.17, 0.0, cz - 0.17), v(cx + 0.17, top, cz + 0.17), [0.22, 0.17, 0.13]);
    }
    // Storey band between the floors.
    trim.cuboid(v(fx0 - 0.15, UPPER - 0.25, fz0 - 0.15), v(fx1 + 0.15, UPPER - 0.05, fz1 + 0.15), [0.22, 0.17, 0.13]);

    // Roof: a gable along x, ridge on z = 0, with deep eaves and a snow cap.
    let (ox, oz) = (0.9, 1.0);
    let ridge = top + 3.6;
    let (rx0, rx1) = (fx0 - ox, fx1 + ox);
    let (rz0, rz1) = (fz0 - oz, fz1 + oz);
    let eave = top - 0.25;
    let snow = [0.93, 0.96, 1.0];
    let thick = 0.22;
    // Back slope (north) and front slope (south): two slabs.
    roof.quad(v(rx0, eave, rz1), v(rx1, eave, rz1), v(rx1, ridge, 0.0), v(rx0, ridge, 0.0), snow);
    roof.quad(v(rx1, eave, rz0), v(rx0, eave, rz0), v(rx0, ridge, 0.0), v(rx1, ridge, 0.0), snow);
    // Underside so the eaves do not look paper-thin.
    roof.quad(v(rx0, eave - thick, rz1), v(rx0, ridge - thick, 0.0), v(rx1, ridge - thick, 0.0), v(rx1, eave - thick, rz1), [0.25, 0.18, 0.13]);
    roof.quad(v(rx1, eave - thick, rz0), v(rx1, ridge - thick, 0.0), v(rx0, ridge - thick, 0.0), v(rx0, eave - thick, rz0), [0.25, 0.18, 0.13]);
    // Gable ends: timber infill.
    facade.tri(v(fx0 - t, top, fz0 - t), v(fx0 - t, top, fz1 + t), v(fx0 - t, ridge - 0.25, 0.0), WHITE);
    facade.tri(v(fx1 + t, top, fz1 + t), v(fx1 + t, top, fz0 - t), v(fx1 + t, ridge - 0.25, 0.0), WHITE);
    // Eave boards.
    trim.cuboid(v(rx0, eave - 0.3, rz1 - 0.1), v(rx1, eave, rz1), [0.2, 0.15, 0.1]);
    trim.cuboid(v(rx0, eave - 0.3, rz0), v(rx1, eave, rz0 + 0.1), [0.2, 0.15, 0.1]);
    // Chimney stacks.
    for &(cx, cz) in &[(-5.0f32, 2.2f32), (4.5, -3.0)] {
        let h = ridge - 1.0 + 1.6;
        roof.cuboid(v(cx - 0.55, top - 0.2, cz - 0.55), v(cx + 0.55, h, cz + 0.55), [0.30, 0.28, 0.27]);
        roof.cuboid(v(cx - 0.68, h, cz - 0.68), v(cx + 0.68, h + 0.18, cz + 0.68), [0.9, 0.93, 0.98]);
    }
    // Porch over the front door.
    let (px0, px1, pz0, pz1) = (-1.6, 1.6, fz1 + t, fz1 + 2.1);
    trim.cuboid(v(px0, 2.55, pz0), v(px1, 2.75, pz1), [0.2, 0.15, 0.1]);
    roof.cuboid(v(px0 - 0.15, 2.75, pz0), v(px1 + 0.15, 2.9, pz1 + 0.15), [0.92, 0.95, 1.0]);
    for &px in &[px0 + 0.08, px1 - 0.08] {
        trim.cuboid(v(px - 0.09, 0.0, pz1 - 0.2), v(px + 0.09, 2.55, pz1 - 0.02), [0.25, 0.18, 0.13]);
    }
    // Porch floor and steps.
    trim.cuboid(v(px0, 0.0, pz0), v(px1, 0.12, pz1), [0.28, 0.22, 0.17]);

    // Ground: snow over the whole yard, with mountains ringing it.
    let (yx0, yz0, yx1, yz1) = YARD;
    ground.quad(v(yx0 - 120.0, -0.01, yz1 + 120.0), v(yx1 + 120.0, -0.01, yz1 + 120.0), v(yx1 + 120.0, -0.01, yz0 - 120.0), v(yx0 - 120.0, -0.01, yz0 - 120.0), WHITE);
    // The land drops away at the yard fence: a path of lighter snow, a track toward the pass.
    for i in 0..14 {
        let z = fz1 + 2.2 + i as f32 * 1.3;
        let w = 1.3 + i as f32 * 0.04;
        let x = (i as f32 * 0.7).sin() * 1.4;
        ground.quad(v(x - w, 0.012, z + 1.3), v(x + w, 0.012, z + 1.3), v(x + w, 0.012, z), v(x - w, 0.012, z), [0.85, 0.88, 0.95]);
    }
    // Snow fence around the yard.
    let post = [0.24, 0.17, 0.12];
    let mut x = yx0;
    while x <= yx1 {
        for z in [yz0, yz1] {
            fence.cuboid(v(x - 0.06, 0.0, z - 0.06), v(x + 0.06, 1.2, z + 0.06), post);
        }
        x += 2.0;
    }
    let mut z = yz0;
    while z <= yz1 {
        for x in [yx0, yx1] {
            fence.cuboid(v(x - 0.06, 0.0, z - 0.06), v(x + 0.06, 1.2, z + 0.06), post);
        }
        z += 2.0;
    }
    for (a, b) in [((yx0, yz0), (yx1, yz0)), ((yx0, yz1), (yx1, yz1)), ((yx0, yz0), (yx0, yz1)), ((yx1, yz0), (yx1, yz1))] {
        for h in [0.5, 0.95] {
            if a.1 == b.1 {
                fence.cuboid(v(a.0, h, a.1 - 0.03), v(b.0, h + 0.07, a.1 + 0.03), post);
            } else {
                fence.cuboid(v(a.0 - 0.03, h, a.1), v(a.0 + 0.03, h + 0.07, b.1), post);
            }
        }
    }

    // Mountains: faceted cones in rings, darker the farther they stand.
    let n = 26;
    for i in 0..n {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        let ring = 70.0 + hash3(v(a, 1.0, 2.0)) * 40.0;
        let h = 38.0 + hash3(v(a, 3.0, 4.0)) * 40.0;
        let r = 30.0 + hash3(v(a, 5.0, 6.0)) * 24.0;
        let c = v(a.cos() * ring, -2.0, 5.0 + a.sin() * ring);
        let from = range.m.vertices.len();
        range.cone_frustum(c, r, 1.5, h, [0.30, 0.34, 0.44], 7, false);
        range.cone_frustum(c + v(0.0, h * 0.62, 0.0), r * 0.36, 1.2, h * 0.38 + 0.5, [0.86, 0.9, 0.98], 7, true);
        range.jitter(from, 0.2);
    }

    Outside { facade, roof, trim, ground, fence, range }
}

/// The stairs: open treads with a stringer and a handrail along the left.
pub fn stairs_geo() -> Geo {
    let mut g = Geo::new();
    let v = Vec3::new;
    let wood = [0.40, 0.29, 0.20];
    let dark = [0.26, 0.18, 0.12];
    let (xa, xb) = STAIR_X;
    let run = (STAIR_Z0 - STAIR_Z1) / STEPS as f32;
    let rise = UPPER / STEPS as f32;
    for i in 0..STEPS {
        let z_front = STAIR_Z0 - i as f32 * run;
        let z_back = z_front - run;
        let y = (i + 1) as f32 * rise;
        // Tread and riser.
        g.cuboid(v(xa, y - 0.06, z_back), v(xb, y, z_front + 0.04), wood);
        g.cuboid(v(xa, y - rise, z_front - 0.01), v(xb, y - 0.06, z_front + 0.01), dark);
    }
    // Stringers on both sides.
    let steps = 30;
    for side in [xa - 0.08, xb + 0.0] {
        for i in 0..steps {
            let t0 = i as f32 / steps as f32;
            let t1 = (i + 1) as f32 / steps as f32;
            let z0 = STAIR_Z0 - t0 * (STAIR_Z0 - STAIR_Z1);
            let z1 = STAIR_Z0 - t1 * (STAIR_Z0 - STAIR_Z1);
            let (y0, y1) = (t0 * UPPER, t1 * UPPER);
            g.cuboid(v(side, y0 - 0.25, z1), v(side + 0.08, y1 + 0.0, z0), dark);
        }
    }
    // Handrail on the open (east) side.
    for i in 0..steps {
        let t0 = i as f32 / steps as f32;
        let t1 = (i + 1) as f32 / steps as f32;
        let z0 = STAIR_Z0 - t0 * (STAIR_Z0 - STAIR_Z1);
        let z1 = STAIR_Z0 - t1 * (STAIR_Z0 - STAIR_Z1);
        let (y0, y1) = (t0 * UPPER + 0.95, t1 * UPPER + 0.95);
        g.cuboid(v(xb - 0.02, y0.min(y1) - 0.03, z1), v(xb + 0.06, y1.max(y0) + 0.03, z0), [0.3, 0.2, 0.13]);
    }
    for i in 0..=STEPS / 3 {
        let t = i as f32 / (STEPS / 3) as f32;
        let z = STAIR_Z0 - t * (STAIR_Z0 - STAIR_Z1);
        let y = t * UPPER;
        g.cuboid(v(xb - 0.02, y, z - 0.03), v(xb + 0.04, y + 0.95, z + 0.03), dark);
    }
    // Upper rails either side of the opening.
    for (x0, x1) in [(xb, 7.0 - HALF_T), (3.0 + HALF_T, xa)] {
        g.cuboid(v(x0, UPPER + 0.92, STAIR_Z1 - 0.04), v(x1, UPPER + 0.99, STAIR_Z1 + 0.04), [0.3, 0.2, 0.13]);
        let mut x = x0 + 0.1;
        while x < x1 {
            g.cuboid(v(x - 0.025, UPPER, STAIR_Z1 - 0.025), v(x + 0.025, UPPER + 0.92, STAIR_Z1 + 0.025), dark);
            x += 0.25;
        }
    }
    // The upper slab's edge around the shaft, so you do not see through the floor.
    g.cuboid(v(3.0 + HALF_T, UPPER - 0.6, STAIR_Z1 - 0.05), v(7.0 - HALF_T, UPPER, STAIR_Z1), dark);
    g
}

/// A door leaf of width `w` hinged at the origin along +x (rotate about Y to swing).
pub fn leaf_mesh(w: f32, h: f32, col: [f32; 3]) -> Geo {
    let mut g = Geo::new();
    g.cuboid(Vec3::new(0.0, 0.0, -0.04), Vec3::new(w, h, 0.04), col);
    // Panels.
    let pc = mul3(col, 0.78);
    for &(x0, x1, y0, y1) in &[(0.1, w * 0.5 - 0.04, 0.15, h * 0.45), (w * 0.5 + 0.04, w - 0.1, 0.15, h * 0.45), (0.1, w * 0.5 - 0.04, h * 0.5, h - 0.15), (w * 0.5 + 0.04, w - 0.1, h * 0.5, h - 0.15)] {
        g.cuboid(Vec3::new(x0, y0, -0.05), Vec3::new(x1, y1, 0.05), pc);
    }
    // Knob.
    g.cuboid(Vec3::new(w - 0.14, 1.0, -0.08), Vec3::new(w - 0.08, 1.06, 0.08), [0.75, 0.6, 0.25]);
    g
}
