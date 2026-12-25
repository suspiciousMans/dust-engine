//! The morning journal: a page written from the night just ended, kept in the
//! save, and leafed through later from the memories screen.

use crate::run::Run;
use serde::{Deserialize, Serialize};

/// Pages kept in the save (the oldest fall away).
pub const KEEP: usize = 60;

/// What happened during a run, as it happens, for the page to be written from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NightLog {
    /// Titles of the notes read.
    pub notes: Vec<String>,
    /// Errands finished.
    pub errands: Vec<String>,
    /// Who was spoken to.
    pub people: Vec<String>,
    /// The turns the dreams took.
    pub turns: Vec<String>,
    pub hands: u32,
    pub landmarks: u32,
    /// Lucidity ran out and the dream let go.
    pub early: bool,
    /// For the dream chart (chart.rs): calm against frightened moments, seconds moving against standing.
    #[serde(default)]
    pub up: f32,
    #[serde(default)]
    pub down: f32,
    #[serde(default)]
    pub moved: f32,
    #[serde(default)]
    pub still: f32,
    /// The Gray Man reached you: the rest of the night is not remembered.
    #[serde(default)]
    pub gray: bool,
}

impl NightLog {
    pub fn met(&mut self, who: &str) {
        let who = who.to_lowercase();
        if !self.people.contains(&who) {
            self.people.push(who);
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Page {
    pub date: String,
    /// Which night this was, counting from the first page.
    pub night: u32,
    pub lines: Vec<String>,
    /// The last line, in the voice of whoever keeps the dreams.
    pub closing: String,
    pub early: bool,
    /// Where the night landed on the dream chart (see chart.rs).
    #[serde(default)]
    pub chart: Option<[f32; 2]>,
}

const CLOSE_EARLY: [&str; 3] = [
    "you did not fail. you were only tired. i kept your place.",
    "that was a lot for one night. leave the rest with me.",
    "i let go of you gently. i would not let go any other way.",
];
const CLOSE_NOTES: [&str; 3] = [
    "you read your own handwriting and did not flinch. i noticed.",
    "i left those where you would trip over them. you're welcome.",
    "every page you pick up is a room i can open for you.",
];
const CLOSE_PLAIN: [&str; 4] = [
    "i was there the whole time. i am the one who holds the door.",
    "sleep is not time off. it is where i get to talk.",
    "come back tonight. i will have moved the furniture.",
    "you asked who was dreaming. keep asking.",
];

fn pick<'a>(pool: &[&'a str], seed: u64) -> &'a str {
    pool[(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as usize % pool.len()]
}

fn list(names: &[String], max: usize) -> String {
    let shown: Vec<&str> = names.iter().take(max).map(|s| s.as_str()).collect();
    let mut out = match shown.len() {
        0 => String::new(),
        1 => shown[0].to_string(),
        2 => format!("{} and {}", shown[0], shown[1]),
        n => format!("{}, then {}", shown[..n - 1].join(", "), shown[n - 1]),
    };
    if names.len() > max {
        out.push_str(&format!(" (and {} more)", names.len() - max));
    }
    out
}

fn ordinal(n: u32) -> String {
    let suffix = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

fn lower_first(s: &str) -> String {
    s.to_lowercase()
}

/// Write the page for the night this run was.
pub fn compose(run: &Run, date: &str, night: u32) -> Page {
    let log = &run.log;
    let mut lines = vec![];
    let names: Vec<String> = run.history.iter().map(|r| r.name.to_lowercase()).collect();
    match names.len() {
        0 => lines.push("I do not remember where I was.".to_string()),
        1 => lines.push(format!("I dreamed only of {}.", names[0])),
        _ => lines.push(format!("I dreamed of {}.", list(&names, 4))),
    }
    if run.depth >= 5 {
        lines.push(format!("I went down as far as the {} dream.", ordinal(run.depth)));
    }
    if let Some(r) = run.history.iter().find(|r| r.nightmare) {
        lines.push(format!("Something hunted me in {}. I kept my breath.", r.name.to_lowercase()));
    }
    for t in log.notes.iter().take(3) {
        lines.push(format!("I found a note: \"{}\".", t));
    }
    if log.notes.len() > 3 {
        lines.push(format!("There were {} more notes I will not copy out.", log.notes.len() - 3));
    }
    for t in log.errands.iter().take(2) {
        lines.push(format!("I did a favour: {}.", lower_first(t)));
    }
    if !log.people.is_empty() {
        lines.push(format!("I spoke to {}.", list(&log.people, 3)));
    }
    if let Some(t) = log.turns.first() {
        lines.push(format!("Then the dream turned: {}.", lower_first(t)));
    } else if let Some(tw) = run.history.iter().flat_map(|r| r.twists.iter()).next() {
        lines.push(format!("Everything went {} for a while.", tw.name().to_lowercase()));
    }
    match log.hands {
        0 => {}
        1 => lines.push("I looked at my hands once. They were mine.".to_string()),
        n => lines.push(format!("I looked at my hands {n} times. They were mine every time.")),
    }
    lines.push(if log.early {
        "I lost my grip on it, and slid out early.".to_string()
    } else if run.shards >= run.need {
        "I had what I needed, so I woke on my own.".to_string()
    } else {
        "I woke on my own.".to_string()
    });
    if log.gray {
        // He took the rest: keep only the first line, then the blank.
        lines.truncate(1);
        lines.push("A gray man walked toward me. I let him come too close.".to_string());
        lines.push("I can't remember the rest.".to_string());
    }
    let seed = run.seed ^ (night as u64).wrapping_mul(0xA24B_AED4_963E_E407);
    let closing = if log.early {
        pick(&CLOSE_EARLY, seed)
    } else if !log.notes.is_empty() {
        pick(&CLOSE_NOTES, seed)
    } else {
        pick(&CLOSE_PLAIN, seed)
    };
    let chart = (log.moved + log.still > 1.0).then(|| crate::chart::point(log));
    Page { date: date.to_string(), night, lines, closing: closing.to_string(), early: log.early, chart }
}

/// Seconds to type one line out.
pub const CPS: f32 = 64.0;
/// A pause before each line.
pub const GAP: f32 = 0.28;

fn count(s: &str) -> usize {
    s.chars().count()
}

/// How many characters of each line (and then the closing line) are written
/// `t` seconds after the page starts assembling.
pub fn written(page: &Page, t: f32) -> Vec<usize> {
    let mut at = 0.0f32;
    let mut out = vec![];
    for line in page.lines.iter().chain(std::iter::once(&page.closing)) {
        let start = at + GAP;
        let n = count(line);
        let done = start + n as f32 / CPS;
        out.push(if t <= start { 0 } else { (((t - start) * CPS) as usize).min(n) });
        at = done;
    }
    out
}

/// When the last character lands.
pub fn total_secs(page: &Page) -> f32 {
    page.lines.iter().chain(std::iter::once(&page.closing)).map(|l| GAP + count(l) as f32 / CPS).sum::<f32>() + 0.4
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dream::{Theme, Twist};
    use crate::run::DreamRecord;

    fn run_with(names: &[&str]) -> Run {
        let mut r = Run::new(5, false, 0, false, vec![]);
        for (i, n) in names.iter().enumerate() {
            r.history.push(DreamRecord { theme: Some(Theme::Garden), name: n.to_string(), depth: i as u32 + 1, twists: vec![], shard: true, nightmare: false, pct: 0 });
        }
        r.depth = names.len() as u32;
        r
    }

    #[test]
    fn a_page_mentions_what_happened() {
        let mut r = run_with(&["The Long Lobby", "Garden of Doors", "Wet Library"]);
        r.log.notes.push("Seed packet".into());
        r.log.errands.push("A KEY FOR THE KEEPER".into());
        r.log.met("THE CARTOGRAPHER");
        r.log.turns.push("THE ELEVATOR CHIMES".into());
        r.log.hands = 2;
        let p = compose(&r, "2026-12-11", 3);
        let all = p.lines.join("\n");
        assert!(all.contains("the long lobby") && all.contains("wet library"));
        assert!(all.contains("Seed packet"));
        assert!(all.contains("a key for the keeper"));
        assert!(all.contains("the cartographer"));
        assert!(all.contains("the elevator chimes"));
        assert!(all.contains("2 times"));
        assert!(!p.closing.is_empty());
        assert_eq!(p.night, 3);
    }

    #[test]
    fn an_early_wake_is_gentle_and_says_so() {
        let mut r = run_with(&["Somewhere"]);
        r.log.early = true;
        let p = compose(&r, "d", 1);
        assert!(p.early);
        assert!(p.lines.last().unwrap().contains("slid out early"));
        assert!(CLOSE_EARLY.contains(&p.closing.as_str()));
        let all = format!("{} {}", p.lines.join(" "), p.closing).to_lowercase();
        for bad in ["died", "death", "dead", "game over", "failed"] {
            assert!(!all.contains(bad), "{bad}");
        }
    }

    #[test]
    fn twists_are_told_when_there_was_no_turn() {
        let mut r = run_with(&["A", "B"]);
        r.history[1].twists.push(Twist::LowGravity);
        let p = compose(&r, "d", 1);
        assert!(p.lines.join(" ").contains("weightless"));
    }

    #[test]
    fn long_runs_do_not_overflow_the_page() {
        let names: Vec<String> = (0..20).map(|i| format!("Dream {i}")).collect();
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let mut r = run_with(&refs);
        for i in 0..9 {
            r.log.notes.push(format!("note {i}"));
        }
        let p = compose(&r, "d", 1);
        assert!(p.lines.len() <= 10, "{} lines", p.lines.len());
        assert!(p.lines.join(" ").contains("and 16 more"));
    }

    #[test]
    fn the_closing_line_is_stable_per_night_and_varies_between_nights() {
        let r = run_with(&["A"]);
        assert_eq!(compose(&r, "d", 1), compose(&r, "d", 1));
        let set: std::collections::HashSet<String> = (0..12).map(|n| compose(&r, "d", n).closing).collect();
        assert!(set.len() > 1);
    }

    #[test]
    fn the_page_writes_itself_line_by_line() {
        let p = Page { date: "d".into(), night: 1, lines: vec!["abcdef".into(), "ghij".into()], closing: "xy".into(), early: false, chart: None };
        assert_eq!(written(&p, 0.0), vec![0, 0, 0]);
        let mid = written(&p, GAP + 3.0 / CPS);
        assert_eq!(mid[0], 3);
        assert_eq!(mid[1], 0);
        let end = written(&p, total_secs(&p));
        assert_eq!(end, vec![6, 4, 2]);
        // Lines come strictly one after another.
        let t = GAP + 6.0 / CPS + GAP + 1.0 / CPS;
        let w = written(&p, t);
        assert_eq!(w[0], 6);
        assert!(w[1] >= 1 && w[2] == 0);
    }

    #[test]
    fn ordinals_read_properly() {
        assert_eq!(ordinal(11), "11th");
        assert_eq!(ordinal(22), "22nd");
        assert_eq!(ordinal(3), "3rd");
        let r = run_with(&["a", "b", "c", "d", "e"]);
        assert!(compose(&r, "d", 1).lines.iter().any(|l| l.contains("5th")));
    }
}
