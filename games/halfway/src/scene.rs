//! Draws the inn: shell per room (tinted by era), facade and yard, doors,
//! props, guests and the lights that make it feel inhabited.

use anyhow::Result;
use dust_engine::glam::{Mat4, Vec3};
use dust_engine::glow;
use dust_engine::mesh::GpuMesh;

use crate::era::Era;
use crate::figures::{self, PartKind, Pose};
use crate::furnish::{SpotKind, Tag};
use crate::models::{self, Model};
use crate::sim::{GState, Posture, Sim};
use crate::content::GuestId;
use crate::geom::Geo;
use crate::gfx::{Frame, Gfx, Light, Look};
use crate::inn;
use crate::world::*;

pub struct RoomGpu {
    floor: GpuMesh,
    walls: GpuMesh,
    ceil: GpuMesh,
    trim: Option<GpuMesh>,
}

pub struct Scene {
    pub gfx: Gfx,
    rooms: Vec<Option<RoomGpu>>,
    facade: GpuMesh,
    roof: GpuMesh,
    ext_trim: GpuMesh,
    ground: GpuMesh,
    fence: GpuMesh,
    range: GpuMesh,
    stairs: GpuMesh,
    leaf: GpuMesh,
    pub glass: GpuMesh,
    models: Vec<GpuMesh>,
    figs: Vec<Vec<(PartKind, Vec3, GpuMesh)>>,
}

/// What the scene needs to know about each room right now.
#[derive(Clone, Copy)]
pub struct RoomDress {
    pub era: Era,
    /// 0 = dark, 1 = full lamp.
    pub lamp: f32,
}

impl Default for RoomDress {
    fn default() -> Self {
        Self { era: Era::Plain, lamp: 1.0 }
    }
}

/// Everything the camera and shading need this frame.
pub struct View {
    pub eye: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub fov: f32,
    pub aspect: f32,
    pub time: f32,
    pub snap: [f32; 2],
    pub dress: [RoomDress; 17],
    pub door_open: Vec<f32>,
    pub storm: f32,
}

impl View {
    pub fn forward(&self) -> Vec3 {
        Vec3::new(self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), -self.yaw.cos() * self.pitch.cos())
    }
}

fn up(m: &Geo) -> dust_engine::mesh::MeshData {
    m.clone().finish()
}

impl Scene {
    pub fn new(gl: &glow::Context) -> Result<Self> {
        let gfx = Gfx::new(gl)?;
        let mut rooms = Vec::new();
        for id in RoomId::ALL {
            if id == RoomId::Yard {
                rooms.push(None);
                continue;
            }
            let m = inn::room_mesh(id);
            rooms.push(Some(RoomGpu {
                floor: gfx.upload(gl, &up(&m.floor))?,
                walls: gfx.upload(gl, &up(&m.walls))?,
                ceil: gfx.upload(gl, &up(&m.ceil))?,
                trim: if m.trim.is_empty() { None } else { Some(gfx.upload(gl, &up(&m.trim))?) },
            }));
        }
        let o = inn::outside();
        let mut leaf = inn::leaf_mesh(1.0, crate::world::DOOR_H, [0.42, 0.28, 0.18]);
        let _ = &mut leaf;
        let mut glass = Geo::new();
        glass.quad(Vec3::new(-0.5, -0.5, 0.0), Vec3::new(0.5, -0.5, 0.0), Vec3::new(0.5, 0.5, 0.0), Vec3::new(-0.5, 0.5, 0.0), [1.0; 3]);
        let mut mods = Vec::new();
        for m in Model::all() {
            mods.push(gfx.upload(gl, &models::build(m).finish())?);
        }
        let mut figs = Vec::new();
        for g in GuestId::ALL {
            let mut v = Vec::new();
            for p in figures::build(&g.def().look) {
                v.push((p.kind, p.pivot, gfx.upload(gl, &p.geo.finish())?));
            }
            figs.push(v);
        }
        Ok(Self {
            models: mods,
            figs,
            rooms,
            facade: gfx.upload(gl, &o.facade.finish())?,
            roof: gfx.upload(gl, &o.roof.finish())?,
            ext_trim: gfx.upload(gl, &o.trim.finish())?,
            ground: gfx.upload(gl, &o.ground.finish())?,
            fence: gfx.upload(gl, &o.fence.finish())?,
            range: gfx.upload(gl, &o.range.finish())?,
            stairs: gfx.upload(gl, &inn::stairs_geo().finish())?,
            leaf: gfx.upload(gl, &leaf.finish())?,
            glass: gfx.upload(gl, &glass.finish())?,
            gfx,
        })
    }

    pub fn frame(&self, v: &View, lights: Vec<Light>) -> Frame {
        let view = Mat4::look_at_rh(v.eye, v.eye + v.forward(), Vec3::Y);
        let proj = Mat4::perspective_rh_gl(v.fov.to_radians(), v.aspect, 0.06, 400.0);
        let outside = room_at(v.eye) == RoomId::Yard;
        Frame {
            view,
            proj,
            eye: v.eye,
            time: v.time,
            ambient: if outside { [0.10, 0.12, 0.18] } else { [0.17, 0.13, 0.13] },
            moon_dir: Vec3::new(-0.4, 0.8, 0.45).normalize(),
            moon_color: [0.34, 0.44, 0.66],
            fog_color: if outside { [0.10, 0.13, 0.20] } else { [0.05, 0.04, 0.05] },
            fog_start: if outside { 18.0 - v.storm * 8.0 } else { 14.0 },
            fog_end: if outside { 90.0 - v.storm * 50.0 } else { 40.0 },
            snap: v.snap,
            lights,
        }
    }

    /// Ceiling lamps for every room, nearest first, capped for the shader.
    pub fn lamp_lights(&self, v: &View) -> Vec<Light> {
        let mut out: Vec<(f32, Light)> = Vec::new();
        for id in RoomId::ALL {
            if matches!(id, RoomId::Yard | RoomId::Landing) {
                continue;
            }
            let r = id.info();
            let d = v.dress[id.idx()];
            if d.lamp <= 0.01 {
                continue;
            }
            let base = if r.level == 0 { 0.0 } else { UPPER };
            let c = Vec3::new((r.x0 + r.x1) * 0.5, base + CEIL - 0.45, (r.z0 + r.z1) * 0.5);
            let big = ((r.x1 - r.x0) * (r.z1 - r.z0)).sqrt();
            let k = d.era.glow() * d.lamp;
            let col = d.era.light();
            let light = Light { pos: c, radius: big * 1.05 + 2.5, color: [col[0] * k * 0.95, col[1] * k * 0.95, col[2] * k * 0.95], room: id.idx() as f32, spill: -2.0 };
            out.push(((c - v.eye).length(), light));
        }
        out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        out.into_iter().map(|(_, l)| l).take(crate::gfx::MAX_LIGHTS).collect()
    }

    pub fn render(&self, gl: &glow::Context, v: &View, sim: Option<&Sim>) {
        let mut lights = self.lamp_lights(v);
        if let Some(sim) = sim {
            lights.extend(self.dyn_lights(sim));
            lights.sort_by(|a, b| (a.pos - v.eye).length().partial_cmp(&(b.pos - v.eye).length()).unwrap());
            lights.truncate(crate::gfx::MAX_LIGHTS);
        }
        let frame = self.frame(v, lights);
        let outside = room_at(v.eye) == RoomId::Yard;
        let sky = if outside { [0.05, 0.07, 0.12] } else { [0.03, 0.03, 0.04] };
        self.gfx.begin(gl, &frame, sky);
        let g = &self.gfx;
        let id = Mat4::IDENTITY;

        // Exterior first (cheap, always on).
        let out = Look { outdoor: true, ..Look::default() };
        g.draw(gl, &self.ground, &id, &Look { pattern: 5, tint: [0.42, 0.5, 0.7, 1.0], ..out });
        g.draw(gl, &self.range, &id, &Look { emissive: 0.0, tint: [0.7, 0.78, 1.0, 1.0], ..out });
        g.draw(gl, &self.fence, &id, &out);
        g.draw(gl, &self.facade, &id, &Look { pattern: 9, tint: [0.5, 0.5, 0.58, 1.0], ..out });
        g.draw(gl, &self.roof, &id, &Look { pattern: 10, ..out });
        g.draw(gl, &self.ext_trim, &id, &out);

        // Rooms.
        for id_ in RoomId::ALL {
            let Some(r) = &self.rooms[id_.idx()] else { continue };
            let d = v.dress[id_.idx()];
            let info = id_.info();
            let base = if id_ == RoomId::Landing { UPPER } else if info.level == 0 { 0.0 } else { UPPER };
            let w = d.era.wall();
            let f = d.era.floor();
            let room = id_.idx() as f32;
            let common = Look { room, base_y: base, ..Look::default() };
            let flo = match id_ {
                RoomId::Kitchen | RoomId::Larder => (2, [0.55, 0.55, 0.52]),
                RoomId::Foyer | RoomId::Woodshed | RoomId::Stairs => (2, [0.5, 0.48, 0.45]),
                _ => (1, f),
            };
            g.draw(gl, &r.floor, &Id::M, &Look { pattern: flo.0, tint: [flo.1[0], flo.1[1], flo.1[2], 1.0], ..common });
            g.draw(gl, &r.walls, &Id::M, &Look { pattern: if id_ == RoomId::Woodshed || id_ == RoomId::Larder { 4 } else { 3 }, tint: [w[0], w[1], w[2], 1.0], ..common });
            g.draw(gl, &r.ceil, &Id::M, &Look { pattern: 6, tint: [0.55, 0.45, 0.36, 1.0], ..common });
            if let Some(t) = &r.trim {
                g.draw(gl, t, &Id::M, &common);
            }
        }
        g.draw(gl, &self.stairs, &Id::M, &Look { room: RoomId::Stairs.idx() as f32, pattern: 8, ..Look::default() });
        if let Some(sim) = sim {
            self.draw_dynamic(gl, v, sim);
        }
    }

    fn dyn_lights(&self, sim: &Sim) -> Vec<Light> {
        let mut out = Vec::new();
        for s in &sim.furn.spots {
            if let SpotKind::Stove(r) = s.kind {
                let f = sim.room(r).fuel;
                if f > 0.0 {
                    let k = (0.8 + 0.2 * (sim.time * 9.0 + r.idx() as f32).sin()) * (f / 40.0).min(1.0);
                    out.push(Light { pos: s.pos + Vec3::new(0.0, 0.2, 0.0), radius: 5.5, color: [1.5 * k, 0.7 * k, 0.25 * k], room: r.idx() as f32, spill: -2.0 });
                }
            }
        }
        if sim.lamp_lit() {
            if let Some(p) = sim.spot_of(SpotKind::HettieLamp) {
                out.push(Light { pos: p + Vec3::new(0.0, 0.25, 0.0), radius: 7.0, color: [1.3, 0.95, 0.5], room: -1.0, spill: -2.0 });
            }
        }
        out
    }

    fn model_xf(pos: Vec3, yaw: f32, scale: f32) -> Mat4 {
        Mat4::from_translation(pos) * Mat4::from_rotation_y(yaw) * Mat4::from_scale(Vec3::splat(scale))
    }

    fn draw_dynamic(&self, gl: &glow::Context, v: &View, sim: &Sim) {
        let g = &self.gfx;
        let t = sim.time;
        for p in &sim.furn.props {
            let mi = p.model.idx();
            let room = p.room.idx() as f32;
            let base = if p.room.info().level == 0 { 0.0 } else { UPPER };
            let mut tint = p.tint;
            let mut emissive = 0.0;
            let mut xf = Self::model_xf(p.pos, p.yaw, p.scale);
            match p.tag {
                Tag::Era(r, e) => {
                    if sim.room(r).era != e {
                        continue;
                    }
                }
                Tag::Bed(r) => {
                    if !sim.room(r).bed_made {
                        tint = [0.55, 0.5, 0.5, 1.0];
                    }
                }
                Tag::Fire(r) => {
                    if sim.room(r).fuel > 0.0 {
                        tint = [1.35, 1.0, 0.8, 1.0];
                    }
                }
                Tag::HettieLamp => {
                    if sim.lamp_lit() {
                        emissive = 6.0;
                        tint = [1.0, 0.85, 0.5, 1.0];
                    }
                }
                Tag::Pendulum | Tag::BigPendulum => {
                    let a = if sim.clock_frozen { 0.0 } else { (t * 2.0).sin() * 0.28 };
                    xf = xf * Mat4::from_rotation_z(a);
                }
                Tag::Gear(k) => {
                    let a = if sim.clock_frozen { 0.0 } else { t * 0.35 * k };
                    xf = xf * Mat4::from_rotation_z(a);
                }
                _ => {}
            }
            g.draw(gl, &self.models[mi], &xf, &Look { tint, emissive, pattern: p.model.pattern(), room, base_y: base, ..Look::default() });
        }
        // Items on the desk drawer shelf.
        for (i, it) in sim.drawer.iter().take(3).enumerate() {
            let xf = Self::model_xf(Vec3::new(-1.0 - i as f32 * 0.25, 0.99, 0.95), 0.4 * i as f32, 1.0);
            g.draw(gl, &self.models[it.model().idx()], &xf, &Look { room: RoomId::Foyer.idx() as f32, ..Look::default() });
        }
        // Doors.
        for (i, o) in OPENINGS.iter().enumerate() {
            if !o.leaf {
                continue;
            }
            let open = sim.door_openness(i);
            let hinge = o.center() - o.along() * (o.w * 0.5) * 1.0;
            let base_rot = match o.axis {
                crate::world::Axis::Z => 0.0,
                crate::world::Axis::X => -std::f32::consts::FRAC_PI_2,
            };
            let swing = open * 1.45;
            let xf = Mat4::from_translation(hinge) * Mat4::from_rotation_y(base_rot + swing) * Mat4::from_scale(Vec3::new(o.w, 1.0, 1.0));
            g.draw(gl, &self.leaf, &xf, &Look { room: o.a.idx() as f32, base_y: o.base_y(), pattern: 8, tint: [1.0, 0.95, 0.9, 1.0], ..Look::default() });
        }
        // Guests.
        for gs in &sim.guests {
            if !gs.here() {
                continue;
            }
            let look = &gs.id.def().look;
            let s = look.scale;
            let pose = Pose { phase: gs.phase, swing: gs.swing, seated: gs.posture == Posture::Sit, lying: gs.posture == Posture::Lie, gesture: gs.gesture, look: 0.0 };
            let mut root = Mat4::from_translation(gs.pos) * Mat4::from_rotation_y(-gs.yaw + std::f32::consts::PI);
            if pose.seated {
                root = root * Mat4::from_translation(Vec3::new(0.0, -0.42 * s, 0.0));
            }
            if pose.lying {
                root = Mat4::from_translation(gs.pos) * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2) * Mat4::from_rotation_x(-std::f32::consts::FRAC_PI_2) * Mat4::from_translation(Vec3::new(0.0, -0.9 * s, 0.0));
            }
            root = root * Mat4::from_scale(Vec3::splat(s));
            let room = room_at(gs.pos).idx() as f32;
            let base = if gs.pos.y > UPPER * 0.5 { UPPER } else { 0.0 };
            for (kind, pivot, mesh) in &self.figs[gs.id.idx()] {
                let xf = root * Mat4::from_translation(*pivot) * figures::part_xf(*kind, &pose, Vec3::ZERO);
                g.draw(gl, mesh, &xf, &Look { room: if room_at(gs.pos) == RoomId::Yard { -1.0 } else { room }, base_y: base, outdoor: room_at(gs.pos) == RoomId::Yard, ..Look::default() });
            }
        }
        // Held item.
        if let Some(h) = sim.player.hand {
            let f = v.forward();
            let right = f.cross(Vec3::Y).normalize();
            let pos = v.eye + f * 0.55 + right * 0.22 - Vec3::Y * 0.22;
            let xf = Mat4::from_translation(pos) * Mat4::from_rotation_y(-v.yaw + 0.4) * Mat4::from_scale(Vec3::splat(0.75));
            g.draw(gl, &self.models[h.item.model().idx()], &xf, &Look { emissive: 0.0, tint: [1.2, 1.2, 1.2, 1.0], ..Look::default() });
        }
    }
}

struct Id;
impl Id {
    const M: Mat4 = Mat4::IDENTITY;
}
