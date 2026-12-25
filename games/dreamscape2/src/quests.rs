//! Errands the dream's characters give you, and that always send you across
//! its planes: to the other sides you shift to, up to the sky islands, down
//! into the underworld.
//!
//! This module is pure logic. It does not know how a character looks or how
//! the talk panel is drawn: the game hands it the characters that can give
//! errands (`Giver`), tells it when you talk to one (`QuestLog::talk`) and
//! where you stand each frame (`QuestLog::step`), and turns what comes back
//! into toasts, dust and markers.

use crate::dream::*;
use crate::planes::{reach, Plane};
use crate::rng::Rng;

/// A character who can give an errand: where they stand, and what to call them.
#[derive(Clone, Debug)]
pub struct Giver {
    pub plane: u8,
    pub cell: Pos,
    pub name: String,
    /// False for someone who already has an errand of their own to give.
    pub errand: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Something they lost is over there: bring it back.
    Fetch,
    /// They hand you something: leave it at a place over there.
    Deliver,
    /// Light a mark on each of several planes, then come back.
    Trail,
}

/// What an errand pays out when it is handed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Reward {
    pub dust: i32,
    pub tickets: u32,
    pub nerve: i32,
}

/// One place an errand sends you.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub plane: u8,
    pub cell: Pos,
    /// What waits there ("A DROWNED BELL", "THE LISTENING STONE").
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct Quest {
    pub giver: usize,
    pub kind: Kind,
    pub title: String,
    /// What they say when they ask.
    pub ask: String,
    /// A one-line reminder while it is under way.
    pub nudge: String,
    /// What they say when you come back.
    pub thanks: String,
    /// Fetch and Deliver: the thing you carry.
    pub item: String,
    pub marks: Vec<Mark>,
    pub reward: Reward,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Not asked yet.
    Offered,
    /// Under way: the next mark to reach.
    Out(usize),
    /// Every mark is done: go back to the giver.
    Return,
    Done,
}

/// What happened, for the game to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuestEv {
    Accepted(usize),
    /// A mark reached: (quest, how many done, of how many).
    Progress(usize, usize, usize),
    /// All marks done: go back.
    Ready(usize),
    Done(usize, Reward),
}

/// What a character says when you talk to them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Talk {
    pub quest: usize,
    pub line: String,
    pub ev: Option<QuestEv>,
}

#[derive(Clone, Debug, Default)]
pub struct QuestLog {
    pub quests: Vec<Quest>,
    pub stage: Vec<Stage>,
}

/// How close (in world units) you must come to a mark.
pub const REACH: f32 = 1.4;

impl QuestLog {
    pub fn new(quests: Vec<Quest>) -> Self {
        let n = quests.len();
        QuestLog { quests, stage: vec![Stage::Offered; n] }
    }

    /// Add one errand (a dreamer's favour); it starts offered.
    pub fn push(&mut self, q: Quest) -> usize {
        self.quests.push(q);
        self.stage.push(Stage::Offered);
        self.quests.len() - 1
    }

    /// The errand this giver has, if any.
    pub fn of_giver(&self, giver: usize) -> Option<usize> {
        self.quests.iter().position(|q| q.giver == giver)
    }

    /// What this giver would say about their errand now, without moving it on.
    pub fn peek(&self, giver: usize) -> Option<String> {
        let q = self.of_giver(giver)?;
        let quest = &self.quests[q];
        Some(match self.stage[q] {
            Stage::Offered => quest.ask.clone(),
            Stage::Out(_) => quest.nudge.clone(),
            Stage::Return => quest.thanks.clone(),
            Stage::Done => return None,
        })
    }

    /// Talk to a giver: asks, reminds, or takes the errand back and pays.
    pub fn talk(&mut self, giver: usize) -> Option<Talk> {
        let q = self.of_giver(giver)?;
        let quest = &self.quests[q];
        let (line, ev, next) = match self.stage[q] {
            Stage::Offered => (quest.ask.clone(), Some(QuestEv::Accepted(q)), Stage::Out(0)),
            Stage::Out(k) => (quest.nudge.clone(), None, Stage::Out(k)),
            Stage::Return => (quest.thanks.clone(), Some(QuestEv::Done(q, quest.reward)), Stage::Done),
            Stage::Done => (after(quest.kind).to_string(), None, Stage::Done),
        };
        self.stage[q] = next;
        Some(Talk { quest: q, line, ev })
    }

    /// Where you stand now: reach marks on the plane you are on.
    pub fn step(&mut self, plane: usize, x: f32, z: f32) -> Vec<QuestEv> {
        let mut out = vec![];
        for q in 0..self.quests.len() {
            let Stage::Out(k) = self.stage[q] else { continue };
            let m = &self.quests[q].marks[k];
            if m.plane as usize != plane {
                continue;
            }
            let (mx, mz) = Dream::center(m.cell);
            if (mx - x).hypot(mz - z) > REACH {
                continue;
            }
            let n = self.quests[q].marks.len();
            if k + 1 < n {
                self.stage[q] = Stage::Out(k + 1);
                out.push(QuestEv::Progress(q, k + 1, n));
            } else {
                self.stage[q] = Stage::Return;
                out.push(QuestEv::Ready(q));
            }
        }
        out
    }

    /// Where every errand under way wants you next: (quest, plane, cell).
    /// An errand ready to hand in points at its giver.
    pub fn targets(&self, givers: &[Giver]) -> Vec<(usize, u8, Pos)> {
        let mut v = vec![];
        for (q, s) in self.stage.iter().enumerate() {
            match *s {
                Stage::Out(k) => {
                    let m = &self.quests[q].marks[k];
                    v.push((q, m.plane, m.cell));
                }
                Stage::Return => {
                    if let Some(g) = givers.get(self.quests[q].giver) {
                        v.push((q, g.plane, g.cell));
                    }
                }
                _ => {}
            }
        }
        v
    }

    /// Short lines for the HUD's errand list.
    pub fn log_lines(&self, planes: &[Plane]) -> Vec<String> {
        let mut v = vec![];
        for (q, s) in self.stage.iter().enumerate() {
            let quest = &self.quests[q];
            match *s {
                Stage::Out(k) => {
                    let m = &quest.marks[k];
                    let place = planes.get(m.plane as usize).map_or("", |p| p.name.as_str());
                    let count = if quest.marks.len() > 1 { format!(" ({}/{})", k, quest.marks.len()) } else { String::new() };
                    v.push(format!("{}{count}: {} · {}", quest.title, m.label.to_lowercase(), place.to_lowercase()));
                }
                Stage::Return => v.push(format!("{}: go back to them", quest.title)),
                _ => {}
            }
        }
        v
    }

    pub fn done(&self) -> usize {
        self.stage.iter().filter(|s| **s == Stage::Done).count()
    }
}

fn after(kind: Kind) -> &'static str {
    match kind {
        Kind::Fetch => "I won't lose it again. Probably.",
        Kind::Deliver => "It arrived. I can feel it from here.",
        Kind::Trail => "The marks are still burning. Thank you.",
    }
}

// ------------------------------------------------------------ making errands

const LOST: &[&str] = &[
    "A PAPER MOON", "A KEY WITH NO TEETH", "MY OTHER SHADOW", "A JAR OF YESTERDAY", "A SINGING SHELL", "THE LETTER I NEVER SENT",
    "A CLOCK HAND", "MY NAME", "A WARM STONE", "A BUTTON FROM A COAT I HAD AS A CHILD", "THE LAST PAGE", "A FEATHER THAT FALLS UP",
];
const GIFTS: &[&str] = &[
    "A FOLDED SONG", "A LANTERN SEED", "AN APOLOGY", "A SLEEPING BIRD", "A BOTTLED SUNRISE", "A SPARE HEARTBEAT", "A RIBBON OF RAIN",
];
const SHRINES: &[&str] = &["THE LISTENING STONE", "AN EMPTY CHAIR", "A DOOR WITH NO WALL", "THE WELL THAT HUMS", "A NEST OF CLOCKS", "AN OPEN HAND OF ROOT"];
const MARKS: &[&str] = &["A DROWNED BELL", "A COLD BEACON", "A HALF-DRAWN CIRCLE", "A CANDLE IN THE WIND", "A SLEEPING EYE", "A BROKEN CHIME"];

fn where_is(p: &Plane) -> &'static str {
    match p.level {
        1 => "up on the sky islands. Ride an updraft",
        -1 => "down in the underworld, under everything. Fall, and climb out by the roots",
        _ => "on the other side of the dream. Press Q to shift across",
    }
}

fn short_where(p: &Plane) -> &'static str {
    match p.level {
        1 => "in the sky",
        -1 => "below",
        _ => "on the other side",
    }
}

fn near(a: Pos, b: Pos, r: i32) -> bool {
    (a.0 as i32 - b.0 as i32).abs() <= r && (a.1 as i32 - b.1 as i32).abs() <= r
}

/// Errands for an open dream's givers. Every mark sits on a plane other than
/// the dream itself, on ground you can reach. Dreams with one plane get none.
pub fn make_quests(d: &Dream, givers: &[Giver], seed: u64) -> Vec<Quest> {
    if d.planes.len() < 2 || givers.is_empty() {
        return vec![];
    }
    let mut rng = Rng::new(seed ^ 0x0E55_A9E5);
    let r = reach(&d.planes, d.start);
    let w = d.grid.w;
    // Spots already used by something else, per plane.
    let mut taken: Vec<(usize, Pos)> = vec![];
    for (i, c) in d.caches.iter().enumerate() {
        taken.push((d.cache_plane.get(i).copied().unwrap_or(0) as usize, *c));
    }
    for (i, c) in d.tokens.iter().enumerate() {
        taken.push((d.token_plane.get(i).copied().unwrap_or(0) as usize, *c));
    }
    for (pi, p) in d.planes.iter().enumerate() {
        for l in &p.lifts {
            taken.push((pi, *l));
        }
    }
    for g in givers {
        taken.push((g.plane as usize, g.cell));
    }
    let others: Vec<usize> = (1..d.planes.len()).collect();
    let mut spot = |pi: usize, taken: &mut Vec<(usize, Pos)>, rng: &mut Rng| -> Option<Pos> {
        let g = &d.planes[pi].grid;
        let mut c: Vec<Pos> = (0..g.cells.len()).filter(|&i| g.cells[i] == Cell::Floor && r[pi][i]).map(|i| (i % w, i / w)).collect();
        rng.shuffle(&mut c);
        // Prefer ground that only exists over there.
        let base = &d.planes[0].grid;
        c.sort_by_key(|p| if d.planes[pi].level != 0 || !base.floor(p.0 as i32, p.1 as i32) { 0 } else { 1 });
        let p = *c.iter().find(|p| !taken.iter().any(|(tp, t)| *tp == pi && near(**p, *t, 3)))?;
        taken.push((pi, p));
        Some(p)
    };
    let mut order: Vec<usize> = (0..givers.len()).filter(|&i| givers[i].errand).collect();
    let n = order.len().min(3 + d.planes.len() / 2);
    rng.shuffle(&mut order);
    let mut out = vec![];
    let kinds = [Kind::Fetch, Kind::Deliver, Kind::Trail];
    for (k, &gi) in order.iter().take(n).enumerate() {
        let kind = kinds[(k + rng.below(3)) % 3];
        let q = match kind {
            Kind::Fetch | Kind::Deliver => {
                let pi = *rng.pick(&others);
                let Some(c) = spot(pi, &mut taken, &mut rng) else { continue };
                let p = &d.planes[pi];
                if kind == Kind::Fetch {
                    let item = rng.pick(LOST).to_string();
                    Quest {
                        giver: gi,
                        kind,
                        title: item.clone(),
                        ask: format!("I lost {}. It's {}. Bring it back to me?", item.to_lowercase(), where_is(p)),
                        nudge: format!("It's still {}. {} feels so far.", short_where(p), p.name.to_lowercase()),
                        thanks: format!("{}! You found it. Here, take this.", cap(&item.to_lowercase())),
                        item: item.clone(),
                        marks: vec![Mark { plane: pi as u8, cell: c, label: item }],
                        reward: Reward { dust: 10 + 4 * p.level.unsigned_abs() as i32, tickets: 0, nerve: 1 },
                    }
                } else {
                    let item = rng.pick(GIFTS).to_string();
                    let shrine = rng.pick(SHRINES).to_string();
                    Quest {
                        giver: gi,
                        kind,
                        title: item.clone(),
                        ask: format!("Carry {} to {}. It waits {}.", item.to_lowercase(), shrine.to_lowercase(), where_is(p)),
                        nudge: format!("{} is still waiting, {}.", cap(&shrine.to_lowercase()), short_where(p)),
                        thanks: "It got there. I heard it land. Thank you.".into(),
                        item,
                        marks: vec![Mark { plane: pi as u8, cell: c, label: format!("TAKE IT TO {shrine}") }],
                        reward: Reward { dust: 12 + 4 * p.level.unsigned_abs() as i32, tickets: 0, nerve: 0 },
                    }
                }
            }
            Kind::Trail => {
                // One mark on each of up to three different planes, in a shuffled order.
                let mut ps = others.clone();
                rng.shuffle(&mut ps);
                ps.truncate(3);
                let mut marks = vec![];
                let mark = rng.pick(MARKS).to_string();
                for &pi in &ps {
                    if let Some(c) = spot(pi, &mut taken, &mut rng) {
                        marks.push(Mark { plane: pi as u8, cell: c, label: mark.clone() });
                    }
                }
                if marks.is_empty() {
                    continue;
                }
                let n = marks.len();
                Quest {
                    giver: gi,
                    kind,
                    title: format!("{}S", mark.trim_start_matches("A ")),
                    ask: format!("There are {n} of {} scattered through the dream's other places: the sides, the sky, the underneath. Wake them all, then come back.", mark.to_lowercase().trim_start_matches("a ")),
                    nudge: "Some are still dark. Look on the other planes.".into(),
                    thanks: "I saw them light, one by one. That was you.".into(),
                    item: String::new(),
                    marks,
                    reward: Reward { dust: 8 + 6 * n as i32, tickets: if n >= 3 { 1 } else { 0 }, nerve: 1 },
                }
            }
        };
        out.push(q);
    }
    out
}

// ------------------------------------------------------------ a dreamer's favour

/// What a dreamer asks, in their own weight's terms. Placeholders: `{p}` their
/// person, `{rel}` who that is to them, `{place}`.
struct Favour {
    kind: Kind,
    item: &'static str,
    label: &'static str,
    ask: &'static str,
    nudge: &'static str,
    thanks: &'static str,
    marks: usize,
}

fn favour_for(w: crate::lore::Weight) -> Favour {
    use crate::lore::Weight::*;
    match w {
        Grief => Favour { kind: Kind::Deliver, item: "A KEEPSAKE", label: "TAKE IT TO A QUIET BENCH", ask: "I have something of {p}'s and nowhere to keep it. Would you carry it to a quiet bench somewhere and leave it there?", nudge: "A bench with some light on it, if you can. No hurry.", thanks: "You left it where the light is good. Thank you. It feels lighter already." , marks: 1 },
        Burnout => Favour { kind: Kind::Fetch, item: "A BLANKET", label: "A BLANKET", ask: "I keep standing up when I should sit down. There's a blanket somewhere in here. Would you bring it? I'd like to sit for a bit.", nudge: "Somewhere soft. I can wait. That's new for me.", thanks: "Oh, it's warm. I'm sitting down. Look at that.", marks: 1 },
        Anxiety => Favour { kind: Kind::Trail, item: "", label: "A STEADY STONE", ask: "There are a couple of steady stones out there. If you touch them I think it will help me. I'd like to know they've been touched. Then come and tell me.", nudge: "Not all of them yet. They'll stay where they are. They're stones.", thanks: "They held still for you. That's all I wanted to know. Thank you.", marks: 2 },
        Loneliness => Favour { kind: Kind::Deliver, item: "A MESSAGE", label: "TAKE IT TO A LIT WINDOW", ask: "I wrote something to {p} and never sent it. Could you leave it at a lit window? Somewhere someone might see it.", nudge: "Any window with a light on. I'm not in a rush. I'll just be here.", thanks: "A light was on. I could tell from here. Thank you for taking it.", marks: 1 },
        Guilt => Favour { kind: Kind::Deliver, item: "AN APOLOGY", label: "TAKE IT TO THE OTHER END", ask: "I wrote an apology to {p}. I can't take it myself. Would you carry it to the far end of this place and leave it?", nudge: "It's a long way. That seems right, somehow.", thanks: "It got there. I felt it set down. Thank you.", marks: 1 },
        Insomnia => Favour { kind: Kind::Fetch, item: "A QUIET LANTERN", label: "A QUIET LANTERN", ask: "I can't seem to turn the dark off, or on. There's a lantern here somewhere that doesn't glare. Could you bring it?", nudge: "Small and low. It'll be somewhere out of the way.", thanks: "That's the right kind of light. I think I could close my eyes beside it.", marks: 1 },
        Heartbreak => Favour { kind: Kind::Fetch, item: "A MUSIC BOX", label: "A MUSIC BOX", ask: "A song keeps almost playing. It was {p}'s. Could you find where it comes from and bring it to me? I'd like to hear it all the way through once.", nudge: "I can hear a bit of it from here. It's somewhere out there.", thanks: "That's the whole song. It's only a song. Thank you for finding it.", marks: 1 },
        Pressure => Favour { kind: Kind::Fetch, item: "A BLANK PAGE", label: "A BLANK PAGE", ask: "I've got a list for everything. I'd like one page with nothing on it. Could you find me one?", nudge: "Nothing written on it. Not even a title.", thanks: "It's empty. It's lovely. I'm not going to write anything on it.", marks: 1 },
    }
}

fn fill_favour(t: &str, person: &str, rel: &str) -> String {
    t.replace("{p}", person).replace("{rel}", rel)
}

/// The small favour a dreamer asks, built like any errand: its marks sit on
/// ground you can reach in the dream itself (plane 0), a walk away from them.
/// `taken` are cells already used. None when the dream has no room for it.
pub fn favour(d: &Dream, giver: usize, at: Pos, dr: &crate::lore::Dreamer, taken: &[Pos], seed: u64) -> Option<Quest> {
    let f = favour_for(dr.weight);
    let dist = d.grid.dists(at);
    let w = d.grid.w;
    let mut rng = Rng::new(seed ^ 0xFA70_0001 ^ dr.id as u64);
    let mut used: Vec<Pos> = taken.to_vec();
    let mut marks = vec![];
    for k in 0..f.marks {
        let (lo, hi) = if k == 0 { (10, 36) } else { (6, 48) };
        let mut c: Vec<Pos> = (0..dist.len()).filter(|&i| dist[i] >= lo && dist[i] <= hi).map(|i| (i % w, i / w)).filter(|p| d.grid.floor(p.0 as i32, p.1 as i32) && open_cell(&d.grid, *p) && !used.iter().any(|t| near(*p, *t, 3))).collect();
        if c.is_empty() {
            c = (0..dist.len()).filter(|&i| dist[i] >= 5).map(|i| (i % w, i / w)).filter(|p| d.grid.floor(p.0 as i32, p.1 as i32) && !used.iter().any(|t| near(*p, *t, 2))).collect();
        }
        if c.is_empty() {
            return None;
        }
        let p = c[rng.below(c.len())];
        used.push(p);
        marks.push(Mark { plane: 0, cell: p, label: f.label.to_string() });
    }
    let title = if f.item.is_empty() { format!("{}S", f.label.trim_start_matches("A ")) } else { f.item.to_string() };
    Some(Quest {
        giver,
        kind: f.kind,
        title,
        ask: fill_favour(f.ask, &dr.person, dr.relation),
        nudge: fill_favour(f.nudge, &dr.person, dr.relation),
        thanks: fill_favour(f.thanks, &dr.person, dr.relation),
        item: f.item.to_string(),
        marks,
        reward: Reward { dust: 10, tickets: 0, nerve: 1 },
    })
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn planed() -> Dream {
        for (i, t) in ALL_THEMES.iter().enumerate() {
            let d = generate(*t, 7, 31 + i as u64, false, false);
            if d.planes.len() >= 4 {
                return d;
            }
        }
        panic!("no dream with planes");
    }

    fn givers(d: &Dream) -> Vec<Giver> {
        d.districts.iter().enumerate().map(|(i, x)| Giver { plane: 0, cell: x.anchor, name: format!("G{i}"), errand: true }).collect()
    }

    #[test]
    fn every_mark_is_on_another_plane_and_reachable() {
        let mut total = 0;
        for (i, t) in ALL_THEMES.iter().enumerate() {
            for depth in [3u32, 7] {
                let d = generate(*t, depth, 5 + i as u64 * 3, false, false);
                let qs = make_quests(&d, &givers(&d), 9);
                if d.planes.is_empty() {
                    assert!(qs.is_empty());
                    continue;
                }
                let r = reach(&d.planes, d.start);
                for q in &qs {
                    assert!(!q.marks.is_empty());
                    for m in &q.marks {
                        assert!(m.plane > 0, "{t:?} mark on the dream itself");
                        let c = m.cell.1 * d.grid.w + m.cell.0;
                        assert!(d.planes[m.plane as usize].grid.cells[c] == Cell::Floor && r[m.plane as usize][c], "{t:?} mark unreachable");
                    }
                    total += 1;
                }
            }
        }
        assert!(total > 50, "only {total} errands");
    }

    #[test]
    fn an_errand_runs_from_ask_to_reward() {
        let d = planed();
        let g = givers(&d);
        let mut log = QuestLog::new(make_quests(&d, &g, 1));
        let q = log.quests.iter().position(|q| q.kind == Kind::Trail).unwrap_or(0);
        let gi = log.quests[q].giver;
        assert_eq!(log.talk(gi).unwrap().ev, Some(QuestEv::Accepted(q)));
        assert_eq!(log.talk(gi).unwrap().ev, None, "a reminder, not a reward");
        let marks = log.quests[q].marks.clone();
        // Standing on the right spot on the wrong plane does nothing.
        let (x, z) = Dream::center(marks[0].cell);
        let wrong = if marks[0].plane == 1 { 2 } else { 1 };
        assert!(log.step(wrong, x, z).iter().all(|e| !matches!(e, QuestEv::Progress(qq, ..) | QuestEv::Ready(qq) if *qq == q)));
        for (k, m) in marks.iter().enumerate() {
            let (x, z) = Dream::center(m.cell);
            let ev = log.step(m.plane as usize, x, z);
            if k + 1 < marks.len() {
                assert!(ev.contains(&QuestEv::Progress(q, k + 1, marks.len())));
            } else {
                assert!(ev.contains(&QuestEv::Ready(q)));
            }
        }
        assert_eq!(log.targets(&g).iter().find(|t| t.0 == q).map(|t| t.2), Some(g[gi].cell), "points home");
        let t = log.talk(gi).unwrap();
        assert!(matches!(t.ev, Some(QuestEv::Done(qq, r)) if qq == q && r.dust > 0));
        assert_eq!(log.stage[q], Stage::Done);
        assert_eq!(log.talk(gi).unwrap().ev, None, "paid only once");
    }

    #[test]
    fn no_planes_no_errands() {
        let d = generate(ALL_THEMES[0], 1, 3, false, false);
        if d.planes.is_empty() {
            assert!(make_quests(&d, &givers(&d), 1).is_empty());
        }
    }
}
