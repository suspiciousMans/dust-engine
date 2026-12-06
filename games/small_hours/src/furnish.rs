//! Furniture and equipment: the counter, stools, booths, the kitchen line,
//! the jukebox, the back rooms' fittings. Static meshes, split into
//! `solid` (lit normally) and `glow` (emissive: bulbs, neon tubes, panels).

use dust_engine::glam::{Mat4, Vec3};

use crate::geo::{hex, mat, shade, Geo};
use crate::layout::*;

pub struct Furnishing {
    pub solid: Geo,
    pub glow: Geo,
}

fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn stool(g: &mut Geo, x: f32, z: f32) {
    let chrome = hex(0xc4cbd0);
    let red = hex(0x9c1f27);
    g.style(chrome, mat::CHROME, 0.0);
    g.cylinder(v3(x, 0.0, z), 0.2, 0.03, 12);
    g.cylinder(v3(x, 0.03, z), 0.035, 0.52, 8);
    g.style(red, mat::VINYL, 0.0);
    g.cylinder(v3(x, 0.55, z), 0.2, 0.1, 14);
    g.style(chrome, mat::CHROME, 0.0);
    g.cylinder(v3(x, 0.54, z), 0.205, 0.015, 14);
}

fn booth(g: &mut Geo, bx: f32) {
    let red = hex(0x9c1f27);
    let chrome = hex(0xc4cbd0);
    let top = hex(0xd8d2bf);
    // Table.
    g.style(top, mat::VINYL, 0.0).bbox(v3(bx - 0.6, 0.73, 4.55), v3(bx + 0.6, 0.78, 5.35));
    g.style(chrome, mat::CHROME, 0.0).bbox(v3(bx - 0.62, 0.72, 4.53), v3(bx + 0.62, 0.74, 5.37));
    g.cylinder(v3(bx, 0.0, 4.95), 0.2, 0.025, 10);
    g.cylinder(v3(bx, 0.02, 4.95), 0.04, 0.7, 8);
    // Room-side bench (faces +z): seat, back.
    g.style(red, mat::VINYL, 0.0);
    g.bbox(v3(bx - 0.9, 0.0, 3.85), v3(bx + 0.9, 0.42, 4.4));
    g.bbox(v3(bx - 0.9, 0.42, 3.85), v3(bx + 0.9, 1.1, 3.98));
    g.style(chrome, mat::CHROME, 0.0).bbox(v3(bx - 0.9, 1.08, 3.84), v3(bx + 0.9, 1.12, 4.0));
    // Window-side bench (faces -z).
    g.style(red, mat::VINYL, 0.0);
    g.bbox(v3(bx - 0.9, 0.0, 5.55), v3(bx + 0.9, 0.42, 6.0));
    g.bbox(v3(bx - 0.9, 0.42, 5.88), v3(bx + 0.9, 1.1, 6.0));
    // Table clutter: napkins, salt, ketchup.
    g.style(hex(0xcfd3d4), mat::CHROME, 0.0).cylinder(v3(bx - 0.05, 0.78, 4.9), 0.03, 0.1, 6);
    g.style(hex(0xb3202a), mat::PLAIN, 0.0).cylinder(v3(bx + 0.12, 0.78, 4.92), 0.03, 0.14, 6);
    g.style(hex(0xe9e2cc), mat::PLAIN, 0.0).bbox(v3(bx - 0.2, 0.78, 4.95), v3(bx - 0.1, 0.9, 5.05));
}

fn counter(g: &mut Geo, glow: &mut Geo) {
    let chrome = hex(0xc4cbd0);
    let cream = hex(0xe3dcc5);
    let red = hex(0xa5262c);
    let x0 = COUNTER_X0;
    let x1 = COUNTER_X1;
    // Body: cream panels with a red kick.
    g.style(cream, mat::PAINT, 0.0).bbox(v3(x0, 0.0, COUNTER_Z0), v3(x1, COUNTER_TOP - 0.04, COUNTER_Z1));
    g.style(red, mat::PAINT, 0.0).bbox(v3(x0, 0.0, COUNTER_Z1), v3(x1, 0.14, COUNTER_Z1 + 0.04));
    // Chrome foot rail.
    g.style(chrome, mat::CHROME, 0.0).rod(v3(x0 + 0.1, 0.22, COUNTER_Z1 + 0.28), v3(x1 - 0.1, 0.22, COUNTER_Z1 + 0.28), 0.025, 6);
    // Top slab with an overhang and a chrome lip.
    g.style(hex(0xd2c7aa), mat::VINYL, 0.0).bbox(v3(x0 - 0.05, COUNTER_TOP - 0.04, COUNTER_Z0 - 0.05), v3(x1 + 0.05, COUNTER_TOP, COUNTER_Z1 + 0.18));
    g.style(chrome, mat::CHROME, 0.0).bbox(v3(x0 - 0.06, COUNTER_TOP - 0.05, COUNTER_Z1 + 0.18), v3(x1 + 0.06, COUNTER_TOP + 0.005, COUNTER_Z1 + 0.21));
    // End cap wall on the west side, with the staff gap on the east.
    g.style(cream, mat::PAINT, 0.0).bbox(v3(X0, 0.0, COUNTER_Z0), v3(x0, 1.15, COUNTER_Z1));
    // Napkin boxes and sugar pourers along the top.
    for i in 0..5 {
        let x = -5.6 + i as f32 * 2.0;
        g.style(hex(0xcfd3d4), mat::CHROME, 0.0).bbox(v3(x, COUNTER_TOP, 1.0), v3(x + 0.16, COUNTER_TOP + 0.13, 1.14));
        g.style(hex(0xd7c78f), mat::PLAIN, 0.0).cylinder(v3(x + 0.35, COUNTER_TOP, 1.05), 0.04, 0.12, 6);
    }
    // Pass shelf and ticket rail above the staff side.
    g.style(hex(0x5b4636), mat::WOOD, 0.0).bbox(v3(-2.4, 1.7, 0.5), v3(2.4, 1.74, 0.72));
    g.style(chrome, mat::CHROME, 0.0).rod(v3(-2.4, 1.92, 0.58), v3(2.4, 1.92, 0.58), 0.015, 6);
    g.rod(v3(-2.35, 1.74, 0.58), v3(-2.35, 1.92, 0.58), 0.012, 5);
    g.rod(v3(2.35, 1.74, 0.58), v3(2.35, 1.92, 0.58), 0.012, 5);
    // Pie case on the counter.
    g.style(hex(0xcfd3d4), mat::CHROME, 0.0).bbox(v3(-1.5, COUNTER_TOP, 0.65), v3(-0.5, COUNTER_TOP + 0.04, 1.2));
    g.style(hex(0xb78b4d), mat::PAINT, 0.0);
    for i in 0..4 {
        let x = -1.35 + i as f32 * 0.25;
        g.cylinder(v3(x, COUNTER_TOP + 0.04, 0.9), 0.1, 0.05, 8);
        g.cylinder(v3(x, COUNTER_TOP + 0.3, 0.9), 0.1, 0.05, 8);
    }
    g.style(hex(0xb3202a), mat::PLAIN, 0.0);
    for i in 0..4 {
        let x = -1.35 + i as f32 * 0.25;
        g.cylinder(v3(x, COUNTER_TOP + 0.09, 0.9), 0.07, 0.02, 8);
    }
    glow.style(hex(0xfff0c8), mat::PLAIN, 0.7).bbox(v3(-1.48, COUNTER_TOP + 0.4, 0.7), v3(-0.52, COUNTER_TOP + 0.42, 1.15));
    // Cash register.
    g.style(hex(0x8a8f8f), mat::CHROME, 0.0).bbox(v3(-5.65, COUNTER_TOP, 0.65), v3(-5.15, COUNTER_TOP + 0.25, 1.05));
    g.style(hex(0x2b2d2e), mat::PAINT, 0.0).bbox(v3(-5.6, COUNTER_TOP + 0.25, 0.75), v3(-5.2, COUNTER_TOP + 0.45, 0.9));
    glow.style(hex(0x7dffb0), mat::PLAIN, 0.8).bbox(v3(-5.55, COUNTER_TOP + 0.3, 0.9), v3(-5.25, COUNTER_TOP + 0.4, 0.92));
}

fn kitchen_line(g: &mut Geo, glow: &mut Geo) {
    let steel = hex(0xbfc6ca);
    let dark = hex(0x2b2c2e);
    let bt = BACK_TOP;
    // Base cabinet run along the back wall.
    g.style(hex(0xa9b0b3), mat::CHROME, 0.0).bbox(v3(-7.0, 0.0, Z_BACK + 0.15), v3(5.9, bt - 0.04, -3.55));
    g.style(hex(0x8e969a), mat::CHROME, 0.0).bbox(v3(-7.05, bt - 0.04, Z_BACK + 0.15), v3(5.95, bt, -3.5));
    // Reach-in fridge and oven stand taller at the west end.
    g.style(steel, mat::CHROME, 0.0).bbox(v3(-9.0, 0.0, Z_BACK + 0.15), v3(-8.05, 2.0, -3.55));
    g.style(dark, mat::PAINT, 0.0).bbox(v3(-8.95, 1.2, -3.56), v3(-8.1, 1.25, -3.54));
    g.style(hex(0x7d8386), mat::CHROME, 0.0).bbox(v3(-8.0, 0.0, Z_BACK + 0.15), v3(-7.0, 1.15, -3.55));
    g.style(dark, mat::PAINT, 0.0).bbox(v3(-7.9, 0.5, -3.56), v3(-7.1, 1.0, -3.54));
    glow.style(hex(0xff7a2a), mat::PLAIN, 0.3).bbox(v3(-7.8, 0.55, -3.55), v3(-7.2, 0.95, -3.545));

    // Fryer: two baskets in a steel well.
    g.style(dark, mat::PAINT, 0.0).bbox(v3(-6.85, bt, -4.3), v3(-5.25, bt + 0.12, -3.7));
    g.style(hex(0xc89c3a), mat::PLAIN, 0.0).bbox(v3(-6.8, bt + 0.12, -4.25), v3(-5.3, bt + 0.125, -3.75));
    // Griddle with hood.
    g.style(hex(0x1e1f20), mat::CHROME, 0.0).bbox(v3(-4.85, bt, -4.3), v3(-2.25, bt + 0.05, -3.6));
    g.style(steel, mat::CHROME, 0.0).bbox(v3(-4.85, bt + 0.05, -3.65), v3(-2.25, bt + 0.2, -3.58));
    g.style(steel, mat::CHROME, 0.0).frustum(v3(-3.55, 2.0, -4.0), 1.7, 0.7, 0.6, 4);
    g.bbox(v3(-3.9, 2.6, -4.3), v3(-3.2, 3.2, -3.9));
    // Toaster.
    g.style(hex(0xb9bfc2), mat::CHROME, 0.0).bbox(v3(-2.05, bt, -4.25), v3(-0.95, bt + 0.22, -3.8));
    g.style(dark, mat::PAINT, 0.0).bbox(v3(-1.9, bt + 0.22, -4.15), v3(-1.5, bt + 0.225, -3.9)).bbox(v3(-1.45, bt + 0.22, -4.15), v3(-1.05, bt + 0.225, -3.9));
    // Soda fountain tower and the milkshake mixer.
    g.style(hex(0xc3cacd), mat::CHROME, 0.0).bbox(v3(-0.7, bt, -4.3), v3(0.1, bt + 0.7, -3.8));
    g.style(hex(0x3d8f6e), mat::PAINT, 0.0).bbox(v3(-0.65, bt + 0.45, -3.82), v3(0.05, bt + 0.6, -3.78));
    g.style(steel, mat::CHROME, 0.0);
    for i in 0..3 {
        g.rod(v3(-0.55 + i as f32 * 0.25, bt + 0.4, -3.8), v3(-0.55 + i as f32 * 0.25, bt + 0.28, -3.62), 0.02, 5);
    }
    g.style(hex(0xe5ddc7), mat::PAINT, 0.0).bbox(v3(0.3, bt, -4.3), v3(1.0, bt + 0.12, -3.8));
    g.style(hex(0xe5ddc7), mat::PAINT, 0.0).bbox(v3(0.35, bt + 0.12, -4.3), v3(0.55, bt + 0.72, -4.1));
    g.style(steel, mat::CHROME, 0.0).rod(v3(0.7, bt + 0.7, -4.2), v3(0.7, bt + 0.3, -3.95), 0.02, 5);
    g.cylinder(v3(0.7, bt + 0.12, -3.95), 0.09, 0.25, 8);
    // Coffee station: two glass pots and the urn behind them.
    g.style(hex(0x1f2021), mat::PAINT, 0.0).bbox(v3(1.2, bt, -4.3), v3(2.45, bt + 0.45, -3.7));
    g.style(hex(0x2e2218), mat::PLAIN, 0.0);
    for x in [1.55, 2.1] {
        g.cylinder(v3(x, bt + 0.03, -3.95), 0.1, 0.22, 8);
    }
    g.style(hex(0xcfd3d4), mat::CHROME, 0.0).cylinder(v3(2.9, bt, -4.1), 0.18, 0.4, 10).cylinder(v3(2.9, bt + 0.4, -4.1), 0.14, 0.06, 10);
    // Soup warmer.
    g.style(hex(0x6e1f1b), mat::PAINT, 0.0).cylinder(v3(3.4, bt, -4.05), 0.24, 0.28, 12);
    g.style(hex(0xcfd3d4), mat::CHROME, 0.0).cylinder(v3(3.4, bt + 0.28, -4.05), 0.25, 0.03, 12);
    // Sink: two basins, tall faucet.
    g.style(hex(0x6f787c), mat::CHROME, 0.0).bbox(v3(4.15, bt, -4.3), v3(5.75, bt + 0.04, -3.7));
    g.style(hex(0x2d3436), mat::PAINT, 0.0).bbox(v3(4.25, bt + 0.04, -4.2), v3(4.95, bt + 0.045, -3.8)).bbox(v3(5.0, bt + 0.04, -4.2), v3(5.65, bt + 0.045, -3.8));
    g.style(hex(0xcfd3d4), mat::CHROME, 0.0).rod(v3(4.97, bt + 0.04, -4.35), v3(4.97, bt + 0.6, -4.35), 0.03, 6).rod(v3(4.97, bt + 0.6, -4.35), v3(4.97, bt + 0.55, -4.0), 0.025, 6);
    // Shelves above with stacked plates and cups.
    g.style(hex(0x5b4636), mat::WOOD, 0.0).bbox(v3(3.1, 1.5, -4.35), v3(5.9, 1.54, -3.95));
    g.style(hex(0xe8e3d3), mat::PLAIN, 0.0);
    for i in 0..4 {
        g.cylinder(v3(3.4 + i as f32 * 0.04, 1.54, -4.15), 0.14, 0.18, 10);
    }
    g.style(hex(0xcfd3d4), mat::PLAIN, 0.0);
    for i in 0..4 {
        g.cylinder(v3(4.6 + i as f32 * 0.25, 1.54, -4.15), 0.07, 0.1, 8);
    }
    // Shelf of menus / the "we reserve the right" sign, over the line.
    g.style(hex(0x2a2523), mat::PAINT, 0.0).bbox(v3(-6.5, 2.0, -4.38), v3(-5.0, 2.7, -4.34));
    g.style(hex(0x2a2523), mat::PAINT, 0.0).bbox(v3(-1.5, 2.0, -4.38), v3(2.5, 2.7, -4.34));
    glow.style(hex(0xf2e3b0), mat::PLAIN, 0.12);
    for i in 0..6 {
        glow.bbox(v3(-1.35, 2.58 - i as f32 * 0.1, -4.335), v3(-0.3 - (i % 3) as f32 * 0.2, 2.62 - i as f32 * 0.1, -4.33));
        glow.bbox(v3(-0.1, 2.58 - i as f32 * 0.1, -4.335), v3(0.8 + (i % 2) as f32 * 0.4, 2.62 - i as f32 * 0.1, -4.33));
    }
    // Wall clock.
    g.style(hex(0x1c1a19), mat::PAINT, 0.0).bbox(v3(-0.3, 2.6, -4.36), v3(0.3, 3.2, -4.3));
    // Prep island.
    g.style(hex(0xa9b0b3), mat::CHROME, 0.0).bbox(v3(-1.6, 0.0, -2.2), v3(1.2, 0.86, -1.5));
    g.style(hex(0x7a5a3a), mat::WOOD, 0.0).bbox(v3(-1.65, 0.86, -2.25), v3(1.25, 0.93, -1.45));
    // Radio on its shelf.
    g.style(hex(0x5b4636), mat::WOOD, 0.0).bbox(v3(-3.2, 1.5, -4.4), v3(-2.6, 1.54, -4.1));
    g.style(hex(0x7b4a2a), mat::WOOD, 0.0).bbox(v3(-3.1, 1.54, -4.35), v3(-2.7, 1.75, -4.15));
    glow.style(hex(0xffc87a), mat::PLAIN, 0.6).bbox(v3(-3.05, 1.6, -4.15), v3(-2.75, 1.7, -4.14));
}

fn jukebox(g: &mut Geo, glow: &mut Geo) {
    let wood = hex(0x6b3a1e);
    g.style(wood, mat::WOOD, 0.0).bbox(v3(-9.0, 0.0, 1.95), v3(-8.3, 1.3, 2.85));
    g.at(Mat4::from_translation(v3(-8.65, 1.3, 2.4)), |g| {
        g.cylinder(v3(0.0, 0.0, 0.0), 0.45, 0.4, 14);
    });
    g.style(hex(0xc4cbd0), mat::CHROME, 0.0).bbox(v3(-8.32, 0.15, 2.0), v3(-8.28, 0.2, 2.8));
    glow.style(hex(0xff4aa0), mat::PLAIN, 0.9).bbox(v3(-8.31, 0.35, 2.05), v3(-8.29, 1.2, 2.2));
    glow.style(hex(0x40e0ff), mat::PLAIN, 0.9).bbox(v3(-8.31, 0.35, 2.6), v3(-8.29, 1.2, 2.75));
    glow.style(hex(0xffd23f), mat::PLAIN, 0.8).bbox(v3(-8.31, 0.45, 2.25), v3(-8.29, 1.0, 2.55));
    glow.style(hex(0xffe8a8), mat::PLAIN, 0.8).cylinder(v3(-8.55, 1.3, 2.4), 0.3, 0.3, 12);
}

fn back_rooms(g: &mut Geo, glow: &mut Geo) {
    // Office: Dot's desk, chair, filing cabinet, safe, a lamp.
    g.style(hex(0x5b3d28), mat::WOOD, 0.0).bbox(v3(-6.2, 0.72, -9.9), v3(-4.5, 0.78, -8.6));
    g.bbox(v3(-6.15, 0.0, -9.85), v3(-6.0, 0.72, -8.65)).bbox(v3(-4.7, 0.0, -9.85), v3(-4.55, 0.72, -8.65));
    g.style(hex(0x3f5a49), mat::VINYL, 0.0).bbox(v3(-5.6, 0.4, -8.4), v3(-5.1, 0.48, -7.9)).bbox(v3(-5.6, 0.48, -8.0), v3(-5.1, 1.0, -7.9));
    g.style(hex(0x5f6b6f), mat::CHROME, 0.0).bbox(v3(-9.0, 0.0, -9.9), v3(-8.3, 1.4, -9.2));
    g.style(hex(0x1f2527), mat::CHROME, 0.0).bbox(v3(-8.9, 0.0, -8.6), v3(-8.2, 0.9, -7.9));
    glow.style(hex(0xffcf80), mat::PLAIN, 0.7).cylinder(v3(-5.6, 0.78, -9.5), 0.1, 0.18, 8);
    g.style(hex(0x2f3d36), mat::PAINT, 0.0).cylinder(v3(-5.6, 0.78, -9.5), 0.04, 0.1, 6);
    // The ledger open on the desk.
    g.style(hex(0xd8c9a4), mat::PLAIN, 0.0).bbox(v3(-5.3, 0.78, -9.25), v3(-4.75, 0.8, -8.85));
    g.style(hex(0x2d1f18), mat::PAINT, 0.0).bbox(v3(-5.32, 0.77, -9.27), v3(-4.73, 0.78, -8.83));
    // Cooler: racks of pie tins and crates; a hanging bulb.
    g.style(hex(0x9aa4a8), mat::CHROME, 0.0);
    for y in [0.35, 0.95, 1.55] {
        g.bbox(v3(-3.4, y, -9.9), v3(-2.9, y + 0.04, -7.7));
        g.bbox(v3(-0.5, y, -9.9), v3(-0.1, y + 0.04, -7.7));
    }
    g.style(hex(0x8a6a44), mat::WOOD, 0.0);
    for i in 0..4 {
        g.bbox(v3(-3.35, 0.04, -9.8 + i as f32 * 0.5), v3(-2.95, 0.34, -9.4 + i as f32 * 0.5));
        g.bbox(v3(-0.45, 0.04, -9.8 + i as f32 * 0.5), v3(-0.12, 0.34, -9.4 + i as f32 * 0.5));
    }
    g.style(hex(0xcfd3d4), mat::PLAIN, 0.0);
    for i in 0..6 {
        g.cylinder(v3(-3.2, 0.99, -9.7 + i as f32 * 0.3), 0.1, 0.03, 8);
    }
    // Pump room: a housing, pipes, a valve wheel, the hatch to the cellar.
    g.style(hex(0x3d4a50), mat::CHROME, 0.0).bbox(v3(2.2, 0.0, -9.9), v3(3.5, 1.3, -8.7));
    g.style(hex(0x6f7a7e), mat::CHROME, 0.0).rod(v3(2.6, 1.3, -9.3), v3(2.6, 2.9, -9.3), 0.07, 8).rod(v3(3.1, 1.3, -9.3), v3(3.1, 2.9, -9.3), 0.07, 8);
    g.style(hex(0xa5262c), mat::PAINT, 0.0).cylinder(v3(2.85, 1.3, -8.69), 0.18, 0.04, 12);
    g.style(hex(0x2b2c2e), mat::CONCRETE, 0.0).bbox(v3(3.9, -0.02, -9.0), v3(5.0, 0.0, -7.8));
    g.style(hex(0x151617), mat::PAINT, 0.0).bbox(v3(4.0, 0.0, -8.9), v3(4.9, 0.005, -7.9));
    // Corridor odds and ends: a mop bucket, coat hooks, a bare bulb.
    g.style(hex(0x7e8a8f), mat::CHROME, 0.0).cylinder(v3(-7.9, 0.0, -5.8), 0.22, 0.3, 10);
    g.style(hex(0x5b4636), mat::WOOD, 0.0).bbox(v3(8.4, 1.8, -6.45), v3(8.9, 1.85, -6.4));
    g.style(hex(0x6a2a24), mat::CLOTH, 0.0).bbox(v3(8.55, 0.7, -6.4), v3(8.8, 1.8, -6.3));
    glow.style(hex(0xffe0a0), mat::PLAIN, 0.9).sphere(v3(0.0, CEIL - 0.45, -5.5), 0.08).sphere(v3(-6.5, CEIL - 0.45, -8.2), 0.08).sphere(v3(3.4, CEIL - 0.45, -8.2), 0.08).sphere(v3(-1.7, CEIL - 0.45, -8.4), 0.08);
}

fn ceiling_lamps(g: &mut Geo, glow: &mut Geo) {
    for (x, z) in LAMPS {
        g.style(hex(0x2a2523), mat::PAINT, 0.0).rod(v3(x, CEIL, z), v3(x, CEIL - 0.6, z), 0.012, 5);
        g.style(hex(0x1d3b33), mat::PAINT, 0.0).frustum(v3(x, CEIL - 0.9, z), 0.34, 0.08, 0.3, 12);
        glow.style(hex(0xffd8a0), mat::PLAIN, 1.0).sphere(v3(x, CEIL - 0.92, z), 0.1);
    }
}

fn decor(g: &mut Geo, glow: &mut Geo) {
    // Framed photographs and pennants on the west and east walls.
    for (i, z) in [-1.0f32, 3.2, 4.6].iter().enumerate() {
        g.style(hex(0x4a3524), mat::WOOD, 0.0).bbox(v3(X0 + 0.15, 1.5, z - 0.3), v3(X0 + 0.2, 2.1, z + 0.3));
        g.style(shade(hex(0xc9b890), 0.7 + i as f32 * 0.1), mat::PLAIN, 0.0).bbox(v3(X0 + 0.2, 1.55, z - 0.25), v3(X0 + 0.205, 2.05, z + 0.25));
    }
    // "OPEN ALL NIGHT" neon in the window: tubes as thin bars.
    glow.style(hex(0xff5aa0), mat::PLAIN, 1.0);
    glow.bbox(v3(-5.6, 2.0, Z_FRONT - 0.35), v3(-2.8, 2.05, Z_FRONT - 0.33));
    glow.bbox(v3(-5.6, 2.35, Z_FRONT - 0.35), v3(-2.8, 2.4, Z_FRONT - 0.33));
    glow.style(hex(0x4fe3ff), mat::PLAIN, 1.0);
    glow.bbox(v3(-5.6, 2.0, Z_FRONT - 0.35), v3(-5.55, 2.4, Z_FRONT - 0.33));
    glow.bbox(v3(-2.85, 2.0, Z_FRONT - 0.35), v3(-2.8, 2.4, Z_FRONT - 0.33));
    glow.bbox(v3(-5.0, 2.15, Z_FRONT - 0.35), v3(-3.4, 2.25, Z_FRONT - 0.33));
}

pub fn build() -> Furnishing {
    let mut g = Geo::new();
    let mut glow = Geo::new();
    counter(&mut g, &mut glow);
    for i in 0..STOOLS {
        stool(&mut g, stool_x(i), STOOL_Z);
    }
    for &bx in &BOOTHS {
        booth(&mut g, bx);
    }
    kitchen_line(&mut g, &mut glow);
    jukebox(&mut g, &mut glow);
    back_rooms(&mut g, &mut glow);
    ceiling_lamps(&mut g, &mut glow);
    decor(&mut g, &mut glow);
    Furnishing { solid: g, glow }
}
