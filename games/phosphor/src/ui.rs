//! Terminal chrome and the NAV screen, drawn into a 320x200 pixel canvas
//! using only the four greens.

use dust_engine::pixel::{Color, PixelCanvas};
use glam::Vec2;

use crate::nav::{Nav, ShipState, AFTERGLOW, DOCK_R, PLOT_H, PLOT_W, PULSE_COOLDOWN, STATION, SWEEP_PERIOD};
use crate::palette::*;

pub const W: i32 = 320;
pub const H: i32 = 200;
/// Top-left of the radar plot on the canvas.
pub const PLOT_X: i32 = 4;
pub const PLOT_Y: i32 = 25;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Nav,
    Survey,
    Station,
    Comms,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Nav, Tab::Survey, Tab::Station, Tab::Comms];
    pub fn label(self) -> &'static str {
        match self {
            Tab::Nav => "NAV",
            Tab::Survey => "SURVEY",
            Tab::Station => "STATION",
            Tab::Comms => "COMMS",
        }
    }
}

/// A scrolling radio/system log; the newest line types itself out.
#[derive(Default)]
pub struct Log {
    lines: Vec<String>,
    typed: f32,
}

impl Log {
    pub fn push(&mut self, s: impl Into<String>) {
        self.lines.push(s.into());
        self.typed = 0.0;
    }
    pub fn tick(&mut self, dt: f32) {
        self.typed += dt * 55.0;
    }
    pub fn last_lines(&self, n: usize) -> impl Iterator<Item = (usize, &str)> {
        let start = self.lines.len().saturating_sub(n);
        self.lines[start..].iter().enumerate().map(move |(i, s)| (start + i, s.as_str()))
    }
    pub fn len(&self) -> usize {
        self.lines.len()
    }
}

fn to_plot(p: Vec2) -> (i32, i32) {
    (PLOT_X + p.x.round() as i32, PLOT_Y + p.y.round() as i32)
}

pub fn plot_from_canvas(x: f32, y: f32) -> Vec2 {
    Vec2::new(x - PLOT_X as f32, y - PLOT_Y as f32)
}

pub fn in_plot(x: f32, y: f32) -> bool {
    let p = plot_from_canvas(x, y);
    p.x >= 0.0 && p.y >= 0.0 && p.x < PLOT_W && p.y < PLOT_H
}

fn brackets(c: &mut PixelCanvas, x: i32, y: i32, w: i32, h: i32, len: i32, col: Color) {
    for (cx, dx) in [(x, 1), (x + w - 1, -1)] {
        for (cy, dy) in [(y, 1), (y + h - 1, -1)] {
            c.hline(cx, cx + dx * (len - 1), cy, col);
            c.vline(cx, cy, cy + dy * (len - 1), col);
        }
    }
}

pub fn header(c: &mut PixelCanvas, station: &str, night: usize, clock_min: f32) {
    c.text(5, 2, &format!("{station} BEACON STATION"), BRIGHT);
    let m = clock_min as i32;
    let t = format!("NIGHT {:02}  {:02}:{:02}", night + 1, (22 + m / 60) % 24, m % 60);
    c.text_right(W - 5, 2, &t, MID);
    c.hline(3, W - 4, 11, DIM);
}

pub fn tabs(c: &mut PixelCanvas, active: Tab) {
    let mut x = 4;
    for (i, tab) in Tab::ALL.iter().enumerate() {
        let label = format!("F{} {}", i + 1, tab.label());
        let w = PixelCanvas::text_width(&label) + 8;
        if *tab == active {
            c.fill_rect(x, 13, w, 10, BRIGHT);
            c.text(x + 4, 14, &label, BLACK);
        } else {
            c.rect(x, 13, w, 10, DIM);
            c.text(x + 4, 14, &label, MID);
        }
        x += w + 3;
    }
    c.text_right(W - 5, 14, "PULSE:SPC", DIM);
}

pub fn log_box(c: &mut PixelCanvas, log: &Log, time: f32) {
    c.rect(4, 168, W - 8, 30, DIM);
    let n = log.len();
    for (row, (idx, line)) in log.last_lines(3).enumerate() {
        let is_new = idx + 1 == n;
        let shown = if is_new { (log.typed as usize).min(line.chars().count()) } else { line.chars().count() };
        let text: String = line.chars().take(shown).collect();
        let col = if is_new { BRIGHT } else if idx + 2 == n { MID } else { DIM };
        let y = 171 + row as i32 * 8;
        let end = c.text(8, y, &text, col);
        if is_new && ((time * 2.0) as i32 % 2 == 0 || shown < line.chars().count()) {
            c.fill_rect(end, y, 5, 7, BRIGHT);
        }
    }
}

pub fn nav_screen(c: &mut PixelCanvas, nav: &Nav, cursor: Vec2, cursor_on: bool, story: &crate::story::Story, time: f32) {
    // Frame.
    c.rect(PLOT_X - 1, PLOT_Y - 1, PLOT_W as i32 + 2, PLOT_H as i32 + 2, MID);
    brackets(c, PLOT_X - 3, PLOT_Y - 3, PLOT_W as i32 + 6, PLOT_H as i32 + 6, 5, BRIGHT);

    // Grid and range rings (dim).
    for gx in (0..PLOT_W as i32).step_by(20) {
        for gy in (0..PLOT_H as i32).step_by(20) {
            let (x, y) = to_plot(Vec2::new(gx as f32, gy as f32));
            c.set(x, y, DIM);
            if gx % 40 == 0 && gy % 40 == 0 {
                c.set(x - 1, y, DIM);
                c.set(x + 1, y, DIM);
                c.set(x, y - 1, DIM);
                c.set(x, y + 1, DIM);
            }
        }
    }
    for r in [40, 80, 120, 160] {
        let steps = r * 2;
        for i in 0..steps {
            let a = i as f32 / steps as f32 * std::f32::consts::TAU;
            if i % 3 != 0 {
                continue;
            }
            let p = STATION + Vec2::new(a.cos(), a.sin()) * r as f32;
            if p.x >= 0.0 && p.y >= 0.0 && p.x < PLOT_W && p.y < PLOT_H {
                let (x, y) = to_plot(p);
                c.set(x, y, DIM);
            }
        }
    }
    c.text(PLOT_X + 3, PLOT_Y + 3, &format!("SECTOR {}", story.belt), DIM);

    // Gate marker.
    c.text(PLOT_X + 3, PLOT_Y + PLOT_H as i32 - 10, "GATE", DIM);
    c.vline(PLOT_X, PLOT_Y + 8, PLOT_Y + PLOT_H as i32 - 12, MID);

    // Beacon sweep arm with a dithered wake behind it.
    let arm = |a: f32, len: f32| STATION + Vec2::new(a.cos(), a.sin()) * len;
    for k in 1..=7 {
        let a = nav.sweep - k as f32 * 0.045;
        let steps = 90;
        for i in (6..steps).step_by(2) {
            let p = arm(a, i as f32 * 2.0);
            if p.x < 0.0 || p.y < 0.0 || p.x >= PLOT_W || p.y >= PLOT_H {
                break;
            }
            let (x, y) = to_plot(p);
            if k <= 2 || (x + y + k) % 2 == 0 {
                c.set(x, y, if k <= 2 { MID } else { DIM });
            }
        }
    }
    let end = arm(nav.sweep, 190.0);
    let mut len = 0.0;
    while len < 190.0 {
        let p = arm(nav.sweep, len);
        if p.x < 0.0 || p.y < 0.0 || p.x >= PLOT_W || p.y >= PLOT_H {
            break;
        }
        let (x, y) = to_plot(p);
        c.set(x, y, BRIGHT);
        len += 1.0;
    }
    let _ = end;

    // Manual pulse ring.
    if let Some(r) = nav.pulse {
        let steps = (r * 4.0) as i32 + 8;
        for i in 0..steps {
            let a = i as f32 / steps as f32 * std::f32::consts::TAU;
            let p = STATION + Vec2::new(a.cos(), a.sin()) * r;
            if p.x >= 0.0 && p.y >= 0.0 && p.x < PLOT_W && p.y < PLOT_H {
                let (x, y) = to_plot(p);
                c.set(x, y, BRIGHT);
            }
        }
    }

    // Rocks: only what the beacon has recently touched.
    for r in &nav.rocks {
        if r.glow < 0.04 {
            continue;
        }
        let col = if r.glow > 0.66 { BRIGHT } else if r.glow > 0.3 { MID } else { DIM };
        let pts: Vec<(i32, i32)> = r.outline().iter().map(|p| to_plot(*p)).collect();
        c.polygon(&pts, col);
        if r.glow > 0.8 {
            // Fresh echo: fill the core.
            let (x, y) = to_plot(r.pos);
            c.fill_circle(x, y, (r.radius * 0.45) as i32, MID);
        }
    }

    // Corridors and ships.
    for (i, ship) in nav.ships.iter().enumerate() {
        let sel = nav.selected == Some(i);
        match ship.state {
            ShipState::Lost => {
                let (x, y) = to_plot(ship.pos);
                let spread = (ship.gone_for * 9.0) as i32 + 2;
                if ship.gone_for < 3.0 {
                    for k in 0..8 {
                        let a = k as f32 * 0.785 + 0.3;
                        c.set(x + (a.cos() * spread as f32) as i32, y + (a.sin() * spread as f32) as i32, if ship.gone_for < 1.5 { BRIGHT } else { DIM });
                    }
                }
                c.text(x + 6, y - 3, &ship.callsign, DIM);
                continue;
            }
            ShipState::Docked => continue,
            _ => {}
        }

        // Corridor: dotted centre line, dim edges.
        let mut prev = ship.pos;
        for (w, wp) in ship.waypoints.iter().enumerate().skip(ship.next) {
            let (ax, ay) = to_plot(prev);
            let (bx, by) = to_plot(*wp);
            c.dotted_line(ax, ay, bx, by, 2, if sel { BRIGHT } else { MID });
            if sel {
                let d = (*wp - prev).normalize_or_zero();
                let n = Vec2::new(-d.y, d.x) * 6.0;
                let (a1, a2) = (to_plot(prev + n), to_plot(prev - n));
                let (b1, b2) = (to_plot(*wp + n), to_plot(*wp - n));
                c.dotted_line(a1.0, a1.1, b1.0, b1.1, 4, DIM);
                c.dotted_line(a2.0, a2.1, b2.0, b2.1, 4, DIM);
            }
            let last = w + 1 == ship.waypoints.len();
            if !(last && ship.locked) {
                c.rect(bx - 1, by - 1, 3, 3, if sel { BRIGHT } else { MID });
            }
            prev = *wp;
        }

        // The ship: a small arrow pointing along its heading.
        let (x, y) = to_plot(ship.pos);
        let h = ship.heading();
        let n = Vec2::new(-h.y, h.x);
        let tip = ship.pos + h * 4.0;
        let l = ship.pos - h * 2.5 + n * 2.5;
        let r = ship.pos - h * 2.5 - n * 2.5;
        c.polygon(&[to_plot(tip), to_plot(l), to_plot(r)], BRIGHT);
        c.set(x, y, BRIGHT);
        c.text(x + 7, y - 3, &ship.callsign, if sel { BRIGHT } else { MID });
        if sel {
            brackets(c, x - 6, y - 6, 13, 13, 3, BRIGHT);
        }
        if ship.state == ShipState::Holding {
            let blink = (time * 2.0) as i32 % 2 == 0;
            if blink {
                let msg = if ship.waypoints.is_empty() { "AWAITING CORRIDOR" } else { "HOLDING" };
                c.text(x + 7, y + 6, msg, MID);
            }
        }
    }

    // Station and dock.
    let (x, y) = to_plot(STATION);
    c.circle(x, y, DOCK_R as i32, MID);
    c.polygon(&[(x, y - 4), (x + 4, y), (x, y + 4), (x - 4, y)], BRIGHT);
    c.fill_rect(x - 1, y - 1, 3, 3, BRIGHT);
    c.text(x - 8, y + 10, "V7", BRIGHT);

    // Cursor and the waypoint it would place.
    if cursor_on {
        if let Some(ship) = nav.selected_ship() {
            if ship.active() && !ship.locked {
                let from = ship.waypoints.last().copied().unwrap_or(ship.pos);
                let (ax, ay) = to_plot(from);
                let (bx, by) = to_plot(cursor);
                c.dotted_line(ax, ay, bx, by, 4, DIM);
            }
        }
        let (x, y) = to_plot(cursor);
        c.hline(x - 4, x - 2, y, BRIGHT);
        c.hline(x + 2, x + 4, y, BRIGHT);
        c.vline(x, y - 4, y - 2, BRIGHT);
        c.vline(x, y + 2, y + 4, BRIGHT);
        if cursor.distance(STATION) <= DOCK_R + 5.0 {
            c.text(x + 6, y + 6, "DOCK", BRIGHT);
        }
    }

    side_panel(c, nav);
}

fn side_panel(c: &mut PixelCanvas, nav: &Nav) {
    let x0 = PLOT_X + PLOT_W as i32 + 5;
    let w = W - x0 - 4;
    c.rect(x0, PLOT_Y - 1, w, PLOT_H as i32 + 2, DIM);
    c.text(x0 + 4, PLOT_Y + 3, "TRAFFIC", BRIGHT);
    c.hline(x0 + 3, x0 + w - 4, PLOT_Y + 12, DIM);

    let mut y = PLOT_Y + 16;
    if nav.ships.is_empty() {
        c.text(x0 + 4, y, "NO CONTACTS", DIM);
    }
    for (i, ship) in nav.ships.iter().enumerate() {
        let sel = nav.selected == Some(i);
        let col = if sel { BRIGHT } else { MID };
        if sel {
            c.text(x0 + 3, y, ">", BRIGHT);
        }
        c.text(x0 + 10, y, &ship.callsign, col);
        let status = match ship.state {
            ShipState::Holding if ship.waypoints.is_empty() => "NEEDS LANE",
            ShipState::Holding => "HOLDING",
            ShipState::Underway => "UNDERWAY",
            ShipState::Docked => "HOME",
            ShipState::Lost => "LOST",
        };
        c.text(x0 + 10, y + 8, status, if ship.state == ShipState::Lost { DIM } else { col });
        y += 20;
    }

    // Tally.
    let ty = PLOT_Y + PLOT_H as i32 - 60;
    c.hline(x0 + 3, x0 + w - 4, ty - 3, DIM);
    c.text(x0 + 4, ty, &format!("HOME {:>3}", nav.stats.home), MID);
    c.text(x0 + 4, ty + 8, &format!("LOST {:>3}", nav.stats.lost), if nav.stats.lost > 0 { MID } else { DIM });
    c.text(x0 + 4, ty + 16, &format!("CR {:>6}", nav.stats.credits), BRIGHT);

    // Beacon readiness bar.
    let by = PLOT_Y + PLOT_H as i32 - 11;
    let ready = 1.0 - nav.pulse_cooldown / PULSE_COOLDOWN;
    c.text(x0 + 4, by - 9, if nav.pulse_cooldown <= 0.0 { "BEACON READY" } else { "CHARGING" }, MID);
    c.rect(x0 + 4, by + 1, w - 8, 6, DIM);
    c.fill_rect(x0 + 5, by + 2, ((w - 10) as f32 * ready.clamp(0.0, 1.0)) as i32, 4, if ready >= 1.0 { BRIGHT } else { MID });

    let _ = (SWEEP_PERIOD, AFTERGLOW);
}

/// A dead console tab: static and a blinking notice.
pub fn offline_screen(c: &mut PixelCanvas, tab: Tab, time: f32, seed: u32) {
    let (x, y, w, h) = (PLOT_X, PLOT_Y, PLOT_W as i32 + 5 + (W - PLOT_X - PLOT_W as i32 - 9), PLOT_H as i32);
    c.rect(x - 1, y - 1, w + 2, h + 2, MID);
    let mut s = seed.wrapping_mul(2654435761).wrapping_add((time * 24.0) as u32 * 40503);
    for yy in 0..h {
        for xx in 0..w {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            if s % 23 == 0 {
                c.set(x + xx, y + yy, if s % 5 == 0 { MID } else { DIM });
            }
        }
    }
    c.fill_rect(x + w / 2 - 60, y + h / 2 - 12, 120, 24, BLACK);
    c.rect(x + w / 2 - 60, y + h / 2 - 12, 120, 24, MID);
    c.text_centered(x + w / 2, y + h / 2 - 7, &format!("{} OFFLINE", tab.label()), if (time * 1.5) as i32 % 2 == 0 { BRIGHT } else { MID });
    c.text_centered(x + w / 2, y + h / 2 + 3, "NO SIGNAL", DIM);
}

pub fn boot_screen(c: &mut PixelCanvas, lines: &[String], t: f32) {
    let mut chars = (t * 38.0) as usize;
    let mut y = 20;
    for line in lines {
        let n = line.chars().count();
        let shown = chars.min(n);
        let text: String = line.chars().take(shown).collect();
        let first = y == 20;
        let end = c.text(12, y, &text, if first { BRIGHT } else { MID });
        if chars < n + 1 && chars > 0 || (chars == 0 && y == 20) {
            c.fill_rect(end, y, 5, 7, BRIGHT);
        }
        chars = chars.saturating_sub(n + 6);
        y += 10;
        if shown < n {
            break;
        }
    }
}
