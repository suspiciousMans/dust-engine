//! Title screen: a quiet radar, the name, and a short menu.

use dust_engine::pixel::PixelCanvas;
use glam::Vec2;

use crate::art;
use crate::kit::{self, Rect};
use crate::palette::*;
use crate::story::Story;

pub fn items(has_continue: bool, slow: bool, slot: u32) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    if has_continue {
        v.push("CONTINUE".into());
    }
    v.push("NEW SHIFT".into());
    v.push(format!("SLOT {slot}: CHANGE"));
    v.push("CONTROLS".into());
    v.push(if slow { "PACE: SLOW" } else { "PACE: NORMAL" }.into());
    v.push("QUIT".into());
    v
}

pub fn row_rect(i: usize) -> Rect {
    Rect::new(112, 122 + i as i32 * 11, 96, 10)
}

pub fn draw(
    c: &mut PixelCanvas,
    story: &Story,
    items: &[&str],
    sel: usize,
    time: f32,
    status: &[String],
) {
    c.clear(BLACK);
    let center = Vec2::new(160.0, 100.0);
    // Backdrop radar: three dotted rings, a slow sweep and two drifting blips.
    for r in [34.0f32, 68.0, 102.0] {
        let steps = (r * 5.0) as i32;
        for i in (0..steps).step_by(3) {
            let a = i as f32 / steps as f32 * std::f32::consts::TAU;
            let p = center + Vec2::new(a.cos(), a.sin()) * r;
            c.set(p.x as i32, p.y as i32, DIM);
        }
    }
    c.hline(0, 319, 100, DIM);
    c.vline(160, 0, 199, DIM);
    let sweep = time * std::f32::consts::TAU / 8.0;
    for k in 0..24 {
        let a = sweep - k as f32 * 0.028;
        for d in (4..130).step_by(2) {
            let p = center + Vec2::new(a.cos(), a.sin()) * d as f32;
            if (p.x as i32 + p.y as i32 + k) % 2 == 0 || k < 2 {
                c.set(p.x as i32, p.y as i32, if k < 2 { MID } else { DIM });
            }
        }
    }
    for (r, a0, w) in [(58.0f32, 0.7, 0.05), (92.0, 3.9, -0.03)] {
        let a = a0 + time * w;
        let p = center + Vec2::new(a.cos(), a.sin()) * r;
        let seen = (1.0 - ((sweep - a).rem_euclid(std::f32::consts::TAU) / 6.28)).powi(3);
        if seen > 0.25 {
            c.rect(
                p.x as i32 - 1,
                p.y as i32 - 1,
                3,
                3,
                if seen > 0.7 { BRIGHT } else { MID },
            );
        }
    }

    // A few rocks and a late ship on the right.
    for (x, y, r) in [(262, 140, 6), (284, 160, 4), (240, 168, 3)] {
        let pts: Vec<(i32, i32)> = (0..9)
            .map(|k| {
                let a = k as f32 * 0.7;
                let rr = r as f32 + ((k * 7) % 3) as f32 - 1.0;
                (x + (a.cos() * rr) as i32, y + (a.sin() * rr) as i32)
            })
            .collect();
        c.polygon(&pts, DIM);
    }
    let drift = (time * 4.0) as i32 % 120;
    art::ship(c, 236 + drift / 3, 170 - drift / 8, time, MID);
    // Name plate over a black box so the radar never fights the letters.
    // Feathered: solid core, ordered-dither falloff over 10px so beams and the
    // radar fade out behind the title instead of ending on a hard edge.
    const FEATHER: i32 = 10;
    const BAYER: [i32; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
    c.fill_rect(56, 36, 208, 66, BLACK);
    for y in 36 - FEATHER..102 + FEATHER {
        for x in 56 - FEATHER..264 + FEATHER {
            let dx = (56 - x).max(x - 263).max(0);
            let dy = (36 - y).max(y - 101).max(0);
            let d = dx.max(dy);
            if d > 0 && d <= FEATHER {
                let keep = (FEATHER - d + 1) * 16 / (FEATHER + 1);
                if BAYER[((y & 3) * 4 + (x & 3)) as usize] < keep {
                    c.set(x, y, BLACK);
                }
            }
        }
    }
    let logo = "PHOSPHOR";
    let w = PixelCanvas::text_width_scaled(logo, 4);
    let x = 160 - w / 2;
    c.text_scaled(x + 1, 47, logo, DIM, 4);
    c.text_scaled(x, 46, logo, BRIGHT, 4);
    c.hline(x, x + w, 82, MID);
    c.text_centered(160, 88, &format!("{} BEACON STATION", story.station), MID);
    c.text_centered(
        160,
        97,
        &format!("SIGNAL TECHNICIAN  /  {}", story.belt),
        DIM,
    );

    for (i, label) in items.iter().enumerate() {
        let r = row_rect(i);
        if i == sel {
            c.fill_rect(r.x, r.y, r.w, r.h, BRIGHT);
        }
        c.text_centered(
            r.x + r.w / 2,
            r.y + 2,
            label,
            if i == sel { BLACK } else { MID },
        );
    }
    // Where the player stands: the night they are on, the key, the endings found.
    for l in status.iter().filter(|l| !l.starts_with("ENDINGS")).take(1) {
        let w = PixelCanvas::text_width(l) + 6;
        c.fill_rect(160 - w / 2, 107, w, 9, BLACK);
        c.text_centered(160, 108, l, MID);
    }
    if let Some(l) = status.iter().find(|l| l.starts_with("ENDINGS")) {
        c.text_right(280, 189, l, MID);
    }
    let x = kit::hint(c, 8, 189, "UP/DN", "SELECT");
    kit::hint(c, x + 6, 189, "ENTER", "CONFIRM");
    c.text_right(314, 189, "V1.0", DIM);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continue_only_when_a_save_exists() {
        assert_eq!(
            items(false, false, 2),
            vec!["NEW SHIFT", "SLOT 2: CHANGE", "CONTROLS", "PACE: NORMAL", "QUIT"]
        );
        assert_eq!(items(true, true, 1)[0], "CONTINUE");
        assert!(items(false, true, 1).iter().any(|s| s == "PACE: SLOW"));
    }

    #[test]
    fn title_draws() {
        let mut c = PixelCanvas::new(320, 200);
        draw(
            &mut c,
            &Story::builtin(),
            &items(true, false, 1).iter().map(|s| s.as_str()).collect::<Vec<_>>(),
            1,
            2.0,
            &["NIGHT 04".into()],
        );
        assert!(c.pixels().chunks(4).filter(|p| p[1] > 0).count() > 800);
    }
}
