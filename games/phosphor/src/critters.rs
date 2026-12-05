//! Hand-built pixel sprites for the things with a bit of life in the booth: the
//! station cat, the mug, and the figure on the cameras. Shaded with ordered
//! dither in the four greens; amber only on the cat's eyes and the mug.

use dust_engine::pixel::{Color, PixelCanvas};

use crate::palette::*;

const BAYER: [i32; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/// True for a fraction `f` (0..1) of pixels, in a fixed ordered pattern.
pub fn dith(x: i32, y: i32, f: f32) -> bool {
    ((BAYER[((y & 3) * 4 + (x & 3)) as usize] as f32 + 0.5) / 16.0) < f
}

/// A shaded ellipse, lit from the upper left: highlight, base, then a shadow
/// that dithers into black on the lower right. A thin rim in `rim` colours.
pub fn lit_ellipse(c: &mut PixelCanvas, cx: i32, cy: i32, rx: i32, ry: i32, base: Color, hi: Color) {
    for y in cy - ry..=cy + ry {
        for x in cx - rx..=cx + rx {
            let nx = (x - cx) as f32 / (rx as f32 + 0.5);
            let ny = (y - cy) as f32 / (ry as f32 + 0.5);
            let d2 = nx * nx + ny * ny;
            if d2 > 1.0 {
                continue;
            }
            // Positive toward the lower right (shadow), negative toward the light.
            let t = nx * 0.5 + ny * 0.85;
            let col = if d2 > 0.78 {
                // Rim: bright where it faces the light, dim in shadow.
                if t < 0.1 {
                    hi
                } else {
                    base
                }
            } else if t > 0.5 {
                if dith(x, y, 0.55) {
                    base
                } else {
                    BLACK
                }
            } else if t > -0.1 {
                base
            } else if t > -0.45 {
                if dith(x, y, 0.5) {
                    hi
                } else {
                    base
                }
            } else {
                hi
            };
            c.set(x, y, col);
        }
    }
}

/// The station cat, loafing on her warm relay box. `(x, y)` is the centre of her
/// back; she is about 44 wide. Her head faces left.
pub struct Cat {
    pub time: f32,
    pub head_up: bool,
    pub purring: bool,
    pub breathe: i32,
}

pub fn cat(c: &mut PixelCanvas, x: i32, y: i32, p: &Cat) {
    let by = y + 8; // the line she sits on
    // Tail first, so the body overlaps its root: a thick curl that flicks.
    let flick = ((p.time * 0.8).sin() * 3.0) as i32;
    let tail = [
        (x + 20, by - 3),
        (x + 25, by - 5),
        (x + 29, by - 8 + flick / 2),
        (x + 31, by - 13 + flick),
        (x + 30, by - 17 + flick),
    ];
    for w in tail.windows(2) {
        c.line(w[0].0, w[0].1, w[1].0, w[1].1, MID);
        c.line(w[0].0, w[0].1 + 1, w[1].0, w[1].1 + 1, DIM);
    }
    c.set(tail[4].0, tail[4].1, BRIGHT);
    c.set(tail[4].0, tail[4].1 - 1, MID);
    // Body: a long loaf and a rounded haunch.
    lit_ellipse(c, x + 4, by - 6 - p.breathe, 19, 8 + p.breathe, DIM, MID);
    lit_ellipse(c, x + 13, by - 4, 9, 7, DIM, MID);
    // Tabby stripes down the back, following the curve.
    for (k, sx) in [-4, 1, 6, 11, 16].iter().enumerate() {
        let top = by - 14 - p.breathe + (k as i32 - 2).abs() / 2 + 2;
        c.line(x + sx, top, x + sx + 1, top + 4, BLACK);
        c.set(x + sx + 1, top + 5, BLACK);
    }
    // Fur flecks on the lit shoulder.
    for (fx, fy) in [(-8, -10), (-5, -12), (-2, -13), (3, -13), (9, -12)] {
        c.set(x + fx, by + fy - p.breathe, BRIGHT);
    }
    // Front paws tucked under the chin, with toe lines.
    c.fill_rect(x - 16, by - 2, 8, 4, DIM);
    c.hline(x - 16, x - 9, by - 2, MID);
    c.vline(x - 13, by, by + 1, BLACK);
    c.vline(x - 11, by, by + 1, BLACK);
    c.fill_rect(x - 8, by - 2, 6, 4, DIM);
    c.hline(x - 8, x - 3, by - 2, MID);
    // Chest tuft.
    c.line(x - 12, by - 6, x - 10, by - 3, BRIGHT);

    // Head.
    let (hx, hy) = (x - 16, by - if p.head_up { 11 } else { 7 });
    // Ears: outer, inner.
    for (ex, flip) in [(hx - 6, -1), (hx + 3, 1)] {
        let tip = (ex + if flip < 0 { 0 } else { 3 }, hy - 11);
        c.polygon(&[(ex, hy - 4), (ex + 4, hy - 4), tip], DIM);
        c.line(ex, hy - 4, tip.0, tip.1, MID);
        c.line(ex + 4, hy - 4, tip.0, tip.1, MID);
        c.set(ex + 2, hy - 6, BRIGHT);
        c.set(ex + 2, hy - 7, MID);
    }
    lit_ellipse(c, hx, hy, 7, 6, DIM, MID);
    // Forehead M and cheek stripes.
    c.set(hx - 2, hy - 4, BLACK);
    c.set(hx - 1, hy - 3, BLACK);
    c.set(hx, hy - 4, BLACK);
    c.set(hx + 1, hy - 3, BLACK);
    c.set(hx + 2, hy - 4, BLACK);
    c.hline(hx - 7, hx - 5, hy + 1, BLACK);
    c.hline(hx + 5, hx + 7, hy + 1, BLACK);
    // Muzzle.
    c.fill_rect(hx - 3, hy + 2, 6, 3, MID);
    c.set(hx - 1, hy + 2, BRIGHT);
    c.set(hx, hy + 2, BRIGHT);
    c.set(hx - 1, hy + 4, BLACK);
    c.set(hx, hy + 4, BLACK);
    // Whiskers.
    for (wx, dir) in [(hx - 4, -1), (hx + 3, 1)] {
        for k in 0..3 {
            c.hline(
                wx + dir * 1,
                wx + dir * (5 + k),
                hy + 3 + k - 1,
                if k == 1 { MID } else { DIM },
            );
        }
    }
    // Eyes: amber almond with a dark slit; arches when she purrs; lines when asleep.
    let awake = p.head_up || ((p.time * 0.37).sin() > 0.97);
    if p.purring {
        for ex in [hx - 4, hx + 2] {
            c.set(ex, hy, AMBER);
            c.set(ex + 1, hy - 1, AMBER);
            c.set(ex + 2, hy, AMBER);
        }
        for k in 0..3 {
            let ph = (p.time * 1.6 + k as f32 * 0.33).fract();
            let py = y - 6 - (ph * 10.0) as i32;
            let px = x + 2 + k * 7;
            if ph < 0.8 {
                c.set(px, py, MID);
                c.set(px + 1, py - 1, DIM);
                c.set(px + 2, py, MID);
            }
        }
    } else if awake {
        for ex in [hx - 4, hx + 1] {
            c.hline(ex, ex + 2, hy - 1, AMBER);
            c.hline(ex, ex + 2, hy, AMBER);
            c.set(ex + 1, hy - 1, BLACK);
            c.set(ex + 1, hy, BLACK);
        }
    } else {
        c.hline(hx - 4, hx - 2, hy, MID);
        c.hline(hx + 1, hx + 3, hy, MID);
    }
}

/// The mug on the desk: a glazed cylinder, rim and coffee, handle, saucer, and
/// steam that thins as the coffee goes cold. `(x, y)` is its top-left.
pub fn mug(c: &mut PixelCanvas, x: i32, y: i32, time: f32, tension: f32) {
    let (w, h) = (17, 18);
    // Saucer.
    for k in 0..3 {
        c.hline(x - 3 + k, x + w + 3 - k, y + h + k, if k == 0 { AMBER } else { BLACK });
    }
    c.hline(x - 1, x + w + 1, y + h + 2, AMBER);
    // Body: a lit left edge, a dithered shadow rolling off to the right.
    for yy in y + 2..y + h {
        for xx in x..x + w {
            let u = (xx - x) as f32 / (w - 1) as f32;
            let col = if u < 0.18 {
                AMBER
            } else if u < 0.4 {
                if dith(xx, yy, 0.7) {
                    AMBER
                } else {
                    BLACK
                }
            } else if u < 0.7 {
                if dith(xx, yy, 0.35) {
                    AMBER
                } else {
                    BLACK
                }
            } else if dith(xx, yy, 0.12) {
                AMBER
            } else {
                BLACK
            };
            c.set(xx, yy, col);
        }
    }
    // Round the foot.
    c.set(x, y + h - 1, BLACK);
    c.set(x + w - 1, y + h - 1, BLACK);
    c.hline(x + 1, x + w - 2, y + h, AMBER);
    // A band and a tiny lighthouse printed on the glaze.
    c.hline(x + 1, x + w - 2, y + 6, BLACK);
    c.hline(x + 1, x + w - 2, y + 14, BLACK);
    c.fill_rect(x + 6, y + 8, 5, 5, BLACK);
    c.vline(x + 8, y + 7, y + 12, AMBER);
    c.hline(x + 7, x + 9, y + 7, AMBER);
    c.hline(x + 6, x + 10, y + 12, AMBER);
    // Handle with a hole.
    c.rect(x + w, y + 5, 5, 9, AMBER);
    c.rect(x + w + 1, y + 7, 3, 5, BLACK);
    c.set(x + w + 1, y + 8, AMBER);
    // Rim and the coffee seen from above.
    for xx in x..x + w {
        let dx = (xx - x) as f32 / (w - 1) as f32 * 2.0 - 1.0;
        let off = ((1.0 - dx * dx).max(0.0).sqrt() * 2.5) as i32;
        c.set(xx, y + 2 - off, AMBER);
        c.set(xx, y + 2 + off, AMBER);
    }
    for xx in x + 2..x + w - 2 {
        for yy in y + 1..y + 4 {
            if (yy == y + 2 || yy == y + 1) && dith(xx, yy, 0.0 + 0.0) {
                c.set(xx, yy, BLACK);
            }
        }
    }
    c.hline(x + 3, x + 7, y + 2, AMBER); // a gleam on the coffee
    // Steam: three wisps that thin out as the night goes on.
    let warmth = (1.0 - tension).max(0.0);
    for k in 0..3 {
        let phase = time * 0.9 + k as f32 * 2.1;
        for j in 0..9 {
            let t = j as f32 / 9.0;
            if t > warmth + 0.2 {
                break;
            }
            let wx = x + 4 + k * 4 + ((phase + t * 4.0).sin() * 2.0) as i32;
            let wy = y - 2 - j * 2;
            if (j + k) % 2 == 0 {
                c.set(wx, wy, if j < 4 { MID } else { DIM });
                if j < 3 {
                    c.set(wx + 1, wy, DIM);
                }
            }
        }
    }
}

/// A fill-the-polygon helper (even-odd) shared by the figure.
fn fill_poly_with(c: &mut PixelCanvas, pts: &[(i32, i32)], f: &dyn Fn(i32, i32) -> Option<Color>) {
    let (min_y, max_y) = pts
        .iter()
        .fold((i32::MAX, i32::MIN), |(lo, hi), p| (lo.min(p.1), hi.max(p.1)));
    for y in min_y..=max_y {
        let mut xs: Vec<i32> = Vec::new();
        for i in 0..pts.len() {
            let (x0, y0) = pts[i];
            let (x1, y1) = pts[(i + 1) % pts.len()];
            if (y0 <= y && y1 > y) || (y1 <= y && y0 > y) {
                xs.push(x0 + (y - y0) * (x1 - x0) / (y1 - y0));
            }
        }
        xs.sort_unstable();
        for pair in xs.chunks(2) {
            if let [a, b] = pair {
                for x in *a..=*b {
                    if let Some(col) = f(x, y) {
                        c.set(x, y, col);
                    }
                }
            }
        }
    }
}

/// The figure on the cameras: a tall, wrong-proportioned person in a long coat,
/// drawn see-through (dithered) so what is behind it shows. `(x, y)` is between
/// its feet and `h` its height. `lean` tips the head toward something (+1 is to
/// its right). `stage` 1..=3 reveals more: a shape, then a face, then the
/// reaching arm.
pub fn figure(c: &mut PixelCanvas, x: i32, y: i32, h: i32, stage: u8, lean: i32, time: f32) {
    let sx = |v: i32| { let q = v * h / 100; if q == 0 && v != 0 { v.signum() } else { q } };
    let lit = if stage >= 3 { BRIGHT } else { MID };
    // A cold pool on the floor under it.
    let fr = sx(18).max(3);
    for k in 0..fr * 2 {
        let dx = k - fr;
        c.set(x + dx, y, DIM);
        if dx.abs() < fr - 1 {
            c.set(x + dx, y + 1, DIM);
        }
    }
    // Coat: shoulders, then it falls straight with a ragged hem.
    let body: Vec<(i32, i32)> = vec![
        (x - sx(4), y + sx(-82)),
        (x - sx(19), y + sx(-76)),
        (x - sx(23), y + sx(-52)),
        (x - sx(21), y + sx(-18)),
        (x - sx(14), y),
        (x - sx(6), y + sx(-3)),
        (x, y),
        (x + sx(7), y + sx(-4)),
        (x + sx(15), y),
        (x + sx(21), y + sx(-18)),
        (x + sx(23), y + sx(-52)),
        (x + sx(19), y + sx(-76)),
        (x + sx(4), y + sx(-82)),
    ];
    let top = y + sx(-82);
    let hem = y;
    fill_poly_with(c, &body, &|px, py| {
        // See-through: more solid near the shoulders, thinning toward the hem.
        let t = (py - top) as f32 / (hem - top).max(1) as f32;
        let density = 0.55 - 0.4 * t;
        let side = (px - x) as f32 / sx(23).max(1) as f32;
        if dith(px, py, density) {
            Some(if side > 0.25 { DIM } else { BLACK })
        } else {
            None
        }
    });
    c.polygon(&body, if stage >= 3 { MID } else { DIM });
    // Lapels and a buttoned line down the coat.
    c.line(x - sx(3), top + 1, x, y + sx(-58), MID);
    c.line(x + sx(3), top + 1, x, y + sx(-58), MID);
    c.vline(x, y + sx(-58), y + sx(-8), DIM);
    // Neck and head, tipped by `lean`.
    let hr = sx(8).max(2);
    let hx = x + lean * sx(5);
    let hy = top - hr + 1;
    c.vline(x, hy + hr - 1, top + 2, DIM);
    c.fill_circle(hx, hy, hr, BLACK);
    c.circle(hx, hy, hr, lit);
    if hr >= 3 {
        // Cheek shadow, a long jaw.
        for yy in hy + 1..=hy + hr - 1 {
            if dith(hx, yy, 0.5) {
                c.set(hx + hr - 2, yy, DIM);
            }
        }
        c.set(hx, hy + hr, DIM);
    }
    // Hair: a slicked sweep, drawn as dither across the crown.
    if hr >= 4 {
        for xx in hx - hr..=hx + hr {
            for yy in hy - hr..=hy - hr / 2 {
                let dx = (xx - hx) as f32;
                let dy = (yy - hy) as f32;
                if dx * dx + dy * dy <= (hr * hr) as f32 && dith(xx, yy, 0.5) {
                    c.set(xx, yy, DIM);
                }
            }
        }
    }
    if stage >= 2 && hr >= 3 {
        // Two points of light where a face would be, and a flat mouth.
        let ey = hy + hr / 5;
        c.set(hx - hr / 3 + lean, ey, BRIGHT);
        c.set(hx + hr / 3 + lean, ey, BRIGHT);
        if hr >= 5 {
            c.hline(hx - 1 + lean, hx + 1 + lean, hy + hr / 2 + 1, DIM);
        }
    }
    arms(c, x, y, h, stage, lean, time);
}

/// The arms alone (the booth camera redraws them in front of the keeper).
pub fn arms(c: &mut PixelCanvas, x: i32, y: i32, h: i32, stage: u8, lean: i32, time: f32) {
    let sx = |v: i32| { let q = v * h / 100; if q == 0 && v != 0 { v.signum() } else { q } };
    // Arms: hanging a little too far from the body; at stage 3 one reaches out,
    // fingers spread, toward where `lean` points.
    let arm_l = [
        (x - sx(19), y + sx(-72)),
        (x - sx(26), y + sx(-50)),
        (x - sx(27), y + sx(-30)),
    ];
    for w in arm_l.windows(2) {
        c.line(w[0].0, w[0].1, w[1].0, w[1].1, MID);
    }
    let hand = (x - sx(27), y + sx(-30));
    for k in -1..=1 {
        c.set(hand.0 + k, hand.1 + 2, DIM);
    }
    let reach = if stage >= 3 {
        ((time * 0.7).sin() * 2.0) as i32
    } else {
        0
    };
    let arm_r: Vec<(i32, i32)> = if stage >= 3 {
        vec![
            (x + sx(19), y + sx(-72)),
            (x + sx(30) + lean * sx(8), y + sx(-66)),
            (x + sx(34) + lean * sx(24), y + sx(-60) + reach),
        ]
    } else {
        vec![
            (x + sx(19), y + sx(-72)),
            (x + sx(26), y + sx(-50)),
            (x + sx(27), y + sx(-30)),
        ]
    };
    for w in arm_r.windows(2) {
        c.line(w[0].0, w[0].1, w[1].0, w[1].1, MID);
    }
    let end = *arm_r.last().unwrap();
    if stage >= 3 {
        // Long fingers.
        for k in -2..=2 {
            c.line(end.0, end.1, end.0 + lean * 3, end.1 + k * 2 - 1, DIM);
        }
        c.set(end.0, end.1, BRIGHT);
    } else {
        for k in -1..=1 {
            c.set(end.0 + k, end.1 + 2, DIM);
        }
    }
}
