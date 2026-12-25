//! Models sculpted in Blender. `tools/blender/build_models.py` (run with the `bpy`
//! module) builds every part and writes them into one OBJ, which is baked into the
//! binary here so the web build needs no file access. Each part is one mesh drawn
//! in one colour, so a creature is a few parts the scene still animates and tints.
//!
//! Parts are authored in game axes: +Z forward, +Y up, origin at the joint the scene
//! hangs them from, one unit = one unit of the creature's scale.

use dust_engine::mesh::{MeshData, Vertex};

macro_rules! parts {
    ($($name:ident),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Part { $($name),* }
        pub const NAMES: &[&str] = &[$(stringify!($name)),*];
    };
}

parts!(
    // Giants.
    LevSkull, LevTeeth, LevJaw, LevJawTeeth, LevSegment,
    HollowSkull, HollowJaw,
    TallHead, TallRibs, TallPelvis,
    PeerFace,
    WatchBell, WatchMass,
    // Dream people.
    KeeperRobe, KeeperMask,
    CartoCoat, CartoHead, CartoHat,
    LostBody, LostHead,
    SleeperBody, SleeperHead,
    FerryRobe, FerryHood,
    PersonRobe, PersonHead, PersonHair,
    // Critters.
    WispFlame, HopperBody, GrazerBody, GrazerHead, FlutterWing, CrawlerBody, CrawlerShell,
    // Nightmare foes.
    PacerTop, StalkerBody, StalkerHead, MimicBody, SentryTower, DrifterBell, DrifterFrill,
    JesterBody, JesterHat, ToothBody, ToothFang, WeeperBody, WeeperHead, LullabyBox, LullabyKey,
    MothBody, MothWing, MaskFace, MaskCloak, LeechBody,
    // Props.
    ColumnDrum, ColumnCap, StairSlab, BloomPetal, BloomHeart, TotemHead, TotemWing,
    DoorFrame, DoorLeaf, Chair, Lamp, LampShade, ClockFace,
    // The leviathan's fins and lure.
    LevFin, LevLure,
    // Hidden effects.
    FxUmbrella, FxLantern, FxBicycle, FxCat, FxMushroom, FxFrog,
    // The Gray Man.
    GrayCoat, GrayHead, GrayHat,
    // Rare sightings.
    WhaleBody, WhaleTail, TrainCar, TinyHouse, BusStop, PaperBird,
    // The basement.
    MusicBox, MusicLid, Dancer, Plinth, Armchair,
    // The recurring real place (place.rs), split by tone: base, A accent, D dark, L light.
    PlSeats, PlSeatsD, PlSeatsA, PlSign, PlSignD, PlSignL, PlMachines, PlMachinesD, PlMachinesA,
    PlShelves, PlShelvesD, PlShelvesA, PlLift, PlLiftD, PlLiftL, PlStairs, PlStairsA, PlStairsD,
    PlBooth, PlBoothD, PlBoothA, PlBench, PlBenchD, PlLampD, PlLampL, PlRailingA, PlRailingD,
    PlLockers, PlLockersD, PlLockersA, PlDoor, PlDoorA, PlDoorD, PlDoorL, PlPillar, PlPillarD, PlPillarA,
    PlClockD, PlClockA, PlBarrier, PlBarrierD, PlBarrierA, PlDesk, PlDeskA, PlDeskD, PlDeskL, PlTree, PlTreeD,
    // Island floors: tile tops (unit cube) and hanging undersides (unit, top at y 0.5).
    TileStone, TileFloor, TileSoft, TileEarth,
    UnderRock, UnderRock2, UnderRoots, UnderFound, UnderCloud,
    // Your hands (wrist origin, fingers up, palm to your eyes).
    // Dream walls, a kit per style.
    WallPanel, WallPanel2, WallColumn, WallCapstone, WallGumdrop, WallHouse, WallRoof, WallTwist,
    // Trees and plants.
    TreeTrunk, TreePad, TreeCrystal, TreeBlade, Reeds, Mushrooms,
    // Other dreamers: shoulders, arms, hands, trade tools and the weights they carry.
    PersonMantle, PersonArm, PersonHand,
    PropLantern, PropLanternGlass, PropBook, PropTray, PropWrench, PropStems, PropBloom, PropSatchel,
    PropHeadset, PropClipboard, PropBucket, PropViolin, PropBrush, PropBrushTip,
    PropStone, PropStackBook, PropGlass, PropMoon, PropHeartHalf,
    // The shadow you.
    ShadowBody,
    // Far sky pieces.
    SkyCottage, SkyCottageRoof, SkyArch, SkySpire, BalloonToy, SkyLantern, SkyLanternFrame, SkySpirit,
    // Pickups and markers.
    PickShard, PickCage, PickSplinter, PickLetter, PickLetterSeal, PickChest, PickChestLid, PickPacket, PickPacketCrimp, PickBeacon,
    // Exit doorways, one per door kind (route.rs).
    ExitPlain, ExitCalm, ExitHunt, ExitHoard, ExitRest, ExitMoth, ExitRed, ExitRift,
    // The basement's leftovers, and the objects the notes speak of.
    BaseRug, BaseCellarDoor, BaseStep, BaseJournal, BaseFrame,
    ObjPlane, ObjKey, ObjSeed, ObjBark, ObjLeaf, ObjPhoto, ObjPage,
);

const SRC: &str = include_str!("../assets/models/dreamscape.obj");

/// Every part, in `Part` order. A part missing from the file comes back empty.
pub fn load_all() -> Vec<MeshData> {
    let mut found = parse_obj(SRC);
    NAMES
        .iter()
        .map(|n| found.iter().position(|(k, _)| k == n).map(|i| found.swap_remove(i).1).unwrap_or_default())
        .collect()
}

/// A small OBJ reader: `o`, `v`, `vn` and triangle `f a//n b//n c//n` lines, which is
/// all the exporter writes. Indices are global across objects, as OBJ has them.
pub fn parse_obj(src: &str) -> Vec<(String, MeshData)> {
    let mut pos: Vec<[f32; 3]> = vec![];
    let mut nor: Vec<[f32; 3]> = vec![];
    let mut out: Vec<(String, MeshData)> = vec![];
    let mut seen = std::collections::HashMap::<(u32, u32), u32>::new();
    let num3 = |it: &mut std::str::SplitWhitespace| -> [f32; 3] {
        let mut v = [0.0; 3];
        for c in v.iter_mut() {
            *c = it.next().and_then(|x| x.parse().ok()).unwrap_or(0.0);
        }
        v
    };
    for line in src.lines() {
        let mut it = line.split_whitespace();
        match it.next() {
            Some("o") => {
                out.push((it.next().unwrap_or("").to_string(), MeshData::default()));
                seen.clear();
            }
            Some("v") => pos.push(num3(&mut it)),
            Some("vn") => nor.push(num3(&mut it)),
            Some("f") => {
                let Some((_, m)) = out.last_mut() else { continue };
                let corners: Vec<u32> = it
                    .filter_map(|c| {
                        let mut p = c.split('/');
                        let v: u32 = p.next()?.parse().ok()?;
                        let n: u32 = p.nth(1).and_then(|x| x.parse().ok()).unwrap_or(0);
                        let key = (v, n);
                        Some(*seen.entry(key).or_insert_with(|| {
                            m.vertices.push(Vertex {
                                position: pos.get(v as usize - 1).copied().unwrap_or_default(),
                                normal: if n > 0 { nor.get(n as usize - 1).copied().unwrap_or([0.0, 1.0, 0.0]) } else { [0.0, 1.0, 0.0] },
                                uv: [0.0, 0.0],
                                color: [0.0; 3],
                            });
                            m.vertices.len() as u32 - 1
                        }))
                    })
                    .collect();
                for k in 1..corners.len().saturating_sub(1) {
                    m.indices.extend_from_slice(&[corners[0], corners[k], corners[k + 1]]);
                }
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_is_in_the_file() {
        let found = parse_obj(SRC);
        for n in NAMES {
            let m = found.iter().find(|(k, _)| k == n).map(|(_, m)| m);
            assert!(m.map_or(false, |m| m.indices.len() >= 12), "part {n} missing or empty");
        }
    }

    #[test]
    fn parts_stay_light_for_the_web() {
        let total: usize = parse_obj(SRC).iter().map(|(_, m)| m.indices.len() / 3).sum();
        // Raised from 60k for the third batch (the real place, floors and more): still one
        // upload at start, and each part is drawn on its own, so the web build stays light.
        assert!(total < 90_000, "{total} triangles");
    }

    #[test]
    fn reads_a_quad() {
        let m = parse_obj("o A\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nvn 0 0 1\nf 1//1 2//1 3//1 4//1\n");
        assert_eq!(m[0].1.vertices.len(), 4);
        assert_eq!(m[0].1.indices, vec![0, 1, 2, 0, 2, 3]);
    }
}
