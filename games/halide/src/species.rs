//! The twelve creatures of the Greywold, and the Elder. Data only: how each behaves
//! lives in `sim/creatures.rs`, how each is judged in `sim/photo.rs`.

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Zone {
    Meadow,
    Mere,
    Orchard,
    Kiln,
    Ridge,
    Heart,
}

impl Zone {
    pub const ALL: [Zone; 6] = [Zone::Meadow, Zone::Mere, Zone::Orchard, Zone::Kiln, Zone::Ridge, Zone::Heart];
    pub fn name(self) -> &'static str {
        match self {
            Zone::Meadow => "Hush Meadow",
            Zone::Mere => "The Mere",
            Zone::Orchard => "Stone Orchard",
            Zone::Kiln => "Kiln Hollow",
            Zone::Ridge => "Needle Ridge",
            Zone::Heart => "The Heart",
        }
    }
    /// World centre (x, z) and radius of the zone.
    pub fn centre(self) -> (f32, f32, f32) {
        match self {
            Zone::Meadow => (0.0, 0.0, 34.0),
            Zone::Mere => (-112.0, -26.0, 58.0),
            Zone::Orchard => (98.0, -52.0, 54.0),
            Zone::Kiln => (-72.0, 112.0, 50.0),
            Zone::Ridge => (112.0, 104.0, 56.0),
            Zone::Heart => (0.0, -150.0, 40.0),
        }
    }
    /// The first day the fog lets you in.
    pub fn open_day(self) -> u32 {
        match self {
            Zone::Meadow => 1,
            Zone::Mere => 2,
            Zone::Orchard => 3,
            Zone::Kiln => 5,
            Zone::Ridge => 6,
            Zone::Heart => 7,
        }
    }
    pub fn index(self) -> usize {
        Zone::ALL.iter().position(|z| *z == self).unwrap()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FlashRule {
    /// A flash ruins the plate (and scatters the subject).
    Forbidden,
    Neutral,
    /// Only a flash shows it.
    Required,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    Hare,
    Moths,
    Mossback,
    Heron,
    Frogs,
    Stilts,
    Fawn,
    Owl,
    Lynx,
    Wolves,
    Whale,
    Stag,
    Elder,
}

pub struct Info {
    pub name: &'static str,
    pub epithet: &'static str,
    pub zone: Zone,
    /// Hours of the day (24h) when it can be about; a second window may be empty (0, 0).
    pub window: [(f32, f32); 2],
    /// Minimum fog density for it to show itself.
    pub fog_min: f32,
    /// Rough body size in metres (for how big it looks in frame).
    pub size: f32,
    /// Seen only through the viewfinder.
    pub lens_only: bool,
    /// Seconds of held-still aim before the plate is sharp.
    pub exposure: f32,
    pub flash: FlashRule,
    /// Where you can first learn of it.
    pub blurb: &'static str,
    /// Field note: how to find it.
    pub find: &'static str,
    /// Field note: how to make a great plate of it.
    pub great: &'static str,
}

pub const COUNT: usize = 13;
/// Plates needed for each day's commission (cumulative species logged).
pub const DAY_GOAL: [usize; 7] = [1, 3, 5, 7, 9, 11, 12];

impl Kind {
    pub const ALL: [Kind; COUNT] = [
        Kind::Hare,
        Kind::Moths,
        Kind::Mossback,
        Kind::Heron,
        Kind::Frogs,
        Kind::Stilts,
        Kind::Fawn,
        Kind::Owl,
        Kind::Lynx,
        Kind::Wolves,
        Kind::Whale,
        Kind::Stag,
        Kind::Elder,
    ];
    pub fn idx(self) -> usize {
        Kind::ALL.iter().position(|k| *k == self).unwrap()
    }
    pub fn info(self) -> &'static Info {
        &INFO[self.idx()]
    }
    pub fn name(self) -> &'static str {
        self.info().name
    }
    /// The twelve you log on the way (the Elder is the thirteenth, and the last).
    pub fn is_common(self) -> bool {
        self != Kind::Elder
    }
}

const NONE: (f32, f32) = (0.0, 0.0);

pub static INFO: [Info; COUNT] = [
    Info {
        name: "Thrumhare",
        epithet: "Lepus susurrans",
        zone: Zone::Meadow,
        window: [(5.0, 11.5), (15.5, 19.0)],
        fog_min: 0.2,
        size: 0.6,
        lens_only: false,
        exposure: 0.2,
        flash: FlashRule::Forbidden,
        blurb: "A hare the colour of the fog. You feel it in your chest before you see it: a low hum, like a hand on a piano string.",
        find: "Hush Meadow, dawn and evening. It sits still in the grass until you come too close.",
        great: "Move slowly, crouch, and shoot while it is sitting up with its ears raised. A flash sends it flying.",
    },
    Info {
        name: "Glimmer Moths",
        epithet: "Lampyris nebulae",
        zone: Zone::Mere,
        window: [(16.5, 21.5), NONE],
        fog_min: 0.35,
        size: 2.0,
        lens_only: false,
        exposure: 0.4,
        flash: FlashRule::Forbidden,
        blurb: "A cloud of small cold lights that drift over the Mere at dusk. Lanterns frighten them. Stillness does not.",
        find: "Over the water at the Mere, from late afternoon.",
        great: "Put your lantern out and stand still until the swarm drifts to you. Shoot when it winds into a spiral.",
    },
    Info {
        name: "Mossback",
        epithet: "Ursus saxatilis",
        zone: Zone::Mere,
        window: [(5.0, 18.0), NONE],
        fog_min: 0.0,
        size: 3.0,
        lens_only: true,
        exposure: 0.35,
        flash: FlashRule::Neutral,
        blurb: "To the eye it is a mossy boulder at the water's edge. The lens disagrees.",
        find: "The boulders along the Mere's north shore. Look at them through the viewfinder.",
        great: "Hold your focus on it, quietly. When it raises its head, take the plate. Come too close and it settles.",
    },
    Info {
        name: "Mourning Heron",
        epithet: "Ardea lugens",
        zone: Zone::Mere,
        window: [(5.0, 10.0), (15.0, 19.0)],
        fog_min: 0.2,
        size: 1.6,
        lens_only: false,
        exposure: 0.35,
        flash: FlashRule::Neutral,
        blurb: "It stands in the shallows with its head bowed, as though at a graveside. Nobody who has come near it has stayed long.",
        find: "The shallows of the Mere, morning and evening.",
        great: "It will not let you near. Use the zoom. When it lifts its head to call, or spreads its wings, shoot.",
    },
    Info {
        name: "Choir Frogs",
        epithet: "Rana canens",
        zone: Zone::Mere,
        window: [(17.0, 22.0), NONE],
        fog_min: 0.3,
        size: 3.0,
        lens_only: false,
        exposure: 0.3,
        flash: FlashRule::Forbidden,
        blurb: "Five voices, one after another, passed along the lily pads like a candle. Each one glows while it sings.",
        find: "The lily pads in the middle of the Mere, after sundown. Follow the sound.",
        great: "Keep quiet and still. Shoot when three or more of them are glowing together.",
    },
    Info {
        name: "Tallow Stilts",
        epithet: "Grallator sebum",
        zone: Zone::Orchard,
        window: [(15.5, 23.0), NONE],
        fog_min: 0.45,
        size: 3.2,
        lens_only: false,
        exposure: 0.3,
        flash: FlashRule::Neutral,
        blurb: "A tall thin walker with a guttering candle for a head. It moves only when you are not looking at it. It has never once harmed anyone, and everyone who has met it has been afraid.",
        find: "Among the old apple trees in the Orchard, in the evening fog.",
        great: "Keep it in view and it freezes. Look away and it comes closer. A plate taken when it is near is a great plate.",
    },
    Info {
        name: "Candle Fawn",
        epithet: "Cervus lucerna",
        zone: Zone::Orchard,
        window: [(5.0, 10.5), (15.5, 19.5)],
        fog_min: 0.2,
        size: 1.0,
        lens_only: false,
        exposure: 0.25,
        flash: FlashRule::Forbidden,
        blurb: "A fawn with a pale flame that sits where a deer's heart would be. It follows lamplight the way other animals follow food.",
        find: "The Orchard, morning and evening. Carry your lantern.",
        great: "Keep the lantern lit and stand still. When it sits and looks at the light, take the plate.",
    },
    Info {
        name: "Glasswing Owl",
        epithet: "Strix vitrea",
        zone: Zone::Orchard,
        window: [(18.0, 23.5), NONE],
        fog_min: 0.2,
        size: 0.9,
        lens_only: true,
        exposure: 0.5,
        flash: FlashRule::Forbidden,
        blurb: "You hear it long before the lens finds it: a hoot with glass in it. In the viewfinder it is all feathers and nothing behind.",
        find: "The dead trees at the north of the Orchard, at night. Look up through the viewfinder.",
        great: "Whistle. The owl turns its face to you. Take the plate then, without a flash.",
    },
    Info {
        name: "Ash Lynx",
        epithet: "Lynx cinerea",
        zone: Zone::Kiln,
        window: [(17.0, 23.5), NONE],
        fog_min: 0.2,
        size: 1.3,
        lens_only: false,
        exposure: 0.25,
        flash: FlashRule::Required,
        blurb: "It lives in the old charcoal kilns and you will see only its eyes. They are the colour of a struck match.",
        find: "Kiln Hollow, after dusk. Find the kiln with the eyes in it.",
        great: "Only a flash will show it, and it holds still for a heartbeat when the bulb goes. Be between 4 and 12 paces away.",
    },
    Info {
        name: "Echo Wolves",
        epithet: "Canis resonans",
        zone: Zone::Kiln,
        window: [(5.0, 9.0), (16.0, 23.0)],
        fog_min: 0.4,
        size: 2.5,
        lens_only: false,
        exposure: 0.3,
        flash: FlashRule::Forbidden,
        blurb: "Three pale wolves who keep the same distance from you however you walk. They repeat your footsteps a moment after you take them.",
        find: "The edge of Kiln Hollow. They circle you at the edge of the fog.",
        great: "Watch one and it holds still, but the others come closer. Get all three in one frame.",
    },
    Info {
        name: "Fogwhale",
        epithet: "Balaena nebulae",
        zone: Zone::Ridge,
        window: [(5.0, 8.5), (16.0, 19.5)],
        fog_min: 0.5,
        size: 14.0,
        lens_only: true,
        exposure: 2.4,
        flash: FlashRule::Forbidden,
        blurb: "Beneath the ridge the fog lies like a sea, and something very large is swimming in it.",
        find: "The edge of Needle Ridge, over the cloud sea, at dawn and in the evening.",
        great: "It needs a long exposure. Raise the camera, hold your breath, keep it centred, and do not move for two and a half seconds.",
    },
    Info {
        name: "Hollow Stag",
        epithet: "Cervus vacuus",
        zone: Zone::Ridge,
        window: [(5.0, 8.0), NONE],
        fog_min: 0.65,
        size: 2.6,
        lens_only: false,
        exposure: 0.35,
        flash: FlashRule::Forbidden,
        blurb: "The animal in the photograph that cost you everything: a stag whose antlers are branches and whose chest is a doorway of fog.",
        find: "The crest of Needle Ridge at first light, if the fog is thick. Blow the whistle.",
        great: "Lantern off, no flash. Shoot when the first light catches its antlers and it is looking at you.",
    },
    Info {
        name: "The Elder",
        epithet: "Greywold, itself",
        zone: Zone::Heart,
        window: [(4.0, 24.0), NONE],
        fog_min: 0.0,
        size: 6.0,
        lens_only: false,
        exposure: 0.8,
        flash: FlashRule::Neutral,
        blurb: "The oldest thing in the wood. What the fog has been dreaming of.",
        find: "The Heart. Only on the last morning.",
        great: "One frame. Make it the one.",
    },
];

/// Day names for the title cards.
pub const DAY_TITLES: [&str; 7] = ["HUSH", "THE MERE", "LAMPS", "THE ORCHARD", "KILN", "THE RIDGE", "THE HEART"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_aligned() {
        for (i, k) in Kind::ALL.iter().enumerate() {
            assert_eq!(k.idx(), i);
            assert!(!k.info().name.is_empty());
        }
        assert_eq!(INFO.len(), COUNT);
        assert!(DAY_GOAL.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn zones_do_not_overlap() {
        for a in Zone::ALL {
            for b in Zone::ALL {
                if a == b {
                    continue;
                }
                let (ax, az, ar) = a.centre();
                let (bx, bz, br) = b.centre();
                let d = ((ax - bx).powi(2) + (az - bz).powi(2)).sqrt();
                assert!(d > ar + br + 4.0, "{:?} and {:?} overlap", a, b);
            }
        }
    }
}
