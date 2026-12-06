//! Everything drawn on top of the world, in the console's bitmap voice.

use dust_engine::pixel::{BlendMode, PixelCanvas};
use glam::Vec2;

use crate::art::{self, Art, T, VIEW_H, VIEW_W, VIEW_Y};
use crate::defs::*;
use crate::game::*;
use crate::kit::*;
use crate::map::*;
use crate::palette::*;
use crate::pen::Pen;
use crate::sim::*;
use crate::sprites;

pub const TITLE_Y: i32 = 132;
pub const PAUSE_Y: i32 = 70;
pub const SLOT_Y: i32 = 60;
pub const SET_Y: i32 = 60;
const BAR_Y: i32 = VIEW_Y + VIEW_H;

pub fn roman(n: u32) -> String {
    let t = [(10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    let mut n = n;
    let mut s = String::new();
    for (v, r) in t {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    s
}

pub fn menu_row(i: usize, first: i32, gap: i32) -> Rect {
    Rect::new(120, first + i as i32 * gap, 160, gap - 2)
}

pub fn title_items(g: &Game) -> Vec<&'static str> {
    let mut v = Vec::new();
    if g.has_saves() {
        v.push("CONTINUE");
    }
    v.extend(["NEW GAME"]);
    if g.has_saves() {
        v.push("LOAD");
    }
    v.extend(["SETTINGS", "CONTROLS", "QUIT"]);
    v
}

pub fn pause_items(g: &Game) -> Vec<&'static str> {
    let mut v = vec!["RESUME", "SAVE", "LOAD", "SETTINGS", "CONTROLS"];
    if g.town.guide_step().is_some() {
        v.push("SKIP GUIDE");
    }
    v.push("TITLE");
    v
}

pub fn choice_rect(i: usize) -> Rect {
    Rect::new(16, 172 + i as i32 * 12, 368, 11)
}

pub fn bar_rects(g: &Game) -> Vec<Rect> {
    (0..g.cat_menu().len()).map(|i| Rect::new(4 + i as i32 * 22, BAR_Y + 12, 20, 20)).collect()
}

pub fn tab_rects() -> Vec<Rect> {
    (0..4).map(|i| Rect::new(4 + i * 46, BAR_Y + 1, 44, 9)).collect()
}

fn dim_alpha(c: &mut PixelCanvas, r: Rect, a: u8) {
    c.blend = BlendMode::Alpha;
    c.fill_rect(r.x, r.y, r.w, r.h, [0, 0, 0, a]);
    c.blend = BlendMode::Replace;
}

pub fn draw(c: &mut PixelCanvas, g: &Game, art: &mut Art) {
    c.clear(BG);
    match &g.screen {
        Screen::Title { sel } => title(c, g, *sel),
        Screen::Intro { page, t } => intro(c, g, *page, *t),
        Screen::Ending { page, t } => ending(c, g, *page, *t),
        Screen::Slots { sel, mode, .. } => slots_view(c, g, *sel, *mode),
        Screen::Settings { sel, .. } => settings_view(c, g, *sel),
        Screen::Controls { .. } => controls(c),
        _ => {
            world(c, g, art);
            match &g.screen {
                Screen::Pause { sel } => pause(c, g, *sel),
                Screen::Report { t } => report(c, g, *t),
                Screen::Ledger { page, scroll } => ledger(c, g, *page, *scroll),
                Screen::Lost { sel } => lost(c, g, *sel),
                _ => {}
            }
        }
    }
}

// ---------- the world and its HUD ----------
fn world(c: &mut PixelCanvas, g: &Game, art: &mut Art) {
    let cam = g.cam_i();
    art.render(c, &g.town, cam, g.time);
    overlays(c, g, cam);
    hud_top(c, g);
    if g.minimap && matches!(g.screen, Screen::Play) {
        minimap(c, g, cam);
    }
    goals(c, g);
    bottom(c, g);
    toasts(c, g);
    if g.runner.is_some() {
        dialogue(c, g);
    } else if matches!(g.screen, Screen::Play) {
        if let Some(t) = g.guide_text() {
            guide(c, g, t);
        }
        if g.banner > 0.0 {
            banner(c, g);
        }
    }
}

fn overlays(c: &mut PixelCanvas, g: &Game, cam: (i32, i32)) {
    let to_screen = |tx: f32, tz: f32| ((tx * T as f32) as i32 - cam.0, (tz * T as f32) as i32 - cam.1 + VIEW_Y);
    // Flare beams.
    for (a, b, t) in &g.flares {
        let (ax, ay) = to_screen(a.x, a.y);
        let (bx, by) = to_screen(b.x, b.y);
        c.blend = BlendMode::Additive;
        let k = (*t * 4.0).min(1.0);
        c.line(ax, ay - 6, bx, by - 4, [(255.0 * k) as u8, (210.0 * k) as u8, (140.0 * k) as u8, 255]);
        c.blend = BlendMode::Replace;
    }
    if !matches!(g.screen, Screen::Play) || g.runner.is_some() {
        return;
    }
    let pulse = (g.time * 5.0).sin() * 0.5 + 0.5;
    let (cx, cz) = g.cursor;
    match g.tool {
        Tool::Build => {
            let Some(kind) = g.selected_kind() else { return };
            let d = def(kind);
            let (ox, oz) = g.footprint_origin(kind);
            let ok = g.town.can_place(kind, ox, oz);
            let col = if ok.is_ok() { GREEN } else { RED };
            let (sx, sy) = (ox * T - cam.0, oz * T - cam.1 + VIEW_Y);
            // Ghost sprite, dithered.
            let mut tmp = PixelCanvas::new(40, 48);
            tmp.clear([0, 0, 0, 255]);
            {
                let mut pen = Pen::new(&mut tmp, 8, 20, -100, 100);
                sprites::building(&mut pen, kind, 1.0, g.time, false);
            }
            for y in 0..48 {
                for x in 0..40 {
                    if (x + y) % 2 == 0 {
                        if let Some(p) = tmp.get(x, y) {
                            if p[0] > 12 || p[1] > 12 || p[2] > 12 {
                                if sy + y - 20 >= VIEW_Y && sy + y - 20 < BAR_Y {
                                    c.set(sx + x - 8, sy + y - 20, p);
                                }
                            }
                        }
                    }
                }
            }
            brackets(c, Rect::new(sx - 1, sy - 1, d.w * T + 2, d.h * T + 2), 3, col);
            c.rect(sx, sy, d.w * T, d.h * T, col);
            if d.light > 0.0 {
                let ctr = (sx + d.w * T / 2, sy + d.h * T / 2);
                ring(c, ctr.0, ctr.1, (d.light * T as f32) as i32, if kind == Kind::Lantern || kind == Kind::Beacon { CYAN } else { BRIGHT });
            }
            if let Err(e) = ok {
                let msg = e.text();
                let w = PixelCanvas::text_width(&msg) + 6;
                let tx = (sx + d.w * T / 2 - w / 2).clamp(2, VIEW_W - w - 2);
                let ty = (sy - 12).max(VIEW_Y + 2);
                c.fill_rect(tx, ty, w, 10, BG);
                c.rect(tx, ty, w, 10, RED);
                c.text(tx + 3, ty + 2, &msg, RED);
            }
        }
        Tool::Select => {
            let (sx, sy) = (cx * T - cam.0, cz * T - cam.1 + VIEW_Y);
            let (mut w, mut h, mut ox, mut oy) = (T, T, sx, sy);
            if let Some(b) = g.town.building_at(cx, cz) {
                let d = def(b.kind);
                w = d.w * T;
                h = d.h * T;
                ox = b.tx * T - cam.0;
                oy = b.tz * T - cam.1 + VIEW_Y;
                if d.light > 0.0 && b.built() {
                    ring(c, ox + w / 2, oy + h / 2, (d.light * T as f32) as i32, DIM);
                }
                if b.kind == Kind::Lamplighter || b.kind == Kind::WatchPost {
                    let r = if b.kind == Kind::Lamplighter { 14.0 } else { 8.0 };
                    ring(c, ox + w / 2, oy + h / 2, (r * T as f32) as i32, DIM);
                }
            }
            brackets(c, Rect::new(ox - 1, oy - 1, w + 2, h + 2), if pulse > 0.5 { 4 } else { 3 }, BRIGHT);
        }
    }
}

fn ring(c: &mut PixelCanvas, cx: i32, cy: i32, r: i32, col: dust_engine::pixel::Color) {
    let steps = (r * 3).max(24);
    for i in 0..steps {
        if i % 3 != 0 {
            continue;
        }
        let a = i as f32 / steps as f32 * std::f32::consts::TAU;
        let (x, y) = (cx + (a.cos() * r as f32) as i32, cy + (a.sin() * r as f32) as i32);
        if y >= VIEW_Y && y < BAR_Y {
            c.set(x, y, col);
        }
    }
}

fn hud_top(c: &mut PixelCanvas, g: &Game) {
    let t = &g.town;
    c.fill_rect(0, 0, VIEW_W, VIEW_Y, BG);
    c.hline(0, VIEW_W - 1, VIEW_Y - 1, DIM);
    c.text(3, 3, &format!("NIGHT {}", roman(t.night)), BRIGHT);
    let (label, frac, col) = match t.phase {
        Phase::Dusk => ("DUSK", t.phase_t / dusk_len(t.night), MID),
        Phase::Dim => ("THE DIM", t.phase_t / dim_len(t.night), VIOLET),
        Phase::Dawn => ("DAWN", 1.0, BRIGHT),
        _ => ("", 0.0, DIM),
    };
    let lx = c.text(60, 2, label, col);
    let frac = if t.clock_held && t.phase == Phase::Dusk { 0.0 } else { frac };
    meter(c, Rect::new(lx + 4, 1, 52, 8), frac, col);
    if g.fast {
        c.text(lx + 60, 2, ">>>", BRIGHT);
    }
    let souls = format!("SOULS {}/{}", t.pop, t.beds());
    c.text(214, 2, &souls, if t.pop > t.beds() { RED } else { MID });
    let hx = c.text(290, 2, "HOPE", MID);
    meter(c, Rect::new(hx + 3, 1, 36, 8), t.hope / 100.0, if t.hope < 25.0 { RED } else { BRIGHT });
    if t.pressure_known {
        let px = c.text(358 - 28, 2, "", MID);
        let _ = px;
    }
    let mut x = 3;
    for r in ALL_RES {
        let col = sprites::res_color(r);
        c.fill_rect(x, 12, 5, 5, col);
        let amount = t.stock.get(r);
        let s = format!("{}", amount as i32);
        let warn = (r == Res::Food && amount < t.pop as f32 * 3.0) || (r == Res::Tallow && amount < 6.0);
        c.text(x + 7, 11, &s, if warn { RED } else { MID });
        x += 7 + 6 * 4 + 6;
    }
    if t.pressure_known {
        let s = format!("DIM {}%", t.pressure_pct() as i32);
        c.text_right(VIEW_W - 3, 11, &s, if t.pressure > 60.0 { VIOLET } else { MID });
    }
}

fn minimap(c: &mut PixelCanvas, g: &Game, cam: (i32, i32)) {
    let (x0, y0) = (VIEW_W - 68, VIEW_Y + 3);
    c.fill_rect(x0 - 2, y0 - 2, 68, 68, BG);
    c.rect(x0 - 2, y0 - 2, 68, 68, DIM);
    let t = &g.town;
    for tz in 0..crate::map::H as i32 {
        for tx in 0..crate::map::W as i32 {
            if !t.is_explored(tx, tz) {
                continue;
            }
            let l = t.light_at(tx, tz);
            let col = match t.map.at(tx as usize, tz as usize) {
                Ground::Water => [0x20, 0x40, 0x60, 255],
                Ground::Rock => [0x40, 0x40, 0x48, 255],
                Ground::Forest => [0x24, 0x38, 0x26, 255],
                Ground::Lumen => [0x30, 0x80, 0x98, 255],
                Ground::Ore => [0x80, 0x50, 0x30, 255],
                Ground::Throat | Ground::Fissure => [0x50, 0x30, 0x80, 255],
                _ => [0x40, 0x30, 0x20, 255],
            };
            let k = 0.45 + l.min(1.0) * 0.9;
            c.set(x0 + tx, y0 + tz, [(col[0] as f32 * k).min(255.0) as u8, (col[1] as f32 * k).min(255.0) as u8, (col[2] as f32 * k).min(255.0) as u8, 255]);
        }
    }
    for b in &t.buildings {
        let d = def(b.kind);
        c.fill_rect(x0 + b.tx, y0 + b.tz, d.w.min(2), d.h.min(2), if b.kind.is_lantern() { BRIGHT } else { WHITE });
    }
    for h in &t.hushes {
        c.set(x0 + h.pos.x as i32, y0 + h.pos.y as i32, VIOLET);
    }
    c.rect(x0 + cam.0 / T, y0 + cam.1 / T, VIEW_W / T, VIEW_H / T, MID);
    c.set(x0 + g.cursor.0, y0 + g.cursor.1, WHITE);
}

fn goals(c: &mut PixelCanvas, g: &Game) {
    let t = &g.town;
    if t.goal_defs.is_empty() || g.runner.is_some() || !matches!(g.screen, Screen::Play) {
        return;
    }
    let n = t.goal_defs.len().min(4);
    let w = t.goal_defs.iter().take(4).map(|(s, _)| PixelCanvas::text_width(s) + 14).max().unwrap_or(60).max(70);
    dim_alpha(c, Rect::new(2, VIEW_Y + 2, w + 4, n as i32 * 9 + 12), 170);
    c.text(5, VIEW_Y + 4, "GOALS", DIM);
    for (i, (text, _)) in t.goal_defs.iter().take(4).enumerate() {
        let done = t.goals_done.get(i).copied().unwrap_or(false);
        let y = VIEW_Y + 13 + i as i32 * 9;
        c.text(5, y, if done { "+" } else { "-" }, if done { GREEN } else { MID });
        c.text(13, y, text, if done { DIM } else { MID });
    }
}

fn bottom(c: &mut PixelCanvas, g: &Game) {
    c.fill_rect(0, BAR_Y, VIEW_W, 240 - BAR_Y, BG);
    c.hline(0, VIEW_W - 1, BAR_Y, DIM);
    let t = &g.town;
    match g.tool {
        Tool::Build => {
            let cur = g.selected_kind();
            for (i, (cat, name)) in CATS.iter().enumerate() {
                let r = tab_rects()[i];
                let on = cur.map_or(false, |k| def(k).cat == *cat);
                let avail = g.menu().iter().any(|&k| def(k).cat == *cat);
                let col = if on { BRIGHT } else if avail { MID } else { DIM };
                if on {
                    c.fill_rect(r.x, r.y, r.w, r.h, DIM);
                }
                c.text(r.x + 2, r.y + 1, &format!("{} {}", i + 1, name), col);
            }
            let items = g.cat_menu();
            for (i, r) in bar_rects(g).iter().enumerate() {
                let k = items[i];
                let on = Some(k) == cur;
                let ok = t.can_place(k, 9999, 9999).err() != Some(Deny::Locked);
                let _ = ok;
                let afford = def(k).cost.iter().all(|&(r, v)| t.stock.get(r) + 1e-3 >= v);
                icon(c, *r, k, afford);
                if on {
                    brackets(c, Rect::new(r.x - 1, r.y - 1, r.w + 2, r.h + 2), 4, BRIGHT);
                } else {
                    c.rect(r.x, r.y, r.w, r.h, DIM);
                }
                if g.town.guide_step().map_or(false, |s| matches!((s, k), (1, Kind::Lamp) | (2, Kind::Woodcutter) | (3, Kind::Cabin) | (4, Kind::Lamplighter))) && (g.time * 3.0) as i32 % 2 == 0 {
                    brackets(c, Rect::new(r.x - 2, r.y - 2, r.w + 4, r.h + 4), 5, WHITE);
                }
            }
            if let Some(k) = cur {
                let d = def(k);
                let x = 262;
                c.text(x, BAR_Y + 3, d.name, BRIGHT);
                let mut cx = x;
                for &(r, v) in d.cost {
                    let have = t.stock.get(r) + 1e-3 >= v;
                    c.fill_rect(cx, BAR_Y + 13, 4, 4, sprites::res_color(r));
                    cx = c.text(cx + 6, BAR_Y + 12, &format!("{}", v as i32), if have { MID } else { RED }) + 4;
                }
                if d.light > 0.0 {
                    c.text(cx, BAR_Y + 12, &format!("R{}", d.light as i32), BRIGHT);
                }
                for (i, l) in wrap(d.desc, 22).iter().take(2).enumerate() {
                    c.text(x, BAR_Y + 21 + i as i32 * 8, l, DIM);
                }
            }
        }
        Tool::Select => select_info(c, g),
    }
}

fn icon(c: &mut PixelCanvas, r: Rect, k: Kind, afford: bool) {
    let mut tmp = PixelCanvas::new(40, 44);
    tmp.clear([0, 0, 0, 255]);
    {
        let mut pen = Pen::new(&mut tmp, 8, 20, -100, 100);
        sprites::building(&mut pen, k, 1.0, 0.0, false);
    }
    // Bounding box of what was drawn.
    let (mut x0, mut y0, mut x1, mut y1) = (40, 44, 0, 0);
    for y in 0..44 {
        for x in 0..40 {
            if let Some(p) = tmp.get(x, y) {
                if p[0] > 6 || p[1] > 6 || p[2] > 6 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                }
            }
        }
    }
    if x1 < x0 {
        return;
    }
    let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
    let s = (w as f32 / (r.w - 2) as f32).max(h as f32 / (r.h - 2) as f32).max(1.0);
    let (dw, dh) = ((w as f32 / s) as i32, (h as f32 / s) as i32);
    for y in 0..dh {
        for x in 0..dw {
            if let Some(p) = tmp.get(x0 + (x as f32 * s) as i32, y0 + (y as f32 * s) as i32) {
                if p[0] > 6 || p[1] > 6 || p[2] > 6 {
                    let k = if afford { 1.0 } else { 0.4 };
                    c.set(r.x + 1 + (r.w - 2 - dw) / 2 + x, r.y + 1 + (r.h - 2 - dh) + y, [(p[0] as f32 * k) as u8, (p[1] as f32 * k) as u8, (p[2] as f32 * k) as u8, 255]);
                }
            }
        }
    }
}

fn select_info(c: &mut PixelCanvas, g: &Game) {
    let t = &g.town;
    let (cx, cz) = g.cursor;
    let x = 4;
    let ground = t.map.get(cx, cz).map(|gr| gr.name()).unwrap_or("");
    if !t.is_explored(cx, cz) {
        c.text(x, BAR_Y + 4, "Unknown. No light has reached here.", DIM);
        keys(c, g);
        return;
    }
    if let Some(b) = t.building_at(cx, cz) {
        let d = def(b.kind);
        let name = if b.built() { d.name.to_string() } else { format!("{} ({}%)", d.name, (b.progress * 100.0) as i32) };
        c.text(x, BAR_Y + 4, &name, BRIGHT);
        let mut line = Vec::new();
        if b.built() {
            if b.kind.is_lantern() {
                line.push(if b.lit { format!("LIT  {}: {:.0}%", b.fuel_kind.name().to_uppercase(), 100.0 * b.fuel / d.tank) } else { "OUT. [SPACE] to relight".to_string() });
            }
            if d.jobs > 0 {
                line.push(format!("CREW {}/{}  {}", b.workers, d.jobs, ["OFF", "LOW", "NORMAL", "FIRST"][b.prio as usize % 4]));
                if b.workers == 0 && b.prio > 0 {
                    line.push("no one to work (dark or no hands)".into());
                }
            }
            if b.kind.beds() > 0 {
                line.push(format!("BEDS {}/{}", b.residents, b.kind.beds()));
            }
            line.push(format!("HP {}%", (100.0 * b.hp / max_hp(b.kind)) as i32));
        } else {
            line.push(format!("BUILDERS {}", b.builders));
        }
        c.text(x, BAR_Y + 14, &line.join("   "), MID);
        for (i, l) in wrap(d.desc, 40).iter().take(2).enumerate() {
            c.text(x, BAR_Y + 23 + i as i32 * 8 - if i == 1 { 0 } else { 0 }, l, DIM);
        }
    } else {
        c.text(x, BAR_Y + 4, ground, BRIGHT);
        let l = t.light_at(cx, cz);
        let a = t.map.amount[idx(cx as usize, cz as usize)];
        let mut s = format!("LIGHT {}%", (l * 100.0) as i32);
        if a > 1.0 {
            s.push_str(&format!("   HOLDS {}", a as i32));
        }
        c.text(x, BAR_Y + 14, &s, if l >= LIT { MID } else { DIM });
        if let Some(li) = t.map.landmark_at(cx as usize, cz as usize) {
            for (i, ln) in wrap(t.map.landmarks[li].kind.note(), 64).iter().take(2).enumerate() {
                c.text(x, BAR_Y + 23 + i as i32 * 8, ln, DIM);
            }
        } else if l < 0.06 {
            c.text(x, BAR_Y + 24, "Too dark to build. Light a lamp nearby.", DIM);
        }
    }
    keys(c, g);
}

fn keys(c: &mut PixelCanvas, g: &Game) {
    let mut x = 252;
    let y = BAR_Y + 4;
    let near_throat = {
        let (tx, tz) = g.town.map.throat;
        (g.cursor.0 as f32 - tx as f32).hypot(g.cursor.1 as f32 - tz as f32) < 5.0
    };
    x = hint(c, x, y, "TAB", "BUILD");
    let _ = x;
    let mut x2 = 252;
    x2 = hint(c, x2, y + 10, "SPC", "USE");
    x2 = hint(c, x2, y + 10, "DEL", "RAZE");
    let _ = x2;
    let mut x3 = 252;
    x3 = hint(c, x3, y + 20, "N", "LEDGER");
    if near_throat {
        hint(c, x3, y + 20, "O", "OFFER");
    } else if g.town.phase == Phase::Dusk && !g.town.clock_held {
        hint(c, x3, y + 20, "C", "CALL DIM");
    }
}

fn toasts(c: &mut PixelCanvas, g: &Game) {
    for (i, t) in g.toasts.iter().rev().take(4).enumerate() {
        let w = PixelCanvas::text_width(&t.text) + 8;
        let x = (VIEW_W - w) / 2;
        let y = VIEW_Y + 4 + i as i32 * 12;
        let a = ((t.t * 2.0).min(1.0) * 255.0) as u8;
        c.blend = BlendMode::Alpha;
        c.fill_rect(x, y, w, 11, [0, 0, 0, (a as f32 * 0.8) as u8]);
        c.blend = BlendMode::Replace;
        if a > 100 {
            c.text(x + 4, y + 2, &t.text, if t.warn { RED } else { BRIGHT });
        }
    }
}

fn guide(c: &mut PixelCanvas, _g: &Game, text: &str) {
    let lines = wrap(text, 52);
    let h = lines.len() as i32 * 9 + 14;
    let r = Rect::new(56, BAR_Y - h - 6, 288, h);
    c.fill_rect(r.x, r.y, r.w, r.h, BG);
    c.rect(r.x, r.y, r.w, r.h, BRIGHT);
    c.text(r.x + 5, r.y + 3, "ODELL", BRIGHT);
    for (i, l) in lines.iter().enumerate() {
        c.text(r.x + 5, r.y + 13 + i as i32 * 9, l, WHITE);
    }
}

fn banner(c: &mut PixelCanvas, g: &Game) {
    let n = g.town.night;
    let info = g.content.night(n);
    let a = (g.banner.min(1.0) * 255.0) as u8;
    dim_alpha(c, Rect::new(0, 80, VIEW_W, 52), (a as f32 * 0.8) as u8);
    if a > 120 {
        c.text_centered(VIEW_W / 2, 88, &format!("NIGHT {}", roman(n)), BRIGHT);
        c.text_centered(VIEW_W / 2, 100, &info.title.to_uppercase(), WHITE);
        c.text_centered(VIEW_W / 2, 114, &info.line, MID);
    }
}

// ---------- dialogue ----------
fn dialogue(c: &mut PixelCanvas, g: &Game) {
    let Some(r) = &g.runner else { return };
    let v = r.view(&g.content.story, 1);
    let top = 140;
    c.fill_rect(8, top, VIEW_W - 16, 236 - top, BG);
    c.rect(8, top, VIEW_W - 16, 236 - top, MID);
    let col = match v.speaker.as_str() {
        "THE DIM" | "The Dim" => VIOLET,
        "Odell" => BRIGHT,
        "Harrow" | "HARROW" => CYAN,
        "" => DIM,
        _ => BRIGHT,
    };
    c.text(16, top + 5, &v.speaker.to_uppercase(), col);
    let shown: String = v.text.chars().take(v.visible).collect();
    for (i, l) in wrap(&shown, 58).iter().take(5).enumerate() {
        c.text(16, top + 16 + i as i32 * 9, l, WHITE);
    }
    if v.choices.is_empty() {
        if v.line_done && (g.time * 2.0) as i32 % 2 == 0 {
            c.text_right(VIEW_W - 16, 226, "ENTER", MID);
        }
    } else {
        for (i, ch) in v.choices.iter().enumerate() {
            row(c, choice_rect(i), i == v.cursor, ch, "");
        }
    }
}

// ---------- screens ----------
fn title(c: &mut PixelCanvas, g: &Game, sel: usize) {
    // A tiny town in the dark: a lamp and a few windows.
    let t = g.time;
    for i in 0..60 {
        let x = ((i * 53) % 400) as i32;
        let y = 100 + ((i * 37) % 130) as i32;
        if hash2(i, 7, 3) < 0.15 {
            c.set(x, y, VIOLET_DIM);
        }
    }
    let flick = 0.8 + 0.2 * (t * 9.0).sin();
    art::glow(c, 200, 96, 60, [255, 150, 60], 0.55 * flick);
    art::glow(c, 200, 96, 24, [255, 210, 140], 0.7 * flick);
    c.fill_rect(199, 96, 2, 2, WHITE);
    c.fill_rect(198, 98, 4, 18, DIM);
    for (i, (x, w, h)) in [(150, 22, 14), (236, 26, 18), (104, 20, 10), (284, 20, 12)].iter().enumerate() {
        let y = 116 - h;
        let lit = (i + (t * 0.3) as usize) % 3 != 0;
        c.fill_rect(*x, y, *w, *h, [24, 16, 12, 255]);
        c.rect(*x, y, *w, *h, DIM);
        if lit {
            c.fill_rect(*x + 4, y + 4, 3, 3, MID);
        }
    }
    c.hline(60, 340, 116, DIM);
    c.text_scaled(200 - PixelCanvas::text_width_scaled("BLACKSEAM", 4) / 2, 22, "BLACKSEAM", BRIGHT, 4);
    c.text_centered(200, 62, &g.content.tagline, MID);
    let items = title_items(g);
    for (i, it) in items.iter().enumerate() {
        row(c, menu_row(i, TITLE_Y, 14), i == sel, it, "");
    }
    c.text_centered(200, 228, &format!("ENDINGS {}/{}", g.endings_seen.len(), g.content.story.endings.len()), DIM);
}

fn intro(c: &mut PixelCanvas, g: &Game, page: usize, t: f32) {
    let n = g.content.intro.len();
    let text = &g.content.intro[page.min(n - 1)];
    let shown: String = text.chars().take((t * 40.0) as usize).collect();
    for (i, l) in wrap(&shown, 50).iter().enumerate() {
        c.text(50, 70 + i as i32 * 11, l, if page + 1 == n { WHITE } else { MID });
    }
    c.text_right(392, 228, "ENTER", DIM);
    let mut x = 8;
    for i in 0..n {
        c.fill_rect(x, 230, 4, 2, if i <= page { MID } else { DIM });
        x += 6;
    }
}

fn ending(c: &mut PixelCanvas, g: &Game, page: usize, t: f32) {
    let Some(e) = g.ending else { return };
    let en = &g.content.story.endings[e];
    if page == 0 {
        c.text_centered(200, 40, "ENDING", DIM);
        c.text_centered(200, 54, &en.title.to_uppercase(), BRIGHT);
    }
    if page < en.lines.len() {
        let shown: String = en.lines[page].chars().take((t * 45.0) as usize).collect();
        for (i, l) in wrap(&shown, 50).iter().enumerate() {
            c.text(50, 86 + i as i32 * 11, l, WHITE);
        }
    } else {
        let tn = &g.town;
        c.text_centered(200, 50, "THE LEDGER CLOSES", BRIGHT);
        let rows = [
            ("NIGHTS KEPT", format!("{}", tn.night)),
            ("SOULS AT THE HEARTH", format!("{}", tn.pop)),
            ("LANTERNS LIT", format!("{}", tn.lantern_count())),
            ("BRASS TAGS RETURNED", format!("{}/{}", tn.tags_returned, TAGS_TOTAL)),
            ("ENDINGS FOUND", format!("{}/{}", g.endings_seen.len(), g.content.story.endings.len())),
        ];
        for (i, (k, v)) in rows.iter().enumerate() {
            kv(c, 110, 80 + i as i32 * 12, 180, k, v, WHITE);
        }
        for (i, l) in g.content.credits.iter().enumerate() {
            c.text_centered(200, 150 + i as i32 * 10, l, DIM);
        }
    }
    c.text_right(392, 228, "ENTER", DIM);
}

fn pause(c: &mut PixelCanvas, g: &Game, sel: usize) {
    dim_alpha(c, Rect::new(0, 0, 400, 240), 190);
    let inner = panel(c, Rect::new(110, 52, 180, 150), "PAUSED", true);
    let _ = inner;
    for (i, it) in pause_items(g).iter().enumerate() {
        row(c, menu_row(i, PAUSE_Y, 13), i == sel, it, "");
    }
    if g.saved_msg > 0.0 {
        c.text_centered(200, 190, "SAVED", GREEN);
    }
}

fn slots_view(c: &mut PixelCanvas, g: &Game, sel: usize, mode: SlotMode) {
    let title = match mode {
        SlotMode::Load => "LOAD",
        SlotMode::Save => "SAVE",
        SlotMode::New => "NEW GAME",
    };
    c.text_centered(200, 24, title, BRIGHT);
    let list = g.store.as_ref().map(|s| s.list()).unwrap_or_default();
    for i in 0..4usize {
        let slot = if i == 3 { crate::slots::AUTO } else { i as u32 + 1 };
        let r = menu_row(i, SLOT_Y, 30);
        let r = Rect::new(60, r.y, 280, 28);
        let info = list.iter().find(|s| s.slot == slot);
        let name = if i == 3 { "AUTOSAVE (DAWN)".to_string() } else { format!("SLOT {}", i + 1) };
        let on = i == sel;
        c.rect(r.x, r.y, r.w, r.h, if on { BRIGHT } else { DIM });
        c.text(r.x + 6, r.y + 5, &name, if on { BRIGHT } else { MID });
        match info {
            Some(inf) => {
                c.text(r.x + 6, r.y + 16, &inf.label, MID);
                c.text_right(r.right() - 6, r.y + 5, &crate::slots::ago(inf.saved_at_unix), DIM);
            }
            None => {
                c.text(r.x + 6, r.y + 16, "EMPTY", DIM);
            }
        }
    }
    hint(c, 60, 222, "ENTER", "SELECT");
    hint(c, 150, 222, "ESC", "BACK");
}

fn settings_view(c: &mut PixelCanvas, g: &Game, sel: usize) {
    c.text_centered(200, 24, "SETTINGS", BRIGHT);
    let s = &g.settings;
    let on = |b: bool| if b { "ON" } else { "OFF" }.to_string();
    let rows = [
        ("BLOOM", on(s.bloom)),
        ("CRT GLASS", on(s.crt)),
        ("VOLUME", format!("{}%", (s.volume * 100.0).round() as i32)),
        ("PACE", crate::settings::PACE_NAMES[s.pace as usize % 3].to_string()),
        ("EDGE SCROLL", on(s.edge_pan)),
        ("TUTORIAL GUIDE", on(s.guide)),
        ("BACK", String::new()),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        let r = Rect::new(80, SET_Y + i as i32 * 14, 240, 12);
        row(c, r, i == sel, k, v);
    }
    c.text_centered(200, 200, "Pace changes how many Hushes come each night.", DIM);
}

fn controls(c: &mut PixelCanvas) {
    c.text_centered(200, 16, "CONTROLS", BRIGHT);
    let rows: [(&str, &str, &str); 14] = [
        ("MOVE CURSOR", "ARROWS / WASD / MOUSE", "STICK / DPAD"),
        ("PLACE / USE", "ENTER / CLICK", "A"),
        ("BUILD MENU", "TAB", "Y"),
        ("NEXT / PREV ITEM", "E / Q / WHEEL", "RB / LB"),
        ("CATEGORY", "1 2 3 4", ""),
        ("RELIGHT / PRIORITY", "SPACE", "X"),
        ("TEAR DOWN (TWICE)", "DEL / RIGHT CLICK", "LB"),
        ("SWITCH FUEL", "F", "RB"),
        ("FAST FORWARD", "HOLD SHIFT", "RT"),
        ("CALL THE DIM", "C (TWICE)", "L-STICK"),
        ("OFFER LUMEN", "O (AT THE THRONE)", "R-STICK"),
        ("LEDGER", "N", "BACK"),
        ("MAP", "M", ""),
        ("PAUSE", "ESC", "START"),
    ];
    c.text(24, 34, "ACTION", DIM);
    c.text(168, 34, "KEYBOARD / MOUSE", DIM);
    c.text(300, 34, "CONTROLLER", DIM);
    for (i, (a, k, p)) in rows.iter().enumerate() {
        let y = 46 + i as i32 * 12;
        c.text(24, y, a, MID);
        c.text(168, y, &k.replace("THRONE", "THROAT"), BRIGHT);
        c.text(300, y, p, CYAN);
    }
    c.text_centered(200, 226, "ESC TO GO BACK", DIM);
}

fn report(c: &mut PixelCanvas, g: &Game, t: f32) {
    dim_alpha(c, Rect::new(0, 0, 400, 240), 215);
    let tn = &g.town;
    let r = &tn.report;
    let inner = panel(c, Rect::new(70, 26, 260, 188), &format!("DAWN: NIGHT {}", roman(tn.night)), true);
    let lines = [
        ("HUSHES DRIVEN OFF", format!("{}", r.kills)),
        ("LAMPS SNUFFED", format!("{}", r.lamps_snuffed)),
        ("BUILDINGS LOST", format!("{}", r.collapsed)),
        ("PEOPLE LOST", format!("{}", r.lost_people)),
        ("NEWCOMERS", format!("{}", r.newcomers)),
        ("LUMEN BURNED", format!("{:.0}", r.lumen_burned)),
        ("TALLOW BURNED", format!("{:.0}", r.tallow_burned)),
        ("FOOD EATEN", format!("{:.0}", r.food_eaten)),
        ("BRASS TAGS FOUND", format!("{}", r.tags_found)),
        ("HOPE", format!("{:.0} > {:.0}", r.hope_from, r.hope_to)),
        ("GOALS", format!("{}/{}", r.goals_done, r.goals_total)),
    ];
    let shown = ((t * 8.0) as usize).min(lines.len());
    for (i, (k, v)) in lines.iter().take(shown).enumerate() {
        kv(c, inner.x + 6, inner.y + 8 + i as i32 * 11, inner.w - 12, k, v, WHITE);
    }
    if !r.gift.is_empty() && shown == lines.len() {
        let g: Vec<String> = r.gift.iter().map(|(res, v)| format!("{} {}", v as &f32, res.name())).collect();
        c.text_centered(200, 172, &format!("GOAL GIFT: {}", g.join(", ")), GREEN);
    }
    if t > 0.6 {
        let label = if tn.night >= NIGHTS { "ENTER: THE LAST CHOICE".to_string() } else { format!("ENTER: BEGIN NIGHT {}", roman(tn.night + 1)) };
        c.text_centered(200, 196, &label, if (g.time * 2.0) as i32 % 2 == 0 { BRIGHT } else { MID });
    }
}

fn lost(c: &mut PixelCanvas, g: &Game, sel: usize) {
    dim_alpha(c, Rect::new(0, 0, 400, 240), 235);
    c.text_centered(200, 50, "THE HEARTH IS DARK", VIOLET);
    for (i, l) in g.content.lost.iter().enumerate() {
        for (j, w) in wrap(l, 52).iter().enumerate() {
            c.text_centered(200, 76 + (i as i32 * 2 + j as i32) * 10, w, MID);
        }
    }
    let has_auto = g.store.as_ref().map_or(false, |s| s.exists(crate::slots::AUTO));
    let mut y = 170;
    let mut items = Vec::new();
    if has_auto {
        items.push("TRY THE NIGHT AGAIN");
    }
    items.push("TITLE");
    for (i, it) in items.iter().enumerate() {
        row(c, Rect::new(120, y, 160, 12), i == sel, it, "");
        y += 14;
    }
}

fn ledger(c: &mut PixelCanvas, g: &Game, page: usize, scroll: usize) {
    dim_alpha(c, Rect::new(0, 0, 400, 240), 225);
    let names = ["GOALS", "BRASS TAGS", "FINDS"];
    let inner = panel(c, Rect::new(30, 22, 340, 196), "LEDGER", true);
    for (i, n) in names.iter().enumerate() {
        let x = inner.x + 4 + i as i32 * 80;
        c.text(x, inner.y + 2, n, if i == page { BRIGHT } else { DIM });
    }
    c.hline(inner.x, inner.right(), inner.y + 12, DIM);
    let tn = &g.town;
    let mut y = inner.y + 18;
    match page {
        0 => {
            let info = g.content.night(tn.night);
            c.text(inner.x + 4, y, &format!("NIGHT {}: {}", roman(tn.night), info.title.to_uppercase()), BRIGHT);
            y += 12;
            for l in wrap(&info.line, 62) {
                c.text(inner.x + 4, y, &l, MID);
                y += 9;
            }
            y += 6;
            for (i, (t, _)) in tn.goal_defs.iter().enumerate() {
                let done = tn.goals_done.get(i).copied().unwrap_or(false);
                c.text(inner.x + 4, y, if done { "[+]" } else { "[ ]" }, if done { GREEN } else { MID });
                c.text(inner.x + 24, y, t, if done { DIM } else { WHITE });
                y += 11;
            }
            y += 6;
            c.text(inner.x + 4, y, &format!("LIT TILES {}   LANTERNS {}   SOULS {}", tn.lit_tiles(), tn.lantern_count(), tn.pop), DIM);
        }
        1 => {
            c.text(inner.x + 4, y, &format!("RETURNED TO THE WALL {}   CARRIED {}", tn.tags_returned, tn.tags.len() as u32 - tn.tags_returned.min(tn.tags.len() as u32)), MID);
            y += 12;
            let per = 12usize;
            let sc = scroll.min((TAGS_TOTAL as usize).saturating_sub(per));
            for i in sc..(sc + per).min(TAGS_TOTAL as usize) {
                let found = tn.tags.contains(&(i as u32));
                let info = g.content.tag(i as u32);
                let line = if found { format!("{}  {}", info.map_or("", |t| t.no.as_str()), info.map_or("", |t| t.name.as_str())) } else { "No. ???  not yet found".to_string() };
                c.text(inner.x + 4, y, &line, if found { WHITE } else { DIM });
                if found {
                    if let Some(n) = info {
                        let note: String = n.note.chars().take(40).collect();
                        c.text(inner.x + 4 + 6 * 22, y, &note, DIM);
                    }
                }
                y += 10;
            }
        }
        _ => {
            let mut notes: Vec<String> = Vec::new();
            for f in &tn.found {
                if let Some(t) = g.content.find(f) {
                    notes.push(t.to_string());
                } else if let Some(n) = f.strip_prefix("lm_") {
                    if let Some(l) = tn.map.landmarks.iter().find(|l| format!("{:?}", l.kind) == n) {
                        notes.push(format!("{}. {}", l.kind.name(), l.kind.note()));
                    }
                }
            }
            let mut lines: Vec<String> = Vec::new();
            for n in &notes {
                lines.extend(wrap(n, 62));
                lines.push(String::new());
            }
            if lines.is_empty() {
                lines.push("Nothing yet. Light the dark and see what it was hiding.".into());
            }
            let sc = scroll.min(lines.len().saturating_sub(14));
            for l in lines.iter().skip(sc).take(15) {
                c.text(inner.x + 4, y, l, MID);
                y += 9;
            }
        }
    }
    c.text_centered(200, 207, "Q/E PAGE   UP/DOWN SCROLL   N CLOSE", DIM);
    let _ = Vec2::ZERO;
}
