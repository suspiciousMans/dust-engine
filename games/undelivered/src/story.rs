//! The writing that isn't dialogue: the letters in the satchel, the notes lying
//! in the snow, Anselm's rules, and the loader for `story/story.ron`.

use dust_engine::dialogue::Story as Dialogue;

pub struct LetterDef {
    pub to: &'static str,
    pub place: &'static str,
    pub from: &'static str,
    pub leg: usize,
    pub text: &'static str,
}

/// The eight village letters, in delivery-id order (`deliver_N`).
pub const LETTERS: [LetterDef; 8] = [
    LetterDef { to: "Berta Quill", place: "Thistledown Mill", from: "Wilma Quill, Hollin", leg: 0,
        text: "Mother, the roads are closed and the Post says one more bag will go through before the snow shuts the Wood. I'll send this with it. I'm well. I've kept your bread-knife and the blue bowl. Do not wait supper for me this Midwinter. I'll come at thaw, I promise. Burn the kettle black if you must, but sit down and eat. W." },
    LetterDef { to: "Teodor Marsh", place: "Marsh Farm", from: "Hollin Beekeepers' Guild", leg: 0,
        text: "Marsh: the queens you ordered have wintered. We hold them for you until the road opens. Do not feed the hives sugar before Candlemas, whatever the old books say. With the Guild's regards." },
    LetterDef { to: "Sister Ness", place: "Saint's Rest Chapel", from: "Father Calloway, Hollin", leg: 1,
        text: "Sister: the bishop has your petition and says yes. The bell may be recast in spring. I know it has been silent since the chimney fell. Ring what you can. We hear you from here, some nights, when the wind is right." },
    LetterDef { to: "Pim Alder", place: "the ice, Drowned Pines", from: "His father", leg: 1,
        text: "Pim, boy: the ice will bear the cart by Candlemas, not before. I mean it. If you have already gone out, come home. If you are reading this on the ice, look down and wave. I will be at the shore." },
    LetterDef { to: "Hettie Voss", place: "The Lamb & Lantern, Cinderfold", from: "Her brother Aldous, at sea", leg: 2,
        text: "Sister: I have bought the passage. Four berths, spring sailing, the Gannet out of Harl. Bring the boys and one good coat each. The roof will keep, or it will not. Come in spring. A." },
    LetterDef { to: "Jem & Orrin Cooper", place: "The Cooperage, Cinderfold", from: "Their mother", leg: 2,
        text: "Boys: your father's tools are sold. Whichever of you comes first gets his plane, the other the chisels, and you will share the bench. Stop quarrelling. It is very tiring to be loved by you both. Mother." },
    LetterDef { to: "Mara & Lis Heron", place: "The Herons' Cabin, Glass Wood", from: "The Post, Hollin", leg: 3,
        text: "OFFICIAL NOTICE. The Kettle Wood is closed to all travel. Remain where you are. Do not attempt to walk out. Relief will reach you by the Longest Night. By order of the Postmaster." },
    LetterDef { to: "Warden Osk", place: "Brack Gate", from: "Hollin Council", leg: 3,
        text: "Warden: open the gate at dawn on Midwinter and keep it open until relief arrives. The Post will come with the first light. Hold the road." },
];

/// The two letters carriers left behind, found in cairns and delivered at the Office.
pub struct CarrierLetter {
    pub title: &'static str,
    pub from: &'static str,
    pub text: &'static str,
}

pub const CARRIER_LETTERS: [CarrierLetter; 2] = [
    CarrierLetter { title: "For Nessie", from: "Tobiah Hale, Carrier 9",
        text: "Nessie: if you are reading this, you came after me. Stupid, brave, and I knew you would. The Wood is not cold. It is patient. Do not burn the letters. Whatever it offers you, do not burn the letters. T." },
    CarrierLetter { title: "For Odile", from: "Anselm Roke, Carrier 11",
        text: "Odile: do not send the bargain. It does not want you. It wants the mail delivered. Forward every letter and there is nothing left to keep. If I could write this on the snow I would. I am sorry about your mother. A." },
];

/// Bag Zero: sealed until the player breaks the wax.
pub const BAG_ZERO: &str = "To the Wood of Kettle. I am Odile Venn, Postmaster of Hollin. You hold eleven of mine. Take me in their place. Let them walk home. The Post cannot leave its counter, so I send this by hand. O.V.";

pub struct NoteDef {
    pub title: &'static str,
    pub text: &'static str,
}

/// Things found lying on the trail. Each is indexed by the `PickKind::Note` in the leg data.
pub const NOTES: [NoteDef; 10] = [
    NoteDef { title: "A knitted glove", text: "A grey glove, darned at the thumb. Inside the cuff, in pencil: 'A.R.' It is warm, though it has been in the snow all winter." },
    NoteDef { title: "Carrier 1's cairn tag", text: "'No. 1. Went in the Midwinter after the Drift. Delivered nothing. Walked well.' Somebody scratched a smile under it." },
    NoteDef { title: "Mill ledger", text: "The page is Midwinter Eve, in a child's hand: 'flour 2, kettle 1, lamp lit, Mother says the Post is late but it always comes.'" },
    NoteDef { title: "Fishing line", text: "A boy's line, frozen into a hole in the ice. On the end, a button. On the button, a wish in pencil: 'for Da to hear me.'" },
    NoteDef { title: "Anselm's page", text: "'Day two in the Char. I am walking with someone I cannot see. I have stopped being afraid of him. I think he is me.'" },
    NoteDef { title: "Charcoal hut tally", text: "Eleven strokes in charcoal on the beam. The last is not finished. Below: 'Light, always light.'" },
    NoteDef { title: "A small bell", text: "A brass bell on a string, no clapper. It rings anyway when held. Tag: 'Ring it when you cannot see them.'" },
    NoteDef { title: "Anselm's journal", text: "'The Wood keeps what is undelivered. Not people. Letters. People are only what is left holding them.'" },
    NoteDef { title: "The clerk's stamp", text: "A rubber stamp, still wet: RETURN TO SENDER. Its other face reads FORWARDED. The ink on that face is dry." },
    NoteDef { title: "Odile's drawing", text: "A child's crayon drawing of a woman at a counter and a man in a long coat walking away. Written under it: 'Papa goes to the Post.'" },
];

/// Anselm's rules, painted on posts.
pub const RULES: [(&str, &str); 10] = [
    ("RULE ONE", "Keep to the posts."),
    ("RULE TWO", "A lit lantern is a promise. Keep it."),
    ("RULE THREE", "Never answer your name."),
    ("RULE FOUR", "What is burned is not delivered."),
    ("RULE FIVE", "Look at what follows you."),
    ("RULE SIX", "The ice is honest. Walk."),
    ("RULE SEVEN", "In the white, hunker down. The Wood tires."),
    ("RULE EIGHT", "Warm yourself before you are cold."),
    ("RULE NINE", "A letter is not yours to open."),
    ("RULE TEN", "Say their names."),
];

#[derive(Clone, Debug)]
pub struct Story {
    pub dlg: Dialogue,
}

impl Default for Story {
    fn default() -> Self {
        Self::embedded()
    }
}

const EMBEDDED: &str = include_str!("../story/story.ron");

impl Story {
    pub fn embedded() -> Self {
        Self { dlg: Dialogue::from_ron(EMBEDDED).expect("story.ron is valid") }
    }

    /// Loads `story/story.ron` next to the game if present (so the writing can be edited), else the built-in copy.
    pub fn load(root: &std::path::Path) -> Self {
        let p = root.join("story").join("story.ron");
        if let Ok(src) = std::fs::read_to_string(&p) {
            match Dialogue::from_ron(&src) {
                Ok(dlg) => return Self { dlg },
                Err(e) => log::warn!("story.ron unreadable ({e}); using the built-in story"),
            }
        }
        Self::embedded()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn story_parses_and_has_every_trigger() {
        let s = Story::embedded();
        for w in ["prologue", "leg_0", "leg_1", "leg_2", "leg_3", "leg_4", "walker_first", "shadow_first", "cap_nine", "cairn_nine", "collapse_first", "counter", "office_tobiah", "office_anselm", "final", "hearth_0", "hearth_1", "hearth_2", "hearth_3"] {
            assert!(s.dlg.scenes.iter().any(|sc| sc.when == w), "no scene for {w}");
        }
        for i in 0..LETTERS.len() {
            assert!(s.dlg.scenes.iter().any(|sc| sc.when == format!("deliver_{i}")), "no delivery scene {i}");
        }
        for e in ["frozen", "forwarded", "bargain", "ash", "return", "unfinished"] {
            assert!(s.dlg.endings.iter().any(|x| x.id == e), "ending {e}");
        }
    }

    #[test]
    fn scene_ids_are_unique_and_lines_fit() {
        let s = Story::embedded();
        let mut ids: Vec<&str> = s.dlg.scenes.iter().map(|x| x.id.as_str()).collect();
        ids.sort();
        let n = ids.len();
        ids.dedup();
        assert_eq!(n, ids.len());
        for sc in &s.dlg.scenes {
            for (_, t) in sc.lines.iter().chain(sc.choices.iter().flat_map(|c| c.reply.iter())) {
                assert!(t.chars().count() < 330, "{}: line too long", sc.id);
            }
        }
    }
}
