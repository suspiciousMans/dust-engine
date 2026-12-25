//! Extra procedural meshes for the abstract models: each is one draw call but
//! reads as something intricate (a faceted gem, a star, a knot, a spiral, a
//! twisted ribbon and a wire frame).

use dust_engine::glam::Vec3;
use dust_engine::mesh::{MeshData, Vertex};
use std::f32::consts::TAU;

fn vert(p: Vec3, n: Vec3, uv: [f32; 2]) -> Vertex {
    Vertex { position: p.to_array(), normal: n.to_array(), uv, color: [0.0; 3] }
}

/// Push a flat triangle, wound so its normal points away from the origin side `out`.
fn tri(v: &mut Vec<Vertex>, ix: &mut Vec<u32>, a: Vec3, b: Vec3, c: Vec3, out: Vec3) {
    let mut n = (b - a).cross(c - a).normalize_or_zero();
    let base = v.len() as u32;
    let flip = n.dot(out) < 0.0;
    if flip {
        n = -n;
    }
    v.push(vert(a, n, [0.0, 0.0]));
    v.push(vert(b, n, [1.0, 0.0]));
    v.push(vert(c, n, [0.5, 1.0]));
    if flip {
        ix.extend_from_slice(&[base, base + 2, base + 1]);
    } else {
        ix.extend_from_slice(&[base, base + 1, base + 2]);
    }
}

fn icosa_points() -> (Vec<Vec3>, Vec<[usize; 3]>) {
    let p = (1.0 + 5f32.sqrt()) / 2.0;
    let pts: Vec<Vec3> = [
        (-1.0, p, 0.0), (1.0, p, 0.0), (-1.0, -p, 0.0), (1.0, -p, 0.0),
        (0.0, -1.0, p), (0.0, 1.0, p), (0.0, -1.0, -p), (0.0, 1.0, -p),
        (p, 0.0, -1.0), (p, 0.0, 1.0), (-p, 0.0, -1.0), (-p, 0.0, 1.0),
    ]
    .iter()
    .map(|&(x, y, z)| Vec3::new(x, y, z).normalize() * 0.5)
    .collect();
    let faces = vec![
        [0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11],
        [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8],
        [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9],
        [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1],
    ];
    (pts, faces)
}

/// A faceted gem: a flat-shaded icosahedron of radius 0.5.
pub fn gem_mesh() -> MeshData {
    let (p, f) = icosa_points();
    let (mut v, mut ix) = (Vec::new(), Vec::new());
    for [a, b, c] in f {
        let out = p[a] + p[b] + p[c];
        tri(&mut v, &mut ix, p[a], p[b], p[c], out);
    }
    MeshData { vertices: v, indices: ix }
}

/// A star: every face of an icosahedron raised into a spike (tips at 0.5).
pub fn spiky_mesh() -> MeshData {
    let (p, f) = icosa_points();
    let (mut v, mut ix) = (Vec::new(), Vec::new());
    for [a, b, c] in f {
        let (a, b, c) = (p[a] * 0.45, p[b] * 0.45, p[c] * 0.45);
        let tip = ((a + b + c) / 3.0).normalize() * 0.5 * 1.0;
        for (x, y) in [(a, b), (b, c), (c, a)] {
            let out = (x + y + tip) / 3.0;
            tri(&mut v, &mut ix, x, y, tip, out);
        }
    }
    MeshData { vertices: v, indices: ix }
}

/// A round tube along a closed or open curve, with parallel-transported frames.
fn tube(curve: &dyn Fn(f32) -> Vec3, segs: u32, sides: u32, radius: &dyn Fn(f32) -> f32) -> MeshData {
    let (mut v, mut ix) = (Vec::new(), Vec::new());
    let pts: Vec<Vec3> = (0..=segs).map(|i| curve(i as f32 / segs as f32)).collect();
    let tan = |i: usize| {
        let a = pts[i.saturating_sub(1)];
        let b = pts[(i + 1).min(pts.len() - 1)];
        (b - a).normalize_or_zero()
    };
    let t0 = tan(0);
    let mut n = if t0.y.abs() < 0.9 { t0.cross(Vec3::Y).normalize() } else { t0.cross(Vec3::X).normalize() };
    let mut prev_t = t0;
    for (i, &c) in pts.iter().enumerate() {
        let t = tan(i);
        // Parallel transport: turn the normal by the same turn as the tangent.
        let axis = prev_t.cross(t);
        if axis.length() > 1e-5 {
            let ang = prev_t.dot(t).clamp(-1.0, 1.0).acos();
            n = dust_engine::glam::Quat::from_axis_angle(axis.normalize(), ang) * n;
        }
        prev_t = t;
        let b = t.cross(n).normalize_or_zero();
        let r = radius(i as f32 / segs as f32);
        for s in 0..=sides {
            let a = s as f32 / sides as f32 * TAU;
            let dir = n * a.cos() + b * a.sin();
            v.push(vert(c + dir * r, dir, [i as f32 / segs as f32, s as f32 / sides as f32]));
        }
    }
    let row = sides + 1;
    for i in 0..segs {
        for s in 0..sides {
            let a = i * row + s;
            let b = a + row;
            ix.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    MeshData { vertices: v, indices: ix }
}

/// A (2,3) torus knot, about 1 unit across.
pub fn knot_mesh() -> MeshData {
    let curve = |u: f32| {
        let a = u * TAU;
        let r = 0.28 + 0.12 * (3.0 * a).cos();
        Vec3::new(r * (2.0 * a).cos(), 0.12 * (3.0 * a).sin(), r * (2.0 * a).sin())
    };
    tube(&curve, 160, 8, &|_| 0.055)
}

/// A spiral rising from y = -0.5 to 0.5 at radius 0.4, three turns.
pub fn helix_mesh() -> MeshData {
    let curve = |u: f32| {
        let a = u * TAU * 3.0;
        Vec3::new(0.4 * a.cos(), u - 0.5, 0.4 * a.sin())
    };
    tube(&curve, 96, 6, &|u| 0.05 * (0.4 + 0.6 * (u * std::f32::consts::PI).sin()))
}

/// A Möbius ribbon, about 1 unit across, visible from both sides.
pub fn mobius_mesh() -> MeshData {
    let (mut v, mut ix) = (Vec::new(), Vec::new());
    let (segs, w) = (72u32, 2u32);
    let at = |u: f32, s: f32| {
        let a = u * TAU;
        let r = 0.4 + s * 0.12 * (a / 2.0).cos();
        Vec3::new(r * a.cos(), s * 0.12 * (a / 2.0).sin(), r * a.sin())
    };
    for side in [1.0f32, -1.0] {
        let base = v.len() as u32;
        for i in 0..=segs {
            let u = i as f32 / segs as f32;
            for j in 0..=w {
                let s = j as f32 / w as f32 * 2.0 - 1.0;
                let p = at(u, s);
                let du = at(u + 0.001, s) - p;
                let ds = at(u, s + 0.01) - p;
                let n = du.cross(ds).normalize_or_zero() * side;
                v.push(vert(p, n, [u, j as f32 / w as f32]));
            }
        }
        let row = w + 1;
        for i in 0..segs {
            for j in 0..w {
                let a = base + i * row + j;
                let b = a + row;
                if side > 0.0 {
                    ix.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
                } else {
                    ix.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
                }
            }
        }
    }
    MeshData { vertices: v, indices: ix }
}

fn push_box(v: &mut Vec<Vertex>, ix: &mut Vec<u32>, c: Vec3, h: Vec3) {
    for (axis, sign) in [(0, 1.0f32), (0, -1.0), (1, 1.0), (1, -1.0), (2, 1.0), (2, -1.0)] {
        let mut n = Vec3::ZERO;
        n[axis] = sign;
        let (u, w) = match axis {
            0 => (Vec3::Y, Vec3::Z),
            1 => (Vec3::Z, Vec3::X),
            _ => (Vec3::X, Vec3::Y),
        };
        let fc = c + n * h[axis];
        let (hu, hw) = (u * h.dot(u), w * h.dot(w));
        let base = v.len() as u32;
        for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            v.push(vert(fc + hu * a + hw * b, n, [(a + 1.0) / 2.0, (b + 1.0) / 2.0]));
        }
        // u x w = n for each axis pairing above, so this winding faces out when sign > 0.
        if sign > 0.0 {
            ix.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        } else {
            ix.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
        }
    }
}

/// The twelve edges of a unit cube as thin bars: a wire frame.
pub fn frame_mesh() -> MeshData {
    let (mut v, mut ix) = (Vec::new(), Vec::new());
    let (e, th) = (0.5, 0.035);
    for a in [-e, e] {
        for b in [-e, e] {
            push_box(&mut v, &mut ix, Vec3::new(0.0, a, b), Vec3::new(e + th, th, th));
            push_box(&mut v, &mut ix, Vec3::new(a, 0.0, b), Vec3::new(th, e + th, th));
            push_box(&mut v, &mut ix, Vec3::new(a, b, 0.0), Vec3::new(th, th, e + th));
        }
    }
    MeshData { vertices: v, indices: ix }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_are_sane() {
        for m in [gem_mesh(), spiky_mesh(), knot_mesh(), helix_mesh(), mobius_mesh(), frame_mesh()] {
            assert!(!m.indices.is_empty());
            assert_eq!(m.indices.len() % 3, 0);
            assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
            for vx in &m.vertices {
                assert!(vx.position.iter().all(|c| c.is_finite() && c.abs() <= 0.6));
                assert!(vx.normal.iter().all(|c| c.is_finite()));
            }
        }
    }
}
