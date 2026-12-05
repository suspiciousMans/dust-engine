//! The keeper's notebook: every question the night has raised, and the answers
//! found so far. Open questions are the hook; closing one is the reward.

use std::collections::BTreeSet;

use dust_engine::pixel::PixelCanvas;

use crate::art;
use crate::kit::{self, Rect};
use crate::palette::*;
use crate::story::Story;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Q {
    Hidden,
    Open,
    Answered,
}

pub fn states(story: &Story, flags: &BTreeSet<String>) -> Vec<Q> {
    story
        .questions
        .iter()
        .map(|q| {
            if q.close_any.iter().any(|f| flags.contains(f)) {
                Q::Answered
            } else if q.open_any.iter().any(|f| flags.contains(f)) {
                Q::Open
            } else {
                Q::Hidden
            }
        })
        .collect()
}

pub fn counts(story: &Story, flags: &BTreeSet<String>) -> (usize, usize) {
    let s = states(story, flags);
    (
        s.iter().filter(|q| **q == Q::Open).count(),
        s.iter().filter(|q| **q == Q::Answered).count(),
    )
}

pub const PANEL: Rect = Rect::new(16, 14, 288, 170);

/// Questions in the order the notebook lists them: open first, then answered.
pub fn listed(story: &Story, flags: &BTreeSet<String>) -> Vec<(usize, Q)> {
    let st = states(story, flags);
    let mut v: Vec<(usize, Q)> = st
        .iter()
        .enumerate()
        .filter(|(_, q)| **q == Q::Open)
        .map(|(i, q)| (i, *q))
        .collect();
    v.extend(
        st.iter()
            .enumerate()
            .filter(|(_, q)| **q == Q::Answered)
            .map(|(i, q)| (i, *q)),
    );
    v
}

/// Draws the notebook over whatever is behind it; `sel` picks the row whose
/// answer shows at the foot of the page.
/// The question row under `p`, if any (rows are drawn from the top of the panel).
pub fn row_at(p: glam::Vec2, count: usize) -> Option<usize> {
    let inner = PANEL.inset(4);
    (0..count).find(|k| Rect::new(inner.x, inner.y + 11 + *k as i32 * 10, inner.w, 9).contains(p))
}

pub fn draw(c: &mut PixelCanvas, story: &Story, flags: &BTreeSet<String>, sel: usize, time: f32) {
    c.fill_rect(PANEL.x - 2, PANEL.y - 4, PANEL.w + 4, PANEL.h + 6, BLACK);
    let inner = kit::panel(c, PANEL, "NOTEBOOK", true);
    art::ornate(c, PANEL, MID);
    let list = listed(story, flags);
    let open = list.iter().filter(|(_, q)| *q == Q::Open).count();
    let done = list.len() - open;
    c.text_right(
        inner.right(),
        inner.y,
        &format!("{open} OPEN  {done} ANSWERED"),
        MID,
    );
    let mut y = inner.y + 12;
    if list.is_empty() {
        c.text(inner.x, y, "NOTHING WRITTEN YET. THE NIGHT IS YOUNG.", DIM);
    }
    let sel = sel.min(list.len().saturating_sub(1));
    for (k, (i, q)) in list.iter().enumerate() {
        let r = Rect::new(inner.x, y - 1, inner.w, 9);
        let on = k == sel;
        if on {
            c.fill_rect(r.x, r.y, r.w, r.h, BRIGHT);
        }
        let (mark, col) = match q {
            Q::Open => {
                let blink = (time * 1.5) as i32 % 2 == 0;
                (
                    "?",
                    if on {
                        BLACK
                    } else if blink {
                        BRIGHT
                    } else {
                        MID
                    },
                )
            }
            _ => ("*", if on { BLACK } else { DIM }),
        };
        c.text(inner.x + 2, y, mark, col);
        let ask_col = if on {
            BLACK
        } else if *q == Q::Open {
            BRIGHT
        } else {
            MID
        };
        c.text(inner.x + 12, y, &story.questions[*i].ask, ask_col);
        y += 10;
    }
    // The answer, or the lack of one, for the selected question.
    let foot = inner.bottom() - 30;
    c.hline(inner.x, inner.right() - 1, foot - 4, DIM);
    if let Some((i, q)) = list.get(sel) {
        if *q == Q::Answered {
            for (k, l) in kit::wrap(&story.questions[*i].answer, 46)
                .iter()
                .take(2)
                .enumerate()
            {
                c.text(inner.x, foot + k as i32 * 9, l, BRIGHT);
            }
        } else {
            c.text(inner.x, foot, "NOT ANSWERED YET. KEEP LISTENING.", DIM);
        }
    }
    let x = kit::hint(c, inner.x, inner.bottom() - 7, "UP/DN", "READ");
    kit::hint(c, x + 4, inner.bottom() - 7, "N", "CLOSE");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions_are_well_formed_and_every_flag_can_happen() {
        let s = Story::builtin();
        assert!(s.questions.len() >= 6);
        for q in &s.questions {
            assert!(q.ask.chars().count() <= 40, "{}", q.ask);
            assert!(kit::wrap(&q.answer, 46).len() <= 2, "{}", q.answer);
            for f in q.open_any.iter().chain(&q.close_any) {
                let ok = if let Some(t) = f.strip_prefix("read_") {
                    s.threads.contains_key(t)
                } else {
                    s.targets.values().any(|t| t.flag.as_deref() == Some(f))
                        || s.threads
                            .values()
                            .flat_map(|t| &t.replies)
                            .any(|r| r.flag.as_deref() == Some(f))
                };
                assert!(
                    ok,
                    "question '{}' waits on flag '{f}' that nothing sets",
                    q.ask
                );
            }
        }
    }

    #[test]
    fn states_follow_flags() {
        let s = Story::builtin();
        let mut f = BTreeSet::new();
        assert_eq!(counts(&s, &f), (0, 0));
        f.insert(s.questions[0].open_any[0].clone());
        assert_eq!(counts(&s, &f).0, 1);
        f.insert(s.questions[0].close_any[0].clone());
        assert_eq!(counts(&s, &f), (0, 1));
    }
}
