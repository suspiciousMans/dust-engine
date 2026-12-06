//! Everything drawn over the world, in the same low-res pixels: the HUD,
//! subtitles, repair panels, menus. Bitmap type, hard colours, boxes.

use dust_engine::pixel::{Color, PixelCanvas};

use crate::palette::*;
use crate::sim::*;
use crate::tasks::{self, SpliceStage, Task};
use crate::view::Gfx;
use crate::world::*;

pub const CW: i32 = 6;
pub const CH: i32 = 8;

pub fn wrap(text: &str, cols: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > cols {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

pub fn text_c(c: &mut PixelCanvas, cx: i32, y: i32, t: &str, col: Color) {
    c.text_centered(cx, y, t, col);
}

pub fn shadow(c: &mut PixelCanvas, x: i32, y: i32, t: &str, col: Color) {
    c.text(x + 1, y + 1, t, BG);
    c.text(x, y, t, col);
}

pub fn panel(c: &mut PixelCanvas, x: i32, y: i32, w: i32, h: i32, border: Color) {
    c.fill_rect(x, y, w, h, BG);
    c.rect(x, y, w, h, border);
}

pub fn bar(c: &mut PixelCanvas, x: i32, y: i32, w: i32, h: i32, frac: f32, fg: Color, bg: Color) {
    c.fill_rect(x, y, w, h, BG);
    c.rect(x, y, w, h, bg);
    let f = ((w - 2) as f32 * frac.clamp(0.0, 1.0)) as i32;
    if f > 0 {
        c.fill_rect(x + 1, y + 1, f, h - 2, fg);
    }
}

pub fn speaker_color(who: &str) -> Color {
    let w = who.to_uppercase();
    if w.starts_with("CONTROL") || w.starts_with("ORLA") {
        LED
    } else if w.starts_with("TEAGUE") {
        AMBER
    } else if w.starts_with("TAPE") || w.starts_with("LOG") {
        PALE
    } else if w.starts_with("WICK") {
        BRIGHT
    } else {
        AMBER_D
    }
}

pub fn key(pad: bool, kb: &'static str, gp: &'static str) -> &'static str {
    if pad {
        gp
    } else {
        kb
    }
}

/// Subtitles for the radio: speaker tag, wrapped text, choices.
pub fn dialogue(c: &mut PixelCanvas, sim: &Sim, pad: bool, y_top: i32) {
    let Some(d) = sim.dlg.as_ref() else { return };
    let view = d.view(&sim.story.dlg, 1);
    let cols = 58usize;
    let who = view.speaker.clone();
    let shown: String = view.text.chars().take(view.visible).collect();
    let full_rows = wrap(&view.text, cols).len().max(1);
    let mut lines = wrap(&shown, cols);
    while lines.len() < full_rows {
        lines.push(String::new());
    }
    let n_choices = view.choices.len() as i32;
    let rows = lines.len() as i32;
    let h = 12 + rows * CH + if n_choices > 0 { 4 + n_choices * (CH + 1) } else { 0 };
    let w = cols as i32 * CW + 12;
    let x = (W - w) / 2;
    let y = (y_top - h).max(4);
    let col = speaker_color(&who);
    panel(c, x, y, w, h, if view.choices.is_empty() { DIM } else { col });
    // Speaker tag and the signal LED.
    c.fill_rect(x + 2, y - 4, who.chars().count() as i32 * CW + 8, 9, BG);
    c.text(x + 5, y - 3, &who, col);
    for (i, l) in lines.iter().enumerate() {
        c.text(x + 6, y + 8 + i as i32 * CH, l, if view.choices.is_empty() { PALE } else { BRIGHT });
    }
    if !view.choices.is_empty() {
        let base = y + 10 + rows * CH;
        for (i, ch) in view.choices.iter().enumerate() {
            let sel = i == view.cursor;
            let yy = base + i as i32 * (CH + 1);
            if sel {
                c.fill_rect(x + 3, yy - 1, w - 6, CH + 1, DIM);
                c.text(x + 5, yy, ">", AMBER);
            }
            let t: String = ch.chars().take(cols - 2).collect();
            c.text(x + 13, yy, &t, if sel { PALE } else { MID });
        }
        let hint = key(pad, "W S  CHOOSE    E  CONFIRM", "D-PAD  CHOOSE    X  CONFIRM");
        text_c(c, W / 2, y + h + 2, hint, MID);
    } else if view.line_done {
        c.text(x + w - 12, y + h - 9, "v", if (sim.time * 2.0) as i32 % 2 == 0 { MID } else { DIM });
    }
}

fn prompt_line(c: &mut PixelCanvas, y: i32, text: &str, col: Color) {
    let w = text.chars().count() as i32 * CW + 8;
    c.fill_rect(W / 2 - w / 2, y - 2, w, 11, BG);
    text_c(c, W / 2, y, text, col);
}

/// The HUD: reticle, gauges, prompts, warnings, repair panels.
pub fn hud(c: &mut PixelCanvas, g: &Gfx, sim: &Sim, pad: bool, banner: Option<(&str, f32)>) {
    let (cx, cy) = (W / 2, H / 2);
    let climbing = !matches!(sim.mode, Mode::Stand | Mode::Mantle);
    // Reticle and the hold under it.
    if sim.task.is_none() {
        c.set(cx, cy, BRIGHT);
        c.set(cx - 3, cy, MID);
        c.set(cx + 3, cy, MID);
        c.set(cx, cy - 3, MID);
        c.set(cx, cy + 3, MID);
        if let Some(i) = sim.aim_hold() {
            let h = &sim.world.holds[i];
            if let Some((x, y, _)) = g.project(sim.hold_pos(i)) {
                let (x, y) = (x as i32, y as i32);
                let col = if h.loose { AMBER } else if h.kind == Kind::Insul { YELLOW[4] } else if h.kind == Kind::Anchor { YELLOW[3] } else { LED };
                let r = 4;
                for (dx, dy) in [(-r, -r), (r, -r), (-r, r), (r, r)] {
                    c.hline(x + dx, x + dx - dx.signum() * 2, y + dy, col);
                    c.vline(x + dx, y + dy, y + dy - dy.signum() * 2, col);
                }
                if h.loose {
                    text_c(c, x, y + 8, "RUSTED", AMBER);
                }
            }
        } else if sim.aim_blocked_by_lanyard() {
            prompt_line(c, cy + 12, "LANYARD TAUT: UNCLIP (C) AND RE-CLIP HIGHER", ALARM);
        }
    }
    // Top line: altitude, time.
    let (hh, mm) = sim.story_time();
    shadow(c, 6, 5, &format!("ALT {:>3} M", sim.pos.y.max(0.0) as i32), MID);
    shadow(c, W - 6 - 5 * CW, 5, &format!("{:02}:{:02}", hh, mm), MID);
    // Gauges.
    let cap = sim.cap();
    let frac = sim.strength / MAX_STRENGTH;
    let low = sim.strength < 28.0 && sim.mode != Mode::Stand;
    let col = if low && (sim.time * 6.0) as i32 % 2 == 0 { ALARM } else if sim.strength < 45.0 { AMBER } else { BRIGHT };
    c.text(6, H - 30, "GRIP", MID);
    bar(c, 6, H - 20, 70, 7, frac, col, DIM);
    // The part of the bar cold and injury have taken.
    let lost = ((MAX_STRENGTH - cap) / MAX_STRENGTH * 68.0) as i32;
    if lost > 0 {
        c.fill_rect(6 + 69 - lost, H - 19, lost, 5, DIM);
    }
    for (h, label) in [(0usize, "L"), (1, "R")] {
        let x = 6 + h as i32 * 22;
        let (fill, col) = match sim.hands[h].state {
            HandState::Grip(_) => (true, AMBER),
            HandState::Reach { .. } => (false, AMBER),
            HandState::Free => (false, DIM),
        };
        c.rect(x, H - 11, 20, 8, col);
        if fill {
            c.fill_rect(x + 1, H - 10, 18, 6, col);
        }
        c.text(x + 7, H - 10, label, if fill { BG } else { col });
    }
    if sim.bracing && climbing {
        c.text(52, H - 10, "BRACE", LED);
    }
    // Right side: static, clip.
    if sim.charge > 0.15 || sim.strike_t > 0.0 {
        c.text(W - 6 - 6 * CW, H - 30, "STATIC", YELLOW[3]);
        bar(c, W - 6 - 70, H - 20, 70, 7, sim.charge, if sim.charge > 0.8 { WHITE[4] } else { YELLOW[3] }, YELLOW[1]);
    }
    if sim.clip.is_some() {
        c.fill_rect(W - 6 - 36, H - 11, 36, 8, YELLOW[3]);
        c.text(W - 6 - 33, H - 10, "CLIPPED", BG);
    } else if climbing {
        c.rect(W - 6 - 36, H - 11, 36, 8, YELLOW[1]);
        c.text(W - 6 - 33, H - 10, "NO CLIP", YELLOW[2]);
    }
    // Warnings.
    if sim.strike_t > 0.0 {
        let blink = (sim.time * 8.0) as i32 % 2 == 0;
        let safe = sim.is_strike_safe_now();
        let t = if safe { "THE MAST IS SINGING. YOU ARE SAFE." } else if sim.clip.is_some() { "STRIKE. LET GO. HANG FROM THE LANYARD." } else { "STRIKE. NO CLIP. HOLD ON!" };
        if safe || blink {
            prompt_line(c, 38, t, if safe { LED } else { ALARM });
        }
        text_c(c, cx, 50, &format!("{:.0}", sim.strike_t.ceil()), WHITE[4]);
    } else if sim.gust > 0.05 && sim.gust < 0.3 && climbing {
        prompt_line(c, 38, "GUST COMING. BRACE.", AMBER);
    }
    if let Some((t, a)) = banner {
        if a > 0.0 {
            let col = if a > 0.5 { PALE } else { MID };
            text_c(c, cx, 54, t, col);
            c.hline(cx - 60, cx + 60, 48, DIM);
        }
    }
    // Prompts.
    if let Some((text, it)) = sim.prompt() {
        let k = match it.kind {
            IKind::Task(0) => key(pad, "HOLD E", "HOLD X"),
            _ => key(pad, "E", "X"),
        };
        prompt_line(c, H - 52, &format!("[{k}] {text}"), BRIGHT);
    } else if sim.mode == Mode::Climb || sim.mode == Mode::Hang {
        if let Some(d) = sim.world.decks.iter().find(|d| (sim.pos.y - 0.9 - d.y).abs() < 1.1 && d.landing <= sim.tasks_done + 1) {
            let _ = d;
            prompt_line(c, H - 52, &format!("[{}] CLIMB ONTO THE DECK", key(pad, "SPACE", "A")), LED);
        }
    }
    // Guide.
    if let Some(t) = sim.guide_text(pad) {
        c.fill_rect(W / 2 - 150, 16, 300, 11, BG);
        text_c(c, cx, 18, &t.chars().take(48).collect::<String>(), AMBER);
        text_c(c, cx, 28, key(pad, "TAB  SKIP TUTORIAL", "BACK  SKIP TUTORIAL"), DIM);
    }
    // The radio's Hint line.
    if let Some((t, _)) = &sim.hint_line {
        let lines = wrap(t, 58);
        let h = 10 + lines.len() as i32 * CH;
        let w = 58 * CW + 12;
        let x = (W - w) / 2;
        let y = H - 40 - h;
        panel(c, x, y, w, h, LED_D);
        c.text(x + 5, y - 3, "CONTROL", LED);
        for (i, l) in lines.iter().enumerate() {
            c.text(x + 6, y + 6 + i as i32 * CH, l, PALE);
        }
    }
    if let Some(task) = &sim.task {
        task_panel(c, task, sim, pad);
    }
    dialogue(c, sim, pad, H - 38);
    if sim.black > 0.0 {
        let a = (sim.black / 2.2).clamp(0.0, 1.0);
        // Fade to black in a dither.
        for y in 0..H {
            for x in 0..W {
                let b = ((y & 3) * 4 + (x & 3)) as f32 / 16.0;
                if b < (1.0 - (a - 0.5).abs() * 2.0).clamp(0.0, 1.0).max(if a > 0.5 && a < 0.95 { 1.0 } else { 0.0 }) {
                    c.set(x, y, BG);
                }
            }
        }
        if a > 0.3 {
            text_c(c, cx, cy - 4, "THE MAST LETS GO OF YOU", PALE);
            text_c(c, cx, cy + 8, "AND PUTS YOU DOWN ON THE LAST DECK", MID);
        }
    }
}

fn task_panel(c: &mut PixelCanvas, task: &Task, sim: &Sim, pad: bool) {
    let (w, h) = (230, 104);
    let (x, y) = ((W - w) / 2, 34);
    panel(c, x, y, w, h, MID);
    c.text(x + 6, y - 3, task.name(), AMBER);
    let cx = x + w / 2;
    let esc = key(pad, "Q  STEP AWAY", "B  STEP AWAY");
    match task {
        Task::Breaker { t } => {
            text_c(c, cx, y + 14, "THE MAIN BREAKER IS DOWN.", PALE);
            text_c(c, cx, y + 26, key(pad, "HOLD E.", "HOLD X."), MID);
            bar(c, x + 30, y + 50, w - 60, 10, t / 1.6, AMBER, DIM);
            // The lever.
            let ly = y + 74 - (t / 1.6 * 14.0) as i32;
            c.fill_rect(cx - 2, ly, 4, 20, BRIGHT);
            c.fill_circle(cx, ly, 4, AMBER);
        }
        Task::Lamp { cur, t } => {
            text_c(c, cx, y + 12, "HOLD THE CURSOR IN THE RING.", PALE);
            let (mx, my) = (cx, y + 56);
            c.circle(mx, my, 40, DIM);
            c.circle(mx, my, (0.24 * 40.0) as i32, LED);
            c.hline(mx - 4, mx + 4, my, DIM);
            c.vline(mx, my - 4, my + 4, DIM);
            let (px, py) = (mx + (cur.x * 40.0) as i32, my + (cur.y * 40.0) as i32);
            c.fill_circle(px, py, 2, if cur.length() < 0.24 { LED } else { AMBER });
            bar(c, x + 20, y + 96 - 4, w - 40, 5, t / tasks::LAMP_NEED, LED, DIM);
        }
        Task::Turn { n, next_left, jam } => {
            text_c(c, cx, y + 12, "ALTERNATE LEFT AND RIGHT HAND.", PALE);
            text_c(c, cx, y + 24, if *jam > 0.5 { "JAMMED BY THE GUST. WAIT." } else { "RATCHET." }, if *jam > 0.5 { ALARM } else { MID });
            bar(c, x + 20, y + 44, w - 40, 10, *n as f32 / tasks::TURN_NEED as f32, AMBER, DIM);
            let (lc, rc) = if *next_left { (AMBER, DIM) } else { (DIM, AMBER) };
            c.fill_rect(cx - 50, y + 64, 36, 20, lc);
            c.fill_rect(cx + 14, y + 64, 36, 20, rc);
            c.text(cx - 38, y + 70, "LEFT", BG);
            c.text(cx + 22, y + 70, "RIGHT", BG);
        }
        Task::Fuse { cursor, flash, .. } => {
            text_c(c, cx, y + 12, "ONLY THE RATED FUSE. READ THE BOARD.", PALE);
            for (i, f) in tasks::FUSES.iter().enumerate() {
                let fx = x + 18 + i as i32 * 52;
                let sel = i == *cursor;
                c.rect(fx, y + 40, 44, 30, if sel { AMBER } else { DIM });
                c.fill_rect(fx + 8, y + 46, 28, 14, if sel { AMBER_D } else { DIM });
                text_c(c, fx + 22, y + 62, f, if sel { PALE } else { MID });
            }
            text_c(c, cx, y + 80, key(pad, "A D  SELECT    E  FIT", "D-PAD  SELECT    X  FIT"), MID);
            if *flash > 0.0 {
                text_c(c, cx, y + 92, "ZAP.", ALARM);
            }
        }
        Task::Splice { stage, shown, input_at, len, .. } => {
            let msg = match stage {
                SpliceStage::Show => "LISTEN.",
                SpliceStage::Input => "PLAY IT BACK.",
                SpliceStage::Done => "DONE.",
            };
            text_c(c, cx, y + 12, msg, PALE);
            let cols = [ALARM, WHITE[4], hex_blue(), YELLOW[4]];
            // Four cores: up red, right white, down blue, left yellow.
            let pos = [(cx, y + 36), (cx + 40, y + 58), (cx, y + 80), (cx - 40, y + 58)];
            for (i, (px, py)) in pos.iter().enumerate() {
                c.fill_circle(*px, *py, 9, DIM);
                c.circle(*px, *py, 9, cols[i]);
            }
            let lit = if *stage == SpliceStage::Show && *shown > 0 {
                let k = ((sim.time * 1.0) % 1.0) < 0.6;
                if k { Some(tasks::SPLICE_SEQ[(*shown - 1).min(*len - 1)] as usize) } else { None }
            } else {
                None
            };
            if let Some(i) = lit {
                c.fill_circle(pos[i].0, pos[i].1, 8, cols[i]);
            }
            for k in 0..*len {
                c.fill_rect(x + 10 + k as i32 * 8, y + 94, 6, 4, if k < *input_at { LED } else { DIM });
            }
            let _ = esc;
        }
        Task::Tune { dial, held, hum, .. } => {
            text_c(c, cx, y + 12, "MATCH THE NOTE IN YOUR EAR.", PALE);
            text_c(c, cx, y + 24, key(pad, "MOUSE  TURN    SPACE  FINE", "STICK  TURN    A  FINE"), MID);
            let (bx, by, bw) = (x + 20, y + 50, w - 40);
            c.hline(bx, bx + bw, by, MID);
            for k in 0..=20 {
                c.vline(bx + bw * k / 20, by - 2, by + 2, DIM);
            }
            let px = bx + (bw as f32 * dial) as i32;
            c.vline(px, by - 8, by + 8, AMBER);
            c.fill_circle(px, by, 2, AMBER);
            // A wobble that stills as you close in.
            let amp = (hum * 90.0).min(16.0);
            let mut prev = (bx, by + 34);
            for i in 0..=bw {
                let yy = by + 34 + ((i as f32 * 0.5 + sim.time * 40.0).sin() * amp * 0.5 * ((i as f32 * 0.12).sin() * 0.5 + 0.5)) as i32;
                c.line(prev.0, prev.1, bx + i, yy, if *hum < 0.035 { LED } else { MID });
                prev = (bx + i, yy);
            }
            bar(c, x + 20, y + 94, w - 40, 5, held / tasks::TUNE_NEED, LED, DIM);
        }
        Task::Gap { phase, hits, flash, .. } => {
            text_c(c, cx, y + 12, "FIRE ON THE PEAK. THREE IN A ROW.", PALE);
            text_c(c, cx, y + 24, key(pad, "E", "X"), MID);
            let k = 1.0 - ((*phase - 0.5).abs() * 2.0).powf(0.7);
            let r = 6 + (k * 26.0) as i32;
            c.circle(cx, y + 58, 34, DIM);
            c.circle(cx, y + 58, r, if (*phase - 0.5).abs() < 0.09 { WHITE[4] } else { YELLOW[3] });
            for i in 0..3 {
                c.fill_rect(cx - 20 + i * 14, y + 96, 10, 4, if (i as u32) < *hits { LED } else { DIM });
            }
            if *flash > 0.0 {
                text_c(c, cx, y + 40, "MISS", ALARM);
            }
        }
    }
    text_c(c, cx, y + h + 3, esc, DIM);
}

fn hex_blue() -> Color {
    dust_engine::pixel::hex(0x4A7DFF)
}
