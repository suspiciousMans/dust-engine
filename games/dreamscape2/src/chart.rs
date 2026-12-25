//! The dream chart, after LSD Dream Emulator: every night is plotted on two axes,
//! UPPER / DOWNER (how the night felt) and STATIC / DYNAMIC (how much you moved).
//! The last few nights lean the dreams you are offered toward a matching mood.

use crate::dream::{Style, Theme, ALL_THEMES};
use crate::journal::{NightLog, Page};
use crate::rng::Rng;

/// What a night adds to each side of the chart, as it happens.
#[derive(Clone, Copy, Debug)]
pub enum Mark {
    /// A calm, kind or curious moment.
    Up(f32),
    /// A frightened or violent one.
    Down(f32),
    /// Seconds spent moving, or standing still.
    Moving(f32),
    Still(f32),
}

impl NightLog {
    pub fn mark(&mut self, m: Mark) {
        match m {
            Mark::Up(v) => self.up += v,
            Mark::Down(v) => self.down += v,
            Mark::Moving(v) => self.moved += v,
            Mark::Still(v) => self.still += v,
        }
    }
}

/// Where a night lands: x is STATIC (-1) to DYNAMIC (+1), y is DOWNER (-1) to UPPER (+1).
pub fn point(log: &NightLog) -> [f32; 2] {
    let m = log.moved + log.still;
    let x = if m > 1.0 { (log.moved - log.still) / m } else { 0.0 };
    let y = (log.up - log.down) / (log.up + log.down + 3.0);
    [x.clamp(-1.0, 1.0), y.clamp(-1.0, 1.0)]
}

/// How many of the latest nights steer the next dreams.
const RECENT: usize = 5;

/// The average of the latest charted nights, if there are any.
pub fn recent(pages: &[Page]) -> Option<[f32; 2]> {
    let pts: Vec<[f32; 2]> = pages.iter().rev().filter_map(|p| p.chart).take(RECENT).collect();
    if pts.is_empty() {
        return None;
    }
    let n = pts.len() as f32;
    Some([pts.iter().map(|p| p[0]).sum::<f32>() / n, pts.iter().map(|p| p[1]).sum::<f32>() / n])
}

/// The mood your nights lean toward, once they lean clearly one way.
/// Upper and moving is playful, upper and still is vast, downer and still is uncanny,
/// downer and moving is trippy. Near the middle is warm and a little haunted (spirit).
pub fn lean(at: [f32; 2]) -> Style {
    let [x, y] = at;
    if x.abs() < 0.15 && y.abs() < 0.15 {
        return Style::Spirit;
    }
    match (y >= 0.0, x >= 0.0) {
        (true, true) => Style::Playful,
        (true, false) => Style::Vast,
        (false, false) => Style::Uncanny,
        (false, true) => Style::Trippy,
    }
}

pub fn lean_name(s: Style) -> &'static str {
    match s {
        Style::Playful => "playful",
        Style::Vast => "vast and calm",
        Style::Uncanny => "uncanny",
        Style::Trippy => "restless and strange",
        Style::Spirit => "warm and a little haunted",
    }
}

/// Lean a dream's exits toward your chart: half the time one exit is swapped for a dream
/// of the leaning mood that is not offered yet. Seeded, so the same dream stays the same.
pub fn steer(exits: &mut [crate::dream::Exit], cur: Theme, style: Style, seed: u64) {
    let mut r = Rng::new(seed ^ 0xC4A7);
    if exits.is_empty() || !r.chance(0.5) || exits.iter().any(|e| e.theme.style() == style) {
        return;
    }
    let pool: Vec<Theme> = ALL_THEMES.iter().copied().filter(|t| !t.is_special() && *t != cur && t.style() == style && !exits.iter().any(|e| e.theme == *t)).collect();
    if pool.is_empty() {
        return;
    }
    let i = r.below(exits.len());
    exits[i].theme = *r.pick(&pool);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_calm_wandering_night_is_upper_and_dynamic() {
        let mut l = NightLog::default();
        l.mark(Mark::Up(6.0));
        l.mark(Mark::Moving(90.0));
        l.mark(Mark::Still(10.0));
        let [x, y] = point(&l);
        assert!(x > 0.5 && y > 0.4, "{x} {y}");
        assert_eq!(lean([x, y]), Style::Playful);
    }

    #[test]
    fn a_frightened_still_night_is_downer_and_static() {
        let mut l = NightLog::default();
        l.mark(Mark::Down(8.0));
        l.mark(Mark::Still(60.0));
        l.mark(Mark::Moving(5.0));
        let p = point(&l);
        assert!(p[0] < -0.5 && p[1] < -0.4);
        assert_eq!(lean(p), Style::Uncanny);
        assert_eq!(lean([0.05, -0.1]), Style::Spirit);
    }

    #[test]
    fn steering_is_seeded_and_adds_the_leaning_mood() {
        let mut swapped = 0;
        for seed in 0..40u64 {
            let mk = || vec![crate::dream::Exit { pos: (0, 0), theme: Theme::Lobby, door: Default::default() }, crate::dream::Exit { pos: (1, 1), theme: Theme::LiminalOffice, door: Default::default() }];
            let (mut a, mut b) = (mk(), mk());
            steer(&mut a, Theme::MirrorHall, Style::Playful, seed);
            steer(&mut b, Theme::MirrorHall, Style::Playful, seed);
            assert_eq!(a.iter().map(|e| e.theme).collect::<Vec<_>>(), b.iter().map(|e| e.theme).collect::<Vec<_>>());
            if a.iter().any(|e| e.theme.style() == Style::Playful) {
                swapped += 1;
            }
        }
        assert!((8..=32).contains(&swapped), "about half: {swapped}");
    }

    #[test]
    fn recent_averages_only_charted_nights() {
        let mut pages = vec![Page::default(); 3];
        pages[0].chart = Some([1.0, 1.0]);
        pages[2].chart = Some([-1.0, 0.0]);
        assert_eq!(recent(&pages), Some([0.0, 0.5]));
        assert_eq!(recent(&[Page::default()]), None);
    }
}
