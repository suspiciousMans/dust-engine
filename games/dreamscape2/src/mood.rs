//! A look per mood. Each dream mood borrows one of the engine's render styles (see
//! `dust_engine::style`): Uncanny is PSX, Playful is toon, Vast is lightmapped, nightmares are
//! noir. Spirit and Trippy keep the game's own dream look. The game has its own renderer, so the
//! style's shading lives in the mesh shaders behind one `uStyle` / `uStyleK` pair and its colour
//! work in the composite grade: no extra passes, so it costs the web build nothing.
//!
//! The nearer you are to your subconscious the clearer the picture: each lore act weakens the
//! stylisation, and the last act is almost clean.

use crate::dream::Style;
use crate::look::Grade;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// The game's own look.
    Dream = 0,
    Psx = 1,
    Toon = 2,
    Noir = 3,
    Lightmapped = 4,
    Pixel = 5,
}

/// The settings choices: 0 follows the mood, 1 turns styles off, the rest force one.
pub const CHOICES: [&str; 7] = ["MOOD", "OFF", "PSX", "TOON", "NOIR", "LIGHTMAP", "PIXEL"];

pub fn choice_mode(choice: u8) -> Option<Mode> {
    match choice {
        2 => Some(Mode::Psx),
        3 => Some(Mode::Toon),
        4 => Some(Mode::Noir),
        5 => Some(Mode::Lightmapped),
        6 => Some(Mode::Pixel),
        _ => None,
    }
}

/// How strongly a mood style shows in each lore act (0..3).
pub const ACT_STRENGTH: [f32; 4] = [1.0, 0.7, 0.4, 0.15];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mood {
    pub mode: Mode,
    pub k: f32,
}

impl Default for Mood {
    fn default() -> Self {
        Mood { mode: Mode::Dream, k: 0.0 }
    }
}

impl Mood {
    /// The look of a dream of this style: `choice` is the player's setting, `act` the lore act.
    /// A forced style ignores the act (you asked for it).
    pub fn pick(style: Style, nightmare: bool, act: usize, choice: u8) -> Mood {
        if choice == 1 {
            return Mood::default();
        }
        if let Some(mode) = choice_mode(choice) {
            return Mood { mode, k: 1.0 };
        }
        let mode = if nightmare {
            Mode::Noir
        } else {
            match style {
                Style::Uncanny => Mode::Psx,
                Style::Playful => Mode::Toon,
                Style::Vast => Mode::Lightmapped,
                Style::Spirit | Style::Trippy => Mode::Dream,
            }
        };
        if mode == Mode::Dream {
            return Mood::default();
        }
        Mood { mode, k: ACT_STRENGTH[act.min(ACT_STRENGTH.len() - 1)] }
    }

    pub fn is_on(&self) -> bool {
        self.mode != Mode::Dream && self.k > 0.0
    }

    /// How much of the house print (ink tone, paper, ink lines: post.frag) shows under this look.
    /// The game's own look is all print; the retro looks keep their own character.
    pub fn print(&self) -> f32 {
        let own = match self.mode {
            Mode::Dream | Mode::Lightmapped => 1.0,
            Mode::Noir => 0.85,
            Mode::Toon => 0.75,
            Mode::Psx => 0.55,
            Mode::Pixel => 0.35,
        };
        let k = if self.is_on() { self.k.clamp(0.0, 1.0) } else { 0.0 };
        1.0 + (own - 1.0) * k
    }

    /// The `uStyle` value for the mesh shaders.
    pub fn shader_mode(&self) -> i32 {
        if self.is_on() { self.mode as i32 } else { 0 }
    }

    /// Where vertices snap: the screen's own grid, or a fatter one for the retro looks.
    pub fn snap(&self, internal: (f32, f32)) -> [f32; 2] {
        let lerp = |a: f32, b: f32| a + (b - a) * self.k;
        match self.mode {
            Mode::Psx if self.is_on() => [lerp(internal.0, 150.0), lerp(internal.1, 112.0)],
            Mode::Pixel if self.is_on() => [lerp(internal.0, 120.0), lerp(internal.1, 68.0)],
            _ => [internal.0, internal.1],
        }
    }

    /// How many shades per channel the composite keeps.
    pub fn color_levels(&self, base: f32) -> f32 {
        let lerp = |a: f32, b: f32| a + (b - a) * self.k;
        match self.mode {
            Mode::Psx if self.is_on() => lerp(base, 14.0),
            Mode::Pixel if self.is_on() => lerp(base, 8.0),
            _ => base,
        }
    }

    /// A render-scale ceiling the style asks for (pixel is chunky).
    pub fn max_res(&self) -> f32 {
        if self.mode == Mode::Pixel && self.is_on() { 0.3 } else { 1.0 }
    }

    /// The style's composite grade, faded by its strength.
    pub fn grade(&self) -> Grade {
        if !self.is_on() {
            return Grade::default();
        }
        let k = self.k;
        let lerp = |a: f32, b: f32| a + (b - a) * k;
        let n = Grade::default();
        match self.mode {
            Mode::Noir => Grade { saturation: lerp(1.0, 0.0), contrast: lerp(1.0, 1.4), tint: [1.0, lerp(1.0, 0.98), lerp(1.0, 0.94)], keep_red: k, vignette: lerp(0.0, 0.5), grain: lerp(0.0, 0.1), bloom: lerp(0.0, 0.15), ..n },
            Mode::Toon | Mode::Pixel => Grade { saturation: lerp(1.0, 1.25), contrast: lerp(1.0, 1.05), edge: k * 0.85, ..n },
            Mode::Lightmapped => Grade { saturation: lerp(1.0, 1.1), contrast: lerp(1.0, 1.08), tint: [lerp(1.0, 1.04), 1.0, lerp(1.0, 0.94)], bloom: lerp(0.0, 0.5), ..n },
            Mode::Psx => Grade { contrast: lerp(1.0, 1.06), saturation: lerp(1.0, 0.92), grain: lerp(0.0, 0.03), ..n },
            Mode::Dream => n,
        }
    }
}

/// Which lore act strengthens or clears the look; `DREAMSCAPE_ACT` overrides it for screenshots.
pub fn act_override() -> Option<usize> {
    std::env::var("DREAMSCAPE_ACT").ok().and_then(|v| v.parse().ok())
}

pub fn choice_override() -> Option<u8> {
    let v = std::env::var("DREAMSCAPE_STYLE").ok()?;
    CHOICES.iter().position(|c| c.eq_ignore_ascii_case(&v)).map(|i| i as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moods_map_to_the_suggested_styles() {
        assert_eq!(Mood::pick(Style::Uncanny, false, 0, 0).mode, Mode::Psx);
        assert_eq!(Mood::pick(Style::Playful, false, 0, 0).mode, Mode::Toon);
        assert_eq!(Mood::pick(Style::Vast, false, 0, 0).mode, Mode::Lightmapped);
        assert_eq!(Mood::pick(Style::Vast, true, 0, 0).mode, Mode::Noir);
        assert!(!Mood::pick(Style::Spirit, false, 0, 0).is_on());
        assert!(!Mood::pick(Style::Trippy, false, 0, 0).is_on());
    }

    #[test]
    fn the_look_clears_with_every_act() {
        let k: Vec<f32> = (0..4).map(|a| Mood::pick(Style::Uncanny, false, a, 0).k).collect();
        assert!(k.windows(2).all(|w| w[1] < w[0]), "{k:?}");
        assert!(k[3] < 0.25);
        // Past the last act stays at the clearest.
        assert_eq!(Mood::pick(Style::Uncanny, false, 9, 0).k, k[3]);
    }

    #[test]
    fn settings_can_force_or_remove_the_style() {
        assert!(!Mood::pick(Style::Uncanny, true, 0, 1).is_on());
        let m = Mood::pick(Style::Spirit, false, 3, 3);
        assert_eq!((m.mode, m.k), (Mode::Toon, 1.0));
        assert_eq!(choice_mode(0), None);
        assert_eq!(CHOICES.len(), 7);
    }

    #[test]
    fn an_idle_mood_changes_nothing() {
        let m = Mood::default();
        assert!(m.grade().is_neutral());
        assert_eq!(m.snap((640.0, 360.0)), [640.0, 360.0]);
        assert_eq!(m.shader_mode(), 0);
        let noir = Mood::pick(Style::Vast, true, 0, 0).grade();
        assert!(noir.saturation < 0.01 && noir.keep_red > 0.9);
        assert!(Mood::pick(Style::Vast, true, 3, 0).grade().saturation > 0.8, "the last act is nearly clear");
    }
}
