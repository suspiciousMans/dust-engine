//! Everything drawn on top of the snapped 3D picture: HUD, viewfinder, dialogue, menus,
//! the field guide and the darkroom. 320x180, the 6x8 pixel font, the 21-colour palette.

use dust_engine::dialogue::{Stage, View as DView};
use dust_engine::pixel::{BlendMode, Color, PixelCanvas};

use crate::palette::*;
use crate::sim::photo::Plate;
use crate::sim::{env, Sim};
use crate::species::{FlashRule, Kind, Zone, DAY_GOAL, DAY_TITLES};

pub const W: i32 = 320;
pub const H: i32 = 180;
pub const TW: i32 = 64;
pub const TH: i32 = 36;

/// A small printed plate, kept as palette pixels.
#[derive(Clone)]
pub struct Thumb {
    pub px: Vec<Color>,
}

impl Thumb {
    /// Samples the scene part of the canvas (before the HUD goes on).
    pub fn capture(c: &PixelCanvas) -> Self {
        let mut px = Vec::with_capacity((TW * TH) as usize);
        for y in 0..TH {
            for x in 0..TW {
                px.push(c.get(x * W / TW + 2, y * H / TH + 2).unwrap_or(INK));
            }
        }
        Thumb { px }
    }

    pub fn to_png(&self) -> Vec<u8> {
        let mut buf = Vec::new();
        let mut raw = Vec::with_capacity(self.px.len() * 3);
        for p in &self.px {
            raw.extend_from_slice(&p[..3]);
        }
        if let Some(img) = image::RgbImage::from_raw(TW as u32, TH as u32, raw) {
            let _ = img.write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png);
        }
        buf
    }

    pub fn from_png(bytes: &[u8]) -> Option<Self> {
        let img = image::load_from_memory(bytes).ok()?.to_rgb8();
        if img.width() != TW as u32 || img.height() != TH as u32 {
            return None;
        }
        let px = img.pixels().map(|p| nearest(p.0)).collect();
        Some(Thumb { px })
    }
}

fn nearest(rgb: [u8; 3]) -> Color {
    let mut best = (i32::MAX, INK);
    for p in PAL {
        let d: i32 = (0..3).map(|i| (p[i] as i32 - rgb[i] as i32).pow(2)).sum();
        if d < best.0 {
            best = (d, p);
        }
    }
    best.1
}

pub fn wrap(text: &str, max: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut cur = String::new();
        for w in para.split_whitespace() {
            if !cur.is_empty() && cur.chars().count() + 1 + w.chars().count() > max {
                lines.push(std::mem::take(&mut cur));
            }
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(w);
        }
        lines.push(cur);
    }
    lines
}

pub fn panel(c: &mut PixelCanvas, x: i32, y: i32, w: i32, h: i32) {
    c.blend = BlendMode::Alpha;
    c.fill_rect(x, y, w, h, alpha(INK, 0.82));
    c.blend = BlendMode::Replace;
    c.rect(x, y, w, h, MOSS);
}

pub fn dim(c: &mut PixelCanvas, a: f32) {
    c.blend = BlendMode::Alpha;
    c.fill_rect(0, 0, W, H, alpha(INK, a));
    c.blend = BlendMode::Replace;
}

pub fn star(c: &mut PixelCanvas, x: i32, y: i32, on: bool) {
    let col = if on { FLASH } else { SLATE };
    c.hline(x - 2, x + 2, y, col);
    c.vline(x, y - 2, y + 2, col);
    if on {
        c.set(x - 1, y - 1, col);
        c.set(x + 1, y - 1, col);
        c.set(x - 1, y + 1, col);
        c.set(x + 1, y + 1, col);
    }
}

pub fn stars(c: &mut PixelCanvas, x: i32, y: i32, n: u8) {
    for i in 0..3 {
        star(c, x + i * 7, y, (i as u8) < n);
    }
}

pub fn draw_thumb(c: &mut PixelCanvas, t: Option<&Thumb>, x: i32, y: i32, w: i32, h: i32) {
    match t {
        Some(t) => {
            for dy in 0..h {
                for dx in 0..w {
                    let sx = dx * TW / w;
                    let sy = dy * TH / h;
                    c.set(x + dx, y + dy, t.px[(sy * TW + sx) as usize]);
                }
            }
        }
        None => c.fill_rect(x, y, w, h, DEEP),
    }
    c.rect(x - 1, y - 1, w + 2, h + 2, BONE);
}

pub fn clock_text(hour: f32) -> String {
    let h = hour.floor() as i32 % 24;
    let m = ((hour - hour.floor()) * 60.0) as i32;
    format!("{h:02}:{m:02}")
}

fn speaker_color(s: &str) -> Color {
    match s {
        "Tamsin" => PALE,
        "Orrin" => AMBER,
        "Jonah" => GLOW,
        "Ilse" => LILAC,
        "Dov" => RUST,
        _ => MIST,
    }
}

// ------------------------------------------------------------------------ play HUD

fn compass(c: &mut PixelCanvas, yaw: f32) {
    let cx = W / 2;
    c.blend = BlendMode::Alpha;
    c.fill_rect(cx - 62, 2, 124, 11, alpha(INK, 0.55));
    c.blend = BlendMode::Replace;
    let deg = yaw.to_degrees().rem_euclid(360.0);
    for d in (0..360).step_by(15) {
        let mut off = d as f32 - deg;
        if off > 180.0 {
            off -= 360.0;
        }
        if off < -180.0 {
            off += 360.0;
        }
        let x = cx + (off * 1.4) as i32;
        if (x - cx).abs() > 58 {
            continue;
        }
        let name = match d {
            0 => Some("N"),
            90 => Some("E"),
            180 => Some("S"),
            270 => Some("W"),
            _ => None,
        };
        match name {
            Some(n) => {
                c.text(x - 2, 4, n, if d == 0 { RED } else { BONE });
            }
            None => c.vline(x, 7, 10, MIST),
        }
    }
    c.set(cx, 12, FLASH);
}

pub fn draw_hud(c: &mut PixelCanvas, sim: &Sim, hint_on: bool) {
    let raised = sim.cam.raise_t > 0.5;
    if !raised {
        compass(c, sim.player.yaw);
        c.set(W / 2, H / 2, BONE);
        c.set(W / 2 - 1, H / 2, INK);
        c.set(W / 2 + 1, H / 2, INK);
        // Day and clock.
        c.text(5, 4, &format!("DAY {}  {}", sim.day, clock_text(sim.hour)), PALE);
        if let Some(z) = sim.zone {
            c.text(5, 13, &z.name().to_uppercase(), MIST);
        }
        // Film.
        c.text(5, H - 12, &format!("FILM {:<2} BULB {}", sim.cam.film, sim.cam.bulbs), if sim.cam.film < 4 { RED } else { PALE });
        if !sim.roll.is_empty() {
            c.text(W - 5 - 54, H - 12, &format!("ROLL {:>2}", sim.roll.len()), AMBER);
        }
        if sim.player.stamina < 0.98 {
            let w = (sim.player.stamina * 30.0) as i32;
            c.fill_rect(5, H - 18, w, 2, MIST);
        }
        if sim.cam.lantern {
            c.text(W - 5 - 36, 4, "LAMP", AMBER);
        }
        if sim.cam.flash_on {
            c.text(W - 5 - 36, 13, "FLASH", FLASH);
        }
        if let Some((_, text)) = &sim.prompt {
            let line = pk(&format!("[E] {text}"));
            let w = PixelCanvas::text_width(&line) + 8;
            panel(c, (W - w) / 2, 128, w, 13);
            c.text_centered(W / 2, 131, &line, BONE);
        }
        if hint_on {
            if let Some(h) = sim.hint() {
                let lines = wrap(&pk(&h), 48);
                let hh = lines.len() as i32 * 9 + 5;
                let y = if sim.prompt.is_some() { 144 } else { 140 };
                panel(c, 8, y, W - 16, hh);
                for (i, l) in lines.iter().enumerate() {
                    c.text(12, y + 3 + i as i32 * 9, l, SAGE);
                }
            }
        }
    } else {
        draw_viewfinder(c, sim);
    }
    if let Some((t, left)) = &sim.toast {
        let lines = wrap(&pk(t), 50);
        let hh = lines.len() as i32 * 9 + 4;
        let y = 20;
        if *left > 0.0 {
            panel(c, 8, y, W - 16, hh);
            for (i, l) in lines.iter().enumerate() {
                c.text_centered(W / 2, y + 3 + i as i32 * 9, l, CREAM);
            }
        }
    }
}

pub fn draw_last_plate(c: &mut PixelCanvas, p: &Plate, t: Option<&Thumb>) {
    let (x, y, w, h) = (W - 98, 16, 92, 84);
    panel(c, x, y, w, h);
    draw_thumb(c, t, x + 14, y + 6, 64, 36);
    stars(c, x + 36, y + 49, p.stars());
    c.text_centered(x + w / 2, y + 56, &p.kind.map(|k| k.name().to_uppercase()).unwrap_or_default(), BONE);
    let note = p.notes.first().cloned().unwrap_or_default();
    for (i, l) in wrap(&note, 14).iter().take(2).enumerate() {
        c.text(x + 3, y + 66 + i as i32 * 8, l, MIST);
    }
}

pub fn draw_viewfinder(c: &mut PixelCanvas, sim: &Sim) {
    let (x0, y0, x1, y1) = (36, 18, W - 37, H - 22);
    // Everything outside the frame goes dark.
    c.blend = BlendMode::Alpha;
    let d = alpha(INK, 0.62);
    c.fill_rect(0, 0, W, y0, d);
    c.fill_rect(0, y1, W, H - y1, d);
    c.fill_rect(0, y0, x0, y1 - y0, d);
    c.fill_rect(x1, y0, W - x1, y1 - y0, d);
    c.blend = BlendMode::Replace;
    let k = 10;
    for (x, y, sx, sy) in [(x0, y0, 1, 1), (x1, y0, -1, 1), (x0, y1, 1, -1), (x1, y1, -1, -1)] {
        c.hline(x.min(x + sx * k), x.max(x + sx * k), y, BONE);
        c.vline(x, y.min(y + sy * k), y.max(y + sy * k), BONE);
    }
    // Focus box.
    let lock = sim.cam.focus_lock;
    let col = if lock >= 1.0 { GLOW } else if lock > 0.0 { AMBER } else { MIST };
    let (cx, cy) = (W / 2, (y0 + y1) / 2);
    let r = 14 - (lock * 5.0) as i32;
    for (sx, sy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        c.hline(cx + sx * r, cx + sx * (r - 4), cy + sy * r, col);
        c.vline(cx + sx * r, cy + sy * r, cy + sy * (r - 4), col);
    }
    c.set(cx, cy, col);
    if lock >= 1.0 {
        c.text_centered(cx, cy + r + 3, "LOCK", GLOW);
    }
    // Steady meter: the exposure.
    let need = sim.cam.focus.and_then(|i| sim.creatures.get(i)).map(|cr| cr.kind.info().exposure).unwrap_or(1.0).max(0.2);
    let st = (sim.cam.steady_t / need).clamp(0.0, 1.0);
    c.text(x0 + 3, y1 - 20, "STEADY", MIST);
    c.rect(x0 + 3, y1 - 11, 42, 5, MIST);
    c.fill_rect(x0 + 4, y1 - 10, (st * 40.0) as i32, 3, if st >= 1.0 { GLOW } else { AMBER });
    // Breath.
    let bc = if sim.cam.gasp > 0.0 { RED } else if sim.cam.holding { GLOW } else { PALE };
    c.text(x1 - 45, y1 - 20, "BREATH", bc);
    c.rect(x1 - 45, y1 - 11, 42, 5, bc);
    c.fill_rect(x1 - 44, y1 - 10, (sim.cam.breath * 40.0) as i32, 3, bc);
    // Readouts.
    c.text(x0 + 3, y0 + 3, &format!("X{:.1}", sim.cam.zoom_eff()), BONE);
    c.text_right(x1 - 3, y0 + 3, &format!("{}  {}", clock_text(sim.hour), sim.cam.flash_on.then_some("FLASH").unwrap_or("")), PALE);
    let fc = if sim.cam.film == 0 { RED } else { BONE };
    c.text_centered(W / 2, y1 + 4, &format!("FILM {}   BULBS {}", sim.cam.film, sim.cam.bulbs), fc);
    if sim.cam.cooldown > 0.0 {
        c.text_centered(W / 2, y0 + 14, "...", MIST);
    }
}

pub fn draw_white(c: &mut PixelCanvas, white: f32) {
    if white <= 0.02 {
        return;
    }
    c.blend = BlendMode::Alpha;
    c.fill_rect(0, 0, W, H, alpha(CREAM, white.min(1.0)));
    c.blend = BlendMode::Replace;
}

// ------------------------------------------------------------------------ dialogue

pub fn draw_dialogue(c: &mut PixelCanvas, v: &DView, stage: Stage, t: f32) {
    let lines = wrap(&v.text, 48);
    let choosing = stage == Stage::Choose && !v.choices.is_empty();
    let text_h = lines.len() as i32 * 9;
    let h = 15 + text_h + if choosing { 4 + v.choices.len() as i32 * 10 } else { 4 };
    let y = H - 5 - h;
    panel(c, 6, y, W - 12, h);
    let col = speaker_color(&v.speaker);
    if !v.speaker.is_empty() {
        c.text(12, y + 4, &v.speaker.to_uppercase(), col);
    }
    let mut left = v.visible;
    for (i, l) in lines.iter().enumerate() {
        let n = l.chars().count();
        let shown: String = l.chars().take(left.min(n)).collect();
        left = left.saturating_sub(n + 1);
        let tcol = if v.speaker.is_empty() { MIST } else { BONE };
        c.text(12, y + 14 + i as i32 * 9, &shown, tcol);
    }
    if choosing {
        let top = y + 14 + text_h + 3;
        for (i, ch) in v.choices.iter().enumerate() {
            let sel = i == v.cursor;
            let yy = top + i as i32 * 10;
            if sel {
                c.text(12, yy, ">", FLASH);
            }
            let txt: String = ch.chars().take(46).collect();
            c.text(20, yy, &txt, if sel { FLASH } else { SAGE });
        }
    } else if v.line_done && (t * 2.5) as i32 % 2 == 0 {
        c.text(W - 18, H - 14, "v", AMBER);
    }
}

// ------------------------------------------------------------------------ cards and menus

pub fn draw_card(c: &mut PixelCanvas, day: u32, attempt: u32, t: f32) {
    let a = if t < 0.6 { 1.0 } else { (1.0 - (t - 2.6) / 0.8).clamp(0.0, 1.0) };
    dim(c, 0.35 + 0.65 * a);
    let a2 = ((t * 1.5).min(1.0) * a).clamp(0.0, 1.0);
    if a2 < 0.05 {
        return;
    }
    c.blend = BlendMode::Alpha;
    let title = DAY_TITLES[(day.clamp(1, 7) - 1) as usize];
    c.text_scaled((W - PixelCanvas::text_width_scaled(&format!("DAY {day}"), 2)) / 2, 62, &format!("DAY {day}"), alpha(MIST, a2), 2);
    c.text_scaled((W - PixelCanvas::text_width_scaled(title, 3)) / 2, 82, title, alpha(BONE, a2), 3);
    if attempt > 0 {
        c.text_centered(W / 2, 112, "The fog gives you another go.", alpha(AMBER, a2));
    }
    c.blend = BlendMode::Replace;
}

pub fn draw_sleep(c: &mut PixelCanvas, t: f32) {
    let a = if t < 1.4 { (t / 1.4).min(1.0) } else if t < 2.0 { 1.0 } else { (1.0 - (t - 2.0) / 1.4).clamp(0.0, 1.0) };
    dim(c, a);
    if a > 0.9 {
        c.text_centered(W / 2, 86, "z z z", MOSS);
    }
}

pub fn draw_menu(c: &mut PixelCanvas, title: &str, items: &[String], sel: usize, y: i32) {
    let w = items.iter().map(|s| s.chars().count() as i32 * 6).max().unwrap_or(60).max(title.chars().count() as i32 * 6) + 30;
    let h = items.len() as i32 * 12 + 22;
    panel(c, (W - w) / 2, y, w, h);
    c.text_centered(W / 2, y + 5, title, MIST);
    for (i, it) in items.iter().enumerate() {
        let yy = y + 19 + i as i32 * 12;
        let on = i == sel;
        if on {
            c.fill_rect((W - w) / 2 + 3, yy - 2, w - 6, 11, DEEP);
            c.text((W - w) / 2 + 6, yy, ">", FLASH);
        }
        c.text_centered(W / 2, yy, it, if on { FLASH } else { PALE });
    }
}

pub fn draw_title(c: &mut PixelCanvas, items: &[String], sel: usize, t: f32) {
    dim(c, 0.45);
    let title = "HALIDE";
    let w = PixelCanvas::text_width_scaled(title, 5);
    c.text_scaled((W - w) / 2 + 2, 22, title, INK, 5);
    c.text_scaled((W - w) / 2, 20, title, BONE, 5);
    c.text_centered(W / 2, 64, "a field guide to things nobody believes", SAGE);
    let blink = ((t * 1.2) as i32) % 2 == 0;
    if blink {
        c.set(W / 2 + 70, 18, FLASH);
    }
    draw_menu(c, "", items, sel, 80);
    c.text_centered(W / 2, H - 11, &pk("ARROWS / STICK + ENTER / A"), MOSS);
}

thread_local! {
    static PAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Called once a frame: whether prompts should name controller buttons.
pub fn set_pad(on: bool) {
    PAD.with(|p| p.set(on));
}

/// Keyboard hint text as the player should read it: swapped for the pad's buttons while a pad is in use.
pub fn pk(s: &str) -> String {
    if !PAD.with(|p| p.get()) {
        return s.to_string();
    }
    let mut o = s.to_string();
    for (k, v) in [
        ("MOVE with WASD / left stick. LOOK with the mouse / right stick.", "MOVE with the left stick. LOOK with the right stick."),
        ("HOLD right mouse / LT", "HOLD LT"),
        ("ZOOM with the mouse wheel / LB RB. Crouch (C / B)", "ZOOM with LB RB. Crouch (B)"),
        ("HOLD SHIFT / A to steady, then click / RT", "HOLD A to steady, then RT"),
        ("Press E there", "Press A there"),
        ("(E at the door)", "(A at the door)"),
        ("Press Q (or D-pad left)", "Press D-pad left"),
        ("ENTER again to overwrite", "A again to overwrite"),
        ("Press X again", "Press X again"),
        ("ARROWS / STICK + ENTER / A", "D-PAD / STICK + A"),
        ("Q/E tab   ARROWS select   ESC close", "LB/RB tab   D-PAD select   B close"),
        ("UP/DOWN pick   ENTER develop   TAB auto   ESC leave", "D-PAD pick   A develop   Y auto   B leave"),
        ("ENTER choose   ESC back   X erase", "A choose   B back   X erase"),
        ("LEFT/RIGHT change   ESC back", "D-PAD change   B back"),
        ("ENTER pull at the green", "A pull at the green"),
        ("TAB leave it to the bath", "Y leave it to the bath"),
        ("[ENTER]", "[A]"),
        ("[E] ", "[A] "),
        ("ESC leave", "B leave"),
    ] {
        o = o.replace(k, v);
    }
    o
}

pub fn draw_hint_bar(c: &mut PixelCanvas, text: &str) {
    c.text_centered(W / 2, H - 10, &pk(text), MOSS);
}

pub struct SlotRow {
    pub label: String,
    pub empty: bool,
}

pub fn draw_slots(c: &mut PixelCanvas, title: &str, rows: &[SlotRow], sel: usize, note: &str) {
    dim(c, 0.7);
    panel(c, 20, 24, W - 40, 110);
    c.text_centered(W / 2, 30, title, MIST);
    for (i, r) in rows.iter().enumerate() {
        let y = 46 + i as i32 * 26;
        let on = i == sel;
        c.rect(30, y, W - 60, 22, if on { FLASH } else { MOSS });
        c.text(36, y + 3, &format!("SLOT {}", i + 1), if on { FLASH } else { PALE });
        let l = if r.empty { "EMPTY".to_string() } else { r.label.clone() };
        c.text(36, y + 12, &l, if r.empty { SLATE } else { SAGE });
    }
    if !note.is_empty() {
        c.text_centered(W / 2, 122, note, AMBER);
    }
    draw_hint_bar(c, "ENTER choose   ESC back   X erase");
}

pub fn draw_ending(c: &mut PixelCanvas, title: &str, lines: &[String], page: usize, t: f32) {
    dim(c, 1.0);
    let fade = (t / 1.5).min(1.0);
    c.blend = BlendMode::Alpha;
    c.text_centered(W / 2, 18, title, alpha(FLASH, fade));
    c.blend = BlendMode::Replace;
    let mut y = 40;
    for (i, l) in lines.iter().enumerate().take(page + 1) {
        let col = if i == page { BONE } else { SAGE };
        for w in wrap(l, 46) {
            c.text_centered(W / 2, y, &w, col);
            y += 9;
        }
        y += 4;
    }
    if page + 1 >= lines.len() {
        if (t * 2.0) as i32 % 2 == 0 {
            c.text_centered(W / 2, H - 12, &pk("THE END   [ENTER]"), AMBER);
        }
    } else if (t * 2.0) as i32 % 2 == 0 {
        c.text_centered(W / 2, H - 12, &pk("[ENTER]"), MOSS);
    }
}

// ------------------------------------------------------------------------ journal

pub const TABS: [&str; 4] = ["GUIDE", "ALBUM", "TAPES", "MAP"];

pub fn draw_journal(c: &mut PixelCanvas, sim: &Sim, tab: usize, sel: usize, thumbs: &dyn Fn(u32) -> Option<Thumb>) {
    dim(c, 0.88);
    for (i, t) in TABS.iter().enumerate() {
        let x = 10 + i as i32 * 62;
        let on = i == tab;
        c.text(x, 5, t, if on { FLASH } else { MOSS });
        if on {
            c.hline(x, x + 29, 14, FLASH);
        }
    }
    c.text_right(W - 8, 5, &format!("LOGGED {}/{}", sim.logged(), DAY_GOAL[(sim.day.clamp(1, 7) - 1) as usize]), AMBER);
    c.hline(0, W, 15, SLATE);
    match tab {
        0 => journal_guide(c, sim, sel),
        1 => journal_album(c, sim, sel, thumbs),
        2 => journal_tapes(c, sim, sel),
        _ => journal_map(c, sim),
    }
    draw_hint_bar(c, "Q/E tab   ARROWS select   ESC close");
}

fn flash_text(r: FlashRule) -> &'static str {
    match r {
        FlashRule::Forbidden => "NO FLASH",
        FlashRule::Neutral => "FLASH OK",
        FlashRule::Required => "NEEDS FLASH",
    }
}

fn journal_guide(c: &mut PixelCanvas, sim: &Sim, sel: usize) {
    for (i, k) in Kind::ALL.iter().enumerate() {
        let y = 20 + i as i32 * 11;
        let has = sim.album[i].is_some();
        let known = has || sim.zones_seen.contains(&k.info().zone);
        let on = i == sel;
        if on {
            c.fill_rect(6, y - 1, 96, 10, DEEP);
        }
        let name = if known { k.name().to_uppercase() } else { "? ? ?".to_string() };
        c.text(10, y, &name, if on { FLASH } else if has { PALE } else { MOSS });
        if has {
            c.text(88, y, "+", GLOW);
        }
    }
    let k = Kind::ALL[sel.min(12)];
    let i = k.info();
    let has = sim.album[k.idx()].as_ref();
    let known = has.is_some() || sim.zones_seen.contains(&i.zone);
    panel(c, 108, 19, W - 114, 146);
    if !known {
        c.text(114, 24, "UNKNOWN", MOSS);
        for (n, l) in wrap("Nothing in the notes yet. Somewhere in the Greywold there is more to see.", 31).iter().enumerate() {
            c.text(114, 38 + n as i32 * 9, l, SLATE);
        }
        return;
    }
    c.text(114, 24, &k.name().to_uppercase(), BONE);
    c.text(114, 33, i.epithet, SAGE);
    c.text(114, 44, &i.zone.name().to_uppercase(), MIST);
    let w = i.window;
    let hours = if w[1] == (0.0, 0.0) { format!("{:.0}-{:.0}h", w[0].0, w[0].1) } else { format!("{:.0}-{:.0}h, {:.0}-{:.0}h", w[0].0, w[0].1, w[1].0, w[1].1) };
    c.text(114, 53, &hours, PALE);
    c.text(114, 62, &format!("{}{}", flash_text(i.flash), if i.lens_only { "  LENS ONLY" } else { "" }), if i.flash == FlashRule::Forbidden { RED } else { AMBER });
    match has {
        Some(p) => {
            stars(c, 114 + 4, 77, p.stars());
            c.text(142, 74, &format!("BEST {:.0}", p.score()), GLOW);
            for (n, l) in wrap(i.great, 31).iter().take(7).enumerate() {
                c.text(114, 88 + n as i32 * 9, l, PALE);
            }
        }
        None => {
            for (n, l) in wrap(&format!("{} {}", i.blurb, i.find), 31).iter().take(9).enumerate() {
                c.text(114, 74 + n as i32 * 9, l, SAGE);
            }
        }
    }
}

fn journal_album(c: &mut PixelCanvas, sim: &Sim, sel: usize, thumbs: &dyn Fn(u32) -> Option<Thumb>) {
    for i in 0..13 {
        let (col, row) = (i % 5, i / 5);
        let x = 10 + col as i32 * 61;
        let y = 21 + row as i32 * 38;
        let on = i == sel;
        match &sim.album[i] {
            Some(p) => {
                draw_thumb(c, thumbs(p.id).as_ref(), x, y, 52, 29);
                stars(c, x + 6, y + 32, p.stars());
            }
            None => {
                c.fill_rect(x, y, 52, 29, NIGHT);
                c.rect(x - 1, y - 1, 54, 31, SLATE);
                c.text_centered(x + 26, y + 11, "-", SLATE);
            }
        }
        if on {
            c.rect(x - 3, y - 3, 58, 35, FLASH);
        }
    }
    let k = Kind::ALL[sel.min(12)];
    panel(c, 8, 138, W - 16, 30);
    match &sim.album[k.idx()] {
        Some(p) => {
            c.text(12, 141, &p.title.to_uppercase(), BONE);
            c.text_right(W - 12, 141, &format!("DAY {}  {}  SCORE {:.0}", p.day, clock_text(p.hour), p.score()), MIST);
            let n = p.notes.first().cloned().unwrap_or_default();
            for (i, l) in wrap(&n, 48).iter().take(2).enumerate() {
                c.text(12, 151 + i as i32 * 9, l, SAGE);
            }
        }
        None => {
            c.text(12, 148, &format!("{}: not yet photographed.", k.name()), MOSS);
        }
    }
}

pub fn tape_ids() -> [&'static str; 7] {
    ["tape1", "tape2", "tape3", "tape4", "tape5", "tape6", "tape7"]
}

fn journal_tapes(c: &mut PixelCanvas, sim: &Sim, sel: usize) {
    let ids = tape_ids();
    for (i, id) in ids.iter().enumerate() {
        let y = 22 + i as i32 * 12;
        let found = sim.seen.iter().any(|s| s == id);
        let on = i == sel;
        if on {
            c.fill_rect(6, y - 1, 70, 11, DEEP);
        }
        c.text(10, y, &if found { format!("TAPE {}", i + 1) } else { "- - -".to_string() }, if on { FLASH } else if found { PALE } else { SLATE });
    }
    panel(c, 82, 19, W - 88, 146);
    let id = ids[sel.min(6)];
    if let Some(sc) = sim.story.scenes.iter().find(|s| s.id == id).filter(|_| sim.seen.iter().any(|s| s == id)) {
        let mut y = 24;
        for (who, text) in &sc.lines {
            let line = if who.is_empty() { text.clone() } else { format!("{who}: {text}") };
            for l in wrap(&line, 36) {
                if y < 158 {
                    c.text(88, y, &l, if who.is_empty() { MIST } else { PALE });
                }
                y += 9;
            }
            y += 3;
        }
    } else {
        c.text(88, 24, "Not found yet.", SLATE);
    }
}

fn journal_map(c: &mut PixelCanvas, sim: &Sim) {
    let (mx, my, ms) = (12, 22, 140);
    c.rect(mx - 1, my - 1, ms + 2, ms + 2, SLATE);
    let to = |x: f32, z: f32| (mx + ((x + 200.0) / 400.0 * ms as f32) as i32, my + ((z + 200.0) / 400.0 * ms as f32) as i32);
    for z in Zone::ALL {
        let (cx, cz, r) = z.centre();
        let (px, py) = to(cx, cz);
        let open = z.open_day() <= sim.day;
        let seen = sim.zones_seen.contains(&z);
        let rr = (r / 400.0 * ms as f32) as i32;
        c.circle(px, py, rr, if seen { SAGE } else if open { MOSS } else { SLATE });
        if seen {
            c.text_centered(px, py - 3, &z.name().split(' ').last().unwrap_or("").to_uppercase().chars().take(6).collect::<String>(), MIST);
        }
    }
    let (hx, hz) = (crate::world::HUT.x, crate::world::HUT.z);
    let (px, py) = to(hx, hz);
    c.fill_rect(px - 1, py - 1, 3, 3, AMBER);
    let (px, py) = to(sim.player.pos.x, sim.player.pos.z);
    c.fill_circle(px, py, 2, RED);
    let (s, co) = sim.player.yaw.sin_cos();
    c.line(px, py, px + (s * 6.0) as i32, py + (-co * 6.0) as i32, RED);
    // Right-hand column.
    let mut y = 22;
    c.text(164, y, "ZONES", MIST);
    y += 11;
    for z in Zone::ALL {
        let open = z.open_day() <= sim.day;
        let seen = sim.zones_seen.contains(&z);
        let txt = if open { z.name().to_uppercase() } else { format!("{} (DAY {})", "???", z.open_day()) };
        c.text(164, y, &txt, if seen { PALE } else if open { SAGE } else { SLATE });
        y += 10;
    }
    y += 6;
    c.text(164, y, &format!("DAY {}  {}", sim.day, DAY_TITLES[(sim.day.clamp(1, 7) - 1) as usize]), AMBER);
    y += 10;
    c.text(164, y, &format!("PLATES {}  GOAL {}", sim.logged(), DAY_GOAL[(sim.day.clamp(1, 7) - 1) as usize]), if sim.goal_met() { GLOW } else { PALE });
    y += 10;
    c.text(164, y, &format!("TAPES {}/7", sim.tape_count()), PALE);
    y += 10;
    c.text(164, y, &format!("STARS {}", sim.stars_total()), FLASH);
    c.text(164, y + 10, &format!("TIME {}", clock_text(sim.hour)), MIST);
    let _ = env::DAWN;
}

// ------------------------------------------------------------------------ darkroom

#[derive(Clone, Debug)]
pub enum DStage {
    Pick,
    Develop { t: f32, plate: usize, centre: f32 },
    Result { plate: Plate, bonus: f32, t: f32, how: &'static str },
}

pub const DEVELOP_SECS: f32 = 5.0;

pub fn draw_darkroom(c: &mut PixelCanvas, sim: &Sim, stage: &DStage, sel: usize, thumbs: &dyn Fn(u32) -> Option<Thumb>) {
    c.fill_rect(0, 0, W, H, hex_dark());
    // Red safelight glow.
    c.blend = BlendMode::Additive;
    for r in (10..60).step_by(10) {
        c.circle(W - 30, 24, r, alpha(RED, 0.05));
    }
    c.blend = BlendMode::Replace;
    c.text(8, 5, "DARKROOM", RED);
    c.text_right(W - 8, 5, &format!("PLATES ON THE ROLL: {}", sim.roll.len()), PALE);
    c.hline(0, W, 15, DUSK);
    let n_extra = sim.negative as usize;
    let total = sim.roll.len() + n_extra;
    if let DStage::Result { plate, bonus, how, .. } = stage {
        panel(c, 60, 24, 200, 130);
        draw_thumb(c, thumbs(plate.id).as_ref(), 128, 32, 64, 36);
        c.text_centered(W / 2, 74, &plate.title.to_uppercase(), BONE);
        stars(c, W / 2 - 10, 92, plate.stars());
        c.text_centered(W / 2, 102, &format!("SCORE {:.0}", plate.score()), GLOW);
        let b = if *bonus > 0.0 { format!("{how}  +{bonus:.0}") } else if *bonus < 0.0 { format!("{how}  {bonus:.0}") } else { how.to_string() };
        c.text_centered(W / 2, 113, &b, if *bonus > 4.0 { FLASH } else if *bonus < 0.0 { RED } else { PALE });
        for (i, l) in wrap(&plate.notes.first().cloned().unwrap_or_default(), 32).iter().take(2).enumerate() {
            c.text_centered(W / 2, 126 + i as i32 * 9, l, MIST);
        }
        return;
    }
    if total == 0 {
        c.text_centered(W / 2, 80, "The tray is empty.", MIST);
        c.text_centered(W / 2, 92, "Go and take some photographs.", SAGE);
        draw_hint_bar(c, "ESC leave");
        return;
    }
    for i in 0..total {
        let y = 22 + i as i32 * 21;
        if y > 150 {
            break;
        }
        let on = i == sel && matches!(stage, DStage::Pick);
        c.rect(8, y, 150, 19, if on { FLASH } else { SLATE });
        if i < n_extra {
            c.text(14, y + 6, "OLD NEGATIVE", AMBER);
        } else if let Some(p) = sim.roll.get(i - n_extra) {
            draw_thumb(c, thumbs(p.id).as_ref(), 12, y + 2, 28, 15);
            c.text(46, y + 3, &p.kind.map(|k| k.name().to_uppercase()).unwrap_or_default(), PALE);
            c.text(46, y + 11, &format!("{}  Q{:.0}", clock_text(p.hour), p.quality), MIST);
        }
    }
    if let DStage::Develop { t, centre, .. } = stage {
        let p = (t / DEVELOP_SECS).clamp(0.0, 1.0);
        panel(c, 168, 40, 144, 90);
        c.text_centered(240, 46, "IN THE BATH", PALE);
        let (bx, by, bw) = (178, 66, 124);
        c.rect(bx, by, bw, 12, MIST);
        let wlo = ((centre - 0.07) * bw as f32) as i32;
        let whi = ((centre + 0.07) * bw as f32) as i32;
        let nlo = ((centre - 0.17) * bw as f32) as i32;
        let nhi = ((centre + 0.17) * bw as f32) as i32;
        c.fill_rect(bx + 1 + nlo, by + 1, nhi - nlo, 10, SLATE);
        c.fill_rect(bx + 1 + wlo, by + 1, whi - wlo, 10, LEAF);
        let px = bx + 1 + (p * (bw - 2) as f32) as i32;
        c.vline(px, by - 3, by + 14, FLASH);
        c.fill_rect(bx + 1, by + 14, (p * (bw - 2) as f32) as i32, 2, AMBER);
        c.text_centered(240, 90, &pk("ENTER pull at the green"), BONE);
        c.text_centered(240, 100, &pk("TAB leave it to the bath"), MIST);
    } else {
        panel(c, 168, 40, 144, 90);
        c.text_centered(240, 48, "HOW TO PRINT", PALE);
        for (i, l) in wrap("Watch the bar rise. Pull the print when the marker is in the green. Early is thin, late is muddy. Or let the bath decide.", 22).iter().enumerate() {
            c.text(174, 62 + i as i32 * 9, l, SAGE);
        }
    }
    draw_hint_bar(c, "UP/DOWN pick   ENTER develop   TAB auto   ESC leave");
}

fn hex_dark() -> Color {
    [18, 6, 8, 255]
}
