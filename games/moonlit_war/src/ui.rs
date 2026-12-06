//! Moonlit War's interface. Drawn entirely with hairlines, tracked small caps
//! and one type family (Inter), on top of the 3D scene: no panels, no
//! default widgets. Colours and spacing live in one place so it stays
//! consistent.

use dust_engine::glam::Vec2;
use dust_engine::ui::egui::{self, epaint, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Painter, Pos2, Rect, Stroke};

use crate::settings::{Settings, PIXEL_NAMES};

pub const INK: Color32 = Color32::from_rgb(5, 8, 16);
pub const SILVER: Color32 = Color32::from_rgb(201, 214, 236);
pub const DIM: Color32 = Color32::from_rgb(124, 140, 168);
pub const FAINT: Color32 = Color32::from_rgb(64, 76, 104);
pub const EMBER: Color32 = Color32::from_rgb(233, 162, 90);

pub fn display() -> FontFamily {
    FontFamily::Name("display".into())
}
pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("inter-regular".into(), FontData::from_static(include_bytes!("../assets/fonts/Inter-Regular.otf")));
    fonts.font_data.insert("inter-medium".into(), FontData::from_static(include_bytes!("../assets/fonts/Inter-Medium.otf")));
    fonts.font_data.insert("inter-display".into(), FontData::from_static(include_bytes!("../assets/fonts/InterDisplay-Light.otf")));
    fonts.families.insert(FontFamily::Proportional, vec!["inter-regular".into()]);
    fonts.families.insert(medium(), vec!["inter-medium".into()]);
    fonts.families.insert(display(), vec!["inter-display".into()]);
    ctx.set_fonts(fonts);
}

fn a(c: Color32, alpha: f32) -> Color32 {
    let [r, g, b, _] = c.to_array();
    Color32::from_rgba_unmultiplied(r, g, b, (alpha.clamp(0.0, 1.0) * 255.0) as u8)
}

/// Text with letter spacing (egui has none). Returns the drawn rect.
pub fn tracked(p: &Painter, pos: Pos2, anchor: Align2, text: &str, font: FontId, color: Color32, tracking: f32) -> Rect {
    let glyphs: Vec<_> = text.chars().map(|c| p.layout_no_wrap(c.to_string(), font.clone(), color)).collect();
    let total: f32 = glyphs.iter().map(|g| g.size().x).sum::<f32>() + tracking * glyphs.len().saturating_sub(1) as f32;
    let h = glyphs.iter().map(|g| g.size().y).fold(0.0, f32::max);
    let x0 = match anchor.x() {
        egui::Align::Min => pos.x,
        egui::Align::Center => pos.x - total * 0.5,
        egui::Align::Max => pos.x - total,
    };
    let y0 = match anchor.y() {
        egui::Align::Min => pos.y,
        egui::Align::Center => pos.y - h * 0.5,
        egui::Align::Max => pos.y - h,
    };
    let mut x = x0;
    for g in glyphs {
        let w = g.size().x;
        p.galley(Pos2::new(x, y0), g, color);
        x += w + tracking;
    }
    Rect::from_min_size(Pos2::new(x0, y0), egui::vec2(total, h))
}

/// Soft shadow under light text so it reads on any background.
fn shadowed(p: &Painter, pos: Pos2, anchor: Align2, text: &str, font: FontId, color: Color32, tracking: f32, k: f32) -> Rect {
    tracked(p, pos + egui::vec2(0.0, k), anchor, text, font.clone(), a(Color32::BLACK, 0.55 * color.a() as f32 / 255.0), tracking);
    tracked(p, pos, anchor, text, font, color, tracking)
}

pub struct Metrics {
    pub w: f32,
    pub h: f32,
    /// 1.0 at 720p.
    pub u: f32,
}

impl Metrics {
    pub fn new(r: Rect) -> Self {
        Self { w: r.width(), h: r.height(), u: (r.height() / 720.0).max(0.7) }
    }
    fn margin(&self) -> f32 {
        (self.w * 0.075).max(40.0 * self.u)
    }
}

fn vgradient(p: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut m = epaint::Mesh::default();
    m.colored_vertex(rect.left_top(), top);
    m.colored_vertex(rect.right_top(), top);
    m.colored_vertex(rect.right_bottom(), bottom);
    m.colored_vertex(rect.left_bottom(), bottom);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(m));
}

fn diamond(p: &Painter, c: Pos2, r: f32, fill: Option<Color32>, stroke: Color32) {
    let pts = vec![Pos2::new(c.x, c.y - r), Pos2::new(c.x + r, c.y), Pos2::new(c.x, c.y + r), Pos2::new(c.x - r, c.y)];
    p.add(egui::Shape::convex_polygon(pts, fill.unwrap_or(Color32::TRANSPARENT), Stroke::new(1.0f32, stroke)));
}

pub fn roman(n: u32) -> String {
    const R: [&str; 10] = ["", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX"];
    if n < 10 {
        R[n as usize].to_string()
    } else {
        n.to_string()
    }
}

/// Cinematic bars: `amount` 0..1 slides them in.
pub fn letterbox(p: &Painter, m: &Metrics, amount: f32) {
    if amount <= 0.001 {
        return;
    }
    let bar = m.h * 0.09 * amount;
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, egui::vec2(m.w, bar)), 0.0, Color32::BLACK);
    p.rect_filled(Rect::from_min_size(Pos2::new(0.0, m.h - bar), egui::vec2(m.w, bar)), 0.0, Color32::BLACK);
}

static PAD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether the last input came from a controller (switches every hint to button names).
pub fn set_pad(on: bool) {
    PAD.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn pad() -> bool {
    PAD.load(std::sync::atomic::Ordering::Relaxed)
}

/// Pick the keyboard or the controller wording for a hint line.
pub fn hint(kb: &'static str, pad_text: &'static str) -> &'static str {
    if pad() { pad_text } else { kb }
}

pub struct Prompt {
    /// Screen position (egui points) the prompt hangs from; None = bottom centre.
    pub at: Option<Vec2>,
    pub key: &'static str,
    pub label: String,
}

/// A player's badge hanging over their character.
pub struct Marker {
    pub at: Vec2,
    pub label: String,
    pub color: [f32; 3],
    /// Dim the badge (a character nobody has locked in yet).
    pub dim: bool,
}

/// One player's special move gauge.
pub struct SkillView {
    pub player: usize,
    pub who: &'static str,
    pub name: &'static str,
    pub ready: f32,
    pub active: bool,
    pub color: [f32; 3],
}

fn rgb(c: [f32; 3]) -> Color32 {
    Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8)
}

fn badge(p: &Painter, u: f32, at: Pos2, label: &str, color: Color32, dim: bool) {
    let w = (label.chars().count() as f32 * 9.0 + 18.0) * u;
    let r = Rect::from_center_size(at, egui::vec2(w, 20.0 * u));
    let k = if dim { 0.55 } else { 1.0 };
    p.rect_filled(r, 10.0 * u, a(Color32::BLACK, 0.62 * k));
    p.rect_stroke(r, 10.0 * u, Stroke::new(1.2f32, a(color, k)));
    tracked(p, r.center(), Align2::CENTER_CENTER, label, FontId::new(10.0 * u, medium()), a(color, k), 1.6 * u);
    // A little pointer down to the head.
    let tip = Pos2::new(at.x, r.bottom() + 6.0 * u);
    p.add(egui::Shape::convex_polygon(vec![Pos2::new(at.x - 4.0 * u, r.bottom() - 0.5), Pos2::new(at.x + 4.0 * u, r.bottom() - 0.5), tip], a(color, k), Stroke::NONE));
}

pub struct LobbyCard {
    pub name: &'static str,
    pub role: &'static str,
    pub special: &'static str,
    pub special_text: &'static str,
    pub color: [f32; 3],
    /// Players on this character: (slot, locked in).
    pub owners: Vec<(usize, bool)>,
}

pub struct LobbyView {
    pub cards: Vec<LobbyCard>,
    pub shuffle: bool,
    pub joined: usize,
    pub all_locked: bool,
    pub markers: Vec<Marker>,
}

/// "Gather the party": four character cards, who has joined, and the dream-shuffle switch.
pub fn draw_lobby(p: &Painter, m: &Metrics, v: &LobbyView, anim: f32, time: f32) {
    let u = m.u;
    let mg = m.margin();
    let mut mesh = epaint::Mesh::default();
    let (top, bot) = (a(Color32::BLACK, 0.7 * anim), a(Color32::BLACK, 0.0));
    mesh.colored_vertex(Pos2::new(0.0, 0.0), top);
    mesh.colored_vertex(Pos2::new(m.w, 0.0), top);
    mesh.colored_vertex(Pos2::new(m.w, m.h * 0.34), bot);
    mesh.colored_vertex(Pos2::new(0.0, m.h * 0.34), bot);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(mesh));
    letterbox(p, m, 1.0);
    tracked(p, Pos2::new(mg, 70.0 * u), Align2::LEFT_CENTER, "FRIENDS  ·  ONE  DREAM", FontId::new(10.5 * u, medium()), a(EMBER, anim), 5.0 * u);
    shadowed(p, Pos2::new(mg, 112.0 * u), Align2::LEFT_CENTER, "Gather the party", FontId::new(40.0 * u, display()), a(Color32::from_rgb(232, 238, 252), anim), 3.0 * u, 2.0);
    let font = FontId::new(13.0 * u, FontFamily::Proportional);
    let blurb = "Up to four players, one character each. Everyone's special move matters, and every morning the dream deals the party again, so you will all walk in each other's boots.";
    for (i, row) in wrap(p, blurb, &font, 560.0 * u).iter().enumerate() {
        tracked(p, Pos2::new(mg, 150.0 * u + i as f32 * 20.0 * u), Align2::LEFT_CENTER, row, font.clone(), a(DIM, anim), 0.2 * u);
    }
    // Dream shuffle switch, top right.
    let sw = if v.shuffle { "ON" } else { "OFF" };
    tracked(p, Pos2::new(m.w - mg, 70.0 * u), Align2::RIGHT_CENTER, &format!("DREAM SHUFFLE   {sw}"), FontId::new(10.5 * u, medium()), a(if v.shuffle { EMBER } else { DIM }, anim), 3.0 * u);
    tracked(p, Pos2::new(m.w - mg, 90.0 * u), Align2::RIGHT_CENTER, hint("TAB  TOGGLE", "Y  TOGGLE"), FontId::new(9.5 * u, medium()), a(FAINT.gamma_multiply(1.6), anim), 2.4 * u);

    for mk in &v.markers {
        badge(p, u, Pos2::new(mk.at.x, mk.at.y), &mk.label, rgb(mk.color), mk.dim);
    }

    // The four cards.
    let n = v.cards.len().max(1) as f32;
    let gap = 14.0 * u;
    let cw = ((m.w - mg * 2.0 - gap * (n - 1.0)) / n).min(300.0 * u);
    let ch = 200.0 * u;
    let total = cw * n + gap * (n - 1.0);
    let x0 = (m.w - total) * 0.5;
    let y0 = m.h - 98.0 * u - ch;
    for (i, c) in v.cards.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(x0 + i as f32 * (cw + gap), y0), egui::vec2(cw, ch));
        let col = rgb(c.color);
        let owned = !c.owners.is_empty();
        p.rect_filled(r, 4.0 * u, a(INK, 0.82 * anim));
        p.rect_stroke(r, 4.0 * u, Stroke::new(if owned { 1.6f32 } else { 1.0f32 }, a(if owned { col } else { FAINT }, anim)));
        p.rect_filled(Rect::from_min_size(r.min, egui::vec2(3.0 * u, ch)), 0.0, a(col, if owned { 1.0 } else { 0.45 } * anim));
        let ix = r.left() + 18.0 * u;
        tracked(p, Pos2::new(ix, r.top() + 22.0 * u), Align2::LEFT_CENTER, &c.name.to_uppercase(), FontId::new(12.0 * u, medium()), a(col, anim), 3.0 * u);
        let rf = FontId::new(11.5 * u, FontFamily::Proportional);
        for (k, row) in wrap(p, c.role, &rf, cw - 34.0 * u).iter().take(3).enumerate() {
            tracked(p, Pos2::new(ix, r.top() + 46.0 * u + k as f32 * 16.0 * u), Align2::LEFT_CENTER, row, rf.clone(), a(SILVER, 0.9 * anim), 0.1 * u);
        }
        p.line_segment([Pos2::new(ix, r.top() + 98.0 * u), Pos2::new(r.right() - 16.0 * u, r.top() + 98.0 * u)], Stroke::new(1.0f32, a(FAINT, anim)));
        tracked(p, Pos2::new(ix, r.top() + 112.0 * u), Align2::LEFT_CENTER, &c.special.to_uppercase(), FontId::new(10.0 * u, medium()), a(EMBER, anim), 2.6 * u);
        for (k, row) in wrap(p, c.special_text, &rf, cw - 34.0 * u).iter().take(2).enumerate() {
            tracked(p, Pos2::new(ix, r.top() + 130.0 * u + k as f32 * 15.0 * u), Align2::LEFT_CENTER, row, FontId::new(10.5 * u, FontFamily::Proportional), a(DIM, anim), 0.1 * u);
        }
        // Who has it.
        let by = r.bottom() - 20.0 * u;
        if c.owners.is_empty() {
            tracked(p, Pos2::new(ix, by), Align2::LEFT_CENTER, "FOLLOWS  ·  NOBODY  YET", FontId::new(9.0 * u, medium()), a(FAINT.gamma_multiply(1.6), anim), 2.2 * u);
        }
        for (k, (slot, locked)) in c.owners.iter().enumerate() {
            let label = format!("P{}{}", slot + 1, if *locked { "  READY" } else { "" });
            badge(p, u, Pos2::new(ix + 36.0 * u + k as f32 * 96.0 * u, by - 2.0 * u), &label, col, !*locked);
        }
    }
    // Footer: what to press.
    let line = if v.joined == 0 {
        hint("ENTER  JOIN        ESC  BACK", "PRESS  A  ON  A  CONTROLLER  TO  JOIN        B  BACK")
    } else if v.all_locked {
        hint("ENTER  BEGIN        ESC  UNREADY", "A  OR  START  BEGIN        B  UNREADY")
    } else {
        hint("A  D  CHOOSE        ENTER  READY        ESC  LEAVE", "D-PAD  CHOOSE        A  READY        B  LEAVE")
    };
    if v.all_locked {
        let pulse = 0.65 + 0.35 * (time * 3.0).sin();
        tracked(p, Pos2::new(m.w * 0.5, y0 - 26.0 * u), Align2::CENTER_CENTER, "THE  PARTY  IS  READY", FontId::new(13.0 * u, medium()), a(EMBER, pulse * anim), 5.0 * u);
    } else if v.joined > 0 {
        tracked(p, Pos2::new(m.w * 0.5, y0 - 26.0 * u), Align2::CENTER_CENTER, &format!("{} OF 4 PLAYERS  ·  ANOTHER  CONTROLLER  CAN  JOIN", v.joined), FontId::new(10.5 * u, medium()), a(DIM, anim), 3.0 * u);
    }
    tracked(p, Pos2::new(m.w * 0.5, m.h - 52.0 * u), Align2::CENTER_BOTTOM, line, FontId::new(10.0 * u, medium()), FAINT.gamma_multiply(1.7), 2.8 * u);
}

/// One conversation moment, drawn as a lower-third over the frozen world.
pub struct DialogueModel {
    pub speaker: String,
    pub text: String,
    pub visible: usize,
    pub choices: Vec<String>,
    pub cursor: usize,
    /// Seconds since the scene began, for the entrance and blink.
    pub t: f32,
    pub line_done: bool,
    /// Party vote: (label, colour, pick, locked in).
    pub votes: Vec<(String, [f32; 3], usize, bool)>,
}

pub struct HudModel {
    pub objective: String,
    pub objective_no: usize,
    pub objective_total: usize,
    pub echoes: [bool; 3],
    pub night: u32,
    pub subtitle: Option<(String, String)>,
    pub prompt: Option<Prompt>,
    pub letterbox: f32,
    pub banner: Option<(String, String, f32)>,
    pub fade: f32,
    pub center_text: Option<String>,
    pub controls_hint: f32,
    /// The flare flash, 0..1.
    pub flash: f32,
    /// Special-move gauges (one in solo play when it matters, one per player in co-op).
    pub skills: Vec<SkillView>,
    /// Player badges over each character (co-op only).
    pub markers: Vec<Marker>,
    /// Other players' prompts (co-op).
    pub extra_prompts: Vec<Prompt>,
    /// The Long Night: (fire held 0..1, shades banished).
    pub siege: Option<(f32, u32)>,
    /// The stone song: (steps heard back, length, stones are singing).
    pub song: Option<(usize, usize, bool)>,
    /// Badges over anyone who is down.
    pub downs: Vec<Marker>,
    pub show_hud: bool,
    pub dialogue: Option<DialogueModel>,
}

/// Greedy word wrap using real glyph widths. Returns the rows of text.
fn wrap(p: &Painter, text: &str, font: &FontId, width: f32) -> Vec<String> {
    let mut rows: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let trial = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        let w = p.layout_no_wrap(trial.clone(), font.clone(), Color32::WHITE).size().x;
        if w > width && !cur.is_empty() {
            rows.push(std::mem::take(&mut cur));
            cur = word.to_string();
        } else {
            cur = trial;
        }
    }
    if !cur.is_empty() {
        rows.push(cur);
    }
    rows
}

pub fn draw_dialogue(p: &Painter, m: &Metrics, d: &DialogueModel) {
    let u = m.u;
    let enter = (d.t / 0.5).clamp(0.0, 1.0);
    let band_h = (if d.choices.is_empty() { 250.0 } else { 330.0 }) * u;
    vgradient(p, Rect::from_min_max(Pos2::new(0.0, m.h - band_h), Pos2::new(m.w, m.h)), a(Color32::BLACK, 0.0), a(Color32::BLACK, 0.78 * enter));
    let col_w = (m.w * 0.5).clamp(420.0 * u, 760.0 * u);
    let x0 = (m.w - col_w) * 0.5;
    let font = FontId::new(21.0 * u, display());
    let line_h = 31.0 * u;
    let rows = wrap(p, &d.text, &font, col_w);
    // Lay out from the bottom up: help line, choices, text, speaker.
    let mut y = m.h - 44.0 * u;
    let hint = if d.choices.is_empty() { if d.line_done { hint("ENTER  ·  CONTINUE", "A  ·  CONTINUE") } else { hint("ENTER  ·  SKIP", "A  ·  SKIP") } } else { if d.votes.is_empty() { hint("W  S  ·  CHOOSE        ENTER  ·  SAY IT", "D-PAD  ·  CHOOSE        A  ·  SAY IT") } else { "EVERYONE  ·  PICK, THEN LOCK IN        MOST VOTES WINS" } };
    let blink = if d.line_done || !d.choices.is_empty() { 0.55 + 0.45 * (d.t * 3.0).sin() } else { 0.35 };
    tracked(p, Pos2::new(x0 + col_w, y), Align2::RIGHT_BOTTOM, hint, FontId::new(9.5 * u, medium()), a(DIM, blink * enter), 2.6 * u);
    y -= 30.0 * u;
    if !d.choices.is_empty() {
        for (i, c) in d.choices.iter().enumerate().rev() {
            let sel = i == d.cursor;
            let crow = wrap(p, c, &FontId::new(16.0 * u, FontFamily::Proportional), col_w - 44.0 * u);
            let h = crow.len() as f32 * 24.0 * u + 12.0 * u;
            let top = y - h;
            if sel {
                p.rect_filled(Rect::from_min_max(Pos2::new(x0 - 12.0 * u, top), Pos2::new(x0 + col_w + 12.0 * u, y)), 2.0 * u, a(EMBER, 0.035));
                p.line_segment([Pos2::new(x0 - 12.0 * u, top), Pos2::new(x0 - 12.0 * u, y)], Stroke::new(1.5f32, EMBER));
            }
            let cy = top + 6.0 * u + 12.0 * u;
            // Party vote: a badge per player on the row they are leaning toward.
            let mut bx = x0 + col_w - 8.0 * u;
            for (label, color, pick, locked) in d.votes.iter().filter(|v| v.2 == i) {
                let _ = pick;
                let col = rgb(*color);
                let w = 30.0 * u;
                let r = Rect::from_center_size(Pos2::new(bx - w * 0.5, cy), egui::vec2(w, 18.0 * u));
                p.rect_filled(r, 9.0 * u, if *locked { a(col, 0.9) } else { a(Color32::BLACK, 0.6) });
                p.rect_stroke(r, 9.0 * u, Stroke::new(1.2f32, col));
                tracked(p, r.center(), Align2::CENTER_CENTER, label, FontId::new(9.5 * u, medium()), if *locked { Color32::BLACK } else { col }, 1.2 * u);
                bx -= w + 4.0 * u;
            }
            diamond(p, Pos2::new(x0 + 6.0 * u, cy), 3.6 * u, sel.then_some(EMBER), if sel { EMBER } else { FAINT.gamma_multiply(1.6) });
            for (k, r) in crow.iter().enumerate() {
                shadowed(p, Pos2::new(x0 + 28.0 * u, top + 6.0 * u + k as f32 * 24.0 * u), Align2::LEFT_TOP, r, FontId::new(16.0 * u, FontFamily::Proportional), if sel { SILVER } else { DIM }, 0.2 * u, 1.0);
            }
            y = top - 6.0 * u;
        }
        y -= 12.0 * u;
        p.line_segment([Pos2::new(x0, y), Pos2::new(x0 + 40.0 * u, y)], Stroke::new(1.0f32, a(FAINT, enter)));
        y -= 18.0 * u;
    }
    // The line itself, revealed a letter at a time.
    let mut left = d.visible;
    let total_h = rows.len() as f32 * line_h;
    let top = y - total_h;
    for (i, r) in rows.iter().enumerate() {
        let n = r.chars().count();
        let shown: String = r.chars().take(left.min(n)).collect();
        left = left.saturating_sub(n + 1);
        shadowed(p, Pos2::new(x0, top + i as f32 * line_h), Align2::LEFT_TOP, &shown, font.clone(), a(Color32::from_rgb(232, 238, 250), enter), 0.4 * u, 2.0);
    }
    if !d.speaker.is_empty() {
        let sy = top - 22.0 * u;
        diamond(p, Pos2::new(x0 + 4.0 * u, sy), 3.6 * u, Some(EMBER), EMBER);
        tracked(p, Pos2::new(x0 + 18.0 * u, sy), Align2::LEFT_CENTER, &d.speaker.to_uppercase(), FontId::new(10.5 * u, medium()), a(EMBER, enter), 3.2 * u);
    }
}

pub fn draw_hud(p: &Painter, m: &Metrics, h: &HudModel) {
    let u = m.u;
    let mg = m.margin();
    if h.show_hud {
        // Objective, top-left.
        let top = 34.0 * u;
        tracked(p, Pos2::new(mg, top), Align2::LEFT_TOP, "OBJECTIVE", FontId::new(10.5 * u, medium()), FAINT.gamma_multiply(1.6), 2.6 * u);
        if !h.objective.is_empty() {
            shadowed(p, Pos2::new(mg, top + 20.0 * u), Align2::LEFT_TOP, &h.objective, FontId::new(15.0 * u, FontFamily::Proportional), SILVER, 0.2 * u, 1.0);
        }
        // Echo pips.
        let y = top + 56.0 * u;
        tracked(p, Pos2::new(mg, y), Align2::LEFT_CENTER, "ECHOES", FontId::new(10.5 * u, medium()), DIM, 2.6 * u);
        for (i, got) in h.echoes.iter().enumerate() {
            let c = Pos2::new(mg + 74.0 * u + i as f32 * 20.0 * u, y);
            diamond(p, c, 5.0 * u, got.then_some(EMBER), if *got { EMBER } else { DIM });
        }
        // Night, top-right.
        if h.night > 0 {
            tracked(p, Pos2::new(m.w - mg, top), Align2::RIGHT_TOP, &format!("NIGHT {}", roman(h.night + 1)), FontId::new(10.5 * u, medium()), DIM, 2.6 * u);
        }
    }
    // Banner (echo title / echo heard).
    if let Some((kicker, title, alpha)) = &h.banner {
        let c = Pos2::new(m.w * 0.5, m.h * 0.2);
        tracked(p, c, Align2::CENTER_CENTER, kicker, FontId::new(11.0 * u, medium()), a(EMBER, *alpha), 4.0 * u);
        shadowed(p, c + egui::vec2(0.0, 30.0 * u), Align2::CENTER_CENTER, title, FontId::new(30.0 * u, display()), a(SILVER, *alpha), 3.0 * u, 2.0);
        let w = 28.0 * u;
        p.line_segment([Pos2::new(c.x - w, c.y + 62.0 * u), Pos2::new(c.x + w, c.y + 62.0 * u)], Stroke::new(1.0f32, a(DIM, *alpha)));
    }
    // Subtitles, bottom-centre, on a soft gradient.
    if let Some((speaker, text)) = &h.subtitle {
        let band = Rect::from_min_max(Pos2::new(0.0, m.h - 190.0 * u), Pos2::new(m.w, m.h));
        vgradient(p, band, a(Color32::BLACK, 0.0), a(Color32::BLACK, 0.5));
        let base = m.h - 70.0 * u;
        if !speaker.is_empty() {
            tracked(p, Pos2::new(m.w * 0.5, base - 34.0 * u), Align2::CENTER_BOTTOM, &speaker.to_uppercase(), FontId::new(10.5 * u, medium()), EMBER, 3.2 * u);
        }
        shadowed(p, Pos2::new(m.w * 0.5, base), Align2::CENTER_BOTTOM, text, FontId::new(21.0 * u, display()), Color32::from_rgb(232, 238, 250), 0.4 * u, 2.0);
    }
    // Interaction prompt.
    if let Some(pr) = &h.prompt {
        let at = pr.at.map(|v| Pos2::new(v.x, v.y)).unwrap_or(Pos2::new(m.w * 0.5, m.h * 0.62));
        let key = Rect::from_center_size(Pos2::new(at.x - 4.0 * u - 40.0 * u, at.y), egui::vec2(26.0 * u, 26.0 * u));
        let label_font = FontId::new(11.5 * u, medium());
        let label = tracked(p, Pos2::new(key.right() + 12.0 * u, at.y), Align2::LEFT_CENTER, &pr.label.to_uppercase(), label_font, SILVER, 2.4 * u);
        let shift = (label.width() + 38.0 * u) * 0.5 - 20.0 * u;
        let _ = shift;
        p.rect_filled(key, 3.0 * u, a(Color32::BLACK, 0.45));
        p.rect_stroke(key, 3.0 * u, Stroke::new(1.0f32, EMBER));
        tracked(p, key.center(), Align2::CENTER_CENTER, pr.key, FontId::new(12.5 * u, medium()), EMBER, 0.0);
    }
    // First-minute controls hint.
    if h.controls_hint > 0.01 {
        tracked(p, Pos2::new(mg, m.h - 26.0 * u), Align2::LEFT_BOTTOM, hint("WASD  MOVE      MOUSE  LOOK      SHIFT  RUN      M  MAP      J  JOURNAL      F  SPECIAL      TAB  SWAP      ESC  PAUSE", "L STICK  MOVE      R STICK  LOOK      RT  RUN      RB  SPECIAL      Y  SWAP      D-PAD UP  JOURNAL      BACK  MAP      START  PAUSE"), FontId::new(10.0 * u, medium()), a(DIM, h.controls_hint), 2.2 * u);
    }
    if h.show_hud && !h.skills.is_empty() {
        // Special-move gauges, bottom right: a slim bar per player.
        let w = 96.0 * u;
        let x1 = m.w - mg;
        let mut y = m.h - 34.0 * u;
        for sv in h.skills.iter().rev() {
            let col = rgb(sv.color);
            let r = Rect::from_min_size(Pos2::new(x1 - w, y), egui::vec2(w, 3.0 * u));
            p.rect_filled(r, 1.0, a(Color32::BLACK, 0.5));
            let fill = if sv.active { 1.0 } else { sv.ready };
            p.rect_filled(Rect::from_min_size(r.min, egui::vec2(w * fill, r.height())), 1.0, a(if sv.ready >= 1.0 || sv.active { col } else { DIM }, 0.95));
            let label = if h.markers.is_empty() { format!("{}  {}", hint("F", "RB"), sv.name.to_uppercase()) } else { format!("P{}  {}", sv.player + 1, sv.name.to_uppercase()) };
            tracked(p, Pos2::new(x1, y - 9.0 * u), Align2::RIGHT_BOTTOM, &label, FontId::new(9.5 * u, medium()), a(if sv.ready >= 1.0 || sv.active { col } else { DIM }, 0.95), 2.2 * u);
            y -= 30.0 * u;
        }
    }
    if h.flash > 0.01 {
        p.rect_filled(Rect::from_min_size(Pos2::ZERO, egui::vec2(m.w, m.h)), 0.0, a(Color32::from_rgb(255, 232, 190), h.flash * h.flash * 0.16));
    }
    if h.show_hud {
        if let Some((prog, banished)) = h.siege {
            let w = 260.0 * u;
            let c = Pos2::new(m.w * 0.5, 38.0 * u);
            tracked(p, c, Align2::CENTER_CENTER, "THE LONG NIGHT", FontId::new(10.5 * u, medium()), EMBER, 3.2 * u);
            let r = Rect::from_center_size(Pos2::new(c.x, c.y + 16.0 * u), egui::vec2(w, 4.0 * u));
            p.rect_filled(r, 2.0, a(Color32::BLACK, 0.55));
            p.rect_filled(Rect::from_min_size(r.min, egui::vec2(w * prog, r.height())), 2.0, a(EMBER, 0.95));
            tracked(p, Pos2::new(c.x, c.y + 32.0 * u), Align2::CENTER_CENTER, &format!("HOLD THE FIRE   ·   {} BANISHED", banished), FontId::new(9.5 * u, medium()), DIM, 2.2 * u);
        }
        if let Some((got, len, listening)) = h.song {
            let c = Pos2::new(m.w * 0.5, 38.0 * u);
            tracked(p, c, Align2::CENTER_CENTER, "THE STONE SONG", FontId::new(10.5 * u, medium()), EMBER, 3.2 * u);
            for k in 0..len {
                let x = c.x + (k as f32 - (len as f32 - 1.0) * 0.5) * 18.0 * u;
                diamond(p, Pos2::new(x, c.y + 20.0 * u), 4.5 * u, (k < got).then_some(EMBER), if k < got { EMBER } else { DIM });
            }
            tracked(p, Pos2::new(c.x, c.y + 38.0 * u), Align2::CENTER_CENTER, if listening { "LISTEN" } else { "WALK IT BACK, PLATE BY PLATE" }, FontId::new(9.5 * u, medium()), DIM, 2.2 * u);
        }
        for mk in &h.downs {
            badge(p, u, Pos2::new(mk.at.x, mk.at.y), &mk.label, rgb(mk.color), false);
        }
        for mk in &h.markers {
            badge(p, u, Pos2::new(mk.at.x, mk.at.y), &mk.label, rgb(mk.color), mk.dim);
        }
        for pr in &h.extra_prompts {
            let at = pr.at.map(|v| Pos2::new(v.x, v.y)).unwrap_or(Pos2::new(m.w * 0.5, m.h * 0.62));
            let key = Rect::from_center_size(Pos2::new(at.x - 4.0 * u - 40.0 * u, at.y), egui::vec2(26.0 * u, 26.0 * u));
            tracked(p, Pos2::new(key.right() + 12.0 * u, at.y), Align2::LEFT_CENTER, &pr.label.to_uppercase(), FontId::new(11.5 * u, medium()), SILVER, 2.4 * u);
            p.rect_filled(key, 3.0 * u, a(Color32::BLACK, 0.45));
            p.rect_stroke(key, 3.0 * u, Stroke::new(1.0f32, EMBER));
            tracked(p, key.center(), Align2::CENTER_CENTER, pr.key, FontId::new(12.5 * u, medium()), EMBER, 0.0);
        }
    }
    if let Some(d) = &h.dialogue {
        draw_dialogue(p, m, d);
    }
    letterbox(p, m, h.letterbox);
    if let Some(t) = &h.center_text {
        let alpha = ((h.fade - 0.55) / 0.35).clamp(0.0, 1.0);
        shadowed(p, Pos2::new(m.w * 0.5, m.h * 0.5), Align2::CENTER_CENTER, t, FontId::new(26.0 * u, display()), a(SILVER, alpha), 0.8 * u, 2.0);
    }
}

// ----- menus ---------------------------------------------------------------

#[derive(Clone, Copy, Default, Debug)]
pub struct UiInput {
    pub mouse: Vec2,
    pub click: bool,
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub confirm: bool,
    pub back: bool,
    /// Secondary button (Delete / X): delete a save.
    pub alt: bool,
    /// True when the mouse moved this frame (hover should steal selection).
    pub mouse_pos_changed: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    None,
    Continue,
    NewGame,
    /// Open the couch co-op lobby.
    Party,
    /// Open the save slots (from the title or the pause menu).
    OpenSlots,
    Resume,
    OpenSettings,
    OpenMap,
    Save,
    ToTitle,
    Quit,
    Back,
    Changed,
}

#[derive(Default)]
pub struct MenuState {
    pub sel: usize,
    pub t: f32,
}

/// A vertical list of choices. Returns the index confirmed this frame.
pub fn menu(p: &Painter, m: &Metrics, st: &mut MenuState, origin: Pos2, items: &[(&str, bool)], inp: &UiInput) -> Option<usize> {
    let u = m.u;
    let step = 44.0 * u;
    let n = items.len();
    let step_sel = |from: usize, dir: i32| -> usize {
        let mut i = from as i32;
        for _ in 0..n {
            i = (i + dir).rem_euclid(n as i32);
            if items[i as usize].1 {
                return i as usize;
            }
        }
        from
    };
    if inp.down {
        st.sel = step_sel(st.sel, 1);
    }
    if inp.up {
        st.sel = step_sel(st.sel, -1);
    }
    let mut chosen = None;
    for (i, (label, enabled)) in items.iter().enumerate() {
        let y = origin.y + i as f32 * step;
        let row = Rect::from_min_size(Pos2::new(origin.x - 16.0 * u, y - step * 0.5), egui::vec2(300.0 * u, step));
        let hover = *enabled && row.contains(Pos2::new(inp.mouse.x, inp.mouse.y));
        if hover && (inp.mouse.x != 0.0 || inp.mouse.y != 0.0) && st.sel != i && inp.mouse_moved() {
            st.sel = i;
        }
        let selected = st.sel == i;
        let col = if !*enabled {
            FAINT
        } else if selected {
            Color32::from_rgb(240, 245, 255)
        } else {
            DIM
        };
        if selected && *enabled {
            let x = origin.x - 4.0 * u;
            p.line_segment([Pos2::new(x - 18.0 * u, y), Pos2::new(x - 6.0 * u, y)], Stroke::new(1.0 * u.max(1.0), EMBER));
            diamond(p, Pos2::new(x - 2.0 * u, y), 2.6 * u, Some(EMBER), EMBER);
        }
        tracked(p, Pos2::new(origin.x + 14.0 * u, y), Align2::LEFT_CENTER, &label.to_uppercase(), FontId::new(14.0 * u, medium()), col, 3.4 * u);
        if hover && inp.click {
            chosen = Some(i);
        }
    }
    if inp.confirm && items.get(st.sel).is_some_and(|i| i.1) {
        chosen = Some(st.sel);
    }
    chosen
}

impl UiInput {
    fn mouse_moved(&self) -> bool {
        self.mouse_pos_changed
    }
}

pub fn draw_title(p: &Painter, m: &Metrics, st: &mut MenuState, story_title: &str, tagline: &str, can_continue: bool, inp: &UiInput, anim: f32) -> Action {
    let u = m.u;
    let mg = m.margin();
    // Darken the left side so type reads over the scene.
    let mut mesh = epaint::Mesh::default();
    let (l, r) = (a(Color32::BLACK, 0.78 * anim), a(Color32::BLACK, 0.0));
    mesh.colored_vertex(Pos2::new(0.0, 0.0), l);
    mesh.colored_vertex(Pos2::new(m.w * 0.62, 0.0), r);
    mesh.colored_vertex(Pos2::new(m.w * 0.62, m.h), r);
    mesh.colored_vertex(Pos2::new(0.0, m.h), l);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(mesh));
    letterbox(p, m, 1.0);

    let y = m.h * 0.30;
    tracked(p, Pos2::new(mg, y - 38.0 * u), Align2::LEFT_CENTER, "A  DREAM  OF  A  WAR", FontId::new(10.5 * u, medium()), a(EMBER, anim), 5.0 * u);
    let title = tracked(p, Pos2::new(mg - 3.0 * u, y + 24.0 * u), Align2::LEFT_CENTER, story_title, FontId::new(76.0 * u, display()), a(Color32::from_rgb(232, 238, 252), anim), 14.0 * u);
    p.line_segment([Pos2::new(mg, y + 84.0 * u), Pos2::new(mg + title.width().min(520.0 * u), y + 84.0 * u)], Stroke::new(1.0f32, a(FAINT, anim)));
    tracked(p, Pos2::new(mg, y + 106.0 * u), Align2::LEFT_CENTER, &tagline.to_uppercase(), FontId::new(10.5 * u, medium()), a(DIM, anim), 2.6 * u);

    let items = [("Continue", can_continue), ("Begin", true), ("Party play", true), ("Saves", true), ("Settings", true), ("Quit", true)];
    let pick = menu(p, m, st, Pos2::new(mg + 4.0 * u, m.h * 0.60), &items, inp);
    tracked(p, Pos2::new(mg, m.h - 26.0 * u - m.h * 0.09), Align2::LEFT_BOTTOM, "THE RIVERBLADE  ·  DEMO", FontId::new(10.0 * u, medium()), FAINT.gamma_multiply(1.5), 2.8 * u);
    tracked(p, Pos2::new(m.w - mg, m.h - 26.0 * u - m.h * 0.09), Align2::RIGHT_BOTTOM, hint("↑ ↓  SELECT      ENTER  CONFIRM", "D-PAD  SELECT      A  CONFIRM"), FontId::new(10.0 * u, medium()), FAINT.gamma_multiply(1.5), 2.8 * u);
    match pick {
        Some(0) => Action::Continue,
        Some(1) => Action::NewGame,
        Some(2) => Action::Party,
        Some(3) => Action::OpenSlots,
        Some(4) => Action::OpenSettings,
        Some(5) => Action::Quit,
        _ => Action::None,
    }
}

pub fn draw_pause(p: &Painter, m: &Metrics, st: &mut MenuState, night: u32, found: u32, inp: &UiInput) -> Action {
    let u = m.u;
    let mg = m.margin();
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, egui::vec2(m.w, m.h)), 0.0, a(INK, 0.72));
    tracked(p, Pos2::new(mg, m.h * 0.24), Align2::LEFT_CENTER, "PAUSED", FontId::new(10.5 * u, medium()), EMBER, 5.0 * u);
    tracked(p, Pos2::new(mg, m.h * 0.24 + 44.0 * u), Align2::LEFT_CENTER, &format!("Night {}", roman(night + 1)), FontId::new(34.0 * u, display()), SILVER, 2.0 * u);
    tracked(p, Pos2::new(mg, m.h * 0.24 + 80.0 * u), Align2::LEFT_CENTER, &format!("{} OF {} ECHOES HEARD", found, crate::regions::REGION_COUNT * 3), FontId::new(10.5 * u, medium()), DIM, 2.6 * u);
    let items = [("Resume", true), ("Wren's map", true), ("Settings", true), ("Save", true), ("Save to slot", true), ("Quit to title", true)];
    match menu(p, m, st, Pos2::new(mg + 4.0 * u, m.h * 0.52), &items, inp) {
        Some(0) => Action::Resume,
        Some(1) => Action::OpenMap,
        Some(2) => Action::OpenSettings,
        Some(3) => Action::Save,
        Some(4) => Action::OpenSlots,
        Some(5) => Action::ToTitle,
        _ => {
            if inp.back {
                Action::Resume
            } else {
                Action::None
            }
        }
    }
}

pub fn draw_settings(p: &Painter, m: &Metrics, st: &mut MenuState, s: &mut Settings, inp: &UiInput, backdrop: bool) -> Action {
    let u = m.u;
    let mg = m.margin();
    if backdrop {
        p.rect_filled(Rect::from_min_size(Pos2::ZERO, egui::vec2(m.w, m.h)), 0.0, a(INK, 0.86));
    } else {
        p.rect_filled(Rect::from_min_size(Pos2::ZERO, egui::vec2(m.w, m.h)), 0.0, a(INK, 0.82));
    }
    tracked(p, Pos2::new(mg, m.h * 0.17), Align2::LEFT_CENTER, "SETTINGS", FontId::new(10.5 * u, medium()), EMBER, 5.0 * u);
    tracked(p, Pos2::new(mg, m.h * 0.17 + 44.0 * u), Align2::LEFT_CENTER, "Preferences", FontId::new(34.0 * u, display()), SILVER, 2.0 * u);

    let rows = 8;
    let top = m.h * 0.36;
    let step = 46.0 * u;
    let colw = (m.w * 0.42).max(420.0 * u);
    let mut changed = false;
    let mut action = Action::None;
    if inp.down {
        st.sel = (st.sel + 1) % rows;
    }
    if inp.up {
        st.sel = (st.sel + rows - 1) % rows;
    }
    for i in 0..rows {
        let y = top + i as f32 * step;
        let row = Rect::from_min_size(Pos2::new(mg - 12.0 * u, y - step * 0.5), egui::vec2(colw + 24.0 * u, step));
        let hover = row.contains(Pos2::new(inp.mouse.x, inp.mouse.y));
        if hover && inp.mouse != Vec2::ZERO && inp.mouse_pos_changed {
            st.sel = i;
        }
        let selected = st.sel == i;
        let col = if selected { Color32::from_rgb(240, 245, 255) } else { DIM };
        let label = ["MOUSE SENSITIVITY", "INVERT LOOK", "FIELD OF VIEW", "PIXEL SIZE", "BLOOM", "VOLUME", "THE LONG NIGHT", "BACK"][i];
        if selected {
            diamond(p, Pos2::new(mg - 14.0 * u, y), 2.6 * u, Some(EMBER), EMBER);
        }
        tracked(p, Pos2::new(mg, y), Align2::LEFT_CENTER, label, FontId::new(12.0 * u, medium()), col, 3.0 * u);
        // Value controls on the right of the column.
        let vx = mg + colw;
        let slider = |p: &Painter, v: f32, lo: f32, hi: f32, text: String| -> Rect {
            let w = 150.0 * u;
            let x0 = vx - w - 70.0 * u;
            p.line_segment([Pos2::new(x0, y), Pos2::new(x0 + w, y)], Stroke::new(1.0f32, FAINT));
            let t = ((v - lo) / (hi - lo)).clamp(0.0, 1.0);
            p.line_segment([Pos2::new(x0, y), Pos2::new(x0 + w * t, y)], Stroke::new(1.0f32, if selected { EMBER } else { DIM }));
            diamond(p, Pos2::new(x0 + w * t, y), 3.6 * u, Some(if selected { EMBER } else { DIM }), if selected { EMBER } else { DIM });
            tracked(p, Pos2::new(vx, y), Align2::RIGHT_CENTER, &text, FontId::new(11.5 * u, medium()), col, 2.0 * u);
            Rect::from_min_max(Pos2::new(x0, y - 14.0 * u), Pos2::new(x0 + w, y + 14.0 * u))
        };
        let mut dir = 0.0f32;
        if selected {
            if inp.left {
                dir = -1.0;
            }
            if inp.right {
                dir = 1.0;
            }
        }
        match i {
            0 => {
                let r = slider(p, s.sensitivity, 0.3, 2.5, format!("{:.1}×", s.sensitivity));
                if hover && inp.click && r.expand(6.0).contains(Pos2::new(inp.mouse.x, inp.mouse.y)) {
                    s.sensitivity = 0.3 + (inp.mouse.x - r.left()) / r.width() * 2.2;
                    changed = true;
                }
                if dir != 0.0 {
                    s.sensitivity += dir * 0.1;
                    changed = true;
                }
            }
            1 => {
                tracked(p, Pos2::new(vx, y), Align2::RIGHT_CENTER, if s.invert_y { "ON" } else { "OFF" }, FontId::new(11.5 * u, medium()), col, 2.0 * u);
                if dir != 0.0 || (hover && inp.click) {
                    s.invert_y = !s.invert_y;
                    changed = true;
                }
            }
            2 => {
                let r = slider(p, s.fov, 46.0, 80.0, format!("{:.0}°", s.fov));
                if hover && inp.click && r.expand(6.0).contains(Pos2::new(inp.mouse.x, inp.mouse.y)) {
                    s.fov = 46.0 + (inp.mouse.x - r.left()) / r.width() * 34.0;
                    changed = true;
                }
                if dir != 0.0 {
                    s.fov += dir * 2.0;
                    changed = true;
                }
            }
            3 => {
                tracked(p, Pos2::new(vx, y), Align2::RIGHT_CENTER, PIXEL_NAMES[s.pixel as usize], FontId::new(11.5 * u, medium()), col, 2.0 * u);
                if dir != 0.0 || (hover && inp.click) {
                    let d = if dir == 0.0 { 1 } else { dir as i32 };
                    s.pixel = (s.pixel as i32 + d).rem_euclid(4) as u8;
                    changed = true;
                }
            }
            4 => {
                tracked(p, Pos2::new(vx, y), Align2::RIGHT_CENTER, if s.bloom { "ON" } else { "OFF" }, FontId::new(11.5 * u, medium()), col, 2.0 * u);
                if dir != 0.0 || (hover && inp.click) {
                    s.bloom = !s.bloom;
                    changed = true;
                }
            }
            5 => {
                let r = slider(p, s.volume, 0.0, 1.0, format!("{:.0}%", s.volume * 100.0));
                if hover && inp.click && r.expand(6.0).contains(Pos2::new(inp.mouse.x, inp.mouse.y)) {
                    s.volume = (inp.mouse.x - r.left()) / r.width();
                    changed = true;
                }
                if dir != 0.0 {
                    s.volume += dir * 0.05;
                    changed = true;
                }
            }
            6 => {
                tracked(p, Pos2::new(vx, y), Align2::RIGHT_CENTER, if s.long_night { "ON" } else { "OFF" }, FontId::new(11.5 * u, medium()), col, 2.0 * u);
                if dir != 0.0 || (hover && inp.click) {
                    s.long_night = !s.long_night;
                    changed = true;
                }
            }
            _ => {
                if (hover && inp.click) || (selected && inp.confirm) {
                    action = Action::Back;
                }
            }
        }
        if i + 1 < rows {
            p.line_segment([Pos2::new(mg, y + step * 0.5), Pos2::new(mg + colw, y + step * 0.5)], Stroke::new(1.0f32, a(FAINT, 0.35)));
        }
    }
    s.clamp();
    tracked(p, Pos2::new(mg, m.h - 36.0 * u), Align2::LEFT_BOTTOM, hint("↑ ↓  SELECT      ← →  ADJUST      ESC  BACK", "D-PAD  SELECT / ADJUST      B  BACK"), FontId::new(10.0 * u, medium()), FAINT.gamma_multiply(1.5), 2.8 * u);
    if inp.back {
        return Action::Back;
    }
    if changed && action == Action::None {
        return Action::Changed;
    }
    action
}

pub struct MapModel<'a> {
    /// 64x64 relief shade 0..1, row-major (z * 64 + x).
    pub relief: &'a [f32],
    pub explored: &'a [bool],
    pub player: Vec2,
    pub player_yaw: f32,
    pub fire: Vec2,
    /// Centre lines of the region's great landmark, drawn like Wren's sketch.
    pub landmark: Vec<(Vec2, Vec2)>,
    pub gate: Option<(Vec2, bool)>,
    pub title: String,
    pub echoes: Vec<(Vec2, bool)>,
    pub river: Vec<Vec2>,
}

pub const MAP_N: usize = 64;

pub fn draw_map(p: &Painter, m: &Metrics, mm: &MapModel, night: u32) {
    let u = m.u;
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, egui::vec2(m.w, m.h)), 0.0, a(INK, 0.9));
    let side = (m.h * 0.74).min(m.w * 0.6);
    let rect = Rect::from_center_size(Pos2::new(m.w * 0.5 + 60.0 * u, m.h * 0.54), egui::vec2(side, side));
    let cell = side / MAP_N as f32;
    for z in 0..MAP_N {
        for x in 0..MAP_N {
            let i = z * MAP_N + x;
            if !mm.explored[i] {
                continue;
            }
            let v = mm.relief[i];
            let c = Color32::from_rgb((20.0 + 60.0 * v) as u8, (28.0 + 74.0 * v) as u8, (46.0 + 96.0 * v) as u8);
            let r = Rect::from_min_size(Pos2::new(rect.left() + x as f32 * cell, rect.top() + z as f32 * cell), egui::vec2(cell + 0.6, cell + 0.6));
            p.rect_filled(r, 0.0, c);
            // Hatching in the darker shade, like a pen sketch.
            if v < 0.34 && (x + z) % 2 == 0 {
                p.line_segment([r.left_bottom(), r.right_top()], Stroke::new(1.0f32, a(Color32::BLACK, 0.25)));
            }
        }
    }
    p.rect_stroke(rect, 0.0, Stroke::new(1.0f32, FAINT));
    let to_screen = |v: Vec2| Pos2::new(rect.left() + (v.x / 512.0 + 0.5) * side, rect.top() + (v.y / 512.0 + 0.5) * side);
    // The dry river.
    let pts: Vec<Pos2> = mm.river.iter().map(|&v| to_screen(v)).collect();
    if pts.len() > 1 {
        p.add(egui::Shape::line(pts, Stroke::new(1.0f32, a(DIM, 0.5))));
    }
    // The landmark, as Wren drew it.
    for (a0, a1) in &mm.landmark {
        p.line_segment([to_screen(*a0), to_screen(*a1)], Stroke::new(2.0 * u.max(1.0), a(SILVER, 0.8)));
        let dir = (*a1 - *a0).normalize_or_zero();
        let g = to_screen(*a0 + dir * 28.0);
        let n = Vec2::new(-dir.y, dir.x);
        p.line_segment([Pos2::new(g.x - n.x * 6.0 * u, g.y - n.y * 6.0 * u), Pos2::new(g.x + n.x * 6.0 * u, g.y + n.y * 6.0 * u)], Stroke::new(2.0 * u.max(1.0), a(SILVER, 0.8)));
    }
    if let Some((g, open)) = mm.gate {
        let c = to_screen(g);
        let col = if open { EMBER } else { FAINT };
        p.rect_stroke(Rect::from_center_size(c, egui::vec2(10.0 * u, 10.0 * u)), 0.0, Stroke::new(1.0f32, col));
        tracked(p, c + egui::vec2(12.0 * u, 0.0), Align2::LEFT_CENTER, "GATE", FontId::new(9.5 * u, medium()), col, 2.0 * u);
    }
    // Camp and echoes.
    diamond(p, to_screen(mm.fire), 4.0 * u, Some(EMBER), EMBER);
    tracked(p, to_screen(mm.fire) + egui::vec2(10.0 * u, 0.0), Align2::LEFT_CENTER, "CAMP", FontId::new(9.5 * u, medium()), EMBER, 2.0 * u);
    for (pos, got) in &mm.echoes {
        let c = to_screen(*pos);
        diamond(p, c, 4.5 * u, got.then_some(SILVER), if *got { SILVER } else { DIM });
        if !got {
            tracked(p, c, Align2::CENTER_CENTER, "?", FontId::new(8.5 * u, medium()), DIM, 0.0);
        }
    }
    // You.
    let c = to_screen(mm.player);
    let (s, co) = mm.player_yaw.sin_cos();
    let tri = |ang: f32, r: f32| Pos2::new(c.x + (-(ang + mm.player_yaw).sin()) * r, c.y + (-(ang + mm.player_yaw).cos()) * r);
    let _ = (s, co);
    p.add(egui::Shape::convex_polygon(vec![tri(0.0, 7.0 * u), tri(2.5, 5.0 * u), tri(-2.5, 5.0 * u)], Color32::WHITE, Stroke::NONE));
    // Heading.
    let mg = m.margin();
    tracked(p, Pos2::new(mg, m.h * 0.24), Align2::LEFT_CENTER, "WREN'S MAP", FontId::new(10.5 * u, medium()), EMBER, 5.0 * u);
    tracked(p, Pos2::new(mg, m.h * 0.24 + 44.0 * u), Align2::LEFT_CENTER, &mm.title, FontId::new(34.0 * u, display()), SILVER, 2.0 * u);
    tracked(p, Pos2::new(mg, m.h * 0.24 + 80.0 * u), Align2::LEFT_CENTER, &format!("NIGHT {}", roman(night + 1)), FontId::new(10.5 * u, medium()), DIM, 2.6 * u);
    tracked(p, Pos2::new(mg, m.h - 36.0 * u), Align2::LEFT_BOTTOM, hint("M  OR  ESC  CLOSE", "B  OR  BACK  CLOSE"), FontId::new(10.0 * u, medium()), FAINT.gamma_multiply(1.5), 2.8 * u);
}

pub fn draw_end(p: &Painter, m: &Metrics, kicker: &str, lines: &[String], found: u32, of: u32, nights: u32, walked: f32, t: f32) -> bool {
    let u = m.u;
    let alpha = (t / 2.0).clamp(0.0, 1.0);
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, egui::vec2(m.w, m.h)), 0.0, a(Color32::BLACK, 0.96 * alpha));
    let c = Pos2::new(m.w * 0.5, m.h * 0.34);
    tracked(p, c, Align2::CENTER_CENTER, kicker, FontId::new(11.0 * u, medium()), a(EMBER, alpha), 5.0 * u);
    for (i, l) in lines.iter().enumerate() {
        let k = ((t - 1.5 - i as f32 * 1.2) / 1.0).clamp(0.0, 1.0);
        tracked(p, Pos2::new(c.x, c.y + 56.0 * u + i as f32 * 36.0 * u), Align2::CENTER_CENTER, l, FontId::new(20.0 * u, display()), a(SILVER, k), 0.4 * u);
    }
    let k = ((t - 4.0) / 1.5).clamp(0.0, 1.0);
    let y = m.h * 0.68;
    p.line_segment([Pos2::new(c.x - 120.0 * u, y - 30.0 * u), Pos2::new(c.x + 120.0 * u, y - 30.0 * u)], Stroke::new(1.0f32, a(FAINT, k)));
    let stat = |x: f32, label: &str, value: String| {
        tracked(p, Pos2::new(x, y), Align2::CENTER_CENTER, &value, FontId::new(26.0 * u, display()), a(SILVER, k), 1.0 * u);
        tracked(p, Pos2::new(x, y + 28.0 * u), Align2::CENTER_CENTER, label, FontId::new(9.5 * u, medium()), a(DIM, k), 2.6 * u);
    };
    stat(c.x - 150.0 * u, "ECHOES", format!("{found} / {of}"));
    stat(c.x, "NIGHTS", format!("{}", nights + 1));
    stat(c.x + 150.0 * u, "WALKED", format!("{:.0} m", walked));
    let blink = 0.5 + 0.5 * (t * 2.2).sin();
    tracked(p, Pos2::new(c.x, m.h - 70.0 * u), Align2::CENTER_CENTER, "ENTER  ·  RETURN TO TITLE", FontId::new(10.0 * u, medium()), a(DIM, k * (0.5 + 0.5 * blink)), 3.0 * u);
    t > 4.5
}

/// The journal: what you have found, one region per page.
pub fn draw_journal(p: &Painter, m: &Metrics, region_name: &str, page: usize, pages: usize, entries: &[(&str, &str, bool)], seen: usize, total: usize) {
    let u = m.u;
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, egui::vec2(m.w, m.h)), 0.0, a(INK, 0.93));
    let mg = m.margin();
    tracked(p, Pos2::new(mg, m.h * 0.14), Align2::LEFT_CENTER, "JOURNAL", FontId::new(10.5 * u, medium()), EMBER, 5.0 * u);
    tracked(p, Pos2::new(mg, m.h * 0.14 + 44.0 * u), Align2::LEFT_CENTER, region_name, FontId::new(34.0 * u, display()), SILVER, 2.0 * u);
    tracked(p, Pos2::new(mg, m.h * 0.14 + 80.0 * u), Align2::LEFT_CENTER, &format!("FOUND  {seen} / {total}"), FontId::new(10.5 * u, medium()), DIM, 2.6 * u);
    // Page dots.
    for i in 0..pages {
        let c = Pos2::new(mg + i as f32 * 18.0 * u, m.h * 0.14 + 112.0 * u);
        p.circle_filled(c, 3.0 * u, if i == page { EMBER } else { a(FAINT, 0.9) });
    }
    let col_w = (m.w - mg * 2.0).min(900.0 * u);
    let x = mg;
    let mut y = m.h * 0.14 + 160.0 * u;
    for (title, text, found) in entries {
        p.line_segment([Pos2::new(x, y - 14.0 * u), Pos2::new(x + col_w, y - 14.0 * u)], Stroke::new(1.0f32, a(FAINT, 0.6)));
        if *found {
            tracked(p, Pos2::new(x, y), Align2::LEFT_CENTER, &title.to_uppercase(), FontId::new(10.0 * u, medium()), SILVER, 2.4 * u);
            let font = FontId::new(14.0 * u, FontFamily::Proportional);
            let rows = wrap(p, text, &font, col_w);
            for (i, r) in rows.iter().enumerate() {
                p.text(Pos2::new(x, y + 20.0 * u + i as f32 * 20.0 * u), Align2::LEFT_CENTER, r, font.clone(), a(DIM, 0.95));
            }
            y += (34.0 + rows.len() as f32 * 20.0) * u;
        } else {
            tracked(p, Pos2::new(x, y), Align2::LEFT_CENTER, "NOT YET FOUND", FontId::new(10.0 * u, medium()), a(FAINT, 1.0), 2.4 * u);
            y += 34.0 * u;
        }
    }
    tracked(p, Pos2::new(mg, m.h - 36.0 * u), Align2::LEFT_BOTTOM, hint("A  D  CHANGE PAGE      J  OR  ESC  CLOSE", "LB  RB  CHANGE PAGE      B  OR  Y  CLOSE"), FontId::new(10.0 * u, medium()), FAINT.gamma_multiply(1.5), 2.8 * u);
}


// ----- save slots -----------------------------------------------------------

pub struct SlotRow {
    pub slot: u32,
    /// `None` for an empty slot.
    pub label: Option<String>,
    pub ago: String,
    /// The slot the running game saves to.
    pub current: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SlotsOut {
    None,
    Back,
    /// Load this slot.
    Load(u32),
    /// Begin a new game in this (empty) slot.
    New(u32),
    /// Save the running game here.
    Save(u32),
    Delete(u32),
}

/// The slot picker. `saving` = opened from the pause menu (confirm writes the game here).
/// `armed` is the slot waiting for a second press to overwrite (or delete, if the bool is true).
pub fn draw_slots(p: &Painter, m: &Metrics, st: &mut MenuState, rows: &[SlotRow], saving: bool, armed: &mut Option<(u32, bool)>, inp: &UiInput) -> SlotsOut {
    let u = m.u;
    let mg = m.margin();
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, egui::vec2(m.w, m.h)), 0.0, a(INK, 0.86));
    tracked(p, Pos2::new(mg, m.h * 0.17), Align2::LEFT_CENTER, if saving { "SAVE TO" } else { "SAVES" }, FontId::new(10.5 * u, medium()), EMBER, 5.0 * u);
    tracked(p, Pos2::new(mg, m.h * 0.17 + 44.0 * u), Align2::LEFT_CENTER, if saving { "Choose a slot" } else { "Your journeys" }, FontId::new(34.0 * u, display()), SILVER, 2.0 * u);
    let n = rows.len();
    if n == 0 {
        return if inp.back { SlotsOut::Back } else { SlotsOut::None };
    }
    if inp.down {
        st.sel = (st.sel + 1) % n;
        *armed = None;
    }
    if inp.up {
        st.sel = (st.sel + n - 1) % n;
        *armed = None;
    }
    st.sel = st.sel.min(n - 1);
    let top = m.h * 0.38;
    let step = 78.0 * u;
    let w = (m.w * 0.5).clamp(420.0 * u, 640.0 * u);
    let mut out = SlotsOut::None;
    for (i, r) in rows.iter().enumerate() {
        let y = top + i as f32 * step;
        let card = Rect::from_min_size(Pos2::new(mg, y - 28.0 * u), egui::vec2(w, 62.0 * u));
        let hover = card.contains(Pos2::new(inp.mouse.x, inp.mouse.y));
        if hover && inp.mouse_moved() && st.sel != i {
            st.sel = i;
            *armed = None;
        }
        let sel = st.sel == i;
        p.rect_filled(card, 3.0 * u, a(if sel { EMBER } else { Color32::WHITE }, if sel { 0.06 } else { 0.02 }));
        if sel {
            p.line_segment([card.left_top(), card.left_bottom()], Stroke::new(1.5f32, EMBER));
        }
        tracked(p, Pos2::new(card.left() + 18.0 * u, card.top() + 14.0 * u), Align2::LEFT_CENTER, &format!("SLOT {}{}", r.slot, if r.current { "   ·   CURRENT" } else { "" }), FontId::new(9.5 * u, medium()), if sel { EMBER } else { DIM }, 2.8 * u);
        match &r.label {
            Some(l) => {
                shadowed(p, Pos2::new(card.left() + 18.0 * u, card.top() + 34.0 * u), Align2::LEFT_CENTER, l, FontId::new(16.0 * u, FontFamily::Proportional), if sel { SILVER } else { DIM }, 0.2 * u, 1.0);
                tracked(p, Pos2::new(card.right() - 16.0 * u, card.top() + 14.0 * u), Align2::RIGHT_CENTER, &r.ago.to_uppercase(), FontId::new(9.5 * u, medium()), DIM, 2.2 * u);
            }
            None => {
                shadowed(p, Pos2::new(card.left() + 18.0 * u, card.top() + 34.0 * u), Align2::LEFT_CENTER, if saving { "Empty" } else { "Empty. Begin a new journey here." }, FontId::new(16.0 * u, FontFamily::Proportional), FAINT.gamma_multiply(1.8), 0.2 * u, 1.0);
            }
        }
        if sel {
            let hint_text = match (armed.as_ref().filter(|a| a.0 == r.slot), &r.label, saving) {
                (Some((_, true)), _, _) => "PRESS DELETE AGAIN TO ERASE THIS SAVE".to_string(),
                (Some((_, false)), _, _) => "PRESS AGAIN TO OVERWRITE".to_string(),
                (None, Some(_), false) => hint("ENTER  ·  LOAD        DEL  ·  ERASE        ESC  ·  BACK", "A  ·  LOAD        X  ·  ERASE        B  ·  BACK").to_string(),
                (None, None, false) => hint("ENTER  ·  BEGIN HERE        ESC  ·  BACK", "A  ·  BEGIN HERE        B  ·  BACK").to_string(),
                (None, Some(_), true) => hint("ENTER  ·  OVERWRITE        ESC  ·  BACK", "A  ·  OVERWRITE        B  ·  BACK").to_string(),
                (None, None, true) => hint("ENTER  ·  SAVE HERE        ESC  ·  BACK", "A  ·  SAVE HERE        B  ·  BACK").to_string(),
            };
            tracked(p, Pos2::new(mg, m.h - 36.0 * u), Align2::LEFT_BOTTOM, &hint_text, FontId::new(10.0 * u, medium()), FAINT.gamma_multiply(1.5), 2.8 * u);
        }
        let activated = (sel && inp.confirm) || (hover && inp.click);
        if activated {
            st.sel = i;
            let filled = r.label.is_some();
            if saving {
                if filled && armed.map_or(true, |a| a.0 != r.slot || a.1) {
                    *armed = Some((r.slot, false));
                } else {
                    *armed = None;
                    out = SlotsOut::Save(r.slot);
                }
            } else if filled {
                out = SlotsOut::Load(r.slot);
            } else {
                out = SlotsOut::New(r.slot);
            }
        }
        if sel && inp.alt && r.label.is_some() {
            if armed.map_or(false, |a| a.0 == r.slot && a.1) {
                *armed = None;
                out = SlotsOut::Delete(r.slot);
            } else {
                *armed = Some((r.slot, true));
            }
        }
    }
    if inp.back {
        *armed = None;
        out = SlotsOut::Back;
    }
    out
}
