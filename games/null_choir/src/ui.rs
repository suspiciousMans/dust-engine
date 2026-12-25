//! Everything drawn: the bench, the stop list, dialogue, results, journal.
//! 400x225, four violet steps and one gold that only ever means "speaking".

use dust_engine::pixel::{Color, PixelCanvas};

use crate::bench::Bench;
use crate::circuit::{idx, pin_of, Kind, Pin, BH, BW, DX, DY};
use crate::game::*;
use crate::levels::{self, COUNT, DEFS, STOPS};
use crate::palette::*;
use crate::spec::Goal;

pub const BX: i32 = 4;
pub const BY: i32 = 15;
pub const CELL: i32 = 8;
const PAL_Y: i32 = 153;
const PAL_W: i32 = 22;

/// (x, y, w, label) of the bench buttons.
pub const BUTTONS: [(i32, i32, i32, &str); 6] = [(282, 189, 34, "RUN"), (318, 189, 36, "HEAR"), (356, 189, 38, "TARGET"), (282, 201, 34, "UNDO"), (318, 201, 36, "CLEAR"), (356, 201, 38, "MENU")];

pub fn board_cell(mx: i32, my: i32) -> Option<(usize, usize)> {
    let (x, y) = (mx - BX, my - BY);
    if x < 0 || y < 0 || x >= BW as i32 * CELL || y >= BH as i32 * CELL {
        return None;
    }
    Some(((x / CELL) as usize, (y / CELL) as usize))
}

pub fn palette_hit(mx: i32, my: i32, n: usize) -> Option<usize> {
    if my < PAL_Y || my >= PAL_Y + 12 || mx < BX {
        return None;
    }
    let i = ((mx - BX) / PAL_W) as usize;
    (i < n).then_some(i)
}

pub fn button_hit(mx: i32, my: i32) -> Option<usize> {
    BUTTONS.iter().position(|(x, y, w, _)| mx >= *x && mx < x + w && my >= *y && my < y + 10)
}

pub fn wrap(text: &str, cols: usize) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > cols {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        out.push(line);
    }
    out
}

fn panel(c: &mut PixelCanvas, x: i32, y: i32, w: i32, h: i32, title: &str) {
    c.rect(x, y, w, h, DIM);
    if !title.is_empty() {
        let tw = PixelCanvas::text_width(title) + 6;
        c.fill_rect(x + 6, y - 1, tw, 3, BLACK);
        c.text(x + 9, y - 3, title, MID);
    }
}

fn inverse(c: &mut PixelCanvas, x: i32, y: i32, w: i32, text: &str) {
    c.fill_rect(x, y - 1, w, 9, BRIGHT);
    c.text(x + 2, y, text, BLACK);
}

fn button(c: &mut PixelCanvas, x: i32, y: i32, w: i32, text: &str, hot: bool) {
    if hot {
        c.fill_rect(x, y, w, 10, BRIGHT);
        c.text_centered(x + w / 2, y + 1, text, BLACK);
    } else {
        c.rect(x, y, w, 10, MID);
        c.text_centered(x + w / 2, y + 1, text, MID);
    }
}

/// Organ pipes along the top of a scene; `water` is the tide line.
fn pipes(c: &mut PixelCanvas, y0: i32, t: f32, glow: usize) {
    for i in 0..26 {
        let x = 6 + i * 15;
        let h = 14 + ((i * 37 + 11) % 5) * 5 + if i % 5 == 2 { 8 } else { 0 };
        c.fill_rect(x, y0 - h, 10, h, DIM);
        c.rect(x, y0 - h, 10, h, if (i as usize) < glow { MID } else { DIM });
        c.fill_rect(x + 3, y0 - h + 4, 4, 3, BLACK);
        if (i as usize) < glow {
            c.vline(x + 5, y0 - h + 9, y0 - 2, MID);
        }
    }
    let _ = t;
}

fn tide(c: &mut PixelCanvas, y: i32, t: f32, x0: i32, x1: i32) {
    for x in x0..x1 {
        let wave = ((x as f32 * 0.09 + t * 1.4).sin() * 1.5 + (x as f32 * 0.21 - t * 0.9).sin()) as i32;
        c.set(x, y + wave, MID);
        if x % 3 == 0 {
            c.set(x, y + wave + 3, DIM);
        }
    }
}

// ============================================================ cell drawing

fn connects(b: &Bench, x: usize, y: usize, side: usize) -> bool {
    let (nx, ny) = (x as i32 + DX[side], y as i32 + DY[side]);
    if nx < 0 || ny < 0 || nx >= BW as i32 || ny >= BH as i32 {
        return false;
    }
    let n = b.board.get(nx as usize, ny as usize);
    match n.kind {
        Kind::Empty => false,
        Kind::Wire | Kind::Bridge => true,
        _ => pin_of(n, (side + 2) % 4) != Pin::None,
    }
}

fn arm(c: &mut PixelCanvas, ox: i32, oy: i32, side: usize, col: Color, long: bool) {
    let (a, z) = if long { (0, 7) } else { (4, 7) };
    match side {
        0 => c.fill_rect(ox + a.max(3), oy + 3, z - a.max(3) + 1, 2, col),
        2 => c.fill_rect(ox, oy + 3, if long { 5 } else { 4 }, 2, col),
        1 => c.fill_rect(ox + 3, oy + a.max(3), 2, z - a.max(3) + 1, col),
        _ => c.fill_rect(ox + 3, oy, 2, if long { 5 } else { 4 }, col),
    }
}

fn sig(b: &Bench, cell: usize, side: usize, idle: Color, high: Color, low: Color) -> Color {
    match b.net_high(cell, side) {
        None => idle,
        Some(true) => high,
        Some(false) => low,
    }
}

fn draw_cell(c: &mut PixelCanvas, b: &Bench, x: usize, y: usize, blink: bool) {
    let cell = b.board.get(x, y);
    if cell.kind == Kind::Empty {
        return;
    }
    let (ox, oy) = (BX + x as i32 * CELL, BY + y as i32 * CELL);
    let ci = idx(x, y);
    match cell.kind {
        Kind::Wire => {
            let col = sig(b, ci, 0, MID, PALE, DIM);
            c.fill_rect(ox + 3, oy + 3, 2, 2, col);
            for s in 0..4 {
                if connects(b, x, y, s) {
                    arm(c, ox, oy, s, col, false);
                }
            }
        }
        Kind::Bridge => {
            let h = sig(b, ci, 0, MID, PALE, DIM);
            let v = sig(b, ci, 1, MID, PALE, DIM);
            c.fill_rect(ox, oy + 3, 8, 2, h);
            c.fill_rect(ox + 3, oy, 2, 2, v);
            c.fill_rect(ox + 3, oy + 6, 2, 2, v);
            c.set(ox + 2, oy + 2, h);
            c.set(ox + 5, oy + 2, h);
        }
        Kind::PortIn(i) => {
            let high = b.net_high(ci, 0).unwrap_or(false);
            let on = b.run.is_some() && high;
            c.fill_rect(ox, oy, 8, 8, if on { PALE } else { DIM });
            let ch = b.spec.inputs.get(i as usize).map(|n| n.name()).unwrap_or_default();
            let ch = ch.chars().next().unwrap_or(' ').to_string();
            c.text(ox + 1, oy + 1, &ch, if on { BLACK } else { BRIGHT });
            c.fill_rect(ox + 6, oy + 3, 2, 2, if on { BLACK } else { BRIGHT });
        }
        Kind::PortOut(_) => {
            let high = b.net_high(ci, 2).unwrap_or(false);
            let on = b.run.is_some() && high;
            c.fill_rect(ox, oy, 8, 8, if on { GOLD } else { DIM });
            c.fill_rect(ox, oy + 3, 2, 2, if on { BLACK } else { MID });
            c.rect(ox, oy, 8, 8, if on { GOLD } else { MID });
        }
        k => {
            let on = b.net_high(ci, (cell.rot as usize) % 4).unwrap_or(false);
            let running = b.run.is_some();
            c.fill_rect(ox, oy, 8, 8, DIM);
            let fg = if k == Kind::Src || (running && on) { PALE } else { BRIGHT };
            c.text(ox + 2, oy + 1, k.glyph(), fg);
            for s in 0..4 {
                let p = pin_of(cell, s);
                let (px, py, pw, ph) = match s {
                    0 => (6, 3, 2, 2),
                    1 => (3, 6, 2, 2),
                    2 => (0, 3, 2, 2),
                    _ => (3, 0, 2, 2),
                };
                match p {
                    Pin::Out => c.fill_rect(ox + px, oy + py, pw, ph, if running && on { PALE } else { MID }),
                    Pin::In => c.fill_rect(ox + px, oy + py, pw, ph, MID),
                    Pin::Set | Pin::Reset => c.fill_rect(ox + px, oy + py, pw, ph, BRIGHT),
                    Pin::None => {}
                }
            }
            let _ = blink;
        }
    }
}

/// A part icon (rot 0) at (ox, oy), for the palette and ghosts.
fn part_icon(c: &mut PixelCanvas, ox: i32, oy: i32, kind: Kind, rot: u8, col: Color) {
    let cell = crate::circuit::Cell { kind, rot };
    match kind {
        Kind::Wire => {
            c.fill_rect(ox + 3, oy + 3, 2, 2, col);
            arm(c, ox, oy, 0, col, true);
            arm(c, ox, oy, 2, col, true);
        }
        Kind::Bridge => {
            c.fill_rect(ox, oy + 3, 8, 2, col);
            c.fill_rect(ox + 3, oy, 2, 2, col);
            c.fill_rect(ox + 3, oy + 6, 2, 2, col);
        }
        k => {
            c.fill_rect(ox, oy, 8, 8, DIM);
            c.text(ox + 2, oy + 1, k.glyph(), col);
            for s in 0..4 {
                let (px, py) = [(6, 3), (3, 6), (0, 3), (3, 0)][s];
                match pin_of(cell, s) {
                    Pin::Out => c.fill_rect(ox + px, oy + py, 2, 2, col),
                    Pin::In | Pin::Set | Pin::Reset => c.fill_rect(ox + px, oy + py, 1, 2, MID),
                    Pin::None => {}
                }
            }
        }
    }
}

// ================================================================== bench

pub fn draw_bench(c: &mut PixelCanvas, g: &Game, b: &Bench, pad: bool) {
    c.clear(BLACK);
    let t = g.t;
    // Header
    c.text(4, 3, "NULL CHOIR", MID);
    let title = match b.level {
        Some(l) => levels::name_of(l),
        None => "FREE BENCH".to_string(),
    };
    c.text_centered(200, 3, &title, BRIGHT);
    let stop = b.level.map(|l| STOPS[DEFS[l].stop]).unwrap_or("SANDBOX");
    c.text_right(396, 3, stop, MID);
    c.hline(3, 396, 12, DIM);

    // Board
    c.rect(BX - 1, BY - 1, BW as i32 * CELL + 2, BH as i32 * CELL + 2, DIM);
    if g.settings.grid {
        for y in 0..BH {
            for x in 0..BW {
                if b.board.get(x, y).kind == Kind::Empty {
                    c.set(BX + x as i32 * CELL + 4, BY + y as i32 * CELL + 4, DIM);
                }
            }
        }
    }
    // Port labels in the empty cells beside the ports.
    let n_in = b.spec.inputs.len();
    for (i, input) in b.spec.inputs.iter().enumerate() {
        let y = crate::spec::in_row(i, n_in);
        let label = input.name();
        let mut free = true;
        for k in 1..=2 {
            if b.board.get(k, y).kind != Kind::Empty {
                free = false;
            }
        }
        if free {
            c.text(BX + CELL + 2, BY + y as i32 * CELL + 1, &label, MID);
        }
    }
    for j in 0..b.spec.bits {
        let y = crate::spec::out_row(j, b.spec.bits);
        let weight = 1u32 << (b.spec.bits - 1 - j);
        let label = format!("{weight}");
        let w = PixelCanvas::text_width(&label);
        if (BW - 3..BW - 1).all(|k| b.board.get(k, y).kind == Kind::Empty) {
            c.text(BX + (BW as i32 - 1) * CELL - 3 - w, BY + y as i32 * CELL + 1, &label, MID);
        }
    }
    for y in 0..BH {
        for x in 0..BW {
            draw_cell(c, b, x, y, false);
        }
    }
    // Faults blink.
    if (t * 3.0) as i32 % 2 == 0 {
        for f in &b.circuit.faults {
            for &ci in f.cells() {
                let (x, y) = ((ci % BW) as i32, (ci / BW) as i32);
                c.rect(BX + x * CELL - 1, BY + y * CELL - 1, CELL + 2, CELL + 2, PALE);
            }
        }
    }
    // Cursor and the ghost of the part in hand.
    let (cx, cy) = (b.cx as i32, b.cy as i32);
    let (ox, oy) = (BX + cx * CELL, BY + cy * CELL);
    if b.board.get(b.cx, b.cy).kind == Kind::Empty {
        part_icon(c, ox, oy, b.kind(), b.rot, MID);
    }
    if (t * 2.5) as i32 % 2 == 0 || b.run.is_none() {
        c.rect(ox - 1, oy - 1, CELL + 2, CELL + 2, BRIGHT);
    }

    // Palette strip
    for (i, k) in b.avail.iter().enumerate() {
        let x = BX + i as i32 * PAL_W;
        if i == b.sel {
            c.fill_rect(x, PAL_Y, PAL_W - 2, 12, BRIGHT);
            let fake = crate::circuit::Cell { kind: *k, rot: b.rot };
            let _ = fake;
            part_icon(c, x + 6, PAL_Y + 2, *k, b.rot, BLACK);
            if !matches!(k, Kind::Wire | Kind::Bridge) {
                // glyph on bright: redraw body dark-on-light
                c.fill_rect(x + 6, PAL_Y + 2, 8, 8, BRIGHT);
                c.text(x + 8, PAL_Y + 3, k.glyph(), BLACK);
                for s in 0..4 {
                    let (px, py) = [(6, 3), (3, 6), (0, 3), (3, 0)][s];
                    if pin_of(fake, s) == Pin::Out {
                        c.fill_rect(x + 6 + px, PAL_Y + 2 + py, 2, 2, BLACK);
                    }
                }
            }
        } else {
            c.rect(x, PAL_Y, PAL_W - 2, 12, DIM);
            part_icon(c, x + 6, PAL_Y + 2, *k, 0, MID);
        }
        if i < 9 {
            c.text(x + 2, PAL_Y + 3, &format!("{}", i + 1), if i == b.sel { BLACK } else { DIM });
        }
    }

    draw_scope(c, b, t);
    draw_side(c, g, b);

    // Buttons
    let hot = |i: usize| -> bool {
        match i {
            0 => b.run.as_ref().map_or(false, |r| r.playing),
            _ => false,
        }
    };
    for (i, (x, y, w, label)) in BUTTONS.iter().enumerate() {
        let label = if i == 0 && b.run.as_ref().map_or(false, |r| r.playing) { "STOP" } else { label };
        button(c, *x, *y, *w, label, hot(i));
    }

    // Status line
    if b.msg_t > 0.0 && !b.msg.is_empty() {
        let w = PixelCanvas::text_width(&b.msg) + 8;
        c.fill_rect(200 - w / 2, 213, w, 9, PALE);
        c.text_centered(200, 214, &b.msg, BLACK);
    } else {
        let hint = if pad {
            "A PLACE  X ERASE  Y TURN  LB/RB PART  RT RUN  LT HEAR  B UNDO"
        } else {
            "SPACE PLACE  X ERASE  R TURN  Q/E PART  ENTER RUN  H HEAR  Z UNDO"
        };
        c.text_centered(200, 214, hint, MID);
    }
}

fn draw_scope(c: &mut PixelCanvas, b: &Bench, t: f32) {
    let (x0, y0, w, h) = (4, 167, 272, 45);
    panel(c, x0, y0, w, h, "SCOPE");
    let (px0, py0, pw, ph) = (x0 + 4, y0 + 7, w - 8, 34);
    let max = b.spec.max_value().max(1) as i32;
    let ymap = |v: i32| py0 + ph - 1 - (v * (ph - 2)) / max;
    // Which segment, which window.
    let scored: Vec<usize> = b.spec.segs.iter().enumerate().filter(|(_, s)| s.goal != Goal::Free).map(|(i, _)| i).collect();
    let run = b.run.as_ref();
    let seg_at = |tick: usize| -> usize {
        let mut at = 0;
        for (i, s) in b.spec.segs.iter().enumerate() {
            if tick < at + s.len {
                return i;
            }
            at += s.len;
        }
        b.spec.segs.len().saturating_sub(1)
    };
    let (seg_i, tick) = match run {
        Some(r) => {
            let tk = r.tick.max(1) - 1;
            let mut si = seg_at(tk);
            if b.spec.segs[si].goal == Goal::Free && !r.playing {
                si = *scored.last().unwrap_or(&si);
            }
            (si, if r.playing { tk } else { r.tick.saturating_sub(1) })
        }
        None => (scored.first().copied().unwrap_or(0), 0),
    };
    let seg = b.spec.segs.get(seg_i).copied();
    let seg_start: usize = b.spec.segs.iter().take(seg_i).map(|s| s.len).sum();
    let period = match seg.map(|s| s.goal) {
        Some(Goal::Table(ti)) => b.spec.targets[ti].len(),
        Some(Goal::Voice) => run.and_then(|r| r.trace.segs.get(seg_i).map(|s| s.rot)).unwrap_or(32).max(4),
        _ => 32,
    };
    let win = (2 * period).clamp(16, 128);
    let seg_len = seg.map(|s| s.len).unwrap_or(win);
    let w_end = match run {
        Some(r) if r.playing => (tick + 1).max(win).min(seg_start + seg_len).max(seg_start + win.min(seg_len)),
        Some(r) if r.tick < r.total => (r.tick).max(seg_start + 1).min(seg_start + seg_len),
        Some(_) => seg_start + seg_len,
        None => seg_start + win,
    };
    let w_start = w_end.saturating_sub(win).max(seg_start);
    let tw = pw as f32 / win as f32;
    // Target
    if let Some(Goal::Table(ti)) = seg.map(|s| s.goal) {
        let tt = &b.spec.targets[ti];
        let rot = run.and_then(|r| r.trace.segs.get(seg_i).map(|s| s.rot)).unwrap_or(0);
        let mut prev: Option<i32> = None;
        for k in 0..win {
            let tick = w_start + k;
            let v = tt[(tick - seg_start + rot) % tt.len()] as i32;
            let (xa, xb) = (px0 + (k as f32 * tw) as i32, px0 + ((k + 1) as f32 * tw) as i32 - 1);
            let y = ymap(v);
            c.hline(xa, xb, y, if run.is_some() { MID } else { BRIGHT });
            if let Some(p) = prev {
                c.vline(xa, p.min(y), p.max(y), if run.is_some() { MID } else { BRIGHT });
            }
            prev = Some(y);
        }
    }
    // Output
    if let Some(r) = run {
        let mut prev: Option<i32> = None;
        for k in 0..win {
            let tk = w_start + k;
            if tk >= r.tick || tk >= r.trace.out.len() {
                break;
            }
            let v = r.trace.out[tk] as i32;
            let (xa, xb) = (px0 + (k as f32 * tw) as i32, px0 + ((k + 1) as f32 * tw) as i32 - 1);
            let y = ymap(v);
            c.hline(xa, xb, y, GOLD);
            c.hline(xa, xb, y + 1, GOLD);
            if let Some(p) = prev {
                c.vline(xa, p.min(y), p.max(y), GOLD);
            }
            prev = Some(y);
        }
        // Playhead
        if r.playing && r.tick > w_start {
            let xp = px0 + (((r.tick - w_start) as f32 * tw) as i32).min(pw - 1);
            c.vline(xp, py0, py0 + ph - 1, BRIGHT);
        }
    } else {
        c.text(px0 + 2, py0 + 1, if b.level.is_some() { "TARGET" } else { "PRESS RUN" }, MID);
    }
    // Legend
    if let Some(r) = run {
        let tag = if r.score.pass { "SETTLED" } else { "OUT OF TUNE" };
        let tag = if r.playing { "RUNNING" } else { tag };
        c.text_right(x0 + w - 6, y0 - 3, tag, if r.score.pass && !r.playing { BRIGHT } else { MID });
        if let Some(s) = seg {
            if b.spec.segs.len() > 1 {
                let kk = format!("SEG {}/{}  KEYS {:02b}", seg_i + 1, b.spec.segs.len(), s.keys);
                c.text(px0 + 2, py0 + 1, &kk, MID);
            }
        }
    }
    let _ = t;
}

fn draw_side(c: &mut PixelCanvas, g: &Game, b: &Bench) {
    let (x0, y0, w, h) = (280, 14, 116, 172);
    panel(c, x0, y0, w, h, if b.level.is_some() { "COMMISSION" } else { "FREE BENCH" });
    let mut y = y0 + 6;
    let cols = 18;
    if let Some(l) = b.level {
        for line in wrap(DEFS[l].task, cols) {
            c.text(x0 + 4, y, &line, BRIGHT);
            y += 9;
        }
        y += 3;
        for s in DEFS[l].sheet {
            for line in wrap(s, cols) {
                c.text(x0 + 4, y, &line, MID);
                y += 8;
            }
        }
    } else {
        for s in ["EVERY PART, EVERY INPUT, FIVE RANKS: 16 8 4 2 1.", "", "N AND M TOGGLE THE KEYS K0 AND K1 WHILE IT RUNS.", "", "NOTHING IS JUDGED: JUST LISTEN."] {
            for line in wrap(s, cols) {
                c.text(x0 + 4, y, &line, MID);
                y += 8;
            }
        }
    }
    // In hand
    let ky = y0 + 100;
    c.hline(x0 + 3, x0 + w - 4, ky - 3, DIM);
    let k = b.kind();
    c.text(x0 + 4, ky, &format!("{}  ${}", k.name(), k.price()), BRIGHT);
    let mut yy = ky + 9;
    for line in wrap(k.blurb(), cols) {
        c.text(x0 + 4, yy, &line, MID);
        yy += 8;
    }
    // Stats
    let sy = y0 + 132;
    c.hline(x0 + 3, x0 + w - 4, sy - 3, DIM);
    let score = b.run.as_ref().filter(|r| !r.playing).map(|r| &r.score);
    let cyc = score.map(|s| s.cycles.to_string()).unwrap_or_else(|| format!("~{}", b.circuit.depth));
    let rows = [("CYCLES", cyc, b.par.0), ("COST", b.circuit.cost.to_string(), b.par.1), ("AREA", b.circuit.area.to_string(), b.par.2)];
    for (i, (name, v, par)) in rows.iter().enumerate() {
        let yy = sy + i as i32 * 9;
        c.text(x0 + 4, yy, name, MID);
        c.text_right(x0 + 70, yy, v, BRIGHT);
        if b.level.is_some() {
            c.text(x0 + 76, yy, &format!("PAR {par}"), MID);
        }
    }
    if let Some(l) = b.level {
        if let Some(best) = g.save.solved[l] {
            c.text(x0 + 4, sy + 28, &format!("BEST {}/{}/{}", best.cycles, best.cost, best.area), BRIGHT);
        } else {
            c.text(x0 + 4, sy + 28, "NOT YET SETTLED", MID);
        }
    }
}

// ================================================================= hub

pub fn draw_hub(c: &mut PixelCanvas, g: &Game) {
    c.clear(BLACK);
    pipes(c, 56, g.t, g.save.voices() * 2);
    tide(c, 56 - 2, g.t, 4, 396);
    c.text(4, 3, "NULL CHOIR", MID);
    c.text_centered(200, 3, "THE ORGAN LOFT", BRIGHT);
    c.text_right(396, 3, &format!("{}/{} SETTLED", g.save.solved_count(), COUNT), MID);
    c.hline(3, 396, 12, DIM);

    let unlocked = g.save.unlocked();
    for stop in 0..5 {
        let x0 = 8 + stop as i32 * 78;
        let done = g.save.stop_done(stop);
        c.text(x0, 62, STOPS[stop], if done { BRIGHT } else { MID });
        c.hline(x0, x0 + 70, 72, DIM);
        for (row, l) in Game::stop_levels(stop).iter().enumerate() {
            let y = 84 + row as i32 * 13;
            let sel = g.hub == HubPos::Level(*l);
            let solved = g.save.solved[*l].is_some();
            let open = *l < unlocked;
            if sel {
                c.fill_rect(x0 - 3, y - 6, 74, 13, DIM);
                c.rect(x0 - 3, y - 6, 74, 13, BRIGHT);
            }
            if solved {
                c.fill_circle(x0 + 5, y, 5, BRIGHT);
                c.text_centered(x0 + 5, y - 3, &format!("{}", l + 1), BLACK);
            } else if open {
                c.circle(x0 + 5, y, 5, BRIGHT);
                c.text_centered(x0 + 5, y - 3, &format!("{}", l + 1), BRIGHT);
            } else {
                c.circle(x0 + 5, y, 5, DIM);
                c.text_centered(x0 + 5, y - 3, &format!("{}", l + 1), DIM);
            }
            let name = DEFS[*l].title;
            let name: String = if name.chars().count() > 9 { name.chars().take(8).collect::<String>() + "." } else { name.to_string() };
            c.text(x0 + 13, y - 3, &name, if solved { MID } else if open { BRIGHT } else { DIM });
        }
    }

    // Choir stalls
    let awake = g.save.voices();
    c.text(8, 154, "CHOIR", MID);
    for i in 0..13 {
        let x = 54 + i * 24;
        let lit = i < awake as i32;
        let col = if lit { BRIGHT } else { DIM };
        if i == 12 {
            c.circle(x + 5, 158, 3, if lit { GOLD } else { DIM });
            if lit {
                c.fill_circle(x + 5, 158, 2, GOLD);
            }
            c.rect(x, 162, 11, 9, if lit { GOLD } else { DIM });
            if !lit {
                c.text(x + 3, 163, "?", MID);
            }
        } else {
            c.fill_circle(x + 5, 158, 2, col);
            c.fill_rect(x + 2, 161, 7, 8, col);
            if lit {
                c.set(x + 5, 158, BLACK);
            }
        }
    }

    // Selected detail
    panel(c, 4, 172, 392, 31, "");
    match g.hub {
        HubPos::Level(l) => {
            c.text(10, 176, &levels::name_of(l), BRIGHT);
            c.text(10, 185, DEFS[l].task, MID);
            let open = l < unlocked;
            let s = if let Some(b) = g.save.solved[l] {
                format!("BEST  CYCLES {}  COST {}  AREA {}", b.cycles, b.cost, b.area)
            } else if open {
                "READY".to_string()
            } else {
                "LOCKED: SETTLE THE ONE BEFORE".to_string()
            };
            c.text(10, 194, &s, MID);
        }
        HubPos::Bar(i) => {
            let t = [("FREE BENCH", if g.save.sandbox_open() { "EVERY PART, EVERY INPUT, NO JUDGE" } else { "OPENS WHEN THE DIAPASON IS SETTLED" }), ("JOURNAL", "VOSS'S NOTEBOOK, THE ROSTER, THE LEDGER"), ("MENU", "PAUSE, SETTINGS, TITLE")][i];
            c.text(10, 176, t.0, BRIGHT);
            c.text(10, 185, t.1, MID);
        }
    }
    // Bar
    let labels = ["FREE BENCH", "JOURNAL", "MENU"];
    let mut x = 6;
    for (i, l) in labels.iter().enumerate() {
        let w = PixelCanvas::text_width(l) + 8;
        let sel = g.hub == HubPos::Bar(i);
        let off = i == 0 && !g.save.sandbox_open();
        if sel {
            c.fill_rect(x, 205, w, 9, BRIGHT);
            c.text(x + 4, 206, l, BLACK);
        } else {
            c.rect(x, 205, w, 9, MID);
            c.text(x + 4, 206, l, if off { DIM } else { MID });
        }
        x += w + 6;
    }
    c.text_right(394, 206, k("ENTER OPEN  TAB JOURNAL"), MID);
    if g.toast_t > 0.0 {
        let w = PixelCanvas::text_width(&g.toast) + 8;
        c.fill_rect(200 - w / 2, 20, w, 9, PALE);
        c.text_centered(200, 21, &g.toast, BLACK);
    }
}

// ============================================================= dialogue

fn speaker_icon(c: &mut PixelCanvas, x: i32, y: i32, who: &str, t: f32) {
    c.rect(x, y, 44, 44, DIM);
    let (cx, cy) = (x + 22, y + 22);
    match who {
        "DEAN" => {
            // a telephone: dial and handset
            c.circle(cx, cy + 4, 11, MID);
            c.circle(cx, cy + 4, 3, MID);
            for k in 0..8 {
                let a = k as f32 * 0.6 + 0.4;
                c.set(cx + (a.cos() * 7.0) as i32, cy + 4 + (a.sin() * 7.0) as i32, BRIGHT);
            }
            c.fill_rect(cx - 12, cy - 14, 24, 4, BRIGHT);
            c.fill_rect(cx - 14, cy - 12, 4, 5, BRIGHT);
            c.fill_rect(cx + 10, cy - 12, 4, 5, BRIGHT);
        }
        "WREN" => {
            // a lantern, flame guttering
            c.rect(cx - 7, cy - 6, 14, 18, MID);
            c.line(cx - 7, cy - 6, cx, cy - 13, MID);
            c.line(cx + 7, cy - 6, cx, cy - 13, MID);
            let f = ((t * 6.0).sin() * 1.5) as i32;
            c.fill_circle(cx + f / 2, cy + 3, 3, BRIGHT);
            c.set(cx, cy + 3, PALE);
            c.hline(cx - 7, cx + 7, cy + 13, MID);
        }
        "VOSS" | "VOSS NOTEBOOK" => {
            // an open book
            c.rect(cx - 15, cy - 10, 15, 20, MID);
            c.rect(cx, cy - 10, 15, 20, MID);
            for k in 0..4 {
                c.hline(cx - 12, cx - 3, cy - 5 + k * 4, MID);
                c.hline(cx + 3, cx + 12, cy - 5 + k * 4, MID);
            }
        }
        "YOU" => {
            // a relay coil and armature
            c.rect(cx - 12, cy - 8, 16, 16, MID);
            for k in 0..4 {
                c.vline(cx - 9 + k * 4, cy - 6, cy + 6, MID);
            }
            c.line(cx + 6, cy - 10, cx + 14, cy + 6, BRIGHT);
            c.fill_circle(cx + 14, cy + 6, 2, BRIGHT);
        }
        "" => {
            // pipes
            for k in 0..5 {
                let h = 10 + (k * 7) % 14;
                c.fill_rect(cx - 15 + k * 7, cy + 14 - h, 5, h, MID);
            }
        }
        _ => {
            // a chorister: head, gown, open mouth
            c.fill_circle(cx, cy - 7, 6, BRIGHT);
            c.fill_rect(cx - 2, cy - 7, 4, 2, BLACK);
            c.set(cx - 3, cy - 9, BLACK);
            c.set(cx + 3, cy - 9, BLACK);
            c.polygon(&[(cx - 4, cy - 1), (cx + 4, cy - 1), (cx + 12, cy + 16), (cx - 12, cy + 16)], MID);
            c.fill_rect(cx - 2, cy + 2, 4, 12, DIM);
        }
    }
}

pub fn draw_dialogue(c: &mut PixelCanvas, g: &Game) {
    c.clear(BLACK);
    let water = 76 - (g.save.voices() as i32) * 2;
    pipes(c, 90, g.t, g.save.voices() * 2);
    tide(c, water + 14, g.t, 4, 396);
    let Some(d) = g.dlg.as_ref() else { return };
    let v = d.view(&g.story.dlg, 1);
    // Box
    c.fill_rect(4, 106, 392, 106, BLACK);
    panel(c, 4, 106, 392, 106, "");
    let who = v.speaker.as_str();
    speaker_icon(c, 10, 112, if who.starts_with("VOSS") { "VOSS" } else { who }, g.t);
    let name = if who.is_empty() { "ST ALDOUS" } else { who };
    c.text(60, 112, name, BRIGHT);
    c.hline(60, 390, 122, DIM);
    let text: String = v.text.chars().take(v.visible).collect();
    let full = wrap(&v.text, 54);
    let mut shown = 0usize;
    let y = 126;
    for (i, line) in full.iter().enumerate() {
        let n = line.chars().count();
        let part: String = text.chars().skip(shown).take(n).collect();
        c.text(60, y + i as i32 * 9, &part, if v.line_done { BRIGHT } else { PALE });
        shown += n + 1;
    }
    if !v.choices.is_empty() && v.line_done {
        let base = 126 + full.len() as i32 * 9 + 5;
        for (i, ch) in v.choices.iter().enumerate() {
            let y = base + i as i32 * 10;
            if i == v.cursor {
                let w = PixelCanvas::text_width(ch) + 6;
                inverse(c, 58, y, w.min(330), ch);
            } else {
                c.text(61, y, ch, MID);
            }
        }
    } else if v.line_done && (g.t * 2.0) as i32 % 2 == 0 {
        c.text(382, 198, ">", BRIGHT);
    }
    if v.choices.is_empty() {
        c.text(60, 200, k("ENTER NEXT  BACKSPACE FASTER"), MID);
    }
}

// ================================================================ result

fn draw_hist(c: &mut PixelCanvas, x: i32, y: i32, w: i32, title: &str, h: &hist::Histogram, you: u32, par: u32, newb: bool) {
    panel(c, x, y, w, 118, title);
    let n = h.bins.len();
    let max = h.bins.iter().copied().max().unwrap_or(1).max(1);
    let bw = ((w - 10) / n as i32).max(2);
    let base = y + 80;
    let left = x + 5 + ((w - 10) - bw * n as i32) / 2;
    for (i, v) in h.bins.iter().enumerate() {
        let bh = (*v as i32 * 56) / max as i32;
        let col = if i == h.you_bin { GOLD } else { MID };
        if *v > 0 {
            c.fill_rect(left + i as i32 * bw, base - bh.max(1), bw - 1, bh.max(1), col);
        }
    }
    c.hline(x + 4, x + w - 5, base + 1, DIM);
    // par marker
    if par >= h.lo {
        let pb = ((par - h.lo) / h.step) as usize;
        if pb < n {
            let px = left + pb as i32 * bw + bw / 2 - 1;
            c.fill_rect(px, base + 3, 3, 3, BRIGHT);
        }
    }
    let yb = left + h.you_bin as i32 * bw + bw / 2 - 1;
    c.fill_rect(yb, base + 3, 3, 3, GOLD);
    c.text(x + 5, y + 90, &format!("YOU {you}{}", if newb { " NEW BEST" } else { "" }), BRIGHT);
    c.text(x + 5, y + 99, &format!("PAR {par}   RANGE {}-{}", h.lo, h.lo + h.step * n as u32 - 1), MID);
    c.text(x + 5, y + 108, &format!("BEATS {}% OF LEDGER", h.better_than), MID);
}

use crate::hist;

pub fn draw_result(c: &mut PixelCanvas, g: &Game) {
    c.clear(BLACK);
    let Some(r) = g.result.as_ref() else { return };
    c.text(4, 3, "NULL CHOIR", MID);
    c.text_centered(200, 3, &format!("COMMISSION {} SETTLED", r.level + 1), BRIGHT);
    c.hline(3, 396, 12, DIM);
    c.text_centered(200, 18, &DEFS[r.level].title.to_string(), PALE);
    c.text_centered(200, 28, "THE LEDGER OF ORGANISTS: EVERY HAND THAT TUNED THIS RANK", MID);
    let w = 126;
    let vals = [r.you.cycles, r.you.cost, r.you.area];
    let pars = [r.par.0, r.par.1, r.par.2];
    for (i, name) in ["CYCLES", "COST", "AREA"].iter().enumerate() {
        draw_hist(c, 6 + i as i32 * 131, 46, w, name, &r.hists[i], vals[i], pars[i], r.new_best[i] && !r.first);
    }
    c.text_centered(200, 172, if r.first { "THE ORGAN KEEPS YOUR WORK. THE NEXT COMMISSION IS OPEN." } else { "YOUR BEST BARS ARE KEPT." }, MID);
    c.text_centered(200, 184, "LOWER IS BETTER. GOLD IS YOU, WHITE MARKS THE CHOIR MASTER'S PAR.", MID);
    c.text_centered(200, 212, k("ENTER CONTINUE     BACKSPACE KEEP TUNING"), BRIGHT);
}

// ================================================================ journal

pub fn draw_journal(c: &mut PixelCanvas, g: &Game) {
    c.clear(BLACK);
    c.text(4, 3, "NULL CHOIR", MID);
    c.text_centered(200, 3, "JOURNAL", BRIGHT);
    c.hline(3, 396, 12, DIM);
    let tabs = [(JournalTab::Notebook, "NOTEBOOK"), (JournalTab::Roster, "ROSTER"), (JournalTab::Ledger, "LEDGER")];
    let mut x = 6;
    for (t, name) in tabs {
        let w = PixelCanvas::text_width(name) + 10;
        if g.tab == t {
            c.fill_rect(x, 15, w, 10, BRIGHT);
            c.text(x + 5, 16, name, BLACK);
        } else {
            c.rect(x, 15, w, 10, DIM);
            c.text(x + 5, 16, name, MID);
        }
        x += w + 4;
    }
    panel(c, 4, 32, 120, 176, "");
    panel(c, 128, 32, 268, 176, "");
    match g.tab {
        JournalTab::Notebook => {
            let n = g.save.solved_count();
            if n == 0 {
                c.text(10, 40, "NO PAGES YET.", MID);
                c.text(134, 40, "SETTLE A COMMISSION TO READ", MID);
                c.text(134, 49, "WHAT VOSS WROTE.", MID);
            } else {
                let start = g.page.saturating_sub(15);
                for (row, i) in (start..n.min(start + 17)).enumerate() {
                    let y = 38 + row as i32 * 10;
                    let label = format!("{:02} {}", i + 1, DEFS[i].title);
                    let label: String = label.chars().take(19).collect();
                    if i == g.page {
                        inverse(c, 8, y, 112, &label);
                    } else {
                        c.text(10, y, &label, MID);
                    }
                }
                if let Some((title, lines)) = g.story.text_of(&format!("note{}", g.page + 1)) {
                    c.text(134, 38, &title, BRIGHT);
                    c.hline(134, 390, 47, DIM);
                    let mut y = 52;
                    for (_, text) in lines {
                        for l in wrap(&text, 42) {
                            c.text(134, y, &l, MID);
                            y += 9;
                        }
                        y += 5;
                    }
                }
            }
        }
        JournalTab::Roster => {
            for i in 0..13 {
                let y = 38 + i as i32 * 12;
                let open = g.roster_open(i);
                let label = if open { format!("{:02} {}", i + 1, roster_name(g, i)) } else { format!("{:02} ----------", i + 1) };
                let label: String = label.chars().take(19).collect();
                if i == g.page {
                    inverse(c, 8, y, 112, &label);
                } else {
                    c.text(10, y, &label, if open { MID } else { DIM });
                }
            }
            if g.roster_open(g.page) {
                if let Some((title, lines)) = g.story.text_of(&format!("roster{}", g.page + 1)) {
                    c.text(134, 38, &title, BRIGHT);
                    c.hline(134, 390, 47, DIM);
                    let mut y = 52;
                    for (_, text) in lines {
                        for l in wrap(&text, 42) {
                            c.text(134, y, &l, MID);
                            y += 9;
                        }
                    }
                    let body = if g.page < 12 { "VOICE HELD IN A NULL RELAY. NOT YET RELEASED." } else { "STALL XIII WAITS." };
                    c.text(134, y + 8, body, MID);
                }
            } else {
                c.text(134, 38, "NOT YET HEARD.", MID);
                c.text(134, 47, "SETTLE THE STOP TO WAKE THIS VOICE.", MID);
            }
        }
        JournalTab::Ledger => {
            c.text(10, 38, "COMMISSION", MID);
            let start = g.page.saturating_sub(15);
            for (row, i) in (start..COUNT.min(start + 17)).enumerate() {
                let y = 48 + row as i32 * 9;
                let label: String = format!("{:02} {}", i + 1, DEFS[i].title).chars().take(19).collect();
                if i == g.page {
                    inverse(c, 8, y, 112, &label);
                } else {
                    c.text(10, y, &label, if g.save.solved[i].is_some() { MID } else { DIM });
                }
            }
            let l = g.page.min(COUNT - 1);
            c.text(134, 38, &levels::name_of(l), BRIGHT);
            c.hline(134, 390, 47, DIM);
            let par = levels::par(l);
            c.text(134, 54, "           CYCLES   COST   AREA", MID);
            c.text(134, 66, &format!("PAR        {:>6} {:>6} {:>6}", par.0, par.1, par.2), MID);
            match g.save.solved[l] {
                Some(b) => {
                    c.text(134, 78, &format!("YOUR BEST  {:>6} {:>6} {:>6}", b.cycles, b.cost, b.area), BRIGHT);
                    let stars = (b.cycles <= par.0) as u8 + (b.cost <= par.1) as u8 + (b.area <= par.2) as u8;
                    c.text(134, 94, &format!("AT OR UNDER PAR: {}/3", stars), if stars == 3 { GOLD } else { MID });
                }
                None => {
                    c.text(134, 78, "NOT YET SETTLED", MID);
                }
            }
            let solved = g.save.solved.iter().flatten().count();
            let t = g.save.secs as u32;
            c.text(134, 118, &format!("SETTLED {solved}/{COUNT}    TIME {}:{:02}:{:02}", t / 3600, (t / 60) % 60, t % 60), MID);
        }
    }
    c.text_centered(200, 214, k("Q/E TABS   UP/DOWN PAGE   ESC BACK"), MID);
}

fn roster_name(g: &Game, i: usize) -> String {
    g.story.text_of(&format!("roster{}", i + 1)).map(|(t, _)| t.split(',').next().unwrap_or("").to_string()).unwrap_or_default()
}

// ================================================================= menus

pub fn draw_title(c: &mut PixelCanvas, g: &Game) {
    c.clear(BLACK);
    pipes(c, 96, g.t, 26);
    tide(c, 98, g.t, 4, 396);
    tide(c, 104, g.t * 0.8 + 3.0, 4, 396);
    let t = "NULL CHOIR";
    let w = PixelCanvas::text_width_scaled(t, 4);
    c.text_scaled(200 - w / 2, 108, t, BRIGHT, 4);
    c.text_centered(200, 146, "A RELAY ORGAN PUZZLE.  WIRE THE WAVE.  HEAR IT.", MID);
    let has = !g.slots.is_empty();
    for (i, item) in TITLE_ITEMS.iter().enumerate() {
        let y = 160 + i as i32 * 11;
        let off = i == 0 && !has;
        if i == g.cur {
            let w = PixelCanvas::text_width(item) + 12;
            c.fill_rect(200 - w / 2, y - 1, w, 10, BRIGHT);
            c.text_centered(200, y, item, BLACK);
        } else {
            c.text_centered(200, y, item, if off { DIM } else { MID });
        }
    }
    c.text(4, 216, "A GAME ON THE DUST ENGINE", MID);
}

pub fn draw_slots(c: &mut PixelCanvas, g: &Game, new: bool) {
    c.clear(BLACK);
    c.text_centered(200, 8, if new { "NEW GAME: PICK A SLOT" } else { "LOAD" }, BRIGHT);
    c.hline(3, 396, 18, DIM);
    for s in 0..3u32 {
        let y = 40 + s as i32 * 40;
        let info = g.slots.iter().find(|i| i.slot == s + 1);
        let sel = g.cur as u32 == s;
        panel(c, 60, y, 280, 32, "");
        if sel {
            c.rect(59, y - 1, 282, 34, BRIGHT);
        }
        c.text(70, y + 6, &format!("SLOT {}", s + 1), if sel { BRIGHT } else { MID });
        match info {
            Some(i) => {
                c.text(70, y + 17, &i.label, MID);
                c.text_right(330, y + 6, &crate::save::ago(i.saved_at_unix), MID);
                if new {
                    c.text_right(330, y + 17, "OVERWRITES", BRIGHT);
                }
            }
            None => {
                c.text(70, y + 17, "EMPTY", MID);
            }
        }
    }
    c.text_centered(200, 214, if new { k("ENTER START   ESC BACK") } else { k("ENTER LOAD   X DELETE   ESC BACK") }, MID);
}

pub fn draw_settings(c: &mut PixelCanvas, g: &Game) {
    c.clear(BLACK);
    c.text_centered(200, 8, "SETTINGS", BRIGHT);
    c.hline(3, 396, 18, DIM);
    let s = &g.settings;
    let bar = |v: f32| -> String {
        let n = (v * 10.0).round() as usize;
        format!("[{}{}]", "#".repeat(n), ".".repeat(10 - n))
    };
    let vals = [bar(s.volume), bar(s.music), ["SLOW", "NORMAL", "FAST", "BLUR"][s.speed as usize].to_string(), if s.bloom { "ON".into() } else { "OFF".into() }, if s.grid { "ON".into() } else { "OFF".into() }, String::new()];
    for (i, name) in SETTINGS_ITEMS.iter().enumerate() {
        let y = 40 + i as i32 * 16;
        if i == g.cur {
            c.fill_rect(70, y - 2, 260, 12, BRIGHT);
            c.text(76, y, name, BLACK);
            c.text_right(324, y, &vals[i], BLACK);
        } else {
            c.text(76, y, name, MID);
            c.text_right(324, y, &vals[i], BRIGHT);
        }
    }
    c.text_centered(200, 214, k("UP/DOWN CHOOSE   LEFT/RIGHT CHANGE   ESC BACK"), MID);
}

pub fn draw_controls(c: &mut PixelCanvas) {
    c.clear(BLACK);
    c.text_centered(200, 8, "CONTROLS", BRIGHT);
    c.hline(3, 396, 18, DIM);
    let rows: [(&str, &str); 14] = [
        ("MOVE CURSOR", "ARROWS / WASD  /  D-PAD / STICK  /  MOUSE"),
        ("PLACE PART", "SPACE  /  A  /  LEFT CLICK  (HOLD AND MOVE TO PAINT)"),
        ("ERASE", "X  /  X BUTTON  /  RIGHT CLICK"),
        ("TURN PART", "R  /  Y  /  MIDDLE CLICK"),
        ("CHOOSE PART", "Q E  /  LB RB  /  1-9  /  MOUSE WHEEL"),
        ("PICK UP", "C  /  CLICK A PALETTE SLOT"),
        ("RUN", "ENTER  /  RT  /  RUN BUTTON"),
        ("HEAR YOURS", "H  /  LT"),
        ("HEAR TARGET", "T  /  RB WHILE HOLDING LB"),
        ("SCRUB TICKS", ", AND .  /  STICK LEFT RIGHT AFTER A RUN"),
        ("UNDO / REDO", "Z  Y  /  B"),
        ("SHIFT BUILD", "SHIFT + ARROWS"),
        ("SANDBOX KEYS", "N AND M TOGGLE K0 AND K1  /  STICK CLICKS"),
        ("PAUSE / JOURNAL", "ESC  /  START   TAB  /  BACK"),
    ];
    for (i, (a, b)) in rows.iter().enumerate() {
        let y = 26 + i as i32 * 12;
        c.text(24, y, a, BRIGHT);
        c.text(130, y, b, MID);
    }
    c.text_centered(200, 214, "ESC BACK", MID);
}

pub fn draw_pause(c: &mut PixelCanvas, g: &Game) {
    c.fill_rect(120, 50, 160, 110, BLACK);
    panel(c, 120, 50, 160, 110, "PAUSED");
    for (i, item) in PAUSE_ITEMS.iter().enumerate() {
        let y = 66 + i as i32 * 16;
        if i == g.cur {
            c.fill_rect(130, y - 2, 140, 12, BRIGHT);
            c.text_centered(200, y, item, BLACK);
        } else {
            c.text_centered(200, y, item, MID);
        }
    }
}

pub fn draw_ending(c: &mut PixelCanvas, g: &Game) {
    c.clear(BLACK);
    let Some(i) = g.ending else { return };
    let e = &g.story.dlg.endings[i];
    let ending_glow = ((g.t * 0.2).min(1.0) * 26.0) as usize;
    pipes(c, 96, g.t, ending_glow);
    tide(c, 98, g.t, 4, 396);
    c.fill_rect(10, 108, 380, 106, BLACK);
    c.text_centered(200, 112, &e.title, BRIGHT);
    c.hline(40, 360, 122, DIM);
    let page = g.ending_page.min(e.lines.len() - 1);
    let text = &e.lines[page];
    let shown = ((g.dlg_t * 52.0) as usize).min(text.chars().count());
    let part: String = text.chars().take(shown).collect();
    let full = wrap(text, 58);
    let mut used = 0usize;
    for (k, line) in full.iter().enumerate() {
        let n = line.chars().count();
        let seg: String = part.chars().skip(used).take(n).collect();
        c.text(40, 130 + k as i32 * 10, &seg, BRIGHT);
        used += n + 1;
    }
    c.text_right(392, 214, &format!("{}/{}  {}", page + 1, e.lines.len(), k("ENTER")), MID);
}

pub fn draw_credits(c: &mut PixelCanvas, g: &Game) {
    c.clear(BLACK);
    pipes(c, 224, g.t, 26);
    let lines = [
        "NULL CHOIR",
        "",
        "A RELAY ORGAN PUZZLE",
        "BUILT ON THE DUST ENGINE",
        "",
        "TWENTY-THREE COMMISSIONS",
        "FIVE STOPS, THIRTEEN STALLS",
        "",
        "THE ORGAN KEEPS YOUR WORK",
        "",
        "THANK YOU FOR LISTENING",
    ];
    let y0 = 230 - (g.credits_t * 14.0) as i32;
    for (i, l) in lines.iter().enumerate() {
        let y = y0 + i as i32 * 14;
        if (-8..225).contains(&y) {
            let w = PixelCanvas::text_width(l) + 8;
            c.fill_rect(200 - w / 2, y - 2, w, 11, BLACK);
            c.text_centered(200, y, l, if i == 0 { PALE } else { BRIGHT });
        }
    }
}

thread_local! {
    static PAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A keyboard hint line as the player should read it: swapped for the controller's buttons
/// when a pad is in use.
fn k(kb: &'static str) -> &'static str {
    if !PAD.with(|p| p.get()) {
        return kb;
    }
    match kb {
        "ENTER OPEN  TAB JOURNAL" => "A OPEN  VIEW JOURNAL",
        "ENTER NEXT  BACKSPACE FASTER" => "A NEXT  X FASTER",
        "ENTER CONTINUE     BACKSPACE KEEP TUNING" => "A CONTINUE     X KEEP TUNING",
        "Q/E TABS   UP/DOWN PAGE   ESC BACK" => "LB/RB TABS   D-PAD PAGE   B BACK",
        "ENTER START   ESC BACK" => "A START   B BACK",
        "ENTER LOAD   X DELETE   ESC BACK" => "A LOAD   X DELETE   B BACK",
        "ENTER" => "A",
        "UP/DOWN CHOOSE   LEFT/RIGHT CHANGE   ESC BACK" => "D-PAD CHOOSE / CHANGE   B BACK",
        other => other,
    }
}

pub fn render(c: &mut PixelCanvas, g: &Game, pad: bool) {
    PAD.with(|p| p.set(pad));
    match g.screen {
        Screen::Title => draw_title(c, g),
        Screen::Slots { new } => draw_slots(c, g, new),
        Screen::Settings => draw_settings(c, g),
        Screen::Controls => draw_controls(c),
        Screen::Hub => draw_hub(c, g),
        Screen::Dialogue => draw_dialogue(c, g),
        Screen::Bench => {
            if let Some(b) = g.bench.as_ref() {
                draw_bench(c, g, b, pad);
            }
        }
        Screen::Result => draw_result(c, g),
        Screen::Journal => draw_journal(c, g),
        Screen::Pause => {
            match g.pause_src {
                Screen::Bench => {
                    if let Some(b) = g.bench.as_ref() {
                        draw_bench(c, g, b, pad)
                    }
                }
                _ => draw_hub(c, g),
            }
            draw_pause(c, g);
        }
        Screen::Ending => draw_ending(c, g),
        Screen::Credits => draw_credits(c, g),
    }
}
