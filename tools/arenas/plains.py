"""Plains: a marble terrace among the wheat, in sight of a white city and its broken halo."""
from kit import *

SEED, WATER = 31, -0.12
LAMPS = [(-5.9, 3.75, 1.02, 0.036), (6.1, 3.8, 1.02, 0.036)]
LOOK = dict(dark=(0.90, 0.92, 1.12), light=(1.10, 1.02, 0.88), gain=0.52, rich=1.25, air=8500, haze=(0.86, 0.66, 0.44), sky=0.80, world=0.95, front=0.6, slab=("Marble014", (0.62, 0.55, 0.45)))
RILL = 0.80  # where the water channels run, of the way to the side


def ground(fine):
    X, Y = ground_grid(fine)
    shape = X.shape
    wx, wy = X + 0.012 * fbm(shape, 0.9 / fine, 4), Y + 0.012 * fbm(shape, 0.9 / fine, 4)
    size = 1.42
    row = np.floor(wy / size)
    shift = (row % 2) * 0.5
    col = np.floor(wx / size + shift)
    fx, fy = (wx / size + shift - col) * size, (wy / size - row) * size
    gap = np.minimum(np.minimum(fx, size - fx), np.minimum(fy, size - fy)).astype(np.float32)
    number = ((col + 40) * 61 + (row + 20) * 7).astype(int) % 4001
    noise = rng.normal(0, 1, (4, 4001)).astype(np.float32)
    sx, sy = (col - shift + 0.5) * size, (row + 0.5) * size
    out = edge(sx, sy, 0.84, 4.0)
    worn = fbm(shape, 0.6 / fine, 6, 0.52)
    Z = 0.012 * noise[0][number] + step(-0.02, 0.07, out) * (0.05 * noise[1][number] - 0.04)
    slope = 0.012 + 0.05 * step(-0.02, 0.06, out)
    Z = Z + slope * noise[2][number] * (fx - size / 2) + slope * noise[3][number] * (fy - size / 2) + 0.005 * worn
    Z -= 0.045 * (1 - np.clip(gap / 0.045, 0, 1)) ** 2 + 0.05 * step(0.016, 0.0, gap)
    crack = cells(X + 0.22 * worn, Y + 0.22 * fbm(shape, 0.7 / fine, 5), np.stack([rng.uniform(-13, 13, 46), rng.uniform(-7, 10, 46)], -1))[0]
    where = step(0.0, 0.5, fbm(shape, 3.2 / fine, 3) + 1.0 * step(-0.25, 0.02, out))
    Z -= 0.035 * np.exp(-((crack / 0.011) ** 2)) * where

    # A sun in the middle, let into the floor in bronze.
    d, a = np.hypot(X, Y + 0.35), np.arctan2(Y + 0.35, X)

    def rays(lines, circle):
        circle(1.05, 0.06), circle(0.94, 0.03)
        for i in range(24):
            b = i * math.pi / 12
            c = np.array([math.cos(b), math.sin(b)])
            s = np.array([-c[1], c[0]])
            tip, foot = 2.55 if i % 2 == 0 else 1.95, 1.18
            lines(np.array([c * foot - s * 0.13, c * tip, c * foot + s * 0.13, c * foot - s * 0.13]), 0.032)

    carve = carving(X, Y, (0, -0.35), 3.5, 32, rays)
    disc = step(3.74, 3.69, d)
    Z = Z * (1 - disc) + (0.022 + 0.004 * worn - 0.016 * carve - 0.03 * np.exp(-((crack / 0.011) ** 2)) * where) * disc

    # Two narrow channels of clear water, and beyond them the fields.
    u = np.abs(X) / (10.3 + 0.41 * Y)
    from_rill = (np.abs(X) - RILL * (10.3 + 0.41 * Y)).astype(np.float32)
    inside = step(0.27, 0.23, np.abs(from_rill))
    kerb = step(0.46, 0.42, np.abs(from_rill)) * (1 - inside)
    Z = np.where(kerb > 0.5, 0.055 + 0.006 * worn - 0.03 * step(0.02, 0.0, np.abs((Y * 0.9) % 1.3 - 0.65) - 0.0 * Y), Z)
    Z = Z * (1 - inside) + (-0.50 + 0.03 * worn) * inside
    field = step(0.03, 0.08, out + 0.02 * worn + 0.10 * (from_rill > 0.46) * step(0.55, 0.95, u))
    earth = 0.02 + 0.10 * fbm(shape, 1.8 / fine, 5) + 0.5 * step(0.95, 1.15, u) - 0.06
    soil = np.clip(field + step(0.03, -0.015, gap) * step(-0.1, 0.4, fbm(shape, 1.4 / fine, 4) + 0.9 * step(-0.30, 0.0, out)) * (1 - disc), 0, 1) * (1 - kerb) * (1 - inside)
    Z = Z * (1 - field * (from_rill > 0.46)) + earth * field * (from_rill > 0.46)
    deep = np.clip(WATER - Z, 0, None) * inside
    keep = Y < 4.55 + 0.12 * worn
    tone = (0.93 + 0.10 * noise[1][number]) * (1 - 0.25 * np.exp(-((gap / 0.04) ** 2)))
    zero = np.zeros(shape, np.float32)
    return dict(X=X, Y=Y, Z=Z, keep=keep, tone=np.where(disc > 0.5, 1.0, tone), soil=soil, bronze=np.clip(carve * disc * 1.15, 0, 1), kerb=kerb,
                flow=np.clip(deep * 1.15, 0, 1), way=(zero, -0.55 * np.ones(shape, np.float32)), runes=carve * disc * 0.9,
                wet=np.clip(0.28 + 0.35 * step(0.05, 0.0, gap) + 0.22 * worn, 0, 1) * (1 - soil), out=out, from_rill=from_rill, disc=disc, gap=gap, inside=inside)


def wheat(at, tall, mat_stem, mat_ear, group, key=0, gold=1.0):
    """Stalks with ears, all bending the same way."""
    q = np.random.default_rng(key)
    n = len(at)
    lean = np.stack([0.30 + q.normal(0, 0.16, n), -0.10 + q.normal(0, 0.16, n)], -1) * tall[:, None]
    tone = q.uniform(0.7, 1.25, (n, 1)) * np.array([[0.56, 0.36, 0.11]]) * gold
    tone[q.random(n) < 0.18] *= [0.62, 0.95, 0.55]
    blades(at, tall, lean, np.full(n, 0.020), mat_stem, group, tone, 5)
    tip = at + np.stack([lean[:, 0], lean[:, 1], tall * 0.82], -1)
    way = np.stack([lean[:, 0] * 1.5, lean[:, 1] * 1.5, tall * 0.55], -1)
    way /= np.linalg.norm(way, axis=1, keepdims=True)
    # Each ear is a few pairs of grains and a tuft of hairs.
    P, H, L, W, S = [], [], [], [], []
    for k in range(6):
        for s in (-1, 1):
            side = np.stack([-way[:, 1], way[:, 0], 0 * way[:, 0]], -1)
            side /= np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-6)
            p = tip + way * 0.026 * k
            d = way * 0.8 + side * s * 0.45
            P.append(p), L.append(d * 0.085), S.append(tone * q.uniform(1.0, 1.5, (n, 1)))
    P, L, S = np.concatenate(P), np.concatenate(L), np.concatenate(S)
    blades(P, L[:, 2], L[:, :2], np.full(len(P), 0.034), mat_ear, group, S, 3)
    hairs = np.concatenate([tip + way * 0.14] * 4)
    d = np.concatenate([way] * 4) * 0.20 + q.normal(0, 0.035, (n * 4, 3))
    blades(hairs, d[:, 2], d[:, :2], np.full(n * 4, 0.006), mat_ear, group, np.concatenate([tone * 1.6] * 4), 3)


def stage(fine=0.0125):
    seed(SEED)
    reset()
    g = ground(fine)
    q = np.random.default_rng(5)
    floor = material("floor", [("Marble014", 3.6, (0.88, 0.80, 0.68), 0.80, None), ("Marble012", 2.2, (0.95, 0.90, 0.82), 0.95, "kerb"), ("Metal046B", 1.6, (1.0, 0.58, 0.20), 1.9, "bronze"), ("Ground037", 2.2, (0.80, 0.80, 0.55), 0.75, "soil")], 0.02, 1.15, extra=tinted)
    land("floor", g["X"], g["Y"], g["Z"], floor, "ground", {"tone": gray(g["tone"]), "kerb": g["kerb"], "bronze": g["bronze"], "soil": g["soil"]}, g["keep"])
    marble = material("marble", [("Marble014", 2.6, (0.95, 0.88, 0.78), 0.95, None), ("Ground037", 1.6, (0.7, 0.8, 0.45), 0.8, "up")], 0.02)
    clean_ = material("clean marble", [("Marble014", 2.6, (0.98, 0.92, 0.82), 1.0, None)], 0.02)
    gold = material("gold", [("Metal046B", 1.0, (1.0, 0.66, 0.24), 1.5, None)], 0.006, 1.0, 0.6)
    cloth = plain("cloth", (0.80, 0.74, 0.62), 0.85, sway=0.9)
    trim = plain("trim", (0.62, 0.36, 0.08), 0.6, 0.2, sway=0.9)
    stem, ear = grassy("stem"), grassy("ear")
    grass = grassy("grass")
    ember = plain("ember", (1.0, 0.62, 0.22), 1, 0, 3.5)
    height = lambda x, y: g["Z"][np.clip(((y + 7.0) / fine).astype(int), 0, g["Z"].shape[0] - 1), np.clip(((x + 13.2) / fine).astype(int), 0, g["Z"].shape[1] - 1)]
    value = lambda k, x, y: g[k][np.clip(((y + 7.0) / fine).astype(int), 0, g["Z"].shape[0] - 1), np.clip(((x + 13.2) / fine).astype(int), 0, g["Z"].shape[1] - 1)]

    # Wheat on both sides, taller further out, and grass in the cracks.
    n = 60000
    x, y = q.uniform(-13.2, 13.2, n), q.uniform(-6.4, 5.6, n)
    u = np.abs(x) / (10.3 + 0.41 * y)
    ok = (u > 0.865 + 0.02 * q.normal(size=n)) & (u < 1.18) & (value("from_rill", x, y) > 0.5)
    x, y, u = x[ok], y[ok], u[ok]
    tall = (0.42 + 0.62 * step(0.86, 1.02, u)) * q.uniform(0.75, 1.15, len(x))
    wheat(np.stack([x, y, height(x, y)], -1), tall, stem, ear, "near", 1)
    n = 500000
    x, y = q.uniform(-13, 13, n), q.uniform(-6.5, 4.6, n)
    ok = (value("soil", x, y) > 0.55) & (value("inside", x, y) < 0.1)
    x, y = x[ok], y[ok]
    far_ = np.clip(value("out", x, y) * 4 + 0.6, 0.35, 1)
    t = q.uniform(0.05, 0.17, len(x)) * far_
    tone = q.uniform(0.6, 1.2, (len(x), 1)) * (np.array([[0.20, 0.25, 0.05]]) * (1 - 0.6 * far_[:, None]) + np.array([[0.40, 0.33, 0.09]]) * 0.6 * far_[:, None])
    blades(np.stack([x, y, height(x, y) - 0.01], -1), t, q.normal(0, 0.4, (len(x), 2)) * t[:, None], np.full(len(x), 0.012), grass, "near", tone, 4)
    # Poppies and cornflowers along the edge.
    n = 260
    side = q.choice([-1, 1], n)
    y = q.uniform(-5.8, 4.4, n)
    x = side * (10.3 + 0.41 * y) * q.uniform(0.875, 1.0, n)
    ok = value("from_rill", x, y) > 0.55
    x, y = x[ok], y[ok]
    z = height(x, y) + q.uniform(0.35, 0.62, len(x))
    P, A, S = [], [], []
    for i in range(len(x)):
        c = np.array([0.72, 0.05, 0.02]) if i % 3 else np.array([0.12, 0.20, 0.75])
        for k in range(6):
            b = k * 1.047 + q.uniform(0, 0.4)
            P.append((x[i], y[i], z[i])), A.append((math.cos(b) * 0.075, math.sin(b) * 0.075, 0.03)), S.append(c * q.uniform(0.7, 1.25))
    P, A = np.array(P), np.array(A)
    blades(P, A[:, 2], A[:, :2], np.full(len(P), 0.075), grass, "near", np.array(S) * 1.6, 3)

    # Columns, standing, broken and fallen.
    def column(x, y, tall, r, lean=(0, 0, 0), key=0, whole=False, mat=marble):
        k = np.linspace(0, 1, 36)
        body = [(r * 1.4, -0.3, 0), (r * 1.4, 0.12, 0), (r * 1.25, 0.14, 0), (r * 1.28, 0.22, 0), (r * 1.08, 0.28, 0)] + [(r * (1 - 0.12 * s), 0.30 + (tall - 0.30) * s, 1) for s in k]
        body += [(r * 1.0, tall + 0.04, 0), (r * 1.22, tall + 0.16, 0), (r * 1.30, tall + 0.20, 0), (r * 1.30, tall + 0.30, 0), (0, tall + 0.30, 0)] if whole else [(r * 0.6, tall + 0.05, 1), (r * 0.3, tall - 0.06, 0), (0, tall, 0)]
        lathe(body, mat, (x, y, 0), 100, flutes=20, depth=0.11, tilt=lean, bumps=0.004 if whole else 0.02, key=key)
        if whole:
            tube(np.array([[x, y, tall + 0.02], [x, y, tall + 0.08]]), r * 1.06, gold, sides=48)

    column(-7.4, 4.25, 3.4, 0.36, whole=True, mat=clean_)
    column(-9.6, 4.75, 3.4, 0.36, whole=True, mat=clean_)
    column(7.7, 4.3, 3.4, 0.36, whole=True, mat=clean_)
    column(9.9, 4.8, 1.9, 0.36, key=2)
    column(-10.4, 2.0, 1.2, 0.40, (0.04, -0.03, 0), 3)
    column(10.9, 1.6, 0.75, 0.40, (0.0, 0.03, 0), 4)
    block((-8.5, 4.5, 3.86), (3.0, 0.62, 0.32), clean_, (0, 0, 0.22), chips=0.02, key=3)
    k = np.linspace(0, 1, 40)
    drum = [(0, 0, 0), (0.36, 0.0, 0)] + [(0.38 - 0.04 * s, 0.02 + 2.5 * s, 1) for s in k] + [(0.32, 2.56, 0), (0, 2.56, 0)]
    lathe(drum, marble, (-9.4, 0.75, 0.30), 100, flutes=20, depth=0.11, tilt=(math.pi / 2 - 0.03, 0, 2.5), bumps=0.02, key=9)
    lathe([(0, 0, 0), (0.36, 0, 0), (0.36, 0.7, 1), (0.30, 0.78, 0), (0, 0.72, 0)], marble, (9.35, -1.0, 0.30), 100, flutes=20, depth=0.11, tilt=(math.pi / 2 - 0.02, 0, 1.1), bumps=0.02, key=10)
    # A low wall at the back, broken in places.
    for i, x in enumerate(np.arange(-5.0, 5.1, 0.92)):
        if i in (2, 6, 7):
            block((x, 4.28, 0.05), (0.80, 0.34, 0.20), marble, (0, 0, q.normal(0, 0.12)), key=i)
            continue
        block((x, 4.30, 0.34), (0.90, 0.30, 0.13), clean_, chips=0.02, key=i)
        for k in (-0.27, 0, 0.27):
            lathe([(0.075, 0.0), (0.075, 0.04), (0.045, 0.07), (0.080, 0.15), (0.040, 0.24), (0.07, 0.28)], clean_, (x + k, 4.30, 0), 18)

    # Banners.
    for x, y, turn in ((-10.8, 3.4, 0.25), (10.9, 3.6, -0.25)):
        tube([(x, y, 0), (x, y, 3.3)], 0.045, gold, sides=14)
        lathe([(0.0, 0.0), (0.09, 0.08), (0.03, 0.18), (0.0, 0.42)], gold, (x, y, 3.3), 16)
        tube([(x - 0.55 * math.cos(turn), y - 0.55 * math.sin(turn) - 0.05, 3.1), (x + 0.55 * math.cos(turn), y + 0.55 * math.sin(turn) - 0.05, 3.1)], 0.03, gold, sides=10)
        u, v = np.meshgrid(np.linspace(-0.5, 0.5, 30), np.linspace(0, 1, 60))
        long = 2.2 * v * (1 - 0.18 * np.abs(np.abs(u) * 2 - 1) * (v > 0.98))
        wave = 0.10 * np.sin(v * 7 + u * 3) * v
        p = np.stack([x + u * math.cos(turn) - wave * math.sin(turn), y + u * math.sin(turn) - 0.07 - wave, 3.08 - long], -1)
        mesh("banner", p.reshape(-1, 3), grid_faces(60, 30), cloth)
        for a in (-0.44, 0.44):
            s = np.argmin(np.abs(u[0] - a))
            mesh("trim", (p[:, s - 1:s + 2] + [0, -0.012, 0]).reshape(-1, 3), grid_faces(60, 3), trim)
        t = np.linspace(0, 2 * np.pi, 40)
        r_ = 0.24
        c = p[22, 15] + [0, -0.03, 0]
        for r_ in (0.24, 0.13):
            tube(c + np.stack([np.cos(t) * r_ * math.cos(turn), np.cos(t) * r_ * math.sin(turn), np.sin(t) * r_], -1), 0.014, trim, sides=6)

    for x, y in ((-5.9, 3.75), (6.1, 3.8)):
        lathe([(0.30, -0.1), (0.30, 0.06), (0.16, 0.10), (0.10, 0.35), (0.13, 0.62), (0.10, 0.70), (0.22, 0.76), (0.38, 0.90), (0.42, 1.0), (0.40, 1.02), (0.32, 0.92), (0, 0.88)], gold, (x, y, 0), 48)
        for k in range(16):
            b, d = q.uniform(0, 6.28), 0.3 * math.sqrt(q.random())
            rock((x + d * math.cos(b), y + d * math.sin(b), 0.93), (0.06,) * 3, ember, k, detail=2).lightgroup = "fire"
        lamp((x, y, 1.35), 90, (1.0, 0.62, 0.28), 0.2)
    for i, (x, y, s) in enumerate([(-11.6, -1.4, 0.7), (11.8, -1.0, 0.8), (-10.2, -4.2, 0.55), (10.0, -4.6, 0.5)]):
        rock((x, y, 0.05), (s, s * 0.8, s * 0.6), marble, i, rough=0.12)

    # Close to the eye.
    n = 260
    x = np.r_[q.uniform(-7.0, -4.2, n), q.uniform(4.2, 7.0, n)]
    y = q.uniform(-7.6, -6.2, 2 * n)
    wheat(np.stack([x, y, q.uniform(1.4, 2.2, 2 * n)], -1), q.uniform(1.2, 2.0, 2 * n), stem, ear, "front", 2)

    sky("EveningSkyHDRI037B", 180, 1.5, (1.0, 0.92, 0.88), level=False, small=True)
    sun((-0.66, 0.42, 0.62), 4.2, (1.0, 0.80, 0.54), 1.0)
    return g


def world(fine=1.0):
    seed(9)
    reset(False)
    q = np.random.default_rng(4)
    wall = material("wall", [("Marble014", 60, (0.95, 0.88, 0.78), 1.15, None)], 0.3)
    cliff = material("cliff", [("Rock023", 70, (0.90, 0.80, 0.68), 1.2, None), ("Ground037", 50, (0.8, 0.85, 0.5), 1.1, "up")], 2.0)
    gold = plain("gold", (0.95, 0.55, 0.14), 0.38, 0.55)
    glass = plain("window", (1.0, 0.62, 0.25), 1, 0, 5)
    tree = plain("tree", (0.045, 0.075, 0.020), 0.9)
    roof = plain("roof", (0.42, 0.16, 0.07), 0.8)
    x, y = np.meshgrid(np.linspace(-1, 1, int(1500 * fine), dtype=np.float32), np.linspace(0, 1, int(1300 * fine), dtype=np.float32))
    # Fields: finer near, wider far.
    away = 90 + 9000 * y**2.6
    X, Y = x * (0.95 * away + 60), away
    level = -34.0
    from_map = lambda size, key: lumps(np.stack([X.ravel() / size, Y.ravel() / size, 0 * X.ravel()], -1), 1.0, 5, 0.5, key).reshape(X.shape)
    roll = 16 * from_map(520, 1) * step(150, 700, Y) + 5 * from_map(170, 2)
    Z = level + roll
    # Fields of different corn, with hedges between them.
    sx = np.stack([q.uniform(-9000, 9000, 2600), 100 + 9000 * q.random(2600) ** 1.7], -1)
    gap, which, _ = cells(X * 1.0, Y * 0.55, sx * [1, 0.55])
    kinds = np.array([(0.56, 0.36, 0.09), (0.62, 0.44, 0.14), (0.44, 0.31, 0.09), (0.30, 0.30, 0.07), (0.20, 0.25, 0.06), (0.66, 0.48, 0.18)], np.float32)
    tone = kinds[q.integers(0, 6, len(sx))][which] * (0.85 + 0.3 * from_map(40, 3) + 0.10 * np.sin((X * 0.8 + Y * 0.6) * 0.35))[..., None]
    hedge = step(5 + Y * 0.004, 2, gap)
    tone = tone * (1 - hedge[..., None]) + np.array([0.05, 0.08, 0.02], np.float32) * hedge[..., None]
    Z = Z + hedge * (2.0 + 1.5 * from_map(12, 5))
    corn = bpy.data.materials.new("corn")
    corn.use_nodes = True
    n = Nodes(corn.node_tree)
    corn.node_tree.nodes.clear()
    n("OutputMaterial", n("BsdfPrincipled", inputs={"Base Color": n("Attribute", attribute_name="tone", out="Color"), "Roughness": 0.9}))
    land("fields", X, Y, Z, corn, "far", {"tone": np.clip(tone, 0, 1)})

    # The city stands on a table of rock.
    far = 1500.0
    cx = across(0.285, far)
    c = 2.0
    u, v = np.meshgrid(np.arange(-330, 330, c, np.float32), np.arange(-240, 240, c, np.float32))
    r = np.hypot(u, v * 1.35) * (1 + 0.16 * fbm(u.shape, 160 / c, 4))
    z = 74 * step(205, 150, r) ** 0.6 + 28 * step(320, 190, r) + 10 * (ridged(u.shape, 90 / c, 5, 0.45) - 0.5) * step(150, 190, r)
    z += 26 * step(95, 60, r)
    z, _ = erode(z, 300000, c)
    land("table", u + cx, v + far, z + level - 4, cliff, "far")
    top = level + 74 + 24
    spots = [(0, 0, 13, 80, "cone"), (-26, -8, 9, 60, "cone"), (27, -6, 10, 64, "dome"), (-50, -14, 8.5, 56, "cone"), (52, -12, 9, 60, "cone"), (-12, -24, 7, 50, "dome"), (13, -26, 7, 46, "cone"), (-74, -10, 8, 40, "cone"), (77, -8, 8, 42, "cone"), (-98, -4, 7, 30, "dome"), (102, -2, 7, 32, "cone"), (-36, -30, 6, 32, "cone"), (38, -32, 6, 34, "cone"), (-62, -34, 5, 24, "cone"), (64, -34, 5, 26, "dome"), (122, 0, 6, 22, "cone"), (-120, 0, 6, 24, "cone")]
    for i, (dx, dy, tr, th, kind) in enumerate(spots):
        ground_ = level - 4 + float(z[min(int((dy + 240) / c), z.shape[0] - 1), int((dx + 330) / c)])
        tower((cx + dx, far + dy, ground_ - 2), tr, th, wall, gold, glass, kind, 24, key=i, lit=0.30, steep=3.0)
    for k in range(-9, 10):
        b = k / 9 * 1.35
        px, py = cx + 142 * math.sin(b), far - 100 * math.cos(b) + 0
        boxes([[px, py, top - 26]], [[24, 6, 26]], [b], wall)
        if k % 3 == 0:
            tower((px, py - 2, top - 40), 6.5, 38, wall, gold, glass, "flat", 12, key=k + 40, lit=0.3)
    # Houses climb up to it.
    n = 340
    a, d = q.uniform(math.pi * 1.0, math.pi * 2.0, n), q.uniform(60, 135, n)
    hx, hy = d * np.cos(a), d * np.sin(a) / 1.35
    hz = z[((hy + 240) / c).astype(int), ((hx + 330) / c).astype(int)] + level - 4
    s = q.uniform(4, 7.5, n)
    turn = q.uniform(-0.4, 0.4, n)
    boxes(np.stack([cx + hx, far + hy, hz + s * 0.5], -1), np.stack([s, s, s * 1.3], -1), turn, wall)
    boxes(np.stack([cx + hx, far + hy, hz + s * 1.2], -1), np.stack([s * 1.15, s * 1.15, s * 0.22], -1), turn, roof)

    # The halo: a ring of stone that broke and never fell.
    from mathutils import Euler
    turn_ = np.array(Euler((math.pi / 2 - 0.16, 0.12, 0)).to_matrix())
    for i in range(30):
        if i in (3, 4, 11, 19, 20, 27):
            continue
        a0, a1 = i * 2 * np.pi / 30 + 0.02, (i + 1) * 2 * np.pi / 30 - 0.02
        t = np.linspace(a0, a1, 14)
        off = q.normal(0, 3.0, 3) * (1.8 if i in (2, 5, 10, 12, 18, 21, 26, 28) else 0.5)
        for rr, w, m in ((150, 7.0, wall), (143, 1.6, gold)):
            P = []
            for sx_, sy_ in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                P.append(np.stack([(rr + sx_ * w) * np.cos(t), (rr + sx_ * w) * np.sin(t), np.full(14, sy_ * w * 0.75)], -1))
            P = np.stack(P, 1).reshape(-1, 3) @ turn_.T + [cx, far + 60, top + 44] + off
            f = [tuple(f_) for f_ in grid_faces(14, 4, True)] + [(0, 1, 2, 3), (52, 53, 54, 55)]
            mesh("halo", P, f, m, "far", False)
    # Blue mountains, and pieces of land in the sky.
    for k, (where, away_, tall, wide) in enumerate([(0.72, 8200, 760, 3600), (0.12, 7600, 560, 3000), (1.0, 6400, 520, 2400)]):
        s = away_ / 2100 * 3.0
        u, v = np.meshgrid(np.arange(-wide, wide, s, np.float32), np.arange(-wide * 0.4, wide * 0.4, s, np.float32))
        shape = np.exp(-((u / wide / 0.55) ** 2) - (v / wide / 0.20) ** 2)
        zz = tall * (1.6 * ridged(u.shape, wide * 0.42 / s, 6, 0.42) ** 1.3) * shape
        zz, _ = erode(zz, 400000, s, key=k)
        land("range", u + across(where, away_), v + away_, zz + level - 30, cliff, "far")
    for i, (where, away_, high, rr) in enumerate([(0.66, 2300, 250, 85), (0.80, 3000, 290, 80), (0.57, 3600, 400, 78)]):
        xx = across(where, away_)
        floating((xx, away_, high), rr, cliff, tree, key=i * 7 + 2, deep=0.9)
        for k in range(3):
            tower((xx + (k - 1) * rr * 0.28, away_, high + rr * 0.06), rr * 0.07, rr * (0.35 + 0.3 * (k == 1)), wall, gold, glass, "cone", 16, key=i + k, lit=0.4)

    # Nearer: an aqueduct, farms and cypresses.
    a, b = (across(0.60, 900), 900.0), (across(1.06, 520), 520.0)
    spans = 20
    for i in range(spans + 1):
        t = i / spans
        px, py = a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t
        lathe([(5.0, -50), (3.6, -30), (3.0, -4), (4.0, -2), (4.0, 0), (0, 0)], wall, (px, py, 4), 8, "mid", smooth=False)
        if i < spans and i != 6:
            w = math.hypot((b[0] - a[0]) / spans, (b[1] - a[1]) / spans)
            d = np.array([(b[0] - a[0]) / spans, (b[1] - a[1]) / spans])
            u_ = np.linspace(0, math.pi, 14)
            s = (1 - np.cos(u_)) / 2
            yaw = math.atan2(d[1], d[0])
            boxes(np.stack([px + d[0] * s, py + d[1] * s, -7 + 11 * np.sin(u_)], -1), np.tile([w * 0.15, 4.6, 3.2], (14, 1)), np.full(14, yaw), wall, "mid")
            boxes([[px + d[0] / 2, py + d[1] / 2, 6.2]], [[w + 0.5, 6, 4]], [yaw], wall, "mid")
    for i in range(64):
        where, away_ = q.uniform(-0.05, 1.05), q.uniform(260, 900)
        px, tall = across(where, away_), q.uniform(9, 17)
        if 0.18 < where < 0.42 and away_ > 420:
            continue
        ground_ = level + 6
        lathe([(0.2, -14), (tall * 0.13, tall * 0.1), (tall * 0.16, tall * 0.35), (tall * 0.10, tall * 0.7), (0, tall)], tree, (px, away_, ground_ - 6), 14, "mid", bumps=0.35, key=i)
    for i in range(15):
        where, away_ = q.uniform(0.02, 0.98), q.uniform(330, 760)
        px, s, yaw = across(where, away_), q.uniform(6, 10), q.uniform(-0.5, 0.5)
        boxes([[px, away_, level + 8]], [[s * 1.7, s, s * 1.2]], [yaw], wall, "mid")
        boxes([[px, away_, level + 8 + s * 0.72]], [[s * 1.9, s * 1.2, s * 0.28]], [yaw], roof, "mid")
        boxes([[px + s * 0.2, away_ - s * 0.52, level + 8]], [[s * 0.2, 0.3, s * 0.3]], [yaw], glass, "mid", "fire")

    sky("EveningSkyHDRI037B", 170, 1.9, (1.0, 0.90, 0.84))
    sun((-0.85, -0.18, 0.36), 5.2, (1.0, 0.72, 0.44), 0.8)
