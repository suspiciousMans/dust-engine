//! The building itself: floors, walls, windows, the back rooms and the
//! world outside (lot, road, fence, hills, the quarry). Static geometry
//! only; the lake's rising water and the neon live in `scene`.

use dust_engine::glam::{Mat4, Vec3};

use crate::geo::{hex, mat, shade, Geo};
use crate::layout::*;

const T: f32 = 0.3; // wall thickness

pub struct Shell {
    pub solid: Geo,
    pub glass: Geo,
}

fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A wall slab along x spanning x0..x1 and y0..y1 centred on z; inside face towards `inside_dir` (+1 = inside is +z).
fn slab_x(g: &mut Geo, x0: f32, x1: f32, y0: f32, y1: f32, z: f32, t: f32) {
    if x1 - x0 < 0.001 || y1 - y0 < 0.001 {
        return;
    }
    g.bbox(v3(x0, y0, z - t * 0.5), v3(x1, y1, z + t * 0.5));
}

fn slab_z(g: &mut Geo, z0: f32, z1: f32, y0: f32, y1: f32, x: f32, t: f32) {
    if z1 - z0 < 0.001 || y1 - y0 < 0.001 {
        return;
    }
    g.bbox(v3(x - t * 0.5, y0, z0), v3(x + t * 0.5, y1, z1));
}

pub fn build() -> Shell {
    let mut s = Geo::new();
    let mut gl = Geo::new();

    let plaster = hex(0xd9cfb4);
    let mint = hex(0x7fb7a4);
    let steel = hex(0xb9c0c4);
    let dark = hex(0x2a2523);
    let red = hex(0xa5262c);
    let ceil_col = hex(0xcfc6ad);

    // ---------------- floors ----------------
    // Dining room: black-and-cream checker.
    s.style(hex(0xe8dfc6), mat::CHECKER, 0.0).floor(X0, X1, COUNTER_Z0, Z_FRONT, 0.0);
    // Kitchen: worn green-grey linoleum.
    s.style(hex(0x7a8a7e), mat::BACKTILE, 0.0).floor(X0, X1, Z_BACK, COUNTER_Z0, 0.0);
    // Back corridor and rooms.
    s.style(hex(0x6f7468), mat::BACKTILE, 0.0).floor(X0, X1, Z_ANNEX, Z_BACK, 0.0);
    // Ceilings.
    s.style(ceil_col, mat::PAINT, 0.0).ceiling(X0, X1, Z_BACK, Z_FRONT, CEIL);
    s.style(shade(ceil_col, 0.8), mat::PAINT, 0.0).ceiling(X0, X1, Z_ANNEX, Z_BACK, CEIL - 0.3);

    // ---------------- front wall (z = Z_FRONT) ----------------
    let sill = 0.92;
    let head = 2.5;
    // Below the glass: red-and-steel skirt with a chrome rail; piers; header band.
    s.style(red, mat::PAINT, 0.0);
    // Skirt, split around the door.
    slab_x(&mut s, X0, DOOR_X.0, 0.0, sill, Z_FRONT, T);
    slab_x(&mut s, DOOR_X.1, X1, 0.0, sill, Z_FRONT, T);
    // Inside facing mint wainscot over the skirt.
    s.style(mint, mat::TILE, 0.0);
    slab_x(&mut s, X0 + 0.15, DOOR_X.0 - 0.02, 0.0, sill, Z_FRONT - T * 0.5 - 0.01, 0.02);
    slab_x(&mut s, DOOR_X.1 + 0.02, X1 - 0.15, 0.0, sill, Z_FRONT - T * 0.5 - 0.01, 0.02);
    s.style(steel, mat::CHROME, 0.0);
    slab_x(&mut s, X0, X1, sill, sill + 0.05, Z_FRONT, T + 0.04);
    // Header over everything, including the door transom.
    s.style(red, mat::PAINT, 0.0);
    slab_x(&mut s, X0, X1, head, CEIL, Z_FRONT, T);
    s.style(steel, mat::CHROME, 0.0);
    slab_x(&mut s, X0, X1, head - 0.05, head, Z_FRONT, T + 0.04);
    // Piers between windows.
    let piers = [-6.95, -4.35, -1.45, 1.45, 4.35, 7.25, X0 + 0.15, X1 - 0.15];
    s.style(plaster, mat::PAINT, 0.0);
    for &px in &piers {
        slab_x(&mut s, px - 0.12, px + 0.12, sill, head, Z_FRONT, T);
    }
    // Door frame.
    s.style(hex(0x5b4636), mat::WOOD, 0.0);
    slab_x(&mut s, DOOR_X.0 - 0.08, DOOR_X.0, 0.0, head, Z_FRONT, T);
    slab_x(&mut s, DOOR_X.1, DOOR_X.1 + 0.08, 0.0, head, Z_FRONT, T);
    // Window glass.
    gl.style(hex(0x20303c), mat::PLAIN, 0.0);
    let mut gx = vec![X0 + 0.27];
    for &px in &piers[..6] {
        gx.push(px - 0.12);
        gx.push(px + 0.12);
    }
    gx.push(X1 - 0.27);
    gx.sort_by(|a, b| a.total_cmp(b));
    for pair in gx.chunks(2) {
        if pair.len() == 2 && pair[1] - pair[0] > 0.3 {
            // Skip the door opening.
            if pair[0] >= DOOR_X.0 - 0.2 && pair[1] <= DOOR_X.1 + 0.2 {
                continue;
            }
            gl.wall_x(pair[0], pair[1], sill + 0.05, head - 0.05, Z_FRONT, false);
            gl.wall_x(pair[0], pair[1], sill + 0.05, head - 0.05, Z_FRONT, true);
        }
    }
    // Door transom glass.
    gl.wall_x(DOOR_X.0, DOOR_X.1, head - 0.9, head - 0.05, Z_FRONT, false);
    gl.wall_x(DOOR_X.0, DOOR_X.1, head - 0.9, head - 0.05, Z_FRONT, true);

    // ---------------- side walls ----------------
    s.style(plaster, mat::PAINT, 0.0);
    // West wall (x = X0), dining + kitchen: tile to 1.1 m then plaster.
    slab_z(&mut s, Z_ANNEX, Z_FRONT, 0.0, CEIL, X0, T);
    s.style(mint, mat::TILE, 0.0);
    s.wall_z(COUNTER_Z0, Z_FRONT, 0.0, 1.0, X0 + T * 0.5 + 0.005, true);
    s.style(hex(0xcfd6d0), mat::TILE, 0.0);
    s.wall_z(Z_BACK, COUNTER_Z0, 0.0, 1.9, X0 + T * 0.5 + 0.005, true);
    // East wall (x = X1) with a big picture window onto the lake and a back door in the corridor.
    s.style(plaster, mat::PAINT, 0.0);
    slab_z(&mut s, Z_ANNEX, -6.5, 0.0, CEIL, X1, T);
    slab_z(&mut s, -4.5, 1.6, 0.0, CEIL, X1, T);
    slab_z(&mut s, 5.6, Z_FRONT, 0.0, CEIL, X1, T);
    slab_z(&mut s, 1.6, 5.6, 0.0, sill, X1, T);
    slab_z(&mut s, 1.6, 5.6, head, CEIL, X1, T);
    // Back door lintel.
    slab_z(&mut s, -6.5, -4.5, 2.3, CEIL, X1, T);
    s.style(mint, mat::TILE, 0.0);
    s.wall_z(-4.5, 1.6, 0.0, 1.0, X1 - T * 0.5 - 0.005, false);
    gl.style(hex(0x20303c), mat::PLAIN, 0.0);
    gl.wall_z(1.6, 5.6, sill, head, X1, true);
    gl.wall_z(1.6, 5.6, sill, head, X1, false);
    // Glass mullions.
    s.style(steel, mat::CHROME, 0.0);
    for z in [3.6] {
        slab_z(&mut s, z - 0.04, z + 0.04, sill, head, X1, T * 0.4);
    }

    // ---------------- kitchen back wall (z = Z_BACK) ----------------
    s.style(plaster, mat::PAINT, 0.0);
    slab_x(&mut s, X0, CORR_DOOR_X.0, 0.0, CEIL, Z_BACK, T);
    slab_x(&mut s, CORR_DOOR_X.1, X1, 0.0, CEIL, Z_BACK, T);
    slab_x(&mut s, CORR_DOOR_X.0, CORR_DOOR_X.1, 2.3, CEIL, Z_BACK, T);
    // Kitchen tile backsplash.
    s.style(hex(0xd5dcd6), mat::TILE, 0.0);
    s.wall_x(X0 + T * 0.5, CORR_DOOR_X.0, 0.0, 1.9, Z_BACK + T * 0.5 + 0.005, true);
    s.wall_x(CORR_DOOR_X.1, X1 - T * 0.5, 0.0, 1.9, Z_BACK + T * 0.5 + 0.005, true);

    // ---------------- corridor + back rooms ----------------
    s.style(hex(0xbfb8a2), mat::PAINT, 0.0);
    // Corridor south wall with doorways (office, cooler, pump room).
    let gaps = [OFFICE_DOOR_X, COOLER_DOOR_X, PUMP_DOOR_X];
    let mut cur = X0;
    for (a, b) in gaps {
        slab_x(&mut s, cur, a, 0.0, CEIL - 0.3, Z_CORR, T);
        slab_x(&mut s, a, b, 2.3, CEIL - 0.3, Z_CORR, T);
        cur = b;
    }
    slab_x(&mut s, cur, X1, 0.0, CEIL - 0.3, Z_CORR, T);
    // Room dividers and the annex outer walls.
    for x in [-4.5, -3.5, 0.0, 1.5, 5.5] {
        slab_z(&mut s, Z_ANNEX, Z_CORR, 0.0, CEIL - 0.3, x, T);
    }
    slab_x(&mut s, X0, X1, 0.0, CEIL - 0.3, Z_ANNEX, T);
    // Cooler: frosted steel walls inside.
    s.style(hex(0xaebcc2), mat::CHROME, 0.0);
    s.wall_x(-3.35, -0.15, 0.0, 2.9, Z_ANNEX + T * 0.5 + 0.01, true);
    s.wall_z(Z_ANNEX, Z_CORR, -3.35, 0.0, 2.9, true);
    s.wall_z(Z_ANNEX, Z_CORR, -0.15, 0.0, 2.9, false);
    // Back door.
    s.style(hex(0x4a4f52), mat::CHROME, 0.0);
    slab_z(&mut s, -6.5, -4.5, 0.0, 0.0, X1, T);

    // ---------------- exterior ----------------
    exterior(&mut s);
    Shell { solid: s, glass: gl }
}

fn exterior(s: &mut Geo) {
    // Lot (asphalt) with kerb and painted bays.
    s.style(hex(0x3b3d40), mat::ASPHALT, 0.0).floor(-60.0, 24.0, Z_FRONT + 0.15, 42.0, -0.02);
    s.style(hex(0x4a4c4d), mat::CONCRETE, 0.0).floor(-60.0, 24.0, Z_FRONT - 0.15, Z_FRONT + 1.6, 0.0);
    // Kerb face.
    s.style(hex(0x6c6e70), mat::CONCRETE, 0.0).bbox(v3(-60.0, -0.1, Z_FRONT + 1.6), v3(24.0, 0.0, Z_FRONT + 1.75));
    // Parking bays.
    s.style(hex(0xcfcab8), mat::PLAIN, 0.0);
    for i in 0..12 {
        let x = -30.0 + i as f32 * 3.6;
        s.bbox(v3(x, -0.015, 9.0), v3(x + 0.12, -0.012, 13.5));
    }
    // The road.
    s.style(hex(0x2e3033), mat::ASPHALT, 0.0).floor(-200.0, 200.0, 40.0, 54.0, -0.04);
    s.style(hex(0xd9b84a), mat::PLAIN, 0.0);
    for i in 0..40 {
        let x = -190.0 + i as f32 * 10.0;
        s.bbox(v3(x, -0.035, 46.8), v3(x + 4.0, -0.03, 47.2));
    }
    // Ground out to the horizon: gravel and dead grass.
    s.style(hex(0x2e332a), mat::GRASS, 0.0).floor(-220.0, 220.0, 54.0, 220.0, -0.1);
    s.style(hex(0x2c2f2a), mat::GRASS, 0.0).floor(-220.0, -60.0, -40.0, 54.0, -0.1);
    s.style(hex(0x2f322c), mat::GRASS, 0.0).floor(-60.0, 24.0, 42.0, 54.0, -0.1);
    // East: the quarry rim. Gravel shelf, then a cliff down to the lake.
    s.style(hex(0x4a4d4f), mat::CONCRETE, 0.0).floor(9.2, 24.0, -24.0, Z_FRONT, -0.02);
    s.style(hex(0x4a4d4f), mat::CONCRETE, 0.0).floor(9.0, 24.0, Z_FRONT, 42.0, -0.03);
    s.style(hex(0x3c3f40), mat::CONCRETE, 0.0).floor(-60.0, 9.0, -30.0, Z_ANNEX - 0.15, -0.05);
    s.style(hex(0x3c3f40), mat::CONCRETE, 0.0).floor(9.0, 24.0, -30.0, -24.0, -0.05);
    // Quarry walls: terraced dark cliffs drop from x = 24 to the water far below.
    let rock = hex(0x2a2b2d);
    s.style(rock, mat::CONCRETE, 0.0);
    for (i, (x, y, h)) in [(24.0, -3.0, 3.0), (30.0, -9.0, 6.0), (36.0, -15.0, 6.0), (44.0, -22.0, 7.0)].iter().enumerate() {
        s.bbox(v3(*x, *y - h, -60.0 - i as f32 * 4.0), v3(*x + 8.0, *y, 80.0));
    }
    // Chain-link fence along the rim, posts only (the wire is a dark gauze quad).
    s.style(hex(0x70787c), mat::CHROME, 0.0);
    for i in 0..22 {
        let z = -20.0 + i as f32 * 2.4;
        s.rod(v3(23.2, -0.2, z), v3(23.2, 2.0, z), 0.04, 5);
    }
    s.rod(v3(23.2, 2.0, -20.0), v3(23.2, 2.0, 30.8), 0.03, 5);
    s.rod(v3(23.2, 0.9, -20.0), v3(23.2, 0.9, 30.8), 0.02, 5);
    // Hills: huge dark cones ringing the town, fogged to silhouettes.
    s.style(hex(0x16191c), mat::CONCRETE, 0.0);
    for i in 0..16 {
        let a = i as f32 / 16.0 * std::f32::consts::TAU + 0.2;
        let r = 160.0 + 30.0 * ((i * 7 % 5) as f32 / 5.0);
        let h = 22.0 + ((i * 13) % 7) as f32 * 4.0;
        s.frustum(v3(a.cos() * r, -0.5, a.sin() * r), 55.0 + (i % 3) as f32 * 8.0, 2.0, h, 7);
    }
    // Town lights far across the water.
    s.style(hex(0xffd990), mat::PLAIN, 1.0);
    for i in 0..26 {
        let t = i as f32;
        let x = 70.0 + ((t * 37.0) % 41.0);
        let z = -50.0 + t * 4.4;
        let y = -6.0 + ((t * 11.0) % 7.0) * 0.5;
        s.bbox(v3(x, y, z), v3(x + 0.25, y + 0.22, z + 0.25));
    }
    // A telegraph pole line along the road.
    s.style(hex(0x2b241c), mat::WOOD, 0.0);
    for i in 0..9 {
        let x = -80.0 + i as f32 * 20.0;
        s.rod(v3(x, -0.1, 38.0), v3(x, 8.5, 38.0), 0.12, 6);
        s.bbox(v3(x - 1.0, 7.7, 37.9), v3(x + 1.0, 7.85, 38.1));
    }
    // Dumpster and crates by the back door, a bench by the front.
    s.style(hex(0x2f4a3b), mat::PAINT, 0.0).bbox(v3(11.0, 0.0, -9.5), v3(13.4, 1.25, -7.9));
    s.style(hex(0x20332a), mat::PAINT, 0.0).bbox(v3(10.95, 1.25, -9.55), v3(13.45, 1.32, -7.85));
    s.style(hex(0x5b4636), mat::WOOD, 0.0);
    s.bbox(v3(-3.5, 0.45, Z_FRONT + 0.4), v3(-1.0, 0.52, Z_FRONT + 0.8));
    s.bbox(v3(-3.4, 0.0, Z_FRONT + 0.45), v3(-3.3, 0.45, Z_FRONT + 0.75));
    s.bbox(v3(-1.2, 0.0, Z_FRONT + 0.45), v3(-1.1, 0.45, Z_FRONT + 0.75));
    s.bbox(v3(-3.5, 0.52, Z_FRONT + 0.75), v3(-1.0, 1.0, Z_FRONT + 0.82));
    // Exterior skin: aluminium panels and a red band so the diner reads from the lot.
    s.style(hex(0xb7bec2), mat::CHROME, 0.0);
    s.bbox(v3(X0 - 0.05, 0.0, Z_FRONT + 0.15), v3(X1 + 0.05, 0.92, Z_FRONT + 0.22));
    s.style(hex(0xa5262c), mat::PAINT, 0.0);
    s.bbox(v3(X0 - 0.05, 2.5, Z_FRONT + 0.15), v3(X1 + 0.05, 3.2, Z_FRONT + 0.22));
    s.style(hex(0xe5ddc7), mat::PAINT, 0.0);
    s.bbox(v3(X0 - 0.05, 3.2, Z_FRONT - 0.2), v3(X1 + 0.05, 3.5, Z_FRONT + 0.25));
    s.style(hex(0x3a3836), mat::PAINT, 0.0);
    s.bbox(v3(X0 - 0.2, 3.2, Z_ANNEX - 0.2), v3(X1 + 0.2, 3.4, Z_FRONT + 0.3));
    // Roof edge.
    s.at(Mat4::IDENTITY, |g| {
        g.style(shade(hex(0x2a2826), 1.0), mat::CONCRETE, 0.0);
        g.bbox(v3(X0 - 0.3, 3.2, Z_ANNEX - 0.3), v3(X1 + 0.3, 3.3, Z_FRONT + 0.4));
    });
    let _ = dark_unused();
}

fn dark_unused() -> f32 {
    0.0
}
