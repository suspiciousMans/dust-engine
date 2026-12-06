//! Procedural models for furniture and fittings. Every model is built at the
//! origin standing on the floor, front toward +Z, in metres. Colours are baked
//! into vertices; the shader's wood-grain pattern is applied to most.

use dust_engine::glam::{Mat4, Vec3};

use crate::geom::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Model {
    // foyer
    Desk,
    Register,
    Bell,
    GrandfatherClock,
    Pendulum,
    Lamp,
    Bench,
    CoatRack,
    Rug,
    RugLong,
    IronStove,
    Frame,
    FrameBig,
    // common
    Fireplace,
    Armchair,
    LongTable,
    RoundTable,
    Chair,
    Stool,
    Bookcase,
    Piano,
    Gramophone,
    Counter,
    Candle,
    // kitchen / larder
    Range,
    Kettle,
    Pot,
    BrickOven,
    Sink,
    Cupboard,
    PrepTable,
    Crate,
    Barrel,
    Sack,
    JarShelf,
    Sausages,
    OilCan,
    // woodshed
    LogPile,
    ChopBlock,
    Breaker,
    Workbench,
    LogItem,
    // upstairs
    Bed,
    Nightstand,
    Wardrobe,
    TileStove,
    Trunk,
    WritingDesk,
    LinenShelf,
    Tub,
    GearWheel,
    BigPendulum,
    PhoneRotary,
    Radio,
    SideTable,
    // items you can carry
    Bowl,
    Cup,
    Loaf,
    LinenStack,
    Letter,
    Tool,
    // era props
    OilLamp,
    Washstand,
    Skis,
    BlackoutBox,
    MedCase,
    RecordPlayer,
    LavaLamp,
    GuitarCase,
    Cushion,
    Poster,
    CrtTv,
    Boombox,
    CbRadio,
    DeskPc,
    Laptop,
    ChargePad,
    Drone,
    WallScreen,
    Orb,
    TinRobot,
    Pocketwatch,
    Compass,
    Cassette,
    SeedPacket,
    Flare,
    Floppy,
    Thread,
    Battery,
    Snowman,
    Photo,
}

impl Model {
    pub const COUNT: usize = Model::Photo as usize + 1;
    pub fn all() -> impl Iterator<Item = Model> {
        (0..Self::COUNT).map(|i| unsafe { std::mem::transmute::<u8, Model>(i as u8) })
    }
    pub fn idx(self) -> usize {
        self as usize
    }
    /// Shader pattern: 8 = wood grain, 0 = none.
    pub fn pattern(self) -> i32 {
        match self {
            Model::Desk | Model::Bench | Model::Armchair | Model::LongTable | Model::RoundTable | Model::Chair | Model::Stool | Model::Bookcase | Model::Piano | Model::Counter
            | Model::PrepTable | Model::Crate | Model::Cupboard | Model::LogPile | Model::ChopBlock | Model::Workbench | Model::Bed | Model::Nightstand | Model::Wardrobe | Model::Trunk
            | Model::WritingDesk | Model::LinenShelf | Model::Washstand | Model::SideTable | Model::JarShelf | Model::LogItem | Model::GrandfatherClock | Model::Gramophone => 8,
            _ => 0,
        }
    }
}

const WOOD: [f32; 3] = [0.46, 0.31, 0.19];
const DARK: [f32; 3] = [0.27, 0.18, 0.12];
const IRON: [f32; 3] = [0.14, 0.14, 0.16];
const BRASS: [f32; 3] = [0.82, 0.64, 0.26];
const CREAM: [f32; 3] = [0.88, 0.82, 0.68];
const STONE: [f32; 3] = [0.40, 0.38, 0.36];

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Four-legged table helper: top at height h.
fn table(g: &mut Geo, w: f32, d: f32, h: f32, top: [f32; 3], leg: [f32; 3]) {
    g.cuboid(v(-w / 2.0, h - 0.06, -d / 2.0), v(w / 2.0, h, d / 2.0), top);
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let (x, z) = (sx * (w / 2.0 - 0.07), sz * (d / 2.0 - 0.07));
        g.cuboid(v(x - 0.04, 0.0, z - 0.04), v(x + 0.04, h - 0.06, z + 0.04), leg);
    }
}

pub fn build(m: Model) -> Geo {
    let mut g = Geo::new();
    match m {
        Model::Desk => {
            // Reception desk: a tall counter with a drawer front.
            g.cuboid(v(-0.8, 0.0, -0.35), v(0.8, 0.92, 0.35), WOOD);
            g.cuboid(v(-0.86, 0.92, -0.4), v(0.86, 0.98, 0.4), DARK);
            g.cuboid(v(-0.7, 0.55, 0.35), v(0.7, 0.8, 0.37), DARK);
            g.cuboid(v(-0.08, 0.64, 0.37), v(0.08, 0.7, 0.4), BRASS);
            g.cuboid(v(-0.7, 0.08, 0.35), v(-0.05, 0.5, 0.37), DARK);
            g.cuboid(v(0.05, 0.08, 0.35), v(0.7, 0.5, 0.37), DARK);
        }
        Model::Register => {
            g.cuboid(v(-0.2, 0.0, -0.15), v(0.2, 0.04, 0.15), [0.22, 0.12, 0.1]);
            g.cuboid(v(-0.19, 0.04, -0.14), v(-0.005, 0.055, 0.14), [0.93, 0.9, 0.8]);
            g.cuboid(v(0.005, 0.04, -0.14), v(0.19, 0.055, 0.14), [0.93, 0.9, 0.8]);
            for i in 0..5 {
                g.cuboid(v(-0.16, 0.055, -0.1 + i as f32 * 0.05), v(-0.04, 0.058, -0.08 + i as f32 * 0.05), [0.3, 0.25, 0.2]);
            }
        }
        Model::Bell => {
            g.cyl(v(0.0, 0.0, 0.0), 0.07, 0.02, BRASS, 10);
            g.cone_frustum(v(0.0, 0.02, 0.0), 0.06, 0.012, 0.07, BRASS, 10, true);
            g.cyl(v(0.0, 0.09, 0.0), 0.012, 0.025, BRASS, 6);
        }
        Model::GrandfatherClock => {
            g.cuboid(v(-0.3, 0.0, -0.2), v(0.3, 0.22, 0.2), DARK);
            g.cuboid(v(-0.22, 0.22, -0.16), v(0.22, 1.5, 0.16), WOOD);
            g.cuboid(v(-0.3, 1.5, -0.2), v(0.3, 2.0, 0.2), WOOD);
            g.cuboid(v(-0.22, 1.62, 0.2), v(0.22, 1.9, 0.205), [0.9, 0.86, 0.72]); // dial plate
            g.cuboid(v(-0.12, 0.5, 0.16), v(0.12, 1.3, 0.17), [0.1, 0.1, 0.12]); // glass door
            g.cuboid(v(-0.34, 2.0, -0.23), v(0.34, 2.12, 0.23), DARK);
            g.cone_frustum(v(0.0, 2.12, 0.0), 0.15, 0.02, 0.2, DARK, 8, true);
        }
        Model::Pendulum => {
            g.cuboid(v(-0.008, -0.62, -0.01), v(0.008, 0.0, 0.01), BRASS);
            g.cyl(v(0.0, -0.74, 0.0), 0.07, 0.025, BRASS, 12);
        }
        Model::Lamp => {
            // Hettie's lamp: brass font, tall chimney, a flame that is drawn separately.
            g.cyl(v(0.0, 0.0, 0.0), 0.09, 0.03, BRASS, 10);
            g.cone_frustum(v(0.0, 0.03, 0.0), 0.07, 0.11, 0.1, BRASS, 10, true);
            g.cyl(v(0.0, 0.13, 0.0), 0.03, 0.04, BRASS, 8);
            g.cone_frustum(v(0.0, 0.17, 0.0), 0.04, 0.06, 0.25, [0.78, 0.85, 0.9], 10, false);
            g.cyl(v(0.0, 0.1, 0.0), 0.012, 0.1, [0.9, 0.9, 0.85], 6);
        }
        Model::Bench => {
            g.cuboid(v(-0.6, 0.42, -0.16), v(0.6, 0.47, 0.16), WOOD);
            g.cuboid(v(-0.55, 0.0, -0.13), v(-0.48, 0.42, 0.13), DARK);
            g.cuboid(v(0.48, 0.0, -0.13), v(0.55, 0.42, 0.13), DARK);
            g.cuboid(v(-0.6, 0.47, -0.17), v(0.6, 0.9, -0.14), WOOD);
        }
        Model::CoatRack => {
            g.cuboid(v(-0.45, 1.5, -0.03), v(0.45, 1.62, 0.03), DARK);
            for i in 0..4 {
                let x = -0.33 + i as f32 * 0.22;
                g.cuboid(v(x - 0.015, 1.46, 0.03), v(x + 0.015, 1.5, 0.12), BRASS);
            }
            // Coats hanging: three dark shapes.
            for (i, col) in [[0.2, 0.17, 0.15], [0.32, 0.22, 0.17], [0.15, 0.18, 0.22]].iter().enumerate() {
                let x = -0.33 + i as f32 * 0.44;
                g.cuboid(v(x - 0.14, 0.55, 0.05), v(x + 0.14, 1.45, 0.16), *col);
            }
        }
        Model::Rug => {
            g.cuboid(v(-1.1, 0.0, -0.75), v(1.1, 0.02, 0.75), [0.52, 0.2, 0.18]);
            g.cuboid(v(-0.96, 0.02, -0.62), v(0.96, 0.025, 0.62), [0.7, 0.55, 0.3]);
            g.cuboid(v(-0.8, 0.025, -0.48), v(0.8, 0.03, 0.48), [0.45, 0.17, 0.16]);
        }
        Model::RugLong => {
            g.cuboid(v(-0.45, 0.0, -2.5), v(0.45, 0.02, 2.5), [0.4, 0.18, 0.2]);
            g.cuboid(v(-0.36, 0.02, -2.4), v(0.36, 0.025, 2.4), [0.6, 0.5, 0.3]);
        }
        Model::IronStove => {
            g.cuboid(v(-0.28, 0.0, -0.28), v(0.28, 0.12, 0.28), IRON);
            g.cyl(v(0.0, 0.12, 0.0), 0.26, 0.7, IRON, 12);
            g.cuboid(v(-0.1, 0.34, 0.24), v(0.1, 0.56, 0.3), [0.07, 0.07, 0.08]);
            g.cyl(v(0.0, 0.82, 0.0), 0.06, 1.4, IRON, 8);
            g.cyl(v(0.0, 0.82, 0.0), 0.28, 0.04, [0.2, 0.2, 0.22], 12);
        }
        Model::Frame => {
            g.cuboid(v(-0.17, -0.22, -0.015), v(0.17, 0.22, 0.015), [0.3, 0.2, 0.12]);
            g.cuboid(v(-0.13, -0.18, 0.015), v(0.13, 0.18, 0.02), [0.75, 0.7, 0.62]);
            g.cuboid(v(-0.07, -0.1, 0.02), v(0.07, 0.12, 0.022), [0.38, 0.33, 0.3]);
        }
        Model::FrameBig => {
            g.cuboid(v(-0.45, -0.3, -0.02), v(0.45, 0.3, 0.02), [0.3, 0.2, 0.12]);
            g.cuboid(v(-0.4, -0.25, 0.02), v(0.4, 0.25, 0.025), [0.3, 0.38, 0.5]);
            g.cuboid(v(-0.4, -0.25, 0.025), v(0.4, -0.1, 0.03), [0.9, 0.93, 0.98]);
        }
        Model::Fireplace => {
            // Stone surround, a deep firebox and a mantel.
            g.cuboid(v(-0.95, 0.0, 0.0), v(-0.62, 2.3, 0.55), STONE);
            g.cuboid(v(0.62, 0.0, 0.0), v(0.95, 2.3, 0.55), STONE);
            g.cuboid(v(-0.95, 1.4, 0.0), v(0.95, 2.3, 0.55), STONE);
            g.cuboid(v(-1.05, 1.4, 0.0), v(1.05, 1.5, 0.62), DARK);
            g.cuboid(v(-0.62, 0.0, 0.0), v(0.62, 0.06, 0.55), [0.12, 0.11, 0.11]);
            g.cuboid(v(-1.2, 0.0, 0.5), v(1.2, 0.12, 0.95), STONE);
            // Andirons and the dark back.
            g.cuboid(v(-0.62, 0.06, 0.0), v(0.62, 1.4, 0.04), [0.04, 0.04, 0.04]);
            g.cuboid(v(-0.4, 0.06, 0.3), v(-0.34, 0.3, 0.36), IRON);
            g.cuboid(v(0.34, 0.06, 0.3), v(0.4, 0.3, 0.36), IRON);
            let from = g.m.vertices.len();
            g.jitter(from.min(g.m.vertices.len()), 0.0);
        }
        Model::Armchair => {
            let up = [0.42, 0.18, 0.16];
            g.cuboid(v(-0.4, 0.0, -0.4), v(0.4, 0.28, 0.4), DARK);
            g.cuboid(v(-0.36, 0.28, -0.36), v(0.36, 0.5, 0.4), up);
            g.cuboid(v(-0.4, 0.28, -0.42), v(0.4, 1.05, -0.3), up);
            g.cuboid(v(-0.46, 0.28, -0.4), v(-0.34, 0.68, 0.4), up);
            g.cuboid(v(0.34, 0.28, -0.4), v(0.46, 0.68, 0.4), up);
        }
        Model::LongTable => table(&mut g, 2.6, 0.95, 0.76, WOOD, DARK),
        Model::RoundTable => {
            g.cyl(v(0.0, 0.72, 0.0), 0.5, 0.05, WOOD, 14);
            g.cyl(v(0.0, 0.0, 0.0), 0.06, 0.72, DARK, 8);
            g.cyl(v(0.0, 0.0, 0.0), 0.28, 0.04, DARK, 10);
        }
        Model::Chair => {
            g.cuboid(v(-0.2, 0.42, -0.2), v(0.2, 0.47, 0.2), WOOD);
            for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                g.cuboid(v(sx * 0.17 - 0.02, 0.0, sz * 0.17 - 0.02), v(sx * 0.17 + 0.02, 0.42, sz * 0.17 + 0.02), DARK);
            }
            g.cuboid(v(-0.2, 0.47, -0.2), v(0.2, 0.95, -0.17), WOOD);
            g.cuboid(v(-0.12, 0.62, -0.17), v(0.12, 0.66, -0.15), DARK);
        }
        Model::Stool => {
            g.cyl(v(0.0, 0.4, 0.0), 0.17, 0.05, WOOD, 10);
            for a in 0..3 {
                let t = a as f32 * 2.094;
                g.cuboid(v(t.cos() * 0.1 - 0.02, 0.0, t.sin() * 0.1 - 0.02), v(t.cos() * 0.1 + 0.02, 0.4, t.sin() * 0.1 + 0.02), DARK);
            }
        }
        Model::Bookcase => {
            g.cuboid(v(-0.6, 0.0, 0.0), v(0.6, 2.0, 0.34), DARK);
            for i in 0..5 {
                let y = 0.1 + i as f32 * 0.38;
                g.cuboid(v(-0.55, y, 0.04), v(0.55, y + 0.03, 0.34), WOOD);
                let mut x = -0.5;
                let mut k = 0;
                while x < 0.5 {
                    let w = 0.04 + hash3(v(x, y, 3.0)) * 0.05;
                    let hgt = 0.2 + hash3(v(x, y, 7.0)) * 0.12;
                    let col = match (k + i) % 5 {
                        0 => [0.5, 0.15, 0.14],
                        1 => [0.18, 0.28, 0.4],
                        2 => [0.4, 0.34, 0.2],
                        3 => [0.2, 0.34, 0.24],
                        _ => [0.35, 0.28, 0.3],
                    };
                    g.cuboid(v(x, y + 0.03, 0.08), v(x + w, y + 0.03 + hgt, 0.3), col);
                    x += w + 0.004;
                    k += 1;
                }
            }
        }
        Model::Piano => {
            g.cuboid(v(-0.7, 0.0, -0.3), v(0.7, 1.2, 0.3), [0.14, 0.1, 0.09]);
            g.cuboid(v(-0.7, 0.75, 0.3), v(0.7, 0.8, 0.62), [0.12, 0.09, 0.08]);
            g.cuboid(v(-0.62, 0.8, 0.3), v(0.62, 0.84, 0.6), [0.93, 0.91, 0.85]);
            for i in 0..14 {
                if [1, 2, 4, 5, 6, 8, 9, 11, 12].contains(&i) {
                    let x = -0.6 + i as f32 * 0.086;
                    g.cuboid(v(x - 0.015, 0.84, 0.4), v(x + 0.015, 0.87, 0.6), [0.03, 0.03, 0.03]);
                }
            }
            g.cuboid(v(-0.5, 0.0, 0.3), v(-0.44, 0.75, 0.36), [0.14, 0.1, 0.09]);
            g.cuboid(v(0.44, 0.0, 0.3), v(0.5, 0.75, 0.36), [0.14, 0.1, 0.09]);
        }
        Model::Gramophone => {
            g.cuboid(v(-0.3, 0.0, -0.25), v(0.3, 0.9, 0.25), WOOD);
            g.cuboid(v(-0.32, 0.9, -0.27), v(0.32, 0.94, 0.27), DARK);
            g.cyl(v(0.0, 0.94, 0.0), 0.2, 0.025, [0.05, 0.05, 0.06], 14);
            g.cyl(v(0.0, 0.965, 0.0), 0.05, 0.005, [0.7, 0.2, 0.15], 10);
            g.cuboid(v(0.18, 0.96, 0.08), v(0.27, 0.98, 0.1), BRASS);
            g.cuboid(v(-0.2, 0.3, 0.25), v(0.2, 0.7, 0.26), [0.2, 0.15, 0.1]);
        }
        Model::Counter => {
            g.cuboid(v(-1.0, 0.0, -0.3), v(1.0, 0.92, 0.3), DARK);
            g.cuboid(v(-1.05, 0.92, -0.34), v(1.05, 0.97, 0.34), [0.5, 0.42, 0.34]);
        }
        Model::Candle => {
            g.cyl(v(0.0, 0.0, 0.0), 0.014, 0.12, [0.95, 0.92, 0.8], 6);
            g.cyl(v(0.0, 0.0, 0.0), 0.035, 0.012, BRASS, 8);
        }
        Model::Range => {
            // Cast-iron cooking range with a firebox, two ovens and a hood.
            g.cuboid(v(-0.75, 0.0, -0.4), v(0.75, 0.9, 0.4), IRON);
            g.cuboid(v(-0.78, 0.9, -0.43), v(0.78, 0.95, 0.43), [0.09, 0.09, 0.1]);
            for (x, z) in [(-0.4, -0.12), (-0.4, 0.15), (0.05, -0.12), (0.05, 0.15)] {
                g.cyl(v(x, 0.95, z), 0.1, 0.012, [0.2, 0.2, 0.22], 10);
            }
            g.cuboid(v(-0.7, 0.38, 0.4), v(-0.2, 0.8, 0.43), [0.08, 0.08, 0.09]); // oven
            g.cuboid(v(-0.18, 0.38, 0.4), v(0.32, 0.8, 0.43), [0.08, 0.08, 0.09]);
            g.cuboid(v(0.4, 0.4, 0.4), v(0.7, 0.62, 0.43), [0.06, 0.06, 0.07]); // firebox door
            g.cuboid(v(-0.55, 0.62, 0.43), v(-0.35, 0.65, 0.46), BRASS);
            g.cuboid(v(-0.04, 0.62, 0.43), v(0.16, 0.65, 0.46), BRASS);
            g.cuboid(v(-0.7, 1.9, -0.4), v(0.7, 2.6, 0.0), IRON); // hood
            g.cuboid(v(-0.12, 1.2, -0.4), v(0.12, 3.0, -0.1), IRON);
        }
        Model::Kettle => {
            g.cone_frustum(v(0.0, 0.0, 0.0), 0.12, 0.09, 0.16, [0.7, 0.72, 0.74], 10, true);
            g.cuboid(v(0.1, 0.1, -0.015), v(0.2, 0.13, 0.015), [0.7, 0.72, 0.74]);
            g.cuboid(v(-0.12, 0.17, -0.01), v(0.12, 0.2, 0.01), DARK);
        }
        Model::Pot => {
            g.cyl(v(0.0, 0.0, 0.0), 0.15, 0.2, [0.2, 0.2, 0.22], 12);
            g.cuboid(v(0.14, 0.12, -0.02), v(0.26, 0.15, 0.02), [0.2, 0.2, 0.22]);
        }
        Model::BrickOven => {
            g.cuboid(v(-0.7, 0.0, -0.45), v(0.7, 1.1, 0.4), [0.5, 0.26, 0.2]);
            g.cuboid(v(-0.35, 0.45, 0.4), v(0.35, 0.95, 0.43), [0.05, 0.05, 0.05]);
            g.cuboid(v(-0.4, 0.4, 0.4), v(0.4, 0.45, 0.46), IRON);
            g.cone_frustum(v(0.0, 1.1, 0.0), 0.5, 0.2, 0.9, [0.5, 0.26, 0.2], 4, true);
            g.cuboid(v(-0.15, 1.9, -0.15), v(0.15, 3.0, 0.15), [0.5, 0.26, 0.2]);
        }
        Model::Sink => {
            g.cuboid(v(-0.6, 0.0, -0.3), v(0.6, 0.85, 0.3), [0.6, 0.58, 0.54]);
            g.cuboid(v(-0.55, 0.85, -0.28), v(0.55, 0.88, 0.28), [0.55, 0.55, 0.55]);
            g.cuboid(v(-0.3, 0.8, -0.2), v(0.3, 0.9, 0.2), [0.82, 0.84, 0.86]);
            g.cuboid(v(-0.02, 0.9, -0.28), v(0.02, 1.15, -0.24), BRASS);
            g.cuboid(v(-0.02, 1.12, -0.28), v(0.02, 1.16, -0.1), BRASS);
        }
        Model::Cupboard => {
            g.cuboid(v(-0.5, 0.0, -0.22), v(0.5, 1.9, 0.22), [0.5, 0.52, 0.42]);
            g.cuboid(v(-0.46, 0.1, 0.22), v(-0.02, 1.0, 0.24), [0.42, 0.44, 0.35]);
            g.cuboid(v(0.02, 0.1, 0.22), v(0.46, 1.0, 0.24), [0.42, 0.44, 0.35]);
            g.cuboid(v(-0.46, 1.1, 0.22), v(-0.02, 1.8, 0.24), [0.42, 0.44, 0.35]);
            g.cuboid(v(0.02, 1.1, 0.22), v(0.46, 1.8, 0.24), [0.42, 0.44, 0.35]);
            for x in [-0.06, 0.06] {
                g.cuboid(v(x - 0.01, 0.5, 0.24), v(x + 0.01, 0.6, 0.27), BRASS);
            }
        }
        Model::PrepTable => table(&mut g, 1.5, 0.8, 0.9, [0.62, 0.55, 0.45], DARK),
        Model::Crate => {
            g.cuboid(v(-0.35, 0.0, -0.28), v(0.35, 0.55, 0.28), WOOD);
            for y in [0.15, 0.3, 0.45] {
                g.cuboid(v(-0.36, y, -0.29), v(0.36, y + 0.015, 0.29), DARK);
            }
            // Cabbages and tins peeking out.
            g.ball(v(-0.15, 0.58, 0.0), v(0.12, 0.1, 0.12), [0.45, 0.62, 0.35], 8, 5);
            g.ball(v(0.12, 0.58, 0.05), v(0.1, 0.09, 0.1), [0.55, 0.45, 0.22], 8, 5);
        }
        Model::Barrel => {
            g.cone_frustum(v(0.0, 0.0, 0.0), 0.3, 0.36, 0.45, WOOD, 12, false);
            g.cone_frustum(v(0.0, 0.45, 0.0), 0.36, 0.3, 0.45, WOOD, 12, true);
            for y in [0.1, 0.45, 0.8] {
                g.cyl(v(0.0, y, 0.0), if y == 0.45 { 0.365 } else { 0.31 }, 0.03, IRON, 12);
            }
        }
        Model::Sack => {
            g.ball(v(0.0, 0.28, 0.0), v(0.28, 0.3, 0.22), [0.7, 0.62, 0.45], 8, 6);
            g.cone_frustum(v(0.0, 0.5, 0.0), 0.12, 0.05, 0.14, [0.6, 0.5, 0.35], 6, true);
        }
        Model::JarShelf => {
            g.cuboid(v(-0.7, 0.0, 0.0), v(0.7, 1.9, 0.3), DARK);
            for i in 0..5 {
                let y = 0.12 + i as f32 * 0.38;
                g.cuboid(v(-0.66, y, 0.02), v(0.66, y + 0.03, 0.3), WOOD);
                for k in 0..6 {
                    let x = -0.55 + k as f32 * 0.2;
                    let col = [[0.7, 0.3, 0.2], [0.8, 0.65, 0.2], [0.35, 0.5, 0.25], [0.5, 0.2, 0.3]][(k + i) % 4];
                    g.cyl(v(x, y + 0.03, 0.15), 0.07, 0.2 + 0.05 * hash3(v(x, y, 1.0)), col, 8);
                }
            }
        }
        Model::Sausages => {
            g.cuboid(v(-0.5, 0.0, -0.01), v(0.5, 0.03, 0.01), DARK);
            for i in 0..5 {
                let x = -0.4 + i as f32 * 0.2;
                g.ball(v(x, -0.15, 0.0), v(0.04, 0.15, 0.04), [0.55, 0.22, 0.18], 6, 4);
            }
        }
        Model::OilCan => {
            g.cuboid(v(-0.07, 0.0, -0.05), v(0.07, 0.2, 0.05), [0.6, 0.12, 0.1]);
            g.cuboid(v(-0.015, 0.2, -0.015), v(0.015, 0.3, 0.015), [0.6, 0.12, 0.1]);
            g.cuboid(v(-0.07, 0.2, -0.01), v(0.0, 0.23, 0.01), IRON);
        }
        Model::LogPile => {
            for row in 0..4 {
                let n = 8 - row;
                for i in 0..n {
                    let x = -0.85 + row as f32 * 0.1 + i as f32 * 0.22;
                    let y = 0.11 + row as f32 * 0.2;
                    let from = g.m.vertices.len();
                    g.cyl(v(0.0, 0.0, 0.0), 0.1, 0.9, [0.5 + 0.1 * hash3(v(x, y, 1.0)), 0.36, 0.22], 8);
                    g.transform_from(from, Mat4::from_translation(v(x, y, -0.45)) * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2));
                }
            }
        }
        Model::ChopBlock => {
            g.cyl(v(0.0, 0.0, 0.0), 0.28, 0.5, [0.5, 0.38, 0.26], 12);
            g.cyl(v(0.0, 0.5, 0.0), 0.28, 0.005, [0.62, 0.5, 0.36], 12);
            // The axe stuck in it.
            g.cuboid(v(-0.015, 0.5, -0.02), v(0.015, 1.05, 0.02), WOOD);
            g.cuboid(v(-0.05, 0.9, -0.09), v(0.06, 1.0, 0.09), [0.5, 0.52, 0.55]);
        }
        Model::Breaker => {
            g.cuboid(v(-0.25, 0.0, 0.0), v(0.25, 0.5, 0.1), [0.45, 0.47, 0.45]);
            g.cuboid(v(-0.2, 0.06, 0.1), v(0.2, 0.44, 0.115), [0.3, 0.32, 0.3]);
            for i in 0..4 {
                g.cuboid(v(-0.16 + i as f32 * 0.1, 0.12, 0.115), v(-0.12 + i as f32 * 0.1, 0.34, 0.14), [0.85, 0.2, 0.15]);
            }
        }
        Model::Workbench => {
            table(&mut g, 1.6, 0.6, 0.9, [0.5, 0.4, 0.28], DARK);
            g.cuboid(v(-0.7, 0.9, -0.1), v(-0.3, 0.97, 0.1), IRON);
            g.cuboid(v(0.2, 0.9, -0.2), v(0.3, 0.93, 0.1), [0.55, 0.55, 0.58]);
            g.cuboid(v(0.4, 0.9, 0.0), v(0.7, 1.02, 0.15), [0.6, 0.12, 0.1]);
        }
        Model::LogItem => {
            let from = g.m.vertices.len();
            g.cyl(v(0.0, 0.0, 0.0), 0.06, 0.36, [0.52, 0.37, 0.22], 8);
            g.transform_from(from, Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2));
        }
        Model::Bed => {
            // Single bed, head to -Z... the head is at -X. Linen is drawn separately.
            g.cuboid(v(-1.0, 0.18, -0.48), v(1.0, 0.4, 0.48), [0.35, 0.24, 0.16]);
            g.cuboid(v(-1.06, 0.0, -0.5), v(-0.98, 1.0, 0.5), [0.3, 0.2, 0.14]);
            g.cuboid(v(0.98, 0.0, -0.5), v(1.06, 0.55, 0.5), [0.3, 0.2, 0.14]);
            g.cuboid(v(-0.98, 0.4, -0.45), v(0.98, 0.52, 0.45), [0.62, 0.58, 0.5]); // bare mattress
        }
        Model::Nightstand => {
            g.cuboid(v(-0.2, 0.0, -0.18), v(0.2, 0.55, 0.18), WOOD);
            g.cuboid(v(-0.17, 0.35, 0.18), v(0.17, 0.5, 0.2), DARK);
            g.cuboid(v(-0.015, 0.4, 0.2), v(0.015, 0.44, 0.23), BRASS);
        }
        Model::Wardrobe => {
            g.cuboid(v(-0.5, 0.0, -0.28), v(0.5, 1.95, 0.28), WOOD);
            g.cuboid(v(-0.46, 0.1, 0.28), v(-0.01, 1.85, 0.3), DARK);
            g.cuboid(v(0.01, 0.1, 0.28), v(0.46, 1.85, 0.3), DARK);
            g.cuboid(v(-0.06, 0.9, 0.3), v(-0.03, 1.05, 0.33), BRASS);
            g.cuboid(v(0.03, 0.9, 0.3), v(0.06, 1.05, 0.33), BRASS);
            g.cuboid(v(-0.55, 1.95, -0.32), v(0.55, 2.02, 0.32), DARK);
        }
        Model::TileStove => {
            // A tall tiled stove in the corner, door on the front.
            g.cuboid(v(-0.38, 0.0, -0.38), v(0.38, 0.14, 0.38), [0.3, 0.3, 0.3]);
            g.cuboid(v(-0.34, 0.14, -0.34), v(0.34, 1.9, 0.34), [0.86, 0.82, 0.72]);
            g.cuboid(v(-0.36, 1.9, -0.36), v(0.36, 1.96, 0.36), [0.4, 0.3, 0.22]);
            g.cuboid(v(-0.14, 0.35, 0.34), v(0.14, 0.66, 0.37), IRON);
            g.cuboid(v(-0.12, 0.38, 0.37), v(0.12, 0.63, 0.375), [0.06, 0.05, 0.05]);
            g.cuboid(v(0.05, 0.48, 0.375), v(0.1, 0.54, 0.4), BRASS);
            for i in 1..8 {
                g.cuboid(v(-0.345, 0.14 + i as f32 * 0.22, -0.345), v(0.345, 0.15 + i as f32 * 0.22, 0.345), [0.7, 0.66, 0.58]);
            }
        }
        Model::Trunk => {
            g.cuboid(v(-0.45, 0.0, -0.25), v(0.45, 0.42, 0.25), [0.32, 0.22, 0.15]);
            g.cuboid(v(-0.47, 0.42, -0.27), v(0.47, 0.5, 0.27), [0.28, 0.19, 0.13]);
            g.cuboid(v(-0.04, 0.3, 0.25), v(0.04, 0.46, 0.28), BRASS);
            for x in [-0.3, 0.3] {
                g.cuboid(v(x - 0.02, 0.0, -0.26), v(x + 0.02, 0.5, 0.26), IRON);
            }
        }
        Model::WritingDesk => {
            table(&mut g, 1.2, 0.6, 0.76, [0.4, 0.28, 0.18], DARK);
            g.cuboid(v(-0.55, 0.05, 0.0), v(-0.2, 0.7, 0.28), DARK);
        }
        Model::LinenShelf => {
            g.cuboid(v(-0.7, 0.0, 0.0), v(0.7, 2.0, 0.4), DARK);
            for i in 0..4 {
                let y = 0.1 + i as f32 * 0.5;
                g.cuboid(v(-0.66, y, 0.02), v(0.66, y + 0.03, 0.4), WOOD);
                for k in 0..3 {
                    let x = -0.45 + k as f32 * 0.42;
                    g.cuboid(v(x - 0.17, y + 0.03, 0.06), v(x + 0.17, y + 0.3, 0.36), [0.9 - 0.04 * k as f32, 0.9, 0.86]);
                    g.cuboid(v(x - 0.17, y + 0.2, 0.06), v(x + 0.17, y + 0.22, 0.362), [0.55, 0.65, 0.75]);
                }
            }
        }
        Model::Tub => {
            g.cone_frustum(v(0.0, 0.0, 0.0), 0.4, 0.46, 0.45, WOOD, 14, false);
            g.cyl(v(0.0, 0.4, 0.0), 0.44, 0.02, [0.7, 0.75, 0.8], 14);
            g.cyl(v(0.0, 0.1, 0.0), 0.45, 0.03, IRON, 14);
        }
        Model::GearWheel => {
            g.cyl(v(0.0, 0.0, -0.06), 0.8, 0.12, BRASS, 18);
            for i in 0..14 {
                let a = i as f32 / 14.0 * std::f32::consts::TAU;
                g.cuboid(v(a.cos() * 0.84 - 0.06, a.sin() * 0.84 - 0.06, -0.07), v(a.cos() * 0.84 + 0.06, a.sin() * 0.84 + 0.06, 0.07), BRASS);
            }
            let from = 0;
            let _ = from;
            for i in 0..4 {
                let a = i as f32 / 4.0 * std::f32::consts::PI;
                g.cuboid(v(-0.7 * a.cos().abs() - 0.04, -0.7 * a.sin() - 0.04, -0.09), v(0.7 * a.cos().abs() + 0.04, 0.7 * a.sin() + 0.04, -0.03), [0.6, 0.45, 0.2]);
            }
        }
        Model::BigPendulum => {
            g.cuboid(v(-0.025, -2.1, -0.03), v(0.025, 0.0, 0.03), BRASS);
            g.cyl(v(0.0, -2.35, -0.07), 0.3, 0.14, BRASS, 16);
            g.cyl(v(0.0, -2.35, -0.07), 0.22, 0.15, [0.9, 0.78, 0.4], 16);
        }
        Model::PhoneRotary => {
            g.cuboid(v(-0.12, 0.0, -0.1), v(0.12, 0.1, 0.1), [0.1, 0.1, 0.12]);
            g.cyl(v(0.0, 0.1, 0.02), 0.07, 0.02, [0.8, 0.8, 0.82], 12);
            g.cuboid(v(-0.14, 0.1, -0.07), v(0.14, 0.15, -0.03), [0.09, 0.09, 0.1]);
            g.cuboid(v(-0.15, 0.13, -0.09), v(-0.1, 0.19, -0.01), [0.09, 0.09, 0.1]);
            g.cuboid(v(0.1, 0.13, -0.09), v(0.15, 0.19, -0.01), [0.09, 0.09, 0.1]);
        }
        Model::Radio => {
            g.cuboid(v(-0.25, 0.0, -0.1), v(0.25, 0.28, 0.1), [0.42, 0.26, 0.15]);
            g.cuboid(v(-0.2, 0.05, 0.1), v(0.0, 0.23, 0.11), [0.8, 0.7, 0.45]);
            g.cyl(v(0.12, 0.14, 0.1), 0.05, 0.02, [0.85, 0.8, 0.6], 8);
        }
        Model::SideTable => table(&mut g, 0.5, 0.5, 0.62, WOOD, DARK),
        Model::Bowl => {
            g.cone_frustum(v(0.0, 0.0, 0.0), 0.05, 0.09, 0.07, [0.88, 0.86, 0.8], 10, true);
            g.cyl(v(0.0, 0.063, 0.0), 0.08, 0.008, [0.75, 0.45, 0.2], 10);
        }
        Model::Cup => {
            g.cone_frustum(v(0.0, 0.0, 0.0), 0.035, 0.045, 0.08, [0.9, 0.9, 0.88], 8, true);
            g.cyl(v(0.0, 0.072, 0.0), 0.04, 0.008, [0.4, 0.22, 0.12], 8);
            g.cuboid(v(0.04, 0.03, -0.01), v(0.07, 0.06, 0.01), [0.9, 0.9, 0.88]);
        }
        Model::Loaf => {
            g.ball(v(0.0, 0.05, 0.0), v(0.14, 0.07, 0.07), [0.74, 0.5, 0.25], 10, 6);
        }
        Model::LinenStack => {
            g.cuboid(v(-0.17, 0.0, -0.13), v(0.17, 0.2, 0.13), [0.93, 0.93, 0.9]);
            g.cuboid(v(-0.17, 0.1, -0.13), v(0.17, 0.12, 0.13), [0.55, 0.65, 0.75]);
        }
        Model::Letter => {
            g.cuboid(v(-0.1, 0.0, -0.07), v(0.1, 0.01, 0.07), [0.94, 0.9, 0.78]);
            g.cuboid(v(-0.015, 0.01, -0.015), v(0.015, 0.013, 0.015), [0.7, 0.1, 0.1]);
        }
        Model::Tool => {
            g.cuboid(v(-0.015, 0.0, -0.15), v(0.015, 0.03, 0.15), IRON);
            g.cuboid(v(-0.05, 0.0, 0.1), v(0.05, 0.05, 0.16), [0.6, 0.12, 0.1]);
        }
        _ => return crate::eraprops::build(m),
    }
    g
}

/// Where a model's collision footprint lies (half-extents in x, z) if it blocks walkers.
pub fn footprint(m: Model) -> Option<(f32, f32)> {
    Some(match m {
        Model::Desk => (0.85, 0.4),
        Model::GrandfatherClock => (0.3, 0.22),
        Model::IronStove => (0.3, 0.3),
        Model::Fireplace => (1.0, 0.7),
        Model::Armchair => (0.45, 0.42),
        Model::LongTable => (1.3, 0.48),
        Model::RoundTable => (0.5, 0.5),
        Model::Bookcase => (0.6, 0.18),
        Model::Piano => (0.7, 0.5),
        Model::Gramophone => (0.3, 0.25),
        Model::Counter => (1.0, 0.32),
        Model::Range => (0.78, 0.45),
        Model::BrickOven => (0.7, 0.45),
        Model::Sink => (0.6, 0.3),
        Model::Cupboard => (0.5, 0.22),
        Model::PrepTable => (0.75, 0.4),
        Model::Crate => (0.36, 0.3),
        Model::Barrel => (0.36, 0.36),
        Model::JarShelf => (0.7, 0.2),
        Model::LogPile => (0.95, 0.3),
        Model::ChopBlock => (0.3, 0.3),
        Model::Workbench => (0.8, 0.3),
        Model::Bed => (1.06, 0.5),
        Model::Nightstand => (0.2, 0.18),
        Model::Wardrobe => (0.5, 0.3),
        Model::TileStove => (0.38, 0.38),
        Model::Trunk => (0.45, 0.25),
        Model::WritingDesk => (0.6, 0.3),
        Model::LinenShelf => (0.7, 0.22),
        Model::Tub => (0.45, 0.45),
        Model::Bench => (0.6, 0.18),
        Model::Washstand => (0.3, 0.25),
        Model::DeskPc => (0.5, 0.3),
        _ => return None,
    })
}
