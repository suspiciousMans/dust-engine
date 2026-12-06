//! What happens on each night, and when. Times are game minutes after 22:00
//! (0 = 22:00, 120 = midnight, 300 = 03:00, 480 = dawn).

use super::Who;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// A blocking conversation (`event:<id>` scene).
    Scene(&'static str),
    /// A radio broadcast shown as captions (`radio:<id>` scene), does not stop play.
    Radio(&'static str),
    /// The wall phone rings (`phone:<id>` scene when answered).
    Phone(&'static str),
    Flicker(f32),
    /// Lights go out until the fuse box is reset.
    Blackout,
    /// 0..1 storm strength from now on.
    Storm(f32),
    Thunder,
    /// The pump begins to build pressure at this rate (per second).
    Pump(f32),
    /// A line from Benny as a caption.
    Benny(&'static str),
}

#[derive(Clone, Debug)]
pub struct Timed {
    pub at: f32,
    pub kind: Kind,
    pub fired: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Arrival {
    pub at: f32,
    pub who: Who,
    pub fired: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub arrivals: Vec<Arrival>,
    pub events: Vec<Timed>,
}

pub const STRANGERS: [usize; 7] = [5, 8, 11, 11, 13, 15, 12];
/// How many of the quiet ones come each night.
pub const MINERS: [usize; 7] = [0, 0, 1, 3, 6, 9, 11];

fn lcg(s: &mut u32) -> f32 {
    *s = s.wrapping_mul(1664525).wrapping_add(1013904223);
    ((*s >> 8) & 0xFFFF) as f32 / 65536.0
}

/// Regulars: (index, arrive at) per night.
fn regulars(night: usize) -> Vec<(usize, f32)> {
    use crate::cast::*;
    match night {
        0 => vec![(GUS, 12.0), (MARGO, 70.0), (TOBE, 150.0)],
        1 => vec![(GUS, 8.0), (TOBE, 30.0), (MAVIS, 55.0), (MARGO, 95.0), (BRANDT, 150.0)],
        2 => vec![(GUS, 6.0), (MAVIS, 30.0), (TOBE, 60.0), (MARGO, 120.0), (BRANDT, 170.0), (PELL, 210.0)],
        3 => vec![(MAVIS, 20.0), (GUS, 45.0), (TOBE, 80.0), (BRANDT, 130.0), (MARGO, 180.0), (PELL, 240.0)],
        4 => vec![(GUS, 10.0), (MAVIS, 35.0), (MARGO, 70.0), (BRANDT, 110.0), (TOBE, 160.0), (PELL, 230.0)],
        5 => vec![(MAVIS, 15.0), (GUS, 40.0), (TOBE, 75.0), (MARGO, 120.0), (BRANDT, 175.0), (PELL, 250.0)],
        _ => vec![(MAVIS, 10.0), (GUS, 30.0), (TOBE, 55.0), (MARGO, 85.0), (BRANDT, 120.0), (PELL, 170.0)],
    }
}

impl Plan {
    pub fn for_night(night: usize) -> Plan {
        let mut seed = 0x9E37_79B9u32.wrapping_mul(night as u32 + 1) ^ 0xA5A5_1234;
        let mut arrivals: Vec<Arrival> = regulars(night).into_iter().map(|(r, at)| Arrival { at, who: Who::Regular(r), fired: false }).collect();
        // Strangers drift in through the night; the middle of the night is busier.
        let n = STRANGERS[night.min(6)];
        for k in 0..n {
            let base = 20.0 + (k as f32 + 0.5) / n as f32 * 380.0;
            let at = (base + (lcg(&mut seed) - 0.5) * 24.0).clamp(15.0, 420.0);
            arrivals.push(Arrival { at, who: Who::Stranger((lcg(&mut seed) * 40.0) as usize), fired: false });
        }
        // The quiet ones come after two o'clock, one by one.
        let m = MINERS[night.min(6)];
        for k in 0..m {
            let at = 215.0 + k as f32 * (180.0 / m.max(1) as f32);
            arrivals.push(Arrival { at, who: Who::Miner(k), fired: false });
        }
        arrivals.sort_by(|a, b| a.at.total_cmp(&b.at));
        let ev = |at: f32, kind: Kind| Timed { at, kind, fired: false };
        let mut events = match night {
            0 => vec![ev(0.5, Kind::Scene("open")), ev(300.0, Kind::Radio("dot_names"))],
            1 => vec![ev(4.0, Kind::Scene("ledger_hint")), ev(180.0, Kind::Phone("cal_first")), ev(300.0, Kind::Radio("dot_names"))],
            2 => vec![
                ev(2.0, Kind::Scene("night3_open")),
                ev(95.0, Kind::Flicker(2.5)),
                ev(150.0, Kind::Pump(0.5)),
                ev(262.0, Kind::Scene("benny_reveal")),
                ev(300.0, Kind::Radio("dot_names")),
            ],
            3 => vec![
                ev(2.0, Kind::Storm(0.8)),
                ev(5.0, Kind::Scene("storm_open")),
                ev(60.0, Kind::Thunder),
                ev(120.0, Kind::Pump(0.9)),
                ev(190.0, Kind::Blackout),
                ev(232.0, Kind::Scene("quiet_ones")),
                ev(260.0, Kind::Phone("cal_storm")),
                ev(300.0, Kind::Radio("dot_names")),
                ev(380.0, Kind::Thunder),
            ],
            4 => vec![
                ev(2.0, Kind::Storm(0.5)),
                ev(4.0, Kind::Scene("office_open")),
                ev(100.0, Kind::Pump(1.2)),
                ev(150.0, Kind::Blackout),
                ev(250.0, Kind::Scene("pell_offer")),
                ev(300.0, Kind::Radio("dot_names_full")),
                ev(340.0, Kind::Blackout),
            ],
            5 => vec![
                ev(2.0, Kind::Scene("rising_open")),
                ev(80.0, Kind::Pump(1.8)),
                ev(140.0, Kind::Blackout),
                ev(230.0, Kind::Phone("cal_ready")),
                ev(300.0, Kind::Radio("twelfth")),
                ev(360.0, Kind::Scene("benny_serves")),
            ],
            _ => vec![
                ev(1.0, Kind::Scene("last_night")),
                ev(90.0, Kind::Pump(2.2)),
                ev(200.0, Kind::Blackout),
                ev(300.0, Kind::Radio("twelfth")),
                ev(400.0, Kind::Scene("final_hour")),
            ],
        };
        events.sort_by(|a, b| a.at.total_cmp(&b.at));
        Plan { arrivals, events }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_are_sorted_and_in_range() {
        for n in 0..7 {
            let p = Plan::for_night(n);
            assert!(p.arrivals.windows(2).all(|w| w[0].at <= w[1].at));
            assert!(p.events.windows(2).all(|w| w[0].at <= w[1].at));
            assert!(p.arrivals.iter().all(|a| a.at >= 0.0 && a.at < 480.0));
            assert!(p.events.iter().all(|e| e.at >= 0.0 && e.at < 480.0));
            let regs = p.arrivals.iter().filter(|a| matches!(a.who, Who::Regular(_))).count();
            assert!(regs >= 3);
        }
    }

    #[test]
    fn the_quiet_ones_grow_to_eleven() {
        assert_eq!(MINERS[6], 11);
        assert_eq!(Plan::for_night(6).arrivals.iter().filter(|a| matches!(a.who, Who::Miner(_))).count(), 11);
    }
}
