//! Draws the world: static diner meshes, the lake, neon, lights and sky.

use anyhow::Result;
use dust_engine::glam::{Mat4, Vec3};
use dust_engine::glow;
use dust_engine::mesh::GpuMesh;

use crate::dynamic::Dynamic;
use crate::furnish;
use crate::geo::{hex, mat, Geo};
use crate::gfx::{Frame, Gfx, Light};
use crate::layout::*;
use crate::shell;

pub struct Cam {
    pub eye: Vec3,
    pub target: Vec3,
    pub fov: f32,
}

pub struct Scene {
    pub gfx: Gfx,
    solid: GpuMesh,
    glow: GpuMesh,
    glass: GpuMesh,
    water: GpuMesh,
    dynamic: Dynamic,
}

/// The mood the sim hands the renderer each frame.
#[derive(Clone, Debug)]
pub struct Mood {
    pub time: f32,
    /// 0..1 through the night (22:00 -> 06:00).
    pub night_t: f32,
    pub flicker: f32,
    pub dim: f32,
    pub water: f32,
    pub storm: f32,
    pub dawn: f32,
}

impl Default for Mood {
    fn default() -> Self {
        Self { time: 0.0, night_t: 0.2, flicker: 1.0, dim: 1.0, water: 0.0, storm: 0.0, dawn: 0.0 }
    }
}

fn water_quad() -> Geo {
    let mut g = Geo::new();
    g.style(hex(0x153038), mat::WATER, 0.0);
    g.floor(0.0, 400.0, -400.0, 400.0, 0.0);
    g
}

impl Scene {
    pub fn new(gl: &glow::Context) -> Result<Self> {
        let shell = shell::build();
        let furn = furnish::build();
        let mut solid = shell.solid;
        solid.append(&furn.solid);
        Ok(Self {
            gfx: Gfx::new(gl)?,
            solid: GpuMesh::upload(gl, &solid.finish())?,
            glow: GpuMesh::upload(gl, &furn.glow.finish())?,
            glass: GpuMesh::upload(gl, &shell.glass.finish())?,
            water: GpuMesh::upload(gl, &water_quad().finish())?,
            dynamic: Dynamic::new(gl)?,
        })
    }

    /// The twelve lights that matter most for a viewer at `eye`.
    pub fn lights(&self, eye: Vec3, m: &Mood) -> Vec<Light> {
        let f = m.flicker;
        let warm = |k: f32| [1.0 * k * f, 0.66 * k * f, 0.36 * k * f];
        let mut all: Vec<Light> = Vec::new();
        for (x, z) in LAMPS {
            all.push((Vec3::new(x, CEIL - 1.0, z), 7.5, warm(0.95)));
        }
        // Kitchen fluorescent, a little green and a little sick.
        all.push((Vec3::new(-2.0, 2.9, -3.0), 8.0, [0.55 * f, 0.8 * f, 0.62 * f]));
        // Neon through the front window.
        all.push((Vec3::new(-4.2, 2.1, Z_FRONT - 0.5), 6.5, [1.0, 0.55, 0.45]));
        // Jukebox.
        all.push((Vec3::new(-8.0, 1.2, 2.4), 3.5, [0.9, 0.35, 0.8]));
        // Pie case and register glow.
        all.push((Vec3::new(-1.0, 1.5, 0.9), 2.5, [0.9, 0.8, 0.55]));
        // Back rooms.
        all.push((Vec3::new(0.0, CEIL - 0.5, -5.5), 6.0, [1.0, 0.82, 0.55]));
        all.push((Vec3::new(-6.5, CEIL - 0.5, -8.2), 6.0, [1.0, 0.75, 0.45]));
        all.push((Vec3::new(3.4, CEIL - 0.5, -8.2), 6.0, [0.85, 0.85, 0.7]));
        all.push((Vec3::new(-1.7, CEIL - 0.5, -8.4), 5.0, [0.8, 0.9, 1.0]));
        // Outside: the pole sign and a street lamp.
        all.push((Vec3::new(-14.0, 6.5, 13.0), 22.0, [1.0, 0.4, 0.5]));
        all.push((Vec3::new(8.0, 5.0, 16.0), 16.0, [0.95, 0.75, 0.45]));
        all.sort_by(|a, b| {
            let da = (a.0 - eye).length() - a.1 * 0.6;
            let db = (b.0 - eye).length() - b.1 * 0.6;
            da.total_cmp(&db)
        });
        all.truncate(12);
        all
    }

    pub fn frame(&self, cam: &Cam, size: (u32, u32), internal: (f32, f32), m: &Mood) -> Frame {
        let aspect = size.0 as f32 / size.1.max(1) as f32;
        let night = m.night_t;
        let dusk = (1.0 - (night * 6.0).min(1.0)).max(0.0);
        Frame {
            view: Mat4::look_at_rh(cam.eye, cam.target, Vec3::Y),
            proj: Mat4::perspective_rh_gl(cam.fov.to_radians(), aspect, 0.08, 600.0),
            eye: cam.eye,
            time: m.time,
            moon_dir: Vec3::new(-0.45, 0.42, -0.78).normalize(),
            moon_color: [0.26 * (1.0 - m.storm * 0.6), 0.34 * (1.0 - m.storm * 0.6), 0.5 * (1.0 - m.storm * 0.5)],
            ambient: if std::env::var_os("SH_BRIGHT").is_some() { [0.6; 3] } else { [0.075 + 0.08 * m.dawn, 0.085 + 0.07 * m.dawn, 0.12 + 0.05 * m.dawn] },
            fog_color: [0.025 + 0.2 * m.dawn + 0.04 * dusk, 0.035 + 0.12 * m.dawn, 0.06 + 0.09 * m.dawn],
            fog_start: 18.0,
            fog_end: 260.0,
            snap: [internal.0, internal.1],
            water_y: 0.0,
            dim: m.dim,
            lights: self.lights(cam.eye, m),
            horizon: [0.025 + 0.2 * m.dawn + 0.04 * dusk, 0.035 + 0.12 * m.dawn, 0.06 + 0.09 * m.dawn],
            zenith: [0.01, 0.015, 0.045],
            dawn: m.dawn,
            storm: m.storm,
        }
    }

    pub fn render(&mut self, gl: &glow::Context, cam: &Cam, size: (u32, u32), internal: (f32, f32), m: &Mood, sim: Option<&crate::sim::Sim>) {
        let f = self.frame(cam, size, internal, m);
        {
            use dust_engine::glow::HasContext;
            unsafe {
                gl.clear_color(0.01, 0.015, 0.03, 1.0);
                gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
            }
        }
        self.gfx.draw_sky(gl, &f);
        self.gfx.begin_meshes(gl, &f);
        let id = Mat4::IDENTITY;
        self.gfx.set_vertex_colors(gl, 1.0);
        self.gfx.draw(gl, &self.solid, &id, [1.0, 1.0, 1.0, 1.0], 0.0);
        self.gfx.draw(gl, &self.glow, &id, [1.0, 1.0, 1.0, 1.0], 1.0);
        // Lake: rises a little each night. The big quarry water sits far below the rim at first.
        let y = -21.0 + m.water * 21.0;
        self.gfx.draw(gl, &self.water, &Mat4::from_translation(Vec3::new(30.0, y, 0.0)), [1.0, 1.0, 1.0, 1.0], 0.0);
        if let Some(sim) = sim {
            self.dynamic.draw(gl, &self.gfx, sim, m.time);
        }
        // Glass last, see-through.
        self.gfx.set_blend(gl, true);
        if let Some(sim) = sim {
            self.dynamic.draw_ghosts(gl, &self.gfx, sim, m.time);
        }
        self.gfx.draw(gl, &self.glass, &id, [1.0, 1.0, 1.0, 0.22], 0.0);
        self.gfx.set_blend(gl, false);
        if let Some(sim) = sim {
            if !sim.hands.is_empty() && sim.dialogue.is_none() {
                use dust_engine::glow::HasContext;
                unsafe { gl.clear(glow::DEPTH_BUFFER_BIT) };
                self.dynamic.draw_held(gl, &self.gfx, sim, cam.eye, (cam.target - cam.eye).normalize_or_zero());
            }
        }
    }
}
