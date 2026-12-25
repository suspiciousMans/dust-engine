//! Painter-only interface in the pixel font: amber = the diner, pink = alerts, cyan = the quiet ones.

use dust_engine::ui::egui::{self, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Painter, Pos2, Rect, Stroke, Vec2};

pub const AMBER: Color32 = Color32::from_rgb(255, 176, 64);
pub const DIM: Color32 = Color32::from_rgb(150, 100, 40);
pub const PINK: Color32 = Color32::from_rgb(255, 77, 106);
pub const CYAN: Color32 = Color32::from_rgb(110, 230, 240);
pub const PANEL: Color32 = Color32::from_rgba_premultiplied(10, 7, 3, 215);

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("vt".into(), FontData::from_static(include_bytes!("../assets/fonts/VT323-Regular.ttf")));
    fonts.font_data.insert("silk".into(), FontData::from_static(include_bytes!("../assets/fonts/Silkscreen-Regular.ttf")));
    fonts.families.insert(FontFamily::Proportional, vec!["vt".into()]);
    fonts.families.insert(FontFamily::Name("silk".into()), vec!["silk".into()]);
    ctx.set_fonts(fonts);
}

thread_local! {
    static PAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Called once a frame: whether prompts should show controller buttons.
pub fn set_pad(on: bool) {
    PAD.with(|p| p.set(on));
}

/// Keyboard wording, or controller wording while a pad is in use.
fn pk(kb: &'static str, pad: &'static str) -> &'static str {
    if PAD.with(|p| p.get()) { pad } else { kb }
}

pub struct M {
    pub w: f32,
    pub h: f32,
}

impl M {
    pub fn new(r: Rect) -> Self {
        Self { w: r.width(), h: r.height() }
    }
}

fn f(sz: f32) -> FontId {
    FontId::new(sz, FontFamily::Proportional)
}
fn silk(sz: f32) -> FontId {
    FontId::new(sz, FontFamily::Name("silk".into()))
}

pub fn text(p: &Painter, pos: Pos2, a: Align2, s: &str, sz: f32, c: Color32) {
    p.text(pos + Vec2::new(1.5, 1.5), a, s, f(sz), Color32::from_black_alpha(200));
    p.text(pos, a, s, f(sz), c);
}

pub fn head(p: &Painter, pos: Pos2, a: Align2, s: &str, sz: f32, c: Color32) {
    p.text(pos + Vec2::new(2.0, 2.0), a, s, silk(sz), Color32::from_black_alpha(200));
    p.text(pos, a, s, silk(sz), c);
}

fn boxed(p: &Painter, r: Rect, c: Color32) {
    p.rect_filled(r, 0.0, PANEL);
    p.rect_stroke(r, 0.0, Stroke::new(2.0, c));
}

/// Wraps text to a width in characters.
pub fn wrap(s: &str, cols: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for w in s.split_whitespace() {
        if !line.is_empty() && line.len() + 1 + w.len() > cols {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(w);
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

pub struct TicketView {
    pub label: String,
    pub items: Vec<(String, bool)>,
    pub age: f32,
}

pub struct Hud {
    pub clock: String,
    pub night: usize,
    pub money: i32,
    pub calm: f32,
    pub water: f32,
    pub pressure: f32,
    pub tickets: Vec<TicketView>,
    pub hands: Vec<(String, u8)>,
    pub prompt: Option<(String, bool, bool, f32)>,
    pub captions: Vec<(String, String)>,
    pub guide: Option<String>,
    pub banner: Option<(String, f32)>,
    pub phone: bool,
    pub blackout: bool,
    pub pad: bool,
    pub bars: Vec<(Pos2, f32, bool)>,
    pub talk: Vec<Pos2>,
    pub hint: Option<String>,
}

pub fn draw_hud(p: &Painter, m: &M, h: &Hud) {
    let u = m.h / 540.0;
    // Top left: clock and night.
    boxed(p, Rect::from_min_size(Pos2::new(14.0 * u, 12.0 * u), Vec2::new(150.0 * u, 74.0 * u)), DIM);
    head(p, Pos2::new(22.0 * u, 18.0 * u), Align2::LEFT_TOP, &h.clock, 20.0 * u, AMBER);
    text(p, Pos2::new(22.0 * u, 44.0 * u), Align2::LEFT_TOP, &format!("NIGHT {}  ${}", h.night + 1, h.money), 22.0 * u, AMBER);
    // calm bar
    let bar = |y: f32, v: f32, c: Color32, label: &str| {
        let r = Rect::from_min_size(Pos2::new(60.0 * u, y), Vec2::new(96.0 * u, 7.0 * u));
        p.rect_filled(r, 0.0, Color32::from_black_alpha(220));
        p.rect_filled(Rect::from_min_size(r.min, Vec2::new(r.width() * (v / 100.0).clamp(0.0, 1.0), r.height())), 0.0, c);
        text(p, Pos2::new(22.0 * u, y - 5.0 * u), Align2::LEFT_TOP, label, 15.0 * u, DIM);
    };
    let calm_c = if h.calm < 30.0 { PINK } else { AMBER };
    bar(68.0 * u, h.calm, calm_c, "CALM");
    // Lake gauge (cyan) on the left edge.
    let gx = 14.0 * u;
    let gr = Rect::from_min_size(Pos2::new(gx, 100.0 * u), Vec2::new(12.0 * u, 150.0 * u));
    p.rect_filled(gr, 0.0, Color32::from_black_alpha(220));
    let hh = gr.height() * (h.water / 100.0).clamp(0.0, 1.0);
    p.rect_filled(Rect::from_min_max(Pos2::new(gr.min.x, gr.max.y - hh), gr.max), 0.0, if h.water > 85.0 { PINK } else { CYAN });
    p.rect_stroke(gr, 0.0, Stroke::new(1.5, DIM));
    text(p, Pos2::new(gx, gr.max.y + 2.0 * u), Align2::LEFT_TOP, "LAKE", 14.0 * u, CYAN);
    if h.pressure > 1.0 {
        let r = Rect::from_min_size(Pos2::new(gx + 18.0 * u, 100.0 * u), Vec2::new(12.0 * u, 150.0 * u));
        p.rect_filled(r, 0.0, Color32::from_black_alpha(220));
        let ph = r.height() * (h.pressure / 100.0).clamp(0.0, 1.0);
        p.rect_filled(Rect::from_min_max(Pos2::new(r.min.x, r.max.y - ph), r.max), 0.0, if h.pressure > 75.0 { PINK } else { AMBER });
        p.rect_stroke(r, 0.0, Stroke::new(1.5, DIM));
        text(p, Pos2::new(gx + 18.0 * u, r.max.y + 2.0 * u), Align2::LEFT_TOP, "PUMP", 14.0 * u, AMBER);
    }
    // Tickets, top right.
    let mut x = m.w - 12.0 * u;
    for t in h.tickets.iter().take(6) {
        let w = 94.0 * u;
        let hgt = (26.0 + 18.0 * t.items.len() as f32) * u;
        x -= w;
        let late = t.age > 60.0;
        let r = Rect::from_min_size(Pos2::new(x, 12.0 * u), Vec2::new(w, hgt));
        boxed(p, r, if late { PINK } else { DIM });
        text(p, Pos2::new(x + 6.0 * u, 14.0 * u), Align2::LEFT_TOP, &t.label, 17.0 * u, if late { PINK } else { AMBER });
        for (i, (n, done)) in t.items.iter().enumerate() {
            let c = if *done { DIM } else { AMBER };
            text(p, Pos2::new(x + 8.0 * u, (32.0 + 18.0 * i as f32) * u), Align2::LEFT_TOP, &format!("{}{}", if *done { "x " } else { "- " }, n), 17.0 * u, c);
        }
        x -= 8.0 * u;
    }
    // Hands.
    for (i, (n, q)) in h.hands.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(m.w - (112.0 - 0.0) * u, m.h - (26.0 + 24.0 * (i as f32 + 1.0)) * u), Vec2::new(100.0 * u, 22.0 * u));
        let c = match q {
            0 => AMBER,
            1 => DIM,
            _ => PINK,
        };
        boxed(p, r, c);
        text(p, r.center(), Align2::CENTER_CENTER, n, 17.0 * u, c);
    }
    // Over-head bars and talk marks.
    for (at, v, urgent) in &h.bars {
        let r = Rect::from_center_size(*at, Vec2::new(34.0 * u, 5.0 * u));
        p.rect_filled(r, 0.0, Color32::from_black_alpha(220));
        p.rect_filled(Rect::from_min_size(r.min, Vec2::new(r.width() * v.clamp(0.0, 1.0), r.height())), 0.0, if *urgent { PINK } else { AMBER });
    }
    for at in &h.talk {
        head(p, *at, Align2::CENTER_CENTER, "!", 18.0 * u, CYAN);
    }
    // Crosshair.
    let c = Pos2::new(m.w * 0.5, m.h * 0.5);
    p.rect_filled(Rect::from_center_size(c, Vec2::splat(3.0 * u)), 0.0, AMBER);
    // Prompt.
    if let Some((s, hold, ok, t)) = &h.prompt {
        let key = if h.pad { "A" } else { "E" };
        let col = if *ok { AMBER } else { DIM };
        let line = format!("[{}] {}", key, s);
        text(p, Pos2::new(c.x, c.y + 34.0 * u), Align2::CENTER_TOP, &line, 22.0 * u, col);
        if *hold {
            let r = Rect::from_center_size(Pos2::new(c.x, c.y + 66.0 * u), Vec2::new(90.0 * u, 6.0 * u));
            p.rect_filled(r, 0.0, Color32::from_black_alpha(220));
            p.rect_filled(Rect::from_min_size(r.min, Vec2::new(r.width() * t.clamp(0.0, 1.0), r.height())), 0.0, AMBER);
        }
    }
    // Captions.
    let mut y = m.h - 40.0 * u;
    for (who, s) in h.captions.iter().rev() {
        let col = if who == "Benny" { AMBER } else if who.is_empty() { DIM } else { CYAN };
        text(p, Pos2::new(m.w * 0.5, y), Align2::CENTER_BOTTOM, &if who.is_empty() { s.clone() } else { format!("{}: {}", who, s) }, 21.0 * u, col);
        y -= 24.0 * u;
    }
    if let Some(g) = &h.guide {
        let lines = wrap(g, 60);
        let r = Rect::from_center_size(Pos2::new(m.w * 0.5, 40.0 * u), Vec2::new(520.0 * u, (14.0 + 20.0 * lines.len() as f32) * u));
        boxed(p, r, AMBER);
        for (i, l) in lines.iter().enumerate() {
            text(p, Pos2::new(r.center().x, r.min.y + (8.0 + 20.0 * i as f32) * u), Align2::CENTER_TOP, l, 20.0 * u, AMBER);
        }
        text(p, Pos2::new(r.center().x, r.max.y + 4.0 * u), Align2::CENTER_TOP, if h.pad { "Y: skip tutorial" } else { "TAB: skip tutorial" }, 14.0 * u, DIM);
    }
    if h.phone {
        let blink = ((p.ctx().input(|i| i.time) * 4.0) as i32 % 2) == 0;
        if blink {
            head(p, Pos2::new(m.w * 0.5, 100.0 * u), Align2::CENTER_CENTER, "THE PHONE IS RINGING", 12.0 * u, PINK);
        }
    }
    if h.blackout {
        head(p, Pos2::new(m.w * 0.5, 130.0 * u), Align2::CENTER_CENTER, "POWER OUT: FUSE BOX IN THE CORRIDOR", 11.0 * u, PINK);
    }
    if let Some((s, a)) = &h.banner {
        let c = Color32::from_rgba_unmultiplied(255, 176, 64, (a * 255.0) as u8);
        head(p, Pos2::new(m.w * 0.5, m.h * 0.22), Align2::CENTER_CENTER, s, 16.0 * u, c);
    }
    if let Some(s) = &h.hint {
        text(p, Pos2::new(m.w * 0.5, m.h - 14.0 * u), Align2::CENTER_BOTTOM, s, 15.0 * u, DIM);
    }
}

pub struct Dlg {
    pub speaker: String,
    pub text: String,
    pub visible: usize,
    pub choices: Vec<String>,
    pub cursor: usize,
    pub done: bool,
    pub pad: bool,
}

pub fn draw_dialogue(p: &Painter, m: &M, d: &Dlg) {
    let u = m.h / 540.0;
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, 40.0 * u)), 0.0, Color32::BLACK);
    p.rect_filled(Rect::from_min_max(Pos2::new(0.0, m.h - 40.0 * u), Pos2::new(m.w, m.h)), 0.0, Color32::BLACK);
    let r = Rect::from_min_size(Pos2::new(m.w * 0.5 - 330.0 * u, m.h - 230.0 * u), Vec2::new(660.0 * u, 175.0 * u));
    let who_col = if d.speaker == "Benny" || d.speaker == "You" { AMBER } else if d.speaker == "RADIO" || d.speaker == "Cal" || d.speaker == "Pell" { PINK } else { AMBER };
    boxed(p, r, who_col);
    if !d.speaker.is_empty() {
        head(p, Pos2::new(r.min.x + 14.0 * u, r.min.y + 10.0 * u), Align2::LEFT_TOP, &d.speaker.to_uppercase(), 11.0 * u, who_col);
    }
    if d.choices.is_empty() {
        let shown: String = d.text.chars().take(d.visible).collect();
        for (i, l) in wrap(&d.text, 62).iter().enumerate() {
            let used: usize = wrap(&d.text, 62).iter().take(i).map(|s| s.chars().count() + 1).sum();
            let vis = d.visible.saturating_sub(used).min(l.chars().count());
            let s: String = l.chars().take(vis).collect();
            text(p, Pos2::new(r.min.x + 16.0 * u, r.min.y + (36.0 + 24.0 * i as f32) * u), Align2::LEFT_TOP, &s, 22.0 * u, AMBER);
        }
        let _ = shown;
        if d.done {
            text(p, Pos2::new(r.max.x - 14.0 * u, r.max.y - 8.0 * u), Align2::RIGHT_BOTTOM, if d.pad { "A >" } else { "SPACE >" }, 17.0 * u, DIM);
        }
    } else {
        for (i, c) in d.choices.iter().enumerate() {
            let sel = i == d.cursor;
            let col = if sel { CYAN } else { AMBER };
            text(p, Pos2::new(r.min.x + 16.0 * u, r.min.y + (38.0 + 28.0 * i as f32) * u), Align2::LEFT_TOP, &format!("{} {}", if sel { ">" } else { " " }, c), 22.0 * u, col);
        }
    }
}

pub struct SlotRow {
    pub n: u32,
    pub label: Option<String>,
}

pub fn draw_title(p: &Painter, m: &M, items: &[&str], cursor: usize, title: &str, tagline: &str, t: f32) {
    let u = m.h / 540.0;
    let a = (t).clamp(0.0, 1.0);
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, Color32::from_black_alpha((120.0 * (1.0 - a * 0.4)) as u8));
    head(p, Pos2::new(m.w * 0.5, m.h * 0.2), Align2::CENTER_CENTER, title, 40.0 * u, PINK);
    text(p, Pos2::new(m.w * 0.5, m.h * 0.2 + 46.0 * u), Align2::CENTER_CENTER, tagline, 22.0 * u, AMBER);
    for (i, s) in items.iter().enumerate() {
        let sel = i == cursor;
        text(p, Pos2::new(m.w * 0.5, m.h * 0.52 + 36.0 * u * i as f32), Align2::CENTER_CENTER, &format!("{}{}{}", if sel { "> " } else { "  " }, s, if sel { " <" } else { "  " }), 28.0 * u, if sel { CYAN } else { AMBER });
    }
    text(p, Pos2::new(m.w * 0.5, m.h - 18.0 * u), Align2::CENTER_BOTTOM, pk("WASD + E     ESC: PAUSE", "LEFT STICK + A     START: PAUSE"), 16.0 * u, DIM);
}

pub fn draw_slots(p: &Painter, m: &M, rows: &[SlotRow], cursor: usize, new_game: bool) {
    let u = m.h / 540.0;
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, Color32::from_black_alpha(190));
    head(p, Pos2::new(m.w * 0.5, 80.0 * u), Align2::CENTER_CENTER, if new_game { "NEW GAME: PICK A SLOT" } else { "CONTINUE: PICK A SLOT" }, 18.0 * u, AMBER);
    for (i, r) in rows.iter().enumerate() {
        let rect = Rect::from_center_size(Pos2::new(m.w * 0.5, (190.0 + 80.0 * i as f32) * u), Vec2::new(520.0 * u, 62.0 * u));
        boxed(p, rect, if i == cursor { CYAN } else { DIM });
        text(p, Pos2::new(rect.min.x + 14.0 * u, rect.center().y), Align2::LEFT_CENTER, &format!("SLOT {}", r.n), 24.0 * u, if i == cursor { CYAN } else { AMBER });
        text(p, Pos2::new(rect.min.x + 120.0 * u, rect.center().y), Align2::LEFT_CENTER, r.label.as_deref().unwrap_or("EMPTY"), 24.0 * u, AMBER);
    }
    text(p, Pos2::new(m.w * 0.5, m.h - 24.0 * u), Align2::CENTER_BOTTOM, pk("ENTER: CHOOSE    DEL: ERASE    ESC: BACK", "A: CHOOSE    X: ERASE    B: BACK"), 16.0 * u, DIM);
}

pub fn draw_menu(p: &Painter, m: &M, title: &str, items: &[String], cursor: usize) {
    let u = m.h / 540.0;
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, Color32::from_black_alpha(190));
    head(p, Pos2::new(m.w * 0.5, 110.0 * u), Align2::CENTER_CENTER, title, 20.0 * u, AMBER);
    for (i, s) in items.iter().enumerate() {
        let sel = i == cursor;
        text(p, Pos2::new(m.w * 0.5, 190.0 * u + 36.0 * u * i as f32), Align2::CENTER_CENTER, &format!("{}{}", if sel { "> " } else { "  " }, s), 26.0 * u, if sel { CYAN } else { AMBER });
    }
}

pub fn draw_card(p: &Painter, m: &M, kicker: &str, title: &str, lines: &[String], t: f32) {
    let u = m.h / 540.0;
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, Color32::from_black_alpha(235));
    let a = ((t - 0.2) / 0.8).clamp(0.0, 1.0);
    let c = |col: Color32| Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), (a * 255.0) as u8);
    head(p, Pos2::new(m.w * 0.5, m.h * 0.28), Align2::CENTER_CENTER, kicker, 16.0 * u, c(DIM));
    head(p, Pos2::new(m.w * 0.5, m.h * 0.28 + 44.0 * u), Align2::CENTER_CENTER, &title.to_uppercase(), 30.0 * u, c(PINK));
    for (i, l) in lines.iter().enumerate() {
        let a2 = ((t - 1.0 - i as f32 * 0.7) / 0.6).clamp(0.0, 1.0);
        let col = Color32::from_rgba_unmultiplied(255, 176, 64, (a2 * 255.0) as u8);
        text(p, Pos2::new(m.w * 0.5, m.h * 0.5 + 34.0 * u * i as f32), Align2::CENTER_CENTER, l, 26.0 * u, col);
    }
    if t > 1.0 + lines.len() as f32 * 0.7 {
        text(p, Pos2::new(m.w * 0.5, m.h - 40.0 * u), Align2::CENTER_BOTTOM, pk("PRESS SPACE", "PRESS A"), 18.0 * u, DIM);
    }
}

pub struct ReportView {
    pub night: usize,
    pub dawn: String,
    pub rows: Vec<(String, String)>,
    pub shop: Vec<(String, String, i32, bool)>,
    pub cursor: usize,
    pub money: i32,
    pub last: bool,
}

pub fn draw_report(p: &Painter, m: &M, r: &ReportView) {
    let u = m.h / 540.0;
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, Color32::from_black_alpha(225));
    head(p, Pos2::new(m.w * 0.5, 40.0 * u), Align2::CENTER_CENTER, &format!("DAWN: NIGHT {}", r.night + 1), 18.0 * u, AMBER);
    text(p, Pos2::new(m.w * 0.5, 72.0 * u), Align2::CENTER_CENTER, &r.dawn, 20.0 * u, DIM);
    for (i, (a, b)) in r.rows.iter().enumerate() {
        text(p, Pos2::new(m.w * 0.5 - 250.0 * u, 110.0 * u + 24.0 * u * i as f32), Align2::LEFT_CENTER, a, 21.0 * u, AMBER);
        text(p, Pos2::new(m.w * 0.5 - 20.0 * u, 110.0 * u + 24.0 * u * i as f32), Align2::RIGHT_CENTER, b, 21.0 * u, AMBER);
    }
    if r.last {
        text(p, Pos2::new(m.w * 0.5, m.h - 40.0 * u), Align2::CENTER_BOTTOM, pk("PRESS SPACE", "PRESS A"), 20.0 * u, CYAN);
        return;
    }
    head(p, Pos2::new(m.w * 0.5 + 200.0 * u, 100.0 * u), Align2::CENTER_CENTER, &format!("SHOP ${}", r.money), 12.0 * u, AMBER);
    for (i, (n, d, cost, owned)) in r.shop.iter().enumerate() {
        let y = 130.0 * u + 36.0 * u * i as f32;
        let sel = i == r.cursor;
        let col = if *owned { DIM } else if sel { CYAN } else { AMBER };
        text(p, Pos2::new(m.w * 0.5 + 20.0 * u, y), Align2::LEFT_CENTER, &format!("{}{}", if sel { "> " } else { "  " }, n), 19.0 * u, col);
        text(p, Pos2::new(m.w - 30.0 * u, y), Align2::RIGHT_CENTER, &if *owned { "OWNED".to_string() } else { format!("${}", cost) }, 19.0 * u, col);
        if sel {
            text(p, Pos2::new(m.w * 0.5 + 20.0 * u, y + 16.0 * u), Align2::LEFT_CENTER, d, 15.0 * u, DIM);
        }
    }
    let n = r.shop.len();
    let sel = r.cursor == n;
    text(p, Pos2::new(m.w * 0.5 + 20.0 * u, 130.0 * u + 36.0 * u * n as f32), Align2::LEFT_CENTER, &format!("{}NEXT NIGHT", if sel { "> " } else { "  " }), 22.0 * u, if sel { CYAN } else { AMBER });
}

pub fn draw_ledger(p: &Painter, m: &M, entries: &[(String, String, String)], page: usize) {
    let u = m.h / 540.0;
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, Color32::from_black_alpha(230));
    head(p, Pos2::new(m.w * 0.5, 40.0 * u), Align2::CENTER_CENTER, "DOT'S LEDGER", 18.0 * u, AMBER);
    if entries.is_empty() {
        text(p, Pos2::new(m.w * 0.5, m.h * 0.45), Align2::CENTER_CENTER, "Empty. Sit with the regulars and listen.", 24.0 * u, DIM);
    } else {
        let e = &entries[page.min(entries.len() - 1)];
        head(p, Pos2::new(m.w * 0.5, 120.0 * u), Align2::CENTER_CENTER, &e.0.to_uppercase(), 12.0 * u, CYAN);
        head(p, Pos2::new(m.w * 0.5, 160.0 * u), Align2::CENTER_CENTER, &e.1, 14.0 * u, AMBER);
        for (i, l) in wrap(&e.2, 56).iter().enumerate() {
            text(p, Pos2::new(m.w * 0.5, 215.0 * u + 28.0 * u * i as f32), Align2::CENTER_CENTER, l, 24.0 * u, AMBER);
        }
        text(p, Pos2::new(m.w * 0.5, m.h - 70.0 * u), Align2::CENTER_CENTER, &format!("{} / {}", page.min(entries.len() - 1) + 1, entries.len()), 20.0 * u, DIM);
    }
    text(p, Pos2::new(m.w * 0.5, m.h - 30.0 * u), Align2::CENTER_CENTER, pk("LEFT / RIGHT: PAGE     ESC: CLOSE", "D-PAD: PAGE     B: CLOSE"), 16.0 * u, DIM);
}

pub fn draw_ending(p: &Painter, m: &M, title: &str, lines: &[String], t: f32) {
    let u = m.h / 540.0;
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, Color32::from_black_alpha(240));
    head(p, Pos2::new(m.w * 0.5, 90.0 * u), Align2::CENTER_CENTER, title, 28.0 * u, PINK);
    for (i, l) in lines.iter().enumerate() {
        let a = ((t - 1.0 - i as f32 * 1.6) / 1.0).clamp(0.0, 1.0);
        let col = Color32::from_rgba_unmultiplied(255, 176, 64, (a * 255.0) as u8);
        for (j, w) in wrap(l, 58).iter().enumerate() {
            text(p, Pos2::new(m.w * 0.5, (170.0 + 70.0 * i as f32 + 26.0 * j as f32) * u), Align2::CENTER_CENTER, w, 22.0 * u, col);
        }
    }
    if t > 2.0 + lines.len() as f32 * 1.6 {
        text(p, Pos2::new(m.w * 0.5, m.h - 30.0 * u), Align2::CENTER_BOTTOM, pk("PRESS SPACE", "PRESS A"), 18.0 * u, DIM);
    }
}
