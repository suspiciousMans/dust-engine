//! The story's words, decided by Oxidized scripts (`story/*.ox`).
//!
//! The scripts are compiled ahead of time into `story_gen.rs` (see the README), so players need no
//! compiler and the web build runs them the same way. The game asks a question with `ask`: the
//! script gets the question as its `on_trigger_enter` argument, the numbers it may want as flags,
//! and answers with `ui_text(slot, text)`. No answer means the caller keeps its built-in words.

use dust_engine::behavior::Behavior;
use dust_engine::script::ox::{HeadlessApi, OxBehavior, OxCommand, OxScripts};
use std::cell::RefCell;
use std::collections::HashMap;

#[rustfmt::skip]
#[path = "story_gen.rs"]
mod generated;

/// What a script said, by slot.
pub type Answer = HashMap<String, String>;

struct Host {
    scripts: OxScripts,
    behavior: OxBehavior,
}

impl Host {
    fn load() -> Result<Host, String> {
        let scripts = OxScripts::from_static(generated::SCRIPTS)?;
        let behavior = scripts.runtime().behavior("story");
        Ok(Host { scripts, behavior })
    }

    fn ask(&mut self, query: &str, flags: &[(&str, i64)]) -> Option<Answer> {
        let svc = self.scripts.services();
        svc.drain_commands();
        for (k, v) in flags {
            svc.set_flag(k, *v);
        }
        let mut api = HeadlessApi::default();
        self.behavior.on_trigger_enter(&mut api, query);
        for e in self.behavior.take_errors() {
            log::warn!("story script: {e}");
        }
        let mut out = Answer::new();
        for c in svc.drain_commands() {
            if let OxCommand::UiText { name, text } = c {
                out.insert(name, text);
            }
        }
        if out.is_empty() { None } else { Some(out) }
    }
}

thread_local! {
    static HOST: RefCell<Option<Host>> = RefCell::new(match Host::load() {
        Ok(h) => Some(h),
        Err(e) => {
            log::warn!("story scripts did not load: {e}");
            None
        }
    });
}

/// Ask the story script a question. `None` when it has no answer (or no scripts at all).
pub fn ask(query: &str, flags: &[(&str, i64)]) -> Option<Answer> {
    HOST.with(|h| h.borrow_mut().as_mut().and_then(|h| h.ask(query, flags)))
}

/// The act's chapter card: its name and the line under it.
pub fn chapter(act: usize) -> Option<(String, String)> {
    let a = ask("chapter", &[("a", act as i64)])?;
    Some((a.get("name")?.clone(), a.get("line")?.clone()))
}

/// What the eye says on a note's page: `act` is the act the note belongs to, if it is yours.
pub fn eye(act: Option<usize>) -> Option<String> {
    ask("eye", &[("a", act.map_or(-1, |a| a as i64))])?.remove("line")
}

/// Replacement lines for a scene of the shadow's talk; `lines[i]` is `Some` where the script spoke.
pub fn shadow(scene: &str, listened: i32, fought: i32, notes: i32, others: i32) -> Vec<Option<String>> {
    let flags = [("listened", listened as i64), ("fought", fought as i64), ("notes", notes as i64), ("others", others as i64)];
    match ask(&format!("shadow:{scene}"), &flags) {
        Some(mut a) => (1..=4).map(|i| a.remove(&format!("l{i}"))).collect(),
        None => vec![],
    }
}

/// A dream's own turn announcement, or a generic one by kind.
pub fn turn(query: &str, depth: u32) -> Option<(String, String)> {
    let a = ask(query, &[("d", depth as i64)])?;
    Some((a.get("title")?.clone(), a.get("line")?.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scripts_load_without_a_compiler() {
        HOST.with(|h| assert!(h.borrow().is_some(), "story scripts failed to load"));
    }

    #[test]
    fn chapter_cards_come_from_the_script() {
        let (name, line) = chapter(2).unwrap();
        assert_eq!(name, "THE DEEP");
        assert_eq!(line, crate::lore::ACT_LINES[2]);
        assert_eq!(chapter(0).unwrap().0, crate::lore::ACTS[0].1);
    }

    #[test]
    fn the_eye_answers_per_act() {
        assert_eq!(eye(Some(1)).unwrap(), "you went further than you meant to. good.");
        assert_eq!(eye(Some(2)).unwrap(), crate::story::eye_line(Some(2)));
        assert_eq!(eye(None).unwrap(), crate::story::eye_line(None));
    }

    #[test]
    fn the_shadow_changes_its_words_to_what_you_did() {
        let listened = shadow("meet", 5, 0, 3, 0);
        let fought = shadow("meet", 0, 5, 3, 0);
        assert_eq!(listened[0].as_deref(), Some("you walked a long way to sit here."));
        assert_ne!(listened[1], fought[1]);
        assert!(shadow("nonsense", 0, 0, 0, 0).is_empty());
    }

    #[test]
    fn a_turn_can_deepen_with_depth() {
        let shallow = turn("turn:Garden", 1).unwrap();
        let deep = turn("turn:Garden", 8).unwrap();
        assert_eq!(shallow.0, "THE GARDEN OPENS");
        assert_ne!(shallow.1, deep.1);
        // A theme the script does not mention has no answer: the built-in words stand.
        assert!(turn("turn:Dollhouse", 1).is_none());
        assert!(turn("turnkind:Starfall", 1).is_none());
    }
}
