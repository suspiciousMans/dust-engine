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

/// Floor centre of each region's sealed vault (see `World::build_vault`). Its two notes sit inside.
pub const VAULTS: [(f32, f32); 5] = [(-60.0, -80.0), (60.0, -140.0), (-50.0, -130.0), (-80.0, 20.0), (-40.0, -120.0)];

pub const NOTES: &[Note] = &[
    // The Riverblade
    Note { region: 0, at: (-20.0, -28.0), title: "Candles at the pommel", text: "Forty candles, set in rows at the sword's foot. Someone lit one for every night the blade stayed still. The wax is still warm." },
    Note { region: 0, at: (-3.0, -6.0), title: "Washing", text: "Three small shirts on a line, still damp. Nobody has camped here for a hundred years." },
    Note { region: 0, at: (2.9, 3.1), title: "A cold pot", text: "Stew, skinned over with frost. A wooden spoon stands upright in it, as if the cook had only stepped away." },
    Note { region: 0, at: (-24.0, 12.0), title: "The cart's ledger", text: "'Day 212. Still no word from the King. Sold the last of the salt.' The ink is the colour of old blood." },
    Note { region: 0, at: (-26.0, -30.0), title: "Scratched names", text: "Mara. Tobin. Hesk. Iris. Names cut into the stone with a belt buckle. The last has been rubbed out with a thumb." },
    Note { region: 0, at: (-62.2, -82.0), title: "The founders' ledger", text: "Two keys, two hands, one door. They built it so no single person could lock the giant's grief away alone. The Wizard kept the first key. The King kept the second." },
    Note { region: 0, at: (-57.8, -82.0), title: "Aldric's letter, unsent", text: "If you are reading this, the door opened for two. Good. I could not ask for help while I lived. Ask now." },
    // Spearhold
    Note { region: 1, at: (6.0, -127.0), title: "Twelve beds", text: "Twelve bedrolls, all made, each pillow dented once and never again." },
    Note { region: 1, at: (44.0, -142.0), title: "Dice", text: "A game of dice, abandoned mid-throw. Three sixes. Someone was about to be very lucky." },
    Note { region: 1, at: (57.0, -116.0), title: "Four hundred and nine", text: "Four hundred and nine strokes in chalk. Then the tally stops, and in a steady hand: HE WILL COME BACK FOR US." },
    Note { region: 1, at: (18.0, -28.0), title: "Undelivered grain", text: "Sacks of grain for the garrison, never delivered. Under them, a child's boot." },
    Note { region: 1, at: (57.8, -142.0), title: "A soldier's strongbox", text: "Every letter Brannoc never sent his daughter. The last: 'I held the shield the day Ossan knelt. I was told to. I would like her to know I hesitated.'" },
    Note { region: 1, at: (62.2, -142.0), title: "The roll of the Held", text: "Twelve names under a seal of wax. Eleven are crossed through. The twelfth is Brannoc's, written in his own hand, and not crossed." },
    // The Bolt Market
    Note { region: 2, at: (-7.0, -66.0), title: "Dinner for eleven", text: "Eleven places laid. Seven chairs pulled out for the ones who came. Four pushed in, neatly, for the ones who were never going to." },
    Note { region: 2, at: (2.9, -50.4), title: "Two dolls", text: "Two dolls by the well. One has a name stitched on its back in red thread: OSSAN." },
    Note { region: 2, at: (12.0, -34.0), title: "A trader's coin", text: "A coin stamped with a crown of eight points. The crown on the giant's head has nine." },
    Note { region: 2, at: (-16.0, -12.0), title: "Prices", text: "Chalked prices: bread, a lantern, a lie. The lie is the dearest." },
    Note { region: 2, at: (-52.2, -132.0), title: "A child's hiding place", text: "Bread heels, a length of rope, and a wooden giant with one eye painted on. On the back, in a child's hand: I KEPT HIM IN MY POCKET THE WHOLE WAR. I TOLD HIM I'D BE QUIET IF HE'D STAY." },
    Note { region: 2, at: (-47.8, -132.0), title: "The trader's other ledger", text: "One ingot of crown-metal, sold to the Wizard. No questions asked. The King paid triple, and the Wizard paid in silence." },
    // The Shield Lake
    Note { region: 3, at: (-9.0, -27.0), title: "Back by dark", text: "A rowboat with its oars shipped. A note under the seat: 'Gone to see the moon in the water. Back by dark.' It was never dark enough." },
    Note { region: 3, at: (0.4, -158.0), title: "The pier-end chair", text: "A chair facing open water, a cup still full beside it. Whoever sat here watched something until there was nothing left to watch." },
    Note { region: 3, at: (-5.5, -22.0), title: "Nets", text: "Nets hung to dry. Every knot is a promise someone meant to untie." },
    Note { region: 3, at: (-82.2, 18.0), title: "The first song", text: "A shell that hums when you hold it to your ear. It is the note Ossan sang when it was small enough to be sung to sleep." },
    Note { region: 3, at: (-77.8, 18.0), title: "The ferryman's vow", text: "I will carry anyone across, it says, scratched into an oar. Below it, later: except the one who asks to go back." },
    // The Crown Field
    Note { region: 4, at: (4.4, -84.0), title: "A candle for the Giant", text: "Hundreds of candles, left before his open hand. None of them were lit by anyone you can see." },
    Note { region: 4, at: (-8.9, -78.2), title: "A doll's message", text: "A doll worn smooth by thumbs. On its back, in thread: HE KEPT THE DARK AWAY. NOW KEEP HIM." },
    Note { region: 4, at: (0.0, -62.0), title: "The ninth tine", text: "The Crown has nine tines. Eight were forged with it. The ninth was added later. Nobody wrote down by whom." },
    Note { region: 4, at: (-42.2, -122.0), title: "The ninth tine's mould", text: "A clay mould for the Crown's ninth tine. It is the size of a child's hand." },
    Note { region: 4, at: (-37.8, -122.0), title: "The heir's name", text: "Carved inside the lid, where only the one who opens it will read: the name the King gave his heir. It is your name." },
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

/// Said as the dark gathers at the fire, by night.
pub const SIEGE_START: [&str; 7] = [
    "Something has noticed the fire. Hold it until dawn. Use what each of you can do.",
    "They are back, and more of them. Stay near the fire. If someone falls, stand beside them.",
    "They remember the way now. Keep the fire between you and the dark.",
    "These ones are patient. Be more.",
    "The dark knows your names tonight. Do not answer.",
    "Nearly the last of them. Nearly the last of you.",
    "Everything that was ever left behind is walking in. Hold.",
];

/// Said when dawn comes and the fire is still lit, by night.
pub const SIEGE_WON: [&str; 7] = [
    "Grey light. The fire is small and alive. That will do.",
    "They leave the way they came: without looking back. Sleep.",
    "Morning. You counted each other, and it came out even.",
    "The ground where they stood is warm. Nobody says anything about it.",
    "You held. The dark learned something, and so did you.",
    "Dawn takes its time, and then it does not. Sleep.",
    "The fire is still burning. After all this, it is still burning.",
];

/// What Brannoc says after the region's stone song is walked back.
pub const SONGS: [&str; 5] = [
    "My mother sang that over the river. I never learned the last line. I think the stones kept it for me.",
    "We sang it on the wall the night before. I was the only one of the four who knew all the words. Now I am the only one.",
    "A trader taught it to Wren, and Wren to me. Funny. It was a lullaby the whole time, and none of us knew whose.",
    "The lake keeps the tune. Down there, something hums the second half. I have decided not to look.",
    "That is the last of it. Aldric hummed it as he put the Crown on. He was frightened. I did not know kings could be.",
];
