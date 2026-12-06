//! Whole-game checks that need no window.

use crate::sim::plan::{Kind, Plan};
use crate::sim::{Input, Phase, Sim, NIGHTS};
use crate::story::Story;

fn run_night(s: &mut Sim) {
    s.begin_play();
    for _ in 0..(450 * 12) {
        let mut inp = Input::default();
        if s.dialogue.is_some() {
            inp.confirm = true;
        }
        s.step(&inp, 1.0 / 12.0);
        s.take_events();
        if s.phase == Phase::Report {
            break;
        }
    }
}

#[test]
fn story_parses_and_has_every_scene_the_plan_names() {
    let st = Story::builtin();
    for n in 0..NIGHTS {
        for e in Plan::for_night(n).events {
            let (prefix, id) = match e.kind {
                Kind::Scene(i) => ("event", i),
                Kind::Radio(i) => ("radio", i),
                Kind::Phone(i) => ("phone", i),
                _ => continue,
            };
            let when = format!("{prefix}:{id}");
            assert!(st.dlg.scenes.iter().any(|s| s.when == when), "missing scene {when}");
        }
    }
}

#[test]
fn every_regular_has_four_secrets_and_a_ledger_line() {
    let st = Story::builtin();
    for r in crate::cast::REGULARS.iter() {
        let when = format!("sit:{}", r.id);
        let scenes: Vec<_> = st.dlg.scenes.iter().filter(|s| s.when == when).collect();
        assert_eq!(scenes.len(), 4, "{}", r.id);
        for sc in scenes {
            assert!(st.ledger_for(&sc.id).is_some(), "no ledger for {}", sc.id);
        }
    }
}

#[test]
fn text_is_ascii_and_short_enough() {
    let st = Story::builtin();
    for sc in &st.dlg.scenes {
        for (_, t) in sc.lines.iter().chain(sc.choices.iter().flat_map(|c| c.reply.iter())) {
            assert!(t.is_ascii() && t.len() < 230, "{}: {}", sc.id, t);
        }
        for c in &sc.choices {
            assert!(c.text.is_ascii() && c.text.len() < 80, "{}", sc.id);
        }
    }
}

#[test]
fn all_seven_nights_play_through_untouched() {
    let mut s = Sim::new(Story::builtin());
    s.flags.set("guide_done", 1);
    for n in 0..NIGHTS {
        s.begin_night(n);
        run_night(&mut s);
        assert_eq!(s.phase, Phase::Report, "night {n} did not end");
        assert!(s.water >= 0.0 && s.water <= 100.0);
    }
    assert!(s.ending.is_some());
}

fn ending_with(flags: &[(&str, i32)]) -> String {
    let st = Story::builtin();
    let mut f = dust_engine::dialogue::Flags::default();
    for (k, v) in flags {
        f.set(k, *v);
    }
    let i = st.dlg.pick_ending(&f).expect("an ending");
    st.dlg.endings[i].id.clone()
}

#[test]
fn every_ending_is_reachable() {
    assert_eq!(ending_with(&[("end_vigil", 1)]), "vigil");
    assert_eq!(ending_with(&[("end_sell", 1)]), "sell");
    assert_eq!(ending_with(&[("end_drain", 1), ("cal_ready", 2)]), "drain");
    assert_eq!(ending_with(&[("end_broadcast", 1), ("brandt_papers", 1), ("margo_report", 1)]), "broadcast");
    assert_eq!(ending_with(&[("water_now", 96)]), "sinking");
    assert_eq!(ending_with(&[]), "last");
    // Broadcast without proof falls through to the quiet morning.
    assert_eq!(ending_with(&[("end_broadcast", 1)]), "last");
}

#[test]
fn saves_round_trip() {
    let mut s = Sim::new(Story::builtin());
    s.money = 77;
    s.flags.set("bond_gus", 2);
    let d = s.snapshot();
    let text = ron::to_string(&d).unwrap();
    let back: crate::sim::flow::SaveData = ron::from_str(&text).unwrap();
    let mut t = Sim::new(Story::builtin());
    t.restore(&back);
    assert_eq!(t.money, 77);
    assert_eq!(t.flags.get("bond_gus"), 2);
}

#[test]
fn sit_scenes_are_found_in_order() {
    let st = Story::builtin();
    let mut f = dust_engine::dialogue::Flags::default();
    f.set("night", 7);
    let mut seen = Vec::new();
    for want in ["gus1", "gus2", "gus3", "gus4"] {
        let i = st.dlg.find_scene("sit:gus", &f, &seen, |_| true).unwrap();
        assert_eq!(st.dlg.scenes[i].id, want);
        seen.push(want.to_string());
    }
}
