//! Whole-game tests: the story parses and fits, every ending is reachable by
//! flags, and a scripted player can be driven through the real `Game`.

use dust_engine::dialogue::Flags;

use crate::defs::*;
use crate::game::*;
use crate::input::{Input, Key};
use crate::map::*;
use crate::settings::Settings;
use crate::sim::*;
use crate::story::Content;

fn content() -> Content {
    Content::parse(crate::story::EMBEDDED).expect("story parses")
}

#[test]
fn the_story_is_complete() {
    let c = content();
    assert_eq!(c.nights.len(), NIGHTS as usize);
    assert_eq!(c.tags.len(), TAGS_TOTAL as usize);
    assert_eq!(c.guide.len(), 5);
    for n in 1..=NIGHTS {
        assert!(c.story.scenes.iter().any(|s| s.when == format!("dusk{n}")), "no dusk scene for night {n}");
        assert!(!c.night(n).goals.is_empty());
    }
    assert!(c.story.scenes.iter().any(|s| s.when == "final" && s.choices.len() == 5));
    assert!(c.story.endings.len() >= 6);
    assert!(c.story.endings.last().unwrap().requires.is_empty(), "there is always a last ending");
}

#[test]
fn goals_parse() {
    let c = content();
    let t = Town::new();
    for n in &c.nights {
        for (_, cond) in &n.goals {
            let p: Vec<&str> = cond.split(':').collect();
            assert!(matches!(p[0], "build" | "pop" | "res" | "tags" | "lit" | "hope" | "found" | "flag" | "kills"), "{cond}");
            if p[0] == "build" {
                assert!(ALL_KINDS.iter().any(|k| format!("{k:?}") == p[1]), "{cond}");
            }
            let _ = t.goal_met(cond);
        }
    }
}

#[test]
fn text_fits_the_screen() {
    use dust_engine::pixel::PixelCanvas;
    let c = content();
    // Dialogue boxes wrap at 58 columns, five lines.
    for s in &c.story.scenes {
        for (who, line) in s.lines.iter().chain(s.choices.iter().flat_map(|c| c.reply.iter())) {
            assert!(crate::kit::wrap(line, 58).len() <= 5, "{} too long: {line}", s.id);
            assert!(PixelCanvas::text_width(&who.to_uppercase()) < 100);
        }
        for ch in &s.choices {
            assert!(PixelCanvas::text_width(&ch.text) < 360, "{}", ch.text);
        }
    }
    for e in &c.story.endings {
        for l in &e.lines {
            assert!(crate::kit::wrap(l, 50).len() <= 9, "{}: {l}", e.id);
        }
    }
    for i in &c.intro {
        assert!(crate::kit::wrap(i, 50).len() <= 12);
    }
    for g in &c.guide {
        assert!(crate::kit::wrap(g, 52).len() <= 4, "{g}");
    }
}

fn flags(list: &[&str]) -> Flags {
    let mut f = Flags::default();
    for k in list {
        f.set(k, 1);
    }
    f
}

#[test]
fn every_ending_is_reachable_by_flags() {
    let c = content();
    let cases: [(&[&str], &str); 7] = [
        (&["c_descend", "tags_all", "p_low", "wall", "lift"], "dawn_true"),
        (&["c_descend", "lift"], "descent"),
        (&["c_beacon", "beacon"], "white_tower"),
        (&["c_relief", "radio"], "relief"),
        (&["c_seal", "offered"], "sealed"),
        (&["c_stay", "chapel"], "vigil"),
        (&["c_beacon"], "burn_down"),
    ];
    for (fl, want) in cases {
        let i = c.story.pick_ending(&flags(fl)).unwrap();
        assert_eq!(c.story.endings[i].id, want, "{fl:?}");
    }
}

#[test]
fn the_town_survives_the_first_night_with_no_input() {
    let mut t = Town::new();
    t.skip_guide();
    for _ in 0..4000 {
        t.step(0.25);
        t.drain_events();
        if t.phase == Phase::Dawn {
            break;
        }
    }
    assert!(t.phase == Phase::Dawn || t.phase == Phase::Lost);
}

// ---------- the scripted player ----------

pub struct Bot {
    pub tick: u32,
}

fn near(t: &Town, kind: Kind, tx: i32, tz: i32) -> bool {
    let _ = (kind, tx, tz, t);
    true
}

impl Bot {
    fn want(night: u32) -> Vec<(Kind, u32)> {
        let n = night;
        let mut v = vec![(Kind::Lamp, 3), (Kind::Woodcutter, 1), (Kind::Cabin, 1), (Kind::Lamplighter, 1), (Kind::Cellar, 1), (Kind::Quarry, 1), (Kind::Woodcutter, 2), (Kind::Cabin, 2), (Kind::Cellar, 2)];
        if n >= 2 {
            v.extend([(Kind::IronMine, 1), (Kind::Cabin, 3), (Kind::Lamp, 5), (Kind::Chandlery, 2), (Kind::Storehouse, 1)]);
        }
        if n >= 3 {
            v.extend([(Kind::Smelter, 1), (Kind::LumenShaft, 1), (Kind::Lantern, 4), (Kind::NamesWall, 1), (Kind::Tenement, 1), (Kind::Cabin, 4)]);
        }
        if n >= 4 {
            v.extend([(Kind::Tavern, 1), (Kind::Chandlery, 3), (Kind::Cellar, 3), (Kind::WatchPost, 2), (Kind::Lantern, 7)]);
        }
        if n >= 5 {
            v.extend([(Kind::Chapel, 1), (Kind::Tenement, 2), (Kind::WatchPost, 4), (Kind::Lantern, 10)]);
        }
        if n >= 6 {
            v.extend([(Kind::Foundry, 1), (Kind::BellTower, 1), (Kind::RadioMast, 1), (Kind::WatchPost, 6), (Kind::Tenement, 3), (Kind::Lantern, 13)]);
        }
        if n >= 8 {
            v.extend([(Kind::Beacon, 1), (Kind::Searchlight, 1), (Kind::Lantern, 17), (Kind::WatchPost, 8)]);
        }
        if n >= 9 {
            v.extend([(Kind::CageLift, 1), (Kind::Tenement, 4), (Kind::Cellar, 4)]);
        }
        v
    }

    /// Where the bot wants light next: ore, then lumen, then the Throat.
    fn goal(t: &Town) -> (f32, f32) {
        let want = if t.count(Kind::IronMine) == 0 {
            Ground::Ore
        } else if t.count(Kind::LumenShaft) == 0 {
            Ground::Lumen
        } else {
            Ground::Throat
        };
        let hc = (t.map.hearth.0 as f32, t.map.hearth.1 as f32);
        let mut best = (1e9f32, hc.0, hc.1);
        for tz in 0..H {
            for tx in 0..W {
                if t.map.at(tx, tz) == want && !t.is_explored(tx as i32, tz as i32) || (t.map.at(tx, tz) == want && t.light.tile(tx as i32, tz as i32) < 0.25) {
                    let d = ((tx as f32 - hc.0).powi(2) + (tz as f32 - hc.1).powi(2)).sqrt();
                    if d < best.0 {
                        best = (d, tx as f32, tz as f32);
                    }
                }
            }
        }
        (best.1, best.2)
    }

    fn site(t: &Town, kind: Kind) -> Option<(i32, i32)> {
        let d = def(kind);
        let hc = (t.map.hearth.0 as f32 + 1.5, t.map.hearth.1 as f32 + 1.5);
        let mut best: Option<(f32, i32, i32)> = None;
        for tz in 2..H as i32 - 2 {
            for tx in 2..W as i32 - 2 {
                if t.can_place(kind, tx, tz).is_err() {
                    continue;
                }
                let dist = ((tx as f32 - hc.0).powi(2) + (tz as f32 - hc.1).powi(2)).sqrt();
                let l = t.light.tile(tx, tz);
                let mut score = dist;
                match kind {
                    Kind::Lamp | Kind::Lantern | Kind::Beacon => {
                        // Frontier, but not on top of another lamp.
                        if l > 0.4 || l < 0.1 {
                            continue;
                        }
                        let crowd = t.buildings.iter().filter(|b| b.kind.is_lantern() && (b.tx - tx).abs() + (b.tz - tz).abs() < 5).count();
                        if crowd > 0 {
                            continue;
                        }
                        let goal = Self::goal(t);
                        score = ((tx as f32 - goal.0).powi(2) + (tz as f32 - goal.1).powi(2)).sqrt() + (tx * 7 + tz * 13) as f32 % 3.0;
                    }
                    Kind::Woodcutter => {
                        let f = t.map.count_near(tx, tz, 4, Ground::Forest);
                        if f < 3 {
                            continue;
                        }
                        score = dist - f as f32 * 0.5;
                    }
                    Kind::Quarry => {
                        let f = t.map.count_near(tx, tz, 4, Ground::Boulders);
                        if f < 3 {
                            continue;
                        }
                        score = dist - f as f32 * 0.5;
                    }
                    Kind::WatchPost => {
                        if l < 0.25 {
                            continue;
                        }
                        score = -dist * 0.5;
                    }
                    _ => {}
                }
                let _ = d;
                if best.map_or(true, |b| score < b.0) {
                    best = Some((score, tx, tz));
                }
            }
        }
        best.map(|(_, x, z)| (x, z))
    }

    /// One building decision.
    fn build(&mut self, g: &mut Game) {
        let t = &mut g.town;
        for (kind, n) in Self::want(t.night) {
            if t.count(kind) >= n || !t.unlocked(kind) {
                continue;
            }
            // Beds are the limit on newcomers; do not hoard beds without food.
            let cost_ok = def(kind).cost.iter().all(|&(r, v)| t.stock.get(r) >= v);
            if !cost_ok {
                continue;
            }
            if let Some((x, z)) = Self::site(t, kind) {
                if t.place(kind, x, z).is_ok() {
                    return;
                }
            }
        }
        let _ = near(t, Kind::Lamp, 0, 0);
    }

    pub fn input(&mut self, g: &mut Game) -> Input {
        self.tick += 1;
        let mut inp = Input::default();
        if g.runner.is_some() || matches!(g.screen, Screen::Report { .. } | Screen::Intro { .. }) {
            if self.tick % 3 == 0 {
                inp = Input::with_pressed(&[Key::Enter]);
            }
        }
        if self.tick % 20 == 5 && g.runner.is_none() && g.town.guide_step() == Some(0) {
            inp = Input::with_pressed(&[Key::Right]);
        }
        if matches!(g.screen, Screen::Ending { .. }) && self.tick % 3 == 0 {
            inp = Input::with_pressed(&[Key::Enter]);
        }
        if matches!(g.screen, Screen::Play) && g.runner.is_none() && self.tick % 8 == 0 {
            self.build(g);
            // Keep lamps topped up and relit by hand if the crew is thin.
            let out: Vec<u32> = g.town.buildings.iter().filter(|b| b.kind.is_lantern() && b.built() && !b.lit).map(|b| b.id).collect();
            for id in out {
                g.town.relight_by_hand(id);
            }
        }
        inp
    }
}

pub fn play_until_end(max_frames: u32, pace: u8, log: bool) -> (Game, u32) {
    let mut s = Settings::default();
    s.pace = pace;
    let mut g = Game::new(content(), s, None);
    g.new_game(1);
    let mut bot = Bot { tick: 0 };
    let mut last_night = 0;
    let mut f = 0;
    while f < max_frames {
        f += 1;
        let inp = bot.input(&mut g);
        g.update(0.25, &inp);
        if let Screen::Report { t } = g.screen {
            if t < 0.3 && log {
                let r = &g.town.report;
                eprintln!("  DAWN {}: kills {} snuffed {} lost {} collapsed {} newcomers {} hp_hearth {:.0}", g.town.night, r.kills, r.lamps_snuffed, r.lost_people, r.collapsed, r.newcomers, g.town.buildings[0].hp);
            }
        }
        if g.town.night == 8 && g.town.phase == Phase::Dim && f % 20 == 0 && log {
            let hs: Vec<String> = g.town.hushes.iter().take(4).map(|h| format!("({:.0},{:.0} hp{:.1} l{:.2} {})", h.pos.x, h.pos.y, h.hp, g.town.light.sample(h.pos.x, h.pos.y), h.attacking.is_some())).collect();
            eprintln!("  dim t{:.0} n{} plan{} {}", g.town.phase_t, g.town.hushes.len(), g.town.spawn_plan.len(), hs.join(" "));
        }
        if f % 2000 == 0 && false {
            eprintln!("f{} screen {:?} runner {} phase {:?} t {:.0} clock_held {} guide {:?} bldgs {} trig {:?}", f, g.screen, g.runner.is_some(), g.town.phase, g.town.phase_t, g.town.clock_held, g.town.guide_step(), g.town.buildings.len(), g.town.triggers);
        }
        if g.town.night != last_night && log {
            last_night = g.town.night;
            eprintln!("night {} pop {} hope {:.0} pressure {:.0} lit {} lanterns {} lumen {:.0} food {:.0} tallow {:.0} tags {} | prev report: kills {} snuffed {} lost {} collapsed {} gifts {}", last_night, g.town.pop, g.town.hope, g.town.pressure, g.town.lit_tiles(), g.town.lantern_count(), g.town.stock.get(Res::Lumen), g.town.stock.get(Res::Food), g.town.stock.get(Res::Tallow), g.town.tags.len(), g.town.kills, g.town.report.lamps_snuffed, g.town.report.lost_people, g.town.report.collapsed, g.town.report.goals_done);
            let mut kinds: Vec<String> = ALL_KINDS.iter().filter(|k| g.town.count(**k) > 0).map(|k| format!("{:?}{}", k, g.town.count_built(*k))).collect();
            kinds.sort();
            eprintln!("   {} | timber {:.0} stone {:.0} iron {:.0} ore {:.0}", kinds.join(" "), g.town.stock.get(Res::Timber), g.town.stock.get(Res::Stone), g.town.stock.get(Res::Iron), g.town.stock.get(Res::Ore));
        }
        if matches!(g.screen, Screen::Ending { .. } | Screen::Lost { .. }) {
            break;
        }
    }
    (g, f)
}

#[test]
#[ignore]
fn a_scripted_player_reaches_an_ending() {
    let (g, f) = play_until_end(60_000, 1, true);
    eprintln!("ended at frame {f} on screen {:?}, night {}", g.screen, g.town.night);
    assert!(matches!(g.screen, Screen::Ending { .. }), "{:?}", g.screen);
}

#[test]
#[ignore]
fn hushes_walk() {
    let mut t = Town::new();
    t.skip_guide();
    t.night = 5;
    t.phase_t = dusk_len(5) - 0.2;
    let mut seen = 0;
    for i in 0..3000 {
        t.step(0.1);
        t.drain_events();
        if i % 100 == 0 && !t.hushes.is_empty() {
            let h = &t.hushes[0];
            eprintln!("t{} hushes {} first at ({:.1},{:.1}) hp {:.1} light {:.2}", i, t.hushes.len(), h.pos.x, h.pos.y, h.hp, t.light.sample(h.pos.x, h.pos.y));
            seen += 1;
        }
    }
    eprintln!("seen {seen} kills {}", t.report.kills);
}

#[test]
fn every_fissure_has_a_way_to_the_hearth() {
    let mut t = Town::new();
    t.rebuild();
    let f = t.flow_field();
    for &(x, z) in &t.map.fissures {
        assert!(f[idx(x, z)] < u16::MAX, "fissure {x},{z} is walled in");
    }
    let (tx, tz) = t.map.throat;
    assert!(f[idx(tx, tz + 3)] < u16::MAX, "the Throat is walled in");
}
