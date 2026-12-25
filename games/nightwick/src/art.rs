//! Everything is drawn here with rectangles and a little arithmetic: bricks,
//! lamps, the lamplighter, the Hush. No image files.

use dust_engine::pixel::{hex, BlendMode, Color, PixelCanvas};

use crate::palette::*;

pub fn hash(a: i32, b: i32, seed: u32) -> u32 {
    let mut h = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA6B) ^ seed.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    h
}

pub fn hf(a: i32, b: i32, seed: u32) -> f32 {
    (hash(a, b, seed) & 0xFFFF) as f32 / 65535.0
}

/// A district's look.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub sky_top: Color,
    pub sky_bot: Color,
    /// Multiplied onto everything the lamps do not reach.
    pub ambient: [f32; 3],
    pub brick: [Color; 3],
    pub edge: Color,
    pub far: [Color; 3],
    pub accent: Color,
    pub fog: Color,
    pub moon: bool,
    /// The five-step ramp the unlit world is drawn in: black, shadow, dim, mid, bright.
    pub cool: [Color; 5],
}

pub fn style(sky: &str) -> Style {
    match sky {
        "steps" => Style {
            sky_top: hex(0x0C1236),
            sky_bot: hex(0x3B3A6E),
            ambient: [0.22, 0.24, 0.42],
            brick: [hex(0x6B4A52), hex(0x5C3F4A), hex(0x7A5560)],
            edge: hex(0xA27A78),
            far: [hex(0x1A1E4A), hex(0x141840), hex(0x0E1235)],
            accent: hex(0xD9A06B),
            fog: hex(0x4A4C86),
            moon: true,
            cool: [hex(0x000000), hex(0x0A0F2C), hex(0x1C2A6C), hex(0x4260C8), hex(0xCBD8FF)],
        },
        "gas" => Style {
            sky_top: hex(0x08201F),
            sky_bot: hex(0x2E5A4C),
            ambient: [0.18, 0.30, 0.30],
            brick: [hex(0x4B5A52), hex(0x3F4D48), hex(0x566A60)],
            edge: hex(0x8DA89A),
            far: [hex(0x123A33), hex(0x0E2E29), hex(0x0A2420)],
            accent: hex(0xB8D96B),
            fog: hex(0x3E7A66),
            moon: false,
            cool: [hex(0x000000), hex(0x04161A), hex(0x0E3E3E), hex(0x2C9486), hex(0xB8FFE8)],
        },
        "canal" => Style {
            sky_top: hex(0x061A36),
            sky_bot: hex(0x1F5C86),
            ambient: [0.16, 0.26, 0.44],
            brick: [hex(0x3F5870), hex(0x344B62), hex(0x4B6784)],
            edge: hex(0x7FA9C8),
            far: [hex(0x14385C), hex(0x0F2D4C), hex(0x0A2240)],
            accent: hex(0x7FE0E0),
            fog: hex(0x2C6C9A),
            moon: true,
            cool: [hex(0x000000), hex(0x041428), hex(0x0C3668), hex(0x2C84D8), hex(0xC0F0FF)],
        },
        "clock" => Style {
            sky_top: hex(0x180F30),
            sky_bot: hex(0x5B3A66),
            ambient: [0.30, 0.22, 0.38],
            brick: [hex(0x6A5238), hex(0x5A4430), hex(0x7C6244)],
            edge: hex(0xD9B070),
            far: [hex(0x2A1C48), hex(0x211538), hex(0x180F2C)],
            accent: hex(0xE8C070),
            fog: hex(0x6A4A84),
            moon: false,
            cool: [hex(0x000000), hex(0x0E0A26), hex(0x2A1C68), hex(0x6A50D0), hex(0xDCD0FF)],
        },
        "glass" => Style {
            sky_top: hex(0x0A1A28),
            sky_bot: hex(0x2C5F5A),
            ambient: [0.20, 0.30, 0.34],
            brick: [hex(0x3E5F58), hex(0x34524C), hex(0x4A6F66)],
            edge: hex(0x8CC8B8),
            far: [hex(0x163C3C), hex(0x113030), hex(0x0C2626)],
            accent: hex(0xA8F0D0),
            fog: hex(0x3F8C80),
            moon: true,
            cool: [hex(0x000000), hex(0x04160E), hex(0x0E4030), hex(0x30B080), hex(0xC8FFE0)],
        },
        "hill" => Style {
            sky_top: hex(0x0B0B2C),
            sky_bot: hex(0x5A3F8C),
            ambient: [0.30, 0.26, 0.46],
            brick: [hex(0x6A6488), hex(0x5C5679), hex(0x7A74A0)],
            edge: hex(0xC8C0F0),
            far: [hex(0x2A2458), hex(0x201B48), hex(0x171338)],
            accent: hex(0xFFD8A0),
            fog: hex(0x6A58A8),
            moon: true,
            cool: [hex(0x000000), hex(0x120C2C), hex(0x38286C), hex(0x8468D8), hex(0xF0E4FF)],
        },
        _ => Style {
            sky_top: hex(0x070B2C),
            sky_bot: hex(0x2A3470),
            ambient: [0.19, 0.22, 0.40],
            brick: [hex(0x5E4A52), hex(0x4E3D48), hex(0x6B5560)],
            edge: hex(0x9A7F86),
            far: [hex(0x161C4C), hex(0x10153E), hex(0x0B0F32)],
            accent: hex(0xFFB84A),
            fog: hex(0x3A4290),
            moon: true,
            cool: [hex(0x000000), hex(0x060C26), hex(0x14307A), hex(0x3A74D8), hex(0xC4E2FF)],
        },
    }
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    lerp_c(a, b, t)
}

// ---------------------------------------------------------------- Tiles

pub fn brick_tile(c: &mut PixelCanvas, x: i32, y: i32, tx: i32, ty: i32, st: &Style, top_open: bool, left_open: bool, right_open: bool, bottom_open: bool, grip: bool) {
    let base = scale_c(st.brick[(hash(tx, ty, 7) % 3) as usize], 0.8);
    c.fill_rect(x, y, 8, 8, base);
    // Mortar: two courses per tile, joints staggered.
    let dark = scale_c(base, 0.82);
    c.hline(x, x + 7, y + 3, dark);
    c.hline(x, x + 7, y + 7, dark);
    let off = if (ty & 1) == 0 { 0 } else { 4 };
    c.vline(x + off, y, y + 3, dark);
    c.vline(x + (off + 4) % 8, y + 4, y + 7, dark);
    // Speckle.
    if top_open {
        c.hline(x, x + 7, y, st.edge);
        c.hline(x, x + 7, y + 1, mix(st.edge, base, 0.55));
        let h = hash(tx, ty, 3);
        if h % 6 == 0 {
            c.hline(x + 1 + (h >> 8) as i32 % 4, x + 3 + (h >> 8) as i32 % 4, y - 1, mix(st.edge, base, 0.6));
        }
    }
    if left_open {
        c.vline(x, y, y + 7, mix(st.edge, base, 0.5));
    }
    if right_open {
        c.vline(x + 7, y, y + 7, scale_c(base, 0.6));
    }
    if bottom_open {
        c.hline(x, x + 7, y + 7, scale_c(base, 0.5));
    }
    if grip {
        // Pale pegs: the wall-jump brick.
        let peg = mix(st.edge, PALE, 0.4);
        c.set(x + 2, y + 2, peg);
        c.set(x + 5, y + 5, peg);
        c.set(x + 2, y + 6, mix(peg, base, 0.4));
        c.set(x + 5, y + 1, mix(peg, base, 0.4));
    }
}

pub fn back_tile(c: &mut PixelCanvas, x: i32, y: i32, tx: i32, ty: i32, st: &Style, above_back: bool, below_back: bool, window_lit: bool) {
    let base = scale_c(st.brick[(hash(tx, ty, 9) % 3) as usize], 0.62);
    c.fill_rect(x, y, 8, 8, base);
    let dark = scale_c(base, 0.8);
    c.hline(x, x + 7, y + 3, dark);
    c.hline(x, x + 7, y + 7, dark);
    if !above_back {
        c.hline(x, x + 7, y, scale_c(st.edge, 0.55));
        c.hline(x, x + 7, y + 1, scale_c(st.edge, 0.4));
    }
    // Windows: 4 wide by 6 tall, on a 4 x 4 tile lattice.
    if above_back && below_back && tx % 4 == 1 && ty % 4 == 2 {
        let frame = scale_c(st.edge, 0.5);
        c.fill_rect(x + 1, y - 3, 6, 11, frame);
        let glass = if window_lit { AMBER } else { scale_c(st.far[2], 0.8) };
        c.fill_rect(x + 2, y - 2, 4, 9, glass);
        if window_lit {
            c.fill_rect(x + 2, y + 4, 4, 3, mix(AMBER, EMBER, 0.4));
        } else {
            c.hline(x + 2, x + 5, y - 2, mix(glass, st.fog, 0.4));
        }
        c.vline(x + 4, y - 2, y + 6, frame);
        c.hline(x + 2, x + 5, y + 2, frame);
    }
    let _ = (c, BlendMode::Replace);
}

pub fn plank_tile(c: &mut PixelCanvas, x: i32, y: i32, tx: i32, st: &Style, supports: bool) {
    let wood = mix(hex(0x6A4A30), st.brick[0], 0.25);
    c.fill_rect(x, y, 8, 3, wood);
    c.hline(x, x + 7, y, mix(wood, st.edge, 0.55));
    c.hline(x, x + 7, y + 2, scale_c(wood, 0.6));
    c.set(x + 1 + (tx & 1) * 4, y + 1, scale_c(wood, 0.5));
    if supports && tx % 3 == 0 {
        c.vline(x + 3, y + 3, y + 5, scale_c(wood, 0.55));
        c.set(x + 2, y + 5, scale_c(wood, 0.55));
        c.set(x + 4, y + 5, scale_c(wood, 0.55));
    }
}

pub fn awning_tile(c: &mut PixelCanvas, x: i32, y: i32, tx: i32, t: f32, squash: f32) {
    let stripe = if tx & 1 == 0 { hex(0xC8483C) } else { hex(0xEBDCC0) };
    let dip = (squash * 2.0) as i32;
    c.fill_rect(x, y + dip, 8, 3, stripe);
    c.hline(x, x + 7, y + dip, mix(stripe, WHITE, 0.35));
    c.hline(x, x + 7, y + 2 + dip, scale_c(stripe, 0.62));
    // Scalloped hem.
    c.set(x + 1, y + 3 + dip, scale_c(stripe, 0.7));
    c.set(x + 3, y + 3 + dip, scale_c(stripe, 0.7));
    c.set(x + 5, y + 3 + dip, scale_c(stripe, 0.7));
    c.set(x + 7, y + 3 + dip, scale_c(stripe, 0.7));
    let _ = t;
}

const WHITE: Color = [255, 255, 255, 255];

pub fn ladder_tile(c: &mut PixelCanvas, x: i32, y: i32, st: &Style) {
    let wood = mix(hex(0x7A5A3A), st.edge, 0.2);
    c.vline(x + 1, y, y + 7, wood);
    c.vline(x + 6, y, y + 7, wood);
    c.vline(x + 1, y, y + 7, scale_c(wood, 0.9));
    c.hline(x + 1, x + 6, y + 1, scale_c(wood, 1.15));
    c.hline(x + 1, x + 6, y + 5, scale_c(wood, 1.15));
}

pub fn vent_tile(c: &mut PixelCanvas, x: i32, y: i32, st: &Style, on: bool, t: f32) {
    c.fill_rect(x, y + 4, 8, 4, scale_c(st.brick[1], 0.6));
    for k in 0..3 {
        c.hline(x + 1, x + 6, y + 4 + k, if on { mix(AMBER, EMBER, 0.5) } else { scale_c(st.brick[1], 0.3) });
        if k == 1 {
            c.hline(x + 1, x + 6, y + 4 + k, scale_c(st.brick[1], 0.25));
        }
    }
    c.hline(x, x + 7, y + 3, st.edge);
    if on {
        c.blend = BlendMode::Alpha;
        for k in 0..5 {
            let ph = (t * 1.4 + k as f32 * 0.37 + x as f32 * 0.07).fract();
            let (px, py) = (x as f32 + 3.0 + (ph * 9.0 + k as f32).sin() * 2.0, y as f32 + 3.0 - ph * 54.0);
            let a = ((1.0 - ph) * 70.0) as u8;
            c.fill_rect(px as i32, py as i32, 3, 3, [210, 230, 235, a]);
        }
        c.blend = BlendMode::Replace;
    }
}

pub fn water_tile(c: &mut PixelCanvas, x: i32, y: i32, tx: i32, top: bool, t: f32, st: &Style) {
    c.blend = BlendMode::Alpha;
    let col = if top { [60, 120, 170, 200] } else { [30, 70, 120, 215] };
    c.fill_rect(x, y, 8, 8, col);
    c.blend = BlendMode::Replace;
    if top {
        let w = ((t * 2.0 + tx as f32 * 0.9).sin() * 1.2) as i32;
        c.hline(x, x + 7, y + 1 + w.max(0), mix(st.accent, WHITE, 0.3));
        c.hline(x, x + 3, y + 3, mix(WATER, st.accent, 0.4));
    } else if hash(tx, (t * 2.0) as i32, 5) % 9 == 0 {
        c.set(x + 3, y + 3, mix(WATER, WHITE, 0.4));
    }
}

pub fn ooze_tile(c: &mut PixelCanvas, x: i32, y: i32, tx: i32, top: bool, t: f32) {
    c.fill_rect(x, y, 8, 8, HUSH_DK);
    if top {
        let w = (t * 3.0 + tx as f32).sin();
        c.hline(x, x + 7, y + 1, mix(HUSH_DK, HUSH, 0.5));
        c.set(x + 2 + (w * 2.0) as i32, y, HUSH);
        c.set(x + 5, y - 1 + (w > 0.3) as i32, mix(HUSH, WHITE, 0.4));
    }
    c.set(x + (tx * 3 % 8).abs(), y + 4, mix(HUSH_DK, HUSH, 0.4));
}

pub fn door_tile(c: &mut PixelCanvas, x: i32, y: i32, st: &Style, top: bool, bottom: bool, id: u8) {
    let wood = hex(0x4A3424);
    c.fill_rect(x, y, 8, 8, wood);
    c.vline(x + 2, y, y + 7, scale_c(wood, 0.7));
    c.vline(x + 5, y, y + 7, scale_c(wood, 0.7));
    if top {
        c.hline(x, x + 7, y, st.edge);
    }
    c.hline(x, x + 7, y + 2, hex(0x8A8A98));
    c.hline(x, x + 7, y + 5, hex(0x8A8A98));
    let col = match id {
        1 => hex(0xE06A5A),
        2 => hex(0x6AE0A0),
        _ => hex(0x6AA8E0),
    };
    if bottom {
        c.fill_rect(x + 3, y + 5, 2, 2, col);
    }
}

pub fn gate_tile(c: &mut PixelCanvas, x: i32, y: i32, ty: i32, st: &Style, t: f32, charge: f32) {
    let iron = hex(0x20243A);
    c.fill_rect(x, y, 8, 8, iron);
    for k in 0..3 {
        c.vline(x + k * 3 + 1, y, y + 7, hex(0x55597A));
    }
    c.hline(x, x + 7, y + 3, hex(0x55597A));
    // A seam of dawn showing through as the quota nears.
    let glow = mix(hex(0x30344A), AMBER, charge);
    c.vline(x + 4, y, y + 7, glow);
    let _ = (st, t, ty);
}

pub fn lever(c: &mut PixelCanvas, x: i32, y: i32, on: bool, col: Color) {
    c.fill_rect(x + 1, y + 6, 6, 2, hex(0x30344A));
    c.vline(x + 4, y + 2, y + 6, hex(0x9096B0));
    let (kx, ky) = if on { (x + 6, y + 2) } else { (x + 2, y + 2) };
    c.line(x + 4, y + 6, kx, ky, hex(0xB8BED8));
    c.fill_rect(kx - 1, ky - 1, 3, 3, col);
}

// ---------------------------------------------------------------- Lamps

/// A street lamp from its base cell: iron post, crossbar, glass lantern.
pub fn lamp(c: &mut PixelCanvas, bx: i32, by: i32, hang: bool, lit: f32, flick: f32, st: &Style) {
    let iron = hex(0x161A30);
    let hi = hex(0x3A4066);
    if hang {
        // Chain from above and a small lantern.
        c.vline(bx + 4, by - 6, by + 1, iron);
        c.fill_rect(bx + 1, by + 1, 6, 7, iron);
        let glass = lerp_c(hex(0x1C2448), AMBER, lit);
        c.fill_rect(bx + 2, by + 2, 4, 5, glass);
        c.hline(bx + 1, bx + 6, by, hi);
        if lit > 0.3 {
            c.fill_rect(bx + 3, by + 3, 2, 3, AMBER_HI);
        }
        return;
    }
    // Plinth, shaft, lantern at 21 px above the ground line.
    c.fill_rect(bx + 2, by + 5, 4, 3, iron);
    c.hline(bx + 2, bx + 5, by + 5, hi);
    c.fill_rect(bx + 3, by - 12, 2, 17, iron);
    c.vline(bx + 3, by - 12, by + 4, hi);
    c.hline(bx + 1, bx + 6, by - 12, iron);
    let ly = by - 21;
    c.fill_rect(bx + 1, ly + 1, 6, 8, iron);
    c.hline(bx, bx + 7, ly, iron);
    c.hline(bx + 1, bx + 6, ly - 1, hi);
    c.set(bx + 4, ly - 2, iron);
    let glass = lerp_c(hex(0x1C2448), AMBER, lit);
    c.fill_rect(bx + 2, ly + 2, 4, 6, glass);
    if lit > 0.3 {
        let fl = (flick * 9.0).sin() * 0.5 + (flick * 23.0).sin() * 0.3;
        c.fill_rect(bx + 3, ly + 3, 2, 4, AMBER_HI);
        c.set(bx + 3 + (fl > 0.2) as i32, ly + 2, hex(0xFFF4D0));
    } else {
        c.set(bx + 3, ly + 3, mix(hex(0x1C2448), MOTH, 0.25));
    }
    let _ = st;
}

// ---------------------------------------------------------------- Lamplighter

pub struct Pose {
    pub face: f32,
    pub on_ground: bool,
    pub vx: f32,
    pub vy: f32,
    pub climbing: bool,
    pub gliding: bool,
    pub wall: f32,
    pub lighting: Option<f32>,
    pub hurt: bool,
    pub anim: f32,
    pub flame: f32,
    /// Where the pole should point when reaching, relative to the feet.
    pub reach: Option<(f32, f32)>,
    pub spark_flash: f32,
}

/// Draws the lamplighter with feet at (x, y). Returns the pole-tip position for the flame glow.
pub fn lamplighter(c: &mut PixelCanvas, x: i32, y: i32, p: &Pose) -> (i32, i32) {
    let coat = hex(0x4C86F0);
    let coat_hi = hex(0xA8CCFF);
    let coat_dk = hex(0x2A4A9A);
    let scarf = hex(0xFFB347);
    let skin = hex(0xEDBE98);
    let hat = hex(0x0A0E2A);
    let boot = hex(0x0A0E2A);
    let f = p.face as i32;
    let moving = p.vx.abs() > 8.0;
    let bob = if p.on_ground && !moving { ((p.anim * 2.4).sin() * 0.6).round() as i32 } else { 0 };
    let run = (p.anim * 11.0) as i32 & 3;
    let mut y0 = y - 12 + bob;
    let hurt_flash = p.hurt && ((p.anim * 30.0) as i32 & 1) == 0;
    let (coat, coat_hi, skin) = if hurt_flash { (WHITE, WHITE, WHITE) } else { (coat, coat_hi, skin) };
    if p.climbing {
        // Back view, arms alternate.
        let a = ((p.anim * 8.0) as i32 & 1) as i32;
        c.fill_rect(x - 3, y0 + 4, 6, 6, coat);
        c.fill_rect(x - 2, y0 + 1, 4, 4, hat);
        c.fill_rect(x - 1, y0 + 4, 2, 1, scarf);
        c.fill_rect(x - 3, y0 + 3 + a * 2, 1, 2, skin);
        c.fill_rect(x + 2, y0 + 5 - a * 2, 1, 2, skin);
        c.fill_rect(x - 2, y0 + 10, 2, 2, boot);
        c.fill_rect(x, y0 + 10 - a, 2, 2, boot);
        c.vline(x + 3, y0 - 5, y0 + 4, hex(0x8A6A48));
        return (x + 3, y0 - 6);
    }
    // Legs.
    if !p.on_ground {
        let tuck = if p.vy < 0.0 { 1 } else { 0 };
        c.fill_rect(x - 2, y - 3 - tuck, 2, 3, boot);
        c.fill_rect(x + 0 + f * tuck, y - 3, 2, 3, boot);
        if p.wall != 0.0 {
            y0 += 0;
        }
    } else if moving {
        let (l0, l1) = match run {
            0 => (0, 0),
            1 => (-1, 1),
            2 => (0, 0),
            _ => (1, -1),
        };
        c.fill_rect(x - 2 + l0, y - 3, 2, 3, boot);
        c.fill_rect(x + l1, y - 3, 2, 3, boot);
        if run == 0 || run == 2 {
            c.set(x - 2, y - 4, coat_dk);
            c.set(x + 1, y - 4, coat_dk);
        }
    } else {
        c.fill_rect(x - 2, y - 3, 2, 3, boot);
        c.fill_rect(x, y - 3, 2, 3, boot);
    }
    // Scarf tails stream behind.
    let wind = if moving { 3 } else { 1 } + (p.vy.abs() > 80.0) as i32 * 2;
    let sw = (p.anim * 9.0).sin();
    for k in 0..wind {
        c.set(x - f * (3 + k), y0 + 4 + ((sw * (k as f32 * 0.8)) as i32), scarf);
    }
    // Coat.
    c.fill_rect(x - 3, y0 + 4, 6, 5, coat);
    c.fill_rect(x - 3, y0 + 9, 6, 1, coat_dk);
    c.vline(x - f * 3 + if f > 0 { 0 } else { 5 }, y0 + 4, y0 + 8, coat_dk);
    c.vline(x + f * 2 - if f > 0 { 0 } else { 0 }, y0 + 4, y0 + 7, coat_hi);
    c.hline(x - 3, x + 2, y0 + 4, scarf);
    // Head and cap.
    c.fill_rect(x - 2, y0 + 1, 4, 3, skin);
    c.set(x + f, y0 + 2, hat);
    c.fill_rect(x - 2, y0 - 1, 5, 2, hat);
    c.hline(x - 2 + (f > 0) as i32 * 0, x + 2, y0 + 1, hat);
    c.set(x + f * 2, y0 + 1, hat);
    c.set(x - f, y0 - 1, hex(0xC8A040));
    // Arms and pole.
    let hand = (x + f * 3, y0 + 6);
    let mut tip = (x + f * 8, y0 - 6);
    if let Some(t) = p.lighting {
        // Reach toward the lamp; tip follows the target.
        let (rx, ry) = p.reach.unwrap_or((f as f32 * 8.0, -18.0));
        let k = 1.0 - (t / 0.34).clamp(0.0, 1.0);
        tip = ((x as f32 + rx * (0.4 + 0.6 * k)) as i32, (y as f32 + ry * (0.5 + 0.5 * k)) as i32);
    } else if !p.on_ground && p.vy < 0.0 {
        tip = (x + f * 7, y0 - 8);
    } else if moving && (run == 1 || run == 3) {
        tip = (x + f * 8, y0 - 5);
    }
    c.fill_rect(hand.0 - 1, hand.1, 2, 2, skin);
    c.line(hand.0, hand.1, tip.0, tip.1, hex(0x8A6A48));
    // Flame cup at the tip.
    c.fill_rect(tip.0 - 1, tip.1 - 1, 3, 2, hex(0x30344A));
    let flame = p.flame.clamp(0.0, 100.0) / 100.0;
    let fh = 1 + (flame * 3.0) as i32;
    let fl = ((p.anim * 17.0).sin() * 0.5 + 0.5) * 1.0;
    c.fill_rect(tip.0, tip.1 - 1 - fh, 1, fh, AMBER_HI);
    c.set(tip.0, tip.1 - 2 - fh + (fl > 0.5) as i32, hex(0xFFF8E0));
    c.set(tip.0 - 1, tip.1 - 1 - fh / 2 - 1 + 1, AMBER);
    c.set(tip.0 + 1, tip.1 - 1 - fh / 2 - 1 + 1, AMBER);
    if flame < 0.2 {
        c.set(tip.0, tip.1 - 2, EMBER);
    }
    (tip.0, tip.1 - 1 - fh / 2)
}

/// Taper the moth, centred at (x, y); `flap` in seconds.
pub fn taper(c: &mut PixelCanvas, x: i32, y: i32, flap: f32, big: bool) {
    c.blend = BlendMode::Additive;
    let w = (flap * 26.0).sin();
    let span = if big { 7 } else { 3 };
    let up = (w * 2.0) as i32;
    let col = [150, 215, 240, 255];
    for k in 1..=span {
        let h = ((k as f32 / span as f32) * 3.0) as i32;
        c.set(x - k, y - up * k / span - h / 2, col);
        c.set(x + k, y - up * k / span - h / 2, col);
        if big && k > 2 && k < span {
            c.set(x - k, y - up * k / span - h / 2 + 1, [90, 150, 200, 255]);
            c.set(x + k, y - up * k / span - h / 2 + 1, [90, 150, 200, 255]);
        }
    }
    c.set(x, y, [235, 250, 255, 255]);
    c.set(x, y + 1, [150, 200, 230, 255]);
    c.blend = BlendMode::Replace;
}

// ---------------------------------------------------------------- Hush

pub fn creeper(c: &mut PixelCanvas, x: i32, y: i32, t: f32, face: f32, dis: f32, scared: bool) {
    let k = (1.0 - dis / 1.2).clamp(0.0, 1.0);
    let w = 5 + (k * 2.0) as i32;
    let sway = ((t * 4.0).sin() * 1.0) as i32;
    let body = hex(0x120A26);
    let rim = mix(HUSH_DK, HUSH, 0.5);
    let h = (9.0 * k + 2.0) as i32;
    c.blend = BlendMode::Alpha;
    // Ragged mass with tendrils underneath.
    for i in -w..=w {
        let top = h - ((i.abs() as f32 / w as f32).powi(2) * h as f32 * 0.8) as i32 - (hash(i, (t * 6.0) as i32, 3) % 2) as i32;
        c.vline(x + i + sway * (top > 4) as i32, y - top, y, [18, 10, 38, 235]);
    }
    c.set(x - w, y - 1, [60, 40, 110, 230]);
    c.blend = BlendMode::Replace;
    c.hline(x - w + 1, x + w - 1, y, body);
    for tdx in [-w + 1, 0, w - 1] {
        c.set(x + tdx, y + 1 - ((t * 5.0 + tdx as f32).sin() > 0.5) as i32, rim);
    }
    // Eyes follow the way it faces.
    let ey = y - h / 2 - 1;
    let ex = x + (face as i32);
    let eye = if scared { hex(0xB8A8FF) } else { hex(0xF4EEFF) };
    c.set(ex - 2, ey, eye);
    c.set(ex + 1, ey, eye);
    if !scared {
        c.set(ex - 2, ey - 1, rim);
        c.set(ex + 1, ey - 1, rim);
    }
}

pub fn wisp(c: &mut PixelCanvas, x: i32, y: i32, t: f32, dis: f32) {
    let k = (1.0 - dis).clamp(0.0, 1.0);
    c.blend = BlendMode::Alpha;
    let r = (3.0 * k + 1.0) as i32;
    c.fill_circle(x, y, r + 1, [90, 60, 170, 120]);
    c.fill_circle(x, y, r, [30, 14, 70, 235]);
    c.blend = BlendMode::Replace;
    let wob = ((t * 7.0).sin() * 1.0) as i32;
    c.set(x - 1, y - 1 + wob.min(0), hex(0xF4EEFF));
    c.set(x + 1, y - 1 + wob.min(0), hex(0xF4EEFF));
    for k2 in 1..=3 {
        c.set(x + ((t * 5.0 + k2 as f32).sin() * 1.5) as i32, y + r + k2, mix(HUSH_DK, HUSH, 0.4));
    }
}

pub fn hollow(c: &mut PixelCanvas, x: i32, y: i32, t: f32, stun: bool, flash: f32) {
    c.blend = BlendMode::Alpha;
    for ring in 0..4 {
        let r = 22 - ring * 4 + ((t * 2.0 + ring as f32).sin() * 2.0) as i32;
        let a = 120 + ring as u8 * 28;
        c.fill_circle(x, y, r, [14 + ring as u8 * 4, 8, 34 + ring as u8 * 6, a]);
    }
    c.blend = BlendMode::Replace;
    // Mantle of tendrils.
    for k in 0..9 {
        let a = k as f32 / 9.0 * std::f32::consts::TAU + (t * 0.4).sin() * 0.5;
        let len = 20.0 + ((t * 1.7 + k as f32 * 2.0).sin() * 5.0);
        let (ex, ey) = (x as f32 + a.cos() * len, y as f32 + a.sin() * len * 0.9 + 5.0);
        c.line(x, y, ex as i32, ey as i32, [40, 24, 84, 255]);
        c.set(ex as i32, ey as i32, mix(HUSH_DK, HUSH, 0.6));
    }
    c.fill_circle(x, y, 13, hex(0x0C0618));
    // Eyes.
    let blink = if stun { 0.0 } else { 1.0 };
    for (ox, oy) in [(-6, -3), (5, -4), (-1, 3), (8, 2), (-9, 4)] {
        let eye = if flash > 0.0 { WHITE } else { mix(HUSH, WHITE, 0.6) };
        c.fill_rect(x + ox, y + oy, 2, if blink > 0.5 { 2 } else { 1 }, eye);
    }
    c.fill_rect(x - 4, y + 7, 9, 1, mix(HUSH_DK, HUSH, 0.5));
}

// ---------------------------------------------------------------- People and props

/// A person from the street, feet at (x, y), looking toward `face`.
pub fn person(c: &mut PixelCanvas, x: i32, y: i32, look: &str, face: f32, t: f32) {
    let f = face as i32;
    let (coat, hair, extra): (Color, Color, Color) = match look {
        "mags" => (hex(0xB8584A), hex(0xE8E0D0), hex(0xF0E4C8)),
        "fennick" => (hex(0x3A5A8A), hex(0x8A8A98), hex(0xC8A848)),
        "vane" => (hex(0x5A2A66), hex(0x1A0F26), hex(0xE8C070)),
        "quill" => (hex(0x4A3A2A), hex(0xD8D0C0), hex(0xFFB84A)),
        "child" => (hex(0x4A8A6A), hex(0x6A3A2A), hex(0xFFD070)),
        "mother" => (hex(0x2A2448), hex(0xC8C0F0), hex(0xB8A8FF)),
        "ferry" => (hex(0x2A5A5A), hex(0x2A2A2A), hex(0xC8E0E0)),
        "clock" => (hex(0x6A5030), hex(0xB8B0A0), hex(0xE8C070)),
        _ => (hex(0x5A6A8A), hex(0x4A3A3A), hex(0xC8C8D8)),
    };
    let skin = hex(0xE8BE9A);
    let bob = ((t * 1.7 + x as f32 * 0.1).sin() * 0.6).round() as i32;
    let tall = look != "child";
    let h = if tall { 13 } else { 10 };
    let y0 = y - h + bob;
    c.fill_rect(x - 3, y0 + 5, 6, h - 7, coat);
    c.fill_rect(x - 2, y - 2, 2, 2, hex(0x1A1F3A));
    c.fill_rect(x, y - 2, 2, 2, hex(0x1A1F3A));
    c.fill_rect(x - 2, y0 + 1, 4, 4, skin);
    c.fill_rect(x - 2, y0, 4, 2, hair);
    c.set(x + f, y0 + 3, hex(0x201830));
    c.hline(x - 3, x + 2, y0 + 5, extra);
    if look == "mags" {
        c.fill_rect(x - 3, y0 + 8, 6, 3, extra);
    }
    if look == "fennick" {
        c.fill_rect(x - 3, y0 - 1, 6, 1, hex(0x20284A));
        c.set(x - f * 4, y0 + 8, extra);
    }
    if look == "vane" {
        c.fill_rect(x - 3, y0 - 2, 6, 2, hair);
        c.vline(x + f * 4, y0 + 2, y - 1, extra);
    }
    if look == "mother" {
        c.blend = BlendMode::Alpha;
        c.fill_circle(x, y0 + 6, 10, [150, 120, 255, 36]);
        c.blend = BlendMode::Replace;
    }
}

pub fn evening(c: &mut PixelCanvas, x: i32, y: i32, t: f32, seed: i32) {
    let bob = ((t * 2.0 + seed as f32).sin() * 1.5) as i32;
    c.blend = BlendMode::Additive;
    c.fill_circle(x, y + bob, 4, [60, 24, 46, 255]);
    c.fill_circle(x, y + bob, 2, [255, 143, 200, 255]);
    c.set(x, y + bob, [255, 240, 250, 255]);
    c.blend = BlendMode::Replace;
}

pub fn oil(c: &mut PixelCanvas, x: i32, y: i32, t: f32) {
    let bob = ((t * 2.3).sin() * 1.0) as i32;
    c.fill_rect(x - 2, y - 2 + bob, 5, 6, hex(0x7A4A28));
    c.fill_rect(x - 1, y - 4 + bob, 3, 2, hex(0x5A3A20));
    c.fill_rect(x - 1, y - 1 + bob, 3, 4, AMBER);
    c.set(x, y + bob, AMBER_HI);
}

pub fn note(c: &mut PixelCanvas, x: i32, y: i32, st: &Style, t: f32) {
    // A chalk board / paper tacked to the wall, with a faint prompt shimmer.
    c.fill_rect(x - 4, y - 8, 9, 8, hex(0x20243A));
    c.rect(x - 4, y - 8, 9, 8, mix(st.edge, hex(0x20243A), 0.4));
    for k in 0..3 {
        c.hline(x - 2, x + 2 - (k == 2) as i32 * 2, y - 6 + k * 2, hex(0xC8CCE8));
    }
    let _ = t;
}

pub fn exit_arch(c: &mut PixelCanvas, x: i32, y: i32, open: bool, t: f32, st: &Style) {
    // Three tiles tall, two wide, centred on x.
    let stone = scale_c(st.brick[0], 1.1);
    c.fill_rect(x - 10, y - 26, 4, 26, stone);
    c.fill_rect(x + 7, y - 26, 4, 26, stone);
    c.fill_rect(x - 10, y - 30, 21, 5, stone);
    c.hline(x - 10, x + 10, y - 30, st.edge);
    let inner = if open { mix(AMBER, EMBER, 0.2) } else { hex(0x080A18) };
    c.fill_rect(x - 6, y - 25, 13, 25, inner);
    if open {
        c.blend = BlendMode::Additive;
        for k in 0..6 {
            let ph = (t * 0.6 + k as f32 * 0.17).fract();
            c.fill_rect(x - 5 + k * 2, y - 2 - (ph * 22.0) as i32, 1, 3, [120, 80, 30, 255]);
        }
        c.blend = BlendMode::Replace;
    }
}

pub fn prop_crate(c: &mut PixelCanvas, x: i32, y: i32, tx: i32) {
    let wood = hex(0x5A3F2A);
    let s = if hash(tx, 1, 2) & 1 == 0 { 5 } else { 4 };
    c.fill_rect(x, y - s, s + 1, s, wood);
    c.rect(x, y - s, s + 1, s, scale_c(wood, 0.6));
    c.line(x, y - s, x + s, y - 1, scale_c(wood, 0.7));
}

pub fn prop_barrel(c: &mut PixelCanvas, x: i32, y: i32) {
    let wood = hex(0x6A4630);
    c.fill_rect(x, y - 5, 5, 5, wood);
    c.hline(x, x + 4, y - 4, hex(0x8A8A98));
    c.hline(x, x + 4, y - 1, hex(0x8A8A98));
    c.hline(x, x + 4, y - 5, scale_c(wood, 1.3));
}

pub fn prop_tuft(c: &mut PixelCanvas, x: i32, y: i32, col: Color) {
    c.set(x, y - 1, col);
    c.set(x + 1, y - 2, col);
    c.set(x + 2, y - 1, col);
    c.set(x + 3, y - 2, col);
}

pub fn prop_bench(c: &mut PixelCanvas, x: i32, y: i32) {
    let wood = hex(0x4A3A30);
    c.hline(x, x + 7, y - 3, hex(0x6A5040));
    c.vline(x + 1, y - 2, y - 1, wood);
    c.vline(x + 6, y - 2, y - 1, wood);
}

pub fn prop_chimney(c: &mut PixelCanvas, x: i32, y: i32, st: &Style, smoke_t: f32, tx: i32) {
    let b = scale_c(st.brick[1], 0.8);
    c.fill_rect(x, y - 8, 5, 8, b);
    c.hline(x - 1, x + 5, y - 9, scale_c(b, 1.2));
    c.blend = BlendMode::Alpha;
    for k in 0..4 {
        let ph = (smoke_t * 0.35 + k as f32 * 0.25 + hf(tx, 0, 4)).fract();
        let drift = (ph * 18.0) as i32;
        c.fill_circle(x + 2 + drift / 2, y - 11 - (ph * 28.0) as i32, 1 + (ph * 3.0) as i32, [70, 76, 120, ((1.0 - ph) * 60.0) as u8]);
        let _ = drift;
    }
    c.blend = BlendMode::Replace;
}

pub fn prop_line_laundry(c: &mut PixelCanvas, x: i32, y: i32, w: i32, t: f32, tx: i32) {
    c.line(x, y, x + w, y + 2, hex(0x5A5A70));
    for k in 0..(w / 6) {
        let cx = x + 3 + k * 6;
        let cy = y + 1 + (k * 2 / w.max(1));
        let sway = ((t * 1.5 + k as f32 + tx as f32).sin() * 0.7).round() as i32;
        let col = [hex(0xD8D0C0), hex(0xB8584A), hex(0x6A8AB8), hex(0xE0C070)][(hash(tx, k, 6) % 4) as usize];
        c.fill_rect(cx + sway, cy, 4, 5, col);
        c.hline(cx + sway, cx + 3 + sway, cy, scale_c(col, 1.2));
    }
}

pub fn prop_pipe(c: &mut PixelCanvas, x: i32, y: i32, len: i32, vertical: bool, st: &Style) {
    let p = scale_c(st.brick[0], 0.9);
    if vertical {
        c.fill_rect(x, y, 3, len, p);
        c.vline(x, y, y + len - 1, scale_c(st.edge, 0.8));
        for k in (0..len).step_by(12) {
            c.hline(x - 1, x + 3, y + k, scale_c(p, 0.6));
        }
    } else {
        c.fill_rect(x, y, len, 3, p);
        c.hline(x, x + len - 1, y, scale_c(st.edge, 0.8));
        for k in (0..len).step_by(12) {
            c.vline(x + k, y - 1, y + 3, scale_c(p, 0.6));
        }
    }
}

pub fn gear(c: &mut PixelCanvas, cx: i32, cy: i32, r: i32, ang: f32, col: Color) {
    c.circle(cx, cy, r, col);
    c.circle(cx, cy, r - 2, scale_c(col, 0.7));
    let teeth = (r * 2 / 2).max(6);
    for k in 0..teeth {
        let a = ang + k as f32 / teeth as f32 * std::f32::consts::TAU;
        let (x0, y0) = (cx as f32 + a.cos() * r as f32, cy as f32 + a.sin() * r as f32);
        let (x1, y1) = (cx as f32 + a.cos() * (r + 2) as f32, cy as f32 + a.sin() * (r + 2) as f32);
        c.line(x0 as i32, y0 as i32, x1 as i32, y1 as i32, col);
    }
    for k in 0..4 {
        let a = ang + k as f32 * std::f32::consts::FRAC_PI_2;
        c.line(cx, cy, (cx as f32 + a.cos() * (r - 1) as f32) as i32, (cy as f32 + a.sin() * (r - 1) as f32) as i32, scale_c(col, 0.8));
    }
}
