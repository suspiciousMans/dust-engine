use crate::plan;
use crate::puzzles;
use crate::sim::*;

#[test]
fn every_reference_solution_fills_the_order() {
    let mut bad = vec![];
    for p in puzzles::all() {
        match plan::reference(&p) {
            Err(e) => bad.push(format!("{}: plan failed: {e}", p.id)),
            Ok(prog) => {
                let r = run(&p, &prog);
                match r.outcome {
                    Outcome::Solved(s) if s.cycles as usize <= prog.len() => println!("{:12} cyc {:3} cost {:3} area {:3} len {} ledger {:?}", p.id, s.cycles, s.cost, s.area, prog.len(), p.ledger),
                    o => bad.push(format!("{}: {:?}", p.id, o)),
                }
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn debug_splice() {
    let p = puzzles::find("splice").unwrap();
    let prog = plan::build(&p, &p.sol_arms, &p.solution[..9]).unwrap();
    let r = run(&p, &prog);
    for f in &r.frames {
        println!("t{} cells {:?} bonds {:?} arms {:?} del {:?}", f.t, f.cells.iter().map(|c| (c.pos.q, c.pos.r, c.kind)).collect::<Vec<_>>(), f.bonds, f.arms.iter().map(|a| (a.dir, a.ext, a.held)).collect::<Vec<_>>(), f.delivered);
    }
    println!("{:?}", prog.tracks[0].steps);
}

// ---- story and flow ---------------------------------------------------------------------------

use crate::game::*;
use crate::input::{Input, Key};
use crate::settings::Settings;
use crate::story::Content;

fn game() -> Game {
    let content = Content::parse(crate::story::EMBEDDED).expect("story parses");
    Game::new(content, Settings::default(), None)
}

#[test]
fn story_triggers_point_at_real_things() {
    let g = game();
    let ids: Vec<&str> = g.puzzles.iter().map(|p| p.id.as_str()).collect();
    let scenes: Vec<&str> = g.content.story.scenes.iter().map(|s| s.id.as_str()).collect();
    for s in &g.content.story.scenes {
        if let Some(p) = s.when.strip_prefix("before:").or_else(|| s.when.strip_prefix("after:")) {
            assert!(ids.contains(&p), "scene {} points at missing puzzle {p}", s.id);
        } else if let Some(p) = s.when.strip_prefix("then:") {
            assert!(scenes.contains(&p), "scene {} follows missing scene {p}", s.id);
        } else if let Some(n) = s.when.strip_prefix("chapter:") {
            assert!(n.parse::<usize>().unwrap() < 6);
        } else {
            assert_eq!(s.when, "intro", "{}", s.id);
        }
        assert!(!s.lines.is_empty());
    }
    for n in &g.content.notes {
        assert!(ids.contains(&n.id.as_str()) || scenes.contains(&n.id.as_str()), "note {} unlocks on nothing", n.id);
    }
    assert!(g.content.chapters.len() >= 6);
}

fn tap(g: &mut Game, k: Key) {
    g.update(0.05, &Input::with_pressed(&[k]));
}

fn idle(g: &mut Game, n: usize) {
    for _ in 0..n {
        g.update(0.2, &Input::default());
    }
}

/// Plays the whole campaign through the real input path, using the keeper's notes for every puzzle.
fn play_through(finale_pick: usize, max_steps: usize) -> Game {
    let mut g = game();
    g.new_game();
    let mut steps = 0;
    while steps < max_steps {
        steps += 1;
        match g.screen.clone() {
            Screen::Dialogue => {
                // Choose: on the finale choice go to the wanted option, elsewhere take the first.
                let at_choice = g.runner.as_ref().map(|r| r.view(&g.content.story, 1)).filter(|v| !v.choices.is_empty());
                if let Some(v) = at_choice {
                    let sc = &g.content.story.scenes[g.runner.as_ref().unwrap().scene()];
                    let want = if sc.id == "finale_choice" { finale_pick } else { 0 };
                    let d = want as i32 - v.cursor as i32;
                    if d != 0 {
                        tap(&mut g, if d > 0 { Key::Down } else { Key::Up });
                        continue;
                    }
                }
                tap(&mut g, Key::Enter);
            }
            Screen::Map { cursor } => {
                let camp: Vec<String> = g.campaign().iter().map(|p| p.id.clone()).collect();
                let next = camp.iter().position(|id| !g.solved(id));
                match next {
                    None => break,
                    Some(i) if i == cursor => tap(&mut g, Key::Enter),
                    Some(i) => {
                        g.screen = Screen::Map { cursor: i };
                    }
                }
            }
            Screen::Bench => {
                let b = g.bench.as_ref().unwrap();
                if b.play.is_none() {
                    if !b.hinted {
                        tap(&mut g, Key::Hint);
                    } else {
                        tap(&mut g, Key::Act);
                    }
                } else {
                    idle(&mut g, 1);
                }
            }
            Screen::Result => tap(&mut g, Key::Enter),
            Screen::Ending { .. } => tap(&mut g, Key::Enter),
            Screen::Credits { .. } => break,
            other => panic!("stuck on {other:?}"),
        }
    }
    g
}

#[test]
fn the_whole_campaign_can_be_played_to_each_ending() {
    for (pick, fin, ending) in [(0, "scatter", "scatter"), (1, "heart", "heart"), (2, "fallow", "fallow")] {
        let mut g = play_through(pick, 20000);
        assert!(matches!(g.screen, Screen::Credits { .. }), "{fin}: stopped at {:?}", g.screen);
        // Every puzzle was solved with the keeper's notes, so the secret ending stays shut.
        assert_eq!(g.profile.flags.get("complete"), 0);
        assert_eq!(g.profile.finale.as_deref(), Some(fin));
        assert_eq!(g.profile.ending.as_deref(), Some(ending), "{fin}");
        assert_eq!(g.campaign().iter().filter(|p| g.solved(&p.id)).count(), g.campaign().len());
    }
}

#[test]
fn a_clean_run_with_scatter_unlocks_the_secret_ending() {
    let mut g = play_through(0, 20000);
    let open = g.content.notes.iter().filter(|n| g.note_open(n)).count();
    assert!(open >= g.content.notes.len() - 1, "{open} of {}", g.content.notes.len());
    for r in g.profile.solved.values_mut() {
        r.hinted = false;
    }
    g.screen = Screen::Credits { t: 0.0 };
    g.after_for_test();
    assert_eq!(g.profile.ending.as_deref(), Some("the_many"));
}

#[test]
fn editing_the_program_by_keys() {
    let mut g = game();
    g.profile.started = true;
    g.enter_bench("fetch");
    // The tutorial puzzle starts with one arm; place a grab with the digit keys.
    tap(&mut g, Key::Digit(3));
    tap(&mut g, Key::Digit(1));
    let b = g.bench.as_ref().unwrap();
    let m = b.rows()[0];
    assert_eq!(b.prog.get(m, 0), Instr::Grab);
    assert_eq!(b.prog.get(m, 1), Instr::RotL);
    assert_eq!(b.cur.1, 2);
    // Instructions the puzzle does not offer are refused.
    tap(&mut g, Key::Digit(7));
    assert_eq!(g.bench.as_ref().unwrap().prog.get(m, 2), Instr::Empty);
    // Clear and delete a column.
    tap(&mut g, Key::Back);
    tap(&mut g, Key::Back);
    assert_eq!(g.bench.as_ref().unwrap().prog.get(m, 1), Instr::Empty);
}

#[test]
fn a_bad_program_stops_with_a_fault_and_marks_the_slot() {
    let mut g = game();
    g.profile.started = true;
    g.enter_bench("fetch");
    for _ in 0..3 {
        tap(&mut g, Key::Digit(1));
    }
    tap(&mut g, Key::Act);
    for _ in 0..600 {
        let mut i = Input::default();
        i.held.push(Key::Fast);
        g.update(0.2, &i);
        if g.bench.as_ref().unwrap().play.as_ref().is_some_and(|p| p.finished) {
            break;
        }
    }
    let b = g.bench.as_ref().unwrap();
    assert!(matches!(b.play.as_ref().unwrap().outcome, Outcome::Timeout), "{:?}", b.play.as_ref().unwrap().outcome);
    assert!(b.msg.contains("NOT FILLED"));
}

#[test]
fn saving_and_loading_through_slots_keeps_programs() {
    let dir = std::env::temp_dir().join(format!("graft_flow_{}", std::process::id()));
    let content = Content::parse(crate::story::EMBEDDED).unwrap();
    let mut g = Game::new(content, Settings::default(), Some(dust_engine::save::SaveSlots::new(&dir, crate::slots::VERSION)));
    g.profile.started = true;
    g.enter_bench("fetch");
    tap(&mut g, Key::Digit(3));
    g.stash_program();
    g.save();
    let mut h = Game::new(Content::parse(crate::story::EMBEDDED).unwrap(), Settings::default(), Some(dust_engine::save::SaveSlots::new(&dir, crate::slots::VERSION)));
    assert!(h.load_slot(1));
    assert_eq!(h.profile.programs["fetch"].tracks[0].steps[0], Instr::Grab);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn the_sandbox_runs_and_edits() {
    let mut g = game();
    g.open_sandbox();
    {
        let b = g.bench.as_mut().unwrap();
        assert!(b.sandbox);
        assert!(b.puz.goals.is_empty());
    }
    tap(&mut g, Key::Arms);
    tap(&mut g, Key::Right); // mount 1 -> reach 1
    tap(&mut g, Key::Arms);
    assert_eq!(g.bench.as_ref().unwrap().prog.arm_count(), 1);
    tap(&mut g, Key::Board);
    tap(&mut g, Key::Digit(2));
    tap(&mut g, Key::Enter);
    assert!(g.bench.as_ref().unwrap().puz.sun.contains(&crate::hex::h(0, 0)));
    tap(&mut g, Key::Digit(9));
    assert_eq!(g.bench.as_ref().unwrap().puz.radius, 4);
    tap(&mut g, Key::Board);
    tap(&mut g, Key::Digit(7));
    tap(&mut g, Key::Act);
    assert!(g.bench.as_ref().unwrap().play.is_some());
}

#[test]
fn screens_draw_without_overlapping_or_leaving_the_canvas() {
    use dust_engine::pixel::audit::{layout_problems, recording_canvas};
    let mut problems = vec![];
    let mut check = |name: &str, g: &Game| {
        let mut c = recording_canvas(320, 200);
        crate::ui::draw(&mut c, g);
        problems.extend(layout_problems(name, &c));
    };
    let mut g = game();
    check("title", &g);
    g.new_game();
    check("dialogue-intro", &g);
    for id in ["fetch", "reach", "handoff", "triangle", "oldwood", "scatter"] {
        let mut g = game();
        g.profile.started = true;
        g.enter_bench(id);
        check(&format!("bench-{id}"), &g);
        tap(&mut g, Key::Hint);
        check(&format!("hint-{id}"), &g);
        tap(&mut g, Key::Act);
        idle(&mut g, 12);
        check(&format!("run-{id}"), &g);
        tap(&mut g, Key::Arms);
        check(&format!("arms-{id}"), &g);
    }
    let mut g = game();
    g.profile.started = true;
    g.screen = Screen::Map { cursor: 3 };
    check("map", &g);
    g.screen = Screen::Settings { cursor: 0, from_pause: false };
    check("settings", &g);
    g.screen = Screen::Controls { from_pause: false };
    check("controls", &g);
    g.screen = Screen::Journal { cursor: 0 };
    check("journal", &g);
    g.screen = Screen::Credits { t: 3.0 };
    check("credits", &g);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
