"""What the five arenas share: the two cameras, scanned materials, shapes and rendering.

A land is two Blender scenes seen from the same spot. The stage is the ground under the cards and
everything standing on it, seen from high up. The world behind it is level, as if the stage were raked toward
the viewer like the one in a theater. The app shows it as a band above the far edge of the stage.
"""
import ctypes
import math
import os
from pathlib import Path

import bpy
import cv2
import numpy as np
import OpenEXR
from scipy.ndimage import map_coordinates

HERE = Path(__file__).parent
ART = Path(os.environ.get("ARENA_WORK", HERE / "work"))  # scans and renders, not kept in the repository
TEX = ART / "tex"
FAST = ctypes.CDLL(str(HERE / "fast.so"))
W, H = 3840, 2160
HALF = math.radians(22)  # half the height of the view
TAN = math.tan(HALF)
EYE = np.array([0, -8.1, 12.0])  # over the stage
PITCH = math.radians(56)
HORIZON = 0.6  # where the stage takes level to be: of half the height, above the middle
SPREAD = 2.0  # how much wider the world is seen than the stage
BAND = 0.36, 0.56  # the part of the height that is kept of the world, whose horizon is at a half
rng = np.random.default_rng(1)


def seed(n):
    global rng
    rng = np.random.default_rng(n)
    return rng


# Numbers

def step(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def fbm(shape, cell, octaves=6, rough=0.5, stretch=(1, 1)):
    """Smooth random hills on a grid, about -1 to 1. `cell` is in grid points."""
    h, w = shape
    total, weight = np.zeros(shape, np.float32), 1.0
    for i in range(octaves):
        cx, cy = cell * stretch[0] / 2**i, cell * stretch[1] / 2**i
        if min(cx, cy) < 1.5:
            break
        nx, ny = int(w / cx) + 5, int(h / cy) + 5
        grid = rng.standard_normal((ny, nx)).astype(np.float32)
        ox, oy = rng.random(2)
        m = np.float32([[1 / cx, 0, 1 + ox], [0, 1 / cy, 1 + oy]])
        total += weight * cv2.warpAffine(grid, m, (w, h), flags=cv2.INTER_CUBIC | cv2.WARP_INVERSE_MAP, borderMode=cv2.BORDER_REFLECT)
        weight *= rough
    return total / (total.std() * 2)


def ridged(shape, cell, octaves=7, rough=0.5):
    """Sharp crests, 0 to 1."""
    total, weight, whole = 0, 1.0, 0
    for i in range(octaves):
        if cell / 2**i < 2:
            break
        total = total + weight * (1 - np.abs(np.clip(fbm(shape, cell / 2**i, 1), -1, 1))) ** 2
        whole += weight
        weight *= rough
    return total / whole


def lumps(points, size, octaves=5, rough=0.5, key=0):
    """Random hills at 3D points, about -1 to 1."""
    r = np.random.default_rng(key)
    total, weight = np.zeros(len(points), np.float32), 1.0
    for i in range(octaves):
        grid = r.standard_normal((24, 24, 24)).astype(np.float32)
        at = (np.asarray(points) * (2**i / size) + r.random(3) * 24).T
        total += weight * map_coordinates(grid, at, order=1, mode="grid-wrap")
        weight *= rough
    return total * 0.8


def cells(x, y, points):
    """Distance to the edge of the nearest cell, its number, and the vector from its middle."""
    from scipy.spatial import cKDTree
    q = np.stack([x.ravel(), y.ravel()], -1)
    d, i = cKDTree(points).query(q, k=2, workers=-1)
    a, b = points[i[:, 0]], points[i[:, 1]]
    ab = b - a
    edge = np.einsum("ij,ij->i", (a + b) / 2 - q, ab) / np.maximum(np.linalg.norm(ab, axis=1), 1e-6)
    return edge.reshape(x.shape).astype(np.float32), i[:, 0].reshape(x.shape), (q - a).reshape(*x.shape, 2).astype(np.float32)


def erode(height, drops, cell, power=0.35, key=3):
    """Lets rain carve a height map whose points are `cell` apart. Returns it and where things settled."""
    h = np.ascontiguousarray(height / cell, np.float32)
    wear = np.zeros_like(h)
    f = ctypes.POINTER(ctypes.c_float)
    FAST.erode(h.ctypes.data_as(f), wear.ctypes.data_as(f), h.shape[1], h.shape[0], ctypes.c_long(int(drops)), key, ctypes.c_float(power))
    return cv2.GaussianBlur(h, (0, 0), 0.8) * cell, wear


# The two cameras

def reset(stage=True):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    s = bpy.context.scene
    cam = bpy.data.objects.new("eye", bpy.data.cameras.new("eye"))
    s.collection.objects.link(cam)
    cam.data.sensor_fit, cam.data.angle = "VERTICAL", 2 * HALF
    cam.data.clip_end, cam.data.clip_start = 1e5, 0.05
    if stage:
        cam.location, cam.rotation_euler = EYE, (math.pi / 2 - PITCH, 0, 0)
    else:
        cam.location, cam.rotation_euler = (0, 0, 0), (math.pi / 2, 0, 0)
        cam.data.angle = 2 * math.atan(TAN * SPREAD)
    s.camera = cam
    s.render.engine = "CYCLES"
    c = s.cycles
    c.device, c.use_denoising, c.use_adaptive_sampling, c.adaptive_threshold = "CPU", False, True, 0.03
    c.max_bounces, c.diffuse_bounces, c.glossy_bounces, c.transparent_max_bounces = 5, 3, 3, 24
    c.transmission_bounces, c.sample_clamp_indirect, c.caustics_reflective, c.caustics_refractive = 3, 4, False, False
    s.render.film_transparent = True
    s.render.use_persistent_data = False
    s.view_settings.view_transform = "Raw"
    layer = s.view_layers[0]
    for group in ("sky", "sun", "fire"):
        layer.lightgroups.add(name=group)
    layer.use_pass_position = layer.use_pass_normal = True
    layer.cycles.denoising_store_passes = True
    aov = layer.aovs.add()
    aov.name, aov.type = "sway", "VALUE"
    return s


def stage_at(px, py, z=0.0):
    """Where on the stage a point of the picture is, both 0 to 1 from the top left."""
    v = np.array([(px * 2 - 1) * TAN * 16 / 9, (1 - py * 2) * TAN, -1.0])
    a = math.pi / 2 - PITCH
    d = np.array([v[0], v[1] * math.cos(a) - v[2] * math.sin(a), v[1] * math.sin(a) + v[2] * math.cos(a)])
    return EYE + d * ((z - EYE[2]) / d[2])


def on_picture(points):
    """The picture position, 0 to 1 from the top left, of points on the stage."""
    p = np.atleast_2d(points) - EYE
    a = math.pi / 2 - PITCH
    y, z = p[:, 1] * math.cos(a) + p[:, 2] * math.sin(a), -p[:, 1] * math.sin(a) + p[:, 2] * math.cos(a)
    return np.stack([(p[:, 0] / -z / TAN / 16 * 9 + 1) / 2, (1 - y / -z / TAN) / 2], -1)


def ground_grid(fine=0.0125, x=13.2, low=-7.0, high=10.0):
    return np.meshgrid(np.arange(-x, x, fine, np.float32), np.arange(low, high, fine, np.float32))


# Materials

class Nodes:
    """Adds shader nodes: n("Math", a, b, operation="ADD") gives back what comes out."""

    def __init__(self, tree):
        self.tree = tree

    def __call__(self, kind, *args, out=0, inputs=None, **settings):
        node = self.tree.nodes.new("ShaderNode" + kind)
        for key, value in settings.items():
            setattr(node, key, value)
        for key, value in [*enumerate(args), *(inputs or {}).items()]:
            if value is None:
                continue
            if isinstance(value, bpy.types.NodeSocket):
                self.tree.links.new(value, node.inputs[key])
            else:
                node.inputs[key].default_value = value
        return node.outputs[out] if out is not None and len(node.outputs) else node

    def math(self, op, a, b=None, c=None):
        return self("Math", a, b, c, operation=op)

    def mix(self, t, a, b, kind="MIX"):
        node = self("Mix", out=None, data_type="RGBA", blend_type=kind)
        for i, v in ((0, t), (6, a), (7, b)):
            if isinstance(v, bpy.types.NodeSocket):
                self.tree.links.new(v, node.inputs[i])
            else:
                node.inputs[i].default_value = (*v, 1) if isinstance(v, tuple) and len(v) == 3 else v
        return node.outputs[2]

    def ramp(self, value, a, b):
        return self("MapRange", value, a, b, 0.0, 1.0, interpolation_type="SMOOTHSTEP")


def picture(name, color=False):
    image = bpy.data.images.load(str(TEX / name), check_existing=True)
    image.colorspace_settings.name = "sRGB" if color else "Non-Color"
    return image


def scan(n, name, size, tint=(1, 1, 1), gain=1.0, coords=None):
    """Color, roughness and height of a scanned surface, `size` units wide, wrapped around anything."""
    at = n("Mapping", coords or n("NewGeometry", out="Position"), inputs={"Scale": (1 / size,) * 3})
    # Turned a little, so that no edge of the scan lines up with the stage.
    at = n("VectorRotate", at, inputs={"Angle": 0.5}, rotation_type="Z_AXIS")
    part = lambda file, color=False: n("TexImage", at, image=picture(f"{name}/{file}.jpg", color), projection="BOX", projection_blend=0.25)
    color = n.mix(1.0, part("Color", True), tuple(t * gain for t in tint), "MULTIPLY")
    return color, part("Roughness"), part("Displacement")


def material(name, layers, bump=0.05, rough=1.0, metal=0.0, emit=None, sway=0.0, extra=None):
    """Layers of scans: (scan, size, tint, gain, where). `where` is None, "up", or a mask on the mesh."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    n = Nodes(m.node_tree)
    m.node_tree.nodes.clear()
    color = roughness = height = None
    for tex, size, tint, gain, where in layers:
        c, r, h = scan(n, tex, size, tint, gain)
        if color is None:
            color, roughness, height = c, r, h
            continue
        if where == "up":
            facing = n("SeparateXYZ", n("NewGeometry", out="Normal"), out="Z")
            t = n.math("ADD", facing, n.math("MULTIPLY", n("TexNoise", None, inputs={"Scale": 1.7, "Detail": 6.0, "Vector": n("NewGeometry", out="Position")}), 0.9))
            t = n.ramp(t, 1.0, 1.35)
        else:
            t = n("Attribute", attribute_name=where, out="Fac")
        # The taller of the two shows first where they meet.
        t = n.ramp(n.math("ADD", t, n.math("MULTIPLY", n.math("SUBTRACT", h, height), 0.5)), 0.35, 0.65)
        color, roughness, height = n.mix(t, color, c), n.mix(t, roughness, r), n.mix(t, height, h)
    if extra:
        color, roughness, height = extra(n, color, roughness, height)
    normal = n("Bump", inputs={"Strength": 1.0, "Distance": bump, "Height": height}) if bump else None
    base = n("BsdfPrincipled", inputs={"Base Color": color, "Roughness": n.math("MULTIPLY", roughness, rough), "Metallic": metal, **({"Normal": normal} if normal else {}), **(emit or {})})
    n("OutputMaterial", base)
    out = m.node_tree.nodes.new("ShaderNodeOutputAOV")
    out.aov_name = "sway"
    out.inputs["Value"].default_value = sway
    return m


def plain(name, color, rough=0.5, metal=0.0, glow=0.0, sway=0.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"].inputs
    b["Base Color"].default_value, b["Roughness"].default_value, b["Metallic"].default_value = (*color, 1), rough, metal
    if glow:
        b["Emission Color"].default_value, b["Emission Strength"].default_value = (*color, 1), glow
    out = m.node_tree.nodes.new("ShaderNodeOutputAOV")
    out.aov_name = "sway"
    out.inputs["Value"].default_value = sway
    return m


def leafy(name, atlas, tint=(1, 1, 1), gain=1.0, through=0.35, sway=1.0):
    """Cut-out leaves that glow a little when the sun is behind them."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    n = Nodes(m.node_tree)
    m.node_tree.nodes.clear()
    uv = n("UVMap")
    color = n("TexImage", uv, image=picture(f"{atlas}/Color.jpg", True))
    vary = n("Attribute", attribute_name="shade", out="Color")
    color = n.mix(1.0, n.mix(1.0, color, tuple(t * gain for t in tint), "MULTIPLY"), vary, "MULTIPLY")
    cut = n("TexImage", uv, image=picture(f"{atlas}/Opacity.jpg"))
    front = n("BsdfPrincipled", inputs={"Base Color": color, "Roughness": 0.55})
    back = n("BsdfTranslucent", color)
    body = n("MixShader", through, front, back)
    n("OutputMaterial", n("MixShader", cut, n("BsdfTransparent"), body))
    out = m.node_tree.nodes.new("ShaderNodeOutputAOV")
    out.aov_name = "sway"
    out.inputs["Value"].default_value = sway
    return m


# Shapes

GROUPS = {}


def mesh(name, verts, faces, mat, group="near", smooth=True, uv=None, attrs=None, light=None):
    """Faces are an array of triangles or of quads, or a list of both."""
    me = bpy.data.meshes.new(name)
    verts = np.asarray(verts, np.float32)
    if isinstance(faces, np.ndarray):
        k = faces.shape[1]
        me.vertices.add(len(verts))
        me.vertices.foreach_set("co", verts.ravel())
        me.loops.add(faces.size)
        me.loops.foreach_set("vertex_index", faces.astype(np.int32).ravel())
        me.polygons.add(len(faces))
        me.polygons.foreach_set("loop_start", np.arange(0, faces.size, k, dtype=np.int32))
        me.update(calc_edges=True)
    else:
        me.from_pydata([tuple(map(float, v)) for v in verts], [], [tuple(map(int, f)) for f in faces])
    if uv is not None:  # one for each vertex
        index = np.empty(len(me.loops), np.int32)
        me.loops.foreach_get("vertex_index", index)
        me.uv_layers.new(name="UVMap").uv.foreach_set("vector", np.asarray(uv, np.float32)[index].ravel())
    for key, value in (attrs or {}).items():
        value = np.asarray(value, np.float32)
        if value.ndim == 1:
            me.attributes.new(key, "FLOAT", "POINT").data.foreach_set("value", value)
        else:
            me.attributes.new(key, "FLOAT_COLOR", "POINT").data.foreach_set("color", np.c_[value, np.ones(len(value), np.float32)].ravel())
    if smooth:
        me.polygons.foreach_set("use_smooth", np.ones(len(me.polygons), bool))
    me.validate()
    me.materials.append(mat)
    return place(me, group, light)


def place(me, group="near", light=None, matrix=None):
    ob = bpy.data.objects.new(me.name, me)
    bpy.context.scene.collection.objects.link(ob)
    ob["group"] = group
    if light:
        ob.lightgroup = light
    if matrix is not None:
        ob.matrix_world = matrix
    return ob


def grid_faces(rows, cols, wrap=False):
    i = np.arange(rows * cols, dtype=np.int32).reshape(rows, cols)
    if wrap:
        i = np.c_[i, i[:, :1]]
    return np.stack([i[:-1, :-1], i[:-1, 1:], i[1:, 1:], i[1:, :-1]], -1).reshape(-1, 4)


def land(name, X, Y, Z, mat, group="ground", attrs=None, keep=None):
    f = grid_faces(*X.shape)
    if keep is not None:
        f = f[keep.ravel()[f].all(1)]
    return mesh(name, np.stack([X, Y, Z], -1).reshape(-1, 3), f, mat, group, attrs={k: v.ravel() if v.ndim == 2 else v.reshape(-1, 3) for k, v in (attrs or {}).items()})


def sphere(detail):
    import bmesh
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=detail, radius=1)
    v = np.array([p.co for p in bm.verts], np.float32)
    f = np.array([[p.index for p in t.verts] for t in bm.faces], np.int32)
    bm.free()
    return v, f


BALLS = {}


def rock(at, size, mat, key=0, group="near", detail=6, cuts=16, sharp=1.0, turn=None, rough=0.1):
    """A broken boulder: a ball cut flat from many sides, then worn."""
    if detail not in BALLS:
        BALLS[detail] = sphere(detail)
    d, f = BALLS[detail]
    r = np.random.default_rng(key)
    n = r.normal(size=(cuts, 3))
    n /= np.linalg.norm(n, axis=1, keepdims=True)
    far = r.uniform(0.55, 1.0, cuts)
    reach = np.where(d @ n.T > 0.05, far / np.maximum(d @ n.T, 0.05), 9).min(1)
    reach = np.minimum(reach, 1.25)
    v = d * (reach * sharp + (1 - sharp))[:, None]
    v *= (1 + rough * lumps(v, 0.9, 5, 0.55, key))[:, None]
    v = v * np.broadcast_to(size, 3)
    a = r.uniform(0, 6.28) if turn is None else turn
    v = v @ np.array([[math.cos(a), math.sin(a), 0], [-math.sin(a), math.cos(a), 0], [0, 0, 1]])
    return mesh("rock", v + np.asarray(at), f, mat, group)


def frames(path):
    """Two directions across a path at each of its points."""
    path = np.asarray(path, float)
    t = np.gradient(path, axis=0)
    t /= np.maximum(np.linalg.norm(t, axis=1, keepdims=True), 1e-9)
    a = np.cross(t[0], [0.13, 0.31, 0.94])
    a /= np.linalg.norm(a)
    A = []
    for d in t:
        a = a - d * (a @ d)
        a /= np.linalg.norm(a)
        A.append(a)
    A = np.array(A)
    return A, np.cross(t, A)


def curve(points, count=60):
    """A smooth path through a few points."""
    from scipy.interpolate import CubicSpline
    p = np.asarray(points, float)
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    return CubicSpline(s, p)(np.linspace(0, s[-1], count))


def tube(path, radius, mat, group="near", sides=24, bumps=0.0, size=0.4, key=0, squash=1.0, ribs=0.0, light=None, attrs=None):
    path = np.asarray(path, float)
    radius = np.broadcast_to(radius, len(path))
    A, B = frames(path)
    a = np.linspace(0, 2 * np.pi, sides, endpoint=False)
    ring = np.cos(a)[None, :, None] * A[:, None] + squash * np.sin(a)[None, :, None] * B[:, None]
    long = np.r_[0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
    r = radius[:, None] * np.ones(sides)
    v = path[:, None] + ring * r[..., None]
    if bumps or ribs:
        # Stretched along the path, as bark and sinew are.
        q = np.stack([np.cos(a)[None] * r * 2.2 + 0 * long[:, None], np.sin(a)[None] * r * 2.2 + 0 * long[:, None], long[:, None] * 0.45 + 0 * r], -1).reshape(-1, 3)
        w = lumps(q, size, 5, 0.55, key).reshape(r.shape)
        r = r * (1 + bumps * w + ribs * np.abs(np.sin(a * 3.5 + long[:, None] * 0.8 / max(radius.max(), 1e-3) + key))[..., :])
        v = path[:, None] + ring * r[..., None]
    ends = np.stack([path[0], path[-1]])
    n = v.shape[0] * sides
    f = grid_faces(len(path), sides, True)
    i = np.arange(sides)
    j = (i + 1) % sides
    caps = np.r_[np.stack([np.full(sides, n), j, i, i], -1), np.stack([np.full(sides, n + 1), n - sides + i, n - sides + j, n - sides + j], -1)]
    f = [tuple(q) for q in f] + [tuple(q[:3]) for q in caps]
    return mesh("tube", np.r_[v.reshape(-1, 3), ends], f, mat, group, light=light)


def lathe(profile, mat, at=(0, 0, 0), sides=64, group="near", flutes=0, depth=0.06, smooth=True, turn=0.0, tilt=None, light=None, bumps=0.0, key=0):
    """Turns a list of (radius, height) around an axis. `flutes` are grooves, as on a column."""
    p = np.asarray(profile, float)
    a = np.linspace(0, 2 * np.pi, sides, endpoint=False) + turn
    r = p[:, 0][:, None] * np.ones(sides)
    if flutes:
        r = r * (1 - depth * np.abs(np.sin(a * flutes / 2)) ** 0.6 * (p[:, 2][:, None] if p.shape[1] > 2 else 1))
    v = np.stack([r * np.cos(a), r * np.sin(a), p[:, 1][:, None] * np.ones(sides)], -1).reshape(-1, 3)
    if bumps:
        v = v * (1 + bumps * lumps(v, 0.5, 5, 0.6, key))[:, None]
    if tilt is not None:
        from mathutils import Euler
        v = v @ np.array(Euler(tilt).to_matrix()).T
    return mesh("lathe", v + np.asarray(at), grid_faces(len(p), sides, True), mat, group, smooth, light=light)


def block(at, size, mat, turn=(0, 0, 0), group="near", chips=0.03, key=0, detail=26, light=None):
    """A hewn block of stone with worn edges."""
    from mathutils import Euler
    k = detail
    t = np.linspace(-1, 1, k)
    u, v = np.meshgrid(t, t)
    parts, faces = [], []
    for axis in range(3):
        for side in (-1, 1):
            p = np.zeros((k, k, 3))
            p[..., axis] = side
            p[..., (axis + 1) % 3], p[..., (axis + 2) % 3] = u, v
            f = grid_faces(k, k) + len(parts) * k * k
            faces.append(f if side > 0 else f[:, ::-1])
            parts.append(p.reshape(-1, 3))
    p = np.concatenate(parts)
    s = np.broadcast_to(size, 3) / 2
    q = p * s
    bevel = min(s) * 0.12
    inner = np.clip(q, -(s - bevel), s - bevel)
    d = q - inner
    far = np.linalg.norm(d, axis=1, keepdims=True)
    q = np.where(far > 1e-6, inner + d / np.maximum(far, 1e-6) * np.minimum(far, bevel), q)
    edge = (np.abs(p) > 0.8).sum(1) >= 2
    wear = lumps(q + key * 3.7, max(min(s), 0.05) * 1.2, 5, 0.6, key)
    q = q * (1 + chips * wear * np.where(edge, 2.2, 0.6))[:, None]
    q = q @ np.array(Euler(turn).to_matrix()).T + np.asarray(at)
    return mesh("block", q, np.concatenate(faces), mat, group, True, light=light)


def boxes(at, size, turn, mat, group="far", light=None):
    """Many plain boxes at once: middles, sizes, and how far each is turned."""
    at, size, turn = np.asarray(at, float), np.asarray(size, float), np.asarray(turn, float)
    corner = np.array([[x, y, z] for z in (-0.5, 0.5) for y in (-0.5, 0.5) for x in (-0.5, 0.5)])
    p = corner[None] * size[:, None]
    c, s = np.cos(turn)[:, None], np.sin(turn)[:, None]
    p = np.stack([p[..., 0] * c - p[..., 1] * s, p[..., 0] * s + p[..., 1] * c, p[..., 2]], -1) + at[:, None]
    f = np.array([[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]])
    return mesh("boxes", p.reshape(-1, 3), (f[None] + np.arange(len(at))[:, None, None] * 8).reshape(-1, 4), mat, group, False, light=light)


def tower(at, r, h, wall, roof, glass, top="cone", sides=16, group="far", key=0, lit=0.35, rows=None, steep=2.4):
    """A tower with a foot, a crown, a roof and windows, some of them lit."""
    q = np.random.default_rng(key)
    x, y, z = at
    lathe([(r * 1.35, -h * 0.4), (r * 1.25, 0), (r * 1.04, h * 0.10), (r, h * 0.16), (r * 0.94, h * 0.86), (r * 1.14, h * 0.93), (r * 1.14, h), (r * 0.9, h), (0, h)], wall, at, sides, group, smooth=sides > 12)
    if top == "cone":
        lathe([(r * 1.26, h * 0.985), (r * 0.66, h + r * steep * 0.42), (r * 0.30, h + r * steep * 0.80), (r * 0.07, h + r * steep * 1.15), (0, h + r * steep * 1.45)], roof, at, sides, group, smooth=sides > 12)
    elif top == "dome":
        t = np.linspace(0, np.pi / 2, 12)
        lathe([(r * 1.05 * math.cos(a) + 0.02 * r, h + r * 1.15 * math.sin(a)) for a in t] + [(r * 0.05, h + r * 1.3), (r * 0.03, h + r * 1.9), (0, h + r * 1.95)], roof, at, max(sides, 24), group)
    else:
        a = np.linspace(0, 2 * np.pi, 10, endpoint=False)
        boxes(np.stack([x + r * 1.06 * np.cos(a), y + r * 1.06 * np.sin(a), np.full(10, z + h * 1.0 + r * 0.16)], -1), np.tile([r * 0.18, r * 0.34, r * 0.34], (10, 1)), a, wall, group)
    if glass:
        rows = rows or max(2, int(h / r / 0.9))
        spots = [(a, k) for k in range(rows) for a in np.arange(math.pi, 2 * math.pi, 0.5) if q.random() < lit]  # those facing the eye
        if spots:
            a = np.array([p[0] for p in spots])
            zs = z + h * (0.2 + 0.6 * np.array([p[1] for p in spots]) / max(rows - 1, 1))
            boxes(np.stack([x + r * 0.97 * np.cos(a), y + r * 0.97 * np.sin(a), zs], -1), np.tile([r * 0.12, r * 0.11, r * 0.24], (len(a), 1)), a, glass, group, "fire")


def cards(at, across, along, cell, mat, group="near", shade=None, bend=0.25):
    """Many leaves at once: middles of their stems, two directions with their sizes, and the part
    of the atlas (left, bottom, right, top) for each."""
    n = len(at)
    t = np.linspace(0, 1, 4)
    normal = np.cross(across, along)
    normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-9)
    size = np.linalg.norm(along, axis=1, keepdims=True)
    v, uv = [], []
    for k in t:
        for side in (-0.5, 0, 0.5):
            drop = -bend * size * k**2 * 0.6 + abs(side) * 0.22 * np.linalg.norm(across, axis=1, keepdims=True)
            v.append(at + across * side + along * k + normal * drop)
            uv.append(np.stack([cell[:, 0] + (cell[:, 2] - cell[:, 0]) * (side + 0.5), cell[:, 1] + (cell[:, 3] - cell[:, 1]) * k], -1))
    v, uv = np.stack(v, 1).reshape(-1, 3), np.stack(uv, 1).reshape(-1, 2)
    f = (grid_faces(4, 3)[None] + (np.arange(n) * 12)[:, None, None]).reshape(-1, 4)
    shade = np.ones((n, 3)) if shade is None else shade
    return mesh("leaves", v, f, mat, group, uv=uv, attrs={"shade": np.repeat(shade, 12, 0)})


def blades(at, height, lean, width, mat, group="near", shade=None, segments=5):
    """Grass: a foot, a height, which way and how far each one leans, and a width."""
    n = len(at)
    side = np.stack([-lean[:, 1], lean[:, 0], np.zeros(n)], -1)
    side = side / np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-6)
    a = rng.uniform(0, np.pi, n)
    side = side * np.cos(a)[:, None] + np.stack([side[:, 1], -side[:, 0], side[:, 2]], -1) * np.sin(a)[:, None]
    v = []
    for k in np.linspace(0, 1, segments):
        middle = at + np.stack([lean[:, 0] * k**2, lean[:, 1] * k**2, height * (k - 0.18 * k**2)], -1)
        w = (width * (1 - k) ** 0.7 * 0.5)[:, None]
        v += [middle - side * w, middle + side * w]
    v = np.stack(v, 1).reshape(-1, 3)
    f = (grid_faces(segments, 2)[None] + (np.arange(n) * segments * 2)[:, None, None]).reshape(-1, 4)
    shade = np.ones((n, 3)) if shade is None else shade
    dark = np.repeat(np.linspace(0.45, 1.1, segments), 2)
    return mesh("grass", v, f, mat, group, attrs={"shade": (shade[:, None] * dark[None, :, None]).reshape(-1, 3)})


def grassy(name, sway=1.0, through=0.45, rough=0.6):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    n = Nodes(m.node_tree)
    m.node_tree.nodes.clear()
    color = n("Attribute", attribute_name="shade", out="Color")
    n("OutputMaterial", n("MixShader", through, n("BsdfPrincipled", inputs={"Base Color": color, "Roughness": rough}), n("BsdfTranslucent", color)))
    out = m.node_tree.nodes.new("ShaderNodeOutputAOV")
    out.aov_name = "sway"
    out.inputs["Value"].default_value = sway
    return m


# Light

def sky(name, turn, strength, tint=(1, 1, 1), below=None, level=True, small=False):
    """Light from a photographed sky. `turn` is the direction, in degrees, that ends up ahead."""
    s = bpy.context.scene
    world = s.world = bpy.data.worlds.new("sky")
    world.use_nodes = True
    n = Nodes(world.node_tree)
    world.node_tree.nodes.clear()
    file = next((TEX / name).glob("*HDR.exr"))
    if small:
        cut = ART / f"{name}-small.exr"
        if not cut.exists():
            image = next(iter(OpenEXR.File(str(file)).channels().values())).pixels[..., :3].astype(np.float32)
            image = np.ascontiguousarray(cv2.resize(image, (2048, 1024), interpolation=cv2.INTER_AREA))
            OpenEXR.File({}, {"RGB": image}).write(str(cut))
        file = cut
    image = bpy.data.images.load(str(file), check_existing=True)
    # The stage leans, so its level is not that of the sky.
    lean = 0 if level else -(PITCH - math.atan(HORIZON * TAN))
    at = n("VectorRotate", n("TexCoord", out="Generated"), rotation_type="X_AXIS", inputs={"Angle": -lean})
    at = n("VectorRotate", at, rotation_type="Z_AXIS", inputs={"Angle": math.radians(turn)})
    color = n.mix(1.0, n("TexEnvironment", at, image=image), tint, "MULTIPLY")
    n("OutputWorld", n("Background", color, strength))
    world.lightgroup = "sky"


def sun(direction, strength, color=(1, 0.93, 0.82), size=1.2, group="sun"):
    """`direction` points at the sun."""
    from mathutils import Vector
    lamp = bpy.data.lights.new("sun", "SUN")
    lamp.energy, lamp.color, lamp.angle = strength, color, math.radians(size)
    ob = bpy.data.objects.new("sun", lamp)
    ob.rotation_euler = Vector(direction).to_track_quat("Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(ob)
    ob.lightgroup = group


def across(px, far):
    """Where something `far` away has to stand to be seen `px` of the way across the picture."""
    return (px * 2 - 1) * TAN * SPREAD * 16 / 9 * far


def lamp(at, power, color, size=0.15, group="fire"):
    data = bpy.data.lights.new("lamp", "POINT")
    data.energy, data.color, data.shadow_soft_size = power, color, size
    ob = bpy.data.objects.new("lamp", data)
    ob.location = at
    bpy.context.scene.collection.objects.link(ob)
    ob.lightgroup = group
    ob.visible_camera = False


# Rendering

def render(name, groups, samples=32, scale=1.0, crop=(0, 1), holdout=(), hide=(), only=None):
    """Renders the objects of some groups. The others stay in the light but out of view, those in
    `holdout` cut away what is behind them, and those in `hide` are not there at all."""
    s = bpy.context.scene
    for ob in s.objects:
        g = ob.get("group")
        if g is None:
            continue
        ob.visible_camera = g in groups or g in holdout
        ob.is_holdout = g in holdout
        ob.hide_render = g in hide
    s.render.resolution_x, s.render.resolution_y = int(W * scale), int(H * scale)
    s.render.use_border = s.render.use_crop_to_border = crop != (0, 1)
    s.render.border_min_x, s.render.border_max_x, s.render.border_min_y, s.render.border_max_y = 0, 1, 1 - crop[1], 1 - crop[0]
    s.cycles.samples = samples
    s.cycles.adaptive_min_samples = max(8, samples // 3)
    settings = s.render.image_settings
    settings.media_type = "MULTI_LAYER_IMAGE"
    settings.file_format, settings.color_depth, settings.exr_codec = "OPEN_EXR_MULTILAYER", "32", "ZIP"
    file = ART / "render" / f"{name}.exr"
    file.parent.mkdir(exist_ok=True, parents=True)
    s.render.filepath = str(file)
    bpy.ops.render.render(write_still=True)
    return file


# Growing things and other shapes that several lands have

def atlas(name):
    """The places of the leaves in a scanned sheet: left, bottom, right, top."""
    cut = cv2.imread(str(TEX / name / "Opacity.jpg"), 0)
    h, w = cut.shape
    _, _, stats, _ = cv2.connectedComponentsWithStats((cut > 100).astype(np.uint8))
    return np.array([(x / w, 1 - (y + b) / h, (x + a) / w, 1 - y / h) for x, y, a, b, area in stats[1:] if area > w * h * 0.004])


def scattered(count, middle, size, key=0, shell=0.55):
    """Points in a lumpy ball, most of them near its surface, and which way is out."""
    r = np.random.default_rng(key)
    d = r.normal(size=(count, 3))
    d /= np.linalg.norm(d, axis=1, keepdims=True)
    far = shell + (1 - shell) * r.random(count) ** 0.6
    far *= 1 + 0.28 * lumps(d * 1.5, 0.9, 3, 0.5, key)
    return np.asarray(middle) + d * far[:, None] * np.broadcast_to(size, 3), d


def foliage(middles, sizes, leaf, count, mat, places, group="near", key=0, dark=0.35, tint=None):
    """Leaves in clumps. `leaf` is their length and `count` how many are in each clump."""
    r = np.random.default_rng(key)
    P, D, S = [], [], []
    for i, (m, s) in enumerate(zip(middles, sizes)):
        p, d = scattered(count, m, s, key * 100 + i)
        tone = r.uniform(0.75, 1.25)
        P.append(p), D.append(d), S.append(np.full(count, tone))
    P, D, S = np.concatenate(P), np.concatenate(D), np.concatenate(S)
    along = D + r.normal(0, 0.55, P.shape) + [0, 0, -0.25]
    along /= np.linalg.norm(along, axis=1, keepdims=True)
    side = np.cross(along, D + r.normal(0, 0.4, P.shape))
    side /= np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-6)
    long = leaf * r.uniform(0.6, 1.25, len(P))
    cell = places[r.integers(0, len(places), len(P))]
    wide = long * (cell[:, 2] - cell[:, 0]) / (cell[:, 3] - cell[:, 1])
    light = S * (dark + (1 - dark) * step(-0.7, 0.8, D[:, 2])) * r.uniform(0.75, 1.2, len(P))
    shade = light[:, None] * (np.ones(3) if tint is None else 1 + (np.asarray(tint) - 1) * r.random((len(P), 1)))
    return cards(P, side * wide[:, None], along * long[:, None], cell, mat, group, shade)


def branches(at, way, length, radius, mat, group="near", depth=4, key=0, gnarl=0.35, sides=12, bumps=0.12, rise=0.05, fork=(2, 4)):
    """A limb and everything that grows from it. Gives back where the twigs end."""
    r = np.random.default_rng(key)
    n = 9
    p, d = np.array(at, float), np.array(way, float)
    d /= np.linalg.norm(d)
    path = [p.copy()]
    for _ in range(n):
        d = d + r.normal(0, gnarl, 3) * 0.55 + [0, 0, rise]
        d /= np.linalg.norm(d)
        p = p + d * length / n
        path.append(p.copy())
    path = curve(path, 26 if depth > 2 else 14)
    tube(path, radius * np.linspace(1, 0.50 if depth else 0.12, len(path)), mat, group, max(6, sides), bumps, radius * 1.6, key)
    if depth == 0:
        return [path[-1]]
    tips = []
    for k in range(r.integers(*fork)):
        t = 1.0 if k == 0 else r.uniform(0.45, 0.95)
        i = int(t * (len(path) - 1))
        turn = d + r.normal(0, 0.75 if k else 0.35, 3)
        tips += branches(path[i], turn, length * r.uniform(0.55, 0.8), radius * (0.52 if k == 0 else 0.40), mat, group, depth - 1, key * 7 + k + 1, gnarl, sides - 2, bumps, rise, fork)
    return tips


def crystal(at, size, mat, key=0, group="near", light="fire", count=7):
    r = np.random.default_rng(key)
    for i in range(count):
        s = size * r.uniform(0.35, 1.0) * (1.25 if i == 0 else 0.8)
        a = r.uniform(0, 6.28)
        lean = (r.normal(0, 0.28) if i else 0.05, r.normal(0, 0.28) if i else 0.05, a)
        d = 0 if i == 0 else size * 0.35
        lathe([(s * 0.15, -s * 0.3), (s * 0.17, s * 0.4), (s * 0.16, s * 0.95), (0.0, s * 1.3)], mat, np.asarray(at) + [d * math.cos(a), d * math.sin(a), 0], 6, group, smooth=False, tilt=lean, light=light)


def floating(at, r, rockface, top, group="far", key=0, deep=1.5, flat=0.10):
    """An island that hangs in the air: green above, bare rock below. Gives back its height map."""
    n = 140
    a, k = np.linspace(0, 2 * np.pi, n, endpoint=False), np.linspace(0, 1, 60)
    A, K = np.meshgrid(a, k)
    shore = 1 + 0.25 * lumps(np.stack([np.cos(a), np.sin(a), 0 * a], -1), 0.8, 4, 0.55, key)
    under = np.stack([np.cos(A) * shore * (1 - K**1.6) ** 0.8, np.sin(A) * shore * (1 - K**1.6) ** 0.8, -K * deep], -1).reshape(-1, 3)
    under[:, :2] *= (1 + 0.38 * lumps(under * [1, 1, 0.35], 0.35, 5, 0.6, key + 1))[:, None]
    under[:, 2] -= 0.25 * np.repeat(k, n) * lumps(under * [1, 1, 0], 0.3, 4, 0.5, key + 2)
    mesh("under", under * r + np.asarray(at), grid_faces(60, n, True), rockface, group)
    over = np.stack([np.cos(A) * shore * K, np.sin(A) * shore * K, flat * (1 - K**3)], -1).reshape(-1, 3)
    over[:, 2] += 0.10 * lumps(over, 0.4, 5, 0.55, key + 3) * np.repeat(1 - k**4, n)
    mesh("over", over * r + np.asarray(at), grid_faces(60, n, True)[:, ::-1], top, group)


def waterfall(at, wide, high, mat, group="far", key=0, spread=1.25):
    """A white sheet that falls. The live shader makes it run."""
    r = np.random.default_rng(key)
    u, v = np.meshgrid(np.linspace(-0.5, 0.5, 24), np.linspace(0, 1, 40))
    x = u * wide * (1 + (spread - 1) * v) + wide * 0.06 * np.sin(v * 9 + u * 7 + key)
    p = np.stack([x + at[0], at[1] - v**0.5 * wide * 0.3 + 0 * u, at[2] - high * v], -1).reshape(-1, 3)
    ragged = np.abs(u) < 0.5 - 0.22 * r.random(40)[:, None] * (u > 0) - 0.22 * r.random(40)[:, None] * (u < 0)
    f = grid_faces(40, 24)
    f = f[ragged.ravel()[f].all(1)]
    return mesh("fall", p, f, mat, group, light="fire")


def carving(X, Y, middle, radius, letters, draw_more=None):
    """A ring with invented letters, cut into the ground: how deep each point is, 0 to 1."""
    cell = X[0, 1] - X[0, 0]
    image = np.zeros(X.shape, np.uint8)
    low = np.array([X[0, 0], Y[0, 0]])
    put = lambda p: np.round((np.asarray(p, float) + middle - low) / cell * 16).astype(np.int32)

    def lines(p, wide):
        cv2.polylines(image, [put(p)], False, 255, max(1, round(wide / cell)), cv2.LINE_AA, 4)

    turn = np.linspace(0, 2 * np.pi, 200)
    circle = lambda r, wide, at=(0, 0), a=0, b=2 * np.pi: lines(np.stack([at[0] + r * np.cos(a + turn / 2 / np.pi * (b - a)), at[1] + r * np.sin(a + turn / 2 / np.pi * (b - a))], -1), wide)
    for i in range(letters):
        r = np.random.default_rng(i * 7 + letters)
        a = 2 * math.pi * i / letters
        size = radius * 0.062
        t = np.array([[math.cos(a - math.pi / 2), math.sin(a - math.pi / 2)], [-math.sin(a - math.pi / 2), math.cos(a - math.pi / 2)]])
        marks = [np.array([[0, -1], [0, 1.0]])]
        for _ in range(r.integers(2, 4)):
            y = r.choice([-0.9, -0.3, 0.3, 0.9])
            marks.append(np.array([[0, y], [r.choice([-0.75, 0.75]), np.clip(y + r.choice([-0.6, 0.6]), -1, 1)]]))
        for m in marks:
            lines(m * size @ t + np.array([math.cos(a), math.sin(a)]) * radius * 0.89, 0.045)
    for r, wide in ((1.0, 0.07), (0.80, 0.05), (0.77, 0.025)):
        circle(r * radius, wide)
    if draw_more:
        draw_more(lines, circle)
    return cv2.GaussianBlur(image, (0, 0), 0.8).astype(np.float32) / 255


def edge(X, Y, start=0.80, back=3.9):
    """How far out a point is: 0 where the calm floor ends, rising toward the sides of the view."""
    u = np.abs(X) / (10.3 + 0.41 * Y)
    return np.maximum(u - start, (Y - back) / 11) + 0.10 * step(0.6, 0.9, u) * np.abs(Y / 6) ** 3


def tinted(n, color, rough, height):
    """For ground whose points have a tone of their own."""
    return n.mix(1.0, color, n("Attribute", attribute_name="tone", out="Color"), "MULTIPLY"), rough, height


def gray(v):
    return np.repeat(np.asarray(v, np.float32)[..., None], 3, -1)
