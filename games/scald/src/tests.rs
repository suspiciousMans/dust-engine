use dust_engine::glam::Vec2;

use crate::sim::*;
use crate::story::{ENDINGS, NIGHTS, NOTES};

fn idle() -> SimInput {
    SimInput::default()
}

fn act() -> SimInput {
    SimInput { act: true, ..Default::default() }
}

fn tick(s: &mut Sim, secs: f32) {
    let n = (secs / 0.05) as usize;
    for _ in 0..n {
        s.step(&idle(), 0.05);
    }
}

fn pass_card(s: &mut Sim) {
    tick(s, 1.0);
    s.step(&act(), 0.05);
}

fn to(s: &mut Sim, p: Vec2) {
    s.pos = p;
}

fn game() -> Sim {
    let mut s = Sim::new();
    s.cook_enabled = false;
    s.new_game();
    s
}

#[test]
fn story_is_complete() {
    assert_eq!(NIGHTS.len(), 5);
    assert_eq!(NOTES.len(), 6);
    assert_eq!(ENDINGS.len(), 4);
    for n in NIGHTS.iter().take(4) {
        assert!(!n.obey.is_empty() && !n.mercy.is_empty() && !n.idle.is_empty());
    }
}

#[test]
fn walls_block_and_doors_pass() {
    let mut s = game();
    pass_card(&mut s);
    assert_eq!(s.phase, Phase::Play);
    // Walk north through the cold room door: face west and go.
    to(&mut s, Vec2::new(-4.0, 0.0));
    s.yaw = 1.5708; // facing -x
    for _ in 0..120 {
        s.step(&SimInput { mv: (0.0, 1.0), ..Default::default() }, 0.05);
    }
    assert!(s.pos.x < -8.0, "should have passed the west door: {:?}", s.pos);
    // Into a wall: stay inside.
    to(&mut s, Vec2::new(-4.0, 3.0));
    s.yaw = 1.5708;
    for _ in 0..80 {
        s.step(&SimInput { mv: (0.0, 1.0), ..Default::default() }, 0.05);
    }
    assert!(s.pos.x > -5.9, "wall must hold: {:?}", s.pos);
}

#[test]
fn rooms_are_named() {
    assert_eq!(room_at(Vec2::new(0.0, 0.0)), 0);
    assert_eq!(room_at(Vec2::new(-9.0, 0.0)), 1);
    assert_eq!(room_at(Vec2::new(9.0, 0.0)), 2);
    assert_eq!(room_at(Vec2::new(0.0, -9.0)), 3);
}

#[test]
fn line_of_sight_respects_walls() {
    let solids = walls();
    assert!(los(Vec2::new(0.0, 0.0), Vec2::new(3.0, 3.0), &solids));
    assert!(!los(Vec2::new(0.0, 0.0), Vec2::new(-9.0, 4.0), &solids));
    assert!(los(Vec2::new(0.0, 0.0), Vec2::new(-9.0, 0.0), &solids));
}

#[test]
fn obeying_lowers_and_boils_the_guest() {
    let mut s = game();
    pass_card(&mut s);
    to(&mut s, Vec2::new(0.0, 1.5));
    s.step(&act(), 0.05);
    assert_eq!(s.victim, Victim::Lowering);
    assert_eq!(s.obey, 1);
    tick(&mut s, 20.0);
    assert_eq!(s.victim, Victim::Boiled);
    tick(&mut s, 30.0);
    assert_eq!(s.night, 1);
    assert!(matches!(s.phase, Phase::Card(_)));
}

#[test]
fn the_key_frees_the_guest() {
    let mut s = game();
    pass_card(&mut s);
    to(&mut s, Vec2::new(0.0, 1.5));
    s.step(&SimInput { free: true, ..Default::default() }, 0.05);
    assert_eq!(s.victim, Victim::Hanging, "no key, no mercy");
    let l = lockers()[s.key_locker];
    to(&mut s, l + Vec2::new(0.0, 1.1));
    s.step(&act(), 0.05);
    assert!(s.has_key);
    to(&mut s, Vec2::new(0.0, 1.5));
    s.step(&SimInput { free: true, ..Default::default() }, 0.05);
    assert_eq!(s.victim, Victim::Freed);
    assert_eq!(s.mercy, 1);
    assert!(s.alert > 0.0);
}

#[test]
fn idling_makes_harrow_do_it() {
    let mut s = game();
    pass_card(&mut s);
    let bt = s.boil_time();
    tick(&mut s, bt + 1.0);
    assert!(matches!(s.victim, Victim::Lowering | Victim::Boiled));
    assert_eq!(s.idle, 1);
}

#[test]
fn steam_peels_skin_and_kills() {
    let mut s = game();
    pass_card(&mut s);
    to(&mut s, jets()[0]);
    s.time = 0.0;
    let mut died = false;
    for _ in 0..400 {
        s.pos = jets()[0];
        s.time = 0.1; // jet 0 is on
        s.step(&idle(), 0.05);
        s.time = 0.1;
        if matches!(s.phase, Phase::Dead(_)) {
            died = true;
            break;
        }
    }
    assert!(died, "standing in steam must scald: skin {}", s.skin);
}

#[test]
fn harrow_catches_the_player_in_the_open() {
    let mut s = Sim::new();
    s.new_game();
    pass_card(&mut s);
    to(&mut s, Vec2::new(3.0, 3.0));
    s.cook.pos = Vec2::new(0.0, 3.0);
    s.cook.yaw = -1.5708; // facing +x toward the player
    let mut dead = false;
    for _ in 0..200 {
        s.step(&idle(), 0.05);
        if matches!(s.phase, Phase::Dead(_)) {
            dead = true;
            break;
        }
    }
    assert!(dead);
}

#[test]
fn hiding_in_a_locker_can_beat_harrow() {
    let mut s = Sim::new();
    s.new_game();
    pass_card(&mut s);
    // Hide in the kitchen locker with the cook far away.
    let l = lockers()[0];
    to(&mut s, l + Vec2::new(0.0, -1.1));
    s.step(&act(), 0.05);
    // A locker that holds the key gives it first; enter again if so.
    if s.hidden.is_none() {
        s.step(&act(), 0.05);
    }
    assert!(s.hidden.is_some());
    s.cook.pos = Vec2::new(5.0, -4.0);
    tick(&mut s, 5.0);
    assert!(matches!(s.phase, Phase::Play), "hidden and unseen should be safe");
}

#[test]
fn death_restarts_the_night_and_counts() {
    let mut s = game();
    pass_card(&mut s);
    s.skin = 0.9;
    s.die();
    tick(&mut s, 5.0);
    assert_eq!(s.deaths, 1);
    assert!(matches!(s.phase, Phase::Card(_)));
    assert!(s.skin < 0.5);
}

#[test]
fn notes_are_read_once_and_remembered() {
    let mut s = game();
    pass_card(&mut s);
    to(&mut s, note_spots()[0]);
    s.step(&act(), 0.05);
    assert_eq!(s.phase, Phase::Reading(0));
    s.step(&act(), 0.05);
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.notes_found(), 1);
    s.reset_night();
    assert!(s.note_here[0], "read notes stay read");
}

fn play_night(s: &mut Sim, mercy: bool) {
    pass_card(s);
    if mercy {
        let l = lockers()[s.key_locker];
        to(s, l + Vec2::new(0.0, 1.1));
        s.step(&act(), 0.05);
        to(s, Vec2::new(0.0, 1.5));
        s.step(&SimInput { free: true, ..Default::default() }, 0.05);
    } else {
        to(s, Vec2::new(0.0, 1.5));
        s.step(&act(), 0.05);
        tick(s, 20.0);
    }
    tick(s, 40.0);
}

fn chained_escape(s: &mut Sim) {
    assert!(matches!(s.phase, Phase::Card(_)));
    pass_card(s);
    assert!(matches!(s.phase, Phase::Chained(_)));
    for _ in 0..10 {
        s.step(&act(), 0.05);
    }
    assert_eq!(s.phase, Phase::Play);
}

#[test]
fn full_playthrough_apron_ending() {
    let mut s = game();
    for _ in 0..4 {
        play_night(&mut s, false);
    }
    assert_eq!(s.night, 4);
    assert_eq!(s.obey, 4);
    chained_escape(&mut s);
    to(&mut s, APRON + Vec2::new(0.0, 1.0));
    s.step(&act(), 0.05);
    assert_eq!(s.phase, Phase::Ending(0));
}

#[test]
fn full_playthrough_release_ending_needs_truth() {
    let mut s = game();
    for _ in 0..4 {
        play_night(&mut s, true);
    }
    assert_eq!(s.mercy, 4);
    chained_escape(&mut s);
    to(&mut s, VENT - Vec2::new(1.0, 0.0));
    s.step(&act(), 0.05);
    assert!(matches!(s.phase, Phase::Play), "without the notes the wheel will not turn");
    for (i, p) in note_spots().iter().enumerate().take(5) {
        to(&mut s, *p);
        s.step(&act(), 0.05);
        assert_eq!(s.phase, Phase::Reading(i));
        s.step(&act(), 0.05);
    }
    to(&mut s, VENT - Vec2::new(1.0, 0.0));
    s.step(&act(), 0.05);
    assert_eq!(s.phase, Phase::Ending(1));
}

#[test]
fn the_plain_door_always_works() {
    let mut s = game();
    for _ in 0..4 {
        play_night(&mut s, false);
    }
    chained_escape(&mut s);
    to(&mut s, EXIT - Vec2::new(0.0, 1.0));
    s.step(&act(), 0.05);
    assert_eq!(s.phase, Phase::Ending(2));
}

#[test]
fn struggling_too_slowly_drowns_you() {
    let mut s = game();
    s.night = 4;
    s.start_night(4);
    pass_card(&mut s);
    tick(&mut s, 40.0);
    assert!(matches!(s.phase, Phase::Dead(_) | Phase::Card(_)));
}

#[test]
fn save_round_trips() {
    use crate::save::Save;
    let mut sv = Save::default();
    let mut s = game();
    s.obey = 2;
    s.mercy = 1;
    s.notes[3] = true;
    s.night = 2;
    sv.capture(&s);
    sv.endings[1] = true;
    let back = Save::decode(&sv.encode());
    assert_eq!(back, sv);
    let mut t = game();
    back.apply(&mut t);
    assert_eq!((t.night, t.obey, t.mercy), (2, 2, 1));
    assert!(t.notes[3]);
}

