//! STATION: the reactor board and the cameras. Three breakers share a small
//! reactor; brownouts shrink it and faults trip breakers. The cameras show the
//! rooms you never walk into, and sometimes someone standing in them.

use std::collections::BTreeSet;

use dust_engine::pixel::PixelCanvas;

use crate::critters;
use crate::input::{Input, Key};
use crate::kit::{self, Rect};
use crate::palette::*;
use crate::rng::Rng;

pub const SYSTEMS: [&str; 3] = ["BEACON", "DISH", "HEAT"];
pub const BEACON: usize = 0;
pub const DISH: usize = 1;
pub const HEAT: usize = 2;
pub const MAX_LEVEL: u8 = 3;
pub const CAPACITY: u8 = 6;
pub const BROWNOUT_CAPACITY: u8 = 3;
/// Seconds of holding Enter to close a tripped breaker.
pub const RESET_SECS: f32 = 1.2;

pub const CAMS: [&str; 3] = ["DOCK", "RELAY", "BOOTH"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StationEvent {
    Tripped(usize),
    Reset(usize),
    /// The figure came a step closer (1..=3).
    FigureStep(u8),
    /// It reached the glass.
    FigureClose,
    FigureGone,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Figure {
    pub cam: usize,
    pub stage: u8,
    pub life: f32,
    /// How long the player has been away from its camera.
    away: f32,
    watching: f32,
}

pub struct Station {
    /// What the player asked for.
    pub want: [u8; 3],
    pub tripped: [bool; 3],
    reset: [f32; 3],
    pub sel: usize,
    pub cam: usize,
    pub temp: f32,
    pub brownout: bool,
    /// The Authority holds one breaker at a level for a while.
    pub forced: Option<(usize, u8)>,
    pub figure: Option<Figure>,
    fault_in: f32,
    faults_on: bool,
    rng: Rng,
    time: f32,
    pub flash: f32,
}

pub const POWER: Rect = Rect::new(4, 28, 112, 136);
pub const CAMBOX: Rect = Rect::new(120, 28, 196, 136);

fn row_rect(i: usize) -> Rect {
    Rect::new(POWER.x + 4, POWER.y + 38 + i as i32 * 29, POWER.w - 8, 26)
}

/// The level pip `p` of breaker row `i`, a little generous so it is easy to hit.
fn pip_rect(i: usize, p: u8) -> Rect {
    let r = row_rect(i);
    Rect::new(
        r.right() - 3 - (MAX_LEVEL as i32 - p as i32) * 10 - 1,
        r.y + 2,
        10,
        10,
    )
}

fn cam_button(i: usize) -> Rect {
    Rect::new(CAMBOX.x + 4 + i as i32 * 62, CAMBOX.y + 5, 60, 11)
}

fn pic_rect() -> Rect {
    Rect::new(CAMBOX.x + 4, CAMBOX.y + 20, CAMBOX.w - 8, 96)
}

impl Station {
    pub fn new(seed: u64) -> Self {
        Self {
            want: [2, 2, 1],
            tripped: [false; 3],
            reset: [0.0; 3],
            sel: 0,
            cam: 0,
            temp: 11.0,
            brownout: false,
            forced: None,
            figure: None,
            fault_in: 40.0,
            faults_on: false,
            rng: Rng::new(seed ^ 0x5747_1011),
            time: 0.0,
            flash: 0.0,
        }
    }

    pub fn set_faults(&mut self, on: bool) {
        self.faults_on = on;
    }

    pub fn capacity(&self) -> u8 {
        if self.brownout {
            BROWNOUT_CAPACITY
        } else {
            CAPACITY
        }
    }

    /// The levels that actually run: tripped breakers are off, a forced breaker is
    /// pinned, and if the reactor cannot cover the rest the dish gives way first,
    /// then the heat, then the beacon.
    pub fn levels(&self) -> [u8; 3] {
        let mut l = self.want;
        for i in 0..3 {
            if self.tripped[i] {
                l[i] = 0;
            }
        }
        if let Some((s, v)) = self.forced {
            if !self.tripped[s] {
                l[s] = v;
            }
        }
        let cap = self.capacity();
        for victim in [DISH, HEAT, BEACON] {
            while l.iter().sum::<u8>() > cap
                && l[victim] > 0
                && self.forced.map(|f| f.0) != Some(victim)
            {
                l[victim] -= 1;
            }
        }
        l
    }

    pub fn load(&self) -> u8 {
        self.levels().iter().sum()
    }

    /// Multiplier for the beacon's sweep and pulse reach.
    pub fn beacon_scale(&self) -> f32 {
        [0.55, 0.8, 1.0, 1.15][self.levels()[BEACON] as usize]
    }

    /// Signal multiplier for the survey dish.
    pub fn dish_power(&self) -> f32 {
        [0.0, 0.93, 1.0, 1.0][self.levels()[DISH] as usize]
    }

    /// How fast the dish locks.
    pub fn dish_speed(&self) -> f32 {
        if self.levels()[DISH] >= 3 {
            1.6
        } else {
            1.0
        }
    }

    /// Extra dread from the cold and from whatever is on the cameras.
    pub fn dread(&self) -> f32 {
        let cold = ((8.0 - self.temp) / 8.0).clamp(0.0, 1.0) * 0.25;
        let fig = self.figure.map(|f| 0.1 * f.stage as f32).unwrap_or(0.0);
        cold + fig
    }

    /// True if the highlighted breaker is the one that has tripped.
    pub fn sel_tripped(&self) -> bool {
        self.tripped.get(self.sel).copied().unwrap_or(false)
    }

    pub fn any_tripped(&self) -> bool {
        self.tripped.iter().any(|t| *t)
    }

    pub fn summon(&mut self, cam: usize, secs: f32) {
        self.figure = Some(Figure {
            cam: cam.min(CAMS.len() - 1),
            stage: 1,
            life: secs,
            away: 0.0,
            watching: 0.0,
        });
    }

    pub fn trip(&mut self, sys: usize) -> bool {
        if self.tripped[sys] {
            return false;
        }
        self.tripped[sys] = true;
        self.reset[sys] = 0.0;
        true
    }

    /// `active`: the player is looking at this tab.
    pub fn update(&mut self, dt: f32, input: &Input, active: bool) -> Vec<StationEvent> {
        self.time += dt;
        self.flash = (self.flash - dt * 1.5).max(0.0);
        let mut ev = Vec::new();

        if active {
            if input.pressed(Key::Down) {
                self.sel = (self.sel + 1) % 3;
            }
            if input.pressed(Key::Up) {
                self.sel = (self.sel + 2) % 3;
            }
            for (i, k) in [Key::N1, Key::N2, Key::N3].iter().enumerate() {
                if input.pressed(*k) {
                    self.cam = i;
                }
            }
            if input.pressed(Key::Tab) {
                self.cam = (self.cam + 1) % CAMS.len();
            }
            if let Some(m) = input.mouse {
                if input.mouse_moved {
                    if let Some(i) = (0..3).find(|i| row_rect(*i).contains(m)) {
                        self.sel = i;
                    }
                }
                if input.click {
                    if let Some(i) = (0..3).find(|i| cam_button(*i).contains(m)) {
                        self.cam = i;
                    }
                    if let Some(i) = (0..3).find(|i| row_rect(*i).contains(m)) {
                        self.sel = i;
                        // A pip sets the level; the top lit pip again steps it down.
                        if !self.tripped[i] {
                            if let Some(p) = (0..MAX_LEVEL).find(|p| pip_rect(i, *p).contains(m)) {
                                self.want[i] = if self.want[i] == p + 1 { p } else { p + 1 };
                            }
                        }
                    }
                }
            }
            let s = self.sel;
            if !self.tripped[s] {
                let up = input.pressed(Key::Right) || input.pressed(Key::Plus);
                let down = input.pressed(Key::Left) || input.pressed(Key::Minus);
                if up && self.want[s] < MAX_LEVEL {
                    self.want[s] += 1;
                }
                if down && self.want[s] > 0 {
                    self.want[s] -= 1;
                }
            }
        }
        // Resetting a tripped breaker takes a held key, so it cannot be done by accident.
        for s in 0..3 {
            if self.tripped[s] {
                let mouse_hold = input.click_held && input.mouse.is_some_and(|m| row_rect(s).contains(m));
                if active && (self.sel == s || mouse_hold) && (input.held(Key::Enter) || input.held(Key::Space) || mouse_hold) {
                    self.reset[s] += dt;
                    if self.reset[s] >= RESET_SECS {
                        self.tripped[s] = false;
                        self.reset[s] = 0.0;
                        self.want[s] = self.want[s].max(1);
                        ev.push(StationEvent::Reset(s));
                    }
                } else {
                    self.reset[s] = (self.reset[s] - dt * 2.0).max(0.0);
                }
            }
        }

        // Heat: the relay room drifts toward what the heater can hold.
        let target = 3.0 + 6.0 * self.levels()[HEAT] as f32;
        self.temp += (target - self.temp) * (dt * 0.02).min(1.0);

        // Faults: breakers trip now and then, more often when the room is cold.
        if self.faults_on {
            self.fault_in -= dt * if self.temp < 5.0 { 1.6 } else { 1.0 };
            if self.fault_in <= 0.0 {
                self.fault_in = self.rng.range(38.0, 70.0);
                let s = (self.rng.next_u64() % 3) as usize;
                if self.forced.map(|f| f.0) != Some(s) && self.trip(s) {
                    ev.push(StationEvent::Tripped(s));
                }
            }
        }

        // The figure: it only closes in while you look away and come back.
        if let Some(mut f) = self.figure {
            f.life -= dt;
            let looking = active && self.cam == f.cam;
            if looking {
                if f.away >= 3.0 && f.stage < 3 {
                    f.stage += 1;
                    f.away = 0.0;
                    self.flash = 1.0;
                    ev.push(StationEvent::FigureStep(f.stage));
                }
                f.watching += dt;
                if f.stage >= 3 && f.watching > 3.0 {
                    ev.push(StationEvent::FigureClose);
                    f.life = 0.0;
                }
                if f.away < 3.0 {
                    f.away = 0.0;
                }
            } else {
                f.away += dt;
                f.watching = 0.0;
            }
            if f.life <= 0.0 {
                self.figure = None;
                ev.push(StationEvent::FigureGone);
            } else {
                self.figure = Some(f);
            }
        }
        ev
    }

    pub fn draw(&self, c: &mut PixelCanvas, flags: &BTreeSet<String>, time: f32, tension: f32) {
        // ---- power board
        let inner = kit::panel(c, POWER, "POWER", true);
        let cap = self.capacity();
        let load = self.load();
        let top = inner.y + 3;
        c.text(inner.x, top, "REACTOR", MID);
        let txt = format!("{load}/{cap}");
        c.text_right(
            inner.right(),
            top,
            &txt,
            if self.brownout { BRIGHT } else { MID },
        );
        // One cell per unit of capacity; the lost ones are hollow.
        for u in 0..CAPACITY as i32 {
            let x = inner.x + u * 17;
            let live = u < cap as i32;
            let used = u < load as i32;
            if used {
                c.fill_rect(x, top + 10, 15, 6, BRIGHT);
            } else if live {
                c.rect(x, top + 10, 15, 6, MID);
            } else {
                c.rect(x, top + 10, 15, 6, DIM);
            }
        }
        if self.brownout {
            let blink = (time * 3.0) as i32 % 2 == 0;
            c.text(
                inner.x,
                top + 19,
                "BROWNOUT",
                if blink { BRIGHT } else { MID },
            );
        }
        let levels = self.levels();
        for (i, name) in SYSTEMS.iter().enumerate() {
            let r = row_rect(i);
            let sel = i == self.sel;
            let tripped = self.tripped[i];
            if sel {
                c.rect(
                    r.x - 1,
                    r.y - 1,
                    r.w + 2,
                    r.h + 2,
                    if tripped { BRIGHT } else { MID },
                );
            }
            let blink = (time * 4.0) as i32 % 2 == 0;
            c.text(
                r.x + 3,
                r.y + 3,
                name,
                if tripped && blink {
                    BRIGHT
                } else if sel {
                    BRIGHT
                } else {
                    MID
                },
            );
            // Level pips; a hollow one with a dot is asked-for but starved.
            for p in 0..MAX_LEVEL as i32 {
                let x = r.right() - 3 - (MAX_LEVEL as i32 - p) * 10;
                let run = p < levels[i] as i32;
                let want = p < self.want[i] as i32;
                if run {
                    c.fill_rect(x, r.y + 3, 8, 7, if sel { BRIGHT } else { MID });
                } else if want && !tripped {
                    c.rect(x, r.y + 3, 8, 7, MID);
                    c.set(x + 3, r.y + 6, MID);
                } else {
                    c.rect(x, r.y + 3, 8, 7, DIM);
                }
            }
            let (info, col) = if tripped {
                if self.reset[i] > 0.0 {
                    (
                        format!(
                            "RESETTING {:>3}%",
                            (self.reset[i] / RESET_SECS * 100.0) as i32
                        ),
                        BRIGHT,
                    )
                } else {
                    (
                        format!("OFF. {}", kit::key_label("HOLD ENTER")),
                        if blink { BRIGHT } else { MID },
                    )
                }
            } else if self.forced.map(|f| f.0) == Some(i) {
                ("AUTHORITY HOLD".to_string(), BRIGHT)
            } else {
                match i {
                    BEACON => (
                        format!("REACH {:>3}%", (self.beacon_scale() * 100.0).round() as i32),
                        DIM,
                    ),
                    DISH => (
                        if levels[DISH] == 0 {
                            "OFF".to_string()
                        } else if levels[DISH] >= 3 {
                            "FAST LOCK".to_string()
                        } else {
                            "ON".to_string()
                        },
                        DIM,
                    ),
                    _ => (format!("ROOM {:>2} C", self.temp.round() as i32), DIM),
                }
            };
            c.text(r.x + 3, r.y + 15, &info, col);
            if tripped && self.reset[i] > 0.0 {
                kit::meter(
                    c,
                    Rect::new(r.x + 3, r.y + 23, r.w - 6, 3),
                    self.reset[i] / RESET_SECS,
                    BRIGHT,
                );
            }
        }
        c.text(
            inner.x,
            POWER.bottom() - 11,
            &format!("{}  LEVEL", kit::key_label("LEFT/RIGHT")),
            DIM,
        );

        // ---- cameras
        kit::panel(c, CAMBOX, "CAMERAS", false);
        for (i, name) in CAMS.iter().enumerate() {
            let r = cam_button(i);
            let alert = self
                .figure
                .is_some_and(|f| f.cam == i && (time * 3.0) as i32 % 2 == 0)
                && self.cam != i;
            let label = format!("{} {}", i + 1, name);
            if i == self.cam {
                kit::button(c, r, &label, true, true);
            } else if alert {
                c.rect(r.x, r.y, r.w, r.h, BRIGHT);
                c.text_centered(r.x + r.w / 2, r.y + 2, &label, BRIGHT);
            } else {
                kit::button(c, r, &label, false, true);
            }
        }
        let pic = pic_rect();
        c.fill_rect(pic.x, pic.y, pic.w, pic.h, BLACK);
        draw_cam(c, pic, self.cam, self, flags, time, tension);
        c.rect(pic.x, pic.y, pic.w, pic.h, DIM);
        let stamp = format!("CAM {}  {}", self.cam + 1, CAMS[self.cam]);
        c.text(pic.x + 4, pic.y + 4, &stamp, MID);
        if (time * 1.2) as i32 % 2 == 0 {
            c.fill_rect(pic.right() - 9, pic.y + 5, 4, 4, BRIGHT);
        }
        c.text_right(pic.right() - 12, pic.y + 4, "REC", DIM);
        if self.cam == 1 {
            let t = if flags.contains("read_anselm_log") {
                self.temp.min(-2.0)
            } else {
                (self.temp - 4.0).max(1.0)
            };
            c.text(
                pic.x + 4,
                pic.bottom() - 10,
                &format!("{:>3} C", t.round() as i32),
                if t < 2.0 { BRIGHT } else { DIM },
            );
        }
        let y = CAMBOX.bottom() - 13;
        c.hline(CAMBOX.x + 4, CAMBOX.right() - 5, y - 3, DIM);
        c.text(
            CAMBOX.x + 5,
            y,
            &format!("{} CAMERA", kit::key_label("1-3")),
            DIM,
        );
        if self.figure.is_some() {
            c.text_right(
                CAMBOX.right() - 5,
                y,
                "MOTION",
                if (time * 3.0) as i32 % 2 == 0 {
                    BRIGHT
                } else {
                    MID
                },
            );
        }
    }
}

/// Fills a (possibly concave) polygon, even-odd rule.
fn fill_poly(c: &mut PixelCanvas, pts: &[(i32, i32)], col: dust_engine::pixel::Color) {
    let (min_y, max_y) = pts.iter().fold((i32::MAX, i32::MIN), |(lo, hi), p| {
        (lo.min(p.1), hi.max(p.1))
    });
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
                c.hline(*a, *b, y, col);
            }
        }
    }
}

fn hash2(a: i32, b: i32) -> u32 {
    let mut x = (a as u32).wrapping_mul(0x9E37_79B1) ^ (b as u32).wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^ (x >> 13)
}

/// Pixel-art security camera pictures. All procedural; amber only on the mug and the cat's eyes.
fn draw_cam(
    c: &mut PixelCanvas,
    r: Rect,
    cam: usize,
    st: &Station,
    flags: &BTreeSet<String>,
    time: f32,
    tension: f32,
) {
    let cx = r.x + r.w / 2;
    let hor = r.y + r.h * 11 / 20;
    match cam {
        // DOCK: a long bay, the dock light, the cat, a cup.
        0 => {
            c.hline(r.x + 1, r.right() - 2, hor, DIM);
            // Gantry ribs receding to the right.
            for i in 0..7 {
                let x = r.x + 14 + i * 24;
                c.vline(x, r.y + 18, hor, DIM);
                c.hline(x, x + 12, r.y + 18, DIM);
            }
            // Floor lines converging on the dock light.
            let (lx, ly) = (r.right() - 34, hor);
            for k in 0..5 {
                c.line(r.x + 8 + k * 20, r.bottom() - 2, lx, ly, DIM);
            }
            let blink = (time * 1.6) as i32 % 2 == 0;
            c.circle(lx, ly - 14, 5, MID);
            c.fill_circle(lx, ly - 14, 2, if blink { BRIGHT } else { MID });
            c.vline(lx, ly - 9, ly, MID);
            // The cat on a crate.
            let (kx, ky) = (r.x + 46, hor + 18);
            c.rect(kx - 14, ky + 4, 40, 16, MID);
            c.fill_circle(kx + 6, ky - 2, 7, DIM);
            c.circle(kx + 6, ky - 2, 7, MID);
            c.polygon(
                &[(kx + 1, ky - 7), (kx + 2, ky - 13), (kx + 6, ky - 8)],
                MID,
            );
            c.polygon(
                &[(kx + 9, ky - 8), (kx + 12, ky - 13), (kx + 13, ky - 6)],
                MID,
            );
            let look = if st.figure.is_some() { -2 } else { 0 };
            for ex in [kx + 3, kx + 9] {
                c.set(ex + look, ky - 3, AMBER);
                c.set(ex + look + 1, ky - 3, AMBER);
            }
            // A cup by the light once Mara has been brought home.
            if flags.contains("home_WREN-4") {
                c.fill_rect(lx - 30, ly + 8, 5, 5, AMBER);
                c.hline(lx - 30, lx - 26, ly + 8, BRIGHT);
            }
        }
        // RELAY: a corridor to a door that does not stay shut.
        1 => {
            let (dx, dy, dw, dh) = (cx - 14, hor - 28, 28, 40);
            let (fx0, fy0, fx1, fy1) = (r.x + 2, r.y + 2, r.right() - 3, r.bottom() - 3);
            c.line(fx0, fy0, dx, dy, DIM);
            c.line(fx1, fy0, dx + dw, dy, DIM);
            c.line(fx0, fy1, dx, dy + dh, DIM);
            c.line(fx1, fy1, dx + dw, dy + dh, DIM);
            c.rect(dx, dy, dw, dh, MID);
            // Ceiling lights flicker toward the door.
            for k in 0..4 {
                let t = (k as f32 + 1.6) / 5.6;
                let y = (fy0 as f32 + (dy - fy0) as f32 * t) as i32;
                let on = hash2(k, (time * 6.0) as i32) % 9 != 0;
                if on {
                    let hw = (((1.0 - t) * 22.0) as i32).max(2);
                    c.hline(cx - hw, cx + hw, y + 3, MID);
                }
            }
            let open = flags.contains("read_anselm_log");
            if open {
                // The latch is open; a thin bright line of light down the gap.
                c.vline(dx + dw / 2, dy + 1, dy + dh - 1, BRIGHT);
            } else {
                c.fill_rect(
                    dx + dw - 6,
                    dy + dh / 2,
                    3,
                    3,
                    if (time * 2.0) as i32 % 2 == 0 {
                        BRIGHT
                    } else {
                        DIM
                    },
                );
            }
        }
        // BOOTH: the desk seen from the ceiling corner.
        _ => {
            c.rect(r.x + 30, hor - 6, r.w - 60, 14, MID);
            // Monitor glow.
            let glow = 0.6 + 0.4 * (time * 3.0).sin().abs();
            c.fill_rect(cx - 16, hor - 22, 32, 16, if glow > 0.8 { MID } else { DIM });
            c.rect(cx - 16, hor - 22, 32, 16, MID);
            // The figure stands right behind the chair, drawn first so the
            // chair and the keeper hide part of it.
            let mut ghost = None;
            if let Some(f) = st.figure {
                if f.cam == cam && hash2((time * 11.0) as i32, f.stage as i32) % 17 != 0 {
                    let (gx, gy, gh) = match f.stage {
                        1 => (cx + 32, hor + 30, 24),
                        2 => (cx + 20, hor + 34, 44),
                        _ => (cx + 13, hor + 36, 62),
                    };
                    critters::figure(c, gx, gy, gh, f.stage, -1, time);
                    ghost = Some((gx, gy, gh, f.stage));
                }
            }
            // Chair back with armrests.
            c.fill_rect(cx - 15, hor + 4, 30, 34, BLACK);
            for yy in (hor + 4)..(hor + 38) {
                for xx in (cx - 15)..(cx + 15) {
                    if (xx + yy) % 2 == 0 {
                        c.set(xx, yy, DIM);
                    }
                }
            }
            c.rect(cx - 15, hor + 4, 30, 34, MID);
            c.vline(cx - 18, hor + 22, hor + 38, MID);
            c.vline(cx + 18, hor + 22, hor + 38, MID);
            // The keeper, seen from behind: shoulders, neck, head, hair, headset.
            let sh = [(cx - 14, hor + 38), (cx - 13, hor + 25), (cx - 6, hor + 19), (cx + 6, hor + 19), (cx + 13, hor + 25), (cx + 14, hor + 38)];
            fill_poly(c, &sh, DIM);
            c.polygon(&sh, MID);
            c.fill_rect(cx - 2, hor + 14, 4, 6, DIM);
            c.fill_circle(cx, hor + 9, 6, DIM);
            for yy in (hor + 3)..=(hor + 15) {
                for xx in (cx - 6)..=(cx + 6) {
                    let (dx, dy) = (xx - cx, yy - (hor + 9));
                    if dx * dx + dy * dy <= 30 && (yy < hor + 11 || (xx + yy) % 2 == 0) && (xx + yy) % 2 == 0 {
                        c.set(xx, yy, MID);
                    }
                }
            }
            c.circle(cx, hor + 9, 6, MID);
            c.hline(cx - 6, cx + 6, hor + 10, BRIGHT);
            c.fill_rect(cx - 7, hor + 9, 2, 4, BRIGHT);
            c.fill_rect(cx + 6, hor + 9, 2, 4, BRIGHT);
            // Stage 3: the hand comes over the shoulder, in front.
            if let Some((gx, gy, gh, st3)) = ghost {
                if st3 >= 3 {
                    critters::arms(c, gx, gy, gh, st3, -1, time);
                }
            }
            // The mug.
            c.fill_rect(r.x + 48, hor - 10, 4, 4, AMBER);
        }
    }
    // The figure on the other cameras.
    if let Some(f) = st.figure {
        if f.cam == cam && cam != 2 {
            let (px, py, h) = match f.stage {
                1 => (cx, hor + 16, 16),
                2 => (cx + 3, hor + 30, 36),
                _ => (cx + 2, hor + 38, 70),
            };
            if hash2((time * 11.0) as i32, f.stage as i32) % 17 != 0 {
                critters::figure(c, px, py, h, f.stage, 0, time);
            }
        }
    }
    // Static, heavier as the night gets worse.
    let n = 40 + (tension * 160.0) as i32;
    let mut s = hash2((time * 30.0) as i32, cam as i32) | 1;
    for _ in 0..n {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        let x = r.x + 1 + (s % (r.w as u32 - 2)) as i32;
        let y = r.y + 1 + ((s >> 10) % (r.h as u32 - 2)) as i32;
        c.set(x, y, if s % 7 == 0 { MID } else { DIM });
    }
    // A rolling bar.
    let by = r.y + ((time * 22.0) as i32 % (r.h + 20)) - 10;
    if by > r.y && by < r.bottom() - 2 {
        c.hline(r.x + 1, r.right() - 2, by, DIM);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tick(s: &mut Station, secs: f32, input: &Input, active: bool) -> Vec<StationEvent> {
        let mut ev = Vec::new();
        for _ in 0..(secs / 0.05) as usize {
            ev.extend(s.update(0.05, input, active));
        }
        ev
    }

    #[test]
    fn defaults_fit_the_reactor_with_one_spare() {
        let s = Station::new(1);
        assert_eq!(s.levels(), [2, 2, 1]);
        assert_eq!(s.load(), 5);
        assert_eq!(s.beacon_scale(), 1.0);
        assert!(s.dish_power() > 0.9);
    }

    #[test]
    fn levels_change_with_arrows_and_clamp() {
        let mut s = Station::new(1);
        tick(&mut s, 0.05, &Input::with_pressed(&[Key::Right]), true);
        assert_eq!(s.want[BEACON], 3);
        tick(&mut s, 0.05, &Input::with_pressed(&[Key::Right]), true);
        assert_eq!(s.want[BEACON], 3, "three is the top");
        for _ in 0..5 {
            tick(&mut s, 0.05, &Input::with_pressed(&[Key::Left]), true);
        }
        assert_eq!(s.want[BEACON], 0);
        assert_eq!(s.beacon_scale(), 0.55);
        // Not while you are looking elsewhere.
        tick(&mut s, 0.05, &Input::with_pressed(&[Key::Right]), false);
        assert_eq!(s.want[BEACON], 0);
    }

    #[test]
    fn a_brownout_starves_the_dish_first_then_the_heat() {
        let mut s = Station::new(1);
        s.brownout = true;
        assert_eq!(s.capacity(), 3);
        let l = s.levels();
        assert_eq!(l.iter().sum::<u8>(), 3);
        assert_eq!(l[BEACON], 2, "the beacon is the last to go");
        assert_eq!(l[DISH], 0, "the dish is shed first");
        assert_eq!(l[HEAT], 1);
        s.brownout = false;
        assert_eq!(
            s.levels(),
            [2, 2, 1],
            "wanted levels come back with the power"
        );
    }

    #[test]
    fn the_authority_can_hold_a_breaker_and_the_rest_make_do() {
        let mut s = Station::new(1);
        s.brownout = true;
        s.forced = Some((DISH, 2));
        let l = s.levels();
        assert_eq!(l[DISH], 2);
        assert_eq!(l.iter().sum::<u8>(), 3);
        assert_eq!(l[BEACON], 1);
        assert!(s.beacon_scale() < 1.0);
    }

    #[test]
    fn a_tripped_breaker_is_off_and_needs_a_held_key() {
        let mut s = Station::new(1);
        assert!(s.trip(BEACON));
        assert!(!s.trip(BEACON), "already tripped");
        assert_eq!(s.levels()[BEACON], 0);
        assert_eq!(s.beacon_scale(), 0.55);
        // A tap does nothing.
        tick(&mut s, 0.3, &Input::with_held(&[Key::Enter]), true);
        assert!(s.tripped[BEACON]);
        // Letting go loses the progress.
        tick(&mut s, 1.0, &Input::default(), true);
        let ev = tick(&mut s, 1.3, &Input::with_held(&[Key::Enter]), true);
        assert!(ev.contains(&StationEvent::Reset(BEACON)));
        assert!(!s.tripped[BEACON]);
        assert!(s.levels()[BEACON] >= 1);
        // You cannot reset what you are not looking at.
        s.trip(HEAT);
        let ev = tick(&mut s, 3.0, &Input::with_held(&[Key::Enter]), false);
        assert!(ev.is_empty() && s.tripped[HEAT]);
    }

    #[test]
    fn faults_only_happen_when_switched_on_and_never_hit_a_forced_breaker() {
        let mut quiet = Station::new(3);
        assert!(tick(&mut quiet, 300.0, &Input::default(), false).is_empty());
        let mut s = Station::new(3);
        s.set_faults(true);
        s.forced = Some((DISH, 2));
        let ev = tick(&mut s, 400.0, &Input::default(), false);
        let trips: Vec<_> = ev
            .iter()
            .filter(|e| matches!(e, StationEvent::Tripped(_)))
            .collect();
        // Both unforced breakers trip once and stay tripped until somebody resets them.
        assert_eq!(trips.len(), 2, "{} trips", trips.len());
        assert!(!ev.contains(&StationEvent::Tripped(DISH)));
    }

    #[test]
    fn the_room_warms_and_cools_with_the_heater() {
        let mut s = Station::new(1);
        s.want[HEAT] = 0;
        tick(&mut s, 200.0, &Input::default(), false);
        assert!(s.temp < 6.0, "{}", s.temp);
        assert!(s.dread() > 0.0);
        s.want[HEAT] = 3;
        tick(&mut s, 200.0, &Input::default(), false);
        assert!(s.temp > 14.0, "{}", s.temp);
    }

    #[test]
    fn the_figure_only_steps_closer_when_you_look_away_and_come_back() {
        let mut s = Station::new(1);
        s.summon(1, 120.0);
        s.cam = 1;
        // Staring does nothing but wait.
        assert!(tick(&mut s, 2.0, &Input::default(), true).is_empty());
        assert_eq!(s.figure.unwrap().stage, 1);
        // Look away for a while, then back.
        tick(&mut s, 4.0, &Input::default(), false);
        let ev = tick(&mut s, 0.1, &Input::default(), true);
        assert_eq!(ev, vec![StationEvent::FigureStep(2)]);
        // A short glance away is not enough.
        tick(&mut s, 1.0, &Input::default(), false);
        assert!(tick(&mut s, 0.1, &Input::default(), true).is_empty());
        // A different camera does not count as looking.
        s.cam = 0;
        tick(&mut s, 4.0, &Input::default(), true);
        s.cam = 1;
        let ev = tick(&mut s, 0.1, &Input::default(), true);
        assert_eq!(ev, vec![StationEvent::FigureStep(3)]);
        // At stage three, watching it long enough brings it to the glass, then it is gone.
        let ev = tick(&mut s, 3.5, &Input::default(), true);
        assert!(ev.contains(&StationEvent::FigureClose));
        assert!(ev.contains(&StationEvent::FigureGone));
        assert!(s.figure.is_none());
    }

    #[test]
    fn an_unwatched_figure_just_fades() {
        let mut s = Station::new(1);
        s.summon(0, 5.0);
        let ev = tick(&mut s, 6.0, &Input::default(), false);
        assert_eq!(ev, vec![StationEvent::FigureGone]);
    }

    #[test]
    fn draws_every_camera_in_every_state() {
        let mut c = PixelCanvas::new(320, 200);
        let mut flags = BTreeSet::new();
        for cam in 0..3 {
            for stage in 0..4u8 {
                let mut s = Station::new(1);
                s.cam = cam;
                if stage > 0 {
                    s.summon(cam, 50.0);
                    s.figure.as_mut().unwrap().stage = stage;
                }
                s.trip(DISH);
                s.brownout = stage == 2;
                s.draw(&mut c, &flags, 1.3, 0.5);
            }
        }
        flags.insert("home_WREN-4".into());
        flags.insert("read_anselm_log".into());
        let mut s = Station::new(1);
        for cam in 0..3 {
            s.cam = cam;
            s.draw(&mut c, &flags, 2.0, 0.9);
        }
    }
}

/// Draws one camera with the figure at `stage` (0 = none); used by the art preview.
#[cfg(test)]
pub(crate) fn preview_cam(c: &mut PixelCanvas, r: Rect, cam: usize, stage: u8, time: f32) {
    let mut st = Station::new(1);
    if stage > 0 {
        st.figure = Some(Figure {
            cam,
            stage,
            life: 10.0,
            away: 0.0,
            watching: 0.0,
        });
    }
    draw_cam(c, r, cam, &st, &BTreeSet::new(), time, 0.3);
}
