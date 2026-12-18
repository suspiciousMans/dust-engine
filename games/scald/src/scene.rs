//! Drawing the level, Harrow, the guest, the friends, the peeling hands.
//! Characters and props are Blender models (tools/make_models.py).

use dust_engine::glam::{EulerRot, Mat4, Quat, Vec2, Vec3};
use dust_engine::glow::{self, HasContext};
use dust_engine::mesh::{primitives, GpuMesh, MeshData, Vertex};
use dust_engine::shader::link_program;

use crate::sim::*;

const MESH_VERT: &str = include_str!("../assets/shaders/mesh.vert");
const MESH_FRAG: &str = include_str!("../assets/shaders/mesh.frag");

const TILE: [f32; 3] = [0.62, 0.62, 0.6];
const IRON: [f32; 3] = [0.2, 0.2, 0.21];
const FLESH: [f32; 3] = [0.74, 0.64, 0.6];
const RAW: [f32; 3] = [0.55, 0.04, 0.06];
const PALE: [f32; 3] = [0.86, 0.78, 0.74];
const WHITE: [f32; 3] = [1.0, 1.0, 1.0];

macro_rules! bins {
    ($($name:ident),* $(,)?) => {
        pub struct Models { $(pub $name: GpuMesh,)* }
        impl Models {
            fn load(gl: &glow::Context) -> anyhow::Result<Self> {
                Ok(Self { $($name: GpuMesh::upload(gl, &parse(include_bytes!(concat!("../models/", stringify!($name), ".bin"))))?,)* })
            }
        }
    };
}

bins!(
    harrow_body, harrow_arm_r, harrow_arm_l, harrow_leg_r, harrow_leg_l, harrow_ladle, scullion_body, scullion_arm_r, scullion_arm_l, scullion_leg_r, scullion_leg_l, hat_cone, hat_pot, hat_tall, hat_duck, duck, guest, guest_raw, cauldron, locker, carcass,
    boiler_tank, soap, desk, toilet
);

/// Reads a models/*.bin: u32 verts, u32 indices, 11 f32 per vertex, u32 indices.
pub fn parse(b: &[u8]) -> MeshData {
    let nv = u32::from_le_bytes(b[0..4].try_into().unwrap()) as usize;
    let ni = u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize;
    let f = |o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let mut vertices = Vec::with_capacity(nv);
    for i in 0..nv {
        let o = 8 + i * 44;
        vertices.push(Vertex { position: [f(o), f(o + 4), f(o + 8)], normal: [f(o + 12), f(o + 16), f(o + 20)], uv: [f(o + 24), f(o + 28)], color: [f(o + 32), f(o + 36), f(o + 40)] });
    }
    let base = 8 + nv * 44;
    let indices = (0..ni).map(|i| u32::from_le_bytes(b[base + i * 4..base + i * 4 + 4].try_into().unwrap())).collect();
    MeshData { vertices, indices }
}

struct Locs {
    model: Option<glow::UniformLocation>,
    color: Option<glow::UniformLocation>,
    emissive: Option<glow::UniformLocation>,
    surface: Option<glow::UniformLocation>,
    vc: Option<glow::UniformLocation>,
}

pub struct Gfx {
    prog: glow::Program,
    l: Locs,
    cube: GpuMesh,
    sphere: GpuMesh,
    cyl: GpuMesh,
    pub m: Models,
}

impl Gfx {
    pub fn new(gl: &glow::Context) -> anyhow::Result<Self> {
        let prog = link_program(gl, MESH_VERT, MESH_FRAG)?;
        let u = |n: &str| unsafe { gl.get_uniform_location(prog, n) };
        let l = Locs { model: u("uModel"), color: u("uColor"), emissive: u("uEmissive"), surface: u("uSurface"), vc: u("uVc") };
        Ok(Self {
            prog,
            l,
            cube: GpuMesh::upload(gl, &primitives::cube())?,
            sphere: GpuMesh::upload(gl, &primitives::uv_sphere(9, 6))?,
            cyl: GpuMesh::upload(gl, &primitives::cylinder(14))?,
            m: Models::load(gl)?,
        })
    }
}

#[derive(Clone, Copy)]
enum Shape {
    Cube,
    Sphere,
    Cyl,
}

struct Draw<'a> {
    gl: &'a glow::Context,
    g: &'a Gfx,
}

impl Draw<'_> {
    fn raw(&self, mesh: &GpuMesh, m: Mat4, color: [f32; 3], a: f32, emissive: f32, surface: f32, vc: f32) {
        let l = &self.g.l;
        unsafe {
            self.gl.uniform_matrix_4_f32_slice(l.model.as_ref(), false, &m.to_cols_array());
            self.gl.uniform_4_f32(l.color.as_ref(), color[0], color[1], color[2], a);
            self.gl.uniform_1_f32(l.emissive.as_ref(), emissive);
            self.gl.uniform_1_f32(l.surface.as_ref(), surface);
            self.gl.uniform_1_f32(l.vc.as_ref(), vc);
        }
        mesh.draw(self.gl);
    }
    fn m(&self, s: Shape, m: Mat4, color: [f32; 3], a: f32, emissive: f32, surface: f32) {
        let mesh = match s {
            Shape::Cube => &self.g.cube,
            Shape::Sphere => &self.g.sphere,
            Shape::Cyl => &self.g.cyl,
        };
        self.raw(mesh, m, color, a, emissive, surface, 0.0);
    }
    /// A Blender model, tinted, lit by vertex colour.
    fn model(&self, mesh: &GpuMesh, m: Mat4, tint: [f32; 3], a: f32, emissive: f32) {
        self.raw(mesh, m, tint, a, emissive, 0.0, 1.0);
    }
    fn put(&self, s: Shape, pos: Vec3, size: Vec3, rot: Quat, color: [f32; 3], a: f32, emissive: f32, surface: f32) {
        self.m(s, Mat4::from_scale_rotation_translation(size, rot, pos), color, a, emissive, surface);
    }
    fn cube(&self, pos: Vec3, size: Vec3, color: [f32; 3], emissive: f32, surface: f32) {
        self.put(Shape::Cube, pos, size, Quat::IDENTITY, color, 1.0, emissive, surface);
    }
}

fn v3(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}

/// World matrix of viewer `v`'s eye (the inverse of the view).
pub fn cam_world(s: &Sim, v: usize) -> Mat4 {
    let p = &s.players[v];
    let roll = (s.time * 0.31).sin() * 0.012 * (0.5 + p.dread);
    let rot = Quat::from_rotation_y(p.yaw) * Quat::from_rotation_x(p.pitch) * Quat::from_rotation_z(roll);
    Mat4::from_rotation_translation(rot, p.eye_pos())
}

pub fn fov(s: &Sim, v: usize) -> f32 {
    (66.0 + (s.time * 0.9).sin() * 1.2 + s.players[v].dread * 4.0).to_radians()
}

pub fn proj(s: &Sim, v: usize, aspect: f32) -> Mat4 {
    Mat4::perspective_rh_gl(fov(s, v), aspect, 0.08, 60.0)
}

fn lights(s: &Sim) -> Vec<(Vec3, f32, [f32; 3], f32)> {
    let t = s.time;
    let flick = 0.8 + 0.2 * (t * 13.0).sin() * (t * 7.3).cos() + 0.1 * (t * 31.0).sin();
    let bulb = if (t * 0.4).fract() > 0.93 { 0.15 } else { 1.0 };
    let boil = 1.0 + s.lowered * 0.8;
    let mut v = vec![
        (Vec3::new(0.0, 0.6, -1.0), 10.0, [2.0 * flick * boil, 0.8 * flick, 0.5 * flick], 0.0),
        (Vec3::new((t * 0.8).sin() * 0.4, 3.4, 0.5), 11.0, [1.0 * bulb, 1.0 * bulb, 0.95 * bulb], 0.0),
        (Vec3::new(-5.4, 2.6, -2.0), 7.5, [1.2, 0.05, 0.75], 0.0),
        (Vec3::new(0.0, 2.6, 5.5), 5.0, [0.1, 1.0, 0.2], 0.0),
        (Vec3::new(-9.5, 3.3, 0.0), 9.0, [0.15, 0.95, 1.0], 1.0),
        (Vec3::new(9.5, 3.4, 0.0), 10.0, [1.6 * flick, 0.25, 0.2], 2.0),
        (Vec3::new(12.2, 1.2, 0.0), 5.0, [1.0, 0.05, 0.7], 2.0),
        (Vec3::new(0.0, 1.6, -10.0), 8.0, [0.25, 1.0, 0.3], 3.0),
        (Vec3::new(0.0, 3.4, -9.0), 8.0, [0.6, 0.6, 0.58], 3.0),
    ];
    v.push((v3(s.cook.pos, 2.0), 5.0, [0.1, 0.8, 0.2], -1.0));
    // Everyone carries a little neon of their own so friends are easy to spot.
    v
}

pub fn render(gl: &glow::Context, g: &Gfx, s: &Sim, viewer: usize, internal: (f32, f32), aspect: f32, hands: bool) {
    let proj = proj(s, viewer, aspect);
    let view = cam_world(s, viewer).inverse();
    let me = &s.players[viewer];
    unsafe {
        gl.clear_color(0.03, 0.0, 0.01, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        gl.enable(glow::DEPTH_TEST);
        gl.enable(glow::CULL_FACE);
        gl.cull_face(glow::BACK);
        gl.use_program(Some(g.prog));
        let u = |n: &str| gl.get_uniform_location(g.prog, n);
        gl.uniform_matrix_4_f32_slice(u("uView").as_ref(), false, &view.to_cols_array());
        gl.uniform_matrix_4_f32_slice(u("uProj").as_ref(), false, &proj.to_cols_array());
        gl.uniform_2_f32(u("uSnap").as_ref(), internal.0, internal.1);
        gl.uniform_1_f32(u("uTime").as_ref(), s.time);
        gl.uniform_1_f32(u("uBreath").as_ref(), 0.3 + me.dread);
        gl.uniform_3_f32(u("uAmbient").as_ref(), 0.17, 0.14, 0.14);
        gl.uniform_3_f32(u("uFogColor").as_ref(), 0.1, 0.01, 0.015);
        gl.uniform_1_f32(u("uFogStart").as_ref(), 4.0);
        gl.uniform_1_f32(u("uFogEnd").as_ref(), 30.0);
        gl.uniform_1_f32(u("uGore").as_ref(), 0.25 + 0.6 * s.lowered + 0.1 * s.night as f32);
        let mut ls = lights(s);
        let p = me.eye_pos();
        ls.sort_by(|a, b| a.0.distance(p).total_cmp(&b.0.distance(p)));
        let mut pos = [0.0f32; 48];
        let mut col = [0.0f32; 36];
        let mut room = [0.0f32; 12];
        for (i, (lp, r, c, rm)) in ls.iter().enumerate().take(12) {
            pos[i * 4..i * 4 + 4].copy_from_slice(&[lp.x, lp.y, lp.z, *r]);
            col[i * 3..i * 3 + 3].copy_from_slice(c);
            room[i] = *rm;
        }
        gl.uniform_4_f32_slice(u("uLightPos[0]").as_ref(), &pos);
        gl.uniform_3_f32_slice(u("uLightCol[0]").as_ref(), &col);
        gl.uniform_1_f32_slice(u("uLightRoom[0]").as_ref(), &room);
        gl.uniform_1_i32(u("uLightCount").as_ref(), ls.len().min(12) as i32);
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
    }
    let d = Draw { gl, g };
    draw_level(&d, s);
    draw_guest(&d, s);
    draw_cook(&d, s);
    draw_players(&d, s, viewer);
    draw_liquid(&d, s);
    draw_steam(&d, s);
    unsafe { gl.clear(glow::DEPTH_BUFFER_BIT) };
    if hands && me.alive && me.hidden.is_none() {
        draw_hands(&d, s, viewer);
    }
    unsafe { gl.disable(glow::BLEND) };
}

fn draw_level(d: &Draw, s: &Sim) {
    let t = s.time;
    let m = &d.g.m;
    d.cube(Vec3::new(0.0, -0.25, -3.0), Vec3::new(30.0, 0.5, 20.0), TILE, 0.0, 1.0);
    d.cube(Vec3::new(0.0, 4.25, -3.0), Vec3::new(30.0, 0.5, 20.0), [0.42, 0.42, 0.4], 0.0, 1.0);
    for w in walls() {
        let c = w.centre();
        let sz = w.size();
        d.cube(Vec3::new(c.x, 2.0, c.y), Vec3::new(sz.x, 4.0, sz.y), TILE, 0.0, 1.0);
    }
    d.cube(Vec3::new(0.0, 1.5, 5.95), Vec3::new(2.0, 3.0, 0.15), [0.1, 0.1, 0.1], 0.0, 3.0);
    d.cube(Vec3::new(0.0, 3.2, 5.8), Vec3::new(2.2, 0.12, 0.08), [0.1, 1.0, 0.25], 2.0, 0.0);
    d.cube(Vec3::new(-1.05, 1.6, 5.8), Vec3::new(0.08, 3.1, 0.08), [0.1, 1.0, 0.25], 2.0, 0.0);
    d.cube(Vec3::new(1.05, 1.6, 5.8), Vec3::new(0.08, 3.1, 0.08), [0.1, 1.0, 0.25], 2.0, 0.0);
    d.put(Shape::Cyl, Vec3::new(2.4, 0.01, 1.6), Vec3::new(0.7, 0.02, 0.7), Quat::IDENTITY, [0.05, 0.05, 0.05], 1.0, 0.0, 3.0);

    // Cauldron: a Blender model, with a firebox glowing beneath.
    let cv = v3(CAULDRON, 0.0);
    d.model(&m.cauldron, Mat4::from_translation(cv), WHITE, 1.0, 0.0);
    for i in 0..5 {
        let a = i as f32 * 1.26;
        d.put(Shape::Cyl, cv + Vec3::new(a.cos() * 0.5, 0.12, a.sin() * 0.5), Vec3::new(0.18, 1.2, 0.18), Quat::from_rotation_z(1.5707) * Quat::from_rotation_y(a), [1.0, 0.35, 0.1], 1.0, 0.9, 0.0);
    }
    let bub = 9 + (s.lowered * 12.0) as usize;
    for i in 0..bub {
        let ph = i as f32 * 1.7;
        let life = (t * 0.5 + ph).fract();
        let a = ph * 2.4;
        let rad = 0.2 + (i % 4) as f32 * 0.32;
        let sz = 0.1 + 0.16 * (life * 3.14).sin();
        d.put(Shape::Sphere, cv + Vec3::new(a.cos() * rad, 1.2 + sz * 0.3, a.sin() * rad), Vec3::splat(sz), Quat::IDENTITY, [0.9, 0.12, 0.14], 1.0, 0.5, 0.0);
    }
    // A giant rubber duck bobs in the soup. Nobody asked about it.
    d.model(&m.duck, Mat4::from_translation(cv + Vec3::new(0.9, 1.22 + (t * 1.7).sin() * 0.03, 0.5)) * Mat4::from_rotation_y(t * 0.4) * Mat4::from_rotation_z((t * 1.3).sin() * 0.08) * Mat4::from_scale(Vec3::splat(0.55)), WHITE, 1.0, 0.1);
    // Winch beam and crank.
    d.cube(Vec3::new(0.0, 3.8, -1.0), Vec3::new(0.35, 0.3, 7.5), IRON, 0.0, 3.0);
    d.put(Shape::Cyl, Vec3::new(2.6, 1.0, -0.2), Vec3::new(0.12, 1.0, 0.12), Quat::IDENTITY, IRON, 1.0, 0.0, 3.0);
    d.cube(Vec3::new(2.6, 1.5, -0.2), Vec3::new(0.7, 0.07, 0.07), IRON, 0.0, 3.0);

    // Lockers: the model faces +Y (-Z in game); turn to face the room.
    for (i, l) in lockers().iter().enumerate() {
        let face = if l.x < -12.0 { std::f32::consts::FRAC_PI_2 * -1.0 } else if l.y > 0.0 { 0.0 } else { std::f32::consts::PI };
        // Kitchen lockers on the south wall face north (-Z); cold room ones face east (+X); the rest face south.
        let yaw = if l.x < -12.0 { -std::f32::consts::FRAC_PI_2 } else if l.y > 0.0 { 0.0 } else { std::f32::consts::PI };
        let _ = face;
        let open = s.players.iter().any(|p| p.hidden == Some(i));
        d.model(&m.locker, Mat4::from_translation(v3(*l, 0.0)) * Mat4::from_rotation_y(yaw), if open { [0.5, 0.5, 0.5] } else { WHITE }, 1.0, 0.0);
    }
    let pulse = 0.85 + 0.15 * (t * 40.0).sin() * (if (t * 0.7).fract() > 0.9 { 1.0 } else { 0.2 });
    d.cube(Vec3::new(-5.75, 2.6, -2.5), Vec3::new(0.06, 0.12, 2.6), [1.0, 0.05, 0.7], 2.0 * pulse, 0.0);
    d.cube(Vec3::new(-5.75, 2.9, -2.5), Vec3::new(0.06, 0.5, 0.12), [1.0, 0.05, 0.7], 2.0 * pulse, 0.0);

    // Cold room: cyan tube, carcasses on hooks, a frosted slab, and a toilet for reasons.
    d.cube(Vec3::new(-9.5, 3.7, 0.0), Vec3::new(0.12, 0.08, 4.0), [0.0, 0.9, 1.0], 2.0, 0.0);
    for i in 0..4 {
        let z = -3.0 + i as f32 * 2.0;
        d.cube(Vec3::new(-8.0, 3.1, z), Vec3::new(0.04, 1.2, 0.04), IRON, 0.0, 3.0);
        let sway = (t * 0.5 + z).sin() * 0.06;
        d.model(&m.carcass, Mat4::from_translation(Vec3::new(-8.0, 2.55, z)) * Mat4::from_rotation_z(sway) * Mat4::from_scale(Vec3::splat(1.2)), WHITE, 1.0, 0.0);
    }
    d.cube(Vec3::new(-9.0, 0.5, 4.2), Vec3::new(1.4, 1.0, 1.0), [0.55, 0.6, 0.62], 0.0, 3.0);
    d.model(&m.toilet, Mat4::from_translation(Vec3::new(-6.7, 0.0, -4.2)) * Mat4::from_rotation_y(0.3), WHITE, 1.0, 0.2);

    // Boiler hall.
    for z in [-3.2f32, 0.0, 3.2] {
        d.model(&m.boiler_tank, Mat4::from_translation(Vec3::new(12.0, 0.0, z)) * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2), WHITE, 1.0, 0.0);
    }
    d.put(Shape::Cyl, Vec3::new(9.5, 3.7, 0.0), Vec3::new(0.25, 6.0, 0.25), Quat::from_rotation_x(1.5707), [0.4, 0.2, 0.18], 1.0, 0.0, 3.0);
    d.cube(Vec3::new(9.5, 3.9, 0.0), Vec3::new(0.3, 0.3, 0.3), [1.0, 0.1, 0.1], 1.5, 0.0);
    for j in jets() {
        d.put(Shape::Cyl, v3(j, 0.15), Vec3::new(0.25, 0.3, 0.25), Quat::IDENTITY, IRON, 1.0, 0.0, 3.0);
    }
    d.put(Shape::Cyl, v3(VENT, 1.3), Vec3::new(0.9, 0.06, 0.9), Quat::from_rotation_z(1.5707), [0.5, 0.1, 0.1], 1.0, 0.2, 3.0);
    d.put(Shape::Cyl, v3(VENT, 1.3), Vec3::new(0.12, 0.1, 0.12), Quat::from_rotation_z(1.5707), [1.0, 0.05, 0.7], 1.0, 1.2, 0.0);

    // Office.
    d.model(&m.desk, Mat4::from_translation(Vec3::new(0.0, 0.0, -10.8)), WHITE, 1.0, 0.0);
    d.cube(Vec3::new(0.0, 1.8, -11.7), Vec3::new(0.9, 1.5, 0.06), [0.78, 0.74, 0.7], 0.0, 2.0);
    d.cube(Vec3::new(0.0, 2.3, -11.67), Vec3::new(0.6, 0.4, 0.04), [0.5, 0.02, 0.04], 0.0, 0.0);
    d.cube(Vec3::new(3.8, 0.4, -8.0), Vec3::new(1.0, 0.8, 1.6), [0.3, 0.26, 0.24], 0.0, 3.0);
    for (i, p) in note_spots().iter().enumerate() {
        if !s.note_here[i] {
            let y = if i == 3 { 1.1 } else if i == 2 { 1.05 } else if i == 5 { 0.85 } else if i == 4 { 0.9 } else { 0.85 };
            d.put(Shape::Cube, v3(*p, y), Vec3::new(0.3, 0.02, 0.22), Quat::from_rotation_y(i as f32), [0.9, 0.88, 0.8], 1.0, 0.9 + 0.3 * (t * 3.0 + i as f32).sin(), 0.0);
        }
    }
    // Soap on the floor: pink, slightly sinister, perfectly placed.
    for (p, on) in &s.soap {
        if *on {
            d.model(&m.soap, Mat4::from_translation(v3(*p, 0.0)) * Mat4::from_rotation_y(p.x), WHITE, 1.0, 0.5 + 0.3 * (t * 3.0 + p.x).sin());
        } else if p.x < 50.0 {
            d.model(&m.soap, Mat4::from_translation(v3(*p, 0.0)) * Mat4::from_rotation_y(p.x), [0.9, 1.0, 0.9], 1.0, 0.2);
        }
    }
}

fn draw_guest(d: &Draw, s: &Sim) {
    if s.night >= 4 || s.victim == Victim::Freed {
        return;
    }
    let t = s.time;
    let m = &d.g.m;
    let peel = ((s.lowered - 0.15) / 0.6).clamp(0.0, 1.0);
    let y = 3.4 - s.lowered * 2.15;
    let writhe = if s.victim == Victim::Lowering { (t * 18.0).sin() * 0.3 * (1.0 - s.lowered * 0.8) } else { 0.0 };
    let sw = (t * 0.9).sin() * 0.06 * (1.0 - s.lowered) + writhe * 0.2;
    let base = Mat4::from_translation(Vec3::new(sw, y, -1.0)) * Mat4::from_rotation_z(writhe * 0.4) * Mat4::from_rotation_y((t * 0.3).sin() * 0.5);
    d.cube(Vec3::new(0.0, (3.8 + y + 0.15) * 0.5, -1.0), Vec3::new(0.07, 3.8 - y - 0.15, 0.07), [0.25, 0.25, 0.26], 0.0, 3.0);
    // Skin or raw meat: swap models as the peel finishes.
    if peel < 0.85 {
        d.model(&m.guest, base, [1.0, 1.0 - peel * 0.35, 1.0 - peel * 0.4], 1.0, 0.0);
    } else {
        d.model(&m.guest_raw, base, WHITE, 1.0, 0.15);
    }
    if peel > 0.0 {
        for i in 0..8 {
            let ph = i as f32 / 8.0;
            let f = (t * 0.25 + ph).fract();
            let a = i as f32 * 0.9 + t * 0.4;
            let p = Vec3::new(a.cos() * (0.25 + f * 0.35), -0.4 - f * 0.9, a.sin() * (0.2 + f * 0.3));
            d.m(Shape::Cube, base * Mat4::from_scale_rotation_translation(Vec3::new(0.2, 0.01, 0.28) * (0.6 + peel * 0.6), Quat::from_euler(EulerRot::XYZ, a, a * 0.7, f * 3.0), p), PALE, 0.9 * peel, 0.0, 2.0);
        }
    }
}

fn draw_cook(d: &Draw, s: &Sim) {
    let c = &s.cook;
    let m = &d.g.m;
    let lean = if c.mode == CookMode::Chase { 0.25 } else { 0.05 };
    let base = Mat4::from_translation(Vec3::new(c.pos.x, 0.0, c.pos.y)) * Mat4::from_rotation_y(c.yaw) * Mat4::from_rotation_x(c.tilt * 1.0) * Mat4::from_rotation_x(-lean * (1.0 - c.tilt / 1.57)) * Mat4::from_scale(Vec3::splat(0.86));
    let still = c.mode == CookMode::Watch || c.mode == CookMode::Search || c.mode == CookMode::Slipped;
    let sw = (c.stride * 3.0).sin() * 0.45 * if still { 0.1 } else { 1.0 };
    d.model(&m.harrow_body, base, WHITE, 1.0, 0.0);
    d.model(&m.harrow_leg_r, base * Mat4::from_translation(Vec3::new(0.2, 0.0, 1.1)) * Mat4::from_rotation_x(sw), WHITE, 1.0, 0.0);
    d.model(&m.harrow_leg_l, base * Mat4::from_translation(Vec3::new(-0.2, 0.0, 1.1)) * Mat4::from_rotation_x(-sw), WHITE, 1.0, 0.0);
    // Models are Z-up in Blender and Y-up here, so the pivots below are in game axes.
    d.model(&m.harrow_arm_r, base * Mat4::from_translation(Vec3::new(0.44, 1.95, 0.0)) * Mat4::from_rotation_x(-sw * 0.8), WHITE, 1.0, 0.0);
    d.model(&m.harrow_arm_l, base * Mat4::from_translation(Vec3::new(-0.44, 1.95, 0.0)) * Mat4::from_rotation_x(sw * 0.8), WHITE, 1.0, 0.0);
    d.model(&m.harrow_ladle, base * Mat4::from_translation(Vec3::new(0.46, 0.35, -0.1)) * Mat4::from_rotation_x(-sw * 0.8 - 0.2), WHITE, 1.0, 0.0);
    for sx in [-1.0f32, 1.0] {
        d.m(Shape::Sphere, base * Mat4::from_scale_rotation_translation(Vec3::splat(0.07), Quat::IDENTITY, Vec3::new(sx * 0.12, 2.5, -0.27)), [0.1, 1.0, 0.25], 1.0, 2.5, 0.0);
    }
    // Stars circle his head when he is flat on his back.
    if c.mode == CookMode::Slipped {
        for i in 0..4 {
            let a = s.time * 4.0 + i as f32 * 1.57;
            d.m(Shape::Sphere, Mat4::from_translation(Vec3::new(c.pos.x + a.cos() * 0.5, 0.4 + (a * 2.0).sin() * 0.05, c.pos.y + a.sin() * 0.5 - 0.7)) * Mat4::from_scale(Vec3::splat(0.08)), [1.0, 1.0, 0.2], 1.0, 2.5, 0.0);
        }
    }
}

/// Friends: neon-tinted scullions in silly hats, or floating rubber ducks once they die.
fn draw_players(d: &Draw, s: &Sim, viewer: usize) {
    let m = &d.g.m;
    for (i, p) in s.players.iter().enumerate() {
        if !p.connected || (i == viewer && p.alive) {
            continue;
        }
        let c = COLORS[p.color as usize % 4];
        if !p.alive {
            if i == viewer {
                continue;
            }
            let y = 1.5 + (p.bob * 0.5).sin() * 0.1;
            d.model(&m.duck, Mat4::from_translation(Vec3::new(p.pos.x, y, p.pos.y)) * Mat4::from_rotation_y(p.yaw) * Mat4::from_rotation_z((p.bob).sin() * 0.1) * Mat4::from_scale(Vec3::splat(0.7)), [0.75 + c[0] * 0.25, 0.75 + c[1] * 0.25, 0.7 + c[2] * 0.2], 0.85, 0.15);
            continue;
        }
        let sk = p.skin;
        let mixc = |x: f32| 0.72 + (x - 0.5) * 0.35;
        let tint = [mixc(c[0]), mixc(c[1]) * (1.0 - sk * 0.5), mixc(c[2]) * (1.0 - sk * 0.5)];
        let (hidden, chained) = (p.hidden.is_some(), p.chained);
        if hidden {
            continue;
        }
        let sw = (p.stride * 2.5).sin() * 0.5;
        let stun = if p.stun > 0.0 { 1.4 } else { 0.0 };
        let base = if chained {
            Mat4::from_translation(Vec3::new(CAULDRON.x + 0.8 * (i as f32 - 1.0), 3.4 - p.self_lower * 1.7, CAULDRON.y))
        } else {
            Mat4::from_translation(Vec3::new(p.pos.x, 0.0, p.pos.y)) * Mat4::from_rotation_y(p.yaw) * Mat4::from_rotation_x(stun)
        };
        let base = base * Mat4::from_scale(Vec3::splat(1.0));
        d.model(&m.scullion_body, base, tint, 1.0, 0.04);
        d.model(&m.scullion_leg_r, base * Mat4::from_translation(Vec3::new(0.12, 0.8, 0.0)) * Mat4::from_rotation_x(sw), tint, 1.0, 0.04);
        d.model(&m.scullion_leg_l, base * Mat4::from_translation(Vec3::new(-0.12, 0.8, 0.0)) * Mat4::from_rotation_x(-sw), tint, 1.0, 0.04);
        let arm_up = if chained { 3.0 } else { 0.0 };
        d.model(&m.scullion_arm_r, base * Mat4::from_translation(Vec3::new(0.3, 1.4, 0.0)) * Mat4::from_rotation_x(-sw * 0.8 + arm_up), tint, 1.0, 0.04);
        d.model(&m.scullion_arm_l, base * Mat4::from_translation(Vec3::new(-0.3, 1.4, 0.0)) * Mat4::from_rotation_x(sw * 0.8 + arm_up), tint, 1.0, 0.04);
        let hat = match p.hat {
            0 => Some(&m.hat_cone),
            1 => Some(&m.hat_pot),
            2 => Some(&m.hat_tall),
            3 => Some(&m.hat_duck),
            _ => None,
        };
        if let Some(h) = hat {
            d.model(h, base * Mat4::from_translation(Vec3::new(0.0, 1.88, 0.0)), WHITE, 1.0, 0.04);
        }
    }
}

fn draw_liquid(d: &Draw, s: &Sim) {
    let t = s.time;
    let swell = 1.0 + 0.01 * (t * 3.0).sin();
    let cv = v3(CAULDRON, 0.0);
    d.put(Shape::Cyl, cv + Vec3::new(0.0, 1.16, 0.0), Vec3::new(CAULDRON_R * 1.85 * swell, 0.04, CAULDRON_R * 1.85 * swell), Quat::IDENTITY, [0.85, 0.05, 0.07], 0.82, 0.7 + 0.2 * (t * 5.0).sin() + s.lowered * 0.6, 0.0);
}

fn draw_steam(d: &Draw, s: &Sim) {
    let t = s.time;
    let cv = v3(CAULDRON, 0.0);
    let amt = 10 + (s.lowered * 8.0) as usize;
    for i in 0..amt {
        let ph = i as f32 * 0.37;
        let life = (t * 0.22 + ph).fract();
        let a = ph * 9.0;
        d.put(Shape::Sphere, cv + Vec3::new(a.cos() * 0.8 * life + (t + ph).sin() * 0.2, 1.3 + life * 2.2, a.sin() * 0.8 * life), Vec3::splat(0.5 + life * 1.1), Quat::IDENTITY, [0.7, 0.7, 0.7], 0.12 * (1.0 - life), 0.1, 0.0);
    }
    for (k, j) in jets().iter().enumerate() {
        if jet_on(k, t) {
            for i in 0..6 {
                let f = ((t * 1.4 + i as f32 / 6.0).fract()).min(1.0);
                d.put(Shape::Sphere, v3(*j, 0.4 + f * 2.2), Vec3::splat(0.3 + f * 0.9), Quat::IDENTITY, [0.9, 0.9, 0.9], 0.25 * (1.0 - f), 0.4, 0.0);
            }
        }
    }
}

/// First-person arms (the Blender scullion arms). The skin goes pale, lifts in flaps, then shows red.
fn draw_hands(d: &Draw, s: &Sim, viewer: usize) {
    let me = &s.players[viewer];
    let cam = cam_world(s, viewer);
    let sk = me.skin;
    let walk = (me.bob).sin() * 0.012;
    let skin = [1.0, 1.0 - sk * 0.5, 1.0 - sk * 0.5];
    let c = COLORS[me.color as usize % 4];
    for (sx, mesh) in [(-1.0f32, &d.g.m.scullion_arm_l), (1.0, &d.g.m.scullion_arm_r)] {
        let hb = cam * Mat4::from_translation(Vec3::new(sx * 0.2, -0.17 + walk * sx, 0.32)) * Mat4::from_rotation_y(sx * 0.1) * Mat4::from_rotation_x(1.5);
        let tint = if sk > 0.5 { [skin[0] * 0.9 + 0.1, skin[1], skin[2]] } else { [0.7 + c[0] * 0.2, 0.7 + c[1] * 0.2, 0.7 + c[2] * 0.2] };
        d.model(mesh, hb, tint, 1.0, 0.1);
        // Exposed meat and peeling flaps along the forearm (arm points along -Y of hb).
        if sk > 0.2 {
            d.m(Shape::Cube, hb * Mat4::from_translation(Vec3::new(0.0, -0.45, 0.05)) * Mat4::from_scale(Vec3::new(0.06 * sk, 0.25 * sk, 0.01)), [0.7, 0.02, 0.05], 1.0, 0.35, 0.0);
        }
        let n = (sk * 9.0) as i32;
        for i in 0..n {
            let f = i as f32 / 9.0;
            let a = i as f32 * 2.3 + sx;
            let lift = 0.3 + sk * 1.0 + (s.time * 1.5 + a).sin() * 0.15;
            let pos = Vec3::new(a.sin() * 0.05, -0.15 - f * 0.4, 0.05 + a.cos().abs() * 0.03);
            d.m(Shape::Cube, hb * Mat4::from_translation(pos) * Mat4::from_rotation_x(lift) * Mat4::from_rotation_y(a) * Mat4::from_translation(Vec3::new(0.0, -0.05, 0.0)) * Mat4::from_scale(Vec3::new(0.05, 0.11, 0.004)), PALE, 1.0, 0.0, 2.0);
        }
    }
    let _ = (FLESH, RAW);
}
