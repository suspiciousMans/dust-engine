//! Every building, landmark and creature as little procedural pixel art.
//! Drawn flat and bright; the light pass in `art.rs` decides what is seen.

use dust_engine::pixel::{hex, Color};

use crate::defs::*;
use crate::map::LandmarkKind;
use crate::pen::{mix, shade, Pen};

const WOOD: Color = hex(0x8a5a30);
const WOOD_D: Color = hex(0x5a3a1e);
const WOOD_L: Color = hex(0xb07c44);
const STONE: Color = hex(0x8c8a88);
const STONE_D: Color = hex(0x56524f);
const STONE_L: Color = hex(0xb4b0a8);
const BRICK: Color = hex(0x9a4a38);
const ROOF: Color = hex(0x7a3a2a);
const ROOF_D: Color = hex(0x562a20);
const IRON: Color = hex(0x6c7888);
const IRON_D: Color = hex(0x3c4552);
const BRASS: Color = hex(0xe0b050);
const WIN: Color = hex(0x20160e);
const LUMEN: Color = hex(0x7ce8ff);
const LUMEN_D: Color = hex(0x2a8aa8);
const TALLOW: Color = hex(0xffc060);
const CLOTH: Color = hex(0xb8a070);

/// Draw `kind` with its footprint's top-left at the pen origin. `p` is build progress 0..1
/// (the sprite rises with it), `t` is time for animation, `on` whether it is working.
pub fn building(pen: &mut Pen, kind: Kind, p: f32, t: f32, on: bool) {
    let d = def(kind);
    let (w, h) = (d.w * 8, d.h * 8);
    if p < 1.0 {
        scaffold(pen, w, h, p);
        // The sprite shows through up to the build line.
        let rise = (p * (h + 12) as f32) as i32;
        let (save, sb) = (pen.clip_top, pen.clip_bottom);
        pen.clip_top = save.max(pen.oy + h - rise);
        pen.clip_bottom = sb;
        body(pen, kind, w, h, t, on);
        pen.clip_top = save;
        return;
    }
    body(pen, kind, w, h, t, on);
}

fn scaffold(pen: &mut Pen, w: i32, h: i32, p: f32) {
    pen.rect(0, h - 2, w, 2, WOOD_D);
    let top = h - ((p * (h + 10) as f32) as i32 + 4).min(h + 8);
    for x in (0..w).step_by(5) {
        pen.vl(x.min(w - 1), top.max(-6), h - top.max(-6), WOOD);
    }
    let mut y = h - 5;
    while y > top && y > -6 {
        pen.hl(0, y, w, WOOD_L);
        y -= 5;
    }
}

fn windows(pen: &mut Pen, x: i32, y: i32, n: i32, gap: i32) {
    for i in 0..n {
        pen.rect(x + i * gap, y, 2, 2, WIN);
    }
}

fn body(pen: &mut Pen, kind: Kind, w: i32, h: i32, t: f32, on: bool) {
    match kind {
        Kind::Hearth => {
            pen.block(1, 6, w - 2, h - 7, STONE, STONE_L, STONE_D);
            pen.gable(0, w, 8, 8, ROOF, ROOF_D);
            pen.rect(3, -2, 3, 6, STONE_D); // chimney
            pen.rect(9, 14, 6, 9, WOOD_D); // great door
            pen.rect(10, 15, 4, 8, WIN);
            windows(pen, 3, 13, 1, 0);
            windows(pen, 18, 13, 1, 0);
            pen.hl(2, 10, w - 4, STONE_D);
        }
        Kind::Lamp => {
            pen.rect(3, 3, 2, 5, WOOD_D);
            pen.rect(2, 1, 4, 3, IRON);
            pen.rect(3, 2, 2, 1, WIN);
            pen.rect(1, 7, 6, 1, WOOD_D);
        }
        Kind::Lantern => {
            pen.rect(3, 2, 2, 6, IRON);
            pen.rect(2, -1, 4, 4, IRON_D);
            pen.rect(3, 0, 2, 2, LUMEN_D);
            pen.rect(1, 7, 6, 1, IRON);
        }
        Kind::Beacon => {
            pen.rect(2, 3, 2, 13, IRON);
            pen.rect(12, 3, 2, 13, IRON);
            for y in (6..15).step_by(3) {
                pen.hl(3, y, 10, IRON_D);
            }
            pen.rect(4, -3, 8, 6, IRON_D);
            pen.rect(5, -2, 6, 4, LUMEN_D);
            pen.rect(0, 14, 16, 2, STONE_D);
        }
        Kind::Cabin => {
            pen.block(1, 7, w - 2, h - 8, WOOD, WOOD_L, WOOD_D);
            pen.gable(0, w, 8, 8, ROOF, ROOF_D);
            pen.rect(7, 11, 3, 5, WOOD_D);
            windows(pen, 3, 11, 1, 0);
            windows(pen, 12, 11, 1, 0);
        }
        Kind::Tenement => {
            pen.block(1, 4, w - 2, h - 5, STONE, STONE_L, STONE_D);
            pen.rect(0, 2, w, 3, ROOF_D);
            for r in 0..3 {
                windows(pen, 3, 8 + r * 6, 3, 4);
            }
            pen.rect(6, h - 6, 4, 6, WOOD_D);
            pen.rect(12, -2, 2, 5, STONE_D);
        }
        Kind::Woodcutter => {
            pen.block(1, 8, 9, 7, WOOD, WOOD_L, WOOD_D);
            pen.gable(0, 11, 9, 5, ROOF, ROOF_D);
            for i in 0..3 {
                pen.rect(11 + i * 2, 12, 2, 3, WOOD_L);
                pen.px(11 + i * 2, 13, WOOD_D);
            }
            pen.rect(11, 9, 4, 3, WOOD_L);
            pen.rect(13, 6, 1, 4, IRON); // axe in a stump
        }
        Kind::Quarry => {
            pen.rect(0, 6, w, 10, STONE_D);
            pen.rect(2, 8, 12, 6, hex(0x2a2826));
            pen.block(2, 3, 5, 4, STONE, STONE_L, STONE_D);
            pen.block(9, 4, 5, 3, STONE_L, STONE_L, STONE);
            pen.rect(12, -3, 1, 8, WOOD);
            pen.hl(8, -3, 6, WOOD);
        }
        Kind::IronMine => {
            pen.rect(0, 5, w, 11, STONE_D);
            pen.rect(3, 6, 10, 10, WOOD_D);
            pen.rect(5, 8, 6, 8, hex(0x0c0806));
            pen.hl(3, 5, 10, WOOD_L);
            pen.rect(12, 12, 4, 3, IRON);
            pen.px(12, 15, IRON_D);
            pen.px(15, 15, IRON_D);
        }
        Kind::Smelter => {
            pen.block(1, 6, 14, 9, BRICK, hex(0xb86a50), hex(0x6a3024));
            pen.rect(10, -4, 4, 10, STONE_D);
            pen.rect(5, 10, 5, 5, hex(0x1a0e0a));
            pen.hl(0, 5, 16, STONE_D);
        }
        Kind::LumenShaft => {
            pen.rect(2, 8, 12, 8, STONE_D);
            pen.rect(3, -3, 2, 12, IRON);
            pen.rect(11, -3, 2, 12, IRON);
            pen.hl(3, -4, 10, IRON_D);
            pen.rect(6, 2, 4, 4, IRON);
            for (x, hh) in [(4, 4), (7, 6), (10, 3)] {
                pen.rect(x, 12 - hh, 2, hh, LUMEN);
            }
        }
        Kind::Cellar => {
            pen.rect(0, 6, w, 10, hex(0x4a4036));
            pen.rect(2, 4, w - 4, 4, hex(0x5a4e40));
            pen.rect(9, 9, 6, 7, WOOD_D);
            pen.rect(10, 10, 4, 6, hex(0x0c0806));
            for x in [2, 6, 18, 20] {
                pen.rect(x, 12, 2, 2, hex(0xd8d0c0));
                pen.px(x, 11, hex(0xa09a8a));
            }
        }
        Kind::Chandlery => {
            pen.block(1, 7, w - 2, h - 8, hex(0xb09a70), hex(0xd0b888), hex(0x706040));
            pen.gable(0, w, 8, 7, ROOF, ROOF_D);
            pen.rect(2, 12, 4, 3, WOOD_D); // vat
            pen.rect(10, 11, 3, 5, WOOD_D);
            pen.px(11, 10, TALLOW);
        }
        Kind::Foundry => {
            pen.block(0, 8, w, h - 8, hex(0x6a4a40), hex(0x8a6458), hex(0x3a2824));
            pen.rect(2, -8, 4, 16, STONE_D);
            pen.rect(9, -4, 4, 12, STONE_D);
            pen.rect(16, 4, 6, 4, IRON_D);
            pen.rect(8, 15, 8, 9, hex(0x140a06));
            pen.hl(0, 7, w, IRON);
        }
        Kind::Storehouse => {
            pen.block(0, 7, w, h - 7, hex(0x7a5a3a), WOOD_L, WOOD_D);
            pen.gable(0, w, 8, 6, hex(0x6a4a30), WOOD_D);
            pen.rect(5, 10, 6, 6, WOOD_D);
            pen.hl(5, 13, 6, WOOD_L);
        }
        Kind::Lamplighter => {
            pen.block(1, 7, w - 2, h - 8, hex(0x8a6a50), WOOD_L, WOOD_D);
            pen.gable(0, w, 8, 7, hex(0x4a5260), hex(0x363c48));
            pen.rect(7, 11, 3, 5, WOOD_D);
            pen.rect(12, 5, 1, 5, IRON);
            pen.rect(11, 3, 3, 3, IRON_D);
            pen.px(12, 4, TALLOW);
        }
        Kind::Tavern => {
            pen.block(1, 7, w - 2, h - 8, hex(0x7a4a30), WOOD_L, WOOD_D);
            pen.gable(0, w, 8, 7, ROOF, ROOF_D);
            pen.rect(6, 11, 4, 5, WOOD_D);
            windows(pen, 2, 11, 1, 0);
            windows(pen, 12, 11, 1, 0);
            pen.rect(14, 5, 2, 3, BRASS); // sign
        }
        Kind::Chapel => {
            pen.block(2, 8, w - 4, h - 9, STONE, STONE_L, STONE_D);
            pen.gable(1, w - 2, 10, 7, hex(0x5a5a68), hex(0x40404c));
            pen.rect(7, -6, 2, 9, STONE_L); // cross
            pen.rect(5, -4, 6, 2, STONE_L);
            pen.rect(6, 16, 4, 8, WOOD_D);
            pen.rect(7, 12, 2, 3, WIN);
        }
        Kind::WatchPost => {
            pen.rect(1, 3, 1, 5, WOOD);
            pen.rect(6, 3, 1, 5, WOOD);
            pen.rect(0, 0, 8, 3, WOOD_L);
            pen.hl(0, -1, 8, WOOD_D);
            pen.rect(3, -4, 2, 3, IRON);
        }
        Kind::Searchlight => {
            pen.rect(2, 5, 4, 3, IRON_D);
            pen.rect(1, 0, 6, 5, IRON);
            pen.rect(2, 1, 4, 3, if on { LUMEN } else { LUMEN_D });
        }
        Kind::BellTower => {
            pen.block(2, 2, 12, 14, STONE, STONE_L, STONE_D);
            pen.gable(1, 14, 3, 4, hex(0x5a5a68), hex(0x40404c));
            pen.rect(5, 5, 6, 7, hex(0x0c0806));
            let sw = ((t * 1.3).sin() * 1.0) as i32;
            pen.rect(7 + sw, 6, 3, 4, BRASS);
        }
        Kind::RadioMast => {
            pen.rect(3, -14, 1, 22, IRON);
            pen.rect(1, -6, 5, 1, IRON);
            pen.rect(1, 6, 6, 2, IRON_D);
            pen.px(3, -15, if (t * 1.5).fract() < 0.3 { hex(0xff4030) } else { IRON_D });
        }
        Kind::NamesWall => {
            pen.block(0, 2, w, 6, STONE, STONE_L, STONE_D);
            for x in (2..w - 1).step_by(3) {
                pen.px(x, 4, BRASS);
            }
        }
        Kind::CageLift => {
            pen.rect(2, -8, 3, 24, IRON);
            pen.rect(19, -8, 3, 24, IRON);
            pen.hl(2, -9, 20, IRON_D);
            pen.rect(8, 6, 8, 10, IRON_D);
            pen.rect(9, 7, 6, 8, hex(0x1a1a22));
            pen.vl(12, -9, 15, IRON);
            pen.rect(0, 20, w, 4, STONE_D);
        }
    }
}

/// A landmark standing in its cleared pad. `(0,0)` is its tile's top-left.
pub fn landmark(pen: &mut Pen, kind: LandmarkKind, t: f32) {
    let rub = hex(0x7a6a5a);
    let rub_d = hex(0x4a4036);
    match kind {
        LandmarkKind::CompanyOffice => {
            pen.block(-6, -2, 20, 10, hex(0x5a4a3a), hex(0x7a6650), rub_d);
            pen.rect(-6, -4, 8, 3, rub_d);
            pen.rect(-3, 2, 5, 3, WIN);
            pen.rect(5, 3, 3, 5, WOOD_D);
            pen.hl(-6, -1, 20, hex(0x30241a));
        }
        LandmarkKind::PellowHouse => {
            pen.block(-5, -1, 17, 9, hex(0x6a5848), hex(0x8a7660), rub_d);
            pen.gable(-6, 19, 0, 5, hex(0x3a2a24), hex(0x2a1e1a));
            pen.rect(2, 3, 3, 5, hex(0x3a6ab0)); // the blue door
            pen.rect(-3, 7, 2, 1, hex(0x4a2a1a)); // boots
        }
        LandmarkKind::ChapelRuin => {
            pen.rect(-6, 0, 3, 8, rub);
            pen.rect(10, 1, 3, 7, rub);
            pen.rect(-6, 6, 19, 2, rub_d);
            for x in [-2, 2, 6] {
                pen.rect(x, 3, 3, 2, WOOD_D);
            }
            pen.rect(3, -3, 2, 4, STONE_L);
        }
        LandmarkKind::OldMast => {
            pen.rect(3, -10, 1, 18, IRON);
            pen.rect(0, -10, 6, 1, IRON_D);
            pen.rect(5, -12, 1, 4, IRON); // snapped, bent
            pen.rect(0, 6, 8, 2, rub_d);
        }
        LandmarkKind::CageHead => {
            pen.rect(-3, -12, 2, 20, IRON);
            pen.rect(9, -12, 2, 20, IRON);
            pen.hl(-3, -13, 14, IRON_D);
            let a = t * 0.5;
            for k in 0..4 {
                let ang = a + k as f32 * 1.571;
                pen.px(4 + (ang.cos() * 4.0) as i32, -8 + (ang.sin() * 4.0) as i32, IRON);
            }
            pen.rect(1, 3, 6, 5, rub_d);
        }
        LandmarkKind::RailTunnel => {
            pen.rect(-7, -2, 22, 10, rub_d);
            pen.rect(-2, 1, 12, 7, hex(0x050403));
            pen.hl(-3, 0, 14, STONE);
            pen.hl(-1, 7, 10, IRON);
        }
        LandmarkKind::SchoolBell => {
            pen.block(-5, 0, 18, 8, hex(0x7a6a54), hex(0x9a8870), rub_d);
            pen.rect(1, -8, 2, 8, WOOD);
            pen.rect(5, -8, 2, 8, WOOD);
            pen.hl(1, -9, 6, WOOD_D);
            let sw = ((t * 0.9).sin() * 1.0) as i32;
            pen.rect(3 + sw, -7, 2, 3, BRASS);
        }
        LandmarkKind::Gallows => {
            pen.rect(-2, -14, 2, 22, IRON);
            pen.rect(8, -14, 2, 22, IRON);
            pen.hl(-2, -15, 12, IRON_D);
            pen.vl(3, -14, 10, IRON_D);
            pen.rect(1, 4, 6, 4, rub_d);
        }
        LandmarkKind::Shrine => {
            pen.rect(0, 3, 8, 5, rub);
            for x in [1, 3, 5] {
                pen.rect(x, 1, 2, 2, hex(0x9a9a9a));
                pen.px(x, 0, TALLOW);
            }
        }
        LandmarkKind::Cemetery => {
            for (x, y) in [(-6, 1), (-2, 3), (2, 0), (6, 4), (-4, 6), (1, 6), (8, 1)] {
                pen.rect(x, y, 2, 4, rub);
                pen.hl(x - 1, y + 1, 4, rub);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Walker,
    Crawler,
    Shrieker,
    Hulk,
}

/// A Hush body (the eyes are drawn after the light pass).
pub fn hush_body(pen: &mut Pen, s: Shape, t: f32, seed: f32, hit: bool) {
    let sway = ((t * 2.0 + seed).sin() * 1.0) as i32;
    let body = if hit { hex(0xf0e0ff) } else { hex(0x2c1c4a) };
    let edge = if hit { hex(0xd0b0ff) } else { hex(0x5a3a90) };
    match s {
        Shape::Walker => {
            pen.rect(0 + sway, 0, 5, 7, body);
            pen.rect(1 + sway, -2, 3, 2, body);
            pen.vl(0 + sway, 0, 7, edge);
            pen.rect(0, 7, 2, 2, body);
            pen.rect(3, 7, 2, 2, body);
        }
        Shape::Crawler => {
            let s2 = ((t * 9.0 + seed).sin() * 1.0) as i32;
            pen.rect(0, 2, 9, 3, body);
            pen.hl(0, 2, 9, edge);
            pen.px(0, 5 + s2.abs(), body);
            pen.px(3, 5, body);
            pen.px(6, 5 + s2.abs(), body);
            pen.px(8, 5, body);
        }
        Shape::Shrieker => {
            pen.rect(1 + sway, -6, 4, 12, body);
            pen.vl(1 + sway, -6, 12, edge);
            pen.rect(2 + sway, -1, 2, 3, hex(0x0a0610));
            pen.rect(0, 6, 6, 2, body);
        }
        Shape::Hulk => {
            pen.rect(0 + sway, -4, 12, 12, body);
            pen.hl(0 + sway, -4, 12, edge);
            pen.vl(0 + sway, -4, 12, edge);
            pen.rect(-2 + sway, 0, 3, 8, body);
            pen.rect(11 + sway, 0, 3, 8, body);
            pen.rect(1, 8, 4, 3, body);
            pen.rect(7, 8, 4, 3, body);
        }
    }
}

/// Where the eyes sit relative to the body origin, and how many.
pub fn hush_eyes(s: Shape, t: f32, seed: f32) -> Vec<(i32, i32)> {
    let sway = ((t * 2.0 + seed).sin() * 1.0) as i32;
    match s {
        Shape::Walker => vec![(1 + sway, -1), (3 + sway, -1)],
        Shape::Crawler => vec![(1, 3), (3, 3), (5, 3), (7, 3)],
        Shape::Shrieker => vec![(2 + sway, -4), (4 + sway, -4)],
        Shape::Hulk => vec![(2 + sway, -2), (5 + sway, -3), (8 + sway, -2)],
    }
}

pub fn pawn(pen: &mut Pen, col: Color, step: bool) {
    pen.rect(0, 0, 2, 2, hex(0xe0c8a0));
    pen.rect(0, 2, 2, 2, col);
    pen.px(if step { 0 } else { 1 }, 4, shade(col, 0.6));
}

/// Pale tallow for items; used by the HUD icons.
pub fn res_color(r: Res) -> Color {
    let c = r.color();
    [(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 255]
}

pub fn kind_tint(kind: Kind) -> Color {
    match kind {
        Kind::Lamp | Kind::Tavern | Kind::Hearth => hex(0xffc060),
        Kind::Lantern | Kind::Beacon | Kind::LumenShaft | Kind::Searchlight => LUMEN,
        Kind::Cabin | Kind::Tenement | Kind::Woodcutter | Kind::Storehouse => WOOD_L,
        Kind::Quarry | Kind::Chapel | Kind::BellTower | Kind::NamesWall => STONE_L,
        _ => mix(IRON, BRASS, 0.3),
    }
}
