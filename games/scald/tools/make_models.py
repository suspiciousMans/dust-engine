"""Builds every SCALD model in Blender (bpy) and writes models/*.bin.

Run: pip install bpy && python3 tools/make_models.py
Models face +Y in Blender (-Z in the game), Z is up. The .bin layout is
little-endian: u32 vertex count, u32 index count, then per vertex
pos3 nrm3 uv2 col3 (f32), then u32 indices. Vertex colour is the albedo.
"""
import bpy, bmesh, math, os, random, struct, sys
from mathutils import Vector, Euler

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "models")
os.makedirs(OUT, exist_ok=True)
rnd = random.Random(7)

BONE = (0.80, 0.76, 0.70)
FLESH = (0.76, 0.62, 0.57)
RAWC = (0.55, 0.04, 0.06)
IRON = (0.22, 0.22, 0.24)
DARK = (0.03, 0.02, 0.02)
TEETH = (0.95, 0.93, 0.82)
APRON = (0.78, 0.76, 0.72)
BLOODC = (0.50, 0.03, 0.05)
YEL = (0.95, 0.80, 0.10)


def reset():
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete()


def colour(o, c, jitter=0.0):
    me = o.data
    attr = me.color_attributes.new("Col", "FLOAT_COLOR", "CORNER")
    for i in range(len(me.loops)):
        j = 1.0 + (rnd.random() - 0.5) * jitter
        attr.data[i].color = (c[0] * j, c[1] * j, c[2] * j, 1.0)


def finish(o, c, subsurf=0, bevel=0.0, lump=0.0, jitter=0.0, smooth=True):
    if lump:
        bm = bmesh.new()
        bm.from_mesh(o.data)
        for v in bm.verts:
            v.co += Vector((rnd.uniform(-1, 1), rnd.uniform(-1, 1), rnd.uniform(-1, 1))) * lump
        bm.to_mesh(o.data)
        bm.free()
    colour(o, c, jitter)
    bpy.context.view_layer.objects.active = o
    o.select_set(True)
    if bevel:
        m = o.modifiers.new("b", "BEVEL")
        m.width = bevel
        m.segments = 2
    if subsurf:
        m = o.modifiers.new("s", "SUBSURF")
        m.levels = subsurf
        m.render_levels = subsurf
    for m in list(o.modifiers):
        bpy.ops.object.modifier_apply(modifier=m.name)
    if smooth:
        bpy.ops.object.shade_smooth()
    return o


def cube(loc, size, c, **k):
    bpy.ops.mesh.primitive_cube_add(size=1, location=loc)
    o = bpy.context.active_object
    o.scale = size
    bpy.ops.object.transform_apply(scale=True)
    return finish(o, c, **k)


def sphere(loc, size, c, seg=14, rings=9, rot=(0, 0, 0), **k):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=seg, ring_count=rings, radius=1, location=loc)
    o = bpy.context.active_object
    o.scale = size
    o.rotation_euler = Euler(rot)
    bpy.ops.object.transform_apply(scale=True, rotation=True)
    return finish(o, c, **k)


def cyl(loc, r, h, c, rot=(0, 0, 0), verts=14, r2=None, **k):
    if r2 is not None:
        bpy.ops.mesh.primitive_cone_add(vertices=verts, radius1=r, radius2=r2, depth=h, location=loc)
    else:
        bpy.ops.mesh.primitive_cylinder_add(vertices=verts, radius=r, depth=h, location=loc)
    o = bpy.context.active_object
    o.rotation_euler = Euler(rot)
    bpy.ops.object.transform_apply(rotation=True)
    return finish(o, c, **k)


def cone(loc, r, h, c, rot=(0, 0, 0), verts=8, **k):
    bpy.ops.mesh.primitive_cone_add(vertices=verts, radius1=r, radius2=0, depth=h, location=loc)
    o = bpy.context.active_object
    o.rotation_euler = Euler(rot)
    bpy.ops.object.transform_apply(rotation=True)
    return finish(o, c, **k)


def torus(loc, R, r, c, rot=(0, 0, 0), **k):
    bpy.ops.mesh.primitive_torus_add(major_radius=R, minor_radius=r, major_segments=20, minor_segments=8, location=loc)
    o = bpy.context.active_object
    o.rotation_euler = Euler(rot)
    bpy.ops.object.transform_apply(rotation=True)
    return finish(o, c, **k)


def export(name, objs, mirror=False):
    """Joins objs into one mesh and writes models/<name>.bin."""
    verts = []
    idx = []
    dg = bpy.context.evaluated_depsgraph_get()
    for o in objs:
        ev = o.evaluated_get(dg)
        me = ev.to_mesh()
        me.calc_loop_triangles()
        try:
            me.calc_normals_split()
        except Exception:
            pass
        col = me.color_attributes.get("Col")
        mw = o.matrix_world
        nm = mw.to_3x3().inverted_safe().transposed()
        for tri in me.loop_triangles:
            base = len(verts)
            for li in tri.loops:
                v = me.vertices[me.loops[li].vertex_index]
                p = mw @ v.co
                n = (nm @ me.loops[li].normal).normalized()
                cc = col.data[li].color if col else (1, 1, 1, 1)
                gp = (p.x, p.z, -p.y)
                gn = (n.x, n.z, -n.y)
                if mirror:
                    gp = (-gp[0], gp[1], gp[2])
                    gn = (-gn[0], gn[1], gn[2])
                verts.append((gp, gn, (0.0, 0.0), (cc[0], cc[1], cc[2])))
            tri_i = [base, base + 1, base + 2]
            if mirror:
                tri_i = [base, base + 2, base + 1]
            idx.extend(tri_i)
        ev.to_mesh_clear()
    with open(os.path.join(OUT, name + ".bin"), "wb") as f:
        f.write(struct.pack("<II", len(verts), len(idx)))
        for p, n, uv, c in verts:
            f.write(struct.pack("<11f", *p, *n, *uv, *c))
        f.write(struct.pack("<%dI" % len(idx), *idx))
    print(name, len(verts), "verts", len(idx) // 3, "tris")


def clear():
    reset()


# ---------------------------------------------------------------- Harrow
def harrow():
    clear()
    parts = []
    # Torso: long, narrow, hunched; the apron hangs in front (+Y).
    parts.append(cube((0, 0, 1.55), (0.58, 0.34, 1.0), APRON, subsurf=2, bevel=0.08, lump=0.012, jitter=0.1))
    parts.append(cube((0, 0.19, 1.35), (0.5, 0.05, 0.75), APRON, subsurf=1, bevel=0.03, jitter=0.08))
    parts.append(cube((0, 0.22, 1.42), (0.42, 0.03, 0.5), BLOODC, subsurf=1, bevel=0.02, lump=0.01, jitter=0.5))
    # Splatter dots.
    for i in range(7):
        parts.append(sphere((rnd.uniform(-0.2, 0.2), 0.215, rnd.uniform(1.0, 1.8)), (0.04, 0.012, 0.05), BLOODC, seg=8, rings=5))
    parts.append(cube((0, 0, 1.08), (0.5, 0.3, 0.14), IRON, bevel=0.02))  # belt
    parts.append(cube((0, 0.0, 1.98), (0.16, 0.14, 0.3), BONE, subsurf=1, bevel=0.03, jitter=0.1))  # neck
    # Head: tall pale skull, sunken sockets, gaping mouth, a ring of teeth.
    parts.append(sphere((0, 0.02, 2.4), (0.3, 0.3, 0.42), BONE, seg=18, rings=12, lump=0.012, jitter=0.12))
    for sx in (-1, 1):
        parts.append(sphere((sx * 0.12, 0.25, 2.48), (0.085, 0.05, 0.085), DARK, seg=10, rings=6))
    parts.append(sphere((0, 0.28, 2.28), (0.09, 0.05, 0.07), DARK, seg=8, rings=5))  # nose hole
    parts.append(cube((0, 0.26, 2.2), (0.24, 0.07, 0.09), DARK, subsurf=1, bevel=0.02))  # mouth
    for i in range(9):
        x = -0.115 + i * 0.0288
        parts.append(cone((x, 0.31, 2.245), 0.016, 0.07, TEETH, rot=(math.pi, 0, 0), verts=5))
        parts.append(cone((x + 0.01, 0.31, 2.155), 0.014, 0.06, TEETH, verts=5))
    # Chef hat, too tall and slightly bent.
    parts.append(cyl((0, 0.0, 2.7), 0.27, 0.2, (0.72, 0.72, 0.7), verts=16, subsurf=1, bevel=0.02))
    parts.append(cyl((0.03, 0.0, 2.98), 0.25, 0.4, (0.82, 0.82, 0.8), r2=0.3, verts=16, subsurf=1, lump=0.01))
    parts.append(sphere((0.04, 0.0, 3.2), (0.3, 0.28, 0.14), (0.84, 0.84, 0.82), lump=0.01))
    # Pot-lid ears for comedy.
    for sx in (-1, 1):
        parts.append(sphere((sx * 0.3, 0.0, 2.4), (0.05, 0.1, 0.13), BONE, seg=8, rings=6))
    export("harrow_body", parts)

    clear()
    arm = []
    # Arm hangs from the shoulder (origin) down -Z, too long, with long fingers.
    arm.append(cyl((0, 0, -0.35), 0.06, 0.7, BONE, r2=0.05, verts=10, subsurf=1, lump=0.006, jitter=0.1))
    arm.append(sphere((0, 0, -0.72), (0.06, 0.06, 0.07), BONE, seg=10, rings=6))
    arm.append(cyl((0, 0, -1.15), 0.05, 0.8, BONE, r2=0.04, verts=10, subsurf=1, jitter=0.1))
    arm.append(sphere((0, 0, -1.58), (0.08, 0.05, 0.1), BONE, seg=10, rings=6))
    for i in range(5):
        a = (i - 2) * 0.28
        arm.append(cyl((math.sin(a) * 0.06, 0.0, -1.78), 0.013, 0.32, BONE, r2=0.009, verts=6, rot=(0, a * 0.4, 0)))
    arm.append(sphere((0, 0, 0), (0.09, 0.09, 0.09), (0.78, 0.76, 0.7), seg=10, rings=6))
    export("harrow_arm_r", arm)
    export("harrow_arm_l", arm, mirror=True)

    clear()
    leg = []
    leg.append(cyl((0, 0, -0.5), 0.1, 1.0, (0.18, 0.16, 0.16), r2=0.075, verts=10, subsurf=1, jitter=0.1))
    leg.append(cube((0, 0.08, -1.05), (0.15, 0.34, 0.12), (0.1, 0.09, 0.09), subsurf=1, bevel=0.03))
    leg.append(cube((0, 0.0, 0.0), (0.2, 0.2, 0.2), (0.18, 0.16, 0.16), subsurf=1, bevel=0.04))
    export("harrow_leg_r", leg)
    export("harrow_leg_l", leg, mirror=True)

    clear()
    lad = []
    lad.append(cyl((0, 0, 0), 0.025, 1.6, IRON, verts=8, rot=(math.pi / 2, 0, 0)))
    lad.append(sphere((0, 0.95, -0.04), (0.2, 0.22, 0.1), (0.45, 0.04, 0.05), lump=0.01))
    lad.append(torus((0, 0.95, 0.0), 0.2, 0.025, IRON, rot=(0, 0, 0)))
    export("harrow_ladle", lad)


# ---------------------------------------------------------------- Players
def scullion():
    clear()
    p = []
    p.append(sphere((0, 0, 1.1), (0.27, 0.19, 0.4), (1, 1, 1), seg=14, rings=9, jitter=0.0))  # torso (tinted in-engine)
    p.append(cube((0, 0.0, 0.72), (0.3, 0.17, 0.14), (0.55, 0.55, 0.58), subsurf=1, bevel=0.03))  # hips
    p.append(sphere((0, 0.02, 1.72), (0.19, 0.19, 0.22), FLESH, seg=14, rings=10, jitter=0.05))
    for sx in (-1, 1):
        p.append(sphere((sx * 0.075, 0.16, 1.78), (0.045, 0.03, 0.055), (1, 1, 1), seg=10, rings=6))
        p.append(sphere((sx * 0.075, 0.185, 1.78), (0.02, 0.012, 0.025), DARK, seg=8, rings=5))
    p.append(cube((0, 0.18, 1.66), (0.09, 0.02, 0.025), DARK, bevel=0.005))
    p.append(cube((0, 0.0, 1.45), (0.2, 0.15, 0.1), (1, 1, 1), subsurf=1, bevel=0.04))  # collar
    export("scullion_body", p)
    clear()
    for name, mir in (("scullion_arm_r", False), ("scullion_arm_l", True)):
        clear()
        a = [cyl((0, 0, -0.28), 0.05, 0.56, (1, 1, 1), r2=0.04, verts=10, subsurf=1), sphere((0, 0, -0.6), (0.055, 0.05, 0.06), FLESH, seg=10, rings=6), sphere((0, 0, 0), (0.07, 0.07, 0.07), (1, 1, 1), seg=10, rings=6)]
        export(name, a, mirror=mir)
    for name, mir in (("scullion_leg_r", False), ("scullion_leg_l", True)):
        clear()
        l = [cyl((0, 0, -0.38), 0.07, 0.76, (0.25, 0.26, 0.4), r2=0.055, verts=10, subsurf=1), cube((0, 0.07, -0.8), (0.1, 0.24, 0.09), (0.08, 0.07, 0.07), subsurf=1, bevel=0.03)]
        export(name, l, mirror=mir)


def hats():
    clear()
    export("hat_cone", [cone((0, 0, 0.22), 0.2, 0.44, (1, 1, 1), verts=12, subsurf=1, lump=0.01), sphere((0, 0, 0.46), (0.05, 0.05, 0.05), YEL, seg=8, rings=5)])
    clear()
    export("hat_pot", [cyl((0, 0, 0.1), 0.2, 0.2, (0.3, 0.3, 0.32), verts=16, subsurf=1, bevel=0.02), torus((0, 0, 0.2), 0.2, 0.02, IRON), cyl((0, 0, 0.24), 0.04, 0.04, IRON, verts=8)])
    clear()
    export("hat_tall", [cyl((0, 0, 0.35), 0.15, 0.7, (1, 1, 1), verts=14, subsurf=1, bevel=0.01), cyl((0, 0, 0.03), 0.28, 0.04, (1, 1, 1), verts=16), cyl((0, 0, 0.12), 0.153, 0.1, YEL, verts=14)])
    clear()
    d = [sphere((0, 0, 0.1), (0.14, 0.17, 0.11), YEL, seg=12, rings=8), sphere((0, 0.12, 0.2), (0.09, 0.09, 0.09), YEL, seg=10, rings=7), sphere((0, 0.21, 0.19), (0.06, 0.05, 0.025), (1.0, 0.45, 0.05), seg=8, rings=5),
         sphere((0.045, 0.17, 0.23), (0.02, 0.012, 0.02), DARK, seg=6, rings=4), sphere((-0.045, 0.17, 0.23), (0.02, 0.012, 0.02), DARK, seg=6, rings=4)]
    export("hat_duck", d)


def duck():
    clear()
    d = [sphere((0, 0, 0.35), (0.42, 0.5, 0.34), YEL, seg=16, rings=10, jitter=0.03),
         sphere((0, 0.34, 0.72), (0.27, 0.27, 0.27), YEL, seg=14, rings=10),
         sphere((0, 0.6, 0.68), (0.17, 0.14, 0.07), (1.0, 0.45, 0.05), seg=10, rings=6),
         sphere((0.1, 0.5, 0.8), (0.045, 0.03, 0.045), (1, 1, 1), seg=8, rings=5), sphere((-0.1, 0.5, 0.8), (0.045, 0.03, 0.045), (1, 1, 1), seg=8, rings=5),
         sphere((0.1, 0.53, 0.8), (0.02, 0.012, 0.02), DARK, seg=6, rings=4), sphere((-0.1, 0.53, 0.8), (0.02, 0.012, 0.02), DARK, seg=6, rings=4),
         sphere((0.42, -0.1, 0.42), (0.1, 0.3, 0.2), (0.95, 0.75, 0.05), seg=10, rings=6, rot=(0, 0, 0.3)), sphere((-0.42, -0.1, 0.42), (0.1, 0.3, 0.2), (0.95, 0.75, 0.05), seg=10, rings=6, rot=(0, 0, -0.3)),
         sphere((0, -0.45, 0.5), (0.12, 0.2, 0.1), YEL, seg=8, rings=5)]
    export("duck", d)


# ---------------------------------------------------------------- Guest
def guest(raw=False):
    clear()
    skin = RAWC if raw else FLESH
    p = []
    p.append(sphere((0, 0, -0.45), (0.26, 0.15, 0.4), skin, seg=14, rings=10, lump=0.01 if not raw else 0.02, jitter=0.15 if not raw else 0.5))
    p.append(sphere((0, 0, -0.08), (0.17, 0.17, 0.21), skin, seg=14, rings=10, jitter=0.1 if not raw else 0.5))
    p.append(cube((0, 0, -0.82), (0.26, 0.15, 0.15), (0.4, 0.38, 0.5), subsurf=1, bevel=0.03))
    if not raw:
        p.append(cube((0, 0.0, -0.64), (0.27, 0.16, 0.5), (0.35, 0.33, 0.45), subsurf=1, bevel=0.03, jitter=0.15))  # wet clothes
        p.append(cube((0, 0.0, 0.06), (0.2, 0.03, 0.06), (0.35, 0.33, 0.45)))
    for sx in (-1, 1):
        p.append(cyl((sx * 0.3, 0, -0.22), 0.06, 0.56, skin, r2=0.05, verts=10, rot=(0, sx * 0.15, 0), subsurf=1, jitter=0.1))
        p.append(cyl((sx * 0.16, 0, -1.25), 0.075, 0.9, skin, r2=0.055, verts=10, subsurf=1, jitter=0.1))
        p.append(cube((sx * 0.16, 0.05, -1.72), (0.11, 0.26, 0.09), (0.1, 0.09, 0.09), subsurf=1, bevel=0.03))
        p.append(sphere((sx * 0.07, 0.16, -0.1), (0.035, 0.025, 0.04), (1, 1, 1), seg=8, rings=5))
        p.append(sphere((sx * 0.07, 0.18, -0.1), (0.015, 0.01, 0.018), DARK, seg=6, rings=4))
    p.append(sphere((0, 0.17, -0.2), (0.07, 0.04, 0.09), DARK, seg=10, rings=6))  # screaming mouth
    p.append(cyl((0, 0, 0.12), 0.03, 0.18, IRON, verts=8))  # chain stub
    export("guest_raw" if raw else "guest", p)


# ---------------------------------------------------------------- Props
def props():
    clear()
    c = [cyl((0, 0, 0.55), 1.55, 1.1, IRON, verts=24, subsurf=1, bevel=0.03, lump=0.015, jitter=0.2)]
    c.append(torus((0, 0, 1.12), 1.5, 0.12, (0.32, 0.32, 0.34), subsurf=1))
    for i in range(10):
        a = i / 10 * math.tau
        c.append(sphere((math.cos(a) * 1.57, math.sin(a) * 1.57, 0.95), (0.07, 0.07, 0.07), (0.45, 0.42, 0.4), seg=8, rings=5))
    for i in range(3):
        a = i / 3 * math.tau + 0.5
        c.append(cyl((math.cos(a) * 1.2, math.sin(a) * 1.2, 0.0), 0.12, 0.3, IRON, verts=8))
    for i in range(6):
        a = i / 6 * math.tau
        c.append(cube((math.cos(a) * 1.55, math.sin(a) * 1.55, 0.4), (0.04, 0.5, 0.9), (0.15, 0.15, 0.16), rot_dummy=None) if False else cube((math.cos(a) * 1.56, math.sin(a) * 1.56, 0.5), (0.05, 0.05, 0.9), (0.14, 0.14, 0.15)))
    export("cauldron", c)

    clear()
    l = [cube((0, 0, 1.0), (0.9, 0.9, 2.0), (0.32, 0.34, 0.34), bevel=0.03, jitter=0.2)]
    for i in range(7):
        l.append(cube((0, 0.455, 1.55 + i * 0.07), (0.5, 0.02, 0.03), DARK))
    l.append(cube((0.25, 0.46, 1.1), (0.04, 0.03, 0.3), (0.7, 0.7, 0.72), bevel=0.01))
    l.append(sphere((-0.3, 0.46, 0.4), (0.07, 0.04, 0.07), BLOODC, seg=8, rings=5))
    export("locker", l)

    clear()
    c = [sphere((0, 0, -0.5), (0.24, 0.2, 0.55), (0.65, 0.17, 0.18), seg=12, rings=9, lump=0.02, jitter=0.45), sphere((0, 0, -0.12), (0.12, 0.1, 0.1), (0.75, 0.2, 0.2), seg=8, rings=6), cyl((0, 0, 0.3), 0.02, 0.6, IRON, verts=6), sphere((0, 0.1, -0.5), (0.04, 0.02, 0.2), (0.9, 0.85, 0.7), seg=6, rings=4)]
    export("carcass", c)

    clear()
    t = [cyl((0, 0, 2.0), 0.65, 4.0, (0.3, 0.26, 0.26), verts=18, subsurf=1, bevel=0.03, lump=0.01, jitter=0.2)]
    for i in range(4):
        t.append(torus((0, 0, 0.7 + i * 0.9), 0.66, 0.05, (0.45, 0.4, 0.38)))
    t.append(cyl((0, 0.66, 2.4), 0.22, 0.05, (0.7, 0.7, 0.72), verts=14, rot=(math.pi / 2, 0, 0)))
    t.append(cyl((0, 0.7, 2.4), 0.02, 0.18, (1, 0.1, 0.1), verts=6, rot=(math.pi / 2, 0.5, 0)))
    export("boiler_tank", t)

    clear()
    s = [cube((0, 0, 0.03), (0.16, 0.1, 0.06), (0.95, 0.5, 0.85), bevel=0.015, subsurf=1)]
    export("soap", s)

    clear()
    d = [cube((0, 0, 0.4), (2.6, 1.0, 0.1), (0.35, 0.28, 0.24), bevel=0.01), cube((-1.1, 0, 0.2), (0.3, 0.9, 0.4), (0.3, 0.24, 0.2)), cube((1.1, 0, 0.2), (0.3, 0.9, 0.4), (0.3, 0.24, 0.2)),
         cyl((0.7, 0, 0.6), 0.04, 0.3, IRON, verts=8), cone((0.7, 0, 0.82), 0.14, 0.2, (0.25, 1.0, 0.35), verts=12)]
    export("desk", d)

    clear()
    p = [cube((0, 0, 0.1), (0.5, 0.5, 0.2), (0.9, 0.9, 0.85), bevel=0.02), sphere((0, 0, 0.35), (0.12, 0.12, 0.1), (0.2, 1.0, 0.3), seg=8, rings=5)]
    export("toilet", p)


harrow()
scullion()
hats()
duck()
guest(False)
guest(True)
props()
print("done")
