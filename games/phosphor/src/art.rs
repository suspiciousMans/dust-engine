//! Pixel art for VESPER-7 and the people who call it: the lighthouse, the
//! station cutaway, portraits, vignettes for the endings, and frame ornaments.
//! Everything is drawn from primitives in the four greens (amber only on Mara),
//! so it needs no assets and keeps the console's look.

use dust_engine::pixel::PixelCanvas;

use crate::kit::Rect;
use crate::palette::*;

fn hash(a: i32, b: i32) -> u32 {
    let mut x = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^ (x >> 13)
}

/// A checkerboard fill: reads as a mid-tone between `col` and black.
pub fn dither(c: &mut PixelCanvas, r: Rect, col: dust_engine::pixel::Color) {
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            if (x + y) % 2 == 0 {
                c.set(x, y, col);
            }
        }
    }
}

/// A scatter of stars in `r`, a few of them twinkling.
pub fn stars(c: &mut PixelCanvas, r: Rect, n: i32, time: f32, seed: i32) {
    for i in 0..n {
        let h = hash(i, seed);
        let x = r.x + (h % r.w.max(1) as u32) as i32;
        let y = r.y + ((h >> 10) % r.h.max(1) as u32) as i32;
        let tw = (time * (0.7 + (h % 5) as f32 * 0.2) + i as f32).sin() > 0.85;
        c.set(
            x,
            y,
            if tw {
                BRIGHT
            } else if h % 4 == 0 {
                MID
            } else {
                DIM
            },
        );
    }
}

const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/// A cone of light from (x, y) along `angle` (radians, 0 = right, y down),
/// `spread` wide: ordered-dither halftone, dense at the lamp, fading out.
pub fn beam(c: &mut PixelCanvas, x: i32, y: i32, angle: f32, len: i32, spread: f32, clip: Rect) {
    let half = spread / 2.0;
    let (x0, x1) = ((x - len).max(clip.x), (x + len).min(clip.right()));
    let (y0, y1) = ((y - len).max(clip.y), (y + len).min(clip.bottom()));
    for py in y0..y1 {
        for px in x0..x1 {
            let (dx, dy) = ((px - x) as f32, (py - y) as f32);
            let d = (dx * dx + dy * dy).sqrt();
            if !(3.0..len as f32).contains(&d) {
                continue;
            }
            let mut diff = dy.atan2(dx) - angle;
            while diff > std::f32::consts::PI {
                diff -= std::f32::consts::TAU;
            }
            while diff < -std::f32::consts::PI {
                diff += std::f32::consts::TAU;
            }
            let edge = diff.abs() / half;
            if edge > 1.0 {
                continue;
            }
            let t = d / len as f32;
            let intensity = (1.0 - t).powf(0.9) * (1.0 - edge * edge * 0.85) * 1.15;
            let thr = (BAYER[((py & 3) * 4 + (px & 3)) as usize] as f32 + 0.5) / 16.0;
            if intensity > thr {
                c.set(
                    px,
                    py,
                    if intensity > 0.7 {
                        BRIGHT
                    } else if intensity > 0.38 {
                        MID
                    } else {
                        DIM
                    },
                );
            }
        }
    }
}

/// The lighthouse: banded tower on a rock, glowing lantern, gallery rail.
/// `base` is the centre of its foot; `h` its height to the lantern top.
/// Returns the lantern centre, for aiming a beam.
pub fn lighthouse(c: &mut PixelCanvas, base_x: i32, base_y: i32, h: i32, time: f32) -> (i32, i32) {
    let small = h < 48;
    let w0 = (h * 3 / 14).max(if small { 5 } else { 8 }); // half width at the foot
    let w1 = (w0 * 11 / 20).max(if small { 3 } else { 5 }); // half width under the gallery
    // Rock, cottage and sea shrink with the tower when it is small.
    let sc = |v: i32| if small { (v + 1) / 2 } else { v };
    let top = base_y - h; // top of the finial
    // Small lighthouses (vignettes) get a compact lantern, rail and dome so the
    // tower keeps most of the height instead of reading as a lantern on a rock.
    let lamp_h = if small { 4 } else { (h / 8).max(7) };
    let rail = if small { 3 } else { 5 };
    let dome_k = |v: i32| if small { (v * 5 + 4) / 8 } else { v };
    let gal_y = top + dome_k(8) + rail + lamp_h; // gallery floor
    let tower_h = base_y - gal_y;
    // Gently concave profile: wider near the rock, slim at the top.
    let half_at = |y: i32| -> i32 {
        let t = ((base_y - y) as f32 / tower_h as f32).clamp(0.0, 1.0);
        w1 + ((w0 - w1) as f32 * (1.0 - t).powf(1.35)).round() as i32
    };

    // Sea: faint horizon lines either side, shimmer under the rock.
    for k in 0..5 {
        let y = base_y + 1 + k * 2;
        let off = ((time * 6.0) as i32 + k * 7) % 14;
        let mut x = base_x - w0 - 58 + off;
        while x < base_x + w0 + 70 {
            c.hline(x, x + 4 - k % 2, y, if k < 2 { MID } else { DIM });
            x += 14;
        }
    }
    // Rock: jagged mass with strata and a lit top edge.
    let rock: Vec<(i32, i32)> = vec![
        (base_x - w0 - sc(20), base_y + sc(6)),
        (base_x - w0 - sc(15), base_y + sc(1)),
        (base_x - w0 - sc(8), base_y - sc(3)),
        (base_x - w0 - sc(2), base_y - sc(7)),
        (base_x - w0 + sc(5), base_y - sc(8)),
        (base_x + w0 - sc(4), base_y - sc(8)),
        (base_x + w0 + sc(2), base_y - sc(5)),
        (base_x + w0 + sc(9), base_y - sc(6)),
        (base_x + w0 + sc(26), base_y - sc(6)),
        (base_x + w0 + sc(29), base_y - sc(1)),
        (base_x + w0 + sc(32), base_y + sc(6)),
    ];
    c.polygon(&rock, DIM);
    for (i, p) in rock.windows(2).enumerate() {
        if i > 0 && i < rock.len() - 2 {
            c.line(p[0].0, p[0].1, p[1].0, p[1].1, MID);
        }
    }
    if !small {
        for k in 0..3 {
            let y = base_y - 4 + k * 3;
            let x0 = base_x - w0 - 12 + k * 5;
            c.hline(x0, x0 + 9 + k * 4, y, BLACK);
            c.hline(x0 + 14, x0 + 20 + k * 3, y + 1, MID);
            c.hline(base_x + w0 - 4 + k * 3, base_x + w0 + 5 + k * 4, y, BLACK);
        }
        // Foam breathing at the foot of the rock.
        let foam = ((time * 2.0).sin() * 0.5 + 0.5) * 3.0;
        for (x, w) in [(-w0 - 22, 7), (-w0 - 10, 5), (w0 + 14, 8), (w0 + 26, 5)] {
            let f = foam as i32;
            c.hline(base_x + x - f, base_x + x + w + f, base_y + 6, BRIGHT);
        }
    }

    // Keeper's cottage tucked against the rock, one window lit.
    if small {
        let hx = base_x + w0 + 4;
        let hy = base_y - 4;
        c.fill_rect(hx, hy - 6, 9, 6, DIM);
        c.rect(hx, hy - 6, 9, 6, MID);
        c.polygon(&[(hx - 1, hy - 6), (hx + 9, hy - 6), (hx + 4, hy - 10)], MID);
        c.fill_rect(hx + 2, hy - 4, 2, 2, BRIGHT);
    } else {
        let hx = base_x + w0 + 7;
        let hy = base_y - 6;
        c.fill_rect(hx, hy - 9, 15, 9, DIM);
        c.rect(hx, hy - 9, 15, 9, MID);
        c.polygon(&[(hx - 2, hy - 9), (hx + 16, hy - 9), (hx + 7, hy - 15)], MID);
        c.vline(hx + 11, hy - 14, hy - 11, MID);
        c.fill_rect(hx + 3, hy - 6, 3, 3, BRIGHT);
        c.fill_rect(hx + 9, hy - 5, 3, 5, BLACK);
    }

    // Tower: banded, shaded left to right, with a lit right-hand rim.
    let band = if small { 4 } else { (h / 8).max(5) };
    for y in gal_y + 3..base_y - 4 {
        let half = half_at(y);
        let k = (base_y - y) / band;
        let light_band = k % 2 == 0;
        for x in base_x - half..=base_x + half {
            let u = (x - base_x) as f32 / half as f32; // -1 shadow .. +1 lit
            let chk = (x + y) % 2 == 0;
            let col = if light_band {
                if u < -0.35 {
                    if chk { DIM } else { BLACK }
                } else if u < 0.35 {
                    if chk { MID } else { DIM }
                } else {
                    MID
                }
            } else if u < 0.0 {
                BLACK
            } else if u < 0.55 {
                if chk { DIM } else { BLACK }
            } else {
                DIM
            };
            c.set(x, y, col);
        }
        c.set(base_x - half, y, MID);
        c.set(base_x + half, y, BRIGHT);
    }
    // Band seams.
    let mut y = base_y - 4 - band;
    while y > gal_y + 4 {
        let half = half_at(y);
        c.hline(base_x - half, base_x + half, y, MID);
        y -= band;
    }
    // Base plinth and door.
    if small {
        c.fill_rect(base_x - w0 - 1, base_y - 3, 2 * w0 + 3, 2, MID);
        c.fill_rect(base_x - 1, base_y - 6, 3, 3, BLACK);
        c.set(base_x + 1, base_y - 5, BRIGHT);
        let wy = base_y - h / 2;
        c.fill_rect(base_x, wy, 1, 3, BRIGHT);
    } else {
        c.fill_rect(base_x - w0 - 1, base_y - 5, 2 * w0 + 3, 3, MID);
        c.hline(base_x - w0 - 1, base_x + w0 + 1, base_y - 5, BRIGHT);
        c.fill_rect(base_x - 2, base_y - 11, 5, 7, BLACK);
        c.hline(base_x - 1, base_x + 1, base_y - 12, BLACK);
        c.rect(base_x - 3, base_y - 12, 7, 8, MID);
        c.set(base_x + 1, base_y - 8, BRIGHT);
        // Windows: arched slits, the middle one lit.
        for (i, wy) in [base_y - 3 * h / 8, base_y - 5 * h / 8].into_iter().enumerate() {
            let lit = i == 0 || (time * 0.7).sin() > -0.2;
            c.fill_rect(base_x - 1, wy, 2, 4, if lit { BRIGHT } else { BLACK });
            c.rect(base_x - 2, wy - 1, 4, 6, MID);
        }
    }

    // Gallery: corbelled floor, balusters, bright handrail.
    c.fill_rect(base_x - w1 - 5, gal_y, 2 * w1 + 11, 2, MID);
    c.hline(base_x - w1 - 5, base_x + w1 + 5, gal_y, BRIGHT);
    for dx in (-(w1 + 3)..=w1 + 3).step_by(2) {
        c.vline(base_x + dx, gal_y - rail + 1, gal_y - 1, MID);
    }
    c.hline(base_x - w1 - 4, base_x + w1 + 4, gal_y - rail, BRIGHT);
    if !small {
        for k in 0..3 {
            c.hline(base_x - w1 + k * 2, base_x + w1 - k * 2, gal_y + 2 + k, DIM);
        }
    }

    // Lantern room: glass, glow, mullions, dome.
    let lw = w1 - 1;
    let ly = gal_y - rail - lamp_h; // top of the glass
    let pulse = ((time * 3.0).sin() * 0.5 + 0.5) as f32;
    // Halo.
    let cx = base_x;
    let cy = ly + lamp_h / 2;
    for dy in -(lamp_h + 5)..=(lamp_h + 5) {
        for dx in -(lw + 7)..=(lw + 7) {
            let d = ((dx * dx) as f32 / ((lw + 7) * (lw + 7)) as f32)
                + ((dy * dy) as f32 / ((lamp_h + 5) * (lamp_h + 5)) as f32);
            if d < 1.0 && d > 0.45 && (cx + dx + cy + dy) % 3 == 0 && pulse > 0.2 {
                c.set(cx + dx, cy + dy, DIM);
            }
        }
    }
    c.fill_rect(base_x - lw, ly, 2 * lw + 1, lamp_h, if pulse > 0.3 { BRIGHT } else { MID });
    c.fill_rect(base_x - 1, ly + 1, 3, lamp_h - 2, if pulse > 0.3 { BRIGHT } else { BRIGHT });
    c.rect(base_x - lw - 1, ly - 1, 2 * lw + 3, lamp_h + 2, MID);
    for dx in [-lw / 2, lw / 2] {
        c.vline(base_x + dx, ly, ly + lamp_h - 1, BLACK);
    }
    c.vline(base_x, ly, ly + lamp_h - 1, BLACK);
    c.hline(base_x - lw - 2, base_x + lw + 2, ly - 1, BRIGHT);
    // Dome and finial with a little rod.
    let dome: Vec<(i32, i32)> = vec![
        (base_x - lw - 2, ly - dome_k(2)),
        (base_x - lw, ly - dome_k(5)),
        (base_x - lw / 2, ly - dome_k(7)),
        (base_x, ly - dome_k(8)),
        (base_x + lw / 2, ly - dome_k(7)),
        (base_x + lw, ly - dome_k(5)),
        (base_x + lw + 2, ly - dome_k(2)),
    ];
    c.polygon(&dome, MID);
    c.line(base_x + 1, ly - dome_k(7), base_x + lw - 1, ly - dome_k(5), BRIGHT);
    c.vline(base_x, top, ly - dome_k(8), BRIGHT);
    c.set(base_x - 1, top + 1, BRIGHT);
    c.set(base_x + 1, top + 1, BRIGHT);
    (base_x, cy)
}

/// One small ship, nose to the right, with a running light.
pub fn ship(c: &mut PixelCanvas, x: i32, y: i32, time: f32, col: dust_engine::pixel::Color) {
    c.polygon(
        &[(x + 6, y), (x - 4, y - 3), (x - 6, y), (x - 4, y + 3)],
        col,
    );
    c.hline(x - 8, x - 6, y, DIM);
    if (time * 2.0) as i32 % 2 == 0 {
        c.set(x - 1, y - 4, BRIGHT);
    }
}

/// What the station cutaway shows (kept for later screens; the boot screen shows the lighthouse).
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct Cut {
    /// 0..1: how much of the drawing has been laid down (boot reveal).
    pub build: f32,
    pub time: f32,
    /// Beam sweep angle.
    pub sweep: f32,
    /// A ship at the dock.
    pub docked: bool,
    /// The relay room is warm (late-game, once its secret is out).
    pub relay_warm: bool,
}

#[allow(dead_code)]
pub const CUT_W: i32 = 100;
#[allow(dead_code)]
pub const CUT_H: i32 = 90;

/// VESPER-7 in cross-section: beacon tower, hab with reactor, relay room,
/// dish gantry, dock. Designed at 100x90; `at` is its top-left.
#[allow(dead_code)]
pub fn station(c: &mut PixelCanvas, at: (i32, i32), cut: Cut) {
    let (ox, oy) = at;
    let p = |x: i32, y: i32| (ox + x, oy + y);
    let b = cut.build;
    let show = |from: f32, to: f32| ((b - from) / (to - from)).clamp(0.0, 1.0);
    let ground = 78;
    // Ground: a jagged rock line with dithered strata beneath.
    let g = show(0.0, 0.25);
    let gx = (100.0 * g) as i32;
    let mut prev = p(0, ground);
    for x in 1..gx {
        let y = ground + ((x as f32 * 0.37).sin() * 2.0 + (x as f32 * 0.9).sin()) as i32;
        let cur = p(x, y);
        c.line(prev.0, prev.1, cur.0, cur.1, MID);
        prev = cur;
        if x % 2 == 0 {
            c.vline(
                cur.0,
                cur.1 + 2,
                oy + ground + 6 + (hash(x, 3) % 6) as i32,
                DIM,
            );
        }
    }
    // Hab block with windows.
    let hab = show(0.15, 0.5);
    if hab > 0.0 {
        let h = (18.0 * hab) as i32;
        let (x, y) = p(22, ground - h);
        c.rect(x, y, 44, h + 1, MID);
        if hab >= 1.0 {
            for i in 0..4 {
                let lit = ((cut.time * 0.8 + i as f32 * 1.7).sin() > -0.6) as i32;
                c.fill_rect(
                    x + 9 + i * 8,
                    y + 5,
                    4,
                    3,
                    if lit == 1 { BRIGHT } else { DIM },
                );
            }
            // Relay room: the cold end.
            c.vline(x + 14, y, y + 18, DIM);
            for i in 0..3 {
                c.hline(
                    x + 1,
                    x + 13,
                    y + 3 + i * 5,
                    if cut.relay_warm { MID } else { DIM },
                );
            }
            if !cut.relay_warm && (cut.time * 0.7) as i32 % 3 == 0 {
                c.set(x + 5, y + 2, BRIGHT);
            }
        }
    }
    // Reactor dome on the roof.
    let re = show(0.4, 0.6);
    if re > 0.0 {
        let (x, y) = p(52, ground - 18);
        let r = (7.0 * re) as i32;
        c.circle(x, y, r, MID);
        c.hline(x - r, x + r, y, MID);
        if re >= 1.0 {
            let pulse = (cut.time * 2.2).sin() * 0.5 + 0.5;
            c.fill_circle(x, y - 2, 2, if pulse > 0.5 { BRIGHT } else { MID });
        }
    }
    // Dish gantry: mast, rotating dish, signal arcs.
    let di = show(0.55, 0.8);
    if di > 0.0 {
        let (mx, my) = p(32, ground - 18);
        let top = my - (14.0 * di) as i32;
        c.vline(mx, top, my, MID);
        c.line(mx - 3, my, mx, top + 4, DIM);
        c.line(mx + 3, my, mx, top + 4, DIM);
        if di >= 1.0 {
            let a = -1.2 + (cut.time * 0.5).sin() * 0.5;
            let (dx, dy) = ((a.cos() * 7.0) as i32, (a.sin() * 7.0) as i32);
            // Dish: a short thick arc across the mast tip, facing along `a`.
            let (nx, ny) = (-dy, dx);
            c.line(mx - nx / 2, top - ny / 2, mx + nx / 2, top + ny / 2, BRIGHT);
            c.line(
                mx - nx / 2,
                top - ny / 2,
                mx - nx / 2 + dx / 2,
                top - ny / 2 + dy / 2,
                MID,
            );
            c.line(
                mx + nx / 2,
                top + ny / 2,
                mx + nx / 2 + dx / 2,
                top + ny / 2 + dy / 2,
                MID,
            );
            c.set(mx + dx, top + dy, BRIGHT);
            for k in 1..=2 {
                let rr = 5 + k * 5 + ((cut.time * 6.0) as i32 % 5);
                if rr < 20 {
                    c.set(
                        mx + (a.cos() * rr as f32) as i32,
                        top + (a.sin() * rr as f32) as i32,
                        DIM,
                    );
                }
            }
        }
    }
    // Dock: platform, arm, a ship.
    let dk = show(0.7, 0.9);
    if dk > 0.0 {
        let (x, y) = p(0, ground - 4);
        let w = (19.0 * dk) as i32;
        c.hline(x, x + w, y, MID);
        c.vline(x + 2, y, y + 4, DIM);
        c.vline(x + 16, y, y + 4, DIM);
        c.line(x + 19, y, x + 22, y + 2, MID);
        if cut.docked && dk >= 1.0 {
            ship(c, x + 9, y - 4, cut.time, BRIGHT);
        }
    }
    // The tower and its beam, last, so it reads over everything.
    let tw = show(0.8, 1.0);
    if tw > 0.0 {
        let h = (58.0 * tw) as i32;
        let (bx, by) = p(80, ground);
        let (lx, ly) = lighthouse_small(c, bx, by, h, cut.time);
        if tw >= 1.0 {
            let clip = Rect::new(ox, oy, CUT_W, CUT_H - 6);
            beam(
                c,
                lx,
                ly,
                std::f32::consts::PI + cut.sweep.sin() * 0.35,
                62,
                0.5,
                clip,
            );
        }
    }
    stars(c, Rect::new(ox, oy, CUT_W, 40), 16, cut.time, 7);
}

/// A narrow lighthouse that fits the cutaway's tower slot.
fn lighthouse_small(c: &mut PixelCanvas, bx: i32, by: i32, h: i32, time: f32) -> (i32, i32) {
    if h < 16 {
        c.vline(bx, by - h, by, MID);
        return (bx, by - h);
    }
    lighthouse(c, bx, by, h, time)
}

/// A frame ornament: corner brackets with a diamond, laid over a panel's border.
pub fn ornate(c: &mut PixelCanvas, r: Rect, col: dust_engine::pixel::Color) {
    for (x, dx) in [(r.x - 2, 1), (r.right() + 1, -1)] {
        for (y, dy) in [(r.y - 2, 1), (r.bottom() + 1, -1)] {
            c.hline(x, x + dx * 6, y, col);
            c.vline(x, y, y + dy * 6, col);
            c.set(x + dx * 3, y + dy * 3, col);
            c.set(x + dx * 2, y + dy * 2, DIM);
        }
    }
    // A small diamond centred on each long edge.
    let mid = r.x + r.w / 2;
    for y in [r.y, r.bottom() - 1] {
        c.set(mid, y, col);
        c.set(mid - 1, y, col);
        c.set(mid + 1, y, col);
    }
}

/// Who a message or portrait is from, by sender name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Varga,
    Anselm,
    Dez,
    Mara,
    Hale,
    Orrin,
    Kestrel,
    Ch9,
    Dish,
    Ring,
    Vesper,
}

impl Who {
    pub fn from_sender(s: &str) -> Who {
        match s {
            "DIR. VARGA" => Who::Varga,
            "A. OYELARAN" => Who::Anselm,
            "DEZ-9" => Who::Dez,
            "WREN-4" => Who::Mara,
            "HALE-2" => Who::Hale,
            "ORRIN-5" => Who::Orrin,
            "KESTREL-3" => Who::Kestrel,
            "CH 9" => Who::Ch9,
            "DISH" => Who::Dish,
            "RING UPLINK" => Who::Ring,
            _ => Who::Vesper,
        }
    }
}

pub const PORTRAIT_W: i32 = 20;
#[allow(dead_code)]
pub const PORTRAIT_H: i32 = 19;

fn arc(
    c: &mut PixelCanvas,
    cx: i32,
    cy: i32,
    r: f32,
    a0: f32,
    a1: f32,
    col: dust_engine::pixel::Color,
) {
    let n = (r * 6.0) as i32;
    for i in 0..=n {
        let a = a0 + (a1 - a0) * i as f32 / n as f32;
        c.set(
            cx + (a.cos() * r).round() as i32,
            cy + (a.sin() * r).round() as i32,
            col,
        );
    }
}

fn helmet(c: &mut PixelCanvas, x: i32, y: i32, time: f32, who: Who) {
    use std::f32::consts::PI;
    // Shoulders, neck ring, a domed helmet shell and its visor.
    c.polygon(
        &[
            (x + 0, y + 18),
            (x + 3, y + 14),
            (x + 17, y + 14),
            (x + 20, y + 18),
        ],
        MID,
    );
    c.hline(x + 6, x + 14, y + 15, DIM);
    arc(c, x + 10, y + 9, 8.0, PI, 2.0 * PI, MID);
    c.vline(x + 2, y + 9, y + 12, MID);
    c.vline(x + 18, y + 9, y + 12, MID);
    c.line(x + 2, y + 12, x + 5, y + 14, MID);
    c.line(x + 18, y + 12, x + 15, y + 14, MID);
    c.hline(x + 5, x + 15, y + 14, MID);
    let v = Rect::new(x + 4, y + 6, 12, 6);
    c.fill_rect(v.x, v.y, v.w, v.h, DIM);
    c.rect(v.x, v.y, v.w, v.h, BRIGHT);
    for (px, py) in [(v.x, v.y), (v.right() - 1, v.y)] {
        c.set(px, py, BLACK);
    }
    match who {
        Who::Dez => {
            // An echo: the visor is static, and the face behind it is not quite there.
            for yy in v.y + 1..v.bottom() - 1 {
                for xx in v.x + 1..v.right() - 1 {
                    let n = hash(xx + (time * 8.0) as i32, yy) % 5;
                    if n == 0 {
                        c.set(xx, yy, BRIGHT);
                    } else if n == 1 {
                        c.set(xx, yy, MID);
                    }
                }
            }
        }
        Who::Mara => {
            c.hline(v.x + 2, v.right() - 3, v.y + 2, AMBER);
            c.hline(v.x + 2, v.x + 5, v.y + 4, MID);
        }
        _ => {
            c.hline(v.x + 2, v.x + 5, v.y + 1, BRIGHT);
            c.set(v.x + 8, v.y + 3, MID);
        }
    }
    match who {
        Who::Hale => {
            c.vline(x + 10, y + 1, y + 5, BRIGHT);
            c.vline(x + 9, y + 1, y + 5, BRIGHT);
        }
        Who::Orrin => {
            c.vline(x + 15, y - 2, y + 3, MID);
            c.set(x + 15, y - 3, BRIGHT);
        }
        Who::Kestrel => {
            c.hline(x + 6, x + 14, y + 2, BRIGHT);
            c.hline(x + 5, x + 15, y + 4, MID);
        }
        Who::Dez => {
            c.line(x + 12, y + 1, x + 14, y + 6, DIM);
        }
        _ => {
            c.hline(x + 8, x + 12, y + 2, MID);
        }
    }
}

/// A 20x19 portrait or icon with its top-left at (x, y).
pub fn portrait(c: &mut PixelCanvas, x: i32, y: i32, who: Who, time: f32) {
    match who {
        Who::Dez | Who::Mara | Who::Hale | Who::Orrin | Who::Kestrel => helmet(c, x, y, time, who),
        Who::Varga => {
            // Swept hair, a long face, a high collar with rank bars.
            c.polygon(
                &[
                    (x + 2, y + 18),
                    (x + 4, y + 14),
                    (x + 16, y + 14),
                    (x + 18, y + 18),
                ],
                MID,
            );
            c.vline(x + 9, y + 14, y + 18, DIM);
            c.vline(x + 10, y + 14, y + 18, DIM);
            c.fill_rect(x + 4, y + 15, 2, 1, BRIGHT);
            c.fill_rect(x + 14, y + 15, 2, 1, BRIGHT);
            c.rect(x + 6, y + 3, 8, 11, MID);
            c.fill_rect(x + 5, y + 1, 10, 4, MID);
            c.line(x + 5, y + 5, x + 7, y + 1, BLACK);
            c.hline(x + 7, x + 9, y + 7, BRIGHT);
            c.hline(x + 11, x + 13, y + 7, BRIGHT);
            c.hline(x + 8, x + 11, y + 11, MID);
            c.hline(x + 6, x + 14, y + 13, DIM);
        }
        Who::Anselm => {
            // A flat cap, glasses, a beard that fades to dither.
            c.polygon(
                &[
                    (x + 2, y + 18),
                    (x + 4, y + 15),
                    (x + 16, y + 15),
                    (x + 18, y + 18),
                ],
                MID,
            );
            c.rect(x + 6, y + 4, 8, 11, MID);
            c.fill_rect(x + 4, y + 1, 12, 3, MID);
            c.hline(x + 3, x + 17, y + 4, BRIGHT);
            c.rect(x + 6, y + 7, 3, 2, BRIGHT);
            c.rect(x + 11, y + 7, 3, 2, BRIGHT);
            c.hline(x + 9, x + 10, y + 8, MID);
            dither(c, Rect::new(x + 6, y + 10, 8, 5), BRIGHT);
        }
        Who::Ch9 => {
            c.rect(x + 1, y + 2, 18, 15, DIM);
            let mut prev = (x + 2, y + 9);
            for i in 1..17 {
                let amp = ((time * 6.0 + i as f32 * 0.9).sin()
                    * 5.0
                    * (1.0 - ((i - 8) as f32 / 9.0).powi(2))) as i32;
                let cur = (x + 2 + i, y + 9 + amp);
                c.line(prev.0, prev.1, cur.0, cur.1, BRIGHT);
                prev = cur;
            }
            c.hline(x + 2, x + 17, y + 9, DIM);
        }
        Who::Dish => {
            c.vline(x + 10, y + 9, y + 17, MID);
            c.hline(x + 6, x + 14, y + 17, MID);
            c.line(x + 3, y + 3, x + 12, y + 9, BRIGHT);
            c.line(x + 3, y + 3, x + 4, y + 9, MID);
            c.line(x + 4, y + 9, x + 12, y + 9, MID);
            for k in 0..3 {
                let r = 3 + k * 3 + (time * 4.0) as i32 % 3;
                if r < 12 {
                    c.set(
                        x + 13 + r / 2,
                        y + 4 - r / 3,
                        if k == 0 { BRIGHT } else { DIM },
                    );
                }
            }
        }
        Who::Ring => {
            // A lattice mast: the Authority's uplink.
            c.vline(x + 10, y + 1, y + 17, MID);
            for i in 0..4 {
                let w = 2 + i * 2;
                let yy = y + 4 + i * 4;
                c.line(x + 10 - w, yy + 4, x + 10, yy, DIM);
                c.line(x + 10 + w, yy + 4, x + 10, yy, DIM);
                c.hline(x + 10 - w, x + 10 + w, yy + 4, MID);
            }
            c.set(
                x + 10,
                y,
                if (time * 2.0) as i32 % 2 == 0 {
                    BRIGHT
                } else {
                    DIM
                },
            );
        }
        Who::Vesper => {
            let (bx, by) = (x + 10, y + 18);
            c.polygon(
                &[
                    (bx - 4, by),
                    (bx - 2, by - 12),
                    (bx + 2, by - 12),
                    (bx + 4, by),
                ],
                MID,
            );
            c.fill_rect(bx - 2, by - 15, 5, 3, BRIGHT);
            c.hline(bx - 3, bx + 3, by - 12, BRIGHT);
            c.set(bx, by - 17, MID);
            c.hline(bx - 3, bx + 3, by - 6, DIM);
        }
    }
}

/// A wide banner (about 288x34) for an ending, keyed by its id.
pub fn vignette(out: &mut PixelCanvas, r: Rect, id: &str, time: f32) {
    // Drawn on its own canvas so nothing can spill past the banner.
    let mut tmp = PixelCanvas::new(r.w as u32, r.h as u32);
    let (ox, oy) = (r.x, r.y);
    let r = Rect::new(0, 0, r.w, r.h);
    {
        let c = &mut tmp;
        vignette_inner(c, r, id, time);
    }
    out.blit_scaled(&tmp, 0, 0, r.w, r.h, ox, oy, r.w, r.h);
}

fn vignette_inner(c: &mut PixelCanvas, r: Rect, id: &str, time: f32) {
    let clip = r;
    c.fill_rect(r.x, r.y, r.w, r.h, BLACK);
    stars(c, Rect::new(r.x, r.y, r.w, r.h - 8), 34, time, 3);
    let ground = r.bottom() - 6;
    let ridge = |c: &mut PixelCanvas| {
        let mut prev = (r.x, ground);
        for x in 1..r.w {
            let y = ground + ((x as f32 * 0.21).sin() * 2.0 + (x as f32 * 0.07).sin() * 2.0) as i32;
            c.line(prev.0, prev.1, r.x + x, y, MID);
            prev = (r.x + x, y);
        }
        dither(
            c,
            Rect::new(r.x, ground + 3, r.w, r.bottom() - ground - 3),
            DIM,
        );
    };
    match id {
        "home" => {
            // Dawn behind the lighthouse; the lost cross the dock light in a line, home.
            for k in 0..4 {
                c.circle(
                    r.x + r.w - 40,
                    ground,
                    8 + k * 6,
                    if k == 0 { MID } else { DIM },
                );
            }
            c.fill_rect(r.x, ground + 1, r.w, 1, BLACK);
            let (lx, ly) = lighthouse(c, r.x + 56, ground, 24, time);
            beam(c, lx, ly, -0.1, 120, 0.7, clip);
            for i in 0..9 {
                let t = (time * 0.25 + i as f32 * 0.11).fract();
                let x = r.x + 74 + (t * 190.0) as i32;
                let y = ground - 8 - ((1.0 - t) * 12.0) as i32 + ((i * 3) % 4);
                c.fill_rect(x, y, 2, 2, if t > 0.7 { BRIGHT } else { MID });
                c.hline(x - 6, x - 2, y, DIM);
            }
            ridge(c);
        }
        "clearwater" => {
            // The dish fires: a hard column up the lattice, the belt gone quiet.
            let bx = r.x + r.w / 2;
            c.vline(bx, ground - 18, ground, MID);
            c.line(bx - 9, ground, bx, ground - 16, DIM);
            c.line(bx + 9, ground, bx, ground - 16, DIM);
            c.hline(bx - 6, bx + 6, ground - 8, DIM);
            // The dish itself, tipped straight up.
            c.line(bx - 12, ground - 22, bx - 7, ground - 17, BRIGHT);
            c.line(bx + 12, ground - 22, bx + 7, ground - 17, BRIGHT);
            c.hline(bx - 7, bx + 7, ground - 17, BRIGHT);
            c.line(bx - 12, ground - 22, bx - 12, ground - 24, MID);
            c.line(bx + 12, ground - 22, bx + 12, ground - 24, MID);
            let flick = (time * 14.0) as i32 % 3;
            for y in r.y..ground - 24 {
                let w = 1 + (y - r.y) / 12;
                for k in -w..=w {
                    if (hash(y, flick + k) % 3) != 0 {
                        c.set(bx + k, y, if k.abs() <= w / 2 { BRIGHT } else { MID });
                    }
                }
            }
            let ring = ((time * 0.8).fract() * 26.0) as i32;
            c.circle(bx, ground - 24, ring.max(1), MID);
            // Empty rings where the echoes were.
            for i in 0..7 {
                let x = r.x + 18 + i * 16 + if i > 3 { 110 } else { 0 };
                c.circle(x, ground - 9 - (i % 3) * 3, 2, DIM);
            }
            ridge(c);
        }
        "next_keeper" => {
            // A window, the beacon beyond it, and a new silhouette at the desk.
            let w = Rect::new(r.x + 100, r.y + 3, 88, r.h - 9);
            c.rect(w.x, w.y, w.w, w.h, MID);
            c.vline(w.x + w.w / 2, w.y, w.bottom() - 1, DIM);
            let (lx, ly) = lighthouse(c, w.x + 66, w.bottom() - 2, 22, time);
            beam(c, lx, ly, std::f32::consts::PI + 0.2, 60, 0.6, w.inset(1));
            // The new keeper at the desk, back to us, and a cat who has not decided about them.
            c.fill_circle(w.x + 22, w.bottom() - 14, 4, MID);
            c.polygon(
                &[
                    (w.x + 10, w.bottom() - 1),
                    (w.x + 12, w.bottom() - 9),
                    (w.x + 32, w.bottom() - 9),
                    (w.x + 34, w.bottom() - 1),
                ],
                MID,
            );
            c.hline(w.x + 2, w.x + 40, w.bottom() - 1, BRIGHT);
            c.polygon(
                &[
                    (w.x + 44, w.bottom() - 1),
                    (w.x + 45, w.bottom() - 5),
                    (w.x + 52, w.bottom() - 5),
                    (w.x + 53, w.bottom() - 1),
                ],
                DIM,
            );
            c.set(w.x + 46, w.bottom() - 6, AMBER);
            c.set(w.x + 50, w.bottom() - 6, AMBER);
            ridge(c);
        }
        _ => {
            // The long light: the beam holds steady both ways, the wall of callsigns below.
            let (lx, ly) = lighthouse(c, r.x + r.w / 2, ground, 28, time);
            beam(c, lx, ly, 0.0, 130, 0.5, clip);
            beam(c, lx, ly, std::f32::consts::PI, 130, 0.5, clip);
            for i in 0..40 {
                let x = r.x + 6 + i * 7;
                if (x - lx).abs() > 14 {
                    c.set(
                        x,
                        ground - 3 - (hash(i, 9) % 4) as i32,
                        if i % 3 == 0 { MID } else { DIM },
                    );
                }
            }
            ridge(c);
        }
    }
    c.rect(r.x, r.y, r.w, r.h, DIM);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lit(c: &PixelCanvas) -> usize {
        c.pixels().chunks(4).filter(|p| p[1] > 0).count()
    }

    #[test]
    fn everything_draws_on_a_small_canvas_without_panicking() {
        let mut c = PixelCanvas::new(320, 200);
        lighthouse(&mut c, 160, 190, 60, 0.3);
        station(
            &mut c,
            (10, 10),
            Cut {
                build: 1.0,
                time: 1.0,
                sweep: 0.5,
                docked: true,
                relay_warm: false,
            },
        );
        for who in [
            Who::Varga,
            Who::Anselm,
            Who::Dez,
            Who::Mara,
            Who::Hale,
            Who::Orrin,
            Who::Kestrel,
            Who::Ch9,
            Who::Dish,
            Who::Ring,
            Who::Vesper,
        ] {
            portrait(&mut c, 4, 4, who, 0.7);
        }
        for id in ["home", "clearwater", "next_keeper", "long_light"] {
            vignette(&mut c, Rect::new(16, 8, 288, 34), id, 1.1);
        }
        ornate(&mut c, Rect::new(20, 20, 100, 60), BRIGHT);
        assert!(lit(&c) > 500);
    }

    #[test]
    fn station_builds_up_over_the_boot() {
        let draw = |b: f32| {
            let mut c = PixelCanvas::new(120, 100);
            station(
                &mut c,
                (10, 5),
                Cut {
                    build: b,
                    time: 0.0,
                    sweep: 0.0,
                    docked: false,
                    relay_warm: false,
                },
            );
            lit(&c)
        };
        assert!(draw(0.1) < draw(0.5) && draw(0.5) < draw(1.0));
    }

    #[test]
    fn only_mara_wears_amber() {
        let amber = |who| {
            let mut c = PixelCanvas::new(40, 30);
            portrait(&mut c, 5, 5, who, 0.0);
            c.pixels().chunks(4).any(|p| p[0] > 200 && p[2] < 120)
        };
        assert!(amber(Who::Mara));
        for who in [Who::Varga, Who::Dez, Who::Hale, Who::Anselm, Who::Dish] {
            assert!(!amber(who));
        }
    }

    #[test]
    fn senders_map_to_portraits() {
        assert_eq!(Who::from_sender("WREN-4"), Who::Mara);
        assert_eq!(Who::from_sender("CH 9"), Who::Ch9);
        assert_eq!(Who::from_sender("VESPER-7"), Who::Vesper);
    }
}

/// Dawn over the station, for the report: the beam still turning, a queue of
/// ships tonight brought home (bright) and lost (a dim gap).
pub fn dawn(c: &mut PixelCanvas, r: Rect, time: f32, home: u32, lost: u32) {
    let mut tmp = PixelCanvas::new(r.w as u32, r.h as u32);
    {
        let t = &mut tmp;
        let ground = r.h - 5;
        stars(t, Rect::new(0, 0, r.w, r.h - 10), 14, time, 11);
        for k in 0..3 {
            t.circle(r.w - 26, ground, 6 + k * 5, if k == 0 { MID } else { DIM });
        }
        let (lx, ly) = lighthouse(t, 24, ground, 22, time);
        beam(
            t,
            lx,
            ly,
            -0.2 + (time * 0.6).sin() * 0.25,
            96,
            0.6,
            Rect::new(0, 0, r.w, r.h),
        );
        let mut prev = (0, ground);
        for x in 1..r.w {
            let y = ground + ((x as f32 * 0.3).sin() * 1.5) as i32;
            t.line(prev.0, prev.1, x, y, MID);
            prev = (x, y);
        }
        // One pip per ship: home along the sky, lost as a hollow ring.
        let total = (home + lost).min(18) as i32;
        for i in 0..total {
            let x = 54 + i * 5;
            let y = ground - 12 - (i % 3) * 2;
            if (i as u32) < home.min(18) {
                t.fill_rect(x, y, 2, 2, if i == total - 1 { BRIGHT } else { MID });
            } else {
                t.circle(x, y, 1, DIM);
            }
        }
    }
    c.blit_scaled(&tmp, 0, 0, r.w, r.h, r.x, r.y, r.w, r.h);
}
