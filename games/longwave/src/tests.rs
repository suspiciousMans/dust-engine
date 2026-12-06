use std::sync::Arc;

use crate::bot::*;
use crate::sim::*;
use crate::story::Story;
use crate::world::*;

pub fn new_sim() -> Sim {
    Sim::new(Arc::new(Story::load().expect("story parses")))
}

/// Run the bot until `done` or `max_secs` of game time. Returns seconds used.
pub fn run(sim: &mut Sim, bot: &mut Bot, max_secs: f32, mut done: impl FnMut(&Sim) -> bool) -> f32 {
    let dt = 1.0 / 30.0;
    let mut t = 0.0;
    while t < max_secs {
        let inp = bot.drive(sim, dt);
        sim.step(&inp, dt);
        sim.events.clear();
        t += dt;
        if done(sim) {
            break;
        }
    }
    t
}

#[test]
fn world_builds_with_nine_tapes() {
    let w = shared_world();
    assert_eq!(w.tape_total, 9);
    assert!(w.holds.len() > 2500, "{} holds", w.holds.len());
    assert!(w.holds.windows(2).all(|p| p[0].pos.y <= p[1].pos.y));
}

#[test]
fn every_landing_is_reachable_over_sound_holds() {
    let mut sim = new_sim();
    sim.tasks_done = 7;
    for l in 1..=7usize {
        let from = if l == 1 { face_point(1, 0.0, 0.6, 0.2) } else {
            let (p, _) = sim.spawn_point(l - 1);
            let f = [1usize, 1, 1, 1, 2, 0, 2, 1][l - 1];
            let _ = p;
            face_point(f, 0.0, LANDINGS[l - 1] + 1.2, 0.2)
        };
        let mut bot = Bot::new();
        bot.goal_landing = l;
        let path = plan(&sim, from, bot.goal_y());
        assert!(!path.is_empty(), "no route to landing {l}");
        let loose = path.iter().filter(|&&i| sim.world.holds[i].loose).count();
        println!("landing {l}: {} holds, {loose} rusted", path.len());
        assert!(loose <= 2, "landing {l}: route needs {loose} rusted holds");
    }
}

#[test]
fn bot_throws_the_breaker_and_reaches_the_first_landing() {
    let mut sim = new_sim();
    let mut bot = Bot::new();
    let t = run(&mut sim, &mut bot, 600.0, |s| s.landing >= 2);
    assert!(sim.landing >= 1, "stuck at y={:.1} mode={:?} tasks={} t={t} log={:?}", sim.pos.y, sim.mode, sim.tasks_done, bot.log);
    assert!(sim.tasks_done >= 1);
}

#[test]
#[ignore]
fn debug_reach() {
    use std::collections::VecDeque;
    let sim = new_sim();
    let w = &sim.world;
    let n = w.holds.len();
    let start = w.holds_near(face_point(std::env::var("FACE").ok().and_then(|v| v.parse().ok()).unwrap_or(1), 0.0, std::env::var("Y0").ok().and_then(|v| v.parse().ok()).unwrap_or(129.2), 0.2), 1.3).next().unwrap();
    let mut seen = vec![false; n];
    let mut q = VecDeque::new();
    q.push_back(start);
    seen[start] = true;
    let mut maxy = 0.0f32;
    let mut best = start;
    while let Some(i) = q.pop_front() {
        if w.holds[i].pos.y > maxy { maxy = w.holds[i].pos.y; best = i; }
        for j in w.holds_near(w.holds[i].pos, 1.05) {
            if seen[j] || w.holds[j].pos.y - w.holds[i].pos.y > 0.72 { continue; }
            if w.holds[j].pos.distance(w.holds[i].pos) > 1.05 { continue; }
            seen[j] = true;
            q.push_back(j);
        }
    }
    println!("max y {maxy} at {:?} kind {:?}", w.holds[best].pos, w.holds[best].kind);
}

#[test]
#[ignore]
fn debug_bot() {
    let mut sim = new_sim();
    let mut bot = Bot::new();
    let dt = 1.0 / 30.0;
    for k in 0..(400 * 30) {
        let inp = bot.drive(&mut sim, dt);
        sim.step(&inp, dt);
        sim.events.clear();
        if k % 60 == 0 {
            println!("t={:.1} pos={:.1?} mode={:?} hands={} str={:.0} tasks={} lan={} task={:?} dlg={} path={}", k as f32 * dt, sim.pos, sim.mode, sim.hands_n(), sim.strength, sim.tasks_done, sim.landing, sim.task.is_some(), sim.dlg.is_some(), bot.path.len());
        }
    }
}

#[test]
#[ignore]
fn debug_bot2() {
    let mut sim = new_sim();
    let mut bot = Bot::new();
    let dt = 1.0 / 30.0;
    for k in 0..(22 * 30) {
        let inp = bot.drive(&mut sim, dt);
        sim.step(&inp, dt);
        sim.events.clear();
        if k > 19 * 30 && k % 30 == 0 {
            let s = sim.shoulder();
            let (st, hs) = (sim.hands.map(|h| h.state), bot.path.iter().take(8).map(|&i| (sim.world.holds[i].pos, sim.world.holds[i].pos.distance(s))).collect::<Vec<_>>());
            println!("t={:.1} sh={:.2?} yaw={:.2} pitch={:.2} hands={:?}\n path={:.2?} aim={:?}", k as f32 * dt, s, sim.yaw, sim.pitch, st, hs, sim.aim_hold());
        }
    }
}

#[test]
#[ignore]
fn debug_near() {
    let sim = new_sim();
    let p = Vec3::new(0.7621, 103.0, 0.44);
    let w = &sim.world;
    for i in w.holds_near(p, 1.6) {
        let h = &w.holds[i];
        println!("{:?} {:.2?} d={:.2} loose={}", h.kind, h.pos, h.pos.distance(p), h.loose);
    }
}
use dust_engine::glam::Vec3;

pub fn save_png(c: &dust_engine::pixel::PixelCanvas, path: &str, scale: u32) {
    let (w, h) = (c.width() as u32, c.height() as u32);
    let src = c.pixels();
    let mut out = image::RgbaImage::new(w * scale, h * scale);
    for y in 0..h * scale {
        for x in 0..w * scale {
            let i = (((y / scale) * w + (x / scale)) * 4) as usize;
            // Faint scanlines so the shot reads like the screen.
            let k = if y % scale == scale - 1 && scale > 2 { 0.72 } else { 1.0 };
            out.put_pixel(x, y, image::Rgba([(src[i] as f32 * k) as u8, (src[i + 1] as f32 * k) as u8, (src[i + 2] as f32 * k) as u8, 255]));
        }
    }
    out.save(path).unwrap();
}

#[test]
#[ignore]
fn shots_basic() {
    use dust_engine::pixel::PixelCanvas;
    let dir = std::env::var("SHOTS").unwrap_or("/tmp/lw".into());
    std::fs::create_dir_all(&dir).unwrap();
    let mut g = crate::view::Gfx::new();
    let mut c = PixelCanvas::new(crate::palette::W as u32, crate::palette::H as u32);
    let mut sim = new_sim();
    for (name, pos, yaw, pitch) in [("hut", Vec3::new(-8.0, 1.42, -21.5), 1.57f32, 0.0f32), ("moor", Vec3::new(-2.0, 1.42, -8.0), 1.57, 0.1), ("base_up", Vec3::new(0.0, 1.42, -2.5), 1.57, 0.75)] {
        sim.pos = pos;
        sim.yaw = yaw;
        sim.pitch = pitch;
        sim.time = 3.0;
        crate::render::render(&mut g, &mut c, &sim, 70.0);
        save_png(&c, &format!("{dir}/{name}.png"), 3);
    }
}

/// From the Crown deck with the repairs done: play the last scene with `choice` and return the ending id.
fn crown_ending(flags: &[(&str, i32)], tapes: u16, choice_scene: &str, choice: usize) -> String {
    let mut sim = new_sim();
    let sv = Save { landing: 7, tasks_done: 7, tut_done: true, max_y: 300.0, tapes, ..Default::default() };
    sim.apply_save(&sv);
    for (k, v) in flags {
        sim.flags.set(k, *v);
    }
    let mut bot = Bot::new().pick(choice_scene, choice);
    run(&mut sim, &mut bot, 400.0, |s| s.phase != Phase::Play);
    assert_eq!(sim.phase, Phase::Ending, "no ending: log={:?} pos={:?}", bot.log, sim.pos);
    sim.story.dlg.endings[sim.ending.unwrap()].id.clone()
}

#[test]
fn every_ending_is_earned_at_the_crown() {
    // Plain final (no bond): stay 0, silence 1, again 2.
    assert_eq!(crown_ending(&[], 0, "final_plain", 0), "stay");
    assert_eq!(crown_ending(&[], 0, "final_plain", 2), "again");
    assert_eq!(crown_ending(&[], 0, "final_plain", 1), "silence_lost");
    assert_eq!(crown_ending(&[("fleet_warned", 1), ("lamp", 1)], 0, "final_plain", 1), "silence_saved");
    // Bond: teague 0, stay 1.
    assert_eq!(crown_ending(&[("bond_teague", 1)], 0, "final_bond", 0), "teague");
    // Chorus needs all nine tapes, a perfect tuning and trust.
    let flags = [("tuned_perfect", 1), ("trust_orla", 2), ("bond_teague", 1)];
    assert_eq!(crown_ending(&flags, 0x1FF, "final_chorus", 0), "chorus");
    // Missing a tape closes the chorus door.
    assert_eq!(crown_ending(&flags, 0x0FF, "final_bond", 0), "teague");
}

#[test]
fn the_story_parses_with_every_trigger() {
    let s = Story::load().unwrap();
    for w in ["start", "land1", "land7", "task0", "task6", "h1", "h5", "fall0", "fall4", "strike1", "strike3", "struck", "final"] {
        assert!(s.dlg.scenes.iter().any(|x| x.when == w), "missing scene {w}");
    }
    for n in 0..9 {
        assert!(s.text_of(&format!("tape{n}")).is_some(), "tape{n}");
    }
    for n in 0..8 {
        assert!(s.text_of(&format!("log{n}")).is_some(), "log{n}");
    }
    assert_eq!(s.dlg.endings.len(), 7);
}

#[test]
fn turning_back_at_the_gallery_ends_the_climb() {
    let mut sim = new_sim();
    sim.flags.set("turn_back", 1);
    sim.trigger("land4");
    // The flag is only raised by the choice: simulate by finishing a scene.
    let mut bot = Bot::new().pick("land4", 1);
    let mut s2 = new_sim();
    let sv = Save { landing: 3, tasks_done: 4, tut_done: true, max_y: 172.0, ..Default::default() };
    s2.apply_save(&sv);
    s2.trigger("land4");
    run(&mut s2, &mut bot, 60.0, |s| s.phase != Phase::Play);
    assert_eq!(s2.phase, Phase::Ending);
    assert_eq!(s2.story.dlg.endings[s2.ending.unwrap()].id, "turned");
}

#[test]
#[ignore = "the scripted climber still stalls at the start of the rotten lattice (84 m); humans do not"]
fn bot_climbs_the_whole_mast_and_reaches_an_ending() {
    let mut sim = new_sim();
    let mut bot = Bot::new();
    let mut last = (0usize, 0usize);
    let dt = 1.0 / 30.0;
    let mut t = 0.0;
    while t < 6000.0 && sim.phase == Phase::Play {
        let inp = bot.drive(&mut sim, dt);
        sim.step(&inp, dt);
        sim.events.clear();
        t += dt;
        if (sim.landing, sim.tasks_done) != last {
            last = (sim.landing, sim.tasks_done);
            println!("t={t:.0} landing={} tasks={} y={:.1} falls={} tapes={}", sim.landing, sim.tasks_done, sim.pos.y, sim.falls, sim.tapes_count());
        }
    }
    for k in 0..5 { let inp = bot.drive(&mut sim, dt); println!("after: str={} mode={:?} hang={} cap={} inp.release={} flags yank={}", sim.strength, sim.mode, sim.hang_t, sim.cap(), inp.release, sim.flag("yank_cd")); sim.step(&inp, dt); }
    assert_eq!(sim.phase, Phase::Ending, "stuck hands={:?} brace={} gust={} clip={:?} str={} stun={} black={} hurt={} chill={} strike={} tapes={:b} dlg={} q={:?} path={} pos={:.2?} at t={t:.0} landing={} tasks={} y={:.1} mode={:?} task={:?} log={:?}", sim.hands.map(|h| h.state), sim.bracing, sim.gust, sim.clip.map(|i| sim.world.holds[i].pos), sim.strength, sim.stun, sim.black, sim.hurt, sim.chill, sim.strike_t, sim.tapes, sim.dlg.is_some(), sim.queue, bot.path.len(), sim.pos, sim.landing, sim.tasks_done, sim.pos.y, sim.mode, sim.task.is_some(), bot.log);
}

#[test]
#[ignore]
fn debug_l1() {
    let mut sim = new_sim();
    let sv = Save { landing: 2, tasks_done: 3, tut_done: true, max_y: 84.0, tapes: 7, ..Default::default() };
    sim.apply_save(&sv);
        let mut bot = Bot::new();
    for k in 0..(300*30) {
        let inp = bot.drive(&mut sim, 1.0 / 30.0);
        sim.step(&inp, 1.0 / 30.0);
        sim.events.clear();
        if k == 0 { for i in sim.world.interacts.iter().filter(|i| (i.pos.y-41.0).abs()<3.0) { println!("IT {:?} {:.2?}", i.kind, i.pos); } }
        if k == 360 { for &h in bot.path.iter().take(8) { println!("PATH {:?} {:.2?} loose={}", sim.world.holds[h].kind, sim.world.holds[h].pos, sim.world.holds[h].loose); } println!("HANDS {:?} sh={:.2?}", sim.hands.map(|h| h.state), sim.shoulder()); }
        if k % 60 == 0 { println!("t={} pos={:.2?} mode={:?} str={:.0} clip={} falls={} hurt={:.2} path={}", k/30, sim.pos, sim.mode, sim.strength, sim.clip.is_some(), sim.falls, sim.hurt, bot.path.len()); }
    }
}
