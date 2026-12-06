//! The world as pixels: a cached terrain bitmap, y-sorted sprites on top, and
//! one pass that turns the light field into dithered amber (or lumen blue).
//! Whatever no flame reaches simply is not drawn; that is the whole look.

use dust_engine::pixel::{hex, BlendMode, Color, PixelCanvas};
use glam::Vec2;

use crate::defs::*;
use crate::map::*;
use crate::pen::{shade, Pen};
use crate::sim::*;
use crate::sprites::{self, Shape};

pub const T: i32 = 8;
pub const VIEW_Y: i32 = 20;
pub const VIEW_H: i32 = 184;
pub const VIEW_W: i32 = 400;
pub const WORLD_PX: i32 = W as i32 * T;

const BAYER: [[f32; 4]; 4] = [
    [0.0, 8.0, 2.0, 10.0],
    [12.0, 4.0, 14.0, 6.0],
    [3.0, 11.0, 1.0, 9.0],
    [15.0, 7.0, 13.0, 5.0],
];

pub fn lumen_color() -> [f32; 3] {
    [0.62, 0.93, 1.0]
}
pub fn amber_color() -> [f32; 3] {
    [1.0, 0.80, 0.50]
}

pub struct Art {
    terrain: Vec<[u8; 3]>,
    ver: u32,
    /// Per 2x2 block cache for the light pass.
    blocks: Vec<(f32, f32)>,
}

fn noise(x: i32, y: i32, s: u32) -> f32 {
    hash2(x, y, s)
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn rgb3(c: u32) -> [f32; 3] {
    [((c >> 16) & 255) as f32, ((c >> 8) & 255) as f32, (c & 255) as f32]
}

fn tile_px(map: &Map, tx: i32, tz: i32, px: i32, py: i32) -> [u8; 3] {
    let g = map.get(tx, tz).unwrap_or(Ground::Rock);
    let (wx, wz) = (tx * T + px, tz * T + py);
    let n = noise(wx, wz, 1);
    let big = vnoise(wx as f32 * 0.07, wz as f32 * 0.07, 5);
    let at = |dx: i32, dz: i32| map.get(tx + dx, tz + dz);
    let mut c = match g {
        Ground::Soil => {
            let b = lerp3(rgb3(0x5e4630), rgb3(0x7a5c3c), big);
            if n < 0.10 {
                shade3(b, 0.75)
            } else if n > 0.93 {
                shade3(b, 1.25)
            } else {
                b
            }
        }
        Ground::Forest => {
            let b = lerp3(rgb3(0x2c3a24), rgb3(0x3c4c2c), big);
            if n < 0.12 {
                shade3(b, 0.7)
            } else {
                b
            }
        }
        Ground::Boulders => {
            let b = lerp3(rgb3(0x4e463e), rgb3(0x62584c), big);
            if n < 0.1 {
                shade3(b, 0.7)
            } else {
                b
            }
        }
        Ground::Rock => {
            let mut b = lerp3(rgb3(0x4a4a56), rgb3(0x626270), big);
            // Brick courses.
            let course = (wz / 4) % 2 == 0;
            let seam = wz % 4 == 3 || ((wx + if course { 0 } else { 4 }) % 8 == 7);
            if seam {
                b = shade3(b, 0.7);
            }
            if at(0, -1) != Some(Ground::Rock) && py < 2 {
                b = shade3(b, 1.45);
            }
            if at(0, 1) != Some(Ground::Rock) && py > 5 {
                b = shade3(b, 0.6);
            }
            b
        }
        Ground::Water => {
            let mut b = lerp3(rgb3(0x1e4262), rgb3(0x2c5a80), big);
            let edge = [(0, -1, py < 1), (0, 1, py > 6), (-1, 0, px < 1), (1, 0, px > 6)];
            for (dx, dz, near) in edge {
                if near && at(dx, dz).map_or(false, |o| o != Ground::Water) {
                    b = rgb3(0x78a8b8);
                }
            }
            b
        }
        Ground::Ore => {
            let b = lerp3(rgb3(0x4a4044), rgb3(0x5a4c4e), big);
            if n > 0.84 {
                rgb3(0xd0803c)
            } else if n > 0.8 {
                rgb3(0x8a5a38)
            } else {
                b
            }
        }
        Ground::Lumen => {
            let b = lerp3(rgb3(0x28404e), rgb3(0x345260), big);
            if n > 0.9 {
                rgb3(0x80e8ff)
            } else {
                b
            }
        }
        Ground::Ruin => {
            let b = lerp3(rgb3(0x5e5044), rgb3(0x74644e), big);
            if n > 0.86 {
                rgb3(0x9a5a48)
            } else if n < 0.12 {
                shade3(b, 0.6)
            } else {
                b
            }
        }
        Ground::Fissure => {
            let b = rgb3(0x140c18);
            let crack = ((wx * 3 + wz * 5) % 11 == 0 && n > 0.3) || ((wx - wz).rem_euclid(9) == 0 && n > 0.5);
            if crack {
                rgb3(0x5a3a8a)
            } else {
                b
            }
        }
        Ground::Throat => {
            let (cx, cz) = ((map.throat.0 as f32 + 0.5) * T as f32, (map.throat.1 as f32 + 0.5) * T as f32);
            let d = ((wx as f32 - cx).powi(2) + (wz as f32 - cz).powi(2)).sqrt() / T as f32;
            let ring = (d * 2.0).floor() as i32;
            let b = match ring {
                0 => rgb3(0x000000),
                1 => rgb3(0x0a0612),
                2 => rgb3(0x1a1026),
                _ => rgb3(0x2a2034),
            };
            if n > 0.92 {
                shade3(b, 1.6)
            } else {
                b
            }
        }
    };
    for k in c.iter_mut() {
        *k = k.clamp(0.0, 255.0);
    }
    [c[0] as u8, c[1] as u8, c[2] as u8]
}

fn shade3(c: [f32; 3], k: f32) -> [f32; 3] {
    [c[0] * k, c[1] * k, c[2] * k]
}

impl Art {
    pub fn new(town: &Town) -> Self {
        let mut a = Self { terrain: Vec::new(), ver: u32::MAX, blocks: Vec::new() };
        a.refresh(town);
        a
    }

    fn refresh(&mut self, town: &Town) {
        if self.ver == town.map_version && !self.terrain.is_empty() {
            return;
        }
        self.ver = town.map_version;
        let n = (WORLD_PX * WORLD_PX) as usize;
        self.terrain.resize(n, [0; 3]);
        for tz in 0..H as i32 {
            for tx in 0..W as i32 {
                for py in 0..T {
                    for px in 0..T {
                        self.terrain[((tz * T + py) * WORLD_PX + tx * T + px) as usize] = tile_px(&town.map, tx, tz, px, py);
                    }
                }
            }
        }
    }

    /// Everything inside the viewport rectangle. `cam` is the world pixel at its top-left.
    pub fn render(&mut self, c: &mut PixelCanvas, town: &Town, cam: (i32, i32), time: f32) {
        self.refresh(town);
        c.fill_rect(0, VIEW_Y, VIEW_W, VIEW_H, hex(0x000000));
        // Terrain blit.
        for sy in 0..VIEW_H {
            let wy = sy + cam.1;
            if wy < 0 || wy >= WORLD_PX {
                continue;
            }
            for sx in 0..VIEW_W {
                let wx = sx + cam.0;
                if wx < 0 || wx >= WORLD_PX {
                    continue;
                }
                let p = self.terrain[(wy * WORLD_PX + wx) as usize];
                c.set(sx, sy + VIEW_Y, [p[0], p[1], p[2], 255]);
            }
        }
        self.water(c, town, cam, time);
        self.objects(c, town, cam, time);
        self.light_pass(c, town, cam, time);
        self.emissive(c, town, cam, time);
    }

    fn visible_tiles(cam: (i32, i32)) -> (i32, i32, i32, i32) {
        let tx0 = (cam.0.div_euclid(T) - 2).max(0);
        let tz0 = (cam.1.div_euclid(T) - 3).max(0);
        let tx1 = ((cam.0 + VIEW_W).div_euclid(T) + 2).min(W as i32 - 1);
        let tz1 = ((cam.1 + VIEW_H).div_euclid(T) + 3).min(H as i32 - 1);
        (tx0, tz0, tx1, tz1)
    }

    fn water(&self, c: &mut PixelCanvas, town: &Town, cam: (i32, i32), time: f32) {
        let (x0, z0, x1, z1) = Self::visible_tiles(cam);
        for tz in z0..=z1 {
            for tx in x0..=x1 {
                if town.map.at(tx as usize, tz as usize) != Ground::Water {
                    continue;
                }
                let h = hash2(tx, tz, 77);
                let y = ((time * 2.5 + h * 8.0) as i32).rem_euclid(8);
                let x = (h * 5.0) as i32;
                let (sx, sy) = (tx * T - cam.0 + x, tz * T - cam.1 + VIEW_Y + y);
                if sy >= VIEW_Y && sy < VIEW_Y + VIEW_H {
                    for k in 0..3 {
                        c.set(sx + k, sy, hex(0x6a9ac0));
                    }
                }
            }
        }
    }

    fn objects(&self, c: &mut PixelCanvas, town: &Town, cam: (i32, i32), time: f32) {
        enum Obj {
            Tree(i32, i32),
            Boulder(i32, i32),
            Crystal(i32, i32),
            Rubble(i32, i32),
            Landmark(usize),
            Building(usize),
            Hush(usize),
            Pawn(i32, i32, Color, bool),
        }
        let (x0, z0, x1, z1) = Self::visible_tiles(cam);
        let mut list: Vec<(i32, Obj)> = Vec::new();
        for tz in z0..=z1 {
            for tx in x0..=x1 {
                let key = tz * T + T;
                match town.map.at(tx as usize, tz as usize) {
                    Ground::Forest => {
                        if town.map.amount[idx(tx as usize, tz as usize)] > 0.0 {
                            list.push((key, Obj::Tree(tx, tz)));
                        }
                    }
                    Ground::Boulders => list.push((key, Obj::Boulder(tx, tz))),
                    Ground::Lumen => list.push((key, Obj::Crystal(tx, tz))),
                    Ground::Ruin if town.map.landmark_at(tx as usize, tz as usize).is_none() => list.push((key, Obj::Rubble(tx, tz))),
                    _ => {}
                }
            }
        }
        for (i, l) in town.map.landmarks.iter().enumerate() {
            list.push((l.tz as i32 * T + T, Obj::Landmark(i)));
        }
        for (i, b) in town.buildings.iter().enumerate() {
            let d = def(b.kind);
            list.push(((b.tz + d.h) * T, Obj::Building(i)));
            if b.built() && b.workers > 0 {
                let ctr = b.center();
                for k in 0..b.workers.min(3) {
                    let ph = time * 0.7 + k as f32 * 2.1 + b.id as f32;
                    let (dx, dz) = (ph.sin() * (d.w as f32 * 0.5 + 1.6), ph.cos() * 1.4 + d.h as f32 * 0.5 + 0.8);
                    let (wx, wy) = ((ctr.x + dx - d.w as f32 * 0.5) * T as f32, (b.tz as f32 + dz) * T as f32);
                    list.push((wy as i32 + 4, Obj::Pawn(wx as i32, wy as i32, hex(0xb08a50), (time * 4.0 + k as f32) as i32 % 2 == 0)));
                }
            } else if !b.built() && b.builders > 0 {
                for k in 0..b.builders.min(2) {
                    let ph = time * 1.3 + k as f32 * 3.0 + b.id as f32;
                    let (wx, wy) = ((b.tx as f32 + ph.sin().abs() * d.w as f32) * T as f32, (b.tz + d.h) as f32 * T as f32 + 1.0);
                    list.push((wy as i32 + 4, Obj::Pawn(wx as i32, wy as i32, hex(0x8a8aa0), (time * 5.0) as i32 % 2 == 0)));
                }
            }
        }
        for (i, h) in town.hushes.iter().enumerate() {
            list.push(((h.pos.y * T as f32) as i32 + 4, Obj::Hush(i)));
        }
        list.sort_by_key(|(k, _)| *k);
        let (top, bot) = (VIEW_Y, VIEW_Y + VIEW_H);
        for (_, o) in list {
            match o {
                Obj::Tree(tx, tz) => {
                    let (sx, sy) = (tx * T - cam.0, tz * T - cam.1 + VIEW_Y);
                    let h = hash2(tx, tz, 3);
                    let j = ((h * 3.0) as i32) - 1;
                    let mut pen = Pen::new(c, sx + j, sy + ((h * 17.0) as i32 % 3), top, bot);
                    pen.rect(3, 5, 2, 3, hex(0x4a3020));
                    let g1 = hex(0x2f6a3a);
                    let g2 = hex(0x3f8a48);
                    pen.hl(0, 5, 8, shade(g1, 0.8));
                    pen.hl(1, 4, 6, g1);
                    pen.hl(1, 3, 6, g2);
                    pen.hl(2, 2, 4, g1);
                    pen.hl(2, 1, 4, g2);
                    pen.hl(3, 0, 2, g1);
                    pen.px(3, -1, g2);
                }
                Obj::Boulder(tx, tz) => {
                    let (sx, sy) = (tx * T - cam.0, tz * T - cam.1 + VIEW_Y);
                    let h = hash2(tx, tz, 8);
                    let mut pen = Pen::new(c, sx, sy, top, bot);
                    let (bx, by) = (1 + (h * 3.0) as i32, 2 + ((h * 9.0) as i32 % 3));
                    pen.rect(bx, by + 1, 5, 4, hex(0x8a8480));
                    pen.hl(bx + 1, by, 3, hex(0xb4b0a8));
                    pen.hl(bx, by + 4, 5, hex(0x5a5650));
                    pen.px(bx + 1, by + 1, hex(0xc8c4bc));
                }
                Obj::Crystal(tx, tz) => {
                    let (sx, sy) = (tx * T - cam.0, tz * T - cam.1 + VIEW_Y);
                    let h = hash2(tx, tz, 21);
                    if h > 0.45 {
                        let mut pen = Pen::new(c, sx, sy, top, bot);
                        let bx = 1 + (h * 4.0) as i32;
                        pen.rect(bx, 2, 2, 5, hex(0x48b8d8));
                        pen.px(bx, 1, hex(0xa8f0ff));
                        pen.rect(bx + 2, 4, 1, 3, hex(0x2a88a8));
                    }
                }
                Obj::Rubble(tx, tz) => {
                    let (sx, sy) = (tx * T - cam.0, tz * T - cam.1 + VIEW_Y);
                    let h = hash2(tx, tz, 31);
                    let mut pen = Pen::new(c, sx, sy, top, bot);
                    pen.rect(1 + (h * 3.0) as i32, 3, 4, 3, hex(0x8a6a5a));
                    pen.hl(1 + (h * 3.0) as i32, 2, 2, hex(0xa88a78));
                    pen.rect(5, 6, 2, 1, hex(0x5a4a40));
                }
                Obj::Landmark(i) => {
                    let l = town.map.landmarks[i];
                    let (sx, sy) = (l.tx as i32 * T - cam.0, l.tz as i32 * T - cam.1 + VIEW_Y);
                    let mut pen = Pen::new(c, sx, sy, top, bot);
                    sprites::landmark(&mut pen, l.kind, time);
                }
                Obj::Building(i) => {
                    let b = &town.buildings[i];
                    let (sx, sy) = (b.tx * T - cam.0, b.tz * T - cam.1 + VIEW_Y);
                    let mut pen = Pen::new(c, sx, sy, top, bot);
                    sprites::building(&mut pen, b.kind, b.progress.min(1.0), time, b.workers > 0);
                    if b.built() && b.hp < max_hp(b.kind) * 0.5 {
                        // Damaged: a dark crack.
                        pen.vl(2, 4, 5, hex(0x120a06));
                    }
                }
                Obj::Hush(i) => {
                    let h = &town.hushes[i];
                    let shape = shape_of(h.kind);
                    let (sx, sy) = ((h.pos.x * T as f32) as i32 - cam.0 - 3, (h.pos.y * T as f32) as i32 - cam.1 + VIEW_Y - 8);
                    let mut pen = Pen::new(c, sx, sy, top, bot);
                    sprites::hush_body(&mut pen, shape, time, h.seed, h.hit < 0.15);
                }
                Obj::Pawn(wx, wy, col, step) => {
                    let mut pen = Pen::new(c, wx - cam.0, wy - cam.1 + VIEW_Y - 4, top, bot);
                    sprites::pawn(&mut pen, col, step);
                }
            }
        }
    }

    /// Light -> colour: dithered brightness steps tinted amber or lumen blue.
    fn light_pass(&mut self, c: &mut PixelCanvas, town: &Town, cam: (i32, i32), time: f32) {
        let bw = (VIEW_W / 2) as usize;
        let bh = (VIEW_H / 2) as usize;
        self.blocks.resize(bw * bh, (0.0, 0.0));
        let ramp = town.dim_ramp();
        for by in 0..bh {
            for bx in 0..bw {
                let wx = (bx as i32 * 2 + cam.0 + 1) as f32 / T as f32;
                let wz = (by as i32 * 2 + cam.1 + 1) as f32 / T as f32;
                let l = town.light.sample(wx, wz);
                let tint = town.light.tint_at(wx, wz);
                self.blocks[by * bw + bx] = (l, tint);
            }
        }
        let frame = (time * 8.0) as i32;
        let steps = 6.0;
        let amber = amber_color();
        let lumen = lumen_color();
        for sy in 0..VIEW_H {
            let wy = sy + cam.1;
            let tz = wy.div_euclid(T);
            for sx in 0..VIEW_W {
                let wx = sx + cam.0;
                let Some(px) = c.get(sx, sy + VIEW_Y) else { continue };
                let (l, tint) = self.blocks[(sy / 2) as usize * bw + (sx / 2) as usize];
                let tx = wx.div_euclid(T);
                let b = BAYER[(sy & 3) as usize][(sx & 3) as usize] / 16.0;
                let boosted = (l * 1.6).min(1.0).powf(0.8);
                let q = ((boosted * steps + b - 0.5).floor() / steps).clamp(0.0, 1.0);
                let explored = tx >= 0 && tz >= 0 && town.is_explored(tx, tz);
                let out = if q > 0.0 {
                    let lc = lerp3(amber, lumen, tint.clamp(0.0, 1.0));
                    [px[0] as f32 * lc[0] * q, px[1] as f32 * lc[1] * q, px[2] as f32 * lc[2] * q]
                } else if explored {
                    // Memory: the shape of the place, in cold blue-black.
                    let v = 1.0 + ramp * 0.6;
                    [px[0] as f32 * 0.10 * v, px[1] as f32 * 0.115, px[2] as f32 * 0.20 * v + 2.0 * ramp]
                } else if ramp > 0.0 && hash2(sx + frame * 7, sy, 90) < 0.0035 * ramp {
                    [40.0, 24.0, 70.0]
                } else {
                    [0.0, 0.0, 0.0]
                };
                c.set(sx, sy + VIEW_Y, [out[0].min(255.0) as u8, out[1].min(255.0) as u8, out[2].min(255.0) as u8, 255]);
            }
        }
    }

    /// Things that make their own light: flames, windows, eyes, cracks.
    fn emissive(&self, c: &mut PixelCanvas, town: &Town, cam: (i32, i32), time: f32) {
        let on_screen = |x: i32, y: i32, m: i32| x >= -m && x < VIEW_W + m && y >= VIEW_Y - m && y < VIEW_Y + VIEW_H + m;
        let tile = |tx: i32, tz: i32| (tx * T - cam.0, tz * T - cam.1 + VIEW_Y);
        let amber = hex(0xffc060);
        // Fissures and the Throat breathe violet, even where nothing is lit.
        let breathe = 0.55 + 0.45 * (time * 1.6).sin();
        for &(fx, fz) in &town.map.fissures {
            if town.is_explored(fx as i32, fz as i32) {
                let (sx, sy) = tile(fx as i32, fz as i32);
                if on_screen(sx, sy, 16) {
                    glow(c, sx + 4, sy + 4, 9, [90, 50, 160], 0.35 * breathe + 0.25 * town.dim_ramp());
                }
            }
        }
        {
            let (tx, tz) = town.map.throat;
            let (sx, sy) = tile(tx as i32, tz as i32);
            if on_screen(sx, sy, 40) && town.is_explored(tx as i32, tz as i32) {
                glow(c, sx + 4, sy + 4, 26, [90, 50, 170], 0.22 + 0.18 * breathe + 0.2 * town.dim_ramp());
            }
        }
        // Lumen seams gleam where they have been seen.
        let (x0, z0, x1, z1) = Self::visible_tiles(cam);
        for tz in z0..=z1 {
            for tx in x0..=x1 {
                if town.map.at(tx as usize, tz as usize) == Ground::Lumen && town.is_explored(tx, tz) {
                    let h = hash2(tx, tz, 21);
                    if h > 0.45 {
                        let (sx, sy) = tile(tx, tz);
                        let tw = 0.5 + 0.5 * (time * 2.0 + h * 40.0).sin();
                        if on_screen(sx, sy, 8) {
                            c.blend = BlendMode::Additive;
                            c.set(sx + 1 + (h * 4.0) as i32, sy + 1, [60, (140.0 * tw) as u8, (190.0 * tw) as u8, 255]);
                            c.blend = BlendMode::Replace;
                        }
                    }
                }
            }
        }
        for b in &town.buildings {
            let d = def(b.kind);
            let (sx, sy) = tile(b.tx, b.tz);
            let (w, h) = (d.w * T, d.h * T);
            if !on_screen(sx, sy, 40) {
                continue;
            }
            if !b.built() {
                // A builder's candle.
                if b.progress > 0.0 {
                    px(c, sx + w / 2, sy + h - 6, amber);
                }
                continue;
            }
            let flick = 0.8 + 0.2 * (time * 9.0 + b.id as f32 * 1.7).sin();
            match b.kind {
                Kind::Lamp | Kind::Lantern | Kind::Beacon => {
                    let top = match b.kind {
                        Kind::Lamp => (sx + 4, sy + 2),
                        Kind::Lantern => (sx + 4, sy + 1),
                        _ => (sx + 8, sy - 1),
                    };
                    if b.glow > 0.05 {
                        let lum = b.fuel_kind == Res::Lumen && b.kind != Kind::Lamp;
                        let col = if lum || b.kind == Kind::Beacon { [120, 220, 255] } else { [255, 170, 70] };
                        let r = if b.kind == Kind::Beacon { 14 } else { 7 };
                        glow(c, top.0, top.1, r, col, 0.55 * b.glow * flick);
                        px(c, top.0, top.1, if lum { hex(0xe8fcff) } else { hex(0xfff0c0) });
                        if b.kind != Kind::Lamp {
                            px(c, top.0 + 1, top.1, if lum { hex(0xa8f0ff) } else { amber });
                        }
                    } else if b.built() {
                        // A snuffed lamp: a cold ember so you can find it in the dark.
                        if (time * 1.2).fract() < 0.2 {
                            px(c, top.0, top.1, hex(0x6a3a8a));
                        }
                    }
                }
                Kind::Hearth => {
                    glow(c, sx + 12, sy + 20, 14, [255, 150, 60], 0.5 * flick);
                    c.fill_rect(sx + 10, sy + 16, 4, 7, hex(0xffb050));
                    c.fill_rect(sx + 11, sy + 18, 2, 5, hex(0xfff0a0));
                    c.set(sx + 3, sy + 14, amber);
                    c.set(sx + 4, sy + 14, amber);
                    c.set(sx + 18, sy + 14, amber);
                    c.set(sx + 19, sy + 14, amber);
                    // Chimney smoke.
                    for k in 0..4 {
                        let y = sy - 4 - k * 3;
                        let x = sx + 4 + ((time * 0.8 + k as f32).sin() * 2.0) as i32;
                        c.set(x, y, hex(0x504038));
                    }
                }
                k if k.beds() > 0 && b.residents > 0 => {
                    let lit = if k == Kind::Cabin { [(3, 11), (12, 11)] } else { [(3, 8), (3, 14)] };
                    for (wx, wy) in lit {
                        c.fill_rect(sx + wx, sy + wy, 2, 2, amber);
                    }
                    glow(c, sx + w / 2, sy + h / 2 + 2, 8, [255, 160, 60], 0.18);
                }
                Kind::Tavern => {
                    c.fill_rect(sx + 2, sy + 11, 2, 2, amber);
                    c.fill_rect(sx + 12, sy + 11, 2, 2, amber);
                    glow(c, sx + 8, sy + 12, 10, [255, 160, 60], 0.3 * flick);
                }
                Kind::Smelter | Kind::Foundry if b.workers > 0 => {
                    let (fx, fy, fw, fh) = if b.kind == Kind::Smelter { (5, 10, 5, 5) } else { (8, 15, 8, 9) };
                    c.fill_rect(sx + fx, sy + fy, fw, fh, hex(0xff7a30));
                    c.fill_rect(sx + fx + 1, sy + fy + 2, fw - 2, fh - 3, hex(0xffd070));
                    glow(c, sx + fx + fw / 2, sy + fy + fh / 2, 12, [255, 110, 40], 0.45 * flick);
                }
                Kind::LumenShaft => {
                    glow(c, sx + 8, sy + 8, 11, [90, 220, 255], if b.workers > 0 { 0.4 } else { 0.18 });
                }
                Kind::Chapel => {
                    c.fill_rect(sx + 7, sy + 12, 2, 3, amber);
                    glow(c, sx + 8, sy + 13, 9, [255, 190, 100], 0.25);
                }
                Kind::NamesWall => {
                    for x in (2..w - 1).step_by(3) {
                        c.set(sx + x, sy + 4, hex(0xffd060));
                    }
                }
                Kind::Searchlight => {
                    if b.workers > 0 && town.dim_ramp() > 0.0 && town.stock.get(Res::Lumen) > 0.2 {
                        glow(c, sx + 4, sy + 2, 12, [150, 230, 255], 0.5);
                    }
                }
                Kind::WatchPost => {
                    if b.workers > 0 {
                        glow(c, sx + 4, sy - 3, 5, [255, 170, 80], 0.4 * flick);
                    }
                }
                Kind::RadioMast => {
                    if (time * 1.5).fract() < 0.3 {
                        glow(c, sx + 3, sy - 15, 5, [255, 70, 50], 0.7);
                    }
                }
                _ => {}
            }
        }
        // Eyes in the dark.
        for h in &town.hushes {
            let shape = shape_of(h.kind);
            let (sx, sy) = ((h.pos.x * T as f32) as i32 - cam.0 - 3, (h.pos.y * T as f32) as i32 - cam.1 + VIEW_Y - 8);
            if !on_screen(sx, sy, 20) {
                continue;
            }
            let blink = ((time * 0.8 + h.seed).sin() > 0.93) as i32;
            let col = if h.attacking.is_some() { hex(0xff6a50) } else { hex(0xe8d8ff) };
            for (ex, ey) in sprites::hush_eyes(shape, time, h.seed) {
                if blink == 0 {
                    c.set(sx + ex, sy + ey + 1, col);
                }
            }
            if shape == Shape::Shrieker {
                glow(c, sx + 3, sy + 2, 10, [90, 40, 160], 0.35);
            }
        }
        // Flares.
        let _ = Vec2::ZERO;
    }
}

pub fn shape_of(k: HushKind) -> Shape {
    match k {
        HushKind::Walker => Shape::Walker,
        HushKind::Crawler => Shape::Crawler,
        HushKind::Shrieker => Shape::Shrieker,
        HushKind::Hulk => Shape::Hulk,
    }
}

fn px(c: &mut PixelCanvas, x: i32, y: i32, col: Color) {
    if y >= VIEW_Y && y < VIEW_Y + VIEW_H {
        c.set(x, y, col);
    }
}

/// Soft additive glow.
pub fn glow(c: &mut PixelCanvas, cx: i32, cy: i32, r: i32, col: [u8; 3], strength: f32) {
    let old = c.blend;
    c.blend = BlendMode::Additive;
    for j in -r..=r {
        let y = cy + j;
        if y < VIEW_Y || y >= VIEW_Y + VIEW_H {
            continue;
        }
        for i in -r..=r {
            let d = ((i * i + j * j) as f32).sqrt() / r as f32;
            if d >= 1.0 {
                continue;
            }
            let a = (1.0 - d).powi(2) * strength;
            // Dither the glow edge to stay in the bit style.
            let bay = BAYER[(y & 3) as usize][((cx + i) & 3) as usize] / 16.0;
            if a * 4.0 < bay * 0.6 {
                continue;
            }
            c.set(cx + i, y, [col[0], col[1], col[2], (a * 255.0).min(255.0) as u8]);
        }
    }
    c.blend = old;
}
