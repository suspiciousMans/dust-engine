//! The cast, the items they trade in and what each guest asks of the keeper.
//! Dialogue lives in `story/story.ron`; this file holds the rules.

use serde::{Deserialize, Serialize};

use crate::era::Era;
use crate::figures::{Acc, Hat, Look};
use crate::models::Model;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, PartialOrd, Ord)]
pub enum Item {
    Log,
    Linen,
    OilCan,
    Soup,
    Bread,
    Tea,
    // keepsakes
    RouteBook,
    Thread,
    Dressing,
    Tape,
    Battery,
    Cable,
    Seeds,
    Flare,
    Watch,
}

impl Item {
    pub fn name(self) -> &'static str {
        match self {
            Item::Log => "log",
            Item::Linen => "clean linen",
            Item::OilCan => "can of lamp oil",
            Item::Soup => "bowl of soup",
            Item::Bread => "loaf of bread",
            Item::Tea => "cup of tea",
            Item::RouteBook => "route book",
            Item::Thread => "spool of silk thread",
            Item::Dressing => "field dressing",
            Item::Tape => "cassette tape",
            Item::Battery => "D cell battery",
            Item::Cable => "charging cable",
            Item::Seeds => "packet of seeds",
            Item::Flare => "signal flare",
            Item::Watch => "pocket watch",
        }
    }
    pub fn model(self) -> Model {
        match self {
            Item::Log => Model::LogItem,
            Item::Linen => Model::LinenStack,
            Item::OilCan => Model::OilCan,
            Item::Soup => Model::Bowl,
            Item::Bread => Model::Loaf,
            Item::Tea => Model::Cup,
            Item::RouteBook => Model::Register,
            Item::Thread => Model::Thread,
            Item::Dressing => Model::MedCase,
            Item::Tape => Model::Cassette,
            Item::Battery => Model::Battery,
            Item::Cable => Model::Tool,
            Item::Seeds => Model::SeedPacket,
            Item::Flare => Model::Flare,
            Item::Watch => Model::Pocketwatch,
        }
    }
    pub fn is_dish(self) -> bool {
        matches!(self, Item::Soup | Item::Bread | Item::Tea)
    }
    pub fn is_keepsake(self) -> bool {
        !matches!(self, Item::Log | Item::Linen | Item::OilCan | Item::Soup | Item::Bread | Item::Tea)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize, PartialOrd, Ord)]
pub enum GuestId {
    Tobias,
    Lise,
    Ray,
    Hetty,
    Marta,
    Jun,
    Priya,
    Odo,
}

impl GuestId {
    pub const ALL: [GuestId; 8] = [GuestId::Tobias, GuestId::Lise, GuestId::Ray, GuestId::Hetty, GuestId::Marta, GuestId::Jun, GuestId::Priya, GuestId::Odo];
    pub fn idx(self) -> usize {
        self as usize
    }
    pub fn def(self) -> &'static GuestDef {
        &GUESTS[self.idx()]
    }
    pub fn key(self) -> &'static str {
        self.def().key
    }
    pub fn name(self) -> &'static str {
        self.def().name
    }
}

#[derive(Clone, Copy, Debug)]
pub enum AskKind {
    /// Be served this dish.
    Eat(Item),
    /// Spend a while somewhere warm.
    Warm,
    /// Sleep in a made bed.
    Bed,
    /// Be handed this item.
    Give(Item),
    /// Set by a scene or an event (flag name).
    Flag(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct AskDef {
    pub text: &'static str,
    pub kind: AskKind,
    /// Shown only once this flag is up (empty: always).
    pub reveal: &'static str,
}

pub struct GuestDef {
    pub id: GuestId,
    pub key: &'static str,
    pub name: &'static str,
    pub era: Era,
    pub arrive_day: u32,
    pub arrive_hour: f32,
    /// Last day (inclusive): they leave at dawn after this night.
    pub last_night: u32,
    pub look: Look,
    /// Temperature at which they feel properly warm.
    pub comfy: f32,
    pub fav: Item,
    pub asks: &'static [AskDef],
    /// Item they leave behind when they go well.
    pub keepsake: Option<Item>,
    pub tagline: &'static str,
}

const fn ask(text: &'static str, kind: AskKind) -> AskDef {
    AskDef { text, kind, reveal: "" }
}
const fn ask_r(text: &'static str, kind: AskKind, reveal: &'static str) -> AskDef {
    AskDef { text, kind, reveal }
}

const L: Look = Look {
    coat: [0.4, 0.3, 0.25],
    trim: [0.3, 0.2, 0.15],
    pants: [0.2, 0.2, 0.25],
    skin: [0.86, 0.68, 0.56],
    hair: [0.2, 0.14, 0.1],
    hat: Hat::None,
    hat_col: [0.3, 0.3, 0.3],
    acc: Acc::None,
    acc_col: [0.4, 0.3, 0.2],
    long: false,
    scarf: None,
    scale: 1.0,
    long_hair: false,
};

pub static GUESTS: [GuestDef; 8] = [
    GuestDef {
        id: GuestId::Tobias,
        key: "tobias",
        name: "Tobias Penhale",
        era: Era::E1926,
        arrive_day: 1,
        arrive_hour: 17.2,
        last_night: 1,
        look: Look { coat: [0.34, 0.24, 0.18], trim: [0.2, 0.15, 0.1], pants: [0.25, 0.22, 0.18], hat: Hat::FlatCap, hat_col: [0.22, 0.2, 0.18], acc: Acc::Satchel, acc_col: [0.5, 0.35, 0.18], long: true, scarf: Some([0.62, 0.18, 0.15]), skin: [0.85, 0.62, 0.5], hair: [0.35, 0.27, 0.2], ..L },
        comfy: 8.0,
        fav: Item::Soup,
        asks: &[
            ask("Something hot to eat, soup if there is any.", AskKind::Eat(Item::Soup)),
            ask("Somewhere warm to dry his boots.", AskKind::Warm),
            ask("A bed with clean sheets.", AskKind::Bed),
            ask_r("Not to walk out into the storm tonight.", AskKind::Flag("tobias_stays"), "tobias_asked"),
        ],
        keepsake: Some(Item::RouteBook),
        tagline: "mail runner, 1926",
    },
    GuestDef {
        id: GuestId::Lise,
        key: "lise",
        name: "Dr. Lise Aumont",
        era: Era::E1944,
        arrive_day: 2,
        arrive_hour: 17.6,
        last_night: 3,
        look: Look { coat: [0.36, 0.38, 0.3], trim: [0.25, 0.27, 0.2], pants: [0.28, 0.3, 0.25], hat: Hat::Beret, hat_col: [0.18, 0.2, 0.3], acc: Acc::MedBag, acc_col: [0.3, 0.32, 0.24], long: true, hair: [0.12, 0.09, 0.08], long_hair: true, skin: [0.88, 0.72, 0.6], ..L },
        comfy: 15.0,
        fav: Item::Bread,
        asks: &[
            ask("Bread, if it can be spared. She will not take more than her share.", AskKind::Eat(Item::Bread)),
            ask("A room with the curtains drawn.", AskKind::Warm),
            ask("A bed, and the lamp kept low.", AskKind::Bed),
            ask_r("Her case kept safe, and the house dark when they knock.", AskKind::Flag("lise_hidden"), "lise_asked"),
        ],
        keepsake: Some(Item::Thread),
        tagline: "field doctor, 1944",
    },
    GuestDef {
        id: GuestId::Ray,
        key: "ray",
        name: "Ray Calloway",
        era: Era::E1968,
        arrive_day: 3,
        arrive_hour: 17.0,
        last_night: 4,
        look: Look { coat: [0.78, 0.5, 0.15], trim: [0.5, 0.2, 0.2], pants: [0.2, 0.3, 0.55], hat: Hat::Headband, hat_col: [0.8, 0.2, 0.3], acc: Acc::Guitar, hair: [0.28, 0.17, 0.1], long_hair: true, skin: [0.86, 0.66, 0.54], ..L },
        comfy: 14.0,
        fav: Item::Tea,
        asks: &[
            ask("Hot tea, plenty of it.", AskKind::Eat(Item::Tea)),
            ask("A new guitar string. The silk kind will do.", AskKind::Give(Item::Thread)),
            ask("Records on in the common room.", AskKind::Flag("record_played")),
            ask_r("To play one song for the whole house.", AskKind::Flag("ray_song"), "ray_asked"),
        ],
        keepsake: Some(Item::Tape),
        tagline: "folk singer, 1968",
    },
    GuestDef {
        id: GuestId::Hetty,
        key: "hetty",
        name: "Hetty Calloway",
        era: Era::E1968,
        arrive_day: 3,
        arrive_hour: 17.0,
        last_night: 4,
        look: Look { coat: [0.85, 0.45, 0.2], trim: [0.6, 0.3, 0.15], pants: [0.25, 0.25, 0.32], hat: Hat::Bow, hat_col: [0.9, 0.85, 0.3], hair: [0.55, 0.25, 0.12], long_hair: true, scale: 0.94, skin: [0.9, 0.72, 0.62], ..L },
        comfy: 15.0,
        fav: Item::Soup,
        asks: &[
            ask("A seat by the fire.", AskKind::Warm),
            ask("Soup. She has not eaten since the van broke down.", AskKind::Eat(Item::Soup)),
            ask("Someone to talk to who is not her brother.", AskKind::Flag("hetty_talked")),
            ask_r("To decide for herself what happens at dawn.", AskKind::Flag("hetty_decided"), "hetty_asked"),
        ],
        keepsake: None,
        tagline: "Ray's kid sister, 1968",
    },
    GuestDef {
        id: GuestId::Marta,
        key: "marta",
        name: "Marta Voss",
        era: Era::E1983,
        arrive_day: 4,
        arrive_hour: 18.0,
        last_night: 5,
        look: Look { coat: [0.2, 0.34, 0.24], trim: [0.5, 0.45, 0.2], pants: [0.3, 0.28, 0.2], hat: Hat::RangerHat, hat_col: [0.25, 0.3, 0.2], acc: Acc::Lanyard, hair: [0.55, 0.4, 0.2], skin: [0.88, 0.7, 0.58], ..L },
        comfy: 16.0,
        fav: Item::Soup,
        asks: &[
            ask("Soup, a lot of it.", AskKind::Eat(Item::Soup)),
            ask("A dry, warm place to put her ankle up.", AskKind::Warm),
            ask("Something to bind the ankle properly.", AskKind::Give(Item::Dressing)),
            ask_r("Batteries for the radio. She needs to tell someone she is alive.", AskKind::Give(Item::Battery), "marta_asked"),
        ],
        keepsake: Some(Item::Flare),
        tagline: "mountain ranger, 1983",
    },
    GuestDef {
        id: GuestId::Jun,
        key: "jun",
        name: "Jun Okafor",
        era: Era::E1999,
        arrive_day: 5,
        arrive_hour: 17.5,
        last_night: 6,
        look: Look { coat: [0.42, 0.44, 0.48], trim: [0.2, 0.2, 0.25], pants: [0.2, 0.22, 0.3], hat: Hat::None, acc: Acc::Glasses, hair: [0.08, 0.07, 0.07], skin: [0.62, 0.45, 0.34], ..L },
        comfy: 17.0,
        fav: Item::Tea,
        asks: &[
            ask("Something hot and strong to drink.", AskKind::Eat(Item::Tea)),
            ask("A phone that works. The line is dead.", AskKind::Flag("jun_called")),
            ask("A warm room with a table he can work at.", AskKind::Warm),
            ask_r("To be somewhere sensible at midnight.", AskKind::Flag("jun_midnight"), "jun_asked"),
        ],
        keepsake: Some(Item::Cable),
        tagline: "systems operator, 1999",
    },
    GuestDef {
        id: GuestId::Priya,
        key: "priya",
        name: "Priya Nair",
        era: Era::E2031,
        arrive_day: 6,
        arrive_hour: 17.0,
        last_night: 7,
        look: Look { coat: [0.78, 0.82, 0.86], trim: [0.2, 0.7, 0.75], pants: [0.2, 0.25, 0.32], hat: Hat::Beanie, hat_col: [0.15, 0.55, 0.6], acc: Acc::Backpack, acc_col: [0.8, 0.4, 0.15], hair: [0.1, 0.08, 0.08], skin: [0.72, 0.52, 0.4], ..L },
        comfy: 18.0,
        fav: Item::Tea,
        asks: &[
            ask("Warmth. Real warmth. She can no longer feel her hands.", AskKind::Warm),
            ask("Power for her instruments. Anything that charges.", AskKind::Give(Item::Cable)),
            ask("The old route book. Her data needs a baseline.", AskKind::Give(Item::RouteBook)),
            ask_r("To get her readings home.", AskKind::Flag("priya_data"), "priya_asked"),
        ],
        keepsake: Some(Item::Seeds),
        tagline: "glaciologist, 2031",
    },
    GuestDef {
        id: GuestId::Odo,
        key: "odo",
        name: "Odo",
        era: Era::E2064,
        arrive_day: 7,
        arrive_hour: 19.0,
        last_night: 7,
        look: Look { coat: [0.9, 0.75, 0.15], trim: [0.5, 0.4, 0.1], pants: [0.25, 0.3, 0.4], hat: Hat::Hood, hat_col: [0.9, 0.75, 0.15], scale: 0.66, hair: [0.15, 0.1, 0.08], skin: [0.8, 0.6, 0.48], ..L },
        comfy: 16.0,
        fav: Item::Soup,
        asks: &[
            ask("Soup. He has never had soup that was not from a packet.", AskKind::Eat(Item::Soup)),
            ask("The tape his mother hummed. It has to be played in the common room.", AskKind::Give(Item::Tape)),
            ask("A bed, and the lamp left on.", AskKind::Bed),
            ask_r("Someone to tell him the mountain is still there in the morning.", AskKind::Flag("odo_comforted"), "odo_asked"),
        ],
        keepsake: None,
        tagline: "a child from 2064",
    },
];

// ---------------------------------------------------------------- days

#[derive(Clone, Copy, Debug)]
pub struct DayDef {
    pub day: u32,
    pub date: &'static str,
    pub storm: f32,
    pub wood_in: u32,
    pub food_in: u32,
    pub oil_in: u32,
    pub arrivals: &'static [(GuestId, f32)],
    /// A line shown on the dusk card.
    pub dusk: &'static str,
}

pub static DAYS: [DayDef; 8] = [
    DayDef { day: 1, date: "Friday 4 December 2026", storm: 0.35, wood_in: 0, food_in: 0, oil_in: 0, arrivals: &[(GuestId::Tobias, 17.2)], dusk: "The road is closed. Someone has lit the lamp." },
    DayDef { day: 2, date: "Saturday 5 December", storm: 0.45, wood_in: 8, food_in: 5, oil_in: 1, arrivals: &[(GuestId::Lise, 17.6)], dusk: "The snow comes sideways now." },
    DayDef { day: 3, date: "Sunday 6 December", storm: 0.55, wood_in: 8, food_in: 5, oil_in: 1, arrivals: &[(GuestId::Ray, 17.0), (GuestId::Hetty, 17.0)], dusk: "Two knocks, close together." },
    DayDef { day: 4, date: "Monday 7 December", storm: 0.6, wood_in: 9, food_in: 6, oil_in: 1, arrivals: &[(GuestId::Marta, 18.0)], dusk: "A radio crackles somewhere on the slope." },
    DayDef { day: 5, date: "Tuesday 8 December", storm: 0.7, wood_in: 9, food_in: 6, oil_in: 1, arrivals: &[(GuestId::Jun, 17.5)], dusk: "Every clock in the house is a little slow." },
    DayDef { day: 6, date: "Wednesday 9 December", storm: 0.8, wood_in: 10, food_in: 6, oil_in: 1, arrivals: &[(GuestId::Priya, 17.0)], dusk: "Colder than it has any right to be." },
    DayDef { day: 7, date: "Thursday 10 December", storm: 0.9, wood_in: 10, food_in: 7, oil_in: 1, arrivals: &[(GuestId::Odo, 19.0)], dusk: "Someone small is knocking, very politely." },
    DayDef { day: 8, date: "Friday 11 December", storm: 1.0, wood_in: 12, food_in: 8, oil_in: 2, arrivals: &[], dusk: "The longest night." },
];

pub const LAST_DAY: u32 = 8;

/// Clock bounds for a day: dusk to dawn, in hours (24 = midnight).
pub const DAY_START: f32 = 16.0;
pub const DAY_END: f32 = 32.0;
/// Real seconds a full day takes at normal pace.
pub const DAY_SECS: f32 = 420.0;
pub const HOURS_PER_SEC: f32 = (DAY_END - DAY_START) / DAY_SECS;

pub fn guests_present_on(day: u32) -> impl Iterator<Item = GuestId> {
    GuestId::ALL.into_iter().filter(move |g| {
        let d = g.def();
        d.arrive_day <= day && day <= d.last_night
    })
}

pub fn clock_text(h: f32) -> String {
    let h = if h >= 24.0 { h - 24.0 } else { h };
    let hh = h.floor() as u32 % 24;
    let mm = ((h - h.floor()) * 60.0) as u32 % 60;
    format!("{:02}:{:02}", hh, mm)
}
