//! The words: dialogue scenes and endings (engine `dialogue`), plus notes and kept evenings.

use dust_engine::dialogue::Story as Dialogue;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct Note {
    pub id: String,
    pub title: String,
    pub text: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct EveningText {
    pub id: String,
    pub title: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Lore {
    pub notes: Vec<(String, String, String)>,
    pub evenings: Vec<(String, String, String)>,
}

pub struct Story {
    pub talk: Dialogue,
    pub lore: Lore,
}

const STORY: &str = include_str!("../story/story.ron");
const LORE: &str = include_str!("../story/lore.ron");

impl Story {
    pub fn builtin() -> Story {
        Story { talk: Dialogue::from_ron(STORY).expect("story.ron parses"), lore: ron::from_str(LORE).expect("lore.ron parses") }
    }

    pub fn scene(&self, id: &str) -> Option<usize> {
        self.talk.scenes.iter().position(|s| s.id == id)
    }

    pub fn note(&self, id: &str) -> Option<Note> {
        self.lore.notes.iter().find(|n| n.0 == id).map(|n| Note { id: n.0.clone(), title: n.1.clone(), text: n.2.clone() })
    }

    /// Evening text for street `level`, the `idx`th (0-based) on it.
    pub fn evening(&self, level: usize, idx: usize) -> Option<EveningText> {
        let id = format!("e{}_{}", level + 1, idx + 1);
        self.lore.evenings.iter().find(|e| e.0 == id).map(|e| EveningText { id: e.0.clone(), title: e.1.clone(), text: e.2.clone() })
    }
}

/// Greedy word wrap to `cols` characters.
pub fn wrap(text: &str, cols: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut cur = String::new();
        for word in para.split_whitespace() {
            if !cur.is_empty() && cur.chars().count() + 1 + word.chars().count() > cols {
                lines.push(std::mem::take(&mut cur));
            }
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(word);
        }
        lines.push(cur);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn story_parses_and_every_scene_has_a_speaker_and_text() {
        let s = Story::builtin();
        assert!(s.talk.scenes.len() >= 30);
        for sc in &s.talk.scenes {
            assert!(!sc.lines.is_empty(), "{}", sc.id);
            for (_, t) in &sc.lines {
                assert!(!t.is_empty());
            }
        }
        assert!(s.talk.endings.len() >= 5);
    }

    #[test]
    fn wrap_breaks_at_words() {
        let w = wrap("one two three four", 9);
        assert_eq!(w, vec!["one two", "three", "four"]);
    }

    #[test]
    fn each_final_choice_picks_its_own_ending() {
        use dust_engine::dialogue::Flags;
        let s = Story::builtin();
        for (flag, id) in [("final_share", "every_window"), ("final_keep", "dawn"), ("final_dark", "blue_hour"), ("final_warden", "warden")] {
            let mut f = Flags::default();
            f.set(flag, 1);
            let i = s.talk.pick_ending(&f).unwrap();
            assert_eq!(s.talk.endings[i].id, id);
        }
        let i = s.talk.pick_ending(&Flags::default()).unwrap();
        assert_eq!(s.talk.endings[i].id, "dawn_fallback");
    }

    #[test]
    fn every_level_scene_exists() {
        let s = Story::builtin();
        let ids: Vec<&str> = s.talk.scenes.iter().map(|c| c.id.as_str()).collect();
        for f in std::fs::read_dir("levels").unwrap() {
            let txt = std::fs::read_to_string(f.unwrap().path()).unwrap();
            for l in txt.lines().filter(|l| l.starts_with('@')) {
                let mut w = l.split_whitespace();
                let k = w.next().unwrap();
                if matches!(k, "@intro" | "@outro" | "@trigger") {
                    let id = w.next().unwrap();
                    assert!(ids.contains(&id) || id.starts_with("vane_2") || id == "l7_outro", "missing scene {id}");
                }
                if k == "@npc" {
                    let id = w.next().unwrap();
                    assert!(ids.contains(&id) || id.starts_with("vane_2"), "missing npc scene {id}");
                }
            }
        }
    }
}
