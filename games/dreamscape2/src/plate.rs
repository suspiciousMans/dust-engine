//! The house style of every screen: a night-printed journal.
//!
//! The dreams are drawn like engravings pulled on warm paper (see the shaders), so the interface
//! is set like the book they are printed in: one old-style face (IM Fell English, with its small
//! caps and italic), hairline rules, square ink plates, a single red ink for what is chosen or
//! urgent, and plain Plex Mono only for keys. No rounded pills, no glows, no rainbow.

use dust_engine::ui::egui::{self, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2};

// ---------------------------------------------------------------- inks

/// The paper: body text and hairlines.
pub const BONE: Color32 = Color32::from_rgb(236, 227, 204);
/// Faded type: hints, disabled rows, captions.
pub const FADED: Color32 = Color32::from_rgb(150, 140, 122);
/// The plate: the dark ink behind panels.
pub const NIGHT: Color32 = Color32::from_rgb(17, 15, 23);
/// Rubric red: the one accent. What is chosen, what is urgent.
pub const RUBRIC: Color32 = Color32::from_rgb(222, 86, 60);
/// Old gold: dust, rewards.
pub const OCHRE: Color32 = Color32::from_rgb(218, 172, 84);
/// Verdigris: lucidity, shards, the cool things.
pub const VERDIGRIS: Color32 = Color32::from_rgb(128, 190, 170);
/// Madder: danger and curses.
pub const MADDER: Color32 = Color32::from_rgb(206, 64, 76);

pub fn a(c: Color32, alpha: f32) -> Color32 {
    let [r, g, b, _] = c.to_array();
    Color32::from_rgba_unmultiplied(r, g, b, (alpha.clamp(0.0, 1.0) * 255.0) as u8)
}

// ---------------------------------------------------------------- type

pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.into(), FontData::from_static(bytes));
    };
    add("fell", include_bytes!("../assets/fonts/IMFellEnglish-Regular.ttf"));
    add("fell-it", include_bytes!("../assets/fonts/IMFellEnglish-Italic.ttf"));
    add("fell-sc", include_bytes!("../assets/fonts/IMFellEnglishSC-Regular.ttf"));
    add("plex", include_bytes!("../assets/fonts/IBMPlexMono-Medium.ttf"));
    // egui's own faces stay at the back of every family for glyphs the Fell lacks (arrows, ≈, ◇).
    let fallback: Vec<String> = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let fam = |first: &[&str]| -> Vec<String> { first.iter().map(|s| s.to_string()).chain(["plex".to_string()]).chain(fallback.iter().cloned()).collect() };
    fonts.families.insert(FontFamily::Proportional, fam(&["fell"]));
    fonts.families.insert(FontFamily::Monospace, fam(&["fell"]));
    fonts.families.insert(FontFamily::Name("italic".into()), fam(&["fell-it", "fell"]));
    fonts.families.insert(FontFamily::Name("caps".into()), fam(&["fell-sc", "fell"]));
    fonts.families.insert(FontFamily::Name("key".into()), fam(&["plex"]));
    ctx.set_fonts(fonts);
}

pub fn roman(size: f32) -> FontId {
    FontId::proportional(size)
}
pub fn italic(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("italic".into()))
}
pub fn caps(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("caps".into()))
}
pub fn key(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("key".into()))
}

/// "NEW RUN" -> "New run": set in the small-caps face it reads as N-EW RUN, a capital and small capitals.
pub fn sc(s: &str) -> String {
    let low = s.to_lowercase();
    let mut c = low.chars();
    match c.next() {
        Some(f) => f.to_uppercase().chain(c).collect(),
        None => low,
    }
}

/// Letter-spaced: wide tracking for small capitals and titles.
pub fn spaced(s: &str, gaps: usize) -> String {
    let gap: String = std::iter::repeat('\u{2009}').take(gaps).collect();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 {
            out.push_str(&gap);
        }
        out.push(ch);
    }
    out
}

/// 1 -> "i", 14 -> "xiv": how the journal numbers nights and acts.
pub fn roman_numeral(mut n: u32) -> String {
    if n == 0 {
        return "o".into();
    }
    let table = [(1000, "m"), (900, "cm"), (500, "d"), (400, "cd"), (100, "c"), (90, "xc"), (50, "l"), (40, "xl"), (10, "x"), (9, "ix"), (5, "v"), (4, "iv"), (1, "i")];
    let mut out = String::new();
    for (v, s) in table {
        while n >= v {
            out.push_str(s);
            n -= v;
        }
    }
    out
}

pub fn put(p: &Painter, pos: Pos2, anchor: Align2, s: &str, font: FontId, color: Color32) -> Rect {
    p.text(pos, anchor, s, font, color)
}

// ---------------------------------------------------------------- ornaments

/// A hairline rule with a small lozenge in the middle, the printer's section break.
pub fn rule(p: &Painter, c: Pos2, half: f32, col: Color32, u: f32) {
    let gap = 7.0 * u;
    p.line_segment([Pos2::new(c.x - half, c.y), Pos2::new(c.x - gap, c.y)], Stroke::new(1.0 * u, col));
    p.line_segment([Pos2::new(c.x + gap, c.y), Pos2::new(c.x + half, c.y)], Stroke::new(1.0 * u, col));
    lozenge(p, c, 3.2 * u, col);
}

pub fn hairline(p: &Painter, a0: Pos2, a1: Pos2, col: Color32, u: f32) {
    p.line_segment([a0, a1], Stroke::new(1.0 * u, col));
}

pub fn lozenge(p: &Painter, c: Pos2, r: f32, col: Color32) {
    let pts = vec![c + Vec2::new(0.0, -r), c + Vec2::new(r * 0.7, 0.0), c + Vec2::new(0.0, r), c + Vec2::new(-r * 0.7, 0.0)];
    p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
}

pub fn lozenge_open(p: &Painter, c: Pos2, r: f32, col: Color32, u: f32) {
    let pts = vec![c + Vec2::new(0.0, -r), c + Vec2::new(r * 0.7, 0.0), c + Vec2::new(0.0, r), c + Vec2::new(-r * 0.7, 0.0)];
    p.add(Shape::closed_line(pts, Stroke::new(1.0 * u, col)));
}

/// The ink plate every panel sits on: square, dark, a hairline frame inset from the edge and
/// small corner ticks outside it, like a plate mark pressed into paper.
pub fn plate(p: &Painter, r: Rect, edge: Color32, fill_alpha: f32, u: f32) {
    p.rect_filled(r, 0.0, a(NIGHT, fill_alpha));
    let inset = r.shrink(4.0 * u);
    p.rect_stroke(inset, 0.0, Stroke::new(1.0 * u, edge));
    let t = 7.0 * u;
    let o = 2.0 * u;
    for (cx, cy, sx, sy) in [(r.left(), r.top(), 1.0, 1.0), (r.right(), r.top(), -1.0, 1.0), (r.left(), r.bottom(), 1.0, -1.0), (r.right(), r.bottom(), -1.0, -1.0)] {
        let c = Pos2::new(cx - sx * o, cy - sy * o);
        p.line_segment([c, c + Vec2::new(sx * t, 0.0)], Stroke::new(1.0 * u, edge));
        p.line_segment([c, c + Vec2::new(0.0, sy * t)], Stroke::new(1.0 * u, edge));
    }
}

/// A quiet caption strip: no frame, just ink behind the words and a hairline under them.
pub fn strip(p: &Painter, r: Rect, under: Color32, k: f32, u: f32) {
    p.rect_filled(r, 0.0, a(NIGHT, 0.62 * k));
    p.line_segment([Pos2::new(r.left(), r.bottom()), Pos2::new(r.right(), r.bottom())], Stroke::new(1.0 * u, a(under, 0.7 * k)));
}

/// A key, as set in a manual: the letter in plain mono inside a hairline box. Returns its rect.
pub fn keycap(p: &Painter, left_center: Pos2, label: &str, size: f32, col: Color32, u: f32) -> Rect {
    let g = p.layout_no_wrap(label.to_string(), key(size), col);
    let sz = g.size();
    let r = Rect::from_min_size(Pos2::new(left_center.x, left_center.y - sz.y * 0.5 - 2.0 * u), Vec2::new(sz.x + 9.0 * u, sz.y + 4.0 * u));
    p.rect_stroke(r, 0.0, Stroke::new(1.0 * u, a(col, 0.7)));
    p.galley(Pos2::new(r.left() + 4.5 * u, r.top() + 2.0 * u), g, col);
    r
}

/// A dotted leader between a label and its value, as in a table of contents.
pub fn leader(p: &Painter, x0: f32, x1: f32, y: f32, col: Color32, u: f32) {
    let step = 6.0 * u;
    let mut x = x0 + step * 0.5;
    while x < x1 - step * 0.25 {
        p.circle_filled(Pos2::new(x, y), 0.8 * u, col);
        x += step;
    }
}

/// A thin gauge: a hairline track and a solid bar.
pub fn gauge(p: &Painter, r: Rect, k: f32, fill: Color32, u: f32) {
    p.rect_filled(r, 0.0, a(NIGHT, 0.55));
    let mut f = r;
    f.set_width(r.width() * k.clamp(0.0, 1.0));
    p.rect_filled(f, 0.0, fill);
    p.rect_stroke(r, 0.0, Stroke::new(1.0 * u, a(BONE, 0.35)));
}

/// An engraved eye: an almond of two hatched lids, a ringed iris and a pupil. `open` 0..1.
/// `look` moves the iris (screen x right, y down, -1..1). Lucid adds a ring of short rays.
pub fn engraved_eye(p: &Painter, c: Pos2, w: f32, open: f32, look: [f32; 2], iris: Color32, line: Color32, lucid: bool, t: f32, u: f32) {
    let h = w * 0.42 * open.clamp(0.0, 1.0);
    let n = 22;
    let lid = |s: f32, sign: f32| Pos2::new(c.x - w + 2.0 * w * s, c.y + sign * h * (1.0 - (2.0 * s - 1.0).powi(2)));
    let top: Vec<Pos2> = (0..=n).map(|i| lid(i as f32 / n as f32, -1.0)).collect();
    let bot: Vec<Pos2> = (0..=n).map(|i| lid(i as f32 / n as f32, 1.0)).collect();
    let mut almond = top.clone();
    almond.extend(bot.iter().rev().skip(1).take(n - 1));
    p.add(Shape::convex_polygon(almond, a(NIGHT, 0.85 * line.a() as f32 / 255.0), Stroke::NONE));
    if open > 0.12 {
        let ir = (h * 0.92).min(w * 0.36);
        let ic = c + Vec2::new(look[0] * (w - ir) * 0.45, look[1] * h * 0.25);
        p.circle_filled(ic, ir, a(iris, 0.9 * line.a() as f32 / 255.0));
        // Engraved iris: radial strokes.
        for i in 0..14 {
            let ang = i as f32 / 14.0 * std::f32::consts::TAU;
            let d = Vec2::new(ang.cos(), ang.sin());
            p.line_segment([ic + d * ir * 0.45, ic + d * ir * 0.95], Stroke::new(0.8 * u, a(NIGHT, 0.45 * line.a() as f32 / 255.0)));
        }
        p.circle_stroke(ic, ir, Stroke::new(1.0 * u, line));
        p.circle_filled(ic, ir * 0.38, a(NIGHT, line.a() as f32 / 255.0));
        p.circle_filled(ic + Vec2::new(ir * 0.3, -ir * 0.3), ir * 0.13, a(BONE, 0.9 * line.a() as f32 / 255.0));
    }
    p.add(Shape::line(top.clone(), Stroke::new(1.6 * u, line)));
    p.add(Shape::line(bot.clone(), Stroke::new(1.0 * u, line)));
    // Hatching above the upper lid: the engraver's shading of the brow.
    for i in 3..n - 2 {
        if i % 2 == 0 {
            let q = top[i];
            let lift = 3.5 * u * (1.0 - ((i as f32 / n as f32) * 2.0 - 1.0).powi(2));
            p.line_segment([q + Vec2::new(0.0, -2.0 * u), q + Vec2::new(1.5 * u, -2.0 * u - lift)], Stroke::new(0.8 * u, a(line, 0.6 * line.a() as f32 / 255.0)));
        }
    }
    if lucid {
        for i in 0..12 {
            let ang = i as f32 / 12.0 * std::f32::consts::TAU + t * 0.15;
            let d = Vec2::new(ang.cos(), ang.sin() * 0.55);
            let r0 = w * 1.18;
            let len = if i % 2 == 0 { 0.22 } else { 0.12 };
            p.line_segment([c + d * r0, c + d * r0 * (1.0 + len)], Stroke::new(1.0 * u, a(OCHRE, 0.85 * line.a() as f32 / 255.0)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_caps_case() {
        assert_eq!(sc("NEW RUN"), "New run");
        assert_eq!(sc(""), "");
        assert_eq!(spaced("ab", 1), "a\u{2009}b");
        assert_eq!(roman_numeral(14), "xiv");
        assert_eq!(roman_numeral(1), "i");
    }
}
