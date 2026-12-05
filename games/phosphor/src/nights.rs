//! What happens when, each night. The words come from `story.ron`; this file
//! decides the timing and which game systems get involved.

use glam::Vec2;

/// Number of nights in the demo.
pub const NIGHTS: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Print the story line stored under this key.
    Say(&'static str),
    /// Signal trouble: the screen tears for this many seconds.
    Glitch(f32),
    /// An unidentified contact appears near the last rock the beacon lit.
    Ghost { life: f32 },
    /// The beacon's beat is skipped once.
    SkipBeat,
    /// A scripted arrival the player must bring home (callsign, skill, nerve).
    Arrival { callsign: &'static str, skill: f32, nerve: f32 },
    /// Heartbeat thump (audio only).
    Heartbeat,
}

#[derive(Clone, Debug)]
pub struct NightPlan {
    /// Real seconds the night lasts (22:00 to 06:00).
    pub secs: f32,
    pub spawn_gap: (f32, f32),
    /// Fraction of the night after which no more ordinary ships arrive.
    pub spawn_until: f32,
    pub max_ships: usize,
    /// (fraction of the night, event), sorted by time.
    pub events: Vec<(f32, Event)>,
    /// 0..1 background dread for this night; the director adds to it.
    pub base_tension: f32,
}

pub fn plan(night: usize) -> NightPlan {
    let mut p = match night.min(NIGHTS - 1) {
        0 => NightPlan {
            secs: 210.0,
            spawn_gap: (26.0, 34.0),
            spawn_until: 0.78,
            max_ships: 2,
            base_tension: 0.05,
            events: vec![
                (0.52, Event::Say("n1_cold")),
                (0.88, Event::Say("n1_dead")),
                (0.94, Event::Glitch(0.7)),
            ],
        },
        1 => NightPlan {
            secs: 240.0,
            spawn_gap: (21.0, 29.0),
            spawn_until: 0.74,
            max_ships: 3,
            base_tension: 0.2,
            events: vec![
                (0.55, Event::SkipBeat),
                (0.80, Event::Say("n2_dead")),
                (0.82, Event::Ghost { life: 9.0 }),
                (0.86, Event::Heartbeat),
                (0.90, Event::Say("n2_voice")),
                (0.91, Event::Glitch(1.2)),
            ],
        },
        _ => NightPlan {
            secs: 270.0,
            spawn_gap: (17.0, 25.0),
            spawn_until: 0.66,
            max_ships: 3,
            base_tension: 0.4,
            events: vec![
                (0.30, Event::Say("n3_open")),
                (0.34, Event::Ghost { life: 7.0 }),
                (0.70, Event::SkipBeat),
                (0.74, Event::Say("n3_call")),
                (0.75, Event::Arrival { callsign: "WREN-4", skill: 0.5, nerve: 0.9 }),
                (0.78, Event::Heartbeat),
                (0.84, Event::Glitch(1.0)),
            ],
        },
    };
    p.events.sort_by(|a, b| a.0.total_cmp(&b.0));
    p
}

/// Where a ghost appears: just behind the freshest rock, else somewhere in the belt.
pub fn ghost_spot(freshest: Option<Vec2>) -> Vec2 {
    freshest.map(|p| p + Vec2::new(-9.0, 3.0)).unwrap_or(Vec2::new(110.0, 60.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_night_has_sorted_in_range_events() {
        for n in 0..NIGHTS {
            let p = plan(n);
            assert!(p.secs >= 120.0);
            assert!(p.events.windows(2).all(|w| w[0].0 <= w[1].0), "night {n} unsorted");
            assert!(p.events.iter().all(|(t, _)| (0.0..1.0).contains(t)));
            assert!(p.spawn_gap.0 <= p.spawn_gap.1);
        }
    }

    #[test]
    fn tension_and_traffic_rise_across_nights() {
        assert!(plan(0).base_tension < plan(1).base_tension && plan(1).base_tension < plan(2).base_tension);
        assert!(plan(0).spawn_gap.0 > plan(2).spawn_gap.0);
    }

    #[test]
    fn story_lines_used_by_the_plans_exist_in_the_story() {
        let story = crate::story::Story::builtin();
        for n in 0..NIGHTS {
            for (_, e) in plan(n).events {
                if let Event::Say(k) = e {
                    assert!(!story.line(k).is_empty(), "story.ron is missing line '{k}'");
                }
            }
        }
    }
}
