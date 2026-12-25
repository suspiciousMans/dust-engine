//! Every screen, drawn with egui's painter in the house style of `plate.rs`: set like a
//! night-printed journal. Nothing here changes game state: it reads the `Flow` and draws.

use crate::dream::*;
use crate::flow::*;
use crate::meta::*;
use crate::run::*;
use crate::sim::*;
use dust_engine::ui::egui::{self, epaint, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2};

pub fn install_fonts(ctx: &egui::Context) {
    crate::plate::install_fonts(ctx);
}

pub struct Metrics {
    pub w: f32,
    pub h: f32,
    pub u: f32,
}
impl Metrics {
    pub fn new(r: Rect) -> Self {
        Metrics { w: r.width(), h: r.height(), u: (r.height() / 720.0).max(0.6) }
    }
}

pub fn rgb(c: [f32; 3]) -> Color32 {
    Color32::from_rgb((c[0].clamp(0.0, 1.0) * 255.0) as u8, (c[1].clamp(0.0, 1.0) * 255.0) as u8, (c[2].clamp(0.0, 1.0) * 255.0) as u8)
}
use crate::plate::{a, BONE as PAPER, FADED as DIM, OCHRE as GOLD, VERDIGRIS as CYAN, MADDER as RED, RUBRIC};
use crate::plate as pl;

pub fn ink(f: &Flow) -> Color32 {
    let i = f.save.booklet.ink.min(INKS.len() - 1);
    rgb(INKS[i])
}

/// Plain text in the roman. A line written in capitals (a heading, a label) is set in small
/// capitals instead, which is how the book sets its headings.
pub fn text(p: &Painter, pos: Pos2, anchor: Align2, s: &str, size: f32, color: Color32) -> Rect {
    p.text(pos, anchor, set(s), face(s, size), color)
}

fn shouted(s: &str) -> bool {
    s.chars().filter(|c| c.is_alphabetic()).count() > 1 && !s.chars().any(|c| c.is_lowercase())
}
/// The words as they are set: a capitals line becomes small capitals.
fn set(s: &str) -> String {
    if shouted(s) { pl::sc(s) } else { s.to_string() }
}
fn face(s: &str, size: f32) -> FontId {
    if shouted(s) { pl::caps(size * 1.05) } else { FontId::proportional(size) }
}

/// Wrapped text inside a width; returns the height used.
pub fn wrap(p: &Painter, pos: Pos2, width: f32, s: &str, size: f32, color: Color32) -> f32 {
    let galley = p.layout(set(s), face(s, size), color, width);
    let h = galley.size().y;
    p.galley(pos, galley, color);
    h
}

fn panel(p: &Painter, r: Rect, edge: Color32, u: f32) {
    pl::plate(p, r, a(edge, 0.75 * edge.a() as f32 / 255.0), 0.9, u);
}

fn diamond(p: &Painter, c: Pos2, r: f32, fill: Color32, stroke: Option<Color32>) {
    let pts = vec![c + Vec2::new(0.0, -r), c + Vec2::new(r * 0.75, 0.0), c + Vec2::new(0.0, r), c + Vec2::new(-r * 0.75, 0.0)];
    p.add(Shape::convex_polygon(pts, fill, stroke.map_or(Stroke::NONE, |s| Stroke::new(1.5, s))));
}

pub fn vignette(p: &Painter, rect: Rect, strength: f32) {
    if strength <= 0.01 {
        return;
    }
    // Four soft gradient bars read as a vignette without a custom shader.
    let t = rect.height() * 0.28;
    let s = strength * 0.9;
    for (a0, a1, r) in [
        (s, 0.0, Rect::from_min_size(rect.min, Vec2::new(rect.width(), t))),
        (0.0, s, Rect::from_min_max(Pos2::new(rect.min.x, rect.max.y - t), rect.max)),
    ] {
        grad(p, r, Color32::from_black_alpha((a0 * 255.0) as u8), Color32::from_black_alpha((a1 * 255.0) as u8), true);
    }
    let tw = rect.width() * 0.2;
    for (a0, a1, r) in [
        (s, 0.0, Rect::from_min_size(rect.min, Vec2::new(tw, rect.height()))),
        (0.0, s, Rect::from_min_max(Pos2::new(rect.max.x - tw, rect.min.y), rect.max)),
    ] {
        grad(p, r, Color32::from_black_alpha((a0 * 200.0) as u8), Color32::from_black_alpha((a1 * 200.0) as u8), false);
    }
}

fn grad(p: &Painter, r: Rect, c0: Color32, c1: Color32, vertical: bool) {
    let mut m = epaint::Mesh::default();
    let (a0, b0, a1, b1) = if vertical { (c0, c0, c1, c1) } else { (c0, c1, c1, c0) };
    m.colored_vertex(r.left_top(), a0);
    m.colored_vertex(r.right_top(), b0);
    m.colored_vertex(r.right_bottom(), a1);
    m.colored_vertex(r.left_bottom(), b1);
    m.add_triangle(0, 1, 2);
    m.add_triangle(0, 2, 3);
    p.add(Shape::mesh(m));
}

fn rarity_color(r: Rarity) -> Color32 {
    match r {
        Rarity::Common => Color32::from_rgb(190, 190, 205),
        Rarity::Rare => Color32::from_rgb(110, 190, 255),
        Rarity::Mythic => Color32::from_rgb(255, 170, 70),
    }
}
fn card_color(r: CardRarity) -> Color32 {
    match r {
        CardRarity::Faint => Color32::from_rgb(190, 190, 205),
        CardRarity::Hazy => Color32::from_rgb(150, 210, 190),
        CardRarity::Vivid => Color32::from_rgb(110, 190, 255),
        CardRarity::Lucid => Color32::from_rgb(255, 120, 230),
        CardRarity::Prophetic => Color32::from_rgb(255, 170, 70),
        CardRarity::Fused => Color32::from_rgb(190, 150, 255),
        CardRarity::Resonant => Color32::from_rgb(255, 240, 150),
    }
}

fn bar(p: &Painter, r: Rect, k: f32, fill: Color32, _back: Color32) {
    pl::gauge(p, r, k, fill, (r.height() / 8.0).clamp(0.6, 2.0));
}

// ------------------------------------------------------------------ HUD

/// A moon `full` of the way lit (0 new .. 1 full), lit from the right, drawn as a disc with
/// the dark part carved out by a second disc.
pub fn moon(p: &Painter, c: Pos2, r: f32, full: f32, col: Color32) {
    p.circle_stroke(c, r, Stroke::new(1.2, a(col, 0.8)));
    if full < 0.04 {
        return;
    }
    // Fill the lit part: a column of thin strips between the limb and the terminator.
    let k = (1.0 - full * 2.0).clamp(-1.0, 1.0); // terminator x as a fraction of r: -1 full .. 1 new
    let n = 9;
    for i in 0..n {
        let y = -1.0 + (i as f32 + 0.5) * 2.0 / n as f32;
        let half = (1.0 - y * y).max(0.0).sqrt();
        let x0 = k * half;
        let x1 = half;
        if x1 > x0 {
            p.rect_filled(Rect::from_min_max(Pos2::new(c.x + x0 * r, c.y + (y - 1.0 / n as f32) * r), Pos2::new(c.x + x1 * r, c.y + (y + 1.0 / n as f32) * r)), 0.0, a(col, 0.85));
        }
    }
}

/// The card that fades across the dream as the night moves into a new stage of sleep.
pub fn draw_stage_card(p: &Painter, m: &Metrics, c: &crate::flow::StageCard, ink: Color32) {
    let u = m.u;
    let age = crate::flow::STAGE_CARD_SECS - c.left;
    let k = (age / 1.0).min(c.left / 1.6).clamp(0.0, 1.0);
    if k <= 0.0 {
        return;
    }
    let mid = Pos2::new(m.w * 0.5, m.h * 0.78);
    let band = Rect::from_center_size(mid, Vec2::new(m.w, 120.0 * u));
    p.rect_filled(band, 0.0, Color32::from_rgba_unmultiplied(4, 3, 14, (110.0 * k) as u8));
    moon(p, Pos2::new(mid.x, mid.y - 34.0 * u), 12.0 * u, crate::sleep::moon(c.stage), a(Color32::from_rgb(220, 224, 255), k));
    p.text(Pos2::new(mid.x, mid.y - 12.0 * u), Align2::CENTER_TOP, &pl::spaced(&pl::sc(c.stage.name()), 3), pl::caps(34.0 * u), a(PAPER, k));
    p.text(Pos2::new(mid.x, mid.y + 30.0 * u), Align2::CENTER_TOP, c.stage.line(), pl::italic(20.0 * u), a(ink, 0.85 * k));
}

/// The basement's quiet HUD: where you are, what you can touch, where to go next.
fn draw_basement_hud(p: &Painter, m: &Metrics, f: &Flow, t: f32) {
    let Some(sim) = f.sim.as_ref() else { return };
    let Some(b) = sim.basement.as_ref() else { return };
    let u = m.u;
    let ink = ink(f);
    let cx = m.w * 0.5;
    let k = (f.dream_clock / 0.8).clamp(0.0, 1.0);
    text(p, Pos2::new(cx, 30.0 * u), Align2::CENTER_CENTER, &b.place_name(), 18.0 * u, a(ink, 0.8 * k));
    text(p, Pos2::new(20.0 * u, 26.0 * u), Align2::LEFT_CENTER, &format!("{} of 12 rooms", b.plan.own.len()), 15.0 * u, a(ink, 0.6));
    if let Some((line, _)) = b.next_step() {
        let galley = p.layout_no_wrap(line, pl::italic(18.0 * u), a(PAPER, 0.95 * k));
        let sz = galley.size();
        let r = Rect::from_center_size(Pos2::new(cx, 62.0 * u), sz + Vec2::new(30.0 * u, 8.0 * u));
        pl::strip(p, r, GOLD, k, u);
        pl::lozenge(p, Pos2::new(r.left() + 13.0 * u, r.center().y), 4.0 * u, a(GOLD, k * (0.7 + 0.3 * (t * 3.0).sin())));
        p.galley(Pos2::new(r.left() + 22.0 * u, r.center().y - sz.y * 0.5), galley, a(PAPER, 0.95 * k));
    }
    if f.box_near {
        let pw = 460.0 * u;
        let r = Rect::from_min_size(Pos2::new((m.w - pw) * 0.5, m.h - 150.0 * u), Vec2::new(pw, 70.0 * u));
        p.rect_filled(r, 0.0, a(crate::plate::NIGHT, 0.7));
        let now = f.music_box.map_or("silent".to_string(), |t| t.spec().name.to_lowercase());
        text(p, Pos2::new(cx, r.top() + 22.0 * u), Align2::CENTER_CENTER, &format!("a music box  ·  {now}"), 19.0 * u, a(PAPER, 0.95));
        text(p, Pos2::new(cx, r.top() + 48.0 * u), Align2::CENTER_CENTER, "[T] wind it: the songs of the dreams you have been to", 15.0 * u, a(GOLD, 0.9));
    }
    if let Some(pin) = &f.base_hint {
        let pw = 460.0 * u;
        let r = Rect::from_min_size(Pos2::new((m.w - pw) * 0.5, m.h - 150.0 * u), Vec2::new(pw, 70.0 * u));
        p.rect_filled(r, 0.0, a(crate::plate::NIGHT, 0.7));
        text(p, Pos2::new(cx, r.top() + 22.0 * u), Align2::CENTER_CENTER, &pin.label, 19.0 * u, a(PAPER, 0.95));
        let verb = match pin.kind {
            crate::basement::PinKind::Shadow => "[T] speak",
            crate::basement::PinKind::Ledger => "[T] look",
            _ => "[T] read",
        };
        let sub = if pin.sub.is_empty() { verb.to_string() } else { format!("{}   ·   {verb}", pin.sub) };
        text(p, Pos2::new(cx, r.top() + 48.0 * u), Align2::CENTER_CENTER, &sub, 13.0 * u, a(GOLD, 0.9));
    }
    toasts(p, m, f);
}

pub fn draw_hud(p: &Painter, m: &Metrics, f: &Flow, t: f32) {
    if f.sim.as_ref().map_or(false, |s| s.basement.is_some()) {
        return draw_basement_hud(p, m, f, t);
    }
    let (Some(sim), Some(run)) = (f.sim.as_ref(), f.run.as_ref()) else { return };
    let u = m.u;
    let ink = ink(f);
    let spec = sim.dream.theme.spec();
    // Top-left, one small cluster: lucidity, depth, shard diamonds.
    let mut cx = crate::moments::draw_lucid_meter(p, m, sim, t);
    // The depth as the journal numbers its nights: small roman numerals.
    let r = p.text(Pos2::new(cx, 26.0 * u), Align2::LEFT_CENTER, &format!("{}.", pl::roman_numeral(run.depth as u32)), pl::italic(21.0 * u), a(ink, 0.95));
    cx = r.right() + 12.0 * u;
    for i in 0..run.need {
        let have = i < run.shards;
        let c = Pos2::new(cx + i as f32 * 12.0 * u, 26.0 * u);
        if have {
            pl::lozenge(p, c, 5.5 * u, CYAN);
        } else {
            pl::lozenge_open(p, c, 5.5 * u, a(CYAN, 0.6), u);
        }
    }
    // The stage of tonight's sleep, as a small moon.
    {
        let st = sim.sleep_stage();
        let mc = Pos2::new(cx + run.need as f32 * 12.0 * u + 14.0 * u, 26.0 * u);
        moon(p, mc, 6.5 * u, crate::sleep::moon(st), a(ink, 0.8));
        let r = p.text(Pos2::new(mc.x + 12.0 * u, mc.y), Align2::LEFT_CENTER, &pl::sc(st.name()), pl::caps(14.0 * u), a(ink, 0.6));
        cx = r.right() + 18.0 * u;
    }
    if sim.p.ward {
        p.text(Pos2::new(20.0 * u, 56.0 * u), Align2::LEFT_TOP, "Warded", pl::caps(15.0 * u), GOLD);
    }
    if sim.p.float_t > 0.0 {
        p.text(Pos2::new(20.0 * u, if sim.p.ward { 72.0 } else { 56.0 } * u), Align2::LEFT_TOP, "Floating", pl::caps(15.0 * u), CYAN);
    }
    // The route: where this dream sits in the act, and how long it holds.
    {
        let y = 26.0 * u;
        let mut x = cx;
        let (act, marks) = crate::route::act_strip(run.depth);
        let r = p.text(Pos2::new(x, y), Align2::LEFT_CENTER, &format!("Act {}", pl::roman_numeral(act as u32).to_uppercase()), pl::caps(14.0 * u), a(ink, 0.6));
        x = r.right() + 8.0 * u;
        for (done, here, nm) in marks {
            let c = Pos2::new(x, y);
            if nm {
                if done || here { pl::lozenge(p, c, 5.0 * u, RED) } else { pl::lozenge_open(p, c, 5.0 * u, a(RED, 0.8), u) }
            } else if here {
                p.circle_filled(c, 4.0 * u, rgb(run.door.color()));
            } else {
                p.circle_stroke(c, 3.2 * u, Stroke::new(1.2 * u, a(ink, if done { 0.8 } else { 0.3 })));
                if done {
                    p.circle_filled(c, 2.0 * u, a(ink, 0.7));
                }
            }
            x += 13.0 * u;
        }
        if sim.par > 0.0 && !sim.final_room && !sim.reached {
            let left = sim.par - sim.t;
            let fr = sim.fray();
            let (label, col) = if fr > 0.0 { ("fraying".to_string(), RUBRIC) } else { (format!("holds {}:{:02}", (left as i32) / 60, (left as i32) % 60), a(ink, 0.6)) };
            p.text(Pos2::new(x + 6.0 * u, y), Align2::LEFT_CENTER, &label, pl::italic(15.0 * u), col);
        }
    }
    // Behind a menu (a pick, the pause, a note) only that strip and the dust stay:
    // markers, door panels and banners would print through the menu.
    if f.screen != Screen::Playing {
        text(p, Pos2::new(m.w - 20.0 * u, 26.0 * u), Align2::RIGHT_CENTER, &format!("{} dust", f.save.booklet.dust + run.dust_bonus), 18.0 * u, a(GOLD, 0.9));
        return;
    }
    {
        let mut y = 186.0 * u;
        for (on, label) in [(sim.glide_t > 0.0, "GLIDING"), (sim.dowse_t > 0.0, "DOWSING"), (sim.sky_t > 0.0, "SKYLOOK")] {
            if on {
                text(p, Pos2::new(m.w - 20.0 * u, y), Align2::RIGHT_TOP, label, 14.0 * u, CYAN);
                y += 16.0 * u;
            }
        }
    }
    // The ONE next step, under the eye. The whole list is held on TAB (and shown when paused).
    let tgt = sim.next_step();
    let centre_x = m.w * 0.5;
    // The effect you wear, small, bottom left above the action pills.
    if let Some(e) = sim.effect {
        diamond(p, Pos2::new(28.0 * u, m.h - 64.0 * u), 5.0 * u, rgb(e.color()), None);
        text(p, Pos2::new(40.0 * u, m.h - 64.0 * u), Align2::LEFT_CENTER, &format!("{}  ·  G", e.name()), 13.0 * u, a(rgb(e.color()), 0.85));
    }
    // Touch to link: a ring fills while you lean into the scenery.
    let lf = sim.link_fill();
    if lf > 0.08 {
        let c = Pos2::new(centre_x, m.h * 0.5);
        let r = 26.0 * u;
        let n = 40;
        let end = (n as f32 * lf) as usize;
        let pts: Vec<Pos2> = (0..=end).map(|i| {
            let ang = -std::f32::consts::FRAC_PI_2 + i as f32 / n as f32 * std::f32::consts::TAU;
            c + Vec2::new(ang.cos(), ang.sin()) * r
        }).collect();
        p.circle_stroke(c, r, Stroke::new(1.0 * u, a(PAPER, 0.15 * lf)));
        p.add(egui::Shape::line(pts, Stroke::new(3.5 * u, a(CYAN, 0.5 + 0.5 * lf))));
        text(p, c + Vec2::new(0.0, r + 10.0 * u), Align2::CENTER_TOP, if sim.shard_taken { "the wall gives... somewhere new" } else { "the wall gives..." }, 14.0 * u, a(PAPER, 0.7 * lf));
    }
    // Settings > CROSSHAIR: a dot or a small cross where you look, for players who feel unmoored without one.
    match f.save.settings.crosshair {
        1 => {
            p.circle_filled(Pos2::new(centre_x, m.h * 0.5), 2.2 * u, a(PAPER, 0.85));
            p.circle_stroke(Pos2::new(centre_x, m.h * 0.5), 2.2 * u, Stroke::new(1.0 * u, a(Color32::BLACK, 0.5)));
        }
        2 => {
            let c = Pos2::new(centre_x, m.h * 0.5);
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                let d = Vec2::new(dx, dy);
                p.line_segment([c + d * 4.0 * u, c + d * 11.0 * u], Stroke::new(3.0 * u, a(Color32::BLACK, 0.45)));
                p.line_segment([c + d * 4.0 * u, c + d * 11.0 * u], Stroke::new(1.5 * u, a(PAPER, 0.9)));
            }
        }
        _ => {}
    }
    let intro = ((4.0 - f.dream_clock) / 0.8).clamp(0.0, 1.0).min((f.dream_clock / 0.4).clamp(0.0, 1.0));
    if f.show_list {
        let rows = objective_rows(sim, ink);
        let h = rows.len() as f32 * 19.0 * u + 14.0 * u;
        let r = Rect::from_min_size(Pos2::new(centre_x - 250.0 * u, 58.0 * u), Vec2::new(500.0 * u, h));
        p.rect_filled(r, 0.0, a(crate::plate::NIGHT, 0.7));
        for (i, (s, c)) in rows.iter().enumerate() {
            text(p, Pos2::new(centre_x, r.top() + 7.0 * u + i as f32 * 19.0 * u), Align2::CENTER_TOP, s, 15.0 * u, *c);
        }
    } else if let Some((line, _)) = &tgt {
        let k = (f.dream_clock / 0.6).clamp(0.0, 1.0);
        let galley = p.layout_no_wrap(line.clone(), pl::italic(18.0 * u), a(PAPER, 0.95 * k));
        let sz = galley.size();
        let r = Rect::from_center_size(Pos2::new(centre_x, 76.0 * u), sz + Vec2::new(30.0 * u, 8.0 * u));
        pl::strip(p, r, RUBRIC, k, u);
        pl::lozenge(p, Pos2::new(r.left() + 13.0 * u, r.center().y), 4.0 * u, a(RUBRIC, k * (0.7 + 0.3 * (t * 4.0).sin())));
        p.galley(Pos2::new(r.left() + 22.0 * u, r.center().y - sz.y * 0.5), galley, a(PAPER, 0.95 * k));
    }
    if intro > 0.02 && !f.show_list {
        text(p, Pos2::new(centre_x, 54.0 * u), Align2::CENTER_TOP, &sim.dream.name, 14.0 * u, a(rgb(spec.accent), 0.85 * intro));
    }
    if !sim.dream.nightmare {
        minimap(p, m, sim, tgt.as_ref().map(|s| s.1), t, ink);
    }
    // Talking.
    if let Some(tk) = &sim.talk {
        let n = &sim.npcs[tk.npc];
        let pw = 640.0 * u;
        let r = Rect::from_min_size(Pos2::new((m.w - pw) * 0.5, m.h - 300.0 * u), Vec2::new(pw, 112.0 * u));
        panel(p, r, a(rgb(sim.look_spec().accent), 0.8), u);
        p.text(r.min + Vec2::new(18.0 * u, 12.0 * u), Align2::LEFT_TOP, &pl::spaced(&pl::sc(n.kind.name()), 1), pl::caps(17.0 * u), rgb(sim.look_spec().accent));
        let line = tk.lines.get(tk.line).map(|s| s.as_str()).unwrap_or("");
        wrap(p, r.min + Vec2::new(18.0 * u, 38.0 * u), pw - 36.0 * u, line, 19.0 * u, ink);
        let more = if tk.line + 1 < tk.lines.len() { "T  next" } else { "T  farewell" };
        text(p, r.max - Vec2::new(14.0 * u, 10.0 * u), Align2::RIGHT_BOTTOM, &format!("{more} · {}/{}", tk.line + 1, tk.lines.len()), 14.0 * u, a(ink, 0.6 + 0.3 * (t * 3.0).sin().abs()));
    } else if let Some(fg) = sim.figure_near() {
        let who = if fg.talked { fg.name.clone() } else { "someone".to_string() };
        text(p, Pos2::new(m.w * 0.5, m.h - 250.0 * u), Align2::CENTER_CENTER, &format!("T · speak with {who}"), 20.0 * u, a(Color32::from_rgb((fg.look.glow[0] * 255.0) as u8, (fg.look.glow[1] * 255.0) as u8, (fg.look.glow[2] * 255.0) as u8), 0.7 + 0.25 * (t * 3.0).sin().abs()));
    } else if sim.shadow_near() {
        text(p, Pos2::new(m.w * 0.5, m.h - 250.0 * u), Align2::CENTER_CENTER, "T · speak to the shadow", 20.0 * u, a(Color32::from_rgb(200, 180, 255), 0.6 + 0.35 * (t * 3.0).sin().abs()));
    } else if let Some(i) = sim.npc_near() {
        let n = &sim.npcs[i];
        text(p, Pos2::new(m.w * 0.5, m.h - 250.0 * u), Align2::CENTER_CENTER, &format!("T · talk to {}", n.kind.name().to_lowercase()), 18.0 * u, a(ink, 0.85));
    }
    // The lucid chain: quick pickups multiply dust.
    if sim.chain_t > 0.0 && sim.chain_n >= 2 {
        let k = sim.chain_t / crate::sim::CHAIN_TIME;
        let c = Pos2::new(m.w * 0.5, m.h - 210.0 * u);
        let pulse = 1.0 + 0.08 * (t * 10.0).sin() * k;
        text(p, c, Align2::CENTER_BOTTOM, &format!("LUCID CHAIN x{}", sim.chain_mult()), 26.0 * u * pulse, a(GOLD, 0.5 + 0.5 * k));
        bar(p, Rect::from_center_size(c + Vec2::new(0.0, 8.0 * u), Vec2::new(150.0 * u, 6.0 * u)), k, GOLD, a(PAPER, 0.1));
    }
    // Near an exit: where it leads.
    if let Some((i, d)) = sim.nearest_exit() {
        if d < 11.0 && !sim.dream.nightmare && !sim.final_room {
            let e = sim.dream.exits[i];
            let size = e.theme.size_at(run.depth + 1, run.dream_seed().wrapping_add(1));
            let col = crate::scene::exit_color(sim, i);
            let r = Rect::from_center_size(Pos2::new(m.w * 0.5, m.h - 262.0 * u), Vec2::new(560.0 * u, 78.0 * u));
            pl::plate(p, r, a(rgb(col), 0.85), 0.85, u);
            text(p, r.center_top() + Vec2::new(0.0, 4.0 * u), Align2::CENTER_TOP, &format!("{}: {}", e.door.name(), e.theme.spec().name.to_uppercase()), 22.0 * u, rgb(col));
            text(p, r.center() + Vec2::new(0.0, 2.0 * u), Align2::CENTER_CENTER, e.door.line(), 17.0 * u, a(rgb(col), 0.85));
            let seen = f.save.booklet.seen_dream(e.theme).is_some();
            let nm = Run::is_nightmare_depth(run.depth + 1);
            text(p, r.center_bottom() - Vec2::new(0.0, 4.0 * u), Align2::CENTER_BOTTOM, &format!("{} · {}", if nm { "the nightmare" } else { size.name() }.to_lowercase(), if seen { "you have been there" } else { "never dreamed before" }), 17.0 * u, a(PAPER, 0.8));
        }
    }
    // The eye watches from the top, and says something in the first moments.
    // It looks toward what you are after (the shard, then the way out), as seen from the camera.
    let gaze = goal_dir(sim).filter(|g| g.1 > 0.5).map(|g| g.0);
    pixel_eye(p, Pos2::new(m.w * 0.5, 28.0 * u), (3.0 * u).round().max(2.0), t, gaze, sim.shard_taken, ink);
    const EYE_LINES: [&str; 6] = [
        "Don't be afraid. I'm only watching.",
        "Touch the shard. The portal waits for it.",
        "They only move when you aren't looking, or when you are.",
        "Strike from the side. Faces shrug off blows.",
        "You can always jump. You can't always land.",
        "Every dream forgets you a little.",
    ];
    // Listening: a dial fills, and the fear says its piece.
    if let Some((i, k)) = sim.listen {
        let c = Pos2::new(m.w * 0.5, m.h * 0.70);
        let rad = 24.0 * u;
        p.circle_filled(c, rad + 6.0 * u, a(crate::plate::NIGHT, 0.55));
        p.circle_stroke(c, rad, Stroke::new(3.0 * u, a(PAPER, 0.2)));
        let n = 48;
        let upto = (k * n as f32) as usize;
        let col = if k > 0.85 { GOLD } else { CYAN };
        for j in 0..upto {
            let ang = -std::f32::consts::FRAC_PI_2 + j as f32 / n as f32 * std::f32::consts::TAU;
            p.circle_filled(c + Vec2::new(ang.cos(), ang.sin()) * rad, 2.6 * u, a(col, 0.95));
        }
        text(p, c, Align2::CENTER_CENTER, "L", 16.0 * u, a(col, 0.9));
        let fear = if sim.fears.is_empty() { "..." } else { sim.fears[i % sim.fears.len()].as_str() };
        let show = ((k - 0.08) / 0.2).clamp(0.0, 1.0);
        let w = (m.w * 0.55).min(780.0 * u);
        let galley = p.layout(format!("\u{201c}{fear}\u{201d}"), FontId::proportional(24.0 * u), a(PAPER, show), w);
        let sz = galley.size();
        if show > 0.0 {
            let top = c.y + rad + 18.0 * u;
            p.rect_filled(Rect::from_min_size(Pos2::new(c.x - sz.x * 0.5 - 18.0 * u, top - 6.0 * u), sz + Vec2::new(36.0 * u, 12.0 * u)), 0.0, a(crate::plate::NIGHT, 0.62 * show));
            p.galley(Pos2::new(c.x - sz.x * 0.5, top), galley, a(PAPER, show));
        }
    } else if sim.foes.iter().any(|fo| !fo.dead && fo.calm > 0.0 && fo.calm < 1.0) {
        // Half-heard: the ring ebbs.
    }
    // The sleep-stage band sits low in the middle; a hint steps down under it while it shows.
    let hint_y = if f.stage_card.as_ref().map_or(false, |c| c.left > 0.0) { m.h - 78.0 * u } else { m.h - 150.0 * u };
    if let Some(tut) = f.tutorial.as_ref() {
        // The tutorial's step stays up until it is done.
        let line = crate::tutorial::prompt(tut.step, sim.mods.abilities.iter().any(|a| a.is_some()));
        let r = Rect::from_center_size(Pos2::new(m.w * 0.5, hint_y), Vec2::new((line.len() as f32 * 11.5 + 40.0) * u, 34.0 * u));
        p.rect_filled(r, 0.0, a(crate::plate::NIGHT, 0.82));
        text(p, r.center() - Vec2::new(0.0, 10.0 * u), Align2::CENTER_TOP, line, 20.0 * u, PAPER);
    } else if let Some((line, left)) = f.eye_hint.as_ref() {
        let k = (*left / 0.8).clamp(0.0, 1.0).min(((9.0 - *left) / 0.5).clamp(0.0, 1.0));
        let w = (m.w * 0.7).min(900.0 * u);
        let galley = p.layout(line.clone(), FontId::proportional(20.0 * u), a(PAPER, k), w);
        let sz = galley.size();
        let r = Rect::from_center_size(Pos2::new(m.w * 0.5, hint_y), sz + Vec2::new(40.0 * u, 18.0 * u));
        p.rect_filled(r, 0.0, a(crate::plate::NIGHT, 0.82 * k));
        p.galley(r.min + Vec2::new(20.0 * u, 9.0 * u), galley, a(PAPER, k));
    } else if f.dream_clock < 6.0 && f.save.settings.hints && run.depth <= 4 {
        let line = EYE_LINES[((sim.dream.seed >> 3) % 6) as usize];
        let k = ((6.0 - f.dream_clock) / 1.0).clamp(0.0, 1.0).min((f.dream_clock / 0.5).clamp(0.0, 1.0));
        let r = Rect::from_center_size(Pos2::new(m.w * 0.5, hint_y), Vec2::new((line.len() as f32 * 11.5 + 40.0) * u, 34.0 * u));
        p.rect_filled(r, 0.0, a(crate::plate::NIGHT, 0.82 * k));
        text(p, r.center() - Vec2::new(0.0, 10.0 * u), Align2::CENTER_TOP, line, 20.0 * u, a(PAPER, k));
    }
    if let Some(c) = &f.stage_card {
        draw_stage_card(p, m, c, ink);
    }
    // Twists, small, under the step line.
    let mut y = 96.0 * u;
    for tw in &sim.mods.twists {
        text(p, Pos2::new(m.w * 0.5, y), Align2::CENTER_TOP, tw.name(), 13.0 * u, a(GOLD, 0.85));
        y += 15.0 * u;
    }
    if let Some(l) = sim.time_limit {
        let left = (l - sim.t).max(0.0);
        let col = if left < 8.0 { RED } else { PAPER };
        text(p, Pos2::new(m.w * 0.5, y + 4.0 * u), Align2::CENTER_TOP, &format!("{left:0.0}s"), 30.0 * u, col);
    }
    if spec.feature == Feature::Loop {
        let k = sim.loop_t / sim.loop_period();
        bar(p, Rect::from_center_size(Pos2::new(m.w * 0.5, y + 16.0 * u), Vec2::new(160.0 * u, 8.0 * u)), 1.0 - k, rgb(spec.accent), a(PAPER, 0.1));
        text(p, Pos2::new(m.w * 0.5, y + 24.0 * u), Align2::CENTER_TOP, "the dream forgets", 16.0 * u, a(PAPER, 0.6));
    }
    // The first dream shows the keys.
    if run.depth == 1 && f.save.settings.hints && f.dream_clock < 40.0 {
        let k = (1.0 - (f.dream_clock - 34.0).max(0.0) / 6.0).clamp(0.0, 1.0);
        let keys = ["[WASD] move", "[SPACE] jump", "[SHIFT] ability 1", "[E] ability 2", "[L] hold: calm a fear", "[F] strike", "[ESC / P] pause"];
        for (i, l) in keys.iter().enumerate() {
            text(p, Pos2::new(36.0 * u, m.h - 66.0 * u - (keys.len() - 1 - i) as f32 * 20.0 * u), Align2::LEFT_BOTTOM, l, 15.0 * u, a(PAPER, 0.8 * k));
        }
        text(p, Pos2::new(20.0 * u, m.h - 190.0 * u), Align2::LEFT_BOTTOM, "touch shards to wake · the portal goes deeper", 15.0 * u, a(PAPER, 0.8 * k));
    }
    // Abilities, bottom left: small chips, empty slots hidden.
    let slots = if sim.mods.deck_mode { crate::sim::SLOTS } else { 2 };
    let chip_h = 26.0 * u;
    let chip_y = m.h - 20.0 * u - chip_h;
    let mut cx = 20.0 * u;
    // Each is a keycap and a small-capital word; a cooling ability draws a gauge under its word.
    let mut chip = |label: &str, key: &str, cd_k: f32, cd_txt: Option<String>, ready_col: Color32| {
        let mid = chip_y + chip_h * 0.5;
        let kr = pl::keycap(p, Pos2::new(cx, mid), key, 11.0 * u, a(PAPER, if cd_k > 0.0 { 0.45 } else { 0.85 }), u);
        let lr = p.text(Pos2::new(kr.right() + 7.0 * u, mid), Align2::LEFT_CENTER, &pl::sc(label), pl::caps(17.0 * u), a(ink, if cd_k > 0.0 { 0.45 } else { 0.95 }));
        let mut right = lr.right();
        if cd_k > 0.0 {
            let g = Rect::from_min_size(Pos2::new(lr.left(), lr.bottom() + 1.0 * u), Vec2::new(lr.width(), 2.0 * u));
            p.rect_filled(g, 0.0, a(PAPER, 0.15));
            p.rect_filled(Rect::from_min_size(g.min, Vec2::new(g.width() * (1.0 - cd_k), g.height())), 0.0, a(ready_col, 0.9));
        }
        if let Some(c) = cd_txt {
            right = p.text(Pos2::new(right + 6.0 * u, mid), Align2::LEFT_CENTER, &c, pl::italic(15.0 * u), a(PAPER, 0.7)).right();
        }
        cx = right + 18.0 * u;
    };
    for (i, ab) in sim.mods.abilities.iter().enumerate().take(slots) {
        let Some(ab) = ab else { continue };
        let key = if sim.mods.deck_mode { format!("{}", i + 1) } else if i == 0 { "SHIFT".to_string() } else { "E".to_string() };
        let cd = sim.p.cd[i];
        let k = if cd > 0.0 { (cd / (ab.cooldown() * sim.mods.cd_mul)).clamp(0.0, 1.0) } else { 0.0 };
        chip(&ab.name().to_lowercase(), &key, k, (cd > 0.0).then(|| format!("{cd:.0}")), CYAN);
    }
    let sk = (1.0 - sim.p.strike_cd / 0.45).clamp(0.0, 1.0);
    chip("strike", "F", if sk < 1.0 { 1.0 - sk } else { 0.0 }, None, CYAN);
    if sim.mods.deck_mode && f.hand_rank != crate::cards::HandRank::None {
        let pulse = 0.75 + 0.25 * (t * 3.0).sin();
        text(p, Pos2::new(20.0 * u, chip_y - 6.0 * u), Align2::LEFT_BOTTOM, &format!("{}  {}", f.hand_rank.name(), f.hand_rank.mult_label()), 16.0 * u, a(GOLD, pulse));
    }
    // Combos.
    let mut cy = chip_y - if sim.mods.deck_mode { 28.0 } else { 6.0 } * u;
    for c in run.combos() {
        text(p, Pos2::new(20.0 * u, cy), Align2::LEFT_BOTTOM, &format!("◇ {}", c.name()), 15.0 * u, a(GOLD, 0.9));
        cy -= 16.0 * u;
    }
    // Boss bar.
    if let Some(b) = &sim.boss {
        if !b.dead {
            let r = Rect::from_center_size(Pos2::new(m.w * 0.5, m.h - 48.0 * u), Vec2::new(m.w * 0.4, 14.0 * u));
            bar(p, r, b.hp as f32 / b.hp_max as f32, RED, a(PAPER, 0.1));
            let state = match b.state {
                BossState::Stalk => "it is looking for you",
                BossState::Windup => "RUN",
                BossState::Lunge => "",
                BossState::Rest => "it is resting. STRIKE it.",
            };
            text(p, Pos2::new(m.w * 0.5, r.top() - 4.0 * u), Align2::CENTER_BOTTOM, &format!("THE HUNTER  {state}"), 22.0 * u, if b.state == BossState::Rest { GOLD } else { PAPER });
        }
    }
    // Dust, small, top right.
    text(p, Pos2::new(m.w - 20.0 * u, 26.0 * u), Align2::RIGHT_CENTER, &format!("{} dust", f.save.booklet.dust + run.dust_bonus), 18.0 * u, a(GOLD, 0.9));
    // Where your eyes are pointed: a small soft dot, so you know what you face when you
    // listen to a fear or strike.
    {
        let c = Pos2::new(m.w * 0.5, m.h * 0.5);
        p.circle_filled(c, 3.2 * u, a(Color32::BLACK, 0.35));
        p.circle_filled(c, 2.0 * u, a(PAPER, 0.7));
    }
    // The way to the next thing to do, and how far it is.
    if let Some((dir, dist)) = goal_dir(sim) {
        // Not over a conversation: you are looking at who you speak with.
        if dist > 6.0 && sim.talk.is_none() {
            // An engraved pointer circling the middle of your view ("up" is straight ahead):
            // a slim rubric blade with a bone edge, and the distance in italic beneath.
            let lucid = sim.shard_taken;
            let col = if lucid { GOLD } else { RUBRIC };
            let d = Vec2::new(dir[0], dir[1] * 0.7).normalized();
            let bob = (t * 2.4).sin() * 3.0 * u;
            let centre = Pos2::new(m.w * 0.5, m.h * 0.5);
            let at = centre + Vec2::new(dir[0], dir[1] * 0.7) * (m.h * 0.22) + d * bob;
            let side = Vec2::new(-d.y, d.x);
            let tip = at + d * 13.0 * u;
            let back = at - d * 9.0 * u;
            let blade = vec![tip, at + side * 6.0 * u - d * 4.0 * u, back, at - side * 6.0 * u - d * 4.0 * u];
            p.add(Shape::convex_polygon(blade.clone(), a(pl::NIGHT, 0.55), Stroke::NONE));
            p.add(Shape::convex_polygon(vec![tip, at + side * 6.0 * u - d * 4.0 * u, back], a(col, 0.95), Stroke::NONE));
            p.add(Shape::closed_line(blade, Stroke::new(1.0 * u, a(PAPER, 0.9))));
            // The engraver's tail: three short strokes behind it.
            for k in 1..=3 {
                let q = back - d * (4.0 + 4.0 * k as f32) * u;
                let w = (4.0 - k as f32) * 1.2 * u;
                p.line_segment([q - side * w, q + side * w], Stroke::new(1.0 * u, a(PAPER, 0.6 - 0.15 * k as f32)));
            }
            p.text(at + Vec2::new(0.0, 22.0 * u), Align2::CENTER_TOP, &format!("{dist:.0} m"), pl::italic(15.0 * u), a(ink, 0.85));
        }
    }
    if f.screen == Screen::Playing && !f.show_list { toasts(p, m, f); }
}

/// The way to the objective as seen from the camera (screen x right, y down), and how far.
fn goal_dir(sim: &Sim) -> Option<([f32; 2], f32)> {
    use dust_engine::glam::Vec2 as V;
    let goal = sim.next_step()?.1;
    let d = V::new(goal.x - sim.p.pos.x, goal.z - sim.p.pos.z);
    let fw = if sim.last_view.length() > 0.01 { sim.last_view.normalize() } else { V::new(0.0, -1.0) };
    let rt = V::new(-fw.y, fw.x);
    let s = V::new(d.dot(rt), -d.dot(fw));
    (s.length() > 0.01).then(|| ([s.normalize().x, s.normalize().y], d.length()))
}

pub fn toasts(p: &Painter, m: &Metrics, f: &Flow) {
    let u = m.u;
    let mut y = m.h * 0.2;
    for t in f.toasts.iter().rev().take(2) {
        let k = ((t.total - t.left) / 0.2).min(1.0).min(t.left / 0.25).clamp(0.0, 1.0);
        // A headline in roman, the line under it in italic gold, on a strip of ink with a rule.
        let head = p.layout_no_wrap(t.text.clone(), pl::roman(25.0 * u), a(PAPER, k));
        let sub = (!t.sub.is_empty()).then(|| p.layout(t.sub.clone(), pl::italic(17.0 * u), a(GOLD, k * 0.9), m.w * 0.5));
        let w = head.size().x.max(sub.as_ref().map_or(0.0, |g| g.size().x));
        let h = head.size().y + sub.as_ref().map_or(0.0, |g| g.size().y);
        let back = Rect::from_center_size(Pos2::new(m.w * 0.5, y + h * 0.5), Vec2::new(w + 48.0 * u, h + 12.0 * u));
        pl::strip(p, back, GOLD, k * 0.8, u);
        let hs = head.size();
        p.galley(Pos2::new(m.w * 0.5 - hs.x * 0.5, y), head, a(PAPER, k));
        if let Some(g) = sub {
            let gs = g.size();
            p.galley(Pos2::new(m.w * 0.5 - gs.x * 0.5, y + hs.y), g, a(GOLD, k * 0.9));
        }
        y += h + 18.0 * u;
    }
}

fn wrap_center(p: &Painter, pos: Pos2, width: f32, s: &str, size: f32, color: Color32) -> f32 {
    let galley = p.layout(set(s), face(s, size), color, width);
    let sz = galley.size();
    p.galley(Pos2::new(pos.x - sz.x * 0.5, pos.y), galley, color);
    sz.y
}

// ------------------------------------------------------------------ menus

pub struct Row {
    pub label: String,
    pub value: String,
    pub enabled: bool,
}

/// A menu, set like a table of contents: small-capital labels, a dotted leader, the value in
/// italic at the right. The chosen row turns rubric red with a lozenge in the margin.
fn rows(p: &Painter, origin: Pos2, width: f32, rows: &[Row], cursor: usize, size: f32, color: Color32, t: f32) {
    let line = size * 1.35;
    let u = (size / 22.0).clamp(0.6, 2.0);
    // Dark ink means a light page (the wake door): unselected rows stay dark too.
    let on_light = (color.r() as u32 + color.g() as u32 + color.b() as u32) < 250;
    let pick = if on_light { Color32::from_rgb(170, 40, 30) } else { RUBRIC };
    for (i, r) in rows.iter().enumerate() {
        let y = origin.y + i as f32 * line;
        let sel = i == cursor;
        let rest = if on_light { a(color, 0.7) } else { a(PAPER, 0.88) };
        let c = if !r.enabled { a(if on_light { color } else { DIM }, 0.45) } else if sel { pick } else { rest };
        let mid = y + line * 0.45;
        if sel {
            let breathe = 0.75 + 0.25 * (t * 3.0).sin();
            pl::lozenge(p, Pos2::new(origin.x - 12.0 * u, mid), 4.5 * u, a(pick, breathe));
        }
        let lr = p.text(Pos2::new(origin.x + if sel { 6.0 * u } else { 0.0 }, mid), Align2::LEFT_CENTER, &pl::sc(&r.label), pl::caps(size), c);
        if !r.value.is_empty() {
            let value = r.value.replace("< ", "\u{2039} ").replace(" >", " \u{203a}");
            let vr = p.text(Pos2::new(origin.x + width, mid), Align2::RIGHT_CENTER, &value, pl::italic(size * 0.95), if sel { pick } else if on_light { a(color, 0.6) } else { a(PAPER, 0.7) });
            pl::leader(p, lr.right() + 6.0 * u, vr.left() - 6.0 * u, lr.bottom() - size * 0.2, a(if sel { pick } else if on_light { color } else { DIM }, if sel { 0.8 } else { 0.45 }), u);
        }
        if sel {
            pl::hairline(p, Pos2::new(lr.left(), lr.bottom() + 1.0 * u), Pos2::new(lr.right(), lr.bottom() + 1.0 * u), a(pick, 0.6), u);
        }
    }
}

pub fn title_rows(f: &Flow) -> Vec<Row> {
    let b = &f.save.booklet;
    let mut v = vec![];
    v.push(Row { label: "CONTINUE".into(), value: f.save.run.as_ref().map(|s| format!("depth {}", s.run.depth)).unwrap_or_default(), enabled: f.can_continue() });
    v.push(Row { label: "NEW RUN".into(), value: format!("< {} >", if f.title_long { "long, 6 shards" } else { "short, 3 shards" }), enabled: true });
    v.push(Row { label: "ASCENSION".into(), value: format!("< {} {} >", f.title_asc, ASCENSION_NAMES[f.title_asc.min(10) as usize].to_lowercase()), enabled: b.ascension_unlocked > 0 });
    let done = b.daily_best.get(&f.date).copied();
    v.push(Row { label: "TODAY'S DREAM".into(), value: done.map(|d| format!("best {d}")).unwrap_or_else(|| f.date.clone()), enabled: true });
    let deck_n = f.deck_card_ids().len();
    v.push(Row { label: "DECK".into(), value: if f.save.deck_on { format!("< on, {deck_n} cards >") } else { "< off >".into() }, enabled: !b.cards.is_empty() });
    let fm = b.form;
    v.push(Row { label: "FORM".into(), value: format!("< {} >", fm.label()), enabled: b.codex_open() });
    let l = &f.save.lore;
    v.push(Row { label: "MEMORIES".into(), value: format!("{} notes", l.notes.len()), enabled: true });
    if l.save_seed != 0 {
        let n = l.notes.iter().filter(|(d, _)| *d == 0).count();
        v.push(Row { label: "GO DOWN".into(), value: format!("the basement · {n} of 12 rooms"), enabled: true });
    }
    if !l.dreamers.is_empty() {
        let who = l.companion().map(|id| crate::lore::dreamer(l.save_seed, id).name).unwrap_or_else(|| "alone".into());
        v.push(Row { label: "COMPANION".into(), value: format!("< {who} >"), enabled: true });
    }
    v.push(Row { label: "DREAM CODE".into(), value: "enter".into(), enabled: true });
    v.push(Row { label: "LUCID STORE".into(), value: format!("{} dust", b.dust), enabled: true });
    v.push(Row { label: "BOOKLET".into(), value: format!("{} cards", b.cards.len()), enabled: true });
    v.push(Row { label: "CODEX".into(), value: String::new(), enabled: true });
    v.push(Row { label: "ACHIEVEMENTS".into(), value: format!("{}/{}", b.achievements.len(), ACHIEVEMENTS.len()), enabled: true });
    v.push(Row { label: "SETTINGS".into(), value: String::new(), enabled: true });
    v.push(Row { label: "QUIT".into(), value: String::new(), enabled: true });
    v
}

/// The watching eye, engraved: it breathes and blinks, looks along `gaze` (screen x right,
/// y down) and wears a ring of gold rays once `lucid`. `px` is its old pixel size: the scale.
pub fn pixel_eye(p: &Painter, c: Pos2, px: f32, t: f32, gaze: Option<[f32; 2]>, lucid: bool, ink: Color32) {
    let open = ((1.0 + 0.05 * (t * 1.7).sin()).min(1.0) * crate::eye::blink(t)).clamp(0.0, 1.0);
    let iris = if lucid { GOLD } else { Color32::from_rgb(120, 104, 170) };
    let u = px / 3.0;
    pl::engraved_eye(p, c, px * 7.5, open, gaze.unwrap_or([0.0, 0.0]), iris, a(ink, 0.92), lucid, t, u);
}

/// A sparse field of printer's stars: small four-point crosses that only twinkle.
fn star_field(p: &Painter, m: &Metrics, t: f32) {
    for i in 0..70u32 {
        let h = i.wrapping_mul(2654435761);
        let x = (h & 0xffff) as f32 / 65535.0 * m.w;
        let y = ((h >> 16) & 0xffff) as f32 / 65535.0 * m.h;
        let tw = 0.25 + 0.75 * ((t * 0.9 + i as f32 * 1.7).sin() * 0.5 + 0.5);
        let s = (1.5 + (i % 3) as f32 * 1.2) * m.u;
        let c = Pos2::new(x, y);
        let col = a(PAPER, 0.35 * tw);
        p.line_segment([c - Vec2::new(s, 0.0), c + Vec2::new(s, 0.0)], Stroke::new(0.8 * m.u, col));
        p.line_segment([c - Vec2::new(0.0, s), c + Vec2::new(0.0, s)], Stroke::new(0.8 * m.u, col));
    }
}

/// Key hints set as a line of keycaps and words: [("ENTER", "select"), ...], centred on `c`.
pub fn key_hints(p: &Painter, c: Pos2, hints: &[(&str, &str)], size: f32, col: Color32, u: f32) {
    let gap = 18.0 * u;
    let widths: Vec<f32> = hints
        .iter()
        .map(|(k, w)| p.layout_no_wrap(k.to_string(), pl::key(size * 0.78), col).size().x + 9.0 * u + 6.0 * u + p.layout_no_wrap(w.to_string(), pl::italic(size), col).size().x)
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + gap * (hints.len().saturating_sub(1)) as f32;
    let mut x = c.x - total * 0.5;
    for ((k, w), wd) in hints.iter().zip(widths) {
        let r = pl::keycap(p, Pos2::new(x, c.y), k, size * 0.78, col, u);
        p.text(Pos2::new(r.right() + 6.0 * u, c.y), Align2::LEFT_CENTER, *w, pl::italic(size), col);
        x += wd + gap;
    }
}

pub fn draw_title(p: &Painter, m: &Metrics, f: &Flow, t: f32) {
    let u = m.u;
    let cx = m.w * 0.5;
    // The dream behind, printed dark: a night page.
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, a(pl::NIGHT, 0.74));
    star_field(p, m, t);
    let k = (f.screen_t / 1.2).clamp(0.0, 1.0);
    // The title page.
    let open = (crate::eye::blink(t) * (0.9 + 0.1 * (t * 1.3).sin())).clamp(0.0, 1.0);
    pl::engraved_eye(p, Pos2::new(cx, 58.0 * u), 30.0 * u, open, [0.0, 0.0], Color32::from_rgb(120, 104, 170), a(PAPER, 0.9 * k), false, t, u);
    p.text(Pos2::new(cx, 98.0 * u), Align2::CENTER_CENTER, &pl::spaced("A JOURNAL OF SLEEP", 2), pl::caps(14.0 * u), a(DIM, k));
    p.text(Pos2::new(cx, 150.0 * u), Align2::CENTER_CENTER, "Dreamscape", pl::roman(86.0 * u), a(PAPER, k));
    pl::rule(p, Pos2::new(cx, 202.0 * u), 150.0 * u, a(RUBRIC, 0.85 * k), u);
    p.text(Pos2::new(cx, 226.0 * u), Align2::CENTER_CENTER, "You are asleep. You know you are asleep. Find a way out.", pl::italic(20.0 * u), a(PAPER, 0.78 * k));
    // The contents.
    let r = title_rows(f);
    let w = 440.0 * u;
    let size = (18.0 * u).min((m.h - 262.0 * u - 92.0 * u) / (r.len() as f32 * 1.35));
    rows(p, Pos2::new(cx - w * 0.5, 262.0 * u), w, &r, f.cursor, size, PAPER, t);
    // The foot of the page.
    let b = &f.save.booklet;
    key_hints(p, Pos2::new(cx, m.h - 56.0 * u), &[("\u{2191}\u{2193}", "choose"), ("\u{2190}\u{2192}", "change"), ("ENTER", "select"), ("F1", "controls")], 15.0 * u, a(DIM, 0.95), u);
    pl::hairline(p, Pos2::new(cx - 220.0 * u, m.h - 38.0 * u), Pos2::new(cx + 220.0 * u, m.h - 38.0 * u), a(DIM, 0.4), u);
    p.text(Pos2::new(cx, m.h - 22.0 * u), Align2::CENTER_CENTER, &format!("{} dust  \u{00b7}  {} cards  \u{00b7}  deepest {}", b.dust, b.cards.len(), b.best_depth), pl::italic(16.0 * u), a(GOLD, 0.95));
    toasts(p, m, f);
}

// ------------------------------------------------------------------ pick

pub fn draw_pick(p: &Painter, m: &Metrics, f: &Flow, t: f32) {
    let Some(run) = f.run.as_ref() else { return };
    let u = m.u;
    let ink = ink(f);
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, a(Color32::BLACK, 0.55));
    let k = (f.screen_t / 0.3).clamp(0.0, 1.0);
    text(p, Pos2::new(m.w * 0.5, 50.0 * u), Align2::CENTER_TOP, if f.picks_after_nightmare { "YOU BEAT THE NIGHTMARE. TAKE SOMETHING STRANGE." } else { "THE DREAM LETS YOU KEEP ONE THING" }, 36.0 * u, a(ink, k));
    let n = f.picks.len().max(1);
    let cw = (m.w * 0.78 / n as f32).min(330.0 * u);
    let gap = 24.0 * u;
    let total = cw * n as f32 + gap * (n as f32 - 1.0);
    for (i, pk) in f.picks.iter().enumerate() {
        let sel = i == f.cursor;
        let x = m.w * 0.5 - total * 0.5 + i as f32 * (cw + gap);
        let lift = if sel { -14.0 * u } else { 0.0 } + (1.0 - k) * 40.0 * u;
        let r = Rect::from_min_size(Pos2::new(x, 150.0 * u + lift), Vec2::new(cw, 330.0 * u));
        let col = match pk {
            Pick::Cursed(..) => RED,
            Pick::Pact(_) => GOLD,
            _ => rarity_color(pk.rarity()),
        };
        panel(p, r, a(col, if sel { 1.0 } else { 0.55 }), u);
        if sel {
            p.rect_stroke(r.expand(4.0 * u), 0.0, Stroke::new(2.0 * u, a(col, 0.5 + 0.3 * (t * 6.0).sin())));
        }
        let (kind, name_col) = match pk {
            Pick::Ability(_) => ("ABILITY", CYAN),
            Pick::Cursed(..) => ("CURSED", RED),
            Pick::Pact(_) => ("PACT", GOLD),
            Pick::Boon(_) => ("UPGRADE", PAPER),
        };
        text(p, r.left_top() + Vec2::new(14.0 * u, 12.0 * u), Align2::LEFT_TOP, &format!("{}  ·  {}", i + 1, kind), 20.0 * u, a(col, 0.9));
        text(p, r.right_top() + Vec2::new(-14.0 * u, 12.0 * u), Align2::RIGHT_TOP, pk.rarity().name(), 18.0 * u, a(col, 0.8));
        // A seal: a lozenge in two rings, engraved.
        let seal = r.center_top() + Vec2::new(0.0, 82.0 * u);
        p.circle_stroke(seal, 30.0 * u, Stroke::new(1.0 * u, a(col, 0.7)));
        p.circle_stroke(seal, 26.0 * u, Stroke::new(1.0 * u, a(col, 0.35)));
        pl::lozenge(p, seal, 18.0 * u, a(col, 0.9));
        pl::lozenge_open(p, seal, 18.0 * u, a(PAPER, 0.8), u);
        let nh = wrap_center(p, r.left_top() + Vec2::new(cw * 0.5, 128.0 * u), cw - 28.0 * u, &name_of(pk), 30.0 * u, name_col);
        pl::rule(p, r.left_top() + Vec2::new(cw * 0.5, 138.0 * u + nh), cw * 0.3, a(col, 0.6), u);
        wrap(p, r.left_top() + Vec2::new(18.0 * u, 152.0 * u + nh), cw - 36.0 * u, &pk.text(), 22.0 * u, a(PAPER, 0.92));
    }
    // Footer.
    let reroll = format!("reroll ({} left)", run.rerolls);
    let mut hints: Vec<(&str, &str)> = vec![("\u{2190}\u{2192}", "choose"), ("ENTER", "take")];
    if run.pact_fx().no_reroll_skip {
        hints.push(("\u{2014}", "no regrets: no reroll, no skip"));
    } else {
        if run.rerolls > 0 {
            hints.push(("R", &reroll));
        }
        hints.push(("X", "skip for 5 dust"));
    }
    key_hints(p, Pos2::new(m.w * 0.5, 522.0 * u), &hints, 20.0 * u, a(PAPER, 0.85), u);
    // The build so far.
    let mut line = String::new();
    for (b, c) in tally(&run.boons) {
        line += &format!("{}{}   ", b.name(), if c > 1 { format!(" x{c}") } else { String::new() });
    }
    for ab in run.abilities.iter().flatten() {
        line += &format!("[{}]   ", ab.name());
    }
    if !line.is_empty() {
        wrap_center(p, Pos2::new(m.w * 0.5, 560.0 * u), m.w * 0.8, &format!("you carry: {line}"), 22.0 * u, a(DIM, 0.95));
    }
    if !run.banes.is_empty() {
        let s = run.banes.iter().map(|b| b.name()).collect::<Vec<_>>().join(", ");
        text(p, Pos2::new(m.w * 0.5, 640.0 * u), Align2::CENTER_TOP, &format!("curses: {s}"), 20.0 * u, a(RED, 0.8));
    }
}

fn name_of(pk: &Pick) -> String {
    pk.name()
}

fn tally(v: &[Boon]) -> Vec<(Boon, usize)> {
    let mut out: Vec<(Boon, usize)> = vec![];
    for b in v {
        if let Some(e) = out.iter_mut().find(|e| e.0 == *b) {
            e.1 += 1;
        } else {
            out.push((*b, 1));
        }
    }
    out
}

pub fn draw_moth(p: &Painter, m: &Metrics, f: &Flow, t: f32) {
    let Some(run) = f.run.as_ref() else { return };
    let u = m.u;
    let ink = ink(f);
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, a(crate::plate::NIGHT, 0.82));
    star_field(p, m, t);
    text(p, Pos2::new(m.w * 0.5, 40.0 * u), Align2::CENTER_TOP, "THE MOTH'S ROOM", 40.0 * u, ink);
    text(p, Pos2::new(m.w * 0.5, 90.0 * u), Align2::CENTER_TOP, &format!("{} dust to spend", run.dust_bonus), 26.0 * u, GOLD);
    // The moth, drawn from a few soft shapes, with a speech line.
    let c = Pos2::new(m.w * 0.5, 190.0 * u + 4.0 * u * (t * 2.0).sin());
    for s in [-1.0f32, 1.0] {
        p.add(egui::Shape::convex_polygon(vec![c, c + Vec2::new(s * 70.0 * u, -34.0 * u), c + Vec2::new(s * 58.0 * u, 26.0 * u)], a(Color32::from_rgb(190, 170, 230), 0.8), Stroke::NONE));
    }
    p.rect_filled(Rect::from_center_size(c, Vec2::new(12.0 * u, 46.0 * u)), 0.0, PAPER);
    text(p, Pos2::new(m.w * 0.5, 232.0 * u), Align2::CENTER_TOP, &format!("\"{}\"", crate::moth::LINES[f.moth_line % 4]), 22.0 * u, a(PAPER, 0.85));
    let n = f.moth_stock.len();
    let mut r: Vec<Row> = f.moth_stock.iter().map(|(pk, cost)| Row { label: name_of(pk), value: format!("{cost} dust"), enabled: run.dust_bonus >= *cost }).collect();
    r.push(Row { label: "REROLL THE SHELF".into(), value: format!("{} dust", crate::moth::reroll_cost(f.moth_rerolls)), enabled: run.dust_bonus >= crate::moth::reroll_cost(f.moth_rerolls) });
    r.push(Row { label: if n == 0 { "THE MOTH HAS NOTHING LEFT. LEAVE".into() } else { "LEAVE".into() }, value: String::new(), enabled: true });
    rows(p, Pos2::new(m.w * 0.5 - 320.0 * u, 285.0 * u), 640.0 * u, &r, f.cursor, 28.0 * u, ink, t);
    if let Some((pk, _)) = f.moth_stock.get(f.cursor) {
        wrap_center(p, Pos2::new(m.w * 0.5, m.h - 120.0 * u), m.w * 0.6, &pk.text(), 22.0 * u, a(PAPER, 0.9));
    }
    text(p, Pos2::new(m.w * 0.5, m.h - 40.0 * u), Align2::CENTER_BOTTOM, "up/down choose   ENTER buy", 20.0 * u, a(DIM, 0.8));
}

pub fn draw_event(p: &Painter, m: &Metrics, f: &Flow, t: f32) {
    let Some(i) = f.event else { return };
    let ev = &EVENTS[i];
    let u = m.u;
    let ink = ink(f);
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, a(Color32::BLACK, 0.7));
    text(p, Pos2::new(m.w * 0.5, 120.0 * u), Align2::CENTER_TOP, ev.title, 44.0 * u, ink);
    wrap_center(p, Pos2::new(m.w * 0.5, 200.0 * u), m.w * 0.5, ev.text, 28.0 * u, a(PAPER, 0.9));
    let r = vec![
        Row { label: ev.a.0.into(), value: String::new(), enabled: true },
        Row { label: ev.b.0.into(), value: String::new(), enabled: true },
    ];
    rows(p, Pos2::new(m.w * 0.5 - 220.0 * u, 380.0 * u), 440.0 * u, &r, f.cursor, 32.0 * u, ink, t);
    text(p, Pos2::new(m.w * 0.5, m.h - 50.0 * u), Align2::CENTER_BOTTOM, "up/down choose   ENTER", 22.0 * u, a(DIM, 0.8));
}

pub fn draw_wake_door(p: &Painter, m: &Metrics, f: &Flow, t: f32) {
    let Some(run) = f.run.as_ref() else { return };
    let u = m.u;
    let k = (f.screen_t / 0.8).clamp(0.0, 1.0);
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, a(Color32::from_rgb(235, 238, 255), 0.12 + 0.55 * k));
    let door = Rect::from_center_size(Pos2::new(m.w * 0.5, 220.0 * u), Vec2::new(110.0 * u, 190.0 * u));
    p.rect_filled(door.expand(10.0 * u + 4.0 * (t * 2.0).sin()), 0.0, a(Color32::WHITE, 0.25));
    p.rect_filled(door, 0.0, Color32::WHITE);
    text(p, Pos2::new(m.w * 0.5, 345.0 * u), Align2::CENTER_TOP, "THE WAKE DOOR", 42.0 * u, Color32::from_rgb(40, 40, 70));
    let dark = Color32::from_rgb(30, 30, 60);
    text(p, Pos2::new(m.w * 0.5, 392.0 * u), Align2::CENTER_TOP, &format!("{} lucidity shards. You could wake now.", run.shards), 26.0 * u, dark);
    let mut r = run.clone();
    let wake = r.payout();
    r.go_deeper();
    let deeper = r.payout();
    let rows_v = vec![
        Row { label: "WAKE UP".into(), value: format!("≈ {wake} dust") , enabled: true },
        Row { label: "GO DEEPER".into(), value: format!("{} more shards, ≈ {deeper}+ dust", 3) , enabled: true },
    ];
    rows(p, Pos2::new(m.w * 0.5 - 300.0 * u, 450.0 * u), 600.0 * u, &rows_v, f.cursor, 34.0 * u, dark, t);
    text(p, Pos2::new(m.w * 0.5, 560.0 * u), Align2::CENTER_TOP, "Going deeper steepens the climb, and the dust grows with it. Waking keeps your dreams as cards.", 22.0 * u, dark);
}

// ------------------------------------------------------------------ waking

pub fn draw_summary(p: &Painter, m: &Metrics, f: &Flow, t: f32) {
    let Some(rep) = f.report.as_ref() else { return };
    let u = m.u;
    let ink = ink(f);
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, a(Color32::BLACK, 0.8));
    text(p, Pos2::new(m.w * 0.5, 50.0 * u), Align2::CENTER_TOP, if f.woke_early { "YOU SLIPPED OUT OF THE DREAM" } else { "YOU WAKE UP" }, 56.0 * u, ink);
    text(p, Pos2::new(m.w * 0.5, 110.0 * u), Align2::CENTER_TOP, &format!("depth {}{}", rep.depth, if rep.new_best { "   NEW BEST" } else { "" }), 30.0 * u, GOLD);
    if let Some(c) = f.last_code.as_ref() {
        text(p, Pos2::new(m.w - 40.0 * u, m.h - 28.0 * u), Align2::RIGHT_BOTTOM, &format!("dream code  {c}"), 22.0 * u, a(GOLD, 0.9));
    }
    let x = m.w * 0.5 - 250.0 * u;
    let mut y = 190.0 * u;
    let mut line = |l: &str, v: String, col: Color32| {
        text(p, Pos2::new(x, y), Align2::LEFT_TOP, l, 28.0 * u, a(PAPER, 0.85));
        text(p, Pos2::new(x + 500.0 * u, y), Align2::RIGHT_TOP, &v, 28.0 * u, col);
        y += 34.0 * u;
    };
    line("the run", format!("+{}", rep.run_dust), ink);
    line("dreams you forgot, as dust", format!("+{}", rep.card_dust), ink);
    line("TOTAL DUST", format!("+{}", rep.dust), GOLD);
    line("packs waiting", format!("{}", f.offers.len()), CYAN);
    if let Some((score, best)) = f.last_score {
        line(if best { "score  (DAILY BEST)" } else { "score" }, format!("{score}"), if best { GOLD } else { ink });
    }
    let ls = f.save.ladder_shards;
    match crate::route::next_rung(ls) {
        Some((n, r)) => line("lifetime shards", format!("{ls} / {n}: {}", r.name()), CYAN),
        None => line("lifetime shards", format!("{ls} · every rung"), CYAN),
    }
    y += 12.0 * u;
    for id in &rep.new_achievements {
        if let Some(ac) = ACHIEVEMENTS.iter().find(|a| a.id == *id) {
            text(p, Pos2::new(x, y), Align2::LEFT_TOP, &format!("* {} — {}", ac.name, ac.text), 22.0 * u, GOLD);
            y += 26.0 * u;
        }
    }
    text(p, Pos2::new(m.w * 0.5, m.h - 60.0 * u), Align2::CENTER_BOTTOM, if (t * 2.0) as i32 % 2 == 0 { "ENTER: to the packs" } else { "" }, 26.0 * u, a(PAPER, 0.9));
}

pub fn draw_cards(p: &Painter, m: &Metrics, f: &Flow, t: f32) {
    crate::pack_ui::draw_opening(p, m, f, t)
}

pub fn draw_packs(p: &Painter, m: &Metrics, f: &Flow, t: f32) {
    crate::pack_ui::draw_packs(p, m, f, t)
}

// ------------------------------------------------------------------ meta screens

fn frame_title(p: &Painter, m: &Metrics, title: &str, sub: &str, f: &Flow) {
    let u = m.u;
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, a(pl::NIGHT, 0.8));
    // A running head, as at the top of a book's page: the title in spaced small capitals over a rule.
    let r = p.text(Pos2::new(60.0 * u, 34.0 * u), Align2::LEFT_TOP, &pl::spaced(&pl::sc(title), 1), pl::caps(40.0 * u), ink(f));
    if !sub.is_empty() {
        p.text(Pos2::new(m.w - 60.0 * u, r.bottom() - 4.0 * u), Align2::RIGHT_BOTTOM, sub, pl::italic(22.0 * u), GOLD);
    }
    pl::hairline(p, Pos2::new(60.0 * u, r.bottom() + 8.0 * u), Pos2::new(m.w - 60.0 * u, r.bottom() + 8.0 * u), a(PAPER, 0.35), u);
    pl::lozenge(p, Pos2::new(60.0 * u, r.bottom() + 8.0 * u), 3.5 * u, a(RUBRIC, 0.9));
    let kr = pl::keycap(p, Pos2::new(60.0 * u, m.h - 30.0 * u), "ESC", 12.0 * u, a(DIM, 0.9), u);
    p.text(Pos2::new(kr.right() + 6.0 * u, m.h - 30.0 * u), Align2::LEFT_CENTER, "back", pl::italic(17.0 * u), a(DIM, 0.9));
}

pub const STORE_TABS: [&str; 4] = ["PERKS", "RELICS", "LOTTERY", "TICKETS"];

fn tab_bar(p: &Painter, m: &Metrics, f: &Flow) {
    let u = m.u;
    let mut x = 60.0 * u;
    for (i, name) in STORE_TABS.iter().enumerate() {
        let on = i == f.store_tab;
        let r = text(p, Pos2::new(x, 98.0 * u), Align2::LEFT_TOP, name, 28.0 * u, if on { ink(f) } else { a(DIM, 0.8) });
        if on {
            p.rect_filled(Rect::from_min_size(Pos2::new(x, 98.0 * u + r.height() + 2.0 * u), Vec2::new(r.width(), 3.0 * u)), 0.0, ink(f));
        }
        x += r.width() + 40.0 * u;
    }
    text(p, Pos2::new(m.w - 60.0 * u, 104.0 * u), Align2::RIGHT_TOP, "Q / E switch tabs", 20.0 * u, a(DIM, 0.8));
}

pub fn relic_color(r: crate::relics::RelicRarity) -> Color32 {
    use crate::relics::RelicRarity::*;
    match r {
        Cracked => Color32::from_rgb(170, 160, 150),
        Worn => Color32::from_rgb(120, 190, 140),
        Pristine => Color32::from_rgb(110, 190, 255),
        Mythic => Color32::from_rgb(255, 170, 70),
    }
}

/// A relic's little picture: its shape in its dream's colours, in a frame of its rarity.
pub fn draw_relic_icon(p: &Painter, c: Pos2, size: f32, rel: &crate::relics::Relic, t: f32) {
    let rc = relic_color(rel.rarity);
    let col = rgb(rel.theme.spec().accent);
    let r = Rect::from_center_size(c, Vec2::splat(size));
    p.rect_filled(r, 0.0, a(Color32::BLACK, 0.55));
    p.rect_stroke(r, 0.0, Stroke::new(2.0, rc));
    let s = size * (0.22 + rel.scale_pct as f32 / 100.0 * 0.6);
    let ink = Stroke::new(2.0, a(Color32::WHITE, 0.7));
    match rel.shape % 11 {
        0 => {
            p.rect(Rect::from_center_size(c, Vec2::splat(s * 1.4)), 2.0, col, ink);
        }
        1 => diamond(p, c, s * 0.9, col, Some(Color32::WHITE)),
        2 => {
            p.circle(c, s * 0.7, col, ink);
        }
        3 => {
            p.rect(Rect::from_center_size(c, Vec2::new(s * 0.8, s * 1.6)), s * 0.3, col, ink);
        }
        4 => {
            p.add(Shape::convex_polygon(vec![c + Vec2::new(0.0, -s), c + Vec2::new(s * 0.8, s * 0.8), c + Vec2::new(-s * 0.8, s * 0.8)], col, ink));
        }
        5 => {
            p.circle_stroke(c, s * 0.75, Stroke::new(s * 0.35, col));
            p.circle_stroke(c, s * 0.95, ink);
        }
        6 => {
            p.rect(Rect::from_center_size(c + Vec2::new(0.0, s * 0.3), Vec2::new(s * 1.4, s * 1.0)), 1.0, col, ink);
            p.circle_filled(c + Vec2::new(0.0, s * 0.1), s * 0.45, a(Color32::BLACK, 0.9));
        }
        7 => {
            for (dx, dy, k) in [(-0.5, 0.1, 0.55), (0.0, -0.2, 0.7), (0.5, 0.15, 0.5)] {
                p.circle(c + Vec2::new(dx * s, dy * s), s * k, col, ink);
            }
        }
        8 => {
            p.circle_filled(c, s * 0.85, col);
            p.circle_filled(c + Vec2::new(s * 0.4, -s * 0.15), s * 0.7, Color32::from_rgb(20, 18, 28));
        }
        9 => {
            p.add(Shape::convex_polygon(vec![c + Vec2::new(-s, -s * 0.4), c + Vec2::new(s, -s * 0.4), c + Vec2::new(s * 0.2, s * 0.9)], col, ink));
        }
        _ => {
            for k in 0..3 {
                let kk = k as f32;
                p.rect_filled(Rect::from_min_size(c + Vec2::new(-s * 0.9 + kk * s * 0.6, s * 0.7 - kk * s * 0.6 - s * 0.3), Vec2::new(s * 0.6, s * 0.3 + kk * s * 0.6)), 0.0, col);
            }
        }
    }
    if rel.foil {
        let sweep = ((t * 0.6) % 1.0) * size * 1.6 - size * 0.3;
        p.rect_filled(Rect::from_min_size(Pos2::new(r.min.x + sweep, r.min.y), Vec2::new(size * 0.12, size)).intersect(r), 0.0, a(Color32::WHITE, 0.35));
    }
}

fn draw_relic_detail(p: &Painter, m: &Metrics, f: &Flow, rel: &crate::relics::Relic, t: f32) {
    let u = m.u;
    let x = m.w * 0.56;
    let r = Rect::from_min_size(Pos2::new(x, 150.0 * u), Vec2::new(m.w - x - 60.0 * u, 360.0 * u));
    panel(p, r, a(relic_color(rel.rarity), 0.9), u);
    draw_relic_icon(p, r.center_top() + Vec2::new(0.0, 70.0 * u), 110.0 * u, rel, t);
    wrap_center(p, r.center_top() + Vec2::new(0.0, 140.0 * u), r.width() - 30.0 * u, &rel.name, 28.0 * u, PAPER);
    text(p, r.center_top() + Vec2::new(0.0, 196.0 * u), Align2::CENTER_TOP, &format!("{}{}  ·  {}", rel.rarity.name(), if rel.foil { "  FOIL" } else { "" }, rel.theme.spec().name), 20.0 * u, relic_color(rel.rarity));
    wrap_center(p, r.center_top() + Vec2::new(0.0, 230.0 * u), r.width() - 40.0 * u, &rel.summary(), 22.0 * u, GOLD);
    wrap_center(p, r.center_top() + Vec2::new(0.0, 300.0 * u), r.width() - 40.0 * u, &format!("\"{}\"", rel.flavour), 20.0 * u, a(DIM, 0.95));
    let carried = f.save.equipped == Some(rel.id);
    text(p, r.center_bottom() + Vec2::new(0.0, -14.0 * u), Align2::CENTER_BOTTOM, if carried { "CARRIED  ·  ENTER put down" } else { "ENTER carry   ·   X scrap" }, 20.0 * u, a(PAPER, 0.8));
}

pub fn draw_store(p: &Painter, m: &Metrics, f: &Flow, t: f32) {
    let u = m.u;
    let b = &f.save.booklet;
    frame_title(p, m, "THE LUCID STORE", &format!("{} dust", b.dust), f);
    tab_bar(p, m, f);
    let date = &f.date;
    match f.store_tab {
        1 => {
            let sv = &f.save;
            let st = &sv.relic_state;
            text(p, Pos2::new(60.0 * u, 150.0 * u), Align2::LEFT_TOP, &format!("PULL A RELIC   {} dust", crate::shop::RELIC_PULL_COST), 30.0 * u, if f.cursor == 0 { ink(f) } else { a(PAPER, 0.85) });
            if f.cursor == 0 {
                p.rect_stroke(Rect::from_min_size(Pos2::new(50.0 * u, 144.0 * u), Vec2::new(m.w * 0.5 - 40.0 * u, 42.0 * u)), 0.0, Stroke::new(2.0 * u, a(ink(f), 0.5 + 0.3 * (t * 6.0).sin())));
            }
            let (_, fin) = crate::relics::rarity_tables(st);
            text(p, Pos2::new(60.0 * u, 196.0 * u), Align2::LEFT_TOP, &format!("odds  cracked {:.0}%  worn {:.0}%  pristine {:.0}%  mythic {:.1}%", fin[0] * 100.0, fin[1] * 100.0, fin[2] * 100.0, fin[3] * 100.0), 18.0 * u, a(DIM, 0.95));
            text(p, Pos2::new(60.0 * u, 218.0 * u), Align2::LEFT_TOP, &format!("a mythic is guaranteed in {} pulls  ·  featured: {}  ·  foil 1 in 36", (crate::relics::HARD_PITY - st.since_mythic).max(1), sv.featured_relic(date).spec().name), 18.0 * u, a(DIM, 0.95));
            let cols = 5usize;
            let cell = 74.0 * u;
            for (k, rel) in sv.relics.iter().enumerate() {
                let (c, r) = (k % cols, k / cols);
                if r > 5 {
                    break;
                }
                let ctr = Pos2::new(60.0 * u + cell * 0.5 + c as f32 * (cell + 8.0 * u), 280.0 * u + cell * 0.5 + r as f32 * (cell + 8.0 * u));
                draw_relic_icon(p, ctr, cell, rel, t);
                if sv.equipped == Some(rel.id) {
                    diamond(p, ctr + Vec2::new(cell * 0.38, -cell * 0.38), 8.0 * u, GOLD, None);
                }
                if f.cursor == k + 1 {
                    p.rect_stroke(Rect::from_center_size(ctr, Vec2::splat(cell + 8.0 * u)), 0.0, Stroke::new(2.0 * u, a(Color32::WHITE, 0.6 + 0.3 * (t * 6.0).sin())));
                }
            }
            if sv.relics.is_empty() {
                text(p, Pos2::new(60.0 * u, 300.0 * u), Align2::LEFT_TOP, "Your case is empty. One relic comes along on a run.", 22.0 * u, a(DIM, 0.9));
            }
            if f.cursor >= 1 {
                if let Some(rel) = sv.relics.get(f.cursor - 1) {
                    draw_relic_detail(p, m, f, rel, t);
                }
            }
        }
        2 => {
            let sv = &f.save;
            let o = crate::retention::odds(&sv.lottery, 0.0);
            let today = crate::shop::day_number(date);
            let theme = crate::retention::pullable_themes()[f.store_theme % crate::retention::pullable_themes().len()];
            let rows_v = vec![
                Row { label: format!("PULL A CARD   {} dust", crate::retention::PULL_COST), value: format!("featured: {}", sv.featured_card(date).spec().name), enabled: b.dust >= crate::retention::PULL_COST },
                Row { label: "DAILY FORTUNE".into(), value: if sv.fortune.available(today) { format!("free  ·  streak bonus +{:.1}%", sv.fortune.nudge(today) * 100.0) } else { "come back tomorrow".into() }, enabled: sv.fortune.available(today) },
                Row { label: format!("SPARK PICK   {} / {} sparks", sv.lottery.sparks, crate::retention::SPARKS_FOR_PICK), value: format!("< {} >", theme.spec().name), enabled: crate::retention::spark_pick_ready(&sv.lottery) },
            ];
            rows(p, Pos2::new(80.0 * u, 160.0 * u), m.w - 160.0 * u, &rows_v, f.cursor, 28.0 * u, ink(f), t);
            let y = 290.0 * u;
            text(p, Pos2::new(80.0 * u, y), Align2::LEFT_TOP, "THE ODDS, EXACTLY", 26.0 * u, ink(f));
            for (k, r) in crate::retention::PULL_RARITIES.iter().enumerate() {
                text(p, Pos2::new(80.0 * u, y + 40.0 * u + k as f32 * 30.0 * u), Align2::LEFT_TOP, &format!("{:<10} {:>5.1}%", r.name(), o.rarity[k] * 100.0), 24.0 * u, card_color(*r));
            }
            text(p, Pos2::new(80.0 * u, y + 200.0 * u), Align2::LEFT_TOP, &format!("foil 1 in 48  ·  no lucid or better in {} pulls  ·  lucid is guaranteed by pull {}, prophetic by {}", sv.lottery.since_lucid, crate::retention::HARD_PITY_LUCID, crate::retention::HARD_PITY_PROPHETIC), 18.0 * u, a(DIM, 0.95));
        }
        3 => {
            let sv = &f.save;
            let tk = &sv.tickets;
            let rows_v = vec![Row { label: "SCRATCH A TICKET".into(), value: format!("{} tickets", tk.tickets), enabled: tk.tickets > 0 }];
            rows(p, Pos2::new(80.0 * u, 160.0 * u), m.w - 160.0 * u, &rows_v, f.cursor, 30.0 * u, ink(f), t);
            text(p, Pos2::new(80.0 * u, 230.0 * u), Align2::LEFT_TOP, "Tickets come from clean dreams and new achievements. They cannot be bought.", 20.0 * u, a(DIM, 0.95));
            let left = STORE.iter().any(|i| !i.perk && !b.cosmetics.iter().any(|c| c == i.id));
            let w = crate::retention::weights(tk.dry, left);
            text(p, Pos2::new(80.0 * u, 290.0 * u), Align2::LEFT_TOP, "THE PRIZE TABLE, EXACTLY", 26.0 * u, ink(f));
            for (k, (kind, n)) in w.iter().enumerate() {
                text(p, Pos2::new(80.0 * u, 330.0 * u + k as f32 * 30.0 * u), Align2::LEFT_TOP, &format!("{:>3}%   {}", n, kind.label()), 24.0 * u, if *n == 0 { a(DIM, 0.4) } else { PAPER });
            }
            text(p, Pos2::new(80.0 * u, 330.0 * u + 7.0 * 30.0 * u + 10.0 * u), Align2::LEFT_TOP, &format!("{} small prizes in a row; after {} the next one is never the smallest.", tk.dry, crate::retention::TICKET_PITY), 18.0 * u, a(DIM, 0.95));
        }
        _ => {
            text(p, Pos2::new(60.0 * u, 140.0 * u), Align2::LEFT_TOP, "A sleepy moth keeps the shop. It will take dust, and it will not rush you.", 22.0 * u, a(PAPER, 0.8));
            let rows_v: Vec<Row> = STORE
                .iter()
                .map(|it| {
                    let owned = !it.perk && b.cosmetics.iter().any(|c| c == it.id);
                    let charges = b.perks.get(it.id).copied().unwrap_or(0);
                    Row {
                        label: it.name.into(),
                        value: if owned {
                            if equipped(b, it.id) { "EQUIPPED".into() } else { "OWNED (ENTER: equip)".into() }
                        } else if it.perk && charges > 0 {
                            format!("{} dust   ·   {} runs left", it.price, charges)
                        } else {
                            format!("{} dust", it.price)
                        },
                        enabled: owned || b.dust >= it.price,
                    }
                })
                .collect();
            rows(p, Pos2::new(80.0 * u, 180.0 * u), m.w - 160.0 * u, &rows_v, f.cursor, 26.0 * u, ink(f), t);
            if let Some(it) = STORE.get(f.cursor) {
                text(p, Pos2::new(80.0 * u, m.h - 80.0 * u), Align2::LEFT_BOTTOM, it.text, 26.0 * u, GOLD);
            }
        }
    }
    toasts(p, m, f);
}

pub fn equipped(b: &Booklet, id: &str) -> bool {
    match id {
        "eye_moss" => b.eye == 1,
        "eye_violet" => b.eye == 2,
        "ink_cyan" => b.ink == 1,
        "ink_rose" => b.ink == 2,
        "ink_gold" => b.ink == 3,
        _ => false,
    }
}

/// Dreams per codex page (two columns), then one page for the things you have met.
pub const CODEX_PER: usize = 24;

pub fn codex_pages() -> usize {
    (ALL_THEMES.len() + CODEX_PER - 1) / CODEX_PER + 1
}

pub fn draw_codex(p: &Painter, m: &Metrics, f: &Flow, _t: f32) {
    let u = m.u;
    let b = &f.save.booklet;
    let seen = ALL_THEMES.iter().filter(|t| b.seen_dream(**t).is_some()).count();
    frame_title(p, m, "CODEX", &format!("{seen}/{} dreams", ALL_THEMES.len()), f);
    let cols = 2;
    let rows = CODEX_PER / cols;
    let cw = (m.w - 160.0 * u) / cols as f32;
    let pages = codex_pages();
    let page = f.page.min(pages - 1);
    let top = 108.0 * u;
    if page + 1 < pages {
        for (i, th) in ALL_THEMES.iter().enumerate().skip(page * CODEX_PER).take(CODEX_PER) {
            let j = i - page * CODEX_PER;
            let (c, r) = (j / rows, j % rows);
            let pos = Pos2::new(80.0 * u + c as f32 * cw, top + r as f32 * 46.0 * u);
            let s = th.spec();
            match b.seen_dream(*th) {
                Some(d) => {
                    p.rect_filled(Rect::from_min_size(pos, Vec2::new(6.0 * u, 34.0 * u)), 0.0, rgb(s.accent));
                    text(p, pos + Vec2::new(16.0 * u, 0.0), Align2::LEFT_TOP, s.name, 19.0 * u, PAPER);
                    text(p, pos + Vec2::new(cw - 40.0 * u, 0.0), Align2::RIGHT_TOP, &format!("best {d}"), 16.0 * u, GOLD);
                    let blurb = p.layout_no_wrap(s.blurb.to_string(), FontId::proportional(13.0 * u), a(DIM, 0.95));
                    let clip = Rect::from_min_size(pos + Vec2::new(16.0 * u, 20.0 * u), Vec2::new(cw - 60.0 * u, 18.0 * u));
                    p.with_clip_rect(clip).galley(clip.min, blurb, a(DIM, 0.95));
                }
                None => {
                    p.rect_filled(Rect::from_min_size(pos, Vec2::new(6.0 * u, 34.0 * u)), 0.0, a(DIM, 0.3));
                    text(p, pos + Vec2::new(16.0 * u, 0.0), Align2::LEFT_TOP, "? ? ?", 19.0 * u, a(DIM, 0.6));
                    if th.is_secret() {
                        text(p, pos + Vec2::new(16.0 * u, 20.0 * u), Align2::LEFT_TOP, "only by going deeper", 13.0 * u, a(DIM, 0.5));
                    }
                }
            }
        }
    } else {
        text(p, Pos2::new(80.0 * u, top), Align2::LEFT_TOP, "THINGS YOU HAVE MET", 24.0 * u, ink(f));
        let mut y = top + 40.0 * u;
        for k in ALL_FOES.iter() {
            if b.foes_met.contains(k) {
                text(p, Pos2::new(80.0 * u, y), Align2::LEFT_TOP, k.name(), 18.0 * u, PAPER);
                y += wrap(p, Pos2::new(300.0 * u, y + 1.0 * u), m.w - 380.0 * u, k.blurb(), 16.0 * u, a(DIM, 0.95)).max(20.0 * u) + 8.0 * u;
            } else {
                text(p, Pos2::new(80.0 * u, y), Align2::LEFT_TOP, "? ? ?", 18.0 * u, a(DIM, 0.6));
                y += 28.0 * u;
            }
        }
    }
    text(p, Pos2::new(m.w * 0.5, m.h - 28.0 * u), Align2::CENTER_BOTTOM, &format!("< page {} / {} >", page + 1, pages), 18.0 * u, a(DIM, 0.85));
}

pub fn draw_booklet(p: &Painter, m: &Metrics, f: &Flow, _t: f32) {
    let u = m.u;
    let b = &f.save.booklet;
    frame_title(p, m, "THE BOOKLET", &format!("{} / 100 cards", b.cards.len()), f);
    let per = 8usize;
    let pages = ((b.cards.len() + per - 1) / per).max(1);
    let page = f.page.min(pages - 1);
    if b.cards.is_empty() {
        text(p, Pos2::new(m.w * 0.5, m.h * 0.45), Align2::CENTER_CENTER, "Nothing pressed yet. Wake up, and some dreams will stay.", 28.0 * u, a(DIM, 0.9));
    }
    let cw = (m.w - 160.0 * u) / 4.0 - 14.0 * u;
    let ch = 190.0 * u;
    for (k, c) in b.cards.iter().skip(page * per).take(per).enumerate() {
        let (col, row) = (k % 4, k / 4);
        let r = Rect::from_min_size(Pos2::new(80.0 * u + col as f32 * (cw + 14.0 * u), 110.0 * u + row as f32 * (ch + 16.0 * u)), Vec2::new(cw, ch));
        let rc = card_color(c.rarity);
        panel(p, r, rc, u);
        wrap_center(p, r.left_top() + Vec2::new(cw * 0.5, 10.0 * u), cw - 16.0 * u, &c.name, 20.0 * u, PAPER);
        text(p, r.center() + Vec2::new(0.0, 10.0 * u), Align2::CENTER_CENTER, c.theme.spec().name, 20.0 * u, rgb(c.theme.spec().accent));
        text(p, r.center() + Vec2::new(0.0, 36.0 * u), Align2::CENTER_CENTER, &format!("{} · depth {}", c.rarity.name(), c.depth), 18.0 * u, rc);
        text(p, r.left_bottom() + Vec2::new(10.0 * u, -8.0 * u), Align2::LEFT_BOTTOM, &format!("DREAD {}", c.dread), 18.0 * u, RED);
        text(p, r.right_bottom() + Vec2::new(-10.0 * u, -8.0 * u), Align2::RIGHT_BOTTOM, &format!("DRIFT {}", c.drift), 18.0 * u, CYAN);
    }
    text(p, Pos2::new(m.w * 0.5, m.h - 28.0 * u), Align2::CENTER_BOTTOM, &format!("< page {} / {} >", page + 1, pages), 24.0 * u, PAPER);
}


// ------------------------------------------------------------------ loadout

pub fn draw_loadout(p: &Painter, m: &Metrics, f: &Flow, t: f32) {
    let u = m.u;
    let b = &f.save.booklet;
    let chosen = &f.save.deck_ids;
    frame_title(p, m, "THE DECK", &format!("{} / {} cards", chosen.len(), crate::deck::DECK_MAX), f);
    let faces: Vec<crate::cards::HandFace> = chosen.iter().filter_map(|&i| f.hand_face(i)).collect();
    let best = crate::cards::best_in_deck(&faces);
    text(p, Pos2::new(m.w * 0.5, 82.0 * u), Align2::CENTER_TOP, &format!("best hand with this deck: {}  {}", best.name(), best.mult_label()), 24.0 * u, GOLD);
    if b.cards.is_empty() {
        text(p, Pos2::new(m.w * 0.5, m.h * 0.45), Align2::CENTER_CENTER, "No cards yet. Wake up, and some dreams will stay.", 28.0 * u, a(DIM, 0.9));
        return;
    }
    let per = 8usize;
    let page = f.loadout_cursor / per;
    let cw = (m.w - 160.0 * u) / 4.0 - 14.0 * u;
    let ch = 190.0 * u;
    for (k, c) in b.cards.iter().enumerate().skip(page * per).take(per) {
        let slot = k - page * per;
        let (col, row) = (slot % 4, slot / 4);
        let r = Rect::from_min_size(Pos2::new(80.0 * u + col as f32 * (cw + 14.0 * u), 130.0 * u + row as f32 * (ch + 16.0 * u)), Vec2::new(cw, ch));
        let rc = card_color(c.rarity);
        let on = chosen.contains(&(k as u32));
        panel(p, r, a(rc, if on { 1.0 } else { 0.55 }), u);
        if on {
            p.rect_filled(r, 0.0, a(CYAN, 0.08));
            diamond(p, r.right_top() + Vec2::new(-16.0 * u, 16.0 * u), 9.0 * u, CYAN, None);
        }
        if k == f.loadout_cursor {
            p.rect_stroke(r.expand(4.0 * u), 0.0, Stroke::new(2.0 * u, a(Color32::WHITE, 0.6 + 0.3 * (t * 6.0).sin())));
        }
        wrap_center(p, r.left_top() + Vec2::new(cw * 0.5, 10.0 * u), cw - 16.0 * u, &c.name, 18.0 * u, PAPER);
        let pw = crate::cards::power(c.theme);
        let ab = c.fused.and_then(|fz| crate::cards::pair_ability(c.theme, fz)).unwrap_or(pw.active);
        text(p, r.center() + Vec2::new(0.0, 4.0 * u), Align2::CENTER_CENTER, crate::cards::Attribute::of(c.theme).name(), 20.0 * u, rgb(c.theme.spec().accent));
        text(p, r.center() + Vec2::new(0.0, 28.0 * u), Align2::CENTER_CENTER, ab.name(), 22.0 * u, ink(f));
        text(p, r.left_bottom() + Vec2::new(10.0 * u, -8.0 * u), Align2::LEFT_BOTTOM, &format!("{} · {}", c.rarity.name(), c.depth), 16.0 * u, rc);
    }
    if let Some(c) = b.cards.get(f.loadout_cursor) {
        let pw = crate::cards::power(c.theme);
        let ab = c.fused.and_then(|fz| crate::cards::pair_ability(c.theme, fz)).unwrap_or(pw.active);
        text(p, Pos2::new(m.w * 0.5, m.h - 66.0 * u), Align2::CENTER_BOTTOM, &format!("{}: {}   passive: {:?}", ab.name(), ab.text(), pw.passive), 20.0 * u, a(PAPER, 0.85));
    }
    text(p, Pos2::new(m.w * 0.5, m.h - 28.0 * u), Align2::CENTER_BOTTOM, "arrows move   ENTER take or leave   ESC done (3 to 12 cards)", 20.0 * u, a(DIM, 0.9));
}

pub fn draw_achievements(p: &Painter, m: &Metrics, f: &Flow, _t: f32) {
    let u = m.u;
    let b = &f.save.booklet;
    frame_title(p, m, "ACHIEVEMENTS", &format!("{}/{}", b.achievements.len(), ACHIEVEMENTS.len()), f);
    let cols = 2;
    let cw = (m.w - 160.0 * u) / cols as f32;
    for (i, ac) in ACHIEVEMENTS.iter().enumerate() {
        let (c, r) = (i % cols, i / cols);
        let pos = Pos2::new(80.0 * u + c as f32 * cw, 104.0 * u + r as f32 * 46.0 * u);
        let got = b.achievements.iter().any(|x| x == ac.id);
        if got {
            diamond(p, pos + Vec2::new(8.0 * u, 12.0 * u), 8.0 * u, GOLD, None);
            text(p, pos + Vec2::new(24.0 * u, 0.0), Align2::LEFT_TOP, ac.name, 24.0 * u, PAPER);
            text(p, pos + Vec2::new(24.0 * u, 22.0 * u), Align2::LEFT_TOP, ac.text, 17.0 * u, a(DIM, 0.95));
        } else if ac.hidden {
            diamond(p, pos + Vec2::new(8.0 * u, 12.0 * u), 8.0 * u, a(DIM, 0.2), None);
            text(p, pos + Vec2::new(24.0 * u, 0.0), Align2::LEFT_TOP, "hidden", 24.0 * u, a(DIM, 0.5));
        } else {
            diamond(p, pos + Vec2::new(8.0 * u, 12.0 * u), 8.0 * u, a(DIM, 0.25), None);
            text(p, pos + Vec2::new(24.0 * u, 0.0), Align2::LEFT_TOP, ac.name, 24.0 * u, a(DIM, 0.75));
            text(p, pos + Vec2::new(24.0 * u, 22.0 * u), Align2::LEFT_TOP, ac.text, 17.0 * u, a(DIM, 0.6));
        }
    }
}

pub fn settings_rows(s: &Settings) -> Vec<Row> {
    let pct = |v: f32| format!("< {:>3.0}% >", v * 100.0);
    let onoff = |v: bool| format!("< {} >", if v { "on" } else { "off" });
    vec![
        Row { label: "MUSIC".into(), value: pct(s.music), enabled: true },
        Row { label: "SOUND".into(), value: pct(s.sfx), enabled: true },
        Row { label: "FILM GRAIN".into(), value: pct(s.grain), enabled: true },
        Row { label: "VIGNETTE".into(), value: pct(s.vignette), enabled: true },
        Row { label: "CHUNKINESS (render scale)".into(), value: format!("< {:.0}% >", s.res_scale * 100.0), enabled: true },
        Row { label: "REDUCED MOTION".into(), value: onoff(s.reduced_motion), enabled: true },
        Row { label: "HINTS".into(), value: onoff(s.hints), enabled: true },
        Row { label: "GUIDE THREAD".into(), value: onoff(s.thread), enabled: true },
        Row { label: "GUIDE HUM".into(), value: onoff(s.hum), enabled: true },
        Row { label: "DREAM LOOK".into(), value: format!("< {} >", crate::mood::CHOICES[(s.look_style as usize).min(crate::mood::CHOICES.len() - 1)].to_lowercase()), enabled: true },
        Row { label: "LOOK SPEED".into(), value: pct(s.look_speed), enabled: true },
        Row { label: "INVERT LOOK".into(), value: onoff(s.invert_look), enabled: true },
        Row { label: "FIELD OF VIEW".into(), value: format!("< {:.0}° >", s.fov), enabled: true },
        Row { label: "HEAD BOB".into(), value: onoff(s.head_bob), enabled: true },
        Row { label: "SCREEN SHAKE".into(), value: pct(s.shake), enabled: true },
        Row { label: "CROSSHAIR".into(), value: format!("< {} >", ["off", "dot", "cross"][(s.crosshair as usize).min(2)]), enabled: true },
        Row { label: "COLOUR-SAFE MARKERS".into(), value: onoff(s.color_safe), enabled: true },
        Row { label: "BACK".into(), value: String::new(), enabled: true },
    ]
}

pub fn draw_settings(p: &Painter, m: &Metrics, f: &Flow, t: f32) {
    let u = m.u;
    frame_title(p, m, "SETTINGS", "", f);
    let r = settings_rows(&f.save.settings);
    // Shrink the text so every row fits above the footer, however many settings there are.
    let size = (32.0 * u).min((m.h - 140.0 * u - 56.0 * u) / (r.len() as f32 * 1.35));
    rows(p, Pos2::new(120.0 * u, 130.0 * u), m.w - 240.0 * u, &r, f.cursor, size, ink(f), t);
}

pub fn draw_pause(p: &Painter, m: &Metrics, f: &Flow, t: f32) {
    let u = m.u;
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, a(Color32::BLACK, 0.6));
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, a(pl::NIGHT, 0.35));
    p.text(Pos2::new(m.w * 0.5, 150.0 * u), Align2::CENTER_CENTER, "Asleep, briefly", pl::italic(58.0 * u), ink(f));
    pl::rule(p, Pos2::new(m.w * 0.5, 196.0 * u), 130.0 * u, a(RUBRIC, 0.8), u);
    let down = f.sim.as_ref().map_or(false, |s| s.basement.is_some());
    let r: Vec<Row> = ["RESUME", "CONTROLS", "SETTINGS", if down { "GO BACK UP" } else { "SAVE & QUIT TO MENU" }].iter().map(|l| Row { label: l.to_string(), value: String::new(), enabled: true }).collect();
    rows(p, Pos2::new(m.w * 0.5 - 160.0 * u, 240.0 * u), 320.0 * u, &r, f.cursor, 28.0 * u, ink(f), t);
    if let Some(run) = f.run.as_ref() {
        text(p, Pos2::new(m.w * 0.5, 460.0 * u), Align2::CENTER_TOP, &format!("depth {}  ·  {} / {} shards  ·  {}", run.depth, run.shards, run.need, if run.long { "long run" } else { "short run" }), 24.0 * u, a(PAPER, 0.75));
        text(p, Pos2::new(m.w * 0.5, 490.0 * u), Align2::CENTER_TOP, "Quitting resumes from the start of this dream.", 18.0 * u, a(DIM, 0.8));
        if let Some(sim) = f.sim.as_ref() {
            for (i, (l, c)) in objective_rows(sim, ink(f)).iter().enumerate() {
                text(p, Pos2::new(m.w * 0.5, 524.0 * u + i as f32 * 18.0 * u), Align2::CENTER_TOP, l, 14.0 * u, *c);
            }
        }
    }
}

pub fn draw_help(p: &Painter, m: &Metrics, f: &Flow, _t: f32) {
    let u = m.u;
    frame_title(p, m, "CONTROLS", "", f);
    let lines = [
        ("WASD / arrows / left stick", "move"),
        ("SPACE / A", "jump (again in mid-air with DOUBLE JUMP, FLOAT, or high lucidity)"),
        ("hold L / pad down", "listen to a fear: stand still facing it and it calms, then dissolves into a memory"),
        ("F / B", "strike. It works, but fears struck down leave little behind. A touch shakes your lucidity."),
        ("SHIFT / E  (X / Y)", "use ability 1 / 2"),
        ("Q / right stick", "shift sides in a dream with more than one"),
        ("hold TAB", "everything this dream holds"),
        ("mouse / arrows / Z C / right stick", "look around (through your own eyes)"),
        ("ESC / Start", "pause"),
        ("H", "stand still and look at your hands: you notice you are dreaming"),
        ("hold V / pad right", "hand wheel: point at an emote (wave, thumbs up, count...) and let go. Tap to play the last one again"),
        ("P", "photo mode: look, zoom, pick a look, keep a postcard"),
        ("1 2 3 · left/right · ENTER", "pick an upgrade"),
        ("R / X (on a pick)", "reroll once a run / skip for dust"),
    ];
    // Two columns that always fit: the keys on the left, what they do wrapped on the right.
    let left = 70.0 * u;
    let col = (m.w * 0.36).max(300.0 * u);
    let vw = m.w - col - left - 20.0 * u;
    let mut y = 96.0 * u;
    for (k, v) in lines {
        text(p, Pos2::new(left, y), Align2::LEFT_TOP, k, 18.0 * u, ink(f));
        let h = wrap(p, Pos2::new(left + col - 50.0 * u, y + 1.0 * u), vw + 50.0 * u, v, 17.0 * u, a(PAPER, 0.9));
        y += h.max(20.0 * u) + 8.0 * u;
    }
    y += 10.0 * u;
    let tips = [
        "Each dream hides a lucidity shard. Find its pieces first, then take the shard and choose what to keep.",
        "A rift opens beside you once the shard is yours, or walk to any door you like better.",
        "Collect enough shards and the wake door appears. Refuse it to go deeper.",
        "Every fifth dream is a nightmare: calm it, take three sigils, or strike the hunter while it rests.",
        "Waking turns the dreams you passed through into cards and dust.",
    ];
    for t in tips {
        if y > m.h - 70.0 * u {
            break;
        }
        y += wrap(p, Pos2::new(left, y), m.w - left * 2.0, &format!("· {t}"), 16.0 * u, a(DIM, 0.95)) + 6.0 * u;
    }
}

pub fn draw_code(p: &Painter, m: &Metrics, f: &Flow, t: f32) {
    let u = m.u;
    frame_title(p, m, "DREAM CODE", "dream a friend's dream", f);
    let shown = crate::seedcode::group(&f.code_buf);
    let pad = "DS-XXXXX-XXXXX-XXXXX".len().saturating_sub(shown.len());
    let mut s = shown.clone();
    for i in 0..pad {
        // Fill with dots, keeping the dashes where they belong.
        let at = shown.len() + i;
        s.push(if matches!(at, 2 | 8 | 14) { '-' } else { '.' });
    }
    let r = Rect::from_center_size(Pos2::new(m.w * 0.5, 260.0 * u), Vec2::new(760.0 * u, 90.0 * u));
    panel(p, r, a(ink(f), 0.8), u);
    text(p, r.center() - Vec2::new(0.0, 22.0 * u), Align2::CENTER_TOP, &s, 48.0 * u, if (t * 2.0) as i32 % 2 == 0 { PAPER } else { a(PAPER, 0.85) });
    text(p, Pos2::new(m.w * 0.5, 340.0 * u), Align2::CENTER_TOP, "type the letters and digits   BACKSPACE erase   ENTER dream it", 24.0 * u, a(PAPER, 0.8));
    if !f.code_msg.is_empty() {
        text(p, Pos2::new(m.w * 0.5, 390.0 * u), Align2::CENTER_TOP, &f.code_msg, 28.0 * u, RED);
    }
    text(p, Pos2::new(m.w * 0.5, 450.0 * u), Align2::CENTER_TOP, "Every run has a code. Wake, then share the one on the summary.", 24.0 * u, a(DIM, 0.9));
}

pub fn draw_memories(p: &Painter, m: &Metrics, f: &Flow, _t: f32) {
    let u = m.u;
    let l = &f.save.lore;
    frame_title(p, m, "MEMORIES", &format!("{} notes found", l.notes.len()), f);
    let id = f.memory_dreamer.min(crate::lore::DREAMERS + 1);
    let finds = id == crate::lore::DREAMERS + 1;
    let journal = id == crate::lore::DREAMERS;
    let id = id.min(crate::lore::DREAMERS - 1);
    let d = crate::lore::dreamer(l.save_seed, id);
    let have = l.count(id);
    let total = crate::lore::notes_for(id);
    // The dreamers along the top.
    let mut x = 60.0 * u;
    for i in 0..crate::lore::DREAMERS {
        let di = crate::lore::dreamer(l.save_seed, i);
        let known = i == 0 || l.count(i) > 0 || l.dreamers.contains(&i);
        let label = if i == 0 { "YOU".to_string() } else if known { di.name.to_uppercase() } else { "?".to_string() };
        let r = text(p, Pos2::new(x, 100.0 * u), Align2::LEFT_TOP, &label, 24.0 * u, if i == id && !journal { ink(f) } else { a(DIM, 0.9) });
        x += r.width() + 28.0 * u;
    }
    let r = text(p, Pos2::new(x, 100.0 * u), Align2::LEFT_TOP, "NIGHTS", 24.0 * u, if journal { GOLD } else { a(DIM, 0.9) });
    text(p, Pos2::new(r.right() + 28.0 * u, 100.0 * u), Align2::LEFT_TOP, "FINDS", 24.0 * u, if finds { GOLD } else { a(DIM, 0.9) });
    if finds {
        return draw_finds(p, m, f);
    }
    if journal {
        crate::moments::draw_journal_tab(p, m, f);
        return;
    }
    let who = if id == 0 { "you".to_string() } else { d.name.clone() };
    let weight = if id == 0 || l.dreamers.contains(&id) { format!("   ·   weight: {}", d.weight.label()) } else { String::new() };
    text(p, Pos2::new(60.0 * u, 150.0 * u), Align2::LEFT_TOP, &format!("{who}   ·   {have}/{total} notes{weight}"), 28.0 * u, GOLD);
    if id != 0 && l.dreamers.contains(&id) {
        text(p, Pos2::new(60.0 * u, 184.0 * u), Align2::LEFT_TOP, &crate::lore::describe(d.weight), 22.0 * u, a(CYAN, 0.9));
    }
    let mut y = 226.0 * u;
    for k in 0..total {
        if !l.has(id, k) {
            continue;
        }
        let n = crate::lore::note(&d, k, crate::dream::Theme::Lobby);
        text(p, Pos2::new(60.0 * u, y), Align2::LEFT_TOP, &format!("{}.", k + 1), 22.0 * u, a(DIM, 0.9));
        y += wrap(p, Pos2::new(100.0 * u, y), m.w - 180.0 * u, &n.body, 24.0 * u, a(PAPER, 0.92)) + 10.0 * u;
        if y > m.h - 70.0 * u {
            break;
        }
    }
    if have == 0 {
        text(p, Pos2::new(60.0 * u, y), Align2::LEFT_TOP, "nothing yet. notes turn up in dreams: yours, and other people's.", 24.0 * u, a(PAPER, 0.7));
    }
    text(p, Pos2::new(m.w - 60.0 * u, m.h - 28.0 * u), Align2::RIGHT_BOTTOM, "left/right choose dreamer", 22.0 * u, a(DIM, 0.8));
}

pub fn draw_ending(p: &Painter, m: &Metrics, f: &Flow, _t: f32) {
    let u = m.u;
    let age = f.screen_t;
    let dark = (age / 2.0).clamp(0.0, 1.0);
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, a(crate::plate::NIGHT, 0.7 * dark + 0.25));
    let open = crate::lore::openness(age);
    let c = Pos2::new(m.w * 0.5, m.h * 0.38);
    // The eye: an almond that closes.
    let w = 150.0 * u;
    let h = 60.0 * u * open;
    let mut pts = vec![];
    for i in 0..=24 {
        let s = i as f32 / 24.0;
        let x = -w + 2.0 * w * s;
        let y = -h * (1.0 - (2.0 * s - 1.0).powi(2));
        pts.push(Pos2::new(c.x + x, c.y + y));
    }
    for i in (0..=24).rev() {
        let s = i as f32 / 24.0;
        let x = -w + 2.0 * w * s;
        let y = h * (1.0 - (2.0 * s - 1.0).powi(2));
        pts.push(Pos2::new(c.x + x, c.y + y));
    }
    p.add(egui::Shape::convex_polygon(pts, a(Color32::from_rgb(230, 225, 255), 0.9 * dark), Stroke::new(2.0 * u, a(GOLD, dark))));
    if open > 0.1 {
        p.circle_filled(c, 26.0 * u * open, a(Color32::from_rgb(40, 20, 90), dark));
        p.circle_filled(c + Vec2::new(8.0 * u, -8.0 * u), 7.0 * u * open, a(Color32::WHITE, dark));
    }
    if let Some((i, held)) = crate::lore::line_at(age) {
        let k = (held / 0.8).clamp(0.0, 1.0) * ((crate::lore::LINE_SECONDS - held) / 0.8).clamp(0.0, 1.0).max(if held < 4.0 { 1.0 } else { 0.0 });
        wrap_center(p, Pos2::new(m.w * 0.5, m.h * 0.62), m.w * 0.7, crate::lore::ENDING_LINES[i], 30.0 * u, a(PAPER, k.clamp(0.0, 1.0)));
    }
    if age >= crate::lore::SPOKEN + crate::lore::CLOSING {
        let k = ((age - crate::lore::CREDITS_AT) / 1.5).clamp(0.0, 1.0);
        for (i, line) in crate::lore::CREDITS.iter().enumerate() {
            text(p, Pos2::new(m.w * 0.5, m.h * 0.52 + i as f32 * 40.0 * u), Align2::CENTER_TOP, line, if i == 0 { 44.0 * u } else { 26.0 * u }, a(if i == 0 { GOLD } else { PAPER }, k));
        }
        text(p, Pos2::new(m.w * 0.5, m.h - 70.0 * u), Align2::CENTER_BOTTOM, "if the dark feels heavy off-screen too, talk to someone you trust. you are not alone in it.", 22.0 * u, a(PAPER, 0.8 * k));
        text(p, Pos2::new(m.w * 0.5, m.h - 34.0 * u), Align2::CENTER_BOTTOM, "ENTER wake up", 24.0 * u, a(GOLD, k));
    }
}


/// The last conversation: the dream behind, the shadow's words and your choices in front.
pub fn draw_shadow(p: &Painter, m: &Metrics, f: &Flow, t: f32) {
    let Some(tk) = f.shadow_talk.as_ref() else { return };
    draw_dialogue(p, m, f.screen_t, t, &tk.story, &tk.runner, Color32::from_rgb(190, 165, 255), 0.42, 1.2);
}

/// A conversation with another dreamer: the dream stays bright behind it, and
/// the panel takes the colour of their glow.
pub fn draw_meet(p: &Painter, m: &Metrics, f: &Flow, t: f32) {
    let Some(tk) = f.meet_talk.as_ref() else { return };
    let c = tk.glow;
    let col = Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8);
    draw_dialogue(p, m, f.screen_t, t, &tk.story, &tk.runner, col, 0.2, 0.6);
}

/// The dialogue panel: speaker, typewriter text and choices over a dimmed dream.
fn draw_dialogue(p: &Painter, m: &Metrics, screen_t: f32, t: f32, story: &dust_engine::dialogue::Story, runner: &dust_engine::dialogue::Runner, shadow_col: Color32, dim: f32, fade: f32) {
    let u = m.u;
    let dark = (screen_t / fade).clamp(0.0, 1.0);
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, a(crate::plate::NIGHT, dim * dark));
    let v = runner.view(story, 1);
    let w = (m.w * 0.7).min(980.0 * u);
    let x0 = (m.w - w) * 0.5;
    let line: String = v.text.chars().take(v.visible.min(v.text.chars().count())).collect();
    let is_you = v.speaker == "YOU";
    let body_h = p.layout(v.text.clone(), FontId::proportional(30.0 * u), PAPER, w - 60.0 * u).size().y;
    let choices_h = v.choices.len() as f32 * 44.0 * u + if v.choices.is_empty() { 0.0 } else { 20.0 * u };
    let h = 66.0 * u + body_h + choices_h + 44.0 * u;
    let r = Rect::from_min_size(Pos2::new(x0, m.h - h - 50.0 * u), Vec2::new(w, h));
    let k = (screen_t / 0.6).clamp(0.0, 1.0);
    pl::plate(p, r, a(if is_you { GOLD } else { shadow_col }, 0.7 * k), 0.9 * k, u);
    p.text(r.min + Vec2::new(30.0 * u, 18.0 * u), Align2::LEFT_TOP, &pl::spaced(&pl::sc(&v.speaker), 1), pl::caps(20.0 * u), a(if is_you { GOLD } else { shadow_col }, k));
    wrap(p, r.min + Vec2::new(30.0 * u, 52.0 * u), w - 60.0 * u, &line, 30.0 * u, a(PAPER, k));
    let mut y = r.min.y + 52.0 * u + body_h + 20.0 * u;
    for (i, c) in v.choices.iter().enumerate() {
        let on = i == v.cursor;
        let row = Rect::from_min_size(Pos2::new(r.left() + 24.0 * u, y), Vec2::new(w - 48.0 * u, 38.0 * u));
        if on {
            pl::lozenge(p, Pos2::new(row.left() + 4.0 * u, row.center().y), 4.5 * u, a(RUBRIC, 0.75 + 0.25 * (t * 3.0).sin()));
        }
        p.text(Pos2::new(row.left() + 18.0 * u, row.center().y), Align2::LEFT_CENTER, c, pl::italic(26.0 * u), if on { RUBRIC } else { a(PAPER, 0.85) });
        y += 44.0 * u;
    }
    let hint = if v.choices.is_empty() { if v.line_done { "ENTER" } else { "ENTER to skip" } } else { "UP / DOWN choose · ENTER" };
    p.text(r.max - Vec2::new(18.0 * u, 12.0 * u), Align2::RIGHT_BOTTOM, hint, pl::italic(16.0 * u), a(DIM, 0.9));
}

/// The full list of what this dream holds (shown while TAB is held, and when paused).
pub fn objective_rows(sim: &crate::sim::Sim, ink: Color32) -> Vec<(String, Color32)> {
    let spec = sim.dream.theme.spec();
    let mut rows: Vec<(String, Color32)> = vec![];
    if let Some((s, _)) = sim.next_step() {
        rows.push((format!("next: {s}"), PAPER));
    }
    if !sim.shard_taken && !sim.dream.nightmare && sim.shard_sealed() {
        rows.push((format!("shard pieces {}/{} · the shard is sealed at the beacon", sim.pieces_got(), sim.dream.pieces.len()), a(CYAN, 0.85)));
    } else if !sim.shard_taken && !sim.dream.nightmare {
        rows.push((if sim.dream.hub.is_some() { "the seal is broken: take the shard at the beacon" } else { "shard in this dream" }.to_string(), a(CYAN, 0.85)));
    } else if sim.dream.nightmare {
        let n = sim.sigils_taken.iter().filter(|s| **s).count();
        rows.push((format!("sigils {n}/{}", sim.sigils_taken.len()), a(RED, 0.9)));
    } else {
        rows.push(("find the portal".to_string(), a(ink, 0.7)));
    }
    if !sim.dream.nightmare {
        rows.push((format!("wish · {} {}/{}", spec_wish(sim), sim.tokens_got(), sim.dream.tokens.len()), if sim.wish_done { GOLD } else { rgb(spec.accent) }));
        rows.push((format!("memory caches {}/{}", sim.caches_got(), sim.dream.caches.len()), a(GOLD, 0.85)));
        rows.push((format!("explored {:.0}%{}", sim.explored() * 100.0, if sim.dream.districts.is_empty() { String::new() } else { format!(" · districts {}/{}", sim.visited.iter().filter(|v| **v).count(), sim.dream.districts.len()) }), a(ink, 0.75)));
        if let Some(name) = sim.plane_name() {
            let lv = match sim.level() { 1 => "above", -1 => "below", _ => "" };
            let hint = if sim.lift_here().is_some() { " · JUMP to ride the lift" } else if sim.shift_target().is_some() { " · Q to shift" } else { "" };
            rows.push((format!("{}{}{}", name.to_lowercase(), if lv.is_empty() { String::new() } else { format!(" ({lv})") }, hint), a(rgb(sim.look_spec().accent), 0.95)));
        }
        for l in sim.quests.log_lines(&sim.dream.planes) {
            rows.push((format!("> {}", l.to_lowercase()), Color32::from_rgb(195, 140, 255)));
        }
        if let Some(tn) = &sim.turn {
            let c = match tn.kind.kind_word() { "gift" => GOLD, "shift" => rgb(sim.look_spec().accent), _ => RED };
            let left = if tn.kind == crate::turns::TurnKind::Flight { format!(" · runs {} more", tn.hops) } else { format!(" · {:.0}s", tn.left.max(0.0)) };
            rows.push((format!("{}{}", tn.title.to_lowercase(), left), c));
        }
    }
    rows
}

fn spec_wish(sim: &crate::sim::Sim) -> &'static str {
    sim.dream.theme.wish()
}

/// The map in the corner: a small round window on what you have seen, centred on you,
/// with a soft edge. The current step's target is marked, pinned to the rim when far off.
fn minimap(p: &Painter, m: &Metrics, sim: &crate::sim::Sim, goal: Option<dust_engine::glam::Vec3>, t: f32, ink: Color32) {
    use crate::dream::Cell;
    let u = m.u;
    let g = &sim.dream.grid;
    let rad = 64.0 * u;
    let cs = 3.4 * u;
    let mid = Pos2::new(m.w - 20.0 * u - rad, 44.0 * u + rad);
    // Soft disc: a few stacked circles fading outward, no box.
    p.circle_filled(mid, rad + 3.0 * u, a(crate::plate::NIGHT, 0.16));
    p.circle_filled(mid, rad, a(crate::plate::NIGHT, 0.42));
    p.circle_stroke(mid, rad, Stroke::new(1.0 * u, a(ink, 0.25)));
    let me = Vec2::new(sim.p.pos.x / crate::dream::CELL, sim.p.pos.z / crate::dream::CELL);
    // Cell-space point -> screen, and how far into the rim (1 = at the edge).
    let at = |cx: f32, cz: f32| mid + (Vec2::new(cx, cz) - me) * cs;
    let edge = |pt: Pos2| (pt - mid).length() / rad;
    let soft = |pt: Pos2| (1.0 - ((edge(pt) - 0.62) / 0.38).clamp(0.0, 1.0)).max(0.0);
    let reach = (rad / cs).ceil() as i32 + 1;
    let (mx, mz) = (me.x as i32, me.y as i32);
    for z in (mz - reach).max(0)..=(mz + reach).min(g.h as i32 - 1) {
        for x in (mx - reach).max(0)..=(mx + reach).min(g.w as i32 - 1) {
            let i = z as usize * g.w + x as usize;
            if !sim.seen[i] && !sim.revealed {
                continue;
            }
            let c = at(x as f32 + 0.5, z as f32 + 0.5);
            let k = soft(c);
            if k <= 0.0 {
                continue;
            }
            let col = match g.cells[i] {
                Cell::Floor => a(PAPER, 0.5 * k),
                Cell::Wall => a(PAPER, 0.14 * k),
                Cell::Void => continue,
            };
            p.rect_filled(Rect::from_center_size(c, Vec2::splat(cs + 0.5)), 0.0, col);
        }
    }
    let seen = |c: crate::dream::Pos| sim.seen[c.1 * g.w + c.0] || sim.revealed || sim.dowse_t > 0.0;
    let blink = 0.6 + 0.4 * (t * 4.0).sin();
    let pt = |c: crate::dream::Pos| at(c.0 as f32 + 0.5, c.1 as f32 + 0.5);
    let dot = |c: crate::dream::Pos, r: f32, col: Color32| {
        let q = pt(c);
        let k = soft(q).max(0.0);
        if k > 0.0 {
            p.circle_filled(q, r * u, a(col, col.a() as f32 / 255.0 * (0.3 + 0.7 * k)));
        }
    };
    let ring = |c: crate::dream::Pos, r: f32, col: Color32| {
        let q = pt(c);
        if edge(q) < 0.95 {
            p.circle_stroke(q, r * u, Stroke::new(1.0 * u, col));
        }
    };
    if let Some(h) = sim.dream.hub {
        let col = if sim.shard_sealed() { Color32::from_rgb(210, 150, 255) } else { CYAN };
        let q = pt(h);
        if edge(q) < 0.95 {
            diamond(p, q, 5.0 * u, a(col, if sim.shard_taken { 0.4 } else { 1.0 }), None);
        }
    }
    for (i, c) in sim.dream.pieces.iter().enumerate() {
        if !sim.pieces_taken[i] && seen(*c) {
            dot(*c, 3.0, a(CYAN, blink));
        }
    }
    let here = |pl: Option<&u8>| pl.map_or(0, |p| *p as usize) == sim.plane;
    for (i, c) in sim.dream.caches.iter().enumerate() {
        if !sim.caches_open[i] && seen(*c) {
            if here(sim.dream.cache_plane.get(i)) { dot(*c, 2.6, GOLD) } else { ring(*c, 2.6, a(GOLD, 0.6)) }
        }
    }
    if let Some(pl) = sim.dream.planes.get(sim.plane) {
        for c in &pl.lifts {
            ring(*c, 3.5, a(Color32::from_rgb(190, 240, 255), blink));
        }
    }
    let acc = rgb(sim.dream.theme.spec().accent);
    for (i, c) in sim.dream.tokens.iter().enumerate() {
        if !sim.tokens_taken[i] && seen(*c) {
            if here(sim.dream.token_plane.get(i)) { dot(*c, 2.0, acc) } else { ring(*c, 2.2, a(acc, 0.6)) }
        }
    }
    for n in &sim.npcs {
        if n.plane as usize == sim.plane && seen(n.cell) {
            dot(n.cell, 2.2, if n.stage == 2 { a(PAPER, 0.5) } else { Color32::WHITE });
        }
    }
    if let (Some((k, pl)), false) = (sim.dream.keepsake, sim.keepsake_taken) {
        if seen(k) && sim.npcs.iter().any(|n| n.stage == 1) {
            if pl as usize == sim.plane { dot(k, 2.6, Color32::from_rgb(190, 225, 255)) } else { ring(k, 2.6, Color32::from_rgb(190, 225, 255)) }
        }
    }
    for (i, c) in sim.dream.lanterns.iter().enumerate() {
        if seen(*c) {
            dot(*c, 1.8, if sim.lit[i] { Color32::from_rgb(255, 200, 110) } else { a(PAPER, 0.4) });
        }
    }
    for (i, e) in sim.dream.exits.iter().enumerate() {
        if seen(e.pos) || i == 0 && sim.shard_taken || sim.rift == Some(i) {
            if edge(pt(e.pos)) < 0.95 {
                p.circle_stroke(pt(e.pos), 4.0 * u, Stroke::new(1.6 * u, rgb(crate::scene::exit_color(sim, i))));
            }
        }
    }
    for (_, pl, c) in sim.quests.targets(&sim.givers) {
        let col = Color32::from_rgb(195, 140, 255);
        let q = pt(c);
        if edge(q) < 0.95 {
            if pl as usize == sim.plane || sim.dream.planes.is_empty() {
                diamond(p, q, 4.5 * u, a(col, blink), None);
            } else {
                diamond(p, q, 4.5 * u, Color32::TRANSPARENT, Some(a(col, 0.8)));
            }
        }
    }
    // The current step's target: a pulsing ring, or a pip on the rim pointing the way when it is off the map.
    if let Some(gp) = goal {
        let q = at(gp.x / crate::dream::CELL, gp.z / crate::dream::CELL);
        let col = a(Color32::from_rgb(255, 235, 150), 0.6 + 0.4 * (t * 5.0).sin().abs());
        if edge(q) < 0.9 {
            p.circle_stroke(q, (5.5 + 1.2 * (t * 5.0).sin()) * u, Stroke::new(1.5 * u, col));
        } else {
            let d = (q - mid).normalized();
            let tip = mid + d * (rad - 2.0 * u);
            let s = Vec2::new(-d.y, d.x);
            p.add(Shape::convex_polygon(vec![tip, tip - d * 7.0 * u + s * 4.0 * u, tip - d * 7.0 * u - s * 4.0 * u], col, Stroke::NONE));
        }
    }
    // You, always at the centre.
    let d = Vec2::new(sim.p.dir.x, sim.p.dir.y).normalized();
    let side_v = Vec2::new(-d.y, d.x);
    p.add(Shape::convex_polygon(vec![mid + d * 5.0 * u, mid - d * 3.5 * u + side_v * 3.5 * u, mid - d * 3.5 * u - side_v * 3.5 * u], Color32::WHITE, Stroke::NONE));
}

/// MEMORIES > FINDS: the effects you have found and the rare sightings you have seen.
/// The ones still missing show as question marks, so there is something to hunt for.
fn draw_finds(p: &Painter, m: &Metrics, f: &Flow) {
    let u = m.u;
    let have = &f.save.effects;
    text(p, Pos2::new(60.0 * u, 150.0 * u), Align2::LEFT_TOP, &format!("EFFECTS   {} / {}", have.len(), crate::effects::ALL.len()), 26.0 * u, GOLD);
    text(p, Pos2::new(60.0 * u, 180.0 * u), Align2::LEFT_TOP, "hidden in far corners, one to a kind of dream. G changes what you wear.", 17.0 * u, a(DIM, 0.85));
    let mut y = 214.0 * u;
    for e in crate::effects::ALL {
        let got = have.contains(&e);
        let worn = f.save.worn == Some(e);
        diamond(p, Pos2::new(70.0 * u, y + 10.0 * u), 6.0 * u, if got { rgb(e.color()) } else { a(DIM, 0.25) }, None);
        if got {
            text(p, Pos2::new(88.0 * u, y), Align2::LEFT_TOP, &format!("{}{}", e.name(), if worn { "  (worn)" } else { "" }), 20.0 * u, a(PAPER, 0.92));
            text(p, Pos2::new(300.0 * u, y + 2.0 * u), Align2::LEFT_TOP, e.line(), 17.0 * u, a(PAPER, 0.65));
        } else {
            text(p, Pos2::new(88.0 * u, y), Align2::LEFT_TOP, "?", 20.0 * u, a(DIM, 0.6));
        }
        y += 28.0 * u;
    }
    y += 20.0 * u;
    let seen = &f.save.sightings;
    text(p, Pos2::new(60.0 * u, y), Align2::LEFT_TOP, &format!("SIGHTINGS   {} / {}", seen.len(), crate::sightings::ALL.len()), 26.0 * u, GOLD);
    text(p, Pos2::new(60.0 * u, y + 30.0 * u), Align2::LEFT_TOP, "they happen about once in forty dreams, and do not wait.", 17.0 * u, a(DIM, 0.85));
    y += 64.0 * u;
    for (i, s) in crate::sightings::ALL.iter().enumerate() {
        let col = if i % 2 == 0 { 60.0 } else { m.w / u * 0.5 };
        let yy = y + (i / 2) as f32 * 26.0 * u;
        let label = if seen.contains(s) { s.name().to_string() } else { "?".to_string() };
        text(p, Pos2::new(col * u, yy), Align2::LEFT_TOP, &label, 18.0 * u, if seen.contains(s) { a(CYAN, 0.9) } else { a(DIM, 0.6) });
    }
}
