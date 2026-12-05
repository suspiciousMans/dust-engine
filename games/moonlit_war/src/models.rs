//! Every sculpted model in the game. Each is built procedurally with the
//! kit in `modeling.rs`, baked with vertex colours, and uploaded once.
//!
//! References (see the notes beside each model): Wander's cloak, belts and
//! runes from Shadow of the Colossus; hooded lantern-keepers from fantasy
//! character sheets; heavy greathelm knights; gnarled dead trees; and the
//! colossi's "animal, mineral, vegetable" blend for Ossan.

use dust_engine::glam::{Mat4, Quat, Vec2, Vec3};
use dust_engine::mesh::MeshData;

use crate::modeling::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Model {
    // The Walker: a travelling pilgrim in a teal coat and cape.
    WalkerBody,
    WalkerHead,
    WalkerArm,
    WalkerLeg,
    Eyes,
    // The Lantern Wizard.
    WizardRobe,
    WizardHood,
    WizardArm,
    WizardStaff,
    Lantern,
    Flame,
    // Brannoc.
    BrannocTorso,
    BrannocHelm,
    BrannocArm,
    BrannocLeg,
    BrannocShield,
    BrannocSword,
    // Wren and Crumb.
    WrenBody,
    WrenHead,
    WrenArm,
    WrenLeg,
    Rat,
    // The Hollow.
    HollowBody,
    HollowWing,
    // Echoes and watchers.
    Soldier,
    Watcher,
    // Dressing.
    Tree0,
    Tree1,
    Tree2,
    Tree3,
    Rock0,
    Rock1,
    Rock2,
    Rock3,
    Tent,
    Log,
    FireStone,
    StandingStone,
    LampPost,
    // Landmarks (see landmarks.rs).
    SwordBlade,
    SwordShard,
    SwordHilt,
    SwordGuard,
    SpearShaftA,
    SpearShaftB,
    SpearHead,
    KeepWall,
    Brazier,
    BrokenSpear,
    BoltEast,
    BoltWest,
    StallWarm,
    StallCool,
    Well,
    PierLong,
    PierShort,
    PierEnd,
    ShieldBoss,
    ShieldInlay,
    ShieldRim,
    OssanLegL,
    OssanLegR,
    OssanTorso,
    OssanHead,
    OssanArm,
    OssanHand,
    OssanShoulder,
    Crown,
    Banner,
    GateArch,
    StairBlock,
    Girder,
    VaultHouse,
    SealDoor,
    RunePlate,
    // Lived-in props (see props.rs).
    Barrel,
    CrateBox,
    Sack,
    Bedroll,
    CookPot,
    Cart,
    Table,
    Chair,
    Rowboat,
    Offering,
    Doll,
    Boots,
    ClothLine,
    TallyStone,
    ToySword,
}

impl Model {
    pub const ALL: [Model; 90] = [
        Model::WalkerBody, Model::WalkerHead, Model::WalkerArm, Model::WalkerLeg, Model::Eyes,
        Model::WizardRobe, Model::WizardHood, Model::WizardArm, Model::WizardStaff, Model::Lantern, Model::Flame,
        Model::BrannocTorso, Model::BrannocHelm, Model::BrannocArm, Model::BrannocLeg, Model::BrannocShield, Model::BrannocSword,
        Model::WrenBody, Model::WrenHead, Model::WrenArm, Model::WrenLeg, Model::Rat,
        Model::HollowBody, Model::HollowWing, Model::Soldier, Model::Watcher,
        Model::Tree0, Model::Tree1, Model::Tree2, Model::Tree3, Model::Rock0, Model::Rock1, Model::Rock2, Model::Rock3,
        Model::Tent, Model::Log, Model::FireStone, Model::StandingStone, Model::LampPost,
        Model::SwordBlade, Model::SwordShard, Model::SwordHilt, Model::SwordGuard, Model::SpearShaftA, Model::SpearShaftB, Model::SpearHead, Model::KeepWall, Model::Brazier, Model::BrokenSpear, Model::BoltEast, Model::BoltWest, Model::StallWarm, Model::StallCool, Model::Well, Model::PierLong, Model::PierShort, Model::PierEnd, Model::ShieldBoss, Model::ShieldInlay, Model::ShieldRim, Model::OssanLegL, Model::OssanLegR, Model::OssanTorso, Model::OssanHead, Model::OssanArm, Model::OssanHand, Model::OssanShoulder, Model::Crown, Model::Banner, Model::GateArch, Model::StairBlock, Model::Girder, Model::VaultHouse, Model::SealDoor, Model::RunePlate,
        Model::Barrel, Model::CrateBox, Model::Sack, Model::Bedroll, Model::CookPot, Model::Cart, Model::Table, Model::Chair, Model::Rowboat, Model::Offering, Model::Doll, Model::Boots, Model::ClothLine, Model::TallyStone, Model::ToySword,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn mesh(self) -> MeshData {
        match self {
            Model::WalkerBody => walker_body(),
            Model::WalkerHead => walker_head(),
            Model::WalkerArm => limb_arm([0.15, 0.27, 0.33], [0.62, 0.55, 0.5], 0.62, 0.062, 0.05),
            Model::WalkerLeg => limb_leg([0.13, 0.12, 0.14], [0.2, 0.15, 0.12], 0.8, 0.075, 0.06, 0.13),
            Model::Eyes => eyes(0.052, 0.04, 0.0),
            Model::WizardRobe => wizard_robe(),
            Model::WizardHood => wizard_hood(),
            Model::WizardArm => wizard_arm(),
            Model::WizardStaff => wizard_staff(),
            Model::Lantern => lantern(),
            Model::Flame => flame(),
            Model::BrannocTorso => brannoc_torso(),
            Model::BrannocHelm => brannoc_helm(),
            Model::BrannocArm => limb_arm([0.45, 0.47, 0.54], [0.3, 0.2, 0.15], 0.8, 0.12, 0.1),
            Model::BrannocLeg => limb_leg([0.32, 0.26, 0.22], [0.2, 0.15, 0.12], 0.95, 0.16, 0.12, 0.16),
            Model::BrannocShield => brannoc_shield(),
            Model::BrannocSword => brannoc_sword(),
            Model::WrenBody => wren_body(),
            Model::WrenHead => wren_head(),
            Model::WrenArm => limb_arm([0.45, 0.3, 0.2], [0.72, 0.6, 0.55], 0.42, 0.05, 0.04),
            Model::WrenLeg => limb_leg([0.3, 0.2, 0.15], [0.18, 0.12, 0.1], 0.4, 0.055, 0.045, 0.08),
            Model::Rat => rat(),
            Model::HollowBody => hollow_body(),
            Model::HollowWing => hollow_wing(),
            Model::Soldier => soldier(),
            Model::Watcher => watcher(),
            Model::Tree0 => tree(11),
            Model::Tree1 => tree(23),
            Model::Tree2 => tree(37),
            Model::Tree3 => tree(51),
            Model::Rock0 => rock(5, 1.0),
            Model::Rock1 => rock(17, 0.8),
            Model::Rock2 => rock(29, 1.3),
            Model::Rock3 => rock(41, 0.6),
            Model::Tent => tent(),
            Model::Log => log(),
            Model::FireStone => fire_stone(),
            Model::StandingStone => standing_stone(),
            Model::LampPost => lamp_post(),
            Model::SwordBlade => crate::landmarks::sword_blade(),
            Model::SwordShard => crate::landmarks::sword_shard(),
            Model::SwordHilt => crate::landmarks::sword_hilt(),
            Model::SwordGuard => crate::landmarks::sword_guard(),
            Model::SpearShaftA => crate::landmarks::spear_shaft(24.0, false, true),
            Model::SpearShaftB => crate::landmarks::spear_shaft(76.0, true, false),
            Model::SpearHead => crate::landmarks::spear_head(),
            Model::KeepWall => crate::landmarks::keep_wall(),
            Model::Brazier => crate::landmarks::brazier(),
            Model::BrokenSpear => crate::landmarks::broken_spear(),
            Model::BoltEast => crate::landmarks::bolt_half(true),
            Model::BoltWest => crate::landmarks::bolt_half(false),
            Model::StallWarm => crate::landmarks::market_stall(true),
            Model::StallCool => crate::landmarks::market_stall(false),
            Model::Well => crate::landmarks::well(),
            Model::PierLong => crate::landmarks::pier(30.0),
            Model::PierShort => crate::landmarks::pier(12.0),
            Model::PierEnd => crate::landmarks::pier(38.0),
            Model::ShieldBoss => crate::landmarks::shield_boss(),
            Model::ShieldInlay => crate::landmarks::shield_inlay(),
            Model::ShieldRim => crate::landmarks::shield_rim(),
            Model::OssanLegL => crate::landmarks::ossan_leg(-26.0),
            Model::OssanLegR => crate::landmarks::ossan_leg(26.0),
            Model::OssanTorso => crate::landmarks::ossan_torso(),
            Model::OssanHead => crate::landmarks::ossan_head(),
            Model::OssanArm => crate::landmarks::ossan_arm(),
            Model::OssanHand => crate::landmarks::ossan_hand(),
            Model::OssanShoulder => crate::landmarks::ossan_shoulder(),
            Model::Crown => crate::landmarks::crown(),
            Model::Banner => crate::landmarks::banner(),
            Model::GateArch => crate::landmarks::gate_arch(),
            Model::StairBlock => crate::landmarks::stair_block(),
            Model::Girder => crate::landmarks::girder(),
            Model::VaultHouse => crate::landmarks::vault_house(),
            Model::SealDoor => crate::landmarks::seal_door(),
            Model::RunePlate => crate::landmarks::rune_plate(),
            Model::Barrel => crate::props::barrel(),
            Model::CrateBox => crate::props::crate_box(),
            Model::Sack => crate::props::sack(),
            Model::Bedroll => crate::props::bedroll(),
            Model::CookPot => crate::props::cook_pot(),
            Model::Cart => crate::props::cart(),
            Model::Table => crate::props::table(),
            Model::Chair => crate::props::chair(),
            Model::Rowboat => crate::props::rowboat(),
            Model::Offering => crate::props::offering(),
            Model::Doll => crate::props::doll(),
            Model::Boots => crate::props::boots(),
            Model::ClothLine => crate::props::cloth_line(),
            Model::TallyStone => crate::props::tally_stone(),
            Model::ToySword => crate::props::toy_sword(),
        }
    }
}

// ---- small helpers -------------------------------------------------------

fn ring(n: usize) -> Vec<Vec2> {
    (0..n).map(|i| { let a = i as f32 / n as f32 * std::f32::consts::TAU; Vec2::new(a.cos(), a.sin()) }).collect()
}

fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn t(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_translation(Vec3::new(x, y, z))
}

/// Cloth folds: a radial multiplier with a few waves, fading toward the top.
fn folds(n: f32, amp: f32, phase: f32) -> impl Fn(f32, f32) -> f32 {
    move |a, v| 1.0 + amp * (1.0 - v).powf(0.8) * ((a * n + phase).sin() * 0.7 + (a * (n * 1.9) + phase * 2.0).sin() * 0.3)
}

// ---- shared limbs ---------------------------------------------------------

/// An arm hanging from the shoulder (origin) along -Y: sleeve and a hand.
fn limb_arm(sleeve: [f32; 3], skin: [f32; 3], len: f32, r0: f32, r1: f32) -> MeshData {
    let mut b = Builder::new();
    b.paint(move |p| lerp3(mul3(sleeve, 1.0), mul3(sleeve, 0.75), (-p.y / len).clamp(0.0, 1.0)));
    let elbow = v3(0.0, -len * 0.5, -len * 0.045);
    b.tube(&[v3(0.0, r0 * 0.4, 0.0), elbow, v3(0.0, -len * 0.84, -len * 0.08)], move |t| r0 + (r1 * 1.15 - r0) * t, 8);
    b.color(skin);
    b.at(t(0.0, -len * 0.92, -len * 0.085), |b| {
        b.blob(v3(r1 * 1.25, r1 * 1.6, r1 * 1.05), 8, 6, None);
    });
    b.finish()
}

/// A leg hanging from the hip (origin): trouser, shin and a boot.
fn limb_leg(cloth: [f32; 3], boot: [f32; 3], len: f32, r0: f32, r1: f32, foot: f32) -> MeshData {
    let mut b = Builder::new();
    b.color(cloth);
    b.tube(&[v3(0.0, 0.0, 0.0), v3(0.0, -len * 0.5, -len * 0.02), v3(0.0, -len * 0.9, 0.0)], move |t| r0 + (r1 - r0) * t, 8);
    b.color(boot);
    b.at(t(0.0, -len * 0.93, -foot * 0.3), |b| {
        b.blob(v3(r1 * 1.55, r1 * 1.5, foot), 10, 7, None);
    });
    // Boot cuff.
    b.at(t(0.0, -len * 0.84, 0.0), |b| {
        b.lathe(&[(0.0, -0.03), (r1 * 1.5, -0.03), (r1 * 1.55, 0.04), (0.0, 0.04)], 10, |_, _| 1.0);
    });
    b.finish()
}

/// Two small glowing eyes, centred on the origin.
fn eyes(sep: f32, size: f32, _unused: f32) -> MeshData {
    let mut b = Builder::new();
    b.color([0.45, 0.8, 1.0]);
    for sx in [-1.0f32, 1.0] {
        b.at(t(sx * sep, 0.0, 0.0), |b| {
            b.blob(v3(size, size * 0.7, size * 0.5), 6, 5, None);
        });
    }
    b.finish()
}

// ---- the Walker ------------------------------------------------------------
// Reference: Wander (Shadow of the Colossus): plain tunic, belts, a flowing
// cape and strapped boots; here a hooded travelling coat in cold teal.

fn walker_body() -> MeshData {
    let coat = [0.15, 0.27, 0.33];
    let cape = [0.10, 0.19, 0.25];
    let mut b = Builder::new();
    b.paint(move |p| lerp3(mul3(coat, 0.65), coat, ((p.y - 0.45) / 0.9).clamp(0.0, 1.0)));
    b.at(Mat4::from_scale(v3(1.12, 1.0, 0.85)), |b| {
        b.lathe(&[(0.0, 0.46), (0.40, 0.46), (0.37, 0.7), (0.27, 1.0), (0.25, 1.22), (0.31, 1.42), (0.2, 1.56), (0.0, 1.58)], 22, folds(6.0, 0.05, 0.4));
    });
    // Belt with a small plate.
    b.color([0.27, 0.18, 0.12]);
    b.at(Mat4::from_translation(v3(0.0, 1.03, 0.0)) * Mat4::from_scale(v3(1.12, 1.0, 0.85)), |b| {
        b.lathe(&[(0.0, -0.04), (0.268, -0.04), (0.278, 0.0), (0.268, 0.05), (0.0, 0.05)], 22, |_, _| 1.0);
    });
    b.color([0.55, 0.7, 0.75]);
    b.at(t(0.0, 1.04, -0.235), |b| {
        b.rounded_box(v3(0.1, 0.1, 0.03), 0.3, 8);
    });
    // Scarf: a collar and a tail down the back.
    b.color([0.6, 0.46, 0.36]);
    b.at(t(0.0, 1.5, 0.0) * Mat4::from_scale(v3(1.1, 1.0, 0.9)), |b| {
        b.lathe(&[(0.0, -0.07), (0.2, -0.07), (0.25, 0.02), (0.21, 0.11), (0.0, 0.11)], 16, |_, _| 1.0);
    });
    b.tube(&[v3(0.06, 1.5, 0.19), v3(0.13, 1.2, 0.26), v3(0.1, 0.92, 0.3), v3(0.18, 0.66, 0.28)], |t| 0.06 * (1.0 - 0.35 * t), 6);
    // Satchel on the hip with a strap across the chest.
    b.color([0.3, 0.21, 0.15]);
    b.at(t(-0.36, 0.86, 0.04), |b| {
        b.rounded_box(v3(0.16, 0.24, 0.3), 0.3, 8);
    });
    b.tube(&[v3(0.2, 1.52, -0.12), v3(0.0, 1.3, -0.24), v3(-0.3, 1.0, -0.12)], |_| 0.028, 5);
    // The cape: hangs from the shoulders, ragged at the hem, sways behind.
    b.paint(move |p| lerp3(mul3(cape, 0.5), cape, ((p.y - 0.2) / 1.3).clamp(0.0, 1.0)));
    b.cloth(14, 10, move |u, v| {
        let x = (u - 0.5) * (0.62 + 0.3 * v);
        let hem = 1.46 - (0.82 + 0.1 * ((u * 9.0).sin() * (u * 5.0 + 1.0).cos())) * v;
        let z = 0.17 + 0.2 * v * v + 0.05 * (u * 6.0).sin() * v;
        Vec3::new(x * 1.3, hem, z)
    });
    b.finish()
}

fn walker_head() -> MeshData {
    let hood = [0.12, 0.22, 0.28];
    let mut b = Builder::new();
    b.paint(move |p| lerp3(mul3(hood, 0.7), mul3(hood, 1.15), ((p.y - 1.5) / 0.4).clamp(0.0, 1.0)));
    b.at(t(0.0, 1.71, 0.02), |b| {
        b.blob(v3(0.205, 0.245, 0.225), 16, 10, Some((0.03, 3)));
    });
    // The hood falls to a point at the back and gathers at the shoulders.
    b.tube(&[v3(0.0, 1.78, 0.14), v3(0.0, 1.7, 0.3), v3(0.0, 1.5, 0.4)], |t| 0.15 * (1.0 - t * 0.95), 8);
    b.at(t(0.0, 1.52, 0.0), |b| {
        b.lathe(&[(0.0, -0.05), (0.27, -0.05), (0.29, 0.02), (0.22, 0.1), (0.0, 0.12)], 16, folds(5.0, 0.04, 1.0));
    });
    // Brow of the hood and the shadowed face.
    b.color(mul3(hood, 1.25));
    b.at(t(0.0, 1.85, -0.13), |b| {
        b.blob(v3(0.17, 0.065, 0.1), 12, 6, None);
    });
    b.color([0.03, 0.04, 0.06]);
    b.at(t(0.0, 1.7, -0.115), |b| {
        b.blob(v3(0.135, 0.165, 0.13), 14, 8, None);
    });
    b.color([0.64, 0.58, 0.56]);
    b.at(t(0.0, 1.6, -0.19), |b| {
        b.blob(v3(0.06, 0.05, 0.04), 8, 6, None);
    });
    b.finish()
}

// ---- the Lantern Wizard ------------------------------------------------------
// Reference: hooded lantern-keepers and mystic wanderers from fantasy character
// sheets: a tall bell-shaped robe, a deep pointed cowl, a long beard, a gnarled
// staff with a hooked top for the lantern.

fn wizard_robe() -> MeshData {
    let robe = [0.14, 0.13, 0.36];
    let trim = [0.72, 0.56, 0.26];
    let mut b = Builder::new();
    b.paint(move |p| {
        let base = lerp3(mul3(robe, 0.6), robe, (p.y / 1.6).clamp(0.0, 1.0));
        if p.y < 0.07 { trim } else { base }
    });
    b.lathe(&[(0.0, 0.0), (0.84, 0.0), (0.82, 0.09), (0.64, 0.7), (0.42, 1.4), (0.36, 1.8), (0.43, 2.1), (0.32, 2.28), (0.0, 2.32)], 26, folds(8.0, 0.08, 0.2));
    // Shoulder mantle with a gold edge.
    b.paint(move |p| if p.y < 1.98 { trim } else { mul3(robe, 0.75) });
    b.at(t(0.0, 0.0, 0.0), |b| {
        b.lathe(&[(0.0, 2.34), (0.5, 2.3), (0.66, 2.12), (0.64, 1.98), (0.3, 2.0), (0.0, 2.0)], 24, folds(6.0, 0.05, 1.1));
    });
    // Rope sash with a tail.
    b.color([0.6, 0.5, 0.32]);
    b.lathe(&[(0.0, 1.31), (0.375, 1.3), (0.385, 1.36), (0.375, 1.42), (0.0, 1.43)], 20, |_, _| 1.0);
    b.tube(&[v3(0.2, 1.35, -0.32), v3(0.28, 1.0, -0.42), v3(0.25, 0.55, -0.5)], |t| 0.05 * (1.0 - 0.5 * t), 6);
    // Moon-scratched clasp.
    b.color([0.85, 0.82, 0.7]);
    b.at(t(0.0, 2.08, -0.5), |b| {
        b.blob(v3(0.08, 0.08, 0.04), 8, 6, None);
    });
    b.finish()
}

fn wizard_hood() -> MeshData {
    let robe = [0.12, 0.11, 0.3];
    let mut b = Builder::new();
    b.paint(move |p| lerp3(mul3(robe, 0.8), mul3(robe, 1.2), ((p.y - 2.3) / 1.2).clamp(0.0, 1.0)));
    // A deep cowl that rises, bends back and ends in a drooping point.
    // (For a vertical path the outline's x is front-back and y is side-to-side.)
    b.sweep(
        &[v3(0.0, 2.2, 0.02), v3(0.0, 2.7, 0.0), v3(0.0, 3.15, 0.1), v3(0.0, 3.5, 0.32), v3(0.0, 3.55, 0.62)],
        &ring(16),
        |t| Vec2::new(0.4 * (1.0 - t * 0.55) * (1.0 - t * t * t), 0.32 * (1.0 - t * 0.45) * (1.0 - t * t * t)),
        20,
    );
    // The dark hollow of the face and the long beard.
    b.color([0.02, 0.02, 0.04]);
    b.at(t(0.0, 2.72, -0.15), |b| {
        b.blob(v3(0.2, 0.26, 0.17), 14, 10, None);
    });
    b.color([0.82, 0.82, 0.88]);
    b.tube(&[v3(0.0, 2.58, -0.25), v3(0.0, 2.2, -0.36), v3(0.0, 1.86, -0.34), v3(0.0, 1.62, -0.3)], |t| 0.15 * (1.0 - 0.8 * t), 8);
    b.finish()
}

fn wizard_arm() -> MeshData {
    let robe = [0.14, 0.13, 0.36];
    let mut b = Builder::new();
    b.paint(move |p| lerp3(robe, mul3(robe, 0.7), (-p.y / 1.0).clamp(0.0, 1.0)));
    // A wide bell sleeve.
    b.tube(&[v3(0.0, 0.1, 0.0), v3(0.0, -0.45, -0.06), v3(0.0, -0.85, -0.12)], |t| 0.13 + 0.12 * t * t, 10);
    b.color([0.74, 0.66, 0.62]);
    b.at(t(0.0, -0.95, -0.14), |b| {
        b.blob(v3(0.07, 0.1, 0.06), 8, 6, None);
    });
    b.finish()
}

fn wizard_staff() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.2, 0.14, 0.1], [0.34, 0.25, 0.18], vnoise(p * 6.0, 2)));
    b.tube(
        &[v3(0.0, 0.0, 0.0), v3(0.02, 1.2, 0.0), v3(-0.02, 2.4, 0.01), v3(0.0, 3.1, 0.0), v3(0.12, 3.45, 0.0), v3(0.34, 3.5, 0.0), v3(0.5, 3.36, 0.0)],
        |t| 0.055 - 0.02 * t + 0.01 * (t * 25.0).sin().abs(),
        8,
    );
    // Knots and a bound grip.
    b.color([0.14, 0.1, 0.08]);
    for y in [1.35f32, 1.5, 1.65] {
        b.at(t(0.0, y, 0.0), |b| {
            b.lathe(&[(0.0, -0.02), (0.075, -0.02), (0.075, 0.02), (0.0, 0.02)], 8, |_, _| 1.0);
        });
    }
    b.finish()
}

fn lantern() -> MeshData {
    // Origin at the hanging ring; the cage hangs below it.
    let mut b = Builder::new();
    b.color([0.1, 0.1, 0.13]);
    b.at(t(0.0, -0.08, 0.0), |b| {
        b.lathe(&[(0.0, 0.0), (0.2, -0.03), (0.17, -0.1), (0.04, -0.14), (0.0, -0.14)], 10, |_, _| 1.0);
    });
    b.tube(&[v3(0.0, 0.0, 0.0), v3(0.0, 0.08, 0.0)], |_| 0.02, 5);
    for i in 0..4 {
        let a = i as f32 / 4.0 * std::f32::consts::TAU + 0.78;
        b.tube(&[v3(a.cos() * 0.17, -0.12, a.sin() * 0.17), v3(a.cos() * 0.17, -0.5, a.sin() * 0.17)], |_| 0.013, 4);
    }
    b.at(t(0.0, -0.52, 0.0), |b| {
        b.lathe(&[(0.0, 0.0), (0.2, 0.0), (0.2, -0.03), (0.0, -0.05)], 10, |_, _| 1.0);
    });
    // Frosted glass.
    b.color([0.9, 0.78, 0.55]);
    b.at(t(0.0, -0.32, 0.0), |b| {
        b.lathe(&[(0.0, 0.2), (0.14, 0.17), (0.16, 0.0), (0.12, -0.17), (0.0, -0.2)], 10, |_, _| 1.0);
    });
    b.finish()
}

fn flame() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([1.0, 0.42, 0.12], [1.0, 0.92, 0.55], (p.y / 1.1).clamp(0.0, 1.0)));
    b.lathe(&[(0.0, 0.0), (0.16, 0.05), (0.22, 0.24), (0.15, 0.6), (0.07, 0.92), (0.0, 1.2)], 10, |a, v| 1.0 + 0.12 * (a * 3.0).sin() * v);
    b.finish()
}

// ---- Brannoc -----------------------------------------------------------------
// Reference: heavy greathelm knights (Dark Souls / Berserk): a barrel chest of
// plate over a worn tabard, round pauldrons, a visored helm, a kite shield.

fn brannoc_torso() -> MeshData {
    let steel = [0.46, 0.48, 0.55];
    let tabard = [0.34, 0.13, 0.11];
    let leather = [0.3, 0.2, 0.15];
    let mut b = Builder::new();
    // Cuirass.
    b.paint(move |p| lerp3(mul3(steel, 0.7), steel, ((p.y - 1.0) / 0.8).clamp(0.0, 1.0)));
    b.at(Mat4::from_scale(v3(1.18, 1.0, 0.82)), |b| {
        b.lathe(&[(0.0, 1.0), (0.3, 1.0), (0.34, 1.2), (0.42, 1.5), (0.4, 1.72), (0.27, 1.86), (0.0, 1.9)], 22, |_, _| 1.0);
    });
    // Breastplate ridge.
    b.color(mul3(steel, 1.2));
    b.tube(&[v3(0.0, 1.78, -0.33), v3(0.0, 1.5, -0.37), v3(0.0, 1.1, -0.3)], |_| 0.03, 6);
    // Gorget.
    b.color(mul3(steel, 0.85));
    b.at(t(0.0, 1.88, 0.0), |b| {
        b.lathe(&[(0.0, -0.05), (0.26, -0.05), (0.2, 0.1), (0.0, 0.12)], 16, |_, _| 1.0);
    });
    // Pauldrons: layered plates.
    for sx in [-1.0f32, 1.0] {
        b.color(steel);
        b.at(t(sx * 0.58, 1.74, 0.0) * Mat4::from_rotation_z(-sx * 0.3), |b| {
            b.blob(v3(0.27, 0.17, 0.25), 14, 8, None);
        });
        b.color(mul3(steel, 0.8));
        b.at(t(sx * 0.62, 1.64, 0.0) * Mat4::from_rotation_z(-sx * 0.3), |b| {
            b.blob(v3(0.3, 0.1, 0.27), 14, 6, None);
        });
    }
    // Belt and the skirt of tabard cloth, split front and back.
    b.color(leather);
    b.at(Mat4::from_scale(v3(1.18, 1.0, 0.82)), |b| {
        b.lathe(&[(0.0, 0.96), (0.32, 0.96), (0.33, 1.06), (0.0, 1.07)], 22, |_, _| 1.0);
    });
    b.color([0.7, 0.62, 0.3]);
    b.at(t(0.0, 1.01, -0.28), |b| {
        b.rounded_box(v3(0.12, 0.1, 0.04), 0.3, 8);
    });
    b.paint(move |p| lerp3(tabard, mul3(tabard, 0.6), ((1.0 - p.y) / 0.7).clamp(0.0, 1.0)));
    for (z, sign) in [(-0.3f32, -1.0f32), (0.3, 1.0)] {
        b.cloth(8, 8, move |u, v| {
            let x = (u - 0.5) * (0.5 + 0.2 * v);
            let y = 1.02 - v * 0.62 - 0.04 * (u * 7.0).sin().abs() * v;
            Vec3::new(x, y, z + sign * 0.06 * v)
        });
    }
    // Bedroll across the back.
    b.color([0.3, 0.26, 0.2]);
    b.tube(&[v3(-0.45, 1.72, 0.36), v3(0.0, 1.78, 0.4), v3(0.45, 1.72, 0.36)], |_| 0.11, 8);
    b.finish()
}

fn brannoc_helm() -> MeshData {
    let steel = [0.5, 0.52, 0.6];
    let mut b = Builder::new();
    b.paint(move |p| lerp3(mul3(steel, 0.75), mul3(steel, 1.1), ((p.y - 1.8) / 0.5).clamp(0.0, 1.0)));
    b.at(t(0.0, 2.04, 0.0), |b| {
        b.lathe(&[(0.0, -0.26), (0.2, -0.25), (0.26, -0.1), (0.275, 0.08), (0.24, 0.22), (0.13, 0.3), (0.0, 0.32)], 22, |a, v| 1.0 + 0.03 * (a * 2.0).cos() * (1.0 - v));
    });
    // Visor slit, breath holes and a brow ridge.
    b.color([0.01, 0.01, 0.02]);
    b.at(t(0.0, 2.07, -0.255), |b| {
        b.rounded_box(v3(0.3, 0.035, 0.06), 0.3, 8);
    });
    for i in 0..5 {
        b.at(t(-0.13 + i as f32 * 0.065, 1.93, -0.245), |b| {
            b.blob(v3(0.012, 0.012, 0.02), 5, 4, None);
        });
    }
    b.color(mul3(steel, 1.2));
    b.tube(&[v3(0.0, 2.34, -0.2), v3(0.0, 2.36, 0.0), v3(0.0, 2.2, 0.26)], |_| 0.02, 5);
    b.finish()
}

fn brannoc_shield() -> MeshData {
    // A kite shield, origin at its centre, facing -Z.
    let mut b = Builder::new();
    b.paint(|p| {
        let rim = (p.x.abs() > 0.34 - 0.06 - p.y.max(0.0) * 0.1) || p.y < -0.5;
        if rim { [0.5, 0.5, 0.56] } else { lerp3([0.28, 0.1, 0.09], [0.4, 0.16, 0.12], vnoise(p * 5.0, 1)) }
    });
    b.cloth(10, 12, |u, v| {
        let w = 0.36 * (1.0 - 0.75 * v.powf(2.4));
        let x = (u - 0.5) * 2.0 * w;
        let y = 0.6 - v * 1.25;
        Vec3::new(x, y, -0.05 * (1.0 - (x / 0.4).powi(2)))
    });
    b.color([0.62, 0.62, 0.68]);
    b.at(t(0.0, 0.18, -0.07), |b| {
        b.blob(v3(0.1, 0.1, 0.05), 10, 6, None);
    });
    b.finish()
}

fn brannoc_sword() -> MeshData {
    // Sheathed at the hip; origin at the hilt, blade down +Y... pointing down -Y.
    let mut b = Builder::new();
    b.color([0.22, 0.14, 0.1]);
    b.tube(&[v3(0.0, -0.1, 0.0), v3(0.0, -0.6, 0.0), v3(0.0, -1.05, 0.0)], |t| 0.05 * (1.0 - 0.4 * t), 6);
    b.color([0.7, 0.6, 0.3]);
    b.at(t(0.0, -0.1, 0.0), |b| {
        b.rounded_box(v3(0.34, 0.05, 0.07), 0.3, 8);
    });
    b.color([0.25, 0.17, 0.12]);
    b.tube(&[v3(0.0, 0.0, 0.0), v3(0.0, 0.2, 0.0)], |_| 0.03, 6);
    b.color([0.7, 0.6, 0.3]);
    b.at(t(0.0, 0.22, 0.0), |b| {
        b.blob(v3(0.05, 0.05, 0.05), 8, 6, None);
    });
    b.finish()
}

// ---- Wren and Crumb ----------------------------------------------------------
// Reference: Ico / Yorda's small, slight frame; an oversized coat, a long red
// scarf and a satchel, with a rat on the shoulder.

fn wren_body() -> MeshData {
    let coat = [0.45, 0.3, 0.2];
    let mut b = Builder::new();
    b.paint(move |p| lerp3(mul3(coat, 0.7), coat, ((p.y - 0.28) / 0.7).clamp(0.0, 1.0)));
    b.at(Mat4::from_scale(v3(1.1, 1.0, 0.9)), |b| {
        b.lathe(&[(0.0, 0.3), (0.31, 0.3), (0.29, 0.55), (0.2, 0.8), (0.19, 0.95), (0.22, 1.0), (0.12, 1.06), (0.0, 1.07)], 18, folds(5.0, 0.06, 0.8));
    });
    // Belt of rope, and the big scarf.
    b.color([0.6, 0.5, 0.35]);
    b.at(Mat4::from_translation(v3(0.0, 0.66, 0.0)) * Mat4::from_scale(v3(1.1, 1.0, 0.9)), |b| {
        b.lathe(&[(0.0, -0.025), (0.235, -0.025), (0.24, 0.0), (0.235, 0.025), (0.0, 0.03)], 16, |_, _| 1.0);
    });
    b.color([0.62, 0.2, 0.17]);
    b.at(t(0.0, 1.03, 0.0), |b| {
        b.lathe(&[(0.0, -0.06), (0.2, -0.06), (0.24, 0.02), (0.2, 0.1), (0.0, 0.1)], 14, |_, _| 1.0);
    });
    b.tube(&[v3(0.08, 1.02, 0.16), v3(0.2, 0.8, 0.22), v3(0.14, 0.5, 0.26), v3(0.24, 0.26, 0.22), v3(0.2, 0.1, 0.2)], |t| 0.048, 6);
    // Satchel.
    b.color([0.34, 0.26, 0.18]);
    b.at(t(0.27, 0.5, 0.0), |b| {
        b.rounded_box(v3(0.12, 0.2, 0.26), 0.3, 8);
    });
    b.tube(&[v3(-0.1, 1.0, -0.15), v3(0.0, 0.8, -0.2), v3(0.22, 0.58, -0.12)], |_| 0.022, 5);
    b.finish()
}

fn wren_head() -> MeshData {
    let mut b = Builder::new();
    b.color([0.76, 0.64, 0.58]);
    b.at(t(0.0, 1.17, 0.0), |b| {
        b.blob(v3(0.115, 0.13, 0.115), 14, 10, None);
    });
    // Tangled dark hair: a cap and tufts.
    b.paint(|p| lerp3([0.16, 0.1, 0.07], [0.3, 0.2, 0.12], vnoise(p * 14.0, 4)));
    b.at(t(0.0, 1.22, 0.03), |b| {
        b.blob(v3(0.13, 0.11, 0.13), 14, 8, Some((0.1, 6)));
    });
    for i in 0..7 {
        let a = i as f32 / 7.0 * std::f32::consts::TAU;
        b.tube(&[v3(a.cos() * 0.08, 1.28, a.sin() * 0.08), v3(a.cos() * 0.15, 1.31, a.sin() * 0.15), v3(a.cos() * 0.2, 1.27, a.sin() * 0.2)], |t| 0.03 * (1.0 - t * 0.9), 5);
    }
    b.finish()
}

fn rat() -> MeshData {
    let fur = [0.34, 0.31, 0.32];
    let mut b = Builder::new();
    b.color(fur);
    b.blob(v3(0.075, 0.065, 0.12), 10, 7, None);
    b.at(t(0.0, 0.03, -0.12), |b| {
        b.blob(v3(0.045, 0.045, 0.07), 8, 6, None);
    });
    b.color([0.8, 0.6, 0.6]);
    b.at(t(0.0, 0.03, -0.19), |b| {
        b.blob(v3(0.012, 0.012, 0.012), 5, 4, None);
    });
    for sx in [-1.0f32, 1.0] {
        b.color([0.7, 0.55, 0.55]);
        b.at(t(sx * 0.035, 0.08, -0.1), |b| {
            b.blob(v3(0.025, 0.03, 0.01), 6, 5, None);
        });
    }
    b.color([0.7, 0.55, 0.55]);
    b.tube(&[v3(0.0, 0.0, 0.1), v3(0.04, -0.02, 0.22), v3(-0.03, 0.02, 0.32)], |t| 0.012 * (1.0 - t * 0.7), 4);
    b.finish()
}

// ---- the Hollow ---------------------------------------------------------------
// Reference: forest-spirit and wisp designs: a pale mask, a body that thins to
// smoke, and great pale-violet wings that are mostly light.

fn hollow_body() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.28, 0.26, 0.42], [0.52, 0.5, 0.68], ((p.y + 0.2) / 2.3).clamp(0.0, 1.0)));
    b.sweep(
        &[v3(0.0, 2.1, 0.0), v3(0.0, 1.5, 0.04), v3(0.0, 0.9, 0.22), v3(0.0, 0.3, 0.55), v3(0.0, -0.1, 0.95)],
        &ring(12),
        |t| Vec2::splat(0.27 * (1.0 - t).powf(0.6) + 0.04),
        18,
    );
    // Ribbons of smoke trailing from the shoulders.
    for i in 0..5 {
        let a = (i as f32 - 2.0) * 0.5;
        b.cloth(4, 10, move |u, v| {
            let w = 0.05 * (1.0 - v * 0.8);
            Vec3::new(a * 0.3 + (u - 0.5) * 2.0 * w + (v * 5.0 + a).sin() * 0.07 * v, 1.85 - v * 1.5, 0.12 + 0.35 * v * v)
        });
    }
    // The mask, with hollow eyes, and a crown of thin antlers.
    b.color([0.76, 0.76, 0.86]);
    b.at(t(0.0, 2.34, -0.04), |b| {
        b.blob(v3(0.19, 0.26, 0.17), 14, 10, None);
    });
    b.color([0.02, 0.02, 0.05]);
    for sx in [-1.0f32, 1.0] {
        b.at(t(sx * 0.08, 2.38, -0.185), |b| {
            b.blob(v3(0.045, 0.07, 0.03), 8, 6, None);
        });
    }
    b.color([0.6, 0.6, 0.72]);
    for sx in [-1.0f32, 1.0] {
        b.tube(&[v3(sx * 0.1, 2.52, 0.0), v3(sx * 0.22, 2.78, 0.05), v3(sx * 0.2, 3.0, 0.12), v3(sx * 0.32, 3.12, 0.2)], |t| 0.025 * (1.0 - t * 0.8), 5);
        b.tube(&[v3(sx * 0.18, 2.74, 0.04), v3(sx * 0.34, 2.82, 0.0)], |t| 0.018 * (1.0 - t * 0.8), 4);
    }
    b.finish()
}

fn hollow_wing() -> MeshData {
    // Right wing from the root at the origin, flat in the XY plane, tip toward +X.
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.62, 0.6, 0.82], [0.32, 0.28, 0.5], (p.x / 1.9).clamp(0.0, 1.0)));
    b.cloth(16, 8, |u, v| {
        let x = u * 1.9;
        let lead = 0.5 * (u * std::f32::consts::PI * 0.8).sin() + 0.1;
        let trail = lead - (1.0 - u * 0.45) * 0.95 - 0.16 * (u * std::f32::consts::PI * 6.0).sin().abs() * u;
        let y = lead + (trail - lead) * v;
        Vec3::new(x, y, -0.1 * u * u + 0.05 * v)
    });
    b.color([0.58, 0.56, 0.74]);
    for k in 0..4 {
        let a = 0.1 + k as f32 * 0.22;
        b.tube(&[v3(0.0, 0.0, 0.0), v3(0.7 * (1.0 - a * 0.3), 0.18 - a * 0.7, -0.02), v3(1.5 * (1.0 - a * 0.5), 0.4 - a * 1.4, -0.07)], |t| 0.018 * (1.0 - t * 0.8), 4);
    }
    b.finish()
}

// ---- ghosts and watchers -----------------------------------------------------

/// A host soldier from the echoes: helmet, tunic, arms at the sides. Drawn as a
/// pale ghost, so what matters is the silhouette.
fn soldier() -> MeshData {
    let mut b = Builder::new();
    b.color([0.7, 0.8, 0.95]);
    b.at(Mat4::from_scale(v3(1.15, 1.0, 0.85)), |b| {
        b.lathe(&[(0.0, 0.5), (0.3, 0.5), (0.32, 0.9), (0.38, 1.35), (0.33, 1.58), (0.0, 1.62)], 14, |_, _| 1.0);
    });
    for sx in [-1.0f32, 1.0] {
        b.tube(&[v3(sx * 0.14, 0.55, 0.0), v3(sx * 0.15, 0.25, 0.0), v3(sx * 0.15, 0.0, -0.04)], |t| 0.1 - 0.03 * t, 7);
        b.tube(&[v3(sx * 0.44, 1.5, 0.0), v3(sx * 0.5, 1.15, -0.06), v3(sx * 0.46, 0.85, -0.2)], |t| 0.085 - 0.03 * t, 7);
        b.at(t(sx * 0.46, 1.58, 0.0), |b| {
            b.blob(v3(0.22, 0.12, 0.2), 10, 6, None);
        });
    }
    b.at(t(0.0, 1.8, 0.0), |b| {
        b.lathe(&[(0.0, -0.22), (0.17, -0.2), (0.21, -0.05), (0.2, 0.12), (0.1, 0.22), (0.0, 0.24)], 12, |_, _| 1.0);
    });
    b.at(t(0.0, 1.88, -0.2), |b| {
        b.rounded_box(v3(0.2, 0.03, 0.05), 0.3, 6);
    });
    b.finish()
}

/// The tall thin things that stand in the dark and watch. Reference: the
/// "faceless attendant" silhouettes of Team Ico: too long in the limb, too still.
fn watcher() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.04, 0.04, 0.07], [0.16, 0.16, 0.22], (p.y / 3.2).clamp(0.0, 1.0)));
    b.lathe(&[(0.0, 0.0), (0.42, 0.0), (0.34, 0.5), (0.2, 1.7), (0.17, 2.4), (0.26, 2.75), (0.2, 2.9), (0.0, 2.95)], 16, folds(5.0, 0.1, 0.3));
    b.color([0.1, 0.1, 0.14]);
    b.at(t(0.0, 3.12, -0.05), |b| {
        b.blob(v3(0.11, 0.22, 0.1), 12, 8, None);
    });
    for sx in [-1.0f32, 1.0] {
        b.tube(&[v3(sx * 0.26, 2.7, 0.0), v3(sx * 0.34, 1.7, -0.06), v3(sx * 0.3, 0.7, -0.1), v3(sx * 0.32, 0.3, -0.12)], |t| 0.07 - 0.03 * t, 6);
    }
    b.finish()
}

// ---- dressing ---------------------------------------------------------------

struct Lcg(u32);
impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 16_777_216.0
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

/// Dead, gnarled trees. Reference: twisted stylised dead-tree sets: a heavy
/// flared base with surface roots, a leaning trunk, a few long curling limbs.
fn tree(seed: u32) -> MeshData {
    let mut r = Lcg(seed.wrapping_mul(2654435761));
    let h = r.range(5.5, 8.0);
    let lean = Vec2::new(r.range(-0.5, 0.5), r.range(-0.5, 0.5));
    let mut b = Builder::new();
    b.paint(move |p| {
        let n = vnoise(p * 5.0 + Vec3::splat(seed as f32), seed);
        let base = lerp3([0.2, 0.17, 0.2], [0.11, 0.1, 0.13], (p.y / 7.0).clamp(0.0, 1.0));
        mul3(base, 0.8 + 0.4 * n)
    });
    // Trunk: S-curved, thick at the base, splitting at the top.
    let trunk: Vec<Vec3> = (0..=5)
        .map(|i| {
            let f = i as f32 / 5.0;
            v3(lean.x * f * f * 1.6 + (f * 5.0 + seed as f32).sin() * 0.2, h * f, lean.y * f * f * 1.6 + (f * 4.0).cos() * 0.15)
        })
        .collect();
    b.tube(&trunk, |t| 0.62 * (1.0 - t).powf(0.7) + 0.09 + 0.12 * (1.0 - t * 4.0).max(0.0), 7);
    // Roots.
    for i in 0..5 {
        let a = i as f32 / 5.0 * std::f32::consts::TAU + r.range(0.0, 0.8);
        let len = r.range(0.9, 1.6);
        b.tube(&[v3(a.cos() * 0.2, 0.6, a.sin() * 0.2), v3(a.cos() * len * 0.6, 0.3, a.sin() * len * 0.6), v3(a.cos() * len, -0.12, a.sin() * len)], |t| 0.2 * (1.0 - t * 0.85), 5);
    }
    // Limbs: curl out and up, with a twig or two.
    let limbs = r.range(3.0, 5.0) as usize;
    for i in 0..limbs {
        let f = r.range(0.4, 0.92);
        let at = sample(&trunk, f);
        let yaw = r.range(0.0, std::f32::consts::TAU) + i as f32 * 1.2;
        let out = v3(yaw.cos(), 0.0, yaw.sin());
        let len = r.range(1.6, 3.2) * (1.15 - f * 0.5);
        let p = [at, at + out * len * 0.35 + v3(0.0, len * 0.25, 0.0), at + out * len * 0.8 + v3(0.0, len * 0.55, 0.0), at + out * len * 1.05 + v3(0.0, len * 0.95, 0.0) + v3(0.0, 0.0, r.range(-0.3, 0.3))];
        b.tube(&p, |t| 0.16 * (1.0 - t * 0.9) + 0.015, 5);
        for k in 0..2 {
            let g = 0.45 + k as f32 * 0.3;
            let s = sample(&smooth_curve(&p, 3), g);
            let sd = (out + v3(r.range(-0.6, 0.6), 0.0, r.range(-0.6, 0.6))).normalize();
            b.tube(&[s, s + sd * len * 0.2 + v3(0.0, len * 0.15, 0.0), s + sd * len * 0.38 + v3(0.0, len * 0.4, 0.0)], |t| 0.07 * (1.0 - t) + 0.01, 4);
        }
    }
    // The broken crown.
    let top = *trunk.last().unwrap();
    b.tube(&[top - v3(0.0, 0.3, 0.0), top + v3(lean.x * 0.3, 0.7, lean.y * 0.3), top + v3(lean.x * 0.5, 1.4, lean.y * 0.5)], |t| 0.1 * (1.0 - t) + 0.01, 5);
    b.finish()
}

/// A faceted boulder with a mossy top. Reference: hand-faceted PS2-era rocks.
fn rock(seed: u32, k: f32) -> MeshData {
    let mut r = Lcg(seed.wrapping_mul(97531));
    let mut b = Builder::new();
    b.flat(true);
    b.paint(move |p| {
        let moss = (p.y / 0.9).clamp(0.0, 1.0) * 0.85;
        let base = [0.22, 0.23, 0.28];
        let m = lerp3(base, [0.14, 0.24, 0.19], moss * (0.5 + 0.5 * vnoise(p * 3.0, seed)));
        mul3(m, 0.85 + 0.3 * vnoise(p * 7.0, seed + 1))
    });
    b.at(t(0.0, 0.32 * k, 0.0) * Mat4::from_rotation_y(r.range(0.0, 6.28)), |b| {
        b.blob(v3(1.0 * k * r.range(0.9, 1.3), 0.72 * k, 0.9 * k * r.range(0.9, 1.3)), 8, 6, Some((0.32, seed)));
    });
    for i in 0..2 {
        let a = r.range(0.0, 6.28);
        let s = k * r.range(0.25, 0.5);
        b.at(t(a.cos() * 0.95 * k, s * 0.4, a.sin() * 0.95 * k), |b| {
            b.blob(v3(s, s * 0.7, s), 6, 5, Some((0.3, seed + 10 + i)));
        });
    }
    b.finish()
}

/// A low pitched canvas tent. Reference: patched expedition tents: a ridge
/// pole, canvas sagging between ties, a flap you can see into.
fn tent() -> MeshData {
    let mut b = Builder::new();
    b.flat(true);
    b.paint(|p| mul3(lerp3([0.2, 0.19, 0.22], [0.33, 0.29, 0.26], vnoise(p * 3.0, 8)), 0.85 + 0.3 * vnoise(p * 9.0, 9)));
    // Two canvas slopes meeting at a ridge, each sagging between the poles.
    for s in [-1.0f32, 1.0] {
        b.cloth(8, 8, move |u, v| {
            let z = (u - 0.5) * 4.4;
            let ridge = 2.1 - 0.12 * (1.0 - (z / 2.2).powi(2)) * 0.0 - 0.05 * (z * 1.7).sin().abs();
            let y = ridge * (1.0 - v) + 0.0 * v;
            let sag = 0.15 * (v * std::f32::consts::PI).sin() * (1.0 - (z / 2.3).powi(2)).max(0.0);
            Vec3::new(s * (0.0 + v * 1.7), y - sag, z * (1.0 - 0.1 * v))
        });
    }
    // Back wall and the open front flap.
    b.cloth(4, 4, |u, v| Vec3::new((u - 0.5) * 3.4, (1.0 - v) * 2.0 * (1.0 - (u - 0.5).abs() * 0.15) * (1.0 - (u - 0.5).abs() * 1.0).max(0.0) * 1.0, 2.15));
    b.color([0.05, 0.05, 0.07]);
    b.cloth(4, 4, |u, v| Vec3::new((u - 0.5) * 1.6 * (1.0 - v), v * 0.0 + (1.0 - v) * 1.8, -2.12));
    // Poles and ties.
    b.color([0.22, 0.15, 0.1]);
    b.tube(&[v3(0.0, 0.0, -2.3), v3(0.0, 2.2, -2.2)], |_| 0.05, 6);
    b.tube(&[v3(0.0, 2.15, -2.3), v3(0.0, 2.15, 2.3)], |_| 0.04, 6);
    b.tube(&[v3(0.0, 0.0, 2.3), v3(0.0, 2.2, 2.2)], |_| 0.05, 6);
    // Guy ropes and stakes.
    b.color([0.5, 0.42, 0.3]);
    for (x, z) in [(-2.6f32, -2.4f32), (2.6, -2.4), (-2.6, 2.4), (2.6, 2.4)] {
        b.tube(&[v3(x * 0.2, 1.8, z * 0.9), v3(x, 0.05, z)], |_| 0.012, 4);
    }
    b.finish()
}

/// A felled log lying along +X: tapered, with sawn rings at both ends and a stub of branch.
fn log() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| {
        let end = (p.x.abs() > 1.68) as u8 as f32;
        let bark = mul3(lerp3([0.2, 0.13, 0.09], [0.12, 0.08, 0.07], vnoise(p * 6.0, 3)), 0.9 + 0.2 * vnoise(p * 15.0, 5));
        lerp3(bark, [0.5, 0.38, 0.26], end)
    });
    b.tube(&[v3(-1.75, 0.0, 0.0), v3(-0.6, 0.02, 0.04), v3(0.7, -0.01, -0.03), v3(1.75, 0.03, 0.0)], |t| 0.44 - 0.07 * t + 0.02 * (t * 20.0).sin(), 9);
    b.paint(|_| [0.18, 0.12, 0.09]);
    b.tube(&[v3(0.3, 0.3, 0.0), v3(0.45, 0.6, 0.15), v3(0.6, 0.75, 0.2)], |t| 0.1 * (1.0 - t * 0.8), 5);
    b.finish()
}

/// A sooty fire-ring stone.
fn fire_stone() -> MeshData {
    let mut b = Builder::new();
    b.flat(true);
    b.paint(|p| mul3(lerp3([0.26, 0.26, 0.3], [0.08, 0.07, 0.08], (p.y / 0.5).clamp(0.0, 1.0) * 0.8), 0.85 + 0.3 * vnoise(p * 6.0, 2)));
    b.at(t(0.0, 0.2, 0.0), |b| {
        b.blob(v3(0.55, 0.38, 0.5), 7, 5, Some((0.25, 14)));
    });
    b.finish()
}

/// A hewn standing stone with a leaning, chipped top (unit height).
fn standing_stone() -> MeshData {
    let mut b = Builder::new();
    b.flat(true);
    b.paint(|p| {
        let moss = 1.0 - (p.y / 0.35).clamp(0.0, 1.0);
        mul3(lerp3([0.26, 0.27, 0.33], [0.13, 0.22, 0.18], moss * 0.8), 0.85 + 0.3 * vnoise(p * 5.0, 6))
    });
    let outline: Vec<Vec2> = [(1.0f32, 0.0f32), (0.7, 0.8), (-0.2, 1.0), (-1.0, 0.3), (-0.8, -0.6), (0.2, -1.0)].iter().map(|&(x, y)| Vec2::new(x, y)).collect();
    b.sweep(&[v3(0.0, 0.0, 0.0), v3(0.0, 0.5, 0.0), v3(0.04, 0.96, 0.02), v3(0.1, 1.0, 0.03)], &outline, |t| Vec2::new(0.52 - 0.14 * t, 0.3 - 0.07 * t), 8);
    b.finish()
}

/// An iron lamp post with a lantern cage at the top (about 3.4 high).
fn lamp_post() -> MeshData {
    let mut b = Builder::new();
    b.color([0.12, 0.12, 0.15]);
    b.tube(&[v3(0.0, 0.0, 0.0), v3(0.0, 1.5, 0.0), v3(0.0, 2.9, 0.0), v3(0.2, 3.25, 0.0), v3(0.5, 3.2, 0.0)], |t| 0.07 - 0.03 * t, 7);
    b.at(t(0.0, 0.0, 0.0), |b| {
        b.lathe(&[(0.0, 0.0), (0.24, 0.0), (0.16, 0.3), (0.08, 0.5), (0.0, 0.5)], 8, |_, _| 1.0);
    });
    b.at(t(0.5, 3.18, 0.0), |b| {
        b.lathe(&[(0.0, 0.0), (0.2, -0.04), (0.17, -0.12), (0.0, -0.14)], 8, |_, _| 1.0);
        for i in 0..4 {
            let a = i as f32 / 4.0 * std::f32::consts::TAU + 0.78;
            b.tube(&[v3(a.cos() * 0.16, -0.12, a.sin() * 0.16), v3(a.cos() * 0.16, -0.5, a.sin() * 0.16)], |_| 0.012, 4);
        }
        b.at(t(0.0, -0.52, 0.0), |b| {
            b.lathe(&[(0.0, 0.0), (0.19, 0.0), (0.0, -0.05)], 8, |_, _| 1.0);
        });
    });
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_builds_valid_geometry() {
        for m in Model::ALL {
            let mesh = m.mesh();
            assert!(!mesh.vertices.is_empty(), "{m:?} is empty");
            assert_eq!(mesh.indices.len() % 3, 0);
            for v in &mesh.vertices {
                assert!(v.position.iter().all(|x| x.is_finite()), "{m:?}: bad position");
                let n = Vec3::from(v.normal);
                assert!((n.length() - 1.0).abs() < 0.03, "{m:?}: normal length {}", n.length());
                assert!(v.color.iter().all(|c| c.is_finite() && *c >= 0.0 && *c <= 1.2), "{m:?}: colour {:?}", v.color);
            }
            assert!(mesh.indices.iter().all(|&i| (i as usize) < mesh.vertices.len()), "{m:?}: bad index");
            let tris = mesh.indices.len() / 3;
            assert!(tris < 9000, "{m:?} is too heavy for a scatter prop: {tris} triangles");
        }
    }

    #[test]
    fn model_indices_follow_the_enum_order() {
        for (i, m) in Model::ALL.iter().enumerate() {
            assert_eq!(m.index(), i, "{m:?} is out of order in ALL");
        }
    }

    #[test]
    fn characters_stand_at_their_heights() {
        let height = |m: Model| m.mesh().vertices.iter().map(|v| v.position[1]).fold(f32::MIN, f32::max);
        assert!((1.75..2.0).contains(&height(Model::WalkerHead)), "walker head");
        assert!(height(Model::WizardHood) > 3.2);
        assert!(height(Model::BrannocHelm) > 2.2);
        assert!(height(Model::WrenHead) > 1.25 && height(Model::WrenHead) < 1.5);
    }
}
