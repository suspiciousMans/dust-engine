//! Drawing the level, Harrow, the guest, the player's peeling hands.

use dust_engine::glam::{Mat4, Quat, Vec2, Vec3};
use dust_engine::glow::{self, HasContext};
use dust_engine::mesh::{primitives, GpuMesh};
use dust_engine::shader::link_program;

use crate::sim::*;

const MESH_VERT: &str = include_str!("../assets/shaders/mesh.vert");
const MESH_FRAG: &str = include_str!("../assets/shaders/mesh.frag");

const TILE: [f32; 3] = [0.62, 0.62, 0.6];
const IRON: [f32; 3] = [0.2, 0.2, 0.21];
const FLESH: [f32; 3] = [0.74, 0.64, 0.6];
const RAW: [f32; 3] = [0.55, 0.04, 0.06];
const PALE: [f32; 3] = [0.86, 0.78, 0.74];

struct Locs {
    model: Option<glow::UniformLocation>,
    color: Option<glow::UniformLocation>,
    emissive: Option<glow::UniformLocation>,
    surface: Option<glow::UniformLocation>,
}

pub struct Gfx {
    prog: glow::Program,
    l: Locs,
    cube: GpuMesh,
    sphere: GpuMesh,
    cyl: GpuMesh,
}

impl Gfx {
    pub fn new(gl: &glow::Context) -> anyhow::Result<Self> {
        let prog = link_program(gl, MESH_VERT, MESH_FRAG)?;
        let u = |n: &str| unsafe { gl.get_uniform_location(prog, n) };
        let l = Locs { model: u("uModel"), color: u("uColor"), emissive: u("uEmissive"), surface: u("uSurface") };
        Ok(Self {
            prog,
            l,
            cube: GpuMesh::upload(gl, &primitives::cube())?,
            sphere: GpuMesh::upload(gl, &primitives::uv_sphere(9, 6))?,
            cyl: GpuMesh::upload(gl, &primitives::cylinder(14))?,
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
    fn m(&self, s: Shape, m: Mat4, color: [f32; 3], a: f32, emissive: f32, surface: f32) {
        let l = &self.g.l;
        unsafe {
            self.gl.uniform_matrix_4_f32_slice(l.model.as_ref(), false, &m.to_cols_array());
            self.gl.uniform_4_f32(l.color.as_ref(), color[0], color[1], color[2], a);
            self.gl.uniform_1_f32(l.emissive.as_ref(), emissive);
            self.gl.uniform_1_f32(l.surface.as_ref(), surface);
        }
        match s {
            Shape::Cube => &self.g.cube,
            Shape::Sphere => &self.g.sphere,
            Shape::Cyl => &self.g.cyl,
        }
        .draw(self.gl);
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

/// World matrix of the eye (the inverse of the view).
pub fn cam_world(s: &Sim) -> Mat4 {
    let roll = (s.time * 0.31).sin() * 0.012 * (0.5 + s.dread);
    let rot = Quat::from_rotation_y(s.yaw) * Quat::from_rotation_x(s.pitch) * Quat::from_rotation_z(roll);
    Mat4::from_rotation_translation(rot, s.eye_pos())
}

pub fn fov(s: &Sim) -> f32 {
    (66.0 + (s.time * 0.9).sin() * 1.2 + s.dread * 4.0).to_radians()
}

fn room_of(p: Vec3) -> f32 {
    room_at(Vec2::new(p.x, p.z)) as f32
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
        // Cold room: cyan buzz tube.
        (Vec3::new(-9.5, 3.3, 0.0), 9.0, [0.15, 0.95, 1.0], 1.0),
        // Boiler hall: red lamp and a hot pipe glow.
        (Vec3::new(9.5, 3.4, 0.0), 10.0, [1.6 * flick, 0.25, 0.2], 2.0),
        (Vec3::new(12.2, 1.2, 0.0), 5.0, [1.0, 0.05, 0.7], 2.0),
        // Office: acid desk lamp, dim.
        (Vec3::new(0.0, 1.6, -10.0), 8.0, [0.25, 1.0, 0.3], 3.0),
        (Vec3::new(0.0, 3.4, -9.0), 8.0, [0.6, 0.6, 0.58], 3.0),
    ];
    // The cook carries a sick green glow.
    v.push((v3(s.cook.pos, 2.0), 5.0, [0.1, 0.8, 0.2], -1.0));
    let _ = room_of;
    v
}

pub fn render(gl: &glow::Context, g: &Gfx, s: &Sim, internal: (f32, f32), aspect: f32, hands: bool) {
    let proj = Mat4::perspective_rh_gl(fov(s), aspect, 0.08, 60.0);
    let view = cam_world(s).inverse();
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
        gl.uniform_1_f32(u("uBreath").as_ref(), 0.3 + s.dread);
        gl.uniform_3_f32(u("uAmbient").as_ref(), 0.17, 0.14, 0.14);
        gl.uniform_3_f32(u("uFogColor").as_ref(), 0.1, 0.01, 0.015);
        gl.uniform_1_f32(u("uFogStart").as_ref(), 4.0);
        gl.uniform_1_f32(u("uFogEnd").as_ref(), 30.0);
        gl.uniform_1_f32(u("uGore").as_ref(), 0.25 + 0.6 * s.lowered + 0.1 * s.night as f32);
        let mut ls = lights(s);
        let p = s.eye_pos();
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
    draw_liquid(&d, s);
    draw_steam(&d, s);
    // Hands go on top, in camera space.
    unsafe { gl.clear(glow::DEPTH_BUFFER_BIT) };
    if hands && s.hidden.is_none() {
        draw_hands(&d, s);
    }
    unsafe { gl.disable(glow::BLEND) };
}

fn draw_level(d: &Draw, s: &Sim) {
    let t = s.time;
    d.cube(Vec3::new(0.0, -0.25, -3.0), Vec3::new(30.0, 0.5, 20.0), TILE, 0.0, 1.0);
    d.cube(Vec3::new(0.0, 4.25, -3.0), Vec3::new(30.0, 0.5, 20.0), [0.42, 0.42, 0.4], 0.0, 1.0);
    for w in walls() {
        let c = w.centre();
        let sz = w.size();
        d.cube(Vec3::new(c.x, 2.0, c.y), Vec3::new(sz.x, 4.0, sz.y), TILE, 0.0, 1.0);
    }
    // Exit door, behind green neon.
    d.cube(Vec3::new(0.0, 1.5, 5.95), Vec3::new(2.0, 3.0, 0.15), [0.1, 0.1, 0.1], 0.0, 3.0);
    d.cube(Vec3::new(0.0, 3.2, 5.8), Vec3::new(2.2, 0.12, 0.08), [0.1, 1.0, 0.25], 2.0, 0.0);
    d.cube(Vec3::new(-1.05, 1.6, 5.8), Vec3::new(0.08, 3.1, 0.08), [0.1, 1.0, 0.25], 2.0, 0.0);
    d.cube(Vec3::new(1.05, 1.6, 5.8), Vec3::new(0.08, 3.1, 0.08), [0.1, 1.0, 0.25], 2.0, 0.0);
    // Floor drain.
    d.put(Shape::Cyl, Vec3::new(2.4, 0.01, 1.6), Vec3::new(0.7, 0.02, 0.7), Quat::IDENTITY, [0.05, 0.05, 0.05], 1.0, 0.0, 3.0);

    // Cauldron.
    let c = CAULDRON;
    let cv = v3(c, 0.0);
    d.put(Shape::Cyl, cv + Vec3::new(0.0, 0.55, 0.0), Vec3::new(CAULDRON_R * 2.0, 1.1, CAULDRON_R * 2.0), Quat::IDENTITY, IRON, 1.0, 0.0, 3.0);
    for i in 0..16 {
        let a = i as f32 / 16.0 * std::f32::consts::TAU;
        d.put(Shape::Cube, cv + Vec3::new(a.cos() * (CAULDRON_R - 0.08), 1.28, a.sin() * (CAULDRON_R - 0.08)), Vec3::new(0.2, 0.4, 0.66), Quat::from_rotation_y(-a), [0.28, 0.28, 0.29], 1.0, 0.0, 3.0);
    }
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
        d.put(Shape::Sphere, cv + Vec3::new(a.cos() * rad, 1.4 + sz * 0.3, a.sin() * rad), Vec3::splat(sz), Quat::IDENTITY, [0.9, 0.12, 0.14], 1.0, 0.5, 0.0);
    }
    // Winch beam and the crank.
    d.cube(Vec3::new(0.0, 3.8, -1.0), Vec3::new(0.35, 0.3, 7.5), IRON, 0.0, 3.0);
    d.put(Shape::Cyl, Vec3::new(2.6, 1.0, -0.2), Vec3::new(0.12, 1.0, 0.12), Quat::IDENTITY, IRON, 1.0, 0.0, 3.0);
    d.cube(Vec3::new(2.6, 1.5, -0.2), Vec3::new(0.7, 0.07, 0.07), IRON, 0.0, 3.0);

    // Lockers.
    for (i, l) in lockers().iter().enumerate() {
        let open = s.hidden == Some(i);
        d.cube(v3(*l, 1.0), Vec3::new(0.9, 2.0, 0.9), [0.28, 0.3, 0.3], 0.0, 3.0);
        let face = if l.x < -12.0 { Vec3::new(0.46, 0.0, 0.0) } else if l.y > 0.0 { Vec3::new(0.0, 0.0, -0.46) } else { Vec3::new(0.0, 0.0, 0.46) };
        let fs = if face.x != 0.0 { Vec3::new(0.03, 1.6, 0.6) } else { Vec3::new(0.6, 1.6, 0.03) };
        d.cube(v3(*l, 1.2) + face, fs, if open { [0.0, 0.0, 0.0] } else { [0.15, 0.16, 0.16] }, 0.0, 3.0);
        d.cube(v3(*l, 1.65) + face * 1.04, if face.x != 0.0 { Vec3::new(0.02, 0.05, 0.4) } else { Vec3::new(0.4, 0.05, 0.02) }, [0.05, 0.05, 0.05], 0.0, 0.0);
    }
    // Magenta kitchen sign.
    let pulse = 0.85 + 0.15 * (t * 40.0).sin() * (if (t * 0.7).fract() > 0.9 { 1.0 } else { 0.2 });
    d.cube(Vec3::new(-5.75, 2.6, -2.5), Vec3::new(0.06, 0.12, 2.6), [1.0, 0.05, 0.7], 2.0 * pulse, 0.0);
    d.cube(Vec3::new(-5.75, 2.9, -2.5), Vec3::new(0.06, 0.5, 0.12), [1.0, 0.05, 0.7], 2.0 * pulse, 0.0);

    // Cold room: cyan tube, hooked carcasses, frosted slab.
    d.cube(Vec3::new(-9.5, 3.7, 0.0), Vec3::new(0.12, 0.08, 4.0), [0.0, 0.9, 1.0], 2.0, 0.0);
    for i in 0..4 {
        let z = -3.0 + i as f32 * 2.0;
        d.cube(Vec3::new(-8.0, 3.1, z), Vec3::new(0.04, 1.2, 0.04), IRON, 0.0, 3.0);
        d.put(Shape::Sphere, Vec3::new(-8.0 + (t * 0.5 + z).sin() * 0.04, 2.0, z), Vec3::new(0.45, 1.1, 0.35), Quat::IDENTITY, [0.62, 0.16, 0.18], 1.0, 0.0, 2.0);
    }
    d.cube(Vec3::new(-9.0, 0.5, 4.2), Vec3::new(1.4, 1.0, 1.0), [0.55, 0.6, 0.62], 0.0, 3.0);

    // Boiler hall: tanks, pipes, red lamp, vent wheel, jets' nozzles.
    for z in [-3.2f32, 0.0, 3.2] {
        d.put(Shape::Cyl, Vec3::new(12.0, 2.0, z), Vec3::new(1.3, 4.0, 1.3), Quat::IDENTITY, [0.25, 0.22, 0.22], 1.0, 0.0, 3.0);
    }
    d.put(Shape::Cyl, Vec3::new(9.5, 3.7, 0.0), Vec3::new(0.25, 6.0, 0.25), Quat::from_rotation_x(1.5707), [0.4, 0.2, 0.18], 1.0, 0.0, 3.0);
    d.cube(Vec3::new(9.5, 3.9, 0.0), Vec3::new(0.3, 0.3, 0.3), [1.0, 0.1, 0.1], 1.5, 0.0);
    for j in jets() {
        d.put(Shape::Cyl, v3(j, 0.15), Vec3::new(0.25, 0.3, 0.25), Quat::IDENTITY, IRON, 1.0, 0.0, 3.0);
    }
    d.put(Shape::Cyl, v3(VENT, 1.3), Vec3::new(0.9, 0.06, 0.9), Quat::from_rotation_z(1.5707), [0.5, 0.1, 0.1], 1.0, 0.2, 3.0);
    d.put(Shape::Cyl, v3(VENT, 1.3), Vec3::new(0.12, 0.1, 0.12), Quat::from_rotation_z(1.5707), [1.0, 0.05, 0.7], 1.0, 1.2, 0.0);

    // Office: desk, lamp, the apron on its hook.
    d.cube(Vec3::new(0.0, 0.4, -10.8), Vec3::new(2.6, 0.8, 1.0), [0.3, 0.26, 0.24], 0.0, 3.0);
    d.cube(Vec3::new(0.6, 0.95, -10.7), Vec3::new(0.25, 0.25, 0.25), [0.2, 1.0, 0.3], 1.6, 0.0);
    d.cube(Vec3::new(0.0, 1.8, -11.7), Vec3::new(0.9, 1.5, 0.06), [0.78, 0.74, 0.7], 0.0, 2.0);
    d.cube(Vec3::new(0.0, 2.3, -11.67), Vec3::new(0.6, 0.4, 0.04), [0.5, 0.02, 0.04], 0.0, 0.0);
    d.cube(Vec3::new(3.8, 0.4, -8.0), Vec3::new(1.0, 0.8, 1.6), [0.3, 0.26, 0.24], 0.0, 3.0);
    // Unread notes glow faintly white on the furniture.
    for (i, p) in note_spots().iter().enumerate() {
        if !s.note_here[i] {
            let y = if i == 3 { 1.1 } else if i == 2 { 1.05 } else if i == 5 { 0.85 } else if i == 4 { 0.9 } else { 0.85 };
            d.put(Shape::Cube, v3(*p, y), Vec3::new(0.3, 0.02, 0.22), Quat::from_rotation_y(i as f32), [0.9, 0.88, 0.8], 1.0, 0.9 + 0.3 * (t * 3.0 + i as f32).sin(), 0.0);
        }
    }
}

fn limb(d: &Draw, base: Mat4, p: Vec3, size: Vec3, rot: Quat, col: [f32; 3], surf: f32) {
    d.m(Shape::Cube, base * Mat4::from_scale_rotation_translation(size, rot, p), col, 1.0, 0.0, surf);
}

fn draw_guest(d: &Draw, s: &Sim) {
    if s.night >= 4 || s.victim == Victim::Freed {
        return;
    }
    let t = s.time;
    let peel = ((s.lowered - 0.15) / 0.6).clamp(0.0, 1.0);
    let y = 3.4 - s.lowered * 2.15;
    let writhe = if s.victim == Victim::Lowering { (t * 18.0).sin() * 0.3 * (1.0 - s.lowered * 0.8) } else { 0.0 };
    let sw = (t * 0.9).sin() * 0.06 * (1.0 - s.lowered) + writhe * 0.2;
    let b = Vec3::new(sw, y, -1.0);
    let base = Mat4::from_translation(b);
    let skin = [FLESH[0] + (RAW[0] - FLESH[0]) * peel, FLESH[1] + (RAW[1] - FLESH[1]) * peel, FLESH[2] + (RAW[2] - FLESH[2]) * peel];
    // Chain.
    d.cube(Vec3::new(0.0, (3.8 + y + 0.55) * 0.5, -1.0), Vec3::new(0.07, 3.8 - y - 0.55, 0.07), [0.25, 0.25, 0.26], 0.0, 3.0);
    limb(d, base, Vec3::new(0.0, -0.45, 0.0), Vec3::new(0.46, 0.7, 0.24), Quat::from_rotation_z(writhe * 0.3), skin, 2.0);
    d.m(Shape::Sphere, base * Mat4::from_scale_rotation_translation(Vec3::new(0.26, 0.3, 0.27), Quat::from_rotation_z(writhe), Vec3::new(0.0, -0.02, 0.0)), [skin[0] * 1.05, skin[1] * 0.95, skin[2] * 0.95], 1.0, 0.0, 2.0);
    // Open mouth.
    d.m(Shape::Cube, base * Mat4::from_translation(Vec3::new(0.0, -0.1, 0.13)) * Mat4::from_scale(Vec3::new(0.1, 0.04 + 0.1 * (t * 9.0).sin().abs() * (s.lowered > 0.1) as i32 as f32, 0.03)), [0.02, 0.0, 0.0], 1.0, 0.0, 0.0);
    for sx in [-1.0f32, 1.0] {
        limb(d, base, Vec3::new(sx * 0.34, -0.3, 0.0), Vec3::new(0.12, 0.7, 0.12), Quat::from_rotation_z(sx * (0.2 + writhe)), skin, 2.0);
        limb(d, base, Vec3::new(sx * 0.13, -1.1, 0.0), Vec3::new(0.15, 0.9, 0.15), Quat::from_rotation_z(-sx * writhe * 0.5), skin, 2.0);
    }
    // Skin sheets peeling off and drifting down through the water.
    if peel > 0.0 {
        for i in 0..8 {
            let ph = i as f32 / 8.0;
            let f = (t * 0.25 + ph).fract();
            let a = i as f32 * 0.9 + t * 0.4;
            let p = Vec3::new(a.cos() * (0.25 + f * 0.35), -0.2 - f * 0.9, a.sin() * (0.2 + f * 0.3));
            d.m(Shape::Cube, base * Mat4::from_scale_rotation_translation(Vec3::new(0.2, 0.01, 0.28) * (0.6 + peel * 0.6), Quat::from_euler(dust_engine::glam::EulerRot::XYZ, a, a * 0.7, f * 3.0), p), PALE, 0.9 * peel, 0.0, 2.0);
        }
        // Exposed red patches on the torso.
        d.m(Shape::Cube, base * Mat4::from_translation(Vec3::new(0.0, -0.4, 0.125)) * Mat4::from_scale(Vec3::new(0.3 * peel, 0.35 * peel, 0.01)), [0.7, 0.02, 0.05], 1.0, 0.25, 0.0);
    }
}

fn draw_cook(d: &Draw, s: &Sim) {
    let c = &s.cook;
    let lean = if c.mode == CookMode::Chase { 0.25 } else { 0.05 };
    let base = Mat4::from_translation(Vec3::new(c.pos.x, 0.0, c.pos.y)) * Mat4::from_rotation_y(c.yaw) * Mat4::from_rotation_x(-lean) * Mat4::from_scale(Vec3::splat(1.12));
    let sw = (c.stride * 3.0).sin() * 0.45 * if c.mode == CookMode::Watch || c.mode == CookMode::Search { 0.1 } else { 1.0 };
    let bone = [0.8, 0.76, 0.72];
    for sx in [-1.0f32, 1.0] {
        limb(d, base, Vec3::new(sx * 0.2, 0.55, 0.0), Vec3::new(0.2, 1.1, 0.22), Quat::from_rotation_x(sw * sx), [0.18, 0.16, 0.16], 0.0);
        limb(d, base, Vec3::new(sx * 0.46, 1.5, 0.0), Vec3::new(0.11, 1.5, 0.11), Quat::from_rotation_x(-sw * sx * 0.8), bone, 2.0);
    }
    limb(d, base, Vec3::new(0.0, 1.55, 0.0), Vec3::new(0.62, 1.0, 0.34), Quat::IDENTITY, [0.8, 0.78, 0.74], 0.0);
    limb(d, base, Vec3::new(0.0, 1.35, -0.18), Vec3::new(0.5, 0.7, 0.03), Quat::IDENTITY, [0.55, 0.03, 0.05], 0.0);
    limb(d, base, Vec3::new(0.0, 2.2, 0.0), Vec3::new(0.12, 0.3, 0.12), Quat::IDENTITY, bone, 2.0);
    d.m(Shape::Sphere, base * Mat4::from_scale_rotation_translation(Vec3::new(0.34, 0.46, 0.36), Quat::IDENTITY, Vec3::new(0.0, 2.55, 0.0)), bone, 1.0, 0.0, 2.0);
    d.m(Shape::Cyl, base * Mat4::from_scale_rotation_translation(Vec3::new(0.34, 0.5, 0.34), Quat::IDENTITY, Vec3::new(0.0, 2.98, 0.0)), [0.7, 0.7, 0.68], 1.0, 0.0, 0.0);
    for sx in [-1.0f32, 1.0] {
        d.m(Shape::Sphere, base * Mat4::from_scale_rotation_translation(Vec3::splat(0.07), Quat::IDENTITY, Vec3::new(sx * 0.12, 2.62, -0.3)), [0.1, 1.0, 0.25], 1.0, 2.5, 0.0);
    }
    d.m(Shape::Cube, base * Mat4::from_translation(Vec3::new(0.0, 2.36, -0.32)) * Mat4::from_scale(Vec3::new(0.24, 0.08, 0.04)), [0.02, 0.0, 0.0], 1.0, 0.0, 0.0);
    for i in 0..7 {
        d.m(Shape::Cube, base * Mat4::from_translation(Vec3::new(-0.105 + i as f32 * 0.035, 2.4, -0.335)) * Mat4::from_scale(Vec3::new(0.015, 0.045, 0.01)), [0.95, 0.93, 0.85], 1.0, 0.0, 0.0);
    }
    // The ladle, in his right hand.
    let hand = Mat4::from_translation(Vec3::new(0.46, 0.8, -0.05)) * Mat4::from_rotation_x(-sw * 0.6);
    d.m(Shape::Cyl, base * hand * Mat4::from_scale_rotation_translation(Vec3::new(0.05, 1.4, 0.05), Quat::from_rotation_x(1.4), Vec3::new(0.0, 0.0, -0.5)), IRON, 1.0, 0.0, 3.0);
    d.m(Shape::Sphere, base * hand * Mat4::from_scale_rotation_translation(Vec3::new(0.22, 0.12, 0.22), Quat::IDENTITY, Vec3::new(0.0, 0.2, -1.15)), [0.5, 0.04, 0.05], 1.0, 0.4, 3.0);
}

fn draw_steam(d: &Draw, s: &Sim) {
    let t = s.time;
    let cv = v3(CAULDRON, 0.0);
    let amt = 10 + (s.lowered * 8.0) as usize;
    for i in 0..amt {
        let ph = i as f32 * 0.37;
        let life = (t * 0.22 + ph).fract();
        let a = ph * 9.0;
        d.put(Shape::Sphere, cv + Vec3::new(a.cos() * 0.8 * life + (t + ph).sin() * 0.2, 1.5 + life * 2.2, a.sin() * 0.8 * life), Vec3::splat(0.5 + life * 1.1), Quat::IDENTITY, [0.7, 0.7, 0.7], 0.12 * (1.0 - life), 0.1, 0.0);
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

/// First-person forearms. The skin goes pale, lifts in flaps, then shows red.
fn draw_hands(d: &Draw, s: &Sim) {
    let cam = cam_world(s);
    let sk = s.skin;
    let walk = (s.bob).sin() * 0.012;
    let skin = [FLESH[0] + (RAW[0] - FLESH[0]) * sk, FLESH[1] + (RAW[1] - FLESH[1]) * sk, FLESH[2] + (RAW[2] - FLESH[2]) * sk];
    for sx in [-1.0f32, 1.0] {
        let hb = cam * Mat4::from_translation(Vec3::new(sx * 0.23, -0.31 + walk * sx, -0.5)) * Mat4::from_rotation_y(-sx * 0.25) * Mat4::from_rotation_x(0.15);
        d.m(Shape::Cube, hb * Mat4::from_scale(Vec3::new(0.06, 0.055, 0.4)), skin, 1.0, 0.0, 2.0);
        d.m(Shape::Cube, hb * Mat4::from_translation(Vec3::new(0.0, 0.0, -0.26)) * Mat4::from_scale(Vec3::new(0.08, 0.04, 0.11)), skin, 1.0, 0.0, 2.0);
        // Exposed meat where the skin has gone.
        if sk > 0.2 {
            d.m(Shape::Cube, hb * Mat4::from_translation(Vec3::new(0.0, 0.039, -0.04)) * Mat4::from_scale(Vec3::new(0.06 * sk, 0.004, 0.25 * sk)), [0.7, 0.02, 0.05], 1.0, 0.35, 0.0);
        }
        // Peeling flaps lift away from the arm.
        let n = (sk * 9.0) as i32;
        for i in 0..n {
            let f = i as f32 / 9.0;
            let a = i as f32 * 2.3 + sx;
            let lift = 0.3 + sk * 1.0 + (s.time * 1.5 + a).sin() * 0.15;
            let pos = Vec3::new(a.sin() * 0.05, 0.04 + a.cos().abs() * 0.03, 0.16 - f * 0.3);
            d.m(Shape::Cube, hb * Mat4::from_translation(pos) * Mat4::from_rotation_x(lift) * Mat4::from_rotation_z(a) * Mat4::from_translation(Vec3::new(0.0, 0.0, -0.05)) * Mat4::from_scale(Vec3::new(0.05, 0.004, 0.11)), PALE, 1.0, 0.0, 2.0);
        }
    }
}

fn draw_liquid(d: &Draw, s: &Sim) {
    let t = s.time;
    let swell = 1.0 + 0.01 * (t * 3.0).sin();
    let cv = v3(CAULDRON, 0.0);
    d.put(Shape::Cyl, cv + Vec3::new(0.0, 1.36, 0.0), Vec3::new(CAULDRON_R * 1.9 * swell, 0.04, CAULDRON_R * 1.9 * swell), Quat::IDENTITY, [0.85, 0.05, 0.07], 0.82, 0.7 + 0.2 * (t * 5.0).sin() + s.lowered * 0.6, 0.0);
}
