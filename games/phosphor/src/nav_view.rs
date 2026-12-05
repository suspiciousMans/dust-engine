//! NAV screen: the radar plot and the traffic panel.

use dust_engine::pixel::{Color, PixelCanvas};
use glam::Vec2;

use crate::chrome::CONTENT;
use crate::kit::{self, Rect};
use crate::nav::{Nav, ShipState, DOCK_R, PLOT_H, PLOT_W, STATION};
use crate::palette::*;
use crate::story::Story;

/// Top-left of the plot's drawable area on the canvas.
pub const PLOT_X: i32 = 7;
pub const PLOT_Y: i32 = 33;
const PLOT_PANEL: Rect = Rect::new(4, CONTENT.y, 236, 136);
const SIDE_PANEL: Rect = Rect::new(243, CONTENT.y, 73, 136);

pub fn to_plot(p: Vec2) -> (i32, i32) {
    (PLOT_X + p.x.round() as i32, PLOT_Y + p.y.round() as i32)
}

pub fn plot_from_canvas(p: Vec2) -> Vec2 {
    Vec2::new(p.x - PLOT_X as f32, p.y - PLOT_Y as f32)
}

pub fn in_plot(p: Vec2) -> bool {
    let q = plot_from_canvas(p);
    q.x >= 0.0 && q.y >= 0.0 && q.x < PLOT_W && q.y < PLOT_H
}

fn ring(c: &mut PixelCanvas, center: Vec2, r: f32, every: i32, col: Color) {
    let steps = (r * 4.0) as i32 + 8;
    for i in 0..steps {
        if i % every != 0 {
            continue;
        }
        let a = i as f32 / steps as f32 * std::f32::consts::TAU;
        let p = center + Vec2::new(a.cos(), a.sin()) * r;
        if p.x >= 0.0 && p.y >= 0.0 && p.x < PLOT_W && p.y < PLOT_H {
            let (x, y) = to_plot(p);
            c.set(x, y, col);
        }
    }
}

/// Places map labels so they never sit on each other, on the station or
/// off the plot: tries right of the mark, then left, then above and below.
struct Labels {
    placed: Vec<Rect>,
    queue: Vec<(i32, i32, Vec<(String, Color)>)>,
}

impl Labels {
    fn new() -> Self {
        Self {
            placed: Vec::new(),
            queue: Vec::new(),
        }
    }
    fn reserve(&mut self, r: Rect) {
        self.placed.push(r);
    }
    fn add(&mut self, x: i32, y: i32, lines: Vec<(String, Color)>) {
        if !lines.is_empty() {
            self.queue.push((x, y, lines));
        }
    }
    fn hits(&self, r: Rect) -> bool {
        self.placed
            .iter()
            .any(|p| r.x < p.right() && p.x < r.right() && r.y < p.bottom() && p.y < r.bottom())
    }
    fn flush(mut self, c: &mut PixelCanvas) {
        let area = Rect::new(PLOT_X, PLOT_Y, PLOT_W as i32, PLOT_H as i32);
        let queue = std::mem::take(&mut self.queue);
        for (x, y, lines) in queue {
            let w = lines
                .iter()
                .map(|(t, _)| PixelCanvas::text_width(t))
                .max()
                .unwrap_or(0);
            let h = lines.len() as i32 * 9 - 2;
            let tries = [
                (x + 7, y - 3),
                (x - 7 - w, y - 3),
                (x + 7, y - 4 - h),
                (x + 7, y + 6),
                (x - 7 - w, y - 4 - h),
                (x - 7 - w, y + 6),
                (x - w / 2, y - 7 - h),
                (x - w / 2, y + 7),
            ];
            let fits = |r: Rect| {
                r.x >= area.x
                    && r.y >= area.y
                    && r.right() <= area.right()
                    && r.bottom() <= area.bottom()
            };
            let pick = tries
                .iter()
                .map(|(lx, ly)| Rect::new(*lx, *ly, w + 1, h + 1))
                .find(|r| fits(*r) && !self.hits(*r))
                .or_else(|| {
                    tries
                        .iter()
                        .map(|(lx, ly)| Rect::new(*lx, *ly, w + 1, h + 1))
                        .find(|r| fits(*r))
                })
                .unwrap_or(Rect::new(
                    (x + 7).clamp(area.x, area.right() - w - 1),
                    (y - 3).clamp(area.y, area.bottom() - h - 1),
                    w + 1,
                    h + 1,
                ));
            for (i, (t, col)) in lines.iter().enumerate() {
                c.text(pick.x, pick.y + i as i32 * 9, t, *col);
            }
            self.placed.push(pick);
        }
    }
}

pub fn draw(c: &mut PixelCanvas, nav: &Nav, story: &Story, cursor: Option<Vec2>, time: f32) {
    kit::panel(c, PLOT_PANEL, &format!("NAV  {}", story.belt), true);
    let mut labels = Labels::new();
    {
        let (x, y) = to_plot(STATION);
        labels.reserve(Rect::new(x - 6, y - 6, 13, 13));
        labels.reserve(Rect::new(x - 5, y + 10, 12, 7));
        labels.reserve(Rect::new(PLOT_X + 3, PLOT_Y + PLOT_H as i32 - 9, 24, 7));
    }

    // Reference grid: dim crosses every 40 px, dots every 20.
    for gx in (0..PLOT_W as i32).step_by(20) {
        for gy in (0..PLOT_H as i32).step_by(20) {
            let (x, y) = to_plot(Vec2::new(gx as f32, gy as f32));
            c.set(x, y, DIM);
            if gx % 40 == 0 && gy % 40 == 0 {
                c.hline(x - 1, x + 1, y, DIM);
                c.vline(x, y - 1, y + 1, DIM);
            }
        }
    }
    for r in [40.0, 80.0, 120.0, 160.0] {
        ring(c, STATION, r, 3, DIM);
    }
    // The gate the ships come in through.
    c.vline(PLOT_X - 1, PLOT_Y + 6, PLOT_Y + PLOT_H as i32 - 7, MID);
    c.text(PLOT_X + 3, PLOT_Y + PLOT_H as i32 - 9, "GATE", DIM);

    // Sweep arm with a dithered wake.
    let arm = |a: f32, len: f32| STATION + Vec2::new(a.cos(), a.sin()) * len;
    for k in 1..=7 {
        let a = nav.sweep - k as f32 * 0.045;
        for i in (6..95).step_by(2) {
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
    let mut len = 0.0;
    while len < nav.tune.sweep_range {
        let p = arm(nav.sweep, len);
        if p.x < 0.0 || p.y < 0.0 || p.x >= PLOT_W || p.y >= PLOT_H {
            break;
        }
        let (x, y) = to_plot(p);
        c.set(x, y, BRIGHT);
        len += 1.0;
    }
    if let Some(r) = nav.pulse {
        ring(c, STATION, r, 1, BRIGHT);
    }

    // Rocks: only what the beacon touched recently.
    for r in &nav.rocks {
        if r.glow < 0.04 {
            continue;
        }
        let col = if r.glow > 0.66 {
            BRIGHT
        } else if r.glow > 0.3 {
            MID
        } else {
            DIM
        };
        let pts: Vec<(i32, i32)> = r.outline().iter().map(|p| to_plot(*p)).collect();
        c.polygon(&pts, col);
        if r.glow > 0.8 {
            let (x, y) = to_plot(r.pos);
            c.fill_circle(x, y, (r.radius * 0.45) as i32, MID);
        }
    }

    // Unidentified contacts.
    for g in &nav.ghosts {
        if g.alpha() <= 0.02 {
            continue;
        }
        let (x, y) = to_plot(g.pos);
        let col = if g.alpha() > 0.6 {
            BRIGHT
        } else if g.alpha() > 0.3 {
            MID
        } else {
            DIM
        };
        c.rect(x - 2, y - 2, 5, 5, col);
        if g.alpha() > 0.4 {
            labels.add(x, y, vec![(g.label.clone(), col)]);
        }
    }

    // Ships and their corridors.
    for (i, ship) in nav.ships.iter().enumerate() {
        let sel = nav.selected == Some(i);
        match ship.state {
            ShipState::Lost => {
                let (x, y) = to_plot(ship.pos);
                if ship.gone_for < 3.0 {
                    let spread = (ship.gone_for * 9.0) as i32 + 2;
                    for k in 0..8 {
                        let a = k as f32 * 0.785 + 0.3;
                        c.set(
                            x + (a.cos() * spread as f32) as i32,
                            y + (a.sin() * spread as f32) as i32,
                            if ship.gone_for < 1.5 { BRIGHT } else { DIM },
                        );
                    }
                }
                labels.add(x, y, vec![(ship.callsign.clone(), DIM)]);
                continue;
            }
            ShipState::Docked => continue,
            _ => {}
        }
        let mut prev = ship.pos;
        for (w, wp) in ship.waypoints.iter().enumerate().skip(ship.next) {
            let (ax, ay) = to_plot(prev);
            let (bx, by) = to_plot(*wp);
            c.dotted_line(ax, ay, bx, by, 2, if sel { BRIGHT } else { MID });
            if sel {
                let d = (*wp - prev).normalize_or_zero();
                let n = Vec2::new(-d.y, d.x) * 6.0;
                let (a1, a2, b1, b2) = (
                    to_plot(prev + n),
                    to_plot(prev - n),
                    to_plot(*wp + n),
                    to_plot(*wp - n),
                );
                c.dotted_line(a1.0, a1.1, b1.0, b1.1, 4, DIM);
                c.dotted_line(a2.0, a2.1, b2.0, b2.1, 4, DIM);
            }
            if !(w + 1 == ship.waypoints.len() && ship.locked) {
                c.rect(bx - 1, by - 1, 3, 3, if sel { BRIGHT } else { MID });
            }
            prev = *wp;
        }
        let (x, y) = to_plot(ship.pos);
        let h = ship.heading();
        let n = Vec2::new(-h.y, h.x);
        c.polygon(
            &[
                to_plot(ship.pos + h * 4.0),
                to_plot(ship.pos - h * 2.5 + n * 2.5),
                to_plot(ship.pos - h * 2.5 - n * 2.5),
            ],
            BRIGHT,
        );
        let mut lines = vec![(ship.callsign.clone(), if sel { BRIGHT } else { MID })];
        if ship.state == ShipState::Holding {
            // The status keeps its slot while it blinks, so the label never jumps.
            let on = (time * 2.0) as i32 % 2 == 0;
            let word = if ship.waypoints.is_empty() {
                "AWAITING LANE"
            } else {
                "HOLDING"
            };
            lines.push((word.to_string(), if on { MID } else { DIM }));
        }
        labels.add(x, y, lines);
        labels.reserve(Rect::new(x - 4, y - 4, 9, 9));
        if sel {
            kit::brackets(c, Rect::new(x - 6, y - 6, 13, 13), 3, BRIGHT);
        }
    }

    // Station and dock.
    let (x, y) = to_plot(STATION);
    c.circle(x, y, DOCK_R as i32, MID);
    c.polygon(&[(x, y - 4), (x + 4, y), (x, y + 4), (x - 4, y)], BRIGHT);
    c.fill_rect(x - 1, y - 1, 3, 3, BRIGHT);
    c.text(x - 5, y + 10, "V7", BRIGHT);

    labels.flush(c);

    // Cursor and the waypoint it would place.
    if let Some(cur) = cursor {
        if let Some(ship) = nav.selected_ship() {
            if ship.active() && !ship.locked {
                let from = ship.waypoints.last().copied().unwrap_or(ship.pos);
                let (ax, ay) = to_plot(from);
                let (bx, by) = to_plot(cur);
                c.dotted_line(ax, ay, bx, by, 4, DIM);
            }
        }
        let (x, y) = to_plot(cur);
        c.hline(x - 4, x - 2, y, BRIGHT);
        c.hline(x + 2, x + 4, y, BRIGHT);
        c.vline(x, y - 4, y - 2, BRIGHT);
        c.vline(x, y + 2, y + 4, BRIGHT);
        if cur.distance(STATION) <= DOCK_R + 5.0 {
            c.text(x + 6, y + 6, "DOCK", BRIGHT);
        }
    }

    side(c, nav);
}

/// Rows in the traffic list (ships out there first, else the latest finished) and
/// how many ships are active.
const TRAFFIC_ROWS: usize = 3;

fn traffic_rows(nav: &Nav) -> (Vec<usize>, usize) {
    const ROWS: usize = TRAFFIC_ROWS;
    let mut shown: Vec<usize> = nav
        .ships
        .iter()
        .enumerate()
        .filter(|(_, s)| s.active())
        .map(|(i, _)| i)
        .collect();
    let active = shown.len();
    if let Some(sel) = nav.selected.filter(|s| {
        shown.len() > ROWS && shown.iter().position(|i| i == s).is_some_and(|p| p >= ROWS)
    }) {
        shown.insert(ROWS - 1, sel);
        shown.dedup();
    }
    shown.truncate(ROWS);
    if shown.len() < ROWS {
        let mut done: Vec<usize> = nav
            .ships
            .iter()
            .enumerate()
            .filter(|(_, s)| !s.active())
            .map(|(i, _)| i)
            .collect();
        done.reverse();
        shown.extend(done.into_iter().take(ROWS - shown.len()));
    }
    (shown, active)
}

/// The ship whose traffic row is under the mouse.
pub fn traffic_hit(nav: &Nav, p: Vec2) -> Option<usize> {
    let inner = SIDE_PANEL.inset(4);
    let (shown, _) = traffic_rows(nav);
    shown.iter().enumerate().find_map(|(k, i)| {
        let r = Rect::new(inner.x, inner.y + 3 + k as i32 * 22, inner.w, 21);
        (r.contains(p) && nav.ships[*i].active()).then_some(*i)
    })
}

/// The pulse readout at the foot of the side panel fires the beacon when clicked.
pub fn pulse_hit(p: Vec2) -> bool {
    let inner = SIDE_PANEL.inset(4);
    let by = SIDE_PANEL.bottom() - 52;
    Rect::new(inner.x, by + 20, inner.w, 20).contains(p)
}

fn side(c: &mut PixelCanvas, nav: &Nav) {
    let inner = kit::panel(c, SIDE_PANEL, "TRAFFIC", false);
    let mut y = inner.y + 3;
    if nav.ships.is_empty() {
        c.text(inner.x, y, "NO CONTACTS", DIM);
    }
    let (shown, active) = traffic_rows(nav);
    for i in shown.iter().copied() {
        let ship = &nav.ships[i];
        let sel = nav.selected == Some(i);
        let status = match ship.state {
            ShipState::Holding if ship.waypoints.is_empty() => "NEEDS LANE",
            ShipState::Holding => "HOLDING",
            ShipState::Underway => "UNDERWAY",
            ShipState::Docked => "HOME",
            ShipState::Lost => "LOST",
        };
        kit::row(
            c,
            Rect::new(inner.x, y, inner.w, 9),
            sel,
            &ship.callsign,
            "",
        );
        c.text(
            inner.x + 3,
            y + 10,
            status,
            if ship.state == ShipState::Lost {
                DIM
            } else if sel {
                BRIGHT
            } else {
                MID
            },
        );
        y += 22;
    }
    if active > TRAFFIC_ROWS {
        c.text_right(
            inner.right(),
            SIDE_PANEL.bottom() - 62,
            &format!("+{} MORE", active - TRAFFIC_ROWS),
            DIM,
        );
    }

    let by = SIDE_PANEL.bottom() - 52;
    c.hline(inner.x, inner.right() - 1, by - 3, DIM);
    kit::kv(
        c,
        inner.x,
        by,
        inner.w,
        "HOME",
        &nav.stats.home.to_string(),
        BRIGHT,
    );
    kit::kv(
        c,
        inner.x,
        by + 9,
        inner.w,
        "LOST",
        &nav.stats.lost.to_string(),
        if nav.stats.lost > 0 { BRIGHT } else { DIM },
    );
    let ready = 1.0 - nav.pulse_cooldown / nav.tune.pulse_cooldown;
    c.text(
        inner.x,
        by + 22,
        if nav.pulse_cooldown <= 0.0 {
            "PULSE READY"
        } else {
            "CHARGING"
        },
        if ready >= 1.0 { BRIGHT } else { MID },
    );
    kit::meter(
        c,
        Rect::new(inner.x, by + 31, inner.w, 7),
        ready,
        if ready >= 1.0 { BRIGHT } else { MID },
    );
}
