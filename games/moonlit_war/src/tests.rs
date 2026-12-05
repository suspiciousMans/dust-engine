//! Whole-game tests: they drive `Sim` exactly as the window would, with
//! scripted input, and check the rules a player would notice breaking.

use dust_engine::glam::{Vec2, Vec3};

use crate::sim::*;
use crate::story::Story;
use crate::world::{HALF, SWORD};

const DT: f32 = 1.0 / 60.0;

fn root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn play_sim() -> Sim {
    let mut s = Sim::new(Story::load(&root()));
    s.phase = Phase::Play;
    s.phase_t = 0.0;
    s
}

fn place(s: &mut Sim, x: f32, z: f32) {
    let y = s.world.support_with(x, z, 200.0, s.lantern_lit);
    s.player.pos = Vec3::new(x, y, z);
    s.player.vy = 0.0;
    s.place_party(0.0);
}

fn run(s: &mut Sim, input: SimInput, secs: f32) {
    for _ in 0..(secs / DT) as usize {
        s.step(&input, DT);
        s.events.clear();
    }
}

/// Walk toward world direction `dir` (xz) by aiming the camera along it.
fn walk(s: &mut Sim, dir: Vec2, secs: f32) {
    // forward = (-sin yaw, -cos yaw)
    s.cam_yaw = (-dir.x).atan2(-dir.y);
    run(s, SimInput { mv: Vec2::new(0.0, 1.0), ..Default::default() }, secs);
}

#[test]
fn story_file_is_complete() {
    let st = Story::load(&root());
    assert_eq!(st.companions.len(), 4, "four companions");
    assert!(st.echoes.len() >= ECHO_COUNT, "an echo for each site");
    assert!(st.objectives.len() >= 4);
    assert!(!st.ending_lines.is_empty());
    assert!(!st.dreams.is_empty());
    for e in &st.echoes {
        assert!(!e.lines.is_empty() && !e.title.is_empty());
    }
}

#[test]
fn ui_and_sim_agree_on_map_size() {
    assert_eq!(crate::ui::MAP_N, MAP_N);
}

#[test]
fn intro_hands_over_to_play() {
    let mut s = Sim::new(Story::load(&root()));
    assert_eq!(s.phase, Phase::Intro);
    // No movement during the intro.
    let start = s.player.pos;
    run(&mut s, SimInput { mv: Vec2::Y, ..Default::default() }, INTRO_LEN - 0.5);
    assert_eq!(s.phase, Phase::Intro);
    assert!(s.player.pos.distance(start) < 0.01, "moved during the intro");
    run(&mut s, SimInput::default(), 1.0);
    assert_eq!(s.phase, Phase::Play);
}

#[test]
fn walking_moves_the_player_on_the_ground() {
    let mut s = play_sim();
    let start = s.player.pos;
    walk(&mut s, Vec2::new(0.0, -1.0), 3.0);
    let moved = Vec2::new(s.player.pos.x - start.x, s.player.pos.z - start.z).length();
    assert!((moved - PLAYER_SPEED * 3.0).abs() < 1.0, "moved {moved}");
    let ground = s.world.support(s.player.pos.x, s.player.pos.z, s.player.pos.y + 1.0);
    assert!((s.player.pos.y - ground).abs() < 0.05);
    assert!(s.walked > 10.0);
}

#[test]
fn running_is_faster_than_walking() {
    let mut a = play_sim();
    let mut b = play_sim();
    a.cam_yaw = 0.0;
    b.cam_yaw = 0.0;
    run(&mut a, SimInput { mv: Vec2::Y, ..Default::default() }, 2.0);
    run(&mut b, SimInput { mv: Vec2::Y, run: true, ..Default::default() }, 2.0);
    assert!(b.walked > a.walked * 1.4);
}

#[test]
fn the_edge_of_the_world_holds() {
    for dir in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
        let mut s = play_sim();
        place(&mut s, 0.0, 0.0);
        walk(&mut s, dir, 90.0);
        assert!(s.player.pos.x.abs() <= HALF && s.player.pos.z.abs() <= HALF, "left the valley going {dir:?}: {:?}", s.player.pos);
    }
}

#[test]
fn pilgrim_steps_lead_up_to_the_blade() {
    let mut s = play_sim();
    let a = SWORD;
    place(&mut s, a.x + 110.0, a.z - 17.0);
    let mut top = 0.0f32;
    for _ in 0..(4.0 / DT) as usize {
        s.cam_yaw = std::f32::consts::PI;
        s.step(&SimInput { mv: Vec2::Y, ..Default::default() }, DT);
        top = top.max(s.player.pos.y);
    }
    assert!(top > 4.9, "never reached the blade, highest point y={top}");
}

#[test]
fn the_crossguard_is_a_wall_from_the_ground() {
    let mut s = play_sim();
    let a = SWORD;
    place(&mut s, a.x + 25.0, a.z + 12.0);
    walk(&mut s, Vec2::X, 8.0);
    assert!(s.player.pos.x < a.x + 35.5, "walked through the crossguard: x={}", s.player.pos.x - a.x);
}

#[test]
fn the_raised_tip_needs_the_lantern_path() {
    // Without the path the shard is a cliff.
    let mut s = play_sim();
    let a = SWORD;
    place(&mut s, a.x + 122.0, a.z);
    walk(&mut s, Vec2::X, 10.0);
    assert!(s.player.pos.y < 5.5, "climbed the shard unaided, y={}", s.player.pos.y);
    // With it, the party can reach the top.
    let mut s = play_sim();
    place(&mut s, a.x + 122.0, a.z);
    s.lantern_lit = true;
    s.lantern_anim = 1.0;
    place(&mut s, a.x + 122.0, a.z);
    walk(&mut s, Vec2::X, 10.0);
    assert!(s.player.pos.y > 8.9, "lit path does not reach the tip, y={}", s.player.pos.y);
}

#[test]
fn the_path_can_only_be_lit_from_the_ledge() {
    let mut s = play_sim();
    place(&mut s, 0.0, 0.0);
    assert!(!s.can_light_path());
    let l = s.world.ledge;
    place(&mut s, l.x, l.z);
    assert!(s.can_light_path());
    run(&mut s, SimInput { ability: true, ..Default::default() }, DT);
    assert!(s.lantern_lit);
    assert!(!s.can_light_path(), "can relight an already lit path");
    // The slabs come up over a few seconds.
    assert!(s.slabs_visible() < LANTERN_N || s.lantern_anim < 1.0);
    run(&mut s, SimInput::default(), 3.0);
    assert_eq!(s.slabs_visible(), crate::world::LANTERN_SLABS);
}
const LANTERN_N: usize = crate::world::LANTERN_SLABS;

#[test]
fn each_echo_plays_once_and_is_remembered() {
    let mut s = play_sim();
    let site = s.world.echoes[0];
    place(&mut s, site.pos.x, site.pos.z);
    s.player.pos.y = site.pos.y;
    s.step(&SimInput::default(), DT);
    assert!(s.events.contains(&Event::EchoStart(0)), "echo did not start: {:?}", s.events);
    assert!(s.echo.is_some());
    run(&mut s, SimInput::default(), ECHO_LEN + 0.5);
    assert!(s.has_echo(0) && s.echoes_found() == 1);
    assert!(s.echo.is_none());
    // Standing on the site again does nothing.
    run(&mut s, SimInput::default(), 10.0);
    assert!(s.echo.is_none());
    assert_eq!(s.echoes_found(), 1);
}

#[test]
fn hearing_all_echoes_ends_the_demo() {
    let mut s = play_sim();
    for i in 0..ECHO_COUNT {
        let site = s.world.echoes[i];
        s.lantern_lit = true;
        s.lantern_anim = 1.0;
        place(&mut s, site.pos.x, site.pos.z);
        s.player.pos.y = site.pos.y;
        s.echo_cooldown = 0.0;
        run(&mut s, SimInput::default(), ECHO_LEN + 1.0);
        assert!(s.has_echo(i), "echo {i} not heard");
    }
    assert_eq!(s.phase, Phase::Ending);
    assert_eq!(s.objective(), 4);
    run(&mut s, SimInput::default(), ENDING_LEN + 1.0);
    assert_eq!(s.phase, Phase::Finished);
}

#[test]
fn objectives_advance_with_echoes() {
    let mut s = play_sim();
    assert_eq!(s.objective(), 0);
    s.found = 0b001;
    assert_eq!(s.objective(), 1);
    s.found = 0b011;
    assert_eq!(s.objective(), 2);
    s.found = 0b111;
    assert_eq!(s.objective(), 3);
}

#[test]
fn resting_needs_the_fire_and_passes_a_night() {
    let mut s = play_sim();
    place(&mut s, -60.0, 40.0);
    run(&mut s, SimInput { interact: true, ..Default::default() }, DT);
    assert!(s.rest.is_none(), "rested far from the fire");
    let f = s.fire_pos();
    place(&mut s, f.x, f.z + 4.0);
    assert!(s.near_fire());
    s.step(&SimInput { interact: true, ..Default::default() }, DT);
    assert!(s.rest.is_some());
    // Movement is locked while asleep.
    let p = s.player.pos;
    run(&mut s, SimInput { mv: Vec2::Y, ..Default::default() }, 1.0);
    assert!(s.player.pos.distance(p) < 0.01);
    run(&mut s, SimInput::default(), REST_LEN + 0.5);
    assert!(s.rest.is_none());
    assert_eq!(s.night, 1);
    // Dream and companion lines are queued and shown.
    assert!(s.subtitle().is_some() || !s.lines.is_empty());
}

#[test]
fn the_party_keeps_up() {
    let mut s = play_sim();
    place(&mut s, -6.0, 22.0);
    walk(&mut s, Vec2::new(0.0, -1.0), 12.0);
    for c in &s.party {
        let d = c.pos.distance(s.player.pos);
        assert!(d < 14.0, "{:?} fell behind by {d}", c.kind);
        assert!(c.pos.y.is_finite());
    }
    // And fan out beside the player when they stop.
    run(&mut s, SimInput::default(), 6.0);
    for c in &s.party {
        assert!(c.pos.distance(s.player.pos) < 9.0);
    }
}

#[test]
fn save_and_load_round_trip() {
    let mut s = play_sim();
    s.night = 2;
    s.found = 0b101;
    s.lantern_lit = true;
    s.walked = 321.0;
    place(&mut s, 40.0, -20.0);
    s.cam_yaw = 1.25;
    let save = s.to_save();
    let text = ron::ser::to_string(&save).unwrap();
    let back: dust_engine::save::SaveData = ron::from_str(&text).unwrap();
    let mut t = Sim::new(Story::load(&root()));
    t.apply_save(&back);
    assert_eq!(t.night, 2);
    assert_eq!(t.found, 0b101);
    assert!(t.lantern_lit && t.slabs_visible() == crate::world::LANTERN_SLABS);
    assert!(t.player.pos.distance(s.player.pos) < 0.01);
    assert!((t.cam_yaw - 1.25).abs() < 1e-5);
    assert_eq!(t.phase, Phase::Play);
    // The map remembers where the player has been.
    assert!(t.explored.iter().filter(|e| **e).count() > 10);
}

#[test]
fn the_map_fills_in_as_you_walk() {
    let mut s = play_sim();
    place(&mut s, -6.0, 22.0);
    let before = s.explored.iter().filter(|e| **e).count();
    walk(&mut s, Vec2::new(0.0, -1.0), 20.0);
    let after = s.explored.iter().filter(|e| **e).count();
    assert!(after > before, "{before} -> {after}");
}

#[test]
fn restart_returns_to_a_clean_first_morning() {
    let mut s = play_sim();
    s.night = 3;
    s.found = 0b111;
    s.lantern_lit = true;
    s.phase = Phase::Finished;
    s.restart();
    assert_eq!(s.phase, Phase::Intro);
    assert_eq!((s.night, s.found, s.lantern_lit), (0, 0, false));
    assert_eq!(s.explored.iter().filter(|e| **e).count() > 0, true);
    assert!(s.line.is_none() && s.lines.is_empty());
}

#[test]
fn fuzzed_input_never_breaks_the_world() {
    let mut s = play_sim();
    let mut seed = 12345u32;
    let mut rnd = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed as f32 / u32::MAX as f32) * 2.0 - 1.0
    };
    for i in 0..30_000 {
        let input = SimInput {
            mv: Vec2::new(rnd(), rnd()),
            run: rnd() > 0.3,
            interact: rnd() > 0.99,
            ability: rnd() > 0.995,
            look: Vec2::new(rnd() * 0.2, rnd() * 0.1),
        };
        s.step(&input, DT * (1.0 + (rnd() * 0.5 + 0.5) * 3.0));
        s.events.clear();
        let p = s.player.pos;
        assert!(p.is_finite(), "non-finite at step {i}");
        assert!(p.x.abs() <= HALF && p.z.abs() <= HALF && p.y > -8.0 && p.y < 40.0, "out of bounds at step {i}: {p:?}");
        assert!(s.cam_pitch >= -0.25 && s.cam_pitch <= 1.2);
        for c in &s.party {
            assert!(c.pos.is_finite());
        }
    }
}

#[test]
fn steep_hillsides_cannot_be_climbed() {
    // Find the steepest stretch inside the valley and try to walk up it.
    let s = play_sim();
    let (mut best, mut at, mut dir) = (0.0f32, Vec2::ZERO, Vec2::X);
    let mut x = -HALF + 20.0;
    while x < HALF - 20.0 {
        let mut z = -HALF + 20.0;
        while z < HALF - 20.0 {
            let h = s.world.map.height_at(x, z);
            for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                let g = (s.world.map.height_at(x + d.x * 0.5, z + d.y * 0.5) - h) / 0.5;
                if g > best {
                    (best, at, dir) = (g, Vec2::new(x, z), d);
                }
            }
            z += 2.0;
        }
        x += 2.0;
    }
    if best < MAX_SLOPE * 1.2 {
        return; // the valley has no slope worth testing
    }
    let mut s = play_sim();
    let foot = at - dir * 1.0;
    place(&mut s, foot.x, foot.y);
    let y0 = s.player.pos.y;
    walk(&mut s, dir, 3.0);
    let gained = s.player.pos.y - y0;
    assert!(gained < 2.5, "walked straight up a slope of {best:.1}: gained {gained:.1}");
}

#[test]
fn footsteps_follow_the_stride_and_change_on_steel() {
    let mut s = play_sim();
    place(&mut s, -6.0, 22.0);
    s.cam_yaw = 0.0;
    let (mut soft, mut metal) = (0, 0);
    for _ in 0..(3.0 / DT) as usize {
        s.step(&SimInput { mv: Vec2::Y, ..Default::default() }, DT);
        for e in s.events.drain(..) {
            if let Event::Footstep { metal: false } = e {
                soft += 1;
            }
        }
    }
    assert!((4..=8).contains(&soft), "{soft} soft steps in 3 s");
    // Up on the blade the same stride rings.
    let a = SWORD;
    place(&mut s, a.x + 80.0, a.z);
    s.cam_yaw = -std::f32::consts::FRAC_PI_2;
    for _ in 0..(3.0 / DT) as usize {
        s.step(&SimInput { mv: Vec2::Y, ..Default::default() }, DT);
        for e in s.events.drain(..) {
            if let Event::Footstep { metal: true } = e {
                metal += 1;
            }
        }
    }
    assert!(metal >= 4, "{metal} steel steps");
    // Standing still is silent.
    s.events.clear();
    run(&mut s, SimInput::default(), 2.0);
    assert!(!s.events.iter().any(|e| matches!(e, Event::Footstep { .. })));
}
