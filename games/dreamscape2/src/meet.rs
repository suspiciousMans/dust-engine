//! The other dreamers, met inside the dreams they own.
//!
//! A person stands somewhere that suits their weight, looking like their job
//! and how they carry it. Talking opens a short conversation (the engine's
//! dialogue runner, the same one the shadow uses) whose words follow how much
//! of their arc you have read: guarded at first, then warmer, and at the end
//! a goodbye. Each meeting may carry a small favour, an errand built in
//! `quests.rs`; doing it reveals their next note on the spot.
//!
//! Pure logic. The sim holds the figure, the flow runs the talk, scene.rs and
//! ui.rs draw them.

use crate::dream::*;
use crate::lore::{Dreamer, Lore, Weight};
use crate::rng::Rng;
use dust_engine::dialogue::{Choice, Flags, Scene, Story};

// ------------------------------------------------------------ how far along they are

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// None of their notes read: polite, closed.
    Guarded,
    /// One or two: they let a little through.
    Warming,
    /// Three or four: they say the true thing.
    Open,
    /// Five: nearly there.
    Nearly,
    /// All six: they say goodbye.
    Goodbye,
}

pub fn stage(notes: u32) -> Stage {
    match notes {
        0 => Stage::Guarded,
        1 | 2 => Stage::Warming,
        3 | 4 => Stage::Open,
        5 => Stage::Nearly,
        _ => Stage::Goodbye,
    }
}

impl Stage {
    /// The least notes read for this stage.
    pub fn min_notes(self) -> i32 {
        match self {
            Stage::Guarded => 0,
            Stage::Warming => 1,
            Stage::Open => 3,
            Stage::Nearly => 5,
            Stage::Goodbye => 6,
        }
    }
    fn at(self) -> usize {
        match self {
            Stage::Guarded => 0,
            Stage::Warming => 1,
            Stage::Open => 2,
            Stage::Nearly | Stage::Goodbye => 3,
        }
    }
}

const STAGES: [Stage; 5] = [Stage::Goodbye, Stage::Nearly, Stage::Open, Stage::Warming, Stage::Guarded];

// ------------------------------------------------------------ who appears

/// The dreamer whose dream this is, if it is one of the other eight and they
/// still have something to say (a goodbye said means they do not come again).
pub fn dreamer_here(l: &Lore, dream_seed: u64) -> Option<u32> {
    if l.save_seed == 0 {
        return None;
    }
    let id = crate::lore::owner(l.save_seed, dream_seed);
    (id != 0 && !l.farewell.contains(&id)).then_some(id)
}

/// Where the favour asks you to go.
fn near_any(c: Pos, list: &[Pos], r: i32) -> bool {
    list.iter().any(|t| (t.0 as i32 - c.0 as i32).abs() <= r && (t.1 as i32 - c.1 as i32).abs() <= r)
}

/// Somewhere meaningful to stand, by weight: grief sits where the dream
/// gathers, burnout by the way out, anxiety by the way in, loneliness as far
/// off as can be, guilt in a corner, insomnia by a lantern, heartbreak where
/// two ways meet, pressure in the middle of everything. Always reachable floor
/// of the dream itself, clear of its other business.
pub fn place(d: &Dream, w: Weight, seed: u64, avoid: &[Pos]) -> Option<Pos> {
    let from_start = d.grid.dists(d.start);
    let from_portal = d.grid.dists(d.portal);
    let wd = d.grid.w;
    let mut bad: Vec<Pos> = vec![d.start, d.portal, d.shard];
    bad.extend(d.exits.iter().map(|e| e.pos));
    bad.extend(d.pieces.iter().copied());
    bad.extend(d.caches.iter().copied());
    bad.extend(d.tokens.iter().copied());
    bad.extend(avoid.iter().copied());
    let anchors: Vec<Pos> = d.hub.into_iter().chain(d.districts.iter().map(|x| x.anchor)).collect();
    let mid = (wd as i32 / 2, d.grid.h as i32 / 2);
    let mut rng = Rng::new(seed ^ 0x3EE7_0000 ^ w as u64);
    let mut best: Option<(i32, Pos)> = None;
    for i in 0..from_start.len() {
        let p = (i % wd, i / wd);
        let ds = from_start[i];
        if ds < 14 || !d.grid.floor(p.0 as i32, p.1 as i32) || !open_cell(&d.grid, p) || near_any(p, &bad, 3) {
            continue;
        }
        let dist_to = |list: &[Pos]| list.iter().map(|a| (a.0 as i32 - p.0 as i32).abs() + (a.1 as i32 - p.1 as i32).abs()).min().unwrap_or(40);
        let walls = || -> i32 {
            let mut n = 0;
            for dz in -1i32..=1 {
                for dx in -1i32..=1 {
                    if d.grid.floor(p.0 as i32 + dx, p.1 as i32 + dz) {
                        n += 1;
                    }
                }
            }
            n
        };
        let jitter = rng.below(5) as i32;
        let score = match w {
            Weight::Grief | Weight::Heartbreak => dist_to(&anchors) * 3 + jitter,
            Weight::Burnout => from_portal[i].max(0) * 3 + jitter,
            Weight::Anxiety => ds * 3 + jitter,
            Weight::Loneliness => -ds * 3 + jitter,
            Weight::Guilt => walls() * 12 + jitter,
            Weight::Insomnia => dist_to(&if d.lanterns.is_empty() { anchors.clone() } else { d.lanterns.clone() }) * 3 + jitter,
            Weight::Pressure => ((p.0 as i32 - mid.0).abs() + (p.1 as i32 - mid.1).abs()) * 3 + jitter,
        };
        if best.map_or(true, |b| score < b.0) {
            best = Some((score, p));
        }
    }
    best.map(|b| b.1)
}

// ------------------------------------------------------------ how they look

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prop {
    Lantern,
    Book,
    Tray,
    Tool,
    Flowers,
    Satchel,
    Headset,
    Clipboard,
    Bucket,
    Instrument,
    Brush,
}

pub fn prop_of(job: &str) -> Prop {
    match job {
        "night guard" | "nurse" | "paramedic" => Prop::Lantern,
        "teacher" | "librarian" | "student" | "translator" => Prop::Book,
        "line cook" | "barista" => Prop::Tray,
        "engineer" | "carpenter" | "lab tech" => Prop::Tool,
        "florist" | "vet" => Prop::Flowers,
        "bus driver" | "delivery rider" | "warehouse picker" => Prop::Satchel,
        "call-centre agent" => Prop::Headset,
        "accountant" | "pharmacist" | "social worker" => Prop::Clipboard,
        "cleaner" => Prop::Bucket,
        "musician" => Prop::Instrument,
        _ => Prop::Brush,
    }
}

/// How the figure is built and coloured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// The cloth.
    pub body: [f32; 3],
    /// The soft glow round them.
    pub glow: [f32; 3],
    pub prop: Prop,
    /// Height of the robe, and its width.
    pub height: f32,
    pub width: f32,
    /// How far they bend forward (shoulders carry it).
    pub stoop: f32,
    /// A tremor, for those who cannot be still.
    pub tremor: f32,
}

pub fn look(d: &Dreamer) -> Look {
    let (body, glow, height, width, stoop, tremor) = match d.weight {
        Weight::Grief => ([0.42, 0.5, 0.7], [0.7, 0.82, 1.0], 2.2, 1.0, 0.18, 0.0),
        Weight::Burnout => ([0.56, 0.38, 0.3], [1.0, 0.6, 0.3], 2.3, 1.05, 0.12, 0.0),
        Weight::Anxiety => ([0.74, 0.7, 0.48], [1.0, 0.95, 0.6], 2.6, 0.8, 0.0, 1.0),
        Weight::Loneliness => ([0.33, 0.55, 0.62], [0.6, 0.95, 1.0], 2.0, 0.9, 0.05, 0.0),
        Weight::Guilt => ([0.48, 0.38, 0.6], [0.8, 0.62, 1.0], 2.2, 1.0, 0.3, 0.0),
        Weight::Insomnia => ([0.24, 0.27, 0.55], [0.8, 0.85, 1.0], 2.4, 0.95, 0.0, 0.0),
        Weight::Heartbreak => ([0.68, 0.4, 0.5], [1.0, 0.55, 0.68], 2.3, 0.95, 0.1, 0.0),
        Weight::Pressure => ([0.54, 0.56, 0.62], [1.0, 0.85, 0.5], 2.5, 1.25, 0.0, 0.0),
    };
    Look { body, glow, prop: prop_of(d.job), height, width, stoop, tremor }
}

// ------------------------------------------------------------ the figure in a dream

/// A dreamer standing in a dream.
#[derive(Clone, Debug)]
pub struct Figure {
    pub id: u32,
    pub name: String,
    pub look: Look,
    pub pos: dust_engine::glam::Vec3,
    pub cell: Pos,
    pub face: f32,
    /// Index in the sim's givers (their favour hangs on it).
    pub giver: usize,
    /// Spoken with in this dream.
    pub talked: bool,
    /// Going: 1 .. 0 as they leave after a goodbye.
    pub fade: f32,
    pub leaving: bool,
}

impl Figure {
    pub fn visible(&self) -> bool {
        self.fade > 0.0
    }
}

// ------------------------------------------------------------ what they say

/// Where their favour stands, with the words that go with it.
#[derive(Clone, Debug, PartialEq)]
pub enum Fav {
    /// Nothing to ask (or already done).
    None,
    /// Not asked yet: the ask.
    Offer(String),
    /// Under way: the reminder.
    Open(String),
    /// Done, back to them: their thanks.
    Ready(String),
}

fn opener(stage: Stage, met_before: bool, id: u32) -> [&'static str; 2] {
    let k = (id % 2) as usize;
    match (stage, met_before) {
        (Stage::Guarded, false) => [["Oh. I didn't hear you come up.", "Hello. Sorry. I was somewhere else."][k], "It's all right, I'm just standing here."],
        (Stage::Guarded, true) => [["You came back.", "Oh. Hello again."][k], "I'm still here. Not much has changed."],
        (Stage::Warming, _) => [["Oh, it's you.", "Hello again."][k], "I'm glad it's you, actually."],
        (Stage::Open, _) => [["There you are.", "I hoped you'd come by."][k], "Come and stand here. The view's the same as always."],
        (Stage::Nearly | Stage::Goodbye, _) => [["There you are.", "Hello, you."][k], "I've been looking forward to this."],
    }
}

/// What they say once they have started, by weight and stage. `{p}` their
/// person, `{rel}` who that is, `{place}`, `{job}`.
#[rustfmt::skip]
fn says(w: Weight, s: Stage) -> [&'static str; 2] {
    let i = s.at();
    match w {
        Weight::Grief => [
            ["I come here when it's quiet. It's usually quiet.", "Don't mind me. I'm not ready to go back yet."],
            ["There's someone I keep almost calling. The number's still in my phone.", "{p}. My {rel}. Sorry, I don't usually say the name out loud."],
            ["It's quieter now, not easier. People keep saying easier.", "{p} would have liked you. They liked anyone who could sit still."],
            ["I told someone about {p} the other day. My voice went and they just waited.", "I think I can keep my {rel} and keep walking. Both."],
        ][i],
        Weight::Burnout => [
            ["Sorry, can't stop. There's a thing I have to finish. There's always a thing.", "You wouldn't know what time it is? No. Never mind."],
            ["I answer messages in my sleep, apparently. Even here.", "{p}'s birthday went by. I remembered the deadline instead."],
            ["A doctor asked when I last rested. I laughed. She didn't.", "I'm a {job}. I keep thinking that's the whole sentence."],
            ["I took a whole day off. The world was still there. It was a bit embarrassing.", "I'm not all of what I do. I'm trying that on."],
        ][i],
        Weight::Anxiety => [
            ["Oh! No, it's fine. I'm fine. Were you looking for me?", "I like to know where the exits are. Habit."],
            ["I rehearse everything. Ordering coffee. Saying goodbye. It never goes how I practised.", "I cancelled on {p} again. I said it was the weather."],
            ["There's a breathing thing. In for four, out for six. It doesn't fix it. It makes it smaller.", "{p} told me I don't have to explain. I explained anyway. They listened anyway."],
            ["The fear still comes. I'm learning it doesn't get to drive.", "I went to {place} last week. I stayed ten whole minutes. That's a record."],
        ][i],
        Weight::Loneliness => [
            ["Oh, hello. Sorry. It's been a while since someone stopped.", "You don't have to stay. People usually don't."],
            ["I talked to the cashier at {place} for ten minutes. She probably thought I was strange.", "I put two glasses out last night. By habit. For no one."],
            ["I wrote to {p} and didn't send it. Then I wrote it again.", "Funny. Standing here with you is the most I've talked all week."],
            ["I sent it. {p} answered in four minutes. Four minutes.", "I'm going to that thing at {place}. I won't say much. I'll go anyway."],
        ][i],
        Weight::Guilt => [
            ["Oh, hi. You don't have to be nice to me. I mean it.", "Everything's fine. I'm just thinking about something I said."],
            ["I said something to {p}, my {rel}. I can't take it back. I go over it at night.", "I crossed the road at {place} last week. As if the building remembers."],
            ["I tried to write an apology and every sentence sounded like an excuse.", "{p} hasn't said it's fine. I keep waiting for them to."],
            ["I said sorry out loud. It wasn't perfect. {p} said thank you for saying it.", "I can carry what I did. I'm working on not letting it carry me."],
        ][i],
        Weight::Insomnia => [
            ["Don't mind me. I'm not sleeping. I'm just standing very still.", "It's always about three in the morning here. Is it where you are?"],
            ["The ceiling has a crack shaped like {place}. We know each other well.", "{p} says I talk in my sleep, on the nights I get any. Mostly I say 'wait'."],
            ["I nodded off at work. I'm a {job}, we can't do that. I've never been so embarrassed or so rested.", "Counting backwards doesn't work. I reach the bottom and start again."],
            ["No screens after ten. Window open. Six hours last night. It felt like a miracle.", "Maybe sleep isn't something you win. Maybe you let it happen."],
        ][i],
        Weight::Heartbreak => [
            ["Hi. Sorry, I was somewhere else.", "I walk the same few streets. It helps, or it doesn't. I haven't decided."],
            ["There's a jacket on a hook that I keep walking around.", "A song came on at {place} and I left my basket in the aisle."],
            ["I've rewritten our last conversation a hundred ways. It ends the same in every one.", "{p} isn't coming back. Part of me knows, and keeps the porch light on anyway."],
            ["I laughed today and didn't immediately want to tell {p}.", "It was real and it's over. I'm letting both be true."],
        ][i],
        Weight::Pressure => [
            ["Oh, hello. Yes, I'm fine, I've got it all in hand.", "Everyone says I'm the reliable one. It's a good thing to be."],
            ["{p} asked what I want. I told them what I'm supposed to want.", "I made a list of everything I owe people. I ran out of paper."],
            ["I came second. It felt like last. That can't be normal.", "I'm a {job}. I'm supposed to be good at this. I'm tired of being good at this."],
            ["I told {p} I'm tired of being the reliable one. They said I'm allowed to be tired.", "I'm trying to believe I don't have to earn rest."],
        ][i],
    }
}

/// Their goodbye, once every note is read.
#[rustfmt::skip]
fn goodbye(w: Weight) -> [&'static str; 3] {
    match w {
        Weight::Grief => ["I kept the thing {p} loved. It doesn't only hurt to look at now.", "Thank you for sitting with me. I think I'll go home and make some tea.", "Say the names of the people you miss, out loud. It helps more than I expected."],
        Weight::Burnout => ["I'm going home. Properly. No laptop.", "Thanks for stopping. I'd have kept running right past you.", "Rest when you can. It's allowed."],
        Weight::Anxiety => ["I'm going to try the door I haven't mapped the exits for.", "Thank you for not making me explain. It meant a lot.", "If it gets loud, breathe out longer than you breathe in. That's all I know."],
        Weight::Loneliness => ["I've got somewhere to be on Thursday. With people. I know. Me.", "Thanks for stopping. You didn't have to.", "Send the message. Whichever one it is. They'll answer."],
        Weight::Guilt => ["{p} and I are having tea at {place}. I'm going to say it properly.", "Thank you. You listened and didn't make it smaller or bigger.", "Be as kind to yourself as you'd be to me. I'm trying it. It's strange."],
        Weight::Insomnia => ["I think I'm going to sleep. Properly. I can feel it coming.", "Thanks for keeping watch. I didn't know I needed someone to.", "Leave a light on if you like. You don't have to."],
        Weight::Heartbreak => ["I'm putting the jacket in a bag for {p}. Not today. But the bag's out.", "Thank you for being here and not trying to fix it.", "Goodbye. I mean it kindly."],
        Weight::Pressure => ["I'm going to leave the list on the table and go for a walk.", "Thanks for helping when I didn't ask. I'm not great at asking.", "You're allowed to be unfinished. I read that somewhere. I believe it, a little."],
    }
}

/// Replies by stage: how they answer "are you all right?", "can I sit with
/// you?", "i'll leave you", and the two things you can say about the weight.
const ASK: [&str; 4] = ["I'm fine. Really. Thanks.", "Honestly? I'm not sure. But it's kind of you to ask.", "Better than I was. Not as well as I'd like.", "Getting there. Properly, this time."];
const SIT: [&str; 4] = ["...If you like. I won't be much company.", "Please. It's nicer than being on my own.", "I'd like that.", "Of course. I was hoping you'd stay."];
const LEAVE: [&str; 4] = ["That's fine. Thank you for stopping.", "All right. Come back, if you like.", "Go on. I'll be here.", "Go well. I'll see you."];
const HEARD: [&str; 4] = ["That's one word for it. Thank you.", "Yes. It is. Thanks for not rushing to fix it.", "It is. It helps to say it to someone who doesn't flinch.", "It was. It's lighter now."];
const STAY: [&str; 4] = ["Maybe. I don't really know you yet.", "I'm starting to think so. Slowly.", "I'm learning that. Slowly.", "I know. I'm finally starting to believe it."];
const AGAIN: [&str; 2] = ["Take your time. I'll be here.", "No hurry. I'm not going anywhere."];

fn fill(t: &str, d: &Dreamer) -> String {
    t.replace("{p}", &d.person).replace("{rel}", d.relation).replace("{place}", d.place).replace("{job}", d.job)
}

fn sp(who: &str, t: &str) -> (String, String) {
    (who.to_string(), t.to_string())
}

fn you(t: &str) -> (String, String) {
    ("YOU".to_string(), t.to_string())
}

fn say(who: &str, set: &[(&str, i32)], text: &str, reply: &[String]) -> Choice {
    Choice { text: text.to_string(), set: set.iter().map(|(k, v)| (k.to_string(), *v)).collect(), reply: reply.iter().map(|r| sp(who, r)).collect() }
}

fn scene(id: &str, when: &str, requires: &[(&str, i32)], lines: Vec<(String, String)>, choices: Vec<Choice>) -> Scene {
    Scene { id: id.to_string(), when: when.to_string(), requires: requires.iter().map(|(k, v)| (k.to_string(), *v)).collect(), lines, choices }
}

pub const BEATS_FULL: [&str; 3] = ["greet", "body", "favour"];
pub const BEATS_BYE: [&str; 2] = ["greet", "bye"];
pub const BEATS_AGAIN: [&str; 2] = ["again", "favour"];

/// The beats this talk goes through, in order.
pub fn beats(notes: u32, again: bool) -> &'static [&'static str] {
    if stage(notes) == Stage::Goodbye {
        &BEATS_BYE
    } else if again {
        &BEATS_AGAIN
    } else {
        &BEATS_FULL
    }
}

/// The flags the talk tests: how many of their notes you have read.
pub fn flags(notes: u32) -> Flags {
    let mut f = Flags::default();
    f.set("notes", notes as i32);
    f
}

/// The talk, written from who they are, how much you have read, and where
/// their favour stands. The scene for each beat is picked by `notes`.
pub fn story(d: &Dreamer, met_before: bool, fav: &Fav) -> Story {
    let who = d.name.to_uppercase();
    let who = who.as_str();
    let mut scenes = vec![];
    for &s in &STAGES {
        let i = s.at();
        let min = s.min_notes();
        let tag = |b: &str| format!("{b}_{min}");
        let op = opener(s, met_before, d.id);
        let greet_lines = vec![sp(who, op[0]), sp(who, op[1])];
        let greet_choices = vec![
            say(who, &[("ask", 1)], "Are you all right?", &[ASK[i].to_string()]),
            say(who, &[("sit", 1)], "Can I stay a minute?", &[SIT[i].to_string()]),
            say(who, &[("leave", 1)], "I'll leave you to it.", &[LEAVE[i].to_string()]),
        ];
        if s == Stage::Goodbye {
            scenes.push(scene(&tag("greet"), "greet", &[("notes", min)], greet_lines, vec![say(who, &[("sit", 1)], "Hello.", &[SIT[i].to_string()])]));
            let g = goodbye(d.weight);
            let lines = g.iter().map(|l| sp(who, &fill(l, d))).collect();
            scenes.push(scene(&tag("bye"), "bye", &[("notes", min)], lines, vec![say(who, &[("bye", 1)], "Thank you. Take care.", &["You too. Really.".to_string()]), say(who, &[("bye", 1)], "I'm glad I met you.", &["So am I.".to_string()])]));
            continue;
        }
        scenes.push(scene(&tag("greet"), "greet", &[("notes", min)], greet_lines, greet_choices));
        let body: Vec<(String, String)> = says(d.weight, s).iter().map(|l| sp(who, &fill(l, d))).collect();
        scenes.push(scene(
            &tag("body"),
            "body",
            &[("notes", min)],
            body,
            vec![say(who, &[("heard", 1)], "That sounds heavy.", &[HEARD[i].to_string()]), say(who, &[("stay", 1)], "You don't have to carry it by yourself.", &[STAY[i].to_string()])],
        ));
        scenes.push(scene(&tag("again"), "again", &[("notes", min)], vec![sp(who, AGAIN[(d.id % 2) as usize])], vec![]));
    }
    // Their favour, in their own words (not tied to a stage).
    match fav {
        Fav::None => {}
        Fav::Offer(ask) => {
            scenes.push(scene(
                "favour_offer",
                "favour",
                &[],
                vec![sp(who, "Can I ask you something small?"), sp(who, ask)],
                vec![
                    say(who, &[("accept", 1)], "Of course. I'll do it.", &["Thank you. No rush, honestly.".to_string()]),
                    say(who, &[("later", 1)], "Not just now.", &["That's all right. It'll keep.".to_string()]),
                ],
            ));
        }
        Fav::Open(nudge) => {
            scenes.push(scene("favour_open", "favour", &[], vec![sp(who, nudge)], vec![]));
        }
        Fav::Ready(thanks) => {
            let tail = format!("{}, I mean it.", ["Thank you", "Thank you again"][(d.id % 2) as usize]);
            scenes.push(scene("favour_done", "favour", &[], vec![sp(who, thanks), sp(who, &tail)], vec![]));
        }
    }
    let _ = you;
    Story { scenes, endings: vec![] }
}

/// Scene index for a beat, for these flags.
pub fn scene_for(story: &Story, beat: &str, flags: &Flags) -> Option<usize> {
    story.find_scene(beat, flags, &[], |_| true)
}

/// Every line they could say for a stage (tests).
#[cfg(test)]
pub fn all_lines(d: &Dreamer, s: Stage) -> Vec<String> {
    let st = story(d, false, &Fav::None);
    let fl = flags(s.min_notes() as u32);
    let mut out = vec![];
    for b in ["greet", "body", "bye"] {
        if let Some(i) = scene_for(&st, b, &fl) {
            out.extend(st.scenes[i].lines.iter().map(|l| l.1.clone()));
        }
    }
    out
}

// ------------------------------------------------------------ a companion, walking beside you

/// A collected dreamer who rides along, seen briefly at the start of a dream.
#[derive(Clone, Debug)]
pub struct Walker {
    pub id: u32,
    pub look: Look,
    pub pos: dust_engine::glam::Vec3,
    pub face: f32,
    pub t: f32,
}

/// How long they walk with you.
pub const WALK_SECS: f32 = 11.0;

impl Walker {
    pub fn new(d: &Dreamer, start: dust_engine::glam::Vec3) -> Walker {
        Walker { id: d.id, look: look(d), pos: start, face: 0.0, t: 0.0 }
    }

    /// Opacity: they come in gently and go out the same way.
    pub fn alpha(&self) -> f32 {
        (self.t / 1.5).min(1.0) * ((WALK_SECS - self.t) / 2.5).clamp(0.0, 1.0)
    }

    pub fn done(&self) -> bool {
        self.t >= WALK_SECS
    }

    /// Keep a step behind and to the side of you, on floor.
    pub fn update(&mut self, dt: f32, me: dust_engine::glam::Vec3, dir: dust_engine::glam::Vec2, g: &Grid) {
        use dust_engine::glam::Vec3;
        self.t += dt;
        let d = dir.normalize_or_zero();
        let d = if d == dust_engine::glam::Vec2::ZERO { dust_engine::glam::Vec2::new(0.0, -1.0) } else { d };
        let side = dust_engine::glam::Vec2::new(-d.y, d.x);
        let want = me - Vec3::new(d.x, 0.0, d.y) * 1.2 + Vec3::new(side.x, 0.0, side.y) * 1.7;
        let (cx, cz) = (((want.x / CELL).floor()) as i32, ((want.z / CELL).floor()) as i32);
        let want = if g.floor(cx, cz) { want } else { me - Vec3::new(d.x, 0.0, d.y) * 0.9 };
        let k = 1.0 - (-dt * 3.0).exp();
        let to = want - self.pos;
        self.pos += Vec3::new(to.x, 0.0, to.z) * k;
        let look = me - self.pos;
        if look.x.abs() + look.z.abs() > 0.05 {
            self.face = look.x.atan2(look.z);
        }
    }
}

// ------------------------------------------------------------ tests

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lore::{dreamer, ALL_WEIGHTS, DREAMERS};

    fn d_with(w: Weight) -> Dreamer {
        (1..DREAMERS).map(|i| dreamer(7, i)).find(|d| d.weight == w).unwrap()
    }

    #[test]
    fn the_stage_follows_how_many_notes_you_have_read() {
        assert_eq!(stage(0), Stage::Guarded);
        assert_eq!(stage(1), Stage::Warming);
        assert_eq!(stage(2), Stage::Warming);
        assert_eq!(stage(3), Stage::Open);
        assert_eq!(stage(4), Stage::Open);
        assert_eq!(stage(5), Stage::Nearly);
        assert_eq!(stage(6), Stage::Goodbye);
    }

    #[test]
    fn what_they_say_depends_on_notes_read_and_gates_the_personal_things() {
        for &w in &ALL_WEIGHTS {
            let d = d_with(w);
            let st = story(&d, false, &Fav::None);
            let mut seen = std::collections::HashSet::new();
            for n in 0..=6u32 {
                let fl = flags(n);
                let body = scene_for(&st, if n >= 6 { "bye" } else { "body" }, &fl).expect("a scene for every count");
                let sc = &st.scenes[body];
                assert_eq!(sc.requires[0].1, stage(n).min_notes(), "{w:?} {n}");
                seen.insert(sc.lines.iter().map(|l| l.1.clone()).collect::<Vec<_>>().join("|"));
                for (_, t) in sc.lines.iter().chain(sc.choices.iter().flat_map(|c| c.reply.iter())) {
                    assert!(!t.contains('{') && !t.is_empty(), "{t}");
                }
            }
            assert_eq!(seen.len(), 5, "{w:?}: guarded, warming, open, nearly, goodbye each speak differently");
            // Guarded: nothing about the person at the centre of it. Later: they open up.
            let guarded = all_lines(&d, Stage::Guarded).join(" ");
            assert!(!guarded.contains(&d.person) && !guarded.contains(d.relation), "{w:?} gave away too much: {guarded}");
            let open = all_lines(&d, Stage::Open).join(" ") + &all_lines(&d, Stage::Nearly).join(" ");
            assert!(open.contains(&d.person) || open.contains(d.job) || open.contains(d.place), "{w:?} should open up later: {open}");
        }
    }

    #[test]
    fn a_whole_conversation_runs_to_the_end_for_every_stage() {
        use dust_engine::dialogue::{Runner, VoterInput};
        for &w in &ALL_WEIGHTS {
            let d = d_with(w);
            for n in 0..=6u32 {
                let fav = Fav::Offer("Could you do a thing?".into());
                let st = story(&d, n % 2 == 1, &fav);
                let mut fl = flags(n);
                for b in beats(n, false) {
                    let Some(i) = scene_for(&st, b, &fl) else { panic!("{w:?} {n} {b}") };
                    let mut r = Runner::start(i);
                    let mut guard = 0;
                    loop {
                        let (done, _) = r.update(10.0, &st, &mut fl, &[VoterInput { confirm: true, nav: 0 }]);
                        guard += 1;
                        if done || guard > 500 {
                            break;
                        }
                    }
                    assert!(guard <= 500, "{w:?} {n} {b} never ended");
                    if fl.get("leave") > 0 {
                        break;
                    }
                }
            }
        }
    }

    #[test]
    fn they_stand_somewhere_reachable_and_the_same_every_time() {
        let mut found = 0;
        for (i, t) in ALL_THEMES.iter().enumerate().take(40) {
            let d = generate(*t, 4, 90 + i as u64, false, false);
            for &w in &ALL_WEIGHTS {
                let a = place(&d, w, 5, &[]);
                assert_eq!(a, place(&d, w, 5, &[]), "deterministic");
                if let Some(p) = a {
                    found += 1;
                    assert!(d.grid.floor(p.0 as i32, p.1 as i32));
                    assert!(d.grid.dists(d.start)[d.grid.idx(p.0, p.1)] >= 14, "{t:?}: too close to the start");
                }
            }
        }
        assert!(found > 200, "{found}");
    }

    #[test]
    fn each_weight_gets_its_own_figure_and_each_job_its_prop() {
        let looks: Vec<Look> = ALL_WEIGHTS.iter().map(|&w| look(&d_with(w))).collect();
        for i in 0..looks.len() {
            for j in i + 1..looks.len() {
                assert_ne!(looks[i].body, looks[j].body, "weights must look different");
            }
        }
        assert_eq!(prop_of("night guard"), Prop::Lantern);
        assert_eq!(prop_of("musician"), Prop::Instrument);
    }

    #[test]
    fn a_goodbye_sets_them_free_and_the_walker_comes_and_goes() {
        let mut l = Lore::new(7);
        let id = (1..DREAMERS).find(|&i| crate::lore::owner(7, 40) == i).unwrap_or(1);
        // Find a dream seed that is theirs.
        let seed = (0..500u64).find(|&s| crate::lore::owner(7, s) == id).unwrap();
        assert_eq!(dreamer_here(&l, seed), Some(id));
        l.farewell.push(id);
        assert_eq!(dreamer_here(&l, seed), None, "after the goodbye they do not come again");
        let d = dreamer(7, 1);
        let g = generate(ALL_THEMES[0], 2, 3, false, false);
        let mut w = Walker::new(&d, crate::sim::v3(Dream::center(g.start), 0.0));
        assert!(w.alpha() < 0.1);
        for _ in 0..120 {
            w.update(1.0 / 60.0, crate::sim::v3(Dream::center(g.start), 0.0), dust_engine::glam::Vec2::new(0.0, -1.0), &g.grid);
        }
        assert!(w.alpha() > 0.9 && !w.done());
        for _ in 0..60 * 12 {
            w.update(1.0 / 60.0, crate::sim::v3(Dream::center(g.start), 0.0), dust_engine::glam::Vec2::new(0.0, -1.0), &g.grid);
        }
        assert!(w.done() && w.alpha() == 0.0);
    }

    #[test]
    fn a_favour_reveals_their_next_note_and_counts_toward_collecting_them() {
        use crate::lore::Lore;
        let mut l = Lore::new(7);
        let id = 3;
        l.found(id, 0);
        let before = l.count(id);
        let k = l.favour_note(id, 4).expect("a next note is there to give");
        assert_eq!(k, before, "the next unread one");
        let f = l.reveal(id, 99, 4).unwrap();
        assert_eq!((f.id, f.k), (id, k));
        assert!(l.has(id, k) && l.count(id) == before + 1);
        assert_eq!(l.helped, vec![(id, k)]);
        assert!(l.met.contains(&id));
        // Never more than one step ahead of the depth it would normally need.
        assert!(l.favour_note(id, 0).map_or(true, |k2| k2 <= 1 + k));
        // Reveal everything: they are collected.
        for _ in 0..8 {
            l.reveal(id, 99, 99);
        }
        assert!(l.dreamer_complete(id) && l.dreamers.contains(&id));
        assert_eq!(l.favour_note(id, 99), None);
    }

    #[test]
    fn met_helped_and_goodbyes_survive_a_save() {
        use crate::lore::Lore;
        let mut l = Lore::new(7);
        l.met = vec![2, 3];
        l.helped = vec![(3, 1)];
        l.farewell = vec![2];
        let back: Lore = ron::from_str(&ron::to_string(&l).unwrap()).unwrap();
        assert_eq!(back, l);
        let old: Lore = ron::from_str("(save_seed: 7)").unwrap();
        assert!(old.met.is_empty() && old.helped.is_empty() && old.farewell.is_empty());
        assert_eq!(dreamer_here(&back, 12345).map_or(true, |id| id != 2), true, "a dreamer who said goodbye does not come again");
    }
}
