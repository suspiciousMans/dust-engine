//! All the words: nights, victims, notes, endings. Horror with the volume
//! turned up on the stupid.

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
        title: "NIGHT ONE: THE SOUP IS ON",
        intro: &[
            "The Pellam Baths closed in 1991. Nobody told the boiler. Nobody told the soup either.",
            "You and your friends took the night scullion job off the books. The ad said 'light stirring'.",
            "Mr. Harrow, the cook, is nine feet of apron and disappointment. He has never spoken. He hums.",
            "Tonight a guest has been hung over the pot. He is asking for the manager.",
        ],
        victim: "ALDOUS PIKE, 61",
        tag: "Alderman. Voted to seal the boiler hall, Jan '91. Keeps asking for the manager.",
        obey: "The winch fights you, then it gives. Pike goes in feet first, still complaining about the service. The soup goes from 'stew' to 'event'.",
        mercy: "The shackles fall open. Pike sprints for the door in one shoe. Behind you, the floor starts to shake, which is never a good sign in a kitchen.",
        idle: "You dithered. Harrow does it himself, slowly, with a little hum. Somebody should have been faster. Somebody knows who.",
    },
    Night {
        title: "NIGHT TWO: SKIN LIKE A GLOVE",
        intro: &[
            "Your hands itch. You have not stopped scratching since you clocked in. Skin is coming off in sheets, in a way HR would call 'a lot'.",
            "There is a new guest on the hook. Wet hair, good shoes, a lanyard that says ASK ME ABOUT RISK.",
            "The cold room lockers are never empty and never the same. One of them has a rubber duck in it. Nobody will talk about the duck.",
        ],
        victim: "MAREN QUILL, 44",
        tag: "Insurance adjuster. Signed the 'accident' report. Has opinions about our coverage.",
        obey: "Quill screams in a register that does not belong to a person. The skin lets go of her in one piece, like a delivery of a very upsetting glove.",
        mercy: "You get the key in before the tremor reaches the floor. Quill is gone before you look up, trailing a cloud of paperwork.",
        idle: "The pressure tops out. Harrow lifts the lid with his bare hand and does not flinch. That is the scariest part of the pot, honestly.",
    },
    Night {
        title: "NIGHT THREE: THE CHAPLAIN",
        intro: &[
            "There is a number on the wall of the boiler room. Fourteen knocks, and then nothing, and then a polite cough.",
            "The kitchen is smaller than you remember. Nobody remembers it being bigger. Everybody is still sure.",
            "Tonight's guest is praying. He has been for hours. He is also, somehow, still wearing his sandals.",
        ],
        victim: "FR. DELL OSEI, 70",
        tag: "Chaplain. Blessed the doors shut from the outside. Brought a sandwich.",
        obey: "He prays through all of it. That is the worst part. He asks you to take the sandwich. You eat the sandwich. Nobody has ever felt worse.",
        mercy: "Osei does not run. He kneels at the door and presses his forehead to it until you open it. Then he runs. Fast, for 70.",
        idle: "Harrow does not mind that you hesitated. He is patient. It was his whole trade. Also he has a timer on his wrist, and it is a very old timer.",
    },
    Night {
        title: "NIGHT FOUR: THE HEIR",
        intro: &[
            "Steam does not rise in the kitchen any more. It leans toward you. It is trying to read over your shoulder.",
            "Harrow is quicker tonight. The ladle is always in his hand. He has started doing the dishes while he hunts.",
            "The last guest is young. He keeps saying he wasn't born yet. He is not currently being very convincing.",
        ],
        victim: "WYNN HALDANE, 38",
        tag: "Owner's heir. Inherited the building. Inherited the rest. Also inherited a very nice watch.",
        obey: "He was not guilty of anything but the name. The water does not know the difference. The watch, however, survives, and ticks on.",
        mercy: "Haldane clutches the key to his chest and runs. The pipes start to knock. Fourteen knocks. Somebody inside the pipes is very pleased.",
        idle: "Harrow finishes it without you. Your hands hurt in sympathy. The soup gets a tiny, dignified garnish.",
    },
    Night {
        title: "NIGHT FIVE: SCULLION #14 (ALL OF YOU)",
        intro: &[
            "The chain is cold. The water below is not. Someone has put a pool noodle in it for reasons.",
            "You were never the scullion. You were on the roll. Fourteenth name. Boiler hall, Jan 11, 1991. The roll has a typo: it says 14, and there are four of you.",
            "Tonight the hook is yours. All of it. All of you. Struggle, and try not to kick each other.",
        ],
        victim: "T. REYES, 29 (AND FRIENDS)",
        tag: "Scullion #14. Night shift. Never clocked out. Never clocked out of any of it.",
        obey: "",
        mercy: "",
        idle: "",
    },
];

pub const NOTES: [(&str, &str); 6] = [
    ("THE ROLL OF THE NIGHT SHIFT", "Pellam Baths & Rendering, boiler hall crew, Jan 11 1991.\n1 Harrow, A. (foreman)\n2 Abara  3 Bell  4 Costa  5 Dray  6 Ek  7 Fenn  8 Gill  9 Hart  10 Ibe  11 Joss  12 Kell  13 Lund\n14 Reyes, T. (scullion)\n\nAll present. Doors to be secured by the board. Snacks to be provided by the board. Snacks were not provided."),
    ("WORK ORDER 91-004", "Boiler hall doors welded from OUTSIDE by order of the board of governors.\nReason given: 'uninsurable fire risk, personnel to be relocated.'\nPersonnel were not relocated. Personnel were, to be blunt, left.\nSigned: A. Pike, M. Quill, D. Osei, W. Haldane (proxy, by a very bad signature)."),
    ("COLD ROOM TAG", "PIKE, A. Received 23:10.\nNote in Harrow's hand: 'He signed with a good pen. Let him feel the warm.'\nBelow it, smaller: 'Please do not use the toilet in the cold room. It is not for that. It is for something else.'\nThe tag is dry. The ink is wet."),
    ("BOILER LOGBOOK", "Pressure 4.1 and rising. Nobody has touched the valve since January.\nLine added in a different hand: 'We knock thirteen. Someone knocks back.'\nBelow it, in the same hand: 'Fourteen.'\nBelow that: 'WHO KEEPS PUTTING SOAP ON THE FLOOR.'"),
    ("YOUR TIMECARD", "REYES, T. Clocked in 22:00.\nClocked out:\nThe card is warm. The ink is the same ink as the tag in the cold room. It is yours. It has always been yours. It also has a coffee ring, and that is new."),
    ("HARROW'S RECIPE", "A man scalds clean. The skin comes away like a glove, and under it he is the same as everyone.\nThey told us we would be rinsed.\nI only rinse.\nWhen the fourteen are named, the water may be turned off. I am waiting for someone to ask me to. Nobody has asked. They all just scream.\n(Also: I like the duck. Do not tell them.)"),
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
            "You lift the apron from its hook. It fits. It fits all of you, somehow, in a heap.",
            "The new scullions arrive at 22:00. You do not speak. You hum. You have always hummed.",
            "The pot is always hot. The duck is always there. Somebody has to keep the duck.",
        ],
    },
    Ending {
        key: "release",
        title: "ENDING: RELEASED",
        lines: &[
            "You turn the wheel, together, grunting. The pipes scream and the boiler hall doors, welded for thirty years, blow outward.",
            "Pike, Quill, Osei, Haldane stand in the doorway and say each of the thirteen names. Pike apologises to the manager.",
            "Harrow lifts his face to the steam. He is finally rinsed. He takes the duck with him. Fair.",
            "At dawn the Baths are a hole in the ground. Your hands are your hands. Your friends are, unfortunately, still your friends.",
        ],
    },
    Ending {
        key: "steam",
        title: "ENDING: THE DOOR",
        lines: &[
            "The exit opens onto a street. The street smells like soup.",
            "You turn around. Behind you the Pellam Baths are lit, and warm, and waving.",
            "There is a time card in each of your pockets. They are all already punched. One of them has a coffee ring.",
        ],
    },
    Ending {
        key: "boiled",
        title: "ENDING: SCALDED",
        lines: &["The water is gentle at first.", "You become the fourteenth knock. The other thirteen say hi."],
    },
];
