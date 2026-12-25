//! The story in the dream: where a note lies, how it is read, and the
//! chapter title when a new act of your own story begins.

use crate::dream::{Dream, Pos, DIRS};
use crate::rng::Rng;
use crate::ui::{text, wrap, Metrics};
use dust_engine::ui::egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, Vec2};

/// The page being read.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub title: String,
    pub body: String,
    pub from: String,
    pub object: String,
    pub count: String,
    pub act: Option<String>,
    pub eye: String,
    /// A line from your place, when the note was read beside a piece of it.
    pub place: Option<String>,
}

/// A chapter title on its way across the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Chapter {
    pub num: &'static str,
    pub name: String,
    pub line: String,
    pub left: f32,
}
pub const CHAPTER_SECS: f32 = 5.5;
/// The arrival toasts go first.
pub const CHAPTER_DELAY: f32 = 5.0;

/// What the eye says when you put a note down.
pub fn eye_line(own_act: Option<usize>) -> &'static str {
    match own_act {
        Some(0) => "that is your handwriting. you may not remember writing it.",
        Some(1) => "you went further than you meant to. good.",
        Some(2) => "it is easier to read down here than anywhere else.",
        Some(_) => "i wrote this one a long time ago. i have been waiting to hand it over.",
        None => "someone else's. you will recognise the weight of it.",
    }
}

/// Where the dream keeps its note: at a district's landmark, away from the
/// start and not on top of anything else; in a small dream, partway down the
/// way. `None` for a nightmare (nothing to read while it hunts you).
pub fn spot(d: &Dream) -> Option<Pos> {
    if d.nightmare {
        return None;
    }
    let g = &d.grid;
    let dist = g.dists(d.start);
    let mut busy: Vec<Pos> = vec![d.start, d.portal, d.shard];
    busy.extend(d.pieces.iter().chain(&d.caches).chain(&d.tokens).chain(&d.lanterns).copied());
    busy.extend(d.exits.iter().map(|e| e.pos));
    busy.extend(d.districts.iter().map(|x| x.anchor));
    let free = |p: Pos| g.floor(p.0 as i32, p.1 as i32) && dist[g.idx(p.0, p.1)] >= 0 && busy.iter().all(|b| (b.0 as i32 - p.0 as i32).abs() + (b.1 as i32 - p.1 as i32).abs() >= 2);
    let mut rng = Rng::new(d.seed ^ 0x4E07E);
    if d.districts.len() > 1 {
        // The second-nearest district that is not the one you start in.
        let mut ds: Vec<_> = d.districts.iter().filter(|x| !x.contains((d.start.0 as i32, d.start.1 as i32))).collect();
        ds.sort_by_key(|x| dist[g.idx(x.anchor.0, x.anchor.1)]);
        let pick = ds.get(1).or(ds.first())?;
        let a = pick.anchor;
        // A cell two steps off the dreamstone, if there is one.
        let mut opts = vec![];
        for r in [2i32, 3, 1] {
            for (dx, dz) in DIRS {
                let (x, z) = (a.0 as i32 + dx * r, a.1 as i32 + dz * r);
                if x >= 0 && z >= 0 && (x as usize) < g.w && (z as usize) < g.h && free((x as usize, z as usize)) {
                    opts.push((x as usize, z as usize));
                }
            }
            if !opts.is_empty() {
                break;
            }
        }
        if !opts.is_empty() {
            return Some(opts[rng.below(opts.len())]);
        }
    }
    let max = dist.iter().copied().max()?;
    let mut cells: Vec<Pos> = (0..dist.len()).map(|i| (i % g.w, i / g.w)).filter(|p| free(*p) && dist[g.idx(p.0, p.1)] as f32 >= max as f32 * 0.4 && dist[g.idx(p.0, p.1)] as f32 <= max as f32 * 0.75).collect();
    if cells.is_empty() {
        cells = (0..dist.len()).map(|i| (i % g.w, i / g.w)).filter(|p| free(*p) && dist[g.idx(p.0, p.1)] > 6).collect();
    }
    if cells.is_empty() {
        return None;
    }
    Some(cells[rng.below(cells.len())])
}

fn a(c: Color32, k: f32) -> Color32 {
    let [r, g, b, _] = c.to_array();
    Color32::from_rgba_unmultiplied(r, g, b, (k.clamp(0.0, 1.0) * 255.0) as u8)
}

/// The full-screen reading view: a paper card over the stilled dream.
pub fn draw_reading(p: &Painter, m: &Metrics, r: &Reading, age: f32) {
    let u = m.u;
    let fade = (age / 0.35).clamp(0.0, 1.0);
    p.rect_filled(Rect::from_min_size(Pos2::ZERO, Vec2::new(m.w, m.h)), 0.0, Color32::from_rgba_unmultiplied(6, 4, 14, (205.0 * fade) as u8));
    let w = (m.w * 0.56).min(940.0 * u).max(420.0 * u);
    let body_h = p.layout(r.body.clone(), FontId::proportional(36.0 * u), Color32::BLACK, w - 108.0 * u).size().y;
    let place_h = r.place.as_ref().map_or(0.0, |l| p.layout(l.clone(), FontId::proportional(25.0 * u), Color32::BLACK, w - 108.0 * u).size().y + 22.0 * u);
    let head = if r.act.is_some() { 34.0 } else { 0.0 } * u + 44.0 * u + 76.0 * u;
    let h = (head + body_h + place_h + 150.0 * u).min(m.h * 0.86);
    let lift = (1.0 - fade) * 24.0 * u;
    let card = Rect::from_center_size(Pos2::new(m.w * 0.5, m.h * 0.46 + lift), Vec2::new(w, h));
    // Shadow, paper, a crease and a strip of tape.
    p.rect_filled(card.translate(Vec2::new(7.0 * u, 9.0 * u)), 3.0 * u, Color32::from_rgba_unmultiplied(0, 0, 0, (110.0 * fade) as u8));
    let paper = Color32::from_rgb(236, 226, 200);
    let shade = Color32::from_rgb(222, 210, 180);
    p.rect_filled(card, 3.0 * u, a(paper, fade));
    p.rect_filled(Rect::from_min_size(card.left_top(), Vec2::new(card.width(), card.height() * 0.5)), 3.0 * u, a(Color32::from_rgb(241, 232, 208), fade));
    p.line_segment([card.left_center(), card.right_center()], Stroke::new(1.5 * u, a(shade, fade)));
    p.rect_stroke(card, 3.0 * u, Stroke::new(1.5 * u, a(Color32::from_rgb(190, 170, 130), fade)));
    p.rect_filled(Rect::from_center_size(Pos2::new(card.center().x, card.top() + 2.0 * u), Vec2::new(120.0 * u, 26.0 * u)), 1.0, Color32::from_rgba_unmultiplied(232, 205, 120, (150.0 * fade) as u8));
    let ink = Color32::from_rgb(52, 38, 34);
    let faint = Color32::from_rgb(130, 108, 84);
    let pad = 54.0 * u;
    let mut y = card.top() + 44.0 * u;
    if let Some(act) = &r.act {
        text(p, Pos2::new(card.center().x, y), Align2::CENTER_TOP, act, 20.0 * u, a(Color32::from_rgb(150, 100, 40), fade));
        y += 34.0 * u;
    }
    text(p, Pos2::new(card.center().x, y), Align2::CENTER_TOP, &r.title, 42.0 * u, a(ink, fade));
    y += 70.0 * u;
    let used = wrap(p, Pos2::new(card.left() + pad, y), card.width() - pad * 2.0, &r.body, 36.0 * u, a(ink, fade));
    y += used + 28.0 * u;
    // Read beside a piece of your place: the page picks up a line of it, in pencil.
    if let Some(line) = &r.place {
        p.line_segment([Pos2::new(card.left() + pad, y - 10.0 * u), Pos2::new(card.left() + pad + 90.0 * u, y - 10.0 * u)], Stroke::new(1.5 * u, a(faint, fade)));
        wrap(p, Pos2::new(card.left() + pad, y), card.width() - pad * 2.0, line, 25.0 * u, a(Color32::from_rgb(96, 84, 150), fade));
    }
    text(p, Pos2::new(card.right() - pad, card.bottom() - 62.0 * u), Align2::RIGHT_TOP, &format!("— {}", r.from), 28.0 * u, a(ink, fade));
    text(p, Pos2::new(card.left() + pad, card.bottom() - 40.0 * u), Align2::LEFT_TOP, &format!("found on a {}   ·   {}", r.object, r.count), 19.0 * u, a(faint, fade));
    // The eye, under the card.
    let k = ((age - 0.6) / 0.8).clamp(0.0, 1.0);
    p.text(Pos2::new(m.w * 0.5, card.bottom() + 28.0 * u), Align2::CENTER_TOP, &r.eye, FontId::proportional(24.0 * u), a(Color32::from_rgb(190, 175, 255), k));
    let hint = (age - 0.7).clamp(0.0, 1.0) * (0.6 + 0.3 * (age * 3.0).sin().abs());
    text(p, Pos2::new(m.w * 0.5, m.h - 26.0 * u), Align2::CENTER_BOTTOM, "ENTER or click to put it away", 20.0 * u, a(Color32::from_rgb(255, 215, 110), hint));
}

/// A chapter title across the middle of the screen.
pub fn draw_chapter(p: &Painter, m: &Metrics, c: &Chapter) {
    let u = m.u;
    if c.left > CHAPTER_SECS {
        return;
    }
    let age = CHAPTER_SECS - c.left;
    let k = (age / 1.2).min(1.0).min(c.left / 1.4).clamp(0.0, 1.0);
    let band = Rect::from_center_size(Pos2::new(m.w * 0.5, m.h * 0.47), Vec2::new(m.w, 170.0 * u));
    p.rect_filled(band, 0.0, Color32::from_rgba_unmultiplied(4, 2, 12, (150.0 * k) as u8));
    let gold = Color32::from_rgb(255, 215, 110);
    text(p, Pos2::new(m.w * 0.5, band.top() + 22.0 * u), Align2::CENTER_TOP, &format!("ACT {}", c.num), 22.0 * u, a(gold, k * 0.9));
    let spaced: String = c.name.chars().flat_map(|ch| [ch, ' ']).collect();
    text(p, Pos2::new(m.w * 0.5, band.top() + 52.0 * u), Align2::CENTER_TOP, spaced.trim_end(), 52.0 * u, a(Color32::from_rgb(240, 234, 220), k));
    text(p, Pos2::new(m.w * 0.5, band.top() + 122.0 * u), Align2::CENTER_TOP, &c.line, 22.0 * u, a(Color32::from_rgb(190, 175, 255), k * 0.9));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dream::{generate, ALL_THEMES};

    #[test]
    fn every_calm_dream_keeps_its_note_reachable_and_off_the_start() {
        for t in ALL_THEMES {
            for depth in [1, 4, 9] {
                for seed in 0..4u64 {
                    let d = generate(t, depth, seed * 311 + depth as u64, false, false);
                    let s = spot(&d).unwrap_or_else(|| panic!("{t:?} d{depth} s{seed}: no spot"));
                    let dist = d.grid.dists(d.start);
                    assert!(d.grid.floor(s.0 as i32, s.1 as i32));
                    assert!(dist[d.grid.idx(s.0, s.1)] >= 6, "{t:?}: note too near the start");
                    assert_ne!(s, d.portal);
                    assert!(!d.caches.contains(&s) && !d.pieces.contains(&s));
                }
            }
        }
    }

    #[test]
    fn nightmares_hold_no_note() {
        let d = generate(crate::dream::Theme::Lobby, 5, 9, false, true);
        assert!(spot(&d).is_none());
    }
}
