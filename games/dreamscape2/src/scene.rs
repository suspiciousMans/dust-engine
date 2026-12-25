//! Draws a dream: floors, walls, props, the dreamer, the foes, the glow.

use crate::blend::Part;
use crate::dream::*;
use crate::gfx::*;
use crate::meta::EYES;
use crate::sim::*;
use dust_engine::glam::{Mat4, Vec2, Vec3};
use dust_engine::glow::{self, HasContext};
use std::f32::consts::TAU;

#[derive(Clone, Copy)]
pub struct Fx {
    pub pos: Vec3,
    pub vel: Vec3,
    pub life: f32,
    pub max: f32,
    pub size: f32,
    pub color: [f32; 3],
}

pub struct Camera {
    pub pos: Vec3,
    pub target: Vec3,
    pub shake: f32,
    /// Where the dreamer looks: turned (0 = north, -z) and tilted (up is positive).
    pub yaw: f32,
    pub pitch: f32,
    /// Field of view in degrees (photo mode zooms by narrowing it).
    pub fov: f32,
    /// The head's bob as you walk, so the eyes feel carried.
    pub bob: f32,
    /// Degrees the view widens by while you dash.
    pub kick: f32,
    /// The field of view the player picked in settings (photo mode and flashbacks set `fov` themselves).
    pub base_fov: f32,
}

/// The dreamer's eye height, and a small dreamer's.
pub const EYE_HEIGHT: f32 = 1.55;
pub const EYE_HEIGHT_TINY: f32 = 0.55;
pub const FOV: f32 = 75.0;
/// How far you can look up and down.
pub const PITCH_LIMIT: f32 = 1.35;

impl Camera {
    pub fn new() -> Camera {
        Camera { pos: Vec3::new(0.0, EYE_HEIGHT, 0.0), target: Vec3::new(0.0, EYE_HEIGHT, -1.0), shake: 0.0, yaw: 0.0, pitch: 0.0, fov: FOV, bob: 0.0, kick: 0.0, base_fov: FOV }
    }

    /// Turn and tilt the head, within limits.
    pub fn look(&mut self, dyaw: f32, dpitch: f32) {
        self.yaw = (self.yaw + dyaw).rem_euclid(TAU);
        self.pitch = (self.pitch + dpitch).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    /// Where the eyes look, in 3D.
    pub fn look_dir(&self) -> Vec3 {
        let (s, c) = self.pitch.sin_cos();
        Vec3::new(self.yaw.sin() * c, s, -self.yaw.cos() * c)
    }

    /// Look out of the dreamer's eyes, standing at `p`.
    pub fn eyes(&mut self, p: Vec3, tiny: bool) {
        let h = if tiny { EYE_HEIGHT_TINY } else { EYE_HEIGHT };
        self.pos = p + Vec3::Y * (h + self.bob);
        self.target = self.pos + self.look_dir() * 6.0;
        self.fov = self.base_fov + self.kick;
    }

    /// Where the camera faces, flat on the ground.
    pub fn ground_fwd(&self) -> Vec3 {
        Vec3::new(self.yaw.sin(), 0.0, -self.yaw.cos())
    }

    pub fn view(&self, t: f32) -> Mat4 {
        let s = self.shake;
        let j = Vec3::new((t * 53.0).sin(), (t * 71.0).cos() * 0.6, (t * 47.0).sin()) * s * 0.08;
        Mat4::look_at_rh(self.pos + j, self.target + j, Vec3::Y)
    }
    pub fn proj(&self, aspect: f32) -> Mat4 {
        Mat4::perspective_rh(self.fov.to_radians(), aspect, 0.15, 260.0)
    }
}

/// The dream shot as claymation from end to end (the trial: the Garden). Everywhere else only
/// the things standing about are clay. Debug: DREAMSCAPE_CLAYLEVEL=Theme picks another dream
/// for it, or `none`.
pub fn clay_level(sim: &Sim) -> bool {
    static PICK: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    match PICK.get_or_init(|| std::env::var("DREAMSCAPE_CLAYLEVEL").ok()) {
        Some(name) => format!("{:?}", sim.dream.theme).eq_ignore_ascii_case(name),
        None => sim.dream.theme == crate::dream::Theme::Garden,
    }
}

/// Exit colours, so you can tell them apart across the dream.
/// Errand marks and the sign over someone with an errand.
pub const QUEST_COL: [f32; 3] = [0.75, 0.5, 1.0];
pub const EXIT_COLORS: [[f32; 3]; 3] = [[0.6, 0.95, 1.0], [1.0, 0.6, 0.95], [1.0, 0.9, 0.5]];
/// The same three exits for colour-blind eyes: sky blue, orange and white differ in brightness as well as hue.
pub const EXIT_COLORS_SAFE: [[f32; 3]; 3] = [[0.35, 0.7, 1.0], [1.0, 0.55, 0.0], [0.97, 0.97, 0.97]];
static COLOR_SAFE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Settings > COLOUR-SAFE MARKERS turns this on.
pub fn set_color_safe(on: bool) {
    COLOR_SAFE.store(on, std::sync::atomic::Ordering::Relaxed);
}
/// The colour of plain exit `i`, honouring the colour-safe setting.
pub fn plain_exit_color(i: usize) -> [f32; 3] {
    if COLOR_SAFE.load(std::sync::atomic::Ordering::Relaxed) { EXIT_COLORS_SAFE[i % 3] } else { EXIT_COLORS[i % 3] }
}

/// An exit's colour: the kind of dream behind it, or one of three when they are all ordinary.
/// A floor paler than this burns to flat white under a bright sky and your own light
/// (ice, snow, cloud): keep its hue, cap how light it is.
pub fn tame_floor(c: [f32; 3]) -> [f32; 3] {
    let lum = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
    if lum > 0.6 { scale3(c, 0.6 / lum) } else { c }
}

pub fn exit_color(sim: &Sim, i: usize) -> [f32; 3] {
    match sim.dream.exits.get(i).map(|e| e.door) {
        Some(crate::route::Door::Plain) | None => plain_exit_color(i),
        Some(d) => d.color(),
    }
}

/// How far each kind of giant's face is above its root (in its own scale).
const FACE: [f32; 5] = [-14.0, -22.0, -21.0, -19.5, -4.0];

/// Debug: DREAMSCAPE_GIANT_VIEW=rise,tilt,turn lifts the camera `rise` and looks out tilted
/// down by `tilt` and turned by `turn` radians, for portraits of a giant stood there with DREAMSCAPE_GIANT.
fn giant_view_cfg() -> Option<(f32, f32, f32)> {
    static V: std::sync::OnceLock<Option<(f32, f32, f32)>> = std::sync::OnceLock::new();
    *V.get_or_init(|| {
        std::env::var("DREAMSCAPE_GIANT_VIEW").ok().map(|v| {
            let mut it = v.split(',').map(|x| x.trim().parse::<f32>().ok());
            (it.next().flatten().unwrap_or(30.0), it.next().flatten().unwrap_or(0.0), it.next().flatten().unwrap_or(0.0))
        })
    })
}

fn giant_view_on() -> bool {
    giant_view_cfg().is_some()
}

fn giant_view(cam: &Camera) -> Option<(Vec3, Vec3)> {
    let (rise, tilt, turn) = giant_view_cfg()?;
    let y = cam.yaw + turn;
    let f = Vec3::new(y.sin(), 0.0, -y.cos());
    Some((cam.pos + Vec3::Y * rise, (f * tilt.cos() - Vec3::Y * tilt.sin()).normalize()))
}

fn hash2(x: i32, z: i32) -> f32 {
    let h = (x.wrapping_mul(374_761_393) ^ z.wrapping_mul(668_265_263)) as u32;
    let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) % 10_000) as f32 / 10_000.0
}

/// How tall a wall is in each style.
fn wall_h(style: Style, cx: i32, cz: i32) -> f32 {
    let k = hash2(cx * 3 + 1, cz * 7 + 2);
    match style {
        Style::Uncanny => 2.6 + k * 2.2,
        Style::Vast => 3.0 + k * k * 6.0,
        Style::Playful => 2.2 + k * 1.4,
        Style::Spirit => 3.0 + k * 1.2,
        Style::Trippy => 3.2,
    }
}

pub struct Scene {
    /// The basement's music box is playing (main sets it each frame).
    pub music_box_on: bool,
    pub gfx: Gfx,
    pub fx: Vec<Fx>,
    rise: f32,
    pub dark: f32,
    /// How dark the world is beyond your sight (0 = not at all).
    pub spot_k: f32,
    /// The look of this dream's mood (set each frame by the caller).
    pub mood: crate::mood::Mood,
    last_dream: u64,
    /// What each giant out in the fog makes of you (see `notice`).
    giants: std::cell::RefCell<[crate::notice::Attention; 3]>,
    /// Frame time of the render in hand, for the slow things drawn in `&self` code.
    frame_dt: f32,
    /// The guide thread, and whether the settings want it drawn.
    pub show_thread: bool,
    thread: std::cell::RefCell<ThreadState>,
}

/// The thread's cached walk, and how hard it is tugging (smoothed).
#[derive(Default)]
struct ThreadState {
    key: Option<((i32, i32), (i32, i32), usize)>,
    route: Vec<Vec3>,
    away: f32,
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
fn scale3(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

impl Scene {
    pub fn new(gl: &glow::Context) -> anyhow::Result<Scene> {
        Ok(Scene { music_box_on: false, gfx: Gfx::new(gl)?, fx: vec![], rise: 0.0, dark: 0.0, spot_k: 0.0, mood: Default::default(), last_dream: u64::MAX, giants: Default::default(), frame_dt: 0.0, show_thread: true, thread: Default::default() })
    }

    pub fn burst(&mut self, pos: Vec3, color: [f32; 3], n: usize, speed: f32, seed: u32) {
        for i in 0..n {
            let a = (i as f32 + seed as f32 * 0.37) * 2.399;
            let up = ((i * 7 + seed as usize) % 5) as f32 / 5.0;
            let v = Vec3::new(a.cos(), 0.6 + up, a.sin()) * speed * (0.4 + up);
            self.fx.push(Fx { pos, vel: v, life: 0.7, max: 0.7, size: 0.18, color });
        }
        if self.fx.len() > 600 {
            let n = self.fx.len() - 600;
            self.fx.drain(0..n);
        }
    }

    pub fn react(&mut self, sim: &Sim, ev: Ev) {
        // Bursts that are yours bloom a step ahead of your eyes, where you can see them.
        let ahead = Vec3::new(sim.last_view.x, 0.0, sim.last_view.y).normalize_or_zero();
        let ahead = if ahead == Vec3::ZERO { Vec3::new(sim.p.dir.x, 0.0, sim.p.dir.y).normalize_or_zero() } else { ahead };
        let p = sim.p.pos + Vec3::Y * 0.9 + ahead * 1.8;
        let acc = sim.look_spec().accent;
        match ev {
            Ev::Hit => self.burst(p, [1.0, 0.3, 0.3], 14, 4.0, 1),
            Ev::Jump => self.burst(sim.p.pos + Vec3::Y * 0.1, [0.9, 0.9, 1.0], 5, 1.5, 2),
            Ev::Land => self.burst(sim.p.pos + Vec3::Y * 0.1, [0.8, 0.8, 0.9], 6, 2.0, 3),
            Ev::Shard => self.burst(p, [0.5, 1.0, 1.0], 28, 5.0, 4),
            Ev::Sigil => self.burst(p, [1.0, 0.4, 0.4], 22, 5.0, 5),
            Ev::Piece => self.burst(p, [0.6, 1.0, 1.0], 22, 5.0, 14),
            Ev::Unsealed => {
                if let Some(h) = sim.dream.hub {
                    let (x, z) = Dream::center(h);
                    self.burst(Vec3::new(x, 1.5, z), [0.8, 0.6, 1.0], 40, 7.0, 15);
                }
            }
            Ev::Cache(_) => self.burst(p, [1.0, 0.85, 0.3], 30, 5.5, 16),
            Ev::Token => self.burst(p, acc, 14, 3.5, 17),
            Ev::Wish => self.burst(p, acc, 40, 6.0, 18),
            Ev::Lantern => self.burst(p + Vec3::Y, [1.0, 0.8, 0.4], 18, 3.0, 19),
            Ev::Spring => self.burst(sim.p.pos, [1.0, 1.0, 1.0], 10, 3.0, 20),
            Ev::Kill => self.burst(p + Vec3::Z * -1.0, [0.8, 0.5, 1.0], 20, 4.5, 6),
            Ev::StrikeHit => self.burst(p, [1.0, 1.0, 0.6], 8, 4.0, 7),
            Ev::Ability(_) => self.burst(p, acc, 16, 3.5, 8),
            Ev::Calm => self.burst(p, [0.6, 0.9, 1.0], 12, 3.0, 9),
            Ev::Calmed(_) => {
                // The fear comes undone into pale, warm fragments, rising.
                if let Some(f) = sim.foes.iter().filter(|f| f.dead && f.calm >= 1.0).max_by(|a, b| a.unravel.total_cmp(&b.unravel)) {
                    self.burst(f.pos + Vec3::Y * 1.0, [1.0, 0.9, 0.6], 34, 3.5, 40);
                    self.burst(f.pos + Vec3::Y * 1.4, [0.7, 0.9, 1.0], 18, 2.5, 41);
                }
            }
            Ev::ShadowGone => {
                if let Some(m) = sim.shadow_motes.first() {
                    self.burst(m.pos + Vec3::Y * 0.8, [0.6, 0.45, 1.0], 26, 3.0, 42);
                }
            }
            Ev::Teleported => self.burst(p, [1.0, 0.6, 1.0], 20, 4.0, 10),
            Ev::Befriend => self.burst(p + Vec3::Y, [1.0, 0.75, 0.9], 12, 2.5, 34),
            Ev::Keepsake => self.burst(p, [0.75, 0.9, 1.0], 26, 4.5, 35),
            Ev::Gift(_) => self.burst(p + Vec3::Y, [1.0, 0.95, 0.7], 30, 4.0, 36),
            Ev::Shift => self.burst(p + Vec3::Y, acc, 36, 6.0, 31),
            Ev::Turn(_) => self.burst(p + Vec3::Y, acc, 60, 9.0, 37),
            Ev::Flee => self.burst(sim.shard_pos, [0.6, 1.0, 1.0], 26, 6.0, 38),
            Ev::AirStep => self.burst(p, [0.85, 0.97, 1.0], 28, 3.5, 40),
            Ev::Hands => self.burst(p + Vec3::Y, [1.0, 0.93, 0.7], 34, 3.0, 41),
            Ev::Rise => self.burst(p, [0.8, 0.95, 1.0], 30, 5.0, 32),
            Ev::Sink => self.burst(p + Vec3::Y * 2.0, [0.5, 0.4, 0.8], 24, 4.0, 33),
            Ev::Quest(crate::quests::QuestEv::Done(..)) => self.burst(p + Vec3::Y, QUEST_COL, 40, 6.0, 34),
            Ev::Quest(_) => self.burst(p + Vec3::Y, QUEST_COL, 22, 4.5, 35),
            Ev::Reached => self.burst(sim.portal_pos() + Vec3::Y, [1.0, 1.0, 1.0], 30, 6.0, 11),
            Ev::Fell | Ev::Woke => self.burst(p, [0.7, 0.3, 0.9], 20, 4.0, 12),
            Ev::BossHurt | Ev::BossDown => {
                if let Some(b) = &sim.boss {
                    self.burst(b.pos + Vec3::Y, [1.0, 0.8, 0.4], 26, 5.0, 13)
                }
            }
            _ => {}
        }
    }

    pub fn render(&mut self, gl: &glow::Context, sim: &Sim, cam: &Camera, aspect: f32, internal: (f32, f32), t: f32, dt: f32, settings_motion: bool, dream_t: f32) {
        // The claymation dream is shot on twos: everything in it moves twelve poses a second.
        let clay_world = clay_level(sim);
        // On twos, and hand-timed: now and then a pose is held one frame longer.
        let t = if clay_world {
            let f = (t * 12.0).floor();
            let held = hash2(f as i32, 77) < 0.18;
            (f - held as i32 as f32) / 12.0
        } else {
            t
        };
        let mut spec = sim.look_spec();
        if clay_world {
            // Plasticine colours: chosen, a little chalky and soft, never neon; the sky a
            // painted backdrop, lighter than the night it stands for.
            let chalk = |c: [f32; 3], lift: f32| {
                let l = c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
                [(l + (c[0] - l) * 0.6) * 0.8 + lift, (l + (c[1] - l) * 0.6) * 0.8 + lift, (l + (c[2] - l) * 0.6) * 0.8 + lift]
            };
            spec.floor = chalk(spec.floor, 0.14);
            spec.wall = chalk(spec.wall, 0.12);
            spec.accent = chalk(spec.accent, 0.1);
            spec.fog = chalk(spec.fog, 0.16);
            spec.sky_top = chalk(spec.sky_top, 0.1);
            // A tabletop set under studio lamps: a painted daytime backdrop and warm air,
            // never the dark of a night dream.
            spec.fog = [0.9, 0.84, 0.74];
            spec.sky_top = [0.55, 0.72, 0.9];
        }
        // The stage of the night colours the fog and the sky, and thickens or thins the air.
        let feel = crate::sleep::feel(sim.sleep_units(), t);
        if !clay_world {
            let dress = |c: [f32; 3]| {
                let c = mix(c, feel.tint, feel.tint_k);
                [(c[0] * feel.light).min(1.0), (c[1] * feel.light).min(1.0), (c[2] * feel.light).min(1.0)]
            };
            spec.fog = dress(spec.fog);
            spec.sky_top = dress(spec.sky_top);
        }
        self.frame_dt = dt;
        let id = sim.dream.seed ^ sim.dream.depth as u64;
        if id != self.last_dream {
            self.last_dream = id;
            let tiled = matches!(spec.feature, Feature::Crumble | Feature::Dissolve | Feature::Sinking) || sim.basement.is_some();
            if tiled {
                self.gfx.set_grounds(gl, vec![]);
            } else {
                let wr = |st: Style| match st {
                    Style::Uncanny => (0.1, 0.04),
                    Style::Vast => (0.2, 0.16),
                    Style::Playful => (0.16, 0.12),
                    Style::Spirit => (0.18, 0.1),
                    Style::Trippy => (0.22, 0.14),
                };
                let seed = sim.dream.seed;
                let data = if sim.dream.planes.is_empty() {
                    let (wob, roll) = if sim.final_room { (0.0, 0.0) } else { wr(sim.look().style()) };
                    vec![Some(crate::ground::build(&sim.dream.grid, seed, wob, roll))]
                } else {
                    sim.dream.planes.iter().enumerate().map(|(i, p)| {
                        let (wob, roll) = wr(p.look.style());
                        Some(crate::ground::build(&p.grid, seed + i as u64 * 31, wob, roll))
                    }).collect()
                };
                self.gfx.set_grounds(gl, data);
            }
            self.rise = if settings_motion { 1.0 } else { 0.0 };
            self.fx.clear();
        }
        self.rise = (self.rise + dt * 0.9).min(1.0);
        let rise = if settings_motion { 1.0 } else { smooth(self.rise) };

        let mood = spec.mood;
        let pulse = if mood.bpm > 0.0 { let ph = (t * mood.bpm / 60.0).fract(); (1.0 - ph * 4.0).max(0.0) } else { 0.0 };
        // Night shift: the lights cut out for a couple of seconds.
        let target_dark = if sim.mods.has_twist(Twist::NightShift) && (dream_t % 8.0) > 6.0 { 1.0 } else { 0.0 };
        self.dark += (target_dark - self.dark) * (1.0 - (-dt * 10.0).exp());
        let sight = sim.sight();
        let blackout = sim.mods.has_twist(Twist::Blackout);
        let dim = 1.0 - 0.9 * self.dark;
        let fog_end = (sight * 1.6).max(11.0) * (1.0 - 0.6 * self.dark);
        let fog_start = fog_end * if blackout { 0.2 } else { 0.35 };
        let fog = mix(spec.fog, [0.0, 0.0, 0.0], self.dark * 0.9);
        // Beyond your sight the dream is dark, as in the first one.
        let style = sim.look().style();
        // The pool of sight in the dark is the uncanny dreams' own; open skies stay open.
        let spot_k = if clay_world { 0.0 } else { self.spot_k } * match style {
            Style::Uncanny | Style::Trippy => 1.0,
            Style::Spirit => 0.6,
            Style::Playful => 0.4,
            Style::Vast => 0.25,
        };
        let fog_end = fog_end * if style == Style::Vast { 1.6 } else { 1.0 } * if clay_world { 2.2 } else { feel.fog };
        // Sight is measured from the dreamer, the fog from the eyes: push the fog back by any
        // gap between them (none while you play; photo mode and flashbacks may move the camera).
        let cam_back = Vec2::new(cam.pos.x - sim.p.pos.x, cam.pos.z - sim.p.pos.z).length();
        let (fog_start, fog_end) = (fog_start + cam_back, fog_end + cam_back);
        let fog = scale3(fog, 1.0 - 0.9 * spot_k);

        let mut lights = vec![];
        // Your own small light. Nightmare floors are pale and their grade is hard, so it burns low there.
        let fl = spec.floor;
        let lum = fl[0] * 0.3 + fl[1] * 0.55 + fl[2] * 0.15;
        // A pale floor (ice, snow, cloud) under your own light glares: dim it on bright floors.
        let glare = (1.25 - lum).clamp(0.45, 1.0);
        let own = if sim.dream.nightmare { 0.5 } else { 0.9 * glare };
        lights.push((sim.p.pos + Vec3::new(0.0, 2.4, 0.0), 11.0, scale3([1.0, 0.85, 0.6], own)));
        if !sim.shard_taken {
            lights.push((sim.shard_pos, if blackout { 24.0 } else { 9.0 }, scale3(if sim.shard_sealed() { [0.8, 0.6, 1.0] } else { [0.3, 0.9, 1.0] }, glare)));
        }
        for (i, c) in sim.dream.lanterns.iter().enumerate() {
            if sim.lit[i] {
                let (x, z) = Dream::center(*c);
                if (Vec3::new(x, 0.0, z) - sim.p.pos).length() < 30.0 {
                    lights.push((Vec3::new(x, 2.6, z), 12.0, [1.0, 0.8, 0.45]));
                }
            }
        }
        if sim.portal_open() {
            lights.push((sim.portal_pos() + Vec3::Y * 1.5, 10.0, if sim.dream.nightmare { [1.0, 0.8, 0.5] } else { [0.6, 0.9, 1.0] }));
        }
        for (i, s) in sim.dream.sigils.iter().enumerate() {
            if !sim.sigils_taken[i] {
                let c = Dream::center(*s);
                lights.push((Vec3::new(c.0, 1.5, c.1), 7.0, [0.8, 0.12, 0.12]));
            }
        }
        for m in &sim.motes {
            lights.push((m.pos + Vec3::Y, 4.0, [0.5, 0.8, 1.0]));
        }
        // The last dream: the room's own ceiling lights, evenly spaced.
        if let Some(b) = sim.basement.as_ref() {
            for (at, r, c) in b.lights(sim.p.pos, 11) {
                lights.push((at, r, c));
            }
        }
        if sim.final_room {
            let g = &sim.dream.grid;
            for x in (3..g.w - 2).step_by(5) {
                let c = crate::place::world((x, g.h / 2));
                lights.push((c + Vec3::Y * 3.0, 13.0, [1.0, 0.86, 0.62]));
            }
        }
        // The lamps of your place burn warm.
        for pp in sim.place_props.iter().filter(|p| p.motif == crate::place::Motif::Lamp) {
            let at = crate::place::world(pp.cell);
            if (at - sim.p.pos).length() < 26.0 {
                lights.push((at + Vec3::Y * 3.2, 9.0, [1.0, 0.82, 0.5]));
            }
        }
        for m in &sim.shadow_motes {
            lights.push((m.pos + Vec3::Y * 0.6, 2.5, [0.6, 0.45, 1.0]));
        }
        lights.truncate(14);
        if clay_world {
            // On a model set the little lamps are warm practicals, gentle, not coloured floods.
            for l in lights.iter_mut() {
                l.2 = scale3(mix(l.2, [1.0, 0.84, 0.62], 0.75), 0.55);
            }
        }

        // Every dream folds its own texture a little differently, and now and then wears a stranger one.
        let (pattern, warp, loud) = {
            let mut r = crate::rng::Rng::new(sim.dream.seed ^ 0x57A7_E0F1);
            let pat = if spec.pattern > 0 && r.chance(0.4) { if r.chance(0.35) { 20 } else { 1 + r.below(20) as i32 } } else { spec.pattern };
            let amt = if r.chance(0.7) { r.range(0.05, 0.32) } else { 0.0 };
            static FORCE: std::sync::OnceLock<Option<i32>> = std::sync::OnceLock::new();
            let force = *FORCE.get_or_init(|| std::env::var("DREAMSCAPE_PAT").ok().and_then(|v| v.parse().ok()));
            (force.unwrap_or(pat), [(amt + feel.warp).min(0.6), r.range(0.6, 2.4), r.range(0.0, 6.28)], pat != spec.pattern && r.chance(0.6))
        };
        let mut view = cam.view(t);
        // Debug (DREAMSCAPE_GIANT_VIEW): a camera lifted clear of the islands, for portraits of the giants.
        let giant_view = giant_view(cam);
        if let Some((p, d)) = giant_view {
            view = Mat4::look_at_rh(p, p + d, Vec3::Y);
        }
        if sim.mods.has_twist(Twist::Inverted) || spec.feature == Feature::Upside {
            view = Mat4::from_rotation_z(std::f32::consts::PI) * view;
        }
        // A strange texture may take the opposite colour for its second tone.
        let accent = if loud { [0.8 * (1.0 - spec.floor[0]), 0.8 * (1.0 - spec.floor[1] * 0.8), 0.8 * (1.0 - spec.floor[2])] } else { spec.accent };
        let (pal, pal_n, bands, nk, waves) = {
            let mut r = crate::rng::Rng::new(sim.dream.seed ^ 0x7199_1CE5);
            let hue = |h: f32| -> [f32; 3] {
                let f = |n: f32| { let k = (n + h * 6.0) % 6.0; 0.25 + 0.75 * (k.min(4.0 - k)).clamp(0.0, 1.0) };
                [f(5.0), f(3.0), f(1.0)]
            };
            let mut p = [[0.0f32; 3]; 5];
            p[0] = tame_floor(spec.floor); p[1] = accent;
            let n = 3 + r.below(3);
            let h0 = r.f();
            for i in 2..5 {
                p[i] = if r.chance(0.4) { hue(r.f()) } else { hue((h0 + 0.17 * i as f32 + 0.5 * (i % 2) as f32) % 1.0) };
            }
            let mut w = [[0.0f32; 3]; 4];
            for k in 0..4 {
                let (mut a, mut b) = (r.below(7) as i32 - 3, r.below(7) as i32 - 3);
                if a == 0 && b == 0 { a = 1; b = 2; }
                w[k] = [a as f32 * 6.2832, b as f32 * 6.2832, r.range(0.0, 6.28)];
            }
            (p, n as i32, r.range(1.5, 4.5), [2.0 + r.below(3) as f32, 2.0 + r.below(3) as f32], w)
        };
        let frame = Frame {
            pal, pal_n, bands, nk, waves,
            view, proj: cam.proj(aspect), time: t, sun: Vec3::new(0.35, 1.0, 0.5),
            // The clay set's key is a warm studio lamp.
            sun_color: if clay_world { scale3([1.0, 0.9, 0.75], 0.62 * dim) } else { scale3(mix(match style { Style::Spirit => [1.0, 0.8, 0.6], Style::Vast => [1.0, 0.95, 0.85], Style::Uncanny => [0.85, 0.85, 0.9], _ => [0.9, 0.9, 1.0] }, spec.accent, 0.2), 0.55 * dim * if style == Style::Vast { 1.1 } else { 1.0 }) },
            // A stop-motion set is lit brighter than it would look by eye.
            ambient: scale3(mix(spec.fog, [0.5, 0.5, 0.6], 0.5), (0.52 * dim + 0.04) * if clay_world { 1.3 } else { 1.0 }),
            fog_color: fog, fog_start, fog_end, snap: if clay_world { [0.0, 0.0] } else { self.mood.snap(internal) }, accent,
            pattern, warp, spot: [sim.p.pos.x, sim.p.pos.z, (sight * 1.05).max(8.0), spot_k], glow: mood.glow, breathe: if sim.mods.has_twist(Twist::Breathing) { 1.0 } else { mood.breathe }, rise,
            pulse, lights, style: self.mood.shader_mode(), style_k: self.mood.k,
        };
        unsafe {
            gl.clear_color(fog[0], fog[1], fog[2], 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }
        let g = &self.gfx;
        let dk = 1.0 - 0.9 * spot_k;
        g.draw_sky(gl, &frame, scale3(mix(spec.fog, [1.0, 1.0, 1.0], 0.15), dk), scale3(spec.sky_top, dk), if spec.sky { 1.0 } else { 0.4 });
        g.begin_meshes(gl, &frame);
        let (giant_cam, look) = giant_view.unwrap_or((cam.pos, (cam.target - cam.pos).normalize_or_zero()));
        // The last dream is a plain room: no giants, no floating fragments.
        if !sim.final_room && sim.basement.is_none() {
            if clay_world {
                self.gfx.set_clay_parts(gl, 0.9, 0.6);
            }
            self.draw_sky_pieces(gl, sim, &spec, t);
            self.draw_colossi(gl, sim, &spec, t, giant_cam, look);
            self.draw_fragments(gl, sim, &spec, t);
        }
        // Draw everything the fog has not swallowed yet (the camera is within cam_back of the dreamer).
        let far = fog_end + cam_back;
        // In the claymation dream the ground and the walls are clay too, pressed but still.
        self.gfx.set_clay_parts(gl, if clay_world { 0.8 } else { 0.0 }, 0.0);
        self.draw_cells(gl, sim, &spec, t, far);
        // Most of what stands about in a dream is modelling clay, pressed with thumbs and a
        // little wobbly: props, pickups, foes, the real place, the basement's things, people
        // and critters. The ground, walls, sky, giants and your shadow stay as they are.
        self.draw_clay_shadows(gl, sim, far);
        self.gfx.set_clay(gl, if clay_world { 1.0 } else { 0.7 });
        self.draw_props(gl, sim, &spec, t, far);
        self.gfx.set_clay(gl, 1.0);
        self.draw_objects(gl, sim, &spec, t, dream_t, far);
        self.draw_foes(gl, sim, &spec, t);
        self.gfx.set_clay(gl, 0.8);
        self.draw_place(gl, sim, &spec, t, far);
        self.draw_basement(gl, sim, &spec, t, far);
        self.gfx.set_clay(gl, if clay_world { 0.6 } else { 0.0 });
        self.draw_shadow(gl, sim, t);
        self.gfx.set_clay(gl, 1.0);
        self.draw_beings(gl, sim, &spec, t, far);
        self.draw_dreamers(gl, sim, t, far);
        self.gfx.set_clay(gl, 0.0);
        self.draw_player(gl, sim, t, settings_motion);
        // The sea, the wind and the doors.
        {
            let spec = sim.look_spec();
            let w = sim.dream.grid.w as f32 * CELL;
            let h = sim.dream.grid.h as f32 * CELL;
            if spec.feature == Feature::Tide {
                let (c, hw) = sim.tide_band();
                self.gfx.set_blend(gl, true);
                self.gfx.draw(gl, Mesh::Cube, &xform(Vec3::new(w * 0.5, 0.45 + 0.05 * (t * 2.0).sin(), c), Vec3::new(w, 0.5, hw * 2.0)), &Look::glow([0.4, 0.8, 1.0], 0.7).alpha(0.38));
                self.gfx.set_blend(gl, false);
            }
            if spec.feature == Feature::Gale {
                let push = sim.gale_push();
                if push.abs() > 0.05 {
                    self.gfx.set_blend(gl, true);
                    let a = (push.abs() / 3.4).min(1.0);
                    for i in 0..24 {
                        let f = i as f32;
                        let x = (f * 7.31 + 3.0).rem_euclid(w);
                        let z0 = (f * 13.7).rem_euclid(h);
                        let z = (z0 + t * push.signum() * 14.0 * (0.6 + (f * 0.37).fract())).rem_euclid(h);
                        self.gfx.draw(gl, Mesh::Cube, &xform(Vec3::new(x, 0.8 + (f * 0.53).fract() * 2.5, z), Vec3::new(0.06, 0.06, 2.4)), &Look::glow([1.0, 1.0, 0.9], 1.2).alpha(0.5 * a));
                    }
                    self.gfx.set_blend(gl, false);
                }
            }
            if !sim.dream.pads.is_empty() {
                self.gfx.set_blend(gl, true);
                for (i, &(a, b)) in sim.dream.pads.iter().enumerate() {
                    let col = if i == 0 { [0.6, 0.9, 1.0] } else { [1.0, 0.7, 0.4] };
                    for c in [a, b] {
                        let (cx, cz) = Dream::center(c);
                        let pulse = 1.0 + 0.1 * (t * 3.0 + i as f32).sin();
                        self.gfx.draw(gl, Mesh::Torus, &xform_rot(Vec3::new(cx, 0.08, cz), Vec3::new(1.9 * pulse, 1.9 * pulse, 0.2), 0.0, std::f32::consts::FRAC_PI_2, 0.0), &Look::glow(col, 1.6).alpha(0.8));
                        self.gfx.draw(gl, Mesh::Cylinder, &xform(Vec3::new(cx, 1.2, cz), Vec3::new(1.1, 2.4, 1.1)), &Look::glow(col, 1.0).alpha(0.18));
                    }
                }
                self.gfx.set_blend(gl, false);
            }
        }
        if let Some(gp) = sim.echo_ghost() {
            self.gfx.set_blend(gl, true);
            self.gfx.draw(gl, Mesh::Octahedron, &xform_rot(gp + Vec3::Y * 1.0, Vec3::new(0.9, 1.25, 0.9), t * 1.2, 0.0, 0.0), &Look::glow([0.6, 0.8, 1.0], 1.4).alpha(0.4));
            self.gfx.set_blend(gl, false);
        }
        self.draw_thread(gl, sim, &spec, cam, t);
        // Particles.
        g.set_blend(gl, true);
        let mut i = 0;
        while i < self.fx.len() {
            let f = &mut self.fx[i];
            f.life -= dt;
            f.pos += f.vel * dt;
            f.vel.y -= 6.0 * dt;
            if f.life <= 0.0 {
                self.fx.swap_remove(i);
                continue;
            }
            // Bursts happen where you stand, which in first person is inside your head:
            // fade a spark out as it nears the eye instead of filling the view with it.
            let near = ((f.pos.distance(cam.pos) - 0.9) / 1.8).clamp(0.0, 1.0);
            let a = (f.life / f.max).clamp(0.0, 1.0) * near;
            let s = f.size * (0.4 + a);
            if a > 0.01 {
                g.draw(gl, Mesh::Cube, &xform_rot(f.pos, Vec3::splat(s), t * 3.0 + i as f32, 0.6, 0.0), &Look::glow(f.color, 1.5).alpha(a));
            }
            i += 1;
        }
        // Drifting motes of the dream's own colour.
        let n = (14.0 + 40.0 * mood.glow) as usize;
        let c0 = sim.p.pos;
        for k in 0..n {
            let kf = k as f32;
            let a = kf * 2.399 + t * 0.05 * (1.0 + (k % 3) as f32);
            let r = 3.0 + (kf * 1.7) % (sight * 0.8);
            let y = 0.5 + ((kf * 0.61 + t * (0.2 + 0.05 * (k % 4) as f32)) % 6.0);
            let p = Vec3::new(c0.x + a.cos() * r, y, c0.z + a.sin() * r);
            g.draw(gl, Mesh::Cube, &xform(p, Vec3::splat(0.07 + 0.05 * (k % 3) as f32)), &Look::glow(spec.accent, 1.2).alpha(0.7));
        }
        g.set_blend(gl, false);
    }

    /// The thread: a faint glowing line laid along the ground from the dreamer toward the one
    /// current goal, following the walkable way, fading out after a few strides, motes
    /// streaming along it. When you turn your back on the goal it brightens and tugs.
    fn draw_thread(&self, gl: &glow::Context, sim: &Sim, spec: &Spec, cam: &Camera, t: f32) {
        use crate::guide;
        if !self.show_thread {
            return;
        }
        let Some((_, goal)) = sim.next_step() else { return };
        let me = sim.p.pos;
        let flat = |v: Vec3| Vec2::new(v.x, v.z);
        let dist = (flat(goal) - flat(me)).length();
        if dist < 3.0 {
            return;
        }
        let fwd = cam.ground_fwd();
        let rel = guide::rel_angle(flat(fwd), flat(me), flat(goal));
        let mut st = self.thread.borrow_mut();
        let k = 1.0 - (-self.frame_dt * 3.5).exp();
        st.away += (guide::away(rel) - st.away) * k;
        let away = st.away;
        let y = 0.5;
        let from = Vec3::new(me.x, y, me.z);
        let goal = Vec3::new(goal.x, y, goal.z);
        // The walk: re-found only when you or the goal change cell.
        let cell = |p: Vec3| crate::sim::cell_of(p.x, p.z);
        let key = (cell(me), cell(goal), sim.plane);
        if st.key != Some(key) {
            let grid = sim.dream.planes.get(sim.plane).map_or(&sim.dream.grid, |p| &p.grid);
            st.route = guide::route(grid, from, goal);
            st.key = Some(key);
        }
        let pts = guide::thread_points(from, &st.route, goal, guide::THREAD_LEN, guide::THREAD_STEP);
        drop(st);
        if pts.len() < 2 {
            return;
        }
        let tug = if away > 0.02 { 0.5 + 0.5 * (t * 5.5).sin() } else { 0.0 };
        let col = mix(spec.accent, [1.0, 0.92, 0.72], 0.55);
        let total = pts.last().map_or(0.0, |p| p.1);
        // Lift the points off the line: a slow ripple down the thread, wilder when it tugs.
        let amp = 0.12 + 0.5 * away;
        let lifted: Vec<(Vec3, f32)> = pts
            .iter()
            .enumerate()
            .map(|(i, &(p, s))| {
                let nxt = pts[(i + 1).min(pts.len() - 1)].0 - pts[i.saturating_sub(1)].0;
                let side = Vec3::new(-nxt.z, 0.0, nxt.x).normalize_or_zero();
                let grow = (s / 4.0).min(1.0);
                let sway = (s * 0.55 - t * (1.4 + 2.2 * away)).sin() * amp * grow;
                (p + side * sway + Vec3::Y * (0.12 * (s * 0.8 - t * 1.6).sin() * grow + 0.08 * away * tug), s)
            })
            .collect();
        let fade = |s: f32| (1.0 - s / guide::THREAD_LEN).max(0.0).powf(1.25) * (s / 1.8).min(1.0);
        let kit = crate::models::Kit { g: &self.gfx, gl };
        let g = &self.gfx;
        g.set_blend(gl, true);
        g.set_fog_cap(gl, 0.4);
        let base = 0.5 + 0.45 * away * (0.65 + 0.35 * tug);
        for w in lifted.windows(2) {
            let a = fade(w[0].1) * base;
            if a < 0.01 {
                continue;
            }
            let r = 0.06 + 0.05 * away * (0.5 + tug);
            kit.limb(Mesh::Cylinder, w[0].0, w[1].0, r, &Look::glow(col, 1.6 + 1.2 * away).alpha(a));
            // A soft halo round it, so it reads as light and not as a wire.
            kit.limb(Mesh::Cylinder, w[0].0, w[1].0, r * 3.4, &Look::glow(col, 1.2).alpha(a * 0.2));
        }
        // Motes stream along it toward the goal.
        let n = 7;
        for m in 0..n {
            let s = guide::mote_at(m, n, t * (1.0 + 1.5 * away), total);
            let Some(i) = lifted.windows(2).position(|w| w[1].1 >= s) else { continue };
            let (a, b) = (lifted[i], lifted[i + 1]);
            let u = ((s - a.1) / (b.1 - a.1).max(1e-3)).clamp(0.0, 1.0);
            let p = a.0.lerp(b.0, u) + Vec3::Y * (0.1 + 0.05 * (t * 3.0 + m as f32).sin());
            let twinkle = 0.75 + 0.25 * (t * 4.0 + m as f32 * 1.7).sin();
            let sz = 0.16 * (0.8 + 0.5 * away);
            g.draw(gl, Mesh::Sphere, &xform(p, Vec3::splat(sz)), &Look::glow([1.0, 0.96, 0.85], 2.4).alpha((fade(s) * (0.55 + 0.4 * away) * twinkle).min(0.95)));
        }
        g.set_fog_cap(gl, 1.0);
        g.set_blend(gl, false);
    }

    fn draw_cells(&self, gl: &glow::Context, sim: &Sim, spec: &Spec, t: f32, far: f32) {
        let g = &self.gfx;
        let grid = &sim.dream.grid;
        let pc = cell_of(sim.p.pos.x, sim.p.pos.z);
        let rad = (far / CELL).ceil() as i32 + 2;
        let breathing = true;
        let feature = spec.feature;
        let style = sim.look().style();
        // Seamless ground, except where the tiles are the point.
        let tile = if style == Style::Trippy { 0.985 } else { 1.004 };
        let soft = g.has_ground(sim.plane);
        if soft {
            let mut col = spec.floor;
            if feature == Feature::Ice {
                col = mix(col, [0.9, 0.97, 1.0], 0.35);
            }
            let col = tame_floor(col);
            let pulse = if feature == Feature::Beat || spec.mood.bpm > 0.0 { let ph = (t * spec.mood.bpm.max(1.0) / 60.0).fract(); (1.0 - ph * 3.0).max(0.0) * 0.2 } else { 0.0 };
            // The claymation ground is plain pressed plasticine, the dream's pattern only a ghost in it.
            let pattern = if clay_level(sim) { style.pattern() * 0.15 } else { style.pattern() };
            g.draw_ground(gl, sim.plane, Vec3::ZERO, &Look { color: [col[0], col[1], col[2], 1.0], emissive: 0.03 + pulse, pattern, breathe: false });
            self.draw_other_levels(gl, sim, t);
        }
        for cz in (pc.1 - rad).max(0)..=(pc.1 + rad).min(grid.h as i32 - 1) {
            for cx in (pc.0 - rad).max(0)..=(pc.0 + rad).min(grid.w as i32 - 1) {
                let (wx, wz) = Dream::center((cx as usize, cz as usize));
                let idx = grid.idx(cx as usize, cz as usize);
                if let Some(b) = sim.basement.as_ref() {
                    if !b.cell_built(cx as usize, cz as usize) {
                        continue;
                    }
                }
                match grid.cells[idx] {
                    Cell::Floor => {
                        if sim.gone(cx, cz) {
                            continue;
                        }
                        if soft {
                            // The soft ground is drawn whole; only marks on it are drawn per cell.
                            let k = hash2(cx, cz);
                            let at = Vec3::new(wx + (k - 0.5) * 0.6, 0.06, wz + (hash2(cz, cx) - 0.5) * 0.6);
                            if sim.dream.veins[idx] {
                                let e = 0.6 + 0.3 * (t * 2.0 + cx as f32).sin();
                                g.draw(gl, Mesh::Cylinder, &xform(at, Vec3::new(1.6, 0.05, 1.6)), &Look::glow(spec.accent, e));
                            }
                            if sim.dream.fog[idx] {
                                // In the clay level the mist is cotton wool, as on a real miniature set.
                                let wool = clay_level(sim);
                                let c = if wool { [0.95, 0.92, 0.86] } else if feature == Feature::Amber { [1.0, 0.65, 0.15] } else { [0.55, 0.2, 0.75] };
                                let a = if wool { 0.2 } else { 0.35 };
                                g.set_blend(gl, true);
                                g.draw(gl, Mesh::Sphere, &xform(at + Vec3::Y * 0.2, Vec3::new(2.8, 0.9 + 0.2 * (t + k * 5.0).sin(), 2.8)), &Look::glow(c, 0.6).alpha(a));
                                g.set_blend(gl, false);
                            }
                            self.underside(gl, grid, cx, cz, wx, wz, spec, style);
                            continue;
                        }
                        let mut col = spec.floor;
                        let mut emis = 0.0;
                        let mut drop = 0.0;
                        if sim.dream.veins[idx] {
                            col = mix(col, spec.accent, 0.35);
                            emis = 0.35 + 0.2 * (t * 2.0 + cx as f32).sin();
                        }
                        if sim.dream.fog[idx] {
                            col = if feature == Feature::Amber { mix(col, [1.0, 0.65, 0.15], 0.7) } else { mix(col, [0.55, 0.2, 0.75], 0.6) };
                            emis = if feature == Feature::Amber { 0.45 } else { 0.2 };
                        }
                        if feature == Feature::Ice {
                            col = mix(col, [0.9, 0.97, 1.0], 0.35);
                            emis += 0.08;
                        }
                        col = tame_floor(col);
                        if feature == Feature::Beat || spec.mood.bpm > 0.0 {
                            let ph = (t * spec.mood.bpm.max(1.0) / 60.0 + (cx + cz) as f32 * 0.1).fract();
                            emis += (1.0 - ph * 3.0).max(0.0) * 0.25;
                        }
                        let tv = sim.tiles[idx];
                        if matches!(feature, Feature::Crumble | Feature::Dissolve) && tv >= 0.0 {
                            let k = (tv / 1.0).min(1.0);
                            col = mix(col, [1.0, 0.6, 0.4], k * 0.6);
                            drop = (t * 40.0).sin() * 0.03 * k;
                        }
                        if feature == Feature::Sinking {
                            let h = ((cx * 73 + cz * 151) % 97) as f32 * 0.13;
                            let s = ((sim.t * 0.55 + h).sin() - 0.7).max(0.0);
                            drop = -s * 1.5;
                        }
                        // A sculpted tile (blend.rs) in the dream's style, turned a random quarter so
                        // the same chips and cracks do not line up.
                        let tile_mesh = if sim.basement.is_some() {
                            Part::TileStone
                        } else {
                            match style {
                                Style::Vast => Part::TileStone,
                                Style::Playful => Part::TileSoft,
                                Style::Spirit => Part::TileEarth,
                                Style::Uncanny | Style::Trippy => Part::TileFloor,
                            }
                        };
                        let quarter = ((hash2(cx + 11, cz + 7) * 4.0) as i32) as f32 * std::f32::consts::FRAC_PI_2;
                        g.draw(gl, Mesh::Blend(tile_mesh), &xform_rot(Vec3::new(wx, -0.3 + drop, wz), Vec3::new(CELL * tile, 0.6, CELL * tile), quarter, 0.0, 0.0), &Look { color: [col[0], col[1], col[2], 1.0], emissive: emis, pattern: if sim.basement.is_some() { 0.0 } else { style.pattern() }, breathe: false });
                        self.underside(gl, grid, cx, cz, wx, wz, spec, style);
                    }
                    Cell::Wall => {
                        // Through your own eyes nothing stands between you and the view:
                        // walls keep their full height (no cut-away).
                        let col = spec.wall;
                        if feature == Feature::Watchers && (cx * 31 + cz * 17) % 5 == 0 {
                            // An eye in the wall, turning toward the shard.
                            let to = Vec3::new(sim.shard_pos.x - wx, 0.0, sim.shard_pos.z - wz).normalize_or_zero();
                            let blink = ((t * 0.7 + (cx * 3 + cz) as f32).sin() > 0.93) as i32 as f32;
                            let e = Vec3::new(wx, 2.0, wz) + to * 1.02;
                            g.draw(gl, Mesh::Sphere, &xform(e, Vec3::new(0.8, 0.8 * (1.0 - blink * 0.85), 0.3)), &Look::glow([1.0, 0.97, 0.9], 0.7));
                            g.draw(gl, Mesh::Sphere, &xform(e + to * 0.14, Vec3::splat(0.32)), &Look::glow(spec.accent, 1.0));
                        }
                        if sim.final_room || sim.basement.is_some() {
                            // The real place: plain, square walls, a skirting board in the accent.
                            let hh = if sim.basement.is_some() { 4.6 } else { 3.4 };
                            g.draw(gl, Mesh::Cube, &xform(Vec3::new(wx, hh * 0.5, wz), Vec3::new(CELL, hh, CELL)), &Look::flat(col));
                            g.draw(gl, Mesh::Cube, &xform(Vec3::new(wx, 0.18, wz), Vec3::new(CELL * 1.02, 0.36, CELL * 1.02)), &Look::flat(scale3(spec.accent, 0.5)));
                        } else {
                            self.draw_wall(gl, style, cx, cz, wx, wz, wall_h(style, cx, cz), col, spec, t, breathing);
                        }
                        self.underside(gl, grid, cx, cz, wx, wz, spec, style);
                    }
                    Cell::Void => {}
                }
            }
        }
        // Gates: translucent membranes.
        g.set_blend(gl, true);
        for gate in &sim.dream.gates {
            if !sim.gate_closed(gate) {
                continue;
            }
            for &(x, z) in &gate.cells {
                let (wx, wz) = Dream::center((x, z));
                g.draw(gl, Mesh::Cube, &xform(Vec3::new(wx, 1.6, wz), Vec3::new(0.35, 3.2, CELL)), &Look::glow(spec.accent, 0.9).alpha(0.55));
            }
        }
        g.set_blend(gl, false);
    }

    /// Rock, roots or foundations hanging under the edge of an island.
    fn underside(&self, gl: &glow::Context, grid: &Grid, cx: i32, cz: i32, wx: f32, wz: f32, spec: &Spec, style: Style) {
        let edge = DIRS.iter().any(|(dx, dz)| grid.at(cx + dx, cz + dz) == Cell::Void);
        let inner = (cx * 5 + cz * 3) % 4 == 0;
        if !edge && !inner {
            return;
        }
        let g = &self.gfx;
        let k = hash2(cx, cz);
        let h = if edge { 2.0 + k * 5.0 } else { 3.0 + k * 3.0 };
        let (wx, wz) = (wx + (hash2(cx + 5, cz) - 0.5) * 1.2, wz + (hash2(cx, cz + 5) - 0.5) * 1.2);
        let base = scale3(spec.floor, 0.42);
        // Sculpted in Blender (blend.rs): unit size, top at y 0.5, hanging down to y -0.5.
        let yaw = k * 6.28;
        match style {
            Style::Playful => {
                // Soft heaps of cloud.
                g.draw(gl, Mesh::Blend(Part::UnderCloud), &xform_rot(Vec3::new(wx, -0.2 - h * 0.3, wz), Vec3::new(CELL * 1.1, h * 0.6, CELL * 1.1), yaw, 0.0, 0.0), &Look::flat(mix(base, spec.accent, 0.25)));
            }
            Style::Uncanny => {
                // Square foundations that just stop: a stub column, bent rebar, a cut pipe.
                g.draw(gl, Mesh::Blend(Part::UnderFound), &xform_rot(Vec3::new(wx, -0.6 - h * 0.5, wz), Vec3::new(CELL * 0.9, h, CELL * 0.9), (k * 4.0).floor() * std::f32::consts::FRAC_PI_2, 0.0, 0.0), &Look::flat(scale3(base, 0.8)));
            }
            Style::Spirit => {
                // A root ball, roots trailing down.
                g.draw(gl, Mesh::Blend(Part::UnderRoots), &xform_rot(Vec3::new(wx, -0.6 - h * 0.5, wz), Vec3::new(CELL * 1.05, h, CELL * 1.05), yaw, 0.0, 0.0), &Look::flat(mix(base, [0.2, 0.15, 0.1], 0.4)));
            }
            _ => {
                // Rock: stalactite clusters, or stepped strata to one long point.
                let m = if hash2(cx + 2, cz + 9) > 0.5 { Part::UnderRock } else { Part::UnderRock2 };
                g.draw(gl, Mesh::Blend(m), &xform_rot(Vec3::new(wx, -0.6 - h * 0.5, wz), Vec3::new(CELL * 0.95, h, CELL * 0.95), yaw, 0.0, 0.0), &Look::flat(base));
            }
        }
    }

    /// One wall cell, in the dream's style. Collision is the same cell whatever it looks like.
    fn draw_wall(&self, gl: &glow::Context, style: Style, cx: i32, cz: i32, wx: f32, wz: f32, h: f32, col: [f32; 3], spec: &Spec, t: f32, breathing: bool) {
        let g = &self.gfx;
        let k = hash2(cx, cz);
        // Nothing sits exactly on its cell: a nudge and a turn hide the grid.
        let (wx, wz) = if style == Style::Trippy { (wx, wz) } else { (wx + (hash2(cx + 3, cz + 9) - 0.5) * 0.7, wz + (hash2(cx + 9, cz + 3) - 0.5) * 0.7) };
        let yaw = (hash2(cx + 17, cz + 29) - 0.5) * std::f32::consts::PI;
        let look = |c: [f32; 3], e: f32| Look { color: [c[0], c[1], c[2], 1.0], emissive: e, pattern: style.pattern(), breathe: breathing };
        let base_e = 0.05 + spec.mood.glow * 0.1;
        match style {
            Style::Uncanny => {
                // Slabs of slightly wrong height; now and then one hangs off the floor.
                // Every piece hangs a little off the floor and bobs, like furniture in a dream.
                let lift = 0.25 + k * 0.6 + 0.08 * (t * 0.8 + k * 9.0).sin();
                let lean = (k - 0.5) * 0.06;
                let thin = if k > 0.5 { 0.35 } else { 0.86 };
                // Sculpted (blend.rs): a fabric office partition, or a wall of filing drawers.
                let panel = if k > 0.5 { Part::WallPanel } else { Part::WallPanel2 };
                g.draw(gl, Mesh::Blend(panel), &xform_rot(Vec3::new(wx, lift + h * 0.5, wz), Vec3::new(CELL * 1.1, h, CELL * thin), yaw, 0.0, lean), &look(col, base_e));
                g.set_blend(gl, true);
                g.draw(gl, Mesh::Cylinder, &xform(Vec3::new(wx, 0.02, wz), Vec3::new(CELL * 0.9, 0.02, CELL * 0.9)), &Look::flat([0.0, 0.0, 0.0]).alpha(0.45));
                g.set_blend(gl, false);
                if k < 0.14 {
                    // The panel's outline, slipped loose and hanging beside it.
                    g.draw(gl, Mesh::Frame, &xform_rot(Vec3::new(wx, lift + h * 0.5 + 0.4, wz), Vec3::new(CELL * 1.0, h * 0.8, 0.25), yaw + 0.3 + 0.1 * (t * 0.5 + k * 9.0).sin(), 0.0, lean * 3.0), &Look::flat(scale3(col, 0.6)));
                }
                if k > 0.82 && k <= 0.9 {
                    // A door in the wall that does not open.
                    // The real place's fire door (blend.rs), in its frame, its push bar lit.
                    let at = xform(Vec3::new(wx, 0.0, wz + CELL * 0.5), Vec3::splat(0.95));
                    g.draw(gl, Mesh::Blend(Part::PlDoorD), &at, &Look::flat(scale3(col, 0.45)));
                    g.draw(gl, Mesh::Blend(Part::PlDoor), &at, &Look::flat(scale3(spec.accent, 0.6)));
                    g.draw(gl, Mesh::Blend(Part::PlDoorA), &at, &Look::glow([1.0, 0.9, 0.6], 1.0));
                }
            }
            Style::Vast => {
                // Monoliths and broken columns.
                let r = CELL * (0.42 + 0.1 * k);
                // A broken fluted column under a cracked capstone (blend.rs).
                g.draw(gl, Mesh::Blend(Part::WallColumn), &xform_rot(Vec3::new(wx, h * 0.5 - 0.1, wz), Vec3::new(r * 2.0, h, r * 2.0), yaw, 0.0, 0.0), &look(col, base_e));
                g.draw(gl, Mesh::Blend(Part::WallCapstone), &xform_rot(Vec3::new(wx, h - 0.05, wz), Vec3::new(CELL * 0.95, 0.35, CELL * 0.95), yaw, (k - 0.5) * 0.3, 0.0), &look(scale3(col, 1.1), base_e));
                if k > 0.75 {
                    g.draw(gl, Mesh::Gem, &xform_rot(Vec3::new(wx, h + 1.0 + 0.15 * (t * 0.8 + k * 9.0).sin(), wz), Vec3::new(0.8, 1.6, 0.8), t * 0.3 + k * 6.0, 0.0, 0.0), &Look::glow(spec.accent, 0.5));
                    g.draw(gl, Mesh::Torus, &xform_rot(Vec3::new(wx, h + 1.0, wz), Vec3::new(1.8, 1.8, 0.12), t * 0.2, std::f32::consts::FRAC_PI_2 + 0.3, 0.0), &Look::glow(spec.accent, 0.6));
                } else if k > 0.55 {
                    // Carved spiral round the column.
                    g.draw(gl, Mesh::Helix, &xform_rot(Vec3::new(wx, h * 0.5, wz), Vec3::new(r * 2.6, h * 0.9, r * 2.6), yaw, 0.0, 0.0), &look(scale3(col, 0.8), base_e));
                }
            }
            Style::Playful => {
                // Soft round lumps that breathe.
                let bob = 0.08 * (t * 2.0 + k * 6.0).sin();
                g.draw(gl, Mesh::Blend(Part::WallGumdrop), &xform_rot(Vec3::new(wx, h * 0.42, wz), Vec3::new(CELL * 1.12, h * 0.95 + bob, CELL * 1.12), yaw, 0.0, 0.0), &look(col, base_e + 0.05));
                if k > 0.65 {
                    g.draw(gl, Mesh::Knot, &xform_rot(Vec3::new(wx, h * 0.95 + bob + 0.3, wz), Vec3::splat(CELL * 0.9), t * 0.4 + k * 6.0, 0.4, 0.0), &Look::glow(mix(spec.accent, [1.0, 1.0, 1.0], 0.2), 0.5));
                } else {
                    g.draw(gl, Mesh::Sphere, &xform(Vec3::new(wx, h * 0.92 + bob, wz), Vec3::splat(CELL * 0.45)), &Look::glow(mix(spec.accent, [1.0, 1.0, 1.0], 0.2), 0.5));
                }
            }
            Style::Spirit => {
                // Little wooden houses with roofs; some keep a light on.
                let body = h * 0.72;
                // Timber frame, paper windows and a curled roof (blend.rs).
                g.draw(gl, Mesh::Blend(Part::WallHouse), &xform_rot(Vec3::new(wx, body * 0.5 - 0.1, wz), Vec3::new(CELL * 0.92, body, CELL * 0.92), yaw, 0.0, 0.0), &look(col, base_e));
                g.draw(gl, Mesh::Blend(Part::WallRoof), &xform_rot(Vec3::new(wx, body + 0.5, wz), Vec3::new(CELL * 1.45, 1.2, CELL * 1.45), yaw, 0.0, 0.0), &Look::flat(mix(scale3(spec.accent, 0.45), [0.35, 0.12, 0.08], 0.5)));
                if k > 0.7 {
                    g.draw(gl, Mesh::Cube, &xform(Vec3::new(wx, body * 0.55, wz + CELL * 0.47), Vec3::new(0.5, 0.5, 0.05)), &Look::glow([1.0, 0.75, 0.35], 1.4));
                }
                if k < 0.12 {
                    g.draw(gl, Mesh::Sphere, &xform(Vec3::new(wx + 0.7, body + 0.1, wz + 0.9), Vec3::new(0.35, 0.45, 0.35)), &Look::glow([1.0, 0.4, 0.25], 1.5));
                    g.draw(gl, Mesh::Frame, &xform_rot(Vec3::new(wx + 0.7, body + 0.1, wz + 0.9), Vec3::new(0.45, 0.55, 0.45), yaw, 0.0, 0.0), &Look::flat([0.25, 0.1, 0.06]));
                } else if k > 0.45 && k < 0.55 {
                    // A finial: rings stacked on the roof's tip.
                    for i in 0..3 {
                        let fi = i as f32;
                        g.draw(gl, Mesh::Torus, &xform_rot(Vec3::new(wx, body + 1.25 + fi * 0.22, wz), Vec3::new(0.6 - fi * 0.15, 0.6 - fi * 0.15, 0.4), yaw, std::f32::consts::FRAC_PI_2, 0.0), &Look::flat([0.75, 0.55, 0.2]));
                    }
                }
            }
            Style::Trippy => {
                // Twisted pillars, each turned a little further than the last.
                let twist = (t * 0.2 + k * 6.0).sin() * 0.25;
                g.draw(gl, Mesh::Blend(Part::WallTwist), &xform_rot(Vec3::new(wx, h * 0.5 - 0.1, wz), Vec3::new(CELL * 0.9, h, CELL * 0.9), yaw * 0.5 + twist, 0.0, 0.0), &look(col, base_e));
                let top = if k > 0.5 { Mesh::Spiky } else { Mesh::Octahedron };
                g.draw(gl, top, &xform_rot(Vec3::new(wx, h + 0.6 + 0.2 * (t + k * 4.0).sin(), wz), Vec3::splat(if k > 0.5 { 0.9 } else { 0.6 }), t * 0.8 + k * 6.0, 0.0, 0.0), &Look::glow(spec.accent, 1.0));
                if k < 0.3 {
                    g.draw(gl, Mesh::Frame, &xform_rot(Vec3::new(wx, h * 0.5, wz), Vec3::new(CELL * 1.15, h * 1.05, CELL * 1.15), -yaw * 0.5 - twist * 2.0, 0.0, 0.0), &Look::glow(spec.accent, 0.6));
                }
            }
        }
    }

    /// Abstract fragments hanging in the air around you, fixed in the world.
    fn draw_fragments(&self, gl: &glow::Context, sim: &Sim, spec: &Spec, t: f32) {
        let g = &self.gfx;
        let kit = crate::models::Kit { g, gl };
        let style = sim.look().style();
        let p = sim.p.pos;
        let cell = 14.0;
        let half = std::f32::consts::FRAC_PI_2;
        let (ci, cj) = ((p.x / cell).floor() as i32, (p.z / cell).floor() as i32);
        g.set_fog_cap(gl, 0.75);
        for j in cj - 2..=cj + 2 {
            for i in ci - 2..=ci + 2 {
                let k = hash2(i * 13 + sim.dream.seed as i32 % 97, j * 7);
                if k < 0.35 {
                    continue;
                }
                let k2 = hash2(i + 41, j - 19);
                let k3 = hash2(j + 3, i * 5);
                let at = Vec3::new((i as f32 + k2) * cell, 5.0 + k3 * 12.0 + (t * 0.3 + k * 9.0).sin() * 0.6, (j as f32 + k3) * cell);
                let spin = t * (0.05 + k * 0.15) + k2 * 6.0;
                let s = 1.0 + k * 2.5;
                let c = mix(spec.accent, spec.sky_top, k2 * 0.6);
                let variant = ((k2 * 7.0) as i32) % 3;
                match style {
                    Style::Uncanny => match variant {
                        0 => {
                            // A pane of colour inside a frame that does not quite fit it.
                            g.set_blend(gl, true);
                            g.draw(gl, Mesh::Cube, &xform_rot(at, Vec3::new(s * 1.6, s * 2.2, 0.05), spin * 0.3, 0.0, (k3 - 0.5) * 0.4), &Look::glow(c, 0.35).alpha(0.45));
                            g.set_blend(gl, false);
                            g.draw(gl, Mesh::Frame, &xform_rot(at, Vec3::new(s * 1.8, s * 2.0, 0.2), spin * 0.3 + 0.12, 0.0, (k3 - 0.5) * 0.4 + 0.1), &Look::flat(scale3(spec.wall, 0.5)));
                        }
                        1 => {
                            // A chair, a table and a lamp, falling slowly through each other.
                            g.draw(gl, Mesh::Cube, &xform_rot(at, Vec3::new(s * 0.9, s * 0.08, s * 0.9), spin, 0.4, 0.2), &Look::flat(scale3(spec.wall, 0.7)));
                            g.draw(gl, Mesh::Frame, &xform_rot(at + Vec3::Y * s * 0.4, Vec3::new(s * 0.5, s * 0.8, s * 0.5), -spin, 0.2, 0.5), &Look::flat(scale3(spec.wall, 0.5)));
                            g.draw(gl, Mesh::Sphere, &xform(at + Vec3::new(s * 0.4, s * 0.7, 0.0), Vec3::splat(s * 0.2)), &Look::glow([1.0, 0.9, 0.7], 1.0));
                        }
                        _ => {
                            // An eye inside nested rings.
                            g.draw(gl, Mesh::Sphere, &xform(at, Vec3::new(s * 0.8, s * 0.45, s * 0.3)), &Look::glow([0.95, 0.93, 0.9], 0.5));
                            g.draw(gl, Mesh::Sphere, &xform(at + (p - at).normalize() * s * 0.2, Vec3::splat(s * 0.24)), &Look::glow(spec.accent, 1.0));
                            kit.gimbal(at, s * 0.7, spin, &Look::flat(scale3(spec.wall, 0.6)), s * 0.1);
                        }
                    },
                    Style::Vast => match variant {
                        0 => kit.broken_column(at - Vec3::Y * s, s * 2.0, s * 0.2, t, k * 50.0, scale3(spec.wall, 0.9), c),
                        1 => {
                            // A shard of land with a ring orbiting it.
                            g.draw(gl, Mesh::Gem, &xform_rot(at, Vec3::new(s * 1.4, s * 0.7, s * 1.1), spin, 0.0, 0.2), &Look::flat(scale3(spec.floor, 0.7)));
                            g.draw(gl, Mesh::Cone, &xform_rot(at - Vec3::Y * s * 0.7, Vec3::new(s, s * 1.2, s), spin, std::f32::consts::PI, 0.0), &Look::flat(scale3(spec.floor, 0.5)));
                            g.draw(gl, Mesh::Torus, &xform_rot(at, Vec3::new(s * 3.0, s * 3.0, 0.15), spin * 0.5, half + 0.3, 0.0), &Look::glow(c, 0.5));
                        }
                        _ => {
                            g.draw(gl, Mesh::Octahedron, &xform_rot(at, Vec3::new(s * 0.6, s * 1.8, s * 0.6), spin, 0.2, 0.0), &Look::flat(scale3(spec.wall, 0.9)));
                            kit.orbit(at, s * 0.9, 4, spin, 0.4, Mesh::Gem, s * 0.18, &Look::glow(c, 0.8));
                        }
                    },
                    Style::Playful => match variant {
                        0 => {
                            g.draw(gl, Mesh::Knot, &xform_rot(at, Vec3::splat(s * 1.6), spin * 2.0, spin, 0.0), &Look::glow(c, 0.5));
                        }
                        1 => kit.bloom(at, s * 1.4, 6, t + k * 9.0, mix(c, [1.0, 1.0, 1.0], 0.3), [1.0, 0.85, 0.3]),
                        _ => {
                            g.set_blend(gl, true);
                            g.draw(gl, Mesh::Sphere, &xform(at, Vec3::splat(s * 0.8)), &Look::glow(c, 0.4).alpha(0.4));
                            g.set_blend(gl, false);
                            kit.orbit(at, s * 0.7, 5, spin * 3.0, 0.9, Mesh::Sphere, s * 0.15, &Look::glow([1.0, 1.0, 1.0], 0.7));
                        }
                    },
                    Style::Spirit => {
                        // Paper lanterns rising, some caged in a frame of sticks.
                        let up = at + Vec3::Y * ((t * 0.4 + k * 20.0) % 10.0);
                        let col = if variant == 2 { [0.6, 0.85, 1.0] } else { [1.0, 0.7, 0.35] };
                        g.draw(gl, Mesh::Sphere, &xform(up, Vec3::new(0.45, 0.6, 0.45)), &Look::glow(col, 1.5));
                        g.draw(gl, Mesh::Frame, &xform_rot(up, Vec3::new(0.6, 0.75, 0.6), spin, 0.0, 0.0), &Look::flat([0.25, 0.12, 0.08]));
                        if variant == 0 {
                            g.draw(gl, Mesh::Mobius, &xform_rot(up - Vec3::Y * 0.8, Vec3::splat(0.9), spin * 2.0, 0.3, 0.0), &Look::glow([1.0, 0.4, 0.3], 0.8));
                        }
                    }
                    Style::Trippy => match variant {
                        0 => {
                            g.draw(gl, Mesh::Torus, &xform_rot(at, Vec3::new(s * 1.4, s * 1.4, s * 0.4), spin * 3.0, spin * 2.0, 0.0), &Look::glow(c, 0.9));
                            g.draw(gl, Mesh::Spiky, &xform_rot(at, Vec3::splat(s * 0.6), -spin * 4.0, spin, 0.0), &Look::glow(mix(c, [1.0, 1.0, 1.0], 0.4), 1.2));
                        }
                        1 => {
                            g.draw(gl, Mesh::Mobius, &xform_rot(at, Vec3::splat(s * 1.8), spin * 2.0, spin * 1.3, 0.0), &Look::glow(c, 0.9));
                            g.draw(gl, Mesh::Gem, &xform_rot(at, Vec3::splat(s * 0.4), spin * 3.0, 0.0, 0.0), &Look::glow(spec.floor, 1.0));
                        }
                        _ => kit.cage(at, s * 1.2, spin * 3.0, &Look::glow(c, 0.7), Mesh::Knot, &Look::glow(mix(c, spec.floor, 0.5), 1.1)),
                    },
                }
            }
        }
        g.set_fog_cap(gl, 1.0);
    }

    /// Giant things floating far off in the sky, in the dream's style.
    fn draw_sky_pieces(&self, gl: &glow::Context, sim: &Sim, spec: &Spec, t: f32) {
        let g = &self.gfx;
        let kit = crate::models::Kit { g, gl };
        let style = sim.look().style();
        let c = sim.p.pos;
        let mut r = crate::rng::Rng::new(sim.dream.seed ^ 0x5C1E5);
        g.set_fog_cap(gl, 0.55);
        let pi = std::f32::consts::PI;
        let half = std::f32::consts::FRAC_PI_2;
        for i in 0..11 {
            let a = r.f() * TAU + t * 0.004 * (1.0 + i as f32 * 0.1);
            let d = r.range(55.0, 95.0);
            let y = r.range(-25.0, 40.0) + (t * 0.15 + i as f32).sin() * 1.5;
            let s = r.range(4.0, 11.0);
            let spin = t * r.range(-0.05, 0.05) + r.f() * 6.0;
            let p = Vec3::new(c.x + a.cos() * d, y, c.z + a.sin() * d);
            let kind = r.below(5);
            let wallc = scale3(spec.wall, 0.8);
            match style {
                Style::Uncanny => match kind {
                    0 => {
                        // A door standing in the sky, its frame doubled.
                        // The crooked door (blend.rs) swung ajar, light pouring through.
                        let foot = xform_rot(p - Vec3::Y * s * 0.6, Vec3::splat(s * 0.4), spin, 0.0, 0.0);
                        g.draw(gl, Mesh::Blend(Part::DoorFrame), &foot, &Look::flat(scale3(spec.accent, 0.5)));
                        g.draw(gl, Mesh::Blend(Part::DoorLeaf), &(foot * Mat4::from_translation(Vec3::new(-0.75, 0.13, 0.0)) * Mat4::from_rotation_y(-0.7 - 0.2 * (t * 0.3 + i as f32).sin())), &Look::flat(wallc));
                        g.draw(gl, Mesh::Cube, &xform_rot(p - Vec3::Y * s * 0.07, Vec3::new(s * 0.6, s * 1.04, s * 0.03), spin, 0.0, 0.0), &Look::glow([1.0, 0.95, 0.8], 0.8));
                        g.draw(gl, Mesh::Frame, &xform_rot(p, Vec3::new(s * 0.7, s * 1.2, s * 0.2), spin + 0.2, 0.0, 0.08), &Look::flat(wallc));
                    }
                    1 => {
                        // A house, upside down.
                        // A cottage on its patch of garden, hanging upside down (blend.rs).
                        g.draw(gl, Mesh::Blend(Part::SkyCottage), &xform_rot(p, Vec3::splat(s), spin, 0.0, pi), &Look::flat(wallc));
                        g.draw(gl, Mesh::Blend(Part::SkyCottageRoof), &xform_rot(p, Vec3::splat(s), spin, 0.0, pi), &Look::flat(scale3(spec.accent, 0.4)));
                        g.draw(gl, Mesh::Frame, &xform_rot(p + Vec3::Y * s * 0.9, Vec3::splat(s * 0.9), spin, 0.0, 0.3), &Look::flat(scale3(wallc, 0.6)));
                    }
                    2 => kit.spiral_stair(p - Vec3::Y * s, s * 0.5, s * 2.0, 10, t * 0.3, wallc, spec.accent),
                    3 => {
                        // A room turned inside out: frames within frames.
                        for k in 0..3 {
                            let kf = k as f32;
                            g.draw(gl, Mesh::Frame, &xform_rot(p, Vec3::splat(s * (1.0 - kf * 0.28)), spin + kf * 0.3 + t * 0.02 * kf, kf * 0.2, 0.0), &Look::flat(mix(wallc, spec.accent, kf * 0.3)));
                        }
                    }
                    _ => {
                        // An eye.
                        g.draw(gl, Mesh::Sphere, &xform(p, Vec3::new(s, s * 0.55, s * 0.4)), &Look::glow([0.95, 0.93, 0.9], 0.5));
                        g.draw(gl, Mesh::Sphere, &xform(p + (c - p).normalize() * s * 0.25, Vec3::splat(s * 0.32)), &Look::glow(spec.accent, 0.9));
                    }
                },
                Style::Vast => match kind {
                    0 | 1 => {
                        // An island with a ruin on it, ringed.
                        g.draw(gl, Mesh::Blend(Part::UnderRock2), &xform_rot(p, Vec3::new(s * 1.6, s * 1.8, s * 1.6), spin, 0.0, 0.0), &Look::flat(scale3(spec.floor, 0.5)));
                        kit.broken_column(p + Vec3::Y * s * 0.1, s * 1.6, s * 0.12, t, i as f32, wallc, spec.accent);
                        g.draw(gl, Mesh::Blend(Part::SkyArch), &xform_rot(p + Vec3::new(s * 0.45, s * 1.25, 0.0), Vec3::splat(s * 1.0), spin, 0.0, 0.0), &Look::flat(wallc));
                    }
                    2 => kit.gimbal(p, s * 1.1, t * 0.05 + spin, &Look::glow(spec.accent, 0.3), s * 0.15),
                    3 => {
                        g.draw(gl, Mesh::Gem, &xform_rot(p, Vec3::new(s, s * 2.2, s), spin, 0.0, 0.0), &Look::flat(wallc));
                        kit.orbit(p, s * 1.6, 5, spin, 0.3, Mesh::Gem, s * 0.25, &Look::flat(scale3(spec.floor, 0.6)));
                    }
                    _ => {
                        g.draw(gl, Mesh::Blend(Part::SkySpire), &xform_rot(p, Vec3::new(s * 0.6, s * 3.0, s * 0.6), spin, 0.0, 0.0), &Look::flat(wallc));
                    }
                },
                Style::Playful => match kind {
                    0 | 1 => {
                        // A balloon on a curly string.
                        let hue = [[1.0, 0.4, 0.5], [0.4, 0.8, 1.0], [1.0, 0.85, 0.3], [0.6, 1.0, 0.5]][i % 4];
                        g.draw(gl, Mesh::Blend(Part::BalloonToy), &xform_rot(p, Vec3::new(s * 0.9, s, s * 0.9), spin, 0.0, 0.0), &Look::glow(hue, 0.35));
                        g.draw(gl, Mesh::Helix, &xform(p - Vec3::Y * s * 1.6, Vec3::new(s * 0.3, s * 1.3, s * 0.3)), &Look::flat([0.9, 0.9, 0.9]));
                    }
                    2 => {
                        g.draw(gl, Mesh::Knot, &xform_rot(p, Vec3::splat(s * 2.0), spin * 4.0, 0.6, spin * 2.0), &Look::glow(spec.accent, 0.4));
                    }
                    3 => kit.bloom(p, s * 1.5, 7, t * 0.3 + i as f32, mix(spec.accent, [1.0, 1.0, 1.0], 0.3), [1.0, 0.85, 0.3]),
                    _ => {
                        g.draw(gl, Mesh::Torus, &xform_rot(p, Vec3::new(s * 1.6, s * 1.6, s * 0.6), spin * 3.0, 1.0, 0.0), &Look::glow(mix(spec.accent, [1.0, 1.0, 1.0], 0.3), 0.5));
                    }
                },
                Style::Spirit => match kind {
                    0 | 1 => {
                        // A drifting lantern.
                        let lp = p + Vec3::Y * ((t * 0.6 + i as f32 * 3.0) % 30.0);
                        // A paper lantern (blend.rs), ribbed, with dark caps and a tassel.
                        g.draw(gl, Mesh::Blend(Part::SkyLantern), &xform_rot(lp, Vec3::splat(s * 0.45), spin, 0.0, 0.0), &Look::glow([1.0, 0.65, 0.3], 1.6));
                        g.draw(gl, Mesh::Blend(Part::SkyLanternFrame), &xform_rot(lp, Vec3::splat(s * 0.45), spin, 0.0, 0.0), &Look::flat([0.3, 0.12, 0.08]));
                    }
                    2 | 3 => {
                        // A floating bathhouse: tiers of roofs.
                        // On its rock: tiers of timber house under curled roofs (blend.rs).
                        g.draw(gl, Mesh::Blend(Part::UnderRock2), &xform_rot(p, Vec3::new(s * 1.4, s * 1.5, s * 1.4), spin, 0.0, 0.0), &Look::flat(scale3(spec.floor, 0.4)));
                        for k in 0..3 {
                            let kf = k as f32;
                            let w = s * (1.2 - kf * 0.3);
                            g.draw(gl, Mesh::Blend(Part::WallHouse), &xform_rot(p + Vec3::Y * (0.6 + kf * 1.1) * s * 0.6, Vec3::new(w, s * 0.4, w), spin, 0.0, 0.0), &Look::flat(wallc));
                            g.draw(gl, Mesh::Blend(Part::WallRoof), &xform_rot(p + Vec3::Y * (0.97 + kf * 1.1) * s * 0.6, Vec3::new(w * 1.5, s * 0.4, w * 1.5), spin, 0.0, 0.0), &Look::flat([0.45, 0.12, 0.1]));
                        }
                        g.draw(gl, Mesh::Sphere, &xform(p + Vec3::Y * s * 0.5, Vec3::splat(s * 0.15)), &Look::glow([1.0, 0.7, 0.35], 1.5));
                    }
                    _ => {
                        // A spirit: a soft body trailing a twisted ribbon.
                        g.draw(gl, Mesh::Blend(Part::SkySpirit), &xform_rot(p, Vec3::new(s * 0.8, s * 1.2, s * 0.8), spin, 0.0, 0.0), &Look::glow(mix(spec.accent, [1.0, 0.8, 0.5], 0.5), 0.7));
                        g.draw(gl, Mesh::Mobius, &xform_rot(p - Vec3::Y * s * 0.5, Vec3::splat(s * 1.4), t * 0.2, half, 0.0), &Look::glow([1.0, 0.95, 0.9], 0.4));
                    }
                },
                Style::Trippy => match kind {
                    0 | 1 => {
                        g.draw(gl, Mesh::Torus, &xform_rot(p, Vec3::new(s * 2.0, s * 2.0, s * 0.5), spin * 6.0, spin * 3.0, 0.0), &Look::glow(spec.accent, 0.8));
                        g.draw(gl, Mesh::Knot, &xform_rot(p, Vec3::splat(s * 1.2), -spin * 5.0, spin, 0.0), &Look::glow(mix(spec.accent, spec.floor, 0.5), 0.9));
                    }
                    2 => {
                        g.draw(gl, Mesh::Mobius, &xform_rot(p, Vec3::splat(s * 2.4), spin * 3.0, spin * 2.0, 0.0), &Look::glow(spec.floor, 0.8));
                    }
                    3 => {
                        g.draw(gl, Mesh::Spiky, &xform_rot(p, Vec3::splat(s * 1.4), spin * 4.0, 0.3, 0.0), &Look::glow(spec.accent, 0.8));
                        g.draw(gl, Mesh::Frame, &xform_rot(p, Vec3::splat(s * 1.5), -spin * 2.0, 0.6, 0.0), &Look::glow(spec.floor, 0.7));
                    }
                    _ => {
                        g.draw(gl, Mesh::Octahedron, &xform_rot(p, Vec3::splat(s), spin * 5.0, 0.3, 0.0), &Look::glow(mix(spec.accent, spec.floor, 0.5), 0.8));
                    }
                },
            }
        }
        g.set_fog_cap(gl, 1.0);
    }

    /// Soft contact shadows under the clay things, as under models on a lit table: three
    /// dark discs, each smaller and adding to the last, so the edge falls off.
    fn draw_clay_shadows(&self, gl: &glow::Context, sim: &Sim, far: f32) {
        if std::env::var_os("DREAMSCAPE_NOCLAY").is_some() {
            return;
        }
        let g = &self.gfx;
        let me = sim.p.pos;
        let plane = sim.plane as u8;
        let mut spots: Vec<(Vec3, f32)> = Vec::new();
        if sim.level() == 0 {
            for (cell, _) in &sim.dream.props {
                if sim.dream.grid.at(cell.0 as i32, cell.1 as i32) == Cell::Wall {
                    continue;
                }
                let (wx, wz) = Dream::center(*cell);
                spots.push((Vec3::new(wx, 0.0, wz), 1.2));
            }
        }
        spots.extend(sim.npcs.iter().filter(|n| n.plane == plane).map(|n| (n.pos, 0.75)));
        spots.extend(sim.critters.iter().filter(|c| c.plane == plane).map(|c| (c.pos, 0.4)));
        spots.extend(sim.foes.iter().filter(|f| !f.dead && !matches!(f.kind, FoeKind::Drifter | FoeKind::Moths)).map(|f| (f.pos, 1.1)));
        g.set_blend(gl, true);
        for (p, r) in spots {
            if (p - me).length() > far {
                continue;
            }
            for k in 0..3 {
                let s = r * (1.0 - 0.25 * k as f32);
                g.draw(gl, Mesh::Cylinder, &xform(Vec3::new(p.x, p.y + 0.02 + 0.004 * k as f32, p.z), Vec3::new(s * 2.0, 0.01, s * 2.0)), &Look::flat([0.0, 0.0, 0.0]).alpha(0.22));
            }
        }
        g.set_blend(gl, false);
    }

    fn draw_props(&self, gl: &glow::Context, sim: &Sim, spec: &Spec, t: f32, far: f32) {
        let g = &self.gfx;
        let kit = crate::models::Kit { g, gl };
        let style = sim.look().style();
        let p = sim.p.pos;
        let half = std::f32::consts::FRAC_PI_2;
        for (cell, kind) in sim.dream.props.iter().filter(|_| sim.level() == 0) {
            let (wx, wz) = Dream::center(*cell);
            if (wx - p.x).abs() > far || (wz - p.z).abs() > far {
                continue;
            }
            let on_wall = sim.dream.grid.at(cell.0 as i32, cell.1 as i32) == Cell::Wall;
            let base = if on_wall { 3.1 } else { 0.0 };
            let c = spec.accent;
            let h = (cell.0 * 31 + cell.1 * 17) as f32;
            let k = hash2(cell.0 as i32, cell.1 as i32);
            let at = Vec3::new(wx, base, wz);
            let wall = spec.wall;
            let dark = scale3(wall, 0.6);
            match kind {
                Prop::Pillar => match style {
                    Style::Vast | Style::Uncanny => kit.broken_column(at, 3.0, 0.45, t, h, scale3(wall, 0.9), c),
                    _ => kit.totem(at, 3.2, 1.0, t, h, scale3(wall, 0.9), c),
                },
                Prop::Orb => {
                    let y = 1.6 + (t * 0.8 + h).sin() * 0.3;
                    kit.orrery(at + Vec3::Y * y, 0.7, t + h, c, mix(c, [1.0, 1.0, 1.0], 0.4), 0.9);
                }
                Prop::Spire => {
                    // Cones stacked tip to base with gaps, a ring round each joint.
                    for i in 0..3 {
                        let fi = i as f32;
                        let w = 1.2 - fi * 0.3;
                        let y = 0.8 + fi * 1.35 + 0.08 * (t + fi * 2.0).sin() * fi;
                        g.draw(gl, Mesh::Cone, &xform_rot(at + Vec3::Y * y, Vec3::new(w, 1.5, w), t * 0.1 * (fi + 1.0) + k * 6.0, 0.0, 0.0), &Look::flat(scale3(wall, 0.8 + fi * 0.1)));
                        g.draw(gl, Mesh::Torus, &xform_rot(at + Vec3::Y * (y + 0.45), Vec3::new(w * 1.1, w * 1.1, 0.12), t * 0.5 + fi, half + 0.2 * (t * 0.7 + fi).sin(), 0.0), &Look::glow(c, 0.8));
                    }
                    g.draw(gl, Mesh::Spiky, &xform_rot(at + Vec3::Y * (4.9 + 0.15 * (t * 1.4 + h).sin()), Vec3::splat(0.6), t * 0.7, 0.0, 0.0), &Look::glow(c, 1.4));
                }
                Prop::Crystal => kit.cluster(at, 1.5, 5, h, t + h, c, 0.9),
                Prop::Mushroom => {
                    let stem = if style == Style::Trippy { mix(c, [1.0, 1.0, 1.0], 0.5) } else { [0.85, 0.8, 0.7] };
                    g.draw(gl, Mesh::Helix, &xform_rot(at + Vec3::Y * 0.75, Vec3::new(0.7, 1.5, 0.7), t * 0.4 + h, 0.0, 0.0), &Look::flat(stem));
                    g.draw(gl, Mesh::Cylinder, &xform(at + Vec3::Y * 0.75, Vec3::new(0.22, 1.5, 0.22)), &Look::flat(stem));
                    let cap = at + Vec3::Y * (1.6 + 0.06 * (t * 1.5 + h).sin());
                    g.draw(gl, Mesh::Sphere, &xform(cap, Vec3::new(1.6, 0.6, 1.6)), &Look::glow(c, 0.6));
                    g.draw(gl, Mesh::Torus, &xform_rot(cap - Vec3::Y * 0.15, Vec3::new(1.7, 1.7, 0.35), t * 0.3, half, 0.0), &Look::glow(mix(c, [1.0, 1.0, 1.0], 0.4), 0.9));
                    kit.orbit(cap + Vec3::Y * 0.6, 1.0, 4, t * 0.6 + h, 0.25, Mesh::Sphere, 0.13, &Look::glow(mix(c, [1.0, 1.0, 0.8], 0.5), 1.5));
                }
                Prop::Doorway => {
                    // A crooked door frame standing on nothing, its door swinging ajar on one
                    // hinge; the space inside twists.
                    let tilt = (k - 0.5) * 0.25;
                    let frame = xform_rot(at, Vec3::ONE, k * 3.0, 0.0, tilt);
                    g.draw(gl, Mesh::Blend(Part::DoorFrame), &frame, &Look::flat(scale3(wall, 0.7)));
                    let hinge = frame.transform_point3(Vec3::new(-0.8, 0.14, 0.0));
                    g.draw(gl, Mesh::Blend(Part::DoorLeaf), &xform_rot(hinge, Vec3::ONE, k * 3.0 + 0.9 + 0.35 * (t * 0.45 + h).sin(), 0.0, tilt), &Look::glow(mix(scale3(wall, 0.8), c, 0.35), 0.25));
                    g.set_blend(gl, true);
                    g.draw(gl, Mesh::Cube, &xform_rot(at + Vec3::Y * 1.5, Vec3::new(1.45, 2.45, 0.04), k * 3.0, 0.0, tilt), &Look::glow(mix(c, spec.sky_top, 0.5), 0.9).alpha(0.35));
                    g.set_blend(gl, false);
                    g.draw(gl, Mesh::Mobius, &xform_rot(at + Vec3::Y * 1.5, Vec3::splat(1.1), t * 0.5, t * 0.3, 0.0), &Look::glow(mix(c, [1.0, 1.0, 1.0], 0.5), 1.2));
                }
                Prop::Clock => {
                    // A clock unwound: rings for the face, ticks floating apart, gears behind.
                    let ctr = at + Vec3::Y * 1.9;
                    let yaw = k * 6.0;
                    let face = |o: Vec3| Vec3::new(o.x * yaw.cos() + o.z * yaw.sin(), o.y, -o.x * yaw.sin() + o.z * yaw.cos());
                    // The face is soft, sculpted in Blender: its bottom has begun to melt and drip.
                    g.draw(gl, Mesh::Blend(Part::ClockFace), &xform_rot(ctr, Vec3::splat(1.5), yaw, 0.0, 0.06 * (t * 0.3 + h).sin()), &Look::flat(scale3(c, 0.8)));
                    g.draw(gl, Mesh::Torus, &xform_rot(ctr + face(Vec3::new(0.0, 0.0, 0.2)), Vec3::new(2.2, 2.2, 0.2), yaw, 0.0, t * 0.2), &Look::glow(c, 0.5));
                    for i in 0..12 {
                        let a = i as f32 / 12.0 * TAU;
                        let drift = 0.1 * (t * 1.3 + i as f32).sin();
                        let o = face(Vec3::new(a.cos() * (1.25 + drift), a.sin() * (1.25 + drift), 0.25));
                        g.draw(gl, Mesh::Cube, &xform_rot(ctr + o, Vec3::new(0.08, if i % 3 == 0 { 0.3 } else { 0.16 }, 0.08), yaw, 0.0, a - half), &Look::glow(mix(c, [1.0, 1.0, 1.0], 0.6), 1.0));
                    }
                    for (len, sp) in [(0.9, 0.5), (0.6, 0.04)] {
                        let a = t * sp + h;
                        g.draw(gl, Mesh::Cube, &xform_rot(ctr + face(Vec3::new(a.sin() * len * 0.5, a.cos() * len * 0.5, 0.3)), Vec3::new(0.07, len, 0.05), yaw, 0.0, -a), &Look::flat([0.08, 0.05, 0.05]));
                    }
                    for (dx, r, sp) in [(-0.9f32, 1.2f32, 0.8f32), (0.8, 0.9, -1.1)] {
                        g.draw(gl, Mesh::Torus, &xform_rot(ctr + face(Vec3::new(dx, -0.7, -0.35)), Vec3::new(r, r, 0.9), yaw, 0.0, t * sp), &Look::flat(scale3(wall, 0.55)));
                    }
                }
                Prop::Book => {
                    // Books fanned open and drifting apart, pages circling.
                    for i in 0..3 {
                        let fi = i as f32;
                        let y = 0.3 + fi * 0.55 + 0.1 * (t + fi).sin();
                        let col = mix(wall, c, 0.2 + 0.25 * fi);
                        let yaw = h + fi * 0.9 + t * 0.05;
                        for s in [-1.0f32, 1.0] {
                            g.draw(gl, Mesh::Cube, &xform_rot(at + Vec3::Y * y, Vec3::new(0.55, 0.08, 0.75), yaw, 0.0, s * (0.25 + 0.15 * (t * 0.8 + fi).sin())), &Look::flat(col));
                        }
                    }
                    kit.orbit(at + Vec3::Y * 1.6, 1.1, 5, t * 0.5 + h, 0.4, Mesh::Cube, 0.22, &Look::glow([0.95, 0.92, 0.85], 0.6));
                }
                Prop::Desk => {
                    // The top floats; the legs have become a staircase of cubes.
                    g.draw(gl, Mesh::Cube, &xform_rot(at + Vec3::Y * (1.0 + 0.06 * (t + h).sin()), Vec3::new(1.8, 0.12, 1.0), k * 0.6, 0.0, (k - 0.5) * 0.1), &Look::flat(scale3(wall, 0.8)));
                    for (i, (dx, dz)) in [(-0.8, -0.4), (0.8, -0.4), (-0.8, 0.4), (0.8, 0.4)].iter().enumerate() {
                        for j in 0..3 {
                            let y = 0.15 + j as f32 * 0.28 + 0.04 * (t * 2.0 + i as f32 + j as f32).sin();
                            g.draw(gl, Mesh::Cube, &xform_rot(at + Vec3::new(*dx, y, *dz), Vec3::splat(0.16 - j as f32 * 0.02), t * 0.4 + i as f32, 0.3, 0.0), &Look::flat(dark));
                        }
                    }
                    g.draw(gl, Mesh::Knot, &xform_rot(at + Vec3::Y * 1.45, Vec3::splat(0.6), t * 0.8, 0.4, 0.0), &Look::glow(c, 1.0));
                    // Its chair has wandered off a little way and stands on legs far too long.
                    let cy = k * 0.6 + std::f32::consts::PI;
                    let seat = at + Vec3::new(-(k * 0.6).sin(), 0.0, -(k * 0.6).cos()) * -1.3 + Vec3::Y * (0.15 + 0.1 * (t * 0.7 + h).sin());
                    g.draw(gl, Mesh::Blend(Part::Chair), &xform_rot(seat, Vec3::splat(0.9), cy + 0.4, 0.0, 0.12 * (t * 0.5 + h).sin()), &Look::flat(scale3(wall, 0.7)));
                }
                Prop::Partition => {
                    // Slats like a blind, each one turned a little more.
                    for i in 0..6 {
                        let fi = i as f32;
                        let turn = (t * 0.6 + fi * 0.5 + h).sin() * 0.6;
                        g.draw(gl, Mesh::Cube, &xform_rot(at + Vec3::Y * (0.25 + fi * 0.38), Vec3::new(2.2, 0.26, 0.1), k * 3.0, turn, 0.0), &Look::flat(mix(scale3(wall, 0.85), c, fi / 12.0)));
                    }
                }
                Prop::Tree => match style {
                    Style::Spirit | Style::Vast => {
                        // Twisting trunk with tiers of floating canopy discs.
                        // A twisting trunk (blend.rs) holding up floating pads of leaves, with
                        // reeds and toadstools round its roots.
                        g.draw(gl, Mesh::Blend(Part::TreeTrunk), &xform_rot(at, Vec3::ONE, h, 0.0, 0.0), &Look::flat([0.3, 0.22, 0.17]));
                        for i in 0..3 {
                            let fi = i as f32;
                            let w = 3.0 - fi * 0.8;
                            g.draw(gl, Mesh::Blend(Part::TreePad), &xform_rot(at + Vec3::Y * (2.9 + fi * 0.75 + 0.05 * (t + fi).sin()), Vec3::new(w, 1.2, w), fi + h, 0.0, 0.0), &Look::flat(mix(scale3(spec.floor, 0.8), c, fi * 0.15)));
                        }
                        g.draw(gl, Mesh::Blend(Part::Reeds), &xform_rot(at + Vec3::new(h.cos() * 1.1, 0.0, h.sin() * 1.1), Vec3::splat(1.1), h * 2.0, 0.0, 0.0), &Look::flat(mix(scale3(spec.floor, 0.7), [0.45, 0.5, 0.3], 0.4)));
                        g.draw(gl, Mesh::Blend(Part::Mushrooms), &xform_rot(at + Vec3::new(-h.sin() * 0.9, 0.0, h.cos() * 0.9), Vec3::splat(1.0), h, 0.0, 0.0), &Look::flat(mix(c, [0.85, 0.75, 0.65], 0.5)));
                        kit.orbit(at + Vec3::Y * 3.4, 1.8, 3, t * 0.3 + h, 0.2, Mesh::Sphere, 0.15, &Look::glow([1.0, 0.85, 0.5], 1.6));
                    }
                    Style::Trippy => {
                        g.draw(gl, Mesh::Helix, &xform_rot(at + Vec3::Y * 1.5, Vec3::new(0.8, 3.0, 0.8), t * 0.6, 0.0, 0.0), &Look::glow(c, 0.6));
                        g.draw(gl, Mesh::Knot, &xform_rot(at + Vec3::Y * 3.5, Vec3::splat(2.4), t * 0.5, t * 0.3, 0.0), &Look::glow(mix(c, spec.floor, 0.4), 0.8));
                    }
                    _ => {
                        // A trunk of stacked gems and a crown of leaf-planes.
                        // A trunk of stacked crystal nodes (blend.rs) and a crown of leaf blades.
                        g.draw(gl, Mesh::Blend(Part::TreeCrystal), &xform_rot(at, Vec3::ONE, h, 0.0, 0.0), &Look::flat([0.28, 0.2, 0.16]));
                        for i in 0..7 {
                            let a = i as f32 / 7.0 * TAU + h;
                            let sway = 0.06 * (t * 0.9 + i as f32).sin();
                            g.draw(gl, Mesh::Blend(Part::TreeBlade), &xform_rot(at + Vec3::Y * (2.9 + (i % 2) as f32 * 0.2), Vec3::new(2.2, 1.8, 1.6), a + t * 0.05, 0.55 + 0.25 * (i % 3) as f32 + sway, 0.0), &Look::flat(mix(scale3(spec.floor, 0.8), c, 0.08 * i as f32)));
                        }
                        g.draw(gl, Mesh::Blend(Part::Reeds), &xform_rot(at + Vec3::new(h.cos() * 1.0, 0.0, h.sin() * 1.0), Vec3::splat(0.9), h * 2.0, 0.0, 0.0), &Look::flat(mix(scale3(spec.floor, 0.7), c, 0.2)));
                    }
                },
                Prop::Hedge => {
                    // A sinuous row of beads.
                    for i in 0..5 {
                        let fi = i as f32 - 2.0;
                        let y = 0.6 + 0.25 * (fi * 1.3 + t * 1.2 + h).sin();
                        let r = 0.55 - fi.abs() * 0.06;
                        g.draw(gl, Mesh::Gem, &xform_rot(at + Vec3::new(fi * 0.48, y, 0.0), Vec3::splat(r * 1.6), fi + t * 0.2, 0.0, 0.0), &Look::flat(mix(scale3(wall, 0.75), c, (fi + 2.0) / 10.0)));
                    }
                }
                Prop::Machine => {
                    kit.cage(at + Vec3::Y * 1.2, 2.0, t, &Look::flat(dark), Mesh::Knot, &Look::glow(c, 1.0));
                    for (o, r, sp) in [(Vec3::new(1.0, 1.9, 0.0), 1.1f32, 1.5f32), (Vec3::new(-0.9, 0.6, 0.6), 0.8, -2.0), (Vec3::new(0.2, 2.5, -0.8), 0.6, 2.6)] {
                        g.draw(gl, Mesh::Torus, &xform_rot(at + o, Vec3::new(r, r, 0.8), k * 3.0, 0.0, t * sp), &Look::flat(scale3(wall, 0.5)));
                    }
                }
                Prop::Pipe => {
                    g.draw(gl, Mesh::Helix, &xform_rot(at + Vec3::Y * 1.3, Vec3::new(1.3, 2.6, 1.3), h, 0.0, 0.0), &Look::flat(scale3(wall, 0.6)));
                    g.draw(gl, Mesh::Cylinder, &xform_rot(at + Vec3::Y * 2.6, Vec3::new(0.3, 2.6, 0.3), h, half, 0.0), &Look::flat(scale3(wall, 0.6)));
                    g.draw(gl, Mesh::Torus, &xform_rot(at + Vec3::Y * 2.6, Vec3::new(0.7, 0.7, 0.6), h + half, 0.0, t * 1.5), &Look::glow(c, 0.7));
                }
                Prop::Bench => {
                    for i in 0..4 {
                        let fi = i as f32;
                        g.draw(gl, Mesh::Cube, &xform_rot(at + Vec3::new(0.0, 0.5 + 0.03 * (t * 2.0 + fi).sin(), -0.27 + fi * 0.18), Vec3::new(2.0, 0.08, 0.14), k * 3.0, 0.0, 0.0), &Look::flat(scale3(wall, 0.8)));
                    }
                    for dx in [-0.8f32, 0.8] {
                        g.draw(gl, Mesh::Torus, &xform_rot(at + Vec3::new(dx * (k * 3.0).cos(), 0.3, -dx * (k * 3.0).sin()), Vec3::new(0.6, 0.6, 0.4), k * 3.0 + half, 0.0, 0.0), &Look::flat(dark));
                    }
                }
                Prop::Lamp => {
                    // A floor lamp whose stem has gone soft, its tasselled shade drooping and swaying.
                    let m = xform_rot(at, Vec3::ONE, h, 0.0, 0.05 * (t * 0.6 + h).sin());
                    g.draw(gl, Mesh::Blend(Part::Lamp), &m, &Look::flat(scale3(wall, 0.5)));
                    let top = m.transform_point3(Vec3::new(0.42, 2.8, 0.0));
                    g.draw(gl, Mesh::Blend(Part::LampShade), &xform_rot(top, Vec3::splat(1.1), h, 0.0, 0.15 * (t * 0.9 + h).sin()), &Look::glow(c, 1.0));
                    g.draw(gl, Mesh::Sphere, &xform(top - Vec3::Y * 0.3, Vec3::splat(0.22)), &Look::glow(mix(c, [1.0, 0.95, 0.8], 0.6), 2.0));
                }
                Prop::Bookshelf => {
                    g.draw(gl, Mesh::Frame, &xform_rot(at + Vec3::Y * 1.4, Vec3::new(1.8, 2.8, 0.6), k * 0.4, 0.0, 0.0), &Look::flat(scale3(wall, 0.55)));
                    for i in 0..7 {
                        let fi = i as f32;
                        let kk = hash2(i, cell.0 as i32 + cell.1 as i32);
                        let out = if kk > 0.7 { 0.6 + 0.3 * (t + fi).sin() } else { 0.0 };
                        g.draw(gl, Mesh::Cube, &xform_rot(at + Vec3::new((kk - 0.5) * 1.2, 0.4 + (i % 4) as f32 * 0.65 + out * 0.3, out), Vec3::new(0.18, 0.5, 0.45), k * 0.4 + out * 2.0, 0.0, (kk - 0.5) * 0.5), &Look::flat(mix(wall, c, 0.2 + 0.6 * kk)));
                    }
                }
                Prop::CloudPuff => {
                    let y = 2.6 + (t * 0.4 + h).sin() * 0.3;
                    for (dx, r) in [(-0.7, 0.9), (0.0, 1.2), (0.8, 0.9)] {
                        g.draw(gl, Mesh::Sphere, &xform(at + Vec3::new(dx, y, 0.0), Vec3::new(r * 1.4, r, r)), &Look::flat([0.95, 0.95, 1.0]));
                    }
                    g.draw(gl, Mesh::Mobius, &xform_rot(at + Vec3::Y * y, Vec3::splat(3.2), t * 0.2, 0.3, 0.0), &Look::glow(c, 0.7));
                }
                Prop::Moon => {
                    let mp = at + Vec3::Y * 4.5;
                    g.draw(gl, Mesh::Sphere, &xform(mp, Vec3::splat(2.2)), &Look::glow([0.95, 0.95, 0.85], 1.0));
                    g.draw(gl, Mesh::Sphere, &xform(mp + Vec3::new(0.55, 0.3, 0.6), Vec3::splat(1.9)), &Look::flat(scale3(spec.sky_top, 0.8)));
                    kit.gimbal(mp, 1.8, t * 0.3, &Look::glow(c, 0.6), 0.12);
                }
                Prop::FloatingStairs => kit.spiral_stair(at, 1.1, 3.0, 9, t + h, wall, c),
                Prop::RingGate => {
                    let gp = at + Vec3::Y * 1.8;
                    for i in 0..4 {
                        let fi = i as f32;
                        let s = 3.2 - fi * 0.55;
                        g.draw(gl, Mesh::Torus, &xform_rot(gp, Vec3::new(s, s, 0.5 - fi * 0.08), k * 3.0, 0.0, t * (0.3 + fi * 0.25) * if i % 2 == 0 { 1.0 } else { -1.0 }), &Look::glow(mix(c, [1.0, 1.0, 1.0], fi * 0.12), 0.8));
                    }
                    g.draw(gl, Mesh::Spiky, &xform_rot(gp, Vec3::splat(0.55), t, t * 0.6, 0.0), &Look::glow(mix(c, [1.0, 1.0, 1.0], 0.5), 1.6));
                }
                Prop::Hoop => {
                    for i in 0..10 {
                        let a = i as f32 / 10.0 * TAU + t * 0.4;
                        let rr = 1.4 + 0.15 * (t * 2.0 + i as f32).sin();
                        g.draw(gl, Mesh::Octahedron, &xform_rot(at + Vec3::new(a.cos() * rr, 1.8 + a.sin() * rr, 0.0), Vec3::splat(0.3), a, 0.0, a), &Look::glow(c, 1.0));
                    }
                    g.draw(gl, Mesh::Knot, &xform_rot(at + Vec3::Y * 1.8, Vec3::splat(1.2), t * 0.6, half, 0.0), &Look::glow(mix(c, [1.0, 1.0, 1.0], 0.4), 0.9));
                }
            }
        }
        // Distant spires on the horizon for sky themes.
        if spec.sky {
            g.set_fog_cap(gl, 0.7);
            for k in 0..14 {
                let a = k as f32 * 0.45 + 0.3;
                let r = 36.0 + (k % 3) as f32 * 8.0;
                let pos = Vec3::new(p.x + a.cos() * r, -6.0, p.z + a.sin() * r);
                g.draw(gl, Mesh::Cone, &xform_rot(pos + Vec3::Y * 5.0, Vec3::new(5.0, 14.0, 5.0), 0.0, std::f32::consts::PI, 0.0), &Look::flat(scale3(spec.floor, 0.5)));
                if k % 3 == 0 {
                    g.draw(gl, Mesh::Torus, &xform_rot(pos + Vec3::Y * 9.0, Vec3::new(9.0, 9.0, 0.6), t * 0.05 + k as f32, std::f32::consts::FRAC_PI_2 + 0.2, 0.0), &Look::glow(spec.accent, 0.4));
                }
            }
            g.set_fog_cap(gl, 1.0);
        }
    }

    /// How a thing on plane `pl` shows from where you are: (drawn at all, height offset, as a ghost from the side beside you).
    fn place(&self, sim: &Sim, pl: usize) -> (bool, f32, bool) {
        let planes = &sim.dream.planes;
        if planes.is_empty() || pl == sim.plane {
            return (true, 0.0, false);
        }
        let lv = planes[pl].level;
        let cur = sim.level();
        if lv == cur {
            return (true, 0.0, true);
        }
        // From above or below you see the dream itself, not its other sides.
        if lv == 0 && pl != 0 {
            return (false, 0.0, false);
        }
        (true, (lv - cur) as f32 * crate::planes::LEVEL_H, false)
    }

    /// A thing that waits on the other side: a faint outline you can see through the veil.
    fn ghost_marker(&self, gl: &glow::Context, p: Vec3, col: [f32; 3], t: f32, m: Mesh) {
        let g = &self.gfx;
        g.set_blend(gl, true);
        let flick = 0.25 + 0.12 * (t * 3.0).sin();
        g.draw(gl, m, &xform_rot(p + Vec3::Y * 0.6, Vec3::splat(1.0), t * 0.7, 0.3, 0.0), &Look::glow(col, 0.9).alpha(flick));
        g.draw(gl, Mesh::Torus, &xform_rot(p + Vec3::Y * 0.05, Vec3::new(1.8, 1.8, 0.15), t, std::f32::consts::FRAC_PI_2, 0.0), &Look::glow(col, 0.8).alpha(flick));
        g.set_blend(gl, false);
    }

    /// The levels above and below, and the lifts between them.
    fn draw_other_levels(&self, gl: &glow::Context, sim: &Sim, t: f32) {
        let planes = &sim.dream.planes;
        if planes.is_empty() {
            return;
        }
        let g = &self.gfx;
        let kit = crate::models::Kit { g, gl };
        let cur = sim.level();
        let lh = crate::planes::LEVEL_H;
        let half = std::f32::consts::FRAC_PI_2;
        g.set_fog_cap(gl, 0.7);
        for (i, p) in planes.iter().enumerate() {
            if p.level == cur || (p.level == 0 && i != 0) {
                continue;
            }
            let off = Vec3::Y * (p.level - cur) as f32 * lh;
            let l = p.look.spec();
            let k = if p.level < 0 { 0.45 } else { 0.95 };
            g.draw_ground(gl, i, off, &Look { color: [l.floor[0] * k, l.floor[1] * k, l.floor[2] * k, 1.0], emissive: 0.06, pattern: p.look.style().pattern() * 0.6, breathe: false });
            if p.level == 1 {
                // Sky islands hang on rock roots you can see from below.
                for c in &p.lifts {
                    let (x, z) = Dream::center(*c);
                    let ip = Vec3::new(x, 0.0, z) + off;
                    g.draw(gl, Mesh::Cone, &xform_rot(ip - Vec3::Y * 4.0, Vec3::new(9.0, 7.0, 9.0), 0.4, std::f32::consts::PI, 0.0), &Look::flat(scale3(l.floor, 0.55)));
                    g.draw(gl, Mesh::Gem, &xform_rot(ip - Vec3::Y * 8.5, Vec3::new(2.0, 3.0, 2.0), t * 0.2, 0.0, 0.0), &Look::glow(l.accent, 0.7));
                }
            }
        }
        g.set_fog_cap(gl, 1.0);
        // Lifts on the plane you stand on.
        let me = &planes[sim.plane];
        let up = crate::planes::lift_to(planes, sim.plane).map_or(0, |to| (planes[to].level - me.level) as i32);
        if up == 0 {
            return;
        }
        let col = if me.level < 0 { [0.55, 1.0, 0.6] } else if up > 0 { [0.75, 0.95, 1.0] } else { [1.0, 0.85, 0.6] };
        for (k, c) in me.lifts.iter().enumerate() {
            let (x, z) = Dream::center(*c);
            let base = Vec3::new(x, 0.0, z);
            let dir = up as f32;
            g.set_fog_cap(gl, 0.3);
            g.draw(gl, Mesh::Cylinder, &xform(base + Vec3::Y * 0.05, Vec3::new(2.4, 0.1, 2.4)), &Look::glow(col, 0.8));
            g.draw(gl, Mesh::Spiky, &xform_rot(base + Vec3::Y * (1.2 + 0.2 * (t * 2.0).sin()), Vec3::splat(0.6), t, 0.0, 0.0), &Look::glow(col, 1.5));
            if me.level < 0 {
                // Roots: spiral up out of the dark.
                for s in 0..2 {
                    g.draw(gl, Mesh::Helix, &xform_rot(base + Vec3::Y * lh * 0.5, Vec3::new(1.6 + s as f32 * 0.5, lh, 1.6 + s as f32 * 0.5), s as f32 * 2.0 + t * 0.1, 0.0, 0.0), &Look::flat([0.3, 0.24, 0.16]));
                }
            }
            g.set_blend(gl, true);
            g.draw(gl, Mesh::Cylinder, &xform(base + Vec3::Y * dir * lh * 0.5, Vec3::new(1.2, lh, 1.2)), &Look::glow(col, 1.0).alpha(0.22));
            g.set_blend(gl, false);
            // Rings riding the draft.
            for r in 0..4 {
                let f = ((t * 0.35 + r as f32 * 0.25 + k as f32 * 0.13) % 1.0) * dir;
                let f = if dir < 0.0 { 1.0 + f } else { f };
                let y = if dir > 0.0 { f * lh } else { -(1.0 - f) * lh };
                g.draw(gl, Mesh::Torus, &xform_rot(base + Vec3::Y * y, Vec3::new(2.0, 2.0, 0.25), t, half, 0.0), &Look::glow(col, 1.2));
            }
            kit.orbit(base + Vec3::Y * 1.2, 1.3, 4, t * 1.5, 0.2, Mesh::Gem, 0.18, &Look::glow(col, 1.4));
            g.set_fog_cap(gl, 1.0);
        }
    }

    /// Characters, wildlife and the lost keepsake.
    /// A secret room (secret.rs): from outside, a wall like any other that shimmers when you are close or
    /// very lucid; from inside, a small glowing gift until you have stepped in.
    fn draw_secret(&self, gl: &glow::Context, sim: &Sim, spec: &Spec, t: f32) {
        let Some(c) = sim.secret_at else { return };
        if sim.plane != 0 {
            return;
        }
        let g = &self.gfx;
        let (wx, wz) = Dream::center(c);
        let inside = crate::sim::cell_of(sim.p.pos.x, sim.p.pos.z) == (c.0 as i32, c.1 as i32);
        let d = Vec2::new(wx - sim.p.pos.x, wz - sim.p.pos.z).length();
        if !inside && d < 60.0 {
            let style = sim.dream.theme.style();
            self.draw_wall(gl, style, c.0 as i32, c.1 as i32, wx, wz, wall_h(style, c.0 as i32, c.1 as i32), spec.wall, spec, t, false);
            let near = (1.0 - (d - 2.0) / 4.0).clamp(0.0, 1.0);
            let lucid = ((sim.p.lucid.v - 0.8) / 0.2).clamp(0.0, 1.0);
            let k = near.max(lucid * 0.6) * (0.5 + 0.5 * (t * 2.3).sin());
            if k > 0.02 {
                g.set_blend(gl, true);
                g.draw(gl, Mesh::Cube, &xform(Vec3::new(wx, 1.6, wz), Vec3::new(CELL * 1.03, 3.2, CELL * 1.03)), &Look::glow(mix(spec.accent, [1.0, 1.0, 1.0], 0.5), 0.8).alpha(0.12 * k));
                g.set_blend(gl, false);
            }
        }
        if d < 30.0 {
            // A room kept for no one: a chair on legs too long and a lamp that has gone soft.
            let k = hash2(c.0 as i32, c.1 as i32);
            g.draw(gl, Mesh::Blend(Part::Chair), &xform_rot(Vec3::new(wx - 0.45, 0.0, wz + 0.4), Vec3::splat(0.6), k * 6.0, 0.0, 0.08), &Look::glow(scale3(spec.wall, 0.8), 0.1));
            let lamp = xform_rot(Vec3::new(wx + 0.6, 0.0, wz - 0.55), Vec3::splat(0.55), k * 6.0 + 2.0, 0.0, 0.0);
            g.draw(gl, Mesh::Blend(Part::Lamp), &lamp, &Look::flat(scale3(spec.wall, 0.5)));
            let top = lamp.transform_point3(Vec3::new(0.42, 2.8, 0.0));
            g.draw(gl, Mesh::Blend(Part::LampShade), &xform(top, Vec3::splat(0.6)), &Look::glow([1.0, 0.8, 0.5], 1.2));
        }
        if !sim.secret_found {
            let p = Vec3::new(wx, 0.55 + 0.08 * (t * 1.6).sin(), wz);
            g.draw(gl, Mesh::Gem, &xform_rot(p, Vec3::splat(0.6), t * 0.8, 0.3, 0.0), &Look::glow([1.0, 0.85, 0.5], 1.6));
        }
    }

    /// A hidden effect lying where it can be found: the thing itself, small and glowing,
    /// turning slowly over the floor at `at` with a few sparks round it.
    fn draw_effect_item(&self, gl: &glow::Context, e: crate::effects::Effect, at: Vec3, t: f32) {
        use crate::effects::Effect;
        let g = &self.gfx;
        let col = e.color();
        let bob = 0.12 * (t * 1.4).sin();
        let lk = Look::glow(col, 0.55);
        let spin = t * 0.7;
        let (m, y, s, pitch) = match e {
            Effect::Umbrella => (Part::FxUmbrella, 0.25, 0.7, 0.35),
            Effect::Lamp => (Part::FxLantern, 0.35, 1.3, 0.0),
            Effect::Bicycle => (Part::FxBicycle, 0.15, 0.62, 0.0),
            Effect::Cat => (Part::FxCat, 0.85, 1.8, 0.0),
            Effect::Small => (Part::FxMushroom, 0.3, 1.5, 0.0),
            Effect::Frog => (Part::FxFrog, 0.35, 1.8, 0.0),
        };
        g.draw(gl, Mesh::Blend(m), &xform_rot(at + Vec3::Y * (y + bob), Vec3::splat(s), spin, pitch, 0.0), &lk);
        if e == Effect::Lamp {
            g.draw(gl, Mesh::Sphere, &xform(at + Vec3::Y * (y + bob + 0.3 * s), Vec3::splat(0.12)), &Look::glow([1.0, 0.9, 0.6], 2.4));
        }
        let kit = crate::models::Kit { g, gl };
        kit.orbit(at + Vec3::Y * (0.6 + bob), 0.7, 4, t * 1.1, 0.4, Mesh::Octahedron, 0.07, &Look::glow(mix(col, [1.0, 1.0, 1.0], 0.5), 1.6));
    }

    /// Dreams that age (aging.rs): a shrine of candles near where you woke, and dust in the air.
    fn draw_aging(&self, gl: &glow::Context, sim: &Sim, t: f32) {
        let st = crate::aging::stage(sim.visits);
        if st == 0 || sim.plane != 0 {
            return;
        }
        let g = &self.gfx;
        let n = crate::aging::candles(sim.visits);
        if n > 0 {
            let c = Dream::center(sim.dream.start);
            let base = Vec3::new(c.0 + 1.4, 0.0, c.1 + 1.4);
            g.draw(gl, Mesh::Cube, &xform(base + Vec3::Y * 0.3, Vec3::new(1.1, 0.6, 0.7)), &Look::glow([0.35, 0.28, 0.22], 0.15));
            for i in 0..n {
                let (row, col) = (i / 6, i % 6);
                let p = base + Vec3::new(-0.42 + col as f32 * 0.17, 0.6, -0.18 + row as f32 * 0.3);
                g.draw(gl, Mesh::Cylinder, &xform(p + Vec3::Y * 0.09, Vec3::new(0.07, 0.18, 0.07)), &Look::glow([0.95, 0.92, 0.85], 0.5));
                let flick = 0.8 + 0.2 * (t * 9.0 + i as f32 * 1.7).sin();
                g.draw(gl, Mesh::Sphere, &xform(p + Vec3::Y * 0.23, Vec3::new(0.045, 0.08 * flick, 0.045)), &Look::glow([1.0, 0.75, 0.35], 2.5));
            }
        }
        if st >= 2 {
            // Dust motes drifting slowly around you, catching the light.
            let me = sim.p.pos;
            g.set_blend(gl, true);
            for i in 0..(st as usize * 18) {
                let a = i as f32 * 2.399;
                let r = 1.5 + (i % 9) as f32 * 0.9;
                let h = 0.4 + ((i as f32 * 0.31 + t * 0.03) % 1.0) * 3.0;
                let drift = Vec3::new((t * 0.2 + a).sin(), 0.0, (t * 0.17 + a).cos()) * 0.4;
                g.draw(gl, Mesh::Sphere, &xform(me + Vec3::new(a.cos() * r, h, a.sin() * r) + drift, Vec3::splat(0.035)), &Look::glow([1.0, 0.95, 0.8], 1.2).alpha(0.6));
            }
            g.set_blend(gl, false);
        }
    }

    /// A rare sighting (sightings.rs), faded in and out over its few seconds.
    fn draw_sighting(&self, gl: &glow::Context, sim: &Sim, t: f32) {
        use crate::sightings::{Sighting, LASTS};
        let Some((s, at, t0)) = sim.sighting else { return };
        let g = &self.gfx;
        let age = sim.t - t0;
        let al = (age / 2.0).clamp(0.0, 1.0) * ((LASTS - age) / 3.0).clamp(0.0, 1.0);
        if al <= 0.01 {
            return;
        }
        let me = sim.p.pos;
        let to = Vec3::new(at.x - me.x, 0.0, at.z - me.z).normalize_or_zero();
        let side = Vec3::new(-to.z, 0.0, to.x);
        let face = to.x.atan2(to.z);
        let k = age / LASTS;
        g.set_fog_cap(gl, 0.25);
        g.set_blend(gl, true);
        let lk = |c: [f32; 3], e: f32| Look::glow(c, e).alpha(al);
        match s {
            Sighting::SkyWhale => {
                let p = at + to * 15.0 + Vec3::Y * 15.0 + side * (k * 70.0 - 35.0) + Vec3::Y * (2.0 * (age * 0.5).sin());
                let yaw = side.x.atan2(side.z);
                // A whale swimming through the sky with a tiny house and a tree on its back.
                let roll = 0.06 * (age * 0.7).sin();
                g.draw(gl, Mesh::Blend(Part::WhaleBody), &xform_rot(p, Vec3::splat(14.0), yaw, 0.04 * (age * 0.5).sin(), roll), &lk([0.45, 0.55, 0.75], 0.5));
                g.draw(gl, Mesh::Blend(Part::WhaleTail), &xform_rot(p - side * 14.0 + Vec3::Y * 0.7, Vec3::splat(14.0), yaw, 0.3 * (age * 1.5).sin(), roll), &lk([0.4, 0.5, 0.7], 0.5));
                // The house's window is lit.
                g.draw(gl, Mesh::Sphere, &xform(xform_rot(p, Vec3::splat(14.0), yaw, 0.0, roll).transform_point3(Vec3::new(0.06, 0.36, 0.33)), Vec3::splat(0.8)), &lk([1.0, 0.85, 0.5], 2.0));
            }
            Sighting::DoorInTheAir => {
                let p = at + Vec3::Y * (6.0 + 0.3 * (age * 0.8).sin());
                g.draw(gl, Mesh::Cube, &xform_rot(p, Vec3::new(2.2, 3.8, 0.12), face, 0.0, 0.0), &lk([1.0, 0.95, 0.8], 2.2));
                let frame = xform_rot(p - Vec3::Y * 2.0, Vec3::splat(1.35), face, 0.0, 0.06);
                g.draw(gl, Mesh::Blend(Part::DoorFrame), &frame, &lk([0.35, 0.22, 0.15], 0.4));
                g.draw(gl, Mesh::Blend(Part::DoorLeaf), &xform_rot(frame.transform_point3(Vec3::new(-0.8, 0.14, 0.0)), Vec3::splat(1.35), face + 1.1 + 0.2 * (age * 0.6).sin(), 0.0, 0.06), &lk([0.5, 0.35, 0.25], 0.5));
            }
            Sighting::TrainOverhead => {
                for i in 0..6 {
                    let p = at + Vec3::Y * 14.0 + side * (k * 120.0 - 60.0 - i as f32 * 5.4);
                    let yaw = side.x.atan2(side.z);
                    g.draw(gl, Mesh::Blend(Part::TrainCar), &xform_rot(p, Vec3::ONE, yaw, 0.0, 0.03 * (age * 3.0 + i as f32).sin()), &lk([0.3, 0.32, 0.4], 0.3));
                    g.draw(gl, Mesh::Cube, &xform_rot(p + Vec3::Y * 0.3, Vec3::new(2.5, 0.7, 4.2), yaw, 0.0, 0.0), &lk([1.0, 0.9, 0.55], 1.8));
                }
            }
            Sighting::FarWaver => {
                g.draw(gl, Mesh::Cylinder, &xform(at + Vec3::Y * 0.8, Vec3::new(0.5, 1.6, 0.5)), &lk([0.9, 0.85, 0.8], 0.6));
                g.draw(gl, Mesh::Sphere, &xform(at + Vec3::Y * 1.85, Vec3::splat(0.5)), &lk([0.95, 0.9, 0.85], 0.6));
                let wave = 0.6 * (age * 5.0).sin();
                g.draw(gl, Mesh::Cylinder, &xform_rot(at + side * 0.45 + Vec3::Y * 2.0, Vec3::new(0.14, 1.0, 0.14), face, 0.0, 0.5 + wave), &lk([0.95, 0.9, 0.85], 0.6));
            }
            Sighting::SecondMoon => {
                let p = at + to * 80.0 + Vec3::Y * 55.0;
                g.draw(gl, Mesh::Sphere, &xform(p, Vec3::splat(14.0)), &lk([1.0, 0.8, 0.85], 1.6));
            }
            Sighting::EyeInTheGround => {
                let open = (age / 4.0).clamp(0.0, 1.0) * (1.0 - ((age - LASTS + 4.0) / 4.0).clamp(0.0, 1.0));
                let p = at - to * 14.0 + Vec3::Y * 0.05;
                g.draw(gl, Mesh::Sphere, &xform_rot(p, Vec3::new(7.0, 0.1, 3.2 * open + 0.05), face + std::f32::consts::FRAC_PI_2, 0.0, 0.0), &lk([0.95, 0.93, 0.9], 0.9));
                g.draw(gl, Mesh::Sphere, &xform(p + Vec3::Y * 0.05, Vec3::new(2.2 * open, 0.12, 2.2 * open)), &lk([0.15, 0.1, 0.2], 0.4));
            }
            Sighting::TinyHouse => {
                let p = at + to * 30.0;
                let m = xform_rot(p, Vec3::ONE, face + std::f32::consts::PI, 0.0, 0.0);
                g.draw(gl, Mesh::Blend(Part::TinyHouse), &m, &lk([0.9, 0.85, 0.75], 0.7));
                g.draw(gl, Mesh::Sphere, &xform(m.transform_point3(Vec3::new(-0.3, 0.6, 0.64)), Vec3::splat(0.22)), &lk([1.0, 0.85, 0.5], 2.0));
            }
            Sighting::BusStop => {
                let p = at - to * 12.0;
                g.draw(gl, Mesh::Blend(Part::BusStop), &xform_rot(p, Vec3::ONE, face + std::f32::consts::PI, 0.0, 0.0), &lk([0.6, 0.6, 0.65], 0.4));
                g.draw(gl, Mesh::Sphere, &xform(p + Vec3::Y * 2.75 - to * 0.05, Vec3::new(0.7, 0.7, 0.1)), &lk([0.9, 0.3, 0.3], 1.0));
            }
            Sighting::PaperBirds => {
                for i in 0..14 {
                    let a = i as f32 * 0.45 + age * 0.6;
                    let p = at - to * 10.0 + Vec3::new(a.cos() * 6.0, 7.0 + (a * 2.0).sin() * 1.5, a.sin() * 6.0);
                    let flap = 0.7 * (age * 9.0 + i as f32).sin();
                    g.draw(gl, Mesh::Blend(Part::PaperBird), &xform_rot(p, Vec3::new(2.0, 2.0 * (1.0 + 0.5 * flap), 2.0), -a + std::f32::consts::PI, 0.0, 0.2 * flap), &lk([0.97, 0.96, 0.92], 0.8));
                }
            }
            Sighting::UpwardSnow => {
                for i in 0..60 {
                    let h = ((i as f32 * 0.37 + age * 0.25) % 1.0) * 12.0;
                    let ang = i as f32 * 2.399;
                    let r = 2.0 + (i % 7) as f32 * 1.4;
                    let p = me + Vec3::new(ang.cos() * r, h, ang.sin() * r);
                    g.draw(gl, Mesh::Sphere, &xform(p, Vec3::splat(0.07)), &lk([1.0, 1.0, 1.0], 1.5));
                }
            }
        }
        g.set_blend(gl, false);
        g.set_fog_cap(gl, 1.0);
        let _ = t;
    }

    fn draw_beings(&self, gl: &glow::Context, sim: &Sim, spec: &Spec, t: f32, far: f32) {
        use crate::beings::{CritterKind, NpcKind};
        use crate::blend::Part;
        let g = &self.gfx;
        let kit = crate::models::Kit { g, gl };
        let me = sim.p.pos;
        let half = std::f32::consts::FRAC_PI_2;
        let plane = sim.plane as u8;
        self.draw_sighting(gl, sim, t);
        self.draw_aging(gl, sim, t);
        self.draw_secret(gl, sim, spec, t);
        // The Gray Man: tall, thin, flat gray, arms hanging, no face. He fades in and out.
        if let Some(gm) = sim.gray.as_ref() {
            let al = gm.alpha();
            if al > 0.02 {
                let to = Vec3::new(me.x - gm.pos.x, 0.0, me.z - gm.pos.z).normalize_or_zero();
                let side = Vec3::new(to.z, 0.0, -to.x);
                let sway = 0.04 * (t * 1.1).sin();
                let p = gm.pos + side * sway;
                let grey = [0.46, 0.46, 0.48];
                g.set_fog_cap(gl, 0.6);
                g.set_blend(gl, al < 0.98);
                let lk = Look::glow(grey, 0.12).alpha(al);
                // Sculpted in Blender: a long flared coat with its arms hanging straight, a smooth
                // faceless head on a long neck, and a hat a little too tall, its crown leaning.
                let face = to.x.atan2(to.z);
                g.draw(gl, Mesh::Blend(Part::GrayCoat), &xform_rot(p, Vec3::ONE, face, 0.0, sway * 0.5), &lk);
                g.draw(gl, Mesh::Blend(Part::GrayHead), &xform_rot(p + Vec3::Y * 2.42, Vec3::ONE, face, 0.0, 0.0), &lk);
                let hat = Look::glow([0.3, 0.3, 0.32], 0.1).alpha(al);
                g.draw(gl, Mesh::Blend(Part::GrayHat), &xform_rot(p + Vec3::Y * 2.98, Vec3::ONE, face + 0.4, 0.0, 0.07), &hat);
                g.set_blend(gl, false);
                g.set_fog_cap(gl, 1.0);
            }
        }
        for (i, n) in sim.npcs.iter().enumerate() {
            if n.plane != plane || (n.pos - me).length() > far + 10.0 {
                continue;
            }
            let p = n.pos;
            let f = n.face;
            let fwd = Vec3::new(f.sin(), 0.0, f.cos());
            let side = Vec3::new(fwd.z, 0.0, -fwd.x);
            let breathe = 1.0 + 0.03 * (t * 1.6 + i as f32).sin();
            let robe = mix(scale3(spec.wall, 0.5), [0.2, 0.18, 0.25], 0.5);
            g.set_fog_cap(gl, 0.5);
            match n.kind {
                NpcKind::Keeper => {
                    // Tall, robed, a lantern of rings held out before it.
                    // A hooded robe and a long pale mask (sculpted in Blender).
                    g.draw(gl, Mesh::Blend(Part::KeeperRobe), &xform_rot(p, Vec3::new(1.0, breathe, 1.0), f, 0.0, 0.0), &Look::flat(robe));
                    g.draw(gl, Mesh::Blend(Part::KeeperMask), &xform_rot(p + Vec3::Y * 3.2 * breathe + fwd * 0.08, Vec3::ONE, f, 0.0, 0.0), &Look::flat([0.85, 0.82, 0.75]));
                    g.draw(gl, Mesh::Torus, &xform_rot(p + Vec3::Y * 3.9, Vec3::new(1.0, 1.0, 0.25), t * 0.4, half, 0.0), &Look::glow([1.0, 0.9, 0.6], 1.4));
                    kit.limb(Mesh::Cylinder, p + Vec3::Y * 2.3 + side * 0.4, p + Vec3::Y * 2.0 + fwd * 1.1 + side * 0.5, 0.08, &Look::flat(robe));
                    kit.orrery(p + Vec3::Y * 1.6 + fwd * 1.2 + side * 0.5, 0.35, t, [1.0, 0.85, 0.5], [1.0, 0.95, 0.8], 1.2);
                    kit.limb(Mesh::Cylinder, p + Vec3::Y * 3.6 - side * 0.6, p - side * 0.7, 0.06, &Look::flat([0.4, 0.3, 0.2]));
                }
                NpcKind::Cartographer => {
                    g.draw(gl, Mesh::Blend(Part::CartoCoat), &xform_rot(p, Vec3::new(1.0, breathe, 1.0), f, 0.0, 0.0), &Look::flat(mix(robe, [0.35, 0.28, 0.18], 0.6)));
                    g.draw(gl, Mesh::Blend(Part::CartoHead), &xform_rot(p + Vec3::Y * 2.45, Vec3::ONE, f, 0.0, 0.0), &Look::flat([0.85, 0.8, 0.7]));
                    // A wide floppy hat and a magnifying ring for an eye.
                    g.draw(gl, Mesh::Blend(Part::CartoHat), &xform_rot(p + Vec3::Y * 2.72, Vec3::ONE, f, 0.0, 0.0), &Look::flat([0.3, 0.22, 0.15]));
                    g.draw(gl, Mesh::Torus, &xform_rot(p + Vec3::Y * 2.5 + fwd * 0.3, Vec3::new(0.45, 0.45, 0.3), f, 0.0, 0.0), &Look::glow([0.9, 0.95, 1.0], 1.0));
                    // Maps orbiting like moths.
                    for k in 0..5 {
                        let a = k as f32 / 5.0 * std::f32::consts::TAU + t * 0.5;
                        let o = Vec3::new(a.cos() * 1.5, 1.6 + 0.4 * (t * 1.3 + k as f32).sin(), a.sin() * 1.5);
                        g.draw(gl, Mesh::Cube, &xform_rot(p + o, Vec3::new(0.55, 0.02, 0.4), -a, 0.3 * (t + k as f32).sin(), 0.2), &Look::glow([0.95, 0.9, 0.75], 0.4));
                    }
                }
                NpcKind::LostOne => {
                    // Small, hunched, see-through; one hand reaching.
                    g.set_blend(gl, true);
                    let sob = 0.04 * (t * 7.0).sin().abs();
                    g.draw(gl, Mesh::Blend(Part::LostBody), &xform_rot(p, Vec3::new(1.0, 1.0 + sob, 1.0), f, 0.0, 0.0), &Look::glow([0.75, 0.85, 1.0], 0.6).alpha(0.55));
                    g.draw(gl, Mesh::Blend(Part::LostHead), &xform_rot(p + Vec3::Y * 1.45 + fwd * 0.2, Vec3::ONE, f, 0.0, 0.0), &Look::glow([0.8, 0.9, 1.0], 0.7).alpha(0.6));
                    g.set_blend(gl, false);
                    for s in [-1.0f32, 1.0] {
                        g.draw(gl, Mesh::Sphere, &xform(p + Vec3::Y * 1.5 + fwd * 0.48 + side * 0.13 * s, Vec3::splat(0.08)), &Look::flat([0.05, 0.05, 0.1]));
                    }
                    let tear = (t * 1.5 + i as f32) % 1.0;
                    g.draw(gl, Mesh::Sphere, &xform(p + Vec3::Y * (1.4 - tear * 1.2) + fwd * 0.5, Vec3::splat(0.07)), &Look::glow([0.6, 0.9, 1.0], 1.5));
                    kit.limb(Mesh::Cylinder, p + Vec3::Y * 1.0 + side * 0.3, p + Vec3::Y * 1.2 + fwd * 0.9 + side * 0.4, 0.06, &Look::glow([0.75, 0.85, 1.0], 0.5));
                }
                NpcKind::Sleeper => {
                    // Lying on the air, a blanket of rings, letters rising.
                    let bob = 0.15 * (t * 0.8).sin();
                    let body = p + Vec3::Y * (1.2 + bob);
                    g.draw(gl, Mesh::Blend(Part::SleeperBody), &xform_rot(body, Vec3::ONE, f, 0.0, 0.0), &Look::flat(mix(spec.accent, [0.9, 0.85, 0.95], 0.6)));
                    g.draw(gl, Mesh::Blend(Part::SleeperHead), &xform_rot(body + fwd * 1.2 + Vec3::Y * 0.2, Vec3::ONE, f, 0.0, 0.0), &Look::flat([0.88, 0.8, 0.72]));
                    for k in 0..3 {
                        g.draw(gl, Mesh::Torus, &xform_rot(body - fwd * (0.5 * k as f32 - 0.4), Vec3::new(1.4, 1.1, 0.3), f, 0.0, 0.0), &Look::glow(spec.accent, 0.5));
                    }
                    for k in 0..3 {
                        let z = (t * 0.5 + k as f32 / 3.0) % 1.0;
                        g.draw(gl, Mesh::Octahedron, &xform_rot(body + fwd * 1.2 + Vec3::Y * (0.8 + z * 2.0) + side * z * 0.6, Vec3::splat(0.2 + z * 0.15), t, 0.0, 0.0), &Look::glow([0.9, 0.9, 1.0], 1.0 - z * 0.7));
                    }
                }
                NpcKind::Ferryman => {
                    // Hooded, very tall, with a long pole and a ribbon of the other side.
                    g.draw(gl, Mesh::Blend(Part::FerryRobe), &xform_rot(p, Vec3::ONE, f, 0.0, 0.0), &Look::flat([0.12, 0.1, 0.16]));
                    g.draw(gl, Mesh::Blend(Part::FerryHood), &xform_rot(p + Vec3::Y * 3.4 + fwd * 0.1, Vec3::ONE, f, 0.0, 0.0), &Look::flat([0.08, 0.06, 0.1]));
                    for s in [-1.0f32, 1.0] {
                        g.draw(gl, Mesh::Sphere, &xform(p + Vec3::Y * 3.45 + fwd * 0.42 + side * 0.15 * s, Vec3::splat(0.07)), &Look::glow([0.6, 1.0, 0.9], 2.0));
                    }
                    kit.limb(Mesh::Cylinder, p + side * 0.8 - Vec3::Y * 0.2, p + side * 0.9 + Vec3::Y * 4.6, 0.06, &Look::flat([0.35, 0.28, 0.2]));
                    g.draw(gl, Mesh::Mobius, &xform_rot(p + side * 0.9 + Vec3::Y * 4.8, Vec3::splat(1.0), t * 0.8, 0.4, 0.0), &Look::glow([0.6, 1.0, 0.9], 1.2));
                }
            }
            // A sign that they have something to say.
            let talkable = n.stage != 2 || n.kind == NpcKind::LostOne && n.stage == 1;
            let top = p + Vec3::Y * if n.kind == NpcKind::Sleeper { 3.2 } else if n.kind == NpcKind::LostOne { 2.4 } else { 4.6 };
            if talkable && sim.talk.as_ref().map_or(true, |tk| tk.npc != i) {
                let c = if n.kind == NpcKind::LostOne && n.stage == 1 && sim.keepsake_taken { [1.0, 0.85, 0.3] } else { [1.0, 1.0, 1.0] };
                for k in 0..3 {
                    g.draw(gl, Mesh::Sphere, &xform(top + Vec3::new((k as f32 - 1.0) * 0.32, 0.1 * (t * 4.0 + k as f32).sin(), 0.0), Vec3::splat(0.17)), &Look::glow(c, 1.4));
                }
            }
            g.set_fog_cap(gl, 1.0);
        }
        // The keepsake: a small bright thing on a pillow of light.
        if let Some((k, pl)) = sim.dream.keepsake {
            if !sim.keepsake_taken {
                let (show, dy, ghost) = self.place(sim, pl as usize);
                let (x, z) = Dream::center(k);
                let p = Vec3::new(x, dy, z);
                if show && ghost {
                    self.ghost_marker(gl, p, [0.7, 0.9, 1.0], t, Mesh::Gem);
                } else if show {
                    g.set_fog_cap(gl, 0.4);
                    g.draw(gl, Mesh::Gem, &xform_rot(p + Vec3::Y * (1.0 + 0.15 * (t * 2.0).sin()), Vec3::new(0.5, 0.7, 0.5), t, 0.0, 0.0), &Look::glow([0.75, 0.9, 1.0], 1.8));
                    kit.orbit(p + Vec3::Y * 1.0, 0.8, 4, t * 2.0, 0.4, Mesh::Sphere, 0.08, &Look::glow([1.0, 1.0, 1.0], 2.0));
                    g.set_blend(gl, true);
                    g.draw(gl, Mesh::Cylinder, &xform(p + Vec3::Y * 8.0, Vec3::new(0.1, 16.0, 0.1)), &Look::glow([0.75, 0.9, 1.0], 1.2).alpha(0.3));
                    g.set_blend(gl, false);
                    g.set_fog_cap(gl, 1.0);
                }
            }
        }
        // Wildlife.
        for (i, c) in sim.critters.iter().enumerate() {
            if c.plane != plane || (c.pos - me).length() > far {
                continue;
            }
            let p = c.pos;
            let f = c.face;
            let fwd = Vec3::new(f.sin(), 0.0, f.cos());
            let side = Vec3::new(fwd.z, 0.0, -fwd.x);
            let ph = c.phase;
            let warm = if c.friend { 0.4 } else { 0.0 };
            match c.kind {
                CritterKind::Wisp => {
                    let at = p + Vec3::Y * (1.3 + 0.3 * (ph * 2.0).sin());
                    let col = mix(spec.accent, [1.0, 1.0, 0.9], 0.4 + warm);
                    g.draw(gl, Mesh::Blend(Part::WispFlame), &xform_rot(at, Vec3::splat(0.6), f + 0.3 * (ph * 2.0).sin(), 0.0, 0.15 * (ph * 3.0).sin()), &Look::glow(col, 1.8));
                    for k in 1..4 {
                        let back = at - fwd * 0.3 * k as f32 + Vec3::Y * 0.1 * (ph * 3.0 - k as f32).sin();
                        g.draw(gl, Mesh::Sphere, &xform(back, Vec3::splat(0.16 / k as f32 + 0.04)), &Look::glow(col, 1.4));
                    }
                }
                CritterKind::Hopper => {
                    let hop = if c.moving { (ph * 9.0).sin().abs() * 0.6 } else { (ph * 2.0).sin().abs() * 0.05 };
                    let sq = if c.moving { 1.0 + 0.15 * (ph * 18.0).cos() } else { 1.0 };
                    let at = p + Vec3::Y * (0.4 + hop);
                    let col = mix(spec.accent, [1.0, 0.95, 0.9], 0.5);
                    g.draw(gl, Mesh::Blend(Part::HopperBody), &xform_rot(at, Vec3::new(sq, 1.0, sq), f, 0.0, 0.0), &Look::glow(col, 0.3 + warm));
                    for s in [-1.0f32, 1.0] {
                        g.draw(gl, Mesh::Sphere, &xform(at + fwd * 0.33 + side * 0.13 * s + Vec3::Y * 0.1, Vec3::splat(0.06)), &Look::flat([0.05, 0.05, 0.08]));
                    }
                }
                CritterKind::Grazer => {
                    // Long-legged and slow, a neck like a question mark, a gem for a head.
                    let col = mix(scale3(spec.wall, 0.8), [0.85, 0.8, 0.7], 0.3);
                    let body = p + Vec3::Y * 2.2;
                    g.draw(gl, Mesh::Blend(Part::GrazerBody), &xform_rot(body, Vec3::ONE, f, 0.0, 0.0), &Look::flat(col));
                    for (k, (fx, sx)) in [(0.6f32, -1.0f32), (0.6, 1.0), (-0.6, -1.0), (-0.6, 1.0)].iter().enumerate() {
                        let swing = if c.moving { 0.35 * (ph * 3.0 + k as f32 * std::f32::consts::PI * 0.5).sin() } else { 0.0 };
                        let hip = body + fwd * *fx + side * 0.4 * sx - Vec3::Y * 0.3;
                        let foot = p + fwd * (*fx + swing) + side * 0.5 * sx;
                        kit.limb(Mesh::Cylinder, hip, foot, 0.08, &Look::flat(scale3(col, 0.7)));
                    }
                    let neck0 = body + fwd * 0.8 + Vec3::Y * 0.3;
                    let head = body + fwd * 1.6 + Vec3::Y * (1.5 + 0.1 * (ph * 0.7).sin());
                    kit.limb(Mesh::Cylinder, neck0, head, 0.12, &Look::flat(col));
                    g.draw(gl, Mesh::Blend(Part::GrazerHead), &xform_rot(head + fwd * 0.2, Vec3::splat(1.3), f, 0.3, 0.0), &Look::glow(mix(col, spec.accent, 0.5), 0.3 + warm));
                    g.draw(gl, Mesh::Torus, &xform_rot(body + Vec3::Y * 0.9, Vec3::new(1.1, 1.1, 0.2), ph * 0.5, half, 0.0), &Look::glow(spec.accent, 0.6));
                }
                CritterKind::Flutter => {
                    // Three paper wings circling a point.
                    let at = p + Vec3::Y * (1.6 + 0.4 * (ph * 1.3).sin());
                    for k in 0..3 {
                        let a = ph * 3.0 + k as f32 * 2.09;
                        let o = Vec3::new(a.cos() * 0.6, 0.2 * (a * 2.0).sin(), a.sin() * 0.6);
                        let flap = (ph * 22.0 + k as f32).sin() * 0.7;
                        for s in [-1.0f32, 1.0] {
                            g.draw(gl, Mesh::Blend(Part::FlutterWing), &xform_rot(at + o, Vec3::new(s, 1.0, 1.0), -a, 0.0, flap * s), &Look::glow([0.95, 0.93, 0.88], 0.3 + warm));
                        }
                    }
                }
                CritterKind::Crawler => {
                    let col = mix(spec.accent, spec.floor, 0.4);
                    let stretch = if c.moving { 1.0 + 0.15 * (ph * 4.0).sin() } else { 1.0 };
                    g.draw(gl, Mesh::Blend(Part::CrawlerBody), &xform_rot(p + Vec3::Y * 0.2, Vec3::new(1.0, 1.0, stretch), f, 0.0, 0.0), &Look::flat(scale3(col, 0.8)));
                    g.draw(gl, Mesh::Blend(Part::CrawlerShell), &xform_rot(p + Vec3::Y * 0.62 - fwd * 0.1, Vec3::splat(1.1), f, 0.0, 0.0), &Look::glow(col, 0.3 + warm));
                    for s in [-1.0f32, 1.0] {
                        kit.limb(Mesh::Cylinder, p + Vec3::Y * 0.3 + fwd * 0.5, p + Vec3::Y * 0.8 + fwd * 0.75 + side * 0.15 * s, 0.03, &Look::flat(scale3(col, 0.8)));
                        g.draw(gl, Mesh::Sphere, &xform(p + Vec3::Y * 0.82 + fwd * 0.77 + side * 0.15 * s, Vec3::splat(0.07)), &Look::glow([1.0, 1.0, 0.9], 1.4));
                    }
                }
            }
            if c.friend {
                g.draw(gl, Mesh::Octahedron, &xform_rot(p + Vec3::Y * (2.6 + if c.kind == CritterKind::Grazer { 2.0 } else { 0.0 }), Vec3::splat(0.14), t * 2.0 + i as f32, 0.0, 0.0), &Look::glow([1.0, 0.8, 0.9], 1.4));
            }
        }
    }

    /// The giants: huge, slow shapes out past the edge of the dream, half sunk in the fog
    /// of the abyss. They never come closer, but their eyes follow you.
    fn draw_colossi(&self, gl: &glow::Context, sim: &Sim, spec: &Spec, t: f32, cam_pos: Vec3, cam_look: Vec3) {
        use crate::blend::Part;
        use crate::models::{curl, twitch, wave, Basis, Colossus, Kit};
        use std::f32::consts::PI;
        let g = &self.gfx;
        let d = &sim.dream;
        let style = sim.look().style();
        let mut r = crate::rng::Rng::new(d.seed ^ 0xC0105);
        // Debug: DREAMSCAPE_GIANT=kind[,distance[,turn]] stands one giant of that kind in front
        // of the camera (turned `turn` radians off to the side).
        static FORCE_GIANT: std::sync::OnceLock<Option<(u8, f32, f32)>> = std::sync::OnceLock::new();
        let force = *FORCE_GIANT.get_or_init(|| {
            std::env::var("DREAMSCAPE_GIANT").ok().and_then(|v| {
                let mut it = v.split(',');
                let k = it.next()?.trim().parse().ok()?;
                let mut num = |d: f32| it.next().and_then(|x| x.trim().parse().ok()).unwrap_or(d);
                let dist = num(110.0);
                Some((k, dist, num(0.0)))
            })
        });
        let portrait = force.is_some() && giant_view_on();
        let cam_fwd = Vec3::new(cam_look.x, 0.0, cam_look.z).normalize_or_zero();
        let n = if force.is_some() { 1 } else if d.nightmare { 2 } else { match d.size { Size::Small => 1, Size::Medium => 2, _ => 3 } };
        // They live in the deep beyond the islands, drifting slowly round the dream.
        let world_mid = Vec3::new(0.5 * CELL * d.grid.w as f32, 0.0, 0.5 * CELL * d.grid.h as f32);
        let lv = sim.level() as f32 * crate::planes::LEVEL_H;
        let dark = scale3(mix(spec.fog, [0.0, 0.0, 0.0], 0.65), 0.5);
        let bone = scale3(mix(spec.fog, [0.0, 0.0, 0.0], 0.45), 0.75);
        let eye = if d.nightmare { [1.0, 0.16, 0.1] } else { mix(spec.accent, [1.0, 0.72, 0.28], 0.65) };
        let skin = Look::flat(dark);
        let bones = Look::flat(bone);
        let pick: &[u8] = if d.nightmare {
            &[2, 3, 1]
        } else if spec.sky {
            &[0, 4, 2]
        } else {
            match style {
                Style::Vast => &[1, 2, 0],
                Style::Uncanny => &[2, 3, 1],
                Style::Spirit => &[0, 1, 4],
                Style::Playful => &[4, 3, 0],
                Style::Trippy => &[3, 4, 2],
            }
        };
        // Debug: DREAMSCAPE_WATCH=notice,gaze pins how much every giant has noticed you.
        static FORCE_WATCH: std::sync::OnceLock<Option<(f32, f32)>> = std::sync::OnceLock::new();
        let watch = *FORCE_WATCH.get_or_init(|| {
            std::env::var("DREAMSCAPE_WATCH").ok().and_then(|v| {
                let mut it = v.split(',').map(|x| x.trim().parse::<f32>().ok());
                Some((it.next()??, it.next().flatten().unwrap_or(0.0)))
            })
        });
        let still = crate::notice::is_still(sim.idle_t, sim.reading);
        for i in 0..n {
            let kind = pick[(i + r.below(2)) % pick.len()];
            let a0 = r.f() * TAU;
            let dir = if r.chance(0.5) { 1.0 } else { -1.0 };
            let depth = if d.nightmare { 70.0 } else { 95.0 } + i as f32 * 26.0 + r.range(0.0, 14.0);
            let speed = r.range(0.9, 1.6);
            // Fixed in the world, circling the dream far out past its edge, so turning the
            // camera or walking shows them from new sides instead of dragging them along.
            let ring = depth + 0.5 * CELL * d.grid.w.max(d.grid.h) as f32;
            let mut att = self.giants.borrow()[i.min(2)];
            let th = a0 + dir * att.drift * speed / ring;
            let out = Vec3::new(th.cos(), 0.0, th.sin());
            let at = world_mid + out * ring - Vec3::Y * lv;
            let tan = Vec3::new(-th.sin(), 0.0, th.cos()) * dir;
            let (kind, at, tan) = match force {
                Some((k, dist, turn)) => {
                    let f = dust_engine::glam::Quat::from_rotation_y(-turn) * cam_fwd;
                    let tan = Vec3::new(-f.z, 0.0, f.x);
                    if portrait {
                        // A portrait: its face where the camera looks, `dist` away.
                        (k, cam_pos + cam_look * dist - Vec3::Y * FACE[k.min(4) as usize], tan)
                    } else {
                        // Where it would really be, straight ahead `dist` away.
                        (k, Vec3::new(cam_pos.x, -lv, cam_pos.z) + f * dist, tan)
                    }
                }
                None => (kind, at, tan),
            };
            let mut s = r.range(1.0, 1.25) * if d.nightmare { 1.2 } else { 1.0 };
            let mut at = at;
            if !portrait {
                // Sink or raise it so its face sits just over the horizon of your eyes, where a
                // level look finds it over the walls and islands: it watches from out of the
                // abyss, its body lost below. Further ones are bigger, so they all loom alike.
                let far = Vec3::new(at.x - cam_pos.x, 0.0, at.z - cam_pos.z).length();
                s *= (far / 150.0).clamp(0.85, 1.5);
                // In a nightmare it stands taller, peering in over the walls.
                let dip = if d.nightmare { -0.09 } else { -0.04 };
                at.y = cam_pos.y - far * dip - FACE[kind.min(4) as usize] * s;
            }
            // Does it see you? Standing still (or reading) it stops drifting and turns to face
            // you; keep the camera on it and it leans in, eyes burning, then sinks back into
            // the fog when you look away.
            att.step(self.frame_dt, still, crate::notice::is_staring(cam_look, at + Vec3::Y * FACE[kind.min(4) as usize] * s - cam_pos));
            if let Some((n, g)) = watch {
                att.notice = n;
                att.gaze = g;
            }
            self.giants.borrow_mut()[i.min(2)] = att;
            let lean = att.lean();
            let to_cam = Vec3::new(cam_pos.x - at.x, 0.0, cam_pos.z - at.z).normalize_or_zero();
            let tan = (tan * (1.0 - att.notice) + to_cam * att.notice).try_normalize().unwrap_or(tan);
            if !portrait {
                let far = Vec3::new(at.x - cam_pos.x, 0.0, at.z - cam_pos.z).length();
                at += to_cam * (lean * 0.3 * far.min(120.0));
                at.y += lean * 6.0 * s;
            }
            let eye = scale3(eye, 1.0 + 0.9 * att.gaze);
            // The fog takes everything hanging low: they rise out of it, never quite whole.
            let c = Colossus {
                kit: Kit { g, gl },
                cam: cam_pos,
                top: at.y - 4.0 * s,
                bottom: at.y - 70.0 * s,
                cap_hi: 0.32 - 0.16 * lean,
                cap_lo: 0.96 - 0.3 * lean,
                last_cap: std::cell::Cell::new(-1.0),
            };
            let b = Basis::facing(to_cam, 0.0);
            let seed = a0 * 3.7;
            match kind {
                0 => {
                    // The leviathan: a long skull with a hanging jaw full of needles, swimming
                    // through the abyss trailing tendrils, turning its head to look as it passes.
                    let segs = 20;
                    let mut pts = [Vec3::ZERO; 20];
                    let yh = -14.0 * s + 6.0 * s * (t * 0.11 + a0).sin();
                    for k in 0..segs {
                        let kf = k as f32;
                        pts[k] = at - tan * kf * 4.0 * s
                            + Vec3::new(-tan.z, 0.0, tan.x) * 5.0 * s * (t * 0.3 - kf * 0.36).sin()
                            + Vec3::Y * (yh + 4.0 * s * (t * 0.2 - kf * 0.3).sin() - kf * 0.5 * s);
                    }
                    let girth = |k: usize| -> f32 {
                        let u = k as f32 / (segs - 1) as f32;
                        s * (0.5 + 4.2 * (1.0 - u).powf(1.3) * if k == 0 { 0.8 } else { 1.0 })
                    };
                    for k in 0..segs - 1 {
                        c.segment(Mesh::Blend(Part::LevSegment), pts[k], pts[k + 1], girth(k), &skin);
                        // Bony spines down the back, raked backwards.
                        if k % 2 == 1 && k < segs - 4 {
                            let up = pts[k] + Vec3::Y * girth(k) * 0.8;
                            c.kit.limb(Mesh::Cone, up, up + Vec3::Y * girth(k) * 1.6 - tan * girth(k) * 1.4, girth(k) * 0.28, &bones);
                        }
                        // Pale lights along its flanks, rippling tailward.
                        if k % 3 == 2 && k < segs - 4 {
                            let side = Vec3::new(-tan.z, 0.0, tan.x);
                            for sd in [-1.0f32, 1.0] {
                                let gl_e = 1.1 + 1.2 * (t * 1.1 - k as f32 * 0.6).sin().max(0.0);
                                c.part(Mesh::Sphere, &b, pts[k] + side * sd * girth(k) * 0.92, Vec3::splat(girth(k) * 0.22), &Look::glow(eye, gl_e));
                            }
                        }
                    }
                    // Long tendrils trail from its belly, rippling behind it.
                    let fwd0 = (pts[0] - pts[1]).normalize_or_zero();
                    for k in (3..segs - 4).step_by(3) {
                        let back = (pts[k + 1] - pts[k]).normalize_or_zero();
                        let side = back.cross(Vec3::Y).normalize_or_zero();
                        let p = wave(pts[k] - Vec3::Y * girth(k) * 0.7, back * 0.7 - Vec3::Y * 0.7, side, 6, 4.5 * s, 0.0, 0.35, t * 0.7 - k as f32 * 0.5, 0.95);
                        c.tube(&p, girth(k) * 0.18, 0.12 * s, true, &skin);
                    }
                    // The head turns a little toward you as it passes.
                    let hs = s * 1.35;
                    let look = (fwd0 * 0.45 + (cam_pos - pts[0]).normalize_or_zero() * 0.55).normalize_or_zero();
                    let tw = twitch(t, 5.0, seed);
                    let hb = Basis::facing(look, 0.15 * (t * 0.2).sin() + 0.25 * tw);
                    let head = pts[0];
                    // The skull, sculpted in Blender: a long snout ending in a hook, sockets
                    // for its eyes, a crest of spines and a row of needles for teeth.
                    c.part(Mesh::Blend(Part::LevSkull), &hb, head, Vec3::splat(hs), &skin);
                    c.part(Mesh::Blend(Part::LevTeeth), &hb, head, Vec3::splat(hs), &bones);
                    let snout0 = hb.p(head, 0.0, 0.2 * hs, 7.0 * hs);
                    // The jaw hangs open, and now and then snaps shut.
                    let snap = (twitch(t, 4.0, seed + 2.0)).abs();
                    let gape = (0.7 + 0.25 * (t * 0.25 + a0).sin()) * (1.0 - snap.min(1.0));
                    let hinge = hb.p(head, 0.0, -2.6 * hs, 3.0 * hs);
                    let jd = (hb.f * gape.cos() - hb.u * gape.sin()).normalize();
                    let ud = (hb.u * gape.cos() + hb.f * gape.sin()).normalize();
                    let jb = Basis::aim(jd, ud);
                    c.part(Mesh::Blend(Part::LevJaw), &jb, hinge, Vec3::splat(hs), &skin);
                    c.part(Mesh::Blend(Part::LevJawTeeth), &jb, hinge, Vec3::splat(hs), &bones);
                    // A dim light deep in its throat.
                    let throat = hinge.lerp(snout0, 0.5) + hb.f * 2.5 * hs;
                    c.part(Mesh::Sphere, &hb, throat, Vec3::new(3.6, 3.0 * (0.4 + gape), 4.0) * hs, &Look::glow(mix(eye, [1.0, 0.3, 0.15], 0.5), 1.1 + 0.4 * (t * 0.8).sin()));
                    // So it reads head-on and not as a dark mass: broad webbed fins either side of
                    // its skull that row slowly, a lure on a stalk arching out over its snout
                    // like a deep-sea angler's, and rows of pale lights down its snout and jaws.
                    let glim = mix(eye, [0.55, 0.95, 1.0], 0.55);
                    for sd in [-1.0f32, 1.0] {
                        // Fanned out to the sides with their faces turned forward, like great ears,
                        // so they show from the front; they beat slowly.
                        let (sa, ca) = (0.35 + 0.25 * (t * 0.9 + a0 + sd).sin()).sin_cos();
                        let fb = Basis { r: hb.r * ca - hb.u * sa, u: -hb.f, f: hb.u * ca + hb.r * sa };
                        c.part(Mesh::Blend(Part::LevFin), &fb, hb.p(head, sd * 3.8 * hs, 0.6 * hs, -1.0 * hs), Vec3::new(sd, 1.0, 1.0) * 0.95 * hs, &Look::glow(mix(dark, glim, 0.4), 0.45));
                    }
                    let root = hb.p(head, 0.0, 4.4 * hs, 2.6 * hs);
                    let lure = 0.9 * hs;
                    c.part(Mesh::Blend(Part::LevLure), &hb, root, Vec3::splat(lure), &bones);
                    let bulb = root + hb.u * 2.7 * lure + hb.f * 11.5 * lure;
                    c.part(Mesh::Sphere, &hb, bulb, Vec3::splat((1.8 + 0.2 * (t * 2.0).sin()) * hs), &Look::glow(mix(glim, [1.0, 1.0, 0.85], 0.5), 2.4));
                    for (k, (x, y, z, r)) in [(1.6f32, 2.3f32, 9.0f32, 1.0f32), (1.2, 1.5, 12.0, 0.9), (0.8, 0.4, 14.9, 0.8), (2.9, -1.4, 5.5, 0.9), (2.3, -2.0, 9.0, 0.85), (1.5, -2.7, 12.0, 0.75), (3.4, 3.6, 3.2, 1.0), (2.6, 4.3, 0.0, 0.9)].into_iter().enumerate() {
                        for sd in [-1.0f32, 1.0] {
                            let e = 1.2 + 0.9 * (t * 1.4 - k as f32 * 0.7).sin().max(0.0);
                            c.part(Mesh::Sphere, &hb, hb.p(head, sd * x * hs, y * hs, z * hs), Vec3::splat(r * hs), &Look::glow(glim, e));
                        }
                    }
                    // A row of small eyes down each side of the skull, all turned on you.
                    for sd in [-1.0f32, 1.0] {
                        for k in 0..2 {
                            let kf = k as f32;
                            c.eye(hb.p(head, sd * (3.7 - kf * 0.4) * hs, (1.6 - kf * 0.3) * hs, (6.0 - kf * 3.2) * hs), (1.5 - kf * 0.5) * hs, eye, 1.3, if k == 0 { 0.18 } else { 0.0 }, t, seed + kf + sd * 5.0);
                        }
                    }
                    // Tendrils hanging from the jaw and the tail, drifting behind.
                    for sd in [-1.0f32, 1.0] {
                        let root = hb.p(head, sd * 2.5 * hs, -2.0 * hs, 8.0 * hs);
                        let dir = -hb.f - Vec3::Y * 0.25 + hb.r * sd * 0.5;
                        let p = wave(root, dir, hb.u, 7, 6.0 * hs, 0.0, 0.3, t * 0.7 + sd, 0.95);
                        c.tube(&p, 0.4 * hs, 0.12 * hs, false, &skin);
                        c.part(Mesh::Sphere, &hb, p[7], Vec3::splat(0.7 * hs), &Look::glow(eye, 1.4));
                    }
                    let tail = pts[segs - 1];
                    let tdir = (pts[segs - 1] - pts[segs - 2]).normalize_or_zero();
                    for k in 0..2 {
                        let kf = k as f32 - 0.5;
                        let p = curl(tail, tdir + Vec3::new(-tan.z, 0.0, tan.x) * kf * 0.5, Vec3::Y, 5, 5.0 * s, 0.25 * (t * 0.4 + kf).sin() + kf * 0.1, 0.9);
                        c.tube(&p, 0.8 * s, 0.15 * s, true, &skin);
                    }
                }
                1 => {
                    // The hollow one: a starved thing crawling through the abyss on long arms,
                    // its back a ribcage of arches you can see the fog through, its head
                    // hanging low on a long neck, and a cluster of eyes turned on you.
                    let bb = Basis::facing(tan, 0.0);
                    let step = t * 0.16 + a0;
                    let bob = 1.5 * s * (step * 2.0).sin();
                    let base = at + Vec3::Y * (-6.0 * s + bob);
                    // The spine arches from the haunches up over a hump and down to the shoulders.
                    let mut sp = [Vec3::ZERO; 9];
                    for k in 0..9 {
                        let u = k as f32 / 8.0;
                        sp[k] = bb.p(base, 0.0, -10.0 * s + 22.0 * s * (PI * (0.15 + u * 0.7)).sin() - u * 4.0 * s, (-38.0 + u * 52.0) * s);
                    }
                    c.tube(&sp, 2.4 * s, 2.0 * s, false, &bones);
                    for k in (1..8).step_by(2) {
                        c.kit.limb(Mesh::Cone, sp[k], sp[k] + Vec3::Y * 4.5 * s - bb.f * 1.5 * s, 0.7 * s, &bones);
                    }
                    // Ribs: arches springing from the spine, curling down and in.
                    for k in 2..7 {
                        let kf = k as f32 + 0.5;
                        let len = (4.5 + 3.5 * (PI * (kf - 1.0) / 7.0).sin()) * s;
                        for sd in [-1.0f32, 1.0] {
                            let breathe = 0.05 * (t * 0.5).sin();
                            let p = curl(sp[k], bb.r * sd + Vec3::Y * 0.5 - bb.f * 0.1, (bb.f * sd + Vec3::Y * 0.45 * sd).normalize(), 4, len * 1.05, 0.68 + breathe, 0.95);
                            c.tube(&p, 0.75 * s, 0.4 * s, false, &bones);
                        }
                    }
                    // Haunches sinking into the fog.
                    for sd in [-1.0f32, 1.0] {
                        let hip = bb.p(sp[0], sd * 4.0 * s, 0.0, 0.0);
                        let knee = bb.p(hip, sd * 7.0 * s, -14.0 * s, 6.0 * s + 3.0 * s * (step + sd).sin());
                        let foot = bb.p(knee, sd * 2.0 * s, -26.0 * s, -6.0 * s);
                        c.tube(&[hip, knee, foot], 2.6 * s, 1.6 * s, false, &skin);
                    }
                    // Long arms with the elbows high above the shoulders, like a mantis,
                    // the hands reaching forward and planting in the fog.
                    let shoulders = sp[8];
                    for sd in [-1.0f32, 1.0] {
                        let ph = step + if sd > 0.0 { 0.0 } else { PI };
                        let lift = ph.sin().max(0.0);
                        let sh = bb.p(shoulders, sd * 5.0 * s, -1.0 * s, 0.0);
                        let elbow = bb.p(sh, sd * 10.0 * s, 14.0 * s + 5.0 * s * lift, 8.0 * s + 6.0 * s * ph.cos());
                        let wrist = bb.p(elbow, sd * 3.0 * s, -30.0 * s + 8.0 * s * lift, 16.0 * s + 8.0 * s * ph.cos());
                        c.tube(&[sh, elbow], 1.9 * s, 1.5 * s, false, &skin);
                        c.tube(&[elbow, wrist], 1.5 * s, 1.0 * s, false, &skin);
                        c.part(Mesh::Sphere, &bb, elbow, Vec3::splat(3.2 * s), &bones);
                        let hb = Basis::facing(bb.f * 0.6 - Vec3::Y * 0.8 + bb.r * sd * 0.3, 0.0);
                        c.hand(wrist, &hb, 6.0 * s, 0.35 + 0.3 * lift, 0.0, seed + sd, &skin);
                    }
                    // The neck hangs down from the shoulders; the head lifts to look at you.
                    let tw = twitch(t, 6.5, seed);
                    let n1 = bb.p(shoulders, 0.0, -3.0 * s, 7.0 * s);
                    let n2 = bb.p(shoulders, 0.0, -9.0 * s, 12.0 * s);
                    let head = bb.p(shoulders, 2.0 * s * tw, -12.0 * s + 1.5 * s * (t * 0.3).sin(), 17.0 * s);
                    c.tube(&[shoulders, n1, n2, head], 2.2 * s, 1.5 * s, false, &skin);
                    let look = (cam_pos - head).normalize_or_zero();
                    let hb = Basis::facing(bb.f.lerp(look, 0.8), 0.5 * tw + 0.2 * (t * 0.13).sin());
                    c.part(Mesh::Blend(Part::HollowSkull), &hb, head, Vec3::splat(s), &skin);
                    // A long thin jaw hanging slack.
                    let jaw = hb.p(head, 0.0, -2.5 * s, 3.0 * s);
                    c.part(Mesh::Blend(Part::HollowJaw), &hb, jaw, Vec3::splat(s), &bones);
                    // Eyes clustered over the face like eggs, not quite in rows.
                    let spots: [(f32, f32, f32); 7] = [(0.0, 1.4, 1.5), (-2.3, 0.7, 1.0), (2.4, 0.9, 1.1), (-1.2, -1.0, 0.8), (1.3, -0.9, 0.75), (-0.6, 3.0, 0.65), (1.8, 2.8, 0.6)];
                    for (k, (x, y, er)) in spots.iter().enumerate() {
                        c.eye(hb.p(head, x * s, y * s, 5.4 * s), er * s, eye, 1.3, if k == 0 { 0.2 } else { 0.0 }, t, seed + k as f32 * 1.9);
                    }
                }
                2 => {
                    // The tall one: a thin figure far too tall, standing in the abyss and
                    // stooped toward the islands; arms that hang past its knees and bend the
                    // wrong way, one of them slowly lifting to reach for you; a small smooth
                    // head with one eye and a thin, too-wide smile, tilting as it watches.
                    let sway = (t * 0.11 + a0).sin();
                    let tw = twitch(t, 6.0, seed);
                    let base = at + Vec3::Y * (-14.0 * s);
                    // The spine stoops: upright at the hips, bowed forward over the chest.
                    let sp = |y: f32| {
                        let u = ((y + 60.0) / 60.0).clamp(0.0, 1.2);
                        b.p(base, sway * (y + 70.0) * 0.05 * s, y * s - u * u * 6.0 * s, u * u * 16.0 * s)
                    };
                    let pelvis = sp(-58.0);
                    let waist = sp(-44.0);
                    let chest = sp(-26.0);
                    let sc = sp(-8.0);
                    c.tube(&[pelvis, waist, chest, sc], 1.5 * s, 1.9 * s, false, &skin);
                    // A narrow ribcage and a pelvis, the waist between them far too thin.
                    let tb = Basis::aim(b.f, (sc - waist).normalize());
                    c.part(Mesh::Blend(Part::TallRibs), &tb, chest.lerp(sc, 0.3), Vec3::splat(s), &skin);
                    c.part(Mesh::Blend(Part::TallPelvis), &tb, pelvis, Vec3::splat(s), &skin);
                    for sd in [-1.0f32, 1.0] {
                        let hip = b.p(pelvis, sd * 3.0 * s, -1.0 * s, 0.0);
                        let knee = b.p(hip, sd * 2.5 * s, -26.0 * s, 4.0 * s);
                        let foot = b.p(knee, sd * 1.0 * s, -32.0 * s, -4.0 * s);
                        c.tube(&[hip, knee, foot], 1.9 * s, 1.1 * s, false, &skin);
                        c.part(Mesh::Sphere, &b, knee, Vec3::splat(3.0 * s), &skin);
                    }
                    // The neck comes out of the front of its chest, and the head hangs at its
                    // shoulders, tipped over at an angle no neck allows.
                    let n1 = b.p(sc, 0.0, 3.0 * s, 4.0 * s);
                    let head = b.p(sc, tw * 1.5 * s + sway * s, 3.5 * s + 0.6 * s * (t * 0.27).sin(), 8.5 * s);
                    c.tube(&[sc, n1, head], 1.3 * s, 0.9 * s, false, &skin);
                    let look = (cam_pos - head).normalize_or_zero();
                    let hb = Basis::facing(b.f.lerp(look, 0.9), 0.5 + 0.6 * tw + 0.1 * (t * 0.09 + a0).sin());
                    let hc = hb.p(head, 0.0, 2.2 * s, 0.5 * s);
                    c.part(Mesh::Blend(Part::TallHead), &hb, hc, Vec3::splat(s), &skin);
                    c.eye(hb.p(hc, 0.0, 1.0 * s, 2.25 * s), 0.95 * s, eye, 1.6, 0.18, t, seed);
                    for sd in [-1.0f32, 1.0] {
                        // One arm hangs to its knees; the other lifts, slowly, to reach for you.
                        let raise = if sd > 0.0 { (0.5 + 0.5 * (t * 0.05 + a0).sin()).powf(2.0) } else { 0.0 };
                        let swing = (t * 0.13 + a0 + sd).sin();
                        let sh = b.p(sc, sd * 8.0 * s, -3.5 * s, -2.0 * s);
                        c.bone(b.p(sc, 0.0, 0.5 * s, -1.0 * s), sh, 1.2 * s, &skin);
                        c.part(Mesh::Sphere, &b, sh, Vec3::splat(3.0 * s), &skin);
                        // The elbow bends out and back, the wrong way.
                        let hang_e = b.p(sh, sd * 6.0 * s, -28.0 * s, -6.0 * s + swing * s);
                        let hang_w = b.p(hang_e, -sd * 2.0 * s, -30.0 * s, 6.0 * s + swing * 1.5 * s);
                        let reach_e = b.p(sh, sd * 13.0 * s, -8.0 * s, -8.0 * s);
                        let reach_w = b.p(reach_e, -sd * 6.0 * s, 6.0 * s, 28.0 * s);
                        let e1 = hang_e.lerp(reach_e, raise);
                        let wrist = hang_w.lerp(reach_w, raise);
                        c.tube(&[sh, e1], 1.4 * s, 1.1 * s, false, &skin);
                        c.tube(&[e1, wrist], 1.1 * s, 0.8 * s, false, &skin);
                        c.part(Mesh::Sphere, &b, e1, Vec3::splat(2.4 * s), &skin);
                        let hang_f = (wrist - e1).normalize_or_zero();
                        let reach_f = (b.f * 0.8 + Vec3::Y * 0.2 - b.r * sd * 0.2).normalize();
                        let hf = hang_f.lerp(reach_f, raise);
                        let hb = Basis::aim(hf, b.f * (1.0 - raise) * -1.0 + Vec3::Y * raise + b.r * sd * 0.3);
                        let flex = twitch(t, 3.5, seed + sd * 4.0).abs();
                        c.hand(wrist, &hb, 7.5 * s, 0.22 + 0.2 * (1.0 - raise) + 0.1 * (t * 0.3 + sd).sin(), flex, seed + sd, &skin);
                    }
                }
                3 => {
                    // The one behind the horizon: a long head risen out of the fog only as far
                    // as its eyes, its hands raised either side of its face with fingers far
                    // too long hooked over the edge of the world, as if peering over a wall.
                    // It tilts its head as it watches; now and then a finger taps.
                    let rise = 3.0 * s * (t * 0.05 + a0).sin();
                    let tw = twitch(t, 7.0, seed);
                    let base = at + Vec3::Y * (-14.0 * s + rise);
                    let look = (cam_pos - base).normalize_or_zero();
                    let hb = Basis::facing(b.f.lerp(look, 0.8), 0.15 * (t * 0.06 + a0).sin() + 0.45 * tw);
                    let head = hb.p(base, 0.0, -14.0 * s, 0.0);
                    // A heavy brow over sunken eyes, cheekbones, and a long crack of a nose.
                    c.part(Mesh::Blend(Part::PeerFace), &hb, head, Vec3::splat(s), &skin);
                    // Two eyes, and a third, smaller, not where it should be.
                    for sd in [-1.0f32, 1.0] {
                        c.eye(hb.p(head, sd * 6.5 * s, 8.5 * s, 12.0 * s), 2.6 * s, eye, 1.4, 0.18, t, seed + sd);
                    }
                    c.eye(hb.p(head, 3.0 * s, 17.5 * s, 10.0 * s), 1.3 * s, eye, 1.4, 0.18, t, seed + 4.0);
                    // Long hair falling over its face and down into the fog.
                    for k in 0..5 {
                        let kf = (k as f32 - 2.0) * 1.4;
                        let root = hb.p(head, kf * 3.4 * s, 22.0 * s - kf.abs() * 1.2 * s, 2.0 * s);
                        let p = wave(root, hb.f * 0.45 - hb.u * 0.55 + hb.r * kf * 0.1, hb.r, 5, 7.0 * s, -0.2, 0.12, t * 0.4 + kf, 1.0);
                        c.tube(&p, 0.9 * s, 0.5 * s, false, &skin);
                    }
                    // Hands up either side of the face, palms out, fingers hooked over the edge.
                    for sd in [-1.0f32, 1.0] {
                        let wrist = b.p(base, sd * (22.0 + 1.0 * (t * 0.1 + sd).sin()) * s, -6.0 * s, 14.0 * s);
                        let elbow = b.p(wrist, sd * 10.0 * s, -26.0 * s, -8.0 * s);
                        c.tube(&[b.p(elbow, sd * 3.0 * s, -20.0 * s, -6.0 * s), elbow, wrist], 2.6 * s, 1.8 * s, false, &skin);
                        let hb = Basis::aim(Vec3::Y - b.r * sd * 0.18, -b.f);
                        let tap = twitch(t, 2.8, seed + sd * 3.0).abs();
                        c.hand(wrist, &hb, 9.0 * s, 0.42, tap, seed + sd * 2.0 + (t / 2.8).floor(), &skin);
                    }
                }
                _ => {
                    // The watcher: a dark bell drifting through the abyss, its dome grown over
                    // with eyes and a mass of them hanging beneath, every one turned on you,
                    // trailing a skirt of torn flaps and long tendrils curled at their tips.
                    let pulse = 1.0 + 0.07 * (t * 0.5 + a0).sin();
                    let bell = at + Vec3::Y * (-6.0 * s + 2.0 * s * (t * 0.17).sin());
                    let up = Basis::facing(Vec3::new(1.0, 0.0, 0.0), 0.0);
                    let (bw, bh) = (15.0 * s * pulse, 11.0 * s / pulse.sqrt());
                    c.part(Mesh::Blend(Part::WatchBell), &up, bell, Vec3::new(bw * 2.0, bh * 2.0, bw * 2.0), &skin);
                    let mut k = 0;
                    // Eyes over the dome, in two rings and one at the crown.
                    for ring in 0..3 {
                        let m = [1, 5, 7][ring];
                        let el: f32 = [1.45, 0.95, 0.45][ring];
                        for j in 0..m {
                            let a = j as f32 / m as f32 * TAU + ring as f32 * 0.6 + a0;
                            let n = Vec3::new(a.cos() * el.cos(), el.sin(), a.sin() * el.cos());
                            let p = bell + Vec3::new(n.x * bw, n.y * bh, n.z * bw) * 0.93;
                            let er = [2.2, 1.7, 1.3][ring] * s * (0.8 + 0.4 * ((k as f32 * 2.3).sin() * 0.5 + 0.5));
                            c.eye(p, er, eye, 1.3, if ring < 2 { 0.2 } else { 0.0 }, t, seed + k as f32 * 1.3);
                            k += 1;
                        }
                    }
                    // The mass beneath, with more eyes.
                    let core = bell - Vec3::Y * 7.0 * s;
                    c.part(Mesh::Blend(Part::WatchMass), &up, core, Vec3::splat(s), &skin);
                    for j in 0..4 {
                        let a = j as f32 / 4.0 * TAU + a0 + 0.4;
                        let p = core + Vec3::new(a.cos() * 4.0 * s, -3.0 * s, a.sin() * 4.0 * s);
                        c.eye(p, 1.5 * s, eye, 1.3, 0.0, t, seed + 20.0 + j as f32);
                    }
                    // Torn flaps hanging from the rim, then long tendrils.
                    for j in 0..10 {
                        let a = j as f32 / 10.0 * TAU + 0.3;
                        let o = Vec3::new(a.cos(), 0.0, a.sin());
                        let root = bell + o * bw * 0.95 - Vec3::Y * 1.0 * s;
                        let side = Vec3::new(-a.sin(), 0.0, a.cos());
                        if j % 2 == 0 {
                            let p = wave(root, o * 0.4 - Vec3::Y, side, 2, 4.5 * s, 0.0, 0.3, t * 0.9 + j as f32, 0.9);
                            c.tube(&p, 2.0 * s, 1.2 * s, true, &skin);
                        } else {
                            let p = wave(root, -Vec3::Y + o * 0.1, side, 7, 7.0 * s, 0.04, 0.32, t * 0.6 + j as f32 * 1.1, 0.93);
                            c.tube(&p, 0.65 * s, 0.18 * s, true, &skin);
                        }
                    }
                    for j in 0..3 {
                        let a = j as f32 / 3.0 * TAU + a0;
                        let root = core + Vec3::new(a.cos() * 3.0 * s, -4.0 * s, a.sin() * 3.0 * s);
                        let side = Vec3::new(-a.sin(), 0.0, a.cos());
                        let p = wave(root, -Vec3::Y, side, 8, 8.0 * s, 0.0, 0.25, t * 0.5 + j as f32 * 2.0, 0.95);
                        c.tube(&p, 1.0 * s, 0.25 * s, true, &skin);
                    }
                }
            }
        }
        g.set_fog_cap(gl, 1.0);
    }

    fn draw_objects(&self, gl: &glow::Context, sim: &Sim, spec: &Spec, t: f32, dream_t: f32, far: f32) {
        let g = &self.gfx;
        let ground = sim.level() == 0;
        // Shard: seen through the dark from afar.
        if !ground {
        } else if !sim.shard_taken && !sim.dream.nightmare && sim.shard_sealed() {
            // The sealed shard: dim, caged in turning rings.
            let p = sim.shard_pos + Vec3::Y * (1.2 + 0.15 * (t * 2.0).sin());
            g.set_fog_cap(gl, 0.35);
            // A crystal (blend.rs) locked in a wrought cage, a ring still turning round it.
            g.draw(gl, Mesh::Blend(Part::PickShard), &xform_rot(p, Vec3::new(0.55, 0.9, 0.55), t * 0.5, 0.0, 0.2), &Look::glow([0.55, 0.45, 0.8], 0.6));
            g.draw(gl, Mesh::Blend(Part::PickCage), &xform_rot(p - Vec3::Y * 0.1, Vec3::splat(1.5), -t * 0.25, 0.0, 0.0), &Look::glow([0.4, 0.3, 0.55], 0.4));
            g.draw(gl, Mesh::Torus, &xform_rot(p, Vec3::new(2.2, 2.2, 0.2), t * 0.6, 0.8, 0.0), &Look::glow([0.62, 0.42, 0.95], 0.5));
            g.set_fog_cap(gl, 1.0);
        } else if !sim.shard_taken && !sim.dream.nightmare {
            let p = sim.shard_pos + Vec3::Y * (0.15 * (t * 2.0).sin());
            if sim.shard_visible_far() {
                g.set_fog_cap(gl, 0.25);
            }
            // The shard: a faceted crystal (blend.rs), a fainter twin turning inside it.
            g.draw(gl, Mesh::Blend(Part::PickShard), &xform_rot(p, Vec3::new(0.6, 1.0, 0.6), t * 1.5, 0.0, 0.15 * (t * 0.9).sin()), &Look::glow([0.5, 1.0, 1.0], 1.6));
            g.draw(gl, Mesh::Blend(Part::PickShard), &xform_rot(p, Vec3::new(0.45, 0.8, 0.45), -t * 1.1 + 0.8, 0.0, 0.6), &Look::glow([0.8, 1.0, 1.0], 1.6));
            g.draw(gl, Mesh::Knot, &xform_rot(p, Vec3::splat(2.2), t * 0.7, 0.5 * (t * 0.5).sin(), 0.0), &Look::glow([0.5, 0.9, 1.0], 1.2));
            crate::models::Kit { g, gl }.orbit(p, 1.7, 5, t * 1.2, 0.6, Mesh::Gem, 0.18, &Look::glow([0.9, 1.0, 1.0], 1.8));
            g.set_blend(gl, true);
            g.draw(gl, Mesh::Cylinder, &xform(p + Vec3::Y * 8.0, Vec3::new(0.18, 18.0, 0.18)), &Look::glow([0.5, 1.0, 1.0], 1.4).alpha(0.35));
            g.set_blend(gl, false);
            g.set_fog_cap(gl, 1.0);
        }
        // Sigils.
        for (i, s) in sim.dream.sigils.iter().enumerate() {
            if sim.sigils_taken[i] {
                continue;
            }
            let c = Dream::center(*s);
            let p = Vec3::new(c.0, 1.2 + 0.2 * (t * 2.0 + i as f32).sin(), c.1);
            g.set_fog_cap(gl, 0.4);
            g.draw(gl, Mesh::Cube, &xform_rot(p, Vec3::new(0.7, 1.1, 0.7), t * 1.2, 0.78, 0.0), &Look::glow([0.95, 0.12, 0.16], 0.95));
            g.set_fog_cap(gl, 1.0);
        }
        self.draw_open_world(gl, sim, spec, t, far);
        // Portals: one for every exit.
        let open = sim.portal_open();
        let n_exits = sim.dream.exits.len().max(1);
        for ei in 0..if ground { n_exits } else { 0 } {
        let pp = if sim.dream.exits.is_empty() { sim.portal_pos() } else { sim.exit_pos(ei) };
        let col = if open { if sim.dream.nightmare { [1.0, 0.9, 0.6] } else { exit_color(sim, ei) } } else { [0.35, 0.1, 0.12] };
        g.set_fog_cap(gl, if open { 0.5 } else { 0.9 });
        g.draw(gl, Mesh::Cylinder, &xform(pp + Vec3::Y * 0.06, Vec3::new(3.0, 0.12, 3.0)), &Look::glow(col, if open { 0.8 } else { 0.2 }));
        // The doorway itself (blend.rs), its shape telling the kind of dream beyond; it turns
        // to face you.
        {
            use crate::route::Door;
            let door = sim.dream.exits.get(ei).map(|e| e.door).unwrap_or_default();
            let m = match door {
                Door::Plain => Part::ExitPlain,
                Door::Calm => Part::ExitCalm,
                Door::Hunt => Part::ExitHunt,
                Door::Hoard => Part::ExitHoard,
                Door::Rest => Part::ExitRest,
                Door::Moth => Part::ExitMoth,
                Door::Red => Part::ExitRed,
                Door::Rift => Part::ExitRift,
            };
            let to = sim.p.pos - pp;
            let face = to.x.atan2(to.z);
            g.draw(gl, Mesh::Blend(m), &xform_rot(pp + Vec3::Y * 0.12, Vec3::splat(0.85), face, 0.0, 0.0), &Look::glow(scale3(col, 0.6), if open { 0.45 } else { 0.08 }));
        }
        for k in 0..8 {
            let a = k as f32 / 8.0 * std::f32::consts::TAU + t * 0.6;
            let r = 1.3;
            g.draw(gl, Mesh::Sphere, &xform(pp + Vec3::new(a.cos() * r, 1.0 + (t * 2.0 + k as f32).sin() * 0.4, a.sin() * r), Vec3::splat(0.22)), &Look::glow(col, if open { 1.1 } else { 0.2 }));
        }
        // Ornaments float overhead, and step aside when you are standing in the portal.
        let close = (Vec3::new(pp.x, 0.0, pp.z) - Vec3::new(sim.p.pos.x, 0.0, sim.p.pos.z)).length() < 3.0;
        if !close {
            g.draw(gl, Mesh::Mobius, &xform_rot(pp + Vec3::Y * 3.4, Vec3::splat(2.4), t * 0.5 + ei as f32, 0.3 * (t * 0.7).sin(), 0.0), &Look::glow(col, if open { 0.7 } else { 0.15 }));
        }
        if open {
            if !close {
                g.draw(gl, Mesh::Knot, &xform_rot(pp + Vec3::Y * 3.4, Vec3::splat(1.1), -t * 1.2, std::f32::consts::FRAC_PI_2, 0.0), &Look::glow(col, 1.0));
            }
            g.set_blend(gl, true);
            g.draw(gl, Mesh::Cylinder, &xform(pp + Vec3::Y * 7.0, Vec3::new(1.3, 14.0, 1.3)), &Look::glow(col, 1.2).alpha(0.28));
            g.set_blend(gl, false);
        }
        g.set_fog_cap(gl, 1.0);
        }
        // Calm motes.
        for m in &sim.motes {
            let y = 0.9 + (t * 2.0 + m.pos.x).sin() * 0.2;
            g.draw(gl, Mesh::Sphere, &xform(Vec3::new(m.pos.x, y, m.pos.z), Vec3::splat(0.45)), &Look::glow([0.6, 0.85, 1.0], 1.4));
        }
        let _ = (spec, dream_t);
    }

    /// The beacon, pieces, caches, wish tokens, springs, walkways, lanterns and meteors.
    fn draw_open_world(&self, gl: &glow::Context, sim: &Sim, spec: &Spec, t: f32, far: f32) {
        let g = &self.gfx;
        let pp = sim.p.pos;
        let near = |c: Pos, r: f32| {
            let (x, z) = Dream::center(c);
            (Vec3::new(x, 0.0, z) - pp).length() < r
        };
        let at = |c: Pos, y: f32| {
            let (x, z) = Dream::center(c);
            Vec3::new(x, y, z)
        };
        // The beacon: seen from anywhere in the dream.
        if let Some(h) = sim.dream.hub {
            let c = at(h, -(sim.level() as f32) * crate::planes::LEVEL_H);
            let col = if sim.shard_taken { [0.6, 0.6, 0.7] } else if sim.shard_sealed() { [0.85, 0.6, 1.0] } else { [0.5, 1.0, 1.0] };
            g.set_fog_cap(gl, 0.2);
            for k in 0..4 {
                let a = k as f32 * std::f32::consts::FRAC_PI_2 + 0.785;
                let o = Vec3::new(a.cos() * 4.2, 0.0, a.sin() * 4.2);
                // A lamp tower (blend.rs): stacked stone, a gallery, a lantern cage.
                g.draw(gl, Mesh::Blend(Part::PickBeacon), &xform_rot(c + o, Vec3::ONE, a, 0.0, 0.0), &Look::glow(scale3(mix(spec.wall, col, 0.35), 0.8), 0.15 + spec.mood.glow * 0.25));
                g.draw(gl, Mesh::Sphere, &xform(c + o + Vec3::Y * (6.4 + 0.2 * (t * 2.0 + k as f32).sin()), Vec3::splat(0.5)), &Look::glow(col, 1.6));
            }
            g.set_blend(gl, true);
            // Standing in the beam would wash the whole view white: it thins as you come close.
            let near_k = ((Vec2::new(c.x - pp.x, c.z - pp.z).length() - 2.0) / 10.0).clamp(0.15, 1.0);
            g.draw(gl, Mesh::Cylinder, &xform(c + Vec3::Y * 20.0, Vec3::new(0.9, 40.0, 0.9)), &Look::glow(col, 1.5).alpha(0.32 * near_k));
            g.draw(gl, Mesh::Torus, &xform_rot(c + Vec3::Y * 0.1, Vec3::new(7.0, 7.0, 0.3), t * 0.2, std::f32::consts::FRAC_PI_2, 0.0), &Look::glow(col, 1.2).alpha(0.6));
            g.set_blend(gl, false);
            for k in 0..4 {
                let kf = k as f32;
                let y = 9.0 + kf * 5.0 + ((t * 1.5 + kf * 1.3) % 5.0);
                let r = 3.0 - kf * 0.5;
                g.draw(gl, Mesh::Torus, &xform_rot(c + Vec3::Y * y, Vec3::new(r, r, 0.25), t * 0.6 + kf, std::f32::consts::FRAC_PI_2 + 0.2 * (t + kf).sin(), 0.0), &Look::glow(col, 1.4));
            }
            g.draw(gl, Mesh::Spiky, &xform_rot(c + Vec3::Y * (8.0 + 0.4 * (t * 1.5).sin()), Vec3::splat(2.0), t * 0.5, 0.3, 0.0), &Look::glow(col, 1.6));
            g.set_fog_cap(gl, 1.0);
        }
        // Shard pieces: small, bright, each with a thread of light.
        for (i, c) in sim.dream.pieces.iter().enumerate() {
            if sim.pieces_taken[i] || sim.level() != 0 {
                continue;
            }
            let p = at(*c, 1.0 + 0.2 * (t * 2.5 + i as f32).sin());
            g.set_fog_cap(gl, 0.35);
            g.draw(gl, Mesh::Blend(Part::PickSplinter), &xform_rot(p, Vec3::new(0.45, 0.8, 0.45), t * 2.0 + i as f32, 0.0, 0.2), &Look::glow([0.6, 1.0, 1.0], 1.7));
            crate::models::Kit { g, gl }.gimbal(p, 0.65, t * 1.4 + i as f32, &Look::glow([0.7, 1.0, 1.0], 1.3), 0.12);
            g.set_blend(gl, true);
            g.draw(gl, Mesh::Cylinder, &xform(p + Vec3::Y * 10.0, Vec3::new(0.12, 20.0, 0.12)), &Look::glow([0.6, 1.0, 1.0], 1.4).alpha(0.3));
            g.set_blend(gl, false);
            g.set_fog_cap(gl, 1.0);
        }
        // Memory caches: a little chest that hums.
        for (i, c) in sim.dream.caches.iter().enumerate() {
            if !near(*c, far) {
                continue;
            }
            let (show, dy, ghost) = self.place(sim, sim.dream.cache_plane.get(i).copied().unwrap_or(0) as usize);
            if !show || (ghost && sim.caches_open[i]) {
                continue;
            }
            let p = at(*c, dy);
            if ghost {
                self.ghost_marker(gl, p, [1.0, 0.8, 0.35], t + i as f32, Mesh::Frame);
                continue;
            }
            if sim.caches_open[i] {
                // Opened: the chest (blend.rs) with its lid thrown back.
                g.draw(gl, Mesh::Blend(Part::PickChest), &xform(p, Vec3::splat(0.9)), &Look::flat([0.35, 0.3, 0.25]));
                g.draw(gl, Mesh::Blend(Part::PickChestLid), &xform_rot(p + Vec3::new(0.0, 0.54, -0.34), Vec3::splat(0.9), 0.0, -1.9, 0.0), &Look::flat([0.3, 0.25, 0.2]));
                continue;
            }
            let bob = 0.06 * (t * 3.0 + i as f32).sin();
            // A little travelling chest (blend.rs), its lid lifting on its hum, light at the lock.
            let hum = 0.12 + 0.1 * (t * 3.0 + i as f32).sin();
            g.draw(gl, Mesh::Blend(Part::PickChest), &xform(p + Vec3::Y * bob, Vec3::ONE), &Look::glow([0.95, 0.7, 0.25], 0.5));
            g.draw(gl, Mesh::Blend(Part::PickChestLid), &xform_rot(p + Vec3::new(0.0, 0.6 + bob, -0.38), Vec3::ONE, 0.0, -hum, 0.0), &Look::glow([1.0, 0.85, 0.4], 1.2));
            g.draw(gl, Mesh::Sphere, &xform(p + Vec3::Y * (0.48 + bob) + Vec3::Z * 0.41, Vec3::splat(0.1)), &Look::glow([1.0, 1.0, 0.8], 1.6));
            g.draw(gl, Mesh::Frame, &xform_rot(p + Vec3::Y * (0.9 + bob * 2.0), Vec3::splat(1.6), t * 0.4, 0.62, 0.78), &Look::glow([1.0, 0.8, 0.35], 0.9));
            g.draw(gl, Mesh::Spiky, &xform_rot(p + Vec3::Y * (2.0 + bob * 3.0), Vec3::splat(0.45), t, 0.0, 0.0), &Look::glow([1.0, 0.9, 0.5], 1.6));
            g.set_blend(gl, true);
            g.draw(gl, Mesh::Torus, &xform_rot(p + Vec3::Y * 0.05, Vec3::new(2.0 + 0.2 * (t * 2.0).sin(), 2.0, 0.2), 0.0, std::f32::consts::FRAC_PI_2, 0.0), &Look::glow([1.0, 0.8, 0.3], 1.2).alpha(0.6));
            g.set_blend(gl, false);
        }
        // The wish: the dream's own little things, in its accent colour.
        for (i, c) in sim.dream.tokens.iter().enumerate() {
            if sim.tokens_taken[i] || !near(*c, far) {
                continue;
            }
            let (show, dy, ghost) = self.place(sim, sim.dream.token_plane.get(i).copied().unwrap_or(0) as usize);
            if !show {
                continue;
            }
            let p = at(*c, dy + 1.0 + 0.25 * (t * 2.0 + i as f32 * 1.3).sin());
            if ghost {
                self.ghost_marker(gl, p, spec.accent, t + i as f32, Mesh::Knot);
                continue;
            }
            g.draw(gl, Mesh::Knot, &xform_rot(p, Vec3::splat(1.1), t * 1.6 + i as f32, 0.3 + 0.3 * (t + i as f32).sin(), 0.0), &Look::glow(spec.accent, 1.4));
            g.draw(gl, Mesh::Sphere, &xform(p, Vec3::splat(0.3)), &Look::glow(mix(spec.accent, [1.0, 1.0, 1.0], 0.5), 1.6));
        }
        // The dream's note: a folded page, glowing, floating over a ring of light.
        if let (Some(c), false) = (sim.note_at, sim.note_taken) {
            if near(c, far) && self.place(sim, 0).0 && sim.plane == 0 {
                let cream = [1.0, 0.93, 0.7];
                let bob = 0.12 * (t * 2.2).sin();
                let p = at(c, 1.15 + bob);
                // A folded letter (blend.rs), its flap lifted, a wax seal on it.
                g.draw(gl, Mesh::Blend(Part::PickLetter), &xform_rot(p, Vec3::ONE, t * 0.6, 0.2, 0.1), &Look::glow([0.95, 0.86, 0.62], 0.45));
                g.draw(gl, Mesh::Blend(Part::PickLetterSeal), &xform_rot(p, Vec3::ONE, t * 0.6, 0.2, 0.1), &Look::glow([0.75, 0.2, 0.18], 0.6));
                g.draw(gl, Mesh::Sphere, &xform(p + Vec3::Y * (0.55 + 0.1 * (t * 3.0).sin()), Vec3::splat(0.14)), &Look::glow([1.0, 1.0, 0.85], 1.8));
                g.set_fog_cap(gl, 0.3);
                g.set_blend(gl, true);
                g.draw(gl, Mesh::Cylinder, &xform(at(c, 9.0), Vec3::new(0.3, 18.0, 0.3)), &Look::glow(cream, 1.0).alpha(0.35));
                g.draw(gl, Mesh::Torus, &xform_rot(at(c, 0.06), Vec3::new(1.7 + 0.15 * (t * 2.0).sin(), 1.7, 0.14), 0.0, std::f32::consts::FRAC_PI_2, 0.0), &Look::glow(cream, 1.1).alpha(0.7));
                g.set_blend(gl, false);
                g.set_fog_cap(gl, 1.0);
            }
        }
        // A hidden effect: the thing itself (an umbrella, a lantern, a penny-farthing...), small
        // and glowing in a corner, turning slowly with a few sparks round it. No beam: it is meant
        // to be found.
        if let (Some((e, c)), false) = (sim.effect_at, sim.effect_taken) {
            if near(c, far) && self.place(sim, 0).0 && sim.plane == 0 {
                self.draw_effect_item(gl, e, at(c, 0.0), t);
            }
        }
        // Debug: DREAMSCAPE_DOOR_ROW=1 stands every kind of exit doorway in a row ahead.
        if std::env::var("DREAMSCAPE_DOOR_ROW").is_ok() {
            let parts = [Part::ExitPlain, Part::ExitCalm, Part::ExitHunt, Part::ExitHoard, Part::ExitRest, Part::ExitMoth, Part::ExitRed, Part::ExitRift];
            for (i, m) in parts.iter().enumerate() {
                let at = sim.p.pos + Vec3::new(-10.5 + i as f32 * 3.0, 0.0, -9.0);
                g.draw(gl, Mesh::Blend(*m), &xform(at, Vec3::splat(0.85)), &Look::glow(scale3(plain_exit_color(i), 0.6), 0.45));
            }
        }
        // Debug: DREAMSCAPE_FX_ROW=1 lays every effect out in a row ahead, for a close-up.
        if std::env::var("DREAMSCAPE_FX_ROW").is_ok() {
            for (i, e) in crate::effects::ALL.iter().enumerate() {
                self.draw_effect_item(gl, *e, sim.p.pos + Vec3::new(-3.75 + i as f32 * 1.5, 0.0, -4.0), t);
            }
        }
        // A sealed card packet: a foil wrapper turning slowly, the dream's colour, with a thin beam.
        if let (Some(c), false) = (sim.packet_at, sim.packet_taken) {
            if near(c, far) && self.place(sim, 0).0 && sim.plane == 0 {
                let foil = mix(spec.accent, [1.0, 1.0, 1.0], 0.35);
                let bob = 0.1 * (t * 1.8).sin();
                let p = at(c, 1.05 + bob);
                let yaw = t * 0.9;
                // A pillowed foil wrapper (blend.rs); the crimped ends a shade darker.
                g.draw(gl, Mesh::Blend(Part::PickPacket), &xform_rot(p, Vec3::ONE, yaw, 0.0, 0.08), &Look::glow(foil, 0.9));
                g.draw(gl, Mesh::Blend(Part::PickPacketCrimp), &xform_rot(p, Vec3::ONE, yaw, 0.0, 0.08), &Look::glow(mix(spec.accent, [0.2, 0.2, 0.3], 0.3), 1.0));
                g.draw(gl, Mesh::Sphere, &xform(p + Vec3::Y * (0.75 + 0.08 * (t * 3.0).sin()), Vec3::splat(0.11)), &Look::glow(foil, 1.8));
                g.set_fog_cap(gl, 0.3);
                g.set_blend(gl, true);
                g.draw(gl, Mesh::Cylinder, &xform(at(c, 9.0), Vec3::new(0.22, 18.0, 0.22)), &Look::glow(foil, 1.0).alpha(0.3));
                g.draw(gl, Mesh::Torus, &xform_rot(at(c, 0.06), Vec3::new(1.3 + 0.12 * (t * 2.0).sin(), 1.3, 0.12), 0.0, std::f32::consts::FRAC_PI_2, 0.0), &Look::glow(foil, 1.1).alpha(0.6));
                g.set_blend(gl, false);
                g.set_fog_cap(gl, 1.0);
            }
        }
        // Errands: the next mark of each, and a sign over anyone with something to say.
        for (q, pl, c) in sim.quests.targets(&sim.givers) {
            let (show, dy, ghost) = self.place(sim, pl as usize);
            let is_giver = sim.quests.stage[q] == crate::quests::Stage::Return;
            if !show || is_giver {
                continue;
            }
            let p = at(c, dy);
            let tq = t + q as f32;
            if ghost {
                self.ghost_marker(gl, p, QUEST_COL, tq, Mesh::Octahedron);
                continue;
            }
            g.set_fog_cap(gl, 0.3);
            crate::models::Kit { g, gl }.gimbal(p + Vec3::Y * 1.4, 0.8, tq * 1.2, &Look::glow(QUEST_COL, 0.9), 0.1);
            g.draw(gl, Mesh::Octahedron, &xform_rot(p + Vec3::Y * (1.4 + 0.2 * (tq * 2.0).sin()), Vec3::new(0.35, 0.55, 0.35), tq * 2.0, 0.0, 0.0), &Look::glow([0.8, 0.55, 1.0], 1.2));
            g.set_blend(gl, true);
            g.draw(gl, Mesh::Cylinder, &xform(p + Vec3::Y * 12.0, Vec3::new(0.3, 24.0, 0.3)), &Look::glow(QUEST_COL, 1.0).alpha(0.45));
            g.draw(gl, Mesh::Torus, &xform_rot(p + Vec3::Y * 0.05, Vec3::new(1.8 + 0.15 * (tq * 3.0).sin(), 1.8, 0.15), 0.0, std::f32::consts::FRAC_PI_2, 0.0), &Look::glow(QUEST_COL, 0.9).alpha(0.75));
            g.set_blend(gl, false);
            g.set_fog_cap(gl, 1.0);
        }
        for (gi, gv) in sim.givers.iter().enumerate() {
            let Some(q) = sim.quests.of_giver(gi) else { continue };
            let st = sim.quests.stage[q];
            if !matches!(st, crate::quests::Stage::Offered | crate::quests::Stage::Return) || !near(gv.cell, far) {
                continue;
            }
            let (show, dy, ghost) = self.place(sim, gv.plane as usize);
            if !show || ghost {
                continue;
            }
            let p = at(gv.cell, dy + 3.4 + 0.15 * (t * 2.5 + gi as f32).sin());
            let col = if st == crate::quests::Stage::Return { [1.0, 0.9, 0.5] } else { QUEST_COL };
            g.draw(gl, Mesh::Octahedron, &xform_rot(p, Vec3::new(0.3, 0.5, 0.3), t * 1.5, 0.0, 0.0), &Look::glow(col, 1.8));
        }
        // Springs.
        for (i, c) in sim.dream.springs.iter().enumerate() {
            if !near(*c, far) {
                continue;
            }
            let p = at(*c, 0.0);
            let squash = 1.0 + 0.15 * (t * 5.0 + i as f32).sin();
            g.draw(gl, Mesh::Cylinder, &xform(p + Vec3::Y * 0.15, Vec3::new(1.5, 0.3 * squash, 1.5)), &Look::glow(spec.accent, 1.0));
            g.draw(gl, Mesh::Torus, &xform_rot(p + Vec3::Y * 0.35 * squash, Vec3::new(1.6, 1.6, 0.35), 0.0, std::f32::consts::FRAC_PI_2, 0.0), &Look::glow([1.0, 1.0, 1.0], 1.2));
            g.draw(gl, Mesh::Helix, &xform_rot(p + Vec3::Y * (0.35 + 0.5 * squash), Vec3::new(2.2, 1.0 * squash, 2.2), t * 2.0, 0.0, 0.0), &Look::glow(mix(spec.accent, [1.0, 1.0, 1.0], 0.5), 1.1));
        }
        // Walkways: chevrons sliding along.
        if spec.feature == Feature::Conveyor {
            let grid = &sim.dream.grid;
            let pc = cell_of(pp.x, pp.z);
            let rad = (far / CELL) as i32;
            for cz in (pc.1 - rad).max(0)..=(pc.1 + rad).min(grid.h as i32 - 1) {
                for cx in (pc.0 - rad).max(0)..=(pc.0 + rad).min(grid.w as i32 - 1) {
                    let b = sim.belt_at(cx, cz);
                    if b == 0 {
                        continue;
                    }
                    let (dx, dz) = DIRS[b as usize - 1];
                    let d = Vec3::new(dx as f32, 0.0, dz as f32);
                    let (wx, wz) = Dream::center((cx as usize, cz as usize));
                    let yaw = (dx as f32).atan2(-(dz as f32));
                    for k in 0..2 {
                        let f = ((t * 1.2 + k as f32 * 0.5) % 1.0) - 0.5;
                        let p = Vec3::new(wx, 0.08, wz) + d * f * CELL;
                        g.draw(gl, Mesh::Cone, &xform_rot(p, Vec3::new(0.7, 0.5, 0.25), -yaw, std::f32::consts::FRAC_PI_2, 0.0), &Look::glow(spec.accent, 0.7));
                    }
                }
            }
        }
        // Lanterns.
        for (i, c) in sim.dream.lanterns.iter().enumerate() {
            if !near(*c, far + 10.0) {
                continue;
            }
            let p = at(*c, 0.0);
            let lit = sim.lit[i];
            g.draw(gl, Mesh::Cylinder, &xform(p + Vec3::Y * 1.2, Vec3::new(0.16, 2.4, 0.16)), &Look::flat([0.2, 0.18, 0.16]));
            g.set_fog_cap(gl, if lit { 0.3 } else { 1.0 });
            g.draw(gl, Mesh::Gem, &xform_rot(p + Vec3::Y * 2.55, Vec3::new(0.55, 0.7, 0.55), t * 0.3, 0.0, 0.0), &if lit { Look::glow([1.0, 0.85, 0.45], 1.8) } else { Look::flat([0.3, 0.28, 0.25]) });
            g.draw(gl, Mesh::Frame, &xform_rot(p + Vec3::Y * 2.55, Vec3::new(0.75, 0.9, 0.75), -t * 0.2, 0.0, 0.0), &Look::flat([0.22, 0.18, 0.15]));
            g.set_fog_cap(gl, 1.0);
        }
        // DOWSE: what you are after shines through everything.
        if sim.dowse_t > 0.0 && sim.level() == 0 {
            let k = (sim.dowse_t / 1.0).min(1.0);
            let mut marks: Vec<(Pos, [f32; 3])> = vec![];
            for (i, c) in sim.dream.pieces.iter().enumerate() {
                if !sim.pieces_taken[i] {
                    marks.push((*c, [0.6, 1.0, 1.0]));
                }
            }
            if !sim.shard_taken && !sim.dream.nightmare && sim.dream.pieces.is_empty() {
                marks.push((sim.dream.shard, [0.6, 1.0, 1.0]));
            }
            for (i, c) in sim.dream.caches.iter().enumerate() {
                if !sim.caches_open[i] {
                    marks.push((*c, [1.0, 0.8, 0.35]));
                }
            }
            for (i, e) in sim.dream.exits.iter().enumerate() {
                marks.push((e.pos, exit_color(sim, i)));
            }
            if let (Some(c), false) = (sim.packet_at, sim.packet_taken) {
                marks.push((c, mix(spec.accent, [1.0, 1.0, 1.0], 0.35)));
            }
            g.set_fog_cap(gl, 0.0);
            g.set_blend(gl, true);
            for (i, (c, col)) in marks.iter().enumerate() {
                let p = at(*c, 0.0);
                let pulse = 0.75 + 0.25 * (t * 4.0 + i as f32).sin();
                g.draw(gl, Mesh::Cylinder, &xform(p + Vec3::Y * 30.0, Vec3::new(0.7, 60.0, 0.7)), &Look::glow(*col, 2.0).alpha(0.55 * k * pulse));
                g.draw(gl, Mesh::Cylinder, &xform(p + Vec3::Y * 30.0, Vec3::new(2.2, 60.0, 2.2)), &Look::glow(*col, 1.2).alpha(0.14 * k));
                g.draw(gl, Mesh::Torus, &xform_rot(p + Vec3::Y * (1.0 + ((t * 3.0 + i as f32) % 6.0)), Vec3::new(1.6, 1.6, 0.18), 0.0, std::f32::consts::FRAC_PI_2, 0.0), &Look::glow(*col, 1.6).alpha(0.7 * k));
            }
            g.set_blend(gl, false);
            g.set_fog_cap(gl, 1.0);
        }
        // Meteors: a shadow first, then fire from the sky.
        if !sim.meteors.is_empty() {
            g.set_blend(gl, true);
            for m in &sim.meteors {
                let k = 1.0 - m.t / 1.6;
                g.draw(gl, Mesh::Cylinder, &xform(Vec3::new(m.pos.x, 0.05, m.pos.z), Vec3::new(3.0 * (0.4 + 0.6 * k), 0.04, 3.0 * (0.4 + 0.6 * k))), &Look::glow([0.9, 0.2, 0.1], 0.6 + k).alpha(0.35 + 0.4 * k));
            }
            g.set_blend(gl, false);
            for m in &sim.meteors {
                let y = m.t / 1.6 * 16.0;
                g.draw(gl, Mesh::Sphere, &xform(Vec3::new(m.pos.x, y + 0.5, m.pos.z), Vec3::splat(0.9)), &Look::glow([1.0, 0.6, 0.2], 2.0));
            }
        }
    }

    fn draw_foes(&self, gl: &glow::Context, sim: &Sim, spec: &Spec, t: f32) {
        let g = &self.gfx;
        for f in &sim.foes {
            if f.dead && f.unravel <= 0.0 {
                continue;
            }
            let unravel = if f.dead { (f.unravel / 0.7).clamp(0.0, 1.0) } else { 1.0 };
            let stag = f.stagger > 0.0;
            let flash = if stag && ((t * 18.0) as i32 % 2 == 0) { 0.7 } else { 0.0 };
            let base = match f.kind {
                FoeKind::Pacer => [0.75, 0.15, 0.22],
                FoeKind::Stalker => [0.85, 0.85, 0.95],
                FoeKind::Mimic => [0.25, 0.2, 0.35],
                FoeKind::Sentry => [0.5, 0.55, 0.7],
                FoeKind::Drifter => [0.7, 0.4, 0.95],
                FoeKind::Jester => [1.0, 0.7, 0.2],
                FoeKind::Tooth => [0.92, 0.9, 0.8],
                FoeKind::Weeper => [0.35, 0.55, 0.85],
                FoeKind::Lullaby => [0.85, 0.6, 0.75],
                FoeKind::Moths => [0.9, 0.9, 1.0],
                FoeKind::Mask => [0.9, 0.85, 0.7],
                FoeKind::Leech => [0.45, 0.12, 0.2],
            };
            let tint = match f.elite {
                Elite::Fast => mix(base, [1.0, 0.9, 0.2], 0.5),
                Elite::Big => mix(base, [0.1, 0.0, 0.1], 0.4),
                Elite::None => base,
            };
            let col = mix(mix(tint, [1.0, 1.0, 1.0], flash), [0.65, 0.85, 1.0], f.calm.min(1.0) * 0.6);
            let sc = unravel * if f.elite == Elite::Big { 1.45 } else { 1.0 };
            // Being listened to: a ring on the floor fills with light as the fear is heard out.
            if !f.dead && f.calm > 0.0 {
                g.set_blend(gl, true);
                let n = 28;
                let rr = f.radius() + 0.9;
                let lit = (f.calm * n as f32) as usize;
                for k in 0..n {
                    let a = k as f32 / n as f32 * TAU - std::f32::consts::FRAC_PI_2;
                    let q = Vec3::new(f.pos.x + a.cos() * rr, 0.12, f.pos.z + a.sin() * rr);
                    let on = k < lit;
                    let c = if f.calm > 0.85 { [1.0, 0.9, 0.55] } else { [0.55, 0.9, 1.0] };
                    g.draw(gl, Mesh::Cube, &xform_rot(q, Vec3::splat(if on { 0.2 } else { 0.1 }), -a, 0.0, 0.0), &Look::glow(c, if on { 1.8 } else { 0.4 }).alpha(if on { 0.95 } else { 0.35 }));
                }
                g.draw(gl, Mesh::Sphere, &xform(f.pos + Vec3::Y * 1.1, Vec3::splat(f.radius() * 2.8 * (0.6 + 0.4 * f.calm))), &Look::glow([0.6, 0.85, 1.0], 0.7).alpha(0.1 + 0.16 * f.calm));
                g.set_blend(gl, false);
            }
            // Coming undone into fragments that rise.
            if f.dead && f.calm >= 1.0 && f.unravel > 0.0 {
                g.set_blend(gl, true);
                let k = 1.0 - (f.unravel / 0.9).clamp(0.0, 1.0);
                for j in 0..10 {
                    let a = j as f32 * 0.628 + t * 1.5;
                    let r = 0.3 + 0.7 * k;
                    g.draw(gl, Mesh::Octahedron, &xform_rot(f.pos + Vec3::new(a.cos() * r, 0.4 + k * 2.2 + (j % 3) as f32 * 0.3, a.sin() * r), Vec3::splat(0.14 * (1.0 - k)), t * 4.0 + j as f32, 0.0, 0.0), &Look::glow([1.0, 0.92, 0.65], 1.8).alpha(1.0 - k));
                }
                g.set_blend(gl, false);
            }
            let p = f.pos;
            let frozen = sim.freeze > 0.0;
            let look = |c: [f32; 3], e: f32| Look { color: [c[0], c[1], c[2], if frozen { 0.75 } else { 1.0 }], emissive: e, pattern: 0.0, breathe: false };
            let bob = (t * 4.0 + f.spawn.phase).sin() * 0.06;
            let kit = crate::models::Kit { g, gl };
            let half = std::f32::consts::FRAC_PI_2;
            let fwd = Vec3::new(f.face.sin(), 0.0, f.face.cos());
            let ph = f.spawn.phase;
            // The foes are sculpted in Blender (blend.rs): storybook-creepy toys and figures,
            // still animated and lit here the way their old primitive stacks were.
            let right = Vec3::new(fwd.z, 0.0, -fwd.x);
            let loc = |x: f32, y: f32, z: f32| p + right * x + Vec3::Y * y + fwd * z;
            let bl = |m: Part| Mesh::Blend(m);
            match f.kind {
                FoeKind::Pacer => {
                    // A spinning top with a grin, wobbling as it goes; rings spin round its belly.
                    let c0 = p + Vec3::Y * (1.0 * sc + bob);
                    let wob = 0.14 + if f.moving { 0.06 } else { 0.0 };
                    g.draw(gl, bl(Part::PacerTop), &xform_rot(p + Vec3::Y * bob, Vec3::splat(sc), f.face, wob * (t * 3.1 + ph).sin(), wob * (t * 3.1 + ph).cos()), &look(col, 0.3));
                    for k in 0..3 {
                        let kf = k as f32 - 1.0;
                        g.draw(gl, Mesh::Torus, &xform_rot(c0 + Vec3::Y * kf * 0.4 * sc, Vec3::new(2.3 - kf.abs() * 0.5, 2.3 - kf.abs() * 0.5, 0.45) * sc, t * (2.0 + kf), half, 0.0), &look(mix(col, [0.1, 0.0, 0.05], 0.4), 0.2));
                    }
                    g.draw(gl, Mesh::Sphere, &xform(p + Vec3::Y * (1.3 * sc + bob) + fwd * 0.86 * sc, Vec3::splat(0.25 * sc)), &Look::glow([1.0, 0.9, 0.3], 1.5));
                }
                FoeKind::Stalker => {
                    // A gangly figure in a floppy cap; it lights up, eyes and all, when it moves.
                    let c = if f.moving { [1.0, 0.3, 0.4] } else { col };
                    let sway = if f.moving { 0.08 * (t * 7.0).sin() } else { 0.03 * (t * 0.9 + ph).sin() };
                    g.draw(gl, bl(Part::StalkerBody), &xform_rot(p, Vec3::splat(sc), f.face, 0.0, sway), &look(c, if f.moving { 0.8 } else { 0.2 }));
                    let tilt = 0.25 * (t * 0.4 + ph).sin();
                    g.draw(gl, bl(Part::StalkerHead), &xform_rot(loc(0.0, 2.32 * sc, 0.12 * sc), Vec3::splat(sc), f.face, 0.0, tilt + sway), &look(mix(c, [1.0, 1.0, 1.0], 0.2), 0.3));
                    let ec = if f.moving { [1.0, 0.2, 0.2] } else { [1.0, 0.95, 0.7] };
                    for s in [-1.0f32, 1.0] {
                        g.draw(gl, Mesh::Sphere, &xform(loc(s * 0.1 * sc, 2.66 * sc, 0.31 * sc), Vec3::splat(0.07 * sc)), &Look::glow(ec, 1.6));
                    }
                }
                FoeKind::Mimic => {
                    // A lumpy gourd with a jagged grin; the shape it is trying to be bobs over its lid.
                    let m = [Mesh::Gem, Mesh::Cube, Mesh::Octahedron][((t * 0.8 + ph) as usize) % 3];
                    let squash = 1.0 + 0.07 * (t * 2.3 + ph).sin();
                    g.draw(gl, bl(Part::MimicBody), &xform_rot(p, Vec3::new(sc / squash.sqrt(), sc * squash, sc / squash.sqrt()), f.face, 0.0, 0.05 * (t * 1.7).sin()), &look(col, 0.1));
                    g.draw(gl, m, &xform_rot(p + Vec3::Y * (1.85 + 0.1 * (t * 2.0).sin()) * sc, Vec3::splat(0.6 * sc), t * 0.6, 0.3, 0.0), &look(scale3(col, 1.4), 0.2));
                    g.draw(gl, Mesh::Torus, &xform_rot(p + Vec3::Y * 0.8 * sc, Vec3::new(1.7, 1.7, 0.3) * sc, t, half + 0.3 * (t + ph).sin(), 0.0), &look(scale3(col, 1.4), 0.2));
                    for s in [-1.0f32, 1.0] {
                        g.draw(gl, Mesh::Sphere, &xform(loc(s * 0.17 * sc, 0.98 * sc, 0.45 * sc), Vec3::splat(0.12 * sc)), &Look::glow([1.0, 0.2, 0.2], 1.5));
                    }
                }
                FoeKind::Sentry => {
                    // A crooked little lighthouse on root feet, its great eye in the cup on top.
                    g.draw(gl, bl(Part::SentryTower), &xform_rot(p, Vec3::splat(sc), f.face, 0.0, 0.0), &look(col, 0.2));
                    let eye = if f.seen { [1.0, 0.2, 0.2] } else { [1.0, 0.95, 0.6] };
                    g.draw(gl, Mesh::Sphere, &xform(p + Vec3::Y * 2.8, Vec3::splat(0.75 * sc)), &Look::glow(eye, 1.2));
                    kit.gimbal(p + Vec3::Y * 2.8, 0.75 * sc, t * 1.5, &look(col, 0.3), 0.25);
                    // The beam.
                    let len = sim.sight() * 0.9;
                    let (s, c) = f.beam.sin_cos();
                    let mid = p + Vec3::new(c * len * 0.5, 2.8, s * len * 0.5);
                    g.set_blend(gl, true);
                    g.draw(gl, Mesh::Cube, &xform_rot(mid, Vec3::new(0.25, 0.25, len), std::f32::consts::FRAC_PI_2 - f.beam, 0.0, 0.0), &Look::glow(if f.seen { [1.0, 0.3, 0.3] } else { [1.0, 0.95, 0.5] }, 1.2).alpha(0.35));
                    g.set_blend(gl, false);
                }
                FoeKind::Drifter => {
                    // A jellyfish: a frilled bell that pulses, a ring of light and wavy oral arms.
                    let pulse = (t * 2.2 + ph).sin();
                    g.draw(gl, bl(Part::DrifterBell), &xform_rot(p + Vec3::Y * 0.4, Vec3::new(1.5 * (1.0 + 0.06 * pulse), 1.5 * (1.0 - 0.08 * pulse), 1.5 * (1.0 + 0.06 * pulse)) * sc, t * 0.2, 0.0, 0.0), &look(col, 0.9));
                    g.draw(gl, Mesh::Torus, &xform_rot(p + Vec3::Y * 0.15, Vec3::new(1.6, 1.6, 0.4) * sc, t, half, 0.0), &look(mix(col, [1.0, 1.0, 1.0], 0.4), 1.0));
                    for k in 0..5 {
                        let a = k as f32 * 1.2566 + t * 0.3;
                        let root = p + Vec3::new(a.cos() * 0.35, 0.1, a.sin() * 0.35) * sc;
                        g.draw(gl, bl(Part::DrifterFrill), &xform_rot(root, Vec3::splat(sc), a, 0.25 * (t * 1.3 + k as f32).sin(), 0.2 * (t * 1.1 + k as f32 * 2.0).cos()), &look(mix(col, [1.0, 1.0, 1.0], 0.3), 0.6));
                    }
                }
                FoeKind::Tooth => {
                    // A worried molar on root legs; while it winds up it shakes and goes red.
                    let wind = if f.st == 1 { 1.0 + 0.2 * (t * 50.0).sin() } else { 1.0 };
                    let sq = if f.st == 3 { 0.6 } else { 1.0 };
                    let c = if f.st == 1 { [1.0, 0.3, 0.3] } else { col };
                    let waddle = if f.moving { 0.12 * (t * 8.0).sin() } else { 0.0 };
                    g.draw(gl, bl(Part::ToothBody), &xform_rot(p, Vec3::new(wind, sq * wind, wind) * sc, f.face, 0.0, waddle), &look(c, if f.st == 1 { 0.9 } else { 0.2 }));
                    // A crown of little fangs turning round its feet.
                    for k in 0..5 {
                        let a = k as f32 / 5.0 * TAU + t * 0.6;
                        g.draw(gl, bl(Part::ToothFang), &xform_rot(p + Vec3::new(a.cos() * 0.85, 0.0, a.sin() * 0.85) * sc, Vec3::new(1.0, sq, 1.0) * sc, a.cos().atan2(a.sin()), 0.0, 0.0), &look(scale3(c, 0.9), 0.2));
                    }
                }
                FoeKind::Weeper => {
                    // A drooping cloaked figure with sleeves too long, tears falling from sad eyes.
                    g.draw(gl, bl(Part::WeeperBody), &xform_rot(p, Vec3::splat(sc), f.face, 0.0, 0.04 * (t * 0.7 + ph).sin()), &look(col, 0.3));
                    let head = sc * (1.0 + if f.st == 1 { 0.3 } else { 0.0 });
                    let hp = loc(0.0, 2.0 * sc, 0.22 * sc);
                    g.draw(gl, bl(Part::WeeperHead), &xform_rot(hp, Vec3::splat(head), f.face, 0.25 + 0.05 * (t * 0.6).sin(), 0.0), &look(mix(col, [1.0, 1.0, 1.0], 0.3), 0.5));
                    for s in [-1.0f32, 1.0] {
                        let fall = ((t * 0.8 + s * 0.3 + ph) % 1.0 + 1.0) % 1.0;
                        g.draw(gl, Mesh::Sphere, &xform(hp + right * s * 0.13 * head + fwd * 0.3 * head - Vec3::Y * (0.02 + fall * 1.1) * head, Vec3::new(0.07, 0.1, 0.07) * head), &Look::glow([0.6, 0.9, 1.0], 1.3));
                    }
                }
                FoeKind::Lullaby => {
                    // A music box that walks, singing; its key turns, a dancer spins on its lid.
                    let sway = (t * 1.2).sin() * 0.06;
                    g.draw(gl, bl(Part::LullabyBox), &xform_rot(p, Vec3::splat(sc), f.face, 0.0, sway), &look(col, 0.2));
                    g.draw(gl, bl(Part::LullabyKey), &xform_rot(loc(0.0, 1.5 * sc, -0.75 * sc), Vec3::splat(sc), f.face, 0.0, t * 1.5), &look(mix(col, [1.0, 0.9, 0.6], 0.5), 0.5));
                    g.draw(gl, Mesh::Torus, &xform_rot(p + Vec3::Y * 1.5, Vec3::new(3.0, 3.0, 0.5) * sc, t * 0.8, half + sway * 3.0, 0.0), &look(mix(col, [1.0, 1.0, 1.0], 0.4), 0.6));
                    g.draw(gl, bl(Part::Dancer), &xform_rot(loc(0.0, 2.82 * sc, 0.0), Vec3::splat(3.0 * sc), t * 1.5, 0.0, sway), &look(mix(col, [1.0, 0.9, 0.6], 0.5), 0.8));
                    if f.st == 2 {
                        g.set_blend(gl, true);
                        g.draw(gl, Mesh::Cylinder, &xform(Vec3::new(p.x, 0.06, p.z), Vec3::new(f.aim * 2.0, 0.08, f.aim * 2.0)), &Look::glow([1.0, 0.6, 0.9], 1.2).alpha(0.4));
                        g.set_blend(gl, false);
                    }
                }
                FoeKind::Moths => {
                    // A fuzzy moth with feathered antennae, eyespots on its flapping wings.
                    let flap = (t * 30.0 + ph + f.aim).sin() * 0.6;
                    let c = if f.st == 1 || f.st == 2 { [1.0, 0.4, 0.4] } else { col };
                    g.draw(gl, bl(Part::MothBody), &xform_rot(p, Vec3::splat(1.8), f.face, 0.0, 0.0), &look(c, 0.8));
                    for sgn in [-1.0f32, 1.0] {
                        g.draw(gl, bl(Part::MothWing), &xform_rot(p + right * sgn * 0.08 + Vec3::Y * 0.04, Vec3::new(sgn * 1.8, 1.8, 1.8), f.face, 0.0, sgn * flap), &look(mix(c, spec.accent, 0.35), 0.6));
                    }
                }
                FoeKind::Mask => {
                    // A theatre mask hung on a cloak, grinning crookedly, a halo of shards behind.
                    g.draw(gl, bl(Part::MaskCloak), &xform_rot(p, Vec3::splat(sc), f.face, 0.0, 0.03 * (t * 0.8 + ph).sin()), &look([0.3, 0.25, 0.3], 0.1));
                    let up = f.aim <= 0.0 && f.st != 2;
                    let mc = if up { col } else { mix(col, [0.4, 0.2, 0.2], 0.7) };
                    g.draw(gl, bl(Part::MaskFace), &xform_rot(loc(0.0, 1.35 * sc, 0.5 * sc), Vec3::splat(sc), f.face, 0.0, 0.08 * (t * 0.5).sin()), &look(mc, if f.st == 1 { 1.0 } else { 0.2 }));
                    for k in 0..6 {
                        let a = k as f32 / 6.0 * TAU + t * 0.4;
                        let o = right * a.cos() * 1.0 + Vec3::Y * (1.3 + a.sin() * 1.0) + fwd * 0.3;
                        g.draw(gl, Mesh::Octahedron, &xform_rot(p + o, Vec3::new(0.15, 0.45, 0.15), f.face, 0.0, -a + half), &look(scale3(mc, 0.9), 0.4));
                    }
                    for s in [-1.0f32, 1.0] {
                        g.draw(gl, Mesh::Sphere, &xform(loc(s * 0.22 * sc, 1.52 * sc, 0.6 * sc), Vec3::splat(0.08 * sc)), &Look::glow([1.0, 0.2, 0.2], 1.4));
                    }
                }
                FoeKind::Leech => {
                    // A ringed leech that inches along, its round toothy mouth to the fore.
                    let latched = f.st == 2;
                    let wr = (t * 6.0 + ph).sin() * 0.1;
                    let y = if latched { -0.25 } else { 0.0 };
                    g.draw(gl, bl(Part::LeechBody), &xform_rot(p + Vec3::Y * y, Vec3::new(1.0 + wr, 1.0 - wr * 0.5, 1.0 - wr) * sc, f.face, 0.05 * (t * 6.0 + ph).cos(), 0.0), &look(col, if latched { 0.9 } else { 0.3 }));
                    g.draw(gl, Mesh::Sphere, &xform(loc(0.0, (0.32 + y) * sc, 0.3 * sc), Vec3::splat(0.16 * sc)), &look(mix(col, [1.0, 0.3, 0.3], 0.5), 0.8));
                }
                FoeKind::Jester => {
                    // A grinning ball of a jester in a ruff, bouncing; bells on its three floppy points.
                    let hop = (t * 4.0 + ph).sin().abs() * 0.15;
                    let at = p + Vec3::Y * hop;
                    g.draw(gl, bl(Part::JesterBody), &xform_rot(at, Vec3::splat(sc), f.face, 0.0, 0.08 * (t * 3.0).sin()), &look(col, 0.4));
                    g.draw(gl, Mesh::Torus, &xform_rot(at + Vec3::Y * 0.9, Vec3::new(2.0, 2.0, 0.4) * sc, t * 2.0, half + 0.4 * (t * 3.0).sin(), 0.0), &look([0.3, 0.9, 0.8], 0.6));
                    for (k, s) in [(0.0f32, -1.0f32), (1.0, 0.0), (2.0, 1.0)] {
                        let root = at + right * s * 0.3 * sc + Vec3::Y * 1.55 * sc;
                        let flop = s * -0.6 + 0.2 * (t * 3.0 + k).sin();
                        let side = if s < 0.0 { -1.0 } else { 1.0 };
                        let m = xform_rot(root, Vec3::new(side, 1.0, 1.0) * sc, f.face, 0.0, flop);
                        g.draw(gl, bl(Part::JesterHat), &m, &look(if k == 1.0 { [0.9, 0.2, 0.7] } else { [0.3, 0.3, 0.9] }, 0.5));
                        g.draw(gl, Mesh::Sphere, &xform(m.transform_point3(Vec3::new(0.4, 0.9, 0.02)), Vec3::splat(0.16 * sc)), &Look::glow([1.0, 1.0, 0.4], 1.3));
                    }
                }
            }
            let _ = spec;
        }
        if spec.feature == Feature::Echoes {
            // Afterimages: where you were 0.6, 1.2 and 1.8 seconds ago.
            g.set_blend(gl, true);
            for (k, back) in [0.6f32, 1.2, 1.8].iter().enumerate() {
                let want = sim.t - back;
                if let Some((_, pp)) = sim.trail.iter().find(|(ts, _)| *ts >= want) {
                    g.draw(gl, Mesh::Cylinder, &xform(*pp + Vec3::Y * 0.7, Vec3::new(0.6, 1.2, 0.6)), &Look::glow(spec.accent, 0.8).alpha(0.38 - k as f32 * 0.1));
                    g.draw(gl, Mesh::Sphere, &xform(*pp + Vec3::Y * 1.45, Vec3::splat(0.55)), &Look::glow(spec.accent, 0.8).alpha(0.38 - k as f32 * 0.1));
                }
            }
            g.set_blend(gl, false);
        }
        for tr in &sim.tears {
            g.draw(gl, Mesh::Sphere, &xform(tr.pos, Vec3::splat(0.4 + 0.05 * (t * 10.0).sin())), &Look::glow([0.4, 0.7, 1.0], 1.2));
        }
        // The hunter.
        if let Some(b) = &sim.boss {
            if b.dead {
                return;
            }
            let resting = b.state == BossState::Rest;
            let wind = b.state == BossState::Windup;
            let sc = if resting { 0.7 + 0.05 * (b.t * 6.0).sin() } else { 1.0 + if wind { 0.06 * (t * 40.0).sin() } else { 0.0 } };
            let col = if resting { [0.75, 0.65, 0.9] } else if wind { [1.0, 0.25, 0.2] } else { [0.18, 0.08, 0.25] };
            let p = b.pos;
            g.draw(gl, Mesh::Sphere, &xform(p + Vec3::Y * 1.7 * sc, Vec3::new(3.0, 3.2, 3.0) * sc), &Look::glow(col, if wind { 1.0 } else { 0.25 }));
            let kit = crate::models::Kit { g, gl };
            kit.gimbal(p + Vec3::Y * 1.7 * sc, 2.2 * sc, t * if wind { 3.0 } else { 0.6 }, &Look::glow(scale3(col, 1.5), 0.5), 0.5);
            g.draw(gl, Mesh::Spiky, &xform_rot(p + Vec3::Y * 3.6 * sc, Vec3::splat(1.6 * sc), t * 0.5, 0.0, 0.0), &Look::glow(mix(col, [1.0, 0.3, 0.3], 0.5), 0.6));
            kit.orbit(p + Vec3::Y * 1.7 * sc, 2.6 * sc, 6, t * 0.8, 0.2, Mesh::Octahedron, 0.4, &Look::glow([1.0, 0.5, 0.8], 1.2));
            for s in [-1.0, 1.0] {
                g.draw(gl, Mesh::Sphere, &xform(p + Vec3::new(0.6 * s, 2.1 * sc, 1.3 * sc) + Vec3::new(b.dir.x, 0.0, b.dir.y) * 0.2, Vec3::splat(0.5)), &Look::glow([1.0, 0.9, 0.4], 1.8));
            }
            if wind {
                // Telegraph: a lane across the floor toward where it will lunge.
                g.set_blend(gl, true);
                let mid = p + Vec3::new(b.dir.x, 0.0, b.dir.y) * 3.5 + Vec3::Y * 0.1;
                let yaw = b.dir.x.atan2(b.dir.y);
                g.draw(gl, Mesh::Cube, &xform_rot(mid, Vec3::new(2.2, 0.1, 7.0), yaw, 0.0, 0.0), &Look::glow([1.0, 0.2, 0.2], 1.4).alpha(0.4 + 0.3 * (t * 20.0).sin().abs()));
                g.set_blend(gl, false);
            }
        }
    }

    /// Pieces of your place: warped bits of it standing as landmarks, truer with each act.
    fn draw_place(&self, gl: &glow::Context, sim: &Sim, spec: &Spec, t: f32, far: f32) {
        use crate::place::parts;
        if sim.place_props.is_empty() {
            return;
        }
        let g = &self.gfx;
        let info = &crate::place::INFOS[sim.place_idx.min(crate::place::INFOS.len() - 1)];
        let w = (1.0 - sim.place_coh).clamp(0.0, 1.0);
        let dark = scale3(info.col, 0.3);
        let tone = |k: u8| -> ([f32; 3], f32) {
            match k {
                0 => (mix(info.col, spec.accent, w * 0.45), 0.12 + w * 0.5),
                1 => (mix(info.accent, spec.accent, w * 0.4), 0.25 + w * 0.6),
                2 => (mix(dark, spec.floor, w * 0.4), 0.0),
                _ => (info.accent, 1.5),
            }
        };
        g.set_fog_cap(gl, 0.6);
        for (n, pp) in sim.place_props.iter().enumerate() {
            let at = crate::place::world(pp.cell);
            if (at - sim.p.pos).length() > far + 6.0 {
                continue;
            }
            let s = (pp.cell.0 * 31 + pp.cell.1 * 17 + n * 7) as f32;
            let r = |k: f32| ((s * 12.9898 + k * 78.233).sin() * 43758.547).fract().abs();
            // Warped: hovering, tilted, stretched, slowly turning. Whole: standing square on the floor.
            let hover = w * (0.1 + r(1.0) * 1.6) * (0.6 + 0.4 * (t * 0.6 + s).sin());
            let tilt = w * (r(2.0) - 0.5) * 0.9;
            let roll = w * (r(3.0) - 0.5) * 0.9;
            let spin = pp.yaw + w * (r(4.0) - 0.5) * (0.3 * t + 1.5);
            let stretch = 1.0 + w * (r(5.0) - 0.4) * 0.9;
            let scale = 1.0 + 0.1 * w;
            let base = Mat4::from_scale_rotation_translation(Vec3::new(scale, scale * stretch, scale), dust_engine::glam::Quat::from_euler(dust_engine::glam::EulerRot::YXZ, spin, tilt, roll), at + Vec3::Y * hover);
            for (j, pt) in parts(pp.motif).iter().enumerate() {
                let jf = j as f32;
                let jit = Vec3::new((r(10.0 + jf) - 0.5) * 1.1, (r(30.0 + jf) - 0.5) * 0.5, (r(50.0 + jf) - 0.5) * 1.1) * w;
                let local = Mat4::from_scale_rotation_translation(pt.size, dust_engine::glam::Quat::from_rotation_x(pt.pitch + w * (r(70.0 + jf) - 0.5) * 0.8), pt.off + jit);
                let (c, e) = tone(pt.tone);
                g.draw(gl, pt.mesh, &(base * local), &Look { color: [c[0], c[1], c[2], 1.0], emissive: e, pattern: 0.0, breathe: false });
            }
            // A soft glow ties a bent piece to the others.
            if w > 0.3 {
                g.set_blend(gl, true);
                g.draw(gl, Mesh::Sphere, &xform(at + Vec3::Y * (1.4 + hover), Vec3::splat(2.6)), &Look::glow(info.accent, 0.5).alpha(0.07 * w));
                g.set_blend(gl, false);
            }
        }
        g.set_fog_cap(gl, 1.0);
    }


    /// The basement: whatever stands in the rooms that are built, its dust, and the stairs down in a Lobby.
    fn draw_basement(&self, gl: &glow::Context, sim: &Sim, spec: &Spec, t: f32, far: f32) {
        let g = &self.gfx;
        if let Some(st) = sim.stairs.filter(|_| sim.basement.is_none()) {
            let at = crate::place::world(st);
            if (at - sim.p.pos).length() < far + 6.0 {
                // A stairway going down into a lit hole in the floor.
                g.draw(gl, Mesh::Cube, &xform(at + Vec3::Y * 0.03, Vec3::new(3.6, 0.1, 3.6)), &Look::flat([0.05, 0.03, 0.04]));
                for i in 0..5 {
                    let w = 3.2 - i as f32 * 0.5;
                    g.draw(gl, Mesh::Cube, &xform(at + Vec3::new(0.0, 0.1 - i as f32 * 0.07, 0.0), Vec3::new(w, 0.08, w)), &Look::glow(mix([0.9, 0.55, 0.3], [0.35, 0.2, 0.2], i as f32 / 5.0), 0.6 - i as f32 * 0.1));
                }
                g.draw(gl, Mesh::Torus, &xform_rot(at + Vec3::Y * 0.2, Vec3::new(4.0, 4.0, 0.14), 0.0, std::f32::consts::FRAC_PI_2, 0.0), &Look::glow([1.0, 0.8, 0.5], 0.9));
                g.set_blend(gl, true);
                let k = 0.5 + 0.5 * (t * 1.3).sin();
                g.draw(gl, Mesh::Cylinder, &xform(at + Vec3::Y * 2.0, Vec3::new(2.6, 4.0, 2.6)), &Look::glow([1.0, 0.75, 0.45], 0.8).alpha(0.1 + 0.05 * k));
                g.set_blend(gl, false);
            }
        }
        let Some(b) = sim.basement.as_ref() else { return };
        {
            // The music box: a small lacquered box on a stand, its lid open, a dancer turning while it plays.
            let at = b.music_box();
            let playing = self.music_box_on;
            // Sculpted in Blender: a fluted stand, a bowed box on ball feet with a crank, a lid
            // with a mirror in it, and a tiny ballerina on one toe.
            g.draw(gl, Mesh::Blend(Part::Plinth), &xform(at, Vec3::new(0.42, 0.89, 0.42)), &Look::glow([0.3, 0.2, 0.15], 0.2));
            let bob = if playing { 0.01 * (t * 6.0).sin() } else { 0.0 };
            g.draw(gl, Mesh::Blend(Part::MusicBox), &xform(at + Vec3::Y * (0.8 + bob), Vec3::ONE), &Look::glow([0.55, 0.18, 0.2], 0.45));
            g.draw(gl, Mesh::Blend(Part::MusicLid), &xform_rot(at + Vec3::new(0.0, 1.12 + bob, -0.24), Vec3::ONE, 0.0, -0.35, 0.0), &Look::glow([0.6, 0.22, 0.25], 0.45));
            let spin = if playing { t * 2.2 } else { 0.0 };
            g.draw(gl, Mesh::Blend(Part::Dancer), &xform_rot(at + Vec3::Y * (1.12 + bob), Vec3::splat(1.3), spin, 0.0, 0.0), &Look::glow([0.95, 0.9, 0.95], if playing { 1.4 } else { 0.5 }));
        }
        let info = &crate::place::INFOS[sim.place_idx.min(crate::place::INFOS.len() - 1)];
        let dark = scale3(info.col, 0.3);
        for f in b.furn.iter().flatten() {
            for it in &f.items {
                if (it.pos - sim.p.pos).length() > far + 8.0 {
                    continue;
                }
                let lift = it.bob * (t * 0.9 + it.pos.x * 0.7).sin();
                let yaw = it.yaw + it.spin * t;
                let m = xform_rot(it.pos + Vec3::Y * lift, it.size, yaw, it.pitch, 0.0);
                if it.alpha < 0.99 {
                    g.set_blend(gl, true);
                    g.draw(gl, it.mesh, &m, &Look { color: [it.color[0], it.color[1], it.color[2], it.alpha], emissive: it.emissive, pattern: 0.0, breathe: false });
                    g.set_blend(gl, false);
                } else {
                    g.draw(gl, it.mesh, &m, &Look { color: [it.color[0], it.color[1], it.color[2], 1.0], emissive: it.emissive, pattern: 0.0, breathe: false });
                }
            }
            // Pieces of your place, bent less the deeper you are.
            for (pp, coh) in &f.place {
                let at = crate::place::world(pp.cell);
                if (at - sim.p.pos).length() > far + 6.0 {
                    continue;
                }
                let w = (1.0 - coh).clamp(0.0, 1.0) * 0.6;
                let tone = |k: u8| -> ([f32; 3], f32) {
                    match k {
                        0 => (mix(info.col, spec.accent, w * 0.3), 0.1 + w * 0.3),
                        1 => (mix(info.accent, spec.accent, w * 0.3), 0.25 + w * 0.4),
                        2 => (mix(dark, spec.floor, w * 0.3), 0.0),
                        _ => (info.accent, 1.4),
                    }
                };
                let s = (pp.cell.0 * 31 + pp.cell.1 * 17) as f32;
                let hover = w * 0.8 * (0.6 + 0.4 * (t * 0.6 + s).sin());
                let base = Mat4::from_scale_rotation_translation(Vec3::splat(1.0), dust_engine::glam::Quat::from_rotation_y(pp.yaw + w * 0.4 * (t * 0.2 + s).sin()), at + Vec3::Y * hover);
                for pt in crate::place::parts(pp.motif).iter() {
                    let local = Mat4::from_scale_rotation_translation(pt.size, dust_engine::glam::Quat::from_rotation_x(pt.pitch), pt.off);
                    let (c, e) = tone(pt.tone);
                    g.draw(gl, pt.mesh, &(base * local), &Look { color: [c[0], c[1], c[2], 1.0], emissive: e, pattern: 0.0, breathe: false });
                }
            }
        }
        // The shadow sits at the far end of the deepest room.
        if let Some((cx, cz)) = b.shadow_spot().filter(|_| b.stream.loaded[b.layout.region_of_room(crate::basement::DEEPEST).unwrap_or(0)]) {
            let at = crate::place::world((cx, cz));
            let centre = at + Vec3::Y * (1.0 + (t * 1.2).sin() * 0.05);
            g.set_fog_cap(gl, 0.45);
            g.set_blend(gl, true);
            g.draw(gl, Mesh::Octahedron, &xform_rot(centre, Vec3::new(1.05, 1.45, 1.05), t * 0.5, 0.0, 0.0), &Look::glow([0.4, 0.25, 0.8], 0.9).alpha(0.35));
            g.draw(gl, Mesh::Octahedron, &xform_rot(centre, Vec3::new(0.9, 1.25, 0.9), t * 0.5, 0.0, 0.0), &Look::flat([0.015, 0.01, 0.04]).alpha(0.94));
            g.set_blend(gl, false);
            g.set_fog_cap(gl, 1.0);
        }
        // Dust in the lamplight, drifting slowly through the air around you.
        g.set_blend(gl, true);
        for i in 0..46u32 {
            let h = |k: f32| ((i as f32 * 12.9898 + k * 78.233).sin() * 43758.547).fract().abs();
            let ang = h(1.0) * 6.283 + t * (0.03 + 0.04 * h(2.0));
            let rad = 3.0 + h(3.0) * 15.0;
            let y = 0.5 + ((h(4.0) * 4.5 + t * 0.12 * (0.4 + h(5.0))) % 4.5);
            let at = sim.p.pos + Vec3::new(ang.cos() * rad + (t * 0.3 + h(6.0) * 9.0).sin() * 0.6, 0.0, ang.sin() * rad);
            let a = (0.25 + 0.2 * (t * 0.8 + h(7.0) * 6.0).sin()).max(0.05);
            g.draw(gl, Mesh::Sphere, &xform(Vec3::new(at.x, y, at.z), Vec3::splat(0.07 + 0.05 * h(8.0))), &Look::glow([1.0, 0.82, 0.55], 1.0).alpha(a));
        }
        g.set_blend(gl, false);
    }

    /// Another dreamer standing in the dream, and a companion walking beside you at the start.
    fn draw_dreamers(&self, gl: &glow::Context, sim: &Sim, t: f32, far: f32) {
        let g = &self.gfx;
        if let Some(f) = sim.meeting.as_ref().filter(|f| f.visible() && sim.plane == 0 && (f.pos - sim.p.pos).length() < far + 10.0) {
            self.draw_person(gl, &f.look, f.pos, f.face, t, f.fade, f.id as f32);
            // A sign that they have something to say: three dots, or one gold one when you are owed a word.
            let owed = sim.quests.of_giver(f.giver).map_or(false, |q| sim.quests.stage[q] == crate::quests::Stage::Return);
            if (!f.talked || owed) && !f.leaving && sim.talk.is_none() {
                let top = f.pos + Vec3::Y * (f.look.height + 0.9);
                let c = if owed { [1.0, 0.85, 0.3] } else { f.look.glow };
                g.set_fog_cap(gl, 0.5);
                for k in 0..3 {
                    g.draw(gl, Mesh::Sphere, &xform(top + Vec3::new((k as f32 - 1.0) * 0.3, 0.1 * (t * 4.0 + k as f32).sin(), 0.0), Vec3::splat(0.15)), &Look::glow(c, 1.4));
                }
                g.set_fog_cap(gl, 1.0);
            }
        }
        if let Some(w) = sim.walker.as_ref().filter(|w| w.alpha() > 0.01) {
            self.draw_person(gl, &w.look, w.pos, w.face, t, w.alpha() * 0.85, w.id as f32 + 3.0);
        }
    }

    /// A person: a robe cut to how they carry themselves, a head, arms, the tool of their
    /// trade, and a soft glow of their weight's colour.
    fn draw_person(&self, gl: &glow::Context, l: &crate::meet::Look, at: Vec3, face: f32, t: f32, alpha: f32, seed: f32) {
        use crate::blend::Part;
        use crate::meet::Prop;
        let g = &self.gfx;
        let kit = crate::models::Kit { g, gl };
        let fwd = Vec3::new(face.sin(), 0.0, face.cos());
        let side = Vec3::new(fwd.z, 0.0, -fwd.x);
        let tremble = if l.tremor > 0.0 { Vec3::new((t * 37.0 + seed).sin(), 0.0, (t * 31.0).cos()) * 0.025 } else { Vec3::ZERO };
        let p = at + tremble;
        let breathe = 1.0 + 0.025 * (t * 1.5 + seed).sin();
        let (h, w) = (l.height, l.width);
        let cloth = l.body;
        let light = mix(cloth, [1.0, 0.95, 0.9], 0.35);
        let skin = [0.88, 0.76, 0.66];
        let dark = scale3(cloth, 0.35);
        let fading = alpha < 0.99;
        g.set_fog_cap(gl, 0.5);
        g.set_blend(gl, true);
        // Their glow, and the ring it makes on the floor.
        g.draw(gl, Mesh::Sphere, &xform(p + Vec3::Y * h * 0.55, Vec3::new(2.4 * w, h * 1.25, 2.4 * w)), &Look::glow(l.glow, 0.5).alpha(0.07 * alpha));
        g.draw(gl, Mesh::Torus, &xform_rot(Vec3::new(p.x, 0.05, p.z), Vec3::new(2.4, 2.4, 0.1), 0.0, std::f32::consts::FRAC_PI_2, 0.0), &Look::glow(l.glow, 0.8).alpha(0.4 * alpha));
        g.draw(gl, Mesh::Cylinder, &xform(Vec3::new(p.x, 0.03, p.z), Vec3::new(1.2, 0.02, 1.2)), &Look::flat([0.0, 0.0, 0.0]).alpha(0.35 * alpha));
        g.set_blend(gl, fading);
        let top = p + Vec3::Y * h * 0.84;
        let lean = fwd * l.stoop * 0.55;
        // The robe, shoulders, head.
        g.draw(gl, Mesh::Blend(crate::blend::Part::PersonRobe), &xform_rot(p, Vec3::new(w * breathe, h, w * breathe), face, 0.0, 0.0), &Look::flat(cloth).alpha(alpha));
        g.draw(gl, Mesh::Blend(Part::PersonMantle), &xform_rot(p + Vec3::Y * h * 0.74 + lean * 0.6, Vec3::new(0.95 * w, 0.42, 0.62 * w), face, 0.0, 0.0), &Look::flat(light).alpha(alpha));
        let head = top + Vec3::Y * 0.28 + lean;
        g.draw(gl, Mesh::Blend(crate::blend::Part::PersonHead), &xform_rot(head, Vec3::ONE, face, 0.0, 0.0), &Look::flat(skin).alpha(alpha));
        // Hair or a hood, so each has a silhouette of their own.
        let hair = mix(dark, l.glow, 0.15);
        g.draw(gl, Mesh::Blend(crate::blend::Part::PersonHair), &xform_rot(head, Vec3::ONE, face, 0.0, 0.0), &Look::flat(hair).alpha(alpha));
        for s in [-1.0f32, 1.0] {
            let eye = head + fwd * 0.23 + side * 0.11 * s + Vec3::Y * 0.02;
            if l.glow[2] > 0.99 && cloth[2] < 0.6 && cloth[0] < 0.3 {
                g.draw(gl, Mesh::Sphere, &xform(eye, Vec3::splat(0.09)), &Look::glow([0.95, 0.95, 1.0], 1.6).alpha(alpha));
            } else {
                g.draw(gl, Mesh::Sphere, &xform(eye, Vec3::splat(0.06)), &Look::flat([0.08, 0.06, 0.1]).alpha(alpha));
            }
        }
        // Arms: one at the side, one holding the tool of their trade.
        let shoulder_l = p + Vec3::Y * h * 0.72 + lean * 0.6 - side * 0.5 * w;
        let shoulder_r = p + Vec3::Y * h * 0.72 + lean * 0.6 + side * 0.5 * w;
        let hand_l = p + Vec3::Y * h * 0.42 + fwd * 0.2 - side * 0.62 * w + lean * 0.5;
        let hand_r = p + Vec3::Y * h * 0.5 + fwd * 0.55 + side * 0.5 * w;
        // Sleeved arms and hands, sculpted in Blender (blend.rs).
        kit.limb(Mesh::Blend(Part::PersonArm), shoulder_l, hand_l, 0.09, &Look::flat(light).alpha(alpha));
        kit.limb(Mesh::Blend(Part::PersonArm), shoulder_r, hand_r, 0.09, &Look::flat(light).alpha(alpha));
        for hnd in [hand_l, hand_r] {
            g.draw(gl, Mesh::Blend(Part::PersonHand), &xform_rot(hnd + Vec3::Y * 0.06, Vec3::splat(0.3), face, 0.0, 0.0), &Look::flat(skin).alpha(alpha));
        }
        let held = |part: Part, at: Vec3, pitch: f32, look: &Look| g.draw(gl, Mesh::Blend(part), &xform_rot(at, Vec3::ONE, face, pitch, 0.0), look);
        // The tool of their trade.
        let warm = [1.0, 0.85, 0.55];
        match l.prop {
            Prop::Lantern => {
                held(Part::PropLantern, hand_r, 0.0, &Look::flat(dark).alpha(alpha));
                held(Part::PropLanternGlass, hand_r, 0.0, &Look::glow(warm, 1.6).alpha(alpha));
            }
            Prop::Book => held(Part::PropBook, hand_r + Vec3::Y * 0.05, 0.25, &Look::flat([0.55, 0.3, 0.25]).alpha(alpha)),
            Prop::Tray => held(Part::PropTray, hand_r, 0.0, &Look::flat([0.82, 0.8, 0.78]).alpha(alpha)),
            Prop::Tool => held(Part::PropWrench, hand_r, 0.0, &Look::flat([0.7, 0.72, 0.75]).alpha(alpha)),
            Prop::Flowers => {
                held(Part::PropStems, hand_r, 0.0, &Look::flat([0.3, 0.55, 0.3]).alpha(alpha));
                for k in 0..3 {
                    let o = (k as f32 - 1.0) * 0.1;
                    g.draw(gl, Mesh::Blend(Part::PropBloom), &xform_rot(hand_r + Vec3::new(0.0, 0.52, 0.0) + side * o * 2.0, Vec3::splat(1.2), face + k as f32, 0.5, 0.0), &Look::glow([[1.0, 0.6, 0.7], [1.0, 0.85, 0.4], [0.9, 0.7, 1.0]][k], 0.7).alpha(alpha));
                }
            }
            Prop::Satchel => {
                held(Part::PropSatchel, p + Vec3::Y * h * 0.38 + side * 0.62 * w, 0.0, &Look::flat([0.5, 0.38, 0.25]).alpha(alpha));
                kit.limb(Mesh::Cylinder, shoulder_r, p + Vec3::Y * h * 0.5 + side * 0.62 * w, 0.03, &Look::flat(dark).alpha(alpha));
            }
            Prop::Headset => {
                held(Part::PropHeadset, head, 0.0, &Look::flat([0.2, 0.2, 0.25]).alpha(alpha));
                g.draw(gl, Mesh::Sphere, &xform(head + fwd * 0.22 - side * 0.12 - Vec3::Y * 0.14, Vec3::splat(0.05)), &Look::glow([0.5, 1.0, 0.8], 1.2).alpha(alpha));
            }
            Prop::Clipboard => held(Part::PropClipboard, hand_r + Vec3::Y * 0.12, 0.0, &Look::flat([0.85, 0.82, 0.7]).alpha(alpha)),
            Prop::Bucket => held(Part::PropBucket, hand_r, 0.0, &Look::flat([0.5, 0.6, 0.68]).alpha(alpha)),
            Prop::Instrument => held(Part::PropViolin, hand_r, 0.0, &Look::flat([0.7, 0.42, 0.2]).alpha(alpha)),
            Prop::Brush => {
                held(Part::PropBrush, hand_r, 0.0, &Look::flat([0.45, 0.35, 0.25]).alpha(alpha));
                held(Part::PropBrushTip, hand_r + Vec3::Y * 0.52, 0.0, &Look::glow(l.glow, 1.0).alpha(alpha));
            }
        }
        // How they carry the weight (a hint, never a label).
        g.set_blend(gl, true);
        let w_acc = l.glow;
        match (l.tremor > 0.0, l.stoop > 0.25, l.width > 1.2, l.height < 2.1, cloth[2] < 0.56 && cloth[0] < 0.3, cloth[0] > 0.6 && cloth[1] < 0.45) {
            // Anxiety: quick sparks round them.
            (true, ..) => {
                for k in 0..4 {
                    let a = k as f32 * 1.57 + t * 5.0;
                    g.draw(gl, Mesh::Cube, &xform_rot(p + Vec3::new(a.cos() * 0.9, h * 0.6 + (t * 7.0 + k as f32).sin() * 0.15, a.sin() * 0.9), Vec3::splat(0.07), t * 4.0, 0.0, 0.0), &Look::glow(w_acc, 1.6).alpha(0.8 * alpha));
                }
            }
            // Guilt: a stone on a cord.
            (_, true, ..) => {
                kit.limb(Mesh::Cylinder, top + lean, p + Vec3::Y * h * 0.52 + fwd * 0.35 + lean, 0.015, &Look::flat(dark).alpha(alpha));
                g.draw(gl, Mesh::Blend(Part::PropStone), &xform_rot(p + Vec3::Y * h * 0.48 + fwd * 0.38 + lean, Vec3::splat(0.32), face, 0.0, 0.0), &Look::flat([0.25, 0.22, 0.3]).alpha(alpha));
            }
            // Pressure: a stack balanced overhead.
            (_, _, true, ..) => {
                for k in 0..3 {
                    let wob = (t * 1.3 + k as f32).sin() * 0.03 * (k as f32 + 1.0);
                    g.draw(gl, Mesh::Blend(Part::PropStackBook), &xform_rot(head + Vec3::new(wob, 0.55 + k as f32 * 0.2, 0.0), Vec3::new(0.5 - k as f32 * 0.06, 0.18, 0.4), face + wob * 3.0, 0.0, 0.0), &Look::glow(mix(w_acc, [1.0, 1.0, 1.0], 0.3), 0.5).alpha(alpha));
                }
            }
            // Loneliness: a second glass of light beside them, set for no one.
            (_, _, _, true, ..) => {
                let seat = p + side * 1.7 + fwd * 0.2;
                g.draw(gl, Mesh::Blend(Part::PropGlass), &xform(seat + Vec3::Y * 0.45, Vec3::new(0.55, 0.9, 0.55)), &Look::glow(w_acc, 0.5).alpha(0.4 * alpha));
            }
            // Insomnia: a thin moon turning near the head, and stars.
            (_, _, _, _, true, _) => {
                g.draw(gl, Mesh::Blend(Part::PropMoon), &xform_rot(head + Vec3::new(0.0, 0.9, 0.0), Vec3::splat(0.6), t * 0.6, 0.0, 0.2), &Look::glow([0.9, 0.92, 1.0], 1.3).alpha(0.9 * alpha));
                for k in 0..4 {
                    let a = k as f32 * 1.6 + t * 0.4;
                    g.draw(gl, Mesh::Octahedron, &xform_rot(head + Vec3::new(a.cos() * 0.9, 0.5 + 0.4 * (a * 2.0).sin(), a.sin() * 0.9), Vec3::splat(0.08), t, 0.0, 0.0), &Look::glow([0.9, 0.92, 1.0], 1.6).alpha(0.8 * alpha));
                }
            }
            // Heartbreak: a gem, split in two, held apart at the chest.
            (_, _, _, _, _, true) => {
                for sgn in [-1.0f32, 1.0] {
                    // Each half turned so its broken edge faces the other.
                    let turn = face + if sgn > 0.0 { std::f32::consts::PI } else { 0.0 } + 0.15 * (t * 0.5).sin() * sgn;
                    g.draw(gl, Mesh::Blend(Part::PropHeartHalf), &xform_rot(p + Vec3::Y * h * 0.58 + fwd * 0.6 + side * 0.14 * sgn, Vec3::splat(0.36), turn, 0.0, 0.3 * sgn), &Look::glow(w_acc, 1.4).alpha(alpha));
                }
            }
            // Grief and burnout: small things falling, cold and warm.
            _ => {
                for k in 0..4 {
                    let fall = (t * 0.45 + k as f32 * 0.27 + seed) % 1.0;
                    let a = k as f32 * 1.9 + seed;
                    g.draw(gl, Mesh::Sphere, &xform(p + Vec3::new(a.cos() * 0.55, h * 0.95 - fall * h * 0.9, a.sin() * 0.55), Vec3::splat(0.07)), &Look::glow(w_acc, 1.5).alpha((1.0 - fall) * alpha));
                }
            }
        }
        // Motes rising from them.
        for k in 0..5 {
            let kf = k as f32;
            let rise = (t * 0.35 + kf * 0.2 + seed * 0.1) % 1.0;
            let an = kf * 1.9 + t * 0.4;
            g.draw(gl, Mesh::Octahedron, &xform_rot(p + Vec3::new(an.cos() * 0.8 * (1.0 - rise * 0.4), 0.3 + rise * h * 1.3, an.sin() * 0.8 * (1.0 - rise * 0.4)), Vec3::splat(0.06), t * 3.0 + kf, 0.4, 0.0), &Look::glow(l.glow, 1.4).alpha(0.65 * (1.0 - rise) * alpha));
        }
        g.set_blend(gl, false);
        g.set_fog_cap(gl, 1.0);
    }

    /// The shadow you, and the motes it leaves behind.
    fn draw_shadow(&self, gl: &glow::Context, sim: &Sim, t: f32) {
        let g = &self.gfx;
        if let Some(sh) = sim.shadow.as_ref().filter(|s| s.visible()) {
            let walking = sh.state == crate::shadow::State::Walking;
            let bob = if walking { (t * 9.0).sin().abs() * 0.1 } else { (t * 1.6).sin() * 0.05 };
            let centre = sh.pos + Vec3::Y * (1.0 + bob);
            let size = Vec3::new(0.9, 1.25, 0.9);
            let spin = t * 0.7;
            g.set_fog_cap(gl, 0.45);
            g.set_blend(gl, true);
            let a = sh.fade;
            // A faint violet rim, then the dark body: you, with the light taken out.
            // A hooded figure (blend.rs), smeared at the hem and fingertips, no face but two
            // pin-lights where its eyes should be.
            let _ = (size, spin);
            let feet = sh.pos + Vec3::Y * bob;
            let sway = 0.04 * (t * 1.1).sin();
            g.draw(gl, Mesh::Blend(Part::ShadowBody), &xform_rot(feet - Vec3::Y * 0.04, Vec3::new(1.07, 1.03, 1.07), sh.face, 0.0, sway), &Look::glow([0.4, 0.25, 0.8], 0.9).alpha(0.35 * a));
            g.draw(gl, Mesh::Blend(Part::ShadowBody), &xform_rot(feet, Vec3::ONE, sh.face, 0.0, sway), &Look::flat([0.015, 0.01, 0.04]).alpha(0.94 * a));
            let fwd = Vec3::new(sh.face.sin(), 0.0, sh.face.cos());
            let side = Vec3::new(fwd.z, 0.0, -fwd.x);
            let blink = if (t * 0.6).sin() > 0.97 { 0.2 } else { 1.0 };
            for s in [-1.0f32, 1.0] {
                g.draw(gl, Mesh::Sphere, &xform(feet + Vec3::Y * 1.64 + fwd * 0.17 + side * 0.055 * s, Vec3::new(0.035, 0.035 * blink, 0.035)), &Look::glow([0.85, 0.75, 1.0], 2.0).alpha(a));
            }
            for k in 0..5 {
                let kf = k as f32;
                let rise = (t * 0.5 + kf * 0.2) % 1.0;
                let an = kf * 1.9 + t * 0.6;
                g.draw(gl, Mesh::Cube, &xform_rot(centre + Vec3::new(an.cos() * 0.5 * (1.0 - rise * 0.5), -0.9 + rise * 2.6, an.sin() * 0.5 * (1.0 - rise * 0.5)), Vec3::splat(0.06), t * 3.0 + kf, 0.4, 0.0), &Look::glow([0.55, 0.4, 0.95], 1.0).alpha(0.6 * (1.0 - rise) * a));
            }
            g.draw(gl, Mesh::Cylinder, &xform(Vec3::new(sh.pos.x, 0.03, sh.pos.z), Vec3::new(1.0, 0.02, 1.0)), &Look::flat([0.0, 0.0, 0.0]).alpha(0.4 * a));
            // Where your halo would be, a dark one.
            g.draw(gl, Mesh::Torus, &xform_rot(Vec3::new(sh.pos.x, 0.05, sh.pos.z), Vec3::new(2.3, 2.3, 0.12), 0.0, std::f32::consts::FRAC_PI_2, 0.0), &Look::glow([0.3, 0.18, 0.6], 0.6).alpha(0.5 * a));
            g.set_blend(gl, false);
            g.set_fog_cap(gl, 1.0);
        }
        if !sim.shadow_motes.is_empty() {
            g.set_blend(gl, true);
            for (i, m) in sim.shadow_motes.iter().enumerate() {
                let k = (m.life / 4.0).clamp(0.0, 1.0);
                let bob = 0.45 + 0.2 * (t * 1.8 + i as f32 * 0.9).sin();
                g.draw(gl, Mesh::Octahedron, &xform_rot(m.pos + Vec3::Y * bob, Vec3::splat(0.17), t * 2.0 + i as f32, 0.0, 0.0), &Look::glow([0.7, 0.55, 1.0], 1.6).alpha(0.85 * k));
                g.draw(gl, Mesh::Sphere, &xform(m.pos + Vec3::Y * bob, Vec3::splat(0.55)), &Look::glow([0.6, 0.45, 1.0], 0.6).alpha(0.1 * k));
            }
            g.set_blend(gl, false);
        }
    }

    /// What you see of yourself through your own eyes: your halo on the floor, the
    /// swing's flash in front of you, and the ward or phase you stand inside.
    fn draw_player(&self, gl: &glow::Context, sim: &Sim, t: f32, reduced: bool) {
        use dust_engine::glow::HasContext;
        let g = &self.gfx;
        let p = &sim.p;
        let yaw = p.dir.x.atan2(p.dir.y);
        let body = if p.phase > 0.0 { [0.6, 0.7, 1.0] } else { [1.0, 1.0, 1.0] };
        let fwd = Vec3::new(yaw.sin(), 0.0, yaw.cos());
        // The halo lies on the floor beneath, in your eye colour: look down and it is there.
        if p.grounded {
            g.set_blend(gl, true);
            g.draw(gl, Mesh::Torus, &xform_rot(Vec3::new(p.pos.x, p.pos.y + 0.05, p.pos.z), Vec3::new(1.6, 1.6, 0.08), 0.0, std::f32::consts::FRAC_PI_2, 0.0), &Look::glow(mix(EYES[sim_eye(sim)], body, 0.4), 1.0).alpha(0.35));
            g.set_blend(gl, false);
        }
        // An effect you wear shows: an umbrella held over your head (look up), a lantern swinging
        // at your side, a penny-farthing under you with its handlebars before you.
        if let Some(e) = sim.effect {
            use crate::effects::Effect;
            let right = Vec3::new(fwd.z, 0.0, -fwd.x) * -1.0;
            let eye = p.pos + Vec3::Y * if sim.tiny() { EYE_HEIGHT_TINY } else { EYE_HEIGHT };
            let col = mix(e.color(), [1.0, 1.0, 1.0], 0.2);
            let walk = if p.moving { (p.speed_now / 6.0).clamp(0.3, 1.0) } else { 0.0 };
            match e {
                Effect::Umbrella => {
                    let at = eye - Vec3::Y * 0.55 + fwd * 0.25 + right * 0.1;
                    g.draw(gl, Mesh::Blend(Part::FxUmbrella), &xform_rot(at, Vec3::splat(1.05), yaw + 0.3 * t, -0.12 + 0.03 * (t * 3.0).sin() * walk, 0.08), &Look::glow(col, 0.35));
                }
                Effect::Lamp => {
                    let swing = 0.25 * (t * 5.0).sin() * walk + 0.06 * (t * 1.3).sin();
                    let at = eye - Vec3::Y * 1.0 + fwd * 0.75 + right * 0.4;
                    g.draw(gl, Mesh::Blend(Part::FxLantern), &xform_rot(at, Vec3::splat(0.6), yaw, swing, 0.0), &Look::glow(scale3(col, 0.7), 0.25));
                    g.draw(gl, Mesh::Sphere, &xform(at + Vec3::Y * 0.18 + fwd * swing * 0.15, Vec3::splat(0.07)), &Look::glow([1.0, 0.9, 0.6], 2.6));
                }
                Effect::Bicycle => {
                    let lean = 0.03 * (t * 6.0).sin() * walk;
                    g.draw(gl, Mesh::Blend(Part::FxBicycle), &xform_rot(p.pos - fwd * 0.05, Vec3::new(1.0, 0.85, 1.0), yaw, 0.0, lean), &Look::glow(col, 0.25));
                }
                _ => {}
            }
        }
        // The swing's flash: a fan of rays sweeps across the arc from the dreamer
        // (back the other way on the next swing), each ray dim violet at the root,
        // pink in the middle, white at the tip, narrowing away; sparks fly off its edge.
        if p.swing > 0.0 {
            let age = crate::sim::SWING_LIFE - p.swing;
            let flip = sim.stats.strikes % 2 == 0;
            // The strike lands where the facing's dot is at least 0.2 (see `do_strike`).
            let half_arc = 0.2f32.acos();
            let reach = sim.mods.reach;
            let heading = |a: f32| {
                let (s, c) = a.sin_cos();
                Vec3::new(fwd.x * c + fwd.z * s, 0.0, -fwd.x * s + fwd.z * c)
            };
            // Swept a little below the eyes and out in front, so you see it cut without it
            // filling the view: the part nearest you is left out, the rays are slimmer.
            let root = Vec3::new(p.pos.x, p.pos.y + 1.15, p.pos.z) + fwd * 0.3;
            const COLS: [[f32; 3]; 3] = [[0.59, 0.43, 1.0], [1.0, 0.67, 0.94], [1.0, 1.0, 1.0]];
            g.set_blend(gl, true);
            for i in 0..SLASH_RAYS {
                let Some(r) = slash_ray(i, SLASH_RAYS, age, half_arc, flip, reduced) else { continue };
                let dir = heading(r.angle);
                let ry = dir.x.atan2(dir.z);
                let len = reach * r.length;
                for (j, (from, to, wide)) in SLASH_SEGMENTS.into_iter().enumerate() {
                    let (from, wide) = (from.max(0.6), wide * 0.25);
                    if to <= from {
                        continue;
                    }
                    let at = root + dir * (len * (from + to) / 2.0);
                    let look = if j < 2 { Look::glow(COLS[j], 1.4).alpha(0.55) } else { Look::glow(COLS[j], 1.6).alpha(0.85) };
                    g.draw(gl, Mesh::Cube, &xform_rot(at, Vec3::new((0.1 + 0.4 * r.width) * wide, 0.012, len * (to - from)), ry, 0.0, 0.0), &look);
                }
            }
            if !reduced {
                for k in 0..SLASH_SPARKS {
                    if let Some((a, dist, size)) = slash_spark(k, age, half_arc, flip) {
                        let at = root + Vec3::Y * 0.15 + heading(a) * (reach * dist);
                        g.draw(gl, Mesh::Octahedron, &xform_rot(at, Vec3::splat(0.14 * size), t * 9.0, 0.0, 0.0), &Look::glow([1.0, 0.96, 0.78], 1.6).alpha(0.8));
                    }
                }
            }
            g.set_blend(gl, false);
        }
        // Ward and phase: a shell you stand inside, seen from within.
        if p.ward || p.phase > 0.0 {
            g.set_blend(gl, true);
            unsafe {
                gl.cull_face(glow::FRONT);
            }
            let c = if p.ward { [1.0, 0.85, 0.4] } else { [0.5, 0.7, 1.0] };
            g.draw(gl, Mesh::Sphere, &xform(p.pos + Vec3::Y * 1.2, Vec3::splat(2.4 + 0.1 * (t * 6.0).sin())), &Look::glow(c, 1.0).alpha(0.12));
            unsafe {
                gl.cull_face(glow::BACK);
            }
            g.set_blend(gl, false);
        }
    }
}

fn sim_eye(_sim: &Sim) -> usize {
    EYE_CHOICE.load(std::sync::atomic::Ordering::Relaxed).min(EYES.len() - 1)
}

pub static EYE_CHOICE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn smooth(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

// ------------------------------------------------------------ the swing's flash
// Ported from the first Dreamscape's slash: same timings, pieces and sparks.

pub const SLASH_RAYS: usize = 21;
pub const SLASH_SWEEP: f32 = 0.14;
pub const SLASH_FADE: f32 = 0.16;
/// Each ray is three pieces end to end: (from, to) as fractions of its length, and width.
pub const SLASH_SEGMENTS: [(f32, f32, f32); 3] = [(0.0, 0.42, 0.55), (0.42, 0.80, 0.9), (0.80, 1.0, 1.5)];
pub const SLASH_SPARKS: usize = 9;
pub const SPARK_LIFE: f32 = 0.22;

pub struct Ray {
    pub angle: f32,
    pub width: f32,
    pub length: f32,
}

/// Ray `i` of `n` at `age` seconds into a swing: lit as the sweep reaches it, then narrowing away.
/// Reduced motion lights the whole fan at once.
pub fn slash_ray(i: usize, n: usize, age: f32, half_arc: f32, flip: bool, reduced: bool) -> Option<Ray> {
    let frac = if n > 1 { i as f32 / (n - 1) as f32 } else { 0.5 };
    let since = age - if reduced { 0.0 } else { SLASH_SWEEP * frac };
    if !(0.0..SLASH_FADE).contains(&since) {
        return None;
    }
    let side = if flip { -1.0 } else { 1.0 };
    let width = (1.0 - since / SLASH_FADE).powf(1.5);
    Some(Ray { angle: side * (-half_arc + 2.0 * half_arc * frac), width, length: 0.85 + 0.15 * width })
}

/// Spark `k`: (angle, distance as a multiple of reach, size 0..1), or `None` before it leaves or after.
pub fn slash_spark(k: usize, age: f32, half_arc: f32, flip: bool) -> Option<(f32, f32, f32)> {
    let frac = k as f32 / (SLASH_SPARKS - 1) as f32;
    let since = age - SLASH_SWEEP * frac;
    if !(0.0..SPARK_LIFE).contains(&since) {
        return None;
    }
    let t = since / SPARK_LIFE;
    let side = if flip { -1.0 } else { 1.0 };
    Some((side * (-half_arc + 2.0 * half_arc * frac), 1.0 + 0.5 * t, 1.0 - t))
}

#[cfg(test)]
mod slash_tests {
    use super::*;

    #[test]
    fn the_fan_sweeps_across_then_fades() {
        let half = 1.0;
        // At the start only the first ray is lit; the last lights at the end of the sweep.
        assert!(slash_ray(0, SLASH_RAYS, 0.01, half, false, false).is_some());
        assert!(slash_ray(SLASH_RAYS - 1, SLASH_RAYS, 0.01, half, false, false).is_none());
        assert!(slash_ray(SLASH_RAYS - 1, SLASH_RAYS, SLASH_SWEEP + 0.01, half, false, false).is_some());
        // Flipped swings start on the other side.
        let a = slash_ray(0, SLASH_RAYS, 0.01, half, false, false).unwrap().angle;
        let b = slash_ray(0, SLASH_RAYS, 0.01, half, true, false).unwrap().angle;
        assert!(a < 0.0 && b > 0.0);
        // Everything is dark once the swing is over.
        let end = crate::sim::SWING_LIFE;
        assert!((0..SLASH_RAYS).all(|i| slash_ray(i, SLASH_RAYS, end, half, false, false).is_none()));
        assert!((0..SLASH_SPARKS).all(|k| slash_spark(k, end, half, false).is_none()));
        assert!((0..SLASH_RAYS).all(|i| slash_ray(i, SLASH_RAYS, 0.01, half, false, true).is_some()));
    }
}
