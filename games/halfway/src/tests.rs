use super::*;

#[test]
fn story_parses_and_has_every_hook() {
    let s = sim::story_from_ron(STORY_SRC);
    assert!(s.scenes.len() > 40, "{}", s.scenes.len());
    assert_eq!(s.endings.len(), 5);
    for g in content::GuestId::ALL {
        let k = g.key();
        assert!(s.scenes.iter().any(|x| x.when == format!("arrive_{k}")), "arrive {k}");
        assert!(s.scenes.iter().any(|x| x.when == format!("talk_{k}")), "talk {k}");
    }
    for d in 1..=7 {
        assert!(s.scenes.iter().any(|x| x.when == format!("letter_{d}")), "letter {d}");
    }
}
