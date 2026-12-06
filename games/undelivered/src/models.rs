//! Every sculpted model in the game, built procedurally with the engine's
//! modelling kit and baked with vertex colours. Buildings face +Z (the door
//! side); figures face -Z.

use dust_engine::glam::{Mat4, Vec2, Vec3};
use dust_engine::mesh::modeling::*;
use dust_engine::mesh::MeshData;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum Model {
    // Trees and ground cover.
    PineTall,
    PineMid,
    PineYoung,
    Spruce,
    Birch,
    DeadTree,
    BurnedSnag,
    BurnedStump,
    GlassTree,
    GlassShard,
    Stump,
    LogPile,
    Boulder0,
    Boulder1,
    Mound,
    Bush,
    // Buildings.
    Cabin,
    Waystation,
    House,
    Mill,
    MillWheel,
    Chapel,
    RuinFrame,
    GateArch,
    Office,
    BridgeLog,
    IceSlab,
    Well,
    Cairn,
    Barrel,
    Crate,
    Woodstack,
    Sled,
    // Trail props.
    TrailPost,
    RulePost,
    Mailbox,
    Hearth,
    Kindling,
    OilCan,
    Flask,
    Letter,
    Lantern,
    LanternHang,
    Bell,
    Grave,
    Scarf,
    // Figures.
    CarrierBody,
    CarrierArm,
    CarrierLeg,
    HushBody,
    HushArm,
    HushLeg,
    ElderBody,
    RobedBody,
    PostmasterBody,
    ChildBody,
}

impl Model {
    pub const ALL: [Model; 56] = [
        Model::PineTall, Model::PineMid, Model::PineYoung, Model::Spruce, Model::Birch, Model::DeadTree, Model::BurnedSnag, Model::BurnedStump,
        Model::GlassTree, Model::GlassShard, Model::Stump, Model::LogPile, Model::Boulder0, Model::Boulder1, Model::Mound, Model::Bush,
        Model::Cabin, Model::Waystation, Model::House, Model::Mill, Model::MillWheel, Model::Chapel, Model::RuinFrame, Model::GateArch,
        Model::Office, Model::BridgeLog, Model::IceSlab, Model::Well, Model::Cairn, Model::Barrel, Model::Crate, Model::Woodstack, Model::Sled,
        Model::TrailPost, Model::RulePost, Model::Mailbox, Model::Hearth, Model::Kindling, Model::OilCan, Model::Flask, Model::Letter,
        Model::Lantern, Model::LanternHang, Model::Bell, Model::Grave, Model::Scarf,
        Model::CarrierBody, Model::CarrierArm, Model::CarrierLeg, Model::HushBody, Model::HushArm, Model::HushLeg,
        Model::ElderBody, Model::RobedBody, Model::PostmasterBody, Model::ChildBody,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn mesh(self) -> MeshData {
        match self {
            Model::PineTall => pine(9.5, 2.3, 7, 3, 0.9),
            Model::PineMid => pine(6.6, 1.9, 5, 7, 0.8),
            Model::PineYoung => pine(3.6, 1.3, 4, 11, 0.7),
            Model::Spruce => pine(7.4, 3.0, 5, 19, 1.0),
            Model::Birch => birch(),
            Model::DeadTree => dead_tree([0.2, 0.17, 0.16], 0.55),
            Model::BurnedSnag => burned_snag(),
            Model::BurnedStump => burned_stump(),
            Model::GlassTree => glass_tree(),
            Model::GlassShard => glass_shard(),
            Model::Stump => stump(),
            Model::LogPile => log_pile(),
            Model::Boulder0 => boulder(5, 1.0),
            Model::Boulder1 => boulder(17, 0.7),
            Model::Mound => mound(),
            Model::Bush => bush(),
            Model::Cabin => building(5.6, 2.7, 4.4, false, [0.28, 0.19, 0.14]),
            Model::Waystation => waystation(),
            Model::House => building(6.4, 4.8, 5.0, true, [0.30, 0.22, 0.17]),
            Model::Mill => mill(),
            Model::MillWheel => mill_wheel(),
            Model::Chapel => chapel(),
            Model::RuinFrame => ruin_frame(),
            Model::GateArch => gate_arch(),
            Model::Office => office(),
            Model::BridgeLog => bridge_log(),
            Model::IceSlab => ice_slab(),
            Model::Well => well(),
            Model::Cairn => cairn(),
            Model::Barrel => barrel(),
            Model::Crate => crate_box(),
            Model::Woodstack => woodstack(),
            Model::Sled => sled(),
            Model::TrailPost => trail_post(),
            Model::RulePost => rule_post(),
            Model::Mailbox => mailbox(),
            Model::Hearth => hearth(),
            Model::Kindling => kindling(),
            Model::OilCan => oil_can(),
            Model::Flask => flask(),
            Model::Letter => letter(),
            Model::Lantern => lantern(),
            Model::LanternHang => lantern_hang(),
            Model::Bell => bell(),
            Model::Grave => grave(),
            Model::Scarf => scarf(),
            Model::CarrierBody => carrier_body(),
            Model::CarrierArm => limb_arm([0.20, 0.30, 0.34], [0.78, 0.62, 0.52], 0.62, 0.075, 0.06),
            Model::CarrierLeg => limb_leg([0.20, 0.17, 0.16], [0.16, 0.11, 0.09], 0.78, 0.095, 0.075, 0.14),
            Model::HushBody => hush_body(),
            Model::HushArm => limb_arm([0.62, 0.66, 0.72], [0.82, 0.86, 0.9], 1.0, 0.07, 0.05),
            Model::HushLeg => limb_leg([0.5, 0.54, 0.6], [0.7, 0.74, 0.8], 1.0, 0.08, 0.06, 0.12),
            Model::ElderBody => villager_body([0.42, 0.34, 0.3], [0.72, 0.6, 0.5], 1.6, false),
            Model::RobedBody => robed_body(),
            Model::PostmasterBody => villager_body([0.14, 0.2, 0.28], [0.8, 0.66, 0.56], 1.72, true),
            Model::ChildBody => villager_body([0.46, 0.2, 0.2], [0.82, 0.68, 0.58], 1.15, false),
        }
    }
}

// ---- helpers ---------------------------------------------------------------

const SNOW: [f32; 3] = [0.88, 0.92, 0.98];
const SNOW_SHADE: [f32; 3] = [0.66, 0.74, 0.88];

fn v3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}
fn t(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_translation(Vec3::new(x, y, z))
}
fn sm(a: f32, b: f32, x: f32) -> f32 {
    ((x - a) / (b - a)).clamp(0.0, 1.0)
}
fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E3779B1) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}
fn ring(n: usize) -> Vec<Vec2> {
    (0..n).map(|i| { let a = i as f32 / n as f32 * std::f32::consts::TAU; Vec2::new(a.cos(), a.sin()) }).collect()
}
/// A gable roof over a `w` by `d` footprint, ridge along X, base at y = 0.
fn roof(b: &mut Builder, w: f32, d: f32, rise: f32, col: [f32; 3], snow: bool) {
    let over = 0.35;
    let tri = [Vec2::new(0.0, -(d * 0.5 + over)), Vec2::new(0.0, d * 0.5 + over), Vec2::new(rise, 0.0)];
    b.color(col);
    b.sweep(&[v3(-(w * 0.5 + over), 0.0, 0.0), v3(w * 0.5 + over, 0.0, 0.0)], &tri, |_| Vec2::ONE, 2);
    if snow {
        // A blanket of snow slightly inside the slope.
        let k = 0.55;
        let tri2 = [Vec2::new(0.07, -(d * 0.5 + over) * k), Vec2::new(0.07, (d * 0.5 + over) * k), Vec2::new(rise * 0.98 + 0.12, 0.0)];
        b.color(SNOW);
        b.sweep(&[v3(-(w * 0.5 + over) * 1.02, 0.0, 0.0), v3((w * 0.5 + over) * 1.02, 0.0, 0.0)], &tri2, |_| Vec2::ONE, 2);
    }
}

// ---- trees -----------------------------------------------------------------

/// A conifer: a trunk and stacked skirts of boughs, snow settled on top of each.
fn pine(h: f32, r: f32, tiers: usize, seed: u32, droop: f32) -> MeshData {
    let mut b = Builder::new();
    b.color([0.19, 0.13, 0.10]);
    b.lathe(&[(0.0, 0.0), (0.26 * r / 2.0 + 0.1, 0.0), (0.2 * r / 2.0 + 0.07, h * 0.5), (0.05, h * 0.9)], 7, |_, _| 1.0);
    let green = [0.07, 0.17, 0.14];
    for i in 0..tiers {
        let f = i as f32 / tiers as f32;
        let y0 = h * (0.16 + 0.78 * f * 0.96);
        let y1 = y0 + h * (0.34 - 0.2 * f);
        let rr = r * (1.0 - f * 0.84);
        let jitter = hash(seed * 31 + i as u32);
        b.paint(move |p| {
            let u = ((p.y - y0) / (y1 - y0)).clamp(0.0, 1.0);
            let rad = (p.x * p.x + p.z * p.z).sqrt() / rr.max(0.01);
            // Snow rides on the upper surface and thickens toward the tips.
            let s = (sm(0.3, 0.85, u) * 0.6 + rad * 0.4).clamp(0.0, 1.0) * 0.92 * sm(0.05, 0.4, u + rad * 0.3);
            lerp3(mul3(green, 0.7 + 0.6 * u), SNOW_SHADE, s)
        });
        b.lathe(
            &[(0.0, y1), (rr * 0.5, y0 + (y1 - y0) * 0.55), (rr, y0 - droop * 0.28 * h * 0.06), (rr * 0.82, y0 - 0.05)],
            9,
            move |a, _| 1.0 + 0.1 * (a * 3.0 + jitter * 6.0).sin() + 0.07 * (a * 7.0 + jitter * 3.0).sin(),
        );
    }
    b.finish()
}

fn birch() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| {
        let band = ((p.y * 5.0).sin() * 3.0).clamp(0.0, 1.0) * ((p.x * 9.0 + p.z * 4.0).sin() * 0.5 + 0.5);
        lerp3([0.82, 0.82, 0.78], [0.16, 0.15, 0.14], band * 0.7)
    });
    b.tube(&[v3(0.0, 0.0, 0.0), v3(0.12, 2.5, 0.05), v3(-0.05, 5.0, 0.0), v3(0.08, 7.0, 0.1)], |t| 0.21 * (1.0 - 0.7 * t), 8);
    b.color([0.34, 0.27, 0.26]);
    for i in 0..9 {
        let a = i as f32 * 2.4;
        let y = 3.4 + 0.45 * i as f32;
        let (s, c) = a.sin_cos();
        b.tube(&[v3(0.05, y, 0.0), v3(s * 0.7, y + 0.5, c * 0.7), v3(s * 1.5, y + 1.0 + hash(i) * 0.5, c * 1.5)], |t| 0.06 * (1.0 - t * 0.85), 5);
    }
    // Snow lying on the thick boughs.
    b.color(SNOW);
    for i in 0..4 {
        let a = i as f32 * 2.4 * 2.0;
        let (s, c) = a.sin_cos();
        b.at(t(s * 0.8, 4.2 + 0.9 * i as f32, c * 0.8), |b| {
            b.blob(v3(0.35, 0.1, 0.35), 6, 4, None);
        });
    }
    b.finish()
}

fn dead_tree(col: [f32; 3], thick: f32) -> MeshData {
    let mut b = Builder::new();
    b.color(col);
    b.tube(&[v3(0.0, 0.0, 0.0), v3(0.2, 2.2, 0.0), v3(-0.1, 4.6, 0.1), v3(0.1, 6.6, 0.0)], move |t| 0.28 * thick * 2.0 * (1.0 - 0.8 * t) + 0.04, 7);
    for i in 0..8 {
        let a = i as f32 * 2.2 + 0.4;
        let y = 2.0 + 0.55 * i as f32;
        let (s, c) = a.sin_cos();
        let len = 1.8 - 0.1 * i as f32;
        b.tube(&[v3(0.0, y, 0.0), v3(s * len * 0.5, y + 0.4, c * len * 0.5), v3(s * len, y + 0.5 + 0.6 * hash(i as u32), c * len)], |t| 0.07 * (1.0 - t * 0.9) + 0.01, 5);
    }
    b.color(SNOW);
    b.at(t(0.05, 0.1, 0.0), |b| {
        b.blob(v3(0.55, 0.22, 0.55), 7, 4, None);
    });
    b.finish()
}

/// A trunk burned to a jagged black spar, with ash and a cap of snow.
fn burned_snag() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.035, 0.03, 0.035], [0.14, 0.11, 0.1], sm(0.0, 1.0, (p.x * 12.0).sin() * (p.y * 3.0).cos() * 0.5 + 0.5) * 0.5));
    b.lathe(&[(0.0, 0.0), (0.4, 0.0), (0.3, 3.0), (0.22, 6.2), (0.12, 7.4), (0.0, 7.2)], 8, |a, v| 1.0 + 0.2 * (a * 4.0).sin() * v + 0.12 * (a * 9.0 + v * 3.0).sin());
    b.color([0.05, 0.045, 0.05]);
    b.tube(&[v3(0.1, 4.6, 0.0), v3(0.8, 5.2, 0.1), v3(1.4, 5.0, 0.1)], |t| 0.1 * (1.0 - t * 0.8), 5);
    b.color(SNOW_SHADE);
    b.at(t(0.0, 0.1, 0.0), |b| {
        b.blob(v3(0.6, 0.25, 0.6), 7, 4, None);
    });
    b.finish()
}

fn burned_stump() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.04, 0.035, 0.04], [0.2, 0.15, 0.13], sm(0.0, 1.2, p.y)));
    b.lathe(&[(0.0, 0.0), (0.5, 0.0), (0.42, 0.9), (0.3, 1.4), (0.0, 1.2)], 8, |a, _| 1.0 + 0.25 * (a * 3.0).sin());
    b.color(SNOW);
    b.at(t(0.0, 1.0, 0.0), |b| {
        b.blob(v3(0.34, 0.1, 0.34), 7, 4, None);
    });
    b.finish()
}

/// A frozen tree: faceted pale shards in a spiral, like ice around something that was there.
fn glass_tree() -> MeshData {
    let mut b = Builder::new();
    b.flat(true);
    b.paint(|p| lerp3([0.45, 0.62, 0.78], [0.86, 0.96, 1.0], sm(0.0, 8.0, p.y)));
    b.lathe(&[(0.0, 0.0), (0.4, 0.0), (0.3, 3.0), (0.18, 6.0), (0.0, 8.4)], 6, |a, v| 1.0 + 0.25 * (a * 3.0 + v * 6.0).sin());
    for i in 0..7 {
        let a = i as f32 * 2.1;
        let y = 2.0 + i as f32 * 0.8;
        let (s, c) = a.sin_cos();
        b.tube(&[v3(0.0, y, 0.0), v3(s * 1.0, y + 0.5, c * 1.0), v3(s * 2.0, y + 0.8, c * 2.0)], |t| 0.18 * (1.0 - t * 0.9) + 0.02, 4);
    }
    b.finish()
}

fn glass_shard() -> MeshData {
    let mut b = Builder::new();
    b.flat(true);
    b.paint(|p| lerp3([0.5, 0.7, 0.85], [0.95, 1.0, 1.0], sm(0.0, 3.0, p.y)));
    b.lathe(&[(0.0, 0.0), (0.34, 0.0), (0.2, 1.8), (0.0, 3.2)], 5, |a, _| 1.0 + 0.2 * (a * 2.0).sin());
    b.finish()
}

fn stump() -> MeshData {
    let mut b = Builder::new();
    b.color([0.25, 0.18, 0.13]);
    b.lathe(&[(0.0, 0.0), (0.55, 0.0), (0.45, 0.7), (0.0, 0.7)], 9, |a, _| 1.0 + 0.1 * (a * 5.0).sin());
    b.color(SNOW);
    b.at(t(0.0, 0.66, 0.0), |b| {
        b.blob(v3(0.46, 0.12, 0.46), 8, 4, None);
    });
    b.finish()
}

fn log_pile() -> MeshData {
    let mut b = Builder::new();
    for (i, (x, y, z)) in [(0.0, 0.3, 0.0), (0.6, 0.3, 0.1), (0.3, 0.85, 0.05), (-0.6, 0.3, -0.05)].iter().enumerate() {
        b.color(lerp3([0.28, 0.2, 0.14], [0.2, 0.14, 0.1], hash(i as u32)));
        b.tube(&[v3(*x, *y, *z - 1.6), v3(*x, *y, *z), v3(*x, *y, *z + 1.6)], |_| 0.3, 8);
    }
    b.color(SNOW);
    b.at(t(0.2, 1.15, 0.05), |b| {
        b.blob(v3(1.0, 0.18, 1.7), 8, 4, None);
    });
    b.finish()
}

fn boulder(seed: u32, k: f32) -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.3, 0.31, 0.34], SNOW, sm(0.15, 0.95, p.y / 1.3 + 0.05)));
    b.at(t(0.0, 0.5 * k, 0.0), |b| {
        b.blob(v3(1.5 * k, 1.05 * k, 1.3 * k), 10, 8, Some((0.3, seed)));
    });
    b.finish()
}

fn mound() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3(SNOW_SHADE, SNOW, sm(-0.2, 0.6, p.y)));
    b.at(t(0.0, -0.1, 0.0), |b| {
        b.blob(v3(2.4, 0.9, 1.6), 10, 6, Some((0.15, 3)));
    });
    b.finish()
}

fn bush() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.07, 0.16, 0.12], SNOW, sm(0.2, 0.9, p.y / 0.8)));
    for (i, (x, z, r)) in [(0.0, 0.0, 0.7), (0.6, 0.3, 0.5), (-0.5, 0.35, 0.45)].iter().enumerate() {
        b.at(t(*x, *r * 0.6, *z), |b| {
            b.blob(v3(*r, *r * 0.8, *r), 8, 6, Some((0.25, 7 + i as u32)));
        });
    }
    b.finish()
}

// ---- buildings ---------------------------------------------------------------

fn building(w: f32, h: f32, d: f32, two_storey: bool, wood: [f32; 3]) -> MeshData {
    let mut b = Builder::new();
    // Stone footing and log/plank walls.
    b.color([0.3, 0.3, 0.33]);
    b.at(t(0.0, 0.2, 0.0), |b| {
        b.rounded_box(v3(w + 0.3, 0.5, d + 0.3), 0.15, 10);
    });
    b.paint(move |p| lerp3(mul3(wood, 0.8), wood, ((p.y * 3.0).sin() * 0.5 + 0.5) * 0.5 + 0.3));
    b.at(t(0.0, h * 0.5 + 0.35, 0.0), |b| {
        b.rounded_box(v3(w, h, d), 0.12, 12);
    });
    b.at(t(0.0, h + 0.35, 0.0), |b| roof(b, w, d, if two_storey { 2.4 } else { 1.7 }, [0.17, 0.12, 0.1], true));
    // Chimney with a snow cap.
    b.color([0.25, 0.22, 0.22]);
    b.at(t(w * 0.28, h + 1.5, -d * 0.1), |b| {
        b.rounded_box(v3(0.7, 1.9, 0.7), 0.15, 8);
    });
    b.color(SNOW);
    b.at(t(w * 0.28, h + 2.5, -d * 0.1), |b| {
        b.blob(v3(0.5, 0.14, 0.5), 7, 4, None);
    });
    // Door and windows on the +Z face.
    b.color([0.12, 0.08, 0.07]);
    b.at(t(-w * 0.18, 1.45, d * 0.5 + 0.01), |b| {
        b.rounded_box(v3(1.0, 2.2, 0.12), 0.1, 8);
    });
    b.color([0.07, 0.09, 0.14]);
    for sx in [0.3f32, 0.42] {
        let x = w * sx;
        b.at(t(x * if sx == 0.3 { 1.0 } else { -1.0 }, h * 0.55 + 0.35, d * 0.5 + 0.01), |b| {
            b.rounded_box(v3(0.9, 0.8, 0.1), 0.1, 8);
        });
    }
    if two_storey {
        b.at(t(-w * 0.15, h * 0.85 + 0.4, d * 0.5 + 0.01), |b| {
            b.rounded_box(v3(0.8, 0.7, 0.1), 0.1, 8);
        });
    }
    // Step.
    b.color(SNOW_SHADE);
    b.at(t(-w * 0.18, 0.18, d * 0.5 + 0.6), |b| {
        b.rounded_box(v3(1.5, 0.3, 1.0), 0.2, 8);
    });
    b.finish()
}

/// A waystation: a stout hut open on the +Z side, a hook lamp over the door.
fn waystation() -> MeshData {
    let mut b = Builder::new();
    let (w, h, d) = (5.0f32, 2.5f32, 4.2f32);
    b.color([0.3, 0.3, 0.33]);
    b.at(t(0.0, 0.15, 0.0), |b| {
        b.rounded_box(v3(w + 0.4, 0.4, d + 0.4), 0.15, 10);
    });
    b.paint(|p| lerp3([0.24, 0.16, 0.12], [0.34, 0.24, 0.17], ((p.y * 3.5).sin() * 0.5 + 0.5) * 0.7));
    // Three walls and a half-wall front with a wide doorway.
    b.at(t(0.0, h * 0.5 + 0.3, -d * 0.5 + 0.15), |b| {
        b.rounded_box(v3(w, h, 0.3), 0.1, 8);
    });
    for sx in [-1.0f32, 1.0] {
        b.at(t(sx * (w * 0.5 - 0.15), h * 0.5 + 0.3, 0.0), |b| {
            b.rounded_box(v3(0.3, h, d), 0.1, 8);
        });
        b.at(t(sx * (w * 0.5 - 0.6), h * 0.5 + 0.3, d * 0.5 - 0.15), |b| {
            b.rounded_box(v3(1.1, h, 0.3), 0.1, 8);
        });
    }
    b.at(t(0.0, h + 0.3, 0.0), |b| roof(b, w, d, 1.5, [0.17, 0.12, 0.1], true));
    b.color([0.25, 0.22, 0.22]);
    b.at(t(-w * 0.28, h + 1.4, -d * 0.25), |b| {
        b.rounded_box(v3(0.7, 1.8, 0.7), 0.15, 8);
    });
    b.color(SNOW);
    b.at(t(-w * 0.28, h + 2.35, -d * 0.25), |b| {
        b.blob(v3(0.5, 0.14, 0.5), 7, 4, None);
    });
    // The hook lamp's bracket and a little post-horn sign.
    b.color([0.2, 0.2, 0.22]);
    b.tube(&[v3(-w * 0.5 - 0.1, 2.2, d * 0.5), v3(-w * 0.5 - 0.1, 2.8, d * 0.5), v3(-w * 0.5 - 0.6, 2.9, d * 0.5)], |_| 0.04, 5);
    b.color([0.62, 0.15, 0.12]);
    b.at(t(0.0, h + 0.2, d * 0.5 + 0.2), |b| {
        b.rounded_box(v3(1.0, 0.4, 0.08), 0.2, 8);
    });
    b.finish()
}

fn mill() -> MeshData {
    let mut b = Builder::new();
    let (w, h, d) = (7.5f32, 6.0f32, 6.0f32);
    b.color([0.3, 0.3, 0.33]);
    b.at(t(0.0, 0.25, 0.0), |b| {
        b.rounded_box(v3(w + 0.4, 0.7, d + 0.4), 0.15, 10);
    });
    b.paint(|p| lerp3([0.33, 0.26, 0.2], [0.42, 0.34, 0.26], ((p.y * 2.4).sin() * 0.5 + 0.5) * 0.7));
    b.at(t(0.0, h * 0.5 + 0.5, 0.0), |b| {
        b.rounded_box(v3(w, h, d), 0.1, 12);
    });
    b.at(t(0.0, h + 0.5, 0.0), |b| roof(b, w, d, 3.0, [0.16, 0.11, 0.1], true));
    b.color([0.1, 0.07, 0.06]);
    b.at(t(-w * 0.2, 1.7, d * 0.5 + 0.01), |b| {
        b.rounded_box(v3(1.3, 2.6, 0.12), 0.1, 8);
    });
    b.color([0.07, 0.09, 0.14]);
    for (x, y) in [(w * 0.25, 2.2f32), (w * 0.25, 4.6), (-w * 0.2, 4.6)] {
        b.at(t(x, y, d * 0.5 + 0.01), |b| {
            b.rounded_box(v3(0.9, 0.9, 0.1), 0.1, 8);
        });
    }
    b.finish()
}

fn mill_wheel() -> MeshData {
    let mut b = Builder::new();
    b.color([0.25, 0.18, 0.13]);
    // Axis along X: spokes and paddles in the YZ plane.
    for i in 0..8 {
        let a = i as f32 / 8.0 * std::f32::consts::TAU;
        let (s, c) = a.sin_cos();
        b.tube(&[v3(0.0, 0.0, 0.0), v3(0.0, s * 1.6, c * 1.6), v3(0.0, s * 3.0, c * 3.0)], |_| 0.09, 5);
        b.at(t(0.0, s * 3.0, c * 3.0) * Mat4::from_rotation_x(-a), |b| {
            b.rounded_box(v3(0.8, 0.12, 0.7), 0.15, 8);
        });
    }
    b.tube(&[v3(-0.4, 0.0, 0.0), v3(0.4, 0.0, 0.0)], |_| 0.18, 8);
    for k in 0..24 {
        let a = k as f32 / 24.0 * std::f32::consts::TAU;
        let (s, c) = a.sin_cos();
        let a2 = (k + 1) as f32 / 24.0 * std::f32::consts::TAU;
        let (s2, c2) = a2.sin_cos();
        b.tube(&[v3(0.0, s * 3.0, c * 3.0), v3(0.0, s2 * 3.0, c2 * 3.0)], |_| 0.07, 4);
    }
    // Frost on the rim.
    b.color(SNOW);
    b.at(t(0.0, 3.0, 0.0), |b| {
        b.blob(v3(0.6, 0.12, 0.5), 6, 4, None);
    });
    b.finish()
}

fn chapel() -> MeshData {
    let mut b = Builder::new();
    let (w, h, d) = (6.0f32, 5.0f32, 10.0f32);
    b.color([0.3, 0.3, 0.33]);
    b.at(t(0.0, 0.25, 0.0), |b| {
        b.rounded_box(v3(w + 0.5, 0.6, d + 0.5), 0.15, 10);
    });
    b.paint(|p| lerp3([0.42, 0.4, 0.4], [0.52, 0.5, 0.5], ((p.y * 2.0 + p.x).sin() * 0.5 + 0.5) * 0.6));
    b.at(t(0.0, h * 0.5 + 0.5, 0.0), |b| {
        b.rounded_box(v3(w, h, d), 0.1, 12);
    });
    // Roof ridge along Z: rotate the gable.
    b.at(t(0.0, h + 0.5, 0.0) * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2), |b| roof(b, d, w, 2.8, [0.14, 0.12, 0.13], true));
    // The belfry at the front.
    b.paint(|p| lerp3([0.42, 0.4, 0.4], [0.5, 0.48, 0.48], ((p.y * 2.0).sin() * 0.5 + 0.5) * 0.6));
    b.at(t(0.0, h + 2.6, d * 0.5 - 1.6), |b| {
        b.rounded_box(v3(2.2, 4.0, 2.2), 0.1, 10);
    });
    b.color([0.1, 0.1, 0.12]);
    b.at(t(0.0, h + 3.6, d * 0.5 - 0.5), |b| {
        b.rounded_box(v3(0.9, 1.3, 0.2), 0.2, 8);
    });
    b.at(t(0.0, h + 4.6, d * 0.5 - 1.6), |b| {
        b.lathe(&[(1.5, 0.0), (1.3, 0.3), (0.0, 3.4)], 4, |_, _| 1.0);
    });
    b.color(SNOW);
    b.at(t(0.0, h + 5.6, d * 0.5 - 1.6), |b| {
        b.lathe(&[(0.9, 0.0), (0.0, 2.0)], 4, |_, _| 1.0);
    });
    b.color([0.1, 0.07, 0.06]);
    b.at(t(0.0, 1.5, d * 0.5 + 0.01), |b| {
        b.rounded_box(v3(1.6, 2.6, 0.14), 0.1, 8);
    });
    b.color([0.12, 0.18, 0.3]);
    for sx in [-1.0f32, 1.0] {
        for z in [-2.5f32, 0.5] {
            b.at(t(sx * (w * 0.5 + 0.01), 3.2, z), |b| {
                b.rounded_box(v3(0.1, 2.0, 0.9), 0.25, 8);
            });
        }
    }
    b.finish()
}

/// What is left of a burned house: blackened posts, a fallen beam and a chimney.
fn ruin_frame() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.04, 0.035, 0.04], [0.16, 0.12, 0.1], sm(0.0, 4.0, p.y) * 0.6));
    for (i, (x, z)) in [(-2.6f32, -2.0f32), (2.6, -2.0), (-2.6, 2.0), (2.6, 2.0), (0.0, -2.0)].iter().enumerate() {
        let hgt = 2.6 + 1.5 * hash(i as u32 + 40);
        b.tube(&[v3(*x, 0.0, *z), v3(*x + 0.05, hgt * 0.5, *z), v3(*x - 0.05, hgt, *z)], |t| 0.17 - 0.07 * t, 6);
    }
    b.tube(&[v3(-2.6, 3.1, -2.0), v3(0.0, 3.4, -2.0), v3(2.6, 2.7, -2.0)], |_| 0.12, 6);
    b.tube(&[v3(-2.0, 0.3, 2.4), v3(0.5, 0.9, 1.0), v3(2.6, 1.5, 0.2)], |_| 0.13, 6);
    b.color([0.18, 0.16, 0.16]);
    b.at(t(0.0, 2.2, -2.4), |b| {
        b.rounded_box(v3(1.0, 4.4, 0.9), 0.1, 8);
    });
    b.color(SNOW);
    for (x, z) in [(0.0f32, 0.0f32), (-1.2, 1.0), (1.3, -0.6)] {
        b.at(t(x, 0.05, z), |b| {
            b.blob(v3(1.1, 0.25, 1.0), 8, 4, None);
        });
    }
    b.finish()
}

fn gate_arch() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.28, 0.28, 0.32], [0.42, 0.42, 0.46], ((p.y * 1.7).sin() * 0.5 + 0.5) * 0.6));
    for sx in [-1.0f32, 1.0] {
        b.at(t(sx * 4.0, 3.6, 0.0), |b| {
            b.rounded_box(v3(2.0, 7.2, 2.0), 0.1, 10);
        });
        b.at(t(sx * 4.0, 7.4, 0.0), |b| {
            b.rounded_box(v3(2.4, 0.5, 2.4), 0.1, 8);
        });
    }
    b.at(t(0.0, 7.4, 0.0), |b| {
        b.rounded_box(v3(10.0, 1.6, 2.0), 0.1, 10);
    });
    b.color([0.12, 0.12, 0.14]);
    for i in 0..9 {
        let x = -3.0 + i as f32 * 0.75;
        b.tube(&[v3(x, 0.0, 0.0), v3(x, 3.5, 0.0), v3(x + 0.05, 6.6, 0.0)], |_| 0.06, 5);
    }
    b.color(SNOW);
    b.at(t(0.0, 8.35, 0.0), |b| {
        b.blob(v3(5.0, 0.28, 1.1), 10, 4, None);
    });
    b.color([0.62, 0.15, 0.12]);
    b.at(t(0.0, 7.4, 1.05), |b| {
        b.rounded_box(v3(2.4, 0.9, 0.1), 0.2, 8);
    });
    b.finish()
}

/// The Dead Letter Office: a tall, narrow post house wearing a ring of pigeonholes.
fn office() -> MeshData {
    let mut b = Builder::new();
    let (w, h, d) = (14.0f32, 11.0f32, 9.0f32);
    b.color([0.28, 0.28, 0.31]);
    b.at(t(0.0, 0.4, 0.0), |b| {
        b.rounded_box(v3(w + 1.0, 1.0, d + 1.0), 0.1, 10);
    });
    b.paint(|p| lerp3([0.4, 0.36, 0.34], [0.5, 0.46, 0.43], ((p.y * 1.6).sin() * 0.5 + 0.5) * 0.6));
    b.at(t(0.0, h * 0.5 + 0.9, 0.0), |b| {
        b.rounded_box(v3(w, h, d), 0.08, 14);
    });
    b.at(t(0.0, h + 0.9, 0.0), |b| roof(b, w, d, 4.0, [0.14, 0.12, 0.13], true));
    // Clock tower.
    b.paint(|p| lerp3([0.4, 0.36, 0.34], [0.5, 0.46, 0.43], ((p.y * 1.6).sin() * 0.5 + 0.5) * 0.6));
    b.at(t(0.0, h + 4.2, d * 0.1), |b| {
        b.rounded_box(v3(3.6, 5.0, 3.6), 0.1, 10);
    });
    b.color([0.14, 0.12, 0.13]);
    b.at(t(0.0, h + 6.7, d * 0.1), |b| {
        b.lathe(&[(2.6, 0.0), (2.2, 0.4), (0.0, 4.2)], 4, |_, _| 1.0);
    });
    b.color([0.85, 0.82, 0.7]);
    b.at(t(0.0, h + 4.6, d * 0.1 + 1.85), |b| {
        b.rounded_box(v3(2.2, 2.2, 0.1), 0.9, 12);
    });
    // Pigeonholes: rows of dark windows.
    b.color([0.07, 0.07, 0.1]);
    for row in 0..3 {
        for col in 0..6 {
            let x = -w * 0.5 + 1.6 + col as f32 * 2.2;
            b.at(t(x, 3.8 + row as f32 * 2.4, d * 0.5 + 0.01), |b| {
                b.rounded_box(v3(1.1, 1.4, 0.1), 0.15, 8);
            });
        }
    }
    b.color([0.1, 0.07, 0.06]);
    b.at(t(0.0, 2.7, d * 0.5 + 0.02), |b| {
        b.rounded_box(v3(2.4, 3.6, 0.16), 0.08, 8);
    });
    b.color([0.62, 0.15, 0.12]);
    b.at(t(0.0, 5.0, d * 0.5 + 0.1), |b| {
        b.rounded_box(v3(3.0, 0.5, 0.1), 0.2, 8);
    });
    b.color(SNOW_SHADE);
    for i in 0..3 {
        b.at(t(0.0, 0.5 + i as f32 * 0.3, d * 0.5 + 1.0 + (2 - i) as f32 * 0.7), |b| {
            b.rounded_box(v3(4.0, 0.3, 0.8), 0.2, 8);
        });
    }
    b.finish()
}

fn bridge_log() -> MeshData {
    let mut b = Builder::new();
    b.color([0.26, 0.19, 0.14]);
    for z in [-0.8f32, -0.3, 0.3, 0.8] {
        b.tube(&[v3(-8.0, 0.0, z), v3(0.0, 0.1, z), v3(8.0, 0.0, z)], |_| 0.3, 8);
    }
    b.color([0.2, 0.15, 0.11]);
    for sz in [-1.0f32, 1.0] {
        for x in [-7.0f32, -2.3, 2.3, 7.0] {
            b.tube(&[v3(x, 0.0, sz * 1.2), v3(x, 1.2, sz * 1.2)], |_| 0.1, 5);
        }
        b.tube(&[v3(-7.0, 1.2, sz * 1.2), v3(7.0, 1.2, sz * 1.2)], |_| 0.07, 5);
    }
    b.color(SNOW);
    b.at(t(0.0, 0.3, 0.0), |b| {
        b.blob(v3(8.0, 0.1, 1.0), 12, 4, None);
    });
    b.finish()
}

fn ice_slab() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.55, 0.72, 0.86], [0.8, 0.92, 0.98], sm(-1.0, 1.0, (p.x * 1.3 + p.z * 0.7).sin())));
    b.at(t(0.0, 0.0, 0.0), |b| {
        b.rounded_box(v3(3.8, 0.34, 3.8), 0.18, 10);
    });
    b.finish()
}

fn well() -> MeshData {
    let mut b = Builder::new();
    b.color([0.34, 0.34, 0.38]);
    b.lathe(&[(0.0, 0.0), (1.2, 0.0), (1.1, 1.0), (0.8, 1.05), (0.0, 0.9)], 10, |_, _| 1.0);
    b.color([0.22, 0.16, 0.12]);
    for sx in [-1.0f32, 1.0] {
        b.tube(&[v3(sx * 1.0, 1.0, 0.0), v3(sx * 1.0, 2.6, 0.0)], |_| 0.09, 5);
    }
    b.tube(&[v3(-1.1, 2.6, 0.0), v3(1.1, 2.6, 0.0)], |_| 0.08, 5);
    b.color(SNOW);
    b.at(t(0.0, 1.0, 0.0), |b| {
        b.blob(v3(1.0, 0.12, 1.0), 8, 4, None);
    });
    b.finish()
}

fn cairn() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.32, 0.32, 0.36], SNOW, sm(0.2, 1.4, p.y)));
    for (i, (x, y, z, r)) in [(0.0, 0.3, 0.0, 0.7), (0.5, 0.25, 0.2, 0.5), (-0.4, 0.28, -0.2, 0.55), (0.05, 0.85, 0.0, 0.5), (0.0, 1.25, 0.0, 0.36)].iter().enumerate() {
        b.at(t(*x, *y, *z), |b| {
            b.blob(v3(*r, *r * 0.7, *r), 8, 6, Some((0.2, i as u32 + 3)));
        });
    }
    b.finish()
}

fn barrel() -> MeshData {
    let mut b = Builder::new();
    b.color([0.3, 0.21, 0.14]);
    b.lathe(&[(0.0, 0.0), (0.4, 0.0), (0.5, 0.45), (0.4, 0.9), (0.0, 0.9)], 10, |_, _| 1.0);
    b.color([0.2, 0.2, 0.22]);
    for y in [0.2f32, 0.7] {
        b.at(t(0.0, y, 0.0), |b| {
            b.lathe(&[(0.0, -0.02), (0.47, -0.02), (0.47, 0.02), (0.0, 0.02)], 10, |_, _| 1.0);
        });
    }
    b.color(SNOW);
    b.at(t(0.0, 0.9, 0.0), |b| {
        b.blob(v3(0.4, 0.07, 0.4), 7, 4, None);
    });
    b.finish()
}

fn crate_box() -> MeshData {
    let mut b = Builder::new();
    b.color([0.34, 0.25, 0.17]);
    b.at(t(0.0, 0.5, 0.0), |b| {
        b.rounded_box(v3(1.0, 1.0, 1.0), 0.12, 8);
    });
    b.color(SNOW);
    b.at(t(0.0, 1.0, 0.0), |b| {
        b.blob(v3(0.5, 0.07, 0.5), 7, 4, None);
    });
    b.finish()
}

fn woodstack() -> MeshData {
    let mut b = Builder::new();
    for row in 0..4 {
        for col in 0..(5 - row / 2) {
            b.color(lerp3([0.3, 0.21, 0.14], [0.22, 0.15, 0.1], hash(row * 7 + col as u32)));
            let x = -1.0 + col as f32 * 0.45 + (row % 2) as f32 * 0.22;
            b.tube(&[v3(x, 0.2 + row as f32 * 0.38, -0.6), v3(x, 0.2 + row as f32 * 0.38, 0.6)], |_| 0.19, 7);
        }
    }
    b.color(SNOW);
    b.at(t(0.0, 1.62, 0.0), |b| {
        b.blob(v3(1.0, 0.1, 0.7), 8, 4, None);
    });
    b.finish()
}

fn sled() -> MeshData {
    let mut b = Builder::new();
    b.color([0.25, 0.18, 0.13]);
    for sx in [-0.4f32, 0.4] {
        b.tube(&[v3(sx, 0.15, -1.2), v3(sx, 0.1, 0.8), v3(sx, 0.4, 1.4)], |_| 0.06, 5);
    }
    for z in [-0.8f32, 0.0, 0.7] {
        b.tube(&[v3(-0.45, 0.22, z), v3(0.45, 0.22, z)], |_| 0.05, 5);
    }
    b.color(SNOW);
    b.at(t(0.0, 0.3, 0.0), |b| {
        b.blob(v3(0.55, 0.1, 1.1), 8, 4, None);
    });
    b.finish()
}

// ---- trail props ---------------------------------------------------------------

fn trail_post() -> MeshData {
    let mut b = Builder::new();
    b.color([0.3, 0.21, 0.15]);
    b.tube(&[v3(0.0, 0.0, 0.0), v3(0.02, 1.4, 0.0), v3(0.0, 2.5, 0.0)], |_| 0.075, 6);
    b.color(SNOW);
    b.at(t(0.0, 2.52, 0.0), |b| {
        b.blob(v3(0.16, 0.06, 0.16), 6, 4, None);
    });
    // The red ribbon the carriers tie to mark the way.
    b.color([0.78, 0.14, 0.12]);
    b.cloth(6, 6, |u, v| v3(0.07 + u * 0.55 * (1.0 - 0.2 * v), 2.2 - v * 0.55 - u * 0.15 * (u * 6.0 + v).sin(), 0.04 * (u * 7.0).sin()));
    b.finish()
}

/// A post carrying a painted board: Anselm's rules.
fn rule_post() -> MeshData {
    let mut b = Builder::new();
    b.color([0.3, 0.21, 0.15]);
    b.tube(&[v3(0.0, 0.0, 0.0), v3(0.0, 1.4, 0.0), v3(0.0, 2.2, 0.0)], |_| 0.09, 6);
    b.color([0.74, 0.7, 0.6]);
    b.at(t(0.0, 1.85, 0.1), |b| {
        b.rounded_box(v3(1.1, 0.7, 0.08), 0.15, 8);
    });
    b.color([0.15, 0.12, 0.1]);
    for i in 0..3 {
        b.at(t(0.0, 1.98 - i as f32 * 0.17, 0.15), |b| {
            b.rounded_box(v3(0.8 - i as f32 * 0.12, 0.05, 0.02), 0.3, 6);
        });
    }
    b.color(SNOW);
    b.at(t(0.0, 2.25, 0.05), |b| {
        b.blob(v3(0.62, 0.07, 0.14), 6, 4, None);
    });
    b.finish()
}

fn mailbox() -> MeshData {
    let mut b = Builder::new();
    b.color([0.3, 0.21, 0.15]);
    b.tube(&[v3(0.0, 0.0, 0.0), v3(0.0, 1.0, 0.0)], |_| 0.07, 6);
    b.color([0.15, 0.22, 0.34]);
    b.at(t(0.0, 1.15, 0.0), |b| {
        b.rounded_box(v3(0.4, 0.34, 0.65), 0.35, 8);
    });
    b.color([0.8, 0.15, 0.12]);
    b.at(t(0.24, 1.32, -0.1), |b| {
        b.rounded_box(v3(0.04, 0.3, 0.14), 0.3, 6);
    });
    b.color(SNOW);
    b.at(t(0.0, 1.33, 0.0), |b| {
        b.blob(v3(0.2, 0.05, 0.3), 6, 4, None);
    });
    b.finish()
}

/// A hearth: a ring of stones around split logs (flame is drawn separately).
fn hearth() -> MeshData {
    let mut b = Builder::new();
    for i in 0..9 {
        let a = i as f32 / 9.0 * std::f32::consts::TAU;
        b.color(lerp3([0.28, 0.28, 0.32], [0.4, 0.4, 0.44], hash(i as u32 + 9)));
        b.at(t(a.cos() * 0.8, 0.14, a.sin() * 0.8), |b| {
            b.blob(v3(0.3, 0.2, 0.28), 7, 5, Some((0.2, i as u32)));
        });
    }
    b.color([0.12, 0.08, 0.06]);
    b.tube(&[v3(-0.5, 0.2, -0.2), v3(0.5, 0.28, 0.2)], |_| 0.09, 6);
    b.tube(&[v3(-0.5, 0.2, 0.25), v3(0.5, 0.26, -0.25)], |_| 0.09, 6);
    b.color([0.07, 0.05, 0.05]);
    b.at(t(0.0, 0.06, 0.0), |b| {
        b.lathe(&[(0.0, 0.0), (0.7, 0.0), (0.7, 0.04), (0.0, 0.05)], 10, |_, _| 1.0);
    });
    b.finish()
}

fn kindling() -> MeshData {
    let mut b = Builder::new();
    b.color([0.34, 0.24, 0.16]);
    for i in 0..7 {
        let a = i as f32 * 0.9;
        b.tube(&[v3(a.cos() * 0.1, 0.1 + 0.05 * (i % 3) as f32, a.sin() * 0.08 - 0.5), v3(a.cos() * 0.1, 0.1 + 0.05 * (i % 3) as f32, a.sin() * 0.08 + 0.5)], |_| 0.045, 5);
    }
    b.color([0.7, 0.55, 0.3]);
    b.tube(&[v3(-0.1, 0.15, 0.0), v3(0.1, 0.15, 0.0)], |_| 0.08, 6);
    b.finish()
}

fn oil_can() -> MeshData {
    let mut b = Builder::new();
    b.color([0.62, 0.18, 0.12]);
    b.at(t(0.0, 0.2, 0.0), |b| {
        b.rounded_box(v3(0.3, 0.4, 0.2), 0.2, 8);
    });
    b.color([0.2, 0.2, 0.22]);
    b.tube(&[v3(0.05, 0.4, 0.0), v3(0.15, 0.55, 0.0), v3(0.28, 0.6, 0.0)], |_| 0.035, 5);
    b.at(t(0.0, 0.46, 0.0), |b| {
        b.lathe(&[(0.0, 0.0), (0.05, 0.0), (0.04, 0.08), (0.0, 0.08)], 6, |_, _| 1.0);
    });
    b.finish()
}

fn flask() -> MeshData {
    let mut b = Builder::new();
    b.color([0.5, 0.52, 0.56]);
    b.lathe(&[(0.0, 0.0), (0.1, 0.0), (0.12, 0.2), (0.07, 0.3), (0.055, 0.36), (0.0, 0.36)], 8, |_, _| 1.0);
    b.color([0.3, 0.2, 0.13]);
    b.at(t(0.0, 0.37, 0.0), |b| {
        b.lathe(&[(0.0, 0.0), (0.06, 0.0), (0.05, 0.07), (0.0, 0.07)], 6, |_, _| 1.0);
    });
    b.finish()
}

fn letter() -> MeshData {
    let mut b = Builder::new();
    b.color([0.95, 0.92, 0.82]);
    b.at(t(0.0, 0.03, 0.0), |b| {
        b.rounded_box(v3(0.5, 0.05, 0.36), 0.2, 8);
    });
    b.color([0.7, 0.14, 0.12]);
    b.at(t(0.0, 0.065, 0.0), |b| {
        b.lathe(&[(0.0, 0.0), (0.06, 0.0), (0.05, 0.03), (0.0, 0.03)], 8, |_, _| 1.0);
    });
    b.finish()
}

/// The carrier's lantern, hanging from the origin (the handle).
fn lantern() -> MeshData {
    let mut b = Builder::new();
    b.color([0.18, 0.17, 0.17]);
    b.tube(&[v3(-0.08, 0.0, 0.0), v3(0.0, 0.12, 0.0), v3(0.08, 0.0, 0.0)], |_| 0.012, 5);
    b.at(t(0.0, -0.04, 0.0), |b| {
        b.lathe(&[(0.0, 0.0), (0.09, 0.0), (0.075, 0.04), (0.0, 0.05)], 8, |_, _| 1.0);
    });
    b.at(t(0.0, -0.26, 0.0), |b| {
        b.lathe(&[(0.0, 0.0), (0.085, 0.0), (0.1, 0.03), (0.0, 0.03)], 8, |_, _| 1.0);
    });
    for i in 0..4 {
        let a = i as f32 / 4.0 * std::f32::consts::TAU + 0.78;
        b.tube(&[v3(a.cos() * 0.085, -0.05, a.sin() * 0.085), v3(a.cos() * 0.085, -0.26, a.sin() * 0.085)], |_| 0.01, 4);
    }
    b.color([0.9, 0.75, 0.45]);
    b.at(t(0.0, -0.15, 0.0), |b| {
        b.blob(v3(0.06, 0.09, 0.06), 8, 6, None);
    });
    b.finish()
}

fn lantern_hang() -> MeshData {
    lantern()
}

fn bell() -> MeshData {
    let mut b = Builder::new();
    b.color([0.62, 0.5, 0.25]);
    b.lathe(&[(0.0, 0.0), (0.2, 0.0), (0.26, 0.08), (0.18, 0.34), (0.1, 0.46), (0.0, 0.5)], 10, |_, _| 1.0);
    b.finish()
}

fn grave() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.34, 0.34, 0.38], SNOW, sm(0.4, 1.1, p.y)));
    b.at(t(0.0, 0.45, 0.0), |b| {
        b.rounded_box(v3(0.7, 0.9, 0.18), 0.25, 8);
    });
    b.color(SNOW);
    b.at(t(0.0, 0.05, 0.5), |b| {
        b.blob(v3(0.5, 0.18, 1.0), 8, 4, None);
    });
    b.finish()
}

fn scarf() -> MeshData {
    let mut b = Builder::new();
    b.color([0.78, 0.14, 0.12]);
    b.cloth(8, 6, |u, v| v3(-0.25 + u * 0.5, -v * 0.5, 0.05 * (u * 6.0 + v * 3.0).sin()));
    b.finish()
}

// ---- figures ---------------------------------------------------------------------

fn limb_arm(sleeve: [f32; 3], skin: [f32; 3], len: f32, r0: f32, r1: f32) -> MeshData {
    let mut b = Builder::new();
    b.color(sleeve);
    b.tube(&[v3(0.0, r0 * 0.4, 0.0), v3(0.0, -len * 0.5, -len * 0.04), v3(0.0, -len * 0.84, -len * 0.07)], move |t| r0 + (r1 * 1.15 - r0) * t, 8);
    b.color(skin);
    b.at(t(0.0, -len * 0.92, -len * 0.075), |b| {
        b.blob(v3(r1 * 1.25, r1 * 1.6, r1 * 1.05), 8, 6, None);
    });
    b.finish()
}

fn limb_leg(cloth: [f32; 3], boot: [f32; 3], len: f32, r0: f32, r1: f32, foot: f32) -> MeshData {
    let mut b = Builder::new();
    b.color(cloth);
    b.tube(&[v3(0.0, 0.0, 0.0), v3(0.0, -len * 0.5, -len * 0.02), v3(0.0, -len * 0.9, 0.0)], move |t| r0 + (r1 - r0) * t, 8);
    b.color(boot);
    b.at(t(0.0, -len * 0.93, -foot * 0.3), |b| {
        b.blob(v3(r1 * 1.55, r1 * 1.5, foot), 10, 7, None);
    });
    b.finish()
}

/// Ines: a long teal-grey postal coat, red scarf, fur-lined cap and the satchel on her hip.
fn carrier_body() -> MeshData {
    let coat = [0.18, 0.27, 0.31];
    let mut b = Builder::new();
    b.paint(move |p| lerp3(mul3(coat, 0.7), coat, ((p.y - 0.4) / 0.9).clamp(0.0, 1.0)));
    b.at(Mat4::from_scale(v3(1.12, 1.0, 0.85)), |b| {
        b.lathe(&[(0.0, 0.42), (0.36, 0.42), (0.34, 0.7), (0.26, 1.0), (0.24, 1.2), (0.28, 1.4), (0.18, 1.52), (0.0, 1.54)], 18, |a, v| 1.0 + 0.04 * (1.0 - v) * (a * 6.0).sin());
    });
    // Belt, scarf (red), head and cap.
    b.color([0.25, 0.17, 0.12]);
    b.at(t(0.0, 1.0, 0.0) * Mat4::from_scale(v3(1.12, 1.0, 0.85)), |b| {
        b.lathe(&[(0.0, -0.04), (0.265, -0.04), (0.275, 0.0), (0.265, 0.05), (0.0, 0.05)], 16, |_, _| 1.0);
    });
    b.color([0.8, 0.15, 0.12]);
    b.at(t(0.0, 1.5, 0.0) * Mat4::from_scale(v3(1.1, 1.0, 0.95)), |b| {
        b.lathe(&[(0.0, -0.07), (0.2, -0.07), (0.25, 0.02), (0.21, 0.11), (0.0, 0.11)], 14, |_, _| 1.0);
    });
    b.tube(&[v3(0.1, 1.5, 0.2), v3(0.16, 1.2, 0.26), v3(0.14, 0.9, 0.3)], |t| 0.06 * (1.0 - 0.3 * t), 6);
    b.color([0.78, 0.62, 0.52]);
    b.at(t(0.0, 1.7, 0.0), |b| {
        b.blob(v3(0.15, 0.18, 0.16), 10, 8, None);
    });
    b.color([0.12, 0.12, 0.16]);
    b.at(t(0.0, 1.88, 0.0), |b| {
        b.lathe(&[(0.0, 0.0), (0.2, 0.0), (0.19, 0.12), (0.0, 0.16)], 12, |_, _| 1.0);
    });
    b.color([0.42, 0.34, 0.26]);
    b.at(t(0.0, 1.84, -0.01), |b| {
        b.lathe(&[(0.19, 0.0), (0.21, 0.0), (0.21, 0.05), (0.19, 0.05)], 12, |_, _| 1.0);
    });
    // Satchel.
    b.color([0.34, 0.24, 0.17]);
    b.at(t(-0.34, 0.86, 0.04), |b| {
        b.rounded_box(v3(0.16, 0.26, 0.34), 0.3, 8);
    });
    b.tube(&[v3(0.2, 1.52, -0.12), v3(0.0, 1.3, -0.24), v3(-0.3, 1.0, -0.12)], |_| 0.028, 5);
    b.finish()
}

/// The Hush: a tall, thin, pale figure in a postal coat, cap pulled low, arms too long.
fn hush_body() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.34, 0.38, 0.45], [0.72, 0.78, 0.86], sm(0.3, 2.4, p.y)));
    b.lathe(&[(0.0, 0.0), (0.32, 0.0), (0.26, 0.9), (0.2, 1.6), (0.24, 2.0), (0.18, 2.3), (0.0, 2.34)], 14, |a, v| 1.0 + 0.1 * (1.0 - v) * (a * 5.0).sin());
    b.color([0.84, 0.88, 0.92]);
    b.at(t(0.0, 2.55, 0.0), |b| {
        b.blob(v3(0.15, 0.26, 0.15), 10, 8, None);
    });
    b.color([0.1, 0.11, 0.15]);
    b.at(t(0.0, 2.76, 0.0), |b| {
        b.lathe(&[(0.0, 0.0), (0.23, 0.0), (0.22, 0.14), (0.0, 0.2)], 12, |_, _| 1.0);
    });
    b.color([0.75, 0.7, 0.5]);
    b.at(t(0.0, 2.1, -0.19), |b| {
        b.rounded_box(v3(0.16, 0.1, 0.03), 0.4, 6);
    });
    b.color([0.15, 0.16, 0.2]);
    b.at(t(-0.2, 1.2, 0.05), |b| {
        b.rounded_box(v3(0.14, 0.26, 0.34), 0.3, 8);
    });
    b.finish()
}

fn villager_body(cloth: [f32; 3], skin: [f32; 3], height: f32, cap: bool) -> MeshData {
    let mut b = Builder::new();
    let k = height / 1.7;
    b.paint(move |p| lerp3(mul3(cloth, 0.75), cloth, sm(0.0, height, p.y)));
    b.lathe(&[(0.0, 0.0), (0.42 * k, 0.0), (0.36 * k, 0.5 * k), (0.28 * k, 1.1 * k), (0.25 * k, 1.35 * k), (0.2 * k, 1.5 * k), (0.0, 1.52 * k)], 16, |a, v| 1.0 + 0.06 * (1.0 - v) * (a * 7.0).sin());
    b.color(skin);
    b.at(t(0.0, 1.66 * k, 0.0), |b| {
        b.blob(v3(0.14 * k, 0.17 * k, 0.15 * k), 10, 8, None);
    });
    b.color(mul3(cloth, 0.55));
    b.tube(&[v3(0.3 * k, 1.28 * k, 0.0), v3(0.36 * k, 0.9 * k, -0.15), v3(0.22 * k, 0.78 * k, -0.3)], |_| 0.055 * k, 6);
    b.tube(&[v3(-0.3 * k, 1.28 * k, 0.0), v3(-0.36 * k, 0.9 * k, -0.15), v3(-0.22 * k, 0.78 * k, -0.3)], |_| 0.055 * k, 6);
    if cap {
        b.color([0.1, 0.12, 0.17]);
        b.at(t(0.0, 1.82 * k, 0.0), |b| {
            b.lathe(&[(0.0, 0.0), (0.2 * k, 0.0), (0.19 * k, 0.12), (0.0, 0.16)], 12, |_, _| 1.0);
        });
    } else {
        b.color([0.5, 0.48, 0.5]);
        b.at(t(0.0, 1.78 * k, 0.0), |b| {
            b.blob(v3(0.15 * k, 0.1 * k, 0.16 * k), 8, 6, None);
        });
    }
    b.finish()
}

fn robed_body() -> MeshData {
    let mut b = Builder::new();
    b.paint(|p| lerp3([0.12, 0.13, 0.17], [0.2, 0.21, 0.27], sm(0.0, 1.6, p.y)));
    b.lathe(&[(0.0, 0.0), (0.5, 0.0), (0.42, 0.6), (0.3, 1.2), (0.26, 1.4), (0.0, 1.5)], 16, |a, v| 1.0 + 0.1 * (1.0 - v) * (a * 8.0).sin());
    b.color([0.76, 0.64, 0.56]);
    b.at(t(0.0, 1.62, 0.0), |b| {
        b.blob(v3(0.13, 0.17, 0.14), 10, 8, None);
    });
    b.color([0.88, 0.88, 0.9]);
    b.at(t(0.0, 1.72, 0.02), |b| {
        b.lathe(&[(0.0, 0.0), (0.2, 0.0), (0.2, 0.1), (0.0, 0.14)], 12, |_, _| 1.0);
    });
    b.color([0.6, 0.5, 0.3]);
    b.tube(&[v3(0.0, 1.35, -0.24), v3(0.02, 1.0, -0.3), v3(0.0, 0.7, -0.26)], |_| 0.02, 5);
    b.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_model_builds_a_clean_mesh() {
        for m in Model::ALL {
            let d = m.mesh();
            assert!(!d.vertices.is_empty() && d.indices.len() % 3 == 0, "{m:?}");
            for v in &d.vertices {
                assert!(v.position.iter().all(|x| x.is_finite()), "{m:?} position");
                assert!(v.color.iter().all(|c| c.is_finite() && *c >= 0.0 && *c <= 1.6), "{m:?} colour {:?}", v.color);
                let n = Vec3::from(v.normal);
                assert!((n.length() - 1.0).abs() < 0.05, "{m:?} normal {}", n.length());
            }
            assert!(d.indices.iter().all(|&i| (i as usize) < d.vertices.len()), "{m:?} index");
        }
    }

    #[test]
    fn index_matches_position_in_all() {
        for (i, m) in Model::ALL.iter().enumerate() {
            assert_eq!(m.index(), i, "{m:?} out of order in ALL");
        }
    }

    #[test]
    fn rings_are_closed() {
        assert_eq!(ring(6).len(), 6);
    }
}
