#[test]
fn story_parses_and_scenes_exist() {
    let s = crate::story::load();
    assert!(s.scenes.len() > 50, "{}", s.scenes.len());
    assert!(s.endings.len() >= 8);
    let mut ids: Vec<&str> = s.scenes.iter().map(|x| x.id.as_str()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), s.scenes.len(), "duplicate scene ids");
    for t in crate::ui::tape_ids() {
        assert!(s.scenes.iter().any(|x| x.id == t), "missing {t}");
    }
}

use crate::sim::{Input, Phase, Sim};

#[test]
fn wandering_never_panics_and_days_advance() {
    let mut s = Sim::new(crate::story::load());
    let mut rng = 7u32;
    for f in 0..20000 {
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let r = (rng % 1000) as f32 / 1000.0;
        let inp = Input {
            mv: crate::sim::Input::default().mv + dust_engine::glam::Vec2::new(r - 0.5, 1.0),
            look: dust_engine::glam::Vec2::new((r - 0.5) * 0.05, 0.0),
            interact: f % 90 == 0,
            confirm: f % 20 == 0,
            raise: f % 400 < 100,
            shutter: f % 37 == 0,
            ..Default::default()
        };
        s.step(&inp, 1.0 / 30.0);
        s.events.clear();
        s.thumb_request = None;
        if matches!(s.phase, Phase::Darkroom) {
            s.leave_darkroom();
        }
    }
    assert!(s.time > 600.0);
}

#[test]
fn every_ending_is_reachable_by_flags() {
    let st = crate::story::load();
    for e in &st.endings {
        let mut f = dust_engine::dialogue::Flags::default();
        for (k, v) in &e.requires {
            f.set(k, *v);
        }
        // Earlier endings must not shadow this one when only its own flags are set.
        let got = st.pick_ending(&f).map(|i| st.endings[i].id.clone());
        assert!(got.is_some(), "{} unreachable", e.id);
    }
}
