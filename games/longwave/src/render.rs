//! Composes a frame of the climb on the low-res canvas: sky, moor and sea,
//! the mast, then the things that are only yours (hands, lanyard, sparks, rain).

use dust_engine::glam::Vec3;
use dust_engine::pixel::{Color, PixelCanvas};

use crate::palette::*;
use crate::prims::{tone, Hue, Prims};
use crate::sim::{eye_at, HandState, Mode, Phase, Sim};
use crate::view::Gfx;
use crate::world::*;

fn hash2(a: i32, b: i32) -> f32 {
    let mut x = (a as u32).wrapping_mul(0x9E3779B1) ^ (b as u32).wrapping_mul(0x85EBCA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0xC2B2AE35);
    x ^= x >> 13;
    (x & 0xFFFF) as f32 / 65535.0
}

fn vnoise(x: f32, y: f32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - xi as f32, y - yi as f32);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let a = hash2(xi, yi);
    let b = hash2(xi + 1, yi);
    let c = hash2(xi, yi + 1);
    let d = hash2(xi + 1, yi + 1);
    (a + (b - a) * sx) + ((c + (d - c) * sx) - (a + (b - a) * sx)) * sy
}

const BAYER: [f32; 16] = [0., 8., 2., 10., 12., 4., 14., 6., 3., 11., 1., 9., 15., 7., 13., 5.];

/// Distance a dim teal line stays visible, by height and weather.
fn fog_for(sim: &Sim) -> f32 {
    let w = sim.weather();
    let y = sim.pos.y;
    let cloud = {
        let a = ((y - 140.0) / 30.0).clamp(0.0, 1.0);
        let b = ((240.0 - y) / 25.0).clamp(0.0, 1.0);
        a.min(b)
    };
    let base = 17.0 * (1.0 - 0.3 * w.rain);
    base * (1.0 - 0.6 * cloud) * (1.0 + 1.6 * w.eye)
}

fn sky(g: &Gfx, c: &mut PixelCanvas, sim: &Sim) {
    let w = sim.weather();
    let t = sim.time;
    let cam = &g.cam;
    let cloudy = {
        let y = sim.pos.y;
        ((y - 140.0) / 30.0).clamp(0.0, 1.0).min(((240.0 - y) / 25.0).clamp(0.0, 1.0))
    };
    for y in 0..H {
        let dy = (H as f32 * 0.5 - y as f32) / cam.f;
        for x in 0..W {
            let dx = (x as f32 - W as f32 * 0.5) / cam.f;
            let d = (cam.fwd + cam.right * dx + cam.up * dy).normalize();
            let elev = d.y;
            let az = d.z.atan2(d.x);
            let mut lvl;
            if w.eye > 0.5 {
                // The calm: stars over a wall of cloud on the horizon, a ring of far lightning.
                let wall = (1.0 - (elev - 0.02).max(0.0) * 6.0).clamp(0.0, 1.0);
                let n = vnoise(az * 5.0 + t * 0.03, elev * 9.0) * 0.6 + vnoise(az * 11.0, elev * 17.0 - t * 0.05) * 0.4;
                lvl = wall * (0.8 + n * 2.0) * 1.3;
                let star = hash2((az * 180.0) as i32, (elev * 180.0) as i32);
                if elev > 0.08 && star > 0.9965 {
                    lvl = 3.0 + (hash2(x, y) * 1.4);
                }
                lvl += g.flash * 1.5 * wall;
                // A single, vast, unnatural moon-ring overhead.
                let ring = ((elev - 0.78).abs() * 40.0).max(0.0);
                if ring < 1.0 {
                    lvl = lvl.max(1.2 + (1.0 - ring) * 1.2 * (0.5 + 0.5 * (az * 3.0 + t * 0.1).sin()));
                }
            } else {
                let n = vnoise(az * 3.0 + t * 0.05, elev * 5.0 + t * 0.04) * 0.65 + vnoise(az * 8.0 - t * 0.09, elev * 12.0) * 0.35;
                let over = (0.25 + elev.max(0.0) * 1.2).min(1.0);
                lvl = n * over * (0.6 + 1.2 * w.storm) * 1.5 + if elev < 0.0 { -0.3 } else { 0.0 };
                lvl += cloudy * (1.2 + n * 1.4);
                lvl += g.flash * (1.4 + n * 2.2);
            }
            let l = (lvl + BAYER[((y & 3) * 4 + (x & 3)) as usize] / 16.0 - 0.5).floor().clamp(0.0, 4.0) as usize;
            if l > 0 {
                c.set(x, y, COLD[l]);
            }
        }
    }
}

fn ground(g: &mut Gfx, c: &mut PixelCanvas, sim: &Sim) {
    let eye = g.cam.eye;
    let saved = g.fog;
    g.fog = 380.0;
    let lamp = g.lamp_r;
    g.lamp_r = 0.0;
    let dim = tone(Hue::Cold, 2);
    let dimmer = tone(Hue::Cold, 1);
    // Concentric rings and spokes on the moor, which fade in as you climb away.
    let near_only = eye.y < 30.0;
    let mut r = 10.0f32;
    while r <= MOOR_R {
        let segs = ((r * 0.5) as usize).clamp(24, 64);
        for i in 0..segs {
            let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
            let (p0, p1) = (Vec3::new(a0.cos() * r, 0.0, a0.sin() * r), Vec3::new(a1.cos() * r, 0.0, a1.sin() * r));
            if near_only {
                g.fog = 40.0;
            } else {
                g.fog = 380.0;
            }
            g.line(c, p0, p1, if (r as i32 / 10) % 4 == 0 { dim } else { dimmer }, false);
        }
        r += 10.0;
    }
    g.fog = if near_only { 40.0 } else { 380.0 };
    for k in 0..24 {
        let a = k as f32 / 24.0 * std::f32::consts::TAU;
        g.line(c, Vec3::new(a.cos() * 10.0, 0.0, a.sin() * 10.0), Vec3::new(a.cos() * MOOR_R, 0.0, a.sin() * MOOR_R), dimmer, false);
    }
    // The cliff edge, bright when lightning shows it, and the sea beyond with slow swell.
    g.fog = 380.0;
    g.ring_line(c, MOOR_R, 0.0, 72, tone(Hue::Cold, 3));
    let mut r = MOOR_R + 14.0;
    let mut k = 0;
    while r < 900.0 {
        let swell = (sim.time * 0.7 + k as f32 * 1.3).sin() * 1.2;
        g.ring_line(c, r, -16.0 + swell, 96, if k % 3 == 0 { tone(Hue::Cold, 2) } else { dimmer });
        r += 30.0 + k as f32 * 10.0;
        k += 1;
    }
    g.fog = saved;
    g.lamp_r = lamp;
}

impl Gfx {
    pub fn ring_line(&mut self, c: &mut PixelCanvas, r: f32, y: f32, segs: usize, t: crate::prims::Tone) {
        for i in 0..segs {
            let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
            self.line(c, Vec3::new(a0.cos() * r, y, a0.sin() * r), Vec3::new(a1.cos() * r, y, a1.sin() * r), t, false);
        }
    }
}

fn glow(g: &mut Gfx, c: &mut PixelCanvas, p: Vec3, col: [Color; 5], r: i32) {
    g.dot(c, p, col[4], r);
    if let Some((x, y, _)) = g.project(p) {
        // A halo that survives the depth test: additive-ish ring of dim pixels.
        let (x, y) = (x as i32, y as i32);
        for dy in -(r + 3)..=(r + 3) {
            for dx in -(r + 3)..=(r + 3) {
                let d2 = dx * dx + dy * dy;
                if d2 > r * r + r && d2 <= (r + 3) * (r + 3) && (dx + dy) & 1 == 0 && (x + dx) >= 0 && (y + dy) >= 0 {
                    c.set(x + dx, y + dy, col[2]);
                }
            }
        }
    }
}

fn beacon_on(sim: &Sim) -> bool {
    sim.flag("lamp") > 0 && (sim.time % 1.8) < 0.7
}

pub fn render(g: &mut Gfx, c: &mut PixelCanvas, sim: &Sim, fov: f32) {
    let w = sim.weather();
    let eye = sim.eye();
    let strike = if sim.strike_t > 0.0 { (sim.time * 30.0).sin().max(0.0) * 0.15 } else { 0.0 };
    g.time = sim.time;
    g.flash = (sim.flash * (1.0 - w.eye) + strike + if w.eye > 0.5 { sim.flash * 0.3 } else { 0.0 }).clamp(0.0, 1.5);
    g.fog = fog_for(sim);
    g.lamp_r = if sim.lamp_on { 11.0 } else { 0.0 };
    let roll = (sim.sway.x * 0.05 + sim.sway.z * 0.03) + if sim.mode == Mode::Fall { (sim.time * 3.0).sin() * 0.08 } else { 0.0 };
    g.begin(eye, sim.yaw, sim.pitch, roll, fov);
    c.clear(BG);
    sky(g, c, sim);
    ground(g, c, sim);

    // The mast and decks.
    let reach = g.fog * (7.0 + g.flash * 2.4);
    let (lo, hi) = (eye.y - reach, eye.y + reach);
    let n = sim.world.bands.len();
    for i in 0..n {
        let (b0, b1) = (i as f32 * BAND, (i + 1) as f32 * BAND);
        if b1 < lo || b0 > hi {
            continue;
        }
        g.draw(c, &sim.world.bands[i]);
    }
    g.draw(c, &sim.world.wires);

    // The interlock chain across the ladder, and anything still switched off above it.
    if sim.tasks_done < 7 {
        let y = World::gate_y(sim.tasks_done) + 0.15;
        for i in 0..3 {
            let j = (i + 1) % 3;
            let (a, b) = (leg_point(i, y, 0.15), leg_point(j, y, 0.15));
            g.line(c, a, b, tone(Hue::Yellow, 4), true);
            g.line(c, a - Vec3::Y * 0.25, b - Vec3::Y * 0.25, tone(Hue::Yellow, 3), false);
        }
    }

    dynamic(g, c, sim);

    // From here on nothing hides your own hands.
    for z in g.z.iter_mut() {
        *z = f32::MAX;
    }
    hands(g, c, sim);
    effects(c, sim, g);
}

fn dynamic(g: &mut Gfx, c: &mut PixelCanvas, sim: &Sim) {
    let t = sim.time;
    // Aircraft warning light on the spire and the lamp housing on the first landing.
    if beacon_on(sim) {
        glow(g, c, Vec3::new(0.0, SPIRE + 3.5, 0.0), RED, 2);
        glow(g, c, landing_pos(1, 330.0, 2.8) + Vec3::Y * 1.3, RED, 1);
    } else if sim.flag("lamp") == 0 {
        g.dot(c, landing_pos(1, 330.0, 2.8) + Vec3::Y * 1.3, RED[1], 1);
    }
    // Lights on every deck you have unlocked: warm lamps over the shelters.
    for d in &sim.world.decks {
        if d.landing > sim.tasks_done + 1 {
            continue;
        }
        let base = [210.0f32, 90.0, 330.0, 200.0, 90.0, 330.0, 210.0][d.landing - 1];
        let sc = landing_pos(d.landing, base, d.r_out * 0.72) + Vec3::Y * 2.1;
        let fl = 0.85 + 0.15 * (t * 7.0 + d.landing as f32).sin();
        if fl > 0.7 {
            glow(g, c, sc - dir(rad(base)) * 1.0, WARM, 1);
        }
    }
    // The hut: a lit window while the breaker is up, a lamp on the generator shed.
    if sim.tasks_done >= 1 {
        glow(g, c, Vec3::new(-8.0, 2.0, -19.9), WARM, 1);
        glow(g, c, Vec3::new(10.0, 2.6, -12.4), YELLOW, 1);
        glow(g, c, Vec3::new(0.0, 3.0, -9.0), WARM, 1);
    } else {
        g.dot(c, Vec3::new(-8.0, 1.2, -19.9), WARM[2], 1);
    }
    // Teague, waiting on the Crown.
    if sim.landing >= 7 || sim.pos.y > 285.0 {
        let b = landing_pos(7, 100.0, 3.6);
        let k = tone(Hue::Warm, 3);
        g.line(c, b, b + Vec3::Y * 0.9, k, true);
        g.line(c, b + Vec3::Y * 0.9, b + Vec3::new(0.5, 0.9, 0.2), k, true);
        g.line(c, b + Vec3::Y * 1.3, b + Vec3::Y * 0.9, k, true);
        g.dot(c, b + Vec3::Y * 1.5, WARM[4], 1);
        g.line(c, b + Vec3::new(0.0, 0.0, 0.0), b + Vec3::new(0.7, 0.0, 0.3), k, true);
    }
    // The fleet: lanterns on the black water, closing on the reef as you climb.
    let p = (sim.clock - (21.0 * 60.0 + 50.0)) / (6.0 * 60.0 + 10.0);
    for i in 0..31 {
        let a = rad(40.0 + hash2(i, 1) * 100.0);
        let r0 = 700.0 + hash2(i, 2) * 500.0;
        let r = (r0 * (1.0 - 0.62 * p.clamp(0.0, 1.0))).max(260.0);
        let pos = Vec3::new(a.cos() * r, -15.0, a.sin() * r);
        let on = ((t * 1.1 + i as f32 * 0.77).sin() + 1.4) > 0.35;
        if on {
            g.dot(c, pos, WARM[3], 0);
        }
    }
    // The reef: a line of white where the swell breaks.
    for k in 0..9 {
        let a = rad(70.0 + k as f32 * 4.0);
        let pos = Vec3::new(a.cos() * 220.0, -15.0, a.sin() * 220.0);
        if ((t * 0.6 + k as f32 * 2.1).sin()) > -0.3 {
            g.dot(c, pos, WHITE[3 - (k % 2)], 0);
        }
    }
}

fn hands(g: &mut Gfx, c: &mut PixelCanvas, sim: &Sim) {
    let cam_up = g.cam.up;
    let cam_right = g.cam.right;
    let eye = g.cam.eye;
    let glove = tone(Hue::Warm, 3);
    let sleeve = tone(Hue::Cold, 3);
    for h in 0..2 {
        let side = if h == 0 { -1.0 } else { 1.0 };
        let shoulder = eye + cam_right * (0.26 * side) - cam_up * 0.34 - g.cam.fwd * 0.1;
        let hand = sim.hand_pos(h);
        let gripping = matches!(sim.hands[h].state, HandState::Grip(_));
        // Arm in two segments with an elbow that drops away from the view.
        let mid = (shoulder + hand) * 0.5 - cam_up * 0.18 + cam_right * (0.1 * side);
        g.line(c, shoulder, mid, sleeve, true);
        g.line(c, mid, hand, sleeve, true);
        g.line(c, shoulder + cam_right * 0.04, mid + cam_right * 0.04, tone(Hue::Cold, 2), false);
        // The glove: a fist drawn as a few thick strokes.
        let toward = (hand - eye).normalize_or_zero();
        let k = if gripping { 0.09 } else { 0.07 };
        g.line(c, hand - toward * 0.05, hand + toward * 0.12, glove, true);
        g.line(c, hand + cam_right * k, hand + cam_right * k + toward * 0.1, glove, true);
        g.line(c, hand - cam_right * k, hand - cam_right * k + toward * 0.1, glove, true);
        g.line(c, hand + cam_up * k, hand + cam_up * k + toward * 0.1, glove, true);
        g.dot(c, hand, WARM[3], 1);
    }
    // Lanyard from your harness up to the ring.
    if let Some(a) = sim.clip_pos() {
        let from = eye - cam_up * 0.55;
        let sag = (from + a) * 0.5 - Vec3::Y * 0.5;
        g.line(c, from, sag, tone(Hue::Yellow, 4), true);
        g.line(c, sag, a, tone(Hue::Yellow, 4), true);
        g.dot(c, a, YELLOW[4], 1);
    }
}

fn effects(c: &mut PixelCanvas, sim: &Sim, g: &Gfx) {
    let w = sim.weather();
    let t = sim.time;
    // Rain: slanted streaks that fall faster in a gust.
    let n = (150.0 * w.rain * if sim.in_shelter() { 0.1 } else { 1.0 }) as i32;
    let slant = 0.25 + sim.gust * 0.9 + w.wind * 0.2;
    for i in 0..n {
        let fx = hash2(i, 7);
        let speed = 160.0 + hash2(i, 9) * 120.0;
        let ph = (t * speed / H as f32 + hash2(i, 3)) % 1.0;
        let y = (ph * (H as f32 + 20.0)) - 10.0;
        let x = fx * (W as f32 + 80.0) - 40.0 - y * slant * 0.5 + (t * 8.0 * slant) % 1.0;
        let len = 3 + (hash2(i, 5) * 3.0) as i32;
        let l = if g.flash > 0.4 { 3 } else { 2 };
        for k in 0..len {
            let (px, py) = (x as i32 + (k as f32 * slant) as i32, y as i32 + k);
            c.set(px, py, COLD[l]);
        }
    }
    // Static: sparks crawling on your hands.
    if sim.charge > 0.25 || sim.strike_t > 0.0 {
        let amount = (sim.charge * 10.0) as i32 + if sim.strike_t > 0.0 { 14 } else { 0 };
        for h in 0..2 {
            if let Some((x, y, _)) = g.project(sim.hand_pos(h)) {
                for k in 0..amount {
                    let a = hash2(k, (t * 30.0) as i32 + h as i32 * 9) * 6.28;
                    let r = 2.0 + hash2(k, (t * 30.0) as i32 + 4) * 9.0;
                    c.set((x + a.cos() * r) as i32, (y + a.sin() * r) as i32, if k % 3 == 0 { WHITE[4] } else { COLD[4] });
                }
            }
        }
    }
    // The strike itself: a white-out that fades.
    if sim.flash > 0.85 && sim.stun > 0.0 {
        for y in (0..H).step_by(2) {
            for x in 0..W {
                if (x + y) % 2 == 0 {
                    c.set(x, y, WHITE[4]);
                }
            }
        }
    }
    let _ = (eye_at(0.0), Phase::Play);
}
