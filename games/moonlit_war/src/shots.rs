//! Screenshot tour: `MOONLIT_SHOTS=<dir> cargo run -p moonlit_war` renders a
//! fixed list of scenes (menus included), writes PNGs and exits. Used to
//! review the look without a human at the keyboard (run under Xvfb).
//! `MOONLIT_ONLY=03,05` limits it to shots whose names start with those.

use std::path::PathBuf;

use dust_engine::glam::Vec3;
use dust_engine::glow::{self, HasContext};

use crate::scene::Cam;
use crate::sim::{EchoPlay, Phase};
use crate::{Moonlit, Screen};
use crate::world::SWORD;

struct Shot {
    name: &'static str,
    setup: fn(&mut Moonlit),
    settle: u32,
}

/// Puts the player at `pos`, in play, with the follow camera at the given angle.
fn place(g: &mut Moonlit, pos: (f32, f32), yaw: f32, pitch: f32, dist: f32, night: u32) {
    place_r(g, 0, pos, yaw, pitch, dist, night)
}

fn place_r(g: &mut Moonlit, region: usize, pos: (f32, f32), yaw: f32, pitch: f32, dist: f32, night: u32) {
    g.sim.restart();
    g.pad_active = false;
    if region != 0 {
        g.sim.world = crate::world::World::new(region);
        g.sim.region = region;
    }
    let y = g.sim.world.support(pos.0, pos.1, 200.0);
    g.sim.player.pos = Vec3::new(pos.0, y, pos.1);
    g.sim.last_safe = g.sim.player.pos;
    g.sim.phase = Phase::Play;
    g.sim.phase_t = 2.0;
    g.sim.night = night;
    g.sim.cam_yaw = yaw;
    g.sim.cam_pitch = pitch;
    g.sim.cam_dist = dist;
    let heading = dust_engine::follow::heading_of(Vec3::new(-yaw.sin(), 0.0, -yaw.cos())).unwrap_or(0.0);
    g.sim.place_party(heading);
    g.sim.echo_cooldown = 999.0;
    g.cam_override = None;
    g.banner = None;
    g.set_screen(Screen::Playing);
}

fn free(g: &mut Moonlit, eye: [f32; 3], target: [f32; 3]) {
    g.cam_override = Some(Cam { eye: Vec3::from(eye), target: Vec3::from(target), fov: 58.0 });
}

fn echo(g: &mut Moonlit, index: usize, t: f32) {
    g.sim.echo = Some(EchoPlay { index, t });
    let title = g.sim.story.echoes.get(index).map(|e| e.title.clone()).unwrap_or_default();
    g.set_banner(&format!("Echo {}", crate::ui::roman(index as u32 + 1)), &title, 60.0);
}

/// Start the named scene, then play it for real: `idx` lines read, `t` seconds into the next.
fn scene(g: &mut Moonlit, id: &str, _night: u32, idx: usize, t: f32) {
    use crate::sim::SimInput;
    if let Some(i) = g.sim.story.scenes.iter().position(|s| s.id == id) {
        g.sim.start_scene(i);
        for _ in 0..idx {
            g.sim.step(&SimInput::default(), 8.0);
            g.sim.step(&SimInput { confirm: true, ..Default::default() }, 0.0);
        }
        g.sim.step(&SimInput::default(), t.max(0.001));
    }
}

/// Read a scene to its choices, then press `nav` (e.g. 1 to move the cursor down).
fn scene_choices(g: &mut Moonlit, id: &str, nav: i32) {
    use crate::sim::SimInput;
    use crate::dialogue::Stage;
    scene(g, id, 0, 0, 0.0);
    for _ in 0..40 {
        if g.sim.dialogue.as_ref().map_or(true, |d| d.stage() == Stage::Choose) {
            break;
        }
        g.sim.step(&SimInput::default(), 8.0);
        g.sim.step(&SimInput { confirm: true, ..Default::default() }, 0.0);
    }
    if nav != 0 {
        g.sim.step(&SimInput { nav, ..Default::default() }, 0.0);
    }
    g.sim.step(&SimInput::default(), 6.0);
}

fn all_explored(g: &mut Moonlit) {
    for v in g.sim.explored.iter_mut() {
        *v = true;
    }
}

pub struct Tour {
    dir: PathBuf,
    shots: Vec<Shot>,
    idx: usize,
    frame: u32,
}

impl Tour {
    pub fn from_env() -> Option<Self> {
        let dir = PathBuf::from(std::env::var_os("MOONLIT_SHOTS")?);
        std::fs::create_dir_all(&dir).ok()?;
        let only: Option<Vec<String>> = std::env::var("MOONLIT_ONLY").ok().map(|s| s.split(',').map(str::to_owned).collect());
        let mut shots: Vec<Shot> = vec![
            Shot { name: "01_title", settle: 60, setup: |g| {
                g.sim.restart();
                g.set_screen(Screen::Title);
                g.cam_override = None;
            } },
            Shot { name: "02_intro_moon", settle: 24, setup: |g| {
                g.sim.restart();
                g.set_screen(Screen::Playing);
                g.sim.phase_t = 1.0;
            } },
            Shot { name: "03_intro_push_in", settle: 12, setup: |g| {
                g.sim.restart();
                g.set_screen(Screen::Playing);
                g.sim.phase_t = 6.2;
            } },
            Shot { name: "04_valley_hud", settle: 20, setup: |g| {
                place(g, (-6.0, 22.0), 0.0, 0.09, 12.0, 0);
                g.sim.say("Wren", "The sword is bigger than it looked from the road.", 30.0);
            } },
            Shot { name: "05_riverblade_hilt", settle: 24, setup: |g| {
                place(g, (-24.0, -14.0), -1.2, 0.12, 12.0, 0);
                free(g, [-44.0, 15.0, 12.0], [48.0, 9.0, -40.0]);
            } },
            Shot { name: "06_bridge", settle: 24, setup: |g| {
                place(g, (99.0, 0.0), -0.5, 0.12, 12.0, 0);
                free(g, [104.0, 14.0, 8.0], [58.0, 4.0, -36.0]);
            } },
            Shot { name: "07_far_landmarks", settle: 24, setup: |g| {
                place(g, (-14.0, 52.0), -0.57, 0.1, 12.0, 0);
                free(g, [-20.0, 16.0, 60.0], [40.0, 62.0, -100.0]);
            } },
            Shot { name: "08_camp_prompt", settle: 30, setup: |g| {
                place(g, (3.0, 12.0), 0.1, 0.16, 9.0, 1);
            } },
            Shot { name: "09_camp_night", settle: 24, setup: |g| {
                place(g, (3.0, 10.0), 3.4, 0.12, 8.0, 1);
                free(g, [5.0, 3.0, 19.5], [-3.0, 2.6, 6.0]);
            } },
            Shot { name: "10_echo_one", settle: 8, setup: |g| {
                place(g, (92.0, -52.0), 3.14, 0.28, 11.0, 0);
                free(g, [118.0, 11.0, -66.0], [96.0, 7.0, -35.0]);
                echo(g, 0, 9.0);
            } },
            Shot { name: "11_echo_two", settle: 8, setup: |g| {
                place(g, (50.0, -35.0), -1.57, 0.2, 12.0, 0);
                free(g, [28.0, 12.0, -48.0], [64.0, 8.0, -35.0]);
                echo(g, 1, 14.0);
            } },
            Shot { name: "12_echo_three", settle: 8, setup: |g| {
                place(g, (150.0, -35.0), -1.57, 0.2, 12.0, 0);
                free(g, [128.0, 13.0, -38.0], [190.0, 22.0, -35.0]);
                echo(g, 2, 12.0);
            } },
            Shot { name: "13_lantern_path", settle: 40, setup: |g| {
                let l = g.sim.world.spans[0].ledge;
                place(g, (l.x - 2.0, l.z), -1.5708, 0.18, 11.0, 1);
                g.sim.found = 0b011;
                g.sim.unlocked = 1;
                g.sim.span_anim = 0.7;
            } },
            Shot { name: "21_spear_approach", settle: 24, setup: |g| {
                place_r(g, 1, (30.0, 8.0), 0.0, 0.14, 13.0, 0);
                g.sim.found = 0;
            } },
            Shot { name: "22_spear_ravine", settle: 24, setup: |g| {
                place_r(g, 1, (30.0, -40.0), 0.0, 0.2, 12.0, 0);
                free(g, [18.0, 14.0, -22.0], [34.0, 2.0, -80.0]);
            } },
            Shot { name: "23_spear_shield_wall", settle: 40, setup: |g| {
                place_r(g, 1, (30.0, -54.0), 0.0, 0.2, 12.0, 1);
                g.sim.unlocked = 1 << 2;
                g.sim.span_anim = 0.8;
                g.sim.found = 0b1000;
            } },
            Shot { name: "24_spear_keep", settle: 24, setup: |g| {
                place_r(g, 1, (30.0, -120.0), 0.0, 0.16, 14.0, 1);
                g.sim.unlocked = 1 << 2;
                g.sim.span_anim = 1.0;
                free(g, [10.0, 16.0, -92.0], [30.0, 8.0, -170.0]);
            } },
            Shot { name: "25_spear_echo", settle: 8, setup: |g| {
                place_r(g, 1, (30.0, -46.0), 0.0, 0.2, 12.0, 0);
                free(g, [44.0, 9.0, -30.0], [30.0, 3.0, -62.0]);
                g.sim.echo = Some(EchoPlay { index: 1, t: 12.0 });
            } },
            Shot { name: "26_gate_open", settle: 24, setup: |g| {
                place_r(g, 1, (30.0, -205.0), 0.0, 0.14, 13.0, 1);
                g.sim.found = 0b111000;
                g.sim.gate_open = true;
            } },
            Shot { name: "27_dialogue_line", settle: 40, setup: |g| {
                place(g, (3.0, 10.0), 3.4, 0.12, 8.0, 1);
                free(g, [5.0, 3.0, 19.5], [-3.0, 2.6, 6.0]);
                scene(g, "wren_map", 1, 0, 1.4);
            } },
            Shot { name: "28_dialogue_choice", settle: 40, setup: |g| {
                place(g, (3.0, 10.0), 3.4, 0.12, 8.0, 1);
                free(g, [5.0, 3.0, 19.5], [-3.0, 2.6, 6.0]);
                scene_choices(g, "wren_map", 1);
            } },
            Shot { name: "29_final_choice", settle: 40, setup: |g| {
                place(g, (3.0, 10.0), 3.4, 0.12, 8.0, 3);
                free(g, [5.0, 3.0, 19.5], [-3.0, 2.6, 6.0]);
                scene_choices(g, "final_choice", 0);
            } },
            Shot { name: "30_ending_card", settle: 160, setup: |g| {
                place(g, (3.0, 10.0), 3.4, 0.12, 8.0, 3);
                g.sim.found = 0b111111;
                g.sim.walked = 3210.0;
                g.sim.ending = g.sim.story.endings.iter().position(|e| e.id == "dawn_together");
                g.sim.phase = Phase::Finished;
                g.set_screen(Screen::End);
            } },
            Shot { name: "31_market_street", settle: 24, setup: |g| {
                place_r(g, 2, (-6.0, 22.0), 0.0, 0.12, 13.0, 0);
                free(g, [-12.0, 7.0, 34.0], [4.0, 5.0, -50.0]);
            } },
            Shot { name: "32_market_plaza", settle: 24, setup: |g| {
                place_r(g, 2, (8.0, -28.0), 0.4, 0.14, 12.0, 1);
            } },
            Shot { name: "33_bolt_stairs", settle: 24, setup: |g| {
                place_r(g, 2, (-46.0, -80.0), 0.0, 0.2, 12.0, 1);
                free(g, [-70.0, 10.0, -64.0], [-30.0, 6.0, -108.0]);
            } },
            Shot { name: "34_bolt_break", settle: 40, setup: |g| {
                place_r(g, 2, (-18.0, -100.0), -1.5708, 0.18, 11.0, 1);
                g.sim.found = 0b1000000;
                free(g, [-6.0, 16.0, -76.0], [4.0, 4.0, -108.0]);
            } },
            Shot { name: "35_rope_bridge", settle: 50, setup: |g| {
                place_r(g, 2, (-12.0, -100.0), -1.5708, 0.18, 11.0, 1);
                g.sim.unlocked = 1 << 4;
                g.sim.span_anim = 0.8;
            } },
            Shot { name: "36_market_echo", settle: 8, setup: |g| {
                place_r(g, 2, (14.0, -28.0), 0.0, 0.2, 12.0, 0);
                free(g, [26.0, 8.0, -20.0], [-2.0, 3.0, -52.0]);
                g.sim.echo = Some(EchoPlay { index: 0, t: 12.0 });
            } },
            Shot { name: "37_lake_shore", settle: 24, setup: |g| {
                place_r(g, 3, (0.0, -24.0), 0.0, 0.16, 12.0, 0);
            } },
            Shot { name: "38_lake_pier", settle: 24, setup: |g| {
                place_r(g, 3, (0.0, -52.0), 0.0, 0.2, 12.0, 1);
                free(g, [14.0, 9.0, -34.0], [0.0, 0.0, -98.0]);
            } },
            Shot { name: "39_stepping_stones", settle: 50, setup: |g| {
                place_r(g, 3, (0.0, -57.0), 0.0, 0.22, 12.0, 1);
                g.sim.unlocked = 1 << 6;
                g.sim.span_anim = 1.0;
            } },
            Shot { name: "40_shield_boss", settle: 24, setup: |g| {
                place_r(g, 3, (0.0, -104.0), 0.0, 0.2, 12.0, 1);
                g.sim.unlocked = 1 << 6;
                g.sim.span_anim = 1.0;
                free(g, [18.0, 11.0, -88.0], [0.0, 1.0, -120.0]);
            } },
            Shot { name: "41_lake_echo", settle: 8, setup: |g| {
                place_r(g, 3, (0.0, -104.0), 0.0, 0.2, 12.0, 1);
                g.sim.unlocked = 1 << 6;
                g.sim.span_anim = 1.0;
                free(g, [26.0, 10.0, -90.0], [0.0, 3.0, -112.0]);
                g.sim.echo = Some(EchoPlay { index: 1, t: 12.0 });
            } },
            Shot { name: "42_crown_field", settle: 24, setup: |g| {
                place_r(g, 4, (0.0, -40.0), 0.0, 0.14, 14.0, 2);
                free(g, [-24.0, 12.0, -30.0], [0.0, 55.0, -170.0]);
            } },
            Shot { name: "43_giant_palm", settle: 24, setup: |g| {
                place_r(g, 4, (0.0, -92.0), 0.0, 0.2, 12.0, 3);
            } },
            Shot { name: "50_cast_front", settle: 24, setup: |g| {
                place(g, (-6.0, 22.0), 0.0, 0.09, 12.0, 0);
                free(g, [-6.0, 2.6, 10.0], [-5.0, 1.6, 26.0]);
            } },
            Shot { name: "51_player_close", settle: 24, setup: |g| {
                place(g, (-6.0, 22.0), 0.0, 0.09, 12.0, 0);
                free(g, [-3.5, 2.0, 18.0], [-6.0, 1.3, 22.0]);
            } },
            Shot { name: "52_party_close", settle: 24, setup: |g| {
                place(g, (-6.0, 22.0), 0.0, 0.09, 12.0, 0);
                free(g, [-1.0, 3.0, 19.0], [-6.0, 1.4, 27.0]);
            } },
            Shot { name: "53_camp_props", settle: 24, setup: |g| {
                place(g, (0.0, 14.0), 0.0, 0.18, 14.0, 0);
                free(g, [-4.0, 4.0, 20.0], [-2.0, 1.5, 4.0]);
            } },
            Shot { name: "54_forest", settle: 24, setup: |g| {
                place(g, (60.0, 60.0), 0.6, 0.12, 12.0, 0);
            } },
            Shot { name: "55_sword_hilt", settle: 24, setup: |g| {
                place(g, (-30.0, -10.0), -0.6, 0.15, 12.0, 0);
                free(g, [-34.0, 16.0, -4.0], [8.0, 3.0, -35.0]);
            } },
            Shot { name: "56_sword_blade", settle: 24, setup: |g| {
                place(g, (-30.0, -10.0), -0.6, 0.15, 12.0, 0);
                free(g, [90.0, 22.0, 8.0], [120.0, 4.0, -35.0]);
            } },
            Shot { name: "57_stall_close", settle: 24, setup: |g| {
                place_r(g, 2, (8.0, -28.0), 0.4, 0.14, 12.0, 1);
                free(g, [10.0, 4.5, -38.0], [24.0, 2.5, -56.0]);
            } },
            Shot { name: "58_ossan_front", settle: 24, setup: |g| {
                place_r(g, 4, (0.0, -92.0), 0.0, 0.2, 12.0, 3);
                free(g, [-70.0, 55.0, -90.0], [0.0, 50.0, -190.0]);
            } },
            Shot { name: "59_gate_close", settle: 24, setup: |g| {
                place_r(g, 1, (30.0, -190.0), 0.0, 0.1, 12.0, 1);
                free(g, [20.0, 6.0, -205.0], [30.0, 7.0, -225.0]);
            } },
            Shot { name: "60_offerings", settle: 24, setup: |g| {
                place(g, (-12.0, -24.0), 0.9, 0.15, 12.0, 1);
                free(g, [-10.0, 4.0, -18.0], [-20.0, 0.8, -36.0]);
            } },
            Shot { name: "61_garrison", settle: 24, setup: |g| {
                place_r(g, 1, (30.0, -120.0), 0.0, 0.14, 12.0, 1);
                free(g, [40.0, 5.0, -112.0], [26.0, 1.0, -134.0]);
            } },
            Shot { name: "62_feast", settle: 24, setup: |g| {
                place_r(g, 2, (-2.0, -56.0), 0.0, 0.14, 12.0, 1);
                free(g, [0.0, 4.0, -58.0], [-7.0, 1.0, -67.0]);
            } },
            Shot { name: "63_pier_end", settle: 24, setup: |g| {
                place_r(g, 3, (0.0, -148.0), 0.0, 0.14, 12.0, 1);
                g.sim.unlocked = 1 << 6;
                free(g, [5.0, 3.2, -146.0], [0.0, 0.6, -160.0]);
            } },
            Shot { name: "64_palm_offerings", settle: 24, setup: |g| {
                place_r(g, 4, (0.0, -72.0), 0.0, 0.14, 12.0, 3);
                free(g, [6.0, 4.0, -70.0], [0.0, 1.0, -88.0]);
            } },
            Shot { name: "65_look_closer", settle: 24, setup: |g| {
                place_r(g, 2, (-5.0, -62.0), 0.0, 0.14, 12.0, 1);
                free(g, [-3.0, 3.2, -56.0], [-8.0, 1.0, -68.0]);
            } },
            Shot { name: "66_note_read", settle: 24, setup: |g| {
                place_r(g, 2, (-7.0, -64.0), 0.0, 0.14, 12.0, 1);
                g.sim.notes_seen = 0b101;
                g.sim.say("Dinner for eleven", "Eleven places laid. Seven chairs pulled out for the ones who came. Four pushed in, neatly, for the ones who were never going to.", 99.0);
                free(g, [-3.0, 3.2, -56.0], [-8.0, 1.0, -68.0]);
            } },
            Shot { name: "67_journal", settle: 12, setup: |g| {
                place_r(g, 2, (-7.0, -64.0), 0.0, 0.14, 12.0, 1);
                g.sim.notes_seen = (1 << 16) | (1 << 17) | (1 << 18);
                g.journal_page = 2;
                g.set_screen(Screen::Journal);
            } },
            Shot { name: "68_flare", settle: 3, setup: |g| {
                place_r(g, 0, (0.0, 60.0), 0.0, 0.12, 9.0, 1);
                g.sim.watchers_stalk = false;
                let spot = Vec3::new(-6.0, 0.0, 44.0);
                for (i, w) in g.sim.world.staring.iter_mut().enumerate() {
                    if i == 0 { w.pos = spot; w.home = spot; w.from_night = 0; } else { w.from_night = 99; }
                }
                g.sim.flare_t = 1.0;
            } },
            Shot { name: "69_pad_prompt", settle: 30, setup: |g| {
                place(g, (3.0, 12.0), 0.1, 0.16, 9.0, 1);
                g.pad_active = true;
            } },
            Shot { name: "70_pad_title", settle: 60, setup: |g| {
                g.sim.restart();
                g.set_screen(Screen::Title);
                g.cam_override = None;
                g.pad_active = true;
            } },
            Shot { name: "71_pad_hints", settle: 20, setup: |g| {
                place(g, (-6.0, 22.0), 0.0, 0.09, 12.0, 0);
                g.sim.phase_t = 19.0;
                g.pad_active = true;
            } },
            Shot { name: "72_lobby", settle: 40, setup: |g| {
                g.stage_lobby();
                g.pad_active = true;
                g.lobby.slots = vec![
                    crate::lobby::Slot { src: crate::lobby::Src::Pad(1), pick: 0, locked: true },
                    crate::lobby::Slot { src: crate::lobby::Src::Pad(2), pick: 1, locked: true },
                    crate::lobby::Slot { src: crate::lobby::Src::Pad(3), pick: 2, locked: false },
                ];
            } },
            Shot { name: "73_party_play", settle: 30, setup: |g| {
                use crate::party::Kind;
                use crate::lobby::Src;
                g.sim.configure(&[Kind::Walker, Kind::Wizard, Kind::Brannoc, Kind::Wren]);
                g.party_mode = true;
                g.sources = vec![Src::Pad(1), Src::Pad(2), Src::Pad(3), Src::Pad(4)];
                place(g, (3.0, 12.0), 0.1, 0.18, 9.0, 1);
                g.pad_active = true;
                if let Some(c) = g.sim.party.iter_mut().find(|c| c.kind == Kind::Brannoc) {
                    c.skill.active = 4.0;
                }
            } },
            Shot { name: "74_vault_sealed", settle: 40, setup: |g| {
                place_r(g, 0, (-54.0, -66.0), 3.14, 0.14, 8.0, 1);
                let c = g.sim.world.vaults[0].center;
                g.sim.vaults_open = 0;
                free(g, [c.x + 4.0, c.y + 11.0, c.z + 24.0], [c.x, c.y + 1.5, c.z + 4.0]);
            } },
            Shot { name: "75_vault_open", settle: 60, setup: |g| {
                place_r(g, 0, (-54.0, -66.0), 3.14, 0.14, 8.0, 1);
                let c = g.sim.world.vaults[0].center;
                g.sim.vaults_open = 1;
                g.sim.sync_vaults();
                free(g, [c.x + 3.0, c.y + 9.0, c.z + 18.0], [c.x, c.y + 1.0, c.z + 2.0]);
            } },
            Shot { name: "76_long_night", settle: 30, setup: |g| {
                use crate::party::Kind;
                use crate::lobby::Src;
                g.sim.configure(&[Kind::Walker, Kind::Wizard, Kind::Wren]);
                g.party_mode = true;
                g.sources = vec![Src::Pad(1), Src::Pad(2), Src::Pad(3)];
                g.sim.siege_on = true;
                g.sim.night = 2;
                let f = g.sim.fire_pos();
                place(g, (f.x, f.z + 5.0), 0.0, 0.2, 14.0, 2);
                g.sim.watchers_stalk = false;
                g.sim.begin_siege_for_shot();
                if let Some(c) = g.sim.party.iter_mut().find(|c| c.human == Some(1)) {
                    c.pos += Vec3::new(9.0, 0.0, 6.0);
                }
                g.pad_active = true;
            } },
            Shot { name: "77_stone_song", settle: 45, setup: |g| {
                let f = g.sim.fire_pos();
                place(g, (f.x, f.z + 4.0), 0.0, 0.5, 20.0, 1);
                g.sim.watchers_stalk = false;
                g.sim.ability_for_shot();
            } },
            Shot { name: "78_party_vote", settle: 30, setup: |g| {
                use crate::party::Kind;
                use crate::lobby::Src;
                g.sim.configure(&[Kind::Walker, Kind::Wizard, Kind::Wren]);
                g.party_mode = true;
                g.sources = vec![Src::Pad(1), Src::Pad(2), Src::Pad(3)];
                place(g, (3.0, 12.0), 0.1, 0.16, 9.0, 1);
                g.pad_active = true;
                scene_choices(g, "wren_map", 0);
                use crate::sim::{SimInput, PadInput};
                let mut inp = SimInput::default();
                inp.others[0] = PadInput { nav: 1, ..Default::default() };
                inp.others[1] = PadInput { nav: 1, ..Default::default() };
                g.sim.step(&inp, 0.0);
                let mut inp = SimInput { confirm: true, ..Default::default() };
                inp.others[1] = PadInput { confirm: true, ..Default::default() };
                g.sim.step(&inp, 0.0);
            } },
            Shot { name: "79_save_slots", settle: 20, setup: |g| {
                let store = crate::slots::store();
                let _ = std::fs::remove_dir_all(crate::settings::data_dir().join("slots"));
                g.sim.night = 2;
                g.sim.found = 0b1111;
                let _ = store.save(1, &crate::slots::label(&g.sim), &g.sim.to_save());
                g.sim.night = 5;
                g.sim.enter_region(3);
                g.sim.found = 0b1111111;
                let _ = store.save(3, &crate::slots::label(&g.sim), &g.sim.to_save());
                g.slot = 3;
                g.slots_menu = Default::default();
                g.set_screen(Screen::Slots { from_pause: false });
            } },
            Shot { name: "44_arm_stairs", settle: 50, setup: |g| {
                place_r(g, 4, (0.0, -108.0), 0.0, 0.26, 12.0, 3);
                g.sim.unlocked = 1 << 8;
                g.sim.span_anim = 1.0;
                free(g, [30.0, 20.0, -90.0], [0.0, 6.0, -150.0]);
            } },
            Shot { name: "45_the_crown", settle: 24, setup: |g| {
                place_r(g, 4, (0.0, -181.0), 0.0, 0.1, 14.0, 4);
                g.sim.unlocked = 1 << 8;
                g.sim.span_anim = 1.0;
                free(g, [-60.0, 70.0, -110.0], [0.0, 105.0, -190.0]);
            } },
            Shot { name: "14_staring_figures", settle: 24, setup: |g| {
                place(g, (-45.0, 60.0), 2.16, 0.08, 6.0, 3);
                free(g, [-55.0, 2.2, 63.0], [-60.0, 3.0, 70.0]);
            } },
            Shot { name: "15_the_dream", settle: 6, setup: |g| {
                place(g, (3.0, 12.0), 0.1, 0.14, 9.0, 1);
                g.sim.rest = Some(2.3);
                let d = g.sim.story.dreams.first().cloned().unwrap_or_default();
                g.sim.say("", d, 99.0);
            } },
            Shot { name: "16_pause", settle: 14, setup: |g| {
                place(g, (3.0, 12.0), 0.1, 0.14, 9.0, 1);
                g.sim.found = 0b001;
                g.set_screen(Screen::Paused);
            } },
            Shot { name: "17_settings", settle: 14, setup: |g| {
                place(g, (3.0, 12.0), 0.1, 0.14, 9.0, 1);
                g.set_screen(Screen::Settings { from_pause: true });
            } },
            Shot { name: "18_map", settle: 14, setup: |g| {
                place(g, (60.0, -20.0), -1.5, 0.2, 12.0, 1);
                g.sim.found = 0b001;
                all_explored(g);
                g.set_screen(Screen::Map);
            } },
            Shot { name: "19_ending", settle: 30, setup: |g| {
                let tip = (SWORD.x + 150.0, SWORD.z);
                place(g, tip, -1.57, 0.2, 12.0, 2);
                g.sim.found = 0b111;
                g.sim.phase = Phase::Ending;
                g.sim.phase_t = 7.0;
            } },
            Shot { name: "20_end_card", settle: 160, setup: |g| {
                place(g, (3.0, 10.0), 3.4, 0.12, 8.0, 2);
                g.sim.found = 0b111;
                g.sim.walked = 1432.0;
                g.sim.phase = Phase::Finished;
                g.set_screen(Screen::End);
            } },
        ];
        if let Some(only) = only {
            shots.retain(|s| only.iter().any(|o| s.name.starts_with(o.as_str())));
        }
        Some(Self { dir, shots, idx: 0, frame: 0 })
    }

    pub fn finished(&self) -> bool {
        self.idx >= self.shots.len()
    }

    pub fn update(&mut self, g: &mut Moonlit, _dt: f32) {
        let Some(s) = self.shots.get(self.idx) else { return };
        if self.frame == 0 {
            (s.setup)(g);
        }
        self.frame += 1;
    }

    pub fn after_render(&mut self, gl: &glow::Context, size: (u32, u32)) {
        let Some(s) = self.shots.get(self.idx) else { return };
        if self.frame < s.settle {
            return;
        }
        let (w, h) = (size.0 as usize, size.1 as usize);
        let mut buf = vec![0u8; w * h * 4];
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.read_buffer(glow::BACK);
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(&mut buf));
        }
        // GL's origin is bottom-left; flip rows.
        let mut flipped = vec![0u8; buf.len()];
        for row in 0..h {
            let src = &buf[row * w * 4..(row + 1) * w * 4];
            let dst = (h - 1 - row) * w * 4;
            flipped[dst..dst + w * 4].copy_from_slice(src);
        }
        let path = self.dir.join(format!("{}.png", s.name));
        match image::save_buffer(&path, &flipped, w as u32, h as u32, image::ColorType::Rgba8) {
            Ok(()) => log::info!("wrote {}", path.display()),
            Err(e) => log::error!("screenshot {}: {e}", path.display()),
        }
        self.idx += 1;
        self.frame = 0;
    }
}
