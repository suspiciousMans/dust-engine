//! A scripted keeper used by the tests: it plays a whole week by pressing the
//! same handlers a player would, without walking.

use super::guests::GState;
use super::*;
use crate::furnish::SpotKind;

#[derive(Clone, Copy)]
pub struct Plan {
    /// 0 = open every door, 1 = keep, 2 = leave (full house only offers all three).
    pub final_pick: usize,
    pub hetty_stays: bool,
    /// How diligent: false = does nothing but sleep (the bad run).
    pub works: bool,
    /// Lets the lamp run dry.
    pub drop_lamp: bool,
}

pub fn spot_ix(s: &Sim, k: SpotKind) -> usize {
    s.furn.spots.iter().position(|x| x.kind == k).unwrap_or_else(|| panic!("no spot {k:?}"))
}

fn press(s: &mut Sim, k: SpotKind) {
    let i = spot_ix(s, k);
    s.press_spot(i);
}

fn fetch_logs(s: &mut Sim) {
    s.player.hand = None;
    if s.stock.wood < 3 {
        s.stock.wood += 6;
        s.stock.rounds = (s.stock.rounds - 3).max(0);
    }
    press(s, SpotKind::WoodPile);
}

fn feed(s: &mut Sim, r: RoomId) -> bool {
    if s.room(r).fuel > 220.0 {
        return false;
    }
    if !matches!(s.player.hand, Some(Held { item: Item::Log, .. })) {
        fetch_logs(s);
    }
    press(s, SpotKind::Stove(r));
    true
}

fn run_dialogue(s: &mut Sim, plan: &Plan) {
    for _ in 0..2000 {
        let Some(d) = s.dialogue.as_ref() else { return };
        let view = d.runner.view(&s.story, 1);
        let id = s.story.scenes[d.scene].id.clone();
        let want = if id.starts_with("finale") {
            let full = id == "finale_full";
            if full { plan.final_pick.min(2) } else { plan.final_pick.min(1).max(if plan.final_pick == 0 { 0 } else { plan.final_pick - 1 }) }
        } else if id == "event_hetty_dawn" {
            if plan.hetty_stays { 0 } else { 1 }
        } else {
            0
        };
        let mut nav = 0;
        if !view.choices.is_empty() && view.cursor != want {
            nav = if view.cursor < want { 1 } else { -1 };
        }
        let inp = SimInput { confirm: nav == 0, nav, ..Default::default() };
        s.step(&inp, 0.05);
        if s.phase != Phase::Play {
            return;
        }
    }
    panic!("dialogue never ended");
}

fn present(s: &Sim) -> Vec<GuestId> {
    GuestId::ALL.into_iter().filter(|g| s.guest(*g).state == GState::Staying).collect()
}

/// One decision round of the bot. Returns true if it did something.
fn act(s: &mut Sim, plan: &Plan) {
    // Door and register.
    if s.knocking().is_some() {
        s.press_spot(spot_ix(s, SpotKind::Door(FRONT_DOOR)));
        return;
    }
    for g in GuestId::ALL {
        if s.guest(g).state == GState::Waiting && !s.guest(g).greeted && s.guest(g).route.is_empty() {
            s.press_guest(g);
            return;
        }
    }
    if let Some(g) = s.register {
        let free = s.free_rooms();
        s.assign_room(g, free[0]);
        return;
    }
    if !plan.works {
        return;
    }
    // The lamp.
    if s.lamp < 5.0 && !plan.drop_lamp {
        s.player.hand = None;
        press(s, SpotKind::OilBarrel);
        press(s, SpotKind::HettieLamp);
        if s.stock.oil == 0 {
            s.stock.oil += 1;
        }
        return;
    }
    if s.tripped {
        press(s, SpotKind::Breaker);
    }
    if s.clock_frozen {
        s.wind_clock();
    }
    let guests = present(s);
    // Fire.
    let mut rooms = vec![RoomId::Common, RoomId::Kitchen, RoomId::Foyer];
    for g in &guests {
        if let Some(r) = s.guest(*g).room {
            rooms.push(r);
        }
    }
    for r in rooms {
        if feed(s, r) {
            return;
        }
    }
    s.player.hand = None;
    // Beds.
    for g in &guests {
        if let Some(r) = s.guest(*g).room {
            if !s.room(r).bed_made && s.stock.linen > 0 {
                s.player.hand = None;
                press(s, SpotKind::LinenShelf);
                press(s, SpotKind::Bed(r));
                return;
            }
        }
    }
    // Hide Lise's case.
    if s.guest(GuestId::Lise).here() && !s.flag("case_hidden") {
        press(s, SpotKind::Hiding);
    }
    // Curtains and lights for the patrol.
    if s.day == 2 && s.clock > 21.8 {
        for r in [RoomId::Foyer, RoomId::Common, RoomId::Kitchen, RoomId::Parlor] {
            let dark = s.clock < 23.8;
            if s.room(r).lamp_on == dark {
                press(s, SpotKind::Switch(r));
            }
        }
    }
    // Records and phones.
    if guests.iter().any(|g| *g == GuestId::Ray) && !s.music {
        press(s, SpotKind::Record);
    }
    if s.guest(GuestId::Jun).here() && !s.flag("line_fixed") {
        press(s, SpotKind::PhoneLine);
    }
    if s.guest(GuestId::Jun).here() && s.flag("line_fixed") && !s.flag("phone_ready") && !s.flag("jun_called") {
        press(s, SpotKind::Phone);
    }
    // Food.
    for st in [(0u8, Item::Soup), (1, Item::Bread), (2, Item::Tea)] {
        let (state, kind) = match st.0 {
            0 => (s.pot, SpotKind::Pot),
            1 => (s.oven, SpotKind::Oven),
            _ => (s.kettle, SpotKind::Kettle),
        };
        let wanted = guests.iter().any(|g| g.def().asks.iter().enumerate().any(|(i, a)| matches!(a.kind, AskKind::Eat(it) if it == st.1) && !s.ask_done(*g, i)));
        match state {
            StState::Idle if wanted => {
                s.stock.food += 2;
                press(s, kind);
                return;
            }
            StState::Ready(_) => {
                s.player.hand = None;
                press(s, kind);
                let target = guests.iter().find(|g| g.def().asks.iter().enumerate().any(|(i, a)| matches!(a.kind, AskKind::Eat(it) if it == st.1) && !s.ask_done(**g, i))).copied().or_else(|| guests.first().copied());
                if let Some(g) = target {
                    s.press_guest(g);
                }
                s.player.hand = None;
                // Leftovers are tipped back.
                match st.0 {
                    0 => s.pot = StState::Idle,
                    1 => s.oven = StState::Idle,
                    _ => s.kettle = StState::Idle,
                }
                return;
            }
            _ => {}
        }
    }
    // Give things.
    for g in &guests {
        for (i, a) in g.def().asks.iter().enumerate() {
            if let AskKind::Give(it) = a.kind {
                if !s.ask_done(*g, i) && (a.reveal.is_empty() || s.flag(a.reveal)) {
                    if let Some(p) = s.drawer.iter().position(|x| *x == it) {
                        s.drawer.remove(p);
                        s.player.hand = Some(Held { item: it, n: 1 });
                        s.press_guest(*g);
                        s.player.hand = None;
                        return;
                    }
                }
            }
        }
    }
    // Talk.
    for g in &guests {
        let gs = s.guest(*g);
        if gs.talked < 6 && (s.clock * 7.0) as u32 % 2 == 0 {
            s.press_guest(*g);
            return;
        }
    }
    // Take a keepsake from the drawer when it is wanted later; spare hand otherwise.
    // Bed.
    if s.clock >= 21.7 && s.day < 8 {
        press(s, SpotKind::KeeperBed);
    }
}

pub fn play(plan: Plan, max_days: u32) -> Sim {
    let story = story_from_ron(include_str!("../../story/story.ron"));
    let mut s = Sim::new(story);
    s.guide_on = false;
    s.siege_off();
    let mut guard = 0u64;
    loop {
        guard += 1;
        assert!(guard < 400_000, "bot stuck on day {} clock {:.1} phase {:?}", s.day, s.clock, s.phase);
        match s.phase {
            Phase::Ending => return s,
            Phase::DayEnd => {
                if std::env::var("BOT_LOG").is_ok() {
                    eprintln!("== day {} end: stock {:?} lamp {:.1}", s.day, s.stock, s.lamp);
                    for g in GuestId::ALL {
                        let gs = s.guest(g);
                        if gs.state != GState::Away {
                            eprintln!("  {:?} {:?} asks {} warm {:.2} full {:.2} rest {:.2} chill {:.2} room {:?} talked {}", g, gs.state, s.asks_done_count(g), gs.warm, gs.full, gs.rest, gs.chill, gs.room, gs.talked);
                        }
                    }
                }
                if s.day >= max_days {
                    return s;
                }
                s.next_day();
                continue;
            }
            _ => {}
        }
        if s.dialogue.is_some() {
            run_dialogue(&mut s, &plan);
            continue;
        }
        s.events.clear();
        if (guard % 5) == 0 {
            act(&mut s, &plan);
        }
        if s.dialogue.is_some() {
            continue;
        }
        let inp = SimInput::default();
        if plan.drop_lamp {
            s.lamp = 0.0;
        }
        s.step(&inp, 0.1);
        // The day-1 bot keeps its hands tidy.
        if s.sleeping {
            // nothing: the house runs on
        }
    }
}

impl Sim {
    fn siege_off(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ending_id(s: &Sim) -> String {
        s.ending.map(|e| s.story.endings[e].id.clone()).unwrap_or_default()
    }

    #[test]
    fn the_good_run_reaches_the_full_house() {
        let s = play(Plan { final_pick: 0, hetty_stays: true, works: true, drop_lamp: false }, 8);
        let lost: Vec<_> = GuestId::ALL.into_iter().filter(|g| s.flag(&format!("lost_{}", g.key()))).collect();
        assert!(lost.is_empty(), "lost {lost:?}");
        assert_eq!(ending_id(&s), "full_house");
    }

    #[test]
    fn keeping_and_leaving_both_end() {
        let s = play(Plan { final_pick: 1, hetty_stays: false, works: true, drop_lamp: false }, 8);
        assert_eq!(ending_id(&s), "lamp_kept");
        let s = play(Plan { final_pick: 2, hetty_stays: false, works: true, drop_lamp: false }, 8);
        assert_eq!(ending_id(&s), "dawn_road");
    }

    #[test]
    fn a_dark_lamp_ends_in_the_cold_night() {
        let s = play(Plan { final_pick: 0, hetty_stays: false, works: true, drop_lamp: true }, 8);
        assert_eq!(ending_id(&s), "cold_night");
    }

    #[test]
    fn doing_nothing_ends_in_the_dark() {
        let s = play(Plan { final_pick: 0, hetty_stays: false, works: false, drop_lamp: false }, 8);
        // Nobody lit the lamp on the first night: the house goes dark.
        assert_eq!(ending_id(&s), "cold_night");
    }
}

#[cfg(test)]
mod heat_probe {
    use super::*;
    #[test]
    fn probe() {
        for storm in [0.35f32, 1.0] {
            let story = story_from_ron(include_str!("../../story/story.ron"));
            let mut s = Sim::new(story);
            s.storm = storm;
            for r in RoomId::ALL {
                s.room_mut(r).temp = 6.0;
            }
            for t in 0..2400 {
                for r in STOVES {
                    if s.room(r).fuel < 100.0 { s.room_mut(r).fuel = FUEL_CAP; }
                }
                s.tick_heat(0.25);
                if t % 400 == 399 {
                    eprintln!("storm {storm} t {}s: foyer {:.1} common {:.1} kitchen {:.1} parlor {:.1} r1 {:.1} r4 {:.1} corridor {:.1}", (t+1)/4, s.room(RoomId::Foyer).temp, s.room(RoomId::Common).temp, s.room(RoomId::Kitchen).temp, s.room(RoomId::Parlor).temp, s.room(RoomId::R1).temp, s.room(RoomId::R4).temp, s.room(RoomId::Corridor).temp);
                }
            }
        }
    }
}

#[cfg(test)]
mod reach {
    use super::*;
    use dust_engine::glam::Vec2;

    #[test]
    fn every_spot_can_be_targeted_by_a_walking_player() {
        let story = story_from_ron(include_str!("../../story/story.ron"));
        let mut s = Sim::new(story);
        s.day = 5; // PhoneLine active
        s.flags.set("case_hidden", 1);
        let mut bad = Vec::new();
        for (i, sp) in s.furn.spots.clone().iter().enumerate() {
            let lv = level_of(sp.pos.y);
            let mut ok = false;
            let mut seen_other = Vec::new();
            let mut tried = 0;
            'o: for r in [0.6f32, 0.8, 1.0, 1.2, 1.4, 1.8, 2.2] {
                for a in 0..16 {
                    let ang = a as f32 * std::f32::consts::TAU / 16.0;
                    let p = Vec2::new(sp.pos.x + ang.cos() * r, sp.pos.z + ang.sin() * r);
                    // Is the spot free to stand at (not inside furniture or a wall)?
                    let q = s.col.slide(p, p, lv, RADIUS);
                    if (q - p).length() > 0.01 {
                        continue;
                    }
                    let y = if lv == 1 { UPPER } else { 0.0 };
                    if room_at(Vec3::new(p.x, y, p.y)) != sp.room && !matches!(sp.kind, SpotKind::Door(_)) {
                        continue;
                    }
                    s.player.pos = Vec3::new(p.x, floor_y(p.x, p.y, y), p.y);
                    let eye = s.eye();
                    let d = sp.pos - eye;
                    s.player.yaw = d.x.atan2(-d.z);
                    s.player.pitch = (d.y / (d.x * d.x + d.z * d.z).sqrt().max(0.01)).atan();
                    s.update_target();
                    if s.target == Some(Target::Spot(i)) {
                        ok = true;
                        break 'o;
                    }
                    if let Some(Target::Spot(j)) = s.target {
                        if !seen_other.contains(&s.furn.spots[j].kind) {
                            seen_other.push(s.furn.spots[j].kind);
                        }
                    }
                    tried += 1;
                }
            }
            if !ok {
                bad.push(format!("{:?} @ {:?} tried {} others {:?}", sp.kind, sp.pos, tried, seen_other));
            }
        }
        assert!(bad.is_empty(), "untargetable: {bad:#?}");
    }
}
