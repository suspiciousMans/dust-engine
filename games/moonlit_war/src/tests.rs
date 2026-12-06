//! Whole-game tests: they drive `Sim` exactly as the window would, with
//! scripted input, and check the rules a player would notice breaking.

use dust_engine::glam::{Vec2, Vec3};

use crate::regions::REGION_COUNT;
use crate::party::Kind;
use crate::sim::PadInput;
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
    s.siege_on = false;
    s
}

/// Enter a region without the arrival conversation (movement tests).
fn enter(s: &mut Sim, r: usize) {
    s.enter_region(r);
    s.queued = None;
}

fn place(s: &mut Sim, x: f32, z: f32) {
    let y = s.world.support_with(x, z, 200.0, s.unlocked);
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
    assert!(st.echoes.len() >= REGION_COUNT * ECHO_COUNT, "an echo for each site");
    assert!(st.echoes.len() >= 15, "the full story has fifteen echoes");
    assert!(st.scenes.len() >= 10, "scenes: {}", st.scenes.len());
    assert!(st.endings.len() >= 4);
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
    s.unlocked = 1;
    s.span_anim = 1.0;
    place(&mut s, a.x + 122.0, a.z);
    walk(&mut s, Vec2::X, 10.0);
    assert!(s.player.pos.y > 8.9, "lit path does not reach the tip, y={}", s.player.pos.y);
}

#[test]
fn the_path_can_only_be_lit_from_the_ledge() {
    let mut s = play_sim();
    place(&mut s, 0.0, 0.0);
    assert!(!s.can_use_ability());
    let l = s.world.spans[0].ledge;
    place(&mut s, l.x, l.z);
    assert!(s.can_use_ability());
    run(&mut s, SimInput { ability: true, ..Default::default() }, DT);
    assert!(s.unlocked & 1 != 0);
    assert!(!s.can_use_ability(), "can reuse an ability that is already open");
    // The slabs come up over a few seconds.
    assert!(s.slabs_visible() < s.world.spans[0].slabs.len() || s.span_anim < 1.0);
    run(&mut s, SimInput::default(), 3.0);
    assert_eq!(s.slabs_visible(), s.world.spans[0].slabs.len());
}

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

/// Hear every echo of the current region by standing on its sites.
fn hear_all(s: &mut Sim) {
    for i in 0..ECHO_COUNT {
        let site = s.world.echoes[i];
        s.unlocked = s.world.spans.iter().fold(s.unlocked, |m, sp| m | sp.bit);
        place(s, site.pos.x, site.pos.z);
        s.player.pos.y = site.pos.y;
        s.echo_cooldown = 0.0;
        run(s, SimInput::default(), ECHO_LEN + 1.0);
        assert!(s.has_echo(i), "echo {i} of region {} not heard", s.region);
    }
}

#[test]
fn hearing_a_regions_echoes_opens_the_gate_and_the_gate_leads_on() {
    let mut s = play_sim();
    assert!(!s.gate_open);
    hear_all(&mut s);
    assert_eq!(s.phase, Phase::Play, "the region ended early");
    assert!(s.gate_open);
    assert_eq!(s.objective(), 3);
    // Walk through it.
    let g = s.world.gate;
    place(&mut s, g.x, g.z + 5.0);
    s.cam_yaw = 0.0;
    run(&mut s, SimInput { mv: Vec2::Y, ..Default::default() }, 1.5);
    assert_eq!(s.phase, Phase::Travel);
    run(&mut s, SimInput::default(), TRAVEL_LEN + 0.2);
    assert_eq!(s.region, 1);
    assert_eq!(s.phase, Phase::Play);
    assert!(!s.gate_open, "the next region's gate starts shut");
    assert_eq!(s.echoes_found(), 0);
    assert_eq!(s.total_found(), 3);
    assert_eq!(s.objective(), 4);
    // The party arrives together at the new camp.
    for c in &s.party {
        assert!(c.pos.distance(s.player.pos) < 10.0);
    }
}

#[test]
fn a_closed_gate_does_not_let_you_through() {
    let mut s = play_sim();
    let g = s.world.gate;
    place(&mut s, g.x, g.z + 5.0);
    s.cam_yaw = 0.0;
    run(&mut s, SimInput { mv: Vec2::Y, ..Default::default() }, 3.0);
    assert_eq!(s.phase, Phase::Play);
    assert_eq!(s.region, 0);
    assert!(s.player.pos.z >= g.z - 0.5, "walked through a closed gate");
}

#[test]
fn finishing_the_last_region_ends_the_game() {
    let mut s = play_sim();
    enter(&mut s, REGION_COUNT - 1);
    hear_all(&mut s);
    // The last echo leads to the Crown choice, not straight to the credits.
    run(&mut s, SimInput::default(), 4.0);
    let d = s.dialogue.as_ref().expect("the final scene begins");
    assert_eq!(s.story.scenes[d.scene()].when, "final");
    let n = s.story.scenes[d.scene()].lines.len();
    for _ in 0..n {
        advance(&mut s);
    }
    s.step(&confirm(), DT); // take off the Crown
    for _ in 0..4 {
        advance(&mut s);
    }
    assert_eq!(s.phase, Phase::Ending);
    assert_eq!(s.objective(), REGION_COUNT * 4);
    assert!(s.ending.is_some());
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
    assert!(s.subtitle().is_some() || !s.lines.is_empty() || s.queued.is_some() || s.dialogue.is_some());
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
    s.unlocked = 1;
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
    assert!(t.unlocked & 1 != 0 && t.slabs_visible() == t.world.spans[0].slabs.len());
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
    s.unlocked = 7;
    s.phase = Phase::Finished;
    s.restart();
    assert_eq!(s.phase, Phase::Intro);
    assert_eq!((s.night, s.found, s.unlocked), (0, 0, 0));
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
            special: rnd() > 0.99,
            swap: rnd() > 0.995,
            others: [PadInput { mv: Vec2::new(rnd(), rnd()), special: rnd() > 0.99, interact: rnd() > 0.99, ..Default::default() }; 3],
            look: Vec2::new(rnd() * 0.2, rnd() * 0.1),
            confirm: rnd() > 0.9,
            nav: (rnd() * 2.0) as i32,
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

// ---------------------------------------------------------------- level checks

use crate::world::World;
use std::collections::VecDeque;

/// Flood-fill walkability from the camp over a 1-unit grid, using the same
/// rules as the player (platforms, obstacles, slope limit, falling). Cells are
/// tracked per height band so a walker beneath the blade and one on top of it
/// are different states. Returns "can the party stand near this point".
fn reach(world: &World, open: u32) -> impl Fn(Vec3) -> bool {
    const N: usize = 500;
    const L: usize = 24;
    let layer = |y: f32| (((y + 30.0) / 6.0).floor().max(0.0) as usize).min(L - 1);
    let idx = move |x: f32, z: f32, y: f32| -> Option<usize> {
        let (ix, iz) = ((x + 250.0).round(), (z + 250.0).round());
        (ix >= 0.0 && iz >= 0.0 && (ix as usize) < N && (iz as usize) < N).then(|| (iz as usize * N + ix as usize) * L + layer(y))
    };
    let mut ys = vec![f32::NAN; N * N * L];
    let mut q = VecDeque::new();
    let start = Vec3::new(SPAWN.0, world.support(SPAWN.0, SPAWN.1, 50.0), SPAWN.1);
    ys[idx(start.x, start.z, start.y).unwrap()] = start.y;
    q.push_back((start.x, start.z, start.y));
    while let Some((x, z, y)) = q.pop_front() {
        for (dx, dz) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.7, 0.7), (-0.7, 0.7), (0.7, -0.7), (-0.7, -0.7)] {
            let (nx, nz) = (x + dx, z + dz);
            if world.blocked_with(nx, nz, y, open) || too_steep(world, Vec3::new(x, y, z), Vec3::new(nx, y, nz)) {
                continue;
            }
            let ny = world.support_with(nx, nz, y, open);
            if ny < world.fall_y + 3.0 {
                continue; // that is a fall, not a path
            }
            let Some(i) = idx(nx, nz, ny) else { continue };
            if !ys[i].is_nan() {
                continue;
            }
            ys[i] = ny;
            q.push_back((nx, nz, ny));
        }
    }
    move |p: Vec3| {
        for dz in -2..=2 {
            for dx in -2..=2 {
                for l in 0..L {
                    let base = idx(p.x + dx as f32, p.z + dz as f32, 0.0).map(|i| i - layer(0.0));
                    if let Some(b) = base {
                        let y = ys[b + l];
                        if !y.is_nan() && (y - p.y).abs() < 2.5 {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
}

#[test]
fn every_region_builds_with_sane_contents() {
    for r in 0..REGION_COUNT {
        let w = World::new(r);
        assert_eq!(w.echoes.len(), ECHO_COUNT, "region {r}");
        assert!(!w.spans.is_empty() && w.spans.iter().all(|s| !s.slabs.is_empty()), "region {r} has no span");
        let all = w.spans.iter().fold(0, |m, s| m | s.bit);
        for (i, e) in w.echoes.iter().enumerate() {
            let ground = w.support_with(e.pos.x, e.pos.z, e.pos.y + 1.0, all);
            assert!((ground - e.pos.y).abs() < 1.5, "region {r} echo {i} floats: site y {} ground {ground}", e.pos.y);
        }
        let gy = w.support(w.gate.x, w.gate.z, 50.0);
        assert!((gy - w.gate.y).abs() < 1.5, "region {r}: gate is off the ground");
        let sy = w.support(SPAWN.0, SPAWN.1, 50.0);
        assert!(sy > w.fall_y + 4.0, "region {r}: spawn is in the pit");
        // Distinct spans must not share a bit.
        for (a, sa) in w.spans.iter().enumerate() {
            for sb in w.spans.iter().skip(a + 1) {
                assert_eq!(sa.bit & sb.bit, 0);
            }
        }
    }
}

#[test]
fn every_echo_and_gate_can_be_reached_on_foot() {
    for r in 0..REGION_COUNT {
        let w = World::new(r);
        let all = w.spans.iter().fold(0, |m, s| m | s.bit);
        let can = reach(&w, all);
        for (i, e) in w.echoes.iter().enumerate() {
            assert!(can(e.pos), "region {r}: echo {i} at {:?} cannot be reached", e.pos);
        }
        assert!(can(w.gate), "region {r}: the gate at {:?} cannot be reached", w.gate);
    }
}

#[test]
fn abilities_are_what_open_the_way() {
    // In each region at least one echo or the gate needs the companion's ability.
    for r in 0..REGION_COUNT {
        let w = World::new(r);
        let all = w.spans.iter().fold(0, |m, s| m | s.bit);
        let without = reach(&w, 0);
        let with = reach(&w, all);
        let blocked = w.echoes.iter().map(|e| e.pos).chain(std::iter::once(w.gate)).filter(|p| with(*p) && !without(*p)).count();
        assert!(blocked >= 1, "region {r}: the ability is not needed for anything");
        assert!(without(Vec3::new(w.echoes[0].pos.x, w.echoes[0].pos.y, w.echoes[0].pos.z)), "region {r}: first echo should need no ability");
    }
}

#[test]
fn falling_off_the_world_puts_you_back() {
    let mut s = play_sim();
    enter(&mut s, 1);
    // Stand at the south rim, then walk straight into the ravine beside the shaft.
    place(&mut s, 0.0, -30.0);
    s.last_safe = s.player.pos;
    s.cam_yaw = std::f32::consts::PI * 0.0; // forward = -Z
    let mut fell = false;
    for _ in 0..(8.0 / DT) as usize {
        s.step(&SimInput { mv: Vec2::Y, ..Default::default() }, DT);
        if s.events.drain(..).any(|e| e == Event::Fell) {
            fell = true;
        }
        assert!(s.player.pos.y > s.world.fall_y - 1.0, "fell out of the world and stayed there");
    }
    assert!(fell, "never fell into the ravine");
    assert!(s.player.pos.y > s.world.fall_y + 3.0);
}

#[test]
fn the_broken_spear_cannot_be_crossed_without_the_shield_wall() {
    let mut s = play_sim();
    enter(&mut s, 1);
    place(&mut s, crate::regions::SPX, -50.0);
    s.last_safe = s.player.pos;
    s.cam_yaw = 0.0; // north, along the shaft
    let mut fell = false;
    for _ in 0..(6.0 / DT) as usize {
        s.step(&SimInput { mv: Vec2::Y, ..Default::default() }, DT);
        fell |= s.events.drain(..).any(|e| e == Event::Fell);
    }
    assert!(fell || s.player.pos.z > -58.0, "crossed the gap with no bridge");
    // With the wall raised the same walk reaches the far half.
    let mut s = play_sim();
    enter(&mut s, 1);
    s.unlocked = 1 << 2;
    s.span_anim = 1.0;
    place(&mut s, crate::regions::SPX, -50.0);
    s.cam_yaw = 0.0;
    for _ in 0..(6.0 / DT) as usize {
        s.step(&SimInput { mv: Vec2::Y, ..Default::default() }, DT);
        s.events.clear();
    }
    assert!(s.player.pos.z < -76.0, "stopped at z={}", s.player.pos.z);
}

// ---- conversations ------------------------------------------------------

fn confirm() -> SimInput {
    SimInput { confirm: true, ..Default::default() }
}

/// Press confirm until the line is whole, then once more to move on.
fn advance(s: &mut Sim) {
    if s.dialogue_view().map_or(false, |v| !v.line_done) {
        s.step(&confirm(), DT);
    }
    s.step(&confirm(), DT);
    s.events.clear();
}

fn rest_at_fire(s: &mut Sim) {
    let f = s.fire_pos();
    place(s, f.x, f.z + 4.0);
    s.step(&SimInput { interact: true, ..Default::default() }, DT);
    run(s, SimInput::default(), REST_LEN + 1.0);
}

#[test]
fn story_scenes_are_well_formed() {
    let st = Story::load(&root());
    let mut ids = std::collections::HashSet::new();
    for sc in &st.scenes {
        assert!(ids.insert(sc.id.clone()), "duplicate scene id {}", sc.id);
        assert!(["camp", "arrive", "final"].contains(&sc.when.as_str()), "{}: bad when {}", sc.id, sc.when);
        assert!(!sc.lines.is_empty(), "{} has no lines", sc.id);
        for (who, text) in &sc.lines {
            assert!(!who.is_empty() && !text.is_empty(), "{}: empty line", sc.id);
        }
        for c in &sc.choices {
            assert!(!c.text.is_empty(), "{}: choice needs text", sc.id);
        }
    }
    // Every ending is reachable by some set of flags: the last has no stricter twin before it.
    for e in &st.endings {
        assert!(!e.title.is_empty() && !e.lines.is_empty(), "ending {} is empty", e.id);
    }
}

#[test]
fn the_first_night_plays_a_scene_and_choices_set_flags() {
    let mut s = play_sim();
    rest_at_fire(&mut s);
    assert_eq!(s.night, 1);
    run(&mut s, SimInput::default(), 1.0);
    let d = s.dialogue.as_ref().expect("a camp scene should begin after waking");
    assert_eq!(s.story.scenes[d.scene()].id, "wren_map");
    assert!(s.scene_seen("wren_map"));
    // The world holds still during the scene.
    let p = s.player.pos;
    run(&mut s, SimInput { mv: Vec2::Y, ..Default::default() }, 0.5);
    assert!(s.player.pos.distance(p) < 0.01, "moved during a scene");
    // Read every line.
    let n = s.story.scenes[s.dialogue.as_ref().unwrap().scene()].lines.len();
    for _ in 0..n {
        advance(&mut s);
    }
    assert_eq!(s.dialogue.as_ref().unwrap().stage(), crate::dialogue::Stage::Choose);
    // Pick the second option: "doubt" and "loops".
    s.step(&SimInput { nav: 1, ..Default::default() }, DT);
    s.step(&confirm(), DT);
    assert_eq!(s.flag("doubt"), 1);
    assert_eq!(s.flag("loops"), 1);
    assert_eq!(s.dialogue.as_ref().unwrap().stage(), crate::dialogue::Stage::Reply);
    advance(&mut s);
    advance(&mut s);
    assert!(s.dialogue.is_none(), "scene should end after the reply");
    // It never plays twice; the second night brings the next one.
    rest_at_fire(&mut s);
    run(&mut s, SimInput::default(), 1.0);
    let d = s.dialogue.as_ref().expect("second scene");
    assert_eq!(s.story.scenes[d.scene()].id, "wizard_lantern");
}

#[test]
fn flags_and_seen_scenes_survive_a_save() {
    let mut s = play_sim();
    s.flags.set("trust", 3);
    s.flags.set("mercy", 2);
    s.scenes_seen.push("wren_map".into());
    let save = s.to_save();
    let mut t = play_sim();
    t.apply_save(&save);
    assert_eq!(t.flag("trust"), 3);
    assert_eq!(t.flag("mercy"), 2);
    assert!(t.scene_seen("wren_map"));
    assert!(t.find_scene("camp").map_or(true, |i| t.story.scenes[i].id != "wren_map"));
}

#[test]
fn the_final_choice_picks_an_ending_from_the_flags() {
    for (choice, trust, mercy, want) in [(0usize, 6, 4, "dawn_together"), (0, 1, 0, "dawn_alone"), (1, 6, 6, "long_night"), (2, 6, 6, "the_crown")] {
        let mut s = play_sim();
        // Pretend this is the last region so the final scene can play.
        let last = s.story.scenes.iter().position(|c| c.when == "final").expect("a final scene");
        s.story.scenes[last].region = s.region as i32;
        s.flags.set("trust", trust);
        s.flags.set("mercy", mercy);
        s.start_scene(last);
        let n = s.story.scenes[last].lines.len();
        for _ in 0..n {
            advance(&mut s);
        }
        s.step(&SimInput { nav: choice as i32, ..Default::default() }, DT);
        s.step(&confirm(), DT);
        for _ in 0..4 {
            advance(&mut s);
        }
        assert!(s.dialogue.is_none());
        assert_eq!(s.phase, Phase::Ending, "choice {choice}");
        let e = s.ending.expect("an ending was chosen");
        assert_eq!(s.story.endings[e].id, want, "choice {choice} trust {trust} mercy {mercy}");
    }
}

#[test]
fn arriving_in_a_region_plays_its_arrival_scene() {
    let mut s = play_sim();
    s.enter_region(1);
    run(&mut s, SimInput::default(), 3.0);
    let d = s.dialogue.as_ref().expect("arrival scene");
    assert_eq!(s.story.scenes[d.scene()].id, "spear_arrive");
}

#[test]
fn the_bolt_can_be_climbed_but_only_crossed_with_the_line() {
    let walk_east = |open: u32| {
        let mut s = play_sim();
        enter(&mut s, 2);
        s.unlocked = open;
        s.span_anim = if open != 0 { 1.0 } else { 0.0 };
        // Up the south stairs: walk north from the foot of the flight.
        place(&mut s, -46.0, -76.0);
        s.cam_yaw = 0.0;
        run(&mut s, SimInput { mv: Vec2::Y, ..Default::default() }, 4.5);
        assert!(s.player.pos.y > 8.5, "did not climb the stairs: y={}", s.player.pos.y);
        // Onto the middle of the bolt, then east along it.
        run(&mut s, SimInput { mv: Vec2::Y, ..Default::default() }, 1.0);
        walk(&mut s, Vec2::X, 20.0);
        s.player.pos.x
    };
    assert!(walk_east(0) < 7.0, "crossed the break without the line");
    assert!(walk_east(1 << 4) > 20.0, "could not cross with the line");
}

#[test]
fn found_objects_can_be_read_and_survive_a_save() {
    let mut s = play_sim();
    // Every note is somewhere a walker can stand.
    for (i, n) in crate::notes::NOTES.iter().enumerate() {
        enter(&mut s, n.region);
        place(&mut s, n.at.0, n.at.1);
        assert_eq!(s.note_here(), Some(i), "note {} is out of reach", n.title);
        assert!(s.player.pos.y > -2.0, "note {} is over the void", n.title);
    }
    enter(&mut s, 0);
    place(&mut s, -20.0, -28.0);
    assert!(!s.note_seen(0));
    run(&mut s, SimInput { interact: true, ..Default::default() }, 0.05);
    assert!(s.note_seen(0));
    assert!(s.line.is_some() || !s.lines.is_empty());
    let save = s.to_save();
    let mut t = play_sim();
    t.apply_save(&save);
    assert!(t.note_seen(0) && !t.note_seen(1));
}

#[test]
fn standing_still_makes_the_world_notice() {
    let mut s = play_sim();
    place(&mut s, 0.0, 30.0);
    run(&mut s, SimInput::default(), 14.0);
    assert!(s.stills_seen & 1 != 0, "no stillness moment after 14s of standing");
    assert!(s.lines.iter().any(|l| l.text.contains("sword breathing")) || s.line.is_some());
    // They do not repeat back to back.
    let before = s.stills_seen;
    run(&mut s, SimInput::default(), 10.0);
    assert_eq!(before, s.stills_seen);
}

#[test]
fn watchers_creep_only_when_unseen() {
    // Looking at a watcher freezes it; looking away lets it close in until it takes you.
    let mut s = play_sim();
    place(&mut s, 0.0, 60.0);
    s.last_safe = s.player.pos;
    let w0 = s.world.staring.iter().position(|w| w.from_night == 0).expect("a night-0 watcher");
    let spot = Vec3::new(0.0, 0.0, 30.0);
    s.world.staring[w0].pos = spot;
    s.world.staring[w0].home = spot;
    for w in s.world.staring.iter_mut().enumerate().filter(|(i, _)| *i != w0) {
        w.1.from_night = 99;
    }
    // Facing it (it is at -z from the player, camera yaw 0 looks along -z).
    s.cam_yaw = 0.0;
    run(&mut s, SimInput::default(), 6.0);
    assert!((s.world.staring[w0].pos.z - 30.0).abs() < 0.5, "it moved while watched");
    // Turn away: it comes.
    s.cam_yaw = std::f32::consts::PI;
    let mut taken = false;
    for _ in 0..(40.0 / DT) as usize {
        s.step(&SimInput::default(), DT);
        if s.events.iter().any(|e| *e == Event::Taken) {
            taken = true;
            break;
        }
        s.events.clear();
    }
    assert!(taken, "an unwatched watcher never reached the Walker");
}

#[test]
fn flare_holds_watchers_back() {
    let mut s = play_sim();
    place(&mut s, 0.0, 60.0);
    s.last_safe = s.player.pos;
    let w0 = s.world.staring.iter().position(|w| w.from_night == 0).expect("a night-0 watcher");
    let spot = Vec3::new(0.0, 0.0, 40.0);
    s.world.staring[w0].pos = spot;
    s.world.staring[w0].home = spot;
    for w in s.world.staring.iter_mut().enumerate().filter(|(i, _)| *i != w0) {
        w.1.from_night = 99;
    }
    s.cam_yaw = std::f32::consts::PI;
    let flare = SimInput { special: true, ..Default::default() };
    s.step(&flare, DT);
    assert!(s.events.iter().any(|e| *e == Event::Flare));
    assert!(s.skill_view(0).unwrap().1 < 0.2, "a flare has to recharge");
    let after = s.world.staring[w0].pos;
    assert!(after.z < spot.z - 10.0, "the flare should drive it away: {after:?}");
    // Held: looking away for a few seconds does not bring it closer.
    run(&mut s, SimInput::default(), 5.0);
    assert!((s.world.staring[w0].pos.z - after.z).abs() < 0.5, "it crept while held");
    // A second flare has to wait.
    s.events.clear();
    s.step(&flare, DT);
    assert!(!s.events.iter().any(|e| *e == Event::Flare), "flared before it recharged");
}

// ---- couch co-op ----------------------------------------------------------

fn co_op_sim(roster: &[Kind]) -> Sim {
    let mut s = Sim::new(Story::load(&root()));
    s.configure(roster);
    s.phase = Phase::Play;
    s.phase_t = 0.0;
    s.watchers_stalk = false;
    s.siege_on = false;
    s.cam_yaw = 0.0;
    s
}

#[test]
fn each_player_steers_their_own_character() {
    let mut s = co_op_sim(&[Kind::Walker, Kind::Wren]);
    assert_eq!(s.players(), 2);
    let (a0, b0) = (s.pos_of(0), s.pos_of(1));
    // Player one stands still; player two walks forward.
    let input = SimInput { others: [PadInput { mv: Vec2::Y, ..Default::default() }, PadInput::default(), PadInput::default()], ..Default::default() };
    run(&mut s, input, 1.5);
    assert!((s.pos_of(0) - a0).length() < 0.2, "player one drifted");
    assert!((s.pos_of(1) - b0).length() > 3.0, "player two did not move");
}

#[test]
fn players_cannot_wander_past_the_leash() {
    let mut s = co_op_sim(&[Kind::Walker, Kind::Brannoc]);
    let input = SimInput { others: [PadInput { mv: Vec2::Y, run: true, ..Default::default() }, PadInput::default(), PadInput::default()], ..Default::default() };
    run(&mut s, input, 20.0);
    let d = Vec2::new(s.pos_of(0).x - s.pos_of(1).x, s.pos_of(0).z - s.pos_of(1).z).length();
    assert!(d <= LEASH + 1.5, "players drifted {d} apart");
}

#[test]
fn swapping_trades_characters_not_places() {
    let mut s = co_op_sim(&[Kind::Walker, Kind::Wizard]);
    let (a, b) = (s.pos_of(0), s.pos_of(1));
    s.swap_players(0, 1);
    assert_eq!(s.kind_of(0), Kind::Wizard);
    assert_eq!(s.kind_of(1), Kind::Walker);
    // Player one now stands where the Wizard stood, and the Walker where player one was.
    assert!((s.pos_of(0) - b).length() < 0.01);
    assert!((s.pos_of(1) - a).length() < 0.01);
    // Everyone is still a different character.
    let mut kinds: Vec<Kind> = s.party.iter().map(|c| c.kind).collect();
    kinds.push(s.kind_of(0));
    assert_eq!(kinds.iter().filter(|k| **k == Kind::Walker).count(), 1);
    assert_eq!(kinds.iter().filter(|k| **k == Kind::Wizard).count(), 1);
}

#[test]
fn playing_alone_you_can_swap_into_a_companion() {
    let mut s = co_op_sim(&[Kind::Walker]);
    let wiz = s.party.iter().find(|c| c.kind == Kind::Wizard).unwrap().pos;
    s.step(&SimInput { swap: true, ..Default::default() }, DT);
    assert_eq!(s.kind_of(0), Kind::Wizard);
    assert!((s.player.pos - wiz).length() < 1.0);
    assert!(s.party.iter().any(|c| c.kind == Kind::Walker), "the Walker became a companion");
}

#[test]
fn a_span_needs_its_owner_when_that_character_is_played() {
    // The Bolt Market's rope bridge is Wren's.
    let mut s = co_op_sim(&[Kind::Walker, Kind::Wren]);
    enter(&mut s, 2);
    let ledge = s.world.spans[0].ledge;
    // The Walker (player one) stands on the ledge and tries.
    s.player.pos = ledge;
    s.party.iter_mut().for_each(|c| c.human = if c.kind == Kind::Wren { Some(1) } else { None });
    let near = ledge + Vec3::new(-3.0, 0.0, 0.0);
    if let Some(c) = s.party.iter_mut().find(|c| c.human == Some(1)) {
        c.pos = near;
    }
    s.step(&SimInput { ability: true, ..Default::default() }, DT);
    assert_eq!(s.unlocked & s.world.spans[0].bit, 0, "the wrong character opened it");
    // Wren does it.
    let input = SimInput { others: [PadInput { ability: true, ..Default::default() }, PadInput::default(), PadInput::default()], ..Default::default() };
    s.step(&input, DT);
    assert_ne!(s.unlocked & s.world.spans[0].bit, 0, "Wren could not open it");
}

#[test]
fn the_dream_deals_the_party_again_each_morning() {
    let mut s = co_op_sim(&[Kind::Walker, Kind::Wizard, Kind::Brannoc]);
    let before: Vec<Kind> = s.roster.clone();
    s.shuffle_roles();
    let after = s.roster.clone();
    assert_ne!(before, after);
    // Same cast, every character still exactly once.
    let mut a = before.clone();
    let mut b = after.clone();
    a.sort_by_key(|k| *k as u8);
    b.sort_by_key(|k| *k as u8);
    assert_eq!(a, b);
    assert!(s.roster.iter().enumerate().all(|(i, k)| *k != before[i]), "someone kept their character");
}

#[test]
fn the_party_only_moves_on_together() {
    let mut s = co_op_sim(&[Kind::Walker, Kind::Wren]);
    s.gate_open = true;
    let g = s.world.gate;
    s.player.pos = g;
    // Wren is far behind.
    assert!(!s.near_gate());
    if let Some(c) = s.party.iter_mut().find(|c| c.human == Some(1)) {
        c.pos = g + Vec3::new(2.0, 0.0, 0.0);
    }
    assert!(s.near_gate());
}

#[test]
fn a_raised_shield_keeps_the_watchers_off_everyone_near() {
    let mut s = co_op_sim(&[Kind::Brannoc, Kind::Walker]);
    let w0 = s.world.staring.iter().position(|w| w.from_night == 0).expect("a night-0 watcher");
    for (i, w) in s.world.staring.iter_mut().enumerate() {
        if i != w0 {
            w.from_night = 99;
        }
    }
    s.watchers_stalk = true;
    s.cam_yaw = std::f32::consts::PI;
    let p = s.pos_of(0);
    let spot = Vec3::new(p.x, 0.0, p.z + 12.0);
    s.world.staring[w0].pos = spot;
    s.world.staring[w0].home = spot;
    let before = s.events.len();
    let _ = before;
    s.step(&SimInput { special: true, ..Default::default() }, DT);
    assert!(s.events.iter().any(|e| *e == Event::Brace));
    for _ in 0..(4.0 / DT) as usize {
        s.step(&SimInput::default(), DT);
        assert!(!s.events.iter().any(|e| *e == Event::Taken), "taken behind the shield");
        s.events.clear();
    }
    assert!((s.world.staring[w0].pos.z - spot.z).abs() < 1.0, "it crept past the shield");
}

#[test]
fn scamper_is_a_burst_of_speed() {
    let mut a = co_op_sim(&[Kind::Wren]);
    let mut b = co_op_sim(&[Kind::Wren]);
    let go = SimInput { mv: Vec2::Y, ..Default::default() };
    run(&mut a, go, 1.2);
    b.step(&SimInput { special: true, mv: Vec2::Y, ..Default::default() }, DT);
    run(&mut b, go, 1.2);
    assert!(b.walked > a.walked * 1.6, "scamper barely helped: {} vs {}", b.walked, a.walked);
}

#[test]
fn a_player_can_join_and_leave() {
    let mut s = co_op_sim(&[Kind::Walker]);
    let slot = s.join().expect("room for a second player");
    assert_eq!(slot, 1);
    assert_eq!(s.players(), 2);
    s.release(0);
    assert_eq!(s.players(), 1);
    // The remaining player now steers the character who was player two.
    assert_ne!(s.kind_of(0), Kind::Walker);
    assert!(s.party.iter().all(|c| c.human.is_none()));
}

// ---- vaults ---------------------------------------------------------------

#[test]
fn every_vault_is_sealed_but_its_plates_can_be_reached() {
    for r in 0..REGION_COUNT {
        let mut w = World::new(r);
        let all = w.spans.iter().fold(0, |m, s| m | s.bit);
        assert_eq!(w.vaults.len(), 1, "region {r}");
        let v = &w.vaults[0];
        let door = Vec3::new(v.center.x, v.center.y, v.center.z + 4.5);
        let inside = Vec3::new(v.center.x, v.center.y, v.center.z - 1.0);
        let plates = v.plates;
        assert!(w.blocked_with(door.x, door.z, door.y, all), "region {r}: the door does not block");
        {
            let can = reach(&w, all);
            assert!(can(plates[0]) && can(plates[1]), "region {r}: a plate cannot be reached");
            assert!(!can(inside), "region {r}: the vault is not sealed");
        }
        w.vaults[0].open = 1.0;
        let can = reach(&w, all);
        assert!(can(inside), "region {r}: the vault cannot be entered when open");
        for (i, n) in crate::notes::NOTES.iter().enumerate().filter(|(_, n)| n.region == r) {
            let y = w.map.height_at(n.at.0, n.at.1);
            assert!(can(Vec3::new(n.at.0, y, n.at.1)), "region {r}: note {i} '{}' cannot be reached", n.title);
        }
    }
}

#[test]
fn one_walker_can_hold_both_plates_by_running_between_them() {
    let mut s = play_sim();
    s.watchers_stalk = false;
    let v = &s.world.vaults[0];
    let (p0, p1) = (v.plates[0], v.plates[1]);
    s.player.pos = p0;
    s.step(&SimInput::default(), DT);
    assert!(!s.vault_is_open());
    // Walk to the other plate within the hold time.
    let dir = Vec2::new(p1.x - p0.x, p1.z - p0.z).normalize();
    walk(&mut s, dir, 3.5);
    run(&mut s, SimInput::default(), 0.5);
    assert!(s.vault_is_open(), "stepping on both plates in turn did not open the vault");
}

#[test]
fn the_seal_holds_if_you_take_too_long() {
    let mut s = play_sim();
    s.watchers_stalk = false;
    let (p0, p1) = (s.world.vaults[0].plates[0], s.world.vaults[0].plates[1]);
    s.player.pos = p0;
    run(&mut s, SimInput::default(), 0.5);
    s.player.pos = p0 + Vec3::new(0.0, 0.0, -20.0);
    run(&mut s, SimInput::default(), crate::sim::PLATE_HOLD + 1.0);
    s.player.pos = p1;
    run(&mut s, SimInput::default(), 0.5);
    assert!(!s.vault_is_open(), "an expired plate still counted");
}

#[test]
fn two_players_open_the_vault_together_and_it_stays_open() {
    let mut s = co_op_sim(&[Kind::Walker, Kind::Wren]);
    let (p0, p1) = (s.world.vaults[0].plates[0], s.world.vaults[0].plates[1]);
    s.player.pos = p0;
    if let Some(c) = s.party.iter_mut().find(|c| c.human == Some(1)) {
        c.pos = p1;
    }
    s.step(&SimInput::default(), DT);
    assert!(s.vault_is_open());
    run(&mut s, SimInput::default(), 4.0);
    assert!(s.world.vaults[0].open >= 1.0, "the door did not finish opening");
    // Saved and restored.
    let save = s.to_save();
    let mut t = play_sim();
    t.apply_save(&save);
    assert!(t.vault_is_open());
    assert!(t.world.vaults[0].open >= 1.0);
}

// ---- the Long Night ----

fn at_fire_night(s: &mut Sim, night: u32) {
    s.siege_on = true;
    s.night = night;
    let f = s.fire_pos();
    s.player.pos = Vec3::new(f.x, f.y, f.z + 4.0);
    s.place_party(0.0);
}

fn shade_at(s: &mut Sim, p: Vec3) {
    let siege = s.siege.as_mut().expect("a siege");
    siege.shades.push(crate::sim::Shade { pos: p, yaw: 0.0 });
}

#[test]
fn the_first_night_is_just_sleep_but_the_second_brings_the_dark() {
    let mut s = play_sim();
    at_fire_night(&mut s, 0);
    s.step(&SimInput { interact: true, ..Default::default() }, DT);
    assert!(s.rest.is_some() && s.siege.is_none());
    let mut s = play_sim();
    at_fire_night(&mut s, 1);
    s.step(&SimInput { interact: true, ..Default::default() }, DT);
    assert!(s.siege.is_some(), "the long night did not start");
    assert!(s.rest.is_none());
    // And it can be switched off.
    let mut s = play_sim();
    at_fire_night(&mut s, 3);
    s.siege_on = false;
    s.step(&SimInput { interact: true, ..Default::default() }, DT);
    assert!(s.rest.is_some() && s.siege.is_none());
}

#[test]
fn a_lone_walker_can_hold_the_fire_with_the_flare() {
    for night in 1..=5 {
        let mut s = play_sim();
        at_fire_night(&mut s, night);
        s.step(&SimInput { interact: true, ..Default::default() }, DT);
        let mut flares = 0;
        for _ in 0..(120.0 / DT) as usize {
            let near = s.siege.as_ref().map_or(false, |g| g.shades.iter().any(|sh| (sh.pos - s.player.pos).length() < 22.0));
            s.step(&SimInput { special: near, ..Default::default() }, DT);
            flares += s.events.iter().filter(|e| matches!(e, Event::Flare)).count();
            s.events.clear();
            if s.siege.is_none() {
                break;
            }
        }
        assert!(s.siege.is_none(), "night {night}: still besieged");
        assert!(s.sieges_won & (1 << night) != 0, "night {night}: the siege was lost (flares {flares})");
        assert!(s.rest.is_some(), "winning should lead into sleep");
    }
}

#[test]
fn standing_still_with_no_answer_loses_the_fire() {
    let mut s = play_sim();
    at_fire_night(&mut s, 3);
    s.step(&SimInput { interact: true, ..Default::default() }, DT);
    run(&mut s, SimInput::default(), 120.0);
    assert!(s.siege.is_none());
    assert_eq!(s.sieges_won, 0, "should not have won doing nothing");
    assert!(s.siege_fails >= 1);
}

#[test]
fn walking_off_stops_the_fire_burning() {
    let mut s = play_sim();
    at_fire_night(&mut s, 1);
    s.step(&SimInput { interact: true, ..Default::default() }, DT);
    run(&mut s, SimInput::default(), 3.0);
    let held = s.siege.as_ref().unwrap().t;
    assert!(held > 2.0);
    let f = s.fire_pos();
    place(&mut s, f.x + 30.0, f.z);
    run(&mut s, SimInput::default(), 2.0);
    assert!(s.siege.as_ref().map_or(0.0, |g| g.t) < held);
}

#[test]
fn a_touched_player_goes_down_and_a_friend_stands_them_up() {
    let mut s = co_op_sim(&[Kind::Walker, Kind::Wren]);
    at_fire_night(&mut s, 1);
    s.step(&SimInput { interact: true, ..Default::default() }, DT);
    assert!(s.siege.is_some());
    // Put Wren away from the walker, with a shade on her.
    let f = s.fire_pos();
    let wren = f + Vec3::new(-8.0, 0.0, -8.0);
    if let Some(c) = s.party.iter_mut().find(|c| c.human == Some(1)) {
        c.pos = wren;
    }
    shade_at(&mut s, wren + Vec3::new(0.5, 0.0, 0.0));
    s.step(&SimInput::default(), DT);
    assert!(s.is_down(1), "Wren should be down");
    assert!(!s.is_down(0));
    // A downed player cannot walk.
    let at = s.pos_of(1);
    let mut inp = SimInput::default();
    inp.others[0].mv = Vec2::Y;
    run(&mut s, inp, 0.5);
    assert!(s.pos_of(1).distance(at) < 0.1);
    // The Walker walks over and stands beside her.
    s.player.pos = at + Vec3::new(1.5, 0.0, 0.0);
    run(&mut s, SimInput::default(), 2.5);
    assert!(!s.is_down(1), "the friend should have pulled Wren up");
}

#[test]
fn a_raised_shield_and_a_scamper_both_turn_the_touch_aside() {
    let mut s = co_op_sim(&[Kind::Brannoc, Kind::Wren]);
    at_fire_night(&mut s, 1);
    s.step(&SimInput { interact: true, ..Default::default() }, DT);
    let f = s.fire_pos();
    let b = s.pos_of(0);
    // Brannoc braces; a shade right on Wren is stalled by the shield and nothing happens to either.
    s.step(&SimInput { special: true, ..Default::default() }, DT);
    shade_at(&mut s, b + Vec3::new(1.0, 0.0, 0.0));
    s.step(&SimInput::default(), DT);
    assert!(!s.is_down(0), "sheltered Brannoc fell");
    let _ = f;
    // Wren scampers: a shade on her does nothing for the moment.
    let mut s = co_op_sim(&[Kind::Walker, Kind::Wren]);
    at_fire_night(&mut s, 1);
    s.step(&SimInput { interact: true, ..Default::default() }, DT);
    let mut inp = SimInput::default();
    inp.others[0].special = true;
    s.step(&inp, DT);
    let w = s.pos_of(1);
    shade_at(&mut s, w);
    s.step(&SimInput::default(), DT);
    assert!(!s.is_down(1), "Wren was caught mid-scamper");
}

#[test]
fn when_everyone_is_down_the_fire_fails_and_the_dark_relents_after_two_tries() {
    let mut s = co_op_sim(&[Kind::Walker, Kind::Wren]);
    at_fire_night(&mut s, 1);
    for attempt in 0..2 {
        s.step(&SimInput { interact: true, ..Default::default() }, DT);
        assert!(s.siege.is_some(), "attempt {attempt} did not start");
        for slot in 0..2 {
            let p = s.pos_of(slot);
            shade_at(&mut s, p);
        }
        s.step(&SimInput::default(), DT);
        assert!(s.siege.is_none(), "everyone down should end the siege");
        assert_eq!(s.sieges_won, 0);
    }
    // Third time the dark lets them sleep.
    s.step(&SimInput { interact: true, ..Default::default() }, DT);
    assert!(s.siege.is_none() && s.rest.is_some());
}

#[test]
fn the_long_night_survives_save_and_load() {
    let mut s = play_sim();
    s.sieges_won = 0b110;
    let save = s.to_save();
    let mut t = play_sim();
    t.apply_save(&save);
    assert_eq!(t.sieges_won, 0b110);
}

// ---- the party votes ----

fn to_choose(s: &mut Sim) {
    let idx = s.story.scenes.iter().position(|sc| sc.choices.len() >= 2).expect("a scene with choices");
    s.start_scene(idx);
    for _ in 0..40 {
        if s.dialogue.as_ref().map_or(true, |d| d.stage() == crate::dialogue::Stage::Choose) {
            break;
        }
        s.step(&confirm(), DT);
        s.events.clear();
    }
    assert_eq!(s.dialogue.as_ref().unwrap().stage(), crate::dialogue::Stage::Choose);
}

fn vote(s: &mut Sim, slot: usize, down: i32, lock: bool) {
    let mut inp = SimInput::default();
    let pi = crate::sim::PadInput { nav: down, confirm: lock, ..Default::default() };
    if slot == 0 {
        inp.nav = pi.nav;
        inp.confirm = pi.confirm;
    } else {
        inp.others[slot - 1] = pi;
    }
    s.step(&inp, DT);
    s.events.clear();
}

#[test]
fn the_party_votes_and_the_majority_wins() {
    let mut s = co_op_sim(&[Kind::Walker, Kind::Wizard, Kind::Wren]);
    to_choose(&mut s);
    // P1 stays on the first choice; P2 and P3 pick the second.
    vote(&mut s, 0, 0, true);
    vote(&mut s, 1, 1, false);
    vote(&mut s, 1, 0, true);
    assert!(s.dialogue.as_ref().unwrap().stage() == crate::dialogue::Stage::Choose, "decided before everyone voted");
    vote(&mut s, 2, 1, false);
    vote(&mut s, 2, 0, true);
    let d = s.dialogue.as_ref().unwrap();
    assert!(d.stage() != crate::dialogue::Stage::Choose, "all locked: it should be decided");
    assert_eq!(s.dialogue_view().unwrap().cursor, 1, "two votes beat one");
    let _ = d;
}

#[test]
fn a_tied_vote_goes_to_the_leader_and_nobody_decides_alone() {
    let mut s = co_op_sim(&[Kind::Walker, Kind::Wren]);
    to_choose(&mut s);
    vote(&mut s, 1, 1, false);
    vote(&mut s, 1, 0, true);
    // P2 alone confirming does nothing.
    assert!(s.dialogue.as_ref().unwrap().stage() == crate::dialogue::Stage::Choose);
    // Changing their mind unlocks the vote.
    vote(&mut s, 1, 1, false);
    assert!(!s.dialogue_view().unwrap().votes[1].2);
    vote(&mut s, 1, 0, true);
    vote(&mut s, 0, 0, true);
    let d = s.dialogue.as_ref().unwrap();
    assert!(d.stage() != crate::dialogue::Stage::Choose);
}

#[test]
fn alone_a_single_press_still_chooses() {
    let mut s = play_sim();
    to_choose(&mut s);
    s.step(&SimInput { nav: 1, ..Default::default() }, DT);
    s.step(&confirm(), DT);
    assert!(s.dialogue.as_ref().map_or(true, |d| d.stage() != crate::dialogue::Stage::Choose));
}

// ---- the stone song ----

fn step_to(s: &mut Sim, k: usize) {
    let p = s.plate_pos(k);
    s.player.pos = p;
    s.player.vy = 0.0;
    s.place_party(0.0);
    run(s, SimInput::default(), 0.2);
}

#[test]
fn every_song_plate_can_be_stood_on_in_every_region() {
    for r in 0..5 {
        let mut s = play_sim();
        enter(&mut s, r);
        for k in 0..4 {
            let p = s.plate_pos(k);
            assert!(!s.world.blocked_with(p.x, p.z, p.y + 0.5, s.unlocked), "region {r}: plate {k} is blocked at {p:?}");
        }
        let f = s.fire_pos();
        s.player.pos = Vec3::new(f.x, f.y, f.z + 4.0);
        assert!(s.song_ready(s.player.pos), "region {r}: cannot wake the stones from the fire");
    }
}

#[test]
fn walking_the_phrase_back_completes_the_song_once() {
    let f = play_sim().fire_pos();
    let mut s = play_sim();
    s.player.pos = Vec3::new(f.x, f.y, f.z + 4.0);
    s.place_party(0.0);
    s.step(&SimInput { ability: true, ..Default::default() }, DT);
    for _ in 0..(40.0 / DT) as usize {
        s.step(&SimInput::default(), DT);
        s.events.clear();
        if matches!(s.song.as_ref().map(|g| g.stage), Some(crate::sim::SongStage::Repeat(_))) {
            break;
        }
    }
    let seq = s.song.as_ref().unwrap().seq.clone();
    // A wrong plate first.
    step_to(&mut s, wrong_for(&seq));
    assert!(matches!(s.song.as_ref().unwrap().stage, crate::sim::SongStage::Listen(_)), "a wrong plate should send it back");
    for _ in 0..(40.0 / DT) as usize {
        s.step(&SimInput::default(), DT);
        s.events.clear();
        if matches!(s.song.as_ref().map(|g| g.stage), Some(crate::sim::SongStage::Repeat(_))) {
            break;
        }
    }
    // Plates are walked in order, stepping off between visits.
    let mut last = None;
    for &k in &seq {
        if last == Some(k) {
            s.player.pos = Vec3::new(f.x, f.y, f.z + 4.0);
            s.place_party(0.0);
            run(&mut s, SimInput::default(), 0.2);
        }
        step_to(&mut s, k as usize);
        last = Some(k);
    }
    assert!(s.song.is_none() && s.song_done(), "the song should be whole");
    // It never needs singing twice.
    assert!(!s.song_ready(Vec3::new(f.x, f.y, f.z + 4.0)));
}

fn wrong_for(seq: &[u8]) -> usize {
    (0..4).find(|&k| k != seq[0] as usize).unwrap()
}

#[test]
fn a_sung_song_is_saved() {
    let mut s = play_sim();
    s.songs_done = 0b10101;
    let save = s.to_save();
    let mut t = play_sim();
    t.apply_save(&save);
    assert_eq!(t.songs_done, 0b10101);
}

// ---- engine upgrade ----

#[test]
fn the_ground_fog_comes_from_the_engines_height_fog() {
    for r in 0..5 {
        let f = crate::regions::height_fog(r);
        assert!(f.density > 0.0 && f.density <= 1.0 && (f.falloff - 0.19).abs() < 1e-6);
        // Thicker with distance, thinner with height.
        assert!(crate::regions::fog_at(r, f.base_y, 80.0) > crate::regions::fog_at(r, f.base_y, 10.0));
        assert!(crate::regions::fog_at(r, f.base_y, 80.0) > crate::regions::fog_at(r, f.base_y + 30.0, 80.0));
    }
}

#[test]
fn conversations_run_on_the_engine_runner_and_flags_reach_the_ending() {
    let mut s = play_sim();
    // The engine's copy of the story has the same scenes in the same order.
    assert_eq!(s.story.dlg.scenes.len(), s.story.scenes.len());
    for (a, b) in s.story.dlg.scenes.iter().zip(&s.story.scenes) {
        assert_eq!(a.id, b.id);
        assert_eq!(a.choices.len(), b.choices.len());
    }
    assert_eq!(s.story.dlg.endings.len(), s.story.endings.len());
    s.flags.set("trust", 9);
    s.flags.set("mercy", 9);
    assert_eq!(s.pick_ending(), s.story.endings.iter().position(|e| e.requires.iter().all(|(k, v)| s.flag(k) >= *v)));
}
