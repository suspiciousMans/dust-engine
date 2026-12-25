//! Every screen, drawn onto the 320x200 canvas.

use dust_engine::pixel::{Color, PixelCanvas};
use glam::Vec2;

use crate::art::{self, SQRT3};
use crate::game::*;
use crate::hex::{board, Hex, DIRS};
use crate::kit::{self, Rect};
use crate::palette::*;
use crate::sim::{self, Frame, Instr, Kind, Outcome, Program, Puzzle, Shape, State};

pub const COLS: usize = 34;
const BOARD: Rect = Rect::new(4, 15, 184, 98);
const ORDER: Rect = Rect::new(192, 15, 124, 98);
const TL: Rect = Rect::new(4, 116, 312, 36);
const TL_X: i32 = 36;
const TL_Y: i32 = 129;
const PAL_Y: i32 = 155;

pub fn run_button() -> Rect {
    Rect::new(268, PAL_Y, 48, 11)
}

pub fn title_rect(i: usize) -> Rect {
    Rect::new(112, 108 + i as i32 * 12, 96, 11)
}

pub fn slot_rect(i: usize) -> Rect {
    Rect::new(24, 40 + i as i32 * 24, 272, 21)
}

pub fn pause_rect(i: usize) -> Rect {
    Rect::new(104, 52 + i as i32 * 13, 112, 12)
}

pub fn arm_row(i: usize) -> Rect {
    Rect::new(196, 32 + i as i32 * 14, 116, 12)
}

const MAP_ROWS: usize = 15;

fn map_top(cursor: usize, n: usize) -> usize {
    cursor.saturating_sub(MAP_ROWS / 2).min(n.saturating_sub(MAP_ROWS))
}

pub fn map_rect(i: usize, cursor: usize, n: usize) -> Rect {
    let top = map_top(cursor, n);
    if i < top || i >= top + MAP_ROWS {
        return Rect::new(0, 0, 0, 0);
    }
    Rect::new(8, 22 + (i - top) as i32 * 10, 164, 10)
}

pub fn timeline_hit(b: &Bench, m: Vec2) -> Option<(usize, usize)> {
    let n = b.rows().len();
    for r in 0..n {
        for c in 0..COLS {
            if Rect::new(TL_X + c as i32 * 8, TL_Y + r as i32 * 9, 8, 8).contains(m) {
                return Some((r, b.scroll + c));
            }
        }
    }
    None
}

pub fn palette_hit(b: &Bench, m: Vec2) -> Option<usize> {
    (0..b.palette().len()).find(|&i| pal_rect(i).contains(m))
}

fn pal_rect(i: usize) -> Rect {
    Rect::new(4 + i as i32 * 24, PAL_Y, 23, 11)
}

fn board_geom(radius: i32) -> (f32, f32, f32) {
    let s = (88.0 / (SQRT3 * (2 * radius + 1) as f32)).min(10.0);
    let hs = ((BOARD.w - 8) as f32 / (s * (3 * radius + 2) as f32)).min(1.0);
    let s = s * hs;
    (BOARD.x as f32 + BOARD.w as f32 / 2.0, BOARD.y as f32 + BOARD.h as f32 / 2.0, s)
}

pub fn board_hit(b: &Bench, m: Vec2) -> Option<Hex> {
    let (cx, cy, s) = board_geom(b.puz.radius);
    let h = Hex::from_pixel(m.x - cx, m.y - cy, s);
    b.puz.on_board(h).then_some(h)
}

fn hexpx(cx: f32, cy: f32, s: f32, h: Hex) -> (f32, f32) {
    let (x, y) = h.to_pixel(s);
    (cx + x, cy + y)
}

pub fn draw(c: &mut PixelCanvas, g: &Game) {
    c.clear(BLACK);
    match &g.screen {
        Screen::Title { cursor } => title(c, g, *cursor),
        Screen::Slots { cursor } => slots(c, g, *cursor),
        Screen::Settings { cursor, .. } => settings(c, g, *cursor),
        Screen::Controls { .. } => controls(c),
        Screen::Map { cursor } => map(c, g, *cursor),
        Screen::Bench | Screen::Pause { .. } | Screen::Result | Screen::Ledger => {
            if let Some(b) = &g.bench {
                if matches!(g.screen, Screen::Ledger) {
                    ledger(c, g, b);
                } else {
                    bench(c, g, b);
                    if matches!(g.screen, Screen::Result) {
                        result(c, g, b);
                    }
                }
            }
            if let Screen::Pause { cursor } = g.screen {
                if g.bench.is_none() {
                    map(c, g, 0);
                }
                pause(c, g, cursor);
            }
        }
        Screen::Dialogue => dialogue(c, g),
        Screen::Journal { cursor } => journal(c, g, *cursor),
        Screen::Ending { page } => ending(c, g, *page),
        Screen::Credits { t } => credits(c, g, *t),
    }
    if let Some((s, t)) = &g.banner {
        let w = PixelCanvas::text_width(s) + 12;
        let x = 160 - w / 2;
        c.fill_rect(x, 88, w, 14, BLACK);
        c.rect(x, 88, w, 14, BRIGHT);
        c.text_centered(160, 92, s, BRIGHT);
        let _ = t;
    }
}

fn status(c: &mut PixelCanvas, left: &str, right: &str) {
    c.text(4, 4, left, MID);
    c.text_right(316, 4, right, BRIGHT);
    c.hline(3, 316, 12, DIM);
}

fn footer(c: &mut PixelCanvas, items: &[(&str, &str)]) {
    let mut x = 4;
    for (k, w) in items {
        x = kit::hint(c, x, 190, k, w);
    }
}

// ---- title ----------------------------------------------------------------------------------

fn title(c: &mut PixelCanvas, g: &Game, cursor: usize) {
    c.text_scaled(160 - PixelCanvas::text_width_scaled("GRAFT", 4) / 2, 12, "GRAFT", BRIGHT, 4);
    c.text_centered(160, 46, &g.content.tagline, MID);
    art::orchard(c, 0, 52, 320, 48, 3, g.time, true);
    let items = g.title_items();
    for (i, it) in items.iter().enumerate() {
        let r = title_rect(i);
        kit::row(c, r, i == cursor, it, "");
        if i == cursor {
            c.set(r.x - 4, r.y + 5, BRIGHT);
        }
    }
    c.text_centered(160, 190, "A DUST ENGINE GAME", MID);
}

fn slots(c: &mut PixelCanvas, g: &Game, cursor: usize) {
    status(c, "LOAD A SAVE", "");
    for (i, s) in g.slot_list.iter().enumerate() {
        let r = slot_rect(i);
        let name = if s.slot == crate::slots::AUTO { "AUTOSAVE".to_string() } else { format!("SLOT {}", s.slot) };
        let sel = i == cursor;
        c.rect(r.x, r.y, r.w, r.h, if sel { BRIGHT } else { DIM });
        c.text(r.x + 6, r.y + 4, &name, if sel { BRIGHT } else { MID });
        c.text(r.x + 6, r.y + 12, &s.label.to_uppercase(), MID);
        c.text_right(r.right() - 6, r.y + 4, &crate::slots::ago(s.saved_at_unix).to_uppercase(), MID);
    }
    footer(c, &[("ENTER", "LOAD"), ("ESC", "BACK")]);
}

fn settings(c: &mut PixelCanvas, g: &Game, cursor: usize) {
    status(c, "SETTINGS", "");
    let inner = kit::panel(c, Rect::new(60, 30, 200, 120), "SETTINGS", true);
    for (i, (k, v)) in g.settings_items().iter().enumerate() {
        kit::row(c, Rect::new(inner.x, inner.y + 4 + i as i32 * 13, inner.w, 12), i == cursor, k, v);
    }
    footer(c, &[("UP/DN", "PICK"), ("L/R", "CHANGE"), ("ESC", "BACK")]);
}

fn controls(c: &mut PixelCanvas) {
    status(c, "CONTROLS", "");
    let inner = kit::panel(c, Rect::new(10, 22, 300, 160), "THE BENCH", true);
    if kit::pad_prompts() {
        let rows = [
            ("DPAD", "MOVE THE CURSOR / PICK"),
            ("A", "PLACE / CONFIRM"),
            ("B", "CLEAR A SLOT / BACK"),
            ("LB / RB", "PREVIOUS / NEXT INSTRUCTION"),
            ("X", "RUN, PAUSE AND RESUME"),
            ("Y", "STOP THE RUN, BACK TO EDITING"),
            ("RT", "HOLD FOR FAST PLAYBACK"),
            ("LT+LEFT/RT", "STEP A RUN BACK / FORWARD"),
            ("LT+UP/DOWN", "INSERT / REMOVE A COLUMN"),
            ("LT+A", "PLACE A WAIT"),
            ("L3", "MOUNT, CHANGE OR REMOVE ARMS"),
            ("R3", "THE KEEPER'S NOTES (A HINT)"),
            ("VIEW", "THE KEEPERS' LEDGER"),
            ("LT+X", "SANDBOX: EDIT THE BOARD"),
            ("START", "MENU"),
        ];
        for (i, (k, v)) in rows.iter().enumerate() {
            let y = inner.y + i as i32 * 9;
            c.text(inner.x, y, k, BRIGHT);
            c.text(inner.x + 66, y, v, MID);
        }
        return;
    }
    let rows = [
        ("ARROWS", "MOVE THE CURSOR ON THE PROGRAM"),
        ("1-9 0", "PLACE THAT INSTRUCTION, STEP RIGHT"),
        ("Q / E", "PREVIOUS / NEXT INSTRUCTION"),
        ("ENTER", "PLACE THE SELECTED INSTRUCTION"),
        ("W", "PLACE A WAIT"),
        ("BKSP", "CLEAR A SLOT"),
        ("DEL / I", "REMOVE / INSERT A COLUMN"),
        ("SPACE", "RUN, PAUSE AND RESUME"),
        (", / .", "STEP A RUN BACK / FORWARD"),
        ("SHIFT", "HOLD FOR FAST PLAYBACK"),
        ("TAB", "STOP THE RUN, BACK TO EDITING"),
        ("M", "MOUNT, CHANGE OR REMOVE ARMS"),
        ("H", "THE KEEPER'S NOTES (A HINT)"),
        ("N", "THE KEEPERS' LEDGER"),
        ("B", "SANDBOX: EDIT THE BOARD"),
        ("ESC", "MENU"),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        let y = inner.y + i as i32 * 9;
        c.text(inner.x, y, k, BRIGHT);
        c.text(inner.x + 56, y, v, MID);
    }
    c.text_centered(160, 190, "MOUSE: CLICK THE PALETTE AND SLOTS. R-CLICK CLEARS", MID);
}

// ---- map ------------------------------------------------------------------------------------

fn map(c: &mut PixelCanvas, g: &Game, cursor: usize) {
    let camp = g.campaign();
    let n = camp.len();
    let solved = camp.iter().filter(|p| g.solved(&p.id)).count();
    status(c, "THE BENCH ROOM", &format!("{solved} OF {n} ORDERS FILLED"));
    let cp = camp.get(cursor).copied();
    let ch = cp.map(|p| p.chapter).unwrap_or(0);
    let left = kit::panel(c, Rect::new(4, 18, 176, MAP_ROWS as i32 * 10 + 10), "ORDERS", true);
    let top = map_top(cursor, n);
    for i in top..(top + MAP_ROWS).min(n) {
        let r = map_rect(i, cursor, n);
        let p = camp[i];
        let open = g.unlocked(i);
        let sel = i == cursor;
        let mark = if g.solved(&p.id) { "OK" } else if open { "" } else { "--" };
        let label = if open { format!("{} {}", i + 1, p.title) } else { format!("{} ?????", i + 1) };
        if sel {
            kit::row(c, Rect::new(left.x, r.y, left.w, r.h - 1), true, &label, mark);
        } else {
            c.text(left.x + 3, r.y + 1, &label, if open { MID } else { MID });
            c.text_right(left.right() - 3, r.y + 1, mark, if g.solved(&p.id) { BRIGHT } else { MID });
        }
        if i > 0 && camp[i - 1].chapter != p.chapter {
            c.hline(left.x, left.right() - 1, r.y - 1, DIM);
        }
    }
    let right = kit::panel(c, Rect::new(184, 18, 132, MAP_ROWS as i32 * 10 + 10), &format!("CHAPTER {}", ch + 1), true);
    let chapter = g.content.chapter(ch);
    c.text(right.x, right.y + 2, &chapter.title.to_uppercase(), BRIGHT);
    let mut y = right.y + 14;
    for l in kit::wrap(&chapter.line.to_uppercase(), 21) {
        c.text(right.x, y, &l, MID);
        y += 8;
    }
    y += 4;
    if let Some(p) = cp {
        if g.unlocked(cursor) {
            c.text(right.x, y, &p.title, BRIGHT);
            y += 10;
            for l in kit::wrap(&p.blurb.to_uppercase(), 21).iter().take(8) {
                c.text(right.x, y, l, MID);
                y += 8;
            }
            if let Some(rec) = g.profile.solved.get(&p.id) {
                let by = right.bottom() - 26;
                kit::kv(c, right.x, by, right.w, "BEST CYCLES", &rec.best_cycles.to_string(), BRIGHT);
                kit::kv(c, right.x, by + 8, right.w, "BEST COST", &rec.best_cost.to_string(), BRIGHT);
                kit::kv(c, right.x, by + 16, right.w, "BEST AREA", &rec.best_area.to_string(), BRIGHT);
            }
        } else {
            c.text(right.x, y, "FILL THE ORDER BEFORE", MID);
            c.text(right.x, y + 8, "THIS ONE TO OPEN IT.", MID);
        }
    }
    footer(c, &[("ENTER", "OPEN"), ("UP/DN", "PICK"), ("Q/E", "SKIP 4"), ("N", "JOURNAL"), ("ESC", "MENU")]);
}

fn pause(c: &mut PixelCanvas, g: &Game, cursor: usize) {
    c.blend = dust_engine::pixel::BlendMode::Replace;
    let items = g.pause_items();
    let h = items.len() as i32 * 13 + 18;
    let r = Rect::new(96, 40, 128, h);
    kit::cover(c, r);
    let inner = kit::panel(c, r, "PAUSED", true);
    for (i, it) in items.iter().enumerate() {
        let rr = Rect::new(inner.x, inner.y + 6 + i as i32 * 13, inner.w, 12);
        kit::row(c, rr, i == cursor, it, "");
    }
}

// ---- the bench --------------------------------------------------------------------------------

/// Where to draw: the frame to show, the motion to blend toward, and how far along it is.
struct View<'a> {
    cur: Frame,
    next: Option<&'a Frame>,
    f: f32,
}

fn static_frame(b: &Bench) -> Frame {
    let st = State::new(&b.puz, &b.prog);
    st.snapshot(None, vec![], None)
}

fn bench(c: &mut PixelCanvas, g: &Game, b: &Bench) {
    let (left, right) = match &b.play {
        Some(p) => (format!("{}  {}", crate::puzzles::CHAPTERS[b.puz.chapter.min(5)], b.puz.title), format!("CYCLE {}", p.frames[p.idx()].t)),
        None if b.sandbox => ("THE FREE BENCH".to_string(), "SANDBOX".to_string()),
        None => (format!("{}  {}", crate::puzzles::CHAPTERS[b.puz.chapter.min(5)], b.puz.title), if b.hinted { "HINTED".to_string() } else { "EDIT".to_string() }),
    };
    status(c, &left, &right);
    board_panel(c, g, b);
    order_panel(c, g, b);
    timeline(c, g, b);
    palette_strip(c, b);
    log(c, g, b);
    if let Some(m) = b.arms_menu {
        arms_menu(c, b, m);
    }
    footer_for(c, b);
}

fn footer_for(c: &mut PixelCanvas, b: &Bench) {
    if b.board_cursor.is_some() {
        footer(c, &[("ARROWS", "MOVE"), ("ENTER", "PLACE"), ("BKSP", "ERASE"), ("Q/E", "STOCK"), ("B", "DONE")]);
    } else if b.arms_menu.is_some() {
        footer(c, &[("UP/DN", "MOUNT"), ("L/R", "ARM"), ("M", "DONE")]);
    } else if let Some(p) = &b.play {
        footer(c, &[("SPACE", if p.playing { "PAUSE" } else { "PLAY" }), (".", "STEP"), (",", "BACK"), ("SHIFT", "FAST"), ("TAB", "EDIT")]);
    } else if b.sandbox {
        footer(c, &[("1-0", "PLACE"), ("SPACE", "RUN"), ("M", "ARMS"), ("B", "BOARD"), ("ESC", "MENU")]);
    } else {
        footer(c, &[("1-0", "PLACE"), ("SPACE", "RUN"), ("M", "ARMS"), ("H", "HINT"), ("N", "LEDGER"), ("ESC", "MENU")]);
    }
}

fn board_panel(c: &mut PixelCanvas, g: &Game, b: &Bench) {
    kit::panel(c, BOARD, "BENCH", b.play.is_none());
    let p = &b.puz;
    let (cx, cy, s) = board_geom(p.radius);
    // The frame to show.
    let owned;
    let view = match &b.play {
        Some(pl) => {
            let i = pl.idx();
            let next = if g.settings.tween && pl.playing || (g.settings.tween && pl.frac() > 0.0) { pl.frames.get(i + 1) } else { None };
            View { cur: pl.frames[i].clone(), next: if i + 1 < pl.frames.len() { next } else { None }, f: pl.frac() }
        }
        None => {
            owned = static_frame(b);
            View { cur: owned, next: None, f: 0.0 }
        }
    };
    let blink = (g.time * 3.0) as i32 % 2 == 0;
    for hx in board(p.radius) {
        let (x, y) = hexpx(cx, cy, s, hx);
        art::outline_hex(c, x, y, s - 0.5, DIM);
        if p.blocked.contains(&hx) {
            art::wall_mark(c, x, y, s - 0.5);
        }
        if p.sun.contains(&hx) {
            art::sun_mark(c, x.round() as i32, y.round() as i32, (s * 0.6) as i32);
        }
        if p.frost.contains(&hx) {
            art::frost_mark(c, x.round() as i32, y.round() as i32, (s * 0.6) as i32);
        }
    }
    // Goals: ghosts of what the order wants.
    let rr = ((s * 0.62) as i32).max(2);
    for gl in &p.goals {
        for (o, k) in &gl.shape.cells {
            let (x, y) = hexpx(cx, cy, s, gl.at + *o);
            art::glyph(c, x.round() as i32, y.round() as i32, *k, rr, true);
        }
        for &(a, bb) in &gl.shape.bonds {
            let (pa, pb) = (hexpx(cx, cy, s, gl.at + gl.shape.cells[a].0), hexpx(cx, cy, s, gl.at + gl.shape.cells[bb].0));
            c.line(pa.0 as i32, pa.1 as i32, pb.0 as i32, pb.1 as i32, DIM);
        }
    }
    // Stock beds.
    for f in &p.feeders {
        for (o, _) in &f.shape.cells {
            let (x, y) = hexpx(cx, cy, s, f.at + *o);
            let (x, y) = (x.round() as i32, y.round() as i32);
            let r = (s * 0.55) as i32;
            for (dx, dy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                c.set(x + dx * r, y + dy * r, MID);
            }
        }
    }
    // Mounts.
    let active = b.prog.active();
    for (i, m) in p.mounts.iter().enumerate() {
        let (x, y) = hexpx(cx, cy, s, *m);
        let (x, y) = (x.round() as i32, y.round() as i32);
        let on = active.contains(&i);
        let mr = ((s * 0.5) as i32).max(3);
        c.fill_circle(x, y, mr, BLACK);
        c.circle(x, y, mr, if on { MID } else { DIM });
        if b.arms_menu == Some(i) && blink {
            c.circle(x, y, mr + 2, BRIGHT);
        }
        if on {
            let n = active.iter().position(|a| *a == i).unwrap() + 1;
            c.text(x - 2, y - 3, &n.to_string(), BRIGHT);
        } else {
            c.set(x, y, DIM);
        }
    }
    // Bonds, then cells, then arms.
    let cell_px = |id: u32, from: &Frame| -> Option<(f32, f32)> {
        let cs = from.cells.iter().find(|x| x.id == id)?;
        let mut pos = hexpx(cx, cy, s, cs.pos);
        if let (Some(nf), true) = (view.next, view.f > 0.0) {
            for m in &nf.motions {
                if m.ids.contains(&id) {
                    pos = animate(m.kind, cs.pos, view.f, cx, cy, s);
                }
            }
        }
        Some(pos)
    };
    for &(a, bb) in &view.cur.bonds {
        if let (Some(pa), Some(pb)) = (cell_px(a, &view.cur), cell_px(bb, &view.cur)) {
            art::bond(c, pa, pb);
        }
    }
    for cs in &view.cur.cells {
        if let Some((x, y)) = cell_px(cs.id, &view.cur) {
            // Consumed in the next frame: fade out by vanishing halfway.
            if view.f > 0.5 && view.next.is_some_and(|n| !n.cells.iter().any(|x| x.id == cs.id)) {
                continue;
            }
            art::glyph(c, x.round() as i32, y.round() as i32, cs.kind, rr, false);
            if cs.warm > 0 {
                c.set(x.round() as i32, y.round() as i32 + rr + 1, BRIGHT);
            }
        }
    }
    if let (Some(nf), true) = (view.next, view.f > 0.5) {
        for cs in &nf.cells {
            if !view.cur.cells.iter().any(|x| x.id == cs.id) {
                let (x, y) = hexpx(cx, cy, s, cs.pos);
                art::glyph(c, x.round() as i32, y.round() as i32, cs.kind, rr, false);
            }
        }
    }
    for (i, a) in view.cur.arms.iter().enumerate() {
        let (d1, e1) = match view.next.and_then(|n| n.arms.get(i)) {
            Some(n) if view.f > 0.0 => (n.dir, n.ext),
            _ => (a.dir, a.ext),
        };
        let ddir = ((d1 as i32 - a.dir as i32 + 9).rem_euclid(6) - 3) as f32;
        let dir = a.dir as f32 + ddir * view.f;
        let ext = a.ext as f32 + (e1 as f32 - a.ext as f32) * view.f;
        let base = hexpx(cx, cy, s, a.base);
        let ang = DIRS[0].to_pixel(1.0).1.atan2(DIRS[0].to_pixel(1.0).0) + dir * std::f32::consts::FRAC_PI_3;
        let len = ext * SQRT3 * s;
        let hand = (base.0 + ang.cos() * len, base.1 + ang.sin() * len);
        let (bx, by, hx, hy) = (base.0.round() as i32, base.1.round() as i32, hand.0.round() as i32, hand.1.round() as i32);
        c.line(bx, by, hx, hy, MID);
        c.line(bx + 1, by, hx + 1, hy, MID);
        let held = view.cur.arms.get(i).and_then(|a| a.held).is_some();
        if held {
            c.fill_rect(hx - 1, hy - 1, 3, 3, BRIGHT);
            c.rect(hx - rr - 1, hy - rr - 1, rr * 2 + 3, rr * 2 + 3, BRIGHT);
        } else {
            c.circle(hx, hy, 2, BRIGHT);
        }
    }
    // The fault, where it happened.
    if let (Some(pl), Some(_)) = (&b.play, b.fault_at) {
        if let Outcome::Fault { fault, .. } = &pl.outcome {
            if pl.finished && blink {
                let (x, y) = hexpx(cx, cy, s, fault.at);
                art::outline_hex(c, x, y, s + 1.0, BRIGHT);
                art::outline_hex(c, x, y, s - 1.0, BRIGHT);
            }
        }
    }
    // Sandbox board cursor.
    if let Some(bc) = b.board_cursor {
        let (x, y) = hexpx(cx, cy, s, bc);
        art::outline_hex(c, x, y, s, BRIGHT);
        let tool = match b.tool {
            Tool::Stock => format!("STOCK {}", stock_name(b.stock)),
            Tool::Sun => "SUN".into(),
            Tool::Frost => "FROST".into(),
            Tool::Wall => "WALL".into(),
            Tool::Mount => "MOUNT".into(),
            Tool::Erase => "ERASE".into(),
        };
        c.text(BOARD.x + 6, BOARD.bottom() - 11, &tool, BRIGHT);
    }
}

fn stock_name(i: usize) -> &'static str {
    ["SAP", "LEAF", "FRUIT", "ROOT", "BARK", "HEART", "ROOT-SAP", "LEAF-FRUIT", "BARK-LEAF-FRUIT"][i % STOCKS]
}

fn animate(kind: sim::MotionKind, pos: Hex, f: f32, cx: f32, cy: f32, s: f32) -> (f32, f32) {
    let p0 = hexpx(cx, cy, s, pos);
    match kind {
        sim::MotionKind::Swing { pivot, steps } | sim::MotionKind::Twist { pivot, steps } => {
            let pv = hexpx(cx, cy, s, pivot);
            let (dx, dy) = (p0.0 - pv.0, p0.1 - pv.1);
            let a = steps as f32 * std::f32::consts::FRAC_PI_3 * f;
            let (sn, cs) = a.sin_cos();
            (pv.0 + dx * cs - dy * sn, pv.1 + dx * sn + dy * cs)
        }
        sim::MotionKind::Slide { by } => {
            let d = by.to_pixel(s);
            (p0.0 + d.0 * f, p0.1 + d.1 * f)
        }
    }
}

pub fn draw_shape(c: &mut PixelCanvas, shape: &Shape, cx: i32, cy: i32, s: f32) {
    if shape.cells.is_empty() {
        return;
    }
    let (mut sx, mut sy) = (0.0, 0.0);
    for (o, _) in &shape.cells {
        let (x, y) = o.to_pixel(s);
        sx += x;
        sy += y;
    }
    let n = shape.cells.len() as f32;
    let (mx, my) = (sx / n, sy / n);
    let pos = |o: Hex| {
        let (x, y) = o.to_pixel(s);
        (cx as f32 + x - mx, cy as f32 + y - my)
    };
    for &(a, b) in &shape.bonds {
        art::bond(c, pos(shape.cells[a].0), pos(shape.cells[b].0));
    }
    let rr = ((s * 0.62) as i32).max(2);
    for (o, k) in &shape.cells {
        let (x, y) = pos(*o);
        art::glyph(c, x.round() as i32, y.round() as i32, *k, rr, false);
    }
}

fn shape_extent(shape: &Shape, s: f32) -> (f32, f32) {
    let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for (o, _) in &shape.cells {
        let (x, y) = o.to_pixel(s);
        x0 = x0.min(x);
        x1 = x1.max(x);
        y0 = y0.min(y);
        y1 = y1.max(y);
    }
    (x1 - x0 + 2.0 * s, y1 - y0 + 2.0 * s)
}

fn order_panel(c: &mut PixelCanvas, _g: &Game, b: &Bench) {
    let inner = kit::panel(c, ORDER, if b.sandbox { "STOCK" } else { "ORDER" }, false);
    let delivered: Vec<u32> = match &b.play {
        Some(p) => p.frames[p.idx()].delivered.clone(),
        None => vec![0; b.puz.goals.len()],
    };
    let mut y = inner.y + 1;
    if b.sandbox {
        for (i, f) in b.puz.feeders.iter().enumerate().take(5) {
            c.text(inner.x, y + i as i32 * 9, &format!("BED {}", i + 1), MID);
            let name = if f.shape.cells.len() == 1 { f.shape.cells[0].1.name().to_string() } else { format!("{} CELLS", f.shape.cells.len()) };
            c.text_right(inner.right(), y + i as i32 * 9, &name, BRIGHT);
        }
        c.text(inner.x, inner.y + 52, "NO ORDERS HERE.", MID);
    } else {
        let multi = b.puz.goals.len();
        let each = if multi > 2 { 22 } else { 28 };
        for (i, gl) in b.puz.goals.iter().enumerate() {
            let box_w = 52;
            let (w, h) = shape_extent(&gl.shape, 5.0);
            let s = (5.0f32 * ((box_w as f32 / w).min((each - 2) as f32 / h)).min(1.0)).max(3.0);
            let r = Rect::new(inner.x, y, box_w, each - 2);
            c.rect(r.x, r.y, r.w, r.h, DIM);
            draw_shape(c, &gl.shape, r.x + r.w / 2, r.y + r.h / 2, s);
            let d = delivered.get(i).copied().unwrap_or(0);
            c.text(r.right() + 6, y + 3, &format!("{}/{}", d.min(gl.count), gl.count), if d >= gl.count { BRIGHT } else { MID });
            c.text(r.right() + 6, y + 12, "WANTED", MID);
            y += each;
        }
    }
    if !b.sandbox {
        let room = ((inner.bottom() - 28 - y) / 8).max(0) as usize;
        let mut yy = y + 1;
        for l in kit::wrap(&b.puz.blurb.to_uppercase(), 19).iter().take(room) {
            c.text(inner.x, yy, l, MID);
            yy += 8;
        }
    }
    // Stats.
    let (cost, len, arms) = b.stats_now();
    let (cyc, area) = match &b.play {
        Some(p) => (p.frames[p.idx()].t, area_so_far(p)),
        None => (0, 0),
    };
    let rec = _g.profile.solved.get(&b.puz.id);
    let by = inner.bottom() - 24;
    c.hline(inner.x, inner.right() - 1, by - 3, DIM);
    let best = |v: Option<u32>| v.map(|v| format!("BEST {v}")).unwrap_or_default();
    let running = b.play.is_some();
    c.text(inner.x, by, if running { "CYCLES" } else { "LOOP" }, MID);
    c.text(inner.x + 42, by, &if running { cyc.to_string() } else { len.to_string() }, BRIGHT);
    c.text_right(inner.right(), by, &if running { best(rec.map(|r| r.best_cycles)) } else { String::new() }, MID);
    c.text(inner.x, by + 8, "COST", MID);
    c.text(inner.x + 42, by + 8, &cost.to_string(), BRIGHT);
    c.text_right(inner.right(), by + 8, &best(rec.map(|r| r.best_cost)), MID);
    c.text(inner.x, by + 16, if running { "AREA" } else { "ARMS" }, MID);
    c.text(inner.x + 42, by + 16, &if running { area.to_string() } else { arms.to_string() }, BRIGHT);
    c.text_right(inner.right(), by + 16, &if running { best(rec.map(|r| r.best_area)) } else { String::new() }, MID);
}

fn area_so_far(p: &Play) -> u32 {
    let i = p.idx();
    let mut s = std::collections::BTreeSet::new();
    for f in &p.frames[..=i] {
        for a in &f.arms {
            for k in 0..=a.ext as i32 {
                s.insert(a.base + DIRS[a.dir as usize % 6] * k);
            }
        }
        for cs in &f.cells {
            s.insert(cs.pos);
        }
    }
    s.len() as u32
}

fn timeline(c: &mut PixelCanvas, g: &Game, b: &Bench) {
    let inner = kit::panel(c, TL, "PROGRAM", b.play.is_none() && b.arms_menu.is_none() && b.board_cursor.is_none());
    let rows = b.rows();
    let _ = inner;
    if rows.is_empty() {
        c.text(TL_X, TL_Y + 6, "NO ARMS. PRESS M TO MOUNT ONE.", BRIGHT);
        return;
    }
    let len = b.prog.len();
    // Column header.
    for col in 0..COLS {
        let k = b.scroll + col;
        let x = TL_X + col as i32 * 8;
        if (k + 1) % 5 == 0 {
            c.vline(x + 3, 125, 127, MID);
        } else {
            c.vline(x + 3, 126, 127, DIM);
        }
    }
    let playhead = b.play.as_ref().and_then(|p| {
        let i = p.idx();
        if p.finished || p.frac() == 0.0 {
            p.frames[i].col
        } else {
            p.frames.get(i + 1).and_then(|f| f.col)
        }
    });
    for (r, &m) in rows.iter().enumerate() {
        let y = TL_Y + r as i32 * 9;
        c.text(8, y, &format!("A{}", r + 1), BRIGHT);
        c.text(22, y, &b.prog.tracks[m].reach.to_string(), MID);
        for col in 0..COLS {
            let k = b.scroll + col;
            let x = TL_X + col as i32 * 8;
            let ins = b.prog.get(m, k);
            let past_end = k >= len;
            let is_play = playhead == Some(k);
            let fault = b.fault_at == Some((r, k)) && (g.time * 3.0) as i32 % 2 == 0;
            if is_play || fault {
                c.fill_rect(x, y - 1, 8, 9, BRIGHT);
            } else if !past_end && len > 0 {
                c.fill_rect(x, y - 1, 8, 9, DIM);
            }
            let col_txt = if is_play || fault { BLACK } else if matches!(ins, Instr::Grab | Instr::Drop | Instr::Graft | Instr::Sever) { BRIGHT } else { MID };
            if ins != Instr::Empty {
                c.text(x + 1, y, ins.glyph(), col_txt);
            } else if !is_play {
                c.set(x + 3, y + 3, if past_end { DIM } else { MID });
            }
            if (k + 1) % 5 == 0 && !is_play {
                c.vline(x + 7, y - 1, y + 7, DIM);
            }
        }
        if len >= b.scroll && len < b.scroll + COLS {
            let x = TL_X + (len - b.scroll) as i32 * 8;
            c.vline(x, y - 1, y + 7, MID);
        }
    }
    // Cursor.
    if b.play.is_none() && b.arms_menu.is_none() && b.board_cursor.is_none() {
        let (r, col) = b.cur;
        if col >= b.scroll && col < b.scroll + COLS && r < rows.len() {
            let x = TL_X + (col - b.scroll) as i32 * 8;
            let y = TL_Y + r as i32 * 9;
            if (g.time * 2.5) as i32 % 2 == 0 || true {
                kit::brackets(c, Rect::new(x - 1, y - 2, 10, 11), 3, BRIGHT);
            }
        }
    }
    // Column numbers every fifth slot, in the header.
    for col in 0..COLS {
        let k = b.scroll + col;
        if (k + 1) % 5 == 0 && col + 1 < COLS {
            let s = (k + 1).to_string();
            let x = TL_X + col as i32 * 8 + 4 - PixelCanvas::text_width(&s) / 2;
            c.text(x, 118, &s, MID);
        }
    }
}

fn palette_strip(c: &mut PixelCanvas, b: &Bench) {
    let pal = b.palette();
    for (i, ins) in pal.iter().enumerate() {
        let r = pal_rect(i);
        let sel = b.sel == i && b.play.is_none();
        if sel {
            c.fill_rect(r.x, r.y, r.w, r.h, BRIGHT);
        } else {
            c.rect(r.x, r.y, r.w, r.h, DIM);
        }
        let key = if *ins == Instr::Wait { "W".to_string() } else { ((i + 1) % 10).to_string() };
        c.text(r.x + 3, r.y + 2, &key, if sel { BLACK } else { MID });
        c.text(r.x + 13, r.y + 2, ins.glyph(), if sel { BLACK } else { BRIGHT });
    }
    let label = match &b.play {
        None => "RUN",
        Some(p) if p.finished => "AGAIN",
        Some(p) if p.playing => "PAUSE",
        Some(_) => "PLAY",
    };
    kit::button(c, run_button(), label, b.play.as_ref().is_some_and(|p| p.playing), true);
}

fn log(c: &mut PixelCanvas, g: &Game, b: &Bench) {
    let text: String = if b.msg_t > 0.0 && !b.msg.is_empty() {
        b.msg.to_uppercase()
    } else if let (Some(ins), true) = (b.selected(), g.settings.tips) {
        format!("{}: {}", ins.name(), ins.help().to_uppercase())
    } else {
        String::new()
    };
    for (i, l) in kit::wrap(&text, 52).iter().take(2).enumerate() {
        c.text(4, 170 + i as i32 * 9, l, if b.msg_t > 0.0 { BRIGHT } else { MID });
    }
}

fn arms_menu(c: &mut PixelCanvas, b: &Bench, cursor: usize) {
    let inner = kit::panel(c, Rect::new(192, 15, 124, 98), "MOUNT ARMS", true);
    kit::cover(c, inner);
    c.text(inner.x, inner.y + 2, "LEFT/RIGHT: ARM LENGTH", MID);
    for (i, t) in b.prog.tracks.iter().enumerate() {
        let r = arm_row(i);
        let label = format!("MOUNT {}", i + 1);
        let right = if t.reach == 0 { "NONE".to_string() } else { format!("REACH {}  {}G", t.reach, sim::arm_price(t.reach)) };
        kit::row(c, r, i == cursor, &label, &right);
    }
    c.text(inner.x, inner.bottom() - 8, &format!("{} OF {} ARMS", b.prog.arm_count(), b.puz.max_arms), BRIGHT);
}

// ---- result and ledger -------------------------------------------------------------------------

fn hist(c: &mut PixelCanvas, r: Rect, name: &str, hg: &crate::score::Histogram, mark: Option<u32>, best: Option<u32>) {
    let inner = kit::panel(c, r, name, false);
    let top = inner.y + 8;
    let bh = inner.h - 22;
    let max = (*hg.bins.iter().max().unwrap_or(&1)).max(1);
    let bw = (inner.w / crate::score::BINS as i32).max(2);
    let mb = mark.map(|v| hg.bin_of(v));
    let bb = best.map(|v| hg.bin_of(v));
    for (i, n) in hg.bins.iter().enumerate() {
        let hh = ((*n as f32 / max as f32) * bh as f32).round() as i32;
        let x = inner.x + i as i32 * bw;
        let col = if Some(i) == mb { BRIGHT } else { MID };
        c.fill_rect(x, top + bh - hh, bw - 1, hh, col);
        if Some(i) == mb {
            c.set(x + bw / 2 - 1, top - 3, BRIGHT);
            c.hline(x + bw / 2 - 2, x + bw / 2, top - 4, BRIGHT);
            c.set(x + bw / 2 - 1, top - 2, BRIGHT);
        } else if Some(i) == bb && mb.is_some() {
            c.set(x + bw / 2 - 1, top - 2, MID);
        }
    }
    c.hline(inner.x, inner.right() - 1, top + bh, DIM);
    c.text(inner.x, top + bh + 3, &hg.lo.to_string(), MID);
    c.text_right(inner.right(), top + bh + 3, &hg.hi.to_string(), MID);
}

fn result(c: &mut PixelCanvas, g: &Game, b: &Bench) {
    let Some(res) = &b.result else { return };
    kit::cover(c, Rect::new(0, 0, 320, 200));
    status(c, &b.puz.title, "ORDER FILLED");
    c.text_scaled(160 - PixelCanvas::text_width_scaled("ORDER FILLED", 2) / 2, 20, "ORDER FILLED", BRIGHT, 2);
    c.text_centered(160, 40, &format!("{}  {}", crate::puzzles::CHAPTERS[b.puz.chapter.min(5)], if b.hinted { "WITH THE KEEPER'S NOTES" } else { "" }), MID);
    let vals = [res.stats.cycles, res.stats.cost, res.stats.area];
    let names = ["CYCLES", "COST", "AREA"];
    for i in 0..3 {
        let r = Rect::new(6 + i as i32 * 104, 52, 100, 78);
        hist(c, r, names[i], &b.hist[i], Some(vals[i]), g.profile.solved.get(&b.puz.id).map(|r| [r.best_cycles, r.best_cost, r.best_area][i]));
        c.text_centered(r.x + r.w / 2, 134, &vals[i].to_string(), BRIGHT);
        c.text_centered(r.x + r.w / 2, 143, &format!("BETTER THAN {}%", res.pct[i]), MID);
        if res.best[i] && !res.first {
            c.text_centered(r.x + r.w / 2, 152, "NEW PERSONAL BEST", BRIGHT);
        }
    }
    let tail = if res.first { "FIRST FILLING. THE LEDGER HAS YOU NOW." } else { "THE LEDGER KEEPS YOUR BEST OF EACH." };
    c.text_centered(160, 168, tail, MID);
    footer(c, &[("ENTER", "CONTINUE"), ("TAB", "BACK TO THE BENCH")]);
}

fn ledger(c: &mut PixelCanvas, g: &Game, b: &Bench) {
    status(c, &b.puz.title, "THE KEEPERS' LEDGER");
    let rec = g.profile.solved.get(&b.puz.id);
    let names = ["CYCLES", "COST", "AREA"];
    for i in 0..3 {
        let r = Rect::new(6 + i as i32 * 104, 24, 100, 78);
        let best = rec.map(|r| [r.best_cycles, r.best_cost, r.best_area][i]);
        hist(c, r, names[i], &b.hist[i], best, None);
        c.text_centered(r.x + r.w / 2, 106, &best.map(|v| v.to_string()).unwrap_or_else(|| "--".into()), BRIGHT);
        let l = if let Some(v) = best { format!("BETTER THAN {}%", b.hist[i].percent_beaten(v)) } else { "NOT FILLED YET".to_string() };
        c.text_centered(r.x + r.w / 2, 115, &l, MID);
    }
    let lines = ["THE LEDGER IS THE ORCHARD'S OLD ROLL OF KEEPERS' FILLINGS.", "FASTER, CHEAPER AND SMALLER ARE ALL WAYS OF BEING BETTER.", "THE BARS ARE THE KEEPERS. THE MARK IS YOU."];
    for (i, l) in lines.iter().enumerate() {
        c.text_centered(160, 140 + i as i32 * 9, l, MID);
    }
    footer(c, &[("ESC", "BACK TO THE BENCH")]);
}

// ---- dialogue ---------------------------------------------------------------------------------

pub fn choice_rect(i: usize) -> Rect {
    Rect::new(20, 112 + i as i32 * 11, 280, 10)
}

fn portrait(c: &mut PixelCanvas, x: i32, y: i32, who: &str) {
    c.rect(x, y, 28, 28, MID);
    let (kind, initial) = match who {
        "Maren" | "MAREN" => (Kind::Leaf, "M"),
        "Pip" | "PIP" => (Kind::Sap, "P"),
        "Brandt" | "BRANDT" => (Kind::Fruit, "B"),
        "Dessa" | "DESSA" => (Kind::Root, "D"),
        "Orrel" | "ORREL" => (Kind::Bark, "O"),
        "You" | "YOU" => (Kind::Sap, "Y"),
        _ => (Kind::Leaf, "?"),
    };
    art::glyph(c, x + 14, y + 10, kind, 5, false);
    c.text_centered(x + 14, y + 19, initial, BRIGHT);
}

fn dialogue(c: &mut PixelCanvas, g: &Game) {
    let Some(r) = &g.runner else { return };
    let v = r.view(&g.content.story, 1);
    let sc = &g.content.story.scenes[r.scene()];
    let chapter = sc.when.strip_prefix("chapter:").or_else(|| sc.when.rsplit(':').next()).and_then(|x| x.parse::<usize>().ok());
    let ch = chapter.or_else(|| g.puzzle(sc.when.split(':').nth(1).unwrap_or("")).map(|p| p.chapter)).unwrap_or_else(|| g.campaign().iter().filter(|p| g.solved(&p.id)).last().map(|p| p.chapter).unwrap_or(0));
    let grey = (ch * 7 / 6).min(7).max(if g.profile.seen.len() > 2 { 1 } else { 0 });
    art::orchard(c, 0, 0, 320, 104, grey, g.time, ch >= 3);
    let box_r = Rect::new(8, 112, 304, 76);
    kit::cover(c, Rect::new(0, 104, 320, 96));
    let inner = kit::panel(c, box_r, &v.speaker.to_uppercase(), true);
    portrait(c, inner.x + 2, inner.y + 4, &v.speaker);
    let shown: String = v.text.to_uppercase().chars().take(if v.visible == usize::MAX { usize::MAX } else { v.visible }).collect();
    let tx = inner.x + 36;
    let wrapped = kit::wrap(&v.text.to_uppercase(), 44);
    let mut count = 0usize;
    for (i, l) in wrapped.iter().enumerate() {
        let take = shown.chars().count().saturating_sub(count);
        let part: String = l.chars().take(take).collect();
        count += l.chars().count() + 1;
        c.text(tx, inner.y + 3 + i as i32 * 9, &part, BRIGHT);
    }
    if !v.choices.is_empty() {
        kit::cover(c, Rect::new(10, 108, 300, 12 + v.choices.len() as i32 * 11 + 4));
        let ip = kit::panel(c, Rect::new(10, 106, 300, 14 + v.choices.len() as i32 * 11), "CHOOSE", true);
        for (i, ch) in v.choices.iter().enumerate() {
            kit::row(c, Rect::new(ip.x, ip.y + 4 + i as i32 * 11, ip.w, 10), i == v.cursor, &ch.to_uppercase(), "");
        }
    } else if v.line_done && (g.time * 2.0) as i32 % 2 == 0 {
        c.text(inner.right() - 8, inner.bottom() - 9, ">", BRIGHT);
    }
}

// ---- journal, ending, credits ---------------------------------------------------------------------

fn journal(c: &mut PixelCanvas, g: &Game, cursor: usize) {
    status(c, "THE JOURNAL", &format!("{} OF {} NOTES", g.content.notes.iter().filter(|n| g.note_open(n)).count(), g.content.notes.len()));
    let open: Vec<&crate::story::Note> = g.content.notes.iter().filter(|n| g.note_open(n)).collect();
    let left = kit::panel(c, Rect::new(4, 18, 120, 164), "NOTES", true);
    let top = cursor.saturating_sub(14);
    for (i, n) in open.iter().enumerate().skip(top).take(15) {
        kit::row(c, Rect::new(left.x, left.y + (i - top) as i32 * 10, left.w, 10), i == cursor, &n.title.to_uppercase(), "");
    }
    if open.is_empty() {
        c.text(left.x, left.y + 4, "NOTHING YET.", MID);
    }
    let right = kit::panel(c, Rect::new(128, 18, 188, 164), "", false);
    if let Some(n) = open.get(cursor) {
        c.text(right.x, right.y, &n.title.to_uppercase(), BRIGHT);
        let mut y = right.y + 12;
        for l in kit::wrap(&n.text.to_uppercase(), 29) {
            c.text(right.x, y, &l, MID);
            y += 8;
        }
    }
    footer(c, &[("UP/DN", "PICK"), ("ESC", "BACK")]);
}

fn ending(c: &mut PixelCanvas, g: &Game, page: usize) {
    let Some(i) = g.content.story.pick_ending(&g.profile.flags) else { return };
    let e = &g.content.story.endings[i];
    let fin = g.profile.finale.as_deref().unwrap_or("scatter");
    art::orchard(c, 0, 0, 320, 100, if fin == "fallow" { 5 } else if fin == "heart" { 0 } else { 2 }, g.time, fin == "heart");
    kit::cover(c, Rect::new(0, 104, 320, 96));
    let inner = kit::panel(c, Rect::new(8, 110, 304, 80), &e.title.to_uppercase(), true);
    let lines: Vec<&String> = e.lines.iter().skip(page).take(1).collect();
    let mut y = inner.y + 2;
    for l in lines {
        for w in kit::wrap(&l.to_uppercase(), 48) {
            c.text(inner.x + 4, y, &w, BRIGHT);
            y += 9;
        }
        y += 4;
    }
    footer(c, &[("ENTER", "NEXT")]);
}

fn credits(c: &mut PixelCanvas, g: &Game, t: f32) {
    status(c, "GRAFT", "");
    let y0 = 190.0 - t * 12.0;
    for (i, l) in g.content.credits.iter().enumerate() {
        let y = y0 as i32 + i as i32 * 12;
        if (14..190).contains(&y) {
            c.text_centered(160, y, &l.to_uppercase(), if l.chars().all(|ch| !ch.is_lowercase()) { BRIGHT } else { MID });
        }
    }
    footer(c, &[("ENTER", "TITLE")]);
}

pub fn colour_budget_note() -> [Color; 5] {
    [BLACK, DIM, MID, BRIGHT, ACCENT]
}

#[allow(dead_code)]
fn unused(_: &Puzzle, _: &Program) {}
