//! Every screen, drawn onto the 320x200 canvas.

use dust_engine::pixel::{Color, PixelCanvas};

use crate::art::{self, CARD_H, CARD_W};
use crate::bacc::{self, Out};
use crate::bj;
use crate::cards::{Card, System};
use crate::drills::{self, CPhase, CountMode, TcKind};
use crate::game::*;
use crate::input::Key;
use crate::kit::{self, Rect};
use crate::palette::*;
use crate::table::{BPhase, Bacc, Preroll, TPhase, Table};
use crate::tasks;

pub fn title_rect(i: usize) -> Rect {
    Rect::new(112, 112 + i as i32 * 11, 96, 10)
}
pub fn slot_rect(i: usize) -> Rect {
    Rect::new(24, 40 + i as i32 * 24, 272, 21)
}
pub fn pause_rect(i: usize) -> Rect {
    Rect::new(104, 52 + i as i32 * 13, 112, 12)
}
pub fn hub_rect(i: usize) -> Rect {
    Rect::new(8, 22 + i as i32 * 14, 142, 13)
}
pub fn room_rect(i: usize) -> Rect {
    Rect::new(8, 24 + i as i32 * 15, 150, 14)
}
pub fn practice_rect(i: usize) -> Rect {
    Rect::new(70, 46 + i as i32 * 16, 180, 14)
}

pub fn draw(c: &mut PixelCanvas, g: &Game) {
    c.clear(BLACK);
    match &g.screen {
        Screen::Title { cursor } => title(c, g, *cursor),
        Screen::Slots { cursor } => slots(c, g, *cursor),
        Screen::Settings { cursor, .. } => settings(c, g, *cursor),
        Screen::Controls { .. } => controls(c),
        Screen::Hub { cursor } => hub(c, g, *cursor),
        Screen::Room { room: r, cursor } => room(c, g, *r, *cursor),
        Screen::Lesson { room, page } => lesson(c, g, *room, *page),
        Screen::Practice { cursor } => practice(c, g, *cursor),
        Screen::Dialogue => dialogue(c, g),
        Screen::Task => task(c, g),
        Screen::Result => result(c, g),
        Screen::Journal { cursor } => journal(c, g, *cursor),
        Screen::Pause { cursor } => {
            if g.act.is_some() && g.pause_from_task {
                task(c, g);
            } else {
                hub(c, g, g.frontier());
            }
            pause(c, g, *cursor);
        }
        Screen::Ending { page } => ending(c, g, *page),
        Screen::Credits { t } => credits(c, g, *t),
    }
    if let Some((s, _)) = &g.banner {
        let w = PixelCanvas::text_width(s) + 12;
        let x = 160 - w / 2;
        c.fill_rect(x, 88, w, 14, BLACK);
        c.rect(x, 88, w, 14, BRIGHT);
        c.text_centered(160, 92, s, BRIGHT);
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

fn fit(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max).collect()
    }
}

fn stars_str(n: u8) -> String {
    let mut s = String::new();
    for i in 0..3 {
        s.push(if i < n { '*' } else { '-' });
    }
    s
}

fn star_col(n: u8) -> Color {
    if n >= 3 {
        GOLD
    } else if n > 0 {
        BRIGHT
    } else {
        MID
    }
}

// ---- title -------------------------------------------------------------------------------------------------

fn title(c: &mut PixelCanvas, g: &Game, cursor: usize) {
    art::lamp_scene(c, 0, 0, 320, 96, g.time);
    let w = PixelCanvas::text_width_scaled("TALLY", 5);
    c.text_scaled(160 - w / 2 + 1, 9, "TALLY", BLACK, 5);
    c.text_scaled(160 - w / 2, 8, "TALLY", GOLD, 5);
    // tally marks: four strokes and a gate
    for i in 0..5 {
        let x = 118 + i * 5;
        c.vline(x, 50, 58, BRIGHT);
    }
    c.line(116, 57, 142, 51, BRIGHT);
    c.text_centered(160, 99, &g.content.tagline, MID);
    let items = g.title_items();
    for (i, it) in items.iter().enumerate() {
        let r = title_rect(i);
        kit::row(c, r, i == cursor, it, "");
        if i == cursor {
            c.set(r.x - 4, r.y + 5, BRIGHT);
        }
    }
    c.text_centered(160, 192, "A DUST ENGINE GAME", MID);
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
    let inner = kit::panel(c, Rect::new(60, 30, 200, 100), "SETTINGS", true);
    for (i, (k, v)) in g.settings_items().iter().enumerate() {
        kit::row(c, Rect::new(inner.x, inner.y + 4 + i as i32 * 13, inner.w, 12), i == cursor, k, v);
    }
    c.text_centered(160, 146, "DRILL PACE CHANGES THE CLOCK AND THE CARDS A SECOND", MID);
    footer(c, &[("UP/DN", "PICK"), ("L/R", "CHANGE"), ("ESC", "BACK")]);
}

fn controls(c: &mut PixelCanvas) {
    status(c, "CONTROLS", "");
    let inner = kit::panel(c, Rect::new(10, 20, 300, 164), "AT THE TABLE", true);
    let rows = [
        ("L / DN / R", "FLASH: MINUS ONE, ZERO, PLUS ONE"),
        ("SHIFT+L/R", "THE BIG TAGS (MINUS / PLUS TWO)"),
        ("UP / DOWN", "COUNT ENTRY, BET, ROW"),
        ("SHIFT", "HOLD: STEPS OF FIVE"),
        ("ENTER", "CONFIRM, DEAL, NEXT"),
        ("SPACE", "HURRY THE DEALER, SKIP A CARD"),
        ("H S D P", "HIT, STAND, DOUBLE, SPLIT"),
        ("I", "TAKE INSURANCE (S DECLINES)"),
        ("T", "TIP THE DEALER (COOLS THE HEAT)"),
        ("TAB", "HOLD TO PEEK AT THE COUNT, WHEN ALLOWED"),
        ("C", "COACH ON OR OFF"),
        ("1-9", "PICK A TABLE ON THE FLOOR"),
        ("L", "A ROOM'S LESSON"),
        ("R", "TRY A TASK AGAIN"),
        ("N", "THE JOURNAL"),
        ("ESC", "MENU"),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        let y = inner.y + 1 + i as i32 * 9;
        c.text(inner.x, y, k, BRIGHT);
        c.text(inner.x + 70, y, v, MID);
    }
    c.text_centered(160, 190, "MOUSE: CLICK THE BUTTONS ON SCREEN", MID);
}

// ---- the school --------------------------------------------------------------------------------------------

fn hub(c: &mut PixelCanvas, g: &Game, cursor: usize) {
    let (got, max) = g.stars_total();
    status(c, "THE TALLY ROOM", &format!("{got} OF {max} STARS"));
    let left = kit::panel(c, Rect::new(4, 16, 150, 170), "ROOMS", true);
    for (i, r) in g.rooms.iter().enumerate() {
        let rr = hub_rect(i);
        let open = g.room_unlocked(i);
        let (rs, rm) = g.room_stars(i);
        let label = if open { format!("{} {}", i + 1, r.name) } else { format!("{} ?????", i + 1) };
        let mark = if !open { "--".to_string() } else if g.room_cleared(i) { format!("{}/{}", rs, rm) } else { String::new() };
        if i == cursor {
            kit::row(c, Rect::new(left.x, rr.y, left.w, rr.h - 1), true, &label, &mark);
        } else {
            c.text(left.x + 3, rr.y + 3, &label, MID);
            c.text_right(left.right() - 3, rr.y + 3, &mark, if g.room_cleared(i) { GOLD } else { MID });
        }
    }
    let right = kit::panel(c, Rect::new(158, 16, 158, 170), "", false);
    let lit = (0..g.rooms.len()).filter(|&i| g.room_unlocked(i)).count();
    art::building(c, right.x, right.y, right.w, 76, g.time, lit);
    let rm = &g.rooms[cursor.min(g.rooms.len() - 1)];
    let mut y = right.y + 82;
    c.text(right.x, y, rm.name, BRIGHT);
    y += 11;
    for l in kit::wrap(&rm.line.to_uppercase(), 25) {
        c.text(right.x, y, &l, MID);
        y += 8;
    }
    y += 3;
    if g.room_unlocked(cursor) {
        for ti in g.room_tasks(cursor) {
            let t = &g.tasks[ti];
            let s = g.stars_of(t.id);
            c.text(right.x, y, &t.title.to_uppercase(), if s > 0 { BRIGHT } else { MID });
            c.text_right(right.right(), y, &stars_str(s), star_col(s));
            y += 8;
        }
    } else {
        c.text(right.x, y, "CLEAR THE ROOM BEFORE", MID);
        c.text(right.x, y + 8, "THIS ONE TO OPEN IT.", MID);
    }
    footer(c, &[("ENTER", "OPEN"), ("UP/DN", "PICK"), ("N", "JOURNAL"), ("ESC", "MENU")]);
}

fn room(c: &mut PixelCanvas, g: &Game, room: usize, cursor: usize) {
    let r = &g.rooms[room];
    let (rs, rm) = g.room_stars(room);
    status(c, r.name, &format!("{rs} OF {rm} STARS"));
    let ts = g.room_tasks(room);
    let left = kit::panel(c, Rect::new(4, 16, 164, 170), "TASKS", true);
    for (i, &ti) in ts.iter().enumerate() {
        let t = &g.tasks[ti];
        let rr = room_rect(i);
        let s = g.stars_of(t.id);
        let label = fit(&format!("{} {}", i + 1, t.title.to_uppercase()), 21);
        if i == cursor {
            kit::row(c, Rect::new(left.x, rr.y, left.w, rr.h - 1), true, &label, &stars_str(s));
        } else {
            c.text(left.x + 3, rr.y + 3, &label, MID);
            c.text_right(left.right() - 3, rr.y + 3, &stars_str(s), star_col(s));
        }
    }
    let right = kit::panel(c, Rect::new(172, 16, 144, 170), "", false);
    if let Some(&ti) = ts.get(cursor) {
        let t = &g.tasks[ti];
        c.text(right.x, right.y, &t.title.to_uppercase(), BRIGHT);
        let mut y = right.y + 12;
        for l in kit::wrap(&t.blurb.to_uppercase(), 22) {
            c.text(right.x, y, &l, MID);
            y += 8;
        }
        y += 6;
        kit::kv(c, right.x, y, right.w - 8, "PASS", &format!("{}%", (t.pass * 100.0).round() as i32), MID);
        kit::kv(c, right.x, y + 8, right.w - 8, "THREE STARS", &format!("{}%", (t.gold * 100.0).round() as i32), GOLD);
        if let Some(rec) = g.profile.done.get(t.id) {
            kit::kv(c, right.x, y + 20, right.w - 8, "YOUR BEST", &format!("{}%", (rec.best * 100.0).round() as i32), BRIGHT);
            kit::kv(c, right.x, y + 28, right.w - 8, "RUNS", &rec.runs.to_string(), MID);
            if matches!(t.kind, tasks::Kind::Table(_) | tasks::Kind::Bacc(_)) {
                kit::kv(c, right.x, y + 36, right.w - 8, "BEST NET", &format!("${}", rec.best_profit), GOLD);
            }
        }
    }
    footer(c, &[("ENTER", "START"), ("L", "LESSON"), ("UP/DN", "PICK"), ("ESC", "BACK")]);
}

fn lesson(c: &mut PixelCanvas, g: &Game, room: usize, page: usize) {
    let r = &g.rooms[room];
    let Some(l) = g.content.lesson(room) else { return };
    let p = &l.pages[page.min(l.pages.len() - 1)];
    status(c, &format!("LESSON: {}", r.name), &format!("PAGE {} OF {}", page + 1, l.pages.len()));
    let inner = kit::panel(c, Rect::new(8, 18, 304, 166), &p.head, true);
    let mut y = inner.y + 4;
    for ln in kit::wrap(&p.text.to_uppercase(), 48) {
        c.text(inner.x + 2, y, &ln, BRIGHT);
        y += 9;
    }
    demo(c, &p.demo, inner.x, (y + 6).max(inner.y + 56), inner.w, inner.bottom());
    footer(c, &[("L/R", "PAGE"), ("ENTER", "NEXT"), ("ESC", "SKIP")]);
}

fn demo_cards(spec: &str) -> Vec<Card> {
    spec.split(',').filter_map(Card::parse).collect()
}

fn demo(c: &mut PixelCanvas, kind: &str, x: i32, y: i32, w: i32, bottom: i32) {
    let h = bottom - y;
    match kind.split(':').next().unwrap_or("") {
        "tagtable" => {
            let groups: [(&str, &[u8], i32); 3] = [("+1", &[2, 3, 4, 5, 6], 1), ("0", &[7, 8, 9], 0), ("-1", &[10, 11, 12, 13, 1], -1)];
            let mut gy = y;
            for (name, ranks, tag) in groups {
                let col = if tag > 0 { GOLD } else if tag < 0 { RED } else { MID };
                c.text(x + 4, gy + 7, name, col);
                for (i, r) in ranks.iter().enumerate() {
                    art::card_mini(c, x + 36 + i as i32 * 17, gy, &Card::new(*r, if tag < 0 { 1 } else { 0 }));
                }
                gy += 20;
            }
        }
        "cards" => {
            let cards = demo_cards(kind.split(':').nth(1).unwrap_or(""));
            let mut run = 0;
            let n = cards.len() as i32;
            let x0 = x + (w - n * 30) / 2;
            for (i, k) in cards.iter().enumerate() {
                let cx = x0 + i as i32 * 30;
                art::card(c, cx, y, k, 1);
                let t = System::HiLo.tag(k.rank);
                run += t;
                art::tag_mark(c, cx + CARD_W / 2, y + CARD_H + 3, t);
                c.text_centered(cx + CARD_W / 2, y + CARD_H + 13, &format!("{:+}", run), BRIGHT);
            }
            c.text(x + 4, y + CARD_H + 13, "RUN", MID);
        }
        "chart" => chart(c, kind.split(':').nth(1).unwrap_or("hard"), x, y, w, h),
        "ramp" => {
            let rows = [("+1 OR LESS", 1), ("+2", 2), ("+3", 4), ("+4", 6), ("+5 OR MORE", 8)];
            for (i, (name, units)) in rows.iter().enumerate() {
                let yy = y + i as i32 * 12;
                c.text(x + 10, yy + 3, name, MID);
                for k in 0..*units {
                    c.fill_rect(x + 110 + k * 12, yy, 10, 9, GOLD);
                    c.rect(x + 110 + k * 12, yy, 10, 9, hexc(0x8a6a1a));
                }
                c.text(x + 110 + units * 12 + 4, yy + 3, &format!("{units}"), BRIGHT);
            }
        }
        "devs" => {
            for (i, d) in bj::DEVIATIONS.iter().enumerate() {
                let col = i / 9;
                let row = i % 9;
                let xx = x + 6 + col as i32 * 150;
                let yy = y + row as i32 * 9;
                c.text(xx, yy, d.label, MID);
                c.text(xx + 62, yy, &format!("{} {:+}", d.ge.key(), d.at), BRIGHT);
            }
            c.text(x + 6 + 150, y + 8 * 9 + 9, "INSURANCE +3", GOLD);
        }
        "tray" => {
            art::tray(c, x + 20, y + 4, w - 40, 7, 12);
            c.text_centered(x + w / 2, y + 30, "SEVEN HALF-DECKS DEALT OF TWELVE: THREE DECKS LEFT", MID);
            art::tray(c, x + 20, y + 44, w - 40, 3, 12);
            c.text_centered(x + w / 2, y + 70, "THREE DEALT: FOUR AND A HALF LEFT", MID);
        }
        "systems" => {
            c.text(x + 60, y, "A 2 3 4 5 6 7 8 9 T", MID);
            for (i, s) in [System::HiLo, System::Ko, System::HiOpt1, System::Omega2, System::Zen].iter().enumerate() {
                let yy = y + 10 + i as i32 * 10;
                c.text(x, yy, s.name(), BRIGHT);
                for (k, r) in [1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10].iter().enumerate() {
                    let t = s.tag(*r);
                    let col = if t > 0 { GOLD } else if t < 0 { RED } else { DIM };
                    c.text(x + 60 + k as i32 * 12, yy, &format!("{:+}", t).replace("+0", "0"), col);
                }
            }
        }
        "bacc" => {
            c.text(x + 60, y, "A 2 3 4 5 6 7 8 9 T", MID);
            for (i, (name, f)) in [("DRAGON 7", bacc::d7_tag as fn(u8) -> i32), ("PANDA 8", bacc::p8_tag as fn(u8) -> i32)].iter().enumerate() {
                let yy = y + 12 + i as i32 * 12;
                c.text(x, yy, name, BRIGHT);
                for (k, r) in [1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10].iter().enumerate() {
                    let t = f(*r);
                    let col = if t > 0 { GOLD } else if t < 0 { RED } else { DIM };
                    c.text(x + 60 + k as i32 * 12, yy, &format!("{:+}", t).replace("+0", "0"), col);
                }
            }
            c.text(x, y + 44, "DRAGON 7 PAYS 40 TO 1   PANDA 8 PAYS 25 TO 1", MID);
        }
        _ => {}
    }
}

fn hexc(v: u32) -> Color {
    dust_engine::pixel::hex(v)
}

fn chart(c: &mut PixelCanvas, which: &str, x: i32, y: i32, _w: i32, _h: i32) {
    let ups: [u8; 10] = [2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
    let col_x = |i: usize| x + 52 + i as i32 * 24;
    for (i, u) in ups.iter().enumerate() {
        let s = if *u == 11 { "A".to_string() } else { u.to_string() };
        c.text_centered(col_x(i) + 4, y, &s, BRIGHT);
    }
    let card = |v: u8| Card::new(if v == 11 { 1 } else { v.min(10) }, 0);
    let mut rows: Vec<(String, Vec<Card>)> = vec![];
    match which {
        "hard" => {
            for t in [8u8, 9, 10, 11, 12, 13, 14, 15, 16, 17] {
                // two non-pair cards with no ace summing to t
                let (a, b) = if t >= 12 { (10, t - 10) } else if t == 8 { (3, 5) } else { (2, t - 2) };
                let cards = if t == 17 { vec![card(10), card(7)] } else { vec![card(a), card(b)] };
                rows.push((if t == 8 { "5-8".into() } else if t == 17 { "17+".into() } else { t.to_string() }, cards));
            }
        }
        "soft" => {
            for k in 2u8..=9 {
                rows.push((format!("A{k}"), vec![card(11), card(k)]));
            }
        }
        _ => {
            for k in [2u8, 3, 4, 6, 7, 8, 9, 11] {
                let n = if k == 11 { "AA".to_string() } else { format!("{k}{k}") };
                rows.push((n, vec![card(k), Card::new(if k == 11 { 1 } else { k }, 1)]));
            }
        }
    }
    for (r, (label, cards)) in rows.iter().enumerate() {
        let yy = y + 10 + r as i32 * 9;
        c.text(x + 10, yy, label, MID);
        for (i, u) in ups.iter().enumerate() {
            let up = card(*u);
            let a = bj::basic(cards, &up, true, true);
            let (ch, col) = match a {
                bj::Act::Hit => ("H", MID),
                bj::Act::Stand => ("S", BRIGHT),
                bj::Act::Double => ("D", GOLD),
                bj::Act::Split => ("P", NEON),
            };
            c.text_centered(col_x(i) + 4, yy, ch, col);
        }
    }
}

fn practice(c: &mut PixelCanvas, g: &Game, cursor: usize) {
    status(c, "PRACTICE", "ANY DRILL, ANY SYSTEM");
    let p = &g.practice;
    let rows = [
        ("DRILL", PRACTICE_DRILLS[p.drill].to_string()),
        ("SYSTEM", SYSTEMS_NAME(p.sys)),
        ("LENGTH", format!("{}", PRACTICE_LENS[p.len])),
        ("SPEED", format!("{:.1} CARDS A SECOND", PRACTICE_SPEEDS[p.speed])),
        ("START", String::new()),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        kit::row(c, practice_rect(i), i == cursor, k, v);
    }
    c.text_centered(160, 140, "SYSTEM ONLY MATTERS FOR THE COUNTING DRILLS.", MID);
    c.text_centered(160, 150, "SPEED ONLY MATTERS FOR RUNNING COUNT AND DECK ZERO.", MID);
    footer(c, &[("UP/DN", "PICK"), ("L/R", "CHANGE"), ("ENTER", "START"), ("ESC", "BACK")]);
}

#[allow(non_snake_case)]
fn SYSTEMS_NAME(i: usize) -> String {
    crate::cards::SYSTEMS[i % crate::cards::SYSTEMS.len()].name().to_string()
}

fn pause(c: &mut PixelCanvas, g: &Game, cursor: usize) {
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

// ---- dialogue, journal, ending, credits -----------------------------------------------------------------------

fn scene_art(c: &mut PixelCanvas, g: &Game, speaker: &str) {
    let id = g.runner.as_ref().map(|r| g.content.story.scenes[r.scene()].id.clone()).unwrap_or_default();
    let kind = scene_kind(&id, speaker);
    match kind {
        "laundromat" => art::laundromat(c, g.time),
        "window" => art::window_scene(c, g.time),
        "roof" => art::rooftop(c, g.time),
        "heron" => art::heron_sign(c, g.time),
        _ => {
            c.fill_rect(0, 0, 320, 104, hexc(0x0a130e));
            art::lamp_scene(c, 40, 0, 240, 104, g.time);
        }
    }
}

fn scene_kind(id: &str, speaker: &str) -> &'static str {
    match id {
        "intro" | "enter_basic" | "enter_heat" => "laundromat",
        "visit" => "window",
        "clear_dragon" => "roof",
        _ if id.contains("heron") || id == "finale_choice" => "heron",
        _ if speaker.eq_ignore_ascii_case("verrick") => "heron",
        _ => "lamp",
    }
}

fn dialogue(c: &mut PixelCanvas, g: &Game) {
    let Some(r) = &g.runner else { return };
    let v = r.view(&g.content.story, 1);
    scene_art(c, g, &v.speaker);
    kit::cover(c, Rect::new(0, 104, 320, 96));
    let inner = kit::panel(c, Rect::new(8, 112, 304, 76), &v.speaker.to_uppercase(), true);
    art::portrait(c, inner.x + 2, inner.y + 4, &v.speaker);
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
    c.fill_rect(0, 0, 320, 104, hexc(0x0a130e));
    match e.id.as_str() {
        "fair" | "proof" | "job" => art::heron_sign(c, g.time),
        "walk" => art::rooftop(c, g.time),
        _ => art::lamp_scene(c, 40, 0, 240, 104, g.time),
    }
    kit::cover(c, Rect::new(0, 104, 320, 96));
    let inner = kit::panel(c, Rect::new(8, 110, 304, 80), &e.title.to_uppercase(), true);
    let mut y = inner.y + 4;
    if let Some(l) = e.lines.get(page) {
        for w in kit::wrap(&l.to_uppercase(), 48) {
            c.text(inner.x + 4, y, &w, BRIGHT);
            y += 9;
        }
    }
    footer(c, &[("ENTER", "NEXT")]);
}

fn credits(c: &mut PixelCanvas, g: &Game, t: f32) {
    status(c, "TALLY", "");
    let y0 = 190.0 - t * 12.0;
    for (i, l) in g.content.credits.iter().enumerate() {
        let y = y0 as i32 + i as i32 * 12;
        if (14..190).contains(&y) {
            c.text_centered(160, y, &l.to_uppercase(), if l.chars().all(|ch| !ch.is_lowercase()) { BRIGHT } else { MID });
        }
    }
    footer(c, &[("ENTER", "TITLE")]);
}

// ---- results ------------------------------------------------------------------------------------------------------

fn result(c: &mut PixelCanvas, g: &Game) {
    let Some(r) = &g.result else { return };
    let (title, pass, gold) = if r.practice { ("PRACTICE".to_string(), 0.0, 1.0) } else { let t = &g.tasks[r.task]; (t.title.to_uppercase(), t.pass, t.gold) };
    status(c, &title, if r.practice { "" } else if r.passed { "PASSED" } else { "NOT YET" });
    let inner = kit::panel(c, Rect::new(30, 24, 260, 150), if r.passed { "WELL COUNTED" } else { "RESULT" }, true);
    let pct = (r.outcome.acc * 100.0).round() as i32;
    c.text_scaled(inner.x + 8, inner.y + 6, &format!("{pct}%"), if r.passed || r.practice { BRIGHT } else { RED }, 3);
    if !r.practice {
        c.text(inner.x + 100, inner.y + 8, &format!("PASS {}%", (pass * 100.0).round() as i32), MID);
        c.text(inner.x + 100, inner.y + 18, &format!("THREE STARS {}%", (gold * 100.0).round() as i32), GOLD);
        for i in 0..3 {
            let on = i < r.stars;
            let sx = inner.x + 190 + i as i32 * 20;
            art::suit(c, sx, inner.y + 30, 2, if on { GOLD } else { DIM }, 2);
        }
    }
    let mut y = inner.y + 50;
    for l in &r.outcome.lines {
        c.text(inner.x + 8, y, &l.to_uppercase(), if l.contains("BACKED") || l.contains("RAN OUT") || l.contains("MISSED") { RED } else { MID });
        y += 9;
    }
    if r.new_best && r.passed {
        c.text(inner.x + 8, inner.bottom() - 20, "A NEW BEST", GOLD);
    }
    if r.outcome.profit.is_some() && !r.outcome.failed {
        c.text(inner.x + 8, inner.bottom() - 10, "NET IS LUCK. THE PERCENT IS YOU.", MID);
    }
    footer(c, &[("ENTER", "CONTINUE"), ("R", "AGAIN")]);
}

// ---- task: buttons ----------------------------------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Btn {
    pub r: Rect,
    pub label: String,
    pub key: Key,
    pub on: bool,
}

fn row_btns(items: &[(&str, Key, bool)], y: i32, w: i32) -> Vec<Btn> {
    let n = items.len() as i32;
    let gap = 6;
    let total = n * w + (n - 1) * gap;
    let x0 = 160 - total / 2;
    items.iter().enumerate().map(|(i, (l, k, on))| Btn { r: Rect::new(x0 + i as i32 * (w + gap), y, w, 12), label: l.to_string(), key: *k, on: *on }).collect()
}

fn spin_btns(y: i32) -> Vec<Btn> {
    let mut v = vec![Btn { r: Rect::new(100, y, 20, 14), label: "-".into(), key: Key::Down, on: true }, Btn { r: Rect::new(200, y, 20, 14), label: "+".into(), key: Key::Up, on: true }];
    v.push(Btn { r: Rect::new(136, y + 28, 48, 12), label: "OK".into(), key: Key::Enter, on: true });
    v
}

pub fn task_buttons(g: &Game) -> Vec<Btn> {
    let Some((_, act)) = &g.act else { return vec![] };
    match act {
        Activity::Flash(f) => {
            let s = f.sys.span();
            let items: Vec<(String, Key, bool)> = (-s..=s).map(|t| (if t == 0 { "0".to_string() } else { format!("{t:+}") }, Key::Tag(t as i8), true)).collect();
            let refs: Vec<(&str, Key, bool)> = items.iter().map(|(l, k, o)| (l.as_str(), *k, *o)).collect();
            row_btns(&refs, 128, 34)
        }
        Activity::Count(a) => match a.phase {
            CPhase::Show => row_btns(&[("SKIP", Key::Act, true)], 160, 40),
            CPhase::AskRc | CPhase::AskTc => spin_btns(96),
            CPhase::Reveal => row_btns(&[("NEXT", Key::Enter, true)], 150, 48),
        },
        Activity::Tc(_) | Activity::Ramp(_) => spin_btns(96),
        Activity::Strat(s) => {
            if s.cur.insurance {
                row_btns(&[("TAKE I", Key::Ins, true), ("DECLINE S", Key::Stand, true)], 150, 60)
            } else {
                row_btns(&[("HIT H", Key::Hit, true), ("STAND S", Key::Stand, true), ("DOUBLE D", Key::Dbl, true), ("SPLIT P", Key::Split, true)], 150, 54)
            }
        }
        Activity::Floor(f) => {
            if f.asking {
                let mut v = vec![];
                let n = f.tables as i32;
                for i in 0..f.tables {
                    v.push(Btn { r: Rect::new(160 - (n * 40) / 2 + i as i32 * 40, 150, 36, 12), label: format!("{}", i + 1), key: Key::Digit(i as u8 + 1), on: true });
                }
                v.push(Btn { r: Rect::new(136, 166, 48, 12), label: "CALL IT".into(), key: Key::Enter, on: true });
                v
            } else if f.reveal {
                row_btns(&[("NEXT", Key::Enter, true)], 166, 48)
            } else {
                row_btns(&[("HURRY", Key::Act, true)], 166, 48)
            }
        }
        Activity::Table(t) => table_buttons(t),
        Activity::Bacc(b) => bacc_buttons(b),
    }
}

fn table_buttons(t: &Table) -> Vec<Btn> {
    match t.phase {
        TPhase::Preroll => {
            if let Some(p) = &t.pre {
                if p.right.is_some() {
                    return row_btns(&[("OK", Key::Enter, true)], 160, 40);
                }
                if p.asking {
                    return spin_btns(96);
                }
            }
            row_btns(&[("SKIP", Key::Act, true)], 160, 40)
        }
        TPhase::Bet => {
            let mut v = row_btns(&[("BET -", Key::Down, true), ("BET +", Key::Up, true), ("DEAL", Key::Enter, true)], 178, 44);
            if t.cfg.heat {
                v.push(Btn { r: Rect::new(236, 178, 44, 12), label: "TIP T".into(), key: Key::Tip, on: true });
            }
            v
        }
        TPhase::Insure => row_btns(&[("TAKE I", Key::Ins, true), ("DECLINE S", Key::Stand, true)], 178, 60),
        TPhase::Play => row_btns(&[("HIT H", Key::Hit, true), ("STAND S", Key::Stand, true), ("DOUBLE D", Key::Dbl, t.can_double()), ("SPLIT P", Key::Split, t.can_split())], 178, 54),
        TPhase::Check => {
            if t.check_note.is_some() {
                row_btns(&[("OK", Key::Enter, true)], 178, 40)
            } else {
                vec![Btn { r: Rect::new(60, 178, 20, 12), label: "-".into(), key: Key::Down, on: true }, Btn { r: Rect::new(88, 178, 20, 12), label: "+".into(), key: Key::Up, on: true }, Btn { r: Rect::new(116, 178, 48, 12), label: "OK".into(), key: Key::Enter, on: true }]
            }
        }
        TPhase::Audit => {
            if t.audit_asking {
                vec![Btn { r: Rect::new(60, 178, 20, 12), label: "-".into(), key: Key::Down, on: true }, Btn { r: Rect::new(88, 178, 20, 12), label: "+".into(), key: Key::Up, on: true }, Btn { r: Rect::new(116, 178, 48, 12), label: "OK".into(), key: Key::Enter, on: true }]
            } else {
                vec![]
            }
        }
        TPhase::Settle | TPhase::Dealer | TPhase::Deal => row_btns(&[("NEXT", Key::Act, true)], 178, 48),
        TPhase::Done => row_btns(&[("FINISH", Key::Enter, true)], 178, 56),
    }
}

fn bacc_buttons(b: &Bacc) -> Vec<Btn> {
    match b.phase {
        BPhase::Preroll => {
            if let Some(p) = &b.pre {
                if p.right.is_some() {
                    return row_btns(&[("OK", Key::Enter, true)], 160, 40);
                }
                if p.asking {
                    return spin_btns(96);
                }
            }
            row_btns(&[("SKIP", Key::Act, true)], 160, 40)
        }
        BPhase::Bet => row_btns(&[("ROW UP", Key::Up, true), ("ROW DN", Key::Down, true), ("<", Key::Left, true), (">", Key::Right, true), ("DEAL", Key::Enter, true)], 178, 44),
        BPhase::Check => {
            if b.check_note.is_some() {
                row_btns(&[("OK", Key::Enter, true)], 178, 40)
            } else {
                vec![Btn { r: Rect::new(60, 178, 20, 12), label: "-".into(), key: Key::Down, on: true }, Btn { r: Rect::new(88, 178, 20, 12), label: "+".into(), key: Key::Up, on: true }, Btn { r: Rect::new(116, 178, 48, 12), label: "OK".into(), key: Key::Enter, on: true }]
            }
        }
        BPhase::Deal | BPhase::Result => row_btns(&[("NEXT", Key::Act, true)], 178, 48),
        BPhase::Done => row_btns(&[("FINISH", Key::Enter, true)], 178, 56),
    }
}

pub fn task_click(g: &Game, mouse: Option<glam::Vec2>) -> Option<Key> {
    let m = mouse?;
    task_buttons(g).into_iter().find(|b| b.on && b.r.contains(m)).map(|b| b.key)
}

fn draw_buttons(c: &mut PixelCanvas, g: &Game) {
    for b in task_buttons(g) {
        let hot = b.r.contains(g.last_mouse);
        kit::button(c, b.r, &b.label, hot, b.on);
    }
}

// ---- task: drills -------------------------------------------------------------------------------------------------------

fn task_title(g: &Game) -> String {
    match &g.act {
        Some((i, _)) if *i != usize::MAX => g.tasks[*i].title.to_uppercase(),
        _ => "PRACTICE".into(),
    }
}

fn bar(c: &mut PixelCanvas, x: i32, y: i32, w: i32, frac: f32, col: Color) {
    kit::meter(c, Rect::new(x, y, w, 7), frac, col);
}

fn fb(c: &mut PixelCanvas, f: &Option<drills::Fb>, y: i32) {
    if let Some(f) = f {
        if f.t < 2.5 {
            c.text_centered(160, y, &f.text, if f.good { GOLD } else { RED });
        }
    }
}

fn big_number(c: &mut PixelCanvas, label: &str, v: &str, y: i32, col: Color) {
    c.text_centered(160, y - 18, label, MID);
    let w = PixelCanvas::text_width_scaled(v, 3);
    c.rect(124, y - 4, 72, 22, MID);
    c.text_scaled(160 - w / 2, y, v, col, 3);
}

fn task(c: &mut PixelCanvas, g: &Game) {
    let Some((_, act)) = &g.act else { return };
    let title = task_title(g);
    if !matches!(act, Activity::Floor(_) | Activity::Table(_) | Activity::Bacc(_)) {
        art::baize(c, 12, 18, 296, 154);
    }
    match act {
        Activity::Flash(f) => {
            let right = if f.limit > 0.0 { format!("{:.0}S", f.left.ceil()) } else { format!("{} / {}", f.idx.min(f.cards.len()), f.cards.len()) };
            status(c, &title, &right);
            bar(c, 4, 16, 312, f.idx as f32 / f.cards.len().max(1) as f32, MID);
            if let Some(k) = f.current() {
                art::card(c, 138, 36, &k, 2);
            }
            c.text(8, 40, &format!("RIGHT {}", f.right), GOLD);
            c.text(8, 50, &format!("WRONG {}", f.wrong), if f.wrong > 0 { RED } else { MID });
            c.text(8, 60, &format!("STREAK {}", f.streak), BRIGHT);
            fb(c, &f.fb, 112);
            c.text_centered(160, 152, &format!("{}: {}", f.sys.name(), f.sys.summary()), MID);
            if f.sys.span() == 2 {
                c.text_centered(160, 162, "HOLD SHIFT FOR PLUS OR MINUS TWO", MID);
            }
        }
        Activity::Count(a) => {
            let right = format!("TRIAL {} OF {}", (a.trial + 1).min(a.trials), a.trials);
            status(c, &title, &right);
            match a.phase {
                CPhase::Show => {
                    let g_cards = a.current();
                    let n = g_cards.len() as i32;
                    let scale = if n <= 2 { 2 } else { 1 };
                    let cw = CARD_W * scale + 6;
                    let x0 = 160 - (n * cw - 6) / 2;
                    for (i, k) in g_cards.iter().enumerate() {
                        art::card(c, x0 + i as i32 * cw, 56, k, scale);
                    }
                    bar(c, 60, 30, 200, a.g as f32 / a.groups.len().max(1) as f32, MID);
                    c.text_centered(160, 20, &format!("{}   {:.1} CARDS A SECOND", a.sys.name(), a.cps), MID);
                    if a.mode == CountMode::Shoe {
                        art::tray(c, 40, 116, 240, (a.shown.len() as f32 / 26.0).round() as i32, (a.decks as i32) * 2);
                        c.text_centered(160, 142, &format!("{} DECK SHOE, {:.1} DECKS LEFT AT THE END", a.decks, a.decks_left), MID);
                    }
                }
                CPhase::AskRc => big_number(c, if a.mode == CountMode::DeckZero { "THE DECK IS DONE. WHAT DID IT ADD TO?" } else { "WHAT IS THE RUNNING COUNT?" }, &format!("{:+}", a.entry), 80, BRIGHT),
                CPhase::AskTc => big_number(c, &format!("RUNNING COUNT WAS {:+}. WHAT IS THE TRUE COUNT?", a.rc), &format!("{:+}", a.entry), 80, BRIGHT),
                CPhase::Reveal => {
                    c.text_centered(40, 20, "", MID);
                    let ok = a.last_ok;
                    c.text_centered(160, 30, if ok { "THE COUNT WAS RIGHT" } else { "THE COUNT WAS WRONG" }, if ok { GOLD } else { RED });
                    c.text_centered(160, 44, &format!("THE RUNNING COUNT WAS {:+}", a.rc), BRIGHT);
                    if a.mode == CountMode::DeckZero {
                        if let Some(h) = a.hidden {
                            art::card(c, 138, 64, &h, 1);
                            c.text_centered(160, 98, &format!("THE MISSING CARD WAS A {}", h.label()), MID);
                            c.text_centered(160, 108, &format!("ITS TAG IS {:+}, SO THE DECK ENDS ON {:+}", a.sys.tag(h.rank), -a.sys.tag(h.rank)), MID);
                        }
                    }
                    if let Some(tc) = a.last_tc_ok {
                        c.text_centered(160, 118, &format!("TRUE COUNT {:+}   {}", a.true_answer(), if tc { "RIGHT" } else { "WRONG" }), if tc { GOLD } else { RED });
                    }
                }
            }
        }
        Activity::Tc(q) => {
            status(c, &title, &format!("{} OF {}", q.q + 1, q.n));
            match q.kind {
                TcKind::DecksLeft => {
                    let total = q.decks as i32 * 2;
                    let left = (q.decks_left * 2.0).round() as i32;
                    art::tray(c, 40, 40, 240, total - left, total);
                    c.text_centered(160, 66, &format!("DEALT CARDS ARE IN THE TRAY. {} DECK SHOE.", q.decks), MID);
                    big_number(c, "HOW MANY DECKS ARE LEFT?", &format!("{:.1}", q.entry as f32 / 2.0), 96, BRIGHT);
                }
                TcKind::Divide => {
                    c.text_centered(160, 36, &format!("RUNNING COUNT {:+}", q.rc), BRIGHT);
                    c.text_centered(160, 48, &format!("DECKS LEFT {:.1}", q.decks_left), BRIGHT);
                    big_number(c, "WHAT IS THE TRUE COUNT?", &format!("{:+}", q.entry), 96, BRIGHT);
                }
            }
            fb(c, &q.fb, 150);
        }
        Activity::Strat(s) => {
            status(c, &title, &format!("{} OF {}", s.q + 1, s.n));
            c.text(24, 22, if s.cur.insurance { "YOUR HAND" } else { "YOUR HAND" }, MID);
            for (i, k) in s.cur.cards.iter().enumerate() {
                art::card(c, 24 + i as i32 * 48, 34, k, 2);
            }
            let (t, soft) = bj::total(&s.cur.cards);
            c.text(24, 98, &format!("{}{}", if soft { "SOFT " } else { "" }, t), BRIGHT);
            c.text(200, 22, "DEALER SHOWS", MID);
            art::card(c, 204, 34, &s.cur.up, 2);
            if let Some(tc) = s.cur.tc {
                c.text(24, 116, "TRUE COUNT", MID);
                c.text_scaled(24, 126, &format!("{tc:+}"), GOLD, 2);
            }
            if s.cur.insurance {
                c.text_centered(160, 138, "THE DEALER SHOWS AN ACE. INSURANCE?", BRIGHT);
            }
            fb(c, &s.fb, 168);
        }
        Activity::Ramp(q) => {
            status(c, &title, &format!("{} OF {}", q.q + 1, q.n));
            c.text_centered(160, 28, &format!("THE TRUE COUNT IS {:+}", q.tc), GOLD);
            big_number(c, "HOW MANY UNITS DO YOU BET?", &format!("{}", drills::RAMP_STEPS[q.step]), 76, BRIGHT);
            art::chip_stack(c, 150, 150, drills::RAMP_STEPS[q.step].min(8));
            fb(c, &q.fb, 160);
        }
        Activity::Floor(f) => floor(c, f, &title),
        Activity::Table(t) => table(c, g, t, &title),
        Activity::Bacc(b) => bacc_table(c, g, b, &title),
    }
    draw_buttons(c, g);
}

fn floor(c: &mut PixelCanvas, f: &drills::Floor, title: &str) {
    status(c, title, &format!("TRIAL {} OF {}   STEP {} OF {}", (f.trial + 1).min(f.trials), f.trials, f.step.min(f.steps), f.steps));
    let n = f.tables as i32;
    let cols = if n <= 2 { n } else { 2 };
    for i in 0..f.tables {
        let (col, row) = (i as i32 % cols, i as i32 / cols);
        let w = 148;
        let r = Rect::new(8 + col * 156, 18 + row * 62, w, 56);
        let cur = !f.asking && !f.reveal && f.current_table() == i;
        let sel = f.asking && f.cursor == i;
        c.fill_rect(r.x, r.y, r.w, r.h, FELT);
        c.rect(r.x, r.y, r.w, r.h, if cur || sel { BRIGHT } else { DIM });
        c.text(r.x + 4, r.y + 4, &format!("TABLE {}", i + 1), if cur || sel { BRIGHT } else { MID });
        for (k, card) in f.tbl[i].last.iter().take(10).enumerate() {
            let x = r.x + 4 + (k as i32 % 9) * 15;
            art::card_mini(c, x, r.y + 18, card);
        }
        if f.reveal {
            let hot = f.tc_of(i) == f.tc_of(f.hottest());
            c.text_right(r.right() - 4, r.y + 4, &format!("TC {:+}", f.tc_of(i)), if hot { GOLD } else { MID });
        } else {
            c.text_right(r.right() - 4, r.y + 4, &format!("HANDS {}", f.tbl[i].rounds), MID);
        }
    }
    let msg = if f.asking { "WHICH TABLE IS THE HOTTEST?" } else if f.reveal { "THE HOTTEST TABLE IS MARKED IN GOLD" } else { "COUNT EVERY TABLE. EACH HAS ITS OWN COUNT." };
    c.text_centered(160, 140, msg, MID);
}

fn preroll(c: &mut PixelCanvas, p: &Preroll, label: &str) {
    if p.right.is_some() {
        let ok = p.right == Some(true);
        c.text_centered(160, 40, if ok { "YOU HAD IT" } else { "NOT QUITE" }, if ok { GOLD } else { RED });
        c.text_centered(160, 54, &format!("THE COUNT OF THE SHOE SO FAR WAS {:+}", p.rc), BRIGHT);
        c.text_centered(160, 70, "THE TABLE WILL USE THE TRUE COUNT FROM HERE.", MID);
    } else if p.asking {
        big_number(c, "THE SHOE HAS RUN. WHAT IS THE COUNT?", &format!("{:+}", p.entry), 80, BRIGHT);
    } else {
        c.text_centered(160, 20, label, MID);
        if let Some(k) = p.current() {
            art::card(c, 138, 44, &k, 2);
        }
        bar(c, 60, 30, 200, p.idx as f32 / p.cards.len().max(1) as f32, MID);
    }
}

fn felt(c: &mut PixelCanvas) {
    c.fill_rect(0, 14, 320, 160, FELT);
    c.rect(4, 16, 312, 156, DIM);
    c.fill_rect(0, 174, 320, 26, BLACK);
    c.hline(0, 319, 173, hexc(0x6a4a2a));
}

fn hand_cards(c: &mut PixelCanvas, x: i32, y: i32, cards: &[Card], hide_second: bool) {
    hand_cards_in(c, x, y, cards, hide_second, 224);
}

fn hand_cards_in(c: &mut PixelCanvas, x: i32, y: i32, cards: &[Card], hide_second: bool, room: i32) {
    let step = if cards.len() > 1 { ((room - CARD_W) / (cards.len() as i32 - 1)).clamp(13, 24) } else { 24 };
    for (i, k) in cards.iter().enumerate() {
        let cx = x + i as i32 * step;
        if hide_second && i == 1 {
            art::card_back(c, cx, y, 1);
        } else {
            art::card(c, cx, y, k, 1);
        }
    }
}

fn table(c: &mut PixelCanvas, g: &Game, t: &Table, title: &str) {
    status(c, title, &format!("ROUND {} OF {}", t.round.max(1), t.cfg.hands));
    if t.phase == TPhase::Preroll {
        if let Some(p) = &t.pre {
            preroll(c, p, "A SHOE IN PROGRESS. COUNT WHAT HAS GONE.");
        }
        return;
    }
    felt(c);
    // dealer
    c.text(10, 18, "DEALER", MID);
    if !t.dealer.is_empty() {
        hand_cards(c, 10, 28, &t.dealer, t.hole_hidden);
        if !t.hole_hidden {
            c.text(10, 62, &format!("{}", bj::total(&t.dealer).0), BRIGHT);
        }
    }
    // player hands
    let n = t.hands.len().max(1) as i32;
    let span = 220 / n;
    for (i, h) in t.hands.iter().enumerate() {
        let x = 10 + i as i32 * span;
        let active = t.phase == TPhase::Play && t.active == i;
        hand_cards_in(c, x, 84, &h.cards, false, span - 8);
        let (tot, soft) = bj::total(&h.cards);
        let label = if h.bust() { "BUST".to_string() } else { format!("{}{}", if soft { "S" } else { "" }, tot) };
        c.text(x, 118, &label, if active { BRIGHT } else if h.bust() { RED } else { MID });
        c.text(x + 34, 118, &format!("${}", h.bet), GOLD);
        if active {
            c.rect(x - 3, 81, (CARD_W + 6).max(((span - 8).min(14 * (h.cards.len() as i32 - 1) + CARD_W)) + 6), CARD_H + 6, BRIGHT);
        }
    }
    if t.hands.is_empty() {
        c.text(10, 90, &format!("BET ${}", t.bet), GOLD);
        art::chip_stack(c, 24, 124, (t.bet / t.cfg.unit.max(1)).min(10));
        c.text(60, 110, "UP AND DOWN MOVE THE BET.", MID);
        c.text(60, 119, "ENTER DEALS.", MID);
    }
    // right hud
    let r = Rect::new(236, 18, 80, 152);
    let mut inner = kit::panel(c, r, "TABLE", false);
    inner.y += 6;
    kit::kv(c, inner.x, inner.y, inner.w, "BANK", &format!("${}", t.bankroll), GOLD);
    kit::kv(c, inner.x, inner.y + 9, inner.w, "BET", &format!("${}", t.bet), BRIGHT);
    let dealt = t.shoe.dealt.len() as f32 / t.shoe.start_len.max(1) as f32;
    c.text(inner.x, inner.y + 22, "SHOE", MID);
    bar(c, inner.x, inner.y + 31, inner.w, dealt, MID);
    let cut = t.shoe.cut_at as f32 / t.shoe.start_len.max(1) as f32;
    c.vline(inner.x + 2 + ((inner.w - 4) as f32 * cut) as i32, inner.y + 29, inner.y + 40, RED);
    kit::kv(c, inner.x, inner.y + 43, inner.w, "DECKS", &format!("{:.1}", t.shoe.decks_left()), MID);
    if t.cfg.show_count || t.peeking {
        kit::kv(c, inner.x, inner.y + 55, inner.w, "RUN", &format!("{:+}", t.visible_rc()), BRIGHT);
        kit::kv(c, inner.x, inner.y + 64, inner.w, "TRUE", &format!("{:+}", t.tc_now()), GOLD);
    } else {
        c.text(inner.x, inner.y + 58, "COUNT HIDDEN", MID);
        if t.cfg.peek {
            c.text(inner.x, inner.y + 67, "HOLD TAB: PEEK", MID);
        }
    }
    if t.cfg.heat {
        c.text(inner.x, inner.y + 80, "HEAT", MID);
        let col = if t.heat >= 75.0 { RED } else if t.heat >= 50.0 { GOLD } else { MID };
        bar(c, inner.x, inner.y + 89, inner.w, t.heat / 100.0, col);
        c.text(inner.x, inner.y + 99, t.heat_label(), col);
    }
    if t.coach_on && t.phase == TPhase::Play {
        if let Some(a) = t.coach_play() {
            c.text(inner.x, inner.y + 114, "COACH", MID);
            c.text(inner.x, inner.y + 123, &format!("{} [{}]", a.name(), a.key()), GOLD);
        }
    }
    kit::kv(c, inner.x, inner.y + 135, inner.w, "RIGHT", &format!("{}/{}", t.good_decisions, t.decisions), MID);
    c.text(10, 134, "BLACKJACK PAYS 3 TO 2", DIM_TEXT);
    c.text(10, 143, "DEALER STANDS ON ALL 17S", DIM_TEXT);
    // messages and checks
    let mcol = match t.msg_good {
        Some(true) => GOLD,
        Some(false) => RED,
        None => BRIGHT,
    };
    c.text(10, 160, &t.msg, mcol);
    match t.phase {
        TPhase::Check => {
            kit::cover(c, Rect::new(70, 60, 160, 60));
            let inner = kit::panel(c, Rect::new(70, 60, 160, 60), "COUNT CHECK", true);
            match &t.check_note {
                None => {
                    c.text_centered(150, inner.y + 4, if t.check_stage == 1 { "RUNNING COUNT?" } else { "TRUE COUNT?" }, BRIGHT);
                    c.text_scaled(150 - PixelCanvas::text_width_scaled(&format!("{:+}", t.check_entry), 2) / 2, inner.y + 20, &format!("{:+}", t.check_entry), BRIGHT, 2);
                }
                Some((ok, s)) => {
                    c.text_centered(150, inner.y + 6, if *ok { "RIGHT" } else { "WRONG" }, if *ok { GOLD } else { RED });
                    c.text_centered(150, inner.y + 20, s, BRIGHT);
                }
            }
        }
        TPhase::Audit => {
            c.text_centered(120, 100, &format!("THE SHOE IS SPREAD: {} CARDS OUT", t.shoe.dealt.len()), MID);
            if let Some(k) = t.shoe.dealt.last() {
                art::card(c, 100, 120, k, 1);
            }
            if t.audit_asking {
                c.text_scaled(150, 128, &format!("{:+}", t.audit_entry), BRIGHT, 2);
            }
        }
        TPhase::Done => {
            c.text_centered(120, 100, if t.backed_off { "BACKED OFF" } else if t.busted_out { "BROKE" } else { "THAT IS THE LAST HAND" }, if t.backed_off || t.busted_out { RED } else { GOLD });
        }
        _ => {}
    }
    let _ = g;
}

fn bacc_table(c: &mut PixelCanvas, g: &Game, b: &Bacc, title: &str) {
    status(c, title, &format!("COUP {} OF {}", b.round.max(1), b.cfg.rounds));
    if b.phase == BPhase::Preroll {
        if let Some(p) = &b.pre {
            preroll(c, p, "A SHOE IN PROGRESS. COUNT THE DRAGON 7.");
        }
        return;
    }
    felt(c);
    if let Some(r) = &b.last {
        if matches!(b.phase, BPhase::Deal | BPhase::Result) {
            let shown = b.shown_cards();
            c.text(10, 18, "PLAYER", MID);
            c.text(130, 18, "BANKER", MID);
            let mut k = 0;
            for (side, cards, x) in [(0, &r.player, 10), (1, &r.banker, 130)] {
                let _ = side;
                for (i, card) in cards.iter().enumerate() {
                    if k < shown || b.phase == BPhase::Result {
                        art::card(c, x + i as i32 * 26, 28, card, 1);
                    }
                    k += 1;
                }
            }
            if b.phase == BPhase::Result {
                c.text(10, 62, &format!("{}", r.player_total()), BRIGHT);
                c.text(130, 62, &format!("{}", r.banker_total()), BRIGHT);
            }
        }
    }
    // the road
    c.text(10, 72, "THE ROAD (IT PREDICTS NOTHING)", DIM_TEXT);
    for (i, o) in b.road.iter().rev().take(24).collect::<Vec<_>>().iter().rev().enumerate() {
        let col = match o {
            Out::Player => hexc(0x6fa8ff),
            Out::Banker => RED,
            Out::Tie => hexc(0x6fbf6f),
        };
        c.fill_circle(14 + i as i32 * 9, 86, 3, col);
    }
    // bets
    let rows = [
        ("MAIN", b.main.name().to_string()),
        ("STAKE", format!("{} UNITS", b.main_units)),
        ("DRAGON 7", if b.d7_units > 0 { format!("{} UNITS", b.d7_units) } else { "NONE".into() }),
        ("PANDA 8", if b.p8_units > 0 { format!("{} UNITS", b.p8_units) } else { "NONE".into() }),
    ];
    for (i, (k, v)) in rows.iter().enumerate() {
        let r = Rect::new(10, 98 + i as i32 * 11, 140, 10);
        kit::row(c, r, b.phase == BPhase::Bet && b.cursor == i, k, v);
    }
    let r = Rect::new(236, 18, 80, 152);
    let mut inner = kit::panel(c, r, "SHOE", false);
    inner.y += 6;
    kit::kv(c, inner.x, inner.y, inner.w, "BANK", &format!("${}", b.bankroll), GOLD);
    let dealt = b.shoe.dealt.len() as f32 / b.shoe.start_len.max(1) as f32;
    bar(c, inner.x, inner.y + 12, inner.w, dealt, MID);
    kit::kv(c, inner.x, inner.y + 24, inner.w, "DECKS", &format!("{:.1}", b.shoe.decks_left()), MID);
    if b.cfg.show_count {
        kit::kv(c, inner.x, inner.y + 38, inner.w, "D7 RUN", &format!("{:+}", b.rc_d7()), BRIGHT);
        kit::kv(c, inner.x, inner.y + 47, inner.w, "D7 TRUE", &format!("{:+.1}", b.tc_d7()), if b.d7_hot() { GOLD } else { MID });
        kit::kv(c, inner.x, inner.y + 60, inner.w, "P8 RUN", &format!("{:+}", b.rc_p8()), BRIGHT);
        kit::kv(c, inner.x, inner.y + 69, inner.w, "P8 TRUE", &format!("{:+.1}", b.tc_p8()), if b.p8_hot() { GOLD } else { MID });
    } else {
        c.text(inner.x, inner.y + 40, "COUNT HIDDEN", MID);
    }
    if b.coach_on && b.phase == BPhase::Bet {
        c.text(inner.x, inner.y + 88, "COACH", MID);
        c.text(inner.x, inner.y + 97, if b.d7_hot() { "BET D7" } else { "NO D7" }, GOLD);
        c.text(inner.x, inner.y + 106, if b.p8_hot() { "BET P8" } else { "NO P8" }, GOLD);
    }
    kit::kv(c, inner.x, inner.y + 135, inner.w, "RIGHT", &format!("{}/{}", b.good, b.decisions), MID);
    c.text(10, 148, &b.msg, if b.last_net > 0 && b.phase == BPhase::Result { GOLD } else { BRIGHT });
    if b.phase == BPhase::Result {
        c.text(10, 158, &format!("NET ${}", b.last_net), if b.last_net >= 0 { GOLD } else { RED });
    }
    if b.phase == BPhase::Check {
        kit::cover(c, Rect::new(70, 60, 160, 60));
        let inner = kit::panel(c, Rect::new(70, 60, 160, 60), "SIDE COUNT", true);
        match &b.check_note {
            None => {
                c.text_centered(150, inner.y + 4, if b.check_stage == 1 { "DRAGON 7 COUNT?" } else { "PANDA 8 COUNT?" }, BRIGHT);
                c.text_scaled(150 - PixelCanvas::text_width_scaled(&format!("{:+}", b.check_entry), 2) / 2, inner.y + 20, &format!("{:+}", b.check_entry), BRIGHT, 2);
            }
            Some((ok, s)) => {
                c.text_centered(150, inner.y + 6, if *ok { "RIGHT" } else { "WRONG" }, if *ok { GOLD } else { RED });
                c.text_centered(150, inner.y + 20, s, BRIGHT);
            }
        }
    }
    let _ = g;
}

const DIM_TEXT: Color = hex_const(0x4f8a63);

const fn hex_const(v: u32) -> Color {
    dust_engine::pixel::hex(v)
}
