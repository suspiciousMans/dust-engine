//! Draws a street: sky, far city, tiles, things, then the lamplight pass.

use dust_engine::pixel::{BlendMode, Color, PixelCanvas};

use crate::art::*;
use crate::level::{Tile, T};
use crate::palette::*;
use crate::sim::{Sim, LAMP_RADIUS};

/// Per-frame facts the renderer needs that the sim does not own.
pub struct View {
    pub cam_x: i32,
    pub cam_y: i32,
    pub t: f32,
    /// 0 (dusk) .. 1 (first light): how late the night is.
    pub dawn: f32,
    /// Fraction of the whole city lit so far.
    pub city_lit: f32,
    pub taper: (f32, f32),
    pub taper_big: bool,
    pub shake: (i32, i32),
    pub lit_flash: f32,
    /// Level index, for the Great Lamp on the horizon.
    pub level: usize,
    /// How far along the street the lamplighter is, 0..1.
    pub progress: f32,
}

struct Light {
    x: f32,
    y: f32,
    r: f32,
    col: [f32; 3],
    k: f32,
}

fn sky(c: &mut PixelCanvas, st: &Style, v: &View) {
    // Dusk to first light: warm the horizon as the night wears on.
    let dawn_bot = hex_c(0xE08A5A);
    for y in 0..H {
        let f = y as f32 / H as f32;
        let top = mix(st.sky_top, hex_c(0x24306A), v.dawn * 0.55);
        let bot = mix(mix(st.sky_bot, dawn_bot, v.dawn * 0.45), hex_c(0xFFC890), (v.dawn - 0.8).max(0.0) * 1.2);
        let col = mix(top, bot, f.powf(1.4));
        c.hline(0, W - 1, y, col);
    }
    // Stars fade as dawn comes.
    let fade = (1.0 - v.dawn * 1.1).max(0.0);
    for i in 0..90 {
        let sx = (hash(i, 1, 21) % W as u32) as i32;
        let sy = (hash(i, 2, 21) % (H as u32 * 6 / 10)) as i32;
        let tw = ((v.t * (1.0 + hf(i, 3, 21)) + i as f32).sin() * 0.5 + 0.5) * 0.7 + 0.3;
        let b = (tw * fade * (0.4 + 0.6 * hf(i, 4, 21)) * 255.0) as u8;
        let px = sx - (v.cam_x as f32 * 0.02) as i32;
        c.set(px.rem_euclid(W), sy, [b, b, (b as f32 * 1.1).min(255.0) as u8, 255]);
    }
}

fn hex_c(c: u32) -> Color {
    dust_engine::pixel::hex(c)
}

fn moon(c: &mut PixelCanvas, st: &Style, v: &View) {
    if !st.moon {
        return;
    }
    let mx = 70 - (v.cam_x as f32 * 0.03) as i32 + (v.level as i32 * 17) % 60;
    let my = 34 + (v.dawn * 40.0) as i32;
    let a = (1.0 - v.dawn * 0.6).max(0.2);
    c.blend = BlendMode::Additive;
    c.fill_circle(mx, my, 22, [(18.0 * a) as u8, (20.0 * a) as u8, (34.0 * a) as u8, 255]);
    c.fill_circle(mx, my, 12, [(40.0 * a) as u8, (42.0 * a) as u8, (60.0 * a) as u8, 255]);
    c.blend = BlendMode::Replace;
    c.fill_circle(mx, my, 8, mix(hex_c(0xE8EAFF), hex_c(0xFFE0B0), v.dawn));
    c.fill_circle(mx + 4, my - 2, 7, mix(st.sky_top, st.sky_bot, 0.3 + v.dawn * 0.2));
}

fn skyline(c: &mut PixelCanvas, st: &Style, v: &View, par: f32, base: i32, hmin: i32, hmax: i32, wmin: i32, col: Color, seed: u32, win_frac: f32, fog: f32) {
    let off = (v.cam_x as f32 * par) as i32;
    let mut x = -(off % 400) - 400;
    let mut i = (-(off / 400) - 1) * 14;
    // Walk buildings from far left; i keeps the sequence stable as the camera moves.
    let mut guard = 0;
    while x < W && guard < 400 {
        guard += 1;
        let h = hmin + (hash(i, 1, seed) % (hmax - hmin) as u32) as i32;
        let w = wmin + (hash(i, 2, seed) % 24) as i32;
        if x + w > 0 {
            let top = base - h;
            c.fill_rect(x, top, w, h + 40, col);
            match hash(i, 3, seed) % 5 {
                0 => c.polygon(&[(x - 1, top), (x + w / 2, top - 8 - (hash(i, 4, seed) % 8) as i32), (x + w, top)], col),
                1 => c.fill_rect(x + w / 2 - 1, top - 14, 3, 14, col),
                2 => c.fill_rect(x + 2, top - 4, w - 4, 4, col),
                3 => {
                    c.fill_rect(x + 1, top - 5, 4, 5, col);
                    c.fill_rect(x + w - 6, top - 7, 4, 7, col);
                }
                _ => {}
            }
            // Windows: warm ones appear as the city is relit.
            if win_frac >= 0.0 {
                let wl = mix(col, hex_c(0xFFB84A), 0.85);
                for wy in (top + 5..base - 4).step_by(7) {
                    for wx in (x + 3..x + w - 3).step_by(6) {
                        let hh = hf(wx + i * 3, wy, seed + 5);
                        if hh < win_frac {
                            c.fill_rect(wx, wy, 2, 3, mix(wl, col, 0.15 + 0.5 * hf(wx, wy, 9)));
                        }
                    }
                }
            }
        }
        x += w + (hash(i, 5, seed) % 5) as i32;
        i += 1;
    }
    // Haze at the base of the layer.
    c.blend = BlendMode::Alpha;
    let _ = st;
    c.fill_rect(0, base - 10, W, 50, [(st.fog[0] as f32) as u8, st.fog[1], st.fog[2], (fog * 90.0) as u8]);
    c.blend = BlendMode::Replace;
}

fn great_lamp(c: &mut PixelCanvas, st: &Style, v: &View, lit: f32) {
    // Lantern Hill on the far horizon; the Great Lamp is dark until the end.
    let x = 300 - (v.progress * 26.0) as i32 - (v.level as i32 * 14) + 20;
    let s = 1 + v.level as i32 / 3;
    let base = 150;
    let hill = mix(st.far[2], INK, 0.2);
    c.polygon(&[(x - 60 * s / 2 - 20, base + 20), (x, base - 34 - 6 * v.level as i32), (x + 60 * s / 2 + 20, base + 20)], hill);
    let top = base - 34 - 6 * v.level as i32;
    c.fill_rect(x - 1, top - 14 - 2 * s, 3, 14 + 2 * s, hill);
    c.fill_rect(x - 4, top - 22 - 2 * s, 9, 9, hill);
    let glow = lit.clamp(0.0, 1.0);
    if glow > 0.0 {
        c.blend = BlendMode::Additive;
        c.fill_circle(x, top - 18 - 2 * s, 14, [(70.0 * glow) as u8, (44.0 * glow) as u8, (10.0 * glow) as u8, 255]);
        c.blend = BlendMode::Replace;
    }
    c.fill_rect(x - 2, top - 20 - 2 * s, 5, 5, mix(hex_c(0x10123A), AMBER, glow));
    // The Hush ring the hill: a few pale eyes.
    for k in 0..6 {
        let ex = x - 24 + k * 9 + ((v.t * 0.7 + k as f32).sin() * 2.0) as i32;
        let ey = top + 14 + (hash(k, 1, 77) % 8) as i32;
        if ((v.t * 0.5 + k as f32 * 1.7).sin()) > -0.2 {
            c.set(ex, ey, mix(HUSH_DK, HUSH, 0.6));
            c.set(ex + 2, ey, mix(HUSH_DK, HUSH, 0.6));
        }
    }
}

fn special_far(c: &mut PixelCanvas, st: &Style, v: &View) {
    match v.level {
        3 => {
            // Reflected city in far water: a pale band.
            c.blend = BlendMode::Alpha;
            c.fill_rect(0, 150, W, 66, [30, 90, 140, 70]);
            c.blend = BlendMode::Replace;
        }
        4 => {
            // The Clock Spine hangs in the far dark: one huge dial.
            let cx = 250 - (v.cam_x as f32 * 0.06) as i32 % 400;
            let cy = 70;
            c.circle(cx, cy, 36, scale_c(st.accent, 0.35));
            c.circle(cx, cy, 34, scale_c(st.accent, 0.2));
            for k in 0..12 {
                let a = k as f32 / 12.0 * std::f32::consts::TAU;
                c.line(cx + (a.cos() * 30.0) as i32, cy + (a.sin() * 30.0) as i32, cx + (a.cos() * 34.0) as i32, cy + (a.sin() * 34.0) as i32, scale_c(st.accent, 0.4));
            }
            let a = v.t * 0.05;
            c.line(cx, cy, cx + (a.cos() * 24.0) as i32, cy + (a.sin() * 24.0) as i32, scale_c(st.accent, 0.45));
            c.line(cx, cy, cx + ((a * 0.08).sin() * 16.0) as i32, cy - ((a * 0.08).cos() * 16.0) as i32, scale_c(st.accent, 0.45));
        }
        5 => {
            // Glasshouse ribs.
            c.blend = BlendMode::Alpha;
            for k in 0..8 {
                let x = (k * 64) - (v.cam_x as f32 * 0.12) as i32 % 64;
                c.line(x, 0, x + 40, 90, [120, 200, 190, 28]);
                c.line(x + 80, 0, x + 40, 90, [120, 200, 190, 28]);
            }
            c.blend = BlendMode::Replace;
        }
        _ => {}
    }
}

/// Is any lit lamp near this tile column? 0..1.
fn lit_strength(sim: &Sim, tx: i32) -> f32 {
    let mut best = 0.0f32;
    for (i, l) in sim.lamps.iter().enumerate() {
        if l.glow > 0.3 {
            let d = (sim.lv.lamps[i].tx - tx).abs() as f32;
            best = best.max((1.0 - d / 16.0).max(0.0) * l.glow);
        }
    }
    best
}

pub fn draw(c: &mut PixelCanvas, sim: &Sim, v: &View) {
    let st = style(&sim.lv.sky);
    sky(c, &st, v);
    moon(c, &st, v);
    great_lamp(c, &st, v, 0.0);
    special_far(c, &st, v);
    let win = (v.city_lit * 0.5).min(0.5);
    skyline(c, &st, v, 0.12, 138, 20, 70, 16, st.far[0], 31, -1.0, 0.0);
    skyline(c, &st, v, 0.25, 160, 26, 78, 18, st.far[1], 47, win * 0.7, 0.4);
    skyline(c, &st, v, 0.45, 186, 24, 86, 20, st.far[2], 59, win + sim.lit_count() as f32 / sim.lamps.len().max(1) as f32 * 0.3, 0.55);
    let (cx, cy) = (v.cam_x, v.cam_y);

    // Tiles.
    let (tx0, tx1) = (cx.div_euclid(T) - 1, (cx + W).div_euclid(T) + 1);
    let (ty0, ty1) = (cy.div_euclid(T) - 1, (cy + H).div_euclid(T) + 1);
    // Back walls first (they sit behind everything).
    for ty in ty0..=ty1 {
        for tx in tx0..=tx1 {
            if sim.lv.tile(tx, ty) == Tile::Back {
                let (x, y) = (tx * T - cx, ty * T - cy);
                let s = lit_strength(sim, tx);
                let lit = hf(tx, ty, 13) < 0.1 + s * 0.85 + v.city_lit * 0.1;
                back_tile(c, x, y, tx, ty, &st, sim.lv.tile(tx, ty - 1) == Tile::Back, sim.lv.tile(tx, ty + 1) == Tile::Back, lit);
            }
        }
    }
    // Scenery props that sit behind the lamplighter.
    dress_back(c, sim, &st, v, tx0, tx1, ty0, ty1);
    for ty in ty0..=ty1 {
        for tx in tx0..=tx1 {
            let (x, y) = (tx * T - cx, ty * T - cy);
            let t = sim.lv.tile(tx, ty);
            let solid_like = |t: Tile| matches!(t, Tile::Solid | Tile::Grip | Tile::Gate | Tile::Door(_));
            match t {
                Tile::Solid | Tile::Grip => {
                    let (a, l, r, b) = (sim.lv.tile(tx, ty - 1), sim.lv.tile(tx - 1, ty), sim.lv.tile(tx + 1, ty), sim.lv.tile(tx, ty + 1));
                    brick_tile(c, x, y, tx, ty, &st, !solid_like(a), !solid_like(l) && tx > 0, !solid_like(r) && tx < sim.lv.w - 1, !solid_like(b), t == Tile::Grip);
                }
                Tile::OneWay => plank_tile(c, x, y, tx, &st, true),
                Tile::Bounce => {
                    let sq = if sim.p.on_ground && false { 1.0 } else { 0.0 };
                    awning_tile(c, x, y, tx, v.t, sq)
                }
                Tile::Ladder => ladder_tile(c, x, y, &st),
                Tile::Vent => vent_tile(c, x, y, &st, sim.vent_on(tx), v.t + tx as f32 * 0.3),
                Tile::Door(id) => {
                    if !sim.doors[(id as usize).min(3)] {
                        door_tile(c, x, y, &st, !solid_like(sim.lv.tile(tx, ty - 1)) && sim.lv.tile(tx, ty - 1) != Tile::Door(id), sim.lv.tile(tx, ty + 1) != Tile::Door(id), id)
                    }
                }
                Tile::Gate => {
                    if !sim.gate_open {
                        let charge = sim.lit_count() as f32 / sim.lv.need.max(1) as f32;
                        gate_tile(c, x, y, ty, &st, v.t, charge.min(1.0));
                    }
                }
                _ => {}
            }
        }
    }
    // Movers.
    for m in &sim.movers {
        let (x, y) = (m.x as i32 - cx, m.y as i32 - cy);
        let w = m.w as i32;
        c.fill_rect(x, y, w, 4, hex_c(0x4A3A30));
        c.hline(x, x + w - 1, y, mix(hex_c(0x4A3A30), st.edge, 0.7));
        c.hline(x, x + w - 1, y + 3, hex_c(0x2A2018));
        for k in (2..w - 1).step_by(8) {
            c.set(x + k, y + 1, hex_c(0xC8A848));
        }
    }
    // Water over everything but the player.
    // Things.
    draw_things(c, sim, &st, v);
    // Light: reduce the world to its brightness and recolour it from the cold or warm ramp.
    lighting(c, sim, &st, v);
    draw_actors(c, sim, v);
    // Additive flames and glints.
    draw_glow(c, sim, &st, v);
    // Water and ooze sit in front of the light so they shimmer.
    for ty in ty0..=ty1 {
        for tx in tx0..=tx1 {
            let (x, y) = (tx * T - cx, ty * T - cy);
            match sim.lv.tile(tx, ty) {
                Tile::Water => water_tile(c, x, y, tx, sim.lv.tile(tx, ty - 1) != Tile::Water, v.t, &st),
                Tile::Ooze => ooze_tile(c, x, y, tx, sim.lv.tile(tx, ty - 1) != Tile::Ooze, v.t),
                _ => {}
            }
        }
    }
    fog_and_dust(c, &st, v, sim);
}

fn dress_back(c: &mut PixelCanvas, sim: &Sim, st: &Style, v: &View, tx0: i32, tx1: i32, ty0: i32, ty1: i32) {
    let (cx, cy) = (v.cam_x, v.cam_y);
    for ty in ty0..=ty1 {
        for tx in tx0..=tx1 {
            let t = sim.lv.tile(tx, ty);
            if !matches!(t, Tile::Solid | Tile::Grip | Tile::OneWay) || sim.lv.tile(tx, ty - 1) != Tile::Air {
                continue;
            }
            let (x, y) = (tx * T - cx, ty * T - cy);
            let h = hash(tx, ty, 41) % 100;
            // Do not dress under lamps, levers, people.
            let busy = sim.lv.lamps.iter().any(|l| (l.tx - tx).abs() <= 1 && (l.ty + 1 == ty || l.ty == ty)) || sim.lv.people.iter().any(|p| (p.tx - tx).abs() <= 1 && p.ty + 1 == ty) || sim.lv.levers.iter().any(|l| (l.tx - tx).abs() <= 1 && l.ty + 1 == ty);
            if busy {
                continue;
            }
            let solid = t != Tile::OneWay;
            match (sim.lv.sky.as_str(), h) {
                (_, 0..=3) if solid => prop_crate(c, x + 1, y, tx),
                (_, 4..=6) if solid => prop_barrel(c, x + 1, y),
                ("cobbler" | "steps", 7..=9) if solid => prop_bench(c, x, y),
                ("glass" | "hill" | "cobbler", 10..=20) if solid => prop_tuft(c, x + 2, y, mix(st.accent, st.far[0], 0.7)),
                ("gas", 7..=12) if solid => prop_pipe(c, x, y - 3, 8, false, st),
                ("canal", 7..=10) if solid => prop_barrel(c, x + 2, y),
                ("steps", 10..=12) if solid && tx % 6 == 0 => prop_chimney(c, x + 1, y, st, v.t, tx),
                _ => {}
            }
            if sim.lv.sky == "steps" && solid && tx % 13 == 4 && sim.lv.tile(tx + 5, ty) == Tile::Solid {
                prop_line_laundry(c, x + 3, y - 14, 36, v.t, tx);
            }
        }
    }
    if sim.lv.sky == "clock" {
        for k in 0..6 {
            let gx = k * 150 - cx % 150 + 40;
            let gy = 60 + (hash(k, 0, 5) % 80) as i32 - cy;
            gear(c, gx, gy, 12 + (k % 3) * 6, v.t * 0.4 * if k % 2 == 0 { 1.0 } else { -1.0 }, scale_c(st.accent, 0.3));
        }
    }
}

fn draw_things(c: &mut PixelCanvas, sim: &Sim, st: &Style, v: &View) {
    let (cx, cy) = (v.cam_x, v.cam_y);
    // Exit arch.
    {
        let e = &sim.lv.exit;
        exit_arch(c, e.tx * T + 4 - cx, (e.ty + 1) * T - cy, sim.gate_open, v.t, st);
    }
    // Levers.
    for (i, l) in sim.lv.levers.iter().enumerate() {
        let col = match l.door {
            1 => hex_c(0xE06A5A),
            2 => hex_c(0x6AE0A0),
            _ => hex_c(0x6AA8E0),
        };
        lever(c, l.tx * T - cx, l.ty * T - cy, sim.lever_on[i], col);
    }
    for (i, d) in sim.lv.lamps.iter().enumerate() {
        let l = &sim.lamps[i];
        lamp(c, d.tx * T - cx, d.ty * T - cy, d.hang, l.glow, l.flick, st);
        // Little "E" prompt is drawn by the HUD, not here.
    }
    for (sp, _) in &sim.lv.notes {
        note(c, sp.tx * T + 4 - cx, (sp.ty + 1) * T - cy, st, v.t);
    }
    for p in &sim.lv.people {
        let face = if (sim.p.x - (p.tx * T + 4) as f32) < 0.0 { -1.0 } else { 1.0 };
        person(c, p.tx * T + 4 - cx, (p.ty + 1) * T - cy, &p.look, face, v.t);
    }
    for (i, s) in sim.lv.oils.iter().enumerate() {
        if !sim.oils[i] {
            oil(c, s.tx * T + 4 - cx, s.ty * T + 4 - cy, v.t);
        }
    }
}

fn draw_actors(c: &mut PixelCanvas, sim: &Sim, v: &View) {
    let (cx, cy) = (v.cam_x, v.cam_y);
    for cr in &sim.creepers {
        if cr.alive {
            let scared = cr.dis > 0.05;
            creeper(c, cr.x as i32 - cx, cr.y as i32 - cy, v.t + cr.home * 0.1, cr.face, cr.dis, scared);
        }
    }
    for w in &sim.wisps {
        if w.alive {
            wisp(c, w.x as i32 - cx, w.y as i32 - cy, v.t + w.t, w.dis);
        }
    }
    if let Some(b) = &sim.boss {
        if !b.beaten {
            if b.active || b.t < 0.01 {
                hollow(c, b.x as i32 - cx, b.y as i32 - cy, v.t, b.stun > 0.0, b.flash);
            } else {
                hollow(c, b.hx as i32 - cx, b.hy as i32 - cy, v.t, false, 0.0);
            }
        }
    }
    // The lamplighter.
    let p = &sim.p;
    let reach = if let Some((i, _)) = p.lighting {
        let (lx, ly) = sim.lamp_pos(i);
        Some((lx - p.x, ly - p.y))
    } else {
        None
    };
    let pose = Pose {
        face: p.face,
        on_ground: p.on_ground,
        vx: p.vx,
        vy: p.vy,
        climbing: p.climbing,
        gliding: p.gliding,
        wall: p.wall,
        lighting: p.lighting.map(|l| l.1),
        hurt: p.hurt_t > 0.4,
        anim: p.anim,
        flame: p.flame,
        reach,
        spark_flash: 0.0,
    };
    // Glider wings.
    if p.gliding {
        taper(c, p.x as i32 - cx, p.y as i32 - 16 - cy, v.t * 1.4, true);
    }
    let tip = lamplighter(c, p.x as i32 - cx, p.y as i32 - cy, &pose);
    TIP.with(|t| t.set(tip));
}

thread_local! {
    static TIP: std::cell::Cell<(i32, i32)> = const { std::cell::Cell::new((0, 0)) };
}

const BAYER: [[f32; 4]; 4] = [[0.0, 8.0, 2.0, 10.0], [12.0, 4.0, 14.0, 6.0], [3.0, 11.0, 1.0, 9.0], [15.0, 7.0, 13.0, 5.0]];

/// Maps brightness `v` (0..1) onto a five-step ramp with ordered dithering.
fn ramp(r: &[Color; 5], v: f32, t: f32) -> Color {
    let i = (v.clamp(0.0, 1.0) * 4.0 + t).floor().clamp(0.0, 4.0) as usize;
    r[i]
}

/// The look of the whole game lives here. The street is drawn in any colours; every pixel is then
/// reduced to its brightness and re-coloured from a cold blue ramp, or, where a lamp reaches, from
/// a warm amber ramp, with an ordered dither between the steps.
fn lighting(c: &mut PixelCanvas, sim: &Sim, st: &Style, v: &View) {
    let (cx, cy) = (v.cam_x as f32, v.cam_y as f32);
    let mut lights: Vec<Light> = Vec::new();
    for (i, l) in sim.lamps.iter().enumerate() {
        if l.glow < 0.02 {
            continue;
        }
        let (lx, ly) = sim.lv.lamps[i].pos();
        let (sx, sy) = (lx - cx, ly - cy);
        if sx < -LAMP_RADIUS - 8.0 || sx > W as f32 + LAMP_RADIUS + 8.0 || sy < -LAMP_RADIUS - 8.0 || sy > H as f32 + LAMP_RADIUS + 8.0 {
            continue;
        }
        let fl = 1.0 + (l.flick * 7.0 + i as f32).sin() * 0.04 + (l.flick * 19.0).sin() * 0.03;
        let ring = if l.age < 0.9 { (1.0 - l.age / 0.9) * 0.9 } else { 0.0 };
        lights.push(Light { x: sx, y: sy, r: LAMP_RADIUS * (1.0 + ring * 0.5), col: [1.0, 1.0, 1.0], k: 1.25 * l.glow * fl + ring * 0.5 });
    }
    // The wick.
    let (tipx, tipy) = TIP.with(|t| t.get());
    let wr = sim.wick_radius() * 1.3;
    lights.push(Light { x: tipx as f32, y: tipy as f32, r: wr, col: [1.0, 1.0, 1.0], k: 0.95 * (0.5 + sim.p.flame / 200.0) });
    for s in &sim.sparks {
        lights.push(Light { x: s.x - cx, y: s.y - cy, r: 18.0, col: [1.0; 3], k: 0.9 });
    }
    // Cool glows (Taper, evenings) only brighten the blue.
    let mut cool: Vec<Light> = vec![Light { x: v.taper.0 - cx, y: v.taper.1 - cy, r: 22.0, col: [1.0; 3], k: 0.6 }];
    for (i, s) in sim.lv.evenings.iter().enumerate() {
        if !sim.evenings[i] {
            cool.push(Light { x: (s.tx * T + 4) as f32 - cx, y: (s.ty * T + 4) as f32 - cy, r: 20.0, col: [1.0; 3], k: 0.5 });
        }
    }
    let mut dark: Vec<(f32, f32, f32)> = Vec::new();
    for cr in sim.creepers.iter().filter(|c| c.alive) {
        dark.push((cr.x - cx, cr.y - 6.0 - cy, 16.0));
    }
    for w in sim.wisps.iter().filter(|w| w.alive) {
        dark.push((w.x - cx, w.y - cy, 12.0));
    }
    if let Some(b) = &sim.boss {
        if !b.beaten {
            dark.push((b.x - cx, b.y - cy, 40.0));
        }
    }
    if let Some(front) = sim.chase_front {
        dark.push((front - cx - 40.0, 90.0, 130.0));
    }
    // Late in the night the unlit world is a little brighter.
    let gain = 1.25 + v.dawn * 0.25 + v.city_lit * 0.1;
    let mut buf: Vec<u8> = c.pixels().to_vec();
    for y in 0..H {
        for x in 0..W {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let t1 = (BAYER[(y & 3) as usize][(x & 3) as usize] + 0.5) / 16.0;
            let t2 = (BAYER[((y + 2) & 3) as usize][((x + 1) & 3) as usize] + 0.5) / 16.0;
            let mut warm = 0.0f32;
            for l in &lights {
                let (dx, dy) = (fx - l.x, fy - l.y);
                let d2 = dx * dx + dy * dy;
                let r2 = l.r * l.r;
                if d2 < r2 {
                    warm += (1.0 - d2 / r2).powf(1.1) * l.k;
                }
            }
            let mut cool_add = 0.0f32;
            for l in &cool {
                let (dx, dy) = (fx - l.x, fy - l.y);
                let d2 = dx * dx + dy * dy;
                let r2 = l.r * l.r;
                if d2 < r2 {
                    cool_add += (1.0 - d2 / r2).powf(1.6) * l.k;
                }
            }
            for (dx0, dy0, r) in &dark {
                let (dx, dy) = (fx - dx0, fy - dy0);
                let d2 = dx * dx + dy * dy;
                if d2 < r * r {
                    let f = 1.0 - (1.0 - d2 / (r * r)).powf(1.4) * 0.7;
                    warm *= f;
                }
            }
            let i = ((y * W + x) * 4) as usize;
            let luma = (0.30 * buf[i] as f32 + 0.59 * buf[i + 1] as f32 + 0.11 * buf[i + 2] as f32) / 255.0;
            let col = if warm > 0.06 + 0.5 * t1 {
                ramp(&WARM, luma * (0.95 + 0.85 * warm.min(1.3)), t2)
            } else {
                ramp(&st.cool, luma * (gain + cool_add * 0.9), t2)
            };
            buf[i] = col[0];
            buf[i + 1] = col[1];
            buf[i + 2] = col[2];
        }
    }
    let prev = c.blend;
    c.blend = BlendMode::Replace;
    for y in 0..H {
        for x in 0..W {
            let i = ((y * W + x) * 4) as usize;
            c.set(x, y, [buf[i], buf[i + 1], buf[i + 2], 255]);
        }
    }
    c.blend = prev;
}

fn draw_glow(c: &mut PixelCanvas, sim: &Sim, st: &Style, v: &View) {
    let (cx, cy) = (v.cam_x, v.cam_y);
    c.blend = BlendMode::Additive;
    // Lamp flames and halos.
    for (i, d) in sim.lv.lamps.iter().enumerate() {
        let l = &sim.lamps[i];
        if l.glow < 0.05 {
            continue;
        }
        let (lx, ly) = d.pos();
        let (sx, sy) = (lx as i32 - cx, ly as i32 - cy);
        let g = l.glow;
        c.fill_circle(sx, sy, 7, [(34.0 * g) as u8, (22.0 * g) as u8, (6.0 * g) as u8, 255]);
        c.fill_circle(sx, sy, 3, [(120.0 * g) as u8, (80.0 * g) as u8, (30.0 * g) as u8, 255]);
        if l.age < 0.8 {
            let k = l.age / 0.8;
            c.circle(sx, sy, (4.0 + k * 40.0) as i32, [(160.0 * (1.0 - k)) as u8, (110.0 * (1.0 - k)) as u8, (40.0 * (1.0 - k)) as u8, 255]);
        }
    }
    // Wick flame glow.
    let (tx, ty) = TIP.with(|t| t.get());
    let f = sim.p.flame / 100.0;
    c.fill_circle(tx, ty, 3 + (f * 3.0) as i32, [(60.0 * f.max(0.2)) as u8, (36.0 * f.max(0.2)) as u8, 8, 255]);
    // Kept evenings.
    for (i, s) in sim.lv.evenings.iter().enumerate() {
        if !sim.evenings[i] {
            let _ = s;
        }
    }
    // Sparks.
    for s in &sim.sparks {
        let (sx, sy) = (s.x as i32 - cx, s.y as i32 - cy);
        c.fill_circle(sx, sy, 2, [255, 200, 100, 255]);
        c.set(sx, sy, [255, 255, 255, 255]);
        for k in 1..4 {
            let (bx, by) = (sx - (s.vx * 0.012 * k as f32) as i32, sy - (s.vy * 0.012 * k as f32) as i32);
            c.set(bx, by, [(220 - k * 50) as u8, (140 - k * 30) as u8, 40, 255]);
        }
    }
    c.blend = BlendMode::Replace;
    // Evenings and Taper after the light pass so they stay bright.
    for (i, s) in sim.lv.evenings.iter().enumerate() {
        if !sim.evenings[i] {
            evening(c, s.tx * T + 4 - cx, s.ty * T + 4 - cy, v.t, i as i32);
        }
    }
    taper(c, v.taper.0 as i32 - cx, v.taper.1 as i32 - cy, v.t, false);
    // Lit windows breathe.
    let _ = st;
}

fn fog_and_dust(c: &mut PixelCanvas, st: &Style, v: &View, sim: &Sim) {
    c.blend = BlendMode::Alpha;
    // Low fog bands drifting.
    for k in 0..3 {
        let y = H - 34 + k * 9;
        let off = ((v.t * (3.0 + k as f32 * 2.0)) as i32 + v.cam_x * (k + 1) / 4) % 64;
        for x in (-64..W + 64).step_by(32) {
            let wob = ((x as f32 * 0.07 + v.t * 0.4 + k as f32).sin() * 2.0) as i32;
            c.fill_rect(x - off, y + wob, 34, 2, [st.fog[0], st.fog[1], st.fog[2], 10]);
        }
    }
    // Drifting ash / motes.
    for i in 0..40 {
        let sp = 4.0 + hf(i, 1, 90) * 10.0;
        let x = ((hf(i, 2, 90) * (W + 80) as f32) + v.t * sp * 0.6 - v.cam_x as f32 * (0.4 + hf(i, 5, 90) * 0.6)).rem_euclid((W + 80) as f32) as i32 - 40;
        let y = (hf(i, 3, 90) * H as f32 + v.t * (2.0 + hf(i, 4, 90) * 4.0)).rem_euclid(H as f32) as i32;
        let near = sim.in_light((x + v.cam_x) as f32, (y + v.cam_y) as f32);
        let a = if near { 90 } else { 22 };
        c.set(x, y, [230, 210, 180, a]);
    }
    c.blend = BlendMode::Replace;
    // Dark wall of the chase.
    if let Some(f) = sim.chase_front {
        let sx = f as i32 - v.cam_x;
        c.blend = BlendMode::Alpha;
        for x in 0..sx.clamp(0, W) {
            let depth = (sx - x) as f32;
            let a = (200.0 + depth.min(55.0)).min(255.0) as u8;
            c.vline(x, 0, H - 1, [10, 4, 24, a]);
        }
        for k in 0..H / 6 {
            let y = k * 6;
            let wob = (hash(k, (v.t * 8.0) as i32, 4) % 7) as i32;
            c.fill_rect(sx - 3, y, 3 + wob, 5, [30, 16, 62, 220]);
            if hash(k, 1, 8) % 3 == 0 {
                c.set(sx + wob + 1, y + 2, [240, 230, 255, 255]);
            }
        }
        c.blend = BlendMode::Replace;
    }
}
