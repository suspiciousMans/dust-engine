//! Dreams that age, after LSD Dream Emulator's days: the more often you come back to a kind of
//! dream, the more it wears. Colours fade toward old paper, dust hangs in the air, and a little
//! shrine near where you wake keeps one candle for every visit.

/// How worn a dream is after this many visits (counting this one): 0 fresh .. 3 old.
pub fn stage(visits: u32) -> u8 {
    match visits {
        0..=2 => 0,
        3..=5 => 1,
        6..=9 => 2,
        _ => 3,
    }
}

/// How much the colours fade toward sepia.
pub fn fade(stage: u8) -> f32 {
    [0.0, 0.1, 0.18, 0.26][stage.min(3) as usize]
}

/// Candles on the shrine (it appears from the third visit).
pub fn candles(visits: u32) -> u32 {
    if visits < 3 { 0 } else { visits.min(12) }
}

/// What the dream says when it has aged a stage, the first time you see it so.
pub fn line(stage: u8) -> Option<&'static str> {
    match stage {
        1 => Some("the colours have started to fade. this place remembers you."),
        2 => Some("dust hangs in the air here now. you have worn a path."),
        3 => Some("it is an old dream now. someone keeps candles for you."),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dreams_wear_slowly_and_stop_at_old() {
        assert_eq!((stage(1), stage(3), stage(6), stage(40)), (0, 1, 2, 3));
        assert!(fade(0) == 0.0 && fade(3) > fade(2) && fade(9) == fade(3));
        assert_eq!((candles(2), candles(3), candles(50)), (0, 3, 12));
        assert!(line(0).is_none() && line(3).is_some());
    }
}
