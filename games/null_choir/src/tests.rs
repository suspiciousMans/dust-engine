use crate::levels::*;
use crate::spec::run;

#[test]
fn every_reference_passes() {
    for i in 0..COUNT {
        let (tr, sc) = run(&spec(i), &reference(i));
        assert!(sc.pass, "level {} {} failed: {} (cycles {}) out[..40]={:?}", i + 1, DEFS[i].title, sc.note, sc.cycles, &tr.out[..40.min(tr.out.len())]);
        println!("{:2} {:16} cycles {:3} cost {:3} area {:3}", i + 1, DEFS[i].title, sc.cycles, sc.cost, sc.area);
    }
}

#[test]
fn a_hand_built_board_plays_first_breath() {
    let spec = spec(0);
    let board = crate::demo::first_breath();
    let c = board.compile(spec.inputs.len(), spec.bits);
    assert!(c.ok(), "faults: {:?}", c.faults);
    let (_, sc) = run(&spec, &c);
    assert!(sc.pass, "{}", sc.note);
    assert_eq!(sc.cost, 0);
    // The lead hugs the other inputs: touching them is a short, a gap is silence.
    let mut bad = board.clone();
    bad.set(1, 5, crate::circuit::Cell { kind: crate::circuit::Kind::Wire, rot: 0 });
    bad.set(2, 5, crate::circuit::Cell { kind: crate::circuit::Kind::Wire, rot: 0 });
    let cb = bad.compile(spec.inputs.len(), spec.bits);
    assert!(!cb.ok(), "two inputs on one lead is a short");
    let mut gap = board.clone();
    gap.set(10, 2, crate::circuit::EMPTY);
    let (_, sg) = run(&spec, &gap.compile(spec.inputs.len(), spec.bits));
    assert!(!sg.pass);
}

#[test]
fn physical_gates_compute() {
    use crate::circuit::*;
    // P0 -> NOT -> out rank 3 on a hand-made board, with the part pointed east.
    let spec = spec(2);
    let mut b = crate::spec::fresh_board(&spec);
    let yi = crate::spec::in_row(0, 4);
    let yo = crate::spec::out_row(3, 4);
    // lead from P0 east then to the output row, NOT in the middle of the run
    for x in 1..3 {
        b.set(x, yi, Cell { kind: Kind::Wire, rot: 0 });
    }
    for y in yi..yo {
        b.set(3, y, Cell { kind: Kind::Wire, rot: 0 });
    }
    b.set(3, yo, Cell { kind: Kind::Wire, rot: 0 });
    b.set(4, yo, Cell { kind: Kind::Not, rot: 0 });
    for x in 5..BW - 1 {
        b.set(x, yo, Cell { kind: Kind::Wire, rot: 0 });
    }
    let c = b.compile(spec.inputs.len(), spec.bits);
    assert!(c.ok(), "{:?}", c.faults);
    let mut m = Machine::new(&c);
    let mut out = Vec::new();
    // rank 3 (value 1) is NOT P0.
    m.tick(&c, &[false, false, false, false], &mut out);
    assert_eq!(out, vec![false, false, false, true]);
    m.tick(&c, &[true, false, false, false], &mut out);
    assert_eq!(out, vec![false, false, false, false]);
    assert_eq!(c.cost, 1);
    // A part facing the wrong way is silent: the sim does not guess.
    b.set(4, yo, Cell { kind: Kind::Not, rot: 2 });
    let c2 = b.compile(spec.inputs.len(), spec.bits);
    let mut m2 = Machine::new(&c2);
    m2.tick(&c2, &[false; 4], &mut out);
    assert_eq!(out[3], false);
}

#[test]
fn a_loop_without_a_slow_relay_chatters() {
    use crate::circuit::*;
    let mut nb = Nb::new(1, 1);
    // NOT feeding itself through a wire: build by hand.
    let mut c = Circuit { nets: 2, ..Default::default() };
    c.elems.push(Elem { kind: Kind::Not, cell: 0, out: Some(0), ins: vec![1], set: None, reset: None });
    c.elems.push(Elem { kind: Kind::Or, cell: 1, out: Some(1), ins: vec![0], set: None, reset: None });
    c.finish();
    assert!(!c.ok());
    assert!(matches!(c.faults[0], Fault::Feedback(_)));
    let _ = &mut nb;
    // The same loop through a slow relay is a legal oscillator.
    let mut d = Circuit { nets: 3, ..Default::default() };
    d.elems.push(Elem { kind: Kind::Not, cell: 0, out: Some(0), ins: vec![2], set: None, reset: None });
    d.elems.push(Elem { kind: Kind::Delay, cell: 1, out: Some(2), ins: vec![0], set: None, reset: None });
    d.finish();
    assert!(d.ok());
}

#[test]
fn latch_set_dominates_and_holds() {
    use crate::circuit::*;
    let mut nb = Nb::new(2, 1);
    let (s, r) = (nb.input(0), nb.input(1));
    let q = nb.latch(s, r);
    nb.out(0, q);
    let c = nb.build();
    let mut m = Machine::new(&c);
    let mut o = Vec::new();
    let seq = [([false, false], false), ([true, false], false), ([false, false], true), ([false, true], true), ([false, false], false), ([true, true], false), ([false, false], true)];
    for (inp, want) in seq {
        m.tick(&c, &inp, &mut o);
        assert_eq!(o[0], want, "inputs {inp:?}");
    }
}

#[test]
fn the_story_has_every_scene_and_each_ending_is_reachable() {
    use dust_engine::dialogue::Flags;
    let story = crate::story::Story::load().unwrap();
    let flags = Flags::default();
    for n in 1..=COUNT {
        for kind in ["b", "d", "note"] {
            let when = format!("{kind}{n}");
            assert!(story.dlg.scenes.iter().any(|s| s.when == when), "missing scene {when}");
        }
    }
    for n in 1..=13 {
        assert!(story.text_of(&format!("roster{n}")).is_some(), "missing roster{n}");
    }
    for w in ["start", "stop1", "stop2", "stop3", "stop4", "final", "sandbox"] {
        assert!(story.dlg.scenes.iter().any(|s| s.when == w), "missing {w}");
    }
    // Scene ids are unique (a seen scene must not hide another).
    let mut ids: Vec<&str> = story.dlg.scenes.iter().map(|s| s.id.as_str()).collect();
    ids.sort();
    let n = ids.len();
    ids.dedup();
    assert_eq!(n, ids.len());
    // Every line fits the dialogue box (64 columns, at most 6 lines).
    for s in &story.dlg.scenes {
        for (_, t) in &s.lines {
            assert!(crate::ui::wrap(t, 54).len() <= 6, "too long: {t}");
        }
    }
    let end = |set: &[(&str, i32)]| {
        let mut f = flags.clone();
        for (k, v) in set {
            f.set(k, *v);
        }
        story.dlg.pick_ending(&f).map(|i| story.dlg.endings[i].id.clone())
    };
    assert_eq!(end(&[("end_restore", 1)]).as_deref(), Some("restore"));
    assert_eq!(end(&[("end_release", 1)]).as_deref(), Some("release"));
    assert_eq!(end(&[("end_silence", 1)]).as_deref(), Some("silence"));
    assert_eq!(end(&[("end_sing", 1), ("voss", 3), ("wren", 2)]).as_deref(), Some("sing"));
    assert_eq!(end(&[("end_sing", 1), ("voss", 1)]).as_deref(), Some("sing_hollow"));
}

#[test]
fn the_best_story_path_can_earn_the_true_ending() {
    // Flags raised by choices, taking every kind choice: voss and wren reach the bar.
    use dust_engine::dialogue::Flags;
    let story = crate::story::Story::load().unwrap();
    let mut f = Flags::default();
    let pick = |f: &mut Flags, when: &str, choice: usize| {
        let sc = story.dlg.scenes.iter().find(|s| s.when == when).unwrap();
        for (k, v) in &sc.choices[choice].set {
            f.add(k, *v);
        }
    };
    pick(&mut f, "start", 1);
    pick(&mut f, "stop1", 0);
    pick(&mut f, "stop2", 0);
    pick(&mut f, "stop3", 0);
    pick(&mut f, "stop4", 1);
    assert!(f.get("voss") >= 3 && f.get("wren") >= 2, "voss {} wren {}", f.get("voss"), f.get("wren"));
}

#[test]
fn every_level_part_list_can_build_its_reference() {
    // The reference uses only parts the level puts on the bench.
    use crate::circuit::Kind;
    for i in 0..COUNT {
        let c = reference(i);
        for e in &c.elems {
            let k = e.kind;
            assert!(DEFS[i].parts.contains(&k) || k == Kind::Wire, "level {} ({}) uses {:?} but the bench has {:?}", i + 1, DEFS[i].title, k, DEFS[i].parts);
        }
    }
}

#[test]
fn par_is_stable_and_every_level_has_room_to_beat_it() {
    for i in 0..COUNT {
        let p = par(i);
        assert_eq!(p, par(i));
        let crowd = crate::hist::crowd(i, 1, p.1);
        assert!(crowd.iter().any(|v| *v > p.1) || p.1 == 0);
    }
}

#[test]
fn references_fit_the_physical_gates() {
    for i in 0..COUNT {
        for e in &reference(i).elems {
            assert!(e.ins.len() <= 3, "level {} has a gate with {} inputs", i + 1, e.ins.len());
        }
    }
}

#[test]
fn dialogue_choices_fit_the_box() {
    let story = crate::story::Story::load().unwrap();
    for s in &story.dlg.scenes {
        for ch in &s.choices {
            assert!(ch.text.chars().count() <= 54, "choice too long: {}", ch.text);
        }
    }
}

mod campaign {
    use crate::bench::{Bench, Run};
    use crate::circuit::Machine;
    use crate::game::*;
    use crate::levels::*;
    use crate::spec::run;
    use std::sync::Arc;

    fn confirm() -> Frame {
        Frame { menu: Menu { confirm: true, ..Default::default() }, ..Default::default() }
    }

    /// Presses confirm until the screen is `want` (or gives up).
    fn advance_to(g: &mut Game, want: Screen) {
        for _ in 0..4000 {
            if g.screen == want {
                return;
            }
            g.update(0.2, &confirm());
            g.update(0.2, &Frame::default());
        }
        panic!("stuck on {:?}, wanted {:?}", g.screen, want);
    }

    /// Makes the bench look like the player's reference solution just ran.
    fn fake_solution(g: &mut Game, l: usize) {
        let b = g.bench.as_mut().unwrap();
        let spec = spec(l);
        let c = reference(l);
        let (trace, score) = run(&spec, &c);
        assert!(score.pass);
        b.run = Some(Run { trace, score, playhead: 0.0, tick: 0, machine: Machine::new(&c), playing: false, total: spec.total_ticks() });
    }

    #[test]
    fn a_whole_campaign_reaches_an_ending_and_the_credits() {
        let mut g = Game::new(Arc::new(crate::story::Story::load().unwrap()), false);
        g.save.started = true;
        g.new_game(1);
        assert_eq!(g.screen, Screen::Dialogue);
        advance_to(&mut g, Screen::Hub);
        for l in 0..COUNT {
            assert_eq!(g.save.unlocked(), l + 1, "level {} should be the newest open one", l + 1);
            g.open_level(l);
            advance_to(&mut g, Screen::Bench);
            fake_solution(&mut g, l);
            g.complete(l);
            assert_eq!(g.screen, Screen::Result);
            assert!(g.save.solved[l].is_some());
            g.update(0.1, &confirm());
            // After the result: the story for that commission, then the hub, or the ending.
            let want = if l == COUNT - 1 { Screen::Ending } else { Screen::Hub };
            advance_to(&mut g, want);
            if l + 1 == 5 || l + 1 == 10 || l + 1 == 15 || l + 1 == 20 {
                assert!(g.save.seen.iter().any(|s| s == &format!("stop{}", l / 5 + 1)), "stop scene after level {}", l + 1);
            }
        }
        assert_eq!(g.save.voices(), 13);
        assert!(g.save.ending.is_some());
        assert!(!g.save.voice.is_empty(), "the finale records the player's voice");
        advance_to(&mut g, Screen::Credits);
        advance_to(&mut g, Screen::Title);
    }

    #[test]
    fn a_failed_run_does_not_unlock_anything() {
        let mut g = Game::new(Arc::new(crate::story::Story::load().unwrap()), false);
        g.save.started = true;
        g.new_game(1);
        advance_to(&mut g, Screen::Hub);
        g.open_level(0);
        advance_to(&mut g, Screen::Bench);
        let mut f = Frame::default();
        f.bin.run = true;
        g.update(0.1, &f);
        // An empty board plays silence, which is wrong for First Breath.
        for _ in 0..400 {
            g.update(0.1, &Frame::default());
        }
        assert_eq!(g.screen, Screen::Bench);
        assert!(g.save.solved[0].is_none());
        assert_eq!(g.save.unlocked(), 1);
        // Locked levels refuse to open.
        g.screen = Screen::Hub;
        g.open_level(5);
        assert_eq!(g.screen, Screen::Hub);
    }

    #[test]
    fn a_physical_solution_through_the_ui_settles_first_breath() {
        let mut g = Game::new(Arc::new(crate::story::Story::load().unwrap()), false);
        g.save.started = true;
        g.new_game(1);
        advance_to(&mut g, Screen::Hub);
        g.open_level(0);
        advance_to(&mut g, Screen::Bench);
        let board = crate::demo::first_breath();
        {
            let b: &mut Bench = g.bench.as_mut().unwrap();
            b.board = board;
            b.recompile();
        }
        let mut f = Frame::default();
        f.bin.run = true;
        g.update(0.1, &f);
        let mut guard = 0;
        while g.screen == Screen::Bench && guard < 2000 {
            g.update(0.1, &Frame::default());
            guard += 1;
        }
        assert_eq!(g.screen, Screen::Result, "the run should finish and settle");
        let best = g.save.solved[0].unwrap();
        assert_eq!(best.cost, 0);
        assert_eq!(best.area, 37);
    }
}

#[test]
fn a_bridge_crosses_two_nets_without_joining_them() {
    use crate::circuit::*;
    let mut b = Board::default();
    let w = Cell { kind: Kind::Wire, rot: 0 };
    for x in 2..9 {
        b.set(x, 9, w);
    }
    for y in 3..16 {
        b.set(5, y, w);
    }
    // Plain crossing is one net.
    let joined = b.compile(0, 0);
    assert_eq!(joined.cell_nets[idx(4, 9)][0], joined.cell_nets[idx(5, 8)][1]);
    // A bridge splits it into two.
    b.set(5, 9, Cell { kind: Kind::Bridge, rot: 0 });
    let c = b.compile(0, 0);
    let (west, east) = (c.cell_nets[idx(4, 9)][0], c.cell_nets[idx(6, 9)][0]);
    let (north, south) = (c.cell_nets[idx(5, 8)][1], c.cell_nets[idx(5, 10)][3]);
    assert_eq!(west, east);
    assert_eq!(north, south);
    assert_ne!(west, north);
    assert_eq!(c.cost, 1);
}

#[test]
fn mouse_and_keyboard_edit_the_board() {
    use crate::game::*;
    use std::sync::Arc;
    let mut g = Game::new(Arc::new(crate::story::Story::load().unwrap()), false);
    g.save.started = true;
    g.bench = Some(crate::bench::Bench::new(Some(1), None));
    g.screen = Screen::Bench;
    // Click on cell (10, 8).
    let mut f = Frame::default();
    f.bin.mouse = Some((crate::ui::BX + 10 * 8 + 3, crate::ui::BY + 8 * 8 + 3));
    f.bin.mouse_moved = true;
    f.bin.click = true;
    f.bin.click_held = true;
    g.update(0.016, &f);
    let b = g.bench.as_ref().unwrap();
    assert_eq!((b.cx, b.cy), (10, 8));
    assert_eq!(b.board.get(10, 8).kind, crate::circuit::Kind::Wire);
    // Right button erases it.
    let mut f = Frame::default();
    f.bin.mouse = Some((crate::ui::BX + 10 * 8 + 3, crate::ui::BY + 8 * 8 + 3));
    f.bin.mclick = true;
    g.update(0.016, &f);
    assert_eq!(g.bench.as_ref().unwrap().board.get(10, 8).kind, crate::circuit::Kind::Empty);
    // Keyboard: step the cursor, pick the bridge (key 2), place with space.
    let mut f = Frame::default();
    f.bin.step = (1, 0);
    g.update(0.016, &f);
    let mut f = Frame::default();
    f.bin.digit = Some(1);
    f.bin.place = true;
    g.update(0.016, &f);
    let b = g.bench.as_ref().unwrap();
    assert_eq!((b.cx, b.cy), (11, 8));
    assert_eq!(b.board.get(11, 8).kind, crate::circuit::Kind::Bridge);
    // Palette clicks pick parts; the board takes no click there.
    assert_eq!(crate::ui::palette_hit(crate::ui::BX + 1, 155, 2), Some(0));
    assert_eq!(crate::ui::palette_hit(crate::ui::BX + 23, 155, 2), Some(1));
    assert_eq!(crate::ui::palette_hit(crate::ui::BX + 50, 155, 2), None);
}
