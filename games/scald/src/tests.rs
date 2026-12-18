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
    s.players[0].pos = p;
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
    s.players[0].yaw = 1.5708; // facing -x
    for _ in 0..120 {
        s.step(&SimInput { mv: (0.0, 1.0), ..Default::default() }, 0.05);
    }
    assert!(s.players[0].pos.x < -8.0, "should have passed the west door: {:?}", s.players[0].pos);
    // Into a wall: stay inside.
    to(&mut s, Vec2::new(-4.0, 3.0));
    s.players[0].yaw = 1.5708;
    for _ in 0..80 {
        s.step(&SimInput { mv: (0.0, 1.0), ..Default::default() }, 0.05);
    }
    assert!(s.players[0].pos.x > -5.9, "wall must hold: {:?}", s.players[0].pos);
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
    assert!(s.players[0].has_key);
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
        s.players[0].pos = jets()[0];
        s.time = 0.1; // jet 0 is on
        s.step(&idle(), 0.05);
        s.time = 0.1;
        if matches!(s.phase, Phase::Dead(_)) {
            died = true;
            break;
        }
    }
    assert!(died, "standing in steam must scald: skin {}", s.players[0].skin);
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
    if s.players[0].hidden.is_none() {
        s.step(&act(), 0.05);
    }
    assert!(s.players[0].hidden.is_some());
    s.cook.pos = Vec2::new(5.0, -4.0);
    tick(&mut s, 5.0);
    assert!(matches!(s.phase, Phase::Play), "hidden and unseen should be safe");
}

#[test]
fn death_restarts_the_night_and_counts() {
    let mut s = game();
    pass_card(&mut s);
    s.players[0].skin = 0.9;
    s.die();
    tick(&mut s, 5.0);
    assert_eq!(s.deaths, 1);
    assert!(matches!(s.phase, Phase::Card(_)));
    assert!(s.players[0].skin < 0.5);
}

#[test]
fn notes_are_read_once_and_remembered() {
    let mut s = game();
    pass_card(&mut s);
    to(&mut s, note_spots()[0]);
    s.step(&act(), 0.05);
    assert_eq!(s.players[0].reading, Some(0));
    s.step(&act(), 0.05);
    assert_eq!(s.players[0].reading, None);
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
    assert!(s.players[0].chained);
    for _ in 0..10 {
        s.step(&act(), 0.05);
    }
    assert!(!s.players[0].chained);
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
        assert_eq!(s.players[0].reading, Some(i));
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
    assert!(matches!(s.phase, Phase::Dead(_) | Phase::Card(_)) || !s.players[0].alive);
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


// ---- Friends -------------------------------------------------------------

fn party(n: usize) -> Sim {
    let mut s = Sim::new();
    s.cook_enabled = false;
    for i in 1..n {
        s.add_player(&format!("P{i}"));
    }
    s.new_game();
    pass_card(&mut s);
    s
}

fn step2(s: &mut Sim, a: SimInput, b: SimInput) {
    let mut v = vec![SimInput::default(); s.players.len()];
    v[0] = a;
    v[1] = b;
    s.step_all(&v, 0.05);
}

#[test]
fn four_friends_share_one_night() {
    let s = party(4);
    assert_eq!(s.players.len(), 4);
    assert_eq!(s.phase, Phase::Play);
    let starts: Vec<_> = s.players.iter().map(|p| p.pos).collect();
    for i in 0..4 {
        for j in i + 1..4 {
            assert!(starts[i].distance(starts[j]) > 0.5, "friends should not spawn inside each other");
        }
    }
}

#[test]
fn one_death_makes_a_duck_not_a_restart() {
    let mut s = party(2);
    s.die_player(1);
    assert!(!s.players[1].alive);
    assert!(matches!(s.phase, Phase::Play), "the night goes on while someone lives");
    // The duck can fly through walls and quacks Harrow over.
    s.cook_enabled = true;
    s.cook.pos = Vec2::new(-3.0, -9.0);
    s.cook.mode = CookMode::Patrol;
    s.players[1].pos = Vec2::new(-3.0, -8.0);
    step2(&mut s, idle(), SimInput { quack: true, ..Default::default() });
    assert_eq!(s.cook.mode, CookMode::Investigate);
    assert!(s.events.contains(&Event::Quack));
    s.die_player(0);
    assert!(matches!(s.phase, Phase::Dead(_)), "everyone dead restarts the night");
    tick(&mut s, 5.0);
    assert!(s.players.iter().all(|p| p.alive), "the ducks are people again after the restart");
}

#[test]
fn soap_trips_harrow() {
    let mut s = party(2);
    s.cook_enabled = true;
    let spot = Vec2::new(3.0, 3.0);
    s.players[0].pos = spot;
    s.players[0].soaps = 1;
    s.step(&SimInput { drop: true, ..Default::default() }, 0.05);
    assert_eq!(s.players[0].soaps, 0);
    // Harrow wanders into it.
    let at = s.soap.last().unwrap().0;
    s.players[0].pos = Vec2::new(-5.0, 3.0);
    s.cook.pos = at + Vec2::new(0.3, 0.0);
    s.cook.mode = CookMode::Patrol;
    s.step(&idle(), 0.05);
    assert_eq!(s.cook.mode, CookMode::Slipped);
    let t0 = s.cook.pos;
    tick(&mut s, 2.0);
    assert_eq!(s.cook.mode, CookMode::Slipped);
    assert_eq!(s.cook.pos, t0, "flat on his back");
    tick(&mut s, 5.0);
    assert_ne!(s.cook.mode, CookMode::Slipped);
}

#[test]
fn soap_also_trips_friends() {
    let mut s = party(2);
    s.soap.push((Vec2::new(3.0, 3.0), false));
    s.players[1].pos = Vec2::new(3.0, 3.0);
    step2(&mut s, idle(), idle());
    assert!(s.players[1].stun > 0.0);
}

#[test]
fn shoving_a_friend_moves_them() {
    let mut s = party(2);
    s.players[0].pos = Vec2::new(0.0, 3.0);
    s.players[0].yaw = 0.0; // facing -z
    s.players[1].pos = Vec2::new(0.0, 2.2);
    let before = s.players[1].pos;
    step2(&mut s, SimInput { shove: true, ..Default::default() }, idle());
    tick(&mut s, 0.5);
    assert!(s.players[1].pos.y < before.y - 0.3, "shoved forward: {:?}", s.players[1].pos);
}

#[test]
fn only_one_friend_fits_in_a_locker() {
    let mut s = party(2);
    let l = lockers()[0];
    s.players[0].pos = l + Vec2::new(0.0, -1.0);
    s.players[1].pos = l + Vec2::new(0.3, -1.0);
    s.key_locker = 5;
    step2(&mut s, act(), idle());
    assert_eq!(s.players[0].hidden, Some(0));
    step2(&mut s, idle(), act());
    assert_eq!(s.players[1].hidden, None);
}

#[test]
fn night_five_chains_everyone() {
    let mut s = Sim::new();
    s.cook_enabled = false;
    s.add_player("B");
    s.new_game();
    s.start_night(4);
    pass_card(&mut s);
    assert!(s.players.iter().all(|p| p.chained));
    for _ in 0..10 {
        step2(&mut s, act(), idle());
    }
    assert!(!s.players[0].chained);
    assert!(s.players[1].chained, "each friend struggles for themselves");
}

#[test]
fn snapshots_survive_the_wire() {
    let mut s = party(3);
    s.players[1].skin = 0.4;
    s.say = Some(("hello".into(), 3.0));
    let msg = crate::net::ServerMsg::Snap(Box::new(s.clone()));
    let bytes = bincode_round(&msg);
    match bytes {
        crate::net::ServerMsg::Snap(b) => {
            assert_eq!(b.players.len(), 3);
            assert_eq!(b.players[1].skin, 0.4);
            assert_eq!(b.night, s.night);
            assert_eq!(b.say.as_ref().map(|s| s.0.as_str()), Some("hello"));
        }
        _ => panic!(),
    }
}

fn bincode_round(m: &crate::net::ServerMsg) -> crate::net::ServerMsg {
    // Round-trip through a real localhost socket, the same path friends use.
    use dust_engine::net::turn::{connect_tcp, TcpAcceptor};
    let acc = TcpAcceptor::bind(0).unwrap();
    let port = acc.local_port().unwrap();
    let mut client = connect_tcp(&format!("127.0.0.1:{port}")).unwrap();
    let mut server = loop {
        let mut v = acc.accept_new();
        if let Some(c) = v.pop() {
            break c;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    server.send(m);
    for _ in 0..400 {
        let got = client.pump::<crate::net::ServerMsg>();
        let _ = server.pump::<crate::net::ClientMsg>();
        if let Some(g) = got.into_iter().next() {
            return g;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("no snapshot arrived");
}

#[test]
fn a_friend_joins_plays_and_the_host_sees_it() {
    use crate::net::{Client, Host};
    let mut host = Host::bind(0).unwrap();
    let port = host.port();
    let mut sim = Sim::lobby("HOST");
    sim.cook_enabled = false;
    let mut friend = Client::connect(&format!("127.0.0.1:{port}"), "MOCHI").unwrap();
    // Handshake.
    for _ in 0..200 {
        host.poll(&mut sim);
        let _ = friend.poll();
        if friend.me.is_some() && sim.players.len() == 2 && sim.players[1].name == "MOCHI" {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(friend.me, Some(1));
    assert_eq!(sim.players[1].name, "MOCHI");
    sim.new_game();
    // The friend walks forward, looking west; the host steps and broadcasts.
    let start = sim.players[1].pos;
    let mut got_snapshot = false;
    for frame in 0..160 {
        let input = SimInput { mv: (0.0, 1.0), abs_look: Some((1.5708, 0.0)), act: frame == 30, ..Default::default() };
        friend.send(&input);
        host.poll(&mut sim);
        let inputs = host.inputs(SimInput::default(), sim.players.len());
        sim.step_all(&inputs, 0.05);
        host.note_events(&sim.events);
        host.broadcast(&sim, 0.05);
        let _ = friend.poll();
        if friend.fresh {
            got_snapshot = true;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(got_snapshot, "the friend must receive snapshots");
    assert!(sim.players[1].pos.x < start.x - 1.0, "the friend's walking reached the host: {:?} -> {:?}", start, sim.players[1].pos);
    let seen = friend.latest.as_ref().map(|s| s.players[1].pos);
    assert!(seen.is_some_and(|p| p.x < start.x - 0.5), "and the snapshot shows it back: {seen:?}");
    assert!(matches!(sim.phase, Phase::Play), "the friend's E press started the night: {:?}", sim.phase);
}
