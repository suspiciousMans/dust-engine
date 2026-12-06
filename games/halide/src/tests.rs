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
