//! Everything drawn on the pixel canvas over the 3D view: HUD, dialogue,
//! the register, the notebook, menus and report cards.

use dust_engine::dialogue::View as DView;
use dust_engine::glam::{Mat4, Vec3};
use dust_engine::pixel::{hex, Color, PixelCanvas};

use crate::content::*;
use crate::palette::*;
use crate::sim::{GState, Sim};
use crate::world::*;

pub const INK: Color = PAPER;
pub const DIM: Color = hex(0x9a8a70);
pub const PANEL: Color = hex(0x120808);

pub struct Prompts {
    pub pad: bool,
}

impl Prompts {
    pub fn act(&self) -> &'static str {
        if self.pad { "A" } else { "E" }
    }
    pub fn back(&self) -> &'static str {
        if self.pad { "B" } else { "Esc" }
    }
}

pub fn wrap(text: &str, max_chars: usize) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for w in para.split_whitespace() {
            if !line.is_empty() && line.chars().count() + 1 + w.chars().count() > max_chars {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(w);
        }
        out.push(line);
    }
    out
}

pub fn panel(c: &mut PixelCanvas, x: i32, y: i32, w: i32, h: i32) {
    c.fill_rect(x, y, w, h, PANEL);
    c.rect(x, y, w, h, EMBER4);
    c.rect(x + 2, y + 2, w - 4, h - 4, EMBER2);
}

pub fn dim_all(c: &mut PixelCanvas, step: i32) {
    for y in 0..c.height() {
        for x in 0..c.width() {
            if (x + y) % step == 0 {
                c.set(x, y, BLACK);
            }
        }
    }
}

fn shadow_text(c: &mut PixelCanvas, x: i32, y: i32, t: &str, col: Color) {
    c.text(x + 1, y + 1, t, BLACK);
    c.text(x, y, t, col);
}

pub fn project(eye: Vec3, yaw: f32, pitch: f32, p: Vec3) -> Option<(i32, i32)> {
    let f = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos());
    let view = Mat4::look_at_rh(eye, eye + f, Vec3::Y);
    let proj = Mat4::perspective_rh_gl(74f32.to_radians(), W as f32 / H as f32, 0.06, 400.0);
    let q = proj * view * p.extend(1.0);
    if q.w <= 0.05 {
        return None;
    }
    let (x, y) = (q.x / q.w, q.y / q.w);
    if x.abs() > 1.0 || y.abs() > 1.0 {
        return None;
    }
    Some((((x * 0.5 + 0.5) * W as f32) as i32, ((0.5 - y * 0.5) * H as f32) as i32))
}

pub fn draw_hud(c: &mut PixelCanvas, sim: &Sim, pr: &Prompts) {
    // Crosshair.
    let (cx, cy) = (W / 2, H / 2);
    let on = sim.target.is_some();
    c.set(cx, cy, if on { AMBER } else { EMBER4 });
    if on {
        c.set(cx - 2, cy, AMBER);
        c.set(cx + 2, cy, AMBER);
    }
    // Clock, day, room temperature.
    let day = sim.day_def();
    shadow_text(c, 4, 4, &format!("DAY {}  {}", sim.day, sim.hour_text()), CREAM);
    if sim.clock_frozen {
        shadow_text(c, 4, 13, "THE CLOCKS HAVE STOPPED", ICE1);
    }
    let _ = day;
    let t = sim.room(sim.player_room()).temp;
    let col = if t < 4.0 { ICE1 } else if t < 12.0 { CREAM } else { AMBER };
    c.text_right(W - 4, 4, &format!("{:.0} C", t), col);
    c.text_right(W - 4, 13, &format!("OUT {:.0} C", sim.outside_temp()), ICE0);
    // Lamp gauge.
    let lamp_col = if sim.lamp < 3.0 { hex(0xff6050) } else { AMBER };
    shadow_text(c, 4, H - 22, &format!("LAMP {:.0}H", sim.lamp.ceil()), lamp_col);
    shadow_text(c, 4, H - 13, &format!("LOGS {}  OIL {}  FOOD {}", sim.stock.wood, sim.stock.oil, sim.stock.food), DIM);
    if sim.lamp_dark > 0.2 {
        shadow_text(c, W / 2 - 60, 22, "THE LAMP IS OUT. RELIGHT IT.", hex(0xff6050));
    }
    if let Some(h) = sim.player.hand {
        let n = if h.n > 1 { format!(" x{}", h.n) } else { String::new() };
        c.text_right(W - 4, H - 13, &format!("{}{}", h.item.name(), n), CREAM);
        c.text_right(W - 4, H - 22, &format!("[{}] put back", if pr.pad { "X" } else { "Q" }), DIM);
    }
    // Prompt.
    if let Some(p) = sim.target_prompt() {
        let key = if p.hold { format!("hold {}", pr.act()) } else { pr.act().to_string() };
        let t = format!("[{}] {}", key, p.text);
        let w = PixelCanvas::text_width(&t);
        let col = if p.ok { INK } else { DIM };
        shadow_text(c, (W - w) / 2, H / 2 + 16, &t, col);
        if p.hold && sim.hold_t > 0.0 {
            let k = (sim.hold_t / 1.4).min(1.0);
            c.rect(W / 2 - 20, H / 2 + 28, 40, 4, EMBER4);
            c.fill_rect(W / 2 - 19, H / 2 + 29, (38.0 * k) as i32, 2, AMBER);
        }
    }
    // Toast.
    if let Some(t) = &sim.toast {
        for (i, line) in wrap(&t.text, 46).iter().enumerate() {
            let w = PixelCanvas::text_width(line);
            shadow_text(c, (W - w) / 2, 26 + i as i32 * 9, line, CREAM);
        }
    }
    // Barks near the bottom.
    let mut y = H - 52;
    for b in sim.barks.iter().rev().take(2) {
        let t = format!("{}: {}", b.who.name().split_whitespace().next().unwrap_or(""), b.text);
        for line in wrap(&t, 48).iter().rev() {
            let w = PixelCanvas::text_width(line);
            shadow_text(c, (W - w) / 2, y, line, AMBER);
            y -= 9;
        }
    }
    // Day-one guide.
    if let Some((hint, at)) = sim.guide_hint() {
        panel(c, W / 2 - 134, 38, 268, 16);
        c.text_centered(W / 2, 43, hint, CREAM);
        if let Some(p) = at {
            if let Some((x, y)) = project(sim.eye(), sim.player.yaw, sim.player.pitch, p + Vec3::new(0.0, 0.3, 0.0)) {
                let bob = ((sim.time * 4.0).sin() * 2.0) as i32;
                c.polygon(&[(x, y + bob - 6), (x - 4, y + bob - 12), (x + 4, y + bob - 12)], AMBER);
            }
        }
    }
}

pub fn draw_dialogue(c: &mut PixelCanvas, v: &DView, pr: &Prompts) {
    let h = if v.choices.is_empty() { 52 } else { 52 + 10 * v.choices.len() as i32 };
    let y = H - h - 6;
    panel(c, 10, y, W - 20, h);
    if !v.speaker.is_empty() {
        c.text(18, y + 6, &v.speaker.to_uppercase(), AMBER);
    }
    let shown: String = v.text.chars().take(v.visible).collect();
    for (i, line) in wrap(&shown, 48).iter().enumerate().take(4) {
        c.text(18, y + 17 + i as i32 * 9, line, INK);
    }
    if v.choices.is_empty() {
        if v.line_done && ((v.age * 2.0) as i32) % 2 == 0 {
            c.text_right(W - 18, y + h - 12, &format!("[{}]", pr.act()), AMBER);
        }
    } else {
        for (i, ch) in v.choices.iter().enumerate() {
            let sel = i == v.cursor;
            let line = format!("{} {}", if sel { ">" } else { " " }, ch);
            c.text(18, y + 46 + i as i32 * 10, &line, if sel { AMBER } else { DIM });
        }
    }
}

pub fn draw_register(c: &mut PixelCanvas, sim: &Sim, g: GuestId, cursor: usize, pr: &Prompts) {
    dim_all(c, 2);
    panel(c, 40, 20, W - 80, H - 40);
    c.text_centered(W / 2, 28, "THE REGISTER", AMBER);
    let def = g.def();
    c.text(52, 42, &format!("Guest: {}", def.name), INK);
    c.text(52, 51, def.tagline, DIM);
    c.text(52, 63, "Which room?", CREAM);
    let free = sim.free_rooms();
    for (i, r) in RoomId::GUEST_ROOMS.iter().enumerate() {
        let y = 76 + i as i32 * 14;
        let tenant = sim.room(*r).tenant;
        let t = sim.room(*r).temp;
        let free_r = tenant.is_none();
        let sel = free.get(cursor).map_or(false, |x| x == r);
        let mark = if sel { ">" } else { " " };
        let who = tenant.map_or("empty".to_string(), |g| g.name().to_string());
        let bed = if sim.room(*r).bed_made { "bed made" } else { "bare bed" };
        let line = format!("{} {}  {:>3.0}C  {}  {}", mark, r.name(), t, bed, who);
        c.text(52, y, &line, if !free_r { EMBER3 } else if sel { AMBER } else { CREAM });
    }
    c.text(52, H - 38, &format!("Choose with up/down, [{}] to sign. Warm rooms keep guests well.", pr.act()), DIM);
}

pub fn face(c: &mut PixelCanvas, x: i32, y: i32, g: GuestId) {
    let l = &g.def().look;
    let col = |v: [f32; 3]| hex(((v[0] * 255.0) as u32) << 16 | ((v[1] * 255.0) as u32) << 8 | (v[2] * 255.0) as u32);
    c.fill_rect(x, y, 22, 26, EMBER1);
    c.rect(x, y, 22, 26, EMBER4);
    c.fill_rect(x + 5, y + 6, 12, 13, col(l.skin));
    c.fill_rect(x + 3, y + 19, 16, 7, col(l.coat));
    c.fill_rect(x + 4, y + 3, 14, 4, col(l.hair));
    if l.long_hair {
        c.fill_rect(x + 3, y + 5, 3, 14, col(l.hair));
        c.fill_rect(x + 16, y + 5, 3, 14, col(l.hair));
    }
    if l.hat != crate::figures::Hat::None {
        c.fill_rect(x + 3, y + 2, 16, 4, col(l.hat_col));
    }
    c.set(x + 8, y + 11, BLACK);
    c.set(x + 13, y + 11, BLACK);
    c.hline(x + 9, x + 12, y + 16, EMBER3);
}

pub fn draw_notebook(c: &mut PixelCanvas, sim: &Sim, page: usize, pr: &Prompts) {
    dim_all(c, 2);
    panel(c, 14, 8, W - 28, H - 16);
    let known: Vec<GuestId> = GuestId::ALL.into_iter().filter(|g| sim.guest(*g).greeted || sim.guest(*g).outcome.is_some()).collect();
    c.text_centered(W / 2, 14, "THE KEEPER'S BOOK", AMBER);
    if known.is_empty() {
        c.text_centered(W / 2, 60, "No one has signed the register yet.", DIM);
        c.text_centered(W / 2, 74, "Hettie's rule: keep the lamp lit.", CREAM);
    } else {
        let g = known[page % known.len()];
        let gs = sim.guest(g);
        face(c, 24, 28, g);
        c.text(52, 30, g.name(), INK);
        c.text(52, 40, &format!("{}, {}", g.def().tagline, g.def().era.year()), DIM);
        let state = match gs.state {
            GState::Staying => format!("Room: {}", gs.room.map_or("?", |r| r.name())),
            GState::Gone => if gs.outcome == Some(true) { "Left at dawn, well.".into() } else { "Gone. Not well.".into() },
            _ => "At the door.".to_string(),
        };
        c.text(52, 50, &state, CREAM);
        let bar = |c: &mut PixelCanvas, y: i32, name: &str, v: f32, col: Color| {
            c.text(24, y, name, DIM);
            c.rect(64, y, 52, 7, EMBER3);
            c.fill_rect(65, y + 1, (50.0 * v.clamp(0.0, 1.0)) as i32, 5, col);
        };
        bar(c, 66, "WARM", gs.warm, AMBER);
        bar(c, 76, "FED", gs.full, GLOW);
        bar(c, 86, "REST", gs.rest, ICE1);
        bar(c, 96, "SPIRIT", gs.spirit, hex(0xd03e8a));
        c.text(130, 66, "WHAT THEY ASKED", CREAM);
        for (i, a) in g.def().asks.iter().enumerate() {
            let shown = a.reveal.is_empty() || sim.flag(a.reveal);
            let done = sim.ask_done(g, i);
            let y = 76 + i as i32 * 20;
            if !shown {
                c.text(130, y, "[ ] ...", EMBER3);
                continue;
            }
            let col = if done { hex(0x8dffb0) } else { INK };
            for (k, line) in wrap(a.text, 30).iter().enumerate().take(2) {
                c.text(130 + if k == 0 { 0 } else { 14 }, y + k as i32 * 8, &format!("{}{}", if k == 0 { if done { "[x] " } else { "[ ] " } } else { "" }, line), col);
            }
        }
        c.text_centered(W / 2, H - 22, &format!("{}/{}   left/right: page", page % known.len() + 1, known.len()), DIM);
    }
    c.text_centered(W / 2, H - 14, &format!("[{}] close", pr.back()), DIM);
}

pub fn draw_dayend(c: &mut PixelCanvas, sim: &Sim, pr: &Prompts) {
    c.fill_rect(0, 0, W, H, BLACK);
    panel(c, 20, 10, W - 40, H - 20);
    c.text_centered(W / 2, 18, &format!("DAWN: END OF DAY {}", sim.day), AMBER);
    c.text_centered(W / 2, 28, sim.day_def().date, DIM);
    let mut y = 44;
    if sim.reports.is_empty() {
        c.text_centered(W / 2, y, "No guests tonight. The house is quiet.", INK);
        y += 12;
    }
    for r in &sim.reports {
        face(c, 30, y - 2, r.who);
        c.text(58, y, r.who.name(), INK);
        let mood = format!("mood {:.0}%", r.mood * 100.0);
        let line = match r.saved {
            Some(true) => format!("{}  Left at dawn, well.", mood),
            Some(false) => format!("{}  Left. Something was not right.", mood),
            None => format!("{}  Stays another night.", mood),
        };
        c.text(58, y + 9, &line, if r.saved == Some(false) { hex(0xff6050) } else { CREAM });
        y += 30;
        if y > H - 46 {
            break;
        }
    }
    c.text_centered(W / 2, H - 34, &sim.outcome_note, DIM);
    c.text_centered(W / 2, H - 22, &format!("[{}] begin the next day", pr.act()), AMBER);
}

pub fn draw_ending(c: &mut PixelCanvas, title: &str, lines: &[String], shown: usize, pr: &Prompts, t: f32) {
    c.fill_rect(0, 0, W, H, BLACK);
    let k = (t / 1.5).min(1.0);
    if k > 0.1 {
        c.text_centered(W / 2, 20, title, AMBER);
    }
    let mut y = 44;
    for (i, l) in lines.iter().enumerate().take(shown) {
        for w in wrap(l, 50) {
            c.text_centered(W / 2, y, &w, if i + 1 == shown { INK } else { DIM });
            y += 9;
        }
        y += 5;
    }
    if shown >= lines.len() {
        c.text_centered(W / 2, H - 14, &format!("[{}] return to the title", pr.act()), AMBER);
    } else if ((t * 2.0) as i32) % 2 == 0 {
        c.text_centered(W / 2, H - 14, &format!("[{}]", pr.act()), DIM);
    }
}

/// A list menu: returns nothing, only draws.
pub fn draw_menu(c: &mut PixelCanvas, y0: i32, items: &[String], cursor: usize) {
    for (i, it) in items.iter().enumerate() {
        let sel = i == cursor;
        let t = format!("{} {}", if sel { ">" } else { " " }, it);
        c.text_centered(W / 2, y0 + i as i32 * 12, &t, if sel { AMBER } else { DIM });
    }
}

pub fn draw_title(c: &mut PixelCanvas, t: f32, items: &[String], cursor: usize, note: &str) {
    c.fill_rect(0, 0, W, H, BLACK);
    // The lamp in the window.
    let flick = 0.8 + 0.2 * (t * 7.0).sin() * (t * 3.1).cos();
    let r = (14.0 * flick) as i32;
    c.fill_circle(W / 2, 56, r + 8, EMBER1);
    c.fill_circle(W / 2, 56, r + 4, EMBER2);
    c.fill_circle(W / 2, 56, r, EMBER4);
    c.fill_circle(W / 2, 56, r / 2, CREAM);
    c.rect(W / 2 - 24, 36, 48, 40, EMBER3);
    c.text_scaled(W / 2 - PixelCanvas::text_width_scaled("HALFWAY", 3) / 2, 88, "HALFWAY", AMBER, 3);
    c.text_centered(W / 2, 114, "Keep the lamp lit.", DIM);
    draw_menu(c, 128, items, cursor);
    if !note.is_empty() {
        c.text_centered(W / 2, H - 10, note, DIM);
    }
}

pub fn draw_slots(c: &mut PixelCanvas, slots: &[String], cursor: usize, new_game: bool, pr: &Prompts) {
    c.fill_rect(0, 0, W, H, BLACK);
    c.text_centered(W / 2, 24, if new_game { "NEW GAME: CHOOSE A SLOT" } else { "CONTINUE: CHOOSE A SLOT" }, AMBER);
    for (i, s) in slots.iter().enumerate() {
        let y = 52 + i as i32 * 26;
        panel(c, 60, y, W - 120, 20);
        let sel = i == cursor;
        c.text(70, y + 6, &format!("{} {}", if sel { ">" } else { " " }, s), if sel { AMBER } else { DIM });
    }
    c.text_centered(W / 2, H - 26, &format!("[{}] choose   [{}] back", pr.act(), pr.back()), DIM);
    if new_game {
        c.text_centered(W / 2, H - 16, "A used slot is overwritten.", EMBER4);
    }
}

pub fn draw_controls(c: &mut PixelCanvas, pr: &Prompts) {
    c.fill_rect(0, 0, W, H, BLACK);
    panel(c, 20, 12, W - 40, H - 24);
    c.text_centered(W / 2, 20, "CONTROLS", AMBER);
    let rows: &[(&str, &str)] = if pr.pad {
        &[("Left stick", "walk"), ("Right stick", "look"), ("A", "use / talk / confirm"), ("A (hold)", "chop, wind the clock"), ("X", "put an item back"), ("Y", "keeper's book"), ("Left stick click", "run"), ("Start", "pause"), ("LB", "skip the guide")]
    } else {
        &[("W A S D", "walk"), ("Mouse", "look"), ("E / click", "use / talk / confirm"), ("E (hold)", "chop, wind the clock"), ("Q", "put an item back"), ("N / Tab", "keeper's book"), ("Shift", "run"), ("Esc", "pause"), ("G", "skip the guide")]
    };
    for (i, (k, v)) in rows.iter().enumerate() {
        let y = 36 + i as i32 * 11;
        c.text(40, y, k, AMBER);
        c.text(130, y, v, INK);
    }
    c.text_centered(W / 2, H - 34, "Warm the house. Feed everyone. Keep Hettie's lamp lit.", CREAM);
    c.text_centered(W / 2, H - 22, &format!("[{}] back", pr.back()), DIM);
}
