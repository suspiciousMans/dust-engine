//! All the words: nights, victims, notes, endings.

pub struct Night {
    pub title: &'static str,
    pub intro: &'static [&'static str],
    pub victim: &'static str,
    pub tag: &'static str,
    pub obey: &'static str,
    pub mercy: &'static str,
    pub idle: &'static str,
}

pub const NIGHTS: [Night; 5] = [
    Night {
        title: "NIGHT ONE: THE WATER IS ON",
        intro: &[
            "The Pellam Baths closed in 1991. Nobody told the boiler.",
            "You took the night scullion job off the books. Mr. Harrow, the cook, hired you with a nod.",
            "He has never spoken. He has never been seen to eat. The pot is always hot.",
            "Tonight a guest has been hung over the water.",
        ],
        victim: "ALDOUS PIKE, 61",
        tag: "Alderman. Voted to seal the boiler hall, Jan '91.",
        obey: "The winch fights you, then it gives. Pike goes in feet first. The apron-man nods, once.",
        mercy: "The shackles fall open. Pike runs for the door without a word. Behind you, the floor starts to shake.",
        idle: "You waited too long. Harrow does it himself, and he does it slowly.",
    },
    Night {
        title: "NIGHT TWO: SKIN LIKE A GLOVE",
        intro: &[
            "Your hands itch. You have not stopped scratching them since you clocked in.",
            "There is a new guest on the hook. Wet hair, good shoes.",
            "The cold room lockers are never empty and never the same.",
        ],
        victim: "MAREN QUILL, 44",
        tag: "Insurance adjuster. Signed the 'accident' report.",
        obey: "Quill screams in a register that does not belong to a person. The skin lets go of her in one piece.",
        mercy: "You get the key in the lock before the tremor reaches the floor. Quill is gone before you look up.",
        idle: "The pressure tops out. Harrow lifts the lid with his bare hand.",
    },
    Night {
        title: "NIGHT THREE: THE CHAPLAIN",
        intro: &[
            "There is a number on the wall of the boiler room. Fourteen knocks, and then nothing.",
            "The kitchen is smaller than you remember. You did not remember it being smaller.",
            "Tonight's guest is praying. He has been for hours.",
        ],
        victim: "FR. DELL OSEI, 70",
        tag: "Chaplain. Blessed the doors shut from the outside.",
        obey: "He prays through all of it. That is the worst part. The water takes the prayer last.",
        mercy: "Osei does not run. He kneels at the door and presses his forehead to it until you open it.",
        idle: "Harrow does not mind that you hesitated. He is patient. It was his whole trade.",
    },
    Night {
        title: "NIGHT FOUR: THE HEIR",
        intro: &[
            "Steam does not rise in the kitchen any more. It leans toward you.",
            "Harrow is quicker tonight. The ladle is always in his hand.",
            "The last guest is young. He keeps saying he wasn't born yet.",
        ],
        victim: "WYNN HALDANE, 38",
        tag: "Owner's heir. Inherited the building. Inherited the rest.",
        obey: "He was not guilty of anything but the name. The water does not know the difference.",
        mercy: "Haldane clutches the key to his chest and runs. The pipes start to knock. Fourteen knocks.",
        idle: "Harrow finishes it without you. Your hands hurt in sympathy.",
    },
    Night {
        title: "NIGHT FIVE: SCULLION #14",
        intro: &[
            "The chain is cold. The water below is not.",
            "You were never the scullion. You were on the roll. Fourteenth name. Boiler hall, Jan 11, 1991.",
            "Tonight the hook is yours.",
        ],
        victim: "T. REYES, 29",
        tag: "Scullion #14. Night shift. Never clocked out.",
        obey: "",
        mercy: "",
        idle: "",
    },
];

pub const NOTES: [(&str, &str); 6] = [
    ("THE ROLL OF THE NIGHT SHIFT", "Pellam Baths & Rendering, boiler hall crew, Jan 11 1991.\n1 Harrow, A. (foreman)\n2 Abara  3 Bell  4 Costa  5 Dray  6 Ek  7 Fenn  8 Gill  9 Hart  10 Ibe  11 Joss  12 Kell  13 Lund\n14 Reyes, T. (scullion)\n\nAll present. Doors to be secured by the board."),
    ("WORK ORDER 91-004", "Boiler hall doors welded from OUTSIDE by order of the board of governors.\nReason given: 'uninsurable fire risk, personnel to be relocated.'\nPersonnel were not relocated.\nSigned: A. Pike, M. Quill, D. Osei, W. Haldane (proxy)."),
    ("COLD ROOM TAG", "PIKE, A. Received 23:10.\nNote in Harrow's hand: 'He signed with a good pen. Let him feel the warm.'\nThe tag is dry. The ink is wet."),
    ("BOILER LOGBOOK", "Pressure 4.1 and rising. Nobody has touched the valve since January.\nLine added in a different hand: 'We knock thirteen. Someone knocks back.'\nBelow it, in the same hand: 'Fourteen.'"),
    ("YOUR TIMECARD", "REYES, T. Clocked in 22:00.\nClocked out:\nThe card is warm. The ink is the same ink as the tag in the cold room. It is yours. It has always been yours."),
    ("HARROW'S RECIPE", "A man scalds clean. The skin comes away like a glove, and under it he is the same as everyone.\nThey told us we would be rinsed.\nI only rinse.\nWhen the fourteen are named, the water may be turned off. I am waiting for someone to ask me to."),
];

pub struct Ending {
    pub key: &'static str,
    pub title: &'static str,
    pub lines: &'static [&'static str],
}

pub const ENDINGS: [Ending; 4] = [
    Ending {
        key: "apron",
        title: "ENDING: THE APRON",
        lines: &[
            "You lift the apron from its hook. It fits. It always fit.",
            "The new scullion arrives at 22:00. You do not speak. You never needed to.",
            "The pot is always hot.",
        ],
    },
    Ending {
        key: "release",
        title: "ENDING: RELEASED",
        lines: &[
            "You turn the wheel. The pipes scream and the boiler hall doors, welded for thirty years, blow outward.",
            "Pike, Quill, Osei, Haldane stand in the doorway and say each of the thirteen names.",
            "Harrow lifts his face to the steam. He is finally rinsed.",
            "At dawn the Baths are a hole in the ground. Your hands are your hands.",
        ],
    },
    Ending {
        key: "steam",
        title: "ENDING: THE DOOR",
        lines: &[
            "The exit opens onto a street. The street smells like soup.",
            "You turn around. Behind you the Pellam Baths are lit, and warm.",
            "There is a time card in your pocket. It is already punched.",
        ],
    },
    Ending {
        key: "boiled",
        title: "ENDING: SCALDED",
        lines: &["The water is gentle at first.", "You become the fourteenth knock."],
    },
];
