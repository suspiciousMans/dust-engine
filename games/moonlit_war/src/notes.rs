//! Found objects: small things the Walker can look closer at. Each is a
//! line or two of someone's life, left where it was dropped. They are the
//! lived-in half of the world; the journal collects what you have read.

pub struct Note {
    pub region: usize,
    /// Where to stand (x, z).
    pub at: (f32, f32),
    pub title: &'static str,
    pub text: &'static str,
}

pub const NOTES_PER_REGION: usize = 8;

pub const NOTES: &[Note] = &[
    // The Riverblade
    Note { region: 0, at: (-20.0, -28.0), title: "Candles at the pommel", text: "Forty candles, set in rows at the sword's foot. Someone lit one for every night the blade stayed still. The wax is still warm." },
    Note { region: 0, at: (-3.0, -6.0), title: "Washing", text: "Three small shirts on a line, still damp. Nobody has camped here for a hundred years." },
    Note { region: 0, at: (2.9, 3.1), title: "A cold pot", text: "Stew, skinned over with frost. A wooden spoon stands upright in it, as if the cook had only stepped away." },
    Note { region: 0, at: (-24.0, 12.0), title: "The cart's ledger", text: "'Day 212. Still no word from the King. Sold the last of the salt.' The ink is the colour of old blood." },
    Note { region: 0, at: (-26.0, -30.0), title: "Scratched names", text: "Mara. Tobin. Hesk. Iris. Names cut into the stone with a belt buckle. The last has been rubbed out with a thumb." },
    // Spearhold
    Note { region: 1, at: (6.0, -127.0), title: "Twelve beds", text: "Twelve bedrolls, all made, each pillow dented once and never again." },
    Note { region: 1, at: (44.0, -142.0), title: "Dice", text: "A game of dice, abandoned mid-throw. Three sixes. Someone was about to be very lucky." },
    Note { region: 1, at: (57.0, -116.0), title: "Four hundred and nine", text: "Four hundred and nine strokes in chalk. Then the tally stops, and in a steady hand: HE WILL COME BACK FOR US." },
    Note { region: 1, at: (18.0, -28.0), title: "Undelivered grain", text: "Sacks of grain for the garrison, never delivered. Under them, a child's boot." },
    // The Bolt Market
    Note { region: 2, at: (-7.0, -66.0), title: "Dinner for eleven", text: "Eleven places laid. Seven chairs pulled out for the ones who came. Four pushed in, neatly, for the ones who were never going to." },
    Note { region: 2, at: (2.9, -50.4), title: "Two dolls", text: "Two dolls by the well. One has a name stitched on its back in red thread: OSSAN." },
    Note { region: 2, at: (12.0, -34.0), title: "A trader's coin", text: "A coin stamped with a crown of eight points. The crown on the giant's head has nine." },
    Note { region: 2, at: (-16.0, -12.0), title: "Prices", text: "Chalked prices: bread, a lantern, a lie. The lie is the dearest." },
    // The Shield Lake
    Note { region: 3, at: (-9.0, -27.0), title: "Back by dark", text: "A rowboat with its oars shipped. A note under the seat: 'Gone to see the moon in the water. Back by dark.' It was never dark enough." },
    Note { region: 3, at: (0.4, -158.0), title: "The pier-end chair", text: "A chair facing open water, a cup still full beside it. Whoever sat here watched something until there was nothing left to watch." },
    Note { region: 3, at: (-5.5, -22.0), title: "Nets", text: "Nets hung to dry. Every knot is a promise someone meant to untie." },
    // The Crown Field
    Note { region: 4, at: (4.4, -84.0), title: "A candle for the Giant", text: "Hundreds of candles, left before his open hand. None of them were lit by anyone you can see." },
    Note { region: 4, at: (-8.9, -78.2), title: "A doll's message", text: "A doll worn smooth by thumbs. On its back, in thread: HE KEPT THE DARK AWAY. NOW KEEP HIM." },
    Note { region: 4, at: (0.0, -62.0), title: "The ninth tine", text: "The Crown has nine tines. Eight were forged with it. The ninth was added later. Nobody wrote down by whom." },
];

pub fn id(index: usize) -> usize {
    let n = &NOTES[index];
    let nth = NOTES[..index].iter().filter(|m| m.region == n.region).count();
    n.region * NOTES_PER_REGION + nth
}

/// Index of the note within reach of (x, z) in `region`, if any.
pub fn near(region: usize, x: f32, z: f32) -> Option<usize> {
    NOTES
        .iter()
        .enumerate()
        .filter(|(_, n)| n.region == region)
        .map(|(i, n)| (i, ((n.at.0 - x).powi(2) + (n.at.1 - z).powi(2)).sqrt()))
        .filter(|&(_, d)| d < 3.6)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_fit() {
        let mut ids: Vec<usize> = (0..NOTES.len()).map(id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), NOTES.len());
        assert!(ids.iter().all(|&i| i < 64));
        for r in 0..5 {
            assert!(NOTES.iter().filter(|n| n.region == r).count() <= NOTES_PER_REGION);
        }
    }
}

/// Quiet things that happen when the Walker stands still, three per region.
/// The world answers a pause: a line from no one, and a far sound.
pub const STILLNESS: [[&str; 3]; 5] = [
    [
        "The wind stops. For a moment you can hear the sword breathing.",
        "Somewhere downriver, someone is humming. You are sure of it, then you are not.",
        "Your shadow is a little slower than you are.",
    ],
    [
        "The mountain ticks, like a clock cooling.",
        "A banner moves. There is no wind.",
        "Your companions have stopped talking. All four are looking at the keep.",
    ],
    [
        "A shutter closes somewhere behind you.",
        "The lanterns lean toward you, all at once.",
        "Something in the market is still being sold.",
    ],
    [
        "The lake holds its breath. The second moon holds it with the lake.",
        "A ripple, far out. Then another, evenly spaced, like footsteps.",
        "You hear oars. There is no boat.",
    ],
    [
        "Every candle in the field bends toward the Giant.",
        "The ninth tine catches the light and keeps it.",
        "He is not sleeping. You know that now.",
    ],
];
