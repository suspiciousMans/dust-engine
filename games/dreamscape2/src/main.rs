// DREAMSCAPE: a PS2-style dream-escape roguelike, rebuilt on the Dust engine.

mod audio;
mod basement;
mod beings;
mod chart;
mod bot;
mod cine;
mod cards;
mod deck;
mod dream;
mod effects;
mod gray;
mod sightings;
mod aging;
mod secret;
mod hints;
mod eye;
mod tutorial;
mod flow;
mod gfx;
mod journal;
mod look;
mod plate;
mod mood;
mod lucid;
mod ground;
mod forms;
mod lore;
mod moth;
mod meta;
mod packs;
mod pack_ui;
mod moments;
mod fphands;
mod hand_pics;
mod models;
mod blend;
mod pacts;
mod postcard;
mod place;
mod planes;
mod quests;
mod rng;
mod relics;
mod retention;
mod route;
mod run;
mod seedcode;
mod meet;
mod shadow;
mod shapes;
mod shop;
mod sleep;
mod notice;
mod guide;
mod story;
mod storyscript;
mod scene;
mod sim;
mod turns;
mod ui;

use anyhow::Result;
use audio::AudioOut;
use bot::Bot;
use dream::*;
use dust_engine::app::{App, Context, Game};
use dust_engine::glam::{Vec2, Vec3};
use dust_engine::glow::{self, HasContext};
use dust_engine::renderer::{BloomSettings, PostParams, Renderer, ScreenOverlay};
use dust_engine::sdl2::controller::Button as Pad;
use dust_engine::sdl2::event::Event as SdlEvent;
use dust_engine::sdl2::keyboard::Keycode as K;
use dust_engine::ui::EguiState;
use flow::*;
use retention::*;
use meta::*;
use scene::{Camera, Scene};
use sim::*;

const BLOOM: BloomSettings = BloomSettings { threshold: 0.93, knee: 0.1, intensity: 0.14, iterations: 2 };

struct Opts {
    shot: Option<String>,
    shot_at: u32,
    screen: Option<String>,
    autopilot: bool,
    seed: Option<u64>,
    mute: bool,
    long: bool,
    asc: u8,
    nightmare: bool,
}

fn opts() -> Opts {
    let get = |k: &str| std::env::var(k).ok();
    Opts {
        shot: get("DREAMSCAPE_SHOT"),
        shot_at: get("DREAMSCAPE_SHOT_AT").and_then(|v| v.parse().ok()).unwrap_or(90),
        screen: get("DREAMSCAPE_SCREEN"),
        autopilot: get("DREAMSCAPE_AUTOPILOT").is_some(),
        seed: get("DREAMSCAPE_SEED").and_then(|v| v.parse().ok()),
        mute: get("DREAMSCAPE_MUTE").is_some() || get("DREAMSCAPE_SHOT").is_some(),
        long: get("DREAMSCAPE_RUN").map_or(false, |v| v == "long"),
        asc: get("DREAMSCAPE_ASC").and_then(|v| v.parse().ok()).unwrap_or(0),
        nightmare: get("DREAMSCAPE_NIGHTMARE").is_some(),
    }
}

fn parse_foe(s: &str) -> FoeKind {
    ALL_FOES.iter().copied().find(|k| format!("{k:?}").eq_ignore_ascii_case(s)).unwrap_or(FoeKind::Pacer)
}

fn parse_theme(s: &str) -> Option<Theme> {
    let norm = |x: &str| x.to_lowercase().replace([' ', '_', '-'], "");
    ALL_THEMES.iter().copied().find(|t| norm(&format!("{t:?}")) == norm(s))
}

#[derive(Default, Clone, Copy)]
struct Nav {
    up: bool,
    down: bool,
    left: bool,
    right: bool,
    ok: bool,
    back: bool,
}

struct Dreamscape {
    flow: Flow,
    opts: Opts,
    scene: Option<Scene>,
    renderer: Option<Renderer>,
    egui: Option<EguiState>,
    fonts_ready: bool,
    audio: AudioOut,
    cam: Camera,
    menu_sim: Option<(Sim, usize)>,
    wall: f32,
    frame: u32,
    /// Your hands at the bottom of the screen (fphands.rs).
    fp: fphands::Hands,
    /// The hand-emote wheel (hold V).
    wheel: fphands::Wheel,
    /// The claymation dream's camera, held a pose at a time: (12 fps step, pos, target).
    clay_cam: Option<(f32, Vec3, Vec3)>,
    flash: f32,
    last_screen: Screen,
    bot: Bot,
    auto_wait: f32,
    snap_cam: bool,
    mouse_captured: bool,
    mouse_skip: u8,
    settings_seen: Settings,
    res_applied: f32,
    /// The flashback's camera path, built when one begins.
    cine: Option<cine::Cine>,
    /// Debug: switch to photo mode at this frame.
    photo_at: Option<u32>,
}

impl Dreamscape {
    fn new() -> Self {
        let o = opts();
        let path = if o.shot.is_some() && std::env::var("DREAMSCAPE_SAVE").is_err() { None } else { Some(save_path()) };
        let mut flow = Flow::new(path);
        if (o.autopilot || o.shot.is_some()) && std::env::var("DREAMSCAPE_HINTS").is_err() {
            flow.save.settings.hints = false;
        }
        let settings = flow.save.settings.clone();
        scene::set_color_safe(settings.color_safe);
        Dreamscape {
            audio: AudioOut::new(o.mute),
            flow, opts: o, scene: None, renderer: None, egui: None, fonts_ready: false, cam: Camera::new(), menu_sim: None, wall: 0.0, fp: fphands::Hands::new(), wheel: fphands::Wheel::new(), clay_cam: None,
            frame: 0, flash: 0.0, last_screen: Screen::Help, bot: Bot::new(true), auto_wait: 0.0, snap_cam: true, mouse_captured: false, mouse_skip: 0, settings_seen: settings,
            res_applied: -1.0, cine: None, photo_at: std::env::var("DREAMSCAPE_PHOTO_AT").ok().and_then(|v| v.parse().ok()),
        }
    }

    fn nav(&self, ctx: &Context) -> Nav {
        let i = &ctx.input;
        let pad = |b: Pad| i.controller_just_pressed(b);
        Nav {
            up: i.just_pressed(K::Up) || i.just_pressed(K::W) || pad(Pad::DPadUp),
            down: i.just_pressed(K::Down) || i.just_pressed(K::S) || pad(Pad::DPadDown),
            left: i.just_pressed(K::Left) || i.just_pressed(K::A) || pad(Pad::DPadLeft),
            right: i.just_pressed(K::Right) || i.just_pressed(K::D) || pad(Pad::DPadRight),
            ok: i.just_pressed(K::Return) || i.just_pressed(K::KpEnter) || i.just_pressed(K::Space) || pad(Pad::A),
            back: i.just_pressed(K::Escape) || pad(Pad::B) || pad(Pad::Back),
        }
    }

    fn game_input(&self, ctx: &Context) -> Input {
        let i = &ctx.input;
        let down = |k: K| i.is_key_down(k);
        let mut mv = Vec2::ZERO;
        if down(K::W) || down(K::Up) {
            mv.y += 1.0;
        }
        if down(K::S) || down(K::Down) {
            mv.y -= 1.0;
        }
        if down(K::D) || down(K::Right) {
            mv.x += 1.0;
        }
        if down(K::A) || down(K::Left) {
            mv.x -= 1.0;
        }
        let (sx, sy) = i.left_stick();
        if sx.abs() > 0.2 || sy.abs() > 0.2 {
            mv = Vec2::new(sx, -sy);
        }
        if mv.length() > 1.0 {
            mv = mv.normalize();
        }
        let pad = |b: Pad| i.controller_just_pressed(b);
        Input {
            mv,
            view: Vec2::new(0.0, -1.0),
            jump: i.just_pressed(K::Space) || pad(Pad::A),
            strike: i.just_pressed(K::F) || pad(Pad::B),
            shift: i.just_pressed(K::Q) || pad(Pad::RightStick),
            talk: i.just_pressed(K::T) || i.just_pressed(K::Return) || pad(Pad::DPadUp),
            hands: i.just_pressed(K::H) || pad(Pad::LeftStick),
            calm: i.is_key_down(K::L) || i.controller_button_down(Pad::DPadDown),
            ability: [
                i.just_pressed(K::LShift) || i.just_pressed(K::RShift) || i.just_pressed(K::Num1) || pad(Pad::X) || pad(Pad::LeftShoulder),
                i.just_pressed(K::E) || i.just_pressed(K::Num2) || pad(Pad::Y) || pad(Pad::RightShoulder),
                i.just_pressed(K::Num3),
                i.just_pressed(K::Num4),
                i.just_pressed(K::Num5),
            ],
        }
    }

    // ------------------------------------------------------------ menus

    fn title_step(&mut self, n: Nav, ctx: &mut Context) {
        let rows = ui::title_rows(&self.flow);
        let len = rows.len();
        let f = &mut self.flow;
        let mut moved = false;
        if n.down {
            for _ in 0..len {
                f.cursor = (f.cursor + 1) % len;
                if rows[f.cursor].enabled {
                    break;
                }
            }
            moved = true;
        }
        if n.up {
            for _ in 0..len {
                f.cursor = (f.cursor + len - 1) % len;
                if rows[f.cursor].enabled {
                    break;
                }
            }
            moved = true;
        }
        if moved {
            f.sfx.push(Sfx::Select);
        }
        let dx = n.right as i32 - n.left as i32;
        let id = rows[f.cursor].label.clone();
        if dx != 0 {
            match id.as_str() {
                "NEW RUN" => {
                    f.title_long = !f.title_long;
                    f.sfx.push(Sfx::Select);
                }
                "ASCENSION" => {
                    let max = f.save.booklet.ascension_unlocked as i32;
                    f.title_asc = (f.title_asc as i32 + dx).clamp(0, max) as u8;
                    f.sfx.push(Sfx::Select);
                }
                "COMPANION" => {
                    f.save.lore.companion = f.save.lore.next_companion();
                    f.sfx.push(Sfx::Select);
                    f.persist();
                }
                "FORM" => {
                    let c = f.save.booklet.codex();
                    f.save.booklet.form = f.save.booklet.form.cycle(&c, dx);
                    f.sfx.push(Sfx::Select);
                    f.persist();
                }
                "DECK" if !f.save.booklet.cards.is_empty() => {
                    f.save.deck_on = !f.save.deck_on;
                    f.sfx.push(Sfx::Select);
                    f.persist();
                }
                _ => {}
            }
        }
        if n.ok {
            f.sfx.push(Sfx::Confirm);
            match id.as_str() {
                "CONTINUE" if f.can_continue() => f.continue_run(),
                "NEW RUN" => f.start_run(f.title_long, 0, false, None),
                "ASCENSION" if f.save.booklet.ascension_unlocked > 0 => f.start_run(true, f.title_asc, false, None),
                "TODAY'S DREAM" => f.start_run(f.title_long, 0, true, None),
                "DECK" if !f.save.booklet.cards.is_empty() => {
                    f.save.deck_on = true;
                    f.loadout_cursor = 0;
                    f.set_screen(Screen::Loadout);
                }
                "MEMORIES" => {
                    f.memory_dreamer = 0;
                    f.set_screen(Screen::Memories);
                }
                "GO DOWN" => f.descend(),
                "DREAM CODE" => {
                    f.code_buf.clear();
                    f.code_msg.clear();
                    f.set_screen(Screen::Code);
                }
                "LUCID STORE" => f.set_screen(Screen::Store),
                "BOOKLET" => {
                    f.page = 0;
                    f.set_screen(Screen::Booklet)
                }
                "CODEX" => {
                    f.page = 0;
                    f.set_screen(Screen::Codex)
                }
                "ACHIEVEMENTS" => f.set_screen(Screen::Achievements),
                "SETTINGS" => f.set_screen(Screen::Settings),
                "QUIT" => ctx.should_quit = true,
                _ => {}
            }
        }
        if ctx.input.just_pressed(K::F1) {
            f.set_screen(Screen::Help);
        }
    }

    fn store_step(&mut self, n: Nav, ctx: &mut Context) {
        let f = &mut self.flow;
        let q = ctx.input.just_pressed(K::Q) || ctx.input.controller_just_pressed(Pad::LeftShoulder);
        let e = ctx.input.just_pressed(K::E) || ctx.input.controller_just_pressed(Pad::RightShoulder);
        if q || e {
            let tabs = ui::STORE_TABS.len();
            f.store_tab = if e { (f.store_tab + 1) % tabs } else { (f.store_tab + tabs - 1) % tabs };
            f.cursor = 0;
            f.sfx.push(Sfx::Select);
            return;
        }
        let date = f.date.clone();
        let salt = (self.wall * 1000.0) as u64;
        match f.store_tab {
            1 => {
                let len = f.save.relics.len() + 1;
                if n.right || n.down {
                    f.cursor = if n.down && f.cursor == 0 { 1.min(len - 1) } else { (f.cursor + if n.down { 5 } else { 1 }).min(len - 1) };
                    f.sfx.push(Sfx::Select);
                }
                if n.left || n.up {
                    f.cursor = if n.up { f.cursor.saturating_sub(5) } else { f.cursor.saturating_sub(1) };
                    f.sfx.push(Sfx::Select);
                }
                if n.ok {
                    if f.cursor == 0 {
                        match f.save.pull_relic(&date, salt) {
                            Ok(idx) => {
                                let r = f.save.relics[idx].clone();
                                f.cursor = idx + 1;
                                f.sfx.push(Sfx::Buy);
                                f.toast(format!("{}{}", r.name, if r.foil { "  (FOIL)" } else { "" }), format!("{}: {}", r.rarity.name(), r.summary()), 4.0);
                                let ach = f.save.booklet.check_achievements(None);
                                f.persist();
                                for id in ach {
                                    if let Some(a) = ACHIEVEMENTS.iter().find(|a| a.id == id) {
                                        f.toast(format!("ACHIEVEMENT: {}", a.name), a.text, 4.0);
                                    }
                                }
                            }
                            Err(why) => {
                                f.sfx.push(Sfx::Deny);
                                f.toast("THE MOTH SHAKES ITS HEAD", why, 2.0);
                            }
                        }
                    } else if let Some(r) = f.save.relics.get(f.cursor - 1) {
                        let id = r.id;
                        f.save.equip(id);
                        f.sfx.push(Sfx::Confirm);
                        f.persist();
                    }
                }
                if ctx.input.just_pressed(K::X) && f.cursor >= 1 {
                    if let Some(r) = f.save.relics.get(f.cursor - 1) {
                        let id = r.id;
                        match f.save.scrap_relic(id) {
                            Ok(d) => {
                                f.toast("SCRAPPED", format!("+{d} dust"), 2.0);
                                f.cursor = f.cursor.saturating_sub(1);
                                f.persist();
                            }
                            Err(why) => f.toast("NOT THAT ONE", why, 2.0),
                        }
                    }
                }
            }
            2 => {
                let len = 3;
                if n.down {
                    f.cursor = (f.cursor + 1) % len;
                    f.sfx.push(Sfx::Select);
                }
                if n.up {
                    f.cursor = (f.cursor + len - 1) % len;
                    f.sfx.push(Sfx::Select);
                }
                let themes = retention::pullable_themes().len();
                if f.cursor == 2 && (n.left || n.right) {
                    f.store_theme = if n.right { (f.store_theme + 1) % themes } else { (f.store_theme + themes - 1) % themes };
                    f.sfx.push(Sfx::Select);
                }
                if n.ok {
                    let res = match f.cursor {
                        0 => f.save.pull_card(&date, salt),
                        1 => f.save.claim_fortune(&date),
                        _ => {
                            let th = retention::pullable_themes()[f.store_theme % themes];
                            f.save.redeem_spark(th)
                        }
                    };
                    match res {
                        Ok(idx) => {
                            let c = f.save.booklet.cards[idx].clone();
                            f.sfx.push(Sfx::CardFlip);
                            f.toast(c.name.clone(), format!("{} · {}{}", c.rarity.name(), c.theme.spec().name, ""), 4.0);
                            let ach = f.save.booklet.check_achievements(None);
                            f.persist();
                            for id in ach {
                                if let Some(a) = ACHIEVEMENTS.iter().find(|a| a.id == id) {
                                    f.toast(format!("ACHIEVEMENT: {}", a.name), a.text, 4.0);
                                }
                            }
                        }
                        Err(why) => {
                            f.sfx.push(Sfx::Deny);
                            f.toast("NOT NOW", why, 2.0);
                        }
                    }
                }
            }
            3 => {
                if n.ok {
                    match f.save.scratch_ticket(&date, salt) {
                        Ok(o) => {
                            f.sfx.push(Sfx::Buy);
                            f.toast(o.text, o.sub, 3.5);
                            f.persist();
                        }
                        Err(why) => {
                            f.sfx.push(Sfx::Deny);
                            f.toast("NO TICKETS", why, 2.0);
                        }
                    }
                }
            }
            _ => self.perks_step(n),
        }
        let f = &mut self.flow;
        if n.back {
            f.sfx.push(Sfx::Back);
            f.set_screen(Screen::Title);
        }
    }

    fn perks_step(&mut self, n: Nav) {
        let f = &mut self.flow;
        let len = STORE.len();
        if n.down {
            f.cursor = (f.cursor + 1) % len;
            f.sfx.push(Sfx::Select);
        }
        if n.up {
            f.cursor = (f.cursor + len - 1) % len;
            f.sfx.push(Sfx::Select);
        }
        if n.ok {
            let it = &STORE[f.cursor];
            let b = &mut f.save.booklet;
            let owned = !it.perk && b.cosmetics.iter().any(|c| c == it.id);
            if owned {
                match it.id {
                    "eye_moss" => b.eye = if b.eye == 1 { 0 } else { 1 },
                    "eye_violet" => b.eye = if b.eye == 2 { 0 } else { 2 },
                    "ink_cyan" => b.ink = if b.ink == 1 { 0 } else { 1 },
                    "ink_rose" => b.ink = if b.ink == 2 { 0 } else { 2 },
                    "ink_gold" => b.ink = if b.ink == 3 { 0 } else { 3 },
                    _ => {}
                }
                f.sfx.push(Sfx::Confirm);
                f.persist();
            } else {
                match b.buy(it.id) {
                    Ok(()) => {
                        f.sfx.push(Sfx::Buy);
                        let ach = f.save.booklet.check_achievements(None);
                        f.persist();
                        for id in ach {
                            if let Some(a) = ACHIEVEMENTS.iter().find(|a| a.id == id) {
                                f.toast(format!("ACHIEVEMENT: {}", a.name), a.text, 4.0);
                            }
                        }
                    }
                    Err(why) => {
                        f.sfx.push(Sfx::Deny);
                        f.toast("THE MOTH SHAKES ITS HEAD", why, 2.0);
                    }
                }
            }
        }
    }

    fn menu_step(&mut self, n: Nav, ctx: &mut Context) {
        let f = &mut self.flow;
        let back_to = |f: &Flow| if f.prev == Screen::Pause { Screen::Pause } else { Screen::Title };
        match f.screen {
            Screen::Title => self.title_step(n, ctx),
            Screen::Pick => {
                let len = f.picks.len().max(1);
                if n.right {
                    f.cursor = (f.cursor + 1) % len;
                    f.sfx.push(Sfx::Select);
                }
                if n.left {
                    f.cursor = (f.cursor + len - 1) % len;
                    f.sfx.push(Sfx::Select);
                }
                for (i, k) in [K::Num1, K::Num2, K::Num3, K::Num4].iter().enumerate() {
                    if ctx.input.just_pressed(*k) && i < f.picks.len() {
                        f.choose_pick(i);
                        return;
                    }
                }
                if n.ok && f.screen_t > 0.25 {
                    let c = f.cursor;
                    f.choose_pick(c);
                } else if ctx.input.just_pressed(K::R) || ctx.input.controller_just_pressed(Pad::LeftShoulder) {
                    f.reroll();
                } else if ctx.input.just_pressed(K::X) || ctx.input.controller_just_pressed(Pad::Y) {
                    f.skip_pick();
                }
            }
            Screen::Moth => {
                let rows = f.moth_stock.len() + 2;
                if n.up { f.cursor = (f.cursor + rows - 1) % rows; f.sfx.push(Sfx::Select); }
                if n.down { f.cursor = (f.cursor + 1) % rows; f.sfx.push(Sfx::Select); }
                if n.ok && f.screen_t > 0.3 { let c = f.cursor; f.moth_choose(c); }
            }
            Screen::Event => {
                if n.up || n.down {
                    f.cursor = 1 - f.cursor.min(1);
                    f.sfx.push(Sfx::Select);
                }
                if n.ok && f.screen_t > 0.3 {
                    let b = f.cursor == 1;
                    f.sfx.push(Sfx::Confirm);
                    f.choose_event(b);
                }
            }
            Screen::WakeDoor => {
                if n.up || n.down {
                    f.cursor = 1 - f.cursor.min(1);
                    f.sfx.push(Sfx::Select);
                }
                if n.ok && f.screen_t > 0.5 {
                    let deeper = f.cursor == 1;
                    f.wake_door(deeper);
                }
            }
            Screen::Summary => {
                if n.ok && f.screen_t > 0.4 {
                    f.sfx.push(Sfx::Confirm);
                    if f.offers.is_empty() {
                        f.to_title();
                    } else {
                        f.cursor = 0;
                        f.set_screen(Screen::Packs);
                    }
                }
            }
            Screen::Packs => {
                let n_offers = f.offers.len().max(1);
                if n.right || n.down {
                    f.cursor = (f.cursor + 1) % n_offers;
                    f.sfx.push(Sfx::Select);
                }
                if n.left || n.up {
                    f.cursor = (f.cursor + n_offers - 1) % n_offers;
                    f.sfx.push(Sfx::Select);
                }
                if n.ok && f.screen_t > 0.4 {
                    let i = f.cursor.min(n_offers - 1);
                    f.open_pack(i);
                }
            }
            Screen::Cards => {
                // The opening plays by itself: a rip, then a flip at each beat.
                let times = crate::pack_ui::reveal_times(&f.opened);
                let t = f.opening_t();
                if !f.opening_skip && t >= crate::pack_ui::TEAR_TIME * crate::pack_ui::RIP_AT && f.reveal == 0 {
                    f.sfx.push(Sfx::Confirm);
                    f.reveal = 1;
                }
                let flipped = crate::pack_ui::flips_done(&times, t);
                while !f.opening_skip && f.reveal >= 1 && f.reveal - 1 < flipped {
                    f.sfx.push(Sfx::CardFlip);
                    f.reveal += 1;
                }
                if n.ok {
                    if flipped < f.opened.len() {
                        f.opening_skip = true;
                        f.sfx.push(Sfx::CardFlip);
                    } else if f.screen_t > 0.3 {
                        f.sfx.push(Sfx::Confirm);
                        f.to_title();
                    }
                }
                if n.back {
                    f.to_title();
                }
            }
            Screen::Store => self.store_step(n, ctx),
            Screen::Booklet => {
                let pages = ((f.save.booklet.cards.len() + 7) / 8).max(1);
                if n.right {
                    f.page = (f.page + 1) % pages;
                    f.sfx.push(Sfx::Select);
                }
                if n.left {
                    f.page = (f.page + pages - 1) % pages;
                    f.sfx.push(Sfx::Select);
                }
                if n.back {
                    f.sfx.push(Sfx::Back);
                    f.set_screen(Screen::Title);
                }
            }
            Screen::Loadout => {
                let len = f.save.booklet.cards.len().max(1);
                if n.right {
                    f.loadout_cursor = (f.loadout_cursor + 1) % len;
                    f.sfx.push(Sfx::Select);
                }
                if n.left {
                    f.loadout_cursor = (f.loadout_cursor + len - 1) % len;
                    f.sfx.push(Sfx::Select);
                }
                if n.down {
                    f.loadout_cursor = (f.loadout_cursor + 4).min(len - 1);
                    f.sfx.push(Sfx::Select);
                }
                if n.up {
                    f.loadout_cursor = f.loadout_cursor.saturating_sub(4);
                    f.sfx.push(Sfx::Select);
                }
                if n.ok && !f.save.booklet.cards.is_empty() {
                    let id = f.loadout_cursor as u32;
                    if crate::deck::toggle(&mut f.save.deck_ids, id) {
                        f.sfx.push(Sfx::Confirm);
                    } else {
                        f.sfx.push(Sfx::Deny);
                        f.toast("THE DECK IS FULL", "Twelve cards at most.", 2.0);
                    }
                }
                if n.back {
                    f.sfx.push(Sfx::Back);
                    let owned = f.save.booklet.cards.len();
                    if !crate::deck::valid(f.save.deck_ids.len(), owned) {
                        f.toast("THE DECK IS TOO SMALL", "It will use your best cards instead.", 3.0);
                        f.save.deck_ids.clear();
                    }
                    f.persist();
                    f.set_screen(Screen::Title);
                }
            }
            Screen::Codex => {
                let pages = ui::codex_pages();
                if n.right {
                    f.page = (f.page + 1) % pages;
                    f.sfx.push(Sfx::Select);
                }
                if n.left {
                    f.page = (f.page + pages - 1) % pages;
                    f.sfx.push(Sfx::Select);
                }
                if n.back || n.ok {
                    f.sfx.push(Sfx::Back);
                    f.set_screen(Screen::Title);
                }
            }
            Screen::Achievements => {
                if n.back || n.ok {
                    f.sfx.push(Sfx::Back);
                    f.set_screen(Screen::Title);
                }
            }
            Screen::Code => {
                if n.back {
                    f.sfx.push(Sfx::Back);
                    f.set_screen(Screen::Title);
                } else {
                    const KEYS: [(K, char); 36] = [(K::A,'A'),(K::B,'B'),(K::C,'C'),(K::D,'D'),(K::E,'E'),(K::F,'F'),(K::G,'G'),(K::H,'H'),(K::I,'I'),(K::J,'J'),(K::K,'K'),(K::L,'L'),(K::M,'M'),(K::N,'N'),(K::O,'O'),(K::P,'P'),(K::Q,'Q'),(K::R,'R'),(K::S,'S'),(K::T,'T'),(K::U,'U'),(K::V,'V'),(K::W,'W'),(K::X,'X'),(K::Y,'Y'),(K::Z,'Z'),(K::Num0,'0'),(K::Num1,'1'),(K::Num2,'2'),(K::Num3,'3'),(K::Num4,'4'),(K::Num5,'5'),(K::Num6,'6'),(K::Num7,'7'),(K::Num8,'8'),(K::Num9,'9')];
                    for (k, c) in KEYS {
                        if ctx.input.just_pressed(k) && crate::seedcode::push(&mut f.code_buf, c) {
                            f.code_msg.clear();
                            f.sfx.push(Sfx::Select);
                        }
                    }
                    if ctx.input.just_pressed(K::Backspace) {
                        f.code_buf.pop();
                        f.code_msg.clear();
                    }
                    if ctx.input.just_pressed(K::Return) || ctx.input.just_pressed(K::KpEnter) {
                        f.start_from_code();
                    }
                }
            }
            Screen::Memories => {
                // The dreamers, then the journal's nights, then your finds (effects and sightings).
                let tabs = lore::DREAMERS + 2;
                if n.left {
                    f.memory_dreamer = (f.memory_dreamer + tabs - 1) % tabs;
                    f.sfx.push(Sfx::Select);
                }
                if n.right {
                    f.memory_dreamer = (f.memory_dreamer + 1) % tabs;
                    f.sfx.push(Sfx::Select);
                }
                if f.memory_dreamer == lore::DREAMERS {
                    let last = f.save.journal.len().saturating_sub(1);
                    if n.up {
                        f.journal_page = f.journal_page.saturating_sub(1);
                        f.sfx.push(Sfx::Select);
                    }
                    if n.down {
                        f.journal_page = (f.journal_page + 1).min(last);
                        f.sfx.push(Sfx::Select);
                    }
                    f.journal_page = f.journal_page.min(last);
                }
                if n.back {
                    f.sfx.push(Sfx::Back);
                    f.set_screen(Screen::Title);
                }
            }
            Screen::Ending => {
                if f.screen_t >= lore::CREDITS_AT && n.ok {
                    f.after_ending();
                }
            }
            Screen::Help => {
                if n.back || n.ok {
                    f.sfx.push(Sfx::Back);
                    let to = back_to(f);
                    f.set_screen(to);
                }
            }
            Screen::Settings => {
                let rows = ui::settings_rows(&f.save.settings).len();
                if n.down {
                    f.cursor = (f.cursor + 1) % rows;
                    f.sfx.push(Sfx::Select);
                }
                if n.up {
                    f.cursor = (f.cursor + rows - 1) % rows;
                    f.sfx.push(Sfx::Select);
                }
                let dx = n.right as i32 as f32 - n.left as i32 as f32;
                let s = &mut f.save.settings;
                if dx != 0.0 || n.ok {
                    let step = 0.1 * dx;
                    match f.cursor {
                        0 => s.music = (s.music + step).clamp(0.0, 1.0),
                        1 => s.sfx = (s.sfx + step).clamp(0.0, 1.0),
                        2 => s.grain = (s.grain + step).clamp(0.0, 1.0),
                        3 => s.vignette = (s.vignette + step).clamp(0.0, 1.0),
                        4 => s.res_scale = (s.res_scale + step * 0.5).clamp(0.3, 1.0),
                        5 => s.reduced_motion = !s.reduced_motion,
                        6 => s.hints = !s.hints,
                        7 => s.thread = !s.thread,
                        8 => s.hum = !s.hum,
                        9 => {
                            let n = crate::mood::CHOICES.len() as i32;
                            s.look_style = (s.look_style as i32 + if dx < 0.0 { -1 } else { 1 }).rem_euclid(n) as u8;
                        }
                        10 => s.look_speed = (s.look_speed + step).clamp(0.0, 1.0),
                        11 => s.invert_look = !s.invert_look,
                        12 => s.fov = (s.fov + 5.0 * dx).clamp(60.0, 110.0),
                        13 => s.head_bob = !s.head_bob,
                        14 => s.shake = (s.shake + step).clamp(0.0, 1.0),
                        15 => s.crosshair = (s.crosshair as i32 + if dx < 0.0 { -1 } else { 1 }).rem_euclid(3) as u8,
                        16 => {
                            s.color_safe = !s.color_safe;
                            scene::set_color_safe(s.color_safe);
                        }
                        _ => {
                            if n.ok {
                                f.commit_settings();
                                let to = back_to(f);
                                f.set_screen(to);
                            }
                        }
                    }
                    if dx != 0.0 || f.cursor < rows - 1 {
                        f.sfx.push(Sfx::Select);
                    }
                }
                if n.back {
                    f.commit_settings();
                    let to = back_to(f);
                    f.set_screen(to);
                }
            }
            Screen::Pause => {
                if n.down {
                    f.cursor = (f.cursor + 1) % 4;
                    f.sfx.push(Sfx::Select);
                }
                if n.up {
                    f.cursor = (f.cursor + 3) % 4;
                    f.sfx.push(Sfx::Select);
                }
                if n.back {
                    f.set_screen(Screen::Playing);
                } else if n.ok {
                    match f.cursor {
                        0 => f.set_screen(Screen::Playing),
                        1 => f.set_screen(Screen::Help),
                        2 => f.set_screen(Screen::Settings),
                        _ => f.save_and_quit_run(),
                    }
                }
            }
            Screen::Flashback => {
                let click = ctx.input.button_just_pressed(dust_engine::sdl2::mouse::MouseButton::Left);
                if f.screen_t >= cine::SECS || (f.screen_t > 0.25 && (n.ok || n.back || click)) {
                    self.cine = None;
                    f.set_screen(Screen::Note);
                }
            }
            Screen::Journal => {
                let click = ctx.input.button_just_pressed(dust_engine::sdl2::mouse::MouseButton::Left);
                if (n.ok || click) && f.screen_t > 0.2 {
                    let total = f.save.journal.get(f.journal_page).map_or(0.0, journal::total_secs);
                    if f.screen_t >= total {
                        f.sfx.push(Sfx::Confirm);
                        f.set_screen(Screen::Summary);
                    } else {
                        f.screen_t = total;
                    }
                }
                if n.back && f.screen_t > 0.2 {
                    f.set_screen(Screen::Summary);
                }
            }
            Screen::Photo => {}
            Screen::Note => {
                if f.screen_t > 0.7 && (n.ok || n.back || ctx.input.button_just_pressed(dust_engine::sdl2::mouse::MouseButton::Left)) {
                    f.close_note();
                }
            }
            Screen::Shadow | Screen::Meet => {}
            Screen::Playing => {}
        }
    }

    /// Photo mode: look around from your eyes, zoom, choose a look, take the picture.
    fn photo_step(&mut self, ctx: &mut Context, dt: f32, interactive: bool) {
        let i = &ctx.input;
        let f = &mut self.flow;
        f.photo.shutter = (f.photo.shutter - dt * 2.5).max(0.0);
        if let Some((_, left)) = f.photo.note.as_mut() {
            *left -= dt;
        }
        if f.photo.note.as_ref().map_or(false, |n| n.1 <= 0.0) {
            f.photo.note = None;
        }
        if !interactive {
            // Debug: take the picture on the frame the screenshot is taken.
            if std::env::var("DREAMSCAPE_PHOTO_SAVE").is_ok() && self.frame + 20 == self.opts.shot_at {
                f.photo.capture = true;
            }
            return;
        }
        use dust_engine::sdl2::mouse::MouseButton as Mb;
        let down = |k: K| i.is_key_down(k);
        let (mut dyaw, mut dpitch) = (0.0f32, 0.0f32);
        if i.is_button_down(Mb::Right) || i.is_button_down(Mb::Left) {
            let (dx, dy) = i.mouse_delta();
            dyaw += dx as f32 * 0.006;
            dpitch -= dy as f32 * 0.004;
        }
        dyaw += ((down(K::D) || down(K::Right) || down(K::C)) as i32 - (down(K::A) || down(K::Left) || down(K::Z)) as i32) as f32 * 1.6 * dt;
        dpitch += ((down(K::W) || down(K::Up)) as i32 - (down(K::S) || down(K::Down)) as i32) as f32 * 1.0 * dt;
        let (rx, ry) = i.right_stick();
        if rx.abs() > 0.2 {
            dyaw += rx * 2.0 * dt;
        }
        if ry.abs() > 0.2 {
            dpitch -= ry * 1.2 * dt;
        }
        let mut zoom = 0.9f32.powi(i.mouse_wheel());
        zoom *= 1.0 + ((down(K::E)) as i32 - (down(K::Q)) as i32) as f32 * 1.4 * dt;
        f.photo.look(dyaw, dpitch, zoom);
        let pad = |b: Pad| i.controller_just_pressed(b);
        if i.just_pressed(K::F) || i.just_pressed(K::Tab) || pad(Pad::RightShoulder) {
            f.photo.filter = f.photo.filter.next(1);
            f.sfx.push(Sfx::Select);
        }
        if pad(Pad::LeftShoulder) {
            f.photo.filter = f.photo.filter.next(-1);
            f.sfx.push(Sfx::Select);
        }
        for (k, n) in [(K::Num1, 0), (K::Num2, 1), (K::Num3, 2), (K::Num4, 3), (K::Num5, 4)] {
            if i.just_pressed(k) {
                f.photo.filter = postcard::FILTERS[n];
                f.sfx.push(Sfx::Select);
            }
        }
        if i.just_pressed(K::Return) || i.just_pressed(K::Space) || pad(Pad::A) {
            f.photo.capture = true;
        }
        if i.just_pressed(K::P) || i.just_pressed(K::Escape) || pad(Pad::B) || pad(Pad::Start) {
            f.sfx.push(Sfx::Back);
            f.photo.capture = false;
            f.set_screen(Screen::Playing);
        }
    }

    /// Save the frame just drawn as a postcard.
    fn keep_postcard(&mut self, px: &[u8], size: (u32, u32)) {
        let f = &mut self.flow;
        let name = f.sim.as_ref().map_or("dream".to_string(), |s| s.dream.name.clone());
        let file = postcard::file_name(f.save.postcards + 1, &f.date, &name);
        let dir = postcard::postcards_dir(&f.path.clone().unwrap_or_else(save_path));
        let shown = postcard::encode_png(px, size.0, size.1).and_then(|png| postcard::keep(&dir, &file, &png));
        f.photo.capture = false;
        f.photo.shutter = 1.0;
        match shown {
            Ok(s) => {
                log::info!("postcard: {s}");
                f.save.postcards += 1;
                f.persist();
                f.photo.note = Some((s, 4.5));
                f.sfx.push(Sfx::Confirm);
            }
            Err(e) => {
                log::warn!("postcard failed: {e}");
                f.photo.note = Some((format!("could not keep it: {e}"), 4.5));
                f.sfx.push(Sfx::Deny);
            }
        }
    }

    // ------------------------------------------------------------ debug setup

    fn apply_debug_screen(&mut self, which: &str) {
        let f = &mut self.flow;
        f.save.booklet.ascension_unlocked = f.save.booklet.ascension_unlocked.max(self.opts.asc);
        if let Ok(t) = std::env::var("DREAMSCAPE_THEME") {
            f.debug_theme = parse_theme(&t);
        }
        if let Some(v) = std::env::var("DREAMSCAPE_SAVESEED").ok().and_then(|v| v.parse::<u64>().ok()) {
            f.save.lore.save_seed = v;
        }
        f.debug_place = std::env::var("DREAMSCAPE_PLACE").ok().and_then(|v| v.parse::<usize>().ok());
        if let Ok(d) = std::env::var("DREAMSCAPE_DEPTH") {
            f.debug_depth = d.parse().ok();
        }
        if self.opts.nightmare {
            f.debug_depth = Some(5);
        }
        let seed = self.opts.seed;
        match which {
            "title" => {}
            "play" | "pick" | "moth" | "event" | "wake" | "summary" | "cards" | "packs" | "pause" | "nightmare" | "journal" => {
                // Debug: you have already read this many of your own notes (so the next is yours).
                if let Some(n) = std::env::var("DREAMSCAPE_OWN").ok().and_then(|v| v.parse::<u32>().ok()) {
                    for k in 0..n.min(12) {
                        f.save.lore.found(0, k);
                    }
                    f.save.lore.dry = 2;
                }
                f.start_run(self.opts.long, self.opts.asc, false, Some(seed.unwrap_or(7)));
                // Debug: stand this many cells' worth of steps from the dream's note.
                if let Some(d) = std::env::var("DREAMSCAPE_NOTE_NEAR").ok().and_then(|v| v.parse::<f32>().ok()) {
                    if let Some(sim) = f.sim.as_mut() {
                        if let Some(t) = sim.story_target() {
                            let g = &sim.dream.grid;
                            let (cx, cz) = crate::sim::cell_of(t.x, t.z);
                            let mut best = (cx, cz);
                            'f: for r in (if d <= 0.0 { 7 } else { 1 })..6 {
                                for (dx, dz) in [(0, r), (r, 0), (-r, 0), (0, -r)] {
                                    if g.floor(cx + dx, cz + dz) && ((dx * dx + dz * dz) as f32).sqrt() * crate::dream::CELL >= d {
                                        best = (cx + dx, cz + dz);
                                        break 'f;
                                    }
                                }
                            }
                            let (x, z) = Dream::center((best.0 as usize, best.1 as usize));
                            sim.p.pos = dust_engine::glam::Vec3::new(x, 0.0, z);
                            sim.p.dir = dust_engine::glam::Vec2::new(t.x - x, t.z - z).normalize_or_zero();
                        }
                    }
                }
                // Debug: a fear in front of you; a piece of your place; the shadow at a distance; the last talk.
                if let Ok(v) = std::env::var("DREAMSCAPE_FOE_NEAR") {
                    if let Some(sim) = f.sim.as_mut() {
                        sim.debug_foe_near(parse_foe(&v));
                        if let Some(c) = std::env::var("DREAMSCAPE_CALM_AT").ok().and_then(|v| v.parse::<f32>().ok()) {
                            if let Some(fo) = sim.foes.last_mut() {
                                fo.calm = c;
                            }
                        }
                    }
                }
                // Debug: use an ability at once (DREAMSCAPE_USE=Skylook); stand by an exit and face it
                // (DREAMSCAPE_EXIT_NEAR=i); take the shard now, to see its pick (DREAMSCAPE_SHARD_NOW=1).
                if let Ok(v) = std::env::var("DREAMSCAPE_USE") {
                    if let Some(sim) = f.sim.as_mut() {
                        if let Some(a) = crate::run::ALL_ABILITIES.iter().copied().find(|a| format!("{a:?}").eq_ignore_ascii_case(&v)) {
                            sim.mods.abilities[0] = Some(a);
                            if let Some(r) = f.run.as_mut() {
                                r.abilities[0] = Some(a);
                            }
                            sim.turns.clear();
                            sim.use_ability(0);
                        }
                    }
                }
                if let Some(i) = std::env::var("DREAMSCAPE_EXIT_NEAR").ok().and_then(|v| v.parse::<usize>().ok()) {
                    if let Some(sim) = f.sim.as_mut() {
                        if let Some(e) = sim.dream.exits.get(i.min(sim.dream.exits.len().saturating_sub(1))).copied() {
                            let g = &sim.dream.grid;
                            let dist = g.dists(e.pos);
                            let mut best = e.pos;
                            for z in 0..g.h {
                                for x in 0..g.w {
                                    if dist[g.idx(x, z)] == 2 {
                                        best = (x, z);
                                    }
                                }
                            }
                            let (x, z) = Dream::center(best);
                            let (ex, ez) = Dream::center(e.pos);
                            sim.p.pos = dust_engine::glam::Vec3::new(x, 0.0, z);
                            sim.p.dir = dust_engine::glam::Vec2::new(ex - x, ez - z).normalize_or_zero();
                        }
                    }
                }
                if std::env::var("DREAMSCAPE_SHARD_NOW").is_ok() {
                    if let Some(sim) = f.sim.as_mut() {
                        sim.turns.clear();
                        let n = sim.pieces_taken.len();
                        if n > 0 {
                            for k in 0..n - 1 {
                                sim.pieces_taken[k] = true;
                            }
                            let (x, z) = Dream::center(sim.dream.pieces[n - 1]);
                            sim.p.pos = dust_engine::glam::Vec3::new(x, 0.0, z);
                        } else {
                            sim.p.pos = sim.shard_pos - dust_engine::glam::Vec3::Y * 0.9;
                        }
                    }
                }
                if std::env::var("DREAMSCAPE_PLACE_NEAR").is_ok() {
                    if let Some(sim) = f.sim.as_mut() {
                        if let Some(pp) = sim.place_props.first().copied() {
                            let g = &sim.dream.grid;
                            let mut best = pp.cell;
                            'q: for r in [4i32, 3, 5, 2] {
                                for (dx, dz) in [(0, r), (r, 0), (-r, 0), (0, -r)] {
                                    if g.floor(pp.cell.0 as i32 + dx, pp.cell.1 as i32 + dz) {
                                        best = ((pp.cell.0 as i32 + dx) as usize, (pp.cell.1 as i32 + dz) as usize);
                                        break 'q;
                                    }
                                }
                            }
                            let (x, z) = Dream::center(best);
                            sim.p.pos = dust_engine::glam::Vec3::new(x, 0.0, z);
                            let (px, pz) = Dream::center(pp.cell);
                            sim.p.dir = dust_engine::glam::Vec2::new(px - x, pz - z).normalize_or_zero();
                        }
                    }
                }
                if let Some(d) = std::env::var("DREAMSCAPE_SHADOW_NEAR").ok().and_then(|v| v.parse::<f32>().ok()) {
                    if let Some(sim) = f.sim.as_mut() {
                        if sim.shadow.is_none() {
                            let c = sim.dream.portal;
                            let r = crate::shadow::route(&sim.dream.grid, &[], sim.dream.start, c);
                            sim.shadow = Some(crate::shadow::Shadow::walker(r));
                        }
                        let me = sim.p.pos;
                        let dir = sim.p.dir.normalize_or_zero();
                        if let Some(sh) = sim.shadow.as_mut() {
                            let mut at = me + dust_engine::glam::Vec3::new(dir.x, 0.0, dir.y) * d;
                            // Stand it on floor.
                            let g = &sim.dream.grid;
                            let (cx, cz) = crate::sim::cell_of(at.x, at.z);
                            if !g.floor(cx, cz) {
                                let mut k = 0.0f32;
                                while k < d && !{ let (a, b) = crate::sim::cell_of(me.x + dir.x * (d - k), me.z + dir.y * (d - k)); g.floor(a, b) } { k += 1.0; }
                                at = me + dust_engine::glam::Vec3::new(dir.x, 0.0, dir.y) * (d - k);
                            }
                            sh.pos = at;
                            sh.state = crate::shadow::State::Standing;
                            sh.stays = std::env::var("DREAMSCAPE_SHADOW_STAYS").is_ok();
                        }
                    }
                }
                if std::env::var("DREAMSCAPE_NOTUT").is_ok() {
                    f.tutorial = None;
                }
                // Debug: another dreamer stands here. MEET=id, MEET_NOTES=notes read, MEET_NEAR=1 walk up, MEET_TALK=1 begin the talk,
                // MEET_DO=1 do their favour (the errand), MEET_BYE=1 skip to the farewell.
                if let Some(id) = std::env::var("DREAMSCAPE_MEET").ok().and_then(|v| v.parse::<u32>().ok()) {
                    if f.save.lore.save_seed == 0 {
                        f.save.lore.save_seed = 7;
                    }
                    let n = std::env::var("DREAMSCAPE_MEET_NOTES").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
                    for k in 0..n.min(6) {
                        f.save.lore.found(id, k);
                    }
                    let dr = crate::lore::dreamer(f.save.lore.save_seed, id);
                    if let Some(sim) = f.sim.as_mut() {
                        sim.meeting = None;
                        sim.add_dreamer(&dr, true);
                        if std::env::var("DREAMSCAPE_MEET_NEAR").is_ok() {
                            if let Some(fg) = sim.meeting.as_ref() {
                                let g = &sim.dream.grid;
                                let c = fg.cell;
                                let mut at = fg.pos;
                                'f: for r in [3i32, 2, 4, 5] {
                                    for (dx, dz) in [(0, r), (r, 0), (-r, 0), (0, -r), (r, r), (-r, -r)] {
                                        if g.floor(c.0 as i32 + dx, c.1 as i32 + dz) {
                                            at = sim::v3(Dream::center(((c.0 as i32 + dx) as usize, (c.1 as i32 + dz) as usize)), 0.0);
                                            break 'f;
                                        }
                                    }
                                }
                                sim.p.pos = at;
                                let to = fg.pos - at;
                                sim.p.dir = dust_engine::glam::Vec2::new(to.x, to.z).normalize_or_zero();
                            }
                        }
                    }
                    if std::env::var("DREAMSCAPE_MEET_TALK").is_ok() {
                        f.begin_meet();
                        for _ in 0..(std::env::var("DREAMSCAPE_TALK_STEPS").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0)) {
                            f.meet_step(10.0, true, 0);
                        }
                    }
                }
                if std::env::var("DREAMSCAPE_READ").is_ok() {
                    f.read_note();
                }
                if std::env::var("DREAMSCAPE_FINAL_TALK").is_ok() {
                    if let Some(sim) = f.sim.as_mut() {
                        sim.note_taken = true;
                    }
                    for k in 0..12u32 {
                        f.save.lore.found(0, k);
                    }
                    f.save.lore.calmed = 6;
                    f.save.lore.dreamers = vec![3];
                    f.begin_shadow_talk(false);
                    for _ in 0..(std::env::var("DREAMSCAPE_TALK_STEPS").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(0)) {
                        f.shadow_step(10.0, true, 0);
                    }
                }
                if let Ok(v) = std::env::var("DREAMSCAPE_NEAR_NPC") {
                    if let Some(sim) = f.sim.as_mut() {
                        let k: usize = v.parse().unwrap_or(0);
                        if let Some(n) = sim.npcs.get(k.min(sim.npcs.len().saturating_sub(1))) {
                            // With DREAMSCAPE_NPC_TALK, close enough to speak (and the shot starts the talk).
                            let off = if std::env::var("DREAMSCAPE_NPC_TALK").is_ok() { dust_engine::glam::Vec3::new(1.2, 0.0, 1.6) } else { dust_engine::glam::Vec3::new(2.0, 0.0, 3.0) };
                            sim.p.pos = n.pos + off;
                        }
                    }
                }
                // Debug: DREAMSCAPE_NEAR_CRITTER=Kind brings a critter of that kind (Wisp, Hopper,
                // Grazer, Flutter, Crawler) to stand still where you can see it.
                if let Ok(v) = std::env::var("DREAMSCAPE_NEAR_CRITTER") {
                    use crate::beings::CritterKind::*;
                    if let Some(sim) = f.sim.as_mut() {
                        let kind = [Wisp, Hopper, Grazer, Flutter, Crawler].into_iter().find(|k| format!("{k:?}").eq_ignore_ascii_case(&v));
                        // Beside the NPC that DREAMSCAPE_NEAR_NPC looks at (just out of reach, so the shy
                        // ones stay put), or ahead of you; turned side on.
                        let off = if std::env::var("DREAMSCAPE_NEAR_NPC").is_ok() { dust_engine::glam::Vec3::new(-0.9 * 2.3 + 1.35 * 0.9, 0.0, -1.35 * 2.3 - 0.9 * 0.9) } else { dust_engine::glam::Vec3::new(0.0, 0.0, -4.2) };
                        let (at, plane) = (sim.p.pos + off, sim.plane as u8);
                        if let (Some(kind), Some(c)) = (kind, sim.critters.first_mut()) {
                            c.kind = kind;
                            c.pos = at;
                            c.to = at;
                            c.plane = plane;
                            c.wait = 1e9;
                            c.face = (-off.x).atan2(-off.z) + std::f32::consts::FRAC_PI_2;
                        }
                    }
                }
                // Debug: DREAMSCAPE_FOES=Pacer,Stalker,... stands those foes in a row ahead of you,
                // facing you and held still, for close-ups. DREAMSCAPE_PROPS=Pillar,Clock,... does
                // the same with props, and DREAMSCAPE_WEAR=Umbrella puts on an effect.
                if std::env::var("DREAMSCAPE_FOES").is_ok() || std::env::var("DREAMSCAPE_PROPS").is_ok() {
                    // Clear a patch of open floor ahead to stand them on.
                    if let Some(sim) = f.sim.as_mut() {
                        let (cx, cz) = crate::sim::cell_of(sim.p.pos.x, sim.p.pos.z);
                        let (w, h) = (sim.dream.grid.w as i32, sim.dream.grid.h as i32);
                        for x in (cx - 7).max(0)..(cx + 8).min(w) {
                            for z in (cz - 8).max(0)..(cz + 2).min(h) {
                                sim.dream.grid.set(x as usize, z as usize, crate::dream::Cell::Floor);
                                sim.dream.props.retain(|(q, _)| *q != (x as usize, z as usize));
                            }
                        }
                    }
                }
                if let Ok(v) = std::env::var("DREAMSCAPE_FOES") {
                    if let Some(sim) = f.sim.as_mut() {
                        let kinds: Vec<_> = v.split(',').filter_map(|n| crate::dream::ALL_FOES.iter().copied().find(|k| format!("{k:?}").eq_ignore_ascii_case(n.trim()))).collect();
                        let dist = std::env::var("DREAMSCAPE_FOES_AT").ok().and_then(|x| x.parse::<f32>().ok()).unwrap_or(6.0);
                        let spread = if kinds.len() > 1 { 9.0 / (kinds.len() - 1) as f32 } else { 0.0 };
                        let p0 = sim.p.pos;
                        sim.foes = kinds
                            .iter()
                            .enumerate()
                            .map(|(i, k)| {
                                let x = (i as f32 - (kinds.len() - 1) as f32 * 0.5) * spread.min(3.2);
                                let at = p0 + dust_engine::glam::Vec3::new(x, if *k == crate::dream::FoeKind::Drifter || *k == crate::dream::FoeKind::Moths { 1.0 } else { 0.0 }, -dist);
                                crate::sim::debug_foe(*k, at)
                            })
                            .collect();
                        sim.hold_foes = true;
                    }
                }
                if let Ok(v) = std::env::var("DREAMSCAPE_PROPS") {
                    if let Some(sim) = f.sim.as_mut() {
                        let names: Vec<String> = v.split(',').map(|n| n.trim().to_string()).collect();
                        let (cx, cz) = crate::sim::cell_of(sim.p.pos.x, sim.p.pos.z);
                        let n = names.len() as i32;
                        for (i, nm) in names.iter().enumerate() {
                            if let Some(pr) = crate::dream::ALL_PROPS.iter().copied().find(|k| format!("{k:?}").eq_ignore_ascii_case(nm)) {
                                let c = ((cx + (i as i32 * 2 - (n - 1))).max(0) as usize, (cz - 4).max(0) as usize);
                                sim.dream.props.retain(|(q, _)| *q != c);
                                sim.dream.props.push((c, pr));
                            }
                        }
                    }
                }
                // DREAMSCAPE_FX=Umbrella lays that hidden effect three cells ahead of you.
                if let Ok(v) = std::env::var("DREAMSCAPE_FX") {
                    if let Some(sim) = f.sim.as_mut() {
                        let (cx, cz) = crate::sim::cell_of(sim.p.pos.x, sim.p.pos.z);
                        if let Some(e) = crate::effects::ALL.iter().copied().find(|e| format!("{e:?}").eq_ignore_ascii_case(&v)) {
                            sim.effect_at = Some((e, (cx.max(0) as usize, (cz - 2).max(0) as usize)));
                            sim.effect_taken = false;
                        }
                    }
                }
                // DREAMSCAPE_GRAY_AT=metres stands the Gray Man that far ahead (-Z), walking in;
                // DREAMSCAPE_SIGHT_NOW=i shows sighting i ahead, halfway through.
                if let Some(d) = std::env::var("DREAMSCAPE_GRAY_AT").ok().and_then(|v| v.parse::<f32>().ok()) {
                    if let Some(sim) = f.sim.as_mut() {
                        let mut g = crate::gray::GrayMan::new(sim.p.pos + dust_engine::glam::Vec3::new(0.0, 0.0, -d));
                        g.t = 3.0;
                        sim.gray = Some(g);
                    }
                }
                if let Some(i) = std::env::var("DREAMSCAPE_SIGHT_NOW").ok().and_then(|v| v.parse::<usize>().ok()) {
                    if let Some(sim) = f.sim.as_mut() {
                        let all = crate::sightings::ALL;
                        let back = std::env::var("DREAMSCAPE_SIGHT_AGE").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(5.0);
                        sim.sighting = Some((all[i % all.len()], sim.p.pos + dust_engine::glam::Vec3::new(0.0, 0.0, -30.0), sim.t - back));
                    }
                }
                if let Ok(v) = std::env::var("DREAMSCAPE_WEAR") {
                    if let Some(sim) = f.sim.as_mut() {
                        sim.effect = crate::effects::ALL.iter().copied().find(|e| format!("{e:?}").eq_ignore_ascii_case(&v));
                    }
                }
                // Debug: take every errand, and stand a little way from the first one's mark.
                if std::env::var("DREAMSCAPE_ERRAND").is_ok() {
                    if let Some(sim) = f.sim.as_mut() {
                        for gi in 0..sim.givers.len() {
                            sim.talk_errand(gi);
                        }
                        sim.take_events();
                        if let Some((_, pl, c)) = sim.quests.targets(&sim.givers).first().copied() {
                            sim.debug_plane(pl as usize);
                            let g = &sim.dream.grid;
                            let mut best = c;
                            'find: for r in [3i32, 2, 4] {
                                for (dx, dz) in [(0, r), (r, r), (-r, r), (r, 0), (-r, 0), (0, -r)] {
                                    if g.floor(c.0 as i32 + dx, c.1 as i32 + dz) {
                                        best = ((c.0 as i32 + dx) as usize, (c.1 as i32 + dz) as usize);
                                        break 'find;
                                    }
                                }
                            }
                            let (x, z) = Dream::center(best);
                            sim.p.pos = dust_engine::glam::Vec3::new(x, 0.0, z);
                            let (mx, mz) = Dream::center(c);
                            sim.p.dir = dust_engine::glam::Vec2::new(mx - x, mz - z).normalize_or_zero();
                        }
                    }
                }
                // Debug: turn the dream at once.
                if std::env::var("DREAMSCAPE_TURN").is_ok() {
                    if let Some(sim) = f.sim.as_mut() {
                        sim.debug_turn();
                    }
                }
                if let Some(k) = std::env::var("DREAMSCAPE_PLANE").ok().and_then(|v| v.parse::<usize>().ok()) {
                    if let Some(sim) = f.sim.as_mut() {
                        sim.debug_plane(k);
                    }
                }
                if let Some(v) = std::env::var("DREAMSCAPE_LUCID").ok().and_then(|v| v.parse::<f32>().ok()) {
                    if let Some(sim) = f.sim.as_mut() {
                        sim.p.lucid = lucid::Lucid::new(v);
                    }
                }
                if std::env::var("DREAMSCAPE_HANDS").is_ok() {
                    if let Some(sim) = f.sim.as_mut() {
                        sim.p.lucid.start_hands(false);
                    }
                }
                if let Some(n) = std::env::var("DREAMSCAPE_PHOTO").ok().and_then(|v| v.parse::<usize>().ok()) {
                    f.photo.filter = postcard::FILTERS[n.min(postcard::FILTERS.len() - 1)];
                    if self.photo_at.is_none() {
                        self.photo_at = Some(1);
                    }
                }
                match which {
                    "moth" => {
                        let r = f.run.as_mut().unwrap();
                        r.dust_bonus = 40;
                        r.depth = 3;
                        f.moth_stock = moth::roll_stock(f.run.as_ref().unwrap(), 5);
                        f.set_screen(Screen::Moth);
                    }
                    "pick" => {
                        f.run.as_mut().unwrap().banes.push(run::Bane::Dim);
                        f.on_reached();
                        if std::env::var("DREAMSCAPE_PACT").is_ok() {
                            if let Some(last) = f.picks.last_mut() {
                                *last = run::Pick::Pact(pacts::Pact::TheLongWay);
                            }
                        }
                    }
                    "event" => {
                        f.event = Some(3);
                        f.set_screen(Screen::Event);
                    }
                    "wake" => {
                        let r = f.run.as_mut().unwrap();
                        r.shards = r.need;
                        f.set_screen(Screen::WakeDoor);
                    }
                    "summary" | "cards" | "packs" | "journal" => {
                        let mut r = f.run.take().unwrap();
                        if which == "journal" {
                            r.log.notes = vec!["Seed packet".into(), "a receipt for nothing".into()];
                            r.log.errands = vec!["A KEY FOR THE KEEPER".into()];
                            r.log.met("THE CARTOGRAPHER");
                            r.log.met("ANOTHER SLEEPER");
                            r.log.turns = vec!["THE ELEVATOR CHIMES".into()];
                            r.log.hands = 2;
                            // A calm, wandering night, and some older ones on the chart.
                            r.log.up = 6.0;
                            r.log.moved = 80.0;
                            r.log.still = 30.0;
                            if f.save.journal.is_empty() {
                                for (k, q) in [[-0.6, -0.4], [-0.3, -0.7], [0.2, 0.1], [0.5, 0.3], [-0.1, 0.5], [0.7, -0.2]].iter().enumerate() {
                                    f.save.journal.push(crate::journal::Page { night: k as u32 + 1, chart: Some(*q), ..Default::default() });
                                }
                            }
                            r.log.early = std::env::var("DREAMSCAPE_EARLY").is_ok();
                        }
                        let mut rng = rng::Rng::new(3);
                        for d in 2..=7 {
                            let t = ALL_THEMES[(d as usize * 3) % 13];
                            let (name, _) = dream_name(t, &mut rng);
                            r.history.push(run::DreamRecord { theme: Some(t), name, depth: d, twists: vec![], shard: d % 2 == 0, nightmare: d == 5, pct: 0 });
                        }
                        r.depth = 7;
                        r.stats.shards_total = 3;
                        f.run = Some(r);
                        if let Ok(k) = std::env::var("DREAMSCAPE_PACKETS") {
                            r = f.run.take().unwrap();
                            r.packets = k.split(',').filter_map(parse_theme).collect();
                            f.run = Some(r);
                        }
                        f.do_wake();
                        if which == "packs" || which == "cards" {
                            f.cursor = std::env::var("DREAMSCAPE_PICK").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
                            f.set_screen(Screen::Packs);
                        }
                        if which == "cards" {
                            f.open_pack(f.cursor);
                            // DREAMSCAPE_T=seconds holds the opening there; without it, skip to the end.
                            match std::env::var("DREAMSCAPE_T").ok().and_then(|v| v.parse().ok()) {
                                Some(t) => f.debug_open_t = Some(t),
                                None => f.opening_skip = true,
                            }
                        }
                    }
                    "pause" => f.set_screen(Screen::Pause),
                    _ => {}
                }
            }
            "store" => {
                let tab: usize = std::env::var("DREAMSCAPE_TAB").ok().and_then(|t| t.parse().ok()).unwrap_or(0);
                f.save.booklet.dust = 1300;
                f.save.tickets.earn(4);
                if tab == 1 {
                    for i in 0..8 {
                        let _ = f.save.pull_relic("2026-12-06", i * 77);
                    }
                    let id = f.save.relics[2].id;
                    f.save.equip(id);
                }
                f.store_tab = tab;
                f.set_screen(Screen::Store);
                f.cursor = if tab == 1 { 3 } else { 0 };
            }
            "codex" => {
                for (i, t) in ALL_THEMES.iter().enumerate().take(9) {
                    f.save.booklet.note_dream(*t, 2 + i as u32 * 2);
                }
                for k in [FoeKind::Pacer, FoeKind::Stalker, FoeKind::Sentry] {
                    f.save.booklet.note_foe(k);
                }
                f.set_screen(Screen::Codex)
            }
            "booklet" => {
                let mut rng = rng::Rng::new(5);
                for i in 0..11 {
                    let t = ALL_THEMES[i % 13];
                    let (name, _) = dream_name(t, &mut rng);
                    let rar = [CardRarity::Faint, CardRarity::Vivid, CardRarity::Prophetic, CardRarity::Lucid][i % 4];
                    f.save.booklet.cards.push(Card { name, theme: t, rarity: rar, dread: 1 + (i % 9) as u8, drift: 9 - (i % 9) as u8, fused: None, depth: 3 + i as u32 });
                }
                f.set_screen(Screen::Booklet)
            }
            "achievements" => {
                f.save.booklet.achievements = vec!["wake_once".into(), "first_shard".into(), "depth_10".into()];
                f.set_screen(Screen::Achievements)
            }
            "loadout" | "deck" => {
                let mut rng = rng::Rng::new(5);
                for i in 0..11 {
                    let t = ALL_THEMES[i % 13];
                    let (name, _) = dream_name(t, &mut rng);
                    let rar = [CardRarity::Faint, CardRarity::Vivid, CardRarity::Prophetic, CardRarity::Lucid][i % 4];
                    f.save.booklet.cards.push(Card { name, theme: t, rarity: rar, dread: 1 + (i % 9) as u8, drift: 9 - (i % 9) as u8, fused: None, depth: 3 + i as u32 });
                }
                f.save.deck_on = true;
                f.save.deck_ids = vec![0, 1, 2, 3, 4];
                if which == "deck" {
                    f.start_run(false, 0, false, Some(seed.unwrap_or(7)));
                } else {
                    f.loadout_cursor = 2;
                    f.set_screen(Screen::Loadout)
                }
            }
            "settings" => f.set_screen(Screen::Settings),
            "help" => f.set_screen(Screen::Help),
            "basement" => {
                // Debug: DREAMSCAPE_NOTES=n of your own read, DREAMSCAPE_DREAMERS=n collected, DREAMSCAPE_AT=room to stand in.
                let n: u32 = std::env::var("DREAMSCAPE_NOTES").ok().and_then(|v| v.parse().ok()).unwrap_or(4);
                let ds: u32 = std::env::var("DREAMSCAPE_DREAMERS").ok().and_then(|v| v.parse().ok()).unwrap_or(2);
                let l = &mut f.save.lore;
                l.save_seed = 4242;
                for k in 0..n.min(12) {
                    l.found(0, k);
                    l.found_in.push((k, (k * 5 + 1) % ALL_THEMES.len() as u32));
                }
                l.dreamers = (1..=ds).collect();
                f.descend();
                if let Some(room) = std::env::var("DREAMSCAPE_AT").ok().and_then(|v| v.parse::<u32>().ok()) {
                    if let Some(sim) = f.sim.as_mut() {
                        let at = sim.basement.as_ref().and_then(|b| b.room_centre(room));
                        if let Some(c) = at {
                            sim.p.pos = Vec3::new(c.x + 1.5, 0.0, c.z + 2.5);
                        }
                    }
                }
            }
            "memories" | "ending" => {
                let l = &mut f.save.lore;
                l.save_seed = 4242;
                for id in [0u32, 3, 5] {
                    for k in 0..lore::notes_for(id).min(if id == 0 { 5 } else { 3 }) {
                        l.found(id, k);
                    }
                }
                l.dreamers = vec![3];
                f.memory_dreamer = if which == "memories" { 0 } else { 3 };
                // Debug: DREAMSCAPE_FINDS=1 opens the FINDS tab.
                if std::env::var("DREAMSCAPE_FINDS").is_ok() {
                    f.memory_dreamer = lore::DREAMERS + 1;
                }
                if std::env::var("DREAMSCAPE_NIGHTS").is_ok() {
                    // Debug: three past nights in the journal, the NIGHTS tab open.
                    let mut rng = rng::Rng::new(9);
                    for night in 1..=3u32 {
                        let mut r = run::Run::new(night as u64 * 17, false, 0, false, vec![]);
                        for d in 1..=(2 + night) {
                            let t = ALL_THEMES[(d as usize * 3 + night as usize) % 13];
                            let (name, _) = dream_name(t, &mut rng);
                            r.history.push(run::DreamRecord { theme: Some(t), name, depth: d, twists: vec![], shard: true, nightmare: false, pct: 0 });
                        }
                        r.depth = 2 + night;
                        r.log.notes = vec![["Seed packet", "Wet bookmark", "Luggage tag"][night as usize - 1].into()];
                        r.log.early = night == 2;
                        r.log.hands = night - 1;
                        f.save.journal.push(journal::compose(&r, &format!("2026-12-{:02}", 8 + night), night));
                    }
                    f.journal_page = 2;
                    f.memory_dreamer = lore::DREAMERS;
                }
                f.set_screen(if which == "ending" { Screen::Ending } else { Screen::Memories });
            }
            "code" => {
                f.code_buf = "AB12".into();
                f.set_screen(Screen::Code)
            }
            _ => {}
        }
    }

    fn menu_background(&mut self, t: f32) -> &Sim {
        let idx = ((t / 26.0) as usize) % 12;
        if self.menu_sim.as_ref().map_or(true, |m| m.1 != idx) {
            let themes: Vec<Theme> = ALL_THEMES.iter().copied().filter(|t| !t.is_secret()).collect();
            let th = themes[idx % themes.len()];
            let d = generate(th, 6, 1000 + idx as u64, false, false);
            let mut s = Sim::new(d, Mods::plain(), 3, idx as u64, false, 1);
            // Put the dreamer in the middle of the dream's walkable area.
            let mid = s.dream.route[s.dream.route.len() / 2];
            let c = Dream::center(mid);
            s.p.pos = Vec3::new(c.0, 0.0, c.1);
            self.menu_sim = Some((s, idx));
        }
        &self.menu_sim.as_ref().unwrap().0
    }

    fn apply_settings(&mut self, gl: &glow::Context) {
        let s = self.flow.save.settings.clone();
        self.audio.set_volumes(s.music, s.sfx);
        scene::set_color_safe(s.color_safe);
        if let Some(r) = self.renderer.as_mut() {
            if (s.res_scale - self.res_applied).abs() > 1e-3 {
                r.set_resolution_scale(s.res_scale);
                self.res_applied = s.res_scale;
                // Force the target to be rebuilt at the new scale.
                let _ = gl;
            }
        }
        self.settings_seen = s;
    }
}

impl Game for Dreamscape {
    fn init(&mut self, ctx: &mut Context) -> Result<()> {
        let gl = ctx.gl();
        self.scene = Some(Scene::new(gl)?);
        let s = self.flow.save.settings.clone();
        let mut r = Renderer::new(gl, ctx.drawable_size(), s.res_scale, gfx::POST_FRAG)?;
        r.set_bloom(gl, Some(BLOOM));
        r.set_exposure(0.0);
        self.renderer = Some(r);
        self.res_applied = s.res_scale;
        self.egui = Some(EguiState::new(ctx.gl_arc())?);
        self.audio.set_volumes(s.music, s.sfx);
        if let Some(sc) = self.opts.screen.clone() {
            self.apply_debug_screen(&sc);
        } else if self.opts.autopilot {
            let long = self.opts.long;
            self.flow.save.booklet.ascension_unlocked = 10;
            self.flow.start_run(long, self.opts.asc, false, self.opts.seed);
        }
        Ok(())
    }

    fn handle_event(&mut self, _ctx: &mut Context, _event: &SdlEvent) {}

    fn update(&mut self, ctx: &mut Context, real_dt: f32) -> Result<()> {
        let shot = self.opts.shot.is_some();
        let dt = if shot { 1.0 / 30.0 } else { real_dt.min(0.1) };
        self.wall += dt;
        self.frame += 1;
        self.cam.base_fov = self.flow.save.settings.fov.clamp(60.0, 110.0);
        self.flash = (self.flash - dt * 2.5).max(0.0);
        if let Some(c) = Some(&mut self.cam) {
            c.shake = (c.shake - dt * 3.0).max(0.0);
        }
        let n = self.nav(ctx);
        // While you play, the mouse is your head: capture it. Every other screen gets the pointer back.
        let capture = self.flow.screen == Screen::Playing && !shot && !self.opts.autopilot;
        if capture != self.mouse_captured {
            ctx.platform.sdl.mouse().set_relative_mouse_mode(capture);
            self.mouse_captured = capture;
            // The jump the pointer makes as it is caught or let go is not a look.
            self.mouse_skip = 2;
        }
        self.mouse_skip = self.mouse_skip.saturating_sub(1);
        // Screen entry housekeeping.
        if self.flow.screen != self.last_screen {
            if self.flow.screen == Screen::Title {
                self.flow.cursor = if self.flow.can_continue() { 0 } else { 1 };
            }
            if self.flow.screen == Screen::Playing {
                self.bot = Bot::new(true);
                if self.last_screen != Screen::Pause && self.last_screen != Screen::Note && self.last_screen != Screen::Help && self.last_screen != Screen::Settings {
                    self.snap_cam = true;
                }
            }
            if self.flow.screen == Screen::Photo {
                // Start from where you were looking.
                self.flow.photo.yaw = self.cam.yaw;
                self.flow.photo.pitch = self.cam.pitch;
                self.flow.photo.fov = scene::FOV;
                self.flow.photo.capture = false;
            }
            if self.flow.screen == Screen::Flashback {
                self.cine = self.flow.sim.as_ref().and_then(|sim| {
                    let c = sim.note_at?;
                    let (x, z) = Dream::center(c);
                    Some(cine::Cine::flashback(self.cam.pos, self.cam.target, Vec3::new(x, 0.0, z)))
                });
                if self.cine.is_none() {
                    self.flow.set_screen(Screen::Note);
                }
            }
            self.last_screen = self.flow.screen;
        }
        let playing = self.flow.screen == Screen::Playing;
        if self.flow.screen == Screen::Shadow && !self.opts.autopilot {
            let click = ctx.input.button_just_pressed(dust_engine::sdl2::mouse::MouseButton::Left);
            let nav = n.down as i32 - n.up as i32;
            self.flow.shadow_step(dt, (n.ok || click) && self.flow.screen_t > 0.4, nav);
        }
        if self.flow.screen == Screen::Meet && !self.opts.autopilot {
            let click = ctx.input.button_just_pressed(dust_engine::sdl2::mouse::MouseButton::Left);
            let nav = n.down as i32 - n.up as i32;
            self.flow.meet_step(dt, (n.ok || click) && self.flow.screen_t > 0.3, nav);
        }
        if matches!(self.flow.screen, Screen::Shadow | Screen::Meet | Screen::Note) {
            // The dream stays behind the page and the talk; you turn to whoever you speak with.
            if let Some(sim) = self.flow.sim.as_ref() {
                let who = match self.flow.screen {
                    Screen::Meet => sim.meeting.as_ref().map(|f| f.pos + Vec3::Y * 1.5),
                    Screen::Shadow => sim.shadow.as_ref().map(|s| s.pos + Vec3::Y * 1.1),
                    _ => None,
                };
                if let Some(at) = who {
                    turn_to(&mut self.cam, sim.p.pos, at, dt);
                }
                self.cam.eyes(sim.p.pos, sim.tiny());
            }
        }
        if playing {
            if n.back || ctx.input.controller_just_pressed(Pad::Start) {
                if !shot && !self.opts.autopilot {
                    self.flow.set_screen(Screen::Pause);
                }
            }
            let photo_now = self.photo_at.map_or(false, |f| self.frame == f);
            let blank = self.flow.run.as_ref().map_or(false, |r| r.log.gray);
            if blank && ctx.input.just_pressed(K::P) {
                self.flow.toast("NO PICTURES", "since the gray man, nothing sticks tonight", 2.0);
            } else if (ctx.input.just_pressed(K::P) && !shot && !self.opts.autopilot) || photo_now {
                self.flow.set_screen(Screen::Photo);
            }
            if ctx.input.just_pressed(K::G) || ctx.input.controller_just_pressed(Pad::DPadLeft) {
                self.flow.cycle_effect();
            }
            self.flow.show_list = ctx.input.is_key_down(K::Tab) || std::env::var("DREAMSCAPE_LIST").is_ok();
            if self.snap_cam {
                // Wake into a new dream looking level, toward the first thing to do.
                if let Some((p, goal)) = self.flow.sim.as_ref().and_then(|s| s.next_step().map(|g| (s.p.pos, g.1))) {
                    let d = Vec2::new(goal.x - p.x, goal.z - p.z);
                    if d.length() > 0.1 {
                        self.cam.yaw = d.x.atan2(-d.y).rem_euclid(std::f32::consts::TAU);
                    }
                }
                self.cam.pitch = 0.0;
            }
            let bot = self.opts.autopilot || (shot && self.opts.screen.as_deref() == Some("play") && std::env::var("DREAMSCAPE_BOT").is_ok());
            let inp = if bot {
                let inp = self.bot.act(self.flow.sim.as_ref().unwrap(), dt);
                // The bot's head turns, smoothly, to where it walks.
                if inp.mv.length() > 0.1 {
                    let want = inp.mv.x.atan2(inp.mv.y);
                    let d = (want - self.cam.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                    let k = if self.snap_cam { 1.0 } else { 1.0 - (-dt * 4.0).exp() };
                    self.cam.look(d * k, 0.0);
                }
                self.cam.pitch = -0.08;
                inp
            } else if shot {
                // Debug: DREAMSCAPE_CAM_YAW / DREAMSCAPE_CAM_PITCH=radians turn the head for a still shot.
                if let Some(y) = std::env::var("DREAMSCAPE_CAM_YAW").ok().and_then(|v| v.parse::<f32>().ok()) {
                    self.cam.yaw = y;
                }
                // DREAMSCAPE_CAM_YAW=meet looks at the dreamer DREAMSCAPE_MEET stood there.
                if std::env::var("DREAMSCAPE_CAM_YAW").map_or(false, |v| v == "meet") {
                    if let Some((p, m)) = self.flow.sim.as_ref().and_then(|s| s.meeting.as_ref().map(|m| (s.p.pos, m.pos))) {
                        self.cam.yaw = (m.x - p.x).atan2(-(m.z - p.z));
                    }
                }
                if let Some(y) = std::env::var("DREAMSCAPE_CAM_PITCH").ok().and_then(|v| v.parse::<f32>().ok()) {
                    self.cam.pitch = y;
                }
                // Debug: DREAMSCAPE_STRIKE=1 swings just before the shot, to see the flash.
                let strike = std::env::var("DREAMSCAPE_STRIKE").is_ok() && self.frame + 3 == self.opts.shot_at;
                let talk = std::env::var("DREAMSCAPE_NPC_TALK").is_ok() && self.frame == 10;
                let view = Vec2::new(self.cam.yaw.sin(), -self.cam.yaw.cos());
                // Debug: DREAMSCAPE_EMOTE=name plays a hand emote from frame DREAMSCAPE_EMOTE_AT
                // (default 20); DREAMSCAPE_WHEEL=name holds the wheel open pointing at it.
                if let Some(e) = std::env::var("DREAMSCAPE_EMOTE").ok().and_then(|v| fphands::Emote::parse(&v)) {
                    let at = std::env::var("DREAMSCAPE_EMOTE_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(20u32);
                    if self.frame == at {
                        self.fp.play(e);
                    }
                }
                if let Some(e) = std::env::var("DREAMSCAPE_WHEEL").ok().and_then(|v| fphands::Emote::parse(&v)) {
                    self.wheel.hold_at(e);
                }
                // Debug: DREAMSCAPE_EMOTE_DEMO=frame opens the wheel and plays every emote in turn
                // from that frame, as a player would (for recording with DREAMSCAPE_REC).
                if let Some(start) = std::env::var("DREAMSCAPE_EMOTE_DEMO").ok().and_then(|v| v.parse::<u32>().ok()) {
                    let (held, mouse) = fphands::demo_wheel(self.frame, start);
                    if let Some(e) = self.wheel.step(held, mouse, (0.0, 0.0), dt) {
                        self.fp.play(e);
                    }
                }
                if std::env::var("DREAMSCAPE_HANDS_DEMO").is_ok() {
                    if self.frame == 395 {
                        self.fp.poke_point();
                    }
                    fphands::demo_input(self.frame, view)
                } else {
                    Input { calm: std::env::var("DREAMSCAPE_HOLD_CALM").is_ok(), talk, strike, view, ..Input::default() }
                }
            } else {
                let mut inp = self.game_input(ctx);
                // Through your own eyes: the mouse (captured while you play), the right stick,
                // the left and right arrows, or Z / C turn the head. WASD walks and strafes.
                let i = &ctx.input;
                let (mut dyaw, mut dpitch) = (0.0, 0.0);
                let (dx, dy) = if self.mouse_skip > 0 { (0, 0) } else { i.mouse_delta() };
                // Holding V (or the d-pad's right) opens the hand wheel: the mouse and the
                // right stick pick an emote instead of turning your head.
                let held = i.is_key_down(K::V) || i.controller_button_down(Pad::DPadRight);
                if let Some(e) = self.wheel.step(held, (dx, dy), i.right_stick(), dt) {
                    self.fp.play(e);
                }
                let (dx, dy) = if self.wheel.open { (0, 0) } else { (dx, dy) };
                let sens = 0.0025 * (0.4 + 1.2 * self.flow.save.settings.look_speed);
                let flip = if self.flow.save.settings.invert_look { -1.0 } else { 1.0 };
                dyaw += dx as f32 * sens;
                dpitch -= dy as f32 * sens * flip;
                let (rx, ry) = i.right_stick();
                let stick = 0.6 + 0.8 * self.flow.save.settings.look_speed;
                if rx.abs() > 0.15 && !self.wheel.open {
                    dyaw += rx * 2.8 * dt * stick;
                }
                if ry.abs() > 0.15 && !self.wheel.open {
                    dpitch -= ry * 1.8 * dt * flip * stick;
                }
                let turn = (i.is_key_down(K::Right) || i.is_key_down(K::C)) as i32 - (i.is_key_down(K::Left) || i.is_key_down(K::Z)) as i32;
                dyaw += turn as f32 * 2.2 * dt;
                self.cam.look(dyaw, dpitch);
                // The arrows turn rather than strafe.
                let mx = i.is_key_down(K::D) as i32 - i.is_key_down(K::A) as i32;
                if (i.is_key_down(K::Left) || i.is_key_down(K::Right)) && mx == 0 && i.left_stick().0.abs() <= 0.2 {
                    inp.mv.x = 0.0;
                }
                let y = self.cam.yaw;
                let fwd = Vec2::new(y.sin(), -y.cos());
                let right = Vec2::new(y.cos(), y.sin());
                let w = right * inp.mv.x + fwd * inp.mv.y;
                let w = if w.length() > 1.0 { w.normalize() } else { w };
                inp.mv = Vec2::new(w.x, -w.y);
                inp.view = fwd;
                inp
            };
            self.flow.update_play(&inp, dt);
            if let Some(sim) = self.flow.sim.as_ref() {
                // In the claymation dream your clay hands move on twos too.
                if scene::clay_level(sim) {
                    self.fp.update_on_twos(&inp, sim, dt);
                } else {
                    self.fp.update(&inp, sim, dt);
                }
            }
            // Talking to someone, you turn to look at them.
            if let Some(at) = self.flow.sim.as_ref().and_then(|s| s.talk.as_ref().map(|tk| (s.p.pos, s.npcs[tk.npc].pos + Vec3::Y * 1.5))) {
                if !bot {
                    turn_to(&mut self.cam, at.0, at.1, dt);
                }
            }
            // Debug: DREAMSCAPE_LINK=0..1 holds the touch-to-link ring that full, for screenshots.
            if let (Some(v), Some(sim)) = (std::env::var("DREAMSCAPE_LINK").ok().and_then(|v| v.parse::<f32>().ok()), self.flow.sim.as_mut()) {
                sim.link_t = v.clamp(0.0, 0.99) * Sim::LINK_TIME;
            }
            if let Some(sim) = self.flow.sim.as_ref() {
                // The head bobs a little as you walk (not at all with reduced motion).
                let still = self.flow.save.settings.reduced_motion || !self.flow.save.settings.head_bob || !sim.p.grounded || !sim.p.moving;
                let want = if still { 0.0 } else { (self.wall * 11.0).sin().abs() * 0.07 - 0.035 };
                self.cam.bob += (want - self.cam.bob) * (1.0 - (-dt * 12.0).exp());
                // A dash or haste widens the view a touch, so speed reads without seeing yourself.
                let kick = if self.flow.save.settings.reduced_motion { 0.0 } else if sim.p.dash > 0.0 { 12.0 } else if sim.haste_t > 0.0 { 5.0 } else { 0.0 };
                self.cam.kick += (kick - self.cam.kick) * (1.0 - (-dt * 8.0).exp());
                // Debug: DREAMSCAPE_YAW=radians turns the head, for screenshots of what is beside you.
                if let Some(y) = std::env::var("DREAMSCAPE_YAW").ok().and_then(|v| v.parse::<f32>().ok()) {
                    self.cam.yaw = y;
                    self.cam.pitch = -0.25;
                }
                // SKYLOOK lifts your eyes high over the dream for a few seconds.
                self.cam.eyes(sim.p.pos + Vec3::Y * sim.sky_rise(), sim.tiny());
                let rise = sim.sky_rise();
                if rise > 0.0 {
                    // ...and tips your head down to look over it.
                    let k = (rise / 14.0).clamp(0.0, 1.0);
                    let down = (self.cam.ground_fwd() * 0.9 - Vec3::Y).normalize();
                    let dir = self.cam.look_dir().lerp(down, k).normalize();
                    self.cam.target = self.cam.pos + dir * 6.0;
                }
                self.snap_cam = false;
            }
        } else {
            // A pick hides the toasts; they wait and show once it is made.
            let hold = matches!(self.flow.screen, Screen::Pick | Screen::Pause);
            for t in self.flow.toasts.iter_mut().filter(|_| !hold) {
                t.left -= dt;
            }
            self.flow.toasts.retain(|t| t.left > 0.0);
            self.flow.screen_t += dt;
            if !self.opts.autopilot || self.flow.screen == Screen::Title {
                if !shot {
                    self.menu_step(n, ctx);
                }
            }
            if self.flow.screen == Screen::Photo {
                self.photo_step(ctx, dt, !shot);
            }
            // Screenshots do not press keys: the flashback still ends by itself.
            if shot && self.flow.screen == Screen::Flashback && self.flow.screen_t >= cine::SECS {
                self.cine = None;
                self.flow.set_screen(Screen::Note);
            }
        }
        // The autopilot plays menus too.
        if self.opts.autopilot && self.flow.screen != Screen::Playing {
            self.auto_wait += dt;
            if self.auto_wait > 0.15 {
                self.auto_wait = 0.0;
                if self.flow.screen == Screen::Title {
                    let (d, w, dust) = (self.flow.save.booklet.best_depth, self.flow.save.booklet.wakes, self.flow.save.booklet.dust);
                    log::info!("AUTOPILOT: run finished. best depth {d}, wakes {w}, dust {dust}, cards {}", self.flow.save.booklet.cards.len());
                    ctx.should_quit = true;
                } else if self.flow.screen == Screen::Summary || self.flow.screen == Screen::Cards {
                    self.flow.to_title();
                } else {
                    self.flow.auto_decide();
                }
            }
        }
        // The giants watch you read.
        let reading = self.flow.screen == Screen::Note;
        if let Some(s) = self.flow.sim.as_mut() {
            s.reading = reading;
        }
        // Sound and effects from this frame.
        let sfx: Vec<Sfx> = std::mem::take(&mut self.flow.sfx);
        for s in sfx {
            self.audio.sfx(s);
            if let Sfx::Sim(ev) = s {
                if let (Some(sc), Some(sim)) = (self.scene.as_mut(), self.flow.sim.as_ref()) {
                    sc.react(sim, ev);
                }
                match ev {
                    Ev::Hit | Ev::Woke => {
                        self.flash = 1.0;
                        if !self.flow.save.settings.reduced_motion {
                            self.cam.shake = self.flow.save.settings.shake;
                        }
                    }
                    Ev::Linked => self.flash = 0.8,
                    // The music drops out right before something frightening (and for the strange and rare).
                    Ev::GrayCame | Ev::Sighted(_) | Ev::BossWindup | Ev::ShadowSeen | Ev::Turn(_) => self.audio.hush(2.5),
                    Ev::GrayTouch => self.flash = 1.0,
                    Ev::BossLunge | Ev::BossDown => {
                        if !self.flow.save.settings.reduced_motion {
                            self.cam.shake = 0.7 * self.flow.save.settings.shake;
                        }
                    }
                    // Landing: the knees take it, and so do the eyes.
                    Ev::Land if !self.flow.save.settings.reduced_motion => {
                        self.cam.bob = -0.14;
                    }
                    _ => {}
                }
            }
        }
        // Music follows the dream.
        let boxed = self.flow.sim.as_ref().map_or(false, |s| s.basement.is_some()) && self.flow.music_box.is_some();
        let theme = match (self.flow.screen, self.flow.sim.as_ref()) {
            _ if boxed => self.flow.music_box,
            (Screen::Title | Screen::Store | Screen::Booklet | Screen::Codex | Screen::Achievements | Screen::Cards | Screen::Packs | Screen::Summary, _) => Some(self.menu_background(self.wall).dream.theme),
            (_, Some(s)) => Some(s.dream.theme),
            _ => None,
        };
        // ...and, in an open dream, the plane you stand on.
        let plane = match (theme, self.flow.sim.as_ref()) {
            (Some(t), Some(s)) if s.dream.theme == t && !boxed => audio::plane_sound(s),
            _ => None,
        };
        let stage = match (theme, self.flow.sim.as_ref()) {
            (Some(t), Some(s)) if s.dream.theme == t && self.flow.run.is_some() && !boxed => Some(s.sleep_stage()),
            _ => None,
        };
        self.audio.set_place(theme, plane, stage);
        if let Some(sc) = self.scene.as_mut() {
            sc.music_box_on = boxed;
        }
        // The hum that leads to the goal: panned by where it lies from the camera.
        let hum = match self.flow.sim.as_ref() {
            Some(s) if self.flow.screen == Screen::Playing && self.flow.save.settings.hum => s.next_step().map(|(_, goal)| {
                let me = s.p.pos;
                let f = self.cam.ground_fwd();
                let (me2, goal2) = (Vec2::new(me.x, me.z), Vec2::new(goal.x, goal.z));
                guide::hum(guide::rel_angle(Vec2::new(f.x, f.z), me2, goal2), (goal2 - me2).length())
            }),
            _ => None,
        };
        self.audio.set_hum(hum);
        let threat = match self.flow.sim.as_ref() {
            Some(s) if self.flow.screen == Screen::Playing => s
                .foes
                .iter()
                .filter(|f| !f.dead && (f.harmful() || f.kind == FoeKind::Stalker))
                .map(|f| 1.0 - (Vec2::new(f.pos.x - s.p.pos.x, f.pos.z - s.p.pos.z).length() / 9.0))
                .fold(0.0f32, f32::max)
                .max(s.boss.as_ref().map_or(0.0, |b| if b.dead { 0.0 } else { 0.6 })),
            _ => 0.0,
        };
        self.audio.update(threat, !playing);
        if self.flow.save.settings != self.settings_seen {
            let gl = ctx.platform.gl.clone();
            self.apply_settings(&gl);
        }
        scene::EYE_CHOICE.store(self.flow.save.booklet.eye, std::sync::atomic::Ordering::Relaxed);
        if self.flow.quit {
            ctx.should_quit = true;
        }
        Ok(())
    }

    fn render(&mut self, ctx: &mut Context) -> Result<()> {
        let size = ctx.drawable_size();
        let gl = ctx.platform.gl.clone();
        let gl = &*gl;
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let settings = self.flow.save.settings.clone();
        let in_dream = self.flow.sim.is_some() && matches!(self.flow.screen, Screen::Playing | Screen::Pick | Screen::Moth | Screen::Event | Screen::WakeDoor | Screen::Pause | Screen::Help | Screen::Settings | Screen::Note | Screen::Shadow | Screen::Flashback | Screen::Photo);
        // The look of this dream's mood; the lore act clears it as you near your subconscious.
        let mood = match self.flow.sim.as_ref() {
            Some(sim) if in_dream => {
                let act = mood::act_override().unwrap_or_else(|| self.flow.save.lore.act());
                mood::Mood::pick(sim.look().style(), sim.dream.nightmare, act, mood::choice_override().unwrap_or(settings.look_style))
            }
            _ => mood::Mood::default(),
        };
        // The claymation dream is a photograph: shot sharp, at full resolution.
        let clay_shot = in_dream && self.flow.sim.as_ref().map_or(false, scene::clay_level) && std::env::var_os("DREAMSCAPE_NOCLAY").is_none();
        let res = if clay_shot { 1.0 } else { settings.res_scale.min(mood.max_res()) };
        let internal = ((size.0 as f32 * res).round(), (size.1 as f32 * res).round());
        let mut renderer = self.renderer.take().unwrap();
        if (res - renderer.resolution_scale()).abs() > 1e-3 {
            renderer.set_resolution_scale(res);
        }
        renderer.resize_if_needed(gl, size)?;
        renderer.set_time(self.wall);
        renderer.begin_scene(gl);
        let mut scene = self.scene.take().unwrap();
        let dt = 1.0 / 60.0;
        let mut tint_strength = 0.0f32;
        let mut tint = [0.0f32, 0.0, 0.0];
        let mut kaleido = 0.0;
        let mut trails = 0.0;
        let motion_off = settings.reduced_motion;
        // Photo mode and flashbacks take the camera.
        match (self.flow.screen, self.flow.sim.as_ref()) {
            (Screen::Photo, Some(sim)) => {
                let tiny = sim.tiny();
                let eye = sim.p.pos + Vec3::Y * if tiny { scene::EYE_HEIGHT_TINY } else { scene::EYE_HEIGHT };
                let (pos, target) = self.flow.photo.camera(eye);
                self.cam.fov = self.flow.photo.fov;
                self.cam.shake = 0.0;
                self.cam.pos = pos;
                self.cam.target = target;
            }
            (Screen::Flashback, Some(_)) => {
                if let Some(c) = &self.cine {
                    let (pos, target) = c.at(self.flow.screen_t);
                    self.cam.fov = scene::FOV;
                    self.cam.shake = 0.0;
                    self.cam.pos = pos;
                    self.cam.target = target;
                }
            }
            _ => {}
        }
        // How the picture is graded: lucidity, a flashback's sepia, a photo's look.
        let mut grade = look::Grade::default();
        if matches!(self.flow.screen, Screen::Playing | Screen::Pause | Screen::Note | Screen::Flashback | Screen::Photo) {
            if let Some(sim) = self.flow.sim.as_ref() {
                grade = look::Grade::from_lucid(sim.p.lucid.look()).over(mood.grade());
                // The claymation dream is photographed: tilt-shift focus and stop-motion film.
                // Only in the claymation dream, and steadier with reduced motion.
                if scene::clay_level(sim) && std::env::var_os("DREAMSCAPE_NOCLAY").is_none() {
                    grade.tilt = 1.0;
                    grade.reel = if settings.reduced_motion { 0.0 } else { 1.0 };
                    // Film grain, as on any photographed frame.
                    grade.grain = grade.grain.max(0.18);
                }
                // Dreams that age fade toward old paper.
                let fade = crate::aging::fade(crate::aging::stage(sim.visits));
                if fade > 0.0 {
                    grade = look::Grade::sepia(fade).over(grade);
                }
            }
        }
        match self.flow.screen {
            Screen::Flashback => grade = look::Grade::sepia(cine::sepia_at(self.flow.screen_t)).over(grade),
            Screen::Note => grade = look::Grade::sepia(0.6).over(grade),
            Screen::Photo => grade = self.flow.photo.filter.grade().over(grade),
            _ => {}
        }
        if in_dream {
            let sim = self.flow.sim.as_ref().unwrap();
            scene.show_thread = settings.thread;
            scene.mood = mood;
            scene.spot_k = (0.35 + 0.8 * settings.vignette).min(0.96);
            // The stop-motion camera is moved on twos as well, a pose at a time.
            let live = (self.cam.pos, self.cam.target);
            if clay_shot && !settings.reduced_motion {
                let step = (self.wall * 12.0).floor();
                if self.clay_cam.map_or(true, |(s, _, _)| s != step) {
                    self.clay_cam = Some((step, live.0, live.1));
                }
                let (_, p, tg) = self.clay_cam.unwrap();
                self.cam.pos = p;
                self.cam.target = tg;
            }
            scene.render(gl, sim, &self.cam, aspect, internal, self.wall, dt, motion_off, self.flow.dream_clock);
            self.cam.pos = live.0;
            self.cam.target = live.1;
            if self.flow.screen == Screen::Playing || self.flow.screen == Screen::Pick {
                let fade = (1.0 - self.flow.screen_t / 0.9).clamp(0.0, 1.0);
                if self.flow.screen == Screen::Playing && fade > 0.0 {
                    tint_strength = fade;
                }
            }
            if sim.mods.has_twist(Twist::Kaleidoscope) {
                kaleido = 1.0;
            }
            trails = if motion_off { 0.0 } else { sim.dream.theme.spec().mood.trails };
        } else {
            let t = self.wall;
            let (cx, cz, bg_theme) = {
                let bg = self.menu_background(t);
                let mid = bg.dream.route[bg.dream.route.len() / 2];
                let c = Dream::center(mid);
                (c.0, c.1, bg.dream.theme)
            };
            let a = t * 0.12;
            self.cam.pos = Vec3::new(cx + a.cos() * 16.0, 8.0 + (t * 0.2).sin(), cz + a.sin() * 16.0);
            self.cam.target = Vec3::new(cx, 1.5, cz);
            let bg = &self.menu_sim.as_ref().unwrap().0;
            scene.spot_k = 0.0;
            scene.mood = Default::default();
            scene.render(gl, bg, &self.cam, aspect, internal, t, dt, true, t);
            trails = bg_theme.spec().mood.trails * 0.5;
        }
        if self.flash > 0.0 {
            tint = [0.9, 0.05, 0.1];
            tint_strength = tint_strength.max(self.flash * 0.4);
        }
        if self.flow.screen == Screen::Summary || self.flow.screen == Screen::WakeDoor {
            tint = [1.0, 1.0, 1.0];
            tint_strength = tint_strength.max(0.15 * (self.flow.screen_t / 0.8).min(1.0));
        }
        renderer.set_exposure(kaleido);
        renderer.set_trails(trails);
        renderer.set_color_grade(grade.to_engine());
        // Blur and colour drift have no slot in the engine's grade: they ride in the overlay table.
        // The print amount rides there too (slot 9), so the overlay is always on.
        let mut ring_alpha = grade.to_ring().unwrap_or([0.0; look::RING]);
        ring_alpha[look::PRINT_SLOT] = mood.print();
        renderer.set_overlay(Some(ScreenOverlay { centre_px: [0.0; 2], half_diag_px: 1.0, inner: 0.0, outer: 1.0, ring_alpha, grain_offset: [0.0; 2], grain_tile_px: 1.0, grain_strength: 0.0 }));
        renderer.set_bloom(gl, Some(BloomSettings { intensity: BLOOM.intensity + 0.55 * grade.bloom, threshold: BLOOM.threshold - 0.3 * grade.bloom, ..BLOOM }));
        let dither = 0.5 + settings.grain * 0.8;
        // Finer colour steps and a lighter dither, so clay shades smoothly like a photograph.
        let post = PostParams { color_levels: if clay_shot { 255.0 } else { mood.color_levels(if in_dream { 56.0 } else { 26.0 }) }, dither_strength: if clay_shot { 0.0 } else if in_dream { dither * 0.5 } else { dither }, tint_color: tint, tint_strength };
        renderer.present(gl, size, &post);
        self.renderer = Some(renderer);
        self.scene = Some(scene);

        // Interface.
        let es = self.egui.as_mut().unwrap();
        let scale = (size.1 as f32 / 720.0).max(0.6);
        es.ui_scale = 1.0;
        let install = !self.fonts_ready;
        self.fonts_ready = true;
        let flow = &self.flow;
        let wall = self.wall;
        let fp = &self.fp;
        let wheel = &self.wheel;
        let vignette_k = settings.vignette;
        let out = es.run(size, |c| {
            if install {
                ui::install_fonts(c);
                return;
            }
            use dust_engine::ui::egui::{LayerId, Order};
            let p = c.layer_painter(LayerId::new(Order::Foreground, dust_engine::ui::egui::Id::new("dreamscape")));
            let rect = c.screen_rect();
            let mut m = ui::Metrics::new(rect);
            m.u = (rect.height() / 720.0).max(0.6);
            let _ = scale;
            if matches!(flow.screen, Screen::Playing | Screen::Pause) || (flow.screen == Screen::Title) {
                ui::vignette(&p, rect, vignette_k);
            }
            match flow.screen {
                Screen::Title => ui::draw_title(&p, &m, flow, wall),
                Screen::Playing => {
                    let fp_t = if flow.sim.as_ref().map_or(false, scene::clay_level) { (wall * 12.0).floor() / 12.0 } else { wall };
                    fp.draw(&p, &m, fp_t);
                    ui::draw_hud(&p, &m, flow, wall);
                    if let Some(sim) = flow.sim.as_ref() {
                        moments::draw_hands(&p, &m, &sim.p.lucid, wall);
                    }
                    wheel.draw(&p, &m);
                    if let Some(c) = &flow.chapter {
                        story::draw_chapter(&p, &m, c);
                    }
                }
                Screen::Note => {
                    ui::draw_hud(&p, &m, flow, wall);
                    if let Some(r) = &flow.reading {
                        story::draw_reading(&p, &m, r, flow.screen_t);
                    }
                }
                Screen::Flashback => moments::draw_flashback(&p, &m, flow),
                Screen::Journal => moments::draw_journal(&p, &m, flow),
                Screen::Photo => moments::draw_photo(&p, &m, flow),
                Screen::Pick => {
                    ui::draw_hud(&p, &m, flow, wall);
                    ui::draw_pick(&p, &m, flow, wall);
                }
                Screen::Moth => ui::draw_moth(&p, &m, flow, wall),
                Screen::Event => ui::draw_event(&p, &m, flow, wall),
                Screen::WakeDoor => ui::draw_wake_door(&p, &m, flow, wall),
                Screen::Summary => ui::draw_summary(&p, &m, flow, wall),
                Screen::Cards => ui::draw_cards(&p, &m, flow, wall),
                Screen::Packs => ui::draw_packs(&p, &m, flow, wall),
                Screen::Store => ui::draw_store(&p, &m, flow, wall),
                Screen::Codex => ui::draw_codex(&p, &m, flow, wall),
                Screen::Booklet => ui::draw_booklet(&p, &m, flow, wall),
                Screen::Achievements => ui::draw_achievements(&p, &m, flow, wall),
                Screen::Loadout => ui::draw_loadout(&p, &m, flow, wall),
                Screen::Settings => ui::draw_settings(&p, &m, flow, wall),
                Screen::Help => ui::draw_help(&p, &m, flow, wall),
                Screen::Code => ui::draw_code(&p, &m, flow, wall),
                Screen::Memories => ui::draw_memories(&p, &m, flow, wall),
                Screen::Ending => ui::draw_ending(&p, &m, flow, wall),
                Screen::Shadow => ui::draw_shadow(&p, &m, flow, wall),
                Screen::Meet => ui::draw_meet(&p, &m, flow, wall),
                Screen::Pause => {
                    ui::draw_hud(&p, &m, flow, wall);
                    ui::draw_pause(&p, &m, flow, wall);
                }
            }
        });
        es.paint(size, out);

        if self.flow.screen == Screen::Photo && self.flow.photo.capture {
            let px = grab_rgba(gl, size);
            self.keep_postcard(&px, size);
        }

        // Debug: DREAMSCAPE_REC=dir also saves every frame before the shot, for a video.
        // DREAMSCAPE_REC_FROM=frame skips the frames before it.
        let rec_from = std::env::var("DREAMSCAPE_REC_FROM").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(0);
        if let (Some(dir), Some(_), true) = (std::env::var("DREAMSCAPE_REC").ok(), &self.opts.shot, self.frame >= rec_from) {
            let px = grab_rgba(gl, size);
            dust_engine::texture::save_rgba8_png(std::path::Path::new(&format!("{dir}/{:05}.png", self.frame)), &px, size.0, size.1)?;
        }
        if let Some(path) = &self.opts.shot {
            if self.frame >= self.opts.shot_at {
                save_png(gl, size, path)?;
                log::info!("saved {path}");
                ctx.should_quit = true;
            }
        }
        Ok(())
    }
}

/// The frame just drawn, top row first.
fn grab_rgba(gl: &glow::Context, size: (u32, u32)) -> Vec<u8> {
    let (w, h) = size;
    let mut px = vec![0u8; (w * h * 4) as usize];
    unsafe {
        gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(&mut px));
    }
    let row = (w * 4) as usize;
    px.chunks(row).rev().flatten().copied().collect()
}

fn save_png(gl: &glow::Context, size: (u32, u32), path: &str) -> Result<()> {
    let (w, h) = size;
    let flipped = grab_rgba(gl, size);
    // A blank frame is a bug worth failing on.
    let lit = flipped.chunks(4).filter(|p| p[0] > 12 || p[1] > 12 || p[2] > 12).count();
    if lit < (w * h / 50) as usize {
        anyhow::bail!("screenshot is almost entirely black ({lit} lit pixels)");
    }
    dust_engine::texture::save_rgba8_png(std::path::Path::new(path), &flipped, w, h)?;
    Ok(())
}

/// Android entry point: SDL's Java activity loads this library and calls
/// `SDL_main`. Everything this game needs is compiled in, so only the save
/// folder has to be chosen.
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "C" fn SDL_main(
    _argc: std::os::raw::c_int,
    _argv: *mut *mut std::os::raw::c_char,
) -> std::os::raw::c_int {
    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("dreamscape2")
            .with_max_level(log::LevelFilter::Info),
    );
    match dust_engine::platform::android::init("dreamscape2") {
        Ok((_, saves)) => std::env::set_var("DREAMSCAPE_SAVE", saves.join("save.ron")),
        Err(e) => {
            log::error!("setup failed: {e:#}");
            dust_engine::platform::android::show_error("Could not start", &format!("{e:#}"));
            return 1;
        }
    }
    match main() {
        Ok(()) => 0,
        Err(e) => {
            log::error!("game exited with error: {e:#}");
            dust_engine::platform::android::show_error("The game stopped", &format!("{e:#}"));
            1
        }
    }
}

fn main() -> Result<()> {
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).try_init();
    App::run("Dreamscape", 1280, 720, Dreamscape::new())
}

/// Ease the head round to look at `at` from a dreamer standing at `me`.
fn turn_to(cam: &mut Camera, me: Vec3, at: Vec3, dt: f32) {
    let eye = me + Vec3::Y * scene::EYE_HEIGHT;
    let d = at - eye;
    let flat = Vec2::new(d.x, d.z);
    if flat.length() < 0.2 {
        return;
    }
    let yaw = flat.x.atan2(-flat.y);
    let pitch = d.y.atan2(flat.length()).clamp(-scene::PITCH_LIMIT, scene::PITCH_LIMIT);
    let k = 1.0 - (-dt * 5.0).exp();
    let dy = (yaw - cam.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    cam.look(dy * k, (pitch - cam.pitch) * k);
}
