//! One real place, many dreams. Each save has a place of its own (the one the
//! dreamer's notes keep coming back to: the night bus, the laundrette...).
//! Small warped pieces of it turn up as landmarks in many dreams and get more
//! coherent with every act; the last dream is the place itself, as it really
//! is. Pure data and layout here; `scene.rs` draws the parts.

use crate::dream::{Cell, Dream, Exit, Grid, Pos, Size, Theme, CELL};
use crate::gfx::Mesh;
use crate::rng::Rng;
use dust_engine::glam::Vec3;
use std::f32::consts::FRAC_PI_2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Motif {
    Seats,
    Sign,
    Machines,
    Shelves,
    Lift,
    Stairs,
    Booth,
    Bench,
    Lamp,
    Railing,
    Lockers,
    Door,
    Pillar,
    Clock,
    Barrier,
    Desk,
    Tree,
}

/// One primitive of a model, in the model's own space (x right, y up, z forward).
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub mesh: Mesh,
    pub off: Vec3,
    pub size: Vec3,
    /// 0 the place's colour, 1 its accent, 2 dark, 3 a light.
    pub tone: u8,
    pub pitch: f32,
}

/// The thing, sculpted in Blender (blend.rs), as one piece per tone so each takes the
/// place's colours. Warped, the pieces drift apart from one another.
pub fn parts(m: Motif) -> Vec<Part> {
    use crate::blend::Part as B;
    let set: &[(B, u8)] = match m {
        Motif::Seats => &[(B::PlSeats, 0), (B::PlSeatsD, 2), (B::PlSeatsA, 1)],
        Motif::Sign => &[(B::PlSign, 0), (B::PlSignD, 2), (B::PlSignL, 3)],
        Motif::Machines => &[(B::PlMachines, 0), (B::PlMachinesD, 2), (B::PlMachinesA, 1)],
        Motif::Shelves => &[(B::PlShelvesD, 2), (B::PlShelves, 0), (B::PlShelvesA, 1)],
        Motif::Lift => &[(B::PlLiftD, 2), (B::PlLift, 0), (B::PlLiftL, 3)],
        Motif::Stairs => &[(B::PlStairs, 0), (B::PlStairsA, 1), (B::PlStairsD, 2)],
        Motif::Booth => &[(B::PlBooth, 0), (B::PlBoothD, 2), (B::PlBoothA, 1)],
        Motif::Bench => &[(B::PlBench, 0), (B::PlBenchD, 2)],
        Motif::Lamp => &[(B::PlLampD, 2), (B::PlLampL, 3)],
        Motif::Railing => &[(B::PlRailingD, 2), (B::PlRailingA, 1)],
        Motif::Lockers => &[(B::PlLockers, 0), (B::PlLockersD, 2), (B::PlLockersA, 1)],
        Motif::Door => &[(B::PlDoorD, 2), (B::PlDoor, 0), (B::PlDoorA, 1), (B::PlDoorL, 3)],
        Motif::Pillar => &[(B::PlPillar, 0), (B::PlPillarD, 2), (B::PlPillarA, 1)],
        Motif::Clock => &[(B::PlClockD, 2), (B::PlClockA, 1)],
        Motif::Barrier => &[(B::PlBarrierD, 2), (B::PlBarrier, 0), (B::PlBarrierA, 1)],
        Motif::Desk => &[(B::PlDesk, 0), (B::PlDeskD, 2), (B::PlDeskA, 1), (B::PlDeskL, 3)],
        Motif::Tree => &[(B::PlTreeD, 2), (B::PlTree, 0)],
    };
    set.iter().map(|&(b, tone)| Part { mesh: Mesh::Blend(b), off: Vec3::ZERO, size: Vec3::ONE, tone, pitch: 0.0 }).collect()
}

/// A place: what it is called in the notes, the three things that stand for it,
/// its colours, and the lines it adds when you read a note beside a piece of it.
pub struct PlaceInfo {
    pub name: &'static str,
    pub motifs: [Motif; 3],
    pub col: [f32; 3],
    pub accent: [f32; 3],
    /// Added under a note read beside a fragment of the place.
    pub memory: &'static str,
    /// The last dream's title and the line when you arrive.
    pub title: &'static str,
    pub arrive: &'static str,
}

use Motif::*;

#[rustfmt::skip]
pub const INFOS: [PlaceInfo; 16] = [
    PlaceInfo { name: "the station", motifs: [Bench, Sign, Pillar], col: [0.55, 0.52, 0.5], accent: [1.0, 0.85, 0.4],
        memory: "the page smells of cold platform and coffee. you were waiting for a train that was not yours.", title: "THE STATION, 5 A.M.", arrive: "the station, as it really is. the next train is not for a while." },
    PlaceInfo { name: "the corner shop", motifs: [Shelves, Sign, Door], col: [0.8, 0.5, 0.35], accent: [0.5, 1.0, 0.7],
        memory: "a till drawer, a bell over the door. you went in for milk and stayed because it was warm.", title: "THE CORNER SHOP, LATE", arrive: "the corner shop, lit and quiet. nobody is asking you for anything." },
    PlaceInfo { name: "the hospital car park", motifs: [Barrier, Lamp, Sign], col: [0.45, 0.5, 0.58], accent: [1.0, 0.7, 0.45],
        memory: "orange lamplight on wet concrete. you sat in the car a long time before you went in.", title: "THE CAR PARK, DAWN", arrive: "the car park, early. the barrier is up. you can go in whenever you are ready." },
    PlaceInfo { name: "the old school", motifs: [Lockers, Desk, Clock], col: [0.45, 0.6, 0.55], accent: [1.0, 0.9, 0.55],
        memory: "chalk and floor polish. you remember being small in a corridor that was too long.", title: "THE OLD SCHOOL, EMPTY", arrive: "the old school, quiet. the corridor is exactly as long as it is." },
    PlaceInfo { name: "the laundrette", motifs: [Machines, Bench, Sign], col: [0.75, 0.8, 0.85], accent: [0.7, 0.9, 1.0],
        memory: "warm lint, the slow turning of other people's clothes. it was the one place you could sit still.", title: "THE LAUNDRETTE", arrive: "the laundrette, humming. everything in here is only being washed." },
    PlaceInfo { name: "the bridge", motifs: [Railing, Lamp, Pillar], col: [0.5, 0.55, 0.62], accent: [1.0, 0.85, 0.55],
        memory: "wind and the sound of water a long way below. you stopped halfway, and then you kept walking.", title: "THE BRIDGE, EVENING", arrive: "the bridge, as it really is. it only goes across." },
    PlaceInfo { name: "the office lift", motifs: [Lift, Sign, Bench], col: [0.7, 0.7, 0.72], accent: [0.6, 0.95, 1.0],
        memory: "a mirror, a hum, a floor number that never changed. you practised your face in there.", title: "THE LIFT LOBBY", arrive: "the lift lobby after hours. nothing is due. the lift can wait." },
    PlaceInfo { name: "the bus stop", motifs: [Bench, Sign, Lamp], col: [0.4, 0.6, 0.5], accent: [1.0, 0.8, 0.35],
        memory: "a timetable under scratched plastic, a bench with a name carved in it. you watched the rain.", title: "THE BUS STOP", arrive: "the bus stop. the rain has stopped. there is a bench and it is yours." },
    PlaceInfo { name: "the pier", motifs: [Railing, Lamp, Pillar], col: [0.55, 0.45, 0.35], accent: [0.9, 0.9, 1.0],
        memory: "salt, old planks, gulls arguing. you threw something in and watched the rings widen.", title: "THE PIER, LOW TIDE", arrive: "the pier at low tide. the sea is a long way off and in no hurry." },
    PlaceInfo { name: "the night bus", motifs: [Seats, Sign, Railing], col: [0.45, 0.35, 0.6], accent: [1.0, 0.85, 0.3],
        memory: "back seat, window fogged, the whole city sliding past. you were nobody, which was a relief.", title: "THE NIGHT BUS", arrive: "the night bus, empty and warm. it is going nowhere in particular, gently." },
    PlaceInfo { name: "the supermarket", motifs: [Shelves, Sign, Lamp], col: [0.85, 0.85, 0.8], accent: [1.0, 0.5, 0.4],
        memory: "a long white aisle at an odd hour. you stood in front of the tea for a very long time.", title: "THE SUPERMARKET, 3 A.M.", arrive: "the supermarket, humming. you can take as long as you like." },
    PlaceInfo { name: "the waiting room", motifs: [Seats, Clock, Door], col: [0.5, 0.65, 0.6], accent: [0.95, 0.9, 0.7],
        memory: "a plastic chair, a magazine from last year, a clock that was a little slow. you held your own hands.", title: "THE WAITING ROOM", arrive: "the waiting room. no one is going to call your name. you can simply sit." },
    PlaceInfo { name: "the park bench", motifs: [Bench, Lamp, Tree], col: [0.4, 0.62, 0.38], accent: [1.0, 0.9, 0.6],
        memory: "leaves, a dog somewhere, a bench that fit exactly one person. you came here to be unreachable.", title: "THE PARK BENCH", arrive: "the park, at the soft end of the day. the bench has room for you." },
    PlaceInfo { name: "the 24-hour diner", motifs: [Booth, Sign, Lamp], col: [0.75, 0.3, 0.3], accent: [0.5, 1.0, 0.9],
        memory: "a laminated menu, a refill nobody asked about. at 4 a.m. it was the only door that was open.", title: "THE DINER, ALL NIGHT", arrive: "the diner, open all night. the coffee is still hot. there is a booth for you." },
    PlaceInfo { name: "the stairwell", motifs: [Stairs, Railing, Door], col: [0.6, 0.58, 0.55], accent: [0.9, 0.95, 1.0],
        memory: "concrete, echo, a fire door that never fully closed. you sat on the fourth step and breathed.", title: "THE STAIRWELL", arrive: "the stairwell, quiet. you only have to go up one flight, whenever you like." },
    PlaceInfo { name: "the library", motifs: [Shelves, Desk, Lamp], col: [0.55, 0.38, 0.28], accent: [1.0, 0.85, 0.5],
        memory: "dust in the lamplight, the hush of someone turning a page. you looked up and no one was there.", title: "THE LIBRARY, CLOSING", arrive: "the library at closing. the lamp is on for you. read as long as you want." },
];

/// The place the notes of this save keep coming back to.
pub fn of_save(save_seed: u64) -> &'static PlaceInfo {
    &INFOS[index_of_save(save_seed)]
}

pub fn index_of_save(save_seed: u64) -> usize {
    let name = crate::lore::dreamer(save_seed, 0).place;
    INFOS.iter().position(|p| p.name == name).unwrap_or(0)
}

/// How much like itself the place is by act (0..1). The last dream is 1.
pub fn coherence(act: usize) -> f32 {
    [0.12, 0.38, 0.66, 0.88][act.min(3)]
}

/// A piece of the place standing in a dream.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlaceProp {
    pub cell: Pos,
    pub motif: Motif,
    pub yaw: f32,
}

/// How likely a dream is to hold a piece of the place, and how many pieces, by act.
pub const PRESENCE: [f32; 4] = [0.55, 0.7, 0.85, 1.0];
pub const PIECES: [usize; 4] = [1, 2, 3, 4];

/// Pieces of your place for this dream: floor cells off the beaten way, spread out.
pub fn scatter(d: &Dream, save_seed: u64, act: usize) -> Vec<PlaceProp> {
    scatter_place(d, save_seed, index_of_save(save_seed), act)
}

/// `scatter` for a given place (an index into `INFOS`).
pub fn scatter_place(d: &Dream, save_seed: u64, place: usize, act: usize) -> Vec<PlaceProp> {
    if d.nightmare {
        return vec![];
    }
    let act = act.min(3);
    let info = &INFOS[place.min(INFOS.len() - 1)];
    let mut rng = Rng::new(d.seed ^ save_seed.rotate_left(17) ^ 0x91_ACE5);
    if !rng.chance(PRESENCE[act]) {
        return vec![];
    }
    let g = &d.grid;
    let dist = g.dists(d.start);
    let mut busy: Vec<Pos> = vec![d.start, d.portal, d.shard];
    busy.extend(d.pieces.iter().chain(&d.caches).chain(&d.tokens).chain(&d.lanterns).chain(&d.sigils).copied());
    busy.extend(d.exits.iter().map(|e| e.pos));
    busy.extend(d.npcs.iter().map(|n| n.cell));
    busy.extend(d.districts.iter().map(|x| x.anchor));
    let manhattan = |a: Pos, b: Pos| (a.0 as i32 - b.0 as i32).abs() + (a.1 as i32 - b.1 as i32).abs();
    let mut cells: Vec<Pos> = (0..dist.len()).map(|i| (i % g.w, i / g.w)).filter(|p| dist[g.idx(p.0, p.1)] >= 6 && g.floor(p.0 as i32, p.1 as i32) && busy.iter().all(|b| manhattan(*b, *p) >= 3)).collect();
    rng.shuffle(&mut cells);
    let mut out: Vec<PlaceProp> = vec![];
    for c in cells {
        if out.len() >= PIECES[act] {
            break;
        }
        if out.iter().any(|o| manhattan(o.cell, c) < 7) {
            continue;
        }
        let motif = info.motifs[out.len() % 3];
        // Face the open side: away from the nearest wall.
        let mut yaw = rng.range(0.0, std::f32::consts::TAU);
        let mut best = 9;
        for (dx, dz) in crate::dream::DIRS {
            let mut k = 1;
            while k < 8 && g.floor(c.0 as i32 + dx * k, c.1 as i32 + dz * k) {
                k += 1;
            }
            if k < best {
                best = k;
                yaw = (-dx as f32).atan2(-dz as f32);
            }
        }
        out.push(PlaceProp { cell: c, motif, yaw });
    }
    out
}

/// The line a note picks up when you read it beside a piece of your place.
pub fn note_line(place: usize, act: usize) -> String {
    let info = &INFOS[place.min(INFOS.len() - 1)];
    let lead = ["a corner of", "more of", "most of", "all of"][act.min(3)];
    format!("{lead} {} is here, bent out of shape. {}", info.name, info.memory)
}

// ------------------------------------------------------------ the last dream

/// The place as it really is: a calm, lit room you can walk the length of.
pub struct FinalRoom {
    pub note: Pos,
    pub shadow: Pos,
    pub props: Vec<PlaceProp>,
}

pub const ROOM_W: usize = 19;
pub const ROOM_H: usize = 9;

/// Replace a dream with the walkable place: no foes, no turns, nothing to gather.
/// The last note waits at the far end, beside the shadow.
pub fn make_final(d: &mut Dream, info: &PlaceInfo) -> FinalRoom {
    let (w, h) = (ROOM_W, ROOM_H);
    let mut g = Grid::new(w, h, Cell::Wall);
    for z in 1..h - 1 {
        for x in 1..w - 1 {
            g.set(x, z, Cell::Floor);
        }
    }
    let start = (2, h / 2);
    let portal = (1, h - 2);
    let note = (w - 4, h / 2);
    let shadow = (w - 3, h / 2 - 1);
    d.theme = Theme::Awakening;
    d.grid = g;
    d.start = start;
    d.portal = portal;
    d.shard = note;
    d.sigils.clear();
    d.spawns.clear();
    d.props.clear();
    d.veins = vec![false; w * h];
    d.fog = vec![false; w * h];
    d.belts = vec![0; w * h];
    d.gates.clear();
    d.pads.clear();
    d.route = vec![start, note, portal];
    d.nightmare = false;
    d.name = info.title.to_string();
    d.line = info.arrive.to_string();
    d.size = Size::Small;
    d.districts.clear();
    d.hub = None;
    d.pieces.clear();
    d.caches.clear();
    d.tokens.clear();
    d.exits = vec![Exit { pos: portal, theme: Theme::Lobby, door: Default::default() }];
    d.springs.clear();
    d.lanterns.clear();
    d.planes.clear();
    d.cache_plane.clear();
    d.token_plane.clear();
    d.npcs.clear();
    d.critters.clear();
    d.keepsake = None;
    // Furniture along the long walls, facing the aisle; the sign at the far end.
    let mut props = vec![];
    let [main, sign, third] = info.motifs;
    for i in 0..5 {
        let x = 3 + i * 3;
        if x >= w - 4 {
            break;
        }
        props.push(PlaceProp { cell: (x, 1), motif: main, yaw: 0.0 });
        props.push(PlaceProp { cell: (x, h - 2), motif: main, yaw: std::f32::consts::PI });
    }
    props.push(PlaceProp { cell: (w - 2, 2), motif: sign, yaw: -FRAC_PI_2 });
    props.push(PlaceProp { cell: (w - 2, h - 3), motif: third, yaw: -FRAC_PI_2 });
    props.push(PlaceProp { cell: (1, 2), motif: third, yaw: FRAC_PI_2 });
    FinalRoom { note, shadow, props }
}

/// World position of a cell's centre.
pub fn world(c: Pos) -> Vec3 {
    let (x, z) = Dream::center(c);
    Vec3::new(x, 0.0, z)
}

#[allow(dead_code)]
const _: f32 = CELL;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dream::{generate, ALL_THEMES};
    use crate::lore::PLACES;

    #[test]
    fn every_place_in_the_notes_has_a_model_set_and_lines() {
        for name in PLACES {
            let i = INFOS.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("{name}: no model set"));
            for m in i.motifs {
                // Sculpted now: at least a body and a trim in another tone.
                assert!(parts(m).len() >= 2, "{name}: {m:?} is too thin to read");
            }
            assert!(!i.memory.is_empty() && !i.arrive.is_empty() && !i.title.is_empty());
        }
        assert_eq!(INFOS.len(), PLACES.len());
    }

    #[test]
    fn a_save_always_has_the_same_place_and_saves_differ() {
        for s in 1..40u64 {
            assert_eq!(of_save(s).name, of_save(s).name);
            assert_eq!(of_save(s).name, crate::lore::dreamer(s, 0).place);
        }
        let names: std::collections::HashSet<&str> = (1..60u64).map(|s| of_save(s).name).collect();
        assert!(names.len() >= 6, "saves should get different places, got {names:?}");
    }

    #[test]
    fn pieces_are_deterministic_on_floor_and_spread() {
        for t in ALL_THEMES.iter().take(20) {
            let d = generate(*t, 4, 311, false, false);
            for act in 0..4 {
                let a = scatter(&d, 7, act);
                assert_eq!(a, scatter(&d, 7, act));
                assert!(a.len() <= PIECES[act]);
                for (i, p) in a.iter().enumerate() {
                    assert!(d.grid.floor(p.cell.0 as i32, p.cell.1 as i32));
                    assert_ne!(p.cell, d.start);
                    for q in &a[i + 1..] {
                        assert!(p.cell != q.cell);
                    }
                }
            }
        }
    }

    #[test]
    fn the_place_turns_up_more_often_and_more_whole_with_each_act() {
        let mut by_act = [0usize; 4];
        for (i, t) in ALL_THEMES.iter().enumerate().take(40) {
            let d = generate(*t, 4, 977 + i as u64, false, false);
            for (act, slot) in by_act.iter_mut().enumerate() {
                *slot += scatter(&d, 9, act).len();
            }
        }
        assert!(by_act[0] < by_act[1] && by_act[1] < by_act[2] && by_act[2] < by_act[3], "pieces per act {by_act:?}");
        for w in 0..3 {
            assert!(coherence(w) < coherence(w + 1));
            assert!(PRESENCE[w] <= PRESENCE[w + 1]);
        }
        assert!(coherence(3) < 1.0, "only the last dream is the place as it really is");
    }

    #[test]
    fn nightmares_hold_no_pieces() {
        let d = generate(crate::dream::Theme::Lobby, 5, 9, false, true);
        assert!(scatter(&d, 7, 3).is_empty());
    }

    #[test]
    fn the_final_place_is_walkable_with_the_note_and_the_shadow_at_the_far_end() {
        for info in INFOS.iter() {
            let mut d = generate(Theme::Garden, 9, 5, false, false);
            let r = make_final(&mut d, info);
            let dist = d.grid.dists(d.start);
            for c in [r.note, r.shadow, d.portal] {
                assert!(d.grid.floor(c.0 as i32, c.1 as i32));
                assert!(dist[d.grid.idx(c.0, c.1)] >= 0, "{}: unreachable", info.name);
            }
            assert!(dist[d.grid.idx(r.note.0, r.note.1)] >= 12, "the note waits at the far end");
            assert!(d.spawns.is_empty() && d.npcs.is_empty() && d.critters.is_empty() && !d.nightmare);
            assert_eq!(d.veins.len(), d.grid.w * d.grid.h);
            assert!(r.props.iter().all(|p| p.cell != d.start && p.cell != r.note));
        }
    }
}
