//! The ending: the epilogue typed out page by page, then the shift record,
//! which hands the player's own night back to them: what they wrote in the
//! log, the key they found, the callsigns they brought home.

use dust_engine::pixel::PixelCanvas;

use crate::art;
use crate::chrome;
use crate::kit::{self, Rect};
use crate::palette::*;
use crate::save::Save;
use crate::story::Story;

const PANEL: Rect = Rect::new(12, 17, 296, 164);
const COLS: usize = 47;
const LINE: i32 = 9;
const PARA: i32 = 4;
/// Height of the ending's banner at the top of each page, and the gap under it.
const BANNER: i32 = 34;
const GAP: i32 = 6;
pub const TYPE_RATE: f32 = 45.0;

/// One screenful of the epilogue: lines, with `None` for a paragraph gap.
pub type Page = Vec<Option<String>>;

/// The ending's prose (with any extras the save earned) split into pages.
pub fn pages(story: &Story, ending: Option<usize>, save: &Save) -> Vec<Page> {
    let mut paras: Vec<&str> = Vec::new();
    if let Some(e) = ending.and_then(|i| story.endings.get(i)) {
        paras.extend(e.text.iter().map(|s| s.as_str()));
        for (flag, line) in &e.extras {
            if save.flags.contains(flag) {
                paras.push(line);
            }
        }
    }
    let room = PANEL.inset(4).h - 4 - BANNER - GAP;
    let mut out: Vec<Page> = Vec::new();
    let mut page: Page = Vec::new();
    let mut used = 0;
    for p in paras {
        let lines = kit::wrap(p, COLS);
        let need = lines.len() as i32 * LINE + if page.is_empty() { 0 } else { PARA };
        if !page.is_empty() && used + need > room {
            out.push(std::mem::take(&mut page));
            used = 0;
        }
        if !page.is_empty() {
            page.push(None);
            used += PARA;
        }
        for l in lines {
            page.push(Some(l));
            used += LINE;
        }
    }
    if !page.is_empty() {
        out.push(page);
    }
    out
}

/// Characters on a page, for knowing when it has finished typing.
pub fn page_chars(p: &Page) -> usize {
    p.iter().flatten().map(|l| l.chars().count()).sum()
}

/// The log lines the player wrote, night by night.
pub fn log_entries(story: &Story, save: &Save) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for n in 0..story.night_count() {
        for c in &story.night(n).log_choices {
            if save.flags.contains(&c.flag) {
                out.push((n, c.label.clone()));
            }
        }
    }
    out
}

/// Named pilots who made it home at least once (echoes excluded).
pub fn wall(story: &Story, save: &Save) -> Vec<String> {
    story
        .pilots
        .iter()
        .filter(|p| !p.echo && save.flags.contains(&format!("home_{}", p.callsign)))
        .map(|p| p.callsign.clone())
        .collect()
}

pub fn notes_found(story: &Story, save: &Save) -> usize {
    story
        .note_targets()
        .iter()
        .filter(|(n, _)| save.flags.contains(&format!("note_{n}")))
        .count()
}

pub fn draw(
    c: &mut PixelCanvas,
    story: &Story,
    ending: Option<usize>,
    save: &Save,
    page: usize,
    time: f32,
) {
    c.clear(BLACK);
    chrome::status_bar(
        c,
        &story.station,
        story.night_count() - 1,
        480.0,
        save.credits,
    );
    let e = ending.and_then(|i| story.endings.get(i));
    let pages = pages(story, ending, save);
    let total = pages.len() + 1;
    let on_record = page >= pages.len();
    let title = if on_record {
        "SHIFT RECORD"
    } else {
        e.map(|e| e.title.as_str()).unwrap_or("SHIFT COMPLETE")
    };
    let inner = kit::panel(c, PANEL, title, true);
    art::ornate(c, PANEL, MID);
    let typing;
    if on_record {
        typing = false;
        record(c, story, save, inner, time);
    } else {
        let p = &pages[page];
        let mut budget = (time * TYPE_RATE) as usize;
        typing = budget < page_chars(p);
        if let Some(e) = e {
            art::vignette(
                c,
                Rect::new(inner.x, inner.y + 1, inner.w, BANNER),
                &e.id,
                time,
            );
        }
        let mut y = inner.y + 2 + BANNER + GAP;
        let mut cursor = None;
        for l in p {
            match l {
                None => y += PARA,
                Some(l) => {
                    let n = l.chars().count();
                    let shown = budget.min(n);
                    budget -= shown;
                    let t: String = l.chars().take(shown).collect();
                    let end = c.text(inner.x, y, &t, BRIGHT);
                    if shown < n && cursor.is_none() {
                        cursor = Some((end, y));
                    }
                    y += LINE;
                    if shown < n {
                        break;
                    }
                }
            }
        }
        if let Some((x, y)) = cursor {
            c.fill_rect(x, y, 5, 7, BRIGHT);
        }
    }
    // Footer: page dots and what Enter does.
    let fy = 189;
    for i in 0..total {
        let x = 160 - total as i32 * 4 + i as i32 * 8;
        if i == page.min(total - 1) {
            c.fill_rect(x, fy + 1, 5, 5, BRIGHT);
        } else {
            c.rect(x, fy + 1, 5, 5, DIM);
        }
    }
    let what = if typing {
        "SKIP"
    } else if on_record {
        "TITLE"
    } else {
        "NEXT"
    };
    if !typing || (time * 2.0) as i32 % 2 == 0 {
        kit::hint(c, 8, fy, "ENTER", what);
    }
}

fn record(c: &mut PixelCanvas, story: &Story, save: &Save, inner: Rect, time: f32) {
    // Rows reveal one after another so the record reads like a printout.
    let reveal = (time * 8.0) as i32;
    let mut row = 0;
    let mut y = inner.y + 2;
    let show = |row: &mut i32| {
        *row += 1;
        *row <= reveal
    };
    let half = (inner.w - 8) / 2;
    if show(&mut row) {
        kit::kv(
            c,
            inner.x,
            y,
            half,
            "SHIPS HOME",
            &save.ships_home.to_string(),
            BRIGHT,
        );
        kit::kv(
            c,
            inner.x + half + 8,
            y,
            half,
            "SHIPS LOST",
            &save.ships_lost.to_string(),
            if save.ships_lost > 0 { MID } else { DIM },
        );
    }
    y += LINE;
    if show(&mut row) {
        kit::kv(
            c,
            inner.x,
            y,
            half,
            "CREDITS",
            &kit::credits(save.credits),
            BRIGHT,
        );
        let n = notes_found(story, save);
        kit::kv(
            c,
            inner.x + half + 8,
            y,
            half,
            "CHOIR KEY",
            &format!("{n}/7"),
            if n == 7 { BRIGHT } else { MID },
        );
    }
    y += LINE;
    if show(&mut row) {
        let pets = if save.pets == 0 {
            "NEVER PETTED".to_string()
        } else {
            format!("PETTED x{}", save.pets)
        };
        kit::kv(
            c,
            inner.x,
            y,
            half,
            "BISCUIT",
            &pets,
            if save.pets > 0 { BRIGHT } else { DIM },
        );
        kit::kv(
            c,
            inner.x + half + 8,
            y,
            half,
            "ENDINGS",
            &format!("{}/{}", save.endings_seen.len().max(1), story.endings.len()),
            MID,
        );
    }
    y += LINE;
    if show(&mut row) {
        let (_, done) = crate::notebook::counts(story, &save.flags);
        kit::kv(
            c,
            inner.x,
            y,
            half,
            "QUESTIONS",
            &format!("{done}/{} ANSWERED", story.questions.len()),
            MID,
        );
    }
    y += LINE + 3;
    c.hline(inner.x, inner.right() - 1, y - 2, DIM);
    y += 2;
    if show(&mut row) {
        c.text(inner.x, y, "YOUR LOG", MID);
    }
    y += LINE + 1;
    for (n, label) in log_entries(story, save) {
        if show(&mut row) {
            c.text(inner.x, y, &format!("{:02}", n + 1), DIM);
            let l: String = label.chars().take(COLS - 4).collect();
            c.text(inner.x + 18, y, &l, BRIGHT);
        }
        y += LINE;
    }
    y += 3;
    c.hline(inner.x, inner.right() - 1, y - 2, DIM);
    y += 2;
    let names = wall(story, save);
    if show(&mut row) {
        c.text(inner.x, y, "THE WALL", MID);
        c.text_right(inner.right(), y, "CALLSIGNS YOU BROUGHT HOME", DIM);
    }
    y += LINE + 1;
    let mut text = names.join("  ");
    let others = save.ships_home.saturating_sub(names.len() as u32);
    if others > 0 {
        if !text.is_empty() {
            text.push_str("  ");
        }
        text.push_str(&format!("AND {others} MORE"));
    }
    let room = ((inner.bottom() - 10 - y) / LINE).max(0) as usize;
    for l in kit::wrap(&text, COLS).into_iter().take(room) {
        if show(&mut row) {
            c.text(inner.x, y, &l, BRIGHT);
        }
        y += LINE;
    }
    if show(&mut row) {
        c.text_centered(
            inner.x + inner.w / 2,
            inner.bottom() - 8,
            story.line("demo_end"),
            DIM,
        );
    }
}
