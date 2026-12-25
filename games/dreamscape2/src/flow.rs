//! The run's state machine: which screen, what happens between dreams, what
//! waking does. No GL; the autopilot drives it in tests exactly like a player.

use crate::dream::*;
use crate::meta::*;
use crate::rng::Rng;
use crate::run::*;
use crate::sim::*;
use dust_engine::glam::Vec3;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Title,
    Playing,
    Pick,
    Moth,
    Event,
    WakeDoor,
    Summary,
    Cards,
    Store,
    Codex,
    Booklet,
    Achievements,
    Settings,
    Pause,
    Help,
    Loadout,
    Code,
    Memories,
    Ending,
    /// Reading a note found in a dream.
    Note,
    /// A short sepia sweep through the place a note lay, before it is read.
    Flashback,
    /// The morning journal page, writing itself.
    Journal,
    /// Photo mode: the dream stilled, the camera yours.
    Photo,
    /// The last conversation, with the shadow, before the ending.
    Shadow,
    /// A conversation with another dreamer met in their dream.
    Meet,
    /// Waking: the sealed packs on the bedside table, pick one.
    Packs,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sfx {
    Sim(Ev),
    Select,
    Confirm,
    Back,
    Wake,
    CardFlip,
    Buy,
    Deny,
    Pick,
    Descend,
}

/// The card that fades across the dream when the night moves into a new stage of sleep.
#[derive(Clone, Copy, Debug)]
pub struct StageCard {
    pub stage: crate::sleep::Stage,
    pub left: f32,
}
pub const STAGE_CARD_SECS: f32 = 4.5;

#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
    pub sub: String,
    pub left: f32,
    pub total: f32,
}

pub struct Flow {
    pub save: SaveFile,
    pub path: Option<PathBuf>,
    pub screen: Screen,
    pub run: Option<Run>,
    pub sim: Option<Sim>,
    pub picks: Vec<Pick>,
    pub moth_stock: Vec<(Pick, i32)>,
    pub moth_rerolls: u32,
    pub moth_line: usize,
    pub picks_after_nightmare: bool,
    pub cursor: usize,
    pub event: Option<usize>,
    pub report: Option<WakeReport>,
    pub reveal: usize,
    pub toasts: Vec<Toast>,
    pub sfx: Vec<Sfx>,
    pub twists: Vec<Twist>,
    pub next_theme: Theme,
    pub rng: Rng,
    pub date: String,
    pub title_long: bool,
    pub title_asc: u8,
    pub title_daily: bool,
    pub settings_cursor: usize,
    pub store_cursor: usize,
    pub page: usize,
    pub dream_clock: f32,
    /// TAB held: show the full objective list.
    pub show_list: bool,
    pub screen_t: f32,
    pub quit: bool,
    pub notices: Vec<String>,
    pub seen_help: Vec<FoeKind>,
    pub prev: Screen,
    pub debug_theme: Option<Theme>,
    pub debug_depth: Option<u32>,
    /// The deck and its hand, when this run is a deck run.
    pub deck: Option<crate::deck::Deck>,
    pub hand_rank: crate::cards::HandRank,
    /// The eye's tutorial, until a new dreamer has done every step once.
    pub tutorial: Option<crate::tutorial::Tutorial>,
    pub loadout_cursor: usize,
    pub store_tab: usize,
    pub store_theme: usize,
    pub code_buf: String,
    pub code_msg: String,
    /// The code of the run that just ended.
    pub last_code: Option<String>,
    /// The note just found: (title, body).
    pub note_found: Option<(String, String)>,
    /// The note on screen, and the chapter title fading across the dream.
    pub reading: Option<crate::story::Reading>,
    pub chapter: Option<crate::story::Chapter>,
    /// The stage of sleep last announced, and its card fading across the dream.
    pub last_stage: Option<crate::sleep::Stage>,
    pub stage_card: Option<StageCard>,
    /// Reading your twelfth note means the dream ends in the ending.
    pub note_ending: bool,
    /// What the note's reader is told once they put it away.
    pub after_note: Vec<(String, String)>,
    pub memory_dreamer: u32,
    /// The journal page on view (index into the save's pages), and the one just written.
    pub journal_page: usize,
    pub photo: crate::postcard::Photo,
    /// The run ended because lucidity ran out, not because you chose to wake.
    pub woke_early: bool,
    /// The dream you left to go down into the basement, if you went from a run.
    pub stash: Option<Sim>,
    /// The stairs down only work once you have stepped away from them.
    pub stairs_armed: bool,
    /// What you can touch in the basement right now.
    pub base_hint: Option<crate::basement::Pin>,
    /// The basement's music box: standing at it, and the dream whose music it plays (None: silent).
    pub box_near: bool,
    pub music_box: Option<Theme>,
    /// The dream the exit you took leads to.
    pub chosen_next: Option<Theme>,
    /// The last dream's rating: (letter, dust).
    pub last_rating: Option<(&'static str, i32)>,
    /// The eye's one-off hint (the calm key, the shadow...) and how long it stays up.
    pub eye_hint: Option<(String, f32)>,
    /// A soft hint was given in this dream (hints.rs).
    pub hinted: bool,
    /// The talk with the shadow, when it is on.
    pub shadow_talk: Option<ShadowTalk>,
    /// The talk with another dreamer, when it is on.
    pub meet_talk: Option<MeetTalk>,
    /// Debug (screenshots): pretend the save's place is this one.
    pub debug_place: Option<usize>,
    /// The sealed packs offered on waking, the cards of the one opened, and the
    /// night they came from (its dreams decide what is remembered).
    pub offers: Vec<crate::packs::Pack>,
    pub opened: Vec<crate::packs::PackCard>,
    pub waking_run: Option<Run>,
    /// The opening was skipped to the end (ENTER while it played).
    pub opening_skip: bool,
    /// Debug (screenshots): hold the opening at this many seconds.
    pub debug_open_t: Option<f32>,
    /// The kind of dream behind the door you took.
    pub next_door: crate::route::Door,
    /// The pick on screen came from taking the shard; the dream goes on after it.
    pub picks_mid: bool,
    /// The dream has started to fray, and you have been told.
    pub fray_told: bool,
    /// The last night's score, and whether it was a daily best.
    pub last_score: Option<(u32, bool)>,
}

/// The last conversation: the dust-engine dialogue runner over a story built from you.
pub struct ShadowTalk {
    pub story: dust_engine::dialogue::Story,
    pub flags: dust_engine::dialogue::Flags,
    pub runner: dust_engine::dialogue::Runner,
    /// Which of `lore::SHADOW_BEATS` is playing.
    pub beat: usize,
    /// The dream already ended (you walked out first); only the ending is left.
    pub dream_over: bool,
}

/// A conversation with another dreamer: the same dialogue runner, over a story built from them.
pub struct MeetTalk {
    pub id: u32,
    pub name: String,
    pub glow: [f32; 3],
    pub story: dust_engine::dialogue::Story,
    pub flags: dust_engine::dialogue::Flags,
    pub runner: dust_engine::dialogue::Runner,
    pub beats: Vec<&'static str>,
    pub beat: usize,
    pub fav: crate::meet::Fav,
    /// Notes of theirs you had read when it began.
    pub notes: u32,
}

impl Flow {
    pub fn new(path: Option<PathBuf>) -> Flow {
        let mut save = path.as_deref().map(load).unwrap_or_default();
        if save.lore.save_seed == 0 {
            save.lore.save_seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64 | 1).unwrap_or(0x5EED);
        }
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
        Flow {
            title_asc: 0, save, path, screen: Screen::Title, run: None, sim: None, picks: vec![], moth_stock: vec![], moth_rerolls: 0, moth_line: 0, picks_after_nightmare: false, cursor: 0,
            event: None, report: None, reveal: 0, toasts: vec![], sfx: vec![], twists: vec![], next_theme: Theme::Lobby, rng: Rng::new(t),
            date: today(), title_long: false, title_daily: false, settings_cursor: 0, store_cursor: 0, page: 0, dream_clock: 0.0, show_list: false,
            screen_t: 0.0, quit: false, notices: vec![], seen_help: vec![], prev: Screen::Title, debug_theme: None, debug_depth: None, deck: None, hand_rank: crate::cards::HandRank::None, tutorial: None, loadout_cursor: 0, store_tab: 0, store_theme: 0, code_buf: String::new(), code_msg: String::new(), last_code: None, note_found: None, reading: None, chapter: None, last_stage: None, stage_card: None, note_ending: false, after_note: vec![], memory_dreamer: 0, journal_page: 0, photo: Default::default(), woke_early: false, stash: None, stairs_armed: false, base_hint: None, box_near: false, music_box: None,
            chosen_next: None, last_rating: None, eye_hint: None, hinted: false, shadow_talk: None, meet_talk: None, debug_place: None,
            offers: vec![], opened: vec![], waking_run: None, opening_skip: false, debug_open_t: None,
            next_door: Default::default(), picks_mid: false, fray_told: false, last_score: None,
        }
    }

    pub fn set_screen(&mut self, s: Screen) {
        if self.screen != s {
            self.prev = self.screen;
            self.screen = s;
            self.screen_t = 0.0;
            self.cursor = 0;
        }
    }

    pub fn persist(&mut self) {
        if let Some(p) = self.path.clone() {
            if let Err(e) = save(&p, &self.save) {
                log::warn!("could not save: {e}");
            }
        }
    }

    pub fn toast(&mut self, text: impl Into<String>, sub: impl Into<String>, secs: f32) {
        // Banners are brief: they say it and get out of the way.
        let secs = (secs * 0.65).max(1.2);
        self.toasts.push(Toast { text: text.into(), sub: sub.into(), left: secs, total: secs });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn can_continue(&self) -> bool {
        self.save.run.is_some()
    }

    // ------------------------------------------------------------ runs

    pub fn start_run(&mut self, long: bool, asc: u8, daily: bool, seed: Option<u64>) {
        let seed = seed.unwrap_or_else(|| if daily { daily_seed(&self.date) } else { self.rng.next_u64() });
        let perks = self.save.booklet.perks_for_run();
        let mut run = Run::new(seed, long, asc.min(self.save.booklet.ascension_unlocked), daily, perks);
        if !self.save.tutorial_done && self.save.settings.hints && self.tutorial.is_none() {
            self.tutorial = Some(crate::tutorial::Tutorial::default());
        }
        if run.perks.iter().any(|p| p == "first_light") {
            let mut r = Rng::new(seed);
            run.take(Pick::Boon(*r.pick(&COMMON_BOONS)));
        }
        // Who you are this run.
        let form = self.save.booklet.form;
        if form.unlocked(&self.save.booklet.codex()) {
            run.form = form;
            if let Some(a) = form.start_ability() {
                run.abilities[0] = Some(a);
            }
        }
        // A collected dreamer rides along.
        if let Some(id) = self.save.lore.companion() {
            let w = crate::lore::dreamer(self.save.lore.save_seed, id).weight;
            run.burden = Some(w);
            let b = crate::lore::companion_boon(w);
            run.take(Pick::Boon(b));
            run.take(Pick::Boon(b));
        }
        // The relic you carry, and the day you came back.
        if let Some(rel) = self.save.equipped_relic().cloned() {
            run.relic_fx = rel.effect;
            let (reach, dmg) = rel.strike_mods();
            run.relic_reach = reach;
            run.relic_dmg = dmg;
            run.rerolls += rel.effect.free_rerolls;
            run.shards = rel.effect.start_shards.min(run.need.saturating_sub(1));
        }
        let day = crate::shop::day_number(&self.date);
        match self.save.streak.visit(day) {
            crate::retention::StreakEvent::Continued { streak } | crate::retention::StreakEvent::Rested { streak } if streak > 1 => {
                self.toast(format!("{streak} DAYS IN A ROW"), "Welcome back.", 3.0);
            }
            _ => {}
        }
        self.deck = None;
        if self.save.deck_on {
            let ids = self.deck_card_ids();
            if crate::deck::valid(ids.len(), self.save.booklet.cards.len()) && !ids.is_empty() {
                // Each card's passive comes along, once.
                for &id in &ids {
                    if let Some(c) = self.save.booklet.cards.get(id as usize) {
                        let b = crate::cards::power(c.theme).passive;
                        if !run.boons.contains(&b) {
                            run.take(Pick::Boon(b));
                        }
                    }
                }
                let mut deck = crate::deck::Deck::new(&ids, seed);
                // Scraps come along as tool cards and are used up.
                for a in std::mem::take(&mut self.save.scraps) {
                    deck.insert_shuffled(crate::deck::tool_id(a));
                }
                self.deck = Some(deck);
            }
        }
        // The ladder: what every shard you ever took has earned.
        run.ladder = self.save.ladder_shards;
        crate::route::apply_ladder(&mut run, self.save.ladder_shards);
        if let Some(d) = std::env::var("DREAMSCAPE_DOOR").ok() {
            self.next_door = door_named(&d);
        } else {
            self.next_door = crate::route::Door::Plain;
        }
        run.nerve = run.nerve_max();
        self.save.run = None;
        self.next_theme = self.debug_theme.unwrap_or(Theme::Lobby);
        if let Some(d) = self.debug_depth {
            run.depth = d;
        }
        self.run = Some(run);
        self.enter_dream();
        self.persist();
    }

    /// Dream the dreams of a shared code.
    pub fn start_from_code(&mut self) -> bool {
        match crate::seedcode::decode(&self.code_buf) {
            Ok((seed, long)) => {
                self.code_msg.clear();
                self.start_run(long, 0, false, Some(seed));
                true
            }
            Err(e) => {
                self.code_msg = e.to_string();
                self.sfx.push(Sfx::Deny);
                false
            }
        }
    }

    /// The shareable code of the run in hand.
    pub fn run_code(&self) -> Option<String> {
        self.run.as_ref().map(|r| crate::seedcode::encode(r.seed, r.long))
    }

    pub fn continue_run(&mut self) {
        if let Some(s) = self.save.run.clone() {
            self.next_theme = s.next_theme;
            self.run = Some(s.run);
            self.deck = s.deck;
            self.enter_dream();
        }
    }

    fn enter_dream(&mut self) {
        let run = self.run.as_mut().expect("a run");
        run.theme = self.next_theme;
        let depth = run.depth;
        let nightmare = Run::is_nightmare_depth(depth);
        let mut r = Rng::new(run.dream_seed() ^ 0xD1CE);
        // The dream that ends the story is the place itself.
        let pending = if nightmare { None } else { self.save.lore.pending(run.dream_seed(), depth) };
        let final_dream = matches!(pending, Some((0, k)) if k + 1 == crate::lore::notes_for(0));
        let mut twists = run.roll_twists(&mut r, depth);
        if final_dream {
            twists.clear();
        }
        let swarm = twists.contains(&Twist::Swarm);
        let mut dream = generate(run.theme, depth, run.dream_seed(), swarm, nightmare);
        // The dream chart leans the doors toward the mood of your last few nights (not in the shared daily dream).
        if !run.daily && !nightmare {
            if let Some(at) = crate::chart::recent(&self.save.journal) {
                crate::chart::steer(&mut dream.exits, run.theme, crate::chart::lean(at), run.dream_seed());
            }
        }
        let place_idx = self.debug_place.unwrap_or_else(|| crate::place::index_of_save(self.save.lore.save_seed));
        let your_place = &crate::place::INFOS[place_idx];
        let room = final_dream.then(|| crate::place::make_final(&mut dream, your_place));
        let mods = Mods::from_run(run, &twists);
        let nerve = run.nerve.clamp(1, mods.nerve_max);
        let mut sim = Sim::new(dream, mods, nerve, run.dream_seed(), run.long, depth / 5);
        // The door you came through decides what kind of dream this is.
        let door = if nightmare || final_dream { crate::route::Door::Plain } else { std::mem::take(&mut self.next_door) };
        run.door = door;
        run.picked_here = false;
        self.fray_told = false;
        crate::route::assign_doors(&mut sim.dream.exits, depth + 1, run.dream_seed());
        use crate::route::Door;
        match door {
            Door::Calm => {
                let mut k = 0;
                sim.foes.retain(|_| {
                    k += 1;
                    k % 2 == 0
                });
            }
            Door::Rest => {
                sim.p.lucid = crate::lucid::Lucid::new(1.0);
                run.nerve = run.nerve_max();
            }
            Door::Red => {
                let mut rr = Rng::new(run.dream_seed() ^ 0x2ED);
                run.banes.push(*rr.pick(&[Bane::Louder, Bane::Dim, Bane::Heavy, Bane::Thin]));
            }
            _ => {}
        }
        sim.add_guardians(door == Door::Hunt);
        sim.effect = self.save.worn.filter(|e| self.save.effects.contains(e));
        sim.gray_due = crate::gray::plan(run.dream_seed(), depth, nightmare);
        sim.sight_due = crate::sightings::plan(run.dream_seed(), nightmare);
        if let Some(d) = self.deck.as_mut() {
            d.draw_to_fill(crate::deck::HAND_SIZE);
            sim.mods.deck_mode = true;
        }
        // Bookkeeping.
        let theme = sim.dream.theme;
        let name = sim.dream.name.clone();
        let line = sim.dream.line.clone();
        run.history.push(DreamRecord { theme: Some(theme), name: name.clone(), depth, twists: twists.clone(), shard: false, nightmare, pct: 0 });
        for s in &sim.dream.spawns {
            self.save.booklet.note_foe(s.kind);
        }
        let discovered = self.save.booklet.seen_dream(theme).is_none() && !final_dream;
        self.save.booklet.note_dream(theme, depth);
        if !final_dream && !nightmare {
            let v = self.save.booklet.visits.entry(format!("{theme:?}")).or_insert(0);
            *v += 1;
            sim.visits = *v;
            let st = crate::aging::stage(*v);
            if crate::aging::stage(v.saturating_sub(1)) < st {
                if let Some(l) = crate::aging::line(st) {
                    let secs = 4.0 * 0.65;
                    self.toasts.push(Toast { text: "THIS DREAM HAS AGED".into(), sub: l.into(), left: secs, total: secs });
                }
            }
        }
        self.save.run = Some(SavedRun { run: run.clone(), next_theme: self.next_theme, deck: self.deck.clone() });
        self.twists = twists.clone();
        // A note waits in this dream, if one is due.
        self.note_ending = false;
        self.reading = None;
        self.chapter = None;
        self.stage_card = None;
        if run.depth <= 1 {
            self.last_stage = None;
        }
        let pending = if nightmare { None } else { self.save.lore.pending(run.dream_seed(), depth) };
        let room_made = room.is_some();
        let (act, save_seed, dseed) = (self.save.lore.act(), self.save.lore.save_seed, run.dream_seed());
        if let Some(room) = room {
            sim.turns.clear();
            sim.final_room = true;
            sim.shard_taken = true;
            sim.note_at = Some(room.note);
            sim.note_taken = false;
            sim.place_props = room.props;
            sim.place_coh = 1.0;
            sim.shadow = Some(crate::shadow::Shadow::standing(room.shadow, -std::f32::consts::FRAC_PI_2));
        } else {
            if pending.is_some() {
                sim.place_note();
            }
            // Now and then a sealed packet lies somewhere in the dream.
            let avoid: Vec<crate::dream::Pos> = sim.note_at.into_iter().collect();
            let hoard = self.run.as_ref().map_or(false, |r| r.door == crate::route::Door::Hoard);
            sim.packet_at = crate::packs::packet_spot(&sim.dream, &avoid, hoard || std::env::var("DREAMSCAPE_PACKET").is_ok());
            sim.packet_taken = false;
            // Now and then a dead end is walled off by a wall that is not there.
            {
                let mut avoid = avoid.clone();
                avoid.extend(sim.packet_at);
                sim.secret_at = crate::secret::spot(&sim.dream, &avoid);
            }
            // An effect hidden in the far corner of its own dream, until you have it.
            if let Some(e) = crate::effects::hidden_here(sim.dream.theme, &self.save.effects) {
                let mut avoid = avoid.clone();
                avoid.extend(sim.packet_at);
                sim.effect_at = crate::effects::spot(&sim.dream, &avoid).map(|c| (e, c));
                // Debug: DREAMSCAPE_EFFECT_NEAR=1 lays it a few steps from where you wake.
                if std::env::var("DREAMSCAPE_EFFECT_NEAR").is_ok() {
                    sim.effect_at = crate::packs::packet_spot(&sim.dream, &avoid, true).map(|c| (e, c));
                }
            }
            // Pieces of your place, and now and then the shadow, more as the acts go on.
            sim.place_props = crate::place::scatter_place(&sim.dream, save_seed, place_idx, act);
            sim.place_coh = crate::place::coherence(act);
            if save_seed != 0 && !nightmare && crate::shadow::appears(save_seed, dseed, act) {
                let beat = sim.note_at.unwrap_or(sim.dream.portal);
                let route = crate::shadow::route(&sim.dream.grid, &self.save.lore.crumbs, sim.dream.start, beat);
                if route.len() >= 2 {
                    sim.shadow = Some(crate::shadow::Shadow::walker(route));
                }
            }
        }
        // Another dreamer may stand in a dream that is theirs; a companion walks beside you a while.
        if !room_made && !nightmare && !sim.dream.theme.is_special() && self.tutorial.is_none() && save_seed != 0 {
            let lore = &self.save.lore;
            let here = crate::meet::dreamer_here(lore, dseed);
            if let Some(id) = here {
                let dr = crate::lore::dreamer(save_seed, id);
                sim.add_dreamer(&dr, lore.favour_note(id, depth).is_some());
            }
            if let Some(c) = lore.companion().filter(|c| Some(*c) != here) {
                let dr = crate::lore::dreamer(save_seed, c);
                sim.walker = Some(crate::meet::Walker::new(&dr, sim.start_pos()));
            }
        }
        // What the fears say, in the voice of your own weight.
        let weight = crate::lore::dreamer(save_seed, 0).weight;
        let mut fears = vec![crate::lore::fear_line(weight, act).to_string()];
        let earlier = crate::lore::fear_line(weight, act.saturating_sub(1)).to_string();
        if !fears.contains(&earlier) {
            fears.push(earlier);
        }
        sim.fears = fears;
        sim.place_idx = place_idx;
        if theme == Theme::Lobby && !final_dream && save_seed != 0 {
            sim.stairs = crate::basement::stairs_cell(&sim.dream);
            self.stairs_armed = false;
            // Debug: DREAMSCAPE_AT_STAIRS=1 starts you a few steps from the stairway.
            if let (Some(st), true) = (sim.stairs, std::env::var("DREAMSCAPE_AT_STAIRS").is_ok()) {
                sim.p.pos = crate::place::world(st) + Vec3::new(0.0, 0.0, 4.5);
            }
        }
        self.eye_hint = None;
        self.sim = Some(sim);
        if let Some((0, k)) = pending {
            if k % crate::lore::ACT_LEN == 0 {
                let act = crate::lore::act_of(k);
                if self.save.lore.seen_once(&format!("act{act}")) {
                    let (num, name) = crate::lore::ACTS[act];
                    // The script writes the card; the built-in words stand when it is silent.
                    let (name, line) = crate::storyscript::chapter(act).unwrap_or((name.to_string(), crate::lore::ACT_LINES[act].to_string()));
                    self.chapter = Some(crate::story::Chapter { num, name, line, left: crate::story::CHAPTER_SECS + crate::story::CHAPTER_DELAY });
                }
            }
        }
        self.sync_hand();
        self.dream_clock = 0.0;
        self.hinted = false;
        self.set_screen(Screen::Playing);
        self.sfx.push(Sfx::Descend);
        let sub = if twists.is_empty() { line } else { format!("{} — {}", twists.iter().map(|t| t.name()).collect::<Vec<_>>().join(" + "), twists[0].blurb()) };
        self.toast(format!("DEPTH {depth}: {name}"), sub, 4.5);
        let door = self.run.as_ref().map_or(Default::default(), |r| r.door);
        if door != crate::route::Door::Plain && door != crate::route::Door::Rift {
            self.toast(door.name(), door.line(), 4.0);
        }
        self.toast(crate::route::strip_text(depth), if Run::is_nightmare_depth(depth) { "the nightmare that ends the act".to_string() } else { format!("{} until the nightmare", crate::route::ACT_LEN - 1 - (depth - 1) % crate::route::ACT_LEN) }, 3.5);
        {
            let d = &self.sim.as_ref().unwrap().dream;
            let size = d.size;
            let wish = theme.wish();
            let n_tok = d.tokens.len();
            let what = if d.pieces.is_empty() {
                format!("{} · wish: gather {n_tok} {wish}", theme.spec().name)
            } else {
                format!("{} · {} districts · {} shard pieces · wish: {n_tok} {wish}", theme.spec().name, d.districts.len(), d.pieces.len())
            };
            let layers = if d.planes.is_empty() { None } else {
                let sides = d.planes.iter().filter(|p| p.level == 0).count();
                let sky = d.planes.iter().any(|p| p.level == 1);
                Some(format!("{sides} sides (Q to shift){} · the underworld below", if sky { " · sky islands above" } else { "" }))
            };
            if !d.nightmare && !final_dream {
                self.toast(size.name(), what, 4.5);
                if let Some(l) = layers {
                    self.toast("THIS DREAM HAS MORE THAN ONE PLACE", l, 5.0);
                }
            }
        }
        if discovered && !nightmare {
            let seen = crate::dream::ALL_THEMES.iter().filter(|t| self.save.booklet.seen_dream(**t).is_some()).count();
            if let Some(run) = self.run.as_mut() {
                run.dust_bonus += 5;
            }
            self.toast("NEW DREAM DISCOVERED", format!("{} · {seen}/{} in your atlas · +5 dust", theme.spec().name, crate::dream::ALL_THEMES.len()), 4.0);
        }
        // The first time you meet a kind of foe, it is explained.
        let kinds: Vec<FoeKind> = self.sim.as_ref().unwrap().dream.spawns.iter().map(|s| s.kind).collect();
        for k in kinds {
            if !self.seen_help.contains(&k) && self.save.settings.hints {
                self.seen_help.push(k);
                self.toast(k.name(), k.blurb(), 5.0);
            }
        }
        if self.sim.as_ref().map_or(false, |s| s.note_at.is_some()) && self.chapter.is_none() {
            self.toast("SOMETHING IS WRITTEN DOWN HERE", "The marker leads to it.", 4.0);
        }
        if depth == 1 && self.save.settings.hints {
            self.toast("LUCIDITY, NOT HEARTS", "Fear drains it; noticing restores it (H: look at your hands). At zero you only wake up.", 6.0);
        }
        if nightmare {
            self.toast("A NIGHTMARE", "Collect three sigils, or make the hunter come undone while it rests.", 5.0);
        }
        let achieved = self.save.booklet.check_achievements(None);
        self.announce(achieved);
        let _ = theme;
    }


    // ------------------------------------------------------------ the basement

    /// Go down: from the stairway in a Lobby dream, or from the title.
    pub fn descend(&mut self) {
        use crate::basement::*;
        let plan = Plan::from_lore(&self.save.lore);
        let b = Basement::new(plan);
        let seed = self.save.lore.save_seed ^ 0xBA5E;
        let mut dream = generate(Theme::Lobby, 1, seed, false, false);
        apply(&mut dream, &b.layout);
        let mut sim = Sim::new(dream, Mods::plain(), 3, seed, false, 0);
        sim.turns.clear();
        sim.shard_taken = true;
        sim.place_idx = crate::place::index_of_save(self.save.lore.save_seed);
        let hint = b.fresh.len();
        sim.basement = Some(b);
        if self.sim.as_ref().map_or(false, |s| s.basement.is_none()) {
            self.stash = self.sim.take();
        }
        self.sim = Some(sim);
        self.dream_clock = 0.0;
        self.base_hint = None;
        self.set_screen(Screen::Playing);
        self.sfx.push(Sfx::Descend);
        let sub = if hint > 0 { format!("{hint} new {} grown since you were here", if hint == 1 { "room has" } else { "rooms have" }) } else { "the part of you that keeps what you read".to_string() };
        self.toast("THE BASEMENT", sub, 4.0);
    }

    /// Go back up: to the dream you left, or the title.
    pub fn ascend(&mut self) {
        if let Some(b) = self.sim.as_ref().and_then(|s| s.basement.as_ref()) {
            self.save.lore.basement_visited = b.visited.clone();
            self.save.lore.basement_known = b.plan.rooms();
        }
        self.base_hint = None;
        self.box_near = false;
        self.music_box = None;
        self.persist();
        match self.stash.take() {
            Some(mut s) => {
                if let Some(st) = s.stairs {
                    // Come up a few steps from the stairs, so they do not take you straight back.
                    let at = crate::place::world(st);
                    s.p.pos = at + Vec3::new(2.4, 0.0, 0.0);
                    if !s.dream.grid.floor((s.p.pos.x / CELL) as i32, (s.p.pos.z / CELL) as i32) {
                        s.p.pos = at + Vec3::new(-2.4, 0.0, 0.0);
                    }
                }
                self.stairs_armed = false;
                self.sim = Some(s);
                self.dream_clock = 1.0;
                self.set_screen(Screen::Playing);
                self.sfx.push(Sfx::Descend);
            }
            None => self.to_title(),
        }
    }

    /// One frame in the basement: walk, wander into rooms, touch what is pinned.
    /// The dreams whose music the box can play: every kind of dream you have been to, in atlas order.
    pub fn music_box_tracks(&self) -> Vec<Theme> {
        crate::dream::ALL_THEMES.iter().copied().filter(|t| self.save.booklet.visits.contains_key(&format!("{t:?}")) || self.save.booklet.atlas.contains_key(&format!("{t:?}"))).collect()
    }

    /// Wind the music box: the next dream's music, and after the last one, silence.
    pub fn wind_music_box(&mut self) {
        let tracks = self.music_box_tracks();
        if tracks.is_empty() {
            self.toast("THE MUSIC BOX", "it has no songs yet. dream, and it will learn them.", 2.5);
            return;
        }
        let next = match self.music_box.and_then(|t| tracks.iter().position(|x| *x == t)) {
            None => Some(tracks[0]),
            Some(i) => tracks.get(i + 1).copied(),
        };
        self.music_box = next;
        match next {
            Some(t) => {
                let k = tracks.iter().position(|x| *x == t).unwrap_or(0) + 1;
                self.toast(t.spec().name.to_uppercase(), format!("song {k} of {}", tracks.len()), 2.5);
            }
            None => self.toast("THE MUSIC BOX", "it winds down", 1.5),
        }
    }

    fn update_basement(&mut self, input: &Input, dt: f32) {
        let Some(sim) = self.sim.as_mut() else { return };
        self.dream_clock += dt;
        sim.step(input, dt);
        let mut up = false;
        for ev in sim.take_events() {
            match ev {
                Ev::Reached => up = true,
                Ev::Jump | Ev::Land => self.sfx.push(Sfx::Sim(ev)),
                _ => {}
            }
        }
        let b = sim.basement.as_mut().unwrap();
        let visits: Vec<u32> = std::mem::take(&mut b.new_visits);
        let hint = b.pin_near(sim.p.pos);
        let spoke = b.plan.shadow_spoke;
        let _ = spoke;
        if up {
            self.ascend();
            return;
        }
        for k in visits {
            if let Some(b) = self.sim.as_ref().and_then(|s| s.basement.as_ref()) {
                self.save.lore.basement_visited = b.visited.clone();
            }
            if k == crate::basement::DEEPEST {
                self.toast("THE DEEPEST ROOM", "something sits very still at the far end.", 4.0);
            } else {
                let n = crate::lore::note(&crate::lore::dreamer(self.save.lore.save_seed, 0), k, self.sim.as_ref().unwrap().basement.as_ref().unwrap().plan.theme_of(k));
                self.toast(n.title.to_uppercase(), format!("room {} of {}", k + 1, crate::basement::OWN_ROOMS), 3.0);
            }
            self.persist();
        }
        self.base_hint = hint.clone();
        let box_at = self.sim.as_ref().and_then(|s| s.basement.as_ref().map(|b| (b.music_box() - s.p.pos).length()));
        self.box_near = hint.is_none() && box_at.map_or(false, |d| d < crate::basement::REACH);
        if input.talk {
            if let Some(pin) = hint {
                self.touch_pin(pin);
            } else if self.box_near {
                self.wind_music_box();
            }
        }
    }

    fn touch_pin(&mut self, pin: crate::basement::Pin) {
        use crate::basement::PinKind;
        let seed = self.save.lore.save_seed;
        match pin.kind {
            PinKind::Note(k) => {
                let theme = self.sim.as_ref().and_then(|s| s.basement.as_ref()).map_or(Theme::Lobby, |b| b.plan.theme_of(k));
                let d = crate::lore::dreamer(seed, 0);
                let n = crate::lore::note(&d, k, theme);
                self.open_reading(n, "you".into(), Some(crate::lore::act_of(k)));
            }
            PinKind::Dreamer(id) => {
                let d = crate::lore::dreamer(seed, id);
                let last = self.save.lore.notes.iter().rev().find(|(i, _)| *i == id).map(|(_, k)| *k).unwrap_or(0);
                let n = crate::lore::note(&d, last, Theme::Lobby);
                self.open_reading(n, d.name.clone(), None);
            }
            PinKind::Ledger => {
                let l = &self.save.lore;
                let rooms = l.notes.iter().filter(|(d, _)| *d == 0).count();
                self.toast("THE LEDGER", format!("{rooms} of {} rooms grown · {} dreamers kept · {} fears heard out", crate::basement::OWN_ROOMS, l.dreamers.len(), l.calmed), 4.0);
            }
            PinKind::Shadow => {
                let plan = self.sim.as_ref().and_then(|s| s.basement.as_ref()).map(|b| b.plan.clone());
                let Some(plan) = plan else { return };
                let complete = plan.own.len() as u32 >= crate::basement::OWN_ROOMS;
                if complete && !self.save.lore.shadow_spoke {
                    self.begin_shadow_talk(true);
                } else {
                    self.toast("THE SHADOW", crate::basement::shadow_line(&plan), 5.0);
                }
            }
        }
    }

    fn open_reading(&mut self, n: crate::lore::Note, from: String, own_act: Option<usize>) {
        self.reading = Some(crate::story::Reading {
            place: None,
            title: n.title,
            body: n.body,
            from,
            object: n.object.to_string(),
            count: n.count,
            act: n.act,
            eye: crate::story::eye_line(own_act).to_string(),
        });
        self.note_ending = false;
        self.sfx.push(Sfx::Confirm);
        self.set_screen(Screen::Note);
    }

    /// You touched the dream's note: the game holds still and the page opens.
    pub fn read_note(&mut self) {
        let Some(run) = self.run.as_ref() else { return };
        let (dseed, depth, theme) = (run.dream_seed(), run.depth, run.theme);
        let Some(found) = self.save.lore.collect(dseed, depth) else { return };
        let _ = (dseed, depth);
        self.present_found(found);
    }

    /// A note is yours now: show its page (after a memory of where it lay).
    fn present_found(&mut self, found: crate::lore::Found) {
        let Some(run) = self.run.as_ref() else { return };
        let theme = run.theme;
        if found.id == 0 {
            let i = crate::dream::ALL_THEMES.iter().position(|t| *t == theme).unwrap_or(0) as u32;
            if !self.save.lore.found_in.iter().any(|(k, _)| *k == found.k) {
                self.save.lore.found_in.push((found.k, i));
            }
        }
        let d = crate::lore::dreamer(self.save.lore.save_seed, found.id);
        let n = crate::lore::note(&d, found.k, theme);
        let own = (found.id == 0).then(|| crate::lore::act_of(found.k));
        // Read beside a piece of your place, the page carries a line of it.
        let place = self.sim.as_ref().and_then(|sim| {
            let near = sim.place_props.iter().any(|p| (crate::place::world(p.cell) - sim.p.pos).length() < 9.0);
            if sim.final_room {
                Some(crate::place::INFOS[sim.place_idx].memory.to_string())
            } else {
                near.then(|| crate::place::note_line(sim.place_idx, self.save.lore.act()))
            }
        });
        self.reading = Some(crate::story::Reading {
            place,
            title: n.title.clone(),
            body: n.body.clone(),
            from: if found.id == 0 { "you".into() } else { d.name.clone() },
            object: n.object.to_string(),
            count: n.count.clone(),
            act: n.act.clone(),
            eye: crate::storyscript::eye(own).unwrap_or_else(|| crate::story::eye_line(own).to_string()),
        });
        if let Some(r) = self.run.as_mut() {
            r.log.notes.push(n.title.clone());
        }
        self.note_found = Some((n.title, n.body));
        if found.collected {
            self.after_note.push((format!("{} IS WITH YOU", d.name.to_uppercase()), format!("weight: {}. they can ride along.", d.weight.label())));
        }
        if found.ending {
            self.note_ending = true;
        }
        self.chapter = None;
        self.sfx.push(Sfx::Confirm);
        self.persist();
        // A memory of the place first, unless the player would rather not have the camera move.
        if self.save.settings.reduced_motion || self.run.as_ref().map_or(false, |r| r.log.gray) {
            self.set_screen(Screen::Note);
        } else {
            self.set_screen(Screen::Flashback);
        }
    }

    /// Put the page away and go on dreaming.
    pub fn close_note(&mut self) {
        self.reading = None;
        self.sfx.push(Sfx::Back);
        for (t, sub) in std::mem::take(&mut self.after_note) {
            self.toast(t, sub, 4.0);
        }
        if self.note_ending {
            self.toast("THE DREAM LISTENS", "Something at the bottom is almost ready to speak.", 4.0);
        }
        self.set_screen(Screen::Playing);
    }

    fn announce(&mut self, ids: Vec<&'static str>) {
        self.save.tickets.earn(ids.len() as u32);
        for id in ids {
            if let Some(a) = ACHIEVEMENTS.iter().find(|a| a.id == id) {
                self.toast(format!("ACHIEVEMENT: {}", a.name), a.text, 4.0);
            }
        }
    }

    /// One frame of play.
    pub fn update_play(&mut self, input: &Input, dt: f32) {
        for t in self.toasts.iter_mut() {
            t.left -= dt;
        }
        self.toasts.retain(|t| t.left > 0.0);
        if let Some(c) = self.chapter.as_mut() {
            c.left -= dt;
            if c.left <= 0.0 {
                self.chapter = None;
            }
        }
        if let Some(c) = self.stage_card.as_mut() {
            c.left -= dt;
            if c.left <= 0.0 {
                self.stage_card = None;
            }
        }
        self.screen_t += dt;
        if self.screen != Screen::Playing {
            return;
        }
        if self.sim.as_ref().map_or(false, |s| s.basement.is_some()) {
            self.update_basement(input, dt);
            return;
        }
        let Some(sim) = self.sim.as_mut() else { return };
        self.dream_clock += dt;
        let was = sim.p.pos;
        if let Some(run) = self.run.as_mut() {
            use crate::chart::Mark;
            run.log.mark(if sim.p.speed_now > 0.5 || !sim.p.grounded { Mark::Moving(dt) } else { Mark::Still(dt) });
            if sim.dream.nightmare {
                run.log.mark(Mark::Down(dt * 0.05));
            }
        }
        // The stairway down in a Lobby dream.
        if let Some(st) = sim.stairs {
            let d = (crate::place::world(st) - sim.p.pos).length();
            if d > 3.2 {
                self.stairs_armed = true;
            } else if d < 1.5 && self.stairs_armed && sim.p.grounded {
                self.descend();
                return;
            }
        }
        sim.step(input, dt);
        // The night moves on: a short card says to which stage of sleep.
        let stage = sim.sleep_stage();
        if self.last_stage != Some(stage) {
            self.last_stage = Some(stage);
            if self.tutorial.is_none() {
                self.stage_card = Some(StageCard { stage, left: STAGE_CARD_SECS });
            }
        }
        if let Some(t) = self.tutorial.as_mut() {
            t.moved(((sim.p.pos.x - was.x).hypot(sim.p.pos.z - was.z)).min(1.0));
            t.looked(input.view);
        }
        if let Some(d) = self.deck.as_mut() {
            d.tick(dt);
        }
        let evs = sim.take_events();
        let mut reached = false;
        let mut woke = false;
        let mut meet = false;
        let mut shard_now = false;
        for ev in evs {
            self.sfx.push(Sfx::Sim(ev));
            if let Some(t) = self.tutorial.as_mut() {
                t.on(&ev);
                if t.done() {
                    self.tutorial = None;
                    self.save.tutorial_done = true;
                    self.persist();
                    self.toast("YOU KNOW THE WAY NOW", "The eye will keep watching.", 3.0);
                }
            }
            if let Ev::Sighted(s) = ev {
                let first = !self.save.sightings.contains(&s);
                if first {
                    self.save.sightings.push(s);
                }
                let n = self.save.sightings.len();
                self.toast("DID YOU SEE THAT?", format!("{}{}", s.name(), if first { format!(" · a rare sighting, {n} of {}", crate::sightings::ALL.len()) } else { String::new() }), 5.0);
                continue;
            }
            if let Ev::Effect(e) = ev {
                if !self.save.effects.contains(&e) {
                    self.save.effects.push(e);
                }
                self.save.worn = Some(e);
                self.toast(format!("AN EFFECT: {}", e.name()), format!("{} · G to change what you wear", e.line()), 5.0);
                continue;
            }
            let run = self.run.as_mut().unwrap();
            if matches!(ev, Ev::Befriend | Ev::Gift(_) | Ev::Note) {
                run.log.mark(crate::chart::Mark::Up(1.0));
            }
            match ev {
                Ev::Shard => {
                    run.shards += 1;
                    run.stats.shards_total += 1;
                    if let Some(r) = run.history.last_mut() {
                        r.shard = true;
                    }
                    let (have, need) = (run.shards, run.need);
                    self.toast("A LUCIDITY SHARD", format!("{have} / {need}"), 2.5);
                    shard_now = true;
                }
                Ev::Woke => woke = true,
                Ev::Hands => {
                    run.log.hands += 1;
                    run.log.mark(crate::chart::Mark::Up(1.0));
                    self.toast("YOUR HANDS ARE YOUR OWN", "you are dreaming, and you know it", 3.0);
                }
                Ev::AirStep => {}
                Ev::Hit => {
                    run.stats.hits += 1;
                    run.log.mark(crate::chart::Mark::Down(1.0));
                }
                Ev::Linked => {
                    run.log.mark(crate::chart::Mark::Moving(3.0));
                    self.save.booklet.links += 1;
                }
                Ev::Secret => {
                    let pay = self.sim.as_ref().unwrap().dream.size.pay();
                    run.dust_bonus += 12 * pay;
                    run.log.mark(crate::chart::Mark::Up(1.0));
                    self.save.booklet.secrets += 1;
                    let n = self.save.booklet.secrets;
                    self.toast("A SECRET ROOM", format!("the wall was never there · +{} dust · {n} found", 12 * pay), 4.0);
                }
                Ev::GrayTouch => {
                    run.log.gray = true;
                    run.log.mark(crate::chart::Mark::Down(2.0));
                    self.toast("THE GRAY MAN", "he touched you. you will not remember the rest of tonight.", 5.0);
                }
                Ev::Fell => run.stats.falls += 1,
                Ev::Kill => {
                    run.stats.kills += 1;
                    run.log.mark(crate::chart::Mark::Down(1.5));
                    self.save.lore.struck += 1;
                }
                Ev::Listen => {
                    // They have found it: the hint is done.
                    self.eye_hint = None;
                    self.save.lore.seen_once("calm_hint");
                }
                Ev::Calmed(_) => {
                    run.log.mark(crate::chart::Mark::Up(2.0));
                    let heard = self.sim.as_mut().and_then(|s| s.heard.take());
                    run.dust_bonus += 4;
                    let nudged = self.save.lore.calmed_one();
                    let n = self.save.lore.fragments % crate::lore::FRAGMENTS_PER_NUDGE;
                    let sub = if nudged { "a memory fragment · the next note is closer".to_string() } else { format!("a memory fragment · {n}/{} toward the next note · +4 dust", crate::lore::FRAGMENTS_PER_NUDGE) };
                    self.toast(heard.map_or("A FEAR, HEARD OUT".to_string(), |l| format!("\u{201c}{l}\u{201d}")), sub, 4.5);
                }
                Ev::ShadowSeen => {
                    self.save.lore.shadow_seen += 1;
                    if self.save.lore.seen_once("shadow_seen") {
                        self.toast("A SHAPE, FAR OFF", "it is walking the way you walked.", 4.0);
                    }
                }
                Ev::ShadowGone => {
                    if self.save.lore.seen_once("shadow_gone") {
                        self.toast("IT LEFT A TRAIL", "the motes lead where it was going.", 4.0);
                    }
                }
                Ev::ShadowTalk => self.begin_shadow_talk(false),
                Ev::Meet(_) => meet = true,
                Ev::Ability(_) => run.stats.abilities_used += 1,
                Ev::Played(slot) => {
                    if let (Some(d), Some(sim)) = (self.deck.as_mut(), self.sim.as_mut()) {
                        // A mulligan has already thrown the hand back: only play what is still there.
                        let still = d.hand().get(slot).copied().flatten();
                        if let (Some(a), Some(_)) = (sim.mods.abilities[slot], still) {
                            d.play(slot, a.cooldown() * sim.mods.cd_mul);
                            sim.p.cd[slot] = 0.0;
                        }
                    }
                }
                Ev::MulliganNow => {
                    if let Some(d) = self.deck.as_mut() {
                        d.mulligan();
                    }
                }
                Ev::LoopReset => {
                    self.toast("THE DREAM FORGETS", "Back to the start. What you hold stays.", 3.0);
                }
                Ev::PortalOpen => self.toast("THE PORTAL OPENS", "", 2.5),
                Ev::Sigil => {
                    let n = self.sim.as_ref().unwrap().sigils_taken.iter().filter(|s| **s).count();
                    self.toast("A SIGIL", format!("{n} / 3"), 2.0);
                }
                Ev::Saved => self.toast("ANCHORED", "The dream anchor held.", 2.5),
                Ev::Piece => {
                    let sim = self.sim.as_ref().unwrap();
                    let (got, n) = (sim.pieces_got(), sim.dream.pieces.len());
                    let mult = sim.chain_mult();
                    run.dust_bonus += 3 * mult;
                    let sub = if got < n { "The seal at the beacon weakens." } else { "" };
                    self.toast(format!("A SHARD PIECE  {got} / {n}"), sub, 2.8);
                }
                Ev::Note => self.read_note(),
                Ev::Packet => {
                    let t = self.sim.as_ref().map_or(Theme::Lobby, |s| s.dream.theme);
                    if !self.take_packet(t) {
                        if let Some(sim) = self.sim.as_mut() {
                            sim.packet_taken = false;
                            sim.packet_refused = 2.0;
                        }
                    }
                }
                Ev::Unsealed => self.toast("THE SEAL BREAKS", "The shard at the beacon is free. Go and take it.", 3.5),
                Ev::Cache(i) => self.open_cache(i),
                Ev::Token => {
                    let sim = self.sim.as_ref().unwrap();
                    let (got, n) = (sim.tokens_got(), sim.dream.tokens.len());
                    let mult = sim.chain_mult();
                    run.dust_bonus += mult;
                    if got < n {
                        self.toast(format!("{}  {got} / {n}", sim.dream.theme.wish()), if mult > 1 { format!("+{mult} dust · lucid chain x{mult}") } else { "+1 dust".into() }, 1.8);
                    }
                }
                Ev::Wish => {
                    let sim = self.sim.as_ref().unwrap();
                    let pay = sim.dream.size.pay();
                    let wish = sim.dream.theme.wish();
                    let dust = 8 * pay * sim.chain_mult().min(2);
                    run.dust_bonus += dust;
                    let mut sub = format!("All the {} are found. +{dust} dust", wish.to_lowercase());
                    if pay >= 3 {
                        self.save.tickets.earn(1);
                        sub.push_str(" and a ticket");
                    }
                    self.toast("WISH GRANTED", sub, 3.5);
                }
                Ev::District(i) => {
                    run.log.landmarks += 1;
                    let sim = self.sim.as_ref().unwrap();
                    let name = sim.dream.districts[i].name.clone();
                    let (seen, n) = (sim.visited.iter().filter(|v| **v).count(), sim.dream.districts.len());
                    if self.dream_clock > 1.0 {
                        self.toast(name, format!("district {seen} / {n} · your dreamstone is here now"), 2.5);
                    }
                }
                Ev::Shift | Ev::Rise | Ev::Sink => {
                    let sim = self.sim.as_ref().unwrap();
                    let name = sim.plane_name().unwrap_or("").to_string();
                    let sub = match sim.level() {
                        1 => "sky islands · jump on an updraft to sink back down",
                        -1 => "the underworld · jump on a root to climb out",
                        _ if sim.plane == 0 => "the dream itself · Q to shift sides",
                        _ => "another side · new paths, new things · Q to shift",
                    };
                    self.toast(name, sub, 1.8);
                }
                Ev::Quest(qe) => self.quest_event(qe),
                Ev::Talk => {
                    if let Some(n) = self.sim.as_ref().and_then(|s| s.talk.as_ref().map(|t| s.npcs[t.npc].kind)) {
                        self.run.as_mut().unwrap().log.met(n.name());
                    }
                }

                Ev::Gift(k) => {
                    use crate::beings::NpcKind;
                    let pay = self.sim.as_ref().unwrap().dream.size.pay();
                    let (title, sub) = match k {
                        NpcKind::Keeper => ("THE PIECES ARE MARKED", "look for them on your map".to_string()),
                        NpcKind::Cartographer => ("A MAP, STILL WET", "unseen districts drawn in".to_string()),
                        NpcKind::LostOne => {
                            run.dust_bonus += 8 * pay;
                            ("A KEEPSAKE RETURNED", format!("the lost one can wake now · +{} dust", 8 * pay))
                        }
                        NpcKind::Sleeper => ("A MOMENT'S REST", "your head clears a little".to_string()),
                        NpcKind::Ferryman => ("WHAT WAITS OVER THERE", "the other planes' treasures are on your map".to_string()),
                    };
                    self.toast(title, sub, 3.0);
                }
                Ev::Keepsake => {
                    let d = &self.sim.as_ref().unwrap().dream;
                    let name = crate::beings::keepsake_name(d).to_uppercase();
                    self.toast(format!("A {name}"), "someone in this dream lost this", 3.0);
                }
                Ev::Befriend => {
                    let n = self.sim.as_ref().unwrap().befriended;
                    if n <= 12 {
                        run.dust_bonus += 1;
                    }
                }
                Ev::Turn(k) => {
                    let sim = self.sim.as_mut().unwrap();
                    let (title, line) = sim.turn.as_ref().map(|t| (t.title.clone(), t.line.clone())).unwrap_or_default();
                    if k == crate::turns::TurnKind::Reshuffle {
                        // Every door leads somewhere new; one of them somewhere you have never been.
                        let n = sim.dream.exits.len();
                        let fresh = crate::dream::exit_themes(sim.dream.theme, n, &mut self.rng);
                        let unseen: Vec<_> = crate::dream::ALL_THEMES.iter().copied().filter(|t| !self.save.booklet.atlas.contains_key(&format!("{t:?}")) && *t != sim.dream.theme).collect();
                        for (e, t) in sim.dream.exits.iter_mut().zip(fresh) {
                            e.theme = t;
                        }
                        if !unseen.is_empty() && n > 0 {
                            let pick = unseen[self.rng.below(unseen.len())];
                            let last = n - 1;
                            sim.dream.exits[last].theme = pick;
                        }
                    }
                    self.run.as_mut().unwrap().log.turns.push(title.clone());
                    self.toast(title, line, 4.0);
                }
                Ev::Flee => self.toast("IT RUNS", "follow the glow", 1.2),
                Ev::ShiftFail => self.toast("NOTHING TO STAND ON", "the other side has no ground here", 1.2),
                Ev::Lantern => self.toast("A LANTERN LIT", "A place to steady yourself. It will be here if you fall.", 2.5),
                Ev::Mapped => {
                    let pay = self.sim.as_ref().unwrap().dream.size.pay();
                    run.dust_bonus += 5 * pay;
                    self.toast("THE DREAM IS MAPPED", format!("You have seen all of it. +{} dust", 5 * pay), 3.0);
                }
                Ev::Reached => reached = true,
                _ => {}
            }
        }
        if let Some(run) = self.run.as_mut() {
            run.stats.seconds += dt;
        }
        // Lingering frays the dream: say so once.
        if let Some(sim) = self.sim.as_ref() {
            if sim.fray() > 0.0 && !self.fray_told && !sim.reached {
                self.fray_told = true;
                self.toast("THE DREAM IS FRAYING", "the fog closes in and they quicken. find the way on.", 4.0);
            }
        }
        if shard_now && !reached && !woke {
            self.on_shard();
        }
        self.story_hints(dt);
        self.sync_hand();
        if meet && !reached && !woke {
            self.begin_meet();
        }
        if woke && !reached {
            self.wake_early();
        } else if reached {
            if let Some(sim) = self.sim.as_ref() {
                self.chosen_next = sim.dream.exits.get(sim.reached_exit).map(|e| e.theme);
                self.next_door = sim.dream.exits.get(sim.reached_exit).map_or(Default::default(), |e| e.door);
            }
            self.on_reached();
        }
    }

    /// The eye teaches calming the first time a fear is near, and your place announces itself.
    fn story_hints(&mut self, dt: f32) {
        if let Some((_, left)) = self.eye_hint.as_mut() {
            *left -= dt;
            if *left <= 0.0 {
                self.eye_hint = None;
            }
        }
        let Some(sim) = self.sim.as_ref() else { return };
        if self.tutorial.is_none() && self.save.settings.hints && self.eye_hint.is_none() && !self.save.lore.seen.iter().any(|s| s == "calm_hint") {
            let near = sim.foes.iter().any(|f| !f.dead && f.kind != FoeKind::Sentry && (f.pos - sim.p.pos).length() < 10.0);
            if near {
                self.save.lore.seen_once("calm_hint_shown");
                self.eye_hint = Some(("That one is a fear. Don't strike it: face it, stand still, and HOLD [L] to listen.".to_string(), 9.0));
            }
        }
        // Soft hints: one quiet line a dream, once you have been here a while.
        if self.save.settings.hints && !self.hinted && self.eye_hint.is_none() && self.tutorial.is_none() {
            let have = &self.save.effects;
            let beyond = sim.dream.exits.iter().map(|e| e.theme).find(|t| crate::effects::hidden_here(*t, have).is_some()).map(|t| t.spec().name.to_lowercase());
            let c = crate::hints::Ctx {
                clock: self.dream_clock,
                depth: self.run.as_ref().map_or(1, |r| r.depth),
                secret_waiting: sim.secret_at.is_some() && !sim.secret_found,
                links: self.save.booklet.links,
                effect_beyond: beyond.as_deref(),
                effect_here: sim.effect_at.is_some() && !sim.effect_taken,
                have_effects: !have.is_empty(),
                wearing: sim.effect.is_some(),
            };
            if let Some(h) = crate::hints::pick(&c) {
                self.hinted = true;
                self.eye_hint = Some((h, 8.0));
                return;
            }
        }
        // The first time a piece of your place is in sight, each act.
        let act = self.save.lore.act();
        let near = sim.place_props.iter().any(|p| (crate::place::world(p.cell) - sim.p.pos).length() < 14.0);
        if near && !sim.final_room {
            let key = format!("place_act{act}");
            if self.save.lore.seen_once(&key) {
                let name = crate::place::INFOS[sim.place_idx].name;
                let sub = ["it keeps turning up, bent out of shape.", "more of it. it is starting to hold still.", "nearly whole now. you can almost smell it.", "almost as it is. something waits there."][act.min(3)];
                self.toast(format!("{}?", name.to_uppercase()), sub, 4.0);
            }
        }
    }

    /// The conversation with the shadow starts. `dream_over`: you walked out first.
    pub fn begin_shadow_talk(&mut self, dream_over: bool) {
        use dust_engine::dialogue::Runner;
        let story = crate::lore::shadow_story(&self.save.lore);
        let flags = crate::lore::shadow_flags(&self.save.lore);
        let Some((beat, sc)) = (0..crate::lore::SHADOW_BEATS.len()).find_map(|b| story.find_scene(crate::lore::SHADOW_BEATS[b], &flags, &[], |_| true).map(|i| (b, i))) else {
            self.finish_shadow_talk(dream_over);
            return;
        };
        self.shadow_talk = Some(ShadowTalk { runner: Runner::start(sc), story, flags, beat, dream_over });
        self.set_screen(Screen::Shadow);
    }

    /// One frame of the talk: `confirm` advances, `nav` moves between choices.
    pub fn shadow_step(&mut self, dt: f32, confirm: bool, nav: i32) {
        use dust_engine::dialogue::{DialogueEvent, Runner, VoterInput};
        let Some(t) = self.shadow_talk.as_mut() else { return };
        let (done, evs) = t.runner.update(dt, &t.story, &mut t.flags, &[VoterInput { confirm, nav }]);
        for e in evs {
            match e {
                DialogueEvent::Blip => self.sfx.push(Sfx::Select),
                DialogueEvent::Choice { .. } => self.sfx.push(Sfx::Confirm),
                _ => {}
            }
        }
        if !done {
            return;
        }
        // On to the next beat that has a scene for you.
        let t = self.shadow_talk.as_mut().unwrap();
        let next = (t.beat + 1..crate::lore::SHADOW_BEATS.len()).find_map(|b| t.story.find_scene(crate::lore::SHADOW_BEATS[b], &t.flags, &[], |_| true).map(|i| (b, i)));
        match next {
            Some((b, sc)) => {
                t.beat = b;
                t.runner = Runner::start(sc);
            }
            None => {
                let over = t.dream_over;
                self.finish_shadow_talk(over);
            }
        }
    }

    fn finish_shadow_talk(&mut self, dream_over: bool) {
        self.shadow_talk = None;
        self.save.lore.shadow_spoke = true;
        self.persist();
        self.sfx.push(Sfx::Back);
        if dream_over {
            self.set_screen(Screen::Ending);
        } else {
            // The talk was the climax: the dream ends here, into the ending.
            self.note_ending = true;
            if let Some(sim) = self.sim.as_ref() {
                self.chosen_next = sim.dream.exits.first().map(|e| e.theme);
            }
            self.on_reached();
        }
    }

    /// You speak with the dreamer standing here.
    pub fn begin_meet(&mut self) {
        use dust_engine::dialogue::Runner;
        let Some(sim) = self.sim.as_mut() else { return };
        let Some(fig) = sim.meeting.clone() else { return };
        let lore = &self.save.lore;
        let d = crate::lore::dreamer(lore.save_seed, fig.id);
        let notes = lore.count(fig.id);
        let met_before = lore.met.contains(&fig.id);
        let again = fig.talked;
        let fav = sim.favour_state(fig.giver);
        let story = crate::meet::story(&d, met_before, &fav);
        let flags = crate::meet::flags(notes);
        let beats: Vec<&'static str> = crate::meet::beats(notes, again).to_vec();
        let Some(first) = crate::meet::scene_for(&story, beats[0], &flags) else { return };
        // Turn to them.
        let to = fig.pos - sim.p.pos;
        sim.p.dir = dust_engine::glam::Vec2::new(to.x, to.z).normalize_or_zero();
        if let Some(m) = sim.meeting.as_mut() {
            m.talked = true;
        }
        if !self.save.lore.met.contains(&fig.id) {
            self.save.lore.met.push(fig.id);
        }
        if let Some(run) = self.run.as_mut() {
            run.log.met(&d.name);
        }
        self.meet_talk = Some(MeetTalk { id: fig.id, name: d.name.clone(), glow: fig.look.glow, runner: Runner::start(first), story, flags, beats, beat: 0, fav, notes });
        self.sfx.push(Sfx::Confirm);
        self.set_screen(Screen::Meet);
    }

    /// One frame of the talk: `confirm` advances, `nav` moves between choices.
    pub fn meet_step(&mut self, dt: f32, confirm: bool, nav: i32) {
        use dust_engine::dialogue::{DialogueEvent, Runner, VoterInput};
        let Some(t) = self.meet_talk.as_mut() else { return };
        let (done, evs) = t.runner.update(dt, &t.story, &mut t.flags, &[VoterInput { confirm, nav }]);
        for e in evs {
            match e {
                DialogueEvent::Blip => self.sfx.push(Sfx::Select),
                DialogueEvent::Choice { .. } => self.sfx.push(Sfx::Confirm),
                _ => {}
            }
        }
        if !done {
            return;
        }
        let t = self.meet_talk.as_mut().unwrap();
        // "I'll leave you to it" ends it there.
        let next = if t.flags.get("leave") > 0 {
            None
        } else {
            (t.beat + 1..t.beats.len()).find_map(|b| crate::meet::scene_for(&t.story, t.beats[b], &t.flags).map(|i| (b, i)))
        };
        match next {
            Some((b, sc)) => {
                t.beat = b;
                t.runner = Runner::start(sc);
            }
            None => self.finish_meet(),
        }
    }

    /// The talk is over: take the favour they asked, give back the one you did,
    /// or let them go. Helping reveals their next note on the spot.
    fn finish_meet(&mut self) {
        let Some(t) = self.meet_talk.take() else { return };
        self.sfx.push(Sfx::Back);
        self.set_screen(Screen::Playing);
        let Some(sim) = self.sim.as_mut() else { return };
        let Some(giver) = sim.meeting.as_ref().map(|f| f.giver) else { return };
        let mut reveal = false;
        match &t.fav {
            crate::meet::Fav::Offer(_) if t.flags.get("accept") > 0 => {
                sim.talk_errand(giver);
            }
            crate::meet::Fav::Ready(_) => {
                sim.talk_errand(giver);
                reveal = true;
            }
            _ => {}
        }
        if crate::meet::stage(t.notes) == crate::meet::Stage::Goodbye && t.flags.get("bye") > 0 {
            if let Some(f) = sim.meeting.as_mut() {
                f.leaving = true;
            }
            if !self.save.lore.farewell.contains(&t.id) {
                self.save.lore.farewell.push(t.id);
            }
            self.toast(format!("{} WALKS ON", t.name.to_uppercase()), "they will not be here again. they are all right.", 4.5);
        }
        self.persist();
        if reveal {
            let Some(run) = self.run.as_ref() else { return };
            let (dseed, depth) = (run.dream_seed(), run.depth);
            if let Some(found) = self.save.lore.reveal(t.id, dseed, depth) {
                if self.save.lore.last_read == dseed {
                    if let Some(sim) = self.sim.as_mut() {
                        sim.note_taken = true;
                    }
                }
                self.present_found(found);
            }
        }
    }

    pub fn on_reached(&mut self) {
        let sim = self.sim.as_ref().unwrap();
        let (nightmare, hasty_bonus, gilded) = (sim.dream.nightmare, sim.stats.time_bonus, sim.mods.has_twist(Twist::Gilded));
        let boss_killed = sim.boss.as_ref().map_or(false, |b| b.dead);
        let nerve = sim.nerve_units().max(0);
        let kills = sim.stats.kills;
        let pct = self.hand_rank.pct();
        let clean_dream = self.sim.as_ref().map_or(false, |s| s.stats.hits == 0);
        let rating = self.sim.as_ref().filter(|s| !s.dream.nightmare).map(|s| dream_rating(s));
        if let Some(sim) = self.sim.as_ref() {
            let pct = (sim.explored() * 100.0).round() as u32;
            let e = self.save.booklet.atlas.entry(format!("{:?}", sim.dream.theme)).or_insert(0);
            *e = (*e).max(pct);
        }
        self.last_rating = rating;
        // Remember where you walked: the shadow of a later dream walks it.
        if let Some(sim) = self.sim.as_ref() {
            let c = crate::shadow::export(&sim.crumbs, sim.start_pos());
            if c.len() >= 4 {
                self.save.lore.crumbs = c;
            }
        }
        if let Some((letter, dust)) = rating {
            if let Some(run) = self.run.as_mut() {
                run.dust_bonus += dust;
            }
            let sim = self.sim.as_ref().unwrap();
            self.toast(
                format!("DREAM RATING: {letter}"),
                format!("explored {:.0}% · caches {}/{} · wish {}/{} · +{dust} dust", sim.explored() * 100.0, sim.caches_got(), sim.dream.caches.len(), sim.tokens_got(), sim.dream.tokens.len()),
                4.0,
            );
        }
        self.save.clean.dream(if clean_dream { 0 } else { 1 });
        let run = self.run.as_mut().unwrap();
        if self.deck.is_some() {
            if let Some(r) = run.history.last_mut() {
                r.pct = pct;
            }
        }
        run.nerve = (nerve + 1).min(run.nerve_max());
        if nightmare {
            run.stats.nightmares += 1;
            run.dust_bonus += if boss_killed { 25 } else { 15 };
        }
        if !self.twists.is_empty() {
            run.stats.twists_survived += self.twists.len() as u32;
        }
        if hasty_bonus {
            run.dust_bonus += 12;
            self.toasts.push(Toast { text: "JUST IN TIME".into(), sub: "+12 dust".into(), left: 2.5, total: 2.5 });
        }
        if gilded {
            let run = self.run.as_mut().unwrap();
            run.dust_bonus += 10;
            if !run.history.last().map_or(false, |r| r.shard) {
                run.shards += 1;
                run.stats.shards_total += 1;
                if let Some(r) = run.history.last_mut() {
                    r.shard = true;
                }
            }
        }
        let _ = kills;
        if clean_dream {
            let run = self.run.as_mut().unwrap();
            if run.stats.tickets < crate::retention::TICKETS_PER_RUN_CAP {
                run.stats.tickets += 1;
                self.save.tickets.earn(1);
                self.toast("A DREAM TICKET", "A clean dream.", 2.5);
            }
        }
        // The dream may have left a note.
        let (dseed, _depth) = {
            let run = self.run.as_ref().unwrap();
            (run.dream_seed(), run.depth)
        };
        let mut ending = false;
        // Notes are found in the dream itself; an unread one makes the next come sooner.
        self.save.lore.end_dream(dseed);
        if std::mem::take(&mut self.note_ending) {
            ending = true;
        }
        let run = self.run.as_mut().unwrap();
        match run.door {
            crate::route::Door::Hunt => {
                run.dust_bonus += 20;
                self.toast("THE HUNT IS OVER", "+20 dust", 2.5);
            }
            crate::route::Door::Red => {
                let d = run.dust_bonus.max(0).min(60);
                run.dust_bonus += d;
                self.toast("THE RED DOOR PAYS", format!("dust doubled: +{d}"), 2.5);
            }
            _ => {}
        }
        let run = self.run.as_ref().unwrap();
        let picked = run.picked_here;
        let mut r = Rng::new(run.dream_seed() ^ 0xCA2D);
        self.picks = self.roll_dream_picks(&mut r, nightmare);
        self.picks_after_nightmare = nightmare;
        self.picks_mid = false;
        if picked && !ending {
            // The shard's pick was this dream's reward: straight on.
            self.after_pick();
        } else if ending && !self.save.lore.shadow_spoke {
            // You left before the shadow spoke: it speaks now.
            self.begin_shadow_talk(true);
        } else if ending {
            self.set_screen(Screen::Ending);
        } else {
            self.set_screen(Screen::Pick);
        }
    }

    /// A memory cache: a roll of the dice, read out loud.
    /// An errand moved on: say so, and pay when it is handed in.
    fn quest_event(&mut self, qe: crate::quests::QuestEv) {
        use crate::quests::QuestEv;
        let Some(sim) = self.sim.as_ref() else { return };
        let title = |q: usize| sim.quests.quests.get(q).map_or(String::new(), |x| x.title.clone());
        let giver = |q: usize| sim.quests.quests.get(q).and_then(|x| sim.givers.get(x.giver)).map_or("them".to_string(), |g| g.name.clone());
        match qe {
            QuestEv::Accepted(q) => {
                let t = title(q);
                self.toast(format!("ERRAND: {t}"), "its mark glows violet on the map", 3.0);
            }
            QuestEv::Progress(q, k, n) => {
                let t = title(q);
                self.toast(format!("{t}  {k} / {n}"), "the next one is somewhere else", 2.4);
            }
            QuestEv::Ready(q) => {
                let (t, g) = (title(q), giver(q));
                self.toast(t, format!("done · go back to {g}"), 2.8);
            }
            QuestEv::Done(q, r) => {
                let t = title(q);
                let mult = sim.chain_mult();
                let dust = r.dust * mult;
                if let Some(run) = self.run.as_mut() {
                    run.dust_bonus += dust;
                    run.log.errands.push(t.clone());
                }
                let mut sub = format!("+{dust} dust");
                if r.tickets > 0 {
                    self.save.tickets.earn(r.tickets);
                    sub.push_str(" and a ticket");
                }
                if r.nerve > 0 {
                    sub.push_str(" · a clearer head");
                }
                self.toast(format!("ERRAND DONE: {t}"), sub, 3.2);
            }
        }
    }

    fn open_cache(&mut self, i: usize) {
        let (mult, seed) = {
            let sim = self.sim.as_ref().unwrap();
            (sim.chain_mult(), sim.dream.seed ^ (i as u64 + 1).wrapping_mul(0x9E37_79B9))
        };
        let mut r = Rng::new(seed ^ self.rng.next_u64());
        let roll = r.f();
        let run = self.run.as_mut().unwrap();
        let chain = if mult > 1 { format!(" · lucid chain x{mult}") } else { String::new() };
        if roll < 0.03 {
            let dust = 50 * mult;
            run.dust_bonus += dust;
            self.toast("JACKPOT MEMORY", format!("+{dust} dust{chain}"), 3.5);
        } else if roll < 0.15 {
            let dust = (15 + r.below(6) as i32) * mult;
            run.dust_bonus += dust;
            self.save.tickets.earn(1);
            self.toast("A RARE MEMORY", format!("a dream ticket and +{dust} dust{chain}"), 3.0);
        } else if roll < 0.40 {
            let dust = (10 + r.below(7) as i32) * mult;
            run.dust_bonus += dust;
            let sim = self.sim.as_mut().unwrap();
            let healed = sim.p.lucid.v < 1.0;
            let u = sim.unit();
            sim.p.lucid.steady(u);
            self.toast("AN UNCOMMON MEMORY", format!("+{dust} dust{}{chain}", if healed { " and a clearer head" } else { "" }), 2.6);
        } else {
            let dust = (4 + r.below(5) as i32) * mult;
            run.dust_bonus += dust;
            self.toast("A MEMORY", format!("+{dust} dust{chain}"), 2.2);
        }
    }

    /// The eye is done speaking: back to the dream.
    pub fn after_ending(&mut self) {
        self.save.lore.ending_seen = true;
        self.persist();
        self.set_screen(Screen::Pick);
    }


    // ------------------------------------------------------------ the deck

    /// The booklet indices of the deck you chose (kept to cards you still own).
    pub fn deck_card_ids(&self) -> Vec<u32> {
        let n = self.save.booklet.cards.len();
        let mut ids = crate::deck::clean(&self.save.deck_ids, |i| (i as usize) < n);
        if ids.is_empty() {
            // No chosen deck: your five best cards.
            let mut idx: Vec<usize> = (0..n).collect();
            idx.sort_by(|a, b| self.save.booklet.cards[*b].rarity.cmp(&self.save.booklet.cards[*a].rarity).then(self.save.booklet.cards[*b].depth.cmp(&self.save.booklet.cards[*a].depth)));
            ids = idx.into_iter().take(crate::deck::HAND_SIZE).map(|i| i as u32).collect();
        }
        ids
    }

    /// What a card id does: the ability it holds.
    pub fn card_ability(&self, id: u32) -> Option<crate::run::Ability> {
        if let Some(a) = crate::deck::tool_ability(id) {
            return Some(a);
        }
        let c = self.save.booklet.cards.get(id as usize)?;
        Some(c.fused.and_then(|f| crate::cards::pair_ability(c.theme, f)).unwrap_or(crate::cards::power(c.theme).active))
    }

    pub fn hand_face(&self, id: u32) -> Option<crate::cards::HandFace> {
        if let Some(a) = crate::deck::tool_ability(id) {
            return Some(crate::cards::HandFace::wild(a));
        }
        let c = self.save.booklet.cards.get(id as usize)?;
        Some(crate::cards::HandFace::of(c.theme, c.rarity, c.fused))
    }

    /// Put the hand's abilities in the slots and score the hand.
    pub fn sync_hand(&mut self) {
        let Some(deck) = self.deck.as_ref() else {
            self.hand_rank = crate::cards::HandRank::None;
            return;
        };
        let hand: Vec<Option<u32>> = deck.hand().to_vec();
        let cds: Vec<f32> = hand.iter().map(|c| c.map_or(0.0, |c| deck.cooldown(c))).collect();
        let abilities: Vec<Option<crate::run::Ability>> = hand.iter().map(|c| c.and_then(|c| self.card_ability(c))).collect();
        let faces: Vec<crate::cards::HandFace> = hand.iter().flatten().filter_map(|c| self.hand_face(*c)).collect();
        self.hand_rank = crate::cards::classify(&faces);
        if let Some(sim) = self.sim.as_mut() {
            for slot in 0..crate::sim::SLOTS {
                sim.mods.abilities[slot] = abilities.get(slot).copied().flatten();
                if hand.get(slot).copied().flatten().is_some() {
                    sim.p.cd[slot] = cds[slot];
                } else {
                    sim.p.cd[slot] = 0.0;
                }
            }
        }
    }

    // ------------------------------------------------------------ picks

    /// The cards a dream's reward offers: rare after a nightmare or through a red door,
    /// one more in a hoard.
    fn roll_dream_picks(&self, r: &mut Rng, nightmare: bool) -> Vec<Pick> {
        let run = self.run.as_ref().unwrap();
        let rare = nightmare || run.door == crate::route::Door::Red;
        let mut picks = run.roll_picks(r, rare);
        if run.door == crate::route::Door::Hoard {
            let mut more = run.roll_picks(r, true);
            more.retain(|p| !picks.contains(p));
            picks.extend(more.into_iter().take(1));
        }
        picks
    }

    /// The shard is in hand: a swift one pays, and the reward is chosen now,
    /// not at the end; then the dream goes on, with a rift open beside you.
    fn on_shard(&mut self) {
        let Some(sim) = self.sim.as_ref() else { return };
        if sim.dream.nightmare || sim.final_room || sim.basement.is_some() {
            return;
        }
        let (t, par, pay) = (sim.t, sim.par, sim.dream.size.pay());
        let rift = sim.rift.is_some();
        let run = self.run.as_mut().unwrap();
        if par > 0.0 && crate::route::swift(t, par) {
            let d = 8 * pay;
            run.dust_bonus += d;
            self.toast("A SWIFT SHARD", format!("+{d} dust"), 2.5);
        }
        if rift {
            self.toast("A RIFT OPENS", "a quick way on, right beside you. or walk to a door you like better.", 3.5);
        }
        let run = self.run.as_mut().unwrap();
        if run.picked_here || self.tutorial.is_some() {
            return;
        }
        run.picked_here = true;
        let mut r = Rng::new(run.dream_seed() ^ 0xCA2D);
        self.picks = self.roll_dream_picks(&mut r, false);
        self.picks_after_nightmare = false;
        self.picks_mid = true;
        self.cursor = 0;
        self.set_screen(Screen::Pick);
    }

    pub fn choose_pick(&mut self, i: usize) {
        if self.screen != Screen::Pick || i >= self.picks.len() {
            return;
        }
        let p = self.picks[i];
        let run = self.run.as_mut().unwrap();
        let banked = run.take(p);
        if let Pick::Pact(pact) = p {
            let owed = crate::pacts::effects(&[pact]).owed_dust;
            if owed > 0 {
                match crate::pacts::owed_payment(self.save.booklet.dust.max(0) as u32) {
                    crate::pacts::OwedPayment::Dust(n) => {
                        self.save.booklet.dust -= n as i32;
                        self.toast("PACT: OWED", format!("-{n} dust"), 2.0);
                    }
                    crate::pacts::OwedPayment::LoseCard => {
                        let lost = run.boons.pop();
                        self.toast("PACT: OWED", lost.map_or("nothing to take".to_string(), |b| format!("lost {}", b.name())), 2.0);
                    }
                }
            } else {
                self.toast(format!("PACT: {}", pact.name().to_uppercase()), pact.desc(), 2.5);
            }
        }
        let run = self.run.as_mut().unwrap();
        run.nerve = run.nerve.min(run.nerve_max());
        if banked {
            self.toast("A SHARD, BANKED", "", 2.0);
        }
        self.sfx.push(Sfx::Pick);
        self.after_pick();
    }

    pub fn reroll(&mut self) {
        let run = self.run.as_mut().unwrap();
        if self.screen != Screen::Pick || run.rerolls == 0 || run.pact_fx().no_reroll_skip {
            self.sfx.push(Sfx::Deny);
            return;
        }
        run.rerolls -= 1;
        let mut r = Rng::new(self.rng.next_u64());
        self.picks = run.roll_picks(&mut r, self.picks_after_nightmare);
        self.cursor = 0;
        self.sfx.push(Sfx::Select);
    }

    pub fn skip_pick(&mut self) {
        if self.screen != Screen::Pick {
            return;
        }
        let run = self.run.as_mut().unwrap();
        let fx = run.pact_fx();
        if fx.no_reroll_skip {
            self.sfx.push(Sfx::Deny);
            return;
        }
        if fx.skip_pays_nothing {
            self.toast("SKIPPED", "sleepless: nothing", 1.5);
        } else {
            run.dust_bonus += 5;
            self.toast("SKIPPED", "+5 dust", 1.5);
        }
        self.after_pick();
    }

    fn after_pick(&mut self) {
        if std::mem::take(&mut self.picks_mid) {
            // Back into the dream that is still going on.
            self.set_screen(Screen::Playing);
            return;
        }
        let run = self.run.as_ref().unwrap();
        if run.can_wake() {
            self.set_screen(Screen::WakeDoor);
        } else {
            self.after_pick_shop();
        }
    }

    fn after_pick_shop(&mut self) {
        let run = self.run.as_ref().unwrap();
        let moth_door = self.next_door == crate::route::Door::Moth;
        if moth_door || (crate::moth::due(run.depth, self.picks_after_nightmare) && run.dust_bonus >= 4) {
            self.moth_rerolls = 0;
            self.moth_line = (run.dream_seed() % 4) as usize;
            self.moth_stock = crate::moth::roll_stock(run, run.dream_seed());
            self.cursor = 0;
            self.set_screen(Screen::Moth);
        } else {
            self.advance();
        }
    }

    /// Row `i` of the moth's shelf; the rows after the stock are reroll and leave.
    pub fn moth_choose(&mut self, i: usize) {
        if self.screen != Screen::Moth {
            return;
        }
        let n = self.moth_stock.len();
        if i < n {
            let (p, cost) = self.moth_stock[i];
            let run = self.run.as_mut().unwrap();
            if run.dust_bonus < cost {
                self.sfx.push(Sfx::Deny);
                return;
            }
            run.dust_bonus -= cost;
            run.take(p);
            run.nerve = run.nerve.min(run.nerve_max());
            self.moth_stock.remove(i);
            self.cursor = self.cursor.min(self.moth_stock.len());
            self.sfx.push(Sfx::Pick);
        } else if i == n {
            let cost = crate::moth::reroll_cost(self.moth_rerolls);
            let run = self.run.as_mut().unwrap();
            if run.dust_bonus < cost {
                self.sfx.push(Sfx::Deny);
                return;
            }
            run.dust_bonus -= cost;
            self.moth_rerolls += 1;
            let seed = run.dream_seed() ^ (self.moth_rerolls as u64).wrapping_mul(0x9E37_79B9);
            self.moth_stock = crate::moth::roll_stock(self.run.as_ref().unwrap(), seed);
            self.sfx.push(Sfx::Select);
        } else {
            self.advance();
        }
    }

    /// Onward: maybe an event, then the next dream.
    fn advance(&mut self) {
        let run = self.run.as_mut().unwrap();
        let after_nightmare = Run::is_nightmare_depth(run.depth);
        run.depth += 1;
        let mut r = Rng::new(run.dream_seed() ^ 0xE7E7);
        let mut theme = self.chosen_next.take().unwrap_or_else(|| next_theme(run.theme, &mut r));
        if run.stats.deeper > 0 && r.chance(0.18) {
            theme = Theme::WhiteDissolve;
        }
        self.next_theme = theme;
        let due = run.depth >= 3 && !after_nightmare && !Run::is_nightmare_depth(run.depth) && r.chance(1.0 / 6.0);
        if due {
            self.event = Some(r.below(EVENTS.len()));
            self.set_screen(Screen::Event);
        } else {
            self.enter_dream();
            self.persist();
        }
    }

    pub fn choose_event(&mut self, b: bool) {
        let Some(i) = self.event else { return };
        let ev = &EVENTS[i];
        let (label, outcome) = if b { ev.b } else { ev.a };
        let mut r = Rng::new(self.rng.next_u64());
        let run = self.run.as_mut().unwrap();
        let mut msg = String::new();
        // The moth wants dust to give you a heart.
        if i == 0 && !b {
            if self.save.booklet.dust >= 20 {
                self.save.booklet.dust -= 20;
            } else {
                msg = "You have no dust to offer. It watches, unbothered.".into();
            }
        }
        if msg.is_empty() {
            match outcome {
                Outcome::Dust(n) => {
                    run.dust_bonus += n;
                    msg = format!("+{n} dust");
                }
                Outcome::Nerve(n) => {
                    let ok = !(i == 0 && !b && msg.is_empty() && false);
                    if ok {
                        run.nerve = (run.nerve + n).min(run.nerve_max());
                    }
                    msg = "a clearer head".into();
                }
                Outcome::Shard => {
                    run.shards += 1;
                    run.stats.shards_total += 1;
                    msg = "A shard.".into();
                }
                Outcome::RandomBoon => {
                    let b = *r.pick(&COMMON_BOONS);
                    run.take(Pick::Boon(b));
                    msg = format!("You gained {}.", b.name());
                }
                Outcome::Curse(d) => {
                    let bane = *r.pick(&[Bane::Louder, Bane::Dim, Bane::Heavy, Bane::Thin]);
                    run.banes.push(bane);
                    run.dust_bonus += d;
                    msg = format!("{} (+{d} dust)", bane.name());
                }
                Outcome::Nothing => msg = "Nothing happens. You are fairly sure.".into(),
            }
        }
        let _ = label;
        self.event = None;
        self.toast("THE DREAM CONTINUES", msg, 3.0);
        self.enter_dream();
        self.persist();
    }

    // ------------------------------------------------------------ waking

    pub fn wake_door(&mut self, deeper: bool) {
        if self.screen != Screen::WakeDoor {
            return;
        }
        if deeper {
            self.run.as_mut().unwrap().go_deeper();
            self.toast("NOT YET", "Three more shards. The climb steepens.", 3.0);
            self.sfx.push(Sfx::Descend);
            self.advance();
        } else {
            self.do_wake();
        }
    }

    pub fn do_wake(&mut self) {
        let run = self.run.take().unwrap();
        self.last_code = Some(crate::seedcode::encode(run.seed, run.long));
        let mut r = Rng::new(self.rng.next_u64());
        let date = self.date.clone();
        let mut report = self.save.booklet.wake(&run, &mut r, &date);
        // The ladder keeps every shard, through any ending.
        let before = self.save.ladder_shards;
        self.save.ladder_shards += run.stats.shards_total;
        for rung in crate::route::new_rungs(before, self.save.ladder_shards) {
            self.toast(format!("UNLOCKED: {}", rung.name()), rung.line(), 4.0);
        }
        let score = crate::route::score(&run);
        let mut best = false;
        if run.daily {
            let today = self.date.clone();
            let beat = match &self.save.daily_best {
                Some((d, s)) if *d == today => score > *s,
                _ => true,
            };
            if beat {
                self.save.daily_best = Some((today, score));
                best = true;
            }
        }
        self.last_score = Some((score, best));
        // The night's packs wait on the bedside table: one is opened, the rest fade.
        self.offers = crate::packs::offer(&run);
        self.opened.clear();
        self.waking_run = Some(run.clone());
        // One scrap of an ability, for the next deck run.
        let mut sr = Rng::new(run.seed ^ 0x5C4A);
        if self.save.scraps.len() < 5 {
            self.save.scraps.push(*sr.pick(&crate::run::ALL_ABILITIES));
        }
        self.save.run = None;
        self.sim = None;
        let ach = report.new_achievements.clone();
        self.report = Some(report);
        self.reveal = 0;
        // The night, written down.
        let night = self.save.journal.last().map_or(1, |p| p.night + 1);
        self.woke_early = run.log.early;
        let page = crate::journal::compose(&run, &self.date, night);
        self.save.journal.push(page);
        if self.save.journal.len() > crate::journal::KEEP {
            let extra = self.save.journal.len() - crate::journal::KEEP;
            self.save.journal.drain(..extra);
        }
        self.journal_page = self.save.journal.len() - 1;
        self.persist();
        self.sfx.push(Sfx::Wake);
        self.set_screen(Screen::Journal);
        self.announce(ach);
    }

    /// Lucidity ran out: the dream lets go. The same waking as any other, said gently.
    /// A packet slips out of your hands on the way up.
    pub fn wake_early(&mut self) {
        if let Some(run) = self.run.as_mut() {
            run.log.early = true;
            run.stats.caught += 1;
            run.packets.pop();
        }
        self.toast("YOU SLIP OUT OF THE DREAM", "the run is over. every shard you took still counts on the ladder.", 3.5);
        self.do_wake();
    }

    /// Open the offered pack `i`: its dream cards go into the booklet, every other
    /// card into the collection, faded dreams into dust. The rest of the offer fades.
    pub fn open_pack(&mut self, i: usize) {
        let (Some(pack), Some(run)) = (self.offers.get(i).cloned(), self.waking_run.as_ref()) else { return };
        let mut r = Rng::new(pack.seed ^ 0xD2EA);
        let mut cards = crate::packs::open(&pack, run, &mut |rec| crate::meta::card_for(rec, run, &mut r));
        // Four dry packs in a row: one dream card comes out Lucid.
        let mut dream: Vec<crate::meta::Card> = cards.iter().filter_map(|c| if let crate::packs::PackCard::Dream(d) = c { Some(d.clone()) } else { None }).collect();
        crate::retention::apply_pack_pity(&mut self.save.lottery, &mut dream);
        let mut k = 0;
        for c in cards.iter_mut() {
            if let crate::packs::PackCard::Dream(d) = c {
                *d = dream[k].clone();
                k += 1;
            }
        }
        let b = &mut self.save.booklet;
        let mut dust = 0;
        for c in &cards {
            match c {
                crate::packs::PackCard::Dream(d) => b.cards.push(d.clone()),
                crate::packs::PackCard::Faded { dust: d, .. } => dust += d,
                crate::packs::PackCard::Extra(e) => self.save.collection.push(e.clone()),
            }
        }
        dust += b.trim_cards();
        b.dust += dust;
        let ach = self.save.booklet.check_achievements(None);
        self.opened = cards;
        self.offers.clear();
        self.reveal = 0;
        self.opening_skip = self.save.settings.reduced_motion;
        self.persist();
        self.sfx.push(Sfx::Confirm);
        self.set_screen(Screen::Cards);
        self.announce(ach);
    }

    /// Seconds into the pack opening (the tear, then the flips), honouring a skip.
    pub fn opening_t(&self) -> f32 {
        if self.opening_skip {
            return 1.0e6;
        }
        self.debug_open_t.unwrap_or(self.screen_t)
    }

    /// G: wear the next effect you have found, or none.
    pub fn cycle_effect(&mut self) {
        if self.save.effects.is_empty() {
            return;
        }
        let next = crate::effects::cycle(&self.save.effects, self.save.worn);
        self.save.worn = next;
        if let Some(sim) = self.sim.as_mut() {
            sim.effect = next;
        }
        match next {
            Some(e) => self.toast(e.name(), e.line(), 2.0),
            None => self.toast("JUST YOU", "no effect", 1.5),
        }
    }

    /// A packet picked up in a dream; past the carry limit it is left where it lay.
    pub fn take_packet(&mut self, theme: Theme) -> bool {
        let Some(run) = self.run.as_mut() else { return false };
        if run.packets.len() >= crate::packs::MAX_CARRIED {
            self.toast("YOUR HANDS ARE FULL", "you can carry three packets out of one night.", 2.5);
            return false;
        }
        run.packets.push(theme);
        self.toast("A SEALED PACKET", "you'll open it when you wake.", 2.5);
        true
    }

    pub fn to_title(&mut self) {
        self.run = None;
        self.sim = None;
        self.report = None;
        self.set_screen(Screen::Title);
    }

    /// Quit to the title from a run: the run is already saved at the start of the dream.
    pub fn save_and_quit_run(&mut self) {
        if self.sim.as_ref().map_or(false, |s| s.basement.is_some()) {
            self.ascend();
            return;
        }
        self.persist();
        self.to_title();
    }

    /// Settings changed.
    pub fn commit_settings(&mut self) {
        self.persist();
    }

    // ------------------------------------------------------------ autopilot

    /// Make the choice a hands-off player would, for end-to-end tests.
    pub fn auto_decide(&mut self) {
        match self.screen {
            Screen::Title => self.start_run(self.title_long, self.title_asc, false, None),
            Screen::Pick => {
                let i = self.picks.iter().position(|p| matches!(p, Pick::Boon(_) | Pick::Ability(_))).unwrap_or(0);
                self.choose_pick(i)
            }
            Screen::Moth => { let n = self.moth_stock.len(); self.moth_choose(n + 1) }
            Screen::Event => self.choose_event(false),
            Screen::WakeDoor => self.wake_door(false),
            Screen::Summary | Screen::Cards => self.to_title(),
            Screen::Packs => self.open_pack(0),
            Screen::Journal => self.set_screen(Screen::Summary),
            Screen::Flashback => self.set_screen(Screen::Note),
            Screen::Note => self.close_note(),
            Screen::Shadow => self.shadow_step(1.0, true, 0),
            Screen::Meet => self.meet_step(1.0, true, 0),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bot::Bot;
    use std::sync::atomic::{AtomicU32, Ordering};

    static N: AtomicU32 = AtomicU32::new(0);
    fn tmp() -> PathBuf {
        std::env::temp_dir().join(format!("dream2-flow-{}-{}.ron", std::process::id(), N.fetch_add(1, Ordering::SeqCst)))
    }

    /// Plays whole runs with the bot. Returns the number of dreams finished.
    fn full_run(long: bool, asc: u8, seed: u64) -> (Flow, u32) {
        let mut f = Flow::new(Some(tmp()));
        // A new save takes its seed from the clock; pin it so a run plays the same every time.
        f.save.lore.save_seed = seed.wrapping_mul(0x9E37_79B9) | 1;
        f.save.booklet.ascension_unlocked = 10;
        f.start_run(long, asc, false, Some(seed));
        let mut bot = Bot::new(true);
        let mut dreams = 0;
        let mut frames = 0u32;
        while f.screen != Screen::Title && frames < 400_000 {
            frames += 1;
            if f.screen == Screen::Playing {
                let inp = bot.act(f.sim.as_ref().unwrap(), 1.0 / 30.0);
                let depth = f.run.as_ref().unwrap().depth;
                f.update_play(&inp, 1.0 / 30.0);
                if f.screen != Screen::Playing {
                    dreams += 1;
                    bot = Bot::new(true);
                    let _ = depth;
                }
            } else {
                f.auto_decide();
            }
        }
        (f, dreams)
    }

    // ---- the story's three new strands

    fn story_flow(seed: u64, own: u32) -> Flow {
        let mut f = Flow::new(Some(tmp()));
        f.save.lore.save_seed = seed;
        for k in 0..own {
            f.save.lore.found(0, k);
        }
        f.save.lore.dry = 2;
        f.start_run(false, 0, false, Some(3));
        f
    }

    #[test]
    fn the_last_note_waits_in_your_place_as_it_really_is() {
        // Eleven read: the twelfth is the last, and its dream is the place itself.
        let f = story_flow(7, 11);
        let sim = f.sim.as_ref().unwrap();
        assert!(sim.final_room);
        assert!(sim.foes.is_empty() && sim.npcs.is_empty() && sim.turns.is_empty() && !sim.dream.nightmare);
        assert_eq!(sim.dream.name, crate::place::of_save(7).title);
        assert!(sim.note_at.is_some() && !sim.note_taken);
        assert!(!sim.place_props.is_empty() && sim.place_coh == 1.0);
        assert!(sim.shadow.as_ref().map_or(false, |s| s.stays), "the last shadow waits for you");
        // Ten read: an ordinary dream, with its note.
        let f = story_flow(7, 10);
        assert!(!f.sim.as_ref().unwrap().final_room);
        assert!(f.sim.as_ref().unwrap().note_at.is_some());
    }

    #[test]
    fn the_place_and_the_shadow_depend_on_the_save_and_the_act() {
        // Same save, same run: the same place, pieces and shadow.
        let a = story_flow(21, 3);
        let b = story_flow(21, 3);
        let (sa, sb) = (a.sim.as_ref().unwrap(), b.sim.as_ref().unwrap());
        assert_eq!(sa.place_props, sb.place_props);
        assert_eq!(sa.shadow.as_ref().map(|s| s.route.clone()), sb.shadow.as_ref().map(|s| s.route.clone()));
        assert_eq!(sa.fears, sb.fears);
        // The fears speak in your weight and act.
        let w = crate::lore::dreamer(21, 0).weight;
        assert_eq!(sa.fears[0], crate::lore::fear_line(w, 1));
        assert_eq!(sa.place_coh, crate::place::coherence(1));
        // Another save has another place.
        let places: std::collections::HashSet<usize> = (1..40u64).map(crate::place::index_of_save).collect();
        assert!(places.len() > 5);
        // Later acts: more of the place.
        let n = |own| (0..20u64).map(|s| story_flow(100 + s, own).sim.as_ref().unwrap().place_props.len()).sum::<usize>();
        assert!(n(0) < n(9), "act I {} vs act IV {}", n(0), n(9));
    }

    #[test]
    fn walking_out_before_the_shadow_speaks_leads_through_its_talk_into_the_ending() {
        let mut f = story_flow(7, 11);
        f.sim.as_mut().unwrap().note_taken = true;
        f.note_ending = true;
        f.on_reached();
        assert_eq!(f.screen, Screen::Shadow, "the talk comes first");
        let mut n = 0;
        while f.screen == Screen::Shadow && n < 200 {
            f.shadow_step(10.0, true, 0);
            n += 1;
        }
        assert_eq!(f.screen, Screen::Ending, "the existing ending follows");
        assert!(f.save.lore.shadow_spoke);
        // Once spoken, it is not asked again.
        f.set_screen(Screen::Playing);
        f.note_ending = true;
        f.on_reached();
        assert_eq!(f.screen, Screen::Ending);
    }

    #[test]
    fn speaking_to_the_shadow_in_the_dream_is_the_climax() {
        let mut f = story_flow(7, 11);
        f.sim.as_mut().unwrap().note_taken = true;
        f.begin_shadow_talk(false);
        assert_eq!(f.screen, Screen::Shadow);
        let mut n = 0;
        while f.screen == Screen::Shadow && n < 200 {
            f.shadow_step(10.0, true, 0);
            n += 1;
        }
        assert_eq!(f.screen, Screen::Ending);
        assert!(f.save.lore.shadow_spoke);
        assert!(f.shadow_talk.is_none());
    }

    #[test]
    fn calming_pays_in_fragments_and_striking_does_not() {
        let mut f = story_flow(9, 0);
        f.save.lore.dry = 0;
        let sim = f.sim.as_mut().unwrap();
        sim.foes.clear();
        sim.debug_foe_near(FoeKind::Pacer);
        sim.foes[0].to = sim.foes[0].home;
        let dust = f.run.as_ref().unwrap().dust_bonus;
        let inp = Input { calm: true, ..Input::default() };
        for _ in 0..200 {
            f.update_play(&inp, 1.0 / 60.0);
        }
        assert_eq!(f.save.lore.calmed, 1);
        assert_eq!(f.save.lore.fragments, 1);
        assert_eq!(f.save.lore.struck, 0);
        assert_eq!(f.run.as_ref().unwrap().dust_bonus, dust + 4);
        assert!(f.toasts.iter().any(|t| t.sub.contains("memory fragment")));
        // A strike counts the other way.
        let sim = f.sim.as_mut().unwrap();
        sim.debug_foe_near(FoeKind::Pacer);
        let at = sim.p.pos + dust_engine::glam::Vec3::new(sim.p.dir.x, 0.0, sim.p.dir.y) * 1.2;
        let fo = sim.foes.last_mut().unwrap();
        fo.hp = 1;
        fo.pos = at;
        fo.home = at;
        fo.to = at;
        f.update_play(&Input { strike: true, ..Input::default() }, 1.0 / 60.0);
        for _ in 0..30 {
            f.update_play(&Input::default(), 1.0 / 60.0);
        }
        assert_eq!(f.save.lore.struck, 1);
        assert_eq!(f.save.lore.calmed, 1);
    }

    #[test]
    fn the_eye_teaches_calming_once() {
        let mut f = story_flow(9, 0);
        f.tutorial = None;
        f.save.settings.hints = true;
        let sim = f.sim.as_mut().unwrap();
        sim.foes.clear();
        sim.debug_foe_near(FoeKind::Pacer);
        sim.foes[0].to = sim.foes[0].home;
        f.update_play(&Input::default(), 1.0 / 60.0);
        let hint = f.eye_hint.clone().expect("a fear is near: the eye speaks").0;
        assert!(hint.contains("[L]"));
        // Doing it clears the hint for good.
        for _ in 0..200 {
            f.update_play(&Input { calm: true, ..Input::default() }, 1.0 / 60.0);
        }
        assert!(f.eye_hint.is_none());
        assert!(f.save.lore.seen.iter().any(|s| s == "calm_hint"));
        f.sim.as_mut().unwrap().debug_foe_near(FoeKind::Pacer);
        f.update_play(&Input::default(), 1.0 / 60.0);
        assert!(f.eye_hint.is_none(), "it does not repeat itself");
    }

    #[test]
    fn a_short_run_goes_from_title_to_waking() {
        let (f, dreams) = full_run(false, 0, 11);
        assert_eq!(f.screen, Screen::Title, "the run should end back at the title");
        // Three shards, but events, boons and gilded doors can hand over a spare one,
        // so a lucky run wakes after fewer dreams.
        assert!(dreams >= 1, "a short run needs at least one dream, got {dreams}");
        assert_eq!(f.save.booklet.wakes, 1);
        assert!(f.save.booklet.dust > 0);
        assert!(f.save.run.is_none(), "a finished run leaves nothing to continue");
        assert!(f.save.booklet.achievements.contains(&"wake_once".to_string()));
        assert!(f.save.booklet.achievements.contains(&"first_shard".to_string()));
    }

    #[test]
    fn long_runs_with_ascension_still_finish() {
        for (seed, asc) in [(5u64, 0u8), (6, 3), (7, 10)] {
            let (f, dreams) = full_run(true, asc, seed);
            assert_eq!(f.screen, Screen::Title, "seed {seed} asc {asc}");
            assert!(dreams >= 6, "{dreams}");
            assert_eq!(f.save.booklet.wakes, 1);
        }
    }

    #[test]
    fn the_shard_is_rewarded_at_once_and_the_dream_goes_on() {
        let mut f = Flow::new(Some(tmp()));
        f.save.tutorial_done = true;
        f.start_run(false, 0, false, Some(4));
        let sim = f.sim.as_mut().unwrap();
        sim.turns.clear();
        sim.p.pos = sim.shard_pos - Vec3::Y * 0.9;
        while sim.shard_sealed() {
            let i = sim.pieces_taken.iter().position(|t| !*t).unwrap();
            sim.pieces_taken[i] = true;
        }
        f.update_play(&Input::default(), 1.0 / 60.0);
        assert_eq!(f.screen, Screen::Pick, "the pick comes with the shard");
        assert!(f.picks_mid);
        f.choose_pick(0);
        assert_eq!(f.screen, Screen::Playing, "and the dream goes on");
        assert!(f.run.as_ref().unwrap().picked_here);
        assert!(f.sim.as_ref().unwrap().rift.is_some());
    }

    #[test]
    fn doors_change_the_next_dream() {
        let mut f = Flow::new(Some(tmp()));
        f.save.tutorial_done = true;
        f.start_run(false, 0, false, Some(9));
        let banes = f.run.as_ref().unwrap().banes.len();
        f.next_door = crate::route::Door::Red;
        f.run.as_mut().unwrap().depth = 3;
        f.enter_dream();
        assert_eq!(f.run.as_ref().unwrap().door, crate::route::Door::Red);
        assert_eq!(f.run.as_ref().unwrap().banes.len(), banes + 1, "a red door carries a curse in");
        f.next_door = crate::route::Door::Calm;
        let before = f.sim.as_ref().unwrap().foes.len();
        f.enter_dream();
        assert!(f.sim.as_ref().unwrap().foes.len() <= before.max(1));
        // The next dream's doors are kinds too.
        assert!(f.sim.as_ref().unwrap().dream.exits.iter().any(|e| e.door != crate::route::Door::Plain));
    }

    #[test]
    fn shards_climb_the_ladder_through_any_ending() {
        let mut f = Flow::new(Some(tmp()));
        f.save.tutorial_done = true;
        f.start_run(false, 0, false, Some(2));
        f.run.as_mut().unwrap().stats.shards_total = 4;
        f.wake_early();
        assert_eq!(f.save.ladder_shards, 4);
        assert!(f.last_score.is_some());
        f.to_title();
        f.start_run(false, 0, false, Some(3));
        assert!(f.run.as_ref().unwrap().abilities.contains(&Some(crate::run::Ability::Dowse)), "DOWSER at 3 lifetime shards");
    }

    #[test]
    fn the_run_hits_a_nightmare_at_depth_five() {
        let (f, _) = full_run(true, 0, 21);
        let j = f.save.journal.last().map(|p| format!("{:?}", p)).unwrap_or_default();
        assert!(f.save.booklet.nightmares >= 1, "a six-shard run passes depth 5: {}", &j[..j.len().min(600)]);
    }

    #[test]
    fn continue_resumes_the_saved_dream() {
        let path = tmp();
        let mut f = Flow::new(Some(path.clone()));
        f.start_run(false, 0, false, Some(99));
        let depth = f.run.as_ref().unwrap().depth;
        let name = f.sim.as_ref().unwrap().dream.name.clone();
        f.save_and_quit_run();
        assert!(f.can_continue());
        let mut g = Flow::new(Some(path.clone()));
        assert!(g.can_continue(), "survives a restart");
        g.continue_run();
        assert_eq!(g.run.as_ref().unwrap().depth, depth);
        assert_eq!(g.sim.as_ref().unwrap().dream.name, name, "same seed, same dream");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn daily_dreams_are_the_same_for_everyone() {
        let mut a = Flow::new(None);
        let mut b = Flow::new(None);
        a.start_run(false, 0, true, None);
        b.start_run(false, 0, true, None);
        assert_eq!(a.sim.as_ref().unwrap().dream.name, b.sim.as_ref().unwrap().dream.name);
        assert_eq!(a.run.as_ref().unwrap().seed, b.run.as_ref().unwrap().seed);
    }

    #[test]
    fn rerolls_and_skips_work_once() {
        let mut f = Flow::new(None);
        f.start_run(false, 0, false, Some(4));
        f.picks = f.run.as_ref().unwrap().roll_picks(&mut Rng::new(1), false);
        f.run.as_mut().unwrap().shards = 0;
        f.set_screen(Screen::Pick);
        f.reroll();
        assert_eq!(f.run.as_ref().unwrap().rerolls, 0);
        f.reroll();
        assert!(f.sfx.contains(&Sfx::Deny), "no second reroll");
        let before = f.run.as_ref().unwrap().dust_bonus;
        let discovered = f.save.booklet.seen_dream(f.next_theme).is_none();
        f.skip_pick();
        // Skipping pays 5; the next dream may also be a new discovery (+5).
        let gained = f.run.as_ref().unwrap().dust_bonus - before;
        assert!(gained == 5 || gained == 10, "skip paid {gained}");
        let _ = discovered;
        assert_eq!(f.screen, Screen::Playing);
    }

    #[test]
    fn going_deeper_keeps_the_run_alive() {
        let mut f = Flow::new(None);
        f.start_run(false, 0, false, Some(8));
        {
            let r = f.run.as_mut().unwrap();
            r.shards = r.need;
        }
        f.set_screen(Screen::WakeDoor);
        f.wake_door(true);
        assert_eq!(f.screen, Screen::Playing);
        let r = f.run.as_ref().unwrap();
        assert_eq!(r.need, 6);
        assert_eq!(r.depth, 2);
    }

    #[test]
    fn a_deck_run_deals_a_hand_scores_it_and_pays_more() {
        let mut f = Flow::new(Some(tmp()));
        for i in 0..8u32 {
            f.save.booklet.cards.push(Card { name: format!("c{i}"), theme: Theme::Garden, rarity: CardRarity::Vivid, dread: 1, drift: 1, depth: i, fused: None });
        }
        f.save.deck_on = true;
        f.save.deck_ids = (0..8).collect();
        f.start_run(false, 0, false, Some(3));
        assert!(f.deck.is_some());
        assert_eq!(f.deck.as_ref().unwrap().hand().iter().flatten().count(), 5);
        assert_eq!(f.hand_rank, crate::cards::HandRank::FiveOfAKind);
        assert!(f.sim.as_ref().unwrap().mods.deck_mode);
        assert!(f.sim.as_ref().unwrap().mods.abilities.iter().all(|a| a.is_some()));
        // Play it through with the bot.
        let mut bot = Bot::new(true);
        let mut frames = 0;
        while f.screen != Screen::Title && frames < 400_000 {
            frames += 1;
            if f.screen == Screen::Playing {
                let inp = bot.act(f.sim.as_ref().unwrap(), 1.0 / 30.0);
                f.update_play(&inp, 1.0 / 30.0);
                if f.screen != Screen::Playing {
                    bot = Bot::new(true);
                }
            } else {
                f.auto_decide();
            }
        }
        assert_eq!(f.screen, Screen::Title);
        assert_eq!(f.save.booklet.wakes, 1);
    }

    #[test]
    fn a_saved_deck_run_resumes_with_its_deck() {
        let path = tmp();
        let mut f = Flow::new(Some(path.clone()));
        for i in 0..5u32 {
            f.save.booklet.cards.push(Card { name: format!("c{i}"), theme: ALL_THEMES[i as usize], rarity: CardRarity::Faint, dread: 1, drift: 1, depth: i, fused: None });
        }
        f.save.deck_on = true;
        f.start_run(false, 0, false, Some(5));
        f.save_and_quit_run();
        let mut g = Flow::new(Some(path.clone()));
        g.continue_run();
        assert_eq!(g.deck.as_ref().unwrap().total(), 5);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn pacts_bind_and_pay() {
        let mut f = Flow::new(None);
        f.start_run(false, 0, false, Some(5));
        let run = f.run.as_mut().unwrap();
        let before = (run.need, run.dust_mul(), run.difficulty());
        f.screen = Screen::Pick;
        f.picks = vec![Pick::Pact(crate::pacts::Pact::ShortFuse), Pick::Pact(crate::pacts::Pact::TheLongWay)];
        f.choose_pick(0);
        f.screen = Screen::Pick;
        f.choose_pick(1);
        let run = f.run.as_ref().unwrap();
        assert_eq!(run.need, before.0 + 1);
        assert!(run.dust_mul() > before.1 * 1.4);
        assert!(run.difficulty() > before.2);
    }

    #[test]
    fn no_regrets_forbids_reroll_and_skip() {
        let mut f = Flow::new(None);
        f.start_run(false, 0, false, Some(6));
        f.run.as_mut().unwrap().pacts.push(crate::pacts::Pact::NoRegrets);
        f.screen = Screen::Pick;
        let rr = f.run.as_ref().unwrap().rerolls;
        f.reroll();
        assert_eq!(f.run.as_ref().unwrap().rerolls, rr);
        f.skip_pick();
        assert_eq!(f.screen, Screen::Pick);
    }

    #[test]
    fn a_form_starts_with_its_gift() {
        let mut f = Flow::new(None);
        f.save.booklet.nightmares = 1;
        f.save.booklet.form = crate::forms::Form::Ember;
        f.start_run(false, 0, false, Some(7));
        assert_eq!(f.run.as_ref().unwrap().abilities[0], Some(crate::run::Ability::Dash));
        let mut g = Flow::new(None);
        g.save.booklet.form = crate::forms::Form::Hare;
        g.start_run(false, 0, false, Some(7));
        assert_eq!(g.run.as_ref().unwrap().form, crate::forms::Form::Crystal);
    }

    #[test]
    fn a_shared_code_starts_the_same_dream() {
        let mut a = Flow::new(None);
        a.start_run(true, 0, false, Some(424242));
        let code = a.run_code().unwrap();
        let mut b = Flow::new(None);
        b.code_buf = crate::seedcode::clean(&code);
        assert!(b.start_from_code());
        assert_eq!(b.run.as_ref().unwrap().seed, 424242);
        assert!(b.run.as_ref().unwrap().long);
        let mut c = Flow::new(None);
        c.code_buf = "00000".into();
        assert!(!c.start_from_code() && !c.code_msg.is_empty() && c.run.is_none());
    }

    #[test]
    fn running_out_of_lucidity_wakes_you_gently_into_the_journal() {
        let mut f = Flow::new(Some(tmp()));
        f.start_run(false, 0, false, Some(21));
        f.sim.as_mut().unwrap().p.lucid.v = 0.0;
        f.sim.as_mut().unwrap().p.iframes = 0.0;
        f.sim.as_mut().unwrap().damage(dust_engine::glam::Vec3::new(500.0, 0.0, 500.0));
        f.update_play(&Input::default(), 1.0 / 30.0);
        assert_eq!(f.screen, Screen::Journal, "the night is written down first");
        assert!(f.woke_early);
        assert!(f.run.is_none() && f.report.is_some(), "the run ended like any other waking");
        let page = f.save.journal.last().expect("a page");
        assert!(page.early);
        assert_eq!(f.journal_page, f.save.journal.len() - 1);
        let words = format!("{} {}", page.lines.join(" "), page.closing).to_lowercase();
        assert!(!words.contains("death") && !words.contains("died") && !words.contains("caught"));
        // Then the usual summary.
        f.auto_decide();
        assert_eq!(f.screen, Screen::Summary);
    }

    #[test]
    fn what_happens_in_a_night_ends_up_on_its_page() {
        let mut f = Flow::new(Some(tmp()));
        f.start_run(false, 0, false, Some(5));
        {
            let r = f.run.as_mut().unwrap();
            r.log.notes.push("Seed packet".into());
            r.log.hands = 1;
            r.log.met("THE FERRYMAN");
        }
        f.do_wake();
        let page = f.save.journal.last().unwrap().clone();
        assert!(!page.early);
        let all = page.lines.join(" ");
        assert!(all.contains("Seed packet") && all.contains("the ferryman") && all.contains("once"));
        // The page is in the save file and comes back from it.
        let path = f.path.clone().unwrap();
        let back = load(&path);
        assert_eq!(back.journal.last(), Some(&page));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn nights_number_up_and_the_journal_keeps_a_limited_number() {
        let mut f = Flow::new(Some(tmp()));
        for i in 0..(crate::journal::KEEP + 5) {
            f.start_run(false, 0, false, Some(i as u64));
            f.do_wake();
        }
        assert_eq!(f.save.journal.len(), crate::journal::KEEP);
        let nights: Vec<u32> = f.save.journal.iter().map(|p| p.night).collect();
        assert!(nights.windows(2).all(|w| w[1] == w[0] + 1), "consecutive nights");
        assert_eq!(*nights.last().unwrap() as usize, crate::journal::KEEP + 5);
        if let Some(p) = f.path.clone() {
            let _ = std::fs::remove_file(p);
        }
    }

    #[test]
    fn touching_a_note_plays_a_flashback_first_unless_motion_is_reduced() {
        for reduced in [false, true] {
            let mut f = Flow::new(Some(tmp()));
            f.save.settings.reduced_motion = reduced;
            // Find a seed with a note waiting.
            let mut seed = 1;
            loop {
                f.start_run(false, 0, false, Some(seed));
                if f.sim.as_ref().unwrap().note_at.is_some() {
                    break;
                }
                seed += 1;
                assert!(seed < 200, "no note in 200 seeds");
            }
            f.read_note();
            assert_eq!(f.screen, if reduced { Screen::Note } else { Screen::Flashback });
            assert!(f.reading.is_some(), "the page is ready either way");
            if !reduced {
                f.auto_decide();
                assert_eq!(f.screen, Screen::Note);
            }
            f.close_note();
            assert_eq!(f.screen, Screen::Playing);
            assert_eq!(f.run.as_ref().unwrap().log.notes.len(), 1);
            if let Some(p) = f.path.clone() {
                let _ = std::fs::remove_file(p);
            }
        }
    }

    #[test]
    fn bots_mostly_finish_their_nights_without_losing_the_thread() {
        let mut early = 0;
        let mut total = 0;
        for seed in 0..16u64 {
            for long in [false, true] {
                let (f, _) = full_run(long, 0, seed * 13 + 1);
                total += 1;
                let e = f.save.journal.last().map_or(false, |p| p.early);
                early += e as i32;
            }
        }
        eprintln!("early wakes: {early} of {total}");
        assert!(early * 2 <= total, "{early} of {total} runs ended early");
    }
}


/// How well a dream was lived: a letter and the dust it pays.
/// A door kind by name, for screenshots (DREAMSCAPE_DOOR=hunt).
pub fn door_named(s: &str) -> crate::route::Door {
    use crate::route::Door::*;
    match s.to_ascii_lowercase().as_str() {
        "calm" => Calm,
        "hunt" => Hunt,
        "hoard" => Hoard,
        "rest" => Rest,
        "moth" => Moth,
        "red" => Red,
        _ => Plain,
    }
}

pub fn dream_rating(s: &Sim) -> (&'static str, i32) {
    let frac = |a: usize, b: usize| if b == 0 { 1.0 } else { a as f32 / b as f32 };
    let score = s.explored() * 35.0
        + frac(s.caches_got(), s.dream.caches.len()) * 20.0
        + frac(s.tokens_got(), s.dream.tokens.len()) * 20.0
        + if s.shard_taken { 15.0 } else { 0.0 }
        + if s.stats.hits == 0 { 10.0 } else { (10.0 - s.stats.hits as f32 * 3.0).max(0.0) };
    let pay = s.dream.size.pay();
    let (l, d) = if score >= 90.0 {
        ("S", 12)
    } else if score >= 72.0 {
        ("A", 8)
    } else if score >= 52.0 {
        ("B", 5)
    } else if score >= 32.0 {
        ("C", 2)
    } else {
        ("D", 0)
    };
    (l, d * pay)
}

#[cfg(test)]
mod basement_tests {
    use super::*;

    fn flow_with(notes: u32) -> Flow {
        let mut f = Flow::new(None);
        f.save.lore.save_seed = 777;
        for k in 0..notes {
            f.save.lore.found(0, k);
        }
        f
    }

    #[test]
    fn you_can_go_down_from_the_title_read_a_note_again_and_come_back() {
        let mut f = flow_with(3);
        f.descend();
        assert_eq!(f.screen, Screen::Playing);
        assert!(f.sim.as_ref().unwrap().basement.is_some());
        // Stand beside the first room's pinned note and touch it.
        let (stand, k) = {
            let sim = f.sim.as_mut().unwrap();
            let b = sim.basement.as_mut().unwrap();
            let c = b.room_centre(0).unwrap();
            sim.p.pos = c;
            b.update(c, 0.1);
            let pin = b.furn.iter().flatten().flat_map(|f| f.pins.iter()).find(|p| matches!(p.kind, crate::basement::PinKind::Note(0))).cloned().expect("a pinned note");
            (pin.at, 0)
        };
        let _ = k;
        f.sim.as_mut().unwrap().p.pos = stand;
        let mut inp = Input::default();
        inp.talk = true;
        f.update_play(&inp, 1.0 / 30.0);
        assert_eq!(f.screen, Screen::Note, "touching the note opens it");
        assert!(f.reading.is_some());
        f.close_note();
        assert_eq!(f.screen, Screen::Playing);
        assert!(f.save.lore.basement_visited.contains(&0), "the room you walked into is saved");
        f.ascend();
        assert_eq!(f.screen, Screen::Title);
        assert_eq!(f.save.lore.basement_known.len(), 3);
    }

    #[test]
    fn going_down_from_a_dream_and_up_again_returns_to_that_dream() {
        let mut f = flow_with(2);
        f.start_run(false, 0, false, Some(5));
        let seed = f.sim.as_ref().unwrap().dream.seed;
        f.descend();
        assert!(f.stash.is_some());
        f.ascend();
        assert!(f.stash.is_none());
        let sim = f.sim.as_ref().unwrap();
        assert!(sim.basement.is_none());
        assert_eq!(sim.dream.seed, seed);
        assert_eq!(f.screen, Screen::Playing);
    }

    #[test]
    fn the_shadow_in_the_deepest_room_only_speaks_once_every_note_is_read() {
        let mut f = flow_with(9);
        f.descend();
        let pin = crate::basement::Pin { kind: crate::basement::PinKind::Shadow, at: Vec3::ZERO, label: String::new(), sub: String::new() };
        f.touch_pin(pin.clone());
        assert_eq!(f.screen, Screen::Playing, "nine notes in: it only looks up");
        for k in 9..12 {
            f.save.lore.found(0, k);
        }
        f.ascend();
        f.descend();
        f.touch_pin(pin);
        assert_eq!(f.screen, Screen::Shadow, "all twelve read: it speaks");
    }
}
