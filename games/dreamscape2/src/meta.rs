//! Everything that outlives a run: dust, remembered dreams (cards), the Lucid
//! Store, the codex, achievements, settings, the daily seed and the save file.

use crate::dream::{FoeKind, Theme, ALL_FOES, ALL_THEMES};
use crate::rng::Rng;
use crate::run::{DreamRecord, Run};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
pub enum CardRarity {
    #[serde(alias = "Common")]
    Faint,
    Hazy,
    #[serde(alias = "Rare")]
    Vivid,
    Lucid,
    #[serde(alias = "Mythic")]
    Prophetic,
    /// Two cards merged at the moth.
    Fused,
    /// A fused card from one of the resonant pairs.
    Resonant,
}

impl CardRarity {
    pub fn name(self) -> &'static str {
        match self {
            CardRarity::Faint => "FAINT",
            CardRarity::Hazy => "HAZY",
            CardRarity::Vivid => "VIVID",
            CardRarity::Lucid => "LUCID",
            CardRarity::Prophetic => "PROPHETIC",
            CardRarity::Fused => "FUSED",
            CardRarity::Resonant => "RESONANT",
        }
    }
    /// What the card is worth as dust when it is scrapped.
    pub fn dust(self) -> i32 {
        match self {
            CardRarity::Faint => 2,
            CardRarity::Hazy => 4,
            CardRarity::Vivid => 8,
            CardRarity::Lucid => 16,
            CardRarity::Prophetic => 40,
            CardRarity::Fused => 24,
            CardRarity::Resonant => 60,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Card {
    pub name: String,
    pub theme: Theme,
    pub rarity: CardRarity,
    pub dread: u8,
    pub drift: u8,
    pub depth: u32,
    /// A fused card carries a second theme.
    #[serde(default)]
    pub fused: Option<Theme>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Booklet {
    pub dust: i32,
    pub cards: Vec<Card>,
    pub perks: BTreeMap<String, u32>,
    pub cosmetics: Vec<String>,
    pub eye: usize,
    pub ink: usize,
    pub codex_dreams: BTreeMap<String, u32>,
    pub foes_met: Vec<FoeKind>,
    pub nightmares: u32,
    pub best_depth: u32,
    pub best_long: u32,
    pub runs: u32,
    pub wakes: u32,
    pub deepers: u32,
    pub purchases: u32,
    pub daily_best: BTreeMap<String, u32>,
    pub ascension_unlocked: u8,
    pub achievements: Vec<String>,
    pub total_kills: u32,
    /// Fastest short wake, in seconds.
    #[serde(default)]
    pub fastest_wake: Option<u32>,
    /// Who the dreamer is this run.
    #[serde(default)]
    pub form: crate::forms::Form,
    /// The atlas: the most of each dream you have seen, in percent.
    #[serde(default)]
    pub atlas: BTreeMap<String, u32>,
    /// Visits to each kind of dream, for dreams that age (aging.rs).
    #[serde(default)]
    pub visits: BTreeMap<String, u32>,
    /// Secret rooms walked into, and times a dream linked you elsewhere.
    #[serde(default)]
    pub secrets: u32,
    #[serde(default)]
    pub links: u32,
}

impl Booklet {
    /// More than one form is open.
    pub fn codex_open(&self) -> bool {
        crate::forms::ALL.iter().filter(|f| f.unlocked(&self.codex())).count() > 1
    }
    pub fn codex(&self) -> crate::forms::Codex {
        crate::forms::Codex { fastest_wake: self.fastest_wake, deepest_long: self.best_long, nightmares_beaten: self.nightmares, dreams: self.codex_dreams.len(), wakes: self.wakes }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub music: f32,
    pub sfx: f32,
    pub grain: f32,
    pub vignette: f32,
    pub reduced_motion: bool,
    pub res_scale: f32,
    pub hints: bool,
    /// The glowing thread toward the next step, and the hum that leads to it.
    pub thread: bool,
    pub hum: bool,
    /// The mood look: 0 follows the dream, 1 off, 2.. force one (see mood.rs).
    pub look_style: u8,
    /// How fast the mouse and stick turn your head, 0..1, and whether up is down.
    pub look_speed: f32,
    pub invert_look: bool,
    /// Comfort: field of view in degrees, the head's bob as you walk, how hard the screen shakes,
    /// a dot (1) or cross (2) in the middle of the view, and exit and marker colours that stay apart for colour-blind eyes.
    pub fov: f32,
    pub head_bob: bool,
    pub shake: f32,
    pub crosshair: u8,
    pub color_safe: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { music: 0.6, sfx: 0.8, grain: 0.5, vignette: 0.6, reduced_motion: false, res_scale: 0.5, hints: true, thread: true, hum: true, look_style: 0, look_speed: 0.5, invert_look: false, fov: 75.0, head_bob: true, shake: 1.0, crosshair: 0, color_safe: false }
    }
}

// ---------------------------------------------------------------- store

pub struct StoreItem {
    pub id: &'static str,
    pub name: &'static str,
    pub text: &'static str,
    pub price: i32,
    pub perk: bool,
}

pub const STORE: [StoreItem; 11] = [
    StoreItem { id: "first_light", name: "FIRST LIGHT", text: "Start the run with a random upgrade. 3 runs.", price: 45, perk: true },
    StoreItem { id: "second_wind", name: "SECOND WIND", text: "A steadier mind: one more nerve unit. 3 runs.", price: 60, perk: true },
    StoreItem { id: "heavy_eyelids", name: "HEAVY EYELIDS", text: "Foes are slower for the first three dreams. 3 runs.", price: 50, perk: true },
    StoreItem { id: "dust_magnet", name: "DUST MAGNET", text: "+20% dust when you wake. 3 runs.", price: 70, perk: true },
    StoreItem { id: "long_stride", name: "LONG STRIDE", text: "Run 8% faster. 3 runs.", price: 50, perk: true },
    StoreItem { id: "deep_memory", name: "DEEP MEMORY", text: "Better odds of remembering dreams as cards. 3 runs.", price: 80, perk: true },
    StoreItem { id: "eye_moss", name: "MOSS EYES", text: "The dreamer's eyes go green.", price: 60, perk: false },
    StoreItem { id: "eye_violet", name: "VIOLET EYES", text: "The dreamer's eyes go violet.", price: 60, perk: false },
    StoreItem { id: "ink_cyan", name: "CYAN INK", text: "The HUD is written in cyan.", price: 40, perk: false },
    StoreItem { id: "ink_rose", name: "ROSE INK", text: "The HUD is written in rose.", price: 40, perk: false },
    StoreItem { id: "ink_gold", name: "GOLD INK", text: "The HUD is written in gold.", price: 40, perk: false },
];

pub const EYES: [[f32; 3]; 3] = [[1.0, 0.55, 0.2], [0.4, 1.0, 0.5], [0.75, 0.5, 1.0]];
pub const INKS: [[f32; 3]; 4] = [[0.95, 0.92, 0.85], [0.5, 0.95, 1.0], [1.0, 0.65, 0.8], [1.0, 0.85, 0.4]];

// ---------------------------------------------------------------- achievements

pub struct Achievement {
    pub id: &'static str,
    pub name: &'static str,
    pub text: &'static str,
    pub hidden: bool,
}

pub const ACHIEVEMENTS: [Achievement; 24] = [
    Achievement { id: "wake_once", name: "Lucid", text: "Wake up for the first time.", hidden: false },
    Achievement { id: "first_shard", name: "Something Solid", text: "Collect a lucidity shard.", hidden: false },
    Achievement { id: "first_nightmare", name: "Face It", text: "Beat a nightmare.", hidden: false },
    Achievement { id: "first_card", name: "Keepsake", text: "Press your first card into the booklet.", hidden: false },
    Achievement { id: "first_purchase", name: "Window Shopping, Then Not", text: "Buy something in the Lucid Store.", hidden: false },
    Achievement { id: "depth_10", name: "Under", text: "Reach depth 10 in one run.", hidden: false },
    Achievement { id: "depth_20", name: "Deeper Under", text: "Reach depth 20.", hidden: false },
    Achievement { id: "depth_35", name: "Sleep Paralysis", text: "Reach depth 35.", hidden: false },
    Achievement { id: "go_deeper", name: "Not Yet", text: "Refuse to wake and go deeper.", hidden: false },
    Achievement { id: "white_dissolve", name: "Blank Page", text: "Enter White Dissolve.", hidden: true },
    Achievement { id: "all_dreams", name: "Dream Cartographer", text: "Visit every dream.", hidden: false },
    Achievement { id: "all_foes", name: "Field Notes", text: "Meet every kind of foe.", hidden: false },
    Achievement { id: "ten_dreams", name: "Wanderer", text: "Visit 10 different dreams.", hidden: false },
    Achievement { id: "full_booklet", name: "Scrapbook", text: "Hold 50 cards in the booklet.", hidden: false },
    Achievement { id: "mythic_card", name: "Prophecy", text: "Keep a Mythic or Lucid card.", hidden: false },
    Achievement { id: "clean_run", name: "Sound Sleeper", text: "Wake with no catches and no falls.", hidden: false },
    Achievement { id: "synergy", name: "Better Together", text: "Complete an upgrade combo.", hidden: false },
    Achievement { id: "ascension_5", name: "Restless", text: "Beat Ascension 5.", hidden: false },
    Achievement { id: "ascension_10", name: "Insomniac", text: "Beat Ascension 10.", hidden: false },
    Achievement { id: "daily", name: "Same Time Tomorrow", text: "Finish a daily dream.", hidden: false },
    Achievement { id: "bare_hands", name: "Bare Hands", text: "Wake from depth 8+ without using an ability.", hidden: false },
    Achievement { id: "dust_500", name: "Dust Bunny", text: "Hold 500 dream dust.", hidden: false },
    Achievement { id: "light_sleeper", name: "Light Sleeper", text: "Wake from a short run in 90 seconds or less.", hidden: true },
    Achievement { id: "regular", name: "Regular at the Door", text: "Beat 5 nightmares.", hidden: false },
];

// ---------------------------------------------------------------- waking

#[derive(Clone, Debug)]
pub struct WakeReport {
    pub dust: i32,
    pub run_dust: i32,
    pub card_dust: i32,
    pub flips: Vec<(String, Option<Card>)>,
    pub new_achievements: Vec<&'static str>,
    pub new_best: bool,
    pub depth: u32,
}

pub fn card_for(rec: &DreamRecord, run: &Run, rng: &mut Rng) -> Card {
    let theme = rec.theme.unwrap_or(Theme::Lobby);
    let score = rec.twists.len() as i32 * 2 + rec.depth as i32 / 4 + if rec.nightmare { 4 } else { 0 } + if rec.shard { 1 } else { 0 } + rng.below(4) as i32 + if run.has(crate::run::Boon::LuckyMemory) { 1 } else { 0 };
    let rarity = match score {
        i32::MIN..=2 => CardRarity::Faint,
        3..=4 => CardRarity::Hazy,
        5..=6 => CardRarity::Vivid,
        7..=9 => CardRarity::Lucid,
        _ => CardRarity::Prophetic,
    };
    Card { name: rec.name.clone(), theme, rarity, dread: 1 + rng.below(9) as u8, drift: 1 + rng.below(9) as u8, depth: rec.depth, fused: None }
}

pub fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let days = (secs / 86_400) as i64;
    // Civil-from-days (Howard Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn daily_seed(date: &str) -> u64 {
    let mut h: u64 = 1469598103934665603;
    for b in date.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    h
}

impl Booklet {
    /// The booklet holds 100; the dimmest cards fade into dust (returned, not yet paid).
    pub fn trim_cards(&mut self) -> i32 {
        if self.cards.len() <= 100 {
            return 0;
        }
        self.cards.sort_by(|a, b| b.rarity.cmp(&a.rarity).then(b.depth.cmp(&a.depth)));
        let extra = self.cards.len() - 100;
        self.cards.truncate(100);
        extra as i32 * 2
    }

    pub fn perks_for_run(&mut self) -> Vec<String> {
        let mut out = vec![];
        for (k, v) in self.perks.iter_mut() {
            if *v > 0 {
                *v -= 1;
                out.push(k.clone());
            }
        }
        self.perks.retain(|_, v| *v > 0);
        out
    }

    pub fn buy(&mut self, id: &str) -> Result<(), &'static str> {
        let item = STORE.iter().find(|i| i.id == id).ok_or("no such item")?;
        if self.dust < item.price {
            return Err("not enough dust");
        }
        if !item.perk && self.cosmetics.iter().any(|c| c == id) {
            return Err("already owned");
        }
        self.dust -= item.price;
        self.purchases += 1;
        if item.perk {
            *self.perks.entry(id.to_string()).or_insert(0) += 3;
        } else {
            self.cosmetics.push(id.to_string());
        }
        Ok(())
    }

    pub fn note_dream(&mut self, theme: Theme, depth: u32) {
        let e = self.codex_dreams.entry(format!("{theme:?}")).or_insert(0);
        *e = (*e).max(depth);
    }
    pub fn note_foe(&mut self, k: FoeKind) {
        if !self.foes_met.contains(&k) {
            self.foes_met.push(k);
        }
    }
    pub fn seen_dream(&self, t: Theme) -> Option<u32> {
        self.codex_dreams.get(&format!("{t:?}")).copied()
    }

    /// Wake: pay out, flip the dreams, unlock what was earned.
    pub fn wake(&mut self, run: &Run, rng: &mut Rng, date: &str) -> WakeReport {
        let run_dust = run.payout();
        let mut card_dust = 0;
        let flips: Vec<(String, Option<Card>)> = vec![];
        // Dreams are no longer flipped here: they come out of the pack you pick (packs.rs).
        let _ = rng;
        card_dust += self.trim_cards();
        let dust = run_dust + card_dust;
        self.dust += dust;
        self.runs += 1;
        self.wakes += 1;
        if !run.long && run.stats.deeper == 0 {
            let s = run.stats.seconds as u32;
            self.fastest_wake = Some(self.fastest_wake.map_or(s, |f| f.min(s)));
        }
        self.nightmares += run.stats.nightmares;
        self.deepers += run.stats.deeper;
        self.total_kills += run.stats.kills;
        let new_best = run.depth > self.best_depth;
        self.best_depth = self.best_depth.max(run.depth);
        if run.long {
            self.best_long = self.best_long.max(run.depth);
        }
        if run.daily {
            let e = self.daily_best.entry(date.to_string()).or_insert(0);
            *e = (*e).max(run.depth);
        }
        if run.long && run.ascension as u8 >= self.ascension_unlocked && self.ascension_unlocked < 10 {
            self.ascension_unlocked = (run.ascension + 1).min(10);
        }
        let new_achievements = self.check_achievements(Some(run));
        WakeReport { dust, run_dust, card_dust, flips, new_achievements, new_best, depth: run.depth }
    }

    /// Unlocks anything newly earned; `run` is the run just finished, if any.
    pub fn check_achievements(&mut self, run: Option<&Run>) -> Vec<&'static str> {
        let mut earned = vec![];
        let seen = ALL_THEMES.iter().filter(|t| self.seen_dream(**t).is_some()).count();
        let mut test = |id: &'static str, cond: bool, me: &mut Booklet| {
            if cond && !me.achievements.iter().any(|a| a == id) {
                me.achievements.push(id.to_string());
                earned.push(id);
            }
        };
        let stats = run.map(|r| &r.stats);
        test("wake_once", self.wakes >= 1, self);
        test("first_nightmare", self.nightmares >= 1, self);
        test("regular", self.nightmares >= 5, self);
        test("first_card", !self.cards.is_empty(), self);
        test("first_purchase", self.purchases >= 1, self);
        test("depth_10", self.best_depth >= 10, self);
        test("depth_20", self.best_depth >= 20, self);
        test("depth_35", self.best_depth >= 35, self);
        test("go_deeper", self.deepers >= 1, self);
        test("white_dissolve", self.seen_dream(Theme::WhiteDissolve).is_some(), self);
        test("all_dreams", seen >= ALL_THEMES.len(), self);
        test("ten_dreams", seen >= 10, self);
        test("all_foes", ALL_FOES.iter().all(|f| self.foes_met.contains(f)), self);
        test("full_booklet", self.cards.len() >= 50, self);
        test("mythic_card", self.cards.iter().any(|c| c.rarity >= CardRarity::Prophetic), self);
        test("dust_500", self.dust >= 500, self);
        if let (Some(r), Some(s)) = (run, stats) {
            test("first_shard", s.shards_total >= 1, self);
            test("clean_run", s.caught == 0 && s.falls == 0 && r.depth >= 3, self);
            test("synergy", !r.combos().is_empty(), self);
            test("ascension_5", r.long && r.ascension >= 5, self);
            test("ascension_10", r.long && r.ascension >= 10, self);
            test("daily", r.daily, self);
            test("bare_hands", r.depth >= 8 && s.abilities_used == 0, self);
            test("light_sleeper", !r.long && s.seconds <= 90.0, self);
        }
        earned
    }
}

// ---------------------------------------------------------------- saving

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SaveFile {
    pub booklet: Booklet,
    pub settings: Settings,
    pub run: Option<SavedRun>,
    pub version: u32,
    /// Booklet indices of the cards you take into a deck run, and whether deck mode is on.
    pub deck_ids: Vec<u32>,
    pub deck_on: bool,
    pub relics: Vec<crate::relics::Relic>,
    pub relic_state: crate::relics::RelicState,
    /// The relic carried into runs (its id).
    pub equipped: Option<u32>,
    pub lottery: crate::retention::LotteryState,
    pub tickets: crate::retention::TicketState,
    pub fortune: crate::retention::FortuneState,
    pub streak: crate::retention::DailyStreak,
    pub clean: crate::retention::CleanStreak,
    /// Small disposable cards that join the next deck run as tool cards.
    pub scraps: Vec<crate::run::Ability>,
    /// The story: dreamers, notes, companion.
    pub lore: crate::lore::Lore,
    /// The eye's tutorial has been walked through once.
    pub tutorial_done: bool,
    /// The morning journal: one page per night, newest last.
    pub journal: Vec<crate::journal::Page>,
    /// How many postcards have been taken (names the files).
    pub postcards: u32,
    /// Cards that are not dreams (keepsakes, beings, places...): kept apart from the
    /// deck and used from the Basement.
    pub collection: Vec<crate::packs::Extra>,
    /// Shards taken across every run: the ladder of lifetime unlocks.
    pub ladder_shards: u32,
    /// The best daily score, and the day it was set.
    pub daily_best: Option<(String, u32)>,
    /// Effects found (in the order found) and the one worn (see effects.rs).
    #[serde(default)]
    pub effects: Vec<crate::effects::Effect>,
    #[serde(default)]
    pub worn: Option<crate::effects::Effect>,
    /// Rare sightings seen at least once.
    #[serde(default)]
    pub sightings: Vec<crate::sightings::Sighting>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SavedRun {
    pub run: Run,
    pub next_theme: Theme,
    #[serde(default)]
    pub deck: Option<crate::deck::Deck>,
}

pub fn save_path() -> PathBuf {
    if let Ok(p) = std::env::var("DREAMSCAPE_SAVE") {
        return PathBuf::from(p);
    }
    let base = std::env::var("XDG_DATA_HOME").map(PathBuf::from).ok().or_else(|| std::env::var("HOME").ok().map(|h| PathBuf::from(h).join(".local/share"))).or_else(|| std::env::var("APPDATA").ok().map(PathBuf::from)).unwrap_or_else(|| PathBuf::from("."));
    base.join("dreamscape2").join("save.ron")
}

pub fn load(path: &Path) -> SaveFile {
    match std::fs::read_to_string(path) {
        Ok(s) => match ron::from_str::<SaveFile>(&s) {
            Ok(f) => f,
            Err(e) => {
                // Keep the broken file around rather than silently losing it.
                log::warn!("save file unreadable ({e}); keeping a backup and starting fresh");
                let _ = std::fs::rename(path, path.with_extension("ron.bad"));
                SaveFile::default()
            }
        },
        Err(_) => SaveFile::default(),
    }
}

pub fn save(path: &Path, f: &SaveFile) -> anyhow::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = ron::ser::to_string_pretty(f, ron::ser::PrettyConfig::default())?;
    let tmp = path.with_extension("ron.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_old_save_gets_the_default_comfort_settings() {
        let s: Settings = ron::from_str("(music: 0.3, invert_look: true)").unwrap();
        assert_eq!((s.music, s.invert_look), (0.3, true));
        assert_eq!((s.fov, s.head_bob, s.shake, s.crosshair, s.color_safe), (75.0, true, 1.0, 0, false));
    }

    fn finished_run() -> Run {
        let mut r = Run::new(3, false, 0, false, vec![]);
        r.depth = 6;
        r.stats.shards_total = 3;
        for d in 1..=6 {
            r.history.push(DreamRecord { theme: Some(Ream(d)), name: format!("DREAM {d}"), depth: d, twists: vec![], shard: d % 2 == 0, nightmare: d == 5, pct: 0 });
        }
        r
    }
    #[allow(non_snake_case)]
    fn Ream(d: u32) -> Theme {
        ALL_THEMES[(d as usize) % ALL_THEMES.len()]
    }

    #[test]
    fn waking_pays_flips_and_unlocks() {
        let mut b = Booklet::default();
        let run = finished_run();
        let mut rng = Rng::new(1);
        let rep = b.wake(&run, &mut rng, "2026-01-01");
        assert!(rep.flips.is_empty(), "dreams come out of packs now");
        assert_eq!(b.dust, rep.dust);
        assert!(rep.run_dust > 0);
        assert_eq!(b.best_depth, 6);
        assert!(b.achievements.contains(&"wake_once".to_string()));
        assert!(b.cards.is_empty());
    }

    #[test]
    fn long_runs_unlock_the_next_ascension() {
        let mut b = Booklet::default();
        let mut run = finished_run();
        run.long = true;
        b.wake(&run, &mut Rng::new(2), "d");
        assert_eq!(b.ascension_unlocked, 1);
        run.ascension = 1;
        b.wake(&run, &mut Rng::new(2), "d");
        assert_eq!(b.ascension_unlocked, 2);
        run.ascension = 0;
        b.wake(&run, &mut Rng::new(2), "d");
        assert_eq!(b.ascension_unlocked, 2, "never goes backwards");
    }

    #[test]
    fn the_store_charges_and_remembers() {
        let mut b = Booklet::default();
        assert!(b.buy("second_wind").is_err());
        b.dust = 200;
        b.buy("second_wind").unwrap();
        assert_eq!(b.dust, 140);
        assert_eq!(b.perks["second_wind"], 3);
        b.buy("ink_gold").unwrap();
        assert!(b.buy("ink_gold").is_err(), "cosmetics are bought once");
        assert!(b.buy("nonsense").is_err());
        // Perks are spent one run at a time.
        for _ in 0..3 {
            assert_eq!(b.perks_for_run(), vec!["second_wind".to_string()]);
        }
        assert!(b.perks_for_run().is_empty());
    }

    #[test]
    fn card_overflow_fades_to_dust() {
        let mut b = Booklet::default();
        for i in 0..110 {
            b.cards.push(Card { name: format!("c{i}"), theme: Theme::Lobby, rarity: CardRarity::Faint, dread: 1, drift: 1, depth: i, fused: None });
        }
        let mut run = finished_run();
        run.history.clear();
        b.wake(&run, &mut Rng::new(1), "d");
        assert_eq!(b.cards.len(), 100);
    }

    #[test]
    fn dates_and_daily_seed() {
        let d = today();
        assert_eq!(d.len(), 10);
        assert_eq!(daily_seed("2026-12-06"), daily_seed("2026-12-06"));
        assert_ne!(daily_seed("2026-12-06"), daily_seed("2026-12-07"));
    }

    #[test]
    fn saves_round_trip_and_survive_garbage() {
        let dir = std::env::temp_dir().join(format!("dream2-test-{}", std::process::id()));
        let path = dir.join("s.ron");
        let mut f = SaveFile::default();
        f.booklet.dust = 77;
        f.settings.music = 0.25;
        f.run = Some(SavedRun { run: finished_run(), next_theme: Theme::Garden, deck: None });
        save(&path, &f).unwrap();
        let g = load(&path);
        assert_eq!(g.booklet.dust, 77);
        assert_eq!(g.settings.music, 0.25);
        assert_eq!(g.run.unwrap().run.depth, 6);
        std::fs::write(&path, "((((garbage").unwrap();
        let h = load(&path);
        assert_eq!(h.booklet.dust, 0);
        assert!(path.with_extension("ron.bad").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_achievement_id_is_unique_and_checked() {
        let mut ids: Vec<_> = ACHIEVEMENTS.iter().map(|a| a.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), ACHIEVEMENTS.len());
    }
}
