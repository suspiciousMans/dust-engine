//! Draws the inn: shell per room (tinted by era), facade and yard, doors,
//! props, guests and the lights that make it feel inhabited.

use anyhow::Result;
use dust_engine::glam::{Mat4, Vec3};
use dust_engine::glow;
use dust_engine::mesh::GpuMesh;

use crate::era::Era;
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
        Ok(Self {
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
            ambient: if outside { [0.10, 0.12, 0.18] } else { [0.10, 0.08, 0.09] },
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

    pub fn render(&self, gl: &glow::Context, v: &View) {
        let lights = self.lamp_lights(v);
        let frame = self.frame(v, lights);
        let outside = room_at(v.eye) == RoomId::Yard;
        let sky = if outside { [0.05, 0.07, 0.12] } else { [0.03, 0.03, 0.04] };
        self.gfx.begin(gl, &frame, sky);
        let g = &self.gfx;
        let id = Mat4::IDENTITY;

        // Exterior first (cheap, always on).
        let out = Look { outdoor: true, ..Look::default() };
        g.draw(gl, &self.ground, &id, &Look { pattern: 5, tint: [0.78, 0.84, 0.98, 1.0], ..out });
        g.draw(gl, &self.range, &id, &Look { emissive: 0.0, tint: [0.7, 0.78, 1.0, 1.0], ..out });
        g.draw(gl, &self.fence, &id, &out);
        g.draw(gl, &self.facade, &id, &Look { pattern: 9, tint: [0.82, 0.78, 0.74, 1.0], ..out });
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
    }
}

struct Id;
impl Id {
    const M: Mat4 = Mat4::IDENTITY;
}
