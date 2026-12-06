//! UNDELIVERED's interface. Drawn entirely with hairlines, tracked small caps
//! and one type family (Inter), on top of the 3D scene: no panels, no
//! default widgets. Colours and spacing live in one place so it stays
//! consistent.

use dust_engine::glam::Vec2;
use dust_engine::ui::egui::{self, epaint, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Painter, Pos2, Rect, Stroke};

use crate::settings::Settings;
use crate::sim::{self, Phase, Sim, Target, Hold};

pub const INK: Color32 = Color32::from_rgb(3, 5, 12);
pub const SILVER: Color32 = Color32::from_rgb(236, 246, 255);
pub const DIM: Color32 = Color32::from_rgb(120, 160, 205);
pub const FAINT: Color32 = Color32::from_rgb(44, 68, 104);
pub const EMBER: Color32 = Color32::from_rgb(255, 179, 71);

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
    /// Open the save slots (from the title or the pause menu).
    OpenSlots,
    OpenSatchel,
    Resume,
    OpenSettings,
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

    let rows = 7;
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
        let label = ["MOUSE SENSITIVITY", "INVERT LOOK", "FIELD OF VIEW", "BLOOM", "VOLUME", "GENTLER COLD", "BACK"][i];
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
                tracked(p, Pos2::new(vx, y), Align2::RIGHT_CENTER, if s.bloom { "ON" } else { "OFF" }, FontId::new(11.5 * u, medium()), col, 2.0 * u);
                if dir != 0.0 || (hover && inp.click) {
                    s.bloom = !s.bloom;
                    changed = true;
                }
            }
            4 => {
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
            5 => {
                tracked(p, Pos2::new(vx, y), Align2::RIGHT_CENTER, if s.slow { "ON" } else { "OFF" }, FontId::new(11.5 * u, medium()), col, 2.0 * u);
                if dir != 0.0 || (hover && inp.click) {
                    s.slow = !s.slow;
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

fn rgb(c: [f32; 3]) -> Color32 {
    Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8)
}

/// What the interact key will do right now, from the sim's current target.
pub fn prompt_for(s: &Sim) -> Option<String> {
    let t = s.target?;
    Some(match t {
        Target::Door(i) => format!("Knock at {}", s.world.doors[i].name),
        Target::Hearth(_) => "Rest at the hearth".to_string(),
        Target::Rule(_) => "Read the post".to_string(),
        Target::Cairn(_) => "Look at the cairn".to_string(),
        Target::Note(_) => "Look closer".to_string(),
        Target::Drop(_) => "Pick up".to_string(),
    })
}

fn bar(p: &Painter, u: f32, at: Pos2, w: f32, v: f32, fill: Color32, label: &str, warn: bool, t: f32) {
    let h = 9.0 * u;
    let r = Rect::from_min_size(at, egui::vec2(w, h));
    p.rect_filled(r, 0.0, a(Color32::BLACK, 0.85));
    let fw = (w - 2.0) * v.clamp(0.0, 1.0);
    let col = if warn && (t * 6.0).sin() > 0.0 { Color32::from_rgb(255, 90, 60) } else { fill };
    p.rect_filled(Rect::from_min_size(at + egui::vec2(1.0, 1.0), egui::vec2(fw, h - 2.0)), 0.0, col);
    p.rect_stroke(r, 0.0, Stroke::new(1.0f32, a(fill, 0.8)));
    tracked(p, at + egui::vec2(w + 8.0 * u, h * 0.5), Align2::LEFT_CENTER, label, FontId::new(9.5 * u, medium()), DIM, 2.4 * u);
}

pub fn draw_hud(p: &Painter, m: &Metrics, s: &Sim, prompt: Option<&str>, banner: Option<(&str, &str, f32)>, fade: f32) {
    let u = m.u;
    let mg = 22.0 * u;
    if s.phase == Phase::Play && s.dialogue.is_none() {
        // Status, top left (on a dark plate so it reads over snow).
        p.rect_filled(Rect::from_min_size(Pos2::new(mg - 10.0 * u, mg - 10.0 * u), egui::vec2(330.0 * u, 62.0 * u)), 0.0, a(Color32::BLACK, 0.72));
        p.rect_filled(Rect::from_min_size(Pos2::new(m.w - mg - 330.0 * u, mg - 10.0 * u), egui::vec2(340.0 * u, 70.0 * u)), 0.0, a(Color32::BLACK, 0.72));
        let cold = Color32::from_rgb(120, 190, 255);
        bar(p, u, Pos2::new(mg, mg), 150.0 * u, s.warmth, cold, "WARMTH", s.warmth < 0.25, s.time);
        bar(p, u, Pos2::new(mg, mg + 16.0 * u), 150.0 * u, s.oil, EMBER, if s.lantern_on { "OIL  LIT" } else { "OIL" }, s.oil < 0.12 && s.lantern_on, s.time);
        let inv = format!("KINDLING {}    FLASKS {}    LETTERS {}", s.kindling, s.flasks, s.held().len());
        tracked(p, Pos2::new(mg, mg + 38.0 * u), Align2::LEFT_CENTER, &inv, FontId::new(9.5 * u, medium()), SILVER, 2.4 * u);
        // Clock and leg, top right.
        tracked(p, Pos2::new(m.w - mg, mg + 2.0 * u), Align2::RIGHT_CENTER, &sim::clock_text(s.hour), FontId::new(22.0 * u, display()), SILVER, 3.0 * u);
        tracked(p, Pos2::new(m.w - mg, mg + 26.0 * u), Align2::RIGHT_CENTER, &s.leg_name().to_uppercase(), FontId::new(9.5 * u, medium()), DIM, 3.0 * u);
        let obj = s.objective();
        if !obj.is_empty() {
            tracked(p, Pos2::new(m.w - mg, mg + 44.0 * u), Align2::RIGHT_CENTER, &obj.to_uppercase(), FontId::new(9.5 * u, medium()), EMBER, 2.4 * u);
        }
        if s.storm > 0.25 {
            let t = if s.hunkering { "HUNKERED DOWN" } else { "WHITEOUT  ·  HOLD C TO HUNKER" };
            tracked(p, Pos2::new(m.w * 0.5, mg + 2.0 * u), Align2::CENTER_CENTER, t, FontId::new(10.0 * u, medium()), Color32::from_rgb(200, 225, 255), 3.0 * u);
        }
        if let Some(pr) = prompt {
            let k = if pad() { "A" } else { "E" };
            let y = m.h * 0.72;
            let r = Rect::from_center_size(Pos2::new(m.w * 0.5, y), egui::vec2(300.0 * u, 30.0 * u));
            p.rect_filled(r, 0.0, a(Color32::BLACK, 0.8));
            p.rect_stroke(r, 0.0, Stroke::new(1.0f32, EMBER));
            tracked(p, r.center(), Align2::CENTER_CENTER, &format!("[{}]  {}", k, pr.to_uppercase()), FontId::new(11.5 * u, medium()), EMBER, 2.6 * u);
        }
        if let Some(g) = s.guide_text() {
            let g = if pad() { g.replace("mouse", "right stick").replace("WASD", "left stick") } else { g.to_string() };
            let font = FontId::new(13.0 * u, FontFamily::Proportional);
            let rows = wrap(p, &g, &font, 520.0 * u);
            let h = rows.len() as f32 * 20.0 * u + 18.0 * u;
            let r = Rect::from_center_size(Pos2::new(m.w * 0.5, m.h - 100.0 * u), egui::vec2(560.0 * u, h));
            p.rect_filled(r, 0.0, a(Color32::BLACK, 0.82));
            p.rect_stroke(r, 0.0, Stroke::new(1.0f32, FAINT.gamma_multiply(1.8)));
            for (i, row) in rows.iter().enumerate() {
                p.text(Pos2::new(r.left() + 14.0 * u, r.top() + 9.0 * u + i as f32 * 20.0 * u), Align2::LEFT_TOP, row, font.clone(), SILVER);
            }
            tracked(p, Pos2::new(r.right() - 6.0 * u, r.bottom() + 12.0 * u), Align2::RIGHT_CENTER, hint("BACKSPACE  ·  SKIP TUTORIAL", "BACK  ·  SKIP TUTORIAL"), FontId::new(8.5 * u, medium()), FAINT.gamma_multiply(1.8), 2.0 * u);
        }
        if let Some((who, text, left)) = &s.subtitle {
            let alpha = (*left / 0.6).clamp(0.0, 1.0);
            let font = FontId::new(15.0 * u, FontFamily::Proportional);
            let rows = wrap(p, text, &font, 640.0 * u);
            let h = rows.len() as f32 * 22.0 * u + 36.0 * u;
            let r = Rect::from_center_size(Pos2::new(m.w * 0.5, m.h - 150.0 * u - h * 0.5 + 40.0 * u), egui::vec2(680.0 * u, h));
            p.rect_filled(r, 0.0, a(Color32::BLACK, 0.86 * alpha));
            p.rect_stroke(r, 0.0, Stroke::new(1.0f32, a(EMBER, 0.7 * alpha)));
            tracked(p, Pos2::new(r.left() + 14.0 * u, r.top() + 14.0 * u), Align2::LEFT_CENTER, who, FontId::new(9.5 * u, medium()), a(EMBER, alpha), 3.0 * u);
            for (i, row) in rows.iter().enumerate() {
                p.text(Pos2::new(r.left() + 14.0 * u, r.top() + 28.0 * u + i as f32 * 22.0 * u), Align2::LEFT_TOP, row, font.clone(), a(SILVER, alpha));
            }
        }
        tracked(p, Pos2::new(mg, m.h - mg), Align2::LEFT_BOTTOM, hint("L  LANTERN    G  FIRE    F  FLARE    TAB  SATCHEL    R  FLASK    C  HUNKER", "X  LANTERN    LB  FIRE    RB  FLARE    Y  SATCHEL    B  FLASK    LT  HUNKER"), FontId::new(8.5 * u, medium()), FAINT.gamma_multiply(1.7), 2.2 * u);
    }
    if let Some((k, t, al)) = banner {
        let y = m.h * 0.3;
        if !k.is_empty() {
            tracked(p, Pos2::new(m.w * 0.5, y - 30.0 * u), Align2::CENTER_CENTER, k, FontId::new(10.0 * u, medium()), a(EMBER, al), 5.0 * u);
        }
        shadowed(p, Pos2::new(m.w * 0.5, y), Align2::CENTER_CENTER, t, FontId::new(40.0 * u, display()), a(SILVER, al), 8.0 * u, 2.0);
    }
    if s.flash > 0.0 {
        p.rect_filled(Rect::from_min_size(Pos2::ZERO, egui::vec2(m.w, m.h)), 0.0, a(Color32::from_rgb(220, 235, 255), s.flash * 0.5));
    }
    if fade > 0.0 {
        p.rect_filled(Rect::from_min_size(Pos2::ZERO, egui::vec2(m.w, m.h)), 0.0, a(Color32::BLACK, fade));
    }
}

pub fn draw_title(p: &Painter, m: &Metrics, st: &mut MenuState, can_continue: bool, inp: &UiInput, anim: f32) -> Action {
    let u = m.u;
    let mg = m.margin();
    let mut mesh = epaint::Mesh::default();
    let (l, r) = (a(Color32::BLACK, 0.86 * anim), a(Color32::BLACK, 0.0));
    mesh.colored_vertex(Pos2::new(0.0, 0.0), l);
    mesh.colored_vertex(Pos2::new(m.w * 0.62, 0.0), r);
    mesh.colored_vertex(Pos2::new(m.w * 0.62, m.h), r);
    mesh.colored_vertex(Pos2::new(0.0, m.h), l);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(mesh));
    let y = m.h * 0.24;
    tracked(p, Pos2::new(mg, y - 38.0 * u), Align2::LEFT_CENTER, "A  MAIL  CARRIER  AND  THE  KETTLE  WOOD", FontId::new(10.5 * u, medium()), a(EMBER, anim), 5.0 * u);
    let title = tracked(p, Pos2::new(mg - 3.0 * u, y + 24.0 * u), Align2::LEFT_CENTER, "UNDELIVERED", FontId::new(64.0 * u, display()), a(SILVER, anim), 10.0 * u);
    p.line_segment([Pos2::new(mg, y + 78.0 * u), Pos2::new(mg + title.width().min(560.0 * u), y + 78.0 * u)], Stroke::new(1.0f32, a(EMBER, anim)));
    tracked(p, Pos2::new(mg, y + 100.0 * u), Align2::LEFT_CENTER, "EIGHT LETTERS.  ONE WINTER.  THIRTY YEARS LATE.", FontId::new(10.5 * u, medium()), a(DIM, anim), 2.6 * u);
    let items = [("Continue", can_continue), ("Begin", true), ("Saves", true), ("Settings", true), ("Quit", true)];
    let pick = menu(p, m, st, Pos2::new(mg + 4.0 * u, m.h * 0.5), &items, inp);
    tracked(p, Pos2::new(m.w - mg, m.h - 26.0 * u), Align2::RIGHT_BOTTOM, hint("↑ ↓  SELECT      ENTER  CONFIRM", "D-PAD  SELECT      A  CONFIRM"), FontId::new(10.0 * u, medium()), FAINT.gamma_multiply(1.6), 2.8 * u);
    match pick {
        Some(0) => Action::Continue,
        Some(1) => Action::NewGame,
        Some(2) => Action::OpenSlots,
        Some(3) => Action::OpenSettings,
        Some(4) => Action::Quit,
        _ => Action::None,
    }
}

pub fn draw_pause(p: &Painter, m: &Metrics, st: &mut MenuState, s: &Sim, inp: &UiInput) -> Action {
    let u = m.u;
    let mg = m.margin();
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, egui::vec2(m.w, m.h)), 0.0, a(INK, 0.8));
    tracked(p, Pos2::new(mg, m.h * 0.24), Align2::LEFT_CENTER, "PAUSED", FontId::new(10.5 * u, medium()), EMBER, 5.0 * u);
    tracked(p, Pos2::new(mg, m.h * 0.24 + 44.0 * u), Align2::LEFT_CENTER, s.leg_name(), FontId::new(34.0 * u, display()), SILVER, 2.0 * u);
    tracked(p, Pos2::new(mg, m.h * 0.24 + 80.0 * u), Align2::LEFT_CENTER, &format!("{} DELIVERED   ·   {} BURNED   ·   {}", s.delivered, s.burned, sim::clock_text(s.hour)), FontId::new(10.5 * u, medium()), DIM, 2.6 * u);
    let items = [("Resume", true), ("Satchel", true), ("Settings", true), ("Save", true), ("Save to slot", true), ("Quit to title", true)];
    match menu(p, m, st, Pos2::new(mg + 4.0 * u, m.h * 0.52), &items, inp) {
        Some(0) => Action::Resume,
        Some(1) => Action::OpenSatchel,
        Some(2) => Action::OpenSettings,
        Some(3) => Action::Save,
        Some(4) => Action::OpenSlots,
        Some(5) => Action::ToTitle,
        _ => if inp.back { Action::Resume } else { Action::None },
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SatchelOut {
    None,
    Close,
    Burn(usize),
    Flask,
}

/// The satchel: every letter still in the bag, readable, burnable by a fire.
pub fn draw_satchel(p: &Painter, m: &Metrics, s: &Sim, cursor: &mut usize, inp: &UiInput) -> SatchelOut {
    let u = m.u;
    let mg = m.margin();
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, egui::vec2(m.w, m.h)), 0.0, a(INK, 0.92));
    tracked(p, Pos2::new(mg, m.h * 0.12), Align2::LEFT_CENTER, "SATCHEL", FontId::new(10.5 * u, medium()), EMBER, 5.0 * u);
    let held = s.held();
    tracked(p, Pos2::new(mg, m.h * 0.12 + 36.0 * u), Align2::LEFT_CENTER, &format!("{} letters", held.len()), FontId::new(30.0 * u, display()), SILVER, 2.0 * u);
    let mut out = SatchelOut::None;
    if held.is_empty() {
        tracked(p, Pos2::new(mg, m.h * 0.4), Align2::LEFT_CENTER, "THE BAG IS EMPTY", FontId::new(12.0 * u, medium()), DIM, 3.0 * u);
    } else {
        *cursor = (*cursor).min(held.len() - 1);
        if inp.down {
            *cursor = (*cursor + 1) % held.len();
        }
        if inp.up {
            *cursor = (*cursor + held.len() - 1) % held.len();
        }
        let top = m.h * 0.3;
        for (row, &e) in held.iter().enumerate() {
            let (title, from) = s.entry_title(e);
            let y = top + row as f32 * 40.0 * u;
            let sel = row == *cursor;
            let rr = Rect::from_min_size(Pos2::new(mg - 8.0 * u, y - 18.0 * u), egui::vec2(330.0 * u, 36.0 * u));
            if rr.contains(Pos2::new(inp.mouse.x, inp.mouse.y)) && inp.mouse_pos_changed {
                *cursor = row;
            }
            if sel {
                p.rect_stroke(rr, 0.0, Stroke::new(1.0f32, EMBER));
            }
            tracked(p, Pos2::new(mg + 6.0 * u, y - 5.0 * u), Align2::LEFT_CENTER, &title.to_uppercase(), FontId::new(10.5 * u, medium()), if sel { SILVER } else { DIM }, 2.2 * u);
            tracked(p, Pos2::new(mg + 6.0 * u, y + 9.0 * u), Align2::LEFT_CENTER, &from.to_uppercase(), FontId::new(8.0 * u, medium()), FAINT.gamma_multiply(1.8), 1.8 * u);
            if s.entries[e].read {
                p.text(Pos2::new(rr.right() - 10.0 * u, y), Align2::RIGHT_CENTER, "read", FontId::new(10.0 * u, FontFamily::Proportional), FAINT.gamma_multiply(1.8));
            }
        }
        let e = held[*cursor];
        let x0 = mg + 380.0 * u;
        let colw = (m.w - x0 - mg).max(240.0 * u);
        let font = FontId::new(17.0 * u, display());
        let (title, from) = s.entry_title(e);
        tracked(p, Pos2::new(x0, top - 6.0 * u), Align2::LEFT_CENTER, &title, FontId::new(22.0 * u, display()), SILVER, 1.4 * u);
        tracked(p, Pos2::new(x0, top + 18.0 * u), Align2::LEFT_CENTER, &from.to_uppercase(), FontId::new(9.0 * u, medium()), DIM, 2.4 * u);
        let rows = wrap(p, &s.entry_text(e), &font, colw);
        for (i, r) in rows.iter().enumerate() {
            p.text(Pos2::new(x0, top + 50.0 * u + i as f32 * 27.0 * u), Align2::LEFT_TOP, r, font.clone(), a(SILVER, 0.92));
        }
        let can_burn = s.near_warmth(s.player.pos);
        let note = if can_burn { hint("B  ·  BURN THIS LETTER  (+WARMTH, A DEBT LATER)", "X  ·  BURN THIS LETTER  (+WARMTH, A DEBT LATER)") } else { "STAND BY A FIRE OR HEARTH TO BURN A LETTER" };
        tracked(p, Pos2::new(x0, m.h - 70.0 * u), Align2::LEFT_CENTER, note, FontId::new(9.5 * u, medium()), if can_burn { Color32::from_rgb(255, 120, 70) } else { FAINT.gamma_multiply(1.8) }, 2.4 * u);
        if can_burn && inp.alt {
            out = SatchelOut::Burn(e);
        }
    }
    tracked(p, Pos2::new(mg, m.h - 36.0 * u), Align2::LEFT_BOTTOM, hint("↑ ↓  SELECT      R  DRINK FLASK      TAB  CLOSE", "D-PAD  SELECT      B  FLASK      Y  CLOSE"), FontId::new(10.0 * u, medium()), FAINT.gamma_multiply(1.6), 2.8 * u);
    if inp.back {
        return SatchelOut::Close;
    }
    out
}

pub fn draw_end(p: &Painter, m: &Metrics, title: &str, lines: &[String], s: &Sim, t: f32) -> bool {
    let u = m.u;
    let mg = m.margin();
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, egui::vec2(m.w, m.h)), 0.0, a(INK, 0.96));
    let k = (t / 1.2).clamp(0.0, 1.0);
    tracked(p, Pos2::new(mg, m.h * 0.16), Align2::LEFT_CENTER, "THE POST  ·  ENDING", FontId::new(10.5 * u, medium()), a(EMBER, k), 5.0 * u);
    tracked(p, Pos2::new(mg, m.h * 0.16 + 52.0 * u), Align2::LEFT_CENTER, &title.to_uppercase(), FontId::new(42.0 * u, display()), a(SILVER, k), 7.0 * u);
    let font = FontId::new(18.0 * u, display());
    let w = (m.w - 2.0 * mg).min(760.0 * u);
    let mut y = m.h * 0.34;
    for (i, l) in lines.iter().enumerate() {
        let al = ((t - 1.0 - i as f32 * 1.4) / 1.2).clamp(0.0, 1.0);
        for r in wrap(p, l, &font, w) {
            p.text(Pos2::new(mg, y), Align2::LEFT_TOP, r, font.clone(), a(SILVER, al));
            y += 28.0 * u;
        }
        y += 12.0 * u;
    }
    let ready = t > 2.0 + lines.len() as f32 * 1.4;
    let stats = format!("{} DELIVERED   ·   {} BURNED   ·   {} COLLAPSES   ·   {:.0} MINUTES", s.delivered, s.burned, s.collapses, s.played / 60.0);
    tracked(p, Pos2::new(mg, m.h - 60.0 * u), Align2::LEFT_BOTTOM, &stats, FontId::new(9.5 * u, medium()), a(DIM, k), 2.6 * u);
    if ready {
        tracked(p, Pos2::new(mg, m.h - 36.0 * u), Align2::LEFT_BOTTOM, hint("ENTER  ·  BACK TO TITLE", "A  ·  BACK TO TITLE"), FontId::new(10.0 * u, medium()), a(EMBER, 0.6 + 0.4 * (t * 3.0).sin()), 2.8 * u);
    }
    ready
}

#[allow(dead_code)]
fn _unused(_: Hold) {}
