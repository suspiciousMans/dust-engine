//! The quieter screens and overlays: the lucidity meter, looking at your
//! hands, photo mode and its polaroid, the flashback's letterbox, and the
//! morning journal. Like ui.rs, this only draws.

use crate::flow::Flow;
use crate::lucid;
use crate::ui::{text, Metrics};
use dust_engine::ui::egui::epaint::TextShape;
use dust_engine::ui::egui::epaint::{Mesh, Vertex};
use dust_engine::ui::egui::{Align2, Color32, ColorImage, FontId, Painter, Pos2, Rect, Shape, Stroke, TextureHandle, TextureId, TextureOptions, Vec2};

use crate::plate::{a, BONE as PAPER, OCHRE as GOLD, VERDIGRIS as CYAN};
use crate::plate as pl;

fn hash(n: u32) -> f32 {
    let h = n.wrapping_mul(0x9E37_79B1) ^ (n >> 15).wrapping_mul(0x85EB_CA6B);
    ((h ^ (h >> 13)).wrapping_mul(0xC2B2_AE35) >> 8) as f32 / (1u32 << 24) as f32
}

// ------------------------------------------------------------ handwriting

/// Width of a run of text.
fn width_of(p: &Painter, s: &str, size: f32) -> f32 {
    p.layout_no_wrap(s.to_string(), FontId::proportional(size), Color32::WHITE).size().x
}

/// Break `s` into lines no wider than `max`.
pub fn wrap_lines(p: &Painter, s: &str, size: f32, max: f32) -> Vec<String> {
    let mut lines = vec![];
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let trial = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if !cur.is_empty() && width_of(p, &trial, size) > max {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        } else {
            cur = trial;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Draw the first `shown` characters of `s` as if written by hand: each letter a
/// little off the line, a little tilted, a little different in size. Returns the
/// x the pen reached.
pub fn hand_text(p: &Painter, pos: Pos2, s: &str, shown: usize, size: f32, color: Color32, seed: u32) -> f32 {
    let mut x = pos.x;
    for (i, ch) in s.chars().take(shown).enumerate() {
        let k = hash(seed.wrapping_add(i as u32 * 7919));
        let k2 = hash(seed.wrapping_add(i as u32 * 104729 + 13));
        let sz = size * (0.94 + 0.12 * k);
        let g = p.layout_no_wrap(ch.to_string(), FontId::proportional(sz), color);
        let w = g.size().x;
        if ch != ' ' {
            let y = pos.y + (k2 - 0.5) * size * 0.14 + (i as f32 * 0.35).sin() * size * 0.03;
            p.add(Shape::Text(TextShape::new(Pos2::new(x, y), g, color).with_angle((k - 0.5) * 0.09)));
        }
        x += w * (0.96 + 0.06 * k2);
    }
    x
}

// ------------------------------------------------------------ the meter

/// The lucidity meter, top-left. Returns the x where the next HUD item starts.
pub fn draw_lucid_meter(p: &Painter, m: &Metrics, sim: &crate::sim::Sim, t: f32) -> f32 {
    let u = m.u;
    let l = &sim.p.lucid;
    let v = l.shown.clamp(0.0, 1.0);
    let c = Pos2::new(28.0 * u, 26.0 * u);
    let power = l.power();
    let low = v < 0.25;
    let col = if power {
        GOLD
    } else if low {
        a(pl::RUBRIC, 0.6 + 0.4 * (t * 7.0).sin().abs())
    } else {
        CYAN
    };
    // A small engraved eye that opens as lucidity rises.
    pl::engraved_eye(p, c, 12.0 * u, 0.3 + 0.7 * v, [0.0, 0.0], col, a(PAPER, 0.9), false, t, u);
    // The gauge: a hairline track, a solid bar, and a tick where the dream starts to bend.
    let bar = Rect::from_min_size(Pos2::new(48.0 * u, 23.5 * u), Vec2::new(104.0 * u, 5.0 * u));
    pl::gauge(p, bar, v, a(col, 0.95), u);
    let notch = bar.left() + bar.width() * lucid::POWER_AT;
    p.line_segment([Pos2::new(notch, bar.top() - 3.0 * u), Pos2::new(notch, bar.bottom() + 3.0 * u)], Stroke::new(1.0 * u, a(GOLD, if power { 1.0 } else { 0.6 })));
    if l.ping > 0.0 {
        // Something was noticed: a ring opens round the eye.
        let k = 1.0 - l.ping;
        p.circle_stroke(c, (12.0 + 26.0 * k) * u, Stroke::new(1.0 * u, a(GOLD, l.ping * 0.8)));
    }
    if power {
        let pulse = 0.65 + 0.35 * (t * 4.0).sin();
        p.text(Pos2::new(48.0 * u, 34.0 * u), Align2::LEFT_TOP, "lucid: you can jump again in the air", pl::italic(14.0 * u), a(GOLD, pulse));
    } else if low {
        p.text(Pos2::new(48.0 * u, 34.0 * u), Align2::LEFT_TOP, "slipping: stand still, look at your hands (H)", pl::italic(14.0 * u), a(pl::RUBRIC, 0.9));
    }
    bar.right() + 14.0 * u
}

thread_local! {
    static HAND_TEX: std::cell::RefCell<std::collections::HashMap<&'static str, Vec<TextureHandle>>> = std::cell::RefCell::new(Default::default());
}

/// A set of hand pictures as textures (pixel-sharp), uploaded the first time `key` is asked for.
pub fn load_hand_textures(p: &Painter, key: &'static str, pngs: &[&[u8]]) -> Vec<(TextureId, Vec2)> {
    HAND_TEX.with(|cell| {
        let mut map = cell.borrow_mut();
        let tex = map.entry(key).or_insert_with(|| {
            pngs.iter()
                .map(|png| {
                    let img = image::load_from_memory(png).expect("hand png").to_rgba8();
                    let size = [img.width() as usize, img.height() as usize];
                    let ci = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
                    // James's real hands are photographs: smooth. Anything else is pixel art.
                    let filter = if key == "real" { TextureOptions::LINEAR } else { TextureOptions::NEAREST };
                    p.ctx().load_texture(key, ci, filter)
                })
                .collect()
        });
        tex.iter().map(|t| (t.id(), t.size_vec2())).collect()
    })
}

/// One hand picture, its wrist edge at `wrist`, turned `roll` radians about the middle of its wrist edge.
pub fn hand_quad(p: &Painter, tex: TextureId, wrist: Pos2, w: f32, h: f32, roll: f32, mirror: bool, tint: Color32) {
    let (s, c) = roll.sin_cos();
    let at = |x: f32, y: f32| Pos2::new(wrist.x + x * c - y * s, wrist.y + x * s + y * c);
    let mut mesh = Mesh::with_texture(tex);
    let corners = [(-0.5 * w, -h, 0.0, 0.0), (0.5 * w, -h, 1.0, 0.0), (0.5 * w, 0.0, 1.0, 1.0), (-0.5 * w, 0.0, 0.0, 1.0)];
    for (x, y, u, v) in corners {
        let u = if mirror { 1.0 - u } else { u };
        mesh.vertices.push(Vertex { pos: at(x, y), uv: Pos2::new(u, v), color: tint });
    }
    mesh.indices.extend([0, 1, 2, 0, 2, 3]);
    p.add(Shape::mesh(mesh));
}

/// Looking at your hands: the world dims behind them and the words come. The hands
/// (too many fingers until you look properly) are drawn in the scene.
pub fn draw_hands(p: &Painter, m: &Metrics, l: &lucid::Lucid, t: f32) {
    if l.hands <= 0.0 {
        return;
    }
    let u = m.u;
    let k = (l.hands / lucid::HANDS_SECS).clamp(0.0, 1.0);
    let rise = (k / 0.25).min(1.0);
    let rise = rise * rise * (3.0 - 2.0 * rise);
    let clear = ((k - 0.5) / 0.3).clamp(0.0, 1.0);
    let fall = (1.0 - (k - 0.9).max(0.0) * 10.0).clamp(0.0, 1.0);
    let dim = 0.35 * fall;
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, a(Color32::from_rgb(8, 6, 20), dim * rise));
    // Your own palms (James's photos), held up from the bottom of the screen: until you look
    // properly, the dream hand has six fingers that will not keep still.
    let texs = crate::fphands::pics(p);
    let lift = rise * fall;
    let six = |i: usize| crate::fphands::pic("six", i % 4);
    let frame = if clear > 0.0 { crate::fphands::pic("palm", (t * 2.0) as usize % 2) } else { six((t * 9.0) as usize) };
    let (tex, size) = texs[frame];
    let h = m.h * 0.82;
    let w = h * size.x / size.y;
    for side in [-1.0f32, 1.0] {
        let sway = 0.02 * (t * 1.3 + side).sin();
        let wrist = Pos2::new(m.w * 0.5 + side * m.h * 0.3, m.h + h * 0.04 + (1.0 - lift) * h * 1.05);
        let roll = side * 0.13 + sway;
        // Before you are sure, a ghost of each hand slides about out of step with it.
        let ghost = 1.0 - clear;
        if ghost > 0.0 {
            let g = texs[six((t * 9.0) as usize + 2)].0;
            let wob = (t * 4.0 + side * 2.0).sin() * 0.09 * ghost;
            hand_quad(p, g, wrist + Vec2::new(side * 12.0 * u * ghost, 0.0), w, h, roll + side * 0.07 + wob, side < 0.0, a(Color32::from_rgb(200, 190, 230), 0.35 * ghost));
        }
        let lit = 0.85 + 0.15 * clear;
        let tint = Color32::from_rgb((255.0 * lit) as u8, (250.0 * lit) as u8, (244.0 * lit) as u8);
        hand_quad(p, tex, wrist, w, h, roll, side < 0.0, tint);
    }
    let msg = if clear > 0.0 { "five fingers. you are dreaming." } else { "you look at your hands..." };
    let k2 = (k / 0.15).min(1.0);
    text(p, Pos2::new(m.w * 0.5, m.h * 0.9), Align2::CENTER_CENTER, msg, 34.0 * u, a(if clear > 0.0 { GOLD } else { PAPER }, k2));
    text(p, Pos2::new(m.w * 0.5, m.h * 0.9 + 30.0 * u), Align2::CENTER_CENTER, "hold still", 18.0 * u, a(PAPER, 0.6 * k2 * (1.0 - clear)));
}

// ------------------------------------------------------------ photo mode

/// The paper border of a polaroid, with the dream's name written along the bottom.
pub fn draw_polaroid(p: &Painter, m: &Metrics, name: &str, date: &str) {
    let u = m.u;
    let paper = Color32::from_rgb(245, 240, 228);
    let (side, top, bottom) = (m.h * 0.05, m.h * 0.05, m.h * 0.21);
    let full = Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h));
    let inner = Rect::from_min_max(Pos2::new(side + (m.w - m.h) * 0.0, top), Pos2::new(m.w - side, m.h - bottom));
    // Four bars of paper around the picture.
    p.rect_filled(Rect::from_min_max(full.min, Pos2::new(m.w, inner.top())), 0.0, paper);
    p.rect_filled(Rect::from_min_max(Pos2::new(0.0, inner.bottom()), full.max), 0.0, paper);
    p.rect_filled(Rect::from_min_max(Pos2::new(0.0, inner.top()), Pos2::new(inner.left(), inner.bottom())), 0.0, paper);
    p.rect_filled(Rect::from_min_max(Pos2::new(inner.right(), inner.top()), Pos2::new(m.w, inner.bottom())), 0.0, paper);
    // A hint of depth where the picture sits in the card.
    p.rect_stroke(inner, 0.0, Stroke::new(2.0 * u, Color32::from_rgba_unmultiplied(70, 50, 40, 70)));
    let ink = Color32::from_rgb(52, 44, 78);
    let size = (m.h * 0.062).min(46.0 * u * 1.6);
    let mut shown = name.to_string();
    while shown.chars().count() > 4 && width_of(p, &shown, size) > inner.width() * 0.9 {
        shown.pop();
    }
    let w = width_of(p, &shown, size);
    hand_text(p, Pos2::new(m.w * 0.5 - w * 0.5, inner.bottom() + bottom * 0.14), &shown, usize::MAX, size, ink, name.len() as u32 + 3);
    let ds = size * 0.62;
    let dw = width_of(p, date, ds);
    hand_text(p, Pos2::new(m.w * 0.5 + w * 0.5 - dw, inner.bottom() + bottom * 0.58), date, usize::MAX, ds, a(ink, 0.8), 77);
    // A little tape-brown stain, so it has been somewhere.
    p.circle_filled(Pos2::new(inner.right() - 30.0 * u, inner.bottom() + bottom * 0.7), 3.0 * u, Color32::from_rgba_unmultiplied(160, 120, 80, 30));
}

/// Photo mode's controls, and the shutter. `capture` hides the controls for the shot.
pub fn draw_photo(p: &Painter, m: &Metrics, f: &Flow) {
    let u = m.u;
    let ph = &f.photo;
    let name = f.sim.as_ref().map_or("a dream".to_string(), |s| s.dream.name.clone());
    if ph.filter.framed() {
        draw_polaroid(p, m, &name, &f.date);
    }
    if ph.shutter > 0.0 {
        p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, a(Color32::WHITE, ph.shutter * 0.85));
    }
    if ph.capture {
        return;
    }
    // Viewfinder corners.
    let (ins, len) = (if ph.filter.framed() { m.h * 0.08 } else { 28.0 * u }, 26.0 * u);
    let col = a(PAPER, 0.8);
    for (cx, cy, sx, sy) in [(ins, ins, 1.0, 1.0), (m.w - ins, ins, -1.0, 1.0), (ins, m.h - ins, 1.0, -1.0), (m.w - ins, m.h - ins, -1.0, -1.0)] {
        p.line_segment([Pos2::new(cx, cy), Pos2::new(cx + sx * len, cy)], Stroke::new(2.0 * u, col));
        p.line_segment([Pos2::new(cx, cy), Pos2::new(cx, cy + sy * len)], Stroke::new(2.0 * u, col));
    }
    let panel = Rect::from_center_size(Pos2::new(m.w * 0.5, 40.0 * u), Vec2::new(420.0 * u, 44.0 * u));
    p.rect_filled(panel, 0.0, a(crate::plate::NIGHT, 0.72));
    text(p, panel.center(), Align2::CENTER_CENTER, &format!("<  {}  >", ph.filter.name()), 26.0 * u, GOLD);
    text(p, Pos2::new(m.w * 0.5, 64.0 * u), Align2::CENTER_TOP, &format!("look {}/{}", crate::postcard::FILTERS.iter().position(|x| *x == ph.filter).unwrap_or(0) + 1, crate::postcard::FILTERS.len()), 14.0 * u, a(PAPER, 0.6));
    let hint = "A/D or drag: turn   W/S: tilt   wheel or Q/E: zoom   F or 1-5: look   ENTER: take the picture   P: back to the dream";
    let r = Rect::from_center_size(Pos2::new(m.w * 0.5, m.h - 26.0 * u), Vec2::new(m.w.min(1100.0 * u), 30.0 * u));
    p.rect_filled(r, 0.0, a(crate::plate::NIGHT, 0.6));
    text(p, r.center(), Align2::CENTER_CENTER, hint, 17.0 * u, a(PAPER, 0.9));
    if let Some((msg, left)) = &ph.note {
        let k = (left / 0.6).min(1.0);
        let r = Rect::from_center_size(Pos2::new(m.w * 0.5, m.h * 0.5 + m.h * 0.3), Vec2::new((msg.len() as f32 * 11.0 + 60.0).min(m.w * 0.95), 54.0 * u));
        p.rect_filled(r, 0.0, a(crate::plate::NIGHT, 0.85 * k));
        p.rect_stroke(r, 0.0, Stroke::new(2.0 * u, a(GOLD, k)));
        text(p, r.center_top() + Vec2::new(0.0, 6.0 * u), Align2::CENTER_TOP, "POSTCARD KEPT", 18.0 * u, a(GOLD, k));
        text(p, r.center_bottom() - Vec2::new(0.0, 6.0 * u), Align2::CENTER_BOTTOM, msg, 17.0 * u, a(PAPER, k));
    }
}

// ------------------------------------------------------------ flashback

pub fn draw_flashback(p: &Painter, m: &Metrics, f: &Flow) {
    let u = m.u;
    let t = f.screen_t;
    let bar = crate::cine::bars(t) * m.h;
    let black = Color32::from_rgb(4, 2, 6);
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, bar)), 0.0, black);
    p.rect_filled(Rect::from_min_size(Pos2::new(0.0, m.h - bar), Vec2::new(m.w, bar)), 0.0, black);
    // The old film flickers.
    let flick = 0.03 + 0.03 * hash((t * 24.0) as u32);
    p.rect_filled(Rect::from_min_size(Pos2::new(0.0, bar), Vec2::new(m.w, m.h - bar * 2.0)), 0.0, Color32::from_rgba_unmultiplied(255, 230, 190, (flick * 255.0) as u8));
    let k = (t / 0.7).min(1.0) * ((crate::cine::SECS - t) / 0.5).clamp(0.0, 1.0);
    let place = f.sim.as_ref().map_or(String::new(), |s| s.dream.name.clone());
    text(p, Pos2::new(m.w * 0.5, bar * 0.5), Align2::CENTER_CENTER, "you remember this place", 24.0 * u, a(Color32::from_rgb(240, 214, 170), k));
    text(p, Pos2::new(m.w * 0.5, m.h - bar * 0.62), Align2::CENTER_CENTER, &place.to_lowercase(), 22.0 * u, a(Color32::from_rgb(220, 196, 160), k * 0.9));
    text(p, Pos2::new(m.w - 24.0 * u, m.h - bar * 0.25), Align2::RIGHT_CENTER, "ENTER: skip", 15.0 * u, a(PAPER, 0.55 * k));
}

// ------------------------------------------------------------ the journal

/// One journal page: ruled paper, handwriting. `t` seconds into its writing;
/// pass a large `t` for a page that is simply there.
pub fn draw_journal_page(p: &Painter, m: &Metrics, sheet: Rect, page: &crate::journal::Page, t: f32, heading: &str) {
    let u = m.u;
    p.rect_filled(sheet.translate(Vec2::new(8.0 * u, 10.0 * u)), 0.0, Color32::from_rgba_unmultiplied(0, 0, 0, 110));
    p.rect_filled(sheet, 0.0, Color32::from_rgb(238, 230, 208));
    p.rect_stroke(sheet, 0.0, Stroke::new(1.5 * u, Color32::from_rgb(190, 170, 130)));
    // Rules and the margin.
    let lh = 38.0 * u;
    let top = sheet.top() + 118.0 * u;
    let mut y = top;
    while y < sheet.bottom() - 40.0 * u {
        p.line_segment([Pos2::new(sheet.left() + 16.0 * u, y + lh * 0.82), Pos2::new(sheet.right() - 16.0 * u, y + lh * 0.82)], Stroke::new(1.0 * u, Color32::from_rgba_unmultiplied(110, 130, 170, 70)));
        y += lh;
    }
    p.line_segment([Pos2::new(sheet.left() + 66.0 * u, sheet.top() + 12.0 * u), Pos2::new(sheet.left() + 66.0 * u, sheet.bottom() - 12.0 * u)], Stroke::new(1.5 * u, Color32::from_rgba_unmultiplied(200, 90, 90, 110)));
    let ink = Color32::from_rgb(38, 40, 96);
    let faint = Color32::from_rgb(120, 104, 130);
    text(p, Pos2::new(sheet.left() + 92.0 * u, sheet.top() + 22.0 * u), Align2::LEFT_TOP, heading, 20.0 * u, a(faint, 0.9));
    let written = crate::journal::written(page, t);
    let head_n = ((t / 0.5).min(1.0) * 40.0) as usize;
    hand_text(p, Pos2::new(sheet.left() + 92.0 * u, sheet.top() + 52.0 * u), &format!("{}   (night {})", page.date, page.night), head_n, 34.0 * u, ink, page.night + 1);
    let maxw = sheet.width() - 92.0 * u - 40.0 * u;
    let all_lines: Vec<String> = page.lines.iter().cloned().chain(std::iter::once(format!("- {}", page.closing))).collect();
    // Shrink the handwriting a little if the night was long enough to overflow the page.
    let room = sheet.bottom() - top - 24.0 * u;
    let mut shrink = 1.0f32;
    for _ in 0..3 {
        let n: usize = all_lines.iter().map(|l| wrap_lines(p, l, 30.0 * u * shrink, maxw).len()).sum();
        if n as f32 * lh * shrink + lh * 0.3 <= room {
            break;
        }
        shrink *= 0.84;
    }
    let (size, lh) = (30.0 * u * shrink, lh * shrink);
    let mut y = top + 6.0 * u;
    let all: Vec<&String> = page.lines.iter().chain(std::iter::once(&page.closing)).collect();
    for (i, line) in all.iter().enumerate() {
        let closing = i == all.len() - 1;
        let text_line = if closing { format!("- {line}") } else { (*line).clone() };
        let wrapped = wrap_lines(p, &text_line, size, maxw - if closing { 20.0 * u } else { 0.0 });
        if closing {
            y += lh * 0.3;
        }
        let mut left = written.get(i).copied().unwrap_or(0) + if closing && written.get(i).copied().unwrap_or(0) > 0 { 2 } else { 0 };
        let col = if closing { Color32::from_rgb(110, 50, 140) } else { ink };
        for (j, sub) in wrapped.iter().enumerate() {
            let n = sub.chars().count();
            let shown = left.min(n);
            let x = sheet.left() + 92.0 * u + if closing { 20.0 * u } else { 0.0 };
            if shown > 0 {
                hand_text(p, Pos2::new(x, y), sub, shown, size, col, (i * 31 + j * 7) as u32);
            }
            left = left.saturating_sub(n + 1);
            y += lh;
        }
    }
}

pub fn draw_journal(p: &Painter, m: &Metrics, f: &Flow) {
    let Some(page) = f.save.journal.get(f.journal_page) else { return };
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, a(Color32::from_rgb(6, 4, 14), 0.9));
    let heading = if f.woke_early { "morning. i slid out early." } else { "morning" };
    let w = (m.w * 0.62).min(900.0 * m.u).max(440.0 * m.u);
    let sheet = Rect::from_center_size(Pos2::new(m.w * 0.5, m.h * 0.5), Vec2::new(w, m.h * 0.84));
    draw_journal_page(p, m, sheet, page, f.screen_t, heading);
    draw_chart_beside(p, m, sheet, &f.save.journal, f.journal_page, f.screen_t);
    let total = crate::journal::total_secs(page);
    let done = f.screen_t >= total;
    let hint = if done { "ENTER: close the journal" } else { "ENTER: finish the page" };
    let blink = if done { 0.6 + 0.3 * (f.screen_t * 3.0).sin().abs() } else { 0.55 };
    text(p, Pos2::new(m.w * 0.5, m.h - 18.0 * m.u), Align2::CENTER_BOTTOM, hint, 22.0 * m.u, a(GOLD, blink));
}

/// The journal as a tab of the memories screen: leaf through the nights.
pub fn draw_journal_tab(p: &Painter, m: &Metrics, f: &Flow) {
    let u = m.u;
    let n = f.save.journal.len();
    if n == 0 {
        text(p, Pos2::new(60.0 * u, 226.0 * u), Align2::LEFT_TOP, "no pages yet. each morning you wake, a page is written here.", 24.0 * u, a(PAPER, 0.7));
        return;
    }
    let i = f.journal_page.min(n - 1);
    let w = (m.w * 0.62).min(900.0 * u).max(440.0 * u);
    let sheet = Rect::from_min_max(Pos2::new((m.w - w) * 0.5, 138.0 * u), Pos2::new((m.w + w) * 0.5, m.h - 52.0 * u));
    draw_journal_page(p, m, sheet, &f.save.journal[i], 1.0e6, &format!("page {} of {}", i + 1, n));
    draw_chart_beside(p, m, sheet, &f.save.journal, i, f.screen_t);
    text(p, Pos2::new(m.w - 60.0 * u, m.h - 28.0 * u), Align2::RIGHT_BOTTOM, "up/down: leaf through the nights   left/right: dreamers", 22.0 * u, a(Color32::from_rgb(150, 146, 160), 0.8));
}

/// The dream chart in the margin right of a journal sheet, when there is room for it.
fn draw_chart_beside(p: &Painter, m: &Metrics, sheet: Rect, pages: &[crate::journal::Page], at: usize, t: f32) {
    let u = m.u;
    let room = m.w - sheet.right() - 36.0 * u;
    let side = room.min(230.0 * u);
    if side < 140.0 * u || !pages.iter().any(|p| p.chart.is_some()) {
        return;
    }
    let r = Rect::from_min_size(Pos2::new(sheet.right() + 18.0 * u + (room - side) * 0.5, sheet.top() + 30.0 * u), Vec2::splat(side));
    draw_chart(p, m, r, pages, at, t);
}

/// The dream chart: every charted night as a dot, the one on view blinking red.
pub fn draw_chart(p: &Painter, m: &Metrics, r: Rect, pages: &[crate::journal::Page], at: usize, t: f32) {
    let u = m.u;
    let paper = Color32::from_rgb(230, 222, 200);
    p.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(12, 10, 24, 220));
    p.rect_stroke(r, 0.0, Stroke::new(1.0 * u, a(paper, 0.35)));
    let c = r.center();
    let half = r.width() * 0.5 - 22.0 * u;
    p.line_segment([Pos2::new(c.x - half, c.y), Pos2::new(c.x + half, c.y)], Stroke::new(1.0 * u, a(paper, 0.3)));
    p.line_segment([Pos2::new(c.x, c.y - half), Pos2::new(c.x, c.y + half)], Stroke::new(1.0 * u, a(paper, 0.3)));
    let small = 11.0 * u;
    text(p, Pos2::new(c.x, r.top() + 5.0 * u), Align2::CENTER_TOP, "UPPER", small, a(paper, 0.7));
    text(p, Pos2::new(c.x, r.bottom() - 5.0 * u), Align2::CENTER_BOTTOM, "DOWNER", small, a(paper, 0.7));
    text(p, Pos2::new(r.left() + 4.0 * u, c.y - 3.0 * u), Align2::LEFT_BOTTOM, "STATIC", small, a(paper, 0.7));
    text(p, Pos2::new(r.right() - 4.0 * u, c.y - 3.0 * u), Align2::RIGHT_BOTTOM, "DYNAMIC", small, a(paper, 0.7));
    let place = |q: [f32; 2]| Pos2::new(c.x + q[0] * half, c.y - q[1] * half);
    let n = pages.len();
    for (i, pg) in pages.iter().enumerate() {
        let Some(q) = pg.chart else { continue };
        if i == at {
            continue;
        }
        // Older nights fade toward the paper.
        let age = (n - i) as f32 / n.max(1) as f32;
        let col = Color32::from_rgb(110 + (100.0 * age) as u8, 170, 230 - (60.0 * age) as u8);
        p.circle_filled(place(q), 3.0 * u, a(col, 0.85 - 0.5 * age));
    }
    if let Some(q) = pages.get(at).and_then(|p| p.chart) {
        let blink = 0.55 + 0.45 * (t * 4.0).sin().abs();
        p.circle_filled(place(q), 5.0 * u, a(Color32::from_rgb(235, 60, 60), blink));
    }
    if let Some(avg) = crate::chart::recent(&pages[..(at + 1).min(n)]) {
        let line = format!("your dreams lean {}", crate::chart::lean_name(crate::chart::lean(avg)));
        text(p, Pos2::new(c.x, r.bottom() + 8.0 * u), Align2::CENTER_TOP, &line, 13.0 * u, a(paper, 0.75));
    }
}
