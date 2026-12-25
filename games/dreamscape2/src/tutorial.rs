//! The first game's tutorial, brought back: the eye walks a new dreamer through
//! the basics one step at a time, with new steps for looking around,
//! striking and the cards. Each step only ends on its own action. Pure.

use crate::sim::Ev;
use dust_engine::glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Move,
    Look,
    Jump,
    Strike,
    Shard,
    Portal,
    Card,
    Done,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tutorial {
    pub step: Step,
    walked: f32,
    turned: f32,
    last_view: Option<Vec2>,
}

impl Default for Tutorial {
    fn default() -> Self {
        Tutorial { step: Step::Move, walked: 0.0, turned: 0.0, last_view: None }
    }
}

impl Tutorial {
    /// Metres walked this frame.
    pub fn moved(&mut self, m: f32) {
        if self.step == Step::Move {
            self.walked += m;
            if self.walked >= 3.0 {
                self.step = Step::Look;
            }
        }
    }

    /// Where the camera faces this frame; turning it far enough ends the look step.
    pub fn looked(&mut self, view: Vec2) {
        if view.length() < 0.01 {
            return;
        }
        let v = view.normalize();
        if let (Step::Look, Some(prev)) = (self.step, self.last_view) {
            self.turned += prev.angle_between(v).abs();
            if self.turned >= 0.8 {
                self.step = Step::Jump;
            }
        }
        self.last_view = Some(v);
    }

    pub fn on(&mut self, e: &Ev) {
        let next = match (self.step, e) {
            (Step::Jump, Ev::Jump) => Some(Step::Strike),
            (Step::Strike, Ev::Swing | Ev::Listen) => Some(Step::Shard),
            (Step::Shard, Ev::Shard) => Some(Step::Portal),
            (Step::Portal, Ev::Reached) => Some(Step::Card),
            (Step::Card, Ev::Ability(_)) => Some(Step::Done),
            _ => None,
        };
        if let Some(s) = next {
            self.step = s;
        }
    }

    pub fn done(&self) -> bool {
        self.step == Step::Done
    }
}

/// What the eye says for each step. `has_card`: an ability is in hand to use.
pub fn prompt(s: Step, has_card: bool) -> &'static str {
    match s {
        Step::Move => "You're dreaming. Walk with me. [WASD / left stick]",
        Step::Look => "Look around. Move the mouse. [arrows / right stick]",
        Step::Jump => "Good. Now jump. [SPACE / A]",
        Step::Strike => "Fears can hurt you. Face one and HOLD [L] to listen. [F] strikes.",
        Step::Shard => "Somewhere here is a shape of lucidity. Find it and take it.",
        Step::Portal => "The portal is open. It goes deeper. Step into it.",
        Step::Card if has_card => "That card is an ability now. Use it. [SHIFT / E]",
        Step::Card => "Between dreams you pick cards. Each one becomes an ability. [SHIFT / E]",
        Step::Done => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_advance_only_on_their_own_action() {
        let mut t = Tutorial::default();
        t.on(&Ev::Jump);
        assert_eq!(t.step, Step::Move, "jumping doesn't finish 'move'");
        t.moved(3.0);
        assert_eq!(t.step, Step::Look);
        t.looked(Vec2::new(0.0, -1.0));
        t.looked(Vec2::new(0.0, -1.0));
        assert_eq!(t.step, Step::Look, "standing still isn't looking around");
        t.looked(Vec2::new(1.0, 0.0));
        assert_eq!(t.step, Step::Jump);
        t.on(&Ev::Swing);
        assert_eq!(t.step, Step::Jump, "a swing doesn't finish 'jump'");
        for e in [Ev::Jump, Ev::Swing, Ev::Shard, Ev::Reached, Ev::Ability(crate::run::Ability::Dash)] {
            t.on(&e);
        }
        assert!(t.done());
        assert!(Step::Done == t.step && prompt(t.step, true).is_empty());
    }
}
