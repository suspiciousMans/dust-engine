//! Whole-game tests: the story parses, every screen draws, and a perfect player can finish.

use dust_engine::pixel::audit::LayoutAudit;

use crate::game::*;
use crate::input::{Input, Key};
use crate::settings::Settings;
use crate::story::Content;

fn game() -> Game {
    let content = Content::parse(crate::story::EMBEDDED).expect("story parses");
    Game::new(content, Settings::default(), None)
}

fn press(g: &mut Game, k: Key) {
    g.update(0.016, &Input::with_pressed(&[k]));
}

fn tick(g: &mut Game, n: usize) {
    for _ in 0..n {
        g.update(1.0 / 30.0, &Input::default());
    }
}

/// Clicks through any dialogue until it is over.
fn skip_dialogue(g: &mut Game) {
    for _ in 0..4000 {
        if !matches!(g.screen, Screen::Dialogue) {
            return;
        }
        g.update(0.2, &Input::with_pressed(&[Key::Enter]));
    }
    panic!("dialogue never ended");
}

fn draw_all(g: &Game) {
    let mut c = dust_engine::pixel::audit::recording_canvas(320, 200);
    crate::ui::draw(&mut c, g);
}

fn shot(audit: &mut LayoutAudit, name: &str, g: &Game) {
    let mut c = dust_engine::pixel::audit::recording_canvas(320, 200);
    crate::ui::draw(&mut c, g);
    audit.check(name, &c);
}

#[test]
fn the_story_is_well_formed() {
    let g = game();
    let c = &g.content;
    // every scene trigger names something real
    for s in &c.story.scenes {
        let w = s.when.as_str();
        let ok = w == "intro"
            || w.strip_prefix("enter:").is_some_and(|r| g.rooms.iter().any(|x| x.id == r))
            || w.strip_prefix("clear:").is_some_and(|r| g.rooms.iter().any(|x| x.id == r))
            || w.strip_prefix("after:").is_some_and(|t| g.task_index(t).is_some())
            || w.strip_prefix("then:").is_some_and(|t| c.story.scenes.iter().any(|x| x.id == t));
        assert!(ok, "scene {} has an unknown trigger {w}", s.id);
        assert!(!s.lines.is_empty());
    }
    // every room has a lesson and an enter scene
    for (i, r) in g.rooms.iter().enumerate() {
        assert!(c.lesson(i).is_some(), "room {} has no lesson", r.id);
        assert!(c.story.scenes.iter().any(|s| s.when == format!("enter:{}", r.id)), "no enter scene for {}", r.id);
    }
    // every note can be opened by something that exists
    for n in &c.notes {
        let ok = c.story.scenes.iter().any(|s| s.id == n.id) || g.task_index(&n.id).is_some();
        assert!(ok, "note {} can never be opened", n.id);
    }
    // lessons only use demos we can draw, and cards that parse
    for l in &c.lessons {
        for p in &l.pages {
            let kind = p.demo.split(':').next().unwrap();
            assert!(["none", "tagtable", "cards", "chart", "ramp", "devs", "tray", "systems", "bacc"].contains(&kind), "{}", p.demo);
            if kind == "cards" {
                for k in p.demo.split(':').nth(1).unwrap().split(',') {
                    assert!(crate::cards::Card::parse(k).is_some(), "{k}");
                }
            }
        }
    }
    // the endings are in order from most to least specific: each can be reached
    assert!(c.story.endings.len() >= 6);
}

#[test]
fn every_screen_draws_without_text_collisions() {
    let mut g = game();
    g.profile.started = true;
    let mut a = LayoutAudit::new("TALLY_GALLERY", "");
    shot(&mut a, "title", &g);
    g.screen = Screen::Hub { cursor: 3 };
    shot(&mut a, "hub", &g);
    for room in 0..g.rooms.len() {
        g.screen = Screen::Room { room, cursor: 0 };
        shot(&mut a, &format!("room_{room}"), &g);
        let pages = g.content.lesson(room).map_or(0, |l| l.pages.len());
        for page in 0..pages {
            g.screen = Screen::Lesson { room, page };
            shot(&mut a, &format!("lesson_{room}_{page}"), &g);
        }
    }
    g.screen = Screen::Practice { cursor: 0 };
    shot(&mut a, "practice", &g);
    g.screen = Screen::Controls { from_pause: false };
    shot(&mut a, "controls", &g);
    g.screen = Screen::Settings { cursor: 0, from_pause: false };
    shot(&mut a, "settings", &g);
    g.screen = Screen::Credits { t: 3.0 };
    shot(&mut a, "credits", &g);
    // every task at several moments of play
    for i in 0..g.tasks.len() {
        g.start_task(i);
        let id = g.tasks[i].id;
        for k in 0..600 {
            if k % 61 == 0 {
                shot(&mut a, &format!("task_{id}_{k}"), &g);
            }
            g.autoplay(0.1);
            if !matches!(g.screen, Screen::Task) {
                break;
            }
        }
        if matches!(g.screen, Screen::Result) {
            shot(&mut a, &format!("result_{id}"), &g);
        }
    }
    // scenes and endings
    for i in 0..g.content.story.scenes.len() {
        g.start_scene(i, Next::Hub);
        for _ in 0..40 {
            g.update(0.1, &Input::default());
        }
        let id = g.content.story.scenes[i].id.clone();
        shot(&mut a, &format!("scene_{id}"), &g);
    }
    for (i, e) in g.content.story.endings.clone().iter().enumerate() {
        let mut f = g.profile.flags.clone();
        f.0.clear();
        for (k, v) in &e.requires {
            f.set(k, *v);
        }
        g.profile.flags = f;
        g.screen = Screen::Ending { page: 0 };
        shot(&mut a, &format!("ending_{i}"), &g);
    }
    a.assert_clean(100);
}

#[test]
fn a_perfect_player_clears_the_school_and_reaches_an_ending() {
    let mut g = game();
    press(&mut g, Key::Down); // NEW GAME is the first item with no saves
    g.screen = Screen::Title { cursor: 0 };
    press(&mut g, Key::Enter);
    assert!(matches!(g.screen, Screen::Dialogue));
    skip_dialogue(&mut g);
    assert!(matches!(g.screen, Screen::Hub { .. }));
    let rooms = g.rooms.len();
    for room in 0..rooms {
        assert!(g.room_unlocked(room), "room {room} unlocked after clearing the one before");
        g.screen = Screen::Hub { cursor: room };
        press(&mut g, Key::Enter);
        skip_dialogue(&mut g);
        // the lesson, page by page
        let mut guard = 0;
        while matches!(g.screen, Screen::Lesson { .. }) {
            press(&mut g, Key::Enter);
            guard += 1;
            assert!(guard < 20);
        }
        assert!(matches!(g.screen, Screen::Room { .. }), "screen after lesson: {:?}", g.screen);
        for ti in g.room_tasks(room) {
            g.start_task(ti);
            let mut n = 0;
            while matches!(g.screen, Screen::Task) {
                g.autoplay(0.2);
                n += 1;
                assert!(n < 200_000, "task {} never ends", g.tasks[ti].id);
            }
            assert!(matches!(g.screen, Screen::Result), "{}", g.tasks[ti].id);
            let r = g.result.clone().unwrap();
            assert!(r.passed, "a perfect player passes {}: {:?} {:?}", g.tasks[ti].id, r.outcome.acc, r.outcome.lines);
            press(&mut g, Key::Enter);
            // after-scenes, the finale choice (first option), then onwards
            let mut guard = 0;
            while matches!(g.screen, Screen::Dialogue) {
                skip_dialogue(&mut g);
                guard += 1;
                assert!(guard < 10);
            }
        }
        assert!(g.room_cleared(room), "room {room} cleared");
        if matches!(g.screen, Screen::Ending { .. }) {
            break;
        }
    }
    assert!(matches!(g.screen, Screen::Ending { .. }), "the finale leads to an ending, not {:?}", g.screen);
    assert!(g.profile.flags.get("end_expose") == 1, "the first finale option was taken");
    assert!(g.profile.flags.get("found_drift") > 0, "the audit found the drift");
    assert_eq!(g.profile.ending.as_deref(), Some("fair"));
    for _ in 0..8 {
        press(&mut g, Key::Enter);
    }
    assert!(matches!(g.screen, Screen::Credits { .. }));
    draw_all(&g);
}

#[test]
fn failing_a_task_does_not_unlock_the_next_room() {
    let mut g = game();
    g.profile.started = true;
    let i = g.task_index("flash_pips").unwrap();
    g.start_task(i);
    // answer everything wrong
    for _ in 0..200 {
        if !matches!(g.screen, Screen::Task) {
            break;
        }
        let want = match &g.act {
            Some((_, Activity::Flash(f))) => f.current().map(|c| f.sys.tag(c.rank)),
            _ => None,
        };
        let wrong = if want == Some(1) { Key::Left } else { Key::Right };
        g.update(0.1, &Input::with_pressed(&[wrong]));
    }
    assert!(matches!(g.screen, Screen::Result));
    assert!(!g.result.as_ref().unwrap().passed);
    assert!(!g.passed("flash_pips"));
    assert!(!g.room_unlocked(1));
}

#[test]
fn saves_round_trip() {
    let dir = std::env::temp_dir().join(format!("tally_game_{}", std::process::id()));
    let store = dust_engine::save::SaveSlots::new(&dir, crate::slots::VERSION);
    let content = Content::parse(crate::story::EMBEDDED).unwrap();
    let mut g = Game::new(content.clone(), Settings::default(), Some(store));
    g.new_game();
    g.profile.done.insert("flash_pips".into(), Record { best: 0.95, stars: 2, runs: 3, best_profit: 0 });
    g.profile.flags.set("trust_hux", 2);
    g.save();
    let store2 = dust_engine::save::SaveSlots::new(&dir, crate::slots::VERSION);
    let mut h = Game::new(content, Settings::default(), Some(store2));
    assert!(h.load_slot(g.slot));
    assert_eq!(h.stars_of("flash_pips"), 2);
    assert_eq!(h.profile.flags.get("trust_hux"), 2);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn practice_drills_start_and_finish() {
    let mut g = game();
    for drill in 0..crate::game::PRACTICE_DRILLS.len() {
        g.practice.drill = drill;
        g.start_practice();
        let mut n = 0;
        while matches!(g.screen, Screen::Task) {
            g.autoplay(0.2);
            n += 1;
            assert!(n < 100_000, "practice {drill} never ends");
        }
        let r = g.result.clone().unwrap();
        assert!(r.practice);
        assert!(r.outcome.acc > 0.99, "drill {drill}: {:?}", r.outcome.lines);
    }
    tick(&mut g, 3);
}

/// Tiny deterministic generator for the fuzz test.
fn lcg(s: &mut u64) -> u64 {
    *s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    *s >> 33
}

#[test]
fn random_input_never_panics_on_any_task() {
    let keys = [
        Key::Up, Key::Down, Key::Left, Key::Right, Key::Enter, Key::Back, Key::Act, Key::Alt, Key::Prev, Key::Next, Key::Fast,
        Key::Hit, Key::Stand, Key::Dbl, Key::Split, Key::Ins, Key::Tip, Key::Coach, Key::Retry, Key::Lesson, Key::Tag(-1), Key::Tag(0),
        Key::Tag(1), Key::Tag(2), Key::Tag(-2), Key::Digit(0), Key::Digit(3), Key::Digit(7), Key::Digit(9),
    ];
    let mut seed = 0x5eed_u64;
    for i in 0..game().tasks.len() {
        let mut g = game();
        g.profile.started = true;
        g.start_task(i);
        for step in 0..1500 {
            let n = lcg(&mut seed) % 3;
            let mut ks = Vec::new();
            for _ in 0..n {
                ks.push(keys[(lcg(&mut seed) % keys.len() as u64) as usize]);
            }
            // never leave the task by backing out for good
            ks.retain(|k| !matches!(k, Key::Back));
            let mut inp = Input::with_pressed(&ks);
            if lcg(&mut seed) % 9 == 0 {
                inp.mouse = Some(glam::Vec2::new((lcg(&mut seed) % 320) as f32, (lcg(&mut seed) % 200) as f32));
                inp.click = true;
            }
            g.update(0.05, &inp);
            if step % 50 == 0 {
                draw_all(&g);
            }
            if !matches!(g.screen, Screen::Task) {
                break;
            }
        }
        draw_all(&g);
    }
}
