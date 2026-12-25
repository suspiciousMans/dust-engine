//! Your own hands at the bottom of the screen while you play: James's real hands, cut out
//! of his phone video and photos (tools/handcut/cut.py -> assets/hands/real, listed in
//! hand_pics.rs). They breathe at rest, bob as you walk, fly up open when you jump, punch
//! with a fist, clench when you take or talk, point when you shift, show the palm to a fear
//! while you calm it and spread wide to glide. The hand wheel (hold V) plays emotes: the
//! moves James filmed, and more built from the same footage.
//!
//! Every picture has the arm leaving it at the bottom-right corner, so the right hand is
//! drawn with that corner at the bottom-right of the screen (and below it, so the cut never
//! shows); the left hand is the same picture mirrored.

use crate::hand_pics::{CLIPS, PICS};
use crate::moments::{hand_quad, load_hand_textures};
use crate::sim::{Input, Sim};
use crate::ui::Metrics;
use dust_engine::ui::egui::{Color32, Painter, Pos2, TextureId, Vec2};

/// The pictures as textures (smooth, not pixel-sharp: they are photographs).
pub fn pics(p: &Painter) -> Vec<(TextureId, Vec2)> {
    load_hand_textures(p, "real", PICS)
}

/// A clip's first picture and length.
pub fn clip(name: &str) -> (usize, usize) {
    CLIPS.iter().find(|c| c.0 == name).map(|c| (c.1, c.2)).unwrap_or((0, 1))
}

/// Picture `i` of a clip (clamped to its last).
pub fn pic(name: &str, i: usize) -> usize {
    let (s, n) = clip(name);
    s + i.min(n - 1)
}

/// Picture of a clip played at `fps` from `t` seconds: once through, then held on the last.
fn once(name: &str, t: f32, fps: f32) -> usize {
    pic(name, (t.max(0.0) * fps) as usize)
}

/// Played over and over.
fn looped(name: &str, t: f32, fps: f32) -> usize {
    let (s, n) = clip(name);
    s + (t.max(0.0) * fps) as usize % n
}

/// Forwards and back again, over and over.
fn pingpong(name: &str, t: f32, fps: f32) -> usize {
    let (s, n) = clip(name);
    if n < 2 {
        return s;
    }
    let k = (t.max(0.0) * fps) as usize % (2 * n - 2);
    s + if k < n { k } else { 2 * n - 2 - k }
}

/// How long each gesture plays, seconds.
const STRIKE: f32 = 0.42;
const GRAB: f32 = 0.9;
const POINT: f32 = 1.1;
const LAND: f32 = 0.3;

#[derive(Default)]
pub struct Hands {
    /// Walk cycle phase and how much you are walking (eased 0..1).
    step: f32,
    walk: f32,
    /// Seconds into each gesture, or < 0 when it is not playing.
    strike: f32,
    grab: f32,
    point: f32,
    land: f32,
    /// Eased 0..1: in the air, calming, gliding, and how far the hands are up at all.
    air: f32,
    calm: f32,
    glide: f32,
    shown: f32,
    /// Which hand strikes next: they take turns.
    left_next: bool,
    strike_left: bool,
    was_grounded: bool,
    /// On twos: time since the last pose, and presses waiting for the next.
    held: f32,
    pending: Input,
    /// The emote playing (from the hand wheel) and seconds into it.
    emote: Option<(Emote, f32)>,
}

fn ease(cur: &mut f32, want: f32, rate: f32, dt: f32) {
    *cur += (want - *cur) * (1.0 - (-dt * rate).exp());
}

/// 0 -> 1 -> 0 over a gesture of `len` seconds, quick out and slower back.
fn arc(t: f32, len: f32, out: f32) -> f32 {
    if t < 0.0 || t > len {
        return 0.0;
    }
    let k = t / len;
    if k < out {
        let a = k / out;
        a * a * (3.0 - 2.0 * a)
    } else {
        let a = 1.0 - (k - out) / (1.0 - out);
        a * a * (3.0 - 2.0 * a)
    }
}

impl Hands {
    pub fn new() -> Self {
        Hands { strike: -1.0, grab: -1.0, point: -1.0, land: -1.0, was_grounded: true, ..Default::default() }
    }

    /// Play an emote from the wheel (starting it again if it is already playing).
    pub fn play(&mut self, e: Emote) {
        self.emote = Some((e, 0.0));
    }

    /// Point ahead now (the demo uses it without shifting sides).
    pub fn poke_point(&mut self) {
        self.point = 0.0;
    }

    /// Like `update`, but the hands only move twelve times a second (stop motion). Presses
    /// between poses are kept for the next one.
    pub fn update_on_twos(&mut self, inp: &Input, sim: &Sim, dt: f32) {
        self.held += dt;
        self.pending.strike |= inp.strike;
        self.pending.talk |= inp.talk;
        self.pending.shift |= inp.shift;
        if self.held < 1.0 / 12.0 {
            return;
        }
        let mut i = inp.clone();
        i.strike = self.pending.strike;
        i.talk = self.pending.talk;
        i.shift = self.pending.shift;
        self.pending = Default::default();
        let step = std::mem::take(&mut self.held);
        self.update(&i, sim, step);
    }

    pub fn update(&mut self, inp: &Input, sim: &Sim, dt: f32) {
        let p = &sim.p;
        for t in [&mut self.strike, &mut self.grab, &mut self.point, &mut self.land] {
            if *t >= 0.0 {
                *t += dt;
            }
        }
        if self.strike > STRIKE {
            self.strike = -1.0;
        }
        if self.grab > GRAB {
            self.grab = -1.0;
        }
        if self.point > POINT {
            self.point = -1.0;
        }
        if self.land > LAND {
            self.land = -1.0;
        }
        if let Some((e, t)) = &mut self.emote {
            *t += dt;
            if *t > e.secs() {
                self.emote = None;
            }
        }
        // Anything your hands are needed for ends an emote.
        if inp.strike || inp.talk || inp.shift || inp.calm || inp.hands {
            self.emote = None;
        }
        if inp.strike && (self.strike < 0.0 || self.strike > STRIKE * 0.6) {
            self.strike = 0.0;
            self.strike_left = self.left_next;
            self.left_next = !self.left_next;
        }
        if inp.talk && self.grab < 0.0 {
            self.grab = 0.0;
        }
        if inp.shift && self.point < 0.0 {
            self.point = 0.0;
        }
        if p.grounded && !self.was_grounded {
            self.land = 0.0;
        }
        self.was_grounded = p.grounded;
        let moving = p.moving && p.grounded;
        ease(&mut self.walk, moving as i32 as f32, 8.0, dt);
        self.step += dt * (7.0 + 3.0 * self.walk) * if moving { 1.0 } else { 0.25 };
        ease(&mut self.air, (!p.grounded) as i32 as f32, 10.0, dt);
        ease(&mut self.calm, inp.calm as i32 as f32, 7.0, dt);
        ease(&mut self.glide, (sim.glide_t > 0.0 && !p.grounded) as i32 as f32, 6.0, dt);
        // Hidden while you look at your hands (the palms take over) and while you talk.
        let hide = p.lucid.hands > 0.0 || sim.talk.is_some();
        ease(&mut self.shown, (!hide) as i32 as f32, 9.0, dt);
    }

    pub fn draw(&self, p: &Painter, m: &Metrics, t: f32) {
        // Debug: DREAMSCAPE_NOFP=1 hides them, for screenshots of what is in front of you.
        if self.shown < 0.01 || std::env::var_os("DREAMSCAPE_NOFP").is_some() {
            return;
        }
        let tex = pics(p);
        let size = tex[0].1;
        let h = m.h * 0.8;
        let w = h * size.x / size.y;
        let punch = arc(self.strike, STRIKE, 0.3);
        let grab = arc(self.grab, GRAB, 0.3);
        let point = arc(self.point, POINT, 0.2);
        let land = arc(self.land, LAND, 0.2);
        for side in [-1.0f32, 1.0] {
            let right = side > 0.0;
            // Where the picture's arm corner sits: `ix` in from the screen's side and `dy`
            // below its bottom (both in screen heights), its tilt and size.
            let mut ix = -0.02f32;
            let mut dy = 0.16f32;
            let mut roll = 0.0f32;
            let mut scale = 1.0f32;
            // At rest the back of your hand breathes (the filmed frames, slowly back and forth).
            let mut img = pingpong("rest", t + if right { 0.0 } else { 0.7 }, 4.0);
            // Walking: the hands swing in turn and bob with each step.
            let sw = (self.step + if right { 0.0 } else { std::f32::consts::PI }).sin();
            dy += self.walk * (sw * 0.022 + (self.step * 2.0).sin().abs() * 0.012);
            ix += self.walk * sw * 0.01;
            roll += self.walk * sw * 0.03;
            dy += (1.0 - self.walk) * (t * 1.6 + side).sin() * 0.004;
            // In the air: thrown up and open, then a dip as you land.
            dy -= self.air * 0.1;
            roll -= self.air * 0.08;
            if self.air > 0.5 {
                img = pic("pback", 1);
            }
            dy += land * 0.04;
            // Gliding: arms out wide, fingers spread.
            ix -= self.glide * 0.05;
            roll += self.glide * 0.25;
            if self.glide > 0.5 {
                img = pic("pback", 1);
            }
            // Calming a fear: both hands up, palms out towards it, trembling a little.
            if self.calm > 0.01 {
                ix += self.calm * 0.18 + (t * 23.0 + side).sin() * 0.002 * self.calm;
                dy -= self.calm * 0.16;
                roll -= self.calm * 0.1;
                if self.calm > 0.3 {
                    img = pic("pback", 0);
                }
            }
            // Striking: a fist driven in towards the middle, the other hand pulled back.
            if self.strike >= 0.0 {
                if right != self.strike_left {
                    ix += 0.3 * punch;
                    dy -= 0.14 * punch;
                    roll -= 0.25 * punch;
                    scale *= 1.0 - 0.22 * punch;
                    img = pic_at("fist", punch);
                } else {
                    dy += 0.05 * punch;
                    ix -= 0.03 * punch;
                }
            }
            // Taking or talking: the right hand reaches in and clenches, as filmed.
            if self.grab >= 0.0 && right {
                ix += 0.16 * grab;
                dy -= 0.1 * grab;
                img = once("clench", self.grab, 22.0);
            }
            // Shifting sides: the fingers fold down until the index points ahead.
            if self.point >= 0.0 && right {
                ix += 0.12 * point;
                dy -= 0.1 * point;
                img = once("point", self.point, 16.0);
            }
            if let Some((e, et)) = self.emote {
                if let Some(k) = e.hand(right, et) {
                    // Brought from where the hand was to the emote's place, and back at the end.
                    let up = e.up(et);
                    ix += (k.x - ix) * up;
                    dy += (0.16 - k.lift - dy) * up;
                    roll += (k.roll - roll) * up;
                    scale *= 1.0 + (k.scale - 1.0) * up;
                    if up > 0.25 {
                        img = k.pic;
                    }
                }
            }
            let (ww, hh) = (w * scale, h * scale);
            // The arm runs off the bottom of each picture: keep that edge (and its corners,
            // when the hand tilts) below the screen, so the arm never shows where it ends.
            dy = dy.max(0.03 + roll.sin().abs() * ww * 0.5 / m.h);
            // Coming in and out of view (looking at your palms, talking).
            dy += (1.0 - self.shown) * 0.9;
            let (id, _): (TextureId, Vec2) = tex[img];
            // The right hand's corner at the screen's bottom right; the left is its mirror.
            let cx = m.w - ix * m.h;
            let wrist_x = cx - ww * 0.5;
            let x = if right { wrist_x } else { m.w - wrist_x };
            let y = m.h + dy * m.h;
            let r = roll * if right { 1.0 } else { -1.0 };
            hand_quad(p, id, Pos2::new(x, y), ww, hh, r, !right, Color32::from_rgb(238, 232, 226));
        }
    }
}

/// A picture part way (0..1) through a clip.
fn pic_at(name: &str, k: f32) -> usize {
    let (s, n) = clip(name);
    s + ((k.clamp(0.0, 1.0) * (n - 1) as f32).round() as usize)
}

// ------------------------------------------------------------------ emotes

/// The hand emotes on the wheel. Wave, hello, thumbs up, point, wiggle, clench, rock on,
/// finger guns and the bird are James's own moves (from his video and photos); fist bump,
/// jazz hands and shrug are built from the same footage.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Emote {
    Wave,
    ThumbsUp,
    Point,
    Hello,
    Wiggle,
    Clench,
    RockOn,
    FingerGuns,
    TheBird,
    FistBump,
    JazzHands,
    Shrug,
}

/// Where one hand is during an emote: its picture; how far its arm corner is in from the
/// screen's side (`x`) and raised (`lift`), in screen heights; its tilt and size.
struct Place {
    pic: usize,
    x: f32,
    lift: f32,
    roll: f32,
    scale: f32,
}

fn place(pic: usize, x: f32, lift: f32, roll: f32, scale: f32) -> Place {
    Place { pic, x, lift, roll, scale }
}

impl Emote {
    /// Clockwise round the wheel from the top.
    pub const ALL: [Emote; 12] = [
        Emote::Wave,
        Emote::ThumbsUp,
        Emote::Point,
        Emote::Hello,
        Emote::Wiggle,
        Emote::Clench,
        Emote::RockOn,
        Emote::FingerGuns,
        Emote::TheBird,
        Emote::FistBump,
        Emote::JazzHands,
        Emote::Shrug,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Emote::Wave => "WAVE",
            Emote::ThumbsUp => "THUMBS UP",
            Emote::Point => "POINT",
            Emote::Hello => "HELLO",
            Emote::Wiggle => "WIGGLE",
            Emote::Clench => "CLENCH",
            Emote::RockOn => "ROCK ON",
            Emote::FingerGuns => "FINGER GUNS",
            Emote::TheBird => "THE BIRD",
            Emote::FistBump => "FIST BUMP",
            Emote::JazzHands => "JAZZ HANDS",
            Emote::Shrug => "SHRUG",
        }
    }

    pub fn parse(s: &str) -> Option<Emote> {
        let s = s.to_ascii_uppercase().replace(['_', '-'], " ");
        Emote::ALL.into_iter().find(|e| e.name() == s || format!("{:?}", e).to_ascii_uppercase() == s.replace(' ', ""))
    }

    /// The picture shown for it on the wheel.
    fn icon(self) -> usize {
        match self {
            Emote::Wave => pic("pback", 1),
            Emote::ThumbsUp => pic("thumb", 1),
            Emote::Point => pic("point", 10),
            Emote::Hello => pic("pback", 0),
            Emote::Wiggle => pic("wiggle", 10),
            Emote::Clench => pic("clench", 12),
            Emote::RockOn => pic("horns", 3),
            Emote::FingerGuns => pic("gun", 0),
            Emote::TheBird => pic("bird", 1),
            Emote::FistBump => pic("fist", 1),
            Emote::JazzHands => pic("wiggle", 3),
            Emote::Shrug => pic("palm", 1),
        }
    }

    pub fn secs(self) -> f32 {
        match self {
            Emote::Wave => 2.2,
            Emote::Wiggle => 2.6,
            Emote::Clench => 2.4,
            Emote::FingerGuns => 2.0,
            Emote::JazzHands => 2.0,
            _ => 1.7,
        }
    }

    /// 0..1: how far the hands are brought into the emote (in quickly, out at the end).
    fn up(self, t: f32) -> f32 {
        let a = (t / 0.16).min(1.0);
        let b = ((self.secs() - t) / 0.24).clamp(0.0, 1.0);
        let k = a.min(b);
        k * k * (3.0 - 2.0 * k)
    }

    /// Where the right (or left) hand is `t` seconds in, or None if that hand stays put.
    fn hand(self, right: bool, t: f32) -> Option<Place> {
        let tau = std::f32::consts::TAU;
        Some(match (self, right) {
            // The open hand up, palm out, the whole forearm swinging side to side.
            (Emote::Wave, true) => place(pic("pback", 1), 0.16, 0.16, 0.22 * (t * 9.0).sin(), 1.0),
            // The thumb photo, pumped up into view with a bounce.
            (Emote::ThumbsUp, true) => {
                let b = (-(t - 0.16).max(0.0) * 6.0).exp() * ((t - 0.16).max(0.0) * 20.0).sin();
                place(pic("thumb", 1), 0.26, 0.17 + 0.03 * b, -0.05, 1.0)
            }
            // The fingers fold away to the index (as filmed), then it jabs twice.
            (Emote::Point, true) => {
                let jab = ((t - 0.8).max(0.0) * 10.0).sin().max(0.0) * if t < 1.45 { 1.0 } else { 0.0 };
                place(once("point", t, 14.0), 0.16, 0.16 + 0.02 * jab, 0.0, 1.0 - 0.08 * jab)
            }
            // The hand held up, palm out: a plain hello.
            (Emote::Hello, true) => place(pic("pback", 0), 0.2, 0.17, 0.04 * (t * 5.0).sin(), 1.0),
            // Every finger going, straight from the video.
            (Emote::Wiggle, true) => place(looped("wiggle", t, 14.0), 0.12, 0.12, 0.0, 1.0),
            // Spread, claw, fist and back again, twice over.
            (Emote::Clench, _) => place(pingpong("clench", t + if right { 0.0 } else { 0.15 }, 20.0), 0.12, 0.13, 0.0, 1.0),
            // The horns go up, then nod to a beat.
            (Emote::RockOn, true) => {
                let beat = ((t * 3.5).fract() * std::f32::consts::PI).sin() * (t > 0.4) as i32 as f32;
                place(once("horns", t, 12.0), 0.14, 0.15 + 0.03 * beat, -0.06 * beat, 1.0)
            }
            // Both hands, finger guns, each firing in turn with a kick.
            (Emote::FingerGuns, _) => {
                let shot = ((t - 0.4 - if right { 0.0 } else { 0.35 }).rem_euclid(0.7)).min(0.7);
                let kick = (-shot * 10.0).exp() * (t > 0.4) as i32 as f32;
                place(pic("gun", 0), 0.18, 0.14 + 0.04 * kick, -0.25 * kick, 1.0)
            }
            (Emote::TheBird, true) => place(pingpong("bird", t, 5.0), 0.2, 0.16, 0.03 * (t * 4.0).sin(), 1.0),
            // A fist pushed out to the middle to bump.
            (Emote::FistBump, true) => {
                let push = arc(t, self.secs(), 0.45);
                place(pic("fist", 1), 0.2 + 0.18 * push, 0.12 + 0.05 * push, -0.2 * push, 1.0 - 0.25 * push)
            }
            // Both hands up, fingers going, shaking.
            (Emote::JazzHands, _) => {
                let shake = (t * 30.0 + if right { 0.0 } else { 1.5 }).sin();
                place(looped("wiggle", t + if right { 0.0 } else { 0.4 }, 24.0), 0.16 + 0.012 * shake, 0.17, 0.05 * shake, 1.0)
            }
            // Both palms up and out, tipped apart, a bob of the shoulders.
            (Emote::Shrug, _) => {
                let bob = (t / self.secs() * tau).sin().max(0.0);
                place(pic("palm", 1), 0.08, 0.12 + 0.04 * bob, 0.35, 0.95)
            }
            _ => return None,
        })
    }
}

/// The hand wheel: hold V (or the d-pad's right) and move the mouse or a stick towards an
/// emote, then let go to play it.
#[derive(Default)]
pub struct Wheel {
    /// Open, and how far it has faded in (0..1).
    pub open: bool,
    fade: f32,
    /// Where the pointer is on the wheel (unit circle and a little past it).
    aim: dust_engine::glam::Vec2,
    /// The emote picked last, so a quick tap plays it again.
    pub last: Option<Emote>,
}

impl Wheel {
    pub fn new() -> Self {
        Wheel::default()
    }

    /// The emote under the pointer, if it is far enough from the middle.
    pub fn chosen(&self) -> Option<Emote> {
        if self.aim.length() < 0.35 {
            return None;
        }
        // Clockwise from the top, screen y down.
        let a = self.aim.x.atan2(-self.aim.y).rem_euclid(std::f32::consts::TAU);
        let n = Emote::ALL.len();
        let i = ((a / std::f32::consts::TAU * n as f32) + 0.5) as usize % n;
        Some(Emote::ALL[i])
    }

    /// Held this frame or not; `mouse` is the pointer's movement in pixels and `stick` a
    /// stick's position. Returns the emote to play when the wheel is let go.
    pub fn step(&mut self, held: bool, mouse: (i32, i32), stick: (f32, f32), dt: f32) -> Option<Emote> {
        ease(&mut self.fade, held as i32 as f32, 16.0, dt);
        if held {
            if !self.open {
                self.open = true;
                self.aim = dust_engine::glam::Vec2::ZERO;
            }
            self.aim += dust_engine::glam::Vec2::new(mouse.0 as f32, mouse.1 as f32) / 140.0;
            let st = dust_engine::glam::Vec2::new(stick.0, stick.1);
            if st.length() > 0.4 {
                self.aim = st.normalize();
            }
            if self.aim.length() > 1.0 {
                self.aim = self.aim.normalize();
            }
            return None;
        }
        if !self.open {
            return None;
        }
        self.open = false;
        let pick = self.chosen().or(self.last);
        if pick.is_some() {
            self.last = pick;
        }
        pick
    }

    /// Hold the wheel open pointing at `e` (debug, for screenshots).
    pub fn hold_at(&mut self, e: Emote) {
        let i = Emote::ALL.iter().position(|x| *x == e).unwrap_or(0) as f32;
        let a = i / Emote::ALL.len() as f32 * std::f32::consts::TAU;
        self.open = true;
        self.fade = 1.0;
        self.aim = dust_engine::glam::Vec2::new(a.sin(), -a.cos());
    }

    pub fn draw(&self, p: &Painter, m: &Metrics) {
        if self.fade < 0.02 {
            return;
        }
        use crate::ui::text;
        use dust_engine::ui::egui::{Align2, Stroke};
        let k = self.fade;
        let fa = |c: Color32, a: f32| Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (c.a() as f32 * a * k) as u8);
        let u = m.u;
        let c = Pos2::new(m.w * 0.5, m.h * 0.5);
        let r_out = 250.0 * u * (0.9 + 0.1 * k);
        let r_in = 70.0 * u;
        let n = Emote::ALL.len();
        let pick = self.chosen();
        let paper = Color32::from_rgb(240, 234, 220);
        let shade = Color32::from_rgba_unmultiplied(10, 8, 20, 228);
        let clay = Color32::from_rgb(232, 128, 84);
        // A dark ring with one slice per emote.
        let tex = pics(p);
        let size = tex[0].1;
        let mut labels = Vec::new();
        for (i, e) in Emote::ALL.into_iter().enumerate() {
            let a0 = (i as f32 - 0.5) / n as f32 * std::f32::consts::TAU;
            let a1 = (i as f32 + 0.5) / n as f32 * std::f32::consts::TAU;
            let on = pick == Some(e);
            let steps = 10;
            let mut pts = Vec::new();
            let gap = 0.012;
            for s in 0..=steps {
                let a = a0 + gap + (a1 - a0 - 2.0 * gap) * s as f32 / steps as f32;
                pts.push(c + Vec2::new(a.sin(), -a.cos()) * r_out);
            }
            for s in (0..=steps).rev() {
                let a = a0 + gap + (a1 - a0 - 2.0 * gap) * s as f32 / steps as f32;
                pts.push(c + Vec2::new(a.sin(), -a.cos()) * r_in);
            }
            let fill = if on { Color32::from_rgba_unmultiplied(70, 30, 30, 225) } else { shade };
            // egui fills convex shapes only: draw each slice as thin quads.
            for s in 0..steps {
                let q = vec![pts[s], pts[s + 1], pts[2 * steps + 1 - s - 1], pts[2 * steps + 1 - s]];
                p.add(dust_engine::ui::egui::Shape::convex_polygon(q, fa(fill, 1.0), Stroke::NONE));
            }
            let stroke = if on { Stroke::new(2.5 * u, fa(clay, 1.0)) } else { Stroke::new(1.0 * u, fa(paper, 0.25)) };
            p.add(dust_engine::ui::egui::Shape::closed_line(pts, stroke));
            // The clay hand itself, and its name under it.
            let am = (i as f32) / n as f32 * std::f32::consts::TAU;
            let mid = c + Vec2::new(am.sin(), -am.cos()) * (r_in + r_out) * 0.5;
            let ih = 96.0 * u * if on { 1.12 } else { 1.0 };
            let iw = ih * size.x / size.y;
            let tint = if on { Color32::WHITE } else { Color32::from_gray(200) };
            // The pictures have the hand to the right of the arm: nudge it back to the middle.
            hand_quad(p, tex[e.icon()].0, mid + Vec2::new(-iw * 0.12, ih * 0.42), iw, ih, 0.0, false, fa(tint, 1.0));
            labels.push((mid + Vec2::new(0.0, ih * 0.42 + 2.0 * u), e.name(), on));
        }
        // The names last, on a dark backing, so no hand covers them.
        for (at, name, on) in labels {
            let r = text(p, at, Align2::CENTER_TOP, name, 11.0 * u, Color32::TRANSPARENT);
            p.rect_filled(r.expand(3.0 * u), 3.0 * u, fa(Color32::from_rgba_unmultiplied(10, 8, 20, 200), 1.0));
            text(p, at, Align2::CENTER_TOP, name, 11.0 * u, fa(if on { clay } else { paper }, if on { 1.0 } else { 0.85 }));
        }
        // The middle: what letting go will do.
        p.circle_filled(c, r_in - 6.0 * u, fa(shade, 1.0));
        let (title, sub) = match pick {
            Some(e) => (e.name(), "let go to play"),
            None => ("HANDS", "move to pick"),
        };
        text(p, c - Vec2::new(0.0, 6.0 * u), Align2::CENTER_BOTTOM, title, 15.0 * u, fa(paper, 1.0));
        text(p, c + Vec2::new(0.0, 2.0 * u), Align2::CENTER_TOP, sub, 10.0 * u, fa(paper, 0.6));
        // The pointer.
        let dot = c + Vec2::new(self.aim.x, self.aim.y) * (r_in - 14.0 * u);
        p.circle_filled(dot, 4.0 * u, fa(clay, 1.0));
    }
}

/// Debug: the wheel held and moved towards each emote in turn, then let go (frames at 30 fps
/// from `start`). Returns whether V is held and the mouse movement this frame.
pub fn demo_wheel(frame: u32, start: u32) -> (bool, (i32, i32)) {
    const PICK: u32 = 26;
    let mut f0 = start;
    for (i, e) in Emote::ALL.into_iter().enumerate() {
        let len = PICK + (e.secs() * 30.0) as u32 + 12;
        if frame >= f0 && frame < f0 + len {
            let lf = frame - f0;
            let a = i as f32 / Emote::ALL.len() as f32 * std::f32::consts::TAU;
            let mv = if (6..16).contains(&lf) { ((a.sin() * 17.0) as i32, (-a.cos() * 17.0) as i32) } else { (0, 0) };
            return (lf < PICK, mv);
        }
        f0 += len;
    }
    (false, (0, 0))
}

/// Debug: DREAMSCAPE_HANDS_DEMO=1 plays every gesture in turn (frame numbers at 30 fps),
/// for recording the hands with DREAMSCAPE_REC.
pub fn demo_input(frame: u32, view: dust_engine::glam::Vec2) -> Input {
    let f = frame;
    let walk = (20..45).contains(&f) || (330..350).contains(&f);
    Input {
        mv: if walk { dust_engine::glam::Vec2::new(view.x, -view.y) * 0.8 } else { dust_engine::glam::Vec2::ZERO },
        view,
        jump: f == 95,
        strike: f == 150 || f == 168 || f == 186,
        talk: f == 225,
        calm: (265..325).contains(&f),
        hands: f == 440,
        ..Input::default()
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_picks_the_slice_under_the_pointer() {
        for e in Emote::ALL {
            let mut w = Wheel::new();
            w.hold_at(e);
            assert_eq!(w.chosen(), Some(e));
            assert_eq!(w.step(false, (0, 0), (0.0, 0.0), 0.016), Some(e));
            // A quick tap without moving plays it again.
            w.step(true, (0, 0), (0.0, 0.0), 0.016);
            assert_eq!(w.step(false, (0, 0), (0.0, 0.0), 0.016), Some(e));
        }
        let mut w = Wheel::new();
        w.step(true, (3, -2), (0.0, 0.0), 0.016);
        assert_eq!(w.step(false, (0, 0), (0.0, 0.0), 0.016), None, "a pointer near the middle picks nothing");
    }

    #[test]
    fn emote_names_parse_and_every_picture_exists() {
        for (name, s, n) in CLIPS {
            assert!(s + n <= PICS.len(), "{name}");
        }
        for name in ["rest", "pback", "clench", "wiggle", "horns", "point", "fist", "gun", "bird", "palm", "thumb", "six"] {
            assert!(CLIPS.iter().any(|c| c.0 == name), "clip {name} is missing");
        }
        for e in Emote::ALL {
            assert_eq!(Emote::parse(e.name()), Some(e));
            assert!(e.icon() < PICS.len());
            let mut t = 0.0;
            while t < e.secs() {
                for right in [false, true] {
                    if let Some(p) = e.hand(right, t) {
                        assert!(p.pic < PICS.len(), "{e:?} at {t}");
                    }
                }
                t += 1.0 / 60.0;
            }
        }
        assert_eq!(Emote::parse("thumbs_up"), Some(Emote::ThumbsUp));
        assert_eq!(Emote::parse("the bird"), Some(Emote::TheBird));
    }
}
