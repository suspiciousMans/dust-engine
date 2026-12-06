//! The story lives in `story/story.ron`: scenes with speakers, choices and flags, and the endings.

use dust_engine::dialogue::Story;

pub const SRC: &str = include_str!("../story/story.ron");

pub fn load() -> Story {
    Story::from_ron(SRC).expect("story/story.ron must parse")
}
