//! Soft hints: the eye notices when you have been somewhere a while without finding what it holds,
//! and says one quiet, slightly cryptic line, so nobody needs a wiki (the top complaint about the
//! games this one borrows from). One hint a dream at most, never in the first minute.

/// What the eye can see about the dream and the save, for choosing a hint.
pub struct Ctx<'a> {
    pub clock: f32,
    pub depth: u32,
    pub secret_waiting: bool,
    pub links: u32,
    /// Names of the dreams the exits lead to that hide an effect you lack.
    pub effect_beyond: Option<&'a str>,
    pub effect_here: bool,
    pub have_effects: bool,
    pub wearing: bool,
}

/// The hint to give now, if any (most specific first).
pub fn pick(c: &Ctx) -> Option<String> {
    if c.clock < 55.0 {
        return None;
    }
    if c.effect_here && c.clock > 75.0 {
        return Some("Something small is tucked away in the farthest corner of this dream. Go and look.".into());
    }
    if c.secret_waiting {
        return Some("One of the walls here is only pretending. Dead ends are worth a second look.".into());
    }
    if c.links == 0 && c.depth >= 2 && c.clock > 70.0 {
        return Some("Lean against a wall a while. Dreams are thinner than they look.".into());
    }
    if let Some(name) = c.effect_beyond {
        return Some(format!("Something small waits in {name}. One of these doors leads there."));
    }
    if c.have_effects && !c.wearing && c.clock > 90.0 {
        return Some("You can wear what you have found. Press G.".into());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Ctx<'static> {
        Ctx { clock: 100.0, depth: 3, secret_waiting: false, links: 1, effect_beyond: None, effect_here: false, have_effects: false, wearing: false }
    }

    #[test]
    fn quiet_at_first_and_when_there_is_nothing_to_say() {
        assert!(pick(&Ctx { clock: 30.0, secret_waiting: true, ..ctx() }).is_none());
        assert!(pick(&ctx()).is_none());
    }

    #[test]
    fn the_most_specific_hint_wins() {
        let h = pick(&Ctx { secret_waiting: true, effect_here: true, ..ctx() }).unwrap();
        assert!(h.contains("corner"));
        assert!(pick(&Ctx { secret_waiting: true, ..ctx() }).unwrap().contains("pretending"));
        assert!(pick(&Ctx { links: 0, ..ctx() }).unwrap().contains("Lean"));
        assert!(pick(&Ctx { effect_beyond: Some("the paper town"), ..ctx() }).unwrap().contains("paper town"));
        assert!(pick(&Ctx { have_effects: true, ..ctx() }).unwrap().contains("G"));
    }
}
